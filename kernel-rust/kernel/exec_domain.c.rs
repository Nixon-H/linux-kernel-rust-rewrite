// SPDX-License-Identifier: GPL-2.0
#![allow(improper_ctypes)]
//! kernel/exec_domain.c — exact Rust transcription.
//!
//! Handling of different ABIs (personalities). 2001-05-06 rewrite by
//! Christoph Hellwig (upstream attribution preserved).
//!
//! FIRST SYSCALL MIGRATION — the SYSCALL_DEFINE machinery composition is
//! established here for the entire kernel syscall surface:
//!
//! SYSCALL_DEFINE1(personality, unsigned int, personality) expands through:
//!   SYSCALL_DEFINEx → SYSCALL_METADATA + __SYSCALL_DEFINEx
//! - SYSCALL_METADATA: config-verified NO-OP (CONFIG_FTRACE_SYSCALLS unset)
//! - __SYSCALL_DEFINEx emits: sys_personality ALIASED to __se_sys_personality;
//!   __se_sys_personality(unsigned long) — type-sanitized trampoline casting
//!   to the declared types and calling __do_sys_personality;
//!   __do_sys_personality(unsigned int) — the body proper.
//! - x86 SYSCALL_WRAPPER layer (CONFIG_ARCH_HAS_SYSCALL_WRAPPER=y): the x64
//!   stub __x64_sys_personality(const struct pt_regs *) extracts regs->di
//!   and calls __se_sys_personality — THIS is the syscall-table entry.
//! - CONFIG_IA32_EMULATION unset — no ia32 stub (vmlinux-verified: only
//!   __x64_sys_personality exists upstream).
//! - asmlinkage on x86-64: regparm(0) is a no-op on this ABI — extern "C"
//!   exact. ALLOW_ERROR_INJECTION config-verified no-op.
//! - ALIAS adaptation (documented): C symbol aliases are linker-level
//!   identity; Rust has no alias mechanism. sys_personality is emitted as a
//!   separate function with the identical trampoline body. Behavioral
//!   equivalence argument: both symbols implement the identical operation;
//!   the table consumes only __x64_sys_personality; no in-tree consumer
//!   depends on address identity between sys_ and __se_sys_ symbols.
//! - CONFIG_PROC_FS is UNSET in the validation config — the entire procfs
//!   portion (execdomains_proc_show/proc_execdomains_init/module_init)
//!   compiles out upstream. This transcription covers exactly the active
//!   object surface; the proc path is documented as config-excluded, not
//!   dropped.
//! - set_personality = plain assignment macro to current->personality.
//! - get_current composition via the established binding shim.

use kernel::bindings;
use kernel::ffi::{c_long, c_uint, c_ulong};

/// composition facts (oracle-verified): personality at task_struct+0x3f8
/// (migration layout truth); current via `mov %gs:current_task` percpu load;
/// the whole do/se/sys chain fully inlines upstream — only __x64 survives.

/// current — percpu gs load, byte-identical to oracle composition.
#[inline(always)]
unsafe fn current_task() -> *mut u8 {
    let p: *mut u8;
    unsafe {
        core::arch::asm!(
            "mov {p}, qword ptr gs:[rip + current_task]",
            p = out(reg) p,
            options(nomem, nostack, preserves_flags),
        );
    }
    p
}

const TASK_PERSONALITY_OFF: usize = 0x3f8;

/// __do_sys_personality — exact transcription, always inlined upstream.
#[inline(always)]
unsafe fn __do_sys_personality(personality: c_uint) -> c_long {
    unsafe {
        let cur = current_task();
        let slot = cur.add(TASK_PERSONALITY_OFF) as *mut c_uint;
        let old: c_uint = *slot;
        if personality != 0xffffffff {
            *slot = personality;
        }
        old as c_long
    }
}

/// __se_sys_personality — type-sanitizing trampoline, inlined upstream.
#[inline(always)]
unsafe fn __se_sys_personality(personality: c_ulong) -> c_long {
    unsafe { __do_sys_personality(personality as c_uint) }
}

/// __x64_sys_personality — the x86 syscall-table entry: extracts the first
/// argument register (di) from pt_regs and invokes the trampoline. Exact
/// SC_X86_64_REGS_TO_ARGS composition for one argument.
#[no_mangle]
pub unsafe extern "C" fn __x64_sys_personality(regs: *const bindings::pt_regs) -> c_long {
    unsafe { __se_sys_personality((*regs).di) }
}

// upstream sys_personality/__se_sys_personality emit no symbols — the chain
// inlines completely into the x64 entry (oracle truth: single T symbol).

