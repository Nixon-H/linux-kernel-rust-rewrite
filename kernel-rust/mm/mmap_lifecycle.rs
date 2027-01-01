// SPDX-License-Identifier: GPL-2.0-only
//! mm/mmap.c — mm teardown, fork duplication, VM accounting, special mappings,
//! boot parameters/initcalls, and export metadata.

#![allow(missing_docs)]
#![allow(dead_code)]
#![allow(unreachable_pub)]
#![allow(improper_ctypes_definitions)]

use core::ffi::c_void;
use core::ptr;
use kernel::bindings;
use kernel::ffi::{c_int, c_long, c_ulong, c_uint};

use crate::mmap_abi::*;
unsafe extern "C" {
    #[link_name = "__key.0"]
    static VM_COMMITTED_AS_KEY: bindings::lock_class_key;
}

use crate::mmap_core::{
    mmap_write_lock_exact, mmap_write_unlock_exact,
    mmap_write_downgrade_exact,
};

const TASK_KILLABLE: c_int = 0x102;

#[link_section = ".rodata.str1.1"]
static FMT_MAY_EXPAND: [u8; 70] = *b"\x014mmap: %s (%d): VmData %lu exceed data ulimit %lu. Update limits%s.\n\0";
#[link_section = ".rodata.str1.1"]
static MAY_EXPAND_SUFFIX: [u8; 39] = *b" or use boot option ignore_rlimit_data\0";
#[link_section = ".rodata.str1.1"]
static EMPTY_SUFFIX: [u8; 1] = *b"\0";

#[link_section = ".data..once"]
#[export_name = "__already_done.2"]
static mut MAY_EXPAND_ONCE: u8 = 0;

#[inline(always)]
unsafe fn vma_start_write_killable_impl(vma: *mut bindings::vm_area_struct) -> c_int {
    unsafe {
        if is_vma_write_locked(vma) {
            0
        } else {
            __vma_start_write(vma, TASK_KILLABLE)
        }
    }
}

#[inline(always)]
unsafe fn flush_tlb_mm_impl(mm: *mut bindings::mm_struct) {
    unsafe { flush_tlb_mm_range(mm, 0, c_ulong::MAX, 0, true) };
}

/* -------------------------------------------------------------------------
 * VMA teardown and mm exit.
 * ------------------------------------------------------------------------- */

/// tear_down_vmas() — detach and close every VMA in [vma, end].  The active
/// configuration has preemptive cond_resched() and VM_WARN_ON_ONCE compiled
/// away; the write-lock assertion still performs its volatile lock-count read.
#[inline(never)]
#[export_name = "tear_down_vmas"]
pub(crate) unsafe extern "C" fn tear_down_vmas_impl(
    mm: *mut bindings::mm_struct,
    vmi: *mut bindings::vma_iterator,
    vma: *mut bindings::vm_area_struct,
    end: c_ulong,
) -> c_ulong {
    unsafe {
        let mut nr_accounted: c_ulong = 0;
        let mut vma = vma;

        mmap_assert_write_locked(mm);
        vma_iter_set(vmi, vm_end(vma));
        loop {
            if vma_test(vma, VM_ACCOUNT) {
                nr_accounted = nr_accounted.wrapping_add(vma_pages(vma));
            }
            vma_mark_detached_impl(vma);
            remove_vma(vma);
            vma = vma_next(vmi);
            if vma.is_null() || vm_end(vma) > end {
                break;
            }
        }
        nr_accounted
    }
}

#[inline(always)]
unsafe fn unmap_all_init_impl(
    unmap: *mut UnmapDesc,
    vmi: *mut bindings::vma_iterator,
    vma: *mut bindings::vm_area_struct,
) {
    unsafe {
        (*unmap).mas = core::ptr::addr_of_mut!((*vmi).mas);
        (*unmap).first = vma;
        (*unmap).pg_start = FIRST_USER_ADDRESS;
        (*unmap).pg_end = USER_PGTABLES_CEILING;
        (*unmap).vma_start = 0;
        (*unmap).vma_end = c_ulong::MAX;
        (*unmap).tree_end = c_ulong::MAX;
        (*unmap).tree_reset = vm_end(vma);
        (*unmap).mm_wr_locked = false;
    }
}

#[inline(always)]
unsafe fn unmap_pgtable_init_impl(unmap: *mut UnmapDesc, vmi: *mut bindings::vma_iterator) {
    unsafe {
        vma_iter_set(vmi, (*unmap).tree_reset);
        (*unmap).vma_start = FIRST_USER_ADDRESS;
        (*unmap).vma_end = USER_PGTABLES_CEILING;
        (*unmap).tree_end = USER_PGTABLES_CEILING;
    }
}

#[repr(C, align(8))]
struct MmuGatherStorage([u8; 128]);

/// Release all mmaps.  The object layout of mmu_gather is intentionally opaque
/// to bindgen in this configuration; 128 bytes is the exact x86 object storage
/// requirement also used by the reference VMA conversion.
#[no_mangle]
pub unsafe extern "C" fn exit_mmap(mm: *mut bindings::mm_struct) {
    unsafe {
        let mut nr_accounted: c_ulong = 0;
        let mut vmi = vma_iterator_init(mm, 0);
        let mut unmap: UnmapDesc = core::mem::zeroed();
        let mut tlb_storage = MmuGatherStorage([0; 128]);
        let tlb = tlb_storage.0.as_mut_ptr() as *mut bindings::mmu_gather;

        /* mmu_notifier_release(), arch_exit_mmap() and flush_cache_mm() are
         * empty in this configuration. */
        down_read(mm_mmap_lock(mm));
        let mut vma = vma_next(core::ptr::addr_of_mut!(vmi));
        if vma.is_null() {
            up_read(mm_mmap_lock(mm));
            mmap_write_lock_exact(mm);
        } else {
            unmap_all_init_impl(
                core::ptr::addr_of_mut!(unmap),
                core::ptr::addr_of_mut!(vmi),
                vma,
            );
            tlb_gather_mmu_fullmm(tlb, mm);
            unmap_vmas(tlb, core::ptr::addr_of_mut!(unmap));
            /* mm_is_oom_victim()/tlb_flush_mmu() fold away for this object. */
            up_read(mm_mmap_lock(mm));

            mm_flags_set(mm, MMF_OOM_SKIP);
            mmap_write_lock_exact(mm);
            unmap.mm_wr_locked = true;
            mt_clear_in_rcu_impl(mm_mt(mm));
            unmap_pgtable_init_impl(
                core::ptr::addr_of_mut!(unmap),
                core::ptr::addr_of_mut!(vmi),
            );
            free_pgtables(tlb, core::ptr::addr_of_mut!(unmap));
            tlb_finish_mmu(tlb);
            nr_accounted = tear_down_vmas_impl(
                mm,
                core::ptr::addr_of_mut!(vmi),
                vma,
                c_ulong::MAX,
            );
        }

        vma = ptr::null_mut();
        let _ = vma;
        __mt_destroy(mm_mt(mm));
        mmap_write_unlock_exact(mm);
        vm_unacct_memory(nr_accounted as c_long);
    }
}

/* -------------------------------------------------------------------------
 * VM accounting and expansion policy.
 * ------------------------------------------------------------------------- */

#[no_mangle]
pub unsafe extern "C" fn may_expand_vm(
    mm: *mut bindings::mm_struct,
    vma_flags: *const bindings::vma_flags_t,
    npages: c_ulong,
) -> bool {
    unsafe {
        let task = current_task();
        let total_vm = read_once(mm_total_vm(mm));
        if total_vm.wrapping_add(npages) > (task_rlimit(task, RLIMIT_AS) >> PAGE_SHIFT) {
            return false;
        }

        if vf_is_data_mapping(vma_flags) {
            let data_vm = read_once(mm_data_vm(mm));
            let data_pages = data_vm.wrapping_add(npages);
            let rlim = task_rlimit(task, RLIMIT_DATA);
            if data_pages > (rlim >> PAGE_SHIFT) {
                if rlim == 0 && data_pages <= (task_rlimit_max(task, RLIMIT_DATA) >> PAGE_SHIFT) {
                    return true;
                }

                if read_once(core::ptr::addr_of!(MAY_EXPAND_ONCE)) == 0 {
                    write_once(core::ptr::addr_of_mut!(MAY_EXPAND_ONCE), 1);
                    let suffix = if read_once(core::ptr::addr_of!(ignore_rlimit_data)) {
                        EMPTY_SUFFIX.as_ptr()
                    } else {
                        MAY_EXPAND_SUFFIX.as_ptr()
                    };
                    bindings::_printk(
                        FMT_MAY_EXPAND.as_ptr().cast(),
                        core::ptr::addr_of!((*task).comm).cast::<kernel::ffi::c_char>(),
                        (*task).pid,
                        data_pages << PAGE_SHIFT,
                        rlim,
                        suffix,
                    );
                }

                if !read_once(core::ptr::addr_of!(ignore_rlimit_data)) {
                    return false;
                }
            }
        }
        true
    }
}

#[no_mangle]
pub unsafe extern "C" fn vm_stat_account(
    mm: *mut bindings::mm_struct,
    flags: c_ulong,
    npages: c_long,
) {
    unsafe {
        let total = read_once(mm_total_vm(mm));
        write_once(mm_total_vm(mm), total.wrapping_add(npages as c_ulong));

        if flags & (VM_EXEC | VM_WRITE | VM_STACK) == VM_EXEC {
            let p = mm_exec_vm(mm);
            write_once(p, read_once(p).wrapping_add(npages as c_ulong));
        } else if flags & VM_STACK == VM_STACK || flags & VM_SHADOW_STACK != 0 {
            let p = mm_stack_vm(mm);
            write_once(p, read_once(p).wrapping_add(npages as c_ulong));
        } else if flags & (VM_WRITE | VM_SHARED | VM_STACK) == VM_WRITE {
            let p = mm_data_vm(mm);
            write_once(p, read_once(p).wrapping_add(npages as c_ulong));
        }
    }
}

/* -------------------------------------------------------------------------
 * Special mappings.
 * ------------------------------------------------------------------------- */

#[inline(never)]
#[export_name = "special_mapping_close"]
unsafe extern "C" fn special_mapping_close_impl(vma: *mut bindings::vm_area_struct) {
    unsafe {
        let sm = (*vma).vm_private_data as *const bindings::vm_special_mapping;
        if let Some(close) = (*sm).close {
            close(sm, vma);
        }
    }
}

#[inline(never)]
#[export_name = "special_mapping_name"]
unsafe extern "C" fn special_mapping_name_impl(
    vma: *mut bindings::vm_area_struct,
) -> *const kernel::ffi::c_char {
    unsafe {
        let sm = (*vma).vm_private_data as *const bindings::vm_special_mapping;
        (*sm).name
    }
}

#[inline(never)]
#[export_name = "special_mapping_mremap"]
unsafe extern "C" fn special_mapping_mremap_impl(
    new_vma: *mut bindings::vm_area_struct,
) -> c_int {
    unsafe {
        if (*current_task()).mm != (*new_vma).vm_mm {
            return -EFAULT;
        }
        let sm = (*new_vma).vm_private_data as *const bindings::vm_special_mapping;
        if let Some(mremap) = (*sm).mremap {
            return mremap(sm, new_vma);
        }
        0
    }
}

#[inline(never)]
#[export_name = "special_mapping_split"]
unsafe extern "C" fn special_mapping_split_impl(
    _vma: *mut bindings::vm_area_struct,
    _addr: c_ulong,
) -> c_int {
    -EINVAL
}

#[inline(never)]
#[export_name = "special_mapping_fault"]
unsafe extern "C" fn special_mapping_fault_impl(vmf: *mut bindings::vm_fault) -> c_uint {
    unsafe {
        let vma = (*vmf).__bindgen_anon_1.vma;
        let sm = (*vma).vm_private_data as *const bindings::vm_special_mapping;
        if let Some(fault) = (*sm).fault {
            return fault(sm, vma, vmf);
        }

        let mut pages = (*sm).pages;
        let mut pgoff = (*vmf).__bindgen_anon_1.pgoff;
        while pgoff != 0 && !(*pages).is_null() {
            pages = pages.add(1);
            pgoff = pgoff.wrapping_sub(1);
        }

        if !(*pages).is_null() {
            let page = *pages;
            get_page_impl(page);
            (*vmf).page = page;
            0
        } else {
            VM_FAULT_SIGBUS
        }
    }
}

#[link_section = ".rodata"]
#[export_name = "special_mapping_vmops"]
static SPECIAL_MAPPING_VMOPS: bindings::vm_operations_struct = bindings::vm_operations_struct {
    open: None,
    close: Some(special_mapping_close_impl),
    mapped: None,
    may_split: Some(special_mapping_split_impl),
    mremap: Some(special_mapping_mremap_impl),
    mprotect: None,
    fault: Some(special_mapping_fault_impl),
    huge_fault: None,
    map_pages: None,
    pagesize: None,
    page_mkwrite: None,
    pfn_mkwrite: None,
    access: None,
    name: Some(special_mapping_name_impl),
};

#[no_mangle]
pub unsafe extern "C" fn vma_is_special_mapping(
    vma: *const bindings::vm_area_struct,
    sm: *const bindings::vm_special_mapping,
) -> bool {
    unsafe {
        (*vma).vm_private_data == sm as *mut c_void
            && (*vma).vm_ops == core::ptr::addr_of!(SPECIAL_MAPPING_VMOPS)
    }
}

#[no_mangle]
pub unsafe extern "C" fn _install_special_mapping(
    mm: *mut bindings::mm_struct,
    addr: c_ulong,
    len: c_ulong,
    vm_flags: c_ulong,
    spec: *const bindings::vm_special_mapping,
) -> *mut bindings::vm_area_struct {
    unsafe {
        __install_special_mapping(
            mm,
            addr,
            len,
            vm_flags,
            spec as *mut c_void,
            core::ptr::addr_of!(SPECIAL_MAPPING_VMOPS),
        )
    }
}

/* -------------------------------------------------------------------------
 * init-time accounting and reserve initialization.
 * ------------------------------------------------------------------------- */

#[no_mangle]
#[link_section = ".init.text"]
pub unsafe extern "C" fn mmap_init() {
    unsafe {
        let ret = __percpu_counter_init_many(
            core::ptr::addr_of_mut!(vm_committed_as),
            0,
            GFP_KERNEL,
            1,
            core::ptr::addr_of!(VM_COMMITTED_AS_KEY) as *mut bindings::lock_class_key,
        );
        let _ = ret; /* VM_BUG_ON(ret) is compiled out with CONFIG_BUG=n. */
        vma_state_init();
    }
}

#[inline(always)]
unsafe fn global_zone_page_state_nr_free_pages() -> c_long {
    unsafe {
        let base = core::ptr::addr_of!(vm_zone_stat) as *const i64;
        let val = atomic_read_i64(base);
        if val < 0 { 0 } else { val as c_long }
    }
}

#[inline(never)]
#[export_name = "init_user_reserve"]
unsafe extern "C" fn init_user_reserve_impl() -> c_int {
    unsafe {
        let free_kbytes = (global_zone_page_state_nr_free_pages() as c_ulong) << 2;
        write_once(
            core::ptr::addr_of_mut!(sysctl_user_reserve_kbytes),
            core::cmp::min(free_kbytes / 32, 128 * 1024),
        );
        0
    }
}

#[inline(never)]
#[export_name = "init_admin_reserve"]
unsafe extern "C" fn init_admin_reserve_impl() -> c_int {
    unsafe {
        let free_kbytes = (global_zone_page_state_nr_free_pages() as c_ulong) << 2;
        write_once(
            core::ptr::addr_of_mut!(sysctl_admin_reserve_kbytes),
            core::cmp::min(free_kbytes / 32, 8 * 1024),
        );
        0
    }
}

#[inline(never)]
#[export_name = "init_reserve_notifier"]
#[link_section = ".init.text"]
unsafe extern "C" fn init_reserve_notifier_impl() -> c_int {
    /* CONFIG_MEMORY_HOTPLUG is disabled, so hotplug_memory_notifier() and its
     * diagnostic path fold away entirely. */
    0
}

/* -------------------------------------------------------------------------
 * Stack expansion read-lock helper.
 * ------------------------------------------------------------------------- */

#[no_mangle]
pub unsafe extern "C" fn mmap_read_lock_maybe_expand(
    mm: *mut bindings::mm_struct,
    new_vma: *mut bindings::vm_area_struct,
    addr: c_ulong,
    write: bool,
) -> bool {
    unsafe {
        if !write || addr >= vm_start(new_vma) {
            mmap_read_lock_impl(mm);
            return true;
        }
        if !vma_test(new_vma, VM_GROWSDOWN) {
            return false;
        }
        mmap_write_lock_exact(mm);
        if expand_downwards(new_vma, addr) != 0 {
            mmap_write_unlock_exact(mm);
            return false;
        }
        mmap_write_downgrade_exact(mm);
        true
    }
}

/* -------------------------------------------------------------------------
 * Maple tree RCU helpers and fork duplication.
 * ------------------------------------------------------------------------- */

#[inline(always)]
unsafe fn mtree_lock_impl(mt: *mut bindings::maple_tree) {
    unsafe { _raw_spin_lock(mt as *mut bindings::raw_spinlock_t) };
}

#[inline(always)]
unsafe fn mtree_unlock_impl(mt: *mut bindings::maple_tree) {
    unsafe { _raw_spin_unlock(mt as *mut bindings::raw_spinlock_t) };
}

#[inline(never)]
#[export_name = "mt_clear_in_rcu"]
pub(crate) unsafe extern "C" fn mt_clear_in_rcu_impl(mt: *mut bindings::maple_tree) {
    unsafe {
        if (*mt).ma_flags & MT_FLAGS_USE_RCU == 0 {
            return;
        }
        if (*mt).ma_flags & MT_FLAGS_LOCK_MASK == MT_FLAGS_LOCK_EXTERN {
            (*mt).ma_flags &= !MT_FLAGS_USE_RCU;
        } else {
            mtree_lock_impl(mt);
            (*mt).ma_flags &= !MT_FLAGS_USE_RCU;
            mtree_unlock_impl(mt);
        }
    }
}

#[inline(always)]
unsafe fn mt_set_in_rcu_impl(mt: *mut bindings::maple_tree) {
    unsafe {
        if (*mt).ma_flags & MT_FLAGS_USE_RCU != 0 {
            return;
        }
        if (*mt).ma_flags & MT_FLAGS_LOCK_MASK == MT_FLAGS_LOCK_EXTERN {
            (*mt).ma_flags |= MT_FLAGS_USE_RCU;
        } else {
            mtree_lock_impl(mt);
            (*mt).ma_flags |= MT_FLAGS_USE_RCU;
            mtree_unlock_impl(mt);
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn vm_unacct_memory(pages: c_long) {
    unsafe {
        percpu_counter_add_batch(
            core::ptr::addr_of_mut!(vm_committed_as),
            (pages as i64).wrapping_neg(),
            read_once(core::ptr::addr_of!(vm_committed_as_batch)),
        );
    }
}

#[inline(always)]
unsafe fn security_vm_enough_memory_mm_impl(
    mm: *mut bindings::mm_struct,
    pages: c_ulong,
) -> c_int {
    unsafe {
        /* security_vm_enough_memory_mm() is exactly
         * __vm_enough_memory(mm, pages, !cap_vm_enough_memory(mm, pages)).
         * cap_capable() has reverse success semantics: zero means capable. */
        let cap_sys_admin = if cap_vm_enough_memory(mm, pages) == 0 { 1 } else { 0 };
        __vm_enough_memory(mm, pages, cap_sys_admin)
    }
}

#[inline(always)]
unsafe fn vma_iter_bulk_store_impl(
    vmi: *mut bindings::vma_iterator,
    vma: *mut bindings::vm_area_struct,
) -> c_int {
    unsafe {
        (*vmi).mas.index = vm_start(vma);
        (*vmi).mas.last = vm_end(vma).wrapping_sub(1);
        mas_store(core::ptr::addr_of_mut!((*vmi).mas), vma as *mut c_void);
        if (*vmi).mas.status == bindings::maple_status_ma_error {
            return -ENOMEM;
        }
        vma_mark_attached_impl(vma);
        0
    }
}

#[inline(always)]
unsafe fn arch_dup_mmap_impl(oldmm: *mut bindings::mm_struct, mm: *mut bindings::mm_struct) -> c_int {
    unsafe {
        if cpu_feature_enabled_ospke() {
            (*mm).__bindgen_anon_1.context.pkey_allocation_map =
                (*oldmm).__bindgen_anon_1.context.pkey_allocation_map;
            (*mm).__bindgen_anon_1.context.execute_only_pkey =
                (*oldmm).__bindgen_anon_1.context.execute_only_pkey;
        }
        /* paravirt_enter_mmap(), dup_lam() and ldt_dup_context() are all
         * empty/zero in this configuration. */
        0
    }
}

#[inline(always)]
unsafe fn unmap_state_dup_failure(
    vmi: *mut bindings::vma_iterator,
    first: *mut bindings::vm_area_struct,
    end: c_ulong,
) -> UnmapDesc {
    unsafe {
        UnmapDesc {
            mas: core::ptr::addr_of_mut!((*vmi).mas),
            first,
            pg_start: FIRST_USER_ADDRESS,
            pg_end: USER_PGTABLES_CEILING,
            vma_start: 0,
            vma_end: end,
            tree_end: end,
            tree_reset: vm_end(first),
            mm_wr_locked: true,
        }
    }
}

/// Duplicate the VMA tree for fork().  This follows the upstream failure
/// state machine exactly: direct-copy failures retain their errno, allocation
/// failures become -ENOMEM after unaccounting the temporary charge, and a
/// copy_page_range() failure advances mpnt once before the common cleanup.
#[no_mangle]
pub unsafe extern "C" fn dup_mmap(
    mm: *mut bindings::mm_struct,
    oldmm: *mut bindings::mm_struct,
) -> c_int {
    unsafe {
        let mut retval: c_int;
        let mut charge: c_ulong = 0;
        let mut mpnt: *mut bindings::vm_area_struct = ptr::null_mut();
        let mut uf: bindings::list_head = core::mem::zeroed();
        (*core::ptr::addr_of_mut!(uf)).next = core::ptr::addr_of_mut!(uf);
        (*core::ptr::addr_of_mut!(uf)).prev = core::ptr::addr_of_mut!(uf);
        let mut vmi = vma_iterator_init(mm, 0);

        mmap_assert_write_locked(oldmm);
        mmap_write_lock_exact(mm);
        dup_mm_exe_file(mm, oldmm);

        retval = __mt_dup(mm_mt(oldmm), mm_mt(mm), GFP_KERNEL);
        if retval == 0 {
            mt_clear_in_rcu_impl(vmi.mas.tree);

            /* failure kind: 0 none/copy-direct, 1 direct, 2 -ENOMEM without a
             * tmp to free, 3 -ENOMEM after freeing fail_tmp. */
            let mut failure_kind = 0u8;
            let mut fail_tmp: *mut bindings::vm_area_struct = ptr::null_mut();
            mpnt = vma_next(core::ptr::addr_of_mut!(vmi));
            while !mpnt.is_null() {
                retval = vma_start_write_killable_impl(mpnt);
                if retval < 0 {
                    failure_kind = 1;
                    break;
                }

                if vma_test(mpnt, VM_DONTCOPY) {
                    retval = vma_iter_clear_gfp(
                        core::ptr::addr_of_mut!(vmi),
                        vm_start(mpnt),
                        vm_end(mpnt),
                        GFP_KERNEL,
                    );
                    if retval != 0 {
                        failure_kind = 1;
                        break;
                    }
                    vm_stat_account(
                        mm,
                        vma_flags_raw(mpnt),
                        -(vma_pages(mpnt) as c_long),
                    );
                    mpnt = vma_next(core::ptr::addr_of_mut!(vmi));
                    continue;
                }

                charge = 0;
                if vma_test(mpnt, VM_ACCOUNT) {
                    let len = vma_pages(mpnt);
                    if security_vm_enough_memory_mm_impl(oldmm, len) != 0 {
                        failure_kind = 2;
                        break;
                    }
                    charge = len;
                }

                let tmp = vm_area_dup(mpnt);
                if tmp.is_null() {
                    failure_kind = 2;
                    break;
                }

                /* vma_dup_policy() is constant 0 with CONFIG_NUMA/mempolicy
                 * support folded out; dup_userfaultfd() is likewise 0. */
                (*tmp).vm_mm = mm;
                if vma_test(tmp, VM_WIPEONFORK) {
                    (*tmp).anon_vma = ptr::null_mut();
                } else if anon_vma_fork(tmp, mpnt) != 0 {
                    fail_tmp = tmp;
                    failure_kind = 3;
                    break;
                }

                vma_start_write_impl(tmp);
                vma_clear_flags_mask_vma(tmp, VM_LOCKED_MASK);

                let _ = vma_iter_bulk_store_impl(core::ptr::addr_of_mut!(vmi), tmp);
                write_once(mm_map_count(mm), read_once(mm_map_count(mm)).wrapping_add(1));

                if let Some(ops) = (*tmp).vm_ops.as_ref() {
                    if let Some(open) = ops.open {
                        open(tmp);
                    }
                }

                let file = (*tmp).vm_file;
                if !file.is_null() {
                    let mapping = (*file).f_mapping;
                    get_file(file);
                    down_write(core::ptr::addr_of_mut!((*mapping).i_mmap_rwsem));
                    if vma_test(tmp, VM_SHARED) && vma_test(tmp, VM_MAYWRITE) {
                        atomic_inc_i32(core::ptr::addr_of_mut!((*mapping).i_mmap_writable.counter));
                    }
                    mapping_rmap_tree_insert_after(tmp, mpnt, mapping);
                    up_write(core::ptr::addr_of_mut!((*mapping).i_mmap_rwsem));
                }

                if !vma_test(tmp, VM_WIPEONFORK) {
                    retval = copy_page_range(tmp, mpnt);
                } else {
                    retval = 0;
                }
                if retval != 0 {
                    mpnt = vma_next(core::ptr::addr_of_mut!(vmi));
                    failure_kind = 1;
                    break;
                }

                mpnt = vma_next(core::ptr::addr_of_mut!(vmi));
            }

            if failure_kind == 0 {
                retval = arch_dup_mmap_impl(oldmm, mm);
            } else if failure_kind == 3 {
                vm_area_free(fail_tmp);
                retval = -ENOMEM;
                vm_unacct_memory(charge as c_long);
            } else if failure_kind == 2 {
                retval = -ENOMEM;
                vm_unacct_memory(charge as c_long);
            }
        }

        vma_iter_free(core::ptr::addr_of_mut!(vmi));
        if retval == 0 {
            mt_set_in_rcu_impl(vmi.mas.tree);
            /* ksm_fork() and khugepaged_fork() are compiled-out no-ops. */
        } else {
            let end = if read_once(mm_map_count(mm)) == 0 {
                0
            } else if !mpnt.is_null() {
                vm_start(mpnt)
            } else {
                c_ulong::MAX
            };

            mm_flags_set(mm, MMF_OOM_SKIP);
            if end != 0 {
                vma_iter_set(core::ptr::addr_of_mut!(vmi), 0);
                let tmp = vma_next(core::ptr::addr_of_mut!(vmi));
                let mut unmap = unmap_state_dup_failure(
                    core::ptr::addr_of_mut!(vmi),
                    tmp,
                    end,
                );
                unmap.tree_end = end;
                unmap_region(core::ptr::addr_of_mut!(unmap));
                charge = tear_down_vmas_impl(
                    mm,
                    core::ptr::addr_of_mut!(vmi),
                    tmp,
                    end,
                );
                vm_unacct_memory(charge as c_long);
            }
            __mt_destroy(mm_mt(mm));
            mm_flags_set(mm, MMF_UNSTABLE);
        }

        mmap_write_unlock_exact(mm);
        flush_tlb_mm_impl(oldmm);
        mmap_write_unlock_exact(oldmm);
        /* dup_userfaultfd_complete/fail() are no-ops with CONFIG_USERFAULTFD=n. */
        retval
    }
}

/* -------------------------------------------------------------------------
 * Boot parameter parser.
 * ------------------------------------------------------------------------- */

#[inline(never)]
#[export_name = "cmdline_parse_stack_guard_gap"]
#[link_section = ".init.text"]
unsafe extern "C" fn cmdline_parse_stack_guard_gap_impl(
    p: *mut kernel::ffi::c_char,
) -> c_int {
    unsafe {
        let mut endptr: *mut kernel::ffi::c_char = ptr::null_mut();
        let val = simple_strtoul(
            p as *const kernel::ffi::c_char,
            core::ptr::addr_of_mut!(endptr),
            10,
        );
        if *endptr == 0 {
            write_once(
                core::ptr::addr_of_mut!(stack_guard_gap),
                val << PAGE_SHIFT,
            );
        }
        1
    }
}

/* -------------------------------------------------------------------------
 * ELF-visible metadata.  These sections are part of the kernel linkage ABI:
 * __param, .init.setup, initcall tables, export symbol tables, and the
 * addressable/annotate discard tables.  They are declarative ABI records, not
 * executable logic.
 * ------------------------------------------------------------------------- */

core::arch::global_asm!(
    /* core_param(ignore_rlimit_data, ..., bool, 0644) */
    ".pushsection .rodata",
    ".balign 1",
    "__param_str_ignore_rlimit_data:",
    ".asciz \"ignore_rlimit_data\"",
    ".popsection",
    ".pushsection __param,\"a\"",
    ".balign 8",
    "__param_ignore_rlimit_data:",
    ".quad __param_str_ignore_rlimit_data",
    ".quad 0",
    ".quad param_ops_bool",
    ".2byte 420",
    ".byte 255",
    ".byte 0",
    ".zero 4",
    ".quad ignore_rlimit_data",
    ".popsection",

    /* __setup("stack_guard_gap=", cmdline_parse_stack_guard_gap) */
    ".pushsection .init.rodata,\"a\"",
    "__setup_str_cmdline_parse_stack_guard_gap:",
    ".asciz \"stack_guard_gap=\"",
    ".popsection",
    ".pushsection .init.setup,\"aw\"",
    ".balign 8",
    "__setup_cmdline_parse_stack_guard_gap:",
    ".quad __setup_str_cmdline_parse_stack_guard_gap",
    ".quad cmdline_parse_stack_guard_gap",
    ".long 0",
    ".zero 4",
    ".popsection",

    /* subsys_initcall entries are 32-bit PC-relative function references. */
    ".pushsection .initcall4.init,\"a\"",
    "__initcall__kmod_mmap__515_1575_init_user_reserve4:",
    ".long init_user_reserve - .",
    "__initcall__kmod_mmap__520_1596_init_admin_reserve4:",
    ".long init_admin_reserve - .",
    "__initcall__kmod_mmap__522_1662_init_reserve_notifier4:",
    ".long init_reserve_notifier - .",
    ".popsection",

    /* EXPORT_SYMBOL records in upstream source order: the license and
     * namespace strings are both empty in this kernel export format. */
    ".pushsection .export_symbol,\"a\"",
    ".balign 8",
    "__export_symbol_mm_get_unmapped_area:",
    ".asciz \"\"",
    ".byte 0",
    ".balign 8",
    ".quad mm_get_unmapped_area",
    "__export_symbol_find_vma_intersection:",
    ".asciz \"\"",
    ".byte 0",
    ".balign 8",
    ".quad find_vma_intersection",
    "__export_symbol_find_vma:",
    ".asciz \"\"",
    ".byte 0",
    ".balign 8",
    ".quad find_vma",
    "__export_symbol_vm_munmap:",
    ".asciz \"\"",
    ".byte 0",
    ".balign 8",
    ".quad vm_munmap",
    ".popsection",

    /* ADDRESSABLE() records whose presence is part of jump-label/static-key
     * build integration even though the section is discarded at link time. */
    ".pushsection .discard.addressable,\"aw\"",
    ".balign 8",
    "__UNIQUE_ID_addressable_init_reserve_notifier_523:",
    ".quad init_reserve_notifier",
    "__UNIQUE_ID_addressable_init_admin_reserve_521:",
    ".quad init_admin_reserve",
    "__UNIQUE_ID_addressable_init_user_reserve_516:",
    ".quad init_user_reserve",
    "__UNIQUE_ID_addressable_vm_munmap_509:",
    ".quad vm_munmap",
    "__UNIQUE_ID_addressable_find_vma_508:",
    ".quad find_vma",
    "__UNIQUE_ID_addressable_find_vma_intersection_507:",
    ".quad find_vma_intersection",
    "__UNIQUE_ID_addressable_mm_get_unmapped_area_506:",
    ".quad mm_get_unmapped_area",
    ".popsection",

    /* Zero-sized lockdep class key used by percpu_counter_init(); with
     * CONFIG_LOCKDEP=n the object occupies no bytes but remains a symbol. */
    ".pushsection .bss,\"aw\",@nobits",
    "__key.0:",
    ".popsection",
);
