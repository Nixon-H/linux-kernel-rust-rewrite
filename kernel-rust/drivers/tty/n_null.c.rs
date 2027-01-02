// SPDX-License-Identifier: GPL-2.0

//! Genuine source-level Rust port of Linux 7.3.7 `drivers/tty/n_null.c`.

use core::ffi::c_int;
use kernel::bindings;

const EOPNOTSUPP: c_int = 95;
const N_NULL: c_int = 27;

unsafe extern "C" fn n_null_read(
    _tty: *mut bindings::tty_struct,
    _file: *mut bindings::file,
    _buf: *mut u8,
    _nr: usize,
    _cookie: *mut *mut core::ffi::c_void,
    _offset: usize,
) -> isize {
    -(EOPNOTSUPP as isize)
}

unsafe extern "C" fn n_null_write(
    _tty: *mut bindings::tty_struct,
    _file: *mut bindings::file,
    _buf: *const u8,
    _nr: usize,
) -> isize {
    -(EOPNOTSUPP as isize)
}

struct SyncLdisc(bindings::tty_ldisc_ops);
unsafe impl Sync for SyncLdisc {}

static NULL_LDISC_NAME: [u8; 7] = *b"n_null\0";

static mut NULL_LDISC: SyncLdisc = {
    // SAFETY: all-zero ldisc ops is a valid base for the designated initializer.
    let mut ldisc: bindings::tty_ldisc_ops = unsafe { core::mem::zeroed() };
    ldisc.owner = core::ptr::null_mut();
    ldisc.num = N_NULL;
    ldisc.name = NULL_LDISC_NAME.as_ptr().cast_mut().cast::<kernel::ffi::c_char>();
    ldisc.read = Some(n_null_read);
    ldisc.write = Some(n_null_write);
    SyncLdisc(ldisc)
};

/// Upstream `static int __init n_null_init(void)`.
///
/// # Safety
///
/// Called once during init.
#[no_mangle]
pub unsafe extern "C" fn n_null_init() -> c_int {
    // SAFETY: registers the static null line discipline exactly as upstream.
    unsafe {
        if bindings::tty_register_ldisc(core::ptr::addr_of_mut!(NULL_LDISC.0)) != 0 {
            core::arch::asm!("ud2", options(noreturn));
        }
    }
    0
}

/// Upstream `static void __exit n_null_exit(void)`.
///
/// # Safety
///
/// Called once during module teardown.
#[no_mangle]
pub unsafe extern "C" fn n_null_exit() {
    // SAFETY: unregisters the static null line discipline.
    unsafe {
        bindings::tty_unregister_ldisc(core::ptr::addr_of_mut!(NULL_LDISC.0));
    }
}

core::arch::global_asm!(
    ".pushsection .initcall6.init,\"a\",@progbits",
    ".long n_null_init - .",
    ".popsection",
);
