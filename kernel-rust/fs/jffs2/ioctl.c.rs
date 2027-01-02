// SPDX-License-Identifier: GPL-2.0
//! Source-level Rust implementation of fs/jffs2/ioctl.c.

#![allow(missing_docs)]

use kernel::ffi::{c_long, c_uint, c_ulong, c_void};

/// Corresponds to the C `jffs2_ioctl` file operation.
#[no_mangle]
pub unsafe extern "C" fn jffs2_ioctl(
    _filp: *mut c_void,
    _cmd: c_uint,
    _arg: c_ulong,
) -> c_long {
    -25
}
