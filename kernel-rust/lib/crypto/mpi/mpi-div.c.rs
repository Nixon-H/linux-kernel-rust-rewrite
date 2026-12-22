// SPDX-License-Identifier: GPL-2.0
//! Rust replacement for `lib/crypto/mpi/mpi-div.c` (Linux 7.3.7).
//!
//! Canonical target: `kernel-rust/lib/crypto/mpi/mpi-div.c.rs`
//! Integrated object: `mpi-div_rust.o`

use kernel::bindings;
use kernel::ffi;
use kernel::prelude::*;

#[allow(non_camel_case_types)]
type mpi_limb_t = ffi::c_ulong;
#[allow(non_camel_case_types)]
type mpi_size_t = ffi::c_int;
#[allow(non_camel_case_types)]
type mpi_ptr_t = *mut mpi_limb_t;

type Mpi = *mut bindings::gcry_mpi;

// Shared longlong helpers are provided by the project-side pure-Rust include.
// Expected signatures (per project convention):
// - add_ssaaaa/sub_ddmmss/umul_ppmm/udiv_qrnnd/udiv_qrnnd_preinv return tuples
// - count_leading_zeros(x) returns the leading-zero count
// This file does not redefine them.
include!("longlong_rust.rs");

unsafe extern "C" {
    fn mpihelp_mod_1(dividend_ptr: mpi_ptr_t, dividend_size: mpi_size_t, divisor_limb: mpi_limb_t) -> mpi_limb_t;
    fn mpihelp_divrem(qp: mpi_ptr_t, qextra_limbs: mpi_size_t, np: mpi_ptr_t, nsize: mpi_size_t, dp: mpi_ptr_t, dsize: mpi_size_t) -> mpi_limb_t;
    fn mpihelp_divmod_1(quot_ptr: mpi_ptr_t, dividend_ptr: mpi_ptr_t, dividend_size: mpi_size_t, divisor_limb: mpi_limb_t) -> mpi_limb_t;
    fn mpihelp_lshift(wp: mpi_ptr_t, up: mpi_ptr_t, usize_: mpi_size_t, cnt: ffi::c_uint) -> mpi_limb_t;
    fn mpihelp_rshift(wp: mpi_ptr_t, up: mpi_ptr_t, usize_: mpi_size_t, cnt: ffi::c_uint) -> mpi_limb_t;
    fn mpi_alloc_limb_space(nlimbs: ffi::c_uint) -> mpi_ptr_t;
    fn mpi_free_limb_space(a: mpi_ptr_t);
}

#[inline]
unsafe fn mpn_copy(dst: mpi_ptr_t, src: *const mpi_limb_t, n: mpi_size_t) {
unsafe {

    // Signed count: never cast a negative count to usize. Upstream callers pass
    // non-negative limb counts; a non-positive count copies nothing.
    let mut i: mpi_size_t = 0;
    while i < n {
        // i is non-negative and < n (a signed limb count), so isize is in range.
        *dst.offset(i as isize) = *src.offset(i as isize);
        i = i.wrapping_add(1);
    }

}
}

#[inline]
unsafe fn mpn_normalize(ptr: *const mpi_limb_t, nlimbs: &mut mpi_size_t) {
unsafe {

    // Signed count: decrement only while positive; no usize length is derived.
    while *nlimbs > 0 {
        let top = (*nlimbs).wrapping_sub(1) as isize;
        if *ptr.offset(top) == 0 {
            *nlimbs = (*nlimbs).wrapping_sub(1);
        } else {
            break;
        }
    }

}
}

#[inline]
fn mpi_size_to_alloc(nlimbs: mpi_size_t) -> ffi::c_uint {
    // Allocation sizes come from non-negative signed limb counts in valid MPI
    // objects. Keep the conversion explicit and narrow.
    debug_assert!(nlimbs >= 0);
    nlimbs as ffi::c_uint
}

/// Rust replacement for C `mpi_fdiv_r`.
///
/// Preserves aliasing (`rem == divisor`), temporary-divisor allocation failure,
/// sign handling, and exact unwind (`mpi_free(temp_divisor)` on all exits).
///
/// # Safety
/// All MPI pointers must satisfy the upstream object and ownership contract.
#[no_mangle]
pub unsafe extern "C" fn mpi_fdiv_r(rem: Mpi, dividend: Mpi, divisor: Mpi) -> ffi::c_int {
unsafe {

    let divisor_sign: ffi::c_int = (*divisor).sign;
    let mut temp_divisor: Mpi = core::ptr::null_mut();
    let mut divisor_arg: Mpi = divisor;
    let mut err: ffi::c_int;

    // We need the original value of the divisor after the remainder has been
    // preliminary calculated.  We have to copy it to temporary space if it's
    // the same variable as REM.
    if rem == divisor {
        temp_divisor = bindings::mpi_copy(divisor);
        if temp_divisor.is_null() {
            return -(bindings::ENOMEM as ffi::c_int);
        }
        divisor_arg = temp_divisor;
    }

    err = mpi_tdiv_r(rem, dividend, divisor_arg);
    if err != 0 {
        // goto free_temp_divisor;
        bindings::mpi_free(temp_divisor);
        return err;
    }

    // C uses raw sign truthiness and XOR:
    // ((divisor_sign?1:0) ^ (dividend->sign?1:0)) && rem->nlimbs
    let divisor_sign_bit: ffi::c_int = if divisor_sign != 0 { 1 } else { 0 };
    let dividend_sign_bit: ffi::c_int = if (*dividend).sign != 0 { 1 } else { 0 };
    if (divisor_sign_bit ^ dividend_sign_bit) != 0 && (*rem).nlimbs != 0 {
        err = bindings::mpi_add(rem, rem, divisor_arg);
    }

    // free_temp_divisor:
    bindings::mpi_free(temp_divisor);
    err

}
}

/// Rust replacement for C `mpi_tdiv_r`.
///
/// # Safety
/// All MPI pointers must satisfy the upstream object and ownership contract.
#[no_mangle]
pub unsafe extern "C" fn mpi_tdiv_r(rem: Mpi, num: Mpi, den: Mpi) -> ffi::c_int {
unsafe {

    mpi_tdiv_qr(core::ptr::null_mut(), rem, num, den)

}
}

/// Rust replacement for C `mpi_tdiv_qr`.
///
/// Preserves aliasing cases, marker allocation order, exact reverse unwind,
/// normalization, sign propagation, zero-length/small-quotient behavior,
/// resize failure returns, and single-limb optimized paths.
///
/// # Safety
/// All MPI pointers must satisfy the upstream object, aliasing, and ownership contract.
#[no_mangle]
pub unsafe extern "C" fn mpi_tdiv_qr(quot: Mpi, rem: Mpi, num: Mpi, den: Mpi) -> ffi::c_int {
unsafe {

    let mut np: *const mpi_limb_t;
    let mut dp: *const mpi_limb_t;
    let qp: mpi_ptr_t;
    let rp: mpi_ptr_t;
    let nsize: mpi_size_t = (*num).nlimbs;
    let dsize: mpi_size_t = (*den).nlimbs;
    let mut qsize: mpi_size_t;
    let mut rsize: mpi_size_t;
    let sign_remainder: ffi::c_int = (*num).sign;
    // C computes this as mpi_size_t XOR of signs; preserve raw XOR.
    let sign_quotient: ffi::c_int = (*num).sign ^ (*den).sign;
    let mut marker: [mpi_ptr_t; 5] = [core::ptr::null_mut(); 5];
    let mut markidx: usize = 0;
    let mut err: ffi::c_int;

    // Ensure space is enough for quotient and remainder.
    // We need space for an extra limb in the remainder, because it's
    // up-shifted (normalized) below.
    rsize = nsize.wrapping_add(1);
    err = bindings::mpi_resize(rem, mpi_size_to_alloc(rsize));
    if err != 0 {
        return err;
    }

    qsize = rsize.wrapping_sub(dsize); // qsize cannot be bigger than this.
    if qsize <= 0 {
        if num != rem {
            (*rem).nlimbs = (*num).nlimbs;
            (*rem).sign = (*num).sign;
            // Signed copy count: nsize is num->nlimbs; mpn_copy rejects <= 0.
            mpn_copy((*rem).d, (*num).d as *const mpi_limb_t, nsize);
        }
        if !quot.is_null() {
            // This needs to follow the assignment to rem, in case the
            // numerator and quotient are the same.
            (*quot).nlimbs = 0;
            (*quot).sign = 0;
        }
        return 0;
    }

    if !quot.is_null() {
        err = bindings::mpi_resize(quot, mpi_size_to_alloc(qsize));
        if err != 0 {
            return err;
        }
    }

    // Read pointers here, when reallocation is finished.
    np = (*num).d as *const mpi_limb_t;
    dp = (*den).d as *const mpi_limb_t;
    rp = (*rem).d;

    // Optimize division by a single-limb divisor.
    if dsize == 1 {
        let rlimb: mpi_limb_t;
        if !quot.is_null() {
            qp = (*quot).d;
            rlimb = mpihelp_divmod_1(qp, np as mpi_ptr_t, nsize, *dp);
            // qsize was nsize (rsize-dsize) and is > 0 here because qsize<=0
            // returned above. Signed index is qsize-1.
            if qsize > 0 && *qp.offset(qsize.wrapping_sub(1) as isize) == 0 {
                qsize = qsize.wrapping_sub(1);
            }
            (*quot).nlimbs = qsize;
            (*quot).sign = sign_quotient;
        } else {
            rlimb = mpihelp_mod_1(np as mpi_ptr_t, nsize, *dp);
        }
        *rp = rlimb;
        rsize = if rlimb != 0 { 1 } else { 0 };
        (*rem).nlimbs = rsize;
        (*rem).sign = sign_remainder;
        return 0;
    }

    err = -(bindings::ENOMEM as ffi::c_int);

    // Labeled block replaces C gotos while preserving the single unwind path.
    'out_free_marker: {
        if !quot.is_null() {
            qp = (*quot).d;
            // Make sure QP and NP point to different objects.  Otherwise the
            // numerator would be gradually overwritten by the quotient limbs.
            if qp == np as mpi_ptr_t {
                // Copy NP object to temporary space.
                let tp = mpi_alloc_limb_space(mpi_size_to_alloc(nsize));
                marker[markidx] = tp;
                markidx += 1;
                np = tp as *const mpi_limb_t;
                if (np as mpi_ptr_t).is_null() {
                    break 'out_free_marker;
                }
                mpn_copy(tp, qp as *const mpi_limb_t, nsize);
            }
        } else {
            // Put quotient at top of remainder.
            // dsize is a signed limb count >= 2 here; add() takes usize but the
            // value is non-negative by control flow.
            qp = rp.add(dsize as usize);
        }

        let normalization_steps: ffi::c_uint =
            count_leading_zeros(*dp.add(dsize.wrapping_sub(1) as usize));

        if normalization_steps != 0 {
            let nlimb: mpi_limb_t;

            // Shift up the denominator setting the most significant bit of
            // the most significant word.  Use temporary storage not to clobber
            // the original contents of the denominator.
            let tp = mpi_alloc_limb_space(mpi_size_to_alloc(dsize));
            marker[markidx] = tp;
            markidx += 1;
            if tp.is_null() {
                break 'out_free_marker;
            }
            mpihelp_lshift(tp, dp as mpi_ptr_t, dsize, normalization_steps);
            dp = tp as *const mpi_limb_t;

            // Shift up the numerator, possibly introducing a new most
            // significant word.  Move the shifted numerator in the remainder
            // meanwhile.
            nlimb = mpihelp_lshift(rp, np as mpi_ptr_t, nsize, normalization_steps);
            if nlimb != 0 {
                *rp.add(nsize as usize) = nlimb;
                rsize = nsize.wrapping_add(1);
            } else {
                rsize = nsize;
            }
        } else {
            // The denominator is already normalized, as required.  Copy it to
            // temporary space if it overlaps with the quotient or remainder.
            if dp == rp as *const mpi_limb_t || (!quot.is_null() && dp == qp as *const mpi_limb_t)
            {
                let tp = mpi_alloc_limb_space(mpi_size_to_alloc(dsize));
                marker[markidx] = tp;
                markidx += 1;
                if tp.is_null() {
                    break 'out_free_marker;
                }
                mpn_copy(tp, dp, dsize);
                dp = tp as *const mpi_limb_t;
            }

            // Move the numerator to the remainder.
            if rp != np as mpi_ptr_t {
                mpn_copy(rp, np, nsize);
            }

            rsize = nsize;
        }

        let q_limb: mpi_limb_t =
            mpihelp_divrem(qp, 0 as mpi_size_t, rp, rsize, dp as mpi_ptr_t, dsize);

        if !quot.is_null() {
            qsize = rsize.wrapping_sub(dsize);
            if q_limb != 0 {
                *qp.add(qsize as usize) = q_limb;
                qsize = qsize.wrapping_add(1);
            }

            (*quot).nlimbs = qsize;
            (*quot).sign = sign_quotient;
        }

        rsize = dsize;
        mpn_normalize(rp as *const mpi_limb_t, &mut rsize);

        if normalization_steps != 0 && rsize != 0 {
            mpihelp_rshift(rp, rp, rsize, normalization_steps);
            // C: rsize -= rp[rsize - 1] == 0?1:0;
            if *rp.add(rsize.wrapping_sub(1) as usize) == 0 {
                rsize = rsize.wrapping_sub(1);
            }
        }

        (*rem).nlimbs = rsize;
        (*rem).sign = sign_remainder;

        err = 0;
    }

    // out_free_marker:
    while markidx > 0 {
        markidx -= 1;
        mpi_free_limb_space(marker[markidx]);
    }

    err

}
}

#[kunit_tests(rust_mpi_div)]
mod tests {
    use super::*;

    /// Builds a real MPI with one allocated limb for deterministic tests.
    /// The test owns the returned MPI and must free it with `mpi_free`.
    unsafe fn make_small_mpi(value: mpi_limb_t, sign: ffi::c_int) -> Mpi {
unsafe {

        let a: Mpi = bindings::mpi_alloc(1);
        assert!(!a.is_null());
        if value == 0 {
            (*a).nlimbs = 0;
            (*a).sign = 0;
            // Keep allocated limb storage as provided by mpi_alloc.
            *(*a).d = 0;
        } else {
            *(*a).d = value;
            (*a).nlimbs = 1;
            (*a).sign = sign;
        }
        a
    
}
}

    /// Builds a zero MPI with room for `alloc` limbs.
    unsafe fn make_empty_mpi(alloc: ffi::c_uint) -> Mpi {
unsafe {

        let a: Mpi = bindings::mpi_alloc(alloc);
        assert!(!a.is_null());
        (*a).nlimbs = 0;
        (*a).sign = 0;
        a
    
}
}

    #[test]
    fn test_tdiv_qr_single_limb_basic() {
        // 100 / 7 = 14 remainder 2.
        unsafe {
            let num = make_small_mpi(100, 0);
            let den = make_small_mpi(7, 0);
            let quot = make_empty_mpi(1);
            let rem = make_empty_mpi(1);

            let rc = mpi_tdiv_qr(quot, rem, num, den);
            assert_eq!(rc, 0);
            assert_eq!((*quot).nlimbs, 1);
            assert_eq!(*(*quot).d, 14 as mpi_limb_t);
            assert_eq!((*quot).sign, 0);
            assert_eq!((*rem).nlimbs, 1);
            assert_eq!(*(*rem).d, 2 as mpi_limb_t);
            assert_eq!((*rem).sign, 0);

            bindings::mpi_free(num);
            bindings::mpi_free(den);
            bindings::mpi_free(quot);
            bindings::mpi_free(rem);
        }
    }

    #[test]
    fn test_tdiv_qr_qsize_le_zero() {
        // numerator < denominator: quotient 0, remainder = numerator.
        unsafe {
            let num = make_small_mpi(5, 0);
            let den = make_small_mpi(7, 0);
            let quot = make_empty_mpi(1);
            let rem = make_empty_mpi(1);

            let rc = mpi_tdiv_qr(quot, rem, num, den);
            assert_eq!(rc, 0);
            assert_eq!((*quot).nlimbs, 0);
            assert_eq!((*quot).sign, 0);
            assert_eq!((*rem).nlimbs, 1);
            assert_eq!(*(*rem).d, 5 as mpi_limb_t);
            assert_eq!((*rem).sign, 0);

            bindings::mpi_free(num);
            bindings::mpi_free(den);
            bindings::mpi_free(quot);
            bindings::mpi_free(rem);
        }
    }

    #[test]
    fn test_tdiv_qr_zero_numerator() {
        // 0 / 7 = 0 remainder 0.
        unsafe {
            let num = make_small_mpi(0, 0);
            let den = make_small_mpi(7, 0);
            let quot = make_empty_mpi(1);
            let rem = make_empty_mpi(1);

            let rc = mpi_tdiv_qr(quot, rem, num, den);
            assert_eq!(rc, 0);
            assert_eq!((*quot).nlimbs, 0);
            assert_eq!((*quot).sign, 0);
            assert_eq!((*rem).nlimbs, 0);
            // sign_remainder follows num->sign (0).
            assert_eq!((*rem).sign, 0);

            bindings::mpi_free(num);
            bindings::mpi_free(den);
            bindings::mpi_free(quot);
            bindings::mpi_free(rem);
        }
    }

    #[test]
    fn test_tdiv_r_alias_num_rem() {
        // num == rem alias: remainder must still be correct.
        unsafe {
            let num = make_small_mpi(100, 0);
            let den = make_small_mpi(9, 0);

            let rc = mpi_tdiv_r(num, num, den);
            assert_eq!(rc, 0);
            assert_eq!((*num).nlimbs, 1);
            assert_eq!(*(*num).d, 1 as mpi_limb_t); // 100 % 9 == 1
            assert_eq!((*num).sign, 0);

            bindings::mpi_free(num);
            bindings::mpi_free(den);
        }
    }

    #[test]
    fn test_fdiv_r_alias_rem_divisor_negative() {
        // C mpi_fdiv_r copies divisor when rem == divisor.
        // dividend = -10, divisor = 3 => tdiv remainder is -1, then adjusted to 2.
        unsafe {
            let rem = make_small_mpi(3, 0); // also divisor
            let dividend = make_small_mpi(10, 1);

            let rc = mpi_fdiv_r(rem, dividend, rem);
            assert_eq!(rc, 0);
            assert_eq!((*rem).nlimbs, 1);
            assert_eq!(*(*rem).d, 2 as mpi_limb_t);
            // remainder sign follows tdiv_r result/sign propagation path.
            // After adjustment mpi_add makes it positive (same sign as divisor path result).
            assert_eq!((*rem).sign, 0);

            bindings::mpi_free(rem);
            bindings::mpi_free(dividend);
        }
    }

    #[test]
    fn test_tdiv_qr_sign_quotient_xor() {
        // (-13) / 3 = -4 rem -1 in truncating division.
        unsafe {
            let num = make_small_mpi(13, 1);
            let den = make_small_mpi(3, 0);
            let quot = make_empty_mpi(1);
            let rem = make_empty_mpi(1);

            let rc = mpi_tdiv_qr(quot, rem, num, den);
            assert_eq!(rc, 0);
            assert_eq!((*quot).nlimbs, 1);
            assert_eq!(*(*quot).d, 4 as mpi_limb_t);
            assert_eq!((*quot).sign, 1); // num.sign ^ den.sign
            assert_eq!((*rem).nlimbs, 1);
            assert_eq!(*(*rem).d, 1 as mpi_limb_t);
            assert_eq!((*rem).sign, 1); // sign_remainder = num.sign

            bindings::mpi_free(num);
            bindings::mpi_free(den);
            bindings::mpi_free(quot);
            bindings::mpi_free(rem);
        }
    }

    unsafe fn make_mpi(limbs: &[mpi_limb_t], sign: ffi::c_int) -> Mpi {
        let mut len = limbs.len();
        while len > 0 && limbs[len - 1] == 0 {
            len -= 1;
        }
        let a: Mpi = unsafe { bindings::mpi_alloc(core::cmp::max(1, len) as ffi::c_uint) };
        assert!(!a.is_null());
        unsafe {
            for i in 0..len {
                *(*a).d.add(i) = limbs[i];
            }
            (*a).nlimbs = len as mpi_size_t;
            (*a).sign = sign;
        }
        a
    }

    fn oracle_shl1(a: &mut [mpi_limb_t; 32]) {
        let width = mpi_limb_t::BITS;
        let mut carry = 0 as mpi_limb_t;
        for x in a.iter_mut() {
            let next = *x >> (width - 1);
            *x = (*x << 1) | carry;
            carry = next;
        }
    }

    fn oracle_cmp(a: &[mpi_limb_t; 32], b: &[mpi_limb_t; 32]) -> core::cmp::Ordering {
        for i in (0..32).rev() {
            if a[i] != b[i] {
                return a[i].cmp(&b[i]);
            }
        }
        core::cmp::Ordering::Equal
    }

    fn oracle_sub(a: &mut [mpi_limb_t; 32], b: &[mpi_limb_t; 32]) {
        let mut borrow = false;
        for i in 0..32 {
            let (x, b1) = a[i].overflowing_sub(b[i]);
            let (y, b2) = x.overflowing_sub(if borrow { 1 } else { 0 });
            a[i] = y;
            borrow = b1 || b2;
        }
    }

    fn oracle_bit(limbs: &[mpi_limb_t], bit: usize) -> mpi_limb_t {
        let width = mpi_limb_t::BITS as usize;
        (limbs[bit / width] >> (bit % width)) & 1
    }

    fn oracle_divide(num: &[mpi_limb_t], den: &[mpi_limb_t]) -> ([mpi_limb_t; 32], [mpi_limb_t; 32]) {
        let mut quot = [0 as mpi_limb_t; 32];
        let mut rem = [0 as mpi_limb_t; 32];
        let mut divisor = [0 as mpi_limb_t; 32];
        divisor[..den.len()].copy_from_slice(den);
        let width = mpi_limb_t::BITS as usize;
        for bitpos in (0..num.len() * width).rev() {
            oracle_shl1(&mut rem);
            rem[0] |= oracle_bit(num, bitpos);
            if oracle_cmp(&rem, &divisor) != core::cmp::Ordering::Less {
                oracle_sub(&mut rem, &divisor);
                quot[bitpos / width] |= (1 as mpi_limb_t) << (bitpos % width);
            }
        }
        (quot, rem)
    }

    fn oracle_pattern(index: usize, seed: mpi_limb_t) -> mpi_limb_t {
        let mut x = seed.wrapping_add(index as mpi_limb_t).wrapping_add(1);
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        if index % 7 == 0 {
            !0 as mpi_limb_t
        } else if index % 5 == 0 {
            (1 as mpi_limb_t) << (mpi_limb_t::BITS - 1)
        } else {
            x | 1
        }
    }

    fn normalized_len(limbs: &[mpi_limb_t; 32]) -> usize {
        let mut len = 32;
        while len > 0 && limbs[len - 1] == 0 {
            len -= 1;
        }
        len
    }

    unsafe fn check_mpi_value(a: Mpi, oracle: &[mpi_limb_t; 32], sign: ffi::c_int) {
        let len = normalized_len(oracle);
        unsafe {
            assert_eq!((*a).nlimbs as usize, len);
            assert_eq!((*a).sign, sign);
            for i in 0..len {
                assert_eq!(*(*a).d.add(i), oracle[i]);
            }
        }
    }

    fn fill_multi_precision(num: &mut [mpi_limb_t; 8], nlen: usize, den: &mut [mpi_limb_t; 4], dlen: usize) {
        for i in 0..nlen {
            num[i] = oracle_pattern(i, 0x1234_5678 as mpi_limb_t);
        }
        for i in 0..dlen {
            den[i] = oracle_pattern(i, 0x1357_9bdf as mpi_limb_t);
        }
        num[nlen - 1] |= (1 as mpi_limb_t) << (mpi_limb_t::BITS - 1);
        let high_bit = (1 as mpi_limb_t) << (mpi_limb_t::BITS - 1);
        den[dlen - 1] = (den[dlen - 1] & high_bit.wrapping_sub(1)) | 1;
    }

    #[test]
    fn test_tdiv_qr_multi_limb_differential() {
        let nlen = 7usize;
        let dlen = 3usize;
        let mut numv = [0 as mpi_limb_t; 8];
        let mut denv = [0 as mpi_limb_t; 4];
        fill_multi_precision(&mut numv, nlen, &mut denv, dlen);
        let (oracle_q, oracle_r) = oracle_divide(&numv[..nlen], &denv[..dlen]);
        unsafe {
            let num = make_mpi(&numv[..nlen], 0);
            let den = make_mpi(&denv[..dlen], 0);
            let quot = make_empty_mpi(1);
            let rem = make_empty_mpi(1);
            let rc = mpi_tdiv_qr(quot, rem, num, den);
            assert_eq!(rc, 0);
            check_mpi_value(quot, &oracle_q, 0);
            check_mpi_value(rem, &oracle_r, 0);
            bindings::mpi_free(num);
            bindings::mpi_free(den);
            bindings::mpi_free(quot);
            bindings::mpi_free(rem);
        }
    }

    #[test]
    fn test_tdiv_r_multi_limb_null_quot() {
        let nlen = 6usize;
        let dlen = 3usize;
        let mut numv = [0 as mpi_limb_t; 8];
        let mut denv = [0 as mpi_limb_t; 4];
        fill_multi_precision(&mut numv, nlen, &mut denv, dlen);
        let (_oracle_q, oracle_r) = oracle_divide(&numv[..nlen], &denv[..dlen]);
        unsafe {
            let num = make_mpi(&numv[..nlen], 0);
            let den = make_mpi(&denv[..dlen], 0);
            let rem = make_empty_mpi(1);
            let rc = mpi_tdiv_r(rem, num, den);
            assert_eq!(rc, 0);
            check_mpi_value(rem, &oracle_r, 0);
            bindings::mpi_free(num);
            bindings::mpi_free(den);
            bindings::mpi_free(rem);
        }
    }

    #[test]
    fn test_tdiv_qr_alias_num_and_quot() {
        let nlen = 6usize;
        let dlen = 2usize;
        let mut numv = [0 as mpi_limb_t; 8];
        let mut denv = [0 as mpi_limb_t; 4];
        fill_multi_precision(&mut numv, nlen, &mut denv, dlen);
        let (oracle_q, oracle_r) = oracle_divide(&numv[..nlen], &denv[..dlen]);
        unsafe {
            let numquot = make_mpi(&numv[..nlen], 0);
            let den = make_mpi(&denv[..dlen], 0);
            let rem = make_empty_mpi(1);
            let rc = mpi_tdiv_qr(numquot, rem, numquot, den);
            assert_eq!(rc, 0);
            check_mpi_value(numquot, &oracle_q, 0);
            check_mpi_value(rem, &oracle_r, 0);
            bindings::mpi_free(numquot);
            bindings::mpi_free(den);
            bindings::mpi_free(rem);
        }
    }

    #[test]
    fn test_tdiv_qr_alias_den_and_rem() {
        let nlen = 5usize;
        let dlen = 3usize;
        let mut numv = [0 as mpi_limb_t; 8];
        let mut denv = [0 as mpi_limb_t; 4];
        fill_multi_precision(&mut numv, nlen, &mut denv, dlen);
        let (oracle_q, oracle_r) = oracle_divide(&numv[..nlen], &denv[..dlen]);
        unsafe {
            let num = make_mpi(&numv[..nlen], 0);
            let denrem = make_mpi(&denv[..dlen], 0);
            let quot = make_empty_mpi(1);
            let rc = mpi_tdiv_qr(quot, denrem, num, denrem);
            assert_eq!(rc, 0);
            check_mpi_value(quot, &oracle_q, 0);
            check_mpi_value(denrem, &oracle_r, 0);
            bindings::mpi_free(num);
            bindings::mpi_free(denrem);
            bindings::mpi_free(quot);
        }
    }

    #[test]
    fn test_tdiv_qr_alias_den_and_quot() {
        let nlen = 5usize;
        let dlen = 2usize;
        let mut numv = [0 as mpi_limb_t; 8];
        let mut denv = [0 as mpi_limb_t; 4];
        fill_multi_precision(&mut numv, nlen, &mut denv, dlen);
        let (oracle_q, oracle_r) = oracle_divide(&numv[..nlen], &denv[..dlen]);
        unsafe {
            let num = make_mpi(&numv[..nlen], 0);
            let denquot = make_mpi(&denv[..dlen], 0);
            let rem = make_empty_mpi(1);
            let rc = mpi_tdiv_qr(denquot, rem, num, denquot);
            assert_eq!(rc, 0);
            check_mpi_value(denquot, &oracle_q, 0);
            check_mpi_value(rem, &oracle_r, 0);
            bindings::mpi_free(num);
            bindings::mpi_free(denquot);
            bindings::mpi_free(rem);
        }
    }
}
