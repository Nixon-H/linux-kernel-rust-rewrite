// SPDX-License-Identifier: GPL-2.0-only
//! Object-verified transcription of Linux 7.3.7 `kernel/locking/rwsem.c`.
//!
//! R/W semaphores, public implementation.
//!
//! Written by David Howells (dhowells@redhat.com).
//! Derived from asm-i386/semaphore.h. Writer lock-stealing by Alex Shi and
//! Michel Lespinasse; optimistic spinning by Tim Chen and Davidlohr Bueso;
//! count bitfield re-architecture by Waiman Long and Peter Zijlstra.
//! (upstream attribution preserved)
//!
//! Config-verified compositions in this build (decoded against pristine rwsem.o):
//! - CONFIG_PREEMPT_RT unset: native rwsem implementation is active.
//! - CONFIG_RWSEM_SPIN_ON_OWNER=y: owner spinning and the reader-spin
//!   threshold are active.
//! - CONFIG_DEBUG_RWSEMS unset: DEBUG_RWSEMS_WARN_ON evaporates; with
//!   CONFIG_DETECT_HUNG_TASK_BLOCKER also unset, rwsem_clear_reader_owned
//!   is the empty inline.
//! - CONFIG_DEBUG_LOCK_ALLOC unset: lockdep annotations and nested entry
//!   points compile out.
//! - CONFIG_DETECT_HUNG_TASK unset: hung_task blocker hooks compile out.
//! - CONFIG_LOCK_EVENT_COUNTS unset: all lockevent counters compile out.
//! - Lock contention tracepoints absent: trace_contended_release and friends
//!   compile out.
//! - CONFIG_DEBUG_LIST=y: list insertion/removal validate through
//!   __list_add_valid_or_report/__list_del_entry_valid_or_report; list_del
//!   poisons, __list_del_entry (inside list_move_tail) does not.
//! - HZ=250: RWSEM_WAIT_TIMEOUT = DIV_ROUND_UP(250, 250) = 1 jiffy.
//!
//! Object-verified layouts:
//! - struct rw_semaphore: count@0 (u64), owner@8 (u64), osq@0x10 (4),
//!   wait_lock@0x14 (4), first_waiter@0x18; size 0x20.
//! - struct rwsem_waiter: list.next@0, list.prev@8, task@0x10, type@0x18
//!   (u32 enum), timeout@0x20, handoff_set@0x28 (bool).
//! - task_struct: thread flags u64@0, __state@0x18, usage@0x28, flags@0x2c,
//!   prio i32@0x6c, on_cpu byte@0x34, sigset word0@0x608.
//! - wake_q_head: first@0 (WAKE_Q_TAIL=1), lastp@8.
//! - jiffies is the jiffies64 u64 object.
//! - set_current_state() is the xchg composition; __set_current_state() the
//!   plain store. smp_load_acquire/smp_store_release are plain movs on x86.
//! - TASK_INTERRUPTIBLE=1, TASK_UNINTERRUPTIBLE=2, TASK_KILLABLE=0x102.

#![allow(dead_code)]
#![allow(improper_ctypes)]

use core::sync::atomic::{AtomicU64, Ordering};

use kernel::ffi::{c_int, c_uint, c_ulong, c_void};

unsafe extern "C" {
    fn _raw_spin_lock_irq(lock: *mut c_void);
    fn _raw_spin_unlock_irq(lock: *mut c_void);
    fn _raw_spin_lock_irqsave(lock: *mut c_void) -> c_ulong;
    fn _raw_spin_unlock_irqrestore(lock: *mut c_void, flags: c_ulong);
    fn __list_add_valid_or_report(new: *mut c_void, prev: *mut c_void, next: *mut c_void) -> bool;
    fn __list_del_entry_valid_or_report(entry: *mut c_void) -> bool;
    fn osq_lock(lock: *mut c_void) -> bool;
    fn osq_unlock(lock: *mut c_void);
    fn wake_q_add(head: *mut c_void, task: *mut c_void);
    fn wake_q_add_safe(head: *mut c_void, task: *mut c_void);
    fn wake_up_q(head: *mut c_void);
    fn schedule_preempt_disabled();
    fn preempt_schedule_thunk();
    fn refcount_warn_saturate(refcnt: *mut c_void, kind: c_int);
    fn sched_clock() -> u64;

    #[link_name = "jiffies"]
    static JIFFIES: u64;
}

// ---- constants --------------------------------------------------------------

const RWSEM_READER_OWNED: u64 = 1 << 0;
const RWSEM_NONSPINNABLE: u64 = 1 << 1;
const RWSEM_OWNER_FLAGS_MASK: u64 = RWSEM_READER_OWNED | RWSEM_NONSPINNABLE;

const RWSEM_WRITER_LOCKED: u64 = 1 << 0;
const RWSEM_FLAG_WAITERS: u64 = 1 << 1;
const RWSEM_FLAG_HANDOFF: u64 = 1 << 2;
const RWSEM_FLAG_READFAIL: u64 = 1 << 63;

const RWSEM_READER_SHIFT: u32 = 8;
const RWSEM_READER_BIAS: u64 = 1 << RWSEM_READER_SHIFT;
const RWSEM_READER_MASK: u64 = !(RWSEM_READER_BIAS - 1);
const RWSEM_WRITER_MASK: u64 = RWSEM_WRITER_LOCKED;
const RWSEM_LOCK_MASK: u64 = RWSEM_WRITER_MASK | RWSEM_READER_MASK;
const RWSEM_READ_FAILED_MASK: u64 = RWSEM_WRITER_MASK
    | RWSEM_FLAG_WAITERS
    | RWSEM_FLAG_HANDOFF
    | RWSEM_FLAG_READFAIL;

const RWSEM_WAIT_TIMEOUT: u64 = 1; // DIV_ROUND_UP(HZ=250, 250)
const MAX_READERS_WAKEUP: u64 = 0x100;

const SEM_COUNT: usize = 0x0;
const SEM_OWNER: usize = 0x8;
const SEM_OSQ: usize = 0x10;
const SEM_WAIT_LOCK: usize = 0x14;
const SEM_FIRST_WAITER: usize = 0x18;

const WAITER_TASK: usize = 0x10;
const WAITER_TYPE: usize = 0x18;
const WAITER_TIMEOUT: usize = 0x20;
const WAITER_HANDOFF_SET: usize = 0x28;

const RWSEM_WAITING_FOR_WRITE: u32 = 0;
const RWSEM_WAITING_FOR_READ: u32 = 1;

const RWSEM_WAKE_ANY: u32 = 0;
const RWSEM_WAKE_READERS: u32 = 1;
const RWSEM_WAKE_READ_OWNED: u32 = 2;

const OWNER_NULL: u32 = 1 << 0;
const OWNER_WRITER: u32 = 1 << 1;
const OWNER_READER: u32 = 1 << 2;
const OWNER_NONSPINNABLE: u32 = 1 << 3;

const TASK_STATE: usize = 0x18;
const TASK_USAGE: usize = 0x28;
const TASK_FLAGS: usize = 0x2c;
const TASK_ON_CPU: usize = 0x34;
const TASK_PRIO: usize = 0x6c;
const TASK_SIGSET: usize = 0x608;

const TASK_INTERRUPTIBLE: c_uint = 0x1;
const TASK_UNINTERRUPTIBLE: c_uint = 0x2;
const TASK_WAKEKILL: c_uint = 0x100;
const TASK_KILLABLE: c_uint = TASK_WAKEKILL | TASK_UNINTERRUPTIBLE;
const TASK_RUNNING: c_uint = 0;

const TIF_NEED_RESCHED_MASK: u64 = 0x10;
const TIF_SIGPENDING_MASK: u64 = 0x2;
const TIF_NOTIFY_SIGNAL_MASK: u64 = 0x4;
const PF_NO_NOTIFY_SIGNAL: u32 = 0x0080_0000;
const MAX_RT_PRIO: i32 = 100;

const EINTR: c_int = 4;

const LIST_POISON1: u64 = 0xdead000000000100;
const LIST_POISON2: u64 = 0xdead000000000122;

const REFCOUNT_INC_LEAK: c_int = 1;
const REFCOUNT_ZERO_INC: c_int = 2;

const NSEC_PER_USEC: u64 = 1000;

// ---- x86-64 kernel primitive compositions -----------------------------------

/// const_current_task percpu read.
#[inline(always)]
unsafe fn current() -> *mut u8 {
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

/// Compiler barrier.
#[inline(always)]
unsafe fn barrier() {
    unsafe {
        core::arch::asm!("", options(att_syntax, nostack, preserves_flags));
    }
}

/// preempt_disable() — preempt_count increment plus compiler barrier.
#[inline(always)]
unsafe fn preempt_disable() {
    unsafe {
        core::arch::asm!(
            "incq %gs:__preempt_count(%rip)",
            options(att_syntax, nostack),
        );
        barrier();
    }
}

/// preempt_enable() — barrier, decrement, schedule thunk when hitting zero.
#[inline(always)]
unsafe fn preempt_enable() {
    unsafe {
        barrier();
        core::arch::asm!(
            "decq %gs:__preempt_count(%rip)",
            "jne 1f",
            "call preempt_schedule_thunk",
            "1:",
            options(att_syntax, nostack),
            clobber_abi("C"),
        );
    }
}

/// cpu_relax() — pause plus compiler barrier.
#[inline(always)]
unsafe fn cpu_relax() {
    unsafe {
        core::arch::asm!("pause", options(att_syntax, nostack));
        barrier();
    }
}

/// need_resched() — TIF_NEED_RESCHED (bit 4) of the thread flags u64 at task+0.
#[inline(always)]
unsafe fn need_resched() -> bool {
    unsafe {
        let tif = core::ptr::read_volatile(current() as *const u64);
        tif & TIF_NEED_RESCHED_MASK != 0
    }
}

/// owner_on_cpu() — the on_cpu byte at task+0x34; vcpu_is_preempted compiles
/// out entirely in this configuration.
#[inline(always)]
unsafe fn owner_on_cpu(owner: *mut u8) -> bool {
    unsafe { core::ptr::read_volatile(owner.add(TASK_ON_CPU) as *const u8) != 0 }
}

/// rt_or_dl_task(p) — p->prio < MAX_RT_PRIO(100).
#[inline(always)]
unsafe fn rt_or_dl_task(p: *mut u8) -> bool {
    unsafe { core::ptr::read_volatile(p.add(TASK_PRIO) as *const i32) < MAX_RT_PRIO }
}

/// signal_pending(p) — exact composition per include/linux/sched/signal.h.
#[inline(always)]
unsafe fn signal_pending(p: *mut u8) -> bool {
    unsafe {
        let tif = core::ptr::read_volatile(p as *const u64);
        if tif & TIF_NOTIFY_SIGNAL_MASK != 0 {
            let pf = core::ptr::read_volatile(p.add(TASK_FLAGS) as *const u32);
            if pf & PF_NO_NOTIFY_SIGNAL == 0 {
                return true;
            }
        }
        let tif2 = core::ptr::read_volatile(p as *const u64);
        tif2 & TIF_SIGPENDING_MASK != 0
    }
}

/// __fatal_signal_pending(p) — SIGKILL (bit 8 of sigset word 0 at task+0x608).
#[inline(always)]
unsafe fn fatal_signal_pending(p: *mut u8) -> bool {
    unsafe {
        let word = core::ptr::read_volatile(p.add(TASK_SIGSET) as *const u64);
        (word >> 8) & 1 != 0
    }
}

/// signal_pending_state() exact transcription.
#[inline(never)]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn signal_pending_state(state: c_uint, p: *mut u8) -> bool {
    unsafe {
        if state & (TASK_INTERRUPTIBLE | TASK_WAKEKILL) == 0 {
            return false;
        }
        if !signal_pending(p) {
            return false;
        }
        (state & TASK_INTERRUPTIBLE) != 0 || fatal_signal_pending(p)
    }
}

/// set_current_state() — smp_store_mb composition on task->__state.
#[inline(always)]
unsafe fn set_current_state(state: c_uint) {
    unsafe {
        let slot = current().add(TASK_STATE) as *mut u32;
        core::arch::asm!(
            "xchgl {0:e}, ({1})",
            inout(reg) state => _,
            in(reg) slot,
            options(att_syntax),
        );
    }
}

/// __set_current_state() — plain store on the current task's __state.
#[inline(always)]
unsafe fn __set_current_state(state: c_uint) {
    unsafe {
        core::ptr::write_volatile(current().add(TASK_STATE) as *mut u32, state);
    }
}

/// jiffies read — object-verified direct load of the jiffies u64.
#[inline(always)]
unsafe fn jiffies() -> u64 {
    unsafe { core::ptr::read_volatile(&raw const JIFFIES) }
}

/// time_after(a, b) — (long)((b) - (a)) < 0.
#[inline(always)]
fn time_after(a: u64, b: u64) -> bool {
    ((b.wrapping_sub(a)) as i64) < 0
}

// ---- atomic helpers -----------------------------------------------------------

#[inline(always)]
unsafe fn atomic_long_read(ptr: *const u64) -> u64 {
    unsafe { core::ptr::read_volatile(ptr) }
}

#[inline(always)]
unsafe fn atomic_long_set(ptr: *mut u64, val: u64) {
    unsafe { core::ptr::write_volatile(ptr, val) }
}

#[inline(always)]
unsafe fn atomic_long_fetch_add(val: u64, ptr: *mut u64) -> u64 {
    unsafe {
        let atomic = &*(ptr as *const AtomicU64);
        atomic.fetch_add(val, Ordering::Relaxed)
    }
}

#[inline(always)]
unsafe fn atomic_long_add(val: i64, ptr: *mut u64) {
    unsafe {
        let atomic = &*(ptr as *const AtomicU64);
        atomic.fetch_add(val as u64, Ordering::Relaxed);
    }
}

/// atomic_long_add_return_acquire — xadd composition returning the new value.
#[inline(always)]
unsafe fn atomic_long_add_return_acquire(val: u64, ptr: *mut u64) -> u64 {
    unsafe {
        let atomic = &*(ptr as *const AtomicU64);
        atomic.fetch_add(val, Ordering::Acquire).wrapping_add(val)
    }
}

/// atomic_long_add_return — same shape without the acquire annotation.
#[inline(always)]
unsafe fn atomic_long_add_return(val: i64, ptr: *mut u64) -> i64 {
    unsafe {
        let atomic = &*(ptr as *const AtomicU64);
        atomic
            .fetch_add(val as u64, Ordering::Relaxed)
            .wrapping_add(val as u64) as i64
    }
}

/// atomic_long_fetch_add_release — xadd composition returning the old value.
#[inline(always)]
unsafe fn atomic_long_fetch_add_release(val: i64, ptr: *mut u64) -> u64 {
    unsafe {
        let atomic = &*(ptr as *const AtomicU64);
        atomic.fetch_add(val as u64, Ordering::Release)
    }
}

/// atomic_long_add_return_release — xadd composition returning the new value.
#[inline(always)]
unsafe fn atomic_long_add_return_release(val: i64, ptr: *mut u64) -> i64 {
    unsafe {
        let atomic = &*(ptr as *const AtomicU64);
        atomic
            .fetch_add(val as u64, Ordering::Release)
            .wrapping_add(val as u64) as i64
    }
}

/// atomic_long_try_cmpxchg_acquire — cmpxchg loop primitive with the exact
/// kernel semantics: on failure the observed value is written into `old`.
#[inline(always)]
unsafe fn try_cmpxchg_acquire(ptr: *mut u64, old: &mut u64, new: u64) -> bool {
    unsafe {
        let atomic = &*(ptr as *const AtomicU64);
        match atomic.compare_exchange(*old, new, Ordering::Acquire, Ordering::Relaxed) {
            Ok(_) => true,
            Err(actual) => {
                *old = actual;
                false
            }
        }
    }
}

/// atomic_long_try_cmpxchg — relaxed-ordering variant.
#[inline(always)]
unsafe fn try_cmpxchg(ptr: *mut u64, old: &mut u64, new: u64) -> bool {
    unsafe {
        let atomic = &*(ptr as *const AtomicU64);
        match atomic.compare_exchange(*old, new, Ordering::Relaxed, Ordering::Relaxed) {
            Ok(_) => true,
            Err(actual) => {
                *old = actual;
                false
            }
        }
    }
}

/// atomic_long_or — lock orq composition.
#[inline(always)]
unsafe fn atomic_long_or(bits: u64, ptr: *mut u64) {
    unsafe {
        let atomic = &*(ptr as *const AtomicU64);
        atomic.fetch_or(bits, Ordering::Relaxed);
    }
}

/// atomic_long_andnot — lock andq composition.
#[inline(always)]
unsafe fn atomic_long_andnot(bits: u64, ptr: *mut u64) {
    unsafe {
        let atomic = &*(ptr as *const AtomicU64);
        atomic.fetch_and(!bits, Ordering::Relaxed);
    }
}

/// get_task_struct() — refcount_inc composition on the usage counter.
#[inline(always)]
unsafe fn get_task_struct(task: *mut u8) -> *mut u8 {
    unsafe {
        let refcnt = task.add(TASK_USAGE) as *mut i32;
        let atomic = &*(refcnt as *const core::sync::atomic::AtomicI32);
        let old = atomic.fetch_add(1, Ordering::Relaxed);
        if old == 0 {
            refcount_warn_saturate(refcnt as *mut c_void, REFCOUNT_ZERO_INC);
        } else if (old | old.wrapping_add(1)) < 0 {
            refcount_warn_saturate(refcnt as *mut c_void, REFCOUNT_INC_LEAK);
        }
        task
    }
}

// ---- list operations with CONFIG_DEBUG_LIST validation -----------------------

/// struct list_head twin links.
#[repr(C)]
struct list_head {
    next: *mut list_head,
    prev: *mut list_head,
}

/// list_add_tail(new, head) — __list_add(new, head->prev, head) with validation.
#[inline(never)]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn list_add_tail(new: *mut list_head, head: *mut list_head) {
    unsafe {
        let prev = (*head).prev;
        if __list_add_valid_or_report(
            new as *mut c_void,
            prev as *mut c_void,
            head as *mut c_void,
        ) {
            core::ptr::write_volatile(&raw mut (*head).prev, new);
            core::ptr::write_volatile(&raw mut (*new).next, head);
            core::ptr::write_volatile(&raw mut (*new).prev, prev);
            core::ptr::write_volatile(&raw mut (*prev).next, new);
        }
    }
}

/// __list_del_entry(entry) — validation and unlinking, no poisoning.
#[inline(never)]
#[inline(never)]
#[no_mangle]
unsafe fn __list_del_entry(entry: *mut list_head) {
    unsafe {
        if __list_del_entry_valid_or_report(entry as *mut c_void) {
            let next = (*entry).next;
            let prev = (*entry).prev;
            core::ptr::write_volatile(&raw mut (*next).prev, prev);
            core::ptr::write_volatile(&raw mut (*prev).next, next);
        }
    }
}

/// list_del(entry) — validate, unlink and unconditional poisoning.
#[inline(always)]
unsafe fn list_del(entry: *mut list_head) {
    unsafe {
        __list_del_entry(entry);
        core::ptr::write_volatile(&raw mut (*entry).next, LIST_POISON1 as *mut list_head);
        core::ptr::write_volatile(&raw mut (*entry).prev, LIST_POISON2 as *mut list_head);
    }
}

/// list_move_tail(list, head) — __list_del_entry + list_add_tail, no poison.
#[inline(always)]
unsafe fn list_move_tail(list: *mut list_head, head: *mut list_head) {
    unsafe {
        __list_del_entry(list);
        list_add_tail(list, head);
    }
}

// ---- rwsem core ---------------------------------------------------------------

/// struct rwsem_waiter — the on-stack waiter record.
#[repr(C)]
struct rwsem_waiter {
    list: list_head,
    task: *mut u8,
    typ: u32,
    _pad: u32,
    timeout: u64,
    handoff_set: bool,
}

/// rwsem_set_owner() — store current into the owner field.
#[inline(always)]
unsafe fn rwsem_set_owner(sem: *mut u8) {
    unsafe { atomic_long_set(sem.add(SEM_OWNER) as *mut u64, current() as u64) }
}

/// rwsem_clear_owner() — clear the owner field.
#[inline(always)]
unsafe fn rwsem_clear_owner(sem: *mut u8) {
    unsafe { atomic_long_set(sem.add(SEM_OWNER) as *mut u64, 0) }
}

/// rwsem_test_oflags() — test flags in the owner field.
#[inline(always)]
unsafe fn rwsem_test_oflags(sem: *mut u8, flags: u64) -> bool {
    unsafe { atomic_long_read(sem.add(SEM_OWNER) as *const u64) & flags != 0 }
}

/// __rwsem_set_reader_owned() — owner | READER_OWNED, preserving NONSPINNABLE.
#[inline(always)]
unsafe fn __rwsem_set_reader_owned(sem: *mut u8, owner: *mut u8) {
    unsafe {
        let ownerp = sem.add(SEM_OWNER) as *mut u64;
        let val = (owner as u64)
            | RWSEM_READER_OWNED
            | (atomic_long_read(ownerp as *const u64) & RWSEM_NONSPINNABLE);
        atomic_long_set(ownerp, val);
    }
}

/// rwsem_set_reader_owned() — set the current task as the reader owner.
#[inline(never)]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn rwsem_set_reader_owned(sem: *mut u8) {
    unsafe { __rwsem_set_reader_owned(sem, current()) }
}

/// rwsem_set_nonspinnable() — set NONSPINNABLE when READER_OWNED remains set.
#[inline(never)]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn rwsem_set_nonspinnable(sem: *mut u8) {
    unsafe {
        let ownerp = sem.add(SEM_OWNER) as *mut u64;
        let mut owner = atomic_long_read(ownerp as *const u64);
        loop {
            if owner & RWSEM_READER_OWNED == 0 {
                break;
            }
            if owner & RWSEM_NONSPINNABLE != 0 {
                break;
            }
            let nval = owner | RWSEM_NONSPINNABLE;
            if try_cmpxchg(ownerp, &mut owner, nval) {
                break;
            }
        }
    }
}

/// rwsem_read_trylock() — speculatively take the read lock; *cntp receives
/// the post-increment count for the slowpath handoff.
#[inline(never)]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn rwsem_read_trylock(sem: *mut u8, cntp: *mut u64) -> bool {
    unsafe {
        let countp = sem.add(SEM_COUNT) as *mut u64;
        let cnt = atomic_long_add_return_acquire(RWSEM_READER_BIAS, countp);
        core::ptr::write_volatile(cntp, cnt);

        // WARN_ON_ONCE(*cntp < 0) — output compiled out, condition still gates.
        if (cnt as i64) < 0 {
            rwsem_set_nonspinnable(sem);
        }

        if cnt & RWSEM_READ_FAILED_MASK == 0 {
            rwsem_set_reader_owned(sem);
            return true;
        }

        false
    }
}

/// rwsem_write_trylock() — cmpxchg an unlocked count to writer-locked.
#[inline(always)]
unsafe fn rwsem_write_trylock(sem: *mut u8) -> bool {
    unsafe {
        let countp = sem.add(SEM_COUNT) as *mut u64;
        let mut tmp: u64 = 0; // RWSEM_UNLOCKED_VALUE
        if try_cmpxchg_acquire(countp, &mut tmp, RWSEM_WRITER_LOCKED) {
            rwsem_set_owner(sem);
            return true;
        }
        false
    }
}

/// rwsem_owner_flags() — owner task pointer plus the embedded flags.
#[inline(always)]
unsafe fn rwsem_owner_flags(sem: *mut u8, pflags: *mut u64) -> *mut u8 {
    unsafe {
        let owner = atomic_long_read(sem.add(SEM_OWNER) as *const u64);
        core::ptr::write_volatile(pflags, owner & RWSEM_OWNER_FLAGS_MASK);
        (owner & !RWSEM_OWNER_FLAGS_MASK) as *mut u8
    }
}

/// __init_rwsem — initialize an rwsem at runtime.
///
/// # Safety
///
/// Upstream kernel interface contract.
#[no_mangle]
pub unsafe extern "C" fn __init_rwsem(
    sem: *mut c_void,
    _name: *const core::ffi::c_char,
    _key: *mut c_void,
) {
    unsafe {
        // atomic_long_set(count, RWSEM_UNLOCKED_VALUE); owner zero; osq zero;
        // wait_lock zero; first_waiter NULL — the object-verified zero fill.
        let s = sem as *mut u8;
        core::ptr::write_volatile(s as *mut u64, 0);
        core::ptr::write_volatile(s.add(0x8) as *mut u64, 0);
        core::ptr::write_volatile(s.add(0x10) as *mut u32, 0);
        core::ptr::write_volatile(s.add(0x14) as *mut u32, 0);
        core::ptr::write_volatile(s.add(0x18) as *mut u64, 0);
    }
}

/// __rwsem_del_waiter() — unlink a waiter, maintaining first_waiter.
/// Returns false when the list became empty.
#[inline(always)]
unsafe fn __rwsem_del_waiter(sem: *mut u8, waiter: *mut rwsem_waiter) -> bool {
    unsafe {
        let lp = &raw mut (*waiter).list;
        // list_empty(&waiter->list): next points back at itself.
        if core::ptr::read_volatile(&raw const (*lp).next) == lp {
            core::ptr::write_volatile(
                sem.add(SEM_FIRST_WAITER) as *mut *mut rwsem_waiter,
                core::ptr::null_mut(),
            );
            return false;
        }

        if core::ptr::read_volatile(sem.add(SEM_FIRST_WAITER) as *const *mut rwsem_waiter) == waiter
        {
            // first_waiter = list_first_entry(&waiter->list): list at offset 0.
            let next = core::ptr::read_volatile(&raw const (*lp).next);
            core::ptr::write_volatile(
                sem.add(SEM_FIRST_WAITER) as *mut *mut rwsem_waiter,
                next as *mut rwsem_waiter,
            );
        }
        list_del(lp);

        true
    }
}

/// rwsem_del_waiter() — remove a waiter, clearing HANDOFF|WAITERS when the
/// list empties. Returns true if the wait list is not empty afterwards.
#[inline(always)]
unsafe fn rwsem_del_waiter(sem: *mut u8, waiter: *mut rwsem_waiter) -> bool {
    unsafe {
        if __rwsem_del_waiter(sem, waiter) {
            return true;
        }
        atomic_long_andnot(
            RWSEM_FLAG_HANDOFF | RWSEM_FLAG_WAITERS,
            sem.add(SEM_COUNT) as *mut u64,
        );
        false
    }
}

/// next_waiter() — the waiter after `waiter` in the ring, NULL past the end.
#[inline(always)]
unsafe fn next_waiter(sem: *mut u8, waiter: *mut rwsem_waiter) -> *mut rwsem_waiter {
    unsafe {
        let next = core::ptr::read_volatile(&raw const (*waiter).list.next) as *mut rwsem_waiter;
        if next == core::ptr::read_volatile(sem.add(SEM_FIRST_WAITER) as *const *mut rwsem_waiter) {
            return core::ptr::null_mut();
        }
        next
    }
}

/// rwsem_mark_wake() — the wake machinery: handoff processing, reader
/// batch-grant through the temporary wlist, count adjustment and the
/// wake_q collection pass.
#[inline(never)]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn rwsem_mark_wake(sem: *mut u8, wake_type: u32, wake_q: *mut c_void) {
    unsafe {
        let countp = sem.add(SEM_COUNT) as *mut u64;

        // Peek at the queue head waiter.
        let mut waiter = core::ptr::read_volatile(
            sem.add(SEM_FIRST_WAITER) as *const *mut rwsem_waiter
        );

        if (*waiter).typ == RWSEM_WAITING_FOR_WRITE {
            if wake_type == RWSEM_WAKE_ANY {
                wake_q_add(wake_q, (*waiter).task as *mut c_void);
            }
            return;
        }

        // No reader wakeup if there are too many of them already.
        if (atomic_long_read(countp as *const u64) as i64) < 0 {
            return;
        }

        let mut adjustment: u64;
        if wake_type != RWSEM_WAKE_READ_OWNED {
            adjustment = RWSEM_READER_BIAS;
            let oldcount = atomic_long_fetch_add(adjustment, countp);
            if oldcount & RWSEM_WRITER_MASK != 0 {
                // Writers stole it: maybe demand the handoff.
                if time_after(jiffies(), (*waiter).timeout) {
                    if oldcount & RWSEM_FLAG_HANDOFF == 0 {
                        adjustment = adjustment.wrapping_sub(RWSEM_FLAG_HANDOFF);
                    }
                    (*waiter).handoff_set = true;
                }

                atomic_long_add((0u64.wrapping_sub(adjustment)) as i64, countp);
                return;
            }
            // Reader-owned indication for spinners, copying NONSPINNABLE.
            __rwsem_set_reader_owned(sem, (*waiter).task);
        } else {
            // adjustment stays 0 for the READ_OWNED path (r12d zeroed in the
            // pristine object).
            adjustment = 0;
        }

        // Pass 1: collect read waiters into wlist and count them.
        let mut wlist = list_head {
            next: core::ptr::null_mut(),
            prev: core::ptr::null_mut(),
        };
        let whead = &raw mut wlist;
        core::ptr::write_volatile(&raw mut (*whead).next, whead);
        core::ptr::write_volatile(&raw mut (*whead).prev, whead);

        let mut woken: u64 = 0;
        loop {
            let next = next_waiter(sem, waiter);
            if (*waiter).typ == RWSEM_WAITING_FOR_READ {
                woken = woken.wrapping_add(1);
                list_move_tail(&raw mut (*waiter).list, whead);
                if core::ptr::read_volatile(sem.add(SEM_FIRST_WAITER) as *const *mut rwsem_waiter)
                    == waiter
                {
                    core::ptr::write_volatile(
                        sem.add(SEM_FIRST_WAITER) as *mut *mut rwsem_waiter,
                        next,
                    );
                }

                if woken >= MAX_READERS_WAKEUP {
                    break;
                }
            }
            if next.is_null() {
                break;
            }
            waiter = next;
        }

        adjustment = woken
            .wrapping_mul(RWSEM_READER_BIAS)
            .wrapping_sub(adjustment);

        let oldcount = atomic_long_read(countp as *const u64);
        if core::ptr::read_volatile(sem.add(SEM_FIRST_WAITER) as *const *mut rwsem_waiter)
            .is_null()
        {
            // Implies rwsem_del_waiter() for the drained list.
            adjustment = adjustment.wrapping_sub(RWSEM_FLAG_WAITERS);
            if oldcount & RWSEM_FLAG_HANDOFF != 0 {
                adjustment = adjustment.wrapping_sub(RWSEM_FLAG_HANDOFF);
            }
        } else if woken != 0 {
            // Readers woken: writers no longer need to be forced off.
            if oldcount & RWSEM_FLAG_HANDOFF != 0 {
                adjustment = adjustment.wrapping_sub(RWSEM_FLAG_HANDOFF);
            }
        }

        if adjustment != 0 {
            atomic_long_add(adjustment as i64, countp);
        }

        // Pass 2: reference, clear and queue each collected waiter.
        let mut pos = core::ptr::read_volatile(&raw const (*whead).next) as *mut rwsem_waiter;
        while pos as *mut list_head != whead {
            let nxt = core::ptr::read_volatile(&raw const (*pos).list.next) as *mut rwsem_waiter;
            let tsk = (*pos).task;
            get_task_struct(tsk);
            // smp_store_release(&waiter->task, NULL) — plain store on x86.
            core::ptr::write_volatile(&raw mut (*pos).task, core::ptr::null_mut());
            wake_q_add_safe(wake_q, tsk as *mut c_void);
            pos = nxt;
        }
    }
}

/// rwsem_del_wake_waiter() — remove a waiter and wake the remainder when it
/// was the head waiter. Releases wait_lock. Used on the signal-exit paths.
#[inline(never)]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn rwsem_del_wake_waiter(sem: *mut u8, waiter: *mut rwsem_waiter, wake_q: *mut c_void) {
    unsafe {
        let first =
            core::ptr::read_volatile(sem.add(SEM_FIRST_WAITER) as *const *mut rwsem_waiter) == waiter;

        // wake_q_init(wake_q)
        wake_q_init(wake_q as *mut u64);

        if rwsem_del_waiter(sem, waiter) && first {
            rwsem_mark_wake(sem, RWSEM_WAKE_ANY, wake_q);
        }
        _raw_spin_unlock_irq(sem.add(SEM_WAIT_LOCK) as *mut c_void);
        // wake_q_empty: first == WAKE_Q_TAIL(1)
        if core::ptr::read_volatile(wake_q as *const u64) != 1 {
            wake_up_q(wake_q);
        }
    }
}

/// rwsem_try_write_lock() — attempt the write lock from the queue head,
/// honoring/setting the handoff bit; implies rwsem_del_waiter on success.
#[inline(always)]
unsafe fn rwsem_try_write_lock(sem: *mut u8, waiter: *mut rwsem_waiter) -> bool {
    unsafe {
        let countp = sem.add(SEM_COUNT) as *mut u64;
        let first =
            core::ptr::read_volatile(sem.add(SEM_FIRST_WAITER) as *const *mut rwsem_waiter);

        let mut count = atomic_long_read(countp as *const u64);
        let mut new: u64;
        loop {
            let has_handoff = count & RWSEM_FLAG_HANDOFF != 0;

            if has_handoff {
                // Honor handoff; yield unless the first waiter set it.
                if (*first).handoff_set && waiter != first {
                    return false;
                }
            }

            new = count;

            if count & RWSEM_LOCK_MASK != 0 {
                // Locked: maybe demand the handoff bit.
                if has_handoff
                    || (!rt_or_dl_task((*waiter).task) && !time_after(jiffies(), (*waiter).timeout))
                {
                    return false;
                }

                new |= RWSEM_FLAG_HANDOFF;
            } else {
                new |= RWSEM_WRITER_LOCKED;
                new &= !RWSEM_FLAG_HANDOFF;

                // list_empty(&first->list)
                let fl = &raw mut (*first).list;
                if core::ptr::read_volatile(&raw const (*fl).next) == fl {
                    new &= !RWSEM_FLAG_WAITERS;
                }
            }

            if try_cmpxchg_acquire(countp, &mut count, new) {
                break;
            }
        }

        if new & RWSEM_FLAG_HANDOFF != 0 {
            (*first).handoff_set = true;
            return false;
        }

        // Acquired: fully implies rwsem_del_waiter() on success.
        __rwsem_del_waiter(sem, waiter);

        rwsem_set_owner(sem);
        true
    }
}

// ---- optimistic spinning -------------------------------------------------------

/// rwsem_try_write_lock_unqueued() — steal the write lock before queueing.
#[inline(always)]
unsafe fn rwsem_try_write_lock_unqueued(sem: *mut u8) -> bool {
    unsafe {
        let countp = sem.add(SEM_COUNT) as *mut u64;
        let mut count = atomic_long_read(countp as *const u64);

        while count & (RWSEM_LOCK_MASK | RWSEM_FLAG_HANDOFF) == 0 {
            let nval = count | RWSEM_WRITER_LOCKED;
            if try_cmpxchg_acquire(countp, &mut count, nval) {
                rwsem_set_owner(sem);
                return true;
            }
        }
        false
    }
}

/// rwsem_can_spin_on_owner() — initial check for entering the spin loop.
#[inline(always)]
unsafe fn rwsem_can_spin_on_owner(sem: *mut u8) -> bool {
    unsafe {
        if need_resched() {
            return false;
        }

        // preempt-disabled context keeps the owner task memory valid.
        let mut flags: u64 = 0;
        let owner = rwsem_owner_flags(sem, &raw mut flags);
        // Don't check the read-owner as the entry may be stale.
        if (flags & RWSEM_NONSPINNABLE) != 0
            || (!owner.is_null()
                && (flags & RWSEM_READER_OWNED) == 0
                && !owner_on_cpu(owner))
        {
            return false;
        }

        true
    }
}

/// rwsem_owner_state() — classify the owner state.
#[inline(always)]
fn rwsem_owner_state(owner: *mut u8, flags: u64) -> u32 {
    if flags & RWSEM_NONSPINNABLE != 0 {
        return OWNER_NONSPINNABLE;
    }
    if flags & RWSEM_READER_OWNED != 0 {
        return OWNER_READER;
    }
    if !owner.is_null() {
        OWNER_WRITER
    } else {
        OWNER_NULL
    }
}

/// rwsem_spin_on_owner() — spin while a writer owner keeps running.
#[inline(never)]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn rwsem_spin_on_owner(sem: *mut u8) -> u32 {
    unsafe {
        let mut flags: u64 = 0;
        let owner = rwsem_owner_flags(sem, &raw mut flags);
        let mut state = rwsem_owner_state(owner, flags);
        if state != OWNER_WRITER {
            return state;
        }

        loop {
            // Even with the handoff bit set a waiting writer may become the
            // owner and then be spinnable: keep spinning.
            let mut new_flags: u64 = 0;
            let new = rwsem_owner_flags(sem, &raw mut new_flags);
            if new != owner || new_flags != flags {
                state = rwsem_owner_state(new, new_flags);
                break;
            }

            // on_cpu dereference ordered after the owner re-check.
            barrier();

            if need_resched() || !owner_on_cpu(owner) {
                state = OWNER_NONSPINNABLE;
                break;
            }

            cpu_relax();
        }

        state
    }
}

/// rwsem_rspin_threshold() — reader-owned spinning time limit:
/// (10 + nr_readers/2)us capped at 30 readers, in sched_clock units.
#[inline(always)]
unsafe fn rwsem_rspin_threshold(sem: *mut u8) -> u64 {
    unsafe {
        let count = atomic_long_read(sem.add(SEM_COUNT) as *const u64);
        let mut readers = (count >> RWSEM_READER_SHIFT) as i32;
        if readers > 30 {
            readers = 30;
        }
        let delta = ((20i32.wrapping_add(readers)) as u64).wrapping_mul(NSEC_PER_USEC) / 2;

        sched_clock().wrapping_add(delta)
    }
}

/// rwsem_optimistic_spin() — osq-mediated write-lock spinning.
#[inline(always)]
unsafe fn rwsem_optimistic_spin(sem: *mut u8) -> bool {
    unsafe {
        let mut taken = false;
        let mut prev_owner_state: u32 = OWNER_NULL;
        let mut loopcount: i32 = 0;
        let mut rspin_threshold: u64 = 0;

        // sem->wait_lock must not be held when doing optimistic spinning.
        if !osq_lock(sem.add(SEM_OSQ) as *mut c_void) {
            return false;
        }

        loop {
            let owner_state = rwsem_spin_on_owner(sem);
            if owner_state == OWNER_NONSPINNABLE {
                break;
            }

            // Try to acquire the lock.
            taken = rwsem_try_write_lock_unqueued(sem);
            if taken {
                break;
            }

            // Time-based reader-owned rwsem optimistic spinning.
            if owner_state == OWNER_READER {
                if prev_owner_state != OWNER_READER {
                    if rwsem_test_oflags(sem, RWSEM_NONSPINNABLE) {
                        break;
                    }
                    rspin_threshold = rwsem_rspin_threshold(sem);
                    loopcount = 0;
                } else {
                    loopcount = loopcount.wrapping_add(1);
                    if loopcount & 0xf == 0 && sched_clock() > rspin_threshold {
                        rwsem_set_nonspinnable(sem);
                        break;
                    }
                }
            }

            // RT tasks cannot spin on unknown/non-writer owners indefinitely.
            if owner_state != OWNER_WRITER {
                if need_resched() {
                    break;
                }
                if rt_or_dl_task(current()) && prev_owner_state != OWNER_WRITER {
                    break;
                }
            }
            prev_owner_state = owner_state;

            cpu_relax();
        }
        osq_unlock(sem.add(SEM_OSQ) as *mut c_void);

        taken
    }
}

/// clear_nonspinnable() — clear NONSPINNABLE when the reader count reaches 0.
#[inline(always)]
unsafe fn clear_nonspinnable(sem: *mut u8) {
    unsafe {
        if rwsem_test_oflags(sem, RWSEM_NONSPINNABLE) {
            atomic_long_andnot(RWSEM_NONSPINNABLE, sem.add(SEM_OWNER) as *mut u64);
        }
    }
}

/// rwsem_cond_wake_waiter() — wake queue-front waiters when the lock owner
/// is not a writer.
#[inline(never)]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn rwsem_cond_wake_waiter(sem: *mut u8, count: u64, wake_q: *mut c_void) {
    unsafe {
        if count & RWSEM_WRITER_MASK != 0 {
            return;
        }

        let wake_type;
        if count & RWSEM_READER_MASK != 0 {
            wake_type = RWSEM_WAKE_READERS;
        } else {
            wake_type = RWSEM_WAKE_ANY;
            clear_nonspinnable(sem);
        }
        rwsem_mark_wake(sem, wake_type, wake_q);
    }
}

// ---- wake_q helpers --------------------------------------------------------------

/// Initialize a wake_q head in place: first = WAKE_Q_TAIL(1), lastp = &first.
#[inline(always)]
unsafe fn wake_q_init(head: *mut u64) {
    unsafe {
        core::ptr::write_volatile(head, 1);
        core::ptr::write_volatile(head.add(1), head as u64);
    }
}

// ---- slowpaths (sched.text) -------------------------------------------------------

/// rwsem_down_read_slowpath() — wait for the read lock to be granted.
/// Returns sem on success or ERR_PTR(-EINTR).
#[inline(never)]
#[link_section = ".sched.text"]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn rwsem_down_read_slowpath(sem: *mut u8, count: u64, state: c_uint) -> *mut u8 {
    unsafe {
        let countp = sem.add(SEM_COUNT) as *mut u64;
        let mut adjustment: i64 = (0u64.wrapping_sub(RWSEM_READER_BIAS)) as i64;
        let rcnt = (count as i64) >> RWSEM_READER_SHIFT;
        // DEFINE_WAKE_Q(wake_q)
        let mut wake_q = [1u64, 0u64];
        wake_q[1] = &raw mut wake_q[0] as u64;
        let wake_qp = wake_q.as_mut_ptr() as *mut c_void;

        // No optimistic stealing when the lock is very likely reader-owned.
        if (atomic_long_read(sem.add(SEM_OWNER) as *const u64) & RWSEM_READER_OWNED) != 0
            && rcnt > 1
            && count & RWSEM_WRITER_LOCKED == 0
        {
            // falls through to queueing below
        } else if count & (RWSEM_WRITER_LOCKED | RWSEM_FLAG_HANDOFF) == 0 {
            // Reader optimistic lock stealing.
            rwsem_set_reader_owned(sem);

            // Wake other readers when this is the first reader.
            if rcnt == 1 && count & RWSEM_FLAG_WAITERS != 0 {
                _raw_spin_lock_irq(sem.add(SEM_WAIT_LOCK) as *mut c_void);
                if !core::ptr::read_volatile(sem.add(SEM_FIRST_WAITER) as *const *mut rwsem_waiter)
                    .is_null()
                {
                    rwsem_mark_wake(sem, RWSEM_WAKE_READ_OWNED, wake_qp);
                }
                _raw_spin_unlock_irq(sem.add(SEM_WAIT_LOCK) as *mut c_void);
                wake_up_q(wake_qp);
            }
            return sem;
        }

        // queue:
        let mut waiter = rwsem_waiter {
            list: list_head {
                next: core::ptr::null_mut(),
                prev: core::ptr::null_mut(),
            },
            task: current(),
            typ: RWSEM_WAITING_FOR_READ,
            _pad: 0,
            timeout: jiffies().wrapping_add(RWSEM_WAIT_TIMEOUT),
            handoff_set: false,
        };
        let waiter_ptr = &raw mut waiter;
        let _ = waiter.task;
        let _ = waiter.timeout;
        let _ = waiter.handoff_set;

        _raw_spin_lock_irq(sem.add(SEM_WAIT_LOCK) as *mut c_void);
        let first = core::ptr::read_volatile(sem.add(SEM_FIRST_WAITER) as *const *mut rwsem_waiter);
        if first.is_null() {
            // Empty queue: exit immediately unless write-locked; the
            // READER_BIAS was already added by rwsem_read_trylock.
            if atomic_long_read(countp as *const u64) & RWSEM_WRITER_MASK == 0 {
                // smp_acquire__after_ctrl_dep — compiler barrier on x86.
                barrier();
                _raw_spin_unlock_irq(sem.add(SEM_WAIT_LOCK) as *mut c_void);
                rwsem_set_reader_owned(sem);
                return sem;
            }
            adjustment = adjustment.wrapping_add(RWSEM_FLAG_WAITERS as i64);
            // INIT_LIST_HEAD(&waiter.list): self-linked.
            let lp = &raw mut (*waiter_ptr).list;
            core::ptr::write_volatile(&raw mut (*lp).next, lp);
            core::ptr::write_volatile(&raw mut (*lp).prev, lp);
            core::ptr::write_volatile(
                sem.add(SEM_FIRST_WAITER) as *mut *mut rwsem_waiter,
                waiter_ptr,
            );
        } else {
            list_add_tail(&raw mut (*waiter_ptr).list, &raw mut (*first).list);
        }

        // Now waiting on the lock, but no longer actively locking.
        let count_now = atomic_long_add_return(adjustment, countp) as u64;

        rwsem_cond_wake_waiter(sem, count_now, wake_qp);
        _raw_spin_unlock_irq(sem.add(SEM_WAIT_LOCK) as *mut c_void);

        if core::ptr::read_volatile(wake_q.as_mut_ptr()) != 1 {
            wake_up_q(wake_qp);
        }

        set_current_state(state);

        // wait to be given the lock
        loop {
            // smp_load_acquire(&waiter.task) — plain load on x86; matches
            // rwsem_mark_wake()'s smp_store_release().
            if core::ptr::read_volatile(&raw const (*waiter_ptr).task).is_null() {
                break;
            }
            if signal_pending_state(state, current()) {
                _raw_spin_lock_irq(sem.add(SEM_WAIT_LOCK) as *mut c_void);
                if !core::ptr::read_volatile(&raw const (*waiter_ptr).task).is_null() {
                    // out_nolock:
                    rwsem_del_wake_waiter(sem, waiter_ptr, wake_qp);
                    __set_current_state(TASK_RUNNING);
                    return (-(EINTR) as i64) as u64 as *mut u8;
                }
                _raw_spin_unlock_irq(sem.add(SEM_WAIT_LOCK) as *mut c_void);
                // Ordered by sem->wait_lock against rwsem_mark_wake().
                break;
            }
            schedule_preempt_disabled();
            set_current_state(state);
        }

        __set_current_state(TASK_RUNNING);
        sem
    }
}

/// rwsem_down_write_slowpath() — wait until the write lock is acquired.
/// Returns sem on success or ERR_PTR(-EINTR).
#[inline(never)]
#[link_section = ".sched.text"]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn rwsem_down_write_slowpath(sem: *mut u8, state: c_uint) -> *mut u8 {
    unsafe {
        // DEFINE_WAKE_Q(wake_q)
        let mut wake_q = [1u64, 0u64];
        wake_q[1] = &raw mut wake_q[0] as u64;
        let wake_qp = wake_q.as_mut_ptr() as *mut c_void;

        // Optimistic spinning and lock stealing before queueing.
        if rwsem_can_spin_on_owner(sem) && rwsem_optimistic_spin(sem) {
            // rwsem_optimistic_spin() implies ACQUIRE on success.
            return sem;
        }

        let mut waiter = rwsem_waiter {
            list: list_head {
                next: core::ptr::null_mut(),
                prev: core::ptr::null_mut(),
            },
            task: current(),
            typ: RWSEM_WAITING_FOR_WRITE,
            _pad: 0,
            timeout: jiffies().wrapping_add(RWSEM_WAIT_TIMEOUT),
            handoff_set: false,
        };
        let waiter_ptr = &raw mut waiter;
        let _ = waiter.task;
        let _ = waiter.timeout;
        let _ = waiter.handoff_set;

        _raw_spin_lock_irq(sem.add(SEM_WAIT_LOCK) as *mut c_void);

        let first = core::ptr::read_volatile(sem.add(SEM_FIRST_WAITER) as *const *mut rwsem_waiter);
        if !first.is_null() {
            list_add_tail(&raw mut (*waiter_ptr).list, &raw mut (*first).list);
            rwsem_cond_wake_waiter(sem, atomic_long_read(sem.add(SEM_COUNT) as *const u64), wake_qp);
            if core::ptr::read_volatile(wake_q.as_mut_ptr()) != 1 {
                // Minimize wait_lock hold time across large reader wakes.
                _raw_spin_unlock_irq(sem.add(SEM_WAIT_LOCK) as *mut c_void);
                wake_up_q(wake_qp);
                _raw_spin_lock_irq(sem.add(SEM_WAIT_LOCK) as *mut c_void);
            }
        } else {
            // INIT_LIST_HEAD(&waiter.list): self-linked.
            let lp = &raw mut (*waiter_ptr).list;
            core::ptr::write_volatile(&raw mut (*lp).next, lp);
            core::ptr::write_volatile(&raw mut (*lp).prev, lp);
            core::ptr::write_volatile(
                sem.add(SEM_FIRST_WAITER) as *mut *mut rwsem_waiter,
                waiter_ptr,
            );
            atomic_long_or(RWSEM_FLAG_WAITERS, sem.add(SEM_COUNT) as *mut u64);
        }

        // wait until we successfully acquire the lock
        set_current_state(state);

        loop {
            if rwsem_try_write_lock(sem, waiter_ptr) {
                // rwsem_try_write_lock() implies ACQUIRE on success.
                break;
            }

            _raw_spin_unlock_irq(sem.add(SEM_WAIT_LOCK) as *mut c_void);

            if signal_pending_state(state, current()) {
                // out_nolock:
                __set_current_state(TASK_RUNNING);
                _raw_spin_lock_irq(sem.add(SEM_WAIT_LOCK) as *mut c_void);
                rwsem_del_wake_waiter(sem, waiter_ptr, wake_qp);
                return (-(EINTR) as i64) as u64 as *mut u8;
            }

            // After setting the handoff bit, spin on owner to accelerate
            // lock transfer; OWNER_NULL means retry the trylock.
            let mut skip_schedule = false;
            if core::ptr::read_volatile(&raw const (*waiter_ptr).handoff_set) {
                let owner_state = rwsem_spin_on_owner(sem);
                if owner_state == OWNER_NULL {
                    skip_schedule = true;
                }
            }

            if !skip_schedule {
                schedule_preempt_disabled();
                set_current_state(state);
            }
            // trylock_again:
            _raw_spin_lock_irq(sem.add(SEM_WAIT_LOCK) as *mut c_void);
        }

        __set_current_state(TASK_RUNNING);
        _raw_spin_unlock_irq(sem.add(SEM_WAIT_LOCK) as *mut c_void);
        sem
    }
}

/// rwsem_wake() — wake waiters after an up_* release. The caller has
/// decremented the active part of count already.
#[inline(never)]
unsafe fn rwsem_wake(sem: *mut u8) {
    unsafe {
        // DEFINE_WAKE_Q(wake_q)
        let mut wake_q = [1u64, 0u64];
        wake_q[1] = &raw mut wake_q[0] as u64;
        let wake_qp = wake_q.as_mut_ptr() as *mut c_void;

        let lockp = sem.add(SEM_WAIT_LOCK) as *mut c_void;
        let flags = _raw_spin_lock_irqsave(lockp);

        if !core::ptr::read_volatile(sem.add(SEM_FIRST_WAITER) as *const *mut rwsem_waiter)
            .is_null()
        {
            rwsem_mark_wake(sem, RWSEM_WAKE_ANY, wake_qp);
        }

        _raw_spin_unlock_irqrestore(lockp, flags);
        wake_up_q(wake_qp);
    }
}

/// rwsem_downgrade_wake() — wake readers at the queue front on downgrade.
#[inline(never)]
unsafe fn rwsem_downgrade_wake(sem: *mut u8) {
    unsafe {
        let mut wake_q = [1u64, 0u64];
        wake_q[1] = &raw mut wake_q[0] as u64;
        let wake_qp = wake_q.as_mut_ptr() as *mut c_void;

        let lockp = sem.add(SEM_WAIT_LOCK) as *mut c_void;
        let flags = _raw_spin_lock_irqsave(lockp);

        if !core::ptr::read_volatile(sem.add(SEM_FIRST_WAITER) as *const *mut rwsem_waiter)
            .is_null()
        {
            rwsem_mark_wake(sem, RWSEM_WAKE_READ_OWNED, wake_qp);
        }

        _raw_spin_unlock_irqrestore(lockp, flags);
        wake_up_q(wake_qp);
    }
}

// ---- internal lock operations ---------------------------------------------------

/// __down_read_common() — preempt-disabled read trylock with slowpath.
#[inline(always)]
unsafe fn __down_read_common(sem: *mut u8, state: c_int) -> c_int {
    unsafe {
        let mut ret: c_int = 0;
        let mut count: u64 = 0;

        preempt_disable();
        if !rwsem_read_trylock(sem, &raw mut count) {
            let r = rwsem_down_read_slowpath(sem, count, state as c_uint);
            // IS_ERR: unsigned >= (unsigned long)-4095
            if (r as u64) >= 0xfffffffffffff001u64 {
                ret = -(EINTR);
                // goto out
                preempt_enable();
                return ret;
            }
        }
        preempt_enable();
        ret
    }
}

/// __down_read_trylock() — cmpxchg loop reader trylock.
#[inline(never)]
unsafe fn __down_read_trylock_impl(sem: *mut u8) -> c_int {
    unsafe {
        let mut ret: c_int = 0;

        preempt_disable();
        let countp = sem.add(SEM_COUNT) as *mut u64;
        let mut tmp = atomic_long_read(countp as *const u64);
        while tmp & RWSEM_READ_FAILED_MASK == 0 {
            let nval = tmp.wrapping_add(RWSEM_READER_BIAS);
            if try_cmpxchg_acquire(countp, &mut tmp, nval) {
                rwsem_set_reader_owned(sem);
                ret = 1;
                break;
            }
        }
        preempt_enable();
        ret
    }
}

/// __down_write_common() — preempt-disabled write trylock with slowpath.
#[inline(always)]
unsafe fn __down_write_common(sem: *mut u8, state: c_int) -> c_int {
    unsafe {
        let mut ret: c_int = 0;

        preempt_disable();
        if !rwsem_write_trylock(sem) {
            let r = rwsem_down_write_slowpath(sem, state as c_uint);
            if (r as u64) >= 0xfffffffffffff001u64 {
                ret = -(EINTR);
            }
        }
        preempt_enable();
        ret
    }
}

// ---- exported entry points --------------------------------------------------------

/// down_read - acquire the rwsem for reading.
///
/// # Safety
///
/// Upstream kernel interface contract.
#[no_mangle]
#[link_section = ".sched.text"]
pub unsafe extern "C" fn down_read(sem: *mut c_void) {
    unsafe {
        // LOCK_CONTENDED reduces to __down_read without lockdep.
        __down_read_common(sem as *mut u8, TASK_UNINTERRUPTIBLE as c_int);
    }
}

/// down_read_interruptible - acquire the rwsem for reading, interruptible.
///
/// # Safety
///
/// Upstream kernel interface contract.
#[no_mangle]
#[link_section = ".sched.text"]
pub unsafe extern "C" fn down_read_interruptible(sem: *mut c_void) -> c_int {
    unsafe {
        let err = __down_read_common(sem as *mut u8, TASK_INTERRUPTIBLE as c_int);
        if err != 0 {
            return -(EINTR);
        }
        0
    }
}

/// down_read_killable - acquire the rwsem for reading, killable.
///
/// # Safety
///
/// Upstream kernel interface contract.
#[no_mangle]
#[link_section = ".sched.text"]
pub unsafe extern "C" fn down_read_killable(sem: *mut c_void) -> c_int {
    unsafe {
        let err = __down_read_common(sem as *mut u8, TASK_KILLABLE as c_int);
        if err != 0 {
            return -(EINTR);
        }
        0
    }
}

/// down_read_trylock - trylock for reading: 1 on success, 0 on contention.
///
/// # Safety
///
/// Upstream kernel interface contract.
#[no_mangle]
pub unsafe extern "C" fn down_read_trylock(sem: *mut c_void) -> c_int {
    unsafe { __down_read_trylock_impl(sem as *mut u8) }
}

/// down_write - acquire the rwsem for writing.
///
/// # Safety
///
/// Upstream kernel interface contract.
#[no_mangle]
#[link_section = ".sched.text"]
pub unsafe extern "C" fn down_write(sem: *mut c_void) {
    unsafe {
        __down_write_common(sem as *mut u8, TASK_UNINTERRUPTIBLE as c_int);
    }
}

/// down_write_killable - acquire the rwsem for writing, killable.
///
/// # Safety
///
/// Upstream kernel interface contract.
#[no_mangle]
#[link_section = ".sched.text"]
pub unsafe extern "C" fn down_write_killable(sem: *mut c_void) -> c_int {
    unsafe {
        let err = __down_write_common(sem as *mut u8, TASK_KILLABLE as c_int);
        if err != 0 {
            return -(EINTR);
        }
        0
    }
}

/// down_write_trylock - trylock for writing: 1 on success, 0 on contention.
///
/// # Safety
///
/// Upstream kernel interface contract.
#[no_mangle]
pub unsafe extern "C" fn down_write_trylock(sem: *mut c_void) -> c_int {
    unsafe {
        preempt_disable();
        let ret = rwsem_write_trylock(sem as *mut u8) as c_int;
        preempt_enable();
        ret
    }
}

/// up_read - release a read lock.
///
/// # Safety
///
/// Upstream kernel interface contract.
#[no_mangle]
pub unsafe extern "C" fn up_read(sem: *mut c_void) {
    unsafe {
        let s = sem as *mut u8;
        preempt_disable();
        // rwsem_clear_reader_owned compiles out in this configuration.
        let tmp =
            atomic_long_add_return_release(-(RWSEM_READER_BIAS as i64), s.add(SEM_COUNT) as *mut u64)
                as u64;
        if tmp & (RWSEM_LOCK_MASK | RWSEM_FLAG_WAITERS) == RWSEM_FLAG_WAITERS {
            clear_nonspinnable(s);
            rwsem_wake(s);
        }
        preempt_enable();
    }
}

/// up_write - release a write lock.
///
/// # Safety
///
/// Upstream kernel interface contract.
#[no_mangle]
pub unsafe extern "C" fn up_write(sem: *mut c_void) {
    unsafe {
        let s = sem as *mut u8;
        preempt_disable();
        rwsem_clear_owner(s);
        let tmp = atomic_long_fetch_add_release(
            -(RWSEM_WRITER_LOCKED as i64),
            s.add(SEM_COUNT) as *mut u64,
        );
        if tmp & RWSEM_FLAG_WAITERS != 0 {
            rwsem_wake(s);
        }
        preempt_enable();
    }
}

/// downgrade_write - downgrade a write lock to a read lock.
///
/// # Safety
///
/// Upstream kernel interface contract.
#[no_mangle]
pub unsafe extern "C" fn downgrade_write(sem: *mut c_void) {
    unsafe {
        let s = sem as *mut u8;
        preempt_disable();
        let tmp = atomic_long_fetch_add_release(
            (RWSEM_READER_BIAS as i64) - (RWSEM_WRITER_LOCKED as i64),
            s.add(SEM_COUNT) as *mut u64,
        );
        rwsem_set_reader_owned(s);
        if tmp & RWSEM_FLAG_WAITERS != 0 {
            rwsem_downgrade_wake(s);
        }
        preempt_enable();
    }
}

// ---- section emission ------------------------------------------------------------

// Empty .data and .bss sections — GCC emits them even without content.
core::arch::global_asm!(
    ".section .data,\"aw\"",
    ".previous",
    ".section .bss,\"aw\",@nobits",
    ".previous",
);

// Export records in exact source order; all plain (non-GPL) exports.
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol___init_rwsem:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad __init_rwsem",
    "__export_symbol_down_read:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad down_read",
    "__export_symbol_down_read_interruptible:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad down_read_interruptible",
    "__export_symbol_down_read_killable:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad down_read_killable",
    "__export_symbol_down_read_trylock:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad down_read_trylock",
    "__export_symbol_down_write:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad down_write",
    "__export_symbol_down_write_killable:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad down_write_killable",
    "__export_symbol_down_write_trylock:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad down_write_trylock",
    "__export_symbol_up_read:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad up_read",
    "__export_symbol_up_write:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad up_write",
    "__export_symbol_downgrade_write:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad downgrade_write",
    ".previous",
);

// __ADDRESSABLE entries, object-verified reverse order of the exports.
core::arch::global_asm!(
    ".section \".discard.addressable\", \"aw\"",
    ".balign 8",
    "__UNIQUE_ID_addressable_downgrade_write_315:",
    ".quad downgrade_write",
    "__UNIQUE_ID_addressable_up_write_314:",
    ".quad up_write",
    "__UNIQUE_ID_addressable_up_read_313:",
    ".quad up_read",
    "__UNIQUE_ID_addressable_down_write_trylock_312:",
    ".quad down_write_trylock",
    "__UNIQUE_ID_addressable_down_write_killable_311:",
    ".quad down_write_killable",
    "__UNIQUE_ID_addressable_down_write_310:",
    ".quad down_write",
    "__UNIQUE_ID_addressable_down_read_trylock_309:",
    ".quad down_read_trylock",
    "__UNIQUE_ID_addressable_down_read_killable_308:",
    ".quad down_read_killable",
    "__UNIQUE_ID_addressable_down_read_interruptible_307:",
    ".quad down_read_interruptible",
    "__UNIQUE_ID_addressable_down_read_306:",
    ".quad down_read",
    "__UNIQUE_ID_addressable___init_rwsem_297:",
    ".quad __init_rwsem",
    ".previous",
);
