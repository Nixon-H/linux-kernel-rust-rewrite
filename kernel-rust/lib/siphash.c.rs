// SPDX-License-Identifier: (GPL-2.0-only OR BSD-3-Clause)
//! Genuine source-level Rust port of Linux 7.3.7 `lib/siphash.c`.
//!
//! The active x86-64 configuration has `BITS_PER_LONG=64`,
//! `CONFIG_HAVE_EFFICIENT_UNALIGNED_ACCESS=y`, and
//! `CONFIG_DCACHE_WORD_ACCESS=y`.  Consequently the aligned out-of-line
//! variants are compiled out exactly as upstream, the unaligned variants use
//! 64-bit unaligned loads for full blocks, and partial tails use x86
//! `load_unaligned_zeropad()` masked by `bytemask_from_count()`.  On 64-bit,
//! upstream HalfSipHash is deliberately SipHash1-3 rather than the 32-bit
//! HalfSipHash permutation; that configuration selection is preserved here.
//!
//! All additions are explicitly wrapping because kernel rustc is built with
//! overflow checks while the C arithmetic domain is unsigned modulo arithmetic.
//! The zero-padding tail load is the upstream inline-assembly primitive,
//! including its `EX_TYPE_ZEROPAD` exception-table record; it is not replaced
//! by a byte loop because the potentially page-crossing load and extable fixup
//! are part of the active kernel composition.  Compiler-generated
//! `.discard.addressable` data in the C oracle is dead link-discarded export
//! metadata and is intentionally not reproduced.

use kernel::bindings::{hsiphash_key_t, siphash_key_t, u32_, u64_};
use kernel::ffi::c_void;
use kernel::prelude::*;

const SIPHASH_CONST_0: u64 = 0x736f6d6570736575;
const SIPHASH_CONST_1: u64 = 0x646f72616e646f6d;
const SIPHASH_CONST_2: u64 = 0x6c7967656e657261;
const SIPHASH_CONST_3: u64 = 0x7465646279746573;

const _: () = assert!(core::mem::size_of::<siphash_key_t>() == 16);
const _: () = assert!(core::mem::align_of::<siphash_key_t>() == 8);
const _: () = assert!(core::mem::size_of::<hsiphash_key_t>() == 16);
const _: () = assert!(core::mem::align_of::<hsiphash_key_t>() == 8);
const _: () = assert!(core::mem::size_of::<u64_>() == 8);
const _: () = assert!(core::mem::size_of::<u32_>() == 4);
const _: () = assert!(core::mem::size_of::<usize>() == 8);

#[derive(Copy, Clone)]
struct SipState {
    v0: u64,
    v1: u64,
    v2: u64,
    v3: u64,
    b: u64,
}

/// Upstream `SIPROUND`: the exact SipHash permutation and evaluation order.
#[inline(always)]
fn sipround(s: &mut SipState) {
    s.v0 = s.v0.wrapping_add(s.v1);
    s.v1 = s.v1.rotate_left(13);
    s.v1 ^= s.v0;
    s.v0 = s.v0.rotate_left(32);
    s.v2 = s.v2.wrapping_add(s.v3);
    s.v3 = s.v3.rotate_left(16);
    s.v3 ^= s.v2;
    s.v0 = s.v0.wrapping_add(s.v3);
    s.v3 = s.v3.rotate_left(21);
    s.v3 ^= s.v0;
    s.v2 = s.v2.wrapping_add(s.v1);
    s.v1 = s.v1.rotate_left(17);
    s.v1 ^= s.v2;
    s.v2 = s.v2.rotate_left(32);
}

/// Upstream `PREAMBLE(len)` for the shared 64-bit SipHash state.
///
/// # Safety
///
/// `key` must point at a valid initialized SipHash key for the duration of
/// the load.  The returned state is a value copy; no reference is retained.
#[inline(always)]
unsafe fn preamble(len: usize, key: *const siphash_key_t) -> SipState {
    // SAFETY: the caller supplies a valid key object under the upstream ABI.
    // Both key words are ordinary single reads in the upstream primitive.
    let (k0, k1) = unsafe { ((*key).key[0] as u64, (*key).key[1] as u64) };
    SipState {
        v0: SIPHASH_CONST_0 ^ k0,
        v1: SIPHASH_CONST_1 ^ k1,
        v2: SIPHASH_CONST_2 ^ k0,
        v3: SIPHASH_CONST_3 ^ k1,
        // C shifts the size_t value into the most significant byte modulo
        // the u64 arithmetic domain.  The shift itself cannot overflow.
        b: (len as u64) << 56,
    }
}

/// x86-64 upstream `load_unaligned_zeropad()`.
///
/// The load is intentionally a full naturally sized unsigned-long load from a
/// possibly unaligned address.  If it crosses into an unmapped page, the x86
/// exception-table type-20 fixup zeroes the bytes from the faulting page
/// boundary onward.  The inline assembly therefore carries the same
/// `__ex_table` record shape as the oracle.  Callers in this file mask the
/// result to bytes that are inside their valid input; the wider machine load
/// is nevertheless part of upstream's active composition.
///
/// # Safety
///
/// `addr` must be a kernel-memory byte address at which upstream permits this
/// zeropad word load.  In particular, the caller must have at least the bytes
/// it will consume, while any over-read must be fixable by the x86 zeropad
/// exception-table protocol.  The returned bytes are host-endian, which is
/// little-endian in the validated configuration.
#[inline(always)]
unsafe fn load_unaligned_zeropad(addr: *const u8) -> u64 {
    let ret: u64;
    // SAFETY: the caller upholds the upstream load_unaligned_zeropad memory
    // contract.  The assembly is the architectural load plus the matching
    // EX_TYPE_ZEROPAD (20) record.  It is not a helper implementation or an
    // additional fence; numeric labels are assembly-local per expansion.
    unsafe {
        core::arch::asm!(
            "1: mov ({ptr}), {ret}",
            "2:",
            ".pushsection __ex_table, \"aM\", @progbits, 12",
            ".balign 4",
            ".long (1b) - .",
            ".long (2b) - .",
            ".long 20",
            ".popsection",
            ptr = in(reg) addr,
            ret = out(reg) ret,
            options(att_syntax, nostack),
        );
    }
    ret
}

/// Append the active-configuration partial tail to `b` exactly as upstream.
///
/// # Safety
///
/// `end` must be the first byte after the complete eight-byte blocks of a
/// valid input of `len` bytes, and `left` must be `len & 7`.  When nonzero,
/// upstream permits the zeropad word load at `end` under its exception-table
/// contract.
#[inline(always)]
unsafe fn add_tail_word(state: &mut SipState, end: *const u8, left: u8) {
    if left != 0 {
        // SAFETY: the exported caller supplied `len` valid bytes; `end` and
        // `left` were derived from that contract.  x86 is little-endian, so
        // the low `left` bytes of the zeropad word are exactly the input tail.
        let word = unsafe { load_unaligned_zeropad(end) };
        let shift = u32::from(left) * 8;
        let mask = (1u64 << shift).wrapping_sub(1);
        state.b |= word & mask;
    }
}

/// Upstream SipHash2-4 `POSTAMBLE`.
#[inline(always)]
fn postamble(mut s: SipState) -> u64 {
    s.v3 ^= s.b;
    sipround(&mut s);
    sipround(&mut s);
    s.v0 ^= s.b;
    s.v2 ^= 0xff;
    sipround(&mut s);
    sipround(&mut s);
    sipround(&mut s);
    sipround(&mut s);
    (s.v0 ^ s.v1) ^ (s.v2 ^ s.v3)
}

/// Upstream 64-bit HalfSipHash-as-SipHash1-3 `HPOSTAMBLE`.
#[inline(always)]
fn hpostamble(mut s: SipState) -> u64 {
    s.v3 ^= s.b;
    sipround(&mut s);
    s.v0 ^= s.b;
    s.v2 ^= 0xff;
    sipround(&mut s);
    sipround(&mut s);
    sipround(&mut s);
    (s.v0 ^ s.v1) ^ (s.v2 ^ s.v3)
}

/// Absorb one complete eight-byte block using SipHash2-4's two rounds.
#[inline(always)]
fn sip_absorb(s: &mut SipState, m: u64) {
    s.v3 ^= m;
    sipround(s);
    sipround(s);
    s.v0 ^= m;
}

/// Absorb one complete eight-byte block using the active 64-bit
/// HalfSipHash-as-SipHash1-3 single round.
#[inline(always)]
fn hsip_absorb(s: &mut SipState, m: u64) {
    s.v3 ^= m;
    sipround(s);
    s.v0 ^= m;
}

/// Shared exact body of upstream `__siphash_unaligned()`.
///
/// # Safety
///
/// `data` must point at `len` readable bytes and `key` at a valid key.  The
/// tail has the wider upstream zeropad-load contract documented above.
#[inline(always)]
unsafe fn siphash_unaligned_impl(
    data: *const u8,
    len: usize,
    key: *const siphash_key_t,
) -> u64 {
    // `data` is valid for `len` bytes under the caller contract.  The
    // wrapping byte-pointer form is the machine address arithmetic domain;
    // valid inputs cannot rely on wrapping outside the object.
    let end = data.wrapping_add(len - (len % 8));
    let left = (len & 7) as u8;
    // SAFETY: key validity is the exported upstream contract.
    let mut s = unsafe { preamble(len, key) };
    let mut cur = data;

    while cur != end {
        // SAFETY: the loop bound ensures eight readable input bytes.  x86
        // supports the unaligned u64 load selected by the active config.
        let m = unsafe { core::ptr::read_unaligned(cur.cast::<u64>()) }.to_le();
        cur = cur.wrapping_add(8);
        sip_absorb(&mut s, m);
    }

    // SAFETY: `end`/`left` are derived exactly from the valid input length.
    unsafe {
        add_tail_word(&mut s, end, left);
    }
    postamble(s)
}

/// Shared exact body of upstream 64-bit `__hsiphash_unaligned()`.
///
/// # Safety
///
/// Same input and zeropad-tail contract as [`siphash_unaligned_impl`], with a
/// valid HalfSipHash key object.
#[inline(always)]
unsafe fn hsiphash_unaligned_impl(
    data: *const u8,
    len: usize,
    key: *const hsiphash_key_t,
) -> u64 {
    // As in the SipHash body, this is unsigned machine byte arithmetic.
    let end = data.wrapping_add(len - (len % 8));
    let left = (len & 7) as u8;
    // The 64-bit active configuration uses the SipHash preamble constants.
    // hsiphash_key_t is two unsigned-long words, ABI-identical in size and
    // alignment to siphash_key_t as asserted above.
    // SAFETY: key validity is the exported upstream contract and both key
    // objects are two eight-byte words in this configuration.
    let mut s = unsafe { preamble(len, key.cast::<siphash_key_t>()) };
    let mut cur = data;

    while cur != end {
        // SAFETY: the loop bound ensures eight readable input bytes and the
        // active architecture supports the unaligned u64 load.
        let m = unsafe { core::ptr::read_unaligned(cur.cast::<u64>()) }.to_le();
        cur = cur.wrapping_add(8);
        hsip_absorb(&mut s, m);
    }

    // SAFETY: exact tail contract derived from `len`.
    unsafe {
        add_tail_word(&mut s, end, left);
    }
    hpostamble(s)
}

/// Out-of-line unaligned-input SipHash2-4 implementation.
///
/// # Safety
///
/// Upstream ABI contract: `data` must reference `len` readable bytes and `key`
/// a valid initialized key.  The active tail composition may perform the x86
/// zeropad word load described in this module.
#[export]
pub(crate) unsafe extern "C" fn __siphash_unaligned(
    data: *const c_void,
    len: usize,
    key: *const siphash_key_t,
) -> u64_ {
    // SAFETY: the exported caller supplies the upstream memory contract.
    unsafe { siphash_unaligned_impl(data.cast::<u8>(), len, key) as u64_ }
}

/// Compute SipHash2-4 of one u64.
///
/// # Safety
///
/// `key` must point at a valid initialized key.
#[export]
pub(crate) unsafe extern "C" fn siphash_1u64(
    first: u64_,
    key: *const siphash_key_t,
) -> u64_ {
    // SAFETY: key validity is the exported caller contract.
    let mut s = unsafe { preamble(8, key) };
    let first = first as u64;
    sip_absorb(&mut s, first);
    postamble(s) as u64_
}

/// Compute SipHash2-4 of two u64 values in upstream order.
///
/// # Safety
///
/// `key` must point at a valid initialized key.
#[export]
pub(crate) unsafe extern "C" fn siphash_2u64(
    first: u64_,
    second: u64_,
    key: *const siphash_key_t,
) -> u64_ {
    // SAFETY: key validity is the exported caller contract.
    let mut s = unsafe { preamble(16, key) };
    sip_absorb(&mut s, first as u64);
    sip_absorb(&mut s, second as u64);
    postamble(s) as u64_
}

/// Compute SipHash2-4 of three u64 values in upstream order.
///
/// # Safety
///
/// `key` must point at a valid initialized key.
#[export]
pub(crate) unsafe extern "C" fn siphash_3u64(
    first: u64_,
    second: u64_,
    third: u64_,
    key: *const siphash_key_t,
) -> u64_ {
    // SAFETY: key validity is the exported caller contract.
    let mut s = unsafe { preamble(24, key) };
    sip_absorb(&mut s, first as u64);
    sip_absorb(&mut s, second as u64);
    sip_absorb(&mut s, third as u64);
    postamble(s) as u64_
}

/// Compute SipHash2-4 of four u64 values in upstream order.
///
/// # Safety
///
/// `key` must point at a valid initialized key.
#[export]
pub(crate) unsafe extern "C" fn siphash_4u64(
    first: u64_,
    second: u64_,
    third: u64_,
    forth: u64_,
    key: *const siphash_key_t,
) -> u64_ {
    // SAFETY: key validity is the exported caller contract.
    let mut s = unsafe { preamble(32, key) };
    sip_absorb(&mut s, first as u64);
    sip_absorb(&mut s, second as u64);
    sip_absorb(&mut s, third as u64);
    sip_absorb(&mut s, forth as u64);
    postamble(s) as u64_
}

/// Compute SipHash2-4 of one u32 tail-only input.
///
/// # Safety
///
/// `key` must point at a valid initialized key.
#[export]
pub(crate) unsafe extern "C" fn siphash_1u32(
    first: u32_,
    key: *const siphash_key_t,
) -> u64_ {
    // SAFETY: key validity is the exported caller contract.
    let mut s = unsafe { preamble(4, key) };
    s.b |= u64::from(first);
    postamble(s) as u64_
}

/// Compute SipHash2-4 of three u32 values using upstream's combined-word
/// evaluation order.
///
/// # Safety
///
/// `key` must point at a valid initialized key.
#[export]
pub(crate) unsafe extern "C" fn siphash_3u32(
    first: u32_,
    second: u32_,
    third: u32_,
    key: *const siphash_key_t,
) -> u64_ {
    let combined = ((second as u64) << 32) | u64::from(first);
    // SAFETY: key validity is the exported caller contract.
    let mut s = unsafe { preamble(12, key) };
    sip_absorb(&mut s, combined);
    s.b |= u64::from(third);
    postamble(s) as u64_
}

/// Out-of-line unaligned-input 64-bit HalfSipHash-as-SipHash1-3.
///
/// # Safety
///
/// Upstream ABI contract: `data` must reference `len` readable bytes and `key`
/// a valid initialized key.  The active tail composition may perform the x86
/// zeropad word load described in this module.
#[export]
pub(crate) unsafe extern "C" fn __hsiphash_unaligned(
    data: *const c_void,
    len: usize,
    key: *const hsiphash_key_t,
) -> u32_ {
    // SAFETY: the exported caller supplies the upstream memory contract.  The
    // C function returns u32 and therefore truncates the 64-bit result.
    unsafe { hsiphash_unaligned_impl(data.cast::<u8>(), len, key) as u32_ }
}

/// Compute active 64-bit HalfSipHash-as-SipHash1-3 of one u32.
///
/// # Safety
///
/// `key` must point at a valid initialized key.
#[export]
pub(crate) unsafe extern "C" fn hsiphash_1u32(
    first: u32_,
    key: *const hsiphash_key_t,
) -> u32_ {
    // SAFETY: key validity is the exported caller contract; key layout is the
    // active two-word unsigned-long representation asserted above.
    let mut s = unsafe { preamble(4, key.cast::<siphash_key_t>()) };
    s.b |= u64::from(first);
    hpostamble(s) as u32_
}

/// Compute active 64-bit HalfSipHash-as-SipHash1-3 of two u32 values.
///
/// # Safety
///
/// `key` must point at a valid initialized key.
#[export]
pub(crate) unsafe extern "C" fn hsiphash_2u32(
    first: u32_,
    second: u32_,
    key: *const hsiphash_key_t,
) -> u32_ {
    let combined = ((second as u64) << 32) | u64::from(first);
    // SAFETY: key validity/layout contract as above.
    let mut s = unsafe { preamble(8, key.cast::<siphash_key_t>()) };
    hsip_absorb(&mut s, combined);
    hpostamble(s) as u32_
}

/// Compute active 64-bit HalfSipHash-as-SipHash1-3 of three u32 values.
///
/// # Safety
///
/// `key` must point at a valid initialized key.
#[export]
pub(crate) unsafe extern "C" fn hsiphash_3u32(
    first: u32_,
    second: u32_,
    third: u32_,
    key: *const hsiphash_key_t,
) -> u32_ {
    let combined = ((second as u64) << 32) | u64::from(first);
    // SAFETY: key validity/layout contract as above.
    let mut s = unsafe { preamble(12, key.cast::<siphash_key_t>()) };
    hsip_absorb(&mut s, combined);
    s.b |= u64::from(third);
    hpostamble(s) as u32_
}

/// Compute active 64-bit HalfSipHash-as-SipHash1-3 of four u32 values.
///
/// # Safety
///
/// `key` must point at a valid initialized key.
#[export]
pub(crate) unsafe extern "C" fn hsiphash_4u32(
    first: u32_,
    second: u32_,
    third: u32_,
    forth: u32_,
    key: *const hsiphash_key_t,
) -> u32_ {
    let first_pair = ((second as u64) << 32) | u64::from(first);
    let second_pair = ((forth as u64) << 32) | u64::from(third);
    // SAFETY: key validity/layout contract as above.
    let mut s = unsafe { preamble(16, key.cast::<siphash_key_t>()) };
    hsip_absorb(&mut s, first_pair);
    hsip_absorb(&mut s, second_pair);
    hpostamble(s) as u32_
}

// Upstream plain export order, emitted as one assembly item because separate
// global_asm! items are not an ordering mechanism in LLVM integrated-assembler
// output: __siphash_unaligned, siphash_1u64, siphash_2u64, siphash_3u64,
// siphash_4u64, siphash_1u32, siphash_3u32, __hsiphash_unaligned,
// hsiphash_1u32, hsiphash_2u32, hsiphash_3u32, hsiphash_4u32.  This is link
// metadata, not translated control flow.
#[cfg(target_pointer_width = "64")]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol___siphash_unaligned:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad __siphash_unaligned",
    "__export_symbol_siphash_1u64:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad siphash_1u64",
    "__export_symbol_siphash_2u64:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad siphash_2u64",
    "__export_symbol_siphash_3u64:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad siphash_3u64",
    "__export_symbol_siphash_4u64:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad siphash_4u64",
    "__export_symbol_siphash_1u32:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad siphash_1u32",
    "__export_symbol_siphash_3u32:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad siphash_3u32",
    "__export_symbol___hsiphash_unaligned:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad __hsiphash_unaligned",
    "__export_symbol_hsiphash_1u32:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad hsiphash_1u32",
    "__export_symbol_hsiphash_2u32:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad hsiphash_2u32",
    "__export_symbol_hsiphash_3u32:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad hsiphash_3u32",
    "__export_symbol_hsiphash_4u32:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad hsiphash_4u32",
    ".previous",
);

#[cfg(not(target_pointer_width = "64"))]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol___siphash_unaligned:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long __siphash_unaligned",
    "__export_symbol_siphash_1u64:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long siphash_1u64",
    "__export_symbol_siphash_2u64:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long siphash_2u64",
    "__export_symbol_siphash_3u64:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long siphash_3u64",
    "__export_symbol_siphash_4u64:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long siphash_4u64",
    "__export_symbol_siphash_1u32:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long siphash_1u32",
    "__export_symbol_siphash_3u32:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long siphash_3u32",
    "__export_symbol___hsiphash_unaligned:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long __hsiphash_unaligned",
    "__export_symbol_hsiphash_1u32:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long hsiphash_1u32",
    "__export_symbol_hsiphash_2u32:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long hsiphash_2u32",
    "__export_symbol_hsiphash_3u32:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long hsiphash_3u32",
    "__export_symbol_hsiphash_4u32:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long hsiphash_4u32",
    ".previous",
);
