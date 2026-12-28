// SPDX-License-Identifier: GPL-2.0
//! Object-verified transcription of Linux 7.3.7 `kernel/context_tracking.c`.
//!
//! This configuration has CONTEXT_TRACKING=y and CONTEXT_TRACKING_IDLE=y but
//! CONTEXT_TRACKING_USER and all NO_HZ variants unset.  Consequently the user/
//! guest functions, recursion counter, static key, tracepoints, RCU-task enter/
//! exit hooks, irq tick checks, instrumentation, and EQS debug checks all
//! compile away.  Only the idle/NMI/irq nesting machine survives.
//!
//! Object-verified layout and constants:
//! - per-cpu struct context_tracking: state @0 (initial CT_RCU_WATCHING=4),
//!   nesting @8 (initial 1), nmi_nesting @0x10 (initial 1<<62), size 0x18.
//! - ct_state_inc() is `lock xaddl` on the per-cpu state word using the x86
//!   `%gs:this_cpu_off` composition.
//! - ct_irq_enter is exactly a tail jump to ct_nmi_enter; ct_irq_exit is
//!   exactly a tail jump to ct_nmi_exit.  These symbols are consumed by the
//!   already-migrated Rust entry code, so the tail-jump shape is explicit.

#![allow(dead_code)]
#![allow(non_snake_case)]
#![allow(improper_ctypes)]

use core::ffi::c_void;

unsafe extern "C" {
    fn rcu_preempt_deferred_qs(task: *mut c_void);
    // Exact tail-jump wrappers are emitted in assembly below.
    fn ct_irq_enter();
    fn ct_irq_exit();

    // Defined by the per-cpu assembly blob below.
    static context_tracking: u8;
}

const CT_RCU_WATCHING: i32 = 4;
const CT_NESTING_IRQ_NONIDLE: i64 = 1i64 << 62;
const CT_NESTING: usize = 0x8;
const CT_NMI_NESTING: usize = 0x10;

/// this_cpu_ptr(&context_tracking): `%gs:this_cpu_off` plus the per-cpu base.
#[inline(always)]
unsafe fn ct_ptr() -> *mut u8 {
    let off: u64;
    unsafe {
        core::arch::asm!(
            "movq %gs:this_cpu_off(%rip), {out}",
            out = out(reg) off,
            options(nostack, att_syntax),
        );
    }
    unsafe { (&raw const context_tracking as *mut u8).add(off as usize) }
}

/// Read current through x86's `%gs`-based const per-cpu alias.
#[inline(always)]
unsafe fn get_current() -> *mut c_void {
    let out: u64;
    unsafe {
        core::arch::asm!(
            "movq %gs:const_current_task(%rip), {out}",
            out = out(reg) out,
            options(nostack, att_syntax),
        );
    }
    out as *mut c_void
}

/// local_irq_save() — pushf; pop flags; cli.
#[inline(always)]
unsafe fn local_irq_save() -> u64 {
    let flags: u64;
    unsafe {
        core::arch::asm!(
            "pushf",
            "pop {0}",
            "cli",
            out(reg) flags,
            options(att_syntax),
        );
    }
    flags
}

/// local_irq_restore() — sti only when IF (bit 9) was set.
#[inline(always)]
unsafe fn local_irq_restore(flags: u64) {
    unsafe {
        core::arch::asm!(
            "bt $9, {fl:r}",
            "jae 1f",
            "sti",
            "1:",
            fl = in(reg) flags,
            options(att_syntax, nostack),
        );
    }
}

/// ct_state_inc(): the object-verified per-cpu `lock xaddl` composition.
#[inline(never)]
#[link_section = ".noinstr.text"]
unsafe fn ct_state_inc(offset: i32) {
    let value = offset;
    unsafe {
        core::arch::asm!(
            "lock xaddl {value:e}, ({ptr})",
            value = inout(reg) value => _,
            ptr = in(reg) ct_ptr(),
            options(nostack, att_syntax),
        );
    }
}

/// Plain long read of ct->nesting.
#[inline(always)]
unsafe fn ct_nesting(ct: *mut u8) -> i64 {
    unsafe { core::ptr::read_volatile(ct.add(CT_NESTING) as *const i64) }
}

/// Plain long read of ct->nmi_nesting.
#[inline(always)]
unsafe fn ct_nmi_nesting(ct: *mut u8) -> i64 {
    unsafe { core::ptr::read_volatile(ct.add(CT_NMI_NESTING) as *const i64) }
}

/// Plain write of ct->nmi_nesting.
#[inline(always)]
unsafe fn write_nmi_nesting(ct: *mut u8, value: i64) {
    unsafe { core::ptr::write_volatile(ct.add(CT_NMI_NESTING) as *mut i64, value) };
}

/// Plain write of ct->nesting.
#[inline(always)]
unsafe fn write_nesting(ct: *mut u8, value: i64) {
    unsafe { core::ptr::write_volatile(ct.add(CT_NESTING) as *mut i64, value) };
}

/// Plain increment of ct->nesting.
#[inline(always)]
unsafe fn inc_nesting(ct: *mut u8) {
    unsafe {
        core::arch::asm!(
            "incq ({ptr})",
            ptr = in(reg) ct.add(CT_NESTING),
            options(nostack, att_syntax),
        );
    }
}

/// Plain decrement of ct->nesting.
#[inline(always)]
unsafe fn dec_nesting(ct: *mut u8) {
    unsafe {
        core::arch::asm!(
            "decq ({ptr})",
            ptr = in(reg) ct.add(CT_NESTING),
            options(nostack, att_syntax),
        );
    }
}

/// rcu_is_watching_curr_cpu(): CT_RCU_WATCHING bit test of ct->state.
#[inline(always)]
unsafe fn rcu_is_watching_curr_cpu(ct: *mut u8) -> bool {
    unsafe { core::ptr::read_volatile(ct as *const i32) & CT_RCU_WATCHING != 0 }
}

/// ct_kernel_enter_state — oracle composition: plain ct_state_inc(offset).
/// The WARN_ON_ONCE(RCU_EQS_DEBUG) check compiles out in this config;
/// oracle object is exactly the lock-xadd sequence.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn ct_kernel_enter_state(offset: i32) {
    unsafe { ct_state_inc(offset) }
}

/// ct_kernel_exit_state — same composition class, oracle-verified.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn ct_kernel_exit_state(offset: i32) {
    unsafe { ct_state_inc(offset) }
}

/// CONFIG_CONTEXT_TRACKING_IDLE ct_kernel_enter(false, 3), with all empty
/// instrumentation/debug/user hooks elided exactly.
#[inline(never)]
#[link_section = ".noinstr.text"]
unsafe fn ct_kernel_enter_idle() {
    unsafe {
        let ct = ct_ptr();
        if ct_nesting(ct) != 0 {
            inc_nesting(ct);
            return;
        }
        ct_state_inc(CT_RCU_WATCHING - 1);
        write_nesting(ct, 1);
        write_nmi_nesting(ct, CT_NESTING_IRQ_NONIDLE);
    }
}

/// CONFIG_CONTEXT_TRACKING_IDLE ct_kernel_exit(false, 5), with all empty
/// instrumentation/debug/user hooks elided exactly.
#[inline(never)]
#[link_section = ".noinstr.text"]
unsafe fn ct_kernel_exit_idle() {
    unsafe {
        let ct = ct_ptr();
        write_nmi_nesting(ct, 0);
        if ct_nesting(ct) != 1 {
            dec_nesting(ct);
            return;
        }
        rcu_preempt_deferred_qs(get_current());
        write_nesting(ct, 0);
        ct_state_inc(CT_RCU_WATCHING + 1);
    }
}

/// Inform RCU of exit from NMI context.
///
/// # Safety
///
/// Upstream noinstr entry-contract: caller is in NMI/irq context with the
/// architecture-required interrupt state.
#[no_mangle]
#[inline(never)]
#[link_section = ".noinstr.text"]
pub unsafe extern "C" fn ct_nmi_exit() {
    unsafe {
        let ct = ct_ptr();
        let nesting = ct_nmi_nesting(ct);
        if nesting != 1 {
            write_nmi_nesting(ct, nesting.wrapping_sub(2));
            return;
        }
        write_nmi_nesting(ct, 0);
        ct_state_inc(CT_RCU_WATCHING);
    }
}

/// Inform RCU of entry to NMI context.
///
/// # Safety
///
/// Upstream noinstr entry-contract: caller is in NMI/irq context with the
/// architecture-required interrupt state.
#[no_mangle]
#[inline(never)]
#[link_section = ".noinstr.text"]
pub unsafe extern "C" fn ct_nmi_enter() {
    unsafe {
        let ct = ct_ptr();
        let mut incby = 2i64;
        if !rcu_is_watching_curr_cpu(ct) {
            ct_state_inc(CT_RCU_WATCHING);
            incby = 1;
        }
        let new = ct_nmi_nesting(ct).wrapping_add(incby);
        write_nmi_nesting(ct, new);
        core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::SeqCst);
    }
}

/// Inform RCU that the current CPU is entering idle.
///
/// # Safety
///
/// Upstream noinstr idle-entry contract; interrupts are disabled by the caller.
#[no_mangle]
#[link_section = ".noinstr.text"]
pub unsafe extern "C" fn ct_idle_enter() {
    unsafe { ct_kernel_exit_idle() };
}

/// Inform RCU that the current CPU is leaving idle.
///
/// # Safety
///
/// Upstream noinstr idle-exit contract.
#[no_mangle]
#[link_section = ".noinstr.text"]
pub unsafe extern "C" fn ct_idle_exit() {
    unsafe {
        let flags = local_irq_save();
        ct_kernel_enter_idle();
        local_irq_restore(flags);
    }
}

/// Wrapper for ct_irq_enter() where interrupts are enabled.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn ct_irq_enter_irqson() {
    unsafe {
        let flags = local_irq_save();
        ct_irq_enter();
        local_irq_restore(flags);
    }
}

/// Wrapper for ct_irq_exit() where interrupts are enabled.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn ct_irq_exit_irqson() {
    unsafe {
        let flags = local_irq_save();
        ct_irq_exit();
        local_irq_restore(flags);
    }
}

// Exact upstream irq entry/exit tail-jump bodies.  Emitting these two tiny
// functions in assembly is load-bearing: a Rust noreturn-inline-asm body makes
// rustc build a frame and append unreachable code, breaking the tail jump.
core::arch::global_asm!(
    ".section .noinstr.text,\"ax\",@progbits",
    ".globl ct_irq_enter",
    ".type ct_irq_enter,@function",
    "ct_irq_enter:",
    "endbr64",
    "jmp ct_nmi_enter",
    ".size ct_irq_enter, .-ct_irq_enter",
    ".globl ct_irq_exit",
    ".type ct_irq_exit,@function",
    "ct_irq_exit:",
    "endbr64",
    "jmp ct_nmi_exit",
    ".size ct_irq_exit, .-ct_irq_exit",
    ".previous",
    options(att_syntax),
);

// Byte-exact per-cpu initial image: state=4, nesting=1,
// nmi_nesting=CT_NESTING_IRQ_NONIDLE (1<<62).
core::arch::global_asm!(
    ".section .data..percpu,\"aw\"",
    ".balign 16",
    ".globl context_tracking",
    ".type context_tracking,@object",
    "context_tracking:",
    ".long 4",
    ".zero 4",
    ".quad 1",
    ".quad 0x4000000000000000",
    ".size context_tracking, .-context_tracking",
    ".previous",
);

// GPL exports in exact pristine order: context_tracking, ct_idle_enter,
// ct_idle_exit.
core::arch::global_asm!(
    ".section \".export_symbol\",\"a\"",
    "__export_symbol_context_tracking:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad context_tracking",
    "__export_symbol_ct_idle_enter:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad ct_idle_enter",
    "__export_symbol_ct_idle_exit:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad ct_idle_exit",
    ".previous",
);

// Addressable entries in exact reverse order with pristine ordinal names.
core::arch::global_asm!(
    ".section \".discard.addressable\",\"aw\"",
    ".balign 8",
    "__UNIQUE_ID_addressable_ct_idle_exit_364:",
    ".quad ct_idle_exit",
    "__UNIQUE_ID_addressable_ct_idle_enter_363:",
    ".quad ct_idle_enter",
    "__UNIQUE_ID_addressable_context_tracking_355:",
    ".quad context_tracking",
    ".previous",
);
