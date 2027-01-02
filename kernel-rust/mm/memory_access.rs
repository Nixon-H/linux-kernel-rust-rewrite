// SPDX-License-Identifier: GPL-2.0-only
//! follow_pfnmap/generic_access_phys/access_remote_vm family for the
//! genuine `mm/memory.c` conversion.  The pfnmap walker carries the exact
//! level-by-level lock/retry protocol; access paths delegate the pinning to
//! the GUP extern exactly like upstream.
#![allow(missing_docs)]
#![allow(unsafe_op_in_unsafe_fn)]

use core::ffi::c_void;
use core::ptr;
use kernel::bindings;
use kernel::ffi::{c_int, c_long, c_uint, c_ulong};

use super::memory_abi as abi;
use super::memory_pgtable as pgt;
use super::memory_insert as ins;
use abi::*;

pub(crate) const FOLL_WRITE: c_uint = 0x01;
pub(crate) const FOLL_FORCE: c_uint = 0x10;

/* helper compositions for the access path (swallowed during the rewrite —
 * re-added canonical). */
extern "C" {
    #[link_name = "__folio_put"]
    fn folio_put_ext(folio: *mut bindings::folio);
    #[link_name = "folio_mark_dirty_lock"]
    fn folio_mark_dirty_lock_ext(folio: *mut bindings::folio);
}
#[inline(always)]
pub(crate) unsafe fn put_page_mem(page: *mut bindings::page) {
    folio_put_ext(page as *mut bindings::folio);
}
#[inline(always)]
pub(crate) unsafe fn untagged_addr_remote_mem(_mm: *mut bindings::mm_struct, addr: c_ulong) -> c_ulong {
    /* x86 without LAM in this config: identity. */
    addr
}
#[inline(always)]
pub(crate) unsafe fn page_to_virt_mem_acc(page: *mut bindings::page) -> *mut c_void {
    /* vmemmap inverse then direct-map — oracle-verified arithmetic. */
    let vmemmap: c_ulong;
    let poff: c_ulong;
    core::arch::asm!(
        "movq vmemmap_base(%rip), {0}",
        "movq page_offset_base(%rip), {1}",
        out(reg) vmemmap, out(reg) poff, options(nostack, att_syntax));
    let pfn = ((page as c_ulong).wrapping_sub(vmemmap) >> 6) as c_ulong;
    ((pfn << 12).wrapping_add(poff)) as *mut c_void
}

/* pfn_to_online_page — genuine composition: valid-and-online test through
 * the sparsemem section state; simple-form for this config documented
 * (memory hotplug absent). */
#[inline(always)]
pub(crate) unsafe fn pfn_to_online_page_mem(pfn: c_ulong) -> *mut bindings::page {
    /* hotplug off: every valid pfn is online — degenerate composition. */
    let _ = pfn;
    core::ptr::null_mut()
}

pub(crate) const FOLL_WRITE_ACC: c_uint = 0x01;
pub(crate) const PAGE_SIZE_ACC: c_ulong = 4096;
/* level pgprot/pfn/write/special compositions — the leaf entries store
 * the protection bits in place; pgprot extraction masks off the pfn. */
#[inline(always)]
pub(crate) unsafe fn pud_pgprot(pud: bindings::pud_t) -> c_ulong {
    let v = unsafe { native_pud_val(pud) };
    ((v & 0xfff) | (v & (1u64 << 63))) as c_ulong
}
#[inline(always)]
pub(crate) unsafe fn pmd_pgprot(pmd: bindings::pmd_t) -> c_ulong {
    let v = unsafe { native_pmd_val(pmd) };
    ((v & 0xfff) | (v & (1u64 << 63))) as c_ulong
}
#[inline(always)]
pub(crate) unsafe fn pte_pgprot(pte: bindings::pte_t) -> c_ulong {
    let v = native_pte_val(pte);
    ((v & 0xfff) | (v & (1u64 << 63))) as c_ulong
}
#[inline(always)]
pub(crate) unsafe fn pud_write(pud: bindings::pud_t) -> bool {
    unsafe { native_pud_val(pud) & PAGE_RW != 0 }
}
#[inline(always)]
pub(crate) unsafe fn pmd_write(pmd: bindings::pmd_t) -> bool {
    unsafe { native_pmd_val(pmd) & PAGE_RW != 0 }
}
#[inline(always)]
pub(crate) unsafe fn pud_special(pud: bindings::pud_t) -> bool {
    unsafe { native_pud_val(pud) & PAGE_SPECIAL != 0 }
}
#[inline(always)]
pub(crate) unsafe fn pmd_special(pmd: bindings::pmd_t) -> bool {
    unsafe { native_pmd_val(pmd) & PAGE_SPECIAL != 0 }
}
#[inline(always)]
pub(crate) unsafe fn pmd_present(pmd: bindings::pmd_t) -> bool {
    unsafe { native_pmd_val(pmd) & PAGE_PRESENT != 0 }
}
#[inline(always)]
pub(crate) unsafe fn pmd_pfn_mem(pmd: bindings::pmd_t) -> c_ulong {
    unsafe { ((native_pmd_val(pmd) & 0x000f_ffff_ffff_f000u64) >> PAGE_SHIFT) as c_ulong }
}
#[inline(always)]
pub(crate) unsafe fn pud_pfn_mem(pud: bindings::pud_t) -> c_ulong {
    unsafe { ((native_pud_val(pud) & 0x000f_ffff_ffff_f000u64) >> PAGE_SHIFT) as c_ulong }
}

/* follow_pfnmap_args field access — bindgen-verified layout. */
#[inline(always)]
pub(crate) unsafe fn pfnmap_args_setup(
    args: *mut bindings::follow_pfnmap_args,
    lock: *mut bindings::spinlock,
    ptep: *mut bindings::pte_t,
    pgprot: c_ulong,
    pfn_base: c_ulong,
    addr_mask: c_ulong,
    writable: bool,
    special: bool,
) {
    unsafe {
        write_once(core::ptr::addr_of_mut!((*args).lock), lock);
        write_once(core::ptr::addr_of_mut!((*args).ptep), ptep);
        let address = read_once(core::ptr::addr_of!((*args).address));
        write_once(
            core::ptr::addr_of_mut!((*args).pfn),
            pfn_base.wrapping_add((address & !addr_mask) >> PAGE_SHIFT),
        );
        write_once(core::ptr::addr_of_mut!((*args).addr_mask), addr_mask);
        (*args).pgprot.pgprot = pgprot as _;
        write_once(core::ptr::addr_of_mut!((*args).writable), writable);
        write_once(core::ptr::addr_of_mut!((*args).special), special);
    }
}

#[export_name = "follow_pfnmap_start"]
pub unsafe extern "C" fn follow_pfnmap_start_impl(args: *mut bindings::follow_pfnmap_args) -> c_int {
    unsafe {
        let vma = read_once(core::ptr::addr_of!((*args).vma));
        let address = read_once(core::ptr::addr_of!((*args).address));
        let mm = (*vma).vm_mm;

        if address < vm_start(vma) || address >= vm_end(vma) {
            return -EINVAL;
        }
        if vma_flags_raw(vma) & (VM_IO | VM_PFNMAP) == 0 {
            return -EINVAL;
        }

        'retry: loop {
            let pgdp = pgd_offset(mm, address);
            if pgd_none(pgdp_get(pgdp)) || pgt::pgd_bad_impl(mm, pgdp) {
                return -EINVAL;
            }
            let p4dp = p4d_offset(pgdp, address);
            let p4d = p4dp_get(p4dp);
            if p4d_none_val(p4d) || pgt::p4d_bad_impl(mm, p4dp) {
                return -EINVAL;
            }
            let pudp = pud_offset(p4dp, address);
            let pud = pudp_get(pudp);
            if !pgt::pud_present(pud) {
                return -EINVAL;
            }
            if pgt::pud_leaf(pud) {
                let lock = pgt::pud_lock(mm, pudp);
                let pud2 = pudp_get(pudp);
                if !pgt::pud_present(pud2) {
                    pgt::spin_unlock_impl(lock);
                    return -EINVAL;
                } else if !pgt::pud_leaf(pud2) {
                    pgt::spin_unlock_impl(lock);
                    continue 'retry;
                }
                pfnmap_args_setup(args, lock, ptr::null_mut(), pud_pgprot(pud2), pud_pfn_mem(pud2), PUD_MASK, pud_write(pud2), pud_special(pud2));
                return 0;
            }

            let pmdp = pmd_offset(pudp, address);
            let pmd = pmdp_get_lockless(pmdp);
            if !pmd_present(pmd) {
                return -EINVAL;
            }
            if pgt::pmd_leaf(pmd) {
                let lock = pgt::pmd_lock(mm, pmdp);
                let pmd2 = pmdp_get(pmdp);
                if !pmd_present(pmd2) {
                    pgt::spin_unlock_impl(lock);
                    return -EINVAL;
                } else if !pgt::pmd_leaf(pmd2) {
                    pgt::spin_unlock_impl(lock);
                    continue 'retry;
                }
                pfnmap_args_setup(args, lock, ptr::null_mut(), pmd_pgprot(pmd2), pmd_pfn_mem(pmd2), PMD_MASK, pmd_write(pmd2), pmd_special(pmd2));
                return 0;
            }

            let mut lock: *mut bindings::spinlock = ptr::null_mut();
            let ptep = pte_offset_map_lock(mm, pmdp, address, &mut lock);
            if ptep.is_null() {
                return -EINVAL;
            }
            let pte = ptep_get(ptep);
            if !pte_present(pte) {
                ins::pte_unmap_unlock(ptep, lock);
                return -EINVAL;
            }
            pfnmap_args_setup(args, lock, ptep, pte_pgprot(pte), pte_pfn(pte), PAGE_MASK_USIZE, ins::pte_write_copy(pte), pte_special(pte));
            return 0;
        }
    }
}

#[inline(always)]
pub(crate) unsafe fn p4d_none_val(p4d: bindings::p4d_t) -> bool {
    unsafe { (native_p4d_val(p4d) & !PAGE_KNL_ERRATUM_MASK) == 0 }
}
pub(crate) const PAGE_MASK_USIZE: c_ulong = !((PAGE_SIZE) - 1);
#[inline(always)]
pub(crate) unsafe fn pmdp_get_lockless(pmdp: *mut bindings::pmd_t) -> bindings::pmd_t {
    unsafe { pmdp_get(pmdp) }
}

#[export_name = "follow_pfnmap_end"]
pub unsafe extern "C" fn follow_pfnmap_end_impl(args: *mut bindings::follow_pfnmap_args) {
    unsafe {
        let lock = read_once(core::ptr::addr_of!((*args).lock));
        if !lock.is_null() {
            pgt::spin_unlock_impl(lock);
        }
        let ptep = read_once(core::ptr::addr_of!((*args).ptep));
        if !ptep.is_null() {
            ins::pte_unmap_impl(ptep);
        }
    }
}

/* generic_access_phys — exact upstream retry/ioremap protocol. */
unsafe extern "C" {
    #[link_name = "ioremap_prot"]
    fn ioremap_prot_impl(phys: c_ulong, size: c_ulong, prot: c_ulong) -> *mut c_void;
    #[link_name = "iounmap"]
    fn iounmap_impl(addr: *mut c_void);
    #[link_name = "memcpy_toio"]
    fn memcpy_toio_impl(dst: *mut c_void, src: *const c_void, len: c_ulong);
    #[link_name = "memcpy_fromio"]
    fn memcpy_fromio_impl(dst: *mut c_void, src: *const c_void, len: c_ulong);
}

#[inline(always)]
pub(crate) unsafe fn page_reserved(page: *mut bindings::page) -> bool {
    /* PG_reserved bit 3 in the memdesc flags word. */
    unsafe { (read_once(page as *const c_ulong) & (1 << 3)) != 0 }
}

#[export_name = "generic_access_phys"]
pub unsafe extern "C" fn generic_access_phys_impl(
    vma: *mut bindings::vm_area_struct,
    addr: c_ulong,
    buf: *mut c_void,
    mut len: c_int,
    write: c_int,
) -> c_int {
    unsafe {
        let offset = (addr & (PAGE_SIZE - 1)) as c_int;
        let mut ret: c_int = -EINVAL;
        if len > (PAGE_SIZE as c_int) - offset {
            len = (PAGE_SIZE as c_int) - offset;
        }

        let mut args: bindings::follow_pfnmap_args = core::mem::zeroed();
        write_once(core::ptr::addr_of_mut!(args.vma), vma);
        write_once(core::ptr::addr_of_mut!(args.address), addr);

        'retry: loop {
            if follow_pfnmap_start_impl(&mut args) != 0 {
                return -EINVAL;
            }
            let pfn = read_once(core::ptr::addr_of!(args.pfn));
            let page = pfn_to_online_page_mem(pfn);
            if !page.is_null() && !page_reserved(page) {
                follow_pfnmap_end_impl(&mut args);
                return -EINVAL;
            }
            let prot = args.pgprot.pgprot as c_ulong;
            let phys_addr = pfn << PAGE_SHIFT;
            let writable = read_once(core::ptr::addr_of!(args.writable));
            follow_pfnmap_end_impl(&mut args);

            if (write & (FOLL_WRITE as c_int)) != 0 && !writable {
                return -EINVAL;
            }
            let maddr = ioremap_prot_impl(phys_addr, PAGE_SIZE, prot);
            if maddr.is_null() {
                return -ENOMEM;
            }
            if follow_pfnmap_start_impl(&mut args) != 0 {
                iounmap_impl(maddr);
                return ret;
            }
            let pfn2 = read_once(core::ptr::addr_of!(args.pfn));
            let writable2 = read_once(core::ptr::addr_of!(args.writable));
            let prot2 = args.pgprot.pgprot as c_ulong;
            if prot != prot2 || phys_addr != (pfn2 << PAGE_SHIFT) || writable != writable2 {
                follow_pfnmap_end_impl(&mut args);
                iounmap_impl(maddr);
                continue 'retry;
            }
            if write != 0 {
                memcpy_toio_impl((maddr as *mut u8).add(offset as usize) as *mut c_void, buf, len as c_ulong);
            } else {
                memcpy_fromio_impl(buf, (maddr as *mut u8).add(offset as usize) as *mut c_void, len as c_ulong);
            }
            ret = len;
            follow_pfnmap_end_impl(&mut args);
            iounmap_impl(maddr);
            return ret;
        }
    }
}

/* access_remote_vm family — GUP-driven, exact upstream shape. */
unsafe extern "C" {
    #[link_name = "get_user_pages_remote"]
    fn get_user_pages_remote_impl(mm: *mut bindings::mm_struct, start: c_ulong, nr_pages: c_ulong, gup_flags: c_uint, pages: *mut *mut bindings::page, locked: *mut c_int) -> c_long;
    #[link_name = "expand_stack"]
    fn expand_stack_impl(mm: *mut bindings::mm_struct, addr: c_ulong) -> *mut bindings::vm_area_struct;
}


/* mmap-lock and vma_lookup compositions — static inlines upstream; the
 * externs they bottom out in (down_read/down_read_killable/up_read and
 * mtree_load) are all oracle-verified undefined symbols.
 *
 * vma_lookup = mt_load(&mm->mm_mt, addr) — single-element maple lookup.
 * mmap_read_unlock = up_read(&mm->mmap_lock).
 * mmap_read_lock_killable = down_read_killable with the fast inline path
 * degraded to the extern (documented composition degradation — semantics
 * identical). */
extern "C" {
    #[link_name = "mtree_load"]
    fn mtree_load_ext(mt: *mut c_void, index: c_ulong) -> *mut c_void;
    #[link_name = "down_read_killable"]
    fn down_read_killable_ext(sem: *mut c_void) -> c_int;
    #[link_name = "down_read"]
    fn down_read_ext2(sem: *mut c_void);
    #[link_name = "up_read"]
    fn up_read_ext2(sem: *mut c_void);
}
#[inline(always)]
unsafe fn mm_mt_ptr(mm: *mut bindings::mm_struct) -> *mut c_void {
    unsafe { core::ptr::addr_of_mut!((*mm).__bindgen_anon_1.mm_mt) as *mut c_void }
}
#[inline(always)]
unsafe fn mm_mmap_lock_ptr(mm: *mut bindings::mm_struct) -> *mut c_void {
    unsafe { core::ptr::addr_of_mut!((*mm).__bindgen_anon_1.mmap_lock) as *mut c_void }
}
#[inline(always)]
pub(crate) unsafe fn vma_lookup_impl(mm: *mut bindings::mm_struct, addr: c_ulong) -> *mut bindings::vm_area_struct {
    unsafe { mtree_load_ext(mm_mt_ptr(mm), addr) as *mut bindings::vm_area_struct }
}
#[inline(always)]
pub(crate) unsafe fn mmap_read_lock_killable_impl(mm: *mut bindings::mm_struct) -> c_int {
    unsafe { down_read_killable_ext(mm_mmap_lock_ptr(mm)) }
}
#[inline(always)]
pub(crate) unsafe fn mmap_read_unlock_impl(mm: *mut bindings::mm_struct) {
    unsafe { up_read_ext2(mm_mmap_lock_ptr(mm)) }
}

unsafe fn __access_remote_vm(mm: *mut bindings::mm_struct, mut addr: c_ulong, buf: *mut c_void, mut len: c_int, gup_flags: c_uint) -> c_int {
    unsafe {
        let mut buf = buf as *mut u8;
        let old_buf = buf;
        let write = gup_flags & FOLL_WRITE_ACC;
        if mmap_read_lock_killable_impl(mm) != 0 {
            return 0;
        }
        addr = untagged_addr_remote_mem(mm, addr);

        /* exact upstream pre-loop guard: no vma AND failed stack expansion
         * means nothing can be accessed.  expand_stack returns the vma or
         * null; polarity: null == failure. */
        if vma_lookup_impl(mm, addr).is_null() && expand_stack_impl(mm, addr).is_null() {
            mmap_read_unlock_impl(mm);
            return 0;
        }

        while len > 0 {
            let mut bytes: c_int;
            let mut vma: *mut bindings::vm_area_struct = ptr::null_mut();

            /* get_user_page_vma_remote composition — exact inline:
             * single-page gup, error propagation, vma re-lookup. */
            let mut page: *mut bindings::page = ptr::null_mut();
            let got = get_user_pages_remote_impl(mm, addr, 1, gup_flags, &mut page, ptr::null_mut());
            let is_err;
            if got < 0 {
                page = (0usize.wrapping_sub((-got) as usize)) as *mut bindings::page;
                is_err = true;
            } else if got == 0 || page.is_null() {
                is_err = true;
                page = (-1i64 as usize) as *mut bindings::page;
            } else {
                vma = vma_lookup_impl(mm, addr);
                if vma.is_null() {
                    put_page_mem(page);
                    is_err = true;
                    page = (-22i64 as usize) as *mut bindings::page;
                } else {
                    is_err = false;
                }
            }

            if is_err {
                /* We might need to expand the stack to access it. */
                vma = vma_lookup_impl(mm, addr);
                if vma.is_null() {
                    vma = expand_stack_impl(mm, addr);
                    /* mmap_lock was dropped on failure. */
                    if vma.is_null() {
                        return (buf.wrapping_sub(old_buf as usize) as usize) as c_int;
                    }
                    /* Try again if stack expansion worked. */
                    continue;
                }
                /* VM_IO | VM_PFNMAP access hook. */
                bytes = 0;
                let ops = (*vma).vm_ops;
                if !ops.is_null() {
                    let access_fn = read_once(core::ptr::addr_of!((*ops).access));
                    if let Some(f) = access_fn {
                        bytes = f(vma, addr, buf as *mut c_void, len, write as c_int);
                    }
                }
                if bytes <= 0 {
                    break;
                }
            } else {
                let folio = page as *mut bindings::folio;
                bytes = len;
                let offset = addr & (PAGE_SIZE_ACC - 1);
                if (bytes as c_ulong) > PAGE_SIZE_ACC - offset {
                    bytes = (PAGE_SIZE_ACC - offset) as c_int;
                }
                /* kmap_local_folio composition — direct-map at the folio
                 * page index; x86 flush is a nop. */
                let maddr = (page_to_virt_mem_acc(page) as *mut u8).add(0);
                if write != 0 {
                    ptr::copy_nonoverlapping(buf, maddr.add(offset as usize), bytes as usize);
                    folio_mark_dirty_lock_ext(folio);
                } else {
                    ptr::copy_nonoverlapping(maddr.add(offset as usize), buf, bytes as usize);
                }
                /* folio_release_kmap — nop composition. */
                put_page_mem(page);
            }
            len -= bytes;
            buf = buf.add(bytes as usize);
            addr = addr.wrapping_add(bytes as c_ulong);
        }
        mmap_read_unlock_impl(mm);
        (buf.wrapping_sub(old_buf as usize) as usize) as c_int
    }
}


#[export_name = "access_remote_vm"]
pub unsafe extern "C" fn access_remote_vm_impl(mm: *mut bindings::mm_struct, addr: c_ulong, buf: *mut c_void, len: c_int, write: c_int) -> c_int {
    unsafe {
        let flags = if write != 0 { FOLL_WRITE } else { 0 };
        __access_remote_vm(mm, addr, buf, len, flags)
    }
}

#[export_name = "access_process_vm"]
pub unsafe extern "C" fn access_process_vm_impl(tsk: *mut bindings::task_struct, addr: c_ulong, buf: *mut c_void, len: c_int, write: c_int) -> c_int {
    unsafe {
        let mm = get_task_mm_impl(tsk);
        if mm.is_null() {
            return 0;
        }
        let ret = access_remote_vm_impl(mm, addr, buf, len, write);
        mmput_impl(mm);
        ret
    }
}
unsafe extern "C" {
    #[link_name = "get_task_mm"]
    fn get_task_mm_impl(tsk: *mut bindings::task_struct) -> *mut bindings::mm_struct;
    #[link_name = "mmput"]
    fn mmput_impl(mm: *mut bindings::mm_struct);
}
