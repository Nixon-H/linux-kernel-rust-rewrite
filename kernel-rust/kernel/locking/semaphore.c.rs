// SPDX-License-Identifier: GPL-2.0-only
//! Genuine source-level Rust port of Linux 7.3.7 `kernel/locking/semaphore.c`.
//!
//! Counting sleeping semaphores for the validated x86-64 SMP configuration:
//! `CONFIG_DEBUG_LIST=y`, list hardening enabled, `CONFIG_BUG` and hung-task
//! blocker detection absent, lock contention tracepoints absent, and
//! lockdep/debug-spinlock instrumentation absent.  Consequently:
//!
//! - `raw_spinlock_t` is the four-byte architecture word whose zero value is
//!   the unlocked state, while all lock ordering remains inside the exact
//!   `_raw_spin_*` extern entry points;
//! - `struct semaphore` is 16 bytes with lock/count/first_waiter at offsets
//!   0/4/8; `struct semaphore_waiter` is the private 32-byte stack object with
//!   list/task/up at offsets 0/16/24;
//! - `sem_last_holder()` is the active no-holder-configured constant-zero
//!   implementation, and holder/blocker/tracing hooks have no machine-visible
//!   side effect;
//! - DEBUG_LIST validation calls remain live externs and list deletion poison
//!   stores remain part of the state machine;
//! - scheduler entry points are emitted in `.sched.text` exactly like the C
//!   `__sched` composition.
//!
//! The waiter queue is upstream's circular FIFO embedded in the waiters
//! themselves: `first_waiter` names the first sleeping task and that waiter's
//! list node anchors the circular chain of later waiters.  The implementation
//! preserves the exact insertion/deletion protocol, signal/bit test order,
//! timeout arithmetic, `wake_q` publication, and return values.  Scheduler,
//! wait-queue, and spinlock externs remain externs.  No `rust_helper_*` edge,
//! panic path, atomic strengthening, or reimplemented scheduler logic is
//! introduced.  Compiler-generated `.discard.addressable` metadata in the C
//! oracle is dead link-discarded data and is intentionally not reproduced.

use kernel::bindings;
use kernel::ffi::{c_int, c_long, c_uint, c_ulong, c_void};
use kernel::prelude::*;

const EINTR_C: c_int = 4;
const ETIME_C: c_int = 62;
const MAX_SCHEDULE_TIMEOUT_C: c_long = c_long::MAX;
const TASK_INTERRUPTIBLE_C: c_uint = bindings::TASK_INTERRUPTIBLE;
const TASK_UNINTERRUPTIBLE_C: c_uint = bindings::TASK_UNINTERRUPTIBLE;
const TASK_KILLABLE_C: c_uint = bindings::TASK_WAKEKILL | bindings::TASK_UNINTERRUPTIBLE;
const TASK_WAKEKILL_C: c_uint = bindings::TASK_WAKEKILL;
const TIF_SIGPENDING_BIT_C: c_ulong = 1 << 1;
const TIF_NOTIFY_SIGNAL_BIT_C: c_ulong = 1 << 2;
const PF_NO_NOTIFY_SIGNAL_C: c_uint = bindings::PF_NO_NOTIFY_SIGNAL;
const SIGKILL_C: c_uint = 9;
const LIST_POISON1_C: usize = 0xdead_0000_0000_0100;
const LIST_POISON2_C: usize = 0xdead_0000_0000_0122;
const WAKE_Q_TAIL_C: usize = 1;

/// Private upstream waiter object.  The C type is intentionally not in the
/// public bindgen surface because it is local to this translation unit.
#[repr(C)]
struct SemaphoreWaiter {
    list: bindings::list_head,
    task: *mut bindings::task_struct,
    up: bool,
}

/// ABI layout of upstream `struct wake_q_head`.
#[repr(C)]
struct WakeQHead {
    first: *mut bindings::wake_q_node,
    lastp: *mut *mut bindings::wake_q_node,
}

const _: () = assert!(core::mem::size_of::<bindings::semaphore>() == 16);
const _: () = assert!(core::mem::align_of::<bindings::semaphore>() == 8);
const _: () = assert!(core::mem::offset_of!(bindings::semaphore, lock) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::semaphore, count) == 4);
const _: () = assert!(core::mem::offset_of!(bindings::semaphore, first_waiter) == 8);
const _: () = assert!(core::mem::size_of::<SemaphoreWaiter>() == 32);
const _: () = assert!(core::mem::align_of::<SemaphoreWaiter>() == 8);
const _: () = assert!(core::mem::offset_of!(SemaphoreWaiter, list) == 0);
const _: () = assert!(core::mem::offset_of!(SemaphoreWaiter, task) == 16);
const _: () = assert!(core::mem::offset_of!(SemaphoreWaiter, up) == 24);
const _: () = assert!(core::mem::size_of::<WakeQHead>() == 16);
const _: () = assert!(core::mem::align_of::<WakeQHead>() == 8);
const _: () = assert!(core::mem::offset_of!(WakeQHead, first) == 0);
const _: () = assert!(core::mem::offset_of!(WakeQHead, lastp) == 8);
const _: () = assert!(core::mem::size_of::<bindings::raw_spinlock_t>() == 4);
const _: () = assert!(core::mem::align_of::<bindings::raw_spinlock_t>() == 4);
const _: () = assert!(core::mem::size_of::<bindings::list_head>() == 16);
const _: () = assert!(core::mem::align_of::<bindings::list_head>() == 8);
const _: () = assert!(core::mem::offset_of!(bindings::task_struct, thread_info) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::task_struct, __state) == 0x18);
const _: () = assert!(core::mem::offset_of!(bindings::task_struct, flags) == 0x2c);
const _: () = assert!(core::mem::offset_of!(bindings::task_struct, pending) == 0x5f8);
const _: () = assert!(core::mem::offset_of!(bindings::sigpending, signal) == 0x10);
const _: () = assert!(core::mem::offset_of!(bindings::sigset_t, sig) == 0);
const _: () = assert!(TASK_INTERRUPTIBLE_C == 1);
const _: () = assert!(TASK_UNINTERRUPTIBLE_C == 2);
const _: () = assert!(TASK_KILLABLE_C == 0x102);

unsafe extern "C" {
    fn __list_add_valid_or_report(
        new: *mut bindings::list_head,
        prev: *mut bindings::list_head,
        next: *mut bindings::list_head,
    ) -> bool;
    fn __list_del_entry_valid_or_report(entry: *mut bindings::list_head) -> bool;
    fn wake_q_add(head: *mut WakeQHead, task: *mut c_void);
    fn wake_up_q(head: *mut WakeQHead);
}

/// x86-64 `%gs:const_current_task` per-CPU load — upstream's `current` in
/// this compilation unit.
#[inline(always)]
fn current_raw() -> *mut bindings::task_struct {
    let task: *mut bindings::task_struct;
    // SAFETY: executes in kernel context where `%gs` names the current
    // per-CPU area; this is the exact oracle machine form.
    unsafe {
        core::arch::asm!(
            "movq %gs:const_current_task(%rip), {out}",
            out = out(reg) task,
            options(att_syntax, nostack, readonly),
        );
    }
    task
}

/// Upstream volatile thread-info flag word read.
///
/// # Safety
///
/// `task` must be valid task storage.
#[inline(always)]
unsafe fn thread_flags_read(task: *const bindings::task_struct) -> c_ulong {
    // SAFETY: thread_info.flags is the qword at offset zero under the layout
    // assertions.  test_tsk_thread_flag uses a volatile bitstring read; a
    // volatile scalar qword read is the same active small-flag composition.
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*task).thread_info.flags)) }
}

/// Upstream `READ_ONCE(p->flags)` dword read.
///
/// # Safety
///
/// `task` must be valid task storage.
#[inline(always)]
unsafe fn task_flags_read(task: *const bindings::task_struct) -> c_uint {
    // SAFETY: valid task storage is the caller contract; a volatile scalar
    // dword read is upstream's single-copy READ_ONCE composition.
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*task).flags)) }
}

/// Whether SIGKILL is present in the task-private pending signal word.
///
/// # Safety
///
/// `task` must be valid task storage.
#[inline(always)]
unsafe fn fatal_signal_pending_exact(task: *const bindings::task_struct) -> bool {
    // SAFETY: pending.signal.sig[0] is a valid unsigned-long sigset word
    // under the nested layout assertions.  sigismember(SIGKILL) tests bit
    // SIGKILL-1 in that word with no lock or fence.
    unsafe {
        let word = core::ptr::read_volatile(
            core::ptr::addr_of!((*task).pending.signal.sig).cast::<c_ulong>()
        );
        ((word >> (SIGKILL_C - 1)) & 1) != 0
    }
}

/// Exact active-config expansion of `signal_pending_state()`.
///
/// # Safety
///
/// `task` must be valid task storage and `state` one of the upstream sleep
/// state encodings used by this translation unit.
#[inline(always)]
unsafe fn signal_pending_state_exact(state: c_long, task: *const bindings::task_struct) -> bool {
    let state_bits = state as c_uint;
    if state_bits & (TASK_INTERRUPTIBLE_C | TASK_WAKEKILL_C) == 0 {
        return false;
    }

    // SAFETY: valid task storage is the function contract.
    unsafe {
        let tif = thread_flags_read(task);
        let notify = tif & TIF_NOTIFY_SIGNAL_BIT_C != 0
            && task_flags_read(task) & PF_NO_NOTIFY_SIGNAL_C == 0;
        let pending = notify || tif & TIF_SIGPENDING_BIT_C != 0;
        if !pending {
            return false;
        }
        state_bits & TASK_INTERRUPTIBLE_C != 0 || fatal_signal_pending_exact(task)
    }
}

/// Upstream `__set_current_state()`: a plain single-copy dword store to the
/// current task state, not the xchg composition used by `set_current_state()`.
///
/// # Safety
///
/// `task` must be the current valid task.
#[inline(always)]
unsafe fn set_current_state_plain(task: *mut bindings::task_struct, state: c_long) {
    // SAFETY: current task validity is the caller contract.  This is exactly
    // upstream's unlocked double-underscore state store in the sleep loop.
    unsafe {
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*task).__state), state as c_uint);
    }
}

/// Upstream `INIT_LIST_HEAD` for the active two-pointer list representation.
///
/// # Safety
///
/// `list` must be valid writable list storage not concurrently accessed.
#[inline(always)]
unsafe fn init_list_head(list: *mut bindings::list_head) {
    // SAFETY: initialization ownership is the caller contract.  Single-copy
    // pointer stores are sufficient before publication under the semaphore lock.
    unsafe {
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*list).next), list);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*list).prev), list);
    }
}

/// Upstream `list_add_tail(new, head)` including mandatory DEBUG_LIST
/// validation and exact write ordering.
///
/// # Safety
///
/// All list objects must be valid and protected by the containing semaphore
/// lock.  `new` must be initialized for insertion.
#[inline(always)]
unsafe fn list_add_tail_validated(
    new: *mut bindings::list_head,
    head: *mut bindings::list_head,
) {
    // SAFETY: list validity/locking is the caller contract.  The insertion is
    // upstream's __list_add(new, head->prev, head): validate, next->prev,
    // new->next, new->prev, then the WRITE_ONCE predecessor publication.
    unsafe {
        let prev = core::ptr::read_volatile(core::ptr::addr_of!((*head).prev));
        if __list_add_valid_or_report(new, prev, head) {
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*head).prev), new);
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*new).next), head);
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*new).prev), prev);
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*prev).next), new);
        }
    }
}

/// Upstream `sem_del_waiter()`, including the unusual embedded-circular FIFO
/// ownership transfer and CONFIG_DEBUG_LIST poisoning.
///
/// # Safety
///
/// `sem` must be a valid semaphore whose lock is held; `waiter` must be the
/// caller's live stack waiter currently linked according to upstream's wait
/// protocol.
#[inline(never)]
#[export_name = "sem_del_waiter"]
unsafe extern "C" fn sem_del_waiter(
    sem: *mut bindings::semaphore,
    waiter: *mut SemaphoreWaiter,
) {
    // SAFETY: semaphore lock ownership and waiter provenance are upstream's
    // internal contract.  The embedded list nodes remain valid stack objects
    // for every link manipulation performed here.
    unsafe {
        let list = core::ptr::addr_of_mut!((*waiter).list);
        if core::ptr::read_volatile(core::ptr::addr_of!((*list).next)) == list {
            core::ptr::write_volatile(
                core::ptr::addr_of_mut!((*sem).first_waiter),
                core::ptr::null_mut(),
            );
            return;
        }

        if core::ptr::read_volatile(core::ptr::addr_of!((*sem).first_waiter))
            == waiter.cast::<bindings::semaphore_waiter>()
        {
            // list_first_entry(&waiter->list, struct semaphore_waiter, list).
            // The list member is at offset zero, so the node pointer is the
            // containing waiter pointer in this private ABI.
            let next = core::ptr::read_volatile(core::ptr::addr_of!((*list).next));
            core::ptr::write_volatile(
                core::ptr::addr_of_mut!((*sem).first_waiter),
                next.cast::<bindings::semaphore_waiter>(),
            );
        }

        if __list_del_entry_valid_or_report(list) {
            let prev = core::ptr::read_volatile(core::ptr::addr_of!((*list).prev));
            let next = core::ptr::read_volatile(core::ptr::addr_of!((*list).next));
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*next).prev), prev);
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*prev).next), next);
        }
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*list).next),
            LIST_POISON1_C as *mut bindings::list_head,
        );
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*list).prev),
            LIST_POISON2_C as *mut bindings::list_head,
        );
    }
}

/// Upstream `up()` slow path: remove the first waiter FIFO, mark it woken,
/// and add its task to the caller's wake queue while still under the semaphore
/// lock.
///
/// # Safety
///
/// `sem` must be locked and have a non-null first waiter; `wake_q` must be a
/// valid initialized wake queue head.
#[inline(never)]
#[link_section = ".sched.text"]
#[export_name = "__up"]
unsafe extern "C" fn up_slow(sem: *mut bindings::semaphore, wake_q: *mut WakeQHead) {
    // SAFETY: the internal upstream contract supplies a locked semaphore with
    // a valid first waiter and a valid wake queue head.
    unsafe {
        let waiter = core::ptr::read_volatile(core::ptr::addr_of!((*sem).first_waiter))
            .cast::<SemaphoreWaiter>();
        sem_del_waiter(sem, waiter);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*waiter).up), true);
        wake_q_add(
            wake_q,
            core::ptr::read_volatile(core::ptr::addr_of!((*waiter).task)).cast::<c_void>(),
        );
    }
}

/// Exact upstream `___down_common()` sleeping state machine.  The caller holds
/// the semaphore lock with interrupts disabled.  Waiter enqueueing precedes
/// signal/timeout evaluation exactly as upstream.
///
/// # Safety
///
/// `sem` must be a valid locked semaphore.  The function preserves upstream's
/// lock drop/reacquire protocol around `schedule_timeout()` and returns with
/// the lock held in all cases.
#[inline(never)]
#[link_section = ".sched.text"]
#[export_name = "___down_common"]
unsafe extern "C" fn down_common_impl(
    sem: *mut bindings::semaphore,
    state: c_long,
    timeout: c_long,
) -> c_int {
    let mut waiter = SemaphoreWaiter {
        list: bindings::list_head {
            next: core::ptr::null_mut(),
            prev: core::ptr::null_mut(),
        },
        task: core::ptr::null_mut(),
        up: false,
    };
    let waiter_ptr = core::ptr::addr_of_mut!(waiter);
    let mut remaining = timeout;

    // SAFETY: semaphore lock ownership and stack-waiter lifetime are the
    // upstream slow-path contract.  The first waiter anchors later waiters in
    // the circular FIFO embedded in the waiters themselves.
    unsafe {
        let first = core::ptr::read_volatile(core::ptr::addr_of!((*sem).first_waiter))
            .cast::<SemaphoreWaiter>();
        let list = core::ptr::addr_of_mut!((*waiter_ptr).list);
        if first.is_null() {
            init_list_head(list);
            core::ptr::write_volatile(
                core::ptr::addr_of_mut!((*sem).first_waiter),
                waiter_ptr.cast::<bindings::semaphore_waiter>(),
            );
        } else {
            list_add_tail_validated(list, core::ptr::addr_of_mut!((*first).list));
        }

        let current = current_raw();
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*waiter_ptr).task), current);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*waiter_ptr).up), false);

        loop {
            if signal_pending_state_exact(state, current) {
                sem_del_waiter(sem, waiter_ptr);
                return -EINTR_C;
            }
            if remaining <= 0 {
                sem_del_waiter(sem, waiter_ptr);
                return -ETIME_C;
            }

            set_current_state_plain(current, state);
            bindings::_raw_spin_unlock_irq(core::ptr::addr_of_mut!((*sem).lock));
            remaining = bindings::schedule_timeout(remaining);
            bindings::_raw_spin_lock_irq(core::ptr::addr_of_mut!((*sem).lock));

            if core::ptr::read_volatile(core::ptr::addr_of!((*waiter_ptr).up)) {
                return 0;
            }
        }
    }
}

/// Uninterruptible infinite-timeout upstream slow path.
///
/// # Safety
///
/// Same internal locked-semaphore contract as [`down_common_impl`].
#[inline(never)]
#[link_section = ".sched.text"]
#[export_name = "__down"]
unsafe extern "C" fn down_slow(sem: *mut bindings::semaphore) {
    // SAFETY: exact constants and internal locking contract are upstream's.
    unsafe {
        down_common_impl(
            sem,
            TASK_UNINTERRUPTIBLE_C as c_long,
            MAX_SCHEDULE_TIMEOUT_C,
        );
    }
}

/// Interruptible infinite-timeout upstream slow path.
///
/// # Safety
///
/// Same internal locked-semaphore contract as [`down_common_impl`].
#[inline(never)]
#[link_section = ".sched.text"]
#[export_name = "__down_interruptible"]
unsafe extern "C" fn down_interruptible_slow(sem: *mut bindings::semaphore) -> c_int {
    // SAFETY: exact constants and internal locking contract are upstream's.
    unsafe {
        down_common_impl(
            sem,
            TASK_INTERRUPTIBLE_C as c_long,
            MAX_SCHEDULE_TIMEOUT_C,
        )
    }
}

/// Killable infinite-timeout upstream slow path.
///
/// # Safety
///
/// Same internal locked-semaphore contract as [`down_common_impl`].
#[inline(never)]
#[link_section = ".sched.text"]
#[export_name = "__down_killable"]
unsafe extern "C" fn down_killable_slow(sem: *mut bindings::semaphore) -> c_int {
    // SAFETY: exact constants and internal locking contract are upstream's.
    unsafe {
        down_common_impl(
            sem,
            TASK_KILLABLE_C as c_long,
            MAX_SCHEDULE_TIMEOUT_C,
        )
    }
}

/// Uninterruptible finite-timeout upstream slow path.
///
/// # Safety
///
/// Same internal locked-semaphore contract as [`down_common_impl`].
#[inline(never)]
#[link_section = ".sched.text"]
#[export_name = "__down_timeout"]
unsafe extern "C" fn down_timeout_slow(sem: *mut bindings::semaphore, timeout: c_long) -> c_int {
    // SAFETY: exact state and caller timeout composition are upstream's.
    unsafe { down_common_impl(sem, TASK_UNINTERRUPTIBLE_C as c_long, timeout) }
}

/// Initialize an upstream stack-local wake queue in place.
///
/// # Safety
///
/// `wake_q` must be valid writable wake-queue storage whose lifetime covers
/// all uses.  The resulting object is self-referential exactly like
/// `DEFINE_WAKE_Q`.
#[inline(always)]
unsafe fn wake_q_init_inplace(wake_q: *mut WakeQHead) {
    // SAFETY: storage validity/lifetime is the caller contract.  first starts
    // at WAKE_Q_TAIL and lastp names the first field itself.
    unsafe {
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*wake_q).first),
            WAKE_Q_TAIL_C as *mut bindings::wake_q_node,
        );
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*wake_q).lastp),
            core::ptr::addr_of_mut!((*wake_q).first),
        );
    }
}

/// Upstream `wake_q_empty()`.
///
/// # Safety
///
/// `wake_q` must be valid initialized wake-queue storage.
#[inline(always)]
unsafe fn wake_q_empty(wake_q: *const WakeQHead) -> bool {
    // SAFETY: valid wake queue storage is the caller contract; this is a
    // single-copy pointer read.
    (unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*wake_q).first)) })
        == WAKE_Q_TAIL_C as *mut bindings::wake_q_node
}

/// Acquire the semaphore, sleeping without a wakeup class if necessary.
///
/// # Safety
///
/// Upstream ABI contract: `sem` points at a valid initialized semaphore.
#[export]
#[link_section = ".sched.text"]
pub(crate) unsafe extern "C" fn down(sem: *mut bindings::semaphore) {
    // SAFETY: valid semaphore storage and sleeping-lock context are the
    // exported upstream contract.
    unsafe {
        let lock = core::ptr::addr_of_mut!((*sem).lock);
        let flags = bindings::_raw_spin_lock_irqsave(lock);
        let count = core::ptr::read_volatile(core::ptr::addr_of!((*sem).count));
        if count > 0 {
            core::ptr::write_volatile(
                core::ptr::addr_of_mut!((*sem).count),
                count.wrapping_sub(1),
            );
        } else {
            down_slow(sem);
        }
        bindings::_raw_spin_unlock_irqrestore(lock, flags);
    }
}

/// Acquire the semaphore or return `-EINTR` when interrupted.
///
/// # Safety
///
/// Upstream ABI contract: `sem` points at a valid initialized semaphore.
#[export]
#[link_section = ".sched.text"]
pub(crate) unsafe extern "C" fn down_interruptible(sem: *mut bindings::semaphore) -> c_int {
    // SAFETY: valid semaphore storage and sleeping-lock context are the
    // exported upstream contract.
    unsafe {
        let lock = core::ptr::addr_of_mut!((*sem).lock);
        let flags = bindings::_raw_spin_lock_irqsave(lock);
        let count = core::ptr::read_volatile(core::ptr::addr_of!((*sem).count));
        let result = if count > 0 {
            core::ptr::write_volatile(
                core::ptr::addr_of_mut!((*sem).count),
                count.wrapping_sub(1),
            );
            0
        } else {
            down_interruptible_slow(sem)
        };
        bindings::_raw_spin_unlock_irqrestore(lock, flags);
        result
    }
}

/// Acquire the semaphore or return `-EINTR` for a fatal signal.
///
/// # Safety
///
/// Upstream ABI contract: `sem` points at a valid initialized semaphore.
#[export]
#[link_section = ".sched.text"]
pub(crate) unsafe extern "C" fn down_killable(sem: *mut bindings::semaphore) -> c_int {
    // SAFETY: valid semaphore storage and sleeping-lock context are the
    // exported upstream contract.
    unsafe {
        let lock = core::ptr::addr_of_mut!((*sem).lock);
        let flags = bindings::_raw_spin_lock_irqsave(lock);
        let count = core::ptr::read_volatile(core::ptr::addr_of!((*sem).count));
        let result = if count > 0 {
            core::ptr::write_volatile(
                core::ptr::addr_of_mut!((*sem).count),
                count.wrapping_sub(1),
            );
            0
        } else {
            down_killable_slow(sem)
        };
        bindings::_raw_spin_unlock_irqrestore(lock, flags);
        result
    }
}

/// Try to acquire the semaphore without sleeping, returning upstream's
/// inverted result (`0` acquired, `1` busy).
///
/// # Safety
///
/// Upstream ABI contract: `sem` points at a valid initialized semaphore; the
/// primitive is irq-context safe through the irqsave lock composition.
#[export]
#[link_section = ".sched.text"]
pub(crate) unsafe extern "C" fn down_trylock(sem: *mut bindings::semaphore) -> c_int {
    // SAFETY: valid semaphore storage is the exported upstream contract.
    unsafe {
        let lock = core::ptr::addr_of_mut!((*sem).lock);
        let flags = bindings::_raw_spin_lock_irqsave(lock);
        let count = core::ptr::read_volatile(core::ptr::addr_of!((*sem).count))
            .wrapping_sub(1) as c_int;
        if count >= 0 {
            core::ptr::write_volatile(
                core::ptr::addr_of_mut!((*sem).count),
                count as c_uint,
            );
        }
        bindings::_raw_spin_unlock_irqrestore(lock, flags);
        (count < 0) as c_int
    }
}

/// Acquire the semaphore or fail with `-ETIME` after `timeout` jiffies.
///
/// # Safety
///
/// Upstream ABI contract: `sem` points at a valid initialized semaphore.
#[export]
#[link_section = ".sched.text"]
pub(crate) unsafe extern "C" fn down_timeout(
    sem: *mut bindings::semaphore,
    timeout: c_long,
) -> c_int {
    // SAFETY: valid semaphore storage and sleeping-lock context are the
    // exported upstream contract.
    unsafe {
        let lock = core::ptr::addr_of_mut!((*sem).lock);
        let flags = bindings::_raw_spin_lock_irqsave(lock);
        let count = core::ptr::read_volatile(core::ptr::addr_of!((*sem).count));
        let result = if count > 0 {
            core::ptr::write_volatile(
                core::ptr::addr_of_mut!((*sem).count),
                count.wrapping_sub(1),
            );
            0
        } else {
            down_timeout_slow(sem, timeout)
        };
        bindings::_raw_spin_unlock_irqrestore(lock, flags);
        result
    }
}

/// Release the semaphore, waking the FIFO first waiter when one exists.
///
/// # Safety
///
/// Upstream ABI contract: `sem` points at a valid initialized semaphore.  As
/// upstream permits, the caller need not be a previous acquirer.
#[export]
#[link_section = ".sched.text"]
pub(crate) unsafe extern "C" fn up(sem: *mut bindings::semaphore) {
    let mut wake_q = core::mem::MaybeUninit::<WakeQHead>::uninit();
    let wake_q_ptr = wake_q.as_mut_ptr();

    // SAFETY: valid semaphore storage is the exported contract.  The wake
    // queue is live stack storage until the final wake_up_q decision below.
    unsafe {
        wake_q_init_inplace(wake_q_ptr);
        let lock = core::ptr::addr_of_mut!((*sem).lock);
        let flags = bindings::_raw_spin_lock_irqsave(lock);
        if core::ptr::read_volatile(core::ptr::addr_of!((*sem).first_waiter)).is_null() {
            let count = core::ptr::read_volatile(core::ptr::addr_of!((*sem).count));
            core::ptr::write_volatile(
                core::ptr::addr_of_mut!((*sem).count),
                count.wrapping_add(1),
            );
        } else {
            up_slow(sem, wake_q_ptr);
        }
        bindings::_raw_spin_unlock_irqrestore(lock, flags);

        if !wake_q_empty(wake_q_ptr) {
            wake_up_q(wake_q_ptr);
        }
    }
}

/// Active no-hung-task-blocker implementation: no last-holder state exists in
/// the semaphore layout, so the upstream function returns zero.
///
/// # Safety
///
/// `sem` must be valid when called through the upstream ABI, though this
/// active-config implementation does not inspect it.
#[export]
pub(crate) unsafe extern "C" fn sem_last_holder(sem: *mut bindings::semaphore) -> c_ulong {
    let _ = sem;
    0
}

// Upstream plain export order: down, down_interruptible, down_killable,
// down_trylock, down_timeout, up.  One assembly item preserves record order
// exactly; these records are linkage metadata rather than translated control
// flow.  sem_last_holder is deliberately not exported by upstream.
#[cfg(target_pointer_width = "64")]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_down:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad down",
    "__export_symbol_down_interruptible:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad down_interruptible",
    "__export_symbol_down_killable:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad down_killable",
    "__export_symbol_down_trylock:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad down_trylock",
    "__export_symbol_down_timeout:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad down_timeout",
    "__export_symbol_up:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad up",
    ".previous",
);

#[cfg(not(target_pointer_width = "64"))]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_down:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long down",
    "__export_symbol_down_interruptible:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long down_interruptible",
    "__export_symbol_down_killable:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long down_killable",
    "__export_symbol_down_trylock:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long down_trylock",
    "__export_symbol_down_timeout:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long down_timeout",
    "__export_symbol_up:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long up",
    ".previous",
);
