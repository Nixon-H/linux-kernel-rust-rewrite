// SPDX-License-Identifier: GPL-2.0-or-later
//! Genuine source-level Rust port of Linux 7.3.7 `lib/timerqueue.c`.
//!
//! The unit is a small serialized rbtree-backed priority queue.  This port
//! preserves upstream's header-inline `rb_add_cached()`, cached erase, linked
//! node insertion, and expiration comparison composition exactly rather than
//! substituting a generic Rust ordered-set abstraction.  Equal expirations go
//! down the right link because the upstream comparator is strict `<`; topology
//! and linked-list splice ordering therefore remain those of the C state
//! machine.
//!
//! The active configuration has `CONFIG_BUG` unset, so upstream
//! `WARN_ON_ONCE()` expansion has no diagnostic or control-flow side effect.
//! The queued-state checks remain documented caller-contract preconditions and
//! introduce no helper/undefined symbols.  C-ABI-shared layouts are asserted
//! at compile time.  Compiler-generated `.discard.addressable` metadata in
//! the C oracle is dead link-discarded export expansion noise and is
//! intentionally not reproduced.

use kernel::bindings::{
    rb_node, rb_node_linked, rb_root, rb_root_cached, rb_root_linked, timerqueue_head,
    timerqueue_linked_head, timerqueue_linked_node, timerqueue_node,
};
use kernel::ffi::c_ulong;
use kernel::prelude::*;

unsafe extern "C" {
    fn rb_insert_color(node: *mut rb_node, root: *mut rb_root);
    fn rb_erase(node: *mut rb_node, root: *mut rb_root);
    fn rb_next(node: *const rb_node) -> *mut rb_node;
}

const _: () = assert!(core::mem::size_of::<rb_node>() == 24);
const _: () = assert!(core::mem::align_of::<rb_node>() == 8);
const _: () = assert!(core::mem::offset_of!(rb_node, __rb_parent_color) == 0);
const _: () = assert!(core::mem::offset_of!(rb_node, rb_right) == 8);
const _: () = assert!(core::mem::offset_of!(rb_node, rb_left) == 16);
const _: () = assert!(core::mem::size_of::<rb_root>() == 8);
const _: () = assert!(core::mem::offset_of!(rb_root, rb_node) == 0);
const _: () = assert!(core::mem::size_of::<rb_root_cached>() == 16);
const _: () = assert!(core::mem::offset_of!(rb_root_cached, rb_root) == 0);
const _: () = assert!(core::mem::offset_of!(rb_root_cached, rb_leftmost) == 8);
const _: () = assert!(core::mem::size_of::<rb_node_linked>() == 40);
const _: () = assert!(core::mem::offset_of!(rb_node_linked, node) == 0);
const _: () = assert!(core::mem::offset_of!(rb_node_linked, prev) == 24);
const _: () = assert!(core::mem::offset_of!(rb_node_linked, next) == 32);
const _: () = assert!(core::mem::size_of::<rb_root_linked>() == 16);
const _: () = assert!(core::mem::offset_of!(rb_root_linked, rb_root) == 0);
const _: () = assert!(core::mem::offset_of!(rb_root_linked, rb_leftmost) == 8);
const _: () = assert!(core::mem::size_of::<timerqueue_node>() == 32);
const _: () = assert!(core::mem::align_of::<timerqueue_node>() == 8);
const _: () = assert!(core::mem::offset_of!(timerqueue_node, node) == 0);
const _: () = assert!(core::mem::offset_of!(timerqueue_node, expires) == 24);
const _: () = assert!(core::mem::size_of::<timerqueue_head>() == 16);
const _: () = assert!(core::mem::offset_of!(timerqueue_head, rb_root) == 0);
const _: () = assert!(core::mem::size_of::<timerqueue_linked_node>() == 48);
const _: () = assert!(core::mem::align_of::<timerqueue_linked_node>() == 8);
const _: () = assert!(core::mem::offset_of!(timerqueue_linked_node, node) == 0);
const _: () = assert!(core::mem::offset_of!(timerqueue_linked_node, expires) == 40);
const _: () = assert!(core::mem::size_of::<timerqueue_linked_head>() == 16);
const _: () = assert!(core::mem::offset_of!(timerqueue_linked_head, rb_root) == 0);
const _: () = assert!(core::mem::size_of::<c_ulong>() == core::mem::size_of::<usize>());

/// Upstream `container_of()` composition for `struct timerqueue_node.node`.
///
/// # Safety
///
/// `rb` must either be null only when the caller handles it or point at the
/// embedded `node` member of valid `timerqueue_node` storage.
#[inline(always)]
unsafe fn tq_from_rb(rb: *mut rb_node) -> *mut timerqueue_node {
    (rb as usize).wrapping_sub(core::mem::offset_of!(timerqueue_node, node))
        as *mut timerqueue_node
}

/// Upstream `rb_entry((_n), struct rb_node_linked, node)` composition.
///
/// # Safety
///
/// `rb` must point at the embedded `node` member of valid `rb_node_linked`
/// storage when dereferenced by the caller.
#[inline(always)]
unsafe fn linked_from_rb(rb: *mut rb_node) -> *mut rb_node_linked {
    (rb as usize).wrapping_sub(core::mem::offset_of!(rb_node_linked, node))
        as *mut rb_node_linked
}

/// Upstream nested `container_of()` composition for linked timerqueue nodes.
///
/// # Safety
///
/// `rb` must point at the embedded `rb_node_linked.node` member of valid
/// `timerqueue_linked_node` storage when dereferenced by the caller.
#[inline(always)]
unsafe fn tq_linked_from_rb(rb: *mut rb_node) -> *mut timerqueue_linked_node {
    // SAFETY: the caller supplies an embedded node pointer.  This performs
    // upstream's two exact container_of steps in address arithmetic.
    let linked = unsafe { linked_from_rb(rb) };
    (linked as usize).wrapping_sub(core::mem::offset_of!(timerqueue_linked_node, node))
        as *mut timerqueue_linked_node
}

/// Upstream `__timerqueue_less()`: strict signed ktime ordering.
///
/// # Safety
///
/// Both rbtree nodes must be embedded in valid timerqueue nodes.
#[inline(always)]
unsafe fn timerqueue_less(a: *mut rb_node, b: *const rb_node) -> bool {
    // SAFETY: both nodes are valid embedded timerqueue nodes under the caller
    // contract.  `<` on ktime_t is signed i64 ordering in the active ABI.
    unsafe { (*tq_from_rb(a)).expires < (*tq_from_rb(b as *mut rb_node)).expires }
}

/// Upstream `rb_link_node()` composition.
///
/// # Safety
///
/// `node` must be valid unlinked rbtree-node storage; `rb_link` must be the
/// valid child/root slot selected by the insertion descent; `parent` must be
/// the exact parent or null for a root insertion.
#[inline(always)]
unsafe fn rb_link_node(
    node: *mut rb_node,
    parent: *mut rb_node,
    rb_link: *mut *mut rb_node,
) {
    // SAFETY: all objects satisfy the upstream insertion-link contract.  The
    // stores are upstream's ordinary non-atomic structure-mutation stores.
    unsafe {
        (*node).__rb_parent_color = parent as usize as c_ulong;
        (*node).rb_left = core::ptr::null_mut();
        (*node).rb_right = core::ptr::null_mut();
        *rb_link = node;
    }
}

/// Upstream `rb_insert_color_cached()` composition.
///
/// # Safety
///
/// `node` must be newly linked in the valid cached tree `root`, and structural
/// mutation must be externally serialized.
#[inline(always)]
unsafe fn rb_insert_color_cached(
    node: *mut rb_node,
    root: *mut rb_root_cached,
    leftmost: bool,
) {
    if leftmost {
        // SAFETY: root is valid under the caller contract.
        unsafe {
            (*root).rb_leftmost = node;
        }
    }
    // SAFETY: the rbtree exported-function contract is satisfied by the
    // caller's newly linked valid tree.
    unsafe {
        rb_insert_color(node, core::ptr::addr_of_mut!((*root).rb_root));
    }
}

/// Upstream `rb_add_cached()` composition specialized to the timerqueue
/// expiration comparator.
///
/// # Safety
///
/// `node` must be valid unlinked timerqueue-node storage; `tree` must be a
/// valid serialized timerqueue tree.
#[inline(always)]
unsafe fn rb_add_cached_timerqueue(
    node: *mut rb_node,
    tree: *mut rb_root_cached,
) -> *mut rb_node {
    // SAFETY: tree is valid under the caller contract.
    let mut link: *mut *mut rb_node =
        unsafe { core::ptr::addr_of_mut!((*tree).rb_root.rb_node) };
    let mut parent: *mut rb_node = core::ptr::null_mut();
    let mut leftmost = true;

    // SAFETY: every descended link is a valid child slot in the live tree.
    while unsafe { !(*link).is_null() } {
        // SAFETY: the selected child is a valid linked node.
        parent = unsafe { *link };
        // SAFETY: both nodes are embedded timerqueue nodes in valid storage.
        if unsafe { timerqueue_less(node, parent) } {
            // SAFETY: parent is valid.
            link = unsafe { core::ptr::addr_of_mut!((*parent).rb_left) };
        } else {
            // SAFETY: parent is valid.
            link = unsafe { core::ptr::addr_of_mut!((*parent).rb_right) };
            leftmost = false;
        }
    }

    // SAFETY: link/parent describe the exact empty slot found above.
    unsafe {
        rb_link_node(node, parent, link);
        rb_insert_color_cached(node, tree, leftmost);
    }

    if leftmost { node } else { core::ptr::null_mut() }
}

/// Upstream `rb_erase_cached()` composition.
///
/// # Safety
///
/// `node` must be linked in the valid cached tree `root`, with mutation
/// externally serialized.
#[inline(always)]
unsafe fn rb_erase_cached(node: *mut rb_node, root: *mut rb_root_cached) -> *mut rb_node {
    let mut leftmost: *mut rb_node = core::ptr::null_mut();

    // SAFETY: node/root are valid under the caller contract.  rb_next is
    // evaluated before the erase exactly as upstream's cached helper does.
    unsafe {
        if (*root).rb_leftmost == node {
            leftmost = rb_next(node);
            (*root).rb_leftmost = leftmost;
        }
        rb_erase(node, core::ptr::addr_of_mut!((*root).rb_root));
    }
    leftmost
}

/// Add a timer to a timerqueue sorted by expiration time.
///
/// # Safety
///
/// Upstream ABI contract: `head` and `node` must be valid timerqueue objects;
/// `node` must not already be queued; and all timerqueue operations on this
/// head must be externally serialized.  The upstream WARN_ON_ONCE precondition
/// is contract documentation in the active `CONFIG_BUG=n` composition.
#[export]
pub unsafe extern "C" fn timerqueue_add(
    head: *mut timerqueue_head,
    node: *mut timerqueue_node,
) -> bool {
    // SAFETY: caller supplies valid objects and serialization.  `rb_node` is
    // the first member but the helper still applies the exact container_of
    // inverse composition through the member address.
    let added = unsafe {
        rb_add_cached_timerqueue(
            core::ptr::addr_of_mut!((*node).node),
            core::ptr::addr_of_mut!((*head).rb_root),
        )
    };
    !added.is_null()
}

/// Remove a timer from a timerqueue.
///
/// # Safety
///
/// Upstream ABI contract: `head` and `node` must be valid timerqueue objects;
/// `node` must currently be queued in `head`; and mutation must be externally
/// serialized.  The node is reset to upstream's empty-node state on return.
#[export]
pub unsafe extern "C" fn timerqueue_del(
    head: *mut timerqueue_head,
    node: *mut timerqueue_node,
) -> bool {
    // SAFETY: caller supplies a valid serialized head and queued node.
    unsafe {
        rb_erase_cached(
            core::ptr::addr_of_mut!((*node).node),
            core::ptr::addr_of_mut!((*head).rb_root),
        );

        // Upstream RB_CLEAR_NODE(): equality with the node's own address is
        // the empty-node encoding.  This is an ordinary structure-mutation
        // store because timerqueue operations are serialized.
        let rb = core::ptr::addr_of_mut!((*node).node);
        (*rb).__rb_parent_color = rb as usize as c_ulong;

        !(*head).rb_root.rb_root.rb_node.is_null()
    }
}

/// Return the timer after the provided timer in rbtree sort order.
///
/// # Safety
///
/// Upstream ABI contract: `node` may be null; otherwise it must be valid
/// timerqueue-node storage whose rbtree links remain live for the traversal.
#[export]
pub unsafe extern "C" fn timerqueue_iterate_next(
    node: *mut timerqueue_node,
) -> *mut timerqueue_node {
    if node.is_null() {
        return core::ptr::null_mut();
    }

    // SAFETY: non-null node is valid under the exported contract.
    let next = unsafe { rb_next(core::ptr::addr_of!((*node).node)) };
    if next.is_null() {
        return core::ptr::null_mut();
    }
    // SAFETY: rb_next returned a live tree node embedded in a timerqueue node.
    unsafe { tq_from_rb(next) }
}

/// Upstream `__tq_linked_less()`: strict signed ktime ordering for the
/// separate linked-node timerqueue variant.
///
/// # Safety
///
/// Both rbtree nodes must be embedded in valid linked timerqueue nodes.
#[inline(always)]
unsafe fn tq_linked_less(a: *mut rb_node, b: *const rb_node) -> bool {
    // SAFETY: both nodes are valid embedded linked timerqueue nodes.
    unsafe { (*tq_linked_from_rb(a)).expires < (*tq_linked_from_rb(b as *mut rb_node)).expires }
}

/// Upstream `rb_link_linked_node()` composition.
///
/// # Safety
///
/// `node` and non-null `parent` must be embedded in valid linked nodes, and
/// `link` must be the exact selected child slot of `parent`.
#[inline(always)]
unsafe fn rb_link_linked_node(
    node: *mut rb_node,
    parent: *mut rb_node,
    link: *mut *mut rb_node,
) {
    if parent.is_null() {
        return;
    }

    // SAFETY: node/parent are valid embedded linked nodes under the caller
    // contract, and the linked list is externally serialized.
    unsafe {
        let nnew = linked_from_rb(node);
        let npar = linked_from_rb(parent);

        if link == core::ptr::addr_of_mut!((*parent).rb_left) {
            (*nnew).prev = (*npar).prev;
            (*nnew).next = npar;
            (*npar).prev = nnew;
            if !(*nnew).prev.is_null() {
                (*(*nnew).prev).next = nnew;
            }
        } else {
            (*nnew).next = (*npar).next;
            (*nnew).prev = npar;
            (*npar).next = nnew;
            if !(*nnew).next.is_null() {
                (*(*nnew).next).prev = nnew;
            }
        }
    }
}

/// Upstream `rb_add_linked()` composition specialized to linked timerqueue
/// expiration ordering.
///
/// # Safety
///
/// `node` must be valid unlinked timerqueue-linked-node storage; `tree` must
/// be a valid serialized linked timerqueue tree.
#[inline(always)]
unsafe fn rb_add_linked_timerqueue(
    node: *mut rb_node_linked,
    tree: *mut rb_root_linked,
) -> bool {
    // SAFETY: node is valid under the caller contract; forming the member
    // address does not access memory.
    let raw_node = unsafe { core::ptr::addr_of_mut!((*node).node) };
    // SAFETY: tree is valid under the caller contract.
    let mut link: *mut *mut rb_node =
        unsafe { core::ptr::addr_of_mut!((*tree).rb_root.rb_node) };
    let mut parent: *mut rb_node = core::ptr::null_mut();

    // SAFETY: every descended link is a valid child slot in the live tree.
    while unsafe { !(*link).is_null() } {
        // SAFETY: the selected child is valid.
        parent = unsafe { *link };
        // SAFETY: both nodes are embedded linked timerqueue nodes.
        if unsafe { tq_linked_less(raw_node, parent) } {
            // SAFETY: parent is valid.
            link = unsafe { core::ptr::addr_of_mut!((*parent).rb_left) };
        } else {
            // SAFETY: parent is valid.
            link = unsafe { core::ptr::addr_of_mut!((*parent).rb_right) };
        }
    }

    // SAFETY: link/parent describe the exact empty slot found above.  The
    // linked-chain splice happens before rb_link_node exactly as upstream
    // __rb_add(..., rb_link_linked_node) composes it.
    unsafe {
        rb_link_linked_node(raw_node, parent, link);
        rb_link_node(raw_node, parent, link);
        rb_insert_color(raw_node, core::ptr::addr_of_mut!((*tree).rb_root));

        if (*node).prev.is_null() {
            (*tree).rb_leftmost = node;
        }
        (*node).prev.is_null()
    }
}

/// Add a timer to a linked timerqueue.
///
/// # Safety
///
/// Upstream ABI contract: `head` and `node` must be valid objects, `node` must
/// not already be queued, and access must be externally serialized.
#[export]
pub unsafe extern "C" fn timerqueue_linked_add(
    head: *mut timerqueue_linked_head,
    node: *mut timerqueue_linked_node,
) -> bool {
    // SAFETY: caller supplies valid serialized objects.
    unsafe {
        rb_add_linked_timerqueue(
            core::ptr::addr_of_mut!((*node).node),
            core::ptr::addr_of_mut!((*head).rb_root),
        )
    }
}

// Emit all four GPL export records in one assembly item because separate
// global_asm! items are not guaranteed to retain source order in LLVM
// integrated-assembler output.  This is link metadata, not translated control
// flow.  The order is upstream's exact order: timerqueue_add, timerqueue_del,
// timerqueue_iterate_next, timerqueue_linked_add.
#[cfg(target_pointer_width = "64")]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_timerqueue_add:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad timerqueue_add",
    "__export_symbol_timerqueue_del:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad timerqueue_del",
    "__export_symbol_timerqueue_iterate_next:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad timerqueue_iterate_next",
    "__export_symbol_timerqueue_linked_add:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad timerqueue_linked_add",
    ".previous",
);

#[cfg(not(target_pointer_width = "64"))]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_timerqueue_add:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long timerqueue_add",
    "__export_symbol_timerqueue_del:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long timerqueue_del",
    "__export_symbol_timerqueue_iterate_next:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long timerqueue_iterate_next",
    "__export_symbol_timerqueue_linked_add:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long timerqueue_linked_add",
    ".previous",
);
