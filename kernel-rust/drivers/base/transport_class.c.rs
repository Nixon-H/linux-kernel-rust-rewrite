// SPDX-License-Identifier: GPL-2.0

//! Genuine source-level Rust port of Linux 7.3.7 `drivers/base/transport_class.c`.
//!
//! The migration configuration has `CONFIG_SYSFS` unset, so the sysfs group
//! creation/removal helpers are the upstream no-op stubs.

use core::ffi::c_int;
use core::ptr;
use kernel::bindings;
use kernel::prelude::*;

const ATTRIBUTE_CONTAINER_NO_CLASSDEVS: usize = 0x01;

#[inline(always)]
unsafe fn class_to_transport_class(class: *mut bindings::class) -> *mut bindings::transport_class {
    class.cast::<bindings::transport_class>()
}

#[inline(always)]
unsafe fn attribute_container_to_transport_container(
    ac: *mut bindings::attribute_container,
) -> *mut bindings::transport_container {
    ac.cast::<bindings::transport_container>()
}

/// Upstream `int transport_class_register(struct transport_class *tclass)`.
///
/// # Safety
///
/// `tclass` must be a valid transport class.
#[export]
pub unsafe extern "C" fn transport_class_register(
    tclass: *mut bindings::transport_class,
) -> c_int {
    // SAFETY: caller supplies a valid transport class.
    unsafe { bindings::class_register(ptr::addr_of_mut!((*tclass).class)) }
}

/// Upstream `void transport_class_unregister(struct transport_class *tclass)`.
///
/// # Safety
///
/// `tclass` must be a registered transport class.
#[export]
pub unsafe extern "C" fn transport_class_unregister(tclass: *mut bindings::transport_class) {
    // SAFETY: caller supplies a registered transport class.
    unsafe { bindings::class_unregister(ptr::addr_of_mut!((*tclass).class)) }
}

unsafe extern "C" fn anon_transport_dummy_function(
    _tc: *mut bindings::transport_container,
    _dev: *mut bindings::device,
    _cdev: *mut bindings::device,
) -> c_int {
    0
}

/// Upstream `void anon_transport_class_register(struct anon_transport_class *atc)`.
///
/// # Safety
///
/// `atc` must be a valid anonymous transport class.
#[export]
pub unsafe extern "C" fn anon_transport_class_register(atc: *mut bindings::anon_transport_class) {
    // SAFETY: caller supplies a valid anon transport class.
    unsafe {
        (*atc).container.class = ptr::addr_of_mut!((*atc).tclass.class);
        (*atc).container.flags |= ATTRIBUTE_CONTAINER_NO_CLASSDEVS;
        bindings::attribute_container_register(ptr::addr_of_mut!((*atc).container));
        (*atc).tclass.setup = Some(anon_transport_dummy_function);
        (*atc).tclass.remove = Some(anon_transport_dummy_function);
    }
}

/// Upstream `void anon_transport_class_unregister(struct anon_transport_class *atc)`.
///
/// # Safety
///
/// `atc` must be a registered anonymous transport class.
#[export]
pub unsafe extern "C" fn anon_transport_class_unregister(atc: *mut bindings::anon_transport_class) {
    // SAFETY: caller supplies a registered anon transport class.
    unsafe {
        if bindings::attribute_container_unregister(ptr::addr_of_mut!((*atc).container)) != 0 {
            core::arch::asm!("ud2", options(noreturn));
        }
    }
}

unsafe extern "C" fn transport_setup_classdev(
    cont: *mut bindings::attribute_container,
    dev: *mut bindings::device,
    classdev: *mut bindings::device,
) -> c_int {
    // SAFETY: attribute_container callbacks receive valid containers.
    unsafe {
        let tclass = class_to_transport_class((*cont).class);
        let tcont = attribute_container_to_transport_container(cont);
        if let Some(setup) = (*tclass).setup {
            setup(tcont, dev, classdev);
        }
    }
    0
}

/// Upstream `void transport_setup_device(struct device *dev)`.
///
/// # Safety
///
/// `dev` must be a valid device.
#[export]
pub unsafe extern "C" fn transport_setup_device(dev: *mut bindings::device) {
    // SAFETY: callback and device are valid.
    unsafe { bindings::attribute_container_add_device(dev, Some(transport_setup_classdev)) }
}

unsafe extern "C" fn transport_add_class_device(
    cont: *mut bindings::attribute_container,
    dev: *mut bindings::device,
    classdev: *mut bindings::device,
) -> c_int {
    // SAFETY: attribute_container callbacks receive valid containers.
    unsafe {
        let tclass = class_to_transport_class((*cont).class);
        let tcont = attribute_container_to_transport_container(cont);
        let error = bindings::attribute_container_add_class_device(classdev);
        if error != 0 {
            if let Some(remove) = (*tclass).remove {
                remove(tcont, dev, classdev);
            }
        }
        error
    }
}

/// Upstream `int transport_add_device(struct device *dev)`.
///
/// # Safety
///
/// `dev` must be a valid device.
#[export]
pub unsafe extern "C" fn transport_add_device(dev: *mut bindings::device) -> c_int {
    // SAFETY: callbacks and device are valid.
    unsafe {
        bindings::attribute_container_device_trigger_safe(
            dev,
            Some(transport_add_class_device),
            Some(transport_remove_classdev),
        )
    }
}

unsafe extern "C" fn transport_configure(
    cont: *mut bindings::attribute_container,
    dev: *mut bindings::device,
    cdev: *mut bindings::device,
) -> c_int {
    // SAFETY: attribute_container callbacks receive valid containers.
    unsafe {
        let tclass = class_to_transport_class((*cont).class);
        let tcont = attribute_container_to_transport_container(cont);
        if let Some(configure) = (*tclass).configure {
            configure(tcont, dev, cdev);
        }
    }
    0
}

/// Upstream `void transport_configure_device(struct device *dev)`.
///
/// # Safety
///
/// `dev` must be a valid device.
#[export]
pub unsafe extern "C" fn transport_configure_device(dev: *mut bindings::device) {
    // SAFETY: callback and device are valid.
    unsafe { bindings::attribute_container_device_trigger(dev, Some(transport_configure)) }
}

unsafe extern "C" fn transport_remove_classdev(
    cont: *mut bindings::attribute_container,
    dev: *mut bindings::device,
    classdev: *mut bindings::device,
) -> c_int {
    // SAFETY: attribute_container callbacks receive valid containers.
    unsafe {
        let tcont = attribute_container_to_transport_container(cont);
        let tclass = class_to_transport_class((*cont).class);
        if let Some(remove) = (*tclass).remove {
            remove(tcont, dev, classdev);
        }
        let dummy: unsafe extern "C" fn(
            *mut bindings::transport_container,
            *mut bindings::device,
            *mut bindings::device,
        ) -> c_int = anon_transport_dummy_function;
        if (*tclass).remove.map(|f| f as usize) != Some(dummy as usize) {
            bindings::attribute_container_class_device_del(classdev);
        }
    }
    0
}

/// Upstream `void transport_remove_device(struct device *dev)`.
///
/// # Safety
///
/// `dev` must be a valid device.
#[export]
pub unsafe extern "C" fn transport_remove_device(dev: *mut bindings::device) {
    // SAFETY: callback and device are valid.
    unsafe { bindings::attribute_container_device_trigger(dev, Some(transport_remove_classdev)) }
}

unsafe extern "C" fn transport_destroy_classdev(
    cont: *mut bindings::attribute_container,
    _dev: *mut bindings::device,
    classdev: *mut bindings::device,
) {
    // SAFETY: attribute_container callbacks receive valid containers.
    unsafe {
        let tclass = class_to_transport_class((*cont).class);
        let dummy: unsafe extern "C" fn(
            *mut bindings::transport_container,
            *mut bindings::device,
            *mut bindings::device,
        ) -> c_int = anon_transport_dummy_function;
        if (*tclass).remove.map(|f| f as usize) != Some(dummy as usize) {
            bindings::put_device(classdev);
        }
    }
}

/// Upstream `void transport_destroy_device(struct device *dev)`.
///
/// # Safety
///
/// `dev` must be a valid device.
#[export]
pub unsafe extern "C" fn transport_destroy_device(dev: *mut bindings::device) {
    // SAFETY: callback and device are valid.
    unsafe { bindings::attribute_container_remove_device(dev, Some(transport_destroy_classdev)) }
}

kernel::export_c_symbol_gpl!(transport_class_register);
kernel::export_c_symbol_gpl!(transport_class_unregister);
kernel::export_c_symbol_gpl!(anon_transport_class_register);
kernel::export_c_symbol_gpl!(anon_transport_class_unregister);
kernel::export_c_symbol_gpl!(transport_setup_device);
kernel::export_c_symbol_gpl!(transport_add_device);
kernel::export_c_symbol_gpl!(transport_configure_device);
kernel::export_c_symbol_gpl!(transport_remove_device);
kernel::export_c_symbol_gpl!(transport_destroy_device);
