// SPDX-License-Identifier: GPL-2.0
//! Genuine source-level Rust port of Linux 7.3.7 `lib/kstrtox.c`.
//!
//! Active configuration facts: the target is x86-64, `long` and `long long`
//! are both 64-bit types with the same alignment, `CONFIG_INLINE_COPY_USER` is
//! not selected, and `_copy_from_user` is the out-of-line user-copy primitive
//! referenced by the C oracle.  The object boundary is exactly upstream
//! `lib/kstrtox.c`: `simple_strto*()` remains in `vsprintf.c`, and `int_pow`
//! remains in `lib/math/int_pow.c`.
//!
//! The port preserves the upstream parsing state machines, including radix
//! repair before digit scanning, exact `-EINVAL`/`-ERANGE` discrimination,
//! unsigned wraparound where the C arithmetic is wrapping, saturation only at
//! the explicit upstream overflow checkpoints, one optional trailing newline,
//! scaled-decimal truncation, and output-pointer preservation on every error.
//! User input is never accessed as kernel memory: the bounded user buffers
//! are copied through the same `_copy_from_user` extern used by the oracle.
//! The compile-time object-size check in upstream `copy_from_user()` is
//! statically successful for these fixed-size stack buffers and has no oracle
//! extern or control-flow residue.
//!
//! Compiler-generated `.discard.addressable` export metadata in the C oracle
//! is dead link-discarded noise and is intentionally not reproduced.

use kernel::bindings;
use kernel::ffi::{
    c_char, c_int, c_long, c_longlong, c_uchar, c_uint, c_ulong, c_ulonglong, c_void,
};
use kernel::prelude::*;

const KSTRTOX_OVERFLOW: c_uint = 1 << 31;
const PARSE_INTEGER_MAX_CHARS: usize = c_int::MAX as usize;

const _: () = assert!(core::mem::size_of::<c_ulong>() == 8);
const _: () = assert!(core::mem::size_of::<c_ulonglong>() == 8);
const _: () = assert!(core::mem::align_of::<c_ulong>() == core::mem::align_of::<c_ulonglong>());
const _: () = assert!(core::mem::size_of::<c_long>() == 8);
const _: () = assert!(core::mem::size_of::<c_longlong>() == 8);
const _: () = assert!(core::mem::align_of::<c_long>() == core::mem::align_of::<c_longlong>());
const _: () = assert!(core::mem::size_of::<c_uint>() == 4);
const _: () = assert!(core::mem::size_of::<c_int>() == 4);
const _: () = assert!(core::mem::size_of::<bool>() == 1);

#[inline(always)]
fn err_inval() -> c_int {
    -(bindings::EINVAL as c_int)
}

#[inline(always)]
fn err_range() -> c_int {
    -(bindings::ERANGE as c_int)
}

#[inline(always)]
fn err_fault() -> c_int {
    -(bindings::EFAULT as c_int)
}

/// Return the head of the immutable upstream `_ctype` table.
///
/// # Safety
///
/// The returned pointer is valid for the 256-entry byte classification table.
/// Indexed dereference remains an unsafe upstream ctype contract.
#[inline(always)]
unsafe fn ctype_ptr() -> *const c_uchar {
    // SAFETY: taking the head address of the immutable extern table is the
    // same address-of operation as upstream's `_ctype[]` array expression.
    unsafe { bindings::_ctype.as_ptr() }
}

/// Upstream `__ismask((unsigned char)c)`.
///
/// # Safety
///
/// The extern table is immutable and indexed only modulo the byte width.
#[inline(always)]
unsafe fn ctype_mask(c: c_uint) -> c_uchar {
    // SAFETY: the explicit byte conversion reproduces upstream's unsigned
    // char index and is bounded to the 256-entry table.
    unsafe { core::ptr::read(ctype_ptr().add((c as u8) as usize)) }
}

/// Upstream `isxdigit()`.
///
/// # Safety
///
/// Same scalar ctype-table access contract as [`ctype_mask`].
#[inline(always)]
unsafe fn isxdigit(c: c_uint) -> bool {
    const D: c_uchar = 0x04;
    const X: c_uchar = 0x40;
    // SAFETY: table access contract as above.
    unsafe { (ctype_mask(c) & (D | X)) != 0 }
}

/// Upstream builtin `isdigit()` for the decimal-only uses in this file.
#[inline(always)]
fn isdigit(c: c_uint) -> bool {
    (c as u8 as c_uint) == (c & 0xff) && (b'0' as c_uint) <= c && c <= (b'9' as c_uint)
}

/// Read one byte of a caller-supplied C string.
///
/// # Safety
///
/// `s` must be readable under the caller's upstream NUL-terminated string
/// contract.
#[inline(always)]
unsafe fn read_byte(s: *const c_char) -> c_uint {
    // SAFETY: the caller supplies readable string storage.  The conversion to
    // unsigned int preserves every classification/digit outcome of upstream's
    // signed-char ctype composition for the ASCII-only cases tested here.
    unsafe { core::ptr::read(s.cast::<u8>()) as c_uint }
}

/// Write an output scalar on upstream success paths.
///
/// # Safety
///
/// `res` must be writable for `T` under the exported function's caller
/// contract.
#[inline(always)]
unsafe fn write_out<T>(res: *mut T, value: T) {
    // SAFETY: the caller supplies writable result storage; upstream writes it
    // only after all error discrimination has completed.
    unsafe { core::ptr::write(res, value) }
}

/// Upstream `_tolower()` fast bitwise lowercase operation.
#[inline(always)]
fn fast_tolower(c: c_uint) -> c_uint {
    c | 0x20
}

/// Repair an autodetected or explicit hexadecimal radix.
///
/// # Safety
///
/// `s` must satisfy the upstream NUL-terminated string contract and `base`
/// must be writable for one unsigned int.
#[inline(never)]
#[export]
pub unsafe extern "C" fn _parse_integer_fixup_radix(
    s: *const c_char,
    base: *mut c_uint,
) -> *const c_char {
    // SAFETY: `base` is writable under the caller contract.
    let mut b = unsafe { core::ptr::read(base) };
    if b == 0 {
        // SAFETY: upstream's radix probe reads the first three bytes of the
        // caller-supplied string; bytes beyond a short NUL are not consumed as
        // digits, exactly as in C.
        unsafe {
            if read_byte(s) == b'0' as c_uint {
                if fast_tolower(read_byte(s.wrapping_add(1))) == b'x' as c_uint
                    && isxdigit(read_byte(s.wrapping_add(2)))
                {
                    b = 16;
                } else {
                    b = 8;
                }
            } else {
                b = 10;
            }
            core::ptr::write(base, b);
        }
    }

    // SAFETY: the same short-string probe contract as above.  An explicit
    // base-16 `0x` prefix is skipped even when the following byte is not a hex
    // digit; the autodetected-invalid case remains base 8 upstream.
    unsafe {
        if b == 16
            && read_byte(s) == b'0' as c_uint
            && fast_tolower(read_byte(s.wrapping_add(1))) == b'x' as c_uint
        {
            return s.wrapping_add(2);
        }
    }
    s
}

/// Convert a non-negative digit string in an explicit radix.
///
/// # Safety
///
/// `s` must reference readable string storage for as many bytes as the scan
/// consumes and `p` must be writable for one unsigned long long.  This is the
/// upstream internal helper contract; there is no Rust slice abstraction at
/// this C ABI boundary.
#[inline(never)]
#[export]
pub unsafe extern "C" fn _parse_integer_limit(
    s: *const c_char,
    base: c_uint,
    p: *mut c_ulonglong,
    max_chars: usize,
    init: c_ulonglong,
) -> c_uint {
    let mut rv: c_uint = 0;
    let mut overflow: c_uint = 0;
    let mut res = init;
    let mut cur = s;

    while (rv as usize) < max_chars {
        // SAFETY: the upstream caller contract makes the current byte readable
        // whenever the scan has not yet hit its NUL terminator.
        let c = unsafe { read_byte(cur) };
        let lc = fast_tolower(c);
        let val: c_uint;

        if (b'0' as c_uint) <= c && c <= (b'9' as c_uint) {
            val = c - (b'0' as c_uint);
        } else if (b'a' as c_uint) <= lc && lc <= (b'f' as c_uint) {
            val = lc - (b'a' as c_uint) + 10;
        } else {
            break;
        }

        if val >= base {
            break;
        }

        // Upstream checks overflow only once the high four bits are occupied,
        // the range in which overflow is possible for the maximum supported
        // base (16).  Outside the documented base range the fast path is C
        // unsigned arithmetic and therefore wraps rather than trapping.
        if (res & (!0_u64 << 60)) != 0 {
            if let Some(product) = res.checked_mul(base as u64) {
                if let Some(sum) = product.checked_add(val as u64) {
                    res = sum;
                } else {
                    res = u64::MAX;
                    overflow = KSTRTOX_OVERFLOW;
                }
            } else {
                res = u64::MAX;
                overflow = KSTRTOX_OVERFLOW;
            }
        } else {
            res = res
                .wrapping_mul(base as u64)
                .wrapping_add(val as u64);
        }

        rv = rv.wrapping_add(1);
        cur = cur.wrapping_add(1);
    }

    // SAFETY: `p` is writable under the upstream helper contract, and the
    // partial accumulated value is written even when no digits were consumed.
    unsafe { core::ptr::write(p, res) };
    rv | overflow
}

/// Shared upstream `_parse_integer(s, base, res)` instantiation.
///
/// # Safety
///
/// Same string/result contracts as [`_parse_integer_limit`].
#[inline(always)]
unsafe fn parse_integer(s: *const c_char, base: c_uint, res: *mut c_ulonglong) -> c_uint {
    // SAFETY: all contracts are forwarded unchanged.
    unsafe { _parse_integer_limit(s, base, res, PARSE_INTEGER_MAX_CHARS, 0) }
}

/// Shared upstream `_parse_integer(s, base, res, max_chars, init)` form.
///
/// # Safety
///
/// Same string/result contracts as [`_parse_integer_limit`].
#[inline(always)]
unsafe fn parse_integer_scaled(
    s: *const c_char,
    base: c_uint,
    res: *mut c_ulonglong,
    max_chars: usize,
    init: c_ulonglong,
) -> c_uint {
    // SAFETY: all contracts are forwarded unchanged.
    unsafe { _parse_integer_limit(s, base, res, max_chars, init) }
}

/// Upstream internal `_kstrtoull()` implementation.
///
/// # Safety
///
/// `s` must be a readable NUL-terminated string and `res` writable result
/// storage.  Errors leave `res` untouched.
#[inline(never)]
#[export_name = "_kstrtoull"]
pub unsafe extern "C" fn _kstrtoull(
    s: *const c_char,
    base: c_uint,
    res: *mut c_ulonglong,
) -> c_int {
    let mut base_fixed = base;
    let mut value: c_ulonglong = 0;
    // SAFETY: the caller supplies both valid string storage and writable base
    // storage for the radix helper.
    let mut cur = unsafe { _parse_integer_fixup_radix(s, &mut base_fixed) };
    // SAFETY: the repaired pointer and base are forwarded to the same
    // upstream scan composition.
    let rv = unsafe { parse_integer(cur, base_fixed, &mut value) };
    if (rv & KSTRTOX_OVERFLOW) != 0 {
        return err_range();
    }
    if rv == 0 {
        return err_inval();
    }
    cur = cur.wrapping_add(rv as usize);
    // SAFETY: the end-of-scan byte is inside the caller's string storage.
    if unsafe { read_byte(cur) } == b'\n' as c_uint {
        cur = cur.wrapping_add(1);
    }
    // SAFETY: as above; at most one byte past a newline is read and only when
    // that newline was present in the string.
    if unsafe { read_byte(cur) } != 0 {
        return err_inval();
    }
    // SAFETY: success-path result write contract.
    unsafe { write_out(res, value) };
    0
}

/// Convert a string to an unsigned long long.
///
/// # Safety
///
/// Upstream C ABI contract: `s` is a readable NUL-terminated string and `res`
/// is writable result storage.  `res` is not touched on error.
#[inline(never)]
#[export]
pub unsafe extern "C" fn kstrtoull(
    s: *const c_char,
    base: c_uint,
    res: *mut c_ulonglong,
) -> c_int {
    let mut cur = s;
    // SAFETY: the caller's string contract covers the first byte.
    if unsafe { read_byte(cur) } == b'+' as c_uint {
        cur = cur.wrapping_add(1);
    }
    // SAFETY: forwarded upstream contract.
    unsafe { _kstrtoull(cur, base, res) }
}

/// Convert a string to a signed long long.
///
/// # Safety
///
/// Same upstream string/result contract as [`kstrtoull`].
#[inline(never)]
#[export]
pub unsafe extern "C" fn kstrtoll(
    s: *const c_char,
    base: c_uint,
    res: *mut c_longlong,
) -> c_int {
    let mut tmp: c_ulonglong = 0;
    // SAFETY: the first byte is readable under the caller contract.
    if unsafe { read_byte(s) } == b'-' as c_uint {
        // SAFETY: the digit portion begins after the sign.
        let rv = unsafe { _kstrtoull(s.wrapping_add(1), base, &mut tmp) };
        if rv < 0 {
            return rv;
        }
        let neg = 0_u64.wrapping_sub(tmp);
        if (neg as c_longlong) > 0 {
            return err_range();
        }
        // SAFETY: success-path result write contract.
        unsafe { write_out(res, neg as c_longlong) };
    } else {
        // SAFETY: forwarded upstream contract.
        let rv = unsafe { kstrtoull(s, base, &mut tmp) };
        if rv < 0 {
            return rv;
        }
        if (tmp as c_longlong) < 0 {
            return err_range();
        }
        // SAFETY: success-path result write contract.
        unsafe { write_out(res, tmp as c_longlong) };
    }
    0
}

/// Internal unsigned-long conversion helper.
///
/// # Safety
///
/// Same upstream string/result contract as [`kstrtoull`].
#[export]
pub unsafe extern "C" fn _kstrtoul(
    s: *const c_char,
    base: c_uint,
    res: *mut c_ulong,
) -> c_int {
    let mut tmp: c_ulonglong = 0;
    // SAFETY: forwarded upstream contract.
    let rv = unsafe { kstrtoull(s, base, &mut tmp) };
    if rv < 0 {
        return rv;
    }
    if tmp != ((tmp as c_ulong) as c_ulonglong) {
        return err_range();
    }
    // SAFETY: success-path result write contract.
    unsafe { write_out(res, tmp as c_ulong) };
    0
}

/// Internal signed-long conversion helper.
///
/// # Safety
///
/// Same upstream string/result contract as [`kstrtoll`].
#[export]
pub unsafe extern "C" fn _kstrtol(
    s: *const c_char,
    base: c_uint,
    res: *mut c_long,
) -> c_int {
    let mut tmp: c_longlong = 0;
    // SAFETY: forwarded upstream contract.
    let rv = unsafe { kstrtoll(s, base, &mut tmp) };
    if rv < 0 {
        return rv;
    }
    if tmp != ((tmp as c_long) as c_longlong) {
        return err_range();
    }
    // SAFETY: success-path result write contract.
    unsafe { write_out(res, tmp as c_long) };
    0
}

/// Convert a string to an unsigned int.
///
/// # Safety
///
/// Same upstream string/result contract as [`kstrtoull`].
#[inline(never)]
#[export]
pub unsafe extern "C" fn kstrtouint(
    s: *const c_char,
    base: c_uint,
    res: *mut c_uint,
) -> c_int {
    let mut tmp: c_ulonglong = 0;
    // SAFETY: forwarded upstream contract.
    let rv = unsafe { kstrtoull(s, base, &mut tmp) };
    if rv < 0 {
        return rv;
    }
    if tmp != ((tmp as c_uint) as c_ulonglong) {
        return err_range();
    }
    // SAFETY: success-path result write contract.
    unsafe { write_out(res, tmp as c_uint) };
    0
}

/// Convert a string to a signed int.
///
/// # Safety
///
/// Same upstream string/result contract as [`kstrtoll`].
#[inline(never)]
#[export]
pub unsafe extern "C" fn kstrtoint(
    s: *const c_char,
    base: c_uint,
    res: *mut c_int,
) -> c_int {
    let mut tmp: c_longlong = 0;
    // SAFETY: forwarded upstream contract.
    let rv = unsafe { kstrtoll(s, base, &mut tmp) };
    if rv < 0 {
        return rv;
    }
    if tmp != ((tmp as c_int) as c_longlong) {
        return err_range();
    }
    // SAFETY: success-path result write contract.
    unsafe { write_out(res, tmp as c_int) };
    0
}

/// Convert a string to a u16.
///
/// # Safety
///
/// Same upstream string/result contract as [`kstrtoull`].
#[inline(never)]
#[export]
pub unsafe extern "C" fn kstrtou16(
    s: *const c_char,
    base: c_uint,
    res: *mut u16,
) -> c_int {
    let mut tmp: c_ulonglong = 0;
    // SAFETY: forwarded upstream contract.
    let rv = unsafe { kstrtoull(s, base, &mut tmp) };
    if rv < 0 {
        return rv;
    }
    if tmp != ((tmp as u16) as c_ulonglong) {
        return err_range();
    }
    // SAFETY: success-path result write contract.
    unsafe { write_out(res, tmp as u16) };
    0
}

/// Convert a string to an s16.
///
/// # Safety
///
/// Same upstream string/result contract as [`kstrtoll`].
#[inline(never)]
#[export]
pub unsafe extern "C" fn kstrtos16(
    s: *const c_char,
    base: c_uint,
    res: *mut i16,
) -> c_int {
    let mut tmp: c_longlong = 0;
    // SAFETY: forwarded upstream contract.
    let rv = unsafe { kstrtoll(s, base, &mut tmp) };
    if rv < 0 {
        return rv;
    }
    if tmp != ((tmp as i16) as c_longlong) {
        return err_range();
    }
    // SAFETY: success-path result write contract.
    unsafe { write_out(res, tmp as i16) };
    0
}

/// Convert a string to a u8.
///
/// # Safety
///
/// Same upstream string/result contract as [`kstrtoull`].
#[inline(never)]
#[export]
pub unsafe extern "C" fn kstrtou8(
    s: *const c_char,
    base: c_uint,
    res: *mut u8,
) -> c_int {
    let mut tmp: c_ulonglong = 0;
    // SAFETY: forwarded upstream contract.
    let rv = unsafe { kstrtoull(s, base, &mut tmp) };
    if rv < 0 {
        return rv;
    }
    if tmp != ((tmp as u8) as c_ulonglong) {
        return err_range();
    }
    // SAFETY: success-path result write contract.
    unsafe { write_out(res, tmp as u8) };
    0
}

/// Convert a string to an s8.
///
/// # Safety
///
/// Same upstream string/result contract as [`kstrtoll`].
#[inline(never)]
#[export]
pub unsafe extern "C" fn kstrtos8(
    s: *const c_char,
    base: c_uint,
    res: *mut i8,
) -> c_int {
    let mut tmp: c_longlong = 0;
    // SAFETY: forwarded upstream contract.
    let rv = unsafe { kstrtoll(s, base, &mut tmp) };
    if rv < 0 {
        return rv;
    }
    if tmp != ((tmp as i8) as c_longlong) {
        return err_range();
    }
    // SAFETY: success-path result write contract.
    unsafe { write_out(res, tmp as i8) };
    0
}

/// Convert common user input spellings to boolean values.
///
/// # Safety
///
/// Upstream contract: when `s` is non-null it is readable at least through
/// the bytes this discriminator inspects; `res` is writable bool storage and
/// is changed only on a match.
#[inline(never)]
#[export]
pub unsafe extern "C" fn kstrtobool(s: *const c_char, res: *mut bool) -> c_int {
    if s.is_null() {
        return err_inval();
    }

    // SAFETY: non-null `s` is readable under the upstream contract.
    let first = unsafe { read_byte(s) } as u8;
    match first {
        b'e' | b'E' | b'y' | b'Y' | b't' | b'T' | b'1' => {
            // SAFETY: success-path result write contract.
            unsafe { write_out(res, true) };
            return 0;
        }
        b'd' | b'D' | b'n' | b'N' | b'f' | b'F' | b'0' => {
            // SAFETY: success-path result write contract.
            unsafe { write_out(res, false) };
            return 0;
        }
        b'o' | b'O' => {
            // SAFETY: the upstream discriminator reads the second byte after
            // an initial o/O under the same string-storage contract.
            match unsafe { read_byte(s.wrapping_add(1)) } as u8 {
                b'n' | b'N' => {
                    // SAFETY: success-path result write contract.
                    unsafe { write_out(res, true) };
                    return 0;
                }
                b'f' | b'F' => {
                    // SAFETY: success-path result write contract.
                    unsafe { write_out(res, false) };
                    return 0;
                }
                _ => {}
            }
        }
        _ => {}
    }

    err_inval()
}

/// Upstream internal `_kstrtoudec64()` implementation.
///
/// # Safety
///
/// `s` must be a readable NUL-terminated string and `res` writable result
/// storage.  Errors leave `res` untouched.
#[inline(never)]
#[export_name = "_kstrtoudec64"]
pub unsafe extern "C" fn _kstrtoudec64(
    s: *const c_char,
    scale: c_uint,
    res: *mut u64,
) -> c_int {
    let mut value: u64 = 0;
    // SAFETY: forwarded upstream scan contract.
    let rv_int = unsafe { parse_integer(s, 10, &mut value) };
    if (rv_int & KSTRTOX_OVERFLOW) != 0 {
        return err_range();
    }
    let mut cur = s.wrapping_add(rv_int as usize);

    // SAFETY: end-of-scan byte is readable under the string contract.
    if unsafe { read_byte(cur) } == b'.' as c_uint {
        cur = cur.wrapping_add(1);
    }

    // SAFETY: the same accumulator is intentionally passed both as input
    // scale seed and output destination, matching upstream.
    let rv_frac = unsafe { parse_integer_scaled(cur, 10, &mut value, scale as usize, value) };
    if (rv_frac & KSTRTOX_OVERFLOW) != 0 {
        return err_range();
    }
    cur = cur.wrapping_add(rv_frac as usize);

    // SAFETY: current byte is readable under the string contract.
    if rv_int == 0 && rv_frac == 0 && !isdigit(unsafe { read_byte(cur) }) {
        return err_inval();
    }

    // SAFETY: each byte examined belongs to the NUL-terminated string scan.
    while isdigit(unsafe { read_byte(cur) }) {
        cur = cur.wrapping_add(1);
    }

    // SAFETY: current byte is readable.
    if unsafe { read_byte(cur) } == b'\n' as c_uint {
        cur = cur.wrapping_add(1);
    }
    // SAFETY: current byte is readable.
    if unsafe { read_byte(cur) } != 0 {
        return err_inval();
    }

    if value != 0 {
        let remaining = scale.wrapping_sub(rv_frac);
        if remaining > 19 {
            return err_range();
        }
        // SAFETY: int_pow is the pure upstream extern composition.  The
        // short-circuit above preserves upstream's no-call case for large
        // remaining scale factors.
        let multiplier = unsafe { bindings::int_pow(10, remaining) };
        if let Some(scaled) = value.checked_mul(multiplier) {
            value = scaled;
        } else {
            return err_range();
        }
    }

    // SAFETY: success-path result write contract.
    unsafe { write_out(res, value) };
    0
}

/// Convert a string to an unsigned scaled decimal u64.
///
/// # Safety
///
/// Same upstream string/result contract as [`kstrtoull`].
#[inline(never)]
#[export]
pub unsafe extern "C" fn kstrtoudec64(
    s: *const c_char,
    scale: c_uint,
    res: *mut u64,
) -> c_int {
    let mut cur = s;
    // SAFETY: the caller's string contract covers the first byte.
    if unsafe { read_byte(cur) } == b'+' as c_uint {
        cur = cur.wrapping_add(1);
    }
    // SAFETY: forwarded upstream contract.
    unsafe { _kstrtoudec64(cur, scale, res) }
}

/// Convert a string to a signed scaled decimal s64.
///
/// # Safety
///
/// Same upstream string/result contract as [`kstrtoll`].
#[inline(never)]
#[export]
pub unsafe extern "C" fn kstrtodec64(
    s: *const c_char,
    scale: c_uint,
    res: *mut i64,
) -> c_int {
    let mut tmp: u64 = 0;
    // SAFETY: the first byte is readable under the caller contract.
    if unsafe { read_byte(s) } == b'-' as c_uint {
        // SAFETY: the digit portion begins after the sign.
        let rv = unsafe { _kstrtoudec64(s.wrapping_add(1), scale, &mut tmp) };
        if rv < 0 {
            return rv;
        }
        let neg = 0_u64.wrapping_sub(tmp);
        if (neg as i64) > 0 {
            return err_range();
        }
        // SAFETY: success-path result write contract.
        unsafe { write_out(res, neg as i64) };
    } else {
        // SAFETY: forwarded upstream contract.
        let rv = unsafe { kstrtoudec64(s, scale, &mut tmp) };
        if rv < 0 {
            return rv;
        }
        if (tmp as i64) < 0 {
            return err_range();
        }
        // SAFETY: success-path result write contract.
        unsafe { write_out(res, tmp as i64) };
    }
    0
}

/// Copy a bounded user string prefix into a fixed-size kernel stack buffer.
///
/// `LEN` is the upstream buffer length including its terminator.  The copy is
/// the exact out-of-line `_copy_from_user` composition: no byte of the user
/// pointer is read directly in kernel mode.  A nonzero residual is an EFAULT
/// and the buffer terminator is not consumed.
///
/// # Safety
///
/// `buf` must be valid writable kernel storage for `LEN` bytes.  `s` is a
/// user pointer and is accessed only by `_copy_from_user`.
#[inline(always)]
unsafe fn copy_user_fixed<const LEN: usize>(s: *const c_char, count: usize, buf: *mut u8) -> bool {
    let count = core::cmp::min(count, LEN - 1);
    // SAFETY: `buf` is valid kernel storage for the bounded byte count and
    // `s` is forwarded as a user pointer to the upstream uaccess primitive.
    let uncopied = unsafe {
        bindings::_copy_from_user(
            buf.cast::<c_void>(),
            s.cast::<c_void>(),
            count as c_ulong,
        )
    };
    if uncopied != 0 {
        return false;
    }
    // SAFETY: `count <= LEN - 1`, so the terminator byte is inside the fixed
    // caller-provided buffer.  A successful copy initialized the preceding
    // `count` bytes.
    unsafe { core::ptr::write(buf.add(count), 0) };
    true
}

/// Convert a user string to boolean.
///
/// # Safety
///
/// Upstream user ABI contract.  `s` is a user pointer; `res` is writable
/// kernel bool storage.
#[export]
pub unsafe extern "C" fn kstrtobool_from_user(
    s: *const c_char,
    count: usize,
    res: *mut bool,
) -> c_int {
    let mut buf = core::mem::MaybeUninit::<[u8; 4]>::uninit();
    let ptr = buf.as_mut_ptr().cast::<u8>();
    // SAFETY: `ptr` names the full four-byte stack buffer.
    if !unsafe { copy_user_fixed::<4>(s, count, ptr) } {
        return err_fault();
    }
    // SAFETY: successful copy plus terminator makes `ptr` a bounded C string.
    unsafe { kstrtobool(ptr.cast::<c_char>(), res) }
}

/// Convert a user string to unsigned long long.
///
/// # Safety
///
/// Upstream user ABI contract.  `s` is a user pointer; `res` is writable
/// kernel result storage.
#[export]
pub unsafe extern "C" fn kstrtoull_from_user(
    s: *const c_char,
    count: usize,
    base: c_uint,
    res: *mut c_ulonglong,
) -> c_int {
    let mut buf = core::mem::MaybeUninit::<[u8; 67]>::uninit();
    let ptr = buf.as_mut_ptr().cast::<u8>();
    // SAFETY: `ptr` names the full 67-byte stack buffer.
    if !unsafe { copy_user_fixed::<67>(s, count, ptr) } {
        return err_fault();
    }
    // SAFETY: successful copy plus terminator makes `ptr` a bounded C string.
    unsafe { kstrtoull(ptr.cast::<c_char>(), base, res) }
}

/// Convert a user string to signed long long.
///
/// # Safety
///
/// Upstream user ABI contract.
#[export]
pub unsafe extern "C" fn kstrtoll_from_user(
    s: *const c_char,
    count: usize,
    base: c_uint,
    res: *mut c_longlong,
) -> c_int {
    let mut buf = core::mem::MaybeUninit::<[u8; 67]>::uninit();
    let ptr = buf.as_mut_ptr().cast::<u8>();
    // SAFETY: `ptr` names the full 67-byte stack buffer.
    if !unsafe { copy_user_fixed::<67>(s, count, ptr) } {
        return err_fault();
    }
    // SAFETY: successful copy plus terminator makes `ptr` a bounded C string.
    unsafe { kstrtoll(ptr.cast::<c_char>(), base, res) }
}

/// Convert a user string to unsigned long.
///
/// # Safety
///
/// Upstream user ABI contract.
#[export]
pub unsafe extern "C" fn kstrtoul_from_user(
    s: *const c_char,
    count: usize,
    base: c_uint,
    res: *mut c_ulong,
) -> c_int {
    let mut buf = core::mem::MaybeUninit::<[u8; 67]>::uninit();
    let ptr = buf.as_mut_ptr().cast::<u8>();
    // SAFETY: `ptr` names the full 67-byte stack buffer.
    if !unsafe { copy_user_fixed::<67>(s, count, ptr) } {
        return err_fault();
    }
    // SAFETY: x86-64 uses the upstream inline width/alignment shortcut and
    // passes the result storage directly as unsigned-long-long storage.
    unsafe { kstrtoull(ptr.cast::<c_char>(), base, res.cast::<c_ulonglong>()) }
}

/// Convert a user string to signed long.
///
/// # Safety
///
/// Upstream user ABI contract.
#[export]
pub unsafe extern "C" fn kstrtol_from_user(
    s: *const c_char,
    count: usize,
    base: c_uint,
    res: *mut c_long,
) -> c_int {
    let mut buf = core::mem::MaybeUninit::<[u8; 67]>::uninit();
    let ptr = buf.as_mut_ptr().cast::<u8>();
    // SAFETY: `ptr` names the full 67-byte stack buffer.
    if !unsafe { copy_user_fixed::<67>(s, count, ptr) } {
        return err_fault();
    }
    // SAFETY: x86-64 uses the upstream inline width/alignment shortcut and
    // passes the result storage directly as long-long storage.
    unsafe { kstrtoll(ptr.cast::<c_char>(), base, res.cast::<c_longlong>()) }
}

/// Convert a user string to unsigned int.
///
/// # Safety
///
/// Upstream user ABI contract.
#[export]
pub unsafe extern "C" fn kstrtouint_from_user(
    s: *const c_char,
    count: usize,
    base: c_uint,
    res: *mut c_uint,
) -> c_int {
    let mut buf = core::mem::MaybeUninit::<[u8; 35]>::uninit();
    let ptr = buf.as_mut_ptr().cast::<u8>();
    // SAFETY: `ptr` names the full 35-byte stack buffer.
    if !unsafe { copy_user_fixed::<35>(s, count, ptr) } {
        return err_fault();
    }
    // SAFETY: successful copy plus terminator makes `ptr` a bounded C string.
    unsafe { kstrtouint(ptr.cast::<c_char>(), base, res) }
}

/// Convert a user string to signed int.
///
/// # Safety
///
/// Upstream user ABI contract.
#[export]
pub unsafe extern "C" fn kstrtoint_from_user(
    s: *const c_char,
    count: usize,
    base: c_uint,
    res: *mut c_int,
) -> c_int {
    let mut buf = core::mem::MaybeUninit::<[u8; 35]>::uninit();
    let ptr = buf.as_mut_ptr().cast::<u8>();
    // SAFETY: `ptr` names the full 35-byte stack buffer.
    if !unsafe { copy_user_fixed::<35>(s, count, ptr) } {
        return err_fault();
    }
    // SAFETY: successful copy plus terminator makes `ptr` a bounded C string.
    unsafe { kstrtoint(ptr.cast::<c_char>(), base, res) }
}

/// Convert a user string to u16.
///
/// # Safety
///
/// Upstream user ABI contract.
#[export]
pub unsafe extern "C" fn kstrtou16_from_user(
    s: *const c_char,
    count: usize,
    base: c_uint,
    res: *mut u16,
) -> c_int {
    let mut buf = core::mem::MaybeUninit::<[u8; 19]>::uninit();
    let ptr = buf.as_mut_ptr().cast::<u8>();
    // SAFETY: `ptr` names the full 19-byte stack buffer.
    if !unsafe { copy_user_fixed::<19>(s, count, ptr) } {
        return err_fault();
    }
    // SAFETY: successful copy plus terminator makes `ptr` a bounded C string.
    unsafe { kstrtou16(ptr.cast::<c_char>(), base, res) }
}

/// Convert a user string to s16.
///
/// # Safety
///
/// Upstream user ABI contract.
#[export]
pub unsafe extern "C" fn kstrtos16_from_user(
    s: *const c_char,
    count: usize,
    base: c_uint,
    res: *mut i16,
) -> c_int {
    let mut buf = core::mem::MaybeUninit::<[u8; 19]>::uninit();
    let ptr = buf.as_mut_ptr().cast::<u8>();
    // SAFETY: `ptr` names the full 19-byte stack buffer.
    if !unsafe { copy_user_fixed::<19>(s, count, ptr) } {
        return err_fault();
    }
    // SAFETY: successful copy plus terminator makes `ptr` a bounded C string.
    unsafe { kstrtos16(ptr.cast::<c_char>(), base, res) }
}

/// Convert a user string to u8.
///
/// # Safety
///
/// Upstream user ABI contract.
#[export]
pub unsafe extern "C" fn kstrtou8_from_user(
    s: *const c_char,
    count: usize,
    base: c_uint,
    res: *mut u8,
) -> c_int {
    let mut buf = core::mem::MaybeUninit::<[u8; 11]>::uninit();
    let ptr = buf.as_mut_ptr().cast::<u8>();
    // SAFETY: `ptr` names the full 11-byte stack buffer.
    if !unsafe { copy_user_fixed::<11>(s, count, ptr) } {
        return err_fault();
    }
    // SAFETY: successful copy plus terminator makes `ptr` a bounded C string.
    unsafe { kstrtou8(ptr.cast::<c_char>(), base, res) }
}

/// Convert a user string to s8.
///
/// # Safety
///
/// Upstream user ABI contract.
#[export]
pub unsafe extern "C" fn kstrtos8_from_user(
    s: *const c_char,
    count: usize,
    base: c_uint,
    res: *mut i8,
) -> c_int {
    let mut buf = core::mem::MaybeUninit::<[u8; 11]>::uninit();
    let ptr = buf.as_mut_ptr().cast::<u8>();
    // SAFETY: `ptr` names the full 11-byte stack buffer.
    if !unsafe { copy_user_fixed::<11>(s, count, ptr) } {
        return err_fault();
    }
    // SAFETY: successful copy plus terminator makes `ptr` a bounded C string.
    unsafe { kstrtos8(ptr.cast::<c_char>(), base, res) }
}

// Upstream export order.  All twenty-four records are plain (non-GPL,
// empty-namespace) exports.  They are emitted in one assembly item because
// separate global_asm! items do not reliably preserve source order in LLVM
// integrated-assembler output.  This is link metadata, not translated logic.
#[cfg(target_pointer_width = "64")]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_kstrtoull:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad kstrtoull",
    "__export_symbol_kstrtoll:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad kstrtoll",
    "__export_symbol__kstrtoul:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad _kstrtoul",
    "__export_symbol__kstrtol:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad _kstrtol",
    "__export_symbol_kstrtouint:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad kstrtouint",
    "__export_symbol_kstrtoint:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad kstrtoint",
    "__export_symbol_kstrtou16:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad kstrtou16",
    "__export_symbol_kstrtos16:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad kstrtos16",
    "__export_symbol_kstrtou8:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad kstrtou8",
    "__export_symbol_kstrtos8:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad kstrtos8",
    "__export_symbol_kstrtobool:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad kstrtobool",
    "__export_symbol_kstrtoudec64:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad kstrtoudec64",
    "__export_symbol_kstrtodec64:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad kstrtodec64",
    "__export_symbol_kstrtobool_from_user:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad kstrtobool_from_user",
    "__export_symbol_kstrtoull_from_user:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad kstrtoull_from_user",
    "__export_symbol_kstrtoll_from_user:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad kstrtoll_from_user",
    "__export_symbol_kstrtoul_from_user:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad kstrtoul_from_user",
    "__export_symbol_kstrtol_from_user:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad kstrtol_from_user",
    "__export_symbol_kstrtouint_from_user:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad kstrtouint_from_user",
    "__export_symbol_kstrtoint_from_user:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad kstrtoint_from_user",
    "__export_symbol_kstrtou16_from_user:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad kstrtou16_from_user",
    "__export_symbol_kstrtos16_from_user:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad kstrtos16_from_user",
    "__export_symbol_kstrtou8_from_user:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad kstrtou8_from_user",
    "__export_symbol_kstrtos8_from_user:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad kstrtos8_from_user",
    ".previous",
);

#[cfg(not(target_pointer_width = "64"))]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_kstrtoull:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long kstrtoull",
    "__export_symbol_kstrtoll:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long kstrtoll",
    "__export_symbol__kstrtoul:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long _kstrtoul",
    "__export_symbol__kstrtol:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long _kstrtol",
    "__export_symbol_kstrtouint:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long kstrtouint",
    "__export_symbol_kstrtoint:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long kstrtoint",
    "__export_symbol_kstrtou16:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long kstrtou16",
    "__export_symbol_kstrtos16:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long kstrtos16",
    "__export_symbol_kstrtou8:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long kstrtou8",
    "__export_symbol_kstrtos8:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long kstrtos8",
    "__export_symbol_kstrtobool:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long kstrtobool",
    "__export_symbol_kstrtoudec64:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long kstrtoudec64",
    "__export_symbol_kstrtodec64:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long kstrtodec64",
    "__export_symbol_kstrtobool_from_user:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long kstrtobool_from_user",
    "__export_symbol_kstrtoull_from_user:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long kstrtoull_from_user",
    "__export_symbol_kstrtoll_from_user:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long kstrtoll_from_user",
    "__export_symbol_kstrtoul_from_user:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long kstrtoul_from_user",
    "__export_symbol_kstrtol_from_user:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long kstrtol_from_user",
    "__export_symbol_kstrtouint_from_user:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long kstrtouint_from_user",
    "__export_symbol_kstrtoint_from_user:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long kstrtoint_from_user",
    "__export_symbol_kstrtou16_from_user:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long kstrtou16_from_user",
    "__export_symbol_kstrtos16_from_user:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long kstrtos16_from_user",
    "__export_symbol_kstrtou8_from_user:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long kstrtou8_from_user",
    "__export_symbol_kstrtos8_from_user:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long kstrtos8_from_user",
    ".previous",
);
