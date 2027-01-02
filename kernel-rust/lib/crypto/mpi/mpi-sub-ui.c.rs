// SPDX-License-Identifier: GPL-2.0-or-later
//! Source-level Rust implementation of lib/crypto/mpi/mpi-sub-ui.c.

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
    fn mpi_normalize(a: *mut GcryMpi);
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

#[no_mangle]
pub unsafe extern "C" fn mpi_sub_ui(w: *mut GcryMpi, u: *mut GcryMpi, vval: c_ulong) -> c_int {
    if (*u).nlimbs == 0 {
        if mpi_resize(w, 1) < 0 {
            return -12;
        }
        *(*w).d = vval;
        (*w).nlimbs = (vval != 0) as c_int;
        (*w).sign = (vval != 0) as c_int;
        return 0;
    }
    if mpi_resize(w, ((*u).nlimbs as c_uint).wrapping_add(1)) != 0 {
        return -12;
    }
    if (*u).sign != 0 {
        let cy = mpihelp_add_1((*w).d, (*u).d, (*u).nlimbs, vval);
        *(*w).d.offset((*u).nlimbs as isize) = cy;
        (*w).nlimbs = (*u).nlimbs.wrapping_add(cy as c_int);
        (*w).sign = 1;
    } else if (*u).nlimbs == 1 && *(*u).d < vval {
        *(*w).d = vval.wrapping_sub(*(*u).d);
        (*w).nlimbs = 1;
        (*w).sign = 1;
    } else {
        mpihelp_sub_1((*w).d, (*u).d, (*u).nlimbs, vval);
        let zero = (*(*w).d.offset((*u).nlimbs.wrapping_sub(1) as isize) == 0) as c_int;
        (*w).nlimbs = (*u).nlimbs.wrapping_sub(zero);
        (*w).sign = 0;
    }
    mpi_normalize(w);
    0
}

kernel::export_c_symbol_gpl!(mpi_sub_ui);
