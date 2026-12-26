// SPDX-License-Identifier: GPL-2.0
//! Object-verified transcription of Linux 7.3.7 `kernel/time/tick-broadcast.c`.
//!
//! Configuration: x86-64 SMP, NR_CPUS=2, HZ=250,
//! `CONFIG_GENERIC_CLOCKEVENTS_BROADCAST=y`, `CONFIG_HOTPLUG_CPU=y`,
//! `CONFIG_TICK_ONESHOT=n`, `CONFIG_NO_HZ*=n`, `CONFIG_MODULE_UNLOAD=n`,
//! `CONFIG_BUG=n`, and no architecture broadcast-IPI implementation
//! (`tick_broadcast` is the constant NULL).  The oneshot broadcast machinery
//! therefore evaporates; impossible calls into it retain the pristine `ud2`
//! trap.  Static cpumasks, once bytes, the cacheline-aligned raw lock, the
//! sole GPL export, and its reverse `.discard.addressable` record are emitted
//! explicitly because they are object-layout ABI.

#![allow(dead_code)]
#![allow(missing_docs)]
#![allow(static_mut_refs)]

use kernel::bindings;
use kernel::ffi::{c_char, c_int, c_uint, c_ulong, c_void};

const ENODEV: c_int = 19;
const EINVAL: c_int = 22;
const EBUSY: c_int = 16;

const TICKDEV_MODE_PERIODIC: c_int = 0;
const TICKDEV_MODE_ONESHOT: c_int = 1;

const TICK_BROADCAST_OFF: c_uint = 0;
const TICK_BROADCAST_ON: c_uint = 1;
const TICK_BROADCAST_FORCE: c_uint = 2;

const CLOCK_EVT_FEAT_ONESHOT: c_uint = 0x000002;
const CLOCK_EVT_FEAT_C3STOP: c_uint = 0x000008;
const CLOCK_EVT_FEAT_DUMMY: c_uint = 0x000010;
const CLOCK_EVT_FEAT_PERCPU: c_uint = 0x000040;
const CLOCK_EVT_FEAT_HRTIMER: c_uint = 0x000080;

const CLOCK_EVT_STATE_SHUTDOWN: c_int = 1;
const CLOCK_EVT_STATE_ONESHOT: c_int = 3;
const MODULE_STATE_GOING: c_int = 2;
const TICK_NSEC: i64 = 4_000_000;
const NR_CPUS_MASK: c_ulong = 0x3;

/// Exact field layout of `struct clock_event_device` in this configuration.
/// Function-pointer slots are machine words so indirect calls have the same
/// unchecked-null behavior as the C object.
#[repr(C, align(64))]
pub struct ClockEventDevice {
    event_handler: usize,
    set_next_event: usize,
    set_next_ktime: usize,
    set_next_coupled: usize,
    next_event: i64,
    max_delta_ns: u64,
    min_delta_ns: u64,
    mult: u32,
    shift: u32,
    state_use_accessors: c_int,
    features: c_uint,
    cs_id: c_uint,
    next_event_forced: c_uint,
    retries: c_ulong,
    set_state_periodic: usize,
    set_state_oneshot: usize,
    set_state_oneshot_stopped: usize,
    set_state_shutdown: usize,
    tick_resume: usize,
    broadcast: usize,
    suspend: usize,
    resume: usize,
    min_delta_ticks: c_ulong,
    max_delta_ticks: c_ulong,
    name: *const c_char,
    rating: c_int,
    irq: c_int,
    bound_on: c_int,
    cpumask: *const bindings::cpumask,
    list: bindings::list_head,
    owner: *mut c_void,
}

const _: () = assert!(core::mem::offset_of!(ClockEventDevice, event_handler) == 0x00);
const _: () = assert!(core::mem::offset_of!(ClockEventDevice, next_event) == 0x20);
const _: () = assert!(core::mem::offset_of!(ClockEventDevice, state_use_accessors) == 0x40);
const _: () = assert!(core::mem::offset_of!(ClockEventDevice, features) == 0x44);
const _: () = assert!(core::mem::offset_of!(ClockEventDevice, next_event_forced) == 0x4c);
const _: () = assert!(core::mem::offset_of!(ClockEventDevice, broadcast) == 0x80);
const _: () = assert!(core::mem::offset_of!(ClockEventDevice, name) == 0xa8);
const _: () = assert!(core::mem::offset_of!(ClockEventDevice, rating) == 0xb0);
const _: () = assert!(core::mem::offset_of!(ClockEventDevice, cpumask) == 0xc0);
const _: () = assert!(core::mem::offset_of!(ClockEventDevice, owner) == 0xd8);
const _: () = assert!(core::mem::size_of::<ClockEventDevice>() == 0x100);

/// Exact `struct tick_device` layout: `evtdev` at zero, `mode` at eight,
/// size sixteen.
#[repr(C)]
pub struct TickDevice {
    evtdev: *mut ClockEventDevice,
    mode: c_int,
}

const _: () = assert!(core::mem::offset_of!(TickDevice, mode) == 8);
const _: () = assert!(core::mem::size_of::<TickDevice>() == 16);

unsafe extern "C" {
    static mut tick_cpu_device: TickDevice;
    static mut tick_broadcast_device: TickDevice;
    static mut tick_broadcast_forced: c_int;
    static mut tmpmask: c_ulong;
    static mut tick_broadcast_on: c_ulong;
    static mut tick_broadcast_mask: c_ulong;
    static mut tick_broadcast_lock: bindings::raw_spinlock_t;
    static mut tick_warn_once_flag: u8;
    static mut tick_err_once_flag: u8;
    static tick_broadcast_no_func_fmt: c_char;
    static tick_broadcast_failed_fmt: c_char;

    fn tick_setup_periodic(dev: *mut ClockEventDevice, broadcast: c_int);
    fn tick_handle_periodic(dev: *mut ClockEventDevice);
    fn clockevents_shutdown(dev: *mut ClockEventDevice);
    fn clockevents_program_event(dev: *mut ClockEventDevice, expires: i64, force: bool) -> c_int;
    fn clockevents_tick_resume(dev: *mut ClockEventDevice) -> c_int;
    fn __clockevents_exchange_device(old: *mut ClockEventDevice, new: *mut ClockEventDevice);
    fn clockevents_handle_noop(dev: *mut ClockEventDevice);
    fn __clockevents_update_freq(dev: *mut ClockEventDevice, freq: u32) -> c_int;
    fn _raw_spin_lock_irqsave(lock: *mut bindings::raw_spinlock_t) -> c_ulong;
    fn _raw_spin_unlock_irqrestore(lock: *mut bindings::raw_spinlock_t, flags: c_ulong);
    fn _raw_spin_lock(lock: *mut bindings::raw_spinlock_t);
    fn _raw_spin_unlock(lock: *mut bindings::raw_spinlock_t);
    fn _printk(fmt: *const c_char, ...) -> c_int;
}

core::arch::global_asm!(
    r#"
    /* cpumask_var_t objects are one u64 each with NR_CPUS=2.  Keep the
     * pristine byte layout: forced+padding, tmpmask, on-mask, mask, then
     * the 16-byte struct tick_device. */
    .section .bss, "aw", @nobits
    .balign 16
    .type tick_broadcast_forced, @object
tick_broadcast_forced:
    .zero 4
    .size tick_broadcast_forced, 4
    .zero 4
    .balign 8
    .type tmpmask, @object
tmpmask:
    .zero 8
    .size tmpmask, 8
    .type tick_broadcast_on, @object
tick_broadcast_on:
    .zero 8
    .size tick_broadcast_on, 8
    .type tick_broadcast_mask, @object
tick_broadcast_mask:
    .zero 8
    .size tick_broadcast_mask, 8
    .type tick_broadcast_device, @object
tick_broadcast_device:
    .zero 16
    .size tick_broadcast_device, 16

    /* pr_*_once storage in emitted data, not BSS. */
    .section .data..once, "aw"
    .type __already_done.0, @object
__already_done.0:
    .byte 0
    .size __already_done.0, 1
    .type __already_done.1, @object
__already_done.1:
    .byte 0
    .size __already_done.1, 1
    .set tick_warn_once_flag, __already_done.0
    .set tick_err_once_flag, __already_done.1

    /* DEFINE_RAW_SPINLOCK tick_broadcast_lock, cacheline aligned. */
    .section .data..cacheline_aligned, "aw"
    .balign 64
    .type tick_broadcast_lock, @object
tick_broadcast_lock:
    .zero 4
    .size tick_broadcast_lock, 4

    .section .rodata.str1.1, "aMS", @progbits, 1
tick_broadcast_no_func_fmt:
    .asciz "\0014%s depends on broadcast, but no broadcast function available\n"
tick_broadcast_failed_fmt:
    .asciz "\0012Failed to broadcast timer tick. Some CPUs may be unresponsive.\n"
"#,
    options(att_syntax)
);

type EventHandler = unsafe extern "C" fn(*mut ClockEventDevice);
type BroadcastHandler = unsafe extern "C" fn(*const bindings::cpumask);

#[inline(always)]
unsafe fn call_event_handler(bits: usize, dev: *mut ClockEventDevice) {
    unsafe { core::mem::transmute::<usize, EventHandler>(bits)(dev) }
}

#[inline(always)]
unsafe fn call_broadcast_handler(bits: usize, mask: *const bindings::cpumask) {
    unsafe { core::mem::transmute::<usize, BroadcastHandler>(bits)(mask) }
}

#[inline(always)]
unsafe fn lock_broadcast() -> c_ulong {
    unsafe { _raw_spin_lock_irqsave(core::ptr::addr_of_mut!(tick_broadcast_lock)) }
}

#[inline(always)]
unsafe fn unlock_broadcast(flags: c_ulong) {
    unsafe { _raw_spin_unlock_irqrestore(core::ptr::addr_of_mut!(tick_broadcast_lock), flags) }
}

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

/// Read x86's `this_cpu_off` in the exact `%gs` composition used by
/// `this_cpu_ptr(&tick_cpu_device)` in the pristine object.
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

#[inline(always)]
unsafe fn per_cpu_tick_device(cpu: c_int) -> *mut TickDevice {
    let idx = cpu as u32 as usize;
    let table = core::ptr::addr_of!(bindings::__per_cpu_offset) as *const c_ulong;
    let off = unsafe { core::ptr::read_volatile(table.add(idx)) };
    (core::ptr::addr_of!(tick_cpu_device) as usize).wrapping_add(off) as *mut TickDevice
}

/// Variable-index plain `btq`, as in x86 `cpumask_test_cpu`.
#[inline(always)]
unsafe fn cpumask_test_cpu(cpu: c_int, mask: *const c_ulong) -> bool {
    let set: u8;
    // SAFETY: callers pass a valid CPU and a valid one-word small cpumask.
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

/// Atomic variable-index `lock btsq`.
#[inline(always)]
unsafe fn cpumask_set_cpu(cpu: c_int, mask: *mut c_ulong) {
    // SAFETY: callers pass a valid CPU and writable one-word small cpumask.
    unsafe {
        core::arch::asm!(
            "lock btsq {cpu}, ({mask})",
            cpu = in(reg) (cpu as u32) as u64,
            mask = in(reg) mask,
            options(att_syntax),
        );
    }
}

/// Atomic variable-index `lock btrq`.
#[inline(always)]
unsafe fn cpumask_clear_cpu(cpu: c_int, mask: *mut c_ulong) {
    // SAFETY: callers pass a valid CPU and writable one-word small cpumask.
    unsafe {
        core::arch::asm!(
            "lock btrq {cpu}, ({mask})",
            cpu = in(reg) (cpu as u32) as u64,
            mask = in(reg) mask,
            options(att_syntax),
        );
    }
}

/// Atomic test-and-set; the carry flag is the old bit value.
#[inline(always)]
unsafe fn cpumask_test_and_set_cpu(cpu: c_int, mask: *mut c_ulong) -> bool {
    let old: u8;
    // SAFETY: callers pass a valid CPU and writable one-word small cpumask.
    unsafe {
        core::arch::asm!(
            "lock btsq {cpu}, ({mask})",
            "setc {out}",
            cpu = in(reg) (cpu as u32) as u64,
            mask = in(reg) mask,
            out = out(reg_byte) old,
            options(att_syntax),
        );
    }
    old != 0
}

/// Atomic test-and-clear; the carry flag is the old bit value.
#[inline(always)]
unsafe fn cpumask_test_and_clear_cpu(cpu: c_int, mask: *mut c_ulong) -> bool {
    let old: u8;
    // SAFETY: callers pass a valid CPU and writable one-word small cpumask.
    unsafe {
        core::arch::asm!(
            "lock btrq {cpu}, ({mask})",
            "setc {out}",
            cpu = in(reg) (cpu as u32) as u64,
            mask = in(reg) mask,
            out = out(reg_byte) old,
            options(att_syntax),
        );
    }
    old != 0
}

#[inline(always)]
unsafe fn mask_word(mask: *const c_ulong) -> c_ulong {
    unsafe { core::ptr::read_volatile(mask) }
}

#[inline(always)]
unsafe fn cpumask_empty(mask: *const c_ulong) -> bool {
    unsafe { mask_word(mask) & NR_CPUS_MASK == 0 }
}

#[inline(always)]
unsafe fn broadcast_lock_ptr() -> *mut bindings::raw_spinlock_t {
    core::ptr::addr_of_mut!(tick_broadcast_lock)
}

#[inline(always)]
unsafe fn broadcast_device_evtdev() -> *mut ClockEventDevice {
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*(&raw mut tick_broadcast_device)).evtdev)) }
}

/* The helper above is intentionally not used: keeping a direct field access
 * at each callsite produces the same read composition as upstream without
 * imposing cross-call ordering. */

#[inline(never)]
unsafe fn tick_broadcast_start_periodic_impl(bc: *mut ClockEventDevice) {
    unsafe {
        if !bc.is_null() {
            (*bc).next_event_forced = 0;
            tick_setup_periodic(bc, 1);
        }
    }
}

core::arch::global_asm!(
    ".type tick_broadcast_start_periodic,@function",
    ".set tick_broadcast_start_periodic, {impl_}",
    impl_ = sym tick_broadcast_start_periodic_impl,
);

#[inline(always)]
unsafe fn tick_check_broadcast_device(
    curdev: *mut ClockEventDevice,
    newdev: *mut ClockEventDevice,
) -> bool {
    unsafe {
        let features = (*newdev).features;
        if features & (CLOCK_EVT_FEAT_DUMMY | CLOCK_EVT_FEAT_PERCPU | CLOCK_EVT_FEAT_C3STOP) != 0 {
            return false;
        }
        if (*(&raw mut tick_broadcast_device)).mode == TICKDEV_MODE_ONESHOT
            && features & CLOCK_EVT_FEAT_ONESHOT == 0
        {
            return false;
        }
        curdev.is_null() || (*newdev).rating > (*curdev).rating
    }
}

#[inline(always)]
unsafe fn try_module_get_no_unload(owner: *mut c_void) -> bool {
    owner.is_null() || unsafe { *(owner.cast::<c_int>()) } != MODULE_STATE_GOING
}

/// Conditionally install/replace the broadcast device.
///
/// # Safety
///
/// Upstream clockevents registration contract.
#[no_mangle]
pub unsafe extern "C" fn tick_install_broadcast_device(dev: *mut ClockEventDevice, _cpu: c_int) {
    unsafe {
        let flags = lock_broadcast();

        /* tick_set_oneshot_wakeup_device() is compiled-out false here. */
        let cur = (*(&raw mut tick_broadcast_device)).evtdev;
        let mut install = false;
        if tick_check_broadcast_device(cur, dev) && try_module_get_no_unload((*dev).owner) {
            __clockevents_exchange_device(cur, dev);
            if !cur.is_null() {
                (*cur).event_handler = clockevents_handle_noop as *const () as usize;
            }
            core::ptr::write_volatile(
                core::ptr::addr_of_mut!((*(&raw mut tick_broadcast_device)).evtdev),
                dev,
            );
            if !cpumask_empty(core::ptr::addr_of!(tick_broadcast_mask) as *const c_ulong) {
                tick_broadcast_start_periodic_impl(dev);
            }
            install = true;
        }

        unlock_broadcast(flags);

        /* CONFIG_MODULE_UNLOAD=n removes module_put().  The trailing oneshot
         * notification path is compiled out because CONFIG_TICK_ONESHOT=n. */
        let _ = install;
    }
}

/// Check whether `dev` is the installed broadcast device.
///
/// # Safety
///
/// Pure comparison helper with upstream ABI.  Upstream preserves the
/// out-of-line call from `tick_broadcast_update_freq`, so prevent LLVM from
/// folding the comparison into that caller.
#[inline(never)]
#[no_mangle]
pub unsafe extern "C" fn tick_is_broadcast_device(dev: *mut ClockEventDevice) -> c_int {
    unsafe { (!dev.is_null() && (*(&raw mut tick_broadcast_device)).evtdev == dev) as c_int }
}

/// Update a broadcast device's frequency under the broadcast lock.
///
/// # Safety
///
/// Upstream clockevents reconfiguration contract.
#[no_mangle]
pub unsafe extern "C" fn tick_broadcast_update_freq(dev: *mut ClockEventDevice, freq: u32) -> c_int {
    unsafe {
        let mut ret = -ENODEV;
        if tick_is_broadcast_device(dev) != 0 {
            _raw_spin_lock(broadcast_lock_ptr());
            ret = __clockevents_update_freq(dev, freq);
            _raw_spin_unlock(broadcast_lock_ptr());
        }
        ret
    }
}

/// Broadcast error fallback: emit the critical message once.
///
/// # Safety
///
/// Broadcast-function callback contract; `mask` is intentionally unused.
#[inline(never)]
unsafe extern "C" fn err_broadcast_impl(_mask: *const bindings::cpumask) {
    unsafe {
        if core::ptr::read_volatile(core::ptr::addr_of!(tick_err_once_flag)) == 0 {
            core::ptr::write_volatile(core::ptr::addr_of_mut!(tick_err_once_flag), 1);
            _printk(core::ptr::addr_of!(tick_broadcast_failed_fmt));
        }
    }
}

core::arch::global_asm!(
    ".type err_broadcast,@function",
    ".set err_broadcast, {impl_}",
    impl_ = sym err_broadcast_impl,
);

/// Install the broadcast helper on a dummy or C3-stop-affected device.
///
/// # Safety
///
/// `dev` must be valid clock-event storage.
#[inline(never)]
unsafe fn tick_device_setup_broadcast_func_impl(dev: *mut ClockEventDevice) {
    unsafe {
        if (*dev).broadcast != 0 {
            return;
        }
        /* The architecture tick_broadcast hook is NULL in this build, so the
         * first upstream assignment is a no-op and the fallback is installed. */
        if core::ptr::read_volatile(core::ptr::addr_of!(tick_warn_once_flag)) == 0 {
            let name = (*dev).name;
            core::ptr::write_volatile(core::ptr::addr_of_mut!(tick_warn_once_flag), 1);
            _printk(core::ptr::addr_of!(tick_broadcast_no_func_fmt), name);
        }
        (*dev).broadcast = err_broadcast_impl as *const () as usize;
    }
}

core::arch::global_asm!(
    ".type tick_device_setup_broadcast_func,@function",
    ".set tick_device_setup_broadcast_func, {impl_}",
    impl_ = sym tick_device_setup_broadcast_func_impl,
);

/// Check whether a CPU-local device is a broadcast placeholder.
///
/// # Safety
///
/// Upstream clockevents registration contract.  The broadcast lock provides
/// the required serialization.
#[no_mangle]
pub unsafe extern "C" fn tick_device_uses_broadcast(
    dev: *mut ClockEventDevice,
    cpu: c_int,
) -> c_int {
    unsafe {
        let bc = (*(&raw mut tick_broadcast_device)).evtdev;
        let flags = lock_broadcast();
        let mut ret = 0;
        let maskp = core::ptr::addr_of_mut!(tick_broadcast_mask);
        let onp = core::ptr::addr_of_mut!(tick_broadcast_on);

        if (*dev).features & CLOCK_EVT_FEAT_DUMMY != 0 {
            (*dev).event_handler = tick_handle_periodic as *const () as usize;
            tick_device_setup_broadcast_func_impl(dev);
            cpumask_set_cpu(cpu, maskp);
            if (*(&raw mut tick_broadcast_device)).mode == TICKDEV_MODE_PERIODIC {
                tick_broadcast_start_periodic_impl(bc);
            } else {
                /* tick_broadcast_setup_oneshot() is BUG() in this config. */
                core::arch::asm!("ud2", options(noreturn, nostack, att_syntax));
            }
            ret = 1;
        } else {
            if (*dev).features & CLOCK_EVT_FEAT_C3STOP == 0 {
                cpumask_clear_cpu(cpu, maskp);
            } else {
                tick_device_setup_broadcast_func_impl(dev);
            }

            if !cpumask_test_cpu(cpu, onp) {
                cpumask_clear_cpu(cpu, maskp);
            }

            if (*(&raw mut tick_broadcast_device)).mode == TICKDEV_MODE_PERIODIC {
                if cpumask_empty(maskp) && !bc.is_null() {
                    clockevents_shutdown(bc);
                }
                if !bc.is_null() && (*bc).features & CLOCK_EVT_FEAT_HRTIMER == 0 {
                    ret = cpumask_test_cpu(cpu, maskp) as c_int;
                }
            }
            /* ONESHOT and default both fall through with ret=0 because the
             * clear-oneshot helper is compiled out in this configuration. */
        }

        unlock_broadcast(flags);
        ret
    }
}

/// Receive a broadcast event on the current CPU.
///
/// # Safety
///
/// Upstream broadcast receiver contract.
#[no_mangle]
pub unsafe extern "C" fn tick_receive_broadcast() -> c_int {
    unsafe {
        let td = this_cpu_tick_device();
        let evt = (*td).evtdev;
        if evt.is_null() {
            return -ENODEV;
        }
        if (*evt).event_handler == 0 {
            return -EINVAL;
        }
        call_event_handler((*evt).event_handler, evt);
        0
    }
}

/// Broadcast one mask of CPUs and report whether the local CPU's handler
/// must be invoked after dropping the broadcast lock.
#[inline(always)]
unsafe fn tick_do_broadcast(mask: *mut c_ulong) -> bool {
    unsafe {
        let cpu = smp_processor_id();
        let mut local = false;

        if cpumask_test_cpu(cpu, mask) {
            let bc = (*(&raw mut tick_broadcast_device)).evtdev;
            cpumask_clear_cpu(cpu, mask);
            local = (*bc).features & CLOCK_EVT_FEAT_HRTIMER == 0;
        }

        /* The empty test and cpumask_first() read the same locked mask word in
         * the pristine object.  Keep them as one read; the broadcast callback
         * still receives the mask pointer itself. */
        let bits = mask_word(mask) & NR_CPUS_MASK;
        if bits != 0 {
            let first = bits.trailing_zeros() as c_int;
            let td = per_cpu_tick_device(first);
            let evt = (*td).evtdev;
            call_broadcast_handler((*evt).broadcast, mask as *const bindings::cpumask);
        }
        local
    }
}

/// Form the periodic broadcast mask and broadcast it.
#[inline(always)]
unsafe fn tick_do_periodic_broadcast() -> bool {
    unsafe {
        let online = core::ptr::read_volatile(core::ptr::addr_of!(bindings::__cpu_online_mask.bits[0]));
        let broadcast = mask_word(core::ptr::addr_of!(tick_broadcast_mask));
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!(tmpmask),
            (online & broadcast) & NR_CPUS_MASK,
        );
        tick_do_broadcast(core::ptr::addr_of_mut!(tmpmask))
    }
}

/// Periodic broadcast clock-event handler.
///
/// # Safety
///
/// Clock-event handler callback contract.
#[inline(never)]
unsafe extern "C" fn tick_handle_periodic_broadcast_impl(dev: *mut ClockEventDevice) {
    unsafe {
        let td = this_cpu_tick_device();
        _raw_spin_lock(broadcast_lock_ptr());

        let bc = (*(&raw mut tick_broadcast_device)).evtdev;
        (*bc).next_event_forced = 0;

        if (*bc).state_use_accessors == CLOCK_EVT_STATE_SHUTDOWN {
            _raw_spin_unlock(broadcast_lock_ptr());
            return;
        }

        let bc_local = tick_do_periodic_broadcast();

        if (*dev).state_use_accessors == CLOCK_EVT_STATE_ONESHOT {
            let next = (*dev).next_event.wrapping_add(TICK_NSEC);
            clockevents_program_event(dev, next, true);
        }
        _raw_spin_unlock(broadcast_lock_ptr());

        if bc_local {
            let evt = (*td).evtdev;
            call_event_handler((*evt).event_handler, evt);
        }
    }
}

core::arch::global_asm!(
    ".type tick_handle_periodic_broadcast,@function",
    ".set tick_handle_periodic_broadcast, {impl_}",
    impl_ = sym tick_handle_periodic_broadcast_impl,
);

/// Enable, disable, or force periodic broadcast mode for this CPU.
///
/// # Safety
///
/// Upstream broadcast-control contract.
#[no_mangle]
pub unsafe extern "C" fn tick_broadcast_control(mode: c_uint) {
    unsafe {
        let flags = lock_broadcast();
        let td = this_cpu_tick_device();
        let dev = (*td).evtdev;

        if dev.is_null()
            || (*dev).features & CLOCK_EVT_FEAT_C3STOP == 0
            || (*dev).features & CLOCK_EVT_FEAT_DUMMY != 0
        {
            unlock_broadcast(flags);
            return;
        }

        let cpu = smp_processor_id();
        let bc = (*(&raw mut tick_broadcast_device)).evtdev;
        let bc_stopped = cpumask_empty(core::ptr::addr_of!(tick_broadcast_mask));
        let maskp = core::ptr::addr_of_mut!(tick_broadcast_mask);
        let onp = core::ptr::addr_of_mut!(tick_broadcast_on);

        match mode {
            TICK_BROADCAST_FORCE | TICK_BROADCAST_ON => {
                if mode == TICK_BROADCAST_FORCE {
                    core::ptr::write_volatile(core::ptr::addr_of_mut!(tick_broadcast_forced), 1);
                }
                cpumask_set_cpu(cpu, onp);
                if !cpumask_test_and_set_cpu(cpu, maskp) {
                    if !bc.is_null()
                        && (*bc).features & CLOCK_EVT_FEAT_HRTIMER == 0
                        && (*(&raw mut tick_broadcast_device)).mode == TICKDEV_MODE_PERIODIC
                    {
                        clockevents_shutdown(dev);
                    }
                }
            }
            TICK_BROADCAST_OFF => {
                if core::ptr::read_volatile(core::ptr::addr_of!(tick_broadcast_forced)) == 0 {
                    cpumask_clear_cpu(cpu, onp);
                    if cpumask_test_and_clear_cpu(cpu, maskp)
                        && (*(&raw mut tick_broadcast_device)).mode == TICKDEV_MODE_PERIODIC
                    {
                        tick_setup_periodic(dev, 0);
                    }
                }
            }
            _ => {}
        }

        if !bc.is_null() {
            if cpumask_empty(maskp) {
                if !bc_stopped {
                    clockevents_shutdown(bc);
                }
            } else if bc_stopped {
                if (*(&raw mut tick_broadcast_device)).mode == TICKDEV_MODE_PERIODIC {
                    tick_broadcast_start_periodic_impl(bc);
                } else {
                    /* tick_broadcast_setup_oneshot() is BUG() here. */
                    core::arch::asm!("ud2", options(noreturn, nostack, att_syntax));
                }
            }
        }

        unlock_broadcast(flags);
    }
}

/// Select the periodic or broadcast periodic event handler.
///
/// # Safety
///
/// `dev` must be valid clock-event storage.
#[no_mangle]
pub unsafe extern "C" fn tick_set_periodic_handler(dev: *mut ClockEventDevice, broadcast: c_int) {
    unsafe {
        if broadcast == 0 {
            (*dev).event_handler = tick_handle_periodic as *const () as usize;
        } else {
            (*dev).event_handler = tick_handle_periodic_broadcast_impl as *const () as usize;
        }
    }
}

/// Remove a CPU from broadcasting during hotplug.
///
/// # Safety
///
/// Upstream CPU-hotplug callback contract.
#[no_mangle]
pub unsafe extern "C" fn tick_broadcast_offline(cpu: c_uint) {
    unsafe {
        let cpu = cpu as c_int;
        _raw_spin_lock(broadcast_lock_ptr());
        cpumask_clear_cpu(cpu, core::ptr::addr_of_mut!(tick_broadcast_mask));
        cpumask_clear_cpu(cpu, core::ptr::addr_of_mut!(tick_broadcast_on));

        /* tick_broadcast_oneshot_offline() is compiled out. */
        let bc = (*(&raw mut tick_broadcast_device)).evtdev;
        if (*(&raw mut tick_broadcast_device)).mode == TICKDEV_MODE_PERIODIC
            && !bc.is_null()
            && cpumask_empty(core::ptr::addr_of!(tick_broadcast_mask))
        {
            clockevents_shutdown(bc);
        }
        _raw_spin_unlock(broadcast_lock_ptr());
    }
}

/// Shut down the broadcast device for suspend.
///
/// # Safety
///
/// Upstream suspend contract.
#[no_mangle]
pub unsafe extern "C" fn tick_suspend_broadcast() {
    unsafe {
        let flags = lock_broadcast();
        let bc = (*(&raw mut tick_broadcast_device)).evtdev;
        if !bc.is_null() {
            clockevents_shutdown(bc);
        }
        unlock_broadcast(flags);
    }
}

/// Check whether the resuming CPU still receives periodic broadcast ticks.
///
/// # Safety
///
/// Upstream resume contract.
#[no_mangle]
pub unsafe extern "C" fn tick_resume_check_broadcast() -> bool {
    unsafe {
        if (*(&raw mut tick_broadcast_device)).mode == TICKDEV_MODE_ONESHOT {
            false
        } else {
            cpumask_test_cpu(
                smp_processor_id(),
                core::ptr::addr_of!(tick_broadcast_mask) as *const c_ulong,
            )
        }
    }
}

/// Resume the broadcast device and restart periodic broadcast if needed.
///
/// # Safety
///
/// Upstream resume contract.
#[no_mangle]
pub unsafe extern "C" fn tick_resume_broadcast() {
    unsafe {
        let flags = lock_broadcast();
        let bc = (*(&raw mut tick_broadcast_device)).evtdev;

        if !bc.is_null() {
            clockevents_tick_resume(bc);
            if (*(&raw mut tick_broadcast_device)).mode == TICKDEV_MODE_PERIODIC
                && !cpumask_empty(core::ptr::addr_of!(tick_broadcast_mask))
            {
                tick_broadcast_start_periodic_impl(bc);
            }
            /* ONESHOT calls a compiled-out empty resume helper. */
        }
        unlock_broadcast(flags);
    }
}

/// Non-oneshot fallback: deep idle is busy when no usable non-hrtimer
/// broadcast device exists.
///
/// # Safety
///
/// Upstream broadcast oneshot-control fallback ABI.
#[no_mangle]
pub unsafe extern "C" fn __tick_broadcast_oneshot_control(_state: c_uint) -> c_int {
    unsafe {
        let bc = core::ptr::read_volatile(core::ptr::addr_of!((*(&raw mut tick_broadcast_device)).evtdev));
        if bc.is_null() || (*bc).features & CLOCK_EVT_FEAT_HRTIMER != 0 {
            -EBUSY
        } else {
            0
        }
    }
}

/// Return the broadcast tick-device object.
///
/// # Safety
///
/// Debug/introspection helper with upstream ABI.
#[no_mangle]
pub unsafe extern "C" fn tick_get_broadcast_device() -> *mut TickDevice {
    core::ptr::addr_of_mut!(tick_broadcast_device)
}

/// Return the periodic broadcast cpumask.
///
/// # Safety
///
/// Debug/introspection helper with upstream ABI.
#[no_mangle]
pub unsafe extern "C" fn tick_get_broadcast_mask() -> *mut bindings::cpumask {
    core::ptr::addr_of_mut!(tick_broadcast_mask) as *mut bindings::cpumask
}

/// No per-cpu oneshot wakeup device exists without CONFIG_TICK_ONESHOT.
///
/// # Safety
///
/// Debug/introspection helper with upstream ABI.
#[no_mangle]
pub unsafe extern "C" fn tick_get_wakeup_device(_cpu: c_int) -> *const ClockEventDevice {
    core::ptr::null()
}

/// Initialize the statically allocated small cpumask variables.
///
/// # Safety
///
/// Kernel init calling contract.
#[link_section = ".init.text"]
#[no_mangle]
pub unsafe extern "C" fn tick_broadcast_init() {
    unsafe {
        core::ptr::write_volatile(core::ptr::addr_of_mut!(tick_broadcast_mask), 0);
        core::ptr::write_volatile(core::ptr::addr_of_mut!(tick_broadcast_on), 0);
        core::ptr::write_volatile(core::ptr::addr_of_mut!(tmpmask), 0);
    }
}

// Sole GPL export, in exact upstream object form.
core::arch::global_asm!(
    r#"
    .section ".export_symbol", "a"
__export_symbol_tick_broadcast_control:
    .asciz "GPL"
    .ascii "\0"
    .balign 8
    .quad tick_broadcast_control
    .previous

    .section ".discard.addressable", "aw"
    .balign 8
    .type __UNIQUE_ID_addressable_tick_broadcast_control_238,@object
__UNIQUE_ID_addressable_tick_broadcast_control_238:
    .quad tick_broadcast_control
    .size __UNIQUE_ID_addressable_tick_broadcast_control_238,8
    .previous
"#,
    options(att_syntax)
);
