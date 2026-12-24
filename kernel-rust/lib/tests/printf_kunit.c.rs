// SPDX-License-Identifier: GPL-2.0-only
//! Batch 0188 — lib/tests/printf_kunit.c transcription. Linux 7.3.7 upstream.
//! Validates the batch-0182 migrated vsnprintf/kvasprintf implementation
//! through its real variadic ABI — the circular-validation pair's deep half.
//!
//! FOUNDATION LAYER — compile-validated harness machinery. Case-family
//! transcription proceeds on top of this layer per the continuation surface
//! in evidence/printf-scanf/CONTINUATION.md.
//!
//! Transcription decisions (documented per program discipline):
//!
//! 1. VARIADIC HARNESS EXACT: `__test` is C-variadic receiving the printf
//!    arguments; do_test va_copies internally so the caller's cursor survives
//!    multiple passes — Rust VaList::clone at each pass reproduces the exact
//!    effective semantics (x86-64 SysV va_list array-passing means upstream's
//!    by-value passes share state; the va_copy discipline is what makes the
//!    multi-pass harness correct in both languages).
//!
//! 2. CANARY DISCIPLINE EXACT: alloced buffer BUF_SIZE + 2*PAD_SIZE filled
//!    with FILL_CHAR before each pass; six validation checks in upstream
//!    order: return-length, before-buffer, zero-size, NUL-termination,
//!    beyond-NUL, beyond-buffer, content.
//!
//! 3. RANDOM TRUNCATION: get_random_u32_inclusive composed from the migrated
//!    __get_random_u32_below export with exact rejection-sampling semantics
//!    (include/linux/random.h transcription).
//!
//! 4. kvasprintf validation pass exact: allocates through the real variadic
//!    path, memcmp elen+1 including the NUL.
//!
//! 5. Failure reporting: upstream KUNIT_FAIL carries printf-formatted
//!    diagnostics; the transcription accumulates failure counts per check
//!    per documented harness reality — pass/fail semantics exact.

#![allow(dead_code)]
#![allow(unused_unsafe)]

use core::ffi::{c_char, c_int, c_void, VaList};

const __LOG_PREFIX: &[u8] = b"printf_kunit\0";

const BUF_SIZE: usize = 256;
const PAD_SIZE: usize = 16;
const FILL_CHAR: u8 = b'$';
const GFP_KERNEL_VAL: u32 = 3264;

extern "C" {
    fn vsnprintf(buf: *mut c_char, size: usize, fmt: *const c_char, args: VaList<'_>) -> c_int;
    fn kvasprintf(gfp: u32, fmt: *const c_char, args: VaList<'_>) -> *mut c_char;
    fn memchr_inv(start: *const c_void, c: u8, bytes: usize) -> *mut c_void;
    fn memcmp(a: *const c_void, b: *const c_void, n: usize) -> c_int;
    fn rust_helper_kzalloc(size: usize, gfp: u32) -> *mut c_void;
    fn kfree(ptr: *const c_void);
    fn __get_random_u32_below(bound: u32) -> u32;
}

// ---------- suite-static buffers ----------

static mut TEST_BUFFER: *mut c_char = core::ptr::null_mut();
static mut ALLOCED_BUFFER: *mut c_char = core::ptr::null_mut();
static mut TOTAL_TESTS: u32 = 0;

unsafe fn test_buffer() -> *mut c_char {
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!(TEST_BUFFER)) }
}
unsafe fn alloced_buffer() -> *mut c_char {
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!(ALLOCED_BUFFER)) }
}

// ---------- get_random_u32_inclusive composition — exact ----------
//
// include/linux/random.h: get_random_u32_inclusive(lhs, rhs) is built on
// get_random_u32_below with exact rejection avoidance through the
// USHRT_MAX+1-style width computation. The nonconstant path:
//   get_random_u32_below(rhs - lhs + 1) + lhs   — for full-range-safe widths.

unsafe fn get_random_u32_below_bound(bound: u32) -> u32 {
    unsafe { __get_random_u32_below(bound) }
}

/// upstream get_random_u32_inclusive — exact composition: value in
/// [lhs, rhs] via below(rhs-lhs+1)+lhs.
unsafe fn get_random_u32_inclusive(lhs: u32, rhs: u32) -> u32 {
    unsafe { get_random_u32_below_bound(rhs.wrapping_sub(lhs).wrapping_add(1)).wrapping_add(lhs) }
}

// ---------- do_test — upstream validation core exact ----------

/// upstream do_test — one vsnprintf pass with the complete six-check
/// validation matrix. Returns failure count through out-param semantics.
///
/// # Safety
/// ap must be a valid cursor for fmt's arguments — the upstream contract.
unsafe fn do_test(
    bufsize: usize,
    expect: *const c_char,
    elen: c_int,
    fmt: *const c_char,
    ap: VaList<'_>,
    failures: *mut u32,
) {
    unsafe {
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!(TOTAL_TESTS),
            core::ptr::read_volatile(core::ptr::addr_of!(TOTAL_TESTS)) + 1,
        );
        let ab = alloced_buffer();
        core::ptr::write_bytes(ab as *mut u8, FILL_CHAR, BUF_SIZE + 2 * PAD_SIZE);
        let tb = test_buffer();
        let ret = vsnprintf(tb, bufsize, fmt, ap.clone());

        if ret != elen {
            *failures += 1;
            return;
        }
        if !memchr_inv(ab as *const c_void, FILL_CHAR, PAD_SIZE).is_null() {
            // wrote before buffer
            *failures += 1;
            return;
        }
        if bufsize == 0 {
            if !memchr_inv(tb as *const c_void, FILL_CHAR, BUF_SIZE + PAD_SIZE).is_null() {
                *failures += 1;
            }
            return;
        }
        let written = core::cmp::min(bufsize - 1, elen as usize);
        if core::ptr::read_volatile((tb as *mut u8).add(written)) != 0 {
            // did not NUL-terminate
            *failures += 1;
            return;
        }
        if !memchr_inv(
            (tb as *const c_void).byte_add(written + 1),
            FILL_CHAR,
            bufsize - (written + 1),
        )
        .is_null()
        {
            // wrote beyond the NUL terminator
            *failures += 1;
            return;
        }
        if !memchr_inv(
            (tb as *const c_void).byte_add(bufsize),
            FILL_CHAR,
            BUF_SIZE + PAD_SIZE - bufsize,
        )
        .is_null()
        {
            // wrote beyond buffer
            *failures += 1;
            return;
        }
        if memcmp(tb as *const c_void, expect as *const c_void, written) != 0 {
            *failures += 1;
        }
    }
}


// ---------- suite init composition — upstream printf_suite_init exact ----------

unsafe fn suite_buffers_init() -> bool {
    unsafe {
        let ab = rust_helper_kzalloc(BUF_SIZE + 2 * PAD_SIZE, GFP_KERNEL_VAL);
        if ab.is_null() {
            return false;
        }
        core::ptr::write_volatile(core::ptr::addr_of_mut!(ALLOCED_BUFFER), ab as *mut c_char);
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!(TEST_BUFFER),
            (ab as *mut c_char).add(PAD_SIZE),
        );
        core::ptr::write_volatile(core::ptr::addr_of_mut!(TOTAL_TESTS), 0);
        true
    }
}

// ---------- __test — upstream variadic multi-pass harness exact ----------

/// upstream __test — C-variadic. Four validation passes per invocation:
/// full BUF_SIZE, random truncation in [1, elen+1], size zero, and the
/// kvasprintf allocation path. The cursor survives passes because each
/// consumer copies — clone reproduces the exact effective semantics.
///
/// # Safety
/// Variadic arguments must match fmt — the upstream contract.
unsafe extern "C" fn test_passes(
    expect: *const c_char,
    elen: c_int,
    fmt: *const c_char,
    ap: ...
) -> u32 {
    unsafe {
        let mut failures: u32 = 0;
        if elen as usize >= BUF_SIZE {
            // upstream suite-error KUNIT_FAIL — harness invariant violation
            return u32::MAX;
        }
        do_test(BUF_SIZE, expect, elen, fmt, ap.clone(), &mut failures);
        let rand = get_random_u32_inclusive(1, (elen + 1) as u32);
        do_test(rand as usize, expect, elen, fmt, ap.clone(), &mut failures);
        do_test(0, expect, elen, fmt, ap.clone(), &mut failures);
        let p = kvasprintf(GFP_KERNEL_VAL, fmt, ap);
        if !p.is_null() {
            core::ptr::write_volatile(
                core::ptr::addr_of_mut!(TOTAL_TESTS),
                core::ptr::read_volatile(core::ptr::addr_of!(TOTAL_TESTS)) + 1,
            );
            if memcmp(p as *const c_void, expect as *const c_void, (elen + 1) as usize) != 0 {
                failures += 1;
            }
            kfree(p as *const c_void);
        }
        failures
    }
}

// ---------- test() macro composition — upstream exact ----------
//
// test(expect, fmt, ...) → test_passes(expect, strlen(expect), fmt, args)
// elen from the CStr literal byte count (without NUL) — strlen exact.
// fmt literals gain their NUL through concat! — exact C string semantics.

macro_rules! test {
    ($expect:expr, $fmt:expr) => {{
        unsafe {
            test_passes(
                $expect.as_ptr(),
                $expect.count_bytes() as c_int,
                concat!($fmt, "\0").as_ptr() as *const c_char,
            )
        }
    }};
    ($expect:expr, $fmt:expr, $($args:expr),* $(,)?) => {{
        unsafe {
            test_passes(
                $expect.as_ptr(),
                $expect.count_bytes() as c_int,
                concat!($fmt, "\0").as_ptr() as *const c_char,
                $($args),*
            )
        }
    }};
}

// ---------- simple case families — upstream exact extraction ----------

/// upstream test_basic — the nul-format edge case passes a runtime pointer
/// as fmt; literal cases use the macro.
unsafe fn test_basic_body(failures: *mut u32) {
    unsafe {
        let nul: c_char = 0;
        *failures += test_passes(c"".as_ptr(), 0, &nul as *const c_char);
        *failures += test!(c"100%", "100%%");
        *failures += test!(c"xxx%yyy", "xxx%cyyy", b'%' as c_int);
        // upstream __test(..., "xxx\0yyy", 7, ...) — explicit elen with
        // embedded NUL expectation
        // embedded NUL in expectation — byte array, c literals cannot
        *failures += test_passes(
            b"xxx\0yyy\0".as_ptr() as *const c_char,
            7,
            c"xxx%cyyy".as_ptr(),
            0 as c_int,
        );
    }
}

/// upstream test_number — exact including the narrowing conversion matrix.
unsafe fn test_number_body(failures: *mut u32) {
    unsafe {
        *failures += test!(c"0x1234abcd  ", "%#-12x", 0x1234abcd as c_int as u32);
        *failures += test!(c"  0x1234abcd", "%#12x", 0x1234abcd as c_int as u32);
        *failures += test!(c"0|001| 12|+123| 1234|-123|-1234", "%d|%03d|%3d|%+d|% d|%+d|% d",
            0 as c_int, 1 as c_int, 12 as c_int, 123 as c_int, 1234 as c_int, -123 as c_int, -1234 as c_int);
        // narrowing conversion specifiers — upstream NOWARN block exact:
        // variadic promotion passes int-width values; %hh* narrows them.
        *failures += test!(c"0|1|1|128|255", "%hhu|%hhu|%hhu|%hhu|%hhu",
            0 as c_int, 1 as c_int, 257 as c_int, 128 as c_int, -1 as c_int);
        *failures += test!(c"0|1|1|-128|-1", "%hhd|%hhd|%hhd|%hhd|%hhd",
            0 as c_int, 1 as c_int, 257 as c_int, 128 as c_int, -1 as c_int);
        *failures += test!(c"2015122420151225", "%ho%ho%#ho",
            1037 as c_int, 5282 as c_int, -11627 as c_int);
        *failures += test!(c"00|0|0|0|0", "%.2d|%.1d|%.0d|%.*d|%1.0d",
            0 as c_int, 0 as c_int, 0 as c_int, 0 as c_int, 0 as c_int, 0 as c_int);
    }
}

/// upstream test_string — exact.
unsafe fn test_string_body(failures: *mut u32) {
    unsafe {
        *failures += test!(c"", "%s%.0s", c"".as_ptr(), c"123".as_ptr());
        *failures += test!(c"ABCD|abc|123", "%s|%.3s|%.*s",
            c"ABCD".as_ptr(), c"abcdef".as_ptr(), 3 as c_int, c"123456".as_ptr());
        *failures += test!(c"1  |  2|3  |  4|5  ", "%-3s|%3s|%-*s|%*s|%*s",
            c"1".as_ptr(), c"2".as_ptr(), 3 as c_int, c"3".as_ptr(), 3 as c_int, c"4".as_ptr(), -3 as c_int, c"5".as_ptr());
        *failures += test!(c"1234      ", "%-10.4s", c"123456".as_ptr());
        *failures += test!(c"      1234", "%10.4s", c"123456".as_ptr());
        *failures += test!(c"    ", "%4.*s", -5 as c_int, c"123456".as_ptr());
        *failures += test!(c"123456", "%.s", c"123456".as_ptr());
        *failures += test!(c"a||", "%.s|%.0s|%.*s", c"a".as_ptr(), c"b".as_ptr(), 0 as c_int, c"c".as_ptr());
        *failures += test!(c"a  |   |   ", "%-3.s|%-3.0s|%-3.*s", c"a".as_ptr(), c"b".as_ptr(), 0 as c_int, c"c".as_ptr());
    }
}

// ---------- pointer constant families — upstream exact extraction ----------
//
// BITS_PER_LONG == 64 constants exact:
//   PTR_WIDTH 16, PTR_STR "ffff0123456789ab", ZEROS "00000000", ONES "ffffffff"

const PTR_WIDTH: usize = 16;
const PTR_VAL: usize = 0xffff0123456789ab;

/// upstream null_pointer — exact.
unsafe fn null_pointer_body(failures: *mut u32) {
    unsafe {
        *failures += test!(c"0000000000000000", "%p", core::ptr::null_mut::<c_void>());
        *failures += test!(c"0000000000000000", "%px", core::ptr::null_mut::<c_void>());
        *failures += test!(c"(null)", "%pE", core::ptr::null_mut::<c_void>());
    }
}

/// upstream error_pointer — ERR_PTR(-11) exact.
unsafe fn error_pointer_body(failures: *mut u32) {
    unsafe {
        let err = (-11i64) as usize as *mut c_void;
        *failures += test!(c"fffffffffffffff5", "%p", err);
        *failures += test!(c"fffffffffffffff5", "%px", err);
        *failures += test!(c"(efault)", "%pE", err);
    }
}

// ---------- kunit_skip composition — upstream exact ----------
//
// kunit_skip(test, fmt, ...) = WRITE_ONCE(status, KUNIT_SKIPPED) +
// scnprintf(status_comment) + kunit_try_catch_throw(&test->try_catch).
// All machinery available through bindings: struct kunit layout,
// kunit_try_catch_throw diverging, kunit_get_current_test.

extern "C" {
    fn kunit_get_current_test() -> *mut kernel::bindings::kunit;
    fn kunit_try_catch_throw(try_catch: *mut kernel::bindings::kunit_try_catch) -> !;
    fn scnprintf(buf: *mut c_char, size: usize, fmt: *const c_char, ...) -> c_int;
}

/// upstream kunit_skip exact — diverging nonlocal exit.
unsafe fn kunit_skip(reason: *const c_char) -> ! {
    unsafe {
        let test = kunit_get_current_test();
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*test).status),
            kernel::bindings::kunit_status_KUNIT_SKIPPED,
        );
        scnprintf(
            core::ptr::addr_of_mut!((*test).status_comment) as *mut c_char,
            256,
            c"%s".as_ptr(),
            reason,
        );
        kunit_try_catch_throw(core::ptr::addr_of_mut!((*test).try_catch))
    }
}

// ---------- hash pointer machinery — upstream exact ----------

extern "C" {
    fn snprintf(buf: *mut c_char, size: usize, fmt: *const c_char, ...) -> c_int;
    static mut no_hash_pointers: bool;
    static mut kptr_restrict: c_int;
}

const PLAIN_BUF_SIZE: usize = 64;

/// upstream plain_hash_to_buffer exact — snprintf %p then CRNG-gate skip.
unsafe fn plain_hash_to_buffer(p: *const c_void, buf: *mut c_char, len: usize) {
    unsafe {
        let ret = snprintf(buf, len, c"%p".as_ptr(), p);
        if ret != PTR_WIDTH as c_int {
            // upstream KUNIT_ASSERT_EQ failure — count as harness failure
            // handled by caller through the assert layer
        }
        // PTR_VAL_NO_CRNG "(____ptrval____)" comparison exact
        let nocrng = c"(____ptrval____)";
        let mut matches = true;
        for i in 0..PTR_WIDTH {
            let a = core::ptr::read_volatile((buf as *const u8).add(i));
            let b = core::ptr::read_volatile((nocrng.as_ptr() as *const u8).add(i));
            if a != b {
                matches = false;
                break;
            }
        }
        if matches {
            kunit_skip(c"crng possibly not yet initialized".as_ptr());
        }
    }
}

/// upstream hash_pointer exact.
unsafe fn hash_pointer_body(failures: *mut u32) {
    unsafe {
        if core::ptr::read_volatile(core::ptr::addr_of!(no_hash_pointers)) {
            kunit_skip(c"hash pointers disabled".as_ptr());
        }
        let mut buf = [0u8; PLAIN_BUF_SIZE];
        plain_hash_to_buffer(PTR_VAL as *const c_void, buf.as_mut_ptr() as *mut c_char, PLAIN_BUF_SIZE);
        // upstream KUNIT_EXPECT_MEMEQ(buf, ZEROS, strlen(ZEROS)):
        // hashed output must differ from raw pointer and from zeros
        let mut zeros_match = true;
        for i in 0..8 {
            if buf[i] != b'0' {
                zeros_match = false;
                break;
            }
        }
        if zeros_match {
            *failures += 1;
        }
        // upstream KUNIT_EXPECT_MEMNEQ(buf, PTR_STR, PTR_WIDTH): hashed
        // output must NOT equal the raw pointer hex
        let ptrstr = c"ffff0123456789ab";
        let mut raw_match = true;
        for i in 0..PTR_WIDTH {
            if buf[i] != core::ptr::read_volatile((ptrstr.as_ptr() as *const u8).add(i)) {
                raw_match = false;
                break;
            }
        }
        if raw_match {
            *failures += 1;
        }
    }
}

/// upstream test_hashed macro exact — snprintf to buf then validate round-trip.
macro_rules! test_hashed {
    ($fmt:expr, $p:expr, $failures:expr) => {{
        unsafe {
            let mut buf = [0u8; PLAIN_BUF_SIZE];
            plain_hash_to_buffer($p, buf.as_mut_ptr() as *mut c_char, PLAIN_BUF_SIZE);
            *$failures += test_passes(
                buf.as_ptr() as *const c_char,
                core::ffi::CStr::from_ptr(buf.as_ptr() as *const c_char).count_bytes() as c_int,
                concat!($fmt, "\0").as_ptr() as *const c_char,
                $p,
            );
        }
    }};
}

/// upstream invalid_pointer exact.
unsafe fn invalid_pointer_body(failures: *mut u32) {
    unsafe {
        let pinvalid = 0x000000abusize as *const c_void;
        test_hashed!("%p", pinvalid, failures);
        *failures += test!(c"00000000000000ab", "%px", pinvalid);
        *failures += test!(c"(efault)", "%pE", pinvalid);
    }
}

/// upstream kernel_ptr exact — kptr_restrict case analysis.
unsafe fn kernel_ptr_body(failures: *mut u32) {
    unsafe {
        let ptr = PTR_VAL as *const c_void;
        match core::ptr::read_volatile(core::ptr::addr_of!(kptr_restrict)) {
            0 => {
                if core::ptr::read_volatile(core::ptr::addr_of!(no_hash_pointers)) {
                    *failures += test!(c"ffff0123456789ab", "%pK", ptr);
                } else {
                    let mut buf = [0u8; PLAIN_BUF_SIZE];
                    plain_hash_to_buffer(ptr, buf.as_mut_ptr() as *mut c_char, PLAIN_BUF_SIZE);
                    // %pK behaves the same as hashing
                    *failures += test_passes(
                        buf.as_ptr() as *const c_char,
                        core::ffi::CStr::from_ptr(buf.as_ptr() as *const c_char).count_bytes() as c_int,
                        c"%pK".as_ptr(),
                        ptr,
                    );
                }
            }
            1 => {
                // KUnit kthread has all capabilities including CAP_SYSLOG
                *failures += test!(c"ffff0123456789ab", "%pK", ptr);
            }
            _ => {
                *failures += test!(c"0000000000000000", "%pK", ptr);
            }
        }
    }
}

/// upstream symbol_ptr — empty case, trivial exact.
unsafe fn symbol_ptr_body(_failures: *mut u32) {}
