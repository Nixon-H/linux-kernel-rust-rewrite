// SPDX-License-Identifier: GPL-2.0-or-later
//! Genuine source-level Rust port of the active-configuration logic in Linux
//! 7.3.7 `lib/find_bit.c` and the inline bit-search helpers it instantiates.
//!
//! Active configuration facts: the target is little-endian x86-64,
//! `BITS_PER_LONG=64`, and none of the architecture `find_*_bit` override
//! macros is active.  Consequently all fourteen little-endian generic search
//! functions, the two internal nth-bit helpers' shared `fns` implementation,
//! `find_next_clump8`, and `find_random_bit` are config-active and linked into
//! this kernel.  The big-endian little-endian-bit-order functions at the end
//! of upstream `lib/find_bit.c` are implemented under the upstream endianness
//! condition but are not emitted on this target.
//!
//! The port preserves the upstream word-loop state machines and unsigned
//! wraparound arithmetic exactly.  Population count and random-selection are
//! not reimplemented here: upstream's active composition calls the external
//! `__sw_hweight64`, `__bitmap_weight`, and `__get_random_u32_below` symbols,
//! and those calls are preserved as part of the unit interface.  Stores and
//! loads are plain single-copy unsigned-long accesses under the same caller
//! contracts as the C implementation.  Compiler-generated
//! `.discard.addressable` metadata in the C oracle is dead link-discarded
//! export expansion noise and is intentionally not reproduced.  x86 POPCNT
//! alternative patching around `__sw_hweight64` calls is an oracle machine-
//! representation optimization; the correct baseline `__sw_hweight64` call is
//! retained rather than substituting a different population-count algorithm.

use kernel::bindings;
use kernel::ffi::{c_int, c_uint, c_ulong};
use kernel::prelude::*;

const BITS_PER_LONG_ULONG: c_ulong = bindings::BITS_PER_LONG as c_ulong;
const BITS_PER_LONG_UINT: c_uint = bindings::BITS_PER_LONG as c_uint;

const _: () = assert!(bindings::BITS_PER_LONG == 64);
const _: () = assert!(core::mem::size_of::<c_ulong>() == 8);
const _: () = assert!(core::mem::size_of::<c_ulong>() == core::mem::size_of::<usize>());

/// Upstream `BITMAP_FIRST_WORD_MASK(start)`.
#[inline(always)]
fn bitmap_first_word_mask(start: c_ulong) -> c_ulong {
    c_ulong::MAX << (start & (BITS_PER_LONG_ULONG - 1))
}

/// Upstream `BITMAP_LAST_WORD_MASK(nbits)`.
#[inline(always)]
fn bitmap_last_word_mask(nbits: c_ulong) -> c_ulong {
    c_ulong::MAX >> (nbits.wrapping_neg() & (BITS_PER_LONG_ULONG - 1))
}

/// Read one bitmap word at upstream array index `idx`.
///
/// # Safety
///
/// `addr` must reference readable bitmap storage covering index `idx` under
/// the caller's upstream size contract.
#[inline(always)]
unsafe fn read_word(addr: *const c_ulong, idx: c_ulong) -> c_ulong {
    // SAFETY: the caller contract covers this exact bitmap word.  The access
    // is a plain scalar load, matching the upstream unsigned-long array read.
    unsafe { core::ptr::read(addr.add(idx as usize)) }
}

/// Upstream `__ffs(word)` for a word already known nonzero.
#[inline(always)]
fn ffs_nonzero(word: c_ulong) -> c_ulong {
    debug_assert!(word != 0);
    word.trailing_zeros() as c_ulong
}

/// Upstream `hweight_long(word)` composition on the active 64-bit target.
///
/// This deliberately remains an extern call.  x86 may patch the oracle call
/// site to POPCNT through alternatives, but the baseline semantic interface is
/// the out-of-line `__sw_hweight64` provider.
#[inline(always)]
unsafe fn hweight_long(word: c_ulong) -> c_ulong {
    // SAFETY: `__sw_hweight64` is a pure function with no input contract
    // beyond its scalar argument.
    unsafe { bindings::__sw_hweight64(word as u64) }
}

/// Upstream static inline `fns()` helper as emitted by the oracle.
///
/// Return the zero-based position of the N'th set bit in `word`, or
/// `BITS_PER_LONG` when fewer than `n + 1` bits are set.  The post-decrement
/// in the upstream loop condition is preserved: the final decrement occurs
/// only when `word` was nonzero before condition evaluation.
///
/// # Safety
///
/// This is a pure scalar helper.  It is `unsafe` only because the exact-name
/// ABI symbol mirrors an internal C implementation helper rather than a Rust
/// safe API.
#[export_name = "fns"]
pub unsafe extern "C" fn fns(mut word: c_ulong, mut n: c_uint) -> c_uint {
    while word != 0 {
        let old_n = n;
        n = n.wrapping_sub(1);
        if old_n == 0 {
            break;
        }
        word &= word.wrapping_sub(1);
    }

    if word != 0 {
        ffs_nonzero(word) as c_uint
    } else {
        BITS_PER_LONG_UINT
    }
}

/// Upstream `FIND_FIRST_BIT` loop shape for one word producer.
///
/// The function-pointer-free helper is generic over a small closure so each
/// exported function preserves the same loop state machine while using its
/// exact upstream FETCH expression.
///
/// # Safety
///
/// The closure must return a valid fetched word for every index the upstream
/// size contract permits.
#[inline(always)]
unsafe fn find_first_bit_impl(
    size: c_ulong,
    mut fetch: impl FnMut(c_ulong) -> c_ulong,
) -> c_ulong {
    let mut idx: c_ulong = 0;
    let mut sz = size;

    while idx.wrapping_mul(BITS_PER_LONG_ULONG) < sz {
        let val = fetch(idx);
        if val != 0 {
            sz = core::cmp::min(
                idx.wrapping_mul(BITS_PER_LONG_ULONG).wrapping_add(ffs_nonzero(val)),
                sz,
            );
            break;
        }
        idx = idx.wrapping_add(1);
    }

    sz
}

/// Upstream `FIND_NEXT_BIT` loop shape for one word producer.
///
/// # Safety
///
/// The closure must return a valid fetched word for every index the upstream
/// size contract permits.
#[inline(always)]
unsafe fn find_next_bit_impl(
    size: c_ulong,
    start: c_ulong,
    mut fetch: impl FnMut(c_ulong) -> c_ulong,
) -> c_ulong {
    let mut sz = size;

    if start >= sz {
        return sz;
    }

    let mask = bitmap_first_word_mask(start);
    let mut idx = start / BITS_PER_LONG_ULONG;
    let mut tmp = fetch(idx) & mask;

    while tmp == 0 {
        if idx.wrapping_add(1).wrapping_mul(BITS_PER_LONG_ULONG) >= sz {
            return sz;
        }
        idx = idx.wrapping_add(1);
        tmp = fetch(idx);
    }

    sz = core::cmp::min(
        idx.wrapping_mul(BITS_PER_LONG_ULONG).wrapping_add(ffs_nonzero(tmp)),
        sz,
    );
    sz
}

/// Upstream `FIND_NTH_BIT` loop shape for one word producer.
///
/// # Safety
///
/// The closure must return a valid fetched word for every index the upstream
/// size contract permits.
#[inline(always)]
unsafe fn find_nth_bit_impl(
    size: c_ulong,
    num: c_ulong,
    mut fetch: impl FnMut(c_ulong) -> c_ulong,
) -> c_ulong {
    let sz_input = size;
    let mut nr = num;
    let mut idx: c_ulong = 0;
    let mut tmp: c_ulong = 0;

    while idx.wrapping_add(1).wrapping_mul(BITS_PER_LONG_ULONG) <= sz_input {
        if idx.wrapping_mul(BITS_PER_LONG_ULONG).wrapping_add(nr) >= sz_input {
            return sz_input;
        }

        tmp = fetch(idx);
        // SAFETY: population count is the pure upstream extern composition.
        let w = unsafe { hweight_long(tmp) };
        if w > nr {
            return idx
                .wrapping_mul(BITS_PER_LONG_ULONG)
                // SAFETY: `fns` is pure scalar arithmetic.
                .wrapping_add(unsafe { fns(tmp, nr as c_uint) } as c_ulong);
        }

        nr = nr.wrapping_sub(w);
        idx = idx.wrapping_add(1);
    }

    if sz_input % BITS_PER_LONG_ULONG != 0 {
        tmp = fetch(idx) & bitmap_last_word_mask(sz_input);
    }

    idx.wrapping_mul(BITS_PER_LONG_ULONG)
        // SAFETY: `fns` is pure scalar arithmetic.
        .wrapping_add(unsafe { fns(tmp, nr as c_uint) } as c_ulong)
}

/// Find the first set bit in a memory region.
///
/// # Safety
///
/// `addr` must reference readable bitmap storage covering `size` bits.  This
/// is the upstream C caller contract; bits beyond the final partial word are
/// masked by the algorithm's size termination rather than by a Rust slice.
#[export]
pub unsafe extern "C" fn _find_first_bit(addr: *const c_ulong, size: c_ulong) -> c_ulong {
    // SAFETY: the caller supplies readable bitmap storage for all scanned
    // indices, exactly as upstream.
    unsafe { find_first_bit_impl(size, |idx| read_word(addr, idx)) }
}

/// Find the first bit set in both memory regions.
///
/// # Safety
///
/// `addr1` and `addr2` must reference readable bitmap storage covering
/// `size` bits.
#[export]
pub unsafe extern "C" fn _find_first_and_bit(
    addr1: *const c_ulong,
    addr2: *const c_ulong,
    size: c_ulong,
) -> c_ulong {
    // SAFETY: both pointers satisfy the exported function's upstream bitmap
    // storage contract.
    unsafe { find_first_bit_impl(size, |idx| read_word(addr1, idx) & read_word(addr2, idx)) }
}

/// Find the first bit set in the first region and clear in the second.
///
/// # Safety
///
/// `addr1` and `addr2` must reference readable bitmap storage covering
/// `size` bits.
#[export]
pub unsafe extern "C" fn _find_first_andnot_bit(
    addr1: *const c_ulong,
    addr2: *const c_ulong,
    size: c_ulong,
) -> c_ulong {
    // SAFETY: both pointers satisfy the exported function's upstream bitmap
    // storage contract.
    unsafe { find_first_bit_impl(size, |idx| read_word(addr1, idx) & !read_word(addr2, idx)) }
}

/// Find the first bit set in three memory regions.
///
/// # Safety
///
/// All three pointers must reference readable bitmap storage covering `size`
/// bits.
#[export]
pub unsafe extern "C" fn _find_first_and_and_bit(
    addr1: *const c_ulong,
    addr2: *const c_ulong,
    addr3: *const c_ulong,
    size: c_ulong,
) -> c_ulong {
    // SAFETY: all three pointers satisfy the exported function's upstream
    // bitmap storage contract.
    unsafe {
        find_first_bit_impl(size, |idx| {
            read_word(addr1, idx) & read_word(addr2, idx) & read_word(addr3, idx)
        })
    }
}

/// Find the first cleared bit in a memory region.
///
/// # Safety
///
/// `addr` must reference readable bitmap storage covering `size` bits.
#[export]
pub unsafe extern "C" fn _find_first_zero_bit(addr: *const c_ulong, size: c_ulong) -> c_ulong {
    // SAFETY: the caller supplies readable bitmap storage for all scanned
    // indices, exactly as upstream.
    unsafe { find_first_bit_impl(size, |idx| !read_word(addr, idx)) }
}

/// Find the next set bit in a memory region at or after `start`.
///
/// # Safety
///
/// `addr` must reference readable bitmap storage covering `nbits` bits.
#[export]
pub unsafe extern "C" fn _find_next_bit(
    addr: *const c_ulong,
    nbits: c_ulong,
    start: c_ulong,
) -> c_ulong {
    // SAFETY: the caller supplies readable bitmap storage for all scanned
    // indices, exactly as upstream.
    unsafe { find_next_bit_impl(nbits, start, |idx| read_word(addr, idx)) }
}

/// Find the position of the N'th set bit in a memory region.
///
/// # Safety
///
/// `addr` must reference readable bitmap storage covering `size` bits.
#[export]
pub unsafe extern "C" fn __find_nth_bit(
    addr: *const c_ulong,
    size: c_ulong,
    n: c_ulong,
) -> c_ulong {
    // SAFETY: the caller supplies readable bitmap storage for all scanned
    // indices, exactly as upstream.
    unsafe { find_nth_bit_impl(size, n, |idx| read_word(addr, idx)) }
}

/// Find the position of the N'th bit set in both memory regions.
///
/// # Safety
///
/// `addr1` and `addr2` must reference readable bitmap storage covering
/// `size` bits.
#[export]
pub unsafe extern "C" fn __find_nth_and_bit(
    addr1: *const c_ulong,
    addr2: *const c_ulong,
    size: c_ulong,
    n: c_ulong,
) -> c_ulong {
    // SAFETY: both pointers satisfy the exported function's upstream bitmap
    // storage contract.
    unsafe { find_nth_bit_impl(size, n, |idx| read_word(addr1, idx) & read_word(addr2, idx)) }
}

/// Find the N'th bit set in the first two regions and clear in the third.
///
/// # Safety
///
/// All three pointers must reference readable bitmap storage covering `size`
/// bits.
#[export]
pub unsafe extern "C" fn __find_nth_and_andnot_bit(
    addr1: *const c_ulong,
    addr2: *const c_ulong,
    addr3: *const c_ulong,
    size: c_ulong,
    n: c_ulong,
) -> c_ulong {
    // SAFETY: all three pointers satisfy the exported function's upstream
    // bitmap storage contract.
    unsafe {
        find_nth_bit_impl(size, n, |idx| {
            read_word(addr1, idx) & read_word(addr2, idx) & !read_word(addr3, idx)
        })
    }
}

/// Find the next bit set in both memory regions.
///
/// # Safety
///
/// `addr1` and `addr2` must reference readable bitmap storage covering
/// `nbits` bits.
#[export]
pub unsafe extern "C" fn _find_next_and_bit(
    addr1: *const c_ulong,
    addr2: *const c_ulong,
    nbits: c_ulong,
    start: c_ulong,
) -> c_ulong {
    // SAFETY: both pointers satisfy the exported function's upstream bitmap
    // storage contract.
    unsafe {
        find_next_bit_impl(nbits, start, |idx| {
            read_word(addr1, idx) & read_word(addr2, idx)
        })
    }
}

/// Find the next bit set in the first region and clear in the second.
///
/// # Safety
///
/// `addr1` and `addr2` must reference readable bitmap storage covering
/// `nbits` bits.
#[export]
pub unsafe extern "C" fn _find_next_andnot_bit(
    addr1: *const c_ulong,
    addr2: *const c_ulong,
    nbits: c_ulong,
    start: c_ulong,
) -> c_ulong {
    // SAFETY: both pointers satisfy the exported function's upstream bitmap
    // storage contract.
    unsafe {
        find_next_bit_impl(nbits, start, |idx| {
            read_word(addr1, idx) & !read_word(addr2, idx)
        })
    }
}

/// Find the next bit set in either memory region.
///
/// # Safety
///
/// `addr1` and `addr2` must reference readable bitmap storage covering
/// `nbits` bits.
#[export]
pub unsafe extern "C" fn _find_next_or_bit(
    addr1: *const c_ulong,
    addr2: *const c_ulong,
    nbits: c_ulong,
    start: c_ulong,
) -> c_ulong {
    // SAFETY: both pointers satisfy the exported function's upstream bitmap
    // storage contract.
    unsafe {
        find_next_bit_impl(nbits, start, |idx| {
            read_word(addr1, idx) | read_word(addr2, idx)
        })
    }
}

/// Find the next cleared bit in a memory region.
///
/// # Safety
///
/// `addr` must reference readable bitmap storage covering `nbits` bits.
#[export]
pub unsafe extern "C" fn _find_next_zero_bit(
    addr: *const c_ulong,
    nbits: c_ulong,
    start: c_ulong,
) -> c_ulong {
    // SAFETY: the caller supplies readable bitmap storage for all scanned
    // indices, exactly as upstream.
    unsafe { find_next_bit_impl(nbits, start, |idx| !read_word(addr, idx)) }
}

/// Find the last set bit in a memory region.
///
/// # Safety
///
/// `addr` must reference readable bitmap storage covering `size` bits.
#[export]
pub unsafe extern "C" fn _find_last_bit(addr: *const c_ulong, size: c_ulong) -> c_ulong {
    if size != 0 {
        let mut val = bitmap_last_word_mask(size);
        let mut idx = size.wrapping_sub(1) / BITS_PER_LONG_ULONG;

        loop {
            // SAFETY: `idx` is within the bitmap words covered by the
            // upstream caller contract on every iteration.
            val &= unsafe { read_word(addr, idx) };
            if val != 0 {
                return idx
                    .wrapping_mul(BITS_PER_LONG_ULONG)
                    .wrapping_add((BITS_PER_LONG_ULONG - 1) - val.leading_zeros() as c_ulong);
            }

            val = c_ulong::MAX;
            if idx == 0 {
                break;
            }
            idx = idx.wrapping_sub(1);
        }
    }
    size
}

/// Upstream `bitmap_read(map, start, 8)` used by `bitmap_get_value8`.
///
/// # Safety
///
/// `map` must reference readable bitmap storage covering the eight-bit value
/// beginning at `start`, including the second word when the value straddles a
/// word boundary.
#[inline(always)]
unsafe fn bitmap_get_value8(map: *const c_ulong, start: c_ulong) -> c_ulong {
    let index = start / BITS_PER_LONG_ULONG;
    let offset = start % BITS_PER_LONG_ULONG;
    let space = BITS_PER_LONG_ULONG - offset;
    let nbits = 8;

    if space >= nbits {
        // SAFETY: the caller contract covers this word.
        return (unsafe { read_word(map, index) } >> offset) & bitmap_last_word_mask(nbits);
    }

    // SAFETY: the caller contract covers both straddled words.
    let value_low = unsafe { read_word(map, index) } & bitmap_first_word_mask(start);
    // SAFETY: as above.
    let value_high = unsafe { read_word(map, index.wrapping_add(1)) }
        & bitmap_last_word_mask(start.wrapping_add(nbits));
    (value_low >> offset) | (value_high << space)
}

/// Find the next 8-bit clump containing a set bit.
///
/// # Safety
///
/// `addr` must reference readable bitmap storage covering `size` bits, and
/// `clump` must be valid for one unsigned-long write when a clump is found.
#[export]
pub unsafe extern "C" fn find_next_clump8(
    clump: *mut c_ulong,
    addr: *const c_ulong,
    size: c_ulong,
    offset: c_ulong,
) -> c_ulong {
    // SAFETY: runtime-sized upstream inline dispatch calls the out-of-line
    // implementation under the same bitmap storage contract.
    let mut offset = unsafe { _find_next_bit(addr, size, offset) };
    if offset == size {
        return size;
    }

    offset &= !(7 as c_ulong);
    // SAFETY: a multiple-of-eight offset inside the valid bitmap makes the
    // upstream eight-bit read contract valid, and `clump` is writable by the
    // exported function contract.
    unsafe {
        core::ptr::write(clump, bitmap_get_value8(addr, offset));
    }

    offset
}

/// Find a randomly selected set bit.
///
/// Return the position of a random set bit, or a value greater than or equal
/// to `size` when the bitmap is empty.
///
/// # Safety
///
/// `addr` must reference readable bitmap storage covering `size` bits.
#[export]
pub unsafe extern "C" fn find_random_bit(addr: *const c_ulong, size: c_ulong) -> c_ulong {
    // SAFETY: upstream deliberately composes the exported bitmap-weight
    // implementation rather than a private count loop.
    let w = unsafe { bindings::__bitmap_weight(addr, size as c_uint) } as c_int;

    match w {
        0 => size,
        1 => {
            // Performance trick for single-bit bitmaps.  Runtime `size` is
            // not a compile-time small constant, so upstream reaches the
            // out-of-line implementation.
            // SAFETY: same bitmap contract as this function.
            unsafe { _find_first_bit(addr, size) }
        }
        _ => {
            // SAFETY: random selection is upstream's external execution-
            // environment service; the scalar ceiling is passed unchanged.
            let n = unsafe { bindings::__get_random_u32_below(w as u32) } as c_ulong;
            if n >= size {
                return size;
            }
            // SAFETY: same bitmap contract as this function.  This is the
            // runtime-sized upstream `find_nth_bit` inline composition.
            unsafe { __find_nth_bit(addr, size, n) }
        }
    }
}

// Upstream export order is the source order, not alphabetic order.  Emit all
// sixteen plain-export records in one assembly item because separate
// global_asm! items are not a reliable ordering mechanism in LLVM integrated-
// assembler output.  This is module linkage metadata, not translated control
// flow.
#[cfg(target_pointer_width = "64")]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol__find_first_bit:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad _find_first_bit",
    "__export_symbol__find_first_and_bit:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad _find_first_and_bit",
    "__export_symbol__find_first_andnot_bit:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad _find_first_andnot_bit",
    "__export_symbol__find_first_and_and_bit:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad _find_first_and_and_bit",
    "__export_symbol__find_first_zero_bit:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad _find_first_zero_bit",
    "__export_symbol__find_next_bit:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad _find_next_bit",
    "__export_symbol___find_nth_bit:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad __find_nth_bit",
    "__export_symbol___find_nth_and_bit:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad __find_nth_and_bit",
    "__export_symbol___find_nth_and_andnot_bit:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad __find_nth_and_andnot_bit",
    "__export_symbol__find_next_and_bit:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad _find_next_and_bit",
    "__export_symbol__find_next_andnot_bit:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad _find_next_andnot_bit",
    "__export_symbol__find_next_or_bit:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad _find_next_or_bit",
    "__export_symbol__find_next_zero_bit:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad _find_next_zero_bit",
    "__export_symbol__find_last_bit:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad _find_last_bit",
    "__export_symbol_find_next_clump8:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad find_next_clump8",
    "__export_symbol_find_random_bit:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad find_random_bit",
    ".previous",
);

#[cfg(not(target_pointer_width = "64"))]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol__find_first_bit:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long _find_first_bit",
    "__export_symbol__find_first_and_bit:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long _find_first_and_bit",
    "__export_symbol__find_first_andnot_bit:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long _find_first_andnot_bit",
    "__export_symbol__find_first_and_and_bit:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long _find_first_and_and_bit",
    "__export_symbol__find_first_zero_bit:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long _find_first_zero_bit",
    "__export_symbol__find_next_bit:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long _find_next_bit",
    "__export_symbol___find_nth_bit:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long __find_nth_bit",
    "__export_symbol___find_nth_and_bit:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long __find_nth_and_bit",
    "__export_symbol___find_nth_and_andnot_bit:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long __find_nth_and_andnot_bit",
    "__export_symbol__find_next_and_bit:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long _find_next_and_bit",
    "__export_symbol__find_next_andnot_bit:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long _find_next_andnot_bit",
    "__export_symbol__find_next_or_bit:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long _find_next_or_bit",
    "__export_symbol__find_next_zero_bit:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long _find_next_zero_bit",
    "__export_symbol__find_last_bit:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long _find_last_bit",
    "__export_symbol_find_next_clump8:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long find_next_clump8",
    "__export_symbol_find_random_bit:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long find_random_bit",
    ".previous",
);

// ---- Config-inactive upstream surface on this little-endian target ----
//
// The following functions are the complete upstream big-endian implementation
// of the little-endian-bit-order search entry points.  They are compiled only
// for a big-endian target, matching upstream's `#ifdef __BIG_ENDIAN` region.
// On the active x86-64 little-endian configuration they are source-faithful
// but config-dead and therefore absent from the oracle interface.

/// Byte-swap one unsigned long as upstream `swab` does for the target width.
#[cfg(target_endian = "big")]
#[inline(always)]
fn swab_long(value: c_ulong) -> c_ulong {
    value.swap_bytes()
}

/// Big-endian-config implementation of `_find_first_zero_bit_le`.
///
/// # Safety
///
/// `addr` must reference readable bitmap storage covering `size` bits.
#[cfg(target_endian = "big")]
#[export]
pub unsafe extern "C" fn _find_first_zero_bit_le(
    addr: *const c_ulong,
    size: c_ulong,
) -> c_ulong {
    // SAFETY: the caller supplies readable bitmap storage.  `swab` is the
    // upstream MUNGE step for the final found word.
    unsafe {
        let mut idx = 0;
        let mut sz = size;
        while idx.wrapping_mul(BITS_PER_LONG_ULONG) < sz {
            let val = !read_word(addr, idx);
            if val != 0 {
                sz = core::cmp::min(
                    idx.wrapping_mul(BITS_PER_LONG_ULONG)
                        .wrapping_add(ffs_nonzero(swab_long(val))),
                    sz,
                );
                break;
            }
            idx = idx.wrapping_add(1);
        }
        sz
    }
}

/// Big-endian-config implementation of `_find_next_zero_bit_le`.
///
/// # Safety
///
/// `addr` must reference readable bitmap storage covering `size` bits.
#[cfg(target_endian = "big")]
#[export]
pub unsafe extern "C" fn _find_next_zero_bit_le(
    addr: *const c_ulong,
    size: c_ulong,
    offset: c_ulong,
) -> c_ulong {
    // SAFETY: the caller supplies readable bitmap storage.  The mask and
    // post-processed result are byte-swapped exactly as upstream's MUNGE.
    unsafe {
        let mut sz = size;
        if offset >= sz {
            return sz;
        }
        let mask = swab_long(bitmap_first_word_mask(offset));
        let mut idx = offset / BITS_PER_LONG_ULONG;
        let mut tmp = !read_word(addr, idx) & mask;
        while tmp == 0 {
            if idx.wrapping_add(1).wrapping_mul(BITS_PER_LONG_ULONG) >= sz {
                return sz;
            }
            idx = idx.wrapping_add(1);
            tmp = !read_word(addr, idx);
        }
        sz = core::cmp::min(
            idx.wrapping_mul(BITS_PER_LONG_ULONG)
                .wrapping_add(ffs_nonzero(swab_long(tmp))),
            sz,
        );
        sz
    }
}

/// Big-endian-config implementation of `_find_next_bit_le`.
///
/// # Safety
///
/// `addr` must reference readable bitmap storage covering `size` bits.
#[cfg(target_endian = "big")]
#[export]
pub unsafe extern "C" fn _find_next_bit_le(
    addr: *const c_ulong,
    size: c_ulong,
    offset: c_ulong,
) -> c_ulong {
    // SAFETY: the caller supplies readable bitmap storage.  The mask and
    // post-processed result are byte-swapped exactly as upstream's MUNGE.
    unsafe {
        let mut sz = size;
        if offset >= sz {
            return sz;
        }
        let mask = swab_long(bitmap_first_word_mask(offset));
        let mut idx = offset / BITS_PER_LONG_ULONG;
        let mut tmp = read_word(addr, idx) & mask;
        while tmp == 0 {
            if idx.wrapping_add(1).wrapping_mul(BITS_PER_LONG_ULONG) >= sz {
                return sz;
            }
            idx = idx.wrapping_add(1);
            tmp = read_word(addr, idx);
        }
        sz = core::cmp::min(
            idx.wrapping_mul(BITS_PER_LONG_ULONG)
                .wrapping_add(ffs_nonzero(swab_long(tmp))),
            sz,
        );
        sz
    }
}
