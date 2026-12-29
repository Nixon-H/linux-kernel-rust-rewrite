// SPDX-License-Identifier: GPL-2.0-only
//! Genuine source-level Rust port of Linux 7.3.7 `lib/bitmap.c` and the
//! bitmap inline machinery it instantiates.
//!
//! Active configuration facts: the target is little-endian x86-64,
//! `BITS_PER_LONG=64`, `CONFIG_NUMA` is disabled, and the object is linked in
//! the validated population.  The active object therefore contains the core
//! bit-vector operators, weighted operators, region operations, remap
//! operations, allocation/devres wrappers, and the 64-bit-target `arr32`
//! converters.  The upstream `CONFIG_NUMA` `bitmap_onto()`/`bitmap_fold()` and
//! 32-bit-target `arr64` converters are implemented under their upstream
//! config/target conditions but are config-dead and absent on this oracle.
//!
//! Print/parse format functions are not part of Linux 7.3.7 `lib/bitmap.c` or
//! this object's oracle interface: upstream split that surface into
//! `lib/bitmap-str.c`.  This port does not move symbols across that upstream
//! object boundary.
//!
//! The port preserves upstream control flow, arithmetic widths, wraparound,
//! tail-word masking, mutation order, atomic `set_bit` machine composition,
//! and external-call composition.  In particular, population count, bit-scan
//! primitives, kmalloc/kfree, devres, and overlapping `memmove` remain calls
//! to the same semantic externs used by the C object rather than being
//! substituted with private Rust reimplementations.  Compiler-generated
//! `.discard.addressable` metadata and x86 POPCNT alternative-patch metadata
//! in the C oracle are representation details; the correct baseline extern
//! calls are retained.

use kernel::bindings;
use kernel::ffi::{c_int, c_uint, c_ulong, c_void};
use kernel::prelude::*;

const BITS_PER_LONG_ULONG: c_ulong = bindings::BITS_PER_LONG as c_ulong;
const BITS_PER_LONG_UINT: c_uint = bindings::BITS_PER_LONG as c_uint;

const _: () = assert!(bindings::BITS_PER_LONG == 64);
const _: () = assert!(core::mem::size_of::<c_ulong>() == 8);
const _: () = assert!(core::mem::size_of::<c_ulong>() == core::mem::size_of::<usize>());
const _: () = assert!(core::mem::size_of::<c_uint>() == 4);
const _: () = assert!(core::mem::size_of::<bindings::gfp_t>() == 4);

/// Upstream `BITMAP_FIRST_WORD_MASK(start)`.
#[inline(always)]
fn bitmap_first_word_mask(start: c_ulong) -> c_ulong {
    c_ulong::MAX << (start & (BITS_PER_LONG_ULONG - 1))
}

/// Upstream `BITMAP_LAST_WORD_MASK(nbits)` for an unsigned-int bit count.
#[inline(always)]
fn bitmap_last_word_mask(nbits: c_uint) -> c_ulong {
    c_ulong::MAX >> ((nbits.wrapping_neg() & (BITS_PER_LONG_UINT - 1)) as c_ulong)
}

/// Upstream `BITS_TO_LONGS(nbits)`.
///
/// `BITS_PER_TYPE(long)` is a `sizeof` expression, so the addition before
/// division is performed in `size_t` rather than wrapping as a 32-bit unsigned
/// int.  This distinction is visible for bit counts near `UINT_MAX`.
#[inline(always)]
fn bits_to_longs(nbits: c_uint) -> c_uint {
    (((nbits as c_ulong) + (BITS_PER_LONG_ULONG - 1)) / BITS_PER_LONG_ULONG) as c_uint
}

/// Read one bitmap word.
///
/// # Safety
///
/// `addr` must reference readable storage covering word `idx` under the
/// caller's upstream bitmap contract.
#[inline(always)]
unsafe fn read_word(addr: *const c_ulong, idx: c_ulong) -> c_ulong {
    // SAFETY: the caller supplies valid bitmap storage for this word.  This
    // is the same plain scalar array load as upstream.
    unsafe { core::ptr::read(addr.add(idx as usize)) }
}

/// Write one bitmap word.
///
/// # Safety
///
/// `addr` must reference writable storage covering word `idx` under the
/// caller's upstream bitmap contract.
#[inline(always)]
unsafe fn write_word(addr: *mut c_ulong, idx: c_ulong, value: c_ulong) {
    // SAFETY: the caller supplies valid writable bitmap storage for this
    // word.  This is the same plain scalar array store as upstream.
    unsafe { core::ptr::write(addr.add(idx as usize), value) }
}

/// Zero `count` complete unsigned-long words beginning at word `start`.
///
/// Upstream uses `memset` in several places, but the active C compiler lowers
/// those fixed-width stores inline rather than emitting a memset extern.  A
/// single-copy volatile store loop preserves the resulting memory state and
/// ordering sufficiency without introducing a non-oracle memset dependency.
///
/// # Safety
///
/// The word range must be valid writable bitmap storage.
#[inline(always)]
unsafe fn zero_words(dst: *mut c_ulong, start: c_ulong, count: c_ulong) {
    let mut k: c_ulong = 0;
    while k < count {
        // SAFETY: the caller contract covers every word in the requested
        // range.  Volatile single-copy stores prevent an LLVM memset-idiom
        // extern while preserving the upstream final memory state.
        unsafe {
            core::ptr::write_volatile(dst.add((start.wrapping_add(k)) as usize), 0);
        }
        k = k.wrapping_add(1);
    }
}

/// Upstream runtime `bitmap_zero(dst, nbits)` composition.
///
/// # Safety
///
/// `dst` must be writable for `BITS_TO_LONGS(nbits)` complete words.
#[inline(always)]
unsafe fn bitmap_zero_runtime(dst: *mut c_ulong, nbits: c_uint) {
    // SAFETY: the caller contract covers the complete-word bitmap storage.
    unsafe { zero_words(dst, 0, bits_to_longs(nbits) as c_ulong) }
}

/// Upstream `hweight_long()` composition on the active 64-bit target.
///
/// # Safety
///
/// This is a pure extern scalar function with no additional caller contract.
#[inline(always)]
unsafe fn hweight_long(word: c_ulong) -> c_ulong {
    // SAFETY: `__sw_hweight64` is pure and total for all u64 inputs.
    unsafe { bindings::__sw_hweight64(word as u64) }
}

/// x86 variable-index `test_bit` bit-string test.
///
/// # Safety
///
/// `addr` must reference the bitmap bit-string containing bit `nr` under the
/// upstream caller contract.
#[inline(always)]
unsafe fn test_bit(nr: c_ulong, addr: *const c_ulong) -> bool {
    let old: u8;
    // SAFETY: this is the exact x86 non-locked variable-bit test used by
    // upstream.  The caller supplies the containing bitmap storage.  No
    // `nomem` option is used, so the compiler treats the asm as memory-affecting.
    unsafe {
        core::arch::asm!(
            "btq {nr}, ({addr})",
            "setc {old}",
            nr = in(reg) nr,
            addr = in(reg) addr,
            old = out(reg_byte) old,
            options(att_syntax, nostack),
        );
    }
    old != 0
}

/// x86 variable-index atomic `set_bit` bit-string operation.
///
/// # Safety
///
/// `addr` must reference the bitmap bit-string containing bit `nr`; concurrent
/// access must obey the upstream atomic-bitop caller contract.
#[inline(always)]
unsafe fn set_bit(nr: c_ulong, addr: *mut c_ulong) {
    // SAFETY: this is the exact locked x86 variable-bit store used by
    // upstream.  The caller supplies valid bitmap storage and the required
    // synchronization context.  No `nomem` option is used.
    unsafe {
        core::arch::asm!(
            "lock btsq {nr}, ({addr})",
            nr = in(reg) nr,
            addr = in(reg) addr,
            options(att_syntax, nostack),
        );
    }
}

/// x86-64 unsigned 32-bit remainder with upstream hardware division behavior.
///
/// This helper is used only on the upstream branch where the divisor is
/// nonzero.  It intentionally does not create a Rust division-by-zero panic
/// path absent from the C object.
#[inline(always)]
fn unsigned_rem32(dividend: c_uint, divisor: c_uint) -> c_uint {
    let remainder: c_uint;
    // SAFETY: `divl` consumes EDX:EAX.  EDX starts at zero because the C
    // operation is 32-bit unsigned division; the divisor is nonzero on every
    // reachable call site, and a contract violation raises the same hardware
    // divide exception rather than entering a Rust panic routine.
    unsafe {
        core::arch::asm!(
            "divl {divisor:e}",
            inout("eax") dividend => _,
            inout("edx") 0 => remainder,
            divisor = in(reg) divisor,
            options(att_syntax, nostack),
        );
    }
    remainder
}

/// Runtime-sized upstream `find_next_bit` inline composition.
///
/// # Safety
///
/// `addr` must satisfy the upstream bit-scan storage contract.
#[inline(always)]
unsafe fn find_next_bit_runtime(
    addr: *const c_ulong,
    size: c_ulong,
    offset: c_ulong,
) -> c_ulong {
    // SAFETY: the caller contract is forwarded unchanged to the upstream
    // out-of-line implementation; runtime size is never a compile-time small
    // constant in this object's composition.
    unsafe { bindings::_find_next_bit(addr, size, offset) }
}

/// Runtime-sized upstream `find_next_zero_bit` inline composition.
///
/// # Safety
///
/// `addr` must satisfy the upstream bit-scan storage contract.
#[inline(always)]
unsafe fn find_next_zero_bit_runtime(
    addr: *const c_ulong,
    size: c_ulong,
    offset: c_ulong,
) -> c_ulong {
    // SAFETY: the caller contract is forwarded unchanged to the upstream
    // out-of-line implementation.
    unsafe { bindings::_find_next_zero_bit(addr, size, offset) }
}

/// Runtime-sized upstream `find_last_bit` inline composition.
///
/// # Safety
///
/// `addr` must satisfy the upstream bit-scan storage contract.
#[inline(always)]
unsafe fn find_last_bit_runtime(addr: *const c_ulong, size: c_ulong) -> c_ulong {
    // SAFETY: the caller contract is forwarded unchanged to the upstream
    // out-of-line implementation.
    unsafe { bindings::_find_last_bit(addr, size) }
}

/// Runtime-sized upstream `find_nth_bit` inline composition.
///
/// # Safety
///
/// `addr` must reference readable storage covering `size` bits.
#[inline(always)]
unsafe fn find_nth_bit_runtime(
    addr: *const c_ulong,
    size: c_uint,
    n: c_ulong,
) -> c_ulong {
    if n >= size as c_ulong {
        return size as c_ulong;
    }

    // SAFETY: runtime `size` follows upstream's out-of-line dispatch.  The
    // caller supplies valid bitmap storage.
    unsafe { bindings::__find_nth_bit(addr, size as c_ulong, n) }
}

/// Upstream `BITMAP_WEIGHT` loop over a word producer.
///
/// # Safety
///
/// The closure must implement the exact fetch expression for the calling
/// operator and must access only storage covered by its upstream contract.
#[inline(always)]
unsafe fn bitmap_weight_impl(
    bits: c_uint,
    mut fetch: impl FnMut(c_uint) -> c_ulong,
) -> c_uint {
    let mut idx: c_uint = 0;
    let mut weight: c_uint = 0;
    let full_words = bits / BITS_PER_LONG_UINT;

    while idx < full_words {
        let word = fetch(idx);
        // SAFETY: population count is upstream's pure extern composition.
        weight = weight.wrapping_add(unsafe { hweight_long(word) } as c_uint);
        idx = idx.wrapping_add(1);
    }

    if bits % BITS_PER_LONG_UINT != 0 {
        let word = fetch(idx) & bitmap_last_word_mask(bits);
        // SAFETY: as above.
        weight = weight.wrapping_add(unsafe { hweight_long(word) } as c_uint);
    }

    weight
}

/// Test whether two bitmaps are equal over `nbits` valid bits.
///
/// # Safety
///
/// Both pointers must reference readable storage covering `nbits` bits.
#[export]
pub unsafe extern "C" fn __bitmap_equal(
    bitmap1: *const c_ulong,
    bitmap2: *const c_ulong,
    nbits: c_uint,
) -> bool {
    let lim = nbits / BITS_PER_LONG_UINT;
    let mut k: c_uint = 0;
    while k < lim {
        // SAFETY: the caller covers all full words.
        unsafe {
            if read_word(bitmap1, k as c_ulong) != read_word(bitmap2, k as c_ulong) {
                return false;
            }
        }
        k = k.wrapping_add(1);
    }

    if nbits % BITS_PER_LONG_UINT != 0 {
        // SAFETY: when a partial word exists the caller covers word `k`.
        unsafe {
            if (read_word(bitmap1, k as c_ulong) ^ read_word(bitmap2, k as c_ulong))
                & bitmap_last_word_mask(nbits)
                != 0
            {
                return false;
            }
        }
    }

    true
}

/// Test whether `src1 | src2` equals `src3` over `nbits` valid bits.
///
/// # Safety
///
/// All three pointers must reference readable storage covering `nbits` bits.
#[export]
pub unsafe extern "C" fn __bitmap_or_equal(
    src1: *const c_ulong,
    src2: *const c_ulong,
    src3: *const c_ulong,
    nbits: c_uint,
) -> bool {
    let lim = nbits / BITS_PER_LONG_UINT;
    let mut k: c_uint = 0;
    while k < lim {
        // SAFETY: the caller covers all full words in all three bitmaps.
        unsafe {
            if (read_word(src1, k as c_ulong) | read_word(src2, k as c_ulong))
                != read_word(src3, k as c_ulong)
            {
                return false;
            }
        }
        k = k.wrapping_add(1);
    }

    if nbits % BITS_PER_LONG_UINT == 0 {
        return true;
    }

    // SAFETY: the caller covers the final partial word in all three bitmaps.
    unsafe {
        let tmp = (read_word(src1, k as c_ulong) | read_word(src2, k as c_ulong))
            ^ read_word(src3, k as c_ulong);
        (tmp & bitmap_last_word_mask(nbits)) == 0
    }
}

/// Store the bitwise complement of a bitmap.
///
/// # Safety
///
/// `src` must be readable and `dst` writable for the complete words covered
/// by `nbits`; the regions must satisfy upstream's non-overlap expectations.
#[export]
pub unsafe extern "C" fn __bitmap_complement(
    dst: *mut c_ulong,
    src: *const c_ulong,
    nbits: c_uint,
) {
    let lim = bits_to_longs(nbits);
    let mut k: c_uint = 0;
    while k < lim {
        // SAFETY: both bitmaps cover the complete words selected by `lim`.
        unsafe {
            write_word(dst, k as c_ulong, !read_word(src, k as c_ulong));
        }
        k = k.wrapping_add(1);
    }
}

/// Logical right shift of a bitmap.
///
/// # Safety
///
/// `src` must be readable and `dst` writable for the complete words covered
/// by `nbits`.  Overlap rules are the upstream caller contract.
#[export]
pub unsafe extern "C" fn __bitmap_shift_right(
    dst: *mut c_ulong,
    src: *const c_ulong,
    shift: c_uint,
    nbits: c_uint,
) {
    let lim = bits_to_longs(nbits);
    let off = shift / BITS_PER_LONG_UINT;
    let rem = shift % BITS_PER_LONG_UINT;
    let mask = bitmap_last_word_mask(nbits);
    let mut k: c_uint = 0;

    while off.wrapping_add(k) < lim {
        let upper;
        if rem == 0 || off.wrapping_add(k).wrapping_add(1) >= lim {
            upper = 0;
        } else {
            // SAFETY: the guarded index is a valid source word.
            let mut upper_word = unsafe {
                read_word(src, off.wrapping_add(k).wrapping_add(1) as c_ulong)
            };
            if off.wrapping_add(k).wrapping_add(1) == lim.wrapping_sub(1) {
                upper_word &= mask;
            }
            upper_word <<= BITS_PER_LONG_UINT - rem;
            upper = upper_word;
        }

        // SAFETY: the loop condition makes `off + k` a valid source word.
        let mut lower = unsafe { read_word(src, off.wrapping_add(k) as c_ulong) };
        if off.wrapping_add(k) == lim.wrapping_sub(1) {
            lower &= mask;
        }
        lower >>= rem;
        // SAFETY: `k` is a destination word covered by `nbits` whenever the
        // upstream caller contract is valid.
        unsafe { write_word(dst, k as c_ulong, lower | upper) };
        k = k.wrapping_add(1);
    }

    if off != 0 {
        // SAFETY: the upstream memset tail covers exactly `off` complete
        // destination words beginning at `lim - off` under a valid shift
        // contract.
        unsafe {
            zero_words(
                dst,
                lim.wrapping_sub(off) as c_ulong,
                off as c_ulong,
            );
        }
    }
}

/// Logical left shift of a bitmap.
///
/// # Safety
///
/// `src` must be readable and `dst` writable for the complete words covered
/// by `nbits`.  Overlap rules are the upstream caller contract.
#[export]
pub unsafe extern "C" fn __bitmap_shift_left(
    dst: *mut c_ulong,
    src: *const c_ulong,
    shift: c_uint,
    nbits: c_uint,
) {
    let lim = bits_to_longs(nbits);
    let off = shift / BITS_PER_LONG_UINT;
    let rem = shift % BITS_PER_LONG_UINT;
    let mut k = lim.wrapping_sub(off).wrapping_sub(1) as c_int;

    while k >= 0 {
        let ku = k as c_uint;
        let lower = if rem != 0 && k > 0 {
            // SAFETY: positive `k` means `k - 1` is a valid upstream loop
            // source index under the bitmap contract.
            (unsafe { read_word(src, ku.wrapping_sub(1) as c_ulong) })
                >> (BITS_PER_LONG_UINT - rem)
        } else {
            0
        };
        // SAFETY: the signed loop bounds reproduce upstream's valid source
        // indices.
        let upper = unsafe { read_word(src, ku as c_ulong) } << rem;
        // SAFETY: the corresponding destination word is covered by the
        // upstream bitmap contract.
        unsafe {
            write_word(
                dst,
                ku.wrapping_add(off) as c_ulong,
                lower | upper,
            );
        }
        k = k.wrapping_sub(1);
    }

    if off != 0 {
        // SAFETY: the upstream memset tail covers exactly the first `off`
        // complete destination words.
        unsafe { zero_words(dst, 0, off as c_ulong) };
    }
}

/// Remove a bit region from a bitmap and right-shift the remaining bits.
///
/// # Safety
///
/// `src` must be readable and `dst` writable for the complete words covered
/// by `nbits`.  Upstream explicitly permits partial or complete overlap.
#[export]
pub unsafe extern "C" fn bitmap_cut(
    dst: *mut c_ulong,
    src: *const c_ulong,
    first: c_uint,
    cut: c_uint,
    nbits: c_uint,
) {
    let len = bits_to_longs(nbits);
    let first_word = first / BITS_PER_LONG_UINT;
    let first_rem = first % BITS_PER_LONG_UINT;
    let mut keep: c_ulong = 0;

    if first_rem != 0 {
        // SAFETY: the first-cut word is covered by the source bitmap under
        // the upstream caller contract.
        keep = unsafe { read_word(src, first_word as c_ulong) }
            & (c_ulong::MAX >> (BITS_PER_LONG_UINT - first_rem));
    }

    // SAFETY: upstream uses memmove precisely because the regions may
    // overlap.  Both ranges cover `len` complete unsigned-long words.
    unsafe {
        bindings::memmove(
            dst.cast::<c_void>(),
            src.cast::<c_void>(),
            (len as usize) * core::mem::size_of::<c_ulong>(),
        );
    }

    let mut remaining = cut;
    while remaining != 0 {
        remaining = remaining.wrapping_sub(1);
        let mut i = first_word;
        while i < len {
            let carry = if i < len.wrapping_sub(1) {
                // SAFETY: `i + 1` is inside the destination bitmap.
                (unsafe { read_word(dst, i.wrapping_add(1) as c_ulong) } & 1)
            } else {
                0
            };

            // SAFETY: `i` is inside the destination bitmap.
            unsafe {
                let shifted = (read_word(dst, i as c_ulong) >> 1)
                    | (carry << (BITS_PER_LONG_UINT - 1));
                write_word(dst, i as c_ulong, shifted);
            }
            i = i.wrapping_add(1);
        }
    }

    // SAFETY: the first-cut word is writable destination storage under the
    // upstream caller contract.
    unsafe {
        let word = read_word(dst, first_word as c_ulong)
            & (c_ulong::MAX << (first & (BITS_PER_LONG_UINT - 1)));
        write_word(dst, first_word as c_ulong, word | keep);
    }
}

/// Store the bitwise AND of two bitmaps and return whether it is nonzero.
///
/// # Safety
///
/// Inputs must be readable and `dst` writable over the complete words covered
/// by `nbits`.
#[export]
pub unsafe extern "C" fn __bitmap_and(
    dst: *mut c_ulong,
    bitmap1: *const c_ulong,
    bitmap2: *const c_ulong,
    nbits: c_uint,
) -> bool {
    let lim = nbits / BITS_PER_LONG_UINT;
    let mut result: c_ulong = 0;
    let mut k: c_uint = 0;

    while k < lim {
        // SAFETY: all bitmaps cover this full word.
        unsafe {
            let value = read_word(bitmap1, k as c_ulong) & read_word(bitmap2, k as c_ulong);
            write_word(dst, k as c_ulong, value);
            result |= value;
        }
        k = k.wrapping_add(1);
    }

    if nbits % BITS_PER_LONG_UINT != 0 {
        // SAFETY: all bitmaps cover the final partial word.
        unsafe {
            let value = read_word(bitmap1, k as c_ulong)
                & read_word(bitmap2, k as c_ulong)
                & bitmap_last_word_mask(nbits);
            write_word(dst, k as c_ulong, value);
            result |= value;
        }
    }

    result != 0
}

/// Store the bitwise OR of two bitmaps.
///
/// # Safety
///
/// Inputs must be readable and `dst` writable over the complete words covered
/// by `nbits`.
#[export]
pub unsafe extern "C" fn __bitmap_or(
    dst: *mut c_ulong,
    bitmap1: *const c_ulong,
    bitmap2: *const c_ulong,
    nbits: c_uint,
) {
    let nr = bits_to_longs(nbits);
    let mut k: c_uint = 0;
    while k < nr {
        // SAFETY: all bitmaps cover this complete word.
        unsafe {
            write_word(
                dst,
                k as c_ulong,
                read_word(bitmap1, k as c_ulong) | read_word(bitmap2, k as c_ulong),
            );
        }
        k = k.wrapping_add(1);
    }
}

/// Store the bitwise XOR of two bitmaps.
///
/// # Safety
///
/// Inputs must be readable and `dst` writable over the complete words covered
/// by `nbits`.
#[export]
pub unsafe extern "C" fn __bitmap_xor(
    dst: *mut c_ulong,
    bitmap1: *const c_ulong,
    bitmap2: *const c_ulong,
    nbits: c_uint,
) {
    let nr = bits_to_longs(nbits);
    let mut k: c_uint = 0;
    while k < nr {
        // SAFETY: all bitmaps cover this complete word.
        unsafe {
            write_word(
                dst,
                k as c_ulong,
                read_word(bitmap1, k as c_ulong) ^ read_word(bitmap2, k as c_ulong),
            );
        }
        k = k.wrapping_add(1);
    }
}

/// Store `bitmap1 & !bitmap2` and return whether it is nonzero.
///
/// # Safety
///
/// Inputs must be readable and `dst` writable over the complete words covered
/// by `nbits`.
#[export]
pub unsafe extern "C" fn __bitmap_andnot(
    dst: *mut c_ulong,
    bitmap1: *const c_ulong,
    bitmap2: *const c_ulong,
    nbits: c_uint,
) -> bool {
    let lim = nbits / BITS_PER_LONG_UINT;
    let mut result: c_ulong = 0;
    let mut k: c_uint = 0;

    while k < lim {
        // SAFETY: all bitmaps cover this full word.
        unsafe {
            let value = read_word(bitmap1, k as c_ulong) & !read_word(bitmap2, k as c_ulong);
            write_word(dst, k as c_ulong, value);
            result |= value;
        }
        k = k.wrapping_add(1);
    }

    if nbits % BITS_PER_LONG_UINT != 0 {
        // SAFETY: all bitmaps cover the final partial word.
        unsafe {
            let value = read_word(bitmap1, k as c_ulong)
                & !read_word(bitmap2, k as c_ulong)
                & bitmap_last_word_mask(nbits);
            write_word(dst, k as c_ulong, value);
            result |= value;
        }
    }

    result != 0
}

/// Replace bits selected by `mask` from `new` into `old`.
///
/// # Safety
///
/// All input bitmaps must be readable and `dst` writable over the complete
/// words covered by `nbits`.
#[export]
pub unsafe extern "C" fn __bitmap_replace(
    dst: *mut c_ulong,
    old: *const c_ulong,
    new: *const c_ulong,
    mask: *const c_ulong,
    nbits: c_uint,
) {
    let nr = bits_to_longs(nbits);
    let mut k: c_uint = 0;
    while k < nr {
        // SAFETY: all bitmaps cover this complete word.
        unsafe {
            let old_word = read_word(old, k as c_ulong);
            let new_word = read_word(new, k as c_ulong);
            let mask_word = read_word(mask, k as c_ulong);
            write_word(
                dst,
                k as c_ulong,
                (old_word & !mask_word) | (new_word & mask_word),
            );
        }
        k = k.wrapping_add(1);
    }
}

/// Test whether two bitmaps intersect over `nbits` valid bits.
///
/// # Safety
///
/// Both bitmaps must be readable over `nbits` bits.
#[export]
pub unsafe extern "C" fn __bitmap_intersects(
    bitmap1: *const c_ulong,
    bitmap2: *const c_ulong,
    nbits: c_uint,
) -> bool {
    let lim = nbits / BITS_PER_LONG_UINT;
    let mut k: c_uint = 0;
    while k < lim {
        // SAFETY: both bitmaps cover this full word.
        unsafe {
            if (read_word(bitmap1, k as c_ulong) & read_word(bitmap2, k as c_ulong)) != 0 {
                return true;
            }
        }
        k = k.wrapping_add(1);
    }

    if nbits % BITS_PER_LONG_UINT != 0 {
        // SAFETY: both bitmaps cover the final partial word.
        unsafe {
            if (read_word(bitmap1, k as c_ulong) & read_word(bitmap2, k as c_ulong))
                & bitmap_last_word_mask(nbits)
                != 0
            {
                return true;
            }
        }
    }

    false
}

/// Test whether `bitmap1` is a subset of `bitmap2` over `nbits` valid bits.
///
/// # Safety
///
/// Both bitmaps must be readable over `nbits` bits.
#[export]
pub unsafe extern "C" fn __bitmap_subset(
    bitmap1: *const c_ulong,
    bitmap2: *const c_ulong,
    nbits: c_uint,
) -> bool {
    let lim = nbits / BITS_PER_LONG_UINT;
    let mut k: c_uint = 0;
    while k < lim {
        // SAFETY: both bitmaps cover this full word.
        unsafe {
            if (read_word(bitmap1, k as c_ulong) & !read_word(bitmap2, k as c_ulong)) != 0 {
                return false;
            }
        }
        k = k.wrapping_add(1);
    }

    if nbits % BITS_PER_LONG_UINT != 0 {
        // SAFETY: both bitmaps cover the final partial word.
        unsafe {
            if (read_word(bitmap1, k as c_ulong) & !read_word(bitmap2, k as c_ulong))
                & bitmap_last_word_mask(nbits)
                != 0
            {
                return false;
            }
        }
    }

    true
}

/// Count set bits in a bitmap over `nbits` valid bits.
///
/// # Safety
///
/// `bitmap` must be readable over `nbits` bits.
#[export]
pub unsafe extern "C" fn __bitmap_weight(bitmap: *const c_ulong, nbits: c_uint) -> c_uint {
    // SAFETY: the closure reads exactly the words upstream scans.
    unsafe { bitmap_weight_impl(nbits, |idx| read_word(bitmap, idx as c_ulong)) }
}

/// Count set bits in the intersection of two bitmaps.
///
/// # Safety
///
/// Both bitmaps must be readable over `nbits` bits.
#[export]
pub unsafe extern "C" fn __bitmap_weight_and(
    bitmap1: *const c_ulong,
    bitmap2: *const c_ulong,
    nbits: c_uint,
) -> c_uint {
    // SAFETY: the closure reads exactly the words upstream scans.
    unsafe {
        bitmap_weight_impl(nbits, |idx| {
            read_word(bitmap1, idx as c_ulong) & read_word(bitmap2, idx as c_ulong)
        })
    }
}

/// Count bits set in the first bitmap and clear in the second.
///
/// # Safety
///
/// Both bitmaps must be readable over `nbits` bits.
#[export]
pub unsafe extern "C" fn __bitmap_weight_andnot(
    bitmap1: *const c_ulong,
    bitmap2: *const c_ulong,
    nbits: c_uint,
) -> c_uint {
    // SAFETY: the closure reads exactly the words upstream scans.
    unsafe {
        bitmap_weight_impl(nbits, |idx| {
            read_word(bitmap1, idx as c_ulong) & !read_word(bitmap2, idx as c_ulong)
        })
    }
}

/// Store the bitwise OR of two bitmaps and return its weight.
///
/// # Safety
///
/// Inputs must be readable and `dst` writable over `nbits` bits.
#[export]
pub unsafe extern "C" fn __bitmap_weighted_or(
    dst: *mut c_ulong,
    bitmap1: *const c_ulong,
    bitmap2: *const c_ulong,
    nbits: c_uint,
) -> c_uint {
    // SAFETY: the closure preserves upstream's statement-expression side
    // effect: write the destination word before counting that same word.
    unsafe {
        bitmap_weight_impl(nbits, |idx| {
            let value = read_word(bitmap1, idx as c_ulong) | read_word(bitmap2, idx as c_ulong);
            write_word(dst, idx as c_ulong, value);
            value
        })
    }
}

/// Store the bitwise XOR of two bitmaps and return its weight.
///
/// # Safety
///
/// Inputs must be readable and `dst` writable over `nbits` bits.
#[export]
pub unsafe extern "C" fn __bitmap_weighted_xor(
    dst: *mut c_ulong,
    bitmap1: *const c_ulong,
    bitmap2: *const c_ulong,
    nbits: c_uint,
) -> c_uint {
    // SAFETY: as in weighted OR, write-then-count is the exact upstream
    // statement-expression composition.
    unsafe {
        bitmap_weight_impl(nbits, |idx| {
            let value = read_word(bitmap1, idx as c_ulong) ^ read_word(bitmap2, idx as c_ulong);
            write_word(dst, idx as c_ulong, value);
            value
        })
    }
}

/// Set a contiguous bit region.
///
/// # Safety
///
/// `map` must be writable for every word touched by the upstream start/len
/// contract.
#[export]
pub unsafe extern "C" fn __bitmap_set(map: *mut c_ulong, start: c_uint, mut len: c_int) {
    let mut word_index = (start / BITS_PER_LONG_UINT) as c_ulong;
    let size = start.wrapping_add(len as c_uint);
    let mut bits_to_set = (BITS_PER_LONG_UINT - (start % BITS_PER_LONG_UINT)) as c_int;
    let mut mask_to_set = bitmap_first_word_mask(start as c_ulong);

    while len.wrapping_sub(bits_to_set) >= 0 {
        // SAFETY: the upstream caller contract covers every word advanced
        // through by this loop.
        unsafe {
            write_word(
                map,
                word_index,
                read_word(map, word_index) | mask_to_set,
            );
        }
        len = len.wrapping_sub(bits_to_set);
        bits_to_set = BITS_PER_LONG_UINT as c_int;
        mask_to_set = c_ulong::MAX;
        word_index = word_index.wrapping_add(1);
    }

    if len != 0 {
        mask_to_set &= bitmap_last_word_mask(size);
        // SAFETY: the final partial region is inside the upstream caller's
        // writable bitmap contract.
        unsafe {
            write_word(
                map,
                word_index,
                read_word(map, word_index) | mask_to_set,
            );
        }
    }
}

/// Clear a contiguous bit region.
///
/// # Safety
///
/// `map` must be writable for every word touched by the upstream start/len
/// contract.
#[export]
pub unsafe extern "C" fn __bitmap_clear(map: *mut c_ulong, start: c_uint, mut len: c_int) {
    let mut word_index = (start / BITS_PER_LONG_UINT) as c_ulong;
    let size = start.wrapping_add(len as c_uint);
    let mut bits_to_clear = (BITS_PER_LONG_UINT - (start % BITS_PER_LONG_UINT)) as c_int;
    let mut mask_to_clear = bitmap_first_word_mask(start as c_ulong);

    while len.wrapping_sub(bits_to_clear) >= 0 {
        // SAFETY: the upstream caller contract covers every word advanced
        // through by this loop.
        unsafe {
            write_word(
                map,
                word_index,
                read_word(map, word_index) & !mask_to_clear,
            );
        }
        len = len.wrapping_sub(bits_to_clear);
        bits_to_clear = BITS_PER_LONG_UINT as c_int;
        mask_to_clear = c_ulong::MAX;
        word_index = word_index.wrapping_add(1);
    }

    if len != 0 {
        mask_to_clear &= bitmap_last_word_mask(size);
        // SAFETY: the final partial region is inside the upstream caller's
        // writable bitmap contract.
        unsafe {
            write_word(
                map,
                word_index,
                read_word(map, word_index) & !mask_to_clear,
            );
        }
    }
}

/// Find a contiguous aligned zero area in a bitmap.
///
/// # Safety
///
/// `map` must reference readable bitmap storage covering `size` bits.
#[export]
pub unsafe extern "C" fn bitmap_find_next_zero_area_off(
    map: *mut c_ulong,
    size: c_ulong,
    start: c_ulong,
    nr: c_uint,
    align_mask: c_ulong,
    align_offset: c_ulong,
) -> c_ulong {
    let mut start = start;

    loop {
        // SAFETY: the bitmap storage contract is forwarded unchanged.
        start = unsafe { find_next_zero_bit_runtime(map, size, start) };
        if start >= size {
            break;
        }

        start = start
            .wrapping_add(align_offset)
            .wrapping_add(align_mask)
            & !align_mask;
        start = start.wrapping_sub(align_offset);
        let end = start.wrapping_add(nr as c_ulong);
        if end > size {
            break;
        }

        let off = start & !(BITS_PER_LONG_ULONG - 1);
        let word_offset = start / BITS_PER_LONG_ULONG;
        // SAFETY: the pointer adjustment and size argument are exactly
        // upstream's word-relative find-last-bit scan within the same bitmap.
        let i = unsafe {
            find_last_bit_runtime(
                map.add(word_offset as usize),
                end.wrapping_sub(off),
            )
        }
        .wrapping_add(off);
        if i >= end || i < start {
            return start;
        }

        start = i.wrapping_add(1);
    }

    size
}

/// Upstream static `bitmap_pos_to_ord` helper.
///
/// # Safety
///
/// `buf` must reference readable bitmap storage covering `nbits` bits.
#[export_name = "bitmap_pos_to_ord"]
unsafe extern "C" fn bitmap_pos_to_ord(
    buf: *const c_ulong,
    pos: c_uint,
    nbits: c_uint,
) -> c_int {
    // SAFETY: the explicit bounds check precedes the bit test, so the tested
    // bit is inside the caller's bitmap storage.
    if pos >= nbits || !unsafe { test_bit(pos as c_ulong, buf) } {
        return -1;
    }

    // SAFETY: `pos < nbits`, so the shorter weight scan is covered by the
    // original bitmap storage contract.
    unsafe { __bitmap_weight(buf, pos) as c_int }
}

/// Apply the map defined by `old` and `new` to `src`.
///
/// # Safety
///
/// All bitmap pointers must reference storage covering `nbits` bits; `dst`
/// must additionally be writable.  In-place operation returns unchanged as
/// upstream.
#[export]
pub unsafe extern "C" fn bitmap_remap(
    dst: *mut c_ulong,
    src: *const c_ulong,
    old: *const c_ulong,
    new: *const c_ulong,
    nbits: c_uint,
) {
    if dst == src as *mut c_ulong {
        return;
    }

    // SAFETY: destination covers `nbits` bits by the exported contract.
    unsafe { bitmap_zero_runtime(dst, nbits) };

    // SAFETY: `new` covers `nbits` bits.  Runtime nbits dispatches to this
    // object's upstream out-of-line weight implementation.
    let w = unsafe { __bitmap_weight(new, nbits) };
    let mut oldbit: c_uint = 0;

    loop {
        // SAFETY: `src` covers `nbits` bits.
        oldbit = unsafe {
            find_next_bit_runtime(src, nbits as c_ulong, oldbit as c_ulong)
        } as c_uint;
        if oldbit >= nbits {
            break;
        }

        // SAFETY: `old` covers `nbits` bits.
        let n = unsafe { bitmap_pos_to_ord(old, oldbit, nbits) };
        if n < 0 || w == 0 {
            // SAFETY: `oldbit` is in range because the scan returned it.
            unsafe { set_bit(oldbit as c_ulong, dst) };
        } else {
            let rem = unsigned_rem32(n as c_uint, w) as c_ulong;
            // SAFETY: `new` covers `nbits` bits.
            let target = unsafe { find_nth_bit_runtime(new, nbits, rem) };
            // SAFETY: the target bit index uses upstream's bit-string
            // contract exactly, including the saturated out-of-range case.
            unsafe { set_bit(target, dst) };
        }

        oldbit = oldbit.wrapping_add(1);
    }
}

/// Apply the map defined by `old` and `new` to one bit position.
///
/// # Safety
///
/// `old` and `new` must reference readable bitmap storage covering `bits`
/// bits after upstream's signed-to-unsigned conversion.
#[export]
pub unsafe extern "C" fn bitmap_bitremap(
    oldbit: c_int,
    old: *const c_ulong,
    new: *const c_ulong,
    bits: c_int,
) -> c_int {
    let bits_u = bits as c_uint;
    // SAFETY: bitmap storage contract is forwarded after upstream's exact
    // signed-to-unsigned conversion of `bits`.
    let w = unsafe { __bitmap_weight(new, bits_u) } as c_int;
    // SAFETY: as above; `oldbit` also undergoes the upstream conversion.
    let n = unsafe { bitmap_pos_to_ord(old, oldbit as c_uint, bits_u) };

    if n < 0 || w == 0 {
        oldbit
    } else {
        let rem = unsigned_rem32(n as c_uint, w as c_uint) as c_ulong;
        // SAFETY: bitmap storage contract is forwarded unchanged.
        unsafe { find_nth_bit_runtime(new, bits_u, rem) as c_int }
    }
}

/// Upstream NUMA-only `bitmap_onto` implementation.
///
/// # Safety
///
/// All bitmap pointers must reference storage covering `bits` bits; `dst`
/// must additionally be writable.
#[cfg(CONFIG_NUMA)]
#[export]
pub unsafe extern "C" fn bitmap_onto(
    dst: *mut c_ulong,
    orig: *const c_ulong,
    relmap: *const c_ulong,
    bits: c_uint,
) {
    if dst == orig as *mut c_ulong {
        return;
    }

    // SAFETY: destination covers `bits` bits.
    unsafe { bitmap_zero_runtime(dst, bits) };

    let mut m: c_uint = 0;
    let mut n: c_uint = 0;
    loop {
        // SAFETY: relmap covers `bits` bits.
        n = unsafe { find_next_bit_runtime(relmap, bits as c_ulong, n as c_ulong) } as c_uint;
        if n >= bits {
            break;
        }

        // SAFETY: `m` is the ordinal of the set bit `n` in relmap and is
        // consequently in range for valid upstream input; orig covers bits.
        if unsafe { test_bit(m as c_ulong, orig) } {
            // SAFETY: `n` is in range and dst is writable.
            unsafe { set_bit(n as c_ulong, dst) };
        }
        m = m.wrapping_add(1);
        n = n.wrapping_add(1);
    }
}

/// Upstream NUMA-only `bitmap_fold` implementation.
///
/// # Safety
///
/// Both bitmaps must reference storage covering `nbits` bits; `dst` must be
/// writable.  `sz` must be nonzero as in upstream.
#[cfg(CONFIG_NUMA)]
#[export]
pub unsafe extern "C" fn bitmap_fold(
    dst: *mut c_ulong,
    orig: *const c_ulong,
    sz: c_uint,
    nbits: c_uint,
) {
    if dst == orig as *mut c_ulong {
        return;
    }

    // SAFETY: destination covers `nbits` bits.
    unsafe { bitmap_zero_runtime(dst, nbits) };

    let mut oldbit: c_uint = 0;
    loop {
        // SAFETY: orig covers `nbits` bits.
        oldbit = unsafe {
            find_next_bit_runtime(orig, nbits as c_ulong, oldbit as c_ulong)
        } as c_uint;
        if oldbit >= nbits {
            break;
        }
        let folded = unsigned_rem32(oldbit, sz) as c_ulong;
        // SAFETY: the folded bit is the exact upstream target within the
        // caller-provided destination bit-string.
        unsafe { set_bit(folded, dst) };
        oldbit = oldbit.wrapping_add(1);
    }
}

/// Allocate an uninitialized bitmap.
///
/// # Safety
///
/// Allocation flags must be valid for the kernel allocator.  The returned
/// ownership contract is upstream's: the caller frees with `bitmap_free`.
#[export]
pub unsafe extern "C" fn bitmap_alloc(nbits: c_uint, flags: bindings::gfp_t) -> *mut c_ulong {
    let longs = ((nbits as c_ulong) + (BITS_PER_LONG_ULONG - 1)) / BITS_PER_LONG_ULONG;
    let bytes = longs.wrapping_mul(core::mem::size_of::<c_ulong>() as c_ulong);
    // SAFETY: upstream delegates allocation policy and failure behavior to
    // kmalloc_array; on 64-bit the u32 bit-count domain cannot overflow the
    // byte computation, so the oracle is a direct kmalloc tail call.
    unsafe { bindings::__kmalloc_noprof(bytes as usize, flags).cast::<c_ulong>() }
}

/// Allocate a zeroed bitmap.
///
/// # Safety
///
/// Same allocation and ownership contract as [`bitmap_alloc`].
#[export]
pub unsafe extern "C" fn bitmap_zalloc(nbits: c_uint, flags: bindings::gfp_t) -> *mut c_ulong {
    // SAFETY: exact upstream composition of bitmap_alloc with __GFP_ZERO.
    unsafe { bitmap_alloc(nbits, flags | bindings::__GFP_ZERO) }
}

/// Allocate an uninitialized bitmap on a NUMA node.
///
/// # Safety
///
/// Allocation flags and node must be valid for the kernel allocator.  The
/// returned ownership contract is upstream's.
#[export]
pub unsafe extern "C" fn bitmap_alloc_node(
    nbits: c_uint,
    flags: bindings::gfp_t,
    node: c_int,
) -> *mut c_ulong {
    let longs = ((nbits as c_ulong) + (BITS_PER_LONG_ULONG - 1)) / BITS_PER_LONG_ULONG;
    let bytes = longs.wrapping_mul(core::mem::size_of::<c_ulong>() as c_ulong);
    // SAFETY: exact upstream kmalloc_array_node composition for the same
    // overflow-free u32 bit-count domain.
    unsafe {
        bindings::__kmalloc_node_noprof(bytes as usize, flags, node).cast::<c_ulong>()
    }
}

/// Allocate a zeroed bitmap on a NUMA node.
///
/// # Safety
///
/// Same allocation and ownership contract as [`bitmap_alloc_node`].
#[export]
pub unsafe extern "C" fn bitmap_zalloc_node(
    nbits: c_uint,
    flags: bindings::gfp_t,
    node: c_int,
) -> *mut c_ulong {
    // SAFETY: exact upstream composition with __GFP_ZERO.
    unsafe { bitmap_alloc_node(nbits, flags | bindings::__GFP_ZERO, node) }
}

/// Free a bitmap allocation.
///
/// # Safety
///
/// `bitmap` must be null or a live allocation owned by the caller under the
/// kernel allocator's `kfree` contract.
#[export]
pub unsafe extern "C" fn bitmap_free(bitmap: *const c_ulong) {
    // SAFETY: the caller supplies upstream-owned allocation state and the
    // pointer is forwarded unchanged to kfree.
    unsafe { bindings::kfree(bitmap.cast::<c_void>()) }
}

/// Upstream devres release callback for bitmap allocations.
///
/// # Safety
///
/// `data` must be the bitmap pointer registered by `devm_bitmap_alloc`.
#[export_name = "devm_bitmap_free"]
unsafe extern "C" fn devm_bitmap_free(data: *mut c_void) {
    // SAFETY: devres passes exactly the registered allocation pointer.
    unsafe { bitmap_free(data.cast::<c_ulong>()) }
}

/// Allocate a device-managed bitmap.
///
/// # Safety
///
/// `dev` must be a live device suitable for devres registration, and the
/// allocation flags must be valid.  Ownership follows upstream devres rules.
#[export]
pub unsafe extern "C" fn devm_bitmap_alloc(
    dev: *mut bindings::device,
    nbits: c_uint,
    flags: bindings::gfp_t,
) -> *mut c_ulong {
    // SAFETY: allocation contract is upstream bitmap_alloc's.
    let bitmap = unsafe { bitmap_alloc(nbits, flags) };
    if bitmap.is_null() {
        return core::ptr::null_mut();
    }

    // SAFETY: `dev` is valid under the caller contract, the action callback
    // is the exact upstream local release function, and the action name is
    // the upstream stringize result.
    let ret = unsafe {
        bindings::__devm_add_action(
            dev,
            Some(devm_bitmap_free),
            bitmap.cast::<c_void>(),
            b"devm_bitmap_free\0".as_ptr().cast(),
        )
    };
    if ret != 0 {
        // SAFETY: upstream `devm_add_action_or_reset` invokes the action on
        // registration failure; ownership of the allocation is still local.
        unsafe { devm_bitmap_free(bitmap.cast::<c_void>()) };
        return core::ptr::null_mut();
    }

    bitmap
}

/// Allocate a zeroed device-managed bitmap.
///
/// # Safety
///
/// Same device, allocation, and ownership contract as [`devm_bitmap_alloc`].
#[export]
pub unsafe extern "C" fn devm_bitmap_zalloc(
    dev: *mut bindings::device,
    nbits: c_uint,
    flags: bindings::gfp_t,
) -> *mut c_ulong {
    // SAFETY: exact upstream composition with __GFP_ZERO.
    unsafe { devm_bitmap_alloc(dev, nbits, flags | bindings::__GFP_ZERO) }
}

/// Copy bits from a u32 array into a bitmap on the 64-bit target.
///
/// # Safety
///
/// `buf` must be readable for `DIV_ROUND_UP(nbits, 32)` elements and `bitmap`
/// writable for the complete unsigned-long words covered by `nbits`.
#[export]
pub unsafe extern "C" fn bitmap_from_arr32(
    bitmap: *mut c_ulong,
    buf: *const bindings::u32_,
    nbits: c_uint,
) {
    let halfwords = nbits.wrapping_add(31) / 32;
    let mut i: c_uint = 0;

    while i < halfwords {
        let word = (i / 2) as c_ulong;
        // SAFETY: loop bounds exactly cover upstream's u32 input and bitmap
        // output arrays.
        unsafe {
            write_word(bitmap, word, core::ptr::read(buf.add(i as usize)) as c_ulong);
        }
        i = i.wrapping_add(1);
        if i < halfwords {
            let word = (i / 2) as c_ulong;
            // SAFETY: as above; this is upstream's paired-high-halfword read
            // and OR into the same destination word.
            unsafe {
                let high = (core::ptr::read(buf.add(i as usize)) as c_ulong) << 32;
                write_word(bitmap, word, read_word(bitmap, word) | high);
            }
        }
        i = i.wrapping_add(1);
    }

    if nbits % BITS_PER_LONG_UINT != 0 {
        let word = halfwords.wrapping_sub(1) as c_ulong / 2;
        // SAFETY: nonzero nbits with a partial long implies the halfword
        // index exists and destination word is covered.
        unsafe {
            write_word(
                bitmap,
                word,
                read_word(bitmap, word) & bitmap_last_word_mask(nbits),
            );
        }
    }
}

/// Copy bits from a bitmap into a u32 array on the 64-bit target.
///
/// # Safety
///
/// `bitmap` must be readable over `nbits` bits and `buf` writable for
/// `DIV_ROUND_UP(nbits, 32)` elements.
#[export]
pub unsafe extern "C" fn bitmap_to_arr32(
    buf: *mut bindings::u32_,
    bitmap: *const c_ulong,
    nbits: c_uint,
) {
    let halfwords = nbits.wrapping_add(31) / 32;
    let mut i: c_uint = 0;

    while i < halfwords {
        let word = (i / 2) as c_ulong;
        // SAFETY: loop bounds exactly cover upstream's bitmap input and u32
        // output arrays.
        unsafe {
            core::ptr::write(
                buf.add(i as usize),
                (read_word(bitmap, word) & (u32::MAX as c_ulong)) as bindings::u32_,
            );
        }
        i = i.wrapping_add(1);
        if i < halfwords {
            let word = (i / 2) as c_ulong;
            // SAFETY: as above; this is upstream's high-halfword extraction.
            unsafe {
                core::ptr::write(
                    buf.add(i as usize),
                    (read_word(bitmap, word) >> 32) as bindings::u32_,
                );
            }
        }
        i = i.wrapping_add(1);
    }

    if nbits % BITS_PER_LONG_UINT != 0 {
        let idx = halfwords.wrapping_sub(1) as usize;
        let shift = nbits.wrapping_neg() & 31;
        // SAFETY: nonzero nbits with a partial u32 tail implies this output
        // element exists and is covered by the caller contract.
        unsafe {
            let old = core::ptr::read(buf.add(idx));
            core::ptr::write(buf.add(idx), old & (u32::MAX >> shift));
        }
    }
}

// ---- Config-inactive upstream surface on this 64-bit target ----
//
// These converters are the complete upstream `BITS_PER_LONG == 32` surface.
// They are parsed here for source faithfulness but not emitted in the x86-64
// oracle.

/// Upstream 32-bit-target `bitmap_from_arr64` implementation.
///
/// # Safety
///
/// `buf` must be readable for the u64 elements covered by `nbits`, and
/// `bitmap` writable for the corresponding 32-bit unsigned-long words.
#[cfg(target_pointer_width = "32")]
#[export]
pub unsafe extern "C" fn bitmap_from_arr64(
    mut bitmap: *mut c_ulong,
    mut buf: *const bindings::u64_,
    nbits: c_uint,
) {
    let mut n = nbits as c_int;
    while n > 0 {
        // SAFETY: upstream's counted loop covers this input element and
        // output word pair.
        unsafe {
            let val = core::ptr::read(buf);
            buf = buf.add(1);
            core::ptr::write(bitmap, val as c_ulong);
            bitmap = bitmap.add(1);
            if n > 32 {
                core::ptr::write(bitmap, (val >> 32) as c_ulong);
                bitmap = bitmap.add(1);
            }
        }
        n = n.wrapping_sub(64);
    }

    if nbits % 32 != 0 {
        // SAFETY: upstream deliberately indexes the preceding word after the
        // pointer walk when a partial tail exists.
        unsafe {
            let prev = bitmap.sub(1);
            core::ptr::write(
                prev,
                core::ptr::read(prev) & bitmap_last_word_mask(nbits),
            );
        }
    }
}

/// Upstream 32-bit-target `bitmap_to_arr64` implementation.
///
/// # Safety
///
/// `bitmap` must be readable over `nbits` bits and `buf` writable for the
/// corresponding u64 elements.
#[cfg(target_pointer_width = "32")]
#[export]
pub unsafe extern "C" fn bitmap_to_arr64(
    mut buf: *mut bindings::u64_,
    mut bitmap: *const c_ulong,
    nbits: c_uint,
) {
    let end = unsafe { bitmap.add(bits_to_longs(nbits) as usize) };
    while bitmap < end {
        // SAFETY: the counted word walk exactly matches upstream's valid
        // input/output storage.
        unsafe {
            let mut val = core::ptr::read(bitmap) as bindings::u64_;
            bitmap = bitmap.add(1);
            if bitmap < end {
                val |= (core::ptr::read(bitmap) as bindings::u64_) << 32;
                bitmap = bitmap.add(1);
            }
            core::ptr::write(buf, val);
            buf = buf.add(1);
        }
    }

    if nbits % 64 != 0 {
        // SAFETY: upstream deliberately indexes the preceding output element
        // after the pointer walk when a partial tail exists.
        unsafe {
            let prev = buf.sub(1);
            let high = nbits.wrapping_sub(1) % 64;
            let mask = if high == 63 {
                u64::MAX
            } else {
                (1_u64 << (high + 1)).wrapping_sub(1)
            };
            core::ptr::write(prev, core::ptr::read(prev) & mask);
        }
    }
}

macro_rules! emit_bitmap_exports {
    ($($sym:ident => $license:literal),+ $(,)?) => {
        #[cfg(target_pointer_width = "64")]
        core::arch::global_asm!(
            ".section \".export_symbol\", \"a\"",
            $(
                concat!("__export_symbol_", stringify!($sym), ":"),
                concat!(".asciz \"", $license, "\""),
                ".ascii \"\\0\"",
                ".balign 8",
                concat!(".quad ", stringify!($sym)),
            )+
            ".previous",
        );

        #[cfg(not(target_pointer_width = "64"))]
        core::arch::global_asm!(
            ".section \".export_symbol\", \"a\"",
            $(
                concat!("__export_symbol_", stringify!($sym), ":"),
                concat!(".asciz \"", $license, "\""),
                ".ascii \"\\0\"",
                ".balign 4",
                concat!(".long ", stringify!($sym)),
            )+
            ".previous",
        );
    };
}

// Upstream export order is exact source order.  One macro-generated assembly
// item preserves that order; separate global_asm! items are not a reliable
// ordering mechanism in LLVM integrated-assembler output.  The two devres
// records are GPL-only exactly as upstream; all others in this object are
// plain exports.
emit_bitmap_exports!(
    __bitmap_equal => "",
    __bitmap_or_equal => "",
    __bitmap_complement => "",
    __bitmap_shift_right => "",
    __bitmap_shift_left => "",
    bitmap_cut => "",
    __bitmap_and => "",
    __bitmap_or => "",
    __bitmap_xor => "",
    __bitmap_andnot => "",
    __bitmap_replace => "",
    __bitmap_intersects => "",
    __bitmap_subset => "",
    __bitmap_weight => "",
    __bitmap_weight_and => "",
    __bitmap_weight_andnot => "",
    __bitmap_weighted_or => "",
    __bitmap_weighted_xor => "",
    __bitmap_set => "",
    __bitmap_clear => "",
    bitmap_find_next_zero_area_off => "",
    bitmap_remap => "",
    bitmap_bitremap => "",
    bitmap_alloc => "",
    bitmap_zalloc => "",
    bitmap_alloc_node => "",
    bitmap_zalloc_node => "",
    bitmap_free => "",
    devm_bitmap_alloc => "GPL",
    devm_bitmap_zalloc => "GPL",
    bitmap_from_arr32 => "",
    bitmap_to_arr32 => "",
);
