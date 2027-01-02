// SPDX-License-Identifier: GPL-2.0-only
//! Genuine source-level Rust port of the active expansion of
//! `kernel/sched/idle.c`.
//!
//! CPU_IDLE and NO_HZ_COMMON are inactive, so the governor/state-selection
//! and tick-nohz paths genuinely collapse.  GENERIC_CLOCKEVENTS_BROADCAST_IDLE
//! remains active through the arch_needs_tick_broadcast static key.  The
//! `.cpuidle.text` placement is semantic: `cpu_in_idle()` compares instruction
//! pointers against linker-provided cpuidle text boundaries.

use kernel::bindings;
use kernel::ffi::{c_int, c_ulong, c_void};

use super::build_policy_abi as abi;
use super::build_policy_sched as sched;

const TIF_NEED_RESCHED_BIT: c_ulong = 1 << 4;
const TIF_POLLING_NRFLAG_BIT: c_ulong = 1 << 6;
const PREEMPT_NEED_RESCHED_MASK: u64 = 0x7fff_ffff_ffff_ffff;

#[link_section = ".data..read_mostly"]
#[export_name = "cpu_idle_force_poll"]
static mut CPU_IDLE_FORCE_POLL: c_int = 0;

#[export_name = "arch_needs_tick_broadcast"]
static mut ARCH_NEEDS_TICK_BROADCAST: c_int = 0;

unsafe extern "C" {
    fn ct_idle_enter();
    fn ct_idle_exit();
    fn tick_broadcast_oneshot_control(state: c_int) -> c_int;
    fn cpuhp_online_idle(state: c_int);
    fn cpuhp_report_idle_dead();
    fn flush_smp_call_function_queue();
    fn schedule_idle();
    fn hrtimer_setup_on_stack(
        timer: *mut bindings::hrtimer,
        function: Option<unsafe extern "C" fn(*mut bindings::hrtimer) -> bindings::hrtimer_restart>,
        clock_id: bindings::clockid_t,
        mode: bindings::hrtimer_mode,
    );
    static __cpuidle_text_start: u8;
    static __cpuidle_text_end: u8;
    fn dl_server_update_idle(dl_se: *mut bindings::sched_dl_entity, delta_exec: i64);
    fn update_rq_avg_idle(rq: *mut abi::RunqueueMirror);
    fn __update_idle_core(rq: *mut abi::RunqueueMirror) -> u64;
    static sched_smt_present: bindings::static_key_false;
    fn arch_cpu_idle_prepare();
    fn arch_cpu_idle_enter();
    fn arch_cpu_idle_exit();
    fn arch_cpu_idle_dead() -> !;
    fn arch_cpu_idle();
}

/* Weak architecture idle hooks.  They must be emitted in assembly because
 * Rust has no stable weak-definition attribute; preserving weak binding is
 * part of the object interface. */
core::arch::global_asm!(
    ".pushsection .text,\"ax\",@progbits",
    ".weak arch_cpu_idle_prepare",
    ".type arch_cpu_idle_prepare,@function",
    "arch_cpu_idle_prepare:",
    ".byte 0xf3,0x0f,0x1e,0xfa",
    "ret",
    ".size arch_cpu_idle_prepare, .-arch_cpu_idle_prepare",
    ".weak arch_cpu_idle_enter",
    ".type arch_cpu_idle_enter,@function",
    "arch_cpu_idle_enter:",
    ".byte 0xf3,0x0f,0x1e,0xfa",
    "ret",
    ".size arch_cpu_idle_enter, .-arch_cpu_idle_enter",
    ".weak arch_cpu_idle_exit",
    ".type arch_cpu_idle_exit,@function",
    "arch_cpu_idle_exit:",
    ".byte 0xf3,0x0f,0x1e,0xfa",
    "ret",
    ".size arch_cpu_idle_exit, .-arch_cpu_idle_exit",
    ".weak arch_cpu_idle_dead",
    ".type arch_cpu_idle_dead,@function",
    "arch_cpu_idle_dead:",
    ".byte 0xf3,0x0f,0x1e,0xfa",
    "1: jmp 1b",
    ".size arch_cpu_idle_dead, .-arch_cpu_idle_dead",
    ".weak arch_cpu_idle",
    ".type arch_cpu_idle,@function",
    "arch_cpu_idle:",
    ".byte 0xf3,0x0f,0x1e,0xfa",
    "mov dword ptr [rip + cpu_idle_force_poll], 1",
    "ret",
    ".size arch_cpu_idle, .-arch_cpu_idle",
    ".popsection",
);

#[inline(always)]
unsafe fn smp_processor_id() -> c_int {
    let cpu: u32;
    core::arch::asm!(
        "movl %gs:cpu_number(%rip), {out:e}",
        out = out(reg) cpu,
        options(att_syntax, nostack, readonly),
    );
    cpu as c_int
}

#[inline(always)]
unsafe fn current_flags_ptr() -> *mut c_ulong {
    core::ptr::addr_of_mut!((*abi::current_task()).thread_info.flags)
}

#[inline(always)]
unsafe fn tif_need_resched() -> bool {
    core::ptr::read_volatile(current_flags_ptr()) & TIF_NEED_RESCHED_BIT != 0
}

#[inline(always)]
unsafe fn need_resched() -> bool {
    tif_need_resched()
}

/// LOCKed polling-bit set, upstream x86 bitop composition.
#[inline(always)]
unsafe fn current_set_polling() {
    core::arch::asm!(
        "lock orb $0x40, ({0})",
        in(reg) current_flags_ptr(),
        options(att_syntax, nostack),
    );
}

/// LOCKed polling-bit clear then test TIF_NEED_RESCHED.
#[inline(always)]
unsafe fn current_clr_polling_and_test() -> bool {
    core::arch::asm!(
        "lock andb $0xbf, ({0})",
        in(reg) current_flags_ptr(),
        options(att_syntax, nostack),
    );
    tif_need_resched()
}

#[inline(always)]
unsafe fn preempt_set_need_resched() {
    let mask = PREEMPT_NEED_RESCHED_MASK;
    core::arch::asm!(
        "and {0}, %gs:__preempt_count(%rip)",
        in(reg) mask,
        options(att_syntax, nostack),
    );
}

#[inline(always)]
unsafe fn preempt_fold_need_resched() {
    if tif_need_resched() {
        preempt_set_need_resched();
    }
}

#[inline(always)]
unsafe fn set_tsk_need_resched(p: *mut bindings::task_struct) {
    core::arch::asm!(
        "lock btsq $4, ({0})",
        in(reg) core::ptr::addr_of_mut!((*p).thread_info.flags),
        options(att_syntax, nostack),
    );
}

/// Upstream sched_idle_set_state.  CPU_IDLE is inactive and struct rq has no
/// idle_state member, so the active expansion is an empty function.
#[export_name = "sched_idle_set_state"]
pub(crate) unsafe extern "C" fn sched_idle_set_state_impl(_idle_state: *mut c_void) {}

/// Poll-mode refcount control.
#[export_name = "cpu_idle_poll_ctrl"]
pub(crate) unsafe extern "C" fn cpu_idle_poll_ctrl_impl(enable: bool) {
    if enable {
        CPU_IDLE_FORCE_POLL = CPU_IDLE_FORCE_POLL.wrapping_add(1);
    } else {
        CPU_IDLE_FORCE_POLL = CPU_IDLE_FORCE_POLL.wrapping_sub(1);
        // WARN_ON_ONCE(cpu_idle_force_poll < 0) is the CONFIG_BUG=n
        // evaluate-only expansion and produces no machine edge here.
        let _ = sched::warn_on(CPU_IDLE_FORCE_POLL < 0);
    }
}

#[inline(always)]
unsafe fn tick_check_broadcast_expired() -> bool {
    // CONFIG_TICK_ONESHOT is inactive in the periodic-tick configuration.
    false
}

/// Force-poll idle loop in .cpuidle.text.
#[inline(never)]
#[link_section = ".cpuidle.text"]
#[export_name = "cpu_idle_poll.isra.0"]
unsafe extern "C" fn cpu_idle_poll_impl() -> c_int {
    ct_idle_enter();
    abi::local_irq_enable();
    while !tif_need_resched() && (CPU_IDLE_FORCE_POLL != 0 || tick_check_broadcast_expired()) {
        abi::cpu_relax();
    }
    abi::local_irq_disable();
    ct_idle_exit();
    abi::local_irq_enable();
    1
}

#[inline(always)]
unsafe fn arch_needs_tick_broadcast_enabled() -> bool {
    core::ptr::read_volatile(core::ptr::addr_of!(ARCH_NEEDS_TICK_BROADCAST)) > 0
}

/// Default idle routine in .cpuidle.text.
#[link_section = ".cpuidle.text"]
#[export_name = "default_idle_call"]
pub(crate) unsafe extern "C" fn default_idle_call_impl() {
    if !current_clr_polling_and_test() {
        if arch_needs_tick_broadcast_enabled() {
            let _ = tick_broadcast_oneshot_control(1);
        }
        ct_idle_enter();
        arch_cpu_idle();
        ct_idle_exit();
        if arch_needs_tick_broadcast_enabled() {
            let _ = tick_broadcast_oneshot_control(0);
        }
    }
    abi::local_irq_enable();
}

/// Active !CPU_IDLE/!NO_HZ expansion of cpuidle_idle_call.
unsafe fn cpuidle_idle_call(_stop_tick: bool) {
    if need_resched() {
        abi::local_irq_enable();
        return;
    }

    default_idle_call_impl();

    current_set_polling();
    // WARN_ON_ONCE(irqs_disabled()) is config-evaporated with CONFIG_BUG=n;
    // the upstream fallback still enables IRQs when the bit is observed clear.
    let mut flags: c_ulong = 0;
    core::arch::asm!(
        "pushf",
        "pop {0}",
        out(reg) flags,
        options(nomem),
    );
    if flags & 0x200 == 0 {
        abi::local_irq_enable();
    }
}

/// Generic idle loop, active periodic-tick expansion.
#[inline(never)]
#[export_name = "do_idle"]
unsafe extern "C" fn do_idle_impl() {
    let cpu = smp_processor_id();
    let mut got_tick = false;

    if !abi::cpu_online(cpu) {
        abi::local_irq_disable();
        // CONFIG_BUG=n WARN_ON(need_resched()): preserve the volatile TIF
        // evaluation, but emit no warning/trap path.
        let _ = sched::warn_on(need_resched());
        cpuhp_report_idle_dead();
        arch_cpu_idle_dead();
    }

    current_set_polling();

    while !need_resched() {
        abi::local_irq_disable();
        arch_cpu_idle_enter();

        if CPU_IDLE_FORCE_POLL != 0 || tick_check_broadcast_expired() {
            let _ = cpu_idle_poll_impl();
        } else {
            cpuidle_idle_call(got_tick);
        }
        got_tick = false;
        arch_cpu_idle_exit();
    }
    let _ = got_tick;

    preempt_set_need_resched();
    // tick_nohz_idle_exit is config-evaporated.
    // __current_clr_polling plus an empty x86 smp_mb__after_atomic.
    core::arch::asm!(
        "lock andb $0xbf, ({0})",
        in(reg) current_flags_ptr(),
        options(att_syntax, nostack),
    );
    flush_smp_call_function_queue();
    schedule_idle();
}

/// Identify instruction pointers inside linker-delimited cpuidle text.
#[export_name = "cpu_in_idle"]
pub(crate) unsafe extern "C" fn cpu_in_idle_impl(pc: c_ulong) -> bool {
    pc >= core::ptr::addr_of!(__cpuidle_text_start) as c_ulong
        && pc < core::ptr::addr_of!(__cpuidle_text_end) as c_ulong
}

#[repr(C)]
struct IdleTimer {
    timer: bindings::hrtimer,
    done: c_int,
}

#[inline(never)]
#[export_name = "idle_inject_timer_fn"]
unsafe extern "C" fn idle_inject_timer_fn(timer: *mut bindings::hrtimer) -> bindings::hrtimer_restart {
    let it = sched::container_of::<IdleTimer>(timer.cast::<c_void>(), core::mem::offset_of!(IdleTimer, timer));
    core::ptr::write_volatile(core::ptr::addr_of_mut!((*it).done), 1);
    set_tsk_need_resched(abi::current_task());
    bindings::hrtimer_restart::HRTIMER_NORESTART
}

/// Precisely enter idle for a duration from a pinned FIFO kthread.
#[export_name = "play_idle_precise"]
pub(crate) unsafe extern "C" fn play_idle_precise_impl(duration_ns: u64, _latency_ns: u64) {
    // The WARN_ON_ONCE preconditions are compiled out with CONFIG_BUG=n;
    // cpuidle_use_deepest_state is a CPU_IDLE=n stub.
    abi::preempt_disable();
    (*abi::current_task()).flags |= abi::PF_IDLE;

    let mut it = IdleTimer {
        timer: core::mem::zeroed(),
        done: 0,
    };
    hrtimer_setup_on_stack(
        core::ptr::addr_of_mut!(it.timer),
        Some(idle_inject_timer_fn),
        bindings::CLOCK_MONOTONIC as bindings::clockid_t,
        bindings::hrtimer_mode_HRTIMER_MODE_REL_HARD,
    );
    sched::hrtimer_start_range_ns(
        core::ptr::addr_of_mut!(it.timer),
        duration_ns as bindings::ktime_t,
        0,
        bindings::hrtimer_mode_HRTIMER_MODE_REL_PINNED_HARD,
    );

    while core::ptr::read_volatile(core::ptr::addr_of!(it.done)) == 0 {
        do_idle_impl();
    }

    (*abi::current_task()).flags &= !abi::PF_IDLE;
    preempt_fold_need_resched();
    abi::preempt_enable();
}

/// CPU idle-thread entry point.
#[export_name = "cpu_startup_entry"]
pub(crate) unsafe extern "C" fn cpu_startup_entry_impl(state: c_int) -> ! {
    (*abi::current_task()).flags |= abi::PF_IDLE;
    arch_cpu_idle_prepare();
    cpuhp_online_idle(state);
    loop {
        do_idle_impl();
    }
}

/* ---------------- idle scheduling class ---------------- */

#[export_name = "select_task_rq_idle"]
pub(crate) unsafe extern "C" fn select_task_rq_idle_impl(p: *mut bindings::task_struct, _cpu: c_int, _flags: c_int) -> c_int {
    abi::task_cpu(p)
}

#[export_name = "balance_idle"]
pub(crate) unsafe extern "C" fn balance_idle_impl(_rq: *mut abi::RunqueueMirror, _rf: *mut abi::RqFlags) -> c_int {
    // WARN_ON_ONCE(1) evaluates to true even though its diagnostic is
    // config-evaporated.
    1
}

#[export_name = "wakeup_preempt_idle"]
pub(crate) unsafe extern "C" fn wakeup_preempt_idle_impl(rq: *mut abi::RunqueueMirror, _p: *mut bindings::task_struct, _flags: c_int) {
    sched::resched_curr(rq);
}

#[export_name = "update_curr_idle"]
pub(crate) unsafe extern "C" fn update_curr_idle_impl(rq: *mut abi::RunqueueMirror) {
    let se = core::ptr::addr_of_mut!((*(*rq).idle).se);
    let now = abi::rq_clock_task(rq);
    let delta_exec = now.wrapping_sub((*se).exec_start) as i64;
    if delta_exec <= 0 {
        return;
    }
    (*se).exec_start = now;
    dl_server_update_idle(core::ptr::addr_of_mut!((*rq).fair_server), delta_exec);
}

#[export_name = "put_prev_task_idle"]
pub(crate) unsafe extern "C" fn put_prev_task_idle_impl(rq: *mut abi::RunqueueMirror, _prev: *mut bindings::task_struct, _next: *mut bindings::task_struct) {
    update_curr_idle_impl(rq);
    update_rq_avg_idle(rq);
}

#[inline(always)]
unsafe fn update_idle_rq_clock_pelt(rq: *mut abi::RunqueueMirror) {
    let divider: u32 = (((super::build_policy_pelt::LOAD_AVG_MAX as u32) - 1024) << abi::SCHED_CAPACITY_SHIFT)
        .wrapping_sub(super::build_policy_pelt::LOAD_AVG_MAX as u32);
    let util_sum = (*rq).cfs.avg.util_sum
        .wrapping_add((*rq).avg_rt.util_sum)
        .wrapping_add((*rq).avg_dl.util_sum);
    if util_sum >= divider {
        (*rq).lost_idle_time = ((*rq).lost_idle_time as u64)
            .wrapping_add(abi::rq_clock_task(rq).wrapping_sub((*rq).clock_pelt)) as usize;
    }
    (*rq).clock_pelt = abi::rq_clock_task(rq);
    (*rq).clock_idle = abi::rq_clock(rq);
    abi::smp_wmb();
    (*rq).clock_pelt_idle = abi::rq_clock_pelt(rq);
}

#[export_name = "set_next_task_idle"]
pub(crate) unsafe extern "C" fn set_next_task_idle_impl(rq: *mut abi::RunqueueMirror, next: *mut bindings::task_struct, type_: c_int) {
    if type_ == abi::SNT_REPICK {
        return;
    }
    if core::ptr::read_volatile(core::ptr::addr_of!(sched_smt_present).cast::<c_int>()) > 0 {
        let _ = __update_idle_core(rq);
    }
    (*next).se.exec_start = abi::rq_clock_task(rq);
    update_idle_rq_clock_pelt(rq);
}

/// Pick the per-CPU idle task.
#[export_name = "pick_task_idle"]
pub(crate) unsafe extern "C" fn pick_task_idle_impl(rq: *mut abi::RunqueueMirror, _rf: *mut abi::RqFlags) -> *mut bindings::task_struct {
    (*rq).idle
}

static BAD_IDLE_FMT: &[u8] = b"\x013bad: scheduling from the idle thread!\n\0";

#[export_name = "dequeue_task_idle"]
pub(crate) unsafe extern "C" fn dequeue_task_idle_impl(rq: *mut abi::RunqueueMirror, _p: *mut bindings::task_struct, _flags: c_int) -> bool {
    abi::raw_spin_rq_unlock_irq(rq);
    sched::_printk(BAD_IDLE_FMT.as_ptr().cast());
    sched::dump_stack();
    abi::raw_spin_rq_lock_irq(rq);
    true
}

#[export_name = "task_tick_idle"]
pub(crate) unsafe extern "C" fn task_tick_idle_impl(rq: *mut abi::RunqueueMirror, _curr: *mut bindings::task_struct, _queued: c_int) {
    update_curr_idle_impl(rq);
}

#[inline(always)]
unsafe fn bug() -> ! {
    core::arch::asm!("ud2", options(noreturn, nostack));
}

#[export_name = "switching_to_idle"]
pub(crate) unsafe extern "C" fn switching_to_idle_impl(_rq: *mut abi::RunqueueMirror, _p: *mut bindings::task_struct) {
    bug();
}

#[export_name = "prio_changed_idle"]
pub(crate) unsafe extern "C" fn prio_changed_idle_impl(_rq: *mut abi::RunqueueMirror, p: *mut bindings::task_struct, oldprio: u64) {
    if (*p).prio as i64 as u64 == oldprio {
        return;
    }
    bug();
}
