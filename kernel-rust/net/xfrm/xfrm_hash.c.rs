// SPDX-License-Identifier: GPL-2.0
//! Source-level Rust port of net/xfrm/xfrm_hash.c.

#![allow(missing_docs)]

use kernel::bindings;
use kernel::ffi::{c_uint, c_ulong, c_void};

#[cfg(CONFIG_NUMA)]
unsafe extern "C" {
    static hashdist: bool;
    fn vzalloc(size: usize) -> *mut c_void;
    fn vfree(addr: *const c_void);
}

#[cfg(CONFIG_NUMA)]
unsafe fn use_vmalloc() -> bool {
    unsafe { hashdist }
}

#[cfg(not(CONFIG_NUMA))]
unsafe fn use_vmalloc() -> bool {
    false
}

#[cfg(CONFIG_NUMA)]
unsafe fn vmalloc_alloc(sz: usize) -> *mut bindings::hlist_head {
    unsafe { vzalloc(sz) }.cast::<bindings::hlist_head>()
}

#[cfg(not(CONFIG_NUMA))]
unsafe fn vmalloc_alloc(_sz: usize) -> *mut bindings::hlist_head {
    core::ptr::null_mut()
}

#[cfg(CONFIG_NUMA)]
unsafe fn vmalloc_free(n: *mut bindings::hlist_head) {
    unsafe { vfree(n.cast::<c_void>()) };
}

#[cfg(not(CONFIG_NUMA))]
unsafe fn vmalloc_free(_n: *mut bindings::hlist_head) {}

fn get_order(size: c_uint) -> c_uint {
    let words = ((size - 1) as usize) >> 12;
    usize::BITS - words.leading_zeros()
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn xfrm_hash_alloc(sz: c_uint) -> *mut bindings::hlist_head {
    if (sz as usize) <= bindings::PAGE_SIZE {
        unsafe { bindings::__kmalloc_noprof(sz as usize, bindings::GFP_KERNEL | bindings::__GFP_ZERO) }
            .cast::<bindings::hlist_head>()
    } else if unsafe { use_vmalloc() } {
        unsafe { vmalloc_alloc(sz as usize) }
    } else {
        let addr = unsafe {
            bindings::get_free_pages_noprof(
                bindings::GFP_KERNEL | bindings::__GFP_NOWARN | bindings::__GFP_ZERO,
                get_order(sz),
            )
        };
        addr as *mut bindings::hlist_head
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn xfrm_hash_free(n: *mut bindings::hlist_head, sz: c_uint) {
    if (sz as usize) <= bindings::PAGE_SIZE {
        unsafe { bindings::kfree(n.cast::<c_void>()) };
    } else if unsafe { use_vmalloc() } {
        unsafe { vmalloc_free(n) };
    } else {
        unsafe { bindings::free_pages(n as c_ulong, get_order(sz)) };
    }
}
