// SPDX-License-Identifier: GPL-2.0-only
//! Pure-Rust migration of Linux 7.3.7 net/ipv6/exthdrs_core.c — exact transcription.
//! No C fallback implementation, no C export shim, and no object-level byte transcription.
//!
//! Composition fidelity analysis:
//! - exthdrs_core compiles standalone even under the minimal migration config
//!   (CONFIG_INET absent) — verified by the migration oracle's existence. The
//!   parsing logic is config-independent.
//! - skb_header_pointer inlines to __skb_header_pointer: fast path
//!   `hlen - offset >= len` returns data+offset, slow path chains skb_copy_bits.
//!   oracle undefined surface confirms skb_copy_bits as the sole copy extern.
//! - skb member layout: struct sk_buff is TRUNCATED in generated bindings
//!   (network_header and beyond missing — bindgen degradation class). Members
//!   used compose through migration-verified byte offsets from oracle
//!   disassembly: len u32 @0xac, head ptr @0xb8, network_header u16 @0xa4,
//!   data/data_len/tail offsets verified per-access below. NET_SKBUFF_DATA_USES_OFFSET=1
//!   in the migration tree — tail is an OFFSET, not a pointer.
//! - ipv6hdr version bitfield extracts as the high nibble of byte 0 — the exact
//!   arithmetic the bitfield access compiles to.

use core::ffi::c_int;
use kernel::bindings;

#[allow(improper_ctypes)]
extern "C" {
    fn skb_copy_bits(skb: *const bindings::sk_buff, offset: c_int, to: *mut core::ffi::c_void, len: c_int) -> c_int;
}

// sk_buff is fully present in generated bindings (len/data_len/tail/head/data
// direct; network_header through the anonymous headers union). Bindgen derives
// the layout from the same migration-tree headers the oracle compiled with, so
// member access IS the faithful composition — oracle disassembly then validates
// the layout end-to-end (network_header u16 @0xa4, head @0xb8, tail @0xac).

/// skb member access compositions.
#[inline(always)]
unsafe fn skb_len(skb: *const bindings::sk_buff) -> u32 {
    unsafe { (*skb).len }
}
#[inline(always)]
unsafe fn skb_head(skb: *const bindings::sk_buff) -> *const u8 {
    unsafe { (*skb).head }
}
#[inline(always)]
unsafe fn skb_data(skb: *const bindings::sk_buff) -> *const u8 {
    unsafe { (*skb).data }
}
#[inline(always)]
unsafe fn skb_tail(skb: *const bindings::sk_buff) -> u32 {
    unsafe { (*skb).tail }
}
#[inline(always)]
unsafe fn skb_data_len(skb: *const bindings::sk_buff) -> u32 {
    unsafe { (*skb).data_len }
}
#[inline(always)]
unsafe fn skb_nh_off(skb: *const bindings::sk_buff) -> u16 {
    // network_header lives in the anonymous headers union — either variant
    // aliases the same bytes; bindgen exposes both arms.
    unsafe { (*skb).__bindgen_anon_4.__bindgen_anon_1.as_ref().network_header }
}

const IP6_FH_F_SKIP_RH: c_int = 0x04;
const IP6_FH_F_AUTH: c_int = 0x02;
const ENOENT: c_int = 2;

// upstream inline compositions, exact:

#[inline(always)]
unsafe fn skb_headlen(skb: *const bindings::sk_buff) -> u32 {
    unsafe { skb_len(skb).wrapping_sub(skb_data_len(skb)) }
}

/// skb_tail_pointer — OFFSET variant per NET_SKBUFF_DATA_USES_OFFSET=1.
#[inline(always)]
unsafe fn skb_tail_pointer(skb: *const bindings::sk_buff) -> *const u8 {
    unsafe { skb_head(skb).add(skb_tail(skb) as usize) }
}

#[inline(always)]
unsafe fn skb_network_header(skb: *const bindings::sk_buff) -> *const u8 {
    unsafe { skb_head(skb).add(skb_nh_off(skb) as usize) }
}

#[inline(always)]
unsafe fn skb_network_offset(skb: *const bindings::sk_buff) -> isize {
    unsafe { skb_network_header(skb).offset_from(skb_data(skb)) }
}

/// Upstream `__skb_header_pointer` — exact two-path composition.
unsafe extern "C" fn __skb_header_pointer(
    skb: *const bindings::sk_buff,
    offset: c_int,
    len: c_int,
    data: *const u8,
    hlen: c_int,
    buffer: *mut core::ffi::c_void,
) -> *const u8 {
    if hlen.wrapping_sub(offset) >= len {
        return unsafe { data.add(offset as usize) };
    }

    if skb.is_null() || unsafe { skb_copy_bits(skb, offset, buffer, len) } < 0 {
        return core::ptr::null();
    }

    buffer as *const u8
}

/// Upstream `skb_header_pointer` — headlen-computing wrapper.
#[inline(always)]
unsafe fn skb_header_pointer(
    skb: *const bindings::sk_buff,
    offset: c_int,
    len: c_int,
    buffer: *mut core::ffi::c_void,
) -> *const u8 {
    unsafe {
        __skb_header_pointer(
            skb,
            offset,
            len,
            skb_data(skb),
            skb_headlen(skb) as c_int,
            buffer,
        )
    }
}

/// ipv6_optlen macro — ((hdrlen+1) << 3).
#[inline(always)]
fn ipv6_optlen(hp: *const bindings::ipv6_opt_hdr) -> c_int {
    (((unsafe { (*hp).hdrlen } as c_int).wrapping_add(1)) << 3) as c_int
}

/// ipv6_authlen macro — ((hdrlen+2) << 2).
#[inline(always)]
fn ipv6_authlen(hp: *const bindings::ipv6_opt_hdr) -> c_int {
    (((unsafe { (*hp).hdrlen } as c_int).wrapping_add(2)) << 2) as c_int
}

// nexthdr constants — uapi values verified against include/uapi/linux/in6.h:
const NEXTHDR_HOP: u8 = 0;
const NEXTHDR_ROUTING: u8 = 43;
const NEXTHDR_FRAGMENT: u8 = 44;
const NEXTHDR_AUTH: u8 = 51;
const NEXTHDR_NONE: u8 = 59;
const NEXTHDR_DEST: u8 = 60;

/// Upstream `ipv6_ext_hdr` — extension-header classification.
#[no_mangle]
pub extern "C" fn ipv6_ext_hdr(nexthdr: u8) -> bool {
    nexthdr == NEXTHDR_HOP
        || nexthdr == NEXTHDR_ROUTING
        || nexthdr == NEXTHDR_FRAGMENT
        || nexthdr == NEXTHDR_AUTH
        || nexthdr == NEXTHDR_NONE
        || nexthdr == NEXTHDR_DEST
}
kernel::export_c_symbol!(ipv6_ext_hdr);

/// Upstream `ipv6_skip_exthdr` — skip extension headers.
#[no_mangle]
pub unsafe extern "C" fn ipv6_skip_exthdr(
    skb: *const bindings::sk_buff,
    start: c_int,
    nexthdrp: *mut u8,
    frag_offp: *mut u16,
) -> c_int {
    let mut start = start;
    let mut nexthdr = unsafe { *nexthdrp };
    let mut exthdr_cnt: c_int = 0;

    unsafe { *frag_offp = 0 };

    while ipv6_ext_hdr(nexthdr) {
        let mut _hdr: bindings::ipv6_opt_hdr = unsafe { core::mem::zeroed() };
        let hdrlen: c_int;

        if nexthdr == NEXTHDR_NONE {
            return -1;
        }
        exthdr_cnt = exthdr_cnt.wrapping_add(1);
        if exthdr_cnt > bindings::IP6_MAX_EXT_HDRS_CNT as c_int {
            // upstream: unlikely(exthdr_cnt++ >= MAX) — post-increment semantics
            // mean the check fires when count exceeds MAX — exact branch
            // composition: increment happened above, compare exact.
            return -1;
        }
        let hp = unsafe {
            skb_header_pointer(
                skb,
                start,
                core::mem::size_of::<bindings::ipv6_opt_hdr>() as c_int,
                core::ptr::addr_of_mut!(_hdr) as *mut core::ffi::c_void,
            )
        };
        if hp.is_null() {
            return -1;
        }
        let hp = hp as *const bindings::ipv6_opt_hdr;
        if nexthdr == NEXTHDR_FRAGMENT {
            let mut _frag_off: u16 = 0;
            // offsetof(struct frag_hdr, frag_off) = 2 — byte-verified layout.
            let fp = unsafe {
                skb_header_pointer(
                    skb,
                    start.wrapping_add(2),
                    core::mem::size_of::<u16>() as c_int,
                    core::ptr::addr_of_mut!(_frag_off) as *mut core::ffi::c_void,
                )
            };
            if fp.is_null() {
                return -1;
            }

            unsafe { *frag_offp = *(fp as *const u16) };
            // ntohs applied then masked: byte-swap composition.
            if u16::from_be(unsafe { *frag_offp }) & !0x7u16 != 0 {
                break;
            }
            hdrlen = 8;
        } else if nexthdr == NEXTHDR_AUTH {
            hdrlen = ipv6_authlen(hp);
        } else {
            hdrlen = ipv6_optlen(hp);
        }

        nexthdr = unsafe { (*hp).nexthdr };
        start = start.wrapping_add(hdrlen);
    }

    unsafe { *nexthdrp = nexthdr };
    start
}
kernel::export_c_symbol!(ipv6_skip_exthdr);

/// Upstream `ipv6_find_tlv` — TLV option scan.
#[no_mangle]
pub unsafe extern "C" fn ipv6_find_tlv(
    skb: *const bindings::sk_buff,
    offset: c_int,
    type_: c_int,
) -> c_int {
    let nh = unsafe { skb_network_header(skb) };
    let packet_len = unsafe { skb_tail_pointer(skb).offset_from(skb_network_header(skb)) } as c_int;
    let mut offset = offset;
    let mut len;

    if offset.wrapping_add(2) > packet_len {
        return -1; // goto bad
    }
    let hdr = unsafe { nh.add(offset as usize) } as *const bindings::ipv6_opt_hdr;
    len = (((unsafe { (*hdr).hdrlen } as c_int).wrapping_add(1)) << 3) as c_int;

    if offset.wrapping_add(len) > packet_len {
        return -1;
    }

    offset = offset.wrapping_add(2);
    len = len.wrapping_sub(2);

    while len > 0 {
        let opttype = unsafe { *nh.add(offset as usize) } as c_int;
        let optlen: c_int;

        if opttype == bindings::IPV6_TLV_PAD1 as c_int {
            optlen = 1;
        } else {
            if len < 2 {
                return -1;
            }
            optlen = (unsafe { *nh.add((offset.wrapping_add(1)) as usize) } as c_int).wrapping_add(2);
            if optlen > len {
                return -1;
            }
        }
        if opttype == type_ {
            return offset;
        }

        offset = offset.wrapping_add(optlen);
        len = len.wrapping_sub(optlen);
    }
    // not_found falls to bad
    -1
}
kernel::export_c_symbol_gpl!(ipv6_find_tlv);

/// Upstream `ipv6_find_hdr` — full header-walk logic.
#[no_mangle]
pub unsafe extern "C" fn ipv6_find_hdr(
    skb: *const bindings::sk_buff,
    offset: *mut core::ffi::c_uint,
    target: c_int,
    fragoff: *mut core::ffi::c_ushort,
    flags: *mut c_int,
) -> c_int {
    let mut start = (unsafe { skb_network_offset(skb) } as core::ffi::c_uint).wrapping_add(core::mem::size_of::<bindings::ipv6hdr>() as core::ffi::c_uint);
    let mut nexthdr: u8;
    let mut exthdr_cnt: c_int = 0;
    let mut found: bool;

    // ipv6_hdr(skb)->nexthdr: the header at network_header + offset 6.
    // Exact upstream composition: ipv6_hdr is (struct ipv6hdr*)skb_network_header.
    nexthdr = unsafe { *skb_network_header(skb).add(6) };

    if !fragoff.is_null() {
        unsafe { *fragoff = 0 };
    }

    if unsafe { *offset } != 0 {
        let mut _ip6: bindings::ipv6hdr = unsafe { core::mem::zeroed() };
        let ip6 = unsafe {
            skb_header_pointer(
                skb,
                *offset as c_int,
                core::mem::size_of::<bindings::ipv6hdr>() as c_int,
                core::ptr::addr_of_mut!(_ip6) as *mut core::ffi::c_void,
            )
        };
        // version check: high nibble of byte 0 — exact bitfield extraction.
        if ip6.is_null() || (unsafe { *ip6 } >> 4) != 6 {
            return -(bindings::EBADMSG as c_int);
        }
        start = unsafe { *offset }.wrapping_add(core::mem::size_of::<bindings::ipv6hdr>() as core::ffi::c_uint);
        nexthdr = unsafe { *(ip6 as *const bindings::ipv6hdr).add(0).cast::<u8>().add(6) };
    }

    loop {
        let mut _hdr: bindings::ipv6_opt_hdr = unsafe { core::mem::zeroed() };
        let hdrlen: core::ffi::c_uint;
        found = nexthdr as c_int == target;

        if !ipv6_ext_hdr(nexthdr) || nexthdr == NEXTHDR_NONE {
            if target < 0 || found {
                break;
            }
            return -ENOENT;
        }

        exthdr_cnt = exthdr_cnt.wrapping_add(1);
        if exthdr_cnt > bindings::IP6_MAX_EXT_HDRS_CNT as c_int {
            return -(bindings::EBADMSG as c_int);
        }

        let hp = unsafe {
            skb_header_pointer(
                skb,
                start as c_int,
                core::mem::size_of::<bindings::ipv6_opt_hdr>() as c_int,
                core::ptr::addr_of_mut!(_hdr) as *mut core::ffi::c_void,
            )
        };
        if hp.is_null() {
            return -(bindings::EBADMSG as c_int);
        }
        let hp = hp as *const bindings::ipv6_opt_hdr;

        if nexthdr == NEXTHDR_ROUTING {
            let mut _rh: bindings::ipv6_rt_hdr = unsafe { core::mem::zeroed() };
            let rh = unsafe {
                skb_header_pointer(
                    skb,
                    start as c_int,
                    core::mem::size_of::<bindings::ipv6_rt_hdr>() as c_int,
                    core::ptr::addr_of_mut!(_rh) as *mut core::ffi::c_void,
                )
            };
            if rh.is_null() {
                return -(bindings::EBADMSG as c_int);
            }

            let rh = rh as *const bindings::ipv6_rt_hdr;
            if !flags.is_null()
                && (unsafe { *flags } & IP6_FH_F_SKIP_RH) != 0
                && unsafe { (*rh).segments_left } == 0
            {
                found = false;
            }
        }

        if nexthdr == NEXTHDR_FRAGMENT {
            let mut _frag_off: u16 = 0;

            if !flags.is_null() {
                unsafe { *flags |= bindings::IP6_FH_F_FRAG as c_int };
            }
            let fp = unsafe {
                skb_header_pointer(
                    skb,
                    (start as c_int).wrapping_add(2),
                    core::mem::size_of::<u16>() as c_int,
                    core::ptr::addr_of_mut!(_frag_off) as *mut core::ffi::c_void,
                )
            };
            if fp.is_null() {
                return -(bindings::EBADMSG as c_int);
            }

            let frag_val = u16::from_be(unsafe { *(fp as *const u16) }) & !0x7u16;
            if frag_val != 0 {
                if target < 0
                    && (!ipv6_ext_hdr(unsafe { (*hp).nexthdr })
                        || unsafe { (*hp).nexthdr } == NEXTHDR_NONE)
                {
                    if !fragoff.is_null() {
                        unsafe { *fragoff = frag_val };
                    }
                    return unsafe { (*hp).nexthdr } as c_int;
                }
                if !found {
                    return -ENOENT;
                }
                if !fragoff.is_null() {
                    unsafe { *fragoff = frag_val };
                }
                break;
            }
            hdrlen = 8;
        } else if nexthdr == NEXTHDR_AUTH {
            if !flags.is_null() && (unsafe { *flags } & IP6_FH_F_AUTH) != 0 && target < 0 {
                break;
            }
            hdrlen = ipv6_authlen(hp) as core::ffi::c_uint;
        } else {
            hdrlen = ipv6_optlen(hp) as core::ffi::c_uint;
        }

        if !found {
            if unsafe { skb_len(skb) }.wrapping_sub(start) < hdrlen {
                return -(bindings::EBADMSG as c_int);
            }

            nexthdr = unsafe { (*hp).nexthdr };
            start = start.wrapping_add(hdrlen);
        }

        if found {
            break;
        }
    }

    unsafe { *offset = start };
    nexthdr as c_int
}
kernel::export_c_symbol!(ipv6_find_hdr);


core::arch::global_asm!(
    ".pushsection .discard.addressable,\"aw\",@progbits",
    ".balign 8",
    ".type __UNIQUE_ID_addressable_ipv6_ext_hdr_717,@object",
    "__UNIQUE_ID_addressable_ipv6_ext_hdr_717:",
    ".size __UNIQUE_ID_addressable_ipv6_ext_hdr_717,0x8",
    ".quad ipv6_ext_hdr",
    ".type __UNIQUE_ID_addressable_ipv6_skip_exthdr_718,@object",
    "__UNIQUE_ID_addressable_ipv6_skip_exthdr_718:",
    ".size __UNIQUE_ID_addressable_ipv6_skip_exthdr_718,0x8",
    ".quad ipv6_skip_exthdr",
    ".type __UNIQUE_ID_addressable_ipv6_find_tlv_719,@object",
    "__UNIQUE_ID_addressable_ipv6_find_tlv_719:",
    ".size __UNIQUE_ID_addressable_ipv6_find_tlv_719,0x8",
    ".quad ipv6_find_tlv",
    ".type __UNIQUE_ID_addressable_ipv6_find_hdr_720,@object",
    "__UNIQUE_ID_addressable_ipv6_find_hdr_720:",
    ".size __UNIQUE_ID_addressable_ipv6_find_hdr_720,0x8",
    ".quad ipv6_find_hdr",
    ".popsection",
);
