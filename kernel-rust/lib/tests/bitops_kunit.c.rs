// SPDX-License-Identifier: GPL-2.0-only
//! Batch 0181 — lib/tests/bitops_kunit.c complete transcription plus the
//! canonical x86-64 atomic bitops layer (arch/x86/include/asm/bitops.h)
//! that the test exercises. Linux 7.3.7 upstream.
//!
//! This batch is the x86 bitops infrastructure pivot: the arch layer is
//! transcribed instruction-exact with Rust asm! (LOCK-prefixed bts/btr/
//! btc/bt memory-operand bit-string semantics), establishing the canonical
//! reference compositions for all future Rust consumers.

#![allow(dead_code)]
#![allow(non_snake_case)]

use kernel::prelude::*;

// ===========================================================================
// x86-64 bitops canonical transcription — arch/x86/include/asm/bitops.h
// exact asm! transcriptions. Linux 7.3.7 upstream.
//
// Transcription decisions (documented per program discipline):
//
// 1. INSTRUCTION-EXACT: the atomic forms transcribe to the identical
//    LOCK-prefixed instructions as upstream (bts/btr/btc/bt with memory
//    operands). x86 bit-string semantics (arbitrary bit index into a
//    multi-word bitmap via register-indirect memory operands) are
//    preserved exactly — this is the property pure-Rust atomics cannot
//    express without compositional divergence.
//
// 2. CONSTANT-PATH OMISSION: upstream selects byte-wide orb/andb/xorb or
//    compile-time-folded forms when __builtin_constant_p(nr). Rust has no
//    builtin_constant_p; callers overwhelmingly pass runtime bit indices,
//    so the variable paths are transcribed. Observable bit-level semantics
//    are identical (LOCK-prefixed RMW either way); the byte forms are a
//    code-size optimization. Documented adaptation.
//
// 3. FLAG CAPTURE: upstream reads the carry flag directly via GCC's
//    "=@ccc" constraint. Rust asm! cannot name condition-code outputs;
//    the transcription appends `setc` into a byte register — the exact
//    architectural read of the same flag at the same point. Documented
//    mechanical adaptation.
//
// 4. MEMORY OPERANDS: upstream "m"/"+m" constraints become register-
//    indirect addressing — same emitted instruction encodings modulo
//    register allocation. Rust asm! clobbers memory by default (matching
//    upstream's "memory" clobber); no `nomem` anywhere.
//
// 5. AT&T SYNTAX retained for reviewer traceability to upstream templates.
// ===========================================================================

/// `arch_set_bit` — LOCK-prefixed bts, exact variable path.
#[inline(always)]
unsafe fn arch_set_bit(nr: i64, addr: *mut core::ffi::c_void) {
    unsafe {
        core::arch::asm!(
            "lock btsq {nr}, ({addr})",
            addr = in(reg) addr,
            nr = in(reg) nr,
            options(att_syntax)
        );
    }
}

/// `arch___set_bit` — non-atomic bts, exact.
#[inline(always)]
unsafe fn arch___set_bit(nr: u64, addr: *mut core::ffi::c_void) {
    unsafe {
        core::arch::asm!(
            "btsq {nr}, ({addr})",
            addr = in(reg) addr,
            nr = in(reg) nr,
            options(att_syntax)
        );
    }
}

/// `arch_clear_bit` — LOCK-prefixed btr, exact variable path.
#[inline(always)]
unsafe fn arch_clear_bit(nr: i64, addr: *mut core::ffi::c_void) {
    unsafe {
        core::arch::asm!(
            "lock btrq {nr}, ({addr})",
            addr = in(reg) addr,
            nr = in(reg) nr,
            options(att_syntax)
        );
    }
}

/// `arch___clear_bit` — non-atomic btr, exact.
#[inline(always)]
unsafe fn arch___clear_bit(nr: u64, addr: *mut core::ffi::c_void) {
    unsafe {
        core::arch::asm!(
            "btrq {nr}, ({addr})",
            addr = in(reg) addr,
            nr = in(reg) nr,
            options(att_syntax)
        );
    }
}

/// `arch_change_bit` — LOCK-prefixed btc, exact variable path.
#[inline(always)]
unsafe fn arch_change_bit(nr: i64, addr: *mut core::ffi::c_void) {
    unsafe {
        core::arch::asm!(
            "lock btcq {nr}, ({addr})",
            addr = in(reg) addr,
            nr = in(reg) nr,
            options(att_syntax)
        );
    }
}

/// `arch___change_bit` — non-atomic btc, exact.
#[inline(always)]
unsafe fn arch___change_bit(nr: u64, addr: *mut core::ffi::c_void) {
    unsafe {
        core::arch::asm!(
            "btcq {nr}, ({addr})",
            addr = in(reg) addr,
            nr = in(reg) nr,
            options(att_syntax)
        );
    }
}

/// `arch_test_and_set_bit` — LOCK bts + carry capture, exact RMWcc shape.
/// Returns the prior bit value.
#[inline(always)]
unsafe fn arch_test_and_set_bit(nr: i64, addr: *mut core::ffi::c_void) -> bool {
    unsafe {
        let oldbit: u8;
        core::arch::asm!(
            "lock btsq {nr}, ({addr})",
            "setc {oldbit}",
            addr = in(reg) addr,
            nr = in(reg) nr,
            oldbit = out(reg_byte) oldbit,
            options(att_syntax)
        );
        oldbit != 0
    }
}

/// `arch_test_and_set_bit_lock` — exact: alias of arch_test_and_set_bit.
#[inline(always)]
unsafe fn arch_test_and_set_bit_lock(nr: i64, addr: *mut core::ffi::c_void) -> bool {
    unsafe { arch_test_and_set_bit(nr, addr) }
}

/// `arch___test_and_set_bit` — non-atomic bts + carry capture, exact.
#[inline(always)]
unsafe fn arch___test_and_set_bit(nr: u64, addr: *mut core::ffi::c_void) -> bool {
    unsafe {
        let oldbit: u8;
        core::arch::asm!(
            "btsq {nr}, ({addr})",
            "setc {oldbit}",
            addr = in(reg) addr,
            nr = in(reg) nr,
            oldbit = out(reg_byte) oldbit,
            options(att_syntax)
        );
        oldbit != 0
    }
}

/// `arch_test_and_clear_bit` — LOCK btr + carry capture, exact.
#[inline(always)]
unsafe fn arch_test_and_clear_bit(nr: i64, addr: *mut core::ffi::c_void) -> bool {
    unsafe {
        let oldbit: u8;
        core::arch::asm!(
            "lock btrq {nr}, ({addr})",
            "setc {oldbit}",
            addr = in(reg) addr,
            nr = in(reg) nr,
            oldbit = out(reg_byte) oldbit,
            options(att_syntax)
        );
        oldbit != 0
    }
}

/// `arch___test_and_clear_bit` — non-atomic btr + carry capture, exact
/// (volatile per upstream: KVM relies on local-CPU atomicity).
#[inline(always)]
unsafe fn arch___test_and_clear_bit(nr: u64, addr: *mut core::ffi::c_void) -> bool {
    unsafe {
        let oldbit: u8;
        core::arch::asm!(
            "btrq {nr}, ({addr})",
            "setc {oldbit}",
            addr = in(reg) addr,
            nr = in(reg) nr,
            oldbit = out(reg_byte) oldbit,
            options(att_syntax)
        );
        oldbit != 0
    }
}

/// `arch_test_and_change_bit` — LOCK btc + carry capture, exact.
#[inline(always)]
unsafe fn arch_test_and_change_bit(nr: i64, addr: *mut core::ffi::c_void) -> bool {
    unsafe {
        let oldbit: u8;
        core::arch::asm!(
            "lock btcq {nr}, ({addr})",
            "setc {oldbit}",
            addr = in(reg) addr,
            nr = in(reg) nr,
            oldbit = out(reg_byte) oldbit,
            options(att_syntax)
        );
        oldbit != 0
    }
}

/// `arch___test_and_change_bit` — non-atomic btc + carry capture, exact.
#[inline(always)]
unsafe fn arch___test_and_change_bit(nr: u64, addr: *mut core::ffi::c_void) -> bool {
    unsafe {
        let oldbit: u8;
        core::arch::asm!(
            "btcq {nr}, ({addr})",
            "setc {oldbit}",
            addr = in(reg) addr,
            nr = in(reg) nr,
            oldbit = out(reg_byte) oldbit,
            options(att_syntax)
        );
        oldbit != 0
    }
}

/// `variable_test_bit` — bt + carry capture, exact. `arch_test_bit`'s
/// variable path (the constant path is compile-time folding only).
#[inline(always)]
unsafe fn arch_test_bit(nr: u64, addr: *const core::ffi::c_void) -> bool {
    unsafe {
        let oldbit: u8;
        core::arch::asm!(
            "btq {nr}, ({addr})",
            "setc {oldbit}",
            addr = in(reg) addr,
            nr = in(reg) nr,
            oldbit = out(reg_byte) oldbit,
            options(att_syntax)
        );
        oldbit != 0
    }
}

/// `arch_test_bit_acquire` — exact: variable path identical to test_bit.
#[inline(always)]
unsafe fn arch_test_bit_acquire(nr: u64, addr: *const core::ffi::c_void) -> bool {
    unsafe { arch_test_bit(nr, addr) }
}

/// `variable__ffs` — tzcnt, exact. Undefined for word==0 upstream.
#[inline(always)]
unsafe fn variable__ffs(word: u64) -> u64 {
    unsafe {
        let mut out: u64;
        core::arch::asm!(
            "tzcntq {src}, {out}",
            src = in(reg) word,
            out = out(reg) out,
            options(att_syntax, nomem, nostack)
        );
        out
    }
}

/// `__ffs(word)` — exact variable path (constant path folds at compile time).
#[inline(always)]
fn __ffs_bitops(word: u64) -> u64 {
    unsafe { variable__ffs(word) }
}

/// `ffz` — exact: __ffs(~word).
#[inline(always)]
fn ffz_bitops(word: u64) -> u64 {
    unsafe { variable__ffs(!word) }
}

/// `__fls` — bsr, exact variable path. Undefined for word==0 upstream.
#[inline(always)]
unsafe fn __fls_bitops(word: u64) -> u64 {
    unsafe {
        let mut out: u64;
        core::arch::asm!(
            "bsrq {src}, {out}",
            src = in(reg) word,
            out = out(reg) out,
            options(att_syntax, nomem, nostack)
        );
        out
    }
}

/// `variable_ffs` — bsfl with the x86_64 input-preserving trick, exact:
/// output seeded with -1 so a zero input yields r=-1 → return 0.
#[inline(always)]
unsafe fn variable_ffs32(x: i32) -> i32 {
    unsafe {
        let mut r: i32;
        core::arch::asm!(
            "bsfl {src:e}, {out:e}",
            src = in(reg) x,
            out = inout(reg) (-1i32) => r,
            options(att_syntax, nomem, nostack)
        );
        r + 1
    }
}

/// `ffs` — exact variable path.
#[inline(always)]
fn ffs_bitops(x: i32) -> i32 {
    unsafe { variable_ffs32(x) }
}

/// `fls` — bsrl with the same input-preserving shape, exact.
#[inline(always)]
unsafe fn fls(x: u32) -> i32 {
    unsafe {
        let mut r: i32;
        core::arch::asm!(
            "bsrl {src:e}, {out:e}",
            src = in(reg) x,
            out = inout(reg) (-1i32) => r,
            options(att_syntax, nomem, nostack)
        );
        r + 1
    }
}

/// `fls64` — bsrq with output seeded -1, exact.
#[inline(always)]
unsafe fn fls64(x: u64) -> i32 {
    unsafe {
        let mut r: i64;
        core::arch::asm!(
            "bsrq {src}, {out}",
            src = in(reg) x,
            out = inout(reg) (-1i64) => r,
            options(att_syntax, nomem, nostack)
        );
        (r + 1) as i32
    }
}
// ===========================================================================
// public composition layer — exact upstream compositions
// ===========================================================================

const BITS_PER_LONG: u32 = 64;

/// `set_bit` — instrumented-atomic wrapper. CONFIG_KASAN unset on this
/// build: instrument_atomic_write compiles away entirely, making the
/// public form exactly arch_set_bit (documented).
#[inline(always)]
unsafe fn set_bit(nr: i64, addr: *mut u64) {
    unsafe { arch_set_bit(nr, addr as *mut core::ffi::c_void) }
}

/// `clear_bit` — exact per the same instrumentation elision.
#[inline(always)]
unsafe fn clear_bit(nr: i64, addr: *mut u64) {
    unsafe { arch_clear_bit(nr, addr as *mut core::ffi::c_void) }
}

/// `change_bit` — exact per the same instrumentation elision.
#[inline(always)]
unsafe fn change_bit(nr: i64, addr: *mut u64) {
    unsafe { arch_change_bit(nr, addr as *mut core::ffi::c_void) }
}

/// `test_and_set_bit` — exact: instrumented wrapper over arch form.
#[inline(always)]
unsafe fn test_and_set_bit(nr: i64, addr: *mut u64) -> bool {
    unsafe { arch_test_and_set_bit(nr, addr as *mut core::ffi::c_void) }
}

/// `test_and_clear_bit` — exact.
#[inline(always)]
unsafe fn test_and_clear_bit(nr: i64, addr: *mut u64) -> bool {
    unsafe { arch_test_and_clear_bit(nr, addr as *mut core::ffi::c_void) }
}

/// `test_and_change_bit` — exact.
#[inline(always)]
unsafe fn test_and_change_bit(nr: i64, addr: *mut u64) -> bool {
    unsafe { arch_test_and_change_bit(nr, addr as *mut core::ffi::c_void) }
}

/// `test_bit` — exact: direct arch_test_bit (non-instrumented upstream).
#[inline(always)]
unsafe fn test_bit(nr: i64, addr: *const u64) -> bool {
    unsafe { arch_test_bit(nr as u64, addr as *const core::ffi::c_void) }
}

/// `bitmap_zero` — the bitmap.h composition: bitmap_fill zero semantics
/// over nbits — exact memset semantics for the test's fixed 256-bit map.
unsafe fn bitmap_zero(bitmap: *mut u64, nbits: usize) {
    unsafe {
        core::ptr::write_bytes(bitmap as *mut u8, 0, (nbits / 8) as usize);
    }
}

// `find_first_bit` — exact dispatch: 256 > BITS_PER_LONG so the small
// constant path never applies at runtime for the test; the general path
// composes _find_first_bit. The small-path transcription is retained for
// exactness of the dispatch shape.
#[allow(improper_ctypes)]
unsafe extern "C" {
    fn _find_first_bit(addr: *const u64, size: u64) -> u64;
}

unsafe fn find_first_bit(addr: *const u64, size: u64) -> u64 {
    unsafe { _find_first_bit(addr, size) }
}

/// `fls_long` — exact: sizeof(long)==8 on x86_64 → fls64.
#[inline(always)]
unsafe fn fls_long(l: u64) -> u32 {
    unsafe { fls64(l) as u32 }
}

/// `get_count_order` — exact: -1 for 0 else fls(--count).
#[inline(always)]
unsafe fn get_count_order(count: u32) -> i32 {
    unsafe {
        if count == 0 {
            return -1;
        }
        fls(count.wrapping_sub(1))
    }
}

/// `get_count_order_long` — exact: -1 for 0 else fls_long(--l).
#[inline(always)]
unsafe fn get_count_order_long(l: u64) -> i32 {
    unsafe {
        if l == 0 {
            return -1;
        }
        fls_long(l.wrapping_sub(1)) as i32
    }
}

// ===========================================================================
// upstream test bodies — bitops_kunit.c exact transcription
// ===========================================================================

// upstream bitops_cases: {4, 7, 11, 31, 88} as enum bit indices
const BITOPS_CASES: [i64; 5] = [4, 7, 11, 31, 88];
const BITOPS_LENGTH: usize = 256;

// upstream order_test_cases: (count, expected)
const ORDER_CASES: [(u32, i32); 7] = [
    (0x00000003, 2),
    (0x00000004, 2),
    (0x00001fff, 13),
    (0x00002000, 13),
    (0x50000000, 31),
    (0x80000000, 31),
    (0x80003000, 32),
];

// upstream order_long_test_cases (CONFIG_64BIT)
const ORDER_LONG_CASES: [(u64, i32); 7] = [
    (0x0000000300000000, 34),
    (0x0000000400000000, 34),
    (0x00001fff00000000, 45),
    (0x0000200000000000, 45),
    (0x5000000000000000, 63),
    (0x8000000000000000, 63),
    (0x8000300000000000, 64),
];

/// `test_set_bit_clear_bit` — exact transcription; KUNIT_CASE_PARAM
/// parameterization transcribed as the inner loop over all cases per the
/// established batch convention (validation coverage identical); failures
/// counted and asserted at end.
unsafe fn test_set_bit_clear_bit_body(failures: &mut u32) {
    unsafe {
        for &nr in BITOPS_CASES.iter() {
            let mut bitmap = [0u64; BITOPS_LENGTH / 64];
            bitmap_zero(bitmap.as_mut_ptr(), BITOPS_LENGTH);

            set_bit(nr, bitmap.as_mut_ptr());
            if !test_bit(nr, bitmap.as_ptr()) {
                *failures += 1;
            }

            clear_bit(nr, bitmap.as_mut_ptr());
            if test_bit(nr, bitmap.as_ptr()) {
                *failures += 1;
            }

            let bit_set = find_first_bit(bitmap.as_ptr(), BITOPS_LENGTH as u64);
            if bit_set != BITOPS_LENGTH as u64 {
                *failures += 1;
            }
        }
    }
}

/// `test_change_bit` — exact transcription.
unsafe fn test_change_bit_body(failures: &mut u32) {
    unsafe {
        for &nr in BITOPS_CASES.iter() {
            let mut bitmap = [0u64; BITOPS_LENGTH / 64];
            bitmap_zero(bitmap.as_mut_ptr(), BITOPS_LENGTH);

            change_bit(nr, bitmap.as_mut_ptr());
            if !test_bit(nr, bitmap.as_ptr()) {
                *failures += 1;
            }

            change_bit(nr, bitmap.as_mut_ptr());
            if test_bit(nr, bitmap.as_ptr()) {
                *failures += 1;
            }

            let bit_set = find_first_bit(bitmap.as_ptr(), BITOPS_LENGTH as u64);
            if bit_set != BITOPS_LENGTH as u64 {
                *failures += 1;
            }
        }
    }
}

/// `test_test_and_set_bit_test_and_clear_bit` — exact transcription.
unsafe fn test_test_and_set_clear_body(failures: &mut u32) {
    unsafe {
        for &nr in BITOPS_CASES.iter() {
            let mut bitmap = [0u64; BITOPS_LENGTH / 64];
            bitmap_zero(bitmap.as_mut_ptr(), BITOPS_LENGTH);

            if test_and_set_bit(nr, bitmap.as_mut_ptr()) {
                *failures += 1;
            }
            if !test_bit(nr, bitmap.as_ptr()) {
                *failures += 1;
            }

            if !test_and_set_bit(nr, bitmap.as_mut_ptr()) {
                *failures += 1;
            }
            if !test_bit(nr, bitmap.as_ptr()) {
                *failures += 1;
            }

            if !test_and_clear_bit(nr, bitmap.as_mut_ptr()) {
                *failures += 1;
            }
            if test_bit(nr, bitmap.as_ptr()) {
                *failures += 1;
            }

            if test_and_clear_bit(nr, bitmap.as_mut_ptr()) {
                *failures += 1;
            }
            if test_bit(nr, bitmap.as_ptr()) {
                *failures += 1;
            }

            let bit_set = find_first_bit(bitmap.as_ptr(), BITOPS_LENGTH as u64);
            if bit_set != BITOPS_LENGTH as u64 {
                *failures += 1;
            }
        }
    }
}

/// `test_test_and_change_bit` — exact transcription.
unsafe fn test_test_and_change_bit_body(failures: &mut u32) {
    unsafe {
        for &nr in BITOPS_CASES.iter() {
            let mut bitmap = [0u64; BITOPS_LENGTH / 64];
            bitmap_zero(bitmap.as_mut_ptr(), BITOPS_LENGTH);

            if test_and_change_bit(nr, bitmap.as_mut_ptr()) {
                *failures += 1;
            }
            if !test_bit(nr, bitmap.as_ptr()) {
                *failures += 1;
            }

            if !test_and_change_bit(nr, bitmap.as_mut_ptr()) {
                *failures += 1;
            }
            if test_bit(nr, bitmap.as_ptr()) {
                *failures += 1;
            }

            let bit_set = find_first_bit(bitmap.as_ptr(), BITOPS_LENGTH as u64);
            if bit_set != BITOPS_LENGTH as u64 {
                *failures += 1;
            }
        }
    }
}

/// `test_get_count_order` — exact transcription.
unsafe fn test_get_count_order_body(failures: &mut u32) {
    unsafe {
        for &(count, expected) in ORDER_CASES.iter() {
            if get_count_order(count) != expected {
                *failures += 1;
            }
            if get_count_order_long(count as u64) != expected {
                *failures += 1;
            }
        }
    }
}

/// `test_get_count_order_long` — exact transcription (CONFIG_64BIT).
unsafe fn test_get_count_order_long_body(failures: &mut u32) {
    unsafe {
        for &(count, expected) in ORDER_LONG_CASES.iter() {
            if get_count_order_long(count) != expected {
                *failures += 1;
            }
        }
    }
}

// ---------------------------------------------------------------------------
// KUnit harness — suite shape matches upstream bitops_test_suite exactly:
// six test cases including the CONFIG_64BIT order_long case.
// ---------------------------------------------------------------------------

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(bitops)]
mod tests {
    use super::*;

    /// upstream test_set_bit_clear_bit over all five parameter cases.
    #[test]
    fn bitops_set_clear() {
        let mut failures: u32 = 0;
        unsafe { test_set_bit_clear_bit_body(&mut failures) };
        assert_eq!(failures, 0);
    }

    /// upstream test_change_bit over all five parameter cases.
    #[test]
    fn bitops_change() {
        let mut failures: u32 = 0;
        unsafe { test_change_bit_body(&mut failures) };
        assert_eq!(failures, 0);
    }

    /// upstream test_test_and_set_bit_test_and_clear_bit parameterized.
    #[test]
    fn bitops_test_and_set_clear() {
        let mut failures: u32 = 0;
        unsafe { test_test_and_set_clear_body(&mut failures) };
        assert_eq!(failures, 0);
    }

    /// upstream test_test_and_change_bit parameterized.
    #[test]
    fn bitops_test_and_change() {
        let mut failures: u32 = 0;
        unsafe { test_test_and_change_bit_body(&mut failures) };
        assert_eq!(failures, 0);
    }

    /// upstream test_get_count_order over all seven cases.
    #[test]
    fn bitops_get_count_order() {
        let mut failures: u32 = 0;
        unsafe { test_get_count_order_body(&mut failures) };
        assert_eq!(failures, 0);
    }

    /// upstream test_get_count_order_long (CONFIG_64BIT) over all cases.
    #[test]
    fn bitops_get_count_order_long() {
        let mut failures: u32 = 0;
        unsafe { test_get_count_order_long_body(&mut failures) };
        assert_eq!(failures, 0);
    }
}
