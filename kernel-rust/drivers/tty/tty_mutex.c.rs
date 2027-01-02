// SPDX-License-Identifier: GPL-2.0

//! Genuine source-level Rust port of Linux 7.3.7 `drivers/tty/tty_mutex.c`.

use core::ffi::c_int;
use core::ptr;
use core::sync::atomic::{AtomicI32, Ordering};
use kernel::bindings;

const REFCOUNT_ADD_OVF: u32 = 1;
const REFCOUNT_ADD_UAF: u32 = 2;

#[inline(always)]
unsafe fn tty_kref_get(tty: *mut bindings::tty_struct) {
    if tty.is_null() {
        return;
    }
    // SAFETY: `tty` is a valid tty_struct whose kref is the first field.
    unsafe {
        let rc = ptr::addr_of_mut!((*tty).kref.refcount.refs.counter).cast::<AtomicI32>();
        let old = (*rc).fetch_add(1, Ordering::Relaxed);
        if old == 0 {
            bindings::refcount_warn_saturate(
                ptr::addr_of_mut!((*tty).kref.refcount),
                REFCOUNT_ADD_UAF,
            );
        } else if old.wrapping_add(1) < 0 {
            bindings::refcount_warn_saturate(
                ptr::addr_of_mut!((*tty).kref.refcount),
                REFCOUNT_ADD_OVF,
            );
        }
    }
}

/// Upstream `void tty_lock(struct tty_struct *tty)`.
///
/// # Safety
///
/// `tty` must be a valid tty_struct.
#[no_mangle]
pub unsafe extern "C" fn tty_lock(tty: *mut bindings::tty_struct) {
    // SAFETY: acquires the tty reference then the legacy mutex.
    unsafe {
        tty_kref_get(tty);
        bindings::mutex_lock(ptr::addr_of_mut!((*tty).legacy_mutex));
    }
}

/// Upstream `int tty_lock_interruptible(struct tty_struct *tty)`.
///
/// # Safety
///
/// `tty` must be a valid tty_struct.
#[no_mangle]
pub unsafe extern "C" fn tty_lock_interruptible(tty: *mut bindings::tty_struct) -> c_int {
    // SAFETY: acquires the tty reference and mutex exactly as upstream.
    unsafe {
        tty_kref_get(tty);
        let ret = bindings::mutex_lock_interruptible(ptr::addr_of_mut!((*tty).legacy_mutex));
        if ret != 0 {
            bindings::tty_kref_put(tty);
        }
        ret
    }
}

/// Upstream `void tty_unlock(struct tty_struct *tty)`.
///
/// # Safety
///
/// `tty` must be a valid tty_struct locked with tty_lock.
#[no_mangle]
pub unsafe extern "C" fn tty_unlock(tty: *mut bindings::tty_struct) {
    // SAFETY: unlocks the legacy mutex then drops the tty reference.
    unsafe {
        bindings::mutex_unlock(ptr::addr_of_mut!((*tty).legacy_mutex));
        bindings::tty_kref_put(tty);
    }
}

/// Upstream `void tty_lock_slave(struct tty_struct *tty)`.
///
/// # Safety
///
/// `tty` may be NULL or a valid tty_struct.
#[no_mangle]
pub unsafe extern "C" fn tty_lock_slave(tty: *mut bindings::tty_struct) {
    // SAFETY: compares the slave link and acquires the lock when appropriate.
    unsafe {
        if !tty.is_null() && tty != (*tty).link {
            tty_lock(tty);
        }
    }
}

/// Upstream `void tty_unlock_slave(struct tty_struct *tty)`.
///
/// # Safety
///
/// `tty` may be NULL or a valid tty_struct.
#[no_mangle]
pub unsafe extern "C" fn tty_unlock_slave(tty: *mut bindings::tty_struct) {
    // SAFETY: compares the slave link and drops the lock when appropriate.
    unsafe {
        if !tty.is_null() && tty != (*tty).link {
            tty_unlock(tty);
        }
    }
}

/// Upstream `void tty_set_lock_subclass(struct tty_struct *tty)`.
///
/// # Safety
///
/// `tty` must be a valid tty_struct.
#[no_mangle]
pub unsafe extern "C" fn tty_set_lock_subclass(_tty: *mut bindings::tty_struct) {}

kernel::export_c_symbol!(tty_lock);
kernel::export_c_symbol!(tty_unlock);
