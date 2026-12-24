// SPDX-License-Identifier: GPL-2.0 OR BSD-3-Clause
//! Transcribed from lib/tests/string_helpers_kunit.c (Linux 7.3.7).
//!
//! Validation of the migrated string_helpers implementation: exhaustive
//! flag-matrix unescape/escape validation over byte-exact tables,
//! string_get_size unit formatting, upper/lower case conversion.
//!
//! Documented adaptations:
//! - C string literals converted byte-exact to Rust byte strings
//!   (octal escapes, greedy-hex, GNU \e mechanically resolved).
//! - kunit_kzalloc/kunit_kmalloc transcribed as kzalloc + explicit
//!   kfree at scope end (established no-leak pattern).
//! - get_random_u32_below: the inplace-test random flags selection
//!   uses __get_random_u32_below directly — the upstream inline's
//!   constant-fast-path is a compile-time optimization of identical
//!   distribution semantics, and ceil here is runtime-valued anyway.
//! - sprintf-generated assertion labels are diagnostic-only; the
//!   prefix is constructed with the same byte content directly.
//! - string_upper/lower transcribed as the upstream header inlines
//!   over the migrated ctype machinery.
//! - NUL-injection and buffer-construction logic preserved exactly.

use kernel::bindings;
use kernel::prelude::*;

// ---- upstream constants (include/linux/string_helpers.h) ----
const UNESCAPE_SPACE: u32 = 1 << 0;
const UNESCAPE_OCTAL: u32 = 1 << 1;
const UNESCAPE_HEX: u32 = 1 << 2;
const UNESCAPE_SPECIAL: u32 = 1 << 3;
const UNESCAPE_ALL_MASK: u32 = 0xF; // GENMASK(3, 0)

const ESCAPE_SPACE: u32 = 1 << 0;
const ESCAPE_SPECIAL: u32 = 1 << 1;
const ESCAPE_NULL: u32 = 1 << 2;
const ESCAPE_OCTAL: u32 = 1 << 3;
const ESCAPE_NP: u32 = 1 << 4;
const ESCAPE_HEX: u32 = 1 << 5;
const ESCAPE_NA: u32 = 1 << 6;
const ESCAPE_NAP: u32 = 1 << 7;
const ESCAPE_APPEND: u32 = 1 << 8;
const ESCAPE_ANY: u32 = ESCAPE_SPACE | ESCAPE_OCTAL | ESCAPE_SPECIAL | ESCAPE_NULL;
const ESCAPE_ALL_MASK: u32 = 0x1FF; // GENMASK(8, 0)

// enum string_size_units
const STRING_UNITS_10: u32 = 0;
const STRING_UNITS_2: u32 = 1;
const STRING_UNITS_NO_SPACE: u32 = 1 << 30;
const STRING_UNITS_NO_BYTES: u32 = 1 << 31;

// ---- upstream header-inline compositions ----
unsafe fn string_unescape_inplace(buf: *mut u8, flags: u32) -> i32 {
    unsafe { bindings::string_unescape(buf, buf, 0, flags) }
}
unsafe fn string_unescape_any(src: *mut u8, dst: *mut u8, size: usize) -> i32 {
    let flags = UNESCAPE_SPACE | UNESCAPE_OCTAL | UNESCAPE_HEX | UNESCAPE_SPECIAL;
    unsafe { bindings::string_unescape(src, dst, size, flags) }
}
unsafe fn string_unescape_any_inplace(buf: *mut u8) -> i32 {
    unsafe { string_unescape_any(buf, buf, 0) }
}

// ctype machinery — upstream macros over the migrated _ctype array.
// NOTE: the binding types _ctype as [u8; 0] (upstream declares it as an
// incomplete extern array), so Rust indexing would panic on the constant
// bounds check. Upstream C has no bounds concept here — access through
// the array base address with pointer arithmetic, exactly matching C.
unsafe fn ctype_at(c: u8) -> u8 {
    unsafe {
        let base = core::ptr::addr_of!(bindings::_ctype).cast::<u8>();
        *base.add(c as usize)
    }
}
unsafe fn isupper(c: u8) -> bool {
    unsafe { (ctype_at(c) & 0x01) != 0 } // _U
}
unsafe fn islower(c: u8) -> bool {
    unsafe { (ctype_at(c) & 0x02) != 0 } // _L
}
// exact upstream __toupper/__tolower: toupper subtracts 'a'-'A' when the
// char IS lowercase; tolower subtracts 'A'-'a' when the char IS uppercase.
// In u8 arithmetic b'a'-b'A' == 32 and b'A'-b'a' == -32 (mod 256), so
// wrapping_sub reproduces the exact C int arithmetic on the ASCII range.
unsafe fn toupper(c: u8) -> u8 {
    unsafe { if islower(c) { c.wrapping_sub(b'a'.wrapping_sub(b'A')) } else { c } }
}
unsafe fn tolower(c: u8) -> u8 {
    unsafe { if isupper(c) { c.wrapping_sub(b'A'.wrapping_sub(b'a')) } else { c } }
}

// upstream static inline void string_upper/lower — exact transcription
unsafe fn string_upper(dst: *mut u8, src: *const u8) {
    unsafe {
        let mut d = dst;
        let mut s = src;
        loop {
            let c = *s;
            *d = toupper(c);
            d = d.add(1);
            if c == 0 { break; }
            s = s.add(1);
        }
    }
}
unsafe fn string_lower(dst: *mut u8, src: *const u8) {
    unsafe {
        let mut d = dst;
        let mut s = src;
        loop {
            let c = *s;
            *d = tolower(c);
            d = d.add(1);
            if c == 0 { break; }
            s = s.add(1);
        }
    }
}

struct TestString {
    input: &'static [u8],
    out: &'static [u8],
    flags: u32,
}

static STRINGS: &[TestString] = &[
    TestString { input: b"\\f\\ \\n\\r\\t\\v", out: b"\x0c\\ \x0a\x0d\x09\x0b", flags: UNESCAPE_SPACE },
    TestString { input: b"\\40\\1\\387\\0064\\05\\040\\8a\\110\\777", out: b" \x01\x0387\x064\x05 \\8aH?7", flags: UNESCAPE_OCTAL },
    TestString { input: b"\\xv\\xa\\x2c\\xD\\x6f2", out: b"\\xv\x0a,\x0do2", flags: UNESCAPE_HEX },
    TestString { input: b"\\h\\\\\\\"\\a\\e\\", out: b"\\h\\\"\x07\x1b\\", flags: UNESCAPE_SPECIAL },
];

struct TestString1 {
    out: &'static [u8],
    flags: u32,
}
struct TestString2 {
    input: &'static [u8],
    s1: &'static [TestString1],
}

static ESCAPE0: &[TestString2] = &[
    TestString2 { input: b"\x0c\\ \x0a\x0d\x09\x0b", s1:  &[TestString1 { out: b"\\f\\ \\n\\r\\t\\v", flags: ESCAPE_SPACE }, TestString1 { out: b"\\f\\134\\040\\n\\r\\t\\v", flags: ESCAPE_SPACE | ESCAPE_OCTAL }, TestString1 { out: b"\\f\\x5c\\x20\\n\\r\\t\\v", flags: ESCAPE_SPACE | ESCAPE_HEX }] },
    TestString2 { input: b"\\h\\\"\x07\x1b\\", s1:  &[TestString1 { out: b"\\\\h\\\\\\\"\\a\\e\\\\", flags: ESCAPE_SPECIAL }, TestString1 { out: b"\\\\\\150\\\\\\\"\\a\\e\\\\", flags: ESCAPE_SPECIAL | ESCAPE_OCTAL }, TestString1 { out: b"\\\\\\x68\\\\\\\"\\a\\e\\\\", flags: ESCAPE_SPECIAL | ESCAPE_HEX }] },
    TestString2 { input: b"\x1bb \\C\x07\"\x90\x0d]", s1:  &[TestString1 { out: b"\x1bb \\C\x07\"\x90\\r]", flags: ESCAPE_SPACE }, TestString1 { out: b"\\eb \\\\C\\a\\\"\x90\x0d]", flags: ESCAPE_SPECIAL }, TestString1 { out: b"\\eb \\\\C\\a\\\"\x90\\r]", flags: ESCAPE_SPACE | ESCAPE_SPECIAL }, TestString1 { out: b"\\033\\142\\040\\134\\103\\007\\042\\220\\015\\135", flags: ESCAPE_OCTAL }, TestString1 { out: b"\\033\\142\\040\\134\\103\\007\\042\\220\\r\\135", flags: ESCAPE_SPACE | ESCAPE_OCTAL }, TestString1 { out: b"\\e\\142\\040\\\\\\103\\a\\\"\\220\\015\\135", flags: ESCAPE_SPECIAL | ESCAPE_OCTAL }, TestString1 { out: b"\\e\\142\\040\\\\\\103\\a\\\"\\220\\r\\135", flags: ESCAPE_SPACE | ESCAPE_SPECIAL | ESCAPE_OCTAL }, TestString1 { out: b"\x1bb \\C\x07\"\x90\x0d]", flags: ESCAPE_NP }, TestString1 { out: b"\x1bb \\C\x07\"\x90\\r]", flags: ESCAPE_SPACE | ESCAPE_NP }, TestString1 { out: b"\\eb \\C\\a\"\x90\x0d]", flags: ESCAPE_SPECIAL | ESCAPE_NP }, TestString1 { out: b"\\eb \\C\\a\"\x90\\r]", flags: ESCAPE_SPACE | ESCAPE_SPECIAL | ESCAPE_NP }, TestString1 { out: b"\\033b \\C\\007\"\\220\\015]", flags: ESCAPE_OCTAL | ESCAPE_NP }, TestString1 { out: b"\\033b \\C\\007\"\\220\\r]", flags: ESCAPE_SPACE | ESCAPE_OCTAL | ESCAPE_NP }, TestString1 { out: b"\\eb \\C\\a\"\\220\\r]", flags: ESCAPE_SPECIAL | ESCAPE_SPACE | ESCAPE_OCTAL | ESCAPE_NP }, TestString1 { out: b"\\x1bb \\C\\x07\"\\x90\\x0d]", flags: ESCAPE_NP | ESCAPE_HEX }] },
    TestString2 { input: b"\x07 \x1bb\"\x90\xcf\x0d", s1:  &[TestString1 { out: b"\x07 \x1bb\"\\220\\317\x0d", flags: ESCAPE_OCTAL | ESCAPE_NA }, TestString1 { out: b"\x07 \x1bb\"\\x90\\xcf\x0d", flags: ESCAPE_HEX | ESCAPE_NA }, TestString1 { out: b"\x07 \x1bb\"\x90\xcf\x0d", flags: ESCAPE_NA }] },
];

static ESCAPE1: &[TestString2] = &[
    TestString2 { input: b"\x0c\\ \x0a\x0d\x09\x0b", s1:  &[TestString1 { out: b"\x0c\\134\\040\x0a\\015\\011\x0b", flags: ESCAPE_OCTAL }, TestString1 { out: b"\x0c\\x5c\\x20\x0a\\x0d\\x09\x0b", flags: ESCAPE_HEX }, TestString1 { out: b"\x0c\\134\\040\x0a\\015\\011\x0b", flags: ESCAPE_ANY | ESCAPE_APPEND }, TestString1 { out: b"\\014\\134\\040\\012\\015\\011\\013", flags: ESCAPE_OCTAL | ESCAPE_APPEND | ESCAPE_NAP }, TestString1 { out: b"\\x0c\\x5c\\x20\\x0a\\x0d\\x09\\x0b", flags: ESCAPE_HEX | ESCAPE_APPEND | ESCAPE_NAP }, TestString1 { out: b"\x0c\\134\\040\x0a\\015\\011\x0b", flags: ESCAPE_OCTAL | ESCAPE_APPEND | ESCAPE_NA }, TestString1 { out: b"\x0c\\x5c\\x20\x0a\\x0d\\x09\x0b", flags: ESCAPE_HEX | ESCAPE_APPEND | ESCAPE_NA }] },
    TestString2 { input: b"\\h\\\"\x07\xcf\x1b\\", s1:  &[TestString1 { out: b"\\134h\\134\"\x07\\317\x1b\\134", flags: ESCAPE_OCTAL }, TestString1 { out: b"\\134h\\134\"\x07\\317\x1b\\134", flags: ESCAPE_ANY | ESCAPE_APPEND }, TestString1 { out: b"\\134h\\134\"\\007\\317\\033\\134", flags: ESCAPE_OCTAL | ESCAPE_APPEND | ESCAPE_NAP }, TestString1 { out: b"\\134h\\134\"\x07\\317\x1b\\134", flags: ESCAPE_OCTAL | ESCAPE_APPEND | ESCAPE_NA }] },
    TestString2 { input: b"\x1bb \\C\x07\"\x90\x0d]", s1:  &[TestString1 { out: b"\x1b\\142\\040\\134C\x07\"\x90\\015]", flags: ESCAPE_OCTAL }] },
    TestString2 { input: b"\x07 \x1bb\"\x90\xcf\x0d", s1:  &[TestString1 { out: b"\x07 \x1bb\"\x90\xcf\x0d", flags: ESCAPE_NA }, TestString1 { out: b"\x07 \x1bb\"\x90\xcf\x0d", flags: ESCAPE_SPACE | ESCAPE_NA }, TestString1 { out: b"\x07 \x1bb\"\x90\xcf\x0d", flags: ESCAPE_SPECIAL | ESCAPE_NA }, TestString1 { out: b"\x07 \x1bb\"\x90\xcf\x0d", flags: ESCAPE_SPACE | ESCAPE_SPECIAL | ESCAPE_NA }, TestString1 { out: b"\x07 \x1bb\"\x90\\317\x0d", flags: ESCAPE_OCTAL | ESCAPE_NA }, TestString1 { out: b"\x07 \x1bb\"\x90\\317\x0d", flags: ESCAPE_SPACE | ESCAPE_OCTAL | ESCAPE_NA }, TestString1 { out: b"\x07 \x1bb\"\x90\\317\x0d", flags: ESCAPE_SPECIAL | ESCAPE_OCTAL | ESCAPE_NA }, TestString1 { out: b"\x07 \x1bb\"\x90\\317\x0d", flags: ESCAPE_ANY | ESCAPE_NA }, TestString1 { out: b"\x07 \x1bb\"\x90\\xcf\x0d", flags: ESCAPE_HEX | ESCAPE_NA }, TestString1 { out: b"\x07 \x1bb\"\x90\\xcf\x0d", flags: ESCAPE_SPACE | ESCAPE_HEX | ESCAPE_NA }, TestString1 { out: b"\x07 \x1bb\"\x90\\xcf\x0d", flags: ESCAPE_SPECIAL | ESCAPE_HEX | ESCAPE_NA }, TestString1 { out: b"\x07 \x1bb\"\x90\\xcf\x0d", flags: ESCAPE_SPACE | ESCAPE_SPECIAL | ESCAPE_HEX | ESCAPE_NA }] },
    TestString2 { input: b"\x07 \x1bb\"\x90\xcf\x0d", s1:  &[TestString1 { out: b"\x07 \x1bb\"\x90\xcf\x0d", flags: ESCAPE_NAP }, TestString1 { out: b"\x07 \x1bb\"\x90\xcf\\r", flags: ESCAPE_SPACE | ESCAPE_NAP }, TestString1 { out: b"\x07 \x1bb\"\x90\xcf\x0d", flags: ESCAPE_SPECIAL | ESCAPE_NAP }, TestString1 { out: b"\x07 \x1bb\"\x90\xcf\\r", flags: ESCAPE_SPACE | ESCAPE_SPECIAL | ESCAPE_NAP }, TestString1 { out: b"\x07 \x1bb\"\x90\\317\\015", flags: ESCAPE_OCTAL | ESCAPE_NAP }, TestString1 { out: b"\x07 \x1bb\"\x90\\317\\r", flags: ESCAPE_SPACE | ESCAPE_OCTAL | ESCAPE_NAP }, TestString1 { out: b"\x07 \x1bb\"\x90\\317\\015", flags: ESCAPE_SPECIAL | ESCAPE_OCTAL | ESCAPE_NAP }, TestString1 { out: b"\x07 \x1bb\"\x90\\317\x0d", flags: ESCAPE_ANY | ESCAPE_NAP }, TestString1 { out: b"\x07 \x1bb\"\x90\\xcf\\x0d", flags: ESCAPE_HEX | ESCAPE_NAP }, TestString1 { out: b"\x07 \x1bb\"\x90\\xcf\\r", flags: ESCAPE_SPACE | ESCAPE_HEX | ESCAPE_NAP }, TestString1 { out: b"\x07 \x1bb\"\x90\\xcf\\x0d", flags: ESCAPE_SPECIAL | ESCAPE_HEX | ESCAPE_NAP }, TestString1 { out: b"\x07 \x1bb\"\x90\\xcf\\r", flags: ESCAPE_SPACE | ESCAPE_SPECIAL | ESCAPE_HEX | ESCAPE_NAP }] },
];

static TEST_STRING_2_DICT_1: &[u8] = b"b\\ \x09\x0d\xcf";

static STRINGS_UPPER: &[(&'static [u8], &'static [u8])] = &[
    (b"abcdefgh1234567890test", b"ABCDEFGH1234567890TEST"),
    (b"abCdeFgH1234567890TesT", b"ABCDEFGH1234567890TEST"),
];

static STRINGS_LOWER: &[(&'static [u8], &'static [u8])] = &[
    (b"ABCDEFGH1234567890TEST", b"abcdefgh1234567890test"),
    (b"abCdeFgH1234567890TesT", b"abcdefgh1234567890test"),
];

// ---------------------------------------------------------------------------
// Test logic — exact transcription of the upstream check functions.

/// upstream test_string_unescape — exact transcription.
/// Concatenates the table inputs, applying per-entry flags selection,
/// then validates the single bulk unescape call output.
unsafe fn test_string_unescape(flags: u32, inplace: bool) -> u32 {
    unsafe {
        let q_real_size = 256usize;
        let inbuf = bindings::kzalloc(q_real_size, bindings::GFP_KERNEL).cast::<u8>();
        let out_test = bindings::kzalloc(q_real_size, bindings::GFP_KERNEL).cast::<u8>();
        let out_real = bindings::kzalloc(q_real_size, bindings::GFP_KERNEL).cast::<u8>();
        if inbuf.is_null() || out_test.is_null() || out_real.is_null() {
            bindings::kfree(inbuf.cast());
            bindings::kfree(out_test.cast());
            bindings::kfree(out_real.cast());
            return 1;
        }
        let mut p = 0usize;
        let mut q_test = 0usize;
        for entry in STRINGS {
            let mut s = entry.input;
            // copy input
            core::ptr::copy_nonoverlapping(s.as_ptr(), inbuf.add(p), s.len());
            p += s.len();
            // copy expected result for given flags
            if flags & entry.flags != 0 {
                s = entry.out;
            }
            core::ptr::copy_nonoverlapping(s.as_ptr(), out_test.add(q_test), s.len());
            q_test += s.len();
        }
        *inbuf.add(p) = 0;
        p += 1;

        let q_real: i32;
        if inplace {
            core::ptr::copy_nonoverlapping(inbuf, out_real, p);
            if flags == (UNESCAPE_SPACE | UNESCAPE_OCTAL | UNESCAPE_HEX | UNESCAPE_SPECIAL) {
                q_real = string_unescape_any_inplace(out_real);
            } else {
                q_real = string_unescape_inplace(out_real, flags);
            }
        } else if flags == (UNESCAPE_SPACE | UNESCAPE_OCTAL | UNESCAPE_HEX | UNESCAPE_SPECIAL) {
            q_real = string_unescape_any(inbuf, out_real, q_real_size);
        } else {
            q_real = bindings::string_unescape(inbuf, out_real, q_real_size, flags);
        }

        // compare — upstream passes p - 1 (excludes trailing NUL)
        let rlen = q_real.max(0) as usize;
        let mut fails = 0u32;
        if rlen != q_test {
            fails += 1;
        }
        let n = q_test.min(rlen);
        if core::slice::from_raw_parts(out_real, n) != core::slice::from_raw_parts(out_test, n) {
            if rlen == q_test {
                fails += 1;
            }
        }
        bindings::kfree(inbuf.cast());
        bindings::kfree(out_test.cast());
        bindings::kfree(out_real.cast());
        fails
    }
}

/// upstream test_string_find_match — exact transcription of the priority logic.
fn test_string_find_match(s2: &TestString2, flags: u32) -> Option<&'static [u8]> {
    if flags == 0 {
        return Some(s2.input);
    }
    // test cases are NULL-aware
    let mut flags = flags & !ESCAPE_NULL;
    // ESCAPE_OCTAL has a higher priority
    if flags & ESCAPE_OCTAL != 0 {
        flags &= !ESCAPE_HEX;
    }
    for s1 in s2.s1 {
        if s1.flags == flags {
            return Some(s1.out);
        }
    }
    None
}

/// upstream test_string_escape — exact transcription including NULL injection.
unsafe fn test_string_escape(s2tab: &'static [TestString2], flags: u32, esc: Option<&'static [u8]>) -> u32 {
    unsafe {
        let out_size = 512usize;
        let out_test = bindings::kzalloc(out_size, bindings::GFP_KERNEL).cast::<u8>();
        let out_real = bindings::kzalloc(out_size, bindings::GFP_KERNEL).cast::<u8>();
        let inbuf = bindings::kzalloc(256, bindings::GFP_KERNEL).cast::<u8>();
        if out_test.is_null() || out_real.is_null() || inbuf.is_null() {
            bindings::kfree(out_test.cast());
            bindings::kfree(out_real.cast());
            bindings::kfree(inbuf.cast());
            return 1;
        }
        let mut p = 0usize;
        let mut q_test = 0usize;
        for s2 in s2tab {
            // NULL injection
            if flags & ESCAPE_NULL != 0 {
                *inbuf.add(p) = 0;
                p += 1;
                // '\0' passes isascii() test
                if flags & ESCAPE_NA != 0 && !(flags & ESCAPE_APPEND != 0 && esc.is_some()) {
                    *out_test.add(q_test) = 0;
                    q_test += 1;
                } else {
                    *out_test.add(q_test) = b'\\';
                    q_test += 1;
                    *out_test.add(q_test) = b'0';
                    q_test += 1;
                }
            }

            // don't try strings that have no output
            let outm = test_string_find_match(s2, flags);
            let outv = match outm {
                Some(o) => o,
                None => continue,
            };

            core::ptr::copy_nonoverlapping(s2.input.as_ptr(), inbuf.add(p), s2.input.len());
            p += s2.input.len();
            core::ptr::copy_nonoverlapping(outv.as_ptr(), out_test.add(q_test), outv.len());
            q_test += outv.len();
        }

        let esc_ptr = match esc {
            Some(e) => e.as_ptr(),
            None => core::ptr::null(),
        };
        let q_real = bindings::string_escape_mem(inbuf, p, out_real, out_size, flags, esc_ptr);

        let mut fails = 0u32;
        let rlen = q_real.max(0) as usize;
        if rlen != q_test {
            fails += 1;
        }
        let n = q_test.min(rlen);
        if rlen == q_test && core::slice::from_raw_parts(out_real, n) != core::slice::from_raw_parts(out_test, n) {
            fails += 1;
        }

        // upstream test_string_escape_overflow: size query with NULL dst
        let q_need = bindings::string_escape_mem(inbuf, p, core::ptr::null_mut(), 0, flags, esc_ptr);
        if q_need.max(0) as usize != q_test {
            fails += 1;
        }

        bindings::kfree(out_test.cast());
        bindings::kfree(out_real.cast());
        bindings::kfree(inbuf.cast());
        fails
    }
}

/// upstream __strchrcut — removes all chars in cut from src.
unsafe fn strchrcut(dst: *mut u8, src: *const u8, cut: *const u8) {
    unsafe {
        let mut from = src;
        let mut d = dst;
        loop {
            let len = bindings::strcspn(from.cast(), cut.cast());
            core::ptr::copy_nonoverlapping(from, d, len);
            d = d.add(len);
            from = from.add(len);
            let c = *from;
            from = from.add(1);
            if c == 0 {
                break;
            }
        }
        *d = 0;
    }
}



// ---------------------------------------------------------------------------
// string_get_size validation — upstream test_get_size exact transcription.

const STRING_GET_SIZE_MAXBUF: usize = 16;

/// One size/blk_size case across the four unit-modifier combinations.
/// Returns failure count. Buffers and expected values per upstream
/// __test_string_get_size / __test_string_get_size_one.
unsafe fn test_get_size_case(size: u64, blk_size: u64, exp10: &[u8], exp2: &[u8]) -> u32 {
    unsafe {
        let mut fails = 0u32;
        // unit cases: (units modifier, cut chars) — upstream table order
        let cases: [(u32, &[u8]); 4] = [
            (0, b""),
            (STRING_UNITS_NO_SPACE, b" "),
            (STRING_UNITS_NO_SPACE | STRING_UNITS_NO_BYTES, b" B"),
            (STRING_UNITS_NO_BYTES, b"B"),
        ];
        for (units, cut) in cases {
            // build cut-adjusted expectations via strchrcut
            let mut exp10buf = [0u8; STRING_GET_SIZE_MAXBUF];
            let mut exp2buf = [0u8; STRING_GET_SIZE_MAXBUF];
            // expected strings are NUL-terminated for strchrcut — build them
            let mut e10z = [0u8; STRING_GET_SIZE_MAXBUF];
            let mut e2z = [0u8; STRING_GET_SIZE_MAXBUF];
            e10z[..exp10.len()].copy_from_slice(exp10);
            e2z[..exp2.len()].copy_from_slice(exp2);
            let mut cutz = [0u8; 4];
            cutz[..cut.len()].copy_from_slice(cut);
            strchrcut(exp10buf.as_mut_ptr(), e10z.as_ptr(), cutz.as_ptr());
            strchrcut(exp2buf.as_mut_ptr(), e2z.as_ptr(), cutz.as_ptr());

            let mut buf10 = [0u8; STRING_GET_SIZE_MAXBUF];
            let mut buf2 = [0u8; STRING_GET_SIZE_MAXBUF];
            bindings::string_get_size(
                size, blk_size,
                STRING_UNITS_10 | units,
                buf10.as_mut_ptr().cast(),
                STRING_GET_SIZE_MAXBUF as i32,
            );
            bindings::string_get_size(
                size, blk_size,
                STRING_UNITS_2 | units,
                buf2.as_mut_ptr().cast(),
                STRING_GET_SIZE_MAXBUF as i32,
            );
            // compare as NUL-terminated strings: strlen(exp)+1 bytes
            let l10 = bindings::strlen(exp10buf.as_ptr().cast()) + 1;
            let l2 = bindings::strlen(exp2buf.as_ptr().cast()) + 1;
            if buf10[..l10.min(STRING_GET_SIZE_MAXBUF)] != exp10buf[..l10.min(STRING_GET_SIZE_MAXBUF)] {
                fails += 1;
            }
            if buf2[..l2.min(STRING_GET_SIZE_MAXBUF)] != exp2buf[..l2.min(STRING_GET_SIZE_MAXBUF)] {
                fails += 1;
            }
        }
        fails
    }
}

unsafe fn test_get_size() -> u32 {
    unsafe {
        let mut fails = 0u32;
        // small values
        fails += test_get_size_case(0, 512, b"0 B", b"0 B");
        fails += test_get_size_case(1, 512, b"512 B", b"512 B");
        fails += test_get_size_case(1100, 1, b"1.10 kB", b"1.07 KiB");
        // normal values
        fails += test_get_size_case(16384, 512, b"8.39 MB", b"8.00 MiB");
        fails += test_get_size_case(500118192, 512, b"256 GB", b"238 GiB");
        fails += test_get_size_case(8192, 4096, b"33.6 MB", b"32.0 MiB");
        // weird block sizes
        fails += test_get_size_case(3000, 1900, b"5.70 MB", b"5.44 MiB");
        // huge values
        fails += test_get_size_case(u64::MAX, 4096, b"75.6 ZB", b"64.0 ZiB");
        fails += test_get_size_case(4096, u64::MAX, b"75.6 ZB", b"64.0 ZiB");
        fails
    }
}

/// upstream test_upper_lower — exact transcription.
unsafe fn test_upper_lower() -> u32 {
    unsafe {
        let mut fails = 0u32;
        for (input, expect) in STRINGS_UPPER {
            let len = input.len() + 1;
            let dst = bindings::kzalloc(len, bindings::GFP_KERNEL).cast::<u8>();
            if dst.is_null() {
                fails += 1;
                continue;
            }
            let mut srcz = [0u8; 32];
            srcz[..input.len()].copy_from_slice(input);
            string_upper(dst, srcz.as_ptr());
            let got = core::slice::from_raw_parts(dst, expect.len());
            if got != *expect {
                fails += 1;
            }
            bindings::kfree(dst.cast());
        }
        for (input, expect) in STRINGS_LOWER {
            let len = input.len() + 1;
            let dst = bindings::kzalloc(len, bindings::GFP_KERNEL).cast::<u8>();
            if dst.is_null() {
                fails += 1;
                continue;
            }
            let mut srcz = [0u8; 32];
            srcz[..input.len()].copy_from_slice(input);
            string_lower(dst, srcz.as_ptr());
            let got = core::slice::from_raw_parts(dst, expect.len());
            if got != *expect {
                fails += 1;
            }
            bindings::kfree(dst.cast());
        }
        fails
    }
}

// ---------------------------------------------------------------------------
// Suite-level drivers — upstream test_unescape / test_escape exact transcription.

unsafe fn run_unescape_matrix() -> u32 {
    unsafe {
        let mut fails = 0u32;
        for i in 0..(UNESCAPE_ALL_MASK + 1) {
            fails += test_string_unescape(i, false);
        }
        // inplace with random flags — upstream get_random_u32_below adaptation
        let rflags = bindings::__get_random_u32_below(UNESCAPE_ALL_MASK + 1);
        fails += test_string_unescape(rflags, true);
        fails
    }
}

unsafe fn run_escape_matrix() -> u32 {
    unsafe {
        let mut fails = 0u32;
        for i in 0..(ESCAPE_ALL_MASK + 1) {
            fails += test_string_escape(ESCAPE0, i, None);
        }
        for i in 0..(ESCAPE_ALL_MASK + 1) {
            fails += test_string_escape(ESCAPE1, i, Some(TEST_STRING_2_DICT_1));
        }
        fails
    }
}

// ---------------------------------------------------------------------------
// KUnit harness — established pattern.

#[kunit_tests(string_helpers_kunit_rust)]
mod tests {
    use super::*;

    #[test]
    fn test_get_size_units() {
        let fails = unsafe { test_get_size() };
        assert_eq!(fails, 0);
    }

    #[test]
    fn test_upper_lower_cases() {
        let fails = unsafe { test_upper_lower() };
        assert_eq!(fails, 0);
    }

    #[test]
    fn test_unescape_matrix() {
        let fails = unsafe { run_unescape_matrix() };
        assert_eq!(fails, 0);
    }

    #[test]
    fn test_escape_matrix() {
        let fails = unsafe { run_escape_matrix() };
        assert_eq!(fails, 0);
    }
}
