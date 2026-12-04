// SPDX-License-Identifier: GPL-2.0-only

//! Rust implementation of Linux's simple option parser.
//!
//! The token-pattern matcher, substring numeric conversion entry points, wildcard matcher, and
//! substring copy/duplication ABI are implemented here in Rust. There is no C fallback
//! implementation or export shim. As upstream did, the implementation uses kernel primitive
//! services for the already-existing `simple_strto*`/`kstrto*` numeric parsers and for the
//! kmalloc-backed `kmemdup_nul` allocation helper; those services are outside `lib/parser.c` and
//! are not replacement implementations of the parser itself.

use kernel::bindings;
use kernel::ffi::{c_char, c_int, c_uint};
use kernel::prelude::*;

const NUMBER_BUF_LEN: usize = 24;
const MAX_OPT_ARGS: usize = 3;

#[inline]
fn einval() -> i32 {
    -(bindings::EINVAL as i32)
}

#[inline]
fn erange() -> i32 {
    -(bindings::ERANGE as i32)
}

/// Read one byte from a C string or parser input pointer.
///
/// # Safety
///
/// The pointer must be readable at its current position under the caller's upstream C contract.
#[inline]
unsafe fn read_byte(ptr: *const c_char) -> u8 {
    // SAFETY: the caller upholds the pointer validity contract documented for the caller.
    unsafe { *ptr }
}

/// Return whether two NUL-terminated byte strings are equal.
///
/// # Safety
///
/// Both pointers must reference readable NUL-terminated strings.
unsafe fn strings_equal(mut left: *const c_char, mut right: *const c_char) -> bool {
    loop {
        // SAFETY: both cursors remain at or before their respective terminators.
        let a = unsafe { read_byte(left) };
        // SAFETY: same contract for the second string.
        let b = unsafe { read_byte(right) };
        if a != b {
            return false;
        }
        if a == 0 {
            return true;
        }
        left = left.wrapping_add(1);
        right = right.wrapping_add(1);
    }
}

/// Return whether `strncmp(left, right, len)` would be nonzero.
///
/// # Safety
///
/// Reads follow the same early-termination behavior as `strncmp`; bytes after a NUL mismatch or
/// equal NUL are not inspected.
unsafe fn strncmp_differs(left: *const c_char, right: *const c_char, len: usize) -> bool {
    for index in 0..len {
        // SAFETY: this loop stops no later than strncmp would for the same valid C strings.
        let a = unsafe { read_byte(left.wrapping_add(index)) };
        // SAFETY: same contract for the second input.
        let b = unsafe { read_byte(right.wrapping_add(index)) };
        if a != b {
            return true;
        }
        if a == 0 {
            return false;
        }
    }
    false
}

/// Compute the length of a NUL-terminated byte string.
///
/// # Safety
///
/// `start` must reference a readable NUL-terminated string.
unsafe fn c_string_len(start: *const c_char) -> usize {
    let mut cursor = start;
    let mut len = 0usize;
    // SAFETY: the cursor remains within the string through its terminator.
    while unsafe { read_byte(cursor) } != 0 {
        len += 1;
        cursor = cursor.wrapping_add(1);
    }
    len
}

/// Determine whether a single token pattern matches an input string.
///
/// This is a direct Rust implementation of upstream's static `match_one`, including its eager
/// `%s` capture, decimal width parsing, `%%` escape, numeric conversion end-pointer semantics,
/// and three-argument limit.
///
/// # Safety
///
/// `s` and non-null `pattern` must reference valid NUL-terminated strings. `args` must either be
/// null or reference writable storage for at least `MAX_OPT_ARGS` substring objects. Null `args`
/// is valid only for patterns that cannot capture arguments; this matches the existing kernel
/// caller contract.
unsafe fn match_one_impl(
    mut s: *mut c_char,
    mut pattern: *const c_char,
    args: *mut bindings::substring_t,
) -> c_int {
    if pattern.is_null() {
        return 1;
    }

    let mut argc = 0usize;
    loop {
        let mut len: c_int = -1;
        let mut meta = pattern;
        let mut prefix_len = 0usize;

        // SAFETY: `pattern` is a valid NUL-terminated string; the scan stops at `%` or NUL.
        while unsafe { read_byte(meta) } != 0 && unsafe { read_byte(meta) } != b'%' {
            meta = meta.wrapping_add(1);
            prefix_len += 1;
        }

        // SAFETY: `meta` still denotes a byte in the pattern string.
        if unsafe { read_byte(meta) } == 0 {
            // SAFETY: both remaining strings are valid NUL-terminated strings.
            return c_int::from(unsafe { strings_equal(pattern, s) });
        }

        // SAFETY: the prefix scan uses strncmp-equivalent bounded early-exit reads.
        if unsafe { strncmp_differs(pattern, s, prefix_len) } {
            return 0;
        }

        s = s.wrapping_add(prefix_len);
        pattern = meta.wrapping_add(1);

        // SAFETY: the byte after `%` is readable because the pattern is NUL-terminated.
        let after_percent = unsafe { read_byte(pattern) };
        if after_percent.is_ascii_digit() {
            let mut width_end = pattern as *mut c_char;
            // SAFETY: `pattern` is a valid input string and `width_end` is a valid end-pointer
            // object. The numeric parser does not mutate the input through the const-cast value;
            // the cast is needed only because the historical end-pointer type is `char **`.
            let width = unsafe { bindings::simple_strtoul(pattern, &mut width_end, 10) };
            pattern = width_end;
            len = width as c_int;
        } else if after_percent == b'%' {
            // SAFETY: `s` is readable at its current position under the input-string contract.
            let input_byte = unsafe { read_byte(s) };
            s = s.wrapping_add(1);
            if input_byte != b'%' {
                return 0;
            }
            pattern = pattern.wrapping_add(1);
            continue;
        }

        if argc >= MAX_OPT_ARGS {
            return 0;
        }

        let arg = args.wrapping_add(argc);
        // SAFETY: non-null `args` must be writable for `MAX_OPT_ARGS` entries under the upstream
        // contract. Patterns with captures and null `args` are invalid callers in C as well.
        unsafe { (*arg).from = s };

        // SAFETY: the specifier byte is readable within the NUL-terminated pattern.
        let specifier = unsafe { read_byte(pattern) };
        pattern = pattern.wrapping_add(1);

        match specifier {
            b's' => {
                // SAFETY: `s` is a valid NUL-terminated string at the capture start.
                let string_len = unsafe { c_string_len(s) };
                if string_len == 0 {
                    return 0;
                }
                // C compares the signed int width with size_t after unsigned conversion. The
                // Rust cast reproduces that conversion, including negative-width wraparound.
                if len == -1 || (len as usize) > string_len {
                    len = string_len as c_int;
                }
                // SAFETY: this is the same positive/negative int displacement used by upstream.
                // Wrapping pointer arithmetic avoids imposing additional Rust validity requirements;
                // valid callers get exactly the in-range C result.
                unsafe { (*arg).to = s.wrapping_offset(len as isize) };
            }
            b'd' => {
                // SAFETY: `s` is a valid C string and the output field is the exact end-pointer
                // storage used by upstream.
                let _ =
                    unsafe { bindings::simple_strtol(s, core::ptr::addr_of_mut!((*arg).to), 0) };
            }
            b'u' => {
                // SAFETY: same numeric-parser contract as above.
                let _ =
                    unsafe { bindings::simple_strtoul(s, core::ptr::addr_of_mut!((*arg).to), 0) };
            }
            b'o' => {
                // SAFETY: same numeric-parser contract as above.
                let _ =
                    unsafe { bindings::simple_strtoul(s, core::ptr::addr_of_mut!((*arg).to), 8) };
            }
            b'x' => {
                // SAFETY: same numeric-parser contract as above.
                let _ =
                    unsafe { bindings::simple_strtoul(s, core::ptr::addr_of_mut!((*arg).to), 16) };
            }
            _ => return 0,
        }

        if matches!(specifier, b'd' | b'u' | b'o' | b'x') {
            // SAFETY: both fields were initialized for this capture before this comparison.
            if unsafe { (*arg).to == (*arg).from } {
                return 0;
            }
        }

        // SAFETY: the capture fields are initialized at this point.
        s = unsafe { (*arg).to };
        argc += 1;
    }
}

/// Find the first token pattern matching `s` and return its token number.
///
/// # Safety
///
/// `s` must reference a valid NUL-terminated string. `table` must reference a NULL-pattern-
/// terminated array of match tokens. `args` must satisfy the capture-storage contract described
/// for `match_one_impl`.
#[export]
pub unsafe extern "C" fn match_token(
    s: *mut c_char,
    table: *const bindings::match_token,
    args: *mut bindings::substring_t,
) -> c_int {
    let mut entry = table;
    // SAFETY: the caller guarantees a live NULL-terminated match table. The loop deliberately
    // evaluates the first entry before advancing, exactly as upstream.
    while unsafe { match_one_impl(s, (*entry).pattern, args) } == 0 {
        entry = entry.wrapping_add(1);
    }
    // SAFETY: the terminating NULL pattern always matches, so `entry` denotes a valid table entry.
    unsafe { (*entry).token }
}

/// Copy a substring into a sized destination buffer.
///
/// # Safety
///
/// `src` must be a readable substring object. If copying occurs, its `[from,to)` bytes must be
/// readable, `dest` must be writable for `size` bytes, and the regions must not overlap. These
/// are the inherited `memcpy` and pointer contracts from upstream.
#[export]
pub unsafe extern "C" fn match_strlcpy(
    dest: *mut c_char,
    src: *const bindings::substring_t,
    size: usize,
) -> usize {
    // SAFETY: the caller guarantees a readable substring object.
    let (from, to) = unsafe { ((*src).from, (*src).to) };
    // Pointer subtraction in C is only defined for valid substrings in one object. Address-space
    // wrapping subtraction reproduces the resulting byte count for valid callers without adding
    // another Rust validity precondition.
    let length = (to as usize).wrapping_sub(from as usize);

    if size != 0 {
        let copy_len = if length >= size { size - 1 } else { length };
        if copy_len != 0 {
            // SAFETY: the source is readable for the substring length and the destination is
            // writable for `size` bytes; `copy_len` is bounded by both. Upstream uses `memcpy`,
            // so overlapping ranges remain outside the API contract.
            unsafe { core::ptr::copy_nonoverlapping(from, dest, copy_len) };
        }
        // SAFETY: `copy_len` is at most `size - 1`, so this NUL write is in bounds.
        unsafe { *dest.wrapping_add(copy_len) = 0 };
    }
    length
}

/// Parse an integer in a substring using upstream's length-limited simple parser.
///
/// # Safety
///
/// `s` and `result` must satisfy the same readable/writable substring and output-pointer contract
/// as the exported numeric functions.
unsafe fn match_number_impl(
    s: *mut bindings::substring_t,
    result: *mut c_int,
    base: c_int,
) -> c_int {
    let mut buf = [0u8; NUMBER_BUF_LEN];
    // SAFETY: the temporary buffer is writable for its full length and `s` is a valid substring.
    if unsafe { match_strlcpy(buf.as_mut_ptr(), s, NUMBER_BUF_LEN) } >= NUMBER_BUF_LEN {
        return erange();
    }

    let mut endp = core::ptr::null_mut::<c_char>();
    // SAFETY: `buf` is NUL-terminated by `match_strlcpy`; `endp` is valid output storage.
    let value = unsafe { bindings::simple_strtol(buf.as_ptr(), &mut endp, base as c_uint) };
    if endp == buf.as_mut_ptr() {
        einval()
    } else if value < c_int::MIN as isize || value > c_int::MAX as isize {
        erange()
    } else {
        // SAFETY: the caller guarantees a writable integer output object.
        unsafe { *result = value as c_int };
        0
    }
}

/// Parse a u64 in a substring using strict `kstrtoull` semantics.
///
/// # Safety
///
/// `s` and `result` must satisfy the exported numeric-function pointer contract.
unsafe fn match_u64int_impl(s: *mut bindings::substring_t, result: *mut u64, base: c_int) -> c_int {
    let mut buf = [0u8; NUMBER_BUF_LEN];
    // SAFETY: the temporary buffer is writable for its full length and `s` is a valid substring.
    if unsafe { match_strlcpy(buf.as_mut_ptr(), s, NUMBER_BUF_LEN) } >= NUMBER_BUF_LEN {
        return erange();
    }

    let mut value = 0u64;
    // SAFETY: `buf` is NUL-terminated and `value` is writable local storage.
    let ret = unsafe { bindings::kstrtoull(buf.as_ptr(), base as c_uint, &mut value) };
    if ret == 0 {
        // SAFETY: the caller guarantees a writable u64 output object.
        unsafe { *result = value };
    }
    ret
}

/// Parse a base-autodetected integer substring.
///
/// # Safety
///
/// `s` must reference a valid substring and `result` must be writable.
#[export]
pub unsafe extern "C" fn match_int(s: *mut bindings::substring_t, result: *mut c_int) -> c_int {
    // SAFETY: identical pointer contract; this only selects upstream base zero.
    unsafe { match_number_impl(s, result, 0) }
}

/// Parse a strict unsigned decimal substring.
///
/// # Safety
///
/// `s` must reference a valid substring and `result` must be writable.
#[export]
pub unsafe extern "C" fn match_uint(s: *mut bindings::substring_t, result: *mut c_uint) -> c_int {
    let mut buf = [0u8; NUMBER_BUF_LEN];
    // SAFETY: the temporary buffer is writable for its full length and `s` is a valid substring.
    if unsafe { match_strlcpy(buf.as_mut_ptr(), s, NUMBER_BUF_LEN) } >= NUMBER_BUF_LEN {
        return erange();
    }
    // SAFETY: `buf` is NUL-terminated and `result` upholds the caller's output contract.
    unsafe { bindings::kstrtouint(buf.as_ptr(), 10, result) }
}

/// Parse a strict base-autodetected u64 substring.
///
/// # Safety
///
/// `s` must reference a valid substring and `result` must be writable.
#[export]
pub unsafe extern "C" fn match_u64(s: *mut bindings::substring_t, result: *mut u64) -> c_int {
    // SAFETY: identical pointer contract; this only selects upstream base zero.
    unsafe { match_u64int_impl(s, result, 0) }
}

/// Parse an octal integer substring using simple-parser partial-consumption semantics.
///
/// # Safety
///
/// `s` must reference a valid substring and `result` must be writable.
#[export]
pub unsafe extern "C" fn match_octal(s: *mut bindings::substring_t, result: *mut c_int) -> c_int {
    // SAFETY: identical pointer contract; this only selects upstream base eight.
    unsafe { match_number_impl(s, result, 8) }
}

/// Parse a hexadecimal integer substring using simple-parser partial-consumption semantics.
///
/// # Safety
///
/// `s` must reference a valid substring and `result` must be writable.
#[export]
pub unsafe extern "C" fn match_hex(s: *mut bindings::substring_t, result: *mut c_int) -> c_int {
    // SAFETY: identical pointer contract; this only selects upstream base sixteen.
    unsafe { match_number_impl(s, result, 16) }
}

/// Match a wildcard pattern using upstream's single-star-backtracking algorithm.
///
/// # Safety
///
/// Both pointers must reference valid NUL-terminated strings.
#[export]
pub unsafe extern "C" fn match_wildcard(
    mut pattern: *const c_char,
    mut str_: *const c_char,
) -> bool {
    let mut s = str_;
    let mut p = pattern;
    let mut star = false;

    // SAFETY: `s` starts inside a valid NUL-terminated input string.
    while unsafe { read_byte(s) } != 0 {
        // SAFETY: `p` starts inside a valid NUL-terminated pattern; backtracking never moves it
        // before the original pattern.
        match unsafe { read_byte(p) } {
            b'?' => {
                s = s.wrapping_add(1);
                p = p.wrapping_add(1);
            }
            b'*' => {
                star = true;
                str_ = s;
                p = p.wrapping_add(1);
                // SAFETY: `p` may now be the pattern terminator, which is readable.
                if unsafe { read_byte(p) } == 0 {
                    return true;
                }
                pattern = p;
            }
            byte => {
                // SAFETY: `s` is known nonzero and readable in this loop iteration.
                if unsafe { read_byte(s) } == byte {
                    s = s.wrapping_add(1);
                    p = p.wrapping_add(1);
                } else {
                    if !star {
                        return false;
                    }
                    str_ = str_.wrapping_add(1);
                    s = str_;
                    p = pattern;
                }
            }
        }
    }

    // SAFETY: the pattern cursor remains inside its NUL-terminated string.
    while unsafe { read_byte(p) } == b'*' {
        p = p.wrapping_add(1);
    }
    // SAFETY: the terminator or current pattern byte is readable.
    (unsafe { read_byte(p) }) == 0
}

/// Duplicate a substring as a NUL-terminated kmalloc allocation.
///
/// Upstream implements this exported helper by delegating to `kmemdup_nul(..., GFP_KERNEL)`.
/// Preserving that exact call is part of the ABI-visible allocation behavior (including kmalloc
/// profiling/hooking behavior); it is not a C implementation of any parser matching logic.
///
/// # Safety
///
/// `s` must reference a valid substring whose byte range is readable. The returned allocation is
/// owned by the caller and must eventually be released with `kfree`.
#[export]
pub unsafe extern "C" fn match_strdup(s: *const bindings::substring_t) -> *mut c_char {
    // SAFETY: the caller guarantees a readable substring object.
    let (from, to) = unsafe { ((*s).from, (*s).to) };
    let length = (to as usize).wrapping_sub(from as usize);
    // SAFETY: the substring range and output ownership contract are those of upstream. This is
    // the same kernel allocation service invoked by the C implementation.
    unsafe { bindings::kmemdup_nul(from, length, bindings::GFP_KERNEL) }
}

kernel::export_c_symbol!(match_token);
kernel::export_c_symbol!(match_int);
kernel::export_c_symbol!(match_uint);
kernel::export_c_symbol!(match_u64);
kernel::export_c_symbol!(match_octal);
kernel::export_c_symbol!(match_hex);
kernel::export_c_symbol!(match_wildcard);
kernel::export_c_symbol!(match_strlcpy);
kernel::export_c_symbol!(match_strdup);

struct ParserModule;

impl kernel::Module for ParserModule {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(Self)
    }
}

module! {
    type: ParserModule,
    name: "parser",
    authors: ["Linux kernel contributors", "Linux Rust migration contributors"],
    description: "Simple kernel option parser implemented in Rust",
    license: "GPL",
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(parser_rust)]
mod tests {
    use super::*;

    const UNKNOWN: c_int = 99;

    fn empty_args() -> [bindings::substring_t; MAX_OPT_ARGS] {
        core::array::from_fn(|_| bindings::substring_t {
            from: core::ptr::null_mut(),
            to: core::ptr::null_mut(),
        })
    }

    fn substring_in_storage(storage: &mut [u8; 64], text: &[u8]) -> bindings::substring_t {
        storage[..text.len()].copy_from_slice(text);
        let from = storage.as_mut_ptr();
        bindings::substring_t {
            from,
            to: from.wrapping_add(text.len()),
        }
    }

    fn parse_int(text: &[u8]) -> (c_int, c_int) {
        let mut storage = [0u8; 64];
        let mut substring = substring_in_storage(&mut storage, text);
        let mut result = 777;
        let rc = unsafe { match_int(&mut substring, &mut result) };
        (rc, result)
    }

    fn parse_octal(text: &[u8]) -> (c_int, c_int) {
        let mut storage = [0u8; 64];
        let mut substring = substring_in_storage(&mut storage, text);
        let mut result = 777;
        let rc = unsafe { match_octal(&mut substring, &mut result) };
        (rc, result)
    }

    fn parse_hex(text: &[u8]) -> (c_int, c_int) {
        let mut storage = [0u8; 64];
        let mut substring = substring_in_storage(&mut storage, text);
        let mut result = 777;
        let rc = unsafe { match_hex(&mut substring, &mut result) };
        (rc, result)
    }

    fn parse_uint(text: &[u8]) -> (c_int, c_uint) {
        let mut storage = [0u8; 64];
        let mut substring = substring_in_storage(&mut storage, text);
        let mut result = 777;
        let rc = unsafe { match_uint(&mut substring, &mut result) };
        (rc, result)
    }

    fn parse_u64(text: &[u8]) -> (c_int, u64) {
        let mut storage = [0u8; 64];
        let mut substring = substring_in_storage(&mut storage, text);
        let mut result = 777;
        let rc = unsafe { match_u64(&mut substring, &mut result) };
        (rc, result)
    }

    fn copy_substring(substring: &bindings::substring_t, buf: &mut [u8]) -> usize {
        unsafe { match_strlcpy(buf.as_mut_ptr(), substring, buf.len()) }
    }

    #[test]
    fn literal_tokens_percent_escape_and_null_args_match_upstream() {
        let table = [
            bindings::match_token {
                token: 1,
                pattern: b"plain\0".as_ptr(),
            },
            bindings::match_token {
                token: 2,
                pattern: b"pct=%%\0".as_ptr(),
            },
            bindings::match_token {
                token: UNKNOWN,
                pattern: core::ptr::null(),
            },
        ];

        let mut plain = *b"plain\0";
        assert_eq!(
            unsafe { match_token(plain.as_mut_ptr(), table.as_ptr(), core::ptr::null_mut()) },
            1
        );

        let mut percent = *b"pct=%\0";
        assert_eq!(
            unsafe { match_token(percent.as_mut_ptr(), table.as_ptr(), core::ptr::null_mut()) },
            2
        );

        let mut other = *b"other\0";
        assert_eq!(
            unsafe { match_token(other.as_mut_ptr(), table.as_ptr(), core::ptr::null_mut()) },
            UNKNOWN
        );
    }

    #[test]
    fn captures_widths_percent_escape_and_argument_limit_match_upstream() {
        let table = [
            bindings::match_token {
                token: 7,
                pattern: b"multi=%d,%u:%x\0".as_ptr(),
            },
            bindings::match_token {
                token: 8,
                pattern: b"w=%3srest\0".as_ptr(),
            },
            bindings::match_token {
                token: 9,
                pattern: b"z=%0sabc\0".as_ptr(),
            },
            bindings::match_token {
                token: 10,
                pattern: b"four=%u,%u,%u,%u\0".as_ptr(),
            },
            bindings::match_token {
                token: 11,
                pattern: b"s=%s\0".as_ptr(),
            },
            bindings::match_token {
                token: UNKNOWN,
                pattern: core::ptr::null(),
            },
        ];

        let mut input = *b"multi=-12,8:ff\0";
        let mut args = empty_args();
        assert_eq!(
            unsafe { match_token(input.as_mut_ptr(), table.as_ptr(), args.as_mut_ptr()) },
            7
        );
        let mut signed = 0;
        let mut unsigned = 0u32;
        let mut hex = 0;
        assert_eq!(unsafe { match_int(&mut args[0], &mut signed) }, 0);
        assert_eq!(signed, -12);
        assert_eq!(unsafe { match_uint(&mut args[1], &mut unsigned) }, 0);
        assert_eq!(unsigned, 8);
        assert_eq!(unsafe { match_hex(&mut args[2], &mut hex) }, 0);
        assert_eq!(hex, 0xff);

        let mut width_input = *b"w=abcrest\0";
        let mut args = empty_args();
        assert_eq!(
            unsafe { match_token(width_input.as_mut_ptr(), table.as_ptr(), args.as_mut_ptr()) },
            8
        );
        let mut capture = [0u8; 8];
        assert_eq!(copy_substring(&args[0], &mut capture), 3);
        assert_eq!(&capture[..4], b"abc\0");

        // `%0s` creates a zero-length capture. The capture itself is legal even though an
        // unbounded empty `%s` capture is not; the following literal must match the full input.
        let mut zero_width = *b"z=abc\0";
        let mut args = empty_args();
        assert_eq!(
            unsafe { match_token(zero_width.as_mut_ptr(), table.as_ptr(), args.as_mut_ptr()) },
            9
        );
        assert_eq!(args[0].from, args[0].to);

        let mut four = *b"four=1,2,3,4\0";
        let mut args = empty_args();
        assert_eq!(
            unsafe { match_token(four.as_mut_ptr(), table.as_ptr(), args.as_mut_ptr()) },
            UNKNOWN
        );

        let mut empty_string = *b"s=\0";
        let mut args = empty_args();
        assert_eq!(
            unsafe { match_token(empty_string.as_mut_ptr(), table.as_ptr(), args.as_mut_ptr()) },
            UNKNOWN
        );
    }

    #[test]
    fn match_int_preserves_simple_parser_edges_and_partial_consumption() {
        assert_eq!(parse_int(b"123"), (0, 123));
        assert_eq!(parse_int(b"-77"), (0, -77));
        assert_eq!(parse_int(b"0x10"), (0, 16));
        assert_eq!(parse_int(b"010"), (0, 8));
        assert_eq!(parse_int(b"123junk"), (0, 123));

        // These are upstream simple_strtol end-pointer semantics, not strict kstrto* semantics:
        // a bare sign or hexadecimal prefix can count as consumed input with value zero.
        assert_eq!(parse_int(b"-"), (0, 0));
        assert_eq!(parse_int(b"0x"), (0, 0));
        assert_eq!(parse_hex(b"0x"), (0, 0));

        assert_eq!(parse_int(b"+7"), (einval(), 777));
        assert_eq!(parse_int(b"junk"), (einval(), 777));
        assert_eq!(parse_int(b""), (einval(), 777));
        assert_eq!(parse_int(b"2147483647"), (0, i32::MAX));
        assert_eq!(parse_int(b"2147483648"), (erange(), 777));
        assert_eq!(parse_int(b"-2147483648"), (0, i32::MIN));
        assert_eq!(parse_int(b"-2147483649"), (erange(), 777));
        assert_eq!(parse_int(b"123456789012345678901234"), (erange(), 777));
    }

    #[test]
    fn octal_and_hex_use_simple_parser_partial_consumption() {
        assert_eq!(parse_octal(b"077"), (0, 0o77));
        assert_eq!(parse_octal(b"-077"), (0, -0o77));
        assert_eq!(parse_octal(b"077junk"), (0, 0o77));
        assert_eq!(parse_octal(b"8"), (einval(), 777));
        assert_eq!(parse_hex(b"ff"), (0, 255));
        assert_eq!(parse_hex(b"-ff"), (0, -255));
        assert_eq!(parse_hex(b"ffjunk"), (0, 255));
        assert_eq!(parse_hex(b"0x10"), (0, 16));
    }

    #[test]
    fn strict_uint_and_u64_use_kstrto_semantics() {
        assert_eq!(parse_uint(b"123"), (0, 123));
        assert_eq!(parse_uint(b"+123"), (0, 123));
        assert_eq!(parse_uint(b"123\n"), (0, 123));
        assert_eq!(parse_uint(b"123junk"), (einval(), 777));
        assert_eq!(parse_uint(b"-1"), (einval(), 777));
        assert_eq!(parse_uint(b"4294967295"), (0, u32::MAX));
        assert_eq!(parse_uint(b"4294967296"), (erange(), 777));

        assert_eq!(parse_u64(b"123"), (0, 123));
        assert_eq!(parse_u64(b"0x10"), (0, 16));
        assert_eq!(parse_u64(b"010"), (0, 8));
        assert_eq!(parse_u64(b"18446744073709551615"), (0, u64::MAX));
        assert_eq!(parse_u64(b"18446744073709551616"), (erange(), 777));
        assert_eq!(parse_u64(b"123junk"), (einval(), 777));
        assert_eq!(parse_u64(b"123\n"), (0, 123));
        assert_eq!(parse_u64(b"123456789012345678901234"), (erange(), 777));
    }

    #[test]
    fn wildcard_matching_preserves_star_backtracking_semantics() {
        fn matches(pattern: &'static [u8], text: &'static [u8]) -> bool {
            unsafe { match_wildcard(pattern.as_ptr(), text.as_ptr()) }
        }

        assert!(matches(b"\0", b"\0"));
        assert!(matches(b"*\0", b"\0"));
        assert!(matches(b"*\0", b"anything\0"));
        assert!(matches(b"abc\0", b"abc\0"));
        assert!(!matches(b"abc\0", b"abd\0"));
        assert!(matches(b"a?c\0", b"abc\0"));
        assert!(!matches(b"a?c\0", b"ac\0"));
        assert!(matches(b"a*c\0", b"ac\0"));
        assert!(matches(b"a*c\0", b"abc\0"));
        assert!(matches(b"a*c\0", b"abbc\0"));
        assert!(!matches(b"a*c\0", b"ab\0"));
        assert!(matches(b"a*x*z\0", b"aXXxYYz\0"));
        assert!(!matches(b"a*x*z\0", b"aXXxYY\0"));
        assert!(matches(b"***abc***\0", b"xxabcxx\0"));
        assert!(!matches(b"?\0", b"\0"));
    }

    #[test]
    fn strlcpy_returns_source_length_and_nul_terminates_truncation() {
        let mut storage = *b"abcdef\0";
        let substring = bindings::substring_t {
            from: storage.as_mut_ptr(),
            to: storage.as_mut_ptr().wrapping_add(6),
        };

        let mut dest = [b'X'; 8];
        assert_eq!(copy_substring(&substring, &mut dest[..4]), 6);
        assert_eq!(&dest[..4], b"abc\0");

        let mut one = [b'X'; 1];
        assert_eq!(copy_substring(&substring, &mut one), 6);
        assert_eq!(one[0], 0);

        let mut zero = [b'X'; 1];
        assert_eq!(
            unsafe { match_strlcpy(zero.as_mut_ptr(), &substring, 0) },
            6
        );
        assert_eq!(zero[0], b'X');
    }

    #[test]
    fn strdup_copies_exact_substring_and_empty_substring() {
        let mut storage = *b"abcdef\0";
        let substring = bindings::substring_t {
            from: storage.as_mut_ptr().wrapping_add(1),
            to: storage.as_mut_ptr().wrapping_add(4),
        };
        let duplicated = unsafe { match_strdup(&substring) };
        assert!(!duplicated.is_null());
        unsafe {
            assert_eq!(*duplicated, b'b');
            assert_eq!(*duplicated.wrapping_add(1), b'c');
            assert_eq!(*duplicated.wrapping_add(2), b'd');
            assert_eq!(*duplicated.wrapping_add(3), 0);
            bindings::kfree(duplicated.cast());
        }

        let empty = bindings::substring_t {
            from: storage.as_mut_ptr(),
            to: storage.as_mut_ptr(),
        };
        let duplicated_empty = unsafe { match_strdup(&empty) };
        assert!(!duplicated_empty.is_null());
        unsafe {
            assert_eq!(*duplicated_empty, 0);
            bindings::kfree(duplicated_empty.cast());
        }
    }
}
