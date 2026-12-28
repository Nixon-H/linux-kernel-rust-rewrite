// SPDX-License-Identifier: GPL-2.0
//! Object-verified transcription of Linux 7.3.7 `lib/dump_stack.c` (batch F).
//!
//! Verified x86-64 configuration: `CONFIG_MULTIUSER` unset (`__kuid_val`
//! constant-folds to 0), `CONFIG_USER_NS` unset, `CONFIG_KEXEC_CORE` unset
//! (`kexec_crash_loaded()` is the inline constant 0, so the conditional string
//! is the shared empty string), `CONFIG_STACKTRACE_BUILD_ID` unset
//! (BUILD_ID_FMT `"%s"`, BUILD_ID_VAL `""`), `CONFIG_SCHED_CLASS_EXT` unset
//! (`print_scx_info` is the empty inline), `CONFIG_SMP=y`.
//!
//! Object-verified compositions:
//! - `current` is the x86 `%gs:const_current_task` per-cpu read;
//!   `raw_smp_processor_id()` is the `%gs:cpu_number` 32-bit per-cpu read.
//! - task offsets: pid @0x448, comm @0x598 (bindgen-derived, object-checked).
//! - init_uts_ns offsets: release @+0x82, version @+0xc3 (new_utsname rows of
//!   0x41 bytes; uts_namespace is opaque in bindgen, raw offsets used).
//! - printk variadic argument layout: 5 register varargs + 7 stack pushes in
//!   reverse order; x86-64 `va_list` spill composition in set_arch_desc.
//! - local_irq_save/restore are the x86 native pushf/pop/cli and IF-bit sti
//!   compositions inlined (not the out-of-line helpers).
//! - dump_stack_lvl/dump_stack land in `.text.unlikely` exactly as upstream.

#![allow(improper_ctypes)]

use core::ffi::VaList;
use kernel::bindings;
use kernel::ffi::{c_char, c_int, c_ulong, c_void};

unsafe extern "C" {
    fn preempt_model_str() -> *const c_char;
    fn strcspn(s: *const c_char, reject: *const c_char) -> c_ulong;
    fn print_tainted() -> *const c_char;
    fn print_tainted_verbose() -> *const c_char;
    fn get_taint() -> c_ulong;
    fn _printk(fmt: *const c_char, ...);
    fn print_worker_info(log_lvl: *const c_char, task: *mut bindings::task_struct);
    fn print_stop_info(log_lvl: *const c_char, task: *mut bindings::task_struct);
    fn show_stack(
        task: *mut bindings::task_struct,
        sp: *mut c_ulong,
        log_lvl: *const c_char,
    );
    fn panic_on_this_cpu() -> c_int;
    fn __printk_cpu_sync_try_get() -> c_int;
    fn __printk_cpu_sync_wait();
    fn __printk_cpu_sync_put();
    #[link_name = "vsnprintf"]
    fn kernel_vsnprintf(buf: *mut c_char, size: usize, fmt: *const c_char, args: VaList<'_>) -> c_int;
    static init_uts_ns: c_void;
}

/// Upstream `static char dump_stack_arch_desc_str[128]` — `.bss`, object-aligned 32.
#[repr(C, align(32))]
struct DumpStackArchDesc([u8; 128]);

#[allow(non_upper_case_globals)]
#[export_name = "dump_stack_arch_desc_str"]
static mut dump_stack_arch_desc_str: DumpStackArchDesc = DumpStackArchDesc([0; 128]);

// Mergeable string pool emitted in exact pristine order/offsets:
//   " "@0, main fmt @2, "" @0x3c, "%s%s\n" @0x3d, "%sHardware name: %s\n" @0x43
// (`\n` in the C sources is the newline byte; GAS `\n` emits it identically).
// References assemble to the same section+offset relocation shape as pristine.
core::arch::global_asm!(
    ".section \".rodata.str1.1\", \"aMS\", @progbits, 1",
    "dsstr_space:",
    ".asciz \" \"",
    "dsstr_fmt_main:",
    ".asciz \"%sCPU: %d UID: %u PID: %d Comm: %.20s %s%s %s %.*s %s %s\\n\"",
    "dsstr_empty:",
    ".asciz \"\"",
    "dsstr_fmt_tainted:",
    ".asciz \"%s%s\\n\"",
    "dsstr_fmt_hw:",
    ".asciz \"%sHardware name: %s\\n\"",
    ".previous",
);

unsafe extern "C" {
    static dsstr_space: c_char;
    static dsstr_fmt_main: c_char;
    static dsstr_empty: c_char;
    static dsstr_fmt_tainted: c_char;
    static dsstr_fmt_hw: c_char;
}

/// Read the current task through the x86 `%gs`-based const per-cpu alias.
#[inline(always)]
unsafe fn get_current() -> *mut bindings::task_struct {
    let out: u64;
    // SAFETY: exact non-volatile per-cpu current-task read composition used by x86.
    unsafe {
        core::arch::asm!(
            "movq %gs:const_current_task(%rip), {out}",
            out = out(reg) out,
            options(nostack, att_syntax),
        );
    }
    out as *mut bindings::task_struct
}

/// `raw_smp_processor_id()` — the x86 `%gs:cpu_number` 32-bit per-cpu read.
#[inline(always)]
unsafe fn raw_smp_processor_id() -> c_int {
    let out: u32;
    // SAFETY: exact per-cpu cpu-number read composition; read-only.
    unsafe {
        core::arch::asm!(
            "movl %gs:cpu_number(%rip), {out:e}",
            out = out(reg) out,
            options(nostack, att_syntax),
        );
    }
    out as c_int
}

/// x86 native `local_irq_save()` — pushf/pop flags then cli, inlined.
#[inline(always)]
unsafe fn local_irq_save() -> c_ulong {
    let flags: c_ulong;
    // SAFETY: exact x86 native irq-save composition. This is a full compiler
    // barrier (no `options`), matching the locking primitive's ordering.
    unsafe {
        core::arch::asm!(
            "pushf",
            "pop {}",
            "cli",
            out(reg) flags,
        );
    }
    flags
}

/// x86 native `local_irq_restore()` — re-enable interrupts iff IF (bit 9, 0x200)
/// was set in the saved flags.
#[inline(always)]
unsafe fn local_irq_restore(flags: c_ulong) {
    if flags & 0x200 != 0 {
        // SAFETY: exact x86 native irq-restore composition.
        unsafe { core::arch::asm!("sti") };
    }
}

/// Set the arch-specific string shown with task dumps, upstream
/// `void __init dump_stack_set_arch_desc(const char *fmt, ...)`.
///
/// # Safety
///
/// `fmt` must be a valid printf format string and the variadic arguments must
/// match it.  __init context, exactly as upstream.
#[no_mangle]
#[link_section = ".init.text"]
pub unsafe extern "C" fn dump_stack_set_arch_desc(fmt: *const c_char, args: ...) {
    // SAFETY: `fmt` and the variadic cursor follow the upstream caller contract;
    // the destination is the full 128-byte arch-desc buffer.  x86-64 va_end is
    // a no-op exactly as upstream.
    unsafe {
        kernel_vsnprintf(
            core::ptr::addr_of_mut!(dump_stack_arch_desc_str) as *mut c_char,
            128,
            fmt,
            args,
        );
    }
}

/// Print the generic debug info for dump_stack(), upstream `dump_stack_print_info`.
///
/// # Safety
///
/// `log_lvl` must be a valid printk-level string, exactly as upstream.
#[no_mangle]
pub unsafe extern "C" fn dump_stack_print_info(log_lvl: *const c_char) {
    // SAFETY: all extern reads/calls follow the upstream compositions; the
    // printk variadic arguments match the upstream format string exactly.
    unsafe {
        let preempt_str = preempt_model_str();
        // init_utsname()->version is init_uts_ns + 0xc3; ->release is +0x82.
        let version = (&raw const init_uts_ns as *const c_char).add(0xc3);
        let release = (&raw const init_uts_ns as *const c_char).add(0x82);
        let len = strcspn(version, &raw const dsstr_space) as c_int;
        let tainted = print_tainted();

        let current = get_current();
        // __kuid_val() constant-folds to 0 with CONFIG_MULTIUSER unset.
        let uid: c_int = 0;
        let cpu = raw_smp_processor_id();
        let pid = (*current).pid;
        let comm = core::ptr::addr_of!((*current).comm) as *const c_char;

        // kexec_crash_loaded() is compile-time 0 and CONFIG_STACKTRACE_BUILD_ID
        // is unset — both conditional strings are the shared empty string.
        let empty = &raw const dsstr_empty;

        _printk(
            &raw const dsstr_fmt_main,
            log_lvl,
            cpu,
            uid,
            pid,
            comm,
            empty,
            tainted,
            release,
            len,
            version,
            preempt_str,
            empty,
        );

        if get_taint() != 0 {
            _printk(
                &raw const dsstr_fmt_tainted,
                log_lvl,
                print_tainted_verbose(),
            );
        }

        if *(core::ptr::addr_of_mut!(dump_stack_arch_desc_str) as *const u8) != 0 {
            _printk(
                &raw const dsstr_fmt_hw,
                log_lvl,
                core::ptr::addr_of_mut!(dump_stack_arch_desc_str) as *const c_char,
            );
        }

        print_worker_info(log_lvl, current);
        print_stop_info(log_lvl, current);
        // print_scx_info() is the empty inline with CONFIG_SCHED_CLASS_EXT unset.
    }
}

/// Print the generic debug info for show_regs(), upstream `show_regs_print_info`.
///
/// # Safety
///
/// `log_lvl` must be a valid printk-level string, exactly as upstream.
#[no_mangle]
pub unsafe extern "C" fn show_regs_print_info(log_lvl: *const c_char) {
    // SAFETY: exact forward to the dump-stack printer.
    unsafe { dump_stack_print_info(log_lvl) };
}

/// Dump the current task information and stack trace, upstream `dump_stack_lvl`.
///
/// # Safety
///
/// `log_lvl` must be a valid printk-level string, exactly as upstream.
#[no_mangle]
#[link_section = ".text.unlikely"]
pub unsafe extern "C" fn dump_stack_lvl(log_lvl: *const c_char) {
    // SAFETY: the cpu-sync get/put protocol and irq save/restore follow the
    // upstream nesting rules exactly; `flags` carries the successful iteration's
    // saved interrupt state into the final restore.
    unsafe {
        let in_panic = panic_on_this_cpu() != 0;
        let mut flags: c_ulong = 0;

        if !in_panic {
            loop {
                flags = local_irq_save();
                if __printk_cpu_sync_try_get() != 0 {
                    break;
                }
                local_irq_restore(flags);
                __printk_cpu_sync_wait();
            }
        }

        dump_stack_print_info(log_lvl);
        show_stack(core::ptr::null_mut(), core::ptr::null_mut(), log_lvl);

        if !in_panic {
            __printk_cpu_sync_put();
            local_irq_restore(flags);
        }
    }
}

/// Dump the current task information and stack trace, upstream `dump_stack`.
///
/// # Safety
///
/// Same contract as upstream — callable from any context that may dump.
#[no_mangle]
#[link_section = ".text.unlikely"]
pub unsafe extern "C" fn dump_stack() {
    // SAFETY: KERN_DEFAULT is the empty string.
    unsafe { dump_stack_lvl(&raw const dsstr_empty) };
}

// EXPORT_SYMBOL(dump_stack_lvl) / EXPORT_SYMBOL(dump_stack): 16-byte records
// (empty license, empty namespace) in forward declaration order, then the
// `__ADDRESSABLE` references in reverse order, both object-verified.
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_dump_stack_lvl:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad dump_stack_lvl",
    "__export_symbol_dump_stack:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad dump_stack",
    ".previous",
);

core::arch::global_asm!(
    ".section \".discard.addressable\", \"aw\"",
    ".balign 8",
    ".quad dump_stack",
    ".quad dump_stack_lvl",
    ".previous",
);
