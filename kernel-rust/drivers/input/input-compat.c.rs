// SPDX-License-Identifier: GPL-2.0-only

//! Genuine source-level Rust port of Linux 7.3.7 `drivers/input/input-compat.c`.
//!
//! The migration configuration has `CONFIG_COMPAT` unset, so the upstream
//! native-word uwrapper path is the compiled translation unit.

use core::ffi::c_int;
use kernel::ffi::{c_char, c_ulong, c_void};
use core::mem::size_of;
use kernel::bindings;
use kernel::prelude::*;

const EFAULT: c_int = 14;
const EINVAL: c_int = 22;

/// Upstream `input_event_from_user()` native-word wrapper.
///
/// # Safety
///
/// `buffer` must be a valid user pointer of at least `sizeof(struct input_event)`
/// bytes and `event` a valid kernel `struct input_event`.
#[export]
pub unsafe extern "C" fn input_event_from_user(
    buffer: *const c_char,
    event: *mut bindings::input_event,
) -> c_int {
    let n = size_of::<bindings::input_event>() as c_ulong;
    // SAFETY: caller guarantees the user buffer is valid for `n` bytes.
    if unsafe { bindings::_copy_from_user(event.cast::<c_void>(), buffer.cast::<c_void>(), n) } != 0
    {
        return -EFAULT;
    }
    0
}

/// Upstream `input_event_to_user()` native-word wrapper.
///
/// # Safety
///
/// `buffer` must be a valid user pointer of at least `sizeof(struct input_event)`
/// bytes and `event` a valid kernel `struct input_event`.
#[export]
pub unsafe extern "C" fn input_event_to_user(
    buffer: *mut c_char,
    event: *const bindings::input_event,
) -> c_int {
    let n = size_of::<bindings::input_event>() as c_ulong;
    // SAFETY: caller guarantees the user buffer is valid for `n` bytes.
    if unsafe { bindings::_copy_to_user(buffer.cast::<c_void>(), event.cast::<c_void>(), n) } != 0 {
        return -EFAULT;
    }
    0
}

/// Upstream `input_ff_effect_from_user()` native-word wrapper.
///
/// # Safety
///
/// `buffer` must be a valid user pointer of `size` bytes and `effect` a valid
/// kernel `struct ff_effect`.
#[export]
pub unsafe extern "C" fn input_ff_effect_from_user(
    buffer: *const c_char,
    size: usize,
    effect: *mut bindings::ff_effect,
) -> c_int {
    if size != size_of::<bindings::ff_effect>() {
        return -EINVAL;
    }
    // SAFETY: caller guarantees the user buffer is valid for `size` bytes.
    if unsafe {
        bindings::_copy_from_user(
            effect.cast::<c_void>(),
            buffer.cast::<c_void>(),
            size_of::<bindings::ff_effect>() as c_ulong,
        )
    } != 0
    {
        return -EFAULT;
    }
    0
}

/// Upstream `input_bits_to_string()` native-word formatter.
///
/// # Safety
///
/// `buf` must be a valid writable buffer of `buf_size` bytes.
#[export]
pub unsafe extern "C" fn input_bits_to_string(
    buf: *mut c_char,
    buf_size: c_int,
    bits: usize,
    skip_empty: bool,
) -> c_int {
    if bits != 0 || !skip_empty {
        // SAFETY: format string is a valid constant and `buf` is caller-valid.
        unsafe {
            bindings::snprintf(
                buf,
                buf_size as isize as usize,
                c"%lx".as_ptr().cast::<c_char>(),
                bits,
            )
        }
    } else {
        0
    }
}

kernel::export_c_symbol_gpl!(input_event_from_user);
kernel::export_c_symbol_gpl!(input_event_to_user);
kernel::export_c_symbol_gpl!(input_ff_effect_from_user);
