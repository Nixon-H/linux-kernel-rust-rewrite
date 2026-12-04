// SPDX-License-Identifier: GPL-2.0

//! Kernel symbol export metadata for Rust implementations.
//!
//! Linux represents exported symbols through entries in the `.export_symbol` section. Historically
//! those entries have been emitted by C inline assembly in `EXPORT_SYMBOL*()` macros. These macros
//! emit the same section layout directly from Rust, allowing migrated implementations to preserve
//! the module ABI without a C export shim.

/// Emit unprivileged kernel export metadata for a Rust `#[no_mangle]` symbol.
///
/// This is the Rust equivalent of `EXPORT_SYMBOL(sym)` for in-kernel Rust objects. The symbol must
/// be visible at link time, normally by using Rust-for-Linux `#[export]` or `#[no_mangle]`.
#[macro_export]
macro_rules! export_c_symbol {
    ($sym:ident) => {
        #[cfg(target_pointer_width = "64")]
        ::core::arch::global_asm!(
            ".section \".export_symbol\", \"a\"",
            concat!("__export_symbol_", stringify!($sym), ":"),
            ".asciz \"\"",
            ".ascii \"\\0\"",
            ".balign 8",
            concat!(".quad ", stringify!($sym)),
            ".previous",
        );

        #[cfg(not(target_pointer_width = "64"))]
        ::core::arch::global_asm!(
            ".section \".export_symbol\", \"a\"",
            concat!("__export_symbol_", stringify!($sym), ":"),
            ".asciz \"\"",
            ".ascii \"\\0\"",
            ".balign 4",
            concat!(".long ", stringify!($sym)),
            ".previous",
        );
    };
}

/// Emit GPL-only kernel export metadata for a Rust `#[no_mangle]` symbol.
///
/// This is the Rust equivalent of `EXPORT_SYMBOL_GPL(sym)` for in-kernel Rust objects.
#[macro_export]
macro_rules! export_c_symbol_gpl {
    ($sym:ident) => {
        #[cfg(target_pointer_width = "64")]
        ::core::arch::global_asm!(
            ".section \".export_symbol\", \"a\"",
            concat!("__export_symbol_", stringify!($sym), ":"),
            ".asciz \"GPL\"",
            ".ascii \"\\0\"",
            ".balign 8",
            concat!(".quad ", stringify!($sym)),
            ".previous",
        );

        #[cfg(not(target_pointer_width = "64"))]
        ::core::arch::global_asm!(
            ".section \".export_symbol\", \"a\"",
            concat!("__export_symbol_", stringify!($sym), ":"),
            ".asciz \"GPL\"",
            ".ascii \"\\0\"",
            ".balign 4",
            concat!(".long ", stringify!($sym)),
            ".previous",
        );
    };
}

/// Emit namespaced unprivileged kernel export metadata for a Rust `#[no_mangle]` symbol.
///
/// This is the Rust equivalent of `EXPORT_SYMBOL_NS(sym, ns)` for in-kernel Rust objects.
#[macro_export]
macro_rules! export_c_symbol_ns {
    ($sym:ident, $ns:literal) => {
        #[cfg(target_pointer_width = "64")]
        ::core::arch::global_asm!(
            ".section \".export_symbol\", \"a\"",
            concat!("__export_symbol_", stringify!($sym), ":"),
            ".asciz \"\"",
            concat!(".ascii \"", $ns, "\0\""),
            ".balign 8",
            concat!(".quad ", stringify!($sym)),
            ".previous",
        );

        #[cfg(not(target_pointer_width = "64"))]
        ::core::arch::global_asm!(
            ".section \".export_symbol\", \"a\"",
            concat!("__export_symbol_", stringify!($sym), ":"),
            ".asciz \"\"",
            concat!(".ascii \"", $ns, "\0\""),
            ".balign 4",
            concat!(".long ", stringify!($sym)),
            ".previous",
        );
    };
}
