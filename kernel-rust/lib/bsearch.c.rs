// SPDX-License-Identifier: GPL-2.0-only

//! Rust implementation of the kernel's generic binary-search entry point.
//!
//! The algorithm is implemented in Rust and is also the implementation used by source-compatible
//! `__inline_bsearch` callers after the C header implementation is reduced to an alias. Unsafe code
//! is confined to type-erased array pointer arithmetic and invoking the caller-provided C comparison
//! callback. No C fallback implementation or C export shim is used.

use kernel::bindings;
use kernel::ffi::c_void;
use kernel::prelude::*;

/// Binary-search a type-erased sorted array.
///
/// # Safety
///
/// `base` must identify a contiguous array of `num` elements of `size` bytes when `num` is nonzero,
/// sorted according to `cmp`. `key` and every element must satisfy the comparison callback's ABI
/// contract. Invalid null callbacks are rejected defensively rather than invoked.
#[export]
pub unsafe extern "C" fn bsearch(
    key: *const c_void,
    base: *const c_void,
    mut num: usize,
    size: usize,
    cmp: bindings::cmp_func_t,
) -> *mut c_void {
    let Some(cmp) = cmp else {
        return core::ptr::null_mut();
    };
    if key.is_null() || size == 0 || (num != 0 && base.is_null()) {
        return core::ptr::null_mut();
    }

    let mut base = base.cast::<u8>();
    while num > 0 {
        let half = num >> 1;
        let Some(offset) = half.checked_mul(size) else {
            return core::ptr::null_mut();
        };
        // SAFETY: valid inputs satisfy the array contract above; checked multiplication prevents
        // offset overflow for invalid inputs. The pivot remains inside the current search range.
        let pivot = unsafe { base.add(offset) };
        // SAFETY: the callback is non-null and receives the caller's key plus a valid element
        // pointer under the upstream comparison-function contract.
        let result = unsafe { cmp(key, pivot.cast::<c_void>()) };

        if result == 0 {
            return pivot.cast::<c_void>() as *mut c_void;
        }
        if result > 0 {
            // SAFETY: `pivot` is within the array for valid inputs, so advancing by one element
            // remains within or one-past the caller's allocation.
            base = unsafe { pivot.add(size) };
            num -= 1;
        }
        num >>= 1;
    }
    core::ptr::null_mut()
}

type BsearchFn = unsafe extern "C" fn(
    *const c_void,
    *const c_void,
    usize,
    usize,
    bindings::cmp_func_t,
) -> *mut c_void;

#[cfg(CONFIG_KPROBES = "y")]
#[used]
#[link_section = "_kprobe_blacklist"]
static KPROBE_BLACKLIST_BSEARCH: BsearchFn = bsearch;

kernel::export_c_symbol!(bsearch);

struct BsearchModule;

impl kernel::Module for BsearchModule {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(Self)
    }
}

module! {
    type: BsearchModule,
    name: "bsearch",
    authors: ["Linux kernel contributors", "Linux Rust migration contributors"],
    description: "Generic binary search implemented in Rust",
    license: "GPL",
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(bsearch_rust)]
mod tests {
    use super::*;

    unsafe extern "C" fn cmp_u32(key: *const c_void, element: *const c_void) -> i32 {
        // SAFETY: the test uses u32 keys and elements exclusively.
        unsafe { (*(key as *const u32)).cmp(&*(element as *const u32)) as i32 }
    }

    #[test]
    fn finds_members_with_exact_element_addresses() {
        let values = [1u32, 3, 5, 7, 9, 11, 13, 17];
        for (index, value) in values.iter().enumerate() {
            let found = unsafe {
                bsearch(
                    (value as *const u32).cast(),
                    values.as_ptr().cast(),
                    values.len(),
                    core::mem::size_of::<u32>(),
                    Some(cmp_u32),
                )
            };
            assert_eq!(found as *const u32, unsafe { values.as_ptr().add(index) });
        }
    }

    #[test]
    fn misses_boundaries_empty_arrays_and_null_callbacks() {
        let values = [2u32, 4, 6, 8];
        for missing in [1u32, 3, 9] {
            let found = unsafe {
                bsearch(
                    (&missing as *const u32).cast(),
                    values.as_ptr().cast(),
                    values.len(),
                    core::mem::size_of::<u32>(),
                    Some(cmp_u32),
                )
            };
            assert!(found.is_null());
        }
        let key = 2u32;
        assert!(unsafe {
            bsearch(
                (&key as *const u32).cast(),
                values.as_ptr().cast(),
                0,
                core::mem::size_of::<u32>(),
                Some(cmp_u32),
            )
        }
        .is_null());
        assert!(unsafe {
            bsearch(
                (&key as *const u32).cast(),
                values.as_ptr().cast(),
                values.len(),
                core::mem::size_of::<u32>(),
                None,
            )
        }
        .is_null());
    }
}
