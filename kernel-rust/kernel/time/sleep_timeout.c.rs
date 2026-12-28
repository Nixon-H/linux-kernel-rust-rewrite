// SPDX-License-Identifier: GPL-2.0
//! Object-verified transcription of Linux 7.3.7 `kernel/time/sleep_timeout.c`.
//!
//! Configuration: x86-64, SMP, `CONFIG_DEBUG_OBJECTS_TIMERS=n`,
//! `CONFIG_LOCKDEP=n`, HZ=250.  On-stack timer/hrtimer destruction is therefore
//! compiled away; `timer_setup_on_stack` lowers directly to `timer_init_key`.
//! Export license bytes are object-verified: the three schedule_hrtimeout*
//! entries are GPL-only, all others in this file are plain exports.

#![allow(missing_docs)]

use kernel::bindings;
use kernel::ffi::{c_char, c_int, c_long, c_uint, c_ulong};

const EINTR: c_int = 4;
const CLOCK_MONOTONIC: bindings::clockid_t = 1;
const TASK_RUNNING: c_uint = 0;
const TASK_INTERRUPTIBLE: c_uint = 1;
const TASK_UNINTERRUPTIBLE: c_uint = 2;
const TASK_KILLABLE: c_uint = 0x102;
const TASK_IDLE: c_uint = 0x402;
const TIF_SIGPENDING: usize = 1 << 1;
const TIF_NOTIFY_SIGNAL: usize = 1 << 2;
const PF_NO_NOTIFY_SIGNAL: c_uint = 0x0080_0000;
const NSEC_PER_USEC: u64 = 1000;
const MAX_SCHEDULE_TIMEOUT: c_long = c_long::MAX;

unsafe extern "C" {
    #[link_name = "__func__.0"]
    static schedule_timeout_name: c_char;
    static wrong_timeout_fmt: c_char;
}

core::arch::global_asm!(
    r#"
    .section .rodata, "a"
    .balign 16
__func__.0:
schedule_timeout_name:
    .asciz "schedule_timeout"

    .section .rodata.str1.1, "aMS", @progbits, 1
wrong_timeout_fmt:
    .asciz "\0013%s: wrong timeout value %lx\n"
"#,
    options(att_syntax)
);

/// Read the current task through the x86 `%gs`-based const per-cpu alias.
#[inline(always)]
unsafe fn get_current() -> *mut bindings::task_struct {
    let out: u64;
    // SAFETY: exact x86 non-volatile per-cpu current-task read composition;
    // it only reads the current CPU's current-task pointer.
    unsafe {
        core::arch::asm!(
            "movq %gs:const_current_task(%rip), {out}",
            out = out(reg) out,
            options(nostack, att_syntax),
        );
    }
    out as *mut bindings::task_struct
}

#[inline(always)]
unsafe fn write_current_state(state: c_uint) {
    unsafe {
        let current = get_current();
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*current).__state), state);
    }
}

#[inline(always)]
unsafe fn signal_pending(task: *mut bindings::task_struct) -> bool {
    unsafe {
        /* Upstream performs an independent thread-info read for each flag
         * test.  Keep them separate: these bits can be changed asynchronously
         * by signal and job-control paths. */
        let tif_notify = core::ptr::read_volatile(core::ptr::addr_of!((*task).thread_info.flags));
        if tif_notify & TIF_NOTIFY_SIGNAL != 0 {
            let task_flags = core::ptr::read_volatile(core::ptr::addr_of!((*task).flags));
            if task_flags & PF_NO_NOTIFY_SIGNAL == 0 {
                return true;
            }
        }
        let tif_sigpending = core::ptr::read_volatile(core::ptr::addr_of!((*task).thread_info.flags));
        tif_sigpending & TIF_SIGPENDING != 0
    }
}

/// Timeout callback payload exactly matching the C file's local struct.
#[repr(C)]
struct ProcessTimer {
    timer: bindings::timer_list,
    task: *mut bindings::task_struct,
}

const _: () = assert!(core::mem::offset_of!(ProcessTimer, task) == 0x28);

/// `process_timeout` — wake the task whose timer object is embedded here.
///
/// # Safety
///
/// `timer` must be the embedded timer member of a live `ProcessTimer`, as
/// guaranteed by the timer core callback contract.
#[inline(never)]
#[no_mangle]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn process_timeout(timer: *mut bindings::timer_list) {
    unsafe {
        let timeout = timer.cast::<ProcessTimer>();
        bindings::wake_up_process((*timeout).task);
    }
}

/// `schedule_timeout` — exact jiffy sleep implementation.
///
/// # Safety
///
/// This is a schedulable kernel entry point with the upstream task-state
/// contract; it must not be called in a context where sleeping is invalid.
#[no_mangle]
#[link_section = ".sched.text"]
#[inline(never)]
pub unsafe extern "C" fn schedule_timeout(timeout: c_long) -> c_long {
    unsafe {
        let mut timeout = timeout;
        if timeout == MAX_SCHEDULE_TIMEOUT {
            bindings::schedule();
            return if timeout < 0 { 0 } else { timeout };
        }
        if timeout < 0 {
            bindings::_printk(
                core::ptr::addr_of!(wrong_timeout_fmt),
                core::ptr::addr_of!(schedule_timeout_name),
                timeout as c_ulong,
            );
            bindings::dump_stack();
            write_current_state(TASK_RUNNING);
            return if timeout < 0 { 0 } else { timeout };
        }

        let expire = (timeout as c_ulong).wrapping_add(bindings::jiffies);
        /* The C object uses uninitialized stack storage here; timer_init_key
         * and the task store initialize every field consumed by the timer core.
         * MaybeUninit therefore preserves both the upstream object shape and
         * the absence of unnecessary zeroing. */
        let mut timer = core::mem::MaybeUninit::<ProcessTimer>::uninit();
        let timerp = timer.as_mut_ptr();
        core::ptr::addr_of_mut!((*timerp).task).write(get_current());
        bindings::timer_init_key(
            core::ptr::addr_of_mut!((*timerp).timer),
            Some(process_timeout),
            0,
            core::ptr::null(),
            core::ptr::null_mut(),
        );
        core::ptr::addr_of_mut!((*timerp).timer.expires).write(expire);
        bindings::add_timer(core::ptr::addr_of_mut!((*timerp).timer));
        bindings::schedule();
        bindings::timer_delete_sync(core::ptr::addr_of_mut!((*timerp).timer));

        /* timer_destroy_on_stack() is compiled out in this configuration. */
        timeout = expire.wrapping_sub(bindings::jiffies) as c_long;
        if timeout < 0 { 0 } else { timeout }
    }
}

/// `schedule_timeout_interruptible` — exact state-setting wrapper.
///
/// # Safety
///
/// Same sleeping-context contract as `schedule_timeout`.
#[no_mangle]
#[link_section = ".sched.text"]
#[inline(never)]
pub unsafe extern "C" fn schedule_timeout_interruptible(timeout: c_long) -> c_long {
    unsafe {
        write_current_state(TASK_INTERRUPTIBLE);
        schedule_timeout(timeout)
    }
}

/// `schedule_timeout_killable` — exact state-setting wrapper.
///
/// # Safety
///
/// Same sleeping-context contract as `schedule_timeout`.
#[no_mangle]
#[link_section = ".sched.text"]
#[inline(never)]
pub unsafe extern "C" fn schedule_timeout_killable(timeout: c_long) -> c_long {
    unsafe {
        write_current_state(TASK_KILLABLE);
        schedule_timeout(timeout)
    }
}

/// `schedule_timeout_uninterruptible` — exact state-setting wrapper.
///
/// # Safety
///
/// Same sleeping-context contract as `schedule_timeout`.
#[no_mangle]
#[link_section = ".sched.text"]
#[inline(never)]
pub unsafe extern "C" fn schedule_timeout_uninterruptible(timeout: c_long) -> c_long {
    unsafe {
        write_current_state(TASK_UNINTERRUPTIBLE);
        schedule_timeout(timeout)
    }
}

/// `schedule_timeout_idle` — exact state-setting wrapper.
///
/// # Safety
///
/// Same sleeping-context contract as `schedule_timeout`.
#[no_mangle]
#[link_section = ".sched.text"]
#[inline(never)]
pub unsafe extern "C" fn schedule_timeout_idle(timeout: c_long) -> c_long {
    unsafe {
        write_current_state(TASK_IDLE);
        schedule_timeout(timeout)
    }
}

/// `schedule_hrtimeout_range_clock` — exact hrtimer sleeper transcription.
///
/// # Safety
///
/// `expires` may be null exactly as upstream; when non-null it must be a valid
/// `ktime_t` pointer.  The caller must be in a context where sleeping is legal.
#[no_mangle]
#[link_section = ".sched.text"]
#[inline(never)]
pub unsafe extern "C" fn schedule_hrtimeout_range_clock(
    expires: *mut bindings::ktime_t,
    delta: u64,
    mode: bindings::hrtimer_mode,
    clock_id: bindings::clockid_t,
) -> c_int {
    unsafe {
        if !expires.is_null() && *expires == 0 {
            write_current_state(TASK_RUNNING);
            return 0;
        }

        if expires.is_null() {
            bindings::schedule();
            return -EINTR;
        }

        /* As in C, the sleeper starts as uninitialized stack storage;
         * hrtimer_setup_sleeper_on_stack() initializes the timer core state
         * before the expiry fields below are programmed. */
        let mut t = core::mem::MaybeUninit::<bindings::hrtimer_sleeper>::uninit();
        let tp = t.as_mut_ptr();
        bindings::hrtimer_setup_sleeper_on_stack(tp, clock_id, mode);

        /* hrtimer_set_expires_range_ns(&t.timer, *expires, delta). */
        let time = *expires;
        core::ptr::addr_of_mut!((*tp).timer._softexpires).write(time);
        core::ptr::addr_of_mut!((*tp).timer.node.expires)
            .write(bindings::ktime_add_safe(time, delta as bindings::ktime_t));

        bindings::hrtimer_sleeper_start_expires(tp, mode);
        if !core::ptr::addr_of!((*tp).task).read().is_null() {
            bindings::schedule();
        }
        bindings::hrtimer_cancel(core::ptr::addr_of_mut!((*tp).timer));
        /* destroy_hrtimer_on_stack() is compiled out. */
        write_current_state(TASK_RUNNING);
        if core::ptr::addr_of!((*tp).task).read().is_null() { 0 } else { -EINTR }
    }
}

/// `schedule_hrtimeout_range` — monotonic-clock wrapper.
///
/// # Safety
///
/// Same pointer and sleeping-context contract as upstream.
#[no_mangle]
#[link_section = ".sched.text"]
#[inline(never)]
pub unsafe extern "C" fn schedule_hrtimeout_range(
    expires: *mut bindings::ktime_t,
    delta: u64,
    mode: bindings::hrtimer_mode,
) -> c_int {
    unsafe {
        schedule_hrtimeout_range_clock(
            expires,
            delta,
            mode,
            CLOCK_MONOTONIC,
        )
    }
}

/// `schedule_hrtimeout` — zero-slack wrapper.
///
/// # Safety
///
/// Same pointer and sleeping-context contract as upstream.
#[no_mangle]
#[link_section = ".sched.text"]
pub unsafe extern "C" fn schedule_hrtimeout(
    expires: *mut bindings::ktime_t,
    mode: bindings::hrtimer_mode,
) -> c_int {
    unsafe { schedule_hrtimeout_range(expires, 0, mode) }
}

/// `msleep` — uninterruptible millisecond sleep loop.
///
/// # Safety
///
/// Must be called from a context in which sleeping is legal.
#[no_mangle]
pub unsafe extern "C" fn msleep(msecs: c_uint) {
    unsafe {
        let mut timeout = bindings::__msecs_to_jiffies(msecs);
        while timeout != 0 {
            timeout = schedule_timeout_uninterruptible(timeout as c_long) as c_ulong;
        }
    }
}

/// `msleep_interruptible` — signal-aware millisecond sleep.
///
/// # Safety
///
/// Must be called from a context in which sleeping is legal.
#[no_mangle]
pub unsafe extern "C" fn msleep_interruptible(msecs: c_uint) -> c_ulong {
    unsafe {
        let mut timeout = bindings::__msecs_to_jiffies(msecs);
        while timeout != 0 && !signal_pending(get_current()) {
            timeout = schedule_timeout_interruptible(timeout as c_long) as c_ulong;
        }
        /* jiffies_to_msecs returns unsigned int; multiplication wraps there. */
        (4u32.wrapping_mul(timeout as u32)) as c_ulong
    }
}

/// `usleep_range_state` — approximate microsecond sleep in a caller state.
///
/// # Safety
///
/// Must be called from a context in which sleeping is legal.  `state` is the
/// raw task-state bitset exactly as in the C API.
#[no_mangle]
#[link_section = ".sched.text"]
pub unsafe extern "C" fn usleep_range_state(min: c_ulong, max: c_ulong, state: c_uint) {
    unsafe {
        let now = bindings::ktime_get();
        let exp = now.wrapping_add((min as u64).wrapping_mul(NSEC_PER_USEC) as i64);
        let mut delta = (max.wrapping_sub(min) as u64).wrapping_mul(NSEC_PER_USEC);
        if max < min {
            delta = 0;
        }

        loop {
            write_current_state(state);
            let mut exp_copy = exp;
            if schedule_hrtimeout_range(
                core::ptr::addr_of_mut!(exp_copy),
                delta,
                bindings::hrtimer_mode_HRTIMER_MODE_ABS,
            ) == 0
            {
                break;
            }
        }
    }
}

/* Exports in pristine order.  schedule_hrtimeout_range_clock,
 * schedule_hrtimeout_range, and schedule_hrtimeout carry GPL license bytes;
 * the remainder are plain exports. */
core::arch::global_asm!(
    r#"
    .section ".export_symbol", "a"
__export_symbol_schedule_timeout:
    .asciz ""
    .ascii "\0"
    .balign 8
    .quad schedule_timeout
__export_symbol_schedule_timeout_interruptible:
    .asciz ""
    .ascii "\0"
    .balign 8
    .quad schedule_timeout_interruptible
__export_symbol_schedule_timeout_killable:
    .asciz ""
    .ascii "\0"
    .balign 8
    .quad schedule_timeout_killable
__export_symbol_schedule_timeout_uninterruptible:
    .asciz ""
    .ascii "\0"
    .balign 8
    .quad schedule_timeout_uninterruptible
__export_symbol_schedule_timeout_idle:
    .asciz ""
    .ascii "\0"
    .balign 8
    .quad schedule_timeout_idle
__export_symbol_schedule_hrtimeout_range_clock:
    .asciz "GPL"
    .ascii "\0"
    .balign 8
    .quad schedule_hrtimeout_range_clock
__export_symbol_schedule_hrtimeout_range:
    .asciz "GPL"
    .ascii "\0"
    .balign 8
    .quad schedule_hrtimeout_range
__export_symbol_schedule_hrtimeout:
    .asciz "GPL"
    .ascii "\0"
    .balign 8
    .quad schedule_hrtimeout
__export_symbol_msleep:
    .asciz ""
    .ascii "\0"
    .balign 8
    .quad msleep
__export_symbol_msleep_interruptible:
    .asciz ""
    .ascii "\0"
    .balign 8
    .quad msleep_interruptible
__export_symbol_usleep_range_state:
    .asciz ""
    .ascii "\0"
    .balign 8
    .quad usleep_range_state
    .previous

    .section ".discard.addressable", "aw"
    .balign 8
__UNIQUE_ID_addressable_usleep_range_state_291:
    .quad usleep_range_state
__UNIQUE_ID_addressable_msleep_interruptible_289:
    .quad msleep_interruptible
__UNIQUE_ID_addressable_msleep_288:
    .quad msleep
__UNIQUE_ID_addressable_schedule_hrtimeout_287:
    .quad schedule_hrtimeout
__UNIQUE_ID_addressable_schedule_hrtimeout_range_286:
    .quad schedule_hrtimeout_range
__UNIQUE_ID_addressable_schedule_hrtimeout_range_clock_285:
    .quad schedule_hrtimeout_range_clock
__UNIQUE_ID_addressable_schedule_timeout_idle_282:
    .quad schedule_timeout_idle
__UNIQUE_ID_addressable_schedule_timeout_uninterruptible_280:
    .quad schedule_timeout_uninterruptible
__UNIQUE_ID_addressable_schedule_timeout_killable_278:
    .quad schedule_timeout_killable
__UNIQUE_ID_addressable_schedule_timeout_interruptible_276:
    .quad schedule_timeout_interruptible
__UNIQUE_ID_addressable_schedule_timeout_274:
    .quad schedule_timeout
    .previous
"#
);
