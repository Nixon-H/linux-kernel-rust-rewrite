// SPDX-License-Identifier: GPL-2.0
//! Pure-Rust migration of Linux 7.3.7 `drivers/rtc/lib.c` — exact source-level port.
//!
//! RTC and date/time utility functions. Upstream copyright and authorship:
//! Copyright (C) 2005-06 Tower Technologies; author Alessandro Zummo, based on
//! `arch/arm/common/rtctime.c` and other bits; `rtc_time64_to_tm` author
//! Cassio Neri.
//!
//! The port preserves the upstream helper
//! decomposition exactly for the x86-64 validation target:
//!
//! - `is_leap_year` is a `static inline` helper in `include/linux/rtc.h` and is
//!   composed inline here.
//! - `div_s64_rem` is the x86-64 `static inline` composition in
//!   `include/linux/math64.h` (`BITS_PER_LONG == 64`), not an extern call.
//! - `upper_32_bits`/`lower_32_bits` are macros from `include/linux/wordpart.h`.
//! - `ktime_set` is a `static inline` helper in `include/linux/ktime.h`; its
//!   overflow-prone multiplication is transcribed with the two's-complement
//!   wrapping semantics the kernel receives from `-fno-strict-overflow`.
//! - `ktime_to_timespec64` is a macro expanding to the extern
//!   `ns_to_timespec64` implementation in `kernel/time/time.c`; that extern is
//!   called through the generated bindings rather than reimplemented.
//! - `mktime64` is likewise an upstream extern in `kernel/time/time.c` and is
//!   called through the generated bindings.
//!
//! C unsigned arithmetic is modulo arithmetic. Since the kernel Rust compile
//! enables overflow checks, every upstream unsigned composition that can wrap
//! is written with explicit `wrapping_*` operations. Signed compositions whose
//! kernel-defined behavior relies on two's-complement wrapping use the same
//! explicit form. This is semantic transcription, not a change in behavior.

use kernel::bindings;
use kernel::ffi::{c_int, c_uint, c_ulong};
use kernel::prelude::*;

const NSEC_PER_SEC: i64 = 1_000_000_000;
const KTIME_MAX: i64 = i64::MAX;
const KTIME_SEC_MAX: i64 = KTIME_MAX / NSEC_PER_SEC;

/// Upstream file-static month-length table. The object-interface oracle also
/// carries this local object by name, so the Rust object keeps the upstream
/// symbol spelling while the Rust item itself remains private to the crate.
#[allow(non_upper_case_globals)]
#[no_mangle]
static rtc_days_in_month: [u8; 12] = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];

/// Upstream file-static cumulative-day table, normal years followed by leap
/// years. See `rtc_days_in_month` for the symbol-spelling note.
#[allow(non_upper_case_globals)]
#[no_mangle]
static rtc_ydays: [[u16; 13]; 2] = [
    // Normal years
    [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334, 365],
    // Leap years
    [0, 31, 60, 91, 121, 152, 182, 213, 244, 274, 305, 335, 366],
];

/// `include/linux/rtc.h` static inline:
/// `(!(year % 4) && (year % 100)) || !(year % 400)`.
#[inline(always)]
fn is_leap_year(year: c_uint) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

/// x86-64 `include/linux/math64.h` static inline signed division with
/// remainder. C and Rust both use truncation toward zero for this division;
/// the remainder has the dividend's sign.
#[inline(always)]
fn div_s64_rem(dividend: i64, divisor: i32, remainder: &mut i32) -> i64 {
    let divisor64 = i64::from(divisor);
    *remainder = (dividend % divisor64) as i32;
    dividend / divisor64
}

/// `include/linux/wordpart.h` macro expansion for a 64-bit input.
#[inline(always)]
fn upper_32_bits(n: u64) -> u32 {
    (n >> 32) as u32
}

/// `include/linux/wordpart.h` macro expansion for a 64-bit input.
#[inline(always)]
fn lower_32_bits(n: u64) -> u32 {
    n as u32
}

/// `include/linux/ktime.h` static inline `ktime_set`. The upstream branch
/// hint (`unlikely`) is codegen noise and intentionally has no semantic
/// representation here.
#[inline(always)]
fn ktime_set(secs: i64, nsecs: c_ulong) -> i64 {
    if secs >= KTIME_SEC_MAX {
        return KTIME_MAX;
    }

    secs.wrapping_mul(NSEC_PER_SEC).wrapping_add(nsecs as i64)
}

/// The number of days in the month.
///
/// # Safety
///
/// This function is purely computational for in-range inputs. As in upstream
/// C, `month` must be a valid zero-based month index; out-of-range values
/// index outside the file-static table and are outside the function contract.
#[export]
pub unsafe extern "C" fn rtc_month_days(month: c_uint, year: c_uint) -> c_int {
    // SAFETY: the upstream contract requires `month < 12`. Unchecked indexing
    // is required to avoid introducing a Rust bounds-check panic path that the
    // C implementation does not contain.
    let days = unsafe { *rtc_days_in_month.get_unchecked(month as usize) };
    c_int::from(days) + c_int::from(is_leap_year(year) && month == 1)
}
kernel::export_c_symbol!(rtc_month_days);

/// The number of days since January 1. (0 to 365)
///
/// # Safety
///
/// This function is purely computational for in-range inputs. As in upstream
/// C, `month` must be a valid zero-based month index; out-of-range values
/// index outside the file-static table and are outside the function contract.
#[export]
pub unsafe extern "C" fn rtc_year_days(day: c_uint, month: c_uint, year: c_uint) -> c_int {
    // SAFETY: the upstream contract requires `month < 13` for the selected
    // table row (the valid rtc_time domain uses `month < 12`). Unchecked
    // indexing is required to avoid introducing a Rust bounds-check panic path
    // that the C implementation does not contain.
    let yeardays = unsafe {
        *rtc_ydays
            .get_unchecked(usize::from(is_leap_year(year)))
            .get_unchecked(month as usize)
    };

    // The unsigned-short element is promoted to int in C, then the addition
    // and subtraction are unsigned-int operations because `day` is unsigned.
    u32::from(yeardays).wrapping_add(day).wrapping_sub(1) as c_int
}
kernel::export_c_symbol!(rtc_year_days);

/// Converts time64_t to rtc_time.
///
/// `time` is the number of seconds since 1970-01-01 00:00:00. The algorithm
/// works for values since at least 1900, as documented upstream.
///
/// # Safety
///
/// `tm` must point to valid, writable `rtc_time` storage. All nine fields are
/// written before this function returns.
#[allow(non_snake_case)]
#[export]
pub unsafe extern "C" fn rtc_time64_to_tm(time: bindings::time64_t, tm: *mut bindings::rtc_time) {
    let mut time = time;
    let mut secs: c_int = 0;

    let u64tmp: u64;
    let mut u32tmp: u32;
    let udays: u32;
    let century: u32;
    let day_of_century: u32;
    let year_of_century: u32;
    let mut year: u32;
    let mut day_of_year: u32;
    let mut month: u32;
    let mut day: u32;
    let is_Jan_or_Feb: bool;
    let is_leap_year: bool;

    // SAFETY: `tm` is valid writable storage under the upstream caller
    // contract. The writes are plain field stores in upstream order.
    unsafe {
        /*
         * Convert seconds since 1970-01-01 to seconds since 0000-03-01. The C
         * addition is performed in u64 after the usual arithmetic conversions;
         * wrapping_add is the identical modulo operation on assignment back to
         * time64_t.
         */
        time = time.wrapping_add((719468u64 * 86400) as i64);

        udays = div_s64_rem(time, 86400, &mut secs) as u32;

        // Day of the week; 0000-03-01 was a Wednesday in the proleptic
        // Gregorian calendar.
        (*tm).tm_wday = (udays.wrapping_add(3) % 7) as c_int;

        // Neri/Schneider computational-calendar algorithm, exactly as the
        // upstream explanatory comment in Figure-12 form describes. Month zero
        // is March in the computational calendar; January and February are
        // months 12 and 13 of the preceding computational year.
        u32tmp = udays.wrapping_mul(4).wrapping_add(3);
        century = u32tmp / 146097;
        day_of_century = u32tmp % 146097 / 4;

        u32tmp = day_of_century.wrapping_mul(4).wrapping_add(3);
        u64tmp = 2939745u64 * u64::from(u32tmp);
        year_of_century = upper_32_bits(u64tmp);
        day_of_year = lower_32_bits(u64tmp) / 2939745 / 4;

        year = century.wrapping_mul(100).wrapping_add(year_of_century);
        is_leap_year = if year_of_century != 0 {
            year_of_century % 4 == 0
        } else {
            century % 4 == 0
        };

        u32tmp = day_of_year.wrapping_mul(2141).wrapping_add(132377);
        month = u32tmp >> 16;
        day = u32::from(u32tmp as u16) / 2141;

        // January 01 is the 306-th day of the computational year.
        is_Jan_or_Feb = day_of_year >= 306;

        // Convert to the Gregorian calendar.
        year = year.wrapping_add(u32::from(is_Jan_or_Feb));
        month = if is_Jan_or_Feb {
            month.wrapping_sub(12)
        } else {
            month
        };
        day = day.wrapping_add(1);

        day_of_year = if is_Jan_or_Feb {
            day_of_year.wrapping_sub(306)
        } else {
            day_of_year
                .wrapping_add(31)
                .wrapping_add(28)
                .wrapping_add(u32::from(is_leap_year))
        };

        // Convert to rtc_time's format. The casts from u32 to int are the
        // two's-complement conversions used by the kernel target.
        (*tm).tm_year = year.wrapping_sub(1900) as c_int;
        (*tm).tm_mon = month as c_int;
        (*tm).tm_mday = day as c_int;
        (*tm).tm_yday = (day_of_year as c_int).wrapping_add(1);

        (*tm).tm_hour = secs / 3600;
        secs = secs.wrapping_sub((*tm).tm_hour.wrapping_mul(3600));
        (*tm).tm_min = secs / 60;
        (*tm).tm_sec = secs.wrapping_sub((*tm).tm_min.wrapping_mul(60));

        (*tm).tm_isdst = 0;
    }
}
kernel::export_c_symbol!(rtc_time64_to_tm);

/// Does the rtc_time represent a valid date/time?
///
/// # Safety
///
/// `tm` must point to valid readable `rtc_time` storage.
#[export]
pub unsafe extern "C" fn rtc_valid_tm(tm: *mut bindings::rtc_time) -> c_int {
    // SAFETY: `tm` is valid readable storage under the upstream caller
    // contract. Field reads and the same-unit rtc_month_days call occur in the
    // upstream short-circuit order.
    unsafe {
        if (*tm).tm_year < 70
            || (*tm).tm_year > (c_int::MAX - 1900)
            || ((*tm).tm_mon as c_uint) >= 12
            || (*tm).tm_mday < 1
            || (*tm).tm_mday
                > rtc_month_days(
                    (*tm).tm_mon as c_uint,
                    ((*tm).tm_year as c_uint).wrapping_add(1900),
                )
            || ((*tm).tm_hour as c_uint) >= 24
            || ((*tm).tm_min as c_uint) >= 60
            || ((*tm).tm_sec as c_uint) >= 60
        {
            return -(bindings::EINVAL as c_int);
        }
    }

    0
}
kernel::export_c_symbol!(rtc_valid_tm);

/// Converts rtc_time to time64_t: Gregorian date to seconds since
/// 1970-01-01 00:00:00.
///
/// # Safety
///
/// `tm` must point to valid readable `rtc_time` storage.
#[export]
pub unsafe extern "C" fn rtc_tm_to_time64(tm: *mut bindings::rtc_time) -> bindings::time64_t {
    // SAFETY: `tm` is valid readable storage under the upstream caller
    // contract. mktime64 is the upstream extern implementation in
    // kernel/time/time.c; signed int arguments are converted to unsigned int
    // at the call boundary exactly as in C.
    unsafe {
        bindings::mktime64(
            ((*tm).tm_year as c_uint).wrapping_add(1900),
            (*tm).tm_mon.wrapping_add(1) as c_uint,
            (*tm).tm_mday as c_uint,
            (*tm).tm_hour as c_uint,
            (*tm).tm_min as c_uint,
            (*tm).tm_sec as c_uint,
        )
    }
}
kernel::export_c_symbol!(rtc_tm_to_time64);

/// Convert rtc_time to ktime.
///
/// # Safety
///
/// This is a pure value conversion under the upstream ABI. The input is
/// passed by value exactly as in C.
#[export]
pub unsafe extern "C" fn rtc_tm_to_ktime(mut tm: bindings::rtc_time) -> bindings::ktime_t {
    // SAFETY: `tm` is live local storage for the duration of the call, and
    // rtc_tm_to_time64 only reads it under its upstream contract.
    let seconds = unsafe { rtc_tm_to_time64(core::ptr::addr_of_mut!(tm)) };
    ktime_set(seconds, 0)
}
kernel::export_c_symbol_gpl!(rtc_tm_to_ktime);

/// Convert ktime to rtc_time.
///
/// # Safety
///
/// This is a pure value conversion under the upstream ABI.
#[export]
pub unsafe extern "C" fn rtc_ktime_to_tm(kt: bindings::ktime_t) -> bindings::rtc_time {
    // SAFETY: ns_to_timespec64 is the upstream extern implementation in
    // kernel/time/time.c. It is a pure value conversion.
    let mut ts = unsafe { bindings::ns_to_timespec64(kt) };

    // Round up any ns.
    if ts.tv_nsec != 0 {
        ts.tv_sec = ts.tv_sec.wrapping_add(1);
    }

    let mut ret = core::mem::MaybeUninit::<bindings::rtc_time>::uninit();
    // SAFETY: `ret` is valid writable rtc_time storage. rtc_time64_to_tm
    // initializes every field of the plain-old-data structure before return,
    // making assume_init exact for this upstream uninitialized-local pattern.
    unsafe {
        rtc_time64_to_tm(ts.tv_sec, ret.as_mut_ptr());
        ret.assume_init()
    }
}
kernel::export_c_symbol_gpl!(rtc_ktime_to_tm);

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(rtc_lib_rust)]
mod tests {
    use super::*;

    fn rtc_time(
        tm_sec: c_int,
        tm_min: c_int,
        tm_hour: c_int,
        tm_mday: c_int,
        tm_mon: c_int,
        tm_year: c_int,
    ) -> bindings::rtc_time {
        bindings::rtc_time {
            tm_sec,
            tm_min,
            tm_hour,
            tm_mday,
            tm_mon,
            tm_year,
            tm_wday: 0,
            tm_yday: 0,
            tm_isdst: 0,
        }
    }

    fn assert_tm(
        tm: &bindings::rtc_time,
        tm_sec: c_int,
        tm_min: c_int,
        tm_hour: c_int,
        tm_mday: c_int,
        tm_mon: c_int,
        tm_year: c_int,
        tm_wday: c_int,
        tm_yday: c_int,
    ) {
        assert_eq!(tm.tm_sec, tm_sec);
        assert_eq!(tm.tm_min, tm_min);
        assert_eq!(tm.tm_hour, tm_hour);
        assert_eq!(tm.tm_mday, tm_mday);
        assert_eq!(tm.tm_mon, tm_mon);
        assert_eq!(tm.tm_year, tm_year);
        assert_eq!(tm.tm_wday, tm_wday);
        assert_eq!(tm.tm_yday, tm_yday);
        assert_eq!(tm.tm_isdst, 0);
    }

    #[test]
    fn month_days_matches_leap_year_rules() {
        unsafe {
            assert_eq!(rtc_month_days(0, 2023), 31);
            assert_eq!(rtc_month_days(1, 2023), 28);
            assert_eq!(rtc_month_days(1, 2024), 29);
            assert_eq!(rtc_month_days(1, 1900), 28);
            assert_eq!(rtc_month_days(1, 2000), 29);
            assert_eq!(rtc_month_days(3, 2024), 30);
            assert_eq!(rtc_month_days(11, 2024), 31);
        }
    }

    #[test]
    fn year_days_counts_from_january_first() {
        unsafe {
            assert_eq!(rtc_year_days(1, 0, 2023), 0);
            assert_eq!(rtc_year_days(31, 0, 2023), 30);
            assert_eq!(rtc_year_days(1, 2, 2023), 59);
            assert_eq!(rtc_year_days(1, 2, 2024), 60);
            assert_eq!(rtc_year_days(31, 11, 2023), 364);
            assert_eq!(rtc_year_days(31, 11, 2024), 365);
        }
    }

    #[test]
    fn time64_to_tm_epoch_and_leap_day_are_exact() {
        unsafe {
            let mut tm = rtc_time(0, 0, 0, 0, 0, 0);
            rtc_time64_to_tm(0, core::ptr::addr_of_mut!(tm));
            assert_tm(&tm, 0, 0, 0, 1, 0, 70, 4, 1);

            // 2000-02-29 12:34:56 UTC: a Tuesday in a century leap year.
            rtc_time64_to_tm(951_827_696, core::ptr::addr_of_mut!(tm));
            assert_tm(&tm, 56, 34, 12, 29, 1, 100, 2, 60);

            // The documented lower edge remains defined: 1900-01-01 was a Monday.
            rtc_time64_to_tm(-2_208_988_800, core::ptr::addr_of_mut!(tm));
            assert_tm(&tm, 0, 0, 0, 1, 0, 0, 1, 1);
        }
    }

    #[test]
    fn valid_tm_accepts_valid_and_rejects_invalid_ranges() {
        unsafe {
            let mut tm = rtc_time(59, 59, 23, 29, 1, 100);
            assert_eq!(rtc_valid_tm(core::ptr::addr_of_mut!(tm)), 0);

            tm.tm_mday = 30;
            assert_eq!(rtc_valid_tm(core::ptr::addr_of_mut!(tm)), -22);

            tm = rtc_time(0, 0, 0, 29, 1, 101);
            assert_eq!(rtc_valid_tm(core::ptr::addr_of_mut!(tm)), -22);

            tm = rtc_time(0, 0, 0, 1, 12, 100);
            assert_eq!(rtc_valid_tm(core::ptr::addr_of_mut!(tm)), -22);

            tm = rtc_time(-1, 0, 0, 1, 0, 100);
            assert_eq!(rtc_valid_tm(core::ptr::addr_of_mut!(tm)), -22);

            tm = rtc_time(0, 0, 24, 1, 0, 100);
            assert_eq!(rtc_valid_tm(core::ptr::addr_of_mut!(tm)), -22);

            tm = rtc_time(0, 0, 0, 1, 0, 69);
            assert_eq!(rtc_valid_tm(core::ptr::addr_of_mut!(tm)), -22);
        }
    }

    #[test]
    fn tm_to_time64_round_trips_reference_timestamps() {
        unsafe {
            for (seconds, tm) in [
                (0i64, rtc_time(0, 0, 0, 1, 0, 70)),
                (951_827_696, rtc_time(56, 34, 12, 29, 1, 100)),
                (1_709_251_199, rtc_time(59, 59, 23, 29, 1, 124)),
                (-2_208_988_800, rtc_time(0, 0, 0, 1, 0, 0)),
            ] {
                let mut tm = tm;
                assert_eq!(rtc_tm_to_time64(core::ptr::addr_of_mut!(tm)), seconds);

                let mut out = rtc_time(0, 0, 0, 0, 0, 0);
                rtc_time64_to_tm(seconds, core::ptr::addr_of_mut!(out));
                assert_eq!(out.tm_sec, tm.tm_sec);
                assert_eq!(out.tm_min, tm.tm_min);
                assert_eq!(out.tm_hour, tm.tm_hour);
                assert_eq!(out.tm_mday, tm.tm_mday);
                assert_eq!(out.tm_mon, tm.tm_mon);
                assert_eq!(out.tm_year, tm.tm_year);
            }
        }
    }

    #[test]
    fn tm_to_ktime_scales_seconds_and_saturates_at_ktime_max() {
        unsafe {
            assert_eq!(rtc_tm_to_ktime(rtc_time(0, 0, 0, 1, 0, 70)), 0);
            assert_eq!(
                rtc_tm_to_ktime(rtc_time(1, 0, 0, 1, 0, 70)),
                NSEC_PER_SEC
            );

            // Year 2300 is beyond the ktime seconds saturation threshold.
            assert_eq!(rtc_tm_to_ktime(rtc_time(0, 0, 0, 1, 0, 400)), KTIME_MAX);
        }
    }

    #[test]
    fn ktime_to_tm_rounds_up_any_nanosecond() {
        unsafe {
            let tm = rtc_ktime_to_tm(0);
            assert_tm(&tm, 0, 0, 0, 1, 0, 70, 4, 1);

            // One nanosecond past the epoch rounds up to the first second.
            let tm = rtc_ktime_to_tm(1);
            assert_tm(&tm, 1, 0, 0, 1, 0, 70, 4, 1);

            // Exact seconds do not receive an additional increment.
            let tm = rtc_ktime_to_tm(NSEC_PER_SEC);
            assert_tm(&tm, 1, 0, 0, 1, 0, 70, 4, 1);

            // Normalized negative timespec input also rounds up any ns:
            // -1 ns is tv_sec=-1/tv_nsec=999999999 and therefore rounds to zero.
            let tm = rtc_ktime_to_tm(-1);
            assert_tm(&tm, 0, 0, 0, 1, 0, 70, 4, 1);
        }
    }
}
