// SPDX-License-Identifier: GPL-2.0
//! Pure-Rust migration of Linux 7.3.7 drivers/base/container.c — exact
//! transcription. No C fallback implementation, no C export shim, and no
//! object-byte payload.
//!
//! System bus type for containers. The unit is unconditional in
//! drivers/base/Makefile (`obj-y` in every configuration) and carries no
//! preprocessor conditional structure of its own; the only config-dependent
//! surface is the layout composition inherited from the target build's
//! generated bindings:
//!
//! - `struct container_dev` embeds a full `struct device` as its first
//!   member, so `to_container_dev` is the upstream `container_of` composition
//!   at offset zero and `cdev->offline` sits at exactly
//!   `sizeof(struct device)` rounded to pointer alignment — 0x1d0 in the
//!   migration validation configuration, 0x638 in allyesconfig (both verified
//!   against the pristine objects' load displacements). The mirror below uses
//!   the per-config generated `bindings::device`, so the layout tracks the
//!   active configuration exactly instead of hardcoding either oracle.
//!
//! - `pr_err` expands through `printk_index_wrap`: under
//!   `CONFIG_PRINTK_INDEX` (allyesconfig only) each call site additionally
//!   emits a packed `struct pi_entry` plus its `.printk_index` section
//!   pointer. That conditional branch is transcribed behind the matching
//!   rustc cfg; the migration configuration emits nothing, exactly like the
//!   pristine migration object.
//!
//! - `trivial_online`/`container_offline` and the `__func__` backing array
//!   are upstream file-local statics bound LOCAL in the pristine object.
//!   Rust cannot spell C object-local names through its mangling, so the
//!   genuine Rust implementations stay private/mangled and `.set` equates in
//!   `global_asm!` carry the exact upstream local names — the banked
//!   file-local ELF alias machinery (no data or code is emitted in assembly).
//!
//! Neither `container_subsys` nor `container_dev_init` is EXPORT_SYMBOL'd
//! upstream; both are cross-file built-in references (linux/container.h,
//! drivers/base/base.h) and carry no ksymtab entry here either.

#![allow(non_camel_case_types)]

use kernel::bindings;
use kernel::ffi::{c_char, c_int};
use kernel::prelude::*;

/// Upstream `struct container_dev` (include/linux/container.h).
///
/// The header is not in the Rust bindgen helper-header allowlist, so this is
/// a manual exact transcription (tracked binding debt). The layout is not
/// hardcoded: `dev` is the complete per-config generated `bindings::device`,
/// which is what makes the `offline` member land at exactly
/// `sizeof(struct device)` — the composition the pristine objects encode as
/// the load displacement in `container_offline`.
#[repr(C)]
pub struct container_dev {
    /// Upstream `struct device dev` — first member, so `container_of` is a
    /// zero-offset composition on every configuration.
    pub dev: bindings::device,
    /// Upstream `int (*offline)(struct container_dev *cdev)`.
    pub offline: Option<unsafe extern "C" fn(cdev: *mut container_dev) -> c_int>,
}

// Compile-time layout contract: `dev` is the first member (container_of is
// exact at offset zero) and `offline` follows the complete device with no
// padding gap — sizeof(struct device) is a multiple of its pointer alignment
// on x86-64 in every configuration, which is precisely why the pristine load
// displacements (0x1d0 migration, 0x638 allyes) equal sizeof(struct device).
const _: () = {
    assert!(core::mem::offset_of!(container_dev, dev) == 0);
    assert!(core::mem::offset_of!(container_dev, offline) == core::mem::size_of::<bindings::device>());
    assert!(core::mem::size_of::<container_dev>() % 8 == 0);
};

/// Upstream `to_container_dev` (static inline in linux/container.h):
/// `container_of(dev, struct container_dev, dev)` — pointer arithmetic by the
/// member offset, exactly as upstream; the offset folds to zero at compile
/// time on all configurations because `dev` is the first member.
#[inline(always)]
fn to_container_dev(dev: *mut bindings::device) -> *mut container_dev {
    dev.cast::<u8>()
        .wrapping_sub(core::mem::offset_of!(container_dev, dev))
        .cast::<container_dev>()
}

/// Upstream `static int trivial_online(struct device *dev)` — file-local.
///
/// # Safety
/// Upstream contract: `dev` is the device being onlined; the implementation
/// never dereferences it, matching the upstream body.
unsafe extern "C" fn trivial_online_impl(_dev: *mut bindings::device) -> c_int {
    0
}

/// Upstream `static int container_offline(struct device *dev)` — file-local.
///
/// # Safety
/// Upstream contract: `dev` must be the embedded device of a live
/// `struct container_dev`.
unsafe extern "C" fn container_offline_impl(dev: *mut bindings::device) -> c_int {
    let cdev = to_container_dev(dev);

    // SAFETY: `dev` is the embedded device member of a live container_dev per
    // the upstream contract, so `cdev` is a valid object; the callback, when
    // present, is invoked with exactly the upstream argument.
    unsafe {
        match (*cdev).offline {
            Some(offline) => offline(cdev),
            None => 0,
        }
    }
}

// File-local ELF aliases for the upstream static functions. `.set` creates
// local equates to the genuine Rust implementations while preserving the
// pristine object's LOCAL binding; no bytes are emitted in assembly. Rust's
// v0 mangling cannot spell these C object-local names directly.
core::arch::global_asm!(
    ".type trivial_online,@function",
    ".set trivial_online, {trivial_online_impl}",
    ".type container_offline,@function",
    ".set container_offline, {container_offline_impl}",
    trivial_online_impl = sym trivial_online_impl,
    container_offline_impl = sym container_offline_impl,
);

/// Interior-sync wrapper for the immutable bus-type static: `bus_type`
/// contains raw pointers and is therefore not `Sync`, but upstream's object
/// is `const` — immutable after init — so shared access is sound.
///
/// `repr(transparent)` keeps the object layout exactly `bindings::bus_type`.
#[repr(transparent)]
pub struct ContainerSubsysSync(bindings::bus_type);

// SAFETY: the static is immutable for its entire lifetime (upstream `const
// struct bus_type`); no interior mutability exists in any member.
unsafe impl Sync for ContainerSubsysSync {}

/// Upstream `const struct bus_type container_subsys` — the "container"
/// system bus. Global (non-static) linkage upstream for cross-file built-in
/// references; not exported to modules.
///
/// `name` and `dev_name` share one string instance exactly as the pristine
/// object does (both relocations target the same merged literal); every other
/// member is zero/NULL except the two hotplug callbacks, in declaration
/// order. The padding after `driver_override` is zeroed exactly as the
/// pristine object because the whole composition starts from zeroed storage.
#[no_mangle]
#[allow(non_upper_case_globals)]
pub static container_subsys: ContainerSubsysSync = {
    // SAFETY: every member of bus_type has a valid all-zero bit pattern —
    // raw pointers are null, callback members use Option (None), and the
    // trailing bool accepts zero. No reference is created.
    let mut bus: bindings::bus_type = unsafe { core::mem::zeroed() };
    // CONTAINER_BUS_NAME for both members: a single literal occurrence, so
    // both pointers denote the same object exactly as upstream's merged
    // strings.
    let name = c"container".as_ptr().cast::<c_char>();
    bus.name = name;
    bus.dev_name = name;
    bus.online = Some(trivial_online_impl);
    bus.offline = Some(container_offline_impl);
    ContainerSubsysSync(bus)
};

/// Upstream implicit `static const char __func__[] = "container_dev_init"`,
/// backing both the `%s` argument and — under CONFIG_PRINTK_INDEX — the
/// pi_entry `.func` member. In `.rodata` exactly as the pristine object.
#[link_section = ".rodata"]
static CONTAINER_DEV_INIT_FUNC: [u8; 19] = *b"container_dev_init\0";

/// Upstream `struct pi_entry` (include/linux/printk.h) — `__packed`.
///
/// Emitted per call site only under CONFIG_PRINTK_INDEX by the
/// `__printk_index_emit` expansion inside `printk_index_wrap`; the migration
/// configuration compiles it out entirely, exactly like upstream.
#[cfg(CONFIG_PRINTK_INDEX = "y")]
#[repr(C, packed)]
struct pi_entry {
    /// Message format string.
    fmt: *const c_char,
    /// Function name backing array (`__func__`).
    func: *const c_char,
    /// Source file (`__FILE__` as passed to the compiler).
    file: *const c_char,
    /// Source line of the call site.
    line: u32,
    /// Runtime level override — NULL when the level is in the format string.
    level: *const c_char,
    /// Subsystem prefix — NULL for plain pr_err.
    subsys_fmt_prefix: *const c_char,
}

/// Upstream `static const struct pi_entry _entry __used` for the
/// container_dev_init pr_err call site: format, `__func__`,
/// `__FILE__` = "drivers/base/container.c" as kbuild passes it, line 40,
/// NULL level and prefix exactly as `printk_index_wrap(_fmt, NULL, NULL)`.
#[cfg(CONFIG_PRINTK_INDEX = "y")]
#[used]
#[link_section = ".rodata"]
static PRINTK_INDEX_ENTRY: pi_entry = pi_entry {
    fmt: c"\x013%s() failed: %d\n".as_ptr().cast::<c_char>(),
    func: CONTAINER_DEV_INIT_FUNC.as_ptr().cast::<c_char>(),
    file: c"drivers/base/container.c".as_ptr().cast::<c_char>(),
    line: 40,
    level: core::ptr::null(),
    subsys_fmt_prefix: core::ptr::null(),
};

// SAFETY: pi_entry objects are immutable upstream-const storage for the
// lifetime of the kernel; no interior mutability exists in any member.
#[cfg(CONFIG_PRINTK_INDEX = "y")]
unsafe impl Sync for pi_entry {}

/// Transparent wrapper for the section pointer static: raw pointers are not
/// `Sync`, but the upstream object is immutable const storage published for
/// the printk-index linker collation and never mutated.
#[cfg(CONFIG_PRINTK_INDEX = "y")]
#[repr(transparent)]
struct PrintkIndexEntryPtr(*const pi_entry);

// SAFETY: as above — immutable upstream-const storage.
#[cfg(CONFIG_PRINTK_INDEX = "y")]
unsafe impl Sync for PrintkIndexEntryPtr {}

/// Upstream `static const struct pi_entry *_entry_ptr __used
/// __section(".printk_index")` — the section pointer to the call-site entry.
#[cfg(CONFIG_PRINTK_INDEX = "y")]
#[used]
#[link_section = ".printk_index"]
static PRINTK_INDEX_ENTRY_PTR: PrintkIndexEntryPtr =
    PrintkIndexEntryPtr(core::ptr::addr_of!(PRINTK_INDEX_ENTRY));

/// Initialize the container system bus — upstream `void __init
/// container_dev_init(void)`. The `__init` placement in `.init.text` is
/// exact; nothing else upstream marks it, and it is not exported to modules.
///
/// # Safety
/// Upstream contract: called once during driver-core init
/// (drivers/base/init.c).
#[export]
#[link_section = ".init.text"]
pub unsafe extern "C" fn container_dev_init() {
    // SAFETY: `container_subsys` is valid initialized storage for the
    // lifetime of the kernel; the NULL groups argument is the exact upstream
    // composition.
    let ret: c_int = unsafe {
        bindings::subsys_system_register(
            core::ptr::addr_of!(container_subsys).cast::<bindings::bus_type>(),
            core::ptr::null_mut(),
        )
    };
    if ret != 0 {
        // Under CONFIG_PRINTK_INDEX the pr_err expansion additionally
        // references the per-callsite pi_entry statics; those are emitted at
        // module scope behind the matching cfg exactly as upstream emits them
        // inside the expansion. The emission is data-only; the call itself is
        // unconditional in composition.
        //
        // pr_err composition: KERN_ERR is KERN_SOH "3" (0x01, '3'); _printk
        // is the variadic extern carrying the upstream tracepoint/format
        // machinery — called, never reimplemented. Argument order is the
        // exact upstream (%s = __func__, %d = ret).
        //
        // SAFETY: the format string and the function-name backing array are
        // both static storage outliving the call; the variadic argument types
        // exactly match the upstream conversion specifiers.
        unsafe {
            bindings::_printk(
                c"\x013%s() failed: %d\n".as_ptr().cast::<c_char>(),
                CONTAINER_DEV_INIT_FUNC.as_ptr().cast::<c_char>(),
                ret,
            );
        }
    }
}

// File-local ELF alias for the `__func__` backing array: the pristine object
// binds it LOCAL in .rodata under the compiler-enumerated name `__func__.0`.
core::arch::global_asm!(
    ".type __func__.0,@object",
    ".set __func__.0, {func}",
    func = sym CONTAINER_DEV_INIT_FUNC,
);

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(container_rust)]
mod tests {
    use super::*;
    use core::sync::atomic::{AtomicUsize, Ordering};

    /// Distinctive return value for the offline dispatch test — not a
    /// meaningful errno, chosen so a pass-through of zero or garbage cannot
    /// false-positive.
    const OFFLINE_SENTINEL: c_int = -19;

    /// Records the cdev pointer the fixture callback receives.
    static RECEIVED_CDEV: AtomicUsize = AtomicUsize::new(0);

    /// Fixture offline callback: records its argument and returns the
    /// sentinel, letting the test verify both dispatch and argument identity.
    unsafe extern "C" fn fixture_offline(cdev: *mut container_dev) -> c_int {
        RECEIVED_CDEV.store(cdev as usize, Ordering::Relaxed);
        OFFLINE_SENTINEL
    }

    /// Zeroed container_dev fixture. Validity: `container_offline` reads only
    /// the trailing `offline` member — the pristine disassembly's single
    /// memory access — and `to_container_dev` is pure pointer arithmetic, so
    /// the zeroed embedded device is never dereferenced.
    unsafe fn zeroed_container_dev() -> container_dev {
        unsafe { core::mem::zeroed() }
    }

    #[test]
    fn layout_contract_matches_device_composition() {
        assert_eq!(core::mem::offset_of!(container_dev, dev), 0);
        assert_eq!(
            core::mem::offset_of!(container_dev, offline),
            core::mem::size_of::<bindings::device>()
        );
        assert!(core::mem::size_of::<container_dev>() % 8 == 0);
    }

    #[test]
    fn trivial_online_always_returns_zero() {
        unsafe {
            // The implementation never dereferences dev, exactly as upstream;
            // both a null and a live-device argument must produce zero.
            assert_eq!(trivial_online_impl(core::ptr::null_mut()), 0);
            let mut cdev = zeroed_container_dev();
            assert_eq!(
                trivial_online_impl(core::ptr::addr_of_mut!(cdev.dev)),
                0
            );
        }
    }

    #[test]
    fn container_offline_without_callback_returns_zero() {
        unsafe {
            let mut cdev = zeroed_container_dev();
            assert!(cdev.offline.is_none());
            assert_eq!(container_offline_impl(core::ptr::addr_of_mut!(cdev.dev)), 0);
        }
    }

    #[test]
    fn container_offline_dispatches_exact_argument_and_result() {
        unsafe {
            let mut cdev = zeroed_container_dev();
            cdev.offline = Some(fixture_offline);
            RECEIVED_CDEV.store(0, Ordering::Relaxed);

            let dev_ptr = core::ptr::addr_of_mut!(cdev.dev);
            let ret = container_offline_impl(dev_ptr);

            assert_eq!(ret, OFFLINE_SENTINEL);
            // dev is the first member, so the upstream container_of
            // composition hands the callback the fixture's own address.
            assert_eq!(RECEIVED_CDEV.load(Ordering::Relaxed), dev_ptr as usize);
        }
    }

    #[test]
    fn container_of_roundtrip_is_identity_for_first_member() {
        unsafe {
            let mut cdev = zeroed_container_dev();
            let cdev_ptr = core::ptr::addr_of_mut!(cdev);
            let dev_ptr = core::ptr::addr_of_mut!((*cdev_ptr).dev);
            assert_eq!(to_container_dev(dev_ptr), cdev_ptr);
        }
    }

    #[test]
    fn container_subsys_static_composition_is_exact() {
        // SAFETY: the static is immutable upstream-const storage; reads of
        // its scalar/pointer members are confined to the initialized object.
        let bus = core::ptr::addr_of!(container_subsys).cast::<bindings::bus_type>();
        unsafe {
            assert!(!(*bus).name.is_null());
            // Both members denote the one merged CONTAINER_BUS_NAME instance.
            assert_eq!((*bus).name, (*bus).dev_name);
            assert_eq!(
                core::ffi::CStr::from_ptr((*bus).name.cast::<core::ffi::c_char>()),
                c"container"
            );
            // The remaining scalar members are NULL/None exactly as the
            // upstream partial initializer leaves them.
            assert!((*bus).bus_groups.is_null());
            assert!((*bus).dev_groups.is_null());
            assert!((*bus).drv_groups.is_null());
            assert!((*bus).match_.is_none());
            assert!((*bus).uevent.is_none());
            assert!((*bus).probe.is_none());
            assert!((*bus).sync_state.is_none());
            assert!((*bus).remove.is_none());
            assert!((*bus).shutdown.is_none());
            assert!((*bus).irq_get_affinity.is_none());
            assert!((*bus).suspend.is_none());
            assert!((*bus).resume.is_none());
            assert!((*bus).num_vf.is_none());
            assert!((*bus).dma_configure.is_none());
            assert!((*bus).dma_cleanup.is_none());
            assert!((*bus).pm.is_null());
            assert!(!(*bus).driver_override);
        }
    }

    #[test]
    fn container_subsys_callbacks_are_the_static_implementations() {
        unsafe {
            let bus = core::ptr::addr_of!(container_subsys).cast::<bindings::bus_type>();

            assert!((*bus).online.is_some());
            assert!((*bus).offline.is_some());
            let (online, offline) = match ((*bus).online, (*bus).offline) {
                (Some(online), Some(offline)) => (online, offline),
                // Unreachable after the assertions above — KUnit aborts the
                // test on a failed assertion; this arm exists only to keep
                // the match exhaustive without unwrap/expect machinery.
                _ => return,
            };

            assert_eq!(online(core::ptr::null_mut()), 0);
            let mut cdev = zeroed_container_dev();
            assert_eq!(offline(core::ptr::addr_of_mut!(cdev.dev)), 0);

            cdev.offline = Some(fixture_offline);
            RECEIVED_CDEV.store(0, Ordering::Relaxed);
            assert_eq!(offline(core::ptr::addr_of_mut!(cdev.dev)), OFFLINE_SENTINEL);
            assert_eq!(
                RECEIVED_CDEV.load(Ordering::Relaxed),
                core::ptr::addr_of_mut!(cdev.dev) as usize
            );
        }
    }

    #[test]
    fn func_backing_array_is_exact() {
        assert_eq!(&CONTAINER_DEV_INIT_FUNC, b"container_dev_init\0");
    }
}
