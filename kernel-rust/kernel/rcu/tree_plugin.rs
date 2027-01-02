// SPDX-License-Identifier: GPL-2.0
//! Non-preemptible tree-RCU flavor, dyntick watching helpers, and the small
//! RCU-core kthread composition active in this configuration.

use kernel::bindings;
use kernel::ffi::{c_char, c_int, c_long, c_ulong};

use crate::tree_abi::*;
use crate::tree_core::rcu_report_qs_rdp;
use crate::tree_stall::{kcpustat_field, kstat_cpu_irqs_sum, kstat_cpu_softirqs_sum};

#[inline(always)]
pub(crate) unsafe fn rcu_rdp_is_offloaded(_rdp: *mut RcuData) -> bool {
    // Exact active-configuration residue: rcu_segcblist_is_offloaded() is
    // `IS_ENABLED(CONFIG_RCU_NOCB_CPU) && flags-test`, and CONFIG_RCU_NOCB_CPU
    // is off.  The first conjunct makes the result compile-time false even
    // though the SEGCBLIST_OFFLOADED bit exists in the shared layout.
    false
}

#[inline(always)]
pub(crate) unsafe fn rcu_rnp_online_cpus(rnp: *mut RcuNode) -> c_ulong {
    unsafe { read_once(core::ptr::addr_of!((*rnp).qsmaskinitnext)) }
}

#[inline(always)]
pub(crate) unsafe fn rcu_rdp_cpu_online(rdp: *mut RcuData) -> bool {
    (unsafe { read_once(core::ptr::addr_of!((*rdp).grpmask)) } & unsafe { rcu_rnp_online_cpus((*rdp).mynode) }) != 0
}

#[inline(always)]
pub(crate) unsafe fn rcu_watching_online() {
    if unsafe { ct_rcu_watching() } & CT_RCU_WATCHING != 0 {
        return;
    }
    unsafe { ct_state_inc(CT_RCU_WATCHING) };
}

#[inline(always)]
pub(crate) fn rcu_watching_snap_in_eqs(snap: c_int) -> bool {
    snap & CT_RCU_WATCHING == 0
}

#[export_name = "rcu_watching_snap_stopped_since"]
pub(crate) unsafe fn rcu_watching_snap_stopped_since(rdp: *mut RcuData, snap: c_int) -> bool {
    // A snapshot already in EQS means the caller supplied a corrupt/noninitial
    // snapshot.  Upstream warns and conservatively reports completion.
    if rcu_watching_snap_in_eqs(snap) {
        return true;
    }
    snap != unsafe { ct_rcu_watching_cpu_acquire((*rdp).cpu) }
}

/// Return true while the referenced integer remains zero in one EQS.
#[export_name = "rcu_watching_zero_in_eqs"]
pub(crate) unsafe extern "C" fn rcu_watching_zero_in_eqs(cpu: c_int, vp: *mut c_int) -> bool {
    let snap = unsafe { ct_rcu_watching_cpu(cpu) } & !CT_RCU_WATCHING;
    smp_rmb();
    if unsafe { read_once(vp) } != 0 {
        return false;
    }
    smp_rmb();
    snap == unsafe { ct_rcu_watching_cpu(cpu) }
}

/// Emulate a zero-duration idle period as an urgent quiescent state.
#[export_name = "rcu_momentary_eqs"]
pub(crate) unsafe extern "C" fn rcu_momentary_eqs() {
    let rdp = unsafe { rcu_data_this_cpu() };
    unsafe { write_once(core::ptr::addr_of_mut!((*rdp).rcu_need_heavy_qs), false) };
    let seq = unsafe { ct_state_inc(2 * CT_RCU_WATCHING) } as c_int;
    // The caller must not be idle: the post-increment sample must have the
    // watching bit set.  The warning has no runtime effect in correct kernels.
    let _bad = seq & CT_RCU_WATCHING == 0;
    rcu_preempt_deferred_qs(current());
}

/// Return true when the current interrupt arrived directly from idle.
#[export_name = "rcu_is_cpu_rrupt_from_idle"]
pub(crate) unsafe fn rcu_is_cpu_rrupt_from_idle() -> bool {
    let nmi_nesting = unsafe { ct_nmi_nesting() };
    if nmi_nesting > 1 {
        return false;
    }
    if nmi_nesting == 1 {
        return true;
    }
    if nmi_nesting == 0 {
        return !unsafe { rcu_is_watching_curr_cpu() };
    }
    false
}

/// RCU read-side critical sections permitted on current CPU?
#[export_name = "rcu_is_watching"]
pub(crate) unsafe extern "C" fn rcu_is_watching() -> bool {
    unsafe { preempt_disable_notrace() };
    let ret = unsafe { rcu_is_watching_curr_cpu() };
    unsafe { preempt_enable_notrace() };
    ret
}

/// Request an urgent QS from the CPU currently running the specified task.
#[export_name = "rcu_request_urgent_qs_task"]
pub(crate) unsafe extern "C" fn rcu_request_urgent_qs_task(t: *mut bindings::task_struct) {
    compiler_barrier();
    let cpu = unsafe { task_cpu(t) };
    if !unsafe { task_curr(t) } {
        return;
    }
    let rdp = unsafe { rcu_data_cpu(cpu) };
    unsafe { smp_store_release(core::ptr::addr_of_mut!((*rdp).rcu_urgent_qs), true) };
}

/// Number of GP-sequence wrap events observed by a CPU.
#[export_name = "rcu_get_gpwrap_count"]
pub(crate) unsafe extern "C" fn rcu_get_gpwrap_count(cpu: c_int) -> c_int {
    unsafe { read_once(core::ptr::addr_of!((*rcu_data_cpu(cpu)).gpwrap_count)) as c_int }
}

/// Retrieve RCU kthread priority for rcutorture.
#[export_name = "rcu_get_gp_kthreads_prio"]
pub(crate) unsafe extern "C" fn rcu_get_gp_kthreads_prio() -> c_int {
    unsafe { read_once(core::ptr::addr_of!(kthread_prio)) }
}

/// Handle GP-sequence counter overflow relative to a possibly idle CPU.
#[export_name = "rcu_gpnum_ovf"]
pub(crate) unsafe fn rcu_gpnum_ovf(rnp: *mut RcuNode, rdp: *mut RcuData) {
    let rnp_gp = unsafe { read_once(core::ptr::addr_of!((*rnp).gp_seq)) };
    let rdp_gp = unsafe { rcu_seq_current(core::ptr::addr_of_mut!((*rdp).gp_seq)) };
    let lag = unsafe { read_once(core::ptr::addr_of!(seq_gpwrap_lag)) };
    if ulong_cmp_lt(rdp_gp.wrapping_add(lag), rnp_gp) {
        unsafe { write_once(core::ptr::addr_of_mut!((*rdp).gpwrap), true) };
        let old = unsafe { read_once(core::ptr::addr_of!((*rdp).gpwrap_count)) };
        unsafe { write_once(core::ptr::addr_of_mut!((*rdp).gpwrap_count), old.wrapping_add(1)) };
    }
    if ulong_cmp_lt(unsafe { read_once(core::ptr::addr_of!((*rdp).rcu_iw_gp_seq)) }.wrapping_add(c_ulong::MAX / 4), rnp_gp) {
        unsafe { write_once(core::ptr::addr_of_mut!((*rdp).rcu_iw_gp_seq), rnp_gp.wrapping_add(c_ulong::MAX / 4)) };
    }
}

/// Snapshot this CPU's RCU watching counter.  Return 1 if already in EQS.
#[export_name = "rcu_watching_snap_save"]
pub(crate) unsafe fn rcu_watching_snap_save(rdp: *mut RcuData) -> c_int {
    let snap = unsafe { ct_rcu_watching_cpu_acquire((*rdp).cpu) };
    unsafe { write_once(core::ptr::addr_of_mut!((*rdp).watching_snap), snap) };
    if rcu_watching_snap_in_eqs(snap) {
        unsafe { rcu_gpnum_ovf((*rdp).mynode, rdp) };
        return 1;
    }
    0
}

/// Recheck whether this CPU passed through an EQS since the saved snapshot.
///
/// Returns positive if the CPU passed through a quiescent state, negative if
/// it needs a forced reschedule, and zero otherwise.  The control flow is the
/// exact active-configuration residue of upstream rcu_watching_snap_recheck().
#[export_name = "rcu_watching_snap_recheck"]
pub(crate) unsafe fn rcu_watching_snap_recheck(rdp: *mut RcuData) -> c_int {
    let rnp = unsafe { read_once(core::ptr::addr_of!((*rdp).mynode)) };
    let mut ret: c_int = 0;

    if unsafe { rcu_watching_snap_stopped_since(rdp, (*rdp).watching_snap) } {
        unsafe { rcu_gpnum_ovf(rnp, rdp) };
        return 1;
    }

    // With CONFIG_BUG off, WARN_ON_ONCE(!rcu_rdp_cpu_online(rdp)) reduces to
    // evaluation of the condition, but the if-body is ordinary upstream code:
    // the pr_info() diagnostics still execute when the condition holds, and
    // only then does the break-things-loose return happen.
    if !unsafe { rcu_rdp_cpu_online(rdp) } {
        unsafe {
            _printk(
                b"\x016rcu: %s: grp: %d-%d level: %d ->gp_seq %ld ->completedqs %ld\n\0".as_ptr().cast(),
                b"rcu_watching_snap_recheck\0".as_ptr().cast::<c_char>(),
                read_once(core::ptr::addr_of!((*rnp).grplo)),
                read_once(core::ptr::addr_of!((*rnp).grphi)),
                read_once(core::ptr::addr_of!((*rnp).level)) as c_int,
                read_once(core::ptr::addr_of!((*rnp).gp_seq)) as c_long,
                read_once(core::ptr::addr_of!((*rnp).completedqs)) as c_long,
            );
            let mut rnp1 = rnp;
            while !rnp1.is_null() {
                _printk(
                    b"\x016rcu: %s: %d:%d ->qsmask %#lx ->qsmaskinit %#lx ->qsmaskinitnext %#lx ->rcu_gp_init_mask %#lx\n\0".as_ptr().cast(),
                    b"rcu_watching_snap_recheck\0".as_ptr().cast::<c_char>(),
                    read_once(core::ptr::addr_of!((*rnp1).grplo)),
                    read_once(core::ptr::addr_of!((*rnp1).grphi)),
                    read_once(core::ptr::addr_of!((*rnp1).qsmask)),
                    read_once(core::ptr::addr_of!((*rnp1).qsmaskinit)),
                    read_once(core::ptr::addr_of!((*rnp1).qsmaskinitnext)),
                    read_once(core::ptr::addr_of!((*rnp1).rcu_gp_init_mask)),
                );
                rnp1 = read_once(core::ptr::addr_of!((*rnp1).parent));
            }
            let online = rcu_rdp_cpu_online(rdp);
            _printk(
                b"\x016rcu: %s %d: %c online: %ld(%d) offline: %ld(%d)\n\0".as_ptr().cast(),
                b"rcu_watching_snap_recheck\0".as_ptr().cast::<c_char>(),
                read_once(core::ptr::addr_of!((*rdp).cpu)),
                if online { b'o' as c_int } else { b'.' as c_int },
                read_once(core::ptr::addr_of!((*rdp).rcu_onl_gp_seq)) as c_long,
                read_once(core::ptr::addr_of!((*rdp).rcu_onl_gp_state)) as c_int,
                read_once(core::ptr::addr_of!((*rdp).rcu_ofl_gp_seq)) as c_long,
                read_once(core::ptr::addr_of!((*rdp).rcu_ofl_gp_state)) as c_int,
            );
        }
        return 1;
    }

    let jtsq = unsafe { read_once(core::ptr::addr_of!(jiffies_to_sched_qs)) };
    let rsp = rcu_state_ptr();
    let gp_start = unsafe { read_once(core::ptr::addr_of!((*rsp).gp_start)) };
    // Preserve upstream's independent volatile jiffies samples.  They can
    // observe a tick boundary mid-function; coalescing them into one Rust
    // temporary would be a source-level timing change rather than mere code
    // generation noise.
    if !unsafe { read_once(core::ptr::addr_of!((*rdp).rcu_need_heavy_qs)) }
        && (time_after(jiffies_read(), gp_start.wrapping_add(jtsq.wrapping_mul(2)))
            || time_after(jiffies_read(), unsafe { read_once(core::ptr::addr_of!((*rsp).jiffies_resched)) })
            || unsafe { read_once(core::ptr::addr_of!((*rsp).cbovld)) } != 0)
    {
        unsafe { write_once(core::ptr::addr_of_mut!((*rdp).rcu_need_heavy_qs), true) };
        // Store rcu_need_heavy_qs before rcu_urgent_qs.
        unsafe { smp_store_release(core::ptr::addr_of_mut!((*rdp).rcu_urgent_qs), true) };
    } else if time_after(jiffies_read(), gp_start.wrapping_add(jtsq)) {
        unsafe { write_once(core::ptr::addr_of_mut!((*rdp).rcu_urgent_qs), true) };
    }

    // tick_nohz_full_cpu() is constant-false in the active configuration.
    if time_after(jiffies_read(), unsafe { read_once(core::ptr::addr_of!((*rsp).jiffies_resched)) }) {
        if time_after(
            jiffies_read(),
            unsafe { read_once(core::ptr::addr_of!((*rdp).last_fqs_resched)) }.wrapping_add(jtsq),
        ) {
            unsafe { write_once(core::ptr::addr_of_mut!((*rdp).last_fqs_resched), jiffies_read()) };
            ret = -1;
        }
        // CONFIG_IRQ_WORK is enabled.  Once per grace period, queue hardirq
        // work on the reluctant CPU to detect excessive interrupt disabling.
        if !unsafe { read_once(core::ptr::addr_of!((*rdp).rcu_iw_pending)) }
            && unsafe { read_once(core::ptr::addr_of!((*rdp).rcu_iw_gp_seq)) }
                != unsafe { read_once(core::ptr::addr_of!((*rnp).gp_seq)) }
            && (unsafe { read_once(core::ptr::addr_of!((*rnp).ffmask)) }
                & unsafe { read_once(core::ptr::addr_of!((*rdp).grpmask)) }) != 0
        {
            unsafe {
                write_once(core::ptr::addr_of_mut!((*rdp).rcu_iw_pending), true);
                write_once(
                    core::ptr::addr_of_mut!((*rdp).rcu_iw_gp_seq),
                    read_once(core::ptr::addr_of!((*rnp).gp_seq)),
                );
                irq_work_queue_on(core::ptr::addr_of_mut!((*rdp).rcu_iw), (*rdp).cpu);
            }
        }

        if unsafe { read_once(core::ptr::addr_of!(rcu_cpu_stall_cputime)) } != 0
            && unsafe { read_once(core::ptr::addr_of!((*rdp).snap_record.gp_seq)) }
                != unsafe { read_once(core::ptr::addr_of!((*rdp).gp_seq)) }
        {
            let cpu = unsafe { read_once(core::ptr::addr_of!((*rdp).cpu)) };
            let rsrp = core::ptr::addr_of_mut!((*rdp).snap_record);
            unsafe {
                write_once(
                    core::ptr::addr_of_mut!((*rsrp).cputime_irq),
                    kcpustat_field(CPUTIME_IRQ, cpu),
                );
                write_once(
                    core::ptr::addr_of_mut!((*rsrp).cputime_softirq),
                    kcpustat_field(CPUTIME_SOFTIRQ, cpu),
                );
                write_once(
                    core::ptr::addr_of_mut!((*rsrp).cputime_system),
                    kcpustat_field(CPUTIME_SYSTEM, cpu),
                );
                // arch_irq_stat_cpu() is zero in this configuration.
                write_once(
                    core::ptr::addr_of_mut!((*rsrp).nr_hardirqs),
                    kstat_cpu_irqs_sum(cpu),
                );
                write_once(
                    core::ptr::addr_of_mut!((*rsrp).nr_softirqs),
                    kstat_cpu_softirqs_sum(cpu),
                );
                write_once(
                    core::ptr::addr_of_mut!((*rsrp).nr_csw),
                    nr_context_switches_cpu(cpu),
                );
                write_once(core::ptr::addr_of_mut!((*rsrp).jiffies), jiffies_read());
                write_once(
                    core::ptr::addr_of_mut!((*rsrp).gp_seq),
                    read_once(core::ptr::addr_of!((*rdp).gp_seq)),
                );
            }
        }
    }
    ret
}

/// Note a non-preemptible lightweight quiescent state.
#[export_name = "rcu_qs"]
pub(crate) unsafe fn rcu_qs() {
    let rdp = unsafe { rcu_data_this_cpu() };
    if unsafe { read_once(core::ptr::addr_of!((*rdp).cpu_no_qs.s)) } == 0 {
        return;
    }
    unsafe { write_once(core::ptr::addr_of_mut!((*rdp).cpu_no_qs.b.norm), 0) };
    if unsafe { read_once(core::ptr::addr_of!((*rdp).cpu_no_qs.b.exp)) } != 0 {
        unsafe { crate::tree_exp::rcu_report_exp_rdp(rdp) };
    }
}

/// Register an urgently requested quiescent state.
#[export_name = "rcu_all_qs"]
pub(crate) unsafe extern "C" fn rcu_all_qs() {
    let rdp_raw = unsafe { rcu_data_this_cpu() };
    if !unsafe { read_once(core::ptr::addr_of!((*rdp_raw).rcu_urgent_qs)) } {
        return;
    }
    unsafe { preempt_disable() };
    let rdp = unsafe { rcu_data_this_cpu() };
    if !unsafe { smp_load_acquire(core::ptr::addr_of!((*rdp).rcu_urgent_qs)) } {
        unsafe { preempt_enable() };
        return;
    }
    unsafe { write_once(core::ptr::addr_of_mut!((*rdp).rcu_urgent_qs), false) };
    if unsafe { read_once(core::ptr::addr_of!((*rdp).rcu_need_heavy_qs)) } {
        let flags = unsafe { local_irq_save() };
        unsafe { rcu_momentary_eqs() };
        unsafe { local_irq_restore(flags) };
    }
    unsafe { rcu_qs() };
    unsafe { preempt_enable() };
}

/// Note a non-preemptible context switch.  Caller has interrupts disabled.
#[export_name = "rcu_note_context_switch"]
pub(crate) unsafe extern "C" fn rcu_note_context_switch(preempt: bool) {
    unsafe { rcu_qs() };
    let rdp = unsafe { rcu_data_this_cpu() };
    if unsafe { smp_load_acquire(core::ptr::addr_of!((*rdp).rcu_urgent_qs)) } {
        unsafe { write_once(core::ptr::addr_of_mut!((*rdp).rcu_urgent_qs), false) };
        if unsafe { read_once(core::ptr::addr_of!((*rdp).rcu_need_heavy_qs)) } {
            unsafe { rcu_momentary_eqs() };
        }
    }
    unsafe { rcu_tasks_qs_inline(current(), preempt) };
}

/// Report deferred expedited QS state, if any, in the non-preemptible flavor.
#[export_name = "rcu_preempt_deferred_qs"]
pub(crate) unsafe extern "C" fn rcu_preempt_deferred_qs(_t: *mut bindings::task_struct) {
    let rdp = unsafe { rcu_data_this_cpu() };
    if unsafe { read_once(core::ptr::addr_of!((*rdp).cpu_no_qs.b.exp)) } != 0 {
        unsafe { crate::tree_exp::rcu_report_exp_rdp(rdp) };
    }
}

#[inline(always)]
pub(crate) unsafe fn rcu_preempt_blocked_readers_cgp(_rnp: *mut RcuNode) -> c_int {
    0
}
#[inline(always)]
pub(crate) unsafe fn rcu_preempt_has_tasks(_rnp: *mut RcuNode) -> bool {
    false
}
#[inline(always)]
pub(crate) unsafe fn rcu_preempt_need_deferred_qs(_t: *mut bindings::task_struct) -> bool {
    false
}
#[inline(always)]
pub(crate) unsafe fn rcu_preempt_check_blocked_tasks(rnp: *mut RcuNode) {
    // Correct non-preemptible operation never leaves readers in ->qsmask here.
    let _ = unsafe { read_once(core::ptr::addr_of!((*rnp).qsmask)) };
}
#[inline(always)]
pub(crate) unsafe fn rcu_preempt_deferred_qs_init(_rdp: *mut RcuData) {}
#[inline(always)]
pub(crate) unsafe fn dump_blkd_tasks(rnp: *mut RcuNode, _ncheck: c_int) {
    let _ = unsafe { list_empty(core::ptr::addr_of!((*rnp).blkd_tasks)) };
}
#[inline(always)]
pub(crate) unsafe fn rcu_initiate_boost(rnp: *mut RcuNode, flags: c_ulong) {
    unsafe { raw_spin_unlock_irqrestore(core::ptr::addr_of_mut!((*rnp).lock), flags) }
}
#[inline(always)]
pub(crate) unsafe fn rcu_preempt_boost_start_gp(_rnp: *mut RcuNode) {}
#[inline(always)]
pub(crate) unsafe fn rcu_spawn_one_boost_kthread(_rnp: *mut RcuNode) {}
#[inline(always)]
pub(crate) unsafe fn rcu_nohz_full_cpu() -> bool {
    false
}

/// Non-preemptible flavor hook from the scheduling-clock interrupt.
pub(crate) unsafe fn rcu_flavor_sched_clock_irq(user: bool) {
    const HARDIRQ_OFFSET: c_int = 1 << 24;
    if user || unsafe { rcu_is_cpu_rrupt_from_idle() } || preempt_count() == HARDIRQ_OFFSET {
        unsafe { rcu_qs() };
    }
}

/// No preemptible readers can exist in this flavor.
#[export_name = "exit_rcu"]
pub(crate) unsafe extern "C" fn exit_rcu() {}

/// Mark softirq execution as a quiescent state.
#[export_name = "rcu_softirq_qs"]
pub(crate) unsafe extern "C" fn rcu_softirq_qs() {
    unsafe { rcu_qs() };
    unsafe { rcu_preempt_deferred_qs(current()) };
    unsafe { rcu_tasks_qs_inline(current(), false) };
}

#[inline(always)]
pub(crate) unsafe fn rcu_is_callbacks_kthread(rdp: *mut RcuData) -> bool {
    unsafe { read_once(core::ptr::addr_of!((*rdp).rcu_cpu_kthread_task)) == current() }
}

/// Report strict grace-period quiescent states at the outermost RCU read-side
/// unlock.  CONFIG_RCU_STRICT_GRACE_PERIOD is off, so the normal unlock fast
/// path never invokes this function, but the exported interface and body are
/// present exactly as upstream.
#[export_name = "rcu_read_unlock_strict"]
pub(crate) unsafe extern "C" fn rcu_read_unlock_strict() {
    if irqs_disabled() || in_atomic_preempt_off()
        || unsafe { read_once(core::ptr::addr_of!((*rcu_state_ptr()).gp_kthread)) }.is_null()
    {
        return;
    }

    // rcu_report_qs_rdp() can only be invoked with a stable rdp and from the
    // local CPU.  The in_atomic_preempt_off() check ensures that this is the
    // final preempt-count level held by __rcu_read_unlock().
    let rdp = unsafe { rcu_data_this_cpu() };
    unsafe { write_once(core::ptr::addr_of_mut!((*rdp).cpu_no_qs.b.norm), 0) };
    unsafe { rcu_report_qs_rdp(rdp) };

    // rcu_unlock_delay is a static int whose module_param() exists only under
    // CONFIG_RCU_STRICT_GRACE_PERIOD.  With strict grace periods off, no code
    // anywhere can write it, so upstream constant-folds udelay(rcu_unlock_delay)
    // to __const_udelay(0): the oracle tail-calls __const_udelay with a zero
    // argument and the static disappears from the object entirely.
    unsafe { __const_udelay(0) };
}
