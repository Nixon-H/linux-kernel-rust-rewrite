// SPDX-License-Identifier: GPL-2.0
//! Object-verified transcription of Linux 7.3.7 `kernel/entry/common.c`.
//!
//! Configuration: x86-64, `CONFIG_HAVE_GENERIC_TIF_BITS=y`, `CONFIG_RSEQ=n`,
//! `CONFIG_PREEMPTION=y`, `CONFIG_PREEMPT_DYNAMIC=n`, `CONFIG_DEBUG_ENTRY=n`,
//! `CONFIG_CONTEXT_TRACKING_IDLE=y`, `CONFIG_CONTEXT_TRACKING_USER=n`,
//! `CONFIG_UNWIND_USER=y`, `CONFIG_X86_IOPL_IOPERM=n`, `CONFIG_X86_FRED=n`,
//! `CONFIG_COMPAT=n`, `CONFIG_CPU_MITIGATIONS=n`.  Even with mitigations
//! disabled, the object retains the IBPB/static-feature and AMD-divider
//! alternatives exactly as transcribed below.  Lockdep, tracing, KMSAN,
//! livepatch, uprobes, NO_HZ, hrtimer-rearm, and rseq hooks compile out.
//!
//! Object-verified constants: `EXIT_TO_USER_MODE_WORK=0xb37`,
//! `EXIT_TO_USER_MODE_WORK_LOOP=0x337`, resched mask `0x30`, signal mask
//! `0x6`, `TIF_NOTIFY_RESUME=bit0`, `TIF_NEED_FPU_LOAD=bit19`; task offsets
//! flags/thread-info `0`, task flags `0x2c`, task_works `0x628`, unwind info
//! `0x808/0x810/0x828`; pt_regs cs `0x88`, flags `0x90`.

#![allow(dead_code)]
#![allow(missing_docs)]

use kernel::bindings;
use kernel::ffi::c_ulong;

const EXIT_TO_USER_MODE_WORK: c_ulong = 0xb37;
const EXIT_TO_USER_MODE_WORK_LOOP: c_ulong = 0x337;
const TIF_NEED_RESCHED_MASK: c_ulong = 0x30;
const TIF_SIGNAL_MASK: c_ulong = 0x6;
const TIF_NOTIFY_RESUME: c_ulong = 0x1;
const TIF_NEED_FPU_LOAD: c_ulong = 1 << 19;
const PF_IDLE_BYTE_BIT: u8 = 0x2;
const X86_EFLAGS_IF_BYTE1: u8 = 0x2;
const X86_FEATURE_ALWAYS: u32 = 117;
const X86_FEATURE_IBPB: u32 = 250;
const X86_FEATURE_IBPB_EXIT_TO_USER: u32 = 686;
const X86_BUG_DIV0: u32 = 737;

/* Keep the constants visibly tied to the emitted alternative metadata. */
const _: () = assert!(X86_FEATURE_ALWAYS == 3 * 32 + 21);
const _: () = assert!(X86_FEATURE_IBPB_EXIT_TO_USER == 686);
const _: () = assert!(X86_BUG_DIV0 == 22 * 32 + 33);
const _: () = assert!(core::mem::offset_of!(bindings::pt_regs, flags) == 0x90);
const _: () = assert!(core::mem::offset_of!(bindings::task_struct, flags) == 0x2c);
const _: () = assert!(core::mem::offset_of!(bindings::task_struct, task_works) == 0x628);
const _: () = assert!(core::mem::offset_of!(bindings::task_struct, unwind_info) == 0x808);
const _: () = assert!(core::mem::offset_of!(bindings::unwind_task_info, cache) == 0x8);
const _: () = assert!(core::mem::offset_of!(bindings::unwind_task_info, id) == 0x20);

/// SysV-visible byte-sized `irqentry_state_t` representation.
#[repr(C)]
#[derive(Copy, Clone)]
pub struct IrqentryState {
    pub exit_rcu: u8,
}

unsafe extern "C" {
    fn schedule();
    fn task_work_run();
    fn switch_fpu_return();
    fn ct_irq_enter();
    fn ct_irq_exit();
    fn ct_nmi_enter();
    fn ct_nmi_exit();
    fn preempt_schedule_irq();
    fn arch_do_signal_or_restart(regs: *mut bindings::pt_regs);
}

/* The fallback architecture signal hook is weak in the upstream object.  It
 * must stay out of Rust IR so a strong architecture definition interposes it
 * exactly as in C. */
core::arch::global_asm!(
    ".section .text,\"ax\",@progbits",
    ".weak arch_do_signal_or_restart",
    ".type arch_do_signal_or_restart,@function",
    "arch_do_signal_or_restart:",
    "endbr64",
    "ret",
    ".size arch_do_signal_or_restart, .-arch_do_signal_or_restart",
    options(att_syntax),
);

#[inline(always)]
unsafe fn compiler_barrier() {
    unsafe {
        core::arch::asm!("", options(nostack, att_syntax));
    }
}

/// Hide a scalar only from optimizer algebra (the asm emits no instructions).
#[inline(always)]
unsafe fn optimizer_hide_ulong(mut value: c_ulong) -> c_ulong {
    unsafe {
        core::arch::asm!("/* {0} */", inout(reg) value, options(nostack, att_syntax));
    }
    value
}

/// `current` — x86 `this_cpu_read_stable(const_current_task)` composition.
#[inline(always)]
unsafe fn current_task() -> *mut bindings::task_struct {
    let task: *mut bindings::task_struct;
    unsafe {
        core::arch::asm!(
            "movq %gs:const_current_task(%rip), {0}",
            out(reg) task,
            options(nostack, att_syntax),
        );
    }
    task
}

/// `read_thread_flags()` with THREAD_INFO_IN_TASK: first task word.
#[inline(always)]
unsafe fn read_thread_flags(task: *mut bindings::task_struct) -> c_ulong {
    unsafe { core::ptr::read_volatile(task as *const c_ulong) }
}

#[inline(always)]
unsafe fn user_mode(regs: *const bindings::pt_regs) -> bool {
    unsafe { (core::ptr::read((regs as *const u8).add(0x88)) & 0x3) != 0 }
}

#[inline(always)]
unsafe fn regs_irqs_disabled(regs: *const bindings::pt_regs) -> bool {
    unsafe { (core::ptr::read((regs as *const u8).add(0x91)) & X86_EFLAGS_IF_BYTE1) == 0 }
}

#[inline(always)]
unsafe fn local_irq_enable() {
    unsafe {
        core::arch::asm!("sti", options(nostack, att_syntax));
    }
}

#[inline(always)]
unsafe fn local_irq_disable() {
    unsafe {
        core::arch::asm!("cli", options(nostack, att_syntax));
    }
}

/// clear_thread_flag(TIF_NOTIFY_RESUME) — locked bit-zero byte clear.
#[inline(always)]
unsafe fn clear_notify_resume(task: *mut bindings::task_struct) {
    unsafe {
        core::arch::asm!(
            "lock andb $0xfe, ({0})",
            in(reg) task,
            options(nostack, att_syntax),
        );
        compiler_barrier();
    }
}

/// `__exit_to_user_mode_loop` with all compile-time-disabled hooks removed.
#[inline(always)]
unsafe fn exit_to_user_mode_loop_impl(
    regs: *mut bindings::pt_regs,
    mut ti_work: c_ulong,
    task: *mut bindings::task_struct,
) -> c_ulong {
    // No-machine-code barrier: keeps the upstream prepare-mask edge visible
    // to LLVM without altering a single emitted instruction.
    unsafe { compiler_barrier() };
    while ti_work & EXIT_TO_USER_MODE_WORK_LOOP != 0 {
        unsafe { local_irq_enable() };

        if ti_work & TIF_NEED_RESCHED_MASK != 0 {
            unsafe { schedule() };
        }

        if ti_work & TIF_SIGNAL_MASK != 0 {
            unsafe { arch_do_signal_or_restart(regs) };
        }

        if ti_work & TIF_NOTIFY_RESUME != 0 {
            unsafe {
                clear_notify_resume(task);
                if !(*task).task_works.is_null() {
                    task_work_run();
                }
            }
        }

        unsafe { local_irq_disable() };
        ti_work = unsafe { read_thread_flags(task) };
    }
    ti_work
}

/// `exit_to_user_mode_loop` — public out-of-line instance.
///
/// # Safety
///
/// Must be invoked in the upstream exit-to-user context with interrupts
/// disabled and valid user-frame registers.
#[no_mangle]
pub unsafe extern "C" fn exit_to_user_mode_loop(
    regs: *mut bindings::pt_regs,
    ti_work: c_ulong,
) -> c_ulong {
    unsafe {
        let task = current_task();
        exit_to_user_mode_loop_impl(regs, ti_work, task)
    }
}

/// `raw_irqentry_exit_cond_resched` — DEBUG_ENTRY checks compile out.
///
/// The count/need-resched test is an asm-goto composition so the externally
/// visible helper is not inlined into irqentry_exit and the low-dword count
/// test, current-task load, and TIF_NEED_RESCHED bit remain verbatim.
///
/// # Safety
///
/// Invoked only in the upstream irq-exit-to-kernel preemption window.
#[no_mangle]
#[inline(never)]
pub unsafe extern "C" fn raw_irqentry_exit_cond_resched() {
    unsafe {
        core::arch::asm!(
            "cmpl $0, %gs:__preempt_count(%rip)",
            "jne {1}",
            "movq %gs:const_current_task(%rip), %rax",
            "movq (%rax), %rax",
            "testb $0x10, %al",
            "je {1}",
            "jmp {0}",
            label {
                unsafe { preempt_schedule_irq() };
            },
            label {},
            options(nostack, att_syntax),
            clobber_abi("C"),
        );
    }
}

/// `irqentry_enter` — context-tracking-user support is compiled out, so a
/// user entry returns a zero state directly; idle kernel entries use
/// ct_irq_enter and report exit_rcu.
///
/// # Safety
///
/// Must run in the non-instrumentable IRQ entry sequence with valid regs.
#[no_mangle]
#[link_section = ".noinstr.text"]
pub unsafe extern "C" fn irqentry_enter(regs: *mut bindings::pt_regs) -> IrqentryState {
    unsafe {
        if user_mode(regs) {
            return IrqentryState { exit_rcu: 0 };
        }

        let task = current_task();
        let flags_byte = core::ptr::read((task as *const u8).add(0x2c));
        if flags_byte & PF_IDLE_BYTE_BIT != 0 {
            ct_irq_enter();
            return IrqentryState { exit_rcu: 1 };
        }
        IrqentryState { exit_rcu: 0 }
    }
}

/// x86 static-feature/IBPB exit composition.
///
/// This emits the complete `.altinstructions`, `.altinstr_replacement`,
/// `.altinstr_aux`, and `.discard.annotate_data` payload for:
/// - `cpu_feature_enabled(X86_FEATURE_IBPB_EXIT_TO_USER)`
/// - `indirect_branch_prediction_barrier()`
///
/// The static-feature fallback tests capability byte `0x85` of boot_cpu_data
/// (bit 686 -> byte 85, bit mask 0x40).  Numeric-label control flow is
/// internal to this asm block and therefore does not require Rust asm-goto.
#[inline(always)]
unsafe fn arch_ibpb_exit_to_user() {
    unsafe {
        core::arch::asm!(
            /* Active static_cpu_has original instruction: jump to aux. */
            "671:",
            /* Manually encoded PC32 jump: same bytes as jmp, but GNU-style
             * local PC32 relocations rather than LLVM's default PLT32. */
            ".byte 0xe9",
            ".long 661f - . - 4",
            "673:",
            /* yes path: test and conditionally clear the per-cpu byte. */
            "662:",
            "movb %gs:x86_ibpb_exit_to_user(%rip), %al",
            "testb %al, %al",
            "je 663f",
            /* indirect_branch_prediction_barrier oldinstr is empty, padded. */
            "681:",
            ".skip 5, 0x90",
            "683:",
            "movb $0x0, %gs:x86_ibpb_exit_to_user(%rip)",
            "663:",

            /* Alternative 0: X86_FEATURE_ALWAYS -> jmp no. */
            ".pushsection .altinstructions, \"aM\", @progbits, 14",
            ".long 671b - .",
            ".long 674f - .",
            ".4byte 117",
            ".byte 5",
            ".byte 5",
            ".popsection",
            ".pushsection .altinstr_replacement, \"ax\"",
            "912:",
            ".pushsection .discard.annotate_data, \"M\", @progbits, 8",
            ".long 912b - ., 1",
            ".popsection",
            "674:",
            ".byte 0xe9",
            ".long 663b - . - 4",
            "675:",
            ".popsection",

            /* Alternative 1: feature present -> empty yes replacement. */
            ".pushsection .altinstructions, \"aM\", @progbits, 14",
            ".long 671b - .",
            ".long 676f - .",
            ".4byte 686",
            ".byte 5",
            ".byte 0",
            ".popsection",
            ".pushsection .altinstr_replacement, \"ax\"",
            "912:",
            ".pushsection .discard.annotate_data, \"M\", @progbits, 8",
            ".long 912b - ., 1",
            ".popsection",
            "676:",
            "677:",
            ".popsection",

            /* static_cpu_has auxiliary fallback feature test. */
            ".pushsection .altinstr_aux, \"ax\"",
            "661:",
            "912:",
            ".pushsection .discard.annotate_data, \"M\", @progbits, 8",
            ".long 912b - ., 1",
            ".popsection",
            "testb $0x40, boot_cpu_data+0x85(%rip)",
            ".byte 0x0f, 0x85",
            ".long 662b - . - 4",
            ".byte 0xe9",
            ".long 663b - . - 4",
            ".popsection",

            /* Alternative 2: X86_FEATURE_IBPB -> call write_ibpb. */
            ".pushsection .altinstructions, \"aM\", @progbits, 14",
            ".long 681b - .",
            ".long 684f - .",
            ".4byte 250",
            ".byte 5",
            ".byte 5",
            ".popsection",
            ".pushsection .altinstr_replacement, \"ax\"",
            "912:",
            ".pushsection .discard.annotate_data, \"M\", @progbits, 8",
            ".long 912b - ., 1",
            ".popsection",
            "684:",
            "call write_ibpb",
            "685:",
            ".popsection",
            out("rax") _,
            out("rcx") _,
            out("rdx") _,
            options(nostack, att_syntax),
        );
    }
}

/// `unwind_reset_info` exact atomic/cmpxchg composition for CONFIG_UNWIND_USER.
#[inline(always)]
unsafe fn unwind_reset_info(task: *mut bindings::task_struct) {
    unsafe {
        core::arch::asm!(
            "movq 0x808({0}), %rax",
            "test %rax, %rax",
            "je 3f",
            "1:",
            "mov %rax, %rdx",
            "and $1, %edx",
            "jne 3f",
            "lock cmpxchg %rdx, 0x808({0})",
            "jne 1b",
            "movq 0x810({0}), %rax",
            "xor %esi, %esi",
            "movq %rsi, 0x828({0})",
            "test %rax, %rax",
            "je 3f",
            "xor %edx, %edx",
            "xor %ecx, %ecx",
            "movl %edx, 0x8(%rax)",
            "movq 0x810({0}), %rax",
            "movq %rcx, (%rax)",
            "3:",
            in(reg) task,
            out("rax") _,
            out("rcx") _,
            out("rdx") _,
            out("rsi") _,
            options(nostack, att_syntax),
        );
    }
}

/// `amd_clear_divider` alternative payload for X86_BUG_DIV0.
#[inline(always)]
unsafe fn amd_clear_divider() {
    unsafe {
        core::arch::asm!(
            "xor %eax, %eax",
            "mov $0x1, %ecx",
            "mov %eax, %edx",
            "691:",
            ".skip 2, 0x90",
            "693:",
            ".pushsection .altinstructions, \"aM\", @progbits, 14",
            ".long 691b - .",
            ".long 694f - .",
            ".4byte 737",
            ".byte 2",
            ".byte 2",
            ".popsection",
            ".pushsection .altinstr_replacement, \"ax\"",
            "912:",
            ".pushsection .discard.annotate_data, \"M\", @progbits, 8",
            ".long 912b - ., 1",
            ".popsection",
            "694:",
            "div %ecx",
            "695:",
            ".popsection",
            out("rax") _,
            out("rcx") _,
            out("rdx") _,
            options(nostack, att_syntax),
        );
    }
}

/// User-mode interrupt-exit path, inlined into irqentry_exit exactly as the
/// upstream always-inline chain is.  Compile-time empty hooks are documented
/// in the file header and intentionally absent.
#[inline(always)]
unsafe fn irqentry_exit_to_user_mode(regs: *mut bindings::pt_regs) {
    unsafe {
        let task = current_task();
        let mut ti_work = read_thread_flags(task);
        // Preserve the upstream prepare mask as a distinct test.  Without the
        // scalar hide LLVM folds the outer 0xb37 test into the loop's 0x337
        // test because the RSEQ-only bit cannot set in this configuration.
        ti_work = optimizer_hide_ulong(ti_work);

        if ti_work & EXIT_TO_USER_MODE_WORK != 0 {
            ti_work = exit_to_user_mode_loop_impl(regs, ti_work, task);
        }

        if ti_work != 0 && ti_work & TIF_NEED_FPU_LOAD != 0 {
            switch_fpu_return();
        }

        arch_ibpb_exit_to_user();
        unwind_reset_info(task);
        amd_clear_divider();
    }
}

/// `irqentry_exit` — user exit work or kernel RCU/preemption exit.
///
/// # Safety
///
/// Must be the terminal irqentry exit call with valid pt_regs and the state
/// returned by the matching irqentry_enter call.
#[no_mangle]
#[link_section = ".noinstr.text"]
pub unsafe extern "C" fn irqentry_exit(regs: *mut bindings::pt_regs, state: IrqentryState) {
    unsafe {
        if user_mode(regs) {
            irqentry_exit_to_user_mode(regs);
            return;
        }

        let exit_rcu = state.exit_rcu != 0;
        if !regs_irqs_disabled(regs) && !exit_rcu {
            raw_irqentry_exit_cond_resched();
            // Upstream continues into the after-preempt state machine here;
            // keep that edge visible to LLVM (no emitted instructions).
            compiler_barrier();
        }

        /* All lockdep/tracing/hrtimer-rearm hooks compile out here; the two
         * upstream branches therefore reduce to this exact state test. */
        if exit_rcu {
            ct_irq_exit();
        }
    }
}

/// `irqentry_nmi_enter` — hardirq+NMI count entry and context-tracking call.
///
/// # Safety
///
/// Must run in the architecture NMI-entry sequence before instrumented code.
#[no_mangle]
#[link_section = ".noinstr.text"]
pub unsafe extern "C" fn irqentry_nmi_enter(_regs: *mut bindings::pt_regs) -> IrqentryState {
    unsafe {
        core::arch::asm!(
            "addq $0x11000000, %gs:__preempt_count(%rip)",
            options(nostack, att_syntax),
        );
        ct_nmi_enter();
    }
    IrqentryState { exit_rcu: 0 }
}

/// `irqentry_nmi_exit` — ct exit, BUG_ON(!in_nmi()) ud2 composition, and
/// subtraction of NMI_OFFSET+HARDIRQ_OFFSET.
///
/// # Safety
///
/// Must pair with irqentry_nmi_enter in the architecture NMI-exit sequence.
#[no_mangle]
#[link_section = ".noinstr.text"]
pub unsafe extern "C" fn irqentry_nmi_exit(
    _regs: *mut bindings::pt_regs,
    _irq_state: IrqentryState,
) {
    unsafe {
        ct_nmi_exit();
        core::arch::asm!(
            "movslq %gs:__preempt_count(%rip), %rax",
            "test $0xf0000000, %eax",
            "jne 1f",
            "ud2",
            "1:",
            "addq $0xffffffffef000000, %gs:__preempt_count(%rip)",
            out("rax") _,
            options(nostack, att_syntax),
        );
    }
}
