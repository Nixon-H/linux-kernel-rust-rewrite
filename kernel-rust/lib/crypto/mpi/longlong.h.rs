// SPDX-License-Identifier: GPL-2.0-or-later
// Shared textual include for the generic Linux MPI double-limb arithmetic
// surface represented by `longlong.h` and `UDIV_QRNND_PREINV`.
//
// This file is intentionally included into MPI translation units rather than
// linked as a separate object, matching the macro/static-inline nature of the
// upstream C surface. Arithmetic is fixed-width and wrapping.

type UWtype = kernel::ffi::c_ulong;

#[allow(dead_code)]
const W_TYPE_SIZE: u32 = UWtype::BITS;
#[allow(dead_code)]
const HALF_BITS: u32 = W_TYPE_SIZE / 2;
#[allow(dead_code)]
const LL_B: UWtype = (1 as UWtype) << HALF_BITS;
#[allow(dead_code)]
const LL_LOW_MASK: UWtype = LL_B - 1;

/// The x86-64/generic Linux MPI configuration uses the C division implementation,
/// whose inputs must be normalized.
#[allow(dead_code)]
const UDIV_NEEDS_NORMALIZATION: bool = true;

#[inline(always)]
#[allow(dead_code)]
fn ll_lowpart(t: UWtype) -> UWtype {
    t & LL_LOW_MASK
}

#[inline(always)]
#[allow(dead_code)]
fn ll_highpart(t: UWtype) -> UWtype {
    t >> HALF_BITS
}

/// Generic `add_ssaaaa`: return `(sh, sl)` for `(ah:al) + (bh:bl)`.
/// Carry out of the high limb is discarded exactly as in the C macro.
#[inline(always)]
#[allow(dead_code)]
fn add_ssaaaa(ah: UWtype, al: UWtype, bh: UWtype, bl: UWtype) -> (UWtype, UWtype) {
    let sl = al.wrapping_add(bl);
    let carry = (sl < al) as UWtype;
    let sh = ah.wrapping_add(bh).wrapping_add(carry);
    (sh, sl)
}

/// Generic `sub_ddmmss`: return `(sh, sl)` for `(ah:al) - (bh:bl)`.
/// Borrow out of the high limb is discarded exactly as in the C macro.
#[inline(always)]
#[allow(dead_code)]
fn sub_ddmmss(ah: UWtype, al: UWtype, bh: UWtype, bl: UWtype) -> (UWtype, UWtype) {
    let sl = al.wrapping_sub(bl);
    let borrow = (al < bl) as UWtype;
    let sh = ah.wrapping_sub(bh).wrapping_sub(borrow);
    (sh, sl)
}

/// Return `(high, low)` of the double-width product `u * v` using the exact
/// generic four-half-limb algorithm from `longlong.h`. This avoids a u128
/// multiplication intrinsic and remains correct for both 32-bit and 64-bit limbs.
#[inline(always)]
#[allow(dead_code)]
fn umul_ppmm(u: UWtype, v: UWtype) -> (UWtype, UWtype) {
    let ul = ll_lowpart(u);
    let uh = ll_highpart(u);
    let vl = ll_lowpart(v);
    let vh = ll_highpart(v);

    let x0 = ul.wrapping_mul(vl);
    let mut x1 = ul.wrapping_mul(vh);
    let x2 = uh.wrapping_mul(vl);
    let mut x3 = uh.wrapping_mul(vh);

    x1 = x1.wrapping_add(ll_highpart(x0));
    x1 = x1.wrapping_add(x2);
    if x1 < x2 {
        x3 = x3.wrapping_add(LL_B);
    }

    let high = x3.wrapping_add(ll_highpart(x1));
    let low = (ll_lowpart(x1) << HALF_BITS).wrapping_add(ll_lowpart(x0));
    (high, low)
}

/// Count leading zero bits in one limb; zero input has `W_TYPE_SIZE` zeros.
#[inline(always)]
#[allow(dead_code)]
fn count_leading_zeros(x: UWtype) -> u32 {
    x.leading_zeros()
}

/// Generic `__udiv_qrnnd_c`: divide the double-limb value `nh:nl` by `d` and
/// return `(quotient, remainder)`.
///
/// Upstream's contract requires a nonzero normalized divisor and `nh < d` so
/// the quotient fits in one limb. This transcription preserves the two-half-limb
/// digit recurrence and wrapping arithmetic instead of relying on a u128 division
/// intrinsic that kernel Rust may not provide.
#[inline(always)]
#[allow(dead_code)]
fn udiv_qrnnd(nh: UWtype, nl: UWtype, d: UWtype) -> (UWtype, UWtype) {
    let d1 = ll_highpart(d);
    let d0 = ll_lowpart(d);

    let mut r1 = nh % d1;
    let mut q1 = nh / d1;
    let mut m = q1.wrapping_mul(d0);
    r1 = r1.wrapping_shl(HALF_BITS) | ll_highpart(nl);
    if r1 < m {
        q1 = q1.wrapping_sub(1);
        r1 = r1.wrapping_add(d);
        if r1 >= d && r1 < m {
            q1 = q1.wrapping_sub(1);
            r1 = r1.wrapping_add(d);
        }
    }
    r1 = r1.wrapping_sub(m);

    let mut r0 = r1 % d1;
    let mut q0 = r1 / d1;
    m = q0.wrapping_mul(d0);
    r0 = r0.wrapping_shl(HALF_BITS) | ll_lowpart(nl);
    if r0 < m {
        q0 = q0.wrapping_sub(1);
        r0 = r0.wrapping_add(d);
        if r0 >= d && r0 < m {
            q0 = q0.wrapping_sub(1);
            r0 = r0.wrapping_add(d);
        }
    }
    r0 = r0.wrapping_sub(m);

    ((q1 << HALF_BITS) | q0, r0)
}

/// `UDIV_QRNND_PREINV` from `mpi-internal.h`, with tuple return `(q, r)`.
/// `di` must be the upstream preinverse for the normalized divisor `d`.
#[inline(always)]
#[allow(dead_code)]
fn udiv_qrnnd_preinv(nh: UWtype, nl: UWtype, d: UWtype, di: UWtype) -> (UWtype, UWtype) {
    let (mut q, _ql) = umul_ppmm(nh, di);
    q = q.wrapping_add(nh);

    let (mut xh, xl) = umul_ppmm(q, d);
    let mut r;
    (xh, r) = sub_ddmmss(nh, nl, xh, xl);

    if xh != 0 {
        (xh, r) = sub_ddmmss(xh, r, 0, d);
        q = q.wrapping_add(1);
        if xh != 0 {
            let (_xh, r2) = sub_ddmmss(xh, r, 0, d);
            r = r2;
            q = q.wrapping_add(1);
        }
    }

    if r >= d {
        r = r.wrapping_sub(d);
        q = q.wrapping_add(1);
    }

    (q, r)
}
