// SPDX-License-Identifier: GPL-2.0-only
//! mm/mmu_gather.c — exact Rust transcription.
//!
//! Config-verified compositions:
//! - CONFIG_MMU_GATHER_TABLE_FREE and CONFIG_MMU_GATHER_RCU_TABLE_FREE are on;
//!   CONFIG_PT_RECLAIM is on.  Individual table pages use their embedded
//!   rcu_head at ptdesc+8; table batches use rcu at offset 0.
//! - CONFIG_MMU_GATHER_NO_GATHER/PAGE_SIZE are off.  The local batch has
//!   eight encoded-page slots at mmu_gather+0x40; allocated batches have
//!   capacity 510 and the batch-count cap is 19.  Table-batch capacity is 509.
//! - CONFIG_SWAP is off, so free_pages_and_swap_cache is release_pages.
//! - CONFIG_HUGETLB_PAGE is off, so is_vm_hugetlb_page is false.
//! - CONFIG_MEMCG is off and NUMA is off, making lruvec_stat_sub_folio the
//!   contig_page_data/mod_node_page_state composition for NR_PAGETABLE (38).
//! - CONFIG_PREEMPT is off in this build composition, so cond_resched emits no
//!   code.  CONFIG_BUG warning machinery is absent; control-flow conditions
//!   that remain in the source are still evaluated.
//! - struct mmu_gather is 0x80 bytes: mm@0, table batch@8, start/end@0x10/18,
//!   packed bitfields@0x20, batch_count@0x24, active@0x28, embedded batch@0x30,
//!   and the eight local encoded-page words@0x40.
//! - task_size_max uses the LA57 alternatives composition (feature 528):
//!   47-bit default 0x7ffffffff000 patched to 56-bit 0xfffffffffff000.

#![allow(missing_docs)]
#![allow(improper_ctypes)]

use kernel::bindings;
use kernel::ffi::{c_int, c_long, c_uint, c_ulong, c_void};

const GFP_NOWAIT_C: u32 = 0x2800;
const UINT_MAX_C: u32 = 0xffff_ffff;
const PG_HEAD_MASK: usize = 0x40;
const PT_KERNEL_MASK: usize = 0x4;
const PAGE_TYPE_OFFSET: usize = 0x30;
const FOLIO_FLAGS1_OFFSET: usize = 0x40;
const ENCODED_DELAY_RMAP: usize = 1;
const ENCODED_NR_PAGES_NEXT: usize = 2;
const ENCODED_MASK: usize = 3;
const MAX_GATHER_BATCH_C: u32 = 510;
const MAX_GATHER_BATCH_COUNT_C: u32 = 19;
const MAX_TABLE_BATCH_C: u32 = 509;
const MAX_NR_FOLIOS_PER_FREE_C: u32 = 512;
const NR_PAGETABLE_C: c_uint = 38;
const ADDR_LIMIT_3GB_C: u32 = 0x800_0000;
const TIF_ADDR32_BIT: usize = 1 << 27;
const VM_EXEC_C: usize = 0x4;
const VM_PFNMAP_MIXEDMAP_C: usize = 0x1000_0400;

const TLB_FULLMM: u32 = 0;
const TLB_NEED_FLUSH_ALL: u32 = 1;
const TLB_FREED_TABLES: u32 = 2;
const TLB_DELAYED_RMAP: u32 = 3;
const TLB_CLEARED_PTES: u32 = 4;
const TLB_CLEARED_PMDS: u32 = 5;
const TLB_CLEARED_PUDS: u32 = 6;
const TLB_CLEARED_P4DS: u32 = 7;
const TLB_VMA_EXEC: u32 = 8;
const TLB_VMA_HUGE: u32 = 9;
const TLB_VMA_PFN: u32 = 10;
const TLB_UNSHARED_TABLES: u32 = 11;
const TLB_FULLY_UNSHARED_TABLES: u32 = 12;
const TLB_FLUSH_TEST_MASK: u32 = (1 << TLB_FREED_TABLES)
    | (1 << TLB_CLEARED_PTES)
    | (1 << TLB_CLEARED_PMDS)
    | (1 << TLB_CLEARED_PUDS)
    | (1 << TLB_CLEARED_P4DS)
    | (1 << TLB_UNSHARED_TABLES);
const TLB_GATHER_CLEAR_MASK: u32 = (1 << TLB_FULLMM)
    | (1 << TLB_NEED_FLUSH_ALL)
    | (1 << TLB_DELAYED_RMAP)
    | (1 << TLB_VMA_PFN)
    | (1 << TLB_FULLY_UNSHARED_TABLES);

#[repr(C)]
pub struct MmuGatherBatch {
    next: *mut MmuGatherBatch,
    nr: u32,
    max: u32,
}

#[repr(C)]
pub struct MmuTableBatch {
    rcu: [usize; 2],
    nr: u32,
    _pad: u32,
}

#[repr(C)]
pub struct MmuGather {
    mm: *mut bindings::mm_struct,
    batch: *mut MmuTableBatch,
    start: usize,
    end: usize,
    flags: u32,
    batch_count: u32,
    active: *mut MmuGatherBatch,
    local: MmuGatherBatch,
    pages: [usize; 8],
}

const _: () = assert!(core::mem::size_of::<MmuGather>() == 0x80);
const _: () = assert!(core::mem::size_of::<MmuGatherBatch>() == 0x10);
const _: () = assert!(core::mem::size_of::<MmuTableBatch>() == 0x18);
const _: () = assert!(core::mem::offset_of!(MmuGather, batch) == 0x08);
const _: () = assert!(core::mem::offset_of!(MmuGather, start) == 0x10);
const _: () = assert!(core::mem::offset_of!(MmuGather, end) == 0x18);
const _: () = assert!(core::mem::offset_of!(MmuGather, flags) == 0x20);
const _: () = assert!(core::mem::offset_of!(MmuGather, batch_count) == 0x24);
const _: () = assert!(core::mem::offset_of!(MmuGather, active) == 0x28);
const _: () = assert!(core::mem::offset_of!(MmuGather, local) == 0x30);
const _: () = assert!(core::mem::offset_of!(MmuGather, pages) == 0x40);
const _: () = assert!(core::mem::offset_of!(bindings::task_struct, personality) == 0x3f8);
const _: () = assert!(core::mem::offset_of!(bindings::mm_struct, __bindgen_anon_1.tlb_flush_pending) == 0x438);
const _: () = assert!(core::mem::offset_of!(bindings::vm_area_struct, vm_mm) == 0x10);
const _: () = assert!(core::mem::offset_of!(bindings::vm_area_struct, __bindgen_anon_2) == 0x20);

unsafe extern "C" {
    fn folio_remove_rmap_ptes(
        folio: *mut bindings::folio,
        page: *mut bindings::page,
        nr_pages: c_int,
        vma: *mut bindings::vm_area_struct,
    );
    fn flush_tlb_mm_range(
        mm: *mut bindings::mm_struct,
        start: c_ulong,
        end: c_ulong,
        stride_shift: c_uint,
        freed_tables: bool,
    );
}

#[inline(always)]
unsafe fn get_current() -> *mut bindings::task_struct {
    let out: *mut bindings::task_struct;
    unsafe {
        core::arch::asm!(
            "movq %gs:const_current_task(%rip), {out}",
            out = out(reg) out,
            options(nostack, att_syntax),
        );
    }
    out
}

#[inline(always)]
unsafe fn read_flags(tlb: *mut MmuGather) -> u32 {
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*tlb).flags)) }
}

#[inline(always)]
unsafe fn write_flags(tlb: *mut MmuGather, flags: u32) {
    unsafe { core::ptr::write_volatile(core::ptr::addr_of_mut!((*tlb).flags), flags) };
}

#[inline(always)]
unsafe fn flag_test(tlb: *mut MmuGather, bit: u32) -> bool {
    unsafe { (read_flags(tlb) & (1 << bit)) != 0 }
}

#[inline(always)]
unsafe fn flag_set(tlb: *mut MmuGather, bit: u32) {
    unsafe { write_flags(tlb, read_flags(tlb) | (1 << bit)) };
}

#[inline(always)]
unsafe fn flag_clear(tlb: *mut MmuGather, bit: u32) {
    unsafe { write_flags(tlb, read_flags(tlb) & !(1 << bit)) };
}

#[inline(always)]
unsafe fn flag_assign(tlb: *mut MmuGather, bit: u32, value: bool) {
    if value {
        unsafe { flag_set(tlb, bit) };
    } else {
        unsafe { flag_clear(tlb, bit) };
    }
}

#[inline(always)]
unsafe fn flag_clear_mask(tlb: *mut MmuGather, mask: u32) {
    unsafe { write_flags(tlb, read_flags(tlb) & !mask) };
}

#[inline(always)]
unsafe fn encoded_array(batch: *mut MmuGatherBatch) -> *mut usize {
    (batch as *mut u8).wrapping_add(0x10).cast::<usize>()
}

#[inline(always)]
unsafe fn table_array(batch: *mut MmuTableBatch) -> *mut *mut c_void {
    (batch as *mut u8).wrapping_add(0x18).cast::<*mut c_void>()
}

#[inline(always)]
unsafe fn encoded_ptr(encoded: usize) -> *mut bindings::page {
    (encoded & !ENCODED_MASK) as *mut bindings::page
}

/// page_folio()/compound_head composition: compound_info bit zero either
/// encodes head|1 for a tail page or is zero for a non-tail page.
#[inline(always)]
unsafe fn page_folio(page: *mut bindings::page) -> *mut bindings::folio {
    let info = unsafe { core::ptr::read_volatile((page as *const usize).add(1)) };
    let head = if (info & 1) != 0 { info.wrapping_sub(1) } else { page as usize };
    head as *mut bindings::folio
}

#[inline(always)]
unsafe fn want_init_on_free() -> bool {
    unsafe {
        core::ptr::read_volatile(core::ptr::addr_of!(bindings::init_on_free.key.enabled.counter)) > 0
    }
}

/// folio_nr_pages() for the contig/NUMA-off page-state composition.
#[inline(always)]
unsafe fn folio_nr_pages(folio: *mut c_void) -> usize {
    let flags = unsafe { core::ptr::read_volatile(folio.cast::<usize>()) };
    if (flags & PG_HEAD_MASK) != 0 {
        let order = unsafe { core::ptr::read_volatile((folio as *const u8).add(FOLIO_FLAGS1_OFFSET)) };
        1usize.wrapping_shl(order as u32)
    } else {
        1
    }
}

/// lruvec_stat_sub_folio(folio, NR_PAGETABLE) with MEMCG and NUMA off.
#[inline(never)]
unsafe fn lruvec_stat_sub_folio(folio: *mut c_void) {
    let nr_pages = unsafe { folio_nr_pages(folio) };
    let delta = (nr_pages as i64).wrapping_neg() as c_long;
    unsafe {
        bindings::mod_node_page_state(
            core::ptr::addr_of_mut!(bindings::contig_page_data),
            NR_PAGETABLE_C,
            delta,
        )
    };
}

/// compound_order() for a page-table head page.
#[inline(always)]
unsafe fn compound_order(page: *mut bindings::page) -> c_uint {
    let flags = unsafe { core::ptr::read_volatile(page.cast::<usize>()) };
    if (flags & PG_HEAD_MASK) == 0 {
        0
    } else {
        unsafe { core::ptr::read_volatile((page as *const u8).add(FOLIO_FLAGS1_OFFSET)) as c_uint }
    }
}

#[inline(never)]
#[inline(never)]
#[no_mangle]
unsafe fn __pagetable_free(pt: *mut c_void) {
    let order = unsafe { compound_order(pt.cast::<bindings::page>()) };
    unsafe { bindings::__free_pages(pt.cast::<bindings::page>(), order) };
}

#[inline(always)]
unsafe fn clear_pt_kernel_bit(pt: *mut c_void) {
    unsafe {
        core::arch::asm!(
            "lock andb $0xfb, ({0})",
            in(reg) pt,
            options(nostack, att_syntax),
        );
    }
}

#[inline(never)]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn pagetable_free(pt: *mut c_void) {
    let flags = unsafe { core::ptr::read_volatile(pt.cast::<usize>()) };
    if (flags & PT_KERNEL_MASK) != 0 {
        unsafe { clear_pt_kernel_bit(pt) };
    }
    unsafe { __pagetable_free(pt) };
}

/// pagetable_dtor(): ptlock_free is empty in this split-ptlock composition;
/// VM validation is compiled out.  page_type is at ptdesc+0x30.
#[inline(always)]
unsafe fn pagetable_dtor(pt: *mut c_void) {
    let page_type = (pt as *mut u8).wrapping_add(PAGE_TYPE_OFFSET).cast::<u32>();
    if unsafe { core::ptr::read_volatile(page_type) } != UINT_MAX_C {
        unsafe { core::ptr::write_volatile(page_type, UINT_MAX_C) };
    }
    unsafe { lruvec_stat_sub_folio(pt) };
}

/// Generic __tlb_remove_table().
#[inline(always)]
unsafe fn __tlb_remove_table(table: *mut c_void) {
    unsafe { pagetable_dtor(table) };
    unsafe { pagetable_free(table) };
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn __tlb_remove_table_one_rcu(head: *mut bindings::callback_head) {
    let pt = (head as usize).wrapping_sub(8) as *mut c_void;
    unsafe { __tlb_remove_table(pt) };
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn tlb_remove_table_rcu(head: *mut bindings::callback_head) {
    let batch = head.cast::<MmuTableBatch>();
    let nr = unsafe { (*batch).nr };
    let tables = unsafe { table_array(batch) };
    let mut i = 0u32;
    while i < nr {
        let table = unsafe { core::ptr::read_volatile(tables.add(i as usize)) };
        unsafe { __tlb_remove_table(table) };
        i = i.wrapping_add(1);
    }
    unsafe { bindings::free_pages(batch as c_ulong, 0) };
}

#[inline(never)]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn tlb_flush_rmap_batch(
    batch: *mut MmuGatherBatch,
    vma: *mut bindings::vm_area_struct,
) {
    let pages = unsafe { encoded_array(batch) };
    let mut i = 0u32;
    while i < unsafe { (*batch).nr } {
        let enc = unsafe { core::ptr::read_volatile(pages.add(i as usize)) };
        if (enc & ENCODED_DELAY_RMAP) != 0 {
            let page = unsafe { encoded_ptr(enc) };
            let mut nr_pages = 1u32;
            if (enc & ENCODED_NR_PAGES_NEXT) != 0 {
                i = i.wrapping_add(1);
                nr_pages = (unsafe { core::ptr::read_volatile(pages.add(i as usize)) } >> 2) as u32;
            }
            unsafe {
                folio_remove_rmap_ptes(page_folio(page), page, nr_pages as c_int, vma)
            };
        }
        i = i.wrapping_add(1);
    }
}

/// tlb_flush_rmaps().
///
/// # Safety
///
/// `tlb` and `vma` must satisfy the upstream gather/rmap lifetime contract.
#[no_mangle]
pub unsafe extern "C" fn tlb_flush_rmaps(
    tlb: *mut MmuGather,
    vma: *mut bindings::vm_area_struct,
) {
    if unsafe { !flag_test(tlb, TLB_DELAYED_RMAP) } {
        return;
    }
    let local = unsafe { core::ptr::addr_of_mut!((*tlb).local) };
    unsafe { tlb_flush_rmap_batch(local, vma) };
    if unsafe { (*tlb).active } != local {
        unsafe { tlb_flush_rmap_batch((*tlb).active, vma) };
    }
    unsafe { flag_clear(tlb, TLB_DELAYED_RMAP) };
}

/// task_size_max() with the exact LA57 alternatives record.  The old and
/// replacement instructions are both ten-byte movabs forms.
#[inline(always)]
unsafe fn task_size_max() -> usize {
    let ret: usize;
    unsafe {
        core::arch::asm!(
            "# ALT: oldinstr\n\t",
            "771:\n\t",
            "movabs $0x7ffffffff000, %rax",
            "772:\n",
            "# ALT: padding\n\t",
            ".skip -(((775f-774f)-(772b-771b)) > 0) * (((775f-774f)-(772b-771b))),0x90\n",
            "773:\n\t",
            ".pushsection .altinstructions, \"aM\", @progbits, 14\n\t",
            ".long 771b - .\n\t",
            ".long 774f - .\n\t",
            ".4byte 528\n\t",
            ".byte 773b-771b\n\t",
            ".byte 775f-774f\n\t",
            ".popsection\n\t",
            ".pushsection .altinstr_replacement, \"ax\"\n",
            "912:\n\t",
            ".pushsection .discard.annotate_data, \"M\", @progbits, 8\n\t",
            ".long 912b - ., 1\n\t",
            ".popsection\n",
            "# ALT: replacement\n",
            "774:\n\t",
            "movabs $0xfffffffffff000, %rax",
            "775:\n\t",
            ".popsection",
            out("rax") ret,
            options(nostack, att_syntax),
        );
    }
    ret
}

#[inline(always)]
unsafe fn task_size() -> usize {
    let current = unsafe { get_current() };
    let thread_flags = unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*current).thread_info.flags)) };
    if (thread_flags & TIF_ADDR32_BIT) != 0 {
        if (unsafe { (*current).personality } & ADDR_LIMIT_3GB_C) != 0 {
            0xc000_0000
        } else {
            0xffff_e000
        }
    } else {
        unsafe { task_size_max() }
    }
}

/// __tlb_reset_range().  fullmm sets both range ends to TLB_FLUSH_ALL;
/// otherwise start is TASK_SIZE and end zero.  The reset mask is exactly the
/// 0x8f4 bit collection (freed_tables, cleared levels, unshared_tables).
#[inline(never)]
#[inline(never)]
#[no_mangle]
unsafe fn __tlb_reset_range(tlb: *mut MmuGather) {
    if unsafe { flag_test(tlb, TLB_FULLMM) } {
        unsafe {
            (*tlb).start = usize::MAX;
            (*tlb).end = usize::MAX;
        }
    } else {
        let start = unsafe { task_size() };
        unsafe {
            (*tlb).start = start;
            (*tlb).end = 0;
        }
    }
    unsafe { flag_clear_mask(tlb, TLB_FLUSH_TEST_MASK) };
}

/// x86 tlb_flush() plus the tlbonly gate/reset composition.
#[inline(never)]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn tlb_flush_mmu_tlbonly(tlb: *mut MmuGather) {
    if (unsafe { read_flags(tlb) } & TLB_FLUSH_TEST_MASK) == 0 {
        return;
    }

    let flags = unsafe { read_flags(tlb) };
    let stride_shift = if (flags & (1 << TLB_CLEARED_PTES)) != 0 {
        12
    } else if (flags & (1 << TLB_CLEARED_PMDS)) != 0 {
        21
    } else if (flags & (1 << TLB_CLEARED_PUDS)) != 0 {
        30
    } else if (flags & (1 << TLB_CLEARED_P4DS)) != 0 {
        39
    } else {
        12
    };

    let full = unsafe { flag_test(tlb, TLB_FULLMM) || flag_test(tlb, TLB_NEED_FLUSH_ALL) };
    let (start, end) = if full {
        (0usize, usize::MAX)
    } else {
        unsafe { ((*tlb).start, (*tlb).end) }
    };
    let freed_tables = unsafe { flag_test(tlb, TLB_FREED_TABLES) };
    unsafe { flush_tlb_mm_range((*tlb).mm, start as c_ulong, end as c_ulong, stride_shift, freed_tables) };
    unsafe { __tlb_reset_range(tlb) };
}

/// tlb_next_batch() from the source, retained as a helper for exact structure.
#[inline(always)]
unsafe fn tlb_next_batch(tlb: *mut MmuGather) -> bool {
    let local = unsafe { core::ptr::addr_of_mut!((*tlb).local) };
    if unsafe { flag_test(tlb, TLB_DELAYED_RMAP) } && unsafe { (*tlb).active } != local {
        return false;
    }

    let old_active = unsafe { (*tlb).active };
    let next = unsafe { (*old_active).next };
    if !next.is_null() {
        unsafe { (*tlb).active = next };
        return true;
    }

    if unsafe { (*tlb).batch_count } == MAX_GATHER_BATCH_COUNT_C {
        return false;
    }

    let addr = unsafe { bindings::get_free_pages_noprof(GFP_NOWAIT_C, 0) };
    if addr == 0 {
        return false;
    }
    let batch = addr as *mut MmuGatherBatch;
    unsafe {
        (*tlb).batch_count = (*tlb).batch_count.wrapping_add(1);
        (*batch).next = core::ptr::null_mut();
        (*batch).nr = 0;
        (*batch).max = MAX_GATHER_BATCH_C;
        (*old_active).next = batch;
        (*tlb).active = batch;
    }
    true
}

/// __tlb_remove_folio_pages_size().  CONFIG_MMU_GATHER_PAGE_SIZE is off, so
/// the page_size validation composition is absent and the parameter is unused.
#[inline(never)]
unsafe fn __tlb_remove_folio_pages_size_impl(
    tlb: *mut MmuGather,
    page: *mut bindings::page,
    nr_pages: u32,
    delay_rmap_flags: usize,
    _page_size: c_int,
) -> bool {
    let mut flags = delay_rmap_flags & ENCODED_DELAY_RMAP;
    let batch = unsafe { (*tlb).active };
    let entries = unsafe { encoded_array(batch) };
    let mut nr = unsafe { (*batch).nr };

    if nr_pages == 1 {
        unsafe { core::ptr::write_volatile(entries.add(nr as usize), (page as usize) | flags) };
        nr = nr.wrapping_add(1);
    } else {
        flags |= ENCODED_NR_PAGES_NEXT;
        unsafe { core::ptr::write_volatile(entries.add(nr as usize), (page as usize) | flags) };
        nr = nr.wrapping_add(1);
        unsafe { core::ptr::write_volatile(entries.add(nr as usize), (nr_pages as usize) << 2) };
        nr = nr.wrapping_add(1);
    }
    unsafe { (*batch).nr = nr };

    if nr >= unsafe { (*batch).max }.wrapping_sub(1) {
        if !unsafe { tlb_next_batch(tlb) } {
            return true;
        }
    }
    false
}

/// __tlb_remove_folio_pages().
///
/// # Safety
///
/// `page` must describe the upstream-encoded contiguous folio range.
#[no_mangle]
pub unsafe extern "C" fn __tlb_remove_folio_pages(
    tlb: *mut MmuGather,
    page: *mut bindings::page,
    nr_pages: c_uint,
    delay_rmap: bool,
) -> bool {
    // Canonicalize the externally supplied _Bool exactly like the C callee
    // does before the encoded flags are formed; upper register bits are not
    // part of the boolean value.  Keep the byte-width canonicalization
    // explicit because the incoming machine register need not have clean
    // upper bits under the C ABI.
    let mut delay_bits = delay_rmap as usize;
    unsafe {
        core::arch::asm!(
            "movzbl %cl, %ecx",
            inout("ecx") delay_bits,
            options(nostack, nomem, att_syntax),
        );
    }
    unsafe { __tlb_remove_folio_pages_size_impl(tlb, page, nr_pages, delay_bits, 0x1000) }
}

/// __tlb_remove_page_size().
///
/// # Safety
///
/// Implements the upstream exported batching contract.
#[no_mangle]
pub unsafe extern "C" fn __tlb_remove_page_size(
    tlb: *mut MmuGather,
    page: *mut bindings::page,
    page_size: c_int,
) -> bool {
    unsafe { __tlb_remove_folio_pages_size_impl(tlb, page, 1, 0, page_size) }
}

/// __tlb_batch_free_encoded_pages(); free_pages_and_swap_cache lowers to
/// release_pages because CONFIG_SWAP is off.  cond_resched is empty.
#[inline(always)]
unsafe fn tlb_batch_free_encoded_pages(batch: *mut MmuGatherBatch) {
    let mut pages = unsafe { encoded_array(batch) };
    while unsafe { (*batch).nr } != 0 {
        let batch_nr = unsafe { (*batch).nr };
        let nr: u32;
        if !unsafe { want_init_on_free() } {
            let mut n = core::cmp::min(MAX_NR_FOLIOS_PER_FREE_C, batch_nr);
            let last = unsafe { core::ptr::read_volatile(pages.add(n.wrapping_sub(1) as usize)) };
            if (last & ENCODED_NR_PAGES_NEXT) != 0 {
                n = n.wrapping_add(1);
            }
            nr = n;
        } else {
            let mut n = 0u32;
            let mut nr_pages = 0u32;
            while n < batch_nr && nr_pages < MAX_NR_FOLIOS_PER_FREE_C {
                let enc = unsafe { core::ptr::read_volatile(pages.add(n as usize)) };
                if (enc & ENCODED_NR_PAGES_NEXT) != 0 {
                    n = n.wrapping_add(1);
                    let count = unsafe { core::ptr::read_volatile(pages.add(n as usize)) } >> 2;
                    nr_pages = nr_pages.wrapping_add(count as u32);
                } else {
                    nr_pages = nr_pages.wrapping_add(1);
                }
                n = n.wrapping_add(1);
            }
            nr = n;
        }

        let arg = bindings::release_pages_arg {
            encoded_pages: pages.cast::<*mut bindings::encoded_page>(),
        };
        unsafe { bindings::release_pages(arg, nr as c_int) };
        pages = pages.wrapping_add(nr as usize);
        unsafe { (*batch).nr = (*batch).nr.wrapping_sub(nr) };
    }
}

#[inline(always)]
unsafe fn tlb_batch_pages_flush(tlb: *mut MmuGather) {
    let mut batch = unsafe { core::ptr::addr_of_mut!((*tlb).local) };
    while !batch.is_null() && unsafe { (*batch).nr } != 0 {
        unsafe { tlb_batch_free_encoded_pages(batch) };
        batch = unsafe { (*batch).next };
    }
    unsafe { (*tlb).active = core::ptr::addr_of_mut!((*tlb).local) };
}

#[inline(always)]
unsafe fn tlb_table_flush(tlb: *mut MmuGather) {
    let batch_slot = unsafe { core::ptr::addr_of_mut!((*tlb).batch) };
    let batch = unsafe { *batch_slot };
    if !batch.is_null() {
        unsafe { tlb_flush_mmu_tlbonly(tlb) };
        unsafe {
            bindings::call_rcu(
                batch.cast::<bindings::callback_head>(),
                Some(tlb_remove_table_rcu),
            )
        };
        unsafe { *batch_slot = core::ptr::null_mut() };
    }
}

/// tlb_flush_mmu().
///
/// # Safety
///
/// `tlb` must be a live gather initialized by the upstream API.
#[no_mangle]
pub unsafe extern "C" fn tlb_flush_mmu(tlb: *mut MmuGather) {
    unsafe { tlb_flush_mmu_tlbonly(tlb) };
    unsafe { tlb_table_flush(tlb) };
    unsafe { tlb_batch_pages_flush(tlb) };
}

/// tlb_remove_table().
///
/// # Safety
///
/// `table` must be a page-table descriptor being removed under the upstream
/// gather synchronization contract.
#[no_mangle]
pub unsafe extern "C" fn tlb_remove_table(tlb: *mut MmuGather, table: *mut c_void) {
    let batch_slot = unsafe { core::ptr::addr_of_mut!((*tlb).batch) };
    let mut batch = unsafe { *batch_slot };
    if batch.is_null() {
        let addr = unsafe { bindings::get_free_pages_noprof(GFP_NOWAIT_C, 0) };
        batch = addr as *mut MmuTableBatch;
        unsafe { *batch_slot = batch };
        if batch.is_null() {
            unsafe { tlb_flush_mmu_tlbonly(tlb) };
            let rcu = (table as *mut u8).wrapping_add(8).cast::<bindings::callback_head>();
            unsafe { bindings::call_rcu(rcu, Some(__tlb_remove_table_one_rcu)) };
            return;
        }
        unsafe { (*batch).nr = 0 };
    }

    let nr = unsafe { (*batch).nr };
    unsafe {
        core::ptr::write_volatile(table_array(batch).add(nr as usize), table);
        (*batch).nr = nr.wrapping_add(1);
    }
    if unsafe { (*batch).nr } == MAX_TABLE_BATCH_C {
        unsafe { tlb_table_flush(tlb) };
    }
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn tlb_remove_table_smp_sync(_arg: *mut c_void) {}

/// tlb_remove_table_sync_one().
///
/// # Safety
///
/// Exported upstream synchronization primitive.
#[no_mangle]
pub unsafe extern "C" fn tlb_remove_table_sync_one() {
    unsafe { bindings::smp_call_function(Some(tlb_remove_table_smp_sync), core::ptr::null_mut(), 1) };
}

/// tlb_remove_table_sync_rcu().
///
/// # Safety
///
/// Exported upstream synchronization primitive.
#[no_mangle]
pub unsafe extern "C" fn tlb_remove_table_sync_rcu() {
    unsafe { bindings::synchronize_rcu() };
}

#[inline(always)]
unsafe fn inc_tlb_flush_pending(mm: *mut bindings::mm_struct) {
    unsafe {
        core::arch::asm!(
            "lock incl 0x438({0})",
            in(reg) mm,
            options(nostack, att_syntax),
        );
    }
}

#[inline(always)]
unsafe fn dec_tlb_flush_pending(mm: *mut bindings::mm_struct) {
    unsafe {
        core::arch::asm!(
            "lock decl 0x438({0})",
            in(reg) mm,
            options(nostack, att_syntax),
        );
    }
}

#[inline(always)]
unsafe fn mm_tlb_flush_nested(mm: *mut bindings::mm_struct) -> bool {
    unsafe {
        core::ptr::read_volatile(core::ptr::addr_of!((*mm).__bindgen_anon_1.tlb_flush_pending.counter)) > 1
    }
}

/// Shared gather initializer, including the bitfield clear/set composition.
#[inline(always)]
unsafe fn __tlb_gather_mmu(tlb: *mut MmuGather, mm: *mut bindings::mm_struct, fullmm: bool) {
    unsafe {
        (*tlb).mm = mm;
        flag_clear_mask(tlb, TLB_GATHER_CLEAR_MASK);
        if fullmm {
            flag_set(tlb, TLB_FULLMM);
        }
        (*tlb).local.next = core::ptr::null_mut();
        (*tlb).local.nr = 0;
        (*tlb).local.max = 8;
        (*tlb).active = core::ptr::addr_of_mut!((*tlb).local);
        (*tlb).batch_count = 0;
        (*tlb).batch = core::ptr::null_mut();
        __tlb_reset_range(tlb);
        inc_tlb_flush_pending(mm);
    }
}

/// tlb_gather_mmu().
///
/// # Safety
///
/// `tlb` must point at writable storage of at least sizeof(struct mmu_gather).
#[no_mangle]
pub unsafe extern "C" fn tlb_gather_mmu(tlb: *mut MmuGather, mm: *mut bindings::mm_struct) {
    unsafe { __tlb_gather_mmu(tlb, mm, false) };
}

/// tlb_gather_mmu_fullmm().
///
/// # Safety
///
/// `tlb` must point at writable storage of at least sizeof(struct mmu_gather).
#[no_mangle]
pub unsafe extern "C" fn tlb_gather_mmu_fullmm(
    tlb: *mut MmuGather,
    mm: *mut bindings::mm_struct,
) {
    unsafe { __tlb_gather_mmu(tlb, mm, true) };
}

/// tlb_gather_mmu_vma().  CONFIG_HUGETLB_PAGE is off, hence vma_huge is
/// always false and the huge-page page-size branch is absent.
///
/// # Safety
///
/// `vma` must be live for the duration of the gather initialization.
#[no_mangle]
pub unsafe extern "C" fn tlb_gather_mmu_vma(
    tlb: *mut MmuGather,
    vma: *mut bindings::vm_area_struct,
) {
    let mm = unsafe { (*vma).vm_mm };
    unsafe { tlb_gather_mmu(tlb, mm) };

    let vm_flags = unsafe { (*vma).__bindgen_anon_2.vm_flags as usize };
    unsafe {
        flag_assign(tlb, TLB_VMA_HUGE, false);
        flag_assign(tlb, TLB_VMA_EXEC, (vm_flags & VM_EXEC_C) != 0);
        if (vm_flags & VM_PFNMAP_MIXEDMAP_C) != 0 {
            flag_set(tlb, TLB_VMA_PFN);
        }
    }
}

/// tlb_finish_mmu().
///
/// # Safety
///
/// `tlb` must be a live gather initialized by the upstream API.
#[no_mangle]
pub unsafe extern "C" fn tlb_finish_mmu(tlb: *mut MmuGather) {
    let mm = unsafe { (*tlb).mm };
    if unsafe { mm_tlb_flush_nested(mm) } {
        unsafe {
            flag_set(tlb, TLB_FULLMM);
            __tlb_reset_range(tlb);
            flag_set(tlb, TLB_FREED_TABLES);
        }
    }

    unsafe { tlb_flush_mmu(tlb) };

    let mut batch = unsafe { (*tlb).local.next };
    while !batch.is_null() {
        let next = unsafe { (*batch).next };
        unsafe { bindings::free_pages(batch as c_ulong, 0) };
        batch = next;
    }
    unsafe { (*tlb).local.next = core::ptr::null_mut() };

    unsafe { dec_tlb_flush_pending((*tlb).mm) };
}
