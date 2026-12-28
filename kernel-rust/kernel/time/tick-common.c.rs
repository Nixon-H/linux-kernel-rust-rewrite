// SPDX-License-Identifier: GPL-2.0
//! Object-verified transcription of Linux 7.3.7 `kernel/time/tick-common.c`.
//!
//! Configuration: x86-64 SMP, NR_CPUS=2, `CONFIG_TICK_ONESHOT=n`,
//! `CONFIG_NO_HZ*=n`, `CONFIG_GENERIC_CLOCKEVENTS_BROADCAST=y`,
//! `CONFIG_HOTPLUG_CPU=y`, `CONFIG_SUSPEND=n`, `CONFIG_MODULE_UNLOAD=n`,
//! `CONFIG_PROFILING=n`.  Consequently oneshot/nohz/profile/module-put pieces
//! compile away and the periodic tick machinery below is the live object
//! content.  `tick_cpu_device` is emitted manually in `.data..percpu` because
//! Rust has no per-cpu storage class.

#![allow(dead_code)]
#![allow(missing_docs)]
#![allow(non_upper_case_globals)]
#![allow(static_mut_refs)]

use kernel::bindings;
use kernel::ffi::{c_int, c_uint, c_ulong, c_void};

const TICK_DO_TIMER_BOOT: c_int = -2;
const TICKDEV_MODE_PERIODIC: c_int = 0;
const TICK_NSEC: i64 = 4_000_000;
const NR_CPUS: u32 = 2;
const SMALL_CPUMASK_MASK: c_ulong = (1 << NR_CPUS) - 1;

const CLOCK_EVT_FEAT_PERIODIC: c_uint = 0x000001;
const CLOCK_EVT_FEAT_ONESHOT: c_uint = 0x000002;
const CLOCK_EVT_FEAT_C3STOP: c_uint = 0x000008;
const CLOCK_EVT_FEAT_DUMMY: c_uint = 0x000010;

const CLOCK_EVT_STATE_DETACHED: c_uint = 0;
const CLOCK_EVT_STATE_SHUTDOWN: c_uint = 1;
const CLOCK_EVT_STATE_PERIODIC: c_uint = 2;
const CLOCK_EVT_STATE_ONESHOT: c_uint = 3;

const MODULE_STATE_GOING: c_int = 2;

/// Exact field layout of `struct clock_event_device` in this configuration.
#[repr(C, align(64))]
pub struct ClockEventDevice {
    event_handler: Option<unsafe extern "C" fn(*mut ClockEventDevice)>,
    set_next_event: Option<unsafe extern "C" fn(c_ulong, *mut ClockEventDevice) -> c_int>,
    set_next_ktime: Option<unsafe extern "C" fn(i64, *mut ClockEventDevice) -> c_int>,
    set_next_coupled: Option<unsafe extern "C" fn(u64, *mut ClockEventDevice)>,
    next_event: i64,
    max_delta_ns: u64,
    min_delta_ns: u64,
    mult: u32,
    shift: u32,
    state_use_accessors: c_uint,
    features: c_uint,
    cs_id: c_uint,
    next_event_forced: c_uint,
    retries: c_ulong,
    set_state_periodic: Option<unsafe extern "C" fn(*mut ClockEventDevice) -> c_int>,
    set_state_oneshot: Option<unsafe extern "C" fn(*mut ClockEventDevice) -> c_int>,
    set_state_oneshot_stopped: Option<unsafe extern "C" fn(*mut ClockEventDevice) -> c_int>,
    set_state_shutdown: Option<unsafe extern "C" fn(*mut ClockEventDevice) -> c_int>,
    tick_resume: Option<unsafe extern "C" fn(*mut ClockEventDevice) -> c_int>,
    broadcast: Option<unsafe extern "C" fn(*const bindings::cpumask)>,
    suspend: Option<unsafe extern "C" fn(*mut ClockEventDevice)>,
    resume: Option<unsafe extern "C" fn(*mut ClockEventDevice)>,
    min_delta_ticks: c_ulong,
    max_delta_ticks: c_ulong,
    name: *const kernel::ffi::c_char,
    rating: c_int,
    irq: c_int,
    bound_on: c_int,
    cpumask: *const bindings::cpumask,
    list: bindings::list_head,
    owner: *mut c_void,
}

const _: () = assert!(core::mem::offset_of!(ClockEventDevice, next_event) == 0x20);
const _: () = assert!(core::mem::offset_of!(ClockEventDevice, state_use_accessors) == 0x40);
const _: () = assert!(core::mem::offset_of!(ClockEventDevice, features) == 0x44);
const _: () = assert!(core::mem::offset_of!(ClockEventDevice, next_event_forced) == 0x4c);
const _: () = assert!(core::mem::offset_of!(ClockEventDevice, rating) == 0xb0);
const _: () = assert!(core::mem::offset_of!(ClockEventDevice, irq) == 0xb4);
const _: () = assert!(core::mem::offset_of!(ClockEventDevice, cpumask) == 0xc0);
const _: () = assert!(core::mem::offset_of!(ClockEventDevice, owner) == 0xd8);
const _: () = assert!(core::mem::size_of::<ClockEventDevice>() == 0x100);

/// Exact `struct tick_device` layout: pointer at 0, mode at 8, size 16.
#[repr(C)]
pub struct TickDevice {
    evtdev: *mut ClockEventDevice,
    mode: c_int,
}

const _: () = assert!(core::mem::offset_of!(TickDevice, mode) == 8);
const _: () = assert!(core::mem::size_of::<TickDevice>() == 16);

unsafe extern "C" {
    static mut tick_cpu_device: TickDevice;
    static mut jiffies_lock: c_void;
    static mut jiffies_seq: c_uint;

    fn clockevents_exchange_device(old: *mut ClockEventDevice, new: *mut ClockEventDevice);
    fn clockevents_handle_noop(dev: *mut ClockEventDevice);
    fn clockevents_program_event(
        dev: *mut ClockEventDevice,
        expires: i64,
        force: bool,
    ) -> c_int;
    fn clockevents_shutdown(dev: *mut ClockEventDevice);
    fn clockevents_switch_state(dev: *mut ClockEventDevice, state: c_uint);
    fn clockevents_tick_resume(dev: *mut ClockEventDevice) -> c_int;
    fn do_timer(ticks: c_ulong);
    fn hrtimers_resume_local();
    fn irq_can_set_affinity(irq: c_uint) -> c_int;
    fn irq_set_affinity(irq: c_uint, cpumask: *const bindings::cpumask) -> c_int;
    fn _raw_spin_lock(lock: *mut bindings::raw_spinlock_t);
    fn _raw_spin_unlock(lock: *mut bindings::raw_spinlock_t);
    fn tick_broadcast_init();
    fn __tick_broadcast_oneshot_control(state: c_uint) -> c_int;
    fn tick_device_uses_broadcast(dev: *mut ClockEventDevice, cpu: c_int) -> c_int;
    fn tick_install_broadcast_device(dev: *mut ClockEventDevice, cpu: c_int);
    fn tick_is_broadcast_device(dev: *mut ClockEventDevice) -> c_int;
    fn tick_offline_cpu(cpu: c_uint);
    fn tick_resume_broadcast();
    fn tick_resume_check_broadcast() -> bool;
    fn tick_set_periodic_handler(dev: *mut ClockEventDevice, broadcast: c_int);
    fn tick_suspend_broadcast();
    fn timekeeping_valid_for_hres() -> c_int;
    fn update_process_times(user: c_int);
    fn update_wall_time();
}

core::arch::global_asm!(
    r#"
    .section .data..percpu, "aw"
    .balign 16
    .globl tick_cpu_device
    .type tick_cpu_device, @object
tick_cpu_device:
    .quad 0                         /* evtdev */
    .quad 0                         /* mode plus padding */
    .size tick_cpu_device, 16
"#,
    options(att_syntax)
);

/// Tick next event time, zero-initialized in `.bss` exactly as upstream.
#[no_mangle]
pub static mut tick_next_period: i64 = 0;

/// Timekeeping duty owner, initialized to `TICK_DO_TIMER_BOOT` (-2).
#[no_mangle]
#[link_section = ".data..read_mostly"]
pub static mut tick_do_timer_cpu: c_int = TICK_DO_TIMER_BOOT;

/// `smp_processor_id()` — the x86 `%gs:cpu_number` 32-bit per-cpu read.
#[inline(always)]
unsafe fn smp_processor_id() -> c_int {
    let out: u32;
    // SAFETY: exact read-only per-cpu composition used by x86.
    unsafe {
        core::arch::asm!(
            "movl %gs:cpu_number(%rip), {out:e}",
            out = out(reg) out,
            options(nostack, att_syntax),
        );
    }
    out as c_int
}

/// `this_cpu_off` read used by x86 `this_cpu_ptr` in this configuration.
#[inline(always)]
unsafe fn this_cpu_offset() -> usize {
    let out: u64;
    // SAFETY: exact read-only per-cpu offset composition used by x86.
    unsafe {
        core::arch::asm!(
            "movq %gs:this_cpu_off(%rip), {out}",
            out = out(reg) out,
            options(nostack, att_syntax),
        );
    }
    out as usize
}

#[inline(always)]
unsafe fn this_cpu_tick_device() -> *mut TickDevice {
    let base = core::ptr::addr_of!(tick_cpu_device) as usize;
    let off = unsafe { this_cpu_offset() };
    base.wrapping_add(off) as *mut TickDevice
}

/// Direct `__this_cpu_read(tick_cpu_device.evtdev)` composition.
#[inline(always)]
unsafe fn this_cpu_read_evtdev() -> *mut ClockEventDevice {
    let out: u64;
    // SAFETY: exact x86 per-cpu load of the first tick_cpu_device member.
    unsafe {
        core::arch::asm!(
            "movq %gs:tick_cpu_device(%rip), {out}",
            out = out(reg) out,
            options(nostack, att_syntax),
        );
    }
    out as *mut ClockEventDevice
}

#[inline(always)]
unsafe fn read_irq_regs() -> *mut bindings::pt_regs {
    let out: u64;
    // SAFETY: exact read-only per-cpu irq-regs pointer composition.
    unsafe {
        core::arch::asm!(
            "movq %gs:__irq_regs(%rip), {out}",
            out = out(reg) out,
            options(nostack, att_syntax),
        );
    }
    out as *mut bindings::pt_regs
}

#[inline(always)]
unsafe fn cpu_relax() {
    // SAFETY: x86 pause is a memory-ordering-safe hint in this context.
    unsafe {
        core::arch::asm!("pause", options(nostack, att_syntax));
    }
}

#[inline(always)]
unsafe fn user_mode(regs: *const bindings::pt_regs) -> c_int {
    /* x86 user_mode() is a boolean: update_process_times() documents its
     * argument as exactly 1 for user ticks and 0 for system ticks.  Do not
     * leak the raw RPL value 3 into that API. */
    unsafe { ((((*regs).__bindgen_anon_1.cs as c_ulong) & 3) != 0) as c_int }
}

#[inline(always)]
unsafe fn read_seqcount_jiffies() -> c_uint {
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!(jiffies_seq)) }
}

#[inline(always)]
unsafe fn write_seqcount_begin_jiffies() {
    unsafe {
        let p = core::ptr::addr_of_mut!(jiffies_seq);
        let v = core::ptr::read_volatile(p).wrapping_add(1);
        core::ptr::write_volatile(p, v);
    }
}

#[inline(always)]
unsafe fn write_seqcount_end_jiffies() {
    unsafe { write_seqcount_begin_jiffies() }
}

#[inline(always)]
unsafe fn read_jiffies_seq_begin() -> c_uint {
    loop {
        let seq = unsafe { read_seqcount_jiffies() };
        if seq & 1 == 0 {
            return seq;
        }
        unsafe { cpu_relax() };
    }
}

#[inline(always)]
unsafe fn cpumask_test_cpu(cpu: c_int, mask: *const bindings::cpumask) -> bool {
    let set: u8;
    // SAFETY: callers pass a valid CPU and cpumask; this is the plain x86
    // variable-index `btq` composition used by upstream cpumask_test_cpu.
    unsafe {
        core::arch::asm!(
            "btq {cpu}, ({mask})",
            "setc {out}",
            cpu = in(reg) (cpu as u32) as u64,
            mask = in(reg) mask,
            out = out(reg_byte) set,
            options(att_syntax),
        );
    }
    set != 0
}

/// `cpumask_of(cpu)` with NR_CPUS=2 and BITS_PER_LONG=64.
#[inline(always)]
unsafe fn cpumask_of(cpu: c_int) -> *const bindings::cpumask {
    let cpuu = cpu as u32;
    let rem = cpuu % 64;
    let word = cpuu / 64;
    let row = 1usize.wrapping_add(rem as usize).wrapping_sub(word as usize);
    let base = core::ptr::addr_of!(bindings::cpu_bit_bitmap) as usize;
    base.wrapping_add(row.wrapping_mul(8)) as *const bindings::cpumask
}

/// `cpumask_equal` for compile-time-small two-bit masks.
#[inline(always)]
unsafe fn cpumask_equal(a: *const bindings::cpumask, b: *const bindings::cpumask) -> bool {
    unsafe { (((*a).bits[0]) ^ ((*b).bits[0])) & SMALL_CPUMASK_MASK == 0 }
}

/// `cpumask_first` for compile-time-small two-bit masks.
#[inline(always)]
unsafe fn cpumask_first(mask: *const bindings::cpumask) -> c_int {
    let bits = unsafe { (*mask).bits[0] } & SMALL_CPUMASK_MASK;
    if bits == 0 {
        NR_CPUS as c_int
    } else {
        bits.trailing_zeros() as c_int
    }
}

#[inline(always)]
unsafe fn per_cpu_tick_device(cpu: c_int) -> *mut TickDevice {
    let idx = cpu as i64 as usize;
    let base = core::ptr::addr_of!(bindings::__per_cpu_offset) as *const c_ulong;
    let off = unsafe { core::ptr::read_volatile(base.add(idx)) };
    (core::ptr::addr_of!(tick_cpu_device) as usize).wrapping_add(off) as *mut TickDevice
}

#[inline(always)]
unsafe fn clockevent_state_oneshot(dev: *const ClockEventDevice) -> bool {
    unsafe { (*dev).state_use_accessors == CLOCK_EVT_STATE_ONESHOT }
}

#[inline(always)]
unsafe fn try_module_get_no_unload(owner: *mut c_void) -> bool {
    owner.is_null() || unsafe { *(owner.cast::<c_int>()) } != MODULE_STATE_GOING
}

/// `tick_get_device` — return the per-cpu tick device for `cpu`.
///
/// # Safety
///
/// `cpu` must be a valid CPU index as required by upstream `per_cpu`.
#[no_mangle]
pub unsafe extern "C" fn tick_get_device(cpu: c_int) -> *mut TickDevice {
    unsafe { per_cpu_tick_device(cpu) }
}

/// Periodic tick work, upstream-local helper.
#[inline(never)]
#[no_mangle]
unsafe fn tick_periodic(cpu: c_int) {
    unsafe {
        if core::ptr::read_volatile(core::ptr::addr_of!(tick_do_timer_cpu)) == cpu {
            _raw_spin_lock(core::ptr::addr_of!(jiffies_lock).cast_mut().cast());
            write_seqcount_begin_jiffies();

            let next = core::ptr::read_volatile(core::ptr::addr_of!(tick_next_period))
                .wrapping_add(TICK_NSEC);
            core::ptr::write_volatile(core::ptr::addr_of_mut!(tick_next_period), next);

            do_timer(1);
            write_seqcount_end_jiffies();
            _raw_spin_unlock(core::ptr::addr_of!(jiffies_lock).cast_mut().cast());
            update_wall_time();
        }

        let regs = read_irq_regs();
        update_process_times(user_mode(regs));
        /* profile_tick(CPU_PROFILING) compiles away in this configuration. */
    }
}

/// `tick_is_oneshot_available` — exact compile-time collapsed feature test.
///
/// # Safety
///
/// Reads this CPU's clock-event device pointer using the upstream per-cpu
/// composition; the device need not exist and NULL is handled exactly as in C.
#[no_mangle]
pub unsafe extern "C" fn tick_is_oneshot_available() -> c_int {
    unsafe {
        let dev = this_cpu_read_evtdev();
        if dev.is_null() || (*dev).features & CLOCK_EVT_FEAT_ONESHOT == 0 {
            return 0;
        }
        if (*dev).features & CLOCK_EVT_FEAT_C3STOP == 0 {
            return 1;
        }
        /* tick_broadcast_oneshot_available() is compile-time false here. */
        0
    }
}

/// `tick_handle_periodic` — periodic clock-event handler.
///
/// # Safety
///
/// `dev` must be the active clock-event device invoking its interrupt handler.
#[no_mangle]
pub unsafe extern "C" fn tick_handle_periodic(dev: *mut ClockEventDevice) {
    unsafe {
        let cpu = smp_processor_id();
        let mut next = (*dev).next_event;

        (*dev).next_event_forced = 0;
        tick_periodic(cpu);

        if !clockevent_state_oneshot(dev) {
            return;
        }
        loop {
            next = next.wrapping_add(TICK_NSEC);
            if clockevents_program_event(dev, next, false) == 0 {
                return;
            }
            if timekeeping_valid_for_hres() != 0 {
                tick_periodic(cpu);
            }
        }
    }
}

/// `tick_setup_periodic` — configure periodic mode or program periodic shots.
///
/// # Safety
///
/// `dev` must be a valid clock-event device being programmed by the tick core.
#[no_mangle]
pub unsafe extern "C" fn tick_setup_periodic(dev: *mut ClockEventDevice, broadcast: c_int) {
    unsafe {
        tick_set_periodic_handler(dev, broadcast);

        if (*dev).features & CLOCK_EVT_FEAT_DUMMY != 0 {
            return;
        }

        if (*dev).features & CLOCK_EVT_FEAT_PERIODIC != 0 {
            clockevents_switch_state(dev, CLOCK_EVT_STATE_PERIODIC);
            return;
        }

        let mut next;
        loop {
            let seq = read_jiffies_seq_begin();
            next = core::ptr::read_volatile(core::ptr::addr_of!(tick_next_period));
            if read_seqcount_jiffies() == seq {
                break;
            }
        }

        clockevents_switch_state(dev, CLOCK_EVT_STATE_ONESHOT);
        loop {
            if clockevents_program_event(dev, next, false) == 0 {
                return;
            }
            next = next.wrapping_add(TICK_NSEC);
        }
    }
}

#[inline(never)]
#[no_mangle]
unsafe fn tick_setup_device(
    td: *mut TickDevice,
    newdev: *mut ClockEventDevice,
    cpu: c_int,
    cpumask: *const bindings::cpumask,
) {
    unsafe {
        if (*td).evtdev.is_null() {
            if core::ptr::read_volatile(core::ptr::addr_of!(tick_do_timer_cpu)) == TICK_DO_TIMER_BOOT {
                core::ptr::write_volatile(core::ptr::addr_of_mut!(tick_do_timer_cpu), cpu);
                core::ptr::write_volatile(core::ptr::addr_of_mut!(tick_next_period), bindings::ktime_get());
            }
            (*td).mode = TICKDEV_MODE_PERIODIC;
        } else {
            (*(*td).evtdev).event_handler = Some(clockevents_handle_noop);
        }

        (*td).evtdev = newdev;

        if !cpumask_equal((*newdev).cpumask, cpumask) {
            irq_set_affinity((*newdev).irq as c_uint, cpumask);
        }

        if tick_device_uses_broadcast(newdev, cpu) != 0 {
            return;
        }

        if (*td).mode == TICKDEV_MODE_PERIODIC {
            tick_setup_periodic(newdev, 0);
        } else {
            /* tick_setup_oneshot() is BUG() with CONFIG_TICK_ONESHOT=n. */
            core::arch::asm!("ud2", options(noreturn, nostack, att_syntax));
        }
    }
}

/// `tick_install_replacement` — replace this CPU's clock-event device.
///
/// # Safety
///
/// `newdev` must be a registered detached clock-event device suitable for the
/// current CPU, as required by the clockevents core.
#[no_mangle]
pub unsafe extern "C" fn tick_install_replacement(newdev: *mut ClockEventDevice) {
    unsafe {
        let td = this_cpu_tick_device();
        let cpu = smp_processor_id();

        clockevents_exchange_device((*td).evtdev, newdev);
        tick_setup_device(td, newdev, cpu, cpumask_of(cpu));
        /* tick_oneshot_notify() is empty with CONFIG_TICK_ONESHOT=n. */
    }
}

unsafe fn tick_check_percpu(
    curdev: *mut ClockEventDevice,
    newdev: *mut ClockEventDevice,
    cpu: c_int,
) -> bool {
    unsafe {
        if !cpumask_test_cpu(cpu, (*newdev).cpumask) {
            return false;
        }
        if cpumask_equal((*newdev).cpumask, cpumask_of(cpu)) {
            return true;
        }
        if (*newdev).irq >= 0 && irq_can_set_affinity((*newdev).irq as c_uint) == 0 {
            return false;
        }
        if !curdev.is_null() && cpumask_equal((*curdev).cpumask, cpumask_of(cpu)) {
            return false;
        }
        true
    }
}

unsafe fn tick_check_preferred(
    curdev: *mut ClockEventDevice,
    newdev: *mut ClockEventDevice,
) -> bool {
    unsafe {
        if (*newdev).features & CLOCK_EVT_FEAT_ONESHOT == 0 {
            if !curdev.is_null() && (*curdev).features & CLOCK_EVT_FEAT_ONESHOT != 0 {
                return false;
            }
            /* tick_oneshot_mode_active() is compile-time false. */
        }

        curdev.is_null()
            || (*newdev).rating > (*curdev).rating
            || !cpumask_equal((*curdev).cpumask, (*newdev).cpumask)
    }
}

/// `tick_check_replacement` — test whether `newdev` is a better CPU device.
///
/// # Safety
///
/// `curdev` may be null; `newdev` must be a valid clock-event device.
#[no_mangle]
pub unsafe extern "C" fn tick_check_replacement(
    curdev: *mut ClockEventDevice,
    newdev: *mut ClockEventDevice,
) -> bool {
    unsafe {
        if !tick_check_percpu(curdev, newdev, smp_processor_id()) {
            return false;
        }
        tick_check_preferred(curdev, newdev)
    }
}

/// `tick_check_new_device` — install or broadcast-classify a new device.
///
/// # Safety
///
/// Called by the clockevents core with `clockevents_lock` held and interrupts
/// disabled, exactly as upstream.
#[no_mangle]
pub unsafe extern "C" fn tick_check_new_device(newdev: *mut ClockEventDevice) {
    unsafe {
        let cpu = smp_processor_id();
        let td = per_cpu_tick_device(cpu);
        let mut curdev = (*td).evtdev;

        if !tick_check_replacement(curdev, newdev) {
            tick_install_broadcast_device(newdev, cpu);
            return;
        }

        if !try_module_get_no_unload((*newdev).owner) {
            return;
        }

        if tick_is_broadcast_device(curdev) != 0 {
            clockevents_shutdown(curdev);
            curdev = core::ptr::null_mut();
        }
        clockevents_exchange_device(curdev, newdev);
        tick_setup_device(td, newdev, cpu, cpumask_of(cpu));
        /* tick_oneshot_notify() is empty with CONFIG_TICK_ONESHOT=n. */
    }
}

/// `tick_broadcast_oneshot_control` — enter/exit broadcast oneshot control.
///
/// # Safety
///
/// Called with interrupts disabled and this CPU's tick device present, exactly
/// as upstream.
#[no_mangle]
pub unsafe extern "C" fn tick_broadcast_oneshot_control(state: c_uint) -> c_int {
    unsafe {
        let td = this_cpu_tick_device();
        if (*(*td).evtdev).features & CLOCK_EVT_FEAT_C3STOP == 0 {
            return 0;
        }
        __tick_broadcast_oneshot_control(state)
    }
}

/// `tick_assert_timekeeping_handover` — WARN_ON_ONCE compiles to no machinery.
///
/// # Safety
///
/// Same hotplug calling contract as upstream.
#[no_mangle]
pub unsafe extern "C" fn tick_assert_timekeeping_handover() {}

/// `tick_cpu_dying` — transfer timekeeping duty away from a dying CPU.
///
/// # Safety
///
/// Called during CPU teardown with the upstream stop-machine serialization.
#[no_mangle]
pub unsafe extern "C" fn tick_cpu_dying(dying_cpu: c_uint) -> c_int {
    unsafe {
        if core::ptr::read_volatile(core::ptr::addr_of!(tick_do_timer_cpu)) == dying_cpu as c_int {
            let first = cpumask_first(core::ptr::addr_of!(bindings::__cpu_online_mask));
            core::ptr::write_volatile(core::ptr::addr_of_mut!(tick_do_timer_cpu), first);
        }
        /* tick_sched_timer_dying() is empty with CONFIG_TICK_ONESHOT=n. */
        tick_offline_cpu(dying_cpu);
        0
    }
}

/// `tick_shutdown` — shutdown the outgoing CPU's event device.
///
/// # Safety
///
/// Called by the dying CPU with clockevents_lock held and interrupts disabled.
#[no_mangle]
pub unsafe extern "C" fn tick_shutdown() {
    unsafe {
        let td = this_cpu_tick_device();
        let dev = (*td).evtdev;

        (*td).mode = TICKDEV_MODE_PERIODIC;
        if !dev.is_null() {
            clockevents_exchange_device(dev, core::ptr::null_mut());
            (*dev).event_handler = Some(clockevents_handle_noop);
            (*td).evtdev = core::ptr::null_mut();
        }
    }
}

/// `tick_suspend_local` — suspend this CPU's tick device.
///
/// # Safety
///
/// Called on the local CPU with interrupts disabled and no concurrent device
/// replacement, as upstream.
#[no_mangle]
#[inline(never)]
pub unsafe extern "C" fn tick_suspend_local() {
    unsafe {
        let td = this_cpu_tick_device();
        clockevents_shutdown((*td).evtdev);
    }
}

/// `tick_resume_local` — resume this CPU's tick device.
///
/// # Safety
///
/// Called on the local CPU with upstream resume-time serialization.
#[no_mangle]
pub unsafe extern "C" fn tick_resume_local() {
    unsafe {
        let td = this_cpu_tick_device();
        let broadcast = tick_resume_check_broadcast();

        clockevents_tick_resume((*td).evtdev);
        if !broadcast {
            if (*td).mode == TICKDEV_MODE_PERIODIC {
                tick_setup_periodic((*td).evtdev, 0);
            } else {
                /* tick_resume_oneshot() is BUG() with CONFIG_TICK_ONESHOT=n. */
                core::arch::asm!("ud2", options(noreturn, nostack, att_syntax));
            }
        }
        hrtimers_resume_local();
    }
}

/// `tick_suspend` — suspend local and broadcast tick devices.
///
/// # Safety
///
/// Called with upstream syscore/freeze serialization.
#[no_mangle]
pub unsafe extern "C" fn tick_suspend() {
    unsafe {
        tick_suspend_local();
        tick_suspend_broadcast();
    }
}

/// `tick_resume` — resume broadcast and local tick devices.
///
/// # Safety
///
/// Called with upstream syscore resume serialization.
#[no_mangle]
pub unsafe extern "C" fn tick_resume() {
    unsafe {
        tick_resume_broadcast();
        tick_resume_local();
    }
}

/// `tick_init` — initialize broadcast state.  `tick_nohz_init()` is empty.
///
/// # Safety
///
/// Kernel init entry point with the upstream calling contract.
#[no_mangle]
#[link_section = ".init.text"]
pub unsafe extern "C" fn tick_init() {
    unsafe {
        tick_broadcast_init();
    }
}

core::arch::global_asm!(
    r#"
    .section ".export_symbol", "a"
__export_symbol_tick_broadcast_oneshot_control:
    .asciz "GPL"
    .ascii "\0"
    .balign 8
    .quad tick_broadcast_oneshot_control
    .previous

    .section ".discard.addressable", "aw"
    .balign 8
__UNIQUE_ID_addressable_tick_broadcast_oneshot_control_490:
    .quad tick_broadcast_oneshot_control
    .previous
"#
);
