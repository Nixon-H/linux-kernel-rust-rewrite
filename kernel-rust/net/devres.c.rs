// SPDX-License-Identifier: GPL-2.0-or-later

//! Genuine source-level Rust port of Linux 7.3.7 `net/devres.c`.

use core::ffi::{c_int, c_uint, c_void};
use kernel::bindings;
use kernel::ffi::c_char;
use kernel::prelude::*;

const EINVAL: c_int = 22;
const ENOMEM: c_int = 12;
const GFP_KERNEL: u32 = 0xcc0;
const NUMA_NO_NODE: c_int = -1;

#[repr(C)]
struct NetDeviceDevres {
    ndev: *mut bindings::net_device,
}

unsafe extern "C" fn devm_free_netdev(_dev: *mut bindings::device, this: *mut c_void) {
    let res = this.cast::<NetDeviceDevres>();
    // SAFETY: `this` is the devres object allocated for a managed netdev.
    unsafe {
        bindings::free_netdev((*res).ndev);
    }
}

/// Upstream `struct net_device *devm_alloc_etherdev_mqs(...)`.
///
/// # Safety
///
/// `dev` must be a valid device.
#[export]
pub unsafe extern "C" fn devm_alloc_etherdev_mqs(
    dev: *mut bindings::device,
    sizeof_priv: c_int,
    txqs: c_uint,
    rxqs: c_uint,
) -> *mut bindings::net_device {
    // SAFETY: devres allocation follows the upstream managed allocation path.
    unsafe {
        let dr = bindings::__devres_alloc_node(
            Some(devm_free_netdev),
            core::mem::size_of::<NetDeviceDevres>(),
            GFP_KERNEL,
            NUMA_NO_NODE,
            c"devm_free_netdev".as_ptr().cast::<c_char>(),
        )
        .cast::<NetDeviceDevres>();
        if dr.is_null() {
            return core::ptr::null_mut();
        }

        (*dr).ndev = bindings::alloc_etherdev_mqs(sizeof_priv, txqs, rxqs);
        if (*dr).ndev.is_null() {
            bindings::devres_free(dr.cast::<c_void>());
            return core::ptr::null_mut();
        }

        bindings::devres_add(dev, dr.cast::<c_void>());
        (*dr).ndev
    }
}

unsafe extern "C" fn devm_unregister_netdev(_dev: *mut bindings::device, this: *mut c_void) {
    let res = this.cast::<NetDeviceDevres>();
    // SAFETY: `this` is the devres object holding a registered netdev.
    unsafe {
        bindings::unregister_netdev((*res).ndev);
    }
}

unsafe extern "C" fn netdev_devres_match(
    _dev: *mut bindings::device,
    this: *mut c_void,
    match_data: *mut c_void,
) -> c_int {
    let res = this.cast::<NetDeviceDevres>();
    let ndev = match_data.cast::<bindings::net_device>();
    // SAFETY: both pointers were provided by the devres core.
    unsafe { ((*res).ndev == ndev) as c_int }
}

/// Upstream `int devm_register_netdev(struct device *dev, struct net_device *ndev)`.
///
/// # Safety
///
/// `dev` and `ndev` must be valid and managed by the same device.
#[export]
pub unsafe extern "C" fn devm_register_netdev(
    dev: *mut bindings::device,
    ndev: *mut bindings::net_device,
) -> c_int {
    // SAFETY: verifies the devres-managed netdev and registers it.
    unsafe {
        let found = bindings::devres_find(
            dev,
            Some(devm_free_netdev),
            Some(netdev_devres_match),
            ndev.cast::<c_void>(),
        );
        if found.is_null() {
            return -EINVAL;
        }

        let dr = bindings::__devres_alloc_node(
            Some(devm_unregister_netdev),
            core::mem::size_of::<NetDeviceDevres>(),
            GFP_KERNEL,
            NUMA_NO_NODE,
            c"devm_unregister_netdev".as_ptr().cast::<c_char>(),
        )
        .cast::<NetDeviceDevres>();
        if dr.is_null() {
            return -ENOMEM;
        }

        let ret = bindings::register_netdev(ndev);
        if ret != 0 {
            bindings::devres_free(dr.cast::<c_void>());
            return ret;
        }

        (*dr).ndev = ndev;
        bindings::devres_add((*ndev).dev.parent, dr.cast::<c_void>());
        0
    }
}

kernel::export_c_symbol!(devm_alloc_etherdev_mqs);
kernel::export_c_symbol!(devm_register_netdev);
