// SPDX-License-Identifier: GPL-2.0-or-later
//! Strict pure-Rust migration of `lib/crypto/mpi/mpi-mul.c`.

use kernel::bindings;
use kernel::ffi::{c_int, c_uint, c_ulong};
use kernel::prelude::*;

const ENOMEM: c_int = -12;

unsafe extern "C" {
    fn mpihelp_mul(
        prodp: *mut c_ulong,
        up: *mut c_ulong,
        usize_: c_int,
        vp: *mut c_ulong,
        vsize: c_int,
        result: *mut c_ulong,
    ) -> c_int;
    fn mpi_alloc_limb_space(nlimbs: c_uint) -> *mut c_ulong;
    fn mpi_free_limb_space(a: *mut c_ulong);
    fn mpi_assign_limb_space(a: bindings::MPI, ap: *mut c_ulong, nlimbs: c_uint);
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

/// Multiply two MPI values exactly as upstream `mpi_mul`, including the
/// upstream aliasing and temporary-limb ownership rules.
///
/// # Safety
/// All MPI pointers must be valid as upstream requires; `w` may alias inputs.
#[export]
pub unsafe extern "C" fn mpi_mul(w: bindings::MPI, u: bindings::MPI, v: bindings::MPI) -> c_int {
    let (usize_, usign, mut up, vsize, vsign, mut vp) = unsafe {
        if (*u).nlimbs < (*v).nlimbs {
            ((*v).nlimbs, (*v).sign, (*v).d, (*u).nlimbs, (*u).sign, (*u).d)
        } else {
            ((*u).nlimbs, (*u).sign, (*u).d, (*v).nlimbs, (*v).sign, (*v).d)
        }
    };
    let sign_product = usign ^ vsign;
    let mut wp = unsafe { (*w).d };
    let wsize_needed = usize_ + vsize;
    let mut assign_wp = false;
    let mut tmp_limb: *mut c_ulong = core::ptr::null_mut();

    unsafe {
        if (*w).alloced < wsize_needed {
            if wp == up || wp == vp {
                wp = mpi_alloc_limb_space(wsize_needed as c_uint);
                if wp.is_null() {
                    return ENOMEM;
                }
                assign_wp = true;
            } else {
                let err = bindings::mpi_resize(w, wsize_needed as c_uint);
                if err != 0 {
                    return err;
                }
                wp = (*w).d;
            }
        } else if wp == up {
            up = mpi_alloc_limb_space(usize_ as c_uint);
            tmp_limb = up;
            if up.is_null() {
                return ENOMEM;
            }
            if wp == vp {
                vp = up;
            }
            mpn_copy(up, wp, usize_);
        } else if wp == vp {
            vp = mpi_alloc_limb_space(vsize as c_uint);
            tmp_limb = vp;
            if vp.is_null() {
                return ENOMEM;
            }
            mpn_copy(vp, wp, vsize);
        }
    }

    let mut wsize = wsize_needed;
    let mut err = 0;
    if vsize == 0 {
        wsize = 0;
    } else {
        let mut cy = 0 as c_ulong;
        err = unsafe { mpihelp_mul(wp, up, usize_, vp, vsize, core::ptr::addr_of_mut!(cy)) };
        if err != 0 {
            unsafe {
                if assign_wp {
                    mpi_free_limb_space(wp);
                }
                if !tmp_limb.is_null() {
                    mpi_free_limb_space(tmp_limb);
                }
            }
            return err;
        }
        if cy == 0 {
            wsize -= 1;
        }
    }

    unsafe {
        if assign_wp {
            mpi_assign_limb_space(w, wp, wsize as c_uint);
        }
        (*w).nlimbs = wsize;
        (*w).sign = sign_product;
        if !tmp_limb.is_null() {
            mpi_free_limb_space(tmp_limb);
        }
    }
    err
}
kernel::export_c_symbol_gpl!(mpi_mul);

/// Multiply and take the upstream truncating remainder modulo `m`.
///
/// # Safety
/// All MPI pointers must be valid as upstream requires.
#[export]
pub unsafe extern "C" fn mpi_mulm(w: bindings::MPI, u: bindings::MPI, v: bindings::MPI, m: bindings::MPI) -> c_int {
    let err = unsafe { mpi_mul(w, u, v) };
    if err != 0 {
        err
    } else {
        unsafe { bindings::mpi_tdiv_r(w, w, m) }
    }
}
kernel::export_c_symbol_gpl!(mpi_mulm);

#[kunit_tests(mpi_mul_rust)]
mod tests {
    use super::*;

    struct TestMpi(bindings::MPI);

    impl TestMpi {
        unsafe fn new(limbs: &[c_ulong], sign: c_int) -> Self {
            let n = if limbs.is_empty() { 1 } else { limbs.len() } as c_uint;
            unsafe { Self::with_capacity(limbs, sign, n) }
        }

        unsafe fn with_capacity(limbs: &[c_ulong], sign: c_int, capacity: c_uint) -> Self {
            assert!(capacity as usize >= limbs.len());
            let x = unsafe { bindings::mpi_alloc(capacity) };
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
    fn small_product_and_positive_sign_are_exact() {
        let u = unsafe { TestMpi::new(&[6], 0) };
        let v = unsafe { TestMpi::new(&[7], 0) };
        let w = unsafe { TestMpi::new(&[], 0) };
        assert_eq!(unsafe { mpi_mul(w.0, u.0, v.0) }, 0);
        assert_eq!(unsafe { w.nlimbs() }, 1);
        assert_eq!(unsafe { w.sign() }, 0);
        assert_eq!(unsafe { w.limb(0) }, 42);
    }

    #[test]
    fn multilimb_square_produces_exact_carry_chain() {
        let u = unsafe { TestMpi::new(&[1, 1], 0) };
        let w = unsafe { TestMpi::new(&[], 0) };
        assert_eq!(unsafe { mpi_mul(w.0, u.0, u.0) }, 0);
        assert_eq!(unsafe { w.nlimbs() }, 3);
        assert_eq!(unsafe { w.limb(0) }, 1);
        assert_eq!(unsafe { w.limb(1) }, 2);
        assert_eq!(unsafe { w.limb(2) }, 1);
    }

    #[test]
    fn sign_product_uses_xor_semantics() {
        let positive = unsafe { TestMpi::new(&[6], 0) };
        let negative = unsafe { TestMpi::new(&[7], 1) };
        let w = unsafe { TestMpi::new(&[], 0) };
        assert_eq!(unsafe { mpi_mul(w.0, positive.0, negative.0) }, 0);
        assert_eq!(unsafe { w.sign() }, 1);
        assert_eq!(unsafe { mpi_mul(w.0, negative.0, negative.0) }, 0);
        assert_eq!(unsafe { w.sign() }, 0);
    }

    #[test]
    fn zero_operand_produces_zero_size() {
        let u = unsafe { TestMpi::new(&[6], 0) };
        let zero = unsafe { TestMpi::new(&[], 0) };
        let w = unsafe { TestMpi::new(&[], 0) };
        assert_eq!(unsafe { mpi_mul(w.0, u.0, zero.0) }, 0);
        assert_eq!(unsafe { w.nlimbs() }, 0);
    }

    #[test]
    fn preallocated_output_alias_uses_temporary_input_copy() {
        let u = unsafe { TestMpi::with_capacity(&[9], 0, 2) };
        let v = unsafe { TestMpi::new(&[8], 0) };
        assert_eq!(unsafe { mpi_mul(u.0, u.0, v.0) }, 0);
        assert_eq!(unsafe { u.nlimbs() }, 1);
        assert_eq!(unsafe { u.limb(0) }, 72);
    }

    #[test]
    fn output_may_alias_either_input() {
        let u = unsafe { TestMpi::new(&[9], 0) };
        let v = unsafe { TestMpi::new(&[8], 0) };
        assert_eq!(unsafe { mpi_mul(u.0, u.0, v.0) }, 0);
        assert_eq!(unsafe { u.nlimbs() }, 1);
        assert_eq!(unsafe { u.limb(0) }, 72);

        let x = unsafe { TestMpi::new(&[5], 0) };
        let y = unsafe { TestMpi::new(&[4], 0) };
        assert_eq!(unsafe { mpi_mul(y.0, x.0, y.0) }, 0);
        assert_eq!(unsafe { y.nlimbs() }, 1);
        assert_eq!(unsafe { y.limb(0) }, 20);
    }

    #[test]
    fn mulm_applies_truncating_remainder_after_product() {
        let u = unsafe { TestMpi::new(&[17], 0) };
        let v = unsafe { TestMpi::new(&[8], 0) };
        let m = unsafe { TestMpi::new(&[7], 0) };
        let w = unsafe { TestMpi::new(&[], 0) };
        assert_eq!(unsafe { mpi_mulm(w.0, u.0, v.0, m.0) }, 0);
        assert_eq!(unsafe { w.nlimbs() }, 1);
        assert_eq!(unsafe { w.limb(0) }, 3);
    }
}
