// SPDX-License-Identifier: GPL-2.0
//! Batch 0182 foundation — lib/vsprintf.c transcription (printf+scanf
//! engine). Linux 7.3.7 upstream, exact semantics.
//!
//! FOUNDATION DRAFT: parsers and decimal-conversion machinery. The file
//! is dependency-ordered upstream; transcription follows file order.

#![allow(dead_code)]

use kernel::bindings;
use kernel::prelude::*;
use kernel::ffi::{c_char, c_void};

// ---------------------------------------------------------------------------
// extern declarations — migrated kstrtox exports + bindgen symbols
// ---------------------------------------------------------------------------

#[allow(improper_ctypes)]
unsafe extern "C" {
    fn _parse_integer_fixup_radix(s: *const c_char, base: *mut u32) -> *const c_char;
    fn _parse_integer_limit(s: *const c_char, base: u32, res: *mut u64, max_chars: usize, init: u64) -> u32;
}

const KSTRTOX_OVERFLOW: u32 = 1 << 31;

/// `simple_strntoull` — exact transcription including the FIXME comment
/// semantics: cp advances by digits-count masked of the overflow bit.
unsafe fn simple_strntoull(
    startp: *const c_char,
    endp: *mut *mut c_char,
    base: u32,
    max_chars: usize,
) -> u64 {
    unsafe {
        let mut base = base;
        let mut result: u64 = 0;
        let mut cp = _parse_integer_fixup_radix(startp, &mut base);
        let prefix_chars = cp as usize - startp as usize;
        if prefix_chars < max_chars {
            let rv = _parse_integer_limit(cp, base, &mut result, max_chars - prefix_chars, 0);
            // FIXME upstream: advance by the digit count with the overflow
            // bit masked off exactly as written
            cp = cp.add((rv & !KSTRTOX_OVERFLOW) as usize);
        } else {
            // Field too short for prefix + digit, skip over without converting
            cp = startp.add(max_chars);
        }

        if !endp.is_null() {
            *endp = cp as *mut c_char;
        }

        result
    }
}

/// `simple_strtoull` — exact: simple_strntoull with INT_MAX. noinline
/// upstream — the export boundary is what matters here.
#[export]
#[inline(never)]
pub unsafe extern "C" fn simple_strtoull(
    cp: *const c_char,
    endp: *mut *mut c_char,
    base: kernel::ffi::c_uint,
) -> kernel::ffi::c_ulonglong {
    unsafe { simple_strntoull(cp, endp, base, i32::MAX as usize) }
}

/// `simple_strtoul` — exact: truncation to unsigned long of the ull result.
#[export]
#[inline(never)]
pub unsafe extern "C" fn simple_strtoul(
    cp: *const c_char,
    endp: *mut *mut c_char,
    base: kernel::ffi::c_uint,
) -> kernel::ffi::c_ulong {
    unsafe { simple_strtoull(cp, endp, base) as kernel::ffi::c_ulong }
}

/// `simple_strtol` — exact: minus-sign branch then unsigned conversion.
#[export]
#[inline(never)]
pub unsafe extern "C" fn simple_strtol(
    cp: *const c_char,
    endp: *mut *mut c_char,
    base: kernel::ffi::c_uint,
) -> kernel::ffi::c_long {
    unsafe {
        if *cp == b'-' {
            return (simple_strtoul(cp.add(1), endp, base) as isize).wrapping_neg() as kernel::ffi::c_long;
        }
        simple_strtoul(cp, endp, base) as kernel::ffi::c_long
    }
}

/// `simple_strntoll` — exact: the documented max_chars edge semantics.
unsafe fn simple_strntoll(
    cp: *const c_char,
    endp: *mut *mut c_char,
    base: u32,
    max_chars: usize,
) -> i64 {
    unsafe {
        // upstream comment verbatim: simple_strntoull() safely handles
        // receiving max_chars==0 in the case cp[0] == '-' && max_chars == 1.
        // If max_chars == 0 we can drop through and pass it to
        // simple_strntoull() and the content of *cp is irrelevant.
        if *cp == b'-' && max_chars > 0 {
            return ((simple_strntoull(cp.add(1), endp, base, max_chars - 1) as i64).wrapping_neg()) as kernel::ffi::c_longlong;
        }
        simple_strntoull(cp, endp, base, max_chars) as kernel::ffi::c_longlong
    }
}

/// `simple_strtoll` — exact: simple_strntoll with INT_MAX.
#[export]
#[inline(never)]
pub unsafe extern "C" fn simple_strtoll(
    cp: *const c_char,
    endp: *mut *mut c_char,
    base: kernel::ffi::c_uint,
) -> kernel::ffi::c_longlong {
    unsafe { simple_strntoll(cp, endp, base, i32::MAX as usize) }
}

/// `skip_atoi` — exact: decimal scan advancing the string pointer.
#[inline(always)]
unsafe fn skip_atoi(s: *mut *const c_char) -> i32 {
    unsafe {
        let mut i: i32 = 0;
        // upstream do-while: the first character is consumed unconditionally
        // (caller guarantees a digit), then the loop continues while isdigit
        loop {
            let c = **s as u8;
            i = i.wrapping_mul(10).wrapping_add((c as i32).wrapping_sub(b'0' as i32));
            *s = (*s).add(1);
            let n = **s as u8;
            if !(b'0'..=b'9').contains(&n) {
                break;
            }
        }
        i
    }
}
