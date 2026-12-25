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

// Zero data, export records, and __ADDRESSABLE entries are emitted in one
// ordered global_asm block matching the pristine object.
core::arch::global_asm!(
    // GCC places the larger hooks object first and gives .bss alignment 16;
    // emitting the two zero objects directly preserves that exact ABI shape.
    ".section \".bss\", \"aw\", @nobits",
    ".balign 16",
    ".globl kunit_hooks",
    ".type kunit_hooks, @object",
    "kunit_hooks:",
    ".zero 24",
    ".size kunit_hooks, 24",
    ".globl kunit_running",
    ".type kunit_running, @object",
    "kunit_running:",
    ".zero 4",
    ".size kunit_running, 4",
    ".previous",
    // Emit export and addressable records in this one ordered block rather
    // than relying on the relative order of independent global_asm items.
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_kunit_running:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad kunit_running",
    "__export_symbol_kunit_hooks:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad kunit_hooks",
    ".section \".discard.addressable\", \"aw\"",
    ".balign 8",
    ".type __UNIQUE_ID_addressable_kunit_hooks_71, @object",
    "__UNIQUE_ID_addressable_kunit_hooks_71:",
    ".quad kunit_hooks",
    ".size __UNIQUE_ID_addressable_kunit_hooks_71, 8",
    ".type __UNIQUE_ID_addressable_kunit_running_70, @object",
    "__UNIQUE_ID_addressable_kunit_running_70:",
    ".quad kunit_running",
    ".size __UNIQUE_ID_addressable_kunit_running_70, 8",
    ".previous",
);
