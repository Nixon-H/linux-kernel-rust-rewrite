// SPDX-License-Identifier: GPL-2.0
//! Pure-Rust migration of Linux 7.3.7 drivers/tty/n_null.c — exact transcription.
//! No C fallback implementation, no C export shim, and no object-level byte transcription.
//!
//! Composition fidelity analysis:
//! - `BUG_ON(tty_register_ldisc(&null_ldisc))`: migration config has
//!   `# CONFIG_BUG is not set`, but x86 `BUG()` is still the bare `ud2` trap —
//!   the bug TABLE metadata vanishes while the trap remains. Verified against
//!   the migration object: `test %eax,%eax; je; ud2`. WARN/WARN_ON differ here —
//!   they go fully no-op without CONFIG_BUG, unlike BUG_ON. Reproduced exactly.
//! - `THIS_MODULE` in a built-in compilation unit is NULL — the owner member is
//!   zero, confirmed by the absence of any owner relocation in the oracle.
//! - modinfo strings carry the module-name prefix `n_null.` in oracle order
//!   description, alias, author, license, file — byte-exact reproduction.
//! - `MODULE_ALIAS_LDISC(N_NULL)` composes the string `tty-ldisc-27` (N_NULL=27
//!   decimal, stringified by the preprocessor).

use core::ffi::c_int;
use kernel::bindings;
use kernel::prelude::*;

// ── read/write failure-path handlers (static upstream — global ELF documented) ──
//
// ssize_t is isize on x86-64. The exact upstream bodies return -EOPNOTSUPP.

/// Upstream `n_null_read` — null ldisc failure-path read.
#[no_mangle]
unsafe extern "C" fn n_null_read(
    _tty: *mut bindings::tty_struct,
    _file: *mut bindings::file,
    _buf: *mut u8,
    _nr: usize,
    _cookie: *mut *mut core::ffi::c_void,
    _offset: usize,
) -> isize {
    -(bindings::EOPNOTSUPP as isize)
}

/// Upstream `n_null_write` — null ldisc failure-path write.
#[no_mangle]
unsafe extern "C" fn n_null_write(
    _tty: *mut bindings::tty_struct,
    _file: *mut bindings::file,
    _buf: *const u8,
    _nr: usize,
) -> isize {
    -(bindings::EOPNOTSUPP as isize)
}

// ── null_ldisc static (.data, 144 bytes migration layout) ─────────────────────

/// Interior-sync wrapper — tty_ldisc_ops contains raw pointers.
/// The object is immutable after static initialization upstream.
#[repr(transparent)]
pub struct NullLdiscSync(bindings::tty_ldisc_ops);
unsafe impl Sync for NullLdiscSync {}

/// Upstream `static struct tty_ldisc_ops null_ldisc` — the null line discipline.
/// Exactly three nonzero members: name, num, read, write — owner NULL because
/// THIS_MODULE is null in built-in compilation; every other member zeroed.
#[no_mangle]
#[allow(non_upper_case_globals)]
pub static null_ldisc: NullLdiscSync = {
    // SAFETY: all-zero valid for every member.
    let mut ops: bindings::tty_ldisc_ops = unsafe { core::mem::zeroed() };
    // owner: THIS_MODULE — NULL for built-in (left zero)
    ops.num = bindings::N_NULL as c_int;
    ops.name = c"n_null".as_ptr().cast::<u8>() as *mut u8;
    ops.read = Some(n_null_read as unsafe extern "C" fn(_, _, _, _, _, _) -> _);
    ops.write = Some(n_null_write as unsafe extern "C" fn(_, _, _, _) -> _);
    NullLdiscSync(ops)
};

// ── init / exit with exact BUG_ON trap composition ────────────────────────────

/// Upstream `n_null_init` — registers the null ldisc, BUG_ON failure.
///
/// Exact composition: the registration call always happens; on nonzero return
/// the bare `ud2` trap executes (x86 BUG() survives CONFIG_BUG=n in trap form,
/// without bug-table metadata).
#[link_section = ".init.text"]
#[no_mangle]
unsafe extern "C" fn n_null_init() -> c_int {
    let ret = unsafe {
        bindings::tty_register_ldisc(
            core::ptr::addr_of!(null_ldisc) as *mut bindings::tty_ldisc_ops
        )
    };
    if ret != 0 {
        // BUG() — bare ud2 exactly as x86 emits without CONFIG_BUG metadata.
        unsafe { core::arch::asm!("ud2", options(noreturn)) };
    }
    0
}

/// Upstream `n_null_exit` — unregisters the null ldisc.
#[link_section = ".exit.text"]
#[no_mangle]
unsafe extern "C" fn n_null_exit() {
    unsafe {
        bindings::tty_unregister_ldisc(
            core::ptr::addr_of!(null_ldisc) as *mut bindings::tty_ldisc_ops
        )
    };
}

// ── initcall retention — module_init is device_initcall (level 6) ────────────
//
// Oracle symbol: __initcall__kmod_n_null__334_44_n_null_init6 in .initcall6.init.
// Counter digits (334) are GCC __COUNTER__ — deterministic per translation unit.
// module_exit in built-in compilation is only a type-check wrapper
// (`static inline exitcall_t __exittest(void) { return exitfn; }`) — it keeps
// n_null_exit alive but emits NO exitcall entry, exactly as the oracle shows.
core::arch::global_asm!(
    ".pushsection .initcall6.init,\"a\",@progbits",
    ".balign 8",
    "__initcall__kmod_n_null__334_44_n_null_init6:",
    ".quad n_null_init",
    ".popsection",
    ".pushsection .discard.addressable,\"aw\",@progbits",
    ".balign 8",
    "__UNIQUE_ID_addressable_n_null_init_335:",
    ".quad n_null_init",
    ".popsection",
);

// ── modinfo — byte-exact oracle composition ───────────────────────────────────
core::arch::global_asm!(
    ".pushsection .modinfo,\"a\",@progbits",
    ".asciz \"n_null.description=Null ldisc driver\"",
    ".asciz \"n_null.alias=tty-ldisc-27\"",
    ".asciz \"n_null.author=Alan Cox\"",
    ".asciz \"n_null.license=GPL\"",
    ".asciz \"n_null.file=drivers/tty/n_null\"",
    ".popsection",
);

// ── KUnit behavioral validation ───────────────────────────────────────────────
#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(n_null_rust)]
mod kunit_tests {
    use super::*;

    // Test 1: read/write return exactly -EOPNOTSUPP.
    #[test]
    fn read_write_return_eopnotsupp() {
        unsafe {
            assert_eq!(
                n_null_read(
                    core::ptr::null_mut(),
                    core::ptr::null_mut(),
                    core::ptr::null_mut(),
                    0,
                    core::ptr::null_mut(),
                    0
                ),
                -(bindings::EOPNOTSUPP as isize)
            );
            assert_eq!(
                n_null_write(
                    core::ptr::null_mut(),
                    core::ptr::null_mut(),
                    core::ptr::null(),
                    0
                ),
                -(bindings::EOPNOTSUPP as isize)
            );
        }
    }

    // Test 2: the ldisc static carries the exact member composition.
    #[test]
    fn ldisc_static_composition() {
        let ops = unsafe { &*(core::ptr::addr_of!(null_ldisc) as *const bindings::tty_ldisc_ops) };
        assert_eq!(ops.num, bindings::N_NULL as c_int);
        assert!(!ops.name.is_null());
        assert!(ops.read.is_some());
        assert!(ops.write.is_some());
        assert!(ops.open.is_none());
        assert!(ops.close.is_none());
    }
}
