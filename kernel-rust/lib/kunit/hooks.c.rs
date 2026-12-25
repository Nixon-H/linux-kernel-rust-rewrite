// SPDX-License-Identifier: GPL-2.0
//! lib/kunit/hooks.c — KUnit hooks built-in state — exact Rust port.
//!
//! Batch E (lib/kunit). CONFIG_KUNIT=y; CONFIG_JUMP_LABEL is unset, so
//! `struct static_key` is only its `atomic_t enabled` member. The pristine
//! object contains no text and no .modinfo; it consists of the two exported
//! zero-initialized objects and their export metadata.

#![allow(dead_code)]
#![allow(non_upper_case_globals)]
#![allow(static_mut_refs)]

/// C `atomic_t` layout in this configuration.
#[repr(C)]
pub struct AtomicT {
    counter: core::ffi::c_int,
}

/// C `struct static_key` layout when CONFIG_JUMP_LABEL is disabled.
#[repr(C)]
pub struct StaticKey {
    enabled: AtomicT,
}

/// C `struct static_key_false` layout.
#[repr(C)]
pub struct StaticKeyFalse {
    key: StaticKey,
}

/// C `struct kunit_hooks_table` layout. The exact function-pointer types are
/// irrelevant inside this object; all are one-word C function pointers.
#[repr(C)]
pub struct KunitHooksTable {
    fail_current_test: *mut core::ffi::c_void,
    get_static_stub_address: *mut core::ffi::c_void,
    is_suppressed_warning: *mut core::ffi::c_void,
}

/// Static key if KUnit is running any tests.
#[no_mangle]
pub static mut kunit_running: StaticKeyFalse = StaticKeyFalse {
    key: StaticKey {
        enabled: AtomicT { counter: 0 },
    },
};

/// Function pointers for hooks, filled in when KUnit loads.
#[no_mangle]
pub static mut kunit_hooks: KunitHooksTable = KunitHooksTable {
    fail_current_test: core::ptr::null_mut(),
    get_static_stub_address: core::ptr::null_mut(),
    is_suppressed_warning: core::ptr::null_mut(),
};

kernel::export_c_symbol!(kunit_running);
kernel::export_c_symbol!(kunit_hooks);

// __ADDRESSABLE entries emitted by upstream EXPORT_SYMBOL. One ordered
// global_asm block preserves the pristine reverse export order.
core::arch::global_asm!(
    ".section \".discard.addressable\", \"aw\"",
    ".balign 8",
    "__UNIQUE_ID_addressable_kunit_hooks:",
    ".quad kunit_hooks",
    "__UNIQUE_ID_addressable_kunit_running:",
    ".quad kunit_running",
    ".previous",
);
