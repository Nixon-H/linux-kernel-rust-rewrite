// SPDX-License-Identifier: GPL-2.0-only
//! Pure-Rust migration of Linux 7.3.7 lib/bitmap.c — exact transcription.
//! No C fallback implementation, no C export shim.

use kernel::bindings;
use kernel::ffi::{c_int, c_uint, c_ulong, c_void};
use kernel::prelude::*;

const BITS_PER_LONG: c_uint = usize::BITS;

#[inline(always)]
const fn bits_to_longs(bits: c_uint) -> c_uint {
    ((bits as c_ulong).wrapping_add(BITS_PER_LONG as c_ulong - 1) / BITS_PER_LONG as c_ulong) as c_uint
}

#[inline(always)]
const fn bit_word(bit: c_uint) -> c_uint {
    bit / BITS_PER_LONG
}

#[inline(always)]
const fn bitmap_last_word_mask(bits: c_uint) -> c_ulong {
    (!0usize) >> ((BITS_PER_LONG.wrapping_sub(bits % BITS_PER_LONG)) % BITS_PER_LONG) as usize
}

#[inline(always)]
const fn bitmap_first_word_mask(start: c_uint) -> c_ulong {
    !0usize << (start % BITS_PER_LONG) as usize
}

#[inline(always)]
fn hweight_long(x: c_ulong) -> c_uint {
    (x as usize).count_ones()
}

#[inline(always)]
unsafe fn test_bit_pure(bit: c_uint, bitmap: *const c_ulong) -> bool {
    unsafe { (*bitmap.add(bit_word(bit) as usize) >> (bit % BITS_PER_LONG)) & 1 != 0 }
}

#[inline(always)]
unsafe fn set_bit_pure(bit: c_uint, bitmap: *mut c_ulong) {
    unsafe {
        let p = bitmap.add(bit_word(bit) as usize);
        *p |= 1usize << (bit % BITS_PER_LONG) as usize;
    }
}

unsafe fn bitmap_zero_pure(dst: *mut c_ulong, bits: c_uint) {
    unsafe {
        core::ptr::write_bytes(dst as *mut u8, 0, bits_to_longs(bits) as usize * core::mem::size_of::<c_ulong>());
    }
}

unsafe extern "C" {
    fn __find_nth_bit(addr: *const c_ulong, size: c_ulong, n: c_ulong) -> c_ulong;
    fn _find_next_bit(addr: *const c_ulong, size: c_ulong, offset: c_ulong) -> c_ulong;
    fn _find_next_zero_bit(addr: *const c_ulong, size: c_ulong, offset: c_ulong) -> c_ulong;
    fn _find_last_bit(addr: *const c_ulong, size: c_ulong) -> c_ulong;
}

macro_rules! bitmap_weight_impl {
    ($fetch:expr, $bitmap:ident, $bits:ident) => {{
        let mut w = 0u32;
        let full = $bits / BITS_PER_LONG;
        for idx in 0..full {
            w += hweight_long($fetch(idx));
        }
        if $bits % BITS_PER_LONG != 0 {
            w += hweight_long($fetch(full) & bitmap_last_word_mask($bits));
        }
        w
    }};
}

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn __bitmap_equal(
    bitmap1: *const c_ulong,
    bitmap2: *const c_ulong,
    bits: c_uint,
) -> bool {
    unsafe {
        let lim = bits / BITS_PER_LONG;
        for k in 0..lim {
            if *bitmap1.add(k as usize) != *bitmap2.add(k as usize) {
                return false;
            }
        }

        if bits % BITS_PER_LONG != 0 {
            if (*bitmap1.add(lim as usize) ^ *bitmap2.add(lim as usize))
                & bitmap_last_word_mask(bits)
                != 0
            {
                return false;
            }
        }

        true
    }
}
kernel::export_c_symbol!(__bitmap_equal);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn __bitmap_or_equal(
    bitmap1: *const c_ulong,
    bitmap2: *const c_ulong,
    bitmap3: *const c_ulong,
    bits: c_uint,
) -> bool {
    unsafe {
        let lim = bits / BITS_PER_LONG;
        for k in 0..lim {
            if (*bitmap1.add(k as usize) | *bitmap2.add(k as usize)) != *bitmap3.add(k as usize) {
                return false;
            }
        }

        if bits % BITS_PER_LONG == 0 {
            return true;
        }

        let k = lim;
        let tmp = (*bitmap1.add(k as usize) | *bitmap2.add(k as usize)) ^ *bitmap3.add(k as usize);
        (tmp & bitmap_last_word_mask(bits)) == 0
    }
}
kernel::export_c_symbol!(__bitmap_or_equal);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn __bitmap_complement(
    dst: *mut c_ulong,
    src: *const c_ulong,
    bits: c_uint,
) {
    unsafe {
        let lim = bits_to_longs(bits);
        for k in 0..lim {
            *dst.add(k as usize) = !*src.add(k as usize);
        }
    }
}
kernel::export_c_symbol!(__bitmap_complement);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn __bitmap_shift_right(
    dst: *mut c_ulong,
    src: *const c_ulong,
    shift: c_uint,
    nbits: c_uint,
) {
    unsafe {
        let lim = bits_to_longs(nbits);
        let off = shift / BITS_PER_LONG;
        let rem = shift % BITS_PER_LONG;
        let mask = bitmap_last_word_mask(nbits);
        let mut k = 0u32;
        while off + k < lim {
            let upper;
            if rem == 0 || off + k + 1 >= lim {
                upper = 0;
            } else {
                let mut u = *src.add((off + k + 1) as usize);
                if off + k + 1 == lim - 1 {
                    u &= mask;
                }
                upper = u << (BITS_PER_LONG - rem) as usize;
            }
            let mut lower = *src.add((off + k) as usize);
            if off + k == lim - 1 {
                lower &= mask;
            }
            lower >>= rem as usize;
            *dst.add(k as usize) = lower | upper;
            k += 1;
        }
        if off != 0 {
            core::ptr::write_bytes(
                dst.add((lim - off) as usize) as *mut u8,
                0,
                off as usize * core::mem::size_of::<c_ulong>(),
            );
        }
    }
}
kernel::export_c_symbol!(__bitmap_shift_right);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn __bitmap_shift_left(
    dst: *mut c_ulong,
    src: *const c_ulong,
    shift: c_uint,
    nbits: c_uint,
) {
    unsafe {
        let lim = bits_to_longs(nbits) as i32;
        let off = shift / BITS_PER_LONG;
        let rem = shift % BITS_PER_LONG;
        let mut k = lim - off as i32 - 1;
        while k >= 0 {
            let lower;
            if rem != 0 && k > 0 {
                lower = *src.add((k - 1) as usize) >> (BITS_PER_LONG - rem) as usize;
            } else {
                lower = 0;
            }
            let upper = *src.add(k as usize) << rem as usize;
            *dst.add((k + off as i32) as usize) = lower | upper;
            k -= 1;
        }
        if off != 0 {
            core::ptr::write_bytes(dst as *mut u8, 0, off as usize * core::mem::size_of::<c_ulong>());
        }
    }
}
kernel::export_c_symbol!(__bitmap_shift_left);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn bitmap_cut(
    dst: *mut c_ulong,
    src: *const c_ulong,
    first: c_uint,
    cut: c_uint,
    nbits: c_uint,
) {
    unsafe {
        let len = bits_to_longs(nbits);
        let mut keep = 0usize;

        if first % BITS_PER_LONG != 0 {
            keep = *src.add((first / BITS_PER_LONG) as usize)
                & (!0usize >> (BITS_PER_LONG - first % BITS_PER_LONG) as usize);
        }

        core::ptr::copy(src, dst, len as usize);

        for _ in 0..cut {
            let mut i = (first / BITS_PER_LONG) as usize;
            while i < len as usize {
                let carry = if i < len as usize - 1 {
                    *dst.add(i + 1) & 1
                } else {
                    0
                };
                *dst.add(i) = (*dst.add(i) >> 1) | (carry << (BITS_PER_LONG - 1) as usize);
                i += 1;
            }
        }

        let fw = (first / BITS_PER_LONG) as usize;
        *dst.add(fw) &= !0usize << (first % BITS_PER_LONG) as usize;
        *dst.add(fw) |= keep;
    }
}
kernel::export_c_symbol!(bitmap_cut);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn __bitmap_and(
    dst: *mut c_ulong,
    bitmap1: *const c_ulong,
    bitmap2: *const c_ulong,
    bits: c_uint,
) -> bool {
    unsafe {
        let lim = bits / BITS_PER_LONG;
        let mut result = 0usize;

        for k in 0..lim {
            let v = *bitmap1.add(k as usize) & *bitmap2.add(k as usize);
            *dst.add(k as usize) = v;
            result |= v;
        }
        if bits % BITS_PER_LONG != 0 {
            let v = *bitmap1.add(lim as usize) & *bitmap2.add(lim as usize) & bitmap_last_word_mask(bits);
            *dst.add(lim as usize) = v;
            result |= v;
        }
        result != 0
    }
}
kernel::export_c_symbol!(__bitmap_and);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn __bitmap_or(
    dst: *mut c_ulong,
    bitmap1: *const c_ulong,
    bitmap2: *const c_ulong,
    bits: c_uint,
) {
    unsafe {
        let nr = bits_to_longs(bits);
        for k in 0..nr {
            *dst.add(k as usize) = *bitmap1.add(k as usize) | *bitmap2.add(k as usize);
        }
    }
}
kernel::export_c_symbol!(__bitmap_or);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn __bitmap_xor(
    dst: *mut c_ulong,
    bitmap1: *const c_ulong,
    bitmap2: *const c_ulong,
    bits: c_uint,
) {
    unsafe {
        let nr = bits_to_longs(bits);
        for k in 0..nr {
            *dst.add(k as usize) = *bitmap1.add(k as usize) ^ *bitmap2.add(k as usize);
        }
    }
}
kernel::export_c_symbol!(__bitmap_xor);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn __bitmap_andnot(
    dst: *mut c_ulong,
    bitmap1: *const c_ulong,
    bitmap2: *const c_ulong,
    bits: c_uint,
) -> bool {
    unsafe {
        let lim = bits / BITS_PER_LONG;
        let mut result = 0usize;

        for k in 0..lim {
            let v = *bitmap1.add(k as usize) & !*bitmap2.add(k as usize);
            *dst.add(k as usize) = v;
            result |= v;
        }
        if bits % BITS_PER_LONG != 0 {
            let v = *bitmap1.add(lim as usize) & !*bitmap2.add(lim as usize) & bitmap_last_word_mask(bits);
            *dst.add(lim as usize) = v;
            result |= v;
        }
        result != 0
    }
}
kernel::export_c_symbol!(__bitmap_andnot);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn __bitmap_replace(
    dst: *mut c_ulong,
    old: *const c_ulong,
    new: *const c_ulong,
    mask: *const c_ulong,
    nbits: c_uint,
) {
    unsafe {
        let nr = bits_to_longs(nbits);
        for k in 0..nr {
            *dst.add(k as usize) =
                (*old.add(k as usize) & !*mask.add(k as usize)) | (*new.add(k as usize) & *mask.add(k as usize));
        }
    }
}
kernel::export_c_symbol!(__bitmap_replace);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn __bitmap_intersects(
    bitmap1: *const c_ulong,
    bitmap2: *const c_ulong,
    bits: c_uint,
) -> bool {
    unsafe {
        let lim = bits / BITS_PER_LONG;
        for k in 0..lim {
            if *bitmap1.add(k as usize) & *bitmap2.add(k as usize) != 0 {
                return true;
            }
        }

        if bits % BITS_PER_LONG != 0 {
            if (*bitmap1.add(lim as usize) & *bitmap2.add(lim as usize)) & bitmap_last_word_mask(bits) != 0 {
                return true;
            }
        }
        false
    }
}
kernel::export_c_symbol!(__bitmap_intersects);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn __bitmap_subset(
    bitmap1: *const c_ulong,
    bitmap2: *const c_ulong,
    bits: c_uint,
) -> bool {
    unsafe {
        let lim = bits / BITS_PER_LONG;
        for k in 0..lim {
            if *bitmap1.add(k as usize) & !*bitmap2.add(k as usize) != 0 {
                return false;
            }
        }

        if bits % BITS_PER_LONG != 0 {
            if (*bitmap1.add(lim as usize) & !*bitmap2.add(lim as usize)) & bitmap_last_word_mask(bits) != 0 {
                return false;
            }
        }
        true
    }
}
kernel::export_c_symbol!(__bitmap_subset);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn __bitmap_weight(bitmap: *const c_ulong, bits: c_uint) -> c_uint {
    unsafe { bitmap_weight_impl!(|idx| *bitmap.add(idx as usize), bitmap, bits) }
}
kernel::export_c_symbol!(__bitmap_weight);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn __bitmap_weight_and(
    bitmap1: *const c_ulong,
    bitmap2: *const c_ulong,
    bits: c_uint,
) -> c_uint {
    unsafe {
        bitmap_weight_impl!(|idx| *bitmap1.add(idx as usize) & *bitmap2.add(idx as usize), bitmap1, bits)
    }
}
kernel::export_c_symbol!(__bitmap_weight_and);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn __bitmap_weight_andnot(
    bitmap1: *const c_ulong,
    bitmap2: *const c_ulong,
    bits: c_uint,
) -> c_uint {
    unsafe {
        bitmap_weight_impl!(|idx| *bitmap1.add(idx as usize) & !*bitmap2.add(idx as usize), bitmap1, bits)
    }
}
kernel::export_c_symbol!(__bitmap_weight_andnot);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn __bitmap_weighted_or(
    dst: *mut c_ulong,
    bitmap1: *const c_ulong,
    bitmap2: *const c_ulong,
    bits: c_uint,
) -> c_uint {
    unsafe {
        bitmap_weight_impl!(|idx| {
            let v = *bitmap1.add(idx as usize) | *bitmap2.add(idx as usize);
            *dst.add(idx as usize) = v;
            v
        }, bitmap1, bits)
    }
}
kernel::export_c_symbol!(__bitmap_weighted_or);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn __bitmap_weighted_xor(
    dst: *mut c_ulong,
    bitmap1: *const c_ulong,
    bitmap2: *const c_ulong,
    bits: c_uint,
) -> c_uint {
    unsafe {
        bitmap_weight_impl!(|idx| {
            let v = *bitmap1.add(idx as usize) ^ *bitmap2.add(idx as usize);
            *dst.add(idx as usize) = v;
            v
        }, bitmap1, bits)
    }
}
kernel::export_c_symbol!(__bitmap_weighted_xor);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn __bitmap_set(map: *mut c_ulong, start: c_uint, len: c_int) {
    unsafe {
        let mut p = map.add(bit_word(start) as usize);
        let size = (start as i64 + len as i64) as c_uint;
        let mut len = len;
        let mut bits_to_set = (BITS_PER_LONG - (start % BITS_PER_LONG)) as c_int;
        let mut mask_to_set = bitmap_first_word_mask(start);

        while len - bits_to_set >= 0 {
            *p |= mask_to_set;
            len -= bits_to_set;
            bits_to_set = BITS_PER_LONG as c_int;
            mask_to_set = !0usize;
            p = p.add(1);
        }
        if len != 0 {
            mask_to_set &= bitmap_last_word_mask(size);
            *p |= mask_to_set;
        }
    }
}
kernel::export_c_symbol!(__bitmap_set);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn __bitmap_clear(map: *mut c_ulong, start: c_uint, len: c_int) {
    unsafe {
        let mut p = map.add(bit_word(start) as usize);
        let size = (start as i64 + len as i64) as c_uint;
        let mut len = len;
        let mut bits_to_clear = (BITS_PER_LONG - (start % BITS_PER_LONG)) as c_int;
        let mut mask_to_clear = bitmap_first_word_mask(start);

        while len - bits_to_clear >= 0 {
            *p &= !mask_to_clear;
            len -= bits_to_clear;
            bits_to_clear = BITS_PER_LONG as c_int;
            mask_to_clear = !0usize;
            p = p.add(1);
        }
        if len != 0 {
            mask_to_clear &= bitmap_last_word_mask(size);
            *p &= !mask_to_clear;
        }
    }
}
kernel::export_c_symbol!(__bitmap_clear);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn bitmap_find_next_zero_area_off(
    map: *mut c_ulong,
    size: c_ulong,
    start: c_ulong,
    nr: c_uint,
    align_mask: c_ulong,
    align_offset: c_ulong,
) -> c_ulong {
    unsafe {
        let mut start = start;
        // for_each_clear_bit_from(start, map, size)
        loop {
            start = _find_next_zero_bit(map as *const c_ulong, size, start);
            if start >= size {
                break;
            }
            start = (start + align_offset).wrapping_add(align_mask) & !align_mask;
            start = start.wrapping_sub(align_offset);
            let end = start + nr as c_ulong;
            if end > size {
                break;
            }

            let off = start & !(BITS_PER_LONG as c_ulong - 1);
            let i = _find_last_bit(
                (map as *const c_ulong).add((start / BITS_PER_LONG as c_ulong) as usize),
                end - off,
            ) + off;
            if i >= end || i < start {
                return start;
            }

            start = i + 1;
            // recompute via loop iteration: emulate the macro which continues
            // scanning from the updated start. The upstream loop re-enters
            // for_each_clear_bit_from with the new start.
        }

        size
    }
}
kernel::export_c_symbol!(bitmap_find_next_zero_area_off);

unsafe fn bitmap_pos_to_ord(buf: *const c_ulong, pos: c_uint, nbits: c_uint) -> c_int {
    unsafe {
        if pos >= nbits || !test_bit_pure(pos, buf) {
            return -1;
        }

        __bitmap_weight(buf, pos) as c_int
    }
}

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn bitmap_remap(
    dst: *mut c_ulong,
    src: *const c_ulong,
    old: *const c_ulong,
    new: *const c_ulong,
    nbits: c_uint,
) {
    unsafe {
        if dst == src as *mut c_ulong {
            return;
        }
        bitmap_zero_pure(dst, nbits);

        let w = __bitmap_weight(new, nbits) as c_ulong;
        // for_each_set_bit(oldbit, src, nbits)
        let mut oldbit = 0usize;
        loop {
            oldbit = _find_next_bit(src, nbits as c_ulong, oldbit) as usize;
            if oldbit >= nbits as usize {
                break;
            }
            let n = bitmap_pos_to_ord(old, oldbit as c_uint, nbits);

            if n < 0 || w == 0 {
                set_bit_pure(oldbit as c_uint, dst);
            } else {
                let t = __find_nth_bit(new, nbits as c_ulong, (n as c_ulong) % w);
                set_bit_pure(t as c_uint, dst);
            }
            oldbit += 1;
        }
    }
}
kernel::export_c_symbol!(bitmap_remap);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn bitmap_bitremap(
    oldbit: c_int,
    old: *const c_ulong,
    new: *const c_ulong,
    bits: c_int,
) -> c_int {
    unsafe {
        let w = __bitmap_weight(new, bits as c_uint) as c_int;
        let n = bitmap_pos_to_ord(old, oldbit as c_uint, bits as c_uint);
        if n < 0 || w == 0 {
            oldbit
        } else {
            __find_nth_bit(new, bits as c_ulong, (n % w) as c_ulong) as c_int
        }
    }
}
kernel::export_c_symbol!(bitmap_bitremap);

#[cfg(CONFIG_NUMA = "y")]
mod numa_impl {
    use super::*;

    /// # Safety
    /// Upstream contract.
    #[export]
    pub unsafe extern "C" fn bitmap_onto(
        dst: *mut c_ulong,
        orig: *const c_ulong,
        relmap: *const c_ulong,
        bits: c_uint,
    ) {
        unsafe {
            if dst == orig as *mut c_ulong {
                return;
            }
            bitmap_zero_pure(dst, bits);
            let mut m = 0u32;
            let mut n = 0usize;
            loop {
                n = _find_next_bit(relmap, bits as c_ulong, n) as usize;
                if n >= bits as usize {
                    break;
                }
                if test_bit_pure(m, orig) {
                    set_bit_pure(n as c_uint, dst);
                }
                m += 1;
                n += 1;
            }
        }
    }

    /// # Safety
    /// Upstream contract.
    #[export]
    pub unsafe extern "C" fn bitmap_fold(
        dst: *mut c_ulong,
        orig: *const c_ulong,
        sz: c_uint,
        nbits: c_uint,
    ) {
        unsafe {
            if dst == orig as *mut c_ulong {
                return;
            }
            bitmap_zero_pure(dst, nbits);
            let mut oldbit = 0usize;
            loop {
                oldbit = _find_next_bit(orig, nbits as c_ulong, oldbit) as usize;
                if oldbit >= nbits as usize {
                    break;
                }
                set_bit_pure(oldbit as c_uint % sz, dst);
                oldbit += 1;
            }
        }
    }
}

#[inline(always)]
fn gfp_zero() -> bindings::gfp_t {
    (1u32 << (bindings::___GFP_ZERO_BIT as u32)) as bindings::gfp_t
}

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn bitmap_alloc(nbits: c_uint, flags: bindings::gfp_t) -> *mut c_ulong {
    unsafe {
        bindings::kfifo_kmalloc_array_node(bits_to_longs(nbits) as usize, core::mem::size_of::<c_ulong>(), flags, -1)
            as *mut c_ulong
    }
}
kernel::export_c_symbol!(bitmap_alloc);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn bitmap_zalloc(nbits: c_uint, flags: bindings::gfp_t) -> *mut c_ulong {
    unsafe { bitmap_alloc(nbits, flags | gfp_zero()) }
}
kernel::export_c_symbol!(bitmap_zalloc);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn bitmap_alloc_node(
    nbits: c_uint,
    flags: bindings::gfp_t,
    node: c_int,
) -> *mut c_ulong {
    unsafe {
        bindings::kfifo_kmalloc_array_node(bits_to_longs(nbits) as usize, core::mem::size_of::<c_ulong>(), flags, node)
            as *mut c_ulong
    }
}
kernel::export_c_symbol!(bitmap_alloc_node);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn bitmap_zalloc_node(
    nbits: c_uint,
    flags: bindings::gfp_t,
    node: c_int,
) -> *mut c_ulong {
    unsafe { bitmap_alloc_node(nbits, flags | gfp_zero(), node) }
}
kernel::export_c_symbol!(bitmap_zalloc_node);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn bitmap_free(bitmap: *const c_ulong) {
    unsafe { bindings::kfree(bitmap as *const c_void) }
}
kernel::export_c_symbol!(bitmap_free);

unsafe extern "C" fn devm_bitmap_free(data: *mut c_void) {
    unsafe { bitmap_free(data as *const c_ulong) }
}

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn devm_bitmap_alloc(
    dev: *mut bindings::device,
    nbits: c_uint,
    flags: bindings::gfp_t,
) -> *mut c_ulong {
    unsafe {
        let bitmap = bitmap_alloc(nbits, flags);
        if bitmap.is_null() {
            return core::ptr::null_mut();
        }
        let ret = bindings::devm_add_action_or_reset(
            dev,
            Some(devm_bitmap_free),
            bitmap as *mut c_void,
        );
        if ret != 0 {
            return core::ptr::null_mut();
        }
        bitmap
    }
}
kernel::export_c_symbol_gpl!(devm_bitmap_alloc);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn devm_bitmap_zalloc(
    dev: *mut bindings::device,
    nbits: c_uint,
    flags: bindings::gfp_t,
) -> *mut c_ulong {
    unsafe { devm_bitmap_alloc(dev, nbits, flags | gfp_zero()) }
}
kernel::export_c_symbol_gpl!(devm_bitmap_zalloc);

/// # Safety
/// Upstream contract.
#[cfg(target_pointer_width = "64")]
#[export]
pub unsafe extern "C" fn bitmap_from_arr32(
    bitmap: *mut c_ulong,
    buf: *const u32,
    nbits: c_uint,
) {
    unsafe {
        let halfwords = nbits.div_ceil(32);
        let mut i = 0u32;
        while i < halfwords {
            *bitmap.add((i / 2) as usize) = *buf.add(i as usize) as c_ulong;
            i += 1;
            if i < halfwords {
                *bitmap.add((i / 2) as usize) |= (*buf.add(i as usize) as c_ulong) << 32;
            }
            i += 1;
        }
        if nbits % BITS_PER_LONG != 0 {
            let idx = ((halfwords - 1) / 2) as usize;
            *bitmap.add(idx) &= bitmap_last_word_mask(nbits);
        }
    }
}
#[cfg(target_pointer_width = "64")]
kernel::export_c_symbol!(bitmap_from_arr32);

/// # Safety
/// Upstream contract.
#[cfg(target_pointer_width = "64")]
#[export]
pub unsafe extern "C" fn bitmap_to_arr32(
    buf: *mut u32,
    bitmap: *const c_ulong,
    nbits: c_uint,
) {
    unsafe {
        let halfwords = nbits.div_ceil(32);
        let mut i = 0u32;
        while i < halfwords {
            *buf.add(i as usize) = (*bitmap.add((i / 2) as usize) & u32::MAX as usize) as u32;
            i += 1;
            if i < halfwords {
                *buf.add(i as usize) = (*bitmap.add((i / 2) as usize) >> 32) as u32;
            }
            i += 1;
        }
        if nbits % BITS_PER_LONG != 0 {
            let idx = (halfwords - 1) as usize;
            *buf.add(idx) &= (u32::MAX >> ((0u32.wrapping_sub(nbits)) & 31)) as u32;
        }
    }
}
#[cfg(target_pointer_width = "64")]
kernel::export_c_symbol!(bitmap_to_arr32);


/// # Safety
/// Upstream contract.
#[cfg(target_pointer_width = "32")]
#[export]
pub unsafe extern "C" fn bitmap_from_arr64(
    bitmap: *mut c_ulong,
    buf: *const u64,
    nbits: c_uint,
) {
    unsafe {
        let mut bitmap = bitmap;
        let mut buf = buf;
        let mut n = nbits as c_int;
        while n > 0 {
            let val = *buf;
            buf = buf.add(1);
            *bitmap = val as c_ulong;
            bitmap = bitmap.add(1);
            if n > 32 {
                *bitmap = (val >> 32) as c_ulong;
                bitmap = bitmap.add(1);
            }
            n -= 64;
        }
        if nbits % BITS_PER_LONG != 0 {
            *bitmap.sub(1) &= bitmap_last_word_mask(nbits);
        }
    }
}
#[cfg(target_pointer_width = "32")]
kernel::export_c_symbol!(bitmap_from_arr64);

/// # Safety
/// Upstream contract.
#[cfg(target_pointer_width = "32")]
#[export]
pub unsafe extern "C" fn bitmap_to_arr64(
    buf: *mut u64,
    bitmap: *const c_ulong,
    nbits: c_uint,
) {
    unsafe {
        let mut bitmap = bitmap;
        let mut buf = buf;
        let end = bitmap.add(bits_to_longs(nbits) as usize);
        while bitmap < end {
            *buf = *bitmap as u64;
            bitmap = bitmap.add(1);
            if bitmap < end {
                *buf |= (*bitmap as u64) << 32;
                bitmap = bitmap.add(1);
            }
            buf = buf.add(1);
        }
        if nbits % 64 != 0 {
            let shift = ((nbits - 1) % 64) + 1;
            *buf.sub(1) &= (1u64 << shift) - 1;
        }
    }
}
#[cfg(target_pointer_width = "32")]
kernel::export_c_symbol!(bitmap_to_arr64);

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(bitmap_rust)]
mod tests {
    use super::*;

    #[test]
    fn set_clear_words_exact() {
        unsafe {
            let mut map = [0usize; 4];
            __bitmap_set(map.as_mut_ptr(), 0, 70);
            assert_eq!(map[0], !0usize);
            assert_eq!(map[1], 0x3f); // bits 64..69
            assert_eq!(map[2], 0);
            __bitmap_clear(map.as_mut_ptr(), 3, 68);
            assert_eq!(map[0], 0x7);
            assert_eq!(map[1], 0);
            // partial word at tail
            __bitmap_set(map.as_mut_ptr(), 250, 6);
            assert_eq!(map[3], 0x3fusize << (250 - 192));
        }
    }

    #[test]
    fn weight_and_last_word_mask() {
        unsafe {
            let mut map = [0usize; 2];
            map[0] = !0usize;
            map[1] = !0usize;
            // 100 bits: last word only counts low 36 bits
            assert_eq!(__bitmap_weight(map.as_ptr(), 100), 64 + 36);
            assert_eq!(__bitmap_weight(map.as_ptr(), 128), 128);
        }
    }

    #[test]
    fn shifts_exact() {
        unsafe {
            let mut src = [0usize; 2];
            src[0] = 1;
            src[1] = 1usize << 63;
            let mut dst = [0usize; 2];
            __bitmap_shift_left(dst.as_mut_ptr(), src.as_ptr(), 1, 128);
            assert_eq!(dst[0], 2);
            // bit 63 of src[1] falls off the 128-bit top
            assert_eq!(dst[1] >> 63, 0);
            let mut dst2 = [0usize; 2];
            __bitmap_shift_right(dst2.as_mut_ptr(), src.as_ptr(), 1, 128);
            assert_eq!(dst2[0] & 1, 0);
        }
    }

    #[test]
    fn bitmap_cut_exact() {
        unsafe {
            let mut src = [0usize; 2];
            // bits 0..9 set
            src[0] = 0x3ff;
            let mut dst = [0usize; 2];
            bitmap_cut(dst.as_mut_ptr(), src.as_ptr(), 3, 2, 128);
            // low 3 bits preserved, bits 3..7 are original 5..9
            assert_eq!(dst[0], 0x7 | (0x1f << 3));
        }
    }

    #[test]
    #[cfg(target_pointer_width = "64")]
    fn arr32_roundtrip() {
        unsafe {
            let buf32 = [0xdeadbeefu32, 0xcafebabeu32, 0x12345678u32];
            let mut map = [0usize; 2];
            bitmap_from_arr32(map.as_mut_ptr(), buf32.as_ptr(), 96);
            let mut out = [0u32; 3];
            bitmap_to_arr32(out.as_mut_ptr(), map.as_ptr(), 96);
            assert_eq!(buf32, out);
        }
    }

    #[test]
    fn find_zero_area_aligned() {
        unsafe {
            let mut map = [0usize; 2];
            map[0] = 0x7; // bits 0-2 used
            let r = bitmap_find_next_zero_area_off(map.as_mut_ptr(), 128, 0, 4, 0, 0);
            assert_eq!(r, 3);
        }
    }
}
