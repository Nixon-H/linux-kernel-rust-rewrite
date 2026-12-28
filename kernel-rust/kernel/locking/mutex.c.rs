// SPDX-License-Identifier: GPL-2.0-only
//! Object-verified transcription of Linux 7.3.7 `kernel/locking/mutex.c`.
//!
//! Mutexes: blocking mutual exclusion locks.
//!
//! Started by Ingo Molnar:
//!   Copyright (C) 2004, 2005, 2006 Red Hat, Inc., Ingo Molnar <mingo@redhat.com>
//!   (upstream attribution preserved)
//!
//! Config-verified compositions in this build (decoded against pristine mutex.o):
//! - CONFIG_PREEMPT_RT unset: the whole file is active in native mode.
//! - CONFIG_DEBUG_MUTEXES unset: debug_mutex_* compile out, no ->magic member,
//!   MUTEX_WARN_ON evaporates.
//! - CONFIG_DEBUG_LOCK_ALLOC unset: all lockdep annotations (mutex_acquire_nest,
//!   lock_acquired, lock_contended, mutex_release, mutex_init_lockdep) compile
//!   out; mutex_init_generic is the exported initializer.
//! - CONFIG_MUTEX_SPIN_ON_OWNER=y: osq optimistic spinning is active.
//! - CONFIG_SCHED_PROXY_EXEC unset: sched_proxy_exec() constant-folds to false;
//!   every blocked_donor branch evaporates.
//! - CONFIG_DETECT_HUNG_TASK unset: hung_task_set_blocker/clear_blocker compile out.
//! - CONFIG_TRACEPOINTS/lock contention instrumentation absent: trace_contention_*,
//!   lock_contended branches compile out; only the weak arch hooks remain.
//! - CONFIG_DEBUG_LIST=y: list insertion/removal validate through
//!   __list_add_valid_or_report/__list_del_entry_valid_or_report.
//! - might_sleep() compiles out (CONFIG_DEBUG_ATOMIC_SLEEP unset).
//!
//! Object-verified layouts:
//! - struct mutex: owner@0 (u64), wait_lock@8 (4), osq@0xc (4), first_waiter@0x10.
//! - struct mutex_waiter: list.next@0, list.prev@8, task@0x10, ww_ctx@0x18.
//! - struct ww_mutex: base@0 (mutex, 24 bytes), ctx@0x18.
//! - struct ww_acquire_ctx: task@0, stamp@8, acquired@0x10 (u32),
//!   wounded@0x14 (u16), is_wait_die@0x16 (u16).
//! - task_struct offsets: thread flags u64@0 (TIF_NEED_RESCHED bit4 = 0x10),
//!   __state@0x18, usage refcount@0x28, on_cpu byte@0x34, flags@0x2c,
//!   pending.signal word@0x608 (SIGKILL = bit8 of word0), blocked_on@0x650,
//!   blocked_lock@0x658, rcu head@0x788.
//! - wake_q_head: first@0 (WAKE_Q_TAIL=1), lastp@8.
//! - set_current_state() is the smp_store_mb composition (xchg);
//!   __set_current_state() is the plain store.
//! - smp_mb() is `lock addl $0,-4(%rsp)`.
//! - TASK_INTERRUPTIBLE=1, TASK_UNINTERRUPTIBLE=2, TASK_KILLABLE=0x102,
//!   TASK_WAKEKILL=0x100.
//! - errno values: EINTR=4, EDEADLK=35, EALREADY=114.

#![allow(dead_code)]
#![allow(improper_ctypes)]

use core::sync::atomic::{AtomicU64, Ordering};

use kernel::ffi::{c_int, c_uint, c_ulong, c_void};

unsafe extern "C" {
    fn _raw_spin_lock(lock: *mut c_void);
    fn _raw_spin_unlock(lock: *mut c_void);
    fn _raw_spin_lock_irqsave(lock: *mut c_void) -> c_ulong;
    fn _raw_spin_unlock_irqrestore(lock: *mut c_void, flags: c_ulong);
    fn __list_add_valid_or_report(new: *mut c_void, prev: *mut c_void, next: *mut c_void) -> bool;
    fn __list_del_entry_valid_or_report(entry: *mut c_void) -> bool;
    fn osq_lock(lock: *mut c_void) -> bool;
    fn osq_unlock(lock: *mut c_void);
    fn wake_q_add(head: *mut c_void, task: *mut c_void);
    fn wake_up_q(head: *mut c_void);
    fn wake_up_process(task: *mut c_void);
    fn schedule_preempt_disabled();
    fn preempt_schedule_thunk();
    fn refcount_warn_saturate(refcnt: *mut c_void, kind: c_int);
    fn call_rcu(head: *mut c_void, func: Option<unsafe extern "C" fn(*mut c_void)>);
    fn io_schedule_prepare() -> c_int;
    fn io_schedule_finish(token: c_int);

    fn __put_task_struct_rcu_cb(head: *mut c_void);
}

// ---- constants --------------------------------------------------------------

const MUTEX_FLAG_WAITERS: u64 = 0x01;
const MUTEX_FLAG_HANDOFF: u64 = 0x02;
const MUTEX_FLAG_PICKUP: u64 = 0x04;
const MUTEX_FLAGS: u64 = 0x07;

const MUTEX_WAIT_LOCK: usize = 0x8;
const MUTEX_OSQ: usize = 0xc;
const MUTEX_FIRST_WAITER: usize = 0x10;

const WW_MUTEX_CTX: usize = 0x18;

const WWCTX_STAMP: usize = 0x8;
const WWCTX_ACQUIRED: usize = 0x10;
const WWCTX_WOUNDED: usize = 0x14;
const WWCTX_IS_WAIT_DIE: usize = 0x16;

const WAITER_TASK: usize = 0x10;
const WAITER_WW_CTX: usize = 0x18;

const TASK_STATE: usize = 0x18;
const TASK_USAGE: usize = 0x28;
const TASK_FLAGS: usize = 0x2c;
const TASK_ON_CPU: usize = 0x34;
const TASK_SIGSET: usize = 0x608;
const TASK_BLOCKED_ON: usize = 0x650;
const TASK_BLOCKED_LOCK: usize = 0x658;
const TASK_RCU: usize = 0x788;

const TASK_INTERRUPTIBLE: c_uint = 0x1;
const TASK_UNINTERRUPTIBLE: c_uint = 0x2;
const TASK_WAKEKILL: c_uint = 0x100;
const TASK_KILLABLE: c_uint = TASK_WAKEKILL | TASK_UNINTERRUPTIBLE;
const TASK_RUNNING: c_uint = 0;

const TIF_NEED_RESCHED_MASK: u64 = 0x10;
const TIF_SIGPENDING_MASK: u64 = 0x2;
const TIF_NOTIFY_SIGNAL_MASK: u64 = 0x4;
const PF_NO_NOTIFY_SIGNAL: u32 = 0x0080_0000;

const EINTR: c_int = 4;
const EDEADLK: c_int = 35;
const EALREADY: c_int = 114;

const LIST_POISON1: u64 = 0xdead000000000100;
const LIST_POISON2: u64 = 0xdead000000000122;

// refcount_warn_saturate kinds, object-verified immediates.
const REFCOUNT_INC_LEAK: c_int = 1;
const REFCOUNT_ZERO_INC: c_int = 2;
const REFCOUNT_DEC_UNDERFLOW: c_int = 3;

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

/// smp_mb() — object-verified `lock addl $0,-4(%rsp)` composition.
#[inline(always)]
unsafe fn smp_mb() {
    unsafe {
        core::arch::asm!(
            "lock addl $0x0, -4(%rsp)",
            options(att_syntax),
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
        // smp_store_mb lowers to xchg on x86: a full-barrier store.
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

/// set_current_state() variant for an explicit task object (used on current
/// only upstream, but kept layout-exact).
#[inline(always)]
unsafe fn set_task_state(task: *mut u8, state: c_uint) {
    unsafe {
        let slot = task.add(TASK_STATE) as *mut u32;
        core::arch::asm!(
            "xchgl {0:e}, ({1})",
            inout(reg) state => _,
            in(reg) slot,
            options(att_syntax),
        );
    }
}

// ---- atomic helpers over the owner word --------------------------------------

#[inline(always)]
unsafe fn atomic_long_read(ptr: *const u64) -> u64 {
    unsafe { core::ptr::read_volatile(ptr) }
}

/// atomic_long_try_cmpxchg_acquire — exact cmpxchg semantics: on failure the
/// current value is written back into `old`.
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

/// atomic_long_try_cmpxchg_release — same shape with release ordering.
#[inline(always)]
unsafe fn try_cmpxchg_release(ptr: *mut u64, old: &mut u64, new: u64) -> bool {
    unsafe {
        let atomic = &*(ptr as *const AtomicU64);
        match atomic.compare_exchange(*old, new, Ordering::Release, Ordering::Relaxed) {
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

// ---- task reference counting (get_task_struct/put_task_struct) ---------------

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

/// put_task_struct() — refcount_dec_and_test with RCU-free on the final put.
#[inline(always)]
unsafe fn put_task_struct(task: *mut u8) {
    unsafe {
        let refcnt = task.add(TASK_USAGE) as *mut i32;
        let atomic = &*(refcnt as *const core::sync::atomic::AtomicI32);
        let old = atomic.fetch_sub(1, Ordering::Relaxed);
        if old == 1 {
            call_rcu(
                task.add(TASK_RCU) as *mut c_void,
                Some(__put_task_struct_rcu_cb),
            );
        } else if old <= 0 {
            refcount_warn_saturate(refcnt as *mut c_void, REFCOUNT_DEC_UNDERFLOW);
        }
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

/// list_del(entry) — validation, unlinking and unconditional poisoning.
#[inline(always)]
unsafe fn list_del(entry: *mut list_head) {
    unsafe {
        if __list_del_entry_valid_or_report(entry as *mut c_void) {
            let next = (*entry).next;
            let prev = (*entry).prev;
            core::ptr::write_volatile(&raw mut (*next).prev, prev);
            core::ptr::write_volatile(&raw mut (*prev).next, next);
        }
        core::ptr::write_volatile(&raw mut (*entry).next, LIST_POISON1 as *mut list_head);
        core::ptr::write_volatile(&raw mut (*entry).prev, LIST_POISON2 as *mut list_head);
    }
}

// ---- mutex core ---------------------------------------------------------------

/// struct mutex_waiter — the on-stack waiter record.
#[repr(C)]
struct mutex_waiter {
    list: list_head,
    task: *mut u8,
    ww_ctx: *mut u8,
}

/// __mutex_owner() — owner task pointer with the lock null-check composition.
#[inline(always)]
unsafe fn __mutex_owner(lock: *mut u8) -> *mut u8 {
    unsafe {
        if lock.is_null() {
            return core::ptr::null_mut();
        }
        (atomic_long_read(lock as *const u64) & !MUTEX_FLAGS) as *mut u8
    }
}

/// __owner_task() — strip the flag bits.
#[inline(always)]
fn __owner_task(owner: u64) -> u64 {
    owner & !MUTEX_FLAGS
}

/// __owner_flags() — isolate the flag bits.
#[inline(always)]
fn __owner_flags(owner: u64) -> u64 {
    owner & MUTEX_FLAGS
}

/// mutex_is_locked() - is the mutex locked?
///
/// # Safety
///
/// Upstream kernel interface contract.
#[no_mangle]
pub unsafe extern "C" fn mutex_is_locked(lock: *mut c_void) -> bool {
    unsafe { !__mutex_owner(lock as *mut u8).is_null() }
}

/// mutex_init_generic() - initialize a mutex at runtime.
///
/// # Safety
///
/// Upstream kernel interface contract.
#[no_mangle]
pub unsafe extern "C" fn mutex_init_generic(lock: *mut c_void) {
    unsafe {
        // atomic_long_set(&lock->owner, 0); raw_spinlock_init stores zero;
        // osq tail zero; first_waiter NULL — the object-verified zero fill.
        core::ptr::write_volatile(lock as *mut u64, 0);
        core::ptr::write_volatile((lock as *mut u8).add(0x8) as *mut u32, 0);
        core::ptr::write_volatile((lock as *mut u8).add(0xc) as *mut u32, 0);
        core::ptr::write_volatile((lock as *mut u8).add(0x10) as *mut u64, 0);
    }
}

/// mutex_get_owner() - owner task bits without the flag bits.
///
/// # Safety
///
/// Upstream kernel internal interface contract; do not use the return value
/// as a pointer directly.
#[no_mangle]
pub unsafe extern "C" fn mutex_get_owner(lock: *mut c_void) -> c_ulong {
    unsafe {
        let owner = atomic_long_read(lock as *const u64);
        __owner_task(owner) as c_ulong
    }
}

/// __mutex_trylock_common() — the core trylock/handoff loop.
/// Returns __mutex_owner(lock) on failure or NULL on success.
#[inline(never)]
unsafe fn __mutex_trylock_common(lock: *mut u8, handoff: bool) -> *mut u8 {
    unsafe {
        let curr = current() as u64;
        let ownerp = lock as *mut u64;
        let mut owner = atomic_long_read(ownerp);
        loop {
            // must loop, can race against a flag
            let mut flags = __owner_flags(owner);
            let mut task = owner & !MUTEX_FLAGS;

            if task != 0 {
                if flags & MUTEX_FLAG_PICKUP != 0 {
                    if task != curr {
                        break;
                    }
                    flags &= !MUTEX_FLAG_PICKUP;
                } else if handoff {
                    if flags & MUTEX_FLAG_HANDOFF != 0 {
                        break;
                    }
                    flags |= MUTEX_FLAG_HANDOFF;
                } else {
                    break;
                }
            } else {
                task = curr;
            }

            if try_cmpxchg_acquire(ownerp, &mut owner, task | flags) {
                if task == curr {
                    return core::ptr::null_mut();
                }
                break;
            }
        }

        __owner_task(owner) as *mut u8
    }
}

/// __mutex_trylock() — actual trylock for any unlocked state.
#[inline(never)]
unsafe fn __mutex_trylock(lock: *mut u8) -> bool {
    unsafe { __mutex_trylock_common(lock, false).is_null() }
}

/// __mutex_trylock_or_handoff() — trylock or set HANDOFF.
#[inline(always)]
unsafe fn __mutex_trylock_or_handoff(lock: *mut u8, handoff: bool) -> bool {
    unsafe { __mutex_trylock_common(lock, handoff).is_null() }
}

/// __mutex_trylock_or_owner() — trylock variant returning owner on failure.
#[inline(always)]
unsafe fn __mutex_trylock_or_owner(lock: *mut u8) -> *mut u8 {
    unsafe { __mutex_trylock_common(lock, false) }
}

/// __mutex_trylock_fast() — uncontended cmpxchg fast path.
#[inline(always)]
unsafe fn __mutex_trylock_fast(lock: *mut u8) -> bool {
    unsafe {
        let curr = current() as u64;
        let ownerp = lock as *mut u64;
        let atomic = &*(ownerp as *const AtomicU64);
        atomic
            .compare_exchange(0, curr, Ordering::Acquire, Ordering::Relaxed)
            .is_ok()
    }
}

/// __mutex_unlock_fast() — uncontended release fast path.
#[inline(always)]
unsafe fn __mutex_unlock_fast(lock: *mut u8) -> bool {
    unsafe {
        let curr = current() as u64;
        let ownerp = lock as *mut u64;
        let atomic = &*(ownerp as *const AtomicU64);
        atomic
            .compare_exchange(curr, 0, Ordering::Release, Ordering::Relaxed)
            .is_ok()
    }
}

#[inline(always)]
unsafe fn __mutex_set_flag(lock: *mut u8, flag: u64) {
    unsafe { atomic_long_or(flag, lock as *mut u64) }
}

#[inline(always)]
unsafe fn __mutex_clear_flag(lock: *mut u8, flag: u64) {
    unsafe { atomic_long_andnot(flag, lock as *mut u64) }
}

/// __mutex_add_waiter() — add to the wait list; FIFO tail or before pos,
/// setting WAITERS on the first waiter. (hung task/debug hooks compile out.)
unsafe fn __mutex_add_waiter(lock: *mut u8, waiter: *mut mutex_waiter, pos: *mut mutex_waiter) {
    unsafe {
        let first = core::ptr::read_volatile(
            lock.add(MUTEX_FIRST_WAITER) as *const *mut mutex_waiter
        );

        if !pos.is_null() {
            // Insert waiter before pos; if pos was first, waiter becomes first.
            list_add_tail(&raw mut (*waiter).list, &raw mut (*pos).list);
            if pos == first {
                core::ptr::write_volatile(
                    lock.add(MUTEX_FIRST_WAITER) as *mut *mut mutex_waiter,
                    waiter,
                );
            }
            return;
        }

        if !first.is_null() {
            list_add_tail(&raw mut (*waiter).list, &raw mut (*first).list);
            return;
        }

        // INIT_LIST_HEAD(&waiter->list): self-linked empty entry.
        let lp = &raw mut (*waiter).list;
        core::ptr::write_volatile(&raw mut (*lp).next, lp);
        core::ptr::write_volatile(&raw mut (*lp).prev, lp);
        core::ptr::write_volatile(
            lock.add(MUTEX_FIRST_WAITER) as *mut *mut mutex_waiter,
            waiter,
        );
        __mutex_set_flag(lock, MUTEX_FLAG_WAITERS);
    }
}

/// __mutex_remove_waiter() — drop a waiter, clearing flags when the list
/// empties. (debug/hung hooks compile out.)
#[inline(never)]
unsafe fn __mutex_remove_waiter(lock: *mut u8, waiter: *mut mutex_waiter) {
    unsafe {
        let lp = &raw mut (*waiter).list;
        // list_empty(&waiter->list): next points back at itself.
        if core::ptr::read_volatile(&raw const (*lp).next) == lp {
            __mutex_clear_flag(lock, MUTEX_FLAGS);
            core::ptr::write_volatile(
                lock.add(MUTEX_FIRST_WAITER) as *mut *mut mutex_waiter,
                core::ptr::null_mut(),
            );
        } else {
            if core::ptr::read_volatile(lock.add(MUTEX_FIRST_WAITER) as *const *mut mutex_waiter)
                == waiter
            {
                // first_waiter = list_next_entry(waiter, list): the next
                // waiter record — list is embedded at offset 0.
                let next = core::ptr::read_volatile(&raw const (*lp).next);
                core::ptr::write_volatile(
                    lock.add(MUTEX_FIRST_WAITER) as *mut *mut mutex_waiter,
                    next as *mut mutex_waiter,
                );
            }
            list_del(lp);
        }
    }
}

/// __mutex_handoff() — give ownership to a specific task (or regular unlock
/// when task is NULL), PICKUP on handoff, HANDOFF cleared, WAITERS preserved.
unsafe fn __mutex_handoff(lock: *mut u8, task: *mut u8) {
    unsafe {
        let ownerp = lock as *mut u64;
        let mut owner = atomic_long_read(ownerp);
        loop {
            let mut new = owner & MUTEX_FLAG_WAITERS;
            new |= task as u64;
            if !task.is_null() {
                new |= MUTEX_FLAG_PICKUP;
            }

            if try_cmpxchg_release(ownerp, &mut owner, new) {
                break;
            }
        }
    }
}

// ---- ww_mutex machinery (kernel/locking/ww_mutex.h, WW_RT unset) --------------

/// __ww_ctx_less() — FIFO order tie break; no RT priority composition here.
#[inline(always)]
fn __ww_ctx_less(a: *mut u8, b: *mut u8) -> bool {
    unsafe {
        let sa = core::ptr::read_volatile(a.add(WWCTX_STAMP) as *const u64) as i64;
        let sb = core::ptr::read_volatile(b.add(WWCTX_STAMP) as *const u64) as i64;
        sa.wrapping_sub(sb) > 0
    }
}

/// __ww_mutex_die() — Wait-Die; wake a lesser waiter so it can die.
/// Returns true whenever the class is wait-die (the die/wound short-circuit
/// breaker), exactly as upstream.
#[inline(never)]
unsafe fn __ww_mutex_die(
    _lock: *mut u8,
    waiter: *mut mutex_waiter,
    ww_ctx: *mut u8,
    wake_q: *mut c_void,
) -> bool {
    unsafe {
        if core::ptr::read_volatile(ww_ctx.add(WWCTX_IS_WAIT_DIE) as *const u16) == 0 {
            return false;
        }

        let wctx = (*waiter).ww_ctx;
        if core::ptr::read_volatile(wctx.add(WWCTX_ACQUIRED) as *const u32) > 0
            && __ww_ctx_less(wctx, ww_ctx)
        {
            // clear_task_blocked_on(waiter->task, lock) then queue the wake.
            clear_task_blocked_on((*waiter).task);
            wake_q_add(wake_q, (*waiter).task as *mut c_void);
        }

        true
    }
}

/// clear_task_blocked_on() — the isra composition: irqsave blocked_lock,
/// NULL the blocked_on pointer, restore. (The lock-argument wound/wait uses
/// is compiled away in the clone exactly as in the pristine object.)
#[inline(never)]
unsafe fn clear_task_blocked_on(task: *mut u8) {
    unsafe {
        let lockp = task.add(TASK_BLOCKED_LOCK) as *mut c_void;
        let flags = _raw_spin_lock_irqsave(lockp);
        core::ptr::write_volatile(
            task.add(TASK_BLOCKED_ON) as *mut *mut c_void,
            core::ptr::null_mut(),
        );
        _raw_spin_unlock_irqrestore(lockp, flags);
    }
}

/// __ww_mutex_wound() — Wound-Wait; wound a lesser holder context.
#[inline(never)]
unsafe fn __ww_mutex_wound(
    lock: *mut u8,
    ww_ctx: *mut u8,
    hold_ctx: *mut u8,
    wake_q: *mut c_void,
) -> bool {
    unsafe {
        let owner = __mutex_owner(lock);

        if hold_ctx.is_null() {
            return false;
        }
        if owner.is_null() {
            return false;
        }

        if core::ptr::read_volatile(ww_ctx.add(WWCTX_ACQUIRED) as *const u32) > 0
            && __ww_ctx_less(hold_ctx, ww_ctx)
        {
            core::ptr::write_volatile(hold_ctx.add(WWCTX_WOUNDED) as *mut u16, 1);

            if owner != current() {
                // Waking the mutex owner, possibly blocked elsewhere: NULL lock.
                clear_task_blocked_on(owner);
                wake_q_add(wake_q, owner as *mut c_void);
            }
            return true;
        }

        false
    }
}

/// __ww_mutex_check_waiters() — die/wound scan across the stamp-ordered list.
#[inline(never)]
unsafe fn __ww_mutex_check_waiters(lock: *mut u8, ww_ctx: *mut u8, wake_q: *mut c_void) {
    unsafe {
        let mut cur = core::ptr::read_volatile(
            lock.add(MUTEX_FIRST_WAITER) as *const *mut mutex_waiter
        );
        while !cur.is_null() {
            if !(*cur).ww_ctx.is_null() {
                if __ww_mutex_die(lock, cur, ww_ctx, wake_q)
                    || __ww_mutex_wound(lock, (*cur).ww_ctx, ww_ctx, wake_q)
                {
                    break;
                }
            }
            // __ww_waiter_next: next entry, stopping when the first repeats.
            let next = core::ptr::read_volatile(&raw const (*cur).list.next) as *mut mutex_waiter;
            if next
                == core::ptr::read_volatile(
                    lock.add(MUTEX_FIRST_WAITER) as *const *mut mutex_waiter
                )
            {
                break;
            }
            cur = next;
        }
    }
}

/// ww_mutex_lock_acquired() — account acquisition: acquired++, record ctx.
#[inline(always)]
unsafe fn ww_mutex_lock_acquired(ww: *mut u8, ww_ctx: *mut u8) {
    unsafe {
        let acq = ww_ctx.add(WWCTX_ACQUIRED) as *mut u32;
        core::ptr::write_volatile(acq, core::ptr::read_volatile(acq).wrapping_add(1));
        core::ptr::write_volatile(ww.add(WW_MUTEX_CTX) as *mut *mut u8, ww_ctx);
    }
}

/// ww_mutex_set_context_fastpath() — record ctx after a fast acquisition,
/// with the smp_mb pair before the waiters check.
#[inline(always)]
unsafe fn ww_mutex_set_context_fastpath(ww: *mut u8, ctx: *mut u8) {
    unsafe {
        // DEFINE_WAKE_Q(wake_q): first = WAKE_Q_TAIL(1), lastp = &first.
        let mut wake_q = [1usize, 0usize];
        wake_q[1] = &raw mut wake_q[0] as usize;

        ww_mutex_lock_acquired(ww, ctx);

        // The ctx update must be visible before the WAITERS check.
        smp_mb();

        // has_waiters = data_race(__ww_mutex_has_waiters(&lock->base))
        let owner = atomic_long_read(ww as *const u64);
        if owner & MUTEX_FLAG_WAITERS == 0 {
            return;
        }

        let lockp = ww.add(MUTEX_WAIT_LOCK) as *mut c_void;
        let flags = _raw_spin_lock_irqsave(lockp);
        __ww_mutex_check_waiters(ww, ctx, wake_q.as_mut_ptr() as *mut c_void);
        preempt_disable();
        _raw_spin_unlock_irqrestore(lockp, flags);
        wake_up_q(wake_q.as_mut_ptr() as *mut c_void);
        preempt_enable();
    }
}

/// __ww_mutex_kill() — EDEADLK when holding acquired locks.
#[inline(always)]
unsafe fn __ww_mutex_kill(_lock: *mut u8, ww_ctx: *mut u8) -> c_int {
    unsafe {
        if core::ptr::read_volatile(ww_ctx.add(WWCTX_ACQUIRED) as *const u32) > 0 {
            return -(EDEADLK);
        }
        0
    }
}

/// __ww_mutex_check_kill() — wound/deadlock check for the current acquire.
#[inline(always)]
unsafe fn __ww_mutex_check_kill(lock: *mut u8, waiter: *mut mutex_waiter, ctx: *mut u8) -> c_int {
    unsafe {
        let ww = lock; // ww_mutex embeds base at offset 0
        let hold_ctx = core::ptr::read_volatile(ww.add(WW_MUTEX_CTX) as *const *mut u8);

        if core::ptr::read_volatile(ctx.add(WWCTX_ACQUIRED) as *const u32) == 0 {
            return 0;
        }

        if core::ptr::read_volatile(ctx.add(WWCTX_IS_WAIT_DIE) as *const u16) == 0 {
            if core::ptr::read_volatile(ctx.add(WWCTX_WOUNDED) as *const u16) != 0 {
                return __ww_mutex_kill(lock, ctx);
            }
            return 0;
        }

        if !hold_ctx.is_null() && __ww_ctx_less(ctx, hold_ctx) {
            return __ww_mutex_kill(lock, ctx);
        }

        // Any context waiter ahead of us has an earlier stamp: kill ourself.
        // __ww_waiter_prev walk backwards from the waiter: prev(lock, w)
        // yields NULL once w reaches the first entry, so the first entry is
        // itself included in the scan exactly as upstream.
        let first = core::ptr::read_volatile(
            lock.add(MUTEX_FIRST_WAITER) as *const *mut mutex_waiter
        );
        if waiter != first {
            // list_prev_entry: list is embedded at offset 0.
            let mut cur =
                core::ptr::read_volatile(&raw const (*waiter).list.prev) as *mut mutex_waiter;
            loop {
                if !(*cur).ww_ctx.is_null() {
                    return __ww_mutex_kill(lock, ctx);
                }
                if cur == first {
                    break;
                }
                cur = core::ptr::read_volatile(&raw const (*cur).list.prev) as *mut mutex_waiter;
            }
        }

        0
    }
}

/// __ww_mutex_add_waiter() — insert in stamp order, waking/dying as needed.
#[inline(never)]
unsafe fn __ww_mutex_add_waiter(
    waiter: *mut mutex_waiter,
    lock: *mut u8,
    ww_ctx: *mut u8,
    wake_q: *mut c_void,
) -> c_int {
    unsafe {
        let mut pos: *mut mutex_waiter = core::ptr::null_mut();

        if ww_ctx.is_null() {
            __mutex_add_waiter(lock, waiter, core::ptr::null_mut());
            return 0;
        }

        let is_wait_die = core::ptr::read_volatile(ww_ctx.add(WWCTX_IS_WAIT_DIE) as *const u16) != 0;

        // Scan back from the last waiter.
        // __ww_waiter_last: first_waiter then its list.prev.
        let first = core::ptr::read_volatile(
            lock.add(MUTEX_FIRST_WAITER) as *const *mut mutex_waiter
        );
        let mut cur: *mut mutex_waiter = core::ptr::null_mut();
        if !first.is_null() {
            cur = core::ptr::read_volatile(&raw const (*first).list.prev) as *mut mutex_waiter;
        }

        while !cur.is_null() {
            if !(*cur).ww_ctx.is_null() {
                if __ww_ctx_less(ww_ctx, (*cur).ww_ctx) {
                    // Wait-Die: queueing behind an older context is pointless.
                    if is_wait_die {
                        let ret = __ww_mutex_kill(lock, ww_ctx);
                        if ret != 0 {
                            return ret;
                        }
                    }
                    break;
                }

                pos = cur;

                // Wait-Die: ensure younger waiters die.
                __ww_mutex_die(lock, cur, ww_ctx, wake_q);
            }

            // __ww_waiter_prev: terminate at the first entry.
            if cur == first {
                break;
            }
            let prev = core::ptr::read_volatile(&raw const (*cur).list.prev) as *mut mutex_waiter;
            cur = prev;
        }

        __mutex_add_waiter(lock, waiter, pos);

        if !is_wait_die {
            // Wound-Wait: wound the owner when it is younger. The smp_mb pairs
            // with ww_mutex_set_context_fastpath.
            smp_mb();
            let ww_ctx_now = core::ptr::read_volatile(lock.add(WW_MUTEX_CTX) as *const *mut u8);
            __ww_mutex_wound(lock, ww_ctx, ww_ctx_now, wake_q);
        }

        0
    }
}

// ---- optimistic spinning -------------------------------------------------------

/// ww_mutex_spin_on_owner() — ww-aware spin cancellation checks.
#[inline(always)]
unsafe fn ww_mutex_spin_on_owner(lock: *mut u8, ww_ctx: *mut u8, waiter: *mut mutex_waiter) -> bool {
    unsafe {
        // Deadlock detection forbids optimistic spinning once ctx is visible.
        if core::ptr::read_volatile(ww_ctx.add(WWCTX_ACQUIRED) as *const u32) > 0 {
            let ctx = core::ptr::read_volatile(lock.add(WW_MUTEX_CTX) as *const *mut u8);
            if !ctx.is_null() {
                return false;
            }
        }

        // Not yet on the wait list: cancel spinning when waiters appear.
        if waiter.is_null() && (atomic_long_read(lock as *const u64) & MUTEX_FLAG_WAITERS) != 0 {
            return false;
        }

        // Stop spinning when no longer the first waiter.
        if !waiter.is_null() {
            let first = core::ptr::read_volatile(
                lock.add(MUTEX_FIRST_WAITER) as *const *mut mutex_waiter
            );
            if first != waiter {
                return false;
            }
        }

        true
    }
}

/// mutex_spin_on_owner() — spin while the owner is running.
/// "owner" is entirely speculative and not reliable.
#[inline(never)]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn mutex_spin_on_owner(
    lock: *mut u8,
    owner: *mut u8,
    ww_ctx: *mut u8,
    waiter: *mut mutex_waiter,
) -> bool {
    unsafe {
        while __mutex_owner(lock) == owner {
            // owner->on_cpu dereference ordered after the owner re-check.
            barrier();

            if !owner_on_cpu(owner) || need_resched() {
                return false;
            }

            if !ww_ctx.is_null() && !ww_mutex_spin_on_owner(lock, ww_ctx, waiter) {
                return false;
            }

            cpu_relax();
        }
        true
    }
}

/// mutex_can_spin_on_owner() — initial check for entering the spin loop.
#[inline(never)]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn mutex_can_spin_on_owner(lock: *mut u8) -> bool {
    unsafe {
        if need_resched() {
            return false;
        }

        let owner = __mutex_owner(lock);
        if !owner.is_null() {
            return owner_on_cpu(owner);
        }

        true
    }
}

/// mutex_optimistic_spin() — osq-mediated spinning for acquisition.
#[inline(always)]
unsafe fn mutex_optimistic_spin(lock: *mut u8, ww_ctx: *mut u8, waiter: *mut mutex_waiter) -> bool {
    unsafe {
        if waiter.is_null() {
            if !mutex_can_spin_on_owner(lock) {
                return optimistic_spin_fail(lock);
            }
            if !osq_lock(lock.add(MUTEX_OSQ) as *mut c_void) {
                return optimistic_spin_fail(lock);
            }
        }

        loop {
            // Try to acquire the mutex...
            let owner = __mutex_trylock_or_owner(lock);
            if owner.is_null() {
                break;
            }

            // Owner exists: wait for release or sleep.
            if !mutex_spin_on_owner(lock, owner, ww_ctx, waiter) {
                if waiter.is_null() {
                    osq_unlock(lock.add(MUTEX_OSQ) as *mut c_void);
                }
                return optimistic_spin_fail(lock);
            }

            cpu_relax();
        }

        if waiter.is_null() {
            osq_unlock(lock.add(MUTEX_OSQ) as *mut c_void);
        }

        true
    }
}

/// The shared fail tail of mutex_optimistic_spin: reschedule when needed.
#[inline(never)]
unsafe fn optimistic_spin_fail(_lock: *mut u8) -> bool {
    unsafe {
        if need_resched() {
            // Force TASK_RUNNING in case we lost it, then reschedule.
            __set_current_state(TASK_RUNNING);
            schedule_preempt_disabled();
        }
        false
    }
}

// ---- wake_q composition helpers -------------------------------------------------

/// Initialize a wake_q head in place: first = WAKE_Q_TAIL(1), lastp = &first.
#[inline(always)]
unsafe fn wake_q_init(head: *mut u64) {
    unsafe {
        core::ptr::write_volatile(head, 1);
        core::ptr::write_volatile(head.add(1), head as u64);
    }
}

/// raw_spin_unlock_irqrestore_wake() — preempt-guarded unlock + wake_up_q
/// + wake_q reinit, exactly per include/linux/sched/wake_q.h.
#[inline(never)]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn raw_spin_unlock_irqrestore_wake(lock: *mut c_void, flags: c_ulong, wake_q: *mut c_void) {
    unsafe {
        preempt_disable();
        _raw_spin_unlock_irqrestore(lock, flags);
        if !wake_q.is_null() {
            wake_up_q(wake_q);
            wake_q_init(wake_q as *mut u64);
        }
        preempt_enable();
    }
}

// ---- unlock paths ----------------------------------------------------------------

/// __mutex_unlock_slowpath() — release the lock, slowpath.
/// sched_proxy_exec() constant-folds to false: every donor branch evaporates.
#[inline(never)]
unsafe fn __mutex_unlock_slowpath(lock: *mut u8) {
    unsafe {
        // guard(preempt)() — stable donor/owner state across the unlock.
        preempt_disable();

        // Release the lock before taking the spinlock, except when HANDOFF.
        let ownerp = lock as *mut u64;
        let mut owner = atomic_long_read(ownerp);
        let handoff: bool;
        loop {
            if owner & MUTEX_FLAG_HANDOFF != 0 {
                handoff = true;
                break;
            }

            let fl = __owner_flags(owner);
            if try_cmpxchg_release(ownerp, &mut owner, fl) {
                if owner & MUTEX_FLAG_WAITERS != 0 {
                    handoff = false;
                    break;
                }
                preempt_enable();
                return;
            }
        }

        let wait_lock = lock.add(MUTEX_WAIT_LOCK) as *mut c_void;
        let irqflags = _raw_spin_lock_irqsave(wait_lock);
        let cur = current();
        let blocked_lock = cur.add(TASK_BLOCKED_LOCK) as *mut c_void;
        _raw_spin_lock(blocked_lock);

        // Pick the first waiter (the donor branch is compiled out).
        let waiter = core::ptr::read_volatile(
            lock.add(MUTEX_FIRST_WAITER) as *const *mut mutex_waiter
        );
        let mut next: *mut u8 = core::ptr::null_mut();
        if !waiter.is_null() {
            next = get_task_struct((*waiter).task);

            let nb = next.add(TASK_BLOCKED_LOCK) as *mut c_void;
            _raw_spin_lock(nb);
            // debug_mutex_wake_waiter compiles out; clear blocked_on.
            core::ptr::write_volatile(
                next.add(TASK_BLOCKED_ON) as *mut *mut c_void,
                core::ptr::null_mut(),
            );
            _raw_spin_unlock(nb);
        }

        if handoff {
            __mutex_handoff(lock, next);
        }

        _raw_spin_unlock(blocked_lock);
        _raw_spin_unlock_irqrestore(wait_lock, irqflags);
        if !next.is_null() {
            wake_up_process(next as *mut c_void);
            put_task_struct(next);
        }

        preempt_enable();
    }
}

/// mutex_unlock - release the mutex.
///
/// # Safety
///
/// Upstream kernel interface contract.
#[no_mangle]
#[link_section = ".sched.text"]
pub unsafe extern "C" fn mutex_unlock(lock: *mut c_void) {
    unsafe {
        if __mutex_unlock_fast(lock as *mut u8) {
            return;
        }
        __mutex_unlock_slowpath(lock as *mut u8);
    }
}

/// __ww_mutex_unlock() — drop the ww context before the base unlock.
#[inline(always)]
unsafe fn __ww_mutex_unlock(ww: *mut u8) {
    unsafe {
        let ctxp = ww.add(WW_MUTEX_CTX) as *mut *mut u8;
        let ctx = core::ptr::read_volatile(ctxp as *const *mut u8);
        if !ctx.is_null() {
            let acq = ctx.add(WWCTX_ACQUIRED) as *mut u32;
            let v = core::ptr::read_volatile(acq);
            if v > 0 {
                core::ptr::write_volatile(acq, v.wrapping_sub(1));
            }
            core::ptr::write_volatile(ctxp, core::ptr::null_mut());
        }
    }
}

/// ww_mutex_unlock - release the w/w mutex.
///
/// # Safety
///
/// Upstream kernel interface contract.
#[no_mangle]
#[link_section = ".sched.text"]
pub unsafe extern "C" fn ww_mutex_unlock(lock: *mut c_void) {
    unsafe {
        __ww_mutex_unlock(lock as *mut u8);
        mutex_unlock(lock);
    }
}

// ---- the lock common slowpath -----------------------------------------------------

/// __mutex_lock_common() — lock a mutex (possibly interruptible), slowpath.
/// Transcribed once with the use_ww_ctx selection exactly as upstream; the
/// two instantiation sites mirror the constprop clones.
#[inline(always)]
#[link_section = ".sched.text"]
unsafe fn __mutex_lock_common(
    lock: *mut u8,
    state: c_uint,
    ww_ctx_in: *mut u8,
    use_ww_ctx: bool,
) -> c_int {
    unsafe {
        // DEFINE_WAKE_Q(wake_q): first = WAKE_Q_TAIL, lastp = &first.
        let mut wake_q = [1u64, 0u64];
        wake_q[1] = &raw mut wake_q[0] as u64;
        let wake_qp = wake_q.as_mut_ptr() as *mut c_void;

        let mut ww_ctx = ww_ctx_in;
        if !use_ww_ctx {
            ww_ctx = core::ptr::null_mut();
        }

        let ww = lock; // struct ww_mutex embeds base at offset 0
        if !ww_ctx.is_null() {
            // READ_ONCE(ww->ctx) aliasing our own context: recursive acquire.
            if ww_ctx == core::ptr::read_volatile(ww.add(WW_MUTEX_CTX) as *const *mut u8) {
                return -(EALREADY);
            }
            if core::ptr::read_volatile(ww_ctx.add(WWCTX_ACQUIRED) as *const u32) == 0 {
                core::ptr::write_volatile(ww_ctx.add(WWCTX_WOUNDED) as *mut u16, 0);
            }
        }

        preempt_disable();

        if __mutex_trylock(lock) || mutex_optimistic_spin(lock, ww_ctx, core::ptr::null_mut()) {
            // Got the lock, yay!
            if !ww_ctx.is_null() {
                ww_mutex_set_context_fastpath(ww, ww_ctx);
            }
            preempt_enable();
            return 0;
        }

        let wait_lock = lock.add(MUTEX_WAIT_LOCK) as *mut c_void;
        let mut flags = _raw_spin_lock_irqsave(wait_lock);

        // After waiting to acquire the wait_lock, try again.
        if __mutex_trylock(lock) {
            if !ww_ctx.is_null() {
                __ww_mutex_check_waiters(lock, ww_ctx, wake_qp);
            }
            // skip_wait path: shared acquisition finish.
            return mutex_lock_finish_acquire(lock, ww, ww_ctx, flags, wake_qp);
        }

        let mut waiter = mutex_waiter {
            list: list_head {
                next: core::ptr::null_mut(),
                prev: core::ptr::null_mut(),
            },
            task: current(),
            ww_ctx: if use_ww_ctx {
                ww_ctx
            } else {
                core::ptr::null_mut()
            },
        };
        let waiter_ptr = &raw mut waiter;
        // Anchor the waiter's provenance for the raw pointer uses below.
        let _ = waiter.list.next;
        let _ = waiter.task;
        let _ = waiter.ww_ctx;

        if !use_ww_ctx {
            // FIFO tail insertion for contextless waiters.
            __mutex_add_waiter(lock, waiter_ptr, core::ptr::null_mut());
        } else {
            // Stamp-ordered insertion with die/wound processing.
            let ret = __ww_mutex_add_waiter(waiter_ptr, lock, ww_ctx, wake_qp);
            if ret != 0 {
                // err_early_kill path.
                return mutex_lock_err_early_kill(
                    lock, ret, flags, wake_qp,
                );
            }
        }

        let blocked_lock = current().add(TASK_BLOCKED_LOCK) as *mut c_void;
        _raw_spin_lock(blocked_lock);
        // __set_task_blocked_on(current, lock)
        core::ptr::write_volatile(
            current().add(TASK_BLOCKED_ON) as *mut *mut c_void,
            lock as *mut c_void,
        );
        set_current_state(state);

        loop {
            // With wait_lock held we are serialized against handoff; trylock
            // before the error conditions to pick it up.
            if __mutex_trylock(lock) {
                break;
            }

            _raw_spin_unlock(blocked_lock);

            if signal_pending_state(state, current()) {
                let ret = -(EINTR);
                return mutex_lock_err(
                    lock, ret, waiter_ptr, flags, wake_qp,
                );
            }

            if !ww_ctx.is_null() {
                let ret = __ww_mutex_check_kill(lock, waiter_ptr, ww_ctx);
                if ret != 0 {
                    return mutex_lock_err(
                        lock, ret, waiter_ptr, flags, wake_qp,
                    );
                }
            }

            raw_spin_unlock_irqrestore_wake(wait_lock, flags, wake_qp);

            schedule_preempt_disabled();

            let first = core::ptr::read_volatile(
                lock.add(MUTEX_FIRST_WAITER) as *const *mut mutex_waiter
            ) == waiter_ptr;

            flags = _raw_spin_lock_irqsave(wait_lock);
            _raw_spin_lock(blocked_lock);
            // Re-set blocked_on: the waker may have cleared it.
            core::ptr::write_volatile(
                current().add(TASK_BLOCKED_ON) as *mut *mut c_void,
                lock as *mut c_void,
            );
            set_current_state(state);

            // Either observe the state change back to RUNNING or the unlock.
            if __mutex_trylock_or_handoff(lock, first) {
                break;
            }

            if first {
                // Release the locks before optimistic spinning; the spinner
                // may schedule. Clear blocked_on so we stay selectable.
                core::ptr::write_volatile(
                    current().add(TASK_BLOCKED_ON) as *mut *mut c_void,
                    core::ptr::null_mut(),
                );
                _raw_spin_unlock(blocked_lock);
                _raw_spin_unlock_irqrestore(wait_lock, flags);

                let opt_acquired = mutex_optimistic_spin(lock, ww_ctx, waiter_ptr);

                flags = _raw_spin_lock_irqsave(wait_lock);
                _raw_spin_lock(blocked_lock);
                core::ptr::write_volatile(
                    current().add(TASK_BLOCKED_ON) as *mut *mut c_void,
                    lock as *mut c_void,
                );
                set_current_state(state);

                if opt_acquired {
                    break;
                }
            }
        }

        // Acquired: cleanup path.
        core::ptr::write_volatile(
            current().add(TASK_BLOCKED_ON) as *mut *mut c_void,
            core::ptr::null_mut(),
        );
        __set_current_state(TASK_RUNNING);
        _raw_spin_unlock(blocked_lock);

        if !ww_ctx.is_null() {
            // Wound-Wait: we stole the lock (!first_waiter); check the
            // waiters as anyone might want to wound us.
            if core::ptr::read_volatile(ww_ctx.add(WWCTX_IS_WAIT_DIE) as *const u16) == 0
                && core::ptr::read_volatile(
                    lock.add(MUTEX_FIRST_WAITER) as *const *mut mutex_waiter
                ) != waiter_ptr
            {
                __ww_mutex_check_waiters(lock, ww_ctx, wake_qp);
            }
        }

        __mutex_remove_waiter(lock, waiter_ptr);

        // skip_wait join point.
        mutex_lock_finish_acquire(lock, ww, ww_ctx, flags, wake_qp)
    }
}

/// The shared acquisition finish: lock_acquired/contention end compile out,
/// ww accounting, wake-and-unlock composition, preempt enable.
#[inline(always)]
unsafe fn mutex_lock_finish_acquire(
    lock: *mut u8,
    ww: *mut u8,
    ww_ctx: *mut u8,
    flags: c_ulong,
    wake_qp: *mut c_void,
) -> c_int {
    unsafe {
        if !ww_ctx.is_null() {
            ww_mutex_lock_acquired(ww, ww_ctx);
        }

        raw_spin_unlock_irqrestore_wake(lock.add(MUTEX_WAIT_LOCK) as *mut c_void, flags, wake_qp);
        preempt_enable();
        0
    }
}

/// The err_early_kill shared tail: the vestigial get_task_blocked_on guard
/// lock/unlock pair (the WARN_ON output is compiled out but the irqsave
/// lock sequence it evaluates through remains), then wake-unlock, preempt
/// enable and the error return.
#[inline(never)]
unsafe fn mutex_lock_err_early_kill(
    lock: *mut u8,
    ret: c_int,
    flags: c_ulong,
    wake_qp: *mut c_void,
) -> c_int {
    unsafe {
        // WARN_ON(get_task_blocked_on(current)) — the warning output is
        // compiled out, but get_task_blocked_on still evaluates its
        // guard(raw_spinlock_irqsave) lock/unlock composition.
        let cur = current();
        let blocked_lock = cur.add(TASK_BLOCKED_LOCK) as *mut c_void;
        let irqf = _raw_spin_lock_irqsave(blocked_lock);
        let _blocked = core::ptr::read_volatile(cur.add(TASK_BLOCKED_ON) as *const *mut c_void);
        _raw_spin_unlock_irqrestore(blocked_lock, irqf);

        raw_spin_unlock_irqrestore_wake(
            lock.add(MUTEX_WAIT_LOCK) as *mut c_void,
            flags,
            wake_qp,
        );
        preempt_enable();
        ret
    }
}

/// err path: signal/deadlock termination with the waiter still linked,
/// falling into the err_early_kill tail exactly as upstream.
#[inline(never)]
unsafe fn mutex_lock_err(
    lock: *mut u8,
    ret: c_int,
    waiter_ptr: *mut mutex_waiter,
    flags: c_ulong,
    wake_qp: *mut c_void,
) -> c_int {
    unsafe {
        // clear_task_blocked_on(current, lock): the guard composition
        // (blocked_lock irqsave, NULL store, restore) — blocked_lock is
        // not held at the err label.
        clear_task_blocked_on(current());
        __set_current_state(TASK_RUNNING);
        __mutex_remove_waiter(lock, waiter_ptr);
        mutex_lock_err_early_kill(lock, ret, flags, wake_qp)
    }
}

/// __mutex_lock() — contextless instantiation (use_ww_ctx = false).
#[inline(never)]
#[link_section = ".sched.text"]
unsafe fn __mutex_lock_impl(lock: *mut u8, state: c_uint) -> c_int {
    unsafe { __mutex_lock_common(lock, state, core::ptr::null_mut(), false) }
}

/// __ww_mutex_lock() — ww instantiation (use_ww_ctx = true).
#[inline(never)]
#[link_section = ".sched.text"]
unsafe fn __ww_mutex_lock_impl(lock: *mut u8, state: c_uint, ww_ctx: *mut u8) -> c_int {
    unsafe { __mutex_lock_common(lock, state, ww_ctx, true) }
}

// ---- exported entry points ------------------------------------------------------

/// mutex_lock - acquire the mutex.
///
/// # Safety
///
/// Upstream kernel interface contract.
#[no_mangle]
#[link_section = ".sched.text"]
pub unsafe extern "C" fn mutex_lock(lock: *mut c_void) {
    unsafe {
        if !__mutex_trylock_fast(lock as *mut u8) {
            __mutex_lock_impl(lock as *mut u8, TASK_UNINTERRUPTIBLE);
        }
    }
}

/// mutex_lock_interruptible() - acquire the mutex, interruptible by signals.
///
/// # Safety
///
/// Upstream kernel interface contract.
#[no_mangle]
#[link_section = ".sched.text"]
pub unsafe extern "C" fn mutex_lock_interruptible(lock: *mut c_void) -> c_int {
    unsafe {
        if __mutex_trylock_fast(lock as *mut u8) {
            return 0;
        }
        __mutex_lock_impl(lock as *mut u8, TASK_INTERRUPTIBLE)
    }
}

/// mutex_lock_killable() - acquire the mutex, interruptible by fatal signals.
///
/// # Safety
///
/// Upstream kernel interface contract.
#[no_mangle]
#[link_section = ".sched.text"]
pub unsafe extern "C" fn mutex_lock_killable(lock: *mut c_void) -> c_int {
    unsafe {
        if __mutex_trylock_fast(lock as *mut u8) {
            return 0;
        }
        __mutex_lock_impl(lock as *mut u8, TASK_KILLABLE)
    }
}

/// mutex_lock_io() - acquire the mutex and mark the process as waiting for I/O.
///
/// # Safety
///
/// Upstream kernel interface contract.
#[no_mangle]
#[link_section = ".sched.text"]
pub unsafe extern "C" fn mutex_lock_io(lock: *mut c_void) {
    unsafe {
        let token = io_schedule_prepare();
        mutex_lock(lock);
        io_schedule_finish(token);
    }
}

/// mutex_trylock - try to acquire the mutex, without waiting.
///
/// # Safety
///
/// Upstream kernel interface contract.
#[no_mangle]
#[link_section = ".sched.text"]
pub unsafe extern "C" fn mutex_trylock(lock: *mut c_void) -> c_int {
    unsafe { __mutex_trylock(lock as *mut u8) as c_int }
}

/// ww_mutex_trylock - try to acquire the w/w mutex with optional context.
///
/// # Safety
///
/// Upstream kernel interface contract.
#[no_mangle]
pub unsafe extern "C" fn ww_mutex_trylock(ww: *mut c_void, ww_ctx: *mut u8) -> c_int {
    unsafe {
        if ww_ctx.is_null() {
            return mutex_trylock(ww);
        }

        // Reset the wounded flag after a kill when nothing is held.
        if core::ptr::read_volatile(ww_ctx.add(WWCTX_ACQUIRED) as *const u32) == 0 {
            core::ptr::write_volatile(ww_ctx.add(WWCTX_WOUNDED) as *mut u16, 0);
        }

        if __mutex_trylock(ww as *mut u8) {
            ww_mutex_set_context_fastpath(ww as *mut u8, ww_ctx);
            return 1;
        }

        0
    }
}

/// ww_mutex_lock - acquire the w/w mutex, uninterruptible.
///
/// # Safety
///
/// Upstream kernel interface contract.
#[no_mangle]
#[link_section = ".sched.text"]
pub unsafe extern "C" fn ww_mutex_lock(lock: *mut c_void, ctx: *mut u8) -> c_int {
    unsafe {
        if __mutex_trylock_fast(lock as *mut u8) {
            if !ctx.is_null() {
                ww_mutex_set_context_fastpath(lock as *mut u8, ctx);
            }
            return 0;
        }
        __ww_mutex_lock_impl(lock as *mut u8, TASK_UNINTERRUPTIBLE, ctx)
    }
}

/// ww_mutex_lock_interruptible - acquire the w/w mutex, interruptible.
///
/// # Safety
///
/// Upstream kernel interface contract.
#[no_mangle]
#[link_section = ".sched.text"]
pub unsafe extern "C" fn ww_mutex_lock_interruptible(lock: *mut c_void, ctx: *mut u8) -> c_int {
    unsafe {
        if __mutex_trylock_fast(lock as *mut u8) {
            if !ctx.is_null() {
                ww_mutex_set_context_fastpath(lock as *mut u8, ctx);
            }
            return 0;
        }
        __ww_mutex_lock_impl(lock as *mut u8, TASK_INTERRUPTIBLE, ctx)
    }
}

/// atomic_dec_and_mutex_lock - return holding mutex if we dec to 0.
///
/// # Safety
///
/// Upstream kernel interface contract.
#[no_mangle]
pub unsafe extern "C" fn atomic_dec_and_mutex_lock(cnt: *mut c_void, lock: *mut c_void) -> c_int {
    unsafe {
        // atomic_add_unless(cnt, -1, 1): dec unless the value is 1.
        let atomic = &*(cnt as *const core::sync::atomic::AtomicI32);
        let mut cur = atomic.load(Ordering::Relaxed);
        loop {
            if cur == 1 {
                break;
            }
            match atomic.compare_exchange(
                cur,
                cur.wrapping_sub(1),
                Ordering::Relaxed,
                Ordering::Relaxed,
            ) {
                Ok(_) => return 0,
                Err(actual) => cur = actual,
            }
        }

        // Might hit 0: take the lock and test for real.
        mutex_lock(lock);
        let old = atomic.fetch_sub(1, Ordering::Relaxed);
        if old.wrapping_sub(1) != 0 {
            mutex_unlock(lock);
            return 0;
        }
        1
    }
}

// ---- section emission ------------------------------------------------------------

// The two __weak arch hooks: trivial bodies, weak binding.
core::arch::global_asm!(
    ".text",
    ".weak arch_contended_release_trace_reg",
    ".type arch_contended_release_trace_reg,@function",
    "arch_contended_release_trace_reg:",
    "endbr64",
    "xor eax, eax",
    "ret",
    ".size arch_contended_release_trace_reg, .-arch_contended_release_trace_reg",
    ".weak arch_contended_release_trace_unreg",
    ".type arch_contended_release_trace_unreg,@function",
    "arch_contended_release_trace_unreg:",
    "endbr64",
    "ret",
    ".size arch_contended_release_trace_unreg, .-arch_contended_release_trace_unreg",
);

// Empty .data and .bss sections — GCC emits them even without content.
core::arch::global_asm!(
    ".section .data,\"aw\"",
    ".previous",
    ".section .bss,\"aw\",@nobits",
    ".previous",
);

// Export records in exact source order; only mutex_lock_io is GPL.
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_mutex_is_locked:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad mutex_is_locked",
    "__export_symbol_mutex_init_generic:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad mutex_init_generic",
    "__export_symbol_mutex_lock:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad mutex_lock",
    "__export_symbol_mutex_unlock:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad mutex_unlock",
    "__export_symbol_ww_mutex_unlock:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad ww_mutex_unlock",
    "__export_symbol_ww_mutex_trylock:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad ww_mutex_trylock",
    "__export_symbol_mutex_lock_interruptible:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad mutex_lock_interruptible",
    "__export_symbol_mutex_lock_killable:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad mutex_lock_killable",
    "__export_symbol_mutex_lock_io:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad mutex_lock_io",
    "__export_symbol_mutex_trylock:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad mutex_trylock",
    "__export_symbol_ww_mutex_lock:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad ww_mutex_lock",
    "__export_symbol_ww_mutex_lock_interruptible:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad ww_mutex_lock_interruptible",
    "__export_symbol_atomic_dec_and_mutex_lock:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad atomic_dec_and_mutex_lock",
    ".previous",
);

// __ADDRESSABLE entries, object-verified reverse order of the exports.
core::arch::global_asm!(
    ".section \".discard.addressable\", \"aw\"",
    ".balign 8",
    "__UNIQUE_ID_addressable_atomic_dec_and_mutex_lock_319:",
    ".quad atomic_dec_and_mutex_lock",
    "__UNIQUE_ID_addressable_ww_mutex_lock_interruptible_318:",
    ".quad ww_mutex_lock_interruptible",
    "__UNIQUE_ID_addressable_ww_mutex_lock_317:",
    ".quad ww_mutex_lock",
    "__UNIQUE_ID_addressable_mutex_trylock_316:",
    ".quad mutex_trylock",
    "__UNIQUE_ID_addressable_mutex_lock_io_315:",
    ".quad mutex_lock_io",
    "__UNIQUE_ID_addressable_mutex_lock_killable_314:",
    ".quad mutex_lock_killable",
    "__UNIQUE_ID_addressable_mutex_lock_interruptible_313:",
    ".quad mutex_lock_interruptible",
    "__UNIQUE_ID_addressable_ww_mutex_trylock_311:",
    ".quad ww_mutex_trylock",
    "__UNIQUE_ID_addressable_ww_mutex_unlock_307:",
    ".quad ww_mutex_unlock",
    "__UNIQUE_ID_addressable_mutex_unlock_306:",
    ".quad mutex_unlock",
    "__UNIQUE_ID_addressable_mutex_lock_302:",
    ".quad mutex_lock",
    "__UNIQUE_ID_addressable_mutex_init_generic_301:",
    ".quad mutex_init_generic",
    "__UNIQUE_ID_addressable_mutex_is_locked_300:",
    ".quad mutex_is_locked",
    ".previous",
);
