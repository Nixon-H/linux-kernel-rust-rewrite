// SPDX-License-Identifier: GPL-2.0-or-later

//! Rust implementation of Linux's generic bit-search routines.
//!
//! The upstream word-at-a-time search order, unsigned wrapping arithmetic,
//! boundary semantics, ABI, conditional architecture matrix, and exports of
//! `lib/find_bit.c` are preserved. Bit scans use exact nonzero-leading/trailing
//! bit semantics; bitmap weighting and randomness remain external kernel
//! primitives. There is no C fallback implementation and no C export shim.

use kernel::bindings;
use kernel::ffi::c_ulong;
use kernel::prelude::*;

const BITS_PER_LONG_USIZE: usize = core::mem::size_of::<c_ulong>() * 8;
const BITS_PER_LONG: c_ulong = BITS_PER_LONG_USIZE as c_ulong;

#[inline(always)]
fn first_word_mask(start: c_ulong) -> c_ulong {
    (!0 as c_ulong) << (start & (BITS_PER_LONG - 1))
}

#[inline(always)]
fn last_word_mask(nbits: c_ulong) -> c_ulong {
    (!0 as c_ulong) >> ((0 as c_ulong).wrapping_sub(nbits) & (BITS_PER_LONG - 1))
}

#[inline(always)]
fn ffs(word: c_ulong) -> c_ulong {
    word.trailing_zeros() as c_ulong
}

#[inline(always)]
fn fls(word: c_ulong) -> c_ulong {
    (BITS_PER_LONG - 1).wrapping_sub(word.leading_zeros() as c_ulong)
}

#[inline(always)]
fn hweight_long(word: c_ulong) -> c_ulong {
    word.count_ones() as c_ulong
}

#[inline(always)]
fn fns(mut word: c_ulong, mut n: c_ulong) -> c_ulong {
    while word != 0 && n != 0 {
        word &= word.wrapping_sub(1);
        n = n.wrapping_sub(1);
    }
    if word != 0 { ffs(word) } else { BITS_PER_LONG }
}

#[inline(always)]
fn find_first_impl<F>(size: c_ulong, mut fetch: F) -> c_ulong
where
    F: FnMut(c_ulong) -> c_ulong,
{
    let mut idx: c_ulong = 0;
    let mut sz = size;

    while idx.wrapping_mul(BITS_PER_LONG) < sz {
        let val = fetch(idx);
        if val != 0 {
            sz = core::cmp::min(
                idx.wrapping_mul(BITS_PER_LONG).wrapping_add(ffs(val)),
                sz,
            );
            break;
        }
        idx = idx.wrapping_add(1);
    }
    sz
}

#[inline(always)]
fn find_next_impl<F>(size: c_ulong, start: c_ulong, mut fetch: F) -> c_ulong
where
    F: FnMut(c_ulong) -> c_ulong,
{
    let sz = size;
    if start >= sz {
        return sz;
    }

    let mask = first_word_mask(start);
    let mut idx = start / BITS_PER_LONG;
    let mut tmp = fetch(idx) & mask;

    while tmp == 0 {
        if idx.wrapping_add(1).wrapping_mul(BITS_PER_LONG) >= sz {
            return sz;
        }
        idx = idx.wrapping_add(1);
        tmp = fetch(idx);
    }

    core::cmp::min(
        idx.wrapping_mul(BITS_PER_LONG).wrapping_add(ffs(tmp)),
        sz,
    )
}

#[inline(always)]
fn find_nth_impl<F>(size: c_ulong, num: c_ulong, mut fetch: F) -> c_ulong
where
    F: FnMut(c_ulong) -> c_ulong,
{
    let sz = size;
    let mut nr = num;
    let mut idx: c_ulong = 0;
    let mut tmp: c_ulong = 0;

    while idx.wrapping_add(1).wrapping_mul(BITS_PER_LONG) <= sz {
        if idx.wrapping_mul(BITS_PER_LONG).wrapping_add(nr) >= sz {
            return sz;
        }

        tmp = fetch(idx);
        let w = hweight_long(tmp);
        if w > nr {
            return idx.wrapping_mul(BITS_PER_LONG).wrapping_add(fns(tmp, nr));
        }
        nr = nr.wrapping_sub(w);
        idx = idx.wrapping_add(1);
    }

    if sz % BITS_PER_LONG != 0 {
        tmp = fetch(idx) & last_word_mask(sz);
    }

    idx.wrapping_mul(BITS_PER_LONG).wrapping_add(fns(tmp, nr))
}

#[inline(always)]
unsafe fn word(addr: *const c_ulong, idx: c_ulong) -> c_ulong {
    // SAFETY: callers provide a bitmap valid for the searched bit range, just
    // as in upstream. The count/overflow behavior is source-faithful even for
    // pathological sizes; valid callers never create out-of-range accesses.
    unsafe { *addr.add(idx as usize) }
}

#[export]
/// Find the first set bit in a bitmap using the upstream word-at-a-time algorithm.
pub unsafe extern "C" fn _find_first_bit(addr: *const c_ulong, size: c_ulong) -> c_ulong {
    find_first_impl(size, |idx| unsafe { word(addr, idx) })
}

#[export]
/// Find the first bit set in both input bitmaps.
pub unsafe extern "C" fn _find_first_and_bit(
    addr1: *const c_ulong,
    addr2: *const c_ulong,
    size: c_ulong,
) -> c_ulong {
    find_first_impl(size, |idx| unsafe { word(addr1, idx) & word(addr2, idx) })
}

#[export]
/// Find the first bit set in the first bitmap and clear in the second.
pub unsafe extern "C" fn _find_first_andnot_bit(
    addr1: *const c_ulong,
    addr2: *const c_ulong,
    size: c_ulong,
) -> c_ulong {
    find_first_impl(size, |idx| unsafe { word(addr1, idx) & !word(addr2, idx) })
}

#[export]
/// Find the first bit set in all three input bitmaps.
pub unsafe extern "C" fn _find_first_and_and_bit(
    addr1: *const c_ulong,
    addr2: *const c_ulong,
    addr3: *const c_ulong,
    size: c_ulong,
) -> c_ulong {
    find_first_impl(size, |idx| unsafe {
        word(addr1, idx) & word(addr2, idx) & word(addr3, idx)
    })
}

#[export]
/// Find the first clear bit in a bitmap.
pub unsafe extern "C" fn _find_first_zero_bit(addr: *const c_ulong, size: c_ulong) -> c_ulong {
    find_first_impl(size, |idx| unsafe { !word(addr, idx) })
}

#[export]
/// Find the next set bit at or after a caller-supplied bit index.
pub unsafe extern "C" fn _find_next_bit(
    addr: *const c_ulong,
    nbits: c_ulong,
    start: c_ulong,
) -> c_ulong {
    find_next_impl(nbits, start, |idx| unsafe { word(addr, idx) })
}

#[export]
/// Find the position of the nth set bit using upstream boundary semantics.
pub unsafe extern "C" fn __find_nth_bit(
    addr: *const c_ulong,
    size: c_ulong,
    n: c_ulong,
) -> c_ulong {
    find_nth_impl(size, n, |idx| unsafe { word(addr, idx) })
}

#[export]
/// Find the nth bit set in both input bitmaps.
pub unsafe extern "C" fn __find_nth_and_bit(
    addr1: *const c_ulong,
    addr2: *const c_ulong,
    size: c_ulong,
    n: c_ulong,
) -> c_ulong {
    find_nth_impl(size, n, |idx| unsafe { word(addr1, idx) & word(addr2, idx) })
}

#[export]
/// Find the nth bit set in the first two bitmaps and clear in the third.
pub unsafe extern "C" fn __find_nth_and_andnot_bit(
    addr1: *const c_ulong,
    addr2: *const c_ulong,
    addr3: *const c_ulong,
    size: c_ulong,
    n: c_ulong,
) -> c_ulong {
    find_nth_impl(size, n, |idx| unsafe {
        word(addr1, idx) & word(addr2, idx) & !word(addr3, idx)
    })
}

#[export]
/// Find the next bit set in both input bitmaps.
pub unsafe extern "C" fn _find_next_and_bit(
    addr1: *const c_ulong,
    addr2: *const c_ulong,
    nbits: c_ulong,
    start: c_ulong,
) -> c_ulong {
    find_next_impl(nbits, start, |idx| unsafe { word(addr1, idx) & word(addr2, idx) })
}

#[export]
/// Find the next bit set in the first bitmap and clear in the second.
pub unsafe extern "C" fn _find_next_andnot_bit(
    addr1: *const c_ulong,
    addr2: *const c_ulong,
    nbits: c_ulong,
    start: c_ulong,
) -> c_ulong {
    find_next_impl(nbits, start, |idx| unsafe { word(addr1, idx) & !word(addr2, idx) })
}

#[export]
/// Find the next bit set in either input bitmap.
pub unsafe extern "C" fn _find_next_or_bit(
    addr1: *const c_ulong,
    addr2: *const c_ulong,
    nbits: c_ulong,
    start: c_ulong,
) -> c_ulong {
    find_next_impl(nbits, start, |idx| unsafe { word(addr1, idx) | word(addr2, idx) })
}

#[export]
/// Find the next clear bit at or after a caller-supplied bit index.
pub unsafe extern "C" fn _find_next_zero_bit(
    addr: *const c_ulong,
    nbits: c_ulong,
    start: c_ulong,
) -> c_ulong {
    find_next_impl(nbits, start, |idx| unsafe { !word(addr, idx) })
}

#[export]
/// Find the last set bit in a bitmap.
pub unsafe extern "C" fn _find_last_bit(addr: *const c_ulong, size: c_ulong) -> c_ulong {
    if size != 0 {
        let mut val = last_word_mask(size);
        let mut idx = size.wrapping_sub(1) / BITS_PER_LONG;

        loop {
            val &= unsafe { word(addr, idx) };
            if val != 0 {
                return idx.wrapping_mul(BITS_PER_LONG).wrapping_add(fls(val));
            }
            val = !0;
            if idx == 0 {
                break;
            }
            idx = idx.wrapping_sub(1);
        }
    }
    size
}

#[inline(always)]
fn bitmap_read8(map: *const c_ulong, start: c_ulong) -> c_ulong {
    let nbits: c_ulong = 8;
    let index = start / BITS_PER_LONG;
    let offset = start % BITS_PER_LONG;
    let space = BITS_PER_LONG - offset;

    if space >= nbits {
        return (unsafe { word(map, index) } >> offset) & last_word_mask(nbits);
    }

    let value_low = unsafe { word(map, index) } & first_word_mask(start);
    let value_high = unsafe { word(map, index.wrapping_add(1)) }
        & last_word_mask(start.wrapping_add(nbits));
    (value_low >> offset) | (value_high << space)
}

#[export]
/// Find the next eight-bit clump containing a set bit.
pub unsafe extern "C" fn find_next_clump8(
    clump: *mut c_ulong,
    addr: *const c_ulong,
    size: c_ulong,
    offset: c_ulong,
) -> c_ulong {
    // In upstream this call is the runtime-sized inline `find_next_bit()`
    // wrapper, whose small-constant branch does not apply here.
    let mut offset = unsafe { _find_next_bit(addr, size, offset) };
    if offset == size {
        return size;
    }

    offset &= !7 as c_ulong;
    // SAFETY: caller-provided clump storage and bitmap contract match upstream.
    unsafe { *clump = bitmap_read8(addr, offset) };
    offset
}

#[cfg(target_endian = "big")]
#[export]
/// Find the first clear bit in a little-endian bitmap on a big-endian kernel.
pub unsafe extern "C" fn _find_first_zero_bit_le(
    addr: *const c_ulong,
    size: c_ulong,
) -> c_ulong {
    find_first_impl(size, |idx| unsafe { !word(addr, idx).swap_bytes() })
}

#[cfg(target_endian = "big")]
#[export]
/// Find the next clear bit in a little-endian bitmap on a big-endian kernel.
pub unsafe extern "C" fn _find_next_zero_bit_le(
    addr: *const c_ulong,
    size: c_ulong,
    offset: c_ulong,
) -> c_ulong {
    find_next_impl(size, offset, |idx| unsafe { !word(addr, idx).swap_bytes() })
}

#[cfg(target_endian = "big")]
#[export]
/// Find the next set bit in a little-endian bitmap on a big-endian kernel.
pub unsafe extern "C" fn _find_next_bit_le(
    addr: *const c_ulong,
    size: c_ulong,
    offset: c_ulong,
) -> c_ulong {
    find_next_impl(size, offset, |idx| unsafe { word(addr, idx).swap_bytes() })
}

#[export]
/// Select a uniformly random set bit from a bitmap.
pub unsafe extern "C" fn find_random_bit(addr: *const c_ulong, size: c_ulong) -> c_ulong {
    let w = unsafe { bindings::__bitmap_weight(addr, size as u32) } as i32;

    match w {
        0 => size,
        1 => unsafe { _find_first_bit(addr, size) },
        _ => {
            // The runtime-sized inline wrapper's n >= size guard is necessarily
            // false here because the random value is below the nonzero weight.
            let n = unsafe { bindings::__get_random_u32_below(w as u32) } as c_ulong;
            unsafe { __find_nth_bit(addr, size, n) }
        }
    }
}

kernel::export_c_symbol!(_find_first_bit);
kernel::export_c_symbol!(_find_first_and_bit);
kernel::export_c_symbol!(_find_first_andnot_bit);
kernel::export_c_symbol!(_find_first_and_and_bit);
kernel::export_c_symbol!(_find_first_zero_bit);
kernel::export_c_symbol!(_find_next_bit);
kernel::export_c_symbol!(__find_nth_bit);
kernel::export_c_symbol!(__find_nth_and_bit);
kernel::export_c_symbol!(__find_nth_and_andnot_bit);
kernel::export_c_symbol!(_find_next_and_bit);
kernel::export_c_symbol!(_find_next_andnot_bit);
kernel::export_c_symbol!(_find_next_or_bit);
kernel::export_c_symbol!(_find_next_zero_bit);
kernel::export_c_symbol!(_find_last_bit);
kernel::export_c_symbol!(find_next_clump8);
#[cfg(target_endian = "big")]
kernel::export_c_symbol!(_find_first_zero_bit_le);
#[cfg(target_endian = "big")]
kernel::export_c_symbol!(_find_next_zero_bit_le);
#[cfg(target_endian = "big")]
kernel::export_c_symbol!(_find_next_bit_le);
kernel::export_c_symbol!(find_random_bit);

struct FindBitModule;

impl kernel::Module for FindBitModule {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(Self)
    }
}

module! {
    type: FindBitModule,
    name: "find_bit",
    authors: ["David Howells", "Rusty Russell", "Yury Norov", "Linux kernel contributors", "Linux Rust migration contributors"],
    description: "Generic bit-search implementation in Rust",
    license: "GPL",
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(find_bit_rust)]
mod tests {
    use super::*;

    fn bit_is_set(map: &[c_ulong], bit: usize) -> bool {
        (map[bit / BITS_PER_LONG_USIZE] & (1 as c_ulong) << (bit % BITS_PER_LONG_USIZE)) != 0
    }

    fn set_bit(map: &mut [c_ulong], bit: usize) {
        map[bit / BITS_PER_LONG_USIZE] |= (1 as c_ulong) << (bit % BITS_PER_LONG_USIZE);
    }

    fn oracle_first(map: &[c_ulong], size: usize) -> c_ulong {
        (0..size).find(|&bit| bit_is_set(map, bit)).unwrap_or(size) as c_ulong
    }

    fn oracle_next(map: &[c_ulong], size: usize, start: usize) -> c_ulong {
        (start..size).find(|&bit| bit_is_set(map, bit)).unwrap_or(size) as c_ulong
    }

    fn oracle_nth(map: &[c_ulong], size: usize, n: usize) -> Option<c_ulong> {
        let mut seen = 0usize;
        for bit in 0..size {
            if bit_is_set(map, bit) {
                if seen == n {
                    return Some(bit as c_ulong);
                }
                seen += 1;
            }
        }
        None
    }

    fn pattern(seed: &mut u64) -> c_ulong {
        *seed ^= *seed << 13;
        *seed ^= *seed >> 7;
        *seed ^= *seed << 17;
        *seed as c_ulong
    }

    #[test]
    fn first_and_next_match_bitwise_oracle() {
        let mut seed = 0x123456789abcdefu64;
        for case in 0..20u32 {
            let mut map = [0 as c_ulong; 4];
            for word in &mut map {
                *word = pattern(&mut seed);
                if case % 5 == 0 {
                    *word = 0;
                }
            }
            if case % 3 == 0 {
                set_bit(&mut map, (case as usize * 37 + 11) % 251);
            }
            let size = [1usize, 7, 31, 64, 65, 127, 251][case as usize % 7];
            let ptr = map.as_ptr();
            assert_eq!(unsafe { _find_first_bit(ptr, size as c_ulong) }, oracle_first(&map, size));
            for start in [0usize, 1, 7, 31, 63, 64, 65, size / 2, size, size + 3] {
                assert_eq!(
                    unsafe { _find_next_bit(ptr, size as c_ulong, start as c_ulong) },
                    oracle_next(&map, size, start.min(size + 3))
                );
            }
        }
    }

    #[test]
    fn boolean_compositions_match_bitwise_oracle() {
        let a = [0x0f0f0f0f0f0f0f0f as c_ulong, 0x3333333333333333, 0x5555555555555555, 1];
        let b = [0x00ff00ff00ff00ff as c_ulong, 0x0f0f0f0f0f0f0f0f, 0x3333333333333333, 3];
        let c = [0x0000ffff0000ffff as c_ulong, 0x00ff00ff00ff00ff, 0x0f0f0f0f0f0f0f0f, 7];
        let size = 200 as c_ulong;

        let mut composed = [0 as c_ulong; 4];
        for i in 0..4 {
            composed[i] = a[i] & b[i];
        }
        assert_eq!(unsafe { _find_first_and_bit(a.as_ptr(), b.as_ptr(), size) }, oracle_first(&composed, 200));
        assert_eq!(unsafe { _find_next_and_bit(a.as_ptr(), b.as_ptr(), size, 17) }, oracle_next(&composed, 200, 17));

        for i in 0..4 {
            composed[i] = a[i] & !b[i];
        }
        assert_eq!(unsafe { _find_first_andnot_bit(a.as_ptr(), b.as_ptr(), size) }, oracle_first(&composed, 200));
        assert_eq!(unsafe { _find_next_andnot_bit(a.as_ptr(), b.as_ptr(), size, 63) }, oracle_next(&composed, 200, 63));

        for i in 0..4 {
            composed[i] = a[i] | b[i];
        }
        assert_eq!(unsafe { _find_next_or_bit(a.as_ptr(), b.as_ptr(), size, 5) }, oracle_next(&composed, 200, 5));

        for i in 0..4 {
            composed[i] = a[i] & b[i] & c[i];
        }
        assert_eq!(unsafe { _find_first_and_and_bit(a.as_ptr(), b.as_ptr(), c.as_ptr(), size) }, oracle_first(&composed, 200));

        for i in 0..4 {
            composed[i] = !a[i];
        }
        assert_eq!(unsafe { _find_first_zero_bit(a.as_ptr(), size) }, oracle_first(&composed, 200));
        assert_eq!(unsafe { _find_next_zero_bit(a.as_ptr(), size, 41) }, oracle_next(&composed, 200, 41));
    }

    #[test]
    fn nth_and_last_match_bitwise_oracle_when_bit_exists() {
        let mut map = [0 as c_ulong; 4];
        for bit in [0usize, 3, 63, 64, 65, 101, 190, 249] {
            set_bit(&mut map, bit);
        }
        for n in 0..8usize {
            assert_eq!(
                unsafe { __find_nth_bit(map.as_ptr(), 250, n as c_ulong) },
                oracle_nth(&map, 250, n).unwrap()
            );
        }
        assert_eq!(unsafe { _find_last_bit(map.as_ptr(), 250) }, 249);
        assert_eq!(unsafe { _find_last_bit(map.as_ptr(), 191) }, 190);
        assert_eq!(unsafe { _find_last_bit(map.as_ptr(), 0) }, 0);
    }

    #[test]
    fn clump_and_random_preserve_contracts() {
        let mut map = [0 as c_ulong; 2];
        for bit in [9usize, 17, 72] {
            set_bit(&mut map, bit);
        }
        let mut clump = 0 as c_ulong;
        let offset = unsafe { find_next_clump8(&mut clump, map.as_ptr(), 80, 0) };
        assert_eq!(offset, 8);
        assert_eq!(clump, 1 << 1);
        let random = unsafe { find_random_bit(map.as_ptr(), 80) };
        assert!(random < 80 && bit_is_set(&map, random as usize));

        let empty = [0 as c_ulong; 2];
        assert_eq!(unsafe { find_random_bit(empty.as_ptr(), 80) }, 80);

        let mut one = [0 as c_ulong; 2];
        set_bit(&mut one, 77);
        assert_eq!(unsafe { find_random_bit(one.as_ptr(), 80) }, 77);
    }
}
