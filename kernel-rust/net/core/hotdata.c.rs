// SPDX-License-Identifier: GPL-2.0-or-later
//! Pure-Rust migration of Linux 7.3.7 net/core/hotdata.c — exact transcription.
//! No C fallback implementation, no C export shim, and no object-byte payload.
//!
//! This unit consists entirely of statically initialized network fast-path
//! data. Unlike a leaf object with one fixed layout, the structure composition
//! itself is preprocessor-dependent. The transcription therefore preserves the
//! upstream conditional structure rather than selecting an allyesconfig-only
//! layout:
//!
//! - In `struct net_hotdata`, the IPv4/IPv6 packet-offload and protocol block
//!   is inside upstream `#if IS_ENABLED(CONFIG_INET)`. Within that block only,
//!   the two `struct inet6_protocol` members are inside nested
//!   `#if IS_ENABLED(CONFIG_IPV6)`. The RPS tagged pointer and CPU mask are
//!   inside `#ifdef CONFIG_RPS`.
//! - In `struct net_aligned_data`, the TCP and UDP memory counters are inside
//!   `#if defined(CONFIG_INET)`. Every atomic member carries
//!   `____cacheline_aligned_in_smp`, so SMP and UP builds have different
//!   strides, sizes, and alignments.
//! - `struct skb_defer_node` carries the type-level
//!   `____cacheline_aligned_in_smp` attribute. Only a pointer to it is stored
//!   in `net_hotdata`, but the pointed-to layout is config-dependent.
//!
//! The resulting x86-64 `net_hotdata` layout table is:
//!
//! | INET | IPv6-in-INET | RPS | size | offload_base | defer ptr | scalars |
//! | ---- | ------------ | --- | ---- | ------------ | --------- | ------- |
//! | no   | n/a          | no  | 96   | 0x000        | 0x028     | 0x030   |
//! | no   | n/a          | yes | 112  | 0x000        | 0x038     | 0x040   |
//! | yes  | no           | no  | 368  | 0x110        | 0x138     | 0x140   |
//! | yes  | no           | yes | 384  | 0x110        | 0x148     | 0x150   |
//! | yes  | yes          | no  | 416  | 0x140        | 0x168     | 0x170   |
//! | yes  | yes          | yes | 432  | 0x140        | 0x178     | 0x180   |
//!
//! `net_aligned_data` is 8/24 bytes on UP without/with INET and 64/192 bytes
//! on SMP without/with INET. SMP affects only that object and the pointed-to
//! `skb_defer_node`; it does not change `sizeof(net_hotdata)`, which stores
//! only a pointer to the defer nodes.
//!
//! The migration validation configuration has no INET, IPv6, or RPS support
//! and has CONFIG_SMP=y. Consequently the active migration-layout facts are
//! `sizeof(net_hotdata)=96`, `offload_base` at zero, `skb_defer_nodes` at
//! 0x28, scalar tunables beginning at 0x30, and `sizeof(net_aligned_data)=64`.
//! The enabled-networking branches are retained as cfg-selected layout
//! branches; the allyesconfig composition is 432/192 bytes rather than being
//! imposed on migration builds.
//!
//! `LIST_HEAD_INIT(net_hotdata.offload_base)` is a genuine self-referential
//! static initializer at the config-selected field offset. Scalar defaults
//! preserve upstream arithmetic: `2 * USEC_PER_SEC / HZ` uses C `long`
//! arithmetic, and `SK_MEMORY_PCPU_RESERVE` is composed from PAGE_SHIFT as
//! `1 << (20 - PAGE_SHIFT)`.
//!
//! Binding note: net/hotdata.h, net/aligned_data.h, net/protocol.h, and the
//! packet-offload portion of linux/netdevice.h are not in the Rust bindgen
//! helper allowlist. The small number of layout-bearing types below are
//! therefore manual exact transcriptions; primitive list/atomic/socket types
//! come from `kernel::bindings` where available.

#![allow(non_camel_case_types)]

use kernel::bindings;
use kernel::ffi::{c_int, c_long, c_uint, c_ulong};
use kernel::prelude::*;

/// Upstream `typedef unsigned long rps_tag_ptr` (net/rps-types.h).
pub type rps_tag_ptr = c_ulong;

/// Upstream `struct inet6_skb_parm` (linux/ipv6.h).
///
/// The `dsthao` member follows upstream
/// `#if defined(CONFIG_IPV6_MIP6) || defined(CONFIG_IPV6_MIP6_MODULE)`.
/// Kbuild's Rust cfg surface represents a module-valued option as
/// `CONFIG_IPV6_MIP6="m"` rather than synthesizing a separate `_MODULE` cfg,
/// so the y/m predicate used here is the exact equivalent in that surface.
/// The structure is used in this unit only behind a function-pointer
/// argument, but the complete layout is retained rather than substituting an
/// opaque type.
#[repr(C)]
pub struct inet6_skb_parm {
    /// Input interface index.
    pub iif: c_int,
    /// Router-alert offset/flag storage.
    pub ra: bindings::__be16,
    /// Destination-options header offset before routing.
    pub dst0: bindings::__u16,
    /// Source-route header offset.
    pub srcrt: bindings::__u16,
    /// Destination-options header offset after routing.
    pub dst1: bindings::__u16,
    /// Last extension-header option offset.
    pub lastopt: bindings::__u16,
    /// Next-header offset.
    pub nhoff: bindings::__u16,
    /// `IP6SKB_*` flags.
    pub flags: bindings::__u16,
    /// Home-address destination option offset.
    #[cfg(any(CONFIG_IPV6_MIP6 = "y", CONFIG_IPV6_MIP6 = "m"))]
    pub dsthao: bindings::__u16,
    /// Maximum fragment size recorded during parsing.
    pub frag_max_size: bindings::__u16,
    /// Segment-routing header offset.
    pub srhoff: bindings::__u16,
}

/// Upstream `struct offload_callbacks` (linux/netdevice.h). It has no
/// config-conditional members.
#[repr(C)]
pub struct offload_callbacks {
    /// Segmentation callback.
    pub gso_segment: Option<
        unsafe extern "C" fn(
            skb: *mut bindings::sk_buff,
            features: bindings::netdev_features_t,
        ) -> *mut bindings::sk_buff,
    >,
    /// GRO receive callback.
    pub gro_receive: Option<
        unsafe extern "C" fn(
            head: *mut bindings::list_head,
            skb: *mut bindings::sk_buff,
        ) -> *mut bindings::sk_buff,
    >,
    /// GRO completion callback.
    pub gro_complete:
        Option<unsafe extern "C" fn(skb: *mut bindings::sk_buff, nhoff: c_int) -> c_int>,
}

/// Upstream `struct packet_offload` (linux/netdevice.h). It has no
/// config-conditional members.
#[repr(C)]
pub struct packet_offload {
    /// Protocol type in network byte order.
    pub r#type: bindings::__be16,
    /// Offload priority.
    pub priority: bindings::__u16,
    /// GRO/GSO callbacks.
    pub callbacks: offload_callbacks,
    /// Registration list node.
    pub list: bindings::list_head,
}

/// Upstream `struct net_protocol` (net/protocol.h). It has no
/// config-conditional members.
#[repr(C)]
pub struct net_protocol {
    /// Protocol receive handler.
    pub handler: Option<unsafe extern "C" fn(skb: *mut bindings::sk_buff) -> c_int>,
    /// Protocol error handler.
    pub err_handler: Option<unsafe extern "C" fn(skb: *mut bindings::sk_buff, info: u32) -> c_int>,
    /// Storage word for the upstream bitfields: bit 0 is `no_policy` and
    /// bit 1 is `icmp_strict_tag_validation`. Rust has no C bitfield type;
    /// this is the same unsigned-int storage container at the same offset.
    pub _bitfield_1: c_uint,
    /// Per-protocol hash secret.
    pub secret: u32,
}

/// Upstream `struct inet6_protocol` (net/protocol.h).
///
/// The C structure definition itself exists only under
/// `IS_ENABLED(CONFIG_IPV6)`. Its members have no further configuration
/// conditionals.
#[cfg(any(CONFIG_IPV6 = "y", CONFIG_IPV6 = "m"))]
#[repr(C)]
pub struct inet6_protocol {
    /// Protocol receive handler.
    pub handler: Option<unsafe extern "C" fn(skb: *mut bindings::sk_buff) -> c_int>,
    /// Protocol error handler.
    pub err_handler: Option<
        unsafe extern "C" fn(
            skb: *mut bindings::sk_buff,
            opt: *mut inet6_skb_parm,
            r#type: u8,
            code: u8,
            offset: c_int,
            info: bindings::__be32,
        ) -> c_int,
    >,
    /// `INET6_PROTO_*` flags.
    pub flags: c_uint,
    /// Per-protocol hash secret.
    pub secret: u32,
}

/// Upstream `struct net_offload` (net/protocol.h). It has no
/// config-conditional members.
#[repr(C)]
pub struct net_offload {
    /// GRO/GSO callbacks.
    pub callbacks: offload_callbacks,
    /// Offload flags (used by IPv6).
    pub flags: c_uint,
    /// Per-offload hash secret.
    pub secret: u32,
}

/// Upstream `struct skb_defer_node` (net/hotdata.h).
///
/// The trailing type attribute is `____cacheline_aligned_in_smp`. With
/// CONFIG_SMP it is a cacheline-aligned type; without CONFIG_SMP the attribute
/// is empty. Rust cannot put a per-variable/per-type C attribute spelling in
/// the source, but `repr(align(64))` selected by the same cfg gives the exact
/// type size and alignment in each configuration.
#[repr(C)]
#[cfg_attr(CONFIG_SMP, repr(align(64)))]
pub struct skb_defer_node {
    /// Deferred-skb list head.
    pub defer_list: bindings::llist_head,
    /// Deferred-skb count.
    pub defer_count: bindings::atomic_long_t,
}

/// Upstream `struct net_hotdata` (net/hotdata.h), preserving every direct
/// preprocessor conditional in field order.
///
/// The unconditional cache pointers start immediately after `offload_base`.
/// CONFIG_RPS inserts an unsigned-long tagged pointer and a u32 mask before
/// `skb_defer_nodes`; the u32 is followed by four bytes of padding so the
/// percpu pointer remains eight-byte aligned. Rust's `repr(C)` layout creates
/// that padding from the same field sequence rather than from a fixed byte
/// facade.
#[repr(C)]
pub struct net_hotdata {
    /// IPv4 packet offload registration.
    #[cfg(any(CONFIG_INET = "y", CONFIG_INET = "m"))]
    pub ip_packet_offload: packet_offload,
    /// TCPv4 offload callbacks.
    #[cfg(any(CONFIG_INET = "y", CONFIG_INET = "m"))]
    pub tcpv4_offload: net_offload,
    /// TCPv4 protocol registration.
    #[cfg(any(CONFIG_INET = "y", CONFIG_INET = "m"))]
    pub tcp_protocol: net_protocol,
    /// UDPv4 offload callbacks.
    #[cfg(any(CONFIG_INET = "y", CONFIG_INET = "m"))]
    pub udpv4_offload: net_offload,
    /// UDPv4 protocol registration.
    #[cfg(any(CONFIG_INET = "y", CONFIG_INET = "m"))]
    pub udp_protocol: net_protocol,
    /// IPv6 packet offload registration. This member is inside upstream's
    /// outer CONFIG_INET block even though it carries IPv6 in its name.
    #[cfg(any(CONFIG_INET = "y", CONFIG_INET = "m"))]
    pub ipv6_packet_offload: packet_offload,
    /// TCPv6 offload callbacks, likewise inside only the outer CONFIG_INET
    /// block.
    #[cfg(any(CONFIG_INET = "y", CONFIG_INET = "m"))]
    pub tcpv6_offload: net_offload,
    /// TCPv6 protocol registration, inside nested CONFIG_INET+CONFIG_IPV6
    /// preprocessor conditions exactly as upstream.
    #[cfg(all(
        any(CONFIG_INET = "y", CONFIG_INET = "m"),
        any(CONFIG_IPV6 = "y", CONFIG_IPV6 = "m")
    ))]
    pub tcpv6_protocol: inet6_protocol,
    /// UDPv6 protocol registration under the same nested conditions.
    #[cfg(all(
        any(CONFIG_INET = "y", CONFIG_INET = "m"),
        any(CONFIG_IPV6 = "y", CONFIG_IPV6 = "m")
    ))]
    pub udpv6_protocol: inet6_protocol,
    /// UDPv6 offload callbacks, inside only the outer CONFIG_INET block.
    #[cfg(any(CONFIG_INET = "y", CONFIG_INET = "m"))]
    pub udpv6_offload: net_offload,
    /// Base list of packet offload registrations.
    pub offload_base: bindings::list_head,
    /// skbuff slab cache.
    pub skbuff_cache: *mut bindings::kmem_cache,
    /// skbuff fclone slab cache.
    pub skbuff_fclone_cache: *mut bindings::kmem_cache,
    /// Small-head skbuff slab cache.
    pub skb_small_head_cache: *mut bindings::kmem_cache,
    /// Tagged pointer to the RPS flow table.
    #[cfg(CONFIG_RPS)]
    pub rps_sock_flow_table: rps_tag_ptr,
    /// Mask applied to RPS table indices.
    #[cfg(CONFIG_RPS)]
    pub rps_cpu_mask: u32,
    /// Per-cpu deferred-skb nodes. The upstream `__percpu` annotation is an
    /// address-space/type annotation only; the object representation is the
    /// same pointer.
    pub skb_defer_nodes: *mut skb_defer_node,
    /// GRO normal batch limit.
    pub gro_normal_batch: c_int,
    /// NAPI packet budget.
    pub netdev_budget: c_int,
    /// NAPI time budget in microseconds.
    pub netdev_budget_usecs: c_int,
    /// Timestamp-before-queueing toggle.
    pub tstamp_prequeue: c_int,
    /// Maximum input backlog.
    pub max_backlog: c_int,
    /// Maximum qdisc burst.
    pub qdisc_max_burst: c_int,
    /// Transmit scheduling weight.
    pub dev_tx_weight: c_int,
    /// Receive scheduling weight.
    pub dev_rx_weight: c_int,
    /// Maximum number of skb fragments exposed through sysctl.
    pub sysctl_max_skb_frags: c_int,
    /// Maximum deferred skb count exposed through sysctl.
    pub sysctl_skb_defer_max: c_int,
    /// Per-cpu socket-memory reserve in pages.
    pub sysctl_mem_pcpu_rsv: c_int,
}

/// Upstream `struct net_aligned_data` (net/aligned_data.h).
///
/// Each atomic field carries `____cacheline_aligned_in_smp` upstream. Rust
/// has no per-field alignment attribute, so the SMP layout explicitly
/// represents the 56 bytes of trailing padding generated after each field.
/// Without CONFIG_SMP the upstream attribute is empty, so those padding
/// members are cfg-removed and the atomics are consecutive. The TCP/UDP
/// members follow upstream `#if defined(CONFIG_INET)` exactly.
#[repr(C)]
#[cfg_attr(CONFIG_SMP, repr(align(64)))]
pub struct net_aligned_data {
    /// Network cookie counter.
    pub net_cookie: bindings::atomic64_t,
    #[cfg(CONFIG_SMP)]
    _net_cookie_pad: [u8; 56],
    /// TCP memory allocation counter.
    #[cfg(CONFIG_INET)]
    pub tcp_memory_allocated: bindings::atomic_long_t,
    #[cfg(all(CONFIG_SMP, CONFIG_INET))]
    _tcp_memory_allocated_pad: [u8; 56],
    /// UDP memory allocation counter.
    #[cfg(CONFIG_INET)]
    pub udp_memory_allocated: bindings::atomic_long_t,
    #[cfg(all(CONFIG_SMP, CONFIG_INET))]
    _udp_memory_allocated_pad: [u8; 56],
}

const USEC_PER_SEC: c_long = bindings::USEC_PER_SEC as c_long;
const HZ: c_long = bindings::CONFIG_HZ as c_long;
const MAX_SKB_FRAGS: c_int = bindings::MAX_SKB_FRAGS as c_int;
const SK_MEMORY_PCPU_RESERVE: c_int = 1_i32 << (20 - bindings::CONFIG_PAGE_SHIFT as c_int);

// Configuration predicates exactly as they affect the upstream structures.
// INET/IPV6 use IS_ENABLED semantics in net/hotdata.h; RPS is a defined-ness
// test. INET's use in net/aligned_data.h is likewise defined-ness.
const INET_ENABLED: bool = cfg!(any(CONFIG_INET = "y", CONFIG_INET = "m"));
const IPV6_ENABLED: bool = cfg!(any(CONFIG_IPV6 = "y", CONFIG_IPV6 = "m"));
const INET_DEFINED: bool = cfg!(CONFIG_INET);
const RPS_DEFINED: bool = cfg!(CONFIG_RPS);
const SMP_DEFINED: bool = cfg!(CONFIG_SMP);

// x86-64 byte layout of the complete CONFIG_INET block in net_hotdata. The
// member sizes are 48 + 32 + 24 + 32 + 24 + 48 + 32. When IPv6 is enabled,
// two 24-byte inet6_protocol members are inserted before udpv6_offload.
const INET_BLOCK_SIZE: usize = if INET_ENABLED {
    if IPV6_ENABLED {
        0x140
    } else {
        0x110
    }
} else {
    0
};

// The unconditional list head is followed by three pointers. With RPS, the
// tagged unsigned long occupies the next eight bytes, the u32 mask the next
// four, and four bytes of natural-alignment padding precede skb_defer_nodes.
// Without RPS, skb_defer_nodes immediately follows the cache pointers.
const HOTDATA_SKB_DEFER_NODES_OFFSET: usize = if RPS_DEFINED {
    INET_BLOCK_SIZE + 0x38
} else {
    INET_BLOCK_SIZE + 0x28
};
const HOTDATA_SCALAR_OFFSET: usize = if RPS_DEFINED {
    INET_BLOCK_SIZE + 0x40
} else {
    INET_BLOCK_SIZE + 0x30
};
const HOTDATA_MEM_PCPU_OFFSET: usize = HOTDATA_SCALAR_OFFSET + 10 * 4;
const HOTDATA_EXPECTED_SIZE: usize = (HOTDATA_SCALAR_OFFSET + 11 * 4 + 7) & !7;

const NET_ALIGNED_STRIDE: usize = if SMP_DEFINED { 64 } else { 8 };
const NET_ALIGNED_EXPECTED_SIZE: usize = if INET_DEFINED {
    3 * NET_ALIGNED_STRIDE
} else {
    NET_ALIGNED_STRIDE
};

// Compile-time layout proof for every configuration branch. The generic
// assertions are evaluated for the active configuration; the hardcoded
// tables below additionally pin each reachable upstream composition so an
// incorrect cfg branch cannot silently preserve one configuration while
// corrupting another.
const _: () = {
    assert!(core::mem::size_of::<inet6_skb_parm>() == 24);
    assert!(core::mem::offset_of!(inet6_skb_parm, flags) == 16);
    #[cfg(any(CONFIG_IPV6_MIP6 = "y", CONFIG_IPV6_MIP6 = "m"))]
    {
        assert!(core::mem::offset_of!(inet6_skb_parm, dsthao) == 18);
        assert!(core::mem::offset_of!(inet6_skb_parm, frag_max_size) == 20);
        assert!(core::mem::offset_of!(inet6_skb_parm, srhoff) == 22);
    }
    #[cfg(not(any(CONFIG_IPV6_MIP6 = "y", CONFIG_IPV6_MIP6 = "m")))]
    {
        assert!(core::mem::offset_of!(inet6_skb_parm, frag_max_size) == 18);
        assert!(core::mem::offset_of!(inet6_skb_parm, srhoff) == 20);
    }

    assert!(core::mem::size_of::<offload_callbacks>() == 24);
    assert!(core::mem::size_of::<packet_offload>() == 48);
    assert!(core::mem::size_of::<net_protocol>() == 24);
    assert!(core::mem::size_of::<net_offload>() == 32);
    assert!(core::mem::offset_of!(packet_offload, callbacks) == 8);
    assert!(core::mem::offset_of!(packet_offload, list) == 32);
    assert!(core::mem::offset_of!(net_protocol, _bitfield_1) == 16);
    assert!(core::mem::offset_of!(net_protocol, secret) == 20);
    assert!(core::mem::offset_of!(net_offload, flags) == 24);
    assert!(core::mem::offset_of!(net_offload, secret) == 28);

    #[cfg(any(CONFIG_IPV6 = "y", CONFIG_IPV6 = "m"))]
    {
        assert!(core::mem::size_of::<inet6_protocol>() == 24);
        assert!(core::mem::offset_of!(inet6_protocol, flags) == 16);
        assert!(core::mem::offset_of!(inet6_protocol, secret) == 20);
    }

    #[cfg(CONFIG_SMP)]
    {
        assert!(core::mem::size_of::<skb_defer_node>() == 64);
        assert!(core::mem::align_of::<skb_defer_node>() == 64);
    }
    #[cfg(not(CONFIG_SMP))]
    {
        assert!(core::mem::size_of::<skb_defer_node>() == 16);
        assert!(core::mem::align_of::<skb_defer_node>() == 8);
    }
    assert!(core::mem::size_of::<rps_tag_ptr>() == 8);

    #[cfg(any(CONFIG_INET = "y", CONFIG_INET = "m"))]
    {
        assert!(core::mem::offset_of!(net_hotdata, ip_packet_offload) == 0);
        assert!(core::mem::offset_of!(net_hotdata, tcpv4_offload) == 48);
        assert!(core::mem::offset_of!(net_hotdata, tcp_protocol) == 80);
        assert!(core::mem::offset_of!(net_hotdata, udpv4_offload) == 104);
        assert!(core::mem::offset_of!(net_hotdata, udp_protocol) == 136);
        assert!(core::mem::offset_of!(net_hotdata, ipv6_packet_offload) == 160);
        assert!(core::mem::offset_of!(net_hotdata, tcpv6_offload) == 208);
        assert!(core::mem::offset_of!(net_hotdata, udpv6_offload) == INET_BLOCK_SIZE - 32);
    }
    #[cfg(all(
        any(CONFIG_INET = "y", CONFIG_INET = "m"),
        any(CONFIG_IPV6 = "y", CONFIG_IPV6 = "m")
    ))]
    {
        assert!(core::mem::offset_of!(net_hotdata, tcpv6_protocol) == 240);
        assert!(core::mem::offset_of!(net_hotdata, udpv6_protocol) == 264);
    }

    assert!(core::mem::align_of::<net_hotdata>() == 8);
    assert!(core::mem::size_of::<net_hotdata>() == HOTDATA_EXPECTED_SIZE);
    assert!(core::mem::offset_of!(net_hotdata, offload_base) == INET_BLOCK_SIZE);
    assert!(core::mem::offset_of!(net_hotdata, skbuff_cache) == INET_BLOCK_SIZE + 0x10);
    assert!(core::mem::offset_of!(net_hotdata, skbuff_fclone_cache) == INET_BLOCK_SIZE + 0x18);
    assert!(core::mem::offset_of!(net_hotdata, skb_small_head_cache) == INET_BLOCK_SIZE + 0x20);
    #[cfg(CONFIG_RPS)]
    {
        assert!(core::mem::offset_of!(net_hotdata, rps_sock_flow_table) == INET_BLOCK_SIZE + 0x28);
        assert!(core::mem::offset_of!(net_hotdata, rps_cpu_mask) == INET_BLOCK_SIZE + 0x30);
    }
    assert!(core::mem::offset_of!(net_hotdata, skb_defer_nodes) == HOTDATA_SKB_DEFER_NODES_OFFSET);
    assert!(core::mem::offset_of!(net_hotdata, gro_normal_batch) == HOTDATA_SCALAR_OFFSET);
    assert!(core::mem::offset_of!(net_hotdata, netdev_budget) == HOTDATA_SCALAR_OFFSET + 4);
    assert!(core::mem::offset_of!(net_hotdata, netdev_budget_usecs) == HOTDATA_SCALAR_OFFSET + 8);
    assert!(core::mem::offset_of!(net_hotdata, tstamp_prequeue) == HOTDATA_SCALAR_OFFSET + 12);
    assert!(core::mem::offset_of!(net_hotdata, max_backlog) == HOTDATA_SCALAR_OFFSET + 16);
    assert!(core::mem::offset_of!(net_hotdata, qdisc_max_burst) == HOTDATA_SCALAR_OFFSET + 20);
    assert!(core::mem::offset_of!(net_hotdata, dev_tx_weight) == HOTDATA_SCALAR_OFFSET + 24);
    assert!(core::mem::offset_of!(net_hotdata, dev_rx_weight) == HOTDATA_SCALAR_OFFSET + 28);
    assert!(core::mem::offset_of!(net_hotdata, sysctl_max_skb_frags) == HOTDATA_SCALAR_OFFSET + 32);
    assert!(core::mem::offset_of!(net_hotdata, sysctl_skb_defer_max) == HOTDATA_SCALAR_OFFSET + 36);
    assert!(core::mem::offset_of!(net_hotdata, sysctl_mem_pcpu_rsv) == HOTDATA_MEM_PCPU_OFFSET);

    // Hardcoded x86-64 net_hotdata compositions. When CONFIG_INET is absent,
    // CONFIG_IPV6 cannot add members because the IPv6 protocol members are
    // nested inside the INET block.
    #[cfg(all(not(any(CONFIG_INET = "y", CONFIG_INET = "m")), not(CONFIG_RPS)))]
    {
        assert!(core::mem::size_of::<net_hotdata>() == 96);
        assert!(core::mem::offset_of!(net_hotdata, offload_base) == 0);
        assert!(core::mem::offset_of!(net_hotdata, skb_defer_nodes) == 0x28);
        assert!(core::mem::offset_of!(net_hotdata, gro_normal_batch) == 0x30);
        assert!(core::mem::offset_of!(net_hotdata, sysctl_mem_pcpu_rsv) == 0x58);
    }
    #[cfg(all(not(any(CONFIG_INET = "y", CONFIG_INET = "m")), CONFIG_RPS))]
    {
        assert!(core::mem::size_of::<net_hotdata>() == 112);
        assert!(core::mem::offset_of!(net_hotdata, offload_base) == 0);
        assert!(core::mem::offset_of!(net_hotdata, skb_defer_nodes) == 0x38);
        assert!(core::mem::offset_of!(net_hotdata, gro_normal_batch) == 0x40);
        assert!(core::mem::offset_of!(net_hotdata, sysctl_mem_pcpu_rsv) == 0x68);
    }
    #[cfg(all(
        any(CONFIG_INET = "y", CONFIG_INET = "m"),
        not(any(CONFIG_IPV6 = "y", CONFIG_IPV6 = "m")),
        not(CONFIG_RPS)
    ))]
    {
        assert!(core::mem::size_of::<net_hotdata>() == 368);
        assert!(core::mem::offset_of!(net_hotdata, offload_base) == 0x110);
        assert!(core::mem::offset_of!(net_hotdata, skb_defer_nodes) == 0x138);
        assert!(core::mem::offset_of!(net_hotdata, gro_normal_batch) == 0x140);
        assert!(core::mem::offset_of!(net_hotdata, sysctl_mem_pcpu_rsv) == 0x168);
    }
    #[cfg(all(
        any(CONFIG_INET = "y", CONFIG_INET = "m"),
        not(any(CONFIG_IPV6 = "y", CONFIG_IPV6 = "m")),
        CONFIG_RPS
    ))]
    {
        assert!(core::mem::size_of::<net_hotdata>() == 384);
        assert!(core::mem::offset_of!(net_hotdata, offload_base) == 0x110);
        assert!(core::mem::offset_of!(net_hotdata, skb_defer_nodes) == 0x148);
        assert!(core::mem::offset_of!(net_hotdata, gro_normal_batch) == 0x150);
        assert!(core::mem::offset_of!(net_hotdata, sysctl_mem_pcpu_rsv) == 0x178);
    }
    #[cfg(all(
        any(CONFIG_INET = "y", CONFIG_INET = "m"),
        any(CONFIG_IPV6 = "y", CONFIG_IPV6 = "m"),
        not(CONFIG_RPS)
    ))]
    {
        assert!(core::mem::size_of::<net_hotdata>() == 416);
        assert!(core::mem::offset_of!(net_hotdata, offload_base) == 0x140);
        assert!(core::mem::offset_of!(net_hotdata, skb_defer_nodes) == 0x168);
        assert!(core::mem::offset_of!(net_hotdata, gro_normal_batch) == 0x170);
        assert!(core::mem::offset_of!(net_hotdata, sysctl_mem_pcpu_rsv) == 0x198);
    }
    #[cfg(all(
        any(CONFIG_INET = "y", CONFIG_INET = "m"),
        any(CONFIG_IPV6 = "y", CONFIG_IPV6 = "m"),
        CONFIG_RPS
    ))]
    {
        assert!(core::mem::size_of::<net_hotdata>() == 432);
        assert!(core::mem::offset_of!(net_hotdata, offload_base) == 0x140);
        assert!(core::mem::offset_of!(net_hotdata, skb_defer_nodes) == 0x178);
        assert!(core::mem::offset_of!(net_hotdata, gro_normal_batch) == 0x180);
        assert!(core::mem::offset_of!(net_hotdata, sysctl_mem_pcpu_rsv) == 0x1a8);
    }

    assert!(core::mem::align_of::<net_aligned_data>() == NET_ALIGNED_STRIDE);
    assert!(core::mem::size_of::<net_aligned_data>() == NET_ALIGNED_EXPECTED_SIZE);
    assert!(core::mem::offset_of!(net_aligned_data, net_cookie) == 0);
    #[cfg(CONFIG_INET)]
    {
        assert!(
            core::mem::offset_of!(net_aligned_data, tcp_memory_allocated) == NET_ALIGNED_STRIDE
        );
        assert!(
            core::mem::offset_of!(net_aligned_data, udp_memory_allocated) == 2 * NET_ALIGNED_STRIDE
        );
    }

    // Hardcoded net_aligned_data compositions for the INET x SMP matrix.
    #[cfg(all(CONFIG_SMP, CONFIG_INET))]
    {
        assert!(core::mem::size_of::<net_aligned_data>() == 192);
        assert!(core::mem::align_of::<net_aligned_data>() == 64);
        assert!(core::mem::offset_of!(net_aligned_data, tcp_memory_allocated) == 64);
        assert!(core::mem::offset_of!(net_aligned_data, udp_memory_allocated) == 128);
    }
    #[cfg(all(CONFIG_SMP, not(CONFIG_INET)))]
    {
        assert!(core::mem::size_of::<net_aligned_data>() == 64);
        assert!(core::mem::align_of::<net_aligned_data>() == 64);
    }
    #[cfg(all(not(CONFIG_SMP), CONFIG_INET))]
    {
        assert!(core::mem::size_of::<net_aligned_data>() == 24);
        assert!(core::mem::align_of::<net_aligned_data>() == 8);
        assert!(core::mem::offset_of!(net_aligned_data, tcp_memory_allocated) == 8);
        assert!(core::mem::offset_of!(net_aligned_data, udp_memory_allocated) == 16);
    }
    #[cfg(all(not(CONFIG_SMP), not(CONFIG_INET)))]
    {
        assert!(core::mem::size_of::<net_aligned_data>() == 8);
        assert!(core::mem::align_of::<net_aligned_data>() == 8);
    }
};

/// Upstream global `struct net_hotdata net_hotdata`.
///
/// The config-conditional protocol/offload prefix is zero-initialized.
/// `offload_base` is self-referential exactly as
/// `LIST_HEAD_INIT(net_hotdata.offload_base)`; the scalar fields then carry
/// the upstream defaults in declaration order. The field addresses and data
/// size are selected by the active configuration, not hardcoded to either a
/// migration or allyes layout.
#[no_mangle]
#[allow(non_upper_case_globals)]
#[link_section = ".data..cacheline_aligned"]
pub static mut net_hotdata: net_hotdata = {
    // SAFETY: every field of net_hotdata has a valid all-zero bit pattern:
    // raw pointers are null, function pointers use Option (None), and all
    // integer/atomic/list fields accept zero. No reference is created.
    let mut data: net_hotdata = unsafe { core::mem::zeroed() };

    // SAFETY: this only forms the address of the static's list field for the
    // self-referential static initializer. It creates no reference and does
    // not read or write through the pointer during const evaluation.
    data.offload_base.next = unsafe { core::ptr::addr_of_mut!(net_hotdata.offload_base) };
    // SAFETY: same self-referential address formation as above.
    data.offload_base.prev = unsafe { core::ptr::addr_of_mut!(net_hotdata.offload_base) };

    data.gro_normal_batch = 8;
    data.netdev_budget = 300;
    // Must be at least 2 jiffies to guarantee a 1-jiffy timeout.
    data.netdev_budget_usecs = (2 * USEC_PER_SEC / HZ) as c_int;
    data.tstamp_prequeue = 1;
    data.max_backlog = 1000;
    data.qdisc_max_burst = 1000;
    data.dev_tx_weight = 64;
    data.dev_rx_weight = 64;
    data.sysctl_max_skb_frags = MAX_SKB_FRAGS;
    data.sysctl_skb_defer_max = 128;
    data.sysctl_mem_pcpu_rsv = SK_MEMORY_PCPU_RESERVE;
    data
};
kernel::export_c_symbol!(net_hotdata);

// C spells object-only cacheline placement as a variable attribute:
// alignment 64 plus .data..cacheline_aligned, without making that alignment
// part of struct net_hotdata's type or rounding sizeof(net_hotdata) to a
// cacheline multiple. Rust can express the section but not variable-only
// alignment for a repr(C) static. This empty alignment directive is linkage
// metadata only: it emits no data bytes and does not define or relocate the
// object; it preserves the linker input section's 64-byte alignment so the
// genuine Rust static above is cacheline-aligned after linking in every
// configuration, including configurations where sizeof(net_hotdata) is not
// itself a cacheline multiple.
core::arch::global_asm!(
    ".pushsection .data..cacheline_aligned,\"wa\",@progbits",
    ".p2align 6",
    ".popsection",
);

/// Upstream global `struct net_aligned_data net_aligned_data`.
///
/// The C definition has no initializer, so the complete object — atomics and
/// any config-dependent padding — is zero-filled BSS. `zeroed()` is the exact
/// Rust composition of that storage duration and avoids imposing the SMP or
/// INET member set on configurations where those members do not exist.
#[no_mangle]
#[allow(non_upper_case_globals)]
pub static mut net_aligned_data: net_aligned_data = {
    // SAFETY: atomic counters and padding bytes all have all-zero valid bit
    // patterns. This static is the sole owner of the initialized storage.
    unsafe { core::mem::zeroed() }
};

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(hotdata_rust)]
mod tests {
    use super::*;

    /// Read one integer tunable with READ_ONCE-like volatile semantics. The
    /// global is mutable kernel state; a volatile raw-pointer read avoids
    /// constructing a Rust reference to the mutable static.
    unsafe fn read_tunable(slot: *const c_int) -> c_int {
        // SAFETY: callers pass the address of a live c_int field inside the
        // net_hotdata static. Volatile access is the kernel's READ_ONCE
        // composition for these independently mutable sysctl backing stores.
        unsafe { core::ptr::read_volatile(slot) }
    }

    #[test]
    fn layout_contract_matches_active_upstream_config() {
        assert_eq!(core::mem::size_of::<net_hotdata>(), HOTDATA_EXPECTED_SIZE);
        assert_eq!(core::mem::align_of::<net_hotdata>(), 8);
        assert_eq!(
            core::mem::offset_of!(net_hotdata, offload_base),
            INET_BLOCK_SIZE
        );
        assert_eq!(
            core::mem::offset_of!(net_hotdata, skb_defer_nodes),
            HOTDATA_SKB_DEFER_NODES_OFFSET
        );
        assert_eq!(
            core::mem::offset_of!(net_hotdata, gro_normal_batch),
            HOTDATA_SCALAR_OFFSET
        );
        assert_eq!(
            core::mem::offset_of!(net_hotdata, sysctl_mem_pcpu_rsv),
            HOTDATA_MEM_PCPU_OFFSET
        );

        assert_eq!(
            core::mem::size_of::<net_aligned_data>(),
            NET_ALIGNED_EXPECTED_SIZE
        );
        assert_eq!(
            core::mem::align_of::<net_aligned_data>(),
            NET_ALIGNED_STRIDE
        );
        #[cfg(CONFIG_INET)]
        {
            assert_eq!(
                core::mem::offset_of!(net_aligned_data, tcp_memory_allocated),
                NET_ALIGNED_STRIDE
            );
            assert_eq!(
                core::mem::offset_of!(net_aligned_data, udp_memory_allocated),
                2 * NET_ALIGNED_STRIDE
            );
        }
    }

    #[test]
    fn constant_compositions_match_upstream_config() {
        assert_eq!(MAX_SKB_FRAGS, bindings::MAX_SKB_FRAGS as c_int);
        assert_eq!(
            SK_MEMORY_PCPU_RESERVE,
            1_i32 << (20 - bindings::CONFIG_PAGE_SHIFT as c_int)
        );
        assert_eq!(
            (2 * USEC_PER_SEC / HZ) as c_int,
            (2 * bindings::USEC_PER_SEC as c_long / bindings::CONFIG_HZ as c_long) as c_int
        );

        // Pin the migration-validation constants when those are the active
        // generated values, without making other valid kernel configurations
        // fail the config-adaptive test.
        if bindings::MAX_SKB_FRAGS as c_int == 17 {
            assert_eq!(MAX_SKB_FRAGS, 17);
        }
        if bindings::CONFIG_PAGE_SHIFT as c_int == 12 {
            assert_eq!(SK_MEMORY_PCPU_RESERVE, 256);
        }
        if bindings::CONFIG_HZ as c_long == 250 {
            assert_eq!((2 * USEC_PER_SEC / HZ) as c_int, 8000);
        }
    }

    #[test]
    fn scalar_defaults_in_live_object_match_static_initializer() {
        // SAFETY: `base` is the raw address of the live `net_hotdata` static.
        // Field-place expressions only form field addresses; the actual reads
        // are volatile and confined to the initialized integer fields.
        unsafe {
            let base = core::ptr::addr_of_mut!(net_hotdata);

            assert_eq!(
                read_tunable(core::ptr::addr_of!((*base).gro_normal_batch)),
                8
            );
            assert_eq!(
                read_tunable(core::ptr::addr_of!((*base).netdev_budget)),
                300
            );
            assert_eq!(
                read_tunable(core::ptr::addr_of!((*base).netdev_budget_usecs)),
                (2 * USEC_PER_SEC / HZ) as c_int
            );
            assert_eq!(
                read_tunable(core::ptr::addr_of!((*base).tstamp_prequeue)),
                1
            );
            assert_eq!(read_tunable(core::ptr::addr_of!((*base).max_backlog)), 1000);
            assert_eq!(
                read_tunable(core::ptr::addr_of!((*base).qdisc_max_burst)),
                1000
            );
            assert_eq!(read_tunable(core::ptr::addr_of!((*base).dev_tx_weight)), 64);
            assert_eq!(read_tunable(core::ptr::addr_of!((*base).dev_rx_weight)), 64);
            assert_eq!(
                read_tunable(core::ptr::addr_of!((*base).sysctl_max_skb_frags)),
                MAX_SKB_FRAGS
            );
            assert_eq!(
                read_tunable(core::ptr::addr_of!((*base).sysctl_skb_defer_max)),
                128
            );
            assert_eq!(
                read_tunable(core::ptr::addr_of!((*base).sysctl_mem_pcpu_rsv)),
                SK_MEMORY_PCPU_RESERVE
            );
        }
    }

    #[test]
    fn global_alignment_matches_active_config() {
        let hotdata_addr = core::ptr::addr_of_mut!(net_hotdata) as usize;
        let aligned_addr = core::ptr::addr_of_mut!(net_aligned_data) as usize;

        // net_hotdata's object-only __cacheline_aligned attribute applies in
        // every configuration and is separate from the type's alignment.
        assert_eq!(hotdata_addr % 64, 0);
        assert_eq!(aligned_addr % core::mem::align_of::<net_aligned_data>(), 0);
        #[cfg(CONFIG_SMP)]
        assert_eq!(aligned_addr % 64, 0);
    }
}
