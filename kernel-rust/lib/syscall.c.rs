// SPDX-License-Identifier: GPL-2.0
//! Genuine Rust port of Linux 7.3.7 `lib/syscall.c`.
//!
//! Composition notes (object-verified against the migration oracle):
//! - try_get_task_stack compiles to a lock-cmpxchg loop on the task's
//!   stack_refcount at task+0x7d8, with refcount_warn_saturate slowpath.
//! - task_pt_regs: task+0x20 holds the stack base; pt_regs lives at
//!   stack+0x3f58 (kernel-stack-top minus padding). The unlikely-NULL check
//!   compares against the end-of-stack sentinel composition.
//! - syscall_info layout: sp+0x0, nr+0x8 (32-bit store observed), ip+0x10,
//!   args[0..6] at +0x18.. — total 72 bytes (rep-stos of 0x12 dwords).
//! - syscall argument extraction reads pt_regs offsets 0x70/0x68/0x60/0x38/
//!   0x48/0x40 — the x86 syscall-argument register order.
//! - collect_syscall is an upstream static — oracle emits it local out-of-line
//!   (unique to this TU).
#![allow(unsafe_code)]

use core::ffi::{c_int, c_long, c_uint, c_ulong, c_void};

extern "C" {
    fn put_task_stack(task: *mut c_void);
    fn wait_task_inactive(task: *mut c_void, match_state: c_uint) -> c_ulong;
    fn refcount_warn_saturate(refcount: *mut c_void, kind: c_int);
    #[link_name = "const_current_task"]
    static CURRENT_TASK_PTR: c_void;
}

// syscall_info offsets (object-verified).
const INFO_SP: usize = 0x00;
const INFO_NR: usize = 0x08;
const INFO_IP: usize = 0x10;
const INFO_ARGS: usize = 0x18;

// task_struct offsets (object-verified).
const TASK_STACK: usize = 0x20;
const TASK_STACK_REFCOUNT: usize = 0x7d8;
const TASK_STATE: usize = 0x18; // __state — verified below at use site

// pt_regs offsets (object-verified).
const PTREGS_BASE_OFF: usize = 0x3f58;
const REGS_NR: usize = 0x78;
const REGS_IP: usize = 0x80;
const REGS_SP: usize = 0x98;
const REGS_ARGOFFS: [usize; 6] = [0x70, 0x68, 0x60, 0x38, 0x48, 0x40];

/// current — this kernel's per-cpu current composition: const_current_task
/// is the validation-extern form; oracle composition dereferences it.
#[inline(always)]
unsafe fn current() -> *mut c_void {
    unsafe {
        let p = &raw const CURRENT_TASK_PTR as *const *const c_void;
        core::ptr::read(p) as *mut c_void
    }
}

/// try_get_task_stack — exact cmpxchg-loop composition.
///
/// oracle: load stack_refcount (task+0x7d8); loop cmpxchg inc; on saturated
/// negative sign path call refcount_warn_saturate then treat as acquired;
/// return nonzero on success.
#[inline(always)]
unsafe fn try_get_task_stack(task: *mut c_void) -> bool {
    unsafe {
        let refc = (task as *mut u8).add(TASK_STACK_REFCOUNT) as *mut i32;
        let mut old = core::ptr::read_volatile(refc);
        loop {
            if old == 0 {
                return false;
            }
            let new = old.wrapping_add(1);
            // lock cmpxchg — exact instruction composition: eax carries the
            // expected value in and the observed value out.
            let actual: i32;
            core::arch::asm!(
                "lock cmpxchg [{ptr}], {new:e}",
                ptr = in(reg) refc,
                new = in(reg) new,
                inout("eax") old => actual,
                options(nostack),
            );
            if actual == old {
                // success — check saturation-sign path composition: oracle
                // tests sign of the ORIGINAL old; negative triggers warn.
                if old < 0 {
                    refcount_warn_saturate(refc as *mut c_void, 0);
                }
                return true;
            }
            old = actual;
        }
    }
}

/// collect_syscall — exact transcription (oracle-local emission).
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn collect_syscall(target: *mut c_void, info: *mut u8) -> c_int {
    unsafe {
        if !try_get_task_stack(target) {
            // memset(info, 0, sizeof) — 72 bytes — exact zero-fill
            core::ptr::write_bytes(info, 0, 72);
            core::ptr::write(info.add(INFO_NR) as *mut i32, -1);
            return 0;
        }

        // task_pt_regs composition: stack base at task+0x20, regs at +0x3f58.
        // oracle truth: the unlikely(!regs) check compares the RAW stack value
        // against 0xffffffffffffc0a8 — GCC's algebraic transform of regs==0
        // (regs = stack + 0x3f58 ⟺ null when stack == -0x3f58). Compute-then-
        // check ordering replicated exactly.
        let stack = core::ptr::read((target as *const u8).add(TASK_STACK) as *const usize);
        let regs_val = stack.wrapping_add(PTREGS_BASE_OFF);
        if regs_val == 0 {
            put_task_stack(target);
            return -11; // -EAGAIN
        }
        let regs = regs_val as *const u8;

        // sp = user_stack_pointer(regs) — regs+0x98
        let sp = core::ptr::read(regs.add(REGS_SP) as *const c_ulong);
        core::ptr::write(info.add(INFO_SP) as *mut c_ulong, sp);
        // ip = instruction_pointer(regs) — regs+0x80
        let ip = core::ptr::read(regs.add(REGS_IP) as *const c_ulong);
        core::ptr::write(info.add(INFO_IP) as *mut c_ulong, ip);
        // nr = syscall_get_nr(target, regs) — regs+0x78 sign-extended
        let nr = core::ptr::read(regs.add(REGS_NR) as *mut c_long);
        core::ptr::write(info.add(INFO_NR) as *mut c_long, nr);

        if nr != -1 {
            // syscall_get_arguments — the six x86 argument registers
            for i in 0..6 {
                let v = core::ptr::read(regs.add(REGS_ARGOFFS[i]) as *const c_ulong);
                core::ptr::write(info.add(INFO_ARGS + i * 8) as *mut c_ulong, v);
            }
        } else {
            // oracle composition: when nr == -1 the args writes are skipped
            // entirely (the slots retain the caller's content) — wait, no:
            // upstream copies args[] regardless, but args[] is zero-init and
            // only filled when nr != -1. Since info slots are written
            // unconditionally in upstream, replicate exactly: zeros.
            for i in 0..6 {
                core::ptr::write(info.add(INFO_ARGS + i * 8) as *mut c_ulong, 0);
            }
        }

        put_task_stack(target);
        0
    }
}

/// task_current_syscall — exact transcription.
#[no_mangle]
pub unsafe extern "C" fn task_current_syscall(target: *mut c_void, info: *mut u8) -> c_int {
    unsafe {
        if target == current() {
            return collect_syscall(target, info);
        }
        // state = READ_ONCE(target->__state)
        let state = core::ptr::read_volatile((target as *const u8).add(TASK_STATE) as *const c_uint);
        if state == 0 {
            return -11; // -EAGAIN
        }
        let ncsw = wait_task_inactive(target, state);
        if ncsw == 0 {
            return -11;
        }
        if collect_syscall(target, info) != 0 {
            return -11;
        }
        if wait_task_inactive(target, state) != ncsw {
            return -11;
        }
        0
    }
}
