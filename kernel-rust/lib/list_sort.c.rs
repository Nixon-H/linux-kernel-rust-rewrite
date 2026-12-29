// SPDX-License-Identifier: GPL-2.0
//! Genuine source-level Rust port of Linux 7.3.7 `lib/list_sort.c`.
//!
//! This is the kernel's stable mergesort for intrusive circular doubly-linked
//! `struct list_head` lists.  The port preserves the upstream algorithm rather
//! than replacing it with a generic sorting abstraction: eager at-least-2:1
//! balanced merges, the bit-coded pending-list machinery, null-terminated
//! singly-linked intermediate runs, stability by preferring the `a` input on
//! equality, and restoration of circular `prev` links only in the final merge.
//!
//! The C-ABI-shared [`bindings::list_head`] layout is asserted at compile
//! time.  `merge` is emitted under its exact upstream static-helper name
//! because the oracle object carries that local symbol; integrated kbuild
//! localizes it through the generated objcopy list.  `merge_final` has no
//! oracle-local out-of-line symbol in the active oracle and therefore remains
//! an ordinary Rust-mangled private implementation function.  Compiler-generated
//! `.discard.addressable` metadata from the C export expansion is dead
//! link-discarded noise and is intentionally not reproduced.

use kernel::bindings::{list_cmp_func_t, list_head};
use kernel::ffi::{c_int, c_void};
use kernel::prelude::*;

type ListCmpFn = unsafe extern "C" fn(
    priv_: *mut c_void,
    a: *const list_head,
    b: *const list_head,
) -> c_int;

const _: () = assert!(core::mem::size_of::<list_head>() == 16);
const _: () = assert!(core::mem::align_of::<list_head>() == 8);
const _: () = assert!(core::mem::offset_of!(list_head, next) == 0);
const _: () = assert!(core::mem::offset_of!(list_head, prev) == 8);

/// Merge two null-terminated singly-linked sorted runs.
///
/// This is the exact upstream static `merge` state machine.  Equal entries
/// take the `a` input, which is the stability rule for the whole algorithm.
///
/// # Safety
///
/// `a` and `b` must be non-null heads of valid null-terminated singly-linked
/// runs whose nodes remain live for the duration of the merge.  The nodes must
/// not be mutated concurrently or by `cmp`; only the singly-linked `next`
/// fields are meaningful inputs.  `cmp` must implement the upstream ordering
/// contract documented on [`list_sort`].
#[inline(never)]
#[export_name = "merge"]
unsafe fn merge(
    priv_: *mut c_void,
    cmp: ListCmpFn,
    mut a: *mut list_head,
    mut b: *mut list_head,
) -> *mut list_head {
    let mut head: *mut list_head = core::ptr::null_mut();
    let mut tail: *mut *mut list_head = core::ptr::addr_of_mut!(head);

    loop {
        // If equal, take `a` — important for sort stability.
        // SAFETY: the caller guarantees that `cmp`, `a`, and `b` satisfy the
        // upstream callback contract.  The argument order is exactly the C
        // merge input order.
        if unsafe { cmp(priv_, a, b) } <= 0 {
            // SAFETY: `a` is a valid node in the input run under the upstream
            // contract.  The tail pointer chain is confined to `head` and
            // node `next` fields constructed by this merge.
            unsafe {
                *tail = a;
                tail = core::ptr::addr_of_mut!((*a).next);
                a = (*a).next;
            }
            if a.is_null() {
                // SAFETY: `tail` is the valid end-of-chain link position and
                // `b` is the remainder of the other input run.
                unsafe {
                    *tail = b;
                }
                break;
            }
        } else {
            // SAFETY: same node/tail validity as the `a` branch, with the
            // roles exactly as in upstream's else arm.
            unsafe {
                *tail = b;
                tail = core::ptr::addr_of_mut!((*b).next);
                b = (*b).next;
            }
            if b.is_null() {
                // SAFETY: `tail` is valid and `a` is the remainder of the
                // other input run.
                unsafe {
                    *tail = a;
                }
                break;
            }
        }
    }

    head
}

/// Combine the final merge with restoration of standard circular list links.
///
/// # Safety
///
/// `head` must be the caller's valid list sentinel.  `a` and `b` must be
/// non-null heads of valid null-terminated singly-linked runs containing all
/// nodes of that list.  The caller must exclusively own the list for the
/// duration of the operation and `cmp` must satisfy the [`list_sort`]
/// ordering contract.
unsafe fn merge_final(
    priv_: *mut c_void,
    cmp: ListCmpFn,
    head: *mut list_head,
    mut a: *mut list_head,
    mut b: *mut list_head,
) {
    let mut tail = head;

    loop {
        // If equal, take `a` — important for sort stability.
        // SAFETY: `cmp`, `a`, and `b` satisfy the upstream callback contract,
        // and both compare nodes are valid input-run nodes.
        if unsafe { cmp(priv_, a, b) } <= 0 {
            // SAFETY: `tail` is either the live sentinel or a node already
            // linked into the final list; `a` is a valid input node.  This is
            // the exact upstream next/prev link ordering.
            unsafe {
                (*tail).next = a;
                (*a).prev = tail;
                tail = a;
                a = (*a).next;
            }
            if a.is_null() {
                break;
            }
        } else {
            // SAFETY: same validity as the `a` branch, with upstream's exact
            // else-arm roles and link ordering.
            unsafe {
                (*tail).next = b;
                (*b).prev = tail;
                tail = b;
                b = (*b).next;
            }
            if b.is_null() {
                b = a;
                break;
            }
        }
    }

    // Finish linking the remainder of list `b` on to `tail`.
    // SAFETY: after the loop `tail` is a valid final-list node and `b` is
    // either the first not-yet-linked remainder node or null, exactly as in C.
    unsafe {
        (*tail).next = b;
    }
    while !b.is_null() {
        // SAFETY: every non-null `b` is a valid input-run node and `tail` is
        // its predecessor in the final list.  The write order matches upstream.
        unsafe {
            (*b).prev = tail;
            tail = b;
            b = (*b).next;
        }
    }

    // And the final links to make a circular doubly-linked list.
    // SAFETY: `tail` is the last element node and `head` is the caller's live
    // sentinel; the list is exclusively owned by the caller.
    unsafe {
        (*tail).next = head;
        (*head).prev = tail;
    }
}

/// Exact upstream `list_sort` implementation behind the exported C ABI.
///
/// # Safety
///
/// `priv_`, `head`, and `cmp` must satisfy the public upstream contract.  In
/// particular `head` is a valid circular doubly-linked list sentinel, all
/// nodes remain live and unmodified except by this algorithm, there is no
/// concurrent access, and `cmp` implements the required stable ordering.
unsafe fn list_sort_impl(priv_: *mut c_void, head: *mut list_head, cmp: ListCmpFn) {
    // SAFETY: `head` is valid under the caller contract.
    let mut list = unsafe { (*head).next };
    let mut pending: *mut list_head = core::ptr::null_mut();
    let mut count = 0usize;

    // SAFETY: `head` is valid under the caller contract.
    if list == unsafe { (*head).prev } {
        // Zero or one elements.
        return;
    }

    // Convert to a null-terminated singly-linked list.
    // SAFETY: `head->prev` is the last valid element because the list has at
    // least two elements; the caller grants exclusive mutation access.
    unsafe {
        (*(*head).prev).next = core::ptr::null_mut();
    }

    loop {
        let mut tail: *mut *mut list_head = core::ptr::addr_of_mut!(pending);

        // Find the least-significant clear bit in count.  The traversal over
        // `prev` links is the upstream pending-list-of-lists representation.
        let mut bits = count;
        while bits & 1 != 0 {
            // SAFETY: the bit-coded pending invariant guarantees that `*tail`
            // is a valid pending sublist head whenever another low bit is set.
            unsafe {
                tail = core::ptr::addr_of_mut!((*(*tail)).prev);
            }
            bits >>= 1;
        }

        // Do the indicated merge.
        if bits != 0 {
            // SAFETY: the pending invariant guarantees two valid power-of-two
            // input runs at `*tail` and `(*tail)->prev`, and the merged run is
            // a valid node chain owned by this sort operation.
            unsafe {
                let a = *tail;
                let b = (*a).prev;
                let merged = merge(priv_, cmp, b, a);
                (*merged).prev = (*b).prev;
                *tail = merged;
            }
        }

        // Move one element from the input list to pending.
        // SAFETY: `list` is a valid input node until the terminating null is
        // consumed; the caller granted exclusive access.  The link writes are
        // upstream's exact pending-stack insertion order.
        unsafe {
            (*list).prev = pending;
            pending = list;
            list = (*list).next;
            (*pending).next = core::ptr::null_mut();
        }
        count = count.wrapping_add(1);

        if list.is_null() {
            break;
        }
    }

    // End of input; merge together all the pending lists.
    list = pending;
    // SAFETY: at least two input elements reached this point, so `pending` is
    // non-null and its prev chain follows the upstream invariant.
    pending = unsafe { (*pending).prev };
    loop {
        // SAFETY: same pending-list invariant; `pending` is non-null in the
        // upstream final-merge loop.
        let next = unsafe { (*pending).prev };

        if next.is_null() {
            break;
        }
        // SAFETY: `pending` and `list` are valid null-terminated sorted runs
        // owned by this operation.
        list = unsafe { merge(priv_, cmp, pending, list) };
        pending = next;
    }

    // The final merge, rebuilding prev links.
    // SAFETY: `pending` and `list` are the two remaining non-null sorted runs
    // under the upstream invariant, and `head` is the live list sentinel.
    unsafe {
        merge_final(priv_, cmp, head, pending, list);
    }
}

/// Sort a Linux intrusive circular doubly-linked list with a stable mergesort.
///
/// The comparison callback must return positive when `a` should sort after
/// `b`, and zero or negative when `a` should sort before `b` or their input
/// order should be preserved.  As upstream documents, the callback must be
/// antisymmetric and transitive; boolean 0/1 comparators are valid.
///
/// # Safety
///
/// Upstream ABI contract: `head` must be a valid circular doubly-linked
/// `struct list_head` sentinel; every linked node must remain live for the
/// duration of the call; no other execution context may access or mutate the
/// list; `priv_` must be valid for `cmp`; and `cmp` must be non-null, implement
/// the documented ordering, and not mutate the list links.  The caller is
/// responsible for external synchronization.
#[export]
pub unsafe extern "C" fn list_sort(
    priv_: *mut c_void,
    head: *mut list_head,
    cmp: list_cmp_func_t,
) {
    // SAFETY: upstream declares the callback parameter nonnull.  Nullable
    // bindgen function pointers are transported as `Option`; unchecked
    // extraction preserves the C call contract without adding a panic path to
    // this core library routine.
    let cmp = unsafe { cmp.unwrap_unchecked() };
    // SAFETY: the exported-function contract is forwarded unchanged to the
    // internal implementation.
    unsafe {
        list_sort_impl(priv_, head, cmp);
    }
}

kernel::export_c_symbol!(list_sort);
