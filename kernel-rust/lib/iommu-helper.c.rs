// SPDX-License-Identifier: GPL-2.0
//! Strict pure-Rust migration of `lib/iommu-helper.c`.

use kernel::ffi::{c_int,c_uint,c_ulong};
use kernel::prelude::*;
use kernel::bindings;

#[inline(always)]
fn is_power_of_2(x: c_ulong) -> bool {
    x != 0 && (x & x.wrapping_sub(1)) == 0
}

#[inline(always)]
fn align_up(x: c_ulong, a: c_ulong) -> c_ulong {
    x.wrapping_add(a.wrapping_sub(1)) & !a.wrapping_sub(1)
}

#[inline(always)]
fn iommu_is_span_boundary(index: c_uint, nr: c_uint, shift: c_ulong, boundary_size: c_ulong) -> bool {
    if !is_power_of_2(boundary_size) {
        panic!("iommu_is_span_boundary: boundary_size is not a power of two");
    }
    let shift = shift.wrapping_add(index as c_ulong) & boundary_size.wrapping_sub(1);
    shift.wrapping_add(nr as c_ulong) > boundary_size
}

/// Allocates an index range from an IOMMU bitmap.
///
/// # Safety
/// `map` must point to a writable bitmap of at least `size` bits, with the
/// same synchronization guarantees as the upstream C implementation.
#[no_mangle]
pub unsafe extern "C" fn iommu_area_alloc(
    map: *mut c_ulong,
    size: c_ulong,
    mut start: c_ulong,
    nr: c_uint,
    shift: c_ulong,
    boundary_size: c_ulong,
    align_mask: c_ulong,
) -> c_ulong {
    let size = size.wrapping_sub(1);
    loop {
        let index = unsafe {
            bindings::bitmap_find_next_zero_area_off(map, size, start, nr, align_mask, 0)
        };
        if index < size {
            if iommu_is_span_boundary(index as c_uint, nr, shift, boundary_size) {
                start = align_up(shift.wrapping_add(index), boundary_size).wrapping_sub(shift);
                continue;
            }
            unsafe { bindings::__bitmap_set(map, index as c_uint, nr as c_int) };
            return index;
        }
        return c_ulong::MAX;
    }
}

#[kunit_tests(iommu_helper_rust)]
mod tests {
    use super::*;

    #[test]
    fn allocates_first_zero_area_and_marks_bits() {
        let mut map = [0usize; 2];
        unsafe {
            assert_eq!(iommu_area_alloc(map.as_mut_ptr(), 128, 0, 4, 0, 4, 0), 0);
            assert_eq!(map[0] & 0xf, 0xf);
            assert_eq!(iommu_area_alloc(map.as_mut_ptr(), 128, 0, 4, 0, 4, 0), 4);
            assert_eq!(map[0] & 0xff, 0xff);
        }
    }

    #[test]
    fn honors_alignment_and_boundary() {
        let mut map = [0usize; 4];
        unsafe {
            assert_eq!(iommu_area_alloc(map.as_mut_ptr(), 256, 0, 2, 7, 8, 3), 4);
            assert_eq!(map[0] & 0x30, 0x30);
        }
    }

    #[test]
    fn returns_minus_one_when_full() {
        let mut map = [usize::MAX; 1];
        unsafe {
            assert_eq!(iommu_area_alloc(map.as_mut_ptr(), 64, 0, 1, 0, 1, 0), c_ulong::MAX);
        }
    }
}
