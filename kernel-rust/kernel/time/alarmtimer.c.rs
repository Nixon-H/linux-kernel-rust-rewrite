// SPDX-License-Identifier: GPL-2.0
//! Object-verified transcription of Linux 7.3.7 `kernel/time/alarmtimer.c`.
//!
//! Configuration: x86-64 SMP, `CONFIG_POSIX_TIMERS=n`, `CONFIG_RTC_CLASS=n`,
//! `CONFIG_PM=n`, `CONFIG_TIME_NS=n`, and no trace-event machinery.  The RTC,
//! freezer, POSIX-clock, suspend/resume work, and time-namespace adjustment
//! bodies therefore evaporate.  The tracepoint time arguments are still
//! evaluated in the pristine object; those calls to the alarm-base clock are
//! deliberately preserved.  Static driver/PM objects, the device initcall,
//! exports, and reverse `.discard.addressable` records are emitted explicitly
//! because they are object-layout ABI.

#![allow(dead_code)]
#![allow(missing_docs)]
#![allow(static_mut_refs)]

use kernel::bindings;
use kernel::ffi::{c_int, c_uint, c_void};

const ALARM_REALTIME: c_uint = 0;
const ALARM_BOOTTIME: c_uint = 1;
const ALARM_NUMTYPE: usize = 2;
const ALARMTIMER_STATE_INACTIVE: c_int = 0;
const ALARMTIMER_STATE_ENQUEUED: c_int = 1;
const CLOCK_REALTIME: c_int = 0;
const CLOCK_BOOTTIME: c_int = 7;

/// Exact layout of the file-private `struct alarm_base` in this build.
#[repr(C)]
struct AlarmBase {
    lock: bindings::spinlock_t,
    timerqueue: bindings::timerqueue_head,
    get_ktime: Option<unsafe extern "C" fn() -> i64>,
    get_timespec: Option<unsafe extern "C" fn(*mut bindings::timespec64)>,
    base_clockid: c_int,
    __pad: c_int,
}

const _: () = assert!(core::mem::size_of::<bindings::spinlock_t>() == 4);
const _: () = assert!(core::mem::size_of::<bindings::timerqueue_head>() == 16);
const _: () = assert!(core::mem::offset_of!(AlarmBase, timerqueue) == 0x08);
const _: () = assert!(core::mem::offset_of!(AlarmBase, get_ktime) == 0x18);
const _: () = assert!(core::mem::offset_of!(AlarmBase, get_timespec) == 0x20);
const _: () = assert!(core::mem::offset_of!(AlarmBase, base_clockid) == 0x28);
const _: () = assert!(core::mem::size_of::<AlarmBase>() == 0x30);
const _: () = assert!(core::mem::offset_of!(bindings::alarm, node.expires) == 0x18);
const _: () = assert!(core::mem::offset_of!(bindings::alarm, timer) == 0x20);
const _: () = assert!(core::mem::offset_of!(bindings::alarm, function) == 0x70);
const _: () = assert!(core::mem::offset_of!(bindings::alarm, type_) == 0x78);
const _: () = assert!(core::mem::offset_of!(bindings::alarm, state) == 0x7c);

unsafe extern "C" {
    static mut alarm_bases: [AlarmBase; ALARM_NUMTYPE];
    static alarmtimer_driver: u8;
    static alarmtimer_name_string: u8;

    fn hrtimer_setup(
        timer: *mut bindings::hrtimer,
        function: Option<unsafe extern "C" fn(*mut bindings::hrtimer) -> bindings::hrtimer_restart>,
        clock_id: c_int,
        mode: c_int,
    );
    fn hrtimer_start_range_ns_user(
        timer: *mut bindings::hrtimer,
        tim: i64,
        range_ns: u64,
        mode: c_int,
    ) -> bool;
    fn hrtimer_try_to_cancel(timer: *mut bindings::hrtimer) -> c_int;
    fn ktime_add_safe(lhs: i64, rhs: i64) -> i64;
    fn ktime_get_real_ts64(ts: *mut bindings::timespec64);
    fn ktime_get_with_offset(offs: c_int) -> i64;
    fn ns_to_timespec64(nsec: i64) -> bindings::timespec64;
    fn __platform_driver_register(
        driver: *mut c_void,
        owner: *mut c_void,
        mod_name: *const kernel::ffi::c_char,
    ) -> c_int;
    fn _raw_spin_lock_irqsave(lock: *mut bindings::spinlock_t) -> u64;
    fn _raw_spin_unlock_irqrestore(lock: *mut bindings::spinlock_t, flags: u64);
    fn timerqueue_add(head: *mut bindings::timerqueue_head, node: *mut bindings::timerqueue_node);
    fn timerqueue_del(head: *mut bindings::timerqueue_head, node: *mut bindings::timerqueue_node);
}

core::arch::global_asm!(
    r#"
    /* Two 0x30-byte alarm bases, in the pristine object's 32-byte-aligned BSS. */
    .section .bss, "aw", @nobits
    .balign 32
    .type alarm_bases, @object
alarm_bases:
    .zero 0x60
    .size alarm_bases, 0x60

    /* platform_driver: driver.name at +0x28, driver.pm at +0xa0, size 0xd0. */
    .section .data, "aw"
    .balign 32
    .type alarmtimer_driver, @object
alarmtimer_driver:
    .zero 0x28
    .quad alarmtimer_name_string
    .zero 0x70
    .quad alarmtimer_pm_ops
    .zero 0x28
    .size alarmtimer_driver, 0xd0

    /* struct dev_pm_ops: suspend at +0x10, resume at +0x18, size 0xb8. */
    .section .rodata, "a"
    .balign 32
    .type alarmtimer_pm_ops, @object
alarmtimer_pm_ops:
    .zero 0x10
    .quad alarmtimer_suspend
    .quad alarmtimer_resume
    .zero 0x98
    .size alarmtimer_pm_ops, 0xb8

    .section .rodata.str1.1, "aMS", @progbits, 1
alarmtimer_name_string:
    .asciz "alarmtimer"
"#
);

#[inline(always)]
unsafe fn alarm_base(alarm_type: c_uint) -> *mut AlarmBase {
    let base = core::ptr::addr_of_mut!(alarm_bases) as *mut u8;
    let off = (alarm_type as usize).wrapping_mul(core::mem::size_of::<AlarmBase>());
    base.wrapping_add(off) as *mut AlarmBase
}

/// x86-64 signed hardware division, including #DE rather than Rust panic
/// machinery for a zero or overflowing divisor.
#[inline(always)]
unsafe fn idiv64(numer: i64, denom: i64) -> i64 {
    let quotient: i64;
    let remainder: i64;
    // SAFETY: exactly the x86-64 `cqo; idivq` composition used by the C
    // object.  Fault behavior for invalid divisors is intentionally hardware
    // behavior, not a Rust checked-divide branch.
    unsafe {
        core::arch::asm!(
            "cqo",
            "idivq {den}",
            den = in(reg) denom,
            inout("rax") numer => quotient,
            out("rdx") remainder,
            options(nostack, att_syntax),
        );
    }
    let _ = remainder;
    quotient
}

#[inline(always)]
unsafe fn cpu_relax() {
    // SAFETY: x86 pause is the upstream hrtimer wait composition when the
    // non-RT cancel-wait helper is inlined.
    unsafe {
        core::arch::asm!("pause", options(nostack, att_syntax));
    }
}

/// Remove an alarm from its base queue if it is enqueued.
///
/// # Safety
///
/// Caller must hold the containing base lock, exactly as upstream.
#[inline(never)]
unsafe fn alarmtimer_dequeue_impl(base: *mut AlarmBase, alarm: *mut bindings::alarm) {
    unsafe {
        if (*alarm).state & ALARMTIMER_STATE_ENQUEUED == 0 {
            return;
        }
        timerqueue_del(
            core::ptr::addr_of_mut!((*base).timerqueue),
            core::ptr::addr_of_mut!((*alarm).node),
        );
        (*alarm).state &= !ALARMTIMER_STATE_ENQUEUED;
    }
}

core::arch::global_asm!(
    ".type alarmtimer_dequeue,@function",
    ".set alarmtimer_dequeue, {alarmtimer_dequeue_impl}",
    alarmtimer_dequeue_impl = sym alarmtimer_dequeue_impl,
);

/// `alarmtimer_fired` — dequeue and invoke an expired alarm callback.
///
/// # Safety
///
/// This is the upstream hrtimer callback contract.
#[inline(never)]
unsafe extern "C" fn alarmtimer_fired_impl(timer: *mut bindings::hrtimer) -> bindings::hrtimer_restart {
    unsafe {
        let alarm = (timer as *mut u8).wrapping_sub(0x20) as *mut bindings::alarm;
        let alarm_type = (*alarm).type_;
        let base = alarm_base(alarm_type);

        let flags = _raw_spin_lock_irqsave(core::ptr::addr_of_mut!((*base).lock));
        alarmtimer_dequeue_impl(base, alarm);
        _raw_spin_unlock_irqrestore(core::ptr::addr_of_mut!((*base).lock), flags);

        if let Some(function) = (*alarm).function {
            let now = ((*base).get_ktime.unwrap_unchecked())();
            function(alarm, now);
        }

        /* CONFIG_TRACEPOINTS leaves no trace call in this object, but the
         * pristine compiler still evaluates the tracepoint's time argument. */
        let _ = ((*base).get_ktime.unwrap_unchecked())();
        bindings::hrtimer_restart::HRTIMER_NORESTART
    }
}

core::arch::global_asm!(
    ".type alarmtimer_fired,@function",
    ".set alarmtimer_fired, {alarmtimer_fired_impl}",
    alarmtimer_fired_impl = sym alarmtimer_fired_impl,
);

/// Return the remaining time until `alarm` expires.
///
/// # Safety
///
/// `alarm` must be a valid initialized alarm, as upstream requires.
#[no_mangle]
pub unsafe extern "C" fn alarm_expires_remaining(alarm: *const bindings::alarm) -> i64 {
    unsafe {
        let base = alarm_base((*alarm).type_);
        let now = ((*base).get_ktime.unwrap_unchecked())();
        (*alarm).node.expires.wrapping_sub(now)
    }
}

/// Placeholder PM suspend callback compiled in even with CONFIG_PM=n.
///
/// # Safety
///
/// Device PM callback contract; unused in this configuration.
#[inline(never)]
unsafe extern "C" fn alarmtimer_suspend_impl(_dev: *mut c_void) -> c_int {
    // Keep the two no-op PM callbacks as distinct object functions, as in the
    // pristine C object; the empty asm string has no machine-code cost.
    unsafe {
        core::arch::asm!("/* alarmtimer suspend identity */", options(nostack, nomem, att_syntax));
    }
    0
}

core::arch::global_asm!(
    ".type alarmtimer_suspend,@function",
    ".set alarmtimer_suspend, {alarmtimer_suspend_impl}",
    alarmtimer_suspend_impl = sym alarmtimer_suspend_impl,
);

/// Placeholder PM resume callback compiled in even with CONFIG_PM=n.
///
/// # Safety
///
/// Device PM callback contract; unused in this configuration.
#[inline(never)]
unsafe extern "C" fn alarmtimer_resume_impl(_dev: *mut c_void) -> c_int {
    // Distinct empty-asm identity prevents LLVM identical-function folding;
    // it still emits no instructions.
    unsafe {
        core::arch::asm!("/* alarmtimer resume identity */", options(nostack, nomem, att_syntax));
    }
    0
}

core::arch::global_asm!(
    ".type alarmtimer_resume,@function",
    ".set alarmtimer_resume, {alarmtimer_resume_impl}",
    alarmtimer_resume_impl = sym alarmtimer_resume_impl,
);

/// Initialize `alarm` as an inactive timerqueue node.
#[inline(always)]
unsafe fn __alarm_init(
    alarm: *mut bindings::alarm,
    alarm_type: c_uint,
    function: Option<unsafe extern "C" fn(*mut bindings::alarm, i64)>,
) {
    unsafe {
        /* timerqueue_init(): RB_CLEAR_NODE stores the node's own address in
         * __rb_parent_color and deliberately leaves left/right uninitialized. */
        let node = core::ptr::addr_of_mut!((*alarm).node);
        (node as *mut u64).write_volatile(node as u64);
        (*alarm).function = function;
        (*alarm).type_ = alarm_type;
        (*alarm).state = ALARMTIMER_STATE_INACTIVE;
    }
}

/// Initialize an alarm timer.
///
/// # Safety
///
/// `alarm` must reference writable alarm storage with the upstream lifetime.
#[no_mangle]
pub unsafe extern "C" fn alarm_init(
    alarm: *mut bindings::alarm,
    alarm_type: c_uint,
    function: Option<unsafe extern "C" fn(*mut bindings::alarm, i64)>,
) {
    unsafe {
        let base = alarm_base(alarm_type);
        hrtimer_setup(
            core::ptr::addr_of_mut!((*alarm).timer),
            Some(alarmtimer_fired_impl),
            (*base).base_clockid,
            0,
        );
        __alarm_init(alarm, alarm_type, function);
    }
}

/// Forward an alarm expiry by `interval`, preserving upstream overflow and
/// hardware division behavior.
///
/// # Safety
///
/// `alarm` must be valid initialized alarm storage.
#[no_mangle]
pub unsafe extern "C" fn alarm_forward(alarm: *mut bindings::alarm, now: i64, interval: i64) -> u64 {
    unsafe {
        let mut overrun = 1u64;
        let expires = (*alarm).node.expires;
        let delta = now.wrapping_sub(expires);

        if delta < 0 {
            return 0;
        }

        if delta >= interval {
            let incr = interval;
            overrun = idiv64(delta, incr) as u64;

            let advanced = expires.wrapping_add(incr.wrapping_mul(overrun as i64));
            (*alarm).node.expires = advanced;

            if advanced > now {
                return overrun;
            }
            overrun = overrun.wrapping_add(1);
        }

        (*alarm).node.expires = ktime_add_safe((*alarm).node.expires, interval);
        overrun
    }
}

/// Forward an alarm against its base clock.
///
/// # Safety
///
/// `alarm` must be valid initialized alarm storage.
#[no_mangle]
pub unsafe extern "C" fn alarm_forward_now(alarm: *mut bindings::alarm, interval: i64) -> u64 {
    unsafe {
        let base = alarm_base((*alarm).type_);
        let now = ((*base).get_ktime.unwrap_unchecked())();
        alarm_forward(alarm, now, interval)
    }
}

/// `ktime_get_boottime` base-clock callback.
///
/// # Safety
///
/// Alarm-base callback contract.
#[inline(never)]
unsafe extern "C" fn ktime_get_boottime_impl() -> i64 {
    unsafe { ktime_get_with_offset(1) }
}

core::arch::global_asm!(
    ".type ktime_get_boottime,@function",
    ".set ktime_get_boottime, {ktime_get_boottime_impl}",
    ktime_get_boottime_impl = sym ktime_get_boottime_impl,
);

/// Namespace-free boottime timespec callback.  `timens_add_boottime()` is
/// empty because CONFIG_TIME_NS is unset.
///
/// # Safety
///
/// Alarm-base timespec callback contract.
#[inline(never)]
unsafe extern "C" fn get_boottime_timespec_impl(tp: *mut bindings::timespec64) {
    unsafe {
        let kt = ktime_get_boottime_impl();
        let ts = ns_to_timespec64(kt);
        (*tp).tv_sec = ts.tv_sec;
        (*tp).tv_nsec = ts.tv_nsec;
    }
}

core::arch::global_asm!(
    ".type get_boottime_timespec,@function",
    ".set get_boottime_timespec, {get_boottime_timespec_impl}",
    get_boottime_timespec_impl = sym get_boottime_timespec_impl,
);

/// `ktime_get_real` base-clock callback.
///
/// # Safety
///
/// Alarm-base callback contract.
#[inline(never)]
unsafe extern "C" fn ktime_get_real_impl() -> i64 {
    unsafe { ktime_get_with_offset(0) }
}

core::arch::global_asm!(
    ".type ktime_get_real,@function",
    ".set ktime_get_real, {ktime_get_real_impl}",
    ktime_get_real_impl = sym ktime_get_real_impl,
);

/// Start an alarm timer.
///
/// # Safety
///
/// `alarm` must be valid initialized alarm storage.  The base serialization
/// and hrtimer calling contract are exactly upstream's.
#[no_mangle]
pub unsafe extern "C" fn alarm_start_timer(
    alarm: *mut bindings::alarm,
    mut expires: i64,
    relative: bool,
) -> bool {
    unsafe {
        let base = alarm_base((*alarm).type_);

        if relative {
            let now = ((*base).get_ktime.unwrap_unchecked())();
            expires = ktime_add_safe(expires, now);
        }

        /* Tracepoint argument evaluation retained from the pristine object. */
        let _ = ((*base).get_ktime.unwrap_unchecked())();

        let flags = _raw_spin_lock_irqsave(core::ptr::addr_of_mut!((*base).lock));
        (*alarm).node.expires = expires;

        if (*alarm).state & ALARMTIMER_STATE_ENQUEUED != 0 {
            timerqueue_del(
                core::ptr::addr_of_mut!((*base).timerqueue),
                core::ptr::addr_of_mut!((*alarm).node),
            );
        }
        timerqueue_add(
            core::ptr::addr_of_mut!((*base).timerqueue),
            core::ptr::addr_of_mut!((*alarm).node),
        );
        (*alarm).state |= ALARMTIMER_STATE_ENQUEUED;

        let queued = hrtimer_start_range_ns_user(
            core::ptr::addr_of_mut!((*alarm).timer),
            expires,
            0,
            0,
        );
        if !queued {
            alarmtimer_dequeue_impl(base, alarm);
        }
        _raw_spin_unlock_irqrestore(core::ptr::addr_of_mut!((*base).lock), flags);
        queued
    }
}

/// Try to cancel an alarm timer.
///
/// # Safety
///
/// `alarm` must be valid initialized alarm storage.
#[no_mangle]
pub unsafe extern "C" fn alarm_try_to_cancel(alarm: *mut bindings::alarm) -> c_int {
    unsafe {
        let base = alarm_base((*alarm).type_);
        let flags = _raw_spin_lock_irqsave(core::ptr::addr_of_mut!((*base).lock));
        let ret = hrtimer_try_to_cancel(core::ptr::addr_of_mut!((*alarm).timer));
        if ret >= 0 {
            alarmtimer_dequeue_impl(base, alarm);
        }
        _raw_spin_unlock_irqrestore(core::ptr::addr_of_mut!((*base).lock), flags);

        /* Tracepoint argument evaluation retained from the pristine object. */
        let _ = ((*base).get_ktime.unwrap_unchecked())();
        ret
    }
}

/// Cancel an alarm, spinning while its callback is active.
///
/// # Safety
///
/// `alarm` must be valid initialized alarm storage.
#[no_mangle]
pub unsafe extern "C" fn alarm_cancel(alarm: *mut bindings::alarm) -> c_int {
    loop {
        let ret = unsafe { alarm_try_to_cancel(alarm) };
        if ret >= 0 {
            return ret;
        }
        // hrtimer_cancel_wait_running() is a cpu_relax() in this non-RT build.
        unsafe { cpu_relax() };
    }
}

/// Initialize alarm bases and register the platform driver.
///
/// # Safety
///
/// Kernel device-initcall calling contract.
#[link_section = ".init.text"]
#[inline(never)]
unsafe extern "C" fn alarmtimer_init_impl() -> c_int {
    unsafe {
        let bases = core::ptr::addr_of_mut!(alarm_bases) as *mut u8;

        /* timerqueue_init_head() plus spin_lock_init() for both bases.  The
         * field stores are intentionally direct: no locking or memory allocation
         * exists in this configuration's init path. */
        for i in 0..ALARM_NUMTYPE {
            let base = bases.wrapping_add(i.wrapping_mul(0x30)) as *mut AlarmBase;
            let tq = core::ptr::addr_of_mut!((*base).timerqueue);
            (tq as *mut u64).write_volatile(0);
            (tq as *mut u8).wrapping_add(8).cast::<u64>().write_volatile(0);
            (core::ptr::addr_of_mut!((*base).lock) as *mut u32).write_volatile(0);
        }

        let realtime = alarm_base(ALARM_REALTIME);
        (*realtime).base_clockid = CLOCK_REALTIME;
        (*realtime).get_ktime = Some(ktime_get_real_impl);
        (*realtime).get_timespec = Some(ktime_get_real_ts64);

        let boottime = alarm_base(ALARM_BOOTTIME);
        (*boottime).base_clockid = CLOCK_BOOTTIME;
        (*boottime).get_ktime = Some(ktime_get_boottime_impl);
        (*boottime).get_timespec = Some(get_boottime_timespec_impl);

        /* alarmtimer_rtc_interface_setup() is the compiled-out zero-returning
         * stub because CONFIG_RTC_CLASS is unset, so failure cannot reach the
         * removal path.  THIS_MODULE is null for built-in code; KBUILD_MODNAME
         * is the same "alarmtimer" string used in the driver object. */
        __platform_driver_register(
            core::ptr::addr_of!(alarmtimer_driver) as *mut c_void,
            core::ptr::null_mut(),
            core::ptr::addr_of!(alarmtimer_name_string).cast::<kernel::ffi::c_char>(),
        )
    }
}

core::arch::global_asm!(
    ".type alarmtimer_init,@function",
    ".set alarmtimer_init, {alarmtimer_init_impl}",
    alarmtimer_init_impl = sym alarmtimer_init_impl,
);

// device_initcall(alarmtimer_init): level-6 PREL32 record in exact upstream form.
core::arch::global_asm!(
    ".section \".initcall6.init\", \"a\"",
    "__initcall__kmod_alarmtimer__347_885_alarmtimer_init6:",
    ".long alarmtimer_init - .",
    ".previous",
);

// GPL exports in exact source order.
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_alarm_expires_remaining:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad alarm_expires_remaining",
    "__export_symbol_alarm_init:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad alarm_init",
    "__export_symbol_alarm_start_timer:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad alarm_start_timer",
    "__export_symbol_alarm_try_to_cancel:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad alarm_try_to_cancel",
    "__export_symbol_alarm_cancel:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad alarm_cancel",
    "__export_symbol_alarm_forward:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad alarm_forward",
    "__export_symbol_alarm_forward_now:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad alarm_forward_now",
    ".previous",
);

// __ADDRESSABLE records: init first, then exact reverse export order.
core::arch::global_asm!(
    ".section \".discard.addressable\", \"aw\"",
    ".balign 8",
    ".type __UNIQUE_ID_addressable_alarmtimer_init_348,@object",
    "__UNIQUE_ID_addressable_alarmtimer_init_348:",
    ".quad alarmtimer_init",
    ".size __UNIQUE_ID_addressable_alarmtimer_init_348,8",
    ".type __UNIQUE_ID_addressable_alarm_forward_now_346,@object",
    "__UNIQUE_ID_addressable_alarm_forward_now_346:",
    ".quad alarm_forward_now",
    ".size __UNIQUE_ID_addressable_alarm_forward_now_346,8",
    ".type __UNIQUE_ID_addressable_alarm_forward_345,@object",
    "__UNIQUE_ID_addressable_alarm_forward_345:",
    ".quad alarm_forward",
    ".size __UNIQUE_ID_addressable_alarm_forward_345,8",
    ".type __UNIQUE_ID_addressable_alarm_cancel_344,@object",
    "__UNIQUE_ID_addressable_alarm_cancel_344:",
    ".quad alarm_cancel",
    ".size __UNIQUE_ID_addressable_alarm_cancel_344,8",
    ".type __UNIQUE_ID_addressable_alarm_try_to_cancel_343,@object",
    "__UNIQUE_ID_addressable_alarm_try_to_cancel_343:",
    ".quad alarm_try_to_cancel",
    ".size __UNIQUE_ID_addressable_alarm_try_to_cancel_343,8",
    ".type __UNIQUE_ID_addressable_alarm_start_timer_340,@object",
    "__UNIQUE_ID_addressable_alarm_start_timer_340:",
    ".quad alarm_start_timer",
    ".size __UNIQUE_ID_addressable_alarm_start_timer_340,8",
    ".type __UNIQUE_ID_addressable_alarm_init_337,@object",
    "__UNIQUE_ID_addressable_alarm_init_337:",
    ".quad alarm_init",
    ".size __UNIQUE_ID_addressable_alarm_init_337,8",
    ".type __UNIQUE_ID_addressable_alarm_expires_remaining_336,@object",
    "__UNIQUE_ID_addressable_alarm_expires_remaining_336:",
    ".quad alarm_expires_remaining",
    ".size __UNIQUE_ID_addressable_alarm_expires_remaining_336,8",
    ".previous",
);
