// SPDX-License-Identifier: GPL-2.0-or-later
//! Source-level Rust implementation of drivers/clk/mxs/clk.c.

#![allow(missing_docs)]
#![allow(improper_ctypes)]
#![allow(unsafe_op_in_unsafe_fn)]

use core::ffi::c_void;
use core::ptr;
use kernel::bindings;
use kernel::ffi::c_int;

#[repr(C, align(4))]
pub struct MxsLock([u8; 4]);

#[no_mangle]
pub static mut mxs_lock: MxsLock = MxsLock([0; 4]);

#[no_mangle]
pub unsafe extern "C" fn mxs_clk_wait(reg: *mut c_void, shift: u8) -> c_int {
    let timeout = ptr::read_volatile(ptr::addr_of!(bindings::jiffies)).wrapping_add(3);
    let mask = 1u32.wrapping_shl(shift as u32);
    loop {
        let value = ptr::read_volatile(reg as *const u32);
        if (value & mask) == 0 {
            return 0;
        }
        let now = ptr::read_volatile(ptr::addr_of!(bindings::jiffies));
        if (timeout as i64).wrapping_sub(now as i64) < 0 {
            return -110;
        }
    }
}
