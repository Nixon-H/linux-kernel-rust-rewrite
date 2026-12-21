// SPDX-License-Identifier: GPL-2.0-or-later
//! Strict pure-Rust migration of `lib/crypto/mpi/mpi-sub-ui.c`.

use kernel::bindings;
use kernel::ffi::{c_int, c_ulong};
use kernel::prelude::*;

const ENOMEM: c_int = -12;

/// Rust transcription of the static-inline `mpihelp_add_1` from `mpi-inline.h`.
///
/// # Safety
/// The pointers must satisfy the upstream limb-vector contract.
unsafe fn mpihelp_add_1(
    mut res_ptr: *mut c_ulong,
    mut s1_ptr: *mut c_ulong,
    mut s1_size: c_int,
    mut s2_limb: c_ulong,
) -> c_ulong {
    let mut x = unsafe { *s1_ptr };
    s1_ptr = unsafe { s1_ptr.add(1) };
    s2_limb = s2_limb.wrapping_add(x);
    unsafe { *res_ptr = s2_limb };
    res_ptr = unsafe { res_ptr.add(1) };
    if s2_limb < x {
        loop {
            s1_size -= 1;
            if s1_size == 0 {
                break;
            }
            x = unsafe { *s1_ptr }.wrapping_add(1);
            s1_ptr = unsafe { s1_ptr.add(1) };
            unsafe { *res_ptr = x };
            res_ptr = unsafe { res_ptr.add(1) };
            if x != 0 {
                if res_ptr != s1_ptr {
                    let mut i = 0;
                    while i < s1_size - 1 {
                        unsafe { *res_ptr.add(i as usize) = *s1_ptr.add(i as usize) };
                        i += 1;
                    }
                }
                return 0;
            }
        }
        return 1;
    }

    if res_ptr != s1_ptr {
        let mut i = 0;
        while i < s1_size - 1 {
            unsafe { *res_ptr.add(i as usize) = *s1_ptr.add(i as usize) };
            i += 1;
        }
    }
    0
}

/// Rust transcription of the static-inline `mpihelp_sub_1` from `mpi-inline.h`.
///
/// # Safety
/// The pointers must satisfy the upstream limb-vector contract.
unsafe fn mpihelp_sub_1(
    mut res_ptr: *mut c_ulong,
    mut s1_ptr: *mut c_ulong,
    mut s1_size: c_int,
    mut s2_limb: c_ulong,
) -> c_ulong {
    let mut x = unsafe { *s1_ptr };
    s1_ptr = unsafe { s1_ptr.add(1) };
    s2_limb = x.wrapping_sub(s2_limb);
    unsafe { *res_ptr = s2_limb };
    res_ptr = unsafe { res_ptr.add(1) };
    if s2_limb > x {
        loop {
            s1_size -= 1;
            if s1_size == 0 {
                break;
            }
            x = unsafe { *s1_ptr };
            s1_ptr = unsafe { s1_ptr.add(1) };
            unsafe { *res_ptr = x.wrapping_sub(1) };
            res_ptr = unsafe { res_ptr.add(1) };
            if x != 0 {
                if res_ptr != s1_ptr {
                    let mut i = 0;
                    while i < s1_size - 1 {
                        unsafe { *res_ptr.add(i as usize) = *s1_ptr.add(i as usize) };
                        i += 1;
                    }
                }
                return 0;
            }
        }
        return 1;
    }

    if res_ptr != s1_ptr {
        let mut i = 0;
        while i < s1_size - 1 {
            unsafe { *res_ptr.add(i as usize) = *s1_ptr.add(i as usize) };
            i += 1;
        }
    }
    0
}

/// Subtract an unsigned integer from an MPI exactly as upstream `mpi_sub_ui`.
///
/// # Safety
/// Both MPI pointers must be valid as upstream requires; `w` may alias `u`.
#[export]
pub unsafe extern "C" fn mpi_sub_ui(w: bindings::MPI, u: bindings::MPI, vval: c_ulong) -> c_int {
    unsafe {
        if (*u).nlimbs == 0 {
            if bindings::mpi_resize(w, 1) < 0 {
                return ENOMEM;
            }
            *(*w).d = vval;
            (*w).nlimbs = if vval != 0 { 1 } else { 0 };
            (*w).sign = if vval != 0 { 1 } else { 0 };
            return 0;
        }

        if bindings::mpi_resize(w, ((*u).nlimbs + 1) as u32) != 0 {
            return ENOMEM;
        }

        if (*u).sign != 0 {
            let cy = mpihelp_add_1((*w).d, (*u).d, (*u).nlimbs, vval);
            *(*w).d.add((*u).nlimbs as usize) = cy;
            (*w).nlimbs = (*u).nlimbs + cy as c_int;
            (*w).sign = 1;
        } else if (*u).nlimbs == 1 && *(*u).d < vval {
            *(*w).d = vval.wrapping_sub(*(*u).d);
            (*w).nlimbs = 1;
            (*w).sign = 1;
        } else {
            mpihelp_sub_1((*w).d, (*u).d, (*u).nlimbs, vval);
            let top_is_zero = if *(*w).d.add(((*u).nlimbs - 1) as usize) == 0 { 1 } else { 0 };
            (*w).nlimbs = (*u).nlimbs - top_is_zero;
            (*w).sign = 0;
        }

        bindings::mpi_normalize(w);
    }
    0
}
kernel::export_c_symbol_gpl!(mpi_sub_ui);

#[kunit_tests(mpi_sub_ui_rust)]
mod tests {
    use super::*;
    use kernel::ffi::c_uint;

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

        unsafe fn sign(&self) -> c_int {
            unsafe { (*self.0).sign }
        }
    }

    impl Drop for TestMpi {
        fn drop(&mut self) {
            unsafe { bindings::mpi_free(self.0) };
        }
    }

    #[test]
    fn zero_minus_value_is_negative() {
        let u = unsafe { TestMpi::new(&[], 0) };
        let w = unsafe { TestMpi::new(&[], 0) };
        assert_eq!(unsafe { mpi_sub_ui(w.0, u.0, 5) }, 0);
        assert_eq!(unsafe { w.nlimbs() }, 1);
        assert_eq!(unsafe { w.sign() }, 1);
        assert_eq!(unsafe { w.limb(0) }, 5);
    }

    #[test]
    fn zero_minus_zero_stays_zero() {
        let u = unsafe { TestMpi::new(&[], 0) };
        let w = unsafe { TestMpi::new(&[], 0) };
        assert_eq!(unsafe { mpi_sub_ui(w.0, u.0, 0) }, 0);
        assert_eq!(unsafe { w.nlimbs() }, 0);
        assert_eq!(unsafe { w.sign() }, 0);
    }

    #[test]
    fn negative_input_adds_magnitude_and_carry() {
        let u = unsafe { TestMpi::new(&[c_ulong::MAX, c_ulong::MAX], 1) };
        let w = unsafe { TestMpi::new(&[], 0) };
        assert_eq!(unsafe { mpi_sub_ui(w.0, u.0, 1) }, 0);
        assert_eq!(unsafe { w.nlimbs() }, 3);
        assert_eq!(unsafe { w.sign() }, 1);
        assert_eq!(unsafe { w.limb(0) }, 0);
        assert_eq!(unsafe { w.limb(1) }, 0);
        assert_eq!(unsafe { w.limb(2) }, 1);
    }

    #[test]
    fn positive_smaller_input_flips_sign() {
        let u = unsafe { TestMpi::new(&[5], 0) };
        let w = unsafe { TestMpi::new(&[], 0) };
        assert_eq!(unsafe { mpi_sub_ui(w.0, u.0, 7) }, 0);
        assert_eq!(unsafe { w.nlimbs() }, 1);
        assert_eq!(unsafe { w.sign() }, 1);
        assert_eq!(unsafe { w.limb(0) }, 2);
    }

    #[test]
    fn borrow_propagates_and_normalizes_size() {
        let u = unsafe { TestMpi::new(&[0, 1], 0) };
        let w = unsafe { TestMpi::new(&[], 0) };
        assert_eq!(unsafe { mpi_sub_ui(w.0, u.0, 1) }, 0);
        assert_eq!(unsafe { w.nlimbs() }, 1);
        assert_eq!(unsafe { w.sign() }, 0);
        assert_eq!(unsafe { w.limb(0) }, c_ulong::MAX);
    }

    #[test]
    fn borrow_propagates_through_multiple_zero_limbs() {
        let u = unsafe { TestMpi::new(&[0, 0, 1], 0) };
        let w = unsafe { TestMpi::new(&[], 0) };
        assert_eq!(unsafe { mpi_sub_ui(w.0, u.0, 1) }, 0);
        assert_eq!(unsafe { w.nlimbs() }, 2);
        assert_eq!(unsafe { w.sign() }, 0);
        assert_eq!(unsafe { w.limb(0) }, c_ulong::MAX);
        assert_eq!(unsafe { w.limb(1) }, c_ulong::MAX);
    }

    #[test]
    fn output_may_alias_input() {
        let u = unsafe { TestMpi::new(&[0, 1], 0) };
        assert_eq!(unsafe { mpi_sub_ui(u.0, u.0, 1) }, 0);
        assert_eq!(unsafe { u.nlimbs() }, 1);
        assert_eq!(unsafe { u.sign() }, 0);
        assert_eq!(unsafe { u.limb(0) }, c_ulong::MAX);
    }
}
