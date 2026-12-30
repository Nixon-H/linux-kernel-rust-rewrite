// SPDX-License-Identifier: GPL-2.0-only
//! Genuine source-level Rust port of Linux 7.3.7 `mm/interval_tree.c`.
//!
//! This is the mm-specific expansion of `INTERVAL_TREE_DEFINE()` for the two
//! reverse-mapping interval trees: file-backed `vm_area_struct` nodes in
//! `address_space->i_mmap` and anonymous `anon_vma_chain` nodes in
//! `anon_vma->rb_root`.  It preserves the upstream augmented-rbtree state
//! machine rather than substituting a generic container: insertion updates
//! max-last values during descent, cached-leftmost publication happens before
//! augmented insertion, erase uses the exact three-case successor algorithm
//! with copy/propagate callbacks at upstream positions, and rotation receives
//! the exact `(old, new)` augmented callback.
//!
//! The validated configuration is x86-64 with 4 KiB pages, `CONFIG_MMU=y`,
//! and `CONFIG_DEBUG_VM_RB` unset.  Consequently `VM_WARN_ON_ONCE_VMA()` and
//! the debug-only cached-endpoint verifier are compiled out exactly as in the
//! oracle.  `anon_vma` and `anon_vma_chain` are opaque zero-sized bindgen
//! types at the exported ABI edge, so this unit carries explicit `repr(C)`
//! layout mirrors with compile-time offset assertions; the mirrors are used
//! only after casting the exact opaque ABI pointer types.  The execution
//! boundary remains the three upstream rbtree externs (`__rb_erase_color`,
//! `__rb_insert_augmented`, and `rb_next`), all already genuine in the current
//! migration tree.  No `rust_helper_*` interface is introduced.

use kernel::bindings::{
    self, address_space, anon_vma, anon_vma_chain, rb_node, rb_root, rb_root_cached,
    vm_area_struct,
};
use kernel::ffi::c_ulong;
use kernel::prelude::*;

type AugmentRotate = unsafe extern "C" fn(old: *mut rb_node, new: *mut rb_node);
type AugmentCopy = unsafe extern "C" fn(old: *mut rb_node, new: *mut rb_node);
type AugmentPropagate = unsafe extern "C" fn(rb: *mut rb_node, stop: *mut rb_node);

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
const PAGE_SHIFT_ACTIVE: u32 = 12;

const _: () = assert!(bindings::PAGE_SHIFT == PAGE_SHIFT_ACTIVE);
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
const _: () = assert!(core::mem::size_of::<c_ulong>() == 8);

// Active VMA/address-space offsets, also visible in the oracle machine code.
const _: () = assert!(core::mem::offset_of!(vm_area_struct, vm_pgoff) == 0x50);
const _: () = assert!(core::mem::offset_of!(vm_area_struct, __vm_anon_pgoff_lo) == 0x2c);
const _: () = assert!(core::mem::offset_of!(vm_area_struct, __vm_anon_pgoff_hi) == 0x84);
const _: () = assert!(core::mem::offset_of!(vm_area_struct, shared) == 0x88);
const _: () = assert!(
    core::mem::offset_of!(bindings::vm_area_struct__bindgen_ty_3, rb) == 0
);
const _: () = assert!(
    core::mem::offset_of!(bindings::vm_area_struct__bindgen_ty_3, rb_subtree_last) == 24
);
const _: () = assert!(core::mem::offset_of!(address_space, i_mmap) == 0x40);
const _: () = assert!(core::mem::align_of::<vm_area_struct>() == 64);
const _: () = assert!(core::mem::align_of::<address_space>() == 8);

/// Exact active layout of `struct anon_vma_chain` with `CONFIG_DEBUG_VM_RB`
/// unset.  The bindgen type is intentionally opaque/incomplete; exported
/// functions retain that exact ABI type and cast internally to this mirror.
#[repr(C)]
struct AnonVmaChainLayout {
    vma: *mut vm_area_struct,
    anon_vma: *mut anon_vma,
    same_vma: bindings::list_head,
    rb: rb_node,
    rb_subtree_last: c_ulong,
}

/// Exact active layout of `struct anon_vma` through its cached rb root.
/// Trailing allocation size is not part of this unit's access surface.
#[repr(C)]
struct AnonVmaLayout {
    root: *mut anon_vma,
    rwsem: bindings::rw_semaphore,
    refcount: bindings::atomic_t,
    num_children: c_ulong,
    num_active_vmas: c_ulong,
    parent: *mut anon_vma,
    rb_root: rb_root_cached,
}

const _: () = assert!(core::mem::size_of::<bindings::list_head>() == 16);
const _: () = assert!(core::mem::size_of::<bindings::rw_semaphore>() == 32);
const _: () = assert!(core::mem::align_of::<AnonVmaChainLayout>() == 8);
const _: () = assert!(core::mem::size_of::<AnonVmaChainLayout>() == 64);
const _: () = assert!(core::mem::offset_of!(AnonVmaChainLayout, vma) == 0);
const _: () = assert!(core::mem::offset_of!(AnonVmaChainLayout, anon_vma) == 8);
const _: () = assert!(core::mem::offset_of!(AnonVmaChainLayout, same_vma) == 16);
const _: () = assert!(core::mem::offset_of!(AnonVmaChainLayout, rb) == 0x20);
const _: () = assert!(core::mem::offset_of!(AnonVmaChainLayout, rb_subtree_last) == 0x38);
const _: () = assert!(core::mem::align_of::<AnonVmaLayout>() == 8);
const _: () = assert!(core::mem::size_of::<AnonVmaLayout>() == 88);
const _: () = assert!(core::mem::offset_of!(AnonVmaLayout, root) == 0);
const _: () = assert!(core::mem::offset_of!(AnonVmaLayout, rwsem) == 8);
const _: () = assert!(core::mem::offset_of!(AnonVmaLayout, refcount) == 40);
const _: () = assert!(core::mem::offset_of!(AnonVmaLayout, num_children) == 48);
const _: () = assert!(core::mem::offset_of!(AnonVmaLayout, num_active_vmas) == 56);
const _: () = assert!(core::mem::offset_of!(AnonVmaLayout, parent) == 64);
const _: () = assert!(core::mem::offset_of!(AnonVmaLayout, rb_root) == 0x48);

/// Upstream `rb_entry(rb, struct vm_area_struct, shared.rb)` composition.
///
/// # Safety
///
/// The input must be the embedded rb node pointer whenever the result is
/// dereferenced.  This function only performs the upstream offset arithmetic.
#[inline(always)]
fn vma_from_rb(rb: *mut rb_node) -> *mut vm_area_struct {
    (rb as usize).wrapping_sub(core::mem::offset_of!(vm_area_struct, shared))
        as *mut vm_area_struct
}

/// Upstream `rb_entry(rb, struct anon_vma_chain, rb)` composition.
///
/// # Safety
///
/// Same embedded-node contract as [`vma_from_rb`].
#[inline(always)]
fn avc_from_rb(rb: *mut rb_node) -> *mut AnonVmaChainLayout {
    (rb as usize).wrapping_sub(core::mem::offset_of!(AnonVmaChainLayout, rb))
        as *mut AnonVmaChainLayout
}

/// Upstream `rb_parent()` masking operation.
///
/// # Safety
///
/// `rb` must be a valid readable rbtree node for the duration of the access.
#[inline(always)]
unsafe fn rb_parent(rb: *const rb_node) -> *mut rb_node {
    // SAFETY: caller supplies a valid node.  This is upstream's exact mask of
    // the low color bits in the parent/color word.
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

/// Upstream `rb_is_black()` for a raw parent/color word.
#[inline(always)]
fn rb_pc_is_black(pc: c_ulong) -> bool {
    rb_color_from_pc(pc) == RB_BLACK
}

/// Upstream `rb_set_parent()`.
///
/// # Safety
///
/// `rb` must be valid for writing and `p` must satisfy the caller's tree-link
/// contract.
#[inline(always)]
unsafe fn rb_set_parent(rb: *mut rb_node, p: *mut rb_node) {
    // SAFETY: caller supplies valid node storage.  This is upstream's exact
    // color extraction plus parent/color unsigned-word addition.
    unsafe {
        let color = rb_color_from_pc((*rb).__rb_parent_color);
        (*rb).__rb_parent_color = color.wrapping_add(p as usize as c_ulong);
    }
}

/// Upstream `rb_set_parent_color()`.
///
/// # Safety
///
/// `rb` must be valid for writing and `(p, color)` must be the state required
/// by the erase algorithm.
#[inline(always)]
unsafe fn rb_set_parent_color(rb: *mut rb_node, p: *mut rb_node, color: c_ulong) {
    // SAFETY: valid node/link state is the caller's contract.  wrapping_add is
    // the C unsigned-long arithmetic domain.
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
    // SAFETY: caller supplies a valid aligned slot.  A volatile single-copy
    // pointer store is upstream WRITE_ONCE() on this word.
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

/// Upstream `vma_pages()` in the active 4 KiB-page configuration.
///
/// # Safety
///
/// `vma` must be valid readable VMA storage.
#[inline(always)]
unsafe fn vma_pages(vma: *const vm_area_struct) -> c_ulong {
    // SAFETY: valid VMA storage is the caller contract.  The anonymous union
    // projection places vm_start/vm_end at the beginning of the VMA; unsigned
    // wrapping subtraction is upstream's unsigned-long machine domain.
    unsafe {
        let start = (*vma).__bindgen_anon_1.__bindgen_anon_1.vm_start;
        let end = (*vma).__bindgen_anon_1.__bindgen_anon_1.vm_end;
        end.wrapping_sub(start) >> PAGE_SHIFT_ACTIVE
    }
}

/// Upstream `vma_start_pgoff()` projection.
///
/// # Safety
///
/// `vma` must be valid readable VMA storage.
#[inline(always)]
unsafe fn vma_start_pgoff(vma: *const vm_area_struct) -> c_ulong {
    // SAFETY: valid VMA storage is the caller contract.
    unsafe { (*vma).vm_pgoff }
}

/// Exact oracle-local `vma_last_pgoff()` helper.
///
/// # Safety
///
/// `vma` must be valid readable VMA storage whose upstream inclusive-end
/// computation is meaningful.
#[inline(never)]
#[export_name = "vma_last_pgoff"]
unsafe extern "C" fn vma_last_pgoff_outlined(vma: *const vm_area_struct) -> c_ulong {
    // SAFETY: forwarded upstream VMA contract.  vma_end_pgoff() is
    // start+pages and vma_last_pgoff() subtracts one in unsigned arithmetic.
    unsafe { vma_start_pgoff(vma).wrapping_add(vma_pages(vma)).wrapping_sub(1) }
}

/// Rust-callable spelling of the exact outlined helper.
///
/// # Safety
///
/// Same contract as `vma_last_pgoff_outlined`.
#[inline(always)]
unsafe fn vma_last_pgoff(vma: *const vm_area_struct) -> c_ulong {
    // SAFETY: forwarded unchanged.
    unsafe { vma_last_pgoff_outlined(vma) }
}

/// Upstream `vma_start_anon_pgoff()` for the active 64-bit split-word layout.
///
/// # Safety
///
/// `vma` must be valid readable VMA storage.
#[inline(always)]
unsafe fn vma_start_anon_pgoff(vma: *const vm_area_struct) -> c_ulong {
    // SAFETY: valid VMA storage is the caller contract.  C accumulates the hi
    // word in pgoff_t, shifts it into the upper half, then adds the low word.
    unsafe {
        ((*vma).__vm_anon_pgoff_hi as c_ulong)
            .wrapping_shl(32)
            .wrapping_add((*vma).__vm_anon_pgoff_lo as c_ulong)
    }
}

/// Upstream `vma_last_anon_pgoff()`.
///
/// # Safety
///
/// `vma` must be valid readable VMA storage.
#[inline(always)]
unsafe fn vma_last_anon_pgoff(vma: *const vm_area_struct) -> c_ulong {
    // SAFETY: valid VMA storage is the caller contract.
    unsafe {
        vma_start_anon_pgoff(vma)
            .wrapping_add(vma_pages(vma))
            .wrapping_sub(1)
    }
}

/// Upstream `avc_start_pgoff()` helper.
///
/// # Safety
///
/// `avc` must be valid anon-vma-chain storage with a valid `vma` pointer.
#[inline(always)]
unsafe fn avc_start_pgoff(avc: *const AnonVmaChainLayout) -> c_ulong {
    // SAFETY: both objects are valid under the upstream chain contract.
    unsafe { vma_start_anon_pgoff((*avc).vma) }
}

/// Upstream `avc_last_pgoff()` helper.
///
/// # Safety
///
/// `avc` must be valid anon-vma-chain storage with a valid `vma` pointer.
#[inline(always)]
unsafe fn avc_last_pgoff(avc: *const AnonVmaChainLayout) -> c_ulong {
    // SAFETY: both objects are valid under the upstream chain contract.
    unsafe { vma_last_anon_pgoff((*avc).vma) }
}

/// Exact expansion of upstream `__mapping_rmap_tree_augment_compute_max()`.
///
/// Returns true only when `exit_early` is true and the stored maximum equals
/// the recomputed maximum; that is the propagation stop condition.
///
/// # Safety
///
/// `node` must be valid VMA storage whose rbtree children, when non-null,
/// contain valid augmented values.
#[inline(never)]
#[export_name = "__mapping_rmap_tree_augment_compute_max"]
unsafe extern "C" fn mapping_compute_max(
    node: *mut vm_area_struct,
    exit_early: bool,
) -> bool {
    // SAFETY: node/children validity is upstream's augmented-tree contract.
    unsafe {
        let mut max = vma_last_pgoff(node);

        if !(*node).shared.rb.rb_left.is_null() {
            let child = vma_from_rb((*node).shared.rb.rb_left);
            if (*child).shared.rb_subtree_last > max {
                max = (*child).shared.rb_subtree_last;
            }
        }
        if !(*node).shared.rb.rb_right.is_null() {
            let child = vma_from_rb((*node).shared.rb.rb_right);
            if (*child).shared.rb_subtree_last > max {
                max = (*child).shared.rb_subtree_last;
            }
        }
        if exit_early && (*node).shared.rb_subtree_last == max {
            return true;
        }
        (*node).shared.rb_subtree_last = max;
        false
    }
}

/// Exact expansion of upstream `__mapping_rmap_tree_augment_propagate()`.
///
/// # Safety
///
/// `rb` and every ancestor until `stop`/null must be valid linked rbtree nodes
/// embedded in VMAs.  The augmented child values must be valid for the current
/// partially updated tree shape.
#[inline(never)]
#[export_name = "__mapping_rmap_tree_augment_propagate"]
unsafe extern "C" fn mapping_augment_propagate(
    mut rb: *mut rb_node,
    stop: *mut rb_node,
) {
    while rb != stop {
        // SAFETY: the callback contract supplies valid embedded VMA nodes
        // along the parent chain.
        unsafe {
            let node = vma_from_rb(rb);
            if mapping_compute_max(node, true) {
                break;
            }
            rb = rb_parent(core::ptr::addr_of!((*node).shared.rb));
        }
    }
}

/// Exact expansion of upstream `__mapping_rmap_tree_augment_copy()`.
///
/// # Safety
///
/// Both rbtree nodes must be embedded in valid VMA storage.
#[inline(never)]
#[export_name = "__mapping_rmap_tree_augment_copy"]
unsafe extern "C" fn mapping_augment_copy(rb_old: *mut rb_node, rb_new: *mut rb_node) {
    // SAFETY: both nodes are valid under the augmented erase contract.
    unsafe {
        let old = vma_from_rb(rb_old);
        let new = vma_from_rb(rb_new);
        (*new).shared.rb_subtree_last = (*old).shared.rb_subtree_last;
    }
}

/// Exact expansion of upstream `__mapping_rmap_tree_augment_rotate()`.
///
/// # Safety
///
/// Both nodes must be valid participants in an rbtree rotation; `old` must
/// already have its post-rotation child links installed.
#[inline(never)]
#[export_name = "__mapping_rmap_tree_augment_rotate"]
unsafe extern "C" fn mapping_augment_rotate(rb_old: *mut rb_node, rb_new: *mut rb_node) {
    // SAFETY: rotation callback contract supplies valid nodes/post-rotation
    // child topology.
    unsafe {
        let old = vma_from_rb(rb_old);
        let new = vma_from_rb(rb_new);
        (*new).shared.rb_subtree_last = (*old).shared.rb_subtree_last;
        mapping_compute_max(old, false);
    }
}

/// Exact expansion of upstream `__anon_rmap_tree_augment_compute_max()`.
///
/// # Safety
///
/// `node` must be valid anon-vma-chain storage whose rbtree children contain
/// valid augmented values.
#[inline(never)]
#[export_name = "__anon_rmap_tree_augment_compute_max"]
unsafe extern "C" fn anon_compute_max(
    node: *mut AnonVmaChainLayout,
    exit_early: bool,
) -> bool {
    // SAFETY: node/children validity is upstream's augmented-tree contract.
    unsafe {
        let mut max = avc_last_pgoff(node);

        if !(*node).rb.rb_left.is_null() {
            let child = avc_from_rb((*node).rb.rb_left);
            if (*child).rb_subtree_last > max {
                max = (*child).rb_subtree_last;
            }
        }
        if !(*node).rb.rb_right.is_null() {
            let child = avc_from_rb((*node).rb.rb_right);
            if (*child).rb_subtree_last > max {
                max = (*child).rb_subtree_last;
            }
        }
        if exit_early && (*node).rb_subtree_last == max {
            return true;
        }
        (*node).rb_subtree_last = max;
        false
    }
}

/// Exact expansion of upstream `__anon_rmap_tree_augment_propagate()`.
///
/// # Safety
///
/// `rb` and every ancestor until `stop`/null must be valid linked rbtree nodes
/// embedded in anon-vma chains.
#[inline(never)]
#[export_name = "__anon_rmap_tree_augment_propagate"]
unsafe extern "C" fn anon_augment_propagate(
    mut rb: *mut rb_node,
    stop: *mut rb_node,
) {
    while rb != stop {
        // SAFETY: callback contract supplies valid embedded chain nodes.
        unsafe {
            let node = avc_from_rb(rb);
            if anon_compute_max(node, true) {
                break;
            }
            rb = rb_parent(core::ptr::addr_of!((*node).rb));
        }
    }
}

/// Exact expansion of upstream `__anon_rmap_tree_augment_copy()`.
///
/// # Safety
///
/// Both rbtree nodes must be embedded in valid anon-vma-chain storage.
#[inline(never)]
#[export_name = "__anon_rmap_tree_augment_copy"]
unsafe extern "C" fn anon_augment_copy(rb_old: *mut rb_node, rb_new: *mut rb_node) {
    // SAFETY: both nodes are valid under the augmented erase contract.
    unsafe {
        let old = avc_from_rb(rb_old);
        let new = avc_from_rb(rb_new);
        (*new).rb_subtree_last = (*old).rb_subtree_last;
    }
}

/// Exact expansion of upstream `__anon_rmap_tree_augment_rotate()`.
///
/// # Safety
///
/// Both nodes must be valid participants in an rbtree rotation; `old` must
/// already have its post-rotation child links installed.
#[inline(never)]
#[export_name = "__anon_rmap_tree_augment_rotate"]
unsafe extern "C" fn anon_augment_rotate(rb_old: *mut rb_node, rb_new: *mut rb_node) {
    // SAFETY: rotation callback contract supplies valid nodes/post-rotation
    // child topology.
    unsafe {
        let old = avc_from_rb(rb_old);
        let new = avc_from_rb(rb_new);
        (*new).rb_subtree_last = (*old).rb_subtree_last;
        anon_compute_max(old, false);
    }
}

/// Exact upstream header-inline `__rb_erase_augmented()` shape, parameterized
/// only by the two concrete augmented callbacks required by each expansion.
///
/// # Safety
///
/// `node` must be linked in the valid augmented tree represented by `root`,
/// structural mutation must be externally serialized, and the callbacks must
/// be the exact concrete augmented callbacks for that tree's node type.  The
/// node storage is not reinitialized; it remains caller-owned erased-node
/// storage as upstream.
#[inline(always)]
unsafe fn rb_erase_augmented_shape(
    node: *mut rb_node,
    root: *mut rb_root,
    augment_copy: AugmentCopy,
    augment_propagate: AugmentPropagate,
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
            } else if rb_pc_is_black(pc) {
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
            // SAFETY: copy occurs exactly before successor installation.
            unsafe {
                augment_copy(node, successor);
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
                augment_copy(node, successor);
                augment_propagate(parent, successor);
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
            } else {
                let successor_black = rb_pc_is_black((*successor).__rb_parent_color);
                if successor_black {
                    rebalance = parent;
                } else {
                    rebalance = core::ptr::null_mut();
                }
            }
            (*successor).__rb_parent_color = pc;
            tmp = successor;
        }
    }

    // SAFETY: `tmp` is the exact propagate-start point computed by the
    // selected erase case; null is the upstream root-stop sentinel.
    unsafe {
        augment_propagate(tmp, core::ptr::null_mut());
    }
    rebalance
}

/// Upstream `rb_erase_augmented()` composition.
///
/// # Safety
///
/// Same contract as [`rb_erase_augmented_shape`], with the exact concrete
/// copy/propagate/rotate callback family for the tree type.
#[inline(always)]
unsafe fn rb_erase_augmented(
    node: *mut rb_node,
    root: *mut rb_root,
    augment_copy: AugmentCopy,
    augment_propagate: AugmentPropagate,
    augment_rotate: AugmentRotate,
) {
    // SAFETY: forwarded unchanged from the caller contract.
    let rebalance = unsafe { rb_erase_augmented_shape(node, root, augment_copy, augment_propagate) };
    if !rebalance.is_null() {
        // SAFETY: non-null rebalance is exactly the black-height deficit
        // parent position required by __rb_erase_color().
        unsafe {
            __rb_erase_color(rebalance, root, Some(augment_rotate));
        }
    }
}

/// Shared exact insertion expansion for the mapping rmap tree.
///
/// # Safety
///
/// `vma` must be valid unlinked VMA storage and `root` a valid cached mapping
/// interval tree; structural mutation must be externally serialized.
#[inline(always)]
unsafe fn mapping_insert_impl(vma: *mut vm_area_struct, root: *mut rb_root_cached) {
    // SAFETY: root/vma are valid under the caller contract.
    let mut link: *mut *mut rb_node =
        unsafe { core::ptr::addr_of_mut!((*root).rb_root.rb_node) };
    let mut rb_parent: *mut rb_node = core::ptr::null_mut();
    // SAFETY: vma is valid readable storage.
    let start = unsafe { vma_start_pgoff(vma) };
    // SAFETY: vma is valid readable storage.
    let last = unsafe { vma_last_pgoff(vma) };
    let mut leftmost = true;

    // SAFETY: every descended link is a valid child slot in the live tree.
    while unsafe { !(*link).is_null() } {
        // SAFETY: the selected child is valid.
        rb_parent = unsafe { *link };
        let parent = vma_from_rb(rb_parent);
        // SAFETY: parent is valid and lies on the insertion path; updating its
        // maximum before linking is exactly upstream's insertion policy.
        unsafe {
            if (*parent).shared.rb_subtree_last < last {
                (*parent).shared.rb_subtree_last = last;
            }
            if start < vma_start_pgoff(parent) {
                link = core::ptr::addr_of_mut!((*parent).shared.rb.rb_left);
            } else {
                link = core::ptr::addr_of_mut!((*parent).shared.rb.rb_right);
                leftmost = false;
            }
        }
    }

    // SAFETY: node/link/parent satisfy the insertion-link contract.  Cache
    // publication and augmented insertion ordering match upstream.
    unsafe {
        (*vma).shared.rb_subtree_last = last;
        rb_link_node(core::ptr::addr_of_mut!((*vma).shared.rb), rb_parent, link);
        if leftmost {
            (*root).rb_leftmost = core::ptr::addr_of_mut!((*vma).shared.rb);
        }
        __rb_insert_augmented(
            core::ptr::addr_of_mut!((*vma).shared.rb),
            core::ptr::addr_of_mut!((*root).rb_root),
            Some(mapping_augment_rotate),
        );
    }
}

/// Shared exact removal expansion for the mapping rmap tree.
///
/// # Safety
///
/// `vma` must be linked in `root` and structural mutation externally serialized.
#[inline(always)]
unsafe fn mapping_remove_impl(vma: *mut vm_area_struct, root: *mut rb_root_cached) {
    // SAFETY: node/root satisfy the caller contract.  rb_next is evaluated
    // before structural erase exactly as upstream's cached helper does.
    unsafe {
        let rb = core::ptr::addr_of_mut!((*vma).shared.rb);
        if (*root).rb_leftmost == rb {
            (*root).rb_leftmost = rb_next(rb);
        }
        rb_erase_augmented(
            rb,
            core::ptr::addr_of_mut!((*root).rb_root),
            mapping_augment_copy,
            mapping_augment_propagate,
            mapping_augment_rotate,
        );
    }
}

/// Exact expansion of upstream `__mapping_rmap_tree_subtree_search()`.
///
/// # Safety
///
/// `node` must be the root of a valid VMA interval subtree satisfying
/// upstream's invariant `start <= node->shared.rb_subtree_last`; endpoints use
/// inclusive unsigned-long semantics.
#[inline(never)]
#[export_name = "__mapping_rmap_tree_subtree_search"]
unsafe extern "C" fn mapping_subtree_search(
    mut node: *mut vm_area_struct,
    start: c_ulong,
    last: c_ulong,
) -> *mut vm_area_struct {
    loop {
        // SAFETY: the node is valid under the upstream loop invariant.  When
        // the current node does not overlap and the left subtree cannot, the
        // invariant guarantees that the required right child exists.
        unsafe {
            if !(*node).shared.rb.rb_left.is_null() {
                let left = vma_from_rb((*node).shared.rb.rb_left);
                if start <= (*left).shared.rb_subtree_last {
                    node = left;
                    continue;
                }
            }
            if vma_start_pgoff(node) <= last {
                if start <= vma_last_pgoff(node) {
                    return node;
                }
                node = vma_from_rb((*node).shared.rb.rb_right);
                continue;
            }
            return core::ptr::null_mut();
        }
    }
}

/// Exact expansion of upstream `__mapping_rmap_tree_iter_first()`.
///
/// # Safety
///
/// `root` must be a valid cached mapping interval tree whose augmented maximum
/// values are consistent.
#[inline(always)]
unsafe fn mapping_iter_first_impl(
    root: *mut rb_root_cached,
    start: c_ulong,
    last: c_ulong,
) -> *mut vm_area_struct {
    // SAFETY: root is valid under the upstream iteration contract.
    unsafe {
        if (*root).rb_root.rb_node.is_null() {
            return core::ptr::null_mut();
        }

        let node = vma_from_rb((*root).rb_root.rb_node);
        if (*node).shared.rb_subtree_last < start {
            return core::ptr::null_mut();
        }

        let leftmost = vma_from_rb((*root).rb_leftmost);
        if vma_start_pgoff(leftmost) > last {
            return core::ptr::null_mut();
        }

        mapping_subtree_search(node, start, last)
    }
}

/// Exact expansion of upstream `__mapping_rmap_tree_iter_next()`.
///
/// # Safety
///
/// `node` must be a valid VMA returned for the same unchanged query/tree, and
/// the tree must not be structurally mutated during iteration.
#[inline(always)]
unsafe fn mapping_iter_next_impl(
    node: *mut vm_area_struct,
    start: c_ulong,
    last: c_ulong,
) -> *mut vm_area_struct {
    // SAFETY: node is valid under the exported iteration contract.
    unsafe {
        let mut node = node;
        let mut rb = (*node).shared.rb.rb_right;
        let mut prev: *mut rb_node;

        loop {
            // First, search the right subtree if suitable.
            if !rb.is_null() {
                let right = vma_from_rb(rb);
                if start <= (*right).shared.rb_subtree_last {
                    return mapping_subtree_search(right, start, last);
                }
            }

            // Move up the tree until we come from a node's left child.  The
            // inner loop is upstream's do/while: its body always executes at
            // least once for each outer iteration.
            loop {
                rb = rb_parent(core::ptr::addr_of!((*node).shared.rb));
                if rb.is_null() {
                    return core::ptr::null_mut();
                }
                prev = core::ptr::addr_of_mut!((*node).shared.rb);
                node = vma_from_rb(rb);
                rb = (*node).shared.rb.rb_right;
                if prev != rb {
                    break;
                }
            }

            // Check whether the node intersects [start,last].
            if last < vma_start_pgoff(node) {
                return core::ptr::null_mut();
            } else if start <= vma_last_pgoff(node) {
                return node;
            }
        }
    }
}

/// Shared exact insertion expansion for the anonymous rmap tree.
///
/// # Safety
///
/// `avc` must be valid unlinked anon-vma-chain storage and `root` a valid
/// cached anonymous interval tree; structural mutation must be serialized.
#[inline(always)]
unsafe fn anon_insert_impl(avc: *mut AnonVmaChainLayout, root: *mut rb_root_cached) {
    // SAFETY: root/avc are valid under the caller contract.
    let mut link: *mut *mut rb_node =
        unsafe { core::ptr::addr_of_mut!((*root).rb_root.rb_node) };
    let mut rb_parent: *mut rb_node = core::ptr::null_mut();
    // SAFETY: avc and its vma are valid readable storage.
    let start = unsafe { avc_start_pgoff(avc) };
    // SAFETY: avc and its vma are valid readable storage.
    let last = unsafe { avc_last_pgoff(avc) };
    let mut leftmost = true;

    // SAFETY: every descended link is a valid child slot in the live tree.
    while unsafe { !(*link).is_null() } {
        // SAFETY: the selected child is valid.
        rb_parent = unsafe { *link };
        let parent = avc_from_rb(rb_parent);
        // SAFETY: parent is valid and lies on the insertion path.
        unsafe {
            if (*parent).rb_subtree_last < last {
                (*parent).rb_subtree_last = last;
            }
            if start < avc_start_pgoff(parent) {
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
        (*avc).rb_subtree_last = last;
        rb_link_node(core::ptr::addr_of_mut!((*avc).rb), rb_parent, link);
        if leftmost {
            (*root).rb_leftmost = core::ptr::addr_of_mut!((*avc).rb);
        }
        __rb_insert_augmented(
            core::ptr::addr_of_mut!((*avc).rb),
            core::ptr::addr_of_mut!((*root).rb_root),
            Some(anon_augment_rotate),
        );
    }
}

/// Shared exact removal expansion for the anonymous rmap tree.
///
/// # Safety
///
/// `avc` must be linked in `root` and structural mutation externally serialized.
#[inline(always)]
unsafe fn anon_remove_impl(avc: *mut AnonVmaChainLayout, root: *mut rb_root_cached) {
    // SAFETY: node/root satisfy the caller contract.  rb_next is evaluated
    // before structural erase exactly as upstream's cached helper does.
    unsafe {
        let rb = core::ptr::addr_of_mut!((*avc).rb);
        if (*root).rb_leftmost == rb {
            (*root).rb_leftmost = rb_next(rb);
        }
        rb_erase_augmented(
            rb,
            core::ptr::addr_of_mut!((*root).rb_root),
            anon_augment_copy,
            anon_augment_propagate,
            anon_augment_rotate,
        );
    }
}

/// Exact expansion of upstream `__anon_rmap_tree_subtree_search()`.
///
/// # Safety
///
/// `node` must be the root of a valid anon-chain interval subtree satisfying
/// upstream's invariant `start <= node->rb_subtree_last`.
#[inline(never)]
#[export_name = "__anon_rmap_tree_subtree_search"]
unsafe extern "C" fn anon_subtree_search(
    mut node: *mut AnonVmaChainLayout,
    start: c_ulong,
    last: c_ulong,
) -> *mut AnonVmaChainLayout {
    loop {
        // SAFETY: node/children satisfy the upstream search invariant.
        unsafe {
            if !(*node).rb.rb_left.is_null() {
                let left = avc_from_rb((*node).rb.rb_left);
                if start <= (*left).rb_subtree_last {
                    node = left;
                    continue;
                }
            }
            if avc_start_pgoff(node) <= last {
                if start <= avc_last_pgoff(node) {
                    return node;
                }
                node = avc_from_rb((*node).rb.rb_right);
                continue;
            }
            return core::ptr::null_mut();
        }
    }
}

/// Exact expansion of upstream `__anon_rmap_tree_iter_first()`.
///
/// # Safety
///
/// `root` must be a valid cached anonymous interval tree.
#[inline(always)]
unsafe fn anon_iter_first_impl(
    root: *mut rb_root_cached,
    start: c_ulong,
    last: c_ulong,
) -> *mut AnonVmaChainLayout {
    // SAFETY: root is valid under the upstream iteration contract.
    unsafe {
        if (*root).rb_root.rb_node.is_null() {
            return core::ptr::null_mut();
        }

        let node = avc_from_rb((*root).rb_root.rb_node);
        if (*node).rb_subtree_last < start {
            return core::ptr::null_mut();
        }

        let leftmost = avc_from_rb((*root).rb_leftmost);
        if avc_start_pgoff(leftmost) > last {
            return core::ptr::null_mut();
        }

        anon_subtree_search(node, start, last)
    }
}

/// Exact expansion of upstream `__anon_rmap_tree_iter_next()`.
///
/// # Safety
///
/// `node` must be a valid anon-chain node returned for the same unchanged
/// query/tree, and the tree must not be structurally mutated during iteration.
#[inline(always)]
unsafe fn anon_iter_next_impl(
    node: *mut AnonVmaChainLayout,
    start: c_ulong,
    last: c_ulong,
) -> *mut AnonVmaChainLayout {
    // SAFETY: node is valid under the exported iteration contract.
    unsafe {
        let mut node = node;
        let mut rb = (*node).rb.rb_right;
        let mut prev: *mut rb_node;

        loop {
            if !rb.is_null() {
                let right = avc_from_rb(rb);
                if start <= (*right).rb_subtree_last {
                    return anon_subtree_search(right, start, last);
                }
            }

            loop {
                rb = rb_parent(core::ptr::addr_of!((*node).rb));
                if rb.is_null() {
                    return core::ptr::null_mut();
                }
                prev = core::ptr::addr_of_mut!((*node).rb);
                node = avc_from_rb(rb);
                rb = (*node).rb.rb_right;
                if prev != rb {
                    break;
                }
            }

            if last < avc_start_pgoff(node) {
                return core::ptr::null_mut();
            } else if start <= avc_last_pgoff(node) {
                return node;
            }
        }
    }
}

/// Insert a VMA into the file-backed mapping interval tree.
///
/// # Safety
///
/// Upstream ABI contract: `vma` is valid unlinked VMA storage, `mapping` is a
/// valid address space, and tree mutation is externally serialized.
#[export]
pub(crate) unsafe extern "C" fn mapping_rmap_tree_insert(
    vma: *mut vm_area_struct,
    mapping: *mut address_space,
) {
    // SAFETY: both objects satisfy the exported contract.  `i_mmap` is at the
    // exact active offset asserted above.
    unsafe {
        mapping_insert_impl(vma, core::ptr::addr_of_mut!((*mapping).i_mmap));
    }
}

/// Insert `vma` immediately after `prev` in the file-backed mapping interval
/// tree.  Upstream requires both VMAs to have the same start pgoff; the active
/// non-debug configuration compiles the warning predicate out.
///
/// # Safety
///
/// Upstream ABI contract: `prev` is already linked in `mapping`'s tree, `vma`
/// is valid unlinked storage with the same start pgoff, and tree mutation is
/// externally serialized.
#[export]
pub(crate) unsafe extern "C" fn mapping_rmap_tree_insert_after(
    vma: *mut vm_area_struct,
    prev: *mut vm_area_struct,
    mapping: *mut address_space,
) {
    // SAFETY: all objects satisfy the exported upstream contract.
    unsafe {
        // SAFETY: vma is valid readable storage.
        let pgoff_last = vma_last_pgoff(vma);
        let parent: *mut vm_area_struct;
        let link: *mut *mut rb_node;

        if (*prev).shared.rb.rb_right.is_null() {
            parent = prev;
            link = core::ptr::addr_of_mut!((*prev).shared.rb.rb_right);
        } else {
            let mut p = vma_from_rb((*prev).shared.rb.rb_right);
            if (*p).shared.rb_subtree_last < pgoff_last {
                (*p).shared.rb_subtree_last = pgoff_last;
            }
            while !(*p).shared.rb.rb_left.is_null() {
                p = vma_from_rb((*p).shared.rb.rb_left);
                if (*p).shared.rb_subtree_last < pgoff_last {
                    (*p).shared.rb_subtree_last = pgoff_last;
                }
            }
            parent = p;
            link = core::ptr::addr_of_mut!((*p).shared.rb.rb_left);
        }

        (*vma).shared.rb_subtree_last = pgoff_last;
        rb_link_node(
            core::ptr::addr_of_mut!((*vma).shared.rb),
            core::ptr::addr_of_mut!((*parent).shared.rb),
            link,
        );
        __rb_insert_augmented(
            core::ptr::addr_of_mut!((*vma).shared.rb),
            core::ptr::addr_of_mut!((*mapping).i_mmap.rb_root),
            Some(mapping_augment_rotate),
        );
    }
}

/// Remove a VMA from the file-backed mapping interval tree.
///
/// # Safety
///
/// Upstream ABI contract: `vma` is linked in `mapping`'s tree and mutation is
/// externally serialized.
#[export]
pub(crate) unsafe extern "C" fn mapping_rmap_tree_remove(
    vma: *mut vm_area_struct,
    mapping: *mut address_space,
) {
    // SAFETY: both objects satisfy the exported contract.
    unsafe {
        mapping_remove_impl(vma, core::ptr::addr_of_mut!((*mapping).i_mmap));
    }
}

/// Find the first file-backed VMA intersecting `[pgoff_start, pgoff_last]`.
///
/// # Safety
///
/// Upstream ABI contract: `mapping` is a valid address space whose interval
/// tree remains structurally unchanged for the query.
#[export]
pub(crate) unsafe extern "C" fn mapping_rmap_tree_iter_first(
    mapping: *mut address_space,
    pgoff_start: c_ulong,
    pgoff_last: c_ulong,
) -> *mut vm_area_struct {
    // SAFETY: forwarded unchanged.
    unsafe {
        mapping_iter_first_impl(
            core::ptr::addr_of_mut!((*mapping).i_mmap),
            pgoff_start,
            pgoff_last,
        )
    }
}

/// Find the next file-backed VMA intersecting `[pgoff_start, pgoff_last]`.
///
/// # Safety
///
/// Upstream ABI contract: `vma` is a valid result for the same unchanged
/// query/tree.
#[export]
pub(crate) unsafe extern "C" fn mapping_rmap_tree_iter_next(
    vma: *mut vm_area_struct,
    pgoff_start: c_ulong,
    pgoff_last: c_ulong,
) -> *mut vm_area_struct {
    // SAFETY: forwarded unchanged.
    unsafe { mapping_iter_next_impl(vma, pgoff_start, pgoff_last) }
}

/// Insert an anonymous chain node into an anon-vma interval tree.
///
/// # Safety
///
/// Upstream ABI contract: `avc` is valid unlinked chain storage, `anon_vma` is
/// valid, and tree mutation is externally serialized.
#[export]
pub(crate) unsafe extern "C" fn anon_rmap_tree_insert(
    avc: *mut anon_vma_chain,
    anon_vma: *mut anon_vma,
) {
    // SAFETY: the exported opaque pointers are valid upstream objects.  The
    // layout mirrors are compile-time asserted against the active ABI.
    unsafe {
        anon_insert_impl(
            avc.cast::<AnonVmaChainLayout>(),
            core::ptr::addr_of_mut!((*anon_vma.cast::<AnonVmaLayout>()).rb_root),
        );
    }
}

/// Remove an anonymous chain node from an anon-vma interval tree.
///
/// # Safety
///
/// Upstream ABI contract: `avc` is linked in `anon_vma`'s tree and mutation is
/// externally serialized.
#[export]
pub(crate) unsafe extern "C" fn anon_rmap_tree_remove(
    avc: *mut anon_vma_chain,
    anon_vma: *mut anon_vma,
) {
    // SAFETY: exported opaque pointers are valid; mirror layouts are exact.
    unsafe {
        anon_remove_impl(
            avc.cast::<AnonVmaChainLayout>(),
            core::ptr::addr_of_mut!((*anon_vma.cast::<AnonVmaLayout>()).rb_root),
        );
    }
}

/// Find the first anonymous chain node intersecting `[pgoff_start, pgoff_last]`.
///
/// # Safety
///
/// Upstream ABI contract: `anon_vma` is valid and its tree remains unchanged
/// for the query.
#[export]
pub(crate) unsafe extern "C" fn anon_rmap_tree_iter_first(
    anon_vma: *mut anon_vma,
    pgoff_start: c_ulong,
    pgoff_last: c_ulong,
) -> *mut anon_vma_chain {
    // SAFETY: exported opaque pointer is valid; mirror layout is exact.  The
    // concrete result pointer is ABI-identically the opaque chain pointer.
    unsafe {
        anon_iter_first_impl(
            core::ptr::addr_of_mut!((*anon_vma.cast::<AnonVmaLayout>()).rb_root),
            pgoff_start,
            pgoff_last,
        )
        .cast::<anon_vma_chain>()
    }
}

/// Find the next anonymous chain node intersecting `[pgoff_start, pgoff_last]`.
///
/// # Safety
///
/// Upstream ABI contract: `avc` is a valid result for the same unchanged
/// query/tree.
#[export]
pub(crate) unsafe extern "C" fn anon_rmap_tree_iter_next(
    avc: *mut anon_vma_chain,
    pgoff_start: c_ulong,
    pgoff_last: c_ulong,
) -> *mut anon_vma_chain {
    // SAFETY: exported opaque pointer is valid; mirror layout is exact.
    unsafe {
        anon_iter_next_impl(
            avc.cast::<AnonVmaChainLayout>(),
            pgoff_start,
            pgoff_last,
        )
        .cast::<anon_vma_chain>()
    }
}
