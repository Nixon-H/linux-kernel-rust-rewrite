// SPDX-License-Identifier: GPL-2.0-or-later
//! Strict Rust migration of `lib/crypto/mpi/mpih-mul.c`.
//
// Linux 7.3.7 crypto/mpi C-to-Rust migration artifact.
// Source: lib/crypto/mpi/mpih-mul.c
// Canonical object target: mpih-mul_rust.o (integrated into mpi.o)
//
// This file is a source-level Rust replacement for the C implementation.
// It preserves the exported/internal ABI-visible behavior required by the
// MPI subsystem: Karatsuba recursion, temporary-space allocation/reuse,
// allocation-failure unwinding, overlap constraints, and exact return
// behavior.
//
// Notes on strict project conventions:
// - `#![no_std]` kernel style; uses `kernel::bindings` / `kernel::ffi`.
// - `mpi_limb_t` is `ffi::c_ulong`; `mpi_size_t` is signed `ffi::c_int`.
// - Signed counts/indices are never cast to `usize` for length computation.
//   Pointer offsets use `ptr.offset(count as isize)` so negative signed values
//   (which must not appear for valid upstream inputs) are not turned into huge
//   unsigned lengths. Loops use signed `mpi_size_t` counters.
// - No `#[export]`; no module metadata/initcalls.
// - Shared longlong primitives are textually included with the required
//   tuple-returning signatures.

use kernel::ffi;
use kernel::prelude::*;

type MpiLimb = ffi::c_ulong;
type MpiSize = ffi::c_int;
type MpiPtr = *mut MpiLimb;

const KARATSUBA_THRESHOLD: MpiSize = 16;

// Shared longlong helpers (tuple-returning pure Rust signatures as required).
include!("longlong_rust.rs");

/// FFI-compatible layout for `struct karatsuba_ctx` from mpi-internal.h.
///
/// Upstream field order (Linux 7.3.7):
///   next, tspace, tspace_size, tp, tp_size
///
/// If bindgen exposes `kernel::bindings::karatsuba_ctx` in this tree, this
/// local definition must remain layout-identical; the exported function ABI is
/// preserved because the struct layout is identical.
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

#[inline(always)]
unsafe fn ptr_add(ptr: MpiPtr, count: MpiSize) -> MpiPtr {
    // Signed MPI sizes are preserved as signed offsets. Valid upstream inputs
    // provide non-negative counts; using `isize` avoids accidental huge usize
    // conversion from a negative `c_int`.
    unsafe { ptr.offset(count as isize) }
}

#[inline(always)]
unsafe fn limb_load(ptr: MpiPtr, idx: MpiSize) -> MpiLimb {
    unsafe { *ptr.offset(idx as isize) }
}

#[inline(always)]
unsafe fn limb_store(ptr: MpiPtr, idx: MpiSize, val: MpiLimb) {
    unsafe { *ptr.offset(idx as isize) = val };
}

#[inline(always)]
unsafe fn mpn_copy(dst: MpiPtr, src: *const MpiLimb, n: MpiSize) {
    if n <= 0 {
        return;
    }
    unsafe { core::ptr::copy_nonoverlapping(src, dst, n as usize) };
}

#[inline(always)]
unsafe fn mpn_zero(dst: MpiPtr, n: MpiSize) {
    if n <= 0 {
        return;
    }
    unsafe { core::ptr::write_bytes(dst, 0, n as usize) };
}

/// Rust transcription of the static-inline `mpihelp_add_1` from `mpi-inline.h`.
///
/// # Safety
/// The pointers must satisfy the upstream limb-vector contract.
unsafe fn mpihelp_add_1(
    mut res: MpiPtr,
    mut s1: MpiPtr,
    mut s1_size: MpiSize,
    mut s2_limb: MpiLimb,
) -> MpiLimb {
    let mut x = unsafe { *s1 };
    s1 = unsafe { s1.add(1) };
    s2_limb = s2_limb.wrapping_add(x);
    unsafe { *res = s2_limb };
    res = unsafe { res.add(1) };
    if s2_limb < x {
        loop {
            s1_size = s1_size.wrapping_sub(1);
            if s1_size == 0 {
                break;
            }
            x = unsafe { *s1 }.wrapping_add(1);
            s1 = unsafe { s1.add(1) };
            unsafe { *res = x };
            res = unsafe { res.add(1) };
            if x != 0 {
                if res != s1 {
                    let mut i = 0;
                    while i < s1_size.wrapping_sub(1) {
                        unsafe { *res.add(i as usize) = *s1.add(i as usize) };
                        i = i.wrapping_add(1);
                    }
                }
                return 0;
            }
        }
        return 1;
    }

    if res != s1 {
        let mut i = 0;
        while i < s1_size.wrapping_sub(1) {
            unsafe { *res.add(i as usize) = *s1.add(i as usize) };
            i = i.wrapping_add(1);
        }
    }
    0
}

unsafe extern "C" {
    fn mpihelp_add_n(res: MpiPtr, s1: MpiPtr, s2: MpiPtr, size: MpiSize) -> MpiLimb;
    fn mpihelp_sub_n(res: MpiPtr, s1: MpiPtr, s2: MpiPtr, size: MpiSize) -> MpiLimb;
    fn mpihelp_cmp(op1: MpiPtr, op2: MpiPtr, size: MpiSize) -> ffi::c_int;
    fn mpihelp_mul_1(res: MpiPtr, s1: MpiPtr, s1_size: MpiSize, s2_limb: MpiLimb) -> MpiLimb;
    fn mpihelp_addmul_1(res: MpiPtr, s1: MpiPtr, s1_size: MpiSize, s2_limb: MpiLimb) -> MpiLimb;
    fn mpi_alloc_limb_space(nlimbs: ffi::c_uint) -> MpiPtr;
    fn mpi_free_limb_space(a: MpiPtr);
}

#[inline(always)]
unsafe fn kzalloc_obj_ctx() -> *mut karatsuba_ctx {
    // SAFETY: the allocation size is the exact context object size; zeroing is
    // supplied by __GFP_ZERO, matching upstream kzalloc_obj.
    unsafe {
        kernel::bindings::__kmalloc_noprof(
            core::mem::size_of::<karatsuba_ctx>(),
            kernel::bindings::GFP_KERNEL | kernel::bindings::__GFP_ZERO,
        )
        .cast::<karatsuba_ctx>()
    }
}

#[inline(always)]
unsafe fn kfree_ptr(ptr: *mut karatsuba_ctx) {
    unsafe { kernel::bindings::kfree(ptr.cast::<ffi::c_void>()) };
}

unsafe fn mul_n_basecase(prodp: MpiPtr, up: MpiPtr, vp: MpiPtr, size: MpiSize) -> MpiLimb {
unsafe {

    let mut prodp = prodp;
    let mut cy: MpiLimb;
    let mut v_limb: MpiLimb;

    // Multiply by the first limb in V separately, as the result can be
    // stored (not added) to PROD.  We also avoid a loop for zeroing.
    v_limb = limb_load(vp, 0);
    if v_limb <= 1 {
        if v_limb == 1 {
            mpn_copy(prodp, up as *const MpiLimb, size);
        } else {
            mpn_zero(prodp, size);
        }
        cy = 0;
    } else {
        cy = mpihelp_mul_1(prodp, up, size, v_limb);
    }

    limb_store(prodp, size, cy);
    prodp = ptr_add(prodp, 1);

    // For each iteration in the outer loop, multiply one limb from
    // U with one limb from V, and add it to PROD.
    let mut i: MpiSize = 1;
    while i < size {
        v_limb = limb_load(vp, i);
        if v_limb <= 1 {
            cy = 0;
            if v_limb == 1 {
                cy = mpihelp_add_n(prodp, prodp, up, size);
            }
        } else {
            cy = mpihelp_addmul_1(prodp, up, size, v_limb);
        }

        limb_store(prodp, size, cy);
        prodp = ptr_add(prodp, 1);
        i = i.wrapping_add(1);
    }

    cy

}
}

unsafe fn mul_n(
    prodp: MpiPtr,
    up: MpiPtr,
    vp: MpiPtr,
    size: MpiSize,
    tspace: MpiPtr,
) {
unsafe {

    if (size & 1) != 0 {
        // The size is odd, and the code below doesn't handle that.
        // Multiply the least significant (size - 1) limbs with a recursive
        // call, and handle the most significant limb of S1 and S2
        // separately.
        let esize: MpiSize = size.wrapping_sub(1);
        let mut cy_limb: MpiLimb;

        mpn_mul_n_recurse(prodp, up, vp, esize, tspace);
        cy_limb = mpihelp_addmul_1(
            ptr_add(prodp, esize),
            up,
            esize,
            limb_load(vp, esize),
        );
        limb_store(prodp, esize.wrapping_add(esize), cy_limb);
        cy_limb = mpihelp_addmul_1(
            ptr_add(prodp, esize),
            vp,
            size,
            limb_load(up, esize),
        );
        limb_store(prodp, esize.wrapping_add(size), cy_limb);
    } else {
        // Karatsuba divide-and-conquer.
        let hsize: MpiSize = size >> 1;
        let mut cy: MpiLimb;
        let mut negflg: bool;

        // Product H.
        mpn_mul_n_recurse(
            ptr_add(prodp, size),
            ptr_add(up, hsize),
            ptr_add(vp, hsize),
            hsize,
            tspace,
        );

        // Product M.
        if mpihelp_cmp(ptr_add(up, hsize), up, hsize) >= 0 {
            mpihelp_sub_n(prodp, ptr_add(up, hsize), up, hsize);
            negflg = false;
        } else {
            mpihelp_sub_n(prodp, up, ptr_add(up, hsize), hsize);
            negflg = true;
        }
        if mpihelp_cmp(ptr_add(vp, hsize), vp, hsize) >= 0 {
            mpihelp_sub_n(ptr_add(prodp, hsize), ptr_add(vp, hsize), vp, hsize);
            negflg ^= true;
        } else {
            mpihelp_sub_n(ptr_add(prodp, hsize), vp, ptr_add(vp, hsize), hsize);
            // No change of NEGFLG.
        }
        // Read temporary operands from low part of PROD.
        // Put result in low part of TSPACE using upper part of TSPACE
        // as new TSPACE.
        mpn_mul_n_recurse(
            tspace,
            prodp,
            ptr_add(prodp, hsize),
            hsize,
            ptr_add(tspace, size),
        );

        // Add/copy product H.
        mpn_copy(
            ptr_add(prodp, hsize),
            ptr_add(prodp, size) as *const MpiLimb,
            hsize,
        );
        cy = mpihelp_add_n(
            ptr_add(prodp, size),
            ptr_add(prodp, size),
            ptr_add(prodp, size.wrapping_add(hsize)),
            hsize,
        );

        // Add product M (if NEGFLG M is a negative number).
        if negflg {
            cy = cy.wrapping_sub(mpihelp_sub_n(
                ptr_add(prodp, hsize),
                ptr_add(prodp, hsize),
                tspace,
                size,
            ));
        } else {
            cy = cy.wrapping_add(mpihelp_add_n(
                ptr_add(prodp, hsize),
                ptr_add(prodp, hsize),
                tspace,
                size,
            ));
        }

        // Product L.
        mpn_mul_n_recurse(tspace, up, vp, hsize, ptr_add(tspace, size));

        // Add/copy Product L (twice).
        cy = cy.wrapping_add(mpihelp_add_n(
            ptr_add(prodp, hsize),
            ptr_add(prodp, hsize),
            tspace,
            size,
        ));
        if cy != 0 {
            mpihelp_add_1(
                ptr_add(prodp, hsize.wrapping_add(size)),
                ptr_add(prodp, hsize.wrapping_add(size)),
                hsize,
                cy,
            );
        }

        mpn_copy(prodp, tspace as *const MpiLimb, hsize);
        cy = mpihelp_add_n(
            ptr_add(prodp, hsize),
            ptr_add(prodp, hsize),
            ptr_add(tspace, hsize),
            hsize,
        );
        if cy != 0 {
            mpihelp_add_1(
                ptr_add(prodp, size),
                ptr_add(prodp, size),
                size,
                1,
            );
        }
    }

}
}

#[inline(always)]
unsafe fn mpn_mul_n_recurse(
    prodp: MpiPtr,
    up: MpiPtr,
    vp: MpiPtr,
    size: MpiSize,
    tspace: MpiPtr,
) {
unsafe {

    if size < KARATSUBA_THRESHOLD {
        mul_n_basecase(prodp, up, vp, size);
    } else {
        mul_n(prodp, up, vp, size, tspace);
    }

}
}

#[inline(always)]
unsafe fn mpn_sqr_n_recurse(
    prodp: MpiPtr,
    up: MpiPtr,
    size: MpiSize,
    tspace: MpiPtr,
) {
unsafe {

    if size < KARATSUBA_THRESHOLD {
        mpih_sqr_n_basecase(prodp, up, size);
    } else {
        mpih_sqr_n(prodp, up, size, tspace);
    }

}
}

#[no_mangle]
/// Square an equal-sized limb vector using the quadratic basecase algorithm.
///
/// # Safety
/// Output and input limb ranges must satisfy the upstream MPI constraints.
pub unsafe extern "C" fn mpih_sqr_n_basecase(prodp: MpiPtr, up: MpiPtr, size: MpiSize) {
unsafe {

    let mut prodp = prodp;
    let mut cy_limb: MpiLimb;
    let mut v_limb: MpiLimb;

    // Multiply by the first limb in V separately, as the result can be
    // stored (not added) to PROD.  We also avoid a loop for zeroing.
    v_limb = limb_load(up, 0);
    if v_limb <= 1 {
        if v_limb == 1 {
            mpn_copy(prodp, up as *const MpiLimb, size);
        } else {
            mpn_zero(prodp, size);
        }
        cy_limb = 0;
    } else {
        cy_limb = mpihelp_mul_1(prodp, up, size, v_limb);
    }

    limb_store(prodp, size, cy_limb);
    prodp = ptr_add(prodp, 1);

    // For each iteration in the outer loop, multiply one limb from
    // U with one limb from V, and add it to PROD.
    let mut i: MpiSize = 1;
    while i < size {
        v_limb = limb_load(up, i);
        if v_limb <= 1 {
            cy_limb = 0;
            if v_limb == 1 {
                cy_limb = mpihelp_add_n(prodp, prodp, up, size);
            }
        } else {
            cy_limb = mpihelp_addmul_1(prodp, up, size, v_limb);
        }

        limb_store(prodp, size, cy_limb);
        prodp = ptr_add(prodp, 1);
        i = i.wrapping_add(1);
    }

}
}

#[no_mangle]
/// Square an equal-sized limb vector using the upstream recursive algorithm.
///
/// # Safety
/// Output, input, and temporary limb ranges must satisfy the upstream MPI constraints.
pub unsafe extern "C" fn mpih_sqr_n(
    prodp: MpiPtr,
    up: MpiPtr,
    size: MpiSize,
    tspace: MpiPtr,
) {
unsafe {

    if (size & 1) != 0 {
        // The size is odd, and the code below doesn't handle that.
        // Multiply the least significant (size - 1) limbs with a recursive
        // call, and handle the most significant limb of S1 and S2
        // separately.
        let esize: MpiSize = size.wrapping_sub(1);
        let mut cy_limb: MpiLimb;

        mpn_sqr_n_recurse(prodp, up, esize, tspace);
        cy_limb = mpihelp_addmul_1(
            ptr_add(prodp, esize),
            up,
            esize,
            limb_load(up, esize),
        );
        limb_store(prodp, esize.wrapping_add(esize), cy_limb);
        cy_limb = mpihelp_addmul_1(
            ptr_add(prodp, esize),
            up,
            size,
            limb_load(up, esize),
        );

        limb_store(prodp, esize.wrapping_add(size), cy_limb);
    } else {
        let hsize: MpiSize = size >> 1;
        let mut cy: MpiLimb;

        // Product H.
        mpn_sqr_n_recurse(
            ptr_add(prodp, size),
            ptr_add(up, hsize),
            hsize,
            tspace,
        );

        // Product M.
        if mpihelp_cmp(ptr_add(up, hsize), up, hsize) >= 0 {
            mpihelp_sub_n(prodp, ptr_add(up, hsize), up, hsize);
        } else {
            mpihelp_sub_n(prodp, up, ptr_add(up, hsize), hsize);
        }

        // Read temporary operands from low part of PROD.
        // Put result in low part of TSPACE using upper part of TSPACE
        // as new TSPACE.
        mpn_sqr_n_recurse(tspace, prodp, hsize, ptr_add(tspace, size));

        // Add/copy product H.
        mpn_copy(
            ptr_add(prodp, hsize),
            ptr_add(prodp, size) as *const MpiLimb,
            hsize,
        );
        cy = mpihelp_add_n(
            ptr_add(prodp, size),
            ptr_add(prodp, size),
            ptr_add(prodp, size.wrapping_add(hsize)),
            hsize,
        );

        // Add product M (if NEGFLG M is a negative number).
        cy = cy.wrapping_sub(mpihelp_sub_n(
            ptr_add(prodp, hsize),
            ptr_add(prodp, hsize),
            tspace,
            size,
        ));

        // Product L.
        mpn_sqr_n_recurse(tspace, up, hsize, ptr_add(tspace, size));

        // Add/copy Product L (twice).
        cy = cy.wrapping_add(mpihelp_add_n(
            ptr_add(prodp, hsize),
            ptr_add(prodp, hsize),
            tspace,
            size,
        ));
        if cy != 0 {
            mpihelp_add_1(
                ptr_add(prodp, hsize.wrapping_add(size)),
                ptr_add(prodp, hsize.wrapping_add(size)),
                hsize,
                cy,
            );
        }

        mpn_copy(prodp, tspace as *const MpiLimb, hsize);
        cy = mpihelp_add_n(
            ptr_add(prodp, hsize),
            ptr_add(prodp, hsize),
            ptr_add(tspace, hsize),
            hsize,
        );
        if cy != 0 {
            mpihelp_add_1(
                ptr_add(prodp, size),
                ptr_add(prodp, size),
                size,
                1,
            );
        }
    }

}
}

#[no_mangle]
/// Multiply using the upstream Karatsuba case workflow and reusable context.
///
/// # Safety
/// All limb pointers and the context must satisfy the upstream MPI allocation contract.
pub unsafe extern "C" fn mpihelp_mul_karatsuba_case(
    prodp: MpiPtr,
    up: MpiPtr,
    usize_: MpiSize,
    vp: MpiPtr,
    vsize: MpiSize,
    ctx: *mut karatsuba_ctx,
) -> ffi::c_int {
unsafe {

    let mut prodp = prodp;
    let mut up = up;
    let mut usize_ = usize_;
    let mut cy: MpiLimb;

    if (*ctx).tspace.is_null() || (*ctx).tspace_size < vsize {
        if !(*ctx).tspace.is_null() {
            mpi_free_limb_space((*ctx).tspace);
        }
        // 2 * vsize limbs, same as C.
        (*ctx).tspace = mpi_alloc_limb_space(vsize.wrapping_mul(2) as ffi::c_uint);
        if (*ctx).tspace.is_null() {
            return -(kernel::bindings::ENOMEM as ffi::c_int);
        }
        (*ctx).tspace_size = vsize;
    }

    mpn_mul_n_recurse(prodp, up, vp, vsize, (*ctx).tspace);

    prodp = ptr_add(prodp, vsize);
    up = ptr_add(up, vsize);
    usize_ = usize_.wrapping_sub(vsize);
    if usize_ >= vsize {
        if (*ctx).tp.is_null() || (*ctx).tp_size < vsize {
            if !(*ctx).tp.is_null() {
                mpi_free_limb_space((*ctx).tp);
            }
            (*ctx).tp = mpi_alloc_limb_space(vsize.wrapping_mul(2) as ffi::c_uint);
            if (*ctx).tp.is_null() {
                if !(*ctx).tspace.is_null() {
                    mpi_free_limb_space((*ctx).tspace);
                }
                (*ctx).tspace = core::ptr::null_mut();
                return -(kernel::bindings::ENOMEM as ffi::c_int);
            }
            (*ctx).tp_size = vsize;
        }

        loop {
            mpn_mul_n_recurse((*ctx).tp, up, vp, vsize, (*ctx).tspace);
            cy = mpihelp_add_n(prodp, prodp, (*ctx).tp, vsize);
            mpihelp_add_1(
                ptr_add(prodp, vsize),
                ptr_add((*ctx).tp, vsize),
                vsize,
                cy,
            );
            prodp = ptr_add(prodp, vsize);
            up = ptr_add(up, vsize);
            usize_ = usize_.wrapping_sub(vsize);
            if !(usize_ >= vsize) {
                break;
            }
        }
    }

    if usize_ != 0 {
        if usize_ < KARATSUBA_THRESHOLD {
            let mut tmp: MpiLimb = 0;
            if mpihelp_mul((*ctx).tspace, vp, vsize, up, usize_, &mut tmp as *mut MpiLimb) < 0 {
                return -(kernel::bindings::ENOMEM as ffi::c_int);
            }
        } else {
            if (*ctx).next.is_null() {
                (*ctx).next = kzalloc_obj_ctx();
                if (*ctx).next.is_null() {
                    return -(kernel::bindings::ENOMEM as ffi::c_int);
                }
            }
            if mpihelp_mul_karatsuba_case(
                (*ctx).tspace,
                vp,
                vsize,
                up,
                usize_,
                (*ctx).next,
            ) < 0
            {
                return -(kernel::bindings::ENOMEM as ffi::c_int);
            }
        }

        cy = mpihelp_add_n(prodp, prodp, (*ctx).tspace, vsize);
        mpihelp_add_1(
            ptr_add(prodp, vsize),
            ptr_add((*ctx).tspace, vsize),
            usize_,
            cy,
        );
    }

    0

}
}

#[no_mangle]
/// Release all limb buffers and linked recursive contexts.
///
/// # Safety
/// The context chain must have been created by the upstream-compatible Karatsuba workflow.
pub unsafe extern "C" fn mpihelp_release_karatsuba_ctx(ctx: *mut karatsuba_ctx) {
unsafe {

    let mut ctx = ctx;

    if (*ctx).tp.is_null() == false {
        mpi_free_limb_space((*ctx).tp);
    }
    if (*ctx).tspace.is_null() == false {
        mpi_free_limb_space((*ctx).tspace);
    }
    ctx = (*ctx).next;
    while !ctx.is_null() {
        let ctx2 = (*ctx).next;
        if !(*ctx).tp.is_null() {
            mpi_free_limb_space((*ctx).tp);
        }
        if !(*ctx).tspace.is_null() {
            mpi_free_limb_space((*ctx).tspace);
        }
        kfree_ptr(ctx);
        ctx = ctx2;
    }

}
}

#[no_mangle]
/// Multiply two limb vectors and return the most significant product limb.
///
/// # Safety
/// The output must not overlap the inputs and all lengths must satisfy the upstream MPI constraints.
pub unsafe extern "C" fn mpihelp_mul(
    prodp: MpiPtr,
    up: MpiPtr,
    usize_: MpiSize,
    vp: MpiPtr,
    vsize: MpiSize,
    result: *mut MpiLimb,
) -> ffi::c_int {
unsafe {

    // Preserve C evaluation order: prod_endp is computed before the small-vsize
    // branch. Use wrapping_offset to avoid Rust UB if the offset is transiently
    // out-of-bounds (e.g. usize==0,vsize==0 early return path); it is only
    // dereferenced on the Karatsuba path where vsize >= KARATSUBA_THRESHOLD.
    let prod_end_offset = usize_.wrapping_add(vsize).wrapping_sub(1);
    let prod_endp = prodp.wrapping_offset(prod_end_offset as isize);
    let mut cy: MpiLimb;
    let mut ctx: karatsuba_ctx = core::mem::zeroed();

    if vsize < KARATSUBA_THRESHOLD {
        let mut prodp_mut = prodp;
        let mut i: MpiSize;
        let mut v_limb: MpiLimb;

        if vsize == 0 {
            *result = 0;
            return 0;
        }

        // Multiply by the first limb in V separately, as the result can be
        // stored (not added) to PROD.  We also avoid a loop for zeroing.
        v_limb = limb_load(vp, 0);
        if v_limb <= 1 {
            if v_limb == 1 {
                mpn_copy(prodp_mut, up as *const MpiLimb, usize_);
            } else {
                mpn_zero(prodp_mut, usize_);
            }
            cy = 0;
        } else {
            cy = mpihelp_mul_1(prodp_mut, up, usize_, v_limb);
        }

        limb_store(prodp_mut, usize_, cy);
        prodp_mut = ptr_add(prodp_mut, 1);

        // For each iteration in the outer loop, multiply one limb from
        // U with one limb from V, and add it to PROD.
        i = 1;
        while i < vsize {
            v_limb = limb_load(vp, i);
            if v_limb <= 1 {
                cy = 0;
                if v_limb == 1 {
                    cy = mpihelp_add_n(prodp_mut, prodp_mut, up, usize_);
                }
            } else {
                cy = mpihelp_addmul_1(prodp_mut, up, usize_, v_limb);
            }

            limb_store(prodp_mut, usize_, cy);
            prodp_mut = ptr_add(prodp_mut, 1);
            i = i.wrapping_add(1);
        }

        *result = cy;
        return 0;
    }

    // ctx was zeroed above, equivalent to memset(&ctx, 0, sizeof ctx).
    if mpihelp_mul_karatsuba_case(prodp, up, usize_, vp, vsize, &mut ctx as *mut karatsuba_ctx) < 0
    {
        // Preserve upstream behavior: no release on failure here.
        return -(kernel::bindings::ENOMEM as ffi::c_int);
    }
    mpihelp_release_karatsuba_ctx(&mut ctx as *mut karatsuba_ctx);
    *result = *prod_endp;
    0

}
}

#[kunit_tests(rust_mpi_mpih_mul)]
mod tests {
    use super::*;

    // Hand-computed vectors only; no oracle dependence on migrated implementation.

    #[test]
    fn test_sqr_n_basecase_single_limb() {
        // 3^2 = 9
        let up: [MpiLimb; 1] = [3];
        let mut prod: [MpiLimb; 2] = [0; 2];
        unsafe {
            mpih_sqr_n_basecase(prod.as_mut_ptr(), up.as_ptr() as *mut MpiLimb, 1);
        }
        assert_eq!(prod[0], 9);
        assert_eq!(prod[1], 0);
    }

    #[test]
    fn test_sqr_n_basecase_two_limbs() {
        // (1 + B)^2 = 1 + 2*B + B^2, where B = 2^(bits_per_limb)
        // limbs [1,1] => product [1,2,1,0]
        let up: [MpiLimb; 2] = [1, 1];
        let mut prod: [MpiLimb; 4] = [0; 4];
        unsafe {
            mpih_sqr_n_basecase(prod.as_mut_ptr(), up.as_ptr() as *mut MpiLimb, 2);
        }
        assert_eq!(prod[0], 1);
        assert_eq!(prod[1], 2);
        assert_eq!(prod[2], 1);
        assert_eq!(prod[3], 0);
    }

    #[test]
    fn test_mpihelp_mul_small() {
        // (1 + B) * (2 + 3*B) = 2 + 5*B + 3*B^2
        // up=[1,1], vp=[2,3] => [2,5,3,0]
        let up: [MpiLimb; 2] = [1, 1];
        let vp: [MpiLimb; 2] = [2, 3];
        let mut prod: [MpiLimb; 4] = [0; 4];
        let mut hi: MpiLimb = 0xDEAD;
        let rc = unsafe {
            mpihelp_mul(
                prod.as_mut_ptr(),
                up.as_ptr() as *mut MpiLimb,
                2,
                vp.as_ptr() as *mut MpiLimb,
                2,
                &mut hi as *mut MpiLimb,
            )
        };
        assert_eq!(rc, 0);
        assert_eq!(prod[0], 2);
        assert_eq!(prod[1], 5);
        assert_eq!(prod[2], 3);
        assert_eq!(prod[3], 0);
        assert_eq!(hi, 0);
    }

    #[test]
    fn test_mpihelp_mul_vsize_zero() {
        let up: [MpiLimb; 1] = [7];
        let vp: [MpiLimb; 1] = [0];
        let mut prod: [MpiLimb; 2] = [0xAA; 2];
        let mut hi: MpiLimb = 0xDEAD;
        let rc = unsafe {
            mpihelp_mul(
                prod.as_mut_ptr(),
                up.as_ptr() as *mut MpiLimb,
                1,
                vp.as_ptr() as *mut MpiLimb,
                0,
                &mut hi as *mut MpiLimb,
            )
        };
        assert_eq!(rc, 0);
        assert_eq!(hi, 0);
    }

    #[test]
    fn test_mpihelp_mul_with_carry() {
        // All-ones limb squared: (B-1)^2 = B^2 - 2B + 1 => [1, B-2, 0, 0] in 2-limb? no.
        // For one limb: up=[B-1], vp=[B-1], usize=1,vsize=1 => product 2 limbs.
        // (2^n - 1)^2 = 2^(2n) - 2^(n+1) + 1 = (B-2)*B + 1, with high carry 0 in 2-limb result?
        // Actually: (B-1)*(B-1) = B^2 - 2B + 1. In two limbs that's [1, B-2] and top limb 0.
        let all_ones: MpiLimb = !0 as MpiLimb;
        let up: [MpiLimb; 1] = [all_ones];
        let vp: [MpiLimb; 1] = [all_ones];
        let mut prod: [MpiLimb; 2] = [0; 2];
        let mut hi: MpiLimb = 0xDEAD;
        let rc = unsafe {
            mpihelp_mul(
                prod.as_mut_ptr(),
                up.as_ptr() as *mut MpiLimb,
                1,
                vp.as_ptr() as *mut MpiLimb,
                1,
                &mut hi as *mut MpiLimb,
            )
        };
        assert_eq!(rc, 0);
        assert_eq!(prod[0], 1);
        assert_eq!(prod[1], all_ones.wrapping_sub(1)); // B-2
        assert_eq!(hi, all_ones.wrapping_sub(1));
    }

    #[test]
    fn test_mpih_sqr_n_small_even() {
        // size=2 < KARATSUBA_THRESHOLD goes through basecase path when called via recurse;
        // direct mpih_sqr_n handles odd/even. size=2 is even.
        let up: [MpiLimb; 2] = [3, 4];
        // value = 3 + 4*B
        // square = 9 + 24*B + 16*B^2 => limbs [9, 24, 16, 0]
        let mut prod: [MpiLimb; 4] = [0; 4];
        let mut tspace: [MpiLimb; 4] = [0; 4];
        unsafe {
            mpih_sqr_n(
                prod.as_mut_ptr(),
                up.as_ptr() as *mut MpiLimb,
                2,
                tspace.as_mut_ptr(),
            );
        }
        assert_eq!(prod[0], 9);
        assert_eq!(prod[1], 24);
        assert_eq!(prod[2], 16);
        assert_eq!(prod[3], 0);
    }

    #[test]
    fn test_release_zeroed_ctx() {
        // Matches memset-zeroed ctx release path (no allocations).
        let mut ctx: karatsuba_ctx = unsafe { core::mem::zeroed() };
        unsafe {
            mpihelp_release_karatsuba_ctx(&mut ctx as *mut karatsuba_ctx);
        }
        // No crash/panic; pointers remain null.
        assert!(ctx.tspace.is_null());
        assert!(ctx.tp.is_null());
        assert!(ctx.next.is_null());
    }

    fn oracle_add_at(out: &mut [MpiLimb; 96], mut pos: usize, val: MpiLimb) {
        let (sum, mut carry) = out[pos].overflowing_add(val);
        out[pos] = sum;
        pos += 1;
        while carry {
            let (next, next_carry) = out[pos].overflowing_add(1);
            out[pos] = next;
            carry = next_carry;
            pos += 1;
        }
    }

    fn oracle_mul(up: &[MpiLimb], vp: &[MpiLimb]) -> [MpiLimb; 96] {
        let mut out = [0 as MpiLimb; 96];
        let width = MpiLimb::BITS as usize;
        for (vi, v_limb) in vp.iter().enumerate() {
            for bit in 0..width {
                if ((*v_limb) >> bit) & 1 == 0 {
                    continue;
                }
                for (ui, u_limb) in up.iter().enumerate() {
                    let low = (*u_limb) << bit;
                    let high = if bit == 0 {
                        0
                    } else {
                        (*u_limb) >> (width - bit)
                    };
                    oracle_add_at(&mut out, vi + ui, low);
                    if high != 0 {
                        oracle_add_at(&mut out, vi + ui + 1, high);
                    }
                }
            }
        }
        out
    }

    fn patterned_limb(index: usize, seed: MpiLimb) -> MpiLimb {
        let mut x = seed.wrapping_add(index as MpiLimb).wrapping_add(1);
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        if index % 7 == 0 {
            !0 as MpiLimb
        } else if index % 5 == 0 {
            (1 as MpiLimb) << (MpiLimb::BITS - 1)
        } else {
            x | 1
        }
    }

    #[test]
    fn test_karatsuba_recursive_multiplication() {
        const USIZE: usize = 56;
        const VSIZE: usize = 19;
        const OUTSIZE: usize = USIZE + VSIZE;
        let mut up = [0 as MpiLimb; USIZE];
        let mut vp = [0 as MpiLimb; VSIZE];
        for i in 0..USIZE {
            up[i] = patterned_limb(i, 0x1234_5678 as MpiLimb);
        }
        for i in 0..VSIZE {
            vp[i] = patterned_limb(i, 0x1357_9bdf as MpiLimb);
        }
        up[USIZE - 1] |= (1 as MpiLimb) << (MpiLimb::BITS - 1);
        vp[VSIZE - 1] |= (1 as MpiLimb) << (MpiLimb::BITS - 1);

        let oracle = oracle_mul(&up, &vp);
        let mut prod = [0 as MpiLimb; OUTSIZE];
        let mut hi = 0 as MpiLimb;
        let rc = unsafe {
            mpihelp_mul(
                prod.as_mut_ptr(),
                up.as_ptr() as *mut MpiLimb,
                USIZE as MpiSize,
                vp.as_ptr() as *mut MpiLimb,
                VSIZE as MpiSize,
                &mut hi as *mut MpiLimb,
            )
        };
        assert_eq!(rc, 0);
        for i in 0..OUTSIZE {
            assert_eq!(prod[i], oracle[i]);
        }
        assert_eq!(hi, oracle[OUTSIZE - 1]);
    }

    #[test]
    fn test_karatsuba_square() {
        const SIZE: usize = 19;
        const OUTSIZE: usize = SIZE * 2;
        let mut up = [0 as MpiLimb; SIZE];
        for i in 0..SIZE {
            up[i] = patterned_limb(i, 0x2468_ace0 as MpiLimb);
        }
        up[SIZE - 1] |= (1 as MpiLimb) << (MpiLimb::BITS - 1);

        let oracle = oracle_mul(&up, &up);
        let mut prod = [0 as MpiLimb; OUTSIZE];
        let mut tspace = [0 as MpiLimb; 64];
        unsafe {
            mpih_sqr_n(
                prod.as_mut_ptr(),
                up.as_ptr() as *mut MpiLimb,
                SIZE as MpiSize,
                tspace.as_mut_ptr(),
            );
        }
        for i in 0..OUTSIZE {
            assert_eq!(prod[i], oracle[i]);
        }
    }
}
