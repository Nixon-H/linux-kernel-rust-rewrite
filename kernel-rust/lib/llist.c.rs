// SPDX-License-Identifier: GPL-2.0-only

//! Pure-Rust implementation of the kernel lock-less NULL-terminated singly linked list
//! out-of-line helpers.
//!
//! The implementation deliberately uses `kernel::sync::atomic`, whose operations map to the
//! Linux Kernel Memory Model primitives used by upstream C: `smp_load_acquire()`, `READ_ONCE()`,
//! and the non-suffixed, fully-ordered-on-success `try_cmpxchg()`. Rust/C++ atomics are not a
//! substitute for those LKMM primitives. Only primitive-only kernel bindings are involved; all
//! list traversal, retry, unlinking, reversal, ABI, and export logic is Rust here. There is no C
//! fallback implementation and no C export shim.

use kernel::bindings;
use kernel::prelude::*;
use kernel::sync::atomic::{atomic_load, cmpxchg, Acquire, Full, Relaxed};

type NodePtr = *mut bindings::llist_node;

/// Delete the first entry of a lock-less list.
///
/// If the list is empty, returns null; otherwise deletes and returns the first entry, which is
/// the newest added one.
///
/// # Safety
///
/// `head` must point to a valid, initialized `struct llist_head`. The upstream concurrency
/// contract is unchanged: only one `llist_del_first()` consumer may run concurrently with
/// lockless producers; multiple deletion-side consumers require external serialization or must
/// use `llist_del_all()` as documented in `include/linux/llist.h`. Nodes in the shared list must
/// remain valid until detached, and the caller owns a successfully returned node.
#[export]
pub unsafe extern "C" fn llist_del_first(head: *mut bindings::llist_head) -> NodePtr {
    // SAFETY: `head` is valid under the caller contract. Forming the field pointer does not
    // create a Rust reference to the locklessly shared word.
    let first = unsafe { core::ptr::addr_of_mut!((*head).first) };

    // SAFETY: `first` is a valid, naturally aligned pointer word. All concurrent updates to it
    // are kernel atomic operations (`llist_add*()` compare-exchange, `llist_del_all()` exchange,
    // or this implementation's compare-exchange); initialization happens before sharing. Acquire
    // is the exact upstream `smp_load_acquire(&head->first)` operation.
    let mut entry = unsafe { atomic_load(first, Acquire) };

    loop {
        if entry.is_null() {
            return core::ptr::null_mut();
        }

        // SAFETY: `entry` is a valid linked node under the upstream contract. Forming the field
        // pointer does not create a reference to shared memory.
        let next_ptr = unsafe { core::ptr::addr_of_mut!((*entry).next) };
        // SAFETY: `next_ptr` is valid and naturally aligned. Relaxed atomic access is the exact
        // upstream `READ_ONCE(entry->next)` operation; lockless writers follow the upstream
        // publication/ownership discipline.
        let next = unsafe { atomic_load(next_ptr, Relaxed) };

        // SAFETY: as for the acquire load above. `Full` selects the non-suffixed kernel
        // `try_cmpxchg()` primitive: fully ordered on success, unordered on failure, with the
        // current value returned on failure. The retry assignment is therefore the upstream
        // in-out `entry` update exactly.
        match unsafe { cmpxchg(first, entry, next, Full) } {
            Ok(_) => return entry,
            Err(current) => entry = current,
        }
    }
}

/// Delete `this` entry if it is currently the first entry of a lock-less list.
///
/// Returns true when `this` was the first entry and was deleted; otherwise returns false.
///
/// # Safety
///
/// `head` must point to a valid, initialized list head and `this` must be a valid list entry
/// under the upstream API contract. Concurrent callers may use this operation with lockless
/// producers only when every caller supplies a distinct `this` node, exactly as documented for
/// the upstream C implementation.
#[export]
pub unsafe extern "C" fn llist_del_first_this(
    head: *mut bindings::llist_head,
    this: NodePtr,
) -> bool {
    // SAFETY: `head` is valid under the caller contract; no reference to shared memory is made.
    let first = unsafe { core::ptr::addr_of_mut!((*head).first) };

    // SAFETY: same object validity and atomic-access invariants as in `llist_del_first()`.
    // This is the exact upstream acquire load that orders against the successful fully ordered
    // compare-exchange.
    let mut entry = unsafe { atomic_load(first, Acquire) };

    loop {
        if entry != this {
            return false;
        }

        // SAFETY: when `entry == this`, the upstream contract requires `this` to be a valid
        // linked node. As upstream, a null `this` is not a supported sentinel for an empty list.
        let next_ptr = unsafe { core::ptr::addr_of_mut!((*entry).next) };
        // SAFETY: exact upstream `READ_ONCE(entry->next)` primitive.
        let next = unsafe { atomic_load(next_ptr, Relaxed) };

        // SAFETY: same head-word validity and atomic-access invariants as in
        // `llist_del_first()`. `Full` is the non-suffixed upstream `try_cmpxchg()` operation.
        match unsafe { cmpxchg(first, entry, next, Full) } {
            Ok(_) => return true,
            Err(current) => entry = current,
        }
    }
}

/// Reverse the order of a detached lock-less list chain.
///
/// Returns the new first entry of the reversed chain, or null for an empty chain.
///
/// # Safety
///
/// `head` must be null or the first node of a valid NULL-terminated chain that is detached from
/// the shared lock-less list and exclusively owned by the caller. No other execution context may
/// access the chain while it is reversed. These are the upstream ownership requirements; this
/// operation intentionally performs no atomic synchronization.
#[export]
pub unsafe extern "C" fn llist_reverse_order(mut head: NodePtr) -> NodePtr {
    let mut new_head: NodePtr = core::ptr::null_mut();

    while !head.is_null() {
        let tmp = head;
        // SAFETY: caller owns the detached chain, and every node in it is valid under the
        // upstream API contract.
        head = unsafe { (*head).next };
        // SAFETY: `tmp` is a valid node in the exclusively owned detached chain.
        unsafe { (*tmp).next = new_head };
        new_head = tmp;
    }

    new_head
}

// Emit the exact upstream GPL-only export metadata directly from Rust. `#[export]` supplies
// C-visible unmangled symbols and compile-time signature checking; these macros supply the
// `.export_symbol` records corresponding to the three upstream `EXPORT_SYMBOL_GPL()` lines.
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

        assert!(unsafe { llist_reverse_order(core::ptr::null_mut()) }.is_null());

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
    fn delete_first_unlinks_newest_first() {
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

        assert_eq!(
            unsafe { llist_del_first(core::ptr::addr_of_mut!(head)) },
            core::ptr::addr_of_mut!(b)
        );
        assert_eq!(head.first, core::ptr::addr_of_mut!(a));
        assert_eq!(
            unsafe { llist_del_first(core::ptr::addr_of_mut!(head)) },
            core::ptr::addr_of_mut!(a)
        );
        assert!(head.first.is_null());
        assert!(unsafe { llist_del_first(core::ptr::addr_of_mut!(head)) }.is_null());
    }

    #[test]
    fn delete_first_this_only_deletes_current_head() {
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

        assert!(!unsafe {
            llist_del_first_this(core::ptr::addr_of_mut!(head), core::ptr::addr_of_mut!(a))
        });
        assert_eq!(head.first, core::ptr::addr_of_mut!(b));
        assert_eq!(b.next, core::ptr::addr_of_mut!(a));

        assert!(unsafe {
            llist_del_first_this(core::ptr::addr_of_mut!(head), core::ptr::addr_of_mut!(b))
        });
        assert_eq!(head.first, core::ptr::addr_of_mut!(a));

        assert!(!unsafe {
            llist_del_first_this(core::ptr::addr_of_mut!(head), core::ptr::addr_of_mut!(b))
        });
        assert!(unsafe {
            llist_del_first_this(core::ptr::addr_of_mut!(head), core::ptr::addr_of_mut!(a))
        });
        assert!(head.first.is_null());
    }
}
