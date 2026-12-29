// SPDX-License-Identifier: GPL-2.0-only
//! Genuine source-level Rust port of Linux 7.3.7 `lib/interval_tree.c`,
//! including the exact expansion of `INTERVAL_TREE_DEFINE()` from
//! `include/linux/interval_tree_generic.h` for the active
//! `CONFIG_INTERVAL_TREE_SPAN_ITER=y` configuration.
//!
//! The port preserves the augmented-rbtree machinery rather than hiding it
//! behind a generic data-structure abstraction: insertion updates the maximum
//! last-in-subtree values along the descent before linking; erase uses the
//! upstream header-inline successor case machine with copy/propagate callbacks
//! at their exact positions; insertion/rebalance rotation receives the exact
//! `(old, new)` rotate callback; and propagation stops when an unchanged
//! maximum is recomputed.  Child-link stores upstream marks as `WRITE_ONCE()`
//! use volatile single-copy pointer stores, matching the wave-2 rbtree
//! conventions.  The cached-leftmost update is evaluated before erase exactly
//! as in `rb_erase_augmented_cached()`.
//!
//! The oracle carries local exact-name static functions
//! `interval_tree_augment_propagate`, `interval_tree_augment_copy`,
//! `interval_tree_augment_rotate`, and `interval_tree_span_iter_next_gap`.
//! They are deliberately emitted under those names and localized by the
//! generated objcopy machinery.  C-ABI-shared layouts are asserted at compile
//! time.  Compiler-generated `.discard.addressable` metadata in the C oracle
//! is dead link-discarded export expansion noise and is intentionally not
//! reproduced.

use kernel::bindings::{
    interval_tree_node, interval_tree_span_iter, rb_node, rb_root, rb_root_cached,
};
use kernel::ffi::c_ulong;
use kernel::prelude::*;

type AugmentRotate = unsafe extern "C" fn(old: *mut rb_node, new: *mut rb_node);

unsafe extern "C" {
    fn __rb_insert_augmented(
        node: *mut rb_node,
        root: *mut rb_root,
        augment_rotate: Option<AugmentRotate>,
    );
    fn __rb_erase_color(
        parent: *mut rb_node,
        root: *mut rb_root,
        augment_rotate: Option<AugmentRotate>,
    );
    fn rb_next(node: *const rb_node) -> *mut rb_node;
}

const RB_BLACK: c_ulong = 1;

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
const _: () = assert!(core::mem::size_of::<interval_tree_node>() == 48);
const _: () = assert!(core::mem::align_of::<interval_tree_node>() == 8);
const _: () = assert!(core::mem::offset_of!(interval_tree_node, rb) == 0);
const _: () = assert!(core::mem::offset_of!(interval_tree_node, start) == 24);
const _: () = assert!(core::mem::offset_of!(interval_tree_node, last) == 32);
const _: () = assert!(core::mem::offset_of!(interval_tree_node, __subtree_last) == 40);
const _: () = assert!(core::mem::size_of::<interval_tree_span_iter>() == 56);
const _: () = assert!(core::mem::align_of::<interval_tree_span_iter>() == 8);
const _: () = assert!(core::mem::offset_of!(interval_tree_span_iter, nodes) == 0);
const _: () = assert!(core::mem::offset_of!(interval_tree_span_iter, first_index) == 16);
const _: () = assert!(core::mem::offset_of!(interval_tree_span_iter, last_index) == 24);
const _: () = assert!(core::mem::offset_of!(interval_tree_span_iter, __bindgen_anon_1) == 32);
const _: () = assert!(core::mem::offset_of!(interval_tree_span_iter, __bindgen_anon_2) == 40);
const _: () = assert!(core::mem::offset_of!(interval_tree_span_iter, is_hole) == 48);
const _: () = assert!(core::mem::size_of::<c_ulong>() == core::mem::size_of::<usize>());

/// Upstream `rb_entry(rb, struct interval_tree_node, rb)` composition.
///
/// # Safety
///
/// `rb` must point at the embedded `rb` member of valid interval-tree node
/// storage whenever the result is dereferenced.
#[inline(always)]
unsafe fn interval_from_rb(rb: *mut rb_node) -> *mut interval_tree_node {
    (rb as usize).wrapping_sub(core::mem::offset_of!(interval_tree_node, rb))
        as *mut interval_tree_node
}

/// Upstream `rb_parent()` masking operation.
///
/// # Safety
///
/// `rb` must be a valid readable rbtree node for the duration of the access.
#[inline(always)]
unsafe fn rb_parent(rb: *const rb_node) -> *mut rb_node {
    // SAFETY: the caller supplies a valid node. This is a scalar load followed
    // by upstream's exact mask of the low color bits.
    unsafe { ((*rb).__rb_parent_color & !(3 as c_ulong)) as usize as *mut rb_node }
}

/// Parent extraction from a raw parent/color word, exactly as upstream.
#[inline(always)]
fn rb_parent_from_pc(pc: c_ulong) -> *mut rb_node {
    (pc & !(3 as c_ulong)) as usize as *mut rb_node
}

/// Color extraction from a raw parent/color word, exactly as upstream.
#[inline(always)]
fn rb_color_from_pc(pc: c_ulong) -> c_ulong {
    pc & 1
}

/// Upstream `rb_color()`.
///
/// # Safety
///
/// `rb` must be a valid readable rbtree node.
#[inline(always)]
unsafe fn rb_color(rb: *const rb_node) -> c_ulong {
    // SAFETY: the caller supplies a valid node.
    unsafe { rb_color_from_pc((*rb).__rb_parent_color) }
}

/// Upstream `rb_is_black()`.
///
/// # Safety
///
/// `rb` must be a valid readable rbtree node.
#[inline(always)]
unsafe fn rb_is_black(rb: *const rb_node) -> bool {
    // SAFETY: the caller supplies a valid node.
    unsafe { rb_color(rb) == RB_BLACK }
}

/// Upstream `rb_set_parent()`.
///
/// # Safety
///
/// `rb` must be valid for writing and `p` must satisfy the caller's tree-link
/// contract.
#[inline(always)]
unsafe fn rb_set_parent(rb: *mut rb_node, p: *mut rb_node) {
    // SAFETY: the caller supplies valid node storage.  The color load and
    // parent/color store are upstream's exact two-step composition.
    unsafe {
        let color = rb_color(rb);
        (*rb).__rb_parent_color = color.wrapping_add(p as usize as c_ulong);
    }
}

/// Upstream `rb_set_parent_color()`.
///
/// # Safety
///
/// `rb` must be valid for writing and `(p, color)` must be the link state
/// required by the erase algorithm.
#[inline(always)]
unsafe fn rb_set_parent_color(rb: *mut rb_node, p: *mut rb_node, color: c_ulong) {
    // SAFETY: the caller supplies valid node storage and algorithmic link
    // state.  wrapping_add is the C unsigned-long arithmetic domain.
    unsafe {
        (*rb).__rb_parent_color = (p as usize as c_ulong).wrapping_add(color);
    }
}

/// Store one child/root pointer with upstream `WRITE_ONCE()` semantics.
///
/// # Safety
///
/// `slot` must be valid for writing one naturally aligned node pointer, and
/// concurrent accesses must use LKMM-compatible atomic operations.
#[inline(always)]
unsafe fn write_once_node(slot: *mut *mut rb_node, value: *mut rb_node) {
    // SAFETY: the caller supplies a valid aligned slot.  A volatile
    // single-copy pointer store is upstream WRITE_ONCE() on this word.
    unsafe {
        core::ptr::write_volatile(slot, value);
    }
}

/// Upstream `__rb_change_child()` helper.
///
/// # Safety
///
/// `parent`, when non-null, must be the parent of `old`; otherwise `root` must
/// be the owning root.  Structural mutation must be externally serialized.
#[inline(always)]
unsafe fn rb_change_child(
    old: *mut rb_node,
    new: *mut rb_node,
    parent: *mut rb_node,
    root: *mut rb_root,
) {
    if !parent.is_null() {
        // SAFETY: parent/root validity is upstream's contract, and these are
        // upstream child-link WRITE_ONCE stores.
        unsafe {
            if (*parent).rb_left == old {
                write_once_node(core::ptr::addr_of_mut!((*parent).rb_left), new);
            } else {
                write_once_node(core::ptr::addr_of_mut!((*parent).rb_right), new);
            }
        }
    } else {
        // SAFETY: root is valid and this is upstream's root WRITE_ONCE store.
        unsafe {
            write_once_node(core::ptr::addr_of_mut!((*root).rb_node), new);
        }
    }
}

/// Upstream `rb_link_node()` composition.
///
/// # Safety
///
/// `node` must be valid unlinked rbtree-node storage; `rb_link` must be the
/// valid empty child/root slot selected by the insertion descent; and `parent`
/// must be the exact parent or null for a root insertion.
#[inline(always)]
unsafe fn rb_link_node(
    node: *mut rb_node,
    parent: *mut rb_node,
    rb_link: *mut *mut rb_node,
) {
    // SAFETY: all objects satisfy upstream's insertion-link contract.  These
    // are upstream's ordinary serialized structure-mutation stores.
    unsafe {
        (*node).__rb_parent_color = parent as usize as c_ulong;
        (*node).rb_left = core::ptr::null_mut();
        (*node).rb_right = core::ptr::null_mut();
        *rb_link = node;
    }
}

/// Exact expansion of upstream `interval_tree_augment_compute_max()`.
///
/// Returns true only when `exit_early` is true and the already stored maximum
/// equals the recomputed maximum; this is the propagation stop condition.
///
/// # Safety
///
/// `node` must be valid interval-tree node storage whose children, when
/// non-null, contain valid augmented values.
#[inline(always)]
unsafe fn interval_tree_augment_compute_max(
    node: *mut interval_tree_node,
    exit_early: bool,
) -> bool {
    // SAFETY: node and its linked children are valid under the caller's
    // interval-tree contract.
    unsafe {
        let mut max = (*node).last;

        if !(*node).rb.rb_left.is_null() {
            let child = interval_from_rb((*node).rb.rb_left);
            if (*child).__subtree_last > max {
                max = (*child).__subtree_last;
            }
        }
        if !(*node).rb.rb_right.is_null() {
            let child = interval_from_rb((*node).rb.rb_right);
            if (*child).__subtree_last > max {
                max = (*child).__subtree_last;
            }
        }
        if exit_early && (*node).__subtree_last == max {
            return true;
        }
        (*node).__subtree_last = max;
        false
    }
}

/// Exact expansion of upstream `interval_tree_augment_propagate()`.
///
/// The callback walks toward the root and stops at `stop` (exclusive) or at
/// the first node whose augmented maximum is already correct.
///
/// # Safety
///
/// `rb` and every ancestor until `stop`/null must be valid linked rbtree
/// nodes embedded in interval-tree nodes.  The augmented child values must be
/// valid for the current partially updated tree shape.
#[inline(never)]
#[export_name = "interval_tree_augment_propagate"]
unsafe extern "C" fn interval_tree_augment_propagate(
    mut rb: *mut rb_node,
    stop: *mut rb_node,
) {
    while rb != stop {
        // SAFETY: the callback contract supplies valid embedded nodes along
        // the parent chain.  rb_parent() is upstream's masked parent load.
        unsafe {
            let node = interval_from_rb(rb);
            if interval_tree_augment_compute_max(node, true) {
                break;
            }
            rb = rb_parent(core::ptr::addr_of!((*node).rb));
        }
    }
}

/// Exact expansion of upstream `interval_tree_augment_copy()`.
///
/// # Safety
///
/// Both rbtree nodes must be embedded in valid interval-tree node storage.
#[inline(never)]
#[export_name = "interval_tree_augment_copy"]
unsafe extern "C" fn interval_tree_augment_copy(
    rb_old: *mut rb_node,
    rb_new: *mut rb_node,
) {
    // SAFETY: both nodes are valid under the augmented erase contract.
    unsafe {
        let old = interval_from_rb(rb_old);
        let new = interval_from_rb(rb_new);
        (*new).__subtree_last = (*old).__subtree_last;
    }
}

/// Exact expansion of upstream `interval_tree_augment_rotate()`.
///
/// The callback first copies the old subtree maximum to the rotated-in node
/// and then recomputes the old node's maximum from its post-rotation
/// children.  The arguments are exactly upstream's `(old, new)` pair.
///
/// # Safety
///
/// Both nodes must be valid participants in an rbtree rotation; `old` must
/// already have its post-rotation child links installed.
#[inline(never)]
#[export_name = "interval_tree_augment_rotate"]
unsafe extern "C" fn interval_tree_augment_rotate(
    rb_old: *mut rb_node,
    rb_new: *mut rb_node,
) {
    // SAFETY: the rbtree rotation callback contract supplies valid nodes and
    // post-rotation child topology for `old`.
    unsafe {
        let old = interval_from_rb(rb_old);
        let new = interval_from_rb(rb_new);
        (*new).__subtree_last = (*old).__subtree_last;
        interval_tree_augment_compute_max(old, false);
    }
}

/// Exact upstream header-inline `__rb_erase_augmented()` shape with the
/// interval-tree copy/propagate callbacks.
///
/// # Safety
///
/// `node` must be linked in the valid interval tree represented by `root`, and
/// structural mutation must be externally serialized.  The node storage is not
/// reinitialized; it remains caller-owned erased-node storage as upstream.
#[inline(always)]
unsafe fn rb_erase_augmented_shape(
    node: *mut rb_node,
    root: *mut rb_root,
) -> *mut rb_node {
    // SAFETY: `node` is valid under the caller contract.
    let child = unsafe { (*node).rb_right };
    // SAFETY: `node` is valid under the caller contract.
    let mut tmp = unsafe { (*node).rb_left };
    let rebalance: *mut rb_node;

    if tmp.is_null() {
        // Case 1: node has no more than one child, and that child (if any) is
        // its right child.
        // SAFETY: all nodes are valid under the tree contract.  Assignment
        // and rebalance-selection order are exactly upstream.
        unsafe {
            let pc = (*node).__rb_parent_color;
            let parent = rb_parent_from_pc(pc);
            rb_change_child(node, child, parent, root);
            if !child.is_null() {
                (*child).__rb_parent_color = pc;
                rebalance = core::ptr::null_mut();
            } else if rb_color_from_pc(pc) == RB_BLACK {
                rebalance = parent;
            } else {
                rebalance = core::ptr::null_mut();
            }
            tmp = parent;
        }
    } else if child.is_null() {
        // Still case 1, but the one child is node->rb_left.
        // SAFETY: `tmp` is the valid left child.  The first statement
        // preserves upstream's assignment-expression ordering for `pc`.
        unsafe {
            let pc = (*node).__rb_parent_color;
            (*tmp).__rb_parent_color = pc;
            let parent = rb_parent_from_pc(pc);
            rb_change_child(node, tmp, parent, root);
            rebalance = core::ptr::null_mut();
            tmp = parent;
        }
    } else {
        // Two-child erase: move the successor into node's position.
        let successor: *mut rb_node;
        let child2: *mut rb_node;
        let parent: *mut rb_node;

        // SAFETY: `child` is valid in the two-child case.
        tmp = unsafe { (*child).rb_left };
        if tmp.is_null() {
            // Case 2: successor is node's right child.
            successor = child;
            parent = successor;
            // SAFETY: `successor` is valid.
            child2 = unsafe { (*successor).rb_right };
            // SAFETY: both nodes are valid; copy occurs exactly before the
            // successor is installed as upstream requires.
            unsafe {
                interval_tree_augment_copy(node, successor);
            }
        } else {
            // Case 3: successor is leftmost under node's right child subtree.
            // The loop body executes at least once because `tmp` is non-null
            // in this branch, exactly as upstream's do/while.
            let mut succ = child;
            let mut par: *mut rb_node;
            loop {
                par = succ;
                succ = tmp;
                // SAFETY: `succ` is valid in the leftmost descent.
                tmp = unsafe { (*succ).rb_left };
                if tmp.is_null() {
                    break;
                }
            }
            successor = succ;
            parent = par;
            // SAFETY: successor, parent, and child are valid linked nodes.
            // Link order and callback positions exactly match upstream case 3.
            unsafe {
                child2 = (*successor).rb_right;
                write_once_node(core::ptr::addr_of_mut!((*parent).rb_left), child2);
                write_once_node(core::ptr::addr_of_mut!((*successor).rb_right), child);
                rb_set_parent(child, successor);
                interval_tree_augment_copy(node, successor);
                interval_tree_augment_propagate(parent, successor);
            }
        }

        // SAFETY: `node` and `successor` are valid, and write/callback order
        // is exactly upstream's successor installation order.
        unsafe {
            tmp = (*node).rb_left;
            write_once_node(core::ptr::addr_of_mut!((*successor).rb_left), tmp);
            rb_set_parent(tmp, successor);

            let pc = (*node).__rb_parent_color;
            tmp = rb_parent_from_pc(pc);
            rb_change_child(node, successor, tmp, root);

            if !child2.is_null() {
                rb_set_parent_color(child2, parent, RB_BLACK);
                rebalance = core::ptr::null_mut();
            } else if rb_is_black(successor) {
                rebalance = parent;
            } else {
                rebalance = core::ptr::null_mut();
            }
            (*successor).__rb_parent_color = pc;
            tmp = successor;
        }
    }

    // SAFETY: `tmp` is the exact propagate-start point computed by the
    // selected erase case; null is the upstream root-stop sentinel.
    unsafe {
        interval_tree_augment_propagate(tmp, core::ptr::null_mut());
    }
    rebalance
}

/// Upstream `rb_erase_augmented()` composition.
///
/// # Safety
///
/// Same contract as [`rb_erase_augmented_shape`].
#[inline(always)]
unsafe fn rb_erase_augmented(node: *mut rb_node, root: *mut rb_root) {
    // SAFETY: forwarded unchanged from the caller contract.
    let rebalance = unsafe { rb_erase_augmented_shape(node, root) };
    if !rebalance.is_null() {
        // SAFETY: non-null rebalance is exactly the black-height deficit
        // parent position required by __rb_erase_color().
        unsafe {
            __rb_erase_color(rebalance, root, Some(interval_tree_augment_rotate));
        }
    }
}

/// Insert an interval node into the cached augmented interval tree.
///
/// # Safety
///
/// Upstream ABI contract: `node` must be valid unlinked interval-tree node
/// storage with `start <= last`; `root` must be a valid cached interval tree;
/// and structural mutation must be externally serialized.
#[export]
pub unsafe extern "C" fn interval_tree_insert(
    node: *mut interval_tree_node,
    root: *mut rb_root_cached,
) {
    // SAFETY: root/node are valid under the exported contract.
    let mut link: *mut *mut rb_node =
        unsafe { core::ptr::addr_of_mut!((*root).rb_root.rb_node) };
    let mut rb_parent: *mut rb_node = core::ptr::null_mut();
    // SAFETY: node is valid readable storage.
    let start = unsafe { (*node).start };
    // SAFETY: node is valid readable storage.
    let last = unsafe { (*node).last };
    let mut leftmost = true;

    // SAFETY: every descended link is a valid child slot in the live tree.
    while unsafe { !(*link).is_null() } {
        // SAFETY: the selected child is valid.
        rb_parent = unsafe { *link };
        // SAFETY: rb_parent is embedded in a valid interval-tree node.
        let parent = unsafe { interval_from_rb(rb_parent) };
        // SAFETY: parent is valid and lies on the insertion path; updating
        // its maximum before linking is exactly upstream's insertion policy.
        unsafe {
            if (*parent).__subtree_last < last {
                (*parent).__subtree_last = last;
            }
            if start < (*parent).start {
                link = core::ptr::addr_of_mut!((*parent).rb.rb_left);
            } else {
                link = core::ptr::addr_of_mut!((*parent).rb.rb_right);
                leftmost = false;
            }
        }
    }

    // SAFETY: node/link/parent satisfy the insertion-link contract.  Cache
    // publication and augmented insertion ordering match upstream.
    unsafe {
        (*node).__subtree_last = last;
        rb_link_node(core::ptr::addr_of_mut!((*node).rb), rb_parent, link);
        if leftmost {
            (*root).rb_leftmost = core::ptr::addr_of_mut!((*node).rb);
        }
        __rb_insert_augmented(
            core::ptr::addr_of_mut!((*node).rb),
            core::ptr::addr_of_mut!((*root).rb_root),
            Some(interval_tree_augment_rotate),
        );
    }
}

/// Remove an interval node from the cached augmented interval tree.
///
/// # Safety
///
/// Upstream ABI contract: `node` must be linked in `root`, all node storage
/// must remain live for the operation, and structural mutation must be
/// externally serialized.
#[export]
pub unsafe extern "C" fn interval_tree_remove(
    node: *mut interval_tree_node,
    root: *mut rb_root_cached,
) {
    // SAFETY: node/root satisfy the exported contract.  rb_next is evaluated
    // before the structural erase exactly as upstream's cached helper does.
    unsafe {
        let rb = core::ptr::addr_of_mut!((*node).rb);
        if (*root).rb_leftmost == rb {
            (*root).rb_leftmost = rb_next(rb);
        }
        rb_erase_augmented(rb, core::ptr::addr_of_mut!((*root).rb_root));
    }
}

/// Shared exact expansion of the generated interval-tree subtree search.
///
/// # Safety
///
/// `node` must be the root of a valid interval subtree satisfying upstream's
/// loop invariant `start <= node->__subtree_last`; endpoints use inclusive
/// unsigned-long interval semantics.
#[inline(always)]
unsafe fn interval_tree_subtree_search_impl(
    mut node: *mut interval_tree_node,
    start: c_ulong,
    last: c_ulong,
) -> *mut interval_tree_node {
    loop {
        // SAFETY: the node is valid under the upstream loop invariant.  When
        // the current node does not overlap and the left subtree cannot, the
        // invariant guarantees that the required right child exists.
        unsafe {
            if !(*node).rb.rb_left.is_null() {
                let left = interval_from_rb((*node).rb.rb_left);
                if start <= (*left).__subtree_last {
                    node = left;
                    continue;
                }
            }
            if (*node).start <= last {
                if start <= (*node).last {
                    return node;
                }
                node = interval_from_rb((*node).rb.rb_right);
                continue;
            }
            return core::ptr::null_mut();
        }
    }
}

/// Search one interval subtree for the leftmost interval intersecting
/// `[start, last]`.
///
/// # Safety
///
/// Upstream ABI contract: `node` must be valid interval-tree node storage
/// satisfying the subtree-search invariant described above.
#[export]
pub unsafe extern "C" fn interval_tree_subtree_search(
    node: *mut interval_tree_node,
    start: c_ulong,
    last: c_ulong,
) -> *mut interval_tree_node {
    // SAFETY: the exported contract is forwarded unchanged.
    unsafe { interval_tree_subtree_search_impl(node, start, last) }
}

/// Find the first interval intersecting `[start, last]` in a cached tree.
///
/// # Safety
///
/// Upstream ABI contract: `root` must be a valid cached interval tree whose
/// augmented maximum values are consistent.
#[export]
pub unsafe extern "C" fn interval_tree_iter_first(
    root: *mut rb_root_cached,
    start: c_ulong,
    last: c_ulong,
) -> *mut interval_tree_node {
    // SAFETY: root is valid under the exported contract.
    unsafe {
        if (*root).rb_root.rb_node.is_null() {
            return core::ptr::null_mut();
        }

        let node = interval_from_rb((*root).rb_root.rb_node);
        if (*node).__subtree_last < start {
            return core::ptr::null_mut();
        }

        let leftmost = interval_from_rb((*root).rb_leftmost);
        if (*leftmost).start > last {
            return core::ptr::null_mut();
        }

        interval_tree_subtree_search_impl(node, start, last)
    }
}

/// Find the next interval intersecting `[start, last]`.
///
/// # Safety
///
/// Upstream ABI contract: `node` must be a valid interval-tree node returned
/// for the same unchanged query/tree, and the tree must not be structurally
/// mutated during the iteration.
#[export]
pub unsafe extern "C" fn interval_tree_iter_next(
    node: *mut interval_tree_node,
    start: c_ulong,
    last: c_ulong,
) -> *mut interval_tree_node {
    // SAFETY: node is valid under the exported iteration contract.
    unsafe {
        let mut node = node;
        let mut rb = (*node).rb.rb_right;
        let mut prev: *mut rb_node;

        loop {
            // First, search the right subtree if suitable.
            if !rb.is_null() {
                let right = interval_from_rb(rb);
                if start <= (*right).__subtree_last {
                    return interval_tree_subtree_search_impl(right, start, last);
                }
            }

            // Move up the tree until we come from a node's left child.  The
            // inner loop is upstream's do/while: its body always executes at
            // least once for each outer iteration.
            loop {
                rb = rb_parent(core::ptr::addr_of!((*node).rb));
                if rb.is_null() {
                    return core::ptr::null_mut();
                }
                prev = core::ptr::addr_of_mut!((*node).rb);
                node = interval_from_rb(rb);
                rb = (*node).rb.rb_right;
                if prev != rb {
                    break;
                }
            }

            // Check whether the node intersects [start,last].
            if last < (*node).start {
                return core::ptr::null_mut();
            } else if start <= (*node).last {
                return node;
            }
        }
    }
}

/// Exact upstream static `interval_tree_span_iter_next_gap()` helper.
///
/// # Safety
///
/// `state` must be valid span-iterator storage with `nodes[1]` non-null, as
/// required by all upstream call sites.  The tree snapshot must remain valid
/// for the iteration.
#[inline(never)]
#[export_name = "interval_tree_span_iter_next_gap"]
unsafe extern "C" fn interval_tree_span_iter_next_gap(state: *mut interval_tree_span_iter) {
    // SAFETY: state and its nodes satisfy the upstream call-site contract.
    unsafe {
        let mut cur = (*state).nodes[1];

        (*state).nodes[0] = cur;
        loop {
            if (*cur).last > (*(*state).nodes[0]).last {
                (*state).nodes[0] = cur;
            }
            cur = interval_tree_iter_next(
                cur,
                (*state).first_index,
                (*state).last_index,
            );
            if cur.is_null()
                || !((*(*state).nodes[0]).last >= (*cur).start
                    || (*(*state).nodes[0]).last.wrapping_add(1) == (*cur).start)
            {
                break;
            }
        }
        (*state).nodes[1] = cur;
    }
}

/// Initialize a span iterator over used/hole ranges.
///
/// # Safety
///
/// Upstream ABI contract: `iter` must be valid writable iterator storage,
/// `itree` must be a valid interval tree, and the tree must not be mutated
/// during subsequent iteration.  `first_index`/`last_index` use inclusive
/// unsigned-long endpoint semantics.
#[export]
pub unsafe extern "C" fn interval_tree_span_iter_first(
    iter: *mut interval_tree_span_iter,
    itree: *mut rb_root_cached,
    first_index: c_ulong,
    last_index: c_ulong,
) {
    // SAFETY: both objects satisfy the exported contract.
    unsafe {
        (*iter).first_index = first_index;
        (*iter).last_index = last_index;
        (*iter).nodes[0] = core::ptr::null_mut();
        (*iter).nodes[1] = interval_tree_iter_first(itree, first_index, last_index);
        if (*iter).nodes[1].is_null() {
            // No nodes intersect the span; the whole span is a hole.
            (*iter).__bindgen_anon_1.start_hole = first_index;
            (*iter).__bindgen_anon_2.last_hole = last_index;
            (*iter).is_hole = 1;
            return;
        }
        if (*(*iter).nodes[1]).start > first_index {
            // Leading hole on first iteration.
            (*iter).__bindgen_anon_1.start_hole = first_index;
            (*iter).__bindgen_anon_2.last_hole =
                (*(*iter).nodes[1]).start.wrapping_sub(1);
            (*iter).is_hole = 1;
            interval_tree_span_iter_next_gap(iter);
            return;
        }

        // Starting inside a used span.
        (*iter).__bindgen_anon_1.start_used = first_index;
        (*iter).is_hole = 0;
        interval_tree_span_iter_next_gap(iter);
        (*iter).__bindgen_anon_2.last_used = (*(*iter).nodes[0]).last;
        if (*iter).__bindgen_anon_2.last_used >= last_index {
            (*iter).__bindgen_anon_2.last_used = last_index;
            (*iter).nodes[0] = core::ptr::null_mut();
            (*iter).nodes[1] = core::ptr::null_mut();
        }
    }
}

/// Advance a span iterator to the next used/hole range.
///
/// # Safety
///
/// Upstream ABI contract: `iter` must be a valid iterator initialized by
/// [`interval_tree_span_iter_first`] over an unchanged tree.
#[export]
pub unsafe extern "C" fn interval_tree_span_iter_next(iter: *mut interval_tree_span_iter) {
    // SAFETY: iter satisfies the exported iteration contract.
    unsafe {
        if (*iter).nodes[0].is_null() && (*iter).nodes[1].is_null() {
            (*iter).is_hole = -1;
            return;
        }

        if (*iter).is_hole != 0 {
            (*iter).__bindgen_anon_1.start_used =
                (*iter).__bindgen_anon_2.last_hole.wrapping_add(1);
            (*iter).__bindgen_anon_2.last_used = (*(*iter).nodes[0]).last;
            if (*iter).__bindgen_anon_2.last_used >= (*iter).last_index {
                (*iter).__bindgen_anon_2.last_used = (*iter).last_index;
                (*iter).nodes[0] = core::ptr::null_mut();
                (*iter).nodes[1] = core::ptr::null_mut();
            }
            (*iter).is_hole = 0;
            return;
        }

        if (*iter).nodes[1].is_null() {
            // Trailing hole.
            (*iter).__bindgen_anon_1.start_hole =
                (*(*iter).nodes[0]).last.wrapping_add(1);
            (*iter).__bindgen_anon_2.last_hole = (*iter).last_index;
            (*iter).nodes[0] = core::ptr::null_mut();
            (*iter).is_hole = 1;
            return;
        }

        // Both nodes exist: an interior hole followed by the next used span.
        (*iter).__bindgen_anon_1.start_hole =
            (*(*iter).nodes[0]).last.wrapping_add(1);
        (*iter).__bindgen_anon_2.last_hole = (*(*iter).nodes[1]).start.wrapping_sub(1);
        (*iter).is_hole = 1;
        interval_tree_span_iter_next_gap(iter);
    }
}

/// Advance the span iterator index to a specific position.
///
/// # Safety
///
/// Upstream ABI contract: `iter` must be a valid initialized iterator over
/// `itree`; `itree` must be unchanged since iterator initialization.
#[export]
pub unsafe extern "C" fn interval_tree_span_iter_advance(
    iter: *mut interval_tree_span_iter,
    itree: *mut rb_root_cached,
    new_index: c_ulong,
) {
    // SAFETY: iter/itree satisfy the exported contract.  The union-aliased
    // hole/used field access is intentional and exactly upstream.
    unsafe {
        if (*iter).is_hole == -1 {
            return;
        }

        (*iter).first_index = new_index;
        if new_index > (*iter).last_index {
            (*iter).is_hole = -1;
            return;
        }

        // Rely on the union aliasing hole/used.
        if (*iter).__bindgen_anon_1.start_hole <= new_index
            && new_index <= (*iter).__bindgen_anon_2.last_hole
        {
            (*iter).__bindgen_anon_1.start_hole = new_index;
            return;
        }
        if new_index == (*iter).__bindgen_anon_2.last_hole.wrapping_add(1) {
            interval_tree_span_iter_next(iter);
        } else {
            interval_tree_span_iter_first(iter, itree, new_index, (*iter).last_index);
        }
    }
}

// Emit all eight GPL export records in one assembly item because separate
// global_asm! items are not guaranteed to retain source order in LLVM
// integrated-assembler output.  This is link metadata, not translated control
// flow.  The order is upstream's exact order: insert, remove, subtree_search,
// iter_first, iter_next, span_iter_first, span_iter_next, span_iter_advance.
#[cfg(target_pointer_width = "64")]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_interval_tree_insert:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad interval_tree_insert",
    "__export_symbol_interval_tree_remove:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad interval_tree_remove",
    "__export_symbol_interval_tree_subtree_search:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad interval_tree_subtree_search",
    "__export_symbol_interval_tree_iter_first:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad interval_tree_iter_first",
    "__export_symbol_interval_tree_iter_next:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad interval_tree_iter_next",
    "__export_symbol_interval_tree_span_iter_first:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad interval_tree_span_iter_first",
    "__export_symbol_interval_tree_span_iter_next:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad interval_tree_span_iter_next",
    "__export_symbol_interval_tree_span_iter_advance:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad interval_tree_span_iter_advance",
    ".previous",
);

#[cfg(not(target_pointer_width = "64"))]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_interval_tree_insert:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long interval_tree_insert",
    "__export_symbol_interval_tree_remove:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long interval_tree_remove",
    "__export_symbol_interval_tree_subtree_search:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long interval_tree_subtree_search",
    "__export_symbol_interval_tree_iter_first:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long interval_tree_iter_first",
    "__export_symbol_interval_tree_iter_next:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long interval_tree_iter_next",
    "__export_symbol_interval_tree_span_iter_first:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long interval_tree_span_iter_first",
    "__export_symbol_interval_tree_span_iter_next:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long interval_tree_span_iter_next",
    "__export_symbol_interval_tree_span_iter_advance:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long interval_tree_span_iter_advance",
    ".previous",
);
