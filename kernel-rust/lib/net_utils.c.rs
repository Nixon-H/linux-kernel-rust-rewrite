// SPDX-License-Identifier: GPL-2.0-only
//! Source-level Rust implementation of lib/net_utils.c.

#![allow(missing_docs)]
#![allow(unsafe_op_in_unsafe_fn)]

use core::ffi::{c_char, c_int};

const MAC_ADDR_STR_LEN: usize = 17;
const ETH_ALEN: usize = 6;

extern "C" {
    fn strnlen(s: *const c_char, maxlen: usize) -> usize;
    fn hex_to_bin(ch: c_int) -> c_int;
    static _ctype: [u8; 0];
}

unsafe fn isxdigit(c: u8) -> bool {
    let p = _ctype.as_ptr().add(c as usize);
    (*p & 0x44) != 0
}

#[no_mangle]
pub unsafe extern "C" fn mac_pton(s: *const c_char, mac: *mut u8) -> bool {
    if strnlen(s, MAC_ADDR_STR_LEN) < MAC_ADDR_STR_LEN {
        return false;
    }
    let mut i: usize = 0;
    while i < ETH_ALEN {
        let base = i.wrapping_mul(3);
        let c0 = *s.add(base) as u8;
        let c1 = *s.add(base.wrapping_add(1)) as u8;
        if !isxdigit(c0) || !isxdigit(c1) {
            return false;
        }
        if i != ETH_ALEN - 1 && *s.add(base.wrapping_add(2)) as u8 != b':' {
            return false;
        }
        i = i.wrapping_add(1);
    }
    i = 0;
    while i < ETH_ALEN {
        let base = i.wrapping_mul(3);
        let hi = hex_to_bin(*s.add(base) as c_int) as u8;
        let lo = hex_to_bin(*s.add(base.wrapping_add(1)) as c_int) as u8;
        *mac.add(i) = (hi << 4) | lo;
        i = i.wrapping_add(1);
    }
    true
}

kernel::export_c_symbol_gpl!(mac_pton);
