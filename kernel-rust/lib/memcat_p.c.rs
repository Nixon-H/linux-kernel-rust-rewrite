// SPDX-License-Identifier: GPL-2.0

//! Rust implementation of the kernel NULL-terminated pointer-array concatenation helper.
//!
//! The exported ABI uses type-erased C pointers and memory allocated by kmalloc because callers
//! free the returned array with `kfree`. Unsafe code is confined to walking the input arrays,
//! allocating the result, and copying raw pointers. Ownership remains exactly as documented by
//! upstream: the input arrays are borrowed for the call, while the newly allocated array is
//! returned to the caller.

use kernel::bindings;
use kernel::prelude::*;

unsafe fn count_null_terminated(mut cursor: *mut *mut core::ffi::c_void) -> usize {
    let mut count = 0usize;
    // SAFETY: callers provide a valid NULL-terminated pointer array under the upstream contract.
    unsafe {
        while !(*cursor).is_null() {
            count += 1;
            cursor = cursor.add(1);
        }
    }
    count
}

/// Merge two NULL-terminated pointer arrays into a newly allocated NULL-terminated array.
///
/// # Safety
///
/// `a` and `b` must point to valid NULL-terminated arrays of pointers. They must remain valid and
/// unmodified for the duration of the call. The returned allocation is owned by the caller and must
/// eventually be released with `kfree`; the pointed-to objects are not copied or consumed.
#[export]
pub unsafe extern "C" fn __memcat_p(
    a: *mut *mut core::ffi::c_void,
    b: *mut *mut core::ffi::c_void,
) -> *mut *mut core::ffi::c_void {
    if a.is_null() || b.is_null() {
        return core::ptr::null_mut();
    }

    // SAFETY: validity is the upstream caller contract documented above.
    let a_len = unsafe { count_null_terminated(a) };
    // SAFETY: same contract for `b`.
    let b_len = unsafe { count_null_terminated(b) };
    let Some(elements) = a_len.checked_add(b_len).and_then(|n| n.checked_add(1)) else {
        return core::ptr::null_mut();
    };
    let Some(bytes) = elements.checked_mul(core::mem::size_of::<*mut core::ffi::c_void>()) else {
        return core::ptr::null_mut();
    };

    // SAFETY: `__kmalloc_noprof` is the underlying allocation entry point used by the kernel's
    // kmalloc_array fast path for dynamically sized arrays. The size multiplication is checked
    // above. The returned memory, when non-null, is valid for `bytes` bytes.
    let allocation = unsafe { bindings::__kmalloc_noprof(bytes, bindings::GFP_KERNEL) };
    if allocation.is_null() {
        return core::ptr::null_mut();
    }
    let new = allocation.cast::<*mut core::ffi::c_void>();

    // SAFETY: `new` is valid for `elements` pointer slots; `a` and `b` remain valid for their
    // counted lengths plus terminators. The writes are in-bounds and disjoint from the inputs
    // because the destination was newly allocated during this call.
    unsafe {
        for index in 0..a_len {
            *new.add(index) = *a.add(index);
        }
        for index in 0..=b_len {
            *new.add(a_len + index) = *b.add(index);
        }
    }

    new
}

kernel::export_c_symbol_gpl!(__memcat_p);

struct MemcatPModule;

impl kernel::Module for MemcatPModule {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(Self)
    }
}

module! {
    type: MemcatPModule,
    name: "memcat_p",
    authors: ["Linux kernel contributors", "Linux Rust migration contributors"],
    description: "NULL-terminated pointer-array concatenation implemented in Rust",
    license: "GPL",
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(memcat_p_rust)]
mod tests {
    use super::*;

    #[test]
    fn concatenates_arrays_and_preserves_order() {
        let mut a = [
            1usize as *mut core::ffi::c_void,
            2usize as *mut core::ffi::c_void,
            core::ptr::null_mut(),
        ];
        let mut b = [
            3usize as *mut core::ffi::c_void,
            4usize as *mut core::ffi::c_void,
            5usize as *mut core::ffi::c_void,
            core::ptr::null_mut(),
        ];

        let merged = unsafe { __memcat_p(a.as_mut_ptr(), b.as_mut_ptr()) };
        assert!(!merged.is_null());
        unsafe {
            assert_eq!(*merged.add(0) as usize, 1);
            assert_eq!(*merged.add(1) as usize, 2);
            assert_eq!(*merged.add(2) as usize, 3);
            assert_eq!(*merged.add(3) as usize, 4);
            assert_eq!(*merged.add(4) as usize, 5);
            assert!((*merged.add(5)).is_null());
            bindings::kfree(merged.cast());
        }
    }

    #[test]
    fn concatenates_empty_arrays() {
        let mut a = [core::ptr::null_mut::<core::ffi::c_void>()];
        let mut b = [core::ptr::null_mut::<core::ffi::c_void>()];
        let merged = unsafe { __memcat_p(a.as_mut_ptr(), b.as_mut_ptr()) };
        assert!(!merged.is_null());
        unsafe {
            assert!((*merged).is_null());
            bindings::kfree(merged.cast());
        }
    }
}
