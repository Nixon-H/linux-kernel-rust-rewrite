// SPDX-License-Identifier: LGPL-2.0+
/*
 * Copyright (C) 1993, 1994, 1995, 1996, 1997 Free Software Foundation, Inc.
 * This file is part of the GNU C Library.
 * Contributed by Paul Eggert (eggert@twinsun.com).
 *
 * The GNU C Library is free software; you can redistribute it and/or
 * modify it under the terms of the GNU Library General Public License as
 * published by the Free Software Foundation; either version 2 of the
 * License, or (at your option) any later version.
 *
 * The GNU C Library is distributed in the hope that it will be useful,
 * but WITHOUT ANY WARRANTY; without even the implied warranty of
 * MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the GNU
 * Library General Public License for more details.
 *
 * You should have received a copy of the GNU Library General Public
 * License along with the GNU C Library; see the file COPYING.LIB.  If not,
 * write to the Free Software Foundation, Inc., 59 Temple Place - Suite 330,
 * Boston, MA 02111-1307, USA.
 */

/*
 * Converts the calendar time to broken-down time representation
 *
 * 2009-7-14:
 *   Moved from glibc-2.6 to kernel by Zhaolei<zhaolei@cn.fujitsu.com>
 * 2021-06-02:
 *   Reimplemented by Cassio Neri <cassio.neri@gmail.com>
 */

//! Time conversion helpers.
//!
//! Rust migration of `kernel/time/timeconv.c`.

use kernel::ffi::{c_int, c_long};
use kernel::prelude::*;

const SECS_PER_HOUR: i64 = 60 * 60;
const SECS_PER_DAY: i64 = SECS_PER_HOUR * 24;

#[inline(always)]
fn upper_32_bits(v: u64) -> u32 {
    (v >> 32) as u32
}

#[inline(always)]
fn lower_32_bits(v: u64) -> u32 {
    v as u32
}

/// Converts the calendar time to local broken-down time.
///
/// `totalsecs`: the number of seconds elapsed since 00:00:00 on January 1, 1970,
/// Coordinated Universal Time (UTC).
/// `offset`: offset seconds adding to totalsecs.
/// `result`: pointer to struct tm variable to receive broken-down time.
///
/// # Safety
///
/// - `result` must be a valid, non-null, writable pointer to a C `struct tm`
///   (`kernel::bindings::tm`), as required by the original C API.
/// - The pointed-to memory may be uninitialized, matching C callers that pass a
///   stack `struct tm` and rely on this function to fill the documented fields;
///   only the fields written below are accessed.
/// - `result` must not alias any other reference for the duration of this call.
#[no_mangle]
pub unsafe extern "C" fn time64_to_tm(
    totalsecs: i64, /* time64_t */
    offset: c_int,
    result: *mut kernel::bindings::tm,
) {
    let mut days: i64 = totalsecs / SECS_PER_DAY;
    let mut rem: c_long = (totalsecs % SECS_PER_DAY) as c_long;
    rem += offset as c_long;
    while rem < 0 {
        rem += SECS_PER_DAY as c_long;
        days -= 1;
    }
    while rem >= SECS_PER_DAY as c_long {
        rem -= SECS_PER_DAY as c_long;
        days += 1;
    }

    unsafe {
        (*result).tm_hour = (rem / (SECS_PER_HOUR as c_long)) as c_int;
    }
    rem %= SECS_PER_HOUR as c_long;
    unsafe {
        (*result).tm_min = (rem / 60) as c_int;
        (*result).tm_sec = (rem % 60) as c_int;
    }

    /* January 1, 1970 was a Thursday. */
    let mut wday: c_int = ((days + 4) % 7) as c_int;
    if wday < 0 {
        wday += 7;
    }
    unsafe {
        (*result).tm_wday = wday;
    }

    /*
     * The following algorithm is, basically, Proposition 6.3 of Neri
     * and Schneider [1]. In a few words: it works on the computational
     * (fictitious) calendar where the year starts in March, month = 2
     * (*), and finishes in February, month = 13. This calendar is
     * mathematically convenient because the day of the year does not
     * depend on whether the year is leap or not. For instance:
     *
     * March 1st        0-th day of the year;
     * ...
     * April 1st        31-st day of the year;
     * ...
     * January 1st      306-th day of the year; (Important!)
     * ...
     * February 28th    364-th day of the year;
     * February 29th    365-th day of the year (if it exists).
     *
     * After having worked out the date in the computational calendar
     * (using just arithmetics) it's easy to convert it to the
     * corresponding date in the Gregorian calendar.
     *
     * [1] "Euclidean Affine Functions and Applications to Calendar
     * Algorithms". https://arxiv.org/abs/2102.06959
     *
     * (*) The numbering of months follows tm more closely and thus,
     * is slightly different from [1].
     */

    let udays: u64 = (days as u64).wrapping_add(2_305_843_009_213_814_918u64);

    let u64tmp: u64 = udays.wrapping_mul(4).wrapping_add(3);
    let century: u64 = u64tmp / 146_097u64;
    let day_of_century: u32 = ((u64tmp % 146_097u64) / 4) as u32;

    let u32tmp_day: u32 = 4u32.wrapping_mul(day_of_century).wrapping_add(3);
    let u64tmp2: u64 = 2_939_745u64.wrapping_mul(u32tmp_day as u64);
    let year_of_century: u64 = upper_32_bits(u64tmp2) as u64;
    let mut day_of_year: u32 = lower_32_bits(u64tmp2) / 2_939_745u32 / 4;

    let mut year: u64 = 100u64.wrapping_mul(century).wrapping_add(year_of_century);
    let is_leap_year: bool = if year_of_century != 0 {
        (year_of_century % 4) == 0
    } else {
        (century % 4) == 0
    };

    let u32tmp_month: u32 = 2_141u32
        .wrapping_mul(day_of_year)
        .wrapping_add(132_377);
    let mut month: u32 = u32tmp_month >> 16;
    let mut day: u32 = ((u32tmp_month as u16) as u32) / 2_141u32;

    /*
     * Recall that January 1st is the 306-th day of the year in the
     * computational (not Gregorian) calendar.
     */
    let is_jan_or_feb: bool = day_of_year >= 306;

    /* Convert to the Gregorian calendar and adjust to Unix time. */
    year = year
        .wrapping_add(is_jan_or_feb as u64)
        .wrapping_sub(6_313_183_731_940_000u64);
    month = if is_jan_or_feb { month - 12 } else { month };
    day += 1;
    day_of_year = if is_jan_or_feb {
        day_of_year - 306
    } else {
        day_of_year + 31 + 28 + (is_leap_year as u32)
    };

    /* Convert to tm's format. */
    unsafe {
        (*result).tm_year = ((year as i64) - 1900) as c_long;
        (*result).tm_mon = month as c_int;
        (*result).tm_mday = day as c_int;
        (*result).tm_yday = day_of_year as c_int;
    }
}

/*
 * NOTE: The original C file exports this symbol via EXPORT_SYMBOL. The Rust
 * export macro emits the same non-GPL export-table entry.
 */
kernel::export_c_symbol!(time64_to_tm);

#[kunit_tests(timeconv_rust)]
mod tests {
    use super::*;
    use core::mem::zeroed;

    fn conv(totalsecs: i64, offset: c_int) -> kernel::bindings::tm {
        let mut result: kernel::bindings::tm = unsafe { zeroed() };
        unsafe { time64_to_tm(totalsecs, offset, &mut result) };
        result
    }

    #[test]
    fn known_dates() {
        // 1970-01-01 00:00:00 UTC, Thursday.
        let tm = conv(0, 0);
        assert_eq!(tm.tm_year, 70);
        assert_eq!(tm.tm_mon, 0);
        assert_eq!(tm.tm_mday, 1);
        assert_eq!(tm.tm_yday, 0);
        assert_eq!(tm.tm_wday, 4);
        assert_eq!(tm.tm_hour, 0);
        assert_eq!(tm.tm_min, 0);
        assert_eq!(tm.tm_sec, 0);

        // 2000-02-29 00:00:00 UTC, leap day in a century leap year.
        let tm = conv(951_782_400, 0);
        assert_eq!(tm.tm_year, 100);
        assert_eq!(tm.tm_mon, 1);
        assert_eq!(tm.tm_mday, 29);
        assert_eq!(tm.tm_yday, 59);
        assert_eq!(tm.tm_wday, 2);

        // 2024-02-29 12:34:56 UTC.
        let tm = conv(1_709_210_096, 0);
        assert_eq!(tm.tm_year, 124);
        assert_eq!(tm.tm_mon, 1);
        assert_eq!(tm.tm_mday, 29);
        assert_eq!(tm.tm_hour, 12);
        assert_eq!(tm.tm_min, 34);
        assert_eq!(tm.tm_sec, 56);

        // 1969-12-31 23:59:59 UTC (negative epoch).
        let tm = conv(-1, 0);
        assert_eq!(tm.tm_year, 69);
        assert_eq!(tm.tm_mon, 11);
        assert_eq!(tm.tm_mday, 31);
        assert_eq!(tm.tm_yday, 364);
        assert_eq!(tm.tm_wday, 3);
        assert_eq!(tm.tm_hour, 23);
        assert_eq!(tm.tm_min, 59);
        assert_eq!(tm.tm_sec, 59);

        // Positive offset crossing the hour boundary.
        let tm = conv(0, 3600);
        assert_eq!(tm.tm_mday, 1);
        assert_eq!(tm.tm_hour, 1);
        assert_eq!(tm.tm_min, 0);

        // Day after 2000-02-29.
        let tm = conv(951_868_800, 0);
        assert_eq!(tm.tm_year, 100);
        assert_eq!(tm.tm_mon, 2);
        assert_eq!(tm.tm_mday, 1);
        assert_eq!(tm.tm_yday, 60);
    }
}
