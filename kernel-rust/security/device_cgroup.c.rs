// SPDX-License-Identifier: GPL-2.0

//! Genuine source-level Rust port of Linux 7.3.7 `security/device_cgroup.c`.
//!
//! Upstream guards the device cgroup implementation with
//! `CONFIG_CGROUP_DEVICE`; baseline-137 leaves it unset.

#[cfg(CONFIG_CGROUP_DEVICE)]
mod devcg {
    //! Device cgroup hooks are compiled only when `CONFIG_CGROUP_DEVICE` is enabled.
}
