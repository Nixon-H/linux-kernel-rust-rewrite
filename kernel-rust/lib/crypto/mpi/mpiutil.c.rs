// SPDX-License-Identifier: GPL-2.0-or-later
//! Strict pure-Rust migration of `lib/crypto/mpi/mpiutil.c`.

use kernel::bindings;
use kernel::ffi::{c_int, c_uint, c_ulong, c_void};
use kernel::prelude::*;

const ENOMEM: c_int = -12;

#[inline]
fn size_mul(factor1: usize, factor2: usize) -> usize {
    factor1.checked_mul(factor2).unwrap_or(usize::MAX)
}

#[inline]
unsafe fn kmalloc(size: usize) -> *mut c_void {
    unsafe { bindings::__kmalloc_noprof(size, bindings::GFP_KERNEL) }
}

#[inline]
unsafe fn kzalloc(size: usize) -> *mut c_void {
    unsafe { bindings::__kmalloc_noprof(size, bindings::GFP_KERNEL | bindings::__GFP_ZERO) }
}

/// Allocate an MPI object exactly as upstream `mpi_alloc`.
///
/// # Safety
/// This function is safe to call from C ABI users; the returned object must be
/// released with `mpi_free` as upstream requires.
#[export]
pub unsafe extern "C" fn mpi_alloc(nlimbs: c_uint) -> bindings::MPI {
    let a = unsafe { kmalloc(core::mem::size_of::<bindings::gcry_mpi>()) }.cast::<bindings::gcry_mpi>();
    if a.is_null() {
        return a;
    }

    let d = if nlimbs != 0 {
        let d = unsafe { mpi_alloc_limb_space(nlimbs) };
        if d.is_null() {
            unsafe { bindings::kfree(a.cast::<c_void>()) };
            return core::ptr::null_mut();
        }
        d
    } else {
        core::ptr::null_mut()
    };

    unsafe {
        (*a).d = d;
        (*a).alloced = nlimbs as c_int;
        (*a).nlimbs = 0;
        (*a).sign = 0;
        (*a).flags = 0;
        (*a).nbits = 0;
    }
    a
}
kernel::export_c_symbol_gpl!(mpi_alloc);

/// Allocate limb storage exactly as upstream `mpi_alloc_limb_space`.
///
/// # Safety
/// The returned allocation must be released with `mpi_free_limb_space`.
#[no_mangle]
pub unsafe extern "C" fn mpi_alloc_limb_space(nlimbs: c_uint) -> *mut c_ulong {
    let len = (nlimbs as usize).wrapping_mul(core::mem::size_of::<c_ulong>());
    if len == 0 {
        return core::ptr::null_mut();
    }
    unsafe { kmalloc(len) }.cast::<c_ulong>()
}

/// Release limb storage exactly as upstream `mpi_free_limb_space`.
///
/// # Safety
/// `a` must be null or a live allocation returned by `mpi_alloc_limb_space`.
#[no_mangle]
pub unsafe extern "C" fn mpi_free_limb_space(a: *mut c_ulong) {
    if a.is_null() {
        return;
    }
    unsafe { bindings::kfree_sensitive(a.cast::<c_void>()) };
}

/// Replace MPI limb storage exactly as upstream `mpi_assign_limb_space`.
///
/// # Safety
/// The MPI and replacement allocation must satisfy the upstream ownership contract.
#[no_mangle]
pub unsafe extern "C" fn mpi_assign_limb_space(a: bindings::MPI, ap: *mut c_ulong, nlimbs: c_uint) {
    unsafe {
        mpi_free_limb_space((*a).d);
        (*a).d = ap;
        (*a).alloced = nlimbs as c_int;
    }
}

/// Resize MPI limb storage exactly as upstream `mpi_resize`, preserving old
/// contents and zero-filling newly allocated space.
///
/// # Safety
/// `a` must be a valid MPI object as upstream requires.
#[no_mangle]
pub unsafe extern "C" fn mpi_resize(a: bindings::MPI, nlimbs: c_uint) -> c_int {
    unsafe {
        if nlimbs <= (*a).alloced as c_uint {
            return 0;
        }

        let len = size_mul(core::mem::size_of::<c_ulong>(), nlimbs as usize);
        if !(*a).d.is_null() {
            let p = kzalloc(len).cast::<c_ulong>();
            if p.is_null() {
                return ENOMEM;
            }
            bindings::memcpy(
                p.cast::<c_void>(),
                (*a).d as *const c_void,
                ((*a).alloced as usize) * core::mem::size_of::<c_ulong>(),
            );
            bindings::kfree_sensitive((*a).d.cast::<c_void>());
            (*a).d = p;
        } else {
            let p = kzalloc(len).cast::<c_ulong>();
            if p.is_null() {
                return ENOMEM;
            }
            (*a).d = p;
        }
        (*a).alloced = nlimbs as c_int;
    }
    0
}

/// Free an MPI object exactly as upstream `mpi_free`.
///
/// # Safety
/// `a` must be null or a live object allocated by upstream-compatible `mpi_alloc`.
#[export]
pub unsafe extern "C" fn mpi_free(a: bindings::MPI) {
    if a.is_null() {
        return;
    }

    unsafe {
        if (*a).flags & 4 != 0 {
            bindings::kfree_sensitive((*a).d.cast::<c_void>());
        } else {
            mpi_free_limb_space((*a).d);
        }

        if (*a).flags & !7 != 0 {
            pr_info!("invalid flag value in mpi\n");
        }
        bindings::kfree(a.cast::<c_void>());
    }
}
kernel::export_c_symbol_gpl!(mpi_free);

/// Transparently copy an MPI object exactly as upstream `mpi_copy`.
///
/// # Safety
/// `a` must be null or a valid MPI object as upstream requires.
#[no_mangle]
pub unsafe extern "C" fn mpi_copy(a: bindings::MPI) -> bindings::MPI {
    if a.is_null() {
        return core::ptr::null_mut();
    }

    unsafe {
        let b = mpi_alloc((*a).nlimbs as c_uint);
        if b.is_null() {
            return core::ptr::null_mut();
        }
        (*b).nlimbs = (*a).nlimbs;
        (*b).sign = (*a).sign;
        (*b).flags = (*a).flags;
        (*b).flags &= !(16 | 32);
        let copy_limbs = if (*b).nlimbs > 0 { (*b).nlimbs as usize } else { 0 };
        let mut i = 0usize;
        while i < copy_limbs {
            *(*b).d.add(i) = *(*a).d.add(i);
            i += 1;
        }
        b
    }
}

struct MpiUtilModule;

impl kernel::Module for MpiUtilModule {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(MpiUtilModule)
    }
}

module! {
    type: MpiUtilModule,
    name: "mpi",
    description: "Multiprecision maths library",
    license: "GPL",
}

#[kunit_tests(mpiutil_rust)]
mod tests {
    use super::*;

    #[test]
    fn alloc_initializes_exact_fields() {
        let a = unsafe { mpi_alloc(2) };
        assert!(!a.is_null());
        unsafe {
            assert_eq!((*a).alloced, 2);
            assert_eq!((*a).nlimbs, 0);
            assert_eq!((*a).nbits, 0);
            assert_eq!((*a).sign, 0);
            assert_eq!((*a).flags, 0);
            assert!(!(*a).d.is_null());
            mpi_free(a);
        }
        let z = unsafe { mpi_alloc(0) };
        assert!(!z.is_null());
        unsafe {
            assert!((*z).d.is_null());
            mpi_free(z);
            mpi_free(core::ptr::null_mut());
        }
    }

    #[test]
    fn resize_preserves_old_limbs_and_zeroes_extension() {
        let a = unsafe { mpi_alloc(1) };
        assert!(!a.is_null());
        unsafe {
            *(*a).d = 0x1122334455667788;
            (*a).nlimbs = 1;
            assert_eq!(mpi_resize(a, 3), 0);
            assert_eq!((*a).alloced, 3);
            assert_eq!(*(*a).d, 0x1122334455667788);
            assert_eq!(*(*a).d.add(1), 0);
            assert_eq!(*(*a).d.add(2), 0);
            mpi_free(a);
        }
    }

    #[test]
    fn resize_smaller_or_equal_is_noop() {
        let a = unsafe { mpi_alloc(2) };
        assert!(!a.is_null());
        unsafe {
            let old = (*a).d;
            assert_eq!(mpi_resize(a, 1), 0);
            assert_eq!((*a).d, old);
            assert_eq!((*a).alloced, 2);
            mpi_free(a);
        }
    }

    #[test]
    fn assign_limb_space_transfers_allocation_and_capacity() {
        let a = unsafe { mpi_alloc(1) };
        assert!(!a.is_null());
        let limbs = unsafe { mpi_alloc_limb_space(4) };
        assert!(!limbs.is_null());
        unsafe {
            mpi_assign_limb_space(a, limbs, 4);
            assert_eq!((*a).d, limbs);
            assert_eq!((*a).alloced, 4);
            mpi_free(a);
        }
    }

    #[test]
    fn copy_is_transparent_except_immutable_constant_flags() {
        let a = unsafe { mpi_alloc(2) };
        assert!(!a.is_null());
        unsafe {
            *(*a).d = 5;
            *(*a).d.add(1) = 7;
            (*a).nlimbs = 2;
            (*a).sign = 1;
            (*a).flags = 1 | 16 | 32;
            let b = mpi_copy(a);
            assert!(!b.is_null());
            assert_ne!((*b).d, (*a).d);
            assert_eq!((*b).nlimbs, 2);
            assert_eq!((*b).sign, 1);
            assert_eq!((*b).flags, 1);
            assert_eq!(*(*b).d, 5);
            assert_eq!(*(*b).d.add(1), 7);
            (*a).flags = 0;
            mpi_free(a);
            mpi_free(b);
        }
    }
}
