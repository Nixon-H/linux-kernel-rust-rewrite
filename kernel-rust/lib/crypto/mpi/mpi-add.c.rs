// SPDX-License-Identifier: GPL-2.0-or-later
//! Source-level Rust implementation of lib/crypto/mpi/mpi-add.c.

#![allow(missing_docs)]
#![allow(unsafe_op_in_unsafe_fn)]

use kernel::ffi::{c_int, c_uint, c_ulong};

#[repr(C)]
pub struct GcryMpi {
    alloced: c_int,
    nlimbs: c_int,
    nbits: c_int,
    sign: c_int,
    flags: c_uint,
    _pad: c_uint,
    d: *mut c_ulong,
}

extern "C" {
    fn mpi_resize(a: *mut GcryMpi, nlimbs: c_uint) -> c_int;
    fn mpi_copy(a: *mut GcryMpi) -> *mut GcryMpi;
    fn mpi_free(a: *mut GcryMpi);
    fn mpi_mod(rem: *mut GcryMpi, dividend: *mut GcryMpi, divisor: *mut GcryMpi) -> c_int;
    fn mpihelp_add_n(
        res_ptr: *mut c_ulong,
        s1_ptr: *const c_ulong,
        s2_ptr: *const c_ulong,
        size: c_int,
    ) -> c_ulong;
    fn mpihelp_sub_n(
        res_ptr: *mut c_ulong,
        s1_ptr: *const c_ulong,
        s2_ptr: *const c_ulong,
        size: c_int,
    ) -> c_ulong;
    fn mpihelp_cmp(op1_ptr: *const c_ulong, op2_ptr: *const c_ulong, size: c_int) -> c_int;
}

unsafe fn mpihelp_add_1(
    mut res_ptr: *mut c_ulong,
    mut s1_ptr: *const c_ulong,
    mut s1_size: c_int,
    mut s2_limb: c_ulong,
) -> c_ulong {
    let x = *s1_ptr;
    s1_ptr = s1_ptr.offset(1);
    s2_limb = s2_limb.wrapping_add(x);
    *res_ptr = s2_limb;
    res_ptr = res_ptr.offset(1);
    if s2_limb < x {
        while {
            s1_size = s1_size.wrapping_sub(1);
            s1_size != 0
        } {
            let x = (*s1_ptr).wrapping_add(1);
            s1_ptr = s1_ptr.offset(1);
            *res_ptr = x;
            res_ptr = res_ptr.offset(1);
            if x != 0 {
                break;
            }
        }
        if s1_size == 0 {
            return 1;
        }
    }
    if res_ptr != s1_ptr as *mut c_ulong {
        let mut i: c_int = 0;
        while i < s1_size.wrapping_sub(1) {
            *res_ptr.offset(i as isize) = *s1_ptr.offset(i as isize);
            i = i.wrapping_add(1);
        }
    }
    0
}

unsafe fn mpihelp_sub_1(
    mut res_ptr: *mut c_ulong,
    mut s1_ptr: *const c_ulong,
    mut s1_size: c_int,
    s2_limb: c_ulong,
) -> c_ulong {
    let x = *s1_ptr;
    s1_ptr = s1_ptr.offset(1);
    let s2_limb = x.wrapping_sub(s2_limb);
    *res_ptr = s2_limb;
    res_ptr = res_ptr.offset(1);
    if s2_limb > x {
        while {
            s1_size = s1_size.wrapping_sub(1);
            s1_size != 0
        } {
            let x = *s1_ptr;
            s1_ptr = s1_ptr.offset(1);
            *res_ptr = x.wrapping_sub(1);
            res_ptr = res_ptr.offset(1);
            if x != 0 {
                break;
            }
        }
        if s1_size == 0 {
            return 1;
        }
    }
    if res_ptr != s1_ptr as *mut c_ulong {
        let mut i: c_int = 0;
        while i < s1_size.wrapping_sub(1) {
            *res_ptr.offset(i as isize) = *s1_ptr.offset(i as isize);
            i = i.wrapping_add(1);
        }
    }
    0
}

unsafe fn mpihelp_add(
    res_ptr: *mut c_ulong,
    s1_ptr: *const c_ulong,
    s1_size: c_int,
    s2_ptr: *const c_ulong,
    s2_size: c_int,
) -> c_ulong {
    let mut cy: c_ulong = 0;
    if s2_size != 0 {
        cy = mpihelp_add_n(res_ptr, s1_ptr, s2_ptr, s2_size);
    }
    if s1_size.wrapping_sub(s2_size) != 0 {
        cy = mpihelp_add_1(
            res_ptr.offset(s2_size as isize),
            s1_ptr.offset(s2_size as isize),
            s1_size.wrapping_sub(s2_size),
            cy,
        );
    }
    cy
}

unsafe fn mpihelp_sub(
    res_ptr: *mut c_ulong,
    s1_ptr: *const c_ulong,
    s1_size: c_int,
    s2_ptr: *const c_ulong,
    s2_size: c_int,
) -> c_ulong {
    let mut cy: c_ulong = 0;
    if s2_size != 0 {
        cy = mpihelp_sub_n(res_ptr, s1_ptr, s2_ptr, s2_size);
    }
    if s1_size.wrapping_sub(s2_size) != 0 {
        cy = mpihelp_sub_1(
            res_ptr.offset(s2_size as isize),
            s1_ptr.offset(s2_size as isize),
            s1_size.wrapping_sub(s2_size),
            cy,
        );
    }
    cy
}

unsafe fn resize_if_needed(w: *mut GcryMpi, b: c_uint) -> c_int {
    if ((*w).alloced as c_uint) < b {
        mpi_resize(w, b)
    } else {
        0
    }
}

unsafe fn normalize(wp: *mut c_ulong, mut size: c_int) -> c_int {
    while size != 0 && *wp.offset(size.wrapping_sub(1) as isize) == 0 {
        size = size.wrapping_sub(1);
    }
    size
}

#[no_mangle]
pub unsafe extern "C" fn mpi_add(
    w: *mut GcryMpi,
    u: *mut GcryMpi,
    v: *mut GcryMpi,
) -> c_int {
    let up: *mut c_ulong;
    let vp: *mut c_ulong;
    let usize_: c_int;
    let vsize: c_int;
    let usign: c_int;
    let vsign: c_int;
    let mut wsize: c_int;
    if (*u).nlimbs < (*v).nlimbs {
        usize_ = (*v).nlimbs;
        usign = (*v).sign;
        vsize = (*u).nlimbs;
        vsign = (*u).sign;
        wsize = usize_.wrapping_add(1);
        let err = resize_if_needed(w, wsize as c_uint);
        if err != 0 {
            return err;
        }
        up = (*v).d;
        vp = (*u).d;
    } else {
        usize_ = (*u).nlimbs;
        usign = (*u).sign;
        vsize = (*v).nlimbs;
        vsign = (*v).sign;
        wsize = usize_.wrapping_add(1);
        let err = resize_if_needed(w, wsize as c_uint);
        if err != 0 {
            return err;
        }
        up = (*u).d;
        vp = (*v).d;
    }
    let wp = (*w).d;
    let mut wsign: c_int = 0;
    if vsize == 0 {
        let mut i: c_int = 0;
        while i < usize_ {
            *wp.offset(i as isize) = *up.offset(i as isize);
            i = i.wrapping_add(1);
        }
        wsize = usize_;
        wsign = usign;
    } else if usign != vsign {
        if usize_ != vsize {
            mpihelp_sub(wp, up, usize_, vp, vsize);
            wsize = normalize(wp, usize_);
            wsign = usign;
        } else if mpihelp_cmp(up, vp, usize_) < 0 {
            mpihelp_sub_n(wp, vp, up, usize_);
            wsize = normalize(wp, usize_);
            if usign == 0 {
                wsign = 1;
            }
        } else {
            mpihelp_sub_n(wp, up, vp, usize_);
            wsize = normalize(wp, usize_);
            if usign != 0 {
                wsign = 1;
            }
        }
    } else {
        let cy = mpihelp_add(wp, up, usize_, vp, vsize);
        *wp.offset(usize_ as isize) = cy;
        wsize = usize_.wrapping_add(cy as c_int);
        if usign != 0 {
            wsign = 1;
        }
    }
    (*w).nlimbs = wsize;
    (*w).sign = wsign;
    0
}

#[no_mangle]
pub unsafe extern "C" fn mpi_sub(
    w: *mut GcryMpi,
    u: *mut GcryMpi,
    v: *mut GcryMpi,
) -> c_int {
    let vv = mpi_copy(v);
    if vv.is_null() {
        return -12;
    }
    (*vv).sign = if (*vv).sign == 0 { 1 } else { 0 };
    let err = mpi_add(w, u, vv);
    mpi_free(vv);
    err
}

#[no_mangle]
pub unsafe extern "C" fn mpi_addm(
    w: *mut GcryMpi,
    u: *mut GcryMpi,
    v: *mut GcryMpi,
    m: *mut GcryMpi,
) -> c_int {
    let r = mpi_add(w, u, v);
    if r != 0 {
        r
    } else {
        mpi_mod(w, w, m)
    }
}

#[no_mangle]
pub unsafe extern "C" fn mpi_subm(
    w: *mut GcryMpi,
    u: *mut GcryMpi,
    v: *mut GcryMpi,
    m: *mut GcryMpi,
) -> c_int {
    let r = mpi_sub(w, u, v);
    if r != 0 {
        r
    } else {
        mpi_mod(w, w, m)
    }
}

kernel::export_c_symbol_gpl!(mpi_add);
kernel::export_c_symbol_gpl!(mpi_sub);
kernel::export_c_symbol_gpl!(mpi_addm);
kernel::export_c_symbol_gpl!(mpi_subm);
