// SPDX-License-Identifier: GPL-2.0-only
#![allow(improper_ctypes)]
#![allow(non_upper_case_globals)]
//! kernel/locking/semaphore.c — exact Rust transcription.
//!
//! Copyright (c) 2008 Intel Corporation
//! Author: Matthew Wilcox <willy@linux.intel.com> (upstream attribution preserved)
//!
//! Config-verified compositions (object-verified against pristine semaphore.o):
//! - CONFIG_DETECT_HUNG_TASK unset: hung_task_sem_set_holder/clear_if_holder,
//!   hung_task_set_blocker/clear_blocker compile out entirely; sem_last_holder
//!   is the compiled-out variant returning 0 (no READ_ONCE of last_holder,
//!   the member itself is absent from the struct).
//! - CONFIG_DEBUG_LIST=y: list validation is the direct extern call to
//!   __list_add/del_entry_valid_or_report with no inline pre-checks.
//! - trace_contention/trace_contended paths compiled out (no tracepoints).
//! - might_sleep() compiled out (CONFIG_DEBUG_ATOMIC_SLEEP unset).
//! - struct semaphore: lock@0, count@4 (unsigned int), first_waiter@8.
//! - struct semaphore_waiter: list.next@0, list.prev@8, task@0x10, up@0x18.
//! - task layout immediates: thread flags u64@0 (TIF_SIGPENDING=bit1,
//!   TIF_NOTIFY_SIGNAL=bit2), flags u32@0x2c (PF_NO_NOTIFY_SIGNAL=bit23),
//!   __state@0x18, pending.signal byte for SIGKILL(bit8 of word0)@0x609 bit0.
//! - LIST_POISON1=0xdead000000000100, LIST_POISON2=0xdead000000000122
//!   (POISON_POINTER_DELTA=0xdead000000000000), written unconditionally.
//! - MAX_SCHEDULE_TIMEOUT=0x7fffffffffffffff (LONG_MAX).
//! - sem->count is unsigned int: `count > 0` compiles to a zero test.

use kernel::ffi::{c_int, c_long, c_void};

extern "C" {
    fn _raw_spin_lock_irqsave(lock: *mut c_void) -> u64;
    fn _raw_spin_unlock_irqrestore(lock: *mut c_void, flags: u64);
    fn _raw_spin_lock_irq(lock: *mut c_void);
    fn _raw_spin_unlock_irq(lock: *mut c_void);
    fn __list_add_valid_or_report(new: *mut c_void, prev: *mut c_void, next: *mut c_void) -> bool;
    fn __list_del_entry_valid_or_report(entry: *mut c_void) -> bool;
    fn schedule_timeout(timeout: c_long) -> c_long;
    fn wake_q_add(wake_q: *mut c_void, task: *mut c_void);
    fn wake_up_q(wake_q: *mut c_void);
}

const SEM_COUNT: usize = 0x4;
const SEM_FIRST_WAITER: usize = 0x8;

const TASK_STATE: usize = 0x18;
const TASK_FLAGS: usize = 0x2c;
const TASK_SIGKILL_BYTE: usize = 0x609;

const TASK_INTERRUPTIBLE: c_long = 0x1;
const TASK_UNINTERRUPTIBLE: c_long = 0x2;
const TASK_WAKEKILL: c_long = 0x100;
const TASK_KILLABLE: c_long = TASK_WAKEKILL | TASK_UNINTERRUPTIBLE;

const TIF_SIGPENDING_MASK: u64 = 0x2;
const TIF_NOTIFY_SIGNAL_MASK: u64 = 0x4;
const PF_NO_NOTIFY_SIGNAL: u32 = 0x00800000;

const MAX_SCHEDULE_TIMEOUT: c_long = 0x7fffffffffffffff;
const EINTR: c_int = 4;
const ETIME: c_int = 62;

const LIST_POISON1: u64 = 0xdead000000000100;
const LIST_POISON2: u64 = 0xdead000000000122;

const WAKE_Q_TAIL: u64 = 1;

/// struct semaphore_waiter — list@0/next@0/prev@8, task@0x10, up@0x18.
#[repr(C)]
struct semaphore_waiter {
    next: *mut semaphore_waiter,
    prev: *mut semaphore_waiter,
    task: *mut c_void,
    up: bool,
}

/// struct wake_q_head — first@0, lastp@8.
#[repr(C)]
struct wake_q_head {
    first: u64,
    lastp: *mut u64,
}

// ---- x86-64 kernel primitive compositions ---------------------------------

/// this_cpu_read_const(const_current_task).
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

/// signal_pending(p) — TIF_NOTIFY_SIGNAL fast path then task_sigpending.
/// Exact composition per include/linux/sched/signal.h in this config.
#[inline(always)]
unsafe fn signal_pending(p: *mut u8) -> bool {
    // test_tsk_thread_flag(p, TIF_NOTIFY_SIGNAL) — bit 2 of thread flags u64.
    let tif = unsafe { core::ptr::read_volatile(p as *const u64) };
    if tif & TIF_NOTIFY_SIGNAL_MASK != 0 {
        // likely(!(p->flags & PF_NO_NOTIFY_SIGNAL)) — flags at task+0x2c.
        let pf = unsafe { core::ptr::read_volatile(p.add(TASK_FLAGS) as *const u32) };
        if pf & PF_NO_NOTIFY_SIGNAL == 0 {
            return true;
        }
    }
    // task_sigpending(p) — TIF_SIGPENDING bit 1.
    let tif2 = unsafe { core::ptr::read_volatile(p as *const u64) };
    tif2 & TIF_SIGPENDING_MASK != 0
}

/// __fatal_signal_pending(p) — sigismember(&p->pending.signal, SIGKILL):
/// signal 9 is bit 8 of sigset word 0, byte at task+0x609 bit 0.
#[inline(always)]
unsafe fn fatal_signal_pending_kill(p: *mut u8) -> bool {
    let b = unsafe { core::ptr::read_volatile(p.add(TASK_SIGKILL_BYTE)) };
    b & 0x1 != 0
}

/// signal_pending_state(state, current) — exact composition.
#[inline(always)]
unsafe fn signal_pending_state(state: c_long, p: *mut u8) -> bool {
    if state & (TASK_INTERRUPTIBLE | TASK_WAKEKILL) == 0 {
        return false;
    }
    if !unsafe { signal_pending(p) } {
        return false;
    }
    (state & TASK_INTERRUPTIBLE) != 0 || unsafe { fatal_signal_pending_kill(p) }
}

// ---- semaphore body ---------------------------------------------------------

/// sem_del_waiter — static inline upstream, kept out-of-line exactly as the
/// pristine object does.
#[inline(never)]
unsafe fn sem_del_waiter(sem: *mut c_void, waiter: *mut semaphore_waiter) {
    // list_empty(&waiter->list) — next points at self.
    let next = unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*waiter).next)) };
    if next == waiter {
        unsafe { core::ptr::write_volatile((sem as *mut u8).add(SEM_FIRST_WAITER) as *mut u64, 0) };
        return;
    }

    let first = unsafe { core::ptr::read_volatile((sem as *mut u8).add(SEM_FIRST_WAITER) as *const *mut semaphore_waiter) };
    if first == waiter {
        // list_first_entry(&waiter->list) — list is at offset 0, so the first
        // entry is waiter->list.next itself.
        unsafe { core::ptr::write_volatile((sem as *mut u8).add(SEM_FIRST_WAITER) as *mut *mut semaphore_waiter, next) };
    }
    // list_del(&waiter->list) with DEBUG_LIST validation then unconditional
    // poisoning.
    if unsafe { __list_del_entry_valid_or_report(waiter as *mut c_void) } {
        let prev = unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*waiter).prev)) };
        unsafe { core::ptr::write_volatile((next as *mut u8).add(8) as *mut *mut semaphore_waiter, prev) };
        unsafe { core::ptr::write_volatile(prev as *mut *mut semaphore_waiter, next) };
    }
    unsafe { core::ptr::write_volatile(core::ptr::addr_of_mut!((*waiter).next), LIST_POISON1 as *mut semaphore_waiter) };
    unsafe { core::ptr::write_volatile(core::ptr::addr_of_mut!((*waiter).prev), LIST_POISON2 as *mut semaphore_waiter) };
}

/// ___down_common — the contended sleep loop; waiter is stack-local.
#[inline(never)]
#[link_section = ".sched.text"]
unsafe fn down_common_impl(sem: *mut c_void, state: c_long, timeout: c_long) -> c_int {
    let mut waiter = semaphore_waiter {
        next: core::ptr::null_mut(),
        prev: core::ptr::null_mut(),
        task: core::ptr::null_mut(),
        up: false,
    };
    let mut timeout = timeout;

    // &waiter.list coincides with &waiter — list_head is at offset 0.
    let waiterp = core::ptr::addr_of_mut!(waiter);
    let first = unsafe { core::ptr::read_volatile((sem as *mut u8).add(SEM_FIRST_WAITER) as *const *mut semaphore_waiter) };
    if !first.is_null() {
        // list_add_tail(&waiter.list, &first->list) — insert before first,
        // after first->list.prev.
        let prev = unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*first).prev)) };
        if unsafe { __list_add_valid_or_report(waiterp as *mut c_void, prev as *mut c_void, first as *mut c_void) } {
            unsafe { core::ptr::write_volatile(core::ptr::addr_of_mut!((*first).prev), waiterp) };
            unsafe { core::ptr::write_volatile(core::ptr::addr_of_mut!(waiter.next), first) };
            unsafe { core::ptr::write_volatile(core::ptr::addr_of_mut!(waiter.prev), prev) };
            unsafe { core::ptr::write_volatile(prev as *mut *mut semaphore_waiter, waiterp) };
        }
    } else {
        // INIT_LIST_HEAD(&waiter.list); sem->first_waiter = &waiter.
        waiter.next = waiterp;
        waiter.prev = waiterp;
        unsafe { core::ptr::write_volatile((sem as *mut u8).add(SEM_FIRST_WAITER) as *mut *mut semaphore_waiter, waiterp) };
    }
    let cur = unsafe { raw_current_task() };
    waiter.task = cur as *mut c_void;
    waiter.up = false;

    loop {
        if unsafe { signal_pending_state(state, cur) } {
            // interrupted — sem_del_waiter then -EINTR.
            unsafe { sem_del_waiter(sem, core::ptr::addr_of_mut!(waiter) as *mut semaphore_waiter) };
            return -EINTR;
        }
        if timeout <= 0 {
            // timed_out — sem_del_waiter then -ETIME.
            unsafe { sem_del_waiter(sem, core::ptr::addr_of_mut!(waiter) as *mut semaphore_waiter) };
            return -ETIME;
        }
        // __set_current_state(state) — plain store at task+0x18.
        unsafe { core::ptr::write_volatile(cur.add(TASK_STATE) as *mut u32, state as u32) };
        unsafe { _raw_spin_unlock_irq(sem) };
        timeout = unsafe { schedule_timeout(timeout) };
        unsafe { _raw_spin_lock_irq(sem) };
        if waiter.up {
            // hung_task_sem_set_holder compiled out.
            return 0;
        }
    }
}

/// __down — noinline upstream.
#[inline(never)]
#[link_section = ".sched.text"]
unsafe fn down_uninterruptible(sem: *mut c_void) {
    unsafe { down_common_impl(sem, TASK_UNINTERRUPTIBLE, MAX_SCHEDULE_TIMEOUT) };
}

/// __down_interruptible — noinline upstream.
#[inline(never)]
#[link_section = ".sched.text"]
unsafe fn down_interruptible_slow(sem: *mut c_void) -> c_int {
    unsafe { down_common_impl(sem, TASK_INTERRUPTIBLE, MAX_SCHEDULE_TIMEOUT) }
}

/// __down_killable — noinline upstream.
#[inline(never)]
#[link_section = ".sched.text"]
unsafe fn down_killable_slow(sem: *mut c_void) -> c_int {
    unsafe { down_common_impl(sem, TASK_KILLABLE, MAX_SCHEDULE_TIMEOUT) }
}

/// __down_timeout — noinline upstream.
#[inline(never)]
#[link_section = ".sched.text"]
unsafe fn down_timeout_slow(sem: *mut c_void, timeout: c_long) -> c_int {
    unsafe { down_common_impl(sem, TASK_UNINTERRUPTIBLE, timeout) }
}

/// __up — noinline upstream.
#[inline(never)]
#[link_section = ".sched.text"]
unsafe fn up_slow(sem: *mut c_void, wake_q: *mut c_void) {
    let waiter = unsafe { core::ptr::read_volatile((sem as *mut u8).add(SEM_FIRST_WAITER) as *const *mut semaphore_waiter) };
    unsafe { sem_del_waiter(sem, waiter) };
    unsafe { core::ptr::write_volatile(core::ptr::addr_of_mut!((*waiter).up), true) };
    let task = unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*waiter).task)) };
    unsafe { wake_q_add(wake_q, task) };
}

/// down - acquire the semaphore.
#[no_mangle]
#[link_section = ".sched.text"]
pub unsafe extern "C" fn down(sem: *mut c_void) {
    // might_sleep() compiled out.
    let flags = unsafe { _raw_spin_lock_irqsave(sem) };
    let count = unsafe { core::ptr::read_volatile((sem as *mut u8).add(SEM_COUNT) as *const u32) };
    if count > 0 {
        // __sem_acquire — count--; hung setter compiled out.
        unsafe { core::ptr::write_volatile((sem as *mut u8).add(SEM_COUNT) as *mut u32, count.wrapping_sub(1)) };
    } else {
        unsafe { down_uninterruptible(sem) };
    }
    unsafe { _raw_spin_unlock_irqrestore(sem, flags) };
}

/// down_interruptible - acquire the semaphore unless interrupted.
#[no_mangle]
#[link_section = ".sched.text"]
pub unsafe extern "C" fn down_interruptible(sem: *mut c_void) -> c_int {
    let mut result: c_int = 0;

    let flags = unsafe { _raw_spin_lock_irqsave(sem) };
    let count = unsafe { core::ptr::read_volatile((sem as *mut u8).add(SEM_COUNT) as *const u32) };
    if count > 0 {
        unsafe { core::ptr::write_volatile((sem as *mut u8).add(SEM_COUNT) as *mut u32, count.wrapping_sub(1)) };
    } else {
        result = unsafe { down_interruptible_slow(sem) };
    }
    unsafe { _raw_spin_unlock_irqrestore(sem, flags) };

    result
}

/// down_killable - acquire the semaphore unless killed.
#[no_mangle]
#[link_section = ".sched.text"]
pub unsafe extern "C" fn down_killable(sem: *mut c_void) -> c_int {
    let mut result: c_int = 0;

    let flags = unsafe { _raw_spin_lock_irqsave(sem) };
    let count = unsafe { core::ptr::read_volatile((sem as *mut u8).add(SEM_COUNT) as *const u32) };
    if count > 0 {
        unsafe { core::ptr::write_volatile((sem as *mut u8).add(SEM_COUNT) as *mut u32, count.wrapping_sub(1)) };
    } else {
        result = unsafe { down_killable_slow(sem) };
    }
    unsafe { _raw_spin_unlock_irqrestore(sem, flags) };

    result
}

/// down_trylock - try to acquire the semaphore, without waiting.
#[no_mangle]
#[link_section = ".sched.text"]
pub unsafe extern "C" fn down_trylock(sem: *mut c_void) -> c_int {
    let flags = unsafe { _raw_spin_lock_irqsave(sem) };
    let count: c_int = (unsafe { core::ptr::read_volatile((sem as *mut u8).add(SEM_COUNT) as *const u32) }).wrapping_sub(1) as c_int;
    if count >= 0 {
        unsafe { core::ptr::write_volatile((sem as *mut u8).add(SEM_COUNT) as *mut u32, count as u32) };
    }
    unsafe { _raw_spin_unlock_irqrestore(sem, flags) };

    (count < 0) as c_int
}

/// down_timeout - acquire the semaphore within a specified time.
#[no_mangle]
#[link_section = ".sched.text"]
pub unsafe extern "C" fn down_timeout(sem: *mut c_void, timeout: c_long) -> c_int {
    let mut result: c_int = 0;

    let flags = unsafe { _raw_spin_lock_irqsave(sem) };
    let count = unsafe { core::ptr::read_volatile((sem as *mut u8).add(SEM_COUNT) as *const u32) };
    if count > 0 {
        unsafe { core::ptr::write_volatile((sem as *mut u8).add(SEM_COUNT) as *mut u32, count.wrapping_sub(1)) };
    } else {
        result = unsafe { down_timeout_slow(sem, timeout) };
    }
    unsafe { _raw_spin_unlock_irqrestore(sem, flags) };

    result
}

/// up - release the semaphore.
#[no_mangle]
#[link_section = ".sched.text"]
pub unsafe extern "C" fn up(sem: *mut c_void) {
    // DEFINE_WAKE_Q(wake_q) — struct wake_q_head { first, lastp } with
    // first = WAKE_Q_TAIL, lastp = &first; contiguous exactly as upstream.
    let mut wake_q = wake_q_head {
        first: WAKE_Q_TAIL,
        lastp: core::ptr::null_mut(),
    };
    wake_q.lastp = core::ptr::addr_of_mut!(wake_q.first);
    let wake_qp = core::ptr::addr_of_mut!(wake_q) as *mut c_void;

    let flags = unsafe { _raw_spin_lock_irqsave(sem) };

    // hung_task_sem_clear_if_holder compiled out.
    if unsafe { core::ptr::read_volatile((sem as *mut u8).add(SEM_FIRST_WAITER) as *const u64) } == 0 {
        let count = unsafe { core::ptr::read_volatile((sem as *mut u8).add(SEM_COUNT) as *const u32) };
        unsafe { core::ptr::write_volatile((sem as *mut u8).add(SEM_COUNT) as *mut u32, count.wrapping_add(1)) };
    } else {
        unsafe { up_slow(sem, wake_qp) };
    }

    // trace_contended path compiled out.
    unsafe { _raw_spin_unlock_irqrestore(sem, flags) };
    if unsafe { core::ptr::read_volatile(core::ptr::addr_of!(wake_q.first)) } != WAKE_Q_TAIL {
        unsafe { wake_up_q(wake_qp) };
    }
}

/// sem_last_holder — the compiled-out variant (CONFIG_DETECT_HUNG_TASK unset).
/// Defined in .text (not __sched) exactly as upstream.
#[no_mangle]
pub unsafe extern "C" fn sem_last_holder(_sem: *mut c_void) -> u64 {
    0
}

// ---- export metadata --------------------------------------------------------
// EXPORT_SYMBOL (plain — zero first quad) in exact C source order, plus the
// .discard.addressable section in reverse order.

core::arch::global_asm!(
    ".section \".export_symbol\",\"a\"",
    "__export_symbol_down:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad down",
    "__export_symbol_down_interruptible:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad down_interruptible",
    "__export_symbol_down_killable:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad down_killable",
    "__export_symbol_down_trylock:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad down_trylock",
    "__export_symbol_down_timeout:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad down_timeout",
    "__export_symbol_up:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad up",
    ".previous",
    ".section \".discard.addressable\",\"a\"",
    ".quad up",
    ".quad down_timeout",
    ".quad down_trylock",
    ".quad down_killable",
    ".quad down_interruptible",
    ".quad down",
    ".previous",
);
