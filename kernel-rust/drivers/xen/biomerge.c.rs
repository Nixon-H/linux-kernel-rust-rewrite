// SPDX-License-Identifier: GPL-2.0
//! Source-level Rust implementation of drivers/xen/biomerge.c.

#![allow(missing_docs)]
#![allow(unsafe_op_in_unsafe_fn)]

use core::ffi::c_void;
use kernel::ffi::c_uint;

extern "C" {
    static vmemmap_base: usize;
}

#[repr(C)]
pub struct BioVec {
    bv_page: *const c_void,
    bv_len: c_uint,
    bv_offset: c_uint,
}

#[inline]
unsafe fn pfn_to_bfn(pfn: usize) -> usize {
    pfn
}

#[inline]
unsafe fn page_to_pfn(page: *const c_void) -> usize {
    (page as usize).wrapping_sub(vmemmap_base) >> 6
}

#[no_mangle]
pub unsafe extern "C" fn xen_biovec_phys_mergeable(
    vec1: *const BioVec,
    page: *const c_void,
) -> bool {
    let bfn1 = pfn_to_bfn(page_to_pfn((*vec1).bv_page));
    let bfn2 = pfn_to_bfn(page_to_pfn(page));
    bfn1.wrapping_add(((*vec1).bv_offset as usize).wrapping_add((*vec1).bv_len as usize) >> 12)
        == bfn2
}
