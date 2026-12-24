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
