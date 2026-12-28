// SPDX-License-Identifier: GPL-2.0-only
//!
//! Pure-Rust migration of `lib/vsprintf.c` (Linux 7.3.7).
//!
//! Implements the complete kernel printf and scanf engines: the simple_strto*
//! parser family, put_dec decimal machinery, the number/string formatting
//! core, the full `%p` extended-format dispatch zoo (symbol/resource/bitmap/
//! MAC/IP/escaped/uuid/fourcc/time/flags/fwnode handlers), pointer hashing
//! with the preempt/RCU/credential-gated restricted_pointer composition,
//! format_decode and the exported vsnprintf/vscnprintf/snprintf/scnprintf/
//! vsprintf/sprintf entry family, the binary-printf pair (config-gated), and
//! the complete vsscanf/sscanf scan engine. Variadic consumption uses the
//! stable, ABI-compatible `core::ffi::VaList` representation exactly per the
//! validated kasprintf migration precedent. There is no C implementation
//! fallback and no C export shim.
//!
//! Config resolution for this build (x86-64, exact upstream behavior):
//! - CONFIG_OF unset: device_node_string reduces to its error path
//! - CONFIG_HAVE_CLK unset: clock() reduces to its error path
//! - CONFIG_BLOCK unset: bdev_name and its dispatch case compile out
//! - CONFIG_BINARY_PRINTF unset: vbin_printf/bstr_printf not exported
//! - CONFIG_HAVE_FUNCTION_DESCRIPTORS unset: dereference_symbol_descriptor
//!   is the identity function
//! - put_dec_full4/helper4 are 32-bit-only and do not exist in this build
#![allow(non_snake_case)]
#![allow(dead_code)]

// crate-root log prefix required by the kernel print macros (asn1 precedent)
#[allow(non_upper_case_globals)]
const __LOG_PREFIX: &[u8] = b"\0";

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
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn simple_strntoull(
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
            cp = cp.wrapping_add((rv & !KSTRTOX_OVERFLOW) as usize);
        } else {
            // Field too short for prefix + digit, skip over without converting
            cp = startp.wrapping_add(max_chars);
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
            return (simple_strtoul(cp.wrapping_add(1), endp, base) as isize).wrapping_neg() as kernel::ffi::c_long;
        }
        simple_strtoul(cp, endp, base) as kernel::ffi::c_long
    }
}

/// `simple_strntoll` — exact: the documented max_chars edge semantics.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn simple_strntoll(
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
            return ((simple_strntoull(cp.wrapping_add(1), endp, base, max_chars - 1) as i64).wrapping_neg()) as kernel::ffi::c_longlong;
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
            *s = (*s).wrapping_add(1);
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
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn put_dec_trunc8(buf: *mut c_char, mut r: u32) -> *mut c_char {
    unsafe {
        let mut buf = buf;
        if r >= 100 {
            let q1 = ((r as u64 * 0x28f5c29u64) >> 32) as u32;
            write_decpair(buf, r - 100 * q1);
            buf = buf.wrapping_add(2);

            if q1 >= 100 {
                let r2 = ((q1 as u64 * 0x28f5c29u64) >> 32) as u32;
                write_decpair(buf, q1 - 100 * r2);
                buf = buf.wrapping_add(2);

                if r2 >= 100 {
                    let q3 = (r2 * 0x147b) >> 19;
                    write_decpair(buf, r2 - 100 * q3);
                    buf = buf.wrapping_add(2);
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
        buf = buf.wrapping_add(if r < 10 { 1 } else { 2 });
        buf
    }
}

/// `put_dec_full8` — exact: four unconditional pair writes, 0 <= r < 10^8.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn put_dec_full8(buf: *mut c_char, r: u32) -> *mut c_char {
    unsafe {
        let mut buf = buf;
        let q = ((r as u64 * 0x28f5c29u64) >> 32) as u32;
        write_decpair(buf, r - 100 * q);
        buf = buf.wrapping_add(2);

        let r2 = ((q as u64 * 0x28f5c29u64) >> 32) as u32;
        write_decpair(buf, q - 100 * r2);
        buf = buf.wrapping_add(2);

        let q3 = (r2 * 0x147b) >> 19;
        write_decpair(buf, r2 - 100 * q3);
        buf = buf.wrapping_add(2);

        write_decpair(buf, q3);
        buf = buf.wrapping_add(2);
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
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn put_dec(buf: *mut c_char, mut n: u64) -> *mut c_char {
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
                *buf.wrapping_add(idx) = b' ' as c_char;
                idx += 1;
            }
        } else {
            width = 0;
        }

        let mut idx = 0;
        while idx < len {
            *buf.wrapping_add(idx + width) = tmp[len - idx - 1] as c_char;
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
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn number(buf: *mut c_char, end: *mut c_char, mut num: u64, spec: PrintfSpec) -> *mut c_char {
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
            tmp[i as usize] = *hex_base.wrapping_add(num as usize) | locase;
            i += 1;
        } else if spec.base != 10 {
            // 8 or 16
            let mask = (spec.base as u64) - 1;
            let shift = if spec.base == 16 { 4 } else { 3 };
            loop {
                tmp[i as usize] = *hex_base.wrapping_add((num as u8 & mask as u8) as usize) | locase;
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
                buf = buf.wrapping_add(1);
            }
        }
        // sign
        if sign != 0 {
            if buf < end {
                *buf = sign as c_char;
            }
            buf = buf.wrapping_add(1);
        }
        // "0x" / "0" prefix
        if need_pfx {
            if spec.base == 16 || !is_zero {
                if buf < end {
                    *buf = b'0' as c_char;
                }
                buf = buf.wrapping_add(1);
            }
            if spec.base == 16 {
                if buf < end {
                    *buf = (b'X' | locase) as c_char;
                }
                buf = buf.wrapping_add(1);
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
                buf = buf.wrapping_add(1);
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
            buf = buf.wrapping_add(1);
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
            buf = buf.wrapping_add(1);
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
            buf = buf.wrapping_add(1);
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
                buf.wrapping_add(spaces as usize) as *mut c_void,
                buf as *const c_void,
                len,
            );
        }
        memset(buf as *mut c_void, b' ' as i32, spaces as usize);
    }
}

/// `widen_string` — exact: early return on fit, move_right for right
/// justification, post-decrement space loop for left.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn widen_string(buf: *mut c_char, n: i32, end: *mut c_char, spec: PrintfSpec) -> *mut c_char {
    unsafe {
        let mut buf = buf;
        if n >= spec.field_width {
            // upstream likely() — behavior identical
            return buf;
        }
        // we want to pad the sucker
        let mut spaces: u32 = (spec.field_width - n) as u32;
        if spec.flags & LEFT == 0 {
            move_right(buf.wrapping_sub(n as usize), end, n as u32, spaces);
            return buf.wrapping_add(spaces as usize);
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
            buf = buf.wrapping_add(1);
        }
        buf
    }
}

/// `string_nocheck` — exact including the post-decrement precision loop:
/// precision -1 scans until NUL by design (lim never compares equal to
/// zero on the unlimited path before the terminator).
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn string_nocheck(buf: *mut c_char, end: *mut c_char, s: *const c_char, spec: PrintfSpec) -> *mut c_char {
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
            s = s.wrapping_add(1);
            if c == 0 {
                break;
            }
            if buf < end {
                *buf = c;
            }
            buf = buf.wrapping_add(1);
            len += 1;
        }
        widen_string(buf, len, end, spec)
    }
}

/// errname — CONFIG_SYMBOLIC_ERRNAME unset in this build: the upstream
/// header inline returns NULL exactly, so the decimal fallback always runs.
#[inline(always)]
fn errname(_err: i32) -> *const c_char {
    core::ptr::null()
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
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn check_pointer(buf: *mut *mut c_char, end: *mut c_char, ptr: *const c_void, spec: PrintfSpec) -> i32 {
    unsafe {
        let err_msg = check_pointer_msg(ptr);
        if !err_msg.is_null() {
            *buf = error_string(*buf, end, err_msg, spec);
            return -(bindings::EFAULT as i32);
        }
        0
    }
}

// ---------------------------------------------------------------------------
// pointer_string + ptr-key hashing + ptr_to_id/default_pointer
// (upstream 722-850). Composition decisions documented inline.
// ---------------------------------------------------------------------------

/// `string` — exact: check_pointer gate then string_nocheck.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn string(buf: *mut c_char, end: *mut c_char, s: *const c_char, spec: PrintfSpec) -> *mut c_char {
    unsafe {
        let mut buf = buf;
        if check_pointer(&mut buf, end, s as *const c_void, spec) != 0 {
            return buf;
        }
        string_nocheck(buf, end, s, spec)
    }
}

/// `pointer_string` — exact: base 16 small, width default 2*sizeof(ptr)
/// with zeropad.
unsafe fn pointer_string(buf: *mut c_char, end: *mut c_char, ptr: *const c_void, mut spec: PrintfSpec) -> *mut c_char {
    unsafe {
        spec.base = 16;
        spec.flags |= SMALL;
        if spec.field_width == -1 {
            spec.field_width = (2 * core::mem::size_of::<*const c_void>()) as i32;
            spec.flags |= ZEROPAD;
        }
        number(buf, end, ptr as usize as u64, spec)
    }
}

// Make pointers available for printing early in the boot sequence.
// __ro_after_init composition: mutable statics behind unsafe access,
// matching upstream lifetime (written only during init/param parsing).
static mut DEBUG_BOOT_WEAK_HASH: i32 = 0;

static mut FILLED_RANDOM_PTR_KEY: bool = false;
static mut PTR_KEY: bindings::siphash_key_t = bindings::siphash_key_t { key: [0; 2] };

#[allow(improper_ctypes)]
unsafe extern "C" {
    fn get_random_bytes(buf: *mut c_void, len: usize);
    fn siphash_1u64(first: u64, key: *const bindings::siphash_key_t) -> u64;
}

/// WRITE_ONCE composition — volatile write, exact kernel semantics.
#[inline(always)]
unsafe fn write_once_bool(slot: *mut bool, val: bool) {
    unsafe { core::ptr::write_volatile(slot, val) }
}

/// READ_ONCE composition — volatile read.
#[inline(always)]
unsafe fn read_once_bool(slot: *const bool) -> bool {
    unsafe { core::ptr::read_volatile(slot) }
}

/// smp_wmb/smp_rmb composition — on x86-64 these are compiler barriers
/// (TSO hardware ordering); upstream asm barrier() transcribed as
/// compiler_fence. Exact architectural semantics.
#[inline(always)]
fn smp_wmb() {
    core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::SeqCst);
}
#[inline(always)]
fn smp_rmb() {
    core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::SeqCst);
}

/// `fill_ptr_key` — exact notifier callback.
unsafe extern "C" fn fill_ptr_key(
    _nb: *mut bindings::notifier_block,
    _action: kernel::ffi::c_ulong,
    _data: *mut c_void,
) -> i32 {
    unsafe {
        get_random_bytes(
            core::ptr::addr_of_mut!(PTR_KEY) as *mut c_void,
            core::mem::size_of::<bindings::siphash_key_t>(),
        );
        // Pairs with smp_rmb() before reading ptr_key
        smp_wmb();
        write_once_bool(core::ptr::addr_of_mut!(FILLED_RANDOM_PTR_KEY), true);
        0 // NOTIFY_DONE
    }
}

/// `hash_long` composition — x86-64: hash_64_generic = multiply by
/// GOLDEN_RATIO_64 (wrapping) and take the high bits.
#[inline(always)]
fn hash_long(val: u64, bits: u32) -> u64 {
    (val.wrapping_mul(bindings::GOLDEN_RATIO_64) >> (64 - bits)) as u32 as u64
}

/// `__ptr_to_hashval` — exact CONFIG_64BIT branch: siphash masked to 32
/// bits. Returns -EBUSY when the key is unfilled.
unsafe fn __ptr_to_hashval(ptr: *const c_void, hashval_out: *mut u64) -> i32 {
    unsafe {
        if !read_once_bool(core::ptr::addr_of!(FILLED_RANDOM_PTR_KEY)) {
            return -(bindings::EBUSY as i32);
        }
        // Pairs with smp_wmb() after writing ptr_key
        smp_rmb();
        // CONFIG_64BIT branch
        let mut hashval = siphash_1u64(ptr as u64, core::ptr::addr_of!(PTR_KEY));
        // Mask off the first 32 bits — explicit address modification,
        // 32 bits is plenty for a unique ID
        hashval &= 0xffffffff;
        *hashval_out = hashval;
        0
    }
}

/// `ptr_to_hashval` — exported pass-through, exact.
#[export]
#[inline(never)]
pub unsafe extern "C" fn ptr_to_hashval(ptr: *const c_void, hashval_out: *mut kernel::ffi::c_ulong) -> i32 {
    unsafe { __ptr_to_hashval(ptr, hashval_out as *mut u64) }
}

/// `ptr_to_id` — exact: IS_ERR_OR_NULL passthrough, weak-hash debug path,
/// unready-key error string, otherwise hashed pointer_string.
unsafe fn ptr_to_id(buf: *mut c_char, end: *mut c_char, ptr: *const c_void, mut spec: PrintfSpec) -> *mut c_char {
    unsafe {
        // sizeof(ptr) == 8 on x86-64
        let str8 = b"(____ptrval____)\0".as_ptr() as *const c_char;
        let mut hashval: u64 = 0;

        // Print the real pointer value for NULL and error pointers,
        // as they are not actual addresses
        let uptr = ptr as usize;
        let is_err_or_null = ptr.is_null() || uptr >= (0usize).wrapping_sub(bindings::MAX_ERRNO as usize);
        if is_err_or_null {
            return pointer_string(buf, end, ptr, spec);
        }

        // When debugging early boot use non-cryptographically secure hash
        if core::ptr::addr_of!(DEBUG_BOOT_WEAK_HASH).read_volatile() != 0 {
            hashval = hash_long(uptr as u64, 32);
            return pointer_string(buf, end, hashval as *const c_void, spec);
        }

        let ret = __ptr_to_hashval(ptr, &mut hashval);
        if ret != 0 {
            spec.field_width = (2 * core::mem::size_of::<*const c_void>()) as i32;
            // string length must be less than default_width
            return error_string(buf, end, str8, spec);
        }

        pointer_string(buf, end, hashval as *const c_void, spec)
    }
}

/// no_hash_pointers — upstream static __ro_after_init, written by the
/// early param / initcall path (transcribed with the init machinery).
/// `no_hash_pointers` — exact upstream global (`bool`, __ro_after_init),
/// exported FOR_MODULES printf_kunit.
#[no_mangle]
pub static mut no_hash_pointers: bool = false;

/// `default_pointer` — exact: hash unless no_hash_pointers.
unsafe fn default_pointer(buf: *mut c_char, end: *mut c_char, ptr: *const c_void, spec: PrintfSpec) -> *mut c_char {
    unsafe {
        // default is to _not_ leak addresses, so hash before printing,
        // unless no_hash_pointers is specified on the command line
        if core::ptr::addr_of!(no_hash_pointers).read_volatile() {
            return pointer_string(buf, end, ptr, spec);
        }
        ptr_to_id(buf, end, ptr, spec)
    }
}

// ---------------------------------------------------------------------------
// preempt-count machinery + restricted_pointer (upstream 852-900)
//
// COMPOSITION NOTES:
// - x86-64 preempt_count: per-cpu __preempt_count read via %gs segment —
//   transcribed as exact asm matching the kernel's own emission
//   (objdump-verified: mov %gs:0x0(%rip),%rax with R_X86_64_PC32 relocation,
//   byte-identical encoding to kernel C per-cpu accesses).
// - PREEMPT_NEED_RESCHED is the MSB (inverted need-resched); preempt_count()
//   masks it off per upstream.
// - Bit layout exact: SOFTIRQ_MASK=0xff00 (bits 8-15), SOFTIRQ_OFFSET=0x100,
//   HARDIRQ_MASK=0x0f000000 (bits 24-27), NMI_MASK=0xf0000000 (bits 28-31,
//   NMI_BITS=4 with CONFIG_HAS_SEPARATE_PREEMPT_RESCHED_BITS=y).
// - CONFIG_MULTIUSER is UNSET in this build: has_capability_noaudit is the
//   capability.h header stub returning true — transcribed as the constant,
//   documented here. uid_eq/gid_eq remain genuine cred field comparisons.
// ---------------------------------------------------------------------------

/// raw per-cpu u64 read — exact x86-64 emission form.
macro_rules! raw_cpu_read64 {
    ($sym:literal) => {{
        let val: u64;
        core::arch::asm!(
            concat!("movq %gs:", $sym, "(%rip), {out}"),
            out = out(reg) val,
            options(nostack, att_syntax),
        );
        val
    }};
}

const PREEMPT_NEED_RESCHED: u64 = !(u64::MAX >> 1); // MSB

/// `preempt_count` — exact: per-cpu read with the need-resched bit masked.
#[inline(always)]
unsafe fn preempt_count() -> u32 {
    let raw = unsafe { raw_cpu_read64!("__preempt_count") };
    (raw & !PREEMPT_NEED_RESCHED) as u32
}

const NMI_MASK: u32 = 0xf << 28;
const HARDIRQ_MASK: u32 = 0xf << 24;
const SOFTIRQ_MASK: u32 = 0xff << 8;
const SOFTIRQ_OFFSET: u32 = 1 << 8;

#[inline(always)]
unsafe fn in_nmi() -> u32 {
    unsafe { preempt_count() & NMI_MASK }
}
#[inline(always)]
unsafe fn in_hardirq() -> u32 {
    unsafe { preempt_count() & HARDIRQ_MASK }
}
#[inline(always)]
unsafe fn in_serving_softirq() -> u32 {
    unsafe { preempt_count() & SOFTIRQ_MASK & SOFTIRQ_OFFSET }
}

/// `current` — per-cpu current_task read, exact x86-64 composition.
#[inline(always)]
unsafe fn current_task() -> *mut bindings::task_struct {
    unsafe { raw_cpu_read64!("current_task") as *mut bindings::task_struct }
}

/// `current_cred` — rcu_dereference_protected(current->cred, 1) composes
/// to a READ_ONCE of the cred pointer (non-PROVE_RCU build).
#[inline(always)]
unsafe fn current_cred() -> *const bindings::cred {
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*current_task()).cred) as *const *const bindings::cred) }
}

/// `uid_eq`/`gid_eq` — exact header inline: kuid_t/kgid_t val comparison.
#[inline(always)]
fn uid_eq(left: bindings::kuid_t, right: bindings::kuid_t) -> bool {
    left.val == right.val
}
#[inline(always)]
fn gid_eq(left: bindings::kgid_t, right: bindings::kgid_t) -> bool {
    left.val == right.val
}

/// kptr_restrict — upstream `int kptr_restrict __read_mostly` with
/// EXPORT_SYMBOL_FOR_MODULES(kptr_restrict, "printf_kunit"). Transcribed
/// as exported mutable static; the export wiring completes at integration.
#[no_mangle]
pub static mut kptr_restrict: i32 = 0;

/// `restricted_pointer` — exact transcription. CONFIG_MULTIUSER=n stub
/// semantics documented above: the capability predicate is constant true,
/// so `!has_capability_noaudit(...)` is false; the uid/gid comparisons
/// remain live exactly as upstream.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn restricted_pointer(buf: *mut c_char, end: *mut c_char, ptr: *const c_void, mut spec: PrintfSpec) -> *mut c_char {
    unsafe {
        let mut ptr = ptr;
        match core::ptr::read_volatile(core::ptr::addr_of!(kptr_restrict)) {
            0 => {
                // Handle as %p, hash and do _not_ leak addresses
                return default_pointer(buf, end, ptr, spec);
            }
            1 => {
                // kptr_restrict==1 cannot be used in IRQ context because
                // its test for CAP_SYSLOG would be meaningless
                if in_hardirq() != 0 || in_serving_softirq() != 0 || in_nmi() != 0 {
                    if spec.field_width == -1 {
                        spec.field_width = (2 * core::mem::size_of::<*const c_void>()) as i32;
                    }
                    return error_string(buf, end, b"pK-error\0".as_ptr() as *const c_char, spec);
                }

                // Only print the real pointer value if the current process
                // has CAP_SYSLOG and is running with the same credentials
                // it started with.
                let cred = current_cred();
                let cap_ok = true; // has_capability_noaudit — CONFIG_MULTIUSER=n header stub
                if !cap_ok
                    || !uid_eq((*cred).euid, (*cred).uid)
                    || !gid_eq((*cred).egid, (*cred).gid)
                {
                    ptr = core::ptr::null();
                }
            }
            _ => {
                // case 2 / default: always print 0's for %pK
                ptr = core::ptr::null();
            }
        }

        pointer_string(buf, end, ptr, spec)
    }
}

// ---------------------------------------------------------------------------
// preempt/RCU machinery + dentry_name/file_dentry_name/bdev_name
// (upstream 902-985)
//
// COMPOSITION NOTES:
// - preempt_disable/enable exact for CONFIG_PREEMPTION=y x86-64:
//   inc/dec are per-cpu RMW on __preempt_count; dec-and-test uses the
//   zero flag exactly as upstream GEN_UNARY_RMWcc (decq + setz).
//   __preempt_schedule is the inline-asm call to preempt_schedule_thunk
//   exactly (x86 composition, object-verified batch 0210).
//   barrier() = compiler_fence exact.
// - rcu_read_lock/unlock for TREE_RCU non-PREEMPT_RCU: preempt_disable/
//   enable with RCU_STRICT_GRACE_PERIOD unset (no strict unlock call).
// ---------------------------------------------------------------------------

#[allow(improper_ctypes)]
unsafe extern "C" {
    fn strlen(s: *const core::ffi::c_char) -> usize;
}

/// compiler barrier — exact upstream barrier().
#[inline(always)]
fn barrier() {
    core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::SeqCst);
}

/// `preempt_count_inc` — exact per-cpu increment RMW.
#[inline(always)]
unsafe fn preempt_count_inc() {
    unsafe {
        core::arch::asm!(
            "addq $1, %gs:__preempt_count(%rip)",
            options(nostack, att_syntax),
        );
    }
}

/// `preempt_count_dec_and_test` — exact GEN_UNARY_RMWcc composition:
//  decq the per-cpu counter, capture the zero flag. Upstream's inverted
//  need-resched design makes zero mean "count zero AND resched needed".
#[inline(always)]
unsafe fn preempt_count_dec_and_test() -> bool {
    let zf: u8;
    unsafe {
        core::arch::asm!(
            "decq %gs:__preempt_count(%rip)",
            "setz {zf}",
            zf = out(reg_byte) zf,
            options(nostack, att_syntax),
        );
    }
    zf != 0
}

/// `preempt_disable` — exact.
#[inline(always)]
unsafe fn preempt_disable() {
    unsafe {
        preempt_count_inc();
        barrier();
    }
}

/// `preempt_enable` — exact CONFIG_PREEMPTION composition.
#[inline(always)]
unsafe fn preempt_enable() {
    unsafe {
        barrier();
        if preempt_count_dec_and_test() {
            // exact x86 composition: asm volatile("call
            // preempt_schedule_thunk" : ASM_CALL_CONSTRAINT) — the
            // thunk carries the asm-level calling discipline; a plain
            // extern-call to preempt_schedule is object-level divergent
            // (batch-0210 ground-truth find).
            core::arch::asm!("call preempt_schedule_thunk", options(att_syntax));
        }
    }
}

/// `rcu_read_lock`/`rcu_read_unlock` — exact non-PREEMPT_RCU composition.
#[inline(always)]
unsafe fn rcu_read_lock() {
    unsafe { preempt_disable() }
}
#[inline(always)]
unsafe fn rcu_read_unlock() {
    unsafe {
        // CONFIG_RCU_STRICT_GRACE_PERIOD unset — no strict unlock call
        preempt_enable()
    }
}

/// `dentry_name` — exact transcription: depth-parse, rcu-protected parent
/// walk with READ_ONCE, the root self-parent break, precision-bounded
/// reverse emit with '/' substitution.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn dentry_name(
    buf: *mut c_char,
    end: *mut c_char,
    mut d: *const bindings::dentry,
    spec: PrintfSpec,
    fmt: *const c_char,
) -> *mut c_char {
    unsafe {
        let mut array: [*const c_char; 4] = [core::ptr::null(); 4];
        let depth: i32;
        let mut buf = buf;

        match *fmt.wrapping_add(1) as u8 {
            b'2' | b'3' | b'4' => depth = (*fmt.wrapping_add(1) as u8 - b'0') as i32,
            _ => depth = 1,
        }

        rcu_read_lock();
        let mut i: i32 = 0;
        let mut p: *const bindings::dentry;
        loop {
            if check_pointer(&mut buf, end, d as *const c_void, spec) != 0 {
                rcu_read_unlock();
                return buf;
            }

            p = core::ptr::read_volatile(core::ptr::addr_of!((*d).d_parent) as *const *mut bindings::dentry) as *const bindings::dentry;
            // d_name is a qstr member — access its name field exactly
            array[i as usize] = core::ptr::read_volatile(core::ptr::addr_of!((*d).__bindgen_anon_1.d_name.name) as *const *const u8) as *const c_char;
            if p == d {
                if i != 0 {
                    array[i as usize] = b"\0".as_ptr() as *const c_char;
                }
                i += 1;
                break;
            }
            i += 1;
            d = p;
            if i >= depth {
                break;
            }
        }
        i -= 1;
        let mut s = array[i as usize];
        let mut n: i32 = 0;
        // upstream for(n = 0; n != spec.precision; n++, buf++) — both
        // increments happen at iteration end exactly; the break on the final
        // unwritten NUL skips them, so n counts written characters only
        loop {
            if n == spec.precision as i32 {
                break;
            }
            let mut c = *s as u8;
            s = s.wrapping_add(1);
            if c == 0 {
                if i == 0 {
                    break;
                }
                c = b'/';
                i -= 1;
                s = array[i as usize];
            }
            if buf < end {
                *buf = c as c_char;
            }
            buf = buf.wrapping_add(1);
            n += 1;
        }
        rcu_read_unlock();
        widen_string(buf, n, end, spec)
    }
}

/// `file_dentry_name` — exact.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn file_dentry_name(
    buf: *mut c_char,
    end: *mut c_char,
    f: *const bindings::file,
    spec: PrintfSpec,
    fmt: *const c_char,
) -> *mut c_char {
    unsafe {
        let mut buf = buf;
        if check_pointer(&mut buf, end, f as *const c_void, spec) != 0 {
            return buf;
        }
        dentry_name(buf, end, (*f).__bindgen_anon_1.f_path.dentry, spec, fmt)
    }
}

/// `bdev_name` — exact CONFIG_BLOCK transcription.
/// bdev_is_partition/bdev_partno compose over bd_partno/bd_disk fields.
unsafe fn bdev_name(
    buf: *mut c_char,
    end: *mut c_char,
    bdev: *mut bindings::block_device,
    spec: PrintfSpec,
    _fmt: *const c_char,
) -> *mut c_char {
    unsafe {
        let mut buf = buf;
        if check_pointer(&mut buf, end, bdev as *const c_void, spec) != 0 {
            return buf;
        }

        let hd = (*bdev).bd_disk;
        buf = string(buf, end, (*hd).disk_name.as_ptr(), spec);
        // bdev_partno exact: atomic_read(&__bd_flags) & BD_PARTNO (255,
        // lower 8 bits, assign-once) — 7.3 composition, no struct field
        let partno = core::ptr::read_volatile(core::ptr::addr_of!((*bdev).__bd_flags.counter) as *const i32) & 255;
        // bdev_is_partition: bdev_partno != 0
        if partno != 0 {
            let name_len = strlen((*hd).disk_name.as_ptr() as *const core::ffi::c_char);
            // isdigit exact
            let last = *(*hd).disk_name.as_ptr().wrapping_add(name_len - 1) as u8;
            if (b'0'..=b'9').contains(&last) {
                if buf < end {
                    *buf = b'p' as c_char;
                }
                buf = buf.wrapping_add(1);
            }
            buf = number(buf, end, partno as u64, spec);
        }
        buf
    }
}

// ---------------------------------------------------------------------------
// symbol_string + default specs + hex_range/resource/range/hex/bitmap
// (upstream 986-1297)
// ---------------------------------------------------------------------------

#[allow(improper_ctypes)]
unsafe extern "C" {
    fn sprint_symbol(buffer: *mut c_char, address: kernel::ffi::c_ulong) -> i32;
    fn sprint_symbol_build_id(buffer: *mut c_char, address: kernel::ffi::c_ulong) -> i32;
    fn sprint_symbol_no_offset(buffer: *mut c_char, address: kernel::ffi::c_ulong) -> i32;
    fn sprint_backtrace(buffer: *mut c_char, address: kernel::ffi::c_ulong) -> i32;
    fn sprint_backtrace_build_id(buffer: *mut c_char, address: kernel::ffi::c_ulong) -> i32;
    fn _find_next_bit(addr: *const kernel::ffi::c_ulong, nbits: kernel::ffi::c_ulong, start: kernel::ffi::c_ulong) -> kernel::ffi::c_ulong;
    fn _find_next_zero_bit(addr: *const kernel::ffi::c_ulong, nbits: kernel::ffi::c_ulong, start: kernel::ffi::c_ulong) -> kernel::ffi::c_ulong;
}

/// KSYM_SYMBOL_LEN exact composition:
/// sizeof("%s+%#lx/%#lx [%s %s]") + (KSYM_NAME_LEN-1) + 2*(BITS_PER_LONG*3/10)
/// + (MODULE_NAME_LEN-1) + (BUILD_ID_SIZE_MAX*2) + 1
/// x86-64: 23 + 511 + 38 + 55 + 41 = 668
const KSYM_SYMBOL_LEN: usize = 23 + (512 - 1) + 2 * (64 * 3 / 10) + ((64 - 8) - 1) + (20 * 2) + 1;

/// hex_asc_hi/lo — exact header-inline composition over the migration's
/// lowercase hex table.
#[inline(always)]
unsafe fn hex_asc_hi(byte: u8) -> u8 {
    unsafe { HEX_ASC[(byte >> 4) as usize] }
}
#[inline(always)]
unsafe fn hex_asc_lo(byte: u8) -> u8 {
    unsafe { HEX_ASC[(byte & 0x0f) as usize] }
}
#[allow(improper_ctypes)]
unsafe extern "C" {
    #[link_name = "hex_asc"]
    static HEX_ASC: [u8; 17];
}

/// `symbol_string` — exact CONFIG_KALLSYMS transcription. The 'R' return
/// address extraction composes to identity on x86-64 (no MCSAFE mangling
/// of return addresses) — documented.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn symbol_string(
    buf: *mut c_char,
    end: *mut c_char,
    mut ptr: *mut c_void,
    spec: PrintfSpec,
    fmt: *const c_char,
) -> *mut c_char {
    unsafe {
        let mut sym = [0u8; KSYM_SYMBOL_LEN];
        let symp = sym.as_mut_ptr() as *mut c_char;

        // fmt[1]=='R': __builtin_extract_return_addr — identity on x86-64
        let value = ptr as kernel::ffi::c_ulong;
        let _ = &mut ptr;

        let f0 = *fmt as u8;
        let f1 = *fmt.wrapping_add(1) as u8;
        let f2 = *fmt.wrapping_add(2) as u8;

        if f0 == b'B' && f1 == b'b' {
            sprint_backtrace_build_id(symp, value);
        } else if f0 == b'B' {
            sprint_backtrace(symp, value);
        } else if f0 == b'S' && (f1 == b'b' || (f1 == b'R' && f2 == b'b')) {
            sprint_symbol_build_id(symp, value);
        } else if f0 != b's' {
            sprint_symbol(symp, value);
        } else {
            sprint_symbol_no_offset(symp, value);
        }

        string_nocheck(buf, end, symp, spec)
    }
}

/// Default printf_spec constants — exact upstream initializers.
const DEFAULT_STR_SPEC: PrintfSpec = PrintfSpec { flags: 0, base: 0, precision: -1, field_width: -1 };
const DEFAULT_FLAG_SPEC: PrintfSpec = PrintfSpec { flags: SPECIAL | SMALL, base: 16, precision: -1, field_width: 0 };
const DEFAULT_DEC_SPEC: PrintfSpec = PrintfSpec { flags: 0, base: 10, precision: -1, field_width: 0 };
const DEFAULT_DEC02_SPEC: PrintfSpec = PrintfSpec { flags: ZEROPAD, base: 10, precision: -1, field_width: 2 };
const DEFAULT_DEC04_SPEC: PrintfSpec = PrintfSpec { flags: ZEROPAD, base: 10, precision: -1, field_width: 4 };

/// `special_hex_number` — exact: number() with the special hex spec
/// composition (0x + hex width for the size).
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn special_hex_number(buf: *mut c_char, end: *mut c_char, num: u64, size: i32) -> *mut c_char {
    unsafe {
        let spec = PrintfSpec {
            field_width: 2 + 2 * size, // 0x + hex
            flags: SPECIAL | SMALL | ZEROPAD,
            base: 16,
            precision: -1,
        };
        number(buf, end, num, spec)
    }
}

/// `hex_range` — exact: start, '-' separator only when different, end.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn hex_range(buf: *mut c_char, end: *mut c_char, start_val: u64, end_val: u64, spec: PrintfSpec) -> *mut c_char {
    unsafe {
        let mut buf = number(buf, end, start_val, spec);
        if start_val == end_val {
            return buf;
        }
        if buf < end {
            *buf = b'-' as c_char;
        }
        buf = buf.wrapping_add(1);
        number(buf, end, end_val, spec)
    }
}

/// `resource_size` — exact inline: end - start + 1.
#[inline(always)]
fn resource_size(res: *const bindings::resource) -> u64 {
    unsafe { ((*res).end - (*res).start + 1) as u64 }
}

/// `resource_string` — exact transcription including the decode/raw branch
/// structure and the intermediate sym buffer build.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn resource_string(
    buf: *mut c_char,
    end: *mut c_char,
    res: *mut bindings::resource,
    spec: PrintfSpec,
    fmt: *const c_char,
) -> *mut c_char {
    unsafe {
        const IO_RSRC_PRINTK_SIZE: i32 = 6;
        const MEM_RSRC_PRINTK_SIZE: i32 = 10;
        let io_spec = PrintfSpec { base: 16, field_width: IO_RSRC_PRINTK_SIZE, precision: -1, flags: SPECIAL | SMALL | ZEROPAD };
        let mem_spec = PrintfSpec { base: 16, field_width: MEM_RSRC_PRINTK_SIZE, precision: -1, flags: SPECIAL | SMALL | ZEROPAD };
        let bus_spec = PrintfSpec { base: 16, field_width: 2, precision: -1, flags: SMALL | ZEROPAD };
        let str_spec = PrintfSpec { field_width: -1, precision: 10, flags: LEFT, base: 0 };

        // 32-bit res: 10 chars dec, 10 hex; 64-bit: 20 dec, 18 hex
        const RSRC_BUF_SIZE: usize = 2 * 8 + 4;
        const FLAG_BUF_SIZE: usize = 2 * 4;
        const DECODED_BUF_SIZE: usize = 36; // sizeof("[mem - 64bit pref window disabled]")
        const RAW_BUF_SIZE: usize = 16; // sizeof("[mem - flags 0x]")
        const SYM_SIZE: usize = if 2 * RSRC_BUF_SIZE + DECODED_BUF_SIZE > 2 * RSRC_BUF_SIZE + FLAG_BUF_SIZE + RAW_BUF_SIZE {
            2 * RSRC_BUF_SIZE + DECODED_BUF_SIZE
        } else {
            2 * RSRC_BUF_SIZE + FLAG_BUF_SIZE + RAW_BUF_SIZE
        };

        let mut sym = [0u8; SYM_SIZE];
        let mut p = sym.as_mut_ptr() as *mut c_char;
        let pend = p.wrapping_add(SYM_SIZE);
        let mut decode = *fmt as u8 == b'R';
        let specp: PrintfSpec;

        let mut buf = buf;
        if check_pointer(&mut buf, end, res as *const c_void, spec) != 0 {
            return buf;
        }

        *p = b'[' as c_char;
        p = p.wrapping_add(1);
        let flags = (*res).flags;
        if flags & bindings::IORESOURCE_IO as usize != 0 {
            p = string_nocheck(p, pend, b"io  \0".as_ptr() as *const c_char, str_spec);
            specp = io_spec;
        } else if flags & bindings::IORESOURCE_MEM as usize != 0 {
            p = string_nocheck(p, pend, b"mem \0".as_ptr() as *const c_char, str_spec);
            specp = mem_spec;
        } else if flags & bindings::IORESOURCE_IRQ as usize != 0 {
            p = string_nocheck(p, pend, b"irq \0".as_ptr() as *const c_char, str_spec);
            specp = DEFAULT_DEC_SPEC;
        } else if flags & bindings::IORESOURCE_DMA as usize != 0 {
            p = string_nocheck(p, pend, b"dma \0".as_ptr() as *const c_char, str_spec);
            specp = DEFAULT_DEC_SPEC;
        } else if flags & bindings::IORESOURCE_BUS as usize != 0 {
            p = string_nocheck(p, pend, b"bus \0".as_ptr() as *const c_char, str_spec);
            specp = bus_spec;
        } else {
            p = string_nocheck(p, pend, b"??? \0".as_ptr() as *const c_char, str_spec);
            specp = mem_spec;
            decode = false;
        }
        if decode && flags & bindings::IORESOURCE_UNSET as usize != 0 {
            p = string_nocheck(p, pend, b"size \0".as_ptr() as *const c_char, str_spec);
            p = number(p, pend, resource_size(res), specp);
        } else {
            p = hex_range(p, pend, (*res).start as u64, (*res).end as u64, specp);
        }
        if decode {
            if flags & bindings::IORESOURCE_MEM_64 as usize != 0 {
                p = string_nocheck(p, pend, b" 64bit\0".as_ptr() as *const c_char, str_spec);
            }
            if flags & bindings::IORESOURCE_PREFETCH as usize != 0 {
                p = string_nocheck(p, pend, b" pref\0".as_ptr() as *const c_char, str_spec);
            }
            if flags & bindings::IORESOURCE_WINDOW as usize != 0 {
                p = string_nocheck(p, pend, b" window\0".as_ptr() as *const c_char, str_spec);
            }
            if flags & bindings::IORESOURCE_DISABLED as usize != 0 {
                p = string_nocheck(p, pend, b" disabled\0".as_ptr() as *const c_char, str_spec);
            }
        } else {
            p = string_nocheck(p, pend, b" flags \0".as_ptr() as *const c_char, str_spec);
            p = number(p, pend, flags as usize as u64, DEFAULT_FLAG_SPEC);
        }
        *p = b']' as c_char;
        p = p.wrapping_add(1);
        *p = 0;

        string_nocheck(buf, end, sym.as_ptr() as *const c_char, spec)
    }
}

/// `range_string` — exact.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn range_string(
    buf: *mut c_char,
    end: *mut c_char,
    range: *const bindings::range,
    spec: PrintfSpec,
    _fmt: *const c_char,
) -> *mut c_char {
    unsafe {
        // sizeof("[range 0x0123456789abcdef-0x0123456789abcdef]")
        let mut sym = [0u8; 46];
        let mut p = sym.as_mut_ptr() as *mut c_char;
        let pend = p.wrapping_add(46);

        let mut buf = buf;
        if check_pointer(&mut buf, end, range as *const c_void, spec) != 0 {
            return buf;
        }

        p = string_nocheck(p, pend, b"[range \0".as_ptr() as *const c_char, DEFAULT_STR_SPEC);
        let size = core::mem::size_of_val(&(*range).start) as i32;
        p = hex_range(p, pend, (*range).start as u64, (*range).end as u64, {
            let s = PrintfSpec { field_width: 2 + 2 * size, flags: SPECIAL | SMALL | ZEROPAD, base: 16, precision: -1 };
            s
        });
        *p = b']' as c_char;
        p = p.wrapping_add(1);
        *p = 0;

        string_nocheck(buf, end, sym.as_ptr() as *const c_char, spec)
    }
}

/// `hex_string` — exact: separators by fmt[1], width cap at 64, hex pairs.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn hex_string(
    buf: *mut c_char,
    end: *mut c_char,
    addr: *const u8,
    spec: PrintfSpec,
    fmt: *const c_char,
) -> *mut c_char {
    unsafe {
        let mut len: i32 = 1; // negative field width falls back to default
        let separator: u8;

        if spec.field_width == 0 {
            // nothing to print
            return buf;
        }

        let mut buf = buf;
        if check_pointer(&mut buf, end, addr as *const c_void, spec) != 0 {
            return buf;
        }

        match *fmt.wrapping_add(1) as u8 {
            b'C' => separator = b':',
            b'D' => separator = b'-',
            b'N' => separator = 0,
            _ => separator = b' ',
        }

        if spec.field_width > 0 {
            len = if spec.field_width < 64 { spec.field_width } else { 64 };
        }

        let mut i = 0;
        while i < len {
            if buf < end {
                *buf = hex_asc_hi(*addr.wrapping_add(i as usize)) as c_char;
            }
            buf = buf.wrapping_add(1);
            if buf < end {
                *buf = hex_asc_lo(*addr.wrapping_add(i as usize)) as c_char;
            }
            buf = buf.wrapping_add(1);

            if separator != 0 && i != len - 1 {
                if buf < end {
                    *buf = separator as c_char;
                }
                buf = buf.wrapping_add(1);
            }
            i += 1;
        }

        buf
    }
}

/// `bitmap_string` — exact: 32-bit chunks high-to-low, comma separated.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn bitmap_string(
    buf: *mut c_char,
    end: *mut c_char,
    bitmap: *const kernel::ffi::c_ulong,
    spec: PrintfSpec,
    _fmt: *const c_char,
) -> *mut c_char {
    unsafe {
        const CHUNKSZ: i32 = 32;
        let nr_bits = if spec.field_width > 0 { spec.field_width } else { 0 };
        let mut first = true;

        let mut buf = buf;
        if check_pointer(&mut buf, end, bitmap as *const c_void, spec) != 0 {
            return buf;
        }

        // reused to print numbers
        let mut spec = PrintfSpec { flags: SMALL | ZEROPAD, base: 16, precision: 0, field_width: 0 };

        let mut chunksz = nr_bits & (CHUNKSZ - 1);
        if chunksz == 0 {
            chunksz = CHUNKSZ;
        }

        // ALIGN(nr_bits, CHUNKSZ) - CHUNKSZ
        let mut i = ((nr_bits + CHUNKSZ - 1) & !(CHUNKSZ - 1)) - CHUNKSZ;
        while i >= 0 {
            let chunkmask = ((1u64 << chunksz) - 1) as u32;
            let word = (i / 64) as usize; // BITS_PER_LONG = 64
            let bit = i % 64;
            let val = (((*bitmap.wrapping_add(word)) as u64 >> bit) as u32) & chunkmask;

            if !first {
                if buf < end {
                    *buf = b',' as c_char;
                }
                buf = buf.wrapping_add(1);
            }
            first = false;

            spec.field_width = (chunksz + 3) / 4; // DIV_ROUND_UP(chunksz, 4)
            buf = number(buf, end, val as u64, spec);

            chunksz = CHUNKSZ;
            i -= CHUNKSZ;
        }
        buf
    }
}

/// `bitmap_list_string` — exact: set-bit ranges with '-' continuation.
/// find_next_bit/find_next_zero_bit runtime-size path composes to the
/// exported underscored symbols (upstream inline small-size fast path is
/// compile-time-only; behavior identical — documented).
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn bitmap_list_string(
    buf: *mut c_char,
    end: *mut c_char,
    bitmap: *const kernel::ffi::c_ulong,
    spec: PrintfSpec,
    _fmt: *const c_char,
) -> *mut c_char {
    unsafe {
        let nr_bits = if spec.field_width > 0 { spec.field_width } else { 0 };
        let mut first = true;

        let mut buf = buf;
        if check_pointer(&mut buf, end, bitmap as *const c_void, spec) != 0 {
            return buf;
        }

        // for_each_set_bitrange exact expansion
        let size = nr_bits as kernel::ffi::c_ulong;
        let mut rbot: kernel::ffi::c_ulong = 0;
        loop {
            rbot = _find_next_bit(bitmap, size, rbot);
            let rtop = _find_next_zero_bit(bitmap, size, rbot + 1);
            if rbot >= size {
                break;
            }
            if !first {
                if buf < end {
                    *buf = b',' as c_char;
                }
                buf = buf.wrapping_add(1);
            }
            first = false;

            buf = number(buf, end, rbot as u64, DEFAULT_DEC_SPEC);
            if rtop == rbot + 1 {
                rbot = rtop + 1;
                continue;
            }

            if buf < end {
                *buf = b'-' as c_char;
            }
            buf = number(buf.wrapping_add(1), end, (rtop - 1) as u64, DEFAULT_DEC_SPEC);
            rbot = rtop + 1;
        }
        buf
    }
}

// ---------------------------------------------------------------------------
// mac/ip address handlers (upstream 1297-1560)
// ---------------------------------------------------------------------------

/// hex_byte_pack/upper — exact header-inline composition.
#[inline(always)]
unsafe fn hex_byte_pack(buf: *mut c_char, byte: u8) -> *mut c_char {
    unsafe {
        *buf = hex_asc_hi(byte) as c_char;
        *buf.wrapping_add(1) = hex_asc_lo(byte) as c_char;
        buf.wrapping_add(2)
    }
}
#[inline(always)]
unsafe fn hex_byte_pack_upper(buf: *mut c_char, byte: u8) -> *mut c_char {
    unsafe {
        *buf = HEX_ASC_UPPER[(byte >> 4) as usize] as c_char;
        *buf.wrapping_add(1) = HEX_ASC_UPPER[(byte & 0x0f) as usize] as c_char;
        buf.wrapping_add(2)
    }
}
#[allow(improper_ctypes)]
unsafe extern "C" {
    #[link_name = "hex_asc_upper"]
    static HEX_ASC_UPPER: [u8; 17];
}

/// `mac_address_string` — exact.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn mac_address_string(
    buf: *mut c_char,
    end: *mut c_char,
    addr: *const u8,
    spec: PrintfSpec,
    fmt: *const c_char,
) -> *mut c_char {
    unsafe {
        let mut mac_addr = [0u8; 18]; // sizeof("xx:xx:xx:xx:xx:xx")
        let mut p = mac_addr.as_mut_ptr() as *mut c_char;
        let mut separator: u8 = b':';
        let mut reversed = false;
        let mut uc = false;

        let mut buf = buf;
        if check_pointer(&mut buf, end, addr as *const c_void, spec) != 0 {
            return buf;
        }

        match *fmt.wrapping_add(1) as u8 {
            b'F' => {
                uc = *fmt.wrapping_add(2) as u8 == b'U';
                separator = b'-';
            }
            b'R' => {
                uc = *fmt.wrapping_add(2) as u8 == b'U';
                reversed = true;
            }
            b'U' => {
                uc = true;
            }
            _ => {}
        }

        let mut i = 0;
        while i < 6 {
            let byte = if reversed { *addr.wrapping_add(5 - i) } else { *addr.wrapping_add(i) };
            if uc {
                p = hex_byte_pack_upper(p, byte);
            } else {
                p = hex_byte_pack(p, byte);
            }
            if *fmt as u8 == b'M' && i != 5 {
                *p = separator as c_char;
                p = p.wrapping_add(1);
            }
            i += 1;
        }
        *p = 0;

        string_nocheck(buf, end, mac_addr.as_ptr() as *const c_char, spec)
    }
}

/// `ip4_string` — exact: endian-dependent index order, leading zeros for
/// 'i' fmt, reverse-order digit emit using put_dec_trunc8.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn ip4_string(mut p: *mut c_char, addr: *const u8, fmt: *const c_char) -> *mut c_char {
    unsafe {
        let leading_zeros = *fmt as u8 == b'i';
        let mut index: i32;
        let step: i32;

        match *fmt.wrapping_add(2) as u8 {
            b'h' => {
                // little-endian branch (x86-64)
                index = 3;
                step = -1;
            }
            b'l' => {
                index = 3;
                step = -1;
            }
            _ => {
                // 'n', 'b', default
                index = 0;
                step = 1;
            }
        }
        let mut i = 0;
        while i < 4 {
            let mut temp = [0u8; 4]; // hold each IP quad in reverse order, aligned(2)
            let temp_ptr = temp.as_mut_ptr() as *mut c_char;
            let mut digits = put_dec_trunc8(temp_ptr, *addr.wrapping_add(index as usize) as u32) as usize - temp_ptr as usize;
            if leading_zeros {
                if digits < 3 {
                    *p = b'0' as c_char;
                    p = p.wrapping_add(1);
                }
                if digits < 2 {
                    *p = b'0' as c_char;
                    p = p.wrapping_add(1);
                }
            }
            // reverse the digits in the quad
            while digits > 0 {
                digits -= 1;
                *p = temp[digits] as c_char;
                p = p.wrapping_add(1);
            }
            if i < 3 {
                *p = b'.' as c_char;
                p = p.wrapping_add(1);
            }
            index += step;
            i += 1;
        }
        *p = 0;

        p
    }
}

/// ntohs exact composition — x86-64 little-endian: byte swap.
#[inline(always)]
fn ntohs(x: u16) -> u16 {
    x.to_be()
}
/// htonl exact composition.
#[inline(always)]
fn htonl(x: u32) -> u32 {
    x.to_be()
}

/// ipv6_addr_v4mapped — exact CONFIG_HAVE_EFFICIENT_UNALIGNED_ACCESS+64bit
/// branch: unaligned u64 read of first 8 bytes OR'd with the xor-checked
/// third be32 word.
#[inline(always)]
unsafe fn ipv6_addr_v4mapped(a: *const bindings::in6_addr) -> bool {
    unsafe {
        let first = core::ptr::read_unaligned(a as *const u64);
        let w2 = (*a).in6_u.u6_addr32[2];
        let be_ffff = htonl(0x0000ffff);
        (first | (w2 ^ be_ffff) as u64) == 0
    }
}

/// ipv6_addr_is_isatap — exact.
#[inline(always)]
unsafe fn ipv6_addr_is_isatap(addr: *const bindings::in6_addr) -> bool {
    unsafe {
        ((*addr).in6_u.u6_addr32[2] | htonl(0x02000000)) == htonl(0x02005EFE)
    }
}

/// `ip6_compressed_string` — exact transcription: longest zero-run
/// compression, word emit without leading zeros, v4 tail composition.
/// The needcolon=false mid-iteration store is dead exactly as upstream
/// (unconditional true-store at iteration end) — fidelity preserved.
#[allow(unused_assignments)]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn ip6_compressed_string(mut p: *mut c_char, addr: *const c_char) -> *mut c_char {
    unsafe {
        let mut zerolength = [0u8; 8];
        let mut longest: i32 = 1;
        let mut colonpos: i32 = -1;
        let mut needcolon = false;

        let mut in6: bindings::in6_addr = core::mem::zeroed();
        core::ptr::copy_nonoverlapping(addr as *const bindings::in6_addr, &mut in6, 1);

        let useipv4 = ipv6_addr_v4mapped(&in6) || ipv6_addr_is_isatap(&in6);

        let range = if useipv4 { 6 } else { 8 };

        // find position of longest 0 run
        let mut i = 0;
        while i < range {
            let mut j = i;
            while j < range {
                if in6.in6_u.u6_addr16[j] != 0 {
                    break;
                }
                zerolength[i] += 1;
                j += 1;
            }
            i += 1;
        }
        let mut i = 0;
        while i < range {
            if zerolength[i] as i32 > longest {
                longest = zerolength[i] as i32;
                colonpos = i as i32;
            }
            i += 1;
        }
        if longest == 1 {
            // don't compress a single 0
            colonpos = -1;
        }

        // emit address
        let mut i: i32 = 0;
        while i < range as i32 {
            if i == colonpos {
                if needcolon || i == 0 {
                    *p = b':' as c_char;
                    p = p.wrapping_add(1);
                }
                *p = b':' as c_char;
                p = p.wrapping_add(1);
                needcolon = false;
                i += longest - 1;
                i += 1;
                continue;
            }
            if needcolon {
                *p = b':' as c_char;
                p = p.wrapping_add(1);
                needcolon = false;
            }
            // hex u16 without leading 0s — ntohs exact on the be16 word
            let word = ntohs(in6.in6_u.u6_addr16[i as usize]);
            let hi = (word >> 8) as u8;
            let lo = (word & 0xff) as u8;
            if hi != 0 {
                if hi > 0x0f {
                    p = hex_byte_pack(p, hi);
                } else {
                    *p = hex_asc_lo(hi) as c_char;
                    p = p.wrapping_add(1);
                }
                p = hex_byte_pack(p, lo);
            } else if lo > 0x0f {
                p = hex_byte_pack(p, lo);
            } else {
                *p = hex_asc_lo(lo) as c_char;
                p = p.wrapping_add(1);
            }
            needcolon = true;
            i += 1;
        }

        if useipv4 {
            if needcolon {
                *p = b':' as c_char;
                p = p.wrapping_add(1);
            }
            p = ip4_string(p, in6.in6_u.u6_addr8.as_ptr().wrapping_add(12), b"I4\0".as_ptr() as *const c_char);
        }
        *p = 0;

        p
    }
}

/// `ip6_string` — exact.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn ip6_string(mut p: *mut c_char, mut addr: *const c_char, fmt: *const c_char) -> *mut c_char {
    unsafe {
        let mut i = 0;
        while i < 8 {
            p = hex_byte_pack(p, *addr as u8);
            addr = addr.wrapping_add(1);
            p = hex_byte_pack(p, *addr as u8);
            addr = addr.wrapping_add(1);
            if *fmt as u8 == b'I' && i != 7 {
                *p = b':' as c_char;
                p = p.wrapping_add(1);
            }
            i += 1;
        }
        *p = 0;

        p
    }
}

/// `ip6_addr_string` — exact.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn ip6_addr_string(
    buf: *mut c_char,
    end: *mut c_char,
    addr: *const u8,
    spec: PrintfSpec,
    fmt: *const c_char,
) -> *mut c_char {
    unsafe {
        // sizeof("xxxx:xxxx:xxxx:xxxx:xxxx:xxxx:255.255.255.255")
        let mut ip6_addr = [0u8; 46];
        if *fmt as u8 == b'I' && *fmt.wrapping_add(2) as u8 == b'c' {
            ip6_compressed_string(ip6_addr.as_mut_ptr() as *mut c_char, addr as *const c_char);
        } else {
            ip6_string(ip6_addr.as_mut_ptr() as *mut c_char, addr as *const c_char, fmt);
        }
        string_nocheck(buf, end, ip6_addr.as_ptr() as *const c_char, spec)
    }
}

/// `ip4_addr_string` — exact.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn ip4_addr_string(
    buf: *mut c_char,
    end: *mut c_char,
    addr: *const u8,
    spec: PrintfSpec,
    fmt: *const c_char,
) -> *mut c_char {
    unsafe {
        // sizeof("255.255.255.255")
        let mut ip4_addr = [0u8; 16];
        ip4_string(ip4_addr.as_mut_ptr() as *mut c_char, addr, fmt);
        string_nocheck(buf, end, ip4_addr.as_ptr() as *const c_char, spec)
    }
}

// ---------------------------------------------------------------------------
// sockaddr handlers + ip dispatch + escaped_string + va_format + uuid +
// netdev/fourcc (upstream 1560-1830)
// ---------------------------------------------------------------------------

/// ESCAPE flags — exact bit values.
const ESCAPE_SPACE_F: u32 = 1 << 0;
const ESCAPE_SPECIAL_F: u32 = 1 << 1;
const ESCAPE_NULL_F: u32 = 1 << 2;
const ESCAPE_OCTAL_F: u32 = 1 << 3;
const ESCAPE_ANY_F: u32 = ESCAPE_SPACE_F | ESCAPE_SPECIAL_F | ESCAPE_NULL_F | ESCAPE_OCTAL_F;
const ESCAPE_NP_F: u32 = 1 << 4;
const ESCAPE_ANY_NP_F: u32 = ESCAPE_ANY_F | ESCAPE_NP_F;
const ESCAPE_HEX_F: u32 = 1 << 5;

#[allow(improper_ctypes)]
unsafe extern "C" {
    fn string_escape_mem(
        op: *const u8,
        osize: usize,
        buf: *mut u8,
        bufsize: usize,
        flags: u32,
        only: *const u8,
    ) -> usize;
    #[link_name = "uuid_index"]
    static UUID_INDEX: [u8; 16];
    #[link_name = "guid_index"]
    static GUID_INDEX: [u8; 16];
}

/// isalpha exact composition.
#[inline(always)]
fn isalpha(c: u8) -> bool {
    c.is_ascii_alphabetic()
}

/// `ip6_addr_string_sa` — exact: p/f/s/c modifier scan, bracket wrapping,
/// port/flowinfo/scope suffixes.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn ip6_addr_string_sa(
    buf: *mut c_char,
    end: *mut c_char,
    sa: *const bindings::sockaddr_in6,
    spec: PrintfSpec,
    fmt: *const c_char,
) -> *mut c_char {
    unsafe {
        let mut have_p = false;
        let mut have_s = false;
        let mut have_f = false;
        let mut have_c = false;
        // sizeof composite buffer per upstream
        let mut ip6_addr = [0u8; 48 + 7 + 11 + 11];
        let mut p = ip6_addr.as_mut_ptr() as *mut c_char;
        let pend = p.wrapping_add(ip6_addr.len());
        let addr = core::ptr::addr_of!((*sa).sin6_addr) as *const u8;
        let mut fmt6 = [0u8; 2];
        fmt6[0] = *fmt as u8;
        fmt6[1] = b'6';
        let mut off = 0usize;

        let mut fmt = fmt.wrapping_add(1);
        loop {
            fmt = fmt.wrapping_add(1);
            let c = *fmt as u8;
            if !isalpha(c) {
                break;
            }
            match c {
                b'p' => have_p = true,
                b'f' => have_f = true,
                b's' => have_s = true,
                b'c' => have_c = true,
                _ => {}
            }
        }

        if have_p || have_s || have_f {
            *p = b'[' as c_char;
            off = 1;
        }

        if fmt6[0] == b'I' && have_c {
            p = ip6_compressed_string(p.wrapping_add(off), addr as *const c_char);
        } else {
            p = ip6_string(p.wrapping_add(off), addr as *const c_char, fmt6.as_ptr() as *const c_char);
        }

        if have_p || have_s || have_f {
            *p = b']' as c_char;
            p = p.wrapping_add(1);
        }

        if have_p {
            *p = b':' as c_char;
            p = p.wrapping_add(1);
            p = number(p, pend, ntohs((*sa).sin6_port) as u64, spec);
        }
        if have_f {
            *p = b'/' as c_char;
            p = p.wrapping_add(1);
            // IPV6_FLOWINFO_MASK = cpu_to_be32(0x0FFFFFFF)
            p = number(p, pend, (ntohl((*sa).sin6_flowinfo & htonl(0x0FFFFFFF))) as u64, spec);
        }
        if have_s {
            *p = b'%' as c_char;
            p = p.wrapping_add(1);
            p = number(p, pend, (*sa).sin6_scope_id as u64, spec);
        }
        *p = 0;

        string_nocheck(buf, end, ip6_addr.as_ptr() as *const c_char, spec)
    }
}

/// ntohl exact composition.
#[inline(always)]
fn ntohl(x: u32) -> u32 {
    x.to_be()
}

/// `ip4_addr_string_sa` — exact.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn ip4_addr_string_sa(
    buf: *mut c_char,
    end: *mut c_char,
    sa: *const bindings::sockaddr_in,
    spec: PrintfSpec,
    fmt: *const c_char,
) -> *mut c_char {
    unsafe {
        let mut have_p = false;
        // sizeof("255.255.255.255") + sizeof(":12345")
        let mut ip4_addr = [0u8; 16 + 6];
        let pend = ip4_addr.as_mut_ptr().wrapping_add(ip4_addr.len()) as *mut c_char;
        let addr = core::ptr::addr_of!((*sa).sin_addr.s_addr) as *const u8;
        let mut fmt4 = [*fmt as u8, b'4', 0];

        let mut fmt = fmt.wrapping_add(1);
        loop {
            fmt = fmt.wrapping_add(1);
            let c = *fmt as u8;
            if !isalpha(c) {
                break;
            }
            match c {
                b'p' => have_p = true,
                b'h' | b'l' | b'n' | b'b' => fmt4[2] = c,
                _ => {}
            }
        }

        let mut p = ip4_string(ip4_addr.as_mut_ptr() as *mut c_char, addr, fmt4.as_ptr() as *const c_char);
        if have_p {
            *p = b':' as c_char;
            p = p.wrapping_add(1);
            p = number(p, pend, ntohs((*sa).sin_port) as u64, spec);
        }
        *p = 0;

        string_nocheck(buf, end, ip4_addr.as_ptr() as *const c_char, spec)
    }
}

/// `ip_addr_string` — exact dispatch including the %pIS family union
/// decode and error fallbacks.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn ip_addr_string(
    buf: *mut c_char,
    end: *mut c_char,
    ptr: *const c_void,
    spec: PrintfSpec,
    fmt: *const c_char,
) -> *mut c_char {
    unsafe {
        let mut buf = buf;
        if check_pointer(&mut buf, end, ptr, spec) != 0 {
            return buf;
        }

        match *fmt.wrapping_add(1) as u8 {
            b'6' => return ip6_addr_string(buf, end, ptr as *const u8, spec, fmt),
            b'4' => return ip4_addr_string(buf, end, ptr as *const u8, spec, fmt),
            b'S' => {
                // union sockaddr decode — family field is at offset 0 in all members
                let sa = ptr as *const bindings::sockaddr;
                match (*sa).sa_family as u32 {
                    x if x == bindings::AF_INET => {
                        return ip4_addr_string_sa(buf, end, ptr as *const bindings::sockaddr_in, spec, fmt);
                    }
                    x if x == bindings::AF_INET6 => {
                        return ip6_addr_string_sa(buf, end, ptr as *const bindings::sockaddr_in6, spec, fmt);
                    }
                    _ => {
                        return error_string(buf, end, b"(einval)\0".as_ptr() as *const c_char, spec);
                    }
                }
            }
            _ => {}
        }

        let err_fmt_msg = if *fmt as u8 == b'i' {
            b"(%pi?)\0".as_ptr() as *const c_char
        } else {
            b"(%pI?)\0".as_ptr() as *const c_char
        };
        error_string(buf, end, err_fmt_msg, spec)
    }
}

/// `escaped_string` — exact: modifier scan with count-position indexing,
/// string_escape_mem composition with the buf<end width clamp.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn escaped_string(
    buf: *mut c_char,
    end: *mut c_char,
    addr: *const u8,
    spec: PrintfSpec,
    fmt: *const c_char,
) -> *mut c_char {
    unsafe {
        let mut found = true;
        let mut count = 1usize;
        let mut flags: u32 = 0;

        if spec.field_width == 0 {
            return buf; // nothing to print
        }

        let mut buf = buf;
        if check_pointer(&mut buf, end, addr as *const c_void, spec) != 0 {
            return buf;
        }

        loop {
            let c = *fmt.wrapping_add(count) as u8;
            count += 1;
            match c {
                b'a' => flags |= ESCAPE_ANY_F,
                b'c' => flags |= ESCAPE_SPECIAL_F,
                b'h' => flags |= ESCAPE_HEX_F,
                b'n' => flags |= ESCAPE_NULL_F,
                b'o' => flags |= ESCAPE_OCTAL_F,
                b'p' => flags |= ESCAPE_NP_F,
                b's' => flags |= ESCAPE_SPACE_F,
                _ => found = false,
            }
            if !found {
                break;
            }
        }

        if flags == 0 {
            flags = ESCAPE_ANY_NP_F;
        }

        let len = if spec.field_width < 0 { 1 } else { spec.field_width as usize };

        // string_escape_mem writes as much as fits and returns the total
        // size had the buffer been big enough
        let avail = if buf < end { end as usize - buf as usize } else { 0 };
        let written = string_escape_mem(addr, len, buf as *mut u8, avail, flags, core::ptr::null());
        buf = buf.wrapping_add(written);

        buf
    }
}

/// `uuid_string` — exact: index tables, case selection, dash positions.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn uuid_string(
    buf: *mut c_char,
    end: *mut c_char,
    addr: *const u8,
    spec: PrintfSpec,
    fmt: *const c_char,
) -> *mut c_char {
    unsafe {
        let mut uuid = [0u8; 36 + 1]; // UUID_STRING_LEN + 1
        let mut p = uuid.as_mut_ptr() as *mut c_char;
        let mut index = UUID_INDEX.as_ptr();
        let mut uc = false;

        let mut buf = buf;
        if check_pointer(&mut buf, end, addr as *const c_void, spec) != 0 {
            return buf;
        }

        let fmt = fmt.wrapping_add(1);
        match *fmt as u8 {
            b'L' => {
                uc = true;
                index = GUID_INDEX.as_ptr();
            }
            b'l' => {
                index = GUID_INDEX.as_ptr();
            }
            b'B' => {
                uc = true;
            }
            _ => {}
        }

        let mut i = 0;
        while i < 16 {
            if uc {
                p = hex_byte_pack_upper(p, *addr.wrapping_add(*index.wrapping_add(i) as usize));
            } else {
                p = hex_byte_pack(p, *addr.wrapping_add(*index.wrapping_add(i) as usize));
            }
            match i {
                3 | 5 | 7 | 9 => {
                    *p = b'-' as c_char;
                    p = p.wrapping_add(1);
                }
                _ => {}
            }
            i += 1;
        }

        *p = 0;

        string_nocheck(buf, end, uuid.as_ptr() as *const c_char, spec)
    }
}

/// `netdev_bits` — exact: %pNF netdev_features_t sized hex.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn netdev_bits(
    buf: *mut c_char,
    end: *mut c_char,
    addr: *const c_void,
    spec: PrintfSpec,
    fmt: *const c_char,
) -> *mut c_char {
    unsafe {
        let mut buf = buf;
        if check_pointer(&mut buf, end, addr, spec) != 0 {
            return buf;
        }

        if *fmt.wrapping_add(1) as u8 == b'F' {
            // netdev_features_t is u64
            let num = *(addr as *const u64);
            let size = core::mem::size_of::<u64>() as i32;
            return special_hex_number(buf, end, num, size);
        }
        error_string(buf, end, b"(%pN?)\0".as_ptr() as *const c_char, spec)
    }
}

// ---------------------------------------------------------------------------
// fourcc/address_val/date-time/clock/flags (upstream 1810-2170)
//
// Struct transcriptions: rtc_time/tm/timespec64/trace_print_flags are not
// bindgen-visible (not referenced by the kernel crate) — transcribed here
// as exact repr(C) layouts verified against upstream.
// ---------------------------------------------------------------------------

/// `struct rtc_time` — exact uapi layout (9 ints).
#[repr(C)]
struct RtcTime {
    tm_sec: i32,
    tm_min: i32,
    tm_hour: i32,
    tm_mday: i32,
    tm_mon: i32,
    tm_year: i32,
    tm_wday: i32,
    tm_yday: i32,
    tm_isdst: i32,
}

/// `struct tm` — exact kernel layout (note tm_year is long upstream).
#[repr(C)]
struct Tm {
    tm_sec: i32,
    tm_min: i32,
    tm_hour: i32,
    tm_mday: i32,
    tm_mon: i32,
    tm_year: kernel::ffi::c_long,
    tm_wday: i32,
    tm_yday: i32,
}

/// `struct timespec64` — exact.
#[repr(C)]
struct Timespec64 {
    tv_sec: i64,
    tv_nsec: kernel::ffi::c_long,
}

/// `struct trace_print_flags` — exact.
#[repr(C)]
struct TracePrintFlags {
    mask: kernel::ffi::c_ulong,
    name: *const c_char,
}

#[allow(improper_ctypes)]
unsafe extern "C" {
    fn strcpy(dest: *mut c_char, src: *const c_char) -> *mut c_char;
    fn strcmp(s1: *const c_char, s2: *const c_char) -> i32;
    fn time64_to_tm(time: i64, offset: i32, tm: *mut Tm);
    #[link_name = "pageflag_names"]
    static PAGEFLAG_NAMES: [TracePrintFlags; 0];
    #[link_name = "vmaflag_names"]
    static VMAFLAG_NAMES: [TracePrintFlags; 0];
    #[link_name = "gfpflag_names"]
    static GFPFLAG_NAMES: [TracePrintFlags; 0];
}

/// swab32 exact composition.
#[inline(always)]
fn swab32(x: u32) -> u32 {
    x.swap_bytes()
}
/// isascii/isprint exact.
#[inline(always)]
fn isascii(c: u8) -> bool {
    c <= 0x7f
}
#[inline(always)]
fn isprint(c: u8) -> bool {
    (0x20..=0x7e).contains(&c)
}

/// `fourcc_string` — exact transcription including the pixel-format
/// endianness annotation path.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn fourcc_string(
    buf: *mut c_char,
    end: *mut c_char,
    fourcc: *const u32,
    spec: PrintfSpec,
    fmt: *const c_char,
) -> *mut c_char {
    unsafe {
        // sizeof("0123 little-endian (0x01234567)")
        let mut output = [0u8; 32];
        let mut p = output.as_mut_ptr() as *mut c_char;

        if *fmt.wrapping_add(1) as u8 != b'c' {
            return error_string(buf, end, b"(%p4?)\0".as_ptr() as *const c_char, spec);
        }

        let mut buf = buf;
        if check_pointer(&mut buf, end, fourcc as *const c_void, spec) != 0 {
            return buf;
        }

        // get_unaligned exact
        let mut orig = core::ptr::read_unaligned(fourcc);
        let mut pixel_fmt = false;
        match *fmt.wrapping_add(2) as u8 {
            b'h' => {
                if *fmt.wrapping_add(3) as u8 == b'R' {
                    orig = swab32(orig);
                }
            }
            b'l' => {
                // cpu_to_le32 — identity on x86-64
                orig = orig;
            }
            b'b' => {
                // cpu_to_be32 — byte swap on x86-64
                orig = swab32(orig);
            }
            b'c' => {
                // Pixel formats are printed LSB-first
                pixel_fmt = true;
            }
            _ => {
                return error_string(buf, end, b"(%p4?)\0".as_ptr() as *const c_char, spec);
            }
        }

        let val = if pixel_fmt { swab32(orig & !(1u32 << 31)) } else { orig };

        let mut i = 0u32;
        while i < 4 {
            let c = (val >> ((3 - i) * 8)) as u8;
            // Print non-control ASCII characters as-is, dot otherwise
            *p = (if isascii(c) && isprint(c) { c } else { b'.' }) as c_char;
            p = p.wrapping_add(1);
            i += 1;
        }

        if pixel_fmt {
            *p = b' ' as c_char;
            p = p.wrapping_add(1);
            let s = if orig & (1u32 << 31) != 0 {
                b"big-endian\0".as_ptr() as *const c_char
            } else {
                b"little-endian\0".as_ptr() as *const c_char
            };
            strcpy(p, s);
            p = p.wrapping_add(strlen(p as *const core::ffi::c_char));
        }

        *p = b' ' as c_char;
        p = p.wrapping_add(1);
        *p = b'(' as c_char;
        p = p.wrapping_add(1);
        p = special_hex_number(p, output.as_mut_ptr().wrapping_add(32 - 2) as *mut c_char, orig as u64, 4);
        *p = b')' as c_char;
        p = p.wrapping_add(1);
        *p = 0;

        string(buf, end, output.as_ptr() as *const c_char, spec)
    }
}

/// `address_val` — exact: dma_addr_t/phys_addr_t sized hex (both u64 here).
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn address_val(
    buf: *mut c_char,
    end: *mut c_char,
    addr: *const c_void,
    spec: PrintfSpec,
    fmt: *const c_char,
) -> *mut c_char {
    unsafe {
        let mut buf = buf;
        if check_pointer(&mut buf, end, addr, spec) != 0 {
            return buf;
        }
        // dma_addr_t and phys_addr_t are both u64 in this build
        let num = *(addr as *const u64);
        let size = core::mem::size_of::<u64>() as i32;
        let _ = fmt;
        special_hex_number(buf, end, num, size)
    }
}

/// `date_str` — exact.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn date_str(buf: *mut c_char, end: *mut c_char, tm: *const RtcTime, r: bool) -> *mut c_char {
    unsafe {
        let year = (*tm).tm_year + if r { 0 } else { 1900 };
        let mon = (*tm).tm_mon + if r { 0 } else { 1 };

        let mut buf = number(buf, end, year as i64 as u64, DEFAULT_DEC04_SPEC);
        if buf < end {
            *buf = b'-' as c_char;
        }
        buf = buf.wrapping_add(1);

        buf = number(buf, end, mon as i64 as u64, DEFAULT_DEC02_SPEC);
        if buf < end {
            *buf = b'-' as c_char;
        }
        buf = buf.wrapping_add(1);

        number(buf, end, (*tm).tm_mday as i64 as u64, DEFAULT_DEC02_SPEC)
    }
}

/// `time_str` — exact.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn time_str(buf: *mut c_char, end: *mut c_char, tm: *const RtcTime, _r: bool) -> *mut c_char {
    unsafe {
        let mut buf = number(buf, end, (*tm).tm_hour as i64 as u64, DEFAULT_DEC02_SPEC);
        if buf < end {
            *buf = b':' as c_char;
        }
        buf = buf.wrapping_add(1);

        buf = number(buf, end, (*tm).tm_min as i64 as u64, DEFAULT_DEC02_SPEC);
        if buf < end {
            *buf = b':' as c_char;
        }
        buf = buf.wrapping_add(1);

        number(buf, end, (*tm).tm_sec as i64 as u64, DEFAULT_DEC02_SPEC)
    }
}

/// `rtc_str` — exact: modifier scan, date/time composition.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn rtc_str(
    buf: *mut c_char,
    end: *mut c_char,
    tm: *const RtcTime,
    spec: PrintfSpec,
    fmt: *const c_char,
) -> *mut c_char {
    unsafe {
        let mut have_t = true;
        let mut have_d = true;
        let mut raw = false;
        let mut iso8601_separator = true;
        let mut found = true;
        let mut count = 2usize;

        let mut buf = buf;
        let _ = spec;

        match *fmt.wrapping_add(count) as u8 {
            b'd' => {
                have_t = false;
                count += 1;
            }
            b't' => {
                have_d = false;
                count += 1;
            }
            _ => {}
        }

        loop {
            let c = *fmt.wrapping_add(count) as u8;
            count += 1;
            match c {
                b'r' => raw = true,
                b's' => iso8601_separator = false,
                _ => found = false,
            }
            if !found {
                break;
            }
        }

        if have_d {
            buf = date_str(buf, end, tm, raw);
        }
        if have_d && have_t {
            if buf < end {
                *buf = if iso8601_separator { b'T' } else { b' ' } as c_char;
            }
            buf = buf.wrapping_add(1);
        }
        if have_t {
            buf = time_str(buf, end, tm, raw);
        }

        buf
    }
}

/// `time64_str` — exact: time64_to_tm conversion into rtc fields.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn time64_str(
    buf: *mut c_char,
    end: *mut c_char,
    time: i64,
    spec: PrintfSpec,
    fmt: *const c_char,
) -> *mut c_char {
    unsafe {
        let mut rtc_time: RtcTime = core::mem::zeroed();
        let mut tm: Tm = core::mem::zeroed();

        time64_to_tm(time, 0, &mut tm);

        rtc_time.tm_sec = tm.tm_sec;
        rtc_time.tm_min = tm.tm_min;
        rtc_time.tm_hour = tm.tm_hour;
        rtc_time.tm_mday = tm.tm_mday;
        rtc_time.tm_mon = tm.tm_mon;
        rtc_time.tm_year = tm.tm_year as i32;
        rtc_time.tm_wday = tm.tm_wday;
        rtc_time.tm_yday = tm.tm_yday;
        rtc_time.tm_isdst = 0;

        rtc_str(buf, end, &rtc_time, spec, fmt)
    }
}

/// `timespec64_str` — exact.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn timespec64_str(
    buf: *mut c_char,
    end: *mut c_char,
    ts: *const Timespec64,
    spec: PrintfSpec,
    fmt: *const c_char,
) -> *mut c_char {
    unsafe {
        let default_dec09_spec = PrintfSpec { base: 10, field_width: 9, precision: -1, flags: ZEROPAD };

        let mut buf = buf;
        if *fmt.wrapping_add(2) as u8 == b'p' {
            buf = number(buf, end, (*ts).tv_sec as u64, DEFAULT_DEC_SPEC);
        } else {
            buf = time64_str(buf, end, (*ts).tv_sec, spec, fmt);
        }
        if buf < end {
            *buf = b'.' as c_char;
        }
        buf = buf.wrapping_add(1);

        number(buf, end, (*ts).tv_nsec as i64 as u64, default_dec09_spec)
    }
}

/// `time_and_date` — exact dispatch.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn time_and_date(
    buf: *mut c_char,
    end: *mut c_char,
    ptr: *mut c_void,
    spec: PrintfSpec,
    fmt: *const c_char,
) -> *mut c_char {
    unsafe {
        let mut buf = buf;
        if check_pointer(&mut buf, end, ptr as *const c_void, spec) != 0 {
            return buf;
        }

        match *fmt.wrapping_add(1) as u8 {
            b'R' => rtc_str(buf, end, ptr as *const RtcTime, spec, fmt),
            b'S' => timespec64_str(buf, end, ptr as *const Timespec64, spec, fmt),
            b'T' => time64_str(buf, end, *(ptr as *const i64), spec, fmt),
            _ => error_string(buf, end, b"(%pt?)\0".as_ptr() as *const c_char, spec),
        }
    }
}

/// `format_flags` — exact: walk names table emitting matches with '|'.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn format_flags(
    buf: *mut c_char,
    end: *mut c_char,
    mut flags: kernel::ffi::c_ulong,
    names: *const TracePrintFlags,
) -> *mut c_char {
    unsafe {
        let mut buf = buf;
        let mut names = names;
        while flags != 0 && !(*names).name.is_null() {
            let mask = (*names).mask;
            if flags & mask != mask {
                names = names.wrapping_add(1);
                continue;
            }

            buf = string(buf, end, (*names).name, DEFAULT_STR_SPEC);

            flags &= !mask;
            if flags != 0 {
                if buf < end {
                    *buf = b'|' as c_char;
                }
                buf = buf.wrapping_add(1);
            }
            names = names.wrapping_add(1);
        }

        if flags != 0 {
            buf = number(buf, end, flags as u64, DEFAULT_FLAG_SPEC);
        }

        buf
    }
}

/// page_flags_fields — exact layout. The static table shares immutable
/// pointers exactly as upstream's const array — Sync is sound here because
/// the pointees are read-only constants for the kernel lifetime.
struct PageFlagsFields {
    width: i32,
    shift: i32,
    mask: i64,
    spec: *const PrintfSpec,
    name: *const c_char,
}

unsafe impl Sync for PageFlagsFields {}

// pff table exact — config values: ZONES_WIDTH=2 nonzero, others 0.
// ZONES_PGOFF = NR_PAGEFLAGS(21) on the layout chain; zero-width fields
// are skipped at runtime regardless of shift value (upstream semantics).
// Layout correction: page-flag fields occupy the TOP of the word counting
// down (mmzone.h: SECTIONS_PGOFF=64-SECTIONS_WIDTH, NODES/ZONES chain down
// from there) — NOT stacked upward from NR_PAGEFLAGS. This config:
// SPARSEMEM_VMEMMAP => SECTIONS_WIDTH=0, !NUMA => NODES_WIDTH=0,
// ZONES_WIDTH=2 => ZONES_PGOFF=62. Validated by printf_kunit %pGp.
static PFF: [PageFlagsFields; 5] = [
    PageFlagsFields { width: 0, shift: 0, mask: 0, spec: &DEFAULT_DEC_SPEC, name: b"section\0".as_ptr() as *const c_char },
    PageFlagsFields { width: 0, shift: 0, mask: 0, spec: &DEFAULT_DEC_SPEC, name: b"node\0".as_ptr() as *const c_char },
    PageFlagsFields { width: 2, shift: 62, mask: 3, spec: &DEFAULT_DEC_SPEC, name: b"zone\0".as_ptr() as *const c_char },
    PageFlagsFields { width: 0, shift: 0, mask: 0, spec: &DEFAULT_FLAG_SPEC, name: b"lastcpupid\0".as_ptr() as *const c_char },
    PageFlagsFields { width: 0, shift: 0, mask: 0, spec: &DEFAULT_FLAG_SPEC, name: b"kasantag\0".as_ptr() as *const c_char },
];

/// `format_page_flags` — exact: main flags then field-decomposition loop.
unsafe fn format_page_flags(buf: *mut c_char, end: *mut c_char, flags: kernel::ffi::c_ulong) -> *mut c_char {
    unsafe {
        let main_flags = flags & bindings::PAGEFLAGS_MASK as usize;
        let mut append = false;

        let mut buf = number(buf, end, flags as u64, DEFAULT_FLAG_SPEC);
        if buf < end {
            *buf = b'(' as c_char;
        }
        buf = buf.wrapping_add(1);

        // Page flags from the main area
        if main_flags != 0 {
            buf = format_flags(buf, end, main_flags, PAGEFLAG_NAMES.as_ptr());
            append = true;
        }

        // Page flags from the fields area
        let mut i = 0;
        while i < 5 {
            // Skip undefined fields
            if PFF[i].width == 0 {
                i += 1;
                continue;
            }

            if append {
                if buf < end {
                    *buf = b'|' as c_char;
                }
                buf = buf.wrapping_add(1);
            }

            buf = string(buf, end, PFF[i].name, DEFAULT_STR_SPEC);
            if buf < end {
                *buf = b'=' as c_char;
            }
            buf = buf.wrapping_add(1);
            buf = number(buf, end, (flags >> PFF[i].shift) as u64 & PFF[i].mask as u64, *PFF[i].spec);

            append = true;
            i += 1;
        }
        if buf < end {
            *buf = b')' as c_char;
        }
        buf = buf.wrapping_add(1);

        buf
    }
}

/// `flags_string` — exact dispatch.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn flags_string(
    buf: *mut c_char,
    end: *mut c_char,
    flags_ptr: *mut c_void,
    spec: PrintfSpec,
    fmt: *const c_char,
) -> *mut c_char {
    unsafe {
        let mut buf = buf;
        if check_pointer(&mut buf, end, flags_ptr as *const c_void, spec) != 0 {
            return buf;
        }

        match *fmt.wrapping_add(1) as u8 {
            b'p' => format_page_flags(buf, end, *(flags_ptr as *const kernel::ffi::c_ulong)),
            b'v' => {
                let flags = *(flags_ptr as *const kernel::ffi::c_ulong);
                format_flags(buf, end, flags, VMAFLAG_NAMES.as_ptr())
            }
            b'g' => {
                let flags = *(flags_ptr as *const u32) as kernel::ffi::c_ulong;
                format_flags(buf, end, flags, GFPFLAG_NAMES.as_ptr())
            }
            _ => error_string(buf, end, b"(%pG?)\0".as_ptr() as *const c_char, spec),
        }
    }
}

// ---------------------------------------------------------------------------
// fwnode/device_node/clock/hash-pointers (upstream 2170-2560)
//
// Config resolution (verified against build .config):
//   CONFIG_OF unset        — device_node_string reduces to the (%pOF?) error
//                            path exactly as IS_ENABLED(CONFIG_OF) compiles it
//   CONFIG_HAVE_CLK unset  — clock() reduces to the (%pC?) error path
//   CONFIG_BLOCK unset     — bdev_name compiled out upstream (kept here as
//                            dead transcription for cross-config fidelity)
// ---------------------------------------------------------------------------

#[allow(improper_ctypes)]
unsafe extern "C" {
    fn fwnode_count_parents(fwnode: *const bindings::fwnode_handle) -> i32;
    fn fwnode_get_nth_parent(fwnode: *const bindings::fwnode_handle, depth: u32) -> *mut bindings::fwnode_handle;
    fn fwnode_get_name_prefix(fwnode: *const bindings::fwnode_handle) -> *const c_char;
    fn fwnode_get_name(fwnode: *const bindings::fwnode_handle) -> *const c_char;
}

/// `fwnode_handle_put` — exact static-inline composition:
/// fwnode_call_void_op(fwnode, put) dispatches through ops when present.
unsafe fn fwnode_handle_put(fwnode: *mut bindings::fwnode_handle) {
    unsafe {
        if fwnode.is_null() {
            return;
        }
        let ops = (*fwnode).ops;
        if !ops.is_null() {
            if let Some(put) = (*ops).put {
                put(fwnode);
            }
        }
    }
}

/// `fwnode_full_name_string` — exact: root-to-node walk with ref drops.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn fwnode_full_name_string(
    fwnode: *mut bindings::fwnode_handle,
    buf: *mut c_char,
    end: *mut c_char,
) -> *mut c_char {
    unsafe {
        let mut buf = buf;
        // Loop starting from the root node to the current node.
        let mut depth = fwnode_count_parents(fwnode);
        while depth >= 0 {
            // Only get a reference for other nodes (i.e. parent nodes).
            // fwnode refcount may be 0 here.
            let __fwnode = if depth != 0 {
                fwnode_get_nth_parent(fwnode, depth as u32)
            } else {
                fwnode
            };

            buf = string(buf, end, fwnode_get_name_prefix(__fwnode), DEFAULT_STR_SPEC);
            buf = string(buf, end, fwnode_get_name(__fwnode), DEFAULT_STR_SPEC);

            if depth != 0 {
                fwnode_handle_put(__fwnode);
            }
            depth -= 1;
        }
        buf
    }
}

/// `fwnode_string` — exact (%pfw).
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn fwnode_string(
    buf: *mut c_char,
    end: *mut c_char,
    fwnode: *mut bindings::fwnode_handle,
    spec: PrintfSpec,
    fmt: *const c_char,
) -> *mut c_char {
    unsafe {
        let mut str_spec = spec;
        let buf_start = buf;

        str_spec.field_width = -1;

        if *fmt as u8 != b'w' {
            return error_string(buf, end, b"(%pf?)\0".as_ptr() as *const c_char, spec);
        }

        let mut buf = buf;
        if check_pointer(&mut buf, end, fwnode as *const c_void, spec) != 0 {
            return buf;
        }

        let fmt = fmt.wrapping_add(1);
        match *fmt as u8 {
            b'P' => {
                // name
                buf = string(buf, end, fwnode_get_name(fwnode), str_spec);
            }
            _ => {
                // full_name (case 'f' and default)
                buf = fwnode_full_name_string(fwnode, buf, end);
            }
        }

        widen_string(buf, (((buf as usize).wrapping_sub((buf_start) as usize)) as isize) as usize as i32, end, spec)
    }
}

/// `device_node_string` — config-reduced exact transcription.
///
/// With CONFIG_OF unset, IS_ENABLED(CONFIG_OF) compiles the entire OF body
/// away; only the fmt[0] validation and error path survive. The strcspn
/// specifier-scan logic and all per-specifier handlers are dead upstream in
/// this exact configuration.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn device_node_string(
    buf: *mut c_char,
    end: *mut c_char,
    dn: *mut c_void,
    spec: PrintfSpec,
    fmt: *const c_char,
) -> *mut c_char {
    unsafe {
        let _ = dn;
        if *fmt as u8 != b'F' {
            return error_string(buf, end, b"(%pO?)\0".as_ptr() as *const c_char, spec);
        }
        // !IS_ENABLED(CONFIG_OF) — exact
        error_string(buf, end, b"(%pOF?)\0".as_ptr() as *const c_char, spec)
    }
}

/// `clock` — config-reduced exact transcription.
///
/// With CONFIG_HAVE_CLK unset the entire body compiles to the error path.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn clock(
    buf: *mut c_char,
    end: *mut c_char,
    clk: *mut c_void,
    spec: PrintfSpec,
    fmt: *const c_char,
) -> *mut c_char {
    unsafe {
        let _ = clk;
        let _ = fmt;
        // !IS_ENABLED(CONFIG_HAVE_CLK) — exact
        error_string(buf, end, b"(%pC?)\0".as_ptr() as *const c_char, spec)
    }
}

/// `resource_or_range` — exact dispatch helper.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn resource_or_range(
    fmt: *const c_char,
    buf: *mut c_char,
    end: *mut c_char,
    ptr: *mut c_void,
    spec: PrintfSpec,
) -> *mut c_char {
    unsafe {
        if *fmt as u8 == b'r' && *fmt.wrapping_add(1) as u8 == b'a' {
            return range_string(buf, end, ptr as *const bindings::range, spec, fmt);
        }
        resource_string(buf, end, ptr as *mut bindings::resource, spec, fmt)
    }
}

// ---------------------------------------------------------------------------
// hash_pointers boot-parameter machinery (upstream 2475-2560)
//
// The logic functions transcribed exactly; the early_param registration is
// init-wiring deferred to the final wiring phase per the direction doc.
// ---------------------------------------------------------------------------

/// hash_pointers mode enum values.
const HASH_PTR_AUTO: i32 = 0;
const HASH_PTR_ALWAYS: i32 = 1;
const HASH_PTR_NEVER: i32 = 2;

/// `hash_pointers_finalize` — exact: mode-driven no_hash_pointers decision
/// plus the full unhashed-address security notice. Called from mm/slub.c at
/// slab initialization. pr_warn composes the very machinery implemented in
/// this file — a runtime call chain, not a circular dependency.
#[no_mangle]
pub unsafe extern "C" fn hash_pointers_finalize(slub_debug: bool) {
    unsafe {
        no_hash_pointers = match HASH_POINTERS_MODE {
            HASH_PTR_ALWAYS => false,
            HASH_PTR_NEVER => true,
            // HASH_PTR_AUTO and default
            _ => slub_debug,
        };

        if !no_hash_pointers {
            return;
        }

        pr_warn!("**********************************************************\n");
        pr_warn!("**   NOTICE NOTICE NOTICE NOTICE NOTICE NOTICE NOTICE   **\n");
        pr_warn!("**                                                      **\n");
        pr_warn!("** This system shows unhashed kernel memory addresses   **\n");
        pr_warn!("** via the console, logs, and other interfaces. This    **\n");
        pr_warn!("** might reduce the security of your system.            **\n");
        pr_warn!("**                                                      **\n");
        pr_warn!("** If you see this message and you are not debugging    **\n");
        pr_warn!("** the kernel, report this immediately to your system   **\n");
        pr_warn!("** administrator!                                       **\n");
        pr_warn!("**                                                      **\n");
        pr_warn!("** Use hash_pointers=always to force this mode off      **\n");
        pr_warn!("**                                                      **\n");
        pr_warn!("**   NOTICE NOTICE NOTICE NOTICE NOTICE NOTICE NOTICE   **\n");
        pr_warn!("**********************************************************\n");
    }
}

/// `hash_pointers_mode_parse` — exact logic: parse mode string, update state.
/// Returns (mode, no_hash_pointers) pair; logging deferred to wiring.
unsafe fn hash_pointers_mode_parse_logic(str_: *const c_char) -> (i32, bool) {
    unsafe {
        let mut no_hash_local = false;
        let mode;

        if str_.is_null() {
            mode = HASH_PTR_AUTO;
        } else if strcmp(str_, b"auto\0".as_ptr() as *const c_char) == 0 {
            mode = HASH_PTR_AUTO;
        } else if strcmp(str_, b"never\0".as_ptr() as *const c_char) == 0 {
            mode = HASH_PTR_NEVER;
            no_hash_local = true;
        } else if strcmp(str_, b"always\0".as_ptr() as *const c_char) == 0 {
            mode = HASH_PTR_ALWAYS;
        } else {
            mode = HASH_PTR_AUTO;
        }

        (mode, no_hash_local)
    }
}

// ---------------------------------------------------------------------------
// pointer() — the master %p dispatch (upstream 2534-2630)
//
// Config resolution: CONFIG_HAVE_FUNCTION_DESCRIPTORS unset on x86-64, so
// dereference_symbol_descriptor is the identity function exactly. CONFIG_RUST
// is set — the %pA path is live; rust_fmt_argument is provided by the
// kernel's own rust/kernel/print.rs.
// ---------------------------------------------------------------------------

#[allow(improper_ctypes)]
unsafe extern "C" {
    fn rust_fmt_argument(buf: *mut c_char, end: *mut c_char, ptr: *mut c_void) -> *mut c_char;
}

/// IS_ERR exact — unsigned comparison against -MAX_ERRNO.
#[inline(always)]
fn is_err(ptr: *const c_void) -> bool {
    (ptr as usize) >= (0usize).wrapping_sub(bindings::MAX_ERRNO as usize)
}

/// `va_format` — exact transcription. va_copy is memcpy of the tag on this
/// target (LLVM lowers VACOPY to memcpy exactly); the copied bytes transmute
/// to the ABI-identical VaList representation, and the move into vsnprintf
/// is the ownership-model va_end.
unsafe fn va_format(
    buf: *mut c_char,
    end: *mut c_char,
    va_fmt: *const bindings::va_format,
    spec: PrintfSpec,
) -> *mut c_char {
    unsafe {
        let mut buf = buf;
        if check_pointer(&mut buf, end, va_fmt as *const c_void, spec) != 0 {
            return buf;
        }

        // va_copy(va, *va_fmt->va) — tag memcpy exact
        let tag: bindings::__va_list_tag =
            core::ptr::read((*va_fmt).va as *const bindings::__va_list_tag);
        let va: VaList<'_> = core::mem::transmute(tag);
        let n = vsnprintf(buf, if end > buf { (((end as usize).wrapping_sub((buf) as usize)) as isize) as usize } else { 0 }, (*va_fmt).fmt, va);
        buf = buf.wrapping_add(n as usize);

        buf
    }
}

/// `dereference_symbol_descriptor` — identity exactly (no function
/// descriptors on this architecture).
#[inline(always)]
fn dereference_symbol_descriptor(ptr: *mut c_void) -> *mut c_void {
    ptr
}

/// `pointer` — exact transcription of the master dispatch switch.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn pointer(
    fmt: *const c_char,
    buf: *mut c_char,
    end: *mut c_char,
    ptr: *mut c_void,
    spec: PrintfSpec,
) -> *mut c_char {
    unsafe {
        match *fmt as u8 {
            b'S' | b's' => {
                let ptr = dereference_symbol_descriptor(ptr);
                // fallthrough into 'B'
                symbol_string(buf, end, ptr, spec, fmt)
            }
            b'B' => symbol_string(buf, end, ptr, spec, fmt),
            b'R' | b'r' => resource_or_range(fmt, buf, end, ptr, spec),
            b'h' => hex_string(buf, end, ptr as *const u8, spec, fmt),
            b'b' => match *fmt.wrapping_add(1) as u8 {
                b'l' => bitmap_list_string(buf, end, ptr as *const usize, spec, fmt),
                _ => bitmap_string(buf, end, ptr as *const usize, spec, fmt),
            },
            b'M' | b'm' => mac_address_string(buf, end, ptr as *const u8, spec, fmt),
            b'I' | b'i' => ip_addr_string(buf, end, ptr as *const c_void, spec, fmt),
            b'E' => escaped_string(buf, end, ptr as *const u8, spec, fmt),
            b'U' => uuid_string(buf, end, ptr as *const u8, spec, fmt),
            b'V' => va_format(buf, end, ptr as *const bindings::va_format, spec),
            b'K' => restricted_pointer(buf, end, ptr, spec),
            b'N' => netdev_bits(buf, end, ptr as *const c_void, spec, fmt),
            b'4' => fourcc_string(buf, end, ptr as *const u32, spec, fmt),
            b'a' => address_val(buf, end, ptr as *const c_void, spec, fmt),
            b'd' => dentry_name(buf, end, ptr as *const bindings::dentry, spec, fmt),
            b't' => time_and_date(buf, end, ptr, spec, fmt),
            b'C' => clock(buf, end, ptr, spec, fmt),
            b'D' => file_dentry_name(buf, end, ptr as *const bindings::file, spec, fmt),
            // CONFIG_BLOCK unset — case 'g' (bdev_name) compiled out upstream
            b'G' => flags_string(buf, end, ptr, spec, fmt),
            b'O' => device_node_string(buf, end, ptr, spec, fmt.wrapping_add(1)),
            b'f' => fwnode_string(buf, end, ptr as *mut bindings::fwnode_handle, spec, fmt.wrapping_add(1)),
            b'A' => {
                // IS_ENABLED(CONFIG_RUST) is true in this build
                rust_fmt_argument(buf, end, ptr)
            }
            b'x' => pointer_string(buf, end, ptr as *const c_void, spec),
            b'e' => {
                // %pe with a non-ERR_PTR gets treated as plain %p
                if !is_err(ptr as *const c_void) {
                    return default_pointer(buf, end, ptr as *const c_void, spec);
                }
                err_ptr(buf, end, ptr, spec)
            }
            b'u' | b'k' => match *fmt.wrapping_add(1) as u8 {
                b's' => string(buf, end, ptr as *const c_char, spec),
                _ => error_string(buf, end, b"(einval)\0".as_ptr() as *const c_char, spec),
            },
            _ => default_pointer(buf, end, ptr as *const c_void, spec),
        }
    }
}

// ---------------------------------------------------------------------------
// format_decode + vsnprintf core engine + entry-point family
// (upstream 2631-3160)
//
// va_list discipline per the validated kasprintf migration precedent:
// core::ffi::VaList is the ABI-compatible C va_list representation;
// next_arg is va_arg; clone is va_copy; drop is va_end.
// ---------------------------------------------------------------------------

use core::ffi::VaList;

/// format_state enum values — exact.
const FORMAT_STATE_NONE: u8 = 0;
const FORMAT_STATE_NUM: u8 = 1;
const FORMAT_STATE_WIDTH: u8 = 2;
const FORMAT_STATE_PRECISION: u8 = 3;
const FORMAT_STATE_CHAR: u8 = 4;
const FORMAT_STATE_STR: u8 = 5;
const FORMAT_STATE_PTR: u8 = 6;
const FORMAT_STATE_PERCENT_CHAR: u8 = 7;
const FORMAT_STATE_INVALID: u8 = 8;

/// `struct fmt` — exact.
#[derive(Clone, Copy)]
struct Fmt {
    str_: *const c_char,
    state: u8,
    size: u8,
}

/// `spec_flag` — exact lookup-table semantics (only ' ','#','+','-','0'
/// nonzero, indexed by c-32).
fn spec_flag(c: u8) -> u8 {
    // table size is one past the highest nonzero entry ('0'-32 = 16)
    let idx = c.wrapping_sub(32);
    if idx > (b'0' - 32) {
        return 0;
    }
    match c {
        b' ' => SPACE,
        b'#' => SPECIAL,
        b'+' => PLUS,
        b'-' => LEFT,
        b'0' => ZEROPAD,
        _ => 0,
    }
}

/// clamp exact composition.
fn clamp_i32(val: i32, lo: i32, hi: i32) -> i32 {
    if val < lo {
        lo
    } else if val > hi {
        hi
    } else {
        val
    }
}

/// warn-once per callsite — established migration pattern (min_heap precedent).
fn warn_once(fired: &core::sync::atomic::AtomicBool) {
    if !fired.swap(true, core::sync::atomic::Ordering::Relaxed) {
        let _ = kernel::warn_on!(true);
    }
}

/// `set_field_width` — exact clamp + out-of-range warn.
fn set_field_width(spec: &mut PrintfSpec, width: i32) {
    static FIRED: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);
    spec.field_width = clamp_i32(width, -FIELD_WIDTH_MAX, FIELD_WIDTH_MAX);
    if spec.field_width != width {
        warn_once(&FIRED);
    }
}

/// `set_precision` — exact clamp + too-large warn.
fn set_precision(spec: &mut PrintfSpec, prec: i32) {
    static FIRED: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);
    // upstream assigns the clamped int to the s16 precision bitfield; the
    // clamp bound PRECISION_MAX = 2^15-1 fits exactly, no truncation occurs
    spec.precision = clamp_i32(prec, 0, PRECISION_MAX) as i16;
    if (spec.precision as i32) < prec {
        warn_once(&FIRED);
    }
}

/// lookup_state table entry — exact.
fn lookup_state(c: u8) -> (u8, u8, u8, u8) {
    // (state, size, flags_or_double_size, base) — sizes exact for x86-64:
    // int=4 long=8 longlong=8 short=2 char=1 size_t=8 ptrdiff_t=8
    match c {
        b'l' => (0, 8, 8, 0),
        b'L' => (0, 8, 0, 0),
        b'h' => (0, 2, 1, 0),
        b'H' => (0, 1, 0, 0),
        b'z' => (0, 8, 0, 0),
        b't' => (0, 8, 0, 0),
        b'c' => (FORMAT_STATE_CHAR, 0, 0, 0),
        b's' => (FORMAT_STATE_STR, 0, 0, 0),
        b'p' => (FORMAT_STATE_PTR, 0, 0, 0),
        b'%' => (FORMAT_STATE_PERCENT_CHAR, 0, 0, 0),
        b'o' => (FORMAT_STATE_NUM, 0, 0, 8),
        b'x' => (FORMAT_STATE_NUM, 0, SMALL, 16),
        b'X' => (FORMAT_STATE_NUM, 0, 0, 16),
        b'd' => (FORMAT_STATE_NUM, 0, SIGN, 10),
        b'i' => (FORMAT_STATE_NUM, 0, SIGN, 10),
        b'u' => (FORMAT_STATE_NUM, 0, 0, 10),
        _ => (0, 0, 0, 0),
    }
}

#[inline(always)]
fn isdigit(c: u8) -> bool {
    c.wrapping_sub(b'0') <= 9
}
#[inline(always)]
fn isalnum(c: u8) -> bool {
    isdigit(c) || (c | 0x20).wrapping_sub(b'a') <= 25
}

/// `format_decode` — exact transcription of the goto-structured state
/// machine. The width/precision early-entry paths are transcribed as
/// structured section-skips with identical semantics.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn format_decode(mut fmt: Fmt, spec: &mut PrintfSpec) -> Fmt {
    unsafe {
        let start = fmt.str_;
        let mut entry_precision = false;
        let mut entry_qualifier = false;

        // we finished early by reading the field width
        if fmt.state == FORMAT_STATE_WIDTH {
            if spec.field_width < 0 {
                spec.field_width = -spec.field_width;
                spec.flags |= LEFT;
            }
            fmt.state = FORMAT_STATE_NONE;
            entry_precision = true;
        } else if fmt.state == FORMAT_STATE_PRECISION {
            // we finished early by reading the precision
            if spec.precision < 0 {
                spec.precision = 0;
            }  // i16 exact
            fmt.state = FORMAT_STATE_NONE;
            entry_qualifier = true;
        }

        if !entry_precision && !entry_qualifier {
            // By default
            fmt.state = FORMAT_STATE_NONE;

            while *fmt.str_ != 0 {
                if *fmt.str_ as u8 == b'%' {
                    break;
                }
                fmt.str_ = fmt.str_.wrapping_add(1);
            }

            // Return the current non-format string
            if fmt.str_ != start || *fmt.str_ == 0 {
                return fmt;
            }

            // Process flags. This also skips the first '%'
            spec.flags = 0;
            loop {
                // this also skips first '%'
                fmt.str_ = fmt.str_.wrapping_add(1);
                let flag = spec_flag(*fmt.str_ as u8);
                spec.flags |= flag;
                if flag == 0 {
                    break;
                }
            }

            // get field width
            spec.field_width = -1;

            if isdigit(*fmt.str_ as u8) {
                let w = skip_atoi(&mut fmt.str_);
                set_field_width(spec, w);
            } else if *fmt.str_ as u8 == b'*' {
                // it's the next argument
                fmt.state = FORMAT_STATE_WIDTH;
                fmt.str_ = fmt.str_.wrapping_add(1);
                return fmt;
            }
        }

        if !entry_qualifier {
            // precision: get the precision
            spec.precision = -1;
            if *fmt.str_ as u8 == b'.' {
                fmt.str_ = fmt.str_.wrapping_add(1);
                if isdigit(*fmt.str_ as u8) {
                    let p = skip_atoi(&mut fmt.str_);
                    set_precision(spec, p);
                } else if *fmt.str_ as u8 == b'*' {
                    // it's the next argument
                    fmt.state = FORMAT_STATE_PRECISION;
                    fmt.str_ = fmt.str_.wrapping_add(1);
                    return fmt;
                }
            }
        }

        // qualifier: Set up default numeric format
        spec.base = 10; // u8 exact
        fmt.state = FORMAT_STATE_NUM;
        fmt.size = core::mem::size_of::<i32>() as u8;

        let mut c = *fmt.str_ as u8;
        let mut p = lookup_state(c);
        if p.1 != 0 {
            fmt.size = p.1;
            if p.2 != 0 && *fmt.str_ as u8 == *fmt.str_.wrapping_add(1) as u8 {
                fmt.size = p.2;
                fmt.str_ = fmt.str_.wrapping_add(1);
            }
            fmt.str_ = fmt.str_.wrapping_add(1);
            c = *fmt.str_ as u8;
            p = lookup_state(c);
        }
        if p.0 != 0 {
            if p.3 != 0 {
                spec.base = p.3;
            }
            spec.flags |= p.2;
            fmt.state = p.0;
            fmt.str_ = fmt.str_.wrapping_add(1);
            return fmt;
        }

        static UNSUPPORTED_FIRED: core::sync::atomic::AtomicBool =
            core::sync::atomic::AtomicBool::new(false);
        warn_once(&UNSUPPORTED_FIRED);
        fmt.state = FORMAT_STATE_INVALID;
        fmt
    }
}

/// `convert_num_spec` — exact truncation/sign semantics.
fn convert_num_spec(val: u32, size: u8, spec: PrintfSpec) -> u64 {
    let shift = 32u32 - size as u32 * 8;

    let val = val << shift;
    if spec.flags & SIGN == 0 {
        return (val >> shift) as u64;
    }
    ((val as i32) >> shift) as i64 as u64
}

/// `vsnprintf` — exact transcription of the core engine.
///
/// Exported with the C ABI exactly; `VaList` is the ABI-compatible va_list
/// representation per the validated kasprintf migration precedent.
///
/// # Safety
///
/// `buf` must be valid for `size` bytes (or null when size is zero), `fmt_str`
/// a valid NUL-terminated kernel printf format string, and `args` must carry
/// exactly the arguments the format consumes.
#[no_mangle]
pub unsafe extern "C" fn vsnprintf(
    buf: *mut c_char,
    size: usize,
    fmt_str: *const c_char,
    mut args: VaList<'_>,
) -> c_int {
    unsafe {
        let mut spec = PrintfSpec {
            base: 0,
            field_width: 0,
            precision: 0,
            flags: 0,
        };
        let mut fmt = Fmt {
            str_: fmt_str,
            state: FORMAT_STATE_NONE,
            size: 0,
        };

        // Reject out-of-range values early. Large positive sizes are
        // used for unknown buffer sizes.
        if size > i32::MAX as usize {
            static SIZE_FIRED: core::sync::atomic::AtomicBool =
                core::sync::atomic::AtomicBool::new(false);
            warn_once(&SIZE_FIRED);
            return 0;
        }

        let mut str_ = buf;
        // wrapping arithmetic exactly as C: end may wrap the address space
        // for huge sizes (INT_MAX via vsprintf/sprintf); the guard below must
        // survive optimization, hence integer-domain comparison
        let mut end = buf.wrapping_add(size);

        // Make sure end is always >= buf
        if (end as usize) < (buf as usize) {
            end = !0usize as *mut c_char;
        }

        while *fmt.str_ != 0 {
            let old_fmt = fmt.str_;

            fmt = format_decode(fmt, &mut spec);

            match fmt.state {
                FORMAT_STATE_NONE => {
                    let read = (((fmt.str_ as usize).wrapping_sub((old_fmt) as usize)) as isize) as usize as i32;
                    if str_ < end {
                        let mut copy = read as usize;
                        if copy > (((end as usize).wrapping_sub((str_) as usize)) as isize) as usize {
                            copy = (((end as usize).wrapping_sub((str_) as usize)) as isize) as usize;
                        }
                        core::ptr::copy_nonoverlapping(old_fmt, str_, copy);
                    }
                    str_ = str_.wrapping_add(read as usize);
                    continue;
                }
                FORMAT_STATE_NUM => {
                    let num: u64;
                    if fmt.size as usize > core::mem::size_of::<i32>() {
                        num = args.next_arg::<i64>() as u64;
                    } else {
                        num = convert_num_spec(args.next_arg::<i32>() as u32, fmt.size, spec);
                    }
                    str_ = number(str_, end, num, spec);
                    continue;
                }
                FORMAT_STATE_WIDTH => {
                    let w = args.next_arg::<i32>();
                    set_field_width(&mut spec, w);
                    continue;
                }
                FORMAT_STATE_PRECISION => {
                    let p = args.next_arg::<i32>();
                    set_precision(&mut spec, p);
                    continue;
                }
                FORMAT_STATE_CHAR => {
                    if spec.flags & LEFT == 0 {
                        spec.field_width -= 1;
                        while spec.field_width > 0 {
                            if str_ < end {
                                *str_ = b' ' as c_char;
                            }
                            str_ = str_.wrapping_add(1);
                            spec.field_width -= 1;
                        }
                    }
                    let c = args.next_arg::<i32>() as u8;
                    if str_ < end {
                        *str_ = c as c_char;
                    }
                    str_ = str_.wrapping_add(1);
                    spec.field_width -= 1;
                    while spec.field_width > 0 {
                        if str_ < end {
                            *str_ = b' ' as c_char;
                        }
                        str_ = str_.wrapping_add(1);
                        spec.field_width -= 1;
                    }
                    continue;
                }
                FORMAT_STATE_STR => {
                    let s = args.next_arg::<*mut c_char>();
                    str_ = string(str_, end, s, spec);
                    continue;
                }
                FORMAT_STATE_PTR => {
                    let p = args.next_arg::<*mut c_void>();
                    str_ = pointer(fmt.str_, str_, end, p, spec);
                    while isalnum(*fmt.str_ as u8) {
                        fmt.str_ = fmt.str_.wrapping_add(1);
                    }
                    continue;
                }
                FORMAT_STATE_PERCENT_CHAR => {
                    if str_ < end {
                        *str_ = b'%' as c_char;
                    }
                    str_ = str_.wrapping_add(1);
                    continue;
                }
                _ => {
                    // Presumably the arguments passed gcc's type checking,
                    // but there is no safe or sane way for us to continue
                    // parsing the format and fetching from the va_list; the
                    // remaining specifiers and arguments would be out of
                    // sync.
                    break;
                }
            }
        }

        if size > 0 {
            if str_ < end {
                *str_ = 0;
            } else {
                *end.wrapping_sub(1) = 0;
            }
        }

        // the trailing null byte doesn't count towards the total
        let mut ret_size = (((str_ as usize).wrapping_sub((buf) as usize)) as isize) as usize;

        // Make sure the return value is within the positive integer range
        if ret_size > i32::MAX as usize {
            static RET_FIRED: core::sync::atomic::AtomicBool =
                core::sync::atomic::AtomicBool::new(false);
            warn_once(&RET_FIRED);
            ret_size = i32::MAX as usize;
        }
        ret_size as c_int
    }
}

/// `vscnprintf` — exact.
///
/// # Safety
/// Same contract as `vsnprintf`.
#[no_mangle]
pub unsafe extern "C" fn vscnprintf(
    buf: *mut c_char,
    size: usize,
    fmt: *const c_char,
    args: VaList<'_>,
) -> c_int {
    unsafe {
        if size == 0 {
            return 0;
        }

        let i = vsnprintf(buf, size, fmt, args);

        if (i as usize) < size {
            return i;
        }

        size as c_int - 1
    }
}

/// `snprintf` — exact variadic entry.
///
/// # Safety
/// Same contract as `vsnprintf`; variadic arguments must match the format.
#[no_mangle]
pub unsafe extern "C" fn snprintf(
    buf: *mut c_char,
    size: usize,
    fmt: *const c_char,
    args: ...
) -> c_int {
    unsafe { vsnprintf(buf, size, fmt, args) }
}

/// `scnprintf` — exact variadic entry.
///
/// # Safety
/// Same contract as `vsnprintf`; variadic arguments must match the format.
#[no_mangle]
pub unsafe extern "C" fn scnprintf(
    buf: *mut c_char,
    size: usize,
    fmt: *const c_char,
    args: ...
) -> c_int {
    unsafe { vscnprintf(buf, size, fmt, args) }
}

/// `vsprintf` — exact.
///
/// # Safety
/// Same contract as `vsnprintf` with unbounded output buffer.
#[no_mangle]
pub unsafe extern "C" fn vsprintf(
    buf: *mut c_char,
    fmt: *const c_char,
    args: VaList<'_>,
) -> c_int {
    unsafe { vsnprintf(buf, i32::MAX as usize, fmt, args) }
}

/// `sprintf` — exact variadic entry.
///
/// # Safety
/// Same contract as `vsnprintf` with unbounded output buffer.
#[no_mangle]
pub unsafe extern "C" fn sprintf(
    buf: *mut c_char,
    fmt: *const c_char,
    args: ...
) -> c_int {
    unsafe { vsnprintf(buf, i32::MAX as usize, fmt, args) }
}

// ---------------------------------------------------------------------------
// scanf half — vsscanf/sscanf (upstream 3440-3750)
//
// Bit operations transcribed instruction-exact per the validated batch-0181
// bitops layer; bitmap_complement composes the migrated bitmap_rust export
// exactly as the upstream header inline does.
// ---------------------------------------------------------------------------

#[allow(improper_ctypes)]
unsafe extern "C" {
    fn __bitmap_complement(dst: *mut usize, src: *const usize, bits: u32);
}

/// `arch___set_bit` — non-atomic bts, instruction-exact.
#[inline(always)]
unsafe fn arch___set_bit(nr: u64, addr: *mut usize) {
    unsafe {
        core::arch::asm!(
            "btsq {nr}, ({addr})",
            addr = in(reg) addr,
            nr = in(reg) nr,
            options(att_syntax)
        );
    }
}

/// `arch___clear_bit` — non-atomic btr, instruction-exact.
#[inline(always)]
unsafe fn arch___clear_bit(nr: u64, addr: *mut usize) {
    unsafe {
        core::arch::asm!(
            "btrq {nr}, ({addr})",
            addr = in(reg) addr,
            nr = in(reg) nr,
            options(att_syntax)
        );
    }
}

/// `test_bit` — non-atomic bt carry-return, exact composition.
#[inline(always)]
unsafe fn test_bit(nr: u64, addr: *const usize) -> bool {
    unsafe {
        let word = *addr.wrapping_add((nr / 64) as usize);
        (word >> (nr % 64)) & 1 != 0
    }
}

/// `bitmap_complement` — exact header-inline composition over the migrated
/// bitmap worker.
#[inline(always)]
unsafe fn bitmap_complement(dst: *mut usize, src: *const usize, bits: u32) {
    unsafe { __bitmap_complement(dst, src, bits) }
}

/// `skip_spaces` — exact static-inline.
#[inline(always)]
unsafe fn skip_spaces(str_: *const c_char) -> *const c_char {
    unsafe {
        let mut s = str_;
        while isspace(*s as u8) {
            s = s.wrapping_add(1);
        }
        s
    }
}

#[inline(always)]
fn isspace(c: u8) -> bool {
    c == b' ' || (0x09..=0x0d).contains(&c)
}
#[inline(always)]
fn isxdigit(c: u8) -> bool {
    isdigit(c) || (c | 0x20).wrapping_sub(b'a') <= 5
}
#[inline(always)]
fn isodigit(c: u8) -> bool {
    c.wrapping_sub(b'0') <= 7
}
#[inline(always)]
fn tolower(c: u8) -> u8 {
    if c.wrapping_sub(b'A') <= 25 {
        c + 32
    } else {
        c
    }
}

const SHRT_MAX: i16 = 32767;

/// `vsscanf` — exact transcription of the full scan engine.
///
/// # Safety
/// Variadic argument pointers must match the format conversions exactly,
/// as upstream.
#[no_mangle]
pub unsafe extern "C" fn vsscanf(
    buf: *const c_char,
    fmt: *const c_char,
    mut args: VaList<'_>,
) -> c_int {
    unsafe {
        let mut str_ = buf;
        let mut next: *mut c_char = core::ptr::null_mut();
        let mut digit: u8;
        let mut num = 0i32;
        let mut qualifier: u8;
        let mut base: u32;
        let mut val_s: i64;
        let mut val_u: u64;
        let mut field_width: i16;
        let mut is_sign: bool;
        let mut fmt = fmt;

        while *fmt != 0 {
            // skip any white space in format; white space in format matches
            // any amount of white space, including none, in the input
            if isspace(*fmt as u8) {
                fmt = skip_spaces(fmt.wrapping_add(1));
                str_ = skip_spaces(str_);
            }

            // anything that is not a conversion must match exactly
            if *fmt as u8 != b'%' && *fmt != 0 {
                let f = *fmt as u8;
                fmt = fmt.wrapping_add(1);
                let s = *str_ as u8;
                str_ = str_.wrapping_add(1);
                if f != s {
                    break;
                }
                continue;
            }

            if *fmt == 0 {
                break;
            }
            fmt = fmt.wrapping_add(1);

            // skip this conversion: advance both strings to next white space
            if *fmt as u8 == b'*' {
                if *str_ == 0 {
                    break;
                }
                while !isspace(*fmt as u8) && *fmt as u8 != b'%' && *fmt != 0 {
                    // '%*[' not yet supported, invalid format
                    if *fmt as u8 == b'[' {
                        return num;
                    }
                    fmt = fmt.wrapping_add(1);
                }
                while !isspace(*str_ as u8) && *str_ != 0 {
                    str_ = str_.wrapping_add(1);
                }
                continue;
            }

            // get field width
            field_width = -1;
            if isdigit(*fmt as u8) {
                field_width = skip_atoi(&mut fmt) as i16;
                if field_width <= 0 {
                    break;
                }
            }

            // get conversion qualifier
            qualifier = 0xff; // -1 exact
            if *fmt as u8 == b'h' || tolower(*fmt as u8) == b'l' || *fmt as u8 == b'z' {
                qualifier = *fmt as u8;
                fmt = fmt.wrapping_add(1);
                if qualifier == *fmt as u8 {
                    if qualifier == b'h' {
                        qualifier = b'H';
                        fmt = fmt.wrapping_add(1);
                    } else if qualifier == b'l' {
                        qualifier = b'L';
                        fmt = fmt.wrapping_add(1);
                    }
                }
            }

            if *fmt == 0 {
                break;
            }

            if *fmt as u8 == b'n' {
                // return number of characters read so far
                let p = args.next_arg::<*mut i32>();
                *p = (((str_ as usize).wrapping_sub((buf) as usize)) as isize) as i32;
                fmt = fmt.wrapping_add(1);
                continue;
            }

            if *str_ == 0 {
                break;
            }

            base = 10;
            is_sign = false;

            let conv = *fmt as u8;
            fmt = fmt.wrapping_add(1);
            match conv {
                b'c' => {
                    let mut s = args.next_arg::<*mut c_char>();
                    if field_width == -1 {
                        field_width = 1;
                    }
                    loop {
                        *s = *str_;
                        s = s.wrapping_add(1);
                        str_ = str_.wrapping_add(1);
                        field_width -= 1;
                        if !(field_width > 0 && *str_ != 0) {
                            break;
                        }
                    }
                    num += 1;
                    continue;
                }
                b's' => {
                    let mut s = args.next_arg::<*mut c_char>();
                    if field_width == -1 {
                        field_width = SHRT_MAX;
                    }
                    // first, skip leading white space in buffer
                    str_ = skip_spaces(str_);

                    // now copy until next white space
                    while *str_ != 0 && !isspace(*str_ as u8) && {
                        let fw = field_width;
                        field_width -= 1;
                        fw != 0
                    } {
                        *s = *str_;
                        s = s.wrapping_add(1);
                        str_ = str_.wrapping_add(1);
                    }
                    *s = 0;
                    num += 1;
                    continue;
                }
                b'[' => {
                    let mut s = args.next_arg::<*mut c_char>();
                    // DECLARE_BITMAP(set, 256) = {0}
                    let mut set = [0usize; 4];
                    let mut len = 0u32;
                    let negate = *fmt as u8 == b'^';

                    // field width is required
                    if field_width == -1 {
                        return num;
                    }

                    if negate {
                        fmt = fmt.wrapping_add(1);
                    }

                    while *fmt != 0 && *fmt as u8 != b']' {
                        arch___set_bit(*fmt as u8 as u64, set.as_mut_ptr());
                        fmt = fmt.wrapping_add(1);
                        len += 1;
                    }

                    // no ']' or no character set found
                    if *fmt == 0 || len == 0 {
                        return num;
                    }
                    fmt = fmt.wrapping_add(1);

                    if negate {
                        bitmap_complement(set.as_mut_ptr(), set.as_ptr(), 256);
                        // exclude null '\0' byte
                        arch___clear_bit(0, set.as_mut_ptr());
                    }

                    // match must be non-empty
                    if !test_bit(*str_ as u8 as u64, set.as_ptr()) {
                        return num;
                    }

                    while test_bit(*str_ as u8 as u64, set.as_ptr()) && {
                        let fw = field_width;
                        field_width -= 1;
                        fw != 0
                    } {
                        *s = *str_;
                        s = s.wrapping_add(1);
                        str_ = str_.wrapping_add(1);
                    }
                    *s = 0;
                    num += 1;
                    continue;
                }
                b'o' => {
                    base = 8;
                }
                b'x' | b'X' => {
                    base = 16;
                }
                b'i' => {
                    base = 0;
                    is_sign = true;
                }
                b'd' => {
                    is_sign = true;
                }
                b'u' => {}
                b'%' => {
                    // looking for '%' in str
                    let s = *str_ as u8;
                    str_ = str_.wrapping_add(1);
                    if s != b'%' {
                        return num;
                    }
                    continue;
                }
                _ => {
                    // invalid format; stop here
                    return num;
                }
            }

            // have some sort of integer conversion.
            // first, skip white space in buffer
            str_ = skip_spaces(str_);

            digit = *str_ as u8;
            if is_sign && digit == b'-' {
                if field_width == 1 {
                    break;
                }
                digit = *str_.wrapping_add(1) as u8;
            }

            if digit == 0
                || (base == 16 && !isxdigit(digit))
                || (base == 10 && !isdigit(digit))
                || (base == 8 && !isodigit(digit))
                || (base == 0 && !isdigit(digit))
            {
                break;
            }

            let max = if field_width >= 0 {
                field_width as usize
            } else {
                i32::MAX as usize
            };
            if is_sign {
                val_s = simple_strntoll(str_, &mut next, base, max);
                val_u = val_s as u64;
            } else {
                val_u = simple_strntoull(str_, &mut next, base, max);
                val_s = val_u as i64;
            }

            match qualifier {
                b'H' => {
                    // that's 'hh' in format
                    if is_sign {
                        let p = args.next_arg::<*mut i8>();
                        *p = val_s as i8;
                    } else {
                        let p = args.next_arg::<*mut u8>();
                        *p = val_u as u8;
                    }
                }
                b'h' => {
                    if is_sign {
                        let p = args.next_arg::<*mut i16>();
                        *p = val_s as i16;
                    } else {
                        let p = args.next_arg::<*mut u16>();
                        *p = val_u as u16;
                    }
                }
                b'l' => {
                    if is_sign {
                        let p = args.next_arg::<*mut i64>();
                        *p = val_s;
                    } else {
                        let p = args.next_arg::<*mut u64>();
                        *p = val_u;
                    }
                }
                b'L' => {
                    if is_sign {
                        let p = args.next_arg::<*mut i64>();
                        *p = val_s;
                    } else {
                        let p = args.next_arg::<*mut u64>();
                        *p = val_u;
                    }
                }
                b'z' => {
                    let p = args.next_arg::<*mut usize>();
                    *p = val_u as usize;
                }
                _ => {
                    if is_sign {
                        let p = args.next_arg::<*mut i32>();
                        *p = val_s as i32;
                    } else {
                        let p = args.next_arg::<*mut u32>();
                        *p = val_u as u32;
                    }
                }
            }
            num += 1;

            if next.is_null() {
                break;
            }
            str_ = next;
        }

        num
    }
}

/// `sscanf` — exact variadic entry.
///
/// # Safety
/// Same contract as `vsscanf`.
#[no_mangle]
pub unsafe extern "C" fn sscanf(
    buf: *const c_char,
    fmt: *const c_char,
    args: ...
) -> c_int {
    unsafe { vsscanf(buf, fmt, args) }
}

// ---------------------------------------------------------------------------
// binary printf (upstream 3140-3460) — CONFIG_BINARY_PRINTF unset in this
// build: transcribed for cross-config completeness exactly, not exported.
//
// init machinery (upstream 840-870, 2326-2420): kptr_restrict export,
// vsprintf_init_hashval subsys_initcall, early_param registrations.
// ---------------------------------------------------------------------------

/// PTR_ALIGN exact composition.
#[inline(always)]
fn ptr_align(p: *mut c_char, a: usize) -> *mut c_char {
    (((p as usize) + a - 1) & !(a - 1)) as *mut c_char
}
#[inline(always)]
fn ptr_align_const(p: *const c_char, a: usize) -> *const c_char {
    (((p as usize) + a - 1) & !(a - 1)) as *const c_char
}

/// save_arg for 8-byte types — exact: u32-align, split store.
unsafe fn save_arg8(str_: &mut *mut c_char, end: *mut c_char, args: &mut VaList<'_>) -> u64 {
    unsafe {
        *str_ = ptr_align(*str_, 4);
        let val8 = args.next_arg::<u64>();
        if (*str_).wrapping_add(8) <= end {
            *(*str_ as *mut u32) = val8 as u32;
            *(*str_ as *mut u32).wrapping_add(1) = (val8 >> 32) as u32;
        }
        *str_ = (*str_).wrapping_add(8);
        val8
    }
}

/// save_arg for sub-8-byte types — exact: natural align, typed store of the
/// sign-extended int read.
unsafe fn save_arg4(str_: &mut *mut c_char, end: *mut c_char, args: &mut VaList<'_>, size: usize) -> u64 {
    unsafe {
        *str_ = ptr_align(*str_, size);
        let val4 = args.next_arg::<i32>() as u32;
        if (*str_).wrapping_add(size) <= end {
            match size {
                1 => *(*str_ as *mut u8) = val4 as i64 as u8,
                2 => *(*str_ as *mut u16) = val4 as i64 as u16,
                _ => *(*str_ as *mut u32) = val4,
            }
        }
        *str_ = (*str_).wrapping_add(size);
        val4 as u64
    }
}

/// `vbin_printf` — exact transcription.
///
/// # Safety
/// Same contract as `vsnprintf`; output is the packed binary argument buffer.
#[allow(dead_code)] // CONFIG_BINARY_PRINTF unset — cross-config completeness
unsafe fn vbin_printf(
    bin_buf: *mut u32,
    size: usize,
    fmt_str: *const c_char,
    mut args: VaList<'_>,
) -> c_int {
    unsafe {
        let mut fmt = Fmt {
            str_: fmt_str,
            state: FORMAT_STATE_NONE,
            size: 0,
        };
        let mut spec = PrintfSpec { base: 0, field_width: 0, precision: 0, flags: 0 };
        let mut str_ = bin_buf as *mut c_char;
        let end = (bin_buf.wrapping_add(size)) as *mut c_char;

        'outer: while *fmt.str_ != 0 {
            fmt = format_decode(fmt, &mut spec);

            match fmt.state {
                FORMAT_STATE_NONE | FORMAT_STATE_PERCENT_CHAR => {}
                FORMAT_STATE_INVALID => break 'outer,
                FORMAT_STATE_WIDTH | FORMAT_STATE_PRECISION => {
                    let width = save_arg4(&mut str_, end, &mut args, 4) as i32;
                    // Pointers may require the width
                    if *fmt.str_ as u8 == b'p' {
                        set_field_width(&mut spec, width);
                    }
                }
                FORMAT_STATE_CHAR => {
                    save_arg4(&mut str_, end, &mut args, 1);
                }
                FORMAT_STATE_STR => {
                    let mut save_str = args.next_arg::<*const c_char>();
                    let err_msg = check_pointer_msg(save_str as *const c_void);
                    if !err_msg.is_null() {
                        save_str = err_msg;
                    }
                    let len = strlen(save_str as *const core::ffi::c_char) + 1;
                    if str_.wrapping_add(len) < end {
                        core::ptr::copy_nonoverlapping(save_str, str_, len);
                    }
                    str_ = str_.wrapping_add(len);
                }
                FORMAT_STATE_PTR => {
                    // Dereferenced pointers must be done now
                    let c = *fmt.str_ as u8;
                    let direct = matches!(c, b'S' | b's' | b'x' | b'K' | b'e') || !isalnum(c);
                    if direct {
                        save_arg4(&mut str_, end, &mut args, 8);
                    } else {
                        let p = args.next_arg::<*mut c_void>();
                        str_ = pointer(fmt.str_, str_, end, p, spec);
                        if str_.wrapping_add(1) < end {
                            *str_ = 0;
                            str_ = str_.wrapping_add(1);
                        } else {
                            *end.wrapping_sub(1) = 0; // Must be nul terminated
                        }
                    }
                    // skip all alphanumeric pointer suffixes
                    while isalnum(*fmt.str_ as u8) {
                        fmt.str_ = fmt.str_.wrapping_add(1);
                    }
                }
                FORMAT_STATE_NUM => {
                    if fmt.size as usize > core::mem::size_of::<i32>() {
                        save_arg8(&mut str_, end, &mut args);
                    } else {
                        save_arg4(&mut str_, end, &mut args, 4);
                    }
                }
                _ => {}
            }
        }

        (ptr_align(str_, 4) as *mut u32).offset_from(bin_buf) as c_int
    }
}

/// get_arg for 8-byte types — exact: u32-align, split load.
unsafe fn get_arg8(args: &mut *const c_char) -> u64 {
    unsafe {
        *args = ptr_align_const(*args, 4);
        let lo = *(*args as *const u32) as u64;
        let hi = *((*args as *const u32).wrapping_add(1)) as u64;
        *args = (*args).wrapping_add(8);
        lo | (hi << 32)
    }
}

/// get_arg for sub-8-byte types — exact.
unsafe fn get_arg4(args: &mut *const c_char, size: usize) -> u32 {
    unsafe {
        *args = ptr_align_const(*args, size);
        let v = match size {
            1 => *(*args as *const u8) as u32,
            2 => *(*args as *const u16) as u32,
            _ => *(*args as *const u32),
        };
        *args = (*args).wrapping_add(size);
        v
    }
}

/// `bstr_printf` — exact transcription.
///
/// # Safety
/// `bin_buf` must be a buffer produced by `vbin_printf`.
#[allow(dead_code)] // CONFIG_BINARY_PRINTF unset — cross-config completeness
unsafe fn bstr_printf(
    buf: *mut c_char,
    size: usize,
    fmt_str: *const c_char,
    bin_buf: *const u32,
) -> c_int {
    unsafe {
        let mut fmt = Fmt {
            str_: fmt_str,
            state: FORMAT_STATE_NONE,
            size: 0,
        };
        let mut spec = PrintfSpec { base: 0, field_width: 0, precision: 0, flags: 0 };
        let mut args = bin_buf as *const c_char;

        if size > i32::MAX as usize {
            static SIZE_FIRED: core::sync::atomic::AtomicBool =
                core::sync::atomic::AtomicBool::new(false);
            warn_once(&SIZE_FIRED);
            return 0;
        }

        let mut str_ = buf;
        let mut end = buf.wrapping_add(size);

        // Make sure end is always >= buf
        if (end as usize) < (buf as usize) {
            end = !0usize as *mut c_char;
        }

        'outer: while *fmt.str_ != 0 {
            let old_fmt = fmt.str_;

            fmt = format_decode(fmt, &mut spec);
            match fmt.state {
                FORMAT_STATE_NONE => {
                    let read = (((fmt.str_ as usize).wrapping_sub((old_fmt) as usize)) as isize) as usize;
                    if str_ < end {
                        let mut copy = read;
                        if copy > (((end as usize).wrapping_sub((str_) as usize)) as isize) as usize {
                            copy = (((end as usize).wrapping_sub((str_) as usize)) as isize) as usize;
                        }
                        core::ptr::copy_nonoverlapping(old_fmt, str_, copy);
                    }
                    str_ = str_.wrapping_add(read);
                    continue;
                }
                FORMAT_STATE_WIDTH => {
                    let w = get_arg4(&mut args, 4) as i32;
                    set_field_width(&mut spec, w);
                    continue;
                }
                FORMAT_STATE_PRECISION => {
                    let p = get_arg4(&mut args, 4) as i32;
                    set_precision(&mut spec, p);
                    continue;
                }
                FORMAT_STATE_CHAR => {
                    if spec.flags & LEFT == 0 {
                        spec.field_width -= 1;
                        while spec.field_width > 0 {
                            if str_ < end {
                                *str_ = b' ' as c_char;
                            }
                            str_ = str_.wrapping_add(1);
                            spec.field_width -= 1;
                        }
                    }
                    let c = get_arg4(&mut args, 1) as u8;
                    if str_ < end {
                        *str_ = c as c_char;
                    }
                    str_ = str_.wrapping_add(1);
                    spec.field_width -= 1;
                    while spec.field_width > 0 {
                        if str_ < end {
                            *str_ = b' ' as c_char;
                        }
                        str_ = str_.wrapping_add(1);
                        spec.field_width -= 1;
                    }
                    continue;
                }
                FORMAT_STATE_STR => {
                    let str_arg = args;
                    args = args.wrapping_add(strlen(str_arg as *const core::ffi::c_char) + 1);
                    str_ = string(str_, end, str_arg, spec);
                    continue;
                }
                FORMAT_STATE_PTR => {
                    let c = *fmt.str_ as u8;
                    let mut process = matches!(c, b'S' | b's' | b'x' | b'K' | b'e');
                    if !process && !isalnum(c) {
                        process = true;
                    }
                    if !process {
                        // Pointer dereference was already processed
                        if str_ < end {
                            let len = strlen(args as *const core::ffi::c_char);
                            let mut copy = len;
                            if copy > (((end as usize).wrapping_sub((str_) as usize)) as isize) as usize {
                                copy = (((end as usize).wrapping_sub((str_) as usize)) as isize) as usize;
                            }
                            core::ptr::copy_nonoverlapping(args, str_, copy);
                            str_ = str_.wrapping_add(len);
                            args = args.wrapping_add(len + 1);
                        }
                    }
                    if process {
                        let p = get_arg8(&mut args) as *mut c_void;
                        str_ = pointer(fmt.str_, str_, end, p, spec);
                    }

                    while isalnum(*fmt.str_ as u8) {
                        fmt.str_ = fmt.str_.wrapping_add(1);
                    }
                    continue;
                }
                FORMAT_STATE_PERCENT_CHAR => {
                    if str_ < end {
                        *str_ = b'%' as c_char;
                    }
                    str_ = str_.wrapping_add(1);
                    continue;
                }
                FORMAT_STATE_INVALID => break 'outer,
                FORMAT_STATE_NUM => {
                    let num: u64;
                    if fmt.size as usize > core::mem::size_of::<i32>() {
                        num = get_arg8(&mut args);
                    } else {
                        num = convert_num_spec(get_arg4(&mut args, 4), fmt.size, spec);
                    }
                    str_ = number(str_, end, num, spec);
                    continue;
                }
                _ => break 'outer,
            }
        }

        if size > 0 {
            if str_ < end {
                *str_ = 0;
            } else {
                *end.wrapping_sub(1) = 0;
            }
        }

        // the trailing null byte doesn't count towards the total
        let mut ret_size = (((str_ as usize).wrapping_sub((buf) as usize)) as isize) as usize;
        if ret_size > i32::MAX as usize {
            static RET_FIRED: core::sync::atomic::AtomicBool =
                core::sync::atomic::AtomicBool::new(false);
            warn_once(&RET_FIRED);
            ret_size = i32::MAX as usize;
        }
        ret_size as c_int
    }
}

// ---------------------------------------------------------------------------
// init machinery
// ---------------------------------------------------------------------------

/// `hash_pointers_mode` — exact mutable static.
static mut HASH_POINTERS_MODE: i32 = HASH_PTR_AUTO;

#[allow(improper_ctypes)]
unsafe extern "C" {
    fn execute_with_initialized_rng(nb: *mut bindings::notifier_block);
}

/// `debug_boot_weak_hash_enable` — exact param handler.
unsafe extern "C" fn debug_boot_weak_hash_enable(_str_: *mut c_char) -> c_int {
    unsafe {
        DEBUG_BOOT_WEAK_HASH = 1;
    }
    0
}

/// `hash_pointers_mode_parse` — exact param handler composition.
unsafe extern "C" fn hash_pointers_mode_parse(str_: *mut c_char) -> c_int {
    unsafe {
        // Avoid stale no_hash_pointers state when hash_pointers overrides it
        no_hash_pointers = false;

        let (mode, no_hash) = hash_pointers_mode_parse_logic(str_);
        HASH_POINTERS_MODE = mode;
        no_hash_pointers = no_hash;
    }
    0
}

/// `no_hash_pointers_enable` — exact param handler.
unsafe extern "C" fn no_hash_pointers_enable(_str_: *mut c_char) -> c_int {
    unsafe { hash_pointers_mode_parse(b"never\0".as_ptr() as *mut c_char) }
}

/// `vsprintf_init_hashval` — exact initcall body. no_mangle required: the
/// prel32 initcall section entry references the symbol by literal name.
#[no_mangle]
unsafe extern "C" fn vsprintf_init_hashval() -> c_int {
    unsafe {
        static mut FILL_PTR_KEY_NB: bindings::notifier_block = bindings::notifier_block {
            notifier_call: Some(fill_ptr_key),
            next: core::ptr::null_mut(),
            priority: 0,
        };
        execute_with_initialized_rng(core::ptr::addr_of_mut!(FILL_PTR_KEY_NB));
    }
    0
}

// subsys_initcall(vsprintf_init_hashval) — exact section entry per the
// validated sys_info migration pattern (.long sym - . prel32 relocation).
core::arch::global_asm!(
    ".pushsection .initcall4.init, \"a\"",
    ".long vsprintf_init_hashval - .",
    ".popsection",
);

// early_param registrations — struct obs_kernel_param layout exact:
// { const char *str; int (*setup_func)(char *); int early; }
#[repr(C)]
struct ObsKernelParam {
    str_: *const c_char,
    setup_func: Option<unsafe extern "C" fn(*mut c_char) -> c_int>,
    early: i32,
}
unsafe impl Sync for ObsKernelParam {}

#[used]
#[link_section = ".init.setup"]
static SETUP_HASH_POINTERS: ObsKernelParam = ObsKernelParam {
    str_: b"hash_pointers\0".as_ptr() as *const c_char,
    setup_func: Some(hash_pointers_mode_parse),
    early: 1,
};

#[used]
#[link_section = ".init.setup"]
static SETUP_NO_HASH_POINTERS: ObsKernelParam = ObsKernelParam {
    str_: b"no_hash_pointers\0".as_ptr() as *const c_char,
    setup_func: Some(no_hash_pointers_enable),
    early: 1,
};

#[used]
#[link_section = ".init.setup"]
static SETUP_DEBUG_BOOT_WEAK_HASH: ObsKernelParam = ObsKernelParam {
    str_: b"debug_boot_weak_hash\0".as_ptr() as *const c_char,
    setup_func: Some(debug_boot_weak_hash_enable),
    early: 1,
};

// ---------------------------------------------------------------------------
// export surface — exact upstream EXPORT_SYMBOL inventory
// ---------------------------------------------------------------------------

kernel::export_c_symbol!(simple_strtoull);
kernel::export_c_symbol!(simple_strtoul);
kernel::export_c_symbol!(simple_strtol);
kernel::export_c_symbol!(simple_strtoll);
kernel::export_c_symbol!(vsnprintf);
kernel::export_c_symbol!(vscnprintf);
kernel::export_c_symbol!(snprintf);
kernel::export_c_symbol!(scnprintf);
kernel::export_c_symbol!(vsprintf);
kernel::export_c_symbol!(sprintf);
kernel::export_c_symbol!(vsscanf);
kernel::export_c_symbol!(sscanf);

// EXPORT_SYMBOL_FOR_MODULES(no_hash_pointers, "printf_kunit") — exact:
// GPL license, "module:printf_kunit" namespace, per upstream export.h
// expansion __EXPORT_SYMBOL(sym, "GPL", "module:printf_kunit").
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_no_hash_pointers:",
    ".asciz \"GPL\"",
    ".ascii \"module:printf_kunit\\0\"",
    ".balign 8",
    ".quad no_hash_pointers",
    ".previous",
);

// EXPORT_SYMBOL_FOR_MODULES(kptr_restrict, "printf_kunit") — exact.
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_kptr_restrict:",
    ".asciz \"GPL\"",
    ".ascii \"module:printf_kunit\\0\"",
    ".balign 8",
    ".quad kptr_restrict",
    ".previous",
);
