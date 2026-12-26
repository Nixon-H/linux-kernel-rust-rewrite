// SPDX-License-Identifier: GPL-2.0
//! Object-verified transcription of Linux 7.3.7 `kernel/time/time.c`.
//!
//! Configuration: x86-64 native-only syscalls, HZ=250, USER_HZ=100,
//! `CONFIG_COMPAT_32BIT_TIME=n`, `CONFIG_COMPAT=n` for these syscall bodies,
//! and `CONFIG_X86_X32_ABI=n`.  The time32 syscall implementations and the
//! x32 64-bit-compatible timespec path therefore evaporate, while the old
//! 32-bit timespec conversion helpers remain exported exactly as upstream.
//! Copy helper calls use the x86 odd-register user-access ABI.  Static data,
//! exports, and reverse `.discard.addressable` records are emitted manually
//! because their object layout is ABI surface.

#![allow(dead_code)]
#![allow(missing_docs)]
#![allow(static_mut_refs)]

use kernel::bindings;
use kernel::ffi::{c_int, c_long, c_uint, c_ulong, c_void};

const EFAULT: c_long = 14;
const EINVAL: c_long = 22;
const EFAULT_INT: c_int = 14;
const EINVAL_INT: c_int = 22;
const NSEC_PER_SEC: i64 = 1_000_000_000;
const USEC_PER_SEC: i64 = 1_000_000;
const NSEC_PER_USEC: i64 = 1_000;
const TICK_NSEC: u64 = 4_000_000;
const MAX_JIFFY_OFFSET: u64 = ((i64::MAX as u64) >> 1).wrapping_sub(1);
const MAX_SEC_IN_JIFFIES: u64 = 2_199_023_255; /* 0x83126e97 */
const SEC_CONVERSION: u64 = 0xfa00_0000;
const NSEC_CONVERSION: u64 = 0x8637_bd06;
const SEC_JIFFIE_SC: u32 = 24;
const NSEC_JIFFIE_SC: u32 = 53;
const USER_HZ: u64 = 100;
const HZ: u64 = 250;
const TIME_SETTOD_SEC_MAX: i64 = 8_277_292_036;
const TIME64_MAX: i64 = i64::MAX;
const TIMEX_SIZE: usize = 0xd0;

unsafe extern "C" {
    static mut sys_tz: bindings::timezone;
    static mut firsttime_data_alias: c_int;

    fn _copy_from_user(to: *mut c_void, from: *const c_void, len: c_ulong) -> c_ulong;
    fn _copy_to_user(to: *mut c_void, from: *const c_void, len: c_ulong) -> c_ulong;
    fn do_adjtimex(txc: *mut bindings::__kernel_timex) -> c_int;
    fn do_settimeofday64(ts: *const bindings::timespec64) -> c_int;
    fn ktime_get_real_seconds() -> i64;
    fn ktime_get_real_ts64(ts: *mut bindings::timespec64);
    fn cap_settime(ts: *const bindings::timespec64, tz: *const bindings::timezone) -> c_int;
    fn update_vsyscall_tz();
    fn timekeeping_warp_clock();
}

core::arch::global_asm!(
    r#"
    /* struct timezone sys_tz: eight bytes, object alignment eight. */
    .section .bss, "aw", @nobits
    .balign 8
    .globl sys_tz
    .type sys_tz, @object
sys_tz:
    .zero 8
    .size sys_tz, 8

    /* do_sys_settimeofday64's file-static firsttime, initialized to one. */
    .section .data, "aw"
    .balign 4
    .type firsttime.0, @object
firsttime.0:
    .long 1
    .size firsttime.0, 4
    .set firsttime_data_alias, firsttime.0
"#
);

/// `__get_user_8` — odd-convention x86 helper: address in `%rax`, value out
/// in `%rdx`, error out in `%eax`.
#[inline(always)]
unsafe fn get_user_8(ptr: *const c_void) -> (u64, c_int) {
    let val: u64;
    let err: u64;
    // SAFETY: exact x86 user-access helper convention.  The helper performs
    // the user access and reports failure in eax; rdx/ecx/r11 have the
    // helper's architectural clobber profile.
    unsafe {
        core::arch::asm!(
            "call __get_user_8",
            inout("rax") ptr as u64 => err,
            out("rdx") val,
            out("rcx") _,
            out("r11") _,
            options(att_syntax),
            clobber_abi("C"),
        );
    }
    (val, err as c_int)
}

/// `__put_user_8` — odd-convention x86 helper: value in `%rax`, destination
/// in `%rcx`, error out in `%ecx`.
#[inline(always)]
unsafe fn put_user_8(val: u64, ptr: *mut c_void) -> c_int {
    let err: u64;
    // SAFETY: exact x86 user-access helper convention.  The helper performs
    // the user write and returns its status in ecx.
    unsafe {
        core::arch::asm!(
            "call __put_user_8",
            inout("rax") val => _,
            inout("rcx") ptr as u64 => err,
            out("rdx") _,
            out("r11") _,
            options(att_syntax),
            clobber_abi("C"),
        );
    }
    err as c_int
}

#[inline(always)]
fn timespec64_valid_settod(ts: &bindings::timespec64) -> bool {
    ts.tv_sec >= 0
        && ts.tv_nsec >= 0
        && ts.tv_nsec < NSEC_PER_SEC as c_long
        && ts.tv_sec < TIME_SETTOD_SEC_MAX
}

/// Convert a Gregorian date to seconds since 1970-01-01 00:00:00.
///
/// # Safety
///
/// Pure arithmetic helper with the upstream ABI; no memory access occurs.
#[no_mangle]
pub unsafe extern "C" fn mktime64(
    year0: c_uint,
    mon0: c_uint,
    day: c_uint,
    hour: c_uint,
    min: c_uint,
    sec: c_uint,
) -> i64 {
    let mut mon = mon0.wrapping_sub(2);
    let mut year = year0;

    /* 1..12 -> 11,12,1..10; January and February belong to the prior year. */
    if (mon as i32) <= 0 {
        mon = mon.wrapping_add(12);
        year = year.wrapping_sub(1);
    }

    let day_count = (year / 4)
        .wrapping_sub(year / 100)
        .wrapping_add(year / 400)
        .wrapping_add(mon.wrapping_mul(367) / 12)
        .wrapping_add(day);

    let days = (day_count as i64)
        .wrapping_add(year.wrapping_mul(365) as i64)
        .wrapping_sub(719_499);
    days
        .wrapping_mul(24)
        .wrapping_add(hour as i64)
        .wrapping_mul(60)
        .wrapping_add(min as i64)
        .wrapping_mul(60)
        .wrapping_add(sec as i64)
}

/// Normalize seconds and nanoseconds into timespec64 form.
///
/// # Safety
///
/// `ts` must be valid writable timespec storage.
#[no_mangle]
#[inline(never)]
pub unsafe extern "C" fn set_normalized_timespec64(
    ts: *mut bindings::timespec64,
    mut sec: i64,
    mut nsec: i64,
) {
    while nsec >= NSEC_PER_SEC {
        // SAFETY: opaque zero-length constraint asm exactly mirrors upstream's
        // optimization barrier for the iterative normalization loop.
        unsafe {
            core::arch::asm!("/* {0} */", inout(reg) nsec, options(nostack, nomem, att_syntax));
        }
        nsec = nsec.wrapping_sub(NSEC_PER_SEC);
        sec = sec.wrapping_add(1);
    }
    while nsec < 0 {
        // SAFETY: same upstream normalization-loop optimization barrier.
        unsafe {
            core::arch::asm!("/* {0} */", inout(reg) nsec, options(nostack, nomem, att_syntax));
        }
        nsec = nsec.wrapping_add(NSEC_PER_SEC);
        sec = sec.wrapping_sub(1);
    }
    unsafe {
        (*ts).tv_sec = sec;
        (*ts).tv_nsec = nsec as c_long;
    }
}

/// Runtime milliseconds-to-jiffies conversion.
///
/// # Safety
///
/// Pure arithmetic helper with the upstream ABI.
#[no_mangle]
pub unsafe extern "C" fn __msecs_to_jiffies(m: c_uint) -> c_ulong {
    if (m as i32) < 0 {
        return MAX_JIFFY_OFFSET as c_ulong;
    }
    ((m as u64).wrapping_add(3) / 4) as c_ulong
}

/// Runtime microseconds-to-jiffies conversion, including the upstream 32-bit
/// wrap in the `jiffies_to_usecs(MAX_JIFFY_OFFSET)` cutoff.
///
/// # Safety
///
/// Pure arithmetic helper with the upstream ABI.
#[no_mangle]
pub unsafe extern "C" fn __usecs_to_jiffies(u: c_uint) -> c_ulong {
    const USEC_CUTOFF: u32 = (MAX_JIFFY_OFFSET.wrapping_mul(4000)) as u32;
    if u > USEC_CUTOFF {
        return MAX_JIFFY_OFFSET as c_ulong;
    }
    ((u as u64).wrapping_add(3999) / 4000) as c_ulong
}

/// Convert a timespec64 to jiffies using the scaled HZ=250 constants.
///
/// # Safety
///
/// `value` must be valid readable timespec storage.
#[no_mangle]
pub unsafe extern "C" fn timespec64_to_jiffies(value: *const bindings::timespec64) -> c_ulong {
    unsafe {
        let mut sec = (*value).tv_sec as u64;
        let mut nsec = (*value).tv_nsec.wrapping_add((TICK_NSEC - 1) as c_long);
        if sec >= MAX_SEC_IN_JIFFIES {
            sec = MAX_SEC_IN_JIFFIES;
            nsec = 0;
        }

        (sec.wrapping_mul(SEC_CONVERSION)
            .wrapping_add(
                (nsec as u64)
                    .wrapping_mul(NSEC_CONVERSION)
                    >> (NSEC_JIFFIE_SC - SEC_JIFFIE_SC),
            )
            >> SEC_JIFFIE_SC) as c_ulong
    }
}

/// Convert jiffies to a timespec64.
///
/// # Safety
///
/// `value` must be valid writable timespec storage.
#[no_mangle]
pub unsafe extern "C" fn jiffies_to_timespec64(
    jiffies: c_ulong,
    value: *mut bindings::timespec64,
) {
    let ns = (jiffies as u64).wrapping_mul(TICK_NSEC);
    let sec = ns / NSEC_PER_SEC as u64;
    let rem = ns % NSEC_PER_SEC as u64;
    unsafe {
        (*value).tv_sec = sec as i64;
        (*value).tv_nsec = rem as c_long;
    }
}

/// Convert jiffies to user clock ticks.
///
/// # Safety
///
/// Pure arithmetic helper with the upstream ABI.
#[no_mangle]
pub unsafe extern "C" fn jiffies_to_clock_t(x: c_ulong) -> c_long {
    (x.wrapping_mul(TICK_NSEC as c_ulong) / (10_000_000 as c_ulong)) as c_long
}

/// Convert user clock ticks to jiffies.
///
/// # Safety
///
/// Pure arithmetic helper with the upstream ABI.
#[no_mangle]
pub unsafe extern "C" fn clock_t_to_jiffies(x: c_ulong) -> c_ulong {
    const LIMIT: u64 = (u64::MAX / HZ).wrapping_mul(USER_HZ);
    if x >= LIMIT as c_ulong {
        return u64::MAX as c_ulong;
    }
    x.wrapping_mul(HZ as c_ulong) / (USER_HZ as c_ulong)
}

/// Convert 64-bit jiffies to user clock ticks.
///
/// # Safety
///
/// Pure arithmetic helper with the upstream ABI.
#[no_mangle]
pub unsafe extern "C" fn jiffies_64_to_clock_t(x: u64) -> u64 {
    // Distinct empty-asm identity prevents LLVM identical-function folding
    // against jiffies_to_clock_t while emitting no instructions.
    unsafe {
        core::arch::asm!("/* jiffies64 clock identity */", options(nostack, nomem, att_syntax));
    }
    x.wrapping_mul(TICK_NSEC) / 10_000_000
}

/// Convert jiffies64 to nanoseconds.
///
/// # Safety
///
/// Pure arithmetic helper with the upstream ABI.
#[no_mangle]
pub unsafe extern "C" fn jiffies64_to_nsecs(j: u64) -> u64 {
    j.wrapping_mul(TICK_NSEC)
}

/// Convert jiffies64 to milliseconds.
///
/// # Safety
///
/// Pure arithmetic helper with the upstream ABI.
#[no_mangle]
pub unsafe extern "C" fn jiffies64_to_msecs(j: u64) -> u64 {
    j.wrapping_mul(4)
}

/// Convert nanoseconds to jiffies64.
///
/// # Safety
///
/// Pure arithmetic helper with the upstream ABI.
#[no_mangle]
#[inline(never)]
pub unsafe extern "C" fn nsecs_to_jiffies64(n: u64) -> u64 {
    n / TICK_NSEC
}

/// Convert nanoseconds to a normalized timespec64.
///
/// # Safety
///
/// Pure arithmetic helper with the upstream ABI.
#[no_mangle]
#[inline(never)]
pub unsafe extern "C" fn ns_to_timespec64(nsec: i64) -> bindings::timespec64 {
    let mut ts = bindings::timespec64 {
        tv_sec: 0,
        tv_nsec: 0,
    };

    if nsec > 0 {
        let un = nsec as u64;
        ts.tv_sec = (un / NSEC_PER_SEC as u64) as i64;
        ts.tv_nsec = (un % NSEC_PER_SEC as u64) as c_long;
    } else if nsec < 0 {
        /* `-nsec - 1` modulo 2^64, exactly the `not` composition in the
         * pristine object and well-defined even for KTIME_MIN. */
        let un = !(nsec as u64);
        let q = un / NSEC_PER_SEC as u64;
        let r = un % NSEC_PER_SEC as u64;
        ts.tv_sec = !(q as i64);
        ts.tv_nsec = (NSEC_PER_SEC as u64 - r - 1) as c_long;
    }
    ts
}

/// Convert nanoseconds to the native old timeval layout.
///
/// # Safety
///
/// Pure arithmetic helper with the upstream ABI.
#[no_mangle]
pub unsafe extern "C" fn ns_to_kernel_old_timeval(nsec: i64) -> bindings::__kernel_old_timeval {
    unsafe {
        let ts = ns_to_timespec64(nsec);
        bindings::__kernel_old_timeval {
            tv_sec: ts.tv_sec as c_long,
            tv_usec: (ts.tv_nsec / NSEC_PER_USEC as c_long) as c_long,
        }
    }
}

/// Add two normalized nonnegative timespec64 values, saturating on overflow.
///
/// # Safety
///
/// Pure arithmetic helper with the upstream ABI.
#[no_mangle]
pub unsafe extern "C" fn timespec64_add_safe(
    lhs: bindings::timespec64,
    rhs: bindings::timespec64,
) -> bindings::timespec64 {
    let mut res = bindings::timespec64 {
        tv_sec: 0,
        tv_nsec: 0,
    };
    let sec = (lhs.tv_sec as u64).wrapping_add(rhs.tv_sec as u64) as i64;
    let nsec = lhs.tv_nsec.wrapping_add(rhs.tv_nsec) as i64;
    unsafe {
        set_normalized_timespec64(core::ptr::addr_of_mut!(res), sec, nsec);
    }

    if res.tv_sec < lhs.tv_sec || res.tv_sec < rhs.tv_sec {
        res.tv_sec = TIME64_MAX;
        res.tv_nsec = 0;
    }
    res
}

/// Copy a native timespec from userspace and convert it to timespec64.
///
/// # Safety
///
/// User-memory copying contract exactly as upstream.
#[no_mangle]
#[inline(never)]
pub unsafe extern "C" fn get_timespec64(
    ts: *mut bindings::timespec64,
    uts: *const bindings::__kernel_timespec,
) -> c_int {
    let mut kts = bindings::__kernel_timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    unsafe {
        if _copy_from_user(
            core::ptr::addr_of_mut!(kts) as *mut c_void,
            uts as *const c_void,
            16,
        ) != 0
        {
            return -EFAULT_INT;
        }
        (*ts).tv_sec = kts.tv_sec;
        (*ts).tv_nsec = kts.tv_nsec as c_long;
    }
    0
}

/// Convert a timespec64 to native form and copy it to userspace.
///
/// # Safety
///
/// User-memory copying contract exactly as upstream.
#[no_mangle]
#[inline(never)]
pub unsafe extern "C" fn put_timespec64(
    ts: *const bindings::timespec64,
    uts: *mut bindings::__kernel_timespec,
) -> c_int {
    let kts = bindings::__kernel_timespec {
        tv_sec: unsafe { (*ts).tv_sec },
        tv_nsec: unsafe { (*ts).tv_nsec } as i64,
    };
    unsafe {
        if _copy_to_user(
            uts as *mut c_void,
            core::ptr::addr_of!(kts) as *const c_void,
            16,
        ) != 0
        {
            -EFAULT_INT
        } else {
            0
        }
    }
}

/// Copy an old two-word 32-bit timespec from userspace.
///
/// # Safety
///
/// Internal helper with the upstream user-memory contract.
#[inline(never)]
unsafe fn __get_old_timespec32_impl(
    ts64: *mut bindings::timespec64,
    cts: *const c_void,
) -> c_int {
    let mut raw = [0i32; 2];
    unsafe {
        if _copy_from_user(raw.as_mut_ptr() as *mut c_void, cts, 8) != 0 {
            return -EFAULT_INT;
        }
        (*ts64).tv_sec = raw[0] as i64;
        (*ts64).tv_nsec = raw[1] as c_long;
    }
    0
}

core::arch::global_asm!(
    ".type __get_old_timespec32,@function",
    ".set __get_old_timespec32, {impl_}",
    impl_ = sym __get_old_timespec32_impl,
);

/// Copy an old two-word 32-bit timespec to userspace.
///
/// # Safety
///
/// Internal helper with the upstream user-memory contract.
#[inline(never)]
unsafe fn __put_old_timespec32_impl(
    ts64: *const bindings::timespec64,
    cts: *mut c_void,
) -> c_int {
    unsafe {
        let raw = [(*ts64).tv_sec as i32, (*ts64).tv_nsec as i32];
        if _copy_to_user(cts, raw.as_ptr() as *const c_void, 8) != 0 {
            -EFAULT_INT
        } else {
            0
        }
    }
}

core::arch::global_asm!(
    ".type __put_old_timespec32,@function",
    ".set __put_old_timespec32, {impl_}",
    impl_ = sym __put_old_timespec32_impl,
);

/// Get an old-format timespec.  With x32 disabled this is always the 32-bit
/// layout path.
///
/// # Safety
///
/// User-memory copying contract exactly as upstream.
#[no_mangle]
pub unsafe extern "C" fn get_old_timespec32(
    ts: *mut bindings::timespec64,
    uts: *const c_void,
) -> c_int {
    unsafe { __get_old_timespec32_impl(ts, uts) }
}

/// Put an old-format timespec.  With x32 disabled this is always the 32-bit
/// layout path.
///
/// # Safety
///
/// User-memory copying contract exactly as upstream.
#[no_mangle]
pub unsafe extern "C" fn put_old_timespec32(
    ts: *const bindings::timespec64,
    uts: *mut c_void,
) -> c_int {
    unsafe { __put_old_timespec32_impl(ts, uts) }
}

/// Copy a native itimerspec from userspace.
///
/// # Safety
///
/// User-memory copying contract exactly as upstream.
#[no_mangle]
pub unsafe extern "C" fn get_itimerspec64(
    it: *mut bindings::itimerspec64,
    uit: *const bindings::__kernel_itimerspec,
) -> c_int {
    unsafe {
        let ret = get_timespec64(
            core::ptr::addr_of_mut!((*it).it_interval),
            core::ptr::addr_of!((*uit).it_interval),
        );
        if ret != 0 {
            return ret;
        }
        get_timespec64(
            core::ptr::addr_of_mut!((*it).it_value),
            core::ptr::addr_of!((*uit).it_value),
        )
    }
}

/// Copy a native itimerspec to userspace.
///
/// # Safety
///
/// User-memory copying contract exactly as upstream.
#[no_mangle]
pub unsafe extern "C" fn put_itimerspec64(
    it: *const bindings::itimerspec64,
    uit: *mut bindings::__kernel_itimerspec,
) -> c_int {
    unsafe {
        let ret = put_timespec64(
            core::ptr::addr_of!((*it).it_interval),
            core::ptr::addr_of_mut!((*uit).it_interval),
        );
        if ret != 0 {
            return ret;
        }
        put_timespec64(
            core::ptr::addr_of!((*it).it_value),
            core::ptr::addr_of_mut!((*uit).it_value),
        )
    }
}

/// Copy an old 32-bit itimerspec from userspace.
///
/// # Safety
///
/// User-memory copying contract exactly as upstream.
#[no_mangle]
pub unsafe extern "C" fn get_old_itimerspec32(
    its: *mut bindings::itimerspec64,
    uits: *const c_void,
) -> c_int {
    unsafe {
        if __get_old_timespec32_impl(core::ptr::addr_of_mut!((*its).it_interval), uits) != 0
            || __get_old_timespec32_impl(
                core::ptr::addr_of_mut!((*its).it_value),
                (uits as *const u8).wrapping_add(8) as *const c_void,
            ) != 0
        {
            return -EFAULT_INT;
        }
        0
    }
}

/// Copy an old 32-bit itimerspec to userspace.
///
/// # Safety
///
/// User-memory copying contract exactly as upstream.
#[no_mangle]
pub unsafe extern "C" fn put_old_itimerspec32(
    its: *const bindings::itimerspec64,
    uits: *mut c_void,
) -> c_int {
    unsafe {
        if __put_old_timespec32_impl(core::ptr::addr_of!((*its).it_interval), uits) != 0
            || __put_old_timespec32_impl(
                core::ptr::addr_of!((*its).it_value),
                (uits as *mut u8).wrapping_add(8) as *mut c_void,
            ) != 0
        {
            return -EFAULT_INT;
        }
        0
    }
}

/// Native x86-64 `time` syscall implementation.
///
/// # Safety
///
/// `regs` must be the valid syscall frame supplied by syscall entry.
#[no_mangle]
pub unsafe extern "C" fn __x64_sys_time(regs: *const bindings::pt_regs) -> c_long {
    unsafe {
        let tloc = (*regs).di as *mut c_void;
        let now = ktime_get_real_seconds();
        if !tloc.is_null() && put_user_8(now as u64, tloc) != 0 {
            return -EFAULT;
        }
        now as c_long
    }
}

/// Native x86-64 `stime` syscall implementation.
///
/// # Safety
///
/// `regs` must be the valid syscall frame supplied by syscall entry.
#[no_mangle]
pub unsafe extern "C" fn __x64_sys_stime(regs: *const bindings::pt_regs) -> c_long {
    unsafe {
        let tptr = (*regs).di as *const c_void;
        let (sec, err) = get_user_8(tptr);
        if err != 0 {
            return -EFAULT;
        }

        let tv = bindings::timespec64 {
            tv_sec: sec as i64,
            tv_nsec: 0,
        };
        let err = cap_settime(core::ptr::addr_of!(tv), core::ptr::null());
        if err != 0 {
            return err as c_long;
        }
        do_settimeofday64(core::ptr::addr_of!(tv));
        0
    }
}

/// Native x86-64 `gettimeofday` syscall implementation.
///
/// # Safety
///
/// `regs` must be the valid syscall frame supplied by syscall entry.
#[no_mangle]
pub unsafe extern "C" fn __x64_sys_gettimeofday(regs: *const bindings::pt_regs) -> c_long {
    unsafe {
        let tv = (*regs).di as *mut c_void;
        let tz = (*regs).si as *mut c_void;

        if !tv.is_null() {
            let mut ts = bindings::timespec64 {
                tv_sec: 0,
                tv_nsec: 0,
            };
            ktime_get_real_ts64(core::ptr::addr_of_mut!(ts));
            if put_user_8(ts.tv_sec as u64, tv) != 0 {
                return -EFAULT;
            }
            if put_user_8(
                (ts.tv_nsec / NSEC_PER_USEC as c_long) as u64,
                (tv as *mut u8).wrapping_add(8) as *mut c_void,
            ) != 0
            {
                return -EFAULT;
            }
        }

        if !tz.is_null()
            && _copy_to_user(
                tz,
                core::ptr::addr_of!(sys_tz) as *const c_void,
                core::mem::size_of::<bindings::timezone>() as c_ulong,
            ) != 0
        {
            return -EFAULT;
        }
        0
    }
}

/// Set time and/or timezone after validation and capability checks.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn do_sys_settimeofday64(
    tv: *const bindings::timespec64,
    tz: *const bindings::timezone,
) -> c_int {
    unsafe {
        if !tv.is_null() && !timespec64_valid_settod(&*tv) {
            return -EINVAL_INT;
        }

        let error = cap_settime(tv, tz);
        if error != 0 {
            return error;
        }

        if !tz.is_null() {
            let minutes = (*tz).tz_minuteswest;
            if minutes > 15 * 60 || minutes < -15 * 60 {
                return -EINVAL_INT;
            }

            core::ptr::copy_nonoverlapping(
                tz as *const u8,
                core::ptr::addr_of_mut!(sys_tz) as *mut u8,
                core::mem::size_of::<bindings::timezone>(),
            );
            update_vsyscall_tz();
            if core::ptr::read(core::ptr::addr_of!(firsttime_data_alias)) != 0 {
                core::ptr::write(core::ptr::addr_of_mut!(firsttime_data_alias), 0);
                if tv.is_null() {
                    timekeeping_warp_clock();
                }
            }
        }

        if !tv.is_null() {
            return do_settimeofday64(tv);
        }
        0
    }
}

/// Native x86-64 `settimeofday` syscall implementation.
///
/// # Safety
///
/// `regs` must be the valid syscall frame supplied by syscall entry.
#[no_mangle]
pub unsafe extern "C" fn __x64_sys_settimeofday(regs: *const bindings::pt_regs) -> c_long {
    unsafe {
        let tv_user = (*regs).di as *const c_void;
        let tz_user = (*regs).si as *const c_void;
        let mut new_ts = bindings::timespec64 {
            tv_sec: 0,
            tv_nsec: 0,
        };
        let mut new_tz = bindings::timezone {
            tz_minuteswest: 0,
            tz_dsttime: 0,
        };

        if !tv_user.is_null() {
            let (sec, err) = get_user_8(tv_user);
            if err != 0 {
                return -EFAULT;
            }
            new_ts.tv_sec = sec as i64;

            let (usec, err) = get_user_8((tv_user as *const u8).wrapping_add(8) as *const c_void);
            if err != 0 {
                return -EFAULT;
            }
            let usec = usec as i64;
            if usec >= USEC_PER_SEC || usec < 0 {
                return -EINVAL;
            }
            new_ts.tv_nsec = usec.wrapping_mul(NSEC_PER_USEC) as c_long;
        }

        if !tz_user.is_null()
            && _copy_from_user(
                core::ptr::addr_of_mut!(new_tz) as *mut c_void,
                tz_user,
                core::mem::size_of::<bindings::timezone>() as c_ulong,
            ) != 0
        {
            return -EFAULT;
        }

        do_sys_settimeofday64(
            if tv_user.is_null() {
                core::ptr::null()
            } else {
                core::ptr::addr_of!(new_ts)
            },
            if tz_user.is_null() {
                core::ptr::null()
            } else {
                core::ptr::addr_of!(new_tz)
            },
        ) as c_long
    }
}

/// Native adjtimex implementation after the syscall wrapper extracts its
/// user pointer.
///
/// # Safety
///
/// User-memory copying contract exactly as upstream.
#[inline(never)]
unsafe fn __do_sys_adjtimex_impl(txc_p: *mut bindings::__kernel_timex) -> c_long {
    const _: () = assert!(core::mem::size_of::<bindings::__kernel_timex>() == TIMEX_SIZE);

    let mut txc = core::mem::MaybeUninit::<bindings::__kernel_timex>::uninit();
    unsafe {
        if _copy_from_user(
            txc.as_mut_ptr() as *mut c_void,
            txc_p as *const c_void,
            TIMEX_SIZE as c_ulong,
        ) != 0
        {
            return -EFAULT;
        }
        let ret = do_adjtimex(txc.as_mut_ptr());
        if _copy_to_user(
            txc_p as *mut c_void,
            txc.as_ptr() as *const c_void,
            TIMEX_SIZE as c_ulong,
        ) != 0
        {
            return -EFAULT;
        }
        ret as c_long
    }
}

core::arch::global_asm!(
    ".type __do_sys_adjtimex,@function",
    ".set __do_sys_adjtimex, {impl_}",
    impl_ = sym __do_sys_adjtimex_impl,
);

/// Native x86-64 `adjtimex` syscall implementation.
///
/// # Safety
///
/// `regs` must be the valid syscall frame supplied by syscall entry.
#[no_mangle]
pub unsafe extern "C" fn __x64_sys_adjtimex(regs: *const bindings::pt_regs) -> c_long {
    unsafe { __do_sys_adjtimex_impl((*regs).di as *mut bindings::__kernel_timex) }
}

/// Convert nanoseconds to user clock ticks.
///
/// # Safety
///
/// Pure arithmetic helper with the upstream ABI.
#[no_mangle]
pub unsafe extern "C" fn nsec_to_clock_t(x: u64) -> u64 {
    x / 10_000_000
}

/// Convert nanoseconds to unsigned-long jiffies.
///
/// # Safety
///
/// Pure arithmetic helper with the upstream ABI.
#[no_mangle]
pub unsafe extern "C" fn nsecs_to_jiffies(n: u64) -> c_ulong {
    unsafe { nsecs_to_jiffies64(n) as c_ulong }
}

// Export records in exact source order.  The first fifteen are plain
// EXPORT_SYMBOL entries; nsecs_to_jiffies and all following entries are GPL.
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_sys_tz:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad sys_tz",
    "__export_symbol_mktime64:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad mktime64",
    "__export_symbol_ns_to_kernel_old_timeval:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad ns_to_kernel_old_timeval",
    "__export_symbol_set_normalized_timespec64:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad set_normalized_timespec64",
    "__export_symbol_ns_to_timespec64:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad ns_to_timespec64",
    "__export_symbol___msecs_to_jiffies:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad __msecs_to_jiffies",
    "__export_symbol___usecs_to_jiffies:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad __usecs_to_jiffies",
    "__export_symbol_timespec64_to_jiffies:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad timespec64_to_jiffies",
    "__export_symbol_jiffies_to_timespec64:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad jiffies_to_timespec64",
    "__export_symbol_jiffies_to_clock_t:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad jiffies_to_clock_t",
    "__export_symbol_clock_t_to_jiffies:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad clock_t_to_jiffies",
    "__export_symbol_jiffies_64_to_clock_t:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad jiffies_64_to_clock_t",
    "__export_symbol_jiffies64_to_nsecs:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad jiffies64_to_nsecs",
    "__export_symbol_jiffies64_to_msecs:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad jiffies64_to_msecs",
    "__export_symbol_nsecs_to_jiffies64:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad nsecs_to_jiffies64",
    "__export_symbol_nsecs_to_jiffies:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad nsecs_to_jiffies",
    "__export_symbol_timespec64_add_safe:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad timespec64_add_safe",
    "__export_symbol_get_timespec64:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad get_timespec64",
    "__export_symbol_put_timespec64:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad put_timespec64",
    "__export_symbol_get_old_timespec32:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad get_old_timespec32",
    "__export_symbol_put_old_timespec32:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad put_old_timespec32",
    "__export_symbol_get_itimerspec64:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad get_itimerspec64",
    "__export_symbol_put_itimerspec64:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad put_itimerspec64",
    "__export_symbol_get_old_itimerspec32:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad get_old_itimerspec32",
    "__export_symbol_put_old_itimerspec32:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad put_old_itimerspec32",
    ".previous",
);

// __ADDRESSABLE entries in exact reverse export order.
core::arch::global_asm!(
    ".section \".discard.addressable\", \"aw\"",
    ".balign 8",
    ".type __UNIQUE_ID_addressable_put_old_itimerspec32_480,@object",
    "__UNIQUE_ID_addressable_put_old_itimerspec32_480:",
    ".quad put_old_itimerspec32",
    ".size __UNIQUE_ID_addressable_put_old_itimerspec32_480,8",
    ".type __UNIQUE_ID_addressable_get_old_itimerspec32_479,@object",
    "__UNIQUE_ID_addressable_get_old_itimerspec32_479:",
    ".quad get_old_itimerspec32",
    ".size __UNIQUE_ID_addressable_get_old_itimerspec32_479,8",
    ".type __UNIQUE_ID_addressable_put_itimerspec64_478,@object",
    "__UNIQUE_ID_addressable_put_itimerspec64_478:",
    ".quad put_itimerspec64",
    ".size __UNIQUE_ID_addressable_put_itimerspec64_478,8",
    ".type __UNIQUE_ID_addressable_get_itimerspec64_477,@object",
    "__UNIQUE_ID_addressable_get_itimerspec64_477:",
    ".quad get_itimerspec64",
    ".size __UNIQUE_ID_addressable_get_itimerspec64_477,8",
    ".type __UNIQUE_ID_addressable_put_old_timespec32_476,@object",
    "__UNIQUE_ID_addressable_put_old_timespec32_476:",
    ".quad put_old_timespec32",
    ".size __UNIQUE_ID_addressable_put_old_timespec32_476,8",
    ".type __UNIQUE_ID_addressable_get_old_timespec32_475,@object",
    "__UNIQUE_ID_addressable_get_old_timespec32_475:",
    ".quad get_old_timespec32",
    ".size __UNIQUE_ID_addressable_get_old_timespec32_475,8",
    ".type __UNIQUE_ID_addressable_put_timespec64_474,@object",
    "__UNIQUE_ID_addressable_put_timespec64_474:",
    ".quad put_timespec64",
    ".size __UNIQUE_ID_addressable_put_timespec64_474,8",
    ".type __UNIQUE_ID_addressable_get_timespec64_473,@object",
    "__UNIQUE_ID_addressable_get_timespec64_473:",
    ".quad get_timespec64",
    ".size __UNIQUE_ID_addressable_get_timespec64_473,8",
    ".type __UNIQUE_ID_addressable_timespec64_add_safe_472,@object",
    "__UNIQUE_ID_addressable_timespec64_add_safe_472:",
    ".quad timespec64_add_safe",
    ".size __UNIQUE_ID_addressable_timespec64_add_safe_472,8",
    ".type __UNIQUE_ID_addressable_nsecs_to_jiffies_471,@object",
    "__UNIQUE_ID_addressable_nsecs_to_jiffies_471:",
    ".quad nsecs_to_jiffies",
    ".size __UNIQUE_ID_addressable_nsecs_to_jiffies_471,8",
    ".type __UNIQUE_ID_addressable_nsecs_to_jiffies64_470,@object",
    "__UNIQUE_ID_addressable_nsecs_to_jiffies64_470:",
    ".quad nsecs_to_jiffies64",
    ".size __UNIQUE_ID_addressable_nsecs_to_jiffies64_470,8",
    ".type __UNIQUE_ID_addressable_jiffies64_to_msecs_469,@object",
    "__UNIQUE_ID_addressable_jiffies64_to_msecs_469:",
    ".quad jiffies64_to_msecs",
    ".size __UNIQUE_ID_addressable_jiffies64_to_msecs_469,8",
    ".type __UNIQUE_ID_addressable_jiffies64_to_nsecs_468,@object",
    "__UNIQUE_ID_addressable_jiffies64_to_nsecs_468:",
    ".quad jiffies64_to_nsecs",
    ".size __UNIQUE_ID_addressable_jiffies64_to_nsecs_468,8",
    ".type __UNIQUE_ID_addressable_jiffies_64_to_clock_t_467,@object",
    "__UNIQUE_ID_addressable_jiffies_64_to_clock_t_467:",
    ".quad jiffies_64_to_clock_t",
    ".size __UNIQUE_ID_addressable_jiffies_64_to_clock_t_467,8",
    ".type __UNIQUE_ID_addressable_clock_t_to_jiffies_466,@object",
    "__UNIQUE_ID_addressable_clock_t_to_jiffies_466:",
    ".quad clock_t_to_jiffies",
    ".size __UNIQUE_ID_addressable_clock_t_to_jiffies_466,8",
    ".type __UNIQUE_ID_addressable_jiffies_to_clock_t_465,@object",
    "__UNIQUE_ID_addressable_jiffies_to_clock_t_465:",
    ".quad jiffies_to_clock_t",
    ".size __UNIQUE_ID_addressable_jiffies_to_clock_t_465,8",
    ".type __UNIQUE_ID_addressable_jiffies_to_timespec64_464,@object",
    "__UNIQUE_ID_addressable_jiffies_to_timespec64_464:",
    ".quad jiffies_to_timespec64",
    ".size __UNIQUE_ID_addressable_jiffies_to_timespec64_464,8",
    ".type __UNIQUE_ID_addressable_timespec64_to_jiffies_463,@object",
    "__UNIQUE_ID_addressable_timespec64_to_jiffies_463:",
    ".quad timespec64_to_jiffies",
    ".size __UNIQUE_ID_addressable_timespec64_to_jiffies_463,8",
    ".type __UNIQUE_ID_addressable___usecs_to_jiffies_462,@object",
    "__UNIQUE_ID_addressable___usecs_to_jiffies_462:",
    ".quad __usecs_to_jiffies",
    ".size __UNIQUE_ID_addressable___usecs_to_jiffies_462,8",
    ".type __UNIQUE_ID_addressable___msecs_to_jiffies_461,@object",
    "__UNIQUE_ID_addressable___msecs_to_jiffies_461:",
    ".quad __msecs_to_jiffies",
    ".size __UNIQUE_ID_addressable___msecs_to_jiffies_461,8",
    ".type __UNIQUE_ID_addressable_ns_to_timespec64_460,@object",
    "__UNIQUE_ID_addressable_ns_to_timespec64_460:",
    ".quad ns_to_timespec64",
    ".size __UNIQUE_ID_addressable_ns_to_timespec64_460,8",
    ".type __UNIQUE_ID_addressable_set_normalized_timespec64_459,@object",
    "__UNIQUE_ID_addressable_set_normalized_timespec64_459:",
    ".quad set_normalized_timespec64",
    ".size __UNIQUE_ID_addressable_set_normalized_timespec64_459,8",
    ".type __UNIQUE_ID_addressable_ns_to_kernel_old_timeval_458,@object",
    "__UNIQUE_ID_addressable_ns_to_kernel_old_timeval_458:",
    ".quad ns_to_kernel_old_timeval",
    ".size __UNIQUE_ID_addressable_ns_to_kernel_old_timeval_458,8",
    ".type __UNIQUE_ID_addressable_mktime64_457,@object",
    "__UNIQUE_ID_addressable_mktime64_457:",
    ".quad mktime64",
    ".size __UNIQUE_ID_addressable_mktime64_457,8",
    ".type __UNIQUE_ID_addressable_sys_tz_456,@object",
    "__UNIQUE_ID_addressable_sys_tz_456:",
    ".quad sys_tz",
    ".size __UNIQUE_ID_addressable_sys_tz_456,8",
    ".previous",
);
