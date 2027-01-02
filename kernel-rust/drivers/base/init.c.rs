// SPDX-License-Identifier: GPL-2.0

//! Genuine source-level Rust port of Linux 7.3.7 `drivers/base/init.c`.
//!
//! Calls the driver-model initialisation helpers in the same order as upstream. Functions that
//! upstream declares as configuration-dependent inline stubs are omitted when their configuration
//! is disabled, matching the active object layout for the migration configuration.

use core::ffi::{c_int, c_void};
use kernel::prelude::*;

extern "C" {
    static noop_backing_dev_info: u8;
    fn bdi_init(bdi: *mut c_void);
    fn devices_init() -> c_int;
    fn buses_init() -> c_int;
    fn classes_init() -> c_int;
    fn firmware_init() -> c_int;
    fn faux_bus_init() -> c_int;
    fn software_node_init();
    fn platform_bus_init() -> c_int;
    fn cpu_dev_init();
    fn container_dev_init();
}

/// Initialise the driver model.
///
/// # Safety
///
/// Called once during early kernel initialisation; not safe to call concurrently with itself or
/// after driver-model subsystems are already initialised.
#[export]
pub unsafe extern "C" fn driver_init() {
    unsafe {
        bdi_init(&noop_backing_dev_info as *const u8 as *mut c_void);
        let _ = devices_init();
        let _ = buses_init();
        let _ = classes_init();
        let _ = firmware_init();
        let _ = faux_bus_init();
        software_node_init();
        let _ = platform_bus_init();
        cpu_dev_init();
        container_dev_init();
    }
}
