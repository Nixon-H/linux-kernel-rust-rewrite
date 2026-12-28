// SPDX-License-Identifier: GPL-2.0
//! mm/page_vma_mapped.c — exact Rust transcription.
//!
//! Config-verified compositions for this build (x86-64, PGTABLE_LEVELS=5
//! with runtime folding):
//! - CONFIG_HUGETLB_PAGE unset: is_vm_hugetlb_page() is compile-time false,
//!   so the entire hugetlb branch of page_vma_mapped_walk() evaporates and
//!   page_vma_mapped_walk_done() reduces to pte test + pte_unmap plus the
//!   ptl spin_unlock.
//! - CONFIG_TRANSPARENT_HUGEPAGE unset: the whole IS_ENABLED(THP) pmd branch
//!   compiles out; thp_vma_suitable_order is constant false so
//!   sync_with_folio_pmd_zap evaporates with it.
//! - CONFIG_MIGRATION unset: softleaf_is_migration() is compile-time false,
//!   so the PVMW_MIGRATION arm of check_pte() always returns false.
//! - CONFIG_DEVICE_PRIVATE unset: softleaf_is_device_private() and
//!   softleaf_is_device_exclusive() are compile-time false, so the
//!   non-present/non-migration arms of map_pte()/check_pte() always return
//!   false (object-verified in the pristine disassembly).
//! - CONFIG_MEMORY_FAILURE unset: page_mapped_in_vma() is not emitted.
//! - CONFIG_HIGHPTE absent on x86-64: pte_unmap() is exactly
//!   rcu_read_unlock().
//! - CONFIG_PREEMPT unset with PREEMPT_COUNT on: spin_lock/unlock are bare
//!   _raw_spin_lock/_raw_spin_unlock extern calls; rcu_read_unlock is the
//!   preempt-count dec plus conditional preempt_schedule_thunk composition.
//! - pmd_same() is a plain equality in this config (object-verified).
//! - Runtime folding: pgdir_shift/ptrs_per_p4d are variable loads,
//!   PGDIR_SIZE = 1 << pgdir_shift, while P4D/PUD/PMD sizes and the
//!   9-bit index widths are compile-time constants (object-verified).
//! - struct page_vma_mapped_walk is opaque in bindings (bool bitfield);
//!   mirror-declared here with object-verified offsets: pfn@0, nr_pages@8,
//!   pgoff@0x10, vma@0x18, address@0x20, pmd@0x28, pte@0x30, ptl@0x38,
//!   flags@0x40 (u32), pgoff_is_anon@0x44 (byte, bit 0).

#![allow(missing_docs)]
#![allow(improper_ctypes)]

use kernel::bindings;
use kernel::ffi::{c_ulong};

const PAGE_SIZE_C: c_ulong = 0x1000;
const PMD_SIZE_C: c_ulong = 0x20_0000;
const P4D_SIZE_C: c_ulong = 1 << 39;
const PUD_SIZE_C: c_ulong = 1 << 30;
const PMD_ORDER_MASK: c_ulong = PMD_SIZE_C - PAGE_SIZE_C; // PMD_SIZE - PAGE_SIZE = 0x1ff000

const PVMW_SYNC_C: u32 = 1 << 0;
const PVMW_MIGRATION_C: u32 = 1 << 1;
const PVMW_PGTABLE_CROSSED_C: u32 = 1 << 16;

const PAGE_PRESENT: c_ulong = 0x1;
const PAGE_PSE: c_ulong = 0x80;
const PAGE_PROTNONE: c_ulong = 0x100;
const PAGE_KNL_ERRATUM_MASK: c_ulong = 0x60; // _PAGE_DIRTY | _PAGE_ACCESSED

/// __PHYSICAL_MASK — constant because SME/SEV memory encryption is compiled
/// out in this build (banked from mm/pgtable-generic_rust.rs).
const PHYS_MASK: c_ulong = (1usize << 52).wrapping_sub(1);
/// PTE_PFN_MASK — PAGE_MASK & __PHYSICAL_MASK = 0xffffffffff000.
const PTE_PFN_MASK_C: c_ulong = (!0xfffusize) & PHYS_MASK;
/// PHYSICAL_PUD_PAGE_MASK — PUD_MASK & __PHYSICAL_MASK (1GiB alignment).
const PHYSICAL_PUD_PAGE_MASK_C: c_ulong = (!(PUD_SIZE_C - 1)) & PHYS_MASK;

/// struct page_vma_mapped_walk — mirror declaration, object-verified
/// offsets. The bindings type is opaque because of the bool bitfield.
#[repr(C)]
pub struct page_vma_mapped_walk {
    pub pfn: c_ulong,                       // @0x00
    pub nr_pages: c_ulong,                  // @0x08
    pub pgoff: c_ulong,                     // @0x10
    pub vma: *mut bindings::vm_area_struct, // @0x18
    pub address: c_ulong,                   // @0x20
    pub pmd: *mut bindings::pmd_t,          // @0x28
    pub pte: *mut bindings::pte_t,          // @0x30
    pub ptl: *mut bindings::spinlock_t,     // @0x38
    pub flags: u32,                         // @0x40
    pub pgoff_is_anon: u8,                  // @0x44 — bool bitfield bit 0
    pub _pad: [u8; 3],                      // tail padding to 0x48
}

unsafe extern "C" {
    fn pte_offset_map_lock(
        mm: *mut bindings::mm_struct,
        pmd: *mut bindings::pmd_t,
        addr: c_ulong,
        ptl: *mut *mut bindings::spinlock_t,
    ) -> *mut bindings::pte_t;
    fn pte_offset_map_rw_nolock(
        mm: *mut bindings::mm_struct,
        pmd: *mut bindings::pmd_t,
        addr: c_ulong,
        pmdvalp: *mut bindings::pmd_t,
        ptlp: *mut *mut bindings::spinlock_t,
    ) -> *mut bindings::pte_t;
    fn _raw_spin_lock(lock: *mut bindings::raw_spinlock_t);
    fn _raw_spin_unlock(lock: *mut bindings::raw_spinlock_t);
}

/// cpu_feature_enabled(X86_FEATURE_LA57) — exact x86 alternative
/// composition, banked verbatim from mm/pgtable-generic_rust.rs where it
/// was object-verified.
#[inline(always)]
unsafe fn pgtable_l5_enabled() -> bool {
    let out: c_ulong;
    unsafe {
    core::arch::asm!(
        // Main text: oldinstr.
        "771:",
        "jmp 6f",
        "772:",
        "# ALT: padding",
        ".skip -(((775f-774f)-(772b-771b)) > 0) * (((775f-774f)-(772b-771b))),0x90",
        "773:",
        // Entry 1: X86_FEATURE_ALWAYS (117), replacement `jmp t_no`.
        ".pushsection .altinstructions, \"aM\", @progbits, 14",
        ".long 771b - .",
        ".long 774f - .",
        ".4byte 117",
        ".byte 773b-771b",
        ".byte 775f-774f",
        ".popsection",
        ".pushsection .altinstr_replacement, \"ax\"",
        "912:",
        ".pushsection .discard.annotate_data, \"M\", @progbits, 8",
        ".long 912b - ., 1",
        ".popsection",
        "# ALT: replacement",
        "774:",
        "jmp 81f",
        "775:",
        ".popsection",
        // Entry 2: X86_FEATURE_LA57 (528), empty replacement.
        ".pushsection .altinstructions, \"aM\", @progbits, 14",
        ".long 771b - .",
        ".long 774f - .",
        ".4byte 528",
        ".byte 773b-771b",
        ".byte 775f-774f",
        ".popsection",
        ".pushsection .altinstr_replacement, \"ax\"",
        "912:",
        ".pushsection .discard.annotate_data, \"M\", @progbits, 8",
        ".long 912b - ., 1",
        ".popsection",
        "# ALT: replacement",
        "774:",
        "775:",
        ".popsection",
        // Aux probe.
        ".pushsection .altinstr_aux,\"ax\"",
        "6:",
        "912:",
        ".pushsection .discard.annotate_data, \"M\", @progbits, 8",
        ".long 912b - ., 1",
        ".popsection",
        "testb $1, boot_cpu_data+0x72(%rip)",
        "jnz 80f",
        "jmp 81f",
        ".popsection",
        // Main text results: yes at the fallthrough position.
        "80:",
        "mov $1, %eax",
        "jmp 82f",
        "81:",
        "xor %eax, %eax",
        "82:",
        out("rax") out,
        options(nostack, att_syntax),
    );
    }
    out != 0
}

// oracle emits __rcu_read_unlock as a LOCAL out-of-line function shared per-TU.
// global_asm emission without .globl — local binding, exact instruction sequence,
// no cross-object collision (composition doctrine 21).
core::arch::global_asm!(
    ".pushsection .text,\"ax\",@progbits",
    ".type __rcu_read_unlock,@function",
    "__rcu_read_unlock:",
    "dec qword ptr gs:[rip + __preempt_count]",
    "jne 2f",
    "call preempt_schedule_thunk",
    "2:",
    "ret",
    ".size __rcu_read_unlock, .-__rcu_read_unlock",
    ".popsection",
);

extern "C" {
    fn __rcu_read_unlock();
    fn preempt_schedule_thunk();
}

#[inline(always)]
unsafe fn rcu_read_unlock() {
    unsafe { __rcu_read_unlock() }
}


/// pte_unmap() — exactly rcu_read_unlock() with no HIGHPTE.
#[inline(always)]
unsafe fn pte_unmap(_pte: *mut bindings::pte_t) {
    unsafe { rcu_read_unlock() };
}

/// spin_lock() — bare _raw_spin_lock in this config (object-verified).
#[inline(always)]
unsafe fn spin_lock(lock: *mut bindings::spinlock_t) {
    unsafe { bindings_or_raw_lock(lock) };
}

#[inline(always)]
unsafe fn bindings_or_raw_lock(lock: *mut bindings::spinlock_t) {
    unsafe { _raw_spin_lock(lock.cast::<bindings::raw_spinlock_t>()) };
}

/// spin_unlock() — bare _raw_spin_unlock in this config (object-verified).
#[inline(always)]
unsafe fn spin_unlock(lock: *mut bindings::spinlock_t) {
    unsafe { _raw_spin_unlock(lock.cast::<bindings::raw_spinlock_t>()) };
}

/// ptep_get() — x86-64 single load.
#[inline(always)]
unsafe fn ptep_get(ptep: *mut bindings::pte_t) -> c_ulong {
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*ptep).pte)) }
}

/// ptep_get_lockless() — x86-64 single volatile load (same composition as
/// ptep_get in this config).
#[inline(always)]
unsafe fn ptep_get_lockless(ptep: *mut bindings::pte_t) -> c_ulong {
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*ptep).pte)) }
}

/// pmdp_get_lockless() — x86-64 single volatile c_ulong load.
#[inline(always)]
unsafe fn pmdp_get_lockless(pmdp: *mut bindings::pmd_t) -> c_ulong {
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*pmdp).pmd)) }
}

/// pmd_same() — plain equality in this config (object-verified).
#[inline(always)]
fn pmd_same(a: c_ulong, b: c_ulong) -> bool {
    a == b
}

/// pte_none() — no bits outside the KNL erratum mask (DIRTY|ACCESSED=0x60).
#[inline(always)]
fn pte_none(pteval: c_ulong) -> bool {
    pteval & !PAGE_KNL_ERRATUM_MASK == 0
}

/// pte_present() — PRESENT|PROTNONE in the low flags; the pfn mask cannot
/// affect bits below bit 12 so the raw test is exact.
#[inline(always)]
fn pte_present(pteval: c_ulong) -> bool {
    pteval & (PAGE_PRESENT | PAGE_PROTNONE) != 0
}

/// pte_pfn() — (pteval & PTE_PFN_MASK) >> PAGE_SHIFT.
#[inline(always)]
fn pte_pfn(pteval: c_ulong) -> c_ulong {
    (pteval & PTE_PFN_MASK_C) >> 12
}

/// pmd_present() — PRESENT|PROTNONE|PSE in the flags; identical on the raw
/// value because all three bits live below the physical-address mask.
#[inline(always)]
fn pmd_present(pmdval: c_ulong) -> bool {
    pmdval & (PAGE_PRESENT | PAGE_PROTNONE | PAGE_PSE) != 0
}

/// pud_pfn_mask() — large-page-dependent physical mask composition.
#[inline(always)]
fn pud_pfn_mask(pudval: c_ulong) -> c_ulong {
    if pudval & PAGE_PSE != 0 {
        PHYSICAL_PUD_PAGE_MASK_C
    } else {
        PTE_PFN_MASK_C
    }
}

/// __va() — page_offset_base addition.
#[inline(always)]
unsafe fn __va(phys: c_ulong) -> c_ulong {
    let base = unsafe { core::ptr::read_volatile(core::ptr::addr_of!(bindings::page_offset_base)) };
    base.wrapping_add(phys)
}

/// pgd_index() — variable pgdir_shift, constant 9-bit width
/// (object-verified: mov pgdir_shift/%cl variable shift, and $0x1ff).
#[inline(always)]
unsafe fn pgd_index(addr: c_ulong) -> c_ulong {
    let shift = unsafe { core::ptr::read_volatile(core::ptr::addr_of!(bindings::pgdir_shift)) };
    (addr >> (shift & 63)) & 0x1ff
}

/// pgd_offset() — mm->pgd + pgd_index(address).
#[inline(always)]
unsafe fn pgd_offset(mm: *mut bindings::mm_struct, addr: c_ulong) -> *mut bindings::pgd_t {
    unsafe {
        let pgd = (*mm).__bindgen_anon_1.pgd;
        pgd.add(pgd_index(addr) as usize)
    }
}

/// pgd_present() — x86 runtime-folding composition: always present when
/// the l5 level is folded, otherwise the PRESENT bit test.
#[inline(always)]
unsafe fn pgd_present(pgdval: c_ulong) -> bool {
    unsafe {
        if !pgtable_l5_enabled() {
            return true;
        }
    }
    pgdval & PAGE_PRESENT != 0
}

/// pgd_page_vaddr() — __va(pgdval & PTE_PFN_MASK).
#[inline(always)]
unsafe fn pgd_page_vaddr(pgdval: c_ulong) -> c_ulong {
    unsafe { __va(pgdval & PTE_PFN_MASK_C) }
}

/// p4d_index() — constant P4D_SHIFT=39, variable ptrs_per_p4d width
/// (object-verified composition).
#[inline(always)]
unsafe fn p4d_index(addr: c_ulong) -> c_ulong {
    let ptrs = unsafe { core::ptr::read_volatile(core::ptr::addr_of!(bindings::ptrs_per_p4d)) };
    (addr >> 39) & (ptrs as c_ulong).wrapping_sub(1)
}

/// p4d_offset() — folded to the pgd itself when l5 is disabled.
#[inline(always)]
unsafe fn p4d_offset(pgd: *mut bindings::pgd_t, addr: c_ulong) -> *mut c_ulong {
    unsafe {
        if !pgtable_l5_enabled() {
            return pgd.cast::<c_ulong>();
        }
        let pgdval = core::ptr::read_volatile(pgd.cast::<c_ulong>());
        (pgd_page_vaddr(pgdval) as *mut c_ulong).add(p4d_index(addr) as usize)
    }
}

/// p4d_present() — PRESENT bit test (object-verified).
#[inline(always)]
fn p4d_present(p4dval: c_ulong) -> bool {
    p4dval & PAGE_PRESENT != 0
}

/// p4d_page_vaddr() — __va(p4dval & PTE_PFN_MASK).
#[inline(always)]
unsafe fn p4d_page_vaddr(p4dval: c_ulong) -> c_ulong {
    unsafe { __va(p4dval & PTE_PFN_MASK_C) }
}

/// pud_index() — (addr >> PUD_SHIFT) & (PTRS_PER_PUD - 1), PUD_SHIFT=30,
/// constant 9-bit width. Returned scaled by the entry size as in the
/// pristine pointer composition.
#[inline(always)]
fn pud_index(addr: c_ulong) -> c_ulong {
    (addr >> 30) & 0x1ff
}

/// pud_offset() — (pud_t *)p4d_page_vaddr(*p4d) + pud_index(address).
#[inline(always)]
unsafe fn pud_offset(p4d: *mut c_ulong, addr: c_ulong) -> *mut c_ulong {
    unsafe {
        let p4dval = core::ptr::read_volatile(p4d);
        (p4d_page_vaddr(p4dval) as *mut c_ulong).add(pud_index(addr) as usize)
    }
}

/// pud_present() — pud_flags(pud) & _PAGE_PRESENT; the flags composition
/// masks the large-page physical bits, which never overlap bit 0, so the
/// raw bit test is exact.
#[inline(always)]
fn pud_present(pudval: c_ulong) -> bool {
    pudval & PAGE_PRESENT != 0
}

/// pud_page_vaddr() — __va(pudval & pud_pfn_mask(pudval)).
#[inline(always)]
unsafe fn pud_page_vaddr(pudval: c_ulong) -> c_ulong {
    unsafe { __va(pudval & pud_pfn_mask(pudval)) }
}

/// pmd_index() — (addr >> PMD_SHIFT) & (PTRS_PER_PMD - 1), PMD_SHIFT=21.
#[inline(always)]
fn pmd_index(addr: c_ulong) -> c_ulong {
    (addr >> 21) & 0x1ff
}

/// pmd_offset() — (pmd_t *)pud_page_vaddr(*pud) + pmd_index(address).
#[inline(always)]
unsafe fn pmd_offset(pud: *mut c_ulong, addr: c_ulong) -> *mut bindings::pmd_t {
    unsafe {
        let pudval = core::ptr::read_volatile(pud);
        (pud_page_vaddr(pudval) as *mut bindings::pmd_t).add(pmd_index(addr) as usize)
    }
}

/// step_forward() — exact upstream composition with wrapping arithmetic.
/// Emitted as an out-of-line local in the pristine object; the local-symbol
/// emission is not ABI-relevant so it is a plain inline here.
// oracle emits step_forward as a local out-of-line — unique to this TU
// tree-wide, so no_mangle carries no collision risk (verified).
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn step_forward(pvmw: *mut page_vma_mapped_walk, size: c_ulong) {
    unsafe {
        let addr = (*pvmw)
            .address
            .wrapping_add(size)
            & !(size.wrapping_sub(1));
        (*pvmw).address = if addr == 0 { c_ulong::MAX } else { addr };
    }
}

/// page_vma_mapped_walk_done() — hugetlb test compile-time false.
#[inline(always)]
unsafe fn page_vma_mapped_walk_done(pvmw: *mut page_vma_mapped_walk) {
    unsafe {
        if !(*pvmw).pte.is_null() {
            pte_unmap((*pvmw).pte);
        }
        if !(*pvmw).ptl.is_null() {
            spin_unlock((*pvmw).ptl);
        }
    }
}

/// not_found() — walk_done + false.
#[inline(always)]
unsafe fn not_found(pvmw: *mut page_vma_mapped_walk) -> bool {
    unsafe {
        page_vma_mapped_walk_done(pvmw);
    }
    false
}

/// vma_start_anon_pgoff() — (hi << 32) + lo composition, wrapping exactly
/// as the upstream += chain.
#[inline(always)]
unsafe fn vma_start_anon_pgoff(vma: *mut bindings::vm_area_struct) -> c_ulong {
    unsafe {
        let hi = (*vma).__vm_anon_pgoff_hi as c_ulong;
        let lo = (*vma).__vm_anon_pgoff_lo as c_ulong;
        hi.wrapping_shl(32).wrapping_add(lo)
    }
}

/// vma_address_end() — exact upstream composition with wrapping arithmetic.
#[inline(always)]
unsafe fn vma_address_end(pvmw: *mut page_vma_mapped_walk) -> c_ulong {
    unsafe {
        let pgoff_end = (*pvmw).pgoff.wrapping_add((*pvmw).nr_pages);
        let vma = (*pvmw).vma;
        if (*pvmw).nr_pages == 1 {
            return (*pvmw).address.wrapping_add(PAGE_SIZE_C);
        }
        let pgoff_vma_start = if (*pvmw).pgoff_is_anon & 1 != 0 {
            vma_start_anon_pgoff(vma)
        } else {
            (*vma).vm_pgoff
        };
        let start = (*vma).__bindgen_anon_1.__bindgen_anon_1.vm_start;
        let end = (*vma).__bindgen_anon_1.__bindgen_anon_1.vm_end;
        let mut address = start.wrapping_add(
            pgoff_end.wrapping_sub(pgoff_vma_start).wrapping_shl(12),
        );
        // Check for address beyond vma (or wrapped through 0?).
        if address < start || address > end {
            address = end;
        }
        address
    }
}

/// map_pte() — exact upstream composition. In this config the
/// device-private/exclusive leaf tests are compile-time false, so the
/// non-present, non-migration arm always returns false (object-verified).
#[inline(always)]
unsafe fn map_pte(
    pvmw: *mut page_vma_mapped_walk,
    pmdvalp: *mut bindings::pmd_t,
    ptlp: *mut *mut bindings::spinlock_t,
) -> bool {
    unsafe {
        if (*pvmw).flags & PVMW_SYNC_C != 0 {
            // Use the stricter lookup.
            (*pvmw).pte = pte_offset_map_lock(
                (*(*pvmw).vma).vm_mm,
                (*pvmw).pmd,
                (*pvmw).address,
                core::ptr::addr_of_mut!((*pvmw).ptl),
            );
            *ptlp = (*pvmw).ptl;
            return !(*pvmw).pte.is_null();
        }

        let is_migration = (*pvmw).flags & PVMW_MIGRATION_C != 0;
        // `again:` — the pmd-revalidation failure restarts the mapping.
        loop {
            (*pvmw).pte = pte_offset_map_rw_nolock(
                (*(*pvmw).vma).vm_mm,
                (*pvmw).pmd,
                (*pvmw).address,
                pmdvalp,
                ptlp,
            );
            if (*pvmw).pte.is_null() {
                return false;
            }

            let ptent = ptep_get_lockless((*pvmw).pte);

            if pte_none(ptent) {
                return false;
            } else if pte_present(ptent) {
                if is_migration {
                    return false;
                }
            } else if !is_migration {
                // softleaf_is_device_private() and
                // softleaf_is_device_exclusive() are compile-time false in
                // this config, so this arm always returns false exactly as
                // the pristine object emits it.
                return false;
            }
            spin_lock(*ptlp);
            let pmdval = core::ptr::read_volatile(core::ptr::addr_of!((*pmdvalp).pmd));
            if !pmd_same(pmdval, pmdp_get_lockless((*pvmw).pmd)) {
                // pte_unmap_unlock(): spin_unlock then pte_unmap.
                spin_unlock(*ptlp);
                pte_unmap((*pvmw).pte);
                continue;
            }
            (*pvmw).ptl = *ptlp;
            return true;
        }
    }
}

/// check_pte() — exact upstream composition. In this config
/// softleaf_is_migration() is compile-time false (PVMW_MIGRATION arm always
/// false) and the device leaf tests are compile-time false, both
/// object-verified.
#[inline(always)]
unsafe fn check_pte(pvmw: *mut page_vma_mapped_walk, pte_nr: c_ulong) -> bool {
    unsafe {
        // is_vm_hugetlb_page() compile-time false: always plain ptep_get.
        let ptent = ptep_get((*pvmw).pte);
        let pfn: c_ulong;

        if (*pvmw).flags & PVMW_MIGRATION_C != 0 {
            // softleaf_is_migration() is compile-time false in this config,
            // so this arm always returns false.
            return false;
        } else if pte_present(ptent) {
            pfn = pte_pfn(ptent);
        } else {
            // softleaf_is_device_private()/exclusive() compile-time false.
            return false;
        }

        if pfn.wrapping_add(pte_nr).wrapping_sub(1) < (*pvmw).pfn {
            return false;
        }
        if pfn > (*pvmw).pfn.wrapping_add((*pvmw).nr_pages).wrapping_sub(1) {
            return false;
        }
        true
    }
}

/// page_vma_mapped_walk() — exact transcription of the upstream walk with
/// the config-reduced branches documented in the file header.
///
/// # Safety
///
/// Implements the upstream contract; `pvmw` must be a valid walk state per
/// the upstream documentation.
#[no_mangle]
pub unsafe extern "C" fn page_vma_mapped_walk(pvmw: *mut page_vma_mapped_walk) -> bool {
    unsafe {
        let vma = (*pvmw).vma;
        let mm = (*vma).vm_mm;
        let end: c_ulong;
        let mut pmde: c_ulong = 0;
        let mut ptl: *mut bindings::spinlock_t = core::ptr::null_mut();

        // The only possible pmd mapping has been handled on last iteration.
        if !(*pvmw).pmd.is_null() && (*pvmw).pte.is_null() {
            return not_found(pvmw);
        }

        // is_vm_hugetlb_page() is compile-time false in this config: the
        // entire hugetlb branch evaporates.

        end = vma_address_end(pvmw);

        // One-time entry (before the `restart:` label upstream): a live pte
        // continues the scan inside the pte loop at the next-pte point.
        let mut bypass_walkdown = !(*pvmw).pte.is_null();

        // `restart:` — upstream re-enters the walk body unconditionally,
        // which `continue 'restart` reproduces exactly.
        'restart: loop {
            let mut skip_check = false;
            if bypass_walkdown {
                bypass_walkdown = false;
                skip_check = true;
            } else {
                // Walk down the page table levels.
                let pgd = pgd_offset(mm, (*pvmw).address);
                let pgdval = core::ptr::read_volatile(pgd.cast::<c_ulong>());
                if !pgd_present(pgdval) {
                    let pgdir_shift =
                        core::ptr::read_volatile(core::ptr::addr_of!(bindings::pgdir_shift));
                    step_forward(pvmw, 1usize.wrapping_shl(pgdir_shift));
                    if (*pvmw).address >= end {
                        return false;
                    }
                    continue 'restart;
                }
                let p4d = p4d_offset(pgd, (*pvmw).address);
                let p4dval = core::ptr::read_volatile(p4d);
                if !p4d_present(p4dval) {
                    step_forward(pvmw, P4D_SIZE_C);
                    if (*pvmw).address >= end {
                        return false;
                    }
                    continue 'restart;
                }
                let pud = pud_offset(p4d, (*pvmw).address);
                let pudval = core::ptr::read_volatile(pud);
                if !pud_present(pudval) {
                    step_forward(pvmw, PUD_SIZE_C);
                    if (*pvmw).address >= end {
                        return false;
                    }
                    continue 'restart;
                }

                (*pvmw).pmd = pmd_offset(pud, (*pvmw).address);
                // pmdp_get_lockless(): single volatile load, never cached.
                pmde = pmdp_get_lockless((*pvmw).pmd);

                // The CONFIG_TRANSPARENT_HUGEPAGE branch is compile-time
                // false; only the !pmd_present() arm survives.
                if !pmd_present(pmde) {
                    // thp_vma_suitable_order is compile-time false with THP
                    // off, so sync_with_folio_pmd_zap() evaporates.
                    //
                    // `next_pmd:` epilogue.
                    if !(*pvmw).ptl.is_null() {
                        spin_unlock((*pvmw).ptl);
                        (*pvmw).ptl = core::ptr::null_mut();
                    }
                    (*pvmw).pmd = core::ptr::null_mut();
                    step_forward(pvmw, PMD_SIZE_C);
                    if (*pvmw).address >= end {
                        return false;
                    }
                    continue 'restart;
                }

                if !map_pte(pvmw, core::ptr::addr_of_mut!(pmde) as *mut bindings::pmd_t, core::ptr::addr_of_mut!(ptl)) {
                    if (*pvmw).pte.is_null() {
                        continue 'restart;
                    }
                    // Enter the pte loop at the next-pte point.
                    skip_check = true;
                }
                // Otherwise fall into the pte loop at this_pte.
            }

            // The this_pte/next_pte scan loop. `skip_check` reproduces the
            // two upstream entry points: entering at next_pte skips exactly
            // the first check_pte() evaluation.
            loop {
                if !skip_check && check_pte(pvmw, 1) {
                    return true;
                }
                skip_check = false;

                // `next_pte:` inner do-while scanning forward past empty
                // entries.
                let mut pteval: c_ulong;
                loop {
                    (*pvmw).address = (*pvmw).address.wrapping_add(PAGE_SIZE_C);
                    if (*pvmw).address >= end {
                        return not_found(pvmw);
                    }
                    // Did we cross page table boundary?
                    if (*pvmw).address & PMD_ORDER_MASK == 0 {
                        if !(*pvmw).ptl.is_null() {
                            spin_unlock((*pvmw).ptl);
                            (*pvmw).ptl = core::ptr::null_mut();
                        }
                        pte_unmap((*pvmw).pte);
                        (*pvmw).pte = core::ptr::null_mut();
                        (*pvmw).flags |= PVMW_PGTABLE_CROSSED_C;
                        continue 'restart;
                    }
                    (*pvmw).pte = (*pvmw).pte.add(1);
                    if (*pvmw).ptl.is_null() {
                        pteval = ptep_get_lockless((*pvmw).pte);
                    } else {
                        pteval = ptep_get((*pvmw).pte);
                    }
                    if !pte_none(pteval) {
                        break;
                    }
                }

                if (*pvmw).ptl.is_null() {
                    spin_lock(ptl);
                    if !pmd_same(pmde, pmdp_get_lockless((*pvmw).pmd)) {
                        // pte_unmap_unlock(): spin_unlock then pte_unmap.
                        spin_unlock(ptl);
                        pte_unmap((*pvmw).pte);
                        (*pvmw).pte = core::ptr::null_mut();
                        continue 'restart;
                    }
                    (*pvmw).ptl = ptl;
                }
                // goto this_pte — the loop back edge.
            }
        }
    }
}
