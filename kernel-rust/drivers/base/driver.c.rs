// SPDX-License-Identifier: GPL-2.0
//! Pure-Rust migration of Linux 7.3.7 drivers/base/driver.c — exact transcription.
//! No C fallback implementation, no C export shim, and no object-byte payload.
//!
//! Centralized device-driver management. The port preserves the upstream
//! extern/inline boundary exactly:
//!
//! - `klist_iter_init_node`, `klist_next`, `klist_iter_exit`, `get_device`,
//!   `bus_is_registered`, `driver_find`, `bus_add_driver`, `bus_remove_driver`,
//!   `kobject_uevent`, and `deferred_probe_extend_timeout` remain extern
//!   interface edges. None of their logic is reimplemented here.
//! - `to_device_private_driver` is upstream's `container_of` composition and
//!   is therefore a byte subtraction from the embedded `knode_driver` member.
//! - `sysfs_create_file`, `sysfs_remove_file`, `sysfs_create_groups`, and
//!   `sysfs_remove_groups` are upstream static-inline wrappers. Their behavior
//!   is configuration-dependent: with `CONFIG_SYSFS` they call the exported
//!   namespace/group implementations; without it they are no-op success
//!   compositions. The migration validation configuration has no SYSFS, so
//!   the migration object correctly contains no sysfs extern references.
//! - `pr_err`/`pr_warn` are direct `_printk` variadic compositions with the
//!   exact upstream format strings and log-level bytes. Rust's `%pA`-based
//!   printing adapter is not substituted for them.
//! - `WARN(1, ...)` in `driver_unregister` is config-faithful. In the
//!   migration configuration `CONFIG_BUG` is disabled and the warning is a
//!   compile-time no-op exactly as upstream. The x86-64 allyes configuration
//!   branch carries the bug-table/static-call composition.
//!
//! Layout truth is migration-config truth. The assertions below use offsets
//! independently visible in the migration object: `device->p` at 0x48,
//! `device_driver->p` at 0x88, `driver_private.klist_devices` at 0x40,
//! `device_private.knode_driver` at 0x48, and `device_private.device` at
//! 0xc8. They intentionally do not copy the larger allyes layouts.

use kernel::bindings;
use kernel::ffi::{c_char, c_int, c_void};
use kernel::prelude::*;

// Migration-config layout assertions. These types come from bindgen generated
// for the same configuration; the constants make the object-derived layout
// contract explicit and reject accidental use of allyes offsets.
const _: () = {
    assert!(core::mem::size_of::<bindings::kobject>() == 0x40);
    assert!(core::mem::size_of::<bindings::device_private>() == 0xd8);
    assert!(core::mem::size_of::<bindings::driver_private>() == 0x98);
    assert!(core::mem::offset_of!(bindings::device, p) == 0x48);
    assert!(core::mem::offset_of!(bindings::device_driver, bus) == 0x08);
    assert!(core::mem::offset_of!(bindings::device_driver, probe) == 0x38);
    assert!(core::mem::offset_of!(bindings::device_driver, remove) == 0x48);
    assert!(core::mem::offset_of!(bindings::device_driver, shutdown) == 0x50);
    assert!(core::mem::offset_of!(bindings::device_driver, groups) == 0x68);
    assert!(core::mem::offset_of!(bindings::device_driver, p) == 0x88);
    assert!(core::mem::offset_of!(bindings::driver_private, klist_devices) == 0x40);
    assert!(core::mem::offset_of!(bindings::device_private, knode_driver) == 0x48);
    assert!(core::mem::offset_of!(bindings::device_private, device) == 0xc8);
    assert!(core::mem::offset_of!(bindings::bus_type, probe) == 0x38);
    assert!(core::mem::offset_of!(bindings::bus_type, remove) == 0x48);
    assert!(core::mem::offset_of!(bindings::bus_type, shutdown) == 0x50);
};

#[inline(always)]
fn einval() -> c_int {
    -(bindings::EINVAL as c_int)
}

#[inline(always)]
fn ebusy() -> c_int {
    -(bindings::EBUSY as c_int)
}

/// Upstream `to_device_private_driver()` — `container_of` byte subtraction.
///
/// # Safety
///
/// `node` must be null or the embedded `knode_driver` member of a valid
/// `struct device_private`, matching the upstream iterator contract.
#[inline(always)]
unsafe fn to_device_private_driver(node: *mut bindings::klist_node) -> *mut bindings::device_private {
    unsafe {
        (node as *mut u8)
            .sub(core::mem::offset_of!(bindings::device_private, knode_driver))
            as *mut bindings::device_private
    }
}

/// Upstream file-local `next_device()` helper.
///
/// # Safety
///
/// `iter` must be a live `klist_iter` initialized by the klist core.
#[inline(always)]
unsafe fn next_device(iter: *mut bindings::klist_iter) -> *mut bindings::device {
    unsafe {
        let node = bindings::klist_next(iter);
        let mut dev: *mut bindings::device = core::ptr::null_mut();

        if !node.is_null() {
            let dev_prv = to_device_private_driver(node);
            dev = (*dev_prv).device;
        }
        dev
    }
}

/// Kernel layout of `driver_attribute.attr` as used by the upstream wrappers.
///
/// # Safety
///
/// `attr` must be valid for the duration of the sysfs call. As in upstream,
/// null is not checked here; public entry points preserve their C contracts.
#[inline(always)]
unsafe fn driver_attr_attr(attr: *const bindings::driver_attribute) -> *const bindings::attribute {
    unsafe { core::ptr::addr_of!((*attr).attr) }
}

/// Compute `&drv->p->kobj` exactly as upstream. The pointee is not accessed.
///
/// # Safety
///
/// `drv` must be valid. A null private pointer produces the same address
/// arithmetic result as the C expression; whether that is meaningful is the
/// caller/sysfs implementation's upstream contract.
#[inline(always)]
unsafe fn driver_kobj(drv: *const bindings::device_driver) -> *mut bindings::kobject {
    unsafe { core::ptr::addr_of_mut!((*(*drv).p).kobj) }
}

// `ns_common` is an opaque pointee at this ABI boundary. The improper-ctypes
// warning is triggered by a zero-sized deep field in the migration bindgen
// layout; passing the pointer does not depend on that pointee's Rust field
// composition, exactly as in the C prototype.
#[cfg(CONFIG_SYSFS)]
#[allow(improper_ctypes)]
unsafe extern "C" {
    /// Upstream fs/sysfs/file.c extern used only when CONFIG_SYSFS is enabled.
    fn sysfs_create_file_ns(
        kobj: *mut bindings::kobject,
        attr: *const bindings::attribute,
        ns: *const bindings::ns_common,
    ) -> c_int;
    /// Upstream fs/sysfs/file.c extern used only when CONFIG_SYSFS is enabled.
    fn sysfs_remove_file_ns(
        kobj: *mut bindings::kobject,
        attr: *const bindings::attribute,
        ns: *const bindings::ns_common,
    );
    /// Upstream fs/sysfs/group.c extern used only when CONFIG_SYSFS is enabled.
    fn sysfs_create_groups(
        kobj: *mut bindings::kobject,
        groups: *const *const bindings::attribute_group,
    ) -> c_int;
    /// Upstream fs/sysfs/group.c extern used only when CONFIG_SYSFS is enabled.
    fn sysfs_remove_groups(
        kobj: *mut bindings::kobject,
        groups: *const *const bindings::attribute_group,
    );
}

/// Upstream static-inline `sysfs_create_file()` composition.
#[cfg(CONFIG_SYSFS)]
#[inline(always)]
unsafe fn sysfs_create_file(kobj: *mut bindings::kobject, attr: *const bindings::attribute) -> c_int {
    unsafe { sysfs_create_file_ns(kobj, attr, core::ptr::null()) }
}

/// CONFIG_SYSFS=n upstream static-inline no-op success composition.
#[cfg(not(CONFIG_SYSFS))]
#[inline(always)]
unsafe fn sysfs_create_file(_kobj: *mut bindings::kobject, _attr: *const bindings::attribute) -> c_int {
    0
}

/// Upstream static-inline `sysfs_remove_file()` composition.
#[cfg(CONFIG_SYSFS)]
#[inline(always)]
unsafe fn sysfs_remove_file(kobj: *mut bindings::kobject, attr: *const bindings::attribute) {
    unsafe { sysfs_remove_file_ns(kobj, attr, core::ptr::null()) }
}

/// CONFIG_SYSFS=n upstream static-inline no-op composition.
#[cfg(not(CONFIG_SYSFS))]
#[inline(always)]
unsafe fn sysfs_remove_file(_kobj: *mut bindings::kobject, _attr: *const bindings::attribute) {}

/// Upstream sysfs group creation behind its exact CONFIG_SYSFS boundary.
#[cfg(CONFIG_SYSFS)]
#[inline(always)]
unsafe fn sysfs_create_groups_inline(
    kobj: *mut bindings::kobject,
    groups: *const *const bindings::attribute_group,
) -> c_int {
    unsafe { sysfs_create_groups(kobj, groups) }
}

/// CONFIG_SYSFS=n upstream static-inline no-op success composition.
#[cfg(not(CONFIG_SYSFS))]
#[inline(always)]
unsafe fn sysfs_create_groups_inline(
    _kobj: *mut bindings::kobject,
    _groups: *const *const bindings::attribute_group,
) -> c_int {
    0
}

/// Upstream sysfs group removal behind its exact CONFIG_SYSFS boundary.
#[cfg(CONFIG_SYSFS)]
#[inline(always)]
unsafe fn sysfs_remove_groups_inline(
    kobj: *mut bindings::kobject,
    groups: *const *const bindings::attribute_group,
) {
    unsafe { sysfs_remove_groups(kobj, groups) }
}

/// CONFIG_SYSFS=n upstream static-inline no-op composition.
#[cfg(not(CONFIG_SYSFS))]
#[inline(always)]
unsafe fn sysfs_remove_groups_inline(
    _kobj: *mut bindings::kobject,
    _groups: *const *const bindings::attribute_group,
) {
}

#[cfg(CONFIG_PRINTK)]
#[link_section = ".rodata.str1.1"]
static FMT_BUS_NOT_INITIALIZED: [u8; 94] = *b"\x013Driver '%s' was unable to register with bus_type '%s' because the bus was not initialized.\n\0";

#[cfg(CONFIG_PRINTK)]
#[link_section = ".rodata.str1.1"]
static FMT_NEEDS_UPDATING: [u8; 60] = *b"\x014Driver '%s' needs updating - please use bus_type methods\n\0";

#[cfg(CONFIG_PRINTK)]
#[link_section = ".rodata.str1.1"]
static FMT_ALREADY_REGISTERED: [u8; 57] = *b"\x013Error: Driver '%s' is already registered, aborting...\n\0";

/// Upstream `pr_err()` for the uninitialized-bus registration failure.
#[cfg(CONFIG_PRINTK)]
#[inline(always)]
unsafe fn pr_err_bus_not_initialized(drv: *mut bindings::device_driver) {
    unsafe {
        bindings::_printk(
            FMT_BUS_NOT_INITIALIZED.as_ptr().cast::<c_char>(),
            (*drv).name,
            (*(*drv).bus).name,
        );
    }
}

/// CONFIG_PRINTK=n upstream inline `_printk` composition: no output.
#[cfg(not(CONFIG_PRINTK))]
#[inline(always)]
unsafe fn pr_err_bus_not_initialized(_drv: *mut bindings::device_driver) {}

/// Upstream `pr_warn()` for simultaneous bus-type and driver methods.
#[cfg(CONFIG_PRINTK)]
#[inline(always)]
unsafe fn pr_warn_needs_updating(drv: *mut bindings::device_driver) {
    unsafe {
        bindings::_printk(
            FMT_NEEDS_UPDATING.as_ptr().cast::<c_char>(),
            (*drv).name,
        );
    }
}

/// CONFIG_PRINTK=n upstream inline `_printk` composition: no output.
#[cfg(not(CONFIG_PRINTK))]
#[inline(always)]
unsafe fn pr_warn_needs_updating(_drv: *mut bindings::device_driver) {}

/// Upstream `pr_err()` for duplicate driver registration.
#[cfg(CONFIG_PRINTK)]
#[inline(always)]
unsafe fn pr_err_already_registered(drv: *mut bindings::device_driver) {
    unsafe {
        bindings::_printk(
            FMT_ALREADY_REGISTERED.as_ptr().cast::<c_char>(),
            (*drv).name,
        );
    }
}

/// CONFIG_PRINTK=n upstream inline `_printk` composition: no output.
#[cfg(not(CONFIG_PRINTK))]
#[inline(always)]
unsafe fn pr_err_already_registered(_drv: *mut bindings::device_driver) {}

/// Upstream `WARN(1, "Unexpected driver unregister!\n")` for CONFIG_BUG=n:
/// the condition is evaluated and `no_printk` produces no machine code.
#[cfg(not(CONFIG_BUG))]
#[inline(always)]
fn warn_unexpected_driver_unregister() {}

#[cfg(all(
    CONFIG_BUG,
    target_arch = "x86_64",
    CONFIG_GENERIC_BUG,
    CONFIG_GENERIC_BUG_RELATIVE_POINTERS,
    CONFIG_HAVE_STATIC_CALL
))]
mod warn_x86_static_call {
    use super::*;

    /// Format string carried by the bug entry. This WARN site has no
    /// additional printf arguments, so the static call receives only the bug
    /// entry exactly as upstream.
    #[link_section = ".rodata.str1.1"]
    pub(super) static WARN_FORMAT: [u8; 31] = *b"Unexpected driver unregister!\n\0";

    /// Upstream `__FILE__` value for this compilation unit.
    #[cfg(CONFIG_DEBUG_BUGVERBOSE)]
    #[link_section = ".rodata.str1.1"]
    static DRIVER_FILE: [u8; 22] = *b"drivers/base/driver.c\0";

    unsafe extern "C" {
        /// Static-call trampoline declared by upstream DECLARE_STATIC_CALL(WARN_trap, ...).
        fn __SCT__WARN_trap(bug: *mut c_void, ...);
    }

    // With CONFIG_HAVE_STATIC_CALL_INLINE, `static_call_mod(WARN_trap)` also
    // force-references the static-call key so objtool can construct
    // .static_call_sites. This is metadata only, not a copy of executable
    // object bytes. Without the inline static-call feature the key is not
    // address-taken at the call site.
    #[cfg(CONFIG_HAVE_STATIC_CALL_INLINE)]
    core::arch::global_asm!(
        ".pushsection .discard.addressable,\"wa\",@progbits",
        ".p2align 3",
        ".type __UNIQUE_ID_addressable___SCK__WARN_trap_driver,@object",
        "__UNIQUE_ID_addressable___SCK__WARN_trap_driver:",
        ".size __UNIQUE_ID_addressable___SCK__WARN_trap_driver,0x8",
        ".quad __SCK__WARN_trap",
        ".popsection",
    );

    /// Emit the upstream x86 WARN-with-args trap composition in its
    /// relative-pointer/debug-verbose form. The line number is the upstream
    /// WARN line (198 in drivers/base/driver.c) and the flags are
    /// BUGFLAG_WARNING|BUGFLAG_ARGS|BUGFLAG_TAINT(TAINT_WARN).
    #[cfg(CONFIG_DEBUG_BUGVERBOSE)]
    pub(super) unsafe fn warn_unexpected() {
        let mut bug: *mut c_void = core::ptr::null_mut();
        unsafe {
            core::arch::asm!(
                "lea (2f)(%rip), {bug}",
                "1:",
                ".pushsection __bug_table,\"aw\"",
                "912:",
                ".pushsection .discard.annotate_data,\"M\",@progbits,8",
                ".long 912b - ., 1",
                ".popsection",
                "2:",
                ".long 1b - .",
                ".long {format} - .",
                ".long {file} - .",
                ".word {line}",
                ".word {flags}",
                ".org 2b + {size}",
                ".popsection",
                bug = out(reg) bug,
                format = sym WARN_FORMAT,
                file = sym DRIVER_FILE,
                line = const 198usize,
                flags = const 0x0911usize,
                size = const 16usize,
                options(att_syntax, preserves_flags)
            );
            __SCT__WARN_trap(bug);
            // Upstream uses an empty asm barrier here to inhibit tail-call optimization.
            core::arch::asm!("", options(nomem, nostack, preserves_flags));
        }
    }

    /// Emit the same x86 WARN-with-args composition without the verbose
    /// file/line fields. `struct bug_entry` is then 12 bytes: two relative
    /// pointers, the flags word, and structure tail padding.
    #[cfg(not(CONFIG_DEBUG_BUGVERBOSE))]
    pub(super) unsafe fn warn_unexpected() {
        let mut bug: *mut c_void = core::ptr::null_mut();
        unsafe {
            core::arch::asm!(
                "lea (2f)(%rip), {bug}",
                "1:",
                ".pushsection __bug_table,\"aw\"",
                "912:",
                ".pushsection .discard.annotate_data,\"M\",@progbits,8",
                ".long 912b - ., 1",
                ".popsection",
                "2:",
                ".long 1b - .",
                ".long {format} - .",
                ".word {flags}",
                ".org 2b + {size}",
                ".popsection",
                bug = out(reg) bug,
                format = sym WARN_FORMAT,
                flags = const 0x0911usize,
                size = const 12usize,
                options(att_syntax, preserves_flags)
            );
            __SCT__WARN_trap(bug);
            // Upstream uses an empty asm barrier here to inhibit tail-call optimization.
            core::arch::asm!("", options(nomem, nostack, preserves_flags));
        }
    }
}

/// Upstream WARN for x86-64 CONFIG_BUG configurations. x86 selects
/// GENERIC_BUG, GENERIC_BUG_RELATIVE_POINTERS, and HAVE_STATIC_CALL when BUG
/// support is enabled; DEBUG_BUGVERBOSE and HAVE_STATIC_CALL_INLINE only
/// select the entry shape and key-addressable metadata inside the module.
#[cfg(all(
    CONFIG_BUG,
    target_arch = "x86_64",
    CONFIG_GENERIC_BUG,
    CONFIG_GENERIC_BUG_RELATIVE_POINTERS,
    CONFIG_HAVE_STATIC_CALL
))]
#[inline(always)]
fn warn_unexpected_driver_unregister() {
    unsafe { warn_x86_static_call::warn_unexpected() }
}

/// Iterator for devices bound to a driver.
///
/// Upstream contract: iterate over `drv`'s device list calling `fn_` for each
/// device, stopping early and returning the callback's first nonzero error.
/// `start`, when non-null, seeds the klist iterator with that device's driver
/// node. A null driver returns `-EINVAL` before touching the list.
///
/// # Safety
///
/// Upstream contract: `drv` and optional `start` must be valid driver-core
/// objects when non-null, and `fn_` must be a valid device iteration callback.
#[export]
pub unsafe extern "C" fn driver_for_each_device(
    drv: *mut bindings::device_driver,
    start: *mut bindings::device,
    data: *mut c_void,
    fn_: bindings::device_iter_t,
) -> c_int {
    unsafe {
        if drv.is_null() {
            return einval();
        }

        let mut iter = core::mem::MaybeUninit::<bindings::klist_iter>::uninit();
        let iter_ptr = iter.as_mut_ptr();
        let start_node = if start.is_null() {
            core::ptr::null_mut()
        } else {
            core::ptr::addr_of_mut!((*(*start).p).knode_driver)
        };

        bindings::klist_iter_init_node(
            core::ptr::addr_of_mut!((*(*drv).p).klist_devices),
            iter_ptr,
            start_node,
        );

        let mut error = 0;
        while error == 0 {
            let dev = next_device(iter_ptr);
            if dev.is_null() {
                break;
            }
            error = fn_.unwrap_unchecked()(dev, data);
        }
        bindings::klist_iter_exit(iter_ptr);
        error
    }
}
kernel::export_c_symbol_gpl!(driver_for_each_device);

/// Device iterator for locating a particular device.
///
/// Returns the first device for which `match_` returns nonzero, with a device
/// reference acquired through upstream `get_device`.
///
/// # Safety
///
/// Upstream contract: `drv` and optional `start` must be valid driver-core
/// objects when non-null, and `match_` must be a valid match callback.
#[export]
pub unsafe extern "C" fn driver_find_device(
    drv: *const bindings::device_driver,
    start: *mut bindings::device,
    data: *const c_void,
    match_: bindings::device_match_t,
) -> *mut bindings::device {
    unsafe {
        if drv.is_null() || (*drv).p.is_null() {
            return core::ptr::null_mut();
        }

        let mut iter = core::mem::MaybeUninit::<bindings::klist_iter>::uninit();
        let iter_ptr = iter.as_mut_ptr();
        let start_node = if start.is_null() {
            core::ptr::null_mut()
        } else {
            core::ptr::addr_of_mut!((*(*start).p).knode_driver)
        };

        bindings::klist_iter_init_node(
            core::ptr::addr_of_mut!((*(*drv).p).klist_devices),
            iter_ptr,
            start_node,
        );

        let mut dev;
        loop {
            dev = next_device(iter_ptr);
            if dev.is_null() {
                break;
            }
            if match_.unwrap_unchecked()(dev, data) != 0 {
                bindings::get_device(dev);
                break;
            }
        }
        bindings::klist_iter_exit(iter_ptr);
        dev
    }
}
kernel::export_c_symbol_gpl!(driver_find_device);

/// Create a sysfs file for a driver.
///
/// # Safety
///
/// Upstream contract: when non-null, `drv` and `attr` must be valid objects.
/// With CONFIG_SYSFS=n the sysfs operation is upstream's no-op success path.
#[export]
pub unsafe extern "C" fn driver_create_file(
    drv: *const bindings::device_driver,
    attr: *const bindings::driver_attribute,
) -> c_int {
    unsafe {
        if drv.is_null() {
            einval()
        } else {
            sysfs_create_file(driver_kobj(drv), driver_attr_attr(attr))
        }
    }
}
kernel::export_c_symbol_gpl!(driver_create_file);

/// Remove a sysfs file for a driver.
///
/// # Safety
///
/// Upstream contract: when non-null, `drv` and `attr` must be valid objects.
#[export]
pub unsafe extern "C" fn driver_remove_file(
    drv: *const bindings::device_driver,
    attr: *const bindings::driver_attribute,
) {
    unsafe {
        if !drv.is_null() {
            sysfs_remove_file(driver_kobj(drv), driver_attr_attr(attr));
        }
    }
}
kernel::export_c_symbol_gpl!(driver_remove_file);

/// Add the driver's attribute groups.
///
/// This global driver-core internal function is intentionally not an exported
/// module symbol, exactly as upstream.
///
/// # Safety
///
/// Upstream contract: `drv` must be valid; `groups` is either null or a
/// null-terminated attribute-group array accepted by sysfs.
#[export]
pub unsafe extern "C" fn driver_add_groups(
    drv: *const bindings::device_driver,
    groups: *const *const bindings::attribute_group,
) -> c_int {
    unsafe { sysfs_create_groups_inline(driver_kobj(drv), groups) }
}

/// Remove the driver's attribute groups.
///
/// This global driver-core internal function is intentionally not an exported
/// module symbol, exactly as upstream.
///
/// # Safety
///
/// Upstream contract: `drv` must be valid; `groups` is either null or a
/// null-terminated attribute-group array accepted by sysfs.
#[export]
pub unsafe extern "C" fn driver_remove_groups(
    drv: *const bindings::device_driver,
    groups: *const *const bindings::attribute_group,
) {
    unsafe { sysfs_remove_groups_inline(driver_kobj(drv), groups) }
}

/// Register a driver with its bus.
///
/// # Safety
///
/// Upstream contract: `drv` must be a valid, initialized driver whose bus
/// pointer is valid. Registration failure paths preserve the upstream order:
/// bus validation, legacy-method warning, duplicate detection, bus insertion,
/// group creation/rollback, uevent, then deferred-probe timeout extension.
#[export]
pub unsafe extern "C" fn driver_register(drv: *mut bindings::device_driver) -> c_int {
    unsafe {
        if !bindings::bus_is_registered((*drv).bus) {
            pr_err_bus_not_initialized(drv);
            return einval();
        }

        let bus = (*drv).bus;
        if ((*bus).probe.is_some() && (*drv).probe.is_some())
            || ((*bus).remove.is_some() && (*drv).remove.is_some())
            || ((*bus).shutdown.is_some() && (*drv).shutdown.is_some())
        {
            pr_warn_needs_updating(drv);
        }

        let other = bindings::driver_find((*drv).name, bus);
        if !other.is_null() {
            pr_err_already_registered(drv);
            return ebusy();
        }

        let mut ret = bindings::bus_add_driver(drv);
        if ret != 0 {
            return ret;
        }
        ret = driver_add_groups(drv, (*drv).groups);
        if ret != 0 {
            bindings::bus_remove_driver(drv);
            return ret;
        }
        bindings::kobject_uevent(
            driver_kobj(drv),
            bindings::kobject_action_KOBJ_ADD,
        );
        bindings::deferred_probe_extend_timeout();

        ret
    }
}
kernel::export_c_symbol_gpl!(driver_register);

/// Remove a driver from the system.
///
/// # Safety
///
/// Upstream contract: `drv` should be a registered driver. Null or partially
/// initialized drivers take the upstream WARN-and-return path.
#[export]
pub unsafe extern "C" fn driver_unregister(drv: *mut bindings::device_driver) {
    unsafe {
        if drv.is_null() || (*drv).p.is_null() {
            warn_unexpected_driver_unregister();
            return;
        }
        driver_remove_groups(drv, (*drv).groups);
        bindings::bus_remove_driver(drv);
    }
}
kernel::export_c_symbol_gpl!(driver_unregister);

// printk-index metadata is part of the upstream printk macro expansion when
// CONFIG_PRINTK_INDEX=y. It has no runtime effect and is entirely cfg-excised
// in the migration configuration.
#[cfg(all(CONFIG_PRINTK, CONFIG_PRINTK_INDEX))]
mod printk_index_metadata {
    use super::*;

    /// Upstream `struct pi_entry` (include/linux/printk.h), packed exactly as
    /// in C. Only static metadata is produced; the fields are not read here.
    #[repr(C, packed)]
    struct PiEntry {
        fmt: *const c_char,
        func: *const c_char,
        file: *const c_char,
        line: u32,
        level: *const c_char,
        subsys_fmt_prefix: *const c_char,
    }

    // SAFETY: PiEntry instances are immutable printk metadata. Their raw
    // pointers refer only to immutable static byte strings or are null.
    unsafe impl Sync for PiEntry {}

    /// Raw pointer storage in `.printk_index`; transparent over the upstream
    /// pointer-sized table entry.
    #[repr(transparent)]
    struct PiEntryPtr(*const PiEntry);

    // SAFETY: the pointer is immutable metadata and points at an immutable
    // PiEntry for the entire kernel lifetime.
    unsafe impl Sync for PiEntryPtr {}

    // x86-64 upstream layout: three pointers, a u32 line, then two packed
    // trailing pointers. The packed entry is 44 bytes and the table payload
    // is one 8-byte pointer per printk invocation.
    const _: () = {
        assert!(core::mem::size_of::<PiEntry>() == 44);
        assert!(core::mem::align_of::<PiEntry>() == 1);
        assert!(core::mem::offset_of!(PiEntry, fmt) == 0);
        assert!(core::mem::offset_of!(PiEntry, func) == 8);
        assert!(core::mem::offset_of!(PiEntry, file) == 16);
        assert!(core::mem::offset_of!(PiEntry, line) == 24);
        assert!(core::mem::offset_of!(PiEntry, level) == 28);
        assert!(core::mem::offset_of!(PiEntry, subsys_fmt_prefix) == 36);
        assert!(core::mem::size_of::<PiEntryPtr>() == 8);
    };

    #[link_section = ".rodata.str1.1"]
    static DRIVER_REGISTER_FUNC: [u8; 16] = *b"driver_register\0";
    #[link_section = ".rodata.str1.1"]
    static DRIVER_FILE: [u8; 22] = *b"drivers/base/driver.c\0";

    macro_rules! pi_entry {
        ($name:ident, $fmt:ident, $line:expr) => {
            static $name: PiEntry = PiEntry {
                fmt: $fmt.as_ptr().cast::<c_char>(),
                func: DRIVER_REGISTER_FUNC.as_ptr().cast::<c_char>(),
                file: DRIVER_FILE.as_ptr().cast::<c_char>(),
                line: $line,
                level: core::ptr::null(),
                subsys_fmt_prefix: core::ptr::null(),
            };
        };
    }

    pi_entry!(PI_BUS_NOT_INITIALIZED, FMT_BUS_NOT_INITIALIZED, 156);
    pi_entry!(PI_NEEDS_UPDATING, FMT_NEEDS_UPDATING, 164);
    pi_entry!(PI_ALREADY_REGISTERED, FMT_ALREADY_REGISTERED, 169);

    macro_rules! pi_pointer {
        ($name:ident, $entry:ident) => {
            #[used]
            #[link_section = ".printk_index"]
            static $name: PiEntryPtr = PiEntryPtr(core::ptr::addr_of!($entry));
        };
    }

    pi_pointer!(PI_PTR_BUS_NOT_INITIALIZED, PI_BUS_NOT_INITIALIZED);
    pi_pointer!(PI_PTR_NEEDS_UPDATING, PI_NEEDS_UPDATING);
    pi_pointer!(PI_PTR_ALREADY_REGISTERED, PI_ALREADY_REGISTERED);
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(driver_core_rust)]
mod tests {
    use super::*;

    static TEST_DRIVER_NAME: [u8; 17] = *b"driver-rust-test\0";
    static TEST_BUS_NAME: [u8; 16] = *b"driver-rust-bus\0";

    #[repr(C)]
    struct IterCapture {
        count: usize,
        seen: [usize; 4],
        stop_after: usize,
        error: c_int,
    }

    unsafe extern "C" fn record_iteration(
        dev: *mut bindings::device,
        data: *mut c_void,
    ) -> c_int {
        unsafe {
            let capture = &mut *(data as *mut IterCapture);
            if capture.count < capture.seen.len() {
                capture.seen[capture.count] = dev as usize;
            }
            capture.count = capture.count.wrapping_add(1);
            if capture.count == capture.stop_after {
                capture.error
            } else {
                0
            }
        }
    }

    unsafe extern "C" fn match_data_identity(
        dev: *mut bindings::device,
        data: *const c_void,
    ) -> c_int {
        (dev as *const c_void == data) as c_int
    }

    #[repr(C)]
    struct IterFixture {
        driver_private: bindings::driver_private,
        driver: bindings::device_driver,
        dev1_private: bindings::device_private,
        dev2_private: bindings::device_private,
        dev1: bindings::device,
        dev2: bindings::device,
    }

    /// Initialize a real two-device klist fixture in its final storage. The
    /// fixture is intentionally initialized through `&mut` because it contains
    /// raw self-referential pointers; constructing and returning it by value
    /// would invalidate those pointers.
    unsafe fn init_iter_fixture(fixture: &mut IterFixture) {
        unsafe {
            core::ptr::write_bytes(
                fixture as *mut IterFixture as *mut u8,
                0,
                core::mem::size_of::<IterFixture>(),
            );

            bindings::klist_init(
                core::ptr::addr_of_mut!(fixture.driver_private.klist_devices),
                None,
                None,
            );
            fixture.driver.p = core::ptr::addr_of_mut!(fixture.driver_private);

            fixture.dev1_private.device = core::ptr::addr_of_mut!(fixture.dev1);
            fixture.dev2_private.device = core::ptr::addr_of_mut!(fixture.dev2);
            fixture.dev1.p = core::ptr::addr_of_mut!(fixture.dev1_private);
            fixture.dev2.p = core::ptr::addr_of_mut!(fixture.dev2_private);

            // get_device()/put_device() require a live, initialized kobject.
            // Initial count one lets the reference acquired by driver_find_device
            // return to one on put_device, so no release callback is ever reached.
            fixture.dev1.kobj.kref.refcount.refs.counter = 1;
            fixture.dev1.kobj.set_state_initialized(1);
            fixture.dev2.kobj.kref.refcount.refs.counter = 1;
            fixture.dev2.kobj.set_state_initialized(1);

            bindings::klist_add_tail(
                core::ptr::addr_of_mut!(fixture.dev1_private.knode_driver),
                core::ptr::addr_of_mut!(fixture.driver_private.klist_devices),
            );
            bindings::klist_add_tail(
                core::ptr::addr_of_mut!(fixture.dev2_private.knode_driver),
                core::ptr::addr_of_mut!(fixture.driver_private.klist_devices),
            );
        }
    }

    unsafe fn teardown_iter_fixture(fixture: &mut IterFixture) {
        unsafe {
            bindings::klist_del(core::ptr::addr_of_mut!(fixture.dev1_private.knode_driver));
            bindings::klist_del(core::ptr::addr_of_mut!(fixture.dev2_private.knode_driver));
        }
    }

    #[test]
    fn for_each_device_visits_driver_devices_in_order() {
        unsafe {
            let mut fixture: IterFixture = core::mem::zeroed();
            init_iter_fixture(&mut fixture);
            let mut capture = IterCapture {
                count: 0,
                seen: [0; 4],
                stop_after: usize::MAX,
                error: 0,
            };

            let dev1_addr = core::ptr::addr_of_mut!(fixture.dev1) as usize;
            let dev2_addr = core::ptr::addr_of_mut!(fixture.dev2) as usize;
            let ret = driver_for_each_device(
                core::ptr::addr_of_mut!(fixture.driver),
                core::ptr::null_mut(),
                core::ptr::addr_of_mut!(capture) as *mut c_void,
                Some(record_iteration),
            );
            let count = capture.count;
            let seen = capture.seen;

            // Tear down before assertions: KUnit assertion failure aborts the
            // test, and the klist must never retain nodes in dead stack storage.
            teardown_iter_fixture(&mut fixture);
            assert_eq!(ret, 0);
            assert_eq!(count, 2);
            assert_eq!(seen[0], dev1_addr);
            assert_eq!(seen[1], dev2_addr);
        }
    }

    #[test]
    fn for_each_device_start_and_callback_error_match_upstream() {
        unsafe {
            let mut fixture: IterFixture = core::mem::zeroed();
            init_iter_fixture(&mut fixture);
            let mut capture = IterCapture {
                count: 0,
                seen: [0; 4],
                stop_after: usize::MAX,
                error: 0,
            };

            let dev2_addr = core::ptr::addr_of_mut!(fixture.dev2) as usize;
            // klist_iter_init_node starts iteration after the supplied node.
            let start_ret = driver_for_each_device(
                core::ptr::addr_of_mut!(fixture.driver),
                core::ptr::addr_of_mut!(fixture.dev1),
                core::ptr::addr_of_mut!(capture) as *mut c_void,
                Some(record_iteration),
            );
            let start_count = capture.count;
            let start_seen = capture.seen;

            capture = IterCapture {
                count: 0,
                seen: [0; 4],
                stop_after: 1,
                error: -7,
            };
            let error_ret = driver_for_each_device(
                core::ptr::addr_of_mut!(fixture.driver),
                core::ptr::null_mut(),
                core::ptr::addr_of_mut!(capture) as *mut c_void,
                Some(record_iteration),
            );
            let error_count = capture.count;

            // Teardown before any assertion can abort the test (see above).
            teardown_iter_fixture(&mut fixture);
            assert_eq!(start_ret, 0);
            assert_eq!(start_count, 1);
            assert_eq!(start_seen[0], dev2_addr);
            assert_eq!(error_ret, -7);
            assert_eq!(error_count, 1);
        }
    }

    #[test]
    fn find_device_matches_and_acquires_exactly_one_reference() {
        unsafe {
            let mut fixture: IterFixture = core::mem::zeroed();
            init_iter_fixture(&mut fixture);
            let target = core::ptr::addr_of_mut!(fixture.dev2);

            let found = driver_find_device(
                core::ptr::addr_of_mut!(fixture.driver),
                core::ptr::null_mut(),
                target as *const c_void,
                Some(match_data_identity),
            );
            let refs_after_get = fixture.dev2.kobj.kref.refcount.refs.counter;
            if !found.is_null() {
                bindings::put_device(found);
            }
            let refs_after_put = fixture.dev2.kobj.kref.refcount.refs.counter;

            let missing = driver_find_device(
                core::ptr::addr_of_mut!(fixture.driver),
                core::ptr::null_mut(),
                core::ptr::null(),
                Some(match_data_identity),
            );

            // Teardown before assertions can abort the test (see above).
            teardown_iter_fixture(&mut fixture);
            assert_eq!(found, target);
            assert_eq!(refs_after_get, 2);
            assert_eq!(refs_after_put, 1);
            assert!(missing.is_null());
        }
    }

    #[test]
    fn null_driver_arguments_follow_upstream_validation() {
        unsafe {
            assert_eq!(
                driver_for_each_device(
                    core::ptr::null_mut(),
                    core::ptr::null_mut(),
                    core::ptr::null_mut(),
                    None,
                ),
                einval(),
            );
            assert!(driver_find_device(
                core::ptr::null(),
                core::ptr::null_mut(),
                core::ptr::null(),
                None,
            )
            .is_null());
            assert_eq!(
                driver_create_file(core::ptr::null(), core::ptr::null()),
                einval(),
            );

            let mut drv: bindings::device_driver = core::mem::zeroed();
            driver_remove_file(core::ptr::null(), core::ptr::null());
            assert!(driver_find_device(
                core::ptr::addr_of_mut!(drv),
                core::ptr::null_mut(),
                core::ptr::null(),
                None,
            )
            .is_null());
        }
    }

    #[cfg(not(CONFIG_SYSFS))]
    #[test]
    fn sysfs_disabled_file_and_groups_are_noop_success() {
        unsafe {
            let mut driver_private: bindings::driver_private = core::mem::zeroed();
            let mut drv: bindings::device_driver = core::mem::zeroed();
            let attr: bindings::driver_attribute = core::mem::zeroed();
            drv.p = core::ptr::addr_of_mut!(driver_private);

            assert_eq!(
                driver_create_file(
                    core::ptr::addr_of_mut!(drv),
                    core::ptr::addr_of!(attr),
                ),
                0,
            );
            driver_remove_file(
                core::ptr::addr_of_mut!(drv),
                core::ptr::addr_of!(attr),
            );
            assert_eq!(
                driver_add_groups(core::ptr::addr_of_mut!(drv), core::ptr::null()),
                0,
            );
            driver_remove_groups(core::ptr::addr_of_mut!(drv), core::ptr::null());
        }
    }

    #[test]
    fn register_rejects_driver_on_unregistered_bus() {
        unsafe {
            let mut bus: bindings::bus_type = core::mem::zeroed();
            let mut drv: bindings::device_driver = core::mem::zeroed();
            bus.name = TEST_BUS_NAME.as_ptr().cast::<c_char>();
            drv.name = TEST_DRIVER_NAME.as_ptr().cast::<c_char>();
            drv.bus = core::ptr::addr_of_mut!(bus);

            assert_eq!(driver_register(core::ptr::addr_of_mut!(drv)), einval());
        }
    }
}
