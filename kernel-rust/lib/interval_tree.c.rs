// SPDX-License-Identifier: GPL-2.0-only

//! Pure-Rust implementation of Linux's generic interval tree operations.
//!
//! The implementation reproduces the `INTERVAL_TREE_DEFINE()` instantiation
//! used by `lib/interval_tree.c`, including augmented red-black-tree
//! insertion/removal and overlap iteration. Raw-pointer unsafe code is
//! unavoidable because the data structure is intrusive and shared with C
//! callers. No C fallback implementation or export shim is used.

use kernel::bindings;
use kernel::ffi::c_ulong;
use kernel::prelude::*;
use kernel::sync::atomic::{Relaxed, atomic_store};

type RbNode = *mut bindings::rb_node;
type RbRoot = *mut bindings::rb_root;
type RbRootCached = *mut bindings::rb_root_cached;
type ItNode = *mut bindings::interval_tree_node;
#[cfg(CONFIG_INTERVAL_TREE_SPAN_ITER = "y")]
type SpanIter = *mut bindings::interval_tree_span_iter;

const RB_BLACK: usize = 1;

#[inline]
fn rb(node: ItNode) -> RbNode {
    // SAFETY: this only forms a pointer to the embedded member; callers
    // uphold that the intrusive node allocation is valid.
    unsafe { core::ptr::addr_of_mut!((*node).rb) }
}

#[inline]
fn interval_entry(node: RbNode) -> ItNode {
    // SAFETY: rb nodes in this tree are embedded in interval_tree_node.
    unsafe { kernel::container_of!(node, bindings::interval_tree_node, rb) }
}

#[inline]
fn pc(node: RbNode) -> usize {
    // SAFETY: caller upholds the intrusive-tree validity invariant.
    unsafe { (*node).__rb_parent_color as usize }
}

#[inline]
fn rb_parent_pc(value: usize) -> RbNode {
    (value & !3usize) as RbNode
}

#[inline]
fn rb_parent(node: RbNode) -> RbNode {
    rb_parent_pc(pc(node))
}

#[inline]
fn rb_is_black_pc(value: usize) -> bool {
    value & 1 == RB_BLACK
}

#[inline]
fn rb_is_black(node: RbNode) -> bool {
    rb_is_black_pc(pc(node))
}

#[inline]
fn rb_set_parent(node: RbNode, parent: RbNode) {
    // SAFETY: caller upholds tree ownership and synchronization invariants.
    unsafe {
        (*node).__rb_parent_color =
            ((pc(node) & 1) + parent as usize) as c_ulong;
    }
}

#[inline]
fn rb_set_parent_color(node: RbNode, parent: RbNode, color: usize) {
    // SAFETY: caller upholds tree ownership and synchronization invariants.
    unsafe { (*node).__rb_parent_color = (parent as usize + color) as c_ulong };
}

#[inline]
fn write_node_slot(slot: *mut RbNode, value: RbNode) {
    // SAFETY: the caller guarantees a valid link slot. A relaxed kernel atomic store is the
    // LKMM-compatible form of the upstream WRITE_ONCE for an rbtree link slot.
    unsafe { atomic_store(slot, value, Relaxed) };
}

#[inline]
fn rb_link_node_local(node: RbNode, parent: RbNode, rb_link: *mut RbNode) {
    // SAFETY: caller upholds intrusive-tree ownership; this mirrors upstream
    // rb_link_node's plain initialization and link-store operations.
    unsafe {
        (*node).__rb_parent_color = parent as c_ulong;
        (*node).rb_left = core::ptr::null_mut();
        (*node).rb_right = core::ptr::null_mut();
        *rb_link = node;
    }
}

#[inline]
fn rb_change_child(old: RbNode, new: RbNode, parent: RbNode, root: RbRoot) {
    unsafe {
        if !parent.is_null() {
            if (*parent).rb_left == old {
                write_node_slot(core::ptr::addr_of_mut!((*parent).rb_left), new);
            } else {
                write_node_slot(core::ptr::addr_of_mut!((*parent).rb_right), new);
            }
        } else {
            write_node_slot(core::ptr::addr_of_mut!((*root).rb_node), new);
        }
    }
}

/// Recompute `__subtree_last` as the maximum endpoint in this subtree.
///
/// Returns true when `exit` was requested and the value was already correct,
/// exactly like the macro-generated compute callback.
unsafe fn augment_compute_max(node: ItNode, exit: bool) -> bool {
    unsafe {
        let rbnode = rb(node);
        let mut max = (*node).last;
        let left = (*rbnode).rb_left;
        if !left.is_null() {
            let child = interval_entry(left);
            if (*child).__subtree_last > max {
                max = (*child).__subtree_last;
            }
        }
        let right = (*rbnode).rb_right;
        if !right.is_null() {
            let child = interval_entry(right);
            if (*child).__subtree_last > max {
                max = (*child).__subtree_last;
            }
        }
        if exit && (*node).__subtree_last == max {
            return true;
        }
        (*node).__subtree_last = max;
        false
    }
}

unsafe fn augment_propagate(mut rbnode: RbNode, stop: RbNode) {
    unsafe {
        while rbnode != stop {
            let node = interval_entry(rbnode);
            if augment_compute_max(node, true) {
                break;
            }
            rbnode = rb_parent(rbnode);
        }
    }
}

unsafe fn augment_copy(old: RbNode, new: RbNode) {
    unsafe {
        let old_node = interval_entry(old);
        let new_node = interval_entry(new);
        (*new_node).__subtree_last = (*old_node).__subtree_last;
    }
}

unsafe extern "C" fn augment_rotate(old: RbNode, new: RbNode) {
    unsafe {
        augment_copy(old, new);
        augment_compute_max(interval_entry(old), false);
    }
}

/// Insert an interval node into a cached interval tree.
///
/// # Safety
/// `node` and `root` must be valid, and the caller must provide the external
/// synchronization required by the upstream intrusive-tree API.
#[export]
pub unsafe extern "C" fn interval_tree_insert(node: ItNode, root: RbRootCached) {
    unsafe {
        let mut link = core::ptr::addr_of_mut!((*root).rb_root.rb_node);
        let mut rb_parent_node: RbNode = core::ptr::null_mut();
        let start = (*node).start;
        let last = (*node).last;
        let mut leftmost = true;

        while !(*link).is_null() {
            rb_parent_node = *link;
            let parent = interval_entry(rb_parent_node);
            if (*parent).__subtree_last < last {
                (*parent).__subtree_last = last;
            }
            if start < (*parent).start {
                link = core::ptr::addr_of_mut!((*rb_parent_node).rb_left);
            } else {
                link = core::ptr::addr_of_mut!((*rb_parent_node).rb_right);
                leftmost = false;
            }
        }

        (*node).__subtree_last = last;
        rb_link_node_local(rb(node), rb_parent_node, link);
        if leftmost {
            (*root).rb_leftmost = rb(node);
        }
        bindings::__rb_insert_augmented(
            rb(node),
            core::ptr::addr_of_mut!((*root).rb_root),
            Some(augment_rotate),
        );
    }
}
kernel::export_c_symbol_gpl!(interval_tree_insert);

/// Remove a node while maintaining the interval augmentation.
///
/// This is the Rust implementation of the statically inlined upstream
/// `rb_erase_augmented()` specialization for interval trees.
unsafe fn erase_augmented(node: RbNode, root: RbRoot) -> RbNode {
    unsafe {
        let child = (*node).rb_right;
        let mut tmp = (*node).rb_left;
        let parent: RbNode;
        let rebalance: RbNode;
        let pcv: usize;

        if tmp.is_null() {
            // Case 1: at most one child, using the right child if present.
            pcv = pc(node);
            parent = rb_parent_pc(pcv);
            rb_change_child(node, child, parent, root);
            if !child.is_null() {
                (*child).__rb_parent_color = pcv as c_ulong;
                rebalance = core::ptr::null_mut();
            } else {
                rebalance = if rb_is_black_pc(pcv) { parent } else { core::ptr::null_mut() };
            }
            tmp = parent;
        } else if child.is_null() {
            // Case 1 mirrored: only a left child.
            pcv = pc(node);
            (*tmp).__rb_parent_color = pcv as c_ulong;
            parent = rb_parent_pc(pcv);
            rb_change_child(node, tmp, parent, root);
            rebalance = core::ptr::null_mut();
            tmp = parent;
        } else {
            let mut successor = child;
            let child2: RbNode;
            let mut parent2: RbNode;

            tmp = (*child).rb_left;
            if tmp.is_null() {
                // Case 2: successor is node's right child.
                parent2 = successor;
                child2 = (*successor).rb_right;
                augment_copy(node, successor);
            } else {
                // Case 3: successor is leftmost below node's right child.
                loop {
                    parent2 = successor;
                    successor = tmp;
                    tmp = (*tmp).rb_left;
                    if tmp.is_null() {
                        break;
                    }
                }
                child2 = (*successor).rb_right;
                write_node_slot(core::ptr::addr_of_mut!((*parent2).rb_left), child2);
                write_node_slot(core::ptr::addr_of_mut!((*successor).rb_right), child);
                rb_set_parent(child, successor);

                augment_copy(node, successor);
                augment_propagate(parent2, successor);
            }

            tmp = (*node).rb_left;
            write_node_slot(core::ptr::addr_of_mut!((*successor).rb_left), tmp);
            rb_set_parent(tmp, successor);

            pcv = pc(node);
            tmp = rb_parent_pc(pcv);
            rb_change_child(node, successor, tmp, root);

            if !child2.is_null() {
                rb_set_parent_color(child2, parent2, RB_BLACK);
                rebalance = core::ptr::null_mut();
            } else {
                rebalance = if rb_is_black(successor) { parent2 } else { core::ptr::null_mut() };
            }
            (*successor).__rb_parent_color = pcv as c_ulong;
            tmp = successor;
        }

        augment_propagate(tmp, core::ptr::null_mut());
        rebalance
    }
}

/// # Safety
/// `node` must currently be linked in `root` under the upstream API contract.
#[export]
pub unsafe extern "C" fn interval_tree_remove(node: ItNode, root: RbRootCached) {
    unsafe {
        let rbnode = rb(node);
        if (*root).rb_leftmost == rbnode {
            (*root).rb_leftmost = bindings::rb_next(rbnode);
        }
        let rebalance = erase_augmented(rbnode, core::ptr::addr_of_mut!((*root).rb_root));
        if !rebalance.is_null() {
            bindings::__rb_erase_color(
                rebalance,
                core::ptr::addr_of_mut!((*root).rb_root),
                Some(augment_rotate),
            );
        }
    }
}
kernel::export_c_symbol_gpl!(interval_tree_remove);

/// Search a subtree whose augmented maximum is known to cover `start`.
unsafe fn subtree_search(mut node: ItNode, start: c_ulong, last: c_ulong) -> ItNode {
    unsafe {
        loop {
            let rbnode = rb(node);
            let left = (*rbnode).rb_left;
            if !left.is_null() {
                let left_node = interval_entry(left);
                if start <= (*left_node).__subtree_last {
                    node = left_node;
                    continue;
                }
            }
            if (*node).start <= last {
                if start <= (*node).last {
                    return node;
                }
                node = interval_entry((*rbnode).rb_right);
                continue;
            }
            return core::ptr::null_mut();
        }
    }
}

/// # Safety
/// `node` must be a valid interval tree node when non-null, matching upstream.
#[export]
pub unsafe extern "C" fn interval_tree_subtree_search(
    node: ItNode,
    start: c_ulong,
    last: c_ulong,
) -> ItNode {
    unsafe { subtree_search(node, start, last) }
}
kernel::export_c_symbol_gpl!(interval_tree_subtree_search);

/// # Safety
/// `root` must be a valid interval tree root.
#[export]
pub unsafe extern "C" fn interval_tree_iter_first(
    root: RbRootCached,
    start: c_ulong,
    last: c_ulong,
) -> ItNode {
    unsafe {
        let rbnode = (*root).rb_root.rb_node;
        if rbnode.is_null() {
            return core::ptr::null_mut();
        }
        let node = interval_entry(rbnode);
        if (*node).__subtree_last < start {
            return core::ptr::null_mut();
        }
        let leftmost = interval_entry((*root).rb_leftmost);
        if (*leftmost).start > last {
            return core::ptr::null_mut();
        }
        subtree_search(node, start, last)
    }
}
kernel::export_c_symbol_gpl!(interval_tree_iter_first);

/// # Safety
/// `node` must be a node in the tree being iterated.
#[export]
pub unsafe extern "C" fn interval_tree_iter_next(
    mut node: ItNode,
    start: c_ulong,
    last: c_ulong,
) -> ItNode {
    unsafe {
        let mut rbnode = (*rb(node)).rb_right;
        loop {
            if !rbnode.is_null() {
                let right = interval_entry(rbnode);
                if start <= (*right).__subtree_last {
                    return subtree_search(right, start, last);
                }
            }

            loop {
                rbnode = rb_parent(rb(node));
                if rbnode.is_null() {
                    return core::ptr::null_mut();
                }
                let prev = rb(node);
                node = interval_entry(rbnode);
                rbnode = (*rbnode).rb_right;
                if prev != rbnode {
                    break;
                }
            }

            if last < (*node).start {
                return core::ptr::null_mut();
            }
            if start <= (*node).last {
                return node;
            }
        }
    }
}
kernel::export_c_symbol_gpl!(interval_tree_iter_next);

#[cfg(CONFIG_INTERVAL_TREE_SPAN_ITER = "y")]
unsafe fn span_iter_next_gap(state: SpanIter) {
    unsafe {
        let mut cur = (*state).nodes[1];
        (*state).nodes[0] = cur;
        loop {
            if !cur.is_null() && (*cur).last > (*(*state).nodes[0]).last {
                (*state).nodes[0] = cur;
            }
            cur = interval_tree_iter_next(cur, (*state).first_index, (*state).last_index);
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

/// # Safety
/// `iter` and `itree` must be valid; config-conditional upstream API.
#[cfg(CONFIG_INTERVAL_TREE_SPAN_ITER = "y")]
#[export]
pub unsafe extern "C" fn interval_tree_span_iter_first(
    iter: SpanIter,
    itree: RbRootCached,
    first_index: c_ulong,
    last_index: c_ulong,
) {
    unsafe {
        (*iter).first_index = first_index;
        (*iter).last_index = last_index;
        (*iter).nodes[0] = core::ptr::null_mut();
        (*iter).nodes[1] = interval_tree_iter_first(itree, first_index, last_index);
        if (*iter).nodes[1].is_null() {
            (*iter).__bindgen_anon_1.start_hole = first_index;
            (*iter).__bindgen_anon_2.last_hole = last_index;
            (*iter).is_hole = 1;
            return;
        }
        if (*(*iter).nodes[1]).start > first_index {
            (*iter).__bindgen_anon_1.start_hole = first_index;
            (*iter).__bindgen_anon_2.last_hole = (*(*iter).nodes[1]).start.wrapping_sub(1);
            (*iter).is_hole = 1;
            span_iter_next_gap(iter);
            return;
        }

        (*iter).__bindgen_anon_1.start_used = first_index;
        (*iter).is_hole = 0;
        span_iter_next_gap(iter);
        (*iter).__bindgen_anon_2.last_used = (*(*iter).nodes[0]).last;
        if (*iter).__bindgen_anon_2.last_used >= last_index {
            (*iter).__bindgen_anon_2.last_used = last_index;
            (*iter).nodes[0] = core::ptr::null_mut();
            (*iter).nodes[1] = core::ptr::null_mut();
        }
    }
}
#[cfg(CONFIG_INTERVAL_TREE_SPAN_ITER = "y")]
kernel::export_c_symbol_gpl!(interval_tree_span_iter_first);

/// # Safety
/// `iter` must be an active span iterator.
#[cfg(CONFIG_INTERVAL_TREE_SPAN_ITER = "y")]
#[export]
pub unsafe extern "C" fn interval_tree_span_iter_next(iter: SpanIter) {
    unsafe {
        if (*iter).nodes[0].is_null() && (*iter).nodes[1].is_null() {
            (*iter).is_hole = -1;
            return;
        }

        if (*iter).is_hole != 0 {
            (*iter).__bindgen_anon_1.start_used = (*iter).__bindgen_anon_2.last_hole.wrapping_add(1);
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
            (*iter).__bindgen_anon_1.start_hole = (*(*iter).nodes[0]).last.wrapping_add(1);
            (*iter).__bindgen_anon_2.last_hole = (*iter).last_index;
            (*iter).nodes[0] = core::ptr::null_mut();
            (*iter).is_hole = 1;
            return;
        }

        (*iter).__bindgen_anon_1.start_hole = (*(*iter).nodes[0]).last.wrapping_add(1);
        (*iter).__bindgen_anon_2.last_hole = (*(*iter).nodes[1]).start.wrapping_sub(1);
        (*iter).is_hole = 1;
        span_iter_next_gap(iter);
    }
}
#[cfg(CONFIG_INTERVAL_TREE_SPAN_ITER = "y")]
kernel::export_c_symbol_gpl!(interval_tree_span_iter_next);

/// # Safety
/// `iter` and `itree` must be valid; config-conditional upstream API.
#[cfg(CONFIG_INTERVAL_TREE_SPAN_ITER = "y")]
#[export]
pub unsafe extern "C" fn interval_tree_span_iter_advance(
    iter: SpanIter,
    itree: RbRootCached,
    new_index: c_ulong,
) {
    unsafe {
        if (*iter).is_hole == -1 {
            return;
        }
        (*iter).first_index = new_index;
        if new_index > (*iter).last_index {
            (*iter).is_hole = -1;
            return;
        }

        // The upstream implementation intentionally relies on the union
        // aliasing of start_hole/start_used and last_hole/last_used here.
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
#[cfg(CONFIG_INTERVAL_TREE_SPAN_ITER = "y")]
kernel::export_c_symbol_gpl!(interval_tree_span_iter_advance);


#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(interval_tree_rust)]
mod tests {
    use super::*;

    fn new_root() -> bindings::rb_root_cached {
        bindings::rb_root_cached {
            rb_root: bindings::rb_root {
                rb_node: core::ptr::null_mut(),
            },
            rb_leftmost: core::ptr::null_mut(),
        }
    }

    fn new_node(start: c_ulong, last: c_ulong) -> bindings::interval_tree_node {
        bindings::interval_tree_node {
            rb: bindings::rb_node {
                __rb_parent_color: 0,
                rb_right: core::ptr::null_mut(),
                rb_left: core::ptr::null_mut(),
            },
            start,
            last,
            __subtree_last: 0,
        }
    }

    unsafe fn validate_augmentation(rbnode: RbNode) -> c_ulong {
        if rbnode.is_null() {
            return 0;
        }
        unsafe {
            let node = interval_entry(rbnode);
            let mut maximum = (*node).last;
            let left = validate_augmentation((*rbnode).rb_left);
            let right = validate_augmentation((*rbnode).rb_right);
            if left > maximum {
                maximum = left;
            }
            if right > maximum {
                maximum = right;
            }
            assert_eq!((*node).__subtree_last, maximum);
            maximum
        }
    }

    unsafe fn validate_root(root: &bindings::rb_root_cached) {
        unsafe { validate_augmentation(root.rb_root.rb_node) };
    }

    unsafe fn assert_query<const N: usize>(
        nodes: &[bindings::interval_tree_node; N],
        root: &mut bindings::rb_root_cached,
        start: c_ulong,
        last: c_ulong,
    ) {
        unsafe {
            let mut seen = [false; N];
            let base = nodes.as_ptr() as usize;
            let stride = core::mem::size_of::<bindings::interval_tree_node>();
            let mut cursor = interval_tree_iter_first(root, start, last);
            while !cursor.is_null() {
                let index = (cursor as usize).wrapping_sub(base) / stride;
                assert!(index < N);
                assert!(!seen[index]);
                assert!((*cursor).start <= last);
                assert!(start <= (*cursor).last);
                seen[index] = true;
                cursor = interval_tree_iter_next(cursor, start, last);
            }
            for (index, node) in nodes.iter().enumerate() {
                assert_eq!(seen[index], node.start <= last && start <= node.last);
            }
        }
    }

    #[test]
    fn fixed_insert_query_and_remove_edges() {
        let mut root = new_root();
        let mut nodes = [
            new_node(0, 0),
            new_node(2, 5),
            new_node(4, 4),
            new_node(4, 9),
            new_node(10, 12),
            new_node(20, c_ulong::MAX),
        ];
        unsafe {
            for i in 0..nodes.len() {
                interval_tree_insert(core::ptr::addr_of_mut!(nodes[i]), &mut root);
                validate_root(&root);
            }
            assert_query(&nodes, &mut root, 4, 4);
            assert_query(&nodes, &mut root, 6, 9);
            assert_query(&nodes, &mut root, 13, 19);
            assert_query(&nodes, &mut root, c_ulong::MAX, c_ulong::MAX);
            assert_query(&nodes, &mut root, 0, c_ulong::MAX);

            interval_tree_remove(core::ptr::addr_of_mut!(nodes[3]), &mut root);
            validate_root(&root);
            assert!(interval_tree_iter_first(&mut root, 6, 9).is_null());
            interval_tree_remove(core::ptr::addr_of_mut!(nodes[0]), &mut root);
            interval_tree_remove(core::ptr::addr_of_mut!(nodes[1]), &mut root);
            validate_root(&root);
            assert!(interval_tree_iter_first(&mut root, 5, 7).is_null());
        }
    }

    fn next_random(state: &mut u32) -> u32 {
        *state = state.wrapping_mul(1664525).wrapping_add(1013904223);
        *state
    }

    #[test]
    fn randomized_queries_match_linear_oracle_through_removal() {
        const N: usize = 24;
        let mut root = new_root();
        let mut nodes: [bindings::interval_tree_node; N] =
            core::array::from_fn(|_| new_node(0, 0));
        let mut seed = 0x12345678u32;
        unsafe {
            for (index, node) in nodes.iter_mut().enumerate() {
                let start = (next_random(&mut seed) % 80) as c_ulong;
                let len = (next_random(&mut seed) % 20) as c_ulong;
                node.start = start;
                node.last = start + len;
                node.__subtree_last = node.last;
                let _ = index;
                interval_tree_insert(node, &mut root);
                validate_root(&root);
            }

            for _ in 0..30 {
                let start = (next_random(&mut seed) % 100) as c_ulong;
                let last = start + (next_random(&mut seed) % 30) as c_ulong;
                assert_query(&nodes, &mut root, start, last);
            }
            assert_query(&nodes, &mut root, 0, c_ulong::MAX);

            for step in 0..N {
                let index = (step * 7 + 3) % N;
                interval_tree_remove(core::ptr::addr_of_mut!(nodes[index]), &mut root);
                validate_root(&root);
            }
            assert!(root.rb_root.rb_node.is_null());
            assert!(root.rb_leftmost.is_null());
            assert!(interval_tree_iter_first(&mut root, 0, c_ulong::MAX).is_null());
        }
    }

    #[test]
    fn duplicate_intervals_and_deep_rebalance() {
        const N: usize = 17;
        let mut root = new_root();
        let mut nodes: [bindings::interval_tree_node; N] =
            core::array::from_fn(|_| new_node(0, 0));
        unsafe {
            for (index, node) in nodes.iter_mut().enumerate() {
                node.start = if index % 3 == 0 { 10 } else { index as c_ulong };
                node.last = node.start + 3;
                interval_tree_insert(node, &mut root);
            }
            validate_root(&root);
            assert_query(&nodes, &mut root, 0, c_ulong::MAX);
            for index in (0..N).rev() {
                interval_tree_remove(core::ptr::addr_of_mut!(nodes[index]), &mut root);
                validate_root(&root);
            }
            assert!(root.rb_root.rb_node.is_null());
        }
    }
}
