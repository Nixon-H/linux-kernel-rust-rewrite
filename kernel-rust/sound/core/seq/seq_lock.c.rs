// SPDX-License-Identifier: GPL-2.0-or-later
//! Source-level Rust implementation of sound/core/seq/seq_lock.c.

#![allow(missing_docs)]
#![allow(unsafe_op_in_unsafe_fn)]

use core::ffi::{c_char, c_int, c_long};

const HZ: c_int = 250;

extern "C" {
    fn _printk(fmt: *const c_char, ...);
    fn schedule_timeout_uninterruptible(timeout: c_long) -> c_long;
}

unsafe fn atomic_read(ptr: *const c_int) -> c_int {
    core::ptr::read_volatile(ptr)
}

#[no_mangle]
pub unsafe extern "C" fn snd_use_lock_sync_helper(
    lockp: *mut c_int,
    file: *const c_char,
    line: c_int,
) {
    let mut warn_count: c_int = 5i32.wrapping_mul(HZ);
    if atomic_read(lockp) < 0 {
        _printk(
            b"\x014ALSA: seq_lock: lock trouble [counter = %d] in %s:%d\n\0".as_ptr() as *const c_char,
            atomic_read(lockp),
            file,
            line,
        );
        return;
    }
    while atomic_read(lockp) > 0 {
        if warn_count == 0 {
            _printk(
                b"\x014ALSA: seq_lock: waiting [%d left] in %s:%d\n\0".as_ptr() as *const c_char,
                atomic_read(lockp),
                file,
                line,
            );
        }
        warn_count = warn_count.wrapping_sub(1);
        schedule_timeout_uninterruptible(1);
    }
}

kernel::export_c_symbol_gpl!(snd_use_lock_sync_helper);
