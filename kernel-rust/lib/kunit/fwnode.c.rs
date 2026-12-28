// SPDX-License-Identifier: GPL-2.0
//! lib/kunit/fwnode.c — KUnit-managed firmware/software nodes — exact Rust port.
//!
//! Batch E (lib/kunit). CONFIG_KUNIT=y. Object-verified immediates: kernel
//! error pointers compare unsigned above 0xfffffffffffff000 and -ENOENT is
//! 0xfffffffffffffffe after sign extension. WARN_ON in this configuration has
//! no extern machinery; its condition remains as control flow. The pristine
//! object has no .rodata, .data, .bss payload, or .modinfo.

use kernel::bindings;
use kernel::ffi::{c_int, c_void};

const MAX_ERRNO_RANGE_START: usize = 0xfffffffffffff000;
const ENOENT: c_int = 2;

#[inline(always)]
fn is_err(ptr: *const c_void) -> bool {
    ptr as usize > MAX_ERRNO_RANGE_START
}

#[inline(always)]
fn err_ptr<T>(err: c_int) -> *mut T {
    (err as isize as usize) as *mut T
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn fwnode_remove_software_node_wrapper(in_: *mut c_void) {
    // SAFETY: KUnit passes the fwnode handle registered as this action's
    // context, satisfying the wrapped upstream function contract.
    unsafe { bindings::fwnode_remove_software_node(in_ as *mut bindings::fwnode_handle) }
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn software_node_unregister_wrapper(in_: *mut c_void) {
    // SAFETY: KUnit passes the software node registered as this action's
    // context, satisfying the wrapped upstream function contract.
    unsafe { bindings::software_node_unregister(in_ as *const bindings::software_node) }
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn software_node_unregister_node_group_wrapper(in_: *mut c_void) {
    // SAFETY: KUnit passes the software-node group registered as this action's
    // context, satisfying the wrapped upstream function contract.
    unsafe {
        bindings::software_node_unregister_node_group(
            in_ as *const *const bindings::software_node,
        )
    }
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn device_remove_software_node_wrapper(in_: *mut c_void) {
    // SAFETY: KUnit passes the device registered as this action's context,
    // satisfying the wrapped upstream function contract.
    unsafe { bindings::device_remove_software_node(in_ as *mut bindings::device) }
}

/// Create a KUnit-managed software node and return its firmware node handle.
///
/// # Safety
///
/// All pointers must satisfy the upstream firmware-node and KUnit action
/// contracts; `test` must be a live KUnit test object.
#[no_mangle]
pub unsafe extern "C" fn kunit_fwnode_create_software_node(
    test: *mut bindings::kunit,
    properties: *const bindings::property_entry,
    parent: *const bindings::fwnode_handle,
) -> *mut bindings::fwnode_handle {
    // SAFETY: Forwarded upstream API contract. Error-pointer propagation and
    // action registration exactly mirror the C implementation.
    unsafe {
        let fwnode = bindings::fwnode_create_software_node(properties, parent);
        if is_err(fwnode as *const c_void) {
            return fwnode;
        }

        let ret = bindings::kunit_add_action_or_reset(
            test,
            Some(fwnode_remove_software_node_wrapper),
            fwnode as *mut c_void,
        );
        if ret != 0 {
            return err_ptr(ret);
        }

        fwnode
    }
}

/// Register a KUnit-managed software node.
///
/// # Safety
///
/// `test` and `swnode` must satisfy the upstream C API contract.
#[no_mangle]
pub unsafe extern "C" fn kunit_software_node_register(
    test: *mut bindings::kunit,
    swnode: *const bindings::software_node,
) -> *mut bindings::fwnode_handle {
    // SAFETY: Forwarded upstream API contract. `swnode` remains live for the
    // registration/action operations exactly as required by the C API.
    unsafe {
        let ret = bindings::software_node_register(swnode);
        if ret != 0 {
            return err_ptr(ret);
        }

        let fwnode = bindings::software_node_fwnode(swnode);
        if fwnode.is_null() {
            return err_ptr(-ENOENT);
        }

        let ret = bindings::kunit_add_action_or_reset(
            test,
            Some(software_node_unregister_wrapper),
            swnode as *mut c_void,
        );
        if ret != 0 {
            return err_ptr(ret);
        }

        fwnode
    }
}

/// Register a KUnit-managed software-node group.
///
/// # Safety
///
/// `test` and `nodes` must satisfy the upstream C API contract.
#[no_mangle]
pub unsafe extern "C" fn kunit_software_node_register_node_group(
    test: *mut bindings::kunit,
    nodes: *const *const bindings::software_node,
) -> c_int {
    // SAFETY: Forwarded upstream API contract; the node-group pointer is valid
    // for registration and remains owned by the caller as in C.
    unsafe {
        let ret = bindings::software_node_register_node_group(nodes);
        if ret != 0 {
            return ret;
        }

        bindings::kunit_add_action_or_reset(
            test,
            Some(software_node_unregister_node_group_wrapper),
            nodes as *mut c_void,
        )
    }
}

/// Assign a KUnit-managed software node to a device.
///
/// # Safety
///
/// `test`, `dev`, and `node` must satisfy the upstream C API contract.
#[no_mangle]
pub unsafe extern "C" fn kunit_device_add_software_node(
    test: *mut bindings::kunit,
    dev: *mut bindings::device,
    node: *const bindings::software_node,
) -> c_int {
    // SAFETY: Forwarded upstream API contract; the device remains live for
    // registration and for the eventual deferred removal action.
    unsafe {
        let ret = bindings::device_add_software_node(dev, node);
        if ret != 0 {
            return ret;
        }

        bindings::kunit_add_action_or_reset(
            test,
            Some(device_remove_software_node_wrapper),
            dev as *mut c_void,
        )
    }
}

// Ordered pristine export emission. All four exports are GPL-only; the
// addressable entries are in reverse export order exactly as GCC emits them.
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_kunit_fwnode_create_software_node:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad kunit_fwnode_create_software_node",
    "__export_symbol_kunit_software_node_register:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad kunit_software_node_register",
    "__export_symbol_kunit_software_node_register_node_group:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad kunit_software_node_register_node_group",
    "__export_symbol_kunit_device_add_software_node:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad kunit_device_add_software_node",
    ".section \".discard.addressable\", \"aw\"",
    ".balign 8",
    "__UNIQUE_ID_addressable_kunit_device_add_software_node_221:",
    ".quad kunit_device_add_software_node",
    "__UNIQUE_ID_addressable_kunit_software_node_register_node_group_220:",
    ".quad kunit_software_node_register_node_group",
    "__UNIQUE_ID_addressable_kunit_software_node_register_219:",
    ".quad kunit_software_node_register",
    "__UNIQUE_ID_addressable_kunit_fwnode_create_software_node_218:",
    ".quad kunit_fwnode_create_software_node",
    ".previous",
);
