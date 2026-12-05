// SPDX-License-Identifier: GPL-2.0-only

//! Rust implementation of Linux's light-weight single-linked queue slow/dequeue side.
//!
//! The exact staged-ready queue protocol, spinlock serialization, sentinel publication,
//! release/acquire ordering, reversal of the lockless intrusive list, concatenation order,
//! ABI, and GPL exports of `lib/lwq.c` are preserved. Existing kernel primitive bindings are
//! used for spinlocks, ordered pointer accesses, and the external intrusive-list primitives.
//! There is no C fallback implementation and no C export shim.

use kernel::bindings;
use kernel::prelude::*;

#[inline]
fn ready_ptr(q: *mut bindings::lwq) -> *mut *const kernel::ffi::c_void {
    // SAFETY: caller provides a valid lwq. `ready` is the upstream pointer field;
    // ordered pointer helpers use the same machine-word representation as C.
    unsafe { core::ptr::addr_of_mut!((*q).ready) as *mut *const kernel::ffi::c_void }
}

#[inline]
unsafe fn store_ready_release(q: *mut bindings::lwq, value: *mut bindings::llist_node) {
    // SAFETY: forwarded caller contract; exact upstream smp_store_release primitive.
    unsafe {
        bindings::atomic_ptr_set_release(
            ready_ptr(q),
            value as *const kernel::ffi::c_void,
        )
    };
}

/// Dequeue the oldest entry from the staged ready list, refreshing it from the
/// lockless new-entry list when exhausted.
///
/// # Safety
///
/// `q` must be a valid initialized `struct lwq`. The caller must use the upstream
/// context discipline for dequeue-side spinlock use.
#[export]
pub unsafe extern "C" fn __lwq_dequeue(q: *mut bindings::lwq) -> *mut bindings::llist_node {
    // SAFETY: exact upstream external inline empty predicate, exposed as a primitive helper.
    if unsafe { bindings::lwq_lwq_empty(q) } {
        return core::ptr::null_mut();
    }

    // SAFETY: caller provides a valid initialized spinlock in the queue.
    unsafe { bindings::spin_lock(core::ptr::addr_of_mut!((*q).lock)) };

    // Inside the lock ordinary single-copy access is the upstream behavior.
    let mut this = unsafe { (*q).ready };
    if this.is_null() && unsafe { !bindings::lwq_llist_empty(core::ptr::addr_of_mut!((*q).new)) } {
        // SAFETY: exact upstream sentinel publication before moving entries from the lockless
        // producer list into the staged ready list.
        unsafe {
            store_ready_release(q, 1usize as *mut bindings::llist_node)
        };

        // SAFETY: `llist_del_all` is the external lockless-list primitive and
        // `llist_reverse_order` is the already migrated Rust implementation of that primitive.
        this = unsafe {
            bindings::llist_reverse_order(bindings::lwq_llist_del_all(
                core::ptr::addr_of_mut!((*q).new),
            ))
        };
        if this.is_null() {
            // SAFETY: q is valid and this thread holds the queue spinlock.
            unsafe { (*q).ready = core::ptr::null_mut() };
        }
    }

    if !this.is_null() {
        // SAFETY: `this` is a valid linked-list node owned by the queue while locked.
        unsafe { (*q).ready = (*this).next };
    }

    // SAFETY: this thread owns the queue spinlock.
    unsafe { bindings::spin_unlock(core::ptr::addr_of_mut!((*q).lock)) };
    this
}

/// Dequeue all currently enqueued objects as one oldest-first linked list.
///
/// # Safety
///
/// `q` must be a valid initialized `struct lwq` with the upstream dequeue-side
/// context discipline.
#[export]
pub unsafe extern "C" fn lwq_dequeue_all(q: *mut bindings::lwq) -> *mut bindings::llist_node {
    // SAFETY: exact upstream external inline empty predicate.
    if unsafe { bindings::lwq_lwq_empty(q) } {
        return core::ptr::null_mut();
    }

    // SAFETY: caller provides a valid initialized spinlock in the queue.
    unsafe { bindings::spin_lock(core::ptr::addr_of_mut!((*q).lock)) };
    let r = unsafe { (*q).ready };
    // SAFETY: q is valid and locked.
    unsafe { (*q).ready = core::ptr::null_mut() };
    let t = unsafe { bindings::lwq_llist_del_all(core::ptr::addr_of_mut!((*q).new)) };
    // SAFETY: this thread owns the queue spinlock.
    unsafe { bindings::spin_unlock(core::ptr::addr_of_mut!((*q).lock)) };

    // Find the end of the staged list exactly as upstream, then append the reversed
    // producer-list snapshot. The scan has no side effects beyond pointer traversal.
    let mut tail = r;
    if tail.is_null() {
        // SAFETY: `llist_reverse_order` is the external/migrated list primitive.
        return unsafe { bindings::llist_reverse_order(t) };
    }

    // SAFETY: nodes in the detached list are owned by this operation and remain valid
    // until returned to the caller. Traversal stops at the final null next pointer.
    while unsafe { !(*tail).next.is_null() } {
        tail = unsafe { (*tail).next };
    }
    // SAFETY: `tail` is the final node in the detached staged list.
    unsafe {
        (*tail).next = bindings::llist_reverse_order(t);
    }
    r
}

kernel::export_c_symbol_gpl!(__lwq_dequeue);
kernel::export_c_symbol_gpl!(lwq_dequeue_all);

struct LwqModule;

impl kernel::Module for LwqModule {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(Self)
    }
}

module! {
    type: LwqModule,
    name: "lwq",
    authors: ["Linux kernel contributors", "Linux Rust migration contributors"],
    description: "Light-weight single-linked queue implemented in Rust",
    license: "GPL",
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(lwq_rust)]
mod tests {
    use super::*;
    use core::mem::MaybeUninit;

    unsafe fn init_queue(q: *mut bindings::lwq) {
        // SAFETY: caller provides valid uninitialized storage; helper exposes upstream lwq_init.
        unsafe { bindings::lwq_lwq_init(q) };
    }

    unsafe fn enqueue(node: *mut bindings::llist_node, q: *mut bindings::lwq) -> bool {
        // The public API takes an lwq_node, whose first and only field is this llist node.
        // SAFETY: caller keeps the node alive and uses it exclusively through the queue.
        unsafe { bindings::lwq_lwq_enqueue(node.cast(), q) }
    }

    #[test]
    fn dequeue_is_oldest_first_after_refresh() {
        let mut q = MaybeUninit::<bindings::lwq>::uninit();
        let mut a = bindings::llist_node { next: core::ptr::null_mut() };
        let mut b = bindings::llist_node { next: core::ptr::null_mut() };
        unsafe {
            init_queue(q.as_mut_ptr());
            assert!(__lwq_dequeue(q.as_mut_ptr()).is_null());
            assert!(enqueue(&mut a, q.as_mut_ptr()));
            enqueue(&mut b, q.as_mut_ptr());
            assert_eq!(__lwq_dequeue(q.as_mut_ptr()), &mut a as *mut _);
            assert_eq!(__lwq_dequeue(q.as_mut_ptr()), &mut b as *mut _);
            assert!(__lwq_dequeue(q.as_mut_ptr()).is_null());
        }
    }

    #[test]
    fn dequeue_all_concatenates_ready_then_reversed_new_entries() {
        let mut q = MaybeUninit::<bindings::lwq>::uninit();
        let mut a = bindings::llist_node { next: core::ptr::null_mut() };
        let mut b = bindings::llist_node { next: core::ptr::null_mut() };
        let mut c = bindings::llist_node { next: core::ptr::null_mut() };
        let mut d = bindings::llist_node { next: core::ptr::null_mut() };
        unsafe {
            init_queue(q.as_mut_ptr());
            enqueue(&mut a, q.as_mut_ptr());
            enqueue(&mut b, q.as_mut_ptr());
            assert_eq!(__lwq_dequeue(q.as_mut_ptr()), &mut a as *mut _);
            enqueue(&mut c, q.as_mut_ptr());
            enqueue(&mut d, q.as_mut_ptr());

            let all = lwq_dequeue_all(q.as_mut_ptr());
            assert_eq!(all, &mut b as *mut _);
            assert_eq!((*all).next, &mut c as *mut _);
            assert_eq!((*(*all).next).next, &mut d as *mut _);
            assert!((*(*(*all).next).next).next.is_null());
            assert!(lwq_dequeue_all(q.as_mut_ptr()).is_null());
        }
    }
}
