// SPDX-License-Identifier: GPL-2.0-or-later
//! Strict pure-Rust migration of `lib/crypto/mpi/mpi-bit.c`.

use kernel::bindings;
use kernel::ffi::{c_int, c_uint, c_ulong};
use kernel::prelude::*;

const BITS_PER_MPI_LIMB: c_uint = (core::mem::size_of::<c_ulong>() * 8) as c_uint;

#[inline]
unsafe fn resize_if_needed(a: bindings::MPI, b: c_int) -> c_int {
    if unsafe { (*a).alloced } < b {
        unsafe { bindings::mpi_resize(a, b as c_uint) }
    } else {
        0
    }
}

#[inline]
unsafe fn mpn_normalize(d: *mut c_ulong, mut n: c_int) -> c_int {
    while n > 0 {
        if unsafe { *d.add((n - 1) as usize) } != 0 {
            break;
        }
        n -= 1;
    }
    n
}

/// Remove zero most-significant limbs exactly as upstream `mpi_normalize`.
///
/// # Safety
/// `a` must be a valid MPI object as upstream requires.
#[no_mangle]
pub unsafe extern "C" fn mpi_normalize(a: bindings::MPI) {
    unsafe {
        while (*a).nlimbs != 0 && *(*a).d.add(((*a).nlimbs - 1) as usize) == 0 {
            (*a).nlimbs -= 1;
        }
    }
}

/// Return the number of significant bits in `a` exactly as upstream.
///
/// # Safety
/// `a` must be a valid MPI object as upstream requires.
#[export]
pub unsafe extern "C" fn mpi_get_nbits(a: bindings::MPI) -> c_uint {
    unsafe { mpi_normalize(a) };
    unsafe {
        if (*a).nlimbs != 0 {
            let alimb = *(*a).d.add(((*a).nlimbs - 1) as usize);
            let leading = if alimb != 0 { alimb.leading_zeros() } else { BITS_PER_MPI_LIMB };
            BITS_PER_MPI_LIMB - leading + (((*a).nlimbs - 1) as c_uint) * BITS_PER_MPI_LIMB
        } else {
            0
        }
    }
}
kernel::export_c_symbol_gpl!(mpi_get_nbits);

/// Test whether bit `n` is set exactly as upstream.
///
/// # Safety
/// `a` must be a valid MPI object as upstream requires.
#[export]
pub unsafe extern "C" fn mpi_test_bit(a: bindings::MPI, n: c_uint) -> c_int {
    let limbno = n / BITS_PER_MPI_LIMB;
    let bitno = n % BITS_PER_MPI_LIMB;
    unsafe {
        if limbno as c_int >= (*a).nlimbs {
            return 0;
        }
        let limb = *(*a).d.add(limbno as usize);
        if (limb & ((1 as c_ulong) << bitno)) != 0 { 1 } else { 0 }
    }
}
kernel::export_c_symbol_gpl!(mpi_test_bit);

/// Set bit `n` exactly as upstream, including zero-filling previously unused
/// allocated limbs before growing the object.
///
/// # Safety
/// `a` must be a valid MPI object as upstream requires.
#[export]
pub unsafe extern "C" fn mpi_set_bit(a: bindings::MPI, n: c_uint) -> c_int {
    let limbno = n / BITS_PER_MPI_LIMB;
    let bitno = n % BITS_PER_MPI_LIMB;
    unsafe {
        if (limbno as c_int) >= (*a).nlimbs {
            let mut i = (*a).nlimbs as c_uint;
            while i < (*a).alloced as c_uint {
                *(*a).d.add(i as usize) = 0;
                i += 1;
            }
            let err = bindings::mpi_resize(a, limbno + 1);
            if err != 0 {
                return err;
            }
            (*a).nlimbs = (limbno + 1) as c_int;
        }
        *(*a).d.add(limbno as usize) |= (1 as c_ulong) << bitno;
    }
    0
}
kernel::export_c_symbol_gpl!(mpi_set_bit);

/// Shift `a` right by `n` bits into `x` exactly as upstream.
///
/// # Safety
/// Both MPI pointers must be valid as upstream requires; `x` may alias `a`.
#[export]
pub unsafe extern "C" fn mpi_rshift(x: bindings::MPI, a: bindings::MPI, n: c_uint) -> c_int {
    let nlimbs = n / BITS_PER_MPI_LIMB;
    let nbits = n % BITS_PER_MPI_LIMB;

    unsafe {
        if x == a {
            if nlimbs as c_int >= (*x).nlimbs {
                (*x).nlimbs = 0;
                return 0;
            }

            if nlimbs != 0 {
                let mut i = 0usize;
                let count = ((*x).nlimbs as c_uint - nlimbs) as usize;
                while i < count {
                    *(*x).d.add(i) = *(*x).d.add(i + nlimbs as usize);
                    i += 1;
                }
                *(*x).d.add(i) = 0;
                (*x).nlimbs -= nlimbs as c_int;
            }
            if (*x).nlimbs != 0 && nbits != 0 {
                mpihelp_rshift((*x).d, (*x).d, (*x).nlimbs, nbits);
            }
        } else if nlimbs != 0 {
            let xsize = (*a).nlimbs;
            (*x).sign = (*a).sign;
            let err = resize_if_needed(x, xsize);
            if err != 0 {
                return err;
            }
            (*x).nlimbs = xsize;
            let mut i = 0usize;
            while i < (*a).nlimbs as usize {
                *(*x).d.add(i) = *(*a).d.add(i);
                i += 1;
            }
            (*x).nlimbs = i as c_int;

            if nlimbs as c_int >= (*x).nlimbs {
                (*x).nlimbs = 0;
                return 0;
            }

            let mut i = 0usize;
            let count = ((*x).nlimbs as c_uint - nlimbs) as usize;
            while i < count {
                *(*x).d.add(i) = *(*x).d.add(i + nlimbs as usize);
                i += 1;
            }
            *(*x).d.add(i) = 0;
            (*x).nlimbs -= nlimbs as c_int;

            if (*x).nlimbs != 0 && nbits != 0 {
                mpihelp_rshift((*x).d, (*x).d, (*x).nlimbs, nbits);
            }
        } else {
            let xsize = (*a).nlimbs;
            (*x).sign = (*a).sign;
            let err = resize_if_needed(x, xsize);
            if err != 0 {
                return err;
            }
            (*x).nlimbs = xsize;

            if xsize != 0 {
                if nbits != 0 {
                    mpihelp_rshift((*x).d, (*a).d, (*x).nlimbs, nbits);
                } else {
                    let mut i = 0usize;
                    while i < (*x).nlimbs as usize {
                        *(*x).d.add(i) = *(*a).d.add(i);
                        i += 1;
                    }
                }
            }
        }
        (*x).nlimbs = mpn_normalize((*x).d, (*x).nlimbs);
    }
    0
}
kernel::export_c_symbol_gpl!(mpi_rshift);

unsafe extern "C" {
    fn mpihelp_rshift(wp: *mut c_ulong, up: *mut c_ulong, usize_: c_int, cnt: c_uint) -> c_ulong;
}

#[kunit_tests(mpi_bit_rust)]
mod tests {
    use super::*;

    struct TestMpi(bindings::MPI);

    impl TestMpi {
        unsafe fn new(limbs: &[c_ulong], sign: c_int) -> Self {
            let n = if limbs.is_empty() { 1 } else { limbs.len() } as c_uint;
            let x = unsafe { bindings::mpi_alloc(n) };
            assert!(!x.is_null());
            if !limbs.is_empty() {
                unsafe {
                    core::ptr::copy_nonoverlapping(limbs.as_ptr(), (*x).d, limbs.len());
                    (*x).nlimbs = limbs.len() as c_int;
                }
            } else {
                unsafe { (*x).nlimbs = 0 };
            }
            unsafe { (*x).sign = sign };
            Self(x)
        }

        unsafe fn limb(&self, index: usize) -> c_ulong {
            unsafe { *(*self.0).d.add(index) }
        }

        unsafe fn nlimbs(&self) -> c_int {
            unsafe { (*self.0).nlimbs }
        }
    }

    impl Drop for TestMpi {
        fn drop(&mut self) {
            unsafe { bindings::mpi_free(self.0) };
        }
    }

    #[test]
    fn normalize_removes_zero_most_significant_limbs() {
        let a = unsafe { TestMpi::new(&[3, 0, 0], 0) };
        unsafe { mpi_normalize(a.0) };
        assert_eq!(unsafe { a.nlimbs() }, 1);
    }

    #[test]
    fn nbits_match_limb_position_and_high_bit() {
        let zero = unsafe { TestMpi::new(&[], 0) };
        assert_eq!(unsafe { mpi_get_nbits(zero.0) }, 0);
        let one = unsafe { TestMpi::new(&[1], 0) };
        assert_eq!(unsafe { mpi_get_nbits(one.0) }, 1);
        let second_limb = unsafe { TestMpi::new(&[0, 1], 0) };
        assert_eq!(unsafe { mpi_get_nbits(second_limb.0) }, BITS_PER_MPI_LIMB + 1);
        let high_bit = (1 as c_ulong) << (BITS_PER_MPI_LIMB - 1);
        let high = unsafe { TestMpi::new(&[0, high_bit], 0) };
        assert_eq!(unsafe { mpi_get_nbits(high.0) }, BITS_PER_MPI_LIMB * 2);
    }

    #[test]
    fn test_bit_uses_exact_limb_bit_indexing() {
        let a = unsafe { TestMpi::new(&[2, 1], 0) };
        assert_eq!(unsafe { mpi_test_bit(a.0, 0) }, 0);
        assert_eq!(unsafe { mpi_test_bit(a.0, 1) }, 1);
        assert_eq!(unsafe { mpi_test_bit(a.0, BITS_PER_MPI_LIMB) }, 1);
        assert_eq!(unsafe { mpi_test_bit(a.0, BITS_PER_MPI_LIMB * 2) }, 0);
    }

    #[test]
    fn set_bit_extends_and_preserves_existing_bits() {
        let a = unsafe { TestMpi::new(&[1], 0) };
        assert_eq!(unsafe { mpi_set_bit(a.0, BITS_PER_MPI_LIMB + 2) }, 0);
        assert_eq!(unsafe { a.nlimbs() }, 2);
        assert_eq!(unsafe { a.limb(0) }, 1);
        assert_eq!(unsafe { a.limb(1) }, 4);
    }

    #[test]
    fn rshift_crosses_limb_boundary_and_normalizes() {
        let a = unsafe { TestMpi::new(&[0, 1], 0) };
        let x = unsafe { TestMpi::new(&[], 0) };
        assert_eq!(unsafe { mpi_rshift(x.0, a.0, 1) }, 0);
        assert_eq!(unsafe { x.nlimbs() }, 1);
        assert_eq!(unsafe { x.limb(0) }, (1 as c_ulong) << (BITS_PER_MPI_LIMB - 1));
        assert_eq!(unsafe { mpi_rshift(x.0, a.0, BITS_PER_MPI_LIMB) }, 0);
        assert_eq!(unsafe { x.nlimbs() }, 1);
        assert_eq!(unsafe { x.limb(0) }, 1);
    }

    #[test]
    fn non_inplace_rshift_combines_limb_and_bit_shift() {
        let a = unsafe { TestMpi::new(&[0, 3], 0) };
        let x = unsafe { TestMpi::new(&[], 0) };
        assert_eq!(unsafe { mpi_rshift(x.0, a.0, BITS_PER_MPI_LIMB + 1) }, 0);
        assert_eq!(unsafe { x.nlimbs() }, 1);
        assert_eq!(unsafe { x.limb(0) }, 1);
    }

    #[test]
    fn in_place_overshift_produces_zero() {
        let a = unsafe { TestMpi::new(&[7, 1], 0) };
        assert_eq!(unsafe { mpi_rshift(a.0, a.0, BITS_PER_MPI_LIMB * 2) }, 0);
        assert_eq!(unsafe { a.nlimbs() }, 0);
    }

    #[test]
    fn zero_shift_copies_without_invoking_shift_helper() {
        let a = unsafe { TestMpi::new(&[9, 8], 1) };
        let x = unsafe { TestMpi::new(&[], 0) };
        assert_eq!(unsafe { mpi_rshift(x.0, a.0, 0) }, 0);
        assert_eq!(unsafe { x.nlimbs() }, 2);
        assert_eq!(unsafe { x.limb(0) }, 9);
        assert_eq!(unsafe { x.limb(1) }, 8);
    }
}
