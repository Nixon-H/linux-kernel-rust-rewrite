// SPDX-License-Identifier: GPL-2.0-only
//! Pure-Rust migration of Linux 7.3.7 net/core/netdev_config.c — exact transcription.
//! No C fallback implementation, no C export shim.
//!
//! Queue-configuration rendering for network devices. The port preserves the
//! upstream helper boundaries and control flow exactly:
//!
//! - `__netif_get_rx_queue()` is a verified upstream static inline helper
//!   (include/net/netdev_rx_queue.h) and is composed here as the same
//!   `dev->_rx + rxq` indexing operation.
//!
//! - `ndo_default_qcfg` and `ndo_validate_qcfg` remain indirect driver
//!   callbacks. Neither is inlined into this unit nor replaced by a Rust
//!   abstraction. The validation callback is selected exactly once before the
//!   first validation and is reused for the post-override validation.
//!
//! - `memset(qcfg, 0, sizeof(*qcfg))` is transcribed as a byte write over the
//!   complete config object, so future fields in this upstream struct would
//!   retain the same full-initialization contract.
//!
//! The generated Rust bindings currently contain neither
//! `struct netdev_queue_config` nor the queue-management/RX-queue layouts.
//! Worse, `struct net_device` is only a zero-sized incomplete-type stub. The
//! small layout shadows below therefore encode only the fields this unit can
//! access. They are deliberately keyed to the migration-validation x86-64
//! configuration, not to the allyesconfig oracle: in the integration target
//! `dev->_rx` is at byte 0xd8, `dev->queue_mgmt_ops` at byte 0x6f8,
//! `sizeof(struct netdev_rx_queue)` is 0xc0, and `mp_params.rx_page_size` is
//! at queue byte 0xb0. Those values were cross-checked against the compiled
//! migration `net/core/netdev_config.o` and a C `offsetof` probe using the
//! exact migration kbuild flags. The corresponding allyesconfig values
//! (0xe8, 0xe80, 0x1c0, and 0x188) are large-config facts only and must not
//! be used in the migration kernel.
//!
//! This is recorded binding debt, not a replacement for upstream layout
//! generation. A fully general cfg-faithful reproduction of `struct
//! net_device` is not yet expressible in this unit: its prefix contains many
//! nested config-sensitive types (`struct device`, power-management state,
//! spinlocks, timers, kobjects, reference trackers, and optional networking
//! protocol pointers) that are also absent from or incompletely represented
//! in the generated bindings. The constants are therefore migration-config
//! values guarded by the conservative configuration fingerprint below. If a
//! fingerprinted config knob changes, the build fails rather than silently
//! using memory-corrupting offsets.

use kernel::bindings;
use kernel::ffi::{c_int, c_uint, c_void};
#[cfg(CONFIG_KUNIT = "y")]
use kernel::prelude::*;

/// Conservative fingerprint of the migration-validation configuration whose
/// layout is encoded below.
///
/// The positive entries are target options that do contribute layout state or
/// cacheline alignment. The negative entries are the direct conditional
/// networking fields in the upstream `net_device` prefix and `netdev_rx_queue`,
/// plus the debug/lockdep/device-core/power-management options that change the
/// sizes of nested types before `queue_mgmt_ops`. This is deliberately
/// fail-closed: it is not a claim that arbitrary configurations with the same
/// fingerprint have been laid out, only a guard against using these measured
/// constants after the migration target changes.
const MIGRATION_VALIDATION_LAYOUT_CONFIG: bool = cfg!(target_arch = "x86_64")
    && cfg!(CONFIG_SMP = "y")
    && cfg!(CONFIG_XPS = "y")
    && cfg!(CONFIG_PCPU_DEV_REFCNT = "y")
    && cfg!(CONFIG_SWIOTLB = "y")
    && !cfg!(CONFIG_NETFILTER_EGRESS)
    && !cfg!(CONFIG_NET_XGRESS)
    && !cfg!(CONFIG_NETPOLL)
    && !cfg!(CONFIG_DEBUG_NET_SMALL_RTNL)
    && !cfg!(CONFIG_WIRELESS_EXT)
    && !cfg!(CONFIG_NET_L3_MASTER_DEV)
    && !cfg!(CONFIG_IPV6)
    && !cfg!(CONFIG_XFRM_OFFLOAD)
    && !cfg!(CONFIG_TLS_DEVICE)
    && !cfg!(CONFIG_SYSFS)
    && !cfg!(CONFIG_LOCKDEP)
    && !cfg!(CONFIG_VLAN_8021Q)
    && !cfg!(CONFIG_NET_DSA)
    && !cfg!(CONFIG_TIPC)
    && !cfg!(CONFIG_CFG80211)
    && !cfg!(CONFIG_IEEE802154)
    && !cfg!(CONFIG_6LOWPAN)
    && !cfg!(CONFIG_MPLS_ROUTING)
    && !cfg!(CONFIG_MCTP)
    && !cfg!(CONFIG_INET_PSP)
    && !cfg!(CONFIG_NETFILTER_INGRESS)
    && !cfg!(CONFIG_RFS_ACCEL)
    && !cfg!(CONFIG_NET_SCHED)
    && !cfg!(CONFIG_GARP)
    && !cfg!(CONFIG_MRP)
    && !cfg!(CONFIG_NET_DROP_MONITOR)
    && !cfg!(CONFIG_NET_NS)
    && !cfg!(CONFIG_RPS)
    && !cfg!(CONFIG_XDP_SOCKETS)
    && !cfg!(CONFIG_DEBUG_SPINLOCK)
    && !cfg!(CONFIG_DEBUG_MUTEXES)
    && !cfg!(CONFIG_DEBUG_LOCK_ALLOC)
    && !cfg!(CONFIG_DEBUG_KOBJECT_RELEASE)
    && !cfg!(CONFIG_REF_TRACKER)
    && !cfg!(CONFIG_NET_DEV_REFCNT_TRACKER)
    && !cfg!(CONFIG_PREEMPT_RT)
    && !cfg!(CONFIG_PM)
    && !cfg!(CONFIG_PM_SLEEP)
    && !cfg!(CONFIG_ENERGY_MODEL)
    && !cfg!(CONFIG_PINCTRL)
    && !cfg!(CONFIG_ARCH_HAS_DMA_OPS)
    && !cfg!(CONFIG_DMA_DECLARE_COHERENT)
    && !cfg!(CONFIG_DMA_CMA)
    && !cfg!(CONFIG_SWIOTLB_DYNAMIC)
    && !cfg!(CONFIG_NUMA)
    && !cfg!(CONFIG_GENERIC_MSI_IRQ);

/// Migration-target byte offset of `struct net_device::_rx` on x86-64.
const NET_DEVICE_RX_OFFSET: usize = 0xd8;
/// Migration-target byte offset of `struct net_device::queue_mgmt_ops` on x86-64.
const NET_DEVICE_QUEUE_MGMT_OPS_OFFSET: usize = 0x6f8;
/// Padding between `_rx` and `queue_mgmt_ops` in the target layout.
const NET_DEVICE_QUEUE_MGMT_OPS_PADDING: usize =
    NET_DEVICE_QUEUE_MGMT_OPS_OFFSET - NET_DEVICE_RX_OFFSET - core::mem::size_of::<usize>();

/// Migration-target byte offset of `struct netdev_rx_queue::mp_params`.
const NETDEV_RX_QUEUE_MP_PARAMS_OFFSET: usize = 0xa0;
/// Migration-target size of `struct netdev_rx_queue`.
const NETDEV_RX_QUEUE_SIZE: usize = 0xc0;
/// Bytes after `mp_params` in the cacheline-aligned target RX-queue object.
const NETDEV_RX_QUEUE_TAIL_PADDING: usize = NETDEV_RX_QUEUE_SIZE
    - NETDEV_RX_QUEUE_MP_PARAMS_OFFSET
    - core::mem::size_of::<pp_memory_provider_params>();

/// Upstream `struct netdev_queue_config` from include/net/netdev_queues.h.
#[allow(non_camel_case_types)]
#[repr(C)]
pub struct netdev_queue_config {
    /// Requested or default receive-page size.
    pub rx_page_size: u32,
}

/// Memory-provider operations type, incomplete in this translation unit.
///
/// Upstream defines the operations in include/net/page_pool/memory_provider.h,
/// but this unit never dereferences the object; the pointer is part of the
/// memory-provider parameter layout only.
#[allow(non_camel_case_types)]
pub enum memory_provider_ops {}

/// Upstream `struct pp_memory_provider_params` layout.
#[allow(non_camel_case_types)]
#[repr(C)]
pub struct pp_memory_provider_params {
    /// Memory-provider private data.
    pub mp_priv: *mut c_void,
    /// Memory-provider operations.
    pub mp_ops: *const memory_provider_ops,
    /// Memory-provider receive-page-size override.
    pub rx_page_size: u32,
}

/// RX-queue layout shadow for the fields reachable by this unit.
///
/// In the migration target the upstream composition is: cacheline-aligned
/// `xdp_rxq_info` at 0x00-0x3f, no CONFIG_RPS fields, a minimal non-debug
/// `kobject` at 0x40-0x7f, `groups`/`dev` at 0x80/0x88, zero-sized
/// `dev_tracker`, no CONFIG_XDP_SOCKETS pool pointer, `napi` at 0x90,
/// `qcfg` at 0x98, `mp_params` at 0xa0, `lease` at 0xb8, and a zero-sized
/// trailing `lease_tracker`; the total is 0xc0 with 64-byte alignment. None
/// of that surrounding state is read or written by netdev_config.c. Reserving
/// the exact byte ranges is therefore the smallest faithful representation
/// possible with the current bindings.
#[allow(non_camel_case_types)]
#[repr(C, align(64))]
pub struct netdev_rx_queue {
    /// Bytes occupied by upstream fields before `mp_params`.
    ///
    /// `MaybeUninit` models that this unit neither reads nor writes those
    /// bytes; their initialization belongs to the RX-queue owner, not to this
    /// compilation unit. The layout is identical to a byte array.
    pub _padding_before_mp_params: core::mem::MaybeUninit<[u8; NETDEV_RX_QUEUE_MP_PARAMS_OFFSET]>,
    /// Memory-provider parameters, at the upstream target offset.
    pub mp_params: pp_memory_provider_params,
    /// Bytes occupied by upstream fields after `mp_params`.
    pub _padding_after_mp_params: core::mem::MaybeUninit<[u8; NETDEV_RX_QUEUE_TAIL_PADDING]>,
}

/// Queue-management operations, exactly as ordered by upstream.
#[allow(non_camel_case_types)]
#[repr(C)]
pub struct netdev_queue_mgmt_ops {
    /// Size of the driver structure describing one queue's memory.
    pub ndo_queue_mem_size: usize,
    /// Allocate memory for an RX queue.
    pub ndo_queue_mem_alloc: Option<
        unsafe extern "C" fn(
            dev: *mut net_device,
            qcfg: *mut netdev_queue_config,
            per_queue_mem: *mut c_void,
            idx: c_int,
        ) -> c_int,
    >,
    /// Free memory from an RX queue.
    pub ndo_queue_mem_free:
        Option<unsafe extern "C" fn(dev: *mut net_device, per_queue_mem: *mut c_void)>,
    /// Start an RX queue with the specified memory.
    pub ndo_queue_start: Option<
        unsafe extern "C" fn(
            dev: *mut net_device,
            qcfg: *mut netdev_queue_config,
            per_queue_mem: *mut c_void,
            idx: c_int,
        ) -> c_int,
    >,
    /// Stop an RX queue.
    pub ndo_queue_stop: Option<
        unsafe extern "C" fn(
            dev: *mut net_device,
            per_queue_mem: *mut c_void,
            idx: c_int,
        ) -> c_int,
    >,
    /// Populate a queue configuration with driver defaults.
    pub ndo_default_qcfg:
        Option<unsafe extern "C" fn(dev: *mut net_device, qcfg: *mut netdev_queue_config)>,
    /// Validate a queue configuration.
    pub ndo_validate_qcfg: Option<
        unsafe extern "C" fn(
            dev: *mut net_device,
            qcfg: *mut netdev_queue_config,
            extack: *mut bindings::netlink_ext_ack,
        ) -> c_int,
    >,
    /// Get the DMA device used for zero-copy operations.
    pub ndo_queue_get_dma_dev:
        Option<unsafe extern "C" fn(dev: *mut net_device, idx: c_int) -> *mut bindings::device>,
    /// Create a new RX queue on a virtual device.
    pub ndo_queue_create: Option<
        unsafe extern "C" fn(
            dev: *mut net_device,
            extack: *mut bindings::netlink_ext_ack,
        ) -> c_int,
    >,
    /// Bitmask of supported queue-configuration parameters.
    pub supported_params: c_uint,
}

/// Network-device layout shadow for the fields reachable by this unit.
///
/// This is a prefix of the much larger upstream object, with the two accessed
/// fields at their exact target byte offsets. In the migration target the
/// represented prefix ends at byte 0x700 after `queue_mgmt_ops`, while the
/// complete upstream object is 0x840 bytes and 64-byte aligned. No byte
/// outside the represented prefix is read or written by this unit.
#[allow(non_camel_case_types)]
#[repr(C, align(64))]
pub struct net_device {
    /// Bytes occupied by upstream fields before `_rx`.
    ///
    /// As in the RX-queue shadow, `MaybeUninit` denotes state owned and
    /// initialized elsewhere while preserving the exact byte layout.
    pub _padding_before_rx: core::mem::MaybeUninit<[u8; NET_DEVICE_RX_OFFSET]>,
    /// Base of the device's RX-queue array, at the upstream target offset.
    pub _rx: *mut netdev_rx_queue,
    /// Bytes occupied by upstream fields between `_rx` and `queue_mgmt_ops`.
    pub _padding_before_queue_mgmt_ops:
        core::mem::MaybeUninit<[u8; NET_DEVICE_QUEUE_MGMT_OPS_PADDING]>,
    /// Optional queue-management operations, at the upstream target offset.
    pub queue_mgmt_ops: *const netdev_queue_mgmt_ops,
}

// Compile-time layout witnesses for the migration-validation x86-64 target.
// These assertions have no runtime cost. The first one also fails closed if
// the configuration fingerprint above stops matching the target whose layout
// was measured; the rest make representation drift in this file impossible.
const _: () = {
    assert!(
        MIGRATION_VALIDATION_LAYOUT_CONFIG,
        "netdev_config layout constants require the migration-validation x86-64 config"
    );

    assert!(core::mem::size_of::<netdev_queue_config>() == 4);
    assert!(core::mem::align_of::<netdev_queue_config>() == 4);

    assert!(core::mem::size_of::<pp_memory_provider_params>() == 0x18);
    assert!(core::mem::offset_of!(pp_memory_provider_params, rx_page_size) == 0x10);

    assert!(core::mem::offset_of!(netdev_queue_mgmt_ops, ndo_default_qcfg) == 0x28);
    assert!(core::mem::offset_of!(netdev_queue_mgmt_ops, ndo_validate_qcfg) == 0x30);
    assert!(core::mem::size_of::<netdev_queue_mgmt_ops>() == 0x50);

    assert!(core::mem::offset_of!(net_device, _rx) == NET_DEVICE_RX_OFFSET);
    assert!(core::mem::offset_of!(net_device, queue_mgmt_ops) == NET_DEVICE_QUEUE_MGMT_OPS_OFFSET);
    assert!(core::mem::align_of::<net_device>() == 64);
    assert!(NET_DEVICE_QUEUE_MGMT_OPS_PADDING == 0x618);
    assert!(core::mem::size_of::<net_device>() == 0x700);

    assert!(core::mem::offset_of!(netdev_rx_queue, mp_params) == NETDEV_RX_QUEUE_MP_PARAMS_OFFSET);
    assert!(core::mem::offset_of!(netdev_rx_queue, mp_params) + 0x10 == 0xb0);
    assert!(NETDEV_RX_QUEUE_TAIL_PADDING == 8);
    assert!(core::mem::size_of::<netdev_rx_queue>() == NETDEV_RX_QUEUE_SIZE);
    assert!(core::mem::align_of::<netdev_rx_queue>() == 64);
};

#[allow(non_camel_case_types)]
type validate_qcfg_fn = unsafe extern "C" fn(
    dev: *mut net_device,
    qcfg: *mut netdev_queue_config,
    extack: *mut bindings::netlink_ext_ack,
) -> c_int;

#[inline(never)]
unsafe extern "C" fn netdev_nop_validate_qcfg_impl(
    _dev: *mut net_device,
    _qcfg: *mut netdev_queue_config,
    _extack: *mut bindings::netlink_ext_ack,
) -> c_int {
    0
}

/// Upstream static `__netdev_queue_config()` implementation.
///
/// The Rust item has a private mangled implementation name; the exact
/// translation-unit ELF symbol is supplied by the `.set` alias below. The body
/// itself is genuine Rust source.
#[inline(never)]
unsafe extern "C" fn __netdev_queue_config_impl(
    dev: *mut net_device,
    rxq_idx: c_int,
    qcfg: *mut netdev_queue_config,
    extack: *mut bindings::netlink_ext_ack,
    validate: bool,
) -> c_int {
    let mut validate_cb: validate_qcfg_fn = netdev_nop_validate_qcfg_impl;

    if validate {
        // SAFETY: the upstream caller contract requires `dev` and its
        // queue_mgmt_ops pointer to be valid. This access is inside the same
        // short-circuiting `validate` arm as upstream.
        unsafe {
            if let Some(driver_validate_cb) = (*(*dev).queue_mgmt_ops).ndo_validate_qcfg {
                validate_cb = driver_validate_cb;
            }
        }
    }

    // SAFETY: `qcfg` is valid writable storage for one complete upstream
    // netdev_queue_config object, as required by the caller contract.
    unsafe {
        core::ptr::write_bytes(
            qcfg.cast::<u8>(),
            0,
            core::mem::size_of::<netdev_queue_config>(),
        );
    }

    // SAFETY: as above, `dev` and queue_mgmt_ops are valid under the upstream
    // contract. `qcfg` remains valid writable storage for the callback.
    unsafe {
        if let Some(default_qcfg) = (*(*dev).queue_mgmt_ops).ndo_default_qcfg {
            default_qcfg(dev, qcfg);
        }
    }

    // SAFETY: all three pointer arguments satisfy the callback contracts
    // supplied by this function's caller. The function pointer itself is
    // either the nop callback or a non-null driver callback selected above.
    let err = unsafe { validate_cb(dev, qcfg, extack) };
    if err != 0 {
        return err;
    }

    // SAFETY: `_rx` is the device's RX-queue array and `rxq_idx` is a valid
    // queue index under the upstream caller contract. The conversion through
    // u32 is the exact C int-to-unsigned-int argument conversion performed by
    // the static inline `__netif_get_rx_queue()` helper.
    let mpp = unsafe {
        let rxq = (*dev)._rx.add(rxq_idx as u32 as usize);
        core::ptr::addr_of!((*rxq).mp_params)
    };

    // SAFETY: `mpp` names the live mp_params member of the valid RX queue
    // selected above, and `qcfg` remains valid writable storage.
    unsafe {
        let rx_page_size = (*mpp).rx_page_size;
        if rx_page_size != 0 {
            (*qcfg).rx_page_size = rx_page_size;
        }
    }

    // SAFETY: identical to the first validation call. Upstream deliberately
    // reuses the callback selected before the memory-provider override.
    let err = unsafe { validate_cb(dev, qcfg, extack) };
    if err != 0 {
        return err;
    }

    0
}

// File-local ELF aliases for the two upstream static functions. `.set` creates
// local aliases to genuine Rust function bodies; no instructions are emitted
// in assembly. This is linkage metadata needed because Rust cannot spell exact
// C-style translation-unit symbol names directly.
core::arch::global_asm!(
    ".set netdev_nop_validate_qcfg, {nop_validate}",
    ".set __netdev_queue_config, {queue_config}",
    nop_validate = sym netdev_nop_validate_qcfg_impl,
    queue_config = sym __netdev_queue_config_impl,
);

/// Get configuration for a given queue.
///
/// `qcfg` is an output parameter and is always fully initialized by this
/// function. Some values may not be set by the user; drivers may either deal
/// with the unset values or provide the defaults callback in
/// `queue_management_ops`.
///
/// # Safety
///
/// Upstream contract: `dev` must be a valid network device with valid
/// queue-management operations, `rxq_idx` must select a valid RX queue, and
/// `qcfg` must point to valid writable storage for one complete queue-config
/// object.
///
/// NOTE: `#[no_mangle]` rather than `#[export]` — netdev queue-configuration
/// prototypes are absent from the generated bindgen surface. Extending the
/// helper-header allowlist for include/net/netdev_queues.h is tracked as
/// binding debt.
#[no_mangle]
pub unsafe extern "C" fn netdev_queue_config(
    dev: *mut net_device,
    rxq_idx: c_int,
    qcfg: *mut netdev_queue_config,
) {
    // SAFETY: forwarded upstream contract; the internal helper's zero return
    // is deliberately ignored exactly as in the C wrapper.
    unsafe {
        __netdev_queue_config_impl(dev, rxq_idx, qcfg, core::ptr::null_mut(), false);
    }
}
kernel::export_c_symbol!(netdev_queue_config);

/// Validate the configuration for a given queue.
///
/// # Safety
///
/// Upstream contract: as for [`netdev_queue_config`]; `extack` must be null or
/// a valid netlink extended-ack object acceptable to the driver validation
/// callback.
///
/// NOTE: `#[no_mangle]` rather than `#[export]` for the same binding-allowlist
/// reason as `netdev_queue_config`. This symbol is intentionally not placed in
/// `.export_symbol`, matching upstream, which does not export it.
#[no_mangle]
pub unsafe extern "C" fn netdev_queue_config_validate(
    dev: *mut net_device,
    rxq_idx: c_int,
    qcfg: *mut netdev_queue_config,
    extack: *mut bindings::netlink_ext_ack,
) -> c_int {
    // SAFETY: forwarded upstream contract.
    unsafe { __netdev_queue_config_impl(dev, rxq_idx, qcfg, extack, true) }
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(netdev_config_rust)]
mod tests {
    use super::*;

    const DEFAULT_PAGE_SIZE: u32 = 4096;
    const QUEUE0_PAGE_SIZE: u32 = 2048;
    const QUEUE1_PAGE_SIZE: u32 = 8192;

    #[repr(C)]
    struct test_fixture {
        dev: net_device,
        validate_calls: usize,
        default_calls: usize,
        validate_page_sizes: [u32; 2],
        validate_extacks: [usize; 2],
        validate_errors: [c_int; 2],
        default_page_size: u32,
    }

    fn empty_device() -> net_device {
        net_device {
            _padding_before_rx: core::mem::MaybeUninit::uninit(),
            _rx: core::ptr::null_mut(),
            _padding_before_queue_mgmt_ops: core::mem::MaybeUninit::uninit(),
            queue_mgmt_ops: core::ptr::null(),
        }
    }

    fn empty_ops() -> netdev_queue_mgmt_ops {
        netdev_queue_mgmt_ops {
            ndo_queue_mem_size: 0,
            ndo_queue_mem_alloc: None,
            ndo_queue_mem_free: None,
            ndo_queue_start: None,
            ndo_queue_stop: None,
            ndo_default_qcfg: None,
            ndo_validate_qcfg: None,
            ndo_queue_get_dma_dev: None,
            ndo_queue_create: None,
            supported_params: 0,
        }
    }

    fn rx_queue(rx_page_size: u32) -> netdev_rx_queue {
        netdev_rx_queue {
            _padding_before_mp_params: core::mem::MaybeUninit::uninit(),
            mp_params: pp_memory_provider_params {
                mp_priv: core::ptr::null_mut(),
                mp_ops: core::ptr::null(),
                rx_page_size,
            },
            _padding_after_mp_params: core::mem::MaybeUninit::uninit(),
        }
    }

    fn empty_fixture() -> test_fixture {
        test_fixture {
            dev: empty_device(),
            validate_calls: 0,
            default_calls: 0,
            validate_page_sizes: [0; 2],
            validate_extacks: [0; 2],
            validate_errors: [0; 2],
            default_page_size: DEFAULT_PAGE_SIZE,
        }
    }

    unsafe extern "C" fn fixture_default_qcfg(
        dev: *mut net_device,
        qcfg: *mut netdev_queue_config,
    ) {
        // SAFETY: every use of this callback in this module passes the address
        // of the first member of a live test_fixture. `qcfg` points to the
        // caller's live config object for the duration of the callback.
        unsafe {
            let fixture = &mut *(dev as *mut test_fixture);
            fixture.default_calls = fixture.default_calls.saturating_add(1);
            (*qcfg).rx_page_size = fixture.default_page_size;
        }
    }

    unsafe extern "C" fn fixture_validate_qcfg(
        dev: *mut net_device,
        qcfg: *mut netdev_queue_config,
        extack: *mut bindings::netlink_ext_ack,
    ) -> c_int {
        // SAFETY: same valid-fixture contract as fixture_default_qcfg. The
        // callback is invoked at most twice in each test, matching the arrays.
        unsafe {
            let fixture = &mut *(dev as *mut test_fixture);
            let call = fixture.validate_calls;
            fixture.validate_calls = fixture.validate_calls.saturating_add(1);

            if call < 2 {
                fixture.validate_page_sizes[call] = (*qcfg).rx_page_size;
                fixture.validate_extacks[call] = extack as usize;
            }

            if call == 0 {
                fixture.validate_errors[0]
            } else {
                fixture.validate_errors[1]
            }
        }
    }

    fn install_queue_fixture(
        fixture: &mut test_fixture,
        ops: *const netdev_queue_mgmt_ops,
        queues: *mut netdev_rx_queue,
    ) {
        fixture.dev._rx = queues;
        fixture.dev.queue_mgmt_ops = ops;
    }

    fn fixture_dev(fixture: &mut test_fixture) -> *mut net_device {
        // `dev` is the first member of the repr(C) fixture. Deriving the
        // pointer from the complete fixture also mirrors real callers, whose
        // device pointer names a complete containing allocation rather than an
        // isolated field object.
        core::ptr::addr_of_mut!(*fixture).cast::<net_device>()
    }

    #[test]
    fn validate_applies_default_then_mp_override_and_validates_twice() {
        let mut queues = [rx_queue(QUEUE0_PAGE_SIZE), rx_queue(QUEUE1_PAGE_SIZE)];
        let mut ops = empty_ops();
        ops.ndo_default_qcfg = Some(fixture_default_qcfg);
        ops.ndo_validate_qcfg = Some(fixture_validate_qcfg);

        let mut fixture = empty_fixture();
        install_queue_fixture(&mut fixture, &ops, queues.as_mut_ptr());
        let mut qcfg = netdev_queue_config {
            rx_page_size: u32::MAX,
        };
        let mut extack = bindings::netlink_ext_ack::default();

        // SAFETY: the fixture, queue array, ops object, qcfg, and extack all
        // live for the complete call. Queue index 1 is valid for the two-entry
        // array, and the driver callbacks are valid function pointers.
        let ret = unsafe {
            netdev_queue_config_validate(
                fixture_dev(&mut fixture),
                1,
                core::ptr::addr_of_mut!(qcfg),
                core::ptr::addr_of_mut!(extack),
            )
        };

        assert_eq!(ret, 0);
        assert_eq!(qcfg.rx_page_size, QUEUE1_PAGE_SIZE);
        assert_eq!(fixture.default_calls, 1);
        assert_eq!(fixture.validate_calls, 2);
        assert_eq!(fixture.validate_page_sizes, [DEFAULT_PAGE_SIZE, QUEUE1_PAGE_SIZE]);
        assert_eq!(
            fixture.validate_extacks,
            [core::ptr::addr_of_mut!(extack) as usize; 2]
        );
    }

    #[test]
    fn query_path_never_uses_driver_validation_callback() {
        let mut queues = [rx_queue(QUEUE0_PAGE_SIZE), rx_queue(QUEUE1_PAGE_SIZE)];
        let mut ops = empty_ops();
        ops.ndo_default_qcfg = Some(fixture_default_qcfg);
        ops.ndo_validate_qcfg = Some(fixture_validate_qcfg);

        let mut fixture = empty_fixture();
        fixture.validate_errors = [-22, -22];
        install_queue_fixture(&mut fixture, &ops, queues.as_mut_ptr());
        let mut qcfg = netdev_queue_config {
            rx_page_size: u32::MAX,
        };

        // SAFETY: same valid storage and queue-index contract as the previous
        // test. The exported query wrapper supplies a null extack and false
        // validation selector internally.
        unsafe {
            netdev_queue_config(
                fixture_dev(&mut fixture),
                1,
                core::ptr::addr_of_mut!(qcfg),
            );
        }

        assert_eq!(qcfg.rx_page_size, QUEUE1_PAGE_SIZE);
        assert_eq!(fixture.default_calls, 1);
        assert_eq!(fixture.validate_calls, 0);
    }

    #[test]
    fn validate_without_driver_callback_uses_nop_success() {
        let mut queues = [rx_queue(QUEUE0_PAGE_SIZE), rx_queue(QUEUE1_PAGE_SIZE)];
        let mut ops = empty_ops();
        ops.ndo_default_qcfg = Some(fixture_default_qcfg);
        ops.ndo_validate_qcfg = None;

        let mut fixture = empty_fixture();
        install_queue_fixture(&mut fixture, &ops, queues.as_mut_ptr());
        let mut qcfg = netdev_queue_config {
            rx_page_size: u32::MAX,
        };
        let mut extack = bindings::netlink_ext_ack::default();

        // SAFETY: same valid storage and queue-index contract as above. The
        // absent driver validator exercises the upstream nop fallback.
        let ret = unsafe {
            netdev_queue_config_validate(
                fixture_dev(&mut fixture),
                1,
                core::ptr::addr_of_mut!(qcfg),
                core::ptr::addr_of_mut!(extack),
            )
        };

        assert_eq!(ret, 0);
        assert_eq!(qcfg.rx_page_size, QUEUE1_PAGE_SIZE);
        assert_eq!(fixture.default_calls, 1);
        assert_eq!(fixture.validate_calls, 0);
    }

    #[test]
    fn first_validation_error_stops_before_mp_override() {
        let mut queues = [rx_queue(QUEUE0_PAGE_SIZE), rx_queue(QUEUE1_PAGE_SIZE)];
        let mut ops = empty_ops();
        ops.ndo_default_qcfg = Some(fixture_default_qcfg);
        ops.ndo_validate_qcfg = Some(fixture_validate_qcfg);

        let mut fixture = empty_fixture();
        fixture.validate_errors = [-22, 0];
        install_queue_fixture(&mut fixture, &ops, queues.as_mut_ptr());
        let mut qcfg = netdev_queue_config {
            rx_page_size: u32::MAX,
        };
        let mut extack = bindings::netlink_ext_ack::default();

        // SAFETY: same valid storage and queue-index contract as above.
        let ret = unsafe {
            netdev_queue_config_validate(
                fixture_dev(&mut fixture),
                1,
                core::ptr::addr_of_mut!(qcfg),
                core::ptr::addr_of_mut!(extack),
            )
        };

        assert_eq!(ret, -22);
        assert_eq!(qcfg.rx_page_size, DEFAULT_PAGE_SIZE);
        assert_eq!(fixture.default_calls, 1);
        assert_eq!(fixture.validate_calls, 1);
        assert_eq!(fixture.validate_page_sizes[0], DEFAULT_PAGE_SIZE);
    }

    #[test]
    fn second_validation_error_preserves_applied_mp_override() {
        let mut queues = [rx_queue(QUEUE0_PAGE_SIZE), rx_queue(QUEUE1_PAGE_SIZE)];
        let mut ops = empty_ops();
        ops.ndo_default_qcfg = Some(fixture_default_qcfg);
        ops.ndo_validate_qcfg = Some(fixture_validate_qcfg);

        let mut fixture = empty_fixture();
        fixture.validate_errors = [0, -95];
        install_queue_fixture(&mut fixture, &ops, queues.as_mut_ptr());
        let mut qcfg = netdev_queue_config {
            rx_page_size: u32::MAX,
        };
        let mut extack = bindings::netlink_ext_ack::default();

        // SAFETY: same valid storage and queue-index contract as above.
        let ret = unsafe {
            netdev_queue_config_validate(
                fixture_dev(&mut fixture),
                1,
                core::ptr::addr_of_mut!(qcfg),
                core::ptr::addr_of_mut!(extack),
            )
        };

        assert_eq!(ret, -95);
        assert_eq!(qcfg.rx_page_size, QUEUE1_PAGE_SIZE);
        assert_eq!(fixture.default_calls, 1);
        assert_eq!(fixture.validate_calls, 2);
        assert_eq!(fixture.validate_page_sizes, [DEFAULT_PAGE_SIZE, QUEUE1_PAGE_SIZE]);
    }

    #[test]
    fn zero_mp_page_size_does_not_override_driver_default() {
        let mut queues = [rx_queue(0), rx_queue(0)];
        let mut ops = empty_ops();
        ops.ndo_default_qcfg = Some(fixture_default_qcfg);
        ops.ndo_validate_qcfg = Some(fixture_validate_qcfg);

        let mut fixture = empty_fixture();
        install_queue_fixture(&mut fixture, &ops, queues.as_mut_ptr());
        let mut qcfg = netdev_queue_config {
            rx_page_size: u32::MAX,
        };
        let mut extack = bindings::netlink_ext_ack::default();

        // SAFETY: same valid storage and queue-index contract as above.
        let ret = unsafe {
            netdev_queue_config_validate(
                fixture_dev(&mut fixture),
                1,
                core::ptr::addr_of_mut!(qcfg),
                core::ptr::addr_of_mut!(extack),
            )
        };

        assert_eq!(ret, 0);
        assert_eq!(qcfg.rx_page_size, DEFAULT_PAGE_SIZE);
        assert_eq!(fixture.default_calls, 1);
        assert_eq!(fixture.validate_calls, 2);
        assert_eq!(
            fixture.validate_page_sizes,
            [DEFAULT_PAGE_SIZE, DEFAULT_PAGE_SIZE]
        );
    }

    #[test]
    fn nonzero_mp_override_applies_without_driver_default() {
        let mut queues = [rx_queue(QUEUE0_PAGE_SIZE), rx_queue(QUEUE1_PAGE_SIZE)];
        let mut ops = empty_ops();
        ops.ndo_default_qcfg = None;
        ops.ndo_validate_qcfg = Some(fixture_validate_qcfg);

        let mut fixture = empty_fixture();
        install_queue_fixture(&mut fixture, &ops, queues.as_mut_ptr());
        let mut qcfg = netdev_queue_config {
            rx_page_size: u32::MAX,
        };
        let mut extack = bindings::netlink_ext_ack::default();

        // SAFETY: same valid storage and queue-index contract as above. The
        // absent defaults callback makes the first validation observe the
        // zero-initialized configuration rather than a driver default.
        let ret = unsafe {
            netdev_queue_config_validate(
                fixture_dev(&mut fixture),
                1,
                core::ptr::addr_of_mut!(qcfg),
                core::ptr::addr_of_mut!(extack),
            )
        };

        assert_eq!(ret, 0);
        assert_eq!(qcfg.rx_page_size, QUEUE1_PAGE_SIZE);
        assert_eq!(fixture.default_calls, 0);
        assert_eq!(fixture.validate_calls, 2);
        assert_eq!(fixture.validate_page_sizes, [0, QUEUE1_PAGE_SIZE]);
    }

    #[test]
    fn output_is_fully_zeroed_without_defaults_or_override() {
        let mut queues = [rx_queue(0), rx_queue(0)];
        let ops = empty_ops();
        let mut fixture = empty_fixture();
        install_queue_fixture(&mut fixture, &ops, queues.as_mut_ptr());
        let mut qcfg = netdev_queue_config {
            rx_page_size: u32::MAX,
        };
        let mut extack = bindings::netlink_ext_ack::default();

        // SAFETY: same valid storage and queue-index contract as above. Both
        // driver callbacks are deliberately absent, so the nop validator and
        // zero-initialization paths are the only operations.
        let ret = unsafe {
            netdev_queue_config_validate(
                fixture_dev(&mut fixture),
                1,
                core::ptr::addr_of_mut!(qcfg),
                core::ptr::addr_of_mut!(extack),
            )
        };

        assert_eq!(ret, 0);
        assert_eq!(qcfg.rx_page_size, 0);
        assert_eq!(fixture.default_calls, 0);
        assert_eq!(fixture.validate_calls, 0);
    }
}
