// SPDX-License-Identifier: GPL-2.0-or-later
//! Pure-Rust migration of Linux 7.3.7 lib/crypto/gf128hash.c — exact
//! source-level transcription. No C fallback implementation, no C export shim,
//! and no object-byte payload.
//!
//! GHASH and POLYVAL are almost-XOR-universal polynomial hashes over
//! GF(2^128). The generic multiplication is the upstream constant-time
//! "holes" construction: carryless multiplication is emulated with ordinary
//! multiplications after spreading the operand bits apart, followed by the
//! 256-bit to 128-bit reduction for the POLYVAL field polynomial
//! `x^128 + x^127 + x^126 + x^121 + 1`.
//!
//! Config fidelity:
//!
//! - `CONFIG_ARCH_SUPPORTS_INT128=y` on the x86-64 migration target selects
//!   the 64 x 64 => 128 bit `clmul64()` implementation. The 32-bit Karatsuba
//!   fallback is retained behind the exact negated cfg.
//! - `CONFIG_CRYPTO_LIB_GF128HASH_ARCH=y` and `CONFIG_X86=y` select the x86
//!   dispatch layer from `lib/crypto/x86/gf128hash.h`: PCLMULQDQ and AVX
//!   assembly routines are extern boundary edges, while software fallback and
//!   rescheduling-friendly 4 KiB chunking remain in this unit.
//! - The migration config does not enable `CONFIG_JUMP_LABEL`. Static keys are
//!   therefore the upstream fallback representation: a 4-byte atomic enabled
//!   count, a volatile signed `> 0` branch test, and inline enable logic. The
//!   `CONFIG_JUMP_LABEL` form retains the 16-byte key storage, emits the x86
//!   patchable branch and all five `__jump_table`/objtool annotation entries,
//!   keeps `polyval_preparekey_arch` outlined as in the allyes object, and
//!   delegates enablement to the real extern `static_key_enable()`.
//! - The x86 migration layouts are compile-time asserted: `ghash_key` is 16
//!   bytes, `polyval_key` contains eight 16-byte powers (128 bytes), and both
//!   streaming contexts are key pointer at 0, accumulator at 8, partial byte
//!   count at 24, total size 32.
//!
//! Binding note: `include/crypto/gf128hash.h` is not in the Rust bindgen
//! helper-header allowlist, so the six exported functions use `#[no_mangle]`
//! plus `kernel::export_c_symbol_gpl!` and the small layout-bearing types are
//! manual exact transcriptions. This is tracked binding debt rather than a
//! semantic substitution.

#![allow(non_camel_case_types)]

#[cfg(all(CONFIG_CRYPTO_LIB_GF128HASH_ARCH, CONFIG_X86))]
use kernel::bindings;
#[cfg(all(CONFIG_CRYPTO_LIB_GF128HASH_ARCH, CONFIG_X86))]
use kernel::ffi::{c_int, c_uint};
use kernel::prelude::*;

/// GHASH block and digest size in bytes.
pub const GHASH_BLOCK_SIZE: usize = 16;
/// POLYVAL block and digest size in bytes.
pub const POLYVAL_BLOCK_SIZE: usize = 16;

#[cfg(all(
    CONFIG_CRYPTO_LIB_GF128HASH_ARCH,
    any(CONFIG_ARM64, CONFIG_X86)
))]
const NUM_H_POWERS: usize = 8;

/// The little-endian-lane view of a POLYVAL field element.
#[repr(C)]
#[derive(Copy, Clone)]
pub struct polyval_elem_lanes {
    /// Low 64 polynomial terms, in little-endian representation.
    pub lo: u64,
    /// High 64 polynomial terms, in little-endian representation.
    pub hi: u64,
}

/// Upstream `struct polyval_elem`.
///
/// This represents an element of GF(2^128) using the POLYVAL convention:
/// little-endian byte order and natural bit order. The byte and lane views are
/// unioned exactly as upstream.
#[repr(C)]
#[derive(Copy, Clone)]
pub union polyval_elem {
    /// Byte view of the field element.
    pub bytes: [u8; POLYVAL_BLOCK_SIZE],
    /// Little-endian 64-bit lane view of the field element.
    pub lanes: polyval_elem_lanes,
}

/// Upstream `struct ghash_key` for the config-selected architecture.
#[repr(C)]
pub struct ghash_key {
    /// GHASH key format used by the POWER8 assembly code.
    #[cfg(all(CONFIG_CRYPTO_LIB_GF128HASH_ARCH, CONFIG_PPC64))]
    pub htable: [[u64; 2]; 4],
    /// Hash key H in GHASH format on architectures whose implementation uses
    /// the untransformed key.
    #[cfg(all(
        CONFIG_CRYPTO_LIB_GF128HASH_ARCH,
        any(CONFIG_RISCV, CONFIG_S390)
    ))]
    pub h_raw: [u8; GHASH_BLOCK_SIZE],
    /// Hash key H in POLYVAL format.
    pub h: polyval_elem,
}

/// Upstream `struct polyval_key` for the config-selected architecture.
#[repr(C)]
pub struct polyval_key {
    /// Powers of the hash key H^8 through H^1, used by x86 and arm64.
    #[cfg(all(
        CONFIG_CRYPTO_LIB_GF128HASH_ARCH,
        any(CONFIG_ARM64, CONFIG_X86)
    ))]
    pub h_powers: [polyval_elem; NUM_H_POWERS],
    /// Hash key H on platforms without precomputed powers.
    #[cfg(not(all(
        CONFIG_CRYPTO_LIB_GF128HASH_ARCH,
        any(CONFIG_ARM64, CONFIG_X86)
    )))]
    pub h: polyval_elem,
}

/// Upstream `struct ghash_ctx`.
#[repr(C)]
pub struct ghash_ctx {
    /// Prepared key, owned by the caller and required to outlive the context.
    pub key: *const ghash_key,
    /// Accumulator, stored in POLYVAL format.
    pub acc: polyval_elem,
    /// Number of data bytes processed modulo the block size.
    pub partial: usize,
}

/// Upstream `struct polyval_ctx`.
#[repr(C)]
pub struct polyval_ctx {
    /// Prepared key, owned by the caller and required to outlive the context.
    pub key: *const polyval_key,
    /// Accumulator.
    pub acc: polyval_elem,
    /// Number of data bytes processed modulo the block size.
    pub partial: usize,
}

const _: () = assert!(core::mem::size_of::<polyval_elem>() == 16);
const _: () = assert!(core::mem::align_of::<polyval_elem>() == 8);
const _: () = assert!(core::mem::size_of::<ghash_ctx>() == 32);
const _: () = assert!(core::mem::align_of::<ghash_ctx>() == 8);
const _: () = assert!(core::mem::offset_of!(ghash_ctx, acc) == 8);
const _: () = assert!(core::mem::offset_of!(ghash_ctx, partial) == 24);
const _: () = assert!(core::mem::size_of::<polyval_ctx>() == 32);
const _: () = assert!(core::mem::align_of::<polyval_ctx>() == 8);
const _: () = assert!(core::mem::offset_of!(polyval_ctx, acc) == 8);
const _: () = assert!(core::mem::offset_of!(polyval_ctx, partial) == 24);

#[cfg(all(
    CONFIG_CRYPTO_LIB_GF128HASH_ARCH,
    any(CONFIG_ARM64, CONFIG_X86)
))]
const _: () = assert!(core::mem::size_of::<polyval_key>() == 128);
const _: () = assert!(core::mem::align_of::<polyval_key>() == 8);
#[cfg(not(all(
    CONFIG_CRYPTO_LIB_GF128HASH_ARCH,
    any(CONFIG_ARM64, CONFIG_X86)
)))]
const _: () = assert!(core::mem::size_of::<polyval_key>() == 16);

#[cfg(not(all(
    CONFIG_CRYPTO_LIB_GF128HASH_ARCH,
    any(CONFIG_PPC64, CONFIG_RISCV, CONFIG_S390)
)))]
const _: () = assert!(core::mem::size_of::<ghash_key>() == 16);
const _: () = assert!(core::mem::align_of::<ghash_key>() == 8);

// ---------------------------------------------------------------------------
// Endianness, unaligned access, and fixed-size memory compositions.
// ---------------------------------------------------------------------------

#[inline(always)]
fn cpu_to_le64(x: u64) -> u64 {
    x.to_le()
}

#[inline(always)]
fn le64_to_cpu(x: u64) -> u64 {
    u64::from_le(x)
}

/// `get_unaligned_be64()` — bytes at `p` are big-endian encoded.
///
/// # Safety
/// `p` must be valid for an 8-byte read.
#[inline(always)]
unsafe fn get_unaligned_be64(p: *const u8) -> u64 {
    // SAFETY: the caller guarantees eight readable bytes. `read_unaligned`
    // imposes no alignment requirement; `from_be` performs the same byte-order
    // conversion as the upstream helper.
    unsafe { u64::from_be((p as *const u64).read_unaligned()) }
}

/// `put_unaligned_be64()` — store `val` big-endian encoded.
///
/// # Safety
/// `p` must be valid for an 8-byte write.
#[inline(always)]
unsafe fn put_unaligned_be64(val: u64, p: *mut u8) {
    // SAFETY: the caller guarantees eight writable bytes. The store is
    // deliberately unaligned-capable and uses the upstream byte order.
    unsafe { (p as *mut u64).write_unaligned(val.to_be()) }
}

/// Generic `get_unaligned()` for a raw `__le64` object. Linux's endian types
/// are checker annotations around the same integer representation; no byte
/// swap is part of this accessor.
///
/// # Safety
/// `p` must be valid for an 8-byte read.
#[inline(always)]
unsafe fn get_unaligned_raw64(p: *const u8) -> u64 {
    // SAFETY: the caller guarantees eight readable bytes, with no alignment
    // requirement.
    unsafe { (p as *const u64).read_unaligned() }
}

/// Fixed 16-byte copy composed inline. Constant-size upstream `memcpy()` calls
/// in this unit compile to inline loads/stores in the oracle object, not to a
/// memcpy extern.
///
/// # Safety
/// `dst` must be valid for 16 bytes of writes and `src` for 16 bytes of reads;
/// the regions must not overlap.
#[inline(always)]
unsafe fn copy16(dst: *mut u8, src: *const u8) {
    // SAFETY: both pointers are valid for 16 bytes and do not overlap. Two
    // unaligned word copies cover exactly the fixed-size object.
    unsafe {
        let lo = (src as *const u64).read_unaligned();
        let hi = (src.add(8) as *const u64).read_unaligned();
        (dst as *mut u64).write_unaligned(lo);
        (dst.add(8) as *mut u64).write_unaligned(hi);
    }
}

/// `memzero_explicit()` composition: volatile zero byte stores that cannot be
/// dead-store eliminated, followed by a compiler barrier.
///
/// # Safety
/// `p` must be valid for `count` bytes of writes.
#[inline(always)]
unsafe fn memzero_explicit(p: *mut u8, count: usize) {
    // SAFETY: the caller guarantees `count` writable bytes. Volatile stores
    // preserve the sensitive-zeroization side effect; the fence is the
    // upstream barrier_data() composition.
    unsafe {
        let mut i = 0usize;
        while i < count {
            core::ptr::write_volatile(p.add(i), 0);
            i += 1;
        }
        core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::SeqCst);
    }
}

// ---------------------------------------------------------------------------
// Carryless multiplication.
// ---------------------------------------------------------------------------

/// Do a 64 x 64 => 128 bit carryless multiplication using the int128 holes
/// construction.
#[cfg(CONFIG_ARCH_SUPPORTS_INT128)]
#[inline(never)]
fn clmul64_impl(a: u64, b: u64, out_lo: *mut u64, out_hi: *mut u64) {
    /*
     * With 64-bit multiplicands and one term every 4 bits, there would be up
     * to 16 one bits per column. Sixteen does not fit in 4 bits, so upstream
     * masks off 4 bits from one multiplicand (leaving at most 15 per column)
     * and handles those 4 bits separately.
     */
    let a0 = a & 0x1111111111111110;
    let a1 = a & 0x2222222222222220;
    let a2 = a & 0x4444444444444440;
    let a3 = a & 0x8888888888888880;

    let b0 = b & 0x1111111111111111;
    let b1 = b & 0x2222222222222222;
    let b2 = b & 0x4444444444444444;
    let b3 = b & 0x8888888888888888;

    /* Multiply the high 60 bits of a by b. */
    let c0 = (u128::from(a0) * u128::from(b0))
        ^ (u128::from(a1) * u128::from(b3))
        ^ (u128::from(a2) * u128::from(b2))
        ^ (u128::from(a3) * u128::from(b1));
    let c1 = (u128::from(a0) * u128::from(b1))
        ^ (u128::from(a1) * u128::from(b0))
        ^ (u128::from(a2) * u128::from(b3))
        ^ (u128::from(a3) * u128::from(b2));
    let c2 = (u128::from(a0) * u128::from(b2))
        ^ (u128::from(a1) * u128::from(b1))
        ^ (u128::from(a2) * u128::from(b0))
        ^ (u128::from(a3) * u128::from(b3));
    let c3 = (u128::from(a0) * u128::from(b3))
        ^ (u128::from(a1) * u128::from(b2))
        ^ (u128::from(a2) * u128::from(b1))
        ^ (u128::from(a3) * u128::from(b0));

    /* Multiply the low 4 bits of a by b. */
    let e0 = (a & 1).wrapping_neg() & b;
    let e1 = ((a >> 1) & 1).wrapping_neg() & b;
    let e2 = ((a >> 2) & 1).wrapping_neg() & b;
    let e3 = ((a >> 3) & 1).wrapping_neg() & b;
    let extra_lo = e0 ^ (e1 << 1) ^ (e2 << 2) ^ (e3 << 3);
    let extra_hi = (e1 >> 63) ^ (e2 >> 62) ^ (e3 >> 61);

    /* Add all the intermediate products together. */
    let lo = ((c0 as u64) & 0x1111111111111111)
        ^ ((c1 as u64) & 0x2222222222222222)
        ^ ((c2 as u64) & 0x4444444444444444)
        ^ ((c3 as u64) & 0x8888888888888888)
        ^ extra_lo;
    let hi = (((c0 >> 64) as u64) & 0x1111111111111111)
        ^ (((c1 >> 64) as u64) & 0x2222222222222222)
        ^ (((c2 >> 64) as u64) & 0x4444444444444444)
        ^ (((c3 >> 64) as u64) & 0x8888888888888888)
        ^ extra_hi;

    // SAFETY: both output pointers are valid according to the internal caller
    // contract used throughout this translation unit.
    unsafe {
        core::ptr::write(out_lo, lo);
        core::ptr::write(out_hi, hi);
    }
}

/// Do a 32 x 32 => 64 bit carryless multiplication.
#[cfg(not(CONFIG_ARCH_SUPPORTS_INT128))]
#[inline(never)]
fn clmul32(a: u32, b: u32) -> u64 {
    let a0 = a & 0x11111111;
    let a1 = a & 0x22222222;
    let a2 = a & 0x44444444;
    let a3 = a & 0x88888888;

    let b0 = b & 0x11111111;
    let b1 = b & 0x22222222;
    let b2 = b & 0x44444444;
    let b3 = b & 0x88888888;

    let c0 = (u64::from(a0) * u64::from(b0))
        ^ (u64::from(a1) * u64::from(b3))
        ^ (u64::from(a2) * u64::from(b2))
        ^ (u64::from(a3) * u64::from(b1));
    let c1 = (u64::from(a0) * u64::from(b1))
        ^ (u64::from(a1) * u64::from(b0))
        ^ (u64::from(a2) * u64::from(b3))
        ^ (u64::from(a3) * u64::from(b2));
    let c2 = (u64::from(a0) * u64::from(b2))
        ^ (u64::from(a1) * u64::from(b1))
        ^ (u64::from(a2) * u64::from(b0))
        ^ (u64::from(a3) * u64::from(b3));
    let c3 = (u64::from(a0) * u64::from(b3))
        ^ (u64::from(a1) * u64::from(b2))
        ^ (u64::from(a2) * u64::from(b1))
        ^ (u64::from(a3) * u64::from(b0));

    (c0 & 0x1111111111111111)
        ^ (c1 & 0x2222222222222222)
        ^ (c2 & 0x4444444444444444)
        ^ (c3 & 0x8888888888888888)
}

/// Do a 64 x 64 => 128 bit carryless multiplication using 32-bit carryless
/// multiplication and Karatsuba composition.
#[cfg(not(CONFIG_ARCH_SUPPORTS_INT128))]
#[inline(never)]
fn clmul64_impl(a: u64, b: u64, out_lo: *mut u64, out_hi: *mut u64) {
    let a_lo = a as u32;
    let a_hi = (a >> 32) as u32;
    let b_lo = b as u32;
    let b_hi = (b >> 32) as u32;

    let lo = clmul32(a_lo, b_lo);
    let hi = clmul32(a_hi, b_hi);
    let mi = clmul32(a_lo ^ a_hi, b_lo ^ b_hi) ^ lo ^ hi;

    // SAFETY: both output pointers are valid according to the internal caller
    // contract used throughout this translation unit.
    unsafe {
        core::ptr::write(out_lo, lo ^ (mi << 32));
        core::ptr::write(out_hi, hi ^ (mi >> 32));
    }
}

// ---------------------------------------------------------------------------
// Generic POLYVAL arithmetic and format conversion.
// ---------------------------------------------------------------------------

#[inline(always)]
unsafe fn elem_lo(e: *const polyval_elem) -> u64 {
    // SAFETY: the caller guarantees a valid element; the lane and byte union
    // views have identical storage.
    unsafe { (*e).lanes.lo }
}

#[inline(always)]
unsafe fn elem_hi(e: *const polyval_elem) -> u64 {
    // SAFETY: the caller guarantees a valid element; the lane and byte union
    // views have identical storage.
    unsafe { (*e).lanes.hi }
}

#[inline(always)]
unsafe fn set_elem_lo(e: *mut polyval_elem, val: u64) {
    // SAFETY: the caller guarantees a valid writable element.
    unsafe {
        (*e).lanes.lo = val;
    }
}

#[inline(always)]
unsafe fn set_elem_hi(e: *mut polyval_elem, val: u64) {
    // SAFETY: the caller guarantees a valid writable element.
    unsafe {
        (*e).lanes.hi = val;
    }
}

#[inline(always)]
unsafe fn elem_bytes(e: *mut polyval_elem) -> *mut u8 {
    // SAFETY: the caller guarantees a valid writable element; casting the
    // union byte-view address to the first byte is layout-exact.
    unsafe { core::ptr::addr_of_mut!((*e).bytes) as *mut u8 }
}

/// Compute `a = a * b * x^-128` in the POLYVAL field.
#[inline(never)]
unsafe fn polyval_mul_generic_impl(a: *mut polyval_elem, b: *const polyval_elem) {
    let mut c0 = 0u64;
    let mut c1 = 0u64;
    let mut c2 = 0u64;
    let mut c3 = 0u64;
    let mut mi0 = 0u64;
    let mut mi1 = 0u64;

    // SAFETY: both elements are valid for the duration of the multiplication;
    // `a` is additionally writable. The raw-pointer output locations are the
    // local variables above.
    unsafe {
        clmul64_impl(
            le64_to_cpu(elem_lo(a)),
            le64_to_cpu(elem_lo(b)),
            core::ptr::addr_of_mut!(c0),
            core::ptr::addr_of_mut!(c1),
        );
        clmul64_impl(
            le64_to_cpu(elem_hi(a)),
            le64_to_cpu(elem_hi(b)),
            core::ptr::addr_of_mut!(c2),
            core::ptr::addr_of_mut!(c3),
        );
        clmul64_impl(
            le64_to_cpu(elem_lo(a) ^ elem_hi(a)),
            le64_to_cpu(elem_lo(b) ^ elem_hi(b)),
            core::ptr::addr_of_mut!(mi0),
            core::ptr::addr_of_mut!(mi1),
        );
    }

    mi0 ^= c0 ^ c2;
    mi1 ^= c1 ^ c3;
    c1 ^= mi0;
    c2 ^= mi1;

    /*
     * Cancel the low 128 bits by adding multiples of
     * G(x) = x^128 + x^127 + x^126 + x^121 + 1, in two 64-bit steps.
     */
    c1 ^= (c0 << 63) ^ (c0 << 62) ^ (c0 << 57);
    c2 ^= c0 ^ (c0 >> 1) ^ (c0 >> 2) ^ (c0 >> 7);

    c2 ^= (c1 << 63) ^ (c1 << 62) ^ (c1 << 57);
    c3 ^= c1 ^ (c1 >> 1) ^ (c1 >> 2) ^ (c1 >> 7);

    /* Return (c2, c3), implicitly multiplying by x^-128. */
    // SAFETY: `a` remains valid and writable as established above.
    unsafe {
        set_elem_lo(a, cpu_to_le64(c2));
        set_elem_hi(a, cpu_to_le64(c3));
    }
}

/// Generic GHASH block loop. `nblocks` is always at least one.
///
/// # Safety
/// All object pointers must be valid; `data` must be readable for
/// `nblocks * GHASH_BLOCK_SIZE` bytes.
#[allow(dead_code)]
unsafe fn ghash_blocks_generic(
    acc: *mut polyval_elem,
    key: *const polyval_elem,
    data: *const u8,
    nblocks: usize,
) {
    let mut data = data;
    let mut nblocks = nblocks;
    loop {
        // SAFETY: the loop bound is the caller-provided block count. Each
        // iteration reads exactly one 16-byte block in range.
        unsafe {
            let lo = elem_lo(acc) ^ cpu_to_le64(get_unaligned_be64(data.add(8)));
            set_elem_lo(acc, lo);
            let hi = elem_hi(acc) ^ cpu_to_le64(get_unaligned_be64(data));
            set_elem_hi(acc, hi);
            polyval_mul_generic_impl(acc, key);
            data = data.add(GHASH_BLOCK_SIZE);
        }
        nblocks = nblocks.wrapping_sub(1);
        if nblocks == 0 {
            break;
        }
    }
}

/// Generic POLYVAL block loop. `nblocks` is always at least one.
///
/// # Safety
/// All object pointers must be valid; `data` must be readable for
/// `nblocks * POLYVAL_BLOCK_SIZE` bytes.
#[allow(dead_code)]
unsafe fn polyval_blocks_generic(
    acc: *mut polyval_elem,
    key: *const polyval_elem,
    data: *const u8,
    nblocks: usize,
) {
    let mut data = data;
    let mut nblocks = nblocks;
    loop {
        // SAFETY: the loop bound is the caller-provided block count. Each
        // iteration reads exactly one 16-byte block in range.
        unsafe {
            let lo = elem_lo(acc) ^ get_unaligned_raw64(data);
            set_elem_lo(acc, lo);
            let hi = elem_hi(acc) ^ get_unaligned_raw64(data.add(8));
            set_elem_hi(acc, hi);
            polyval_mul_generic_impl(acc, key);
            data = data.add(POLYVAL_BLOCK_SIZE);
        }
        nblocks = nblocks.wrapping_sub(1);
        if nblocks == 0 {
            break;
        }
    }
}

/// Convert the key from GHASH format to POLYVAL format.
///
/// # Safety
/// `in_` must be readable for 16 bytes and `out` must be valid and writable.
unsafe fn ghash_key_to_polyval(in_: *const u8, out: *mut polyval_elem) {
    // SAFETY: the caller guarantees both 16-byte object regions.
    unsafe {
        let mut hi = get_unaligned_be64(in_);
        let mut lo = get_unaligned_be64(in_.add(8));
        let mask = ((hi as i64) >> 63) as u64;

        hi = (hi << 1) ^ (lo >> 63) ^ (mask & (0xc2u64 << 56));
        lo = (lo << 1) ^ (mask & 1);
        set_elem_lo(out, cpu_to_le64(lo));
        set_elem_hi(out, cpu_to_le64(hi));
    }
}

/// Convert the accumulator from POLYVAL format to GHASH format.
///
/// # Safety
/// `in_` must be valid and `out` must be writable for 16 bytes.
unsafe fn polyval_acc_to_ghash(in_: *const polyval_elem, out: *mut u8) {
    // SAFETY: the input element and output block are valid per the caller.
    unsafe {
        put_unaligned_be64(le64_to_cpu(elem_hi(in_)), out);
        put_unaligned_be64(le64_to_cpu(elem_lo(in_)), out.add(8));
    }
}

/// Convert the accumulator from GHASH format to POLYVAL format.
///
/// This helper is `__maybe_unused` upstream and is unused by the x86
/// architecture layer; it is retained because other architecture headers use
/// it.
///
/// # Safety
/// `in_` must be readable for 16 bytes and `out` must be valid and writable.
#[allow(dead_code)]
unsafe fn ghash_acc_to_polyval(in_: *const u8, out: *mut polyval_elem) {
    // SAFETY: the caller guarantees both 16-byte object regions.
    unsafe {
        set_elem_lo(out, cpu_to_le64(get_unaligned_be64(in_.add(8))));
        set_elem_hi(out, cpu_to_le64(get_unaligned_be64(in_)));
    }
}

// ---------------------------------------------------------------------------
// x86 architecture dispatch layer (lib/crypto/x86/gf128hash.h).
// ---------------------------------------------------------------------------

/// Migration-config static key storage. Without jump labels this is exactly
/// `struct static_key_false { struct static_key { atomic_t enabled; } }`.
/// With jump labels the upstream object additionally carries the type/entries
/// word at 8-byte alignment.
#[cfg(all(CONFIG_CRYPTO_LIB_GF128HASH_ARCH, CONFIG_X86))]
#[repr(C)]
struct static_key_false_storage {
    enabled: i32,
    #[cfg(CONFIG_JUMP_LABEL)]
    type_or_entries: usize,
}

#[cfg(all(CONFIG_CRYPTO_LIB_GF128HASH_ARCH, CONFIG_X86))]
const _: () = assert!(core::mem::offset_of!(static_key_false_storage, enabled) == 0);
#[cfg(all(CONFIG_CRYPTO_LIB_GF128HASH_ARCH, CONFIG_X86, not(CONFIG_JUMP_LABEL)))]
const _: () = assert!(core::mem::size_of::<static_key_false_storage>() == 4);
#[cfg(all(CONFIG_CRYPTO_LIB_GF128HASH_ARCH, CONFIG_X86, CONFIG_JUMP_LABEL))]
const _: () = assert!(
    core::mem::size_of::<static_key_false_storage>() == 2 * core::mem::size_of::<usize>()
);

#[cfg(all(CONFIG_CRYPTO_LIB_GF128HASH_ARCH, CONFIG_X86))]
#[link_section = ".data..ro_after_init"]
static mut HAVE_PCLMUL: static_key_false_storage = static_key_false_storage {
    enabled: 0,
    #[cfg(CONFIG_JUMP_LABEL)]
    type_or_entries: 0,
};

#[cfg(all(CONFIG_CRYPTO_LIB_GF128HASH_ARCH, CONFIG_X86))]
#[link_section = ".data..ro_after_init"]
static mut HAVE_PCLMUL_AVX: static_key_false_storage = static_key_false_storage {
    enabled: 0,
    #[cfg(CONFIG_JUMP_LABEL)]
    type_or_entries: 0,
};

#[cfg(all(CONFIG_CRYPTO_LIB_GF128HASH_ARCH, CONFIG_X86, CONFIG_JUMP_LABEL))]
unsafe extern "C" {
    fn static_key_enable(key: *mut static_key_false_storage);
}

/// Fallback static-branch test: enabled count is a positive signed atomic.
///
/// The migration target has jump labels disabled, where this volatile count
/// load is exactly the upstream implementation. The jump-label form uses the
/// architecture patchable branch in the macro below instead.
#[cfg(all(
    CONFIG_CRYPTO_LIB_GF128HASH_ARCH,
    CONFIG_X86,
    not(CONFIG_JUMP_LABEL)
))]
#[inline(always)]
unsafe fn static_branch_likely_false(key: *const static_key_false_storage) -> bool {
    // SAFETY: the static key objects are valid for the lifetime of the kernel.
    // raw_atomic_read() is a volatile relaxed load on x86.
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*key).enabled)) > 0 }
}

/// `static_branch_likely()` for one of this unit's initially-false keys.
///
/// Without jump labels this is the fallback enabled-count read. With jump
/// labels, `static_branch_likely()` on a false key is the negation of x86
/// `arch_static_branch_jump(key, true)`. The inline assembly therefore jumps
/// to the false result initially and falls through to the true result after
/// the jump instruction is patched to a NOP. Its `__jump_table` entry uses
/// `key + 1`, exactly as the upstream `branch=true` operand requires.
#[cfg(all(CONFIG_CRYPTO_LIB_GF128HASH_ARCH, CONFIG_X86))]
macro_rules! static_branch_likely_false_key {
    ($key:path) => {{
        #[cfg(not(CONFIG_JUMP_LABEL))]
        {
            // SAFETY: the macro is instantiated only with this unit's live
            // static key objects. All expansion sites are in unsafe contexts.
            static_branch_likely_false(core::ptr::addr_of!($key))
        }

        #[cfg(CONFIG_JUMP_LABEL)]
        {
            'my_label: {
                // SAFETY: this is the x86 static-branch inline assembly. The
                // jump-table entry names real static-key storage, and the only
                // assembly control-flow target is the label operand below. All
                // expansion sites are in unsafe contexts.
                kernel::asm!(
                    concat!(
                        "1: jmp {l_yes}\n\t",
                        ".pushsection __jump_table, \"aw\"\n\t",
                        ".balign 8\n\t",
                        "912:\n\t",
                        ".pushsection .discard.annotate_data, \"M\", @progbits, 8\n\t",
                        ".long 912b - ., 1\n\t",
                        ".popsection\n\t",
                        ".long 1b - .\n\t",
                        ".long {l_yes} - .\n\t",
                        ".quad {key} + 1 - .\n\t",
                        ".popsection",
                    );
                    l_yes = label {
                        break 'my_label false;
                    },
                    key = sym $key,
                );
                break 'my_label true;
            }
        }
    }};
}

/// `static_branch_enable()` for a false key.
///
/// # Safety
/// The key pointer must designate one of this unit's static key objects.
#[cfg(all(CONFIG_CRYPTO_LIB_GF128HASH_ARCH, CONFIG_X86))]
#[inline(always)]
unsafe fn static_branch_enable_false(key: *mut static_key_false_storage) {
    #[cfg(not(CONFIG_JUMP_LABEL))]
    // SAFETY: the key storage is valid. CONFIG_BUG is disabled in the
    // migration config, so the STATIC_KEY_CHECK_USE and WARN_ON_ONCE branches
    // have no externally visible action; their volatile atomic reads are
    // retained exactly where upstream's fallback implementation performs them.
    unsafe {
        if core::ptr::read_volatile(core::ptr::addr_of!((*key).enabled)) != 0 {
            let _warn_condition =
                core::ptr::read_volatile(core::ptr::addr_of!((*key).enabled)) != 1;
            return;
        }
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*key).enabled), 1);
    }

    #[cfg(CONFIG_JUMP_LABEL)]
    // SAFETY: the object layout has the same leading static_key representation;
    // the extern performs the upstream jump-label patching and count update.
    unsafe {
        static_key_enable(key);
    }
}

#[cfg(all(CONFIG_CRYPTO_LIB_GF128HASH_ARCH, CONFIG_X86))]
unsafe extern "C" {
    /// x86 PCLMULQDQ assembly single multiplication.
    fn polyval_mul_pclmul(a: *mut polyval_elem, b: *const polyval_elem);
    /// x86 AVX PCLMULQDQ assembly single multiplication.
    fn polyval_mul_pclmul_avx(a: *mut polyval_elem, b: *const polyval_elem);
    /// x86 PCLMULQDQ assembly GHASH block loop.
    fn ghash_blocks_pclmul(
        acc: *mut polyval_elem,
        key: *const polyval_elem,
        data: *const u8,
        nblocks: usize,
    );
    /// x86 AVX POLYVAL assembly block loop using precomputed key powers.
    fn polyval_blocks_pclmul_avx(
        acc: *mut polyval_elem,
        key: *const polyval_key,
        data: *const u8,
        nblocks: usize,
    );
}

#[cfg(all(CONFIG_CRYPTO_LIB_GF128HASH_ARCH, CONFIG_X86, not(CONFIG_X86_64)))]
const KFPU_387: c_uint = 1 << 0;
#[cfg(all(CONFIG_CRYPTO_LIB_GF128HASH_ARCH, CONFIG_X86))]
const KFPU_MXCSR: c_uint = 1 << 1;

/// `kernel_fpu_begin()`: x86-64 requests only MXCSR state initialization,
/// while the upstream 32-bit x86 form additionally requests x87 state.
#[cfg(all(CONFIG_CRYPTO_LIB_GF128HASH_ARCH, CONFIG_X86))]
#[inline(always)]
unsafe fn kernel_fpu_begin() {
    #[cfg(CONFIG_X86_64)]
    const MASK: c_uint = KFPU_MXCSR;
    #[cfg(not(CONFIG_X86_64))]
    const MASK: c_uint = KFPU_387 | KFPU_MXCSR;

    // SAFETY: kernel_fpu_begin_mask is the exact extern implementation of the
    // upstream inline wrapper. It is paired with kernel_fpu_end by callers.
    unsafe {
        bindings::kernel_fpu_begin_mask(MASK);
    }
}

/// `boot_cpu_has(bit)`: test one x86 capability bit in `boot_cpu_data`.
///
/// This deliberately composes the upstream `arch_test_bit()` cast to
/// unsigned-long storage rather than directly indexing the u32 array: x86
/// feature numbers are still allocated in 32-bit units, but constant bit tests
/// operate on `unsigned long` words.
#[cfg(all(CONFIG_CRYPTO_LIB_GF128HASH_ARCH, CONFIG_X86))]
const _: () = assert!(
    core::mem::offset_of!(bindings::cpuinfo_x86, __bindgen_anon_3) == 0x30
);

#[cfg(all(CONFIG_CRYPTO_LIB_GF128HASH_ARCH, CONFIG_X86))]
#[inline(always)]
unsafe fn boot_cpu_has(bit: u32) -> bool {
    // SAFETY: boot_cpu_data is a valid kernel static. The x86_capability union
    // member is unsigned-long-aligned storage for exactly this bitops access.
    unsafe {
        let cpu = core::ptr::addr_of!(bindings::boot_cpu_data);
        let caps = core::ptr::addr_of!((*cpu).__bindgen_anon_3.x86_capability) as *const usize;
        let word = core::ptr::read_volatile(caps.add((bit / usize::BITS) as usize));
        (word & (1usize << (bit % usize::BITS))) != 0
    }
}

/// x86 POLYVAL key preparation, including precomputation of H^8 through H^1.
///
/// GCC keeps this function outlined when its patchable jump-label branch is
/// enabled; the cfg-dependent inlining mirrors that compilation-unit reality,
/// while the no-jump migration object has it fully inlined into the export.
///
/// # Safety
/// Upstream contract: `key` and `raw_key` designate valid objects.
#[cfg(all(CONFIG_CRYPTO_LIB_GF128HASH_ARCH, CONFIG_X86))]
#[cfg_attr(not(CONFIG_JUMP_LABEL), inline(always))]
#[cfg_attr(CONFIG_JUMP_LABEL, inline(never))]
unsafe fn polyval_preparekey_arch(key: *mut polyval_key, raw_key: *const u8) {
    const_assert!(NUM_H_POWERS == 8);

    // SAFETY: the caller provides a valid key object and a 16-byte raw key.
    // The key-power elements are disjoint within the object.
    unsafe {
        copy16(
            core::ptr::addr_of_mut!((*key).h_powers[NUM_H_POWERS - 1]) as *mut u8,
            raw_key,
        );

        if static_branch_likely_false_key!(HAVE_PCLMUL_AVX)
            && bindings::irq_fpu_usable()
        {
            kernel_fpu_begin();
            let mut i = (NUM_H_POWERS - 2) as isize;
            while i >= 0 {
                let idx = i as usize;
                (*key).h_powers[idx] = (*key).h_powers[idx + 1];
                polyval_mul_pclmul_avx(
                    core::ptr::addr_of_mut!((*key).h_powers[idx]),
                    core::ptr::addr_of!((*key).h_powers[NUM_H_POWERS - 1]),
                );
                i -= 1;
            }
            bindings::kernel_fpu_end();
        } else {
            let mut i = (NUM_H_POWERS - 2) as isize;
            while i >= 0 {
                let idx = i as usize;
                (*key).h_powers[idx] = (*key).h_powers[idx + 1];
                polyval_mul_generic_impl(
                    core::ptr::addr_of_mut!((*key).h_powers[idx]),
                    core::ptr::addr_of!((*key).h_powers[NUM_H_POWERS - 1]),
                );
                i -= 1;
            }
        }
    }
}

/// x86 runtime single-block multiplication dispatch.
///
/// # Safety
/// Upstream contract for the pointed-to field elements.
#[cfg(all(CONFIG_CRYPTO_LIB_GF128HASH_ARCH, CONFIG_X86))]
#[inline(never)]
unsafe fn polyval_mul_x86_impl(a: *mut polyval_elem, b: *const polyval_elem) {
    // SAFETY: all field-element pointers follow the upstream API contract. The
    // FPU section is exactly paired before use of the vector assembly routines.
    unsafe {
        if static_branch_likely_false_key!(HAVE_PCLMUL)
            && bindings::irq_fpu_usable()
        {
            kernel_fpu_begin();
            if static_branch_likely_false_key!(HAVE_PCLMUL_AVX) {
                polyval_mul_pclmul_avx(a, b);
            } else {
                polyval_mul_pclmul(a, b);
            }
            bindings::kernel_fpu_end();
        } else {
            polyval_mul_generic_impl(a, b);
        }
    }
}

/// x86 `ghash_mul_arch()` composition.
///
/// # Safety
/// Upstream context/key contract.
#[cfg(all(CONFIG_CRYPTO_LIB_GF128HASH_ARCH, CONFIG_X86))]
#[inline(always)]
unsafe fn ghash_mul_arch(acc: *mut polyval_elem, key: *const ghash_key) {
    // SAFETY: the key object is valid and its `h` member is the GHASH key in
    // POLYVAL format.
    unsafe {
        polyval_mul_x86_impl(acc, core::ptr::addr_of!((*key).h));
    }
}

/// x86 `polyval_mul_arch()` composition.
///
/// # Safety
/// Upstream context/key contract.
#[cfg(all(CONFIG_CRYPTO_LIB_GF128HASH_ARCH, CONFIG_X86))]
#[inline(always)]
unsafe fn polyval_mul_arch(acc: *mut polyval_elem, key: *const polyval_key) {
    // SAFETY: H^1 is stored in the final element of h_powers on x86.
    unsafe {
        polyval_mul_x86_impl(
            acc,
            core::ptr::addr_of!((*key).h_powers[NUM_H_POWERS - 1]),
        );
    }
}

/// x86 `ghash_blocks_arch()` composition.
///
/// # Safety
/// Upstream block-loop contract; `nblocks >= 1`.
#[cfg(all(CONFIG_CRYPTO_LIB_GF128HASH_ARCH, CONFIG_X86))]
unsafe fn ghash_blocks_arch(
    acc: *mut polyval_elem,
    key: *const ghash_key,
    data: *const u8,
    nblocks: usize,
) {
    // SAFETY: the caller guarantees the key, accumulator, and data blocks.
    unsafe {
        if static_branch_likely_false_key!(HAVE_PCLMUL)
            && bindings::irq_fpu_usable()
        {
            let mut data = data;
            let mut nblocks = nblocks;
            loop {
                /* Allow rescheduling every 4 KiB. */
                let n = core::cmp::min(nblocks, 4096 / GHASH_BLOCK_SIZE);

                kernel_fpu_begin();
                ghash_blocks_pclmul(
                    acc,
                    core::ptr::addr_of!((*key).h),
                    data,
                    n,
                );
                bindings::kernel_fpu_end();
                data = data.add(n * GHASH_BLOCK_SIZE);
                nblocks = nblocks.wrapping_sub(n);
                if nblocks == 0 {
                    break;
                }
            }
        } else {
            ghash_blocks_generic(acc, core::ptr::addr_of!((*key).h), data, nblocks);
        }
    }
}

/// x86 `polyval_blocks_arch()` composition.
///
/// # Safety
/// Upstream block-loop contract; `nblocks >= 1`.
#[cfg(all(CONFIG_CRYPTO_LIB_GF128HASH_ARCH, CONFIG_X86))]
unsafe fn polyval_blocks_arch(
    acc: *mut polyval_elem,
    key: *const polyval_key,
    data: *const u8,
    nblocks: usize,
) {
    // SAFETY: the caller guarantees the key, accumulator, and data blocks.
    unsafe {
        if static_branch_likely_false_key!(HAVE_PCLMUL_AVX)
            && bindings::irq_fpu_usable()
        {
            let mut data = data;
            let mut nblocks = nblocks;
            loop {
                /* Allow rescheduling every 4 KiB. */
                let n = core::cmp::min(nblocks, 4096 / POLYVAL_BLOCK_SIZE);

                kernel_fpu_begin();
                polyval_blocks_pclmul_avx(acc, key, data, n);
                bindings::kernel_fpu_end();
                data = data.add(n * POLYVAL_BLOCK_SIZE);
                nblocks = nblocks.wrapping_sub(n);
                if nblocks == 0 {
                    break;
                }
            }
        } else {
            polyval_blocks_generic(
                acc,
                core::ptr::addr_of!((*key).h_powers[NUM_H_POWERS - 1]),
                data,
                nblocks,
            );
        }
    }
}

/// x86 architecture init: enable the PCLMULQDQ and AVX static keys according
/// to the boot CPU feature words.
#[cfg(all(CONFIG_CRYPTO_LIB_GF128HASH_ARCH, CONFIG_X86))]
unsafe fn gf128hash_mod_init_arch() {
    // SAFETY: both static keys are valid writable objects. boot_cpu_has reads
    // the immutable-after-boot capability words.
    unsafe {
        if boot_cpu_has(bindings::X86_FEATURE_PCLMULQDQ) {
            static_branch_enable_false(core::ptr::addr_of_mut!(HAVE_PCLMUL));
            if boot_cpu_has(bindings::X86_FEATURE_AVX) {
                static_branch_enable_false(core::ptr::addr_of_mut!(HAVE_PCLMUL_AVX));
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Public library API and dispatch wrappers.
// ---------------------------------------------------------------------------

/// Prepare a GHASH key.
///
/// # Safety
/// Upstream contract: `key` must be valid and writable, and `raw_key` must be
/// readable for 16 bytes.
#[no_mangle]
pub unsafe extern "C" fn ghash_preparekey(key: *mut ghash_key, raw_key: *const u8) {
    // SAFETY: the caller provides valid objects. x86 has no
    // ghash_preparekey_arch override, so this is always the generic conversion
    // in the migration configuration.
    unsafe {
        ghash_key_to_polyval(raw_key, core::ptr::addr_of_mut!((*key).h));
    }
}
kernel::export_c_symbol_gpl!(ghash_preparekey);

#[inline(always)]
unsafe fn ghash_mul(ctx: *mut ghash_ctx) {
    #[cfg(all(CONFIG_CRYPTO_LIB_GF128HASH_ARCH, CONFIG_X86))]
    // SAFETY: the context and key are valid per the streaming API contract.
    unsafe {
        ghash_mul_arch(
            core::ptr::addr_of_mut!((*ctx).acc),
            (*ctx).key,
        );
    }

    #[cfg(not(all(CONFIG_CRYPTO_LIB_GF128HASH_ARCH, CONFIG_X86)))]
    // SAFETY: the context and key are valid per the streaming API contract.
    unsafe {
        polyval_mul_generic_impl(
            core::ptr::addr_of_mut!((*ctx).acc),
            core::ptr::addr_of!((*(*ctx).key).h),
        );
    }
}

/// Dispatch the GHASH block loop. `nblocks` is always at least one.
#[inline(always)]
unsafe fn ghash_blocks(ctx: *mut ghash_ctx, data: *const u8, nblocks: usize) {
    #[cfg(all(CONFIG_CRYPTO_LIB_GF128HASH_ARCH, CONFIG_X86))]
    // SAFETY: the context, key, and data blocks satisfy the upstream contract.
    unsafe {
        ghash_blocks_arch(
            core::ptr::addr_of_mut!((*ctx).acc),
            (*ctx).key,
            data,
            nblocks,
        );
    }

    #[cfg(not(all(CONFIG_CRYPTO_LIB_GF128HASH_ARCH, CONFIG_X86)))]
    // SAFETY: the context, key, and data blocks satisfy the upstream contract.
    unsafe {
        ghash_blocks_generic(
            core::ptr::addr_of_mut!((*ctx).acc),
            core::ptr::addr_of!((*(*ctx).key).h),
            data,
            nblocks,
        );
    }
}

/// Update a GHASH context with message data.
///
/// # Safety
/// Upstream contract: `ctx` must be initialized and `data` readable for `len`
/// bytes.
#[no_mangle]
pub unsafe extern "C" fn ghash_update(ctx: *mut ghash_ctx, data: *const u8, len: usize) {
    let mut data = data;
    let mut len = len;

    // SAFETY: the context and input buffer are valid per the upstream API.
    unsafe {
        if (*ctx).partial != 0 {
            let n = core::cmp::min(len, GHASH_BLOCK_SIZE.wrapping_sub((*ctx).partial));
            len = len.wrapping_sub(n);

            let mut count = n;
            while count != 0 {
                let partial = (*ctx).partial;
                let byte = *data;
                *elem_bytes(ctx_elem_acc_mut(ctx)).add(GHASH_BLOCK_SIZE.wrapping_sub(1).wrapping_sub(partial)) ^= byte;
                (*ctx).partial = partial.wrapping_add(1);
                data = data.add(1);
                count = count.wrapping_sub(1);
            }
            if (*ctx).partial < GHASH_BLOCK_SIZE {
                return;
            }
            ghash_mul(ctx);
        }

        if len >= GHASH_BLOCK_SIZE {
            let nblocks = len / GHASH_BLOCK_SIZE;

            ghash_blocks(ctx, data, nblocks);
            data = data.add(len & !(GHASH_BLOCK_SIZE - 1));
            len &= GHASH_BLOCK_SIZE - 1;
        }

        let mut i = 0usize;
        while i < len {
            let byte = *data.add(i);
            *elem_bytes(ctx_elem_acc_mut(ctx)).add(GHASH_BLOCK_SIZE.wrapping_sub(1).wrapping_sub(i)) ^= byte;
            i = i.wrapping_add(1);
        }
        (*ctx).partial = len;
    }
}
kernel::export_c_symbol_gpl!(ghash_update);

/// Finish a GHASH computation and zeroize the context.
///
/// # Safety
/// Upstream contract: `ctx` must be initialized and `out` writable for 16
/// bytes.
#[no_mangle]
pub unsafe extern "C" fn ghash_final(ctx: *mut ghash_ctx, out: *mut u8) {
    // SAFETY: the context and output block satisfy the upstream API contract.
    unsafe {
        if (*ctx).partial != 0 {
            ghash_mul(ctx);
        }
        polyval_acc_to_ghash(core::ptr::addr_of!((*ctx).acc), out);
        memzero_explicit(ctx as *mut u8, core::mem::size_of::<ghash_ctx>());
    }
}
kernel::export_c_symbol_gpl!(ghash_final);

/// Prepare a POLYVAL key.
///
/// # Safety
/// Upstream contract: `key` must be valid and writable, and `raw_key` readable
/// for 16 bytes.
#[no_mangle]
pub unsafe extern "C" fn polyval_preparekey(key: *mut polyval_key, raw_key: *const u8) {
    #[cfg(all(CONFIG_CRYPTO_LIB_GF128HASH_ARCH, CONFIG_X86))]
    // SAFETY: the caller provides valid objects.
    unsafe {
        polyval_preparekey_arch(key, raw_key);
    }

    #[cfg(not(all(CONFIG_CRYPTO_LIB_GF128HASH_ARCH, CONFIG_X86)))]
    // SAFETY: the caller provides valid non-overlapping objects.
    unsafe {
        copy16(elem_bytes(core::ptr::addr_of_mut!((*key).h)), raw_key);
    }
}
kernel::export_c_symbol_gpl!(polyval_preparekey);

#[inline(always)]
unsafe fn polyval_mul(ctx: *mut polyval_ctx) {
    #[cfg(all(CONFIG_CRYPTO_LIB_GF128HASH_ARCH, CONFIG_X86))]
    // SAFETY: the context and key are valid per the streaming API contract.
    unsafe {
        polyval_mul_arch(
            core::ptr::addr_of_mut!((*ctx).acc),
            (*ctx).key,
        );
    }

    #[cfg(not(all(CONFIG_CRYPTO_LIB_GF128HASH_ARCH, CONFIG_X86)))]
    // SAFETY: the context and key are valid per the streaming API contract.
    unsafe {
        polyval_mul_generic_impl(
            core::ptr::addr_of_mut!((*ctx).acc),
            core::ptr::addr_of!((*(*ctx).key).h),
        );
    }
}

/// Dispatch the POLYVAL block loop. `nblocks` is always at least one.
#[inline(always)]
unsafe fn polyval_blocks(ctx: *mut polyval_ctx, data: *const u8, nblocks: usize) {
    #[cfg(all(CONFIG_CRYPTO_LIB_GF128HASH_ARCH, CONFIG_X86))]
    // SAFETY: the context, key, and data blocks satisfy the upstream contract.
    unsafe {
        polyval_blocks_arch(
            core::ptr::addr_of_mut!((*ctx).acc),
            (*ctx).key,
            data,
            nblocks,
        );
    }

    #[cfg(not(all(CONFIG_CRYPTO_LIB_GF128HASH_ARCH, CONFIG_X86)))]
    // SAFETY: the context, key, and data blocks satisfy the upstream contract.
    unsafe {
        polyval_blocks_generic(
            core::ptr::addr_of_mut!((*ctx).acc),
            core::ptr::addr_of!((*(*ctx).key).h),
            data,
            nblocks,
        );
    }
}

/// Return the mutable accumulator of a GHASH context.
///
/// # Safety
/// The context pointer must be valid and writable.
#[inline(always)]
unsafe fn ctx_elem_acc_mut(ctx: *mut ghash_ctx) -> *mut polyval_elem {
    // SAFETY: the caller established context validity.
    unsafe { core::ptr::addr_of_mut!((*ctx).acc) }
}

/// Return the mutable accumulator of a POLYVAL context.
///
/// # Safety
/// The context pointer must be valid and writable.
#[inline(always)]
unsafe fn pctx_elem_acc_mut(ctx: *mut polyval_ctx) -> *mut polyval_elem {
    // SAFETY: the caller established context validity.
    unsafe { core::ptr::addr_of_mut!((*ctx).acc) }
}

/// Update a POLYVAL context with message data.
///
/// # Safety
/// Upstream contract: `ctx` must be initialized and `data` readable for `len`
/// bytes.
#[no_mangle]
pub unsafe extern "C" fn polyval_update(ctx: *mut polyval_ctx, data: *const u8, len: usize) {
    let mut data = data;
    let mut len = len;

    // SAFETY: the context and input buffer are valid per the upstream API.
    unsafe {
        if (*ctx).partial != 0 {
            let n = core::cmp::min(len, POLYVAL_BLOCK_SIZE.wrapping_sub((*ctx).partial));
            len = len.wrapping_sub(n);

            let mut count = n;
            while count != 0 {
                let partial = (*ctx).partial;
                let byte = *data;
                *elem_bytes(pctx_elem_acc_mut(ctx)).add(partial) ^= byte;
                (*ctx).partial = partial.wrapping_add(1);
                data = data.add(1);
                count = count.wrapping_sub(1);
            }
            if (*ctx).partial < POLYVAL_BLOCK_SIZE {
                return;
            }
            polyval_mul(ctx);
        }

        if len >= POLYVAL_BLOCK_SIZE {
            let nblocks = len / POLYVAL_BLOCK_SIZE;

            polyval_blocks(ctx, data, nblocks);
            data = data.add(len & !(POLYVAL_BLOCK_SIZE - 1));
            len &= POLYVAL_BLOCK_SIZE - 1;
        }

        let mut i = 0usize;
        while i < len {
            let byte = *data.add(i);
            *elem_bytes(pctx_elem_acc_mut(ctx)).add(i) ^= byte;
            i = i.wrapping_add(1);
        }
        (*ctx).partial = len;
    }
}
kernel::export_c_symbol_gpl!(polyval_update);

/// Finish a POLYVAL computation and zeroize the context.
///
/// # Safety
/// Upstream contract: `ctx` must be initialized and `out` writable for 16
/// bytes.
#[no_mangle]
pub unsafe extern "C" fn polyval_final(ctx: *mut polyval_ctx, out: *mut u8) {
    // SAFETY: the context and output block satisfy the upstream API contract.
    unsafe {
        if (*ctx).partial != 0 {
            polyval_mul(ctx);
        }
        copy16(out, core::ptr::addr_of!((*ctx).acc) as *const u8);
        memzero_explicit(ctx as *mut u8, core::mem::size_of::<polyval_ctx>());
    }
}
kernel::export_c_symbol_gpl!(polyval_final);

// ---------------------------------------------------------------------------
// Module initialization machinery and exact local-symbol interface.
// ---------------------------------------------------------------------------

/// `gf128hash_mod_init()` in `.init.text`, present because the x86 arch header
/// defines `gf128hash_mod_init_arch`.
#[cfg(all(CONFIG_CRYPTO_LIB_GF128HASH_ARCH, CONFIG_X86))]
#[link_section = ".init.text"]
#[inline(never)]
fn gf128hash_mod_init_impl() -> c_int {
    // SAFETY: architecture initialization touches only this unit's static keys
    // and the boot CPU feature words.
    unsafe {
        gf128hash_mod_init_arch();
    }
    0
}

/// Empty module exit function in `.exit.text`.
#[cfg(all(CONFIG_CRYPTO_LIB_GF128HASH_ARCH, CONFIG_X86))]
#[link_section = ".exit.text"]
#[inline(never)]
fn gf128hash_mod_exit_impl() {}

#[cfg(all(CONFIG_CRYPTO_LIB_GF128HASH_ARCH, CONFIG_X86))]
core::arch::global_asm!(
    // Upstream-local symbol names, aliased to the genuine Rust implementations.
    // The implementation symbols remain Rust-mangled; these aliases preserve
    // the C compilation unit's local interface without exporting the names.
    ".type clmul64,@function",
    ".set clmul64, {}",
    ".type polyval_mul_generic,@function",
    ".set polyval_mul_generic, {}",
    ".type polyval_mul_x86,@function",
    ".set polyval_mul_x86, {}",
    ".type gf128hash_mod_init,@function",
    ".set gf128hash_mod_init, {}",
    ".type gf128hash_mod_exit,@function",
    ".set gf128hash_mod_exit, {}",
    ".type have_pclmul,@object",
    ".set have_pclmul, {}",
    ".type have_pclmul_avx,@object",
    ".set have_pclmul_avx, {}",
    sym clmul64_impl,
    sym polyval_mul_generic_impl,
    sym polyval_mul_x86_impl,
    sym gf128hash_mod_init_impl,
    sym gf128hash_mod_exit_impl,
    sym HAVE_PCLMUL,
    sym HAVE_PCLMUL_AVX,
);

/* subsys_initcall(): 32-bit PC-relative initcall entry on x86-64. The symbol
 * number is upstream's expansion-order-dependent __COUNTER__ value; it differs
 * between the migration and allyes configurations. */
#[cfg(all(
    CONFIG_CRYPTO_LIB_GF128HASH_ARCH,
    CONFIG_X86,
    not(CONFIG_JUMP_LABEL)
))]
core::arch::global_asm!(
    ".pushsection .initcall4.init,\"a\",@progbits",
    "__initcall__kmod_libgf128hash__231_425_gf128hash_mod_init4:",
    ".long gf128hash_mod_init - .",
    ".popsection",
);

#[cfg(all(
    CONFIG_CRYPTO_LIB_GF128HASH_ARCH,
    CONFIG_X86,
    CONFIG_JUMP_LABEL
))]
core::arch::global_asm!(
    ".pushsection .initcall4.init,\"a\",@progbits",
    "__initcall__kmod_libgf128hash__781_425_gf128hash_mod_init4:",
    ".long gf128hash_mod_init - .",
    ".popsection",
);

#[cfg(all(
    CONFIG_CRYPTO_LIB_GF128HASH_ARCH,
    CONFIG_X86,
    CONFIG_JUMP_LABEL
))]
core::arch::global_asm!(
    // With jump labels the upstream compilation keeps this static-inline
    // helper outlined as a local symbol.
    ".type polyval_preparekey_arch,@function",
    ".set polyval_preparekey_arch, {}",
    sym polyval_preparekey_arch,
);

#[cfg(not(all(CONFIG_CRYPTO_LIB_GF128HASH_ARCH, CONFIG_X86)))]
core::arch::global_asm!(
    ".type clmul64,@function",
    ".set clmul64, {}",
    ".type polyval_mul_generic,@function",
    ".set polyval_mul_generic, {}",
    sym clmul64_impl,
    sym polyval_mul_generic_impl,
);

const MODINFO_LEN: usize = 140;

const fn build_modinfo() -> [u8; MODINFO_LEN] {
    let license = b"libgf128hash.license=GPL\0";
    let file = b"libgf128hash.file=lib/crypto/libgf128hash\0";
    let description =
        b"libgf128hash.description=GF(2^128) polynomial hashing: GHASH and POLYVAL\0";
    let mut out = [0u8; MODINFO_LEN];
    let mut pos = 0usize;
    let mut i = 0usize;
    while i < license.len() {
        out[pos] = license[i];
        pos += 1;
        i += 1;
    }
    i = 0;
    while i < file.len() {
        out[pos] = file[i];
        pos += 1;
        i += 1;
    }
    i = 0;
    while i < description.len() {
        out[pos] = description[i];
        pos += 1;
        i += 1;
    }
    out
}

const _: () = assert!(build_modinfo()[MODINFO_LEN - 1] == 0);

/// Module metadata emitted exactly as upstream `MODULE_DESCRIPTION()` and
/// `MODULE_LICENSE()` plus kbuild's file record.
#[used]
#[link_section = ".modinfo"]
static MODINFO: [u8; MODINFO_LEN] = build_modinfo();

// ---------------------------------------------------------------------------
// KUnit validation.
// ---------------------------------------------------------------------------

#[kunit_tests(gf128hash_rust)]
mod tests {
    use super::*;

    fn zero_elem() -> polyval_elem {
        // SAFETY: all-zero is a valid bit pattern for both union views of a
        // field element.
        unsafe { core::mem::zeroed() }
    }

    fn polyval_ctx_zero(key: *const polyval_key) -> polyval_ctx {
        polyval_ctx {
            key,
            acc: zero_elem(),
            partial: 0,
        }
    }

    fn ghash_ctx_zero(key: *const ghash_key) -> ghash_ctx {
        ghash_ctx {
            key,
            acc: zero_elem(),
            partial: 0,
        }
    }

    fn object_bytes<T>(obj: *const T) -> [u8; 32] {
        let mut bytes = [0u8; 32];
        // SAFETY: callers pass only the 32-byte context objects used in these
        // tests, and the destination does not overlap the source.
        unsafe {
            core::ptr::copy_nonoverlapping(obj as *const u8, bytes.as_mut_ptr(), 32);
        }
        bytes
    }

    const GHASH_LONG_LEN: usize = 4160;
    const UPSTREAM_SHORT_LEN: usize = 49;

    const UPSTREAM_RAW_KEY: [u8; 16] = [
        0xce, 0x2e, 0xfa, 0x8a, 0x48, 0x02, 0xb6, 0xf4,
        0xbf, 0x0e, 0x7e, 0x6f, 0xde, 0xc7, 0x66, 0x41,
    ];

    const fn upstream_lcg_bytes<const N: usize>() -> [u8; N] {
        let mut out = [0u8; N];
        let mut seed = N as u64;
        let mut i = 0usize;
        while i < N {
            seed = seed
                .wrapping_mul(25214903917)
                .wrapping_add(11)
                & ((1u64 << 48) - 1);
            out[i] = (seed >> 16) as u8;
            i += 1;
        }
        out
    }

    /* Deterministic upstream test input for data_len=4160. Keeping it in
     * rodata avoids a 4 KiB kernel-stack allocation while still presenting a
     * single contiguous input that crosses the x86 implementation's 4 KiB FPU
     * chunk boundary (256 blocks, then four blocks). */
    static GHASH_LONG_DATA: [u8; GHASH_LONG_LEN] = upstream_lcg_bytes::<GHASH_LONG_LEN>();
    static UPSTREAM_SHORT_DATA: [u8; UPSTREAM_SHORT_LEN] =
        upstream_lcg_bytes::<UPSTREAM_SHORT_LEN>();

    #[test]
    fn polyval_mul_generic_allones_regression() {
        let mut a = polyval_elem {
            lanes: polyval_elem_lanes {
                lo: u64::MAX,
                hi: u64::MAX,
            },
        };
        let b = polyval_elem {
            lanes: polyval_elem_lanes {
                lo: u64::MAX,
                hi: u64::MAX,
            },
        };

        // SAFETY: both stack objects are valid for the duration of the call.
        unsafe {
            polyval_mul_generic_impl(
                core::ptr::addr_of_mut!(a),
                core::ptr::addr_of!(b),
            );
            assert_eq!(a.lanes.lo, 0x5555555555555555);
            assert_eq!(a.lanes.hi, 0x7a01555555555555);
        }
    }

    #[test]
    fn polyval_rfc8452_vector_split_updates() {
        let raw_key: [u8; 16] = [
            0x31, 0x07, 0x28, 0xd9, 0x91, 0x1f, 0x1f, 0x38,
            0x37, 0xb2, 0x43, 0x16, 0xc3, 0xfa, 0xb9, 0xa0,
        ];
        let data: [u8; 48] = [
            0x65, 0x78, 0x61, 0x6d, 0x70, 0x6c, 0x65, 0x00,
            0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x48, 0x65, 0x6c, 0x6c, 0x6f, 0x20, 0x77, 0x6f,
            0x72, 0x6c, 0x64, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x38, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x58, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        ];
        let expected: [u8; 16] = [
            0xad, 0x7f, 0xcf, 0x0b, 0x51, 0x69, 0x85, 0x16,
            0x62, 0x67, 0x2f, 0x3c, 0x5f, 0x95, 0x13, 0x8f,
        ];
        let mut out = [0u8; 16];

        // SAFETY: the key is zeroed before preparation and all stack objects
        // outlive the streaming context. Split sizes exercise partial-block
        // carry-over and final padding.
        unsafe {
            let mut key: polyval_key = core::mem::zeroed();
            polyval_preparekey(core::ptr::addr_of_mut!(key), raw_key.as_ptr());
            let mut ctx = polyval_ctx_zero(core::ptr::addr_of!(key));
            polyval_update(core::ptr::addr_of_mut!(ctx), data.as_ptr(), 7);
            polyval_update(
                core::ptr::addr_of_mut!(ctx),
                data.as_ptr().add(7),
                19,
            );
            polyval_update(
                core::ptr::addr_of_mut!(ctx),
                data.as_ptr().add(26),
                22,
            );
            polyval_final(core::ptr::addr_of_mut!(ctx), out.as_mut_ptr());
            assert_eq!(out, expected);
            assert_eq!(object_bytes(core::ptr::addr_of!(ctx)), [0u8; 32]);
        }
    }

    #[cfg(all(
        CONFIG_CRYPTO_LIB_GF128HASH_ARCH,
        any(CONFIG_ARM64, CONFIG_X86)
    ))]
    #[test]
    fn polyval_preparekey_computes_expected_h_powers() {
        let raw_key: [u8; 16] = [
            0x31, 0x07, 0x28, 0xd9, 0x91, 0x1f, 0x1f, 0x38,
            0x37, 0xb2, 0x43, 0x16, 0xc3, 0xfa, 0xb9, 0xa0,
        ];
        let expected_h2: [u8; 16] = [
            0xde, 0xe9, 0x1e, 0xc5, 0x7d, 0x55, 0x07, 0xae,
            0x46, 0x4b, 0xec, 0x3e, 0xe9, 0xc4, 0xbe, 0xd0,
        ];
        let expected_h3: [u8; 16] = [
            0x4f, 0x21, 0xef, 0x34, 0x78, 0x15, 0x96, 0xb2,
            0xdf, 0x1b, 0xcf, 0xad, 0xc4, 0xa3, 0x6d, 0x2d,
        ];
        let expected_h8: [u8; 16] = [
            0xbb, 0x3b, 0xf0, 0xe2, 0x7b, 0xef, 0x71, 0x6b,
            0x4f, 0x90, 0x01, 0x60, 0xdc, 0x64, 0x33, 0x1e,
        ];

        // SAFETY: the key object is valid and fully overwritten by key
        // preparation before its byte-view union fields are read.
        unsafe {
            let mut key: polyval_key = core::mem::zeroed();
            polyval_preparekey(core::ptr::addr_of_mut!(key), raw_key.as_ptr());
            assert_eq!(key.h_powers[7].bytes, raw_key);
            assert_eq!(key.h_powers[6].bytes, expected_h2);
            assert_eq!(key.h_powers[5].bytes, expected_h3);
            assert_eq!(key.h_powers[0].bytes, expected_h8);
        }
    }

    #[test]
    fn ghash_preparekey_sign_extension_reduction_vector() {
        let raw_key = [0xffu8; 16];
        let expected: [u8; 16] = [
            0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
            0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x3d,
        ];

        // SAFETY: the key object is valid and fully overwritten by the key
        // preparation conversion before its byte-view union field is read.
        unsafe {
            let mut key: ghash_key = core::mem::zeroed();
            ghash_preparekey(core::ptr::addr_of_mut!(key), raw_key.as_ptr());
            assert_eq!(key.h.bytes, expected);
        }
    }

    #[test]
    fn upstream_49_byte_vectors_cover_final_padding() {
        /* Upstream generated vectors, key seed 16 and data seed 49. Unlike
         * the RFC POLYVAL vector, 49 is not a multiple of the block size, so
         * these exercise nonzero partial-block finalization independently. */
        let expected_ghash: [u8; 16] = [
            0x23, 0xf1, 0x05, 0xeb, 0x30, 0x40, 0xb9, 0x1d,
            0xe6, 0x35, 0x51, 0x4e, 0x0f, 0xc0, 0x1b, 0x9e,
        ];
        let expected_polyval: [u8; 16] = [
            0x91, 0xd3, 0xa9, 0x5c, 0x79, 0x3d, 0x6b, 0x84,
            0x99, 0x54, 0xa7, 0xb4, 0x06, 0x66, 0xfd, 0x1c,
        ];
        let mut ghash_out = [0u8; 16];
        let mut polyval_out = [0u8; 16];

        // SAFETY: all key/context objects are valid and independent, and the
        // static input is readable for exactly UPSTREAM_SHORT_LEN bytes.
        unsafe {
            let mut gkey: ghash_key = core::mem::zeroed();
            ghash_preparekey(
                core::ptr::addr_of_mut!(gkey),
                UPSTREAM_RAW_KEY.as_ptr(),
            );
            let mut gctx = ghash_ctx_zero(core::ptr::addr_of!(gkey));
            ghash_update(
                core::ptr::addr_of_mut!(gctx),
                UPSTREAM_SHORT_DATA.as_ptr(),
                UPSTREAM_SHORT_LEN,
            );
            ghash_final(core::ptr::addr_of_mut!(gctx), ghash_out.as_mut_ptr());

            let mut pkey: polyval_key = core::mem::zeroed();
            polyval_preparekey(
                core::ptr::addr_of_mut!(pkey),
                UPSTREAM_RAW_KEY.as_ptr(),
            );
            let mut pctx = polyval_ctx_zero(core::ptr::addr_of!(pkey));
            polyval_update(
                core::ptr::addr_of_mut!(pctx),
                UPSTREAM_SHORT_DATA.as_ptr(),
                UPSTREAM_SHORT_LEN,
            );
            polyval_final(core::ptr::addr_of_mut!(pctx), polyval_out.as_mut_ptr());

            assert_eq!(ghash_out, expected_ghash);
            assert_eq!(polyval_out, expected_polyval);
        }
    }

    #[test]
    fn ghash_upstream_4160_byte_vector_crosses_fpu_chunk() {
        /* Generated with the upstream KUnit linear congruential generator:
         * raw key seed 16, data seed 4160. The digest is the upstream
         * ghash-testvecs.h entry for data_len=4160. */
        let expected: [u8; 16] = [
            0x70, 0x5b, 0xe9, 0x17, 0xab, 0xd5, 0xa2, 0xee,
            0xcb, 0x39, 0xa4, 0x81, 0x2f, 0x41, 0x70, 0xae,
        ];
        let mut out = [0u8; 16];

        // SAFETY: the key and context are valid stack objects, and the static
        // contiguous input is readable for exactly GHASH_LONG_LEN bytes.
        unsafe {
            let mut key: ghash_key = core::mem::zeroed();
            ghash_preparekey(
                core::ptr::addr_of_mut!(key),
                UPSTREAM_RAW_KEY.as_ptr(),
            );
            let mut ctx = ghash_ctx_zero(core::ptr::addr_of!(key));
            ghash_update(
                core::ptr::addr_of_mut!(ctx),
                GHASH_LONG_DATA.as_ptr(),
                GHASH_LONG_LEN,
            );
            ghash_final(core::ptr::addr_of_mut!(ctx), out.as_mut_ptr());
            assert_eq!(out, expected);
            assert_eq!(object_bytes(core::ptr::addr_of!(ctx)), [0u8; 32]);
        }
    }

    #[test]
    fn ghash_nist_one_block_vector_split_updates() {
        let raw_key: [u8; 16] = [
            0x66, 0xe9, 0x4b, 0xd4, 0xef, 0x8a, 0x2c, 0x3b,
            0x88, 0x4c, 0xfa, 0x59, 0xca, 0x34, 0x2b, 0x2e,
        ];
        let data: [u8; 16] = [
            0x03, 0x88, 0xda, 0xce, 0x60, 0xb6, 0xa3, 0x92,
            0xf3, 0x28, 0xc2, 0xb9, 0x71, 0xb2, 0xfe, 0x78,
        ];
        let expected: [u8; 16] = [
            0x5e, 0x2e, 0xc7, 0x46, 0x91, 0x70, 0x62, 0x88,
            0x2c, 0x85, 0xb0, 0x68, 0x53, 0x53, 0xde, 0xb7,
        ];
        let mut out = [0u8; 16];

        // SAFETY: the key and context are valid stack objects. The 5+11 split
        // exercises GHASH's reversed-byte partial-block accumulation.
        unsafe {
            let mut key: ghash_key = core::mem::zeroed();
            ghash_preparekey(core::ptr::addr_of_mut!(key), raw_key.as_ptr());
            let mut ctx = ghash_ctx_zero(core::ptr::addr_of!(key));
            ghash_update(core::ptr::addr_of_mut!(ctx), data.as_ptr(), 5);
            ghash_update(
                core::ptr::addr_of_mut!(ctx),
                data.as_ptr().add(5),
                11,
            );
            ghash_final(core::ptr::addr_of_mut!(ctx), out.as_mut_ptr());
            assert_eq!(out, expected);
            assert_eq!(object_bytes(core::ptr::addr_of!(ctx)), [0u8; 32]);
        }
    }

    #[test]
    fn streaming_matches_one_shot_for_crossing_blocks() {
        let raw_key = [0xa5u8; 16];
        let mut data = [0u8; 67];
        let mut i = 0usize;
        while i < data.len() {
            data[i] = (i as u8).wrapping_mul(37).wrapping_add(11);
            i += 1;
        }
        let mut one_shot = [0u8; 16];
        let mut streamed = [0u8; 16];

        // SAFETY: two independent key/context pairs are valid throughout. The
        // streamed sequence crosses a block boundary twice.
        unsafe {
            let mut key1: polyval_key = core::mem::zeroed();
            let mut key2: polyval_key = core::mem::zeroed();
            polyval_preparekey(core::ptr::addr_of_mut!(key1), raw_key.as_ptr());
            polyval_preparekey(core::ptr::addr_of_mut!(key2), raw_key.as_ptr());

            let mut ctx1 = polyval_ctx_zero(core::ptr::addr_of!(key1));
            polyval_update(core::ptr::addr_of_mut!(ctx1), data.as_ptr(), data.len());
            polyval_final(core::ptr::addr_of_mut!(ctx1), one_shot.as_mut_ptr());

            let mut ctx2 = polyval_ctx_zero(core::ptr::addr_of!(key2));
            polyval_update(core::ptr::addr_of_mut!(ctx2), data.as_ptr(), 3);
            polyval_update(
                core::ptr::addr_of_mut!(ctx2),
                data.as_ptr().add(3),
                31,
            );
            polyval_update(
                core::ptr::addr_of_mut!(ctx2),
                data.as_ptr().add(34),
                33,
            );
            polyval_final(core::ptr::addr_of_mut!(ctx2), streamed.as_mut_ptr());
            assert_eq!(streamed, one_shot);
            assert_ne!(streamed, [0u8; 16]);
        }
    }
}
