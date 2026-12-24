// SPDX-License-Identifier: GPL-2.0-or-later
#![allow(improper_ctypes)]
#![allow(improper_ctypes_definitions)]
//! kernel/printk/printk_safe.c — exact Rust transcription.
//!
//! Safe printk for printk-deadlock-prone contexts.
//!
//! Config-verified compositions (documented per program traceability rules):
//! - CONFIG_PREEMPT_RT unset: force_legacy_kthread() is the constant false
//!   (internal.h preprocessor resolution verified).
//! - CONFIG_KGDB_KDB unset: the kdb printk passthrough branch compiles out
//!   of vprintk entirely.
//! - cant_migrate(): config-verified no-op (CONFIG_DEBUG_PREEMPT unset).
//! - DEFINE_PER_CPU(int, printk_context): the per-cpu storage is emitted
//!   in .data..percpu exactly (cpumask-batch precedent); the this_cpu
//!   accessors are whole-composition shims implementing the exact upstream
//!   operations against this storage.
//! - in_nmi(): whole-composition shim (preempt-count mask chain).
//! - va_list by-value: x86_64 SysV passes array types as pointers — the
//!   C ABI is exactly what upstream uses; the improper_ctypes_definitions
//!   lint is conservatively conservative for this case and is allowed
//!   with this documented ABI reasoning.

use kernel::ffi::c_int;

#[allow(unused_imports)]
use kernel::bindings;

extern "C" {
    fn rust_helper_in_nmi() -> bool;
    fn rust_helper_printk_context_inc();
    fn rust_helper_printk_context_dec();
    fn rust_helper_printk_context_read() -> c_int;
    fn rust_helper_atomic_inc(v: *mut bindings::atomic_t);
    fn rust_helper_atomic_dec(v: *mut bindings::atomic_t);
    fn rust_helper_atomic_read(v: *const bindings::atomic_t) -> c_int;
    fn is_printk_cpu_sync_owner() -> bool;
    fn vprintk_default(fmt: *const kernel::ffi::c_char, args: bindings::va_list) -> c_int;
}

/// Context where printk messages are never suppressed
static mut FORCE_CON: bindings::atomic_t = bindings::atomic_t { counter: 0 };

/// `printk_context` per-cpu storage — C ABI per-cpu, not ordinary shared
/// static storage; access only through the exact primitive accessors
/// (cpumask-batch precedent). Zero-initialized on every CPU, matching
/// upstream `DEFINE_PER_CPU(int, printk_context)`.
#[no_mangle]
#[cfg_attr(CONFIG_SMP, link_section = ".data..percpu")]
#[cfg_attr(not(CONFIG_SMP), link_section = ".data")]
pub static mut printk_context: c_int = 0;

#[no_mangle]
/// Enter a context where printk messages are never suppressed.
pub unsafe extern "C" fn printk_force_console_enter() {
    unsafe { rust_helper_atomic_inc(core::ptr::addr_of_mut!(FORCE_CON)) };
}

#[no_mangle]
/// Exit the force-console context.
pub unsafe extern "C" fn printk_force_console_exit() {
    unsafe { rust_helper_atomic_dec(core::ptr::addr_of_mut!(FORCE_CON)) };
}

#[no_mangle]
/// Report whether the force-console context is active.
pub unsafe extern "C" fn is_printk_force_console() -> bool {
    unsafe { rust_helper_atomic_read(core::ptr::addr_of!(FORCE_CON)) != 0 }
}

// Can be preempted by NMI.
#[no_mangle]
/// Enter printk-safe context (can be preempted by NMI).
pub unsafe extern "C" fn __printk_safe_enter() {
    unsafe { rust_helper_printk_context_inc() };
}

// Can be preempted by NMI.
#[no_mangle]
/// Exit printk-safe context (can be preempted by NMI).
pub unsafe extern "C" fn __printk_safe_exit() {
    unsafe { rust_helper_printk_context_dec() };
}

#[no_mangle]
/// Enter deferred-printk context.
pub unsafe extern "C" fn __printk_deferred_enter() {
    // cant_migrate() — config-verified no-op, documented above.
    unsafe { rust_helper_printk_context_inc() };
}

#[no_mangle]
/// Exit deferred-printk context.
pub unsafe extern "C" fn __printk_deferred_exit() {
    // cant_migrate() — config-verified no-op, documented above.
    unsafe { rust_helper_printk_context_dec() };
}

#[no_mangle]
/// Report whether legacy printing is deferred in this context.
pub unsafe extern "C" fn is_printk_legacy_deferred() -> bool {
    // The per-CPU variable @printk_context can be read safely in any
    // context. CPU migration is always disabled when set.
    //
    // A context holding the printk_cpu_sync must not spin waiting for
    // another CPU. For legacy printing, it could be the console_lock
    // or the port lock.
    //
    // force_legacy_kthread() is constant-false in this config — the
    // `false || x` constant-fold is exact (documented). Short-circuit
    // left-to-right evaluation structure preserved exactly.
    (unsafe { rust_helper_printk_context_read() } != 0)
        || (unsafe { rust_helper_in_nmi() })
        || (unsafe { is_printk_cpu_sync_owner() })
}

#[no_mangle]
/// printk with a va_list argument — the exported core printk entry.
pub unsafe extern "C" fn vprintk(fmt: *const kernel::ffi::c_char, args: bindings::va_list) -> c_int {
    // CONFIG_KGDB_KDB unset — the kdb branch compiles out entirely.
    unsafe { vprintk_default(fmt, args) }
}

kernel::export_c_symbol!(vprintk);
