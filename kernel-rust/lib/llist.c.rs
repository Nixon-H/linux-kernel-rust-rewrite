// SPDX-License-Identifier: GPL-2.0-only

//! Rust implementation of the kernel lock-less NULL-terminated singly linked list helpers.

use core::sync::atomic::{AtomicPtr, Ordering};
use kernel::bindings;
use kernel::prelude::*;

type NodePtr = *mut bindings::llist_node;

#[inline]
fn atomic_head(head: *mut bindings::llist_head) -> &'static AtomicPtr<bindings::llist_node> {
    // SAFETY: `first` is the only and first field of `llist_head`, so the object has the same
    // address as the pointer word. AtomicPtr has pointer size/alignment. The upstream API uses
    // compare-exchange atomics on this word and requires `head` to be valid.
    unsafe { &*head.cast::<AtomicPtr<bindings::llist_node>>() }
}

#[inline]
fn load_next(entry: NodePtr) -> NodePtr {
    // SAFETY: The upstream llist contract requires entries still linked in the shared list to be
    // valid. `read_volatile` mirrors READ_ONCE without creating a Rust reference to shared memory.
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*entry).next)) }
}

/// Delete the first entry of a lock-less list.
///
/// # Safety
///
/// `head` must point to a valid lock-less list head. The upstream single-consumer concurrency
/// contract must be respected; nodes are valid until detached and owned by the caller.
#[export]
pub unsafe extern "C" fn llist_del_first(
    head: *mut bindings::llist_head,
) -> *mut bindings::llist_node {
    let atomic = atomic_head(head);
    let mut entry = atomic.load(Ordering::Acquire);

    loop {
        if entry.is_null() {
            return core::ptr::null_mut();
        }
        let next = load_next(entry);
        match atomic.compare_exchange(entry, next, Ordering::AcqRel, Ordering::Acquire) {
            Ok(_) => return entry,
            Err(cur) => entry = cur,
        }
    }
}

/// Delete a given entry if it is the first entry of a lock-less list.
///
/// # Safety
///
/// `head` and `this` must be valid objects under the upstream API contract; each concurrent
/// caller must supply a distinct `this` node.
#[export]
pub unsafe extern "C" fn llist_del_first_this(
    head: *mut bindings::llist_head,
    this: *mut bindings::llist_node,
) -> bool {
    let atomic = atomic_head(head);
    let mut entry = atomic.load(Ordering::Acquire);

    loop {
        if entry != this {
            return false;
        }
        let next = load_next(entry);
        match atomic.compare_exchange(entry, next, Ordering::AcqRel, Ordering::Acquire) {
            Ok(_) => return true,
            Err(cur) => entry = cur,
        }
    }
}

/// Reverse a detached lock-less list chain.
///
/// # Safety
///
/// `head` must be a valid detached singly linked chain owned by the caller, or null. No other
/// thread may access the chain during this operation.
#[export]
pub unsafe extern "C" fn llist_reverse_order(
    mut head: *mut bindings::llist_node,
) -> *mut bindings::llist_node {
    let mut new_head: NodePtr = core::ptr::null_mut();

    while !head.is_null() {
        let tmp = head;
        // SAFETY: The caller owns this detached chain and each node is valid.
        head = unsafe { (*head).next };
        // SAFETY: Same ownership guarantee; relinking detached nodes is unique here.
        unsafe { (*tmp).next = new_head };
        new_head = tmp;
    }

    new_head
}

kernel::export_c_symbol_gpl!(llist_del_first);
kernel::export_c_symbol_gpl!(llist_del_first_this);
kernel::export_c_symbol_gpl!(llist_reverse_order);

struct LlistModule;

impl kernel::Module for LlistModule {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(Self)
    }
}

module! {
    type: LlistModule,
    name: "llist",
    authors: ["Huang Ying", "Linux Rust migration contributors"],
    description: "Lock-less singly linked list helpers implemented in Rust",
    license: "GPL",
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(llist_rust)]
mod tests {
    use super::*;

    #[test]
    fn reverse_detached_chain() {
        let mut a = bindings::llist_node {
            next: core::ptr::null_mut(),
        };
        let mut b = bindings::llist_node {
            next: core::ptr::null_mut(),
        };
        let mut c = bindings::llist_node {
            next: core::ptr::null_mut(),
        };
        a.next = core::ptr::addr_of_mut!(b);
        b.next = core::ptr::addr_of_mut!(c);

        let first = unsafe { llist_reverse_order(core::ptr::addr_of_mut!(a)) };
        assert_eq!(first, core::ptr::addr_of_mut!(c));
        assert_eq!(unsafe { (*first).next }, core::ptr::addr_of_mut!(b));
        assert_eq!(
            unsafe { (*core::ptr::addr_of_mut!(b)).next },
            core::ptr::addr_of_mut!(a)
        );
        assert!(unsafe { (*core::ptr::addr_of_mut!(a)).next }.is_null());
    }

    #[test]
    fn delete_first_and_this() {
        let mut head = bindings::llist_head {
            first: core::ptr::null_mut(),
        };
        let mut a = bindings::llist_node {
            next: core::ptr::null_mut(),
        };
        let mut b = bindings::llist_node {
            next: core::ptr::null_mut(),
        };
        b.next = core::ptr::addr_of_mut!(a);
        head.first = core::ptr::addr_of_mut!(b);

        assert!(
            unsafe {
                llist_del_first_this(core::ptr::addr_of_mut!(head), core::ptr::addr_of_mut!(a))
            } == false
        );
        assert!(unsafe {
            llist_del_first_this(core::ptr::addr_of_mut!(head), core::ptr::addr_of_mut!(b))
        });
        assert_eq!(
            unsafe { llist_del_first(core::ptr::addr_of_mut!(head)) },
            core::ptr::addr_of_mut!(a)
        );
        assert!(unsafe { llist_del_first(core::ptr::addr_of_mut!(head)) }.is_null());
    }
}
