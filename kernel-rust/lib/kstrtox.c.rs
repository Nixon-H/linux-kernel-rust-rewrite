// SPDX-License-Identifier: GPL-2.0

//! Rust implementation of Linux's strict integer-string conversion library.
//!
//! This preserves the kernel parsing contract: optional sign where accepted, radix autodetection,
//! hexadecimal-prefix handling, at most one trailing newline, exact overflow behavior, scaled
//! decimal truncation, boolean words, and type-sized `_from_user` copies. No C fallback or C export
//! shim is used. Raw pointers remain necessary because this is a C ABI boundary.

use kernel::bindings;
use kernel::ffi::{c_char, c_void};
use kernel::prelude::*;
use kernel::uaccess::{UserPtr, UserSlice};

const KSTRTOX_OVERFLOW: u32 = 1u32 << 31;

#[inline]
fn einval() -> i32 {
    -(bindings::EINVAL as i32)
}

#[inline]
fn erange() -> i32 {
    -(bindings::ERANGE as i32)
}

#[inline]
fn efault() -> i32 {
    -(bindings::EFAULT as i32)
}

#[inline]
fn lower_ascii(c: u8) -> u8 {
    c | 0x20
}

#[inline]
fn byte_at(bytes: &[u8], index: usize) -> u8 {
    bytes.get(index).copied().unwrap_or(0)
}

#[inline]
fn is_xdigit(c: u8) -> bool {
    c.is_ascii_digit() || (b'a'..=b'f').contains(&c) || (b'A'..=b'F').contains(&c)
}

fn fixup_radix_bytes(bytes: &[u8], base: &mut u32) -> usize {
    if *base == 0 {
        if byte_at(bytes, 0) == b'0' {
            if lower_ascii(byte_at(bytes, 1)) == b'x' && is_xdigit(byte_at(bytes, 2)) {
                *base = 16;
            } else {
                *base = 8;
            }
        } else {
            *base = 10;
        }
    }

    if *base == 16 && byte_at(bytes, 0) == b'0' && lower_ascii(byte_at(bytes, 1)) == b'x' {
        2
    } else {
        0
    }
}

fn parse_integer_limit_bytes(bytes: &[u8], base: u32, max_chars: usize, init: u64) -> (u32, u64) {
    let mut result = init;
    let mut overflow = 0;
    let mut consumed = 0usize;
    let base64 = base as u64;

    while consumed < max_chars {
        let c = byte_at(bytes, consumed);
        let lc = lower_ascii(c);
        let value = if c.is_ascii_digit() {
            (c - b'0') as u32
        } else if (b'a'..=b'f').contains(&lc) {
            (lc - b'a' + 10) as u32
        } else {
            break;
        };

        if value >= base {
            break;
        }

        // The upstream implementation only uses checked arithmetic once the top nibble can
        // participate in overflow. Once overflow is seen, digit consumption continues and the
        // result remains ULLONG_MAX; that bit pattern is part of the internal parser ABI.
        if result & 0xf000_0000_0000_0000 != 0 {
            match result
                .checked_mul(base64)
                .and_then(|product| product.checked_add(value as u64))
            {
                Some(next) => result = next,
                None => {
                    result = u64::MAX;
                    overflow = KSTRTOX_OVERFLOW;
                }
            }
        } else {
            result = result.wrapping_mul(base64).wrapping_add(value as u64);
        }
        consumed += 1;
    }

    ((consumed as u32) | overflow, result)
}

#[inline]
fn parse_integer_bytes(bytes: &[u8], base: u32) -> (u32, u64) {
    parse_integer_limit_bytes(bytes, base, i32::MAX as usize, 0)
}

fn parse_ull_inner(bytes: &[u8], mut base: u32) -> Result<u64, i32> {
    let prefix = fixup_radix_bytes(bytes, &mut base);
    let (rv, value) = parse_integer_bytes(&bytes[prefix.min(bytes.len())..], base);
    if rv & KSTRTOX_OVERFLOW != 0 {
        return Err(erange());
    }
    if rv == 0 {
        return Err(einval());
    }

    let mut end = prefix + rv as usize;
    if byte_at(bytes, end) == b'\n' {
        end += 1;
    }
    if byte_at(bytes, end) != 0 {
        return Err(einval());
    }
    Ok(value)
}

unsafe fn string_bytes<'a>(s: *const c_char) -> &'a [u8] {
    // SAFETY: callers of this internal helper must uphold the C ABI requirement that `s` is a
    // valid NUL-terminated string. The returned borrow is used only during the call.
    unsafe { core::ffi::CStr::from_ptr(s.cast()).to_bytes() }
}

/// Fix up radix autodetection and skip a hexadecimal prefix.
///
/// # Safety
///
/// `s` must point to a valid NUL-terminated string and `base` must be writable.
#[export]
#[inline(never)]
pub unsafe extern "C" fn _parse_integer_fixup_radix(
    s: *const c_char,
    base: *mut u32,
) -> *const c_char {
    if s.is_null() || base.is_null() {
        return s;
    }
    let bytes = unsafe { string_bytes(s) };
    let mut value = unsafe { *base };
    let skip = fixup_radix_bytes(bytes, &mut value);
    unsafe { *base = value };
    // SAFETY: `skip` is either zero or the two-byte hexadecimal prefix inside the string.
    unsafe { s.add(skip) }
}

/// Parse an unsigned integer with a digit limit and initial accumulator.
///
/// # Safety
///
/// `s` must point to a valid NUL-terminated string and `res` must be writable.
#[export]
#[inline(never)]
pub unsafe extern "C" fn _parse_integer_limit(
    s: *const c_char,
    base: u32,
    res: *mut u64,
    max_chars: usize,
    init: u64,
) -> u32 {
    if s.is_null() || res.is_null() {
        return 0;
    }
    let bytes = unsafe { string_bytes(s) };
    let (rv, value) = parse_integer_limit_bytes(bytes, base, max_chars, init);
    unsafe { *res = value };
    rv
}

/// Convert a string to an unsigned long long.
///
/// # Safety
///
/// `s` must point to a valid NUL-terminated string and `res` must be writable.
#[export]
#[inline(never)]
pub unsafe extern "C" fn kstrtoull(s: *const c_char, base: u32, res: *mut u64) -> i32 {
    if s.is_null() || res.is_null() {
        return einval();
    }
    let bytes = unsafe { string_bytes(s) };
    let start = usize::from(byte_at(bytes, 0) == b'+');
    match parse_ull_inner(&bytes[start..], base) {
        Ok(value) => {
            unsafe { *res = value };
            0
        }
        Err(error) => error,
    }
}

/// Convert a string to a signed long long.
///
/// # Safety
///
/// `s` must point to a valid NUL-terminated string and `res` must be writable.
#[export]
#[inline(never)]
pub unsafe extern "C" fn kstrtoll(s: *const c_char, base: u32, res: *mut i64) -> i32 {
    if s.is_null() || res.is_null() {
        return einval();
    }
    let bytes = unsafe { string_bytes(s) };
    if byte_at(bytes, 0) == b'-' {
        let tmp = match parse_ull_inner(&bytes[1..], base) {
            Ok(value) => value,
            Err(error) => return error,
        };
        // Unary minus is unsigned in C. Interpreting that wrapped bit pattern as signed accepts
        // exactly magnitude 2^63 as LLONG_MIN and rejects positive wrapped values.
        let negated = 0u64.wrapping_sub(tmp) as i64;
        if negated > 0 {
            return erange();
        }
        unsafe { *res = negated };
    } else {
        let start = usize::from(byte_at(bytes, 0) == b'+');
        let tmp = match parse_ull_inner(&bytes[start..], base) {
            Ok(value) => value,
            Err(error) => return error,
        };
        if (tmp as i64) < 0 {
            return erange();
        }
        unsafe { *res = tmp as i64 };
    }
    0
}

/// Convert a string to an unsigned long.
///
/// # Safety
///
/// `s` must point to a valid NUL-terminated string and `res` must be writable.
#[export]
pub unsafe extern "C" fn _kstrtoul(s: *const c_char, base: u32, res: *mut usize) -> i32 {
    if res.is_null() {
        return einval();
    }
    let mut tmp = 0u64;
    let rv = unsafe { kstrtoull(s, base, &mut tmp) };
    if rv < 0 {
        return rv;
    }
    if tmp != (tmp as usize) as u64 {
        return erange();
    }
    unsafe { *res = tmp as usize };
    0
}

/// Convert a string to a signed long.
///
/// # Safety
///
/// `s` must point to a valid NUL-terminated string and `res` must be writable.
#[export]
pub unsafe extern "C" fn _kstrtol(s: *const c_char, base: u32, res: *mut isize) -> i32 {
    if res.is_null() {
        return einval();
    }
    let mut tmp = 0i64;
    let rv = unsafe { kstrtoll(s, base, &mut tmp) };
    if rv < 0 {
        return rv;
    }
    if tmp != (tmp as isize) as i64 {
        return erange();
    }
    unsafe { *res = tmp as isize };
    0
}

macro_rules! unsigned_narrow_converter {
    ($name:ident, $ty:ty) => {
        /// Convert a string to this unsigned integer type.
        ///
        /// # Safety
        ///
        /// `s` must point to a valid NUL-terminated string and `res` must be writable.
        #[export]
        #[inline(never)]
        pub unsafe extern "C" fn $name(s: *const c_char, base: u32, res: *mut $ty) -> i32 {
            if res.is_null() {
                return einval();
            }
            let mut tmp = 0u64;
            let rv = unsafe { kstrtoull(s, base, &mut tmp) };
            if rv < 0 {
                return rv;
            }
            if tmp != (tmp as $ty) as u64 {
                return erange();
            }
            unsafe { *res = tmp as $ty };
            0
        }
    };
}

macro_rules! signed_narrow_converter {
    ($name:ident, $ty:ty) => {
        /// Convert a string to this signed integer type.
        ///
        /// # Safety
        ///
        /// `s` must point to a valid NUL-terminated string and `res` must be writable.
        #[export]
        #[inline(never)]
        pub unsafe extern "C" fn $name(s: *const c_char, base: u32, res: *mut $ty) -> i32 {
            if res.is_null() {
                return einval();
            }
            let mut tmp = 0i64;
            let rv = unsafe { kstrtoll(s, base, &mut tmp) };
            if rv < 0 {
                return rv;
            }
            if tmp != (tmp as $ty) as i64 {
                return erange();
            }
            unsafe { *res = tmp as $ty };
            0
        }
    };
}

unsigned_narrow_converter!(kstrtouint, u32);
signed_narrow_converter!(kstrtoint, i32);
unsigned_narrow_converter!(kstrtou16, u16);
signed_narrow_converter!(kstrtos16, i16);
unsigned_narrow_converter!(kstrtou8, u8);
signed_narrow_converter!(kstrtos8, i8);

/// Convert common user input strings into a boolean.
///
/// # Safety
///
/// `s` must either be null or point to a valid NUL-terminated string; `res` must be writable.
#[export]
#[inline(never)]
pub unsafe extern "C" fn kstrtobool(s: *const c_char, res: *mut bool) -> i32 {
    if s.is_null() || res.is_null() {
        return einval();
    }
    let bytes = unsafe { string_bytes(s) };
    let value = match byte_at(bytes, 0) {
        b'e' | b'E' | b'y' | b'Y' | b't' | b'T' | b'1' => Some(true),
        b'd' | b'D' | b'n' | b'N' | b'f' | b'F' | b'0' => Some(false),
        b'o' | b'O' => match byte_at(bytes, 1) {
            b'n' | b'N' => Some(true),
            b'f' | b'F' => Some(false),
            _ => None,
        },
        _ => None,
    };
    let Some(value) = value else {
        return einval();
    };
    unsafe { *res = value };
    0
}

fn pow10_wrapping(mut exponent: u32) -> u64 {
    let mut result = 1u64;
    while exponent != 0 {
        result = result.wrapping_mul(10);
        exponent -= 1;
    }
    result
}

fn parse_udec64_inner(bytes: &[u8], scale: u32) -> Result<u64, i32> {
    let (rv_int, mut value) = parse_integer_bytes(bytes, 10);
    if rv_int & KSTRTOX_OVERFLOW != 0 {
        return Err(erange());
    }
    let mut position = rv_int as usize;

    if byte_at(bytes, position) == b'.' {
        position += 1;
    }

    let (rv_frac, next_value) = parse_integer_limit_bytes(
        &bytes[position.min(bytes.len())..],
        10,
        scale as usize,
        value,
    );
    value = next_value;
    if rv_frac & KSTRTOX_OVERFLOW != 0 {
        return Err(erange());
    }
    position += rv_frac as usize;

    if rv_int == 0 && rv_frac == 0 && !byte_at(bytes, position).is_ascii_digit() {
        return Err(einval());
    }

    while byte_at(bytes, position).is_ascii_digit() {
        position += 1;
    }
    if byte_at(bytes, position) == b'\n' {
        position += 1;
    }
    if byte_at(bytes, position) != 0 {
        return Err(einval());
    }

    if value != 0 {
        let remaining_scale = scale - rv_frac;
        if remaining_scale > 19 {
            return Err(erange());
        }
        let Some(scaled) = value.checked_mul(pow10_wrapping(remaining_scale)) else {
            return Err(erange());
        };
        value = scaled;
    }
    Ok(value)
}

/// Convert a string to an unsigned scaled decimal value.
///
/// # Safety
///
/// `s` must point to a valid NUL-terminated string and `res` must be writable.
#[export]
#[inline(never)]
pub unsafe extern "C" fn kstrtoudec64(s: *const c_char, scale: u32, res: *mut u64) -> i32 {
    if s.is_null() || res.is_null() {
        return einval();
    }
    let bytes = unsafe { string_bytes(s) };
    let start = usize::from(byte_at(bytes, 0) == b'+');
    match parse_udec64_inner(&bytes[start..], scale) {
        Ok(value) => {
            unsafe { *res = value };
            0
        }
        Err(error) => error,
    }
}

/// Convert a string to a signed scaled decimal value.
///
/// # Safety
///
/// `s` must point to a valid NUL-terminated string and `res` must be writable.
#[export]
#[inline(never)]
pub unsafe extern "C" fn kstrtodec64(s: *const c_char, scale: u32, res: *mut i64) -> i32 {
    if s.is_null() || res.is_null() {
        return einval();
    }
    let bytes = unsafe { string_bytes(s) };
    if byte_at(bytes, 0) == b'-' {
        let tmp = match parse_udec64_inner(&bytes[1..], scale) {
            Ok(value) => value,
            Err(error) => return error,
        };
        let negated = 0u64.wrapping_sub(tmp) as i64;
        if negated > 0 {
            return erange();
        }
        unsafe { *res = negated };
    } else {
        let start = usize::from(byte_at(bytes, 0) == b'+');
        let tmp = match parse_udec64_inner(&bytes[start..], scale) {
            Ok(value) => value,
            Err(error) => return error,
        };
        if (tmp as i64) < 0 {
            return erange();
        }
        unsafe { *res = tmp as i64 };
    }
    0
}

fn copy_user_string<const N: usize>(s: *const c_char, count: usize) -> Result<[u8; N], i32> {
    let mut buf = [0u8; N];
    let copy_len = count.min(N - 1);
    if copy_len != 0 {
        let user = UserSlice::new(UserPtr::from_ptr(s as *mut c_void), copy_len);
        if user.reader().read_slice(&mut buf[..copy_len]).is_err() {
            return Err(efault());
        }
    }
    Ok(buf)
}

macro_rules! from_user_converter {
    ($name:ident, $parser:ident, $ty:ty, $bits:expr) => {
        /// Copy a type-sized input buffer from user memory and parse it.
        ///
        /// # Safety
        ///
        /// The user pointer is validated by the user-copy API; `res` must be writable kernel memory.
        #[export]
        pub unsafe extern "C" fn $name(
            s: *const c_char,
            count: usize,
            base: u32,
            res: *mut $ty,
        ) -> i32 {
            const LEN: usize = 1 + $bits + 1 + 1;
            let buf = match copy_user_string::<LEN>(s, count) {
                Ok(buf) => buf,
                Err(error) => return error,
            };
            unsafe { $parser(buf.as_ptr().cast(), base, res) }
        }
    };
}

/// Copy a boolean input from user memory and parse it.
///
/// # Safety
///
/// The user pointer is validated by the user-copy API; `res` must be writable kernel memory.
#[export]
pub unsafe extern "C" fn kstrtobool_from_user(
    s: *const c_char,
    count: usize,
    res: *mut bool,
) -> i32 {
    let buf = match copy_user_string::<4>(s, count) {
        Ok(buf) => buf,
        Err(error) => return error,
    };
    unsafe { kstrtobool(buf.as_ptr().cast(), res) }
}

from_user_converter!(kstrtoull_from_user, kstrtoull, u64, 64);
from_user_converter!(kstrtoll_from_user, kstrtoll, i64, 64);
from_user_converter!(kstrtouint_from_user, kstrtouint, u32, 32);
from_user_converter!(kstrtoint_from_user, kstrtoint, i32, 32);
from_user_converter!(kstrtou16_from_user, kstrtou16, u16, 16);
from_user_converter!(kstrtos16_from_user, kstrtos16, i16, 16);
from_user_converter!(kstrtou8_from_user, kstrtou8, u8, 8);
from_user_converter!(kstrtos8_from_user, kstrtos8, i8, 8);

/// Copy an unsigned-long input from user memory and parse it.
///
/// # Safety
///
/// The user pointer is validated by the user-copy API; `res` must be writable kernel memory.
#[export]
pub unsafe extern "C" fn kstrtoul_from_user(
    s: *const c_char,
    count: usize,
    base: u32,
    res: *mut usize,
) -> i32 {
    const BITS: usize = core::mem::size_of::<usize>() * 8;
    const LEN: usize = 1 + BITS + 1 + 1;
    let buf = match copy_user_string::<LEN>(s, count) {
        Ok(buf) => buf,
        Err(error) => return error,
    };
    unsafe { _kstrtoul(buf.as_ptr().cast(), base, res) }
}

/// Copy a signed-long input from user memory and parse it.
///
/// # Safety
///
/// The user pointer is validated by the user-copy API; `res` must be writable kernel memory.
#[export]
pub unsafe extern "C" fn kstrtol_from_user(
    s: *const c_char,
    count: usize,
    base: u32,
    res: *mut isize,
) -> i32 {
    const BITS: usize = core::mem::size_of::<isize>() * 8;
    const LEN: usize = 1 + BITS + 1 + 1;
    let buf = match copy_user_string::<LEN>(s, count) {
        Ok(buf) => buf,
        Err(error) => return error,
    };
    unsafe { _kstrtol(buf.as_ptr().cast(), base, res) }
}

kernel::export_c_symbol!(kstrtoull);
kernel::export_c_symbol!(kstrtoll);
kernel::export_c_symbol!(_kstrtoul);
kernel::export_c_symbol!(_kstrtol);
kernel::export_c_symbol!(kstrtouint);
kernel::export_c_symbol!(kstrtoint);
kernel::export_c_symbol!(kstrtou16);
kernel::export_c_symbol!(kstrtos16);
kernel::export_c_symbol!(kstrtou8);
kernel::export_c_symbol!(kstrtos8);
kernel::export_c_symbol!(kstrtobool);
kernel::export_c_symbol!(kstrtoudec64);
kernel::export_c_symbol!(kstrtodec64);
kernel::export_c_symbol!(kstrtobool_from_user);
kernel::export_c_symbol!(kstrtoull_from_user);
kernel::export_c_symbol!(kstrtoll_from_user);
kernel::export_c_symbol!(kstrtoul_from_user);
kernel::export_c_symbol!(kstrtol_from_user);
kernel::export_c_symbol!(kstrtouint_from_user);
kernel::export_c_symbol!(kstrtoint_from_user);
kernel::export_c_symbol!(kstrtou16_from_user);
kernel::export_c_symbol!(kstrtos16_from_user);
kernel::export_c_symbol!(kstrtou8_from_user);
kernel::export_c_symbol!(kstrtos8_from_user);

struct KstrtoxModule;

impl kernel::Module for KstrtoxModule {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(Self)
    }
}

module! {
    type: KstrtoxModule,
    name: "kstrtox",
    authors: ["Linux kernel contributors", "Linux Rust migration contributors"],
    description: "Strict integer-string conversion implemented in Rust",
    license: "GPL",
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(kstrtox_rust)]
mod tests {
    use super::*;

    fn cstr(bytes: &'static [u8]) -> *const c_char {
        bytes.as_ptr().cast()
    }

    #[test]
    fn radix_fixup_and_raw_parser_match_kernel_contract() {
        let mut base = 0u32;
        let input = cstr(b"0x10\0");
        let fixed = unsafe { _parse_integer_fixup_radix(input, &mut base) };
        assert_eq!(base, 16);
        assert_eq!(unsafe { fixed.offset_from(input) }, 2);

        let mut value = 0u64;
        let rv =
            unsafe { _parse_integer_limit(cstr(b"ffffffffffffffff\0"), 16, &mut value, 64, 0) };
        assert_eq!(rv, 16);
        assert_eq!(value, u64::MAX);
        let rv =
            unsafe { _parse_integer_limit(cstr(b"10000000000000000\0"), 16, &mut value, 64, 0) };
        assert_eq!(rv & KSTRTOX_OVERFLOW, KSTRTOX_OVERFLOW);
        assert_eq!(value, u64::MAX);
    }

    #[test]
    fn unsigned_and_signed_boundaries_are_exact() {
        let mut uvalue = 77u64;
        assert_eq!(
            unsafe { kstrtoull(cstr(b"18446744073709551615\0"), 10, &mut uvalue) },
            0
        );
        assert_eq!(uvalue, u64::MAX);
        uvalue = 77;
        assert_eq!(
            unsafe { kstrtoull(cstr(b"18446744073709551616\0"), 10, &mut uvalue) },
            erange()
        );
        assert_eq!(uvalue, 77);
        assert_eq!(
            unsafe { kstrtoull(cstr(b"-1\0"), 10, &mut uvalue) },
            einval()
        );

        let mut ivalue = 0i64;
        assert_eq!(
            unsafe { kstrtoll(cstr(b"-9223372036854775808\0"), 10, &mut ivalue) },
            0
        );
        assert_eq!(ivalue, i64::MIN);
        assert_eq!(
            unsafe { kstrtoll(cstr(b"9223372036854775807\0"), 10, &mut ivalue) },
            0
        );
        assert_eq!(ivalue, i64::MAX);
        assert_eq!(
            unsafe { kstrtoll(cstr(b"9223372036854775808\0"), 10, &mut ivalue) },
            erange()
        );
    }

    #[test]
    fn narrow_types_reject_out_of_range_values() {
        let mut u8value = 9u8;
        assert_eq!(unsafe { kstrtou8(cstr(b"255\0"), 10, &mut u8value) }, 0);
        assert_eq!(u8value, 255);
        assert_eq!(
            unsafe { kstrtou8(cstr(b"256\0"), 10, &mut u8value) },
            erange()
        );
        assert_eq!(u8value, 255);

        let mut i8value = 0i8;
        assert_eq!(unsafe { kstrtos8(cstr(b"-128\0"), 10, &mut i8value) }, 0);
        assert_eq!(i8value, -128);
        assert_eq!(
            unsafe { kstrtos8(cstr(b"-129\0"), 10, &mut i8value) },
            erange()
        );
    }

    #[test]
    fn bool_and_scaled_decimal_contracts_are_preserved() {
        let mut value = false;
        assert_eq!(unsafe { kstrtobool(cstr(b"on\0"), &mut value) }, 0);
        assert!(value);
        assert_eq!(unsafe { kstrtobool(cstr(b"off\0"), &mut value) }, 0);
        assert!(!value);
        assert_eq!(
            unsafe { kstrtobool(cstr(b"invalid\0"), &mut value) },
            einval()
        );

        let mut udec = 0u64;
        assert_eq!(unsafe { kstrtoudec64(cstr(b"123.45\0"), 3, &mut udec) }, 0);
        assert_eq!(udec, 123450);
        assert_eq!(unsafe { kstrtoudec64(cstr(b".5\0"), 0, &mut udec) }, 0);
        assert_eq!(udec, 0);

        let mut idec = 0i64;
        assert_eq!(
            unsafe { kstrtodec64(cstr(b"-3.141592\0"), 4, &mut idec) },
            0
        );
        assert_eq!(idec, -31415);
    }
}
