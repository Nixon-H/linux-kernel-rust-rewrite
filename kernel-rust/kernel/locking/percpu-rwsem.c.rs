// SPDX-License-Identifier: GPL-2.0-only
#![allow(improper_ctypes)]
#![allow(non_upper_case_globals)]
//! kernel/locking/percpu-rwsem.c — exact Rust transcription.
//!
//! Config-verified compositions (object-verified against pristine percpu-rwsem.o):
//! - CONFIG_DEBUG_LOCK_ALLOC/CONFIG_LOCKDEP unset: rwsem_acquire/release,
//!   lockdep_assert_preemption_disabled, debug_check_no_locks_freed are no-ops;
//!   struct lock_class_key is zero-sized — __key.0 is a zero-size bss OBJECT.
//! - tracepoints compiled out: trace_contention_begin/end,
//!   trace_contended_release_enabled/wq_has_sleeper paths vanish entirely.
//! - CONFIG_PREEMPTION=y without PREEMPT_DYNAMIC: preempt_disable =
//!   incq %gs:__preempt_count; preempt_enable = decq + call
//!   preempt_schedule_thunk when the decrement hits exactly zero (the
//!   inverted PREEMPT_NEED_RESCHED bit folds the resched test into zero).
//! - might_sleep() compiled out (CONFIG_DEBUG_ATOMIC_SLEEP unset).
//! - struct offsets verified against pristine immediates:
//!   sem->rss@0x0, read_count@0x30, writer@0x38, waiters@0x40
//!   (wait_queue_head.lock@0x40, head.next@0x48, head.prev@0x50), block@0x58;
//!   task->__state@0x18, usage@0x28, rcu@0x788.
//! - this_cpu_inc/dec(*read_count) lower to `incl/decl %gs:(%rax)` because
//!   read_count is itself a zero-based percpu pointer.
//! - set_current_state = xchg on task->__state (smp_store_mb composition);
//!   __set_current_state = plain store.
//! - NR_CPUS=2: for_each_possible_cpu iterates bits 0..1 of the first
//!   cpu_possible_mask word ascending — replicated exactly.
//! - alloc_hooks() in alloc_percpu compiles out; pcpu_alloc_noprof called
//!   as (size=4, align=4, reserved=false, GFP_KERNEL=0xcc0).
//! - signal_pending_state() is compile-time false for TASK_UNINTERRUPTIBLE
//!   waits (no TASK_INTERRUPTIBLE/TASK_WAKEKILL bit) — absent from object.

use kernel::ffi::{c_int, c_uint, c_void};

extern "C" {
    fn pcpu_alloc_noprof(size: u64, align: u64, reserved: bool, gfp: c_uint) -> *mut c_void;
    fn free_percpu(pdata: *mut c_void);
    fn rcu_sync_init(rsp: *mut c_void);
    fn rcu_sync_dtor(rsp: *mut c_void);
    fn rcu_sync_enter(rsp: *mut c_void);
    fn rcu_sync_exit(rsp: *mut c_void);
    fn rcuwait_wake_up(w: *mut c_void) -> c_int;
    fn finish_rcuwait(w: *mut c_void);
    fn __init_waitqueue_head(wq_head: *mut c_void, name: *const u8, key: *mut c_void);
    fn _raw_spin_lock_irq(lock: *mut c_void);
    fn _raw_spin_unlock_irq(lock: *mut c_void);
    fn __list_add_valid_or_report(new: *mut c_void, prev: *mut c_void, next: *mut c_void) -> bool;
    fn __list_del_entry_valid_or_report(entry: *mut c_void) -> bool;
    fn wake_up_process(p: *mut c_void) -> c_int;
    fn refcount_warn_saturate(r: *mut c_int, t: c_int);
    fn call_rcu(rhp: *mut c_void, cb: unsafe extern "C" fn(*mut c_void));
    fn __put_task_struct_rcu_cb(rhp: *mut c_void);
    fn __wake_up(wq_head: *mut c_void, mode: c_uint, nr_exclusive: c_int, key: *mut c_void);
    fn schedule();
    fn preempt_schedule_thunk();
    static __cpu_possible_mask: u64;
    static __per_cpu_offset: u64;
}

// --- struct offsets (pristine-immediate verified) ---------------------------
const SEM_RSS: usize = 0x0;
const SEM_READ_COUNT: usize = 0x30;
const SEM_WRITER: usize = 0x38;
const SEM_WAITERS: usize = 0x40;
const SEM_WAITERS_HEAD: usize = 0x48;
const SEM_WAITERS_HEAD_PREV: usize = 0x50;
const SEM_BLOCK: usize = 0x58;

const TASK_STATE: usize = 0x18;
const TASK_USAGE: usize = 0x28;
const TASK_RCU: usize = 0x788;

const WQ_FLAG_EXCLUSIVE: u32 = 0x01;
const WQ_FLAG_CUSTOM: u32 = 0x04;

const TASK_RUNNING: u32 = 0;
const TASK_UNINTERRUPTIBLE: u32 = 2;
const TASK_FREEZABLE: u32 = 0x2000;

const ENOMEM: c_int = 12;
const GFP_KERNEL: c_uint = 0xcc0;

const REFCOUNT_ADD_OVF: c_int = 1;
const REFCOUNT_ADD_UAF: c_int = 2;
const REFCOUNT_SUB_UAF: c_int = 3;

// zero-sized static lock_class_key __key — emitted exactly as the pristine
// zero-size bss OBJECT (size 0 at .bss+0).
core::arch::global_asm!(
    ".pushsection .bss",
    ".type __key.0, @object",
    "__key.0:",
    ".size __key.0, 0",
    ".popsection",
);

extern "C" {
    #[link_name = "__key.0"]
    static lock_class_key_key: u8;
}

/// "&sem->waiters" — the init_waitqueue_head name string, placed in the
/// mergeable-strings section exactly as clang does.
#[link_section = ".rodata.str1.1"]
static SEM_WAITERS_NAME: [u8; 14] = *b"&sem->waiters\0";

// ---- x86-64 kernel primitive compositions ---------------------------------

/// barrier() — compiler barrier, no instructions.
#[inline(always)]
unsafe fn barrier() {
    unsafe {
        core::arch::asm!("", options(att_syntax, nostack));
    }
}

/// smp_mb() on x86 SMP — lock addl $0,-4(%rsp), a full hardware+compiler barrier.
#[inline(always)]
unsafe fn smp_mb() {
    unsafe {
        core::arch::asm!("lock addl $0, -4(%rsp)", options(att_syntax));
    }
}

/// this_cpu_inc on a percpu int pointer — `incl %gs:(ptr)`.
#[inline(always)]
unsafe fn this_cpu_inc_i32(p: *mut c_int) {
    unsafe {
        core::arch::asm!(
            "incl %gs:({0})",
            in(reg) p,
            options(att_syntax, nostack),
        );
    }
}

/// this_cpu_dec on a percpu int pointer — `decl %gs:(ptr)`.
#[inline(always)]
unsafe fn this_cpu_dec_i32(p: *mut c_int) {
    unsafe {
        core::arch::asm!(
            "decl %gs:({0})",
            in(reg) p,
            options(att_syntax, nostack),
        );
    }
}

/// arch_xchg on u32 — no lock prefix needed; full compiler barrier.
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

/// atomic_fetch_add_relaxed — lock xaddl, returns the old value.
#[inline(always)]
unsafe fn atomic_fetch_add32(ptr: *mut c_int, val: c_int) -> c_int {
    let mut ret: c_int = val;
    unsafe {
        core::arch::asm!(
            "lock xaddl {0:e}, ({1})",
            inout(reg) ret,
            in(reg) ptr,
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

/// preempt_disable() — preempt_count_inc() then compiler barrier.
#[inline(always)]
unsafe fn preempt_disable() {
    unsafe {
        core::arch::asm!(
            "incq %gs:__preempt_count(%rip)",
            options(att_syntax, nostack),
        );
    }
}

/// preempt_enable() — barrier, then dec-and-test hitting exactly zero calls
/// __preempt_schedule() = `call preempt_schedule_thunk`.
#[inline(always)]
unsafe fn preempt_enable() {
    unsafe { barrier() };
    let zf: u8;
    unsafe {
        core::arch::asm!(
            "decq %gs:__preempt_count(%rip)",
            "sete {zf}",
            zf = out(reg_byte) zf,
            options(att_syntax, nostack),
        );
    }
    if zf != 0 {
        unsafe { preempt_schedule_thunk() };
    }
}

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

/// set_current_state — smp_store_mb composition: xchg on current->__state.
#[inline(always)]
unsafe fn set_current_state(state: u32) {
    let cur = unsafe { raw_current_task() };
    unsafe { xchg32(cur.add(TASK_STATE) as *mut c_int, state as c_int) };
}

/// __set_current_state — plain WRITE_ONCE of current->__state.
#[inline(always)]
unsafe fn set_current_state_plain(state: u32) {
    let cur = unsafe { raw_current_task() };
    unsafe { core::ptr::write_volatile(cur.add(TASK_STATE) as *mut u32, state) };
}

// ---- refcount compositions (include/linux/refcount.h exact) ----------------

/// __refcount_add(1, r, NULL) — lock xaddl then saturation checks.
#[inline(always)]
unsafe fn refcount_inc(r: *mut c_int) {
    let old = unsafe { atomic_fetch_add32(r, 1) };
    if old == 0 {
        unsafe { refcount_warn_saturate(r, REFCOUNT_ADD_UAF) };
    } else if old < 0 || old.wrapping_add(1) < 0 {
        unsafe { refcount_warn_saturate(r, REFCOUNT_ADD_OVF) };
    }
}

/// get_task_struct — refcount_inc(&t->usage), returns the task pointer.
#[inline(always)]
unsafe fn get_task_struct(t: *mut u8) -> *mut u8 {
    unsafe { refcount_inc(t.add(TASK_USAGE) as *mut c_int) };
    t
}

/// put_task_struct — __refcount_sub_and_test(1, &t->usage) then call_rcu.
#[inline(always)]
unsafe fn put_task_struct(t: *mut u8) {
    let usage = unsafe { t.add(TASK_USAGE) } as *mut c_int;
    // atomic_fetch_sub_release(1) — lock xaddl of -1.
    let old = unsafe { atomic_fetch_add32(usage, -1) };
    if old > 0 && old == 1 {
        // smp_acquire__after_ctrl_dep() — compiler barrier on x86.
        unsafe { barrier() };
        unsafe { call_rcu(t.add(TASK_RCU) as *mut c_void, __put_task_struct_rcu_cb) };
        return;
    }
    if old <= 0 || old.wrapping_sub(1) < 0 {
        unsafe { refcount_warn_saturate(usage, REFCOUNT_SUB_UAF) };
    }
}

// ---- wait_queue_entry layout (offsets pristine-verified) -------------------

/// struct wait_queue_entry — flags@0, private@8, func@0x10,
/// entry.next@0x18, entry.prev@0x20.
#[repr(C)]
struct wait_queue_entry {
    flags: u32,
    private: *mut u8,
    func: unsafe extern "C" fn(*mut wait_queue_entry, c_uint, c_int, *mut c_void) -> c_int,
    entry_next: *mut wait_queue_entry,
    entry_prev: *mut wait_queue_entry,
}

// ---- percpu_rw_semaphore body ----------------------------------------------

/// sem field accessors at pristine-verified offsets.
#[inline(always)]
unsafe fn sem_ptr(sem: *mut c_void, off: usize) -> *mut u8 {
    unsafe { (sem as *mut u8).add(off) }
}

/// per_cpu_sum(*sem->read_count) — iterate possible cpus 0..1 ascending
/// (NR_CPUS=2) summing the per-cpu int at __per_cpu_offset[cpu] + read_count.
/// data_race/plain composition: plain volatile loads.
#[inline(always)]
unsafe fn per_cpu_sum_read_count(sem: *mut c_void) -> c_int {
    let read_count = unsafe { core::ptr::read_volatile(sem_ptr(sem, SEM_READ_COUNT) as *const u64) };
    let mask = unsafe { core::ptr::read_volatile(core::ptr::addr_of!(__cpu_possible_mask)) };
    let base = core::ptr::addr_of!(__per_cpu_offset) as *const u64;
    let mut sum: c_int = 0;
    let mut cpu: u64 = 0;
    while cpu < 2 {
        if mask & (1u64 << cpu) != 0 {
            let off = unsafe { core::ptr::read_volatile(base.add(cpu as usize)) };
            let cnt = unsafe { core::ptr::read_volatile(off.wrapping_add(read_count) as *const c_int) };
            sum = sum.wrapping_add(cnt);
        }
        cpu = cpu.wrapping_add(1);
    }
    sum
}

/// __percpu_down_read_trylock — must be called with preemption disabled.
#[inline(always)]
unsafe fn percpu_down_read_trylock(sem: *mut c_void) -> bool {
    let read_count = unsafe { core::ptr::read_volatile(sem_ptr(sem, SEM_READ_COUNT) as *const u64) } as *mut c_int;
    unsafe { this_cpu_inc_i32(read_count) };

    // smp_mb() — A matches D.
    unsafe { smp_mb() };

    // If !sem->block the critical section starts here.
    if unsafe { atomic_read(sem_ptr(sem, SEM_BLOCK) as *const c_int) } == 0 {
        return true;
    }

    unsafe { this_cpu_dec_i32(read_count) };

    // Prod writer to re-evaluate readers_active_check().
    unsafe { rcuwait_wake_up(sem_ptr(sem, SEM_WRITER) as *mut c_void) };

    false
}

/// __percpu_down_write_trylock.
#[inline(always)]
unsafe fn percpu_down_write_trylock(sem: *mut c_void) -> bool {
    if unsafe { atomic_read(sem_ptr(sem, SEM_BLOCK) as *const c_int) } != 0 {
        return false;
    }
    (unsafe { xchg32(sem_ptr(sem, SEM_BLOCK) as *mut c_int, 1) }) == 0
}

/// __percpu_rwsem_trylock — local static.
#[inline(always)]
#[inline(never)]
#[no_mangle]
unsafe fn __percpu_rwsem_trylock(sem: *mut c_void, reader: bool) -> bool {
    if reader {
        let ret;
        unsafe { preempt_disable() };
        ret = unsafe { percpu_down_read_trylock(sem) };
        unsafe { preempt_enable() };
        return ret;
    }
    unsafe { percpu_down_write_trylock(sem) }
}

/// percpu_rwsem_wake_function — wait queue callback, local static.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn percpu_rwsem_wake_function(
    wq_entry: *mut wait_queue_entry,
    _mode: c_uint,
    _wake_flags: c_int,
    key: *mut c_void,
) -> c_int {
    let flags = unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*wq_entry).flags)) };
    let reader = flags & WQ_FLAG_CUSTOM != 0;
    let sem = key;

    // concurrent against percpu_down_write(), can get stolen
    if !unsafe { __percpu_rwsem_trylock(sem, reader) } {
        return 1;
    }

    let p = unsafe { get_task_struct(core::ptr::read_volatile(core::ptr::addr_of!((*wq_entry).private))) };
    // list_del_init(&wq_entry->entry) with debug validation.
    let entry_p = unsafe { core::ptr::addr_of_mut!((*wq_entry).entry_next) } as *mut c_void;
    if unsafe { __list_del_entry_valid_or_report(entry_p) } {
        let next = unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*wq_entry).entry_next)) };
        let prev = unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*wq_entry).entry_prev)) };
        unsafe { core::ptr::write_volatile((next as *mut u8).add(8) as *mut *mut wait_queue_entry, prev) };
        unsafe { core::ptr::write_volatile(prev as *mut *mut wait_queue_entry, next) };
    }
    unsafe { core::ptr::write_volatile(core::ptr::addr_of_mut!((*wq_entry).entry_next), entry_p as *mut wait_queue_entry) };
    unsafe { core::ptr::write_volatile(core::ptr::addr_of_mut!((*wq_entry).entry_prev), entry_p as *mut wait_queue_entry) };

    // smp_store_release(&wq_entry->private, NULL) — release is free on x86.
    unsafe { barrier() };
    unsafe { core::ptr::write_volatile(core::ptr::addr_of_mut!((*wq_entry).private), core::ptr::null_mut()) };

    unsafe { wake_up_process(p as *mut c_void) };
    unsafe { put_task_struct(p) };

    // wake (readers until) 1 writer.
    if reader { 0 } else { 1 }
}

/// percpu_rwsem_wait — local static; the wait_queue_entry is stack-local
/// exactly like DEFINE_WAIT_FUNC.
#[inline(never)]
#[inline(never)]
#[no_mangle]
unsafe fn percpu_rwsem_wait(sem: *mut c_void, reader: bool, freeze: bool) {
    let mut wq_entry = wait_queue_entry {
        flags: 0,
        private: unsafe { raw_current_task() },
        func: percpu_rwsem_wake_function,
        entry_next: core::ptr::null_mut(),
        entry_prev: core::ptr::null_mut(),
    };
    // LIST_HEAD_INIT — entry.next = entry.prev = &entry.
    let entry_self = core::ptr::addr_of_mut!(wq_entry.entry_next) as *mut wait_queue_entry;
    wq_entry.entry_next = entry_self;
    wq_entry.entry_prev = entry_self;

    let waiters_lock = unsafe { sem_ptr(sem, SEM_WAITERS) } as *mut c_void;
    unsafe { _raw_spin_lock_irq(waiters_lock) };
    // Serialize against the wakeup in percpu_up_write().
    let wait = !unsafe { __percpu_rwsem_trylock(sem, reader) };
    if wait {
        wq_entry.flags |= WQ_FLAG_EXCLUSIVE | (reader as u32).wrapping_mul(WQ_FLAG_CUSTOM);
        // __add_wait_queue_entry_tail — list_add_tail(&wq.entry, &waiters.head).
        let head = unsafe { sem_ptr(sem, SEM_WAITERS_HEAD) };
        let prev = unsafe { core::ptr::read_volatile(sem_ptr(sem, SEM_WAITERS_HEAD_PREV) as *const *mut u8) };
        let new = core::ptr::addr_of_mut!(wq_entry.entry_next) as *mut u8;
        if unsafe { __list_add_valid_or_report(new as *mut c_void, prev as *mut c_void, head as *mut c_void) } {
            unsafe { core::ptr::write_volatile(sem_ptr(sem, SEM_WAITERS_HEAD_PREV) as *mut *mut u8, new) };
            unsafe { core::ptr::write_volatile(core::ptr::addr_of_mut!(wq_entry.entry_next), head as *mut wait_queue_entry) };
            unsafe { core::ptr::write_volatile(core::ptr::addr_of_mut!(wq_entry.entry_prev), prev as *mut wait_queue_entry) };
            unsafe { core::ptr::write_volatile(prev as *mut *mut u8, new) };
        }
    }
    unsafe { _raw_spin_unlock_irq(waiters_lock) };

    while wait {
        let state = if freeze { TASK_UNINTERRUPTIBLE | TASK_FREEZABLE } else { TASK_UNINTERRUPTIBLE };
        unsafe { set_current_state(state) };
        // smp_load_acquire(&wq_entry.private) — volatile load then barrier.
        let private = unsafe { core::ptr::read_volatile(core::ptr::addr_of!(wq_entry.private)) };
        unsafe { barrier() };
        if private.is_null() {
            break;
        }
        unsafe { schedule() };
    }
    unsafe { set_current_state_plain(TASK_RUNNING) };
}

/// readers_active_check — assumes sem->block is set.
#[inline(always)]
unsafe fn readers_active_check(sem: *mut c_void) -> bool {
    if unsafe { per_cpu_sum_read_count(sem) } != 0 {
        return false;
    }
    // If we observed the decrement; ensure we see the entire critical section.
    unsafe { smp_mb() };
    true
}

/// __percpu_init_rwsem - initialize a percpu rw semaphore.
#[no_mangle]
pub unsafe extern "C" fn __percpu_init_rwsem(
    sem: *mut c_void,
    _name: *const u8,
    _key: *mut c_void,
) -> c_int {
    let read_count = unsafe { pcpu_alloc_noprof(4, 4, false, GFP_KERNEL) };
    unsafe { core::ptr::write_volatile(sem_ptr(sem, SEM_READ_COUNT) as *mut *mut c_void, read_count) };
    if read_count.is_null() {
        return -ENOMEM;
    }

    unsafe { rcu_sync_init(sem_ptr(sem, SEM_RSS) as *mut c_void) };
    // rcuwait_init(&sem->writer) — writer.task = NULL.
    unsafe { core::ptr::write_volatile(sem_ptr(sem, SEM_WRITER) as *mut u64, 0) };
    unsafe {
        __init_waitqueue_head(
            sem_ptr(sem, SEM_WAITERS) as *mut c_void,
            core::ptr::addr_of!(SEM_WAITERS_NAME) as *const u8,
            core::ptr::addr_of!(lock_class_key_key) as *mut c_void,
        )
    };
    // atomic_set(&sem->block, 0).
    unsafe { core::ptr::write_volatile(sem_ptr(sem, SEM_BLOCK) as *mut c_int, 0) };
    0
}

/// percpu_free_rwsem - release a percpu rw semaphore.
#[no_mangle]
pub unsafe extern "C" fn percpu_free_rwsem(sem: *mut c_void) {
    // XXX: temporary kludge — must be safe after kzalloc().
    if unsafe { core::ptr::read_volatile(sem_ptr(sem, SEM_READ_COUNT) as *const *mut c_void) }.is_null() {
        return;
    }

    unsafe { rcu_sync_dtor(sem_ptr(sem, SEM_RSS) as *mut c_void) };
    let read_count = unsafe { core::ptr::read_volatile(sem_ptr(sem, SEM_READ_COUNT) as *const *mut c_void) };
    unsafe { free_percpu(read_count) };
    unsafe { core::ptr::write_volatile(sem_ptr(sem, SEM_READ_COUNT) as *mut *mut c_void, core::ptr::null_mut()) };
}

/// percpu_is_read_locked - check if the semaphore is read-locked.
#[no_mangle]
pub unsafe extern "C" fn percpu_is_read_locked(sem: *mut c_void) -> bool {
    (unsafe { per_cpu_sum_read_count(sem) }) != 0
        && unsafe { atomic_read(sem_ptr(sem, SEM_BLOCK) as *const c_int) } == 0
}

/// percpu_down_write - acquire the semaphore for write.
#[no_mangle]
#[link_section = ".sched.text"]
pub unsafe extern "C" fn percpu_down_write(sem: *mut c_void) {
    // might_sleep() compiled out; rwsem_acquire() is a lockdep no-op.

    // Notify readers to take the slow path.
    unsafe { rcu_sync_enter(sem_ptr(sem, SEM_RSS) as *mut c_void) };

    // Try set sem->block; provides writer-writer exclusion and blocks readers.
    if !unsafe { percpu_down_write_trylock(sem) } {
        unsafe { percpu_rwsem_wait(sem, false, false) };
    }

    // smp_mb() implied by __percpu_down_write_trylock() on success — D matches A.

    // Wait for all active readers to complete.
    // rcuwait_wait_event(&sem->writer, readers_active_check(sem), TASK_UNINTERRUPTIBLE)
    // prepare_to_rcuwait — rcu_assign_pointer(w->task, current): store current.
    let cur = unsafe { raw_current_task() };
    unsafe { core::ptr::write_volatile(sem_ptr(sem, SEM_WRITER) as *mut *mut u8, cur) };
    loop {
        unsafe { set_current_state(TASK_UNINTERRUPTIBLE) };
        if unsafe { readers_active_check(sem) } {
            break;
        }
        // signal_pending_state() is compile-time false for TASK_UNINTERRUPTIBLE.
        unsafe { schedule() };
    }
    unsafe { finish_rcuwait(sem_ptr(sem, SEM_WRITER) as *mut c_void) };
}

/// percpu_up_write - release the semaphore write side.
#[no_mangle]
pub unsafe extern "C" fn percpu_up_write(sem: *mut c_void) {
    // rwsem_release() no-op; trace_contended path compiled out.

    // Signal the writer is done, no fast path yet.
    // atomic_set_release(&sem->block, 0) — barrier then plain store on x86.
    unsafe { barrier() };
    unsafe { core::ptr::write_volatile(sem_ptr(sem, SEM_BLOCK) as *mut c_int, 0) };

    // Prod any pending reader/writer to make progress.
    unsafe { __wake_up(sem_ptr(sem, SEM_WAITERS) as *mut c_void, 3, 1, sem) };

    unsafe { rcu_sync_exit(sem_ptr(sem, SEM_RSS) as *mut c_void) };
}

/// __percpu_up_read - release the semaphore read side; preemption disabled.
#[no_mangle]
pub unsafe extern "C" fn __percpu_up_read(sem: *mut c_void) {
    // lockdep_assert_preemption_disabled() no-op; trace path compiled out.
    // smp_mb() — B matches C.
    unsafe { smp_mb() };
    let read_count = unsafe { core::ptr::read_volatile(sem_ptr(sem, SEM_READ_COUNT) as *const u64) } as *mut c_int;
    unsafe { this_cpu_dec_i32(read_count) };
    unsafe { rcuwait_wake_up(sem_ptr(sem, SEM_WRITER) as *mut c_void) };
}

/// __percpu_down_read - acquire the semaphore for read.
#[no_mangle]
#[link_section = ".sched.text"]
pub unsafe extern "C" fn __percpu_down_read(sem: *mut c_void, try_: bool, freeze: bool) -> bool {
    if unsafe { percpu_down_read_trylock(sem) } {
        return true;
    }

    if try_ {
        return false;
    }

    // trace_contention_begin compiled out.
    unsafe { preempt_enable() };
    unsafe { percpu_rwsem_wait(sem, true, freeze) };
    unsafe { preempt_disable() };
    // trace_contention_end compiled out.

    true
}

// ---- export metadata --------------------------------------------------------
// One global_asm unit replicating the EXPORT_SYMBOL_GPL section emission in
// exact C source order (16-byte stride: "GPL\0" license + pad-to-8 + sym quad
// at +8), plus the .discard.addressable section in reverse order exactly as
// the __ADDRESSABLE() statics lay out in the pristine object.

core::arch::global_asm!(
    ".section \".export_symbol\",\"a\"",
    "__export_symbol___percpu_init_rwsem:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad __percpu_init_rwsem",
    "__export_symbol_percpu_free_rwsem:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad percpu_free_rwsem",
    "__export_symbol___percpu_down_read:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad __percpu_down_read",
    "__export_symbol_percpu_is_read_locked:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad percpu_is_read_locked",
    "__export_symbol_percpu_down_write:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad percpu_down_write",
    "__export_symbol_percpu_up_write:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad percpu_up_write",
    "__export_symbol___percpu_up_read:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad __percpu_up_read",
    ".previous",
    ".section \".discard.addressable\",\"a\"",
    ".quad __percpu_up_read",
    ".quad percpu_up_write",
    ".quad percpu_down_write",
    ".quad percpu_is_read_locked",
    ".quad __percpu_down_read",
    ".quad percpu_free_rwsem",
    ".quad __percpu_init_rwsem",
    ".previous",
);
