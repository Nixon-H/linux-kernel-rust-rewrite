// SPDX-License-Identifier: GPL-2.0-or-later
#![allow(improper_ctypes)]
//! mm/interval_tree.c — exact Rust transcription.
//!
//! Interval trees for address_space->i_mmap (file-backed) and
//! anon_vma->rb_root (anonymous) — the rmap reverse-mapping lookup
//! structures. Two instantiations of INTERVAL_TREE_DEFINE transcribed
//! exactly, plus the hand-written insert/insert_after/remove/iter wrappers.
//!
//! Config-verified compositions (documented per program traceability rules):
//! - CONFIG_DEBUG_VM_RB unset: cached_vma_start/cached_vma_last fields do
//!   not exist in anon_vma_chain; anon_rmap_tree_verify is absent upstream.
//! - anon_vma_chain/anon_vma are bindgen-opaque (empty structs): manual
//!   layout reconstruction from the rmap.h definitions, composing bindgen
//!   types (rw_semaphore, rb_root_cached, rb_node, list_head) whose sizes
//!   are kernel-build layout-tested — established manual-layout precedent.
//! - rb_augment primitives: rb_insert_augmented_cached/rb_erase_augmented_cached
//!   are header-inline compositions over the real exported __rb_insert_augmented
//!   and rb_erase-family symbols (consumed cross-Rust from the migrated
//!   lib/rbtree — implementation-independence pattern).
//! - rb_parent/rb_link_node/rb_entry compositions transcribed exactly;
//!   container_of arithmetic in byte offsets exact.
//! - pgoff accessors: vma_pages/vma_end/last compositions exact; the
//!   vma_start_anon_pgoff hi/lo split per batch-0205 banking.

use kernel::bindings;
use kernel::ffi::c_ulong;

unsafe extern "C" {
    fn __rb_insert_augmented(node: *mut bindings::rb_node, root: *mut bindings::rb_root,
                             augment_rotate: Option<unsafe extern "C" fn(*mut bindings::rb_node, *mut bindings::rb_node)>);
    fn rb_next(node: *const bindings::rb_node) -> *mut bindings::rb_node;
    fn __rb_erase_color(parent: *mut bindings::rb_node, root: *mut bindings::rb_root,
                        rotate: Option<unsafe extern "C" fn(*mut bindings::rb_node, *mut bindings::rb_node)>);
}

/// Manual layout reconstruction of the bindgen-opaque anon_vma_chain
/// (rmap.h exact, CONFIG_DEBUG_VM_RB unset — no cached fields).
/// Field-for-field: vma, anon_vma, same_vma, rb, rb_subtree_last.
#[repr(C)]
pub struct AnonVmaChain {
    /// The VMA this chain node links (rmap.h field-exact).
    pub vma: *mut bindings::vm_area_struct,
    /// The anon_vma this chain node belongs to.
    pub anon_vma: *mut AnonVma,
    /// List node among the VMA's anon_vma chains.
    pub same_vma: bindings::list_head,
    /// Interval tree node.
    pub rb: bindings::rb_node,
    /// Last-in-subtree augmented pgoff endpoint.
    pub rb_subtree_last: c_ulong,
}

/// Manual layout reconstruction of the bindgen-opaque anon_vma
/// (rmap.h exact). rb_root offset correctness depends only on the
/// layout-tested sizes of the composed bindgen types.
#[repr(C)]
pub struct AnonVma {
    /// Root of this anon_vma tree.
    pub root: *mut AnonVma,
    /// W: modification, R: walking the list.
    pub rwsem: bindings::rw_semaphore,
    /// Reference count.
    pub refcount: bindings::atomic_t,
    /// Count of child anon_vmas including itself.
    pub num_children: c_ulong,
    /// Count of active VMAs pointing at this object.
    pub num_active_vmas: c_ulong,
    /// Parent of this anon_vma.
    pub parent: *mut AnonVma,
    /// The interval tree root (cached-leftmost form).
    pub rb_root: bindings::rb_root_cached,
}

// ---------- shared leaf compositions ----------

/// rb_parent(r) = (rb_node *)(r->__rb_parent_color & ~3) — exact.
#[inline]
unsafe fn rb_parent(r: *const bindings::rb_node) -> *mut bindings::rb_node {
    unsafe { ((*r).__rb_parent_color & !3) as *mut bindings::rb_node }
}

/// rb_link_node — exact: parent-color store, NULL children, link store.
#[inline]
unsafe fn rb_link_node(node: *mut bindings::rb_node, parent: *mut bindings::rb_node,
                       rb_link: *mut *mut bindings::rb_node) {
    unsafe {
        (*node).__rb_parent_color = parent as c_ulong;
        (*node).rb_left = core::ptr::null_mut();
        (*node).rb_right = core::ptr::null_mut();
        *rb_link = node;
    }
}

/// rb_insert_augmented_cached header-inline composition exact.
#[inline]
unsafe fn rb_insert_augmented_cached(node: *mut bindings::rb_node,
                                     root: *mut bindings::rb_root_cached, newleft: bool,
                                     augment: *const bindings::rb_augment_callbacks) {
    unsafe {
        if newleft {
            (*root).rb_leftmost = node;
        }
        // rb_insert_augmented: pass augment->rotate through.
        __rb_insert_augmented(node, core::ptr::addr_of_mut!((*root).rb_root), (*augment).rotate);
    }
}

/// rb_erase_augmented_cached header-inline composition exact.
#[inline]
unsafe fn rb_erase_augmented_cached(node: *mut bindings::rb_node,
                                    root: *mut bindings::rb_root_cached,
                                    augment: *const bindings::rb_augment_callbacks) {
    unsafe {
        if (*root).rb_leftmost == node {
            (*root).rb_leftmost = rb_next(node);
        }
        rb_erase_augmented(node, core::ptr::addr_of_mut!((*root).rb_root), augment);
    }
}

/// container_of arithmetic in bytes — exact for both tree node types.
#[inline]
unsafe fn vma_from_rb(rb: *mut bindings::rb_node) -> *mut bindings::vm_area_struct {
    let off = core::mem::offset_of!(bindings::vm_area_struct, shared)
        + core::mem::offset_of!(bindings::vm_area_struct__bindgen_ty_3, rb);
    unsafe { (rb as *mut u8).sub(off) as *mut bindings::vm_area_struct }
}

#[inline]
unsafe fn avc_from_rb(rb: *mut bindings::rb_node) -> *mut AnonVmaChain {
    let off = core::mem::offset_of!(AnonVmaChain, rb);
    unsafe { (rb as *mut u8).sub(off) as *mut AnonVmaChain }
}

// ---------- pgoff accessor compositions ----------

/// vma_start_pgoff(vma) = vma->vm_pgoff — exact.
#[inline]
unsafe fn vma_start_pgoff(vma: *const bindings::vm_area_struct) -> c_ulong {
    unsafe { (*vma).vm_pgoff }
}

/// vma_pages(vma) = (vm_end - vm_start) >> PAGE_SHIFT — exact.
#[inline]
unsafe fn vma_pages(vma: *const bindings::vm_area_struct) -> c_ulong {
    unsafe {
        ((*vma).__bindgen_anon_1.__bindgen_anon_1.vm_end
            .wrapping_sub((*vma).__bindgen_anon_1.__bindgen_anon_1.vm_start)) >> 12
    }
}

/// vma_end_pgoff = vma_start_pgoff + vma_pages — exact.
#[inline]
unsafe fn vma_end_pgoff(vma: *const bindings::vm_area_struct) -> c_ulong {
    unsafe { vma_start_pgoff(vma).wrapping_add(vma_pages(vma)) }
}

/// vma_last_pgoff = vma_end_pgoff - 1 — exact.
#[inline]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn vma_last_pgoff(vma: *const bindings::vm_area_struct) -> c_ulong {
    unsafe { vma_end_pgoff(vma).wrapping_sub(1) }
}

/// vma_start_anon_pgoff — batch-0205 banked hi/lo reconstruction exact.
#[inline]
unsafe fn vma_start_anon_pgoff(vma: *const bindings::vm_area_struct) -> c_ulong {
    unsafe {
        let mut pgoff: c_ulong = 0;
        pgoff = pgoff.wrapping_add((*vma).__vm_anon_pgoff_hi as c_ulong);
        pgoff <<= 32;
        pgoff = pgoff.wrapping_add((*vma).__vm_anon_pgoff_lo as c_ulong);
        pgoff
    }
}

/// vma_end_anon_pgoff = vma_start_anon_pgoff + vma_pages — exact.
#[inline]
unsafe fn vma_end_anon_pgoff(vma: *const bindings::vm_area_struct) -> c_ulong {
    unsafe { vma_start_anon_pgoff(vma).wrapping_add(vma_pages(vma)) }
}

/// vma_last_anon_pgoff = vma_end_anon_pgoff - 1 — exact.
#[inline]
unsafe fn vma_last_anon_pgoff(vma: *const bindings::vm_area_struct) -> c_ulong {
    unsafe { vma_end_anon_pgoff(vma).wrapping_sub(1) }
}

// ---------- __rb_erase_augmented header-inline composition ----------
// Every consumer compiles this inline itself upstream (textual expansion);
// the transcription here is exact per the same model. WRITE_ONCE sites are
// volatile stores; helper compositions per rbtree.h/rbtree_augmented.h.

#[inline]
unsafe fn rb_set_parent(rb: *mut bindings::rb_node, p: *mut bindings::rb_node) {
    unsafe {
        let color = (*rb).__rb_parent_color & 1;
        (*rb).__rb_parent_color = (p as c_ulong).wrapping_add(color);
    }
}

#[inline]
unsafe fn rb_set_parent_color(rb: *mut bindings::rb_node, p: *mut bindings::rb_node, color: c_ulong) {
    unsafe { (*rb).__rb_parent_color = (p as c_ulong).wrapping_add(color) };
}

#[inline]
unsafe fn rb_is_black(rb: *const bindings::rb_node) -> bool {
    unsafe { (*rb).__rb_parent_color & 1 != 0 }
}

#[inline]
unsafe fn rb_change_child(old: *mut bindings::rb_node, new: *mut bindings::rb_node,
                          parent: *mut bindings::rb_node, root: *mut bindings::rb_root) {
    unsafe {
        if !parent.is_null() {
            if (*parent).rb_left == old {
                core::ptr::write_volatile(core::ptr::addr_of_mut!((*parent).rb_left), new);
            } else {
                core::ptr::write_volatile(core::ptr::addr_of_mut!((*parent).rb_right), new);
            }
        } else {
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*root).rb_node), new);
        }
    }
}

/// __rb_erase_augmented — exact transcription of the header inline,
/// parameterized by the propagate/copy callbacks exactly as upstream's
/// struct dispatch (statically resolvable here since the callback set is
/// constant per call site — same object code shape as upstream's inline).
unsafe fn rb_erase_augmented_impl(
    node: *mut bindings::rb_node,
    root: *mut bindings::rb_root,
    copy: unsafe extern "C" fn(*mut bindings::rb_node, *mut bindings::rb_node),
    propagate: unsafe extern "C" fn(*mut bindings::rb_node, *mut bindings::rb_node),
) -> *mut bindings::rb_node {
    let child = unsafe { (*node).rb_right };
    let mut tmp = unsafe { (*node).rb_left };
    let parent: *mut bindings::rb_node;
    let rebalance: *mut bindings::rb_node;

    if tmp.is_null() {
        // Case 1: no more than 1 child.
        let pc = unsafe { (*node).__rb_parent_color };
        parent = (pc & !3) as *mut bindings::rb_node;
        unsafe { rb_change_child(node, child, parent, root) };
        if !child.is_null() {
            unsafe { (*child).__rb_parent_color = pc };
            rebalance = core::ptr::null_mut();
        } else {
            rebalance = if pc & 1 != 0 { parent } else { core::ptr::null_mut() };
        }
        tmp = parent;
    } else if child.is_null() {
        // Still case 1, child is node->rb_left.
        let pc = unsafe { (*node).__rb_parent_color };
        unsafe { (*tmp).__rb_parent_color = pc };
        parent = (pc & !3) as *mut bindings::rb_node;
        unsafe { rb_change_child(node, tmp, parent, root) };
        rebalance = core::ptr::null_mut();
        tmp = parent;
    } else {
        let mut successor = child;
        let child2: *mut bindings::rb_node;
        let mut successor_parent: *mut bindings::rb_node;

        tmp = unsafe { (*child).rb_left };
        if tmp.is_null() {
            // Case 2: successor is right child.
            successor_parent = successor;
            child2 = unsafe { (*successor).rb_right };
            unsafe { copy(node, successor) };
        } else {
            // Case 3: successor is leftmost under right child.
            // Exact do-while ordering: parent=successor, successor=tmp,
            // tmp=tmp->rb_left per iteration, exit when tmp becomes NULL.
            let mut successor_mut = successor;
            loop {
                successor_parent = successor_mut;
                successor_mut = tmp;
                tmp = unsafe { (*tmp).rb_left };
                if tmp.is_null() {
                    break;
                }
            }
            successor = successor_mut;
            child2 = unsafe { (*successor).rb_right };
            unsafe {
                core::ptr::write_volatile(core::ptr::addr_of_mut!((*successor_parent).rb_left), child2);
                core::ptr::write_volatile(core::ptr::addr_of_mut!((*successor).rb_right), child);
            }
            unsafe { rb_set_parent(child, successor) };
            unsafe { copy(node, successor) };
            unsafe { propagate(successor_parent, successor) };
        }

        tmp = unsafe { (*node).rb_left };
        unsafe {
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*successor).rb_left), tmp);
            rb_set_parent(tmp, successor);
        }

        let pc = unsafe { (*node).__rb_parent_color };
        tmp = (pc & !3) as *mut bindings::rb_node;
        unsafe { rb_change_child(node, successor, tmp, root) };

        if !child2.is_null() {
            unsafe { rb_set_parent_color(child2, successor_parent, 1) }; // RB_BLACK=1
            rebalance = core::ptr::null_mut();
        } else {
            rebalance = if unsafe { rb_is_black(successor) } { successor_parent } else { core::ptr::null_mut() };
        }
        unsafe { (*successor).__rb_parent_color = pc };
        tmp = successor;
    }

    unsafe { propagate(tmp, core::ptr::null_mut()) };
    rebalance
}

/// rb_erase_augmented — header-inline composition exact: dispatches the
/// callbacks through the struct exactly as upstream's member reads
/// (compile-time constant for the const statics, same object shape).
#[inline]
unsafe fn rb_erase_augmented(node: *mut bindings::rb_node, root: *mut bindings::rb_root,
                             augment: *const bindings::rb_augment_callbacks) {
    let copy = unsafe { (*augment).copy }.expect("copy callback present in both instantiations");
    let propagate = unsafe { (*augment).propagate }.expect("propagate callback present in both instantiations");
    let rebalance = unsafe { rb_erase_augmented_impl(node, root, copy, propagate) };
    if !rebalance.is_null() {
        unsafe { __rb_erase_color(rebalance, root, (*augment).rotate) };
    }
}

// ======================================================================
// File-backed instantiation: INTERVAL_TREE_DEFINE(struct vm_area_struct,
// shared.rb, pgoff_t, shared.rb_subtree_last, vma_start_pgoff,
// vma_last_pgoff, static, __mapping_rmap_tree)
// ======================================================================

/// RB_DECLARE_CALLBACKS_MAX compute_max for the vma tree — exact.
#[inline]
unsafe fn mapping_compute_max(node: *mut bindings::vm_area_struct, exit: bool) -> bool {
    let mut max = unsafe { vma_last_pgoff(node) };
    unsafe {
        let rb_left = (*node).shared.rb.rb_left;
        if !rb_left.is_null() {
            let child = vma_from_rb(rb_left);
            if (*child).shared.rb_subtree_last > max {
                max = (*child).shared.rb_subtree_last;
            }
        }
        let rb_right = (*node).shared.rb.rb_right;
        if !rb_right.is_null() {
            let child = vma_from_rb(rb_right);
            if (*child).shared.rb_subtree_last > max {
                max = (*child).shared.rb_subtree_last;
            }
        }
        if exit && (*node).shared.rb_subtree_last == max {
            return true;
        }
        (*node).shared.rb_subtree_last = max;
    }
    false
}

/// copy_single for the vma tree — exact.
#[inline]
unsafe fn mapping_copy_single(new: *mut bindings::vm_area_struct, old: *mut bindings::vm_area_struct) {
    unsafe { (*new).shared.rb_subtree_last = (*old).shared.rb_subtree_last };
}

unsafe extern "C" fn mapping_augment_propagate(rb: *mut bindings::rb_node, stop: *mut bindings::rb_node) {
    let mut rb = rb;
    while rb != stop {
        let node = unsafe { vma_from_rb(rb) };
        if unsafe { mapping_compute_max(node, true) } {
            break;
        }
        rb = unsafe { rb_parent(core::ptr::addr_of_mut!((*node).shared.rb)) };
    }
}

unsafe extern "C" fn mapping_augment_copy(rb_old: *mut bindings::rb_node, rb_new: *mut bindings::rb_node) {
    let old = unsafe { vma_from_rb(rb_old) };
    let new = unsafe { vma_from_rb(rb_new) };
    unsafe { mapping_copy_single(new, old) };
}

unsafe extern "C" fn mapping_augment_rotate(rb_old: *mut bindings::rb_node, rb_new: *mut bindings::rb_node) {
    let old = unsafe { vma_from_rb(rb_old) };
    let new = unsafe { vma_from_rb(rb_new) };
    unsafe {
        mapping_copy_single(new, old);
        mapping_compute_max(old, false);
    }
}

/// The __mapping_rmap_tree_augment callbacks static — exact const layout.
/// Internal linkage exactly as upstream's static (uppercase name per the
/// crate lint convention; the upstream name mapping is documented here:
/// __mapping_rmap_tree_augment).
static MAPPING_RMAP_TREE_AUGMENT: bindings::rb_augment_callbacks = bindings::rb_augment_callbacks {
    propagate: Some(mapping_augment_propagate),
    copy: Some(mapping_augment_copy),
    rotate: Some(mapping_augment_rotate),
};

/// __mapping_rmap_tree_insert — exact macro expansion.
unsafe fn mapping_rmap_tree_insert_internal(node: *mut bindings::vm_area_struct,
                                            root: *mut bindings::rb_root_cached) {
    unsafe {
        let mut link: *mut *mut bindings::rb_node = core::ptr::addr_of_mut!((*root).rb_root.rb_node);
        let mut rb_parent_node: *mut bindings::rb_node = core::ptr::null_mut();
        let start = vma_start_pgoff(node);
        let last = vma_last_pgoff(node);
        let mut leftmost = true;

        while !(*link).is_null() {
            rb_parent_node = *link;
            let parent = vma_from_rb(rb_parent_node);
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

        (*node).shared.rb_subtree_last = last;
        rb_link_node(core::ptr::addr_of_mut!((*node).shared.rb), rb_parent_node, link);
        rb_insert_augmented_cached(core::ptr::addr_of_mut!((*node).shared.rb), root,
                                   leftmost, core::ptr::addr_of!(MAPPING_RMAP_TREE_AUGMENT));
    }
}

/// __mapping_rmap_tree_remove — exact.
unsafe fn mapping_rmap_tree_remove_internal(node: *mut bindings::vm_area_struct,
                                            root: *mut bindings::rb_root_cached) {
    unsafe {
        rb_erase_augmented_cached(core::ptr::addr_of_mut!((*node).shared.rb), root,
                                  core::ptr::addr_of!(MAPPING_RMAP_TREE_AUGMENT));
    }
}

/// __mapping_rmap_tree_subtree_search — exact expansion.
unsafe fn mapping_subtree_search(node: *mut bindings::vm_area_struct,
                                 start: c_ulong, last: c_ulong) -> *mut bindings::vm_area_struct {
    let mut node = node;
    loop {
        unsafe {
            let rb_left = (*node).shared.rb.rb_left;
            if !rb_left.is_null() {
                let left = vma_from_rb(rb_left);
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
        }
        return core::ptr::null_mut();
    }
}

/// __mapping_rmap_tree_iter_first — exact expansion.
unsafe fn mapping_rmap_tree_iter_first_internal(root: *mut bindings::rb_root_cached,
                                                start: c_ulong, last: c_ulong) -> *mut bindings::vm_area_struct {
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

/// __mapping_rmap_tree_iter_next — exact expansion.
unsafe fn mapping_rmap_tree_iter_next_internal(mut node: *mut bindings::vm_area_struct,
                                               start: c_ulong, last: c_ulong) -> *mut bindings::vm_area_struct {
    let mut rb = unsafe { (*node).shared.rb.rb_right };

    loop {
        unsafe {
            if !rb.is_null() {
                let right = vma_from_rb(rb);
                if start <= (*right).shared.rb_subtree_last {
                    return mapping_subtree_search(right, start, last);
                }
            }

            // Move up the tree until we come from a node's left child.
            loop {
                rb = rb_parent(core::ptr::addr_of_mut!((*node).shared.rb));
                if rb.is_null() {
                    return core::ptr::null_mut();
                }
                let prev = core::ptr::addr_of_mut!((*node).shared.rb);
                node = vma_from_rb(rb);
                rb = (*node).shared.rb.rb_right;
                if prev != rb {
                    break;
                }
            }

            if last < vma_start_pgoff(node) {
                return core::ptr::null_mut();
            } else if start <= vma_last_pgoff(node) {
                return node;
            }
        }
    }
}

/// mapping_rmap_tree_insert — exact wrapper.
#[no_mangle]
pub unsafe extern "C" fn mapping_rmap_tree_insert(vma: *mut bindings::vm_area_struct,
                                                  mapping: *mut bindings::address_space) {
    unsafe { mapping_rmap_tree_insert_internal(vma, core::ptr::addr_of_mut!((*mapping).i_mmap)) };
}

/// mapping_rmap_tree_insert_after — insert immediately after prev.
#[no_mangle]
pub unsafe extern "C" fn mapping_rmap_tree_insert_after(vma: *mut bindings::vm_area_struct,
                                                        prev: *mut bindings::vm_area_struct,
                                                        mapping: *mut bindings::address_space) {
    unsafe {
        let link: *mut *mut bindings::rb_node;
        let parent: *mut bindings::vm_area_struct;
        let pgoff_last = vma_last_pgoff(vma);

        // VM_WARN_ON_ONCE_VMA compile-out exact (DEBUG_VM unset).

        let mut parent_acc: *mut bindings::vm_area_struct;
        if (*prev).shared.rb.rb_right.is_null() {
            parent_acc = prev;
            link = core::ptr::addr_of_mut!((*prev).shared.rb.rb_right);
        } else {
            parent_acc = vma_from_rb((*prev).shared.rb.rb_right);
            if (*parent_acc).shared.rb_subtree_last < pgoff_last {
                (*parent_acc).shared.rb_subtree_last = pgoff_last;
            }
            while !(*parent_acc).shared.rb.rb_left.is_null() {
                parent_acc = vma_from_rb((*parent_acc).shared.rb.rb_left);
                if (*parent_acc).shared.rb_subtree_last < pgoff_last {
                    (*parent_acc).shared.rb_subtree_last = pgoff_last;
                }
            }
            link = core::ptr::addr_of_mut!((*parent_acc).shared.rb.rb_left);
        }
        parent = parent_acc;

        (*vma).shared.rb_subtree_last = pgoff_last;
        rb_link_node(core::ptr::addr_of_mut!((*vma).shared.rb),
                     core::ptr::addr_of_mut!((*parent).shared.rb), link);
        // rb_insert_augmented over the plain root — exact composition.
        __rb_insert_augmented(core::ptr::addr_of_mut!((*vma).shared.rb),
                              core::ptr::addr_of_mut!((*mapping).i_mmap.rb_root),
                              MAPPING_RMAP_TREE_AUGMENT.rotate);
    }
}

/// mapping_rmap_tree_remove — exact wrapper.
#[no_mangle]
pub unsafe extern "C" fn mapping_rmap_tree_remove(vma: *mut bindings::vm_area_struct,
                                                  mapping: *mut bindings::address_space) {
    unsafe { mapping_rmap_tree_remove_internal(vma, core::ptr::addr_of_mut!((*mapping).i_mmap)) };
}

/// mapping_rmap_tree_iter_first — exact wrapper.
#[no_mangle]
pub unsafe extern "C" fn mapping_rmap_tree_iter_first(mapping: *mut bindings::address_space,
                                                      pgoff_start: c_ulong,
                                                      pgoff_last: c_ulong) -> *mut bindings::vm_area_struct {
    unsafe { mapping_rmap_tree_iter_first_internal(core::ptr::addr_of_mut!((*mapping).i_mmap),
                                                   pgoff_start, pgoff_last) }
}

/// mapping_rmap_tree_iter_next — exact wrapper.
#[no_mangle]
pub unsafe extern "C" fn mapping_rmap_tree_iter_next(vma: *mut bindings::vm_area_struct,
                                                     pgoff_start: c_ulong,
                                                     pgoff_last: c_ulong) -> *mut bindings::vm_area_struct {
    unsafe { mapping_rmap_tree_iter_next_internal(vma, pgoff_start, pgoff_last) }
}

// ======================================================================
// Anonymous instantiation: INTERVAL_TREE_DEFINE(struct anon_vma_chain,
// rb, pgoff_t, rb_subtree_last, avc_start_pgoff, avc_last_pgoff,
// static, __anon_rmap_tree)
// ======================================================================

/// avc_start_pgoff — exact: vma_start_anon_pgoff(avc->vma).
#[inline]
unsafe fn avc_start_pgoff(avc: *mut AnonVmaChain) -> c_ulong {
    unsafe { vma_start_anon_pgoff((*avc).vma) }
}

/// avc_last_pgoff — exact: vma_last_anon_pgoff(avc->vma).
#[inline]
unsafe fn avc_last_pgoff(avc: *mut AnonVmaChain) -> c_ulong {
    unsafe { vma_last_anon_pgoff((*avc).vma) }
}

/// compute_max for the anon tree — exact.
#[inline]
unsafe fn anon_compute_max(node: *mut AnonVmaChain, exit: bool) -> bool {
    let mut max = unsafe { avc_last_pgoff(node) };
    unsafe {
        let rb_left = (*node).rb.rb_left;
        if !rb_left.is_null() {
            let child = avc_from_rb(rb_left);
            if (*child).rb_subtree_last > max {
                max = (*child).rb_subtree_last;
            }
        }
        let rb_right = (*node).rb.rb_right;
        if !rb_right.is_null() {
            let child = avc_from_rb(rb_right);
            if (*child).rb_subtree_last > max {
                max = (*child).rb_subtree_last;
            }
        }
        if exit && (*node).rb_subtree_last == max {
            return true;
        }
        (*node).rb_subtree_last = max;
    }
    false
}

/// copy_single for the anon tree — exact.
#[inline]
unsafe fn anon_copy_single(new: *mut AnonVmaChain, old: *mut AnonVmaChain) {
    unsafe { (*new).rb_subtree_last = (*old).rb_subtree_last };
}

unsafe extern "C" fn anon_augment_propagate(rb: *mut bindings::rb_node, stop: *mut bindings::rb_node) {
    let mut rb = rb;
    while rb != stop {
        let node = unsafe { avc_from_rb(rb) };
        if unsafe { anon_compute_max(node, true) } {
            break;
        }
        rb = unsafe { rb_parent(core::ptr::addr_of_mut!((*node).rb)) };
    }
}

unsafe extern "C" fn anon_augment_copy(rb_old: *mut bindings::rb_node, rb_new: *mut bindings::rb_node) {
    let old = unsafe { avc_from_rb(rb_old) };
    let new = unsafe { avc_from_rb(rb_new) };
    unsafe { anon_copy_single(new, old) };
}

unsafe extern "C" fn anon_augment_rotate(rb_old: *mut bindings::rb_node, rb_new: *mut bindings::rb_node) {
    let old = unsafe { avc_from_rb(rb_old) };
    let new = unsafe { avc_from_rb(rb_new) };
    unsafe {
        anon_copy_single(new, old);
        anon_compute_max(old, false);
    }
}

/// The __anon_rmap_tree_augment callbacks static — exact const layout.
/// Internal linkage exact (__anon_rmap_tree_augment upstream).
static ANON_RMAP_TREE_AUGMENT: bindings::rb_augment_callbacks = bindings::rb_augment_callbacks {
    propagate: Some(anon_augment_propagate),
    copy: Some(anon_augment_copy),
    rotate: Some(anon_augment_rotate),
};

/// __anon_rmap_tree_insert — exact macro expansion.
unsafe fn anon_rmap_tree_insert_internal(node: *mut AnonVmaChain,
                                         root: *mut bindings::rb_root_cached) {
    unsafe {
        let mut link: *mut *mut bindings::rb_node = core::ptr::addr_of_mut!((*root).rb_root.rb_node);
        let mut rb_parent_node: *mut bindings::rb_node = core::ptr::null_mut();
        let start = avc_start_pgoff(node);
        let last = avc_last_pgoff(node);
        let mut leftmost = true;

        while !(*link).is_null() {
            rb_parent_node = *link;
            let parent = avc_from_rb(rb_parent_node);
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

        (*node).rb_subtree_last = last;
        rb_link_node(core::ptr::addr_of_mut!((*node).rb), rb_parent_node, link);
        rb_insert_augmented_cached(core::ptr::addr_of_mut!((*node).rb), root,
                                   leftmost, core::ptr::addr_of!(ANON_RMAP_TREE_AUGMENT));
    }
}

/// __anon_rmap_tree_subtree_search — exact expansion.
unsafe fn anon_subtree_search(node: *mut AnonVmaChain,
                              start: c_ulong, last: c_ulong) -> *mut AnonVmaChain {
    let mut node = node;
    loop {
        unsafe {
            let rb_left = (*node).rb.rb_left;
            if !rb_left.is_null() {
                let left = avc_from_rb(rb_left);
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
        }
        return core::ptr::null_mut();
    }
}

/// __anon_rmap_tree_iter_first — exact expansion.
unsafe fn anon_rmap_tree_iter_first_internal(root: *mut bindings::rb_root_cached,
                                             start: c_ulong, last: c_ulong) -> *mut AnonVmaChain {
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

/// __anon_rmap_tree_iter_next — exact expansion.
unsafe fn anon_rmap_tree_iter_next_internal(mut node: *mut AnonVmaChain,
                                            start: c_ulong, last: c_ulong) -> *mut AnonVmaChain {
    let mut rb = unsafe { (*node).rb.rb_right };

    loop {
        unsafe {
            if !rb.is_null() {
                let right = avc_from_rb(rb);
                if start <= (*right).rb_subtree_last {
                    return anon_subtree_search(right, start, last);
                }
            }

            loop {
                rb = rb_parent(core::ptr::addr_of_mut!((*node).rb));
                if rb.is_null() {
                    return core::ptr::null_mut();
                }
                let prev = core::ptr::addr_of_mut!((*node).rb);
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

/// anon_rmap_tree_insert — exact wrapper. DEBUG_VM_RB unset: the cached
/// field writes are absent exactly as upstream compiles them.
#[no_mangle]
pub unsafe extern "C" fn anon_rmap_tree_insert(avc: *mut bindings::anon_vma_chain,
                                               anon_vma: *mut bindings::anon_vma) {
    unsafe {
        anon_rmap_tree_insert_internal(avc as *mut AnonVmaChain,
            core::ptr::addr_of_mut!((*(anon_vma as *mut AnonVma)).rb_root))
    };
}

/// anon_rmap_tree_remove — exact wrapper.
#[no_mangle]
pub unsafe extern "C" fn anon_rmap_tree_remove(avc: *mut bindings::anon_vma_chain,
                                               anon_vma: *mut bindings::anon_vma) {
    unsafe {
        rb_erase_augmented_cached(core::ptr::addr_of_mut!((*(avc as *mut AnonVmaChain)).rb),
            core::ptr::addr_of_mut!((*(anon_vma as *mut AnonVma)).rb_root),
            core::ptr::addr_of!(ANON_RMAP_TREE_AUGMENT))
    };
}

/// anon_rmap_tree_iter_first — exact wrapper.
#[no_mangle]
pub unsafe extern "C" fn anon_rmap_tree_iter_first(anon_vma: *mut bindings::anon_vma,
                                                   pgoff_start: c_ulong,
                                                   pgoff_last: c_ulong) -> *mut bindings::anon_vma_chain {
    unsafe {
        anon_rmap_tree_iter_first_internal(
            core::ptr::addr_of_mut!((*(anon_vma as *mut AnonVma)).rb_root),
            pgoff_start, pgoff_last) as *mut bindings::anon_vma_chain
    }
}

/// anon_rmap_tree_iter_next — exact wrapper.
#[no_mangle]
pub unsafe extern "C" fn anon_rmap_tree_iter_next(avc: *mut bindings::anon_vma_chain,
                                                  pgoff_start: c_ulong,
                                                  pgoff_last: c_ulong) -> *mut bindings::anon_vma_chain {
    unsafe {
        anon_rmap_tree_iter_next_internal(avc as *mut AnonVmaChain,
            pgoff_start, pgoff_last) as *mut bindings::anon_vma_chain
    }
}
