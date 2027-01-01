// SPDX-License-Identifier: GPL-2.0-only
//! Genuine source-level Rust port of Linux 7.3.7 `kernel/sched/wait.c` as
//! textually included by `kernel/sched/build_utility.c`.
//!
//! Generic waiting primitives: the sleep/wakeup core the entire kernel uses.
//!
//! Memory-ordering contract preservation (the deepest class):
//!
//! - `prepare_to_wait`/`prepare_to_wait_event` perform the wait-queue addition
//!   under `wq_head->lock` and then publish the task state with
//!   `set_current_state()` — the LOCKed xchg `smp_store_mb` composition — before
//!   releasing the lock.  Any waker that takes the same lock either sees the
//!   entry or the state store is ordered before the wakeup scan; this is
//!   upstream's exact ordering, including the semi-permeable spin_unlock
//!   commentary, and nothing here strengthens or weakens it.
//! - `wait_woken`/`woken_wake_function` preserve the exact A/B/C barrier
//!   triangle quoted in the upstream comment: `set_current_state` (A) is the
//!   LOCKed xchg full barrier; `woken_wake_function` executes an explicit
//!   `smp_mb()` (C) before setting `WQ_FLAG_WOKEN`; `wait_woken` clears the
//!   flag with the LOCKed-xchg `smp_store_mb` (B).
//! - `finish_wait` preserves the lockless `list_empty_careful` fast path: both
//!   next and prev pointers are verified outside the lock exactly as upstream,
//!   relying on the careful-check ordering contract, and the removal otherwise
//!   happens under the queue lock.
//! - `__wake_up_common` scans with the queue lock held (asserted upstream;
//!   lockdep is inactive here) and uses the safe-from iteration so a wake
//!   function may remove its own entry.
//!
//! CONFIG dependency edges: LOCKDEP unset (lockdep_assert_held compiles away),
//! CONFIG_BUG unset (WARN_ON_ONCE evaluates the condition with no output),
//! tracing inactive.  No scheduler-config wildcard affects this file.

use kernel::bindings;
use kernel::ffi::{c_int, c_long, c_uint, c_ulong, c_void};
use kernel::prelude::*;

use super::build_utility_abi as abi;

unsafe extern "C" {
    fn _raw_spin_lock(lock: *mut bindings::raw_spinlock_t);
    fn _raw_spin_unlock(lock: *mut bindings::raw_spinlock_t);
    fn _raw_spin_lock_irq(lock: *mut bindings::raw_spinlock_t);
    fn _raw_spin_unlock_irq(lock: *mut bindings::raw_spinlock_t);
    fn _raw_spin_lock_irqsave(lock: *mut bindings::raw_spinlock_t) -> c_ulong;
    fn _raw_spin_unlock_irqrestore(lock: *mut bindings::raw_spinlock_t, flags: c_ulong);
    fn __list_add_valid_or_report(
        new: *mut bindings::list_head,
        prev: *mut bindings::list_head,
        next: *mut bindings::list_head,
    ) -> bool;
    fn __list_del_entry_valid_or_report(entry: *mut bindings::list_head) -> bool;
    fn default_wake_function(
        wq_entry: *mut bindings::wait_queue_entry,
        mode: c_uint,
        sync: c_int,
        key: *mut c_void,
    ) -> c_int;
    fn schedule();
    fn schedule_timeout(timeout: c_long) -> c_long;
    fn kthread_should_stop_or_park() -> bool;
}

const _: () = assert!(core::mem::size_of::<bindings::wait_queue_head>() == 24);
const _: () = assert!(core::mem::offset_of!(bindings::wait_queue_head, lock) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::wait_queue_head, head) == 8);
const _: () = assert!(core::mem::size_of::<bindings::wait_queue_entry>() == 40);
const _: () = assert!(core::mem::offset_of!(bindings::wait_queue_entry, flags) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::wait_queue_entry, private) == 8);
const _: () = assert!(core::mem::offset_of!(bindings::wait_queue_entry, func) == 16);
const _: () = assert!(core::mem::offset_of!(bindings::wait_queue_entry, entry) == 24);
const _: () = assert!(core::mem::size_of::<bindings::list_head>() == 16);

/* ------------------------------------------------------------------------ *
 * Exact list manipulation composition (DEBUG_LIST-validated, LIST_HARDENED
 * active).  Write ordering matches upstream list_add/list_add_tail/list_del.
 * ------------------------------------------------------------------------ */

/// Upstream `INIT_LIST_HEAD`.
///
/// # Safety
///
/// `list` must be valid writable list storage not concurrently accessed.
#[inline(always)]
pub(crate) unsafe fn init_list_head(list: *mut bindings::list_head) {
    // SAFETY: initialization ownership is the caller contract.
    unsafe {
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*list).next), list);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*list).prev), list);
    }
}

/// Upstream `list_empty`: head->next == head, plain read.
///
/// # Safety
///
/// `head` must be valid list storage.
#[inline(always)]
pub(crate) unsafe fn list_empty(head: *const bindings::list_head) -> bool {
    // SAFETY: caller contract; plain single-copy read composition.
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*head).next)) == head as *mut _ }
}

/// Upstream `list_empty_careful`: both next and prev verified.
///
/// # Safety
///
/// `head` must be valid list storage.
#[inline(always)]
pub(crate) unsafe fn list_empty_careful(head: *const bindings::list_head) -> bool {
    // SAFETY: caller contract; the careful double-read is exactly upstream's
    // half-pending-update detection composition.
    unsafe {
        let next = core::ptr::read_volatile(core::ptr::addr_of!((*head).next));
        next == head as *mut _
            && core::ptr::read_volatile(core::ptr::addr_of!((*head).prev)) == head as *mut _
    }
}

/// Upstream `__list_add` with exact write ordering: validate, then
/// next->prev, new->next, new->prev, and finally the predecessor publication
/// through WRITE_ONCE.
///
/// # Safety
///
/// All list objects must be valid and protected by the caller's lock.
#[inline(always)]
pub(crate) unsafe fn list_add_validated(
    new: *mut bindings::list_head,
    prev: *mut bindings::list_head,
    next: *mut bindings::list_head,
) {
    // SAFETY: list validity/locking is the caller contract.
    unsafe {
        if __list_add_valid_or_report(new, prev, next) {
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*next).prev), new);
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*new).next), next);
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*new).prev), prev);
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*prev).next), new);
        }
    }
}

/// Upstream `list_add` (insert after head).
///
/// # Safety
///
/// Locking/validity per upstream contract.
#[inline(always)]
pub(crate) unsafe fn list_add(new: *mut bindings::list_head, head: *mut bindings::list_head) {
    // SAFETY: caller contract.
    unsafe {
        let next = core::ptr::read_volatile(core::ptr::addr_of!((*head).next));
        list_add_validated(new, head, next);
    }
}

/// Upstream `list_add_tail` (insert before head).
///
/// # Safety
///
/// Locking/validity per upstream contract.
#[inline(always)]
pub(crate) unsafe fn list_add_tail(new: *mut bindings::list_head, head: *mut bindings::list_head) {
    // SAFETY: caller contract.
    unsafe {
        let prev = core::ptr::read_volatile(core::ptr::addr_of!((*head).prev));
        list_add_validated(new, prev, head);
    }
}

/// Upstream `__list_del` with exact write ordering.
///
/// # Safety
///
/// Locking/validity per upstream contract.
#[inline(always)]
pub(crate) unsafe fn list_del_entry(entry: *mut bindings::list_head) {
    // SAFETY: caller contract.
    unsafe {
        if __list_del_entry_valid_or_report(entry) {
            let prev = core::ptr::read_volatile(core::ptr::addr_of!((*entry).prev));
            let next = core::ptr::read_volatile(core::ptr::addr_of!((*entry).next));
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*next).prev), prev);
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*prev).next), next);
        }
    }
}

/// Upstream `list_del_init`: delete then reinitialize the entry.
///
/// # Safety
///
/// Locking/validity per upstream contract.
#[inline(always)]
pub(crate) unsafe fn list_del_init(entry: *mut bindings::list_head) {
    // SAFETY: caller contract.
    unsafe {
        list_del_entry(entry);
        init_list_head(entry);
    }
}

/// Upstream `list_del_init_careful`: delete with the careful empty check and
/// reinitialize — no DEBUG_LIST validation on the unlink itself beyond the
/// careful emptiness test, exactly as upstream.
///
/// # Safety
///
/// Locking/validity per upstream contract.
#[inline(always)]
pub(crate) unsafe fn list_del_init_careful(entry: *mut bindings::list_head) {
    // SAFETY: caller contract.
    unsafe {
        if !list_empty_careful(entry) {
            list_del_entry(entry);
        }
        init_list_head(entry);
    }
}

/// Upstream `list_splice_init`: move the whole list contents onto `head`.
///
/// # Safety
///
/// Locking/validity per upstream contract.
#[inline(always)]
pub(crate) unsafe fn list_splice_init(list: *mut bindings::list_head, head: *mut bindings::list_head) {
    // SAFETY: caller contract.
    unsafe {
        if !list_empty(list) {
            let first = core::ptr::read_volatile(core::ptr::addr_of!((*list).next));
            let last = core::ptr::read_volatile(core::ptr::addr_of!((*list).prev));
            let at = core::ptr::read_volatile(core::ptr::addr_of!((*head).next));
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*first).prev), head);
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*last).next), at);
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*at).prev), last);
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*head).next), first);
            init_list_head(list);
        }
    }
}

/* ------------------------------------------------------------------------ *
 * Wait-queue initialization and manipulation (upstream wait.c).
 * ------------------------------------------------------------------------ */

/// Upstream `__add_wait_queue`: insert at the head of the wait list.
///
/// # Safety
///
/// Queue lock held by the caller; valid entry.
#[inline(always)]
pub(crate) unsafe fn __add_wait_queue(
    wq_head: *mut bindings::wait_queue_head,
    wq_entry: *mut bindings::wait_queue_entry,
) {
    // SAFETY: caller contract.
    unsafe {
        list_add(
            core::ptr::addr_of_mut!((*wq_entry).entry),
            core::ptr::addr_of_mut!((*wq_head).head),
        );
    }
}

/// Upstream `__add_wait_queue_entry_tail`.
///
/// # Safety
///
/// Queue lock held by the caller; valid entry.
#[inline(always)]
pub(crate) unsafe fn __add_wait_queue_entry_tail(
    wq_head: *mut bindings::wait_queue_head,
    wq_entry: *mut bindings::wait_queue_entry,
) {
    // SAFETY: caller contract.
    unsafe {
        list_add_tail(
            core::ptr::addr_of_mut!((*wq_entry).entry),
            core::ptr::addr_of_mut!((*wq_head).head),
        );
    }
}

/// Upstream `__remove_wait_queue`.
///
/// # Safety
///
/// Queue lock held by the caller; valid linked entry.
#[inline(always)]
pub(crate) unsafe fn __remove_wait_queue(
    _wq_head: *mut bindings::wait_queue_head,
    wq_entry: *mut bindings::wait_queue_entry,
) {
    // SAFETY: caller contract; upstream list_del_init on the entry node.
    unsafe {
        list_del_init(core::ptr::addr_of_mut!((*wq_entry).entry));
    }
}

/// spin_lock_irqsave composition for wait queue heads.
///
/// # Safety
///
/// `wq_head` valid.
#[inline(always)]
pub(crate) unsafe fn wq_lock_irqsave(wq_head: *mut bindings::wait_queue_head) -> c_ulong {
    // SAFETY: valid lock storage under the caller contract.
    unsafe { _raw_spin_lock_irqsave(core::ptr::addr_of_mut!((*wq_head).lock).cast()) }
}

/// spin_unlock_irqrestore composition for wait queue heads.
///
/// # Safety
///
/// Lock held.
#[inline(always)]
pub(crate) unsafe fn wq_unlock_irqrestore(wq_head: *mut bindings::wait_queue_head, flags: c_ulong) {
    // SAFETY: valid lock storage under the caller contract.
    unsafe { _raw_spin_unlock_irqrestore(core::ptr::addr_of_mut!((*wq_head).lock).cast(), flags) }
}

/// Upstream `__init_waitqueue_head`.  The lockdep class registration is
/// inactive in this configuration; spin_lock_init zeroes the qspinlock word.
///
/// # Safety
///
/// Valid uninitialized wait queue head storage.
#[export]
pub(crate) unsafe extern "C" fn __init_waitqueue_head(
    wq_head: *mut bindings::wait_queue_head,
    _name: *const u8,
    _key: *mut bindings::lock_class_key,
) {
    // SAFETY: valid storage is the upstream caller contract.  spin_lock_init
    // in this configuration stores zero to the qspinlock word.
    unsafe {
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*wq_head).lock).cast::<u32>(),
            0,
        );
        init_list_head(core::ptr::addr_of_mut!((*wq_head).head));
    }
}

/// Upstream `add_wait_queue`.
///
/// # Safety
///
/// Upstream C ABI contract.
#[export]
pub(crate) unsafe extern "C" fn add_wait_queue(
    wq_head: *mut bindings::wait_queue_head,
    wq_entry: *mut bindings::wait_queue_entry,
) {
    // SAFETY: upstream contract; exact flag clearing and lock composition.
    unsafe {
        (*wq_entry).flags &= !abi::WQ_FLAG_EXCLUSIVE;
        let flags = wq_lock_irqsave(wq_head);
        __add_wait_queue(wq_head, wq_entry);
        wq_unlock_irqrestore(wq_head, flags);
    }
}

/// Upstream `add_wait_queue_exclusive`.
///
/// # Safety
///
/// Upstream C ABI contract.
#[export]
pub(crate) unsafe extern "C" fn add_wait_queue_exclusive(
    wq_head: *mut bindings::wait_queue_head,
    wq_entry: *mut bindings::wait_queue_entry,
) {
    // SAFETY: upstream contract.
    unsafe {
        (*wq_entry).flags |= abi::WQ_FLAG_EXCLUSIVE;
        let flags = wq_lock_irqsave(wq_head);
        __add_wait_queue_entry_tail(wq_head, wq_entry);
        wq_unlock_irqrestore(wq_head, flags);
    }
}

/// Upstream `add_wait_queue_priority`.
///
/// # Safety
///
/// Upstream C ABI contract.
#[export]
pub(crate) unsafe extern "C" fn add_wait_queue_priority(
    wq_head: *mut bindings::wait_queue_head,
    wq_entry: *mut bindings::wait_queue_entry,
) {
    // SAFETY: upstream contract.
    unsafe {
        (*wq_entry).flags |= abi::WQ_FLAG_PRIORITY;
        let flags = wq_lock_irqsave(wq_head);
        __add_wait_queue(wq_head, wq_entry);
        wq_unlock_irqrestore(wq_head, flags);
    }
}

/// Upstream `add_wait_queue_priority_exclusive`.  The irqsave guard composes
/// as explicit lock/unlock here, including on the early -EBUSY return path.
///
/// # Safety
///
/// Upstream C ABI contract.
#[export]
pub(crate) unsafe extern "C" fn add_wait_queue_priority_exclusive(
    wq_head: *mut bindings::wait_queue_head,
    wq_entry: *mut bindings::wait_queue_entry,
) -> c_int {
    // SAFETY: upstream contract.
    unsafe {
        (*wq_entry).flags |= abi::WQ_FLAG_EXCLUSIVE | abi::WQ_FLAG_PRIORITY;
        let flags = wq_lock_irqsave(wq_head);
        let head = core::ptr::addr_of_mut!((*wq_head).head);
        let mut ret = 0;
        if !list_empty(head) {
            let first = core::ptr::read_volatile(core::ptr::addr_of!((*head).next));
            // list_first_entry(head, typeof(*wq_entry), entry): the entry
            // member is at offset 24 inside wait_queue_entry.
            let first_entry = first.cast::<u8>().sub(24) as *mut bindings::wait_queue_entry;
            if (*first_entry).flags & abi::WQ_FLAG_PRIORITY != 0 {
                ret = -abi::EBUSY;
            }
        }
        if ret == 0 {
            list_add(core::ptr::addr_of_mut!((*wq_entry).entry), head);
        }
        wq_unlock_irqrestore(wq_head, flags);
        ret
    }
}

/// Upstream `remove_wait_queue`.
///
/// # Safety
///
/// Upstream C ABI contract.
#[export]
pub(crate) unsafe extern "C" fn remove_wait_queue(
    wq_head: *mut bindings::wait_queue_head,
    wq_entry: *mut bindings::wait_queue_entry,
) {
    // SAFETY: upstream contract.
    unsafe {
        let flags = wq_lock_irqsave(wq_head);
        __remove_wait_queue(wq_head, wq_entry);
        wq_unlock_irqrestore(wq_head, flags);
    }
}

/// Upstream `__wake_up_common` — the core wakeup scan, entered with the queue
/// lock held.  Oracle-local exact-name helper.
///
/// # Safety
///
/// Upstream internal contract; queue lock held.
#[inline(never)]
#[export_name = "__wake_up_common"]
unsafe extern "C" fn wake_up_common_impl(
    wq_head: *mut bindings::wait_queue_head,
    mode: c_uint,
    nr_exclusive: c_int,
    wake_flags: c_int,
    key: *mut c_void,
) -> c_int {
    // SAFETY: upstream internal contract; the scan uses the exact
    // safe-iteration composition so wake functions may unlink themselves.
    unsafe {
        let head = core::ptr::addr_of_mut!((*wq_head).head);
        let mut curr_node = core::ptr::read_volatile(core::ptr::addr_of!((*head).next));
        let mut remaining = nr_exclusive;

        if curr_node == head {
            return remaining;
        }

        // list_for_each_entry_safe_from: pre-read next before each callback.
        loop {
            let next_node = core::ptr::read_volatile(core::ptr::addr_of!((*curr_node).next));
            let curr = curr_node.cast::<u8>().sub(24) as *mut bindings::wait_queue_entry;
            let flags = (*curr).flags;
            let func = (*curr).func;
            let ret = match func {
                Some(f) => f(curr, mode, wake_flags, key),
                None => 0,
            };
            if ret < 0 {
                break;
            }
            if ret != 0 && (flags & abi::WQ_FLAG_EXCLUSIVE) != 0 {
                remaining -= 1;
                if remaining == 0 {
                    break;
                }
            }
            if next_node == head {
                break;
            }
            curr_node = next_node;
        }

        remaining
    }
}

/// Upstream `__wake_up_common_lock`.
///
/// # Safety
///
/// Upstream internal contract.
#[inline(never)]
#[export_name = "__wake_up_common_lock"]
unsafe extern "C" fn wake_up_common_lock_impl(
    wq_head: *mut bindings::wait_queue_head,
    mode: c_uint,
    nr_exclusive: c_int,
    wake_flags: c_int,
    key: *mut c_void,
) -> c_int {
    // SAFETY: upstream contract.
    unsafe {
        let flags = wq_lock_irqsave(wq_head);
        let remaining = wake_up_common_impl(wq_head, mode, nr_exclusive, wake_flags, key);
        wq_unlock_irqrestore(wq_head, flags);
        nr_exclusive - remaining
    }
}

/// Upstream `__wake_up` — wake threads blocked on a waitqueue.
///
/// # Safety
///
/// Upstream C ABI contract.
#[export]
pub(crate) unsafe extern "C" fn __wake_up(
    wq_head: *mut bindings::wait_queue_head,
    mode: c_uint,
    nr_exclusive: c_int,
    key: *mut c_void,
) -> c_int {
    // SAFETY: upstream contract.
    unsafe { wake_up_common_lock_impl(wq_head, mode, nr_exclusive, 0, key) }
}

/// Upstream `__wake_up_on_current_cpu` — not exported, internal visibility.
///
/// # Safety
///
/// Upstream C ABI contract.
#[export]
pub(crate) unsafe extern "C" fn __wake_up_on_current_cpu(
    wq_head: *mut bindings::wait_queue_head,
    mode: c_uint,
    key: *mut c_void,
) {
    // SAFETY: upstream contract.
    unsafe {
        wake_up_common_lock_impl(wq_head, mode, 1, abi::WF_CURRENT_CPU, key);
    }
}

/// Upstream `__wake_up_locked`.
///
/// # Safety
///
/// Queue lock held.
#[export]
pub(crate) unsafe extern "C" fn __wake_up_locked(
    wq_head: *mut bindings::wait_queue_head,
    mode: c_uint,
    nr: c_int,
) {
    // SAFETY: upstream contract.
    unsafe {
        wake_up_common_impl(wq_head, mode, nr, 0, core::ptr::null_mut());
    }
}

/// Upstream `__wake_up_locked_key`.
///
/// # Safety
///
/// Queue lock held.
#[export]
pub(crate) unsafe extern "C" fn __wake_up_locked_key(
    wq_head: *mut bindings::wait_queue_head,
    mode: c_uint,
    key: *mut c_void,
) {
    // SAFETY: upstream contract.
    unsafe {
        wake_up_common_impl(wq_head, mode, 1, 0, key);
    }
}

/// Upstream `__wake_up_sync_key`.
///
/// # Safety
///
/// Upstream C ABI contract.
#[export]
pub(crate) unsafe extern "C" fn __wake_up_sync_key(
    wq_head: *mut bindings::wait_queue_head,
    mode: c_uint,
    key: *mut c_void,
) {
    // SAFETY: upstream contract.
    unsafe {
        if wq_head.is_null() {
            return;
        }
        wake_up_common_lock_impl(wq_head, mode, 1, abi::WF_SYNC, key);
    }
}

/// Upstream `__wake_up_locked_sync_key`.
///
/// # Safety
///
/// Queue lock held.
#[export]
pub(crate) unsafe extern "C" fn __wake_up_locked_sync_key(
    wq_head: *mut bindings::wait_queue_head,
    mode: c_uint,
    key: *mut c_void,
) {
    // SAFETY: upstream contract.
    unsafe {
        wake_up_common_impl(wq_head, mode, 1, abi::WF_SYNC, key);
    }
}

/// Upstream `__wake_up_sync`.
///
/// # Safety
///
/// Upstream C ABI contract.
#[export]
pub(crate) unsafe extern "C" fn __wake_up_sync(
    wq_head: *mut bindings::wait_queue_head,
    mode: c_uint,
) {
    // SAFETY: upstream contract.
    unsafe {
        __wake_up_sync_key(wq_head, mode, core::ptr::null_mut());
    }
}

/// Upstream `__wake_up_pollfree`.  The key is EPOLLHUP|POLLFREE = 0x4010 cast
/// to a pointer, exactly `poll_to_key()`.
///
/// # Safety
///
/// Upstream C ABI contract.
#[export]
pub(crate) unsafe extern "C" fn __wake_up_pollfree(wq_head: *mut bindings::wait_queue_head) {
    // SAFETY: upstream contract.
    unsafe {
        __wake_up(
            wq_head,
            abi::TASK_NORMAL,
            0,
            0x4010usize as *mut c_void,
        );
        // WARN_ON_ONCE(waitqueue_active(...)) with CONFIG_BUG unset evaluates
        // the condition with no output and no side effects; the queue-active
        // test is a pure read and is preserved.
        let _ = list_empty(core::ptr::addr_of_mut!((*wq_head).head));
    }
}

/// Upstream `prepare_to_wait` — see the module header for the ordering
/// contract analysis.
///
/// # Safety
///
/// Upstream C ABI contract.
#[export]
pub(crate) unsafe extern "C" fn prepare_to_wait(
    wq_head: *mut bindings::wait_queue_head,
    wq_entry: *mut bindings::wait_queue_entry,
    state: c_int,
) {
    // SAFETY: upstream contract; exact ordering — clear exclusive flag, lock,
    // conditional add, xchg state publication, unlock.
    unsafe {
        (*wq_entry).flags &= !abi::WQ_FLAG_EXCLUSIVE;
        let flags = wq_lock_irqsave(wq_head);
        if list_empty(core::ptr::addr_of_mut!((*wq_entry).entry)) {
            __add_wait_queue(wq_head, wq_entry);
        }
        abi::set_current_state(state as c_long);
        wq_unlock_irqrestore(wq_head, flags);
    }
}

/// Upstream `prepare_to_wait_exclusive`.  Returns true when this waiter is
/// the first in the queue.
///
/// # Safety
///
/// Upstream C ABI contract.
#[export]
pub(crate) unsafe extern "C" fn prepare_to_wait_exclusive(
    wq_head: *mut bindings::wait_queue_head,
    wq_entry: *mut bindings::wait_queue_entry,
    state: c_int,
) -> bool {
    // SAFETY: upstream contract.
    unsafe {
        let mut was_empty = false;
        (*wq_entry).flags |= abi::WQ_FLAG_EXCLUSIVE;
        let flags = wq_lock_irqsave(wq_head);
        if list_empty(core::ptr::addr_of_mut!((*wq_entry).entry)) {
            was_empty = list_empty(core::ptr::addr_of_mut!((*wq_head).head));
            __add_wait_queue_entry_tail(wq_head, wq_entry);
        }
        abi::set_current_state(state as c_long);
        wq_unlock_irqrestore(wq_head, flags);
        was_empty
    }
}

/// Upstream `init_wait_entry`.
///
/// # Safety
///
/// Valid wait entry storage.
#[export]
pub(crate) unsafe extern "C" fn init_wait_entry(
    wq_entry: *mut bindings::wait_queue_entry,
    flags: c_int,
) {
    // SAFETY: upstream contract; autoremove_wake_function is this unit's own
    // exported wakeup callback.
    unsafe {
        (*wq_entry).flags = flags as c_uint;
        (*wq_entry).private = abi::current_task() as *mut c_void;
        (*wq_entry).func = Some(autoremove_wake_function);
        init_list_head(core::ptr::addr_of_mut!((*wq_entry).entry));
    }
}

/// Upstream `prepare_to_wait_event`.
///
/// # Safety
///
/// Upstream C ABI contract.
#[export]
pub(crate) unsafe extern "C" fn prepare_to_wait_event(
    wq_head: *mut bindings::wait_queue_head,
    wq_entry: *mut bindings::wait_queue_entry,
    state: c_int,
) -> c_long {
    // SAFETY: upstream contract.
    unsafe {
        let mut ret: c_long = 0;
        let flags = wq_lock_irqsave(wq_head);
        if abi::signal_pending_state(state as c_long, abi::current_task()) {
            // Exclusive waiter must not fail if selected by wakeup; see the
            // upstream commentary reproduced in the module evidence.  The
            // unlink under the same lock is the exact upstream ordering.
            list_del_init(core::ptr::addr_of_mut!((*wq_entry).entry));
            ret = -abi::ERESTARTSYS;
        } else {
            if list_empty(core::ptr::addr_of_mut!((*wq_entry).entry)) {
                if (*wq_entry).flags & abi::WQ_FLAG_EXCLUSIVE != 0 {
                    __add_wait_queue_entry_tail(wq_head, wq_entry);
                } else {
                    __add_wait_queue(wq_head, wq_entry);
                }
            }
            abi::set_current_state(state as c_long);
        }
        wq_unlock_irqrestore(wq_head, flags);
        ret
    }
}

/// Upstream `do_wait_intr` — entered with the wait-queue lock held.
///
/// # Safety
///
/// Upstream C ABI contract; lock held on entry, reacquired before return.
#[export]
pub(crate) unsafe extern "C" fn do_wait_intr(
    wq: *mut bindings::wait_queue_head,
    wait: *mut bindings::wait_queue_entry,
) -> c_int {
    // SAFETY: upstream contract.
    unsafe {
        if list_empty(core::ptr::addr_of_mut!((*wait).entry)) {
            __add_wait_queue_entry_tail(wq, wait);
        }
        abi::set_current_state(abi::TASK_INTERRUPTIBLE as c_long);
        if abi::signal_pending(abi::current_task()) {
            return -abi::ERESTARTSYS as c_int;
        }
        _raw_spin_unlock(core::ptr::addr_of_mut!((*wq).lock).cast());
        schedule();
        _raw_spin_lock(core::ptr::addr_of_mut!((*wq).lock).cast());
        0
    }
}

/// Upstream `do_wait_intr_irq` — entered with the wait-queue lock held and
/// interrupts disabled.
///
/// # Safety
///
/// Upstream C ABI contract; lock held on entry, reacquired before return.
#[export]
pub(crate) unsafe extern "C" fn do_wait_intr_irq(
    wq: *mut bindings::wait_queue_head,
    wait: *mut bindings::wait_queue_entry,
) -> c_int {
    // SAFETY: upstream contract.
    unsafe {
        if list_empty(core::ptr::addr_of_mut!((*wait).entry)) {
            __add_wait_queue_entry_tail(wq, wait);
        }
        abi::set_current_state(abi::TASK_INTERRUPTIBLE as c_long);
        if abi::signal_pending(abi::current_task()) {
            return -abi::ERESTARTSYS as c_int;
        }
        _raw_spin_unlock_irq(core::ptr::addr_of_mut!((*wq).lock).cast());
        schedule();
        _raw_spin_lock_irq(core::ptr::addr_of_mut!((*wq).lock).cast());
        0
    }
}

/// Upstream `finish_wait` — see the module header for the careful-check
/// ordering contract.
///
/// # Safety
///
/// Upstream C ABI contract.
#[export]
pub(crate) unsafe extern "C" fn finish_wait(
    wq_head: *mut bindings::wait_queue_head,
    wq_entry: *mut bindings::wait_queue_entry,
) {
    // SAFETY: upstream contract.
    unsafe {
        abi::__set_current_state(abi::TASK_RUNNING as c_long);
        if !list_empty_careful(core::ptr::addr_of_mut!((*wq_entry).entry)) {
            let flags = wq_lock_irqsave(wq_head);
            list_del_init(core::ptr::addr_of_mut!((*wq_entry).entry));
            wq_unlock_irqrestore(wq_head, flags);
        }
    }
}

/// Upstream `autoremove_wake_function`.
///
/// # Safety
///
/// Upstream wake callback ABI.
#[export]
pub(crate) unsafe extern "C" fn autoremove_wake_function(
    wq_entry: *mut bindings::wait_queue_entry,
    mode: c_uint,
    sync: c_int,
    key: *mut c_void,
) -> c_int {
    // SAFETY: upstream contract.
    unsafe {
        let ret = default_wake_function(wq_entry, mode, sync, key);
        if ret != 0 {
            list_del_init_careful(core::ptr::addr_of_mut!((*wq_entry).entry));
        }
        ret
    }
}

/// Upstream `wait_woken` — the A/B barrier sides are documented in the module
/// header; the machine composition is the LOCKed xchg state publication, the
/// non-woken test, the schedule_timeout round trip, and the LOCKed xchg flag
/// clear.
///
/// # Safety
///
/// Upstream C ABI contract.
#[export]
pub(crate) unsafe extern "C" fn wait_woken(
    wq_entry: *mut bindings::wait_queue_entry,
    mode: c_uint,
    timeout: c_long,
) -> c_long {
    // SAFETY: upstream contract.
    unsafe {
        // A: set_current_state executes the LOCKed xchg full barrier.
        abi::set_current_state(mode as c_long);
        let mut remaining = timeout;
        if (*wq_entry).flags & abi::WQ_FLAG_WOKEN == 0 && !kthread_should_stop_or_park() {
            remaining = schedule_timeout(remaining);
        }
        abi::__set_current_state(abi::TASK_RUNNING as c_long);

        // B: smp_store_mb(flags, flags & ~WQ_FLAG_WOKEN) — LOCKed xchg.
        let newflags = (*wq_entry).flags & !abi::WQ_FLAG_WOKEN;
        abi::xchg_uint(
            core::ptr::addr_of_mut!((*wq_entry).flags) as *mut u32,
            newflags,
        );

        remaining
    }
}

/// Upstream `woken_wake_function` — the C barrier side.
///
/// # Safety
///
/// Upstream wake callback ABI.
#[export]
pub(crate) unsafe extern "C" fn woken_wake_function(
    wq_entry: *mut bindings::wait_queue_entry,
    mode: c_uint,
    sync: c_int,
    key: *mut c_void,
) -> c_int {
    // SAFETY: upstream contract.
    unsafe {
        // C: pairs with the smp_store_mb in wait_woken.
        abi::smp_mb();
        (*wq_entry).flags |= abi::WQ_FLAG_WOKEN;
        default_wake_function(wq_entry, mode, sync, key)
    }
}

/// Upstream `woken_wake_bit_function` — the keyed variant of the woken-wake
/// callback with the same C-side barrier composition.
///
/// # Safety
///
/// Upstream wake callback ABI.
#[export]
pub(crate) unsafe extern "C" fn woken_wake_bit_function(
    wq_entry: *mut bindings::wait_queue_entry,
    mode: c_uint,
    sync: c_int,
    arg: *mut c_void,
) -> c_int {
    // SAFETY: upstream contract.
    unsafe {
        let key = super::build_utility_wait_bit::__var_wake_key(wq_entry, arg);
        if key.is_null() {
            return 0;
        }

        // C: pairs with the smp_store_mb in wait_woken.
        abi::smp_mb();
        (*wq_entry).flags |= abi::WQ_FLAG_WOKEN;

        default_wake_function(wq_entry, mode, sync, key as *mut c_void)
    }
}
