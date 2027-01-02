// SPDX-License-Identifier: GPL-2.0

//! Genuine source-level Rust port of Linux 7.3.7 `drivers/base/container.c`.

use core::ffi::c_int;
use core::ptr;
use kernel::bindings;
use kernel::prelude::*;

/// Interior-sync wrapper for the immutable bus type static.
#[repr(transparent)]
pub struct BusTypeSync(bindings::bus_type);
unsafe impl Sync for BusTypeSync {}

static CONTAINER_BUS_NAME: [u8; 10] = *b"container\0";

unsafe extern "C" fn trivial_online(_dev: *mut bindings::device) -> c_int {
    0
}

unsafe extern "C" fn container_offline(dev: *mut bindings::device) -> c_int {
    // `container_dev.dev` is the first member, so the upstream
    // `to_container_dev()` container_of reduces to a pointer cast.
    let cdev = dev.cast::<bindings::container_dev>();
    // SAFETY: caller passes a valid `struct device` embedded in `container_dev`.
    let offline = unsafe { (*cdev).offline };
    match offline {
        // SAFETY: the callback is the upstream `offline` hook for this device.
        Some(f) => unsafe { f(cdev) },
        None => 0,
    }
}

/// Upstream `const struct bus_type container_subsys`.
#[no_mangle]
#[allow(non_upper_case_globals)]
pub static container_subsys: BusTypeSync = {
    // SAFETY: an all-zero bus_type is the upstream designated-initializer base.
    let mut bus: bindings::bus_type = unsafe { core::mem::zeroed() };
    bus.name = CONTAINER_BUS_NAME.as_ptr().cast::<kernel::ffi::c_char>();
    bus.dev_name = CONTAINER_BUS_NAME.as_ptr().cast::<kernel::ffi::c_char>();
    bus.online = Some(trivial_online);
    bus.offline = Some(container_offline);
    BusTypeSync(bus)
};

/// Upstream `void __init container_dev_init(void)`.
///
/// # Safety
///
/// Called once during early driver-model initialisation.
#[export]
pub unsafe extern "C" fn container_dev_init() {
    // SAFETY: `container_subsys` is a valid static bus type; parent groups are NULL.
    let ret = unsafe { bindings::subsys_system_register(&container_subsys.0, ptr::null_mut()) };
    if ret != 0 {
        // SAFETY: format string and `__func__` name are valid static C strings.
        unsafe {
            bindings::_printk(
                c"\x013%s() failed: %d\n".as_ptr().cast::<kernel::ffi::c_char>(),
                c"container_dev_init".as_ptr().cast::<kernel::ffi::c_char>(),
                ret,
            );
        }
    }
}
