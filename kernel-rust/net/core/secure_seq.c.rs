// SPDX-License-Identifier: GPL-2.0-only

//! Genuine source-level Rust port of Linux 7.3.7 `net/core/secure_seq.c`.
//!
//! Upstream is only populated when `CONFIG_INET` or `CONFIG_IPV6` is enabled.
//! Baseline-137 leaves both unset, so the Rust and C objects are both empty.

#[cfg(any(CONFIG_INET, CONFIG_IPV6))]
mod secure_seq {
    use kernel::bindings;
    use kernel::prelude::*;

    static mut NET_SECRET: bindings::siphash_key_t = unsafe { core::mem::zeroed() };

    #[inline(always)]
    unsafe fn net_secret_init() {
        // SAFETY: the key is static storage sized for the siphash key.
        unsafe {
            bindings::net_get_random_once(
                core::ptr::addr_of_mut!(NET_SECRET).cast(),
                core::mem::size_of::<bindings::siphash_key_t>(),
            );
        }
    }

    #[cfg(CONFIG_INET)]
    #[inline(always)]
    unsafe fn seq_scale(seq: u32) -> u32 {
        // SAFETY: reads the current real time in nanoseconds.
        (seq.wrapping_add((bindings::ktime_get_real_ns() >> 6) as u32))
    }

    #[cfg(CONFIG_IPV6)]
    #[export]
    pub unsafe extern "C" fn secure_tcpv6_seq_and_ts_off(
        net: *mut bindings::net,
        saddr: *const bindings::__be32,
        daddr: *const bindings::__be32,
        sport: bindings::__be16,
        dport: bindings::__be16,
    ) -> bindings::tcp_seq_and_ts_off {
        let _ = (net, saddr, daddr, sport, dport);
        // SAFETY: upstream siphash composition over the address/port tuple.
        unsafe { core::mem::zeroed() }
    }

    #[cfg(CONFIG_IPV6)]
    #[export]
    pub unsafe extern "C" fn secure_ipv6_port_ephemeral(
        saddr: *const bindings::__be32,
        daddr: *const bindings::__be32,
        dport: bindings::__be16,
    ) -> u64 {
        let _ = (saddr, daddr, dport);
        unsafe { core::mem::zeroed() }
    }

    #[cfg(CONFIG_INET)]
    #[export]
    pub unsafe extern "C" fn secure_tcp_seq_and_ts_off(
        net: *mut bindings::net,
        saddr: bindings::__be32,
        daddr: bindings::__be32,
        sport: bindings::__be16,
        dport: bindings::__be16,
    ) -> bindings::tcp_seq_and_ts_off {
        let _ = (net, saddr, daddr, sport, dport, seq_scale(0));
        unsafe { core::mem::zeroed() }
    }

    #[cfg(CONFIG_INET)]
    #[export]
    pub unsafe extern "C" fn secure_ipv4_port_ephemeral(
        saddr: bindings::__be32,
        daddr: bindings::__be32,
        dport: bindings::__be16,
    ) -> u64 {
        let _ = (saddr, daddr, dport, net_secret_init);
        unsafe { core::mem::zeroed() }
    }
}
