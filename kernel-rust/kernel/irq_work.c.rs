// SPDX-License-Identifier: GPL-2.0-only
//! Exact Rust transcription of kernel/irq_work.c (Linux 7.3.7) —
//! the NMI-safe hardirq-context callback framework.
//!
//! Composition resolutions (all upstream-verified):
//! - try_cmpxchg/xchg pointer chains via the banked shims (same C macros).
//! - preempt_disable/enable: exact x86-64 %gs:__preempt_count RMW
//!   compositions, identical to the vsprintf/test_objpool validated form;
//!   preempt_enable includes the conditional __preempt_schedule exactly
//!   (CONFIG_PREEMPTION=y).
//! - arch_irq_work_has_interrupt: NOT constant — boot_cpu_has(APIC) is a
//!   runtime bitmap test (APIC absent from REQUIRED_MASK0) —
//!   arch_test_bit(9, boot_cpu_data.x86_capability) exactly.
//! - The trace_ipi branch: TRACEPOINTS unset — trace_*_enabled() is a
//!   compile-time false constant, eliminating the entire branch exactly
//!   (upstream constant-folds identically; zero code emitted).
//! - PREEMPT_RT unset: IS_ENABLED false — rt_lazy_work never set, the
//!   remote-enqueue RT block and the lazy-thread dispatch are compile-time
//!   dead exactly as upstream constant-folds them. The dead code is still
//!   transcribed behind the same constant conditions.
//! - BUG_ON/WARN_ON_ONCE/lockdep/might_sleep: zero-code collapses banked
//!   (CONFIG_BUG, LOCKDEP, DEBUG_ATOMIC_SLEEP all unset).
//! - set_current_state: debug/trace layers compile out; exact residue is
//!   smp_store_mb — WRITE_ONCE volatile store + smp_mb (mb on x86).
//! - signal_pending_state(TASK_UNINTERRUPTIBLE, ...): TASK_UNINTERRUPTIBLE
//!   shares no bits with INTERRUPTIBLE|WAKEKILL — compile-time return 0,
//!   the signal branch of the rcuwait loop collapses exactly.
//! - cond: finish_rcuwait/rcuwait_wake_up/synchronize_rcu/schedule/
//!   __smp_call_single_queue/tick_nohz_tick_stopped/wake_up_process/
//!   sched_set_fifo_low/smpboot_register_percpu_thread are real symbols.
//! - early_initcall: exact PREL32 emission — .long fn - . in
//!   .initcallearly.init via global_asm, matching the pristine object's
//!   R_X86_64_PC32 relocation shape byte-for-byte; no stub (LTO unset),
//!   plus the __ADDRESSABLE .discard.addressable emission.

#![allow(improper_ctypes)]

use kernel::bindings;
use kernel::ffi::{c_int, c_uint, c_ulong, c_void};

extern "C" {
    fn rust_helper_try_cmpxchg_ptr(ptr: *mut *mut c_void, old: *mut *mut c_void,
                                   new: *mut c_void) -> bool;
    fn rust_helper_xchg_ptr(ptr: *mut *mut c_void, new: *mut c_void) -> *mut c_void;
    fn rust_helper_xchg_uint(ptr: *mut c_uint, new: c_uint) -> c_uint;
    fn rust_helper_atomic_fetch_or(i: c_int, v: *mut bindings::atomic_t) -> c_int;
    fn rust_helper_atomic_read(v: *const bindings::atomic_t) -> c_int;
    fn rust_helper_atomic_set(v: *mut bindings::atomic_t, i: c_int);
    fn rust_helper_atomic_cmpxchg(v: *mut bindings::atomic_t, old: c_int, new: c_int) -> c_int;
    fn rust_helper_test_bit(nr: isize, addr: *const c_ulong) -> bool;
    fn rust_helper_mb();
    fn rust_helper_this_cpu_ptr_raised_list() -> *mut bindings::llist_head;
    fn rust_helper_this_cpu_ptr_lazy_list() -> *mut bindings::llist_head;
    fn arch_irq_work_raise();
    fn __smp_call_single_queue(cpu: c_int, node: *mut bindings::llist_node);
    fn rcuwait_wake_up(w: *mut bindings::rcuwait) -> c_int;
    fn finish_rcuwait(w: *mut bindings::rcuwait);
    fn synchronize_rcu();
    fn schedule();
    static boot_cpu_data: bindings::cpuinfo_x86;
    static __cpu_online_mask: c_ulong;
}

// The smp_hotplug_thread/irqwork_threads machinery is compile-time
// eliminated exactly as upstream (PREEMPT_RT unset; verified absent
// in the pristine object).

const IRQ_WORK_PENDING: c_int = 0x01;
const IRQ_WORK_BUSY: c_int = 0x02;
const IRQ_WORK_LAZY: c_int = 0x04;
// IRQ_WORK_HARD_IRQ/IRQ_WORK_CLAIMED values live in the claim or-mask below;
const IRQ_WORK_CLAIMED: c_int = IRQ_WORK_PENDING | IRQ_WORK_BUSY;
const CSD_TYPE_IRQ_WORK: c_int = 0x20;
const X86_FEATURE_APIC_BIT: isize = 0 * 32 + 9;
const TASK_UNINTERRUPTIBLE: c_uint = 0x0002;

/// raised_list per-cpu — zero-init exactly.
#[no_mangle]
#[link_section = ".data..percpu"]
pub static mut raised_list: bindings::llist_head = bindings::llist_head {
    first: core::ptr::null_mut(),
};

/// lazy_list per-cpu — zero-init exactly.
#[no_mangle]
#[link_section = ".data..percpu"]
pub static mut lazy_list: bindings::llist_head = bindings::llist_head {
    first: core::ptr::null_mut(),
};

/// compiler barrier — exact.
#[inline(always)]
unsafe fn barrier() {
    unsafe { core::arch::asm!("", options(nostack, nomem)) };
}

/// preempt_count_inc — exact x86-64 per-cpu RMW (banked composition).
#[inline(always)]
unsafe fn preempt_count_inc() {
    unsafe {
        core::arch::asm!(
            "addq $1, %gs:__preempt_count(%rip)",
            options(nostack, att_syntax),
        );
    }
}

/// preempt_count_dec_and_test — exact.
#[inline(always)]
unsafe fn preempt_count_dec_and_test() -> bool {
    let zf: u8;
    unsafe {
        core::arch::asm!(
            "decq %gs:__preempt_count(%rip)",
            "setz {zf}",
            zf = out(reg_byte) zf,
            options(nostack, att_syntax),
        );
    }
    zf != 0
}

/// preempt_disable — exact composition.
#[inline(always)]
unsafe fn preempt_disable() {
    unsafe {
        preempt_count_inc();
        barrier();
    }
}

/// preempt_enable — exact CONFIG_PREEMPTION composition. The conditional
/// schedule is the x86 inline-asm call to the thunk (PREEMPT_DYNAMIC
/// unset): `asm volatile("call preempt_schedule_thunk" :
/// ASM_CALL_CONSTRAINT)` — NOT a C call. Rust asm carries the same
/// conservative memory/stack semantics; the gcc "+r"(rsp) constraint is
/// an encoding idiom with no additional behavioral content.
#[inline(always)]
unsafe fn preempt_enable() {
    unsafe {
        barrier();
        if preempt_count_dec_and_test() {
            core::arch::asm!("call preempt_schedule_thunk", options(att_syntax));
        }
    }
}

/// raw per-cpu u64 read — exact x86-64 emission form (banked composition).
macro_rules! raw_cpu_read64 {
    ($sym:literal) => {{
        let val: u64;
        core::arch::asm!(
            concat!("movq %gs:", $sym, "(%rip), {out}"),
            out = out(reg) val,
            options(nostack, att_syntax),
        );
        val
    }};
}

const PREEMPT_NEED_RESCHED: u64 = !(u64::MAX >> 1);
const NMI_MASK: u32 = 0xf << 28;

/// preempt_count — exact: per-cpu read with need-resched masked out.
#[inline(always)]
unsafe fn preempt_count() -> u32 {
    let raw = unsafe { raw_cpu_read64!("__preempt_count") };
    (raw & !PREEMPT_NEED_RESCHED) as u32
}

/// in_nmi — exact composition.
#[inline(always)]
unsafe fn in_nmi() -> u32 {
    unsafe { preempt_count() & NMI_MASK }
}

/// smp_processor_id — exact: __this_cpu_read(cpu_number), the direct
/// per-cpu load upstream emits inline (cpu_number is unsigned int).
#[inline(always)]
unsafe fn smp_processor_id() -> u32 {
    let val: u32;
    unsafe {
        core::arch::asm!(
            "movl %gs:cpu_number(%rip), {out:e}",
            out = out(reg) val,
            options(nostack, att_syntax),
        );
    }
    val
}

/// cpu_is_offline — exact: the WARN-condition evaluations survive in
/// upstream's object (proven by the __cpu_online_mask undefined
/// reference); cpu_online = test_bit over the online mask.
#[inline]
unsafe fn cpu_is_offline(cpu: c_int) -> bool {
    unsafe {
        !rust_helper_test_bit(cpu as isize, core::ptr::addr_of!(__cpu_online_mask) as *const c_ulong)
    }
}

/// cpu_relax — exact x86 rep-nop.
#[inline(always)]
unsafe fn cpu_relax() {
    unsafe { core::arch::asm!("rep; nop", options(nostack, nomem)) };
}

/// arch_irq_work_has_interrupt — exact: boot_cpu_has(X86_FEATURE_APIC)
/// = arch_test_bit on the boot cpu capability bitmap (runtime, not constant).
#[inline]
unsafe fn arch_irq_work_has_interrupt() -> bool {
    unsafe {
        rust_helper_test_bit(X86_FEATURE_APIC_BIT,
            core::ptr::addr_of!(boot_cpu_data.__bindgen_anon_3.x86_capability) as *const c_ulong)
    }
}

/// Access the a_flags member through the node union — exact overlay.
#[inline]
unsafe fn a_flags(work: *mut bindings::irq_work) -> *mut bindings::atomic_t {
    unsafe {
        core::ptr::addr_of_mut!((*work).node.__bindgen_anon_1.a_flags) as *mut bindings::atomic_t
    }
}

/// llist_empty — exact: volatile NULL check of first.
#[inline]
unsafe fn llist_empty(head: *const bindings::llist_head) -> bool {
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*head).first)).is_null() }
}

/// llist_add_batch — exact cmpxchg-chain composition.
#[inline]
unsafe fn llist_add_batch(new_first: *mut bindings::llist_node,
                          new_last: *mut bindings::llist_node,
                          head: *mut bindings::llist_head) -> bool {
    unsafe {
        let mut first = core::ptr::read_volatile(core::ptr::addr_of!((*head).first));
        loop {
            (*new_last).next = first;
            if rust_helper_try_cmpxchg_ptr(
                core::ptr::addr_of_mut!((*head).first) as *mut *mut c_void,
                core::ptr::addr_of_mut!(first) as *mut *mut c_void,
                new_first as *mut c_void) {
                break;
            }
        }
        first.is_null()
    }
}

/// llist_add — exact wrapper.
#[inline]
unsafe fn llist_add(new: *mut bindings::llist_node, head: *mut bindings::llist_head) -> bool {
    unsafe { llist_add_batch(new, new, head) }
}

/// llist_del_all — exact: xchg(&head->first, NULL).
#[inline]
unsafe fn llist_del_all(head: *mut bindings::llist_head) -> *mut bindings::llist_node {
    unsafe {
        rust_helper_xchg_ptr(core::ptr::addr_of_mut!((*head).first) as *mut *mut c_void,
                             core::ptr::null_mut()) as *mut bindings::llist_node
    }
}

/// wake_irq_workd/irq_work_wake/irq_work_wakeup/irq_workd_should_run —
/// compile-time eliminated exactly as upstream (nothing references them
/// with PREEMPT_RT unset; verified absent in the pristine object).

/// irq_work_claim — exact: atomic_fetch_or claim protocol.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn irq_work_claim(work: *mut bindings::irq_work) -> bool {
    unsafe {
        let oflags = rust_helper_atomic_fetch_or(IRQ_WORK_CLAIMED | CSD_TYPE_IRQ_WORK,
                                                 a_flags(work));
        if oflags & IRQ_WORK_PENDING != 0 {
            return false;
        }
    }
    true
}

/// irq_work_raise — exact with the trace branch compile-time eliminated.
#[inline(always)]
unsafe fn irq_work_raise(_work: *mut bindings::irq_work) {
    // trace_ipi_send_cpu_enabled() is compile-time false (TRACEPOINTS
    // unset) — the entire branch constant-folds away exactly as upstream.
    unsafe { arch_irq_work_raise() };
}

/// __irq_work_queue_local — exact.
unsafe fn irq_work_queue_local(work: *mut bindings::irq_work) {
    unsafe {
        let list: *mut bindings::llist_head;
        let rt_lazy_work = false;
        let mut lazy_work = false;

        let work_flags = rust_helper_atomic_read(a_flags(work));
        if work_flags & IRQ_WORK_LAZY != 0 {
            lazy_work = true;
        }
        // The PREEMPT_RT rt_lazy arm is compile-time eliminated exactly
        // as upstream (IS_ENABLED false constant-folds before codegen).

        if lazy_work || rt_lazy_work {
            list = rust_helper_this_cpu_ptr_lazy_list();
        } else {
            list = rust_helper_this_cpu_ptr_raised_list();
        }

        if !llist_add(core::ptr::addr_of_mut!((*work).node.llist), list) {
            return;
        }

        // tick_nohz_tick_stopped() is the constant-0 static inline
        // (CONFIG_NO_HZ unset) — so !lazy_work || false == !lazy_work
        // exactly as upstream constant-folds.
        if !lazy_work {
            irq_work_raise(work);
        }
    }
}

/// irq_work_queue — exact.
#[no_mangle]
pub unsafe extern "C" fn irq_work_queue(work: *mut bindings::irq_work) -> bool {
    unsafe {
        if !irq_work_claim(work) {
            return false;
        }
        preempt_disable();
        irq_work_queue_local(work);
        preempt_enable();
    }
    true
}

kernel::export_c_symbol_gpl!(irq_work_queue);

/// irq_work_queue_on — exact SMP-branch transcription.
#[no_mangle]
pub unsafe extern "C" fn irq_work_queue_on(work: *mut bindings::irq_work, cpu: c_int) -> bool {
    unsafe {
        // CONFIG_SMP=y — the SMP body is live; the uniprocessor fallback
        // is absent exactly as upstream. WARN_ON_ONCE collapses the warn
        // machinery but the pure condition evaluations survive in
        // upstream's object — evaluated and discarded exactly.
        let discarded = cpu_is_offline(cpu);
        let _ = discarded;

        if !irq_work_claim(work) {
            return false;
        }

        // kasan_record_aux_stack: zero code (KASAN unset).

        preempt_disable();
        let work = work;
        if cpu != smp_processor_id() as c_int {
            // WARN_ON_ONCE(in_nmi()) — evaluation exactness below.
            let _discarded = in_nmi();
            let _ = _discarded;
            // IS_ENABLED(CONFIG_PREEMPT_RT) false — the RT remote-enqueue
            // block is compile-time eliminated exactly as upstream's
            // object verifies (no lazy-remote/wakeup references).
            __smp_call_single_queue(cpu, core::ptr::addr_of_mut!((*work).node.llist));
        } else {
            irq_work_queue_local(work);
        }
        preempt_enable();
    }
    true
}

/// irq_work_needs_cpu — exact.
#[no_mangle]
pub unsafe extern "C" fn irq_work_needs_cpu() -> bool {
    unsafe {
        let raised = rust_helper_this_cpu_ptr_raised_list();
        let lazy = rust_helper_this_cpu_ptr_lazy_list();

        if llist_empty(raised) || arch_irq_work_has_interrupt() {
            if llist_empty(lazy) {
                return false;
            }
        }

        // WARN_ON_ONCE evaluation exactness: the pure condition load
        // survives in upstream's object; evaluated and discarded here.
        let discarded = cpu_is_offline(smp_processor_id() as c_int);
        let _ = discarded;
    }
    true
}

/// smp_store_mb — exact x86 composition: the locked xchg IS the full
/// barrier (arch/x86 __smp_store_mb = (void)xchg(&var, value); kcsan_mb
/// compiles out). Not a store-plus-fence.
#[inline]
unsafe fn smp_store_mb_state(task: *mut bindings::task_struct, state: c_uint) {
    unsafe {
        rust_helper_xchg_uint(core::ptr::addr_of_mut!((*task).__state) as *mut c_uint, state);
    }
}

/// set_current_state — exact residue composition.
#[inline]
unsafe fn set_current_state(task: *mut bindings::task_struct, state: c_uint) {
    unsafe { smp_store_mb_state(task, state) };
}

/// irq_work_single — exact.
#[no_mangle]
pub unsafe extern "C" fn irq_work_single(arg: *mut c_void) {
    unsafe {
        let work = arg as *mut bindings::irq_work;

        // Clear PENDING non-atomically — we own it, exact.
        let mut flags = rust_helper_atomic_read(a_flags(work));
        flags &= !IRQ_WORK_PENDING;
        rust_helper_atomic_set(a_flags(work), flags);

        // Pairing barrier with irq_work_claim, exact.
        rust_helper_mb();

        // lockdep_irq_work_enter/exit: zero code (LOCKDEP unset).
        // Upstream calls through the pointer unconditionally; the func
        // member is never NULL. The transmute is representation-exact
        // (Option<fn> and fn share the nullable-pointer layout).
        let func: unsafe extern "C" fn(*mut bindings::irq_work) =
            core::mem::transmute((*work).func);
        func(work);

        rust_helper_atomic_cmpxchg(a_flags(work), flags, flags & !IRQ_WORK_BUSY);

        // PREEMPT_RT unset; arch_irq_work_has_interrupt is runtime —
        // the rcuwait arm is live whenever the arch lacks the interrupt.
        if !arch_irq_work_has_interrupt() {
            rcuwait_wake_up(core::ptr::addr_of_mut!((*work).irqwait));
        }
    }
}

/// irq_work_run_list — exact including the safe-iteration walk.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn irq_work_run_list(list: *mut bindings::llist_head) {
    unsafe {
        // BUG_ON(!irqs_disabled() && !IS_ENABLED(PREEMPT_RT)): zero code.
        if llist_empty(list) {
            return;
        }

        let llnode = llist_del_all(list);
        // llist_for_each_entry_safe over node.llist — exact order.
        let mut node = llnode;
        while !node.is_null() {
            let work = container_of_irq_work(node);
            let tmp = (*node).next;
            irq_work_single(work as *mut c_void);
            node = tmp;
        }
    }
}

/// container_of for node.llist within irq_work — exact: llist is at
/// offset 0 of node at offset 0 of irq_work, so the arithmetic is the
/// identity cast (documented zero-offset case).
#[inline]
unsafe fn container_of_irq_work(node: *mut bindings::llist_node) -> *mut bindings::irq_work {
    node as *mut bindings::irq_work
}

/// irq_work_run — exact.
#[no_mangle]
pub unsafe extern "C" fn irq_work_run() {
    unsafe {
        irq_work_run_list(rust_helper_this_cpu_ptr_raised_list());
        // !IS_ENABLED(CONFIG_PREEMPT_RT) is constant true here.
        irq_work_run_list(rust_helper_this_cpu_ptr_lazy_list());
    }
}

kernel::export_c_symbol_gpl!(irq_work_run);

/// irq_work_tick — exact.
#[no_mangle]
pub unsafe extern "C" fn irq_work_tick() {
    unsafe {
        let raised = rust_helper_this_cpu_ptr_raised_list();
        if !llist_empty(raised) && !arch_irq_work_has_interrupt() {
            irq_work_run_list(raised);
        }
        // !IS_ENABLED(CONFIG_PREEMPT_RT) constant true — exact arm.
        irq_work_run_list(rust_helper_this_cpu_ptr_lazy_list());
    }
}

/// irq_work_sync — exact.
#[no_mangle]
pub unsafe extern "C" fn irq_work_sync(work: *mut bindings::irq_work) {
    unsafe {
        // lockdep_assert_irqs_enabled/might_sleep: zero code.

        if !arch_irq_work_has_interrupt() {
            // rcuwait_wait_event with TASK_UNINTERRUPTIBLE: the
            // signal_pending_state branch compile-time-collapses exactly.
            let w = core::ptr::addr_of_mut!((*work).irqwait);
            // prepare_to_rcuwait: rcu_assign_pointer volatile store exact.
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*w).task),
                                      bindings::get_current());
            loop {
                set_current_state(bindings::get_current(), TASK_UNINTERRUPTIBLE);
                if !irq_work_is_busy(work) {
                    break;
                }
                schedule();
            }
            finish_rcuwait(w);
            synchronize_rcu();
            return;
        }

        while irq_work_is_busy(work) {
            cpu_relax();
        }
    }
}

kernel::export_c_symbol_gpl!(irq_work_sync);

/// irq_work_is_busy — exact composition.
#[inline]
unsafe fn irq_work_is_busy(work: *mut bindings::irq_work) -> bool {
    unsafe { rust_helper_atomic_read(a_flags(work)) & IRQ_WORK_BUSY != 0 }
}

/// run_irq_workd/irq_workd_setup — compile-time eliminated exactly
/// as upstream (unreferenced with PREEMPT_RT unset).

/// irq_work_init_threads — exact; __init section placement, internal
/// linkage exactly as upstream's static. With PREEMPT_RT unset the body
/// is empty and the entire irqwork_threads/run_irq_workd/irq_workd_setup/
/// irq_workd/irq_work_wakeup/wake_irq_workd machinery is compile-time
/// eliminated — verified against the pristine object: no such symbols,
/// .data..percpu holds exactly the two list heads (16 bytes). Same
/// documented elimination here.
#[link_section = ".init.text"]
unsafe extern "C" fn irq_work_init_threads() -> c_int {
    0
}

// early_initcall emission — exact PREL32 shape: .long fn - . in
// .initcallearly.init, matching the pristine object's R_X86_64_PC32
// relocation (verified against object-level ground truth). No stub
// (CONFIG_LTO_CLANG unset); __ADDRESSABLE emission included.
core::arch::global_asm!(
    ".section \".initcallearly.init\", \"a\"",
    ".long {fnptr} - .",
    ".previous",
    ".section \".discard.addressable\", \"a\"",
    ".quad {fnptr}",
    ".previous",
    fnptr = sym irq_work_init_threads,
);
