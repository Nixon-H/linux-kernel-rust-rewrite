// SPDX-License-Identifier: GPL-2.0
//! Expedited tree-RCU grace periods.
//!
//! The active geometry has a single one-level rcu_node covering at most two
//! CPUs.  Loops over the combining tree are nevertheless written through the
//! configured node count so the state transitions remain source-level rather
//! than object-specialized.

use kernel::bindings;
use kernel::ffi::{c_int, c_long, c_ulong, c_void};

use crate::tree_abi::*;
use crate::tree_plugin::{
    rcu_initiate_boost, rcu_is_cpu_rrupt_from_idle, rcu_preempt_has_tasks,
    rcu_watching_snap_in_eqs, rcu_watching_snap_stopped_since,
};

#[inline(always)]
pub(crate) unsafe fn rcu_is_leaf_node(rnp: *mut RcuNode) -> bool {
    (unsafe { read_once(core::ptr::addr_of!((*rnp).level)) } as c_int) == unsafe { read_once(core::ptr::addr_of!(rcu_num_lvls)) }.wrapping_sub(1)
}
#[inline(always)]
pub(crate) unsafe fn rcu_is_last_leaf_node(rnp: *mut RcuNode) -> bool {
    // Upstream compares against &rcu_state.node[rcu_num_nodes - 1].  Keep this
    // as a runtime geometry comparison even though the active configuration
    // normally initializes a single-node tree.
    let last = (unsafe { read_once(core::ptr::addr_of!(rcu_num_nodes)) }.wrapping_sub(1)) as usize;
    rnp == unsafe { (*rcu_state_ptr()).node.as_mut_ptr().add(last) }
}
#[inline(always)]
pub(crate) unsafe fn leaf_node_cpu_bit(rnp: *mut RcuNode, cpu: c_int) -> c_ulong {
    1usize.wrapping_shl(cpu.wrapping_sub(unsafe { read_once(core::ptr::addr_of!((*rnp).grplo)) }) as u32) as c_ulong
}
#[inline(always)]
pub(crate) unsafe fn rcu_seq_ctr_wait_index(s: c_ulong) -> usize {
    (rcu_seq_ctr(s) & 3) as usize
}

pub(crate) unsafe fn rcu_exp_gp_seq_start() {
    unsafe { rcu_seq_start(core::ptr::addr_of_mut!((*rcu_state_ptr()).expedited_sequence)) };
    unsafe { crate::tree_core::rcu_poll_gp_seq_start_unlocked(core::ptr::addr_of_mut!((*rcu_state_ptr()).gp_seq_polled_exp_snap)) };
}
pub(crate) unsafe fn rcu_exp_gp_seq_endval() -> c_ulong {
    unsafe { rcu_seq_endval(core::ptr::addr_of_mut!((*rcu_state_ptr()).expedited_sequence)) }
}
pub(crate) unsafe fn rcu_exp_gp_seq_end() {
    unsafe { crate::tree_core::rcu_poll_gp_seq_end_unlocked(core::ptr::addr_of_mut!((*rcu_state_ptr()).gp_seq_polled_exp_snap)) };
    unsafe { rcu_seq_end(core::ptr::addr_of_mut!((*rcu_state_ptr()).expedited_sequence)) };
    smp_mb();
}
pub(crate) unsafe fn rcu_exp_gp_seq_snap() -> c_ulong {
    smp_mb();
    unsafe { rcu_seq_snap(core::ptr::addr_of_mut!((*rcu_state_ptr()).expedited_sequence)) }
}
pub(crate) unsafe fn rcu_exp_gp_seq_done(s: c_ulong) -> bool {
    unsafe { rcu_seq_done(core::ptr::addr_of_mut!((*rcu_state_ptr()).expedited_sequence), s) }
}

pub(crate) unsafe fn sync_exp_reset_tree_hotplug() {
    let ncpus = unsafe { smp_load_acquire(core::ptr::addr_of!((*rcu_state_ptr()).ncpus)) };
    if ncpus == unsafe { read_once(core::ptr::addr_of!((*rcu_state_ptr()).ncpus_snap)) } {
        return;
    }
    unsafe { write_once(core::ptr::addr_of_mut!((*rcu_state_ptr()).ncpus_snap), ncpus) };

    // One leaf node in the active geometry.  Keep the propagation shape for
    // all configured nodes; the parent links are null at one level.
    for i in 0..(unsafe { read_once(core::ptr::addr_of!(rcu_num_nodes)) } as usize) {
        let rnp = unsafe { (*rcu_state_ptr()).node.as_mut_ptr().add(i) };
        if !unsafe { rcu_is_leaf_node(rnp) } {
            continue;
        }
        let flags = unsafe { raw_spin_lock_irqsave(core::ptr::addr_of_mut!((*rnp).lock)) };
        if unsafe { read_once(core::ptr::addr_of!((*rnp).expmaskinit)) } == unsafe { read_once(core::ptr::addr_of!((*rnp).expmaskinitnext)) } {
            unsafe { raw_spin_unlock_irqrestore(core::ptr::addr_of_mut!((*rnp).lock), flags) };
            continue;
        }
        let oldmask = unsafe { read_once(core::ptr::addr_of!((*rnp).expmaskinit)) };
        let next = unsafe { read_once(core::ptr::addr_of!((*rnp).expmaskinitnext)) };
        unsafe { write_once(core::ptr::addr_of_mut!((*rnp).expmaskinit), next) };
        unsafe { raw_spin_unlock_irqrestore(core::ptr::addr_of_mut!((*rnp).lock), flags) };
        if oldmask != 0 {
            continue;
        }
        let mut mask = unsafe { read_once(core::ptr::addr_of!((*rnp).grpmask)) };
        let mut rnp_up = unsafe { read_once(core::ptr::addr_of!((*rnp).parent)) };
        let mut done = false;
        while !rnp_up.is_null() {
            let flags = unsafe { raw_spin_lock_irqsave(core::ptr::addr_of_mut!((*rnp_up).lock)) };
            if unsafe { read_once(core::ptr::addr_of!((*rnp_up).expmaskinit)) } != 0 {
                done = true;
            }
            let v = unsafe { read_once(core::ptr::addr_of!((*rnp_up).expmaskinit)) } | mask;
            unsafe { write_once(core::ptr::addr_of_mut!((*rnp_up).expmaskinit), v) };
            unsafe { raw_spin_unlock_irqrestore(core::ptr::addr_of_mut!((*rnp_up).lock), flags) };
            if done {
                break;
            }
            mask = unsafe { read_once(core::ptr::addr_of!((*rnp_up).grpmask)) };
            rnp_up = unsafe { read_once(core::ptr::addr_of!((*rnp_up).parent)) };
        }
    }
}

pub(crate) unsafe fn sync_exp_reset_tree() {
    unsafe { sync_exp_reset_tree_hotplug() };
    for i in 0..(unsafe { read_once(core::ptr::addr_of!(rcu_num_nodes)) } as usize) {
        let rnp = unsafe { (*rcu_state_ptr()).node.as_mut_ptr().add(i) };
        let flags = unsafe { raw_spin_lock_irqsave(core::ptr::addr_of_mut!((*rnp).lock)) };
        // WARN_ON_ONCE(rnp->expmask) is evaluated upstream even though the
        // diagnostic is compiled out; this is separate from the expmaskinit
        // value copied into expmask below.
        let _warn_expmask_nonzero = unsafe { read_once(core::ptr::addr_of!((*rnp).expmask)) } != 0;
        let init = unsafe { read_once(core::ptr::addr_of!((*rnp).expmaskinit)) };
        unsafe { write_once(core::ptr::addr_of_mut!((*rnp).expmask), init) };
        if unsafe { rcu_is_leaf_node(rnp) } && unsafe { rcu_preempt_has_tasks(rnp) } {
            let first = unsafe { read_once(core::ptr::addr_of!((*rnp).blkd_tasks.next)) };
            unsafe { write_once(core::ptr::addr_of_mut!((*rnp).exp_tasks), first) };
        }
        unsafe { raw_spin_unlock_irqrestore(core::ptr::addr_of_mut!((*rnp).lock), flags) };
    }
}

#[inline(always)]
pub(crate) unsafe fn sync_rcu_exp_done(rnp: *mut RcuNode) -> bool {
    unsafe { read_once(core::ptr::addr_of!((*rnp).exp_tasks)) }.is_null()
        && unsafe { read_once(core::ptr::addr_of!((*rnp).expmask)) } == 0
}

#[export_name = "sync_rcu_exp_done_unlocked"]
pub(crate) unsafe fn sync_rcu_exp_done_unlocked(rnp: *mut RcuNode) -> bool {
    let flags = unsafe { raw_spin_lock_irqsave(core::ptr::addr_of_mut!((*rnp).lock)) };
    let ret = unsafe { sync_rcu_exp_done(rnp) };
    unsafe { raw_spin_unlock_irqrestore(core::ptr::addr_of_mut!((*rnp).lock), flags) };
    ret
}

/// Iteratively report completion up the combining tree.  The caller supplies
/// the leaf lock and IRQ-save flags; this function releases that lock.
pub(crate) unsafe fn __rcu_report_exp_rnp(mut rnp: *mut RcuNode, wake: bool, flags: c_ulong) {
    loop {
        if !unsafe { sync_rcu_exp_done(rnp) } {
            if unsafe { read_once(core::ptr::addr_of!((*rnp).expmask)) } == 0 {
                unsafe { rcu_initiate_boost(rnp, flags) };
            } else {
                unsafe { raw_spin_unlock_irqrestore(core::ptr::addr_of_mut!((*rnp).lock), flags) };
            }
            break;
        }
        if unsafe { read_once(core::ptr::addr_of!((*rnp).parent)) }.is_null() {
            unsafe { raw_spin_unlock_irqrestore(core::ptr::addr_of_mut!((*rnp).lock), flags) };
            if wake {
                unsafe { swake_up_one(core::ptr::addr_of_mut!((*rcu_state_ptr()).expedited_wq)) };
            }
            break;
        }
        let mask = unsafe { read_once(core::ptr::addr_of!((*rnp).grpmask)) };
        unsafe { raw_spin_unlock(core::ptr::addr_of_mut!((*rnp).lock)) };
        rnp = unsafe { read_once(core::ptr::addr_of!((*rnp).parent)) };
        unsafe { raw_spin_lock(core::ptr::addr_of_mut!((*rnp).lock)) };
        // WARN_ON_ONCE(!(rnp->expmask & mask)) is upstream's child-bit
        // consistency check and remains evaluated independently of the
        // following read-modify-write.
        let old = unsafe { read_once(core::ptr::addr_of!((*rnp).expmask)) };
        let _warn_child_bit_missing = old & mask == 0;
        unsafe { write_once(core::ptr::addr_of_mut!((*rnp).expmask), old & !mask) };
    }
}

/// Report expedited quiescent states for a mask of CPUs.  Releases rnp->lock.
#[export_name = "rcu_report_exp_cpu_mult"]
pub(crate) unsafe fn rcu_report_exp_cpu_mult(rnp: *mut RcuNode, flags: c_ulong, mask_in: c_ulong, wake: bool) {
    if unsafe { read_once(core::ptr::addr_of!((*rnp).expmask)) } & mask_in == 0 {
        unsafe { raw_spin_unlock_irqrestore(core::ptr::addr_of_mut!((*rnp).lock), flags) };
        return;
    }
    let mask = mask_in & unsafe { read_once(core::ptr::addr_of!((*rnp).expmask)) };
    let old = unsafe { read_once(core::ptr::addr_of!((*rnp).expmask)) };
    unsafe { write_once(core::ptr::addr_of_mut!((*rnp).expmask), old & !mask) };
    // CONFIG_NO_HZ_FULL is off: the forced-tick cleanup loop is absent.
    unsafe { __rcu_report_exp_rnp(rnp, wake, flags) };
}

/// Report expedited QS for one rcu_data CPU.
#[export_name = "rcu_report_exp_rdp"]
pub(crate) unsafe fn rcu_report_exp_rdp(rdp: *mut RcuData) {
    let rnp = unsafe { read_once(core::ptr::addr_of!((*rdp).mynode)) };
    let flags = unsafe { raw_spin_lock_irqsave(core::ptr::addr_of_mut!((*rnp).lock)) };
    unsafe { write_once(core::ptr::addr_of_mut!((*rdp).cpu_no_qs.b.exp), 0) };
    let mask = unsafe { read_once(core::ptr::addr_of!((*rdp).grpmask)) };
    unsafe { rcu_report_exp_cpu_mult(rnp, flags, mask, true) };
}

#[export_name = "sync_exp_work_done"]
pub(crate) unsafe fn sync_exp_work_done(s: c_ulong) -> bool {
    if unsafe { rcu_exp_gp_seq_done(s) } {
        // Pairs with rcu_seq_end() and orders both pre-GP and post-GP accesses.
        smp_mb();
        return true;
    }
    false
}

/// Funnel-lock acquisition for expedited GPs.  True means someone else did
/// the work; false means exp_mutex is held and the caller must drive the GP.
#[export_name = "exp_funnel_lock"]
pub(crate) unsafe fn exp_funnel_lock(s: c_ulong) -> bool {
    let cpu = raw_smp_processor_id();
    let rdp = unsafe { rcu_data_cpu(cpu) };
    let mut rnp = unsafe { read_once(core::ptr::addr_of!((*rdp).mynode)) };
    let rnp_root = rcu_get_root();

    let mut fast = false;
    if ulong_cmp_lt(unsafe { read_once(core::ptr::addr_of!((*rnp).exp_seq_rq)) }, s)
        && (rnp == rnp_root || ulong_cmp_lt(unsafe { read_once(core::ptr::addr_of!((*rnp_root).exp_seq_rq)) }, s))
        && unsafe { mutex_trylock(core::ptr::addr_of_mut!((*rcu_state_ptr()).exp_mutex)) }
    {
        fast = true;
    }

    if !fast {
        while !rnp.is_null() {
            if unsafe { sync_exp_work_done(s) } {
                return true;
            }
            unsafe { spin_lock(core::ptr::addr_of_mut!((*rnp).exp_lock)) };
            if ulong_cmp_ge(unsafe { read_once(core::ptr::addr_of!((*rnp).exp_seq_rq)) }, s) {
                unsafe { spin_unlock(core::ptr::addr_of_mut!((*rnp).exp_lock)) };
                let wq = unsafe { core::ptr::addr_of_mut!((*rnp).exp_wq[rcu_seq_ctr_wait_index(s)]) };
                unsafe { wait_event_sync_exp(wq, s) };
                return true;
            }
            unsafe { write_once(core::ptr::addr_of_mut!((*rnp).exp_seq_rq), s) };
            unsafe { spin_unlock(core::ptr::addr_of_mut!((*rnp).exp_lock)) };
            rnp = unsafe { read_once(core::ptr::addr_of!((*rnp).parent)) };
        }
        unsafe { mutex_lock(core::ptr::addr_of_mut!((*rcu_state_ptr()).exp_mutex)) };
    }

    if unsafe { sync_exp_work_done(s) } {
        unsafe { mutex_unlock(core::ptr::addr_of_mut!((*rcu_state_ptr()).exp_mutex)) };
        return true;
    }
    unsafe { rcu_exp_gp_seq_start() };
    false
}

/// wait_event() specialized to the expedited done predicate.
#[inline(always)]
pub(crate) unsafe fn wait_event_sync_exp(wq: *mut bindings::wait_queue_head, s: c_ulong) {
    if unsafe { sync_exp_work_done(s) } {
        return;
    }
    let mut wait: bindings::wait_queue_entry = zeroed_c_storage!();
    unsafe { init_wait_entry(core::ptr::addr_of_mut!(wait), 0) };
    loop {
        unsafe { prepare_to_wait_event(wq, core::ptr::addr_of_mut!(wait), TASK_UNINTERRUPTIBLE as c_int) };
        if unsafe { sync_exp_work_done(s) } {
            break;
        }
        unsafe { schedule() };
    }
    unsafe { finish_wait(wq, core::ptr::addr_of_mut!(wait)) };
}

/// swait_event_timeout_exclusive() specialized to root expedited completion.
pub(crate) unsafe fn swait_event_exp_timeout(tlimit: c_long) -> c_long {
    let root = rcu_get_root();
    let mut ret = tlimit;
    let cond0 = unsafe { sync_rcu_exp_done_unlocked(root) };
    if cond0 && ret == 0 {
        ret = 1;
    }
    if cond0 || ret == 0 {
        return ret;
    }
    let mut wait: bindings::swait_queue = zeroed_c_storage!();
    unsafe { init_list_head(core::ptr::addr_of_mut!(wait.task_list)) };
    loop {
        let int = unsafe {
            prepare_to_swait_event(
                core::ptr::addr_of_mut!((*rcu_state_ptr()).expedited_wq),
                core::ptr::addr_of_mut!(wait),
                TASK_UNINTERRUPTIBLE as c_int,
            )
        };
        let cond = unsafe { sync_rcu_exp_done_unlocked(root) };
        if cond && ret == 0 {
            ret = 1;
        }
        if cond || ret == 0 {
            break;
        }
        let _ = int;
        ret = unsafe { schedule_timeout(ret) };
    }
    unsafe {
        finish_swait(
            core::ptr::addr_of_mut!((*rcu_state_ptr()).expedited_wq),
            core::ptr::addr_of_mut!(wait),
        )
    };
    ret
}

pub(crate) unsafe fn __sync_rcu_exp_select_node_cpus(rewp: *mut RcuExpWork) {
    let rnp = container_of!(rewp, RcuNode, rew);
    let flags = unsafe { raw_spin_lock_irqsave(core::ptr::addr_of_mut!((*rnp).lock)) };
    let mut mask_ofl_test = 0usize;
    let expmask = unsafe { read_once(core::ptr::addr_of!((*rnp).expmask)) };
    for cpu in 0..nr_cpu_ids_read() {
        let mask = unsafe { leaf_node_cpu_bit(rnp, cpu) };
        if expmask & mask == 0 {
            continue;
        }
        let rdp = unsafe { rcu_data_cpu(cpu) };
        if raw_smp_processor_id() == cpu
            || unsafe { read_once(core::ptr::addr_of!((*rnp).qsmaskinitnext)) } & mask == 0
        {
            mask_ofl_test |= mask;
        } else {
            // Acquire pairs with the remote CPU's idle-exit ordering.  See the
            // upstream ordering note reproduced in tree_plugin.
            let snap = unsafe { ct_rcu_watching_cpu_acquire(cpu) };
            if rcu_watching_snap_in_eqs(snap) {
                mask_ofl_test |= mask;
            } else {
                unsafe { write_once(core::ptr::addr_of_mut!((*rdp).exp_watching_snap), snap) };
            }
        }
    }
    let mask_ofl_ipi = expmask & !mask_ofl_test;
    unsafe { raw_spin_unlock_irqrestore(core::ptr::addr_of_mut!((*rnp).lock), flags) };

    for cpu in 0..nr_cpu_ids_read() {
        let mask = unsafe { leaf_node_cpu_bit(rnp, cpu) };
        if mask_ofl_ipi & mask == 0 {
            continue;
        }
        let rdp = unsafe { rcu_data_cpu(cpu) };
        loop {
            if unsafe { rcu_watching_snap_stopped_since(rdp, (*rdp).exp_watching_snap) } {
                mask_ofl_test |= mask;
                break;
            }
            let curcpu = unsafe { get_cpu() };
            if curcpu == cpu {
                mask_ofl_test |= mask;
                unsafe { put_cpu() };
                break;
            }
            let ret = unsafe {
                smp_call_function_single(cpu, Some(rcu_exp_handler), core::ptr::null_mut(), false)
            };
            unsafe { put_cpu() };
            if ret == 0 {
                break;
            }
            // CPU-hotplug race: if still online and still requested, delay and
            // retry; otherwise the CPU really went offline and is handled below.
            let flags = unsafe { raw_spin_lock_irqsave(core::ptr::addr_of_mut!((*rnp).lock)) };
            if unsafe { read_once(core::ptr::addr_of!((*rnp).qsmaskinitnext)) } & mask != 0
                && unsafe { read_once(core::ptr::addr_of!((*rnp).expmask)) } & mask != 0
            {
                unsafe { raw_spin_unlock_irqrestore(core::ptr::addr_of_mut!((*rnp).lock), flags) };
                unsafe { schedule_timeout_idle(1) };
                continue;
            }
            if unsafe { read_once(core::ptr::addr_of!((*rnp).expmask)) } & mask != 0 {
                mask_ofl_test |= mask;
            }
            unsafe { raw_spin_unlock_irqrestore(core::ptr::addr_of_mut!((*rnp).lock), flags) };
            break;
        }
    }

    if mask_ofl_test != 0 {
        let flags = unsafe { raw_spin_lock_irqsave(core::ptr::addr_of_mut!((*rnp).lock)) };
        unsafe { rcu_report_exp_cpu_mult(rnp, flags, mask_ofl_test, false) };
    }
}

#[export_name = "sync_rcu_exp_select_node_cpus"]
pub(crate) unsafe extern "C" fn sync_rcu_exp_select_node_cpus(wp: *mut bindings::kthread_work) {
    let rewp = container_of!(wp, RcuExpWork, rew_work);
    unsafe { __sync_rcu_exp_select_node_cpus(rewp) };
}

#[inline(always)]
pub(crate) unsafe fn rcu_exp_worker_started() -> bool {
    !unsafe { read_once(core::ptr::addr_of!(rcu_exp_gp_kworker)) }.is_null()
}
#[inline(always)]
pub(crate) unsafe fn rcu_exp_par_worker_started(rnp: *mut RcuNode) -> bool {
    !unsafe { read_once(core::ptr::addr_of!((*rnp).exp_kworker)) }.is_null()
}
pub(crate) unsafe fn sync_rcu_exp_select_cpus_queue_work(rnp: *mut RcuNode) {
    unsafe {
        kthread_init_work(
            core::ptr::addr_of_mut!((*rnp).rew.rew_work),
            Some(sync_rcu_exp_select_node_cpus),
        )
    };
    let worker = unsafe { read_once(core::ptr::addr_of!((*rnp).exp_kworker)) };
    unsafe { kthread_queue_work(worker, core::ptr::addr_of_mut!((*rnp).rew.rew_work)) };
}
pub(crate) unsafe fn sync_rcu_exp_select_cpus_flush_work(rnp: *mut RcuNode) {
    unsafe { kthread_flush_work(core::ptr::addr_of_mut!((*rnp).rew.rew_work)) };
}

#[export_name = "wait_rcu_exp_gp"]
pub(crate) unsafe extern "C" fn wait_rcu_exp_gp(wp: *mut bindings::kthread_work) {
    let rewp = container_of!(wp, RcuExpWork, rew_work);
    let s = unsafe { read_once(core::ptr::addr_of!((*rewp).rew_s)) };
    unsafe { rcu_exp_sel_wait_wake(s) };
}

pub(crate) unsafe fn synchronize_rcu_expedited_queue_work(rew: *mut RcuExpWork) {
    unsafe { kthread_init_work(core::ptr::addr_of_mut!((*rew).rew_work), Some(wait_rcu_exp_gp)) };
    let worker = unsafe { read_once(core::ptr::addr_of!(rcu_exp_gp_kworker)) };
    unsafe { kthread_queue_work(worker, core::ptr::addr_of_mut!((*rew).rew_work)) };
}

#[export_name = "sync_rcu_exp_select_cpus"]
pub(crate) unsafe fn sync_rcu_exp_select_cpus() {
    unsafe { sync_exp_reset_tree() };
    for i in 0..(unsafe { read_once(core::ptr::addr_of!(rcu_num_nodes)) } as usize) {
        let rnp = unsafe { (*rcu_state_ptr()).node.as_mut_ptr().add(i) };
        if !unsafe { rcu_is_leaf_node(rnp) } {
            continue;
        }
        unsafe { write_once(core::ptr::addr_of_mut!((*rnp).exp_need_flush), false) };
        if unsafe { read_once(core::ptr::addr_of!((*rnp).expmask)) } == 0 {
            continue;
        }
        if !unsafe { rcu_exp_par_worker_started(rnp) }
            || unsafe { read_once(core::ptr::addr_of!(rcu_scheduler_active)) } != 2
            || unsafe { rcu_is_last_leaf_node(rnp) }
        {
            unsafe { sync_rcu_exp_select_node_cpus(core::ptr::addr_of_mut!((*rnp).rew.rew_work)) };
            continue;
        }
        unsafe { sync_rcu_exp_select_cpus_queue_work(rnp) };
        unsafe { write_once(core::ptr::addr_of_mut!((*rnp).exp_need_flush), true) };
    }
    for i in 0..(unsafe { read_once(core::ptr::addr_of!(rcu_num_nodes)) } as usize) {
        let rnp = unsafe { (*rcu_state_ptr()).node.as_mut_ptr().add(i) };
        if unsafe { read_once(core::ptr::addr_of!((*rnp).exp_need_flush)) } {
            unsafe { sync_rcu_exp_select_cpus_flush_work(rnp) };
        }
    }
}

pub(crate) unsafe fn synchronize_rcu_expedited_wait_once(tlimit: c_long) -> bool {
    let t = unsafe { swait_event_exp_timeout(tlimit) };
    if t > 0 || unsafe { sync_rcu_exp_done_unlocked(rcu_get_root()) } {
        return true;
    }
    false
}

pub(crate) unsafe fn synchronize_rcu_expedited_stall(jiffies_start: c_ulong, j: c_ulong) {
    // Full upstream diagnostic state dump.  Correctness of GP completion does
    // not depend on the pretty-printed details, but preserve the scan and the
    // emergency-console/cpumask side effects consumed by panic_on_rcu_stall().
    //
    // CONFIG_CSD_LOCK_WAIT_DEBUG is off so csd_lock_is_stuck() is always false
    // and the suppression branch can never be taken, but the first conjunct of
    // upstream's test is a volatile module-parameter read that survives in the
    // C abstract machine even though the && false outcome is compile-time
    // known.
    let _csd_suppress = unsafe { read_once(core::ptr::addr_of!(csd_lock_suppress_rcu_stall)) };
    unsafe { _printk(b"\x013INFO: %s detected expedited stalls on CPUs/tasks: {\0".as_ptr().cast(), (*rcu_state_ptr()).name) };
    let mut ndetected: c_int = 0;
    for i in 0..(unsafe { read_once(core::ptr::addr_of!(rcu_num_nodes)) } as usize) {
        let rnp = unsafe { (*rcu_state_ptr()).node.as_mut_ptr().add(i) };
        if !unsafe { rcu_is_leaf_node(rnp) } {
            continue;
        }
        for cpu in 0..nr_cpu_ids_read() {
            let mask = unsafe { leaf_node_cpu_bit(rnp, cpu) };
            if unsafe { read_once(core::ptr::addr_of!((*rnp).expmask)) } & mask == 0 {
                continue;
            }
            ndetected = ndetected.wrapping_add(1);
            unsafe { cpumask_set_cpu(cpu, core::ptr::addr_of_mut!(rcu_exp_stall_cpumask)) };
            unsafe { _printk(b" %d\0".as_ptr().cast(), cpu) };
        }
    }
    unsafe {
        _printk(
            b" } %lu jiffies s: %lu root: %#lx\n\0".as_ptr().cast(),
            j.wrapping_sub(jiffies_start),
            read_once(core::ptr::addr_of!((*rcu_state_ptr()).expedited_sequence)),
            read_once(core::ptr::addr_of!((*rcu_get_root()).expmask)),
        )
    };
    if ndetected == 0 {
        unsafe { _printk(b"\x013INFO: Expedited stall ended before state dump start\n\0".as_ptr().cast()) };
    } else {
        for i in 0..(unsafe { read_once(core::ptr::addr_of!(rcu_num_nodes)) } as usize) {
            let rnp = unsafe { (*rcu_state_ptr()).node.as_mut_ptr().add(i) };
            if !unsafe { rcu_is_leaf_node(rnp) } {
                continue;
            }
            for cpu in 0..nr_cpu_ids_read() {
                let mask = unsafe { leaf_node_cpu_bit(rnp, cpu) };
                if unsafe { read_once(core::ptr::addr_of!((*rnp).expmask)) } & mask != 0 {
                    unsafe { dump_cpu_task(cpu) };
                }
            }
        }
    }
}

pub(crate) unsafe fn synchronize_rcu_expedited_wait() {
    let mut jiffies_stall = unsafe { crate::tree_stall::rcu_exp_jiffies_till_stall_check() };
    let jiffies_start = jiffies_read();
    loop {
        if unsafe { synchronize_rcu_expedited_wait_once(jiffies_stall as c_long) } {
            return;
        }
        if unsafe { crate::tree_stall::rcu_stall_is_suppressed() } {
            continue;
        }
        unsafe { write_once(core::ptr::addr_of_mut!(rcu_exp_stall_cpumask.bits[0]), 0) };
        unsafe { nbcon_cpu_emergency_enter() };
        let j = jiffies_read();
        unsafe { synchronize_rcu_expedited_stall(jiffies_start, j) };
        jiffies_stall = 3 * unsafe { crate::tree_stall::rcu_exp_jiffies_till_stall_check() } + 3;
        unsafe { nbcon_cpu_emergency_exit() };
        unsafe { crate::tree_stall::panic_on_rcu_stall(core::ptr::addr_of_mut!(rcu_exp_stall_cpumask)) };
    }
}

#[export_name = "rcu_exp_wait_wake"]
pub(crate) unsafe fn rcu_exp_wait_wake(s: c_ulong) {
    unsafe { synchronize_rcu_expedited_wait() };

    // Switch to wakeup mode while excluding the next GP, then end this one.
    unsafe { mutex_lock(core::ptr::addr_of_mut!((*rcu_state_ptr()).exp_wake_mutex)) };
    unsafe { rcu_exp_gp_seq_end() };

    for i in 0..(unsafe { read_once(core::ptr::addr_of!(rcu_num_nodes)) } as usize) {
        let rnp = unsafe { (*rcu_state_ptr()).node.as_mut_ptr().add(i) };
        if ulong_cmp_lt(unsafe { read_once(core::ptr::addr_of!((*rnp).exp_seq_rq)) }, s) {
            unsafe { spin_lock(core::ptr::addr_of_mut!((*rnp).exp_lock)) };
            if ulong_cmp_lt(unsafe { read_once(core::ptr::addr_of!((*rnp).exp_seq_rq)) }, s) {
                unsafe { write_once(core::ptr::addr_of_mut!((*rnp).exp_seq_rq), s) };
            }
            unsafe { spin_unlock(core::ptr::addr_of_mut!((*rnp).exp_lock)) };
        }
        smp_mb();
        let wq = unsafe { core::ptr::addr_of_mut!((*rnp).exp_wq[rcu_seq_ctr_wait_index(s)]) };
        unsafe { __wake_up(wq, TASK_INTERRUPTIBLE | TASK_UNINTERRUPTIBLE, 0, core::ptr::null_mut()) };
    }
    unsafe { mutex_unlock(core::ptr::addr_of_mut!((*rcu_state_ptr()).exp_wake_mutex)) };
}

pub(crate) unsafe fn rcu_exp_sel_wait_wake(s: c_ulong) {
    unsafe { sync_rcu_exp_select_cpus() };
    unsafe { rcu_exp_wait_wake(s) };
}

pub(crate) unsafe fn rcu_exp_need_qs() {
    let rdp = unsafe { rcu_data_this_cpu() };
    unsafe { write_once(core::ptr::addr_of_mut!((*rdp).cpu_no_qs.b.exp), 1) };
    // Store .exp before .rcu_urgent_qs.
    unsafe { smp_store_release(core::ptr::addr_of_mut!((*rdp).rcu_urgent_qs), true) };
    unsafe { set_need_resched_current() };
}

/// Remote IPI handler requesting or reporting an expedited QS.
#[export_name = "rcu_exp_handler"]
pub(crate) unsafe extern "C" fn rcu_exp_handler(_unused: *mut c_void) {
    let rdp = unsafe { rcu_data_this_cpu() };
    let rnp = unsafe { read_once(core::ptr::addr_of!((*rdp).mynode)) };
    let preempt_bh_enabled = (preempt_count() as c_ulong & (0xff | SOFTIRQ_MASK)) == 0;
    if unsafe { read_once(core::ptr::addr_of!((*rnp).expmask)) } & unsafe { read_once(core::ptr::addr_of!((*rdp).grpmask)) } == 0
        || unsafe { read_once(core::ptr::addr_of!((*rdp).cpu_no_qs.b.exp)) } != 0
    {
        return;
    }
    if unsafe { rcu_is_cpu_rrupt_from_idle() } || preempt_bh_enabled {
        unsafe { rcu_report_exp_rdp(rdp) };
        return;
    }
    unsafe { rcu_exp_need_qs() };
}

/// Brute-force expedited RCU grace period.
#[export_name = "synchronize_rcu_expedited"]
pub(crate) unsafe extern "C" fn synchronize_rcu_expedited() {
    if unsafe { crate::tree_core::rcu_blocking_is_gp() } {
        unsafe { crate::tree_core::rcu_poll_gp_seq_start_unlocked(core::ptr::addr_of_mut!((*rcu_state_ptr()).gp_seq_polled_exp_snap)) };
        unsafe { crate::tree_core::rcu_poll_gp_seq_end_unlocked(core::ptr::addr_of_mut!((*rcu_state_ptr()).gp_seq_polled_exp_snap)) };
        let flags = unsafe { local_irq_save() };
        let _warn_single_cpu = unsafe { num_online_cpus() } > 1;
        let seqp = core::ptr::addr_of_mut!((*rcu_state_ptr()).expedited_sequence);
        let old = unsafe { read_once(seqp) };
        unsafe { write_once(seqp, old.wrapping_add(1 << RCU_SEQ_CTR_SHIFT)) };
        unsafe { local_irq_restore(flags) };
        return;
    }

    if unsafe { rcu_gp_is_normal() } {
        unsafe { crate::tree_sync::synchronize_rcu_normal() };
        return;
    }

    let s = unsafe { rcu_exp_gp_seq_snap() };
    if unsafe { exp_funnel_lock(s) } {
        return;
    }

    let mut rew: RcuExpWork = zeroed_c_storage!();
    if unsafe { read_once(core::ptr::addr_of!(rcu_scheduler_active)) } == 1 || !unsafe { rcu_exp_worker_started() } {
        unsafe { rcu_exp_sel_wait_wake(s) };
    } else {
        unsafe { write_once(core::ptr::addr_of_mut!(rew.rew_s), s) };
        unsafe { synchronize_rcu_expedited_queue_work(core::ptr::addr_of_mut!(rew)) };
    }

    let rnp = rcu_get_root();
    let wq = unsafe { core::ptr::addr_of_mut!((*rnp).exp_wq[rcu_seq_ctr_wait_index(s)]) };
    unsafe { wait_event_sync_exp(wq, s) };
    unsafe { mutex_unlock(core::ptr::addr_of_mut!((*rcu_state_ptr()).exp_mutex)) };
    // In the upstream C function, `rew` is a function-scope object whose
    // storage remains reserved until synchronize_rcu_expedited() returns.
    // Rust/LLVM may otherwise end the local's lifetime at its last source use
    // and reuse those bytes for the wait-queue entry above while the
    // expedited-GP kthread still has the work item queued.  This volatile
    // completion-time anchor preserves the C object lifetime across the
    // asynchronous handoff; once sync_exp_work_done() has completed the worker
    // no longer writes the work object, so the added read is semantically
    // inert.  Keeping the anchor unconditional also avoids control-dependent
    // stack packing and tail duplication in LLVM's lowering.
    let _lifetime_anchor = unsafe { core::ptr::read_volatile(core::ptr::addr_of!(rew.rew_s)) };
}

/// Work-item that drives needed expedited GPs for the polling API.
#[export_name = "sync_rcu_do_polled_gp"]
pub(crate) unsafe extern "C" fn sync_rcu_do_polled_gp(wp: *mut bindings::work_struct) {
    let rnp = container_of!(wp, RcuNode, exp_poll_wq);
    let flags = unsafe { raw_spin_lock_irqsave(core::ptr::addr_of_mut!((*rnp).exp_poll_lock)) };
    let s = unsafe { read_once(core::ptr::addr_of!((*rnp).exp_seq_poll_rq)) };
    unsafe { write_once(core::ptr::addr_of_mut!((*rnp).exp_seq_poll_rq), crate::tree_sync::RCU_GET_STATE_COMPLETED) };
    unsafe { raw_spin_unlock_irqrestore(core::ptr::addr_of_mut!((*rnp).exp_poll_lock), flags) };
    if s == crate::tree_sync::RCU_GET_STATE_COMPLETED {
        return;
    }
    let mut i: c_int = 0;
    while !unsafe { crate::tree_sync::poll_state_synchronize_rcu(s) } {
        unsafe { synchronize_rcu_expedited() };
        if i == 10 || i == 20 {
            unsafe {
                _printk(
                    b"\x016sync_rcu_do_polled_gp: i = %d s = %lx gp_seq_polled = %lx\n\0".as_ptr().cast(),
                    i,
                    s,
                    read_once(core::ptr::addr_of!((*rcu_state_ptr()).gp_seq_polled)),
                )
            };
        }
        i = i.wrapping_add(1);
    }
    let flags = unsafe { raw_spin_lock_irqsave(core::ptr::addr_of_mut!((*rnp).exp_poll_lock)) };
    let s2 = unsafe { read_once(core::ptr::addr_of!((*rnp).exp_seq_poll_rq)) };
    if unsafe { crate::tree_sync::poll_state_synchronize_rcu(s2) } {
        unsafe { write_once(core::ptr::addr_of_mut!((*rnp).exp_seq_poll_rq), crate::tree_sync::RCU_GET_STATE_COMPLETED) };
    }
    unsafe { raw_spin_unlock_irqrestore(core::ptr::addr_of_mut!((*rnp).exp_poll_lock), flags) };
}

/// Snapshot normal state and ensure that an expedited GP is underway.
#[export_name = "start_poll_synchronize_rcu_expedited"]
pub(crate) unsafe extern "C" fn start_poll_synchronize_rcu_expedited() -> c_ulong {
    let s = unsafe { crate::tree_sync::get_state_synchronize_rcu() };
    let rdp = unsafe { rcu_data_cpu(raw_smp_processor_id()) };
    let rnp = unsafe { read_once(core::ptr::addr_of!((*rdp).mynode)) };
    let invoked = unsafe { crate::tree_core::rcu_init_invoked() };
    let mut flags = 0;
    if invoked {
        flags = unsafe { raw_spin_lock_irqsave(core::ptr::addr_of_mut!((*rnp).exp_poll_lock)) };
    }
    if !unsafe { crate::tree_sync::poll_state_synchronize_rcu(s) } && invoked {
        unsafe { write_once(core::ptr::addr_of_mut!((*rnp).exp_seq_poll_rq), s) };
        unsafe { queue_work_on(2, read_once(core::ptr::addr_of!(rcu_gp_wq)), core::ptr::addr_of_mut!((*rnp).exp_poll_wq)) };
    }
    if invoked {
        unsafe { raw_spin_unlock_irqrestore(core::ptr::addr_of_mut!((*rnp).exp_poll_lock), flags) };
    }
    s
}

/// Full-state variant of start_poll_synchronize_rcu_expedited().
#[export_name = "start_poll_synchronize_rcu_expedited_full"]
pub(crate) unsafe extern "C" fn start_poll_synchronize_rcu_expedited_full(gsp: *mut bindings::rcu_gp_seq) {
    unsafe { crate::tree_sync::get_state_synchronize_rcu_full(gsp) };
    unsafe { start_poll_synchronize_rcu_expedited() };
}

/// Conditionally wait for an expedited grace period.
#[export_name = "cond_synchronize_rcu_expedited"]
pub(crate) unsafe extern "C" fn cond_synchronize_rcu_expedited(oldstate: c_ulong) {
    if !unsafe { crate::tree_sync::poll_state_synchronize_rcu(oldstate) } {
        unsafe { synchronize_rcu_expedited() };
    }
}

/// Full-state conditional expedited wait.
#[export_name = "cond_synchronize_rcu_expedited_full"]
pub(crate) unsafe extern "C" fn cond_synchronize_rcu_expedited_full(gsp: *mut bindings::rcu_gp_seq) {
    if !unsafe { crate::tree_sync::poll_state_synchronize_rcu_full(gsp) } {
        unsafe { synchronize_rcu_expedited() };
    }
}
