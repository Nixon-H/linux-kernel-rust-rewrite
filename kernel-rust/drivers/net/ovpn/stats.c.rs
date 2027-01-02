// SPDX-License-Identifier: GPL-2.0
//! Source-level Rust implementation of drivers/net/ovpn/stats.c.

#![allow(missing_docs)]
#![allow(unsafe_op_in_unsafe_fn)]

use core::sync::atomic::{AtomicI64, Ordering};

#[repr(C)]
pub struct OvpnPeerStats {
    rx_bytes: AtomicI64,
    rx_packets: AtomicI64,
    tx_bytes: AtomicI64,
    tx_packets: AtomicI64,
}

#[no_mangle]
pub unsafe extern "C" fn ovpn_peer_stats_init(ps: *mut OvpnPeerStats) {
    let ps = &*ps;
    ps.rx_bytes.store(0, Ordering::Relaxed);
    ps.rx_packets.store(0, Ordering::Relaxed);
    ps.tx_bytes.store(0, Ordering::Relaxed);
    ps.tx_packets.store(0, Ordering::Relaxed);
}
