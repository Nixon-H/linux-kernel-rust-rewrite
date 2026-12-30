// SPDX-License-Identifier: (GPL-2.0-only OR BSD-3-Clause)
//! Genuine source-level Rust port of Linux 7.3.7 `lib/xxhash.c`.
//!
//! Pure zero-extern computational unit in the active x86-64 configuration.
//! x86 is little-endian with efficient unaligned access, so upstream's
//! `get_unaligned_le32`/`get_unaligned_le64` are unaligned machine loads.
//! All additions and multiplications are explicitly wrapping because kernel
//! rustc is invoked with overflow checks while the C arithmetic domain is
//! unsigned modulo arithmetic.  Rotations are exact machine rotates.
//!
//! Upstream's variable-length tail copies compile to `rep movsb` in the
//! oracle; the same instruction composition is used here rather than a byte
//! loop or a `memcpy` extern that the oracle does not reference.  The
//! zero-length and arbitrary-address cases have the same no-fault behavior as
//! the architectural instruction.  Fixed-size state moves are exact width
//! stores.  `xxh64_merge_round` is an oracle-local exact-name helper emitted
//! here and localized by the generated objcopy machinery.
//!
//! The `.modinfo` records are upstream's own module metadata for this unit
//! (`MODULE_LICENSE("Dual BSD/GPL")`/`MODULE_DESCRIPTION("xxHash")` plus the
//! file record); no `module!` glue is introduced because upstream has no
//! module init/exit.  Compiler-generated `.discard.addressable` export
//! metadata in the C oracle is dead link-discarded data and is intentionally
//! not reproduced.

use kernel::bindings;
use kernel::ffi::{c_int, c_void};
use kernel::prelude::*;

const _: () = assert!(core::mem::size_of::<bindings::xxh64_state>() == 80);
const _: () = assert!(core::mem::align_of::<bindings::xxh64_state>() == 8);
const _: () = assert!(core::mem::offset_of!(bindings::xxh64_state, total_len) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::xxh64_state, v1) == 8);
const _: () = assert!(core::mem::offset_of!(bindings::xxh64_state, v2) == 16);
const _: () = assert!(core::mem::offset_of!(bindings::xxh64_state, v3) == 24);
const _: () = assert!(core::mem::offset_of!(bindings::xxh64_state, v4) == 32);
const _: () = assert!(core::mem::offset_of!(bindings::xxh64_state, mem64) == 40);
const _: () = assert!(core::mem::offset_of!(bindings::xxh64_state, memsize) == 72);
const _: () = assert!(core::mem::size_of::<u32>() == 4);
const _: () = assert!(core::mem::size_of::<u64>() == 8);
const _: () = assert!(core::mem::size_of::<usize>() == 8);

const EINVAL: c_int = 22;

const PRIME32_1: u32 = 2654435761;
const PRIME32_2: u32 = 2246822519;
const PRIME32_3: u32 = 3266489917;
const PRIME32_4: u32 = 668265263;
const PRIME32_5: u32 = 374761393;

const PRIME64_1: u64 = 11400714785074694791;
const PRIME64_2: u64 = 14029467366897019727;
const PRIME64_3: u64 = 1609587929392839161;
const PRIME64_4: u64 = 9650029242287828579;
const PRIME64_5: u64 = 2870177450012600261;

/// Upstream `xxh32_round`: one multiply-rotate-multiply step.
#[inline(always)]
fn xxh32_round(seed: u32, input: u32) -> u32 {
    seed.wrapping_add(input.wrapping_mul(PRIME32_2))
        .rotate_left(13)
        .wrapping_mul(PRIME32_1)
}

/// Upstream `xxh64_round`: one multiply-rotate-multiply step.
#[inline(always)]
fn xxh64_round(acc: u64, input: u64) -> u64 {
    acc.wrapping_add(input.wrapping_mul(PRIME64_2))
        .rotate_left(31)
        .wrapping_mul(PRIME64_1)
}

/// Upstream `xxh64_merge_round`, an oracle-local exact-name function.
///
/// # Safety
///
/// Pure arithmetic; the unsafe edge exists only so the exact-name symbol
/// composition matches the oracle calling convention surface.
#[inline(never)]
#[export_name = "xxh64_merge_round"]
unsafe extern "C" fn xxh64_merge_round(mut acc: u64, val: u64) -> u64 {
    let val = xxh64_round(0, val);
    acc ^= val;
    acc = acc.wrapping_mul(PRIME64_1).wrapping_add(PRIME64_4);
    acc
}

/// Read an unaligned little-endian u32, upstream's `get_unaligned_le32`.
///
/// # Safety
///
/// `p` must reference four readable bytes.
#[inline(always)]
unsafe fn load_le32(p: *const u8) -> u32 {
    // SAFETY: the caller contract covers four readable bytes; x86 performs
    // the unaligned load directly and is little-endian.
    u32::from_le(unsafe { core::ptr::read_unaligned(p.cast::<u32>()) })
}

/// Read an unaligned little-endian u64, upstream's `get_unaligned_le64`.
///
/// # Safety
///
/// `p` must reference eight readable bytes.
#[inline(always)]
unsafe fn load_le64(p: *const u8) -> u64 {
    // SAFETY: the caller contract covers eight readable bytes; x86 performs
    // the unaligned load directly and is little-endian.
    u64::from_le(unsafe { core::ptr::read_unaligned(p.cast::<u64>()) })
}

/// x86 variable-length copy, exactly the oracle's inlined `rep movsb`.
///
/// The architectural instruction copies forward byte-wise with the direction
/// flag clear (the kernel's ABI guarantee) and performs no access at all for
/// a zero count, matching upstream's memcpy call sites bit for bit including
/// their no-overlap contract.
///
/// # Safety
///
/// Upstream memcpy contract: the regions are valid for `n` bytes and do not
/// overlap.
#[inline(always)]
unsafe fn rep_movsb(dst: *mut u8, src: *const u8, n: usize) {
    // SAFETY: the caller upholds the upstream memcpy memory contract.  This
    // is the exact copy engine the oracle emits for these call sites, not a
    // helper substitute.
    unsafe {
        core::arch::asm!(
            "rep movsb",
            inout("rdi") dst => _,
            inout("rsi") src => _,
            inout("rcx") n => _,
            options(att_syntax, nostack),
        );
    }
}

/// Compute the 32-bit xxHash of a buffer.
///
/// # Safety
///
/// Upstream C ABI contract: `input` references `len` readable bytes.
#[inline(never)]
#[export]
pub unsafe extern "C" fn xxh32(input: *const c_void, len: usize, seed: u32) -> u32 {
    let mut p = input.cast::<u8>();
    // `p + len` is the machine byte-end pointer arithmetic of upstream.
    let b_end = p.wrapping_add(len);
    let mut h32: u32;

    if len >= 16 {
        let limit = b_end.wrapping_sub(16);
        let mut v1 = seed.wrapping_add(PRIME32_1).wrapping_add(PRIME32_2);
        let mut v2 = seed.wrapping_add(PRIME32_2);
        let mut v3 = seed.wrapping_add(0);
        let mut v4 = seed.wrapping_sub(PRIME32_1);

        loop {
            // SAFETY: the loop invariant keeps sixteen readable bytes ahead
            // of p within the input contract.
            unsafe {
                v1 = xxh32_round(v1, load_le32(p));
                p = p.wrapping_add(4);
                v2 = xxh32_round(v2, load_le32(p));
                p = p.wrapping_add(4);
                v3 = xxh32_round(v3, load_le32(p));
                p = p.wrapping_add(4);
                v4 = xxh32_round(v4, load_le32(p));
                p = p.wrapping_add(4);
            }
            if p > limit {
                break;
            }
        }

        h32 = v1
            .rotate_left(1)
            .wrapping_add(v2.rotate_left(7))
            .wrapping_add(v3.rotate_left(12))
            .wrapping_add(v4.rotate_left(18));
    } else {
        h32 = seed.wrapping_add(PRIME32_5);
    }

    h32 = h32.wrapping_add(len as u32);

    // `p + 4 <= b_end` in upstream machine byte-pointer arithmetic.
    while p.wrapping_add(4) <= b_end {
        // SAFETY: the comparison covers four readable bytes.
        let v = unsafe { load_le32(p) };
        h32 = h32.wrapping_add(v.wrapping_mul(PRIME32_3));
        h32 = h32.rotate_left(17).wrapping_mul(PRIME32_4);
        p = p.wrapping_add(4);
    }

    while p < b_end {
        // SAFETY: the comparison covers one readable byte.
        let b = unsafe { core::ptr::read(p) };
        h32 = h32.wrapping_add((b as u32).wrapping_mul(PRIME32_5));
        h32 = h32.rotate_left(11).wrapping_mul(PRIME32_1);
        p = p.wrapping_add(1);
    }

    h32 ^= h32 >> 15;
    h32 = h32.wrapping_mul(PRIME32_2);
    h32 ^= h32 >> 13;
    h32 = h32.wrapping_mul(PRIME32_3);
    h32 ^= h32 >> 16;

    h32
}

/// Compute the 64-bit xxHash of a buffer.
///
/// # Safety
///
/// Upstream C ABI contract: `input` references `len` readable bytes.
#[inline(never)]
#[export]
pub unsafe extern "C" fn xxh64(input: *const c_void, len: usize, seed: u64) -> u64 {
    let mut p = input.cast::<u8>();
    let b_end = p.wrapping_add(len);
    let mut h64: u64;

    if len >= 32 {
        let limit = b_end.wrapping_sub(32);
        let mut v1 = seed.wrapping_add(PRIME64_1).wrapping_add(PRIME64_2);
        let mut v2 = seed.wrapping_add(PRIME64_2);
        let mut v3 = seed.wrapping_add(0);
        let mut v4 = seed.wrapping_sub(PRIME64_1);

        loop {
            // SAFETY: the loop invariant keeps thirty-two readable bytes
            // ahead of p within the input contract.
            unsafe {
                v1 = xxh64_round(v1, load_le64(p));
                p = p.wrapping_add(8);
                v2 = xxh64_round(v2, load_le64(p));
                p = p.wrapping_add(8);
                v3 = xxh64_round(v3, load_le64(p));
                p = p.wrapping_add(8);
                v4 = xxh64_round(v4, load_le64(p));
                p = p.wrapping_add(8);
            }
            if p > limit {
                break;
            }
        }

        h64 = v1
            .rotate_left(1)
            .wrapping_add(v2.rotate_left(7))
            .wrapping_add(v3.rotate_left(12))
            .wrapping_add(v4.rotate_left(18));
        // SAFETY: pure arithmetic at the exact-name helper boundary.
        unsafe {
            h64 = xxh64_merge_round(h64, v1);
            h64 = xxh64_merge_round(h64, v2);
            h64 = xxh64_merge_round(h64, v3);
            h64 = xxh64_merge_round(h64, v4);
        }
    } else {
        h64 = seed.wrapping_add(PRIME64_5);
    }

    h64 = h64.wrapping_add(len as u64);

    while p.wrapping_add(8) <= b_end {
        // SAFETY: the comparison covers eight readable bytes.
        let k1 = unsafe { xxh64_round(0, load_le64(p)) };
        h64 ^= k1;
        h64 = h64
            .rotate_left(27)
            .wrapping_mul(PRIME64_1)
            .wrapping_add(PRIME64_4);
        p = p.wrapping_add(8);
    }

    if p.wrapping_add(4) <= b_end {
        // SAFETY: the comparison covers four readable bytes.
        let v = unsafe { load_le32(p) };
        h64 ^= (v as u64).wrapping_mul(PRIME64_1);
        h64 = h64
            .rotate_left(23)
            .wrapping_mul(PRIME64_2)
            .wrapping_add(PRIME64_3);
        p = p.wrapping_add(4);
    }

    while p < b_end {
        // SAFETY: the comparison covers one readable byte.
        let b = unsafe { core::ptr::read(p) };
        h64 ^= (b as u64).wrapping_mul(PRIME64_5);
        h64 = h64.rotate_left(11).wrapping_mul(PRIME64_1);
        p = p.wrapping_add(1);
    }

    avalanche64(h64)
}

/// Shared exact final avalanche of upstream `xxh64`/`xxh64_digest`.
#[inline(always)]
fn avalanche64(mut h64: u64) -> u64 {
    h64 ^= h64 >> 33;
    h64 = h64.wrapping_mul(PRIME64_2);
    h64 ^= h64 >> 29;
    h64 = h64.wrapping_mul(PRIME64_3);
    h64 ^= h64 >> 32;
    h64
}

/// Reset a streaming xxh64 state.
///
/// Upstream zeroes the entire local state object — including the struct
/// padding byte range — and copies the full 80-byte image into the caller's
/// object.  The final memory image is exactly: zero total_len, the four seed
/// accumulators, zeroed mem64, zero memsize, and zero trailing padding.  The
/// width stores below produce that exact image; layout is pinned by the
/// compile-time assertions at the top of this file.
///
/// # Safety
///
/// Upstream C ABI contract: `statePtr` references valid aligned writable
/// xxh64_state storage.
#[inline(never)]
#[export]
pub unsafe extern "C" fn xxh64_reset(state_ptr: *mut bindings::xxh64_state, seed: u64) {
    let v1 = seed.wrapping_add(PRIME64_1).wrapping_add(PRIME64_2);
    let v2 = seed.wrapping_add(PRIME64_2);
    let v3 = seed.wrapping_add(0);
    let v4 = seed.wrapping_sub(PRIME64_1);

    // SAFETY: the caller contract provides valid aligned state storage.  The
    // object is exactly eight-byte aligned and 80 bytes = ten qwords; these
    // stores write the exact upstream image, zero padding included.
    unsafe {
        let d = state_ptr.cast::<u64>();
        core::ptr::write(d, 0); // total_len
        core::ptr::write(d.wrapping_add(1), v1);
        core::ptr::write(d.wrapping_add(2), v2);
        core::ptr::write(d.wrapping_add(3), v3);
        core::ptr::write(d.wrapping_add(4), v4);
        core::ptr::write(d.wrapping_add(5), 0); // mem64[0]
        core::ptr::write(d.wrapping_add(6), 0); // mem64[1]
        core::ptr::write(d.wrapping_add(7), 0); // mem64[2]
        core::ptr::write(d.wrapping_add(8), 0); // mem64[3]
        core::ptr::write(d.wrapping_add(9), 0); // memsize + trailing padding
    }
}

/// Hash data into a streaming xxh64 state.
///
/// # Safety
///
/// Upstream C ABI contract: `state` references valid aligned xxh64_state
/// storage initialized by `xxh64_reset`, and `input` is either NULL (error
/// return) or references `len` readable bytes.
#[inline(never)]
#[export]
pub unsafe extern "C" fn xxh64_update(
    state: *mut bindings::xxh64_state,
    input: *const c_void,
    len: usize,
) -> c_int {
    let mut p = input.cast::<u8>();
    let b_end = p.wrapping_add(len);

    if input.is_null() {
        return -EINVAL;
    }

    // SAFETY: the caller contract provides valid state storage throughout.
    unsafe {
        (*state).total_len = (*state).total_len.wrapping_add(len as u64);
    }

    let memsize = unsafe { (*state).memsize };

    if (memsize as usize).wrapping_add(len) < 32 {
        // fill in tmp buffer
        // SAFETY: input/state storage contracts; the copy length is len and
        // mem64 has 32 bytes of capacity with memsize < 32 - len here.
        unsafe {
            rep_movsb(
                (core::ptr::addr_of_mut!((*state).mem64)).cast::<u8>().wrapping_add(memsize as usize),
                p,
                len,
            );
            (*state).memsize = (*state).memsize.wrapping_add(len as u32);
        }
        return 0;
    }

    if memsize != 0 {
        // tmp buffer is full after this fill: complete it and consume it.
        // SAFETY: 32 - memsize bytes are writable in mem64 and readable from
        // input under the caller contracts.
        unsafe {
            rep_movsb(
                (core::ptr::addr_of_mut!((*state).mem64)).cast::<u8>().wrapping_add(memsize as usize),
                p,
                (32u32).wrapping_sub(memsize) as usize,
            );
        }

        // SAFETY: mem64 now holds a complete 32-byte block inside the state
        // object.
        unsafe {
            let base = core::ptr::addr_of_mut!((*state).mem64).cast::<u8>();
            (*state).v1 = xxh64_round((*state).v1, load_le64(base));
            (*state).v2 = xxh64_round((*state).v2, load_le64(base.wrapping_add(8)));
            (*state).v3 = xxh64_round((*state).v3, load_le64(base.wrapping_add(16)));
            (*state).v4 = xxh64_round((*state).v4, load_le64(base.wrapping_add(24)));
        }

        p = p.wrapping_add((32u32).wrapping_sub(memsize) as usize);
        unsafe {
            (*state).memsize = 0;
        }
    }

    if p.wrapping_add(32) <= b_end {
        let limit = b_end.wrapping_sub(32);
        // SAFETY: state storage contract; v1..v4 are read once into locals
        // exactly as upstream and stored back after the loop.
        let (mut v1, mut v2, mut v3, mut v4) = unsafe { ((*state).v1, (*state).v2, (*state).v3, (*state).v4) };

        loop {
            // SAFETY: the loop invariant keeps thirty-two readable input
            // bytes ahead of p.
            unsafe {
                v1 = xxh64_round(v1, load_le64(p));
                p = p.wrapping_add(8);
                v2 = xxh64_round(v2, load_le64(p));
                p = p.wrapping_add(8);
                v3 = xxh64_round(v3, load_le64(p));
                p = p.wrapping_add(8);
                v4 = xxh64_round(v4, load_le64(p));
                p = p.wrapping_add(8);
            }
            if p > limit {
                break;
            }
        }

        // SAFETY: state storage contract.
        unsafe {
            (*state).v1 = v1;
            (*state).v2 = v2;
            (*state).v3 = v3;
            (*state).v4 = v4;
        }
    }

    if p < b_end {
        let tail = (b_end as usize).wrapping_sub(p as usize);
        // SAFETY: fewer than 32 bytes remain, so they fit mem64; input is
        // readable under the caller contract.
        unsafe {
            rep_movsb(core::ptr::addr_of_mut!((*state).mem64).cast::<u8>(), p, tail);
            (*state).memsize = tail as u32;
        }
    }

    0
}

/// Produce the current xxh64 hash of a streaming state.
///
/// # Safety
///
/// Upstream C ABI contract: `state` references valid aligned xxh64_state
/// storage initialized by `xxh64_reset`.
#[inline(never)]
#[export]
pub unsafe extern "C" fn xxh64_digest(state: *const bindings::xxh64_state) -> u64 {
    // SAFETY: the caller contract provides valid state storage.
    let (memsize, total_len) = unsafe { ((*state).memsize, (*state).total_len) };
    let mut p = unsafe { core::ptr::addr_of!((*state).mem64).cast::<u8>() };
    let b_end = p.wrapping_add(memsize as usize);
    let mut h64: u64;

    if total_len >= 32 {
        // SAFETY: state storage contract.
        let (v1, v2, v3, v4) = unsafe { ((*state).v1, (*state).v2, (*state).v3, (*state).v4) };

        h64 = v1
            .rotate_left(1)
            .wrapping_add(v2.rotate_left(7))
            .wrapping_add(v3.rotate_left(12))
            .wrapping_add(v4.rotate_left(18));
        // SAFETY: pure arithmetic at the exact-name helper boundary.
        unsafe {
            h64 = xxh64_merge_round(h64, v1);
            h64 = xxh64_merge_round(h64, v2);
            h64 = xxh64_merge_round(h64, v3);
            h64 = xxh64_merge_round(h64, v4);
        }
    } else {
        // v3 is seed + 0 in a reset state, exactly upstream's composition.
        h64 = unsafe { (*state).v3 }.wrapping_add(PRIME64_5);
    }

    h64 = h64.wrapping_add(total_len);

    while p.wrapping_add(8) <= b_end {
        // SAFETY: memsize bytes of mem64 are valid state storage and the
        // comparison covers eight of them.
        let k1 = unsafe { xxh64_round(0, load_le64(p)) };
        h64 ^= k1;
        h64 = h64
            .rotate_left(27)
            .wrapping_mul(PRIME64_1)
            .wrapping_add(PRIME64_4);
        p = p.wrapping_add(8);
    }

    if p.wrapping_add(4) <= b_end {
        // SAFETY: same state-storage contract for four bytes.
        let v = unsafe { load_le32(p) };
        h64 ^= (v as u64).wrapping_mul(PRIME64_1);
        h64 = h64
            .rotate_left(23)
            .wrapping_mul(PRIME64_2)
            .wrapping_add(PRIME64_3);
        p = p.wrapping_add(4);
    }

    while p < b_end {
        // SAFETY: same state-storage contract for one byte.
        let b = unsafe { core::ptr::read(p) };
        h64 ^= (b as u64).wrapping_mul(PRIME64_5);
        h64 = h64.rotate_left(11).wrapping_mul(PRIME64_1);
        p = p.wrapping_add(1);
    }

    avalanche64(h64)
}

// Upstream plain EXPORT_SYMBOL order, emitted as one assembly item because
// separate global_asm! items are not an ordering mechanism in LLVM
// integrated-assembler output: xxh32, xxh64, xxh64_reset, xxh64_update,
// xxh64_digest.  All five records carry empty license bytes.  This is link
// metadata, not translated control flow.
#[cfg(target_pointer_width = "64")]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_xxh32:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad xxh32",
    "__export_symbol_xxh64:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad xxh64",
    "__export_symbol_xxh64_reset:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad xxh64_reset",
    "__export_symbol_xxh64_update:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad xxh64_update",
    "__export_symbol_xxh64_digest:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad xxh64_digest",
    ".previous",
);

#[cfg(not(target_pointer_width = "64"))]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_xxh32:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long xxh32",
    "__export_symbol_xxh64:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long xxh64",
    "__export_symbol_xxh64_reset:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long xxh64_reset",
    "__export_symbol_xxh64_update:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long xxh64_update",
    "__export_symbol_xxh64_digest:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long xxh64_digest",
    ".previous",
);

// Upstream module metadata for this unit: MODULE_DESCRIPTION("xxHash"),
// MODULE_LICENSE("Dual BSD/GPL"), and the translation-unit file record, in
// the exact section byte order emitted in the oracle.  This is informational
// metadata, not module glue.
core::arch::global_asm!(
    ".section .modinfo, \"a\"",
    ".ascii \"xxhash.description=xxHash\\0\"",
    ".ascii \"xxhash.license=Dual BSD/GPL\\0\"",
    ".ascii \"xxhash.file=lib/xxhash\\0\"",
    ".previous",
);
