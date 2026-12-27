// SPDX-License-Identifier: GPL-2.0
//! Pure-Rust migration of Linux 7.3.7 net/ipv6/ip6_icmp.c — exact transcription.
//! No C fallback implementation, no C export shim.
//!
//! Upstream compiles the whole contents of this unit only under
//! `IS_ENABLED(CONFIG_IPV6) && IS_ENABLED(CONFIG_NF_NAT)`. This file preserves
//! that outer conditional with the kernel build's Rust cfg surface: both
//! built-in (`y`) and module (`m`) values satisfy the predicate. Consequently,
//! in the migration validation configuration — where both options are absent —
//! this object intentionally has no `icmpv6_ndo_send` implementation or export,
//! exactly like the corresponding C compilation. The conntrack-dependent
//! implementation is retained unchanged in structure for configurations that
//! enable it. The direct-send/no-op `icmpv6_ndo_send` fallbacks in
//! `include/linux/icmpv6.h` are caller-side inline substitutions selected by
//! that header; they are not definitions in this compilation unit and must not
//! add an object-level export here.
//!
//! When the guard is enabled, socket-buffer access uses the target build's
//! generated `bindings::sk_buff`, so conditional header layout follows the same
//! configuration as C rather than a fixed oracle-layout facade. The bindgen
//! surface does not expose `struct nf_conn`; that unavoidable manual mirror is
//! instead structural and cfg-adaptive through the lock/zone members that
//! determine the tuplehash/status offsets.

/// Exact Rust cfg transcription of upstream's outer
/// `IS_ENABLED(CONFIG_IPV6) && IS_ENABLED(CONFIG_NF_NAT)` guard.
#[cfg(all(
    any(CONFIG_IPV6 = "y", CONFIG_IPV6 = "m"),
    any(CONFIG_NF_NAT = "y", CONFIG_NF_NAT = "m")
))]
mod ipv6_nat_impl {
    use kernel::bindings;
    use kernel::ffi::{c_char, c_int, c_uchar, c_uint, c_ulong, c_void};
    // Needed only to resolve the configuration-gated KUnit attribute macro.
    #[allow(unused_imports)]
    use kernel::prelude::kunit_tests;

    const NFCT_INFOMASK: c_ulong = 7;
    const NFCT_PTRMASK: c_ulong = !NFCT_INFOMASK;

    const IPS_SRC_NAT: c_ulong = 1 << 4;
    const IPS_DST_NAT: c_ulong = 1 << 5;
    const IPS_NAT_MASK: c_ulong = IPS_DST_NAT | IPS_SRC_NAT;

    #[allow(dead_code)]
    const IP_CT_NEW: c_int = 2;
    const IP_CT_IS_REPLY: c_int = 3;
    #[allow(dead_code)]
    const IP_CT_ESTABLISHED_REPLY: c_int = 3;
    #[allow(dead_code)]
    const IP_CT_RELATED_REPLY: c_int = 4;
    #[allow(dead_code)]
    const IP_CT_UNTRACKED: c_int = 7;

    const IP_CT_DIR_ORIGINAL: c_int = 0;
    const IP_CT_DIR_REPLY: c_int = 1;

    #[allow(dead_code, non_camel_case_types)]
    #[repr(C)]
    #[derive(Copy, Clone)]
    struct in_addr {
        s_addr: u32,
    }

    #[allow(dead_code, non_camel_case_types)]
    #[repr(C)]
    #[derive(Copy, Clone)]
    union nf_inet_addr {
        all: [u32; 4],
        ip: u32,
        ip6: [u32; 4],
        r#in: in_addr,
        in6: bindings::in6_addr,
    }

    #[allow(dead_code, non_camel_case_types)]
    #[repr(C)]
    #[derive(Copy, Clone)]
    struct nf_conntrack_man_proto_port {
        port: u16,
    }

    #[allow(dead_code, non_camel_case_types)]
    #[repr(C)]
    #[derive(Copy, Clone)]
    struct nf_conntrack_man_proto_id {
        id: u16,
    }

    #[allow(dead_code, non_camel_case_types)]
    #[repr(C)]
    #[derive(Copy, Clone)]
    struct nf_conntrack_man_proto_key {
        key: u16,
    }

    #[allow(dead_code, non_camel_case_types)]
    #[repr(C)]
    #[derive(Copy, Clone)]
    union nf_conntrack_man_proto {
        all: u16,
        tcp: nf_conntrack_man_proto_port,
        udp: nf_conntrack_man_proto_port,
        icmp: nf_conntrack_man_proto_id,
        dccp: nf_conntrack_man_proto_port,
        sctp: nf_conntrack_man_proto_port,
        gre: nf_conntrack_man_proto_key,
    }

    #[allow(dead_code, non_camel_case_types)]
    #[repr(C)]
    #[derive(Copy, Clone)]
    struct nf_conntrack_man {
        u3: nf_inet_addr,
        u: nf_conntrack_man_proto,
        l3num: u16,
    }

    #[allow(dead_code, non_camel_case_types)]
    #[repr(C)]
    #[derive(Copy, Clone)]
    struct nf_conntrack_tuple_dst_proto_port {
        port: u16,
    }

    #[allow(dead_code, non_camel_case_types)]
    #[repr(C)]
    #[derive(Copy, Clone)]
    struct nf_conntrack_tuple_dst_proto_icmp {
        type_: u8,
        code: u8,
    }

    #[allow(dead_code, non_camel_case_types)]
    #[repr(C)]
    #[derive(Copy, Clone)]
    struct nf_conntrack_tuple_dst_proto_key {
        key: u16,
    }

    #[allow(dead_code, non_camel_case_types)]
    #[repr(C)]
    #[derive(Copy, Clone)]
    union nf_conntrack_tuple_dst_proto {
        all: u16,
        tcp: nf_conntrack_tuple_dst_proto_port,
        udp: nf_conntrack_tuple_dst_proto_port,
        icmp: nf_conntrack_tuple_dst_proto_icmp,
        dccp: nf_conntrack_tuple_dst_proto_port,
        sctp: nf_conntrack_tuple_dst_proto_port,
        gre: nf_conntrack_tuple_dst_proto_key,
    }

    /// Empty C struct used only as a hash-offset marker. GNU C gives it size
    /// zero and alignment one, as does this Rust unit struct.
    #[allow(dead_code, non_camel_case_types)]
    #[repr(C)]
    #[derive(Copy, Clone)]
    struct nfct_hash_offsetend;

    #[allow(dead_code, non_camel_case_types)]
    #[repr(C)]
    #[derive(Copy, Clone)]
    struct nf_conntrack_tuple_dst {
        u3: nf_inet_addr,
        u: nf_conntrack_tuple_dst_proto,
        protonum: u8,
        __nfct_hash_offsetend: nfct_hash_offsetend,
        dir: u8,
    }

    #[allow(dead_code, non_camel_case_types)]
    #[repr(C)]
    #[derive(Copy, Clone)]
    struct nf_conntrack_tuple {
        src: nf_conntrack_man,
        dst: nf_conntrack_tuple_dst,
    }

    #[allow(dead_code, non_camel_case_types)]
    #[repr(C)]
    #[derive(Copy, Clone)]
    struct hlist_nulls_node {
        next: *mut hlist_nulls_node,
        pprev: *mut *mut hlist_nulls_node,
    }

    #[allow(dead_code, non_camel_case_types)]
    #[repr(C)]
    #[derive(Copy, Clone)]
    struct nf_conntrack_tuple_hash {
        hnnode: hlist_nulls_node,
        tuple: nf_conntrack_tuple,
    }

    /// `struct nf_conntrack` from linux/netfilter/nf_conntrack_common.h.
    #[allow(dead_code, non_camel_case_types)]
    #[repr(C)]
    #[derive(Copy, Clone)]
    struct nf_conntrack {
        use_: bindings::refcount_t,
    }

    /// x86 SMP `arch_spinlock_t` (qspinlock): one atomic u32.
    #[cfg(CONFIG_SMP)]
    #[allow(dead_code, non_camel_case_types)]
    #[repr(C)]
    #[derive(Copy, Clone)]
    struct arch_spinlock_t {
        val: bindings::atomic_t,
    }

    /// UP+DEBUG_SPINLOCK `arch_spinlock_t`.
    #[cfg(all(not(CONFIG_SMP), CONFIG_DEBUG_SPINLOCK))]
    #[allow(dead_code, non_camel_case_types)]
    #[repr(C)]
    #[derive(Copy, Clone)]
    struct arch_spinlock_t {
        slock: c_uint,
    }

    /// UP without DEBUG_SPINLOCK has an empty `arch_spinlock_t` in GNU C.
    #[cfg(all(not(CONFIG_SMP), not(CONFIG_DEBUG_SPINLOCK)))]
    #[allow(dead_code, non_camel_case_types)]
    #[repr(C)]
    #[derive(Copy, Clone)]
    struct arch_spinlock_t {}

    /// `struct lockdep_map` layout. Pointer target types do not affect layout,
    /// so the opaque class-key/class pointers are represented as void pointers.
    #[allow(dead_code, non_camel_case_types)]
    #[repr(C)]
    #[derive(Copy, Clone)]
    struct lockdep_map {
        key: *mut c_void,
        class_cache: [*mut c_void; 2],
        name: *const c_char,
        wait_type_outer: u8,
        wait_type_inner: u8,
        lock_type: u8,
        #[cfg(CONFIG_LOCK_STAT)]
        cpu: c_int,
        #[cfg(CONFIG_LOCK_STAT)]
        ip: c_ulong,
    }

    /// `struct raw_spinlock` with the upstream SMP/UP and lock-debug
    /// conditional fields selected by Rust cfgs.
    #[allow(dead_code, non_camel_case_types)]
    #[repr(C)]
    #[derive(Copy, Clone)]
    struct raw_spinlock_t {
        raw_lock: arch_spinlock_t,
        #[cfg(CONFIG_DEBUG_SPINLOCK)]
        magic: c_uint,
        #[cfg(CONFIG_DEBUG_SPINLOCK)]
        owner_cpu: c_uint,
        #[cfg(CONFIG_DEBUG_SPINLOCK)]
        owner: *mut c_void,
        #[cfg(CONFIG_DEBUG_LOCK_ALLOC)]
        dep_map: lockdep_map,
    }

    /// Overlay alternative inside non-RT `spinlock_t`. Its padding is exactly
    /// upstream `LOCK_PADSIZE`, `offsetof(struct raw_spinlock, dep_map)`.
    #[cfg(all(not(CONFIG_PREEMPT_RT), CONFIG_DEBUG_LOCK_ALLOC))]
    #[allow(dead_code, non_camel_case_types)]
    #[repr(C)]
    #[derive(Copy, Clone)]
    struct spinlock_dep_map_overlay {
        padding: [u8; core::mem::offset_of!(raw_spinlock_t, dep_map)],
        dep_map: lockdep_map,
    }

    /// Non-RT `spinlock_t`: a union of the raw lock and the lockdep overlay.
    #[cfg(not(CONFIG_PREEMPT_RT))]
    #[allow(dead_code, non_camel_case_types)]
    #[repr(C)]
    #[derive(Copy, Clone)]
    union spinlock_t {
        rlock: raw_spinlock_t,
        #[cfg(CONFIG_DEBUG_LOCK_ALLOC)]
        dep_map_overlay: spinlock_dep_map_overlay,
    }

    #[allow(dead_code, non_camel_case_types)]
    #[repr(C)]
    #[derive(Copy, Clone)]
    struct rb_root {
        rb_node: *mut c_void,
    }

    #[allow(dead_code, non_camel_case_types)]
    #[repr(C)]
    #[derive(Copy, Clone)]
    struct rb_root_cached {
        rb_root: rb_root,
        rb_leftmost: *mut c_void,
    }

    /// PREEMPT_RT spinlock backing, `struct rt_mutex_base`.
    #[cfg(CONFIG_PREEMPT_RT)]
    #[allow(dead_code, non_camel_case_types)]
    #[repr(C)]
    #[derive(Copy, Clone)]
    struct rt_mutex_base {
        wait_lock: raw_spinlock_t,
        waiters: rb_root_cached,
        owner: *mut c_void,
    }

    /// PREEMPT_RT `spinlock_t`.
    #[cfg(CONFIG_PREEMPT_RT)]
    #[allow(dead_code, non_camel_case_types)]
    #[repr(C)]
    #[derive(Copy, Clone)]
    struct spinlock_t {
        lock: rt_mutex_base,
        #[cfg(CONFIG_DEBUG_LOCK_ALLOC)]
        dep_map: lockdep_map,
    }

    /// `struct nf_conntrack_zone` when connection-tracking zones are enabled.
    #[cfg(CONFIG_NF_CONNTRACK_ZONES)]
    #[allow(dead_code, non_camel_case_types)]
    #[repr(C)]
    #[derive(Copy, Clone)]
    struct nf_conntrack_zone {
        id: u16,
        flags: u8,
        dir: u8,
    }

    /// Exact upstream prefix of `struct nf_conn` through `status`.
    ///
    /// Unlike a fixed padding facade, the preceding `ct_general`, `lock`,
    /// `timeout`, and optional `zone` members are represented structurally so
    /// tuplehash/status placement follows the same config conditionals as the
    /// upstream headers. Members after `status` are irrelevant to this unit.
    #[allow(dead_code, non_camel_case_types)]
    #[repr(C)]
    struct nf_conn {
        ct_general: nf_conntrack,
        lock: spinlock_t,
        timeout: u32,
        #[cfg(CONFIG_NF_CONNTRACK_ZONES)]
        zone: nf_conntrack_zone,
        tuplehash: [nf_conntrack_tuple_hash; 2],
        status: c_ulong,
    }

    /// Upstream fixed IPv6 header. The first byte is the upstream
    /// `priority:4/version:4` little-endian bitfield pair in byte storage.
    #[allow(dead_code, non_camel_case_types)]
    #[repr(C)]
    #[derive(Copy, Clone)]
    struct ipv6hdr {
        priority_version: u8,
        flow_lbl: [u8; 3],
        payload_len: u16,
        nexthdr: u8,
        hop_limit: u8,
        saddr: bindings::in6_addr,
        daddr: bindings::in6_addr,
    }

    /// Upstream `struct inet6_skb_parm`; `dsthao` follows the upstream
    /// `CONFIG_IPV6_MIP6 || CONFIG_IPV6_MIP6_MODULE` conditional exactly.
    #[allow(dead_code, non_camel_case_types)]
    #[repr(C)]
    #[derive(Copy, Clone)]
    struct inet6_skb_parm {
        iif: c_int,
        ra: u16,
        dst0: u16,
        srcrt: u16,
        dst1: u16,
        lastopt: u16,
        nhoff: u16,
        flags: u16,
        #[cfg(any(CONFIG_IPV6_MIP6 = "y", CONFIG_IPV6_MIP6 = "m"))]
        dsthao: u16,
        frag_max_size: u16,
        srhoff: u16,
    }

    const _: () = {
        assert!(core::mem::size_of::<nf_inet_addr>() == 16);
        assert!(core::mem::size_of::<nf_conntrack_man>() == 20);
        assert!(core::mem::size_of::<nf_conntrack_tuple>() == 40);
        assert!(core::mem::size_of::<nf_conntrack_tuple_hash>() == 0x38);
        assert!(core::mem::offset_of!(nf_conntrack_tuple_hash, tuple) == 0x10);
        assert!(
            core::mem::offset_of!(nf_conn, status)
                == core::mem::offset_of!(nf_conn, tuplehash) + 2 * 0x38
        );
        assert!(core::mem::align_of::<nf_conn>() >= 8);

        // Cross-check the allyesconfig oracle layout when compiling with that
        // exact lock/zone feature set. These offsets were independently
        // confirmed in the oracle disassembly.
        #[cfg(all(
            CONFIG_SMP,
            not(CONFIG_PREEMPT_RT),
            CONFIG_DEBUG_SPINLOCK,
            CONFIG_DEBUG_LOCK_ALLOC,
            CONFIG_LOCK_STAT,
            CONFIG_NF_CONNTRACK_ZONES
        ))]
        {
            assert!(core::mem::offset_of!(nf_conn, tuplehash) == 0x58);
            assert!(core::mem::offset_of!(nf_conn, status) == 0xc8);
        }

        assert!(core::mem::size_of::<ipv6hdr>() == 40);
        assert!(core::mem::offset_of!(ipv6hdr, saddr) == 8);
        assert!(core::mem::offset_of!(ipv6hdr, daddr) == 24);
        assert!(core::mem::size_of::<inet6_skb_parm>() == 24);
    };

    unsafe extern "C" {
        /// Upstream net/ipv6/icmp.c — exported extern, not inline. Bindgen
        /// debt: linux/icmpv6.h is not in the helper-header allowlist.
        fn icmp6_send(
            skb: *mut bindings::sk_buff,
            type_: u8,
            code: u8,
            info: u32,
            force_saddr: *const bindings::in6_addr,
            parm: *const inet6_skb_parm,
        );

        /// Upstream net/core/skbuff.c extern under CONFIG_TRACEPOINTS.
        #[cfg(CONFIG_TRACEPOINTS)]
        fn consume_skb(skb: *mut bindings::sk_buff);
    }

    /// No-tracepoints upstream `consume_skb` inline composition:
    /// `kfree_skb()` -> `kfree_skb_reason()` -> `sk_skb_reason_drop(NULL, ...)`.
    #[cfg(not(CONFIG_TRACEPOINTS))]
    #[inline(always)]
    unsafe fn consume_skb(skb: *mut bindings::sk_buff) {
        // SAFETY: forwarded upstream consume_skb contract. The constant is
        // SKB_DROP_REASON_NOT_SPECIFIED and the NULL sock matches kfree_skb.
        unsafe {
            bindings::sk_skb_reason_drop(
                core::ptr::null(),
                skb,
                bindings::skb_drop_reason_SKB_DROP_REASON_NOT_SPECIFIED,
            );
        }
    }

    /// READ_ONCE semantics — volatile load, no additional ordering.
    #[inline(always)]
    unsafe fn read_once<T: Copy>(ptr: *const T) -> T {
        // SAFETY: the caller guarantees a valid readable object; volatility is
        // the complete upstream READ_ONCE contract here.
        unsafe { core::ptr::read_volatile(ptr) }
    }

    /// Upstream refcount_read composition: atomic_read of refs as unsigned int.
    #[inline(always)]
    unsafe fn refcount_read(refcount: *const bindings::refcount_t) -> c_uint {
        // SAFETY: the caller supplies a valid refcount member; atomic_read is
        // the same single-copy counter load on this target.
        unsafe { read_once(core::ptr::addr_of!((*refcount).refs.counter)) as c_uint }
    }

    /// Upstream skb_shared inline: users differs from one.
    #[inline(always)]
    unsafe fn skb_shared(skb: *const bindings::sk_buff) -> bool {
        // SAFETY: upstream contract, skb is valid.
        unsafe { refcount_read(core::ptr::addr_of!((*skb).users)) != 1 }
    }

    /// Upstream skb_get_nfct inline under IS_ENABLED(CONFIG_NF_CONNTRACK).
    /// Valid NAT configurations imply conntrack through Kconfig, but retain
    /// the header's own conditional composition rather than relying on that
    /// dependency in the translation.
    #[cfg(any(CONFIG_NF_CONNTRACK = "y", CONFIG_NF_CONNTRACK = "m"))]
    #[inline(always)]
    unsafe fn skb_get_nfct(skb: *const bindings::sk_buff) -> c_ulong {
        // SAFETY: upstream contract, skb is valid. This is intentionally the
        // plain load used upstream, not READ_ONCE.
        unsafe { (*skb)._nfct }
    }

    /// Upstream no-conntrack skb_get_nfct inline fallback.
    #[cfg(not(any(CONFIG_NF_CONNTRACK = "y", CONFIG_NF_CONNTRACK = "m")))]
    #[inline(always)]
    unsafe fn skb_get_nfct(skb: *const bindings::sk_buff) -> c_ulong {
        let _ = skb;
        0
    }

    /// Upstream nf_ct_get inline: low three bits are ctinfo, upper bits pointer.
    #[inline(always)]
    unsafe fn nf_ct_get(
        skb: *const bindings::sk_buff,
        ctinfo: *mut c_int,
    ) -> *mut nf_conn {
        // SAFETY: upstream contract, skb and ctinfo are valid writable objects.
        unsafe {
            let nfct = skb_get_nfct(skb);
            *ctinfo = (nfct & NFCT_INFOMASK) as c_int;
            (nfct & NFCT_PTRMASK) as *mut nf_conn
        }
    }

    /// Access the generated mirror of upstream `struct_group(headers, ...)`.
    ///
    /// # Safety
    ///
    /// Upstream contract: `skb` must be valid. The `headers` alternative is the
    /// active representation of this anonymous union for an sk_buff.
    #[inline(always)]
    unsafe fn skb_headers(
        skb: *const bindings::sk_buff,
    ) -> *const bindings::sk_buff__bindgen_ty_4__bindgen_ty_2 {
        // SAFETY: upstream accesses the headers struct-group directly; the
        // generated union-field projection is the same object storage.
        unsafe { (*skb).__bindgen_anon_4.headers.as_ref() }
    }

    /// Upstream skb_network_header inline: head plus head-relative u16 offset.
    #[inline(always)]
    unsafe fn skb_network_header(skb: *const bindings::sk_buff) -> *mut c_uchar {
        // SAFETY: upstream contract, skb is valid. wrapping_add preserves the
        // object code's machine arithmetic even for a corrupt head/offset pair.
        unsafe { (*skb).head.wrapping_add((*skb_headers(skb)).network_header as usize) }
    }

    /// Upstream skb_tail_pointer inline in NET_SKBUFF_DATA_USES_OFFSET mode.
    #[inline(always)]
    unsafe fn skb_tail_pointer(skb: *const bindings::sk_buff) -> *mut c_uchar {
        // SAFETY: upstream contract, skb is valid; see wrapping_add note above.
        unsafe { (*skb).head.wrapping_add((*skb).tail as usize) }
    }

    /// Upstream skb_network_offset inline. The object performs a machine
    /// pointer subtraction and consumes the low 32 bits as the int result.
    #[inline(always)]
    unsafe fn skb_network_offset(skb: *const bindings::sk_buff) -> c_int {
        // SAFETY: upstream contract, skb is valid.
        unsafe {
            (skb_network_header(skb) as usize).wrapping_sub((*skb).data as usize) as c_int
        }
    }

    /// Upstream ipv6_hdr inline cast.
    #[inline(always)]
    unsafe fn ipv6_hdr(skb: *const bindings::sk_buff) -> *mut ipv6hdr {
        // SAFETY: validity of the network header is established by the caller,
        // exactly as in the C unit.
        unsafe { skb_network_header(skb).cast::<ipv6hdr>() }
    }

    /// Upstream CTINFO2DIR macro.
    #[inline(always)]
    fn ctinfo2dir(ctinfo: c_int) -> c_int {
        if ctinfo >= IP_CT_IS_REPLY {
            IP_CT_DIR_REPLY
        } else {
            IP_CT_DIR_ORIGINAL
        }
    }

    /// Send an ICMPv6 message, temporarily substituting the conntrack NAT source
    /// address when the input packet is subject to NAT.
    ///
    /// This is the exact upstream net/ipv6/ip6_icmp.c control flow: direct send
    /// for no conntrack/non-NAT; clone shared packets before editing; validate
    /// the fixed IPv6 header and writability; replace source, send, restore, then
    /// consume only the clone reference.
    ///
    /// # Safety
    ///
    /// Upstream contract: `skb_in` must be a valid socket buffer when non-NULL;
    /// if it carries conntrack, the tagged `_nfct` pointer must reference a valid
    /// conntrack entry whose NAT tuples are initialized.
    ///
    /// NOTE: `#[no_mangle]` rather than `#[export]` because `linux/icmpv6.h` is
    /// absent from the bindgen helper-header allowlist. This is tracked binding
    /// debt; the prototype is manually exact against the upstream header.
    #[no_mangle]
    pub(crate) unsafe extern "C" fn icmpv6_ndo_send(
        mut skb_in: *mut bindings::sk_buff,
        type_: u8,
        code: u8,
        info: u32,
    ) {
        // SAFETY: all raw-pointer uses follow the upstream contract in the
        // function's safety documentation. No ownership is taken of `skb_in`;
        // only a successfully created clone is consumed at the upstream `out` path.
        unsafe {
            let parm = inet6_skb_parm {
                iif: 0,
                ra: 0,
                dst0: 0,
                srcrt: 0,
                dst1: 0,
                lastopt: 0,
                nhoff: 0,
                flags: 0,
                #[cfg(any(CONFIG_IPV6_MIP6 = "y", CONFIG_IPV6_MIP6 = "m"))]
                dsthao: 0,
                frag_max_size: 0,
                srhoff: 0,
            };
            let mut cloned_skb: *mut bindings::sk_buff = core::ptr::null_mut();
            let mut ctinfo: c_int = 0;
            let ct = nf_ct_get(skb_in, core::ptr::addr_of_mut!(ctinfo));

            if ct.is_null() || (read_once(core::ptr::addr_of!((*ct).status)) & IPS_NAT_MASK) == 0 {
                icmp6_send(
                    skb_in,
                    type_,
                    code,
                    info,
                    core::ptr::null(),
                    core::ptr::addr_of!(parm),
                );
                return;
            }

            if skb_shared(skb_in) {
                skb_in = bindings::skb_clone(skb_in, bindings::GFP_ATOMIC);
                cloned_skb = skb_in;
            }

            if !(skb_in.is_null()
                || (skb_network_header(skb_in) as usize) < ((*skb_in).head as usize)
                || (skb_network_header(skb_in)
                    .wrapping_add(core::mem::size_of::<ipv6hdr>()) as usize)
                    > (skb_tail_pointer(skb_in) as usize)
                || bindings::skb_ensure_writable(
                    skb_in,
                    skb_network_offset(skb_in)
                        .wrapping_add(core::mem::size_of::<ipv6hdr>() as c_int)
                        as c_uint,
                ) != 0)
            {
                let orig_ip = (*ipv6_hdr(skb_in)).saddr;
                let dir = ctinfo2dir(ctinfo) as usize;
                // CTINFO2DIR is exactly zero or one, so this stays within the
                // two-entry upstream tuplehash array without a Rust bounds panic.
                let tuplehash = (*ct).tuplehash.as_ptr().add(dir);
                (*ipv6_hdr(skb_in)).saddr = (*tuplehash).tuple.src.u3.in6;
                icmp6_send(
                    skb_in,
                    type_,
                    code,
                    info,
                    core::ptr::null(),
                    core::ptr::addr_of!(parm),
                );
                (*ipv6_hdr(skb_in)).saddr = orig_ip;
            }

            consume_skb(cloned_skb);
        }
    }
    kernel::export_c_symbol!(icmpv6_ndo_send);

    #[cfg(all(
        any(CONFIG_KUNIT = "y", CONFIG_KUNIT = "m"),
        any(CONFIG_NF_CONNTRACK = "y", CONFIG_NF_CONNTRACK = "m")
    ))]
    #[kunit_tests(ip6_icmp_rust)]
    mod tests {
        use super::*;

        const IP_CT_ESTABLISHED: c_int = 0;
        const IP_CT_RELATED: c_int = 1;

        fn in6(bytes: [u8; 16]) -> bindings::in6_addr {
            bindings::in6_addr {
                in6_u: bindings::in6_addr__bindgen_ty_1 { u6_addr8: bytes },
            }
        }

        unsafe fn in6_bytes(addr: bindings::in6_addr) -> [u8; 16] {
            // SAFETY: the u6_addr8 union arm is valid for every in6_addr bit
            // pattern and is the byte representation used by the tests.
            unsafe { addr.in6_u.u6_addr8 }
        }

        /// Linear-skb `skb_put` composition for a freshly allocated test skb.
        /// The caller guarantees `len` fits in the allocation.
        unsafe fn test_skb_put(skb: *mut bindings::sk_buff, len: c_uint) -> *mut c_uchar {
            // SAFETY: the caller supplies a valid freshly allocated linear skb
            // with sufficient tail room. The wrapping operations are the same
            // machine arithmetic as the upstream inline helper.
            unsafe {
                let tmp = skb_tail_pointer(skb);
                (*skb).tail = (*skb).tail.wrapping_add(len);
                (*skb).len = (*skb).len.wrapping_add(len);
                tmp
            }
        }

        /// Build a real, allocator-owned linear skb containing a 40-byte IPv6
        /// header at network offset 8. The packet carries no device, so the real
        /// upstream icmp6_send() returns at its early !skb->dev check after the
        /// same header-bound validation that this unit performs. This makes the
        /// fixture deterministic while still exercising the production NAT path,
        /// including the real skb_ensure_writable() implementation.
        unsafe fn nat_path_skb(
            ct: *mut nf_conn,
            ctinfo: c_int,
            original_saddr: [u8; 16],
        ) -> *mut bindings::sk_buff {
            // SAFETY: allocation, initialization, and cleanup invariants are
            // documented at the caller. The returned skb is allocator-owned.
            unsafe {
                // alloc_skb()'s size includes trailing skb_shared_info. 1024
                // bytes leaves ample linear room for the 48-byte packet.
                let skb = bindings::__alloc_skb(
                    1024,
                    bindings::GFP_KERNEL,
                    0,
                    bindings::NUMA_NO_NODE,
                );
                if skb.is_null() {
                    return core::ptr::null_mut();
                }

                let packet = test_skb_put(skb, 48);
                core::ptr::write_bytes(packet, 0, 48);
                // Version 6 in the high nibble, as on the wire.
                *packet.wrapping_add(8) = 0x60;
                core::ptr::copy_nonoverlapping(
                    original_saddr.as_ptr(),
                    packet.wrapping_add(8 + 8),
                    16,
                );
                (*skb_headers(skb).cast_mut()).network_header = 8;
                (*skb)._nfct = (ct as c_ulong) | (ctinfo as c_ulong);
                skb
            }
        }

        unsafe fn consume_test_skb(skb: *mut bindings::sk_buff) {
            // SAFETY: the fake conntrack entry has no reference-count lifetime
            // relationship with the real skb. Clear the tag before giving the skb
            // back to the real allocator path so skb release cannot nf_ct_put()
            // the stack object. consume_skb then owns the final users reference.
            unsafe {
                if !skb.is_null() {
                    (*skb)._nfct = 0;
                    consume_skb(skb);
                }
            }
        }

        #[test]
        fn nf_ct_get_splits_tagged_pointer_and_ctinfo_exactly() {
            unsafe {
                let mut ct = core::mem::zeroed::<nf_conn>();
                let mut skb = core::mem::zeroed::<bindings::sk_buff>();
                let mut ctinfo = -1;
                let tagged =
                    (core::ptr::addr_of!(ct) as c_ulong) | (IP_CT_RELATED_REPLY as c_ulong);
                skb._nfct = tagged;

                let got = nf_ct_get(
                    core::ptr::addr_of!(skb),
                    core::ptr::addr_of_mut!(ctinfo),
                );

                assert_eq!(got, core::ptr::addr_of_mut!(ct) as *mut nf_conn);
                assert_eq!(ctinfo, IP_CT_RELATED_REPLY);
            }
        }

        #[test]
        fn ctinfo2dir_threshold_matches_upstream_enum_exactly() {
            assert_eq!(ctinfo2dir(IP_CT_ESTABLISHED), IP_CT_DIR_ORIGINAL);
            assert_eq!(ctinfo2dir(IP_CT_RELATED), IP_CT_DIR_ORIGINAL);
            assert_eq!(ctinfo2dir(IP_CT_NEW), IP_CT_DIR_ORIGINAL);
            assert_eq!(ctinfo2dir(IP_CT_ESTABLISHED_REPLY), IP_CT_DIR_REPLY);
            assert_eq!(ctinfo2dir(IP_CT_RELATED_REPLY), IP_CT_DIR_REPLY);
            assert_eq!(ctinfo2dir(IP_CT_UNTRACKED), IP_CT_DIR_REPLY);
        }

        #[test]
        fn tuple_selection_uses_ctinfo_direction_and_exact_tuple_layout() {
            unsafe {
                let mut ct = core::mem::zeroed::<nf_conn>();
                let original = in6([0x20; 16]);
                let reply = in6([0x30; 16]);
                ct.tuplehash[IP_CT_DIR_ORIGINAL as usize]
                    .tuple
                    .src
                    .u3
                    .in6 = original;
                ct.tuplehash[IP_CT_DIR_REPLY as usize]
                    .tuple
                    .src
                    .u3
                    .in6 = reply;

                let original_dir = ctinfo2dir(IP_CT_NEW) as usize;
                let reply_dir = ctinfo2dir(IP_CT_ESTABLISHED_REPLY) as usize;
                let original_selected = (*ct.tuplehash.as_ptr().add(original_dir))
                    .tuple
                    .src
                    .u3
                    .in6;
                let reply_selected = (*ct.tuplehash.as_ptr().add(reply_dir))
                    .tuple
                    .src
                    .u3
                    .in6;

                assert_eq!(in6_bytes(original_selected), [0x20; 16]);
                assert_eq!(in6_bytes(reply_selected), [0x30; 16]);
            }
        }

        #[test]
        fn skb_header_helpers_use_head_relative_offsets_exactly() {
            unsafe {
                let mut backing = [0u8; 80];
                let mut skb = core::mem::zeroed::<bindings::sk_buff>();
                let head = backing.as_mut_ptr();
                skb.head = head;
                skb.data = head.wrapping_add(4);
                (*skb_headers(core::ptr::addr_of!(skb)).cast_mut()).network_header = 8;
                skb.tail = 48;

                assert_eq!(
                    skb_network_header(core::ptr::addr_of!(skb)),
                    head.wrapping_add(8)
                );
                assert_eq!(
                    skb_tail_pointer(core::ptr::addr_of!(skb)),
                    head.wrapping_add(48)
                );
                assert_eq!(skb_network_offset(core::ptr::addr_of!(skb)), 4);

                skb.users.refs.counter = 1;
                assert!(!skb_shared(core::ptr::addr_of!(skb)));
                skb.users.refs.counter = 2;
                assert!(skb_shared(core::ptr::addr_of!(skb)));
            }
        }

        #[test]
        fn nat_reply_path_restores_original_source_after_real_send_call() {
            unsafe {
                let original_bytes = [
                    0x20, 0x01, 0x0d, 0xb8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1,
                ];
                let reply_nat_bytes = [
                    0x20, 0x01, 0x0d, 0xb8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2,
                ];
                let mut ct = core::mem::zeroed::<nf_conn>();
                ct.status = IPS_DST_NAT;
                ct.tuplehash[IP_CT_DIR_REPLY as usize]
                    .tuple
                    .src
                    .u3
                    .in6 = in6(reply_nat_bytes);

                let skb = nat_path_skb(
                    core::ptr::addr_of_mut!(ct),
                    IP_CT_ESTABLISHED_REPLY,
                    original_bytes,
                );
                assert!(!skb.is_null());

                icmpv6_ndo_send(skb, 1, 0, 0x1234_5678);

                let mut after = [0u8; 16];
                core::ptr::copy_nonoverlapping(
                    (*skb).head.wrapping_add(8 + 8),
                    after.as_mut_ptr(),
                    16,
                );
                consume_test_skb(skb);

                assert_eq!(after, original_bytes);
            }
        }
    }
}
