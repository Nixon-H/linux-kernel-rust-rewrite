// SPDX-License-Identifier: GPL-2.0-only
//! Genuine source-level Rust port of Linux 7.3.7 `kernel/sched/swait.c` as
//! textually included by `kernel/sched/build_utility.c`.
//!
//! Simple wait queues — the raw-spinlock-protected sleep/wake primitive used
//! by completions and by drivers that cannot tolerate the full waitqueue
//! machinery.
//!
//! Locking exactness: all queue manipulation is under the raw spinlock with
//! the upstream irqsave/irq variants.  `swake_up_all` preserves the exact
//! splice-and-relock drop-round composition: the lock is released and
//! reacquired between wakeups so IRQ-disabled callers see bounded hold time,
//! with the loop terminating early when the spliced list empties.
//!
//! CONFIG dependency edges: LOCKDEP unset (class registration no-ops),
//! PREEMPT_RT unset.  No scheduler-config wildcard affects this file.

use kernel::bindings;
use kernel::ffi::{c_int, c_long, c_uint, c_ulong};
use kernel::prelude::*;

use super::build_utility_abi as abi;
use super::build_utility_wait as wait;

unsafe extern "C" {
    fn _raw_spin_lock_irq(lock: *mut bindings::raw_spinlock_t);
    fn _raw_spin_unlock_irq(lock: *mut bindings::raw_spinlock_t);
    fn _raw_spin_lock_irqsave(lock: *mut bindings::raw_spinlock_t) -> c_ulong;
    fn _raw_spin_unlock_irqrestore(lock: *mut bindings::raw_spinlock_t, flags: c_ulong);
    fn try_to_wake_up(
        task: *mut bindings::task_struct,
        state: c_uint,
        wake_flags: c_int,
    ) -> c_int;
    fn wake_up_state(task: *mut bindings::task_struct, state: c_uint) -> c_int;
}

const _: () = assert!(core::mem::size_of::<bindings::swait_queue_head>() == 24);
const _: () = assert!(core::mem::offset_of!(bindings::swait_queue_head, lock) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::swait_queue_head, task_list) == 8);
const _: () = assert!(core::mem::size_of::<bindings::swait_queue>() == 24);
const _: () = assert!(core::mem::offset_of!(bindings::swait_queue, task) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::swait_queue, task_list) == 8);

/// raw_spin_lock_irqsave on the swait queue head lock.
///
/// # Safety
///
/// Valid queue storage.
#[inline(always)]
pub(crate) unsafe fn swq_lock_irqsave(q: *mut bindings::swait_queue_head) -> c_ulong {
    // SAFETY: caller contract.
    unsafe { _raw_spin_lock_irqsave(core::ptr::addr_of_mut!((*q).lock).cast()) }
}

/// raw_spin_unlock_irqrestore on the swait queue head lock.
///
/// # Safety
///
/// Lock held.
#[inline(always)]
pub(crate) unsafe fn swq_unlock_irqrestore(q: *mut bindings::swait_queue_head, flags: c_ulong) {
    // SAFETY: caller contract.
    unsafe { _raw_spin_unlock_irqrestore(core::ptr::addr_of_mut!((*q).lock).cast(), flags) }
}

/// Upstream `__init_swait_queue_head`.  raw_spin_lock_init zeroes the lock
/// word; lockdep registration is inactive.
///
/// # Safety
///
/// Valid uninitialized queue storage.
#[export]
pub(crate) unsafe extern "C" fn __init_swait_queue_head(
    q: *mut bindings::swait_queue_head,
    _name: *const u8,
    _key: *mut bindings::lock_class_key,
) {
    // SAFETY: upstream contract.
    unsafe {
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*q).lock).cast::<u32>(), 0);
        wait::init_list_head(core::ptr::addr_of_mut!((*q).task_list));
    }
}

/// Upstream `swake_up_locked` — wake the first waiter with the lock held.
///
/// # Safety
///
/// Queue lock held.
#[export]
pub(crate) unsafe extern "C" fn swake_up_locked(
    q: *mut bindings::swait_queue_head,
    wake_flags: c_int,
) {
    // SAFETY: upstream contract.
    unsafe {
        let head = core::ptr::addr_of_mut!((*q).task_list);
        if wait::list_empty(head) {
            return;
        }
        // list_first_entry: task_list member is at offset 8 in swait_queue.
        let first = core::ptr::read_volatile(core::ptr::addr_of!((*head).next));
        let curr = first.cast::<u8>().sub(8) as *mut bindings::swait_queue;
        try_to_wake_up((*curr).task, abi::TASK_NORMAL, wake_flags);
        wait::list_del_init(core::ptr::addr_of_mut!((*curr).task_list));
    }
}

/// Upstream `swake_up_all_locked` — completions-only all-wake loop with the
/// lock held.  Absent from bindgen (not declared in a bindgen-included
/// header), so exact-name emission uses export_name.
///
/// # Safety
///
/// Queue lock held.
#[inline(never)]
#[export_name = "swake_up_all_locked"]
pub(crate) unsafe extern "C" fn swake_up_all_locked_impl(q: *mut bindings::swait_queue_head) {
    // SAFETY: upstream contract.
    unsafe {
        while !wait::list_empty(core::ptr::addr_of_mut!((*q).task_list)) {
            swake_up_locked(q, 0);
        }
    }
}

/// Upstream `swake_up_one`.
///
/// # Safety
///
/// Upstream C ABI contract.
#[export]
pub(crate) unsafe extern "C" fn swake_up_one(q: *mut bindings::swait_queue_head) {
    // SAFETY: upstream contract.
    unsafe {
        let flags = swq_lock_irqsave(q);
        swake_up_locked(q, 0);
        swq_unlock_irqrestore(q, flags);
    }
}

/// Upstream `swake_up_all` — splice-then-wake with the exact drop-round
/// composition documented in the module header.
///
/// # Safety
///
/// Must not be called from IRQ-disabled context (upstream contract).
#[export]
pub(crate) unsafe extern "C" fn swake_up_all(q: *mut bindings::swait_queue_head) {
    // SAFETY: upstream contract.  `tmp` is a stack list head.
    unsafe {
        let mut tmp = bindings::list_head {
            next: core::ptr::null_mut(),
            prev: core::ptr::null_mut(),
        };
        wait::init_list_head(&mut tmp);

        _raw_spin_lock_irq(core::ptr::addr_of_mut!((*q).lock).cast());
        wait::list_splice_init(core::ptr::addr_of_mut!((*q).task_list), &mut tmp);
        while !wait::list_empty(&tmp) {
            let first = core::ptr::read_volatile(core::ptr::addr_of!(tmp.next));
            let curr = first.cast::<u8>().sub(8) as *mut bindings::swait_queue;
            wake_up_state((*curr).task, abi::TASK_NORMAL);
            wait::list_del_init(core::ptr::addr_of_mut!((*curr).task_list));

            if wait::list_empty(&tmp) {
                break;
            }
            _raw_spin_unlock_irq(core::ptr::addr_of_mut!((*q).lock).cast());
            _raw_spin_lock_irq(core::ptr::addr_of_mut!((*q).lock).cast());
        }
        _raw_spin_unlock_irq(core::ptr::addr_of_mut!((*q).lock).cast());
    }
}

/// Upstream `__prepare_to_swait` — lock already held.
///
/// # Safety
///
/// Queue lock held; valid wait storage.
#[inline(never)]
#[export_name = "__prepare_to_swait"]
pub(crate) unsafe extern "C" fn prepare_to_swait_locked_impl(
    q: *mut bindings::swait_queue_head,
    wait_entry: *mut bindings::swait_queue,
) {
    // SAFETY: upstream contract.
    unsafe {
        (*wait_entry).task = abi::current_task();
        if wait::list_empty(core::ptr::addr_of_mut!((*wait_entry).task_list)) {
            wait::list_add_tail(
                core::ptr::addr_of_mut!((*wait_entry).task_list),
                core::ptr::addr_of_mut!((*q).task_list),
            );
        }
    }
}


/// Upstream `prepare_to_swait_exclusive`.
///
/// # Safety
///
/// Upstream C ABI contract.
#[export]
pub(crate) unsafe extern "C" fn prepare_to_swait_exclusive(
    q: *mut bindings::swait_queue_head,
    wait_entry: *mut bindings::swait_queue,
    state: c_int,
) {
    // SAFETY: upstream contract.
    unsafe {
        let flags = swq_lock_irqsave(q);
        prepare_to_swait_locked_impl(q, wait_entry);
        abi::set_current_state(state as c_long);
        swq_unlock_irqrestore(q, flags);
    }
}

/// Upstream `prepare_to_swait_event`.
///
/// # Safety
///
/// Upstream C ABI contract.
#[export]
pub(crate) unsafe extern "C" fn prepare_to_swait_event(
    q: *mut bindings::swait_queue_head,
    wait_entry: *mut bindings::swait_queue,
    state: c_int,
) -> c_long {
    // SAFETY: upstream contract.
    unsafe {
        let mut ret: c_long = 0;
        let flags = swq_lock_irqsave(q);
        if abi::signal_pending_state(state as c_long, abi::current_task()) {
            // See prepare_to_wait_event(): subsequent swake_up_one() must not
            // see us; the unlink under the same lock is the exact ordering.
            wait::list_del_init(core::ptr::addr_of_mut!((*wait_entry).task_list));
            ret = -abi::ERESTARTSYS;
        } else {
            prepare_to_swait_locked_impl(q, wait_entry);
            abi::set_current_state(state as c_long);
        }
        swq_unlock_irqrestore(q, flags);
        ret
    }
}

/// Upstream `__finish_swait` — lock held.
///
/// # Safety
///
/// Queue lock held; valid wait storage.
#[export]
pub(crate) unsafe extern "C" fn __finish_swait(
    _q: *mut bindings::swait_queue_head,
    wait_entry: *mut bindings::swait_queue,
) {
    // SAFETY: upstream contract.
    unsafe {
        abi::__set_current_state(abi::TASK_RUNNING as c_long);
        if !wait::list_empty(core::ptr::addr_of_mut!((*wait_entry).task_list)) {
            wait::list_del_init(core::ptr::addr_of_mut!((*wait_entry).task_list));
        }
    }
}

/// Upstream `finish_swait` — careful-check fast path exactly like finish_wait.
///
/// # Safety
///
/// Upstream C ABI contract.
#[export]
pub(crate) unsafe extern "C" fn finish_swait(
    q: *mut bindings::swait_queue_head,
    wait_entry: *mut bindings::swait_queue,
) {
    // SAFETY: upstream contract.
    unsafe {
        abi::__set_current_state(abi::TASK_RUNNING as c_long);
        if !wait::list_empty_careful(core::ptr::addr_of_mut!((*wait_entry).task_list)) {
            let flags = swq_lock_irqsave(q);
            wait::list_del_init(core::ptr::addr_of_mut!((*wait_entry).task_list));
            swq_unlock_irqrestore(q, flags);
        }
    }
}
