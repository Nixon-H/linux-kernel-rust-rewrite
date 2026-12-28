// SPDX-License-Identifier: GPL-2.0-only
//! Object-verified transcription of Linux 7.3.7 `kernel/events/callchain.c`.
//!
//! Performance events callchain code, extracted from core.c:
//!   Copyright (C) 2008 Linutronix GmbH, Thomas Gleixner <tglx@kernel.org>
//!   Copyright (C) 2008-2011 Red Hat, Inc., Ingo Molnar
//!   Copyright (C) 2008-2011 Red Hat, Inc., Peter Zijlstra
//!   Copyright  ©  2009 Paul Mackerras, IBM Corp. <paulus@au1.ibm.com>
//!   (upstream attribution preserved)
//!
//! Config-verified compositions in this build (decoded against pristine
//! callchain.o):
//! - CONFIG_NR_CPUS=2, so small_cpumask_bits is the compile-time constant 2:
//!   every for_each_possible_cpu() scan is the small_const_nbits inline form
//!   over the first u64 word of __cpu_possible_mask masked to bits 0..1, and
//!   the loop bound comparisons fold to the constant 1. nr_cpu_ids itself is
//!   still the extern runtime variable and is only referenced for the
//!   cpu_entries[] allocation extent.
//! - CONFIG_CPUMASK-off-stack irrelevant: cpumask scan reads word 0 directly.
//! - CONFIG_NUMA unset: cpu_to_node(cpu) constant-folds to 0 in kmalloc_node.
//! - CONFIG_SYSCTL is present in the config but the sysctl table registration
//!   evaporates entirely in the pristine object: init_callchain_sysctls is the
//!   empty 7-byte stub (endbr64; xor eax,eax; ret) — no ctl_table rodata, no
//!   register_sysctl_init reference, six_hundred_forty_kb evaporates. Only the
//!   core_initcall record (`.initcall1.init` PREL32) and the __ADDRESSABLE
//!   entry survive. Transcribed exactly as emitted.
//! - CONFIG_UPROBES unset: fixup_uretprobe_trampoline_entries compiles out
//!   entirely (no uprobe references in the object).
//! - CONFIG_BUG unset: WARN_ON_ONCE reduces to pure condition evaluation; the
//!   count < 1 branch logic is retained exactly.
//! - struct callchain_cpus_entries: rcu_head@0 (16 bytes), cpu_entries@0x10.
//! - struct perf_callchain_entry: nr@0 (u64), ip@8; sizeof == 8.
//! - struct perf_callchain_entry_ctx: entry@0, max_stack@8, nr@0xc,
//!   contexts@0x10 (s16), contexts_maxed@0x12.
//! - pt_regs.cs word at +0x88 (user_mode test is cs & 3).
//! - task_struct: mm@0x3c8, flags@0x2c (PF_KTHREAD|PF_USER_WORKER == bits of
//!   the high half-word 0x2040 at +0x2d), stack@0x20.
//! - task_pt_regs = task->stack + THREAD_SIZE - sizeof(struct pt_regs)
//!   = stack + 0x4000 - 0xa8 = stack + 0x3f58 (TOP_OF_KERNEL_STACK_PADDING=0).
//! - preempt_count layout (HAS_SEPARATE_PREEMPT_RESCHED_BITS=y):
//!   NMI_MASK=0xf0000000, HARDIRQ_MASK=0x0f000000, SOFTIRQ_OFFSET=0x100.
//! - GFP_KERNEL=0xcc0, GFP_KERNEL|__GFP_ZERO=0xdc0.
//! - .bss object layout: callchain_cpus_entries@0 (8), pad@8..0xf,
//!   callchain_mutex@0x10 (24 bytes), nr_callchain_events@0x28 (4);
//!   section size 0x2c, alignment 16.
//! - .data..read_mostly object order: max_contexts_per_stack(8)@0 then
//!   max_stack(127)@4 — GCC reordered relative to source; both global.

#![allow(dead_code)]
#![allow(improper_ctypes)]

use core::sync::atomic::{AtomicI32, Ordering};

use kernel::ffi::{c_int, c_uint, c_ulong, c_void};

unsafe extern "C" {
    fn mutex_lock(lock: *mut c_void);
    fn mutex_unlock(lock: *mut c_void);
    fn atomic_dec_and_mutex_lock(cnt: *mut c_void, lock: *mut c_void) -> c_int;
    fn call_rcu(head: *mut c_void, func: Option<unsafe extern "C" fn(*mut c_void)>);
    fn kfree(ptr: *mut c_void);
    fn __kmalloc_noprof(size: c_ulong, flags: c_uint) -> *mut c_void;
    fn __kmalloc_node_noprof(size: c_ulong, flags: c_uint, node: c_int) -> *mut c_void;

    // Weak empty definitions emitted in this object by global_asm below;
    // overridable at vmlinux link time exactly like the C __weak versions.
    fn perf_callchain_kernel(entry: *mut c_void, regs: *mut c_void);
    fn perf_callchain_user(entry: *mut c_void, regs: *mut c_void);

    static nr_cpu_ids: c_uint;
    static __cpu_possible_mask: c_void;

    // Defined by the global_asm blobs in this object.
    static callchain_cpus_entries: c_void;
    static callchain_mutex: c_void;
    static nr_callchain_events: c_void;
    static sysctl_perf_event_max_stack: c_int;
    static sysctl_perf_event_max_contexts_per_stack: c_int;
}

const GFP_KERNEL: c_uint = 0xcc0;
const GFP_KERNEL_ZEROFILL: c_uint = 0xdc0;
const ENOMEM: c_int = 12;
const EINVAL: c_int = 22;
const EOVERFLOW: c_int = 75;

/// PERF_NR_CONTEXTS — normal/softirq/irq/nmi recursion slots.
const PERF_NR_CONTEXTS: usize = 4;
/// small_cpumask_bits with CONFIG_NR_CPUS=2 (NR_CPUS <= BITS_PER_LONG).
const SMALL_CPUMASK_BITS: u32 = 2;
const CPUMASK_LAST_WORD_MASK: u64 = 0x3;

/// struct perf_callchain_entry_ctx exact layout (object-verified).
#[repr(C)]
struct perf_callchain_entry_ctx {
    entry: *mut c_void,
    max_stack: u32,
    nr: u32,
    contexts: i16,
    contexts_maxed: bool,
}

// PERF_CONTEXT_* marker values (uapi sign-extended u64 constants).
const PERF_CONTEXT_KERNEL: u64 = (-128i64) as u64;
const PERF_CONTEXT_USER: u64 = (-512i64) as u64;
const PERF_CONTEXT_USER_DEFERRED: u64 = (-640i64) as u64;

/// Compiler barrier — composition helper for the recursion accessors.
#[inline(always)]
unsafe fn barrier() {
    unsafe {
        core::arch::asm!("", options(att_syntax, nostack, preserves_flags));
    }
}

/// preempt_count() — sign-extended percpu dword read, exact pristine idiom.
#[inline(always)]
unsafe fn preempt_count() -> i64 {
    let pc: i64;
    unsafe {
        core::arch::asm!(
            "movslq %gs:__preempt_count(%rip), {0}",
            out(reg) pc,
            options(att_syntax, nostack, preserves_flags),
        );
    }
    pc
}

/// this_cpu_off — the percpu base offset of the running cpu.
#[inline(always)]
unsafe fn this_cpu_off() -> u64 {
    let off: u64;
    unsafe {
        core::arch::asm!(
            "movq %gs:this_cpu_off(%rip), {0}",
            out(reg) off,
            options(att_syntax, nostack, preserves_flags),
        );
    }
    off
}

/// raw smp_processor_id() — percpu cpu_number read, no debug composition.
#[inline(always)]
unsafe fn smp_processor_id() -> i64 {
    let cpu: i64;
    unsafe {
        core::arch::asm!(
            "movslq %gs:cpu_number(%rip), {0}",
            out(reg) cpu,
            options(att_syntax, nostack, preserves_flags),
        );
    }
    cpu
}

/// const_current_task — percpu current task pointer.
#[inline(always)]
unsafe fn raw_current_task() -> *mut u8 {
    let task: *mut u8;
    unsafe {
        core::arch::asm!(
            "movq %gs:const_current_task(%rip), {0}",
            out(reg) task,
            options(att_syntax, nostack, preserves_flags),
        );
    }
    task
}

/// Address of this cpu's callchain_recursion[4] byte array:
/// this_cpu_off + the link-time percpu offset of callchain_recursion.
/// The lea displacement carries the exact .data..percpu section-relative
/// relocation composition used by the C object.
#[inline(always)]
unsafe fn callchain_recursion_ptr() -> *mut u8 {
    let off = unsafe { this_cpu_off() };
    let ptr: *mut u8;
    unsafe {
        core::arch::asm!(
            "leaq callchain_recursion({0}), {1}",
            in(reg) off,
            out(reg) ptr,
            options(att_syntax, nostack, preserves_flags),
        );
    }
    ptr
}

/// interrupt_context_level() — exact preempt_count bit composition.
#[inline(always)]
unsafe fn interrupt_context_level() -> u8 {
    let pc = unsafe { preempt_count() };
    let mut level: u8 = 0;
    // NMI_MASK = 0xf0000000
    level = level.wrapping_add((pc & 0xf000_0000 != 0) as u8);
    // NMI_MASK | HARDIRQ_MASK = 0xff000000
    level = level.wrapping_add((pc & 0xff00_0000 != 0) as u8);
    // NMI_MASK | HARDIRQ_MASK | SOFTIRQ_OFFSET = 0xff000100
    level = level.wrapping_add((pc & 0xff00_0100 != 0) as u8);
    level
}

/// get_recursion_context() over this cpu's byte array.
#[inline(always)]
unsafe fn get_recursion_context(recursion: *mut u8) -> i32 {
    unsafe {
        let rctx = interrupt_context_level();
        let slot = recursion.add(rctx as usize);
        if core::ptr::read_volatile(slot) != 0 {
            return -1;
        }
        core::ptr::write_volatile(slot, core::ptr::read_volatile(slot).wrapping_add(1));
        barrier();
        rctx as i32
    }
}

/// put_recursion_context() — barrier then byte decrement.
#[inline(always)]
unsafe fn put_recursion_context(recursion: *mut u8, rctx: u8) {
    unsafe {
        barrier();
        let slot = recursion.add(rctx as usize);
        core::ptr::write_volatile(slot, core::ptr::read_volatile(slot).wrapping_sub(1));
    }
}

/// Read the first u64 word of __cpu_possible_mask (cpumask word 0).
#[inline(always)]
unsafe fn cpu_possible_mask_word0() -> u64 {
    unsafe { core::ptr::read_volatile(&raw const __cpu_possible_mask as *const u64) }
}

/// find_next_bit composition for the constant size small_cpumask_bits=2.
/// Returns the bit position or 2 when no further bit is set.
#[inline(always)]
fn find_next_bit2(val: u64, start: u32) -> u32 {
    if start >= SMALL_CPUMASK_BITS {
        return SMALL_CPUMASK_BITS;
    }
    let masked = val & (u64::MAX << start) & CPUMASK_LAST_WORD_MASK;
    if masked != 0 {
        masked.trailing_zeros()
    } else {
        SMALL_CPUMASK_BITS
    }
}

/// perf_callchain_entry__sizeof() — dynamic size from both sysctls.
#[inline(always)]
unsafe fn perf_callchain_entry_sizeof() -> usize {
    unsafe {
        let max_stack = core::ptr::read_volatile(&raw const sysctl_perf_event_max_stack);
        let max_contexts =
            core::ptr::read_volatile(&raw const sysctl_perf_event_max_contexts_per_stack);
        // sizeof(struct perf_callchain_entry) == 8, ip slots are u64.
        // The (max_stack + max_contexts) addition is in the C int domain,
        // then sign-extends into size_t exactly as the pristine cltq.
        let sum = max_stack.wrapping_add(max_contexts);
        (sum as usize).wrapping_mul(8).wrapping_add(8)
    }
}

/// release_callchain_buffers_rcu() — RCU callback freeing the manual
/// per-cpu allocation. rcu_head is at offset 0, so container_of is identity.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn release_callchain_buffers_rcu(head: *mut c_void) {
    unsafe {
        let entries = head;
        // for_each_possible_cpu(cpu): constant-size-2 bit scan of word 0.
        let mut cpu = find_next_bit2(cpu_possible_mask_word0(), 0);
        while cpu < SMALL_CPUMASK_BITS {
            let slot = entries
                .cast::<*mut c_void>()
                .add((0x10 / 8usize).wrapping_add(cpu as usize));
            kfree(core::ptr::read(slot));
            cpu = find_next_bit2(cpu_possible_mask_word0(), cpu.wrapping_add(1));
        }
        kfree(entries);
    }
}

/// release_callchain_buffers() — hand the entries array to RCU.
unsafe fn release_callchain_buffers() {
    unsafe {
        let slot = &raw const callchain_cpus_entries as *mut *mut c_void;
        let entries = core::ptr::read_volatile(slot);
        // RCU_INIT_POINTER(callchain_cpus_entries, NULL) — plain store.
        core::ptr::write_volatile(slot, core::ptr::null_mut());
        call_rcu(entries, Some(release_callchain_buffers_rcu));
    }
}

/// alloc_callchain_buffers() — manual per-cpu allocation for NMI safety.
unsafe fn alloc_callchain_buffers() -> c_int {
    unsafe {
        // offsetof(struct callchain_cpus_entries, cpu_entries[nr_cpu_ids])
        // = 0x10 + nr_cpu_ids * 8.
        let ids = core::ptr::read_volatile(&raw const nr_cpu_ids) as usize;
        let size = (0x10usize).wrapping_add(ids.wrapping_mul(8)) as c_ulong;
        let entries = __kmalloc_noprof(size, GFP_KERNEL_ZEROFILL);
        if entries.is_null() {
            return -(ENOMEM);
        }

        let entry_size = perf_callchain_entry_sizeof().wrapping_mul(PERF_NR_CONTEXTS);

        let mut cpu = find_next_bit2(cpu_possible_mask_word0(), 0);
        while cpu < SMALL_CPUMASK_BITS {
            // kmalloc_node(size, GFP_KERNEL, cpu_to_node(cpu)) — node folds
            // to 0 with CONFIG_NUMA unset; runtime size makes this the
            // noprof node entry point.
            let mem = __kmalloc_node_noprof(entry_size as c_ulong, GFP_KERNEL, 0);
            let slot = entries
                .cast::<*mut c_void>()
                .add((0x10 / 8usize).wrapping_add(cpu as usize));
            core::ptr::write_volatile(slot, mem);
            if mem.is_null() {
                // fail: kfree every per-cpu slot (NULL-tolerant), then the array.
                let mut cpu = find_next_bit2(cpu_possible_mask_word0(), 0);
                while cpu < SMALL_CPUMASK_BITS {
                    let slot = entries
                        .cast::<*mut c_void>()
                        .add((0x10 / 8usize).wrapping_add(cpu as usize));
                    kfree(core::ptr::read(slot));
                    cpu = find_next_bit2(cpu_possible_mask_word0(), cpu.wrapping_add(1));
                }
                kfree(entries);
                return -(ENOMEM);
            }
            cpu = find_next_bit2(cpu_possible_mask_word0(), cpu.wrapping_add(1));
        }

        // rcu_assign_pointer(callchain_cpus_entries, entries) — release
        // store, which is a plain mov on x86.
        let slot = &raw const callchain_cpus_entries as *mut *mut c_void;
        core::ptr::write_volatile(slot, entries);
        0
    }
}

/// get_callchain_buffers() - first user allocates the per-cpu buffers.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn get_callchain_buffers(event_max_stack: c_int) -> c_int {
    unsafe {
        let mut err: c_int = 0;

        mutex_lock(&raw const callchain_mutex as *mut c_void);

        // atomic_inc_return(&nr_callchain_events) — lock xadd composition.
        let cnt = &raw const nr_callchain_events as *mut AtomicI32;
        let count = (*cnt).fetch_add(1, Ordering::SeqCst).wrapping_add(1);
        // CONFIG_BUG unset: WARN_ON_ONCE(count < 1) is the bare condition.
        if count < 1 {
            err = -(EINVAL);
        } else if event_max_stack > core::ptr::read_volatile(&raw const sysctl_perf_event_max_stack)
        {
            // Per-event request above the global cap: distinct error so
            // userspace can tell, taken under the mutex exactly as upstream.
            err = -(EOVERFLOW);
        } else if count == 1 {
            err = alloc_callchain_buffers();
        }

        if err != 0 {
            (*cnt).fetch_sub(1, Ordering::SeqCst);
        }

        mutex_unlock(&raw const callchain_mutex as *mut c_void);

        err
    }
}

/// put_callchain_buffers() - drop the buffers at the last user.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn put_callchain_buffers() {
    unsafe {
        if atomic_dec_and_mutex_lock(
            &raw const nr_callchain_events as *mut c_void,
            &raw const callchain_mutex as *mut c_void,
        ) != 0
        {
            release_callchain_buffers();
            mutex_unlock(&raw const callchain_mutex as *mut c_void);
        }
    }
}

/// get_callchain_entry() - reserve a per-cpu callchain entry slot.
///
/// # Safety
///
/// Upstream kernel internal interface contract; `rctx` must be a valid int.
#[no_mangle]
pub unsafe extern "C" fn get_callchain_entry(rctx: *mut c_int) -> *mut c_void {
    unsafe {
        let recursion = callchain_recursion_ptr();
        let ctx = get_recursion_context(recursion);
        core::ptr::write_volatile(rctx, ctx);
        if ctx == -1 {
            return core::ptr::null_mut();
        }

        // rcu_dereference(callchain_cpus_entries) — volatile load.
        let entries = core::ptr::read_volatile(
            &raw const callchain_cpus_entries as *const *mut c_void
        );
        if entries.is_null() {
            put_recursion_context(recursion, ctx as u8);
            return core::ptr::null_mut();
        }

        let cpu = smp_processor_id();
        let slot = entries
            .cast::<*mut c_void>()
            .add((0x10 / 8usize).wrapping_add(cpu as usize));
        let base = core::ptr::read_volatile(slot);
        // entry = cpu_entries[cpu] + rctx * perf_callchain_entry__sizeof()
        (base as usize).wrapping_add((ctx as usize).wrapping_mul(perf_callchain_entry_sizeof()))
            as *mut c_void
    }
}

/// put_callchain_entry() - release the recursion slot.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn put_callchain_entry(rctx: c_int) {
    unsafe {
        put_recursion_context(callchain_recursion_ptr(), rctx as u8);
    }
}

/// perf_callchain_store_context() — context marker store with the
/// max-contexts cap; the .isra clone composition of the pristine object.
#[inline(never)]
unsafe fn perf_callchain_store_context(ctx: *mut perf_callchain_entry_ctx, ip: u64) -> c_int {
    unsafe {
        let contexts = (*ctx).contexts as i32;
        if contexts < core::ptr::read_volatile(&raw const sysctl_perf_event_max_contexts_per_stack)
        {
            let entry = (*ctx).entry;
            let nr = core::ptr::read_volatile(entry as *const u64);
            core::ptr::write_volatile(entry as *mut u64, nr.wrapping_add(1));
            core::ptr::write_volatile(
                (entry as *mut u64).add(1).add(nr as usize),
                ip,
            );
            (*ctx).contexts = (*ctx).contexts.wrapping_add(1);
            0
        } else {
            (*ctx).contexts_maxed = true;
            -1
        }
    }
}

/// get_perf_callchain() - collect kernel/user callchains into an entry.
///
/// # Safety
///
/// Upstream kernel internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn get_perf_callchain(
    regs: *mut c_void,
    kernel: bool,
    user: bool,
    max_stack: u32,
    crosstask: bool,
    add_mark: bool,
    defer_cookie: u64,
) -> *mut c_void {
    unsafe {
        // crosstask is not supported for user stacks.
        if crosstask && user && !kernel {
            return core::ptr::null_mut();
        }

        let mut rctx: c_int = 0;
        let entry = get_callchain_entry(&raw mut rctx);
        if entry.is_null() {
            return core::ptr::null_mut();
        }

        let mut ctx = perf_callchain_entry_ctx {
            entry,
            max_stack,
            nr: 0,
            contexts: 0,
            contexts_maxed: false,
        };
        // ctx.nr = entry->nr = 0 — the entry count is shared state.
        core::ptr::write_volatile(entry as *mut u64, 0);

        let mut regs = regs;
        if kernel && !user_mode(regs) {
            if add_mark {
                perf_callchain_store_context(&raw mut ctx, PERF_CONTEXT_KERNEL);
            }
            perf_callchain_kernel((&raw mut ctx).cast::<c_void>(), regs);
        }

        'exit_put: {
            if user && !crosstask {
                if !user_mode(regs) {
                    if !is_user_task(raw_current_task()) {
                        break 'exit_put;
                    }
                    regs = task_pt_regs(raw_current_task());
                }

                if defer_cookie != 0 {
                    // Foretell the coming PERF_RECORD_CALLCHAIN_DEFERRED and
                    // append the cookie after the marker.
                    perf_callchain_store_context(&raw mut ctx, PERF_CONTEXT_USER_DEFERRED);
                    perf_callchain_store_context(&raw mut ctx, defer_cookie);
                    break 'exit_put;
                }

                if add_mark {
                    perf_callchain_store_context(&raw mut ctx, PERF_CONTEXT_USER);
                }

                perf_callchain_user((&raw mut ctx).cast::<c_void>(), regs);
                // CONFIG_UPROBES unset: fixup_uretprobe_trampoline_entries
                // compiles out entirely.
            }
        }

        put_callchain_entry(rctx);

        entry
    }
}

/// user_mode(regs) — cs bottom two bits; cs word at pt_regs+0x88.
#[inline(always)]
unsafe fn user_mode(regs: *mut c_void) -> bool {
    unsafe { (core::ptr::read_volatile((regs as *const u8).add(0x88) as *const u16) & 3) != 0 }
}

/// is_user_task(task) — task->mm at +0x3c8 must be non-null and the
/// PF_KTHREAD|PF_USER_WORKER mask (0x204000) must be clear in flags at +0x2c.
#[inline(always)]
unsafe fn is_user_task(task: *mut u8) -> bool {
    unsafe {
        let mm = core::ptr::read_volatile(task.add(0x3c8) as *const *mut c_void);
        if mm.is_null() {
            return false;
        }
        let flags = core::ptr::read_volatile(task.add(0x2c) as *const u32);
        flags & 0x20_4000 == 0
    }
}

/// task_pt_regs(task) — top-of-kernel-stack pt_regs:
/// task->stack (+0x20) + THREAD_SIZE(0x4000) - sizeof(struct pt_regs)(0xa8).
#[inline(always)]
unsafe fn task_pt_regs(task: *mut u8) -> *mut c_void {
    unsafe {
        let stack = core::ptr::read_volatile(task.add(0x20) as *const *mut u8);
        stack.add(0x3f58) as *mut c_void
    }
}

/// init_callchain_sysctls() — empty init stub. The entire sysctl machinery
/// (ctl_table array, perf_event_max_stack_handler, register_sysctl_init,
/// six_hundred_forty_kb) compiles out of the pristine object; only the
/// core_initcall record survives.
///
/// # Safety
///
/// initcall context only.
#[link_section = ".init.text"]
unsafe extern "C" fn init_callchain_sysctls_impl() -> c_int {
    0
}

// File-local ELF alias carrying the exact upstream static name.  The Rust
// implementation remains local/mangled, matching the pristine object's
// binding and keeping init references section-relative exactly as in C.
core::arch::global_asm!(
    ".type init_callchain_sysctls,@function",
    ".set init_callchain_sysctls, {init_callchain_sysctls_impl}",
    init_callchain_sysctls_impl = sym init_callchain_sysctls_impl,
);

// The two __weak hooks: empty 5-byte stubs (endbr64; ret), globally visible
// with weak binding exactly like the C emission, overridable by the arch
// implementations at vmlinux link time.
core::arch::global_asm!(
    ".text",
    ".weak perf_callchain_kernel",
    ".type perf_callchain_kernel,@function",
    "perf_callchain_kernel:",
    "endbr64",
    "ret",
    ".size perf_callchain_kernel, .-perf_callchain_kernel",
    ".weak perf_callchain_user",
    ".type perf_callchain_user,@function",
    "perf_callchain_user:",
    "endbr64",
    "ret",
    ".size perf_callchain_user, .-perf_callchain_user",
);

// Empty .data section — GCC emits one even with no content; a label-less
// zero-length blob reproduces the section in the inventory exactly.
core::arch::global_asm!(
    ".section .data,\"aw\"",
    ".previous",
);

// .data..read_mostly — object-verified order: max_contexts_per_stack(8)@0,
// max_stack(127)@4; both global, section alignment 4.
core::arch::global_asm!(
    ".section .data..read_mostly,\"aw\"",
    ".balign 4",
    ".globl sysctl_perf_event_max_contexts_per_stack",
    ".type sysctl_perf_event_max_contexts_per_stack,@object",
    "sysctl_perf_event_max_contexts_per_stack:",
    ".long 8",
    ".size sysctl_perf_event_max_contexts_per_stack, 4",
    ".globl sysctl_perf_event_max_stack",
    ".type sysctl_perf_event_max_stack,@object",
    "sysctl_perf_event_max_stack:",
    ".long 127",
    ".size sysctl_perf_event_max_stack, 4",
    ".previous",
);

// .data..percpu — the four zeroed recursion bytes, section alignment 1.
core::arch::global_asm!(
    ".section .data..percpu,\"aw\"",
    "callchain_recursion:",
    ".zero 4",
    ".previous",
);

// .bss — object-verified layout: callchain_cpus_entries@0 (8 bytes),
// padding@8..0xf, callchain_mutex@0x10 (24 bytes), nr_callchain_events@0x28
// (4 bytes); section size 0x2c, alignment 16.
core::arch::global_asm!(
    ".section .bss,\"aw\",@nobits",
    ".balign 16",
    "callchain_cpus_entries:",
    ".zero 8",
    ".zero 8",
    "callchain_mutex:",
    ".zero 24",
    "nr_callchain_events:",
    ".zero 4",
    ".previous",
);

// core_initcall(init_callchain_sysctls): level-1 PREL32 record.
core::arch::global_asm!(
    ".section \".initcall1.init\", \"a\"",
    "__initcall__kmod_callchain__464_329_init_callchain_sysctls1:",
    ".long init_callchain_sysctls - .",
    ".previous",
);

// __ADDRESSABLE entry for the init function.
core::arch::global_asm!(
    ".section \".discard.addressable\", \"aw\"",
    ".balign 8",
    "__UNIQUE_ID_addressable_init_callchain_sysctls_465:",
    ".quad init_callchain_sysctls",
    ".previous",
);
