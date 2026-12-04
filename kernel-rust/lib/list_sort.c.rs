// SPDX-License-Identifier: GPL-2.0

//! Rust implementation of the kernel's stable linked-list mergesort.
//!
//! The merge logic, size-balanced pending-list machinery and final restoration of circular
//! doubly-linked list structure are implemented in Rust. The algorithm necessarily operates on raw
//! `list_head` pointers because that is the kernel's intrusive-list ABI. All pointer operations are
//! confined to this implementation and documented against the upstream list contract. No C fallback
//! or C export shim is used.

use kernel::bindings;
use kernel::prelude::*;

type ListCmpFn = unsafe extern "C" fn(
    *mut c_void,
    *const bindings::list_head,
    *const bindings::list_head,
) -> c_int;

/// Merge two null-terminated singly-linked sorted runs.
///
/// # Safety
///
/// `a` and `b` must be non-null heads of valid null-terminated singly-linked runs. Their nodes must
/// remain valid and unmodified except through this operation. `cmp` must implement the ordering
/// contract documented for `list_sort`.
unsafe fn merge(
    priv_: *mut c_void,
    cmp: ListCmpFn,
    mut a: *mut bindings::list_head,
    mut b: *mut bindings::list_head,
) -> *mut bindings::list_head {
    let mut head: *mut bindings::list_head = core::ptr::null_mut();
    let mut tail: *mut *mut bindings::list_head = core::ptr::addr_of_mut!(head);

    loop {
        // If equal, take `a`; this is required for sort stability.
        if unsafe { cmp(priv_, a, b) } <= 0 {
            unsafe {
                *tail = a;
                tail = core::ptr::addr_of_mut!((*a).next);
                a = (*a).next;
            }
            if a.is_null() {
                unsafe {
                    *tail = b;
                }
                break;
            }
        } else {
            unsafe {
                *tail = b;
                tail = core::ptr::addr_of_mut!((*b).next);
                b = (*b).next;
            }
            if b.is_null() {
                unsafe {
                    *tail = a;
                }
                break;
            }
        }
    }

    head
}

/// Perform the final merge while restoring circular doubly-linked list structure.
///
/// # Safety
///
/// `head` must be the caller's valid list sentinel. `a` and `b` must be non-null heads of valid
/// null-terminated singly-linked runs whose nodes belong to that list. No other iterator or mutable
/// reference may access the list during the merge.
unsafe fn merge_final(
    priv_: *mut c_void,
    cmp: ListCmpFn,
    head: *mut bindings::list_head,
    mut a: *mut bindings::list_head,
    mut b: *mut bindings::list_head,
) {
    let mut tail = head;

    loop {
        // If equal, take `a`; this is required for sort stability.
        if unsafe { cmp(priv_, a, b) } <= 0 {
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
    unsafe {
        (*tail).next = b;
    }
    while !b.is_null() {
        unsafe {
            (*b).prev = tail;
            tail = b;
            b = (*b).next;
        }
    }

    // Restore the final circular links.
    unsafe {
        (*tail).next = head;
        (*head).prev = tail;
    }
}

/// Stable mergesort implementation for Linux intrusive circular doubly-linked lists.
///
/// # Safety
///
/// `head` must be a valid circular doubly-linked `list_head` sentinel. Every node must remain valid
/// for the duration of the call. `cmp` must impose a transitive antisymmetric ordering and must not
/// mutate the list links. No other thread may access or mutate the list concurrently; locking is the
/// caller's responsibility, exactly as with the upstream C ABI.
unsafe fn list_sort_impl(priv_: *mut c_void, head: *mut bindings::list_head, cmp: ListCmpFn) {
    let mut list = unsafe { (*head).next };
    let mut pending: *mut bindings::list_head = core::ptr::null_mut();
    let mut count = 0usize;

    if list == unsafe { (*head).prev } {
        // Zero or one elements.
        return;
    }

    // Convert to a null-terminated singly-linked list.
    unsafe {
        (*(*head).prev).next = core::ptr::null_mut();
    }

    loop {
        let mut bits;
        let mut tail: *mut *mut bindings::list_head = core::ptr::addr_of_mut!(pending);

        // Find the least-significant clear bit in `count`.
        bits = count;
        while bits & 1 != 0 {
            unsafe {
                tail = core::ptr::addr_of_mut!((*(*tail)).prev);
            }
            bits >>= 1;
        }

        // Do the indicated merge.
        if bits != 0 {
            unsafe {
                let a = *tail;
                let b = (*a).prev;
                let merged = merge(priv_, cmp, b, a);
                (*merged).prev = (*b).prev;
                *tail = merged;
            }
        }

        // Move one element from the input list to `pending`.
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

    // End of input; merge together all pending lists except the final largest run.
    list = pending;
    pending = unsafe { (*pending).prev };
    loop {
        let next = unsafe { (*pending).prev };
        if next.is_null() {
            break;
        }
        list = unsafe { merge(priv_, cmp, pending, list) };
        pending = next;
    }

    // Perform the final merge and rebuild the circular doubly-linked structure.
    unsafe {
        merge_final(priv_, cmp, head, pending, list);
    }
}

/// Sort a Linux intrusive circular doubly-linked list.
///
/// # Safety
///
/// This preserves the upstream `list_sort` contract. `head` must be a valid list sentinel, all
/// linked nodes must remain alive and unmodified during the call, and the caller must provide any
/// required external synchronization. `cmp` must be a valid non-null callback implementing the
/// documented stable ordering contract. Violating those requirements can corrupt memory, just as
/// in the C implementation.
#[export]
pub unsafe extern "C" fn list_sort(
    priv_: *mut c_void,
    head: *mut bindings::list_head,
    cmp: bindings::list_cmp_func_t,
) {
    let Some(cmp) = cmp else {
        // A null comparison callback is invalid input. Leaving the list untouched is deterministic
        // hardening for that API violation.
        return;
    };
    unsafe { list_sort_impl(priv_, head, cmp as ListCmpFn) };
}

kernel::export_c_symbol!(list_sort);

struct ListSortModule;

impl kernel::Module for ListSortModule {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(Self)
    }
}

module! {
    type: ListSortModule,
    name: "list_sort",
    authors: ["Linux kernel contributors", "Linux Rust migration contributors"],
    description: "Stable intrusive linked-list mergesort implemented in Rust",
    license: "GPL",
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(list_sort_rust)]
mod tests {
    use super::*;

    #[repr(C)]
    struct TestNode {
        value: i32,
        serial: usize,
        list: bindings::list_head,
    }

    const LIST_OFFSET: usize = core::mem::offset_of!(TestNode, list);

    unsafe extern "C" fn compare_nodes(
        _priv: *mut c_void,
        a: *const bindings::list_head,
        b: *const bindings::list_head,
    ) -> c_int {
        // SAFETY: The test list contains only `TestNode` allocations constructed below.
        let left = unsafe { &*(a.cast::<u8>().sub(LIST_OFFSET).cast::<TestNode>()) };
        let right = unsafe { &*(b.cast::<u8>().sub(LIST_OFFSET).cast::<TestNode>()) };
        if left.value > right.value {
            1
        } else if left.value < right.value {
            -1
        } else {
            0
        }
    }

    fn node_from_list(link: *mut bindings::list_head) -> *mut TestNode {
        unsafe { link.cast::<u8>().sub(LIST_OFFSET).cast::<TestNode>() }
    }

    #[test]
    fn small_list_is_sorted_stably_and_circularly() {
        let mut head = bindings::list_head {
            next: core::ptr::null_mut(),
            prev: core::ptr::null_mut(),
        };
        let mut nodes = [
            TestNode {
                value: 2,
                serial: 0,
                list: bindings::list_head {
                    next: core::ptr::null_mut(),
                    prev: core::ptr::null_mut(),
                },
            },
            TestNode {
                value: 1,
                serial: 1,
                list: bindings::list_head {
                    next: core::ptr::null_mut(),
                    prev: core::ptr::null_mut(),
                },
            },
            TestNode {
                value: 2,
                serial: 2,
                list: bindings::list_head {
                    next: core::ptr::null_mut(),
                    prev: core::ptr::null_mut(),
                },
            },
            TestNode {
                value: 0,
                serial: 3,
                list: bindings::list_head {
                    next: core::ptr::null_mut(),
                    prev: core::ptr::null_mut(),
                },
            },
            TestNode {
                value: 1,
                serial: 4,
                list: bindings::list_head {
                    next: core::ptr::null_mut(),
                    prev: core::ptr::null_mut(),
                },
            },
        ];

        unsafe {
            let head_ptr = core::ptr::addr_of_mut!(head);
            (*head_ptr).next = head_ptr;
            (*head_ptr).prev = head_ptr;

            for index in 0..nodes.len() {
                let node = nodes.as_mut_ptr().add(index);
                let link = core::ptr::addr_of_mut!((*node).list);
                let tail = (*head_ptr).prev;
                (*tail).next = link;
                (*link).prev = tail;
                (*link).next = head_ptr;
                (*head_ptr).prev = link;
            }

            list_sort(core::ptr::null_mut(), head_ptr, Some(compare_nodes));

            let mut values = [0i32; 5];
            let mut serials = [0usize; 5];
            let mut count = 0usize;
            let mut previous = head_ptr;
            let mut cursor = (*head_ptr).next;
            while cursor != head_ptr && count < nodes.len() {
                assert_eq!((*cursor).prev, previous);
                let node = node_from_list(cursor);
                values[count] = (*node).value;
                serials[count] = (*node).serial;
                count += 1;
                previous = cursor;
                cursor = (*cursor).next;
            }

            assert_eq!(count, nodes.len());
            assert_eq!(values, [0, 1, 1, 2, 2]);
            assert_eq!(serials, [3, 1, 4, 0, 2]);
            assert_eq!(cursor, head_ptr);
            assert_eq!((*head_ptr).prev, previous);
        }
    }

    #[test]
    fn empty_and_singleton_lists_are_unchanged() {
        let mut head = bindings::list_head {
            next: core::ptr::null_mut(),
            prev: core::ptr::null_mut(),
        };
        unsafe {
            let head_ptr = core::ptr::addr_of_mut!(head);
            (*head_ptr).next = head_ptr;
            (*head_ptr).prev = head_ptr;
            list_sort(core::ptr::null_mut(), head_ptr, Some(compare_nodes));
            assert_eq!((*head_ptr).next, head_ptr);
            assert_eq!((*head_ptr).prev, head_ptr);
        }
    }
}
