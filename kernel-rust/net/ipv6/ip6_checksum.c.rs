// SPDX-License-Identifier: GPL-2.0
//! Source-level Rust implementation of net/ipv6/ip6_checksum.c.

#![allow(missing_docs)]
#![allow(improper_ctypes)]
#![allow(unsafe_op_in_unsafe_fn)]

use core::ffi::{c_int, c_void};
use core::mem::offset_of;
use core::ptr;
use kernel::bindings;
use kernel::ffi::c_uint;

#[repr(C)]
struct Udphdr {
    source: u16,
    dest: u16,
    len: u16,
    check: u16,
}

type SkbHeaders = bindings::sk_buff__bindgen_ty_4__bindgen_ty_2;

#[inline(always)]
unsafe fn skb_headers(skb: *mut bindings::sk_buff) -> *mut SkbHeaders {
    ptr::addr_of_mut!((*skb).__bindgen_anon_4) as *mut SkbHeaders
}

#[inline(always)]
unsafe fn skb_transport_header(skb: *mut bindings::sk_buff) -> *mut u8 {
    let hdrs = skb_headers(skb);
    (*skb).head.add((*hdrs).transport_header as usize)
}

#[inline(always)]
unsafe fn skb_is_gso(skb: *mut bindings::sk_buff) -> bool {
    let shinfo = (*skb).head.add((*skb).end as usize) as *const bindings::skb_shared_info;
    (*shinfo).gso_size != 0
}

#[inline(always)]
unsafe fn csum_ipv6_magic(
    saddr: *const bindings::in6_addr,
    daddr: *const bindings::in6_addr,
    len: u32,
    proto: u8,
    sum: bindings::__wsum,
) -> u16 {
    let mut sum64: u64 =
        (len as u32).swap_bytes() as u64 + (proto as u16).swap_bytes() as u64 + sum as u64;

    let mut add_word = |word: u64| {
        let (value, carry) = sum64.overflowing_add(word);
        sum64 = value;
        if carry {
            sum64 = sum64.wrapping_add(1);
        }
    };

    let s = saddr as *const u64;
    let d = daddr as *const u64;
    add_word(ptr::read_unaligned(s));
    add_word(ptr::read_unaligned(s.add(1)));
    add_word(ptr::read_unaligned(d));
    add_word(ptr::read_unaligned(d.add(1)));
    add_word(0);

    let (mut folded, carry) = (sum64 as u32).overflowing_add((sum64 >> 32) as u32);
    if carry {
        folded = folded.wrapping_add(1);
    }
    let folded = {
        let f = (folded & 0xffff) + (folded >> 16);
        (f & 0xffff) + (f >> 16)
    };
    !(folded as u16)
}

#[inline(always)]
unsafe fn udp_v6_check(
    len: c_int,
    saddr: *const bindings::in6_addr,
    daddr: *const bindings::in6_addr,
    base: bindings::__wsum,
) -> u16 {
    csum_ipv6_magic(
        saddr,
        daddr,
        len as u32,
        bindings::IPPROTO_UDP as u8,
        base,
    )
}

#[inline(always)]
unsafe fn lco_csum(skb: *mut bindings::sk_buff) -> bindings::__wsum {
    let hdrs = skb_headers(skb);
    let csum_start_offset = (*hdrs).__bindgen_anon_1.__bindgen_anon_1.csum_start as usize;
    let csum_offset = (*hdrs).__bindgen_anon_1.__bindgen_anon_1.csum_offset as usize;
    let csum_start = (*skb).head.add(csum_start_offset);
    let l4_hdr = skb_transport_header(skb);
    let inner = ptr::read_unaligned(csum_start.add(csum_offset) as *const u16) as u32;
    let partial = !inner;
    bindings::csum_partial(
        l4_hdr as *const c_void,
        (csum_start_offset as isize - ((*hdrs).transport_header as usize) as isize) as c_int,
        partial,
    )
}

#[no_mangle]
pub unsafe extern "C" fn udp6_set_csum(
    nocheck: bool,
    skb: *mut bindings::sk_buff,
    saddr: *const bindings::in6_addr,
    daddr: *const bindings::in6_addr,
    len: c_int,
) {
    let hdrs = skb_headers(skb);
    let uh = skb_transport_header(skb) as *mut Udphdr;

    if nocheck {
        (*uh).check = 0;
    } else if skb_is_gso(skb) {
        (*uh).check = !udp_v6_check(len, saddr, daddr, 0);
    } else if (*hdrs).ip_summed() == bindings::CHECKSUM_PARTIAL as u8 {
        (*uh).check = 0;
        (*uh).check = udp_v6_check(len, saddr, daddr, lco_csum(skb));
        if (*uh).check == 0 {
            (*uh).check = 0xffff;
        }
    } else {
        (*hdrs).set_ip_summed(bindings::CHECKSUM_PARTIAL as u8);
        let transport_offset = (*hdrs).transport_header as c_uint;
        (*hdrs).__bindgen_anon_1.__bindgen_anon_1.csum_start = transport_offset as u16;
        (*hdrs).__bindgen_anon_1.__bindgen_anon_1.csum_offset = offset_of!(Udphdr, check) as u16;
        (*uh).check = !udp_v6_check(len, saddr, daddr, 0);
    }
}

kernel::export_c_symbol!(udp6_set_csum);
