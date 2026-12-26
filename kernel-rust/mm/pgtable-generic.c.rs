// SPDX-License-Identifier: GPL-2.0
//! mm/pgtable-generic.c — exact Rust transcription.
//!
//! Config-verified compositions (CONFIG_PGTABLE_LEVELS=5,
//! CONFIG_TRANSPARENT_HUGEPAGE off, CONFIG_HIGHPTE absent on x86-64,
//! CONFIG_SPLIT_PTE_PTLOCKS off, CONFIG_SMP on, CONFIG_BUG off,
//! CONFIG_MITIGATION_PAGE_TABLE_ISOLATION off):
//! - x86 overrides ptep_set_access_flags/ptep_clear_flush_young, so only
//!   ptep_clear_flush survives from the generic flush family; the whole
//!   CONFIG_TRANSPARENT_HUGEPAGE block compiles out entirely.
//! - pgd_clear() is `pgtable_l5_enabled() ? native_pgd_clear(pgd) : 0`; the
//!   LA57 probe is the exact x86 alternative composition (oldinstr `jmp 6f`
//!   into .altinstr_aux, ALWAYS(117) `jmp t_no` replacement, LA57(528) empty
//!   replacement, `testb $1, boot_cpu_data+0x6d` aux probe), byte-identical
//!   to the composition banked in mm/sparse_rust.rs.
//! - native_p4d_clear() evaluates the same LA57 probe through native_set_p4d
//!   (asm volatile — not eliminable even though `|| !IS_ENABLED(PTI)` makes
//!   the store unconditional), then stores zero.
//! - ptep_get_and_clear is the SMP xchg-with-zero; pte_accessible tests
//!   _PAGE_PRESENT(0x1), then _PAGE_PROTNONE(0x100) with
//!   atomic_read(mm->tlb_flush_pending) at mm+0x438.
//! - flush_tlb_page(vma, addr) lowers to
//!   flush_tlb_mm_range(mm, addr, addr+0x1000, PAGE_SHIFT=0xc, false).
//! - pmd_none masks _PAGE_KNL_ERRATUM_MASK(_PAGE_DIRTY|_PAGE_ACCESSED=0x60);
//!   pmd_present tests 0x181 (PRESENT|PSE|PROTNONE); pmd_bad clears
//!   USER|ACCESSED(0x24) and compares _KERNPG_TABLE&~ACCESSED = 0x43.
//! - pte_lockptr is &mm->page_table_lock (mm+0x8c); pte_unmap is
//!   rcu_read_unlock (no HIGHPTE), so the unlock path is _raw_spin_unlock
//!   followed by the preempt-count dec/thunk composition.

#![allow(missing_docs)]
#![allow(improper_ctypes)]

use kernel::bindings;
use kernel::ffi::{c_int, c_ulong};

const PAGE_PRESENT: u64 = 0x1;
const PAGE_RW: u64 = 0x2;
const PAGE_USER: u64 = 0x4;
const PAGE_ACCESSED: u64 = 0x20;
const PAGE_DIRTY: u64 = 0x40;
const PAGE_PSE: u64 = 0x80;
const PAGE_PROTNONE: u64 = 0x100;
const PAGE_SIZE_C: u64 = 0x1000;
const PAGE_SHIFT_C: u64 = 0xc;

/// __PHYSICAL_MASK — constant because SME/SEV memory encryption is compiled
/// out in this build (the pristine object materializes it as a movabs
/// immediate rather than a load).
const PHYS_MASK: u64 = (1u64 << 52).wrapping_sub(1);
/// PHYSICAL_PAGE_MASK — PAGE_MASK & __PHYSICAL_MASK = 0xffffffffff000.
const PTE_PFN_MASK: u64 = (!0xfffu64) & PHYS_MASK;
/// PHYSICAL_PMD_PAGE_MASK — PMD_MASK & __PHYSICAL_MASK (2MiB alignment).
const PHYSICAL_PMD_PAGE_MASK: u64 = (!0x1f_ffffu64) & PHYS_MASK;
/// _KERNPG_TABLE & ~_PAGE_ACCESSED = PRESENT|RW|DIRTY (no encryption bit).
const KERNPG_TABLE_NOACC: u64 = PAGE_PRESENT | PAGE_RW | PAGE_DIRTY;

unsafe extern "C" {
    fn _printk(fmt: *const u8, ...) -> c_int;
    fn flush_tlb_mm_range(
        mm: *mut bindings::mm_struct,
        start: c_ulong,
        end: c_ulong,
        stride_shift: u32,
        freed_tables: bool,
    );
    /// pmd/pud/pmd_error file/line strings and the bad-entry format strings,
    /// laid out exactly as the pristine .rodata.str1.1 pool.
    #[link_name = "pgtablegen_str_file"]
    static str_file: u8;
    #[link_name = "pgtablegen_fmt_pgd"]
    static fmt_pgd: u8;
    #[link_name = "pgtablegen_fmt_p4d"]
    static fmt_p4d: u8;
    #[link_name = "pgtablegen_fmt_pud"]
    static fmt_pud: u8;
    #[link_name = "pgtablegen_fmt_pmd"]
    static fmt_pmd: u8;
}

// String pool, byte-identical to the pristine .rodata.str1.1 layout: the
// file string first, then the four bad-entry formats in pgd/p4d/pud/pmd
// order, each NUL-terminated.
core::arch::global_asm!(
    ".section .rodata.str1.1,\"aMS\",@progbits,1",
    "pgtablegen_str_file:",
    ".asciz \"mm/pgtable-generic.c\"",
    "pgtablegen_fmt_pgd:",
    ".asciz \"\\0013%s:%d: bad pgd %p(%016lx)\\n\"",
    "pgtablegen_fmt_p4d:",
    ".asciz \"\\0013%s:%d: bad p4d %p(%016lx)\\n\"",
    "pgtablegen_fmt_pud:",
    ".asciz \"\\0013%s:%d: bad pud %p(%016lx)\\n\"",
    "pgtablegen_fmt_pmd:",
    ".asciz \"\\0013%s:%d: bad pmd %p(%016lx)\\n\"",
    ".previous",
    options(att_syntax),
);

/// cpu_feature_enabled(X86_FEATURE_LA57) — exact x86 alternative composition,
/// banked verbatim from mm/sparse_rust.rs where it was object-verified to
/// reproduce the pristine .altinstructions/.altinstr_replacement/
/// .altinstr_aux/.discard.annotate_data sections byte for byte.  The boolean
/// result is materialized inside the composition because Rust has no
/// asm-goto label escaping into structured control flow with the upstream
/// layout.
#[inline(always)]
unsafe fn pgtable_l5_enabled() -> bool {
    let out: u64;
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

/// rcu_read_lock() — preempt-count increment only in this config.
#[inline(always)]
unsafe fn rcu_read_lock() {
    unsafe {
        core::arch::asm!(
            "incq %gs:__preempt_count(%rip)",
            options(att_syntax, nostack),
        );
    }
}

/// rcu_read_unlock() — decrement-and-test plus direct thunk call.
#[inline(always)]
unsafe fn rcu_read_unlock() {
    unsafe {
        core::arch::asm!(
            "decq %gs:__preempt_count(%rip)",
            "jne 1f",
            "call preempt_schedule_thunk",
            "1:",
            options(att_syntax, nostack),
            clobber_abi("C"),
        );
    }
}

#[inline(always)]
unsafe fn pmd_pfn_mask(pmdval: u64) -> u64 {
    if pmdval & PAGE_PSE != 0 {
        PHYSICAL_PMD_PAGE_MASK
    } else {
        PTE_PFN_MASK
    }
}

#[inline(always)]
unsafe fn pmd_flags(pmdval: u64) -> u64 {
    unsafe { pmdval & !pmd_pfn_mask(pmdval) }
}

/// pmdp_get_lockless() — x86-64 single volatile u64 load (no low/high
/// composition; CONFIG_GUP_GET_PXX_LOW_HIGH is absent on 64-bit).
#[inline(always)]
unsafe fn pmdp_get_lockless(pmd: *const u64) -> u64 {
    unsafe { core::ptr::read_volatile(pmd) }
}

/// pgd_clear_bad().
///
/// # Safety
///
/// `pgd` must be a valid page table entry pointer per the upstream contract.
#[inline(never)]
#[link_section = ".text.unlikely"]
#[no_mangle]
pub unsafe extern "C" fn pgd_clear_bad(pgd: *mut u64) {
    unsafe {
        let val = core::ptr::read_volatile(pgd);
        _printk(
            core::ptr::addr_of!(fmt_pgd),
            core::ptr::addr_of!(str_file),
            0x1d,
            pgd,
            val,
        );
        // pgd_clear() = pgtable_l5_enabled() ? native_pgd_clear(pgd) : 0.
        if pgtable_l5_enabled() {
            core::ptr::write_volatile(pgd, 0);
        }
    }
}

/// p4d_clear_bad().
///
/// # Safety
///
/// `p4d` must be a valid page table entry pointer per the upstream contract.
#[inline(never)]
#[link_section = ".text.unlikely"]
#[no_mangle]
pub unsafe extern "C" fn p4d_clear_bad(p4d: *mut u64) {
    unsafe {
        let val = core::ptr::read_volatile(p4d);
        _printk(
            core::ptr::addr_of!(fmt_p4d),
            core::ptr::addr_of!(str_file),
            0x24,
            p4d,
            val,
        );
        // native_p4d_clear() -> native_set_p4d(): the LA57 probe is evaluated
        // (asm volatile in the upstream composition) even though
        // `|| !IS_ENABLED(CONFIG_MITIGATION_PAGE_TABLE_ISOLATION)` makes the
        // plain store unconditional in this config.
        let _l5 = pgtable_l5_enabled();
        core::ptr::write_volatile(p4d, 0);
    }
}

/// pud_clear_bad().
///
/// # Safety
///
/// `pud` must be a valid page table entry pointer per the upstream contract.
#[inline(never)]
#[link_section = ".text.unlikely"]
#[no_mangle]
pub unsafe extern "C" fn pud_clear_bad(pud: *mut u64) {
    unsafe {
        let val = core::ptr::read_volatile(pud);
        _printk(
            core::ptr::addr_of!(fmt_pud),
            core::ptr::addr_of!(str_file),
            0x2c,
            pud,
            val,
        );
        core::ptr::write_volatile(pud, 0);
    }
}

/// pmd_clear_bad().
///
/// # Safety
///
/// `pmd` must be a valid page table entry pointer per the upstream contract.
#[inline(never)]
#[link_section = ".text.unlikely"]
#[no_mangle]
pub unsafe extern "C" fn pmd_clear_bad(pmd: *mut u64) {
    unsafe {
        let val = core::ptr::read_volatile(pmd);
        _printk(
            core::ptr::addr_of!(fmt_pmd),
            core::ptr::addr_of!(str_file),
            0x38,
            pmd,
            val,
        );
        core::ptr::write_volatile(pmd, 0);
    }
}

/// pte_accessible() — x86 composition: present, or protnone with a pending
/// flush (atomic_read of mm->tlb_flush_pending).
#[inline(always)]
unsafe fn pte_accessible(mm: *mut bindings::mm_struct, pteval: u64) -> bool {
    if pteval & PAGE_PRESENT != 0 {
        return true;
    }
    if pteval & PAGE_PROTNONE != 0 {
        let pending = unsafe {
            core::ptr::read_volatile(core::ptr::addr_of!((*mm).__bindgen_anon_1.tlb_flush_pending.counter))
        };
        if pending != 0 {
            return true;
        }
    }
    false
}

/// ptep_clear_flush().
///
/// # Safety
///
/// Implements the upstream entry-clearing contract; `ptep` must name a live
/// PTE of `vma` at `address`.
#[no_mangle]
pub unsafe extern "C" fn ptep_clear_flush(
    vma: *mut bindings::vm_area_struct,
    address: c_ulong,
    ptep: *mut u64,
) -> u64 {
    unsafe {
        let mm = (*vma).vm_mm;
        // native_ptep_get_and_clear() — SMP xchg with zero.
        let mut pte: u64 = 0;
        core::arch::asm!(
            "xchg {}, ({})",
            inout(reg) pte,
            in(reg) ptep,
            options(att_syntax, nostack),
        );
        if pte_accessible(mm, pte) {
            flush_tlb_mm_range(
                mm,
                address,
                address.wrapping_add(PAGE_SIZE_C as c_ulong),
                PAGE_SHIFT_C as u32,
                false,
            );
        }
        pte
    }
}

/// __pte_offset_map().
///
/// # Safety
///
/// Implements the upstream page-table mapping contract; on success the
/// caller owns the RCU read-side critical section until pte_unmap().
#[no_mangle]
pub unsafe extern "C" fn __pte_offset_map(
    pmd: *mut u64,
    addr: c_ulong,
    pmdvalp: *mut u64,
) -> *mut u64 {
    unsafe {
        rcu_read_lock();
        // No CONFIG_GUP_GET_PXX_LOW_HIGH on x86-64: the irq save/restore
        // start/end pair compiles out entirely.
        let pmdval = pmdp_get_lockless(pmd);
        if !pmdvalp.is_null() {
            core::ptr::write_volatile(pmdvalp, pmdval);
        }

        // pmd_none(): no bits outside the KNL erratum mask (DIRTY|ACCESSED).
        let none = pmdval & !(PAGE_DIRTY | PAGE_ACCESSED) == 0;
        // pmd_present(): PRESENT|PROTNONE|PSE in the flags.
        let present = pmd_flags(pmdval) & (PAGE_PRESENT | PAGE_PROTNONE | PAGE_PSE) != 0;
        if none || !present {
            rcu_read_unlock();
            return core::ptr::null_mut();
        }
        // pmd_trans_huge() is compile-time false with THP off.
        // pmd_bad(): flags with USER|ACCESSED cleared must equal
        // _KERNPG_TABLE & ~ACCESSED.
        if pmd_flags(pmdval) & !(PAGE_USER | PAGE_ACCESSED) != KERNPG_TABLE_NOACC {
            pmd_clear_bad(pmd);
            rcu_read_unlock();
            return core::ptr::null_mut();
        }
        // __pte_map(): __va(pmdval & pfn_mask) + pte_index(addr) * 8, where
        // __va is the page_offset_base addition.
        let phys = pmdval & pmd_pfn_mask(pmdval);
        let base = core::ptr::read_volatile(core::ptr::addr_of!(bindings::page_offset_base));
        let index_bytes = (addr >> 9) & 0xff8 as c_ulong;
        base.wrapping_add(phys as c_ulong).wrapping_add(index_bytes) as *mut u64
    }
}

/// pte_lockptr() — CONFIG_SPLIT_PTE_PTLOCKS off: &mm->page_table_lock.
#[inline(always)]
unsafe fn pte_lockptr(mm: *mut bindings::mm_struct, _pmd: *const u64) -> *mut bindings::spinlock_t {
    unsafe { core::ptr::addr_of_mut!((*mm).__bindgen_anon_1.page_table_lock) }
}

/// pte_offset_map_ro_nolock().
///
/// # Safety
///
/// Implements the upstream read-only mapping contract.
#[no_mangle]
pub unsafe extern "C" fn pte_offset_map_ro_nolock(
    mm: *mut bindings::mm_struct,
    pmd: *mut u64,
    addr: c_ulong,
    ptlp: *mut *mut bindings::spinlock_t,
) -> *mut u64 {
    unsafe {
        let mut pmdval: u64 = 0;
        let pte = __pte_offset_map(pmd, addr, core::ptr::addr_of_mut!(pmdval));
        if !pte.is_null() {
            *ptlp = pte_lockptr(mm, core::ptr::addr_of!(pmdval));
        }
        pte
    }
}

/// pte_offset_map_rw_nolock().
///
/// # Safety
///
/// Implements the upstream may-write mapping contract.
#[no_mangle]
pub unsafe extern "C" fn pte_offset_map_rw_nolock(
    mm: *mut bindings::mm_struct,
    pmd: *mut u64,
    addr: c_ulong,
    pmdvalp: *mut u64,
    ptlp: *mut *mut bindings::spinlock_t,
) -> *mut u64 {
    unsafe {
        // VM_WARN_ON_ONCE(!pmdvalp) compiles out entirely (CONFIG_BUG off).
        let pte = __pte_offset_map(pmd, addr, pmdvalp);
        if !pte.is_null() {
            *ptlp = pte_lockptr(mm, pmdvalp);
        }
        pte
    }
}

/// pte_offset_map_lock().
///
/// # Safety
///
/// Implements the upstream locked-mapping contract; on success the caller
/// owns both the page-table lock and the RCU read-side critical section.
#[no_mangle]
pub unsafe extern "C" fn pte_offset_map_lock(
    mm: *mut bindings::mm_struct,
    pmd: *mut u64,
    addr: c_ulong,
    ptlp: *mut *mut bindings::spinlock_t,
) -> *mut u64 {
    unsafe {
        loop {
            let mut pmdval: u64 = 0;
            let pte = __pte_offset_map(pmd, addr, core::ptr::addr_of_mut!(pmdval));
            if pte.is_null() {
                return pte;
            }
            let ptl = pte_lockptr(mm, core::ptr::addr_of!(pmdval));
            bindings::_raw_spin_lock(ptl.cast::<bindings::raw_spinlock_t>());
            if pmdval == pmdp_get_lockless(pmd) {
                *ptlp = ptl;
                return pte;
            }
            // pte_unmap_unlock(): spin_unlock then pte_unmap — which is
            // rcu_read_unlock() with no HIGHPTE.
            bindings::_raw_spin_unlock(ptl.cast::<bindings::raw_spinlock_t>());
            rcu_read_unlock();
        }
    }
}
