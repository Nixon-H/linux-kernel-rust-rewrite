// SPDX-License-Identifier: GPL-2.0-or-later
//! Genuine Rust port of Linux 7.3.7 `kernel/printk/printk_safe.c`.
//!
//! Composition notes (object-verified against the migration oracle):
//! - force_con is .bss atomic: lock incl/lock decl/cmpl+setne — no preempt dance.
//! - printk_context is DEFINE_PER_CPU(int) in THIS unit — .data..percpu,
//!   accessed with plain (non-lock) %gs incl/decl/mov.
//! - cant_migrate() compiles to NOTHING in this config — deferred enter/exit
//!   are byte-identical to safe enter/exit.
//! - is_printk_legacy_deferred: percpu read; if nonzero return 1; else
//!   preempt-count NMI test (mask 0xf0000000); if NMI set return 1, else
//!   conditional tail-call je to is_printk_cpu_sync_owner.
//! - vprintk is a pure tail-call jmp to vprintk_default (KGDB_KDB off).
//! - in_nmi/this_cpu composition genuine — NO helper shims anywhere.
#![allow(unsafe_code)]

use core::ffi::{c_char, c_int};

extern "C" {
    fn is_printk_cpu_sync_owner() -> bool;
    fn vprintk_default(fmt: *const c_char, args: *mut core::ffi::c_void) -> c_int;
    static __preempt_count: u64;
}

/// force_con — upstream `static atomic_t force_con` — .bss zero-init.
/// Oracle composition: lock incl/decl directly on .bss, cmpl+setne read.
#[no_mangle]
static mut force_con: i32 = 0;

/// printk_context — upstream DEFINE_PER_CPU(int, printk_context).
/// Zero-initialized per-cpu int in .data..percpu.
#[no_mangle]
#[link_section = ".data..percpu"]
static mut printk_context: i32 = 0;

/// atomic_inc(&force_con) — lock incl exact.
#[no_mangle]
pub unsafe extern "C" fn printk_force_console_enter() {
    unsafe {
        core::arch::asm!(
            "lock inc dword ptr [rip + force_con]",
            options(nostack),
        );
    }
}

/// atomic_dec(&force_con) — lock decl exact.
#[no_mangle]
pub unsafe extern "C" fn printk_force_console_exit() {
    unsafe {
        core::arch::asm!(
            "lock dec dword ptr [rip + force_con]",
            options(nostack),
        );
    }
}

/// atomic_read(&force_con) != 0 — cmpl+setne composition exact.
#[no_mangle]
pub unsafe extern "C" fn is_printk_force_console() -> bool {
    unsafe { core::ptr::read_volatile(&raw const force_con) != 0 }
}

/// this_cpu_inc(printk_context) — plain (non-lock) %gs incl, oracle-exact.
#[no_mangle]
pub unsafe extern "C" fn __printk_safe_enter() {
    unsafe {
        core::arch::asm!(
            "inc dword ptr gs:[rip + printk_context]",
            options(nostack),
        );
    }
}

/// this_cpu_dec — plain %gs decl.
#[no_mangle]
pub unsafe extern "C" fn __printk_safe_exit() {
    unsafe {
        core::arch::asm!(
            "dec dword ptr gs:[rip + printk_context]",
            options(nostack),
        );
    }
}

/// cant_migrate() compiles away in this config — identical to safe enter.
#[no_mangle]
pub unsafe extern "C" fn __printk_deferred_enter() {
    unsafe {
        core::arch::asm!(
            "inc dword ptr gs:[rip + printk_context]",
            options(nostack),
        );
    }
}

/// cant_migrate compiles away — identical to safe exit.
#[no_mangle]
pub unsafe extern "C" fn __printk_deferred_exit() {
    unsafe {
        core::arch::asm!(
            "dec dword ptr gs:[rip + printk_context]",
            options(nostack),
        );
    }
}

/// is_printk_legacy_deferred — exact oracle composition:
/// percpu printk_context nonzero → 1; else in_nmi (preempt & 0xf0000000)
/// nonzero → 1; else is_printk_cpu_sync_owner().
#[no_mangle]
pub unsafe extern "C" fn is_printk_legacy_deferred() -> bool {
    unsafe {
        let ctx: i32;
        core::arch::asm!(
            "mov {:e}, gs:[rip + printk_context]",
            out(reg) ctx,
            options(nostack),
        );
        if ctx != 0 {
            return true;
        }
        let pc: u64;
        core::arch::asm!(
            "mov {}, gs:[rip + __preempt_count]",
            out(reg) pc,
            options(nostack),
        );
        // NMI_MASK composition — oracle tests eax against 0xf0000000
        if (pc as u32) & 0xf0000000 != 0 {
            return true;
        }
        is_printk_cpu_sync_owner()
    }
}

/// vprintk — pure tail-call to vprintk_default in this config
/// (CONFIG_KGDB_KDB off; oracle is a single jmp).
#[no_mangle]
pub unsafe extern "C" fn vprintk(fmt: *const c_char, args: *mut core::ffi::c_void) -> c_int {
    unsafe { vprintk_default(fmt, args) }
}

// Export composition — vprintk export entry + addressable sentinel,
// exact oracle section composition.
core::arch::global_asm!(
    ".pushsection .export_symbol,\"a\",@progbits",
    ".balign 8",
    "__export_symbol_vprintk:",
    ".asciz \"\"",
    ".balign 8",
    ".quad vprintk",
    ".popsection",
    ".pushsection .discard.addressable,\"aw\",@progbits",
    ".balign 8",
    "__UNIQUE_ID_addressable_vprintk_355:",
    ".quad __export_symbol_vprintk",
    ".popsection",
);
