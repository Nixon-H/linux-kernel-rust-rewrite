// SPDX-License-Identifier: GPL-2.0-only
//! Source-level Rust implementation of drivers/clk/spear/clk.c.

#![allow(missing_docs)]
#![allow(improper_ctypes)]
#![allow(unsafe_op_in_unsafe_fn)]

use core::ffi::c_void;
use kernel::ffi::{c_int, c_ulong};

type ClkCalcRate = Option<unsafe extern "C" fn(*mut c_void, c_ulong, c_int) -> c_ulong>;

#[no_mangle]
pub unsafe extern "C" fn clk_round_rate_index(
    hw: *mut c_void,
    drate: c_ulong,
    parent_rate: c_ulong,
    calc_rate: ClkCalcRate,
    rtbl_cnt: u8,
    index: *mut c_int,
) -> c_ulong {
    let mut rate: c_ulong = 0;
    *index = 0;
    while *index < rtbl_cnt as c_int {
        let prev_rate = rate;
        if let Some(calc) = calc_rate {
            rate = calc(hw, parent_rate, *index);
        } else {
            break;
        }
        if drate < rate {
            if *index != 0 {
                rate = prev_rate;
                *index = (*index).wrapping_sub(1);
            }
            break;
        }
        *index = (*index).wrapping_add(1);
    }
    if *index == rtbl_cnt as c_int {
        *index = (*index).wrapping_sub(1);
    }
    rate
}
