// SPDX-License-Identifier: GPL-2.0
//! Pure-Rust migration of Linux 7.3.7 drivers/tty/n_null.c — exact source-level
//! transcription. No C fallback implementation, no C export shim, and no
//! object-byte payload.
//!
//! The null line discipline is the failure-path ldisc. Both operation callbacks
//! return `-EOPNOTSUPP`; the static `tty_ldisc_ops` object advertises only
//! those two callbacks; boot-time registration uses `tty_register_ldisc()` and
//! `BUG_ON()` for an unexpected registration failure.
//!
//! Upstream boundary and config verification:
//!
//! - `tty_register_ldisc()` and `tty_unregister_ldisc()` are non-inline extern
//!   functions declared in include/linux/tty_ldisc.h and implemented by the TTY
//!   core. They remain FFI calls here; they are not recomposed.
//! - `struct tty_ldisc_ops` has no config-dependent fields. The migration
//!   bindgen layout is nevertheless fixed by compile-time assertions below:
//!   144 bytes on x86-64, read at 0x28, write at 0x30, owner at 0x88.
//! - This compilation unit is built in through `obj-$(CONFIG_TTY)`. It is not
//!   compiled with `MODULE`, so upstream `THIS_MODULE` is a null owner pointer.
//! - `module_init()` uses the x86 `CONFIG_HAVE_ARCH_PREL32_RELOCATIONS` form:
//!   a four-byte PC-relative entry in `.initcall6.init`. `module_exit()` emits
//!   no `.exitcall.exit` object in the built-in object because its static
//!   variable is unreferenced; only the `.exit.text` function remains.
//! - The migration configuration has `CONFIG_BUG` unset. x86 therefore lowers
//!   `BUG()` in `BUG_ON()` to the bare `ud2` trap with no `__bug_table` entry.
//!   The trap composition below is the migration-config expansion. The allyes
//!   object additionally carries ftrace/return-thunk and verbose-bug metadata;
//!   those are compiler/config instrumentation differences, not ldisc logic.
//! - Rust has no C `__COUNTER__`. The initcall alias label uses the migration
//!   object's exact expanded name, `__initcall__kmod_n_null__334_44_n_null_init6`,
//!   while the genuine function body remains Rust code. Local C symbol names are
//!   restored with assembler aliases only; no implementation bytes are written
//!   in assembly.

use kernel::bindings;
use kernel::ffi::{c_char, c_int, c_ulong, c_void};
use kernel::prelude::*;

/// Signed error returned by both null-ldisc operation callbacks.
const EOPNOTSUPP_ISIZE: isize = -(bindings::EOPNOTSUPP as isize);

// include/linux/tty_ldisc.h has no cfg-conditional members in this structure.
// These assertions pin the x86-64 migration-config ABI against accidental
// bindgen drift; all offsets are byte offsets in the upstream C object.
const _: () = assert!(core::mem::size_of::<bindings::tty_ldisc_ops>() == 0x90);
const _: () = assert!(core::mem::align_of::<bindings::tty_ldisc_ops>() == 0x8);
const _: () = assert!(core::mem::offset_of!(bindings::tty_ldisc_ops, name) == 0x00);
const _: () = assert!(core::mem::offset_of!(bindings::tty_ldisc_ops, num) == 0x08);
const _: () = assert!(core::mem::offset_of!(bindings::tty_ldisc_ops, open) == 0x10);
const _: () = assert!(core::mem::offset_of!(bindings::tty_ldisc_ops, close) == 0x18);
const _: () = assert!(core::mem::offset_of!(bindings::tty_ldisc_ops, flush_buffer) == 0x20);
const _: () = assert!(core::mem::offset_of!(bindings::tty_ldisc_ops, read) == 0x28);
const _: () = assert!(core::mem::offset_of!(bindings::tty_ldisc_ops, write) == 0x30);
const _: () = assert!(core::mem::offset_of!(bindings::tty_ldisc_ops, ioctl) == 0x38);
const _: () = assert!(core::mem::offset_of!(bindings::tty_ldisc_ops, compat_ioctl) == 0x40);
const _: () = assert!(core::mem::offset_of!(bindings::tty_ldisc_ops, set_termios) == 0x48);
const _: () = assert!(core::mem::offset_of!(bindings::tty_ldisc_ops, poll) == 0x50);
const _: () = assert!(core::mem::offset_of!(bindings::tty_ldisc_ops, hangup) == 0x58);
const _: () = assert!(core::mem::offset_of!(bindings::tty_ldisc_ops, receive_buf) == 0x60);
const _: () = assert!(core::mem::offset_of!(bindings::tty_ldisc_ops, write_wakeup) == 0x68);
const _: () = assert!(core::mem::offset_of!(bindings::tty_ldisc_ops, dcd_change) == 0x70);
const _: () = assert!(core::mem::offset_of!(bindings::tty_ldisc_ops, receive_buf2) == 0x78);
const _: () = assert!(core::mem::offset_of!(bindings::tty_ldisc_ops, lookahead_buf) == 0x80);
const _: () = assert!(core::mem::offset_of!(bindings::tty_ldisc_ops, owner) == 0x88);

/// Upstream `n_null_read()`: every read on the failure-path ldisc is
/// unsupported. None of the arguments are inspected by the C implementation.
///
/// The implementation symbol is Rust-mangled. The exact upstream-local symbol
/// `n_null_read` is restored by the alias table near the end of this file.
#[inline(never)]
#[allow(unused_variables)]
unsafe extern "C" fn n_null_read_impl(
    tty: *mut bindings::tty_struct,
    file: *mut bindings::file,
    buf: *mut bindings::u8_,
    nr: usize,
    cookie: *mut *mut c_void,
    offset: c_ulong,
) -> isize {
    EOPNOTSUPP_ISIZE
}

/// Upstream `n_null_write()`: every write on the failure-path ldisc is
/// unsupported. None of the arguments are inspected by the C implementation.
#[inline(never)]
#[allow(unused_variables)]
unsafe extern "C" fn n_null_write_impl(
    tty: *mut bindings::tty_struct,
    file: *mut bindings::file,
    buf: *const bindings::u8_,
    nr: usize,
) -> isize {
    EOPNOTSUPP_ISIZE
}

/// Upstream static `null_ldisc` object. It is mutable static storage in C
/// (`.data`, not `.rodata`) even though this unit never mutates it. The owner
/// is null because built-in `THIS_MODULE` is null.
#[allow(non_upper_case_globals)]
static mut NULL_LDISC: bindings::tty_ldisc_ops = bindings::tty_ldisc_ops {
    // Upstream designated-initializer order: owner, num, name, read, write.
    // Rust struct expressions are layout-independent; the remaining members
    // are the upstream zero/NULL defaults written explicitly for exactness.
    owner: core::ptr::null_mut(),
    num: bindings::N_NULL as c_int,
    name: c"n_null".as_ptr().cast::<c_char>().cast_mut(),
    read: Some(n_null_read_impl),
    write: Some(n_null_write_impl),
    open: None,
    close: None,
    flush_buffer: None,
    ioctl: None,
    compat_ioctl: None,
    set_termios: None,
    poll: None,
    hangup: None,
    receive_buf: None,
    write_wakeup: None,
    dcd_change: None,
    receive_buf2: None,
    lookahead_buf: None,
};

// Upstream compiles this unit with x86 function alignment 16. Rust's custom
// section override does not inherit that input-section alignment. These empty
// alignment directives are linkage metadata only: at offset zero they emit no
// bytes while giving `.init.text` and `.exit.text` the same alignment as C.
core::arch::global_asm!(
    ".pushsection .init.text,\"ax\",@progbits",
    ".p2align 4",
    ".popsection",
    ".pushsection .exit.text,\"ax\",@progbits",
    ".p2align 4",
    ".popsection",
);

/// x86 migration-config `BUG_ON()` composition. With `CONFIG_BUG` unset, the
/// architecture helper still emits the fatal `ud2` instruction on the taken
/// branch; execution must never continue after it.
#[inline(always)]
fn bug_on(condition: bool) {
    if condition {
        // SAFETY: this is the deliberate upstream fatal-trap path. The x86
        // `ud2` instruction does not return; using it here is the exact
        // CONFIG_BUG-off lowering of BUG(), not a recoverable Rust operation.
        unsafe { core::arch::asm!("ud2", options(noreturn, nostack)) };
    }
}

/// Upstream `n_null_init()` in `.init.text`: register the null ldisc, BUG on
/// registration failure, and return zero on success.
#[link_section = ".init.text"]
#[cold]
#[inline(never)]
unsafe extern "C" fn n_null_init_impl() -> c_int {
    // SAFETY: `NULL_LDISC` is live static storage with the exact upstream
    // initializer. Registration consumes it by const pointer and does not
    // require a Rust reference to mutable static state.
    let ret = unsafe { bindings::tty_register_ldisc(core::ptr::addr_of!(NULL_LDISC)) };
    bug_on(ret != 0);
    0
}

/// Upstream `n_null_exit()` in `.exit.text`: unregister the same static ldisc
/// object. Built-in linking discards exit text after init, but the object
/// interface carries it exactly as the C object does.
#[link_section = ".exit.text"]
#[cold]
#[inline(never)]
unsafe extern "C" fn n_null_exit_impl() {
    // SAFETY: this is the same live static object passed to registration.
    unsafe { bindings::tty_unregister_ldisc(core::ptr::addr_of!(NULL_LDISC)) };
}

type InitCallFn = unsafe extern "C" fn() -> c_int;

/// `module_init()` upstream also emits `__ADDRESSABLE(n_null_init)` so LTO
/// cannot discard the init function merely because the initcall record is in
/// inline assembly. This function-pointer object is the same retention edge;
/// the linker discards the section after resolving it.
#[used(compiler)]
#[link_section = ".discard.addressable"]
static mut N_NULL_INIT_ADDRESSABLE: InitCallFn = n_null_init_impl;

core::arch::global_asm!(
    // Restore the exact local C object interface. The implementations above
    // remain genuine Rust code; these aliases carry no instructions or data
    // bytes of their own.
    ".type n_null_read,@function",
    ".set n_null_read, {}",
    ".type n_null_write,@function",
    ".set n_null_write, {}",
    ".type null_ldisc,@object",
    ".set null_ldisc, {}",
    ".type n_null_init,@function",
    ".set n_null_init, {}",
    ".type n_null_exit,@function",
    ".set n_null_exit, {}",
    // Built-in module_init(n_null_init): device initcall level 6. On x86 the
    // entry is a PREL32 displacement rather than an eight-byte absolute pointer.
    ".pushsection .initcall6.init,\"a\",@progbits",
    "__initcall__kmod_n_null__334_44_n_null_init6:",
    ".long n_null_init - .",
    ".popsection",
    sym n_null_read_impl,
    sym n_null_write_impl,
    sym NULL_LDISC,
    sym n_null_init_impl,
    sym n_null_exit_impl,
);

const MODINFO_LEN: usize = 0x88;

/// Concatenate the five modinfo records in the exact byte order present in the
/// upstream object. GCC emits the independent `MODULE_*` records in reverse
/// source order for this file, with the kbuild file record last.
const fn build_modinfo() -> [u8; MODINFO_LEN] {
    let description = b"n_null.description=Null ldisc driver\0";
    let alias = b"n_null.alias=tty-ldisc-27\0";
    let author = b"n_null.author=Alan Cox\0";
    let license = b"n_null.license=GPL\0";
    let file = b"n_null.file=drivers/tty/n_null\0";
    let mut out = [0u8; MODINFO_LEN];
    let mut pos = 0usize;
    let mut i = 0usize;

    while i < description.len() {
        out[pos] = description[i];
        pos += 1;
        i += 1;
    }
    i = 0;
    while i < alias.len() {
        out[pos] = alias[i];
        pos += 1;
        i += 1;
    }
    i = 0;
    while i < author.len() {
        out[pos] = author[i];
        pos += 1;
        i += 1;
    }
    i = 0;
    while i < license.len() {
        out[pos] = license[i];
        pos += 1;
        i += 1;
    }
    i = 0;
    while i < file.len() {
        out[pos] = file[i];
        pos += 1;
        i += 1;
    }
    out
}

const _: () = assert!(build_modinfo()[MODINFO_LEN - 1] == 0);

/// Module metadata emitted exactly as upstream `MODULE_LICENSE("GPL")`,
/// `MODULE_AUTHOR("Alan Cox")`, `MODULE_ALIAS_LDISC(N_NULL)`,
/// `MODULE_DESCRIPTION("Null ldisc driver")`, and kbuild's file record.
#[used]
#[link_section = ".modinfo"]
static MODINFO: [u8; MODINFO_LEN] = build_modinfo();

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(n_null_rust)]
mod tests {
    use super::*;

    #[test]
    fn read_and_write_always_return_eopnotsupp() {
        // SAFETY: the functions under test inspect none of their arguments
        // (verified directly against the complete upstream bodies), so null
        // pointer fixtures cannot cause a hidden dereference. The varied size,
        // cookie, and offset values prove that the result is independent of
        // them all.
        let read_ret = unsafe {
            n_null_read_impl(
                core::ptr::null_mut(),
                core::ptr::null_mut(),
                core::ptr::null_mut(),
                usize::MAX,
                core::ptr::null_mut(),
                c_ulong::MAX,
            )
        };
        // SAFETY: same no-dereference implementation contract as above.
        let write_ret = unsafe {
            n_null_write_impl(
                core::ptr::null_mut(),
                core::ptr::null_mut(),
                core::ptr::null(),
                0,
            )
        };

        assert_eq!(read_ret, -95);
        assert_eq!(write_ret, -95);
        assert_eq!(read_ret, EOPNOTSUPP_ISIZE);
        assert_eq!(write_ret, EOPNOTSUPP_ISIZE);
    }

    #[test]
    fn null_ldisc_initializer_is_exact() {
        let ops = core::ptr::addr_of!(NULL_LDISC);

        // SAFETY: `NULL_LDISC` is live static storage initialized before any
        // test runs. This test reads only plain scalar and pointer fields; it
        // does not mutate the mutable static or construct a Rust reference.
        unsafe {
            assert_eq!((*ops).num, 27);
            assert_eq!((*ops).num, bindings::N_NULL as c_int);
            assert!((*ops).read.is_some());
            assert!((*ops).write.is_some());
            assert!((*ops).owner.is_null());

            assert!((*ops).open.is_none());
            assert!((*ops).close.is_none());
            assert!((*ops).flush_buffer.is_none());
            assert!((*ops).ioctl.is_none());
            assert!((*ops).compat_ioctl.is_none());
            assert!((*ops).set_termios.is_none());
            assert!((*ops).poll.is_none());
            assert!((*ops).hangup.is_none());
            assert!((*ops).receive_buf.is_none());
            assert!((*ops).write_wakeup.is_none());
            assert!((*ops).dcd_change.is_none());
            assert!((*ops).receive_buf2.is_none());
            assert!((*ops).lookahead_buf.is_none());

            let name = (*ops).name;
            assert!(!name.is_null());
            for (index, expected_byte) in b"n_null\0".iter().enumerate() {
                assert_eq!(*name.add(index), *expected_byte);
            }
        }
    }

    #[test]
    fn callbacks_stored_in_ldisc_return_eopnotsupp() {
        let ops = core::ptr::addr_of!(NULL_LDISC);

        // SAFETY: the operations object is valid static storage. The copied
        // function pointers are present by construction, and the callbacks
        // themselves never dereference any argument. The infallible fallback
        // functions are never used when the asserted initializer is correct;
        // they only keep this test free of an unrelated panic path if a KUnit
        // assertion is configured to continue after reporting failure.
        unsafe {
            assert!((*ops).read.is_some());
            assert!((*ops).write.is_some());
            let read = (*ops).read.unwrap_or(n_null_read_impl);
            let write = (*ops).write.unwrap_or(n_null_write_impl);
            assert_eq!(
                read(
                    core::ptr::null_mut(),
                    core::ptr::null_mut(),
                    core::ptr::null_mut(),
                    17,
                    core::ptr::null_mut(),
                    23,
                ),
                -95
            );
            assert_eq!(
                write(
                    core::ptr::null_mut(),
                    core::ptr::null_mut(),
                    core::ptr::null(),
                    19,
                ),
                -95
            );
        }
    }
}
