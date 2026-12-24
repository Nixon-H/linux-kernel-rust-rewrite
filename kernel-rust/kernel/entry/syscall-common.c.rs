// SPDX-License-Identifier: GPL-2.0
#![allow(improper_ctypes)]
//! kernel/entry/syscall-common.c — exact Rust transcription.
//!
//! Out-of-line syscall trace wrappers (upstream: "Out of line to prevent
//! tracepoint code duplication").
//!
//! Config-verified composition resolution: with tracepoints config-verified
//! as no-op eliminations in this build (irq-batch precedent), trace_sys_enter
//! and trace_sys_exit are empty static inlines; their arguments
//! (syscall_get_nr — a pure regs->orig_ax read) are side-effect-free and
//! their results discarded. The exact compiled-object ground truth confirms
//! this resolution: upstream's own objects are `endbr64; ret` — the empty
//! bodies below are byte-level exact, documented rather than silently dropped.
//!
//! CONFIG_AUDITSYSCALL unset: syscall_enter_audit compiles out entirely.

use kernel::ffi::c_long;

#[allow(unused_imports)]
use kernel::bindings;

/// Out-of-line syscall-enter trace hook — empty in this config exactly
/// as upstream compiles it (object-level ground truth: endbr64; ret).
#[no_mangle]
pub unsafe extern "C" fn trace_syscall_enter(_regs: *mut bindings::pt_regs) {
    // trace_sys_enter is a no-op elimination in this config; the argument
    // evaluation (syscall_get_nr — pure read) is side-effect-free with its
    // result discarded — exact transcription is the empty body.
}

/// Out-of-line syscall-exit trace hook — empty in this config exactly
/// as upstream compiles it.
#[no_mangle]
pub unsafe extern "C" fn trace_syscall_exit(_regs: *mut bindings::pt_regs, _ret: c_long) {
    // trace_sys_exit is a no-op elimination in this config — empty exact.
}
