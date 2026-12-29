// SPDX-License-Identifier: GPL-2.0-or-later
//! Genuine source-level Rust port of Linux 7.3.7 `lib/plist.c`.
//!
//! This is the descending-priority list implementation's out-of-line portion,
//! including the exact header-inline list operations in the active
//! `CONFIG_LIST_HARDENED=y` + `CONFIG_DEBUG_LIST=y` composition.  Every list
//! insertion/deletion first calls the corresponding out-of-line corruption
//! validator; insertion stores follow upstream `__list_add()` order, deletion
//! follows upstream `__list_del()` order, and the final publication/store
//! marked `WRITE_ONCE()` is a volatile single-copy pointer store.  A failed
//! validation suppresses the structural list mutation exactly as upstream,
//! while `list_del_init()` still reinitializes the entry because upstream
//! performs that initialization after `__list_del_entry()` unconditionally.
//!
//! `CONFIG_DEBUG_PLIST` is unset, so the plist consistency-check helper layer
//! is compiled out.  `CONFIG_BUG` is unset: the discarded `WARN_ON` insertion
//! preconditions have no diagnostic/control-flow effect for valid callers,
//! while the two `BUG_ON()` requeue preconditions use the exact conditional
//! bare-`ud2` composition established for this target in `lib/string.c.rs`.
//! The priority search itself is transcribed rather than replaced by a Rust
//! ordered collection: equal priorities use upstream's reverse-iterator/FIFO
//! placement, representative `prio_list` splice behavior, and exact wraparound
//! handling.  The oracle carries one local exact-name helper, `list_add_tail`,
//! because LLVM chose that inline boundary in the C build; it is deliberately
//! emitted under the same name and localized by the generated objcopy
//! machinery.  C-ABI-shared layouts are asserted at compile time.

use kernel::bindings::{list_head, plist_head, plist_node};
use kernel::prelude::*;

unsafe extern "C" {
    fn __list_add_valid_or_report(
        new: *mut list_head,
        prev: *mut list_head,
        next: *mut list_head,
    ) -> bool;
    fn __list_del_entry_valid_or_report(entry: *mut list_head) -> bool;
}

const _: () = assert!(core::mem::size_of::<list_head>() == 16);
const _: () = assert!(core::mem::align_of::<list_head>() == 8);
const _: () = assert!(core::mem::offset_of!(list_head, next) == 0);
const _: () = assert!(core::mem::offset_of!(list_head, prev) == 8);
const _: () = assert!(core::mem::size_of::<plist_head>() == 16);
const _: () = assert!(core::mem::align_of::<plist_head>() == 8);
const _: () = assert!(core::mem::offset_of!(plist_head, node_list) == 0);
const _: () = assert!(core::mem::size_of::<plist_node>() == 40);
const _: () = assert!(core::mem::align_of::<plist_node>() == 8);
const _: () = assert!(core::mem::offset_of!(plist_node, prio) == 0);
const _: () = assert!(core::mem::offset_of!(plist_node, prio_list) == 8);
const _: () = assert!(core::mem::offset_of!(plist_node, node_list) == 24);

/// Upstream `container_of()` composition for `struct plist_node.prio_list`.
///
/// # Safety
///
/// `link` must point at the embedded `prio_list` member of valid plist-node
/// storage whenever the result is dereferenced.
#[inline(always)]
unsafe fn plist_from_prio_list(link: *mut list_head) -> *mut plist_node {
    (link as usize).wrapping_sub(core::mem::offset_of!(plist_node, prio_list))
        as *mut plist_node
}

/// Upstream `container_of()` composition for `struct plist_node.node_list`.
///
/// # Safety
///
/// `link` must point at the embedded `node_list` member of valid plist-node
/// storage whenever the result is dereferenced.  As in upstream list iteration
/// macros, the arithmetic may transiently form the container address of the
/// list head for termination comparison before any dereference.
#[inline(always)]
unsafe fn plist_from_node_list(link: *mut list_head) -> *mut plist_node {
    (link as usize).wrapping_sub(core::mem::offset_of!(plist_node, node_list))
        as *mut plist_node
}

/// Upstream `list_empty()`.
///
/// # Safety
///
/// `head` must be valid readable list-head storage.
#[inline(always)]
unsafe fn list_empty(head: *const list_head) -> bool {
    // SAFETY: caller supplies valid list-head storage.
    unsafe { (*head).next == head as *mut list_head }
}

/// Upstream `plist_head_empty()`.
///
/// # Safety
///
/// `head` must be valid readable plist-head storage.
#[inline(always)]
unsafe fn plist_head_empty(head: *const plist_head) -> bool {
    // SAFETY: caller supplies valid plist storage.
    unsafe { list_empty(core::ptr::addr_of!((*head).node_list)) }
}

/// Upstream `plist_node_empty()`.
///
/// # Safety
///
/// `node` must be valid readable plist-node storage.
#[inline(always)]
unsafe fn plist_node_empty(node: *const plist_node) -> bool {
    // SAFETY: caller supplies valid plist-node storage.
    unsafe { list_empty(core::ptr::addr_of!((*node).node_list)) }
}

/// Upstream `plist_first()`: the first serialized node.
///
/// # Safety
///
/// `head` must be valid and non-empty under the upstream caller contract.
#[inline(always)]
unsafe fn plist_first(head: *const plist_head) -> *mut plist_node {
    // SAFETY: head is valid and non-empty under the caller contract.
    unsafe { plist_from_node_list((*head).node_list.next) }
}

/// Upstream `plist_last()`: the last serialized node.
///
/// # Safety
///
/// `head` must be valid and non-empty under the upstream caller contract.
#[inline(always)]
unsafe fn plist_last(head: *const plist_head) -> *mut plist_node {
    // SAFETY: head is valid and non-empty under the caller contract.
    unsafe { plist_from_node_list((*head).node_list.prev) }
}

/// Upstream `plist_next()`.
///
/// # Safety
///
/// `node` must be valid serialized plist-node storage.  If the next link is
/// the plist head, the result is the upstream container-of-the-head sentinel
/// address and must only be used for head-member comparison, not dereference.
#[inline(always)]
unsafe fn plist_next(node: *mut plist_node) -> *mut plist_node {
    // SAFETY: node is valid under the caller contract.
    unsafe { plist_from_node_list((*node).node_list.next) }
}

/// Store one list pointer with upstream `WRITE_ONCE()` semantics.
///
/// # Safety
///
/// `slot` must be valid for writing one naturally aligned list pointer and
/// concurrent accesses must use LKMM-compatible atomic operations.
#[inline(always)]
unsafe fn write_once_list(slot: *mut *mut list_head, value: *mut list_head) {
    // SAFETY: caller supplies a valid aligned slot.  A volatile single-copy
    // pointer store is upstream WRITE_ONCE() on this word.
    unsafe {
        core::ptr::write_volatile(slot, value);
    }
}

/// Upstream `INIT_LIST_HEAD()`: both self-links use WRITE_ONCE stores.
///
/// # Safety
///
/// `list` must be valid writable list-head storage.
#[inline(always)]
unsafe fn init_list_head(list: *mut list_head) {
    // SAFETY: caller supplies valid list storage.
    unsafe {
        write_once_list(core::ptr::addr_of_mut!((*list).next), list);
        write_once_list(core::ptr::addr_of_mut!((*list).prev), list);
    }
}

/// Exact upstream `__list_add()` expansion in the active DEBUG_LIST config.
///
/// # Safety
///
/// Upstream list contract: `prev` and `next` must be consecutive live entries,
/// and `new` must be valid unlinked storage.  If validation reports corruption
/// the mutation is skipped, exactly as upstream.
#[inline(always)]
unsafe fn list_add_entry(new: *mut list_head, prev: *mut list_head, next: *mut list_head) {
    // SAFETY: the validity helper receives exactly upstream's three arguments
    // before any structural mutation.
    if !unsafe { __list_add_valid_or_report(new, prev, next) } {
        return;
    }

    // SAFETY: validation accepted the upstream consecutive-entry contract.
    // Store order is exact: next->prev, new->next, new->prev, then the
    // WRITE_ONCE publication of prev->next.
    unsafe {
        (*next).prev = new;
        (*new).next = next;
        (*new).prev = prev;
        write_once_list(core::ptr::addr_of_mut!((*prev).next), new);
    }
}

/// Exact upstream `list_add_tail()` helper.  The oracle emits this as one
/// local function rather than inlining every use; keep the same exact-name
/// object-local helper boundary.
///
/// # Safety
///
/// Upstream list contract: `new` is valid unlinked storage and `head` is the
/// list/position head before which it is inserted.
#[inline(never)]
#[export_name = "list_add_tail"]
unsafe extern "C" fn list_add_tail_exact(new: *mut list_head, head: *mut list_head) {
    // SAFETY: head is valid under the caller contract.  The prev load occurs
    // before validation, exactly as upstream list_add_tail's argument
    // composition for __list_add().
    let prev = unsafe { (*head).prev };
    // SAFETY: forwarded unchanged from the caller contract.
    unsafe {
        list_add_entry(new, prev, head);
    }
}

/// Upstream `list_add()` expansion.
///
/// # Safety
///
/// Upstream list contract: `new` is valid unlinked storage and `head` is a
/// live list entry after which it is inserted.
#[inline(always)]
unsafe fn list_add(new: *mut list_head, head: *mut list_head) {
    // SAFETY: head is valid under the caller contract.
    let next = unsafe { (*head).next };
    // SAFETY: forwarded unchanged from the caller contract.
    unsafe {
        list_add_entry(new, head, next);
    }
}

/// Exact upstream `list_del_init()` expansion.
///
/// # Safety
///
/// Upstream list contract: `entry` is valid list storage.  Even when the
/// corruption validator suppresses unlinking, upstream still reinitializes
/// `entry` after `__list_del_entry()` returns.
#[inline(always)]
unsafe fn list_del_init(entry: *mut list_head) {
    // SAFETY: validator is invoked before structural mutation exactly as
    // upstream __list_del_entry().
    if unsafe { __list_del_entry_valid_or_report(entry) } {
        // SAFETY: validation accepted the linked-entry contract.  Store order
        // is exact: next->prev then WRITE_ONCE(prev->next).
        unsafe {
            let prev = (*entry).prev;
            let next = (*entry).next;
            (*next).prev = prev;
            write_once_list(core::ptr::addr_of_mut!((*prev).next), next);
        }
    }
    // SAFETY: entry remains valid storage even if validation rejected the
    // unlink; upstream performs this initialization unconditionally.
    unsafe {
        init_list_head(entry);
    }
}

/// Add a node to a priority-sorted plist.
///
/// # Safety
///
/// Upstream ABI contract: `head` must be a valid plist head, `node` must be
/// valid storage not already present on either plist list, and all access to
/// the head must be externally serialized.  Priority uses signed-int ordering;
/// nodes with equal priority retain upstream FIFO placement.
#[export]
pub unsafe extern "C" fn plist_add(node: *mut plist_node, head: *mut plist_head) {
    // SAFETY: node/head are valid under the exported contract.
    unsafe {
        let mut node_next: *mut list_head = core::ptr::addr_of_mut!((*head).node_list);

        if plist_head_empty(head) {
            // Upstream `goto ins_node`: an empty head inserts only into the
            // serialized node list; there is no priority representative yet
            // because this node's prio_list is the empty self-link.
            list_add_tail_exact(
                core::ptr::addr_of_mut!((*node).node_list),
                node_next,
            );
            return;
        }

        let first = plist_first(head);
        let mut iter = first;
        let last = plist_from_prio_list((*first).prio_list.prev);
        let mut reverse_iter = last;
        let mut prev: *mut plist_node = core::ptr::null_mut();

        // Upstream's bidirectional priority-representative search.  This is a
        // do/while: the first iteration always executes in a non-empty plist,
        // and the iter != first test happens only after both cursor advances.
        loop {
            if (*node).prio < (*iter).prio {
                node_next = core::ptr::addr_of_mut!((*iter).node_list);
                break;
            } else if (*node).prio >= (*reverse_iter).prio {
                prev = reverse_iter;
                iter = plist_from_prio_list((*reverse_iter).prio_list.next);
                if reverse_iter != last {
                    node_next = core::ptr::addr_of_mut!((*iter).node_list);
                }
                break;
            }

            prev = iter;
            iter = plist_from_prio_list((*iter).prio_list.next);
            reverse_iter = plist_from_prio_list((*reverse_iter).prio_list.prev);
            if iter == first {
                break;
            }
        }

        if prev.is_null() || (*prev).prio != (*node).prio {
            // First representative for this priority.  Inserting tail-before
            // iter's prio_list preserves priority ordering and circular
            // representative topology exactly.
            list_add_tail_exact(
                core::ptr::addr_of_mut!((*node).prio_list),
                core::ptr::addr_of_mut!((*iter).prio_list),
            );
        }

        // ins_node: insert before the first node of the next priority, or at
        // the plist head when this priority belongs at the tail.
        list_add_tail_exact(
            core::ptr::addr_of_mut!((*node).node_list),
            node_next,
        );
    }
}

/// Remove a node from a priority-sorted plist.
///
/// # Safety
///
/// Upstream ABI contract: `node` must currently be queued in `head`, both
/// objects must remain valid for the operation, and access must be externally
/// serialized.
#[export]
pub unsafe extern "C" fn plist_del(node: *mut plist_node, head: *mut plist_head) {
    // SAFETY: node/head satisfy the exported contract.
    unsafe {
        if !list_empty(core::ptr::addr_of!((*node).prio_list)) {
            if (*node).node_list.next != core::ptr::addr_of_mut!((*head).node_list) {
                let next = plist_from_node_list((*node).node_list.next);

                // Replace the removed representative with the next serialized
                // node when that node currently has no priority-list links.
                if list_empty(core::ptr::addr_of!((*next).prio_list)) {
                    list_add(
                        core::ptr::addr_of_mut!((*next).prio_list),
                        core::ptr::addr_of_mut!((*node).prio_list),
                    );
                }
            }
            list_del_init(core::ptr::addr_of_mut!((*node).prio_list));
        }

        list_del_init(core::ptr::addr_of_mut!((*node).node_list));
    }
}

/// Requeue a node after all entries with the same priority.
///
/// # Safety
///
/// Upstream ABI contract: `head` must be non-empty, `node` must currently be
/// queued in `head`, and access must be externally serialized.  Violating the
/// upstream BUG_ON preconditions traps with the same bare `ud2` composition as
/// the configured C object.
#[export]
pub unsafe extern "C" fn plist_requeue(node: *mut plist_node, head: *mut plist_head) {
    // SAFETY: node/head satisfy the exported contract.
    unsafe {
        let mut node_next: *mut list_head = core::ptr::addr_of_mut!((*head).node_list);

        if plist_head_empty(head) {
            // Exact bare-ud2 composition for BUG_ON in this CONFIG_BUG=n
            // target, matching the oracle trap representation.
            core::arch::asm!("ud2", options(noreturn, nostack));
        }
        if plist_node_empty(node) {
            core::arch::asm!("ud2", options(noreturn, nostack));
        }

        if node == plist_last(head) {
            return;
        }

        let mut iter = plist_next(node);
        if (*node).prio != (*iter).prio {
            return;
        }

        plist_del(node, head);

        // After deletion, `iter` is the serialized replacement position.  If
        // it has become a priority-list representative, use upstream's direct
        // representative-ring shortcut, including exact wraparound-to-first
        // handling.  Otherwise scan serialized nodes after `iter` exactly as
        // plist_for_each_continue() does.
        let mut need_scan = true;
        if !list_empty(core::ptr::addr_of!((*iter).prio_list)) {
            let first = plist_first(head);

            if (*iter).prio_list.next == core::ptr::addr_of_mut!((*first).prio_list) {
                // Wrapped to the first representative: insertion is at the
                // plist head because this is the final same-priority group.
                need_scan = false;
            } else {
                iter = plist_from_prio_list((*iter).prio_list.next);
                node_next = core::ptr::addr_of_mut!((*iter).node_list);
                need_scan = false;
            }
        }

        if need_scan {
            loop {
                let link = (*iter).node_list.next;
                iter = plist_from_node_list(link);
                if link == core::ptr::addr_of_mut!((*head).node_list) {
                    break;
                }
                if (*node).prio != (*iter).prio {
                    node_next = core::ptr::addr_of_mut!((*iter).node_list);
                    break;
                }
            }
        }

        // queue: insert before the first following different-priority node,
        // or at the plist head when no such node exists.
        list_add_tail_exact(
            core::ptr::addr_of_mut!((*node).node_list),
            node_next,
        );
    }
}
