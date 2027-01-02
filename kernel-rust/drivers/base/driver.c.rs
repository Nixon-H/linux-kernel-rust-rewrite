// SPDX-License-Identifier: GPL-2.0

//! Genuine source-level Rust port of Linux 7.3.7 `drivers/base/driver.c`.
//!
//! The migration configuration has `CONFIG_SYSFS` unset, so the sysfs file and
//! group helpers are the upstream no-op stubs, and `driver_create_file()` only
//! validates its driver argument.

use core::ffi::{c_int, c_void};
use core::ptr;
use kernel::bindings;
use kernel::prelude::*;

const EINVAL: c_int = 22;
const EBUSY: c_int = 16;


#[inline(always)]
unsafe fn next_device(i: *mut bindings::klist_iter) -> *mut bindings::device {
    // SAFETY: `i` is a valid klist iterator over a driver's device list.
    let n = unsafe { bindings::klist_next(i) };
    if n.is_null() {
        return ptr::null_mut();
    }
    // `to_device_private_driver(n)` is container_of on the `knode_driver` member.
    let dp = unsafe {
        (n as *mut u8)
            .sub(core::mem::offset_of!(bindings::device_private, knode_driver))
            .cast::<bindings::device_private>()
    };
    // SAFETY: klist nodes returned by `klist_next` are embedded in device_private.
    unsafe { (*dp).device }
}

/// Upstream `int driver_for_each_device(struct device_driver *drv, struct device *start, void *data, device_iter_t fn)`.
///
/// # Safety
///
/// The driver and start device must be valid, and `fn_` a valid callback.
#[export]
pub unsafe extern "C" fn driver_for_each_device(
    drv: *mut bindings::device_driver,
    start: *mut bindings::device,
    data: *mut c_void,
    fn_: bindings::device_iter_t,
) -> c_int {
    if drv.is_null() {
        return -EINVAL;
    }
    let mut i: bindings::klist_iter = unsafe { core::mem::zeroed() };
    // SAFETY: drv and start are valid; null start node is passed when start is null.
    unsafe {
        let start_node = if start.is_null() {
            ptr::null_mut()
        } else {
            ptr::addr_of_mut!((*(*start).p).knode_driver)
        };
        bindings::klist_iter_init_node(
            ptr::addr_of_mut!((*(*drv).p).klist_devices),
            &mut i,
            start_node,
        );
    }
    let mut error: c_int = 0;
    loop {
        if error != 0 {
            break;
        }
        let dev = unsafe { next_device(&mut i) };
        if dev.is_null() {
            break;
        }
        if let Some(f) = fn_ {
            // SAFETY: callback is supplied by the caller for each device.
            error = unsafe { f(dev, data) };
        } else {
            break;
        }
    }
    // SAFETY: `i` was initialised above.
    unsafe { bindings::klist_iter_exit(&mut i) };
    error
}

/// Upstream `struct device *driver_find_device(const struct device_driver *drv, struct device *start, const void *data, device_match_t match)`.
///
/// # Safety
///
/// The driver and start device must be valid, and `match_` a valid callback.
#[export]
pub unsafe extern "C" fn driver_find_device(
    drv: *const bindings::device_driver,
    start: *mut bindings::device,
    data: *const c_void,
    match_: bindings::device_match_t,
) -> *mut bindings::device {
    if drv.is_null() || unsafe { (*drv).p.is_null() } {
        return ptr::null_mut();
    }
    let mut i: bindings::klist_iter = unsafe { core::mem::zeroed() };
    // SAFETY: drv is valid; start node is NULL when start is NULL.
    unsafe {
        let start_node = if start.is_null() {
            ptr::null_mut()
        } else {
            ptr::addr_of_mut!((*(*start).p).knode_driver)
        };
        bindings::klist_iter_init_node(
            ptr::addr_of_mut!((*(*drv).p).klist_devices),
            &mut i,
            start_node,
        );
    }
    let mut dev: *mut bindings::device;
    loop {
        dev = unsafe { next_device(&mut i) };
        if dev.is_null() {
            break;
        }
        if let Some(m) = match_ {
            // SAFETY: callback is supplied by the caller for each device.
            if unsafe { m(dev, data) } != 0 {
                // SAFETY: `dev` is a valid device; take a reference before returning.
                unsafe { bindings::get_device(dev) };
                break;
            }
        } else {
            break;
        }
    }
    // SAFETY: `i` was initialised above.
    unsafe { bindings::klist_iter_exit(&mut i) };
    dev
}

/// Upstream `int driver_create_file(const struct device_driver *drv, const struct driver_attribute *attr)`.
///
/// # Safety
///
/// The pointers must be valid when non-null; sysfs is compiled out.
#[export]
pub unsafe extern "C" fn driver_create_file(
    drv: *const bindings::device_driver,
    _attr: *const bindings::driver_attribute,
) -> c_int {
    if !drv.is_null() {
        0
    } else {
        -EINVAL
    }
}

/// Upstream `void driver_remove_file(const struct device_driver *drv, const struct driver_attribute *attr)`.
///
/// # Safety
///
/// The pointers must be valid when non-null; sysfs is compiled out.
#[export]
pub unsafe extern "C" fn driver_remove_file(
    _drv: *const bindings::device_driver,
    _attr: *const bindings::driver_attribute,
) {
}

/// Upstream `int driver_add_groups(const struct device_driver *drv, const struct attribute_group *const *groups)`.
///
/// # Safety
///
/// The pointers must be valid when non-null; sysfs is compiled out.
#[export]
pub unsafe extern "C" fn driver_add_groups(
    _drv: *const bindings::device_driver,
    _groups: *const *const bindings::attribute_group,
) -> c_int {
    0
}

/// Upstream `void driver_remove_groups(const struct device_driver *drv, const struct attribute_group *const *groups)`.
///
/// # Safety
///
/// The pointers must be valid when non-null; sysfs is compiled out.
#[export]
pub unsafe extern "C" fn driver_remove_groups(
    _drv: *const bindings::device_driver,
    _groups: *const *const bindings::attribute_group,
) {
}

/// Upstream `int driver_register(struct device_driver *drv)`.
///
/// # Safety
///
/// `drv` must be a valid, initially unregistered device driver.
#[export]
pub unsafe extern "C" fn driver_register(drv: *mut bindings::device_driver) -> c_int {
    // SAFETY: caller supplies a valid driver whose bus pointer is valid.
    unsafe {
        if !bindings::bus_is_registered((*drv).bus) {
            bindings::_printk(
                b"\x013Driver '%s' was unable to register with bus_type '%s' because the bus was not initialized.\n\0"
                    .as_ptr()
                    .cast::<kernel::ffi::c_char>(),
                (*drv).name,
                (*(*drv).bus).name,
            );
            return -EINVAL;
        }

        let bus = (*drv).bus;
        if ((*bus).probe.is_some() && (*drv).probe.is_some())
            || ((*bus).remove.is_some() && (*drv).remove.is_some())
            || ((*bus).shutdown.is_some() && (*drv).shutdown.is_some())
        {
            bindings::_printk(
                b"\x014Driver '%s' needs updating - please use bus_type methods\n\0"
                    .as_ptr()
                    .cast::<kernel::ffi::c_char>(),
                (*drv).name,
            );
        }

        let other = bindings::driver_find((*drv).name, (*drv).bus);
        if !other.is_null() {
            bindings::_printk(
                b"\x013Error: Driver '%s' is already registered, aborting...\n\0"
                    .as_ptr()
                    .cast::<kernel::ffi::c_char>(),
                (*drv).name,
            );
            return -EBUSY;
        }

        let ret = bindings::bus_add_driver(drv);
        if ret != 0 {
            return ret;
        }
        bindings::kobject_uevent(ptr::addr_of_mut!((*(*drv).p).kobj), bindings::kobject_action_KOBJ_ADD);
        bindings::deferred_probe_extend_timeout();
        0
    }
}

/// Upstream `void driver_unregister(struct device_driver *drv)`.
///
/// # Safety
///
/// `drv` must be a valid registered driver.
#[export]
pub unsafe extern "C" fn driver_unregister(drv: *mut bindings::device_driver) {
    if drv.is_null() || unsafe { (*drv).p.is_null() } {
        return;
    }
    // SAFETY: `drv` is valid and registered.
    unsafe {
        bindings::bus_remove_driver(drv);
    }
}

kernel::export_c_symbol_gpl!(driver_for_each_device);
kernel::export_c_symbol_gpl!(driver_find_device);
kernel::export_c_symbol_gpl!(driver_create_file);
kernel::export_c_symbol_gpl!(driver_remove_file);
kernel::export_c_symbol_gpl!(driver_register);
kernel::export_c_symbol_gpl!(driver_unregister);
