// SPDX-License-Identifier: GPL-2.0
//! Synchronous, polling, and barrier tree-RCU update-side interfaces.

use kernel::bindings;
use kernel::ffi::{c_char, c_int, c_long, c_ulong, c_void};

use crate::tree_abi::*;
use crate::tree_plugin::rcu_rdp_cpu_online;

/// Low-order bit definitions for polled grace-period APIs (rcu.h).
pub(crate) const RCU_GET_STATE_COMPLETED: c_ulong = 0x1;
pub(crate) const RCU_GET_STATE_NOT_TRACKED: c_ulong = 0x2;

#[inline(always)]
unsafe fn atomic_dec_and_test(v: *mut bindings::atomic_t) -> bool {
    (unsafe { atomic_dec_return(v) }) == 0
}
#[inline(always)]
unsafe fn atomic_sub_and_test(i: c_int, v: *mut bindings::atomic_t) -> bool {
    let mut ret = -i;
    unsafe {
        core::arch::asm!(
            "lock xaddl {ret:e}, ({p})",
            ret = inout(reg) ret,
            p = in(reg) v,
            options(att_syntax, nostack),
        );
    }
    ret.wrapping_sub(i) == 0
}
#[inline(always)]
fn time_in_range(a: c_ulong, b: c_ulong, c: c_ulong) -> bool {
    time_after_eq(a, b) && time_before_eq(a, c)
}

#[inline(always)]
pub(crate) unsafe fn rcu_sr_is_wait_head(node: *mut bindings::llist_node) -> bool {
    let base = unsafe { core::ptr::addr_of_mut!((*rcu_state_ptr()).srs_wait_nodes) as usize };
    let nodeu = node as usize;
    nodeu >= base.wrapping_add(core::mem::offset_of!(SrWaitNode, node))
        && nodeu <= base
            .wrapping_add((SR_NORMAL_GP_WAIT_HEAD_MAX - 1).wrapping_mul(core::mem::size_of::<SrWaitNode>()))
            .wrapping_add(core::mem::offset_of!(SrWaitNode, node))
}

pub(crate) unsafe fn rcu_sr_get_wait_head() -> *mut bindings::llist_node {
    for i in 0..SR_NORMAL_GP_WAIT_HEAD_MAX {
        let sr_wn = unsafe { core::ptr::addr_of_mut!((*rcu_state_ptr()).srs_wait_nodes[i]) };
        if unsafe { atomic_cmpxchg_acquire(core::ptr::addr_of_mut!((*sr_wn).inuse), 0, 1) } == 0 {
            return core::ptr::addr_of_mut!((*sr_wn).node);
        }
    }
    core::ptr::null_mut()
}

pub(crate) unsafe fn rcu_sr_put_wait_head(node: *mut bindings::llist_node) {
    let sr_wn = container_of!(node, SrWaitNode, node);
    unsafe { atomic_set_release(core::ptr::addr_of_mut!((*sr_wn).inuse), 0) };
}

pub(crate) unsafe fn rcu_sr_normal_complete(node: *mut bindings::llist_node) {
    let rs = container_of!(node.cast::<bindings::callback_head>(), RcuSynchronize, head);
    unsafe { complete(core::ptr::addr_of_mut!((*rs).completion)) };
    let nr = unsafe { atomic_long_dec_return(core::ptr::addr_of_mut!(rcu_sr_normal_count)) };
    if nr == 0 {
        unsafe { cmpxchg_relaxed(core::ptr::addr_of_mut!(rcu_sr_normal_latched), 1, 0) };
    }
}

/// Workqueue cleanup for normal synchronize_rcu() waiters.
#[export_name = "rcu_sr_normal_gp_cleanup_work"]
pub(crate) unsafe extern "C" fn rcu_sr_normal_gp_cleanup_work(_work: *mut bindings::work_struct) {
    let done = unsafe { smp_load_acquire(core::ptr::addr_of!((*rcu_state_ptr()).srs_done_tail)) };
    if done.is_null() {
        return;
    }
    // WARN_ON_ONCE(!rcu_sr_is_wait_head(done)) does not alter upstream's
    // control flow: after the compiled-away warning the dummy node is still
    // detached and processed.  Do not turn that diagnostic into an early return.
    let _warn_done_not_wait_head = !unsafe { rcu_sr_is_wait_head(done) };
    let head = unsafe { read_once(core::ptr::addr_of!((*done).next)) };
    unsafe { write_once(core::ptr::addr_of_mut!((*done).next), core::ptr::null_mut()) };

    // The dummy done node remains in place so lockless producers can keep
    // adding while this worker drains the list captured above.
    let mut pos = head;
    while !pos.is_null() {
        let next = unsafe { read_once(core::ptr::addr_of!((*pos).next)) };
        if !unsafe { rcu_sr_is_wait_head(pos) } {
            unsafe { rcu_sr_normal_complete(pos) };
        } else {
            unsafe { rcu_sr_put_wait_head(pos) };
        }
        pos = next;
    }

    // Order list manipulation before the atomic pending-count access.
    unsafe { atomic_dec_return_release(core::ptr::addr_of_mut!((*rcu_state_ptr()).srs_cleanups_pending)) };
}

/// GP-kthread half of normal synchronize_rcu() waiter processing.
pub(crate) unsafe fn rcu_sr_normal_gp_cleanup() {
    let wait_tail = unsafe { read_once(core::ptr::addr_of!((*rcu_state_ptr()).srs_wait_tail)) };
    if wait_tail.is_null() {
        return;
    }
    unsafe { write_once(core::ptr::addr_of_mut!((*rcu_state_ptr()).srs_wait_tail), core::ptr::null_mut()) };
    // Upstream warns if the wait tail is not one of the fixed dummy nodes,
    // but nevertheless continues processing it.
    let _warn_tail_not_wait_head = !unsafe { rcu_sr_is_wait_head(wait_tail) };

    let mut done = 0usize;
    let mut pos = unsafe { read_once(core::ptr::addr_of!((*wait_tail).next)) };
    while !pos.is_null() {
        if unsafe { rcu_sr_is_wait_head(pos) } {
            break;
        }
        let next = unsafe { read_once(core::ptr::addr_of!((*pos).next)) };
        unsafe { rcu_sr_normal_complete(pos) };
        // This may be the last node; update ->next on this step.
        unsafe { write_once(core::ptr::addr_of_mut!((*wait_tail).next), next) };
        done += 1;
        if done == SR_MAX_USERS_WAKE_FROM_GP {
            break;
        }
        pos = next;
    }

    // Fast path: drop the second-last wait head when no cleanup worker is in
    // flight.  The acquire read orders atomic state against list manipulation.
    let wtnext = unsafe { read_once(core::ptr::addr_of!((*wait_tail).next)) };
    if !wtnext.is_null()
        && unsafe { read_once(core::ptr::addr_of!((*wtnext).next)) }.is_null()
        && unsafe { rcu_sr_is_wait_head(wtnext) }
        && unsafe { atomic_read_acquire(core::ptr::addr_of!((*rcu_state_ptr()).srs_cleanups_pending)) } == 0
    {
        unsafe { rcu_sr_put_wait_head(wtnext) };
        unsafe { write_once(core::ptr::addr_of_mut!((*wait_tail).next), core::ptr::null_mut()) };
    }

    // Concurrent cleanup work may observe this release update.
    unsafe { smp_store_release(core::ptr::addr_of_mut!((*rcu_state_ptr()).srs_done_tail), wait_tail) };

    let wtnext = unsafe { read_once(core::ptr::addr_of!((*wait_tail).next)) };
    if !wtnext.is_null() {
        unsafe { atomic_inc(core::ptr::addr_of_mut!((*rcu_state_ptr()).srs_cleanups_pending)) };
        let wq = unsafe { read_once(core::ptr::addr_of!(sync_wq)) };
        let queued = unsafe { queue_work_on(2, wq, core::ptr::addr_of_mut!((*rcu_state_ptr()).srs_cleanup_work)) };
        if !queued {
            unsafe { atomic_dec(core::ptr::addr_of_mut!((*rcu_state_ptr()).srs_cleanups_pending)) };
        }
    }
}

/// GP-init half of the normal synchronize request list.
pub(crate) unsafe fn rcu_sr_normal_gp_init() -> bool {
    let first = unsafe { read_once(core::ptr::addr_of!((*rcu_state_ptr()).srs_next.first)) };
    if first.is_null() || unsafe { rcu_sr_is_wait_head(first) } {
        return false;
    }
    let wait_head = unsafe { rcu_sr_get_wait_head() };
    if wait_head.is_null() {
        // No fixed wait node available: kick another GP to retry.
        return true;
    }
    unsafe { llist_add(wait_head, core::ptr::addr_of_mut!((*rcu_state_ptr()).srs_next)) };
    unsafe { write_once(core::ptr::addr_of_mut!((*rcu_state_ptr()).srs_wait_tail), wait_head) };
    false
}

pub(crate) unsafe fn rcu_sr_normal_add_req(rs: *mut RcuSynchronize) {
    // Increment before publishing to avoid complete-vs-enqueue latch races.
    let nr = unsafe { atomic_long_inc_return(core::ptr::addr_of_mut!(rcu_sr_normal_count)) };
    // Exact-match latching restricts the cmpxchg to one context.  This latch
    // is intentionally relaxed and best-effort, selecting fast/fallback path.
    if nr == RCU_SR_NORMAL_LATCH_THR {
        unsafe { cmpxchg_relaxed(core::ptr::addr_of_mut!(rcu_sr_normal_latched), 0, 1) };
    }
    unsafe { llist_add(core::ptr::addr_of_mut!((*rs).head).cast::<bindings::llist_node>(), core::ptr::addr_of_mut!((*rcu_state_ptr()).srs_next)) };
}

/// Fallback wait implementation shared with tiny RCU for latched overload.
pub(crate) unsafe fn wait_rcu_gp_call_rcu() {
    let mut crcu: [bindings::call_rcu_func_t; 1] = [Some(crate::tree_core::call_rcu_hurry)];
    let mut rs: [RcuSynchronize; 1] = [zeroed_c_storage!()];
    unsafe {
        __wait_rcu_gp(
            false,
            TASK_UNINTERRUPTIBLE,
            1,
            crcu.as_mut_ptr(),
            rs.as_mut_ptr().cast::<c_void>(),
        )
    };
}

/// Helper for synchronize_rcu().
#[export_name = "synchronize_rcu_normal"]
pub(crate) unsafe fn synchronize_rcu_normal() {
    let mut rs: RcuSynchronize = zeroed_c_storage!();

    if unsafe { read_once(core::ptr::addr_of!(rcu_normal_wake_from_gp)) } < 1
        || unsafe { read_once(core::ptr::addr_of!(rcu_sr_normal_latched)) } != 0
    {
        unsafe { wait_rcu_gp_call_rcu() };
        return;
    }

    unsafe { init_completion(core::ptr::addr_of_mut!(rs.completion)) };
    // CONFIG_PROVE_RCU is off, so oldstate is not populated on this path.
    unsafe { rcu_sr_normal_add_req(core::ptr::addr_of_mut!(rs)) };

    // Kick a GP and then wait for the asynchronous completion.
    unsafe { start_poll_synchronize_rcu() };
    unsafe { wait_for_completion(core::ptr::addr_of_mut!(rs.completion)) };
}

/// Wait until a full grace period has elapsed.
#[export_name = "synchronize_rcu"]
pub(crate) unsafe extern "C" fn synchronize_rcu() {
    if !unsafe { crate::tree_core::rcu_blocking_is_gp() } {
        if unsafe { rcu_gp_is_expedited() } {
            unsafe { crate::tree_exp::synchronize_rcu_expedited() };
        } else {
            unsafe { synchronize_rcu_normal() };
        }
        return;
    }

    // Early-boot vacuous grace period.  The nested nature of early-boot GPs
    // permits reuse of gp_seq_polled_snap, exactly as upstream documents.
    unsafe { crate::tree_core::rcu_poll_gp_seq_start_unlocked(core::ptr::addr_of_mut!((*rcu_state_ptr()).gp_seq_polled_snap)) };
    unsafe { crate::tree_core::rcu_poll_gp_seq_end_unlocked(core::ptr::addr_of_mut!((*rcu_state_ptr()).gp_seq_polled_snap)) };

    let flags = unsafe { local_irq_save() };
    // WARN_ON_ONCE(num_online_cpus() > 1) evaluates its condition even with
    // CONFIG_BUG disabled; the volatile atomic read must remain.
    let _warn_single_cpu = unsafe { num_online_cpus() } > 1;
    let seqp = core::ptr::addr_of_mut!((*rcu_state_ptr()).gp_seq);
    let newseq = unsafe { read_once(seqp) }.wrapping_add(1 << RCU_SEQ_CTR_SHIFT);
    unsafe { write_once(seqp, newseq) };
    let mut rnp = unsafe { (*rcu_data_this_cpu()).mynode };
    while !rnp.is_null() {
        unsafe { write_once(core::ptr::addr_of_mut!((*rnp).gp_seq_needed), newseq) };
        unsafe { write_once(core::ptr::addr_of_mut!((*rnp).gp_seq), newseq) };
        rnp = unsafe { read_once(core::ptr::addr_of!((*rnp).parent)) };
    }
    unsafe { local_irq_restore(flags) };
}

/// Return a cookie that is always treated as already completed.
#[export_name = "get_completed_synchronize_rcu_full"]
pub(crate) unsafe extern "C" fn get_completed_synchronize_rcu_full(gsp: *mut bindings::rcu_gp_seq) {
    unsafe {
        write_once(core::ptr::addr_of_mut!((*gsp).norm), RCU_GET_STATE_COMPLETED);
        write_once(core::ptr::addr_of_mut!((*gsp).exp), RCU_GET_STATE_COMPLETED);
    }
}

/// Snapshot compact current RCU state.
#[export_name = "get_state_synchronize_rcu"]
pub(crate) unsafe extern "C" fn get_state_synchronize_rcu() -> c_ulong {
    // Prior manipulation of RCU-protected data must precede the gp_seq load.
    smp_mb();
    unsafe { rcu_seq_snap(core::ptr::addr_of_mut!((*rcu_state_ptr()).gp_seq_polled)) }
}

/// Snapshot both normal and expedited grace-period state.
#[export_name = "get_state_synchronize_rcu_full"]
pub(crate) unsafe extern "C" fn get_state_synchronize_rcu_full(gsp: *mut bindings::rcu_gp_seq) {
    smp_mb();
    let norm = unsafe { rcu_seq_snap(core::ptr::addr_of_mut!((*rcu_state_ptr()).gp_seq)) };
    let exp = unsafe { rcu_seq_snap(core::ptr::addr_of_mut!((*rcu_state_ptr()).expedited_sequence)) };
    unsafe {
        write_once(core::ptr::addr_of_mut!((*gsp).norm), norm);
        write_once(core::ptr::addr_of_mut!((*gsp).exp), exp);
    }
}

#[export_name = "start_poll_synchronize_rcu_common"]
pub(crate) unsafe fn start_poll_synchronize_rcu_common() {
    let flags = unsafe { local_irq_save() };
    let rdp = unsafe { rcu_data_this_cpu() };
    let rnp = unsafe { read_once(core::ptr::addr_of!((*rdp).mynode)) };
    unsafe { raw_spin_lock(core::ptr::addr_of_mut!((*rnp).lock)) };
    // Opposite-order accesses pair with grace-period start's smp_mb().  A
    // spurious extra GP is acceptable if one elapsed in this window.
    let snap = unsafe { rcu_seq_snap(core::ptr::addr_of_mut!((*rcu_state_ptr()).gp_seq)) };
    let needwake = unsafe { crate::tree_core::rcu_start_this_gp(rnp, rdp, snap) };
    unsafe { raw_spin_unlock_irqrestore(core::ptr::addr_of_mut!((*rnp).lock), flags) };
    if needwake {
        unsafe { crate::tree_core::rcu_gp_kthread_wake() };
    }
}

/// Snapshot state and start the needed normal grace period.
#[export_name = "start_poll_synchronize_rcu"]
pub(crate) unsafe extern "C" fn start_poll_synchronize_rcu() -> c_ulong {
    let gp_seq = unsafe { get_state_synchronize_rcu() };
    unsafe { start_poll_synchronize_rcu_common() };
    gp_seq
}

/// Full-state variant of start_poll_synchronize_rcu().
#[export_name = "start_poll_synchronize_rcu_full"]
pub(crate) unsafe extern "C" fn start_poll_synchronize_rcu_full(gsp: *mut bindings::rcu_gp_seq) {
    unsafe { get_state_synchronize_rcu_full(gsp) };
    unsafe { start_poll_synchronize_rcu_common() };
}

/// Has the compact-state grace period completed?
#[export_name = "poll_state_synchronize_rcu"]
pub(crate) unsafe extern "C" fn poll_state_synchronize_rcu(oldstate: c_ulong) -> bool {
    if oldstate == RCU_GET_STATE_COMPLETED
        || unsafe { rcu_seq_done_exact(core::ptr::addr_of_mut!((*rcu_state_ptr()).gp_seq_polled), oldstate) }
    {
        smp_mb();
        return true;
    }
    false
}

/// Racy ordering-free full-state completion predicate used as a tick hint.
#[export_name = "poll_state_synchronize_rcu_full_unordered"]
pub(crate) unsafe fn poll_state_synchronize_rcu_full_unordered(gsp: *const bindings::rcu_gp_seq) -> bool {
    let rnp = rcu_get_root();
    let norm = unsafe { read_once(core::ptr::addr_of!((*gsp).norm)) };
    let exp = unsafe { read_once(core::ptr::addr_of!((*gsp).exp)) };
    norm == RCU_GET_STATE_COMPLETED
        || unsafe { rcu_seq_done_exact(core::ptr::addr_of_mut!((*rnp).gp_seq), norm) }
        || exp == RCU_GET_STATE_COMPLETED
        || (exp != RCU_GET_STATE_NOT_TRACKED
            && unsafe { rcu_seq_done_exact(core::ptr::addr_of_mut!((*rcu_state_ptr()).expedited_sequence), exp) })
}

/// Has either tracked full grace-period state completed?
#[export_name = "poll_state_synchronize_rcu_full"]
pub(crate) unsafe extern "C" fn poll_state_synchronize_rcu_full(gsp: *mut bindings::rcu_gp_seq) -> bool {
    smp_mb();
    if unsafe { poll_state_synchronize_rcu_full_unordered(gsp) } {
        smp_mb();
        return true;
    }
    false
}

/// Conditionally wait for a normal grace period.
#[export_name = "cond_synchronize_rcu"]
pub(crate) unsafe extern "C" fn cond_synchronize_rcu(oldstate: c_ulong) {
    if !unsafe { poll_state_synchronize_rcu(oldstate) } {
        unsafe { synchronize_rcu() };
    }
}

/// Full-state conditional normal wait.
#[export_name = "cond_synchronize_rcu_full"]
pub(crate) unsafe extern "C" fn cond_synchronize_rcu_full(gsp: *mut bindings::rcu_gp_seq) {
    if !unsafe { poll_state_synchronize_rcu_full(gsp) } {
        unsafe { synchronize_rcu() };
    }
}

/// rcu_barrier callback: last CPU completes the shared completion.
#[export_name = "rcu_barrier_callback"]
pub(crate) unsafe extern "C" fn rcu_barrier_callback(rhp: *mut bindings::callback_head) {
    unsafe { write_once(core::ptr::addr_of_mut!((*rhp).next), rhp) };
    if unsafe { atomic_dec_and_test(core::ptr::addr_of_mut!((*rcu_state_ptr()).barrier_cpu_count)) } {
        unsafe { complete(core::ptr::addr_of_mut!((*rcu_state_ptr()).barrier_completion)) };
    }
}

/// If needed, entrain an rcu_barrier callback on this CPU's callback list.
#[export_name = "rcu_barrier_entrain"]
pub(crate) unsafe fn rcu_barrier_entrain(rdp: *mut RcuData) {
    let gseq = unsafe { read_once(core::ptr::addr_of!((*rcu_state_ptr()).barrier_sequence)) };
    let lseq = unsafe { read_once(core::ptr::addr_of!((*rdp).barrier_seq_snap)) };
    if rcu_seq_state(lseq) != 0 || rcu_seq_state(gseq) == 0 || rcu_seq_ctr(lseq) != rcu_seq_ctr(gseq) {
        return;
    }
    unsafe { write_once(core::ptr::addr_of_mut!((*rdp).barrier_head.func), Some(rcu_barrier_callback)) };
    // NOCB locking reduces to local IRQ exclusion in the active config; the
    // caller already holds barrier_lock with IRQs controlled.  Even though
    // rcu_nocb_flush_bypass() is a constant-true non-NOCB stub, upstream still
    // evaluates its volatile jiffies argument in the WARN_ON_ONCE() condition.
    let _flush_bypass_jiffies = jiffies_read();
    if unsafe { rcu_segcblist_entrain(core::ptr::addr_of_mut!((*rdp).cblist), core::ptr::addr_of_mut!((*rdp).barrier_head)) } {
        unsafe { atomic_inc(core::ptr::addr_of_mut!((*rcu_state_ptr()).barrier_cpu_count)) };
    }
    unsafe { smp_store_release(core::ptr::addr_of_mut!((*rdp).barrier_seq_snap), gseq) };
}

/// Cross-CPU handler for rcu_barrier().
#[export_name = "rcu_barrier_handler"]
pub(crate) unsafe extern "C" fn rcu_barrier_handler(cpu_in: *mut c_void) {
    let cpu = cpu_in as usize as c_int;
    let rdp = unsafe { rcu_data_cpu(cpu) };
    unsafe { raw_spin_lock(core::ptr::addr_of_mut!((*rcu_state_ptr()).barrier_lock)) };
    unsafe { rcu_barrier_entrain(rdp) };
    unsafe { raw_spin_unlock(core::ptr::addr_of_mut!((*rcu_state_ptr()).barrier_lock)) };
}

/// Wait until all in-flight call_rcu callbacks complete.
#[export_name = "rcu_barrier"]
pub(crate) unsafe extern "C" fn rcu_barrier() {
    let s = unsafe { rcu_seq_snap(core::ptr::addr_of_mut!((*rcu_state_ptr()).barrier_sequence)) };
    unsafe { mutex_lock(core::ptr::addr_of_mut!((*rcu_state_ptr()).barrier_mutex)) };

    if unsafe { rcu_seq_done(core::ptr::addr_of_mut!((*rcu_state_ptr()).barrier_sequence), s) } {
        smp_mb();
        unsafe { mutex_unlock(core::ptr::addr_of_mut!((*rcu_state_ptr()).barrier_mutex)) };
        return;
    }

    let flags = unsafe { raw_spin_lock_irqsave(core::ptr::addr_of_mut!((*rcu_state_ptr()).barrier_lock)) };
    unsafe { rcu_seq_start(core::ptr::addr_of_mut!((*rcu_state_ptr()).barrier_sequence)) };
    let gseq = unsafe { read_once(core::ptr::addr_of!((*rcu_state_ptr()).barrier_sequence)) };
    unsafe { init_completion(core::ptr::addr_of_mut!((*rcu_state_ptr()).barrier_completion)) };
    unsafe { atomic_set(core::ptr::addr_of_mut!((*rcu_state_ptr()).barrier_cpu_count), 2) };
    unsafe { raw_spin_unlock_irqrestore(core::ptr::addr_of_mut!((*rcu_state_ptr()).barrier_lock), flags) };

    unsafe {
        for_each_possible_cpu(|cpu| {
            let rdp = unsafe { rcu_data_cpu(cpu) };
            loop {
                if unsafe { smp_load_acquire(core::ptr::addr_of!((*rdp).barrier_seq_snap)) } == gseq {
                    break;
                }
                let flags = unsafe { raw_spin_lock_irqsave(core::ptr::addr_of_mut!((*rcu_state_ptr()).barrier_lock)) };
                if unsafe { rcu_segcblist_n_cbs(core::ptr::addr_of!((*rdp).cblist)) } == 0 {
                    unsafe { write_once(core::ptr::addr_of_mut!((*rdp).barrier_seq_snap), gseq) };
                    unsafe { raw_spin_unlock_irqrestore(core::ptr::addr_of_mut!((*rcu_state_ptr()).barrier_lock), flags) };
                    break;
                }
                if !unsafe { rcu_rdp_cpu_online(rdp) } {
                    unsafe { rcu_barrier_entrain(rdp) };
                    // The upstream post-entrain WARN_ON_ONCE() still performs
                    // its READ_ONCE() of barrier_seq_snap with CONFIG_BUG off.
                    let _warn_offline_snap = unsafe { read_once(core::ptr::addr_of!((*rdp).barrier_seq_snap)) } != gseq;
                    unsafe { raw_spin_unlock_irqrestore(core::ptr::addr_of_mut!((*rcu_state_ptr()).barrier_lock), flags) };
                    break;
                }
                unsafe { raw_spin_unlock_irqrestore(core::ptr::addr_of_mut!((*rcu_state_ptr()).barrier_lock), flags) };
                if unsafe { smp_call_function_single(cpu, Some(rcu_barrier_handler), cpu as *mut c_void, true) } != 0 {
                    unsafe { schedule_timeout_uninterruptible(1) };
                    continue;
                }
                // Same warning-condition read after a successful cross-CPU
                // entrainment; the result feeds only the compiled-away WARN.
                let _warn_online_snap = unsafe { read_once(core::ptr::addr_of!((*rdp).barrier_seq_snap)) } != gseq;
                break;
            }
        })
    };

    if unsafe { atomic_sub_and_test(2, core::ptr::addr_of_mut!((*rcu_state_ptr()).barrier_cpu_count)) } {
        unsafe { complete(core::ptr::addr_of_mut!((*rcu_state_ptr()).barrier_completion)) };
    }
    unsafe { wait_for_completion(core::ptr::addr_of_mut!((*rcu_state_ptr()).barrier_completion)) };

    unsafe { rcu_seq_end(core::ptr::addr_of_mut!((*rcu_state_ptr()).barrier_sequence)) };
    let gseq = unsafe { read_once(core::ptr::addr_of!((*rcu_state_ptr()).barrier_sequence)) };
    unsafe {
        for_each_possible_cpu(|cpu| {
            let rdp = unsafe { rcu_data_cpu(cpu) };
            unsafe { write_once(core::ptr::addr_of_mut!((*rdp).barrier_seq_snap), gseq) };
        })
    };
    unsafe { mutex_unlock(core::ptr::addr_of_mut!((*rcu_state_ptr()).barrier_mutex)) };
}

pub(crate) unsafe fn rcu_barrier_throttled() {
    let mut j = jiffies_read();
    let mut old = unsafe { read_once(core::ptr::addr_of!(rcu_barrier_last_throttle)) };
    let s = unsafe { rcu_seq_snap(core::ptr::addr_of_mut!((*rcu_state_ptr()).barrier_sequence)) };

    while time_in_range(j, old, old.wrapping_add(HZ / 16))
        || unsafe { cmpxchg64_relaxed(core::ptr::addr_of_mut!(rcu_barrier_last_throttle), old, j) } != old
    {
        unsafe { schedule_timeout_idle((HZ / 16) as c_long) };
        if unsafe { rcu_seq_done(core::ptr::addr_of_mut!((*rcu_state_ptr()).barrier_sequence), s) } {
            smp_mb();
            return;
        }
        j = jiffies_read();
        old = unsafe { read_once(core::ptr::addr_of!(rcu_barrier_last_throttle)) };
    }
    unsafe { rcu_barrier() };
}

/// Setter for rcutree.do_rcu_barrier.
#[export_name = "param_set_do_rcu_barrier"]
pub(crate) unsafe extern "C" fn param_set_do_rcu_barrier(val: *const c_char, kp: *const bindings::kernel_param) -> c_int {
    const EAGAIN: c_int = 11;
    if unsafe { read_once(core::ptr::addr_of!(rcu_scheduler_active)) } != 2 {
        return -EAGAIN;
    }
    let mut b = false;
    let ret = unsafe { kstrtobool(val, core::ptr::addr_of_mut!(b)) };
    if ret == 0 && b {
        let arg = unsafe { (*kp).__bindgen_anon_1.arg } as *mut bindings::atomic_t;
        unsafe { atomic_inc(arg) };
        unsafe { rcu_barrier_throttled() };
        unsafe { atomic_dec(arg) };
    }
    ret
}

/// Getter for rcutree.do_rcu_barrier.
#[export_name = "param_get_do_rcu_barrier"]
pub(crate) unsafe extern "C" fn param_get_do_rcu_barrier(buffer: *mut c_char, kp: *const bindings::kernel_param) -> c_int {
    let arg = unsafe { (*kp).__bindgen_anon_1.arg } as *mut bindings::atomic_t;
    unsafe { sprintf(buffer, b"%d\n\0".as_ptr().cast(), atomic_read(arg)) }
}
