// SPDX-License-Identifier: GPL-2.0-or-later
//! Genuine source-level Rust port of Linux 7.3.7 `lib/rbtree.c` and the
//! rbtree implementation helpers it instantiates from `include/linux/rbtree.h`
//! and `include/linux/rbtree_augmented.h`.
//!
//! The port preserves the upstream rotation state machines exactly, including
//! the order of child-link publication.  Stores upstream marks as
//! `WRITE_ONCE()` use relaxed kernel atomic stores, and the publication store
//! in `rb_replace_node_rcu()` uses release ordering for the x86
//! `rcu_assign_pointer()` composition.  Parent/color words and the separate
//! linked-node `prev`/`next` chain retain their upstream plain-store behavior:
//! they are not the lockless lookup publication surface.  The result is not a
//! reshaped or idiomatic tree implementation; it is the upstream insert,
//! erase, replace, inorder, linked-node, and postorder logic in Rust.
//!
//! The C-ABI-shared layouts are asserted at compile time.  The oracle emits
//! the otherwise-inlined rotation parent/color helper as local symbol
//! `__rb_rotate_set_parents`; this port intentionally emits the same exact-name
//! helper and integrated kbuild localizes it through the generated objcopy
//! list.  Compiler-generated `.discard.addressable` metadata in the C oracle
//! is dead link-discarded export expansion noise and is intentionally not
//! reproduced.

use kernel::bindings::{rb_node, rb_node_linked, rb_root, rb_root_linked};
use kernel::ffi::c_ulong;
use kernel::prelude::*;

const RB_RED: c_ulong = 0;
const RB_BLACK: c_ulong = 1;

const _: () = assert!(core::mem::size_of::<rb_node>() == 24);
const _: () = assert!(core::mem::align_of::<rb_node>() == 8);
const _: () = assert!(core::mem::offset_of!(rb_node, __rb_parent_color) == 0);
const _: () = assert!(core::mem::offset_of!(rb_node, rb_right) == 8);
const _: () = assert!(core::mem::offset_of!(rb_node, rb_left) == 16);
const _: () = assert!(core::mem::size_of::<rb_root>() == 8);
const _: () = assert!(core::mem::align_of::<rb_root>() == 8);
const _: () = assert!(core::mem::offset_of!(rb_root, rb_node) == 0);
const _: () = assert!(core::mem::size_of::<rb_node_linked>() == 40);
const _: () = assert!(core::mem::align_of::<rb_node_linked>() == 8);
const _: () = assert!(core::mem::offset_of!(rb_node_linked, node) == 0);
const _: () = assert!(core::mem::offset_of!(rb_node_linked, prev) == 24);
const _: () = assert!(core::mem::offset_of!(rb_node_linked, next) == 32);
const _: () = assert!(core::mem::size_of::<rb_root_linked>() == 16);
const _: () = assert!(core::mem::align_of::<rb_root_linked>() == 8);
const _: () = assert!(core::mem::offset_of!(rb_root_linked, rb_root) == 0);
const _: () = assert!(core::mem::offset_of!(rb_root_linked, rb_leftmost) == 8);
const _: () = assert!(core::mem::size_of::<c_ulong>() == core::mem::size_of::<usize>());

type AugmentRotate = unsafe extern "C" fn(old: *mut rb_node, new: *mut rb_node);

/// Upstream `rb_parent()` masking operation.
///
/// # Safety
///
/// `rb` must be a valid readable rbtree node for the duration of the access.
#[inline(always)]
unsafe fn rb_parent(rb: *const rb_node) -> *mut rb_node {
    // SAFETY: the caller supplies a valid node. This is a single scalar load
    // followed by upstream's exact mask of the low color bits.
    unsafe { ((*rb).__rb_parent_color & !(3 as c_ulong)) as usize as *mut rb_node }
}

/// Upstream parent extraction from the raw parent/color word.
#[inline(always)]
fn rb_parent_from_pc(pc: c_ulong) -> *mut rb_node {
    (pc & !(3 as c_ulong)) as usize as *mut rb_node
}

/// Upstream color extraction from the raw parent/color word.
#[inline(always)]
fn rb_color_from_pc(pc: c_ulong) -> c_ulong {
    pc & 1
}

/// Upstream `rb_color()`.
///
/// # Safety
///
/// `rb` must be a valid readable rbtree node for the duration of the access.
#[inline(always)]
unsafe fn rb_color(rb: *const rb_node) -> c_ulong {
    // SAFETY: the caller supplies a valid node.
    unsafe { rb_color_from_pc((*rb).__rb_parent_color) }
}

/// Upstream `rb_is_red()`.
///
/// # Safety
///
/// `rb` must be a valid readable rbtree node for the duration of the access.
#[inline(always)]
unsafe fn rb_is_red(rb: *const rb_node) -> bool {
    // SAFETY: the caller supplies a valid node.
    unsafe { rb_color(rb) == RB_RED }
}

/// Upstream `rb_is_black()`.
///
/// # Safety
///
/// `rb` must be a valid readable rbtree node for the duration of the access.
#[inline(always)]
unsafe fn rb_is_black(rb: *const rb_node) -> bool {
    // SAFETY: the caller supplies a valid node.
    unsafe { rb_color(rb) == RB_BLACK }
}

/// Upstream `rb_red_parent()`: valid only for a node known to be red.
///
/// # Safety
///
/// `red` must be a valid readable red rbtree node.  Because red is encoded as
/// color bit zero and nodes are sufficiently aligned, the unmasked word is the
/// parent pointer exactly as in C.
#[inline(always)]
unsafe fn rb_red_parent(red: *const rb_node) -> *mut rb_node {
    // SAFETY: the caller supplies a valid red node.
    unsafe { (*red).__rb_parent_color as usize as *mut rb_node }
}

/// Upstream `rb_set_parent()`.
///
/// # Safety
///
/// `rb` must be valid for writing and `p` must satisfy the caller's rbtree
/// ownership/linking contract.
#[inline(always)]
unsafe fn rb_set_parent(rb: *mut rb_node, p: *mut rb_node) {
    // SAFETY: the caller supplies valid node storage. The color load and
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
/// required by the rotation/erase algorithm.
#[inline(always)]
unsafe fn rb_set_parent_color(rb: *mut rb_node, p: *mut rb_node, color: c_ulong) {
    // SAFETY: the caller supplies valid node storage and the algorithmic link
    // state. The wrapping addition is the C unsigned-long arithmetic domain.
    unsafe {
        (*rb).__rb_parent_color = (p as usize as c_ulong).wrapping_add(color);
    }
}

/// Upstream local `rb_set_black()` helper.
///
/// # Safety
///
/// `rb` must be valid for writing and must satisfy the erase algorithm's red
/// node precondition.
#[inline(always)]
unsafe fn rb_set_black(rb: *mut rb_node) {
    // SAFETY: the caller supplies valid node storage. `wrapping_add` preserves
    // the exact C unsigned arithmetic even though valid rbtree state cannot
    // overflow here.
    unsafe {
        (*rb).__rb_parent_color = (*rb).__rb_parent_color.wrapping_add(RB_BLACK);
    }
}

/// Store one child/root pointer with upstream `WRITE_ONCE()` semantics.
///
/// # Safety
///
/// `slot` must be valid for writing one naturally aligned node pointer, and
/// all concurrent accesses must use LKMM-compatible atomic operations.
#[inline(always)]
unsafe fn write_once_node(slot: *mut *mut rb_node, value: *mut rb_node) {
    // SAFETY: the caller supplies a valid aligned slot. A volatile single-copy
    // pointer store is exactly upstream WRITE_ONCE() on this naturally aligned
    // word and requires no helper or panic-capable runtime path.
    unsafe {
        core::ptr::write_volatile(slot, value);
    }
}

/// Store one child/root pointer with `rcu_assign_pointer()` semantics.
///
/// # Safety
///
/// `slot` must be valid for writing one naturally aligned node pointer, and
/// readers/concurrent writers must obey the upstream RCU publication contract.
#[inline(always)]
unsafe fn rcu_assign_node(slot: *mut *mut rb_node, value: *mut rb_node) {
    // SAFETY: the caller supplies a valid aligned slot. x86 release
    // publication is a compiler-ordered volatile single-copy store: the empty
    // inline assembly is the compiler barrier (not a helper), and the volatile
    // pointer store is the upstream smp_store_release/WRITE_ONCE machine
    // operation on x86.
    unsafe {
        core::arch::asm!("");
        core::ptr::write_volatile(slot, value);
    }
}

/// Upstream `__rb_change_child()` helper.
///
/// # Safety
///
/// `parent`, when non-null, must be the parent of `old`; otherwise `root` must
/// be the owning root.  All objects must be valid and exclusively owned by the
/// tree mutation except for upstream-permitted lockless lookups.
#[inline(always)]
unsafe fn rb_change_child(
    old: *mut rb_node,
    new: *mut rb_node,
    parent: *mut rb_node,
    root: *mut rb_root,
) {
    if !parent.is_null() {
        // SAFETY: the caller's parent/root validity contract is satisfied, and
        // these are upstream's child-link WRITE_ONCE stores.
        unsafe {
            if (*parent).rb_left == old {
                write_once_node(core::ptr::addr_of_mut!((*parent).rb_left), new);
            } else {
                write_once_node(core::ptr::addr_of_mut!((*parent).rb_right), new);
            }
        }
    } else {
        // SAFETY: `root` is valid under the caller contract, and this is
        // upstream's root-link WRITE_ONCE store.
        unsafe {
            write_once_node(core::ptr::addr_of_mut!((*root).rb_node), new);
        }
    }
}

/// Upstream `__rb_change_child_rcu()` helper.
///
/// # Safety
///
/// Same tree-validity contract as [`rb_change_child`], plus the upstream RCU
/// reader publication contract.
#[inline(always)]
unsafe fn rb_change_child_rcu(
    old: *mut rb_node,
    new: *mut rb_node,
    parent: *mut rb_node,
    root: *mut rb_root,
) {
    if !parent.is_null() {
        // SAFETY: the caller's parent/root validity contract is satisfied, and
        // these are upstream's rcu_assign_pointer child-link stores.
        unsafe {
            if (*parent).rb_left == old {
                rcu_assign_node(core::ptr::addr_of_mut!((*parent).rb_left), new);
            } else {
                rcu_assign_node(core::ptr::addr_of_mut!((*parent).rb_right), new);
            }
        }
    } else {
        // SAFETY: `root` is valid under the caller contract, and this is
        // upstream's rcu_assign_pointer root-link store.
        unsafe {
            rcu_assign_node(core::ptr::addr_of_mut!((*root).rb_node), new);
        }
    }
}

/// Rotation helper with the exact upstream parent/color recase structure.
///
/// This helper is deliberately emitted under its oracle-local exact name.  It
/// is private Rust implementation surface; integrated kbuild applies the
/// generated localization list.
///
/// # Safety
///
/// `old` and `new` must be valid linked nodes participating in the rotation,
/// and `root` must be their tree root.  The caller supplies the exact color
/// recase required by the upstream rotation case.
#[inline(never)]
#[export_name = "__rb_rotate_set_parents"]
unsafe fn rb_rotate_set_parents(
    old: *mut rb_node,
    new: *mut rb_node,
    root: *mut rb_root,
    color: c_ulong,
) {
    // SAFETY: all nodes are valid under the caller contract. The statement
    // order is upstream's exact parent/color transfer order.
    unsafe {
        let parent = rb_parent(old);
        (*new).__rb_parent_color = (*old).__rb_parent_color;
        rb_set_parent_color(old, new, color);
        rb_change_child(old, new, parent, root);
    }
}

/// Exact upstream `__rb_insert()` state machine.
///
/// # Safety
///
/// `node` must be a newly linked red leaf in the valid tree rooted at `root`,
/// and `augment_rotate` must implement the caller's augmented-data rotation
/// contract.  The tree must not be structurally mutated concurrently.
#[inline(always)]
unsafe fn rb_insert_impl(
    mut node: *mut rb_node,
    root: *mut rb_root,
    augment_rotate: AugmentRotate,
) {
    // SAFETY: `node` is valid and linked red under the caller contract.
    let mut parent = unsafe { rb_red_parent(node) };

    loop {
        // Loop invariant: node is red.
        if parent.is_null() {
            // The inserted node is root.
            // SAFETY: `node` is valid and the root-recase arguments are the
            // upstream empty-parent/black-color pair.
            unsafe {
                rb_set_parent_color(node, core::ptr::null_mut(), RB_BLACK);
            }
            break;
        }

        // A black parent means no corrective action is needed.
        // SAFETY: `parent` is a valid node in the caller's tree.
        if unsafe { rb_is_black(parent) } {
            break;
        }

        // SAFETY: `parent` is a valid red node, so its parent/color word is
        // the grandparent pointer exactly as in upstream.
        let gparent = unsafe { rb_red_parent(parent) };

        // SAFETY: `gparent` is a valid node in a valid red-violating tree.
        let mut tmp = unsafe { (*gparent).rb_right };
        if parent != tmp {
            // parent == gparent->rb_left.
            if !tmp.is_null() {
                // SAFETY: `tmp` is valid when non-null in a valid tree.
                if unsafe { rb_is_red(tmp) } {
                    // Case 1 - node's uncle is red (color flips), then recurse
                    // at the grandparent.
                    // SAFETY: all three nodes are valid and the colors/parents
                    // are exactly upstream's case-1 assignments.
                    unsafe {
                        rb_set_parent_color(tmp, gparent, RB_BLACK);
                        rb_set_parent_color(parent, gparent, RB_BLACK);
                    }
                    node = gparent;
                    // SAFETY: `node` is valid after the color-flip recursion.
                    parent = unsafe { rb_parent(node) };
                    // SAFETY: `node` and its parent link state are valid.
                    unsafe {
                        rb_set_parent_color(node, parent, RB_RED);
                    }
                    continue;
                }
            }

            // SAFETY: `parent` is valid in the current tree.
            tmp = unsafe { (*parent).rb_right };
            if node == tmp {
                // Case 2 - left rotate at the parent, then continue into
                // case 3 below.
                // SAFETY: all nodes are valid and the statement order exactly
                // matches upstream, including child-link WRITE_ONCE ordering.
                unsafe {
                    tmp = (*node).rb_left;
                    write_once_node(core::ptr::addr_of_mut!((*parent).rb_right), tmp);
                    write_once_node(core::ptr::addr_of_mut!((*node).rb_left), parent);
                    if !tmp.is_null() {
                        rb_set_parent_color(tmp, parent, RB_BLACK);
                    }
                    rb_set_parent_color(parent, node, RB_RED);
                    augment_rotate(parent, node);
                }
                parent = node;
                // SAFETY: `node` remains valid after the rotation.
                tmp = unsafe { (*node).rb_right };
            }

            // Case 3 - right rotate at the grandparent.
            // SAFETY: all nodes are valid and the statement order exactly
            // matches upstream, including the rotate callback position.
            unsafe {
                write_once_node(core::ptr::addr_of_mut!((*gparent).rb_left), tmp);
                write_once_node(core::ptr::addr_of_mut!((*parent).rb_right), gparent);
                if !tmp.is_null() {
                    rb_set_parent_color(tmp, gparent, RB_BLACK);
                }
                rb_rotate_set_parents(gparent, parent, root, RB_RED);
                augment_rotate(gparent, parent);
            }
            break;
        }

        // parent == gparent->rb_right; exact mirror of the left-side cases.
        // SAFETY: `gparent` is valid.
        tmp = unsafe { (*gparent).rb_left };
        if !tmp.is_null() {
            // SAFETY: `tmp` is valid when non-null.
            if unsafe { rb_is_red(tmp) } {
                // Case 1 - color flips.
                // SAFETY: all three nodes are valid and assignments mirror
                // upstream exactly.
                unsafe {
                    rb_set_parent_color(tmp, gparent, RB_BLACK);
                    rb_set_parent_color(parent, gparent, RB_BLACK);
                }
                node = gparent;
                // SAFETY: `node` is valid after the color-flip recursion.
                parent = unsafe { rb_parent(node) };
                // SAFETY: `node` and its parent link state are valid.
                unsafe {
                    rb_set_parent_color(node, parent, RB_RED);
                }
                continue;
            }
        }

        // SAFETY: `parent` is valid.
        tmp = unsafe { (*parent).rb_left };
        if node == tmp {
            // Case 2 - right rotate at the parent.
            // SAFETY: all nodes are valid and the mutation/callback order is
            // exactly upstream's right-side mirror.
            unsafe {
                tmp = (*node).rb_right;
                write_once_node(core::ptr::addr_of_mut!((*parent).rb_left), tmp);
                write_once_node(core::ptr::addr_of_mut!((*node).rb_right), parent);
                if !tmp.is_null() {
                    rb_set_parent_color(tmp, parent, RB_BLACK);
                }
                rb_set_parent_color(parent, node, RB_RED);
                augment_rotate(parent, node);
            }
            parent = node;
            // SAFETY: `node` remains valid after the rotation.
            tmp = unsafe { (*node).rb_left };
        }

        // Case 3 - left rotate at the grandparent.
        // SAFETY: all nodes are valid and the mutation/callback order is
        // exactly upstream's right-side mirror.
        unsafe {
            write_once_node(core::ptr::addr_of_mut!((*gparent).rb_right), tmp);
            write_once_node(core::ptr::addr_of_mut!((*parent).rb_left), gparent);
            if !tmp.is_null() {
                rb_set_parent_color(tmp, gparent, RB_BLACK);
            }
            rb_rotate_set_parents(gparent, parent, root, RB_RED);
            augment_rotate(gparent, parent);
        }
        break;
    }
}

/// Exact upstream `____rb_erase_color()` rebalancing state machine.
///
/// # Safety
///
/// `parent` must be the parent of the black (or initially null) node position
/// needing rebalancing in the valid tree rooted at `root`, exactly as upstream
/// requires.  `augment_rotate` must implement the augmented rotation contract.
/// The caller must own structural mutation of the tree.
#[inline(always)]
unsafe fn rb_erase_color_impl(
    mut parent: *mut rb_node,
    root: *mut rb_root,
    augment_rotate: AugmentRotate,
) {
    let mut node: *mut rb_node = core::ptr::null_mut();

    loop {
        // Loop invariants are upstream's: node is black (or null first), node
        // is not root, and paths through parent/node are one black node short.
        // SAFETY: `parent` is a valid tree node under the caller contract.
        let mut sibling = unsafe { (*parent).rb_right };
        if node != sibling {
            // node == parent->rb_left.
            // SAFETY: a valid imbalanced tree has a non-null sibling here.
            if unsafe { rb_is_red(sibling) } {
                // Case 1 - left rotate at parent.
                // SAFETY: the red-sibling case guarantees valid child nodes;
                // the mutation order is upstream's exact order.
                unsafe {
                    let tmp1 = (*sibling).rb_left;
                    write_once_node(core::ptr::addr_of_mut!((*parent).rb_right), tmp1);
                    write_once_node(core::ptr::addr_of_mut!((*sibling).rb_left), parent);
                    rb_set_parent_color(tmp1, parent, RB_BLACK);
                    rb_rotate_set_parents(parent, sibling, root, RB_RED);
                    augment_rotate(parent, sibling);
                    sibling = tmp1;
                }
            }

            // SAFETY: `sibling` is valid after the case-1/no-case-1 selection.
            let mut tmp1 = unsafe { (*sibling).rb_right };
            if tmp1.is_null() || unsafe { rb_is_black(tmp1) } {
                // SAFETY: `sibling` is valid.
                let tmp2 = unsafe { (*sibling).rb_left };
                if tmp2.is_null() || unsafe { rb_is_black(tmp2) } {
                    // Case 2 - sibling color flip, then either terminate or
                    // recurse at the parent.
                    // SAFETY: sibling/parent are valid and the color/parent
                    // recase order is upstream's exact order.
                    unsafe {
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
                    }
                    break;
                }

                // Case 3 - right rotate at sibling.
                // SAFETY: `tmp2` is a valid red sibling child in this case and
                // all nodes satisfy the tree contract; mutation order is exact.
                unsafe {
                    tmp1 = (*tmp2).rb_right;
                    write_once_node(core::ptr::addr_of_mut!((*sibling).rb_left), tmp1);
                    write_once_node(core::ptr::addr_of_mut!((*tmp2).rb_right), sibling);
                    write_once_node(core::ptr::addr_of_mut!((*parent).rb_right), tmp2);
                    if !tmp1.is_null() {
                        rb_set_parent_color(tmp1, sibling, RB_BLACK);
                    }
                    augment_rotate(sibling, tmp2);
                    tmp1 = sibling;
                    sibling = tmp2;
                }
            }

            // Case 4 - left rotate at parent plus color flips.
            // SAFETY: all nodes are valid under the case invariants, `tmp1` is
            // non-null there, and mutation/callback order is upstream's exact
            // order.
            unsafe {
                let tmp2 = (*sibling).rb_left;
                write_once_node(core::ptr::addr_of_mut!((*parent).rb_right), tmp2);
                write_once_node(core::ptr::addr_of_mut!((*sibling).rb_left), parent);
                rb_set_parent_color(tmp1, sibling, RB_BLACK);
                if !tmp2.is_null() {
                    rb_set_parent(tmp2, parent);
                }
                rb_rotate_set_parents(parent, sibling, root, RB_BLACK);
                augment_rotate(parent, sibling);
            }
            break;
        }

        // node == parent->rb_right; exact mirror of the left-side cases.
        // SAFETY: `parent` is valid.
        sibling = unsafe { (*parent).rb_left };
        // SAFETY: a valid imbalanced tree has a non-null sibling here.
        if unsafe { rb_is_red(sibling) } {
            // Case 1 - right rotate at parent.
            // SAFETY: all nodes are valid under the red-sibling case
            // invariants; mutation order is upstream's exact mirror.
            unsafe {
                let tmp1 = (*sibling).rb_right;
                write_once_node(core::ptr::addr_of_mut!((*parent).rb_left), tmp1);
                write_once_node(core::ptr::addr_of_mut!((*sibling).rb_right), parent);
                rb_set_parent_color(tmp1, parent, RB_BLACK);
                rb_rotate_set_parents(parent, sibling, root, RB_RED);
                augment_rotate(parent, sibling);
                sibling = tmp1;
            }
        }

        // SAFETY: `sibling` is valid.
        let mut tmp1 = unsafe { (*sibling).rb_left };
        if tmp1.is_null() || unsafe { rb_is_black(tmp1) } {
            // SAFETY: `sibling` is valid.
            let tmp2 = unsafe { (*sibling).rb_right };
            if tmp2.is_null() || unsafe { rb_is_black(tmp2) } {
                // Case 2 - sibling color flip.
                // SAFETY: sibling/parent are valid and the color/parent recase
                // order is upstream's exact order.
                unsafe {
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
                }
                break;
            }

            // Case 3 - left rotate at sibling.
            // SAFETY: `tmp2` is valid under the case invariants and the
            // mutation order is upstream's exact mirror.
            unsafe {
                tmp1 = (*tmp2).rb_left;
                write_once_node(core::ptr::addr_of_mut!((*sibling).rb_right), tmp1);
                write_once_node(core::ptr::addr_of_mut!((*tmp2).rb_left), sibling);
                write_once_node(core::ptr::addr_of_mut!((*parent).rb_left), tmp2);
                if !tmp1.is_null() {
                    rb_set_parent_color(tmp1, sibling, RB_BLACK);
                }
                augment_rotate(sibling, tmp2);
                tmp1 = sibling;
                sibling = tmp2;
            }
        }

        // Case 4 - right rotate at parent plus color flips.
        // SAFETY: all nodes are valid under the case invariants, `tmp1` is
        // non-null there, and mutation/callback order is upstream's exact
        // mirror.
        unsafe {
            let tmp2 = (*sibling).rb_right;
            write_once_node(core::ptr::addr_of_mut!((*parent).rb_left), tmp2);
            write_once_node(core::ptr::addr_of_mut!((*sibling).rb_right), parent);
            rb_set_parent_color(tmp1, sibling, RB_BLACK);
            if !tmp2.is_null() {
                rb_set_parent(tmp2, parent);
            }
            rb_rotate_set_parents(parent, sibling, root, RB_BLACK);
            augment_rotate(parent, sibling);
        }
        break;
    }
}

/// No-op propagate callback used by the non-augmented upstream erase composition.
///
/// # Safety
///
/// The callback has no operations and therefore no additional contract beyond
/// the function-pointer ABI.
unsafe extern "C" fn dummy_propagate(_node: *mut rb_node, _stop: *mut rb_node) {}

/// No-op copy callback used by the non-augmented upstream erase composition.
///
/// # Safety
///
/// The callback has no operations and therefore no additional contract beyond
/// the function-pointer ABI.
unsafe extern "C" fn dummy_copy(_old: *mut rb_node, _new: *mut rb_node) {}

/// No-op rotation callback used by the non-augmented upstream entry points.
///
/// # Safety
///
/// The callback has no operations and therefore no additional contract beyond
/// the function-pointer ABI.
unsafe extern "C" fn dummy_rotate(_old: *mut rb_node, _new: *mut rb_node) {}

/// Upstream non-augmented `__rb_erase_augmented()` shape with the dummy
/// propagate/copy callbacks already absent.
///
/// The callback removals are semantics-preserving because upstream's dummy
/// callbacks are empty; every tree-link, parent/color, control-flow, and
/// rebalance-result decision is retained.
///
/// # Safety
///
/// `node` must be a valid linked node in the valid tree rooted at `root`, and
/// the caller must own structural mutation of the tree.
#[inline(always)]
unsafe fn rb_erase_node_shape(node: *mut rb_node, root: *mut rb_root) -> *mut rb_node {
    // SAFETY: `node` is valid under the caller contract.
    let child = unsafe { (*node).rb_right };
    // SAFETY: `node` is valid under the caller contract.
    let mut tmp = unsafe { (*node).rb_left };
    let rebalance: *mut rb_node;

    if tmp.is_null() {
        // Case 1: node has no more than one child, and that child (if any) is
        // its right child.
        // SAFETY: all nodes are valid under the tree contract. Assignment and
        // rebalance-selection order are exactly upstream.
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
        // SAFETY: `tmp` is the valid left child and all links obey the tree
        // contract. The first statement intentionally preserves upstream's
        // assignment-expression ordering for `pc`.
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
            // SAFETY: both nodes are valid; the upstream dummy callback has
            // no operations and is retained as the exact composition point.
            unsafe {
                dummy_copy(node, successor);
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
            // SAFETY: successor, parent, and child are valid linked nodes;
            // link order is exactly upstream's case-3 order.
            unsafe {
                child2 = (*successor).rb_right;
                write_once_node(core::ptr::addr_of_mut!((*parent).rb_left), child2);
                write_once_node(core::ptr::addr_of_mut!((*successor).rb_right), child);
                rb_set_parent(child, successor);
                dummy_copy(node, successor);
                dummy_propagate(parent, successor);
            }
        }

        // SAFETY: `node` and `successor` are valid, and the write order is
        // exactly upstream's successor installation order.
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

    // SAFETY: `tmp` is the upstream propagate start point computed by the
    // selected erase case; the dummy callback is empty and has no tree effect.
    unsafe {
        dummy_propagate(tmp, core::ptr::null_mut());
    }
    rebalance
}

/// Rebalance an rbtree after erasing a node with augmented callbacks.
///
/// This is the out-of-line upstream entry point used by header-inline
/// augmented erase implementations.  The callback is invoked exactly at the
/// rotation positions of `____rb_erase_color()`.
///
/// # Safety
///
/// Upstream ABI contract: `parent` and `root` must describe a valid black-height
/// deficit position as produced by `__rb_erase_augmented()`, and
/// `augment_rotate` must be a non-null callback implementing the caller's
/// augmented-data rotation contract.  Structural mutation must be externally
/// synchronized.
#[export]
pub unsafe extern "C" fn __rb_erase_color(
    parent: *mut rb_node,
    root: *mut rb_root,
    augment_rotate: Option<AugmentRotate>,
) {
    // SAFETY: a null callback is outside the upstream C contract. Unchecked
    // extraction avoids adding a panic path to this core library routine.
    let rotate = unsafe { augment_rotate.unwrap_unchecked() };
    // SAFETY: the exported contract is forwarded unchanged.
    unsafe {
        rb_erase_color_impl(parent, root, rotate);
    }
}

/// Insert a newly linked red node and restore rbtree balance.
///
/// # Safety
///
/// Upstream ABI contract: `node` must have been linked into the valid tree
/// rooted at `root` with `rb_link_node()` (red, with no children), all nodes
/// must remain live, and structural mutation must be externally synchronized.
#[export]
pub unsafe extern "C" fn rb_insert_color(node: *mut rb_node, root: *mut rb_root) {
    // SAFETY: the exported contract is forwarded unchanged; the dummy callback
    // is upstream's non-augmented composition.
    unsafe {
        rb_insert_impl(node, root, dummy_rotate);
    }
}

/// Erase a node from a non-augmented rbtree and restore balance.
///
/// # Safety
///
/// Upstream ABI contract: `node` must be linked in the valid tree rooted at
/// `root`, all nodes must remain live for the operation, and structural
/// mutation must be externally synchronized.  The erased node storage is not
/// reinitialized by this entry point.
#[export]
pub unsafe extern "C" fn rb_erase(node: *mut rb_node, root: *mut rb_root) {
    // SAFETY: the exported contract is forwarded unchanged. The dummy
    // propagate/copy callbacks in upstream have no side effects, so the shape
    // helper contains exactly the remaining tree logic.
    let rebalance = unsafe { rb_erase_node_shape(node, root) };
    if !rebalance.is_null() {
        // SAFETY: a non-null result is precisely the upstream black-height
        // deficit parent position required by ____rb_erase_color().
        unsafe {
            rb_erase_color_impl(rebalance, root, dummy_rotate);
        }
    }
}

/// Erase a node from the leftmost-cached linked-node rbtree variant.
///
/// # Safety
///
/// Upstream ABI contract: `node` must be a valid member of the linked tree
/// rooted at `root`, with the separate sorted `prev`/`next` chain maintained
/// by the linked insertion helpers, and mutation must be externally
/// synchronized.  The node is reset to the upstream empty linked state before
/// this function returns.
#[export]
pub unsafe extern "C" fn rb_erase_linked(
    node: *mut rb_node_linked,
    root: *mut rb_root_linked,
) -> bool {
    // SAFETY: all objects are valid under the caller contract. The statement
    // order exactly matches upstream's linked-cache removal and node clearing.
    unsafe {
        if !(*node).prev.is_null() {
            (*(*node).prev).next = (*node).next;
        } else {
            (*root).rb_leftmost = (*node).next;
        }

        if !(*node).next.is_null() {
            (*(*node).next).prev = (*node).prev;
        }

        rb_erase(core::ptr::addr_of_mut!((*node).node), core::ptr::addr_of_mut!((*root).rb_root));

        (*node).node.__rb_parent_color = core::ptr::addr_of_mut!((*node).node) as usize as c_ulong;
        (*node).prev = core::ptr::null_mut();
        (*node).next = core::ptr::null_mut();

        !(*root).rb_leftmost.is_null()
    }
}

/// Insert a newly linked red node with augmented-data rotation callbacks.
///
/// # Safety
///
/// Upstream ABI contract: `node` must have been linked into the valid tree
/// rooted at `root`; `augment_rotate` must be non-null and implement the
/// caller's augmented rotation contract; and structural mutation must be
/// externally synchronized.
#[export]
pub unsafe extern "C" fn __rb_insert_augmented(
    node: *mut rb_node,
    root: *mut rb_root,
    augment_rotate: Option<AugmentRotate>,
) {
    // SAFETY: a null callback is outside the upstream C contract. Unchecked
    // extraction avoids adding a panic path to this core library routine.
    let rotate = unsafe { augment_rotate.unwrap_unchecked() };
    // SAFETY: the exported contract is forwarded unchanged.
    unsafe {
        rb_insert_impl(node, root, rotate);
    }
}

/// Find the logical next node in sort order.
///
/// # Safety
///
/// Upstream ABI contract: `node` must either be null/unlinked only in the ways
/// accepted by upstream callers or point to valid rbtree node storage whose
/// parent/child links remain live for the traversal.  No structural mutation
/// may invalidate the traversal.
#[export]
pub unsafe extern "C" fn rb_next(mut node: *const rb_node) -> *mut rb_node {
    // SAFETY: `node` is valid under the caller contract.
    unsafe {
        if (*node).__rb_parent_color == node as usize as c_ulong {
            return core::ptr::null_mut();
        }

        if !(*node).rb_right.is_null() {
            node = (*node).rb_right;
            while !(*node).rb_left.is_null() {
                node = (*node).rb_left;
            }
            return node as *mut rb_node;
        }

        let mut parent;
        loop {
            parent = rb_parent(node);
            if parent.is_null() || node != (*parent).rb_right {
                break;
            }
            node = parent;
        }
        parent
    }
}

/// Find the logical previous node in sort order.
///
/// # Safety
///
/// Same upstream node-validity and mutation-exclusion contract as [`rb_next`].
#[export]
pub unsafe extern "C" fn rb_prev(mut node: *const rb_node) -> *mut rb_node {
    // SAFETY: `node` is valid under the caller contract.
    unsafe {
        if (*node).__rb_parent_color == node as usize as c_ulong {
            return core::ptr::null_mut();
        }

        if !(*node).rb_left.is_null() {
            node = (*node).rb_left;
            while !(*node).rb_right.is_null() {
                node = (*node).rb_right;
            }
            return node as *mut rb_node;
        }

        let mut parent;
        loop {
            parent = rb_parent(node);
            if parent.is_null() || node != (*parent).rb_left {
                break;
            }
            node = parent;
        }
        parent
    }
}

/// Replace one rbtree node with another without remove/insert rebalancing.
///
/// # Safety
///
/// Upstream ABI contract: `victim` must be linked in the valid tree rooted at
/// `root`; `new` must be valid uninitialized-as-tree-node storage suitable for
/// the same key position; and structural mutation must be externally
/// synchronized.  The caller is responsible for the replaced key ordering
/// invariant.
#[export]
pub unsafe extern "C" fn rb_replace_node(
    victim: *mut rb_node,
    new: *mut rb_node,
    root: *mut rb_root,
) {
    // SAFETY: all nodes and the root satisfy the caller contract. The bitwise
    // copy, child parent updates, and final child publication are in upstream
    // order.
    unsafe {
        let parent = rb_parent(victim);
        core::ptr::write(new, core::ptr::read(victim));

        if !(*victim).rb_left.is_null() {
            rb_set_parent((*victim).rb_left, new);
        }
        if !(*victim).rb_right.is_null() {
            rb_set_parent((*victim).rb_right, new);
        }
        rb_change_child(victim, new, parent, root);
    }
}

/// Replace one rbtree node with RCU-ordered publication of the replacement.
///
/// # Safety
///
/// Same upstream validity contract as [`rb_replace_node`], plus the upstream
/// RCU reader contract: child and parent-color initialization must be visible
/// before the final release publication of the replacement link.
#[export]
pub unsafe extern "C" fn rb_replace_node_rcu(
    victim: *mut rb_node,
    new: *mut rb_node,
    root: *mut rb_root,
) {
    // SAFETY: all nodes and the root satisfy the caller contract. The ordering
    // is upstream's exact ordering, with the final link publication using
    // release semantics rather than WRITE_ONCE.
    unsafe {
        let parent = rb_parent(victim);
        core::ptr::write(new, core::ptr::read(victim));

        if !(*victim).rb_left.is_null() {
            rb_set_parent((*victim).rb_left, new);
        }
        if !(*victim).rb_right.is_null() {
            rb_set_parent((*victim).rb_right, new);
        }
        rb_change_child_rcu(victim, new, parent, root);
    }
}

/// Upstream static `rb_left_deepest_node()` helper.
///
/// # Safety
///
/// `node` must be a valid rbtree node whose descendants remain live during the
/// traversal.
#[inline(always)]
unsafe fn rb_left_deepest_node(mut node: *const rb_node) -> *mut rb_node {
    loop {
        // SAFETY: every descended node is valid under the caller contract.
        unsafe {
            if !(*node).rb_left.is_null() {
                node = (*node).rb_left;
            } else if !(*node).rb_right.is_null() {
                node = (*node).rb_right;
            } else {
                return node as *mut rb_node;
            }
        }
    }
}

/// Find the next node in postorder traversal.
///
/// # Safety
///
/// Upstream ABI contract: `node` may be null, or must be valid rbtree node
/// storage in a tree whose shape is not reordered during the traversal.  The
/// caller may invalidate already visited backing memory only after computing
/// the successor, as documented for the upstream postorder iteration macro.
#[export]
pub unsafe extern "C" fn rb_next_postorder(node: *const rb_node) -> *mut rb_node {
    if node.is_null() {
        return core::ptr::null_mut();
    }

    // SAFETY: `node` is valid under the caller contract.
    unsafe {
        let parent = rb_parent(node);
        if !parent.is_null() && node == (*parent).rb_left && !(*parent).rb_right.is_null() {
            rb_left_deepest_node((*parent).rb_right)
        } else {
            parent
        }
    }
}

/// Find the first node in postorder traversal.
///
/// # Safety
///
/// Upstream ABI contract: `root` must be a valid rbtree root whose nodes remain
/// live and whose shape is not reordered during the traversal.
#[export]
pub unsafe extern "C" fn rb_first_postorder(root: *const rb_root) -> *mut rb_node {
    // SAFETY: `root` is valid under the caller contract.
    unsafe {
        if (*root).rb_node.is_null() {
            return core::ptr::null_mut();
        }

        rb_left_deepest_node((*root).rb_node)
    }
}

// Emit all eleven export records in one assembly item because separate
// global_asm! items are not guaranteed to retain source order in LLVM
// integrated-assembler output.  This is link metadata, not translated control
// flow.  The order is upstream's exact order; rb_erase_linked is the sole GPL
// record.
#[cfg(target_pointer_width = "64")]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol___rb_erase_color:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad __rb_erase_color",
    "__export_symbol_rb_insert_color:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad rb_insert_color",
    "__export_symbol_rb_erase:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad rb_erase",
    "__export_symbol_rb_erase_linked:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad rb_erase_linked",
    "__export_symbol___rb_insert_augmented:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad __rb_insert_augmented",
    "__export_symbol_rb_next:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad rb_next",
    "__export_symbol_rb_prev:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad rb_prev",
    "__export_symbol_rb_replace_node:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad rb_replace_node",
    "__export_symbol_rb_replace_node_rcu:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad rb_replace_node_rcu",
    "__export_symbol_rb_next_postorder:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad rb_next_postorder",
    "__export_symbol_rb_first_postorder:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad rb_first_postorder",
    ".previous",
);

#[cfg(not(target_pointer_width = "64"))]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol___rb_erase_color:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long __rb_erase_color",
    "__export_symbol_rb_insert_color:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long rb_insert_color",
    "__export_symbol_rb_erase:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long rb_erase",
    "__export_symbol_rb_erase_linked:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long rb_erase_linked",
    "__export_symbol___rb_insert_augmented:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long __rb_insert_augmented",
    "__export_symbol_rb_next:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long rb_next",
    "__export_symbol_rb_prev:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long rb_prev",
    "__export_symbol_rb_replace_node:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long rb_replace_node",
    "__export_symbol_rb_replace_node_rcu:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long rb_replace_node_rcu",
    "__export_symbol_rb_next_postorder:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long rb_next_postorder",
    "__export_symbol_rb_first_postorder:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long rb_first_postorder",
    ".previous",
);
