// SPDX-License-Identifier: GPL-2.0-or-later

//! Genuine source-level Rust port of Linux 7.3.7 `net/core/netevent.c`.

use core::ffi::{c_int, c_void};
use core::ptr;
use kernel::bindings;
use kernel::prelude::*;

static mut NETEENT_NOTIF_CHAIN: bindings::atomic_notifier_head =
    // SAFETY: an all-zero atomic notifier head is the upstream ATOMIC_NOTIFIER_HEAD initializer
    // under the active non-lockdep configuration.
    unsafe { core::mem::zeroed() };

/// Register a netevent notifier block.
///
/// # Safety
///
/// `nb` must be a valid notifier block that remains alive until unregistered.
#[export]
pub unsafe extern "C" fn register_netevent_notifier(nb: *mut bindings::notifier_block) -> c_int {
    // SAFETY: chain is a valid static notifier head; caller provides a valid notifier block.
    unsafe { bindings::atomic_notifier_chain_register(ptr::addr_of_mut!(NETEENT_NOTIF_CHAIN), nb) }
}

/// Unregister a netevent notifier block.
///
/// # Safety
///
/// `nb` must have been registered on the netevent chain.
#[export]
pub unsafe extern "C" fn unregister_netevent_notifier(nb: *mut bindings::notifier_block) -> c_int {
    // SAFETY: chain is a valid static notifier head; caller provides the registered block.
    unsafe {
        bindings::atomic_notifier_chain_unregister(ptr::addr_of_mut!(NETEENT_NOTIF_CHAIN), nb)
    }
}

/// Call all netevent notifier blocks.
///
/// # Safety
///
/// `val` and `v` are forwarded unchanged to notifier callbacks per the upstream contract.
#[export]
pub unsafe extern "C" fn call_netevent_notifiers(val: usize, v: *mut c_void) -> c_int {
    // SAFETY: chain is a valid static notifier head and arguments follow the notifier ABI.
    unsafe {
        bindings::atomic_notifier_call_chain(ptr::addr_of_mut!(NETEENT_NOTIF_CHAIN), val, v)
    }
}

kernel::export_c_symbol_gpl!(register_netevent_notifier);
kernel::export_c_symbol_gpl!(unregister_netevent_notifier);
kernel::export_c_symbol_gpl!(call_netevent_notifiers);
