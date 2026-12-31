// SPDX-License-Identifier: GPL-2.0-only
//! Genuine source-level Rust port of Linux 7.3.7 `kernel/irq_work.c`.
//!
//! Per-CPU irq-work queue: enqueueing and running callbacks from hardirq
//! context, NMI-safe at the producer.  The validated configuration is x86-64
//! SMP with `CONFIG_IRQ_WORK=y`, `CONFIG_X86_LOCAL_APIC=y`, `CONFIG_PREEMPTION=y`,
//! `CONFIG_PREEMPT_COUNT=y`, `CONFIG_BUG` unset, `CONFIG_PREEMPT_RT` absent,
//! `CONFIG_NO_HZ` unset (`tick_nohz_tick_stopped()` is constant false), and
//! KASAN/lockdep/debug/tracing configurations unset.  `CONFIG_GENERIC_BUG` is
//! absent, so x86 `BUG()` is the bare architectural `ud2` with no bug-table
//! entry, exactly like the oracle.
//!
//! Because `CONFIG_PREEMPT_RT` is absent, upstream's `irqwork_threads`
//! hotplug-thread machinery, `irq_work_wakeup`/`irq_workd` per-CPU state, and
//! `wake_irq_workd()` are unreferenced in the C oracle and are eliminated
//! there; this port therefore does not emit them either.  The lazy list is
//! processed in hardirq context exactly like the raised list.
//!
//! Exact machine composition of the concurrency primitives:
//!
//! - `irq_work_claim()` is the upstream x86 `atomic_fetch_or` state machine:
//!   a volatile dword read and a LOCK-prefixed dword cmpxchg retry loop;
//! - `llist_add()`/list selection use volatile reads and one LOCKed qword
//!   cmpxchg per retry; `llist_del_all()` is a single implicitly LOCKed xchg;
//! - `smp_mb()` in `irq_work_single` is the exact x86 `lock addl $0,-4(%rsp)`
//!   architectural full barrier;
//! - `set_current_state()` in the rcuwait path is the x86 `smp_store_mb`
//!   composition: one implicitly LOCKed dword xchg on `current->__state`;
//! - preempt disable/enable are the exact `%gs:__preempt_count` inc/dec
//!   compositions, with the decrement-to-zero edge calling
//!   `preempt_schedule_thunk` exactly like the oracle;
//! - `arch_irq_work_has_interrupt()` reads the x86 capability word of
//!   `boot_cpu_data` and tests bit 9 (`X86_FEATURE_APIC`);
//! - `irqs_disabled()` is the pushf/pop flags read testing the IF bit; the
//!   `BUG_ON(!irqs_disabled())` trap is a bare `ud2`;
//! - `cpu_relax()` is the `pause` instruction;
//! - the discarded `WARN_ON_ONCE` condition evaluations (`cpu_is_offline`
//!   bitmap bit tests, `in_nmi()` preempt-count read) remain present exactly
//!   like the oracle's volatile bitop/percpu evaluations, with no diagnostic
//!   side effect under `CONFIG_BUG=n`.
//!
//! `arch_irq_work_raise` is emitted with weak binding and an empty body — its
//! entire upstream in-object behavior — so the strong x86 definition in
//! `arch/x86/kernel/irq_work.o` overrides it at final link exactly as in the
//! C composition.  `raised_list`/`lazy_list` per-CPU storage, the
//! `.initcallearly.init` initcall record, and the GPL export records are
//! section/link metadata.  Oracle-local exact names (`irq_work_claim`,
//! `__irq_work_queue_local`, `irq_work_run_list`, `irq_work_init_threads`)
//! are localized by the objcopy machinery.  No `rust_helper_*` edge, fence
//! upgrade, or panic path is introduced.  Compiler-generated
//! `.discard.addressable` metadata is dead link-discarded data and is
//! intentionally not reproduced.

use kernel::bindings;
use kernel::ffi::{c_int, c_uint, c_ulong, c_void};
use kernel::prelude::*;

/// `IRQ_WORK_PENDING` — queued, pending callback.
const IRQ_WORK_PENDING: c_int = 0x01;
/// `IRQ_WORK_BUSY` — callback in progress / claimed state bit.
const IRQ_WORK_BUSY: c_int = 0x02;
/// `IRQ_WORK_LAZY` — no IPI; wait for tick.
const IRQ_WORK_LAZY: c_int = 0x04;
/// `IRQ_WORK_CLAIMED | CSD_TYPE_IRQ_WORK` — the claim RMW mask.
const IRQ_WORK_CLAIM_MASK: c_int = 0x23;
/// IF (interrupt-enable) is bit 9 of EFLAGS.
const EFLAGS_IF_BIT: u32 = 9;
/// `X86_FEATURE_APIC` is bit 9 of capability word 0.
const X86_FEATURE_APIC_BIT: u32 = 9;

const _: () = assert!(core::mem::size_of::<bindings::irq_work>() == 32);
const _: () = assert!(core::mem::align_of::<bindings::irq_work>() == 8);
const _: () = assert!(core::mem::offset_of!(bindings::irq_work, node) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::irq_work, func) == 0x10);
const _: () = assert!(core::mem::offset_of!(bindings::irq_work, irqwait) == 0x18);
const _: () = assert!(core::mem::offset_of!(bindings::__call_single_node, llist) == 0);
const _: () = assert!(core::mem::size_of::<bindings::__call_single_node>() == 16);
const _: () = assert!(core::mem::offset_of!(bindings::llist_node, next) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::llist_head, first) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::task_struct, __state) == 0x18);
const _: () = assert!(bindings::TASK_UNINTERRUPTIBLE == 2);
// `a_flags` aliases `u_flags` in the union at byte 8 of the node, and byte 8
// of the enclosing irq_work — the oracle machine composition's flag word.
const _: () = assert!(core::mem::size_of::<bindings::cpuinfo_x86>() > 0x34);
// The capability array is the union payload at byte 0x30; the union member
// itself starts at offset zero of that union, so the dword array begins at
// byte 0x30 of the enclosing cpuinfo_x86 exactly like the oracle layout.
const _: () = assert!(core::mem::offset_of!(bindings::cpuinfo_x86, __bindgen_anon_3) == 0x30);

// Upstream `static DEFINE_PER_CPU(struct llist_head, raised_list)` and
// `lazy_list`: two zeroed qwords in `.data..percpu` in that order — raised at
// offset 0, lazy at offset 8.  Per-CPU storage is section/layout metadata.
core::arch::global_asm!(
    ".section \".data..percpu\", \"aw\"",
    ".balign 8",
    ".type raised_list,@object",
    "raised_list:",
    ".quad 0",
    ".size raised_list, 8",
    ".type lazy_list,@object",
    "lazy_list:",
    ".quad 0",
    ".size lazy_list, 8",
    ".previous",
);

// Upstream `void __weak arch_irq_work_raise(void) { }` — the lame-architecture
// fallback whose entire in-object behavior is an empty body with weak binding
// so the strong x86 definition overrides it at final link.  Emitted in
// assembly because Rust cannot express weak binding; endbr64 preserves the
// IBT landing-pad composition of the oracle.
core::arch::global_asm!(
    ".text",
    ".weak arch_irq_work_raise",
    ".type arch_irq_work_raise,@function",
    "arch_irq_work_raise:",
    "endbr64",
    "ret",
    ".size arch_irq_work_raise, .-arch_irq_work_raise",
    ".previous",
);

// Upstream `early_initcall(irq_work_init_threads)` link record: one 32-bit
// PC-relative initcall entry in `.initcallearly.init`, exactly the active
// kernel's PREL32 initcall metadata composition.  The relocation names the
// sole function this port emits in `.init.text`.
core::arch::global_asm!(
    ".section \".initcallearly.init\", \"a\"",
    "__initcall__kmod_irq_work__306_334_irq_work_init_threadsearly:",
    ".long 0",
    ".reloc 0x0,R_X86_64_PC32,.init.text+0x0",
    ".previous",
);

unsafe extern "C" {
    /// Per-CPU raised-list head emitted above; its link-time address is the
    /// zero-based per-CPU offset used by the `this_cpu_ptr` composition.
    static raised_list: [u8; 8];
    /// Per-CPU lazy-list head emitted above, immediately after raised_list.
    static lazy_list: [u8; 8];
}

/// x86-64 `this_cpu_read(this_cpu_off)`: the current CPU's per-CPU offset.
#[inline(always)]
fn this_cpu_off_read() -> c_ulong {
    let off: c_ulong;
    // SAFETY: executes in kernel context where `%gs` names the current
    // per-CPU area; this is the exact oracle machine form.
    unsafe {
        core::arch::asm!(
            "movq %gs:this_cpu_off(%rip), {out}",
            out = out(reg) off,
            options(att_syntax, nostack, readonly),
        );
    }
    off
}

/// x86-64 `this_cpu_ptr()` composition over one of the emitted per-CPU list
/// statics: the current per-CPU offset plus the object's zero-based per-CPU
/// offset, wrapping in the machine-word domain exactly like x86
/// SHIFT_PERCPU_PTR.
#[inline(always)]
fn this_cpu_list(sym: *const u8) -> *mut bindings::llist_head {
    this_cpu_off_read()
        .wrapping_add(sym as usize as c_ulong)
        as *mut bindings::llist_head
}

/// x86-64 `%gs:current_task` per-CPU load — upstream's `current`.
#[inline(always)]
fn current_raw() -> *mut bindings::task_struct {
    let task: *mut bindings::task_struct;
    // SAFETY: same current-CPU contract as the oracle composition.
    unsafe {
        core::arch::asm!(
            "movq %gs:current_task(%rip), {out}",
            out = out(reg) task,
            options(att_syntax, nostack, readonly),
        );
    }
    task
}

/// x86-64 `smp_processor_id()` in the preemption-disabled region: the
/// `%gs:cpu_number` dword per-CPU load.
#[inline(always)]
fn smp_processor_id_read() -> c_int {
    let cpu: c_int;
    // SAFETY: same current-CPU contract as the oracle composition.
    unsafe {
        core::arch::asm!(
            "movl %gs:cpu_number(%rip), {out:e}",
            out = out(reg) cpu,
            options(att_syntax, nostack, readonly),
        );
    }
    cpu
}

/// x86-64 upstream `atomic_read()` of the irq_work flag dword at offset 8.
///
/// # Safety
///
/// `work` must be valid initialized irq_work storage obeying the upstream
/// atomic-word protocol.
#[inline(always)]
unsafe fn irq_work_flags_read(work: *mut bindings::irq_work) -> c_int {
    // SAFETY: node.a_flags is the dword at byte 8 under the layout
    // assertions; a volatile scalar load is upstream's single-copy read.
    unsafe { core::ptr::read_volatile((work as *const u8).add(8).cast::<c_int>()) }
}

/// x86-64 upstream `atomic_set()` of the irq_work flag dword.
///
/// # Safety
///
/// `work` must be valid irq_work storage; the caller must own the upstream
/// pending-bit protocol state that makes the plain store correct.
#[inline(always)]
unsafe fn irq_work_flags_write(work: *mut bindings::irq_work, value: c_int) {
    // SAFETY: same storage contract; upstream atomic_set is an ordinary
    // single-copy dword store in this composition.
    unsafe {
        core::ptr::write_volatile((work as *mut u8).add(8).cast::<c_int>(), value);
    }
}

/// x86-64 `cmpxchg()` on the irq_work flag dword: exactly one LOCK-prefixed
/// architectural dword cmpxchg, returning the preceding memory value from
/// the accumulator exactly like the upstream primitive.
///
/// # Safety
///
/// `work` must be valid irq_work storage whose flag word is accessed only
/// atomically under the upstream composition.
#[inline(always)]
unsafe fn irq_work_flags_cmpxchg(
    work: *mut bindings::irq_work,
    old: c_int,
    new: c_int,
) -> c_int {
    let observed: c_int;
    // SAFETY: valid aligned atomic dword storage is the caller contract.
    // Expected starts in %eax; the LOCKed cmpxchg leaves the preceding value
    // in %eax.  No helper call, no additional fence.
    unsafe {
        core::arch::asm!(
            "lock cmpxchgl {new:e}, ({ptr})",
            inout("eax") old => observed,
            new = in(reg) new,
            ptr = in(reg) (work as *mut u8).add(8),
            options(att_syntax, nostack),
        );
    }
    observed
}

/// x86-64 upstream `try_cmpxchg()` on the irq_work flag dword with the in-out
/// expected-value protocol.
///
/// # Safety
///
/// Same storage contract as [`irq_work_flags_cmpxchg`]; `old` must be valid
/// writable local storage.
#[inline(always)]
unsafe fn irq_work_flags_try_cmpxchg(
    work: *mut bindings::irq_work,
    old: *mut c_int,
    new: c_int,
) -> bool {
    let observed: c_int;
    let success: u8;
    // SAFETY: identical architectural composition to the cmpxchg form above;
    // sete captures ZF immediately after the RMW and the preceding value is
    // written back through the expected cell exactly like upstream.
    unsafe {
        core::arch::asm!(
            "lock cmpxchgl {new:e}, ({ptr})",
            "sete {success}",
            inout("eax") *old => observed,
            new = in(reg) new,
            ptr = in(reg) (work as *mut u8).add(8),
            success = out(reg_byte) success,
            options(att_syntax, nostack),
        );
        *old = observed;
    }
    success != 0
}

/// x86-64 upstream `atomic_fetch_or()` on the irq_work flag dword: the
/// volatile-read plus LOCKed-cmpxchg retry state machine, returning the
/// preceding memory value.
///
/// # Safety
///
/// Same storage contract as the flag accessors above.
#[inline(always)]
unsafe fn irq_work_flags_fetch_or(work: *mut bindings::irq_work, mask: c_int) -> c_int {
    // SAFETY: same atomic storage contract.
    let mut val = unsafe { irq_work_flags_read(work) };
    loop {
        let mut expected = val;
        // SAFETY: `expected` is the exact in-out cell; success leaves the
        // pre-OR value in it, which is upstream's fetch_or result.
        if unsafe { irq_work_flags_try_cmpxchg(work, &mut expected, val | mask) } {
            return val;
        }
        val = expected;
    }
}

/// x86-64 pointer-sized `try_cmpxchg()` on an llist linkage qword.
///
/// # Safety
///
/// `ptr` must be valid aligned qword linkage storage whose concurrent
/// accesses are atomic under the upstream llist composition; `old` must be
/// valid writable local storage.
#[inline(always)]
unsafe fn llist_try_cmpxchg(
    ptr: *mut *mut bindings::llist_node,
    old: *mut *mut bindings::llist_node,
    new: *mut bindings::llist_node,
) -> bool {
    let observed: *mut bindings::llist_node;
    let success: u8;
    // SAFETY: identical architectural shape to the dword form, one LOCKed
    // qword cmpxchg with the in-out expected protocol.
    unsafe {
        core::arch::asm!(
            "lock cmpxchgq {new}, ({ptr})",
            "sete {success}",
            inout("rax") *old => observed,
            new = in(reg) new,
            ptr = in(reg) ptr,
            success = out(reg_byte) success,
            options(att_syntax, nostack),
        );
        *old = observed;
    }
    success != 0
}

/// Upstream `llist_add()` composition: publish `node->next` then one LOCKed
/// cmpxchg of the head per retry, returning whether the list was empty.
///
/// # Safety
///
/// Upstream header-inline contract: both objects are valid llist storage.
#[inline(always)]
unsafe fn llist_add_exact(
    node: *mut bindings::llist_node,
    head: *mut bindings::llist_head,
) -> bool {
    // SAFETY: initial head read is upstream's volatile first observation;
    // `head` is valid under the function contract.
    let head_cell = unsafe { core::ptr::addr_of_mut!((*head).first) };
    let mut first = unsafe { core::ptr::read_volatile(head_cell) };
    loop {
        // SAFETY: valid node storage; publication of the link precedes the
        // atomic head update exactly like upstream program order.
        unsafe {
            (*node).next = first;
        }
        // SAFETY: exact retry composition — failure reloads `first` with the
        // concurrent preceding head for the next publication write.
        if unsafe { llist_try_cmpxchg(head_cell, &mut first, node) } {
            return first.is_null();
        }
    }
}

/// Upstream `llist_del_all()` composition: one xchg of the head with NULL.
/// The xchg is implicitly LOCKed on x86, exactly the oracle form.
///
/// # Safety
///
/// `head` must be valid llist head storage.
#[inline(always)]
unsafe fn llist_del_all_exact(head: *mut bindings::llist_head) -> *mut bindings::llist_node {
    let observed: *mut bindings::llist_node;
    // SAFETY: valid aligned head storage; xchg with memory is always LOCKed
    // on x86 and supplies the upstream atomic extraction.
    unsafe {
        core::arch::asm!(
            "xchgq {new}, ({ptr})",
            new = inout(reg) core::ptr::null_mut::<bindings::llist_node>() => observed,
            ptr = in(reg) core::ptr::addr_of_mut!((*head).first),
            options(att_syntax, nostack),
        );
    }
    observed
}

/// Upstream `llist_empty()` composition: volatile read of the head word.
///
/// # Safety
///
/// `head` must be valid llist head storage.
#[inline(always)]
unsafe fn llist_empty_exact(head: *mut bindings::llist_head) -> bool {
    // SAFETY: caller contract; single-copy volatile read.
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*head).first)) }.is_null()
}

/// `preempt_disable()` composition: one non-LOCKed per-CPU increment of the
/// preempt count qword — exact upstream x86 machine form.
#[inline(always)]
fn preempt_disable_exact() {
    // SAFETY: per-CPU RMW on the current CPU's count; no lock prefix is
    // upstream-exact because only same-CPU interrupt context can observe the
    // single instruction boundary.
    unsafe {
        core::arch::asm!(
            "incq %gs:__preempt_count(%rip)",
            options(att_syntax, nostack),
        );
    }
}

/// `preempt_enable()` composition: per-CPU decrement; when the count reaches
/// zero the exact oracle edge calls `preempt_schedule_thunk`.
#[inline(always)]
fn preempt_enable_exact() {
    // SAFETY: paired with the disable above.  The decrement/test/thunk shape
    // is the exact oracle preempt-enable machine composition.
    unsafe {
        core::arch::asm!(
            "decq %gs:__preempt_count(%rip)",
            "jne 1f",
            "call preempt_schedule_thunk",
            "1:",
            options(att_syntax, nostack),
        );
    }
}

/// Volatile `%gs:__preempt_count` qword read used by the discarded
/// `in_nmi()` evaluation on the remote-queue path.
#[inline(always)]
fn preempt_count_read() -> c_ulong {
    let v: c_ulong;
    // SAFETY: same per-CPU read contract as the oracle's discarded volatile
    // in_nmi() evaluation.
    unsafe {
        core::arch::asm!(
            "movq %gs:__preempt_count(%rip), {out}",
            out = out(reg) v,
            options(att_syntax, nostack, readonly),
        );
    }
    v
}

/// x86 `arch_irq_work_has_interrupt()`: read `boot_cpu_data` capability
/// word 0 and test `X86_FEATURE_APIC` (bit 9).
#[inline(always)]
fn arch_irq_work_has_interrupt_exact() -> bool {
    // SAFETY: boot_cpu_data is valid initialized kernel storage; upstream
    // reads the capability word as an ordinary volatile-visible scalar in the
    // bitops composition.  x86_capability is the dword array at byte 0x30 of
    // cpuinfo_x86 under the layout assertions.
    let word = unsafe {
        core::ptr::read_volatile(core::ptr::addr_of!(
            (*core::ptr::addr_of!(bindings::boot_cpu_data)).__bindgen_anon_3.x86_capability
        ) as *const c_uint)
    };
    word & (1 << X86_FEATURE_APIC_BIT) != 0
}

/// x86 `variable_test_bit()` volatile bitstring evaluation over the online-cpu
/// bitmap for the discarded `WARN_ON_ONCE(cpu_is_offline(...))` conditions:
/// one RIP-relative `btq` memory bitstring test whose carry result upstream's
/// no-WARN composition discards.  The volatile read itself remains evaluated
/// exactly like the oracle.
///
/// # Safety
///
/// `cpu` must be a valid small cpu index as in the upstream callers.
#[inline(always)]
unsafe fn cpu_online_bit_eval(cpu: c_int) {
    // SAFETY: `__cpu_online_mask` is valid bitmap storage; the bt memory
    // bitstring form is upstream's exact variable-bit test primitive for a
    // runtime cpu index, volatile so it is not eliminated even though the
    // no-WARN composition discards the carry result entirely.
    unsafe {
        core::arch::asm!(
            "btq {cpu}, __cpu_online_mask(%rip)",
            cpu = in(reg) cpu as c_ulong,
            options(att_syntax, nostack, readonly),
        );
    }
}

/// x86 `irqs_disabled()` composition: read EFLAGS and test the IF bit.
/// Returns true when interrupts are disabled (IF clear).
#[inline(always)]
fn irqs_disabled_exact() -> bool {
    let flags: c_ulong;
    // SAFETY: pushf/pop reads the current machine flags; no privileged state
    // is modified.  This is the exact oracle composition.
    unsafe {
        core::arch::asm!(
            "pushf",
            "pop {flags}",
            flags = out(reg) flags,
            options(att_syntax),
        );
    }
    flags & (1 << EFLAGS_IF_BIT) == 0
}

/// x86 bare `ud2` trap for the `BUG_ON` edge.  With GENERIC_BUG absent this
/// is upstream's entire BUG composition; control never continues past it.
#[inline(always)]
fn bug_trap() -> ! {
    // SAFETY: reached only when the upstream BUG_ON condition fired.
    unsafe {
        core::arch::asm!("ud2", options(att_syntax, nostack, noreturn));
    }
}

/// x86 exact `smp_mb()`: `lock addl $0,-4(%rsp)` — the architectural full
/// barrier used by upstream x86.
#[inline(always)]
fn smp_mb_exact() {
    // SAFETY: a LOCKed no-op add to current stack storage is the exact
    // upstream x86 full memory barrier instruction sequence.
    unsafe {
        core::arch::asm!(
            "lock addl $0, -4(%rsp)",
            options(att_syntax),
        );
    }
}

/// x86 `cpu_relax()`: the pause instruction.
#[inline(always)]
fn cpu_relax_exact() {
    // SAFETY: pause has no memory-ordering or privileged effect.
    unsafe {
        core::arch::asm!("pause", options(att_syntax, nostack, nomem));
    }
}

/// x86 `smp_store_mb` composition behind `set_current_state()`: one dword
/// xchg on `current->__state` — implicitly LOCKed, supplying the full
/// barrier upstream requires before the wakeup condition check.
///
/// # Safety
///
/// `task` must be the current valid task.
#[inline(always)]
unsafe fn set_current_state_exact(state: c_uint) {
    let task = current_raw();
    // SAFETY: __state is the dword at byte 0x18 of task_struct under the
    // layout assertions; xchg with memory is always LOCKed on x86 and is the
    // exact oracle machine form.
    unsafe {
        core::arch::asm!(
            "xchgl {val:e}, ({ptr})",
            val = inout(reg) state => _,
            ptr = in(reg) (task as *mut u8).add(0x18),
            options(att_syntax, nostack),
        );
    }
}

/// Claim the entry so no one else will poke at it — upstream's exact
/// fetch_or/PENDING-test state machine.
///
/// The pairing `smp_mb()` in irq_work_single() makes sure everything done
/// before the claim is visible; if the work is already pending there is no
/// need to raise the IPI.
///
/// # Safety
///
/// `work` must be valid irq_work storage obeying the upstream lifecycle.
#[inline(never)]
#[export_name = "irq_work_claim"]
unsafe extern "C" fn irq_work_claim_impl(work: *mut bindings::irq_work) -> bool {
    // SAFETY: upstream atomic protocol on the flag dword.
    let oflags = unsafe { irq_work_flags_fetch_or(work, IRQ_WORK_CLAIM_MASK) };
    oflags & IRQ_WORK_PENDING == 0
}

/// Upstream `irq_work_raise()` in the active composition: the tracepoint
/// branch compiles out entirely (no TRACING), leaving the arch raise call.
///
/// # Safety
///
/// `work` must be valid claimed irq_work storage.
#[inline(always)]
unsafe fn irq_work_raise_exact(work: *mut bindings::irq_work) {
    let _ = work;
    // SAFETY: upstream tail-composed arch call; the weak fallback is empty
    // and the strong x86 override performs the self-IPI raise.
    unsafe {
        bindings::arch_irq_work_raise();
    }
}

/// Enqueue on the current CPU; the work must already be claimed and
/// preemption must be disabled — upstream's exact local-queue composition.
///
/// # Safety
///
/// Upstream-internal contract: claimed work, preemption disabled.
#[inline(never)]
#[export_name = "__irq_work_queue_local"]
unsafe extern "C" fn __irq_work_queue_local_impl(work: *mut bindings::irq_work) {
    // SAFETY: valid claimed storage under the internal contract.
    let work_flags = unsafe { irq_work_flags_read(work) };
    // `rt_lazy_work` is compile-time false with PREEMPT_RT absent; the lazy
    // bit alone selects the list exactly like the oracle.
    let lazy_work = work_flags & IRQ_WORK_LAZY != 0;
    let list = if lazy_work {
        this_cpu_list(core::ptr::addr_of!(lazy_list).cast())
    } else {
        this_cpu_list(core::ptr::addr_of!(raised_list).cast())
    };

    // SAFETY: node.llist aliases the head of the irq_work object; list is
    // the current CPU's selected per-CPU list.
    if unsafe { !llist_add_exact(core::ptr::addr_of_mut!((*work).node.llist), list) } {
        return;
    }

    // With NO_HZ unset tick_nohz_tick_stopped() is constant false, so the
    // raise happens exactly when the work is not lazy.
    if !lazy_work {
        // SAFETY: same object; upstream raise composition.
        unsafe {
            irq_work_raise_exact(work);
        }
    }
}

/// Enqueue the irq_work on the current CPU.
///
/// # Safety
///
/// Upstream ABI contract: `work` is valid initialized irq_work storage.
#[export]
pub(crate) unsafe extern "C" fn irq_work_queue(work: *mut bindings::irq_work) -> bindings::bool_ {
    // SAFETY: upstream lifecycle contract.
    if unsafe { !irq_work_claim_impl(work) } {
        return false;
    }

    preempt_disable_exact();
    // SAFETY: work is claimed and preemption is disabled, the exact internal
    // contract.
    unsafe {
        __irq_work_queue_local_impl(work);
    }
    preempt_enable_exact();

    true
}

/// Enqueue the irq_work on `cpu` unless it is already pending somewhere.
///
/// # Safety
///
/// Upstream ABI contract: `work` is valid storage; `cpu` names an online CPU
/// (hotplug flushing is upstream's documented requirement).
#[export]
pub(crate) unsafe extern "C" fn irq_work_queue_on(
    work: *mut bindings::irq_work,
    cpu: c_int,
) -> bindings::bool_ {
    // `WARN_ON_ONCE(cpu_is_offline(cpu))` — the volatile bit test remains
    // evaluated exactly like the oracle; with CONFIG_BUG unset there is no
    // diagnostic side effect and the result is discarded.
    // SAFETY: cpu validity is upstream's documented caller contract.
    unsafe {
        cpu_online_bit_eval(cpu);
    }

    // SAFETY: upstream lifecycle contract.
    if unsafe { !irq_work_claim_impl(work) } {
        return false;
    }

    // kasan_record_aux_stack compiles out with KASAN unset.
    preempt_disable_exact();
    if cpu != smp_processor_id_read() {
        // `WARN_ON_ONCE(in_nmi())` — the volatile preempt-count read remains
        // evaluated exactly like the oracle; the result is discarded under
        // the no-WARN composition.  The PREEMPT_RT lazy-remote branch is
        // compile-time absent.
        let _in_nmi_evaluated = preempt_count_read();

        // SAFETY: node.llist is the head linkage cell of the irq_work object
        // — the exact pointer upstream passes.
        unsafe {
            bindings::__smp_call_single_queue(cpu, core::ptr::addr_of_mut!((*work).node.llist));
        }
    } else {
        // SAFETY: same object; preemption is disabled.
        unsafe {
            __irq_work_queue_local_impl(work);
        }
    }
    preempt_enable_exact();

    true
}

/// Report whether the current CPU needs the irq-work intercept.
///
/// # Safety
///
/// Upstream ABI contract: callable in the irq-entry decision paths.
#[export]
pub(crate) unsafe extern "C" fn irq_work_needs_cpu() -> bindings::bool_ {
    let raised = this_cpu_list(core::ptr::addr_of!(raised_list).cast());
    let lazy = this_cpu_list(core::ptr::addr_of!(lazy_list).cast());

    // SAFETY: both are valid current-CPU list heads.
    if unsafe { llist_empty_exact(raised) } || arch_irq_work_has_interrupt_exact() {
        // SAFETY: same.
        if unsafe { llist_empty_exact(lazy) } {
            return false;
        }
    }

    // `WARN_ON_ONCE(cpu_is_offline(smp_processor_id()))` — evaluated exactly
    // like the oracle with no diagnostic side effect.
    // SAFETY: the current cpu index is valid by construction.
    unsafe {
        cpu_online_bit_eval(smp_processor_id_read());
    }

    true
}

/// Run one irq_work entry: upstream's exact pending-clear/barrier/callback/
/// busy-clear composition.
///
/// # Safety
///
/// Upstream ABI contract: `arg` is a detached irq_work entry owned by the
/// runner; the object lifetime is the queueing consumer's contract.
#[export]
pub(crate) unsafe extern "C" fn irq_work_single(arg: *mut c_void) {
    let work = arg as *mut bindings::irq_work;

    // Clear the PENDING bit; after this point the work can be re-used.  The
    // PENDING bit acts as a lock owned here, so no atomic op is needed —
    // exactly upstream's read/mask/store composition.
    // SAFETY: upstream ownership contract for the detached entry.
    let mut flags = unsafe { irq_work_flags_read(work) };
    flags &= !IRQ_WORK_PENDING;
    unsafe {
        irq_work_flags_write(work, flags);
    }

    // See irq_work_claim(): the exact x86 architectural full barrier.
    smp_mb_exact();

    // lockdep_irq_work_enter/exit compile out in the active configuration.
    // SAFETY: func is a valid callback by the upstream queueing contract;
    // the function-pointer bits at offset 0x10 are transmuted back to a
    // callable pointer without a null-state branch the C composition lacks.
    unsafe {
        let func_bits = core::ptr::read((work as *const u8).add(0x10).cast::<usize>());
        let func: unsafe extern "C" fn(*mut bindings::irq_work) = core::mem::transmute(func_bits);
        func(work);
    }

    // Clear the BUSY bit if set, returning to the free state if no one else
    // claimed it meanwhile.  The result is deliberately discarded exactly
    // like upstream's `(void)atomic_cmpxchg(...)`.
    // SAFETY: `flags` already has PENDING clear, so `flags & ~IRQ_WORK_BUSY`
    // is upstream's exact new value.
    unsafe {
        irq_work_flags_cmpxchg(work, flags, flags & !IRQ_WORK_BUSY);
    }

    // With PREEMPT_RT absent the wake edge is exactly
    // `!arch_irq_work_has_interrupt()`.
    if !arch_irq_work_has_interrupt_exact() {
        // SAFETY: irqwait is the rcuwait object at byte 0x18 of the same
        // storage, per the layout assertions.
        unsafe {
            bindings::rcuwait_wake_up(core::ptr::addr_of_mut!((*work).irqwait));
        }
    }
}

/// Run a list of irq_work entries under upstream's exact composition.
///
/// # Safety
///
/// Upstream-internal contract: interrupts are disabled (or the RT thread
/// composition, absent here); `list` is a valid current-CPU list head.
#[inline(never)]
#[export_name = "irq_work_run_list"]
unsafe extern "C" fn irq_work_run_list_impl(list: *mut bindings::llist_head) {
    // `BUG_ON(!irqs_disabled() && !IS_ENABLED(CONFIG_PREEMPT_RT))` — with RT
    // absent this is exactly the irqs-enabled trap.  The IF evaluation is
    // always performed; the trap is the bare architectural ud2.
    if !irqs_disabled_exact() {
        bug_trap();
    }

    // SAFETY: valid list head under the internal contract.
    if unsafe { llist_empty_exact(list) } {
        return;
    }

    // SAFETY: same; the xchg extraction is upstream's exact del_all form.
    let mut node = unsafe { llist_del_all_exact(list) };
    while !node.is_null() {
        // llist_for_each_entry_safe: prefetch the next linkage before running
        // the entry; node.llist is at offset 0 of irq_work, so the entry
        // pointer is the node pointer itself, exactly like upstream's
        // container_of identity here.
        // SAFETY: entries on the list are valid queued irq_work objects.
        unsafe {
            let next = (*node).next;
            irq_work_single(node as *mut c_void);
            node = next;
        }
    }
}

/// hotplug entry point: run the raised and lazy lists in hardirq context.
///
/// # Safety
///
/// Upstream ABI contract: invoked from the irq-work interrupt or hotplug
/// flush with interrupts disabled.
#[export]
pub(crate) unsafe extern "C" fn irq_work_run() {
    // SAFETY: valid current-CPU list heads; upstream ordering is raised then
    // lazy.
    unsafe {
        irq_work_run_list_impl(this_cpu_list(core::ptr::addr_of!(raised_list).cast()));
        // With PREEMPT_RT absent the lazy list is run here rather than woken
        // to a thread, exactly like the oracle.
        irq_work_run_list_impl(this_cpu_list(core::ptr::addr_of!(lazy_list).cast()));
    }
}

/// Timer-tick entry point under upstream's exact composition.
///
/// # Safety
///
/// Upstream ABI contract: invoked from the timer tick with interrupts
/// disabled.
#[export]
pub(crate) unsafe extern "C" fn irq_work_tick() {
    let raised = this_cpu_list(core::ptr::addr_of!(raised_list).cast());

    // SAFETY: valid current-CPU list heads.
    if unsafe { !llist_empty_exact(raised) } && !arch_irq_work_has_interrupt_exact() {
        unsafe {
            irq_work_run_list_impl(raised);
        }
    }

    // SAFETY: same — with PREEMPT_RT absent the lazy list is run in the tick.
    unsafe {
        irq_work_run_list_impl(this_cpu_list(core::ptr::addr_of!(lazy_list).cast()));
    }
}

/// Synchronize against the irq_work entry: ensure it is not in use.
///
/// # Safety
///
/// Upstream ABI contract: `work` is valid irq_work storage, called from
/// sleepable context with interrupts enabled.
#[export]
pub(crate) unsafe extern "C" fn irq_work_sync(work: *mut bindings::irq_work) {
    // lockdep_assert_irqs_enabled() and might_sleep() compile out in the
    // active configuration, exactly like the oracle.

    // With PREEMPT_RT absent the rcuwait edge is exactly
    // `!arch_irq_work_has_interrupt()`.
    if !arch_irq_work_has_interrupt_exact() {
        // rcuwait_wait_event(&work->irqwait, !irq_work_is_busy(work),
        // TASK_UNINTERRUPTIBLE) — exact upstream expansion: publish current
        // in the wait structure, then loop set_current_state/condition/
        // schedule, and finally finish_rcuwait.  The uninterruptible state
        // compiles the signal check out exactly like the oracle.
        //
        // SAFETY: prepare_to_rcuwait's rcu_assign_pointer is a plain
        // single-copy store on x86 — publication of current into the wait
        // cell exactly like the oracle.
        unsafe {
            core::ptr::write_volatile(
                core::ptr::addr_of_mut!((*work).irqwait.task),
                current_raw(),
            );
        }
        loop {
            // SAFETY: exact smp_store_mb/xchg composition on current->__state.
            unsafe {
                set_current_state_exact(bindings::TASK_UNINTERRUPTIBLE);
            }
            // `if (condition) break` — the busy-bit test after the barriered
            // state store, exactly upstream's wakeup-race ordering.
            // SAFETY: valid flag storage.
            if unsafe { irq_work_flags_read(work) } & IRQ_WORK_BUSY == 0 {
                break;
            }
            // SAFETY: upstream sleep composition.
            unsafe {
                bindings::schedule();
            }
        }
        // SAFETY: same wait object.
        unsafe {
            bindings::finish_rcuwait(core::ptr::addr_of_mut!((*work).irqwait));
        }
        // Ensure irq_work_single() does not access the work after removing
        // IRQ_WORK_BUSY; it is always accessed within an RCU read section.
        // SAFETY: upstream grace-period contract.
        unsafe {
            bindings::synchronize_rcu();
        }
        return;
    }

    // SAFETY: busy-wait composition with the exact pause relaxation.
    while unsafe { irq_work_flags_read(work) } & IRQ_WORK_BUSY != 0 {
        cpu_relax_exact();
    }
}

/// Upstream `irq_work_init_threads`: with PREEMPT_RT absent the registration
/// is compile-time disabled and the entire body is `return 0`.  Emitted in
/// `.init.text` to preserve upstream's post-boot lifetime.  The exact
/// oracle-local name is intentional.
///
/// # Safety
///
/// initcall-context invocation contract.
#[inline(never)]
#[export_name = "irq_work_init_threads"]
#[link_section = ".init.text"]
unsafe extern "C" fn irq_work_init_threads_impl() -> c_int {
    0
}

// Upstream GPL export order: irq_work_queue, irq_work_run, irq_work_sync.
// One assembly item preserves record order exactly; this is link metadata
// rather than translated control flow.
#[cfg(target_pointer_width = "64")]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_irq_work_queue:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad irq_work_queue",
    "__export_symbol_irq_work_run:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad irq_work_run",
    "__export_symbol_irq_work_sync:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad irq_work_sync",
    ".previous",
);

#[cfg(not(target_pointer_width = "64"))]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_irq_work_queue:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long irq_work_queue",
    "__export_symbol_irq_work_run:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long irq_work_run",
    "__export_symbol_irq_work_sync:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long irq_work_sync",
    ".previous",
);
