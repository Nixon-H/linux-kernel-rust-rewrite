// SPDX-License-Identifier: GPL-2.0-only
//! mm/mmap.c — syscall entry points, mmap validation, unmapped-area search,
//! stack expansion, munmap/remap composition, and brk construction.
//!
//! This is a source-level conversion for the exact migration configuration.
//! Config-folded pieces are represented as such: transparent hugepages,
//! hugetlbfs, memfd seals, audit, userfaultfd completion hooks, stack-growsup,
//! LAM address untagging, and security hooks other than the capability
//! vm_enough_memory/mmap_addr helpers.  CONFIG_MULTIUSER=n makes capable()
//! constant true, so mlock_future_ok() is the oracle's constant-true function.

#![allow(missing_docs)]
#![allow(dead_code)]
#![allow(unreachable_pub)]
#![allow(improper_ctypes_definitions)]

use core::ptr;
use kernel::bindings;
use kernel::ffi::{c_int, c_long, c_ulong, c_uint};

use crate::mmap_abi::*;

#[link_section = ".rodata.str1.1"]
static FMT_REMAP_FILE_PAGES: [u8; 104] = *b"\x014mmap: %s (%d) uses deprecated remap_file_pages() syscall. See Documentation/mm/remap_file_pages.rst.\n\0";

#[link_section = ".data..once"]
#[export_name = "__already_done.1"]
static mut REMAP_FILE_PAGES_ONCE: u8 = 0;

#[inline(always)]
fn neg_errno(err: c_int) -> c_ulong {
    (-err) as c_ulong
}

#[inline(always)]
unsafe fn init_list_head(head: *mut bindings::list_head) {
    unsafe {
        (*head).next = head;
        (*head).prev = head;
    }
}

/* -------------------------------------------------------------------------
 * mmap lock helper symbols that the C compiler keeps as local out-of-line
 * copies in this translation unit.  They are exact upstream inline semantics.
 * ------------------------------------------------------------------------- */

#[inline(never)]
#[export_name = "vma_end_write_all"]
pub(crate) unsafe extern "C" fn vma_end_write_all_exact(mm: *mut bindings::mm_struct) {
    unsafe { vma_end_write_all_impl(mm) };
}

#[inline(never)]
#[export_name = "mmap_write_lock"]
pub(crate) unsafe extern "C" fn mmap_write_lock_exact(mm: *mut bindings::mm_struct) {
    unsafe { mmap_write_lock_impl(mm) };
}

#[inline(never)]
#[export_name = "mmap_write_lock_killable"]
pub(crate) unsafe extern "C" fn mmap_write_lock_killable_exact(
    mm: *mut bindings::mm_struct,
) -> c_int {
    unsafe { mmap_write_lock_killable_impl(mm) }
}

#[inline(never)]
#[export_name = "mmap_write_unlock"]
pub(crate) unsafe extern "C" fn mmap_write_unlock_exact(mm: *mut bindings::mm_struct) {
    unsafe { mmap_write_unlock_impl(mm) };
}

#[inline(never)]
#[export_name = "vm_start_gap"]
pub(crate) unsafe extern "C" fn vm_start_gap_exact(
    vma: *mut bindings::vm_area_struct,
) -> c_ulong {
    unsafe { vm_start_gap(vma) }
}

#[inline(never)]
#[export_name = "test_ti_thread_flag.constprop.0"]
pub(crate) unsafe extern "C" fn test_ti_thread_flag_constprop_exact(
    ti: *mut bindings::thread_info,
) -> bool {
    unsafe { test_ti_thread_flag_impl(ti, TIF_ADDR32) }
}

#[inline(always)]
pub(crate) unsafe fn mmap_write_downgrade_exact(mm: *mut bindings::mm_struct) {
    unsafe { mmap_write_downgrade_impl(mm) };
}

/* -------------------------------------------------------------------------
 * Page protection and mlock helpers.
 * ------------------------------------------------------------------------- */

/// Update vma->vm_page_prot to reflect vma->vm_flags.
#[no_mangle]
pub unsafe extern "C" fn vma_set_page_prot(vma: *mut bindings::vm_area_struct) {
    unsafe {
        let mut flags = vma_flags_raw(vma);
        let mut prot = vma_pgprot_modify((*vma).vm_page_prot, flags);
        if vma_wants_writenotify(vma, prot) {
            flags &= !VM_SHARED;
            prot = vma_pgprot_modify(prot, flags);
        }
        write_once(core::ptr::addr_of_mut!((*vma).vm_page_prot), prot);
    }
}

/// CONFIG_MULTIUSER is disabled, so capable(CAP_IPC_LOCK) is constant true and
/// the first upstream test is unconditionally true before any rlimit arithmetic.
#[no_mangle]
pub unsafe extern "C" fn mlock_future_ok(
    _mm: *const bindings::mm_struct,
    _is_vma_locked: bool,
    _bytes: c_ulong,
) -> bool {
    true
}

#[inline(never)]
#[export_name = "check_brk_limits"]
unsafe extern "C" fn check_brk_limits_impl(addr: c_ulong, len: c_ulong) -> c_int {
    unsafe {
        let mm = (*current_task()).mm;
        let is_def_locked = mm_def_vma_flags_raw(mm) & VM_LOCKED != 0;
        let mapped = __get_unmapped_area(
            ptr::null_mut(),
            addr,
            len,
            0,
            MAP_FIXED,
            empty_vma_flags(),
        );
        if is_err_value(mapped) {
            mapped as c_int
        } else if mlock_future_ok(mm, is_def_locked, len) {
            0
        } else {
            -EAGAIN
        }
    }
}

/* -------------------------------------------------------------------------
 * brk syscall.
 * ------------------------------------------------------------------------- */

#[inline(always)]
unsafe fn vma_lookup_impl(mm: *mut bindings::mm_struct, addr: c_ulong) -> *mut bindings::vm_area_struct {
    unsafe { mtree_load(mm_mt(mm), addr) as *mut bindings::vm_area_struct }
}

#[inline(never)]
#[export_name = "__do_sys_brk"]
unsafe extern "C" fn do_sys_brk_impl(brk: c_ulong) -> c_ulong {
    unsafe {
        let newbrk;
        let oldbrk;
        let origbrk;
        let mm = (*current_task()).mm;
        let mut populate = false;
        let mut uf: bindings::list_head = core::mem::zeroed();
        init_list_head(core::ptr::addr_of_mut!(uf));
        let mut vmi: bindings::vma_iterator = core::mem::zeroed();

        if mmap_write_lock_killable_exact(mm) != 0 {
            return (-EINTR) as c_ulong;
        }

        origbrk = read_once(mm_brk(mm));
        let min_brk = read_once(mm_start_brk(mm));
        if brk < min_brk {
            write_once(mm_brk(mm), origbrk);
            mmap_write_unlock_exact(mm);
            return origbrk;
        }

        /* check_data_rlimit(): the explicit RLIM_INFINITY test folds into the
         * same unsigned comparison used by the oracle. */
        let task = current_task();
        let rlim_data = task_rlimit(task, RLIMIT_DATA);
        let data_size = read_once(mm_end_data(mm))
            .wrapping_add(brk)
            .wrapping_sub(read_once(mm_start_brk(mm)))
            .wrapping_sub(read_once(mm_start_data(mm)));
        if rlim_data < data_size {
            write_once(mm_brk(mm), origbrk);
            mmap_write_unlock_exact(mm);
            return origbrk;
        }

        newbrk = page_align_len(brk);
        oldbrk = page_align_len(origbrk);
        if oldbrk == newbrk {
            write_once(mm_brk(mm), brk);
            mmap_write_unlock_exact(mm);
            if populate {
                __mm_populate(oldbrk, newbrk.wrapping_sub(oldbrk), 1);
            }
            return brk;
        }

        if brk <= origbrk {
            vma_iter_init(core::ptr::addr_of_mut!(vmi), mm, newbrk);
            let brkvma = vma_find(core::ptr::addr_of_mut!(vmi), oldbrk);
            if brkvma.is_null() || vm_start(brkvma) >= oldbrk {
                mmap_write_unlock_exact(mm);
                return origbrk;
            }
            write_once(mm_brk(mm), brk);
            let err = do_vmi_align_munmap(
                core::ptr::addr_of_mut!(vmi),
                brkvma,
                mm,
                newbrk,
                oldbrk,
                core::ptr::addr_of_mut!(uf),
                true,
            );
            if err != 0 {
                write_once(mm_brk(mm), origbrk);
                mmap_write_unlock_exact(mm);
                return origbrk;
            }
            /* do_vmi_align_munmap(unlock=true) has already dropped the lock. */
            if populate {
                __mm_populate(oldbrk, newbrk.wrapping_sub(oldbrk), 1);
            }
            return brk;
        }

        if check_brk_limits_impl(oldbrk, newbrk.wrapping_sub(oldbrk)) != 0 {
            write_once(mm_brk(mm), origbrk);
            mmap_write_unlock_exact(mm);
            return origbrk;
        }

        vma_iter_init(core::ptr::addr_of_mut!(vmi), mm, oldbrk);
        let limit = newbrk
            .wrapping_add(PAGE_SIZE)
            .wrapping_add(read_once(core::ptr::addr_of!(stack_guard_gap)));
        let next = vma_find(core::ptr::addr_of_mut!(vmi), limit);
        if !next.is_null()
            && newbrk.wrapping_add(PAGE_SIZE) > vm_start_gap_exact(next)
        {
            write_once(mm_brk(mm), origbrk);
            mmap_write_unlock_exact(mm);
            return origbrk;
        }

        let brkvma = mas_prev(
            core::ptr::addr_of_mut!(vmi.mas),
            read_once(mm_start_brk(mm)),
        ) as *mut bindings::vm_area_struct;
        let err = do_brk_flags(
            core::ptr::addr_of_mut!(vmi),
            brkvma,
            oldbrk,
            newbrk.wrapping_sub(oldbrk),
            empty_vma_flags(),
        );
        if err < 0 {
            write_once(mm_brk(mm), origbrk);
            mmap_write_unlock_exact(mm);
            return origbrk;
        }

        write_once(mm_brk(mm), brk);
        populate = mm_def_vma_flags_raw(mm) & VM_LOCKED != 0;
        mmap_write_unlock_exact(mm);
        if populate {
            __mm_populate(oldbrk, newbrk.wrapping_sub(oldbrk), 1);
        }
        brk
    }
}

/// Native x86-64 brk(2) entry.
#[no_mangle]
pub unsafe extern "C" fn __x64_sys_brk(regs: *const bindings::pt_regs) -> c_long {
    unsafe { do_sys_brk_impl((*regs).di) as c_long }
}

/* -------------------------------------------------------------------------
 * do_mmap() and mmap syscall entry.
 * ------------------------------------------------------------------------- */

#[inline(always)]
unsafe fn round_hint_to_min_impl(hint: c_ulong) -> c_ulong {
    let hint = hint & PAGE_MASK;
    if hint != 0 && hint < read_once(core::ptr::addr_of!(mmap_min_addr)) {
        page_align_len(read_once(core::ptr::addr_of!(mmap_min_addr)))
    } else {
        hint
    }
}

#[inline(always)]
unsafe fn can_mmap_file_impl(file: *mut bindings::file) -> bool {
    unsafe {
        let fop = (*file).f_op;
        let has_mmap = (*fop).mmap.is_some();
        let has_prepare = (*fop).mmap_prepare.is_some();
        if has_mmap && has_prepare {
            return false;
        }
        has_mmap || has_prepare
    }
}

/// Perform a userland memory mapping.  See upstream mm/mmap.c for the full
/// contract; the implementation below is the active-config composition of that
/// contract, including the file/no-file validation split.
#[no_mangle]
pub unsafe extern "C" fn do_mmap(
    file: *mut bindings::file,
    addr: c_ulong,
    len: c_ulong,
    prot: c_ulong,
    flags: c_ulong,
    vma_flags: bindings::vma_flags_t,
    pgoff: c_ulong,
    populate: *mut c_ulong,
    uf: *mut bindings::list_head,
) -> c_ulong {
    unsafe {
        let mm = (*current_task()).mm;
        let mut pkey: c_ulong = 0;
        let mut addr = addr;
        let mut len = len;
        let mut prot = prot;
        let mut flags = flags;
        let mut pgoff = pgoff;
        let mut vma_flags = vma_flags;

        *populate = 0;
        mmap_assert_write_locked(mm);

        if len == 0 {
            return neg_errno(EINVAL);
        }

        if prot & PROT_READ != 0
            && (*current_task()).personality as c_ulong & READ_IMPLIES_EXEC != 0
        {
            if file.is_null()
                || path_noexec(core::ptr::addr_of!((*file).__bindgen_anon_1.f_path)) == 0
            {
                prot |= PROT_EXEC;
            }
        }

        if flags & MAP_FIXED_NOREPLACE != 0 {
            flags |= MAP_FIXED;
        }
        if flags & MAP_FIXED == 0 {
            addr = round_hint_to_min_impl(addr);
        }

        len = page_align_len(len);
        if len == 0 {
            return neg_errno(ENOMEM);
        }
        if pgoff.wrapping_add(len >> PAGE_SHIFT) < pgoff {
            return neg_errno(EOVERFLOW);
        }
        if read_once(mm_map_count(mm)) > get_sysctl_max_map_count_impl() {
            return neg_errno(ENOMEM);
        }

        if prot == PROT_EXEC {
            let key = execute_only_pkey_impl(mm);
            if key >= 0 {
                pkey = key as c_ulong;
            }
        }

        vf_set_mask(
            core::ptr::addr_of_mut!(vma_flags),
            legacy_to_vma_flags_impl(calc_vm_prot_bits_impl(prot, pkey)),
        );
        vf_set_mask(
            core::ptr::addr_of_mut!(vma_flags),
            legacy_to_vma_flags_impl(calc_vm_flag_bits_impl(file, flags)),
        );
        vf_set_mask(
            core::ptr::addr_of_mut!(vma_flags),
            legacy_to_vma_flags_impl(mm_def_vma_flags_raw(mm)),
        );
        vf_set_mask(
            core::ptr::addr_of_mut!(vma_flags),
            mk_vma_flags_mask(VM_MAYREAD | VM_MAYWRITE | VM_MAYEXEC),
        );

        addr = __get_unmapped_area(file, addr, len, pgoff, flags, vma_flags);
        if is_err_value(addr) {
            return addr;
        }

        if flags & MAP_FIXED_NOREPLACE != 0
            && !find_vma_intersection(mm, addr, addr.wrapping_add(len)).is_null()
        {
            return neg_errno(EEXIST);
        }

        if flags & MAP_LOCKED != 0 && !can_do_mlock() {
            return neg_errno(EPERM);
        }
        if !mlock_future_ok(
            mm,
            vf_test(core::ptr::addr_of!(vma_flags), VM_LOCKED),
            len,
        ) {
            return neg_errno(EAGAIN);
        }

        if !file.is_null() {
            let inode = file_inode(file);
            if !file_mmap_ok_impl(file, inode, pgoff, len) {
                return neg_errno(EOVERFLOW);
            }

            let mut flags_mask = LEGACY_MAP_MASK;
            if (*(*file).f_op).fop_flags & FOP_MMAP_SYNC != 0 {
                flags_mask |= MAP_SYNC;
            }

            let map_type = flags & MAP_TYPE;
            let mut shared = false;
            if map_type == MAP_SHARED {
                flags &= LEGACY_MAP_MASK;
                shared = true;
            } else if map_type == MAP_SHARED_VALIDATE {
                shared = true;
            } else if map_type != MAP_PRIVATE {
                return neg_errno(EINVAL);
            }

            if shared {
                if flags & !flags_mask != 0 {
                    return neg_errno(EOPNOTSUPP);
                }
                if prot & PROT_WRITE != 0 {
                    if (*file).f_mode & FMODE_WRITE == 0 {
                        return neg_errno(EACCES);
                    }
                    /* CONFIG_SWAP is disabled, so IS_SWAPFILE() is constant 0. */
                }
                if (*inode).i_flags & S_APPEND != 0 && (*file).f_mode & FMODE_WRITE != 0 {
                    return neg_errno(EACCES);
                }

                vf_set_mask(
                    core::ptr::addr_of_mut!(vma_flags),
                    mk_vma_flags_mask(VM_SHARED | VM_MAYSHARE),
                );
                if (*file).f_mode & FMODE_WRITE == 0 {
                    vf_clear_mask(
                        core::ptr::addr_of_mut!(vma_flags),
                        VM_MAYWRITE | VM_SHARED,
                    );
                }
            }

            if (*file).f_mode & 1 == 0 {
                return neg_errno(EACCES);
            }
            if path_noexec(core::ptr::addr_of!((*file).__bindgen_anon_1.f_path)) != 0 {
                if vf_test(core::ptr::addr_of!(vma_flags), VM_EXEC) {
                    return neg_errno(EPERM);
                }
                vf_clear_mask(core::ptr::addr_of_mut!(vma_flags), VM_MAYEXEC);
            }

            if !can_mmap_file_impl(file) {
                return neg_errno(ENODEV);
            }
            if vf_can_grow(core::ptr::addr_of!(vma_flags)) {
                return neg_errno(EINVAL);
            }
            /* CONFIG_MEMFD_CREATE=n: memfd_check_seals_mmap() is a no-op. */
        } else {
            match flags & MAP_TYPE {
                x if x == MAP_SHARED => {
                    if vf_can_grow(core::ptr::addr_of!(vma_flags)) {
                        return neg_errno(EINVAL);
                    }
                    pgoff = 0;
                    vf_set_mask(
                        core::ptr::addr_of_mut!(vma_flags),
                        mk_vma_flags_mask(VM_SHARED | VM_MAYSHARE),
                    );
                }
                x if x == MAP_DROPPABLE => {
                    let droppable = mk_vma_flags_mask(VM_DROPPABLE);
                    if vf_empty(core::ptr::addr_of!(droppable)) {
                        return neg_errno(EOPNOTSUPP);
                    }
                    vf_set_mask(core::ptr::addr_of_mut!(vma_flags), droppable);
                    if flags & (MAP_LOCKED | MAP_HUGETLB) != 0 {
                        return neg_errno(EINVAL);
                    }
                    if vf_can_grow(core::ptr::addr_of!(vma_flags)) {
                        return neg_errno(EINVAL);
                    }
                    vf_set_mask(
                        core::ptr::addr_of_mut!(vma_flags),
                        mk_vma_flags_mask(VM_NORESERVE),
                    );
                    vf_set_mask(
                        core::ptr::addr_of_mut!(vma_flags),
                        mk_vma_flags_mask(VM_WIPEONFORK | VM_DONTDUMP),
                    );
                    pgoff = addr >> PAGE_SHIFT;
                }
                x if x == MAP_PRIVATE => {
                    pgoff = addr >> PAGE_SHIFT;
                }
                _ => return neg_errno(EINVAL),
            }
        }

        if flags & MAP_NORESERVE != 0 {
            if read_once(core::ptr::addr_of!(sysctl_overcommit_memory)) != OVERCOMMIT_NEVER {
                vf_set_mask(
                    core::ptr::addr_of_mut!(vma_flags),
                    mk_vma_flags_mask(VM_NORESERVE),
                );
            }
            /* Hugetlbfs is disabled; is_file_hugepages(file) is false. */
        }

        let ret = mmap_region(file, addr, len, vma_flags, pgoff, uf);
        if !is_err_value(ret)
            && (vf_test(core::ptr::addr_of!(vma_flags), VM_LOCKED)
                || flags & (MAP_POPULATE | MAP_NONBLOCK) == MAP_POPULATE)
        {
            *populate = len;
        }
        ret
    }
}

#[no_mangle]
pub unsafe extern "C" fn ksys_mmap_pgoff(
    addr: c_ulong,
    len: c_ulong,
    prot: c_ulong,
    flags: c_ulong,
    fd: c_ulong,
    pgoff: c_ulong,
) -> c_ulong {
    unsafe {
        let mut file: *mut bindings::file = ptr::null_mut();
        let retval;
        if flags & MAP_ANONYMOUS == 0 {
            file = fget(fd as c_uint);
            if file.is_null() {
                return neg_errno(EBADF);
            }
            if flags & MAP_HUGETLB != 0 {
                retval = neg_errno(EINVAL);
                fput(file);
                return retval;
            }
        } else if flags & MAP_HUGETLB != 0 {
            return neg_errno(EINVAL);
        }

        retval = vm_mmap_pgoff(file, addr, len, prot, flags, pgoff);
        if !file.is_null() {
            fput(file);
        }
        retval
    }
}

/// Native x86-64 mmap(2) entry; register order di,si,dx,r10,r8,r9.
#[no_mangle]
pub unsafe extern "C" fn __x64_sys_mmap_pgoff(regs: *const bindings::pt_regs) -> c_long {
    unsafe {
        ksys_mmap_pgoff(
            (*regs).di,
            (*regs).si,
            (*regs).dx,
            (*regs).r10,
            (*regs).r8,
            (*regs).r9,
        ) as c_long
    }
}

/* -------------------------------------------------------------------------
 * Unmapped-area allocation.
 * ------------------------------------------------------------------------- */

#[inline(always)]
fn stack_guard_placement_impl(_vma_flags: bindings::vma_flags_t) -> c_ulong {
    /* CONFIG_X86_USER_SHADOW_STACK=n makes VMA_SHADOW_STACK empty. */
    0
}

#[no_mangle]
pub unsafe extern "C" fn vm_unmapped_area(
    info: *mut bindings::vm_unmapped_area_info,
) -> c_ulong {
    unsafe {
        if (*info).flags & VM_UNMAPPED_AREA_TOPDOWN != 0 {
            unmapped_area_topdown(info)
        } else {
            unmapped_area(info)
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn generic_get_unmapped_area(
    filp: *mut bindings::file,
    addr: c_ulong,
    len: c_ulong,
    pgoff: c_ulong,
    flags: c_ulong,
    vma_flags: bindings::vma_flags_t,
) -> c_ulong {
    unsafe {
        let _ = pgoff;
        let _ = filp;
        let mm = (*current_task()).mm;
        let mmap_end = task_size_current();
        if len > mmap_end.wrapping_sub(read_once(core::ptr::addr_of!(mmap_min_addr))) {
            return neg_errno(ENOMEM);
        }
        if flags & MAP_FIXED != 0 {
            return addr;
        }

        let mut addr = addr;
        if addr != 0 {
            addr = page_align_len(addr);
            let mut prev: *mut bindings::vm_area_struct = ptr::null_mut();
            let vma = find_vma_prev(mm, addr, core::ptr::addr_of_mut!(prev));
            if mmap_end.wrapping_sub(len) >= addr
                && addr >= read_once(core::ptr::addr_of!(mmap_min_addr))
                && (vma.is_null() || addr.wrapping_add(len) <= vm_start_gap_exact(vma))
                && (prev.is_null() || addr >= vm_end_gap(prev))
            {
                return addr;
            }
        }

        let mut info = bindings::vm_unmapped_area_info {
            flags: 0,
            length: len,
            low_limit: mm_mmap_base(mm),
            high_limit: mmap_end,
            align_mask: 0,
            align_offset: 0,
            start_gap: stack_guard_placement_impl(vma_flags),
        };
        vm_unmapped_area(core::ptr::addr_of_mut!(info))
    }
}

#[no_mangle]
pub unsafe extern "C" fn generic_get_unmapped_area_topdown(
    filp: *mut bindings::file,
    addr: c_ulong,
    len: c_ulong,
    pgoff: c_ulong,
    flags: c_ulong,
    vma_flags: bindings::vma_flags_t,
) -> c_ulong {
    unsafe {
        let _ = pgoff;
        let _ = filp;
        let mm = (*current_task()).mm;
        let mmap_end = task_size_current();
        if len > mmap_end.wrapping_sub(read_once(core::ptr::addr_of!(mmap_min_addr))) {
            return neg_errno(ENOMEM);
        }
        if flags & MAP_FIXED != 0 {
            return addr;
        }

        let mut addr = addr;
        if addr != 0 {
            addr = page_align_len(addr);
            let mut prev: *mut bindings::vm_area_struct = ptr::null_mut();
            let vma = find_vma_prev(mm, addr, core::ptr::addr_of_mut!(prev));
            if mmap_end.wrapping_sub(len) >= addr
                && addr >= read_once(core::ptr::addr_of!(mmap_min_addr))
                && (vma.is_null() || addr.wrapping_add(len) <= vm_start_gap_exact(vma))
                && (prev.is_null() || addr >= vm_end_gap(prev))
            {
                return addr;
            }
        }

        let mut info = bindings::vm_unmapped_area_info {
            flags: VM_UNMAPPED_AREA_TOPDOWN,
            length: len,
            low_limit: PAGE_SIZE,
            high_limit: mm_mmap_base(mm),
            align_mask: 0,
            align_offset: 0,
            start_gap: stack_guard_placement_impl(vma_flags),
        };
        addr = vm_unmapped_area(core::ptr::addr_of_mut!(info));

        if addr & PAGE_ALIGN_MASK != 0 {
            info.flags = 0;
            info.low_limit = page_align_len(task_size_low_current() / 3);
            info.high_limit = mmap_end;
            addr = vm_unmapped_area(core::ptr::addr_of_mut!(info));
        }
        addr
    }
}

#[no_mangle]
pub unsafe extern "C" fn mm_get_unmapped_area_vmaflags(
    filp: *mut bindings::file,
    addr: c_ulong,
    len: c_ulong,
    pgoff: c_ulong,
    flags: c_ulong,
    vma_flags: bindings::vma_flags_t,
) -> c_ulong {
    unsafe {
        let legacy = vf_raw(core::ptr::addr_of!(vma_flags));
        if mm_flags_test((*current_task()).mm, MMF_TOPDOWN) {
            arch_get_unmapped_area_topdown(filp, addr, len, pgoff, flags, legacy)
        } else {
            arch_get_unmapped_area(filp, addr, len, pgoff, flags, legacy)
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn __get_unmapped_area(
    file: *mut bindings::file,
    addr: c_ulong,
    len: c_ulong,
    pgoff: c_ulong,
    flags: c_ulong,
    vma_flags: bindings::vma_flags_t,
) -> c_ulong {
    unsafe {
        if len > task_size_current() {
            return neg_errno(ENOMEM);
        }

        let mut get_area: Option<
            unsafe extern "C" fn(
                *mut bindings::file,
                c_ulong,
                c_ulong,
                c_ulong,
                c_ulong,
            ) -> c_ulong,
        > = None;
        if !file.is_null() {
            get_area = (*(*file).f_op).get_unmapped_area;
        } else if flags & MAP_SHARED != 0 {
            get_area = Some(shmem_get_unmapped_area);
        }

        let mut pgoff = pgoff;
        if file.is_null() {
            pgoff = 0;
        }

        let addr = if let Some(get_area_fn) = get_area {
            get_area_fn(file, addr, len, pgoff, flags)
        } else {
            mm_get_unmapped_area_vmaflags(file, addr, len, pgoff, flags, vma_flags)
        };
        if is_err_value(addr) {
            return addr;
        }
        if addr > task_size_current().wrapping_sub(len) {
            return neg_errno(ENOMEM);
        }
        if addr & PAGE_ALIGN_MASK != 0 {
            return neg_errno(EINVAL);
        }
        let error = cap_mmap_addr(addr);
        if error != 0 {
            (error as c_long) as c_ulong
        } else {
            addr
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn mm_get_unmapped_area(
    file: *mut bindings::file,
    addr: c_ulong,
    len: c_ulong,
    pgoff: c_ulong,
    flags: c_ulong,
) -> c_ulong {
    unsafe {
        mm_get_unmapped_area_vmaflags(file, addr, len, pgoff, flags, empty_vma_flags())
    }
}

/* -------------------------------------------------------------------------
 * VMA lookup and stack expansion.
 * ------------------------------------------------------------------------- */

#[no_mangle]
pub unsafe extern "C" fn find_vma_intersection(
    mm: *mut bindings::mm_struct,
    start_addr: c_ulong,
    end_addr: c_ulong,
) -> *mut bindings::vm_area_struct {
    unsafe {
        let mut index = start_addr;
        mmap_assert_locked(mm);
        mt_find(
            mm_mt(mm),
            core::ptr::addr_of_mut!(index),
            end_addr.wrapping_sub(1),
        ) as *mut bindings::vm_area_struct
    }
}

#[no_mangle]
pub unsafe extern "C" fn find_vma(
    mm: *mut bindings::mm_struct,
    addr: c_ulong,
) -> *mut bindings::vm_area_struct {
    unsafe {
        let mut index = addr;
        mmap_assert_locked(mm);
        mt_find(mm_mt(mm), core::ptr::addr_of_mut!(index), c_ulong::MAX)
            as *mut bindings::vm_area_struct
    }
}

#[no_mangle]
pub unsafe extern "C" fn find_vma_prev(
    mm: *mut bindings::mm_struct,
    addr: c_ulong,
    pprev: *mut *mut bindings::vm_area_struct,
) -> *mut bindings::vm_area_struct {
    unsafe {
        let mut vmi = vma_iterator_init(mm, addr);
        let mut vma = vma_iter_load(core::ptr::addr_of_mut!(vmi));
        *pprev = vma_prev(core::ptr::addr_of_mut!(vmi));
        if vma.is_null() {
            vma = vma_next(core::ptr::addr_of_mut!(vmi));
        }
        vma
    }
}

#[no_mangle]
pub unsafe extern "C" fn expand_stack_locked(
    vma: *mut bindings::vm_area_struct,
    address: c_ulong,
) -> c_int {
    unsafe { expand_downwards(vma, address) }
}

#[no_mangle]
pub unsafe extern "C" fn find_extend_vma_locked(
    mm: *mut bindings::mm_struct,
    addr: c_ulong,
) -> *mut bindings::vm_area_struct {
    unsafe {
        let addr = addr & PAGE_MASK;
        let vma = find_vma(mm, addr);
        if vma.is_null() {
            return ptr::null_mut();
        }
        if vm_start(vma) <= addr {
            return vma;
        }
        let start = vm_start(vma);
        if expand_stack_locked(vma, addr) != 0 {
            return ptr::null_mut();
        }
        if vma_test(vma, VM_LOCKED) {
            populate_vma_page_range(vma, addr, start, ptr::null_mut());
        }
        vma
    }
}

#[inline(always)]
fn vma_expand_up_impl(_vma: *mut bindings::vm_area_struct, _addr: c_ulong) -> c_int {
    -EFAULT
}

#[no_mangle]
pub unsafe extern "C" fn expand_stack(
    mm: *mut bindings::mm_struct,
    addr: c_ulong,
) -> *mut bindings::vm_area_struct {
    unsafe {
        mmap_read_unlock_impl(mm);
        if mmap_write_lock_killable_exact(mm) != 0 {
            return ptr::null_mut();
        }
        let mut prev: *mut bindings::vm_area_struct = ptr::null_mut();
        let mut vma = find_vma_prev(mm, addr, core::ptr::addr_of_mut!(prev));
        let mut success = !vma.is_null() && vm_start(vma) <= addr;
        if !success && !prev.is_null() && vma_expand_up_impl(prev, addr) == 0 {
            vma = prev;
            success = true;
        }
        if !success && !vma.is_null() && expand_downwards(vma, addr) == 0 {
            success = true;
        }
        if !success {
            mmap_write_unlock_exact(mm);
            return ptr::null_mut();
        }
        mmap_write_downgrade_exact(mm);
        vma
    }
}

/* -------------------------------------------------------------------------
 * munmap and deprecated remap_file_pages syscall.
 * ------------------------------------------------------------------------- */

#[no_mangle]
pub unsafe extern "C" fn do_munmap(
    mm: *mut bindings::mm_struct,
    start: c_ulong,
    len: c_ulong,
    uf: *mut bindings::list_head,
) -> c_int {
    unsafe {
        let mut vmi = vma_iterator_init(mm, start);
        do_vmi_munmap(core::ptr::addr_of_mut!(vmi), mm, start, len, uf, false)
    }
}

#[no_mangle]
pub unsafe extern "C" fn vm_munmap(start: c_ulong, len: c_ulong) -> c_int {
    unsafe { __vm_munmap(start, len, false) }
}

#[no_mangle]
pub unsafe extern "C" fn __x64_sys_munmap(regs: *const bindings::pt_regs) -> c_long {
    unsafe {
        let addr = untagged_addr_impl((*regs).di);
        __vm_munmap(addr, (*regs).si, true) as c_long
    }
}

#[no_mangle]
pub unsafe extern "C" fn __x64_sys_remap_file_pages(
    regs: *const bindings::pt_regs,
) -> c_long {
    unsafe {
        let mut start = (*regs).di;
        let mut size = (*regs).si;
        let mut prot = (*regs).dx;
        let pgoff = (*regs).r10;
        let mut flags = (*regs).r8;
        let mm = (*current_task()).mm;
        let mut populate: c_ulong = 0;
        let mut ret: c_ulong = neg_errno(EINVAL);

        if read_once(core::ptr::addr_of!(REMAP_FILE_PAGES_ONCE)) == 0 {
            write_once(core::ptr::addr_of_mut!(REMAP_FILE_PAGES_ONCE), 1);
            let task = current_task();
            bindings::_printk(
                FMT_REMAP_FILE_PAGES.as_ptr().cast(),
                core::ptr::addr_of!((*task).comm).cast::<kernel::ffi::c_char>(),
                (*task).pid,
            );
        }

        if prot != 0 {
            return ret as c_long;
        }
        start &= PAGE_MASK;
        size &= PAGE_MASK;
        if start.wrapping_add(size) <= start {
            return ret as c_long;
        }
        if pgoff.wrapping_add(size >> PAGE_SHIFT) < pgoff {
            return ret as c_long;
        }

        if mmap_read_lock_killable_impl(mm) != 0 {
            return (-EINTR) as c_long;
        }

        let mut vma = vma_lookup_impl(mm, start);
        if vma.is_null() || !vma_test(vma, VM_SHARED) {
            mmap_read_unlock_impl(mm);
            return ret as c_long;
        }

        if vma_test(vma, VM_READ) { prot |= PROT_READ; }
        if vma_test(vma, VM_WRITE) { prot |= PROT_WRITE; }
        if vma_test(vma, VM_EXEC) { prot |= PROT_EXEC; }

        flags &= MAP_NONBLOCK;
        flags |= MAP_SHARED | MAP_FIXED | MAP_POPULATE;
        if vma_test(vma, VM_LOCKED) {
            flags |= MAP_LOCKED;
        }

        let saved_vm_flags = vma_flags_raw(vma);
        let file = (*vma).vm_file;
        get_file(file);
        mmap_read_unlock_impl(mm);

        /* security_mmap_file() folds to zero in this configuration. */
        if mmap_write_lock_killable_exact(mm) != 0 {
            fput(file);
            return (-EINTR) as c_long;
        }

        vma = vma_lookup_impl(mm, start);
        let mut valid = !vma.is_null();
        if valid {
            valid = vma_flags_raw(vma) == saved_vm_flags && (*vma).vm_file == file;
        }

        if valid && start.wrapping_add(size) > vm_end(vma) {
            let limit = start.wrapping_add(size);
            let mut vmi = vma_iterator_init(mm, vm_end(vma));
            let mut prev = vma;
            let mut next = vma_find(core::ptr::addr_of_mut!(vmi), limit);
            while !next.is_null() {
                if vm_start(next) != vm_end(prev) {
                    valid = false;
                    break;
                }
                if (*next).vm_file != (*vma).vm_file {
                    valid = false;
                    break;
                }
                if vma_flags_raw(next) != vma_flags_raw(vma) {
                    valid = false;
                    break;
                }
                if limit <= vm_end(next) {
                    break;
                }
                prev = next;
                next = vma_find(core::ptr::addr_of_mut!(vmi), limit);
            }
            if next.is_null() {
                valid = false;
            }
        }

        if valid {
            ret = do_mmap(
                (*vma).vm_file,
                start,
                size,
                prot,
                flags,
                empty_vma_flags(),
                pgoff,
                core::ptr::addr_of_mut!(populate),
                ptr::null_mut(),
            );
        }

        mmap_write_unlock_exact(mm);
        fput(file);
        if populate != 0 {
            __mm_populate(ret, populate, 1);
        }
        if !is_err_value(ret) {
            ret = 0;
        }
        ret as c_long
    }
}

/* -------------------------------------------------------------------------
 * vm_brk_flags().
 * ------------------------------------------------------------------------- */

#[no_mangle]
pub unsafe extern "C" fn vm_brk_flags(
    addr: c_ulong,
    request: c_ulong,
    is_exec: bool,
) -> c_int {
    unsafe {
        let vma_flags = if is_exec {
            mk_vma_flags_mask(VM_EXEC)
        } else {
            empty_vma_flags()
        };
        let mm = (*current_task()).mm;
        let len = page_align_len(request);
        let mut uf: bindings::list_head = core::mem::zeroed();
        init_list_head(core::ptr::addr_of_mut!(uf));
        let mut vmi = vma_iterator_init(mm, addr);

        if len < request {
            return -ENOMEM;
        }
        if len == 0 {
            return 0;
        }
        if mmap_write_lock_killable_exact(mm) != 0 {
            return -EINTR;
        }

        let mut ret = check_brk_limits_impl(addr, len);
        if ret == 0 {
            ret = do_vmi_munmap(
                core::ptr::addr_of_mut!(vmi),
                mm,
                addr,
                len,
                core::ptr::addr_of_mut!(uf),
                false,
            );
        }
        if ret == 0 {
            let vma = vma_prev(core::ptr::addr_of_mut!(vmi));
            ret = do_brk_flags(core::ptr::addr_of_mut!(vmi), vma, addr, len, vma_flags);
            let populate = mm_def_vma_flags_raw(mm) & VM_LOCKED != 0;
            mmap_write_unlock_exact(mm);
            if populate && ret == 0 {
                __mm_populate(addr, len, 1);
            }
            return ret;
        }

        mmap_write_unlock_exact(mm);
        ret
    }
}
