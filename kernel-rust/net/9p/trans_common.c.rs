// SPDX-License-Identifier: LGPL-2.1
//! Source-level Rust implementation of net/9p/trans_common.c.

#![allow(missing_docs)]
#![allow(unsafe_op_in_unsafe_fn)]

use core::ffi::c_void;
use kernel::ffi::c_int;

extern "C" {
    fn __folio_put(folio: *mut c_void);
}

unsafe fn put_page(page: *mut c_void) {
    let compound_head = (page as *const u64).add(1).read_volatile();
    let folio = if compound_head & 1 != 0 {
        (compound_head - 1) as *mut c_void
    } else {
        page
    };
    let kind = ((folio as *const u8).add(0x33).read_volatile() as u32) << 24;
    if kind == 0xf500_0000 || kind == 0xf800_0000 {
        return;
    }
    let refcount = (folio as *mut i32).add(0x34 / 4);
    let old = core::sync::atomic::AtomicI32::from_ptr(refcount).fetch_sub(1, core::sync::atomic::Ordering::AcqRel);
    if old == 1 {
        unsafe { __folio_put(folio) };
    }
}

#[no_mangle]
pub unsafe extern "C" fn p9_release_pages(pages: *mut *mut c_void, nr_pages: c_int) {
    let mut i: c_int = 0;
    while i < nr_pages {
        let page = *pages.offset(i as isize);
        if !page.is_null() {
            unsafe { put_page(page) };
        }
        i = i.wrapping_add(1);
    }
}

kernel::export_c_symbol!(p9_release_pages);
