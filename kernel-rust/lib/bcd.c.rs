// SPDX-License-Identifier: GPL-2.0
//! Source-level Rust implementation of lib/bcd.c.

#![allow(missing_docs)]
#![allow(improper_ctypes)]
#![allow(unsafe_op_in_unsafe_fn)]

#[no_mangle]
pub unsafe extern "C" fn _bcd2bin(val: u8) -> u32 {
    ((val & 0x0f) as u32).wrapping_add(((val >> 4) as u32).wrapping_mul(10))
}

#[no_mangle]
pub unsafe extern "C" fn _bin2bcd(val: u32) -> u8 {
    let t = val.wrapping_mul(103) >> 10;
    ((t << 4) | val.wrapping_sub(t.wrapping_mul(10))) as u8
}

kernel::export_c_symbol!(_bcd2bin);
kernel::export_c_symbol!(_bin2bcd);
