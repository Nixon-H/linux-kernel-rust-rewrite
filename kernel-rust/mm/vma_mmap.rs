// SPDX-License-Identifier: GPL-2.0-only
//! mm/vma.c — mmap/brk construction, unmapped-area search, all-locks traversal,
//! and special mappings.
//!
//! This component is the source-level composition point for the modern
//! `mmap_state`/`vm_area_desc` split introduced in the target kernel.  It
//! preserves the munmap-then-install ordering, mmap_prepare callback protocol,
//! accounting lifecycle, and file-backed error unwinding.

#![allow(missing_docs)]
#![allow(dead_code)]
#![allow(unreachable_pub)]
#![allow(improper_ctypes_definitions)]

use core::ffi::c_void;
use core::ptr;
use kernel::bindings;
use kernel::ffi::{c_int, c_long, c_ulong};

use crate::vma_abi::*;

/* -------------------------------------------------------------------------
 * mmap_state bitfield access.
 * ------------------------------------------------------------------------- */

#[inline(always)]
fn mmap_check_ksm_early(map: *const MmapState) -> bool {
    unsafe { (*map).bool_bits & MMAP_CHECK_KSM_EARLY != 0 }
}

#[inline(always)]
fn mmap_file_doesnt_need_get(map: *const MmapState) -> bool {
    unsafe { (*map).bool_bits & MMAP_FILE_DOESNT_NEED_GET != 0 }
}

#[inline(always)]
fn mmap_set_file_doesnt_need_get(map: *mut MmapState) {
    unsafe { (*map).bool_bits |= MMAP_FILE_DOESNT_NEED_GET };
}

/* -------------------------------------------------------------------------
 * mm_take_all_locks()/mm_drop_all_locks() support.
 * ------------------------------------------------------------------------- */

#[inline(always)]
unsafe fn bug() -> ! {
    unsafe {
        core::arch::asm!("ud2", options(noreturn));
    }
}

#[inline(always)]
unsafe fn __test_and_set_bit0(word: *mut c_ulong) -> bool {
    let old: u8;
    let nr: c_ulong = 0;
    unsafe {
        core::arch::asm!(
            "bts qword ptr [{word}], {nr}",
            "setc {old}",
            nr = in(reg) nr,
            word = in(reg) word,
            old = out(reg_byte) old,
            options(nostack)
        );
    }
    old != 0
}

#[inline(always)]
unsafe fn __test_and_clear_bit0(word: *mut c_ulong) -> bool {
    let old: u8;
    let nr: c_ulong = 0;
    unsafe {
        core::arch::asm!(
            "btr qword ptr [{word}], {nr}",
            "setc {old}",
            nr = in(reg) nr,
            word = in(reg) word,
            old = out(reg_byte) old,
            options(nostack)
        );
    }
    old != 0
}

#[inline(always)]
unsafe fn test_bit_plain(nr: c_ulong, word: *const c_ulong) -> bool {
    unsafe { ((core::ptr::read_volatile(word) >> nr) & 1) != 0 }
}

#[inline(always)]
unsafe fn anon_vma_root_word(anon_vma: *mut bindings::anon_vma) -> *mut c_ulong {
    unsafe {
        let av = anon_vma as *mut VmaAnonVma;
        let root = (*av).root;
        core::ptr::addr_of_mut!((*root).rb_root.rb_root.rb_node) as *mut c_ulong
    }
}

unsafe fn vm_lock_anon_vma(mm: *mut bindings::mm_struct, anon_vma: *mut bindings::anon_vma) {
    unsafe {
        let word = anon_vma_root_word(anon_vma);
        if !test_bit_plain(0, word) {
            let av = anon_vma as *mut VmaAnonVma;
            down_write(core::ptr::addr_of_mut!((*(*av).root).rwsem));
            if __test_and_set_bit0(word) {
                bug();
            }
        }
        let _ = mm;
    }
}

unsafe fn vm_lock_mapping(_mm: *mut bindings::mm_struct, mapping: *mut bindings::address_space) {
    unsafe {
        let flags = core::ptr::addr_of_mut!((*mapping).flags) as *mut c_ulong;
        if !test_bit_plain(AS_MM_ALL_LOCKS, flags) {
            if test_and_set_bit(AS_MM_ALL_LOCKS, flags) {
                bug();
            }
            down_write(core::ptr::addr_of_mut!((*mapping).i_mmap_rwsem));
        }
    }
}

unsafe fn vm_unlock_anon_vma(anon_vma: *mut bindings::anon_vma) {
    unsafe {
        let word = anon_vma_root_word(anon_vma);
        if test_bit_plain(0, word) {
            if !__test_and_clear_bit0(word) {
                bug();
            }
            anon_vma_unlock_write(anon_vma);
        }
    }
}

unsafe fn vm_unlock_mapping(mapping: *mut bindings::address_space) {
    unsafe {
        let flags = core::ptr::addr_of_mut!((*mapping).flags) as *mut c_ulong;
        if test_bit_plain(AS_MM_ALL_LOCKS, flags) {
            i_mmap_unlock_write(mapping);
            if !test_and_clear_bit(AS_MM_ALL_LOCKS, flags) {
                bug();
            }
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn mm_take_all_locks(mm: *mut bindings::mm_struct) -> c_int {
    unsafe {
        mmap_assert_write_locked(mm);
        mutex_lock(mm_all_locks_mutex_ptr());

        let mut vmi = vma_iterator_init(mm, 0);
        loop {
            let vma = crate::vma_munmap::vma_next(core::ptr::addr_of_mut!(vmi));
            if vma.is_null() {
                break;
            }
            if crate::vma_merge::signal_pending_exact(current_task()) {
                mm_drop_all_locks(mm);
                return -EINTR;
            }
            crate::vma_munmap::vma_start_write(vma);
        }

        /* Keep the hugetlb-only pass even though is_vm_hugetlb_page() folds
         * false in this configuration: upstream still performs the pass's
         * per-VMA signal checks before the regular mapping pass. */
        vma_iter_init(core::ptr::addr_of_mut!(vmi), mm, 0);
        loop {
            let vma = crate::vma_munmap::vma_next(core::ptr::addr_of_mut!(vmi));
            if vma.is_null() {
                break;
            }
            if crate::vma_merge::signal_pending_exact(current_task()) {
                mm_drop_all_locks(mm);
                return -EINTR;
            }
            if !(*vma).vm_file.is_null()
                && !(*(*vma).vm_file).f_mapping.is_null()
                && is_vm_hugetlb_page(vma)
            {
                vm_lock_mapping(mm, (*(*vma).vm_file).f_mapping);
            }
        }

        vma_iter_init(core::ptr::addr_of_mut!(vmi), mm, 0);
        loop {
            let vma = crate::vma_munmap::vma_next(core::ptr::addr_of_mut!(vmi));
            if vma.is_null() {
                break;
            }
            if crate::vma_merge::signal_pending_exact(current_task()) {
                mm_drop_all_locks(mm);
                return -EINTR;
            }
            if !(*vma).vm_file.is_null()
                && !(*(*vma).vm_file).f_mapping.is_null()
                && !is_vm_hugetlb_page(vma)
            {
                vm_lock_mapping(mm, (*(*vma).vm_file).f_mapping);
            }
        }

        vma_iter_init(core::ptr::addr_of_mut!(vmi), mm, 0);
        loop {
            let vma = crate::vma_munmap::vma_next(core::ptr::addr_of_mut!(vmi));
            if vma.is_null() {
                break;
            }
            if crate::vma_merge::signal_pending_exact(current_task()) {
                mm_drop_all_locks(mm);
                return -EINTR;
            }
            if !(*vma).anon_vma.is_null() {
                let head = core::ptr::addr_of!((*vma).anon_vma_chain) as *mut bindings::list_head;
                let mut pos = (*head).next;
                while pos != head {
                    let avc = avc_from_same_vma(pos);
                    vm_lock_anon_vma(mm, (*avc).anon_vma as *mut bindings::anon_vma);
                    pos = (*pos).next;
                }
            }
        }
        0
    }
}

#[no_mangle]
pub unsafe extern "C" fn mm_drop_all_locks(mm: *mut bindings::mm_struct) {
    unsafe {
        mmap_assert_write_locked(mm);
        if !mutex_is_locked(mm_all_locks_mutex_ptr()) {
            bug();
        }

        let mut vmi = vma_iterator_init(mm, 0);
        loop {
            let vma = crate::vma_munmap::vma_next(core::ptr::addr_of_mut!(vmi));
            if vma.is_null() {
                break;
            }
            if !(*vma).anon_vma.is_null() {
                let head = core::ptr::addr_of!((*vma).anon_vma_chain) as *mut bindings::list_head;
                let mut pos = (*head).next;
                while pos != head {
                    let avc = avc_from_same_vma(pos);
                    vm_unlock_anon_vma((*avc).anon_vma as *mut bindings::anon_vma);
                    pos = (*pos).next;
                }
            }
            if !(*vma).vm_file.is_null() && !(*(*vma).vm_file).f_mapping.is_null() {
                vm_unlock_mapping((*(*vma).vm_file).f_mapping);
            }
        }
        mutex_unlock(mm_all_locks_mutex_ptr());
    }
}

/* -------------------------------------------------------------------------
 * mmap_state setup and VMA creation.
 * ------------------------------------------------------------------------- */

unsafe fn accountable_mapping(map: *const MmapState) -> bool {
    unsafe {
        let file = (*map).file;
        if !file.is_null() && is_file_hugepages(file) {
            return false;
        }
        (*map).vm_flags & VM_WRITE != 0
            && (*map).vm_flags & (VM_NORESERVE | VM_SHARED) == 0
    }
}

unsafe fn set_desc_from_map(desc: *mut bindings::vm_area_desc, map: *const MmapState) {
    unsafe {
        (*desc).start = (*map).addr;
        (*desc).end = (*map).end;
        (*desc).pgoff = (*map).pgoff;
        (*desc).vm_file = (*map).file;
        (*desc).vma_flags.__vma_flags[0] = (*map).vm_flags;
        (*desc).page_prot = (*map).page_prot;
    }
}

unsafe fn __mmap_setup(
    map: *mut MmapState,
    desc: *mut bindings::vm_area_desc,
    uf: *mut bindings::list_head,
) -> c_int {
    unsafe {
        let vmi = (*map).vmi;
        let vms = core::ptr::addr_of_mut!((*map).vms);

        (*vms).vma = vma_find(vmi, (*map).end);
        crate::vma_munmap::init_vma_munmap(
            vms,
            vmi,
            (*vms).vma,
            (*map).addr,
            (*map).end,
            uf,
            false,
        );

        if !(*vms).vma.is_null() {
            mt_init_flags_exact(
                core::ptr::addr_of_mut!((*map).mt_detach),
                (*(*vmi).mas.tree).ma_flags & 0x300,
            );
            mas_init(
                core::ptr::addr_of_mut!((*map).mas_detach),
                core::ptr::addr_of_mut!((*map).mt_detach),
                0,
            );
            let error = crate::vma_munmap::vms_gather_munmap_vmas(
                vms,
                core::ptr::addr_of_mut!((*map).mas_detach),
            );
            if error != 0 {
                (*vms).nr_pages = 0;
                return error;
            }
            (*map).next = (*vms).next;
            (*map).prev = (*vms).prev;
        } else {
            (*map).next = crate::vma_munmap::vma_iter_next_rewind(
                vmi,
                core::ptr::addr_of_mut!((*map).prev),
            );
        }

        if !may_expand_vm(
            (*map).mm,
            core::ptr::addr_of!((*map).vm_flags) as *const bindings::vma_flags_t,
            (*map).pglen.wrapping_sub((*vms).nr_pages),
        ) {
            return -ENOMEM;
        }

        if accountable_mapping(map) {
            let uncharged = (*map).pglen.wrapping_sub((*vms).nr_accounted);
            if uncharged != 0 {
                let error = crate::vma_munmap::security_vm_enough_memory_mm((*map).mm, uncharged);
                if error != 0 {
                    return error;
                }
            }
            (*map).charged = (*map).pglen;
            (*vms).nr_accounted = 0;
            (*map).vm_flags |= VM_ACCOUNT;
        }

        crate::vma_munmap::vms_clean_up_area(
            vms,
            core::ptr::addr_of_mut!((*map).mas_detach),
        );
        set_desc_from_map(desc, map);
        0
    }
}

unsafe fn mmap_file(file: *mut bindings::file, vma: *mut bindings::vm_area_struct) -> c_int {
    unsafe {
        let fop = (*file).f_op;
        let err = if !fop.is_null() && (*fop).mmap_prepare.is_some() {
            bindings::compat_vma_mmap(file, vma)
        } else if !fop.is_null() {
            if let Some(mmap) = (*fop).mmap {
                mmap(file, vma)
            } else {
                -ENODEV
            }
        } else {
            -ENODEV
        };
        if err == 0 {
            return 0;
        }
        (*vma).vm_ops = core::ptr::addr_of!(vma_dummy_vm_ops);
        err
    }
}

unsafe fn __mmap_new_file_vma(map: *mut MmapState, vma: *mut bindings::vm_area_struct) -> c_int {
    unsafe {
        let vmi = (*map).vmi;
        (*vma).vm_file = (*map).file;
        if !mmap_file_doesnt_need_get(map) {
            get_file((*map).file);
        }
        let fop = (*(*map).file).f_op;
        if fop.is_null() || (*fop).mmap.is_none() {
            return 0;
        }

        let error = mmap_file((*vma).vm_file, vma);
        if error != 0 {
            let pg_start = if !(*map).prev.is_null() {
                vm_end((*map).prev)
            } else {
                FIRST_USER_ADDRESS
            };
            let pg_end = if !(*map).next.is_null() {
                vm_start((*map).next)
            } else {
                USER_PGTABLES_CEILING
            };
            let mut unmap = UnmapDesc {
                mas: core::ptr::addr_of_mut!((*vmi).mas),
                first: vma,
                pg_start,
                pg_end,
                vma_start: vm_start(vma),
                vma_end: vm_end(vma),
                tree_end: pg_end,
                tree_reset: vm_end(vma),
                mm_wr_locked: true,
            };
            fput((*vma).vm_file);
            (*vma).vm_file = ptr::null_mut();
            vma_iter_set(vmi, vm_end(vma));
            crate::vma_munmap::unmap_region(core::ptr::addr_of_mut!(unmap));
            return error;
        }

        /* !CONFIG_BUG: WARN_ON_ONCE evaluates but emits no warning machinery. */
        let _ = (*map).addr != vm_start(vma);
        let flags_same = vma_flags_same_pair_words(vma_flags_raw(vma), (*map).vm_flags);
        let _ = !flags_same
            && (*map).vm_flags & VM_MAYWRITE == 0
            && vma_test(vma, VM_MAYWRITE);

        (*map).file = (*vma).vm_file;
        (*map).vm_flags = vma_flags_raw(vma);
        0
    }
}

unsafe fn __mmap_new_vma(
    map: *mut MmapState,
    vmap: *mut *mut bindings::vm_area_struct,
    action: *mut bindings::mmap_action,
) -> c_int {
    unsafe {
        let is_anon = (*map).file.is_null() && (*map).vm_flags & VM_SHARED == 0;
        let vmi = (*map).vmi;
        let mut error = 0;
        let vma = vm_area_alloc((*map).mm);
        if vma.is_null() {
            return -ENOMEM;
        }

        vma_iter_config(vmi, (*map).addr, (*map).end);
        if is_anon {
            vma_set_anonymous(vma);
        }
        vma_set_range(vma, (*map).addr, (*map).end, (*map).pgoff, (*map).anon_pgoff);
        write_vma_flags_raw(vma, (*map).vm_flags);
        (*vma).vm_page_prot = (*map).page_prot;

        if vma_iter_prealloc(vmi, vma) != 0 {
            error = -ENOMEM;
            vm_area_free(vma);
            return error;
        }

        if !(*map).file.is_null() {
            error = __mmap_new_file_vma(map, vma);
        } else if !is_anon {
            error = shmem_zero_setup(vma);
        }

        if error != 0 {
            vma_iter_free(vmi);
            vm_area_free(vma);
            return error;
        }

        if !mmap_check_ksm_early(map) {
            /* !CONFIG_KSM: update_ksm_flags() is identity. */
            write_vma_flags_raw(vma, (*map).vm_flags);
        }

        crate::vma_munmap::vma_start_write(vma);
        vma_iter_store_new_impl(vmi, vma);
        *mm_map_count((*map).mm) = (*mm_map_count((*map).mm)).wrapping_add(1);
        crate::vma_merge::vma_link_file_exact(
            vma,
            (*action).hide_from_rmap_until_complete(),
        );
        if !vma_is_anonymous(vma) {
            khugepaged_enter_vma(vma, (*map).vm_flags);
        }
        *vmap = vma;
        0
    }
}

unsafe fn __mmap_complete(map: *mut MmapState, vma: *mut bindings::vm_area_struct) {
    unsafe {
        let mm = (*map).mm;
        perf_event_mmap(vma);
        crate::vma_munmap::vms_complete_munmap_vmas(
            core::ptr::addr_of_mut!((*map).vms),
            core::ptr::addr_of_mut!((*map).mas_detach),
        );
        vm_stat_account(mm, vma_flags_raw(vma), (*map).pglen as c_long);
        if vma_test(vma, VM_LOCKED) {
            if !vma_supports_mlock(vma) {
                write_vma_flags_raw(vma, vma_flags_raw(vma) & !VM_LOCKED_MASK);
            } else {
                *mm_locked_vm(mm) = (*mm_locked_vm(mm)).wrapping_add((*map).pglen);
            }
        }
        if !(*vma).vm_file.is_null() {
            uprobe_mmap(vma);
        }
        /* !CONFIG_MEM_SOFT_DIRTY: pgtable_supports_soft_dirty() is false. */
        vma_set_page_prot(vma);
    }
}

unsafe fn call_mmap_prepare(map: *mut MmapState, desc: *mut bindings::vm_area_desc) -> c_int {
    unsafe {
        let file = (*map).file;
        let fop = (*file).f_op;
        let mut err = if !fop.is_null() {
            if let Some(mmap_prepare) = (*fop).mmap_prepare {
                mmap_prepare(desc)
            } else {
                -ENODEV
            }
        } else {
            -ENODEV
        };
        if err != 0 {
            return err;
        }
        err = bindings::mmap_action_prepare(desc);
        if err != 0 {
            return err;
        }

        (*map).pgoff = (*desc).pgoff;
        if (*desc).vm_file != (*map).file {
            mmap_set_file_doesnt_need_get(map);
            (*map).file = (*desc).vm_file;
        }
        (*map).vm_flags = (*desc).vma_flags.__vma_flags[0];
        (*map).page_prot = (*desc).page_prot;
        (*map).vm_ops = (*desc).vm_ops;
        (*map).vm_private_data = (*desc).private_data;
        0
    }
}

unsafe fn set_vma_user_defined_fields(vma: *mut bindings::vm_area_struct, map: *mut MmapState) {
    unsafe {
        if !(*map).vm_ops.is_null() {
            (*vma).vm_ops = (*map).vm_ops;
        } else {
            vma_set_anonymous(vma);
        }
        (*vma).vm_private_data = (*map).vm_private_data;
    }
}

unsafe fn can_set_ksm_flags_early(map: *mut MmapState) -> bool {
    unsafe {
        let file = (*map).file;
        if file.is_null() {
            return true;
        }
        let fop = (*file).f_op;
        if !fop.is_null() && (*fop).mmap_prepare.is_some() {
            return true;
        }
        /* !CONFIG_SHMEM: shmem_file() is constant false. */
        false
    }
}


#[inline(always)]
unsafe fn zero_mmap_state_storage(dst: *mut MmapState) {
    const { assert!(core::mem::size_of::<MmapState>() % 8 == 0) };
    const { assert!(core::mem::align_of::<MmapState>() >= 8) };
    let words = core::mem::size_of::<MmapState>() / 8;
    let p = dst as *mut u64;
    let mut i = 0usize;
    while i < words {
        unsafe { core::ptr::write_volatile(p.add(i), 0) };
        i = i.wrapping_add(1);
    }
}

unsafe fn mmap_state_init_at(
    map: *mut MmapState,
    mm: *mut bindings::mm_struct,
    vmi: *mut bindings::vma_iterator,
    addr: c_ulong,
    len: c_ulong,
    pgoff: c_ulong,
    anon_pgoff: c_ulong,
    vma_flags: c_ulong,
    file: *mut bindings::file,
) {
    unsafe {
        zero_mmap_state_storage(map);
        (*map).mm = mm;
        (*map).vmi = vmi;
        (*map).addr = addr;
        (*map).end = addr.wrapping_add(len);
        (*map).pgoff = pgoff;
        (*map).anon_pgoff = anon_pgoff;
        (*map).pglen = len >> PAGE_SHIFT;
        (*map).vm_flags = vma_flags;
        (*map).file = file;
        (*map).page_prot = vma_flags_to_page_prot(vma_flags);
    }
}

#[inline(never)]
#[export_name = "__mmap_region"]
pub(crate) unsafe extern "C" fn mmap_region_inner(
    file: *mut bindings::file,
    addr: c_ulong,
    len: c_ulong,
    vma_flags: bindings::vma_flags_t,
    pgoff: c_ulong,
    uf: *mut bindings::list_head,
) -> c_ulong {
    unsafe {
        let mm = (*current_task()).mm;
        let have_mmap_prepare = !file.is_null()
            && !(*file).f_op.is_null()
            && (*(*file).f_op).mmap_prepare.is_some();
        let mut vmi = vma_iterator_init(mm, addr);
        let anon_pgoff = addr >> PAGE_SHIFT;
        let mut map_storage = core::mem::MaybeUninit::<MmapState>::uninit();
        let map = map_storage.as_mut_ptr();
        mmap_state_init_at(
            map,
            mm,
            core::ptr::addr_of_mut!(vmi),
            addr,
            len,
            pgoff,
            anon_pgoff,
            vma_flags.__vma_flags[0],
            file,
        );
        let mut desc = bindings::vm_area_desc {
            mm,
            file,
            start: 0,
            end: 0,
            pgoff: 0,
            vm_file: ptr::null_mut(),
            vma_flags: bindings::vma_flags_t { __vma_flags: [0] },
            page_prot: bindings::pgprot_t { pgprot: 0 },
            vm_ops: ptr::null(),
            private_data: ptr::null_mut(),
            action: bindings::mmap_action {
                __bindgen_anon_1: bindings::mmap_action__bindgen_ty_1 {
                    remap: bindings::mmap_action__bindgen_ty_1__bindgen_ty_1 {
                        start: 0,
                        start_pfn: 0,
                        size: 0,
                        pgprot: bindings::pgprot_t { pgprot: 0 },
                    },
                },
                type_: 0,
                error_override: 0,
                _bitfield_align_1: [],
                _bitfield_1: Default::default(),
                __bindgen_padding_0: [0; 7],
            },
        };
        desc.mm = mm;
        desc.file = file;
        desc.action.type_ = bindings::mmap_action_type_MMAP_NOTHING;
        desc.vm_ops = core::ptr::addr_of!(vma_dummy_vm_ops);
        let mut allocated_new = false;
        let mut vma: *mut bindings::vm_area_struct = ptr::null_mut();

        if can_set_ksm_flags_early(map) {
            (*map).bool_bits |= MMAP_CHECK_KSM_EARLY;
        }

        let mut error = __mmap_setup(map, core::ptr::addr_of_mut!(desc), uf);
        if error != 0 {
            crate::vma_munmap::vms_abort_munmap_vmas(
                core::ptr::addr_of_mut!((*map).vms),
                core::ptr::addr_of_mut!((*map).mas_detach),
            );
            return error as c_ulong;
        }

        if have_mmap_prepare {
            error = call_mmap_prepare(map, core::ptr::addr_of_mut!(desc));
        }
        if error != 0 {
            if (*map).charged != 0 {
                crate::vma_munmap::vm_unacct_memory((*map).charged);
            }
            if mmap_file_doesnt_need_get(map as *const MmapState) {
                fput((*map).file);
            }
            crate::vma_munmap::vms_abort_munmap_vmas(
                core::ptr::addr_of_mut!((*map).vms),
                core::ptr::addr_of_mut!((*map).mas_detach),
            );
            return error as c_ulong;
        }

        /* !CONFIG_KSM: update_ksm_flags() is identity regardless of timing. */

        if !(*map).prev.is_null() || !(*map).next.is_null() {
            let mut vmg = VmaMergeStruct {
                mm,
                vmi: core::ptr::addr_of_mut!(vmi),
                prev: (*map).prev,
                middle: ptr::null_mut(),
                next: (*map).next,
                target: ptr::null_mut(),
                start: (*map).addr,
                end: (*map).end,
                pgoff: (*map).pgoff,
                anon_pgoff: (*map).anon_pgoff,
                vma_flags: (*map).vm_flags,
                file: (*map).file,
                anon_vma: ptr::null_mut(),
                policy: ptr::null_mut(),
                anon_name: ptr::null_mut(),
                state: VMA_MERGE_START,
                copied_from: ptr::null_mut(),
                bool_bits: 0,
            };
            vma = crate::vma_merge::vma_merge_new_range(core::ptr::addr_of_mut!(vmg));
        }

        if vma.is_null() {
            error = __mmap_new_vma(
                map,
                core::ptr::addr_of_mut!(vma),
                core::ptr::addr_of_mut!(desc.action),
            );
            if error != 0 {
                if (*map).charged != 0 {
                    crate::vma_munmap::vm_unacct_memory((*map).charged);
                }
                if mmap_file_doesnt_need_get(map as *const MmapState) {
                    fput((*map).file);
                }
                crate::vma_munmap::vms_abort_munmap_vmas(
                    core::ptr::addr_of_mut!((*map).vms),
                    core::ptr::addr_of_mut!((*map).mas_detach),
                );
                return error as c_ulong;
            }
            allocated_new = true;
        }

        if have_mmap_prepare && allocated_new {
            set_vma_user_defined_fields(vma, map);
        }

        __mmap_complete(map, vma);

        if have_mmap_prepare && allocated_new {
            error = bindings::mmap_action_complete(
                vma,
                core::ptr::addr_of_mut!(desc.action),
                false,
            );
            if error != 0 {
                return error as c_ulong;
            }
        }
        addr
    }
}

/* -------------------------------------------------------------------------
 * mmap_region() and do_brk_flags().
 * ------------------------------------------------------------------------- */

unsafe fn map_deny_write_exec(
    new_flags: *const bindings::vma_flags_t,
    old_flags: *const bindings::vma_flags_t,
) -> bool {
    unsafe {
        let mm = (*current_task()).mm;
        if mm.is_null() || !test_bit_plain(MMF_HAS_MDWE as c_ulong, mm_flags(mm) as *const c_ulong) {
            return false;
        }
        let newv = (*new_flags).__vma_flags[0];
        let oldv = (*old_flags).__vma_flags[0];
        if newv & VM_EXEC == 0 {
            return false;
        }
        if newv & VM_WRITE != 0 {
            return true;
        }
        oldv & VM_EXEC == 0
    }
}

#[no_mangle]
pub unsafe extern "C" fn mmap_region(
    file: *mut bindings::file,
    addr: c_ulong,
    len: c_ulong,
    vma_flags: bindings::vma_flags_t,
    pgoff: c_ulong,
    uf: *mut bindings::list_head,
) -> c_ulong {
    unsafe {
        mmap_assert_write_locked((*current_task()).mm);
        if map_deny_write_exec(core::ptr::addr_of!(vma_flags), core::ptr::addr_of!(vma_flags)) {
            return (-EACCES) as c_ulong;
        }
        if !arch_validate_flags(vma_flags.__vma_flags[0]) {
            return (-EINVAL) as c_ulong;
        }

        let mut writable_file_mapping = false;
        if !file.is_null() && crate::vma_merge::is_shared_maywrite_exact(core::ptr::addr_of!(vma_flags)) {
            let error = mapping_map_writable((*file).f_mapping);
            if error != 0 {
                return error as c_ulong;
            }
            writable_file_mapping = true;
        }

        let ret = mmap_region_inner(file, addr, len, vma_flags, pgoff, uf);
        if writable_file_mapping {
            mapping_unmap_writable((*file).f_mapping);
        }
        ret
    }
}

#[no_mangle]
pub unsafe extern "C" fn do_brk_flags(
    vmi: *mut bindings::vma_iterator,
    vma: *mut bindings::vm_area_struct,
    addr: c_ulong,
    len: c_ulong,
    vma_flags_in: bindings::vma_flags_t,
) -> c_int {
    unsafe {
        let mm = (*current_task()).mm;
        let pgoff = addr >> PAGE_SHIFT;
        let mut flags_raw = vma_flags_in.__vma_flags[0];
        flags_raw |= vma_data_default_flags_current();
        flags_raw |= VM_ACCOUNT;
        flags_raw |= mm_def_vma_flags_raw(mm);
        let flags_for_checks = bindings::vma_flags_t { __vma_flags: [flags_raw] };

        if !may_expand_vm(mm, core::ptr::addr_of!(flags_for_checks), len >> PAGE_SHIFT) {
            return -ENOMEM;
        }
        if *mm_map_count(mm) > get_sysctl_max_map_count_impl() {
            return -ENOMEM;
        }
        if crate::vma_munmap::security_vm_enough_memory_mm(mm, len >> PAGE_SHIFT) != 0 {
            return -ENOMEM;
        }

        let mut vma = vma;
        if !vma.is_null() && vm_end(vma) == addr {
            let mut vmg = VmaMergeStruct {
                mm,
                vmi,
                prev: vma,
                middle: ptr::null_mut(),
                next: ptr::null_mut(),
                target: ptr::null_mut(),
                start: addr,
                end: addr.wrapping_add(len),
                pgoff,
                anon_pgoff: pgoff,
                vma_flags: flags_raw,
                file: ptr::null_mut(),
                anon_vma: ptr::null_mut(),
                policy: ptr::null_mut(),
                anon_name: ptr::null_mut(),
                state: VMA_MERGE_START,
                copied_from: ptr::null_mut(),
                bool_bits: VMG_JUST_EXPAND,
            };
            if !crate::vma_merge::vma_merge_new_range(core::ptr::addr_of_mut!(vmg)).is_null() {
                perf_event_mmap(vma);
                let pages = len >> PAGE_SHIFT;
                *mm_total_vm(mm) = (*mm_total_vm(mm)).wrapping_add(pages);
                *mm_data_vm(mm) = (*mm_data_vm(mm)).wrapping_add(pages);
                if flags_raw & VM_LOCKED != 0 {
                    *mm_locked_vm(mm) = (*mm_locked_vm(mm)).wrapping_add(pages);
                }
                return 0;
            }
            if vmg.state == VMA_MERGE_ERROR_NOMEM {
                crate::vma_munmap::vm_unacct_memory(len >> PAGE_SHIFT);
                return -ENOMEM;
            }
        }

        if !vma.is_null() {
            let _ = vma_iter_next_range(vmi);
        }
        vma = vm_area_alloc(mm);
        if vma.is_null() {
            crate::vma_munmap::vm_unacct_memory(len >> PAGE_SHIFT);
            return -ENOMEM;
        }
        vma_set_anonymous(vma);
        vma_set_range(vma, addr, addr.wrapping_add(len), pgoff, pgoff);
        write_vma_flags_raw(vma, flags_raw);
        (*vma).vm_page_prot = vm_get_page_prot(flags_raw);
        crate::vma_munmap::vma_start_write(vma);
        if vma_iter_store_gfp_impl(vmi, vma, bindings::GFP_KERNEL) != 0 {
            vm_area_free(vma);
            crate::vma_munmap::vm_unacct_memory(len >> PAGE_SHIFT);
            return -ENOMEM;
        }
        *mm_map_count(mm) = (*mm_map_count(mm)).wrapping_add(1);

        perf_event_mmap(vma);
        let pages = len >> PAGE_SHIFT;
        *mm_total_vm(mm) = (*mm_total_vm(mm)).wrapping_add(pages);
        *mm_data_vm(mm) = (*mm_data_vm(mm)).wrapping_add(pages);
        if flags_raw & VM_LOCKED != 0 {
            *mm_locked_vm(mm) = (*mm_locked_vm(mm)).wrapping_add(pages);
        }
        0
    }
}

/* -------------------------------------------------------------------------
 * Unmapped-area searches.
 * ------------------------------------------------------------------------- */

#[no_mangle]
pub unsafe extern "C" fn unmapped_area(info: *mut bindings::vm_unmapped_area_info) -> c_ulong {
    unsafe {
        let length = (*info)
            .length
            .wrapping_add((*info).align_mask)
            .wrapping_add((*info).start_gap);
        if length < (*info).length {
            return (-ENOMEM) as c_ulong;
        }
        let mut low_limit = (*info).low_limit;
        if low_limit < read_once(core::ptr::addr_of!(mmap_min_addr)) {
            low_limit = read_once(core::ptr::addr_of!(mmap_min_addr));
        }
        let high_limit = (*info).high_limit;
        let mut low = low_limit;
        let mut vmi = vma_iterator_init((*current_task()).mm, 0);

        loop {
            if vma_iter_area_lowest(core::ptr::addr_of_mut!(vmi), low, high_limit, length) != 0 {
                return (-ENOMEM) as c_ulong;
            }
            let mut gap = vma_iter_addr(core::ptr::addr_of_mut!(vmi)).wrapping_add((*info).start_gap);
            gap = gap.wrapping_add(
                ((*info).align_offset.wrapping_sub(gap)) & (*info).align_mask,
            );
            let tmp = crate::vma_munmap::vma_next(core::ptr::addr_of_mut!(vmi));
            if !tmp.is_null() && vma_test_any(tmp, VM_STARTGAP_FLAGS) {
                if vm_start_gap(tmp) < gap.wrapping_add(length).wrapping_sub(1) {
                    low = vm_end(tmp);
                    vma_iter_reset(core::ptr::addr_of_mut!(vmi));
                    continue;
                }
            } else {
                let tmp = crate::vma_munmap::vma_prev(core::ptr::addr_of_mut!(vmi));
                if !tmp.is_null() && vm_end_gap(tmp) > gap {
                    low = vm_end_gap(tmp);
                    vma_iter_reset(core::ptr::addr_of_mut!(vmi));
                    continue;
                }
            }
            return gap;
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn unmapped_area_topdown(info: *mut bindings::vm_unmapped_area_info) -> c_ulong {
    unsafe {
        let length = (*info)
            .length
            .wrapping_add((*info).align_mask)
            .wrapping_add((*info).start_gap);
        if length < (*info).length {
            return (-ENOMEM) as c_ulong;
        }
        let mut low_limit = (*info).low_limit;
        if low_limit < read_once(core::ptr::addr_of!(mmap_min_addr)) {
            low_limit = read_once(core::ptr::addr_of!(mmap_min_addr));
        }
        let mut high_limit = (*info).high_limit;
        let mut vmi = vma_iterator_init((*current_task()).mm, 0);

        loop {
            if vma_iter_area_highest(core::ptr::addr_of_mut!(vmi), low_limit, high_limit, length) != 0 {
                return (-ENOMEM) as c_ulong;
            }
            let mut gap = vma_iter_end(core::ptr::addr_of_mut!(vmi)).wrapping_sub((*info).length);
            gap = gap.wrapping_sub(
                (gap.wrapping_sub((*info).align_offset)) & (*info).align_mask,
            );
            let gap_end = vma_iter_end(core::ptr::addr_of_mut!(vmi));
            let tmp = crate::vma_munmap::vma_next(core::ptr::addr_of_mut!(vmi));
            if !tmp.is_null() && vma_test_any(tmp, VM_STARTGAP_FLAGS) {
                if vm_start_gap(tmp) < gap_end {
                    high_limit = vm_start_gap(tmp);
                    vma_iter_reset(core::ptr::addr_of_mut!(vmi));
                    continue;
                }
            } else {
                let tmp = crate::vma_munmap::vma_prev(core::ptr::addr_of_mut!(vmi));
                if !tmp.is_null() && vm_end_gap(tmp) > gap {
                    high_limit = vm_start(tmp);
                    vma_iter_reset(core::ptr::addr_of_mut!(vmi));
                    continue;
                }
            }
            return gap;
        }
    }
}

/* -------------------------------------------------------------------------
 * Weak page-size hook and special mappings.
 * ------------------------------------------------------------------------- */

unsafe extern "C" fn vma_mmu_pagesize_body(vma: *mut bindings::vm_area_struct) -> c_ulong {
    unsafe {
        let ops = (*vma).vm_ops;
        if !ops.is_null() {
            if let Some(pagesize) = (*ops).pagesize {
                return pagesize(vma);
            }
        }
        PAGE_SIZE
    }
}

core::arch::global_asm!(
    ".text",
    ".weak vma_mmu_pagesize",
    ".type vma_mmu_pagesize,@function",
    "vma_mmu_pagesize:",
    "endbr64",
    "jmp {body}",
    ".size vma_mmu_pagesize, .-vma_mmu_pagesize",
    ".previous",
    body = sym vma_mmu_pagesize_body,
);

#[no_mangle]
pub unsafe extern "C" fn __install_special_mapping(
    mm: *mut bindings::mm_struct,
    addr: c_ulong,
    len: c_ulong,
    vm_flags: c_ulong,
    priv_: *mut c_void,
    ops: *const bindings::vm_operations_struct,
) -> *mut bindings::vm_area_struct {
    unsafe {
        let vma = vm_area_alloc(mm);
        if vma.is_null() {
            return err_ptr(-(ENOMEM as c_long));
        }
        let mut flags_raw = vm_flags;
        flags_raw |= mm_def_vma_flags_raw(mm);
        flags_raw |= VM_DONTEXPAND;
        if pgtable_supports_soft_dirty() {
            flags_raw |= VM_SOFTDIRTY;
        }
        flags_raw &= !VM_LOCKED_MASK;
        write_vma_flags_raw(vma, flags_raw);
        (*vma).vm_page_prot = vma_flags_to_page_prot(flags_raw);
        (*vma).vm_ops = ops;
        (*vma).vm_private_data = priv_;
        vma_set_range(vma, addr, addr.wrapping_add(len), 0, addr >> PAGE_SHIFT);

        let ret = crate::vma_munmap::insert_vm_struct(mm, vma);
        if ret != 0 {
            vm_area_free(vma);
            return err_ptr(ret as c_long);
        }
        vm_stat_account(mm, vma_flags_raw(vma), (len >> PAGE_SHIFT) as c_long);
        perf_event_mmap(vma);
        vma
    }
}
