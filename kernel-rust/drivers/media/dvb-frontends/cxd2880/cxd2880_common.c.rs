// SPDX-License-Identifier: GPL-2.0
//! Source-level Rust implementation of drivers/media/dvb-frontends/cxd2880/cxd2880_common.c.

#![allow(missing_docs)]
#![allow(unsafe_op_in_unsafe_fn)]

#[no_mangle]
pub unsafe extern "C" fn cxd2880_convert2s_complement(value: u32, bitlen: u32) -> i32 {
    if bitlen == 0 || bitlen >= 32 {
        return value as i32;
    }
    if value & (1u32 << (bitlen - 1)) != 0 {
        (u32::MAX << bitlen | value) as i32
    } else {
        ((1u32 << bitlen) - 1 & value) as i32
    }
}
