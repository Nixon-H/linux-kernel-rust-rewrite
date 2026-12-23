// SPDX-License-Identifier: GPL-2.0
/*
 * Test cases for API provided by cmdline.c, migrated from
 * lib/tests/cmdline_kunit.c.
 *
 * Transcription adaptations (documented):
 * - KUNIT expectations transcribed as per-test failure counters; check
 *   coverage identical (message strings dropped, as in prior batches).
 * - String tables transcribed as c-string literals; first-character
 *   reads of possibly-empty strings use first().unwrap_or(0), matching
 *   C's read of the NUL terminator.
 * - sprintf transcribed through the variadic FFI export with C default
 *   argument promotions applied explicitly (u8 -> c_int).
 * - SZ_1T/SZ_4T/SZ_1P constants are absent from the u32-typed bindings;
 *   transcribed as u64 shift literals with identical values.
 * - get_option's (char**)&out cast transcribed as &mut on a *mut c_char
 *   local — bit-identical semantics.
 * - char in[] mutated in place by next_arg transcribed as fixed-size
 *   byte arrays including the NUL terminator.
 */

//! KUnit tests for cmdline parsing.

use core::ffi::CStr;
use kernel::bindings;
use kernel::ffi::{c_char, c_int, c_void};
use kernel::prelude::*;

static CMDLINE_TEST_STRINGS: &[&CStr] = &[
    c"\"\"", c"", c"=", c"\"-", c",", c"-,", c",-", c"-",
    c"+,", c"--", c",,", c"''", c"\"\",", c"\",\"", c"-\"\"", c"\"",
];

static CMDLINE_TEST_VALUES: &[c_int] = &[
    1, 1, 1, 1, 2, 3, 2, 3,
    1, 3, 2, 1, 1, 1, 3, 1,
];

static CMDLINE_TEST_RANGE_STRINGS: &[&CStr] = &[
    c"-7", c"--7", c"-1-2", c"7--9",
    c"7-", c"-7--9", c"7-9,", c"9-7",
    c"5-a", c"a-5", c"5-8", c",8-5",
    c"+,1", c"-,4", c"-3,0-1,6", c"4,-",
    c" +2", c" -9", c"0-1,-3,6", c"- 9",
];

static CMDLINE_TEST_RANGE_VALUES: &[[c_int; 16]] = &[
    [1, -7, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [4, -1, 0, 1, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [0, 7, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [0, 7, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [0, -7, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [3, 7, 8, 9, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [0, 9, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [0, 5, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [4, 5, 6, 7, 8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [4, -3, 0, 1, 6, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [1, 4, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [4, 0, 1, -3, 6, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
];

unsafe fn streq(p: *const c_char, s: &CStr) -> bool {
    unsafe {
        if p.is_null() {
            return false;
        }
        let mut i = 0usize;
        for &b in s.to_bytes() {
            if *p.add(i) as u8 != b {
                return false;
            }
            i += 1;
        }
        *p.add(i) == 0
    }
}

unsafe fn c_strlen(p: *const c_char) -> usize {
    unsafe {
        let mut n = 0usize;
        while *p.add(n) != 0 {
            n += 1;
        }
        n
    }
}

fn first_byte(s: &CStr) -> u8 {
    s.to_bytes().first().copied().unwrap_or(0)
}

#[kunit_tests(cmdline_kunit_rust)]
mod tests {
    use super::*;

    #[test]
    fn cmdline_test_noint() {
        let mut failures = 0u32;
        for str_ in CMDLINE_TEST_STRINGS {
            let rc = 0;
            // Only first and leading '-' will advance the pointer.
            let offset = if first_byte(str_) == b'-' { 1usize } else { 0 };
            unsafe {
                let in_ptr = str_.as_ptr() as *mut c_char;
                let mut out: *mut c_char = in_ptr;
                let mut dummy: c_int = 0;
                let ret = bindings::get_option(&mut out, &mut dummy);
                if ret != rc {
                    failures += 1;
                }
                if out != in_ptr.add(offset) {
                    failures += 1;
                }
            }
        }
        assert_eq!(failures, 0);
    }

    #[test]
    fn cmdline_test_lead_int() {
        let mut failures = 0u32;
        for (i, str_) in CMDLINE_TEST_STRINGS.iter().enumerate() {
            let rc = CMDLINE_TEST_VALUES[i];
            unsafe {
                let mut inbuf = [0u8; 32];
                bindings::sprintf(
                    inbuf.as_mut_ptr() as *mut c_char,
                    c"%u%s".as_ptr() as *const c_char,
                    bindings::get_random_u8() as c_int,
                    str_.as_ptr() as *const c_char,
                );
                let base = inbuf.as_mut_ptr() as *mut c_char;
                let inlen = c_strlen(base);
                // Only first '-' after the number will advance the pointer.
                let offset = inlen - str_.to_bytes().len() + if rc == 2 { 1 } else { 0 };
                let mut out: *mut c_char = base;
                let mut dummy: c_int = 0;
                let ret = bindings::get_option(&mut out, &mut dummy);
                if ret != rc {
                    failures += 1;
                }
                if out != base.add(offset) {
                    failures += 1;
                }
            }
        }
        assert_eq!(failures, 0);
    }

    #[test]
    fn cmdline_test_tail_int() {
        let mut failures = 0u32;
        for str_ in CMDLINE_TEST_STRINGS {
            // When "" or "-" the result will be valid integer.
            let rc: c_int = if str_.to_bytes() != b"" {
                if str_.to_bytes() != b"-" { 0 } else { 1 }
            } else {
                1
            };
            unsafe {
                let mut inbuf = [0u8; 32];
                bindings::sprintf(
                    inbuf.as_mut_ptr() as *mut c_char,
                    c"%s%u".as_ptr() as *const c_char,
                    str_.as_ptr() as *const c_char,
                    bindings::get_random_u8() as c_int,
                );
                let base = inbuf.as_mut_ptr() as *mut c_char;
                let inlen = c_strlen(base);
                // Only first and leading '-' not followed by integer
                // will advance the pointer.
                let offset = if rc != 0 {
                    inlen
                } else if first_byte(str_) == b'-' {
                    1
                } else {
                    0
                };
                let mut out: *mut c_char = base;
                let mut dummy: c_int = 0;
                let ret = bindings::get_option(&mut out, &mut dummy);
                if ret != rc {
                    failures += 1;
                }
                if out != base.add(offset) {
                    failures += 1;
                }
            }
        }
        assert_eq!(failures, 0);
    }

    #[test]
    fn cmdline_test_range() {
        let mut failures = 0u32;
        for (i, str_) in CMDLINE_TEST_RANGE_STRINGS.iter().enumerate() {
            let e = &CMDLINE_TEST_RANGE_VALUES[i];
            unsafe {
                let mut r = [0i32; 16];
                bindings::get_options(str_.as_ptr() as *const c_char, 16, r.as_mut_ptr());
                if r[0] != e[0] {
                    failures += 1;
                }
                for j in 1..16 {
                    if r[j] != e[j] {
                        failures += 1;
                    }
                }

                let mut r = [0i32; 16];
                bindings::get_options(str_.as_ptr() as *const c_char, 0, r.as_mut_ptr());
                if r[0] != e[0] {
                    failures += 1;
                }

                let p = bindings::memchr_inv(
                    r.as_ptr().add(1) as *const c_void,
                    0,
                    15 * core::mem::size_of::<i32>(),
                );
                if !p.is_null() {
                    failures += 1;
                }
            }
        }
        assert_eq!(failures, 0);
    }

    #[test]
    fn cmdline_test_range_overflow() {
        let cases: &[(&CStr, [c_int; 4], c_int)] = &[
            (c"1-100", [3, 1, 2, 3], 100),
            (c"1,5-100,7", [3, 1, 5, 6], 98),
            (c"1-2147483646", [3, 1, 2, 3], 2147483646),
            (c"0-2147483647", [3, 0, 1, 2], 0),
            (c"-5-2147483647", [3, -5, -4, -3], 0),
            (c"2147483647--5", [0, 2147483647, 0, 0], 0),
            (c"1,0-2147483647", [3, 1, 0, 1], 1),
        ];
        let mut failures = 0u32;
        for (in_str, e, validated) in cases {
            unsafe {
                // Two guard elements past the array handed to get_options().
                let mut r = [0i32; 6];
                bindings::get_options(in_str.as_ptr() as *const c_char, 4, r.as_mut_ptr());
                for j in 0..4 {
                    if r[j] != e[j] {
                        failures += 1;
                    }
                }
                for j in 4..6 {
                    if r[j] != 0 {
                        failures += 1;
                    }
                }
                let mut n: c_int = 0;
                bindings::get_options(in_str.as_ptr() as *const c_char, 0, &mut n);
                if n != *validated {
                    failures += 1;
                }
            }
        }
        assert_eq!(failures, 0);
    }

    #[test]
    fn cmdline_test_next_arg_quoted_value() {
        let mut failures = 0u32;
        unsafe {
            let mut inbuf = *b"foo=\"bar baz\" qux=1\0";
            let base = inbuf.as_mut_ptr() as *mut c_char;
            let mut param: *mut c_char = core::ptr::null_mut();
            let mut val: *mut c_char = core::ptr::null_mut();

            let mut next = bindings::next_arg(base, &mut param, &mut val);
            if !streq(param, c"foo") { failures += 1; }
            if val.is_null() { failures += 1; }
            if !streq(val, c"bar baz") { failures += 1; }
            if !streq(next, c"qux=1") { failures += 1; }

            next = bindings::next_arg(next, &mut param, &mut val);
            if !streq(param, c"qux") { failures += 1; }
            if val.is_null() { failures += 1; }
            if !streq(val, c"1") { failures += 1; }
            if !streq(next, c"") { failures += 1; }
        }
        assert_eq!(failures, 0);
    }

    #[test]
    fn cmdline_test_next_arg_bare_quote_regression() {
        let mut failures = 0u32;
        unsafe {
            let mut inbuf = *b"foo=bar \"\0";
            let base = inbuf.as_mut_ptr() as *mut c_char;
            let mut param: *mut c_char = core::ptr::null_mut();
            let mut val: *mut c_char = core::ptr::null_mut();

            let mut next = bindings::next_arg(base, &mut param, &mut val);
            if !streq(param, c"foo") { failures += 1; }
            if val.is_null() { failures += 1; }
            if !streq(val, c"bar") { failures += 1; }
            if !streq(next, c"\"") { failures += 1; }

            // This hits the i == 0 quoted-token case fixed by 9847f21225c4.
            next = bindings::next_arg(next, &mut param, &mut val);
            if !streq(param, c"") { failures += 1; }
            if !val.is_null() { failures += 1; }
            if !streq(next, c"") { failures += 1; }
        }
        assert_eq!(failures, 0);
    }

    #[test]
    fn cmdline_test_next_arg_mixed_tokens() {
        let mut failures = 0u32;
        unsafe {
            let mut inbuf = *b"bbb= jjj kkk=\"a=b\"\0";
            let base = inbuf.as_mut_ptr() as *mut c_char;
            let mut param: *mut c_char = core::ptr::null_mut();
            let mut val: *mut c_char = core::ptr::null_mut();

            let mut next = bindings::next_arg(base, &mut param, &mut val);
            if !streq(param, c"bbb") { failures += 1; }
            if val.is_null() { failures += 1; }
            if !streq(val, c"") { failures += 1; }
            if !streq(next, c"jjj kkk=\"a=b\"") { failures += 1; }

            next = bindings::next_arg(next, &mut param, &mut val);
            if !streq(param, c"jjj") { failures += 1; }
            if !val.is_null() { failures += 1; }
            if !streq(next, c"kkk=\"a=b\"") { failures += 1; }

            next = bindings::next_arg(next, &mut param, &mut val);
            if !streq(param, c"kkk") { failures += 1; }
            if val.is_null() { failures += 1; }
            if !streq(val, c"a=b") { failures += 1; }
            if !streq(next, c"") { failures += 1; }
        }
        assert_eq!(failures, 0);
    }

    #[test]
    fn cmdline_test_memparse() {
        const SZ_1T_: u64 = 1u64 << 40;
        const SZ_4T_: u64 = 1u64 << 42;
        const SZ_1P_: u64 = 1u64 << 50;
        let testdata: &[(&CStr, u8, u64)] = &[
            (c"0", 0, 0),
            (c"1", 0, 1),
            (c"a", b'a', 0),
            (c"k", b'k', 0),
            (c"E", b'E', 0),
            (c"0xb", 0, 11),
            (c"0xz", b'x', 0),
            (c"1234", 0, 1234),
            (c"04567", 0, 2423),
            (c"0x9876", 0, 39030),
            (c"05678", b'8', 375),
            (c"0xabcdefz", b'z', 11259375),
            (c"0cdba", b'c', 0),
            (c"4K", 0, bindings::SZ_4K as u64),
            (c"0x10k@0xaaaabbbb", b'@', bindings::SZ_16K as u64),
            (c"32M", 0, bindings::SZ_32M as u64),
            (c"067m:foo", b':', 55 * bindings::SZ_1M as u64),
            (c"2G;bar=baz", b';', bindings::SZ_2G as u64),
            (c"07gz", b'z', 7 * bindings::SZ_1G as u64),
            (c"3T+data", b'+', 3 * SZ_1T_),
            (c"04t,ro", b',', SZ_4T_),
            (c"012p", 0, 11258999068426240),
            (c"7P,sync", b',', 7 * SZ_1P_),
            (c"0x2e", 0, 46),
            (c"2E and more", b' ', 2305843009213693952),
            (c"18446744073709551615", 0, u64::MAX),
            (c"0xffffffffffffffff0", 0, u64::MAX),
            (c"1111111111111111111T", 0, u64::MAX),
            (c"222222222222222222222G", 0, u64::MAX),
            (c"3333333333333333333333M", 0, u64::MAX),
        ];
        let mut failures = 0u32;
        for (input, unrecognized, result) in testdata {
            unsafe {
                let mut retptr: *mut c_char = core::ptr::null_mut();
                let ret = bindings::memparse(input.as_ptr() as *const c_char, &mut retptr);
                if ret != *result {
                    failures += 1;
                }
                if *retptr as u8 != *unrecognized {
                    failures += 1;
                }
            }
        }
        assert_eq!(failures, 0);
    }
}

struct CmdlineKunitRust;

impl kernel::Module for CmdlineKunitRust {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(CmdlineKunitRust)
    }
}

module! {
    type: CmdlineKunitRust,
    name: "cmdline_kunit",
    authors: ["Linux kernel community"],
    description: "Test cases for API provided by cmdline.c",
    license: "GPL",
}
