// SPDX-License-Identifier: GPL-2.0
//! Source-level Rust implementation of net/atm/atm_misc.c.

#![allow(missing_docs)]
#![allow(unsafe_op_in_unsafe_fn)]

use core::sync::atomic::{AtomicI32, Ordering};

#[repr(C)]
pub struct AtmVccStats {
    _reserved: [u8; 0x10],
    rx_drop: AtomicI32,
}

#[repr(C)]
pub struct AtmVcc {
    _vcc: [u8; 0x150],
    sk_rmem_alloc: AtomicI32,
    _after_rmem: [u8; 0x30],
    sk_rcvbuf: i32,
    _before_stats: [u8; 0x4f0],
    stats: *const AtmVccStats,
}

#[no_mangle]
pub unsafe extern "C" fn atm_charge(vcc: *mut AtmVcc, truesize: i32) -> i32 {
    let vcc = &*vcc;
    vcc.sk_rmem_alloc.fetch_add(truesize, Ordering::Relaxed);
    if vcc.sk_rmem_alloc.load(Ordering::Relaxed) <= vcc.sk_rcvbuf {
        return 1;
    }
    vcc.sk_rmem_alloc.fetch_sub(truesize, Ordering::Relaxed);
    let stats = &*vcc.stats;
    stats.rx_drop.fetch_add(1, Ordering::Relaxed);
    0
}

kernel::export_c_symbol_gpl!(atm_charge);
