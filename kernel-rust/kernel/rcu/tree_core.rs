// SPDX-License-Identifier: GPL-2.0
//! Core tree-RCU state machine: grace-period startup, quiescent-state
//! reporting, callback acceleration/advancement/invocation, the grace-period
//! and per-CPU kthreads, the scheduler-clock interrupt handler, CPU hotplug,
//! and miscellaneous exported interfaces, translated from `kernel/rcu/tree.c`
//! in the active configuration.

use kernel::bindings;
use kernel::ffi::{c_char, c_int, c_long, c_uint, c_ulong, c_void};

use crate::tree_abi::*;
use crate::tree_plugin::{
    rcu_gpnum_ovf, rcu_rdp_cpu_online, rcu_rdp_is_offloaded, rcu_watching_snap_recheck,
    rcu_watching_snap_save,
};

pub(crate) const RCU_SCHEDULER_INACTIVE: c_int = 0;
pub(crate) const RCU_SCHEDULER_INIT: c_int = 1;
pub(crate) const RCU_SCHEDULER_RUNNING: c_int = 2;
pub(crate) const DEFAULT_MAX_RCU_BLIMIT: c_long = 10000;
pub(crate) const DEFAULT_RCU_QOVLD_MULT: c_long = 2;
pub(crate) const WQ_MEM_RECLAIM: c_uint = 0x8;
pub(crate) const WQ_PERCPU: c_uint = 0x100;
pub(crate) const WQ_UNBOUND: c_uint = 0x2;
pub(crate) const RCU_NEXT_TAIL: usize = 2;

/// Is a grace period in progress for rcu_state?
///
/// Exact upstream composition: the low bits of the root node's sequence
/// number say whether a grace period is in progress.
#[inline(always)]
pub(crate) unsafe fn rcu_gp_in_progress() -> bool {
    rcu_seq_state(unsafe { rcu_seq_current(core::ptr::addr_of_mut!((*rcu_state_ptr()).gp_seq)) }) != 0
}

/// Has rcu_init() been invoked far enough to make the rcu_node locks safe?
/// Upstream keys this predicate to the number of prepared CPUs, not to the
/// later rcu_scheduler_active transition.
#[inline(always)]
pub(crate) unsafe fn rcu_init_invoked() -> bool {
    (unsafe { read_once(core::ptr::addr_of!((*rcu_state_ptr()).n_online_cpus)) }) != 0
}

/// Return the number of callbacks on the specified CPU.
#[export_name = "rcu_get_n_cbs_cpu"]
pub(crate) unsafe fn rcu_get_n_cbs_cpu(cpu: c_int) -> c_long {
    let rdp = unsafe { rcu_data_cpu(cpu) };
    if unsafe { rcu_segcblist_is_enabled(core::ptr::addr_of!((*rdp).cblist)) } {
        return unsafe { rcu_segcblist_n_cbs(core::ptr::addr_of!((*rdp).cblist)) };
    }
    0
}

/// Return the number of RCU GPs completed thus far for debug & stats.
#[export_name = "rcu_get_gp_seq"]
pub(crate) unsafe extern "C" fn rcu_get_gp_seq() -> c_ulong {
    unsafe { read_once(core::ptr::addr_of!((*rcu_state_ptr()).gp_seq)) }
}

/// Return the number of RCU expedited batches completed thus far.
#[export_name = "rcu_exp_batches_completed"]
pub(crate) unsafe extern "C" fn rcu_exp_batches_completed() -> c_ulong {
    unsafe { read_once(core::ptr::addr_of!((*rcu_state_ptr()).expedited_sequence)) }
}

/// Send along grace-period-related data for rcutorture diagnostics.
#[export_name = "rcutorture_get_gp_data"]
pub(crate) unsafe extern "C" fn rcutorture_get_gp_data(flags: *mut c_int, gp_seq: *mut c_ulong) {
    unsafe {
        *flags = read_once(core::ptr::addr_of!((*rcu_state_ptr()).gp_flags)) as c_int;
        *gp_seq = rcu_seq_current(core::ptr::addr_of_mut!((*rcu_state_ptr()).gp_seq));
    }
}

/// Gather grace-period sequence numbers for rcutorture diagnostics.
#[export_name = "rcutorture_gather_gp_seqs"]
pub(crate) unsafe extern "C" fn rcutorture_gather_gp_seqs() -> u64 {
    ((unsafe { read_once(core::ptr::addr_of!((*rcu_state_ptr()).gp_seq)) } as u64 & 0xffff) << 40)
        | ((unsafe { read_once(core::ptr::addr_of!((*rcu_state_ptr()).expedited_sequence)) } as u64 & 0xffffff) << 16)
        | (unsafe { read_once(core::ptr::addr_of!((*rcu_state_ptr()).gp_seq_polled)) } as u64 & 0xffff)
}

/// Format grace-period sequence numbers for rcutorture diagnostics.
#[export_name = "rcutorture_format_gp_seqs"]
pub(crate) unsafe extern "C" fn rcutorture_format_gp_seqs(seqs: u64, cp: *mut c_char, len: usize) {
    let egp = ((seqs >> 16) & 0xffffff) as c_uint;
    let ggp = ((seqs >> 40) & 0xffff) as c_uint;
    let pgp = (seqs & 0xffff) as c_uint;
    unsafe {
        snprintf(
            cp,
            len,
            b"g%04x:e%06x:p%04x\0".as_ptr().cast(),
            ggp,
            egp,
            pgp,
        )
    };
}

/// Set the number of grace periods of lag for the gpwrap counter.
#[export_name = "rcu_set_gpwrap_lag"]
pub(crate) unsafe extern "C" fn rcu_set_gpwrap_lag(lag_gps: c_ulong) {
    // A zero request restores the boot-time default rather than being ignored.
    let lag_seq_count = if lag_gps == 0 {
        ULONG_MAX / 4
    } else {
        lag_gps.wrapping_shl(RCU_SEQ_CTR_SHIFT as u32)
    };
    unsafe { write_once(core::ptr::addr_of_mut!(seq_gpwrap_lag), lag_seq_count) };
}

// ---- Module parameter setters for the fqs scan intervals -------------------

/// Make sure that we give the grace-period kthread time to detect any
/// idle CPUs before taking active measures to force quiescent states.
#[export_name = "adjust_jiffies_till_sched_qs"]
pub(crate) unsafe fn adjust_jiffies_till_sched_qs() {
    // If jiffies_till_sched_qs was specified, respect the request.
    if unsafe { read_once(core::ptr::addr_of!(jiffies_till_sched_qs)) } != ULONG_MAX {
        unsafe {
            write_once(
                core::ptr::addr_of_mut!(jiffies_to_sched_qs),
                read_once(core::ptr::addr_of!(jiffies_till_sched_qs)),
            )
        };
        return;
    }
    // Otherwise, set to third fqs scan, but bound below on large system.
    let mut j = unsafe { read_once(core::ptr::addr_of!(jiffies_till_first_fqs)) }
        .wrapping_add(2usize.wrapping_mul(unsafe { read_once(core::ptr::addr_of!(jiffies_till_next_fqs)) }));
    let lower = HZ / 10 + (nr_cpu_ids_read() as c_ulong) / RCU_JIFFIES_FQS_DIV;
    if j < lower {
        j = lower;
    }
    unsafe {
        _printk(
            b"\x016rcu: RCU calculated value of scheduler-enlistment delay is %ld jiffies.\n\0".as_ptr().cast(),
            j,
        );
        write_once(core::ptr::addr_of_mut!(jiffies_to_sched_qs), j);
    }
}

/// kernel_param setter for rcutree.jiffies_till_first_fqs.
#[export_name = "param_set_first_fqs_jiffies"]
pub(crate) unsafe extern "C" fn param_set_first_fqs_jiffies(
    val: *const c_char,
    kp: *const bindings::kernel_param,
) -> c_int {
    let mut j: c_ulong = 0;
    let ret = unsafe { kstrtoull(val, 0, core::ptr::addr_of_mut!(j) as *mut u64) };
    if ret == 0 {
        let arg = unsafe { (*kp).__bindgen_anon_1.arg } as *mut c_ulong;
        let clipped = if j > HZ { HZ } else { j };
        unsafe { write_once(arg, clipped) };
        unsafe { adjust_jiffies_till_sched_qs() };
    }
    ret
}

/// kernel_param setter for rcutree.jiffies_till_next_fqs.
#[export_name = "param_set_next_fqs_jiffies"]
pub(crate) unsafe extern "C" fn param_set_next_fqs_jiffies(
    val: *const c_char,
    kp: *const bindings::kernel_param,
) -> c_int {
    let mut j: c_ulong = 0;
    let ret = unsafe { kstrtoull(val, 0, core::ptr::addr_of_mut!(j) as *mut u64) };
    if ret == 0 {
        let arg = unsafe { (*kp).__bindgen_anon_1.arg } as *mut c_ulong;
        // clamp_val(j, 1, HZ)
        let mut v = j;
        if v < 1 {
            v = 1;
        }
        if v > HZ {
            v = HZ;
        }
        unsafe { write_once(arg, v) };
        unsafe { adjust_jiffies_till_sched_qs() };
    }
    ret
}

// ---- Grace-period startup machinery -----------------------------------------

/// Start the specified grace period, as needed to handle newly arrived
/// callbacks.  The caller must hold rnp_start's ->lock.
///
/// Returns true if the GP thread needs to be awakened else false.
#[export_name = "rcu_start_this_gp"]
pub(crate) unsafe fn rcu_start_this_gp(
    rnp_start: *mut RcuNode,
    rdp: *mut RcuData,
    gp_seq_req: c_ulong,
) -> bool {
    let mut ret = false;
    let mut rnp = rnp_start;

    // Use funnel locking to either acquire the root rcu_node structure's
    // lock or bail out if the need for this grace period has already been
    // recorded -- or if that grace period has in fact already started.
    // Note that rnp_start->lock must not be released.
    //
    // CONFIG_RCU_TRACE is off, so trace_rcu_this_gp() compiles to nothing.
    loop {
        if rnp != rnp_start {
            unsafe { raw_spin_lock(core::ptr::addr_of_mut!((*rnp).lock)) };
        }
        if ulong_cmp_ge(
            unsafe { read_once(core::ptr::addr_of!((*rnp).gp_seq_needed)) },
            gp_seq_req,
        ) || unsafe { rcu_seq_started(core::ptr::addr_of_mut!((*rnp).gp_seq), gp_seq_req) }
            || (rnp != rnp_start
                && rcu_seq_state(unsafe { rcu_seq_current(core::ptr::addr_of_mut!((*rnp).gp_seq)) }) != 0)
        {
            // "Prestarted": bail to unlock_out.
            break;
        }
        unsafe { write_once(core::ptr::addr_of_mut!((*rnp).gp_seq_needed), gp_seq_req) };
        if rcu_seq_state(unsafe { rcu_seq_current(core::ptr::addr_of_mut!((*rnp).gp_seq)) }) != 0 {
            // We just marked the leaf or internal node, and a grace period
            // is in progress, which means that rcu_gp_cleanup() will see
            // the marking.  Bail to reduce contention.  ("Startedleaf")
            break;
        }
        let parent = unsafe { read_once(core::ptr::addr_of!((*rnp).parent)) };
        if rnp != rnp_start && !parent.is_null() {
            unsafe { raw_spin_unlock(core::ptr::addr_of_mut!((*rnp).lock)) };
        }
        if parent.is_null() {
            // At root, and perhaps also leaf.  If a GP is already in
            // progress, just leave ("Startedleafroot"); otherwise start one.
            if !unsafe { rcu_gp_in_progress() } {
                // "Startedroot"
                unsafe {
                    write_once(
                        core::ptr::addr_of_mut!((*rcu_state_ptr()).gp_flags),
                        read_once(core::ptr::addr_of!((*rcu_state_ptr()).gp_flags)) | RCU_GP_FLAG_INIT,
                    );
                    write_once(core::ptr::addr_of_mut!((*rcu_state_ptr()).gp_req_activity), jiffies_read());
                }
                if !unsafe { read_once(core::ptr::addr_of!((*rcu_state_ptr()).gp_kthread)) }.is_null() {
                    // trace_rcu_grace_period("newreq") compiles out.
                    ret = true; // Caller must wake GP kthread.
                }
                // "NoGPkthread" falls through to unlock_out with ret=false.
            }
            break;
        }
        rnp = parent;
    }

    // unlock_out: Push furthest requested GP to leaf node and rcu_data.
    if ulong_cmp_lt(gp_seq_req, unsafe { read_once(core::ptr::addr_of!((*rnp).gp_seq_needed)) }) {
        let needed = unsafe { read_once(core::ptr::addr_of!((*rnp).gp_seq_needed)) };
        unsafe {
            write_once(core::ptr::addr_of_mut!((*rnp_start).gp_seq_needed), needed);
            write_once(core::ptr::addr_of_mut!((*rdp).gp_seq_needed), needed);
        }
    }
    if rnp != rnp_start {
        unsafe { raw_spin_unlock(core::ptr::addr_of_mut!((*rnp).lock)) };
    }
    ret
}

/// Clean up any old requests for the just-ended grace period.  Also return
/// whether any additional grace periods have been requested.
pub(crate) unsafe fn rcu_future_gp_cleanup(rnp: *mut RcuNode) -> bool {
    let needmore = ulong_cmp_lt(
        unsafe { read_once(core::ptr::addr_of!((*rnp).gp_seq)) },
        unsafe { read_once(core::ptr::addr_of!((*rnp).gp_seq_needed)) },
    );
    if !needmore {
        // Avoid counter wrap.
        let cur = unsafe { read_once(core::ptr::addr_of!((*rnp).gp_seq)) };
        unsafe { write_once(core::ptr::addr_of_mut!((*rnp).gp_seq_needed), cur) };
    }
    needmore
}

/// Awaken the grace-period kthread, exactly as upstream conditions it.
#[export_name = "rcu_gp_kthread_wake"]
pub(crate) unsafe fn rcu_gp_kthread_wake() {
    let t = unsafe { read_once(core::ptr::addr_of!((*rcu_state_ptr()).gp_kthread)) };

    if (current() == t && !in_hardirq() && !in_serving_softirq())
        || unsafe { read_once(core::ptr::addr_of!((*rcu_state_ptr()).gp_flags)) } == 0
        || t.is_null()
    {
        return;
    }
    unsafe {
        write_once(core::ptr::addr_of_mut!((*rcu_state_ptr()).gp_wake_time), jiffies_read());
        let seq = read_once(core::ptr::addr_of!((*rcu_state_ptr()).gp_seq));
        write_once(core::ptr::addr_of_mut!((*rcu_state_ptr()).gp_wake_seq), seq);
        swake_up_one(core::ptr::addr_of_mut!((*rcu_state_ptr()).gp_wq));
    }
}

/// If there is room, assign a ->gp_seq number to any callbacks on this
/// CPU that have not already been assigned.  The caller must hold
/// rnp->lock with interrupts disabled.
#[export_name = "rcu_accelerate_cbs"]
pub(crate) unsafe fn rcu_accelerate_cbs(rnp: *mut RcuNode, rdp: *mut RcuData) -> bool {
    let mut ret = false;

    // If no pending (not yet ready to invoke) callbacks, nothing to do.
    if !unsafe { rcu_segcblist_pend_cbs(core::ptr::addr_of_mut!((*rdp).cblist)) } {
        return false;
    }

    // Callbacks are often registered with incomplete grace-period
    // information.  RCU makes a conservative estimate of the grace period
    // number at which a given callback will become ready to invoke.
    let mut gs: bindings::rcu_gp_seq = zeroed_c_storage!();
    unsafe { crate::tree_sync::get_state_synchronize_rcu_full(core::ptr::addr_of_mut!(gs)) };
    if unsafe {
        rcu_segcblist_accelerate(
            core::ptr::addr_of_mut!((*rdp).cblist),
            core::ptr::addr_of_mut!(gs),
        )
    } {
        ret = unsafe { rcu_start_this_gp(rnp, rdp, read_once(core::ptr::addr_of!(gs.norm))) };
    }

    ret
}

/// Similar to rcu_accelerate_cbs(), but does not require that the leaf
/// rcu_node structure's ->lock be held.
#[export_name = "rcu_accelerate_cbs_unlocked"]
pub(crate) unsafe fn rcu_accelerate_cbs_unlocked(rnp: *mut RcuNode, rdp: *mut RcuData) {
    let mut gs: bindings::rcu_gp_seq = zeroed_c_storage!();
    unsafe { crate::tree_sync::get_state_synchronize_rcu_full(core::ptr::addr_of_mut!(gs)) };
    if !unsafe { read_once(core::ptr::addr_of!((*rdp).gpwrap)) }
        && ulong_cmp_ge(
            unsafe { read_once(core::ptr::addr_of!((*rdp).gp_seq_needed)) },
            unsafe { read_once(core::ptr::addr_of!(gs.norm)) },
        )
    {
        // Old request still live, so mark recent callbacks.
        unsafe {
            rcu_segcblist_accelerate(
                core::ptr::addr_of_mut!((*rdp).cblist),
                core::ptr::addr_of_mut!(gs),
            )
        };
        return;
    }
    unsafe { raw_spin_lock(core::ptr::addr_of_mut!((*rnp).lock)) }; // irqs already disabled.
    let needwake = unsafe { rcu_accelerate_cbs(rnp, rdp) };
    unsafe { raw_spin_unlock(core::ptr::addr_of_mut!((*rnp).lock)) }; // irqs remain disabled.
    if needwake {
        unsafe { rcu_gp_kthread_wake() };
    }
}

/// Move any callbacks whose grace period has completed to the
/// RCU_DONE_TAIL sublist, then compact the remaining sublists and
/// assign ->gp_seq[] state to any callbacks in the RCU_NEXT_TAIL
/// sublist.  Returns true if the RCU grace-period kthread needs
/// to be awakened.  The caller must hold rnp->lock with irqs disabled.
#[export_name = "rcu_advance_cbs"]
pub(crate) unsafe fn rcu_advance_cbs(rnp: *mut RcuNode, rdp: *mut RcuData) -> bool {
    // If no pending (not yet ready to invoke) callbacks, nothing to do.
    if !unsafe { rcu_segcblist_pend_cbs(core::ptr::addr_of_mut!((*rdp).cblist)) } {
        return false;
    }

    // Find all callbacks whose grace periods have completed (either
    // normal or expedited) and put them into the RCU_DONE_TAIL sublist.
    unsafe { rcu_segcblist_advance(core::ptr::addr_of_mut!((*rdp).cblist)) };

    // Classify any remaining callbacks.
    unsafe { rcu_accelerate_cbs(rnp, rdp) }
}

/// Move and classify callbacks, but only if doing so won't require
/// that the RCU grace-period kthread be awakened.
pub(crate) unsafe fn rcu_advance_cbs_nowake(rnp: *mut RcuNode, rdp: *mut RcuData) {
    if rcu_seq_state(unsafe { rcu_seq_current(core::ptr::addr_of_mut!((*rnp).gp_seq)) }) == 0
        || !unsafe { raw_spin_trylock(core::ptr::addr_of_mut!((*rnp).lock)) }
    {
        return;
    }
    // The grace period cannot end while we hold the rcu_node lock.
    if rcu_seq_state(unsafe { rcu_seq_current(core::ptr::addr_of_mut!((*rnp).gp_seq)) }) != 0 {
        let woke = unsafe { rcu_advance_cbs(rnp, rdp) };
        if woke {
            // WARN_ON_ONCE(rcu_advance_cbs(...)) -- diagnostic-only edge.
        }
    }
    unsafe { raw_spin_unlock(core::ptr::addr_of_mut!((*rnp).lock)) };
}

/// CONFIG_RCU_STRICT_GRACE_PERIOD is off, so this is a compile-time no-op.
#[inline(always)]
pub(crate) unsafe fn rcu_strict_gp_check_qs() {}

/// Update CPU-local rcu_data state to record the beginnings and ends of
/// grace periods.  The caller must hold the ->lock of the leaf rcu_node
/// structure corresponding to the current CPU, and must have irqs disabled.
/// Returns true if the grace-period kthread needs to be awakened.
#[export_name = "__note_gp_changes"]
pub(crate) unsafe fn __note_gp_changes(rnp: *mut RcuNode, rdp: *mut RcuData) -> bool {
    let mut ret = false;
    let offloaded = unsafe { rcu_rdp_is_offloaded(rdp) };

    if unsafe { read_once(core::ptr::addr_of!((*rdp).gp_seq)) } == unsafe { read_once(core::ptr::addr_of!((*rnp).gp_seq)) } {
        return false; // Nothing to do.
    }

    // Handle the ends of any preceding grace periods first.
    if rcu_seq_completed_gp(
        unsafe { read_once(core::ptr::addr_of!((*rdp).gp_seq)) },
        unsafe { read_once(core::ptr::addr_of!((*rnp).gp_seq)) },
    ) || unsafe { read_once(core::ptr::addr_of!((*rdp).gpwrap)) }
    {
        if !offloaded {
            ret = unsafe { rcu_advance_cbs(rnp, rdp) }; // Advance CBs.
        }
        unsafe { write_once(core::ptr::addr_of_mut!((*rdp).core_needs_qs), false) };
    } else {
        if !offloaded {
            ret = unsafe { rcu_accelerate_cbs(rnp, rdp) }; // Recent CBs.
        }
        if unsafe { read_once(core::ptr::addr_of!((*rdp).core_needs_qs)) } {
            let v = (unsafe { read_once(core::ptr::addr_of!((*rnp).qsmask)) }
                & unsafe { read_once(core::ptr::addr_of!((*rdp).grpmask)) }) != 0;
            unsafe { write_once(core::ptr::addr_of_mut!((*rdp).core_needs_qs), v) };
        }
    }

    // Now handle the beginnings of any new-to-this-CPU grace periods.
    if rcu_seq_new_gp(
        unsafe { read_once(core::ptr::addr_of!((*rdp).gp_seq)) },
        unsafe { read_once(core::ptr::addr_of!((*rnp).gp_seq)) },
    ) || unsafe { read_once(core::ptr::addr_of!((*rdp).gpwrap)) }
    {
        // If the current grace period is waiting for this CPU, set up to
        // detect a quiescent state, otherwise don't go looking for one.
        let need_qs = (unsafe { read_once(core::ptr::addr_of!((*rnp).qsmask)) }
            & unsafe { read_once(core::ptr::addr_of!((*rdp).grpmask)) }) != 0;
        unsafe {
            (*rdp).cpu_no_qs.b.norm = need_qs as u8;
            write_once(core::ptr::addr_of_mut!((*rdp).core_needs_qs), need_qs);
            crate::tree_stall::zero_cpu_stall_ticks(rdp);
        }
    }
    // Remember new grace-period state.
    let npseq = unsafe { read_once(core::ptr::addr_of!((*rnp).gp_seq)) };
    unsafe { write_once(core::ptr::addr_of_mut!((*rdp).gp_seq), npseq) };
    if ulong_cmp_lt(
        unsafe { read_once(core::ptr::addr_of!((*rdp).gp_seq_needed)) },
        unsafe { read_once(core::ptr::addr_of!((*rnp).gp_seq_needed)) },
    ) || unsafe { read_once(core::ptr::addr_of!((*rdp).gpwrap)) }
    {
        let needed = unsafe { read_once(core::ptr::addr_of!((*rnp).gp_seq_needed)) };
        unsafe { write_once(core::ptr::addr_of_mut!((*rdp).gp_seq_needed), needed) };
    }
    // CONFIG_PROVE_RCU is off, so no last_sched_clock update here.
    unsafe { write_once(core::ptr::addr_of_mut!((*rdp).gpwrap), false) };
    unsafe { rcu_gpnum_ovf(rnp, rdp) };
    ret
}

/// Lockless-probe wrapper of __note_gp_changes().
#[export_name = "note_gp_changes"]
pub(crate) unsafe fn note_gp_changes(rdp: *mut RcuData) {
    let flags = unsafe { local_irq_save() };
    let rnp = unsafe { read_once(core::ptr::addr_of!((*rdp).mynode)) };
    if (unsafe { read_once(core::ptr::addr_of!((*rdp).gp_seq)) }
        == unsafe { rcu_seq_current(core::ptr::addr_of_mut!((*rnp).gp_seq)) }
        && !unsafe { read_once(core::ptr::addr_of!((*rdp).gpwrap)) })
        || !unsafe { raw_spin_trylock(core::ptr::addr_of_mut!((*rnp).lock)) }
    {
        unsafe { local_irq_restore(flags) };
        return;
    }
    let needwake = unsafe { __note_gp_changes(rnp, rdp) };
    unsafe { raw_spin_unlock_irqrestore(core::ptr::addr_of_mut!((*rnp).lock), flags) };
    unsafe { rcu_strict_gp_check_qs() };
    if needwake {
        unsafe { rcu_gp_kthread_wake() };
    }
}

/// Register a counter to suppress debugging grace-period delays.
#[export_name = "rcu_gp_slow_register"]
pub(crate) unsafe extern "C" fn rcu_gp_slow_register(rgssp: *mut bindings::atomic_t) {
    // WARN_ON_ONCE(rcu_gp_slow_suppress) is a diagnostic-only edge.
    unsafe { write_once(core::ptr::addr_of_mut!(rcu_gp_slow_suppress), rgssp) };
}

/// Unregister a counter, with NULL for not caring which.
#[export_name = "rcu_gp_slow_unregister"]
pub(crate) unsafe extern "C" fn rcu_gp_slow_unregister(_rgssp: *mut bindings::atomic_t) {
    unsafe { write_once(core::ptr::addr_of_mut!(rcu_gp_slow_suppress), core::ptr::null_mut()) };
}

#[inline(always)]
pub(crate) unsafe fn rcu_gp_slow_is_suppressed() -> bool {
    let rgssp = unsafe { read_once(core::ptr::addr_of!(rcu_gp_slow_suppress)) };
    !rgssp.is_null() && unsafe { atomic_read(rgssp) } != 0
}

/// Sleep for the specified delay if grace-period delays are not suppressed
/// and the grace-period counter hits the exact modulo edge.
#[export_name = "rcu_gp_slow"]
pub(crate) unsafe fn rcu_gp_slow(delay: c_int) {
    if !unsafe { rcu_gp_slow_is_suppressed() }
        && delay > 0
        && {
            let denom = (unsafe { read_once(core::ptr::addr_of!(rcu_num_nodes)) } as c_ulong)
                .wrapping_mul(PER_RCU_NODE_PERIOD)
                .wrapping_mul(delay as c_ulong);
            rcu_seq_ctr(unsafe { read_once(core::ptr::addr_of!((*rcu_state_ptr()).gp_seq)) })
                .checked_rem(denom)
                == Some(0)
        }
    {
        unsafe { schedule_timeout_idle(delay as c_long) };
    }
}

/// Allow rcutorture to stall the grace-period kthread.
///
/// CONFIG_RCU_TORTURE_TEST is off in the active configuration, so the write
/// never happens; the function still exists with its exact interface.
#[export_name = "rcu_gp_set_torture_wait"]
pub(crate) unsafe extern "C" fn rcu_gp_set_torture_wait(_duration: c_int) {}

/// Actually implement the aforementioned wait.  Compiled to nothing active.
#[inline(always)]
pub(crate) unsafe fn rcu_gp_torture_wait() {}

/// Handler for on_each_cpu() to invoke the target CPU's RCU core processing.
pub(crate) unsafe extern "C" fn rcu_strict_gp_boundary(_unused: *mut c_void) {
    unsafe { invoke_rcu_core() };
}

// ---- Polled grace-period sequence-number interfaces -------------------------

/// Make the polled API aware of the beginning of a grace period.
#[export_name = "rcu_poll_gp_seq_start"]
pub(crate) unsafe fn rcu_poll_gp_seq_start(snap: *mut c_ulong) {
    // If RCU was idle, note beginning of GP.
    if rcu_seq_state(unsafe { read_once(core::ptr::addr_of!((*rcu_state_ptr()).gp_seq_polled)) }) == 0 {
        unsafe { rcu_seq_start(core::ptr::addr_of_mut!((*rcu_state_ptr()).gp_seq_polled)) };
    }

    // Either way, record current state.
    let v = unsafe { read_once(core::ptr::addr_of!((*rcu_state_ptr()).gp_seq_polled)) };
    unsafe { write_once(snap, v) };
}

/// Make the polled API aware of the end of a grace period.
#[export_name = "rcu_poll_gp_seq_end"]
pub(crate) unsafe fn rcu_poll_gp_seq_end(snap: *mut c_ulong) {
    // If the previously noted GP is still in effect, record the end of
    // that GP.  Either way, zero counter to avoid counter-wrap problems.
    let s = unsafe { read_once(snap) };
    if s != 0 && s == unsafe { read_once(core::ptr::addr_of!((*rcu_state_ptr()).gp_seq_polled)) } {
        unsafe {
            rcu_seq_end(core::ptr::addr_of_mut!((*rcu_state_ptr()).gp_seq_polled));
            write_once(core::ptr::addr_of_mut!((*rcu_state_ptr()).gp_seq_polled_snap), 0);
            write_once(core::ptr::addr_of_mut!((*rcu_state_ptr()).gp_seq_polled_exp_snap), 0);
        }
    } else {
        unsafe { write_once(snap, 0) };
    }
}

/// Make the polled API aware of the beginning of a grace period, but
/// where caller does not hold the root rcu_node structure's lock.
#[export_name = "rcu_poll_gp_seq_start_unlocked"]
pub(crate) unsafe fn rcu_poll_gp_seq_start_unlocked(snap: *mut c_ulong) {
    let rnp = rcu_get_root();
    let mut flags: c_ulong = 0;

    let invoked = unsafe { rcu_init_invoked() };
    if invoked {
        unsafe { flags = raw_spin_lock_irqsave(core::ptr::addr_of_mut!((*rnp).lock)) };
    }
    unsafe { rcu_poll_gp_seq_start(snap) };
    if invoked {
        unsafe { raw_spin_unlock_irqrestore(core::ptr::addr_of_mut!((*rnp).lock), flags) };
    }
}

/// Make the polled API aware of the end of a grace period, but where
/// caller does not hold the root rcu_node structure's lock.
#[export_name = "rcu_poll_gp_seq_end_unlocked"]
pub(crate) unsafe fn rcu_poll_gp_seq_end_unlocked(snap: *mut c_ulong) {
    let rnp = rcu_get_root();
    let mut flags: c_ulong = 0;

    let invoked = unsafe { rcu_init_invoked() };
    if invoked {
        unsafe { flags = raw_spin_lock_irqsave(core::ptr::addr_of_mut!((*rnp).lock)) };
    }
    unsafe { rcu_poll_gp_seq_end(snap) };
    if invoked {
        unsafe { raw_spin_unlock_irqrestore(core::ptr::addr_of_mut!((*rnp).lock), flags) };
    }
}

/// Can the grace period be trivially vacuous in the current state?
///
/// Exact upstream predicate: RCU is blocking grace periods only when the
/// scheduler is fully active and either RCU is not idle or this CPU has
/// been fully online at some point.
pub(crate) unsafe fn rcu_blocking_is_gp() -> bool {
    // During early boot, any blocking grace-period wait automatically
    // implies a grace period.  might_sleep() compiles out without debug
    // support, leaving exactly the active/inactive test.
    if unsafe { read_once(core::ptr::addr_of!(rcu_scheduler_active)) } != RCU_SCHEDULER_INACTIVE {
        return false;
    }
    true
}

/// Invoke the RCU core processing for the current CPU, either via softirq
/// or via the rcuc kthread, exactly as upstream selects.
#[export_name = "invoke_rcu_core"]
pub(crate) unsafe fn invoke_rcu_core() {
    if !unsafe { cpu_online(smp_processor_id()) } {
        return;
    }
    if unsafe { read_once(core::ptr::addr_of!(use_softirq)) } {
        unsafe { raise_softirq(RCU_SOFTIRQ as c_uint) };
    } else {
        unsafe { invoke_rcu_core_kthread() };
    }
}

/// Wake up this CPU's rcuc kthread to do RCU core processing.
pub(crate) unsafe fn invoke_rcu_core_kthread() {
    let rdp = unsafe { rcu_data_this_cpu() };
    let flags = unsafe { local_irq_save() };
    unsafe { write_once(core::ptr::addr_of_mut!((*rdp).rcu_cpu_has_work), 1) };
    let t = unsafe { read_once(core::ptr::addr_of!((*rdp).rcu_cpu_kthread_task)) };
    if !t.is_null() && t != unsafe { current() } {
        let status = unsafe { read_once(core::ptr::addr_of!((*rdp).rcu_cpu_kthread_status)) };
        unsafe { rcu_wake_cond(t, status as c_int) };
    }
    unsafe { local_irq_restore(flags) };
}

/// If the thread is yielding, only wake it when this is invoked from idle.
pub(crate) unsafe fn rcu_wake_cond(t: *mut bindings::task_struct, status: c_int) {
    if !t.is_null()
        && (status != RCU_KTHREAD_YIELDING as c_int || unsafe { is_idle_task(current()) })
    {
        unsafe { wake_up_process(t) };
    }
}

// ---- Grace-period kthread machinery -----------------------------------------

/// Report potential quiescent states to RCU and the scheduler.
///
/// Exact active-config composition: clear current's tasks holdout if set,
/// then a compiled-out cond_resched() edge.
#[export_name = "cond_resched_tasks_rcu_qs"]
pub(crate) unsafe fn cond_resched_tasks_rcu_qs() {
    unsafe { rcu_tasks_qs_inline(current(), false) };
    // _cond_resched() is a compile-time no-op in the active configuration.
}

/// Inline `signal_pending()` composition as instantiated by the oracle's
/// compiler clone.  The result is used only by compiled-away WARN_ON() edges
/// in this configuration, but the volatile task-state reads still occur.
#[export_name = "signal_pending.isra.0"]
pub(crate) unsafe extern "C" fn signal_pending_isra(p: *mut bindings::task_struct) -> bool {
    const TIF_SIGPENDING: c_ulong = 1 << 1;
    const TIF_NOTIFY_SIGNAL: c_ulong = 1 << 2;
    const PF_NO_NOTIFY_SIGNAL: c_uint = 0x0080_0000;

    let tif = unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*p).thread_info.flags)) };
    if tif & TIF_NOTIFY_SIGNAL != 0 {
        let flags = unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*p).flags)) };
        if flags & PF_NO_NOTIFY_SIGNAL == 0 {
            return true;
        }
    }
    tif & TIF_SIGPENDING != 0
}

/// Initialize one swait-queue node on the current stack frame.
#[inline(always)]
pub(crate) unsafe fn swait_init_node(wait: *mut bindings::swait_queue) {
    unsafe {
        core::ptr::write_bytes(wait, 0, 1);
        init_list_head(core::ptr::addr_of_mut!((*wait).task_list));
    }
}

/// swait_event_idle_exclusive() exact composition: sleep in TASK_IDLE state
/// until the condition evaluates true.
pub(crate) unsafe fn swait_event_idle_exclusive(
    wq: *mut bindings::swait_queue_head,
    mut condition: impl FnMut() -> bool,
) {
    if condition() {
        return;
    }
    let mut wait: bindings::swait_queue = zeroed_c_storage!();
    unsafe { swait_init_node(core::ptr::addr_of_mut!(wait)) };
    loop {
        unsafe { prepare_to_swait_event(wq, core::ptr::addr_of_mut!(wait), TASK_IDLE as c_int) };
        if condition() {
            break;
        }
        // TASK_IDLE is not interruptible, so the prepare result is ignored.
        unsafe { schedule() };
    }
    unsafe { finish_swait(wq, core::ptr::addr_of_mut!(wait)) };
}

/// swait_event_idle_timeout_exclusive() exact composition.
/// Returns the remaining timeout exactly as upstream computes it.
pub(crate) unsafe fn swait_event_idle_timeout_exclusive(
    wq: *mut bindings::swait_queue_head,
    mut condition: impl FnMut() -> bool,
    timeout: c_long,
) -> c_long {
    let mut ret: c_long = timeout;
    // ___wait_cond_timeout(condition) outside the loop.
    let mut cond = condition();
    if cond && ret == 0 {
        ret = 1;
    }
    if cond || ret == 0 {
        return ret;
    }
    let mut wait: bindings::swait_queue = zeroed_c_storage!();
    unsafe { swait_init_node(core::ptr::addr_of_mut!(wait)) };
    loop {
        unsafe { prepare_to_swait_event(wq, core::ptr::addr_of_mut!(wait), TASK_IDLE as c_int) };
        // ___wait_cond_timeout(condition)
        cond = condition();
        if cond && ret == 0 {
            ret = 1;
        }
        if cond || ret == 0 {
            break;
        }
        // TASK_IDLE is not interruptible, so no signal escape edge.
        ret = unsafe { schedule_timeout(ret) };
        if ret == 0 {
            // Timeout fully elapsed: the wait is over regardless.
            // Upstream relies on ___wait_cond_timeout's !__ret clause.
            cond = condition();
            if cond && ret == 0 {
                ret = 1;
            }
            if cond || ret == 0 {
                break;
            }
        }
    }
    unsafe { finish_swait(wq, core::ptr::addr_of_mut!(wait)) };
    ret
}

/// Helper function for swait_event_idle_exclusive() wakeup at
/// force-quiescent-state time.
pub(crate) unsafe fn rcu_gp_fqs_check_wake(gfp: *mut c_int) -> bool {
    let rnp = rcu_get_root();

    // If under overload conditions, force an immediate FQS scan.
    if (unsafe { read_once(gfp) }) & (RCU_GP_FLAG_OVLD as c_int) != 0 {
        return true;
    }

    // Someone like call_rcu() requested a force-quiescent-state scan.
    let f = unsafe { read_once(core::ptr::addr_of!((*rcu_state_ptr()).gp_flags)) } as c_int;
    unsafe { write_once(gfp, f) };
    if f & (RCU_GP_FLAG_FQS as c_int) != 0 {
        return true;
    }

    // The current grace period has completed.
    if unsafe { read_once(core::ptr::addr_of!((*rnp).qsmask)) } == 0
        && unsafe { crate::tree_plugin::rcu_preempt_blocked_readers_cgp(rnp) } == 0
    {
        return true;
    }

    false
}

/// Do one round of quiescent-state forcing.
pub(crate) unsafe fn rcu_gp_fqs(first_time: bool) {
    let mut nr_fqs = unsafe { read_once(core::ptr::addr_of!((*rcu_state_ptr()).nr_fqs_jiffies_stall)) };
    let rnp = rcu_get_root();

    unsafe {
        write_once(core::ptr::addr_of_mut!((*rcu_state_ptr()).gp_activity), jiffies_read());
        let n = read_once(core::ptr::addr_of!((*rcu_state_ptr()).n_force_qs));
        write_once(core::ptr::addr_of_mut!((*rcu_state_ptr()).n_force_qs), n.wrapping_add(1));
    }

    // WARN_ON_ONCE(nr_fqs > 3) is a diagnostic-only edge.
    // Only countdown nr_fqs for stall purposes if jiffies moves.
    if nr_fqs != 0 {
        if nr_fqs == 1 {
            let js = jiffies_read().wrapping_add(unsafe { crate::tree_stall::rcu_jiffies_till_stall_check() } as c_ulong);
            unsafe { write_once(core::ptr::addr_of_mut!((*rcu_state_ptr()).jiffies_stall), js) };
        }
        nr_fqs = nr_fqs.wrapping_sub(1);
        unsafe { write_once(core::ptr::addr_of_mut!((*rcu_state_ptr()).nr_fqs_jiffies_stall), nr_fqs) };
    }

    if first_time {
        // Collect dyntick-idle snapshots.
        unsafe { force_qs_rnp(Some(rcu_watching_snap_save)) };
    } else {
        // Handle dyntick-idle and offline CPUs.
        unsafe { force_qs_rnp(Some(rcu_watching_snap_recheck)) };
    }
    // Clear flag to prevent immediate re-entry.
    if (unsafe { read_once(core::ptr::addr_of!((*rcu_state_ptr()).gp_flags)) } & RCU_GP_FLAG_FQS) != 0 {
        unsafe {
            raw_spin_lock_irq(core::ptr::addr_of_mut!((*rnp).lock));
            let f = read_once(core::ptr::addr_of!((*rcu_state_ptr()).gp_flags));
            write_once(core::ptr::addr_of_mut!((*rcu_state_ptr()).gp_flags), f & !RCU_GP_FLAG_FQS);
            raw_spin_unlock_irq(core::ptr::addr_of_mut!((*rnp).lock));
        }
    }
}

/// Loop doing repeated quiescent-state forcing until the grace period ends.
#[export_name = "rcu_gp_fqs_loop"]
pub(crate) unsafe fn rcu_gp_fqs_loop() {
    let mut first_gp_fqs = true;
    let mut gf: c_int = 0;
    let rnp = rcu_get_root();

    let mut j = unsafe { read_once(core::ptr::addr_of!(jiffies_till_first_fqs)) };
    if unsafe { read_once(core::ptr::addr_of!((*rcu_state_ptr()).cbovld)) } != 0 {
        gf = RCU_GP_FLAG_OVLD as c_int;
    }
    let mut ret: c_int = 0;
    loop {
        if unsafe { read_once(core::ptr::addr_of!((*rcu_state_ptr()).cbovld)) } != 0 {
            j = j.wrapping_add(2) / 3;
            if j as c_long <= 0 {
                j = 1;
            }
        }
        let jfqs = unsafe { read_once(core::ptr::addr_of!((*rcu_state_ptr()).jiffies_force_qs)) };
        if ret == 0 || time_before(jiffies_read().wrapping_add(j), jfqs) {
            unsafe {
                write_once(
                    core::ptr::addr_of_mut!((*rcu_state_ptr()).jiffies_force_qs),
                    jiffies_read().wrapping_add(j),
                );
                // jiffies_force_qs before RCU_GP_WAIT_FQS state update;
                // required for stall checks.
                smp_wmb();
                write_once(
                    core::ptr::addr_of_mut!((*rcu_state_ptr()).jiffies_kick_kthreads),
                    jiffies_read().wrapping_add(if j != 0 { 3usize.wrapping_mul(j) } else { 2 }),
                );
            }
        }
        unsafe {
            write_once(core::ptr::addr_of_mut!((*rcu_state_ptr()).gp_state), RCU_GP_WAIT_FQS);
        }
        let mut gf_local = gf;
        unsafe {
            swait_event_idle_timeout_exclusive(
                core::ptr::addr_of_mut!((*rcu_state_ptr()).gp_wq),
                || rcu_gp_fqs_check_wake(core::ptr::addr_of_mut!(gf_local)),
                j as c_long,
            )
        };
        gf = gf_local;
        unsafe { rcu_gp_torture_wait() };
        unsafe {
            write_once(core::ptr::addr_of_mut!((*rcu_state_ptr()).gp_state), RCU_GP_DOING_FQS);
        }
        // Locking provides needed memory barriers.
        // Exit the loop if the root rcu_node structure indicates that the
        // grace period has ended.
        if unsafe { read_once(core::ptr::addr_of!((*rnp).qsmask)) } == 0
            && unsafe { crate::tree_plugin::rcu_preempt_blocked_readers_cgp(rnp) } == 0
        {
            break;
        }
        // If time for quiescent-state forcing, do it.
        let jfqs_now = unsafe { read_once(core::ptr::addr_of!((*rcu_state_ptr()).jiffies_force_qs)) };
        if !time_after(jfqs_now, jiffies_read())
            || (gf & ((RCU_GP_FLAG_FQS as c_int) | (RCU_GP_FLAG_OVLD as c_int))) != 0
        {
            unsafe { rcu_gp_fqs(first_gp_fqs) };
            gf = 0;
            if first_gp_fqs {
                first_gp_fqs = false;
                gf = if unsafe { read_once(core::ptr::addr_of!((*rcu_state_ptr()).cbovld)) } != 0 {
                    RCU_GP_FLAG_OVLD as c_int
                } else {
                    0
                };
            }
            unsafe {
                cond_resched_tasks_rcu_qs();
                write_once(core::ptr::addr_of_mut!((*rcu_state_ptr()).gp_activity), jiffies_read());
            }
            ret = 0; // Force full wait till next FQS.
            j = unsafe { read_once(core::ptr::addr_of!(jiffies_till_next_fqs)) };
        } else {
            // Deal with stray signal.
            unsafe {
                cond_resched_tasks_rcu_qs();
                write_once(core::ptr::addr_of_mut!((*rcu_state_ptr()).gp_activity), jiffies_read());
            }
            // CONFIG_BUG is off, but the upstream WARN_ON() condition's
            // volatile signal-state reads remain part of the machine.
            let _warn_signal_pending = unsafe { signal_pending_isra(current()) };
            ret = 1; // Keep old FQS timing.
            let mut jn = jiffies_read();
            let jfqs2 = unsafe { read_once(core::ptr::addr_of!((*rcu_state_ptr()).jiffies_force_qs)) };
            if time_after(jn, jfqs2) {
                jn = 1;
            } else {
                jn = jfqs2.wrapping_sub(jn);
            }
            j = jn;
            gf = 0;
        }
    }
}

/// Initialize state for a new grace period.
///
/// Returns true if a new grace period was actually started.
#[export_name = "rcu_gp_init"]
pub(crate) unsafe fn rcu_gp_init() -> bool {
    let rnp_root = rcu_get_root();

    unsafe {
        write_once(core::ptr::addr_of_mut!((*rcu_state_ptr()).gp_activity), jiffies_read());
        raw_spin_lock_irq(core::ptr::addr_of_mut!((*rnp_root).lock));
    }
    if unsafe { read_once(core::ptr::addr_of!((*rcu_state_ptr()).gp_flags)) } == 0 {
        // Spurious wakeup, tell caller to go back to sleep.
        unsafe { raw_spin_unlock_irq(core::ptr::addr_of_mut!((*rnp_root).lock)) };
        return false;
    }
    // Clear all flags: New GP.
    unsafe { write_once(core::ptr::addr_of_mut!((*rcu_state_ptr()).gp_flags), 0) };

    if unsafe { rcu_gp_in_progress() } {
        // Grace period already in progress, don't start another.
        // Not supposed to be able to happen.  (WARN_ON_ONCE edge.)
        unsafe { raw_spin_unlock_irq(core::ptr::addr_of_mut!((*rnp_root).lock)) };
        return false;
    }

    // Advance to a new grace period and initialize state.
    unsafe { crate::tree_stall::record_gp_stall_check_time() };
    // A new wait segment must be started before gp_seq advanced, so that
    // previous gp waiters won't observe the new gp_seq.
    let start_new_poll = unsafe { crate::tree_sync::rcu_sr_normal_gp_init() };
    // Record GP times before starting GP, hence rcu_seq_start().
    //
    // Critical ordering: rcu_seq_start() must happen BEFORE the CPU hotplug
    // scan below.  Also note that the root rnp's gp_seq is kept separate
    // from, and lags, the rcu_state's gp_seq.
    unsafe {
        rcu_seq_start(core::ptr::addr_of_mut!((*rcu_state_ptr()).gp_seq));
        rcu_poll_gp_seq_start(core::ptr::addr_of_mut!((*rcu_state_ptr()).gp_seq_polled_snap));
        raw_spin_unlock_irq(core::ptr::addr_of_mut!((*rnp_root).lock));
    }

    // If the dummy wait-head pool ran dry, kick a new poll so a later GP
    // retries inserting the separator.
    if start_new_poll {
        unsafe { crate::tree_sync::start_poll_synchronize_rcu() };
    }

    // Apply per-leaf buffered online and offline operations to the rcu_node
    // tree.  Exclude CPU hotplug operations.
    unsafe { write_once(core::ptr::addr_of_mut!((*rcu_state_ptr()).gp_state), RCU_GP_ONOFF) };
    unsafe {
        crate::tree_stall::for_each_leaf_node(|rnp| {
            local_irq_disable();
            // Serialize with CPU offline.  See Requirements.rst > Hotplug CPU.
            arch_spin_lock(core::ptr::addr_of_mut!((*rcu_state_ptr()).ofl_lock));
            raw_spin_lock(core::ptr::addr_of_mut!((*rnp).lock));
            if read_once(core::ptr::addr_of!((*rnp).qsmaskinit))
                == read_once(core::ptr::addr_of!((*rnp).qsmaskinitnext))
                && !read_once(core::ptr::addr_of!((*rnp).wait_blkd_tasks))
            {
                // Nothing to do on this leaf rcu_node structure.
                raw_spin_unlock(core::ptr::addr_of_mut!((*rnp).lock));
                arch_spin_unlock(core::ptr::addr_of_mut!((*rcu_state_ptr()).ofl_lock));
                local_irq_enable();
                return;
            }

            // Record old state, apply changes to ->qsmaskinit field.
            let oldmask = read_once(core::ptr::addr_of!((*rnp).qsmaskinit));
            let nextmask = read_once(core::ptr::addr_of!((*rnp).qsmaskinitnext));
            write_once(core::ptr::addr_of_mut!((*rnp).qsmaskinit), nextmask);

            // If zero-ness of ->qsmaskinit changed, propagate up tree.
            if (oldmask == 0) != (nextmask == 0) {
                if oldmask == 0 {
                    // First online CPU for rcu_node.
                    if !read_once(core::ptr::addr_of!((*rnp).wait_blkd_tasks)) {
                        // Ever offline?
                        rcu_init_new_rnp(rnp);
                    }
                } else if crate::tree_plugin::rcu_preempt_has_tasks(rnp) {
                    write_once(core::ptr::addr_of_mut!((*rnp).wait_blkd_tasks), true);
                } else {
                    // Last offline CPU and can propagate.
                    rcu_cleanup_dead_rnp(rnp);
                }
            }

            // If all waited-on tasks from prior grace period are done, and
            // if all this rcu_node structure's CPUs are still offline,
            // propagate up the rcu_node tree and clear ->wait_blkd_tasks.
            if read_once(core::ptr::addr_of!((*rnp).wait_blkd_tasks))
                && (!crate::tree_plugin::rcu_preempt_has_tasks(rnp)
                    || read_once(core::ptr::addr_of!((*rnp).qsmaskinit)) != 0)
            {
                write_once(core::ptr::addr_of_mut!((*rnp).wait_blkd_tasks), false);
                if read_once(core::ptr::addr_of!((*rnp).qsmaskinit)) == 0 {
                    rcu_cleanup_dead_rnp(rnp);
                }
            }

            raw_spin_unlock(core::ptr::addr_of_mut!((*rnp).lock));
            arch_spin_unlock(core::ptr::addr_of_mut!((*rcu_state_ptr()).ofl_lock));
            local_irq_enable();
        });
    }
    unsafe { rcu_gp_slow(read_once(core::ptr::addr_of!(gp_preinit_delay))) }; // Races with CPU hotplug.

    // Set the quiescent-state-needed bits in all the rcu_node structures
    // for all currently online CPUs in breadth-first order.
    unsafe { write_once(core::ptr::addr_of_mut!((*rcu_state_ptr()).gp_state), RCU_GP_INIT) };
    let nnodes = unsafe { read_once(core::ptr::addr_of!(rcu_num_nodes)) };
    for i in 0..nnodes as usize {
        let rnp = unsafe { (core::ptr::addr_of_mut!((*rcu_state_ptr()).node) as *mut RcuNode).add(i) };
        unsafe { rcu_gp_slow(read_once(core::ptr::addr_of!(gp_init_delay))) };
        let flags = unsafe { raw_spin_lock_irqsave(core::ptr::addr_of_mut!((*rnp).lock)) };
        let rdp = unsafe { rcu_data_this_cpu() };
        unsafe { crate::tree_plugin::rcu_preempt_check_blocked_tasks(rnp) };
        let qinit = unsafe { read_once(core::ptr::addr_of!((*rnp).qsmaskinit)) };
        unsafe {
            write_once(core::ptr::addr_of_mut!((*rnp).qsmask), qinit);
            let s = read_once(core::ptr::addr_of!((*rcu_state_ptr()).gp_seq));
            write_once(core::ptr::addr_of_mut!((*rnp).gp_seq), s);
        }
        if rnp == unsafe { read_once(core::ptr::addr_of!((*rdp).mynode)) } {
            unsafe { __note_gp_changes(rnp, rdp) };
        }
        unsafe { crate::tree_plugin::rcu_preempt_boost_start_gp(rnp) };
        // Quiescent states for tasks on any now-offline CPUs.
        let mask = unsafe { read_once(core::ptr::addr_of!((*rnp).qsmask)) }
            & !unsafe { read_once(core::ptr::addr_of!((*rnp).qsmaskinitnext)) };
        unsafe { write_once(core::ptr::addr_of_mut!((*rnp).rcu_gp_init_mask), mask) };
        if (mask != 0 || unsafe { read_once(core::ptr::addr_of!((*rnp).wait_blkd_tasks)) })
            && unsafe { crate::tree_exp::rcu_is_leaf_node(rnp) }
        {
            let gps = unsafe { read_once(core::ptr::addr_of!((*rnp).gp_seq)) };
            unsafe { rcu_report_qs_rnp(mask, rnp, gps, flags) };
        } else {
            unsafe { raw_spin_unlock_irq(core::ptr::addr_of_mut!((*rnp).lock)) };
        }
        unsafe {
            cond_resched_tasks_rcu_qs();
            write_once(core::ptr::addr_of_mut!((*rcu_state_ptr()).gp_activity), jiffies_read());
        }
    }

    // CONFIG_RCU_STRICT_GRACE_PERIOD is off: no on_each_cpu() boundary scan.

    // Immediately report QS for the GP kthread's CPU.
    unsafe {
        preempt_disable();
        crate::tree_plugin::rcu_qs();
        rcu_report_qs_rdp(rcu_data_this_cpu());
        preempt_enable();
    }

    true
}

/// Clean up after the old grace period.
#[export_name = "rcu_gp_cleanup"]
pub(crate) unsafe fn rcu_gp_cleanup() {
    let mut needgp = false;
    let rnp_root = rcu_get_root();

    unsafe {
        write_once(core::ptr::addr_of_mut!((*rcu_state_ptr()).gp_activity), jiffies_read());
        raw_spin_lock_irq(core::ptr::addr_of_mut!((*rnp_root).lock));
        (*rcu_state_ptr()).gp_end = jiffies_read();
        let gp_duration = (*rcu_state_ptr()).gp_end.wrapping_sub(read_once(core::ptr::addr_of!((*rcu_state_ptr()).gp_start)));
        if gp_duration > read_once(core::ptr::addr_of!((*rcu_state_ptr()).gp_max)) {
            write_once(core::ptr::addr_of_mut!((*rcu_state_ptr()).gp_max), gp_duration);
        }
    }

    // We know the grace period is complete, but to everyone else it appears
    // to still be ongoing.  It is therefore safe for us to drop the lock in
    // order to mark the grace period as completed in all rcu_node structures.
    unsafe {
        rcu_poll_gp_seq_end(core::ptr::addr_of_mut!((*rcu_state_ptr()).gp_seq_polled_snap));
        raw_spin_unlock_irq(core::ptr::addr_of_mut!((*rnp_root).lock));
    }

    // Propagate new ->gp_seq value to rcu_node structures so that other
    // CPUs don't have to wait until the start of the next grace period
    // to process their callbacks.
    let mut new_gp_seq = unsafe { read_once(core::ptr::addr_of!((*rcu_state_ptr()).gp_seq)) };
    unsafe { rcu_seq_end(core::ptr::addr_of_mut!(new_gp_seq)) };
    let nnodes = unsafe { read_once(core::ptr::addr_of!(rcu_num_nodes)) };
    for i in 0..nnodes as usize {
        let rnp = unsafe { (core::ptr::addr_of_mut!((*rcu_state_ptr()).node) as *mut RcuNode).add(i) };
        unsafe { raw_spin_lock_irq(core::ptr::addr_of_mut!((*rnp).lock)) };
        // WARN_ON_ONCE(rcu_preempt_blocked_readers_cgp(rnp)) -> dump_blkd_tasks()
        // and WARN_ON_ONCE(rnp->qsmask) are diagnostic-only edges.
        unsafe {
            write_once(core::ptr::addr_of_mut!((*rnp).gp_seq), new_gp_seq);
        }
        if unsafe { read_once(core::ptr::addr_of!((*rnp).parent)) }.is_null() {
            // Order against failing poll_state_synchronize_rcu_full(), and
            // also against the nocb cleanup swait_active() pairing.
            smp_mb();
        }
        let rdp = unsafe { rcu_data_this_cpu() };
        if rnp == unsafe { read_once(core::ptr::addr_of!((*rdp).mynode)) } {
            needgp = unsafe { __note_gp_changes(rnp, rdp) } || needgp;
        }
        // smp_mb() provided by prior unlock-lock pair.
        needgp = unsafe { rcu_future_gp_cleanup(rnp) } || needgp;
        // Reset overload indication for CPUs no longer overloaded.
        if unsafe { crate::tree_exp::rcu_is_leaf_node(rnp) } {
            let cbovldmask = unsafe { read_once(core::ptr::addr_of!((*rnp).cbovldmask)) };
            unsafe {
                crate::tree_stall::for_each_leaf_node_cpu_mask(rnp, cbovldmask, |cpu| {
                    let rdp_c = rcu_data_cpu(cpu);
                    check_cb_ovld_locked(rdp_c, rnp);
                });
            }
        }
        // rcu_nocb_gp_get()/rcu_nocb_gp_cleanup() compile to no-ops without NOCB.
        unsafe { raw_spin_unlock_irq(core::ptr::addr_of_mut!((*rnp).lock)) };
        unsafe {
            cond_resched_tasks_rcu_qs();
            write_once(core::ptr::addr_of_mut!((*rcu_state_ptr()).gp_activity), jiffies_read());
            rcu_gp_slow(read_once(core::ptr::addr_of!(gp_cleanup_delay)));
        }
    }
    let rnp = rcu_get_root();
    unsafe { raw_spin_lock_irq(core::ptr::addr_of_mut!((*rnp).lock)) }; // GP before ->gp_seq update.

    // Declare grace period done.
    unsafe {
        rcu_seq_end(core::ptr::addr_of_mut!((*rcu_state_ptr()).gp_seq));
        write_once(core::ptr::addr_of_mut!((*rcu_state_ptr()).gp_state), RCU_GP_IDLE);
    }
    // Check for GP requests since above loop.
    let rdp = unsafe { rcu_data_this_cpu() };
    if !needgp
        && ulong_cmp_lt(
            unsafe { read_once(core::ptr::addr_of!((*rnp).gp_seq)) },
            unsafe { read_once(core::ptr::addr_of!((*rnp).gp_seq_needed)) },
        )
    {
        needgp = true;
    }
    // Advance CBs to reduce false positives below.
    let offloaded = unsafe { rcu_rdp_is_offloaded(rdp) };
    let accelerated = if offloaded { false } else { unsafe { rcu_accelerate_cbs(rnp, rdp) } };
    if (!offloaded && !accelerated && needgp) || (offloaded && needgp) {
        unsafe {
            write_once(core::ptr::addr_of_mut!((*rcu_state_ptr()).gp_flags), RCU_GP_FLAG_INIT);
            write_once(core::ptr::addr_of_mut!((*rcu_state_ptr()).gp_req_activity), jiffies_read());
        }
    } else {
        unsafe {
            let f = read_once(core::ptr::addr_of!((*rcu_state_ptr()).gp_flags));
            write_once(core::ptr::addr_of_mut!((*rcu_state_ptr()).gp_flags), f & RCU_GP_FLAG_INIT);
        }
    }
    unsafe { raw_spin_unlock_irq(core::ptr::addr_of_mut!((*rnp).lock)) };

    // Make synchronize_rcu() users aware of the end of old grace period.
    unsafe { crate::tree_sync::rcu_sr_normal_gp_cleanup() };

    // CONFIG_RCU_STRICT_GRACE_PERIOD is off: no final on_each_cpu() scan.
}

/// Body of kthread that handles grace periods.
#[export_name = "rcu_gp_kthread"]
pub(crate) unsafe extern "C" fn rcu_gp_kthread(_unused: *mut c_void) -> c_int {
    // rcu_bind_gp_kthread() compiles to nothing without NO_HZ_FULL.
    loop {
        // Handle grace-period start.
        loop {
            unsafe {
                write_once(core::ptr::addr_of_mut!((*rcu_state_ptr()).gp_state), RCU_GP_WAIT_GPS);
            }
            unsafe {
                swait_event_idle_exclusive(core::ptr::addr_of_mut!((*rcu_state_ptr()).gp_wq), || {
                    (read_once(core::ptr::addr_of!((*rcu_state_ptr()).gp_flags)) & RCU_GP_FLAG_INIT) != 0
                })
            };
            unsafe { rcu_gp_torture_wait() };
            unsafe {
                write_once(core::ptr::addr_of_mut!((*rcu_state_ptr()).gp_state), RCU_GP_DONE_GPS);
            }
            // Locking provides needed memory barrier.
            if unsafe { rcu_gp_init() } {
                break;
            }
            unsafe {
                cond_resched_tasks_rcu_qs();
                write_once(core::ptr::addr_of_mut!((*rcu_state_ptr()).gp_activity), jiffies_read());
            }
            // CONFIG_BUG is off, but the upstream WARN_ON() condition's
            // volatile signal-state reads remain part of the machine.
            let _warn_signal_pending = unsafe { signal_pending_isra(current()) };
        }

        // Handle quiescent-state forcing.
        unsafe { rcu_gp_fqs_loop() };

        // Handle grace-period end.
        unsafe {
            write_once(core::ptr::addr_of_mut!((*rcu_state_ptr()).gp_state), RCU_GP_CLEANUP);
            rcu_gp_cleanup();
            write_once(core::ptr::addr_of_mut!((*rcu_state_ptr()).gp_state), RCU_GP_CLEANED);
        }
    }
}

// ---- Quiescent-state reporting ----------------------------------------------

/// Report a full set of quiescent states to the rcu_state data structure.
/// Invoke rcu_gp_kthread_wake() to awaken the grace-period kthread if
/// another grace period is required.  The caller must hold the root
/// rcu_node lock, which is released before return.
pub(crate) unsafe fn rcu_report_qs_rsp(flags: c_ulong) {
    let rnp = rcu_get_root();
    // CONFIG_BUG suppresses the diagnostic, not the upstream condition.  In
    // particular rcu_gp_in_progress() performs a READ_ONCE() of gp_seq, and
    // that volatile root-sequence load is visible in the C oracle immediately
    // before the gp_flags update.
    let _warn_not_in_gp = !unsafe { rcu_gp_in_progress() };
    unsafe {
        let f = read_once(core::ptr::addr_of!((*rcu_state_ptr()).gp_flags));
        write_once(core::ptr::addr_of_mut!((*rcu_state_ptr()).gp_flags), f | RCU_GP_FLAG_FQS);
        raw_spin_unlock_irqrestore(core::ptr::addr_of_mut!((*rnp).lock), flags);
        rcu_gp_kthread_wake();
    }
}

/// Allows quiescent states for a group of CPUs to be reported at one go
/// to the specified rcu_node structure.  That structure's lock must be
/// held upon entry, and it is released before return.
#[export_name = "rcu_report_qs_rnp"]
pub(crate) unsafe fn rcu_report_qs_rnp(mask_in: c_ulong, mut rnp: *mut RcuNode, gps: c_ulong, mut flags: c_ulong) {
    let mut mask = mask_in;
    let mut oldmask: c_ulong = 0;

    // Walk up the rcu_node hierarchy.
    loop {
        let qsmask = unsafe { read_once(core::ptr::addr_of!((*rnp).qsmask)) };
        let gpseq = unsafe { read_once(core::ptr::addr_of!((*rnp).gp_seq)) };
        if ((qsmask & mask) == 0 && mask != 0) || gpseq != gps {
            // Our bit has already been cleared, or the relevant grace
            // period is already over, so done.
            unsafe { raw_spin_unlock_irqrestore(core::ptr::addr_of_mut!((*rnp).lock), flags) };
            return;
        }
        // Both upstream WARN_ON_ONCE() conditions are still part of the C
        // abstract machine with CONFIG_BUG off.  The oldmask read also mirrors
        // the upstream child-zeroing check that prevents the value assigned
        // after the parent lock acquisition from being dead.
        let _warn_child_nonzero = oldmask != 0;
        let _warn_nonleaf_blocked = !unsafe { crate::tree_exp::rcu_is_leaf_node(rnp) }
            && unsafe { crate::tree_plugin::rcu_preempt_blocked_readers_cgp(rnp) } != 0;
        unsafe {
            write_once(
                core::ptr::addr_of_mut!((*rnp).qsmask),
                read_once(core::ptr::addr_of!((*rnp).qsmask)) & !mask,
            );
        }
        if unsafe { read_once(core::ptr::addr_of!((*rnp).qsmask)) } != 0
            || unsafe { crate::tree_plugin::rcu_preempt_blocked_readers_cgp(rnp) } != 0
        {
            // Other bits still set at this level, so done.
            unsafe { raw_spin_unlock_irqrestore(core::ptr::addr_of_mut!((*rnp).lock), flags) };
            return;
        }
        let gps2 = unsafe { read_once(core::ptr::addr_of!((*rnp).gp_seq)) };
        unsafe { write_once(core::ptr::addr_of_mut!((*rnp).completedqs), gps2) };
        mask = unsafe { read_once(core::ptr::addr_of!((*rnp).grpmask)) };
        if unsafe { read_once(core::ptr::addr_of!((*rnp).parent)) }.is_null() {
            // No more levels.  Exit loop holding root lock.
            break;
        }
        unsafe { raw_spin_unlock_irqrestore(core::ptr::addr_of_mut!((*rnp).lock), flags) };
        let rnp_c = rnp;
        rnp = unsafe { read_once(core::ptr::addr_of!((*rnp).parent)) };
        flags = unsafe { raw_spin_lock_irqsave(core::ptr::addr_of_mut!((*rnp).lock)) };
        oldmask = unsafe { read_once(core::ptr::addr_of!((*rnp_c).qsmask)) };
    }

    // Get here if we are the last CPU to pass through a quiescent state
    // for this grace period.  Invoke rcu_report_qs_rsp() to clean up and
    // start the next grace period if one is needed.
    unsafe { rcu_report_qs_rsp(flags) }; // releases rnp->lock.
}

/// Record a quiescent state for the specified CPU to that CPU's rcu_data
/// structure.  This must be called from the specified CPU.
#[export_name = "rcu_report_qs_rdp"]
pub(crate) unsafe fn rcu_report_qs_rdp(rdp: *mut RcuData) {
    // Keep the upstream wrong-CPU warning condition even though the warning
    // text compiles away; smp_processor_id() is the same per-cpu load used
    // by the oracle.
    let _warn_wrong_cpu = unsafe { read_once(core::ptr::addr_of!((*rdp).cpu)) } != smp_processor_id();
    let rnp = unsafe { read_once(core::ptr::addr_of!((*rdp).mynode)) };
    let flags = unsafe { raw_spin_lock_irqsave(core::ptr::addr_of_mut!((*rnp).lock)) };
    let norm = unsafe { (*rdp).cpu_no_qs.b.norm } != 0;
    if norm
        || unsafe { read_once(core::ptr::addr_of!((*rdp).gp_seq)) } != unsafe { read_once(core::ptr::addr_of!((*rnp).gp_seq)) }
        || unsafe { read_once(core::ptr::addr_of!((*rdp).gpwrap)) }
    {
        // The grace period in which this quiescent state was recorded has
        // ended, so don't report it upwards.  We will instead need a new
        // quiescent state that lies within the current grace period.
        unsafe {
            (*rdp).cpu_no_qs.b.norm = 1;
            raw_spin_unlock_irqrestore(core::ptr::addr_of_mut!((*rnp).lock), flags);
        }
        return;
    }
    let mask = unsafe { read_once(core::ptr::addr_of!((*rdp).grpmask)) };
    unsafe { write_once(core::ptr::addr_of_mut!((*rdp).core_needs_qs), false) };
    if (unsafe { read_once(core::ptr::addr_of!((*rnp).qsmask)) } & mask) == 0 {
        unsafe { raw_spin_unlock_irqrestore(core::ptr::addr_of_mut!((*rnp).lock), flags) };
    } else {
        // This GP can't end until cpu checks in, so all of our callbacks
        // can be processed during the next GP.
        if !unsafe { rcu_rdp_is_offloaded(rdp) } {
            // The current GP has not yet ended, so it should not be possible
            // for rcu_accelerate_cbs() to return true.  (WARN_ON_ONCE edge.)
            unsafe { rcu_accelerate_cbs(rnp, rdp) };
        }

        unsafe { rcu_disable_urgency_upon_qs(rdp) };
        let gps = unsafe { read_once(core::ptr::addr_of!((*rnp).gp_seq)) };
        unsafe { rcu_report_qs_rnp(mask, rnp, gps, flags) };
        // ^^^ Released rnp->lock
    }
}

/// If any sort of urgency was applied to the current CPU in order to get
/// to a quiescent state, disable it.
pub(crate) unsafe fn rcu_disable_urgency_upon_qs(rdp: *mut RcuData) {
    unsafe {
        write_once(core::ptr::addr_of_mut!((*rdp).rcu_urgent_qs), false);
        write_once(core::ptr::addr_of_mut!((*rdp).rcu_need_heavy_qs), false);
    }
    // tick_nohz_full_cpu() is always false without NO_HZ_FULL, so the
    // tick dependency edge compiles out.
}

/// Check to see if there is a new grace period of which this CPU
/// is not yet aware, and if so, set up local rcu_data state for it.
/// Otherwise, see if this CPU has just passed through its first
/// quiescent state for this grace period, and record that fact if so.
pub(crate) unsafe fn rcu_check_quiescent_state(rdp: *mut RcuData) {
    // Check for grace-period ends and beginnings.
    unsafe { note_gp_changes(rdp) };

    // Does this CPU still need to do its part for current grace period?
    if !unsafe { read_once(core::ptr::addr_of!((*rdp).core_needs_qs)) } {
        return;
    }

    // Was there a quiescent state since the beginning of the grace
    // period?  If no, then exit and wait for the next call.
    if unsafe { (*rdp).cpu_no_qs.b.norm } != 0 {
        return;
    }

    // Tell RCU we are done (but rcu_report_qs_rdp() will be the judge of that).
    unsafe { rcu_report_qs_rdp(rdp) };
}

// ---- Callback invocation ----------------------------------------------------

pub(crate) const RCU_NEXT_READY_TAIL: usize = 1;

/// Return true if callback-invocation time limit exceeded.
///
/// Invoke local_clock() only once per 32 consecutive callbacks.
#[inline(always)]
pub(crate) unsafe fn rcu_do_batch_check_time(count: c_long, tlimit: c_long, _jlimit_check: bool, _jlimit: c_ulong) -> bool {
    // CONFIG_RCU_DOUBLE_CHECK_CB_TIME is off, so the jiffies double-check
    // conjunct compiles out entirely.  local_clock() returns u64, so usual
    // arithmetic conversions make the comparison unsigned exactly as in the
    // oracle's jae (not jge) branch.
    tlimit != 0 && (count & 31) == 0 && unsafe { local_clock() } >= tlimit as u64
}

/// Invoke any RCU callbacks that have made it to the end of their grace
/// period.  Throttle as specified by rdp->blimit.
pub(crate) unsafe fn rcu_do_batch(rdp: *mut RcuData) {
    let mut count: c_long = 0;
    let mut tlimit: c_long = 0;
    let mut jlimit: c_ulong = 0;
    let mut jlimit_check = false;

    // If no callbacks are ready, just return.
    if !unsafe { rcu_segcblist_ready_cbs(core::ptr::addr_of_mut!((*rdp).cblist)) } {
        return;
    }

    // Extract the list of ready callbacks, disabling IRQs to prevent
    // races with call_rcu() from interrupt handlers.  Leave the
    // callback counts, as rcu_barrier() needs to be conservative.
    //
    // Callbacks execution is fully ordered against preceding grace period
    // completion (materialized by rnp->gp_seq update) thanks to the
    // smp_mb__after_unlock_lock() upon node locking required for callbacks
    // advancing.
    let flags = unsafe { local_irq_save() }; // rcu_nocb_lock_irqsave: plain irqsave without NOCB.
    // WARN_ON_ONCE(cpu_is_offline(smp_processor_id())) still evaluates its
    // volatile cpumask read even though CONFIG_BUG compiles the diagnostic away.
    let _warn_cpu_offline = unsafe { crate::tree_stall::cpu_is_offline(smp_processor_id()) };
    let pending = unsafe { rcu_segcblist_get_seglen(core::ptr::addr_of_mut!((*rdp).cblist), RCU_DONE_TAIL as c_int) };
    let mut div = unsafe { read_once(core::ptr::addr_of!(rcu_divisor)) };
    div = if div < 0 {
        7
    } else if div > (core::mem::size_of::<c_long>() * 8 - 2) as c_int {
        (core::mem::size_of::<c_long>() * 8 - 2) as c_int
    } else {
        div
    };
    let mut bl: c_long = unsafe { read_once(core::ptr::addr_of!((*rdp).blimit)) };
    let shifted = pending >> div;
    if shifted > bl {
        bl = shifted;
    }
    if (in_serving_softirq()
        || unsafe { read_once(core::ptr::addr_of!((*rdp).rcu_cpu_kthread_status)) } == RCU_KTHREAD_RUNNING)
        && bl > 100
    {
        let npj: c_long = ((NSEC_PER_SEC as c_ulong) / (HZ as c_ulong)) as c_long;
        let mut rrn = unsafe { read_once(core::ptr::addr_of!(rcu_resched_ns)) };
        // clamp(rrn, NSEC_PER_MSEC, NSEC_PER_SEC)
        if rrn < NSEC_PER_MSEC {
            rrn = NSEC_PER_MSEC;
        }
        if rrn > NSEC_PER_SEC as c_long {
            rrn = NSEC_PER_SEC as c_long;
        }
        tlimit = (unsafe { local_clock() } as c_long).wrapping_add(rrn);
        jlimit = jiffies_read().wrapping_add(((rrn + npj + 1) / npj) as c_ulong);
        jlimit_check = true;
    }
    let mut rcl: bindings::rcu_cblist = zeroed_c_storage!();
    unsafe {
        write_once(core::ptr::addr_of_mut!(rcl.head), core::ptr::null_mut());
        write_once(core::ptr::addr_of_mut!(rcl.tail), core::ptr::addr_of_mut!(rcl.head));
    }
    unsafe {
        rcu_segcblist_extract_done_cbs(core::ptr::addr_of_mut!((*rdp).cblist), core::ptr::addr_of_mut!(rcl));
    }
    if unsafe { rcu_rdp_is_offloaded(rdp) } {
        let n = unsafe { rcu_segcblist_n_cbs(core::ptr::addr_of!((*rdp).cblist)) };
        unsafe { write_once(core::ptr::addr_of_mut!((*rdp).qlen_last_fqs_check), n) };
    }

    unsafe { local_irq_restore(flags) }; // rcu_nocb_unlock_irqrestore.

    // Invoke callbacks.  tick_dep edges compile out without NO_HZ.
    let mut rhp = unsafe { rcu_cblist_dequeue(core::ptr::addr_of_mut!(rcl)) };

    while !rhp.is_null() {
        count = count.wrapping_add(1);

        // debug_rcu_head_unqueue() compiles to nothing without
        // CONFIG_DEBUG_OBJECTS_RCU_HEAD; the func-NULL kmem_dump_obj()
        // check in debug_rcu_head_callback() remains exactly as upstream.
        // Upstream invokes f unconditionally: the kmem_dump_obj() edge
        // rejoins the control flow before the indirect call, so a corrupted
        // NULL callback is still "called" rather than skipped.
        let f = unsafe { read_once(core::ptr::addr_of!((*rhp).func)) };
        if f.is_none() {
            unsafe { kmem_dump_obj(rhp.cast::<c_void>()) };
        }
        unsafe { write_once(core::ptr::addr_of_mut!((*rhp).func), None) };
        let f: unsafe extern "C" fn(*mut bindings::callback_head) = unsafe { core::mem::transmute(f) };
        unsafe { f(rhp) };

        // Stop only if limit reached and CPU has something to do.
        if in_serving_softirq() {
            if count >= bl && (unsafe { need_resched() } || !unsafe { is_idle_task(current()) }) {
                break;
            }
            // Make sure we don't spend too much time here and deprive other
            // softirq vectors of CPU cycles.
            if unsafe { rcu_do_batch_check_time(count, tlimit, jlimit_check, jlimit) } {
                break;
            }
        } else {
            // In rcuc/rcuoc context, so no worries about depriving other
            // softirq vectors of CPU cycles.
            unsafe {
                local_bh_enable();
                cond_resched_tasks_rcu_qs();
                local_bh_disable();
            }
            // But rcuc kthreads can delay quiescent-state reporting, so
            // check time limits for them.
            if unsafe { read_once(core::ptr::addr_of!((*rdp).rcu_cpu_kthread_status)) } == RCU_KTHREAD_RUNNING
                && unsafe { rcu_do_batch_check_time(count, tlimit, jlimit_check, jlimit) }
            {
                unsafe { write_once(core::ptr::addr_of_mut!((*rdp).rcu_cpu_has_work), 1) };
                break;
            }
        }

        rhp = unsafe { rcu_cblist_dequeue(core::ptr::addr_of_mut!(rcl)) };
    }

    let flags = unsafe { local_irq_save() };
    unsafe {
        let n = read_once(core::ptr::addr_of!((*rdp).n_cbs_invoked));
        write_once(core::ptr::addr_of_mut!((*rdp).n_cbs_invoked), n.wrapping_add(count as c_ulong));
    }

    // Update counts and requeue any remaining callbacks.
    unsafe {
        rcu_segcblist_insert_done_cbs(core::ptr::addr_of_mut!((*rdp).cblist), core::ptr::addr_of_mut!(rcl));
        rcu_segcblist_add_len(core::ptr::addr_of_mut!((*rdp).cblist), count.wrapping_neg());
    }

    // Reinstate batch limit if we have worked down the excess.
    let count_remaining = unsafe { rcu_segcblist_n_cbs(core::ptr::addr_of!((*rdp).cblist)) };
    if unsafe { read_once(core::ptr::addr_of!((*rdp).blimit)) } >= DEFAULT_MAX_RCU_BLIMIT
        && count_remaining <= unsafe { read_once(core::ptr::addr_of!(qlowmark)) }
    {
        let b = unsafe { read_once(core::ptr::addr_of!(blimit)) };
        unsafe { write_once(core::ptr::addr_of_mut!((*rdp).blimit), b) };
    }

    // Reset ->qlen_last_fqs_check trigger if enough CBs have drained.
    if count_remaining == 0 && unsafe { read_once(core::ptr::addr_of!((*rdp).qlen_last_fqs_check)) } != 0 {
        unsafe {
            write_once(core::ptr::addr_of_mut!((*rdp).qlen_last_fqs_check), 0);
            let n = read_once(core::ptr::addr_of!((*rcu_state_ptr()).n_force_qs));
            write_once(core::ptr::addr_of_mut!((*rdp).n_force_qs_snap), n);
        }
    } else if count_remaining
        < unsafe { read_once(core::ptr::addr_of!((*rdp).qlen_last_fqs_check)) }
            .wrapping_sub(unsafe { read_once(core::ptr::addr_of!(qhimark)) })
    {
        unsafe { write_once(core::ptr::addr_of_mut!((*rdp).qlen_last_fqs_check), count_remaining) };
    }

    // The following usually indicates a double call_rcu().  CONFIG_BUG is
    // off, so only the warning conditions survive; because
    // rcu_segcblist_n_segment_cbs() is an extern function, both calls remain
    // part of the active machine even though their results only feed the
    // compiled-away diagnostic.
    let empty = unsafe { rcu_segcblist_empty(core::ptr::addr_of!((*rdp).cblist)) };
    let _warn_count_empty = count_remaining == 0 && !empty;
    let _warn_count_nonempty_empty = count_remaining != 0 && empty;
    let _warn_zero_segment = count_remaining == 0
        && unsafe { rcu_segcblist_n_segment_cbs(core::ptr::addr_of_mut!((*rdp).cblist)) } != 0;
    let _warn_nonzero_segment = !empty
        && unsafe { rcu_segcblist_n_segment_cbs(core::ptr::addr_of_mut!((*rdp).cblist)) } == 0;

    unsafe { local_irq_restore(flags) };
}

// ---- Scheduling-clock interrupt hook -----------------------------------------

/// This function is invoked from each scheduling-clock interrupt,
/// and checks to see if this CPU is in a non-context-switch quiescent
/// state.  It also schedules RCU core processing.
#[export_name = "rcu_sched_clock_irq"]
pub(crate) unsafe extern "C" fn rcu_sched_clock_irq(user: c_int) {
    // CONFIG_PROVE_RCU is off: no last_sched_clock tracking.
    let rdp = unsafe { rcu_data_this_cpu() };
    unsafe {
        // raw_cpu_inc(rcu_data.ticks_this_gp): CPU-local increment.
        let t = read_once(core::ptr::addr_of!((*rdp).ticks_this_gp));
        write_once(core::ptr::addr_of_mut!((*rdp).ticks_this_gp), t.wrapping_add(1));
    }
    // The load-acquire pairs with the store-release setting to true.
    if unsafe { smp_load_acquire(core::ptr::addr_of!((*rdp).rcu_urgent_qs)) } {
        // Idle and userspace execution already are quiescent states.
        if !unsafe { crate::tree_plugin::rcu_is_cpu_rrupt_from_idle() } && user == 0 {
            unsafe { set_need_resched_current() };
        }
        unsafe { write_once(core::ptr::addr_of_mut!((*rdp).rcu_urgent_qs), false) };
    }
    unsafe { crate::tree_plugin::rcu_flavor_sched_clock_irq(user != 0) };
    if unsafe { rcu_pending(user) } != 0 {
        unsafe { invoke_rcu_core() };
    }
    if user != 0 || unsafe { crate::tree_plugin::rcu_is_cpu_rrupt_from_idle() } {
        // rcu_note_voluntary_context_switch(current): clear the tasks holdout.
        unsafe { rcu_tasks_qs_inline(current(), false) };
    }
}

// ---- Quiescent-state forcing --------------------------------------------------

/// Scan the leaf rcu_node structures, invoking the specified function to
/// check dyntick state for each CPU that has not yet reported a quiescent
/// state.
#[export_name = "force_qs_rnp"]
pub(crate) unsafe fn force_qs_rnp(f: Option<unsafe fn(*mut RcuData) -> c_int>) {
    let f = match f {
        Some(f) => f,
        None => return,
    };

    unsafe {
        let cbnext = read_once(core::ptr::addr_of!((*rcu_state_ptr()).cbovldnext));
        write_once(core::ptr::addr_of_mut!((*rcu_state_ptr()).cbovld), cbnext);
        write_once(core::ptr::addr_of_mut!((*rcu_state_ptr()).cbovldnext), 0);
    }
    unsafe {
        crate::tree_stall::for_each_leaf_node(|rnp| {
            let mut mask: c_ulong = 0;
            let mut rsmask: c_ulong = 0;

            cond_resched_tasks_rcu_qs();
            let flags = raw_spin_lock_irqsave(core::ptr::addr_of_mut!((*rnp).lock));
            let cbov = (read_once(core::ptr::addr_of!((*rnp).cbovldmask)) != 0) as u8;
            let cur = read_once(core::ptr::addr_of!((*rcu_state_ptr()).cbovldnext));
            write_once(core::ptr::addr_of_mut!((*rcu_state_ptr()).cbovldnext), cur | cbov);
            if read_once(core::ptr::addr_of!((*rnp).qsmask)) == 0 {
                if crate::tree_plugin::rcu_preempt_blocked_readers_cgp(rnp) != 0 {
                    // No point in scanning bits because they are all zero.
                    // But we might need to priority-boost blocked readers.
                    // rcu_initiate_boost() is a no-op stub without
                    // CONFIG_RCU_BOOST and releases rnp->lock exactly as
                    // the upstream non-boost composition does.
                    crate::tree_plugin::rcu_initiate_boost(rnp, flags);
                    // rcu_initiate_boost() releases rnp->lock
                    return;
                }
                raw_spin_unlock_irqrestore(core::ptr::addr_of_mut!((*rnp).lock), flags);
                return;
            }
            let qsmask = read_once(core::ptr::addr_of!((*rnp).qsmask));
            crate::tree_stall::for_each_leaf_node_cpu_mask(rnp, qsmask, |cpu| {
                let rdp = rcu_data_cpu(cpu);
                let ret = f(rdp);
                if ret > 0 {
                    mask |= read_once(core::ptr::addr_of!((*rdp).grpmask));
                    rcu_disable_urgency_upon_qs(rdp);
                }
                if ret < 0 {
                    rsmask |= read_once(core::ptr::addr_of!((*rdp).grpmask));
                }
            });
            if mask != 0 {
                // Idle/offline CPUs, report (releases rnp->lock).
                let gps = read_once(core::ptr::addr_of!((*rnp).gp_seq));
                rcu_report_qs_rnp(mask, rnp, gps, flags);
            } else {
                // Nothing to do here, so just drop the lock.
                raw_spin_unlock_irqrestore(core::ptr::addr_of_mut!((*rnp).lock), flags);
            }

            if rsmask != 0 {
                crate::tree_stall::for_each_leaf_node_cpu_mask(rnp, rsmask, |cpu| {
                    resched_cpu(cpu);
                });
            }
        });
    }
}

/// Force quiescent states on reluctant CPUs, and also detect which
/// CPUs are in dyntick-idle mode.
#[export_name = "rcu_force_quiescent_state"]
pub(crate) unsafe extern "C" fn rcu_force_quiescent_state() {
    if !unsafe { rcu_gp_in_progress() } {
        return;
    }
    // Funnel through hierarchy to reduce memory contention.
    let mut rnp = unsafe { read_once(core::ptr::addr_of!((*rcu_data_this_cpu()).mynode)) };
    let mut rnp_old: *mut RcuNode = core::ptr::null_mut();
    while !rnp.is_null() {
        let ret = (unsafe { read_once(core::ptr::addr_of!((*rcu_state_ptr()).gp_flags)) } & RCU_GP_FLAG_FQS) != 0
            || !unsafe { raw_spin_trylock(core::ptr::addr_of_mut!((*rnp).fqslock)) };
        if !rnp_old.is_null() {
            unsafe { raw_spin_unlock(core::ptr::addr_of_mut!((*rnp_old).fqslock)) };
        }
        if ret {
            return;
        }
        rnp_old = rnp;
        rnp = unsafe { read_once(core::ptr::addr_of!((*rnp).parent)) };
    }
    // rnp_old == rcu_get_root(), rnp == NULL.

    // Reached the root of the rcu_node tree, acquire lock.
    let flags = unsafe { raw_spin_lock_irqsave(core::ptr::addr_of_mut!((*rnp_old).lock)) };
    unsafe { raw_spin_unlock(core::ptr::addr_of_mut!((*rnp_old).fqslock)) };
    if (unsafe { read_once(core::ptr::addr_of!((*rcu_state_ptr()).gp_flags)) } & RCU_GP_FLAG_FQS) != 0 {
        unsafe { raw_spin_unlock_irqrestore(core::ptr::addr_of_mut!((*rnp_old).lock), flags) };
        return; // Someone beat us to it.
    }
    unsafe {
        let f = read_once(core::ptr::addr_of!((*rcu_state_ptr()).gp_flags));
        write_once(core::ptr::addr_of_mut!((*rcu_state_ptr()).gp_flags), f | RCU_GP_FLAG_FQS);
        raw_spin_unlock_irqrestore(core::ptr::addr_of_mut!((*rnp_old).lock), flags);
        rcu_gp_kthread_wake();
    }
}

/// Workqueue handler for an RCU reader for kernels enforcing strict RCU
/// grace periods.  Only referenced when CONFIG_RCU_STRICT_GRACE_PERIOD.
#[export_name = "strict_work_handler"]
pub(crate) unsafe extern "C" fn strict_work_handler(_work: *mut bindings::work_struct) {
    // With TREE_RCU/non-PREEMPT_RCU, rcu_read_lock()/rcu_read_unlock() are
    // the inline preempt-disable/preempt-enable composition.
    unsafe { preempt_disable() };
    unsafe { preempt_enable() };
}

/// Perform RCU core processing work for the current CPU.
#[export_name = "rcu_core"]
pub(crate) unsafe fn rcu_core() {
    let rdp = unsafe { rcu_data_this_cpu() };
    let rnp = unsafe { read_once(core::ptr::addr_of!((*rdp).mynode)) };

    if unsafe { crate::tree_stall::cpu_is_offline(smp_processor_id()) } {
        return;
    }
    // WARN_ON_ONCE(!rdp->beenonline) is a diagnostic-only edge.

    // Report any deferred quiescent states if preemption enabled.
    // CONFIG_PREEMPT_COUNT is on in the active configuration.
    if (preempt_count() as c_ulong & 0xff) == 0 {
        unsafe { crate::tree_plugin::rcu_preempt_deferred_qs(current()) };
    } else if unsafe { crate::tree_plugin::rcu_preempt_need_deferred_qs(current()) } {
        let flags = unsafe { local_irq_save() };
        unsafe {
            set_need_resched_current();
            local_irq_restore(flags);
        }
    }

    // Update RCU state based on any recent quiescent states.
    unsafe { rcu_check_quiescent_state(rdp) };

    // Advance callbacks if an expedited GP has completed.
    if !unsafe { rcu_rdp_is_offloaded(rdp) } && unsafe { rcu_segcblist_is_enabled(core::ptr::addr_of!((*rdp).cblist)) } {
        let mut gp_state: bindings::rcu_gp_seq = zeroed_c_storage!();
        if unsafe {
            rcu_segcblist_nextgp(core::ptr::addr_of_mut!((*rdp).cblist), core::ptr::addr_of_mut!(gp_state))
        } && unsafe { crate::tree_sync::poll_state_synchronize_rcu_full(core::ptr::addr_of_mut!(gp_state)) } {
            let flags = unsafe { local_irq_save() };
            if unsafe { raw_spin_trylock(core::ptr::addr_of_mut!((*rnp).lock)) } {
                let needwake = unsafe { rcu_advance_cbs(rnp, rdp) };
                unsafe { raw_spin_unlock(core::ptr::addr_of_mut!((*rnp).lock)) };
                if needwake {
                    unsafe { rcu_gp_kthread_wake() };
                }
            }
            unsafe { local_irq_restore(flags) };
        }
    }

    // No grace period and unregistered callbacks?
    if !unsafe { rcu_gp_in_progress() }
        && unsafe { rcu_segcblist_is_enabled(core::ptr::addr_of!((*rdp).cblist)) }
        && !unsafe { rcu_rdp_is_offloaded(rdp) }
    {
        let flags = unsafe { local_irq_save() };
        if !unsafe { rcu_segcblist_restempty(core::ptr::addr_of!((*rdp).cblist), RCU_NEXT_READY_TAIL) } {
            unsafe { rcu_accelerate_cbs_unlocked(rnp, rdp) };
        }
        unsafe { local_irq_restore(flags) };
    }

    unsafe { crate::tree_stall::rcu_check_gp_start_stall(rnp, crate::tree_stall::rcu_jiffies_till_stall_check() as c_ulong) };

    // If there are callbacks ready, invoke them.
    if !unsafe { rcu_rdp_is_offloaded(rdp) }
        && unsafe { rcu_segcblist_ready_cbs(core::ptr::addr_of_mut!((*rdp).cblist)) }
        && unsafe { read_once(core::ptr::addr_of!(rcu_scheduler_fully_active)) } != 0
    {
        unsafe { rcu_do_batch(rdp) };
        // Re-invoke RCU core processing if there are callbacks remaining.
        if unsafe { rcu_segcblist_ready_cbs(core::ptr::addr_of_mut!((*rdp).cblist)) } {
            unsafe { invoke_rcu_core() };
        }
    }

    // do_nocb_deferred_wakeup() compiles to nothing without CONFIG_RCU_NOCB_CPU.
    // CONFIG_RCU_STRICT_GRACE_PERIOD is off: no strict-work queueing.
}

/// Softirq vector wrapper for rcu_core().
#[export_name = "rcu_core_si"]
pub(crate) unsafe extern "C" fn rcu_core_si() {
    unsafe { rcu_core() };
}

/// Park the per-CPU rcuc kthread.
#[export_name = "rcu_cpu_kthread_park"]
pub(crate) unsafe extern "C" fn rcu_cpu_kthread_park(cpu: c_uint) {
    let rdp = unsafe { rcu_data_cpu(cpu as c_int) };
    unsafe { write_once(core::ptr::addr_of_mut!((*rdp).rcu_cpu_kthread_status), RCU_KTHREAD_OFFCPU) };
}

/// Should the per-CPU rcuc kthread run?
#[export_name = "rcu_cpu_kthread_should_run"]
pub(crate) unsafe extern "C" fn rcu_cpu_kthread_should_run(_cpu: c_uint) -> c_int {
    // Upstream deliberately uses this_cpu_read(), not per_cpu(..., cpu):
    // smpboot invokes the predicate on the CPU being tested.
    let rdp = unsafe { rcu_data_this_cpu() };
    (unsafe { read_once(core::ptr::addr_of!((*rdp).rcu_cpu_has_work)) }) as c_int
}

/// Per-CPU kernel thread that invokes RCU callbacks.
#[export_name = "rcu_cpu_kthread"]
pub(crate) unsafe extern "C" fn rcu_cpu_kthread(_cpu: c_uint) {
    // Upstream uses this_cpu_ptr() for all three working pointers.
    let rdp = unsafe { rcu_data_this_cpu() };
    let statusp = core::ptr::addr_of_mut!((*rdp).rcu_cpu_kthread_status);
    let workp = core::ptr::addr_of_mut!((*rdp).rcu_cpu_has_work);
    let j = core::ptr::addr_of_mut!((*rdp).rcuc_activity);

    for _spincnt in 0..10 {
        unsafe { write_once(j, jiffies_read()) };
        unsafe { local_bh_disable() };
        unsafe { write_once(statusp, RCU_KTHREAD_RUNNING) };
        unsafe { local_irq_disable() };
        let work = unsafe { read_once(workp) };
        unsafe { write_once(workp, 0) };
        unsafe { local_irq_enable() };
        if work != 0 {
            unsafe { rcu_core() };
        }
        unsafe { local_bh_enable() };
        if unsafe { read_once(workp) } == 0 {
            unsafe { write_once(statusp, RCU_KTHREAD_WAITING) };
            return;
        }
    }
    unsafe { write_once(statusp, RCU_KTHREAD_YIELDING) };
    unsafe { schedule_timeout_idle(2) };
    unsafe { write_once(statusp, RCU_KTHREAD_WAITING) };
    unsafe { write_once(j, jiffies_read()) };
}

// ---- call_rcu() machinery ------------------------------------------------------

/// Interrupts-disabled predicate matching irqs_disabled_flags().
#[inline(always)]
pub(crate) fn irqs_disabled_flags(flags: c_ulong) -> bool {
    flags & 0x200 == 0 // X86_EFLAGS_IF is bit 9 (0x200); clear means disabled.
}

/// Enqueue a callback onto this CPU's segmented callback list.
#[inline(always)]
pub(crate) unsafe fn rcutree_enqueue(rdp: *mut RcuData, head: *mut bindings::callback_head) {
    unsafe { rcu_segcblist_enqueue(core::ptr::addr_of_mut!((*rdp).cblist), head) };
}

/// Handle any core-RCU processing required by a call_rcu() invocation.
pub(crate) unsafe fn call_rcu_core(rdp: *mut RcuData, head: *mut bindings::callback_head, flags: c_ulong) {
    unsafe { rcutree_enqueue(rdp, head) };
    // If called from an extended quiescent state, invoke the RCU
    // core in order to force a re-evaluation of RCU's idleness.
    if !unsafe { crate::tree_plugin::rcu_is_watching() } {
        unsafe { invoke_rcu_core() };
    }

    // If interrupts were disabled or CPU offline, don't invoke RCU core.
    if irqs_disabled_flags(flags) || unsafe { crate::tree_stall::cpu_is_offline(smp_processor_id()) } {
        return;
    }

    // Force the grace period if too many callbacks or too long waiting.
    // Enforce hysteresis, and don't invoke rcu_force_quiescent_state()
    // if some other CPU has recently done so.
    let ncbs = unsafe { rcu_segcblist_n_cbs(core::ptr::addr_of!((*rdp).cblist)) };
    let last_check = unsafe { read_once(core::ptr::addr_of!((*rdp).qlen_last_fqs_check)) };
    let qhi = unsafe { read_once(core::ptr::addr_of!(qhimark)) };
    if ncbs > last_check.wrapping_add(qhi) {
        // Are we ignoring a completed grace period?
        unsafe { note_gp_changes(rdp) };

        // Start a new grace period if one not already started.
        if !unsafe { rcu_gp_in_progress() } {
            let rnp = unsafe { read_once(core::ptr::addr_of!((*rdp).mynode)) };
            unsafe { rcu_accelerate_cbs_unlocked(rnp, rdp) };
        } else {
            // Give the grace period a kick.
            unsafe { write_once(core::ptr::addr_of_mut!((*rdp).blimit), DEFAULT_MAX_RCU_BLIMIT) };
            let nfqs = unsafe { read_once(core::ptr::addr_of!((*rcu_state_ptr()).n_force_qs)) };
            let snap = unsafe { read_once(core::ptr::addr_of!((*rdp).n_force_qs_snap)) };
            let first_pend = unsafe { rcu_segcblist_first_pend_cb(core::ptr::addr_of_mut!((*rdp).cblist)) };
            if nfqs == snap && first_pend != head {
                unsafe { rcu_force_quiescent_state() };
            }
            let nfqs2 = unsafe { read_once(core::ptr::addr_of!((*rcu_state_ptr()).n_force_qs)) };
            unsafe {
                write_once(core::ptr::addr_of_mut!((*rdp).n_force_qs_snap), nfqs2);
                let n = rcu_segcblist_n_cbs(core::ptr::addr_of!((*rdp).cblist));
                write_once(core::ptr::addr_of_mut!((*rdp).qlen_last_fqs_check), n);
            }
        }
    }
}

/// RCU callback function to leak a callback.
pub(crate) unsafe extern "C" fn rcu_leak_callback(_rhp: *mut bindings::callback_head) {}

/// Check and if necessary update the leaf rcu_node structure's
/// ->cbovldmask bit corresponding to the current CPU.  The caller
/// must hold the leaf rcu_node structure's ->lock.
#[export_name = "check_cb_ovld_locked"]
pub(crate) unsafe fn check_cb_ovld_locked(rdp: *mut RcuData, rnp: *mut RcuNode) {
    let qovld_calc_v = unsafe { read_once(core::ptr::addr_of!(qovld_calc)) };
    if qovld_calc_v <= 0 {
        return; // Early boot and wildcard value set.
    }
    let grpmask = unsafe { read_once(core::ptr::addr_of!((*rdp).grpmask)) };
    let ncbs = unsafe { rcu_segcblist_n_cbs(core::ptr::addr_of!((*rdp).cblist)) };
    let cur = unsafe { read_once(core::ptr::addr_of!((*rnp).cbovldmask)) };
    if ncbs >= qovld_calc_v {
        unsafe { write_once(core::ptr::addr_of_mut!((*rnp).cbovldmask), cur | grpmask) };
    } else {
        unsafe { write_once(core::ptr::addr_of_mut!((*rnp).cbovldmask), cur & !grpmask) };
    }
}

/// Lockless check-and-update wrapper for check_cb_ovld_locked().
/// The caller must have disabled interrupts.
pub(crate) unsafe fn check_cb_ovld(rdp: *mut RcuData) {
    let rnp = unsafe { read_once(core::ptr::addr_of!((*rdp).mynode)) };
    let qovld_calc_v = unsafe { read_once(core::ptr::addr_of!(qovld_calc)) };
    let grpmask = unsafe { read_once(core::ptr::addr_of!((*rdp).grpmask)) };
    if qovld_calc_v <= 0 {
        return; // Early boot wildcard value.
    }
    let ncbs = unsafe { rcu_segcblist_n_cbs(core::ptr::addr_of!((*rdp).cblist)) };
    let is_set = (unsafe { read_once(core::ptr::addr_of!((*rnp).cbovldmask)) } & grpmask) != 0;
    if (ncbs >= qovld_calc_v) == is_set {
        return; // Already set correctly.
    }
    unsafe {
        raw_spin_lock(core::ptr::addr_of_mut!((*rnp).lock));
        check_cb_ovld_locked(rdp, rnp);
        raw_spin_unlock(core::ptr::addr_of_mut!((*rnp).lock));
    }
}

/// Common code for call_rcu() and call_rcu_hurry().
pub(crate) unsafe fn __call_rcu_common(head: *mut bindings::callback_head, func: bindings::rcu_callback_t, _lazy_in: bool) {
    // Misaligned rcu_head and NULL func checks are WARN_ON_ONCE-only edges.
    let func = match func {
        Some(f) => f,
        None => return,
    };

    // debug_rcu_head_queue() is false without CONFIG_DEBUG_OBJECTS_RCU_HEAD,
    // so the double-free leak path compiles out entirely.
    unsafe {
        write_once(core::ptr::addr_of_mut!((*head).func), Some(func));
        write_once(core::ptr::addr_of_mut!((*head).next), core::ptr::null_mut());
    }
    // kasan_record_aux_stack() compiles out without KASAN.

    let flags = unsafe { local_irq_save() };
    let rdp = unsafe { rcu_data_this_cpu() };
    // RCU_LOCKDEP_WARN(!rcu_rdp_cpu_online(rdp)) is compiled out.

    // enable_rcu_lazy is compile-time false without CONFIG_RCU_LAZY, so
    // `lazy` is false and rcu_async_should_hurry() is never evaluated.
    let lazy = false;

    // Add the callback to our list.
    if !unsafe { rcu_segcblist_is_enabled(core::ptr::addr_of!((*rdp).cblist)) } {
        // This can trigger due to call_rcu() from an offline CPU.  CONFIG_BUG
        // compiles the diagnostics away, but the warning conditions still
        // evaluate; in particular rcu_is_watching() retains its preempt-count
        // and context-tracking side effects.
        let _warn_scheduler_active = unsafe { read_once(core::ptr::addr_of!(rcu_scheduler_active)) } != RCU_SCHEDULER_INACTIVE;
        let _warn_not_watching = !unsafe { crate::tree_plugin::rcu_is_watching() };
        // Very early boot, before rcu_init().  Initialize if needed
        // and then drop through to queue the callback.
        if unsafe { rcu_segcblist_empty(core::ptr::addr_of!((*rdp).cblist)) } {
            unsafe { rcu_segcblist_init(core::ptr::addr_of_mut!((*rdp).cblist)) };
        }
    }

    unsafe { check_cb_ovld(rdp) };

    let _ = lazy;
    // rcu_rdp_is_offloaded() is always false without CONFIG_RCU_NOCB_CPU,
    // so call_rcu_nocb() is unreachable; the else edge is unconditional.
    unsafe { call_rcu_core(rdp, head, flags) };
    unsafe { local_irq_restore(flags) };
}

/// call_rcu_hurry() in the active non-LAZY configuration is a static inline
/// alias of call_rcu(); it exists as a distinct function because its
/// address is taken by synchronize_rcu_normal()'s fallback path.
#[export_name = "call_rcu_hurry"]
pub(crate) unsafe extern "C" fn call_rcu_hurry(head: *mut bindings::callback_head, func: bindings::rcu_callback_t) {
    unsafe { call_rcu(head, func) };
}

/// Queue an RCU callback for invocation after a grace period.
#[export_name = "call_rcu"]
pub(crate) unsafe extern "C" fn call_rcu(head: *mut bindings::callback_head, func: bindings::rcu_callback_t) {
    // enable_rcu_lazy is compile-time false without CONFIG_RCU_LAZY.
    unsafe { __call_rcu_common(head, func, false) };
}

// ---- Scheduler-tick pending-work predicate --------------------------------------

/// Check to see if any future RCU-related work will need to be done
/// by the current CPU, even if none need be done immediately.
/// Exact upstream composition from the active non-NOCB configuration.
pub(crate) unsafe fn rcu_pending(user: c_int) -> c_int {
    let rdp = unsafe { rcu_data_this_cpu() };
    let rnp = unsafe { read_once(core::ptr::addr_of!((*rdp).mynode)) };

    // Check for CPU stalls, if enabled.
    unsafe { crate::tree_stall::check_cpu_stall(rdp) };

    // rcu_nocb_need_deferred_wakeup() compiles out without NOCB.

    // Is this a nohz_full CPU in userspace or idle?  rcu_nohz_full_cpu()
    // is always false in the active configuration, so this clause compiles
    // down to nothing observable, but the shape is retained.
    let gp_in_progress = unsafe { rcu_gp_in_progress() };
    if (user != 0 || unsafe { crate::tree_plugin::rcu_is_cpu_rrupt_from_idle() })
        && unsafe { crate::tree_plugin::rcu_nohz_full_cpu() }
    {
        return 0;
    }

    // Is the RCU core waiting for a quiescent state from this CPU?
    if unsafe { read_once(core::ptr::addr_of!((*rdp).core_needs_qs)) }
        && unsafe { (*rdp).cpu_no_qs.b.norm } == 0
        && gp_in_progress
    {
        return 1;
    }

    // Does this CPU have callbacks ready to invoke?
    if !unsafe { rcu_rdp_is_offloaded(rdp) } && unsafe { rcu_segcblist_ready_cbs(core::ptr::addr_of_mut!((*rdp).cblist)) } {
        return 1;
    }

    // Has a GP (normal or expedited) completed for pending callbacks?
    // This is only a racy hint to decide whether to run rcu_core().
    let mut gp_state: bindings::rcu_gp_seq = zeroed_c_storage!();
    if !unsafe { rcu_rdp_is_offloaded(rdp) }
        && unsafe { rcu_segcblist_nextgp(core::ptr::addr_of_mut!((*rdp).cblist), core::ptr::addr_of_mut!(gp_state)) }
        && unsafe { crate::tree_sync::poll_state_synchronize_rcu_full_unordered(core::ptr::addr_of!(gp_state)) }
    {
        return 1;
    }

    // Has RCU gone idle with this CPU needing another grace period?
    if !gp_in_progress
        && unsafe { rcu_segcblist_is_enabled(core::ptr::addr_of!((*rdp).cblist)) }
        && !unsafe { rcu_rdp_is_offloaded(rdp) }
        && !unsafe { rcu_segcblist_restempty(core::ptr::addr_of!((*rdp).cblist), RCU_NEXT_READY_TAIL) }
    {
        return 1;
    }

    // Have RCU grace period completed or started?
    if unsafe { rcu_seq_current(core::ptr::addr_of_mut!((*rnp).gp_seq)) } != unsafe { read_once(core::ptr::addr_of!((*rdp).gp_seq)) }
        || unsafe { read_once(core::ptr::addr_of!((*rdp).gpwrap)) }
    {
        return 1;
    }

    // nothing to do
    0
}

/// Does the specified CPU need an RCU callback invocation?
#[export_name = "rcu_needs_cpu"]
pub(crate) unsafe extern "C" fn rcu_needs_cpu() -> c_int {
    let rdp = unsafe { rcu_data_this_cpu() };
    (!unsafe { rcu_segcblist_empty(core::ptr::addr_of!((*rdp).cblist)) }
        && !unsafe { rcu_rdp_is_offloaded(rdp) }) as c_int
}

// ---- CPU-hotplug machinery ------------------------------------------------

/// Return the online CPUs mask for the specified rcu_node structure.
#[inline(always)]
pub(crate) unsafe fn rcu_rnp_online_cpus(rnp: *mut RcuNode) -> c_ulong {
    unsafe { read_once(core::ptr::addr_of!((*rnp).qsmaskinitnext)) }
}

/// Is the given CPU online as far as RCU is concerned?
#[export_name = "rcu_cpu_online"]
pub(crate) unsafe extern "C" fn rcu_cpu_online_fn(cpu: c_int) -> bool {
    let rdp = unsafe { rcu_data_cpu(cpu) };
    unsafe { rcu_rdp_cpu_online(rdp) }
}

/// All CPUs for the specified rcu_node structure have gone offline.
/// This function goes up the tree of rcu_node structures, clearing the
/// corresponding bits in the ->qsmaskinit fields.
#[export_name = "rcu_cleanup_dead_rnp"]
pub(crate) unsafe fn rcu_cleanup_dead_rnp(rnp_leaf: *mut RcuNode) {
    let mut rnp = rnp_leaf;

    // CONFIG_HOTPLUG_CPU is on; the WARN_ON_ONCE edges are diagnostic-only.
    if unsafe { read_once(core::ptr::addr_of!((*rnp_leaf).qsmaskinit)) } != 0
        || unsafe { crate::tree_plugin::rcu_preempt_has_tasks(rnp_leaf) }
    {
        return;
    }
    loop {
        let mask = unsafe { read_once(core::ptr::addr_of!((*rnp).grpmask)) };
        rnp = unsafe { read_once(core::ptr::addr_of!((*rnp).parent)) };
        if rnp.is_null() {
            break;
        }
        unsafe {
            raw_spin_lock(core::ptr::addr_of_mut!((*rnp).lock)); // irqs already disabled.
            let cur = read_once(core::ptr::addr_of!((*rnp).qsmaskinit));
            write_once(core::ptr::addr_of_mut!((*rnp).qsmaskinit), cur & !mask);
        }
        // Between grace periods, so ->qsmask better already be zero.  This
        // upstream WARN_ON_ONCE() condition reads qsmask, not qsmaskinit;
        // qsmaskinit is then read again for the actual early-exit decision.
        let _warn_qsmask_nonzero = unsafe { read_once(core::ptr::addr_of!((*rnp).qsmask)) } != 0;
        if unsafe { read_once(core::ptr::addr_of!((*rnp).qsmaskinit)) } != 0 {
            unsafe { raw_spin_unlock(core::ptr::addr_of_mut!((*rnp).lock)) };
            // irqs remain disabled.
            return;
        }
        unsafe { raw_spin_unlock(core::ptr::addr_of_mut!((*rnp).lock)) };
        // irqs remain disabled.
    }
}

/// Propagate ->qsmaskinit bits up the rcu_node tree to account for the
/// first CPU in a given leaf rcu_node structure coming online.  The caller
/// must hold the corresponding leaf rcu_node ->lock with interrupts
/// disabled.
pub(crate) unsafe fn rcu_init_new_rnp(rnp_leaf: *mut RcuNode) {
    let mut rnp = rnp_leaf;

    loop {
        let mask = unsafe { read_once(core::ptr::addr_of!((*rnp).grpmask)) };
        rnp = unsafe { read_once(core::ptr::addr_of!((*rnp).parent)) };
        if rnp.is_null() {
            return;
        }
        unsafe {
            raw_spin_lock(core::ptr::addr_of_mut!((*rnp).lock)); // Interrupts already disabled.
        }
        let oldmask = unsafe { read_once(core::ptr::addr_of!((*rnp).qsmaskinit)) };
        unsafe {
            write_once(core::ptr::addr_of_mut!((*rnp).qsmaskinit), oldmask | mask);
            raw_spin_unlock(core::ptr::addr_of_mut!((*rnp).lock)); // Interrupts remain disabled.
        }
        if oldmask != 0 {
            return;
        }
    }
}

/// Do boot-time initialization of a CPU's per-CPU RCU data.
pub(crate) unsafe fn rcu_boot_init_percpu_data(cpu: c_int) {
    let rdp = unsafe { rcu_data_cpu(cpu) };

    // Set up local state, ensuring consistent view of global state.
    let rnp = unsafe { read_once(core::ptr::addr_of!((*rdp).mynode)) };
    let gm = unsafe { crate::tree_stall::leaf_node_cpu_bit(rnp, cpu) };
    unsafe {
        write_once(core::ptr::addr_of_mut!((*rdp).grpmask), gm);
        init_work_inplace(core::ptr::addr_of_mut!((*rdp).strict_work), strict_work_handler);
    }
    // The context-tracking nesting invariant warnings are diagnostic-only,
    // but the atomic watching snapshot read is volatile and remains part of
    // the upstream warning-condition evaluation.
    let _warn_ct_nesting = unsafe { ct_nesting() } != 1;
    let _warn_ct_in_eqs = unsafe { crate::tree_plugin::rcu_watching_snap_in_eqs(ct_rcu_watching_cpu(cpu)) };
    unsafe {
        write_once(
            core::ptr::addr_of_mut!((*rdp).barrier_seq_snap),
            read_once(core::ptr::addr_of!((*rcu_state_ptr()).barrier_sequence)),
        );
        let s = read_once(core::ptr::addr_of!((*rcu_state_ptr()).gp_seq));
        write_once(core::ptr::addr_of_mut!((*rdp).rcu_ofl_gp_seq), s);
        write_once(core::ptr::addr_of_mut!((*rdp).rcu_ofl_gp_state), RCU_GP_CLEANED);
        write_once(core::ptr::addr_of_mut!((*rdp).rcu_onl_gp_seq), s);
        write_once(core::ptr::addr_of_mut!((*rdp).rcu_onl_gp_state), RCU_GP_CLEANED);
        write_once(core::ptr::addr_of_mut!((*rdp).last_sched_clock), jiffies_read());
        write_once(core::ptr::addr_of_mut!((*rdp).cpu), cpu);
    }
    // rcu_boot_init_nocb_percpu_data() compiles out without NOCB.
}

/// Initialize a work_struct in place with the given handler, matching
/// INIT_WORK() exactly.
pub(crate) unsafe fn init_work_inplace(work: *mut bindings::work_struct, func: unsafe extern "C" fn(*mut bindings::work_struct)) {
    unsafe {
        core::ptr::write_bytes(work.cast::<u8>(), 0, core::mem::size_of::<bindings::work_struct>());
        (*work).data.counter = WORK_STRUCT_NO_POOL as i64;
        init_list_head(core::ptr::addr_of_mut!((*work).entry));
        write_once(core::ptr::addr_of_mut!((*work).func), Some(func));
    }
    // __INIT_WORK data/flags composition: without lockdep and without
    // CONFIG_DEBUG_OBJECTS_WORK, the initializer reduces to the no-pool data
    // word, list-head linkage, and the function pointer over a zeroed body.
}

/// Affine the specified kthread to the CPUs of the given rcu_node leaf.
pub(crate) unsafe fn rcu_thread_affine_rnp(t: *mut bindings::task_struct, rnp: *mut RcuNode) {
    // cpumask_var_t is a single on-stack cpumask in the active small-NR_CPUS
    // configuration (no CPUMASK_OFFSTACK), so allocation compiles to a plain
    // zeroed stack object with no failure edge.
    let mut affinity: bindings::cpumask = zeroed_c_storage!();
    unsafe {
        crate::tree_stall::for_each_leaf_node_possible_cpu(rnp, |cpu| {
            cpumask_set_cpu(cpu, core::ptr::addr_of_mut!(affinity));
        });
        kthread_affine_preferred(t, core::ptr::addr_of_mut!(affinity));
    }
}

/// Spawn the per-leaf expedited grace-period kworker for the given node.
pub(crate) unsafe fn rcu_spawn_exp_par_gp_kworker(rnp: *mut RcuNode) {
    if !unsafe { read_once(core::ptr::addr_of!((*rnp).exp_kworker)) }.is_null() {
        return;
    }
    let rnp_index = unsafe { rnp.offset_from(rcu_get_root()) } as c_int;
    let kworker = unsafe {
        kthread_create_worker(0, c"rcu_exp_par_gp_kthread_worker/%d".as_ptr().cast::<c_char>(), rnp_index)
    };
    if is_err_or_null(kworker.cast::<c_void>()) {
        // IS_ERR_OR_NULL edge: the upstream pr_err is preserved.
        unsafe {
            _printk(
                b"\x013rcu: Failed to create par gp kworker on %d/%d\n\0".as_ptr().cast(),
                read_once(core::ptr::addr_of!((*rnp).grplo)) as c_int,
                read_once(core::ptr::addr_of!((*rnp).grphi)) as c_int,
            );
        }
        return;
    }
    unsafe { write_once(core::ptr::addr_of_mut!((*rnp).exp_kworker), kworker) };

    // CONFIG_RCU_EXP_KTHREAD is off, so no FIFO priority adjustment.

    unsafe {
        rcu_thread_affine_rnp((*kworker).task, rnp);
        wake_up_process((*kworker).task);
    }
}

/// Start the global expedited grace-period kworker.
pub(crate) unsafe fn rcu_start_exp_gp_kworker() {
    let kworker = unsafe { kthread_run_worker(0, c"rcu_exp_gp_kthread_worker".as_ptr().cast::<c_char>()) };
    if is_err_or_null(kworker.cast::<c_void>()) {
        unsafe {
            _printk(
                b"\x013rcu: Failed to create %s!\n\0".as_ptr().cast(),
                b"rcu_exp_gp_kthread_worker\0".as_ptr().cast::<c_char>(),
            );
        }
        unsafe { write_once(core::ptr::addr_of_mut!(rcu_exp_gp_kworker), core::ptr::null_mut()) };
        return;
    }
    unsafe { write_once(core::ptr::addr_of_mut!(rcu_exp_gp_kworker), kworker) };

    // CONFIG_RCU_EXP_KTHREAD is off, so no FIFO priority adjustment.
}

/// Spawn the boost and expedited kthreads for the given node once the
/// scheduler is fully active.
#[export_name = "rcu_spawn_rnp_kthreads"]
pub(crate) unsafe fn rcu_spawn_rnp_kthreads(rnp: *mut RcuNode) {
    if unsafe { read_once(core::ptr::addr_of!(rcu_scheduler_fully_active)) } != 0 {
        unsafe {
            mutex_lock(core::ptr::addr_of_mut!((*rnp).kthread_mutex));
            // rcu_spawn_one_boost_kthread() compiles out without RCU_BOOST.
            rcu_spawn_exp_par_gp_kworker(rnp);
            mutex_unlock(core::ptr::addr_of_mut!((*rnp).kthread_mutex));
        }
    }
}

/// Invoked early in the CPU-online process: initialize a CPU's per-CPU
/// RCU data.
#[export_name = "rcutree_prepare_cpu"]
pub(crate) unsafe extern "C" fn rcutree_prepare_cpu(cpu: c_uint) -> c_int {
    let cpu = cpu as c_int;
    let rdp = unsafe { rcu_data_cpu(cpu) };
    let rnp_root = rcu_get_root();

    // Set up local state, ensuring consistent view of global state.
    let flags = unsafe { raw_spin_lock_irqsave(core::ptr::addr_of_mut!((*rnp_root).lock)) };
    unsafe {
        write_once(core::ptr::addr_of_mut!((*rdp).qlen_last_fqs_check), 0);
        let n = read_once(core::ptr::addr_of!((*rcu_state_ptr()).n_force_qs));
        write_once(core::ptr::addr_of_mut!((*rdp).n_force_qs_snap), n);
        let b = read_once(core::ptr::addr_of!(blimit));
        write_once(core::ptr::addr_of_mut!((*rdp).blimit), b);
        // ct->nesting = 1: CPU not up, no tearing.
        crate::tree_stall::ct_set_nesting_cpu(cpu, 1);
        raw_spin_unlock(core::ptr::addr_of_mut!((*rnp_root).lock)); // irqs remain disabled.
    }

    // Only non-NOCB CPUs that didn't have early-boot callbacks need to be
    // (re-)initialized.
    if !unsafe { rcu_segcblist_is_enabled(core::ptr::addr_of!((*rdp).cblist)) } {
        unsafe { rcu_segcblist_init(core::ptr::addr_of_mut!((*rdp).cblist)) }; // Re-enable callbacks.
    }

    // Add CPU to leaf rcu_node pending-online bitmask.  Any needed
    // propagation up the rcu_node tree will happen at the beginning
    // of the next grace period.
    let rnp = unsafe { read_once(core::ptr::addr_of!((*rdp).mynode)) };
    unsafe {
        raw_spin_lock(core::ptr::addr_of_mut!((*rnp).lock)); // irqs already disabled.
        let s = read_once(core::ptr::addr_of!((*rnp).gp_seq));
        write_once(core::ptr::addr_of_mut!((*rdp).gp_seq), s);
        write_once(core::ptr::addr_of_mut!((*rdp).gp_seq_needed), s);
        (*rdp).cpu_no_qs.b.norm = 1;
        write_once(core::ptr::addr_of_mut!((*rdp).core_needs_qs), false);
        write_once(core::ptr::addr_of_mut!((*rdp).rcu_iw_pending), false);
        irq_work_init_hard(core::ptr::addr_of_mut!((*rdp).rcu_iw), crate::tree_stall::rcu_iw_handler);
        write_once(core::ptr::addr_of_mut!((*rdp).rcu_iw_gp_seq), s.wrapping_sub(1));
        raw_spin_unlock_irqrestore(core::ptr::addr_of_mut!((*rnp).lock), flags);
    }

    unsafe { crate::tree_plugin::rcu_preempt_deferred_qs_init(rdp) };
    unsafe { rcu_spawn_rnp_kthreads(rnp) };
    // rcu_spawn_cpu_nocb_kthread() compiles out without NOCB.
    unsafe {
        let n = read_once(core::ptr::addr_of!((*rcu_state_ptr()).n_online_cpus));
        write_once(core::ptr::addr_of_mut!((*rcu_state_ptr()).n_online_cpus), n.wrapping_add(1));
    }

    0
}

/// Has the specified (known valid) CPU ever been fully online?
#[export_name = "rcu_cpu_beenfullyonline"]
pub(crate) unsafe extern "C" fn rcu_cpu_beenfullyonline(cpu: c_int) -> bool {
    let rdp = unsafe { rcu_data_cpu(cpu) };
    unsafe { smp_load_acquire(core::ptr::addr_of!((*rdp).beenonline)) }
}

/// Near the end of the CPU-online process.  Pretty much all services
/// enabled, and the CPU is now very much alive.
#[export_name = "rcutree_online_cpu"]
pub(crate) unsafe extern "C" fn rcutree_online_cpu(cpu: c_uint) -> c_int {
    let cpu = cpu as c_int;
    let rdp = unsafe { rcu_data_cpu(cpu) };
    let rnp = unsafe { read_once(core::ptr::addr_of!((*rdp).mynode)) };
    let flags = unsafe { raw_spin_lock_irqsave(core::ptr::addr_of_mut!((*rnp).lock)) };
    unsafe {
        let ff = read_once(core::ptr::addr_of!((*rnp).ffmask));
        let gm = read_once(core::ptr::addr_of!((*rdp).grpmask));
        write_once(core::ptr::addr_of_mut!((*rnp).ffmask), ff | gm);
        raw_spin_unlock_irqrestore(core::ptr::addr_of_mut!((*rnp).lock), flags);
    }
    if unsafe { read_once(core::ptr::addr_of!(rcu_scheduler_active)) } == RCU_SCHEDULER_INACTIVE {
        return 0; // Too early in boot for scheduler work.
    }

    // tick_dep_clear() compiles out without NO_HZ.
    0
}

/// Mark the specified CPU as being online so that subsequent grace periods
/// (both expedited and normal) will wait on it.
#[export_name = "rcutree_report_cpu_starting"]
pub(crate) unsafe extern "C" fn rcutree_report_cpu_starting(cpu: c_uint) {
    let cpu = cpu as c_int;
    let rdp = unsafe { rcu_data_cpu(cpu) };
    if unsafe { read_once(core::ptr::addr_of!((*rdp).cpu_started)) } {
        return;
    }
    unsafe { write_once(core::ptr::addr_of_mut!((*rdp).cpu_started), true) };

    let rnp = unsafe { read_once(core::ptr::addr_of!((*rdp).mynode)) };
    let mask = unsafe { read_once(core::ptr::addr_of!((*rdp).grpmask)) };
    unsafe {
        arch_spin_lock(core::ptr::addr_of_mut!((*rcu_state_ptr()).ofl_lock));
        crate::tree_plugin::rcu_watching_online();
        raw_spin_lock(core::ptr::addr_of_mut!((*rcu_state_ptr()).barrier_lock));
        raw_spin_lock(core::ptr::addr_of_mut!((*rnp).lock));
        let cur = read_once(core::ptr::addr_of!((*rnp).qsmaskinitnext));
        write_once(core::ptr::addr_of_mut!((*rnp).qsmaskinitnext), cur | mask);
        raw_spin_unlock(core::ptr::addr_of_mut!((*rcu_state_ptr()).barrier_lock));
    }
    let newcpu = (unsafe { read_once(core::ptr::addr_of!((*rnp).expmaskinitnext)) } & mask) == 0;
    unsafe {
        let e = read_once(core::ptr::addr_of!((*rnp).expmaskinitnext));
        write_once(core::ptr::addr_of_mut!((*rnp).expmaskinitnext), e | mask);
    }
    // Allow lockless access for expedited grace periods.
    let ncpus = unsafe { read_once(core::ptr::addr_of!((*rcu_state_ptr()).ncpus)) };
    unsafe {
        smp_store_release(
            core::ptr::addr_of_mut!((*rcu_state_ptr()).ncpus),
            ncpus.wrapping_add(newcpu as c_int),
        );
        rcu_gpnum_ovf(rnp, rdp); // Offline-induced counter wrap?
        let s = read_once(core::ptr::addr_of!((*rcu_state_ptr()).gp_seq));
        write_once(core::ptr::addr_of_mut!((*rdp).rcu_onl_gp_seq), s);
        let st = read_once(core::ptr::addr_of!((*rcu_state_ptr()).gp_state));
        write_once(core::ptr::addr_of_mut!((*rdp).rcu_onl_gp_state), st);
    }

    // An incoming CPU should never be blocking a grace period.
    if (unsafe { read_once(core::ptr::addr_of!((*rnp).qsmask)) } & mask) != 0 {
        // RCU waiting on incoming CPU?  (WARN_ON_ONCE edge, report anyway.)
        let flags = unsafe { local_irq_save() };
        unsafe { rcu_disable_urgency_upon_qs(rdp) };
        // Report QS -after- changing ->qsmaskinitnext!
        let gps = unsafe { read_once(core::ptr::addr_of!((*rnp).gp_seq)) };
        unsafe { rcu_report_qs_rnp(mask, rnp, gps, flags) };
    } else {
        unsafe { raw_spin_unlock(core::ptr::addr_of_mut!((*rnp).lock)) };
    }
    unsafe {
        arch_spin_unlock(core::ptr::addr_of_mut!((*rcu_state_ptr()).ofl_lock));
        smp_store_release(core::ptr::addr_of_mut!((*rdp).beenonline), true);
        smp_mb(); // Ensure RCU read-side usage follows above initialization.
    }
}

/// The outgoing function has no further need of RCU, so remove it from
/// the rcu_node tree's ->qsmaskinitnext bit masks.
#[export_name = "rcutree_report_cpu_dead"]
pub(crate) unsafe extern "C" fn rcutree_report_cpu_dead() {
    let rdp = unsafe { rcu_data_this_cpu() };
    let rnp = unsafe { read_once(core::ptr::addr_of!((*rdp).mynode)) }; // Outgoing CPU's rdp & rnp.

    // The last stop-machine context switch must already have reported any
    // requested expedited QS.  Preserve the upstream WARN_ON_ONCE() condition
    // even though the diagnostic is compiled out.
    let _warn_exp_qs_outstanding = unsafe { (*rdp).cpu_no_qs.b.exp } != 0;
    // do_nocb_deferred_wakeup() compiles out without NOCB.
    // rcu_preempt_deferred_qs(current) is a no-op stub without PREEMPT_RCU.
    unsafe { crate::tree_plugin::rcu_preempt_deferred_qs(current()) };

    // Remove outgoing CPU from mask in the leaf rcu_node structure.
    let mask = unsafe { read_once(core::ptr::addr_of!((*rdp).grpmask)) };

    // Hold the ofl_lock and rnp lock to avoid races between CPU going
    // offline and doing a QS report, versus rcu_gp_init().
    unsafe { arch_spin_lock(core::ptr::addr_of_mut!((*rcu_state_ptr()).ofl_lock)) };
    let mut flags = unsafe { raw_spin_lock_irqsave(core::ptr::addr_of_mut!((*rnp).lock)) }; // Enforce GP memory-order guarantee.
    unsafe {
        let s = read_once(core::ptr::addr_of!((*rcu_state_ptr()).gp_seq));
        write_once(core::ptr::addr_of_mut!((*rdp).rcu_ofl_gp_seq), s);
        let st = read_once(core::ptr::addr_of!((*rcu_state_ptr()).gp_state));
        write_once(core::ptr::addr_of_mut!((*rdp).rcu_ofl_gp_state), st);
    }
    if (unsafe { read_once(core::ptr::addr_of!((*rnp).qsmask)) } & mask) != 0 {
        // RCU waiting on outgoing CPU?
        // Report quiescent state -before- changing ->qsmaskinitnext!
        unsafe { rcu_disable_urgency_upon_qs(rdp) };
        let gps = unsafe { read_once(core::ptr::addr_of!((*rnp).gp_seq)) };
        unsafe { rcu_report_qs_rnp(mask, rnp, gps, flags) };
        flags = unsafe { raw_spin_lock_irqsave(core::ptr::addr_of_mut!((*rnp).lock)) };
    }
    // Clear from ->qsmaskinitnext to mark offline.
    unsafe {
        let cur = read_once(core::ptr::addr_of!((*rnp).qsmaskinitnext));
        write_once(core::ptr::addr_of_mut!((*rnp).qsmaskinitnext), cur & !mask);
        raw_spin_unlock_irqrestore(core::ptr::addr_of_mut!((*rnp).lock), flags);
        arch_spin_unlock(core::ptr::addr_of_mut!((*rcu_state_ptr()).ofl_lock));
        write_once(core::ptr::addr_of_mut!((*rdp).cpu_started), false);
    }
}

/// The outgoing CPU has just passed through the dying-idle state; migrate
/// the outgoing CPU's callbacks to the current CPU.
#[export_name = "rcutree_migrate_callbacks"]
pub(crate) unsafe extern "C" fn rcutree_migrate_callbacks(cpu: c_int) {
    let rdp = unsafe { rcu_data_cpu(cpu) };

    if unsafe { rcu_rdp_is_offloaded(rdp) } {
        return;
    }

    let flags = unsafe { raw_spin_lock_irqsave(core::ptr::addr_of_mut!((*rcu_state_ptr()).barrier_lock)) };
    if unsafe { rcu_segcblist_empty(core::ptr::addr_of!((*rdp).cblist)) } {
        unsafe { raw_spin_unlock_irqrestore(core::ptr::addr_of_mut!((*rcu_state_ptr()).barrier_lock), flags) };
        return; // No callbacks to migrate.
    }

    // WARN_ON_ONCE(rcu_rdp_cpu_online(rdp)) evaluates the RCU-online mask
    // even with CONFIG_BUG off.
    let _warn_rdp_online = unsafe { rcu_rdp_cpu_online(rdp) };
    // rcu_barrier_entrain() bookkeeping, exactly as upstream.
    unsafe { crate::tree_sync::rcu_barrier_entrain(rdp) };
    let my_rdp = unsafe { rcu_data_this_cpu() };
    let my_rnp = unsafe { read_once(core::ptr::addr_of!((*my_rdp).mynode)) };
    // rcu_nocb_lock() compiles to nothing without NOCB (irqs already disabled).
    // rcu_nocb_flush_bypass() is constant-true without NOCB, but its volatile
    // jiffies argument is still evaluated by the upstream WARN_ON_ONCE().
    let _flush_bypass_jiffies = jiffies_read();
    unsafe {
        raw_spin_lock(core::ptr::addr_of_mut!((*my_rnp).lock)); // irqs already disabled.
    }
    // Leverage recent GPs and set GP for new callbacks.
    let mut needwake = unsafe { rcu_advance_cbs(my_rnp, rdp) };
    if !needwake {
        needwake = unsafe { rcu_advance_cbs(my_rnp, my_rdp) };
    }
    unsafe {
        rcu_segcblist_merge(
            core::ptr::addr_of_mut!((*my_rdp).cblist),
            core::ptr::addr_of_mut!((*rdp).cblist),
        );
        raw_spin_unlock(core::ptr::addr_of_mut!((*rcu_state_ptr()).barrier_lock)); // irqs remain disabled.
    }
    if !needwake {
        needwake = unsafe { rcu_advance_cbs(my_rnp, my_rdp) };
    }
    unsafe {
        rcu_segcblist_disable(core::ptr::addr_of_mut!((*rdp).cblist));
        // Preserve the upstream consistency-warning evaluation.  Both sides
        // of the != are evaluated and the length read is volatile.
        let my_empty = rcu_segcblist_empty(core::ptr::addr_of!((*my_rdp).cblist));
        let my_n_cbs = rcu_segcblist_n_cbs(core::ptr::addr_of!((*my_rdp).cblist));
        let _warn_inconsistent_my_cblist = my_empty != (my_n_cbs == 0);
        check_cb_ovld_locked(my_rdp, my_rnp);
    }
    // The non-offloaded edge: unlock my_rnp in reverse order, exactly
    // as upstream (no nocb unlock exists without NOCB).
    unsafe {
        raw_spin_unlock(core::ptr::addr_of_mut!((*my_rnp).lock)); // irqs remain disabled.
        local_irq_restore(flags);
    }
    if needwake {
        unsafe { rcu_gp_kthread_wake() };
    }
    // Final upstream cleanup warning: with CONFIG_BUG off the printk arguments
    // inside no_printk() are not evaluated, but the WARN condition itself is.
    let rdp_n_cbs = unsafe { rcu_segcblist_n_cbs(core::ptr::addr_of!((*rdp).cblist)) };
    let mut warn_offline_callbacks_left = rdp_n_cbs != 0;
    if !warn_offline_callbacks_left {
        warn_offline_callbacks_left = !unsafe { rcu_segcblist_empty(core::ptr::addr_of!((*rdp).cblist)) };
    }
    let _warn_offline_callbacks_left = warn_offline_callbacks_left;
}

/// The CPU has been completely removed, and some other CPU is reporting
/// this fact from process context.
#[export_name = "rcutree_dead_cpu"]
pub(crate) unsafe extern "C" fn rcutree_dead_cpu(_cpu: c_uint) -> c_int {
    unsafe {
        let n = read_once(core::ptr::addr_of!((*rcu_state_ptr()).n_online_cpus));
        write_once(core::ptr::addr_of_mut!((*rcu_state_ptr()).n_online_cpus), n.wrapping_sub(1));
    }
    // tick_dep_clear() compiles out without NO_HZ.
    0
}

/// Near the end of the offline process: pure tracing in upstream,
/// compiled out here.
#[export_name = "rcutree_dying_cpu"]
pub(crate) unsafe extern "C" fn rcutree_dying_cpu(cpu: c_uint) -> c_int {
    // Tracing is compiled out, but upstream still computes blkd with a
    // volatile READ_ONCE(rnp->qsmask) before selecting the tracepoint name.
    // Preserve that per-CPU and rcu_node state scan exactly.
    let rdp = unsafe { rcu_data_cpu(cpu as c_int) };
    let rnp = unsafe { read_once(core::ptr::addr_of!((*rdp).mynode)) };
    let _blkd = (unsafe { read_once(core::ptr::addr_of!((*rnp).qsmask)) }
        & unsafe { read_once(core::ptr::addr_of!((*rdp).grpmask)) }) != 0;
    0
}

/// Near the beginning of the offline process.  The CPU is still very much
/// alive with pretty much all services enabled.
#[export_name = "rcutree_offline_cpu"]
pub(crate) unsafe extern "C" fn rcutree_offline_cpu(cpu: c_uint) -> c_int {
    let cpu = cpu as c_int;
    let rdp = unsafe { rcu_data_cpu(cpu) };
    let rnp = unsafe { read_once(core::ptr::addr_of!((*rdp).mynode)) };
    let flags = unsafe { raw_spin_lock_irqsave(core::ptr::addr_of_mut!((*rnp).lock)) };
    unsafe {
        let ff = read_once(core::ptr::addr_of!((*rnp).ffmask));
        let gm = read_once(core::ptr::addr_of!((*rdp).grpmask));
        write_once(core::ptr::addr_of_mut!((*rnp).ffmask), ff & !gm);
        raw_spin_unlock_irqrestore(core::ptr::addr_of_mut!((*rnp).lock), flags);
    }

    // tick_dep_set() compiles out without NO_HZ.
    0
}

// ---- Power-management notifier ----------------------------------------------
//
// CONFIG_PM is off in the active configuration, so pm_notifier() is a
// compile-time no-op inline and rcu_pm_notify() is never referenced or
// emitted, exactly matching the oracle composition.

// ---- Grace-period kthread spawning --------------------------------------------

pub(crate) const SCHED_FIFO: c_int = 1;

/// Spawn the kthreads that handle RCU's grace periods.
///
/// This is an early initcall whose table record is emitted from the
/// unified assembly block in tree_abi.rs.
#[link_section = ".init.text"]
#[export_name = "rcu_spawn_gp_kthread"]
pub(crate) unsafe extern "C" fn rcu_spawn_gp_kthread() -> c_int {
    let rdp = unsafe { rcu_data_this_cpu() };

    unsafe { write_once(core::ptr::addr_of_mut!(rcu_scheduler_fully_active), 1) };
    let t = unsafe {
        kthread_create(
            rcu_gp_kthread,
            core::ptr::null_mut(),
            read_once(core::ptr::addr_of!((*rcu_state_ptr()).name)),
        )
    };
    if is_err(t.cast::<c_void>()) {
        // WARN_ONCE edge: upstream expects OOM behavior; the diagnostic
        // print compiles out without CONFIG_BUG but the bail edge remains.
        return 0;
    }
    let prio = unsafe { read_once(core::ptr::addr_of!(kthread_prio)) };
    if prio != 0 {
        let sp = bindings::sched_param { sched_priority: prio };
        unsafe { sched_setscheduler_nocheck(t, SCHED_FIFO, core::ptr::addr_of!(sp)) };
    }
    let rnp = rcu_get_root();
    let flags = unsafe { raw_spin_lock_irqsave(core::ptr::addr_of_mut!((*rnp).lock)) };
    unsafe {
        write_once(core::ptr::addr_of_mut!((*rcu_state_ptr()).gp_activity), jiffies_read());
        write_once(core::ptr::addr_of_mut!((*rcu_state_ptr()).gp_req_activity), jiffies_read());
    }
    // Reset .gp_activity and .gp_req_activity before setting .gp_kthread.
    unsafe { smp_store_release(core::ptr::addr_of_mut!((*rcu_state_ptr()).gp_kthread), t) }; // ^^^
    unsafe {
        raw_spin_unlock_irqrestore(core::ptr::addr_of_mut!((*rnp).lock), flags);
        wake_up_process(t);
    }
    // This is a pre-SMP initcall, we expect a single CPU.  Preserve the
    // WARN_ON(num_online_cpus() > 1) condition evaluation.
    let _warn_single_cpu = unsafe { num_online_cpus() } > 1;
    // Those kthreads couldn't be created on rcu_init() -> rcutree_prepare_cpu()
    // due to rcu_scheduler_fully_active.
    // rcu_spawn_cpu_nocb_kthread() compiles out without NOCB.
    unsafe { rcu_spawn_rnp_kthreads(read_once(core::ptr::addr_of!((*rdp).mynode))) };
    unsafe { rcu_spawn_core_kthreads() };
    // Create kthread worker for expedited GPs
    unsafe { rcu_start_exp_gp_kworker() };
    0
}

/// Per-CPU rcuc kthread setup: initialize the kthread task pointer.
#[export_name = "rcu_cpu_kthread_setup"]
pub(crate) unsafe extern "C" fn rcu_cpu_kthread_setup(cpu: c_uint) {
    // CONFIG_RCU_BOOST is off, so only the activity timestamp remains.
    let rdp = unsafe { rcu_data_cpu(cpu as c_int) };
    unsafe { write_once(core::ptr::addr_of_mut!((*rdp).rcuc_activity), jiffies_read()) };
}

/// smp_hotplug_thread specification for the rcuc kthreads, exactly matching
/// upstream's rcu_cpu_thread_spec initializer.
#[export_name = "rcu_cpu_thread_spec"]
pub(crate) static mut rcu_cpu_thread_spec: SmpHotplugThread = SmpHotplugThread {
    // .store = &rcu_data.rcu_cpu_kthread_task: the per-cpu template address
    // of the task-pointer field (field offset 0x160 in the template).
    store: unsafe {
        (core::ptr::addr_of!(rcu_data_base) as *mut u8)
            .add(0x160)
            .cast::<*mut bindings::task_struct>()
    },
    list: bindings::list_head {
        next: core::ptr::null_mut(),
        prev: core::ptr::null_mut(),
    },
    thread_should_run: Some(rcu_cpu_kthread_should_run),
    thread_fn: Some(rcu_cpu_kthread),
    create: None,
    setup: Some(rcu_cpu_kthread_setup),
    cleanup: None,
    park: Some(rcu_cpu_kthread_park),
    unpark: None,
    selfparking: false,
    _pad0: [0; 7],
    thread_comm: b"rcuc/%u\0".as_ptr().cast(),
};

/// Spawn per-CPU RCU core processing kthreads.
pub(crate) unsafe fn rcu_spawn_core_kthreads() -> c_int {
    unsafe {
        for_each_possible_cpu(|cpu| {
            let rdp = rcu_data_cpu(cpu);
            write_once(core::ptr::addr_of_mut!((*rdp).rcu_cpu_has_work), 0);
        });
    }
    if unsafe { read_once(core::ptr::addr_of!(use_softirq)) } {
        return 0;
    }
    // WARN_ONCE diagnostic edge compiles out; the register call remains.
    unsafe { smpboot_register_percpu_thread(core::ptr::addr_of_mut!(rcu_cpu_thread_spec)) };
    0
}

/// This function is invoked towards the end of the scheduler's
/// initialization process.
#[export_name = "rcu_scheduler_starting"]
pub(crate) unsafe extern "C" fn rcu_scheduler_starting() {
    // WARN_ON(num_online_cpus() != 1) and WARN_ON(nr_context_switches() > 0)
    // evaluate both conditions even though diagnostics compile away.
    let _warn_cpu_count = unsafe { num_online_cpus() } != 1;
    let _warn_context_switches = unsafe { nr_context_switches() } > 0;
    unsafe { rcu_test_sync_prims() };

    // Fix up the ->gp_seq counters.
    let flags = unsafe { local_irq_save() };
    let nnodes = unsafe { read_once(core::ptr::addr_of!(rcu_num_nodes)) };
    for i in 0..nnodes as usize {
        let rnp = unsafe { (core::ptr::addr_of_mut!((*rcu_state_ptr()).node) as *mut RcuNode).add(i) };
        let s = unsafe { read_once(core::ptr::addr_of!((*rcu_state_ptr()).gp_seq)) };
        unsafe {
            write_once(core::ptr::addr_of_mut!((*rnp).gp_seq), s);
            write_once(core::ptr::addr_of_mut!((*rnp).gp_seq_needed), s);
        }
    }
    unsafe { local_irq_restore(flags) };

    // Switch out of early boot mode.
    unsafe { write_once(core::ptr::addr_of_mut!(rcu_scheduler_active), RCU_SCHEDULER_INIT) };
    unsafe { rcu_test_sync_prims() };
}
