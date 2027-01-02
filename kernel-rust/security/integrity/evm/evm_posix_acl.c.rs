// SPDX-License-Identifier: GPL-2.0-only
//! Source-level Rust implementation of security/integrity/evm/evm_posix_acl.c.

#![allow(missing_docs)]
#![allow(improper_ctypes)]
#![allow(unsafe_op_in_unsafe_fn)]

use kernel::bindings;
use kernel::ffi::{c_char, c_int};

const ACL_ACCESS: &[u8] = b"system.posix_acl_access\0";
const ACL_DEFAULT: &[u8] = b"system.posix_acl_default\0";

#[no_mangle]
pub unsafe extern "C" fn posix_xattr_acl(xattr: *const c_char) -> c_int {
    let xattr_len = bindings::strlen(xattr);
    let access = ACL_ACCESS.as_ptr() as *const c_char;
    if bindings::strlen(access) == xattr_len
        && bindings::strncmp(access, xattr, xattr_len as _) == 0
    {
        return 1;
    }
    let default = ACL_DEFAULT.as_ptr() as *const c_char;
    if bindings::strlen(default) == xattr_len
        && bindings::strncmp(default, xattr, xattr_len as _) == 0
    {
        return 1;
    }
    0
}
