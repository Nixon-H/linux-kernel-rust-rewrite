// SPDX-License-Identifier: GPL-2.0-only
//! Source-level Rust implementation of lib/crc/crc4.c.

#![allow(missing_docs)]
#![allow(improper_ctypes)]
#![allow(unsafe_op_in_unsafe_fn)]

use core::ffi::c_int;
use kernel::prelude::*;

const CRC4_TAB: [u8; 16] = [
    0x0, 0x7, 0xe, 0x9, 0xb, 0xc, 0x5, 0x2, 0x1, 0x6, 0xf, 0x8, 0xa, 0xd, 0x4, 0x3,
];

#[no_mangle]
pub unsafe extern "C" fn crc4(mut c: u8, mut x: u64, mut bits: c_int) -> u8 {
    x &= if bits == 64 {
        u64::MAX
    } else {
        1u64.wrapping_shl(bits as u32).wrapping_sub(1)
    };
    bits = (bits.wrapping_add(3)) & !0x3;
    let mut i: c_int = bits.wrapping_sub(4);
    while i >= 0 {
        let idx = ((c ^ ((x.wrapping_shr(i as u32)) & 0xf) as u8) & 0xf) as usize;
        c = CRC4_TAB[idx];
        i = i.wrapping_sub(4);
    }
    c
}

kernel::export_c_symbol_gpl!(crc4);

struct Crc4Module;

impl kernel::Module for Crc4Module {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(Self)
    }
}

module! {
    type: Crc4Module,
    name: "crc4",
    authors: ["Linux kernel contributors", "Linux Rust migration contributors"],
    description: "CRC4 calculations implemented in Rust",
    license: "GPL",
}
