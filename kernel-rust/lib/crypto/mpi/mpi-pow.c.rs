// SPDX-License-Identifier: GPL-2.0-or-later
//! Strict pure-Rust migration of `lib/crypto/mpi/mpi-pow.c` (Linux 7.3.7).
//!
//! Canonical target: `kernel-rust/lib/crypto/mpi/mpi-pow.c.rs`
//! Integrated object: `mpi-pow_rust.o`

use kernel::bindings;
use kernel::ffi::{self, c_int, c_uint, c_ulong};
use kernel::prelude::*;

include!("longlong_rust.rs");

type MpiLimb = c_ulong;
type MpiSize = c_int;
type MpiPtr = *mut MpiLimb;
type MpiLimbSigned = ffi::c_long;

const KARATSUBA_THRESHOLD: MpiSize = 16;
const BITS_PER_MPI_LIMB: MpiSize = (core::mem::size_of::<MpiLimb>() as MpiSize) * 8;
const ENOMEM: c_int = -(bindings::ENOMEM as c_int);
const EINVAL: c_int = -(bindings::EINVAL as c_int);

/// ABI-compatible transcription of the Karatsuba multiplication context.
#[repr(C)]
#[allow(non_camel_case_types)]
pub struct karatsuba_ctx {
    /// Next recursively allocated context.
    pub next: *mut karatsuba_ctx,
    /// Temporary multiplication workspace.
    pub tspace: MpiPtr,
    /// Allocated workspace size in limbs.
    pub tspace_size: MpiSize,
    /// Temporary product workspace.
    pub tp: MpiPtr,
    /// Allocated product-workspace size in limbs.
    pub tp_size: MpiSize,
}

unsafe extern "C" {
    fn mpi_alloc_limb_space(nlimbs: c_uint) -> MpiPtr;
    fn mpi_free_limb_space(a: MpiPtr);
    fn mpi_assign_limb_space(a: bindings::MPI, ap: MpiPtr, nlimbs: c_uint);
    fn mpi_resize(a: bindings::MPI, nlimbs: c_uint) -> c_int;
    fn mpihelp_divrem(qp: MpiPtr, qextra_limbs: MpiSize, np: MpiPtr, nsize: MpiSize, dp: MpiPtr, dsize: MpiSize) -> MpiLimb;
    fn mpihelp_lshift(wp: MpiPtr, up: MpiPtr, usize_: MpiSize, cnt: c_uint) -> MpiLimb;
    fn mpihelp_rshift(wp: MpiPtr, up: MpiPtr, usize_: MpiSize, cnt: c_uint) -> MpiLimb;
    fn mpihelp_sub_n(res_ptr: MpiPtr, s1_ptr: MpiPtr, s2_ptr: MpiPtr, size: MpiSize) -> MpiLimb;
    fn mpih_sqr_n_basecase(prodp: MpiPtr, up: MpiPtr, size: MpiSize);
    fn mpih_sqr_n(prodp: MpiPtr, up: MpiPtr, size: MpiSize, tspace: MpiPtr);
    fn mpihelp_mul(prodp: MpiPtr, up: MpiPtr, usize_: MpiSize, vp: MpiPtr, vsize: MpiSize, result: *mut MpiLimb) -> c_int;
    fn mpihelp_mul_karatsuba_case(prodp: MpiPtr, up: MpiPtr, usize_: MpiSize, vp: MpiPtr, vsize: MpiSize, ctx: *mut karatsuba_ctx) -> c_int;
    fn mpihelp_release_karatsuba_ctx(ctx: *mut karatsuba_ctx);
}

#[inline(always)]
unsafe fn ptr_add(ptr: MpiPtr, count: MpiSize) -> MpiPtr {
    unsafe { ptr.offset(count as isize) }
}

/// Forward limb copy, preserving the overlap behavior of upstream `MPN_COPY`.
#[inline(always)]
unsafe fn mpn_copy(dst: MpiPtr, src: MpiPtr, n: MpiSize) {
    let mut i: MpiSize = 0;
    while i < n {
        unsafe { *dst.offset(i as isize) = *src.offset(i as isize) };
        i = i.wrapping_add(1);
    }
}

/// Rust transcription of upstream `MPN_NORMALIZE`; returns the adjusted count.
#[inline(always)]
unsafe fn mpn_normalize(d: MpiPtr, mut n: MpiSize) -> MpiSize {
    while n > 0 {
        if unsafe { *d.offset(n.wrapping_sub(1) as isize) } != 0 {
            break;
        }
        n = n.wrapping_sub(1);
    }
    n
}

/// Rust transcription of the static-inline `mpihelp_sub_1` from `mpi-inline.h`.
unsafe fn mpihelp_sub_1(
    mut res_ptr: MpiPtr,
    mut s1_ptr: MpiPtr,
    mut s1_size: MpiSize,
    mut s2_limb: MpiLimb,
) -> MpiLimb {
    let mut x = unsafe { *s1_ptr };
    s1_ptr = unsafe { s1_ptr.add(1) };
    s2_limb = x.wrapping_sub(s2_limb);
    unsafe { *res_ptr = s2_limb };
    res_ptr = unsafe { res_ptr.add(1) };
    if s2_limb > x {
        loop {
            s1_size = s1_size.wrapping_sub(1);
            if s1_size == 0 {
                break;
            }
            x = unsafe { *s1_ptr };
            s1_ptr = unsafe { s1_ptr.add(1) };
            unsafe { *res_ptr = x.wrapping_sub(1) };
            res_ptr = unsafe { res_ptr.add(1) };
            if x != 0 {
                if res_ptr != s1_ptr {
                    let mut i: MpiSize = 0;
                    while i < s1_size.wrapping_sub(1) {
                        unsafe { *res_ptr.offset(i as isize) = *s1_ptr.offset(i as isize) };
                        i = i.wrapping_add(1);
                    }
                }
                return 0;
            }
        }
        return 1;
    }

    if res_ptr != s1_ptr {
        let mut i: MpiSize = 0;
        while i < s1_size.wrapping_sub(1) {
            unsafe { *res_ptr.offset(i as isize) = *s1_ptr.offset(i as isize) };
            i = i.wrapping_add(1);
        }
    }
    0
}

/// Rust transcription of the static-inline `mpihelp_sub` from `mpi-inline.h`.
unsafe fn mpihelp_sub(
    res_ptr: MpiPtr,
    s1_ptr: MpiPtr,
    s1_size: MpiSize,
    s2_ptr: MpiPtr,
    s2_size: MpiSize,
) -> MpiLimb {
    let mut cy = 0;
    if s2_size != 0 {
        cy = unsafe { mpihelp_sub_n(res_ptr, s1_ptr, s2_ptr, s2_size) };
    }
    if s1_size.wrapping_sub(s2_size) != 0 {
        cy = unsafe {
            mpihelp_sub_1(
                ptr_add(res_ptr, s2_size),
                ptr_add(s1_ptr, s2_size),
                s1_size.wrapping_sub(s2_size),
                cy,
            )
        };
    }
    cy
}

#[inline]
fn cond_resched() {
    #[cfg(CONFIG_DEBUG_ATOMIC_SLEEP)]
    unsafe {
        bindings::__might_resched(c"lib/crypto/mpi/mpi-pow.c".as_ptr().cast(), 242, 0);
    }

    #[cfg(any(not(CONFIG_PREEMPTION), CONFIG_PREEMPT_DYNAMIC))]
    unsafe {
        bindings::__cond_resched();
    }
}

/// Compute `res = base ^ exp mod modulus` exactly as upstream `mpi_powm`.
///
/// # Safety
/// All MPI objects must satisfy the upstream MPI representation, ownership,
/// and aliasing contract. The result object is mutated in place.
#[export]
pub unsafe extern "C" fn mpi_powm(
    res: bindings::MPI,
    base: bindings::MPI,
    exp: bindings::MPI,
    modulus: bindings::MPI,
) -> c_int {
    let mut mp_marker: MpiPtr = core::ptr::null_mut();
    let mut bp_marker: MpiPtr = core::ptr::null_mut();
    let mut ep_marker: MpiPtr = core::ptr::null_mut();
    let mut xp_marker: MpiPtr = core::ptr::null_mut();
    let mut tspace: MpiPtr = core::ptr::null_mut();
    let mut karactx: karatsuba_ctx = unsafe { core::mem::zeroed() };

    let esize: MpiSize = unsafe { (*exp).nlimbs };
    let msize: MpiSize = unsafe { (*modulus).nlimbs };
    let size: MpiSize = msize.wrapping_mul(2);
    let msign: c_int = unsafe { (*modulus).sign };

    let mut rp: MpiPtr = unsafe { (*res).d };
    let mut ep: MpiPtr = unsafe { (*exp).d };
    let mut assign_rp = false;
    let mut tsize: MpiSize = 0;
    let mut rc: c_int = ENOMEM;

    if msize == 0 {
        return EINVAL;
    }

    if esize == 0 {
        unsafe {
            (*res).nlimbs = if msize == 1 && *(*modulus).d == 1 { 0 } else { 1 };
            if (*res).nlimbs != 0 {
                if mpi_resize(res, 1) < 0 {
                    rc = ENOMEM;
                } else {
                    rp = (*res).d;
                    *rp = 1;
                    (*res).sign = 0;
                    rc = 0;
                }
            } else {
                (*res).sign = 0;
                rc = 0;
            }
        }
    } else {
        'main: {
            let mut mp: MpiPtr;
            let mut bp: MpiPtr;
            let mut bsize: MpiSize;
            let mut rsize: MpiSize;
            let bsign: c_int;
            let mut rsign: c_int;
            let mod_shift_cnt: c_int;
            let negative_result: bool;

            mp = unsafe { mpi_alloc_limb_space(msize as c_uint) };
            mp_marker = mp;
            if mp.is_null() {
                break 'main;
            }

            mod_shift_cnt = unsafe { count_leading_zeros(*ptr_add((*modulus).d, msize.wrapping_sub(1))) as c_int };
            if mod_shift_cnt != 0 {
                unsafe { mpihelp_lshift(mp, (*modulus).d, msize, mod_shift_cnt as c_uint) };
            } else {
                unsafe { mpn_copy(mp, (*modulus).d, msize) };
            }

            bsize = unsafe { (*base).nlimbs };
            bsign = unsafe { (*base).sign };
            if bsize > msize {
                bp = unsafe { mpi_alloc_limb_space(bsize.wrapping_add(1) as c_uint) };
                bp_marker = bp;
                if bp.is_null() {
                    break 'main;
                }
                unsafe {
                    mpn_copy(bp, (*base).d, bsize);
                    mpihelp_divrem(ptr_add(bp, msize), 0, bp, bsize, mp, msize);
                }
                bsize = msize;
                bsize = unsafe { mpn_normalize(bp, bsize) };
            } else {
                bp = unsafe { (*base).d };
            }

            if bsize == 0 {
                unsafe {
                    (*res).nlimbs = 0;
                    (*res).sign = 0;
                }
                rc = 0;
                break 'main;
            }

            if unsafe { (*res).alloced } < size {
                if rp == ep || rp == mp || rp == bp {
                    rp = unsafe { mpi_alloc_limb_space(size as c_uint) };
                    if rp.is_null() {
                        break 'main;
                    }
                    assign_rp = true;
                } else {
                    if unsafe { mpi_resize(res, size as c_uint) } < 0 {
                        break 'main;
                    }
                    rp = unsafe { (*res).d };
                }
            } else {
                if rp == bp {
                    if !bp_marker.is_null() {
                        unsafe { bindings::BUG() };
                    }
                    bp = unsafe { mpi_alloc_limb_space(bsize as c_uint) };
                    bp_marker = bp;
                    if bp.is_null() {
                        break 'main;
                    }
                    unsafe { mpn_copy(bp, rp, bsize) };
                }
                if rp == ep {
                    ep = unsafe { mpi_alloc_limb_space(esize as c_uint) };
                    ep_marker = ep;
                    if ep.is_null() {
                        break 'main;
                    }
                    unsafe { mpn_copy(ep, rp, esize) };
                }
                if rp == mp {
                    if !mp_marker.is_null() {
                        unsafe { bindings::BUG() };
                    }
                    mp = unsafe { mpi_alloc_limb_space(msize as c_uint) };
                    mp_marker = mp;
                    if mp.is_null() {
                        break 'main;
                    }
                    unsafe { mpn_copy(mp, rp, msize) };
                }
            }

            unsafe { mpn_copy(rp, bp, bsize) };
            rsize = bsize;
            rsign = bsign;

            let mut i: MpiSize;
            let mut xp: MpiPtr;
            let mut c: c_int;
            let mut e: MpiLimb;
            let carry_limb: MpiLimb;

            xp = unsafe { mpi_alloc_limb_space(2u32.wrapping_mul(msize.wrapping_add(1) as u32)) };
            xp_marker = xp;
            if xp.is_null() {
                break 'main;
            }

            negative_result = unsafe { (*ep & 1) != 0 && (*base).sign != 0 };

            i = esize.wrapping_sub(1);
            e = unsafe { *ep.offset(i as isize) };
            c = count_leading_zeros(e) as c_int;
            e = e.wrapping_shl(c as u32).wrapping_shl(1);
            c = BITS_PER_MPI_LIMB.wrapping_sub(1).wrapping_sub(c);

            loop {
                while c != 0 {
                    let mut xsize: MpiSize;

                    if rsize < KARATSUBA_THRESHOLD {
                        unsafe { mpih_sqr_n_basecase(xp, rp, rsize) };
                    } else {
                        if tspace.is_null() {
                            tsize = rsize.wrapping_mul(2);
                            tspace = unsafe { mpi_alloc_limb_space(tsize as c_uint) };
                            if tspace.is_null() {
                                break 'main;
                            }
                        } else if tsize < rsize.wrapping_mul(2) {
                            unsafe { mpi_free_limb_space(tspace) };
                            tsize = rsize.wrapping_mul(2);
                            tspace = unsafe { mpi_alloc_limb_space(tsize as c_uint) };
                            if tspace.is_null() {
                                break 'main;
                            }
                        }
                        unsafe { mpih_sqr_n(xp, rp, rsize, tspace) };
                    }

                    xsize = rsize.wrapping_mul(2);
                    if xsize > msize {
                        unsafe { mpihelp_divrem(ptr_add(xp, msize), 0, xp, xsize, mp, msize) };
                        xsize = msize;
                    }

                    core::mem::swap(&mut rp, &mut xp);
                    rsize = xsize;

                    if (e as MpiLimbSigned) < 0 {
                        if bsize < KARATSUBA_THRESHOLD {
                            let mut tmp: MpiLimb = 0;
                            if unsafe { mpihelp_mul(xp, rp, rsize, bp, bsize, &mut tmp) } < 0 {
                                break 'main;
                            }
                        } else {
                            if unsafe {
                                mpihelp_mul_karatsuba_case(xp, rp, rsize, bp, bsize, &mut karactx)
                            } < 0
                            {
                                break 'main;
                            }
                        }

                        xsize = rsize.wrapping_add(bsize);
                        if xsize > msize {
                            unsafe { mpihelp_divrem(ptr_add(xp, msize), 0, xp, xsize, mp, msize) };
                            xsize = msize;
                        }

                        core::mem::swap(&mut rp, &mut xp);
                        rsize = xsize;
                    }
                    e = e.wrapping_shl(1);
                    c = c.wrapping_sub(1);
                    cond_resched();
                }

                i = i.wrapping_sub(1);
                if i < 0 {
                    break;
                }
                e = unsafe { *ep.offset(i as isize) };
                c = BITS_PER_MPI_LIMB;
            }

            if mod_shift_cnt != 0 {
                carry_limb = unsafe { mpihelp_lshift((*res).d, rp, rsize, mod_shift_cnt as c_uint) };
                rp = unsafe { (*res).d };
                if carry_limb != 0 {
                    unsafe { *rp.offset(rsize as isize) = carry_limb };
                    rsize = rsize.wrapping_add(1);
                }
            } else {
                unsafe { mpn_copy((*res).d, rp, rsize) };
                rp = unsafe { (*res).d };
            }

            if rsize >= msize {
                unsafe { mpihelp_divrem(ptr_add(rp, msize), 0, rp, rsize, mp, msize) };
                rsize = msize;
            }

            if mod_shift_cnt != 0 {
                unsafe { mpihelp_rshift(rp, rp, rsize, mod_shift_cnt as c_uint) };
            }
            rsize = unsafe { mpn_normalize(rp, rsize) };

            if negative_result && rsize != 0 {
                if mod_shift_cnt != 0 {
                    unsafe { mpihelp_rshift(mp, mp, msize, mod_shift_cnt as c_uint) };
                }
                unsafe { mpihelp_sub(rp, mp, msize, rp, rsize) };
                rsize = msize;
                rsign = msign;
                rsize = unsafe { mpn_normalize(rp, rsize) };
            }
            unsafe {
                (*res).nlimbs = rsize;
                (*res).sign = rsign;
            }
            rc = 0;
        }
    }

    unsafe { mpihelp_release_karatsuba_ctx(&mut karactx) };
    if assign_rp {
        unsafe { mpi_assign_limb_space(res, rp, size as c_uint) };
    }
    if !mp_marker.is_null() {
        unsafe { mpi_free_limb_space(mp_marker) };
    }
    if !bp_marker.is_null() {
        unsafe { mpi_free_limb_space(bp_marker) };
    }
    if !ep_marker.is_null() {
        unsafe { mpi_free_limb_space(ep_marker) };
    }
    if !xp_marker.is_null() {
        unsafe { mpi_free_limb_space(xp_marker) };
    }
    if !tspace.is_null() {
        unsafe { mpi_free_limb_space(tspace) };
    }
    rc
}
kernel::export_c_symbol_gpl!(mpi_powm);

#[kunit_tests(mpi_powm_rust)]
mod tests {
    use super::*;

    struct TestMpi(bindings::MPI);

    impl TestMpi {
        unsafe fn new(limbs: &[MpiLimb], sign: c_int) -> Self {
            let capacity = if limbs.is_empty() { 1 } else { limbs.len() } as c_uint;
            unsafe { Self::with_capacity(limbs, sign, capacity) }
        }

        unsafe fn with_capacity(limbs: &[MpiLimb], sign: c_int, capacity: c_uint) -> Self {
            let x = unsafe { bindings::mpi_alloc(capacity) };
            assert!(!x.is_null());
            unsafe {
                if !limbs.is_empty() {
                    core::ptr::copy_nonoverlapping(limbs.as_ptr(), (*x).d, limbs.len());
                    (*x).nlimbs = limbs.len() as c_int;
                } else {
                    (*x).nlimbs = 0;
                }
                (*x).sign = sign;
            }
            Self(x)
        }

        unsafe fn limb(&self, index: usize) -> MpiLimb {
            unsafe { *(*self.0).d.add(index) }
        }

        unsafe fn nlimbs(&self) -> c_int {
            unsafe { (*self.0).nlimbs }
        }

        unsafe fn sign(&self) -> c_int {
            unsafe { (*self.0).sign }
        }

        unsafe fn expect_limbs(&self, expected: &[MpiLimb]) {
            assert_eq!(unsafe { self.nlimbs() } as usize, expected.len());
            for (i, limb) in expected.iter().enumerate() {
                assert_eq!(unsafe { self.limb(i) }, *limb, "limb {} mismatch", i);
            }
        }
    }

    impl Drop for TestMpi {
        fn drop(&mut self) {
            unsafe { bindings::mpi_free(self.0) };
        }
    }

    #[test]
    fn small_exponentiation_is_exact() {
        let b = unsafe { TestMpi::new(&[3], 0) };
        let e = unsafe { TestMpi::new(&[4], 0) };
        let m = unsafe { TestMpi::new(&[5], 0) };
        let r = unsafe { TestMpi::new(&[], 0) };
        assert_eq!(unsafe { mpi_powm(r.0, b.0, e.0, m.0) }, 0);
        unsafe { r.expect_limbs(&[1]) };
        assert_eq!(unsafe { r.sign() }, 0);
    }

    #[test]
    fn zero_exponent_and_modulus_one_match_upstream_edges() {
        let b = unsafe { TestMpi::new(&[9], 0) };
        let e = unsafe { TestMpi::new(&[], 0) };
        let m = unsafe { TestMpi::new(&[7], 0) };
        let one = unsafe { TestMpi::new(&[1], 0) };
        let r = unsafe { TestMpi::new(&[], 0) };
        assert_eq!(unsafe { mpi_powm(r.0, b.0, e.0, m.0) }, 0);
        unsafe { r.expect_limbs(&[1]) };
        assert_eq!(unsafe { mpi_powm(r.0, b.0, e.0, one.0) }, 0);
        assert_eq!(unsafe { r.nlimbs() }, 0);
        assert_eq!(unsafe { r.sign() }, 0);
    }

    #[test]
    fn zero_modulus_is_einval() {
        let b = unsafe { TestMpi::new(&[2], 0) };
        let e = unsafe { TestMpi::new(&[3], 0) };
        let m = unsafe { TestMpi::new(&[], 0) };
        let r = unsafe { TestMpi::new(&[], 0) };
        assert_eq!(unsafe { mpi_powm(r.0, b.0, e.0, m.0) }, EINVAL);
    }

    #[test]
    fn negative_base_sign_depends_on_exponent_parity() {
        let b = unsafe { TestMpi::new(&[2], 1) };
        let odd = unsafe { TestMpi::new(&[3], 0) };
        let even = unsafe { TestMpi::new(&[4], 0) };
        let m = unsafe { TestMpi::new(&[5], 0) };
        let r = unsafe { TestMpi::new(&[], 0) };
        assert_eq!(unsafe { mpi_powm(r.0, b.0, odd.0, m.0) }, 0);
        unsafe { r.expect_limbs(&[2]) };
        assert_eq!(unsafe { r.sign() }, 0);
        assert_eq!(unsafe { mpi_powm(r.0, b.0, even.0, m.0) }, 0);
        unsafe { r.expect_limbs(&[1]) };
        // Upstream initializes rsign from bsign and only overrides it in the
        // odd-exponent negative-result fixup. Preserve that observable even
        // though positive-magnitude even powers keep the negative input sign.
        assert_eq!(unsafe { r.sign() }, 1);
    }


    #[test]
    fn oversized_base_is_reduced_before_exponentiation() {
        // 2^64 has one more limb than the one-limb modulus, so this exercises
        // the upstream bsize > msize division/copy reduction branch.
        let b = unsafe { TestMpi::new(&[0, 1], 0) };
        let e = unsafe { TestMpi::new(&[2], 0) };
        let m = unsafe { TestMpi::new(&[5], 0) };
        let r = unsafe { TestMpi::new(&[], 0) };
        assert_eq!(unsafe { mpi_powm(r.0, b.0, e.0, m.0) }, 0);
        unsafe { r.expect_limbs(&[1]) };
        assert_eq!(unsafe { r.sign() }, 0);
    }

    #[test]
    fn output_may_alias_base_exponent_or_modulus() {
        let b = unsafe { TestMpi::with_capacity(&[4], 0, 2) };
        let e = unsafe { TestMpi::new(&[3], 0) };
        let m = unsafe { TestMpi::new(&[7], 0) };

        assert_eq!(unsafe { mpi_powm(b.0, b.0, e.0, m.0) }, 0);
        unsafe { b.expect_limbs(&[1]) };

        let b2 = unsafe { TestMpi::new(&[4], 0) };
        let e2 = unsafe { TestMpi::with_capacity(&[3], 0, 2) };
        assert_eq!(unsafe { mpi_powm(e2.0, b2.0, e2.0, m.0) }, 0);
        unsafe { e2.expect_limbs(&[1]) };

        let b3 = unsafe { TestMpi::new(&[4], 0) };
        let e3 = unsafe { TestMpi::new(&[3], 0) };
        let m3 = unsafe { TestMpi::with_capacity(&[7], 0, 2) };
        assert_eq!(unsafe { mpi_powm(m3.0, b3.0, e3.0, m3.0) }, 0);
        unsafe { m3.expect_limbs(&[1]) };
    }

    #[test]
    fn karatsuba_sized_unnormalized_modulus_matches_reference() {
        let modulus: [MpiLimb; 16] = [
            0x1b69b4bacd05f15, 0, 0, 0, 0, 0, 0, 0,
            0, 0, 0, 0, 0, 0, 0, 0x4000000000000000,
        ];
        let base: [MpiLimb; 16] = [
            0x56789abcdef12345, 0x1234, 0, 0, 0, 0, 0, 0,
            0, 0, 0, 0, 0, 0, 0, 0x10000000000,
        ];
        let expected: [MpiLimb; 16] = [
            0x5332d68932b1d46f, 0xd4dc2a2996c10f4a,
            0x426fef66ba7cf5f5, 0x1df5d70e57cfd6f5,
            0x70cab80627b0dd25, 0xf3cd8dfc19a5b9ad,
            0xd54d19fc2c7d3830, 0x0bfcc0cdc963656e,
            0xf5a574cb93cc4dbc, 0xbc24e7d16200b658,
            0xe4bdd90aa3a48a94, 0xf3942d559f0d6c12,
            0xc1a160d8f3fa4563, 0xbaf4a9626830016b,
            0xcb77015a97dfa466, 0x2c72fe85f119dc0d,
        ];
        let b = unsafe { TestMpi::new(&base, 0) };
        let e = unsafe { TestMpi::new(&[65537], 0) };
        let m = unsafe { TestMpi::new(&modulus, 0) };
        let r = unsafe { TestMpi::new(&[], 0) };
        assert_eq!(unsafe { mpi_powm(r.0, b.0, e.0, m.0) }, 0);
        unsafe { r.expect_limbs(&expected) };
        assert_eq!(unsafe { r.sign() }, 0);
    }

    #[test]
    fn karatsuba_sized_normalized_modulus_matches_reference() {
        let modulus: [MpiLimb; 16] = [
            0xdb4da5f7ef412b1, 0, 0, 0, 0, 0, 0, 0,
            0, 0, 0, 0, 0, 0, 0, 0x8000000000000000,
        ];
        let base: [MpiLimb; 16] = [
            0x56789abcdef12345, 0x1234, 0, 0, 0, 0, 0, 0,
            0, 0, 0, 0, 0, 0, 0, 0x10000000000,
        ];
        let expected: [MpiLimb; 16] = [
            0x60c79d773c5431a9, 0xc923dda33c90f311,
            0x40f191308021dc31, 0xf1b347178e70ef45,
            0xa1552f9f252ee1b6, 0xec3108256aee499f,
            0x1f45ebe601782949, 0xd0c4b38d5b0e6f08,
            0x69f16776fadec6ba, 0x92d5ecc470bad32f,
            0xa949d5e8a1392fd5, 0x31bea00558e282b8,
            0x9808e762aa273fa5, 0x24127e49623c0773,
            0x3cb6d1e1f3a516ea, 0x4dff9a906129a660,
        ];
        let b = unsafe { TestMpi::with_capacity(&base, 0, 32) };
        let e = unsafe { TestMpi::new(&[65537], 0) };
        let m = unsafe { TestMpi::new(&modulus, 0) };
        assert_eq!(unsafe { mpi_powm(b.0, b.0, e.0, m.0) }, 0);
        unsafe { b.expect_limbs(&expected) };
        assert_eq!(unsafe { b.sign() }, 0);
    }
}
