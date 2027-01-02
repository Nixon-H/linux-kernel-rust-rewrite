// SPDX-License-Identifier: GPL-2.0
//! Source-level Rust implementation of drivers/media/dvb-frontends/cxd2880/cxd2880_integ.c.

#![allow(missing_docs)]
#![allow(unsafe_op_in_unsafe_fn)]

use core::ffi::{c_int, c_uint};
use core::sync::atomic::{AtomicI32, Ordering};

unsafe extern "C" {
    fn cxd2880_tnrdmd_init1(tnr_dmd: *mut Cxd2880Tnrdmd) -> c_int;
    fn cxd2880_tnrdmd_check_internal_cpu_status(
        tnr_dmd: *mut Cxd2880Tnrdmd,
        cpu_task_completed: *mut u8,
    ) -> c_int;
    fn cxd2880_tnrdmd_init2(tnr_dmd: *mut Cxd2880Tnrdmd) -> c_int;
    fn ktime_get() -> i64;
    fn usleep_range_state(min: u64, max: u64, state: c_uint);
}

#[repr(C)]
pub struct Cxd2880Tnrdmd {
    _pad0: [u8; 0x424],
    cancel: AtomicI32,
}

#[no_mangle]
pub unsafe extern "C" fn cxd2880_integ_init(tnr_dmd: *mut Cxd2880Tnrdmd) -> c_int {
    let mut cpu_task_completed: u8 = 0;
    if tnr_dmd.is_null() {
        return -22;
    }
    let ret = cxd2880_tnrdmd_init1(tnr_dmd);
    if ret != 0 {
        return ret;
    }
    let start = ktime_get();
    loop {
        let ret = cxd2880_tnrdmd_check_internal_cpu_status(tnr_dmd, &mut cpu_task_completed);
        if ret != 0 {
            return ret;
        }
        if cpu_task_completed != 0 {
            break;
        }
        if ktime_get().wrapping_sub(start) / 1_000_000 > 500 {
            return -110;
        }
        usleep_range_state(10, 1010, 2);
    }
    cxd2880_tnrdmd_init2(tnr_dmd)
}

#[no_mangle]
pub unsafe extern "C" fn cxd2880_integ_cancel(tnr_dmd: *mut Cxd2880Tnrdmd) -> c_int {
    if tnr_dmd.is_null() {
        return -22;
    }
    (*tnr_dmd).cancel.store(1, Ordering::Relaxed);
    0
}

#[no_mangle]
pub unsafe extern "C" fn cxd2880_integ_check_cancellation(
    tnr_dmd: *mut Cxd2880Tnrdmd,
) -> c_int {
    if tnr_dmd.is_null() {
        return -22;
    }
    if (*tnr_dmd).cancel.load(Ordering::Relaxed) != 0 {
        return -125;
    }
    0
}
