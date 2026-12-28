// SPDX-License-Identifier: GPL-2.0
//! Rust implementation of Linux's `lib/test_hexdump.c` — test cases for
//! lib/hexdump.c.
//!
//! The upstream test construction, including the hand-built expected-output
//! strings, endianness-dependent table selection, overflow truncation
//! arithmetic, and randomized parameter sweep, is preserved exactly. Upstream
//! executes at module init and reports through pr_err/pr_info; this
//! transcription preserves init-time execution and additionally embeds the
//! same body as a KUnit suite.
//!
//! Documentation note: upstream `total_tests`/`failed_tests` are `__initdata`
//! and the tables `__initconst` — memory-reclamation annotations with no
//! behavioral content; the transcription uses ordinary statics/locals.

use kernel::bindings;
use kernel::ffi::c_int;
use kernel::prelude::*;
use core::sync::atomic::{AtomicU32, Ordering};

module! {
    type: TestHexdump,
    name: "test_hexdump",
    authors: ["Andy Shevchenko <andriy.shevchenko@linux.intel.com>"],
    description: "Test cases for lib/hexdump.c module",
    license: "Dual BSD/GPL",
}

unsafe extern "C" {
    fn hex_dump_to_buffer(
        buf: *const u8,
        len: usize,
        rowsize: c_int,
        groupsize: c_int,
        linebuf: *mut u8,
        linebuflen: usize,
        ascii: bool,
    ) -> c_int;
}

const DATA_B: [u8; 32] = [
    0xbe, 0x32, 0xdb, 0x7b, 0x0a, 0x18, 0x93, 0xb2, // 00 - 07
    0x70, 0xba, 0xc4, 0x24, 0x7d, 0x83, 0x34, 0x9b, // 08 - 0f
    0xa6, 0x9c, 0x31, 0xad, 0x9c, 0x0f, 0xac, 0xe9, // 10 - 17
    0x4c, 0xd1, 0x19, 0x99, 0x43, 0xb1, 0xaf, 0x0c, // 18 - 1f
];

const DATA_A: &[u8; 32] = b".2.{....p..$}.4...1.....L...C...";

// Expected hex-fragment tables — upstream C string arrays transcribed as byte
// strings; every fragment's strlen equals its byte-slice length.
const TEST_DATA_1: [&[u8]; 32] = [
    b"be", b"32", b"db", b"7b", b"0a", b"18", b"93", b"b2",
    b"70", b"ba", b"c4", b"24", b"7d", b"83", b"34", b"9b",
    b"a6", b"9c", b"31", b"ad", b"9c", b"0f", b"ac", b"e9",
    b"4c", b"d1", b"19", b"99", b"43", b"b1", b"af", b"0c",
];

const TEST_DATA_2_LE: [&[u8]; 16] = [
    b"32be", b"7bdb", b"180a", b"b293",
    b"ba70", b"24c4", b"837d", b"9b34",
    b"9ca6", b"ad31", b"0f9c", b"e9ac",
    b"d14c", b"9919", b"b143", b"0caf",
];

const TEST_DATA_2_BE: [&[u8]; 16] = [
    b"be32", b"db7b", b"0a18", b"93b2",
    b"70ba", b"c424", b"7d83", b"349b",
    b"a69c", b"31ad", b"9c0f", b"ace9",
    b"4cd1", b"1999", b"43b1", b"af0c",
];

const TEST_DATA_4_LE: [&[u8]; 8] = [
    b"7bdb32be", b"b293180a", b"24c4ba70", b"9b34837d",
    b"ad319ca6", b"e9ac0f9c", b"9919d14c", b"0cafb143",
];

const TEST_DATA_4_BE: [&[u8]; 8] = [
    b"be32db7b", b"0a1893b2", b"70bac424", b"7d83349b",
    b"a69c31ad", b"9c0face9", b"4cd11999", b"43b1af0c",
];

const TEST_DATA_8_LE: [&[u8]; 4] = [
    b"b293180a7bdb32be", b"9b34837d24c4ba70",
    b"e9ac0f9cad319ca6", b"0cafb1439919d14c",
];

const TEST_DATA_8_BE: [&[u8]; 4] = [
    b"be32db7b0a1893b2", b"70bac4247d83349b",
    b"a69c31ad9c0face9", b"4cd1199943b1af0c",
];

const FILL_CHAR: u8 = b'#';
const TEST_HEXDUMP_BUF_SIZE: usize = 32 * 3 + 2 + 32 + 1;

/// x86-64 is little-endian — `IS_ENABLED(CONFIG_CPU_BIG_ENDIAN)` is false.
/// The cfg-split preserves the upstream conditional structure.
#[cfg(CONFIG_CPU_BIG_ENDIAN = "y")]
const IS_BE: bool = true;
#[cfg(not(CONFIG_CPU_BIG_ENDIAN = "y"))]
const IS_BE: bool = false;

fn is_power_of_2(v: c_int) -> bool {
    v > 0 && (v & (v - 1)) == 0
}

/// `get_random_u32_below` — upstream static inline; the constant-input fast
/// path is compile-time-only, so the runtime entry is identical.
unsafe fn get_random_u32_below(ceil: u32) -> u32 {
    unsafe { bindings::__get_random_u32_below(ceil) }
}

/// `get_random_u32_inclusive` — upstream static inline transcription.
unsafe fn get_random_u32_inclusive(floor: u32, ceil: u32) -> u32 {
    floor.wrapping_add(unsafe { get_random_u32_below(ceil.wrapping_sub(floor).wrapping_add(1)) })
}

/// Build the expected output string, transcribing upstream
/// test_hexdump_prepare_test() exactly.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn test_hexdump_prepare_test(
    len: usize,
    rowsize: c_int,
    groupsize: c_int,
    test: *mut u8,
    _testlen: usize,
    ascii: bool,
) {
    unsafe {
        let mut l = len;
        let mut gs = groupsize;
        let mut rs = rowsize;

        if rs != 16 && rs != 32 {
            rs = 16;
        }

        if l > rs as usize {
            l = rs as usize;
        }

        if !is_power_of_2(gs) || gs > 8 || (len % gs as usize != 0) {
            gs = 1;
        }

        let result: &[&[u8]] = if gs == 8 {
            if IS_BE { &TEST_DATA_8_BE } else { &TEST_DATA_8_LE }
        } else if gs == 4 {
            if IS_BE { &TEST_DATA_4_BE } else { &TEST_DATA_4_LE }
        } else if gs == 2 {
            if IS_BE { &TEST_DATA_2_BE } else { &TEST_DATA_2_LE }
        } else {
            &TEST_DATA_1
        };

        // hex dump
        let mut p = test;
        let mut i: usize = 0;
        let count = l / gs as usize;
        while i < count {
            let q = result[i];
            let amount = q.len();

            core::ptr::copy_nonoverlapping(q.as_ptr(), p, amount);
            p = p.add(amount);

            *p = b' ';
            p = p.add(1);
            i += 1;
        }
        if i > 0 {
            p = p.sub(1);
        }

        // ASCII part
        if ascii {
            loop {
                *p = b' ';
                p = p.add(1);
                // while (p < test + rs * 2 + rs / gs + 1)
                let limit = test.add((rs * 2) as usize + (rs / gs) as usize + 1);
                if p >= limit {
                    break;
                }
            }

            core::ptr::copy_nonoverlapping(DATA_A.as_ptr(), p, l);
            p = p.add(l);
        }

        *p = 0;
    }
}

// Single-threaded-context counters as relaxed atomics — behaviorally
// identical adaptation; see test_ida_rust.rs note.
static TOTAL_TESTS: AtomicU32 = AtomicU32::new(0);
static FAILED_TESTS: AtomicU32 = AtomicU32::new(0);

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn test_hexdump(len: usize, rowsize: c_int, groupsize: c_int, ascii: bool) {
    unsafe {
        TOTAL_TESTS.fetch_add(1, Ordering::Relaxed);

        let mut real = [FILL_CHAR; TEST_HEXDUMP_BUF_SIZE];
        hex_dump_to_buffer(
            DATA_B.as_ptr(),
            len,
            rowsize,
            groupsize,
            real.as_mut_ptr(),
            real.len(),
            ascii,
        );

        let mut test = [FILL_CHAR; TEST_HEXDUMP_BUF_SIZE];
        test_hexdump_prepare_test(len, rowsize, groupsize, test.as_mut_ptr(), test.len(), ascii);

        if test != real {
            pr_err!("Len: {} row: {} group: {}\n", len, rowsize, groupsize);
            pr_err!("Result/expect mismatch\n");
            FAILED_TESTS.fetch_add(1, Ordering::Relaxed);
        }
    }
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn test_hexdump_set(rowsize: c_int, ascii: bool) {
    unsafe {
        let d = core::cmp::min(core::mem::size_of_val(&DATA_B), rowsize as usize);
        let len = get_random_u32_inclusive(1, d as u32) as usize;

        test_hexdump(len, rowsize, 4, ascii);
        test_hexdump(len, rowsize, 2, ascii);
        test_hexdump(len, rowsize, 8, ascii);
        test_hexdump(len, rowsize, 1, ascii);
    }
}

fn rounddown(v: usize, multiple: usize) -> usize {
    v - (v % multiple)
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn test_hexdump_overflow(
    buflen: usize,
    len: usize,
    rowsize: c_int,
    groupsize: c_int,
    ascii: bool,
) {
    unsafe {
        TOTAL_TESTS.fetch_add(1, Ordering::Relaxed);

        let mut test = [FILL_CHAR; TEST_HEXDUMP_BUF_SIZE];
        let mut buf = [FILL_CHAR; TEST_HEXDUMP_BUF_SIZE];
        let rs = rowsize;
        let gs = groupsize;

        let r = hex_dump_to_buffer(
            DATA_B.as_ptr(),
            len,
            rs,
            gs,
            buf.as_mut_ptr(),
            buflen,
            ascii,
        );

        // Caller must provide the data length multiple of groupsize. The
        // calculations below are made with that assumption in mind.
        let ae: c_int = rs * 2 + rs / gs + 1 + len as c_int;
        let he: c_int = (gs * 2 + 1) * len as c_int / gs - 1;

        let e: c_int = if ascii { ae } else { he };

        let f = core::cmp::min(e + 1, buflen as c_int) as usize;
        if buflen != 0 {
            test_hexdump_prepare_test(len, rs, gs, test.as_mut_ptr(), test.len(), ascii);
            test[f - 1] = 0;
        }
        // memset(test + f, FILL_CHAR, sizeof(test) - f)
        let mut k = f;
        while k < test.len() {
            test[k] = FILL_CHAR;
            k += 1;
        }

        let cmp_eq = test[..] == buf[..];
        let a = r == e && cmp_eq;

        buf[buf.len() - 1] = 0;

        if !a {
            // upstream reports strnlen(buf) — reproduced as byte count to NUL.
            let slen = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
            pr_err!("Len: {} buflen: {} strlen: {}\n", len, buflen, slen);
            pr_err!("Result/expect mismatch r={} e={}\n", r, e);
            FAILED_TESTS.fetch_add(1, Ordering::Relaxed);
        }
    }
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn test_hexdump_overflow_set(buflen: usize, ascii: bool) {
    unsafe {
        let mut i: u32 = 0;
        let rs = get_random_u32_inclusive(1, 2) * 16;

        loop {
            let gs = 1u32 << i;
            let len = get_random_u32_below(rs) as usize + gs as usize;

            test_hexdump_overflow(buflen, rounddown(len, gs as usize), rs as c_int, gs as c_int, ascii);
            i += 1;
            if i > 3 {
                break;
            }
        }
    }
}

/// Run the complete upstream randomized sweep. Returns (total, failed).
unsafe fn run_test_hexdump() -> (u32, u32) {
    unsafe {
        TOTAL_TESTS.store(0, Ordering::Relaxed);
        FAILED_TESTS.store(0, Ordering::Relaxed);

        let mut rowsize = get_random_u32_inclusive(1, 2) * 16;
        for _ in 0..16 {
            test_hexdump_set(rowsize as c_int, false);
        }

        rowsize = get_random_u32_inclusive(1, 2) * 16;
        for _ in 0..16 {
            test_hexdump_set(rowsize as c_int, true);
        }

        for i in 0..=TEST_HEXDUMP_BUF_SIZE {
            test_hexdump_overflow_set(i, false);
        }

        for i in 0..=TEST_HEXDUMP_BUF_SIZE {
            test_hexdump_overflow_set(i, true);
        }

        let total = TOTAL_TESTS.load(Ordering::Relaxed);
        let failed = FAILED_TESTS.load(Ordering::Relaxed);
        if failed == 0 {
            pr_info!("all {} tests passed\n", total);
        } else {
            pr_err!("failed {} out of {} tests\n", failed, total);
        }

        (total, failed)
    }
}

struct TestHexdump;

impl kernel::Module for TestHexdump {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        let (_total, failed) = unsafe { run_test_hexdump() };
        if failed != 0 {
            return Err(kernel::error::Error::from_errno(-(bindings::EINVAL as c_int)));
        }
        Ok(TestHexdump)
    }
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(test_hexdump_rust)]
mod tests {
    use super::*;

    /// The upstream hexdump verification sweep must report zero failures.
    #[test]
    fn upstream_hexdump_sweep_passes() {
        let (_total, failed) = unsafe { run_test_hexdump() };
        assert_eq!(failed, 0);
    }
}
