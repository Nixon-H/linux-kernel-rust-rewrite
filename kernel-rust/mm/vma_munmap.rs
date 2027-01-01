// SPDX-License-Identifier: GPL-2.0-only
//! mm/vma.c — munmap isolation/teardown, stack expansion, and VM insertion.
//!
//! Source-level transcription of the Linux 7.3.7 munmap machinery.  The
//! detached-VMA side maple tree, write/downgrade lock transition, PTE clearing
//! order, and per-VMA write-lock compositions are preserved explicitly.

#![allow(missing_docs)]
#![allow(dead_code)]
#![allow(unreachable_pub)]

use core::ffi::c_void;
use core::ptr;
use kernel::bindings;
use kernel::ffi::{c_int, c_long, c_ulong};

use crate::vma_abi::*;

/// x86-64/asm-generic mmu_gather storage: 128 bytes, 8-byte alignment in this
/// configuration.  bindgen exposes mmu_gather as opaque zero-sized storage, so
/// the exact backing object is represented explicitly and cast at extern calls.
#[repr(C, align(8))]
pub(crate) struct MmuGatherStorage([u8; 128]);

/* -------------------------------------------------------------------------
 * Iterator and VMA lock helper symbols present in the oracle object.
 * ------------------------------------------------------------------------- */

#[inline(never)]
#[export_name = "vma_next"]
pub(crate) unsafe extern "C" fn vma_next(
    vmi: *mut bindings::vma_iterator,
) -> *mut bindings::vm_area_struct {
    unsafe {
        bindings::mas_find(core::ptr::addr_of_mut!((*vmi).mas), c_ulong::MAX)
            as *mut bindings::vm_area_struct
    }
}

#[inline(never)]
#[export_name = "vma_prev"]
pub(crate) unsafe extern "C" fn vma_prev(
    vmi: *mut bindings::vma_iterator,
) -> *mut bindings::vm_area_struct {
    unsafe {
        bindings::mas_prev(core::ptr::addr_of_mut!((*vmi).mas), 0)
            as *mut bindings::vm_area_struct
    }
}

#[inline(never)]
#[export_name = "vma_iter_next_rewind"]
pub(crate) unsafe extern "C" fn vma_iter_next_rewind(
    vmi: *mut bindings::vma_iterator,
    pprev: *mut *mut bindings::vm_area_struct,
) -> *mut bindings::vm_area_struct {
    unsafe {
        let next = vma_next(vmi);
        let prev = vma_prev(vmi);
        if !prev.is_null() {
            let _ = vma_iter_next_range(vmi);
        }
        if !pprev.is_null() {
            *pprev = prev;
        }
        next
    }
}

#[inline(never)]
#[export_name = "vma_start_write"]
pub(crate) unsafe extern "C" fn vma_start_write(vma: *mut bindings::vm_area_struct) {
    unsafe { vma_start_write_impl(vma) };
}

#[inline(never)]
#[export_name = "vma_mark_detached"]
pub(crate) unsafe extern "C" fn vma_mark_detached(vma: *mut bindings::vm_area_struct) {
    unsafe { vma_mark_detached_impl(vma) };
}

#[inline(never)]
#[export_name = "vma_end_write_all"]
pub(crate) unsafe extern "C" fn vma_end_write_all(mm: *mut bindings::mm_struct) {
    unsafe { vma_end_write_all_impl(mm) };
}

/* -------------------------------------------------------------------------
 * Memory accounting helpers.
 * ------------------------------------------------------------------------- */

#[inline(never)]
#[export_name = "vm_unacct_memory"]
pub(crate) unsafe extern "C" fn vm_unacct_memory(pages: c_ulong) {
    unsafe {
        percpu_counter_add_batch(
            core::ptr::addr_of_mut!(vm_committed_as),
            (pages as i64).wrapping_neg(),
            read_once(core::ptr::addr_of!(vm_committed_as_batch)),
        );
    }
}

#[inline(never)]
#[export_name = "security_vm_enough_memory_mm"]
pub(crate) unsafe extern "C" fn security_vm_enough_memory_mm(
    mm: *mut bindings::mm_struct,
    pages: c_ulong,
) -> c_int {
    unsafe {
        let cap = cap_vm_enough_memory(mm, pages);
        __vm_enough_memory(mm, pages, if cap == 0 { 1 } else { 0 })
    }
}

/* -------------------------------------------------------------------------
 * Removal and unmapping primitives.
 * ------------------------------------------------------------------------- */

#[no_mangle]
pub unsafe extern "C" fn remove_vma(vma: *mut bindings::vm_area_struct) {
    unsafe {
        might_sleep();
        crate::vma_merge::vma_close_exact(vma);
        if !(*vma).vm_file.is_null() {
            fput((*vma).vm_file);
        }
        mpol_put(vma_policy(vma));
        vm_area_free(vma);
    }
}

#[no_mangle]
pub unsafe extern "C" fn unmap_region(unmap: *mut UnmapDesc) {
    unsafe {
        let mm = (*(*unmap).first).vm_mm;
        let mut tlb = MmuGatherStorage([0; 128]);
        let tlb_ptr = core::ptr::addr_of_mut!(tlb) as *mut bindings::mmu_gather;
        tlb_gather_mmu(tlb_ptr, mm);
        update_hiwater_rss(mm);
        unmap_vmas(tlb_ptr, unmap);
        mas_set((*unmap).mas, (*unmap).tree_reset);
        free_pgtables(tlb_ptr, unmap);
        tlb_finish_mmu(tlb_ptr);
    }
}

/* -------------------------------------------------------------------------
 * Detached-tree cleanup and completion.
 * ------------------------------------------------------------------------- */

unsafe fn vms_clear_ptes(
    vms: *mut VmaMunmapStruct,
    mas_detach: *mut bindings::ma_state,
    mm_wr_locked: bool,
) {
    unsafe {
        let mut unmap = UnmapDesc {
            mas: mas_detach,
            first: (*vms).vma,
            pg_start: (*vms).unmap_start,
            pg_end: (*vms).unmap_end,
            vma_start: (*vms).start,
            vma_end: (*vms).end,
            tree_end: (*vms).vma_count as c_ulong,
            tree_reset: 1,
            mm_wr_locked,
        };
        if !(*vms).clear_ptes {
            return;
        }
        mas_set(mas_detach, 1);
        unmap_region(core::ptr::addr_of_mut!(unmap));
        (*vms).clear_ptes = false;
    }
}

pub(crate) unsafe fn vms_clean_up_area(
    vms: *mut VmaMunmapStruct,
    mas_detach: *mut bindings::ma_state,
) {
    unsafe {
        if (*vms).nr_pages == 0 {
            return;
        }
        vms_clear_ptes(vms, mas_detach, true);
        mas_set(mas_detach, 0);
        loop {
            let vma = bindings::mas_find(mas_detach, c_ulong::MAX) as *mut bindings::vm_area_struct;
            if vma.is_null() {
                break;
            }
            crate::vma_merge::vma_close_exact(vma);
        }
    }
}

#[inline(never)]
#[export_name = "vms_complete_munmap_vmas"]
pub(crate) unsafe extern "C" fn vms_complete_munmap_vmas(
    vms: *mut VmaMunmapStruct,
    mas_detach: *mut bindings::ma_state,
) {
    unsafe {
        let mm = (*current_task()).mm;
        *mm_map_count(mm) = (*mm_map_count(mm)).wrapping_sub((*vms).vma_count);
        *mm_locked_vm(mm) = (*mm_locked_vm(mm)).wrapping_sub((*vms).locked_vm);
        if (*vms).unlock {
            mmap_write_downgrade_impl(mm);
        }

        if (*vms).nr_pages == 0 {
            return;
        }

        vms_clear_ptes(vms, mas_detach, !(*vms).unlock);
        update_hiwater_vm(mm);
        write_once(mm_total_vm(mm), read_once(mm_total_vm(mm)).wrapping_sub((*vms).nr_pages));
        *mm_exec_vm(mm) = (*mm_exec_vm(mm)).wrapping_sub((*vms).exec_vm);
        *mm_stack_vm(mm) = (*mm_stack_vm(mm)).wrapping_sub((*vms).stack_vm);
        *mm_data_vm(mm) = (*mm_data_vm(mm)).wrapping_sub((*vms).data_vm);

        mas_set(mas_detach, 0);
        loop {
            let vma = bindings::mas_find(mas_detach, c_ulong::MAX) as *mut bindings::vm_area_struct;
            if vma.is_null() {
                break;
            }
            remove_vma(vma);
        }

        vm_unacct_memory((*vms).nr_accounted);
        if (*vms).unlock {
            mmap_read_unlock_impl(mm);
        }
        __mt_destroy((*mas_detach).tree);
    }
}

#[inline(never)]
#[export_name = "reattach_vmas"]
pub(crate) unsafe extern "C" fn reattach_vmas(mas_detach: *mut bindings::ma_state) {
    unsafe {
        mas_set(mas_detach, 0);
        loop {
            let vma = bindings::mas_find(mas_detach, c_ulong::MAX) as *mut bindings::vm_area_struct;
            if vma.is_null() {
                break;
            }
            vma_mark_attached_impl(vma);
        }
        __mt_destroy((*mas_detach).tree);
    }
}

/* -------------------------------------------------------------------------
 * VMA gathering/splitting for munmap.
 * ------------------------------------------------------------------------- */

pub(crate) unsafe fn init_vma_munmap(
    vms: *mut VmaMunmapStruct,
    vmi: *mut bindings::vma_iterator,
    vma: *mut bindings::vm_area_struct,
    start: c_ulong,
    end: c_ulong,
    uf: *mut bindings::list_head,
    unlock: bool,
) {
    unsafe {
        (*vms).vmi = vmi;
        (*vms).vma = vma;
        if !vma.is_null() {
            (*vms).start = start;
            (*vms).end = end;
        } else {
            (*vms).start = 0;
            (*vms).end = 0;
        }
        (*vms).unlock = unlock;
        (*vms).uf = uf;
        (*vms).vma_count = 0;
        (*vms).nr_pages = 0;
        (*vms).locked_vm = 0;
        (*vms).nr_accounted = 0;
        (*vms).exec_vm = 0;
        (*vms).stack_vm = 0;
        (*vms).data_vm = 0;
        (*vms).unmap_start = FIRST_USER_ADDRESS;
        (*vms).unmap_end = USER_PGTABLES_CEILING;
        (*vms).clear_ptes = false;
    }
}

#[inline(never)]
#[export_name = "vms_gather_munmap_vmas"]
pub(crate) unsafe extern "C" fn vms_gather_munmap_vmas(
    vms: *mut VmaMunmapStruct,
    mas_detach: *mut bindings::ma_state,
) -> c_int {
    unsafe {
        let vmi = (*vms).vmi;
        let first = (*vms).vma;

        if (*vms).start > vm_start(first) {
            if (*vms).end < vm_end(first)
                && *mm_map_count((*first).vm_mm) >= get_sysctl_max_map_count_impl()
            {
                return -ENOMEM;
            }
            if vma_is_sealed(first) {
                return -EPERM;
            }
            let error = crate::vma_merge::split_vma_inner(vmi, first, (*vms).start, 1);
            if error != 0 {
                return error;
            }
        }
        (*vms).prev = vma_prev(vmi);
        if !(*vms).prev.is_null() {
            (*vms).unmap_start = vm_end((*vms).prev);
        }

        loop {
            let next = vma_find(vmi, (*vms).end);
            if next.is_null() {
                break;
            }
            if vma_is_sealed(next) {
                reattach_vmas(mas_detach);
                return -EPERM;
            }
            if vm_end(next) > (*vms).end {
                let error = crate::vma_merge::split_vma_inner(vmi, next, (*vms).end, 0);
                if error != 0 {
                    reattach_vmas(mas_detach);
                    return error;
                }
            }
            vma_start_write(next);
            mas_set(mas_detach, (*vms).vma_count as c_ulong);
            (*vms).vma_count = (*vms).vma_count.wrapping_add(1);
            let error = bindings::mas_store_gfp(
                mas_detach,
                next as *mut c_void,
                bindings::GFP_KERNEL,
            );
            if error != 0 {
                reattach_vmas(mas_detach);
                return error;
            }

            vma_mark_detached(next);
            let nrpages = vma_pages(next);
            (*vms).nr_pages = (*vms).nr_pages.wrapping_add(nrpages);
            if vma_test(next, VM_LOCKED) {
                (*vms).locked_vm = (*vms).locked_vm.wrapping_add(nrpages);
            }
            if vma_test(next, VM_ACCOUNT) {
                (*vms).nr_accounted = (*vms).nr_accounted.wrapping_add(nrpages);
            }

            let flags = vma_flags_raw(next);
            if is_exec_mapping(flags) {
                (*vms).exec_vm = (*vms).exec_vm.wrapping_add(nrpages);
            } else if is_stack_mapping(flags) {
                (*vms).stack_vm = (*vms).stack_vm.wrapping_add(nrpages);
            } else if is_data_mapping(flags) {
                (*vms).data_vm = (*vms).data_vm.wrapping_add(nrpages);
            }

            if !(*vms).uf.is_null() {
                let error = userfaultfd_unmap_prep(next, (*vms).start, (*vms).end, (*vms).uf);
                if error != 0 {
                    reattach_vmas(mas_detach);
                    return error;
                }
            }
        }

        (*vms).next = vma_next(vmi);
        if !(*vms).next.is_null() {
            (*vms).unmap_end = vm_start((*vms).next);
        }

        while vma_iter_addr(vmi) > (*vms).start {
            let _ = vma_iter_prev_range(vmi);
        }
        (*vms).clear_ptes = true;
        0
    }
}

#[no_mangle]
pub unsafe extern "C" fn do_vmi_align_munmap(
    vmi: *mut bindings::vma_iterator,
    vma: *mut bindings::vm_area_struct,
    _mm: *mut bindings::mm_struct,
    start: c_ulong,
    end: c_ulong,
    uf: *mut bindings::list_head,
    unlock: bool,
) -> c_int {
    unsafe {
        let mut mt_detach: bindings::maple_tree = empty_maple_tree();
        let mut mas_detach: bindings::ma_state = empty_ma_state();
        let flags = (*(*vmi).mas.tree).ma_flags & 0x300;
        mt_init_flags_exact(core::ptr::addr_of_mut!(mt_detach), flags);
        mas_init(
            core::ptr::addr_of_mut!(mas_detach),
            core::ptr::addr_of_mut!(mt_detach),
            0,
        );

        let mut vms: VmaMunmapStruct = empty_vma_munmap_struct();
        init_vma_munmap(
            core::ptr::addr_of_mut!(vms),
            vmi,
            vma,
            start,
            end,
            uf,
            unlock,
        );
        let mut error = vms_gather_munmap_vmas(
            core::ptr::addr_of_mut!(vms),
            core::ptr::addr_of_mut!(mas_detach),
        );
        if error == 0 {
            error = vma_iter_clear_gfp(vmi, start, end, bindings::GFP_KERNEL);
            if error == 0 {
                vms_complete_munmap_vmas(
                    core::ptr::addr_of_mut!(vms),
                    core::ptr::addr_of_mut!(mas_detach),
                );
                return 0;
            }
            reattach_vmas(core::ptr::addr_of_mut!(mas_detach));
        }
        error
    }
}

#[no_mangle]
pub unsafe extern "C" fn do_vmi_munmap(
    vmi: *mut bindings::vma_iterator,
    mm: *mut bindings::mm_struct,
    start: c_ulong,
    len: c_ulong,
    uf: *mut bindings::list_head,
    unlock: bool,
) -> c_int {
    unsafe {
        if start & PAGE_ALIGN_MASK != 0 || start > task_size_current() || len > task_size_current().wrapping_sub(start) {
            return -EINVAL;
        }
        let end = start.wrapping_add(round_up_len(len));
        if end == start {
            return -EINVAL;
        }
        let vma = vma_find(vmi, end);
        if vma.is_null() {
            if unlock {
                mmap_write_unlock_impl(mm);
            }
            return 0;
        }
        do_vmi_align_munmap(vmi, vma, mm, start, end, uf, unlock)
    }
}

/* -------------------------------------------------------------------------
 * mmap error abort support used by the mmap component.
 * ------------------------------------------------------------------------- */

pub(crate) unsafe fn vms_abort_munmap_vmas(
    vms: *mut VmaMunmapStruct,
    mas_detach: *mut bindings::ma_state,
) {
    unsafe {
        if (*vms).nr_pages == 0 {
            return;
        }
        if (*vms).clear_ptes {
            reattach_vmas(mas_detach);
            return;
        }
        let mas = core::ptr::addr_of_mut!((*(*vms).vmi).mas);
        mas_set_range(mas, (*vms).start, (*vms).end.wrapping_sub(1));
        bindings::mas_store_gfp(
            mas,
            ptr::null_mut(),
            bindings::GFP_KERNEL | GFP_NOFAIL,
        );
        vms_complete_munmap_vmas(vms, mas_detach);
    }
}

/* -------------------------------------------------------------------------
 * Stack expansion.
 * ------------------------------------------------------------------------- */

unsafe fn acct_stack_growth(
    vma: *mut bindings::vm_area_struct,
    size: c_ulong,
    grow: c_ulong,
) -> c_int {
    unsafe {
        let mm = (*vma).vm_mm;
        if !may_expand_vm(
            mm,
            core::ptr::addr_of!((*vma).__bindgen_anon_2.flags) as *const bindings::vma_flags_t,
            grow,
        ) {
            return -ENOMEM;
        }
        if size > task_rlimit(current_task(), RLIMIT_STACK as usize) {
            return -ENOMEM;
        }
        if !mlock_future_ok(mm, vma_test(vma, VM_LOCKED), grow << PAGE_SHIFT) {
            return -ENOMEM;
        }
        let new_start = vm_end(vma).wrapping_sub(size);
        let _ = new_start;
        /* !CONFIG_HUGETLB_PAGE: is_hugepage_only_range() is constant false. */
        if vma_test(vma, VM_ACCOUNT) && security_vm_enough_memory_mm(mm, grow) != 0 {
            return -ENOMEM;
        }
        0
    }
}

#[no_mangle]
pub unsafe extern "C" fn expand_downwards(
    vma: *mut bindings::vm_area_struct,
    address: c_ulong,
) -> c_int {
    unsafe {
        let mm = (*vma).vm_mm;
        let mut error = 0;
        let mut vmi = vma_iterator_init(mm, vm_start(vma));

        if !vma_test(vma, VM_GROWSDOWN) {
            return -EFAULT;
        }
        mmap_assert_write_locked(mm);

        let address = address & PAGE_MASK;
        if address < read_once(core::ptr::addr_of!(mmap_min_addr)) || address < FIRST_USER_ADDRESS {
            return -EPERM;
        }

        let prev = vma_prev(core::ptr::addr_of_mut!(vmi));
        if !prev.is_null()
            && !vma_test(prev, VM_GROWSDOWN)
            && vma_is_accessible(prev)
            && address.wrapping_sub(vm_end(prev)) < stack_guard_gap_size()
        {
            return -ENOMEM;
        }
        if !prev.is_null() {
            let _ = vma_iter_next_range_limit(core::ptr::addr_of_mut!(vmi), vm_start(vma));
        }

        let vmi_ptr = core::ptr::addr_of_mut!(vmi);
        vma_iter_config(vmi_ptr, address, vm_end(vma));
        if vma_iter_prealloc(vmi_ptr, vma) != 0 {
            return -ENOMEM;
        }

        let anon_err = if (*vma).anon_vma.is_null() {
            __anon_vma_prepare(vma)
        } else {
            0
        };
        if anon_err != 0 {
            vma_iter_free(vmi_ptr);
            return -ENOMEM;
        }

        vma_start_write(vma);
        anon_vma_lock_write((*vma).anon_vma);

        if address < vm_start(vma) {
            let size = vm_end(vma).wrapping_sub(address);
            let grow = (vm_start(vma).wrapping_sub(address)) >> PAGE_SHIFT;
            error = -ENOMEM;
            if grow <= vma_start_pgoff(vma) {
                error = acct_stack_growth(vma, size, grow);
                if error == 0 {
                    if vma_test(vma, VM_LOCKED) {
                        *mm_locked_vm(mm) = (*mm_locked_vm(mm)).wrapping_add(grow);
                    }
                    vm_stat_account(mm, vma_flags_raw(vma), grow as c_long);
                    crate::vma_merge::anon_rmap_tree_pre_update_vma_exact(vma);
                    set_vm_start(vma, address);
                    vma_sub_pgoff_impl(vma, grow);
                    crate::vma_merge::vma_iter_store_overwrite_exact(vmi_ptr, vma);
                    crate::vma_merge::anon_rmap_tree_post_update_vma_exact(vma);
                    perf_event_mmap(vma);
                }
            }
        }
        anon_vma_unlock_write((*vma).anon_vma);
        vma_iter_free(vmi_ptr);
        error
    }
}

/* -------------------------------------------------------------------------
 * User munmap entry and insertion.
 * ------------------------------------------------------------------------- */

#[no_mangle]
pub unsafe extern "C" fn __vm_munmap(
    start: c_ulong,
    len: c_ulong,
    unlock: bool,
) -> c_int {
    unsafe {
        let mm = (*current_task()).mm;
        let mut uf: bindings::list_head = core::mem::zeroed();
        list_init(core::ptr::addr_of_mut!(uf));
        let mut vmi = vma_iterator_init(mm, start);

        if mmap_write_lock_killable_impl(mm) != 0 {
            return -EINTR;
        }
        let ret = do_vmi_munmap(
            core::ptr::addr_of_mut!(vmi),
            mm,
            start,
            len,
            core::ptr::addr_of_mut!(uf),
            unlock,
        );
        if ret != 0 || !unlock {
            mmap_write_unlock_impl(mm);
        }
        userfaultfd_unmap_complete(mm, core::ptr::addr_of_mut!(uf));
        ret
    }
}

#[no_mangle]
pub unsafe extern "C" fn insert_vm_struct(
    mm: *mut bindings::mm_struct,
    vma: *mut bindings::vm_area_struct,
) -> c_int {
    unsafe {
        let charged = vma_pages(vma);
        if !find_vma_intersection(mm, vm_start(vma), vm_end(vma)).is_null() {
            return -ENOMEM;
        }
        if vma_test(vma, VM_ACCOUNT) && security_vm_enough_memory_mm(mm, charged) != 0 {
            return -ENOMEM;
        }
        if vma_is_anonymous(vma) {
            vma_set_pgoff(vma, vm_start(vma) >> PAGE_SHIFT);
        }
        vma_set_anon_pgoff(vma, vm_start(vma) >> PAGE_SHIFT);
        if crate::vma_merge::vma_link_exact(mm, vma) != 0 {
            if vma_test(vma, VM_ACCOUNT) {
                vm_unacct_memory(charged);
            }
            return -ENOMEM;
        }
        0
    }
}
