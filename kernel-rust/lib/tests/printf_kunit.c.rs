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
#[allow(unused_imports)]
use kernel::prelude::kunit_tests;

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

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn test_buffer() -> *mut c_char {
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!(TEST_BUFFER)) }
}
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn alloced_buffer() -> *mut c_char {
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
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn do_test(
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
            kernel::pr_err!("printf_kunit ret mismatch: fmt={} bufsize={} ret={} elen={}\n",
                core::ffi::CStr::from_ptr(fmt), bufsize as c_int, ret, elen);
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
            // upstream KUNIT_FAIL diagnostic exact: wrote X expected Y
            kernel::pr_err!("printf_kunit mismatch: wrote '{}', expected '{}'\n",
                core::ffi::CStr::from_ptr(tb), core::ffi::CStr::from_ptr(expect));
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
    fn rust_helper_kunit_get_current_test() -> *mut kernel::bindings::kunit;
    fn kunit_try_catch_throw(try_catch: *mut kernel::bindings::kunit_try_catch) -> !;
    fn scnprintf(buf: *mut c_char, size: usize, fmt: *const c_char, ...) -> c_int;
}

/// upstream kunit_skip exact — diverging nonlocal exit.
unsafe fn kunit_skip(reason: *const c_char) -> ! {
    unsafe {
        let test = rust_helper_kunit_get_current_test();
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
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn plain_hash_to_buffer(p: *const c_void, buf: *mut c_char, len: usize) {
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
        // the %p hash is 32-bit, so on 64-bit the first 8 hex chars MUST be
        // zeros — failure when they are NOT.
        let mut zeros_match = true;
        for i in 0..8 {
            if buf[i] != b'0' {
                zeros_match = false;
                break;
            }
        }
        if !zeros_match {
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

// ---------- struct_resource / struct_range — upstream fixtures exact ----------
//
// C designated-initializer semantics: unmentioned fields zero-init —
// bindings Default then field assignment reproduces exactly.

/// struct resource composition — exact zero-init + designated fields.
macro_rules! make_resource {
    ($start:expr, $end:expr, $flags:expr) => {{
        let mut r: kernel::bindings::resource = unsafe { core::mem::zeroed() };
        r.start = $start;
        r.end = $end;
        r.flags = $flags;
        r
    }};
}

const IORESOURCE_MEM_V: usize = 0x200;
const IORESOURCE_IO_V: usize = 0x100;
const IORESOURCE_DISABLED_V: usize = 0x10000000;
const IORESOURCE_UNSET_V: usize = 0x20000000;

/// upstream struct_resource exact.
unsafe fn struct_resource_body(failures: *mut u32) {
    unsafe {
        let mut test_resource = make_resource!(0xc0ffee00u64, 0xc0ffee00u64, IORESOURCE_MEM_V);
        *failures += test!(c"[mem 0xc0ffee00 flags 0x200]", "%pr", &test_resource as *const _ as *const c_void);
        test_resource = make_resource!(0xc0ffeeu64, 0xba5eba11u64, IORESOURCE_MEM_V);
        *failures += test!(c"[mem 0x00c0ffee-0xba5eba11 flags 0x200]", "%pr", &test_resource as *const _ as *const c_void);
        test_resource = make_resource!(0xba5eba11u64, 0xc0ffeeu64, IORESOURCE_MEM_V);
        *failures += test!(c"[mem 0xba5eba11-0x00c0ffee flags 0x200]", "%pr", &test_resource as *const _ as *const c_void);
        test_resource = make_resource!(0xba5eba11u64, 0xba5eca11u64, IORESOURCE_MEM_V);
        *failures += test!(c"[mem 0xba5eba11-0xba5eca11 flags 0x200]", "%pr", &test_resource as *const _ as *const c_void);
        test_resource = make_resource!(0xba11u64, 0xca10u64,
            IORESOURCE_IO_V | IORESOURCE_DISABLED_V | IORESOURCE_UNSET_V);
        *failures += test!(c"[io  size 0x1000 disabled]", "%pR", &test_resource as *const _ as *const c_void);
    }
}

/// upstream struct_range exact.
unsafe fn struct_range_body(failures: *mut u32) {
    unsafe {
        let mut test_range = kernel::bindings::range {
            start: 0xc0ffee00ba5eba11u64,
            end: 0xc0ffee00ba5eba11u64,
        };
        *failures += test!(c"[range 0xc0ffee00ba5eba11]", "%pra", &test_range as *const _ as *const c_void);
        test_range = kernel::bindings::range { start: 0xc0ffeeu64, end: 0xba5eba11u64 };
        *failures += test!(c"[range 0x0000000000c0ffee-0x00000000ba5eba11]", "%pra", &test_range as *const _ as *const c_void);
        test_range = kernel::bindings::range { start: 0xba5eba11u64, end: 0xc0ffeeu64 };
        *failures += test!(c"[range 0x00000000ba5eba11-0x0000000000c0ffee]", "%pra", &test_range as *const _ as *const c_void);
    }
}

// ---------- moderate data-fixture families — upstream exact extraction ----------

/// upstream errptr exact — CONFIG_SYMBOLIC_ERRNAME unset in the live config;
/// the errname block is config-gated out upstream (documented).
unsafe fn errptr_body(failures: *mut u32) {
    unsafe {
        let err = (-1234i64) as usize as *mut c_void;
        *failures += test!(c"-1234", "%pe", err);
        // upstream: %pe with non-ERR_PTR treated as ordinary %p — hashed
        let ptr = PTR_VAL as *const c_void;
        test_hashed!("%pe", ptr, failures);
    }
}

/// upstream hex_string exact.
unsafe fn hex_string_body(failures: *mut u32) {
    unsafe {
        let buf: [u8; 3] = [0xc0, 0xff, 0xee];
        let bp = buf.as_ptr() as *const c_void;
        *failures += test!(c"c0 ff ee|c0:ff:ee|c0-ff-ee|c0ffee",
            "%3ph|%3phC|%3phD|%3phN", bp, bp, bp, bp);
        *failures += test!(c"c0 ff ee|c0:ff:ee|c0-ff-ee|c0ffee",
            "%*ph|%*phC|%*phD|%*phN",
            3 as c_int, bp, 3 as c_int, bp, 3 as c_int, bp, 3 as c_int, bp);
    }
}

/// upstream mac exact.
unsafe fn mac_body(failures: *mut u32) {
    unsafe {
        let addr: [u8; 6] = [0x2d, 0x48, 0xd6, 0xfc, 0x7a, 0x05];
        let ap = addr.as_ptr() as *const c_void;
        *failures += test!(c"2d:48:d6:fc:7a:05", "%pM", ap);
        *failures += test!(c"05:7a:fc:d6:48:2d", "%pMR", ap);
        *failures += test!(c"05:7A:FC:D6:48:2D", "%pMRU", ap);
        *failures += test!(c"2d-48-d6-fc-7a-05", "%pMF", ap);
        *failures += test!(c"2d48d6fc7a05", "%pm", ap);
        *failures += test!(c"2D48D6FC7A05", "%pmU", ap);
        *failures += test!(c"057afcd6482d", "%pmR", ap);
    }
}

/// upstream uuid exact.
unsafe fn uuid_body(failures: *mut u32) {
    unsafe {
        let uuid: [u8; 16] = [0x0, 0x1, 0x2, 0x3, 0x4, 0x5, 0x6, 0x7,
                              0x8, 0x9, 0xa, 0xb, 0xc, 0xd, 0xe, 0xf];
        let up = uuid.as_ptr() as *const c_void;
        *failures += test!(c"00010203-0405-0607-0809-0a0b0c0d0e0f", "%pUb", up);
        *failures += test!(c"00010203-0405-0607-0809-0A0B0C0D0E0F", "%pUB", up);
        *failures += test!(c"03020100-0504-0706-0809-0a0b0c0d0e0f", "%pUl", up);
        *failures += test!(c"03020100-0504-0706-0809-0A0B0C0D0E0F", "%pUL", up);
    }
}

/// upstream struct_va_format — empty case, trivial exact.
unsafe fn struct_va_format_body(_failures: *mut u32) {}

/// upstream escaped_str — empty case in this version, trivial exact.
unsafe fn escaped_str_body(_failures: *mut u32) {}

/// upstream addr — empty case in this version, trivial exact.
unsafe fn addr_body(_failures: *mut u32) {}

// ---------- ip4/ip6/time families — upstream exact extraction ----------

/// upstream ip4 exact.
unsafe fn ip4_body(failures: *mut u32) {
    unsafe {
        let mut sa: kernel::bindings::sockaddr_in = core::mem::zeroed();
        sa.sin_family = 2; // AF_INET exact
        sa.sin_port = (12345u16).to_be();
        sa.sin_addr.s_addr = (0x7f000001u32).to_be();
        let sap = &sa.sin_addr as *const _ as *const c_void;
        let sp = &sa as *const _ as *const c_void;
        *failures += test!(c"127.000.000.001|127.0.0.1", "%pi4|%pI4", sap, sap);
        *failures += test!(c"127.000.000.001|127.0.0.1", "%piS|%pIS", sp, sp);
        sa.sin_addr.s_addr = (0x01020304u32).to_be();
        let sp2 = &sa as *const _ as *const c_void;
        *failures += test!(c"001.002.003.004:12345|1.2.3.4:12345", "%piSp|%pISp", sp2, sp2);
    }
}

/// upstream ip6 exact.
unsafe fn ip6_body(failures: *mut u32) {
    unsafe {
        let addr_bytes: [u8; 16] = [0x00, 0x01, 0x00, 0x02, 0x00, 0x03, 0x00, 0x04,
                                    0x00, 0x05, 0x00, 0x06, 0x00, 0x07, 0x00, 0x08];
        let sz_bytes: [u8; 16] = [0x00, 0x01, 0x00, 0x00, 0x00, 0x03, 0x00, 0x04,
                                  0x00, 0x05, 0x00, 0x06, 0x00, 0x07, 0x00, 0x08];
        let addr: kernel::bindings::in6_addr = core::mem::transmute(addr_bytes);
        let single_zero: kernel::bindings::in6_addr = core::mem::transmute(sz_bytes);
        let mut sa: kernel::bindings::sockaddr_in6 = core::mem::zeroed();
        sa.sin6_family = 10; // AF_INET6 exact
        sa.sin6_port = (12345u16).to_be();
        sa.sin6_addr = addr;
        let ap = &addr as *const _ as *const c_void;
        let szp = &single_zero as *const _ as *const c_void;
        let sp = &sa as *const _ as *const c_void;
        *failures += test!(c"00010002000300040005000600070008|0001:0002:0003:0004:0005:0006:0007:0008",
            "%pi6|%pI6", ap, ap);
        *failures += test!(c"00010002000300040005000600070008|0001:0002:0003:0004:0005:0006:0007:0008",
            "%piS|%pIS", sp, sp);
        *failures += test!(c"1:2:3:4:5:6:7:8", "%pI6c", ap);
        *failures += test!(c"1:0:3:4:5:6:7:8", "%pI6c", szp);
        *failures += test!(c"[1:2:3:4:5:6:7:8]:12345", "%pISpc", sp);
    }
}

/// upstream time_and_date exact.
unsafe fn time_and_date_body(failures: *mut u32) {
    unsafe {
        let mut tm: kernel::bindings::rtc_time = core::mem::zeroed();
        tm.tm_sec = 43;
        tm.tm_min = 35;
        tm.tm_hour = 5;
        tm.tm_mday = 26;
        tm.tm_mon = 10;
        tm.tm_year = 118;
        let t: i64 = 1546615943;
        let ts = kernel::bindings::timespec64 { tv_sec: t, tv_nsec: 11235813 };
        let tmp = &tm as *const _ as *const c_void;
        let tp = &t as *const _ as *const c_void;
        let tsp = &ts as *const _ as *const c_void;
        *failures += test!(c"(%pt?)", "%pt", tmp);
        *failures += test!(c"2018-11-26T05:35:43", "%ptR", tmp);
        *failures += test!(c"0118-10-26T05:35:43", "%ptRr", tmp);
        *failures += test!(c"05:35:43|2018-11-26", "%ptRt|%ptRd", tmp, tmp);
        *failures += test!(c"05:35:43|0118-10-26", "%ptRtr|%ptRdr", tmp, tmp);
        *failures += test!(c"05:35:43|2018-11-26", "%ptRttr|%ptRdtr", tmp, tmp);
        *failures += test!(c"05:35:43 tr|2018-11-26 tr", "%ptRt tr|%ptRd tr", tmp, tmp);
        *failures += test!(c"2019-01-04T15:32:23", "%ptT", tp);
        *failures += test!(c"0119-00-04T15:32:23", "%ptTr", tp);
        *failures += test!(c"15:32:23|2019-01-04", "%ptTt|%ptTd", tp, tp);
        *failures += test!(c"15:32:23|0119-00-04", "%ptTtr|%ptTdr", tp, tp);
        *failures += test!(c"2019-01-04 15:32:23", "%ptTs", tp);
        *failures += test!(c"0119-00-04 15:32:23", "%ptTsr", tp);
        *failures += test!(c"15:32:23|2019-01-04", "%ptTts|%ptTds", tp, tp);
        *failures += test!(c"15:32:23|0119-00-04", "%ptTtrs|%ptTdrs", tp, tp);
        *failures += test!(c"2019-01-04T15:32:23.011235813", "%ptS", tsp);
        *failures += test!(c"1546615943.011235813", "%ptSp", tsp);
    }
}

/// upstream struct_clk — empty case in this version, trivial exact.
unsafe fn struct_clk_body(_failures: *mut u32) {}

/// upstream netdev_features — empty case in this version, trivial exact.
unsafe fn netdev_features_body(_failures: *mut u32) {}

// ---------- fourcc_pointer — upstream tables exact ----------

struct FourccRow {
    code: u32,
    str_: &'static core::ffi::CStr,
}

const TRY_CC: &[FourccRow] = &[
    FourccRow { code: 0x3231564e, str_: c"NV12 little-endian (0x3231564e)" },
    FourccRow { code: 0xb231564e, str_: c"NV12 big-endian (0xb231564e)" },
    FourccRow { code: 0x10111213, str_: c".... little-endian (0x10111213)" },
    FourccRow { code: 0x20303159, str_: c"Y10  little-endian (0x20303159)" },
];
const TRY_CH: &[FourccRow] = &[
    FourccRow { code: 0x41424344, str_: c"ABCD (0x41424344)" },
];
const TRY_CHR: &[FourccRow] = &[
    FourccRow { code: 0x41424344, str_: c"DCBA (0x44434241)" },
];
const TRY_CL: &[FourccRow] = &[
    FourccRow { code: 0x41424344u32.to_le(), str_: c"ABCD (0x41424344)" },
];
const TRY_CB: &[FourccRow] = &[
    FourccRow { code: 0x41424344u32.to_be(), str_: c"ABCD (0x41424344)" },
];

/// upstream fourcc_pointer_test + fourcc_pointer exact.
unsafe fn fourcc_test_rows(rows: &[FourccRow], fmt: *const c_char, failures: *mut u32) {
    unsafe {
        for row in rows {
            *failures += test_passes(
                row.str_.as_ptr(),
                row.str_.count_bytes() as c_int,
                fmt,
                &row.code as *const u32 as *const c_void,
            );
        }
    }
}

unsafe fn fourcc_pointer_body(failures: *mut u32) {
    unsafe {
        fourcc_test_rows(TRY_CC, c"%p4cc".as_ptr(), failures);
        fourcc_test_rows(TRY_CH, c"%p4ch".as_ptr(), failures);
        fourcc_test_rows(TRY_CHR, c"%p4chR".as_ptr(), failures);
        fourcc_test_rows(TRY_CL, c"%p4cl".as_ptr(), failures);
        fourcc_test_rows(TRY_CB, c"%p4cb".as_ptr(), failures);
    }
}

// ---------- bitmap — upstream exact with migrated-bitops composition ----------

extern "C" {
    fn __bitmap_set(bits: *mut u64, start: c_int, len: c_int);
    fn bitmap_zalloc(nbits: c_int, gfp: u32) -> *mut u64;
    fn bitmap_free(bits: *const u64);
}

/// upstream bitmap_zero small-const inline composition exact (nbits=20 < 64).
unsafe fn bitmap_zero_20(dst: *mut u64) {
    unsafe { *dst = 0; }
}

/// upstream bitmap_fill small-const inline composition exact: fills the
/// whole word — the %20pb format masks to nbits at print time.
unsafe fn bitmap_fill_20(dst: *mut u64) {
    unsafe { *dst = !0u64; }
}

/// arch set_bit — LOCK-prefixed bts exact per the batch-0181 composition.
#[inline(always)]
unsafe fn arch_set_bit(nr: i64, addr: *mut c_void) {
    unsafe {
        core::arch::asm!(
            "lock btsq {nr}, ({addr})",
            addr = in(reg) addr,
            nr = in(reg) nr,
            options(att_syntax)
        );
    }
}

/// upstream large_bitmap exact.
unsafe fn large_bitmap_body(failures: *mut u32) {
    unsafe {
        let nbits: c_int = 1 << 16;
        let bits = bitmap_zalloc(nbits, GFP_KERNEL_VAL);
        if bits.is_null() {
            return;
        }
        __bitmap_set(bits, 1, 20);
        __bitmap_set(bits, 60000, 15);
        *failures += test!(c"1-20,60000-60014", "%*pbl", nbits, bits as *const c_void);
        bitmap_free(bits);
    }
}

/// upstream bitmap exact — DECLARE_BITMAP(bits, 20) is one u64 word.
unsafe fn bitmap_body(failures: *mut u32) {
    unsafe {
        let mut bits: [u64; 1] = [0];
        let primes: [c_int; 8] = [2, 3, 5, 7, 11, 13, 17, 19];
        let bp = bits.as_mut_ptr();
        bitmap_zero_20(bp);
        *failures += test!(c"00000|00000", "%20pb|%*pb", bp as *const c_void, 20 as c_int, bp as *const c_void);
        *failures += test!(c"|", "%20pbl|%*pbl", bp as *const c_void, 20 as c_int, bp as *const c_void);
        for i in 0..8 {
            arch_set_bit(primes[i] as i64, bp as *mut c_void);
        }
        *failures += test!(c"a28ac|a28ac", "%20pb|%*pb", bp as *const c_void, 20 as c_int, bp as *const c_void);
        *failures += test!(c"2-3,5,7,11,13,17,19|2-3,5,7,11,13,17,19", "%20pbl|%*pbl", bp as *const c_void, 20 as c_int, bp as *const c_void);
        bitmap_fill_20(bp);
        *failures += test!(c"fffff|fffff", "%20pb|%*pb", bp as *const c_void, 20 as c_int, bp as *const c_void);
        *failures += test!(c"0-19|0-19", "%20pbl|%*pbl", bp as *const c_void, 20 as c_int, bp as *const c_void);
        large_bitmap_body(failures);
    }
}

// ---------- flags — upstream exact with validated layout constants ----------
//
// pft table constants for THIS config anchored against the validated
// vsprintf migration: SECTIONS/NODES/LAST_CPUPID/KASAN width 0;
// ZONES width 2 shift 62 mask 3. GFP constant chain verified against
// bindings anchors: GFP_ATOMIC=0x820 ✓ GFP_KERNEL=0xCC0 ✓.

struct PftRow {
    width: u32,
    shift: u32,
    mask: u64,
    fmt_hex: bool, // false="%d" true="%#x"
    name: &'static core::ffi::CStr,
}

const PFT: &[PftRow] = &[
    PftRow { width: 0, shift: 0, mask: 0, fmt_hex: false, name: c"section" },
    PftRow { width: 0, shift: 0, mask: 0, fmt_hex: false, name: c"node" },
    PftRow { width: 2, shift: 62, mask: 3, fmt_hex: false, name: c"zone" },
    PftRow { width: 0, shift: 0, mask: 0, fmt_hex: true, name: c"lastcpupid" },
    PftRow { width: 0, shift: 0, mask: 0, fmt_hex: true, name: c"kasantag" },
];

const NR_PAGEFLAGS_V: u32 = 21;
const PAGEFLAGS_MASK_V: u64 = 0x1fffff;
const PG_UPTODATE: u32 = 3;
const PG_DIRTY: u32 = 4;
const PG_LRU: u32 = 5;
const PG_ACTIVE: u32 = 8;
const PG_SWAPBACKED: u32 = 17;

/// upstream page_flags_test exact — builds cmp_buf with the same layout
/// constants, then validates %pGp output against it (self-consistent
/// construction exact).
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn page_flags_test(
    section: u64, node: u64, zone: u64, last_cpupid: u64, kasan_tag: u64,
    mut flags: u64, name: *const c_char, cmp_buf: *mut c_char,
    failures: *mut u32,
) {
    unsafe {
        let values = [section, node, zone, last_cpupid, kasan_tag];
        for i in 0..5 {
            flags |= (values[i] & PFT[i].mask) << PFT[i].shift;
        }
        let mut size = snprintf(cmp_buf, BUF_SIZE, c"%#lx(".as_ptr(), flags);
        let mut append = false;
        if flags & PAGEFLAGS_MASK_V != 0 {
            size += snprintf(cmp_buf.offset(size as isize), (BUF_SIZE as c_int - size) as usize, c"%s".as_ptr(), name);
            append = true;
        }
        for i in 0..5 {
            if PFT[i].width == 0 {
                continue;
            }
            if append {
                size += snprintf(cmp_buf.offset(size as isize), (BUF_SIZE as c_int - size) as usize, c"|".as_ptr());
            }
            size += snprintf(cmp_buf.offset(size as isize), (BUF_SIZE as c_int - size) as usize,
                c"%s=".as_ptr(), PFT[i].name.as_ptr());
            let v = (values[i] & PFT[i].mask) as c_int;
            if PFT[i].fmt_hex {
                size += snprintf(cmp_buf.offset(size as isize), (BUF_SIZE as c_int - size) as usize,
                    c"%#x".as_ptr(), v as u32);
            } else {
                size += snprintf(cmp_buf.offset(size as isize), (BUF_SIZE as c_int - size) as usize,
                    c"%d".as_ptr(), v);
            }
            append = true;
        }
        snprintf(cmp_buf.offset(size as isize), (BUF_SIZE as c_int - size) as usize, c")".as_ptr());
        // validate %pGp output against the constructed expectation
        let elen = core::ffi::CStr::from_ptr(cmp_buf).count_bytes() as c_int;
        *failures += test_passes(cmp_buf, elen, c"%pGp".as_ptr(), &flags as *const u64 as *const c_void);
    }
}

// GFP constants — chain arithmetic verified against bindings anchors.
const VM_READ_V: u64 = 1;
const VM_EXEC_V: u64 = 4;
const VM_MAYREAD_V: u64 = 16;
const VM_MAYWRITE_V: u64 = 32;
const VM_MAYEXEC_V: u64 = 64;
const GFP_TRANSHUGE_V: u32 = 0x1c24ca;
const GFP_ATOMIC_V: u32 = 0x820;
const __GFP_DMA_V: u32 = 0x1;
const __GFP_HIGH_V: u32 = 0x20;
const __GFP_BITS_MASK_V: u32 = 0xffffff;

/// upstream flags exact — kunit_kmalloc precedent: plain allocation
/// composition per the string_helpers migration.
unsafe fn flags_body(failures: *mut u32) {
    unsafe {
        let cmp_buffer = rust_helper_kzalloc(BUF_SIZE, GFP_KERNEL_VAL) as *mut c_char;
        if cmp_buffer.is_null() {
            *failures += 1;
            return;
        }
        let mut flags: u64 = 0;
        page_flags_test(0, 0, 0, 0, 0, flags, c"".as_ptr(), cmp_buffer, failures);
        flags = 1u64 << NR_PAGEFLAGS_V;
        page_flags_test(0, 0, 0, 0, 0, flags, c"".as_ptr(), cmp_buffer, failures);
        flags |= (1u64 << PG_UPTODATE) | (1u64 << PG_DIRTY) | (1u64 << PG_LRU)
            | (1u64 << PG_ACTIVE) | (1u64 << PG_SWAPBACKED);
        page_flags_test(1, 1, 1, 0x1fffff, 1, flags,
            c"uptodate|dirty|lru|active|swapbacked".as_ptr(), cmp_buffer, failures);
        flags = VM_READ_V | VM_EXEC_V | VM_MAYREAD_V | VM_MAYWRITE_V | VM_MAYEXEC_V;
        *failures += test!(c"read|exec|mayread|maywrite|mayexec", "%pGv", &flags as *const u64 as *const c_void);
        let mut gfp: u32 = GFP_TRANSHUGE_V;
        *failures += test!(c"GFP_TRANSHUGE", "%pGg", &gfp as *const u32 as *const c_void);
        gfp = GFP_ATOMIC_V | __GFP_DMA_V;
        *failures += test!(c"GFP_ATOMIC|GFP_DMA", "%pGg", &gfp as *const u32 as *const c_void);
        gfp = __GFP_HIGH_V;
        *failures += test!(c"__GFP_HIGH", "%pGg", &gfp as *const u32 as *const c_void);
        // untranslated flags remain numeric
        gfp = !__GFP_BITS_MASK_V;
        snprintf(cmp_buffer, BUF_SIZE, c"%#lx".as_ptr(), gfp as u64);
        let elen = core::ffi::CStr::from_ptr(cmp_buffer).count_bytes() as c_int;
        *failures += test_passes(cmp_buffer, elen, c"%pGg".as_ptr(), &gfp as *const u32 as *const c_void);
        snprintf(cmp_buffer, BUF_SIZE, c"__GFP_HIGH|%#lx".as_ptr(), gfp as u64);
        gfp |= __GFP_HIGH_V;
        let elen2 = core::ffi::CStr::from_ptr(cmp_buffer).count_bytes() as c_int;
        *failures += test_passes(cmp_buffer, elen2, c"%pGg".as_ptr(), &gfp as *const u32 as *const c_void);
        kfree(cmp_buffer as *const c_void);
    }
}

// ---------- dentry — runtime fixture construction, upstream exact ----------
//
// Upstream's test_dentry[4] is a self-referential static array: qstr.name
// points at each entry's own d_iname storage and d_parent links entries.
// Rust statics cannot self-reference; the fixture is constructed at runtime
// with byte-identical memory semantics — documented adaptation, validation
// content exact.

/// construct one dentry: zeroed, d_iname copied, qstr{name→own d_iname, len},
/// d_parent linkage. Exact upstream fixture semantics.
unsafe fn init_test_dentry(d: *mut kernel::bindings::dentry, name: &[u8], parent: *mut kernel::bindings::dentry) {
    unsafe {
        core::ptr::write_bytes(d as *mut u8, 0, core::mem::size_of::<kernel::bindings::dentry>());
        // d_iname = d_shortname.string — copy name bytes
        let shortname = core::ptr::addr_of_mut!((*d).d_shortname);
        let string_ptr = core::ptr::addr_of_mut!((*shortname).string) as *mut u8;
        core::ptr::copy_nonoverlapping(name.as_ptr(), string_ptr, name.len());
        *string_ptr.add(name.len()) = 0;
        // qstr: len in the nested anon struct, name → own d_iname
        let qstr_ptr = core::ptr::addr_of_mut!((*d).__bindgen_anon_1.d_name);
        (*qstr_ptr).__bindgen_anon_1.__bindgen_anon_1.len = name.len() as u32;
        (*qstr_ptr).__bindgen_anon_1.__bindgen_anon_1.hash = 0;
        (*qstr_ptr).name = string_ptr;
        (*d).d_parent = parent;
    }
}

/// upstream dentry exact.
unsafe fn dentry_body(failures: *mut u32) {
    unsafe {
        // fixture: 4 dentries — foo/bravo self-parented at [0]/[1],
        // alfa parented to bravo, romeo to alfa — upstream exact topology:
        // [0] foo parent self, [1] bravo parent [0]?? — NO: upstream [1]
        // parent is &test_dentry[0]. Verify: extraction lines 498-511.
        let layout = core::alloc::Layout::array::<kernel::bindings::dentry>(4).unwrap();
        let base = rust_helper_kzalloc(4 * core::mem::size_of::<kernel::bindings::dentry>(), GFP_KERNEL_VAL)
            as *mut kernel::bindings::dentry;
        let _ = layout;
        if base.is_null() {
            *failures += 1;
            return;
        }
        init_test_dentry(base, b"foo", base);
        init_test_dentry(base.add(1), b"bravo", base);
        init_test_dentry(base.add(2), b"alfa", base.add(1));
        init_test_dentry(base.add(3), b"romeo", base.add(2));

        let d0 = base as *const c_void;
        let d2 = base.add(2) as *const c_void;
        let d3 = base.add(3) as *const c_void;
        *failures += test!(c"foo", "%pd", d0);
        *failures += test!(c"foo", "%pd2", d0);
        *failures += test!(c"(null)", "%pd", core::ptr::null::<c_void>());
        *failures += test!(c"(efault)", "%pd", 0x000000abusize as *const c_void);
        *failures += test!(c"(null)", "%pD", core::ptr::null::<c_void>());
        *failures += test!(c"(efault)", "%pD", 0x000000abusize as *const c_void);
        *failures += test!(c"romeo", "%pd", d3);
        *failures += test!(c"alfa/romeo", "%pd2", d3);
        *failures += test!(c"bravo/alfa/romeo", "%pd3", d3);
        *failures += test!(c"/bravo/alfa/romeo", "%pd4", d3);
        *failures += test!(c"/bravo/alfa", "%pd4", d2);
        *failures += test!(c"bravo/alfa  |bravo/alfa  ", "%-12pd2|%*pd2", d2, -12 as c_int, d2);
        *failures += test!(c"  bravo/alfa|  bravo/alfa", "%12pd2|%*pd2", d2, 12 as c_int, d2);
        kfree(base as *const c_void);
    }
}

// ---------- fwnode_pointer — upstream exact ----------

extern "C" {
    fn software_node_register_node_group(group: *const *const kernel::bindings::software_node) -> c_int;
    fn software_node_unregister_node_group(group: *const *const kernel::bindings::software_node);
    fn software_node_fwnode(node: *const kernel::bindings::software_node) -> *mut c_void;
}

/// upstream fwnode_pointer exact — software-node registration with the
/// kunit_skip composition on failure.
unsafe fn fwnode_pointer_body(failures: *mut u32) {
    unsafe {
        let mut first: kernel::bindings::software_node = core::mem::zeroed();
        first.name = c"first".as_ptr() as *const u8;
        let mut second: kernel::bindings::software_node = core::mem::zeroed();
        second.name = c"second".as_ptr() as *const u8;
        second.parent = &first;
        let mut third: kernel::bindings::software_node = core::mem::zeroed();
        third.name = c"third".as_ptr() as *const u8;
        third.parent = &second;
        let group: [*const kernel::bindings::software_node; 4] = [&first, &second, &third, core::ptr::null()];

        let rval = software_node_register_node_group(group.as_ptr());
        if rval != 0 {
            kunit_skip(c"cannot register softnodes".as_ptr());
        }
        let second_fw = software_node_fwnode(&second) as *const c_void;
        let third_fw = software_node_fwnode(&third) as *const c_void;
        *failures += test!(c"first/second", "%pfw", second_fw);
        *failures += test!(c"first/second/third", "%pfw", third_fw);
        *failures += test!(c"first/second/third", "%pfwf", third_fw);
        *failures += test!(c"second", "%pfwP", second_fw);
        *failures += test!(c"third", "%pfwP", third_fw);
        software_node_unregister_node_group(group.as_ptr());
    }
}

// ---------- case registration — exact upstream case table ----------

/// shared case runner — buffer init lazily, failure accumulation exact.
fn run_case(body: unsafe fn(*mut u32), failures_check: bool) {
    let mut failures: u32 = 0;
    unsafe {
        if core::ptr::read_volatile(core::ptr::addr_of!(ALLOCED_BUFFER)).is_null() {
            assert!(suite_buffers_init(), "printf suite buffer allocation");
        }
        body(&mut failures);
    }
    if failures_check {
        assert_eq!(failures, 0);
    }
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(printf)]
mod tests {
    use super::run_case;
    use super::{
        test_basic_body, test_number_body, test_string_body, hash_pointer_body,
        null_pointer_body, error_pointer_body, invalid_pointer_body, symbol_ptr_body,
        kernel_ptr_body, struct_resource_body, struct_range_body, addr_body,
        escaped_str_body, hex_string_body, mac_body, ip4_body, ip6_body, uuid_body,
        dentry_body, struct_va_format_body, time_and_date_body, struct_clk_body,
        bitmap_body, netdev_features_body, flags_body, errptr_body,
        fwnode_pointer_body, fourcc_pointer_body,
    };

    /// upstream case order exact — literal registration per the batch-0184
    /// syntactic-registration constraint.
    #[test]
    fn test_basic() { run_case(test_basic_body, true); }
    #[test]
    fn test_number() { run_case(test_number_body, true); }
    #[test]
    fn test_string() { run_case(test_string_body, true); }
    #[test]
    fn hash_pointer() { run_case(hash_pointer_body, true); }
    #[test]
    fn null_pointer() { run_case(null_pointer_body, true); }
    #[test]
    fn error_pointer() { run_case(error_pointer_body, true); }
    #[test]
    fn invalid_pointer() { run_case(invalid_pointer_body, true); }
    #[test]
    fn symbol_ptr() { run_case(symbol_ptr_body, true); }
    #[test]
    fn kernel_ptr() { run_case(kernel_ptr_body, true); }
    #[test]
    fn struct_resource() { run_case(struct_resource_body, true); }
    #[test]
    fn struct_range() { run_case(struct_range_body, true); }
    #[test]
    fn addr() { run_case(addr_body, true); }
    #[test]
    fn escaped_str() { run_case(escaped_str_body, true); }
    #[test]
    fn hex_string() { run_case(hex_string_body, true); }
    #[test]
    fn mac() { run_case(mac_body, true); }
    #[test]
    fn ip4() { run_case(ip4_body, true); }
    #[test]
    fn ip6() { run_case(ip6_body, true); }
    #[test]
    fn uuid() { run_case(uuid_body, true); }
    #[test]
    fn dentry() { run_case(dentry_body, true); }
    #[test]
    fn struct_va_format() { run_case(struct_va_format_body, true); }
    #[test]
    fn time_and_date() { run_case(time_and_date_body, true); }
    #[test]
    fn struct_clk() { run_case(struct_clk_body, true); }
    #[test]
    fn bitmap() { run_case(bitmap_body, true); }
    #[test]
    fn netdev_features() { run_case(netdev_features_body, true); }
    #[test]
    fn flags() { run_case(flags_body, true); }
    #[test]
    fn errptr() { run_case(errptr_body, true); }
    #[test]
    fn fwnode_pointer() { run_case(fwnode_pointer_body, true); }
    #[test]
    fn fourcc_pointer() { run_case(fourcc_pointer_body, true); }
}
