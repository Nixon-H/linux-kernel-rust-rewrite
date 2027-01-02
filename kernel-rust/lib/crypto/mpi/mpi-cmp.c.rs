// SPDX-License-Identifier: GPL-2.0-or-later
//! Source-level Rust implementation of lib/crypto/mpi/mpi-cmp.c.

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
    fn mpi_normalize(a: *mut GcryMpi);
    fn mpihelp_cmp(op1_ptr: *const c_ulong, op2_ptr: *const c_ulong, size: c_int) -> c_int;
}

#[no_mangle]
pub unsafe extern "C" fn mpi_cmp_ui(u: *mut GcryMpi, v: c_ulong) -> c_int {
    let limb = v;
    mpi_normalize(u);
    if (*u).nlimbs == 0 {
        return if v == 0 { 0 } else { -1 };
    }
    if (*u).sign != 0 {
        return -1;
    }
    if (*u).nlimbs > 1 {
        return 1;
    }
    let value = *(*u).d;
    if value == limb {
        0
    } else if value > limb {
        1
    } else {
        -1
    }
}

#[no_mangle]
pub unsafe extern "C" fn mpi_cmp(u: *mut GcryMpi, v: *mut GcryMpi) -> c_int {
    mpi_normalize(u);
    mpi_normalize(v);
    let usize_ = (*u).nlimbs;
    let vsize = (*v).nlimbs;
    if (*u).sign == 0 && (*v).sign != 0 {
        return 1;
    }
    if (*u).sign != 0 && (*v).sign == 0 {
        return -1;
    }
    if usize_ != vsize && (*u).sign == 0 && (*v).sign == 0 {
        return usize_.wrapping_sub(vsize);
    }
    if usize_ != vsize && (*u).sign != 0 && (*v).sign != 0 {
        return vsize.wrapping_sub(usize_);
    }
    if usize_ == 0 {
        return 0;
    }
    let cmp = mpihelp_cmp((*u).d, (*v).d, usize_);
    if (*u).sign != 0 {
        cmp.wrapping_neg()
    } else {
        cmp
    }
}

kernel::export_c_symbol_gpl!(mpi_cmp_ui);
kernel::export_c_symbol_gpl!(mpi_cmp);
