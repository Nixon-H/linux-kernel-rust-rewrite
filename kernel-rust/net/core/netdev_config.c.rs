// SPDX-License-Identifier: GPL-2.0-only

//! Genuine source-level Rust port of Linux 7.3.7 `net/core/netdev_config.c`.

use core::ffi::c_int;
use kernel::bindings;
use kernel::prelude::*;

type ValidateCb = unsafe extern "C" fn(
    dev: *mut bindings::net_device,
    qcfg: *mut bindings::netdev_queue_config,
    extack: *mut bindings::netlink_ext_ack,
) -> c_int;

unsafe extern "C" fn netdev_nop_validate_qcfg(
    _dev: *mut bindings::net_device,
    _qcfg: *mut bindings::netdev_queue_config,
    _extack: *mut bindings::netlink_ext_ack,
) -> c_int {
    0
}

unsafe fn __netdev_queue_config(
    dev: *mut bindings::net_device,
    rxq_idx: c_int,
    qcfg: *mut bindings::netdev_queue_config,
    extack: *mut bindings::netlink_ext_ack,
    validate: bool,
) -> c_int {
    // SAFETY: caller supplies a valid net_device and queue config pointer.
    unsafe {
        let ops = (*dev).queue_mgmt_ops;
        let mut validate_cb: ValidateCb = netdev_nop_validate_qcfg;
        if validate && !ops.is_null() {
            if let Some(cb) = (*ops).ndo_validate_qcfg {
                validate_cb = cb;
            }
        }

        core::ptr::write_bytes(qcfg as *mut u8, 0, core::mem::size_of::<bindings::netdev_queue_config>());

        if !ops.is_null() {
            if let Some(default_qcfg) = (*ops).ndo_default_qcfg {
                default_qcfg(dev, qcfg);
            }
        }
        let err = validate_cb(dev, qcfg, extack);
        if err != 0 {
            return err;
        }

        let rxq = (*dev)._rx.add(rxq_idx as usize);
        if (*rxq).mp_params.rx_page_size != 0 {
            (*qcfg).rx_page_size = (*rxq).mp_params.rx_page_size;
        }
        let err = validate_cb(dev, qcfg, extack);
        if err != 0 {
            return err;
        }
        0
    }
}

/// Upstream `void netdev_queue_config(struct net_device *dev, int rxq_idx, struct netdev_queue_config *qcfg)`.
///
/// # Safety
///
/// `dev` and `qcfg` must be valid.
#[export]
pub unsafe extern "C" fn netdev_queue_config(
    dev: *mut bindings::net_device,
    rxq_idx: c_int,
    qcfg: *mut bindings::netdev_queue_config,
) {
    // SAFETY: forwards to the common helper with validation disabled.
    unsafe {
        let _ = __netdev_queue_config(dev, rxq_idx, qcfg, core::ptr::null_mut(), false);
    }
}

/// Upstream `int netdev_queue_config_validate(...)`.
///
/// # Safety
///
/// `dev` and `qcfg` must be valid; `extack` may be NULL.
#[no_mangle]
pub unsafe extern "C" fn netdev_queue_config_validate(
    dev: *mut bindings::net_device,
    rxq_idx: c_int,
    qcfg: *mut bindings::netdev_queue_config,
    extack: *mut bindings::netlink_ext_ack,
) -> c_int {
    // SAFETY: forwards to the common helper with validation enabled.
    unsafe { __netdev_queue_config(dev, rxq_idx, qcfg, extack, true) }
}

kernel::export_c_symbol!(netdev_queue_config);
