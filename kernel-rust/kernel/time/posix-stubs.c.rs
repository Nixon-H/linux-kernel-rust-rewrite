// SPDX-License-Identifier: GPL-2.0
//! Object-verified transcription of Linux 7.3.7 `kernel/time/posix-stubs.c`.
//!
//! Configuration: `CONFIG_POSIX_TIMERS=n`, `CONFIG_COMPAT_32BIT_TIME=n`,
//! `CONFIG_TIME_NS=n`, `CONFIG_HIGH_RES_TIMERS=n`, native x86-64 syscall
//! register extraction.  The time-namespace helpers therefore compile away;
//! `hrtimer_resolution` is the low-resolution HZ=250 immediate 4_000_000.

#![allow(missing_docs)]

use kernel::bindings;
use kernel::ffi::{c_int, c_long};

const EINVAL: c_long = 22;
const EFAULT: c_long = 14;
const TIMER_ABSTIME: c_int = 1;
const CLOCK_REALTIME: c_int = 0;
const CLOCK_MONOTONIC: c_int = 1;
const CLOCK_BOOTTIME: c_int = 7;
const NSEC_PER_SEC: i64 = 1_000_000_000;
const NSEC_PER_SEC_C_LONG: kernel::ffi::c_long = 1_000_000_000;
const LOW_RES_NSEC: kernel::ffi::c_long = NSEC_PER_SEC_C_LONG / 250;
const KTIME_MAX: i64 = i64::MAX;
const KTIME_SEC_MAX: i64 = KTIME_MAX / NSEC_PER_SEC;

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
fn timespec64_valid(ts: &bindings::timespec64) -> bool {
    ts.tv_sec >= 0 && ts.tv_nsec >= 0 && ts.tv_nsec < NSEC_PER_SEC_C_LONG
}

#[inline(always)]
fn ktime_set(secs: i64, nsecs: u64) -> i64 {
    if secs >= KTIME_SEC_MAX {
        return KTIME_MAX;
    }
    secs.wrapping_mul(NSEC_PER_SEC).wrapping_add(nsecs as i64)
}

#[inline(always)]
fn timespec64_to_ktime(ts: bindings::timespec64) -> i64 {
    ktime_set(ts.tv_sec, ts.tv_nsec as u64)
}

/// Native x86-64 `clock_settime` syscall implementation.
///
/// # Safety
///
/// `regs` must be the valid syscall frame supplied by the kernel syscall
/// entry path, exactly as for the upstream generated syscall wrapper.
#[no_mangle]
pub unsafe extern "C" fn __x64_sys_clock_settime(regs: *const bindings::pt_regs) -> c_long {
    unsafe {
        let which_clock = (*regs).di as c_int;
        let tp = (*regs).si as *const bindings::__kernel_timespec;
        if which_clock != CLOCK_REALTIME {
            return -EINVAL;
        }

        let mut new_tp = bindings::timespec64 {
            tv_sec: 0,
            tv_nsec: 0,
        };
        if bindings::get_timespec64(core::ptr::addr_of_mut!(new_tp), tp) != 0 {
            return -EFAULT;
        }
        bindings::do_sys_settimeofday64(core::ptr::addr_of!(new_tp), core::ptr::null()) as c_long
    }
}

#[inline]
unsafe fn do_clock_gettime(which_clock: c_int, tp: *mut bindings::timespec64) -> c_int {
    unsafe {
        match which_clock {
            CLOCK_REALTIME => bindings::ktime_get_real_ts64(tp),
            CLOCK_MONOTONIC => bindings::ktime_get_ts64(tp),
            CLOCK_BOOTTIME => {
                let kt = bindings::ktime_get_with_offset(bindings::tk_offsets_TK_OFFS_BOOT);
                *tp = bindings::ns_to_timespec64(kt);
            }
            _ => return -EINVAL as c_int,
        }
        0
    }
}

/// Native x86-64 `clock_gettime` syscall implementation.
///
/// # Safety
///
/// `regs` must be the valid syscall frame supplied by the kernel syscall
/// entry path, exactly as for the upstream generated syscall wrapper.
#[no_mangle]
pub unsafe extern "C" fn __x64_sys_clock_gettime(regs: *const bindings::pt_regs) -> c_long {
    unsafe {
        let which_clock = (*regs).di as c_int;
        let user_tp = (*regs).si as *mut bindings::__kernel_timespec;
        let mut kernel_tp = bindings::timespec64 {
            tv_sec: 0,
            tv_nsec: 0,
        };

        let ret = do_clock_gettime(which_clock, core::ptr::addr_of_mut!(kernel_tp));
        if ret != 0 {
            return ret as c_long;
        }
        if bindings::put_timespec64(core::ptr::addr_of!(kernel_tp), user_tp) != 0 {
            return -EFAULT;
        }
        0
    }
}

/// Native x86-64 `clock_getres` syscall implementation.
///
/// # Safety
///
/// `regs` must be the valid syscall frame supplied by the kernel syscall
/// entry path, exactly as for the upstream generated syscall wrapper.
#[no_mangle]
pub unsafe extern "C" fn __x64_sys_clock_getres(regs: *const bindings::pt_regs) -> c_long {
    unsafe {
        let which_clock = (*regs).di as c_int;
        let tp = (*regs).si as *mut bindings::__kernel_timespec;
        let rtn_tp = bindings::timespec64 {
            tv_sec: 0,
            tv_nsec: LOW_RES_NSEC,
        };

        match which_clock {
            CLOCK_REALTIME | CLOCK_MONOTONIC | CLOCK_BOOTTIME => {
                if !tp.is_null()
                    && bindings::put_timespec64(core::ptr::addr_of!(rtn_tp), tp) != 0
                {
                    return -EFAULT;
                }
                0
            }
            _ => -EINVAL,
        }
    }
}

/// Native x86-64 `clock_nanosleep` syscall implementation.
///
/// # Safety
///
/// `regs` must be the valid syscall frame supplied by the kernel syscall
/// entry path, exactly as for the upstream generated syscall wrapper.
#[no_mangle]
pub unsafe extern "C" fn __x64_sys_clock_nanosleep(regs: *const bindings::pt_regs) -> c_long {
    unsafe {
        let which_clock = (*regs).di as c_int;
        let flags = (*regs).dx as c_int;
        let rqtp = (*regs).si as *const bindings::__kernel_timespec;
        let mut rmtp = (*regs).r10 as *mut bindings::__kernel_timespec;

        match which_clock {
            CLOCK_REALTIME | CLOCK_MONOTONIC | CLOCK_BOOTTIME => {}
            _ => return -EINVAL,
        }

        let mut t = bindings::timespec64 {
            tv_sec: 0,
            tv_nsec: 0,
        };
        if bindings::get_timespec64(core::ptr::addr_of_mut!(t), rqtp) != 0 {
            return -EFAULT;
        }
        if !timespec64_valid(&t) {
            return -EINVAL;
        }
        if flags & TIMER_ABSTIME != 0 {
            rmtp = core::ptr::null_mut();
        }

        let current = get_current();
        (*current).restart_block.fn_ = Some(bindings::do_no_restart_syscall);
        (*current).restart_block.__bindgen_anon_1.nanosleep.type_ = if rmtp.is_null() {
            bindings::timespec_type_TT_NONE
        } else {
            bindings::timespec_type_TT_NATIVE
        };
        (*current)
            .restart_block
            .__bindgen_anon_1
            .nanosleep
            .__bindgen_anon_1
            .rmtp = rmtp;

        let texp = timespec64_to_ktime(t);
        let mode = if flags & TIMER_ABSTIME != 0 {
            bindings::hrtimer_mode_HRTIMER_MODE_ABS
        } else {
            bindings::hrtimer_mode_HRTIMER_MODE_REL
        };
        bindings::hrtimer_nanosleep(texp, mode, which_clock) as c_long
    }
}
