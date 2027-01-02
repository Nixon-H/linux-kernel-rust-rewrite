// SPDX-License-Identifier: GPL-2.0+
//! RCU CPU stall warnings for normal RCU grace periods: timeout calculation,
//! stall detection, diagnostics printing, forward-progress checks, and the
//! sysrq/panic interaction edges, translated from `kernel/rcu/tree_stall.h`
//! in the active no-PREEMPT_RCU, no-SYSCTL, no-SYSFS configuration.

use kernel::bindings;
use kernel::ffi::{c_char, c_int, c_long, c_uint, c_ulong, c_void};

use crate::tree_abi::*;
use crate::tree_plugin::rcu_watching_snap_in_eqs;

// CONFIG_PROVE_RCU is off, so there is no extra stall delay delta.
pub(crate) const RCU_STALL_DELAY_DELTA: c_ulong = 0;
pub(crate) const RCU_STALL_MIGHT_MIN: c_ulong = 2 * HZ;

// TASK_REPORT bits used by task_state_index().
pub(crate) const __TASK_STOPPED: c_uint = 0x4;
pub(crate) const __TASK_TRACED: c_uint = 0x8;
pub(crate) const EXIT_DEAD: c_uint = 0x10;
pub(crate) const EXIT_ZOMBIE: c_uint = 0x20;
pub(crate) const TASK_PARKED: c_uint = 0x40;
pub(crate) const TASK_RTLOCK_WAIT: c_uint = 0x1000;
pub(crate) const TASK_FROZEN: c_uint = 0x8000;
pub(crate) const TASK_REPORT: c_uint = TASK_INTERRUPTIBLE
    | TASK_UNINTERRUPTIBLE
    | __TASK_STOPPED
    | __TASK_TRACED
    | EXIT_DEAD
    | EXIT_ZOMBIE
    | TASK_PARKED;
pub(crate) const TASK_REPORT_IDLE: c_uint = TASK_REPORT + 1;

#[inline(always)]
fn fls32(x: c_uint) -> c_int {
    if x == 0 {
        0
    } else {
        (31 - x.leading_zeros() as i32) + 1
    }
}

#[inline(always)]
pub(crate) fn jiffies_to_msecs(j: c_ulong) -> c_uint {
    // MSEC_PER_SEC / HZ == 4 exactly in the active HZ=250 configuration.
    (4usize.wrapping_mul(j)) as c_uint
}

#[inline(always)]
pub(crate) unsafe fn div_u64(dividend: u64, divisor: u64) -> u64 {
    dividend / divisor
}

/// Position-of-last-set-bit task state decoding used by stall printouts.
#[inline(always)]
unsafe fn task_state_index(tsk: *const bindings::task_struct) -> c_uint {
    let tsk_state = unsafe { read_once(core::ptr::addr_of!((*tsk).__state)) };
    let tsk_exit_state = unsafe { read_once(core::ptr::addr_of!((*tsk).exit_state)) };
    let mut state = (tsk_state | tsk_exit_state as u32) & TASK_REPORT;
    if (tsk_state & TASK_IDLE) == TASK_IDLE {
        state = TASK_REPORT_IDLE;
    }
    if (tsk_state & TASK_RTLOCK_WAIT) != 0 || (tsk_state & TASK_FROZEN) != 0 {
        state = TASK_UNINTERRUPTIBLE;
    }
    fls32(state) as c_uint
}

/// Exact `task_state_to_char()` composition from include/linux/sched.h.
#[export_name = "task_state_to_char"]
pub(crate) unsafe fn task_state_to_char(tsk: *mut bindings::task_struct) -> c_char {
    // state_char[] = "RSDTtXZPI".
    const STATE_CHAR: &[u8; 10] = b"RSDTtXZPI\0";
    let idx = unsafe { task_state_index(tsk) } as usize;
    STATE_CHAR[idx.min(9)] as c_char
}

#[inline(always)]
unsafe fn cpumask_next(cpu: c_int, mask: *const bindings::cpumask) -> c_int {
    // NR_CPUS=2 active composition: scan the small possible word directly.
    let word = unsafe { read_once((*mask).bits.as_ptr()) };
    let mut next = cpu.wrapping_add(1);
    while next < NR_CPUS as c_int {
        if word.wrapping_shr(next as u32) & 1 != 0 {
            return next;
        }
        next = next.wrapping_add(1);
    }
    NR_CPUS as c_int
}

/// Is the CPU offline in the active configuration?
#[inline(always)]
pub(crate) unsafe fn cpu_is_offline(cpu: c_int) -> bool {
    !unsafe { cpu_online(cpu) }
}

/// First leaf node of the rcu_state hierarchy.
#[inline(always)]
pub(crate) unsafe fn rcu_first_leaf_node() -> *mut RcuNode {
    // rcu_first_leaf_node() is rcu_state.level[rcu_num_lvls - 1].
    let lvl = unsafe { read_once(core::ptr::addr_of!(rcu_num_lvls)) };
    unsafe {
        let levels = core::ptr::addr_of_mut!((*rcu_state_ptr()).level) as *mut *mut RcuNode;
        read_once(levels.add(lvl.wrapping_sub(1) as usize))
    }
}

#[inline(always)]
pub(crate) unsafe fn rcu_is_leaf_node_rnp(rnp: *mut RcuNode) -> bool {
    (unsafe { read_once(core::ptr::addr_of!((*rnp).level)) }) as c_int == (unsafe { read_once(core::ptr::addr_of!(rcu_num_lvls)) }) - 1
}

/// Iterate the leaf rcu_node structures, invoking the closure for each.
/// This is the exact control-flow shape of rcu_for_each_leaf_node().
#[inline(always)]
pub(crate) unsafe fn for_each_leaf_node(mut body: impl FnMut(*mut RcuNode)) {
    let mut rnp = unsafe { rcu_first_leaf_node() };
    let base = core::ptr::addr_of_mut!((*rcu_state_ptr()).node) as *mut RcuNode;
    let nnodes = unsafe { read_once(core::ptr::addr_of!(rcu_num_nodes)) };
    let end = unsafe { base.add(nnodes as usize) };
    while rnp < end {
        body(rnp);
        rnp = unsafe { rnp.add(1) };
    }
}

/// Iterate the possible CPUs of one leaf node, exact upstream loop shape.
#[inline(always)]
pub(crate) unsafe fn for_each_leaf_node_possible_cpu(rnp: *mut RcuNode, mut body: impl FnMut(c_int)) {
    let grplo = unsafe { read_once(core::ptr::addr_of!((*rnp).grplo)) };
    let grphi = unsafe { read_once(core::ptr::addr_of!((*rnp).grphi)) };
    let mut cpu = unsafe { cpumask_next(grplo.wrapping_sub(1), core::ptr::addr_of!(__cpu_possible_mask)) };
    while cpu <= grphi {
        body(cpu);
        cpu = unsafe { cpumask_next(cpu, core::ptr::addr_of!(__cpu_possible_mask)) };
    }
}

/// Leaf-node cpu bitmask helper shared with the expedited-scan module.
#[inline(always)]
pub(crate) unsafe fn leaf_node_cpu_bit(rnp: *mut RcuNode, cpu: c_int) -> c_ulong {
    let grplo = unsafe { read_once(core::ptr::addr_of!((*rnp).grplo)) };
    1usize.wrapping_shl(cpu.wrapping_sub(grplo) as u32)
}

//////////////////////////////////////////////////////////////////////////////
//
// Controlling CPU stall warnings, including delay calculation.

/// Limit-check stall timeouts specified at boottime and runtime.
///
/// Returns the timeout in jiffies for an expedited grace period.
#[export_name = "rcu_exp_jiffies_till_stall_check"]
pub(crate) unsafe extern "C" fn rcu_exp_jiffies_till_stall_check() -> c_int {
    let mut cpu_stall_timeout = unsafe { read_once(core::ptr::addr_of!(rcu_exp_cpu_stall_timeout)) };
    let exp_stall_delay_delta: c_int = 0;

    // Zero says to use rcu_cpu_stall_timeout, but in milliseconds.
    if cpu_stall_timeout == 0 {
        cpu_stall_timeout = jiffies_to_msecs(unsafe { rcu_jiffies_till_stall_check() } as c_ulong) as c_int;
    }

    // Limit check must be consistent with the Kconfig limits for
    // CONFIG_RCU_EXP_CPU_STALL_TIMEOUT, so check the allowed range.
    // The minimum clamped value is "2UL", because at least one full
    // tick has to be guaranteed.
    let ms = cpu_stall_timeout as c_uint;
    let xj = unsafe { __msecs_to_jiffies(ms as c_ulong) };
    let mut till_stall_check = xj;
    if till_stall_check < 2 {
        till_stall_check = 2;
    }
    if till_stall_check > 300 * HZ {
        till_stall_check = 300 * HZ;
    }
    let till_stall_check = till_stall_check;

    if cpu_stall_timeout != 0 && jiffies_to_msecs(till_stall_check) as c_int != cpu_stall_timeout {
        unsafe {
            write_once(
                core::ptr::addr_of!(rcu_exp_cpu_stall_timeout) as *mut c_int,
                jiffies_to_msecs(till_stall_check) as c_int,
            )
        };
    }

    // CONFIG_PROVE_RCU is off, so no extra ~25% delta is added.
    (till_stall_check as c_int).wrapping_add(exp_stall_delay_delta)
}

/// Limit-check stall timeouts specified at boottime and runtime.
#[export_name = "rcu_jiffies_till_stall_check"]
pub(crate) unsafe extern "C" fn rcu_jiffies_till_stall_check() -> c_int {
    let mut till_stall_check = unsafe { read_once(core::ptr::addr_of!(rcu_cpu_stall_timeout)) };

    // Limit check must be consistent with the Kconfig limits
    // for CONFIG_RCU_CPU_STALL_TIMEOUT.
    if till_stall_check < 3 {
        unsafe { write_once(core::ptr::addr_of!(rcu_cpu_stall_timeout) as *mut c_int, 3) };
        till_stall_check = 3;
    } else if till_stall_check > 300 {
        unsafe { write_once(core::ptr::addr_of!(rcu_cpu_stall_timeout) as *mut c_int, 300) };
        till_stall_check = 300;
    }
    till_stall_check * HZ as c_int + RCU_STALL_DELAY_DELTA as c_int
}

/// Don't do RCU CPU stall warnings during long sysrq printouts.
#[export_name = "rcu_sysrq_start"]
pub(crate) unsafe extern "C" fn rcu_sysrq_start() {
    if unsafe { read_once(core::ptr::addr_of!(rcu_cpu_stall_suppress)) } == 0 {
        unsafe { write_once(core::ptr::addr_of!(rcu_cpu_stall_suppress) as *mut c_int, 2) };
    }
}

/// End sysrq suppression of RCU CPU stall warnings.
#[export_name = "rcu_sysrq_end"]
pub(crate) unsafe extern "C" fn rcu_sysrq_end() {
    if unsafe { read_once(core::ptr::addr_of!(rcu_cpu_stall_suppress)) } == 2 {
        unsafe { write_once(core::ptr::addr_of!(rcu_cpu_stall_suppress) as *mut c_int, 0) };
    }
}

/// Don't print RCU CPU stall warnings during a kernel panic.
#[export_name = "rcu_panic"]
unsafe extern "C" fn rcu_panic(
    _this: *mut bindings::notifier_block,
    _ev: c_ulong,
    _ptr: *mut c_void,
) -> c_int {
    unsafe { write_once(core::ptr::addr_of!(rcu_cpu_stall_suppress) as *mut c_int, 1) };
    NOTIFY_DONE
}

/// Panic notifier block, exactly as upstream statically initializes it.
#[export_name = "rcu_panic_block"]
pub(crate) static mut rcu_panic_block: bindings::notifier_block = bindings::notifier_block {
    notifier_call: Some(rcu_panic),
    next: core::ptr::null_mut(),
    priority: 0,
};

/// Register the RCU panic notifier at early-init time.
///
/// Exact upstream behavior: this function is present in `.init.text` and
/// referenced by the `.initcallearly.init` table even though its body is small.
#[link_section = ".init.text"]
#[export_name = "check_cpu_stall_init"]
unsafe extern "C" fn check_cpu_stall_init() -> c_int {
    unsafe {
        atomic_notifier_chain_register(
            core::ptr::addr_of_mut!(panic_notifier_list),
            core::ptr::addr_of_mut!(rcu_panic_block),
        )
    };
    0
}

/// Registering the stall sysctl table is a complete no-op in the active
/// no-CONFIG_SYSCTL configuration, but the initcall function and its table
/// record exist exactly as in the oracle object.
#[link_section = ".init.text"]
#[export_name = "init_rcu_stall_sysctl"]
unsafe extern "C" fn init_rcu_stall_sysctl() -> c_int {
    // register_sysctl_init() is an empty static inline without CONFIG_SYSCTL.
    0
}

/// Is the RCU CPU stall warning machinery currently suppressed?
#[export_name = "rcu_stall_is_suppressed"]
pub(crate) unsafe fn rcu_stall_is_suppressed() -> bool {
    (unsafe { read_once(core::ptr::addr_of!(rcu_cpu_stall_suppress)) } != 0)
        || unsafe { rcu_stall_is_suppressed_at_boot() }
}

/// Boot-time suppression predicate shared with rcu.h's inline.
#[inline(always)]
pub(crate) unsafe fn rcu_stall_is_suppressed_at_boot() -> bool {
    (unsafe { read_once(core::ptr::addr_of!(rcu_cpu_stall_suppress_at_boot)) }) != 0
        && !unsafe { rcu_inkernel_boot_has_ended() }
}

/// If so specified via sysctl, panic, yielding cleaner stall-warning output.
#[export_name = "panic_on_rcu_stall.isra.0"]
pub(crate) unsafe fn panic_on_rcu_stall(_stalled_mask: *const bindings::cpumask) {
    // cpu_stall static: upstream uses a function-local static counter.
    #[export_name = "cpu_stall.16"]
    static mut CPU_STALL: c_int = 0;

    // CONFIG_SCHED_CLASS_EXT is off: scx_rcu_cpu_stall() always returns false,
    // so there is no deferral edge here in the active configuration.
    unsafe {
        let p = core::ptr::addr_of_mut!(CPU_STALL);
        *p = read_once(p).wrapping_add(1);
        if read_once(p) < read_once(core::ptr::addr_of!(sysctl_max_rcu_stall_to_panic)) {
            return;
        }
    }

    if unsafe { read_once(core::ptr::addr_of!(sysctl_panic_on_rcu_stall)) } != 0 {
        unsafe { panic(b"RCU Stall\n\0".as_ptr().cast()) }
    }
}

/// Restart stall-warning timeout for current grace period.
///
/// The caller must disable hard irqs.
#[export_name = "rcu_cpu_stall_reset"]
pub(crate) unsafe extern "C" fn rcu_cpu_stall_reset() {
    unsafe {
        write_once(core::ptr::addr_of_mut!((*rcu_state_ptr()).nr_fqs_jiffies_stall), 3);
        write_once(core::ptr::addr_of_mut!((*rcu_state_ptr()).jiffies_stall), ULONG_MAX);
    }
}

//////////////////////////////////////////////////////////////////////////////
//
// Interaction with RCU grace periods

/// Start of new grace period, so record stall time (and forcing times).
pub(crate) unsafe fn record_gp_stall_check_time() {
    let j = jiffies_read();
    let j1 = unsafe { rcu_jiffies_till_stall_check() } as c_ulong;

    unsafe {
        write_once(core::ptr::addr_of_mut!((*rcu_state_ptr()).gp_start), j);
        // ->gp_start before ->jiffies_stall and caller's ->gp_seq.
        smp_mb();
        write_once(core::ptr::addr_of_mut!((*rcu_state_ptr()).nr_fqs_jiffies_stall), 0);
        write_once(core::ptr::addr_of_mut!((*rcu_state_ptr()).jiffies_stall), j.wrapping_add(j1));
        (*rcu_state_ptr()).jiffies_resched = j.wrapping_add(j1 / 2);
        (*rcu_state_ptr()).n_force_qs_gpstart = read_once(core::ptr::addr_of!((*rcu_state_ptr()).n_force_qs));
    }
}

/// Zero ->ticks_this_gp and snapshot the number of RCU softirq handlers.
pub(crate) unsafe fn zero_cpu_stall_ticks(rdp: *mut RcuData) {
    unsafe {
        (*rdp).ticks_this_gp = 0;
        (*rdp).softirq_snap = kstat_softirqs_cpu(RCU_SOFTIRQ as c_uint, smp_processor_id());
        write_once(core::ptr::addr_of_mut!((*rdp).last_fqs_resched), jiffies_read());
    }
}

/// Number of RCU softirq invocations on the given CPU.
#[inline(always)]
pub(crate) unsafe fn kstat_softirqs_cpu(irq: c_uint, cpu: c_int) -> c_uint {
    let ks = unsafe { per_cpu_ptr(core::ptr::addr_of!(kstat), cpu) };
    unsafe { read_once(core::ptr::addr_of!((*ks).softirqs[irq as usize])) }
}

/// Sum of softirq invocations on the given CPU.
#[inline(always)]
pub(crate) unsafe fn kstat_cpu_softirqs_sum(cpu: c_int) -> c_uint {
    let mut sum: c_uint = 0;
    for i in 0..NR_SOFTIRQS {
        sum = sum.wrapping_add(unsafe { kstat_softirqs_cpu(i as c_uint, cpu) });
    }
    sum
}

/// Total interrupts on the given CPU.
#[inline(always)]
pub(crate) unsafe fn kstat_cpu_irqs_sum(cpu: c_int) -> c_ulong {
    let ks = unsafe { per_cpu_ptr(core::ptr::addr_of!(kstat), cpu) };
    unsafe { read_once(core::ptr::addr_of!((*ks).irqs_sum)) }
}

/// Fetch one cpustat counter for the given CPU.
#[inline(always)]
pub(crate) unsafe fn kcpustat_field(usage: usize, cpu: c_int) -> u64 {
    // CONFIG_NO_HZ_COMMON is off, so struct kernel_cpustat is only cpustat[].
    let kc = unsafe { per_cpu_ptr(core::ptr::addr_of!(kernel_cpustat), cpu) };
    unsafe { read_once(core::ptr::addr_of!((*kc).cpustat[usage])) }
}

/// 32-bit atomic xchg composition used by rcu_ftrace_dump()'s once latch.
#[inline(always)]
unsafe fn atomic_xchg32(p: *mut bindings::atomic_t, new: c_int) -> c_int {
    let mut oldv = new;
    unsafe {
        core::arch::asm!(
            "xchgl {oldv:e}, ({p})",
            oldv = inout(reg) oldv,
            p = in(reg) p,
            options(att_syntax, nostack),
        );
    }
    oldv
}

/// One-shot ftrace-dump side effects from rcu_ftrace_dump(DUMP_ALL).
///
/// CONFIG_TRACING/CONFIG_RCU_TRACE are off, so tracing_off() and
/// ftrace_dump() themselves compile away.  The once-latch atomic and the
/// CONFIG_RCU_STALL_COMMON suppress/unsuppress manipulation do not.
#[inline(always)]
unsafe fn rcu_ftrace_dump_once(beenhere: *mut bindings::atomic_t) {
    if unsafe { atomic_read(beenhere) } == 0 && unsafe { atomic_xchg32(beenhere, 1) } == 0 {
        let suppress = core::ptr::addr_of!(rcu_cpu_stall_suppress) as *mut c_int;
        if unsafe { read_once(core::ptr::addr_of!(rcu_cpu_stall_suppress)) } == 0 {
            unsafe { write_once(suppress, 3) };
        }
        if unsafe { read_once(core::ptr::addr_of!(rcu_cpu_stall_suppress)) } == 3 {
            unsafe { write_once(suppress, 0) };
        }
    }
}

/// If too much time has passed in the current grace period, and if
/// so configured, go kick the relevant kthreads.
#[export_name = "rcu_stall_kick_kthreads"]
pub(crate) unsafe fn rcu_stall_kick_kthreads() {
    #[export_name = "___rfd_beenhere.18"]
    static mut RFD_BEENHERE: bindings::atomic_t = bindings::atomic_t { counter: 0 };
    if unsafe { read_once(core::ptr::addr_of!(rcu_kick_kthreads)) } == false {
        return;
    }
    let j = unsafe { read_once(core::ptr::addr_of!((*rcu_state_ptr()).jiffies_kick_kthreads)) };
    if time_after(jiffies_read(), j)
        && !unsafe { read_once(core::ptr::addr_of!((*rcu_state_ptr()).gp_kthread)) }.is_null()
        && (unsafe { crate::tree_core::rcu_gp_in_progress() }
            || unsafe { read_once(core::ptr::addr_of!((*rcu_state_ptr()).gp_flags)) } != 0)
    {
        // WARN_ONCE() is printout-only with CONFIG_BUG disabled, but the
        // following rcu_ftrace_dump() once latch and stall-suppress update
        // remain live even though tracing itself is compiled out.
        unsafe { rcu_ftrace_dump_once(core::ptr::addr_of_mut!(RFD_BEENHERE)) };
        unsafe {
            wake_up_process(read_once(core::ptr::addr_of!((*rcu_state_ptr()).gp_kthread)));
            write_once(
                core::ptr::addr_of_mut!((*rcu_state_ptr()).jiffies_kick_kthreads),
                j.wrapping_add(HZ),
            );
        }
    }
}

/// Handler for the irq_work request posted about halfway into the RCU CPU
/// stall timeout, and used to detect excessive irq disabling.
#[export_name = "rcu_iw_handler"]
pub(crate) unsafe extern "C" fn rcu_iw_handler(iwp: *mut bindings::irq_work) {
    let rdp = container_of!(iwp, RcuData, rcu_iw);
    let rnp = unsafe { read_once(core::ptr::addr_of!((*rdp).mynode)) };
    unsafe { raw_spin_lock(core::ptr::addr_of_mut!((*rnp).lock)) };
    // WARN_ON_ONCE(!rdp->rcu_iw_pending) is a printout-only edge here.
    if unsafe { read_once(core::ptr::addr_of!((*rdp).rcu_iw_pending)) } {
        unsafe {
            write_once(
                core::ptr::addr_of_mut!((*rdp).rcu_iw_gp_seq),
                read_once(core::ptr::addr_of!((*rnp).gp_seq)),
            );
            write_once(core::ptr::addr_of_mut!((*rdp).rcu_iw_pending), false);
        }
    }
    unsafe { raw_spin_unlock(core::ptr::addr_of_mut!((*rnp).lock)) };
}

//////////////////////////////////////////////////////////////////////////////
//
// Printing RCU CPU stall warnings

/// Non-preemptible RCU never has tasks blocking the grace period.
pub(crate) unsafe fn rcu_print_detail_task_stall_rnp(_rnp: *mut RcuNode) {}

/// Non-preemptible RCU never has to check for tasks in read-side critical
/// sections; this half only releases the node lock exactly like upstream.
pub(crate) unsafe fn rcu_print_task_stall(rnp: *mut RcuNode, flags: c_ulong) -> c_int {
    unsafe { raw_spin_unlock_irqrestore(core::ptr::addr_of_mut!((*rnp).lock), flags) };
    0
}

/// Convert a ->gp_state value to a character string.
pub(crate) unsafe fn gp_state_getname(gs: i16) -> *const c_char {
    // Exact upstream string table content, in gp_state order.
    const NAMES: [&[u8]; 9] = [
        b"RCU_GP_IDLE\0",
        b"RCU_GP_WAIT_GPS\0",
        b"RCU_GP_DONE_GPS\0",
        b"RCU_GP_ONOFF\0",
        b"RCU_GP_INIT\0",
        b"RCU_GP_WAIT_FQS\0",
        b"RCU_GP_DOING_FQS\0",
        b"RCU_GP_CLEANUP\0",
        b"RCU_GP_CLEANED\0",
    ];
    if gs < 0 || gs as usize >= NAMES.len() {
        return b"???\0".as_ptr().cast();
    }
    NAMES[gs as usize].as_ptr().cast()
}

/// Is the RCU grace-period kthread being starved of CPU time?
pub(crate) unsafe fn rcu_is_gp_kthread_starving(jp: *mut c_ulong) -> bool {
    let j = jiffies_read().wrapping_sub(unsafe { read_once(core::ptr::addr_of!((*rcu_state_ptr()).gp_activity)) });
    if !jp.is_null() {
        unsafe { *jp = j };
    }
    j > 2 * HZ
}

/// Is the RCU-callbacks kthread for this CPU being starved of CPU time?
pub(crate) unsafe fn rcu_is_rcuc_kthread_starving(rdp: *mut RcuData, jp: *mut c_ulong) -> bool {
    let rcuc = unsafe { read_once(core::ptr::addr_of!((*rdp).rcu_cpu_kthread_task)) };
    if rcuc.is_null() {
        return false;
    }

    let cpu = unsafe { task_cpu(rcuc) };
    if unsafe { cpu_is_offline(cpu) } || unsafe { idle_cpu(cpu) } {
        return false;
    }

    let j = jiffies_read().wrapping_sub(unsafe { read_once(core::ptr::addr_of!((*rdp).rcuc_activity)) });
    if !jp.is_null() {
        unsafe { *jp = j };
    }
    j > 2 * HZ
}

/// Print out diagnostic cpustat information for the specified stalled CPU.
pub(crate) unsafe fn print_cpu_stat_info(cpu: c_int) {
    let rdp = unsafe { rcu_data_cpu(cpu) };

    if unsafe { read_once(core::ptr::addr_of!(rcu_cpu_stall_cputime)) } == 0 {
        return;
    }

    let rsrp = core::ptr::addr_of_mut!((*rdp).snap_record);
    if unsafe { read_once(core::ptr::addr_of!((*rsrp).gp_seq)) } != unsafe { read_once(core::ptr::addr_of!((*rdp).gp_seq)) } {
        return;
    }

    let cputime_irq = unsafe { kcpustat_field(CPUTIME_IRQ, cpu) };
    let cputime_softirq = unsafe { kcpustat_field(CPUTIME_SOFTIRQ, cpu) };
    let cputime_system = unsafe { kcpustat_field(CPUTIME_SYSTEM, cpu) };

    unsafe {
        _printk(b"\x013rcu: \t         hardirqs   softirqs   csw/system\n\0".as_ptr().cast());
        _printk(
            b"\x013rcu: \t number: %8lld %10d %12lld\n\0".as_ptr().cast(),
            (kstat_cpu_irqs_sum(cpu) as i64).wrapping_sub(read_once(core::ptr::addr_of!((*rsrp).nr_hardirqs)) as i64),
            (kstat_cpu_softirqs_sum(cpu) as i64).wrapping_sub(read_once(core::ptr::addr_of!((*rsrp).nr_softirqs)) as i64),
            (nr_context_switches_cpu(cpu) as i64).wrapping_sub(read_once(core::ptr::addr_of!((*rsrp).nr_csw)) as i64),
        );
        _printk(
            b"\x013rcu: \tcputime: %8lld %10lld %12lld   ==> %d(ms)\n\0".as_ptr().cast(),
            div_u64(cputime_irq.wrapping_sub(read_once(core::ptr::addr_of!((*rsrp).cputime_irq))), NSEC_PER_MSEC as u64) as i64,
            div_u64(cputime_softirq.wrapping_sub(read_once(core::ptr::addr_of!((*rsrp).cputime_softirq))), NSEC_PER_MSEC as u64) as i64,
            div_u64(cputime_system.wrapping_sub(read_once(core::ptr::addr_of!((*rsrp).cputime_system))), NSEC_PER_MSEC as u64) as i64,
            jiffies_to_msecs(jiffies_read().wrapping_sub(read_once(core::ptr::addr_of!((*rsrp).jiffies)))) as c_int,
        );
    }
}

/// Print out diagnostic information for the specified stalled CPU.
#[export_name = "print_cpu_stall_info"]
pub(crate) unsafe fn print_cpu_stall_info(cpu: c_int) {
    let rdp = unsafe { rcu_data_cpu(cpu) };
    let mut buf = [0u8; 32];

    // touch_nmi_watchdog() compiles to nothing in the active configuration.

    let mut ticks_value = rcu_seq_ctr(
        unsafe { read_once(core::ptr::addr_of!((*rcu_state_ptr()).gp_seq)) }
            .wrapping_sub(unsafe { read_once(core::ptr::addr_of!((*rdp).gp_seq)) }),
    );
    let ticks_title: *const c_char;
    if ticks_value != 0 {
        ticks_title = b"GPs behind\0".as_ptr().cast();
    } else {
        ticks_title = b"ticks this GP\0".as_ptr().cast();
        ticks_value = unsafe { read_once(core::ptr::addr_of!((*rdp).ticks_this_gp)) };
    }
    let delta = rcu_seq_ctr(
        unsafe { read_once(core::ptr::addr_of!((*(*rdp).mynode).gp_seq)) }
            .wrapping_sub(unsafe { read_once(core::ptr::addr_of!((*rdp).rcu_iw_gp_seq)) }),
    );
    let falsepositive = unsafe { rcu_is_gp_kthread_starving(core::ptr::null_mut()) }
        && unsafe { rcu_watching_snap_in_eqs(ct_rcu_watching_cpu(cpu)) };
    let mut j: c_ulong = 0;
    let rcuc_starved = unsafe { rcu_is_rcuc_kthread_starving(rdp, core::ptr::addr_of_mut!(j)) };
    if rcuc_starved {
        // Print signed value, as negative values indicate a probable bug.
        unsafe {
            snprintf(
                buf.as_mut_ptr().cast(),
                buf.len(),
                b" rcuc=%ld jiffies(starved)\0".as_ptr().cast(),
                j as c_long,
            )
        };
    }
    let onlinech = if unsafe { cpu_online(cpu) } { b'O' } else { b'.' };
    let grpmask = unsafe { read_once(core::ptr::addr_of!((*rdp).grpmask)) };
    let qsmaskinit = unsafe { read_once(core::ptr::addr_of!((*(*rdp).mynode).qsmaskinit)) };
    let qsmaskinitnext = unsafe { read_once(core::ptr::addr_of!((*(*rdp).mynode).qsmaskinitnext)) };
    let och = if grpmask & qsmaskinit != 0 { b'o' } else { b'.' };
    let nch = if grpmask & qsmaskinitnext != 0 { b'N' } else { b'.' };
    // CONFIG_IRQ_WORK is enabled in the active configuration.
    let iwch: c_char = if unsafe { read_once(core::ptr::addr_of!((*rdp).rcu_iw_pending)) } {
        (if delta < 9 { delta } else { 9 }) as u8 as c_char + b'0' as c_char
    } else if delta == 0 {
        b'!' as c_char
    } else {
        b'.' as c_char
    };
    let ctw = unsafe { ct_rcu_watching_cpu(cpu) };
    let ctn = unsafe { ct_nesting_cpu(cpu) };
    let ctnmi = unsafe { ct_nmi_nesting_cpu(cpu) };
    let softirq_snap = unsafe { read_once(core::ptr::addr_of!((*rdp).softirq_snap)) };
    let ksoft = unsafe { kstat_softirqs_cpu(RCU_SOFTIRQ as c_uint, cpu) };
    let nfqs = unsafe { data_race(core::ptr::addr_of!((*rcu_state_ptr()).n_force_qs)) }
        .wrapping_sub(unsafe { read_once(core::ptr::addr_of!((*rcu_state_ptr()).n_force_qs_gpstart)) });
    let (starved_ptr, falsep_ptr): (*const c_char, *const c_char) = if rcuc_starved {
        (buf.as_ptr().cast(), if falsepositive { b" (false positive?)\0".as_ptr().cast() } else { b"\0".as_ptr().cast() })
    } else {
        (b"\0".as_ptr().cast(), if falsepositive { b" (false positive?)\0".as_ptr().cast() } else { b"\0".as_ptr().cast() })
    };
    unsafe {
        _printk(
            b"\x013rcu: \t%d-%c%c%c%c: (%lu %s) idle=%04x/%ld/%#lx softirq=%u/%u fqs=%ld%s%s\n\0".as_ptr().cast(),
            cpu,
            onlinech as c_int,
            och as c_int,
            nch as c_int,
            iwch as c_int,
            ticks_value,
            ticks_title,
            (ctw & 0xffff) as c_uint,
            ctn,
            ctnmi as c_ulong,
            softirq_snap,
            ksoft,
            nfqs as c_long,
            starved_ptr,
            falsep_ptr,
        );
    }

    unsafe { print_cpu_stat_info(cpu) };
}

/// Per-cpu context-tracking nesting counter read.
#[inline(always)]
pub(crate) unsafe fn ct_nesting_cpu(cpu: c_int) -> c_long {
    let ct = unsafe { context_tracking_cpu(cpu) };
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*ct.cast::<bindings::context_tracking>()).nesting)) }
}

/// Per-cpu context-tracking NMI nesting counter read.
#[inline(always)]
pub(crate) unsafe fn ct_nmi_nesting_cpu(cpu: c_int) -> c_long {
    let ct = unsafe { context_tracking_cpu(cpu) };
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*ct.cast::<bindings::context_tracking>()).nmi_nesting)) }
}

/// Complain about missing wakeups from expired fqs wait timer.
#[link_section = ".text.unlikely"]
#[export_name = "rcu_check_gp_kthread_expired_fqs_timer"]
pub(crate) unsafe fn rcu_check_gp_kthread_expired_fqs_timer() {
    let gpk = unsafe { read_once(core::ptr::addr_of!((*rcu_state_ptr()).gp_kthread)) };

    // Order reads of .gp_state and .jiffies_force_qs.
    // Matching smp_wmb() is present in rcu_gp_fqs_loop().
    let gp_state = unsafe { smp_load_acquire(core::ptr::addr_of!((*rcu_state_ptr()).gp_state)) };
    let jiffies_fqs = unsafe { read_once(core::ptr::addr_of!((*rcu_state_ptr()).jiffies_force_qs)) };

    if gp_state == RCU_GP_WAIT_FQS
        && time_after(jiffies_read(), jiffies_fqs.wrapping_add(RCU_STALL_MIGHT_MIN))
        && !gpk.is_null()
        && unsafe { read_once(core::ptr::addr_of!((*gpk).on_rq)) } == 0
    {
        let cpu = unsafe { task_cpu(gpk) };
        unsafe {
            _printk(
                b"\x013rcu: %s kthread timer wakeup didn't happen for %ld jiffies! g%ld f%#x %s(%d) ->state=%c\n\0".as_ptr().cast(),
                read_once(core::ptr::addr_of!((*rcu_state_ptr()).name)),
                jiffies_read().wrapping_sub(jiffies_fqs) as c_long,
                rcu_seq_current(core::ptr::addr_of_mut!((*rcu_state_ptr()).gp_seq)) as c_long,
                data_race(core::ptr::addr_of!((*rcu_state_ptr()).gp_flags)) as c_int,
                gp_state_getname(RCU_GP_WAIT_FQS),
                RCU_GP_WAIT_FQS as c_int,
                task_state_to_char(gpk) as c_int,
            );
            _printk(
                b"\x013rcu: \tPossible timer handling issue on cpu=%d timer-softirq=%u\n\0".as_ptr().cast(),
                cpu,
                kstat_softirqs_cpu(TIMER_SOFTIRQ, cpu),
            );
        }
    }
}

pub(crate) const TIMER_SOFTIRQ: c_uint = 1;

/// Complain about starvation of grace-period kthread.
#[link_section = ".text.unlikely"]
#[export_name = "rcu_check_gp_kthread_starvation"]
pub(crate) unsafe fn rcu_check_gp_kthread_starvation() {
    let gpk = unsafe { read_once(core::ptr::addr_of!((*rcu_state_ptr()).gp_kthread)) };
    let mut j: c_ulong = 0;

    if unsafe { rcu_is_gp_kthread_starving(core::ptr::addr_of_mut!(j)) } {
        let cpu = if !gpk.is_null() { unsafe { task_cpu(gpk) } } else { -1 };
        let statech = if !gpk.is_null() { unsafe { task_state_to_char(gpk) } } else { b'?' as c_char };
        let gp_state = unsafe { read_once(core::ptr::addr_of!((*rcu_state_ptr()).gp_state)) };
        unsafe {
            _printk(
                b"\x013rcu: %s kthread starved for %ld jiffies! g%ld f%#x %s(%d) ->state=%c ->cpu=%d\n\0".as_ptr().cast(),
                read_once(core::ptr::addr_of!((*rcu_state_ptr()).name)),
                j as c_long,
                rcu_seq_current(core::ptr::addr_of_mut!((*rcu_state_ptr()).gp_seq)) as c_long,
                data_race(core::ptr::addr_of!((*rcu_state_ptr()).gp_flags)) as c_int,
                gp_state_getname(gp_state),
                gp_state as c_int,
                statech as c_int,
                cpu,
            );
        }
        if !gpk.is_null() {
            let rdp = unsafe { rcu_data_cpu(cpu) };
            unsafe {
                _printk(
                    b"\x013rcu: \tUnless %s kthread gets sufficient CPU time, OOM is now expected behavior.\n\0".as_ptr().cast(),
                    read_once(core::ptr::addr_of!((*rcu_state_ptr()).name)),
                );
                _printk(b"\x013rcu: RCU grace-period kthread stack dump:\n\0".as_ptr().cast());
                sched_show_task(gpk);
                if cpu_is_offline(cpu) {
                    _printk(
                        b"\x013rcu: RCU GP kthread last ran on offline CPU %d.\n\0".as_ptr().cast(),
                        cpu,
                    );
                } else if (data_race(core::ptr::addr_of!((*(*rdp).mynode).qsmask)) & read_once(core::ptr::addr_of!((*rdp).grpmask))) == 0 {
                    _printk(b"\x013rcu: Stack dump where RCU GP kthread last ran:\n\0".as_ptr().cast());
                    dump_cpu_task(cpu);
                }
                wake_up_process(gpk);
            }
        }
    }
}

/// Dump stacks of all tasks running on stalled CPUs.
#[link_section = ".text.unlikely"]
#[export_name = "rcu_dump_cpu_stacks"]
pub(crate) unsafe fn rcu_dump_cpu_stacks(gp_seq: c_ulong) {
    unsafe {
        for_each_leaf_node(|rnp| {
            __printk_deferred_enter();
            for_each_leaf_node_possible_cpu(rnp, |cpu| {
                if gp_seq != data_race(core::ptr::addr_of!((*rcu_state_ptr()).gp_seq)) {
                    __printk_deferred_exit();
                    _printk(b"\x013rcu: INFO: Stall ended during stack backtracing.\n\0".as_ptr().cast());
                    return;
                }
                if (data_race(core::ptr::addr_of!((*rnp).qsmask)) & leaf_node_cpu_bit(rnp, cpu)) == 0 {
                    return;
                }
                let flags = raw_spin_lock_irqsave(core::ptr::addr_of_mut!((*rnp).lock));
                if (read_once(core::ptr::addr_of!((*rnp).qsmask)) & leaf_node_cpu_bit(rnp, cpu)) != 0 {
                    if cpu_is_offline(cpu) {
                        _printk(b"\x013rcu: Offline CPU %d blocking current GP.\n\0".as_ptr().cast(), cpu);
                    } else {
                        dump_cpu_task(cpu);
                    }
                }
                raw_spin_unlock_irqrestore(core::ptr::addr_of_mut!((*rnp).lock), flags);
            });
            __printk_deferred_exit();
        });
    }
}

/// Print out stall information about other CPUs.
#[inline(always)]
pub(crate) unsafe fn print_other_cpu_stall(gp_seq: c_ulong, gps: c_ulong) {
    let mut ndetected: c_int = 0;
    let mut totqlen: c_long = 0;

    // Kick and suppress, if so configured.
    unsafe { rcu_stall_kick_kthreads() };
    if unsafe { rcu_stall_is_suppressed() } {
        return;
    }

    unsafe { cpumask_clear_all(core::ptr::addr_of_mut!(rcu_stall_cpumask)) };

    unsafe { nbcon_cpu_emergency_enter() };

    // OK, time to rat on our buddy...
    unsafe {
        _printk(
            b"\x013rcu: INFO: %s detected stalls on CPUs/tasks:\n\0".as_ptr().cast(),
            read_once(core::ptr::addr_of!((*rcu_state_ptr()).name)),
        );
    }

    unsafe {
        for_each_leaf_node(|rnp| {
            let flags = raw_spin_lock_irqsave(core::ptr::addr_of_mut!((*rnp).lock));
            if read_once(core::ptr::addr_of!((*rnp).qsmask)) != 0 {
                for_each_leaf_node_possible_cpu(rnp, |cpu| {
                    if (read_once(core::ptr::addr_of!((*rnp).qsmask)) & leaf_node_cpu_bit(rnp, cpu)) != 0 {
                        print_cpu_stall_info(cpu);
                        cpumask_set_cpu(cpu, core::ptr::addr_of_mut!(rcu_stall_cpumask));
                        ndetected = ndetected.wrapping_add(1);
                    }
                });
            }
            ndetected = ndetected.wrapping_add(rcu_print_task_stall(rnp, flags)); // Releases rnp->lock.
        });
    }

    for cpu in 0..NR_CPUS as c_int {
        if unsafe { cpu_possible(cpu) } {
            totqlen = totqlen.wrapping_add(unsafe { crate::tree_core::rcu_get_n_cbs_cpu(cpu) });
        }
    }
    unsafe {
        _printk(
            b"\x013rcu: \t(detected by %d, t=%ld jiffies, g=%ld, q=%lu ncpus=%d)\n\0".as_ptr().cast(),
            smp_processor_id(),
            jiffies_read().wrapping_sub(gps) as c_long,
            rcu_seq_current(core::ptr::addr_of_mut!((*rcu_state_ptr()).gp_seq)) as c_long,
            totqlen,
            data_race(core::ptr::addr_of!((*rcu_state_ptr()).n_online_cpus)) as c_int,
        );
    }
    if ndetected != 0 {
        unsafe { rcu_dump_cpu_stacks(gp_seq) };

        // Complain about tasks blocking the grace period.
        unsafe { for_each_leaf_node(|rnp| rcu_print_detail_task_stall_rnp(rnp)) };
    } else {
        if unsafe { rcu_seq_current(core::ptr::addr_of_mut!((*rcu_state_ptr()).gp_seq)) } != gp_seq {
            unsafe { _printk(b"\x013rcu: INFO: Stall ended before state dump start\n\0".as_ptr().cast()) };
        } else {
            let j = jiffies_read();
            let gpa = unsafe { data_race(core::ptr::addr_of!((*rcu_state_ptr()).gp_activity)) };
            unsafe {
                _printk(
                    b"\x013rcu: All QSes seen, last %s kthread activity %ld (%ld-%ld), jiffies_till_next_fqs=%ld, root ->qsmask %#lx\n\0".as_ptr().cast(),
                    read_once(core::ptr::addr_of!((*rcu_state_ptr()).name)),
                    j.wrapping_sub(gpa) as c_long,
                    j as c_long,
                    gpa as c_long,
                    data_race(core::ptr::addr_of!(jiffies_till_next_fqs)) as c_long,
                    data_race(core::ptr::addr_of!((*rcu_get_root()).qsmask)),
                );
            }
        }
    }
    // Rewrite if needed in case of slow consoles.
    if ulong_cmp_ge(jiffies_read(), unsafe { read_once(core::ptr::addr_of!((*rcu_state_ptr()).jiffies_stall)) }) {
        unsafe {
            write_once(
                core::ptr::addr_of_mut!((*rcu_state_ptr()).jiffies_stall),
                jiffies_read().wrapping_add(3 * rcu_jiffies_till_stall_check() as c_ulong).wrapping_add(3),
            )
        };
    }

    unsafe { rcu_check_gp_kthread_expired_fqs_timer() };
    unsafe { rcu_check_gp_kthread_starvation() };

    unsafe { nbcon_cpu_emergency_exit() };

    unsafe { panic_on_rcu_stall(core::ptr::addr_of!(rcu_stall_cpumask)) };

    unsafe { crate::tree_core::rcu_force_quiescent_state() }; // Kick them all.
}

/// Print out stall information for the current CPU.
#[inline(always)]
pub(crate) unsafe fn print_cpu_stall(gp_seq: c_ulong, gps: c_ulong) {
    let rdp = unsafe { rcu_data_this_cpu() };
    let rnp = rcu_get_root();
    let mut totqlen: c_long = 0;

    // Kick and suppress, if so configured.
    unsafe { rcu_stall_kick_kthreads() };
    if unsafe { rcu_stall_is_suppressed() } {
        return;
    }

    unsafe { nbcon_cpu_emergency_enter() };

    // OK, time to rat on ourselves...
    unsafe {
        _printk(
            b"\x013rcu: INFO: %s self-detected stall on CPU\n\0".as_ptr().cast(),
            read_once(core::ptr::addr_of!((*rcu_state_ptr()).name)),
        );
    }
    let flags = unsafe { raw_spin_lock_irqsave(core::ptr::addr_of_mut!((*(*rdp).mynode).lock)) };
    unsafe { print_cpu_stall_info(smp_processor_id()) };
    unsafe { raw_spin_unlock_irqrestore(core::ptr::addr_of_mut!((*(*rdp).mynode).lock), flags) };
    for cpu in 0..NR_CPUS as c_int {
        if unsafe { cpu_possible(cpu) } {
            totqlen = totqlen.wrapping_add(unsafe { crate::tree_core::rcu_get_n_cbs_cpu(cpu) });
        }
    }
    unsafe {
        _printk(
            b"\x013rcu: \t(t=%lu jiffies g=%ld q=%lu ncpus=%d)\n\0".as_ptr().cast(),
            jiffies_read().wrapping_sub(gps),
            rcu_seq_current(core::ptr::addr_of_mut!((*rcu_state_ptr()).gp_seq)) as c_long,
            totqlen,
            data_race(core::ptr::addr_of!((*rcu_state_ptr()).n_online_cpus)) as c_int,
        );
    }

    unsafe { rcu_check_gp_kthread_expired_fqs_timer() };
    unsafe { rcu_check_gp_kthread_starvation() };

    unsafe { rcu_dump_cpu_stacks(gp_seq) };

    let flags = unsafe { raw_spin_lock_irqsave(core::ptr::addr_of_mut!((*rnp).lock)) };
    // Rewrite if needed in case of slow consoles.
    if ulong_cmp_ge(jiffies_read(), unsafe { read_once(core::ptr::addr_of!((*rcu_state_ptr()).jiffies_stall)) }) {
        unsafe {
            write_once(
                core::ptr::addr_of_mut!((*rcu_state_ptr()).jiffies_stall),
                jiffies_read().wrapping_add(3 * rcu_jiffies_till_stall_check() as c_ulong).wrapping_add(3),
            )
        };
    }
    unsafe { raw_spin_unlock_irqrestore(core::ptr::addr_of_mut!((*rnp).lock), flags) };

    unsafe { nbcon_cpu_emergency_exit() };

    unsafe { cpumask_clear_all(core::ptr::addr_of_mut!(rcu_stall_cpumask)) };
    unsafe { cpumask_set_cpu(smp_processor_id(), core::ptr::addr_of_mut!(rcu_stall_cpumask)) };
    unsafe { panic_on_rcu_stall(core::ptr::addr_of!(rcu_stall_cpumask)) };

    // Attempt to revive the RCU machinery by forcing a context switch.
    unsafe { set_need_resched_current() };
}

/// Clear a cpumask word in the small NR_CPUS=2 configuration.
#[inline(always)]
pub(crate) unsafe fn cpumask_clear_all(mask: *mut bindings::cpumask) {
    unsafe {
        let bits = core::ptr::addr_of_mut!((*mask).bits) as *mut c_ulong;
        core::ptr::write_volatile(bits, 0);
    }
}

/// Detect and print out RCU CPU stall warnings for the current CPU.
pub(crate) unsafe fn check_cpu_stall(rdp: *mut RcuData) {
    #[export_name = "___rfd_beenhere.19"]
    static mut RFD_BEENHERE: bindings::atomic_t = bindings::atomic_t { counter: 0 };

    if (unsafe { rcu_stall_is_suppressed() } && !unsafe { read_once(core::ptr::addr_of!(rcu_kick_kthreads)) })
        || !unsafe { crate::tree_core::rcu_gp_in_progress() }
    {
        return;
    }
    unsafe { rcu_stall_kick_kthreads() };

    // If a jiffies refresh was requested via rcu_cpu_stall_reset(), wait for
    // the FQS loop to provide a fresh jiffies value first.
    if unsafe { read_once(core::ptr::addr_of!((*rcu_state_ptr()).nr_fqs_jiffies_stall)) } > 0 {
        return;
    }

    let j = jiffies_read();

    // Lots of memory barriers to reject false positives.  These accesses
    // happen in the opposite order from grace-period initialization and
    // cleanup, so a mismatch in the two gp_seq fetches rejects the sample.
    let gs1 = unsafe { read_once(core::ptr::addr_of!((*rcu_state_ptr()).gp_seq)) };
    smp_rmb(); // Pick up ->gp_seq first...
    let js = unsafe { read_once(core::ptr::addr_of!((*rcu_state_ptr()).jiffies_stall)) };
    smp_rmb(); // ...then ->jiffies_stall before the rest...
    let gps = unsafe { read_once(core::ptr::addr_of!((*rcu_state_ptr()).gp_start)) };
    smp_rmb(); // ...and finally ->gp_start before ->gp_seq again.
    let gs2 = unsafe { read_once(core::ptr::addr_of!((*rcu_state_ptr()).gp_seq)) };
    if gs1 != gs2
        || ulong_cmp_lt(j, js)
        || ulong_cmp_ge(gps, js)
        || rcu_seq_state(gs2) == 0
    {
        return; // No stall or GP completed since entering function.
    }
    let rnp = unsafe { read_once(core::ptr::addr_of!((*rdp).mynode)) };
    let jn = jiffies_read().wrapping_add(ULONG_MAX / 2);
    let self_detected = (unsafe { read_once(core::ptr::addr_of!((*rnp).qsmask)) }
        & unsafe { read_once(core::ptr::addr_of!((*rdp).grpmask)) }) != 0;
    if unsafe { crate::tree_core::rcu_gp_in_progress() }
        && (self_detected || ulong_cmp_ge(j, js.wrapping_add(RCU_STALL_RAT_DELAY)))
        && unsafe {
            cmpxchg64_relaxed(
                core::ptr::addr_of_mut!((*rcu_state_ptr()).jiffies_stall),
                js,
                jn,
            ) == js
        }
    {
        // No KVM guest pause detection exists in the active configuration.

        // CONFIG_RCU_CPU_STALL_NOTIFIER is off: the notifier call chain is a
        // compile-time NOTIFY_DONE no-op, and CONFIG_CSD_LOCK_WAIT_DEBUG is
        // off so csd_lock_is_stuck() is always false.  The first conjunct of
        // upstream's suppression test is nevertheless still evaluated: the
        // volatile module-parameter read survives in the C abstract machine
        // even though the && false outcome is compile-time known.
        let _csd_suppress = unsafe { read_once(core::ptr::addr_of!(csd_lock_suppress_rcu_stall)) };
        if self_detected {
            // We haven't checked in, so go dump stack.
            unsafe { print_cpu_stall(gs2, gps) };
        } else {
            // They had a few time units to dump stack, so complain.
            unsafe { print_other_cpu_stall(gs2, gps) };
        }

        // CONFIG_RCU_CPU_STALL_CPUTIME ftrace dumping is keyed off the
        // runtime flag; the once latch and stall-suppress manipulation remain
        // live even though the trace-buffer dump itself is compiled out.
        if unsafe { read_once(core::ptr::addr_of!(rcu_cpu_stall_ftrace_dump)) } != 0 {
            unsafe { rcu_ftrace_dump_once(core::ptr::addr_of_mut!(RFD_BEENHERE)) };
        }

        if unsafe { read_once(core::ptr::addr_of!((*rcu_state_ptr()).jiffies_stall)) } == jn {
            let jn2 = jiffies_read()
                .wrapping_add(3 * unsafe { rcu_jiffies_till_stall_check() } as c_ulong)
                .wrapping_add(3);
            unsafe { write_once(core::ptr::addr_of_mut!((*rcu_state_ptr()).jiffies_stall), jn2) };
        }
    }
}

//////////////////////////////////////////////////////////////////////////////
//
// RCU forward-progress mechanisms, including for callback invocation.

/// Check to see if a failure to end RCU priority inversion was due to
/// a CPU not passing through a quiescent state.
#[export_name = "rcu_check_boost_fail"]
pub(crate) unsafe extern "C" fn rcu_check_boost_fail(_gp_state: c_ulong, cpup: *mut c_int) -> bool {
    let mut atb = false;

    if cpup.is_null() {
        // Lockless quick check path.
        let mut result = false;
        let mut done = false;
        unsafe {
            for_each_leaf_node(|rnp| {
                if done {
                    return;
                }
                if data_race(core::ptr::addr_of!((*rnp).qsmask)) != 0 {
                    result = false;
                    done = true;
                    return;
                }
                if !read_once(core::ptr::addr_of!((*rnp).gp_tasks)).is_null() {
                    atb = true;
                }
            });
        }
        if done {
            return false;
        }
        return atb;
    }

    unsafe { *cpup = -1 };
    let mut found = false;
    let mut found_cpu: c_int = -1;
    unsafe {
        for_each_leaf_node(|rnp| {
            if found {
                return;
            }
            let flags = raw_spin_lock_irqsave(core::ptr::addr_of_mut!((*rnp).lock));
            if !read_once(core::ptr::addr_of!((*rnp).gp_tasks)).is_null() {
                atb = true;
            }
            if read_once(core::ptr::addr_of!((*rnp).qsmask)) == 0 {
                // No CPUs without quiescent states for this rnp.
                raw_spin_unlock_irqrestore(core::ptr::addr_of_mut!((*rnp).lock), flags);
                return;
            }
            // Find the first holdout CPU.
            let mut hit = false;
            for_each_leaf_node_possible_cpu(rnp, |cpu| {
                if hit {
                    return;
                }
                if (read_once(core::ptr::addr_of!((*rnp).qsmask)) & leaf_node_cpu_bit(rnp, cpu)) != 0 {
                    hit = true;
                    found_cpu = cpu;
                }
            });
            raw_spin_unlock_irqrestore(core::ptr::addr_of_mut!((*rnp).lock), flags);
            if hit {
                found = true;
            }
        });
    }
    if found {
        unsafe { *cpup = found_cpu };
        return false;
    }
    // Can't blame CPUs, so must blame RCU priority boosting.
    atb
}

/// Print the grace-period kthread state for stall diagnostics.
#[export_name = "show_rcu_state"]
pub(crate) unsafe fn show_rcu_state() {
    let t = unsafe { read_once(core::ptr::addr_of!((*rcu_state_ptr()).gp_kthread)) };

    let j = jiffies_read();
    let ja = j.wrapping_sub(unsafe { data_race(core::ptr::addr_of!((*rcu_state_ptr()).gp_activity)) });
    let jr = j.wrapping_sub(unsafe { data_race(core::ptr::addr_of!((*rcu_state_ptr()).gp_req_activity)) });
    let js = j.wrapping_sub(unsafe { data_race(core::ptr::addr_of!((*rcu_state_ptr()).gp_start)) });
    let jw = j.wrapping_sub(unsafe { data_race(core::ptr::addr_of!((*rcu_state_ptr()).gp_wake_time)) });
    let gp_state = unsafe { read_once(core::ptr::addr_of!((*rcu_state_ptr()).gp_state)) };
    let statech = if !t.is_null() { unsafe { task_state_to_char(t) } } else { b'?' as c_char };
    let rtprio = if !t.is_null() {
        unsafe { read_once(core::ptr::addr_of!((*t).rt_priority)) }
    } else {
        0xff as c_uint
    };
    unsafe {
        _printk(
            b"\x016rcu: %s: wait state: %s(%d) ->state: %c ->rt_priority %u delta ->gp_start %lu ->gp_activity %lu ->gp_req_activity %lu ->gp_wake_time %lu ->gp_wake_seq %ld ->gp_seq %ld ->gp_seq_needed %ld ->gp_max %lu ->gp_flags %#x\n\0".as_ptr().cast(),
            read_once(core::ptr::addr_of!((*rcu_state_ptr()).name)),
            gp_state_getname(gp_state),
            gp_state as c_int,
            statech as c_int,
            rtprio,
            js,
            ja,
            jr,
            jw,
            data_race(core::ptr::addr_of!((*rcu_state_ptr()).gp_wake_seq)) as c_long,
            data_race(core::ptr::addr_of!((*rcu_state_ptr()).gp_seq)) as c_long,
            data_race(core::ptr::addr_of!((*rcu_get_root()).gp_seq_needed)) as c_long,
            data_race(core::ptr::addr_of!((*rcu_state_ptr()).gp_max)),
            data_race(core::ptr::addr_of!((*rcu_state_ptr()).gp_flags)) as c_int,
        );
    }
}

/// Print one rcu_node structure's state for stall diagnostics.
#[link_section = ".text.unlikely"]
#[export_name = "show_rcu_node"]
pub(crate) unsafe fn show_rcu_node(rnp: *mut RcuNode) {
    let b1 = if !unsafe { data_race(core::ptr::addr_of!((*rnp).boost_kthread_task)) }.is_null() { b'b' } else { b'.' };
    let b2 = if !unsafe { data_race(core::ptr::addr_of!((*rnp).boost_tasks)) }.is_null() { b'B' } else { b'.' };
    let b3 = if !unsafe { data_race(core::ptr::addr_of!((*rnp).exp_tasks)) }.is_null() { b'E' } else { b'.' };
    let b4 = if !unsafe { data_race(core::ptr::addr_of!((*rnp).gp_tasks)) }.is_null() { b'G' } else { b'.' };
    unsafe {
        _printk(
            b"\x016rcu: \trcu_node %d:%d ->gp_seq %ld ->gp_seq_needed %ld ->qsmask %#lx %c%c%c%c ->n_boosts %ld\n\0".as_ptr().cast(),
            read_once(core::ptr::addr_of!((*rnp).grplo)),
            read_once(core::ptr::addr_of!((*rnp).grphi)),
            data_race(core::ptr::addr_of!((*rnp).gp_seq)) as c_long,
            data_race(core::ptr::addr_of!((*rnp).gp_seq_needed)) as c_long,
            data_race(core::ptr::addr_of!((*rnp).qsmask)),
            b1 as c_int,
            b2 as c_int,
            b3 as c_int,
            b4 as c_int,
            data_race(core::ptr::addr_of!((*rnp).n_boosts)) as c_long,
        );
    }
}

/// Show the state of the grace-period kthreads.
#[export_name = "show_rcu_gp_kthreads"]
pub(crate) unsafe extern "C" fn show_rcu_gp_kthreads() {
    let mut cbs: c_ulong = 0;

    unsafe { show_rcu_state() };
    // rcu_for_each_node_breadth_first in the active single-level hierarchy
    // visits exactly the nodes[0] root/leaf.
    unsafe {
        let base = core::ptr::addr_of_mut!((*rcu_state_ptr()).node) as *mut RcuNode;
        let nnodes = read_once(core::ptr::addr_of!(rcu_num_nodes));
        for i in 0..nnodes as usize {
            let rnp = base.add(i);
            if ulong_cmp_ge(
                read_once(core::ptr::addr_of!((*rcu_state_ptr()).gp_seq)),
                read_once(core::ptr::addr_of!((*rnp).gp_seq_needed)),
            ) && data_race(core::ptr::addr_of!((*rnp).qsmask)) == 0
                && data_race(core::ptr::addr_of!((*rnp).boost_tasks)).is_null()
                && data_race(core::ptr::addr_of!((*rnp).exp_tasks)).is_null()
                && data_race(core::ptr::addr_of!((*rnp).gp_tasks)).is_null()
            {
                continue;
            }
            show_rcu_node(rnp);
            if !crate::tree_exp::rcu_is_leaf_node(rnp) {
                continue;
            }
            for_each_leaf_node_possible_cpu(rnp, |cpu| {
                let rdp = rcu_data_cpu(cpu);
                if read_once(core::ptr::addr_of!((*rdp).gpwrap)) != false
                    || ulong_cmp_ge(
                        read_once(core::ptr::addr_of!((*rcu_state_ptr()).gp_seq)),
                        read_once(core::ptr::addr_of!((*rdp).gp_seq_needed)),
                    )
                {
                    return;
                }
                _printk(
                    b"\x016rcu: \tcpu %d ->gp_seq_needed %ld\n\0".as_ptr().cast(),
                    cpu,
                    data_race(core::ptr::addr_of!((*rdp).gp_seq_needed)) as c_long,
                );
            });
        }
    }
    for cpu in 0..NR_CPUS as c_int {
        if !unsafe { cpu_possible(cpu) } {
            continue;
        }
        let rdp = unsafe { rcu_data_cpu(cpu) };
        cbs = cbs.wrapping_add(unsafe { data_race(core::ptr::addr_of!((*rdp).n_cbs_invoked)) });
        // show_rcu_nocb_state() compiles to nothing without CONFIG_RCU_NOCB_CPU.
    }
    unsafe {
        _printk(
            b"\x016rcu: RCU callbacks invoked since boot: %lu\n\0".as_ptr().cast(),
            cbs,
        );
        show_rcu_tasks_gp_kthreads();
    }
}

/// Check for grace-period requests that fail to motivate RCU to come out
/// of its idle mode.
pub(crate) unsafe fn rcu_check_gp_start_stall(rnp: *mut RcuNode, gpssdelay: c_ulong) {
    let rnp_root = rcu_get_root();

    // CONFIG_PROVE_RCU is off: the leading IS_ENABLED() conjunct makes the
    // entire body unreachable in the active configuration.  The function is
    // retained in exact source shape for byte-faithful structure; upstream
    // compiles it away entirely.
    let _ = (rnp, gpssdelay, rnp_root);
}

/// Do a forward-progress check for rcutorture.
#[link_section = ".text.unlikely"]
#[export_name = "rcu_fwd_progress_check"]
pub(crate) unsafe extern "C" fn rcu_fwd_progress_check(j: c_ulong) {
    let mut max_cbs: c_ulong = 0;
    let mut max_cpu: c_int = -1;

    if unsafe { crate::tree_core::rcu_gp_in_progress() } {
        unsafe {
            _printk(
                b"\x016rcu: %s: GP age %lu jiffies\n\0".as_ptr().cast(),
                b"rcu_fwd_progress_check\0".as_ptr().cast::<c_char>(),
                jiffies_read().wrapping_sub(data_race(core::ptr::addr_of!((*rcu_state_ptr()).gp_start))),
            );
            show_rcu_gp_kthreads();
        }
    } else {
        unsafe {
            _printk(
                b"\x016rcu: %s: Last GP end %lu jiffies ago\n\0".as_ptr().cast(),
                b"rcu_fwd_progress_check\0".as_ptr().cast::<c_char>(),
                jiffies_read().wrapping_sub(data_race(core::ptr::addr_of!((*rcu_state_ptr()).gp_end))),
            );
            preempt_disable();
            let rdp = rcu_data_this_cpu();
            rcu_check_gp_start_stall(read_once(core::ptr::addr_of!((*rdp).mynode)), j);
            preempt_enable();
        }
    }
    let mut first = true;
    for cpu in 0..NR_CPUS as c_int {
        if !unsafe { cpu_possible(cpu) } {
            continue;
        }
        let cbs = unsafe { crate::tree_core::rcu_get_n_cbs_cpu(cpu) };
        if cbs == 0 {
            continue;
        }
        if max_cpu < 0 {
            if first {
                unsafe {
                    _printk(
                        b"\x016rcu: %s: callbacks\0".as_ptr().cast(),
                        b"rcu_fwd_progress_check\0".as_ptr().cast::<c_char>(),
                    )
                };
                first = false;
            }
        }
        unsafe {
            _printk(b" %d: %lu\0".as_ptr().cast(), cpu, cbs);
        }
        if (cbs as c_ulong) <= max_cbs {
            continue;
        }
        max_cbs = cbs as c_ulong;
        max_cpu = cpu;
    }
    if max_cpu >= 0 {
        unsafe { _printk(b"\n\0".as_ptr().cast()) };
    }
}

/// Commandeer a sysrq key to dump RCU's tree.  CONFIG_MAGIC_SYSRQ is off in
/// the active configuration, so register_sysrq_key() is a static inline stub
/// returning -EINVAL and the key-op object is not referenced at runtime.
#[link_section = ".init.text"]
#[export_name = "rcu_sysrq_init"]
unsafe extern "C" fn rcu_sysrq_init() -> c_int {
    if unsafe { read_once(core::ptr::addr_of!(sysrq_rcu)) } {
        return -EINVAL;
    }
    0
}

/// Write the context-tracking nesting counter for the given CPU, matching
/// the exact upstream `ct->nesting = 1` hotplug initialization edge.
pub(crate) unsafe fn ct_set_nesting_cpu(cpu: c_int, v: c_long) {
    let ct = unsafe { context_tracking_cpu(cpu) };
    unsafe { write_once(core::ptr::addr_of_mut!((*ct.cast::<bindings::context_tracking>()).nesting), v) };
}

/// Exact upstream for_each_leaf_node_cpu_mask() iteration composition:
/// scan the mask bits within the leaf node's grplo..grphi CPU span.
pub(crate) unsafe fn for_each_leaf_node_cpu_mask(rnp: *mut RcuNode, mask: c_ulong, mut body: impl FnMut(c_int)) {
    let grplo = unsafe { read_once(core::ptr::addr_of!((*rnp).grplo)) };
    let grphi = unsafe { read_once(core::ptr::addr_of!((*rnp).grphi)) };
    // rcu_find_next_bit(rnp, cpu, mask) = grplo + find_next_bit(&mask, BITS_PER_LONG, cpu)
    let mut off = find_next_bit64(mask, 64, 0);
    let mut cpu = grplo.wrapping_add(off as c_int);
    while cpu <= grphi {
        body(cpu);
        off = find_next_bit64(mask, 64, cpu.wrapping_add(1).wrapping_sub(grplo) as u32);
        cpu = grplo.wrapping_add(off as c_int);
    }
}

/// find_next_bit over a single u64 word.
#[inline(always)]
pub(crate) fn find_next_bit64(mask: c_ulong, nbits: u32, start: u32) -> u32 {
    if start >= nbits {
        return nbits;
    }
    let shifted = if start >= 64 { 0 } else { mask & (!0usize << start) };
    if shifted == 0 {
        nbits
    } else {
        let idx = shifted.trailing_zeros();
        if idx >= nbits {
            nbits
        } else {
            idx
        }
    }
}
