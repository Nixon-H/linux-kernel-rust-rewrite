// SPDX-License-Identifier: GPL-2.0-or-later
//! Strict pure-Rust migration of `lib/crypto/mpi/mpi-add.c`.

use kernel::bindings;
use kernel::ffi::{c_int, c_ulong};
use kernel::prelude::*;

const ENOMEM: c_int = -12;

unsafe extern "C" {
    fn mpihelp_add_n(res_ptr: *mut c_ulong, s1_ptr: *mut c_ulong, s2_ptr: *mut c_ulong, size: c_int) -> c_ulong;
    fn mpihelp_sub_n(res_ptr: *mut c_ulong, s1_ptr: *mut c_ulong, s2_ptr: *mut c_ulong, size: c_int) -> c_ulong;
    fn mpihelp_cmp(op1: *mut c_ulong, op2: *mut c_ulong, size: c_int) -> c_int;
    fn mpi_mod(rem: bindings::MPI, dividend: bindings::MPI, divisor: bindings::MPI) -> c_int;
}

#[inline]
unsafe fn mpn_copy(d: *mut c_ulong, s: *mut c_ulong, n: c_int) {
    if n <= 0 {
        return;
    }
    let mut i = 0usize;
    while i < n as usize {
        unsafe { *d.add(i) = *s.add(i) };
        i += 1;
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

/// Rust transcription of the static-inline `mpihelp_add` from `mpi-inline.h`.
///
/// # Safety
/// The pointers must satisfy the upstream limb-vector contract.
unsafe fn mpihelp_add(
    res_ptr: *mut c_ulong,
    s1_ptr: *mut c_ulong,
    s1_size: c_int,
    s2_ptr: *mut c_ulong,
    s2_size: c_int,
) -> c_ulong {
    let mut cy = 0;
    if s2_size != 0 {
        cy = unsafe { mpihelp_add_n(res_ptr, s1_ptr, s2_ptr, s2_size) };
    }
    if s1_size - s2_size != 0 {
        cy = unsafe {
            mpihelp_add_1(
                res_ptr.offset(s2_size as isize),
                s1_ptr.offset(s2_size as isize),
                s1_size - s2_size,
                cy,
            )
        };
    }
    cy
}

/// Rust transcription of the static-inline `mpihelp_sub` from `mpi-inline.h`.
///
/// # Safety
/// The pointers must satisfy the upstream limb-vector contract.
unsafe fn mpihelp_sub(
    res_ptr: *mut c_ulong,
    s1_ptr: *mut c_ulong,
    s1_size: c_int,
    s2_ptr: *mut c_ulong,
    s2_size: c_int,
) -> c_ulong {
    let mut cy = 0;
    if s2_size != 0 {
        cy = unsafe { mpihelp_sub_n(res_ptr, s1_ptr, s2_ptr, s2_size) };
    }
    if s1_size - s2_size != 0 {
        cy = unsafe {
            mpihelp_sub_1(
                res_ptr.offset(s2_size as isize),
                s1_ptr.offset(s2_size as isize),
                s1_size - s2_size,
                cy,
            )
        };
    }
    cy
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

#[inline]
unsafe fn resize_if_needed(a: bindings::MPI, b: c_int) -> c_int {
    if unsafe { (*a).alloced } < b {
        unsafe { bindings::mpi_resize(a, b as u32) }
    } else {
        0
    }
}

/// Add two MPI values exactly as upstream `mpi_add`.
///
/// # Safety
/// All MPI pointers must be valid as upstream requires; `w` may alias either input.
#[export]
pub unsafe extern "C" fn mpi_add(w: bindings::MPI, u: bindings::MPI, v: bindings::MPI) -> c_int {
    let (usize_, usign, vsize, vsign, up, vp) = unsafe {
        if (*u).nlimbs < (*v).nlimbs {
            let usize0 = (*v).nlimbs;
            let usign0 = (*v).sign;
            let vsize0 = (*u).nlimbs;
            let vsign0 = (*u).sign;
            let err = resize_if_needed(w, usize0 + 1);
            if err != 0 {
                return err;
            }
            (usize0, usign0, vsize0, vsign0, (*v).d, (*u).d)
        } else {
            let usize0 = (*u).nlimbs;
            let usign0 = (*u).sign;
            let vsize0 = (*v).nlimbs;
            let vsign0 = (*v).sign;
            let err = resize_if_needed(w, usize0 + 1);
            if err != 0 {
                return err;
            }
            (usize0, usign0, vsize0, vsign0, (*u).d, (*v).d)
        }
    };

    let wp = unsafe { (*w).d };
    let wsize;
    let mut wsign = 0;

    if vsize == 0 {
        unsafe { mpn_copy(wp, up, usize_) };
        wsize = usize_;
        wsign = usign;
    } else if usign != vsign {
        if usize_ != vsize {
            unsafe { mpihelp_sub(wp, up, usize_, vp, vsize) };
            wsize = unsafe { mpn_normalize(wp, usize_) };
            wsign = usign;
        } else if unsafe { mpihelp_cmp(up, vp, usize_) } < 0 {
            unsafe { mpihelp_sub_n(wp, vp, up, usize_) };
            wsize = unsafe { mpn_normalize(wp, usize_) };
            if usign == 0 {
                wsign = 1;
            }
        } else {
            unsafe { mpihelp_sub_n(wp, up, vp, usize_) };
            wsize = unsafe { mpn_normalize(wp, usize_) };
            if usign != 0 {
                wsign = 1;
            }
        }
    } else {
        let cy = unsafe { mpihelp_add(wp, up, usize_, vp, vsize) };
        unsafe { *wp.add(usize_ as usize) = cy };
        wsize = usize_ + cy as c_int;
        if usign != 0 {
            wsign = 1;
        }
    }

    unsafe {
        (*w).nlimbs = wsize;
        (*w).sign = wsign;
    }
    0
}
kernel::export_c_symbol_gpl!(mpi_add);

/// Subtract two MPI values exactly as upstream `mpi_sub`.
///
/// # Safety
/// All MPI pointers must be valid as upstream requires; `w` may alias either input.
#[export]
pub unsafe extern "C" fn mpi_sub(w: bindings::MPI, u: bindings::MPI, v: bindings::MPI) -> c_int {
    let vv = unsafe { bindings::mpi_copy(v) };
    if vv.is_null() {
        return ENOMEM;
    }
    unsafe { (*vv).sign = if (*vv).sign == 0 { 1 } else { 0 } };
    let err = unsafe { mpi_add(w, u, vv) };
    unsafe { bindings::mpi_free(vv) };
    err
}
kernel::export_c_symbol_gpl!(mpi_sub);

/// Add and reduce modulo `m`, preserving upstream `mpi_addm` error behavior.
///
/// # Safety
/// All MPI pointers must be valid as upstream requires.
#[export]
pub unsafe extern "C" fn mpi_addm(w: bindings::MPI, u: bindings::MPI, v: bindings::MPI, m: bindings::MPI) -> c_int {
    let err = unsafe { mpi_add(w, u, v) };
    if err != 0 {
        err
    } else {
        unsafe { mpi_mod(w, w, m) }
    }
}
kernel::export_c_symbol_gpl!(mpi_addm);

/// Subtract and reduce modulo `m`, preserving upstream `mpi_subm` error behavior.
///
/// # Safety
/// All MPI pointers must be valid as upstream requires.
#[export]
pub unsafe extern "C" fn mpi_subm(w: bindings::MPI, u: bindings::MPI, v: bindings::MPI, m: bindings::MPI) -> c_int {
    let err = unsafe { mpi_sub(w, u, v) };
    if err != 0 {
        err
    } else {
        unsafe { mpi_mod(w, w, m) }
    }
}
kernel::export_c_symbol_gpl!(mpi_subm);

#[kunit_tests(mpi_add_rust)]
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
                    (*x).sign = sign;
                }
            } else {
                unsafe {
                    (*x).nlimbs = 0;
                    (*x).sign = sign;
                }
            }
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
    fn add_preserves_multilimb_carry() {
        let u = unsafe { TestMpi::new(&[c_ulong::MAX, 1], 0) };
        let v = unsafe { TestMpi::new(&[1, c_ulong::MAX], 0) };
        let w = unsafe { TestMpi::new(&[], 0) };
        assert_eq!(unsafe { mpi_add(w.0, u.0, v.0) }, 0);
        assert_eq!(unsafe { w.nlimbs() }, 3);
        assert_eq!(unsafe { w.sign() }, 0);
        assert_eq!(unsafe { w.limb(0) }, 0);
        assert_eq!(unsafe { w.limb(1) }, 1);
        assert_eq!(unsafe { w.limb(2) }, 1);
    }

    #[test]
    fn add_mixed_signs_subtracts_magnitude() {
        let u = unsafe { TestMpi::new(&[0, 2], 0) };
        let v = unsafe { TestMpi::new(&[1], 1) };
        let w = unsafe { TestMpi::new(&[], 0) };
        assert_eq!(unsafe { mpi_add(w.0, u.0, v.0) }, 0);
        assert_eq!(unsafe { w.nlimbs() }, 2);
        assert_eq!(unsafe { w.sign() }, 0);
        assert_eq!(unsafe { w.limb(0) }, c_ulong::MAX);
        assert_eq!(unsafe { w.limb(1) }, 1);
    }

    #[test]
    fn add_equal_size_mixed_signs_uses_larger_magnitude_sign() {
        let u = unsafe { TestMpi::new(&[5], 0) };
        let v = unsafe { TestMpi::new(&[7], 1) };
        let w = unsafe { TestMpi::new(&[], 0) };
        assert_eq!(unsafe { mpi_add(w.0, u.0, v.0) }, 0);
        assert_eq!(unsafe { w.nlimbs() }, 1);
        assert_eq!(unsafe { w.sign() }, 1);
        assert_eq!(unsafe { w.limb(0) }, 2);
    }

    #[test]
    fn add_zero_operand_copies_sign_and_limbs() {
        let u = unsafe { TestMpi::new(&[9, 0, 4], 1) };
        let v = unsafe { TestMpi::new(&[], 0) };
        let w = unsafe { TestMpi::new(&[], 0) };
        assert_eq!(unsafe { mpi_add(w.0, u.0, v.0) }, 0);
        assert_eq!(unsafe { w.nlimbs() }, 3);
        assert_eq!(unsafe { w.sign() }, 1);
        assert_eq!(unsafe { w.limb(0) }, 9);
        assert_eq!(unsafe { w.limb(1) }, 0);
        assert_eq!(unsafe { w.limb(2) }, 4);
    }

    #[test]
    fn sub_uses_inverted_copy_without_mutating_input() {
        let u = unsafe { TestMpi::new(&[10], 0) };
        let v = unsafe { TestMpi::new(&[3], 0) };
        let w = unsafe { TestMpi::new(&[], 0) };
        assert_eq!(unsafe { mpi_sub(w.0, u.0, v.0) }, 0);
        assert_eq!(unsafe { w.nlimbs() }, 1);
        assert_eq!(unsafe { w.sign() }, 0);
        assert_eq!(unsafe { w.limb(0) }, 7);
        assert_eq!(unsafe { v.sign() }, 0);
        assert_eq!(unsafe { v.limb(0) }, 3);
    }

    #[test]
    fn add_supports_output_aliasing_input() {
        let u = unsafe { TestMpi::new(&[c_ulong::MAX, 1], 0) };
        let v = unsafe { TestMpi::new(&[1], 0) };
        assert_eq!(unsafe { mpi_add(u.0, u.0, v.0) }, 0);
        assert_eq!(unsafe { u.nlimbs() }, 2);
        assert_eq!(unsafe { u.limb(0) }, 0);
        assert_eq!(unsafe { u.limb(1) }, 2);
    }

    #[test]
    fn equal_magnitudes_cancel_to_zero() {
        let u = unsafe { TestMpi::new(&[5], 0) };
        let v = unsafe { TestMpi::new(&[5], 1) };
        let w = unsafe { TestMpi::new(&[], 0) };
        assert_eq!(unsafe { mpi_add(w.0, u.0, v.0) }, 0);
        assert_eq!(unsafe { w.nlimbs() }, 0);
        assert_eq!(unsafe { w.sign() }, 0);
    }

    #[test]
    fn sub_supports_output_aliasing_subtrahend() {
        let u = unsafe { TestMpi::new(&[10], 0) };
        let v = unsafe { TestMpi::new(&[3], 0) };
        assert_eq!(unsafe { mpi_sub(v.0, u.0, v.0) }, 0);
        assert_eq!(unsafe { v.nlimbs() }, 1);
        assert_eq!(unsafe { v.sign() }, 0);
        assert_eq!(unsafe { v.limb(0) }, 7);
    }

    #[test]
    fn addm_and_subm_apply_modulo_after_arithmetic() {
        let u = unsafe { TestMpi::new(&[17], 0) };
        let v = unsafe { TestMpi::new(&[8], 0) };
        let m = unsafe { TestMpi::new(&[7], 0) };
        let w = unsafe { TestMpi::new(&[], 0) };
        assert_eq!(unsafe { mpi_addm(w.0, u.0, v.0, m.0) }, 0);
        assert_eq!(unsafe { w.nlimbs() }, 1);
        assert_eq!(unsafe { w.limb(0) }, 4);
        assert_eq!(unsafe { mpi_subm(w.0, u.0, v.0, m.0) }, 0);
        assert_eq!(unsafe { w.nlimbs() }, 1);
        assert_eq!(unsafe { w.limb(0) }, 2);
    }
}
