// SPDX-License-Identifier: GPL-2.0
//! Object-verified transcription of Linux 7.3.7 `lib/nmi_backtrace.c` (batch F).
//!
//! Verified x86-64 configuration: `arch_trigger_cpumask_backtrace` defined by
//! the arch, `CONFIG_NR_CPUS=2` (small_cpumask_bits compiles to the constant 2;
//! cpumask_empty is the `testb $0x3` composition), `CONFIG_NMI_CHECK_CPU` unset
//! (nmi_backtrace_stall_snap/check are empty inlines),
//! `CONFIG_SOFTLOCKUP_DETECTOR` unset (touch_softlockup_watchdog empty),
//! `CONFIG_SMP=y`, `CONFIG_PREEMPT_COUNT=y`.
//!
//! Object-verified compositions:
//! - get_cpu(): `incq %gs:__preempt_count` then the `%gs:cpu_number` read;
//!   put_cpu(): `decq` + zero-test + preempt_schedule_thunk call.
//! - test_and_set_bit(0, &backtrace_flag): `lock btsq $0` + setc;
//!   clear_bit_unlock: `lock andb $0xfe`; cpumask_clear_cpu: `lock btrq`;
//!   cpumask_test_cpu: plain `btq`.
//! - mdelay(1) = udelay(1000) → __const_udelay(1000*4295 = 0x418958).
//! - pt_regs ip @0x80 for instruction_pointer(regs).
//! - module_param(backtrace_idle, bool, 0644): `__param` record 0x28 bytes
//!   (name@0 mod@8 ops@0x10 perm=0x1a4@0x18 level=0xff@0x1a flags=0@0x1b
//!   arg@0x20), param name in `.rodata`, parmtype-only `.modinfo`.

#![allow(improper_ctypes)]

use kernel::bindings;
use kernel::ffi::{c_char, c_int, c_ulong, c_void};

const NMI_BT_TIMEOUT_SEC: c_int = 10;

unsafe extern "C" {
    fn _printk(fmt: *const c_char, ...);
    fn __printk_cpu_sync_try_get() -> c_int;
    fn __printk_cpu_sync_wait();
    fn __printk_cpu_sync_put();
    fn cpu_in_idle(pc: c_ulong) -> c_int;
    fn show_regs(regs: *mut bindings::pt_regs);
    fn dump_stack();
    fn __const_udelay(xloops: c_ulong);
    fn printk_trigger_flush();
    // referenced from inline assembly only.
    #[allow(dead_code)]
    fn preempt_schedule_thunk();
    fn arch_trigger_cpumask_backtrace(mask: *const c_void, exclude_cpu: c_int);
    static nr_cpu_ids: c_int;
    // asm-emitted object-local data, exact upstream layout:
    static mut backtrace_mask: c_ulong;
    // referenced from inline assembly only.
    #[allow(dead_code)]
    static mut backtrace_flag: c_ulong;
    static mut backtrace_idle: u8;
}

// ---- object-local data instantiation, exact upstream section layout ----
//
//   .bss (0x10 bytes): backtrace_idle @0 (1 byte), backtrace_flag @8
//   .data..read_mostly (8 bytes): backtrace_mask bitmap word, zero
core::arch::global_asm!(
    ".section \".bss\", \"aw\", @nobits",
    ".balign 8",
    "backtrace_idle:",
    ".zero 8",
    ".balign 8",
    "backtrace_flag:",
    ".zero 8",
    ".section \".data..read_mostly\", \"aw\"",
    ".balign 8",
    "backtrace_mask:",
    ".zero 8",
    ".previous",
);

// `__param_str_backtrace_idle` — the module-prefixed parameter name in `.rodata`
// (not the mergeable string section), byte-exact.
core::arch::global_asm!(
    ".section \".rodata\", \"a\"",
    ".balign 16",
    "__param_str_backtrace_idle:",
    ".asciz \"nmi_backtrace.backtrace_idle\"",
    ".previous",
);

// `__param_backtrace_idle` — struct kernel_param in `__param`, 0x28 bytes:
//   name@0 → param string, mod@8 NULL, ops@0x10 → param_ops_bool,
//   perm=0644=0x1a4 @0x18 (u16), level=0xff @0x1a, flags=0 @0x1b, arg@0x20.
core::arch::global_asm!(
    ".section \"__param\", \"a\"",
    ".balign 8",
    "__param_backtrace_idle:",
    ".quad __param_str_backtrace_idle",
    ".quad 0",
    ".quad param_ops_bool",
    ".byte 0xa4, 0x01, 0xff, 0x00, 0x00, 0x00, 0x00, 0x00",
    ".quad backtrace_idle",
    ".previous",
);

unsafe extern "C" {
    // referenced from inline assembly only.
    #[allow(dead_code)]
    static param_ops_bool: c_void;
}

// Mergeable printk format strings in exact pristine order/offsets:
//   skipped-idle @0, plain @0x33, sending @0x4f, timeout @0x79.
// (\001 is the KERN_SOH byte; the level digit follows, exactly as upstream.)
core::arch::global_asm!(
    ".section \".rodata.str1.1\", \"aMS\", @progbits, 1",
    "nbtstr_skip:",
    ".asciz \"\\0014NMI backtrace for cpu %d skipped: idling at %pS\\n\"",
    "nbtstr_plain:",
    ".asciz \"\\0014NMI backtrace for cpu %d\\n\"",
    "nbtstr_sending:",
    ".asciz \"\\0016Sending NMI from CPU %d to CPUs %*pbl:\\n\"",
    "nbtstr_timeout:",
    ".asciz \"\\0014After 10 seconds, these CPUS still haven't responded to the NMI: %*pbl\\n\"",
    ".previous",
);

unsafe extern "C" {
    static nbtstr_skip: c_char;
    static nbtstr_plain: c_char;
    static nbtstr_sending: c_char;
    static nbtstr_timeout: c_char;
}

// Byte-exact pristine `.modinfo` contents as a single concatenated static
// (only the module_param parmtype record — object-verified, 43 bytes):
//   nmi_backtrace.parmtype=backtrace_idle:bool\0
#[used]
#[link_section = ".modinfo"]
static NMI_BACKTRACE_MODINFO: [u8; 0x2b] = {
    let src = b"nmi_backtrace.parmtype=backtrace_idle:bool\0";
    let mut b = [0u8; 0x2b];
    let mut i = 0;
    while i < src.len() {
        b[i] = src[i];
        i += 1;
    }
    b
};

/// `smp_processor_id()` — the x86 `%gs:cpu_number` 32-bit per-cpu read.
#[inline(always)]
unsafe fn smp_processor_id() -> c_int {
    let out: u32;
    // SAFETY: exact read-only per-cpu composition.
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
    // SAFETY: exact x86 native irq-save composition; full compiler barrier.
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

/// x86 native `local_irq_restore()` — sti iff IF (bit 9) was set.
#[inline(always)]
unsafe fn local_irq_restore(flags: c_ulong) {
    if flags & 0x200 != 0 {
        // SAFETY: exact x86 native irq-restore composition.
        unsafe { core::arch::asm!("sti") };
    }
}

/// `get_cpu()` — preempt_disable (preempt-count inc) plus this-cpu read.
#[inline(always)]
unsafe fn get_cpu() -> c_int {
    // SAFETY: exact upstream preempt-count increment composition.
    unsafe {
        core::arch::asm!(
            "incq %gs:__preempt_count(%rip)",
            options(att_syntax),
        );
    }
    // SAFETY: read-only per-cpu access, exact upstream composition.
    unsafe { smp_processor_id() }
}

/// `put_cpu()` — preempt_enable: count dec, schedule thunk iff it reaches zero.
#[inline(always)]
unsafe fn put_cpu() {
    // SAFETY: exact upstream preempt-enable composition.
    unsafe {
        core::arch::asm!(
            "decq %gs:__preempt_count(%rip)",
            "jne 1f",
            "call preempt_schedule_thunk",
            "1:",
            options(att_syntax),
        );
    }
}

/// `test_and_set_bit(0, &backtrace_flag)` — locked bts, returns the old bit.
#[inline(always)]
unsafe fn test_and_set_backtrace_flag() -> bool {
    let was_set: u8;
    // SAFETY: backtrace_flag is object-local storage valid for the bit
    // operation; exact upstream locked-bts composition.
    unsafe {
        core::arch::asm!(
            "lock btsq $0, backtrace_flag(%rip)",
            "setc {out}",
            out = out(reg_byte) was_set,
            options(att_syntax),
        );
    }
    was_set != 0
}

/// `clear_bit_unlock(0, &backtrace_flag)` — the release-ordered byte and.
#[inline(always)]
unsafe fn clear_backtrace_flag_unlock() {
    // SAFETY: as above.
    unsafe {
        core::arch::asm!(
            "lock andb $0xfe, backtrace_flag(%rip)",
            options(att_syntax),
        );
    }
}

/// `cpumask_clear_cpu(cpu, mask)` — locked variable-index bit clear.
#[inline(always)]
unsafe fn cpumask_clear_cpu_bt(cpu: c_int) {
    // SAFETY: cpu is a valid cpu index (< nr_cpu_ids) per upstream contract.
    unsafe {
        core::arch::asm!(
            "lock btrq {cpu}, backtrace_mask(%rip)",
            cpu = in(reg) (cpu as u32) as u64,
            options(att_syntax),
        );
    }
}

/// `cpumask_test_cpu(cpu, mask)` — plain variable-index bit test.
#[inline(always)]
unsafe fn cpumask_test_cpu_bt(cpu: c_int) -> bool {
    let set: u8;
    // SAFETY: cpu is a valid cpu index per upstream contract; plain upstream read.
    unsafe {
        core::arch::asm!(
            "btq {cpu}, backtrace_mask(%rip)",
            "setc {out}",
            cpu = in(reg) (cpu as u32) as u64,
            out = out(reg_byte) set,
            options(att_syntax),
        );
    }
    set != 0
}

/// `cpumask_empty(mask)` — small_const_nbits(2) compile-time two-bit emptiness.
#[inline(always)]
unsafe fn cpumask_empty_bt() -> bool {
    // SAFETY: plain upstream read of the object-local bitmap word.
    (unsafe { core::ptr::read_volatile(&raw const backtrace_mask) } & 0x3) == 0
}

/// Backtrace the current cpu if it is in the mask, upstream `nmi_cpu_backtrace`.
///
/// # Safety
///
/// `regs` must be NULL or valid register state, exactly as upstream; called in
/// NMI context by the arch raise path.
#[no_mangle]
pub unsafe extern "C" fn nmi_cpu_backtrace(regs: *mut bindings::pt_regs) -> bool {
    // SAFETY: read-only per-cpu id read, exact upstream composition.
    let cpu = unsafe { smp_processor_id() };

    // SAFETY: cpu is a valid cpu index; plain upstream bit test.
    if unsafe { cpumask_test_cpu_bt(cpu) } {
        // SAFETY: the cpu-sync get/put protocol follows upstream nesting exactly;
        // `regs` is NULL or valid per the upstream caller contract, and all
        // printk arguments match the upstream format strings.
        unsafe {
            let mut flags = local_irq_save();
            loop {
                if __printk_cpu_sync_try_get() != 0 {
                    break;
                }
                local_irq_restore(flags);
                __printk_cpu_sync_wait();
                flags = local_irq_save();
            }

            let idle = core::ptr::read_volatile(&raw const backtrace_idle);
            if idle == 0 && !regs.is_null() && cpu_in_idle((*regs).ip) != 0 {
                _printk(
                    &raw const nbtstr_skip,
                    cpu,
                    (*regs).ip as c_ulong,
                );
            } else {
                _printk(&raw const nbtstr_plain, cpu);
                if !regs.is_null() {
                    show_regs(regs);
                } else {
                    dump_stack();
                }
            }

            __printk_cpu_sync_put();
            local_irq_restore(flags);
        }
        // SAFETY: cpu is this cpu, a valid index; upstream locked clear.
        unsafe { cpumask_clear_cpu_bt(cpu) };
        return true;
    }

    false
}

// NOKPROBE_SYMBOL(nmi_cpu_backtrace) — the _kprobe_blacklist quad entry.
core::arch::global_asm!(
    ".section \"_kprobe_blacklist\", \"aw\"",
    ".balign 8",
    "_kbl_addr_nmi_cpu_backtrace:",
    ".quad nmi_cpu_backtrace",
    ".previous",
);

/// Trigger a cpumask backtrace via the arch raise path, upstream
/// `nmi_trigger_cpumask_backtrace`.
///
/// # Safety
///
/// `mask` must be a valid cpumask and `raise` a valid arch raise callback.
#[no_mangle]
pub unsafe extern "C" fn nmi_trigger_cpumask_backtrace(
    mask: *const c_void,
    exclude_cpu: c_int,
    raise: unsafe extern "C" fn(mask: *mut c_void),
) {
    // SAFETY: exact upstream preempt-count composition.
    let this_cpu = unsafe { get_cpu() };

    // SAFETY: object-local flag valid for the upstream locked bit op.
    if unsafe { test_and_set_backtrace_flag() } {
        // SAFETY: balances the get_cpu above.
        unsafe { put_cpu() };
        return;
    }

    // SAFETY: `mask` valid per caller; cpumask_copy is the single-word copy
    // (NR_CPUS=2 fits one word) exactly as upstream.
    unsafe {
        let v = core::ptr::read_volatile(mask as *const c_ulong);
        core::ptr::write_volatile(&raw mut backtrace_mask, v);
    }
    if exclude_cpu != -1 {
        // SAFETY: exclude_cpu is a valid cpu per upstream caller contract.
        unsafe { cpumask_clear_cpu_bt(exclude_cpu) };
    }

    // Don't NMI this cpu; dump directly (clears this cpu's bit as a side effect).
    // SAFETY: valid cpu index; plain upstream bit test.
    if unsafe { cpumask_test_cpu_bt(this_cpu) } {
        // SAFETY: NULL regs form is the upstream self-dump path.
        unsafe { nmi_cpu_backtrace(core::ptr::null_mut()) };
    }

    // SAFETY: plain upstream mask-word read.
    if unsafe { !cpumask_empty_bt() } {
        // SAFETY: the mask pointer and cpu count match the upstream %*pbl args.
        unsafe {
            _printk(
                &raw const nbtstr_sending,
                this_cpu,
                nr_cpu_ids,
                &raw const backtrace_mask,
            );
            // nmi_backtrace_stall_snap() is the empty inline in this config.
            raise(&raw mut backtrace_mask as *mut c_void);
        }
    }

    // Wait up to NMI_BT_TIMEOUT_SEC seconds for all CPUs to backtrace.
    let mut i: c_int = 0;
    while i < NMI_BT_TIMEOUT_SEC * 1000 {
        // SAFETY: plain upstream mask-word read.
        if unsafe { cpumask_empty_bt() } {
            break;
        }
        // SAFETY: mdelay(1) is udelay(1000) — x86 __const_udelay with the
        // exact upstream 0x10c7 multiplier composition.
        unsafe { __const_udelay(1000 * 4295) };
        // touch_softlockup_watchdog() is the empty inline in this config.
        i = i.wrapping_add(1);
    }

    // SAFETY: plain upstream mask-word read.
    if unsafe { !cpumask_empty_bt() } {
        // SAFETY: as above for the timeout diagnostic.
        unsafe {
            _printk(&raw const nbtstr_timeout, nr_cpu_ids, &raw const backtrace_mask);
        }
        // nmi_backtrace_stall_check() is the empty inline in this config.
    }

    // SAFETY: exact upstream flush + unlock + preempt balance.
    unsafe {
        printk_trigger_flush();
        clear_backtrace_flag_unlock();
    }
    // SAFETY: balances the get_cpu at function entry.
    unsafe { put_cpu() };
}

/// Backtrace a cpumask through the arch trigger, upstream `cpumask_backtrace`.
///
/// # Safety
///
/// `mask` must be valid, exactly as upstream.
#[no_mangle]
pub unsafe extern "C" fn cpumask_backtrace(mask: *const c_void, exclude_cpu: c_int) {
    // SAFETY: exact upstream forward.
    unsafe { arch_trigger_cpumask_backtrace(mask, exclude_cpu) };
}

// EXPORT_SYMBOL_GPL(cpumask_backtrace): 16-byte record, then the __ADDRESSABLE
// reference, both object-verified.
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_cpumask_backtrace:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad cpumask_backtrace",
    ".previous",
);

core::arch::global_asm!(
    ".section \".discard.addressable\", \"aw\"",
    ".balign 8",
    ".quad cpumask_backtrace",
    ".previous",
);
