// SPDX-License-Identifier: GPL-2.0-only
//! mm/vma.c — VMA merge, split, copy, rmap-link, and dirty-tracking logic.
//!
//! This is a source-level transcription of the Linux 7.3.7 implementation in
//! the same configuration as the migration tree.  Config-disabled NUMA, KSM,
//! userfaultfd, uprobes, hugetlb, THP, and soft-dirty pieces are represented
//! as their exact constant-folded compositions in `vma_abi.rs`.

#![allow(missing_docs)]
#![allow(dead_code)]
#![allow(unreachable_pub)]
#![allow(improper_ctypes_definitions)]

use core::ffi::c_void;
use core::ptr;
use core::sync::atomic::compiler_fence;
use kernel::bindings;
use kernel::ffi::{c_int, c_long, c_ulong};

use crate::vma_abi::*;

/* -------------------------------------------------------------------------
 * Small object-local helpers whose exact names exist in the oracle object.
 * ------------------------------------------------------------------------- */

#[inline(never)]
#[export_name = "__linear_anon_page_index"]
pub(crate) unsafe extern "C" fn linear_anon_page_index_exact(
    vma: *mut bindings::vm_area_struct,
    address: c_ulong,
) -> c_ulong {
    unsafe {
        vma_start_anon_pgoff(vma).wrapping_add(linear_page_delta(vma, address))
    }
}

#[inline(never)]
#[export_name = "vma_add_pgoff"]
pub(crate) unsafe extern "C" fn vma_add_pgoff_exact(
    vma: *mut bindings::vm_area_struct,
    delta: c_ulong,
) {
    unsafe { vma_add_pgoff_impl(vma, delta) };
}

#[inline(never)]
#[export_name = "vma_close"]
pub(crate) unsafe extern "C" fn vma_close_exact(vma: *mut bindings::vm_area_struct) {
    unsafe {
        let ops = (*vma).vm_ops;
        if !ops.is_null() {
            if let Some(close) = (*ops).close {
                close(vma);
                (*vma).vm_ops = core::ptr::addr_of!(vma_dummy_vm_ops);
            }
        }
    }
}

#[inline(never)]
#[export_name = "vma_is_fork_child"]
pub(crate) unsafe extern "C" fn vma_is_fork_child_exact(
    vma: *mut bindings::vm_area_struct,
) -> bool {
    unsafe {
        !vma.is_null()
            && !(*vma).anon_vma.is_null()
            && !list_is_singular(core::ptr::addr_of!((*vma).anon_vma_chain))
    }
}

#[inline(never)]
#[export_name = "test_ti_thread_flag"]
pub(crate) unsafe extern "C" fn test_ti_thread_flag_exact(
    ti: *mut bindings::thread_info,
    flag: c_ulong,
) -> bool {
    unsafe { test_ti_thread_flag_impl(ti, flag) }
}

#[inline(never)]
#[export_name = "signal_pending"]
pub(crate) unsafe extern "C" fn signal_pending_exact(
    task: *mut bindings::task_struct,
) -> bool {
    unsafe { signal_pending_impl(task) }
}

#[inline(never)]
#[export_name = "is_shared_maywrite"]
pub(crate) unsafe extern "C" fn is_shared_maywrite_exact(
    flags: *const bindings::vma_flags_t,
) -> bool {
    unsafe {
        let raw = (*flags).__vma_flags[0];
        raw & VM_SHARED != 0 && raw & VM_MAYWRITE != 0
    }
}

#[inline(always)]
pub(crate) unsafe fn vma_is_shared_maywrite_impl(vma: *const bindings::vm_area_struct) -> bool {
    unsafe { vma_test_all(vma, VM_SHARED | VM_MAYWRITE) }
}

#[inline(never)]
#[export_name = "__remove_shared_vm_struct"]
pub(crate) unsafe extern "C" fn remove_shared_vm_struct_exact(
    vma: *mut bindings::vm_area_struct,
    mapping: *mut bindings::address_space,
) {
    unsafe {
        if vma_is_shared_maywrite_impl(vma) {
            mapping_unmap_writable(mapping);
        }
        flush_dcache_mmap_lock(mapping);
        mapping_rmap_tree_remove(vma, mapping);
        flush_dcache_mmap_unlock(mapping);
    }
}

#[inline(never)]
#[export_name = "vma_is_shared_writable"]
pub(crate) unsafe extern "C" fn vma_is_shared_writable_exact(
    vma: *mut bindings::vm_area_struct,
) -> bool {
    unsafe { vma_test_all(vma, VM_WRITE | VM_SHARED) }
}

#[inline(never)]
#[export_name = "vma_fs_can_writeback"]
pub(crate) unsafe extern "C" fn vma_fs_can_writeback_exact(
    vma: *mut bindings::vm_area_struct,
) -> bool {
    unsafe {
        if vma_test(vma, VM_PFNMAP) {
            return false;
        }
        let file = (*vma).vm_file;
        !file.is_null() && !(*file).f_mapping.is_null() && mapping_can_writeback((*file).f_mapping)
    }
}

#[inline(never)]
#[export_name = "vma_iter_store_overwrite"]
pub(crate) unsafe extern "C" fn vma_iter_store_overwrite_exact(
    vmi: *mut bindings::vma_iterator,
    vma: *mut bindings::vm_area_struct,
) {
    unsafe { vma_iter_store_overwrite_impl(vmi, vma) };
}

/* -------------------------------------------------------------------------
 * Mergeability predicates.
 * ------------------------------------------------------------------------- */

#[inline(never)]
#[export_name = "is_mergeable_vma"]
pub(crate) unsafe extern "C" fn is_mergeable_vma_exact(
    vmg: *mut VmaMergeStruct,
    merge_next: bool,
) -> bool {
    unsafe {
        let vma = if merge_next { (*vmg).next } else { (*vmg).prev };
        if !mpol_equal((*vmg).policy, vma_policy(vma)) {
            return false;
        }
        let diff = vma_flags_raw(vma) ^ (*vmg).vma_flags;
        if diff & !VMA_IGNORE_MERGE_FLAGS != 0 {
            return false;
        }
        if (*vma).vm_file != (*vmg).file {
            return false;
        }
        if !is_mergeable_vm_userfaultfd_ctx(vma, ptr::null()) {
            return false;
        }
        anon_vma_name_eq(anon_vma_name(vma), (*vmg).anon_name)
    }
}

#[inline(never)]
#[export_name = "is_mergeable_anon_vma"]
pub(crate) unsafe extern "C" fn is_mergeable_anon_vma_exact(
    vmg: *mut VmaMergeStruct,
    merge_next: bool,
) -> bool {
    unsafe {
        let tgt = if merge_next { (*vmg).next } else { (*vmg).prev };
        let src = (*vmg).middle;
        let tgt_anon = (*tgt).anon_vma;
        let src_anon = (*vmg).anon_vma;

        if tgt_anon.is_null() && !src_anon.is_null() {
            if !src.is_null() && vma_is_fork_child_exact(src) {
                return false;
            }
            let copied_from = (*vmg).copied_from;
            if !copied_from.is_null() && vma_is_fork_child_exact(copied_from) {
                return false;
            }
            return true;
        }
        if !tgt_anon.is_null() && src_anon.is_null() {
            return !vma_is_fork_child_exact(tgt);
        }
        src_anon == tgt_anon
    }
}

#[inline(never)]
#[export_name = "needs_adjacent_anon_pgoff"]
pub(crate) unsafe extern "C" fn needs_adjacent_anon_pgoff_exact(
    vmg: *const VmaMergeStruct,
) -> bool {
    unsafe {
        !(*vmg).file.is_null()
            && (*vmg).vma_flags & VM_MAYWRITE != 0
            && (*vmg).vma_flags & VM_SHARED == 0
    }
}

unsafe fn can_vma_merge_before(vmg: *mut VmaMergeStruct) -> bool {
    unsafe {
        if !is_mergeable_vma_exact(vmg, true) {
            return false;
        }
        if !is_mergeable_anon_vma_exact(vmg, true) {
            return false;
        }
        if vmg_end_pgoff(vmg) != vma_start_pgoff((*vmg).next) {
            return false;
        }
        if needs_adjacent_anon_pgoff_exact(vmg)
            && vmg_end_anon_pgoff(vmg) != vma_start_anon_pgoff((*vmg).next)
        {
            return false;
        }
        true
    }
}

unsafe fn can_vma_merge_after(vmg: *mut VmaMergeStruct) -> bool {
    unsafe {
        if !is_mergeable_vma_exact(vmg, false) {
            return false;
        }
        if !is_mergeable_anon_vma_exact(vmg, false) {
            return false;
        }
        if vma_end_pgoff((*vmg).prev) != vmg_start_pgoff(vmg) {
            return false;
        }
        if needs_adjacent_anon_pgoff_exact(vmg)
            && vma_end_anon_pgoff((*vmg).prev) != vmg_start_anon_pgoff(vmg)
        {
            return false;
        }
        true
    }
}

#[inline(never)]
#[export_name = "can_vma_merge_left"]
pub(crate) unsafe extern "C" fn can_vma_merge_left_exact(vmg: *mut VmaMergeStruct) -> bool {
    unsafe {
        !(*vmg).prev.is_null()
            && vm_end((*vmg).prev) == (*vmg).start
            && can_vma_merge_after(vmg)
    }
}

#[inline(never)]
#[export_name = "can_vma_merge_right"]
pub(crate) unsafe extern "C" fn can_vma_merge_right_exact(
    vmg: *mut VmaMergeStruct,
    can_merge_left: bool,
) -> bool {
    unsafe {
        let next = (*vmg).next;
        if next.is_null() || (*vmg).end != vm_start(next) || !can_vma_merge_before(vmg) {
            return false;
        }
        if !can_merge_left {
            return true;
        }
        let prev = (*vmg).prev;
        (*prev).anon_vma.is_null()
            || (*next).anon_vma.is_null()
            || (*prev).anon_vma == (*next).anon_vma
    }
}

/* -------------------------------------------------------------------------
 * Rmap and file linkage.
 * ------------------------------------------------------------------------- */

unsafe fn __vma_link_file_impl(
    vma: *mut bindings::vm_area_struct,
    mapping: *mut bindings::address_space,
) {
    unsafe {
        if vma_is_shared_maywrite_impl(vma) {
            mapping_allow_writable(mapping);
        }
        flush_dcache_mmap_lock(mapping);
        mapping_rmap_tree_insert(vma, mapping);
        flush_dcache_mmap_unlock(mapping);
    }
}

#[inline(never)]
#[export_name = "anon_rmap_tree_pre_update_vma"]
pub(crate) unsafe extern "C" fn anon_rmap_tree_pre_update_vma_exact(
    vma: *mut bindings::vm_area_struct,
) {
    unsafe {
        let head = core::ptr::addr_of_mut!((*vma).anon_vma_chain);
        let mut pos = (*head).next;
        while pos != head {
            let avc = avc_from_same_vma(pos);
            anon_rmap_tree_remove(
                avc as *mut bindings::anon_vma_chain,
                (*avc).anon_vma as *mut bindings::anon_vma,
            );
            pos = (*pos).next;
        }
    }
}

#[inline(never)]
#[export_name = "anon_rmap_tree_post_update_vma"]
pub(crate) unsafe extern "C" fn anon_rmap_tree_post_update_vma_exact(
    vma: *mut bindings::vm_area_struct,
) {
    unsafe {
        let head = core::ptr::addr_of_mut!((*vma).anon_vma_chain);
        let mut pos = (*head).next;
        while pos != head {
            let avc = avc_from_same_vma(pos);
            anon_rmap_tree_insert(
                avc as *mut bindings::anon_vma_chain,
                (*avc).anon_vma as *mut bindings::anon_vma,
            );
            pos = (*pos).next;
        }
    }
}

/* -------------------------------------------------------------------------
 * vma_prepare/vma_complete composition.
 * ------------------------------------------------------------------------- */

unsafe fn init_multi_vma_prep(
    vp: *mut VmaPrepare,
    vma: *mut bindings::vm_area_struct,
    vmg: *mut VmaMergeStruct,
) {
    unsafe {
        ptr::write_bytes(vp as *mut u8, 0, core::mem::size_of::<VmaPrepare>());
        (*vp).vma = vma;
        (*vp).anon_vma = (*vma).anon_vma;

        let mut remove_slot = core::ptr::addr_of_mut!((*vp).remove);
        if !vmg.is_null() && vmg_flag(vmg, VMG_REMOVE_MIDDLE) {
            *remove_slot = (*vmg).middle;
            remove_slot = core::ptr::addr_of_mut!((*vp).remove2);
        }
        if !vmg.is_null() && vmg_flag(vmg, VMG_REMOVE_NEXT) {
            *remove_slot = (*vmg).next;
        }

        let adjust = if !vmg.is_null() && vmg_flag(vmg, VMG_ADJUST_MIDDLE_START) {
            (*vmg).middle
        } else if !vmg.is_null() && vmg_flag(vmg, VMG_ADJUST_NEXT_START) {
            (*vmg).next
        } else {
            ptr::null_mut()
        };
        (*vp).adj_next = adjust;
        if (*vp).anon_vma.is_null() && !adjust.is_null() {
            (*vp).anon_vma = (*adjust).anon_vma;
        }

        (*vp).file = (*vma).vm_file;
        if !(*vp).file.is_null() {
            (*vp).mapping = (*(*vp).file).f_mapping;
        }
        if !vmg.is_null() && vmg_flag(vmg, VMG_SKIP_VMA_UPROBE) {
            (*vp).skip_vma_uprobe = true;
        }
    }
}

unsafe fn init_vma_prep(vp: *mut VmaPrepare, vma: *mut bindings::vm_area_struct) {
    unsafe { init_multi_vma_prep(vp, vma, ptr::null_mut()) };
}

#[inline(never)]
#[export_name = "vma_prepare"]
pub(crate) unsafe extern "C" fn vma_prepare_exact(vp: *mut VmaPrepare) {
    unsafe {
        if !(*vp).file.is_null() {
            uprobe_munmap((*vp).vma, vm_start((*vp).vma), vm_end((*vp).vma));
            if !(*vp).adj_next.is_null() {
                uprobe_munmap((*vp).adj_next, vm_start((*vp).adj_next), vm_end((*vp).adj_next));
            }
            i_mmap_lock_write((*vp).mapping);
            if !(*vp).insert.is_null() && !(*(*vp).insert).vm_file.is_null() {
                __vma_link_file_impl((*vp).insert, (*(*(*vp).insert).vm_file).f_mapping);
            }
        }

        if !(*vp).anon_vma.is_null() {
            anon_vma_lock_write((*vp).anon_vma);
            anon_rmap_tree_pre_update_vma_exact((*vp).vma);
            if !(*vp).adj_next.is_null() {
                anon_rmap_tree_pre_update_vma_exact((*vp).adj_next);
            }
        }

        if !(*vp).file.is_null() {
            flush_dcache_mmap_lock((*vp).mapping);
            mapping_rmap_tree_remove((*vp).vma, (*vp).mapping);
            if !(*vp).adj_next.is_null() {
                mapping_rmap_tree_remove((*vp).adj_next, (*vp).mapping);
            }
        }
    }
}

#[inline(never)]
#[export_name = "vma_complete"]
pub(crate) unsafe extern "C" fn vma_complete_exact(
    vp: *mut VmaPrepare,
    vmi: *mut bindings::vma_iterator,
    mm: *mut bindings::mm_struct,
) {
    unsafe {
        if !(*vp).file.is_null() {
            if !(*vp).adj_next.is_null() {
                mapping_rmap_tree_insert((*vp).adj_next, (*vp).mapping);
            }
            mapping_rmap_tree_insert((*vp).vma, (*vp).mapping);
            flush_dcache_mmap_unlock((*vp).mapping);
        }

        if !(*vp).remove.is_null() && !(*vp).file.is_null() {
            remove_shared_vm_struct_exact((*vp).remove, (*vp).mapping);
            if !(*vp).remove2.is_null() {
                remove_shared_vm_struct_exact((*vp).remove2, (*vp).mapping);
            }
        } else if !(*vp).insert.is_null() {
            vma_iter_store_new_impl(vmi, (*vp).insert);
            *mm_map_count(mm) = (*mm_map_count(mm)).wrapping_add(1);
        }

        if !(*vp).anon_vma.is_null() {
            anon_rmap_tree_post_update_vma_exact((*vp).vma);
            if !(*vp).adj_next.is_null() {
                anon_rmap_tree_post_update_vma_exact((*vp).adj_next);
            }
            anon_vma_unlock_write((*vp).anon_vma);
        }

        if !(*vp).file.is_null() {
            i_mmap_unlock_write((*vp).mapping);
            if !(*vp).skip_vma_uprobe {
                uprobe_mmap((*vp).vma);
                if !(*vp).adj_next.is_null() {
                    uprobe_mmap((*vp).adj_next);
                }
            }
        }

        while !(*vp).remove.is_null() {
            crate::vma_munmap::vma_mark_detached((*vp).remove);
            if !(*vp).file.is_null() {
                uprobe_munmap((*vp).remove, vm_start((*vp).remove), vm_end((*vp).remove));
                fput((*vp).file);
            }
            if !(*(*vp).remove).anon_vma.is_null() {
                unlink_anon_vmas((*vp).remove);
            }
            *mm_map_count(mm) = (*mm_map_count(mm)).wrapping_sub(1);
            mpol_put(vma_policy((*vp).remove));
            vm_area_free((*vp).remove);

            if (*vp).remove2.is_null() {
                break;
            }
            (*vp).remove = (*vp).remove2;
            (*vp).remove2 = ptr::null_mut();
        }
        if !(*vp).insert.is_null() && !(*vp).file.is_null() {
            uprobe_mmap((*vp).insert);
        }
    }
}

/* -------------------------------------------------------------------------
 * Splitting.
 * ------------------------------------------------------------------------- */

#[inline(never)]
#[export_name = "check_split"]
pub(crate) unsafe extern "C" fn check_split_exact(
    vma: *mut bindings::vm_area_struct,
    addr: c_ulong,
) -> c_int {
    unsafe {
        let ops = (*vma).vm_ops;
        if ops.is_null() {
            return 0;
        }
        if let Some(may_split) = (*ops).may_split {
            return may_split(vma, addr);
        }
        0
    }
}

#[inline(never)]
#[export_name = "__split_vma"]
pub(crate) unsafe extern "C" fn split_vma_inner(
    vmi: *mut bindings::vma_iterator,
    vma: *mut bindings::vm_area_struct,
    addr: c_ulong,
    new_below: c_int,
) -> c_int {
    unsafe {
        let mut err = check_split_exact(vma, addr);
        if err != 0 {
            return err;
        }

        crate::vma_munmap::vma_start_write(vma);
        let new = vm_area_dup(vma);
        if new.is_null() {
            return -ENOMEM;
        }

        if new_below != 0 {
            set_vm_end(new, addr);
        } else {
            set_vm_start(new, addr);
            vma_add_pgoff_exact(new, linear_page_delta(vma, addr));
        }

        err = -ENOMEM;
        vma_iter_config(vmi, vm_start(new), vm_end(new));
        if vma_iter_prealloc(vmi, new) != 0 {
            vm_area_free(new);
            return err;
        }

        err = vma_dup_policy(vma, new);
        if err != 0 {
            vma_iter_free(vmi);
            vm_area_free(new);
            return err;
        }

        err = anon_vma_clone(new, vma, VMA_OP_SPLIT);
        if err != 0 {
            mpol_put(vma_policy(new));
            vma_iter_free(vmi);
            vm_area_free(new);
            return err;
        }

        if !(*new).vm_file.is_null() {
            get_file((*new).vm_file);
        }
        if !(*new).vm_ops.is_null() {
            if let Some(open) = (*(*new).vm_ops).open {
                open(new);
            }
        }

        crate::vma_munmap::vma_start_write(new);
        let mut vp = VmaPrepare::zeroed();
        init_vma_prep(core::ptr::addr_of_mut!(vp), vma);
        vp.insert = new;
        vma_prepare_exact(core::ptr::addr_of_mut!(vp));

        vma_adjust_trans_huge(vma, vm_start(vma), addr, ptr::null_mut());
        if is_vm_hugetlb_page(vma) {
            hugetlb_split(vma, addr);
        }

        if new_below != 0 {
            set_vm_start(vma, addr);
            vma_add_pgoff_exact(vma, linear_page_delta(new, addr));
        } else {
            set_vm_end(vma, addr);
        }

        vma_complete_exact(core::ptr::addr_of_mut!(vp), vmi, (*vma).vm_mm);

        if new_below != 0 {
            let _ = crate::vma_munmap::vma_next(vmi);
        } else {
            let _ = crate::vma_munmap::vma_prev(vmi);
        }
        0
    }
}

#[no_mangle]
pub unsafe extern "C" fn split_vma(
    vmi: *mut bindings::vma_iterator,
    vma: *mut bindings::vm_area_struct,
    addr: c_ulong,
    new_below: c_int,
) -> c_int {
    unsafe {
        if *mm_map_count((*vma).vm_mm) >= get_sysctl_max_map_count_impl() {
            return -ENOMEM;
        }
        split_vma_inner(vmi, vma, addr, new_below)
    }
}

/* -------------------------------------------------------------------------
 * Merge implementation.
 * ------------------------------------------------------------------------- */

#[inline(never)]
#[export_name = "dup_anon_vma"]
pub(crate) unsafe extern "C" fn dup_anon_vma_exact(
    dst: *mut bindings::vm_area_struct,
    src: *mut bindings::vm_area_struct,
    dup: *mut *mut bindings::vm_area_struct,
) -> c_int {
    unsafe {
        if !(*src).anon_vma.is_null() && (*dst).anon_vma.is_null() {
            (*dst).anon_vma = (*src).anon_vma;
            let ret = anon_vma_clone(dst, src, VMA_OP_MERGE_UNFAULTED);
            if ret != 0 {
                return ret;
            }
            *dup = dst;
        }
        0
    }
}

#[inline(never)]
#[export_name = "propagate_sticky_flags"]
pub(crate) unsafe extern "C" fn propagate_sticky_flags_exact(
    vmg: *mut VmaMergeStruct,
    vma: *mut bindings::vm_area_struct,
) {
    unsafe {
        let sticky = vma_flags_raw(vma) & VMA_STICKY_FLAGS;
        (*vmg).vma_flags |= sticky;
    }
}

unsafe fn commit_sticky_flags(vmg: *mut VmaMergeStruct) {
    unsafe {
        let sticky = (*vmg).vma_flags & VMA_STICKY_FLAGS;
        let target = (*vmg).target;
        write_vma_flags_raw(target, vma_flags_raw(target) | sticky);
    }
}

unsafe fn vmg_adjust_set_range(vmg: *mut VmaMergeStruct) {
    unsafe {
        if vmg_flag(vmg, VMG_ADJUST_MIDDLE_START) {
            let middle = (*vmg).middle;
            let delta = (*vmg).end.wrapping_sub(vm_start(middle));
            __vma_set_range(middle, (*vmg).end, vm_end(middle));
            vma_add_pgoff_exact(middle, delta >> PAGE_SHIFT);
        } else if vmg_flag(vmg, VMG_ADJUST_NEXT_START) {
            let next = (*vmg).next;
            let delta = vm_start(next).wrapping_sub((*vmg).end);
            __vma_set_range(next, (*vmg).end, vm_end(next));
            vma_sub_pgoff_impl(next, delta >> PAGE_SHIFT);
        }
    }
}

#[inline(never)]
#[export_name = "commit_merge"]
pub(crate) unsafe extern "C" fn commit_merge_exact(vmg: *mut VmaMergeStruct) -> c_int {
    unsafe {
        let vma = if vmg_flag(vmg, VMG_ADJUST_NEXT_START) {
            vma_iter_config((*vmg).vmi, (*vmg).end, vm_end((*vmg).next));
            (*vmg).middle
        } else {
            vma_iter_config((*vmg).vmi, (*vmg).start, (*vmg).end);
            (*vmg).target
        };

        let mut vp = VmaPrepare::zeroed();
        init_multi_vma_prep(core::ptr::addr_of_mut!(vp), vma, vmg);

        if vma_iter_prealloc((*vmg).vmi, vma) != 0 {
            return -ENOMEM;
        }

        vma_prepare_exact(core::ptr::addr_of_mut!(vp));
        commit_sticky_flags(vmg);
        vma_adjust_trans_huge(
            vma,
            (*vmg).start,
            (*vmg).end,
            if vmg_flag(vmg, VMG_ADJUST_MIDDLE_START) {
                (*vmg).middle
            } else {
                ptr::null_mut()
            },
        );
        vma_set_range(
            vma,
            (*vmg).start,
            (*vmg).end,
            vmg_start_pgoff(vmg),
            vmg_start_anon_pgoff(vmg),
        );
        vmg_adjust_set_range(vmg);
        vma_iter_store_overwrite_exact((*vmg).vmi, (*vmg).target);
        vma_complete_exact(core::ptr::addr_of_mut!(vp), (*vmg).vmi, (*vma).vm_mm);
        0
    }
}

unsafe fn can_merge_remove_vma(vma: *mut bindings::vm_area_struct) -> bool {
    unsafe { (*vma).vm_ops.is_null() || (*(*vma).vm_ops).close.is_none() }
}

unsafe fn vma_merge_existing_range_impl(vmg: *mut VmaMergeStruct) -> *mut bindings::vm_area_struct {
    unsafe {
        let middle = (*vmg).middle;
        let prev = (*vmg).prev;
        let mut next: *mut bindings::vm_area_struct = ptr::null_mut();
        let mut anon_dup: *mut bindings::vm_area_struct = ptr::null_mut();
        let start = (*vmg).start;
        let end = (*vmg).end;
        let left_side = !middle.is_null() && start == vm_start(middle);
        let right_side = !middle.is_null() && end == vm_end(middle);
        let err: c_int;

        mmap_assert_write_locked((*vmg).mm);
        (*vmg).state = VMA_MERGE_NOMERGE;

        if (*vmg).vma_flags & VM_SPECIAL != 0 || (!left_side && !right_side) {
            return ptr::null_mut();
        }

        let merge_left = if left_side { can_vma_merge_left_exact(vmg) } else { false };
        let mut merge_right = false;
        if right_side {
            next = vma_iter_next_range((*vmg).vmi);
            (*vmg).next = next;
            let _ = vma_iter_prev_range((*vmg).vmi);
            merge_right = can_vma_merge_right_exact(vmg, merge_left);
        }

        if merge_left {
            let _ = crate::vma_munmap::vma_prev((*vmg).vmi);
        } else if !merge_right {
            return ptr::null_mut();
        }

        let mut merge_both = merge_left && merge_right;
        if left_side && right_side {
            vmg_set_flag(vmg, VMG_REMOVE_MIDDLE);
        } else {
            vmg_clear_flag(vmg, VMG_REMOVE_MIDDLE);
        }

        if vmg_flag(vmg, VMG_REMOVE_MIDDLE) && !can_merge_remove_vma(middle) {
            return ptr::null_mut();
        }
        if !vmg_flag(vmg, VMG_REMOVE_MIDDLE)
            && check_split_exact(middle, if left_side { end } else { start }) != 0
        {
            return ptr::null_mut();
        }

        if merge_both {
            vmg_set_flag(vmg, VMG_REMOVE_NEXT);
        } else {
            vmg_clear_flag(vmg, VMG_REMOVE_NEXT);
        }
        if vmg_flag(vmg, VMG_REMOVE_NEXT) && !can_merge_remove_vma(next) {
            vmg_clear_flag(vmg, VMG_REMOVE_NEXT);
            merge_right = false;
            merge_both = false;
        }

        crate::vma_munmap::vma_start_write(middle);
        propagate_sticky_flags_exact(vmg, middle);

        if merge_right {
            crate::vma_munmap::vma_start_write(next);
            (*vmg).target = next;
            propagate_sticky_flags_exact(vmg, next);
        }
        if merge_left {
            crate::vma_munmap::vma_start_write(prev);
            (*vmg).target = prev;
            propagate_sticky_flags_exact(vmg, prev);
        }

        if merge_both {
            (*vmg).start = vm_start(prev);
            (*vmg).end = vm_end(next);
            (*vmg).pgoff = vma_start_pgoff(prev);
            (*vmg).anon_pgoff = vma_start_anon_pgoff(prev);
            let src = if !(*next).anon_vma.is_null() { next } else { middle };
            err = dup_anon_vma_exact(prev, src, core::ptr::addr_of_mut!(anon_dup));
        } else if merge_left {
            (*vmg).start = vm_start(prev);
            (*vmg).pgoff = vma_start_pgoff(prev);
            (*vmg).anon_pgoff = vma_start_anon_pgoff(prev);
            if !vmg_flag(vmg, VMG_REMOVE_MIDDLE) {
                vmg_set_flag(vmg, VMG_ADJUST_MIDDLE_START);
            }
            err = dup_anon_vma_exact(prev, middle, core::ptr::addr_of_mut!(anon_dup));
        } else {
            let pglen = vmg_pages(vmg);
            if vmg_flag(vmg, VMG_REMOVE_MIDDLE) {
                (*vmg).end = vm_end(next);
                (*vmg).pgoff = vma_start_pgoff(next).wrapping_sub(pglen);
                (*vmg).anon_pgoff = vma_start_anon_pgoff(next).wrapping_sub(pglen);
            } else {
                vmg_set_flag(vmg, VMG_ADJUST_NEXT_START);
                (*vmg).start = vm_start(middle);
                (*vmg).end = start;
                (*vmg).pgoff = vma_start_pgoff(middle);
                (*vmg).anon_pgoff = vma_start_anon_pgoff(middle);
            }
            err = dup_anon_vma_exact(next, middle, core::ptr::addr_of_mut!(anon_dup));
        }

        if err != 0 || commit_merge_exact(vmg) != 0 {
            vma_iter_set((*vmg).vmi, start);
            let _ = vma_iter_load((*vmg).vmi);
            if !anon_dup.is_null() {
                unlink_anon_vmas(anon_dup);
            }
            if !vmg_flag(vmg, VMG_GIVE_UP_ON_OOM) {
                (*vmg).state = VMA_MERGE_ERROR_NOMEM;
            }
            return ptr::null_mut();
        }

        khugepaged_enter_vma((*vmg).target, (*vmg).vma_flags);
        (*vmg).state = VMA_MERGE_SUCCESS;
        (*vmg).target
    }
}

#[no_mangle]
pub unsafe extern "C" fn vma_merge_new_range(vmg: *mut VmaMergeStruct) -> *mut bindings::vm_area_struct {
    unsafe {
        let prev = (*vmg).prev;
        let next = (*vmg).next;
        let end = (*vmg).end;
        let mut move_iter_back = false;

        mmap_assert_write_locked((*vmg).mm);
        (*vmg).state = VMA_MERGE_NOMERGE;

        if (*vmg).vma_flags & VM_SPECIAL != 0 || (prev.is_null() && next.is_null()) {
            return ptr::null_mut();
        }

        let can_left = can_vma_merge_left_exact(vmg);
        let can_right = !vmg_flag(vmg, VMG_JUST_EXPAND) && can_vma_merge_right_exact(vmg, can_left);

        if can_right {
            (*vmg).end = vm_end(next);
            (*vmg).target = next;
        }
        if can_left {
            (*vmg).start = vm_start(prev);
            (*vmg).target = prev;
            (*vmg).pgoff = vma_start_pgoff(prev);
            (*vmg).anon_pgoff = vma_start_anon_pgoff(prev);
            if can_right && !can_merge_remove_vma(next) {
                (*vmg).end = end;
            }
            if !vmg_flag(vmg, VMG_JUST_EXPAND) {
                move_iter_back = true;
            }
        }

        if !can_left && !can_right {
            return ptr::null_mut();
        }
        if move_iter_back {
            let _ = crate::vma_munmap::vma_prev((*vmg).vmi);
        }

        if vma_expand(vmg) != 0 {
            if move_iter_back {
                let _ = vma_iter_next_range((*vmg).vmi);
            }
            return ptr::null_mut();
        }

        khugepaged_enter_vma((*vmg).target, (*vmg).vma_flags);
        (*vmg).state = VMA_MERGE_SUCCESS;
        (*vmg).target
    }
}

unsafe fn vma_merge_copied_range_impl(vmg: *mut VmaMergeStruct) -> *mut bindings::vm_area_struct {
    unsafe {
        (*vmg).copied_from = (*vmg).middle;
        (*vmg).middle = ptr::null_mut();
        if vma_has_uffd_without_event_remap((*vmg).copied_from) {
            return ptr::null_mut();
        }
        vma_merge_new_range(vmg)
    }
}

#[no_mangle]
pub unsafe extern "C" fn vma_expand(vmg: *mut VmaMergeStruct) -> c_int {
    unsafe {
        let mut anon_dup: *mut bindings::vm_area_struct = ptr::null_mut();
        let target = (*vmg).target;
        let next = (*vmg).next;
        let mut remove_next = false;
        let mut ret = 0;

        mmap_assert_write_locked((*vmg).mm);
        crate::vma_munmap::vma_start_write(target);
        if !next.is_null() && target != next && (*vmg).end == vm_end(next) {
            remove_next = true;
        }

        propagate_sticky_flags_exact(vmg, target);
        if remove_next {
            ret = dup_anon_vma_exact(target, next, core::ptr::addr_of_mut!(anon_dup));
        }
        if ret == 0 && !(*vmg).copied_from.is_null() {
            ret = dup_anon_vma_exact(target, (*vmg).copied_from, core::ptr::addr_of_mut!(anon_dup));
        }
        if ret != 0 {
            if !anon_dup.is_null() {
                unlink_anon_vmas(anon_dup);
            }
            if !vmg_flag(vmg, VMG_GIVE_UP_ON_OOM) {
                (*vmg).state = VMA_MERGE_ERROR_NOMEM;
            }
            return -ENOMEM;
        }

        if remove_next {
            crate::vma_munmap::vma_start_write(next);
            vmg_set_flag(vmg, VMG_REMOVE_NEXT);
            propagate_sticky_flags_exact(vmg, next);
        }
        if commit_merge_exact(vmg) != 0 {
            if !anon_dup.is_null() {
                unlink_anon_vmas(anon_dup);
            }
            if !vmg_flag(vmg, VMG_GIVE_UP_ON_OOM) {
                (*vmg).state = VMA_MERGE_ERROR_NOMEM;
            }
            return -ENOMEM;
        }
        0
    }
}

#[no_mangle]
pub unsafe extern "C" fn vma_shrink(
    vmi: *mut bindings::vma_iterator,
    vma: *mut bindings::vm_area_struct,
    end: c_ulong,
) -> c_int {
    unsafe {
        vma_iter_config(vmi, end, vm_end(vma));
        if vma_iter_prealloc(vmi, ptr::null_mut()) != 0 {
            return -ENOMEM;
        }
        crate::vma_munmap::vma_start_write(vma);
        let mut vp = VmaPrepare::zeroed();
        init_vma_prep(core::ptr::addr_of_mut!(vp), vma);
        vma_prepare_exact(core::ptr::addr_of_mut!(vp));
        vma_adjust_trans_huge(vma, vm_start(vma), end, ptr::null_mut());
        vma_iter_clear(vmi);
        __vma_set_range(vma, vm_start(vma), end);
        vma_complete_exact(core::ptr::addr_of_mut!(vp), vmi, (*vma).vm_mm);
        0
    }
}

/* -------------------------------------------------------------------------
 * vma_modify family.
 * ------------------------------------------------------------------------- */

unsafe fn vmg_nomem(vmg: *const VmaMergeStruct) -> bool {
    unsafe { (*vmg).state == VMA_MERGE_ERROR_NOMEM }
}

unsafe fn vmg_vma_state(
    vmi: *mut bindings::vma_iterator,
    prev: *mut bindings::vm_area_struct,
    vma: *mut bindings::vm_area_struct,
    start: c_ulong,
    end: c_ulong,
) -> VmaMergeStruct {
    unsafe {
        VmaMergeStruct {
            mm: (*vma).vm_mm,
            vmi,
            prev,
            middle: vma,
            next: ptr::null_mut(),
            target: ptr::null_mut(),
            start,
            end,
            pgoff: linear_page_index(vma, start),
            anon_pgoff: linear_anon_page_index_exact(vma, start),
            vma_flags: vma_flags_raw(vma),
            file: (*vma).vm_file,
            anon_vma: (*vma).anon_vma,
            policy: vma_policy(vma),
            anon_name: anon_vma_name(vma),
            state: VMA_MERGE_START,
            copied_from: ptr::null_mut(),
            bool_bits: 0,
        }
    }
}

#[inline(never)]
#[export_name = "vma_modify"]
pub(crate) unsafe extern "C" fn vma_modify_exact(vmg: *mut VmaMergeStruct) -> *mut bindings::vm_area_struct {
    unsafe {
        let vma = (*vmg).middle;
        let start = (*vmg).start;
        let end = (*vmg).end;

        let merged = vma_merge_existing_range_impl(vmg);
        if !merged.is_null() {
            return merged;
        }
        if vmg_nomem(vmg) {
            return err_ptr(-(ENOMEM as c_long));
        }

        if vm_start(vma) < start {
            let err = split_vma((*vmg).vmi, vma, start, 1);
            if err != 0 {
                return err_ptr(err as c_long);
            }
        }
        if vm_end(vma) > end {
            let err = split_vma((*vmg).vmi, vma, end, 0);
            if err != 0 {
                return err_ptr(err as c_long);
            }
        }
        vma
    }
}

#[no_mangle]
pub unsafe extern "C" fn vma_modify_flags(
    vmi: *mut bindings::vma_iterator,
    prev: *mut bindings::vm_area_struct,
    vma: *mut bindings::vm_area_struct,
    start: c_ulong,
    end: c_ulong,
    vma_flags_ptr: *mut bindings::vma_flags_t,
) -> *mut bindings::vm_area_struct {
    unsafe {
        let mut vmg = vmg_vma_state(vmi, prev, vma, start, end);
        vmg.vma_flags = (*vma_flags_ptr).__vma_flags[0];
        let ret = vma_modify_exact(core::ptr::addr_of_mut!(vmg));
        if is_err_vma(ret) {
            return ret;
        }
        if vmg.state == VMA_MERGE_SUCCESS {
            (*vma_flags_ptr).__vma_flags[0] = vma_flags_raw(ret);
        }
        ret
    }
}

#[no_mangle]
pub unsafe extern "C" fn vma_modify_name(
    vmi: *mut bindings::vma_iterator,
    prev: *mut bindings::vm_area_struct,
    vma: *mut bindings::vm_area_struct,
    start: c_ulong,
    end: c_ulong,
    new_name: *mut bindings::anon_vma_name,
) -> *mut bindings::vm_area_struct {
    unsafe {
        let mut vmg = vmg_vma_state(vmi, prev, vma, start, end);
        vmg.anon_name = new_name as *mut c_void;
        vma_modify_exact(core::ptr::addr_of_mut!(vmg))
    }
}

#[no_mangle]
pub unsafe extern "C" fn vma_modify_policy(
    vmi: *mut bindings::vma_iterator,
    prev: *mut bindings::vm_area_struct,
    vma: *mut bindings::vm_area_struct,
    start: c_ulong,
    end: c_ulong,
    new_pol: *mut bindings::mempolicy,
) -> *mut bindings::vm_area_struct {
    unsafe {
        let mut vmg = vmg_vma_state(vmi, prev, vma, start, end);
        vmg.policy = new_pol as *mut c_void;
        vma_modify_exact(core::ptr::addr_of_mut!(vmg))
    }
}

#[no_mangle]
pub unsafe extern "C" fn vma_modify_flags_uffd(
    vmi: *mut bindings::vma_iterator,
    prev: *mut bindings::vm_area_struct,
    vma: *mut bindings::vm_area_struct,
    start: c_ulong,
    end: c_ulong,
    vma_flags: *const bindings::vma_flags_t,
    _new_ctx: bindings::vm_userfaultfd_ctx,
    give_up_on_oom: bool,
) -> *mut bindings::vm_area_struct {
    unsafe {
        let mut vmg = vmg_vma_state(vmi, prev, vma, start, end);
        vmg.vma_flags = (*vma_flags).__vma_flags[0];
        if give_up_on_oom {
            vmg.bool_bits |= VMG_GIVE_UP_ON_OOM;
        }
        vma_modify_exact(core::ptr::addr_of_mut!(vmg))
    }
}

#[no_mangle]
pub unsafe extern "C" fn vma_merge_extend(
    vmi: *mut bindings::vma_iterator,
    vma: *mut bindings::vm_area_struct,
    delta: c_ulong,
) -> *mut bindings::vm_area_struct {
    unsafe {
        let can_merge = !vma_test_any(vma, VM_PFNMAP | VM_DONTEXPAND | VM_MIXEDMAP)
            && !is_vm_hugetlb_page(vma);
        let start = if can_merge { vm_end(vma) } else { vm_start(vma) };
        let mut vmg = vmg_vma_state(vmi, vma, vma, start, vm_end(vma).wrapping_add(delta));
        vmg.middle = ptr::null_mut();
        if can_merge {
            vmg.next = crate::vma_munmap::vma_iter_next_rewind(vmi, ptr::null_mut());
            return vma_merge_new_range(core::ptr::addr_of_mut!(vmg));
        }
        let _ = crate::vma_munmap::vma_prev(vmi);
        vmg.target = vma;
        if vma_expand(core::ptr::addr_of_mut!(vmg)) != 0 {
            return ptr::null_mut();
        }
        vma
    }
}

/* -------------------------------------------------------------------------
 * unlink_file_vma batching.
 * ------------------------------------------------------------------------- */

#[no_mangle]
pub unsafe extern "C" fn unlink_file_vma_batch_init(vb: *mut UnlinkVmaFileBatch) {
    unsafe { (*vb).count = 0 };
}

#[inline(never)]
#[export_name = "unlink_file_vma_batch_process"]
pub(crate) unsafe extern "C" fn unlink_file_vma_batch_process_exact(vb: *mut UnlinkVmaFileBatch) {
    unsafe {
        let base = core::ptr::addr_of!((*vb).vmas) as *const *mut bindings::vm_area_struct;
        let first = core::ptr::read(base);
        let mapping = (*(*first).vm_file).f_mapping;
        i_mmap_lock_write(mapping);
        let mut i = 0;
        while i < (*vb).count {
            remove_shared_vm_struct_exact(core::ptr::read(base.add(i as usize)), mapping);
            i = i.wrapping_add(1);
        }
        i_mmap_unlock_write(mapping);
        (*vb).count = 0;
    }
}

#[no_mangle]
pub unsafe extern "C" fn unlink_file_vma_batch_add(
    vb: *mut UnlinkVmaFileBatch,
    vma: *mut bindings::vm_area_struct,
) {
    unsafe {
        if (*vma).vm_file.is_null() {
            return;
        }
        let base = core::ptr::addr_of_mut!((*vb).vmas) as *mut *mut bindings::vm_area_struct;
        if ((*vb).count > 0 && (*core::ptr::read(base)).vm_file != (*vma).vm_file)
            || (*vb).count == (*vb).vmas.len() as c_int
        {
            unlink_file_vma_batch_process_exact(vb);
        }
        core::ptr::write(base.add((*vb).count as usize), vma);
        (*vb).count = (*vb).count.wrapping_add(1);
    }
}

#[no_mangle]
pub unsafe extern "C" fn unlink_file_vma_batch_final(vb: *mut UnlinkVmaFileBatch) {
    unsafe {
        if (*vb).count > 0 {
            unlink_file_vma_batch_process_exact(vb);
        }
    }
}

/* -------------------------------------------------------------------------
 * copy_vma and anon-vma reuse.
 * ------------------------------------------------------------------------- */

#[inline(never)]
#[export_name = "vma_link_file"]
pub(crate) unsafe extern "C" fn vma_link_file_exact(
    vma: *mut bindings::vm_area_struct,
    hold_rmap_lock: bool,
) {
    unsafe {
        let file = (*vma).vm_file;
        if !file.is_null() {
            let mapping = (*file).f_mapping;
            i_mmap_lock_write(mapping);
            __vma_link_file_impl(vma, mapping);
            if !hold_rmap_lock {
                i_mmap_unlock_write(mapping);
            }
        }
    }
}

#[inline(never)]
#[export_name = "vma_link"]
pub(crate) unsafe extern "C" fn vma_link_exact(
    mm: *mut bindings::mm_struct,
    vma: *mut bindings::vm_area_struct,
) -> c_int {
    unsafe {
        let mut vmi = vma_iterator_init(mm, 0);
        vma_iter_config(core::ptr::addr_of_mut!(vmi), vm_start(vma), vm_end(vma));
        if vma_iter_prealloc(core::ptr::addr_of_mut!(vmi), vma) != 0 {
            return -ENOMEM;
        }
        crate::vma_munmap::vma_start_write(vma);
        vma_iter_store_new_impl(core::ptr::addr_of_mut!(vmi), vma);
        vma_link_file_exact(vma, false);
        *mm_map_count(mm) = (*mm_map_count(mm)).wrapping_add(1);
        0
    }
}

#[no_mangle]
pub unsafe extern "C" fn copy_vma(
    vmap: *mut *mut bindings::vm_area_struct,
    addr: c_ulong,
    len: c_ulong,
    pgoff: c_ulong,
    anon_pgoff: c_ulong,
    need_rmap_locks: *mut bool,
    keep_source: bool,
) -> *mut bindings::vm_area_struct {
    unsafe {
        let mut vma = *vmap;
        let old_vma_start = vm_start(vma);
        let mm = (*vma).vm_mm;
        let mut pgoff = pgoff;
        let mut anon_pgoff = anon_pgoff;
        let mut can_self_merge = false;
        let mut vmi = vma_iterator_init(mm, addr);
        let mut vmg = vmg_vma_state(core::ptr::addr_of_mut!(vmi), ptr::null_mut(), vma, addr, addr.wrapping_add(len));

        if (*vma).anon_vma.is_null() {
            anon_pgoff = addr >> PAGE_SHIFT;
            if vma_is_anonymous(vma) {
                pgoff = anon_pgoff;
                can_self_merge = true;
            }
        }
        if !(*vma).vm_file.is_null() {
            vmg.bool_bits |= VMG_SKIP_VMA_UPROBE;
        }

        let mut new_vma = find_vma_prev(mm, addr, core::ptr::addr_of_mut!(vmg.prev));
        if !new_vma.is_null() && vm_start(new_vma) < addr.wrapping_add(len) {
            return ptr::null_mut();
        }

        vmg.pgoff = pgoff;
        vmg.anon_pgoff = anon_pgoff;
        vmg.next = crate::vma_munmap::vma_iter_next_rewind(core::ptr::addr_of_mut!(vmi), ptr::null_mut());

        if can_self_merge && keep_source {
            if vmg.prev == vma {
                vmg.prev = ptr::null_mut();
            }
            if vmg.next == vma {
                vmg.next = ptr::null_mut();
            }
            can_self_merge = false;
        }
        let _ = can_self_merge;

        new_vma = vma_merge_copied_range_impl(core::ptr::addr_of_mut!(vmg));
        if !new_vma.is_null() {
            if vm_start(new_vma) < old_vma_start && vm_end(new_vma) > old_vma_start {
                *vmap = new_vma;
                vma = new_vma;
            }
            *need_rmap_locks = vma_start_pgoff(new_vma) <= vma_start_pgoff(vma);
        } else {
            new_vma = vm_area_dup(vma);
            if new_vma.is_null() {
                return ptr::null_mut();
            }
            vma_set_range(new_vma, addr, addr.wrapping_add(len), pgoff, anon_pgoff);
            if vma_dup_policy(vma, new_vma) != 0 {
                vm_area_free(new_vma);
                return ptr::null_mut();
            }
            if anon_vma_clone(new_vma, vma, VMA_OP_REMAP) != 0 {
                mpol_put(vma_policy(new_vma));
                vm_area_free(new_vma);
                return ptr::null_mut();
            }
            if !(*new_vma).vm_file.is_null() {
                get_file((*new_vma).vm_file);
            }
            if !(*new_vma).vm_ops.is_null() {
                if let Some(open) = (*(*new_vma).vm_ops).open {
                    open(new_vma);
                }
            }
            if vma_link_exact(mm, new_vma) != 0 {
                fixup_hugetlb_reservations(new_vma);
                vma_close_exact(new_vma);
                if !(*new_vma).vm_file.is_null() {
                    fput((*new_vma).vm_file);
                }
                unlink_anon_vmas(new_vma);
                mpol_put(vma_policy(new_vma));
                vm_area_free(new_vma);
                return ptr::null_mut();
            }
            *need_rmap_locks = false;
        }
        new_vma
    }
}

unsafe fn anon_vma_compatible(
    a: *mut bindings::vm_area_struct,
    b: *mut bindings::vm_area_struct,
) -> bool {
    unsafe {
        let diff = vma_flags_raw(a) ^ vma_flags_raw(b);
        if vm_end(a) != vm_start(b) {
            return false;
        }
        if !mpol_equal(vma_policy(a), vma_policy(b)) {
            return false;
        }
        if (*a).vm_file != (*b).vm_file {
            return false;
        }
        if diff & !(VM_ACCESS_FLAGS | VMA_IGNORE_MERGE_FLAGS) != 0 {
            return false;
        }
        if vma_end_pgoff(a) != vma_start_pgoff(b) {
            return false;
        }
        vma_end_anon_pgoff(a) == vma_start_anon_pgoff(b)
    }
}

#[inline(never)]
#[export_name = "reusable_anon_vma"]
pub(crate) unsafe extern "C" fn reusable_anon_vma_exact(
    old: *mut bindings::vm_area_struct,
    a: *mut bindings::vm_area_struct,
    b: *mut bindings::vm_area_struct,
) -> *mut bindings::anon_vma {
    unsafe {
        if anon_vma_compatible(a, b) {
            /* Pair with the release publication in __anon_vma_prepare().  On
             * x86 this is a plain single-copy load plus compiler ordering;
             * the fence must follow the load so dependent chain inspection
             * cannot be hoisted ahead of the published pointer read. */
            let anon_vma = read_once(core::ptr::addr_of!((*old).anon_vma));
            compiler_fence(core::sync::atomic::Ordering::Acquire);
            if !anon_vma.is_null()
                && list_is_singular(core::ptr::addr_of!((*old).anon_vma_chain))
            {
                return anon_vma;
            }
        }
        ptr::null_mut()
    }
}

#[no_mangle]
pub unsafe extern "C" fn find_mergeable_anon_vma(
    vma: *mut bindings::vm_area_struct,
) -> *mut bindings::anon_vma {
    unsafe {
        let mut anon_vma: *mut bindings::anon_vma = ptr::null_mut();
        let mut vmi = vma_iterator_init((*vma).vm_mm, vm_end(vma));
        let next = vma_iter_load(core::ptr::addr_of_mut!(vmi));
        if !next.is_null() {
            anon_vma = reusable_anon_vma_exact(next, vma, next);
            if !anon_vma.is_null() {
                return anon_vma;
            }
        }
        let _ = crate::vma_munmap::vma_prev(core::ptr::addr_of_mut!(vmi));
        let prev = crate::vma_munmap::vma_prev(core::ptr::addr_of_mut!(vmi));
        if !prev.is_null() {
            anon_vma = reusable_anon_vma_exact(prev, prev, vma);
        }
        anon_vma
    }
}

/* -------------------------------------------------------------------------
 * Dirty tracking.
 * ------------------------------------------------------------------------- */

unsafe fn vm_ops_needs_writenotify(vm_ops: *const bindings::vm_operations_struct) -> bool {
    unsafe {
        !vm_ops.is_null() && ((*vm_ops).page_mkwrite.is_some() || (*vm_ops).pfn_mkwrite.is_some())
    }
}

#[no_mangle]
pub unsafe extern "C" fn vma_needs_dirty_tracking(vma: *mut bindings::vm_area_struct) -> bool {
    unsafe {
        if !vma_is_shared_writable_exact(vma) {
            return false;
        }
        if vm_ops_needs_writenotify((*vma).vm_ops) {
            return true;
        }
        vma_fs_can_writeback_exact(vma)
    }
}

#[no_mangle]
pub unsafe extern "C" fn vma_wants_writenotify(
    vma: *mut bindings::vm_area_struct,
    vm_page_prot: bindings::pgprot_t,
) -> bool {
    unsafe {
        if !vma_is_shared_writable_exact(vma) {
            return false;
        }
        if vm_ops_needs_writenotify((*vma).vm_ops) {
            return true;
        }
        if vm_page_prot.pgprot != vma_pgprot_modify(vm_page_prot, vma_flags_raw(vma)).pgprot {
            return false;
        }
        if vma_soft_dirty_enabled(vma) && !is_vm_hugetlb_page(vma) {
            return true;
        }
        if userfaultfd_wp(vma) {
            return true;
        }
        vma_fs_can_writeback_exact(vma)
    }
}
