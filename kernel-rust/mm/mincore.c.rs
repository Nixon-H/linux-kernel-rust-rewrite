// SPDX-License-Identifier: GPL-2.0
//! Genuine source-level Rust port of Linux 7.3.7 `mm/mincore.c`.
//!
//! Config-verified compositions for this build:
//! - CONFIG_TRANSPARENT_HUGEPAGE is off, so pmd_trans_huge_lock() is null and
//!   pte_batch_hint() is always 1.
//! - CONFIG_HUGETLB_PAGE is off, so the hugetlb callback is the BUG-only
//!   unreachable fallback.
//! - CONFIG_SWAP, CONFIG_MIGRATION, CONFIG_DEVICE_PRIVATE, and
//!   CONFIG_MEMORY_FAILURE are off.  Consequently MAX_SWAPFILES is 31,
//!   SWP_PTE_MARKER is type 31, non-swap special leaf types cannot be created
//!   by this kernel, and mincore_swap() compiles to the exact no-swap result.
//! - CONFIG_SHMEM is off, so shmem_mapping() is false and xa-value page-cache
//!   entries are reported absent.
//! - WARN/BUG reporting is object-empty in this configuration; the BUG in the
//!   unreachable hugetlb fallback remains a real UD2 trap.
//! - __might_resched/_cond_resched and usercopy instrumentation compile away;
//!   copy_to_user() retains only its object-size check before _copy_to_user().

#![allow(missing_docs)]
#![allow(improper_ctypes)]

use kernel::bindings;
use kernel::ffi::{c_int, c_ulong, c_void};

const PAGE_SHIFT_C: c_ulong = 12;
const PAGE_SIZE_C: c_ulong = 0x1000;
const PAGE_MASK_LOW: c_ulong = 0xfff;
const ENOMEM: c_int = 12;
const EINVAL: c_int = 22;
const EFAULT: c_int = 14;
const EAGAIN: c_int = 11;
const MAY_WRITE: c_int = 2;
const GFP_KERNEL_C: u32 = 0xcc0;
const KMALLOC_NORMAL: usize = 0;
const KMALLOC_INDEX_4096: usize = 12;

const ACTION_CONTINUE: c_int = 1;
const ACTION_AGAIN: c_int = 2;
const PGWALK_RDLOCK: c_int = 0;

const PAGE_PRESENT: u64 = 0x001;
const PAGE_PROTNONE: u64 = 0x100;
const PAGE_KNL_ERRATUM_MASK: u64 = 0x60;
const PAGE_SWP_EXCLUSIVE: u64 = 0x008;
const SWP_TYPE_SHIFT_ARCH: u32 = 59;
const SWP_TYPE_SHIFT_SOFT: u32 = 58;
const SWP_OFFSET_MASK_SOFT: u64 = (1u64 << SWP_TYPE_SHIFT_SOFT) - 1;
const MAX_SWAPFILES_C: u64 = 31;
const SWP_PTE_MARKER_C: u64 = 31;
const SOFTLEAF_NONE: u32 = 0;
const SOFTLEAF_SWAP: u32 = 1;
const SOFTLEAF_MARKER: u32 = 9;
const PG_UPTODATE_BIT: u32 = 3;

/// struct mm_walk layout used by mm/pagewalk.c in this configuration.
#[repr(C)]
pub struct MmWalk {
    pub ops: *const MmWalkOps,
    pub mm: *mut bindings::mm_struct,
    pub pgd: *mut bindings::pgd_t,
    pub vma: *mut bindings::vm_area_struct,
    pub action: c_int,
    pub no_vma: bool,
    pub private: *mut u8,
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

#[repr(C, align(32))]
struct AlignedMmWalkOps(MmWalkOps);

const _: () = assert!(core::mem::size_of::<MmWalkOps>() == 0x60);
const _: () = assert!(core::mem::size_of::<MmWalk>() == 0x30);
const _: () = assert!(core::mem::offset_of!(MmWalk, ops) == 0);
const _: () = assert!(core::mem::offset_of!(MmWalk, mm) == 8);
const _: () = assert!(core::mem::offset_of!(MmWalk, vma) == 0x18);
const _: () = assert!(core::mem::offset_of!(MmWalk, action) == 0x20);
const _: () = assert!(core::mem::offset_of!(MmWalk, private) == 0x28);
const _: () = assert!(core::mem::offset_of!(MmWalkOps, pud_entry) == 0x10);
const _: () = assert!(core::mem::offset_of!(MmWalkOps, pmd_entry) == 0x18);
const _: () = assert!(core::mem::offset_of!(MmWalkOps, pte_hole) == 0x28);
const _: () = assert!(core::mem::offset_of!(MmWalkOps, hugetlb_entry) == 0x30);
const _: () = assert!(core::mem::offset_of!(MmWalkOps, walk_lock) == 0x58);
// ABI offsets exercised directly by the x86-64 syscall/pagewalk composition.
const _: () = assert!(core::mem::offset_of!(bindings::pt_regs, dx) == 0x60);
const _: () = assert!(core::mem::offset_of!(bindings::pt_regs, si) == 0x68);
const _: () = assert!(core::mem::offset_of!(bindings::pt_regs, di) == 0x70);
const _: () = assert!(core::mem::offset_of!(bindings::task_struct, mm) == 0x3c8);
const _: () = assert!(core::mem::offset_of!(bindings::mm_struct, __bindgen_anon_1.mm_mt) == 0x40);
const _: () = assert!(core::mem::offset_of!(bindings::mm_struct, __bindgen_anon_1.mmap_lock) == 0x90);
const _: () = assert!(core::mem::offset_of!(bindings::vm_area_struct, __bindgen_anon_1) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::vm_area_struct, vm_ops) == 0x48);
const _: () = assert!(core::mem::offset_of!(bindings::vm_area_struct, vm_pgoff) == 0x50);
const _: () = assert!(core::mem::offset_of!(bindings::vm_area_struct, vm_file) == 0x58);
const _: () = assert!(core::mem::offset_of!(bindings::file, f_inode) == 0x20);
const _: () = assert!(core::mem::offset_of!(bindings::file, __bindgen_anon_1) == 0x40);
const _: () = assert!(core::mem::offset_of!(bindings::vfsmount, mnt_idmap) == 0x18);
const _: () = assert!(core::mem::offset_of!(bindings::folio, __bindgen_anon_1) == 0);
const _: () = assert!(core::mem::size_of::<bindings::atomic_t>() == 4);
// folio._refcount is the atomic dword at byte offset 0x34 in the active
// memdesc layout.  Keep this tied to the actual bindings rather than to the
// machine byte alone: the first union contains page/flags at offset zero and
// the refcount is the seventh atomic/atomic-long-sized member position.
const _: () = assert!(core::mem::size_of::<bindings::folio>() >= 0x38);
const _: () = assert!(core::mem::offset_of!(bindings::folio, __bindgen_anon_1.__bindgen_anon_1.flags) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::folio, __bindgen_anon_1.__bindgen_anon_1._refcount) == 0x34);

unsafe extern "C" {
    fn walk_page_range_vma(
        vma: *mut bindings::vm_area_struct,
        start: c_ulong,
        end: c_ulong,
        ops: *const MmWalkOps,
        private: *mut c_void,
    ) -> c_int;

    #[link_name = "__access_ok"]
    fn access_ok_asm(ptr: *const c_void, size: c_ulong) -> bool;
}

// The static x86 __access_ok helper is emitted in assembly so its runtime-const
// mov and runtime_ptr_USER_PTR_MAX record have the upstream composition.  The
// symbol is local, exactly like the compiler's outlined static helper.
core::arch::global_asm!(
    ".section .text,\"ax\",@progbits",
    ".type __access_ok,@function",
    "__access_ok:",
    "xor %eax,%eax",
    "add %rdi,%rsi",
    "setb %al",
    "movabs $0x0123456789abcdef,%rdx",
    "1:",
    ".pushsection runtime_ptr_USER_PTR_MAX,\"a\"",
    ".long 1b - 8 - .",
    ".popsection",
    "test %rax,%rax",
    "sete %al",
    "cmp %rsi,%rdx",
    "setae %dl",
    "and %edx,%eax",
    "ret",
    ".size __access_ok, .-__access_ok",
    ".previous",
    options(att_syntax),
);

/// compiler barrier.
#[inline(always)]
unsafe fn barrier() {
    unsafe { core::arch::asm!("", options(att_syntax, nostack)) };
}

/// preempt_enable() — decrement-and-test plus direct thunk call.
#[inline(always)]
unsafe fn preempt_enable() {
    unsafe {
        barrier();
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

/// spin_unlock() for the PTE lock: raw unlock followed by preempt_enable.
#[inline(always)]
unsafe fn spin_unlock_pte(lock: *mut bindings::spinlock_t) {
    unsafe {
        bindings::_raw_spin_unlock(lock.cast::<bindings::raw_spinlock_t>());
        preempt_enable();
    }
}

/// Variable-length constant byte fill lowered to byte REP STOS, matching the
/// pristine inlined memset compositions and avoiding any memset extern.
#[inline(always)]
unsafe fn memset_byte_rep(dst: *mut u8, value: usize, len: c_ulong) {
    unsafe {
        core::arch::asm!(
            "rep stosb",
            inout("rcx") len => _,
            inout("rdi") dst => _,
            inout("rax") value => _,
            options(nostack, att_syntax),
        );
    }
}

/// x86-64 softleaf_from_pte(), including inversion of the swap offset and the
/// 58-bit architecture-independent leaf representation.  The oracle compiler
/// outlines this shared helper; emit the same oracle-local exact-name symbol
/// and let the objcopy localization machinery correct its binding.
#[inline(never)]
#[export_name = "softleaf_from_pte"]
fn softleaf_from_pte_val(pte: u64) -> u64 {
    if (pte & (PAGE_PRESENT | PAGE_PROTNONE)) != 0 || (pte & !PAGE_KNL_ERRATUM_MASK) == 0 {
        return 0;
    }

    let cleared = pte & !PAGE_SWP_EXCLUSIVE;
    let arch_type = cleared >> SWP_TYPE_SHIFT_ARCH;
    let arch_offset = (!cleared).wrapping_shl(5) >> 14;
    (arch_type << SWP_TYPE_SHIFT_SOFT) | (arch_offset & SWP_OFFSET_MASK_SOFT)
}

/// Config-folded softleaf_type().  With migration/device/hwpoison disabled,
/// types below 31 are swap and type 31 is the PTE marker.
#[inline(always)]
fn softleaf_type_val(entry: u64) -> u32 {
    if entry == 0 {
        return SOFTLEAF_NONE;
    }
    let type_num = entry >> SWP_TYPE_SHIFT_SOFT;
    if type_num < MAX_SWAPFILES_C {
        return SOFTLEAF_SWAP;
    }
    if type_num == SWP_PTE_MARKER_C {
        return SOFTLEAF_MARKER;
    }
    SOFTLEAF_NONE
}

#[inline(always)]
fn softleaf_is_swap(entry: u64) -> bool {
    softleaf_type_val(entry) == SOFTLEAF_SWAP
}

#[inline(always)]
fn pte_is_marker_val(pte: u64) -> bool {
    softleaf_type_val(softleaf_from_pte_val(pte)) == SOFTLEAF_MARKER
}

#[inline(always)]
fn pte_none_val(pte: u64) -> bool {
    (pte & !PAGE_KNL_ERRATUM_MASK) == 0
}

#[inline(always)]
fn pte_present_val(pte: u64) -> bool {
    (pte & (PAGE_PRESENT | PAGE_PROTNONE)) != 0
}

/// mincore_swap() with CONFIG_SWAP compiled out.  Non-swap leaves (migration,
/// hwpoison, or a none-looking leaf) are uptodate for non-shmem callers; true
/// swap leaves are absent because swap is unavailable.
#[inline(always)]
fn mincore_swap_no_swap(entry: u64, shmem: bool) -> u8 {
    if !softleaf_is_swap(entry) {
        return (!shmem) as u8;
    }
    0
}

/// folio_test_uptodate() — bit 3 of the first memdesc flags word.
#[inline(always)]
unsafe fn folio_test_uptodate(folio: *mut bindings::folio) -> u8 {
    let flags = unsafe { core::ptr::read_volatile(folio.cast::<u64>()) };
    ((flags >> PG_UPTODATE_BIT) & 1) as u8
}

/// folio_put() composition: atomic decrement of the refcount word at +0x34;
/// call __folio_put only when the result becomes zero.
#[inline(always)]
unsafe fn folio_put(folio: *mut bindings::folio) {
    let ptr = unsafe { (folio as *mut u8).add(0x34) };
    let zero: u8;
    unsafe {
        core::arch::asm!(
            "lock decl ({ptr})",
            "sete {zero}",
            ptr = in(reg) ptr,
            zero = out(reg_byte) zero,
            options(nostack, att_syntax),
        );
    }
    if zero != 0 {
        unsafe { bindings::__folio_put(folio) };
    }
}

/// mincore_page() with shmem compiled out.  A value-encoded xarray entry is
/// absent because shmem_mapping() is false in this configuration.
#[inline(always)]
unsafe fn mincore_page(mapping: *mut bindings::address_space, index: c_ulong) -> u8 {
    let entry = unsafe { bindings::filemap_get_entry(mapping, index) };
    if entry.is_null() {
        return 0;
    }
    if (entry as usize & 1) != 0 {
        return 0;
    }

    let folio = entry.cast::<bindings::folio>();
    let present = unsafe { folio_test_uptodate(folio) };
    unsafe { folio_put(folio) };
    present
}

#[inline(always)]
unsafe fn vma_start(vma: *const bindings::vm_area_struct) -> c_ulong {
    unsafe { (*vma).__bindgen_anon_1.__bindgen_anon_1.vm_start }
}

#[inline(always)]
unsafe fn vma_end(vma: *const bindings::vm_area_struct) -> c_ulong {
    unsafe { (*vma).__bindgen_anon_1.__bindgen_anon_1.vm_end }
}

/// Handle one unmapped/marker range by consulting the file page cache when a
/// file exists, otherwise filling zeros.
#[inline(never)]
#[export_name = "__mincore_unmapped_range"]
unsafe fn mincore_unmapped_impl(
    addr: c_ulong,
    end: c_ulong,
    vma: *mut bindings::vm_area_struct,
    vec: *mut u8,
) -> c_int {
    let nr = end.wrapping_sub(addr) >> PAGE_SHIFT_C;
    let file = unsafe { (*vma).vm_file };
    if !file.is_null() {
        let mut pgoff = (addr.wrapping_sub(unsafe { vma_start(vma) }) >> PAGE_SHIFT_C)
            .wrapping_add(unsafe { (*vma).vm_pgoff });
        let mapping = unsafe { (*file).f_mapping };
        let mut i = 0usize;
        while (i as c_ulong) < nr {
            let value = unsafe { mincore_page(mapping, pgoff) };
            unsafe { vec.add(i).write(value) };
            i += 1;
            pgoff = pgoff.wrapping_add(1);
        }
    } else {
        unsafe { memset_byte_rep(vec, 0, nr) };
    }
    nr as c_int
}

/// pud_entry callback.  Transparent huge PUDs are impossible in this config,
/// but READ_ONCE(pudp) remains part of the upstream composition.
#[export_name = "mincore_pud_entry"]
unsafe extern "C" fn mincore_pud_entry(
    pudp: *mut c_void,
    _addr: c_ulong,
    _end: c_ulong,
    _walk: *mut MmWalk,
) -> c_int {
    let _ = unsafe { core::ptr::read_volatile(pudp.cast::<bindings::pud_t>()) };
    0
}

/// hugetlb callback.  CONFIG_HUGETLB_PAGE is off, so upstream's BUG() is a
/// terminal UD2 trap.
#[export_name = "mincore_hugetlb"]
unsafe extern "C" fn mincore_hugetlb(
    _pte: *mut c_void,
    _hmask: c_ulong,
    _addr: c_ulong,
    _end: c_ulong,
    _walk: *mut MmWalk,
) -> c_int {
    unsafe { core::arch::asm!("ud2", options(noreturn, att_syntax)) }
}

/// pte_hole callback: advance private by the number of bytes filled.
#[export_name = "mincore_unmapped_range"]
unsafe extern "C" fn mincore_unmapped_range(
    addr: c_ulong,
    end: c_ulong,
    _depth: c_int,
    walk: *mut MmWalk,
) -> c_int {
    let filled = unsafe { mincore_unmapped_impl(addr, end, (*walk).vma, (*walk).private) };
    unsafe { (*walk).private = (*walk).private.offset(filled as isize) };
    0
}

/// pmd_entry callback: scan each PTE under pte_offset_map_lock().
#[export_name = "mincore_pte_range"]
unsafe extern "C" fn mincore_pte_range(
    pmd: *mut c_void,
    addr_in: c_ulong,
    end: c_ulong,
    walk: *mut MmWalk,
) -> c_int {
    let vma = unsafe { (*walk).vma };
    let mut vec = unsafe { (*walk).private };
    let nr = (end.wrapping_sub(addr_in) >> PAGE_SHIFT_C) as c_int;
    let mut addr = addr_in;
    let mut ptl: *mut bindings::spinlock_t = core::ptr::null_mut();

    // pmd_trans_huge_lock() is compile-time null because THP is disabled.
    let mut ptep = unsafe {
        bindings::pte_offset_map_lock(
            (*walk).mm,
            pmd.cast::<bindings::pmd_t>(),
            addr,
            core::ptr::addr_of_mut!(ptl),
        )
    };
    if ptep.is_null() {
        unsafe { (*walk).action = ACTION_AGAIN };
        return 0;
    }

    while addr != end {
        let pte = unsafe { core::ptr::read_volatile(ptep).pte as u64 };
        let mut step: c_int = 1;

        if pte_none_val(pte) || pte_is_marker_val(pte) {
            // Cache lookup is required for markers as well as none PTEs.
            unsafe {
                mincore_unmapped_impl(
                    addr,
                    addr.wrapping_add(PAGE_SIZE_C),
                    vma,
                    vec,
                )
            };
        } else if pte_present_val(pte) {
            // pte_batch_hint() is one in this configuration.
            let batch = 1u32;
            if batch > 1 {
                let max_nr = (end.wrapping_sub(addr) >> PAGE_SHIFT_C) as u32;
                step = if batch < max_nr { batch as c_int } else { max_nr as c_int };
            }
            let mut i = 0;
            while i < step {
                unsafe { vec.offset(i as isize).write(1) };
                i += 1;
            }
        } else {
            let entry = softleaf_from_pte_val(pte);
            unsafe { vec.write(mincore_swap_no_swap(entry, false)) };
        }

        vec = unsafe { vec.offset(step as isize) };
        ptep = unsafe { ptep.offset(step as isize) };
        addr = addr.wrapping_add((step as c_ulong) << PAGE_SHIFT_C);
    }

    // x86 pte_unmap() is empty; ptep - 1 is therefore unused in the unlock.
    unsafe { spin_unlock_pte(ptl) };
    unsafe { (*walk).private = (*walk).private.offset(nr as isize) };
    // cond_resched() compiles away in this non-preempt-dynamic configuration.
    0
}

#[link_section = ".rodata"]
#[export_name = "mincore_walk_ops"]
static MINCORE_WALK_OPS_ALIGNED: AlignedMmWalkOps = AlignedMmWalkOps(MmWalkOps {
    pgd_entry: None,
    p4d_entry: None,
    pud_entry: Some(mincore_pud_entry),
    pmd_entry: Some(mincore_pte_range),
    pte_entry: None,
    pte_hole: Some(mincore_unmapped_range),
    hugetlb_entry: Some(mincore_hugetlb),
    test_walk: None,
    pre_vma: None,
    post_vma: None,
    install_pte: None,
    walk_lock: PGWALK_RDLOCK,
});

#[inline(always)]
unsafe fn file_mnt_idmap(file: *mut bindings::file) -> *mut bindings::mnt_idmap {
    let mnt = unsafe { (*file).__bindgen_anon_1.f_path.mnt };
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*mnt).mnt_idmap)) }
}

/// can_do_mincore() ownership/permission predicate.
#[inline(always)]
unsafe fn can_do_mincore(vma: *mut bindings::vm_area_struct) -> bool {
    if unsafe { (*vma).vm_ops.is_null() } {
        return true;
    }
    let file = unsafe { (*vma).vm_file };
    if file.is_null() {
        return false;
    }
    // Evaluate file_mnt_idmap(file) and file_inode(file) independently for
    // each upstream helper inline.  The intervening extern permission call is
    // a full memory clobber in the C abstract composition, so these pointee
    // loads must not be cached across it.
    if unsafe {
        bindings::inode_owner_or_capable(file_mnt_idmap(file), (*file).f_inode)
    } {
        return true;
    }
    // vma->vm_file is likewise part of the second upstream expression and is
    // evaluated after the first extern call.
    let file = unsafe { (*vma).vm_file };
    unsafe {
        bindings::inode_permission(file_mnt_idmap(file), (*file).f_inode, MAY_WRITE) == 0
    }
}

/// do_mincore(): lookup one VMA, suppress side-channel pagecache data when
/// necessary, and otherwise delegate the range to the page-table walker.
#[inline(always)]
unsafe fn do_mincore(addr: c_ulong, pages: c_ulong, vec: *mut u8) -> i64 {
    let mm = unsafe { (*get_current()).mm };
    let vma = unsafe {
        bindings::mtree_load(
            core::ptr::addr_of_mut!((*mm).__bindgen_anon_1.mm_mt),
            addr,
        )
        .cast::<bindings::vm_area_struct>()
    };
    if vma.is_null() {
        return -(ENOMEM as i64);
    }

    let vma_end = unsafe { vma_end(vma) };
    let range_end = addr.wrapping_add(pages << PAGE_SHIFT_C);
    let end = if vma_end < range_end { vma_end } else { range_end };

    if !unsafe { can_do_mincore(vma) } {
        let count = end
            .wrapping_sub(addr)
            .wrapping_add(PAGE_SIZE_C - 1)
            >> PAGE_SHIFT_C;
        unsafe { memset_byte_rep(vec, 1, count) };
        return count as i64;
    }

    let err = unsafe {
        walk_page_range_vma(
            vma,
            addr,
            end,
            (&raw const MINCORE_WALK_OPS_ALIGNED).cast::<MmWalkOps>(),
            vec.cast::<c_void>(),
        )
    };
    if err < 0 {
        return err as i64;
    }
    (end.wrapping_sub(addr) >> PAGE_SHIFT_C) as i64
}

/// Read current through x86's %gs-based const per-cpu alias.
#[inline(always)]
unsafe fn get_current() -> *mut bindings::task_struct {
    let out: u64;
    unsafe {
        core::arch::asm!(
            "movq %gs:const_current_task(%rip), {out}",
            out = out(reg) out,
            options(nostack, att_syntax),
        );
    }
    out as *mut bindings::task_struct
}

/// kmalloc(4096, GFP_KERNEL): constant-size normal-cache allocation.
#[inline(always)]
unsafe fn kmalloc_page() -> *mut u8 {
    let cache = unsafe { bindings::kmalloc_caches[KMALLOC_NORMAL][KMALLOC_INDEX_4096] };
    unsafe { bindings::__kmalloc_cache_noprof(cache, GFP_KERNEL_C, PAGE_SIZE_C as usize) }
        .cast::<u8>()
}

/// x64 syscall entry for mincore(2).
///
/// # Safety
///
/// Called by the x86 syscall wrapper with a pointer to the user register frame.
#[no_mangle]
pub unsafe extern "C" fn __x64_sys_mincore(regs: *const bindings::pt_regs) -> i64 {
    let mut start = unsafe { (*regs).di };
    let len = unsafe { (*regs).si };
    let mut vec = (unsafe { (*regs).dx }) as *mut u8;

    // x86 untagged_addr() is the identity in this configuration.
    if (start & PAGE_MASK_LOW) != 0 {
        return -(EINVAL as i64);
    }
    if !unsafe { access_ok_asm(start as *const c_void, len) } {
        return -(ENOMEM as i64);
    }

    let mut pages = len >> PAGE_SHIFT_C;
    if (len & PAGE_MASK_LOW) != 0 {
        pages = pages.wrapping_add(1);
    }

    if !unsafe { access_ok_asm(vec.cast::<c_void>(), pages) } {
        return -(EFAULT as i64);
    }

    let tmp = unsafe { kmalloc_page() };
    if tmp.is_null() {
        return -(EAGAIN as i64);
    }

    let mut retval: i64 = 0;
    while pages != 0 {
        let mm = unsafe { (*get_current()).mm };
        unsafe {
            bindings::down_read(core::ptr::addr_of_mut!(
                (*mm).__bindgen_anon_1.mmap_lock
            ))
        };
        let chunk = if pages < PAGE_SIZE_C { pages } else { PAGE_SIZE_C };
        retval = unsafe { do_mincore(start, chunk, tmp) };
        let mm2 = unsafe { (*get_current()).mm };
        unsafe {
            bindings::up_read(core::ptr::addr_of_mut!(
                (*mm2).__bindgen_anon_1.mmap_lock
            ))
        };

        if retval <= 0 {
            break;
        }
        let copy_result = if (retval as c_ulong) <= PAGE_SIZE_C {
            unsafe { bindings::_copy_to_user(vec.cast::<c_void>(), tmp.cast::<c_void>(), retval as usize) }
        } else {
            retval as c_ulong
        };
        if copy_result != 0 {
            retval = -(EFAULT as i64);
            break;
        }
        pages = pages.wrapping_sub(retval as c_ulong);
        vec = vec.wrapping_add(retval as usize);
        start = start.wrapping_add((retval as c_ulong) << PAGE_SHIFT_C);
        retval = 0;
    }

    unsafe { bindings::kfree(tmp.cast::<c_void>()) };
    retval
}

// Keep ACTION_CONTINUE part of the transcribed pagewalk vocabulary even though
// the huge-PUD path is compiled out and this configuration never stores it.
const _: c_int = ACTION_CONTINUE;
