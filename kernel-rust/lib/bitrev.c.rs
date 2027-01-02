// SPDX-License-Identifier: GPL-2.0-only
//! Source-level Rust implementation of lib/bitrev.c.

#![allow(missing_docs)]
#![allow(improper_ctypes)]
#![allow(unsafe_op_in_unsafe_fn)]

use kernel::prelude::*;

const fn reverse_byte(mut b: u8) -> u8 {
    let mut out = 0u8;
    let mut i = 0;
    while i < 8 {
        out = (out << 1) | (b & 1);
        b >>= 1;
        i += 1;
    }
    out
}

const fn build_table() -> [u8; 256] {
    let mut table = [0u8; 256];
    let mut i = 0;
    while i < 256 {
        table[i] = reverse_byte(i as u8);
        i += 1;
    }
    table
}

#[no_mangle]
pub static byte_rev_table: [u8; 256] = build_table();

kernel::export_c_symbol_gpl!(byte_rev_table);

struct BitrevModule;

impl kernel::Module for BitrevModule {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(Self)
    }
}

module! {
    type: BitrevModule,
    name: "bitrev",
    authors: ["Akinobu Mita <akinobu.mita@gmail.com>"],
    description: "Bit ordering reversal functions",
    license: "GPL",
}
