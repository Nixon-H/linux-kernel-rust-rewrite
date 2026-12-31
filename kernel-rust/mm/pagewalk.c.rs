// SPDX-License-Identifier: GPL-2.0
//! Genuine source-level Rust port of Linux 7.3.7 `mm/pagewalk.c`.
//!
//! The implementation preserves the upstream page-table-walk state machine:
//! VMA/hole splitting, depth reporting, install-pte behavior, callback error
//! propagation, and the `ACTION_SUBTREE`/`ACTION_CONTINUE`/`ACTION_AGAIN`
//! protocol are encoded in Rust rather than as object bytes.  The active
//! x86-64 configuration has five compile-time levels with runtime LA57
//! folding, 4 KiB pages, `CONFIG_PER_VMA_LOCK=y`, and no hugetlb,
//! transparent-hugepage, huge-leaf pagewalk, lockdep, or debug-vm fast paths.
//! Consequently the hugetlb walk is the upstream empty fallback, THP split
//! operations are empty, and WARN text/patch scaffolding evaporates.
//!
//! Runtime LA57 folding is represented semantically: `pgtable_l5_enabled()`
//! reads the immutable LA57 CPU capability bit directly, while `pgdir_shift`
//! and `ptrs_per_p4d` remain the upstream runtime variables.  The oracle uses
//! x86 alternative patching for the same fixed capability decision; that is a
//! boot-time representation mechanism, not distinct walk behavior.  Volatile
//! assertion loads are retained where the compiled-out WARN macros still
//! evaluate their lock-state expressions.

#![allow(missing_docs)]
#![allow(improper_ctypes)]

use kernel::bindings;
use kernel::ffi::{c_int, c_ulong, c_void};

const PAGE_SHIFT: u32 = 12;
const PAGE_SIZE: c_ulong = 1 << PAGE_SHIFT;

const EINVAL: c_int = 22;
const TASK_UNINTERRUPTIBLE: c_int = 2;

const ACTION_SUBTREE: c_int = 0;
const ACTION_CONTINUE: c_int = 1;
const ACTION_AGAIN: c_int = 2;

const PGWALK_RDLOCK: c_int = 0;
const PGWALK_WRLOCK: c_int = 1;
const PGWALK_VMA_RDLOCK_VERIFY: c_int = 3;

const FW_ZEROPAGE: c_int = 1;
const FW_LEVEL_PTE: c_int = 0;

const VM_PFNMAP: c_ulong = 1 << 10;
const TIF_ADDR32: u32 = 27;
const ADDR_LIMIT_3GB: u32 = 0x8000000;
const IA32_PAGE_OFFSET_3GB: c_ulong = 0xc0000000;
const IA32_PAGE_OFFSET_DEFAULT: c_ulong = 0xffffe000;
const TASK_SIZE_MAX_L4: c_ulong = (1 << 47) - PAGE_SIZE;
const TASK_SIZE_MAX_L5: c_ulong = (1 << 56) - PAGE_SIZE;

const P4D_SHIFT: u32 = 39;
const PUD_SHIFT: u32 = 30;
const PMD_SHIFT: u32 = 21;
const PTRS_PER_PGD: c_ulong = 512;
const PTRS_PER_PUD: c_ulong = 512;
const PTRS_PER_PMD: c_ulong = 512;
const PTRS_PER_PTE: c_ulong = 512;
const P4D_SIZE: c_ulong = 1 << P4D_SHIFT;
const PUD_SIZE: c_ulong = 1 << PUD_SHIFT;
const PMD_SIZE: c_ulong = 1 << PMD_SHIFT;

const PAGE_PRESENT: c_ulong = 0x001;
const PAGE_USER: c_ulong = 0x004;
const PAGE_ACCESSED: c_ulong = 0x020;
const PAGE_DIRTY: c_ulong = 0x040;
const PAGE_PSE: c_ulong = 0x080;
const PAGE_PROTNONE: c_ulong = 0x100;
const PAGE_KNL_ERRATUM_MASK: c_ulong = PAGE_ACCESSED | PAGE_DIRTY;
const PTE_PFN_MASK: c_ulong = 0x000f_ffff_ffff_f000;
const PHYSICAL_PMD_PAGE_MASK: c_ulong = 0x0000_ffff_ffe0_0000;
const PHYSICAL_PUD_PAGE_MASK: c_ulong = 0x0000_ffff_c000_0000;
const KERNPG_TABLE: c_ulong = PAGE_PRESENT | 0x2 | PAGE_ACCESSED | PAGE_DIRTY;
const X86_FEATURE_LA57_WORD: usize = 16;
const X86_FEATURE_LA57_BIT: u32 = 16;

const _: () = assert!(bindings::PAGE_SHIFT == PAGE_SHIFT);
const _: () = assert!(core::mem::size_of::<bindings::pte_t>() == 8);
const _: () = assert!(core::mem::size_of::<bindings::pmd_t>() == 8);
const _: () = assert!(core::mem::size_of::<bindings::pud_t>() == 8);
const _: () = assert!(core::mem::size_of::<bindings::p4d_t>() == 8);
const _: () = assert!(core::mem::size_of::<bindings::pgd_t>() == 8);
const _: () = assert!(core::mem::size_of::<c_ulong>() == 8);

/// struct mm_walk layout used by the upstream callback ABI.
#[repr(C)]
pub struct MmWalk {
    pub ops: *const MmWalkOps,
    pub mm: *mut bindings::mm_struct,
    pub pgd: *mut bindings::pgd_t,
    pub vma: *mut bindings::vm_area_struct,
    pub action: c_int,
    pub no_vma: bool,
    pub private: *mut c_void,
}

type TableEntryFn = unsafe extern "C" fn(
    *mut c_void,
    c_ulong,
    c_ulong,
    *mut MmWalk,
) -> c_int;
type PteHoleFn = unsafe extern "C" fn(c_ulong, c_ulong, c_int, *mut MmWalk) -> c_int;
type HugetlbFn = unsafe extern "C" fn(
    *mut c_void,
    c_ulong,
    c_ulong,
    c_ulong,
    *mut MmWalk,
) -> c_int;
type RangeTestFn = unsafe extern "C" fn(c_ulong, c_ulong, *mut MmWalk) -> c_int;
type PostVmaFn = unsafe extern "C" fn(*mut MmWalk);
type InstallPteFn = unsafe extern "C" fn(
    c_ulong,
    c_ulong,
    *mut bindings::pte_t,
    *mut MmWalk,
) -> c_int;

/// struct mm_walk_ops: eleven callback pointers followed by walk_lock.
#[repr(C)]
pub struct MmWalkOps {
    pub pgd_entry: Option<TableEntryFn>,
    pub p4d_entry: Option<TableEntryFn>,
    pub pud_entry: Option<TableEntryFn>,
    pub pmd_entry: Option<TableEntryFn>,
    pub pte_entry: Option<TableEntryFn>,
    pub pte_hole: Option<PteHoleFn>,
    pub hugetlb_entry: Option<HugetlbFn>,
    pub test_walk: Option<RangeTestFn>,
    pub pre_vma: Option<RangeTestFn>,
    pub post_vma: Option<PostVmaFn>,
    pub install_pte: Option<InstallPteFn>,
    pub walk_lock: c_int,
}

#[repr(C)]
#[derive(Copy, Clone)]
pub union FolioWalkEntryPtr {
    pub ptep: *mut bindings::pte_t,
    pub pudp: *mut bindings::pud_t,
    pub pmdp: *mut bindings::pmd_t,
}

#[repr(C)]
#[derive(Copy, Clone)]
pub union FolioWalkEntry {
    pub pte: bindings::pte_t,
    pub pud: bindings::pud_t,
    pub pmd: bindings::pmd_t,
}

/// struct folio_walk ABI used by folio_walk_start().
#[repr(C)]
pub struct FolioWalk {
    pub page: *mut bindings::page,
    pub level: c_int,
    pub entry_ptr: FolioWalkEntryPtr,
    pub entry: FolioWalkEntry,
    pub vma: *mut bindings::vm_area_struct,
    pub ptl: *mut bindings::spinlock_t,
}

const _: () = assert!(core::mem::size_of::<MmWalk>() == 0x30);
const _: () = assert!(core::mem::align_of::<MmWalk>() == 8);
const _: () = assert!(core::mem::offset_of!(MmWalk, ops) == 0);
const _: () = assert!(core::mem::offset_of!(MmWalk, mm) == 8);
const _: () = assert!(core::mem::offset_of!(MmWalk, pgd) == 0x10);
const _: () = assert!(core::mem::offset_of!(MmWalk, vma) == 0x18);
const _: () = assert!(core::mem::offset_of!(MmWalk, action) == 0x20);
const _: () = assert!(core::mem::offset_of!(MmWalk, no_vma) == 0x24);
const _: () = assert!(core::mem::offset_of!(MmWalk, private) == 0x28);
const _: () = assert!(core::mem::size_of::<MmWalkOps>() == 0x60);
const _: () = assert!(core::mem::align_of::<MmWalkOps>() == 8);
const _: () = assert!(core::mem::offset_of!(MmWalkOps, pte_hole) == 0x28);
const _: () = assert!(core::mem::offset_of!(MmWalkOps, test_walk) == 0x38);
const _: () = assert!(core::mem::offset_of!(MmWalkOps, install_pte) == 0x50);
const _: () = assert!(core::mem::offset_of!(MmWalkOps, walk_lock) == 0x58);
const _: () = assert!(core::mem::size_of::<FolioWalk>() == 0x30);
const _: () = assert!(core::mem::align_of::<FolioWalk>() == 8);
const _: () = assert!(core::mem::offset_of!(FolioWalk, page) == 0);
const _: () = assert!(core::mem::offset_of!(FolioWalk, level) == 8);
const _: () = assert!(core::mem::offset_of!(FolioWalk, entry_ptr) == 0x10);
const _: () = assert!(core::mem::offset_of!(FolioWalk, entry) == 0x18);
const _: () = assert!(core::mem::offset_of!(FolioWalk, vma) == 0x20);
const _: () = assert!(core::mem::offset_of!(FolioWalk, ptl) == 0x28);

// Offsets also visible directly in the oracle machine code.
const _: () = assert!(core::mem::offset_of!(bindings::vm_area_struct, vm_mm) == 0x10);
const _: () = assert!(core::mem::offset_of!(bindings::vm_area_struct, vm_lock_seq) == 0x28);
const _: () = assert!(core::mem::offset_of!(bindings::vm_area_struct, vm_pgoff) == 0x50);
const _: () = assert!(core::mem::offset_of!(bindings::vm_area_struct, vm_refcnt) == 0x80);
const _: () = assert!(core::mem::offset_of!(bindings::mm_struct, __bindgen_anon_1) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::mm_struct__bindgen_ty_1, pgd) == 0x68);
const _: () = assert!(core::mem::offset_of!(bindings::mm_struct__bindgen_ty_1, mmap_lock) == 0x90);
const _: () = assert!(core::mem::offset_of!(bindings::mm_struct__bindgen_ty_1, mm_lock_seq) == 0xc8);
const _: () = assert!(core::mem::offset_of!(bindings::page, __bindgen_anon_1) == 8);
const _: () = assert!(core::mem::offset_of!(bindings::cpuinfo_x86, __bindgen_anon_3) == 0x30);

unsafe extern "C" {
    static mut zero_page_pfn: c_ulong;
}

/// Current-CPU preemption-count decrement and conditional schedule used by
/// upstream `rcu_read_unlock()`.  The exact oracle-local symbol is retained;
/// integrated kbuild/objcopy localization makes it local like the C static
/// inline emission.
///
/// # Safety
///
/// Must execute in kernel context where `%gs` names the current per-CPU area
/// and the current task holds the RCU read lock.
#[unsafe(naked)]
#[export_name = "__rcu_read_unlock"]
unsafe extern "C" fn rcu_read_unlock_exact() {
    core::arch::naked_asm!(
        "dec qword ptr gs:__preempt_count[rip]",
        "jne 1f",
        "call preempt_schedule_thunk",
        "1:",
        "ret",
    );
}

/// Load an externally mutable upstream scalar once.
#[inline(always)]
unsafe fn load_extern<T: Copy>(ptr: *const T) -> T {
    // SAFETY: caller supplies the valid extern object.
    unsafe { core::ptr::read_volatile(ptr) }
}

/// Current-task pointer exactly as x86's `current` percpu composition.
#[inline(always)]
unsafe fn current_task() -> *mut bindings::task_struct {
    let out: c_ulong;
    // SAFETY: kernel context has the current-task percpu variable at %gs.
    unsafe {
        core::arch::asm!(
            "movq %gs:const_current_task(%rip), {out}",
            out = out(reg) out,
            options(nostack, att_syntax),
        );
    }
    out as *mut bindings::task_struct
}

/// `test_ti_thread_flag()` for the embedded task/thread-info first word.
///
/// # Safety
///
/// `task` must be valid current task storage in the active layout.
#[inline(never)]
#[export_name = "test_ti_thread_flag.constprop.0"]
unsafe extern "C" fn test_ti_thread_flag_constprop(task: *const bindings::task_struct) -> c_int {
    // SAFETY: thread_info is the first task_struct member and flags is its
    // first machine word in this architecture configuration.
    let word = unsafe { core::ptr::read_volatile(task as *const c_ulong) };
    ((word >> TIF_ADDR32) & 1) as c_int
}

/// Runtime LA57 capability test.  The bit is immutable once paging is active;
/// x86's alternative patching in the oracle is a fixed-branch representation
/// of this same value.
#[inline(always)]
unsafe fn pgtable_l5_enabled() -> bool {
    let base = core::ptr::addr_of!(bindings::boot_cpu_data) as *const u8;
    let caps_off = core::mem::offset_of!(bindings::cpuinfo_x86, __bindgen_anon_3);
    // SAFETY: boot_cpu_data is valid static CPU-data storage; the capability
    // array union begins at the asserted active offset.
    let caps = unsafe { base.add(caps_off) as *const u32 };
    // SAFETY: NCAPINTS includes feature word 16 in this build.
    let word = unsafe { core::ptr::read_volatile(caps.add(X86_FEATURE_LA57_WORD)) };
    (word & (1 << X86_FEATURE_LA57_BIT)) != 0
}

#[inline(always)]
unsafe fn task_size_max() -> c_ulong {
    // SAFETY: capability value is read-only after boot paging selection.
    if unsafe { pgtable_l5_enabled() } {
        TASK_SIZE_MAX_L5
    } else {
        TASK_SIZE_MAX_L4
    }
}

/// x86-64 `TASK_SIZE`, including the TIF_ADDR32/personality composition.
#[inline(always)]
unsafe fn task_size() -> c_ulong {
    // SAFETY: kernel context always has a valid current task.
    let current = unsafe { current_task() };
    // SAFETY: current is valid task storage.
    let addr32 = unsafe { test_ti_thread_flag_constprop(current) } != 0;
    if addr32 {
        // SAFETY: current is valid task storage.
        if unsafe { (*current).personality } & ADDR_LIMIT_3GB != 0 {
            IA32_PAGE_OFFSET_3GB
        } else {
            IA32_PAGE_OFFSET_DEFAULT
        }
    } else {
        // SAFETY: forwarded capability contract.
        unsafe { task_size_max() }
    }
}

#[inline(always)]
unsafe fn init_mm_ptr() -> *mut bindings::mm_struct {
    core::ptr::addr_of_mut!(bindings::init_mm)
}

#[inline(always)]
unsafe fn pgdir_shift_active() -> u32 {
    // SAFETY: upstream runtime variable is valid after paging initialization.
    unsafe { load_extern(core::ptr::addr_of!(bindings::pgdir_shift)) }
}

#[inline(always)]
unsafe fn ptrs_per_p4d_active() -> c_ulong {
    // SAFETY: upstream runtime variable is valid after paging initialization.
    unsafe { load_extern(core::ptr::addr_of!(bindings::ptrs_per_p4d)) as u32 as c_ulong }
}

#[inline(always)]
unsafe fn page_offset_base_active() -> c_ulong {
    // SAFETY: upstream runtime variable is valid after memory initialization.
    unsafe { load_extern(core::ptr::addr_of!(bindings::page_offset_base)) }
}

#[inline(always)]
unsafe fn vmemmap_base_active() -> c_ulong {
    // SAFETY: upstream runtime variable is valid after sparsemem initialization.
    unsafe { load_extern(core::ptr::addr_of!(bindings::vmemmap_base)) }
}

#[inline(always)]
fn addr_end(addr: c_ulong, end: c_ulong, size: c_ulong) -> c_ulong {
    let boundary = addr.wrapping_add(size) & size.wrapping_neg();
    if boundary.wrapping_sub(1) < end.wrapping_sub(1) {
        boundary
    } else {
        end
    }
}

#[inline(always)]
unsafe fn pgd_addr_end(addr: c_ulong, end: c_ulong) -> c_ulong {
    // SAFETY: pgdir_shift is initialized before page-table walkers run.
    let shift = unsafe { pgdir_shift_active() };
    addr_end(addr, end, (1 as c_ulong).wrapping_shl(shift))
}

#[inline(always)]
unsafe fn pgd_index(addr: c_ulong) -> c_ulong {
    // SAFETY: pgdir_shift is initialized before walkers run.
    let shift = unsafe { pgdir_shift_active() };
    addr.wrapping_shr(shift) & (PTRS_PER_PGD - 1)
}

#[inline(always)]
fn p4d_addr_end(addr: c_ulong, end: c_ulong) -> c_ulong {
    addr_end(addr, end, P4D_SIZE)
}

#[inline(always)]
fn pud_addr_end(addr: c_ulong, end: c_ulong) -> c_ulong {
    addr_end(addr, end, PUD_SIZE)
}

#[inline(always)]
fn pmd_addr_end(addr: c_ulong, end: c_ulong) -> c_ulong {
    addr_end(addr, end, PMD_SIZE)
}

#[inline(always)]
unsafe fn p4d_index(addr: c_ulong) -> c_ulong {
    // SAFETY: ptrs_per_p4d is initialized before walkers run.
    let n = unsafe { ptrs_per_p4d_active() };
    (addr >> P4D_SHIFT) & n.wrapping_sub(1)
}

#[inline(always)]
fn pud_index(addr: c_ulong) -> c_ulong {
    (addr >> PUD_SHIFT) & (PTRS_PER_PUD - 1)
}

#[inline(always)]
fn pmd_index(addr: c_ulong) -> c_ulong {
    (addr >> PMD_SHIFT) & (PTRS_PER_PMD - 1)
}

#[inline(always)]
fn pte_index(addr: c_ulong) -> c_ulong {
    (addr >> PAGE_SHIFT) & (PTRS_PER_PTE - 1)
}

#[inline(always)]
unsafe fn pgd_none_val(val: c_ulong) -> bool {
    // SAFETY: forwarded capability contract.
    if !unsafe { pgtable_l5_enabled() } {
        return false;
    }
    val == 0
}

#[inline(always)]
fn pgd_flags(val: c_ulong) -> c_ulong {
    val & !PTE_PFN_MASK
}

#[inline(always)]
unsafe fn pgd_bad_val(val: c_ulong) -> bool {
    // SAFETY: forwarded capability contract.
    if !unsafe { pgtable_l5_enabled() } {
        return false;
    }
    (pgd_flags(val) & !PAGE_USER) != KERNPG_TABLE
}

#[inline(always)]
fn p4d_none_val(val: c_ulong) -> bool {
    (val & !PAGE_KNL_ERRATUM_MASK) == 0
}

#[inline(always)]
fn p4d_flags(val: c_ulong) -> c_ulong {
    val & !PTE_PFN_MASK
}

#[inline(always)]
fn p4d_bad_val(val: c_ulong) -> bool {
    (p4d_flags(val) & !(KERNPG_TABLE | PAGE_USER)) != 0
}

#[inline(always)]
fn pud_none_val(val: c_ulong) -> bool {
    (val & !PAGE_KNL_ERRATUM_MASK) == 0
}

#[inline(always)]
fn pmd_none_val(val: c_ulong) -> bool {
    (val & !PAGE_KNL_ERRATUM_MASK) == 0
}

#[inline(always)]
fn pte_none_val(val: c_ulong) -> bool {
    (val & !PAGE_KNL_ERRATUM_MASK) == 0
}

#[inline(always)]
fn pmd_pfn_mask(val: c_ulong) -> c_ulong {
    if val & PAGE_PSE != 0 {
        PHYSICAL_PMD_PAGE_MASK
    } else {
        PTE_PFN_MASK
    }
}

#[inline(always)]
fn pud_pfn_mask(val: c_ulong) -> c_ulong {
    if val & PAGE_PSE != 0 {
        PHYSICAL_PUD_PAGE_MASK
    } else {
        PTE_PFN_MASK
    }
}

#[inline(always)]
fn pmd_flags(val: c_ulong) -> c_ulong {
    val & !pmd_pfn_mask(val)
}

#[inline(always)]
fn pud_flags(val: c_ulong) -> c_ulong {
    val & !pud_pfn_mask(val)
}

#[inline(always)]
fn pmd_present_val(val: c_ulong) -> bool {
    pmd_flags(val) & (PAGE_PRESENT | PAGE_PROTNONE | PAGE_PSE) != 0
}

#[inline(always)]
fn pud_present_val(val: c_ulong) -> bool {
    pud_flags(val) & PAGE_PRESENT != 0
}

#[inline(always)]
fn pmd_leaf_val(val: c_ulong) -> bool {
    pmd_flags(val) & PAGE_PSE != 0
}

#[inline(always)]
fn pud_leaf_val(val: c_ulong) -> bool {
    val & PAGE_PSE != 0
}

#[inline(always)]
fn pte_present_val(val: c_ulong) -> bool {
    val & (PAGE_PRESENT | PAGE_PROTNONE) != 0
}

#[inline(always)]
fn pte_pfn_val(val: c_ulong) -> c_ulong {
    let invert = if val != 0 && val & PAGE_PRESENT == 0 {
        !0usize as c_ulong
    } else {
        0
    };
    ((val ^ invert) & PTE_PFN_MASK) >> PAGE_SHIFT
}

#[inline(always)]
fn ptep_get_val(pte: *const bindings::pte_t) -> c_ulong {
    // SAFETY: caller supplies a valid PTE entry word.
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*pte).pte)) }
}

#[inline(always)]
fn pmdp_get_val(pmd: *const bindings::pmd_t) -> c_ulong {
    // SAFETY: caller supplies a valid PMD entry word.
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*pmd).pmd)) }
}

#[inline(always)]
fn pudp_get_val(pud: *const bindings::pud_t) -> c_ulong {
    // SAFETY: caller supplies a valid PUD entry word.
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*pud).pud)) }
}

#[inline(always)]
unsafe fn va_from_phys(phys: c_ulong) -> c_ulong {
    // SAFETY: direct-map base is valid in the active execution environment.
    phys.wrapping_add(unsafe { page_offset_base_active() })
}

#[inline(always)]
unsafe fn pgd_page_vaddr(val: c_ulong) -> c_ulong {
    // SAFETY: forwarded direct-map contract.
    unsafe { va_from_phys(val & PTE_PFN_MASK) }
}

#[inline(always)]
unsafe fn pmd_page_vaddr(val: c_ulong) -> c_ulong {
    // SAFETY: forwarded direct-map contract.
    unsafe { va_from_phys(val & pmd_pfn_mask(val)) }
}

#[inline(always)]
unsafe fn pte_offset_kernel(pmd: *mut bindings::pmd_t, addr: c_ulong) -> *mut bindings::pte_t {
    // SAFETY: caller supplies a live PMD entry for addr.
    let val = unsafe { (*pmd).pmd };
    // SAFETY: table conversion and in-range index are upstream arithmetic.
    let base = unsafe { pmd_page_vaddr(val) } as *mut bindings::pte_t;
    // SAFETY: index is masked to the 512-entry table.
    unsafe { base.add(pte_index(addr) as usize) }
}

/// Exact oracle-local `p4d_offset()` helper.
///
/// # Safety
///
/// `pgd` must be the valid top-level entry for `addr`.
#[inline(never)]
#[export_name = "p4d_offset"]
unsafe extern "C" fn p4d_offset_exact(pgd: *mut bindings::pgd_t, addr: c_ulong) -> *mut bindings::p4d_t {
    // SAFETY: forwarded capability contract.
    if !unsafe { pgtable_l5_enabled() } {
        return pgd.cast::<bindings::p4d_t>();
    }
    // SAFETY: caller supplies a valid PGD entry.
    let val = unsafe { (*pgd).pgd };
    // SAFETY: table conversion and dynamic p4d index are upstream arithmetic.
    let base = unsafe { pgd_page_vaddr(val) } as *mut bindings::p4d_t;
    // SAFETY: index is masked by the runtime p4d population count.
    let index = unsafe { p4d_index(addr) } as usize;
    unsafe { base.add(index) }
}

#[inline(always)]
unsafe fn pud_offset(p4d: *mut bindings::p4d_t, addr: c_ulong) -> *mut bindings::pud_t {
    // SAFETY: caller supplies a valid P4D entry.
    let val = unsafe { (*p4d).p4d };
    // SAFETY: table conversion uses the p4d physical mask/direct map contract.
    let base = unsafe { va_from_phys(val & PTE_PFN_MASK) } as *mut bindings::pud_t;
    // SAFETY: index is masked to the 512-entry table.
    unsafe { base.add(pud_index(addr) as usize) }
}

#[inline(always)]
unsafe fn pmd_offset(pud: *mut bindings::pud_t, addr: c_ulong) -> *mut bindings::pmd_t {
    // SAFETY: caller supplies a valid PUD entry.
    let val = unsafe { (*pud).pud };
    // SAFETY: table conversion uses the entry-dependent pfn mask contract.
    let base = unsafe { va_from_phys(val & pud_pfn_mask(val)) } as *mut bindings::pmd_t;
    // SAFETY: index is masked to the 512-entry table.
    unsafe { base.add(pmd_index(addr) as usize) }
}

/// Exact oracle-local `pgd_none_or_clear_bad()` helper.
///
/// # Safety
///
/// `pgd` must be valid writable top-level entry storage.
#[inline(never)]
#[export_name = "pgd_none_or_clear_bad"]
unsafe extern "C" fn pgd_none_or_clear_bad_exact(pgd: *mut bindings::pgd_t) -> c_int {
    // SAFETY: caller supplies the valid entry.
    let val = unsafe { (*pgd).pgd };
    // SAFETY: forwarded runtime-folded architecture predicate.
    if unsafe { pgd_none_val(val) } {
        return 1;
    }
    // SAFETY: forwarded runtime-folded architecture predicate.
    if unsafe { pgd_bad_val(val) } {
        // SAFETY: extern upstream reporter consumes the valid entry pointer.
        unsafe { bindings::pgd_clear_bad(pgd) };
        return 1;
    }
    0
}

#[inline(always)]
unsafe fn p4d_none_or_clear_bad(p4d: *mut bindings::p4d_t) -> bool {
    // SAFETY: caller supplies the valid entry.
    let val = unsafe { (*p4d).p4d };
    if p4d_none_val(val) {
        return true;
    }
    if p4d_bad_val(val) {
        // SAFETY: extern upstream reporter consumes the valid entry pointer.
        unsafe { bindings::p4d_clear_bad(p4d) };
        return true;
    }
    false
}

#[inline(always)]
unsafe fn real_depth(depth: c_int) -> c_int {
    let mut depth = depth;
    if depth == 1 {
        // SAFETY: ptrs_per_p4d is initialized before walkers run.
        if unsafe { ptrs_per_p4d_active() } == 1 {
            depth = 0;
        }
    }
    depth
}

#[inline(always)]
fn pmd_trans_huge_active(_val: c_ulong) -> bool {
    // CONFIG_TRANSPARENT_HUGEPAGE is absent in the validated configuration.
    false
}

#[inline(always)]
fn pud_trans_huge_active(_val: c_ulong) -> bool {
    // CONFIG_HAVE_ARCH_TRANSPARENT_HUGEPAGE_PUD/TRANSPARENT_HUGEPAGE are absent.
    false
}

/// Upstream `pte_unmap()` in the active non-HIGHPTE composition: only the
/// RCU read-side critical section opened by pte_offset_map* is closed.
#[inline(always)]
unsafe fn pte_unmap() {
    // SAFETY: caller is inside the matching pte_offset_map RCU section.
    unsafe { rcu_read_unlock_exact() }
}

/// Upstream `pte_unmap_unlock()` in the active composition.
#[inline(always)]
unsafe fn pte_unmap_unlock(ptl: *mut bindings::spinlock_t) {
    // SAFETY: ptl is the lock acquired by pte_offset_map_lock; the extern
    // unlock includes the spinlock-side preempt_enable in this configuration.
    unsafe { bindings::_raw_spin_unlock(ptl.cast::<bindings::raw_spinlock_t>()) };
    // SAFETY: closes the matching pte_offset_map RCU section.
    unsafe { pte_unmap() };
}

/// Exact oracle-local `walk_pte_range_inner()`.
///
/// # Safety
///
/// `pte` must name the first entry in the locked/mapped PTE range and `walk`
/// must satisfy the upstream callback contract.
#[inline(never)]
#[export_name = "walk_pte_range_inner"]
unsafe extern "C" fn walk_pte_range_inner_exact(
    mut pte: *mut bindings::pte_t,
    mut addr: c_ulong,
    end: c_ulong,
    walk: *mut MmWalk,
) -> c_int {
    loop {
        // SAFETY: walk and its ops object are valid under the caller contract.
        let ops = unsafe { (*walk).ops };
        // SAFETY: ops is valid callback storage.
        let install = unsafe { (*ops).install_pte };
        let entry_val = ptep_get_val(pte);
        let err: c_int = if install.is_some() && pte_none_val(entry_val) {
            // Upstream declares new_pte without initializing it; successful
            // install_pte callbacks are responsible for publishing the whole
            // entry before set_pte_at consumes it.
            let mut new_pte = core::mem::MaybeUninit::<bindings::pte_t>::uninit();
            let new_pte_ptr = new_pte.as_mut_ptr();
            // SAFETY: install was checked non-null; arguments are the exact
            // upstream install callback contract.
            let install_err = unsafe {
                install.unwrap_unchecked()(
                    addr,
                    addr.wrapping_add(PAGE_SIZE),
                    new_pte_ptr,
                    walk,
                )
            };
            if install_err == 0 {
                // SAFETY: the successful install callback contract publishes
                // the complete PTE entry; pte is valid locked entry storage
                // and set_pte_at is a single ordinary machine-word store here.
                unsafe { (*pte).pte = (*new_pte_ptr).pte };
                // x86 update_mmu_cache() is empty and the no_vma WARN is
                // compiled out in the validated configuration.
            }
            install_err
        } else {
            // SAFETY: upstream deliberately performs the indirect callback;
            // valid walk configurations provide pte_entry whenever an existing
            // non-installed PTE can be reached.
            let cb = unsafe { (*ops).pte_entry.unwrap_unchecked() };
            // SAFETY: callback ABI and argument order are upstream exact.
            unsafe {
                cb(
                    pte.cast::<c_void>(),
                    addr,
                    addr.wrapping_add(PAGE_SIZE),
                    walk,
                )
            }
        };
        if err != 0 {
            return err;
        }
        if addr >= end.wrapping_sub(PAGE_SIZE) {
            return err;
        }
        addr = addr.wrapping_add(PAGE_SIZE);
        // SAFETY: successive entries in the same mapped PTE page are walked.
        pte = unsafe { pte.add(1) };
    }
}

/// Upstream walk_pte_range(), including kernel/user no_vma mapping selection
/// and the locked VMA path.
#[inline(always)]
unsafe fn walk_pte_range(
    pmd: *mut bindings::pmd_t,
    addr: c_ulong,
    end: c_ulong,
    walk: *mut MmWalk,
) -> c_int {
    let pte: *mut bindings::pte_t;
    let mut err: c_int = 0;

    // SAFETY: walk is valid storage.
    if unsafe { (*walk).no_vma } {
        // SAFETY: walk/mm are valid storage in the caller contract.
        let mm = unsafe { (*walk).mm };
        // SAFETY: current/task-size composition is the architecture contract.
        let task_size_before = unsafe { task_size() };
        // SAFETY: init_mm is valid static storage.
        let kernel_mapping = mm == unsafe { init_mm_ptr() } || addr >= task_size_before;
        if kernel_mapping {
            // SAFETY: pmd names the kernel entry being walked.
            pte = unsafe { pte_offset_kernel(pmd, addr) };
        } else {
            // SAFETY: pmd/address are valid; NULL pmdvalp is upstream's
            // pte_offset_map() macro composition.
            pte = unsafe { bindings::__pte_offset_map(pmd, addr, core::ptr::null_mut()) };
        }
        if !pte.is_null() {
            // SAFETY: pte is mapped for the range by the branch above.
            err = unsafe { walk_pte_range_inner_exact(pte, addr, end, walk) };
            // Upstream deliberately re-evaluates walk->mm and TASK_SIZE after
            // the opaque callback sequence rather than caching the mapping
            // selection made before it.
            // SAFETY: walk is valid storage and current remains valid.
            let mm_after = unsafe { (*walk).mm };
            // SAFETY: current/task-size composition is the architecture contract.
            let task_size_after = unsafe { task_size() };
            // SAFETY: init_mm is valid static storage.
            if mm_after != unsafe { init_mm_ptr() } && addr < task_size_after {
                // SAFETY: pte_offset_map opened the matching RCU section.
                unsafe { pte_unmap() };
            }
        }
    } else {
        let mut ptl: *mut bindings::spinlock_t = core::ptr::null_mut();
        // SAFETY: mm/pmd/address satisfy the upstream locked mapping contract.
        pte = unsafe { bindings::pte_offset_map_lock((*walk).mm, pmd, addr, &mut ptl) };
        if !pte.is_null() {
            // SAFETY: pte is locked/mapped by pte_offset_map_lock.
            err = unsafe { walk_pte_range_inner_exact(pte, addr, end, walk) };
            // SAFETY: ptl accompanies the successful pte_offset_map_lock.
            unsafe { pte_unmap_unlock(ptl) };
        }
    }
    if pte.is_null() {
        // SAFETY: walk is valid storage.
        unsafe { (*walk).action = ACTION_AGAIN };
    }
    err
}

/// Upstream walk_pmd_range() with exact ACTION_AGAIN/retry control flow.
#[inline(always)]
unsafe fn walk_pmd_range(
    pud: *mut bindings::pud_t,
    mut addr: c_ulong,
    end: c_ulong,
    walk: *mut MmWalk,
) -> c_int {
    // SAFETY: caller supplies valid PUD storage.
    let pudval = pudp_get_val(pud);
    // SAFETY: ops pointer is valid under the walk contract.
    let ops = unsafe { (*walk).ops };
    // SAFETY: ops is valid callback storage.
    let has_handler = unsafe { (*ops).pte_entry.is_some() };
    // SAFETY: ops is valid callback storage.
    let has_install = unsafe { (*ops).install_pte.is_some() };
    let mut err: c_int = 0;
    // SAFETY: runtime folding variable is initialized.
    let depth = unsafe { real_depth(3) };

    if !pud_present_val(pudval) || pud_leaf_val(pudval) {
        // SAFETY: walk is valid storage.
        unsafe { (*walk).action = ACTION_AGAIN };
        return 0;
    }

    // SAFETY: valid table entries remain pinned by the upper-level walk.
    let mut pmd = unsafe { pmd_offset(pud, addr) };
    'pmd_entries: loop {
        let mut next: c_ulong;
        'pmd_again: loop {
            // SAFETY: walk is valid storage.
            unsafe { (*walk).action = ACTION_SUBTREE };
            next = pmd_addr_end(addr, end);
            // SAFETY: pmd is valid entry storage for this iteration.
            let pmdval_now = unsafe { (*pmd).pmd };
            if pmd_none_val(pmdval_now) {
                if has_install {
                    // SAFETY: mm/pmd satisfy the upstream allocator contract.
                    err = unsafe { bindings::__pte_alloc((*walk).mm, pmd) };
                } else if let Some(hole) = unsafe { (*ops).pte_hole } {
                    // SAFETY: callback ABI and depth are upstream exact.
                    err = unsafe { hole(addr, next, depth, walk) };
                }
                if err != 0 {
                    break 'pmd_entries;
                }
                if !has_install {
                    break 'pmd_again;
                }
            }

            if let Some(cb) = unsafe { (*ops).pmd_entry } {
                // SAFETY: callback ABI and argument order are upstream exact.
                err = unsafe { cb(pmd.cast::<c_void>(), addr, next, walk) };
                if err != 0 {
                    break 'pmd_entries;
                }
            }

            // SAFETY: walk is valid storage.
            match unsafe { (*walk).action } {
                ACTION_AGAIN => continue 'pmd_again,
                ACTION_CONTINUE => break 'pmd_again,
                _ => {}
            }

            if !has_handler {
                if !has_install {
                    break 'pmd_again;
                }
                // SAFETY: pmd remains valid entry storage.
                let present = pmd_present_val(unsafe { (*pmd).pmd });
                if present && pmd_trans_huge_active(unsafe { (*pmd).pmd }) {
                    break 'pmd_again;
                }
            }

            // SAFETY: walk is valid storage.
            if unsafe { !(*walk).vma.is_null() } {
                // split_huge_pmd() is empty with THP disabled.
            } else {
                // SAFETY: pmd remains valid entry storage.
                let val = unsafe { (*pmd).pmd };
                if pmd_leaf_val(val) || !pmd_present_val(val) {
                    break 'pmd_again;
                }
            }

            // SAFETY: pmd is the valid entry for the PTE-level descent.
            err = unsafe { walk_pte_range(pmd, addr, next, walk) };
            if err != 0 {
                break 'pmd_entries;
            }
            // SAFETY: walk is valid storage.
            if unsafe { (*walk).action } == ACTION_AGAIN {
                continue 'pmd_again;
            }
            break 'pmd_again;
        }

        // SAFETY: adjacent entries in the same PMD table page are valid while
        // the enclosing upper table remains pinned.
        pmd = unsafe { pmd.add(1) };
        addr = next;
        if addr == end {
            break;
        }
    }
    err
}

/// Upstream walk_pud_range() with exact ACTION_AGAIN/retry control flow.
#[inline(always)]
unsafe fn walk_pud_range(
    p4d: *mut bindings::p4d_t,
    mut addr: c_ulong,
    end: c_ulong,
    walk: *mut MmWalk,
) -> c_int {
    // SAFETY: ops pointer is valid under the walk contract.
    let ops = unsafe { (*walk).ops };
    // SAFETY: ops is valid callback storage.
    let has_handler = unsafe { (*ops).pmd_entry.is_some() || (*ops).pte_entry.is_some() };
    // SAFETY: ops is valid callback storage.
    let has_install = unsafe { (*ops).install_pte.is_some() };
    let mut err: c_int = 0;
    // SAFETY: runtime folding variable is initialized.
    let depth = unsafe { real_depth(2) };

    // SAFETY: valid table entries remain pinned by the upper-level walk.
    let mut pud = unsafe { pud_offset(p4d, addr) };
    'pud_entries: loop {
        let mut next: c_ulong;
        'pud_again: loop {
            // SAFETY: walk is valid storage.
            unsafe { (*walk).action = ACTION_SUBTREE };
            next = pud_addr_end(addr, end);
            // SAFETY: pud is valid entry storage for this iteration.
            let pudval_now = unsafe { (*pud).pud };
            if pud_none_val(pudval_now) {
                if has_install {
                    // SAFETY: mm/pud/address satisfy the upstream allocator contract.
                    err = unsafe { bindings::__pmd_alloc((*walk).mm, pud, addr) };
                } else if let Some(hole) = unsafe { (*ops).pte_hole } {
                    // SAFETY: callback ABI and depth are upstream exact.
                    err = unsafe { hole(addr, next, depth, walk) };
                }
                if err != 0 {
                    break 'pud_entries;
                }
                if !has_install {
                    break 'pud_again;
                }
            }

            if let Some(cb) = unsafe { (*ops).pud_entry } {
                // SAFETY: callback ABI and argument order are upstream exact.
                err = unsafe { cb(pud.cast::<c_void>(), addr, next, walk) };
                if err != 0 {
                    break 'pud_entries;
                }
            }

            // SAFETY: walk is valid storage.
            match unsafe { (*walk).action } {
                ACTION_AGAIN => continue 'pud_again,
                ACTION_CONTINUE => break 'pud_again,
                _ => {}
            }

            if !has_handler {
                if !has_install {
                    break 'pud_again;
                }
                // SAFETY: pud remains valid entry storage.
                let val = unsafe { (*pud).pud };
                if pud_present_val(val) && pud_trans_huge_active(val) {
                    break 'pud_again;
                }
            }

            // SAFETY: walk is valid storage.
            if unsafe { !(*walk).vma.is_null() } {
                // split_huge_pud() is empty with THP disabled.
            } else {
                // SAFETY: pud remains valid entry storage.
                let val = unsafe { (*pud).pud };
                if pud_leaf_val(val) || !pud_present_val(val) {
                    break 'pud_again;
                }
            }

            // SAFETY: pud is the valid entry for the PMD-level descent.
            err = unsafe { walk_pmd_range(pud, addr, next, walk) };
            if err != 0 {
                break 'pud_entries;
            }
            // SAFETY: walk is valid storage.
            if unsafe { (*walk).action } == ACTION_AGAIN {
                continue 'pud_again;
            }
            break 'pud_again;
        }

        // SAFETY: adjacent entries in the same PUD table page are valid while
        // the enclosing upper table remains pinned.
        pud = unsafe { pud.add(1) };
        addr = next;
        if addr == end {
            break;
        }
    }
    err
}

/// Upstream walk_p4d_range().
#[inline(always)]
unsafe fn walk_p4d_range(
    pgd: *mut bindings::pgd_t,
    mut addr: c_ulong,
    end: c_ulong,
    walk: *mut MmWalk,
) -> c_int {
    // SAFETY: ops pointer is valid under the walk contract.
    let ops = unsafe { (*walk).ops };
    // SAFETY: ops is valid callback storage.
    let has_handler = unsafe {
        (*ops).pud_entry.is_some() || (*ops).pmd_entry.is_some() || (*ops).pte_entry.is_some()
    };
    // SAFETY: ops is valid callback storage.
    let has_install = unsafe { (*ops).install_pte.is_some() };
    let mut err: c_int = 0;
    // SAFETY: runtime folding variable is initialized.
    let depth = unsafe { real_depth(1) };

    // SAFETY: pgd is valid top-level storage for addr.
    let mut p4d = unsafe { p4d_offset_exact(pgd, addr) };
    loop {
        let next = p4d_addr_end(addr, end);
        // SAFETY: p4d is valid writable entry storage.
        if unsafe { p4d_none_or_clear_bad(p4d) } {
            if has_install {
                // SAFETY: mm/p4d/address satisfy the upstream allocator contract.
                err = unsafe { bindings::__pud_alloc((*walk).mm, p4d, addr) };
            } else if let Some(hole) = unsafe { (*ops).pte_hole } {
                // SAFETY: callback ABI and folded depth are upstream exact.
                err = unsafe { hole(addr, next, depth, walk) };
            }
            if err != 0 {
                break;
            }
            if !has_install {
                // Advance to the next p4d entry.
                // SAFETY: adjacent entries in the same table remain valid.
                p4d = unsafe { p4d.add(1) };
                addr = next;
                if addr == end {
                    break;
                }
                continue;
            }
        }
        if let Some(cb) = unsafe { (*ops).p4d_entry } {
            // SAFETY: callback ABI and argument order are upstream exact.
            err = unsafe { cb(p4d.cast::<c_void>(), addr, next, walk) };
            if err != 0 {
                break;
            }
        }
        if has_handler || has_install {
            // SAFETY: p4d is valid for the PUD-level descent.
            err = unsafe { walk_pud_range(p4d, addr, next, walk) };
        }
        if err != 0 {
            break;
        }
        // SAFETY: adjacent entries in the same table remain valid.
        p4d = unsafe { p4d.add(1) };
        addr = next;
        if addr == end {
            break;
        }
    }
    err
}

/// Exact oracle-local `walk_pgd_range()`.
///
/// # Safety
///
/// `walk` must satisfy the upstream mm_walk contract for `[addr,end)`.
#[inline(never)]
#[export_name = "walk_pgd_range"]
unsafe extern "C" fn walk_pgd_range_exact(
    mut addr: c_ulong,
    end: c_ulong,
    walk: *mut MmWalk,
) -> c_int {
    // SAFETY: walk/ops are valid under the caller contract.
    let ops = unsafe { (*walk).ops };
    // SAFETY: ops is valid callback storage.
    let has_handler = unsafe {
        (*ops).p4d_entry.is_some()
            || (*ops).pud_entry.is_some()
            || (*ops).pmd_entry.is_some()
            || (*ops).pte_entry.is_some()
    };
    // SAFETY: ops is valid callback storage.
    let has_install = unsafe { (*ops).install_pte.is_some() };
    let mut err: c_int = 0;

    // SAFETY: either walk->pgd is valid explicit storage or mm->pgd is valid.
    let mut pgd = unsafe {
        let index = pgd_index(addr) as usize;
        if !(*walk).pgd.is_null() {
            (*walk).pgd.add(index)
        } else {
            (*(*walk).mm).__bindgen_anon_1.pgd.add(index)
        }
    };

    loop {
        // SAFETY: runtime pgdir shift is initialized.
        let next = unsafe { pgd_addr_end(addr, end) };
        // SAFETY: pgd is valid writable entry storage.
        if unsafe { pgd_none_or_clear_bad_exact(pgd) != 0 } {
            if has_install {
                // SAFETY: mm/pgd/address satisfy the upstream allocator contract.
                err = unsafe { bindings::__p4d_alloc((*walk).mm, pgd, addr) };
            } else if let Some(hole) = unsafe { (*ops).pte_hole } {
                // SAFETY: callback ABI and PGD depth are upstream exact.
                err = unsafe { hole(addr, next, 0, walk) };
            }
            if err != 0 {
                break;
            }
            if !has_install {
                // SAFETY: adjacent entries in the top-level table remain valid.
                pgd = unsafe { pgd.add(1) };
                addr = next;
                if addr == end {
                    break;
                }
                continue;
            }
        }
        if let Some(cb) = unsafe { (*ops).pgd_entry } {
            // SAFETY: callback ABI and argument order are upstream exact.
            err = unsafe { cb(pgd.cast::<c_void>(), addr, next, walk) };
            if err != 0 {
                break;
            }
        }
        if has_handler || has_install {
            // SAFETY: pgd is valid for the p4d-level descent.
            err = unsafe { walk_p4d_range(pgd, addr, next, walk) };
        }
        if err != 0 {
            break;
        }
        // SAFETY: adjacent entries in the top-level table remain valid.
        pgd = unsafe { pgd.add(1) };
        addr = next;
        if addr == end {
            break;
        }
    }
    err
}

#[inline(always)]
unsafe fn vma_start_addr(vma: *const bindings::vm_area_struct) -> c_ulong {
    // SAFETY: valid VMA storage is the caller contract.
    unsafe { (*vma).__bindgen_anon_1.__bindgen_anon_1.vm_start }
}

#[inline(always)]
unsafe fn vma_end_addr(vma: *const bindings::vm_area_struct) -> c_ulong {
    // SAFETY: valid VMA storage is the caller contract.
    unsafe { (*vma).__bindgen_anon_1.__bindgen_anon_1.vm_end }
}

#[inline(always)]
unsafe fn vma_flags_val(vma: *const bindings::vm_area_struct) -> c_ulong {
    // SAFETY: valid VMA storage is the caller contract; the union word is the
    // upstream vm_flags machine representation.
    unsafe { (*vma).__bindgen_anon_2.vm_flags }
}

/// Volatile rwsem-count evaluation retained from compiled-out mmap assert
/// macros.  Lockdep/WARN output is absent in this configuration.
#[inline(always)]
unsafe fn mmap_assert_eval(mm: *const bindings::mm_struct) {
    // SAFETY: valid mm storage is the caller contract; reading the first
    // rw_semaphore word is the exact lock-state expression evaluation.
    let sem = unsafe { core::ptr::addr_of!((*mm).__bindgen_anon_1.mmap_lock) };
    let _ = unsafe { core::ptr::read_volatile(sem as *const c_ulong) };
}

#[inline(always)]
unsafe fn mmap_assert_locked_eval(mm: *const bindings::mm_struct) {
    // SAFETY: forwarded mm contract.
    unsafe { mmap_assert_eval(mm) }
}

#[inline(always)]
unsafe fn mmap_assert_write_locked_eval(mm: *const bindings::mm_struct) {
    // SAFETY: forwarded mm contract.
    unsafe { mmap_assert_eval(mm) }
}

/// Upstream vma_start_write() in the active PER_VMA_LOCK configuration.
#[inline(always)]
unsafe fn vma_start_write(vma: *mut bindings::vm_area_struct) {
    // SAFETY: valid VMA storage supplies valid vm_mm storage.
    let mm = unsafe { (*vma).vm_mm };
    // SAFETY: mmap write-lock assertion expression is evaluated exactly.
    unsafe { mmap_assert_write_locked_eval(mm) };
    // SAFETY: valid mm storage in the active layout.
    let seq = unsafe { (*mm).__bindgen_anon_1.mm_lock_seq.sequence };
    // SAFETY: valid VMA storage in the active layout.
    if unsafe { (*vma).vm_lock_seq } == seq {
        return;
    }
    // SAFETY: upstream extern slow path receives the valid VMA and the exact
    // TASK_UNINTERRUPTIBLE state used by vma_start_write().
    let _ = unsafe { bindings::__vma_start_write(vma, TASK_UNINTERRUPTIBLE) };
}

/// Compiled-out vma_assert_locked() retains its volatile refcount expression
/// in the non-lockdep, non-debug configuration.
#[inline(always)]
unsafe fn vma_assert_locked_eval(vma: *const bindings::vm_area_struct) {
    // SAFETY: valid VMA storage is the caller contract.
    let refs = unsafe { core::ptr::addr_of!((*vma).vm_refcnt.refs.counter) };
    let _ = unsafe { core::ptr::read_volatile(refs) };
}

/// Exact oracle-local process_vma_walk_lock().
///
/// # Safety
///
/// `vma` must be valid and the caller must satisfy the walk_lock contract.
#[inline(never)]
#[export_name = "process_vma_walk_lock"]
unsafe extern "C" fn process_vma_walk_lock_exact(
    vma: *mut bindings::vm_area_struct,
    walk_lock: c_int,
) {
    match walk_lock {
        PGWALK_WRLOCK => {
            // SAFETY: forwarded valid VMA contract.
            unsafe { vma_start_write(vma) };
        }
        PGWALK_VMA_RDLOCK_VERIFY => {
            // SAFETY: forwarded valid VMA contract.
            unsafe { vma_assert_locked_eval(vma) };
        }
        // PGWALK_WRLOCK_VERIFY's debug-only assertion is completely evaporated
        // here; PGWALK_RDLOCK is handled by process_mm_walk_lock().
        _ => {}
    }
}

/// Upstream process_mm_walk_lock() assertion composition.
#[inline(always)]
unsafe fn process_mm_walk_lock(mm: *mut bindings::mm_struct, walk_lock: c_int) {
    if walk_lock == PGWALK_RDLOCK {
        // SAFETY: forwarded mm contract.
        unsafe { mmap_assert_locked_eval(mm) };
    } else if walk_lock != PGWALK_VMA_RDLOCK_VERIFY {
        // SAFETY: forwarded mm contract.
        unsafe { mmap_assert_write_locked_eval(mm) };
    }
}

/// Exact oracle-local walk_page_test().
///
/// # Safety
///
/// `walk` must be valid mm_walk storage with a non-null VMA in the upstream
/// non-test_walk fallback path.
#[inline(never)]
#[export_name = "walk_page_test"]
unsafe extern "C" fn walk_page_test_exact(
    start: c_ulong,
    end: c_ulong,
    walk: *mut MmWalk,
) -> c_int {
    // SAFETY: walk/ops are valid under the caller contract.
    let ops = unsafe { (*walk).ops };
    if let Some(test) = unsafe { (*ops).test_walk } {
        // SAFETY: callback ABI and argument order are upstream exact.
        return unsafe { test(start, end, walk) };
    }

    // SAFETY: walk/vma are valid in the upstream fallback path.
    let vma = unsafe { (*walk).vma };
    // SAFETY: vma is valid storage.
    if unsafe { vma_flags_val(vma) } & VM_PFNMAP != 0 {
        let mut err: c_int = 1;
        if let Some(hole) = unsafe { (*ops).pte_hole } {
            // SAFETY: callback ABI and unknown depth -1 are upstream exact.
            err = unsafe { hole(start, end, -1, walk) };
        }
        return if err != 0 { err } else { 1 };
    }
    0
}

/// Exact oracle-local __walk_page_range().
///
/// # Safety
///
/// `walk` must satisfy the upstream mm_walk contract for `[start,end)`.
#[inline(never)]
#[export_name = "__walk_page_range"]
unsafe extern "C" fn walk_page_range_impl(
    start: c_ulong,
    end: c_ulong,
    walk: *mut MmWalk,
) -> c_int {
    let mut err: c_int = 0;
    // CONFIG_HUGETLB_PAGE is absent, so is_vm_hugetlb_page() is false even
    // though the source-level branch shape is retained here.
    let is_hugetlb = false;
    // SAFETY: walk/ops are valid under the caller contract.
    let ops = unsafe { (*walk).ops };

    // SAFETY: ops is valid callback storage.
    if unsafe { (*ops).install_pte.is_some() } && is_hugetlb {
        return -EINVAL;
    }

    if let Some(pre) = unsafe { (*ops).pre_vma } {
        // SAFETY: callback ABI and argument order are upstream exact.
        err = unsafe { pre(start, end, walk) };
        if err != 0 {
            return err;
        }
    }

    if is_hugetlb {
        // The no-hugetlb fallback walk_hugetlb_range() returns zero.  This
        // branch is compile-time dead in the validated configuration.
    } else {
        // SAFETY: forwarded valid walk contract.
        err = unsafe { walk_pgd_range_exact(start, end, walk) };
    }

    if let Some(post) = unsafe { (*ops).post_vma } {
        // SAFETY: upstream invokes post_vma unconditionally after the walk
        // attempt once pre_vma succeeded; it cannot affect the return value.
        unsafe { post(walk) };
    }
    err
}

/// Upstream check_ops_safe(): install_pte is internal-only.
#[inline(always)]
unsafe fn check_ops_safe(ops: *const MmWalkOps) -> bool {
    // SAFETY: ops is valid callback storage in every public entry contract.
    unsafe { (*ops).install_pte.is_none() }
}

/// Upstream walk_page_range_mm_unsafe().
///
/// # Safety
///
/// The caller must satisfy the unsafe internal mm walk locking contract.
#[export_name = "walk_page_range_mm_unsafe"]
unsafe extern "C" fn walk_page_range_mm_unsafe_impl(
    mm: *mut bindings::mm_struct,
    mut start: c_ulong,
    end: c_ulong,
    ops: *const MmWalkOps,
    private: *mut c_void,
) -> c_int {
    let mut err: c_int = 0;
    let mut walk = MmWalk {
        ops,
        mm,
        pgd: core::ptr::null_mut(),
        vma: core::ptr::null_mut(),
        action: ACTION_SUBTREE,
        no_vma: false,
        private,
    };

    if start >= end {
        return -EINVAL;
    }
    if walk.mm.is_null() {
        return -EINVAL;
    }

    // SAFETY: valid mm and upstream lock mode are caller contract.
    unsafe { process_mm_walk_lock(walk.mm, (*ops).walk_lock) };

    // SAFETY: find_vma consumes valid mm storage.
    let mut vma = unsafe { bindings::find_vma(walk.mm, start) };
    loop {
        let next: c_ulong;
        if vma.is_null() {
            walk.vma = core::ptr::null_mut();
            next = end;
            if let Some(hole) = unsafe { (*ops).pte_hole } {
                // SAFETY: callback ABI and unknown depth -1 are upstream exact.
                err = unsafe { hole(start, next, -1, &mut walk) };
            }
        } else {
            // SAFETY: vma returned by find_vma is valid while locked.
            let vma_start = unsafe { vma_start_addr(vma) };
            if start < vma_start {
                walk.vma = core::ptr::null_mut();
                next = end.min(vma_start);
                if let Some(hole) = unsafe { (*ops).pte_hole } {
                    // SAFETY: callback ABI and unknown depth -1 are exact.
                    err = unsafe { hole(start, next, -1, &mut walk) };
                }
            } else {
                // SAFETY: vma/mm are valid under the locking contract.
                unsafe { process_vma_walk_lock_exact(vma, (*ops).walk_lock) };
                walk.vma = vma;
                // SAFETY: vma is valid storage.
                let vma_end = unsafe { vma_end_addr(vma) };
                next = end.min(vma_end);
                // SAFETY: upstream prefetches the next VMA at this point.
                vma = unsafe { bindings::find_vma(mm, vma_end) };

                // SAFETY: walk is valid initialized storage.
                err = unsafe { walk_page_test_exact(start, next, &mut walk) };
                if err > 0 {
                    err = 0;
                } else if err < 0 {
                    break;
                } else {
                    // SAFETY: walk is valid initialized storage.
                    err = unsafe { walk_page_range_impl(start, next, &mut walk) };
                }
            }
        }
        if err != 0 {
            break;
        }
        start = next;
        if start >= end {
            break;
        }
    }
    err
}

/// Upstream public walk_page_range().
///
/// # Safety
///
/// The caller must hold the locks required by the upstream API.
#[export_name = "walk_page_range"]
unsafe extern "C" fn walk_page_range_export(
    mm: *mut bindings::mm_struct,
    start: c_ulong,
    end: c_ulong,
    ops: *const MmWalkOps,
    private: *mut c_void,
) -> c_int {
    // SAFETY: ops is valid callback storage.
    if !unsafe { check_ops_safe(ops) } {
        return -EINVAL;
    }
    // SAFETY: forwarded upstream contract.
    unsafe { walk_page_range_mm_unsafe_impl(mm, start, end, ops, private) }
}

/// Upstream walk_kernel_page_table_range_lockless().
///
/// # Safety
///
/// Caller guarantees exclusive access over the kernel range as upstream.
#[export_name = "walk_kernel_page_table_range_lockless"]
unsafe extern "C" fn walk_kernel_page_table_range_lockless_export(
    start: c_ulong,
    end: c_ulong,
    ops: *const MmWalkOps,
    pgd: *mut bindings::pgd_t,
    private: *mut c_void,
) -> c_int {
    let mut walk = MmWalk {
        ops,
        // SAFETY: init_mm is valid static storage.
        mm: unsafe { init_mm_ptr() },
        pgd,
        vma: core::ptr::null_mut(),
        action: ACTION_SUBTREE,
        no_vma: true,
        private,
    };
    if start >= end {
        return -EINVAL;
    }
    // SAFETY: ops is valid callback storage.
    if !unsafe { check_ops_safe(ops) } {
        return -EINVAL;
    }
    // SAFETY: walk is initialized for a no_vma kernel table walk.
    unsafe { walk_pgd_range_exact(start, end, &mut walk) }
}

/// Upstream walk_kernel_page_table_range().
///
/// # Safety
///
/// Caller satisfies the upstream kernel-table locking contract.
#[export_name = "walk_kernel_page_table_range"]
unsafe extern "C" fn walk_kernel_page_table_range_export(
    start: c_ulong,
    end: c_ulong,
    ops: *const MmWalkOps,
    pgd: *mut bindings::pgd_t,
    private: *mut c_void,
) -> c_int {
    // SAFETY: init_mm is valid static storage; the compiled-out assertion
    // still evaluates its lock word.
    unsafe { mmap_assert_locked_eval(init_mm_ptr()) };
    // SAFETY: forwarded upstream contract.
    unsafe { walk_kernel_page_table_range_lockless_export(start, end, ops, pgd, private) }
}

/// Upstream walk_page_range_debug().
///
/// # Safety
///
/// Debug-only upstream callers hold the required mmap write locks.
#[export_name = "walk_page_range_debug"]
unsafe extern "C" fn walk_page_range_debug_export(
    mm: *mut bindings::mm_struct,
    start: c_ulong,
    end: c_ulong,
    ops: *const MmWalkOps,
    pgd: *mut bindings::pgd_t,
    private: *mut c_void,
) -> c_int {
    let mut walk = MmWalk {
        ops,
        mm,
        pgd,
        vma: core::ptr::null_mut(),
        action: ACTION_SUBTREE,
        no_vma: true,
        private,
    };
    // SAFETY: both assertions receive valid mm objects; compiled-out WARN
    // forms retain only their volatile lock-word evaluations.
    unsafe { mmap_assert_write_locked_eval(mm) };
    // SAFETY: init_mm is valid static storage.
    unsafe { mmap_assert_write_locked_eval(init_mm_ptr()) };
    if start >= end {
        return -EINVAL;
    }
    // SAFETY: ops is valid callback storage.
    if !unsafe { check_ops_safe(ops) } {
        return -EINVAL;
    }
    // SAFETY: walk is initialized for a no_vma debug table walk.
    unsafe { walk_pgd_range_exact(start, end, &mut walk) }
}

/// Upstream walk_page_range_vma_unsafe().
///
/// # Safety
///
/// Caller satisfies the internal walk locking contract.
#[export_name = "walk_page_range_vma_unsafe"]
unsafe extern "C" fn walk_page_range_vma_unsafe_impl(
    vma: *mut bindings::vm_area_struct,
    start: c_ulong,
    end: c_ulong,
    ops: *const MmWalkOps,
    private: *mut c_void,
) -> c_int {
    // SAFETY: vma is valid storage in the caller contract.
    let mm = unsafe { (*vma).vm_mm };
    let mut walk = MmWalk {
        ops,
        mm,
        pgd: core::ptr::null_mut(),
        vma,
        action: ACTION_SUBTREE,
        no_vma: false,
        private,
    };
    if start >= end || walk.mm.is_null() {
        return -EINVAL;
    }
    // SAFETY: vma is valid storage.
    if start < unsafe { vma_start_addr(vma) } || end > unsafe { vma_end_addr(vma) } {
        return -EINVAL;
    }
    // SAFETY: valid mm/vma and lock mode are caller contract.
    unsafe { process_mm_walk_lock(walk.mm, (*ops).walk_lock) };
    // SAFETY: valid VMA and lock mode are caller contract.
    unsafe { process_vma_walk_lock_exact(vma, (*ops).walk_lock) };
    // SAFETY: walk is initialized for the exact VMA range.
    unsafe { walk_page_range_impl(start, end, &mut walk) }
}

/// Upstream walk_page_range_vma().
///
/// # Safety
///
/// Caller satisfies the upstream VMA walk locking contract.
#[export_name = "walk_page_range_vma"]
unsafe extern "C" fn walk_page_range_vma_export(
    vma: *mut bindings::vm_area_struct,
    start: c_ulong,
    end: c_ulong,
    ops: *const MmWalkOps,
    private: *mut c_void,
) -> c_int {
    // SAFETY: ops is valid callback storage.
    if !unsafe { check_ops_safe(ops) } {
        return -EINVAL;
    }
    // SAFETY: forwarded upstream contract.
    unsafe { walk_page_range_vma_unsafe_impl(vma, start, end, ops, private) }
}

/// Upstream walk_page_vma().
///
/// # Safety
///
/// Caller satisfies the upstream VMA walk locking contract.
#[export_name = "walk_page_vma"]
unsafe extern "C" fn walk_page_vma_export(
    vma: *mut bindings::vm_area_struct,
    ops: *const MmWalkOps,
    private: *mut c_void,
) -> c_int {
    // SAFETY: vma is valid storage in the caller contract.
    let mm = unsafe { (*vma).vm_mm };
    let mut walk = MmWalk {
        ops,
        mm,
        pgd: core::ptr::null_mut(),
        vma,
        action: ACTION_SUBTREE,
        no_vma: false,
        private,
    };
    if walk.mm.is_null() {
        return -EINVAL;
    }
    // SAFETY: ops is valid callback storage.
    if !unsafe { check_ops_safe(ops) } {
        return -EINVAL;
    }
    // SAFETY: valid mm/vma and lock mode are caller contract.
    unsafe { process_mm_walk_lock(walk.mm, (*ops).walk_lock) };
    // SAFETY: valid VMA and lock mode are caller contract.
    unsafe { process_vma_walk_lock_exact(vma, (*ops).walk_lock) };
    // SAFETY: walk is initialized for the complete VMA range.
    unsafe {
        walk_page_range_impl(
            vma_start_addr(vma),
            vma_end_addr(vma),
            &mut walk,
        )
    }
}

#[inline(always)]
unsafe fn vma_pages_count(vma: *const bindings::vm_area_struct) -> c_ulong {
    // SAFETY: valid VMA storage is the caller contract; unsigned wrap is the
    // upstream machine arithmetic domain.
    unsafe { vma_end_addr(vma).wrapping_sub(vma_start_addr(vma)) >> PAGE_SHIFT }
}

/// Upstream walk_page_mapping().
///
/// # Safety
///
/// Caller holds mapping->i_mmap_rwsem as required by upstream.  The lockdep
/// assertion itself is entirely compiled out in this configuration.
#[export_name = "walk_page_mapping"]
unsafe extern "C" fn walk_page_mapping_export(
    mapping: *mut bindings::address_space,
    first_index: c_ulong,
    nr: c_ulong,
    ops: *const MmWalkOps,
    private: *mut c_void,
) -> c_int {
    let mut walk = MmWalk {
        ops,
        mm: core::ptr::null_mut(),
        pgd: core::ptr::null_mut(),
        vma: core::ptr::null_mut(),
        action: ACTION_SUBTREE,
        no_vma: false,
        private,
    };
    let mut err: c_int = 0;

    // SAFETY: ops is valid callback storage.
    if !unsafe { check_ops_safe(ops) } {
        return -EINVAL;
    }

    let end_index = first_index.wrapping_add(nr);
    let last_index = end_index.wrapping_sub(1);
    // SAFETY: mapping is valid under the upstream lock contract.
    let mut vma = unsafe { bindings::mapping_rmap_tree_iter_first(mapping, first_index, last_index) };
    while !vma.is_null() {
        // SAFETY: iterator VMAs are valid under the mapping lock.
        let vba = unsafe { (*vma).vm_pgoff };
        // SAFETY: iterator VMA is valid storage.
        let vea = vba.wrapping_add(unsafe { vma_pages_count(vma) });
        let cba = first_index.max(vba);
        let cea = end_index.min(vea);

        // SAFETY: VMA storage remains valid for these simple field reads.
        let vm_start = unsafe { vma_start_addr(vma) };
        let start_addr = cba
            .wrapping_sub(vba)
            .wrapping_shl(PAGE_SHIFT)
            .wrapping_add(vm_start);
        let end_addr = cea
            .wrapping_sub(vba)
            .wrapping_shl(PAGE_SHIFT)
            .wrapping_add(vm_start);

        if start_addr < end_addr {
            walk.vma = vma;
            // SAFETY: iterator VMA is valid storage.
            walk.mm = unsafe { (*vma).vm_mm };

            // SAFETY: walk is initialized storage.
            err = unsafe {
                walk_page_test_exact(
                    vma_start_addr(vma),
                    vma_end_addr(vma),
                    &mut walk,
                )
            };
            if err > 0 {
                err = 0;
                break;
            }
            if err < 0 {
                break;
            }

            // SAFETY: walk is initialized for the clipped VMA range.
            err = unsafe { walk_page_range_impl(start_addr, end_addr, &mut walk) };
            if err != 0 {
                break;
            }
        }

        // SAFETY: iterator continuation uses the same upstream range cursors.
        vma = unsafe { bindings::mapping_rmap_tree_iter_next(vma, first_index, last_index) };
    }
    err
}

#[inline(always)]
unsafe fn pfn_to_page(pfn: c_ulong) -> *mut bindings::page {
    // CONFIG_SPARSEMEM_VMEMMAP: struct page is 64 bytes in this build.
    // SAFETY: vmemmap base is valid after sparsemem initialization.
    let base = unsafe { vmemmap_base_active() };
    base.wrapping_add(pfn.wrapping_shl(6)) as *mut bindings::page
}

/// Upstream page_folio() with CONFIG_HUGETLB_PAGE_OPTIMIZE_VMEMMAP absent:
/// compound_info bit zero is the direct-head-pointer encoding.
#[inline(always)]
unsafe fn page_folio(page: *mut bindings::page) -> *mut bindings::folio {
    // SAFETY: page is valid struct-page storage; compound_info is the second
    // machine word in the active layout as statically asserted.
    let info = unsafe { core::ptr::read_volatile((page as *const u8).add(8) as *const c_ulong) };
    if info & 1 != 0 {
        info.wrapping_sub(1) as *mut bindings::folio
    } else {
        page.cast::<bindings::folio>()
    }
}

/// Upstream folio_walk_start() in the no-huge-leaf configuration.
///
/// # Safety
///
/// The mmap lock and VMA/page-table lifetime contract are exactly upstream's.
/// On success the returned PTE lock remains held for folio_walk_end().
#[export_name = "folio_walk_start"]
unsafe extern "C" fn folio_walk_start_export(
    fw: *mut FolioWalk,
    vma: *mut bindings::vm_area_struct,
    addr: c_ulong,
    flags: c_int,
) -> *mut bindings::folio {
    let mut page: *mut bindings::page = core::ptr::null_mut();
    let mut zeropage = false;
    let mut ptl: *mut bindings::spinlock_t = core::ptr::null_mut();
    let entry_size = PAGE_SIZE;

    // SAFETY: vma/vm_mm are valid under the caller contract; the compiled-out
    // mmap assertion retains its volatile lock-word evaluation.
    let mm = unsafe { (*vma).vm_mm };
    unsafe { mmap_assert_locked_eval(mm) };
    // SAFETY: upstream extern begins the VMA page-table walk section.
    unsafe { bindings::vma_pgtable_walk_begin(vma) };

    'walk: {
        // SAFETY: valid VMA storage supplies inclusive range boundaries.
        if addr < unsafe { vma_start_addr(vma) } || addr >= unsafe { vma_end_addr(vma) } {
            break 'walk;
        }

        // SAFETY: mm is valid and pgdir_shift is initialized.
        let pgdp = unsafe {
            mm_pgd_for_folio(mm).add(pgd_index(addr) as usize)
        };
        // SAFETY: pgdp is valid writable top-level entry storage.
        if unsafe { pgd_none_or_clear_bad_exact(pgdp) } != 0 {
            break 'walk;
        }

        // SAFETY: pgdp is valid for runtime-folded p4d resolution.
        let p4dp = unsafe { p4d_offset_exact(pgdp, addr) };
        // SAFETY: p4dp is valid writable entry storage.
        if unsafe { p4d_none_or_clear_bad(p4dp) } {
            break 'walk;
        }

        // SAFETY: p4dp is valid for the PUD-level table conversion.
        let pudp = unsafe { pud_offset(p4dp, addr) };
        // SAFETY: pudp is valid entry storage.
        let pud = pudp_get_val(pudp);
        if pud_none_val(pud) {
            break 'walk;
        }
        // CONFIG_PGTABLE_HAS_HUGE_LEAVES is absent, so the upstream huge-PUD
        // fast path is compiled out and control reaches the PMD table path.

        // SAFETY: pudp is valid for the PMD-level table conversion.  The C
        // implementation re-reads the upper entry here rather than reusing the
        // lockless snapshot above.
        let pmdp = unsafe { pmd_offset(pudp, addr) };
        // SAFETY: pmdp is valid entry storage.
        let pmd = pmdp_get_val(pmdp);
        if pmd_none_val(pmd) {
            break 'walk;
        }
        // CONFIG_PGTABLE_HAS_HUGE_LEAVES is absent, so the upstream huge-PMD
        // fast path is compiled out and control reaches the PTE table path.

        // SAFETY: mm/pmdp/address satisfy the pte_offset_map_lock contract.
        let ptep = unsafe { bindings::pte_offset_map_lock(mm, pmdp, addr, &mut ptl) };
        if ptep.is_null() {
            break 'walk;
        }
        let pte = ptep_get_val(ptep);

        // SAFETY: fw is valid writable folio_walk storage supplied by caller.
        unsafe {
            (*fw).level = FW_LEVEL_PTE;
            (*fw).entry_ptr.ptep = ptep;
            (*fw).entry.pte = bindings::pte_t { pte };
        }

        if pte_present_val(pte) {
            // SAFETY: vma/address/entry satisfy the upstream vm_normal_page
            // contract.
            let normal = unsafe { bindings::vm_normal_page(vma, addr, bindings::pte_t { pte }) };
            if !normal.is_null() {
                page = normal;
                break 'walk;
            }
            if flags & FW_ZEROPAGE != 0 {
                let pfn = pte_pfn_val(pte);
                // SAFETY: zero_page_pfn is valid upstream static storage.
                let zero_pfn = unsafe { load_extern(core::ptr::addr_of!(zero_page_pfn)) };
                if pfn == zero_pfn {
                    // SAFETY: pfn is the valid shared zero-page frame.
                    page = unsafe { pfn_to_page(pfn) };
                    zeropage = true;
                    break 'walk;
                }
            }
        }

        // Failure after a successful pte_offset_map_lock releases exactly the
        // lock/RCU pair through pte_unmap_unlock().
        // SAFETY: ptl accompanies successful pte_offset_map_lock.
        unsafe { pte_unmap_unlock(ptl) };
    }

    if page.is_null() {
        // SAFETY: balances vma_pgtable_walk_begin on every not-found path.
        unsafe { bindings::vma_pgtable_walk_end(vma) };
        return core::ptr::null_mut();
    }

    // SAFETY: fw is valid writable folio_walk storage.
    unsafe {
        if !zeropage {
            let page_index = (addr & entry_size.wrapping_sub(1)) >> PAGE_SHIFT;
            (*fw).page = page.add(page_index as usize);
        } else {
            (*fw).page = core::ptr::null_mut();
        }
        (*fw).ptl = ptl;
    }
    // SAFETY: page is valid struct-page storage for the found mapping.
    unsafe { page_folio(page) }
}

/// mm->pgd accessor kept separate so the folio walker has the same field-use
/// shape as the generic walker while retaining the exact binding type.
#[inline(always)]
unsafe fn mm_pgd_for_folio(mm: *const bindings::mm_struct) -> *mut bindings::pgd_t {
    // SAFETY: valid mm storage is the caller contract.
    unsafe { (*mm).__bindgen_anon_1.pgd }
}
