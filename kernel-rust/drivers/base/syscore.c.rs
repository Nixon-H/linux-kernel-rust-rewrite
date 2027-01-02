// SPDX-License-Identifier: GPL-2.0

//! Genuine source-level Rust port of Linux 7.3.7 `drivers/base/syscore.c`.
//!
//! The migration configuration has `CONFIG_PM_SLEEP` unset, so only the
//! registration list management and `syscore_shutdown()` are compiled.

use core::ffi::c_void;
use core::ptr;
use kernel::bindings;
use kernel::prelude::*;


core::arch::global_asm!(
    ".section .data,\"aw\"",
    ".balign 8",
    ".type syscore_list,@object",
    ".size syscore_list,16",
    "syscore_list:",
    ".quad syscore_list, syscore_list",
    ".previous",
);

extern "C" {
    static mut syscore_list: bindings::list_head;
}

/// Interior-sync wrapper for the static mutex.
struct MutexSync(bindings::mutex);
unsafe impl Sync for MutexSync {}

static mut SYSCORE_LOCK: MutexSync = MutexSync(unsafe { core::mem::zeroed() });

#[inline(always)]
unsafe fn list_add_tail(new: *mut bindings::list_head, head: *mut bindings::list_head) {
    // SAFETY: both nodes are valid list heads supplied by the caller/static storage.
    unsafe {
        let prev = (*head).prev;
        (*new).next = head;
        (*new).prev = prev;
        (*prev).next = new;
        (*head).prev = new;
    }
}

#[inline(always)]
unsafe fn list_del(entry: *mut bindings::list_head) {
    // SAFETY: `entry` is a linked list node.
    unsafe {
        let next = (*entry).next;
        let prev = (*entry).prev;
        (*next).prev = prev;
        (*prev).next = next;
        (*entry).next = 0xDEAD_0000_0000_0100usize as *mut bindings::list_head;
        (*entry).prev = 0xDEAD_0000_0000_0122usize as *mut bindings::list_head;
    }
}

/// Upstream `void register_syscore(struct syscore *syscore)`.
///
/// # Safety
///
/// `syscore` must be a valid, not-yet-registered syscore operations node.
#[export]
pub unsafe extern "C" fn register_syscore(syscore: *mut bindings::syscore) {
    // SAFETY: static mutex and list head are valid kernel synchronization state.
    unsafe {
        bindings::mutex_lock(ptr::addr_of_mut!(SYSCORE_LOCK.0));
        list_add_tail(ptr::addr_of_mut!((*syscore).node), ptr::addr_of_mut!(syscore_list));
        bindings::mutex_unlock(ptr::addr_of_mut!(SYSCORE_LOCK.0));
    }
}

/// Upstream `void unregister_syscore(struct syscore *syscore)`.
///
/// # Safety
///
/// `syscore` must currently be registered on the syscore list.
#[export]
pub unsafe extern "C" fn unregister_syscore(syscore: *mut bindings::syscore) {
    // SAFETY: static mutex is valid; caller guarantees node is registered.
    unsafe {
        bindings::mutex_lock(ptr::addr_of_mut!(SYSCORE_LOCK.0));
        list_del(ptr::addr_of_mut!((*syscore).node));
        bindings::mutex_unlock(ptr::addr_of_mut!(SYSCORE_LOCK.0));
    }
}

/// Upstream `void syscore_shutdown(void)`.
///
/// # Safety
///
/// Called during system shutdown with the syscore list stable.
#[export]
pub unsafe extern "C" fn syscore_shutdown() {
    // SAFETY: static mutex and list head are valid kernel state.
    unsafe {
        bindings::mutex_lock(ptr::addr_of_mut!(SYSCORE_LOCK.0));
        let head = ptr::addr_of_mut!(syscore_list);
        let mut node = (*head).prev;
        while node != head {
            let sc = node.cast::<bindings::syscore>();
            let ops = (*sc).ops;
            if let Some(shutdown) = (*ops).shutdown {
                if bindings::initcall_debug {
                    bindings::_printk(
                        b"\x016PM: Calling %pS\n\0".as_ptr().cast::<kernel::ffi::c_char>(),
                        shutdown as *const c_void,
                    );
                }
                shutdown((*sc).data);
            }
            node = (*node).prev;
        }
        bindings::mutex_unlock(ptr::addr_of_mut!(SYSCORE_LOCK.0));
    }
}

kernel::export_c_symbol_gpl!(register_syscore);
kernel::export_c_symbol_gpl!(unregister_syscore);
kernel::export_c_symbol_gpl!(syscore_shutdown);
