// SPDX-License-Identifier: GPL-2.0-only

//! Genuine source-level Rust port of Linux 7.3.7 `drivers/base/faux.c`.

use core::ffi::c_int;
use kernel::ffi::c_char;
use core::ptr;
use kernel::bindings;
use kernel::prelude::*;

const GFP_KERNEL_ZERO: u32 = 0xdc0;

#[repr(C)]
struct FauxObject {
    faux_dev: bindings::faux_device,
    faux_ops: *const bindings::faux_device_ops,
    groups: *const *const bindings::attribute_group,
}

struct SyncBusType(bindings::bus_type);
unsafe impl Sync for SyncBusType {}

struct SyncDriver(bindings::device_driver);
unsafe impl Sync for SyncDriver {}

static FAUX_BUS_NAME: [u8; 5] = *b"faux\0";
static FAUX_DRIVER_NAME: [u8; 12] = *b"faux_driver\0";

static mut FAUX_BUS_ROOT: *mut bindings::device = ptr::null_mut();

unsafe extern "C" fn faux_match(
    _dev: *mut bindings::device,
    _drv: *const bindings::device_driver,
) -> c_int {
    1
}

unsafe extern "C" fn faux_probe(dev: *mut bindings::device) -> c_int {
    // SAFETY: `dev` is a valid device embedded in a `faux_object`.
    unsafe {
        let faux_obj = dev.cast::<FauxObject>();
        let faux_ops = (*faux_obj).faux_ops;

        if !faux_ops.is_null() {
            if let Some(probe) = (*faux_ops).probe {
                let ret = probe(dev.cast::<bindings::faux_device>());
                if ret != 0 {
                    return ret;
                }
            }
        }

        let ret = bindings::device_add_groups(dev, (*faux_obj).groups);
        if ret != 0 && !faux_ops.is_null() {
            if let Some(remove) = (*faux_ops).remove {
                remove(dev.cast::<bindings::faux_device>());
            }
        }
        ret
    }
}

unsafe extern "C" fn faux_remove(dev: *mut bindings::device) {
    // SAFETY: `dev` is a valid device embedded in a `faux_object`.
    unsafe {
        let faux_obj = dev.cast::<FauxObject>();
        bindings::device_remove_groups(dev, (*faux_obj).groups);
        let faux_ops = (*faux_obj).faux_ops;
        if !faux_ops.is_null() {
            if let Some(remove) = (*faux_ops).remove {
                remove(dev.cast::<bindings::faux_device>());
            }
        }
    }
}

static FAUX_BUS_TYPE: SyncBusType = {
    // SAFETY: all-zero bus_type is a valid base for the designated initializer.
    let mut bus: bindings::bus_type = unsafe { core::mem::zeroed() };
    bus.name = FAUX_BUS_NAME.as_ptr().cast::<kernel::ffi::c_char>();
    bus.match_ = Some(faux_match);
    bus.probe = Some(faux_probe);
    bus.remove = Some(faux_remove);
    SyncBusType(bus)
};

static FAUX_DRIVER: SyncDriver = {
    // SAFETY: all-zero device_driver is a valid base for the designated initializer.
    let mut drv: bindings::device_driver = unsafe { core::mem::zeroed() };
    drv.name = FAUX_DRIVER_NAME.as_ptr().cast::<kernel::ffi::c_char>();
    drv.bus = ptr::addr_of!(FAUX_BUS_TYPE.0);
    drv.probe_type = bindings::probe_type_PROBE_FORCE_SYNCHRONOUS;
    drv.suppress_bind_attrs = true;
    SyncDriver(drv)
};

unsafe extern "C" fn faux_device_release(dev: *mut bindings::device) {
    // SAFETY: the faux object is freed by its release callback.
    unsafe {
        bindings::kfree(dev.cast::<core::ffi::c_void>());
    }
}

/// Upstream `struct faux_device *faux_device_create_with_groups(...)`.
///
/// # Safety
///
/// The name must be a valid NUL-terminated string; pointers may be NULL per the
/// upstream contract.
#[export]
pub unsafe extern "C" fn faux_device_create_with_groups(
    name: *const c_char,
    parent: *mut bindings::device,
    faux_ops: *const bindings::faux_device_ops,
    groups: *mut *const bindings::attribute_group,
) -> *mut bindings::faux_device {
    // SAFETY: global state is only touched during early init/device creation.
    unsafe {
        if FAUX_BUS_ROOT.is_null() {
            return ptr::null_mut();
        }

        let faux_obj = bindings::__kmalloc_cache_noprof(
            bindings::kmalloc_caches[0][9],
            GFP_KERNEL_ZERO,
            core::mem::size_of::<FauxObject>(),
        )
        .cast::<FauxObject>();
        if faux_obj.is_null() {
            return ptr::null_mut();
        }

        (*faux_obj).faux_ops = faux_ops;
        (*faux_obj).groups = groups as *const *const bindings::attribute_group;

        let dev = (faux_obj as *mut bindings::device).cast::<bindings::device>();
        bindings::device_initialize(dev);
        (*dev).release = Some(faux_device_release);
        (*dev).parent = if parent.is_null() {
            FAUX_BUS_ROOT
        } else {
            parent
        };
        (*dev).bus = ptr::addr_of!(FAUX_BUS_TYPE.0);
        bindings::dev_set_name(dev, c"%s".as_ptr().cast::<c_char>(), name);
        (*dev).power.set_no_pm(true);

        let ret = bindings::device_add(dev);
        if ret != 0 {
            bindings::_printk(
                c"\x013%s: device_add for faux device '%s' failed with %d\n"
                    .as_ptr()
                    .cast::<kernel::ffi::c_char>(),
                c"faux_device_create_with_groups".as_ptr().cast::<kernel::ffi::c_char>(),
                name,
                ret,
            );
            bindings::put_device(dev);
            return ptr::null_mut();
        }

        if (*dev).driver.is_null() {
            bindings::device_del(dev);
            bindings::put_device(dev);
            return ptr::null_mut();
        }

        faux_obj.cast::<bindings::faux_device>()
    }
}

/// Upstream `struct faux_device *faux_device_create(...)`.
///
/// # Safety
///
/// The name must be a valid NUL-terminated string; pointers may be NULL per the
/// upstream contract.
#[export]
pub unsafe extern "C" fn faux_device_create(
    name: *const c_char,
    parent: *mut bindings::device,
    faux_ops: *const bindings::faux_device_ops,
) -> *mut bindings::faux_device {
    // SAFETY: forwards to the group-aware constructor with NULL groups.
    unsafe { faux_device_create_with_groups(name, parent, faux_ops, ptr::null_mut()) }
}

/// Upstream `void faux_device_destroy(struct faux_device *faux_dev)`.
///
/// # Safety
///
/// `faux_dev` must be a valid device or NULL.
#[export]
pub unsafe extern "C" fn faux_device_destroy(faux_dev: *mut bindings::faux_device) {
    if faux_dev.is_null() {
        return;
    }
    let dev = faux_dev.cast::<bindings::device>();
    // SAFETY: `faux_dev` was obtained from faux_device_create.
    unsafe {
        bindings::device_del(dev);
        bindings::put_device(dev);
    }
}

/// Upstream `int __init faux_bus_init(void)`.
///
/// # Safety
///
/// Called once during early driver-model initialisation.
#[export]
pub unsafe extern "C" fn faux_bus_init() -> c_int {
    // SAFETY: called during early init; registrations follow upstream order.
    unsafe {
        let root = bindings::__root_device_register(FAUX_BUS_NAME.as_ptr().cast::<c_char>(), ptr::null_mut());
        if (root as usize) >= (usize::MAX - 0xffe) {
            return root as isize as c_int;
        }

        let ret = bindings::bus_register(ptr::addr_of!(FAUX_BUS_TYPE.0));
        if ret != 0 {
            bindings::root_device_unregister(root);
            return ret;
        }

        let ret = bindings::driver_register(ptr::addr_of!(FAUX_DRIVER.0) as *mut bindings::device_driver);
        if ret != 0 {
            bindings::bus_unregister(ptr::addr_of!(FAUX_BUS_TYPE.0));
            bindings::root_device_unregister(root);
            return ret;
        }

        FAUX_BUS_ROOT = root;
        0
    }
}

kernel::export_c_symbol_gpl!(faux_device_create_with_groups);
kernel::export_c_symbol_gpl!(faux_device_create);
kernel::export_c_symbol_gpl!(faux_device_destroy);
