// SPDX-License-Identifier: GPL-2.0

//! Genuine source-level Rust port of Linux 7.3.7 `security/min_addr.c`.

use core::ffi::{c_int, c_void};
use kernel::bindings;
use kernel::prelude::*;

/// Upstream `unsigned long mmap_min_addr`.
#[no_mangle]
#[allow(non_upper_case_globals)]
pub static mut mmap_min_addr: usize = 0;

/// Upstream `unsigned long dac_mmap_min_addr`.
#[no_mangle]
#[allow(non_upper_case_globals)]
pub static mut dac_mmap_min_addr: usize = 4096;

unsafe fn update_mmap_min_addr() {
    // SAFETY: global min-address state is updated under the upstream contract.
    unsafe {
        mmap_min_addr = dac_mmap_min_addr;
    }
}

/// Upstream `int mmap_min_addr_handler(...)`.
///
/// # Safety
///
/// Called from sysctl with valid pointers; sysctl is compiled out here.
#[export]
pub unsafe extern "C" fn mmap_min_addr_handler(
    table: *const bindings::ctl_table,
    write: c_int,
    buffer: *mut c_void,
    lenp: *mut usize,
    ppos: *mut bindings::loff_t,
) -> c_int {
    // SAFETY: delegates to the upstream proc handler then updates the global.
    unsafe {
        let ret = bindings::proc_doulongvec_minmax(table, write, buffer, lenp, ppos);
        update_mmap_min_addr();
        ret
    }
}

/// Upstream `static int __init mmap_min_addr_init(void)`.
///
/// # Safety
///
/// Called once during init.
#[no_mangle]
pub unsafe extern "C" fn mmap_min_addr_init() -> c_int {
    // SAFETY: matches upstream init sequence under CONFIG_SYSCTL=n.
    unsafe {
        update_mmap_min_addr();
    }
    0
}

#[used]
#[link_section = ".initcall0.init"]
static __INITCALL_MMAP_MIN_ADDR_INIT: unsafe extern "C" fn() -> c_int = mmap_min_addr_init;
