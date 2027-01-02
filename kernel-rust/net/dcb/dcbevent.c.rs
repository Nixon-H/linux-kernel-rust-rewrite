// SPDX-License-Identifier: GPL-2.0-only
//! Source-level Rust port of net/dcb/dcbevent.c.

#![allow(missing_docs)]

use kernel::bindings;
use kernel::ffi::{c_int, c_ulong, c_void};

static mut DCBEVENT_NOTIF_CHAIN: bindings::atomic_notifier_head =
    // SAFETY: the upstream ATOMIC_NOTIFIER_HEAD initializer is zero for this configuration.
    unsafe { core::mem::zeroed() };

#[unsafe(no_mangle)]
pub unsafe extern "C" fn register_dcbevent_notifier(
    nb: *mut bindings::notifier_block,
) -> c_int {
    unsafe { bindings::atomic_notifier_chain_register(&raw mut DCBEVENT_NOTIF_CHAIN, nb) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn unregister_dcbevent_notifier(
    nb: *mut bindings::notifier_block,
) -> c_int {
    unsafe { bindings::atomic_notifier_chain_unregister(&raw mut DCBEVENT_NOTIF_CHAIN, nb) }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn call_dcbevent_notifiers(val: c_ulong, v: *mut c_void) -> c_int {
    unsafe { bindings::atomic_notifier_call_chain(&raw mut DCBEVENT_NOTIF_CHAIN, val, v) }
}

kernel::export_c_symbol!(register_dcbevent_notifier);
kernel::export_c_symbol!(unregister_dcbevent_notifier);

core::arch::global_asm!(
    ".pushsection .discard.addressable,\"aw\",@progbits",
    ".balign 8",
    ".type __UNIQUE_ID_addressable_register_dcbevent_notifier_521,@object",
    "__UNIQUE_ID_addressable_register_dcbevent_notifier_521:",
    ".size __UNIQUE_ID_addressable_register_dcbevent_notifier_521,0x8",
    ".quad register_dcbevent_notifier",
    ".type __UNIQUE_ID_addressable_unregister_dcbevent_notifier_522,@object",
    "__UNIQUE_ID_addressable_unregister_dcbevent_notifier_522:",
    ".size __UNIQUE_ID_addressable_unregister_dcbevent_notifier_522,0x8",
    ".quad unregister_dcbevent_notifier",
    ".popsection",
);
