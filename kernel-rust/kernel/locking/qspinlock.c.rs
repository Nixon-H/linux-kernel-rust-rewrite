// SPDX-License-Identifier: GPL-2.0-or-later
#![allow(improper_ctypes)]
#![allow(non_upper_case_globals)]
#![allow(non_camel_case_types)]
//! kernel/locking/qspinlock.c — exact Rust transcription.
//!
//! Object-verified compositions (pristine kernel/locking/qspinlock.o):
//! - CONFIG_PARAVIRT_SPINLOCKS unset: pv_* helpers are no-ops/zero, no
//!   paravirt re-inclusion, no nopvspin; virt_spin_lock compiled out.
//! - CONFIG_LOCK_EVENT_COUNTS unset: lockevent* compiled out.
//! - Lock tracepoints compiled out (trace_contention_begin/end absent).
//! - _Q_PENDING_BITS == 8 (CONFIG_NR_CPUS=2 < 16384):
//!     LOCKED byte@0 mask 0xff val 1; PENDING byte@1 mask 0xff00 val 0x100;
//!     TAIL_IDX off 16 bits 2; TAIL_CPU off 18 bits 14;
//!     locked_pending u16@0; tail u16@2.
//! - _Q_PENDING_LOOPS = 1<<9 = 0x200 (x86 override).
//! - struct mcs_spinlock: next@0, locked@8(u32), count@0xc(u32), size 0x10.
//! - qnodes: DEFINE_PER_CPU_ALIGNED struct qnode[4] — 64 bytes zero-init in
//!   .data..percpu..shared_aligned, 2**6 alignment; count at +0xc of node 0.
//! - prefetchw(next) is alternative_input(BASE_PREFETCH="prefetcht0 %1",
//!   "prefetchw %1", X86_FEATURE_3DNOWPREFETCH=200) — the original prefetcht0
//!   sits inline, replacement in .altinstr_replacement (0f 0d 09), entry in
//!   .altinstructions (14 bytes, feature 200, len 3/3), and the
//!   ANNOTATE_DATA_SPECIAL entry in .discard.annotate_data (8 bytes, type 1).
//! - On x86 all acquire/release/fence primitives are plain loads/stores with
//!   compiler-only ordering; xchg/cmpxchg/bts are the LOCK-prefixed or
//!   lock-implying forms; cpu_relax() is pause.

use kernel::ffi::c_void;

extern "C" {
    // cpu_number and this_cpu_off are referenced by name inside asm strings
    // only; they need no Rust-level declaration.
    static __per_cpu_offset: [u64; 0];
}

const Q_LOCKED_MASK: u32 = 0xff;
const Q_LOCKED_VAL: u32 = 1;
const Q_PENDING_VAL: u32 = 0x100;
const Q_PENDING_MASK: u32 = 0xff00;
const Q_TAIL_MASK: u32 = 0xffff0000;
const Q_LOCKED_PENDING_MASK: u32 = 0xffff;
const Q_PENDING_LOOPS: i32 = 1 << 9;
const Q_MAX_NODES: i32 = 4;
const Q_TAIL_IDX_OFFSET: u32 = 16;
const Q_TAIL_CPU_OFFSET: u32 = 18;

const MCS_NEXT: usize = 0x0;
const MCS_LOCKED: usize = 0x8;
const MCS_COUNT: usize = 0xc;
const QNODE_SIZE: usize = 0x10;

/// struct qnode — mcs_spinlock only (no PARAVIRT padding), 16 bytes.
#[repr(C)]
struct qnode {
    next: *mut c_void,
    locked: u32,
    count: u32,
}

/// The per-cpu node array — exactly as DEFINE_PER_CPU_ALIGNED(struct qnode,
/// qnodes[4]): 64 zero bytes, cacheline aligned, in the shared-aligned
/// per-cpu section.
#[repr(C, align(64))]
struct qnodes_wrap {
    nodes: [qnode; 4],
}

#[link_section = ".data..percpu..shared_aligned"]
#[no_mangle]
static qnodes: qnodes_wrap = qnodes_wrap {
    nodes: [
        qnode { next: core::ptr::null_mut(), locked: 0, count: 0 },
        qnode { next: core::ptr::null_mut(), locked: 0, count: 0 },
        qnode { next: core::ptr::null_mut(), locked: 0, count: 0 },
        qnode { next: core::ptr::null_mut(), locked: 0, count: 0 },
    ],
};

unsafe impl Sync for qnodes_wrap {}

// ---- x86-64 kernel primitive compositions ----------------------------------

/// cpu_relax() — rep nop (pause) with memory clobber.
#[inline(always)]
unsafe fn cpu_relax() {
    unsafe {
        core::arch::asm!("rep; nop", options(att_syntax, nostack));
    }
}

/// barrier() — compiler barrier only.
#[inline(always)]
unsafe fn barrier() {
    unsafe {
        core::arch::asm!("", options(att_syntax, nostack));
    }
}

/// this_cpu_off — the per-cpu base offset of the running cpu.
#[inline(always)]
unsafe fn read_this_cpu_off() -> u64 {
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

/// smp_processor_id() — this_cpu_read(cpu_number).
#[inline(always)]
unsafe fn smp_processor_id() -> u32 {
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

/// atomic_read — plain volatile u32 load.
#[inline(always)]
unsafe fn atomic_read(p: *mut c_void) -> u32 {
    unsafe { core::ptr::read_volatile(p as *const u32) }
}

/// queued_fetch_set_pending_acquire — x86 GEN_BINARY_RMWcc lock btsl form:
/// sets bit 8, returns old bit as carry, then ORs in the post-read value with
/// the pending byte cleared.
#[inline(always)]
unsafe fn queued_fetch_set_pending_acquire(lock: *mut c_void) -> u32 {
    let cf: u8;
    unsafe {
        core::arch::asm!(
            "lock btsl $8, ({ptr})",
            "setb {cf}",
            ptr = in(reg) lock,
            cf = out(reg_byte) cf,
            options(att_syntax, nostack),
        );
    }
    let mut val = (cf as u32) * Q_PENDING_VAL;
    val |= unsafe { atomic_read(lock) } & !Q_PENDING_MASK;
    val
}

/// queued_spin_trylock — read; if zero, single acquire cmpxchg to 1.
#[inline(always)]
unsafe fn queued_spin_trylock(lock: *mut c_void) -> bool {
    let val = unsafe { atomic_read(lock) };
    if val != 0 {
        return false;
    }
    // atomic_try_cmpxchg_acquire(&lock->val, &val, _Q_LOCKED_VAL)
    let expected: u32 = 0;
    let new: u32 = Q_LOCKED_VAL;
    let ok: u8;
    unsafe {
        core::arch::asm!(
            "lock cmpxchgl {new:e}, ({ptr})",
            "sete {ok}",
            inout("eax") expected => _,
            new = in(reg) new,
            ptr = in(reg) lock,
            ok = out(reg_byte) ok,
            options(att_syntax, nostack),
        );
    }
    ok != 0
}

/// xchg_tail — 16-bit xchg on lock->tail (u16 at offset 2), relaxed.
#[inline(always)]
unsafe fn xchg_tail(lock: *mut c_void, tail: u32) -> u32 {
    let tail16 = (tail >> Q_TAIL_IDX_OFFSET) as u16;
    let old16: u16;
    unsafe {
        core::arch::asm!(
            "xchgw {t:x}, 2({ptr})",
            t = inout(reg) tail16 => old16,
            ptr = in(reg) lock,
            options(att_syntax, nostack),
        );
    }
    (old16 as u32) << Q_TAIL_IDX_OFFSET
}

/// atomic_try_cmpxchg_relaxed on the lock word.
#[inline(always)]
unsafe fn atomic_try_cmpxchg_relaxed(lock: *mut c_void, val: *mut u32, new: u32) -> bool {
    let ok: u8;
    unsafe {
        core::arch::asm!(
            "lock cmpxchgl {new:e}, ({ptr})",
            "sete {ok}",
            inout("eax") *val => _,
            new = in(reg) new,
            ptr = in(reg) lock,
            ok = out(reg_byte) ok,
            options(att_syntax, nostack),
        );
    }
    ok != 0
}

/// prefetchw(x) — the exact alternative_input() expansion of x86: original
/// prefetcht0 inline, prefetchw replacement under X86_FEATURE_3DNOWPREFETCH
/// (200), with the ANNOTATE_DATA_SPECIAL discard entry. All three special
/// sections are emitted inside this single asm unit exactly as the C macro
/// does.
#[inline(always)]
unsafe fn prefetchw_alt(ptr: *mut c_void) {
    unsafe {
        core::arch::asm!(
            "771:",
            "prefetcht0 ({ptr})",
            "772:",
            ".skip -(((775f-774f)-(772b-771b)) > 0) * (((775f-774f)-(772b-771b))),0x90",
            "773:",
            ".pushsection .altinstructions, \"aM\", @progbits, 14",
            ".long 771b - .",
            ".long 774f - .",
            ".4byte 200",
            ".byte 773b-771b",
            ".byte 775f-774f",
            ".popsection",
            ".pushsection .altinstr_replacement, \"ax\"",
            "912: .pushsection .discard.annotate_data, \"M\", @progbits, 8",
            ".long 912b - ., 1",
            ".popsection",
            "774:",
            "prefetchw ({ptr})",
            "775:",
            ".popsection",
            ptr = in(reg) ptr,
            options(att_syntax, nostack),
        );
    }
}

// ---- the slowpath ------------------------------------------------------------

/// encode_tail — (cpu + 1) << 18 | idx << 16.
#[inline(always)]
fn encode_tail(cpu: u32, idx: i32) -> u32 {
    (cpu.wrapping_add(1) << Q_TAIL_CPU_OFFSET) | ((idx as u32) << Q_TAIL_IDX_OFFSET)
}

/// queued_spin_lock_slowpath - acquire the queued spinlock.
///
/// Transcribed control flow: the C gotos (queue/locked/release) are
/// restructured into nested branches with identical semantics; the pending
/// optimistic path returns before any node/count usage exactly as upstream.
#[no_mangle]
#[link_section = ".spinlock.text"]
pub unsafe extern "C" fn queued_spin_lock_slowpath(lock: *mut c_void, val: u32) {
    // BUILD_BUG_ON(CONFIG_NR_CPUS >= (1U << _Q_TAIL_CPU_BITS)) — statically
    // true: 2 < 16384.
    let mut val = val;

    // pv_enabled() false; virt_spin_lock compiled out.

    /*
     * Wait for in-progress pending->locked hand-overs with a bounded
     * number of spins so that we guarantee forward progress.
     *
     * 0,1,0 -> 0,0,1
     */
    if val == Q_PENDING_VAL {
        let mut cnt: i32 = Q_PENDING_LOOPS;
        // atomic_cond_read_relaxed(&lock->val, (VAL != _Q_PENDING_VAL) || !cnt--)
        loop {
            val = unsafe { atomic_read(lock) };
            if val != Q_PENDING_VAL {
                break;
            }
            let old_cnt = cnt;
            cnt = cnt.wrapping_sub(1);
            if old_cnt == 0 {
                break;
            }
            unsafe { cpu_relax() };
        }
    }

    /*
     * If we observe any contention; queue.
     */
    if val & !Q_LOCKED_MASK == 0 {
        /*
         * trylock || pending
         *
         * 0,0,* -> 0,1,* -> 0,0,1 pending, trylock
         */
        val = unsafe { queued_fetch_set_pending_acquire(lock) };

        if val & !Q_LOCKED_MASK == 0 {
            /*
             * We're pending, wait for the owner to go away.
             *
             * 0,1,1 -> *,1,0
             */
            if val & Q_LOCKED_MASK != 0 {
                // smp_cond_load_acquire(&lock->locked, !VAL)
                loop {
                    let l = unsafe { core::ptr::read_volatile(lock as *const u8) };
                    if l == 0 {
                        break;
                    }
                    unsafe { cpu_relax() };
                }
            }
            // clear_pending_set_locked — WRITE_ONCE(lock->locked_pending, 1).
            unsafe { core::ptr::write_volatile(lock as *mut u16, 1u16) };
            return;
        }

        /*
         * If we observe contention, there is a concurrent locker.
         *
         * Undo PENDING if we set it.
         */
        if val & Q_PENDING_MASK == 0 {
            // clear_pending — WRITE_ONCE(lock->pending, 0), byte at offset 1.
            unsafe { core::ptr::write_volatile((lock as *mut u8).add(1), 0u8) };
        }
    }

    /*
     * End of pending bit optimistic spinning and beginning of MCS queuing.
     */
    // queue:
    // node = this_cpu_ptr(&qnodes[0].mcs)
    let node0 = (unsafe { read_this_cpu_off() } as usize)
        .wrapping_add(core::ptr::addr_of!(qnodes) as usize) as *mut u8;
    // idx = node->count++
    let idx: i32 = unsafe {
        let c = core::ptr::read_volatile(node0.add(MCS_COUNT) as *const u32) as i32;
        core::ptr::write_volatile(node0.add(MCS_COUNT) as *mut u32, c.wrapping_add(1) as u32);
        c
    };
    let cpu = unsafe { smp_processor_id() };
    let tail = encode_tail(cpu, idx);

    if idx >= Q_MAX_NODES {
        // Fall back to spinning on the lock directly without any MCS node.
        loop {
            if unsafe { queued_spin_trylock(lock) } {
                break;
            }
            unsafe { cpu_relax() };
        }
    } else {
        // node = grab_mcs_node(node, idx) — stride sizeof(struct qnode) = 0x10.
        let node = unsafe { node0.add((idx as usize).wrapping_mul(QNODE_SIZE)) };

        // barrier() — ensures count increment is not reordered with the
        // node initialisation stores.
        unsafe { barrier() };

        // node->locked = 0; node->next = NULL; pv_init_node no-op.
        unsafe { core::ptr::write_volatile(node.add(MCS_LOCKED) as *mut u32, 0) };
        unsafe { core::ptr::write_volatile(node.add(MCS_NEXT) as *mut *mut c_void, core::ptr::null_mut()) };

        if !unsafe { queued_spin_trylock(lock) } {
            // smp_wmb() — compiler-only barrier on x86.
            unsafe { barrier() };

            // Publish the updated tail: p,*,* -> n,*,*.
            let old = unsafe { xchg_tail(lock, tail) };
            let mut next: *mut u8 = core::ptr::null_mut();

            if old & Q_TAIL_MASK != 0 {
                // prev = decode_tail(old, qnodes)
                let pcpu = (((old >> Q_TAIL_CPU_OFFSET) as i32) - 1) as usize;
                let pidx = ((old >> Q_TAIL_IDX_OFFSET) & 0x3) as usize;
                let offs = core::ptr::addr_of!(__per_cpu_offset) as *const u64;
                let prev = (core::ptr::addr_of!(qnodes) as usize)
                    .wrapping_add(pidx.wrapping_mul(QNODE_SIZE))
                    .wrapping_add(unsafe { core::ptr::read_volatile(offs.add(pcpu)) } as usize) as *mut u8;

                // Link @node into the waitqueue.
                unsafe { core::ptr::write_volatile(prev.add(MCS_NEXT) as *mut *mut u8, node) };

                // pv_wait_node no-op.
                // arch_mcs_spin_lock_contended(&node->locked) —
                // smp_cond_load_acquire(l, VAL): spin until nonzero.
                loop {
                    let l = unsafe { core::ptr::read_volatile(node.add(MCS_LOCKED) as *const u32) };
                    if l != 0 {
                        break;
                    }
                    unsafe { cpu_relax() };
                }

                next = unsafe { core::ptr::read_volatile(node.add(MCS_NEXT) as *const *mut u8) };
                if !next.is_null() {
                    unsafe { prefetchw_alt(next as *mut c_void) };
                }
            }

            /*
             * we're at the head of the waitqueue, wait for the owner &
             * pending to go away: *,x,y -> *,0,0.
             * pv_wait_head_or_lock returns 0 (compiled-out PV).
             */
            // val = atomic_cond_read_acquire(&lock->val, !(VAL & _Q_LOCKED_PENDING_MASK))
            loop {
                val = unsafe { atomic_read(lock) };
                if val & Q_LOCKED_PENDING_MASK == 0 {
                    break;
                }
                unsafe { cpu_relax() };
            }

            // locked:
            /*
             * claim the lock:
             *
             * n,0,0 -> 0,0,1 : lock, uncontended
             * *,*,0 -> *,*,1 : lock, contended
             */
            let mut contended_path = true;
            if val & Q_TAIL_MASK == tail {
                let mut v = val;
                if unsafe { atomic_try_cmpxchg_relaxed(lock, &mut v, Q_LOCKED_VAL) } {
                    contended_path = false;
                }
            }

            if contended_path {
                // set_locked — WRITE_ONCE(lock->locked, 1), byte at offset 0.
                unsafe { core::ptr::write_volatile(lock as *mut u8, 1u8) };

                /*
                 * contended path; wait for next if not observed yet.
                 */
                if next.is_null() {
                    // smp_cond_load_relaxed(&node->next, VAL)
                    loop {
                        next = unsafe { core::ptr::read_volatile(node.add(MCS_NEXT) as *const *mut u8) };
                        if !next.is_null() {
                            break;
                        }
                        unsafe { cpu_relax() };
                    }
                }

                // arch_mcs_spin_unlock_contended(&next->locked) —
                // smp_store_release(l, 1): plain store on x86.
                unsafe { core::ptr::write_volatile(next.add(MCS_LOCKED) as *mut u32, 1) };
                // pv_kick_node no-op.
            }
        }
    }

    // release:
    // trace_contention_end compiled out.
    // __this_cpu_dec(qnodes[0].mcs.count) — direct rip-relative per-cpu dec
    // of the count field at qnodes+0xc.
    unsafe {
        core::arch::asm!(
            "decl %gs:{qn}+12(%rip)",
            qn = sym qnodes,
            options(att_syntax, nostack),
        );
    }
}

// ---- export metadata --------------------------------------------------------
// EXPORT_SYMBOL (plain — zero first quad) for queued_spin_lock_slowpath plus
// the .discard.addressable entry.

core::arch::global_asm!(
    ".section \".export_symbol\",\"a\"",
    "__export_symbol_queued_spin_lock_slowpath:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad queued_spin_lock_slowpath",
    ".previous",
    ".section \".discard.addressable\",\"a\"",
    ".quad queued_spin_lock_slowpath",
    ".previous",
);
