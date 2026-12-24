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

// ---------------------------------------------------------------------------
// printf_spec, format flags, number() core (upstream 419-585)
// ---------------------------------------------------------------------------

// format flags — exact upstream values with semantic constraints noted
pub(crate) const SIGN: u8 = 1; // unsigned/signed
pub(crate) const LEFT: u8 = 2; // left justified
pub(crate) const PLUS: u8 = 4; // show plus
pub(crate) const SPACE: u8 = 8; // space if plus
pub(crate) const ZEROPAD: u8 = 16; // pad with zero, must be 16 == '0' - ' '
pub(crate) const SMALL: u8 = 32; // lowercase hex (must be 32 == 0x20)
pub(crate) const SPECIAL: u8 = 64; // prefix hex "0x", octal "0"

const _: () = assert!(ZEROPAD == b'0' - b' ');
const _: () = assert!(SMALL == (b'a' ^ b'A'));

pub(crate) const FIELD_WIDTH_MAX: i32 = (1 << 23) - 1;
pub(crate) const PRECISION_MAX: i32 = (1 << 15) - 1;

/// `struct printf_spec` — exact upstream packed layout, static_assert
/// size 8. Fields are copied to locals at use sites per upstream practice;
/// packed-field references are never materialized.
#[repr(C, packed)]
#[derive(Copy, Clone)]
pub(crate) struct PrintfSpec {
    pub(crate) flags: u8,   // flags to number()
    pub(crate) base: u8,    // number base, 8, 10 or 16 only
    pub(crate) precision: i16, // # of digits/chars
    pub(crate) field_width: i32, // width of output field
}
const _: () = assert!(core::mem::size_of::<PrintfSpec>() == 8);

#[allow(improper_ctypes)]
unsafe extern "C" {
    /// Uppercase hex digit table — migration-defined in hexdump_rust.rs
    /// (no_mangle exact type); bindgen declares the incomplete-array form
    /// which Rust cannot index — declared here with the exact object type.
    static hex_asc_upper: [u8; 17];
}

/// `number` — the formatting core, exact transcription. All padding loops
/// preserve the upstream pre-decrement iteration (off-by-one semantics
/// included: `--field_width >= 0` iterates field_width+1 decrements worth
/// of body executions only while the pre-decremented value stays >= 0).
unsafe fn number(buf: *mut c_char, end: *mut c_char, mut num: u64, spec: PrintfSpec) -> *mut c_char {
    unsafe {
        // put_dec requires 2-byte alignment of the buffer
        let mut tmp = [0u8; 24];
        let locase: u8;
        let mut sign: u8 = 0;
        let need_pfx = (spec.flags & SPECIAL) != 0 && spec.base != 10;
        let mut i: i32;
        let is_zero = num == 0;
        let mut field_width: i32 = spec.field_width;
        let mut precision: i32 = spec.precision as i32;

        // locase = 0 or 0x20. ORing digits or letters with 'locase'
        // produces same digits or (maybe lowercased) letters
        locase = spec.flags & SMALL;
        let mut flags = spec.flags;
        if flags & LEFT != 0 {
            flags &= !ZEROPAD;
        }
        if flags & SIGN != 0 {
            if (num as i64) < 0 {
                sign = b'-';
                num = (num as i64).wrapping_neg() as u64;
                field_width -= 1;
            } else if flags & PLUS != 0 {
                sign = b'+';
                field_width -= 1;
            } else if flags & SPACE != 0 {
                sign = b' ';
                field_width -= 1;
            }
        }
        if need_pfx {
            if spec.base == 16 {
                field_width -= 2;
            } else if !is_zero {
                field_width -= 1;
            }
        }

        // generate full string in tmp[], in reverse order
        i = 0;
        let hex_base = hex_asc_upper.as_ptr();
        if num < spec.base as u64 {
            tmp[i as usize] = *hex_base.add(num as usize) | locase;
            i += 1;
        } else if spec.base != 10 {
            // 8 or 16
            let mask = (spec.base as u64) - 1;
            let shift = if spec.base == 16 { 4 } else { 3 };
            loop {
                tmp[i as usize] = *hex_base.add((num as u8 & mask as u8) as usize) | locase;
                i += 1;
                num >>= shift;
                if num == 0 {
                    break;
                }
            }
        } else {
            // base 10
            let tmp_ptr = tmp.as_mut_ptr() as *mut c_char;
            i = (put_dec(tmp_ptr, num) as usize - tmp_ptr as usize) as i32;
        }

        // printing 100 using %2d gives "100", not "00"
        if i > precision {
            precision = i;
        }
        // leading space padding
        field_width -= precision;
        let mut buf = buf;
        if flags & (ZEROPAD | LEFT) == 0 {
            loop {
                field_width -= 1;
                if field_width < 0 {
                    break;
                }
                if buf < end {
                    *buf = b' ' as c_char;
                }
                buf = buf.add(1);
            }
        }
        // sign
        if sign != 0 {
            if buf < end {
                *buf = sign as c_char;
            }
            buf = buf.add(1);
        }
        // "0x" / "0" prefix
        if need_pfx {
            if spec.base == 16 || !is_zero {
                if buf < end {
                    *buf = b'0' as c_char;
                }
                buf = buf.add(1);
            }
            if spec.base == 16 {
                if buf < end {
                    *buf = (b'X' | locase) as c_char;
                }
                buf = buf.add(1);
            }
        }
        // zero or space padding
        if flags & LEFT == 0 {
            let c = (b' ' + (flags & ZEROPAD)) as c_char;
            loop {
                field_width -= 1;
                if field_width < 0 {
                    break;
                }
                if buf < end {
                    *buf = c;
                }
                buf = buf.add(1);
            }
        }
        // hmm even more zero padding?
        loop {
            precision -= 1;
            if i > precision {
                break;
            }
            if buf < end {
                *buf = b'0' as c_char;
            }
            buf = buf.add(1);
        }
        // actual digits of result
        loop {
            i -= 1;
            if i < 0 {
                break;
            }
            if buf < end {
                *buf = tmp[i as usize] as c_char;
            }
            buf = buf.add(1);
        }
        // trailing space padding
        loop {
            field_width -= 1;
            if field_width < 0 {
                break;
            }
            if buf < end {
                *buf = b' ' as c_char;
            }
            buf = buf.add(1);
        }

        buf
    }
}

// ---------------------------------------------------------------------------
// move_right / widen_string / string family (upstream 593-720)
// ---------------------------------------------------------------------------

#[allow(improper_ctypes)]
unsafe extern "C" {
    fn memset(s: *mut c_void, c: i32, n: usize) -> *mut c_void;
    fn memmove(dest: *mut c_void, src: *const c_void, count: usize) -> *mut c_void;
    fn errname(err: i32) -> *const c_char;
}

/// `move_right` — exact: nowhere-to-put guard, size<=spaces fill,
/// len clamp, memmove, space fill.
unsafe fn move_right(buf: *mut c_char, end: *mut c_char, len: u32, spaces: u32) {
    unsafe {
        if buf >= end {
            // nowhere to put anything
            return;
        }
        let size = end as usize - buf as usize;
        if size <= spaces as usize {
            memset(buf as *mut c_void, b' ' as i32, size);
            return;
        }
        let mut len = len as usize;
        if len != 0 {
            if len > size - spaces as usize {
                len = size - spaces as usize;
            }
            memmove(
                buf.add(spaces as usize) as *mut c_void,
                buf as *const c_void,
                len,
            );
        }
        memset(buf as *mut c_void, b' ' as i32, spaces as usize);
    }
}

/// `widen_string` — exact: early return on fit, move_right for right
/// justification, post-decrement space loop for left.
unsafe fn widen_string(buf: *mut c_char, n: i32, end: *mut c_char, spec: PrintfSpec) -> *mut c_char {
    unsafe {
        let mut buf = buf;
        if n >= spec.field_width {
            // upstream likely() — behavior identical
            return buf;
        }
        // we want to pad the sucker
        let mut spaces: u32 = (spec.field_width - n) as u32;
        if spec.flags & LEFT == 0 {
            move_right(buf.sub(n as usize), end, n as u32, spaces);
            return buf.add(spaces as usize);
        }
        loop {
            let cur = spaces;
            spaces = spaces.wrapping_sub(1);
            if cur == 0 {
                break;
            }
            if buf < end {
                *buf = b' ' as c_char;
            }
            buf = buf.add(1);
        }
        buf
    }
}

/// `string_nocheck` — exact including the post-decrement precision loop:
/// precision -1 scans until NUL by design (lim never compares equal to
/// zero on the unlimited path before the terminator).
unsafe fn string_nocheck(buf: *mut c_char, end: *mut c_char, s: *const c_char, spec: PrintfSpec) -> *mut c_char {
    unsafe {
        let mut len: i32 = 0;
        let mut lim: i32 = spec.precision as i32;
        let mut buf = buf;
        let mut s = s;
        loop {
            let cur = lim;
            lim = lim.wrapping_sub(1);
            if cur == 0 {
                break;
            }
            let c = *s;
            s = s.add(1);
            if c == 0 {
                break;
            }
            if buf < end {
                *buf = c;
            }
            buf = buf.add(1);
            len += 1;
        }
        widen_string(buf, len, end, spec)
    }
}

/// `err_ptr` — exact: symbolic errname fallback to signed decimal.
unsafe fn err_ptr(buf: *mut c_char, end: *mut c_char, ptr: *mut c_void, mut spec: PrintfSpec) -> *mut c_char {
    unsafe {
        let err = ptr as isize as i32;
        let sym = errname(err);
        if !sym.is_null() {
            return string_nocheck(buf, end, sym, spec);
        }
        // Somebody passed ERR_PTR(-1234) or some other non-existing
        // Efoo — fall back to decimal representation
        spec.flags |= SIGN;
        spec.base = 10;
        // exact C conversion: int -> unsigned long long sign-extends
        number(buf, end, err as i64 as u64, spec)
    }
}

/// `error_string` — exact: the insane-message hard limit.
unsafe fn error_string(buf: *mut c_char, end: *mut c_char, s: *const c_char, mut spec: PrintfSpec) -> *mut c_char {
    unsafe {
        // Hard limit to avoid a completely insane messages
        if spec.precision == -1 {
            spec.precision = (2 * core::mem::size_of::<*const c_void>()) as i16;
        }
        string_nocheck(buf, end, s, spec)
    }
}

/// `check_pointer_msg` — exact. PAGE_SIZE bound plus IS_ERR_VALUE
/// composition (unsigned comparison against -MAX_ERRNO).
unsafe fn check_pointer_msg(ptr: *const c_void) -> *const c_char {
    {
        if ptr.is_null() {
            return b"(null)\0".as_ptr() as *const c_char;
        }
        let uptr = ptr as usize;
        // IS_ERR_VALUE(x): x >= (unsigned long)-MAX_ERRNO
        if uptr < bindings::PAGE_SIZE as usize || uptr >= (0usize).wrapping_sub(bindings::MAX_ERRNO as usize) {
            return b"(efault)\0".as_ptr() as *const c_char;
        }
        core::ptr::null()
    }
}

/// `check_pointer` — exact: error-string substitution returns -EFAULT.
unsafe fn check_pointer(buf: *mut *mut c_char, end: *mut c_char, ptr: *const c_void, spec: PrintfSpec) -> i32 {
    unsafe {
        let err_msg = check_pointer_msg(ptr);
        if !err_msg.is_null() {
            *buf = error_string(*buf, end, err_msg, spec);
            return -(bindings::EFAULT as i32);
        }
        0
    }
}
