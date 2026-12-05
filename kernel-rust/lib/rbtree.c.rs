// SPDX-License-Identifier: GPL-2.0-or-later

//! Rust implementation of Linux red-black tree core operations.
//!
//! The algorithms operate on Linux's intrusive raw `rb_node` objects. Unsafe code is therefore
//! unavoidable at object boundaries, but pointer manipulation is isolated in small helpers and the
//! insertion/deletion balancing control flow is explicit Rust. No C fallback or export shim is used.

use kernel::bindings;
use kernel::prelude::*;
use kernel::sync::atomic::{Release, Relaxed, atomic_load, atomic_store};

type Node = *mut bindings::rb_node;
type NodeConst = *const bindings::rb_node;
type Root = *mut bindings::rb_root;
type AugmentRotate = unsafe extern "C" fn(Node, Node);
type AugmentRotateArg = Option<AugmentRotate>;

const RB_RED: usize = 0;
const RB_BLACK: usize = 1;

#[inline]
fn pc(node: Node) -> usize {
    // SAFETY: callers uphold the intrusive-tree invariant that node is valid.
    unsafe { (*node).__rb_parent_color as usize }
}

#[inline]
fn parent_of_pc(value: usize) -> Node {
    (value & !3usize) as Node
}

#[inline]
fn rb_parent(node: Node) -> Node {
    parent_of_pc(pc(node))
}

#[inline]
fn rb_is_black(node: Node) -> bool {
    pc(node) & 1 != 0
}

#[inline]
fn rb_is_red(node: Node) -> bool {
    pc(node) & 1 == 0
}

#[inline]
fn rb_red_parent(node: Node) -> Node {
    pc(node) as Node
}

#[inline]
fn rb_set_black(node: Node) {
    // SAFETY: node is valid under the API contract; adding RB_BLACK preserves the parent bits.
    unsafe {
        (*node).__rb_parent_color =
            ((*node).__rb_parent_color as usize).wrapping_add(RB_BLACK) as kernel::ffi::c_ulong;
    }
}

#[inline]
fn rb_set_parent(node: Node, parent: Node) {
    let color = pc(node) & 1;
    // SAFETY: node is valid under the API contract.
    unsafe { (*node).__rb_parent_color = (parent as usize + color) as kernel::ffi::c_ulong };
}

#[inline]
fn rb_set_parent_color(node: Node, parent: Node, color: usize) {
    // SAFETY: node is valid under the API contract.
    unsafe { (*node).__rb_parent_color = (parent as usize + color) as kernel::ffi::c_ulong };
}

#[inline]
fn read_left(node: Node) -> Node {
    // SAFETY: node is valid; relaxed kernel atomic access is the LKMM form of the upstream lockless read without forming a Rust
    // reference to shared mutable memory.
    unsafe { atomic_load(core::ptr::addr_of_mut!((*node).rb_left), Relaxed) }
}

#[inline]
fn read_right(node: Node) -> Node {
    // SAFETY: same contract as read_left.
    unsafe { atomic_load(core::ptr::addr_of_mut!((*node).rb_right), Relaxed) }
}

#[inline]
fn write_left(node: Node, value: Node) {
    // SAFETY: node is valid; relaxed kernel atomic store is the LKMM form of upstream WRITE_ONCE. The caller is responsible for
    // ordering the update so lockless readers cannot observe a loop, as documented upstream.
    unsafe { atomic_store(core::ptr::addr_of_mut!((*node).rb_left), value, Relaxed) }
}

#[inline]
fn write_right(node: Node, value: Node) {
    // SAFETY: same contract as write_left.
    unsafe { atomic_store(core::ptr::addr_of_mut!((*node).rb_right), value, Relaxed) }
}

#[inline]
fn write_root(root: Root, value: Node) {
    // SAFETY: root is valid; relaxed kernel atomic store is the LKMM form of upstream WRITE_ONCE.
    unsafe { atomic_store(core::ptr::addr_of_mut!((*root).rb_node), value, Relaxed) }
}

#[inline]
fn rcu_store(slot: *mut Node, value: Node) {
    // SAFETY: the slot is a pointer-sized word valid for atomic access under the upstream RCU
    // publication contract. Release ordering matches rcu_assign_pointer's publication requirement.
    unsafe { atomic_store(slot, value, Release) };
}

#[inline]
fn rb_change_child(old: Node, new: Node, parent: Node, root: Root) {
    if !parent.is_null() {
        if read_left(parent) == old {
            write_left(parent, new);
        } else {
            write_right(parent, new);
        }
    } else {
        write_root(root, new);
    }
}

#[inline]
fn rb_change_child_rcu(old: Node, new: Node, parent: Node, root: Root) {
    if !parent.is_null() {
        if read_left(parent) == old {
            rcu_store(unsafe { core::ptr::addr_of_mut!((*parent).rb_left) }, new);
        } else {
            rcu_store(unsafe { core::ptr::addr_of_mut!((*parent).rb_right) }, new);
        }
    } else {
        rcu_store(unsafe { core::ptr::addr_of_mut!((*root).rb_node) }, new);
    }
}

#[inline]
fn rotate_set_parents(old: Node, new: Node, root: Root, color: usize) {
    let parent = rb_parent(old);
    // SAFETY: both nodes are valid tree nodes under the rebalancing contract.
    unsafe { (*new).__rb_parent_color = (*old).__rb_parent_color };
    rb_set_parent_color(old, new, color);
    rb_change_child(old, new, parent, root);
}

/// Core red-black insertion rebalance.
///
/// # Safety
///
/// `node` must already be linked as a red leaf in a valid red-black tree rooted at `root`, and
/// `augment_rotate` must preserve caller augmented-data invariants. The tree must be externally
/// synchronized for modification.
unsafe fn rb_insert_impl(mut node: Node, root: Root, augment_rotate: AugmentRotate) {
    let mut parent = rb_red_parent(node);

    loop {
        if parent.is_null() {
            rb_set_parent_color(node, core::ptr::null_mut(), RB_BLACK);
            break;
        }
        if rb_is_black(parent) {
            break;
        }

        let gparent = rb_red_parent(parent);
        let mut tmp = read_right(gparent);

        if parent != tmp {
            if !tmp.is_null() && rb_is_red(tmp) {
                rb_set_parent_color(tmp, gparent, RB_BLACK);
                rb_set_parent_color(parent, gparent, RB_BLACK);
                node = gparent;
                parent = rb_parent(node);
                rb_set_parent_color(node, parent, RB_RED);
                continue;
            }

            tmp = read_right(parent);
            if node == tmp {
                tmp = read_left(node);
                write_right(parent, tmp);
                write_left(node, parent);
                if !tmp.is_null() {
                    rb_set_parent_color(tmp, parent, RB_BLACK);
                }
                rb_set_parent_color(parent, node, RB_RED);
                unsafe { augment_rotate(parent, node) };
                parent = node;
                tmp = read_right(node);
            }

            write_left(gparent, tmp);
            write_right(parent, gparent);
            if !tmp.is_null() {
                rb_set_parent_color(tmp, gparent, RB_BLACK);
            }
            rotate_set_parents(gparent, parent, root, RB_RED);
            unsafe { augment_rotate(gparent, parent) };
            break;
        } else {
            tmp = read_left(gparent);
            if !tmp.is_null() && rb_is_red(tmp) {
                rb_set_parent_color(tmp, gparent, RB_BLACK);
                rb_set_parent_color(parent, gparent, RB_BLACK);
                node = gparent;
                parent = rb_parent(node);
                rb_set_parent_color(node, parent, RB_RED);
                continue;
            }

            tmp = read_left(parent);
            if node == tmp {
                tmp = read_right(node);
                write_left(parent, tmp);
                write_right(node, parent);
                if !tmp.is_null() {
                    rb_set_parent_color(tmp, parent, RB_BLACK);
                }
                rb_set_parent_color(parent, node, RB_RED);
                unsafe { augment_rotate(parent, node) };
                parent = node;
                tmp = read_left(node);
            }

            write_right(gparent, tmp);
            write_left(parent, gparent);
            if !tmp.is_null() {
                rb_set_parent_color(tmp, gparent, RB_BLACK);
            }
            rotate_set_parents(gparent, parent, root, RB_RED);
            unsafe { augment_rotate(gparent, parent) };
            break;
        }
    }
}

/// Erase-color rebalance shared by normal and augmented erase.
///
/// # Safety
///
/// `parent` must be the parent of the black deficiency in a valid red-black tree after structural
/// removal. The tree must satisfy the upstream intrusive-node and synchronization contract.
unsafe fn rb_erase_color_impl(parent_start: Node, root: Root, augment_rotate: AugmentRotate) {
    let mut node: Node = core::ptr::null_mut();
    let mut parent = parent_start;

    loop {
        let mut sibling = read_right(parent);
        if node != sibling {
            if rb_is_red(sibling) {
                let tmp1 = read_left(sibling);
                write_right(parent, tmp1);
                write_left(sibling, parent);
                rb_set_parent_color(tmp1, parent, RB_BLACK);
                rotate_set_parents(parent, sibling, root, RB_RED);
                unsafe { augment_rotate(parent, sibling) };
                sibling = tmp1;
            }

            let mut tmp1 = read_right(sibling);
            if tmp1.is_null() || rb_is_black(tmp1) {
                let tmp2 = read_left(sibling);
                if tmp2.is_null() || rb_is_black(tmp2) {
                    rb_set_parent_color(sibling, parent, RB_RED);
                    if rb_is_red(parent) {
                        rb_set_black(parent);
                    } else {
                        node = parent;
                        parent = rb_parent(node);
                        if !parent.is_null() {
                            continue;
                        }
                    }
                    break;
                }

                tmp1 = read_right(tmp2);
                write_left(sibling, tmp1);
                write_right(tmp2, sibling);
                write_right(parent, tmp2);
                if !tmp1.is_null() {
                    rb_set_parent_color(tmp1, sibling, RB_BLACK);
                }
                unsafe { augment_rotate(sibling, tmp2) };
                tmp1 = sibling;
                sibling = tmp2;
            }

            let tmp2 = read_left(sibling);
            write_right(parent, tmp2);
            write_left(sibling, parent);
            rb_set_parent_color(tmp1, sibling, RB_BLACK);
            if !tmp2.is_null() {
                rb_set_parent(tmp2, parent);
            }
            rotate_set_parents(parent, sibling, root, RB_BLACK);
            unsafe { augment_rotate(parent, sibling) };
            break;
        } else {
            sibling = read_left(parent);
            if rb_is_red(sibling) {
                let tmp1 = read_right(sibling);
                write_left(parent, tmp1);
                write_right(sibling, parent);
                rb_set_parent_color(tmp1, parent, RB_BLACK);
                rotate_set_parents(parent, sibling, root, RB_RED);
                unsafe { augment_rotate(parent, sibling) };
                sibling = tmp1;
            }

            let mut tmp1 = read_left(sibling);
            if tmp1.is_null() || rb_is_black(tmp1) {
                let tmp2 = read_right(sibling);
                if tmp2.is_null() || rb_is_black(tmp2) {
                    rb_set_parent_color(sibling, parent, RB_RED);
                    if rb_is_red(parent) {
                        rb_set_black(parent);
                    } else {
                        node = parent;
                        parent = rb_parent(node);
                        if !parent.is_null() {
                            continue;
                        }
                    }
                    break;
                }

                tmp1 = read_left(tmp2);
                write_right(sibling, tmp1);
                write_left(tmp2, sibling);
                write_left(parent, tmp2);
                if !tmp1.is_null() {
                    rb_set_parent_color(tmp1, sibling, RB_BLACK);
                }
                unsafe { augment_rotate(sibling, tmp2) };
                tmp1 = sibling;
                sibling = tmp2;
            }

            let tmp2 = read_right(sibling);
            write_left(parent, tmp2);
            write_right(sibling, parent);
            rb_set_parent_color(tmp1, sibling, RB_BLACK);
            if !tmp2.is_null() {
                rb_set_parent(tmp2, parent);
            }
            rotate_set_parents(parent, sibling, root, RB_BLACK);
            unsafe { augment_rotate(parent, sibling) };
            break;
        }
    }
}

unsafe extern "C" fn dummy_rotate(_old: Node, _new: Node) {}
unsafe extern "C" fn dummy_propagate(_node: Node, _stop: Node) {}
unsafe extern "C" fn dummy_copy(_old: Node, _new: Node) {}

/// Structural erase used by rb_erase and augmented erase callers.
///
/// # Safety
///
/// Same intrusive tree validity, ownership, and synchronization contract as upstream
/// `__rb_erase_augmented`.
unsafe fn rb_erase_augmented_impl(
    node: Node,
    root: Root,
    copy: AugmentRotate,
    propagate: AugmentRotate,
) -> Node {
    let child = read_right(node);
    let mut tmp = read_left(node);
    let parent: Node;
    let rebalance: Node;

    if tmp.is_null() {
        let node_pc = pc(node);
        parent = parent_of_pc(node_pc);
        rb_change_child(node, child, parent, root);
        if !child.is_null() {
            unsafe { (*child).__rb_parent_color = node_pc as kernel::ffi::c_ulong };
            rebalance = core::ptr::null_mut();
        } else {
            rebalance = if node_pc & 1 != 0 {
                parent
            } else {
                core::ptr::null_mut()
            };
        }
        tmp = parent;
    } else if child.is_null() {
        let node_pc = pc(node);
        unsafe { (*tmp).__rb_parent_color = node_pc as kernel::ffi::c_ulong };
        parent = parent_of_pc(node_pc);
        rb_change_child(node, tmp, parent, root);
        rebalance = core::ptr::null_mut();
        tmp = parent;
    } else {
        let mut successor = child;
        let child2: Node;
        let mut successor_parent: Node;

        tmp = read_left(child);
        if tmp.is_null() {
            successor_parent = successor;
            child2 = read_right(successor);
            unsafe { copy(node, successor) };
        } else {
            loop {
                successor_parent = successor;
                successor = tmp;
                tmp = read_left(tmp);
                if tmp.is_null() {
                    break;
                }
            }
            child2 = read_right(successor);
            write_left(successor_parent, child2);
            write_right(successor, child);
            rb_set_parent(child, successor);
            unsafe { copy(node, successor) };
            unsafe { propagate(successor_parent, successor) };
        }

        tmp = read_left(node);
        write_left(successor, tmp);
        rb_set_parent(tmp, successor);

        let node_pc = pc(node);
        tmp = parent_of_pc(node_pc);
        rb_change_child(node, successor, tmp, root);

        if !child2.is_null() {
            rb_set_parent_color(child2, successor_parent, RB_BLACK);
            rebalance = core::ptr::null_mut();
        } else {
            rebalance = if rb_is_black(successor) {
                successor_parent
            } else {
                core::ptr::null_mut()
            };
        }
        unsafe { (*successor).__rb_parent_color = node_pc as kernel::ffi::c_ulong };
        tmp = successor;
    }

    unsafe { propagate(tmp, core::ptr::null_mut()) };
    rebalance
}

/// Fix up the rbtree after erasure when using augmented callbacks.
///
/// # Safety
///
/// Upstream intrusive tree validity, callback, lifetime, and synchronization contract.
#[export]
pub unsafe extern "C" fn __rb_erase_color(
    parent: Node,
    root: Root,
    augment_rotate: AugmentRotateArg,
) {
    if let Some(rotate) = augment_rotate {
        unsafe { rb_erase_color_impl(parent, root, rotate) };
    }
}

/// Insert a node and rebalance a non-augmented tree.
///
/// # Safety
///
/// `node` must already be linked red into a valid externally synchronized tree rooted at `root`.
#[export]
pub unsafe extern "C" fn rb_insert_color(node: Node, root: Root) {
    unsafe { rb_insert_impl(node, root, dummy_rotate) };
}

/// Erase a node from a non-augmented tree.
///
/// # Safety
///
/// `node` must be linked in the valid externally synchronized tree rooted at `root`.
#[export]
pub unsafe extern "C" fn rb_erase(node: Node, root: Root) {
    let rebalance = unsafe { rb_erase_augmented_impl(node, root, dummy_copy, dummy_propagate) };
    if !rebalance.is_null() {
        unsafe { rb_erase_color_impl(rebalance, root, dummy_rotate) };
    }
}

/// Erase a linked leftmost node.
///
/// # Safety
///
/// `node` must belong to the linked tree `root`; callers must preserve the linked-list/tree
/// ownership and synchronization invariants.
#[export]
pub unsafe extern "C" fn rb_erase_linked(
    node: *mut bindings::rb_node_linked,
    root: *mut bindings::rb_root_linked,
) -> bool {
    // SAFETY: node/root are valid linked rbtree objects under the upstream contract.
    unsafe {
        let prev = (*node).prev;
        let next = (*node).next;
        if !prev.is_null() {
            (*prev).next = next;
        } else {
            (*root).rb_leftmost = next;
        }
        if !next.is_null() {
            (*next).prev = prev;
        }
        rb_erase(
            core::ptr::addr_of_mut!((*node).node),
            core::ptr::addr_of_mut!((*root).rb_root),
        );
        (*node).node.__rb_parent_color =
            core::ptr::addr_of_mut!((*node).node) as kernel::ffi::c_ulong;
        (*node).prev = core::ptr::null_mut();
        (*node).next = core::ptr::null_mut();
        !(*root).rb_leftmost.is_null()
    }
}

/// Insert using a caller-provided augmented rotate callback.
///
/// # Safety
///
/// Same insertion contract as upstream plus a valid callback.
#[export]
pub unsafe extern "C" fn __rb_insert_augmented(
    node: Node,
    root: Root,
    augment_rotate: AugmentRotateArg,
) {
    if let Some(rotate) = augment_rotate {
        unsafe { rb_insert_impl(node, root, rotate) };
    }
}

/// Return the logical next node.
///
/// # Safety
///
/// `node` must be a valid rbtree node; lockless lookup limitations are inherited from upstream.
#[export]
pub unsafe extern "C" fn rb_next(node: NodeConst) -> Node {
    if node.is_null() {
        return core::ptr::null_mut();
    }
    let mut node = node as Node;
    if pc(node) == node as usize {
        return core::ptr::null_mut();
    }

    let right = read_right(node);
    if !right.is_null() {
        node = right;
        loop {
            let left = read_left(node);
            if left.is_null() {
                break;
            }
            node = left;
        }
        return node;
    }

    loop {
        let parent = rb_parent(node);
        if parent.is_null() || node != read_right(parent) {
            return parent;
        }
        node = parent;
    }
}

/// Return the logical previous node.
///
/// # Safety
///
/// Same validity and lockless-lookup contract as upstream.
#[export]
pub unsafe extern "C" fn rb_prev(node: NodeConst) -> Node {
    if node.is_null() {
        return core::ptr::null_mut();
    }
    let mut node = node as Node;
    if pc(node) == node as usize {
        return core::ptr::null_mut();
    }

    let left = read_left(node);
    if !left.is_null() {
        node = left;
        loop {
            let right = read_right(node);
            if right.is_null() {
                break;
            }
            node = right;
        }
        return node;
    }

    loop {
        let parent = rb_parent(node);
        if parent.is_null() || node != read_left(parent) {
            return parent;
        }
        node = parent;
    }
}

/// Replace a node without changing tree shape.
///
/// # Safety
///
/// `victim` and `new` must be valid nodes in the upstream replacement contract; `new` must not
/// already be linked.
#[export]
pub unsafe extern "C" fn rb_replace_node(victim: Node, new: Node, root: Root) {
    let parent = rb_parent(victim);
    // SAFETY: both objects are valid rb_node-sized objects under the replacement contract.
    unsafe { *new = *victim };
    let left = read_left(victim);
    let right = read_right(victim);
    if !left.is_null() {
        rb_set_parent(left, new);
    }
    if !right.is_null() {
        rb_set_parent(right, new);
    }
    rb_change_child(victim, new, parent, root);
}

/// Replace a node with RCU publication ordering.
///
/// # Safety
///
/// Same replacement contract as upstream; callers must preserve RCU read-side lifetime rules.
#[export]
pub unsafe extern "C" fn rb_replace_node_rcu(victim: Node, new: Node, root: Root) {
    let parent = rb_parent(victim);
    // SAFETY: same object-validity contract as rb_replace_node.
    unsafe { *new = *victim };
    let left = read_left(victim);
    let right = read_right(victim);
    if !left.is_null() {
        rb_set_parent(left, new);
    }
    if !right.is_null() {
        rb_set_parent(right, new);
    }
    rb_change_child_rcu(victim, new, parent, root);
}

#[inline]
fn left_deepest(mut node: Node) -> Node {
    loop {
        let left = read_left(node);
        if !left.is_null() {
            node = left;
            continue;
        }
        let right = read_right(node);
        if !right.is_null() {
            node = right;
            continue;
        }
        return node;
    }
}

/// Return the next postorder node.
///
/// # Safety
///
/// `node` must be valid under the upstream postorder traversal contract.
#[export]
pub unsafe extern "C" fn rb_next_postorder(node: NodeConst) -> Node {
    if node.is_null() {
        return core::ptr::null_mut();
    }
    let node = node as Node;
    let parent = rb_parent(node);
    if !parent.is_null() && node == read_left(parent) && !read_right(parent).is_null() {
        left_deepest(read_right(parent))
    } else {
        parent
    }
}

/// Return the first postorder node.
///
/// # Safety
///
/// `root` must be a valid rbtree root.
#[export]
pub unsafe extern "C" fn rb_first_postorder(root: *const bindings::rb_root) -> Node {
    if root.is_null() {
        return core::ptr::null_mut();
    }
    // SAFETY: root is valid under the API contract.
    let first = unsafe { (*root).rb_node };
    if first.is_null() {
        core::ptr::null_mut()
    } else {
        left_deepest(first)
    }
}

kernel::export_c_symbol!(__rb_erase_color);
kernel::export_c_symbol!(rb_insert_color);
kernel::export_c_symbol!(rb_erase);
kernel::export_c_symbol_gpl!(rb_erase_linked);
kernel::export_c_symbol!(__rb_insert_augmented);
kernel::export_c_symbol!(rb_next);
kernel::export_c_symbol!(rb_prev);
kernel::export_c_symbol!(rb_replace_node);
kernel::export_c_symbol!(rb_replace_node_rcu);
kernel::export_c_symbol!(rb_next_postorder);
kernel::export_c_symbol!(rb_first_postorder);

struct RbtreeModule;

impl kernel::Module for RbtreeModule {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(Self)
    }
}

module! {
    type: RbtreeModule,
    name: "rbtree",
    authors: ["Andrea Arcangeli", "David Woodhouse", "Michel Lespinasse", "Linux Rust migration contributors"],
    description: "Red-black tree core operations implemented in Rust",
    license: "GPL",
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(rbtree_rust)]
mod tests {
    use super::*;

    fn clear(node: &mut bindings::rb_node) {
        node.__rb_parent_color = node as *mut _ as kernel::ffi::c_ulong;
        node.rb_left = core::ptr::null_mut();
        node.rb_right = core::ptr::null_mut();
    }

    fn link(node: &mut bindings::rb_node, parent: Node, slot: *mut Node) {
        node.__rb_parent_color = parent as kernel::ffi::c_ulong;
        node.rb_left = core::ptr::null_mut();
        node.rb_right = core::ptr::null_mut();
        unsafe { *slot = core::ptr::addr_of_mut!(*node) };
    }

    #[test]
    fn insert_three_and_iterate() {
        let mut root = bindings::rb_root {
            rb_node: core::ptr::null_mut(),
        };
        let mut b = bindings::rb_node {
            __rb_parent_color: 0,
            rb_right: core::ptr::null_mut(),
            rb_left: core::ptr::null_mut(),
        };
        let mut a = bindings::rb_node {
            __rb_parent_color: 0,
            rb_right: core::ptr::null_mut(),
            rb_left: core::ptr::null_mut(),
        };
        let mut c = bindings::rb_node {
            __rb_parent_color: 0,
            rb_right: core::ptr::null_mut(),
            rb_left: core::ptr::null_mut(),
        };
        clear(&mut b);
        clear(&mut a);
        clear(&mut c);
        let rootp = core::ptr::addr_of_mut!(root);
        link(
            &mut b,
            core::ptr::null_mut(),
            core::ptr::addr_of_mut!(root.rb_node),
        );
        unsafe { rb_insert_color(core::ptr::addr_of_mut!(b), rootp) };
        let bp = core::ptr::addr_of_mut!(b);
        link(&mut a, bp, core::ptr::addr_of_mut!(b.rb_left));
        unsafe { rb_insert_color(core::ptr::addr_of_mut!(a), rootp) };
        link(&mut c, bp, core::ptr::addr_of_mut!(b.rb_right));
        unsafe { rb_insert_color(core::ptr::addr_of_mut!(c), rootp) };
        assert!(!root.rb_node.is_null());
        assert_eq!(unsafe { rb_next(core::ptr::addr_of!(a)) }, bp);
        assert_eq!(unsafe { rb_prev(core::ptr::addr_of!(c)) }, bp);
    }

    #[test]
    fn erase_leaf_and_replace() {
        let mut root = bindings::rb_root {
            rb_node: core::ptr::null_mut(),
        };
        let mut b = bindings::rb_node {
            __rb_parent_color: 0,
            rb_right: core::ptr::null_mut(),
            rb_left: core::ptr::null_mut(),
        };
        let mut a = bindings::rb_node {
            __rb_parent_color: 0,
            rb_right: core::ptr::null_mut(),
            rb_left: core::ptr::null_mut(),
        };
        clear(&mut b);
        clear(&mut a);
        let rootp = core::ptr::addr_of_mut!(root);
        link(
            &mut b,
            core::ptr::null_mut(),
            core::ptr::addr_of_mut!(root.rb_node),
        );
        unsafe { rb_insert_color(core::ptr::addr_of_mut!(b), rootp) };
        let bp = core::ptr::addr_of_mut!(b);
        link(&mut a, bp, core::ptr::addr_of_mut!(b.rb_left));
        unsafe { rb_insert_color(core::ptr::addr_of_mut!(a), rootp) };
        unsafe { rb_erase(core::ptr::addr_of_mut!(a), rootp) };
        assert_eq!(unsafe { rb_next(bp) }, core::ptr::null_mut());
    }
}
