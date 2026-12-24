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

// ---------------------------------------------------------------------------
// put_dec decimal-conversion machinery (upstream lines 214-417)
// x86-64 branch: BITS_PER_LONG == 64 && BITS_PER_LONG_LONG == 64
// ---------------------------------------------------------------------------

/// `decpair` — digit pairs as little-endian ASCII u16. On x86-64
/// cpu_to_le16 is the identity: low byte = units ASCII, high byte = tens.
const fn decpair_entry(x: u16) -> u16 {
    ((x % 10) | ((x / 10) << 8)) + 0x3030
}

static DECPAIR: [u16; 100] = {
    let mut t = [0u16; 100];
    let mut i = 0;
    while i < 100 {
        t[i] = decpair_entry(i as u16);
        i += 1;
    }
    t
};

#[inline(always)]
unsafe fn write_decpair(buf: *mut c_char, idx: u32) {
    unsafe {
        core::ptr::write_unaligned(buf as *mut u16, DECPAIR[idx as usize]);
    }
}

/// `put_dec_trunc8` — exact transcription of the goto cascade as nested
/// conditional flow. Write order and arithmetic exact. Caller contract:
/// 1 <= r < 10^8 (prints a single '0' even if r == 0 per upstream comment).
unsafe fn put_dec_trunc8(buf: *mut c_char, mut r: u32) -> *mut c_char {
    unsafe {
        let mut buf = buf;
        if r >= 100 {
            let q1 = ((r as u64 * 0x28f5c29u64) >> 32) as u32;
            write_decpair(buf, r - 100 * q1);
            buf = buf.add(2);

            if q1 >= 100 {
                let r2 = ((q1 as u64 * 0x28f5c29u64) >> 32) as u32;
                write_decpair(buf, q1 - 100 * r2);
                buf = buf.add(2);

                if r2 >= 100 {
                    let q3 = (r2 * 0x147b) >> 19;
                    write_decpair(buf, r2 - 100 * q3);
                    buf = buf.add(2);
                    r = q3;
                } else {
                    r = r2;
                }
            } else {
                r = q1;
            }
        }
        // out_r: 1 <= r < 100
        write_decpair(buf, r);
        buf = buf.add(if r < 10 { 1 } else { 2 });
        buf
    }
}

/// `put_dec_full8` — exact: four unconditional pair writes, 0 <= r < 10^8.
unsafe fn put_dec_full8(buf: *mut c_char, r: u32) -> *mut c_char {
    unsafe {
        let mut buf = buf;
        let q = ((r as u64 * 0x28f5c29u64) >> 32) as u32;
        write_decpair(buf, r - 100 * q);
        buf = buf.add(2);

        let r2 = ((q as u64 * 0x28f5c29u64) >> 32) as u32;
        write_decpair(buf, q - 100 * r2);
        buf = buf.add(2);

        let q3 = (r2 * 0x147b) >> 19;
        write_decpair(buf, r2 - 100 * q3);
        buf = buf.add(2);

        write_decpair(buf, q3);
        buf = buf.add(2);
        buf
    }
}

/// `do_div` semantics on the x86-64 branch: in-place divide returning
/// remainder.
#[inline(always)]
fn do_div(n: &mut u64, base: u64) -> u64 {
    let rem = *n % base;
    *n /= base;
    rem
}

/// `put_dec` — exact x86-64 branch.
unsafe fn put_dec(buf: *mut c_char, mut n: u64) -> *mut c_char {
    unsafe {
        let mut buf = buf;
        if n >= 100 * 1000 * 1000 {
            let rem = do_div(&mut n, 100 * 1000 * 1000);
            buf = put_dec_full8(buf, rem as u32);
        }
        if n >= 100 * 1000 * 1000 {
            let rem = do_div(&mut n, 100 * 1000 * 1000);
            buf = put_dec_full8(buf, rem as u32);
        }
        put_dec_trunc8(buf, n as u32)
    }
}

/// `num_to_str` — exact including the num <= 9 special case, size/width
/// overflow returns, space-padding loop, and reversed copy.
#[export]
#[inline(never)]
pub unsafe extern "C" fn num_to_str(
    buf: *mut c_char,
    size: i32,
    num: u64,
    width: u32,
) -> i32 {
    unsafe {
        let mut tmp = [0u8; 24];
        let tmp_ptr = tmp.as_mut_ptr() as *mut c_char;

        let len: usize;
        if num <= 9 {
            tmp[0] = b'0' + num as u8;
            len = 1;
        } else {
            len = put_dec(tmp_ptr, num) as usize - tmp_ptr as usize;
        }

        // exact C usual-conversion semantics: `len > size` compares int vs
        // int (signed); `width > size` compares unsigned vs int — size
        // bit-converts to unsigned, so negative size becomes huge positive
        if len as i32 > size || width > size as u32 {
            return 0;
        }

        let mut width = width as usize;
        if width > len {
            width -= len;
            let mut idx = 0;
            while idx < width {
                *buf.add(idx) = b' ' as c_char;
                idx += 1;
            }
        } else {
            width = 0;
        }

        let mut idx = 0;
        while idx < len {
            *buf.add(idx + width) = tmp[len - idx - 1] as c_char;
            idx += 1;
        }

        (len + width) as i32
    }
}
