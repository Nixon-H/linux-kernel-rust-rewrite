// SPDX-License-Identifier: GPL-2.0-or-later
//! Rust migration of `lib/crypto/mpi/mpih-div.c` (Linux 7.3.7).
//!
//! Source-level replacement for the MPI division helpers. This file preserves
//! the upstream algorithm, signed loop bounds, pointer movement, and wrapping
//! unsigned arithmetic.

use kernel::ffi;
use kernel::prelude::*;

type MpiLimb = ffi::c_ulong;
type MpiSize = ffi::c_int;
type MpiPtr = *mut MpiLimb;

const BITS_PER_MPI_LIMB: u32 = (core::mem::size_of::<MpiLimb>() * 8) as u32;
const UMUL_TIME: i32 = 1;
const UDIV_TIME: i32 = UMUL_TIME;

include!("longlong_rust.rs");

unsafe extern "C" {
    fn mpihelp_cmp(op1_ptr: MpiPtr, op2_ptr: MpiPtr, size: MpiSize) -> ffi::c_int;
    fn mpihelp_add_n(res_ptr: MpiPtr, s1_ptr: MpiPtr, s2_ptr: MpiPtr, size: MpiSize) -> MpiLimb;
    fn mpihelp_sub_n(res_ptr: MpiPtr, s1_ptr: MpiPtr, s2_ptr: MpiPtr, size: MpiSize) -> MpiLimb;
    fn mpihelp_submul_1(res_ptr: MpiPtr, s1_ptr: MpiPtr, s1_size: MpiSize, s2_limb: MpiLimb) -> MpiLimb;
}

#[inline(always)]
unsafe fn ptr_read(ptr: MpiPtr, idx: MpiSize) -> MpiLimb {
    // SAFETY: caller guarantees idx is within the valid object for this access.
    unsafe { *ptr.offset(idx as isize) }
}

#[inline(always)]
unsafe fn ptr_write(ptr: MpiPtr, idx: MpiSize, val: MpiLimb) {
    // SAFETY: caller guarantees idx is within the valid object for this access.
    unsafe { *ptr.offset(idx as isize) = val; }
}

#[inline(always)]
unsafe fn ptr_add(ptr: MpiPtr, count: MpiSize) -> MpiPtr {
    // SAFETY: caller guarantees the resulting pointer is within or one past the
    // same allocation, matching the original C pointer arithmetic.
    unsafe { ptr.offset(count as isize) }
}

#[inline(always)]
unsafe fn mpn_copy_decr(dst: MpiPtr, src: MpiPtr, n: MpiSize) {
    // C MPN_COPY_DECR: copy limbs from high to low index for overlap safety.
    let mut i: MpiSize = n.wrapping_sub(1);
    while i >= 0 {
        // SAFETY: caller provides valid overlapping/non-overlapping ranges.
        let v = unsafe { ptr_read(src, i) };
        unsafe { ptr_write(dst, i, v) };
        i = i.wrapping_sub(1);
    }
}

/// Divide a limb array by one divisor limb and return only the remainder.
///
/// # Safety
/// The dividend pointer and length must describe a valid limb array.
#[no_mangle]
pub unsafe extern "C" fn mpihelp_mod_1(
    dividend_ptr: MpiPtr,
    dividend_size: MpiSize,
    mut divisor_limb: MpiLimb,
) -> MpiLimb {
    // Botch: Should this be handled at all? Rely on callers?
    if dividend_size == 0 {
        return 0;
    }

    // If multiplication is much faster than division, and the dividend is
    // large, pre-invert the divisor, and use only multiplications in the inner
    // loop.
    if UDIV_TIME > (2 * UMUL_TIME + 6)
        && ((UDIV_TIME - (2 * UMUL_TIME + 6)) as MpiSize).wrapping_mul(dividend_size) > (UDIV_TIME as MpiSize)
    {
        let normalization_steps: i32 = count_leading_zeros(divisor_limb) as i32;
        if normalization_steps != 0 {
            let divisor_limb_inverted: MpiLimb;
            divisor_limb = divisor_limb.wrapping_shl(normalization_steps as u32);

            // Compute (2**2N - 2**N * DIVISOR_LIMB) / DIVISOR_LIMB.
            // Special case for DIVISOR_LIMB == 100...000.
            if divisor_limb.wrapping_shl(1) == 0 {
                divisor_limb_inverted = !0 as MpiLimb;
            } else {
                let (q, _r) = udiv_qrnnd(divisor_limb.wrapping_neg(), 0 as MpiLimb, divisor_limb);
                divisor_limb_inverted = q;
            }

            let mut n1: MpiLimb = unsafe { ptr_read(dividend_ptr, dividend_size.wrapping_sub(1)) };
            let mut r: MpiLimb =
                n1.wrapping_shr(BITS_PER_MPI_LIMB - (normalization_steps as u32));

            // Possible optimization omitted, as in upstream.
            let mut i: MpiSize = dividend_size.wrapping_sub(2);
            while i >= 0 {
                let n0: MpiLimb = unsafe { ptr_read(dividend_ptr, i) };
                let (_q, rem) = udiv_qrnnd_preinv(
                    r,
                    n1.wrapping_shl(normalization_steps as u32)
                        | n0.wrapping_shr(BITS_PER_MPI_LIMB - (normalization_steps as u32)),
                    divisor_limb,
                    divisor_limb_inverted,
                );
                r = rem;
                n1 = n0;
                i = i.wrapping_sub(1);
            }
            let (_q, rem) = udiv_qrnnd_preinv(
                r,
                n1.wrapping_shl(normalization_steps as u32),
                divisor_limb,
                divisor_limb_inverted,
            );
            r = rem;
            return r.wrapping_shr(normalization_steps as u32);
        } else {
            let divisor_limb_inverted: MpiLimb;

            // Compute (2**2N - 2**N * DIVISOR_LIMB) / DIVISOR_LIMB.
            // Special case for DIVISOR_LIMB == 100...000.
            if divisor_limb.wrapping_shl(1) == 0 {
                divisor_limb_inverted = !0 as MpiLimb;
            } else {
                let (q, _r) = udiv_qrnnd(divisor_limb.wrapping_neg(), 0 as MpiLimb, divisor_limb);
                divisor_limb_inverted = q;
            }

            let mut i: MpiSize = dividend_size.wrapping_sub(1);
            let mut r: MpiLimb = unsafe { ptr_read(dividend_ptr, i) };

            if r >= divisor_limb {
                r = 0;
            } else {
                i = i.wrapping_sub(1);
            }

            while i >= 0 {
                let n0: MpiLimb = unsafe { ptr_read(dividend_ptr, i) };
                let (_q, rem) = udiv_qrnnd_preinv(r, n0, divisor_limb, divisor_limb_inverted);
                r = rem;
                i = i.wrapping_sub(1);
            }
            return r;
        }
    } else {
        if UDIV_NEEDS_NORMALIZATION {
            let normalization_steps: i32 = count_leading_zeros(divisor_limb) as i32;
            if normalization_steps != 0 {
                divisor_limb = divisor_limb.wrapping_shl(normalization_steps as u32);

                let mut n1: MpiLimb = unsafe { ptr_read(dividend_ptr, dividend_size.wrapping_sub(1)) };
                let mut r: MpiLimb =
                    n1.wrapping_shr(BITS_PER_MPI_LIMB - (normalization_steps as u32));

                // Possible optimization omitted, as in upstream.
                let mut i: MpiSize = dividend_size.wrapping_sub(2);
                while i >= 0 {
                    let n0: MpiLimb = unsafe { ptr_read(dividend_ptr, i) };
                    let (_q, rem) = udiv_qrnnd(
                        r,
                        n1.wrapping_shl(normalization_steps as u32)
                            | n0.wrapping_shr(BITS_PER_MPI_LIMB - (normalization_steps as u32)),
                        divisor_limb,
                    );
                    r = rem;
                    n1 = n0;
                    i = i.wrapping_sub(1);
                }
                let (_q, rem) = udiv_qrnnd(
                    r,
                    n1.wrapping_shl(normalization_steps as u32),
                    divisor_limb,
                );
                r = rem;
                return r.wrapping_shr(normalization_steps as u32);
            }
        }

        // No normalization needed, either because udiv_qrnnd doesn't require it,
        // or because DIVISOR_LIMB is already normalized.
        let mut i: MpiSize = dividend_size.wrapping_sub(1);
        let mut r: MpiLimb = unsafe { ptr_read(dividend_ptr, i) };

        if r >= divisor_limb {
            r = 0;
        } else {
            i = i.wrapping_sub(1);
        }

        while i >= 0 {
            let n0: MpiLimb = unsafe { ptr_read(dividend_ptr, i) };
            let (_q, rem) = udiv_qrnnd(r, n0, divisor_limb);
            r = rem;
            i = i.wrapping_sub(1);
        }
        return r;
    }
}

/// Divide a limb array by a multi-limb divisor, writing quotient limbs and
/// reducing the numerator in place.
///
/// # Safety
/// All limb pointers and sizes must satisfy the upstream MPI overlap and
/// validity requirements.
#[no_mangle]
pub unsafe extern "C" fn mpihelp_divrem(
    qp: MpiPtr,
    qextra_limbs: MpiSize,
    np: MpiPtr,
    nsize: MpiSize,
    dp: MpiPtr,
    dsize: MpiSize,
) -> MpiLimb {
    let mut most_significant_q_limb: MpiLimb = 0;

    match dsize {
        0 => {
            // Upstream: `return 1 / dsize;` (intentional divide-by-zero trap).
            // Rust integer division by zero panics in all builds; a raw CPU trap
            // is not portable from Rust. This preserves the prohibited-domain
            // non-continuation behavior by forcing a zero-denominator division.
            let zero: MpiLimb =
                unsafe { core::ptr::read_volatile(&(0 as MpiLimb) as *const MpiLimb) };
            return (1 as MpiLimb) / zero;
        }
        1 => {
            let mut n1: MpiLimb;
            let d: MpiLimb = unsafe { ptr_read(dp, 0) };

            n1 = unsafe { ptr_read(np, nsize.wrapping_sub(1)) };

            if n1 >= d {
                n1 = n1.wrapping_sub(d);
                most_significant_q_limb = 1;
            }

            let mut i: MpiSize = nsize.wrapping_sub(2);
            while i >= 0 {
                let (q, rem) = udiv_qrnnd(n1, unsafe { ptr_read(np, i) }, d);
                unsafe { ptr_write(qp, qextra_limbs.wrapping_add(i), q) };
                n1 = rem;
                i = i.wrapping_sub(1);
            }

            let mut i: MpiSize = qextra_limbs.wrapping_sub(1);
            while i >= 0 {
                let (q, rem) = udiv_qrnnd(n1, 0 as MpiLimb, d);
                unsafe { ptr_write(qp, i, q) };
                n1 = rem;
                i = i.wrapping_sub(1);
            }

            unsafe { ptr_write(np, 0, n1) };
        }
        2 => {
            let mut np2: MpiPtr = unsafe { ptr_add(np, nsize.wrapping_sub(2)) };
            let d1: MpiLimb = unsafe { ptr_read(dp, 1) };
            let d0: MpiLimb = unsafe { ptr_read(dp, 0) };
            let mut n1: MpiLimb = unsafe { ptr_read(np2, 1) };
            let mut n0: MpiLimb = unsafe { ptr_read(np2, 0) };

            if n1 >= d1 && (n1 > d1 || n0 >= d0) {
                let (nn1, nn0) = sub_ddmmss(n1, n0, d1, d0);
                n1 = nn1;
                n0 = nn0;
                most_significant_q_limb = 1;
            }

            let mut i: MpiSize = qextra_limbs.wrapping_add(nsize).wrapping_sub(2).wrapping_sub(1);
            while i >= 0 {
                let mut q: MpiLimb;
                let mut r: MpiLimb;

                if i >= qextra_limbs {
                    np2 = unsafe { ptr_add(np2, -1) };
                } else {
                    unsafe { ptr_write(np2, 0, 0 as MpiLimb) };
                }

                if n1 == d1 {
                    // Q should be either 111..111 or 111..110. Need special
                    // treatment of this rare case as normal division would give
                    // overflow.
                    q = !0 as MpiLimb;

                    r = n0.wrapping_add(d1);
                    if r < d1 {
                        // Carry in the addition.
                        let (nn1, nn0) = add_ssaaaa(
                            r.wrapping_sub(d0),
                            unsafe { ptr_read(np2, 0) },
                            0 as MpiLimb,
                            d0,
                        );
                        n1 = nn1;
                        n0 = nn0;
                        unsafe { ptr_write(qp, i, q) };
                        i = i.wrapping_sub(1);
                        continue;
                    }
                    n1 = d0.wrapping_sub(if d0 != 0 { 1 } else { 0 });
                    n0 = d0.wrapping_neg();
                } else {
                    let (qq, rr) = udiv_qrnnd(n1, n0, d1);
                    q = qq;
                    r = rr;
                    let (pp1, pp0) = umul_ppmm(d0, q);
                    n1 = pp1;
                    n0 = pp0;
                }

                let n2: MpiLimb = unsafe { ptr_read(np2, 0) };
                loop {
                    if n1 > r || (n1 == r && n0 > n2) {
                        // The estimated Q was too large.
                        q = q.wrapping_sub(1);
                        let (nn1, nn0) = sub_ddmmss(n1, n0, 0 as MpiLimb, d0);
                        n1 = nn1;
                        n0 = nn0;
                        r = r.wrapping_add(d1);
                        if r >= d1 {
                            // If not carry, test Q again.
                            continue;
                        }
                    }
                    break;
                }

                unsafe { ptr_write(qp, i, q) };
                let (nn1, nn0) = sub_ddmmss(r, n2, n1, n0);
                n1 = nn1;
                n0 = nn0;
                i = i.wrapping_sub(1);
            }
            unsafe { ptr_write(np2, 1, n1) };
            unsafe { ptr_write(np2, 0, n0) };
        }
        _ => {
            let mut np2: MpiPtr = unsafe { ptr_add(np, nsize.wrapping_sub(dsize)) };
            let dx: MpiLimb = unsafe { ptr_read(dp, dsize.wrapping_sub(1)) };
            let d1: MpiLimb = unsafe { ptr_read(dp, dsize.wrapping_sub(2)) };
            let mut n0: MpiLimb = unsafe { ptr_read(np2, dsize.wrapping_sub(1)) };

            if n0 >= dx {
                if n0 > dx || unsafe { mpihelp_cmp(np2, dp, dsize.wrapping_sub(1)) } >= 0 {
                    unsafe {
                        mpihelp_sub_n(np2, np2, dp, dsize);
                    }
                    n0 = unsafe { ptr_read(np2, dsize.wrapping_sub(1)) };
                    most_significant_q_limb = 1;
                }
            }

            let mut i: MpiSize = qextra_limbs.wrapping_add(nsize).wrapping_sub(dsize).wrapping_sub(1);
            while i >= 0 {
                let mut q: MpiLimb;
                let n2: MpiLimb;

                if i >= qextra_limbs {
                    np2 = unsafe { ptr_add(np2, -1) };
                    n2 = unsafe { ptr_read(np2, dsize) };
                } else {
                    n2 = unsafe { ptr_read(np2, dsize.wrapping_sub(1)) };
                    unsafe {
                        mpn_copy_decr(ptr_add(np2, 1), np2, dsize.wrapping_sub(1));
                    }
                    unsafe { ptr_write(np2, 0, 0 as MpiLimb) };
                }

                if n0 == dx {
                    // This might over-estimate q, but it's probably not worth
                    // the extra code here to find out.
                    q = !0 as MpiLimb;
                } else {
                    let mut r: MpiLimb;
                    let mut n1_l: MpiLimb;
                    let mut n0_l: MpiLimb;
                    let (qq, rr) = udiv_qrnnd(n0, unsafe { ptr_read(np2, dsize.wrapping_sub(1)) }, dx);
                    q = qq;
                    r = rr;
                    let (pp1, pp0) = umul_ppmm(d1, q);
                    n1_l = pp1;
                    n0_l = pp0;

                    while n1_l > r || (n1_l == r && n0_l > unsafe { ptr_read(np2, dsize.wrapping_sub(2)) }) {
                        q = q.wrapping_sub(1);
                        r = r.wrapping_add(dx);
                        if r < dx {
                            // I.e. "carry in previous addition?"
                            break;
                        }
                        n1_l = n1_l.wrapping_sub(if n0_l < d1 { 1 } else { 0 });
                        n0_l = n0_l.wrapping_sub(d1);
                    }
                }

                // Possible optimization omitted, as in upstream.
                let cy_limb: MpiLimb = unsafe { mpihelp_submul_1(np2, dp, dsize, q) };

                if n2 != cy_limb {
                    unsafe {
                        mpihelp_add_n(np2, np2, dp, dsize);
                    }
                    q = q.wrapping_sub(1);
                }

                unsafe { ptr_write(qp, i, q) };
                n0 = unsafe { ptr_read(np2, dsize.wrapping_sub(1)) };
                i = i.wrapping_sub(1);
            }
        }
    }

    most_significant_q_limb
}

/// Divide a limb array by one divisor limb, writing the quotient and
/// returning the remainder.
///
/// # Safety
/// Both limb arrays must be valid for their advertised lengths.
#[no_mangle]
pub unsafe extern "C" fn mpihelp_divmod_1(
    quot_ptr: MpiPtr,
    dividend_ptr: MpiPtr,
    dividend_size: MpiSize,
    mut divisor_limb: MpiLimb,
) -> MpiLimb {
    if dividend_size == 0 {
        return 0;
    }

    // If multiplication is much faster than division, and the dividend is
    // large, pre-invert the divisor, and use only multiplications in the inner
    // loop.
    if UDIV_TIME > (2 * UMUL_TIME + 6)
        && ((UDIV_TIME - (2 * UMUL_TIME + 6)) as MpiSize).wrapping_mul(dividend_size) > (UDIV_TIME as MpiSize)
    {
        let normalization_steps: i32 = count_leading_zeros(divisor_limb) as i32;
        if normalization_steps != 0 {
            let divisor_limb_inverted: MpiLimb;
            divisor_limb = divisor_limb.wrapping_shl(normalization_steps as u32);

            // Compute (2**2N - 2**N * DIVISOR_LIMB) / DIVISOR_LIMB.
            // Special case for DIVISOR_LIMB == 100...000.
            if divisor_limb.wrapping_shl(1) == 0 {
                divisor_limb_inverted = !0 as MpiLimb;
            } else {
                let (q, _r) = udiv_qrnnd(divisor_limb.wrapping_neg(), 0 as MpiLimb, divisor_limb);
                divisor_limb_inverted = q;
            }

            let mut n1: MpiLimb = unsafe { ptr_read(dividend_ptr, dividend_size.wrapping_sub(1)) };
            let mut r: MpiLimb =
                n1.wrapping_shr(BITS_PER_MPI_LIMB - (normalization_steps as u32));

            // Possible optimization omitted, as in upstream.
            let mut i: MpiSize = dividend_size.wrapping_sub(2);
            while i >= 0 {
                let n0: MpiLimb = unsafe { ptr_read(dividend_ptr, i) };
                let (q, rem) = udiv_qrnnd_preinv(
                    r,
                    n1.wrapping_shl(normalization_steps as u32)
                        | n0.wrapping_shr(BITS_PER_MPI_LIMB - (normalization_steps as u32)),
                    divisor_limb,
                    divisor_limb_inverted,
                );
                unsafe { ptr_write(quot_ptr, i.wrapping_add(1), q) };
                r = rem;
                n1 = n0;
                i = i.wrapping_sub(1);
            }
            let (q, rem) = udiv_qrnnd_preinv(
                r,
                n1.wrapping_shl(normalization_steps as u32),
                divisor_limb,
                divisor_limb_inverted,
            );
            unsafe { ptr_write(quot_ptr, 0, q) };
            r = rem;
            return r.wrapping_shr(normalization_steps as u32);
        } else {
            let divisor_limb_inverted: MpiLimb;

            // Compute (2**2N - 2**N * DIVISOR_LIMB) / DIVISOR_LIMB.
            // Special case for DIVISOR_LIMB == 100...000.
            if divisor_limb.wrapping_shl(1) == 0 {
                divisor_limb_inverted = !0 as MpiLimb;
            } else {
                let (q, _r) = udiv_qrnnd(divisor_limb.wrapping_neg(), 0 as MpiLimb, divisor_limb);
                divisor_limb_inverted = q;
            }

            let mut i: MpiSize = dividend_size.wrapping_sub(1);
            let mut r: MpiLimb = unsafe { ptr_read(dividend_ptr, i) };

            if r >= divisor_limb {
                r = 0;
            } else {
                unsafe { ptr_write(quot_ptr, i, 0 as MpiLimb) };
                i = i.wrapping_sub(1);
            }

            while i >= 0 {
                let n0: MpiLimb = unsafe { ptr_read(dividend_ptr, i) };
                let (q, rem) = udiv_qrnnd_preinv(r, n0, divisor_limb, divisor_limb_inverted);
                unsafe { ptr_write(quot_ptr, i, q) };
                r = rem;
                i = i.wrapping_sub(1);
            }
            return r;
        }
    } else {
        if UDIV_NEEDS_NORMALIZATION {
            let normalization_steps: i32 = count_leading_zeros(divisor_limb) as i32;
            if normalization_steps != 0 {
                divisor_limb = divisor_limb.wrapping_shl(normalization_steps as u32);

                let mut n1: MpiLimb = unsafe { ptr_read(dividend_ptr, dividend_size.wrapping_sub(1)) };
                let mut r: MpiLimb =
                    n1.wrapping_shr(BITS_PER_MPI_LIMB - (normalization_steps as u32));

                // Possible optimization omitted, as in upstream.
                let mut i: MpiSize = dividend_size.wrapping_sub(2);
                while i >= 0 {
                    let n0: MpiLimb = unsafe { ptr_read(dividend_ptr, i) };
                    let (q, rem) = udiv_qrnnd(
                        r,
                        n1.wrapping_shl(normalization_steps as u32)
                            | n0.wrapping_shr(BITS_PER_MPI_LIMB - (normalization_steps as u32)),
                        divisor_limb,
                    );
                    unsafe { ptr_write(quot_ptr, i.wrapping_add(1), q) };
                    r = rem;
                    n1 = n0;
                    i = i.wrapping_sub(1);
                }
                let (q, rem) = udiv_qrnnd(
                    r,
                    n1.wrapping_shl(normalization_steps as u32),
                    divisor_limb,
                );
                unsafe { ptr_write(quot_ptr, 0, q) };
                r = rem;
                return r.wrapping_shr(normalization_steps as u32);
            }
        }

        // No normalization needed, either because udiv_qrnnd doesn't require it,
        // or because DIVISOR_LIMB is already normalized.
        let mut i: MpiSize = dividend_size.wrapping_sub(1);
        let mut r: MpiLimb = unsafe { ptr_read(dividend_ptr, i) };

        if r >= divisor_limb {
            r = 0;
        } else {
            unsafe { ptr_write(quot_ptr, i, 0 as MpiLimb) };
            i = i.wrapping_sub(1);
        }

        while i >= 0 {
            let n0: MpiLimb = unsafe { ptr_read(dividend_ptr, i) };
            let (q, rem) = udiv_qrnnd(r, n0, divisor_limb);
            unsafe { ptr_write(quot_ptr, i, q) };
            r = rem;
            i = i.wrapping_sub(1);
        }
        return r;
    }
}

#[kunit_tests(mpi_mpih_div)]
mod tests {
    use super::*;

    fn limb(v: u64) -> MpiLimb {
        v as MpiLimb
    }

    #[test]
    fn test_mod_1_zero_size() {
        let limbs: [MpiLimb; 1] = [limb(123)];
        let r = unsafe { mpihelp_mod_1(limbs.as_ptr() as MpiPtr, 0, limb(7)) };
        assert_eq!(r, limb(0));
    }

    #[test]
    fn test_mod_1_basic() {
        // (1 << BITS_PER_MPI_LIMB) mod 3 == 1 for 32/64-bit limbs.
        let limbs: [MpiLimb; 2] = [limb(0), limb(1)];
        let r = unsafe { mpihelp_mod_1(limbs.as_ptr() as MpiPtr, 2, limb(3)) };
        assert_eq!(r, limb(1));
    }

    #[test]
    fn test_mod_1_no_normalization_needed() {
        // Dividend [5, 1] with divisor having top bit set (already normalized).
        let limbs: [MpiLimb; 2] = [limb(5), limb(1)];
        let divisor: MpiLimb = (1 as MpiLimb) << (BITS_PER_MPI_LIMB - 1);
        let r = unsafe { mpihelp_mod_1(limbs.as_ptr() as MpiPtr, 2, divisor) };
        // 2^BITS + 5 mod 2^(BITS-1) == 5
        assert_eq!(r, limb(5));
    }

    #[test]
    fn test_divmod_1_basic() {
        let dividend: [MpiLimb; 2] = [limb(0), limb(1)];
        let mut quot: [MpiLimb; 2] = [limb(0), limb(0)];
        let rem = unsafe {
            mpihelp_divmod_1(
                quot.as_mut_ptr(),
                dividend.as_ptr() as MpiPtr,
                2,
                limb(3),
            )
        };
        if BITS_PER_MPI_LIMB == 64 {
            assert_eq!(quot[0], limb(0x5555_5555_5555_5555));
            assert_eq!(quot[1], limb(0));
        } else {
            assert_eq!(quot[0], limb(0x5555_5555));
            assert_eq!(quot[1], limb(0));
        }
        assert_eq!(rem, limb(1));
    }

    #[test]
    fn test_divmod_1_zero_size() {
        let dividend: [MpiLimb; 1] = [limb(9)];
        let mut quot: [MpiLimb; 1] = [limb(0xAA)];
        let rem = unsafe { mpihelp_divmod_1(quot.as_mut_ptr(), dividend.as_ptr() as MpiPtr, 0, limb(7)) };
        assert_eq!(rem, limb(0));
        // quotient untouched
        assert_eq!(quot[0], limb(0xAA));
    }

    #[test]
    fn test_divrem_case1_basic() {
        // n = [0, 1] / d = [2^(W-1)], qextra=0, nsize=2.
        // The divisor is normalized as mpihelp_divrem requires.
        let mut np: [MpiLimb; 2] = [limb(0), limb(1)];
        let dp: [MpiLimb; 1] = [(1 as MpiLimb) << (BITS_PER_MPI_LIMB - 1)];
        let mut qp: [MpiLimb; 2] = [limb(0), limb(0)];
        let most = unsafe { mpihelp_divrem(qp.as_mut_ptr(), 0, np.as_mut_ptr(), 2, dp.as_ptr() as MpiPtr, 1) };
        assert_eq!(most, limb(0));
        assert_eq!(qp[0], limb(2));
        assert_eq!(np[0], limb(0));
    }

    #[test]
    fn test_divrem_case1_qextra() {
        // n = [0, 1] / d = [2^(W-1)], qextra=1, nsize=2.
        // Integer quotient 2; the fractional quotient limb is zero.
        let mut np: [MpiLimb; 2] = [limb(0), limb(1)];
        let dp: [MpiLimb; 1] = [(1 as MpiLimb) << (BITS_PER_MPI_LIMB - 1)];
        let mut qp: [MpiLimb; 3] = [limb(0); 3];
        let most = unsafe { mpihelp_divrem(qp.as_mut_ptr(), 1, np.as_mut_ptr(), 2, dp.as_ptr() as MpiPtr, 1) };
        assert_eq!(most, limb(0));
        assert_eq!(qp[0], limb(0));
        assert_eq!(qp[1], limb(2));
        assert_eq!(np[0], limb(0));
    }

    #[test]
    fn test_divrem_case2_basic() {
        // Normalized 2-limb divisor: d1 has MSB set.
        let d1: MpiLimb = (1 as MpiLimb) << (BITS_PER_MPI_LIMB - 1);
        let dp: [MpiLimb; 2] = [limb(2), d1];
        // n = d + [2,1] => quotient 1, remainder [2,1]
        let mut np: [MpiLimb; 2] = [limb(4), d1.wrapping_add(1)];
        let mut qp: [MpiLimb; 1] = [limb(0)];
        let most = unsafe { mpihelp_divrem(qp.as_mut_ptr(), 0, np.as_mut_ptr(), 2, dp.as_ptr() as MpiPtr, 2) };
        assert_eq!(most, limb(1));
        assert_eq!(np[0], limb(2));
        assert_eq!(np[1], limb(1));
    }

    #[test]
    fn test_divrem_default_basic() {
        // Normalized 3-limb divisor.
        let d2: MpiLimb = (1 as MpiLimb) << (BITS_PER_MPI_LIMB - 1);
        let dp: [MpiLimb; 3] = [limb(1), limb(2), d2];
        // n == d => quotient 1, remainder 0
        let mut np: [MpiLimb; 3] = [limb(1), limb(2), d2];
        let mut qp: [MpiLimb; 1] = [limb(0)];
        let most = unsafe { mpihelp_divrem(qp.as_mut_ptr(), 0, np.as_mut_ptr(), 3, dp.as_ptr() as MpiPtr, 3) };
        assert_eq!(most, limb(1));
        assert_eq!(np[0], limb(0));
        assert_eq!(np[1], limb(0));
        assert_eq!(np[2], limb(0));
    }

    fn oracle_shl1(a: &mut [MpiLimb; 32]) {
        let mut carry = 0 as MpiLimb;
        for x in a.iter_mut() {
            let next = *x >> (BITS_PER_MPI_LIMB - 1);
            *x = (*x << 1) | carry;
            carry = next;
        }
    }

    fn oracle_cmp(a: &[MpiLimb; 32], b: &[MpiLimb; 32]) -> core::cmp::Ordering {
        for i in (0..32).rev() {
            if a[i] != b[i] {
                return a[i].cmp(&b[i]);
            }
        }
        core::cmp::Ordering::Equal
    }

    fn oracle_sub(a: &mut [MpiLimb; 32], b: &[MpiLimb; 32]) {
        let mut borrow = false;
        for i in 0..32 {
            let (x, b1) = a[i].overflowing_sub(b[i]);
            let (y, b2) = x.overflowing_sub(if borrow { 1 } else { 0 });
            a[i] = y;
            borrow = b1 || b2;
        }
    }

    fn oracle_bit(limbs: &[MpiLimb], bit: usize) -> MpiLimb {
        let width = BITS_PER_MPI_LIMB as usize;
        (limbs[bit / width] >> (bit % width)) & 1
    }

    fn oracle_divide(num: &[MpiLimb], den: &[MpiLimb]) -> ([MpiLimb; 32], [MpiLimb; 32]) {
        let mut quot = [0 as MpiLimb; 32];
        let mut rem = [0 as MpiLimb; 32];
        let mut divisor = [0 as MpiLimb; 32];
        divisor[..den.len()].copy_from_slice(den);
        let width = BITS_PER_MPI_LIMB as usize;
        for bitpos in (0..num.len() * width).rev() {
            oracle_shl1(&mut rem);
            rem[0] |= oracle_bit(num, bitpos);
            if oracle_cmp(&rem, &divisor) != core::cmp::Ordering::Less {
                oracle_sub(&mut rem, &divisor);
                quot[bitpos / width] |= (1 as MpiLimb) << (bitpos % width);
            }
        }
        (quot, rem)
    }

    fn oracle_pattern(index: usize, seed: MpiLimb) -> MpiLimb {
        let mut x = seed.wrapping_add(index as MpiLimb).wrapping_add(1);
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        if index % 7 == 0 {
            !0 as MpiLimb
        } else if index % 5 == 0 {
            (1 as MpiLimb) << (BITS_PER_MPI_LIMB - 1)
        } else {
            x | 1
        }
    }

    #[test]
    fn test_divrem_multi_limb_differential() {
        let width = BITS_PER_MPI_LIMB as usize;
        for round in 0..8usize {
            let nlen = 4 + (round % 4);
            let dlen = 2 + (round % 3);
            let mut num = [0 as MpiLimb; 8];
            let mut den = [0 as MpiLimb; 4];
            for i in 0..nlen {
                num[i] = oracle_pattern(i + round * width, 0x1234_5678 as MpiLimb);
            }
            for i in 0..dlen {
                den[i] = oracle_pattern(i + round * width, 0x1357_9bdf as MpiLimb);
            }
            num[nlen - 1] |= (1 as MpiLimb) << (BITS_PER_MPI_LIMB - 1);
            den[dlen - 1] |= (1 as MpiLimb) << (BITS_PER_MPI_LIMB - 1);

            let (oracle_q, oracle_r) = oracle_divide(&num[..nlen], &den[..dlen]);
            let mut np = [0 as MpiLimb; 8];
            np[..nlen].copy_from_slice(&num[..nlen]);
            let mut qp = [0 as MpiLimb; 16];
            let most = unsafe {
                mpihelp_divrem(
                    qp.as_mut_ptr(),
                    0,
                    np.as_mut_ptr(),
                    nlen as MpiSize,
                    den.as_ptr() as MpiPtr,
                    dlen as MpiSize,
                )
            };
            assert_eq!(most, oracle_q[nlen - dlen]);
            for i in 0..(nlen - dlen) {
                assert_eq!(qp[i], oracle_q[i]);
            }
            for i in 0..dlen {
                assert_eq!(np[i], oracle_r[i]);
            }
        }
    }

    #[test]
    fn test_divrem_qextra_differential() {
        let nlen = 5usize;
        let dlen = 3usize;
        let qextra = 2usize;
        let mut num = [0 as MpiLimb; 8];
        let mut den = [0 as MpiLimb; 4];
        for i in 0..nlen {
            num[i] = oracle_pattern(i, 0x2468_ace0 as MpiLimb);
        }
        for i in 0..dlen {
            den[i] = oracle_pattern(i, 0x1020_3040 as MpiLimb);
        }
        num[nlen - 1] |= (1 as MpiLimb) << (BITS_PER_MPI_LIMB - 1);
        den[dlen - 1] |= (1 as MpiLimb) << (BITS_PER_MPI_LIMB - 1);

        let mut scaled = [0 as MpiLimb; 8];
        scaled[qextra..qextra + nlen].copy_from_slice(&num[..nlen]);
        let (oracle_q, oracle_r) = oracle_divide(&scaled[..nlen + qextra], &den[..dlen]);
        let mut qp = [0 as MpiLimb; 16];
        let most = unsafe {
            mpihelp_divrem(
                qp.as_mut_ptr(),
                qextra as MpiSize,
                num.as_mut_ptr(),
                nlen as MpiSize,
                den.as_ptr() as MpiPtr,
                dlen as MpiSize,
            )
        };
        for pos in 0..qextra {
            assert_eq!(qp[pos], oracle_q[pos]);
        }
        for i in 0..(nlen - dlen) {
            assert_eq!(qp[qextra + i], oracle_q[qextra + i]);
        }
        assert_eq!(most, oracle_q[qextra + nlen - dlen]);
        for i in 0..dlen {
            assert_eq!(num[i], oracle_r[i]);
        }
    }

    #[test]
    fn test_divmod_1_differential_unnormalized() {
        for round in 0..8usize {
            let nlen = 1 + (round % 5);
            let mut num = [0 as MpiLimb; 6];
            for i in 0..nlen {
                num[i] = oracle_pattern(i + round, 0x1122_3344 as MpiLimb);
            }
            let divisor = oracle_pattern(round + 11, 0x5566_7788 as MpiLimb)
                & ((1 as MpiLimb) << (BITS_PER_MPI_LIMB - 1)).wrapping_sub(1);
            let divisor = divisor | 1;
            let (oracle_q, oracle_r) = oracle_divide(&num[..nlen], &[divisor]);
            let mut qp = [0 as MpiLimb; 6];
            let rem = unsafe {
                mpihelp_divmod_1(
                    qp.as_mut_ptr(),
                    num.as_ptr() as MpiPtr,
                    nlen as MpiSize,
                    divisor,
                )
            };
            assert_eq!(rem, oracle_r[0]);
            for i in 0..nlen {
                assert_eq!(qp[i], oracle_q[i]);
            }
            let rem_only = unsafe { mpihelp_mod_1(num.as_ptr() as MpiPtr, nlen as MpiSize, divisor) };
            assert_eq!(rem_only, oracle_r[0]);
        }
    }
}
