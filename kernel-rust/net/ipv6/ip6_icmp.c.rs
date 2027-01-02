// SPDX-License-Identifier: GPL-2.0

//! Genuine source-level Rust port of Linux 7.3.7 `net/ipv6/ip6_icmp.c`.
//!
//! Upstream compiles this unit only when both `CONFIG_IPV6` and `CONFIG_NF_NAT`
//! are enabled. Baseline-137 leaves them unset, so both the Rust and C objects
//! are empty.

#[cfg(all(CONFIG_IPV6, CONFIG_NF_NAT))]
mod icmpv6_ndo_send {
    use core::ffi::c_void;
    use kernel::bindings;
    use kernel::prelude::*;

    /// Upstream `void icmpv6_ndo_send(struct sk_buff *skb_in, u8 type, u8 code, __u32 info)`.
    ///
    /// # Safety
    ///
    /// `skb_in` must be a valid socket buffer.
    #[export]
    pub unsafe extern "C" fn icmpv6_ndo_send(
        mut skb_in: *mut bindings::sk_buff,
        type_: u8,
        code: u8,
        info: u32,
    ) {
        // SAFETY: mirrors upstream packet send/rewrite logic.
        unsafe {
            let mut parm: bindings::inet6_skb_parm = core::mem::zeroed();
            let mut cloned_skb: *mut bindings::sk_buff = core::ptr::null_mut();
            let mut ctinfo: bindings::ip_conntrack_info = 0;
            let ct = bindings::nf_ct_get(skb_in, &mut ctinfo);
            if ct.is_null()
                || (core::ptr::read_volatile(core::ptr::addr_of!((*ct).status)) & bindings::IPS_NAT_MASK) == 0
            {
                bindings::icmp6_send(skb_in, type_, code, info, core::ptr::null_mut(), &mut parm);
                return;
            }

            if bindings::skb_shared(skb_in) {
                cloned_skb = bindings::skb_clone(skb_in, bindings::GFP_ATOMIC as u32);
                skb_in = cloned_skb;
            }

            if skb_in.is_null() {
                bindings::consume_skb(cloned_skb);
                return;
            }

            let hdr = bindings::skb_network_header(skb_in) as *mut bindings::ipv6hdr;
            let orig_ip = (*hdr).saddr;
            // SAFETY: ct is valid; tuplehash index is from the conntrack state.
            let dir = ((ctinfo - 1) / 2) as usize;
            (*hdr).saddr = (*ct).tuplehash[dir].tuple.src.__bindgen_anon_1.__bindgen_anon_1.in6;
            bindings::icmp6_send(skb_in, type_, code, info, core::ptr::null_mut(), &mut parm);
            (*hdr).saddr = orig_ip;
            bindings::consume_skb(cloned_skb);
        }
    }

    kernel::export_c_symbol_gpl!(icmpv6_ndo_send);
}
