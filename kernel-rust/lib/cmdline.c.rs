// SPDX-License-Identifier: GPL-2.0-only

//! Rust implementation of Linux's generic command-line parsing helpers.
//!
//! This is a byte-level semantic port of `lib/cmdline.c`. It preserves the permissive and sometimes
//! surprising upstream contracts exactly: integer truncation to C `int`, octal/hexadecimal radix
//! autodetection through `simple_strto*`, half-open range expansion followed by reparsing the upper
//! bound, validation-mode counting, memory-suffix saturation, destructive quote handling in
//! `next_arg`, and Linux `ctype` whitespace. Unsafe code is confined to the type-erased C string,
//! output-pointer, and mutation ABI. No C fallback implementation or C export shim is used.

use kernel::bindings;
use kernel::ffi::{c_char, c_int, c_ulonglong};
use kernel::prelude::*;

#[inline]
unsafe fn byte_at(ptr: *const c_char) -> u8 {
    // SAFETY: callers uphold the upstream C-string/buffer contract. Reading as `u8` preserves the
    // byte comparisons performed by the C implementation regardless of `c_char` signedness.
    unsafe { ptr.cast::<u8>().read() }
}

#[inline]
fn is_linux_space(byte: u8) -> bool {
    // This is exactly the set whose `_S` bit is set in the upstream Linux `_ctype` table:
    // byte 0x20, bytes 0x09 through 0x0d, and byte 0xa0.
    matches!(byte, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r' | 0xa0)
}

unsafe fn c_strlen(mut cursor: *const c_char) -> usize {
    let mut len = 0usize;
    // SAFETY: callers provide a valid NUL-terminated string under the upstream contract.
    while unsafe { byte_at(cursor) } != 0 {
        len += 1;
        // SAFETY: the byte just read was non-NUL, so advancing remains inside or at the terminator.
        cursor = unsafe { cursor.add(1) };
    }
    len
}

unsafe fn strncmp_equal(left: *const c_char, right: *const c_char, count: usize) -> bool {
    for offset in 0..count {
        // SAFETY: both strings are valid under the C `strncmp` contract. The loop stops at the
        // first NUL and never reads beyond it, just like the kernel implementation.
        let a = unsafe { byte_at(left.add(offset)) };
        // SAFETY: see above.
        let b = unsafe { byte_at(right.add(offset)) };
        if a == 0 || b == 0 || a != b {
            return a == b;
        }
    }
    true
}

unsafe fn skip_spaces_ptr(mut cursor: *const c_char) -> *mut c_char {
    // SAFETY: `cursor` is a valid NUL-terminated string under the upstream contract.
    while is_linux_space(unsafe { byte_at(cursor) }) {
        // SAFETY: the byte just read was non-NUL whitespace, so advancing stays inside the string.
        cursor = unsafe { cursor.add(1) };
    }
    cursor as *mut c_char
}

/// Expand the upstream half-open numeric range after a hyphen.
///
/// # Safety
///
/// `str_` must be a valid pointer to a cursor positioned at the range hyphen, and `pint` must be
/// valid for the writes implied by `n`, exactly as in the C implementation.
unsafe fn get_range(str_: *mut *mut c_char, pint: *mut c_int, n: c_int) -> c_int {
    // SAFETY: all pointer operations follow the caller contract described above.
    unsafe {
        *str_ = (*str_).add(1);
        let upper_range = bindings::simple_strtol(*str_, core::ptr::null_mut(), 0) as c_int;
        let lower = *pint;
        let (difference, overflowed) = upper_range.overflowing_sub(lower);
        let mut inc_counter = difference;
        if overflowed {
            inc_counter = if upper_range < lower { -1 } else { c_int::MAX };
        }

        let mut x = lower;
        let mut remaining = n;
        let mut out = pint;
        while remaining != 0 && x < upper_range {
            *out = x;
            out = out.add(1);
            x = x.wrapping_add(1);
            remaining = remaining.wrapping_sub(1);
        }
        inc_counter
    }
}

/// Parse an integer from an option string, preserving upstream `get_option()` semantics.
///
/// # Safety
///
/// `str_` must be a valid pointer to a string cursor and `pint`, when non-null, must be valid for
/// write. The pointed-to string is not modified, but the cursor itself is advanced destructively as
/// in the C API.
#[export]
pub unsafe extern "C" fn get_option(str_: *mut *mut c_char, pint: *mut c_int) -> c_int {
    // SAFETY: `str_` is valid under the caller contract.
    let mut cur = unsafe { *str_ };
    if cur.is_null() || unsafe { byte_at(cur) } == 0 {
        return 0;
    }

    let negative = unsafe { byte_at(cur) } == b'-';
    let value = if negative {
        // SAFETY: the leading hyphen is inside the string, so advancing stays inside it.
        cur = unsafe { cur.add(1) };
        // SAFETY: both pointers satisfy the `simple_strtoull` C ABI contract.
        let parsed = (unsafe { bindings::simple_strtoull(cur, str_, 0) }) as u64;
        0u64.wrapping_sub(parsed) as c_int
    } else {
        // SAFETY: both pointers satisfy the `simple_strtoull` C ABI contract.
        (unsafe { bindings::simple_strtoull(cur, str_, 0) }) as c_int
    };

    if !pint.is_null() {
        // SAFETY: non-null `pint` is valid for write under the caller contract.
        unsafe { *pint = value };
    }

    // SAFETY: `str_` remains a valid cursor pointer.
    let end = unsafe { *str_ };
    if cur == end {
        return 0;
    }
    if unsafe { byte_at(end) } == b',' {
        // SAFETY: the comma is inside the string, so advancing stays inside or at the terminator.
        unsafe { *str_ = end.add(1) };
        return 2;
    }
    if unsafe { byte_at(end) } == b'-' {
        return 3;
    }

    1
}

/// Parse a comma-separated integer list with upstream range and validation semantics.
///
/// # Safety
///
/// `ints` must be valid for at least one element and for `nints` elements whenever `nints` is
/// positive, as required by the upstream API. The returned pointer aliases the input string.
#[export]
pub unsafe extern "C" fn get_options(
    str_: *const c_char,
    nints: c_int,
    ints: *mut c_int,
) -> *mut c_char {
    let validate = nints == 0;
    let mut i: c_int = 1;
    // The C implementation casts away const only for cursor iteration, not for string mutation.
    let mut cursor = str_ as *mut c_char;

    while i < nints || validate {
        let pint = if validate {
            ints
        } else {
            // SAFETY: `i < nints` here and the caller provides `nints` elements.
            unsafe { ints.add(i as usize) }
        };

        // SAFETY: `cursor` is passed only as the moving parse cursor and `pint` is valid above.
        let res = unsafe { get_option(&mut cursor, pint) };
        if res == 0 {
            break;
        }
        if res == 3 {
            let n = if validate { 0 } else { nints - i };
            // SAFETY: `cursor` is positioned at the hyphen and `pint`/`n` match upstream layout.
            let range_nums = unsafe { get_range(&mut cursor, pint, n) };
            if range_nums < 0 {
                break;
            }
            if !validate && range_nums > n {
                i = nints;
                break;
            }
            if range_nums >= c_int::MAX - i {
                break;
            }
            i += range_nums - 1;
        }
        i += 1;
        if res == 1 {
            break;
        }
    }

    // SAFETY: the upstream contract requires at least one output element even in validation mode.
    unsafe { *ints = i - 1 };
    cursor
}

/// Parse a number with binary memory suffixes, preserving upstream `memparse()` semantics.
///
/// # Safety
///
/// `ptr` must be a valid NUL-terminated string. `retptr`, when non-null, must be valid for write.
#[export]
pub unsafe extern "C" fn memparse(ptr: *const c_char, retptr: *mut *mut c_char) -> c_ulonglong {
    let mut endptr: *mut c_char = core::ptr::null_mut();
    // SAFETY: both pointers satisfy the `simple_strtoull` C ABI contract.
    let mut ret = (unsafe { bindings::simple_strtoull(ptr, &mut endptr, 0) }) as u64;
    // SAFETY: `endptr` is set by `simple_strtoull` to a position inside or at the input NUL.
    let suffix = unsafe { byte_at(endptr) };
    let shl = match suffix {
        b'E' | b'e' => 60,
        b'P' | b'p' => 50,
        b'T' | b't' => 40,
        b'G' | b'g' => 30,
        b'M' | b'm' => 20,
        b'K' | b'k' => 10,
        _ => 0,
    };

    if shl != 0 && ptr != endptr as *const c_char {
        // `shl` is at most 60. A checked multiplication by the same power of two is exactly the
        // unsigned overflow predicate implemented by upstream `check_shl_overflow`.
        if let Some(shifted) = ret.checked_mul(1u64 << shl) {
            ret = shifted;
        } else {
            ret = u64::MAX;
        }
        // SAFETY: the suffix byte is inside the string, so advancing stays inside or at the NUL.
        endptr = unsafe { endptr.add(1) };
    }

    if !retptr.is_null() {
        // SAFETY: non-null `retptr` is valid for write under the caller contract.
        unsafe { *retptr = endptr };
    }

    ret as c_ulonglong
}

/// Test whether a comma-separated option list contains an exact option token.
///
/// # Safety
///
/// `str_` and `option` must be valid NUL-terminated strings.
#[export]
pub unsafe extern "C" fn parse_option_str(str_: *const c_char, option: *const c_char) -> bool {
    let mut cursor = str_;
    // SAFETY: `option` is a valid NUL-terminated string.
    let option_len = unsafe { c_strlen(option) };

    // SAFETY: `cursor` remains inside the NUL-terminated input throughout the scan.
    while unsafe { byte_at(cursor) } != 0 {
        // SAFETY: both pointers satisfy the bounded C `strncmp` contract. Equality is all that is
        // needed here, but the helper preserves the upstream NUL stopping rule.
        if unsafe { strncmp_equal(cursor, option, option_len) } {
            // Upstream advances the scan cursor by the option length even when the following byte
            // proves that this was not an exact token. That detail is observable for options that
            // themselves contain commas and is preserved deliberately.
            cursor = unsafe { cursor.add(option_len) };
            let terminator = unsafe { byte_at(cursor) };
            if terminator == 0 || terminator == b',' {
                return true;
            }
        }

        while unsafe { byte_at(cursor) } != 0 && unsafe { byte_at(cursor) } != b',' {
            // SAFETY: the current byte is non-NUL, so advancing remains inside the string.
            cursor = unsafe { cursor.add(1) };
        }
        if unsafe { byte_at(cursor) } == b',' {
            // SAFETY: the comma is inside the string, so advancing stays inside or at the NUL.
            cursor = unsafe { cursor.add(1) };
        }
    }

    false
}

/// Destructively split the next `param[=value]` token, preserving upstream quoting semantics.
///
/// # Safety
///
/// `args` must be a writable NUL-terminated string, and `param` and `val` must be valid for write.
/// The returned pointer aliases `args`. This function intentionally mutates separators and selected
/// quote bytes exactly like the C implementation.
#[export]
pub unsafe extern "C" fn next_arg(
    args: *mut c_char,
    param: *mut *mut c_char,
    val: *mut *mut c_char,
) -> *mut c_char {
    let mut args = args;
    let mut equals = 0usize;
    let mut in_quote = false;
    let mut quoted = false;

    if unsafe { byte_at(args) } == b'"' {
        // SAFETY: the quote is inside the writable input string.
        args = unsafe { args.add(1) };
        in_quote = true;
        quoted = true;
    }

    let mut i = 0usize;
    loop {
        // SAFETY: `i` never advances past the NUL because iteration stops when it is read.
        let byte = unsafe { byte_at(args.add(i)) };
        if byte == 0 || (is_linux_space(byte) && !in_quote) {
            break;
        }
        if equals == 0 && byte == b'=' {
            equals = i;
        }
        if byte == b'"' {
            in_quote = !in_quote;
        }
        i += 1;
    }

    // SAFETY: `param` is valid for write under the caller contract.
    unsafe { *param = args };
    if equals == 0 {
        // SAFETY: `val` is valid for write under the caller contract.
        unsafe { *val = core::ptr::null_mut() };
    } else {
        // SAFETY: `equals < i`, so this position is inside the writable token.
        unsafe { *args.add(equals) = 0 };
        // SAFETY: `val` is valid for write, and the value start is inside or at the token NUL.
        unsafe { *val = args.add(equals + 1) };
        // SAFETY: read the value pointer just stored above.
        let value = unsafe { *val };
        if unsafe { byte_at(value) } == b'"' {
            // SAFETY: `val` remains valid for write; advancing over the quote stays in the token.
            unsafe { *val = value.add(1) };
            // An equals sign necessarily implies `i > 0`, matching the upstream access pattern.
            if unsafe { byte_at(args.add(i - 1)) } == b'"' {
                // SAFETY: this final quote is inside the writable token.
                unsafe { *args.add(i - 1) = 0 };
            }
        }
    }

    let strip_trailing_quote = quoted && i > 0 && unsafe { byte_at(args.add(i - 1)) } == b'"';
    if strip_trailing_quote {
        // SAFETY: this final quote is inside the writable token.
        unsafe { *args.add(i - 1) = 0 };
    }

    // SAFETY: `i` is the token terminator or the first unquoted whitespace, both inside the input.
    let end = unsafe { args.add(i) };
    let next = if unsafe { byte_at(end) } != 0 {
        // SAFETY: `end` is inside the writable input.
        unsafe { *end = 0 };
        // SAFETY: advancing over the replaced whitespace remains inside or at the input NUL.
        unsafe { end.add(1) }
    } else {
        end
    };

    // SAFETY: `next` is inside the original NUL-terminated writable string.
    unsafe { skip_spaces_ptr(next) }
}

kernel::export_c_symbol!(get_option);
kernel::export_c_symbol!(get_options);
kernel::export_c_symbol!(memparse);
kernel::export_c_symbol!(next_arg);

struct CmdlineModule;

impl kernel::Module for CmdlineModule {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(Self)
    }
}

module! {
    type: CmdlineModule,
    name: "cmdline",
    authors: ["Linux kernel contributors", "Linux Rust migration contributors"],
    description: "Kernel command-line parsing helpers implemented in Rust",
    license: "GPL",
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(cmdline_rust)]
mod tests {
    use super::*;

    fn cstr(bytes: &[u8]) -> *const c_char {
        bytes.as_ptr().cast()
    }

    unsafe fn expect_cstr(ptr: *const c_char, expected: &[u8]) {
        assert!(!ptr.is_null());
        for (index, &byte) in expected.iter().enumerate() {
            // SAFETY: the test vector is known to point inside a live mutable input string.
            assert_eq!(unsafe { *ptr.cast::<u8>().add(index) }, byte);
        }
        // SAFETY: same live input string; the byte after the expected text must be the terminator.
        assert_eq!(unsafe { *ptr.cast::<u8>().add(expected.len()) }, 0);
    }

    unsafe fn option_result(input: &[u8]) -> (c_int, isize, c_int) {
        let base = input.as_ptr() as *mut c_char;
        let mut cursor = base;
        let mut value = 0x5151_5151u32 as c_int;
        // SAFETY: `input` is NUL-terminated in every caller and `get_option` does not mutate it.
        let rc = unsafe { get_option(&mut cursor, &mut value) };
        // SAFETY: both pointers are derived from the same input allocation.
        let offset = unsafe { cursor.offset_from(base) };
        (rc, offset, value)
    }

    const SUFFIXES: &[&[u8]] = &[
        b"\"\"\0", b"\0", b"=\0", b"\"-\0", b",\0", b"-,\0", b",-\0", b"-\0", b"+,\0", b"--\0",
        b",,\0", b"''\0", b"\"\",\0", b"\",\"\0", b"-\"\"\0", b"\"\0",
    ];

    const LEAD_RCS: &[c_int] = &[1, 1, 1, 1, 2, 3, 2, 3, 1, 3, 2, 1, 1, 1, 3, 1];

    fn with_117_prefix(suffix: &[u8]) -> [u8; 32] {
        let mut out = [0u8; 32];
        out[..3].copy_from_slice(b"117");
        out[3..3 + suffix.len()].copy_from_slice(suffix);
        out
    }

    fn with_117_suffix(prefix: &[u8]) -> [u8; 32] {
        let mut out = [0u8; 32];
        out[..prefix.len()].copy_from_slice(prefix);
        let digits_at = prefix.len() - 1;
        out[digits_at..digits_at + 3].copy_from_slice(b"117");
        out
    }

    #[test]
    fn get_option_noninteger_edges_match_upstream() {
        for &suffix in SUFFIXES {
            let (rc, offset, value) = unsafe { option_result(suffix) };
            assert_eq!(rc, 0);
            assert_eq!(offset, isize::from(suffix[0] == b'-'));
            // Upstream returns before writing `pint` only when the input string itself is empty.
            if suffix == b"\0" {
                assert_eq!(value, 0x5151_5151u32 as c_int);
            } else {
                assert_eq!(value, 0);
            }
        }
    }

    #[test]
    fn get_option_leading_integer_edges_match_upstream() {
        for (index, &suffix) in SUFFIXES.iter().enumerate() {
            let input = with_117_prefix(suffix);
            let (rc, offset, value) = unsafe { option_result(&input) };
            assert_eq!(rc, LEAD_RCS[index]);
            assert_eq!(offset, 3 + isize::from(rc == 2));
            assert_eq!(value, 117);
        }
    }

    #[test]
    fn get_option_trailing_integer_edges_match_upstream() {
        for &prefix in SUFFIXES {
            let input = with_117_suffix(prefix);
            let logical_len = prefix.len() - 1 + 3;
            let valid = prefix == b"\0" || prefix == b"-\0";
            let expected_rc = if valid { 1 } else { 0 };
            let expected_offset = if valid {
                logical_len as isize
            } else {
                isize::from(prefix[0] == b'-')
            };
            let (rc, offset, value) = unsafe { option_result(&input) };
            assert_eq!(rc, expected_rc);
            assert_eq!(offset, expected_offset);
            if prefix == b"-\0" {
                assert_eq!(value, -117);
            } else if valid {
                assert_eq!(value, 117);
            } else {
                assert_eq!(value, 0);
            }
        }
    }

    #[test]
    fn get_option_radix_truncation_and_null_output_match_c_contract() {
        let (rc, offset, value) = unsafe { option_result(b"0x10,\0") };
        assert_eq!((rc, offset, value), (2, 5, 16));
        assert_eq!(unsafe { option_result(b"010\0") }.2, 8);
        assert_eq!(unsafe { option_result(b"-010\0") }.2, -8);
        assert_eq!(unsafe { option_result(b"4294967296\0") }.2, 0);
        assert_eq!(unsafe { option_result(b"4294967297\0") }.2, 1);
        assert_eq!(unsafe { option_result(b"18446744073709551615\0") }.2, -1);

        let input = b"123\0";
        let base = input.as_ptr() as *mut c_char;
        let mut cursor = base;
        // SAFETY: a null output pointer is explicitly permitted by the upstream validator mode.
        assert_eq!(unsafe { get_option(&mut cursor, core::ptr::null_mut()) }, 1);
        // SAFETY: both pointers are derived from the same input allocation.
        assert_eq!(unsafe { cursor.offset_from(base) }, 3);
    }

    const RANGE_CASES: &[(&[u8], [c_int; 16])] = &[
        (b"-7\0", [1, -7, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]),
        (b"--7\0", [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]),
        (b"-1-2\0", [4, -1, 0, 1, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]),
        (b"7--9\0", [0, 7, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]),
        (b"7-\0", [0, 7, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]),
        (
            b"-7--9\0",
            [0, -7, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        ),
        (b"7-9,\0", [3, 7, 8, 9, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]),
        (b"9-7\0", [0, 9, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]),
        (b"5-a\0", [0, 5, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]),
        (b"a-5\0", [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]),
        (b"5-8\0", [4, 5, 6, 7, 8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]),
        (b",8-5\0", [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]),
        (b"+,1\0", [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]),
        (b"-,4\0", [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]),
        (
            b"-3,0-1,6\0",
            [4, -3, 0, 1, 6, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        ),
        (b"4,-\0", [1, 4, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]),
        (b" +2\0", [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]),
        (b" -9\0", [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]),
        (
            b"0-1,-3,6\0",
            [4, 0, 1, -3, 6, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        ),
        (b"- 9\0", [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]),
    ];

    #[test]
    fn get_options_range_vectors_match_upstream() {
        for &(input, expected) in RANGE_CASES {
            let mut parsed = [0i32; 16];
            // SAFETY: input is NUL-terminated and `parsed` has the supplied sixteen elements.
            unsafe { get_options(cstr(input), 16, parsed.as_mut_ptr()) };
            assert_eq!(parsed, expected);

            let mut validated = [0i32; 16];
            // SAFETY: validation mode writes only element zero, which is present.
            unsafe { get_options(cstr(input), 0, validated.as_mut_ptr()) };
            assert_eq!(validated[0], expected[0]);
            assert_eq!(&validated[1..], &[0i32; 15]);
        }
    }

    const RANGE_OVERFLOW_CASES: &[(&[u8], [c_int; 4], c_int)] = &[
        (b"1-100\0", [3, 1, 2, 3], 100),
        (b"1,5-100,7\0", [3, 1, 5, 6], 98),
        (b"1-2147483646\0", [3, 1, 2, 3], 2147483646),
        (b"0-2147483647\0", [3, 0, 1, 2], 0),
        (b"-5-2147483647\0", [3, -5, -4, -3], 0),
        (b"2147483647--5\0", [0, 2147483647, 0, 0], 0),
        (b"1,0-2147483647\0", [3, 1, 0, 1], 1),
    ];

    #[test]
    fn get_options_range_overflow_and_validation_match_upstream() {
        for &(input, expected, validated_count) in RANGE_OVERFLOW_CASES {
            let mut parsed = [0i32; 6];
            // SAFETY: four elements are supplied, leaving the final two as guard elements.
            unsafe { get_options(cstr(input), 4, parsed.as_mut_ptr()) };
            assert_eq!(&parsed[..4], &expected);
            assert_eq!(parsed[4], 0);
            assert_eq!(parsed[5], 0);

            let mut validated = 0i32;
            // SAFETY: validation mode requires and uses exactly one output element.
            unsafe { get_options(cstr(input), 0, &mut validated) };
            assert_eq!(validated, validated_count);
        }
    }

    #[test]
    fn next_arg_quoted_value_matches_upstream() {
        let mut input = *b"foo=\"bar baz\" qux=1\0";
        let mut param: *mut c_char = core::ptr::null_mut();
        let mut val: *mut c_char = core::ptr::null_mut();
        // SAFETY: `input` is writable and NUL-terminated; output pointers are valid.
        let mut next = unsafe { next_arg(input.as_mut_ptr().cast(), &mut param, &mut val) };
        unsafe {
            expect_cstr(param, b"foo");
            expect_cstr(val, b"bar baz");
            expect_cstr(next, b"qux=1");

            next = next_arg(next, &mut param, &mut val);
            expect_cstr(param, b"qux");
            expect_cstr(val, b"1");
            expect_cstr(next, b"");
        }
    }

    #[test]
    fn next_arg_bare_quote_regression_matches_upstream() {
        let mut input = *b"foo=bar \"\0";
        let mut param: *mut c_char = core::ptr::null_mut();
        let mut val: *mut c_char = core::ptr::null_mut();
        // SAFETY: `input` is writable and NUL-terminated; output pointers are valid.
        let mut next = unsafe { next_arg(input.as_mut_ptr().cast(), &mut param, &mut val) };
        unsafe {
            expect_cstr(param, b"foo");
            expect_cstr(val, b"bar");
            expect_cstr(next, b"\"");

            next = next_arg(next, &mut param, &mut val);
            expect_cstr(param, b"");
            assert!(val.is_null());
            expect_cstr(next, b"");
        }
    }

    #[test]
    fn next_arg_mixed_tokens_match_upstream() {
        let mut input = *b"bbb= jjj kkk=\"a=b\"\0";
        let mut param: *mut c_char = core::ptr::null_mut();
        let mut val: *mut c_char = core::ptr::null_mut();
        // SAFETY: `input` is writable and NUL-terminated; output pointers are valid.
        let mut next = unsafe { next_arg(input.as_mut_ptr().cast(), &mut param, &mut val) };
        unsafe {
            expect_cstr(param, b"bbb");
            expect_cstr(val, b"");
            expect_cstr(next, b"jjj kkk=\"a=b\"");

            next = next_arg(next, &mut param, &mut val);
            expect_cstr(param, b"jjj");
            assert!(val.is_null());
            expect_cstr(next, b"kkk=\"a=b\"");

            next = next_arg(next, &mut param, &mut val);
            expect_cstr(param, b"kkk");
            expect_cstr(val, b"a=b");
            expect_cstr(next, b"");
        }
    }

    const KIB: u64 = 1 << 10;
    const MIB: u64 = 1 << 20;
    const GIB: u64 = 1 << 30;
    const TIB: u64 = 1 << 40;
    const PIB: u64 = 1 << 50;
    const EIB: u64 = 1 << 60;

    const MEMPARSE_CASES: &[(&[u8], u8, u64)] = &[
        (b"0\0", 0, 0),
        (b"1\0", 0, 1),
        (b"a\0", b'a', 0),
        (b"k\0", b'k', 0),
        (b"E\0", b'E', 0),
        (b"0xb\0", 0, 11),
        (b"0xz\0", b'x', 0),
        (b"1234\0", 0, 1234),
        (b"04567\0", 0, 2423),
        (b"0x9876\0", 0, 39030),
        (b"05678\0", b'8', 375),
        (b"0xabcdefz\0", b'z', 11259375),
        (b"0cdba\0", b'c', 0),
        (b"4K\0", 0, 4 * KIB),
        (b"0x10k@0xaaaabbbb\0", b'@', 16 * KIB),
        (b"32M\0", 0, 32 * MIB),
        (b"067m:foo\0", b':', 55 * MIB),
        (b"2G;bar=baz\0", b';', 2 * GIB),
        (b"07gz\0", b'z', 7 * GIB),
        (b"3T+data\0", b'+', 3 * TIB),
        (b"04t,ro\0", b',', 4 * TIB),
        (b"012p\0", 0, 10 * PIB),
        (b"7P,sync\0", b',', 7 * PIB),
        (b"0x2e\0", 0, 46),
        (b"2E and more\0", b' ', 2 * EIB),
        (b"18446744073709551615\0", 0, u64::MAX),
        (b"0xffffffffffffffff0\0", 0, u64::MAX),
        (b"1111111111111111111T\0", 0, u64::MAX),
        (b"222222222222222222222G\0", 0, u64::MAX),
        (b"3333333333333333333333M\0", 0, u64::MAX),
    ];

    #[test]
    fn memparse_vectors_match_upstream() {
        for &(input, unrecognized, expected) in MEMPARSE_CASES {
            let mut retptr: *mut c_char = core::ptr::null_mut();
            // SAFETY: input is NUL-terminated and `retptr` is valid.
            let value = unsafe { memparse(cstr(input), &mut retptr) };
            assert_eq!(value, expected);
            assert!(!retptr.is_null());
            // SAFETY: `retptr` points inside the static NUL-terminated input.
            assert_eq!(unsafe { byte_at(retptr) }, unrecognized);
        }

        // SAFETY: a null return-pointer output is explicitly optional upstream.
        assert_eq!(
            unsafe { memparse(cstr(b"1K\0"), core::ptr::null_mut()) },
            KIB
        );
    }

    #[test]
    fn parse_option_str_exact_token_and_empty_option_edges_match_upstream() {
        assert!(unsafe { parse_option_str(cstr(b"a=b,c\0"), cstr(b"c\0")) });
        assert!(!unsafe { parse_option_str(cstr(b"a=b,c\0"), cstr(b"b\0")) });
        assert!(unsafe { parse_option_str(cstr(b"aa,a,b\0"), cstr(b"a\0")) });
        assert!(!unsafe { parse_option_str(cstr(b"aax\0"), cstr(b"a\0")) });
        assert!(unsafe { parse_option_str(cstr(b",x\0"), cstr(b"\0")) });
        assert!(!unsafe { parse_option_str(cstr(b"x\0"), cstr(b"\0")) });
        assert!(!unsafe { parse_option_str(cstr(b"\0"), cstr(b"\0")) });
        assert!(unsafe { parse_option_str(cstr(b"a,b\0"), cstr(b"a,b\0")) });
        assert!(unsafe { parse_option_str(cstr(b"a,b,c\0"), cstr(b"a,b\0")) });
    }

    #[test]
    fn linux_ctype_whitespace_including_hard_space_is_used() {
        let mut input = *b"alpha\xa0beta\0";
        let mut param: *mut c_char = core::ptr::null_mut();
        let mut val: *mut c_char = core::ptr::null_mut();
        // SAFETY: `input` is writable and NUL-terminated; output pointers are valid.
        let next = unsafe { next_arg(input.as_mut_ptr().cast(), &mut param, &mut val) };
        unsafe {
            expect_cstr(param, b"alpha");
            expect_cstr(next, b"beta");
        }
        assert!(val.is_null());
    }
}
