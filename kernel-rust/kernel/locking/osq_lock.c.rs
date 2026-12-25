// SPDX-License-Identifier: GPL-2.0
#![allow(improper_ctypes)]
#![allow(non_upper_case_globals)]
//! kernel/locking/osq_lock.c — exact Rust transcription.
//!
//! An MCS like lock especially tailored for optimistic spinning for sleeping
//! lock implementations (mutex, rwsem, etc).
//!
//! Config-verified compositions (object-verified against pristine osq_lock.o):
//! - CONFIG_SMP=y, CONFIG_PREEMPTION=y, CONFIG_DEBUG_PREEMPT unset:
//!   smp_processor_id() = raw %gs:cpu_number read, no preempt check.
//! - CONFIG_USE_X86_SEG_SUPPORT=y: per-cpu access lowers to %gs:sym(%rip)
//!   rip-relative segment reads (zero-based percpu model) — replicated with
//!   the identical instruction/reloc pair via att_syntax asm.
//! - smp_wmb()/store-release/load-acquire on x86 are pure compiler barriers
//!   (TSO); no fence instructions appear in the pristine object.
//! - cpu_relax() = `pause` with memory clobber (asm default in Rust matches).
//! - vcpu_is_preempted() is compile-time false (no CONFIG_PARAVIRT); the
//!   node->prev argument computation is dead-code eliminated exactly as
//!   upstream — transcribed behind an always-false inline.
//! - need_resched() = test bit 4 (TIF_NEED_RESCHED, mask 0x10) of the u64 at
//!   offset 0 of current (%gs:const_current_task), verified against pristine
//!   immediates.

use kernel::ffi::c_int;

/// struct optimistic_spin_queue — tail is atomic_t at offset 0.
#[repr(C)]
pub struct optimistic_spin_queue {
    /// atomic tail value (encoded cpu + 1, 0 = unlocked)
    pub tail: c_int,
}

/// struct optimistic_spin_node — layout verified from pristine offsets:
/// next@0, prev@8, locked@0x10, cpu@0x14, sizeof=0x18.
#[repr(C)]
struct optimistic_spin_node {
    next: *mut optimistic_spin_node,
    prev: *mut optimistic_spin_node,
    locked: c_int,
    cpu: c_int,
}

// percpu storage is shared by construction in the kernel percpu model.
unsafe impl Sync for optimistic_spin_node {}

// static DEFINE_PER_CPU_SHARED_ALIGNED(struct optimistic_spin_node, osq_node)
// — emitted via global_asm because Rust type-level alignment rounds the size
// up to a multiple of the alignment, whereas the pristine object carries a
// 24-byte (sizeof) local object with section alignment 64 (2**6). This unit
// reproduces the pristine section contribution exactly: local OBJECT symbol,
// size 0x18, zero content, .p2align 6.
core::arch::global_asm!(
    ".pushsection .data..percpu..shared_aligned",
    ".p2align 6",
    ".type osq_node, @object",
    "osq_node:",
    ".zero 24",
    ".size osq_node, 24",
    ".popsection",
);

extern "C" {
    static mut osq_node: optimistic_spin_node;
}

const OSQ_UNLOCKED_VAL: c_int = 0;

// ---- x86-64 kernel primitive compositions ---------------------------------

/// this_cpu_read(cpu_number) — %gs-segment rip-relative percpu load.
#[inline(always)]
unsafe fn raw_cpu_number() -> u32 {
    let v: u32;
    unsafe {
        core::arch::asm!(
            "movl %gs:cpu_number(%rip), {0:e}",
            out(reg) v,
            options(att_syntax, nostack),
        );
    }
    v
}

/// this_cpu_read(this_cpu_off) — percpu base offset of this cpu.
#[inline(always)]
unsafe fn raw_this_cpu_off() -> u64 {
    let v: u64;
    unsafe {
        core::arch::asm!(
            "movq %gs:this_cpu_off(%rip), {0}",
            out(reg) v,
            options(att_syntax, nostack),
        );
    }
    v
}

/// this_cpu_read_const(const_current_task) — current task pointer.
#[inline(always)]
unsafe fn raw_current_task() -> *mut u8 {
    let v: *mut u8;
    unsafe {
        core::arch::asm!(
            "movq %gs:const_current_task(%rip), {0}",
            out(reg) v,
            options(att_syntax, nostack),
        );
    }
    v
}

/// barrier() — empty memory-clobber compiler barrier, emits no instructions.
#[inline(always)]
unsafe fn barrier() {
    unsafe {
        core::arch::asm!("", options(att_syntax, nostack));
    }
}

/// cpu_relax() — `pause` with memory clobber.
#[inline(always)]
unsafe fn cpu_relax() {
    unsafe {
        core::arch::asm!("pause", options(att_syntax, nostack));
    }
}

/// arch_xchg on u32 — no lock prefix, xchg implies it; memory clobbered.
#[inline(always)]
unsafe fn xchg32(ptr: *mut c_int, val: c_int) -> c_int {
    let mut ret: c_int = val;
    unsafe {
        core::arch::asm!(
            "xchgl {0:e}, ({1})",
            inout(reg) ret,
            in(reg) ptr,
            options(att_syntax, nostack),
        );
    }
    ret
}

/// arch_xchg on u64 (pointer-sized).
#[inline(always)]
unsafe fn xchg64(ptr: *mut u64, val: u64) -> u64 {
    let mut ret: u64 = val;
    unsafe {
        core::arch::asm!(
            "xchgq {0}, ({1})",
            inout(reg) ret,
            in(reg) ptr,
            options(att_syntax, nostack),
        );
    }
    ret
}

/// arch_cmpxchg on u32 — lock cmpxchgl; returns the initial value in memory.
#[inline(always)]
unsafe fn cmpxchg32(ptr: *mut c_int, old: c_int, new: c_int) -> c_int {
    let ret: c_int;
    unsafe {
        core::arch::asm!(
            "lock cmpxchgl {new:e}, ({ptr})",
            inout("eax") old => ret,
            ptr = in(reg) ptr,
            new = in(reg) new,
            options(att_syntax, nostack),
        );
    }
    ret
}

/// arch_cmpxchg on u64 (pointer-sized).
#[inline(always)]
unsafe fn cmpxchg64(ptr: *mut u64, old: u64, new: u64) -> u64 {
    let ret: u64;
    unsafe {
        core::arch::asm!(
            "lock cmpxchgq {new}, ({ptr})",
            inout("rax") old => ret,
            ptr = in(reg) ptr,
            new = in(reg) new,
            options(att_syntax, nostack),
        );
    }
    ret
}

/// atomic_read — plain volatile load.
#[inline(always)]
unsafe fn atomic_read(ptr: *const c_int) -> c_int {
    unsafe { core::ptr::read_volatile(ptr) }
}

/// smp_load_acquire on x86 — volatile load then compiler barrier.
#[inline(always)]
unsafe fn smp_load_acquire_i32(ptr: *const c_int) -> c_int {
    let v = unsafe { core::ptr::read_volatile(ptr) };
    unsafe { barrier() };
    v
}

/// WRITE_ONCE — plain volatile store.
#[inline(always)]
unsafe fn write_once_i32(ptr: *mut c_int, v: c_int) {
    unsafe { core::ptr::write_volatile(ptr, v) };
}

/// WRITE_ONCE for pointers.
#[inline(always)]
unsafe fn write_once_ptr(ptr: *mut *mut optimistic_spin_node, v: *mut optimistic_spin_node) {
    unsafe { core::ptr::write_volatile(ptr, v) };
}

/// smp_wmb() on x86 — compiler barrier only.
#[inline(always)]
unsafe fn smp_wmb() {
    unsafe { barrier() };
}

/// need_resched() — test TIF_NEED_RESCHED (bit 4) of current thread flags.
/// current_thread_info()->flags is the first u64 of task_struct.
#[inline(always)]
unsafe fn need_resched() -> bool {
    let cur = unsafe { raw_current_task() };
    let flags = unsafe { core::ptr::read_volatile(cur as *const u64) };
    flags & 0x10 != 0
}

/// vcpu_is_preempted() — compile-time false (no CONFIG_PARAVIRT).
#[inline(always)]
fn vcpu_is_preempted(_cpu: c_int) -> bool {
    false
}

// ---- osq_lock.c body -------------------------------------------------------

/// encode_cpu — 0 means "no CPU", encoded value is cpu + 1.
#[inline(always)]
fn encode_cpu(cpu_nr: u32) -> c_int {
    cpu_nr.wrapping_add(1) as c_int
}

/// node_cpu — plain non-volatile read chain exactly as upstream; used only
/// inside the compile-time-false vcpu_is_preempted() argument, so LLVM
/// dead-code eliminates the loads identically to the C object.
#[inline(always)]
fn node_cpu(node: *mut optimistic_spin_node) -> c_int {
    (unsafe { core::ptr::read(core::ptr::addr_of!((*node).cpu)) }).wrapping_sub(1)
}

/// per_cpu_ptr(&osq_node, cpu_nr) — static percpu base + __per_cpu_offset[cpu].
#[inline(always)]
unsafe fn decode_cpu(encoded_cpu_val: c_int) -> *mut optimistic_spin_node {
    let cpu_nr = encoded_cpu_val.wrapping_sub(1) as u32 as u64;
    extern "C" {
        static __per_cpu_offset: u64;
    }
    let base = core::ptr::addr_of!(__per_cpu_offset) as *const u64;
    let off = unsafe { core::ptr::read_volatile(base.add(cpu_nr as usize)) };
    off.wrapping_add(core::ptr::addr_of!(osq_node) as u64) as *mut optimistic_spin_node
}

/// this_cpu_ptr(&osq_node) — %gs:this_cpu_off + zero-based osq_node offset.
#[inline(always)]
unsafe fn this_cpu_node() -> *mut optimistic_spin_node {
    let off = unsafe { raw_this_cpu_off() };
    off.wrapping_add(core::ptr::addr_of!(osq_node) as u64) as *mut optimistic_spin_node
}

/// osq_wait_next — get a stable @node->next pointer, either for unlock() or
/// unqueue() purposes. Can return NULL in case we were the last queued and we
/// updated @lock instead.
#[inline(always)]
unsafe fn osq_wait_next(
    lock: *mut optimistic_spin_queue,
    node: *mut optimistic_spin_node,
    old_cpu: c_int,
) -> *mut optimistic_spin_node {
    let curr = encode_cpu(unsafe { raw_cpu_number() });
    let tailp = unsafe { core::ptr::addr_of_mut!((*lock).tail) };
    let nextp = unsafe { core::ptr::addr_of_mut!((*node).next) };

    loop {
        if unsafe { atomic_read(tailp) } == curr
            && unsafe { cmpxchg32(tailp, curr, old_cpu) } == curr
        {
            // We were the last queued, we moved @lock back.
            return core::ptr::null_mut();
        }

        // We must xchg() the @node->next value; see upstream comment.
        if unsafe { core::ptr::read_volatile(nextp) } != core::ptr::null_mut() {
            let next = unsafe { xchg64(nextp as *mut u64, 0) } as *mut optimistic_spin_node;
            if next != core::ptr::null_mut() {
                return next;
            }
        }

        unsafe { cpu_relax() };
    }
}

/// osq_link_next — set prev->next; counterpart of osq_wait_next().
#[inline(always)]
unsafe fn osq_link_next(prev: *mut optimistic_spin_node, next: *mut optimistic_spin_node) {
    unsafe { smp_wmb() };
    unsafe { write_once_ptr(core::ptr::addr_of_mut!((*prev).next), next) };
}

/// osq_lock - acquire the optimistic spin queue lock.
#[no_mangle]
pub unsafe extern "C" fn osq_lock(lock: *mut optimistic_spin_queue) -> bool {
    let node = unsafe { this_cpu_node() };
    let curr = encode_cpu(unsafe { raw_cpu_number() });
    let tailp = unsafe { core::ptr::addr_of_mut!((*lock).tail) };
    let node_locked = unsafe { core::ptr::addr_of_mut!((*node).locked) };
    let node_next = unsafe { core::ptr::addr_of_mut!((*node).next) };
    let node_prev = unsafe { core::ptr::addr_of_mut!((*node).prev) };
    let node_cpu_f = unsafe { core::ptr::addr_of_mut!((*node).cpu) };

    unsafe { write_once_i32(node_locked, 0) };
    unsafe { write_once_ptr(node_next, core::ptr::null_mut()) };
    unsafe { write_once_i32(node_cpu_f, curr) };

    // ACQUIRE+RELEASE semantics when updating the lock tail.
    let old = unsafe { xchg32(tailp, curr) };
    if old == OSQ_UNLOCKED_VAL {
        return true;
    }

    let mut prev = unsafe { decode_cpu(old) };
    unsafe { write_once_ptr(node_prev, prev) };
    unsafe { osq_link_next(prev, node) };

    // Wait to acquire the lock or cancellation.
    // smp_cond_load_relaxed(&node->locked, VAL || need_resched() ||
    // vcpu_is_preempted(node_cpu(node->prev))) — the vcpu argument chain is
    // plain-load and dead under the compile-time-false inline, exactly as
    // upstream's elimination.
    let val: c_int = loop {
        let v = unsafe { core::ptr::read_volatile(node_locked) };
        if v != 0 || unsafe { need_resched() } || vcpu_is_preempted(node_cpu(unsafe { core::ptr::read(node_prev) })) {
            break v;
        }
        unsafe { cpu_relax() };
    };
    if val != 0 {
        return true;
    }

    // unqueue — Step-A: stabilize @prev.
    loop {
        if (unsafe { core::ptr::read_volatile(core::ptr::addr_of_mut!((*prev).next)) }) == node
            && unsafe { cmpxchg64(core::ptr::addr_of_mut!((*prev).next) as *mut u64, node as u64, 0) } == node as u64
        {
            break;
        }

        if unsafe { smp_load_acquire_i32(node_locked) } != 0 {
            return true;
        }

        unsafe { cpu_relax() };

        prev = unsafe { core::ptr::read_volatile(node_prev) };
    }

    // Step-B: stabilize @next.
    let next = unsafe { osq_wait_next(lock, node, core::ptr::read_volatile(core::ptr::addr_of!((*prev).cpu))) };
    if next == core::ptr::null_mut() {
        return false;
    }

    // Step-C: unlink.
    unsafe { write_once_ptr(core::ptr::addr_of_mut!((*next).prev), prev) };
    unsafe { osq_link_next(prev, next) };

    false
}

/// osq_unlock - release the optimistic spin queue lock.
#[no_mangle]
pub unsafe extern "C" fn osq_unlock(lock: *mut optimistic_spin_queue) {
    let curr = encode_cpu(unsafe { raw_cpu_number() });
    let tailp = unsafe { core::ptr::addr_of_mut!((*lock).tail) };

    // Fast path for the uncontended case: atomic_try_cmpxchg_release — the
    // writeback into @curr on failure is dead (curr is never re-read) exactly
    // as in upstream; only the equality test survives.
    if unsafe { cmpxchg32(tailp, curr, OSQ_UNLOCKED_VAL) } == curr {
        return;
    }

    // Second most likely case.
    let node = unsafe { this_cpu_node() };
    let node_next = unsafe { core::ptr::addr_of_mut!((*node).next) };
    let mut next = unsafe { xchg64(node_next as *mut u64, 0) } as *mut optimistic_spin_node;
    if next != core::ptr::null_mut() {
        unsafe { write_once_i32(core::ptr::addr_of_mut!((*next).locked), 1) };
        return;
    }

    next = unsafe { osq_wait_next(lock, node, OSQ_UNLOCKED_VAL) };
    if next != core::ptr::null_mut() {
        unsafe { write_once_i32(core::ptr::addr_of_mut!((*next).locked), 1) };
    }
}
