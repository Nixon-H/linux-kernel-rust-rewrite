// SPDX-License-Identifier: GPL-2.0-only
//! mm/vma_exec.c — exact Rust transcription.
//!
//! Config-verified compositions:
//! - `CONFIG_KSM` is off: `ksm_execve()` is constant-zero and `ksm_exit()` is
//!   empty; their call sites are transcribed through those eliminations.
//! - `CONFIG_MEM_SOFT_DIRTY` is off: `pgtable_supports_soft_dirty()` is false.
//! - `CONFIG_USERFAULTFD` is off: `vm_userfaultfd_ctx` is a zero-size GNU C
//!   struct in `vma_merge_struct` and contributes no layout bytes.
//! - `USER_PGTABLES_CEILING` is the default zero on x86-64.
//! - `STACK_TOP_MAX` is the x86 LA57 alternative composition: 47-bit default
//!   `0x7ffffffff000`, replacement `0xfffffffffff000`, feature 528.
//! - `WARN`/`VM_WARN_ON_ONCE` machinery is object-empty with `CONFIG_BUG`
//!   off; BUG remains the x86 bare-ud2 composition.

#![allow(missing_docs)]
#![allow(improper_ctypes)]

use kernel::bindings;
use kernel::ffi::{c_int, c_ulong, c_void};
use core::sync::atomic::{compiler_fence, Ordering};

unsafe extern "C" {
    fn vma_expand(vmg: *mut VmaMergeStruct) -> c_int;
    fn vma_shrink(
        vmi: *mut bindings::vma_iterator,
        vma: *mut bindings::vm_area_struct,
        end: c_ulong,
    ) -> c_int;
    fn move_page_tables(pmc: *mut PagetableMoveControl) -> c_ulong;
    fn insert_vm_struct(
        mm: *mut bindings::mm_struct,
        vma: *mut bindings::vm_area_struct,
    ) -> c_int;
}

const EFAULT: c_int = 14;
const ENOMEM: c_int = 12;
const EINTR: c_int = 4;
const PAGE_SIZE_C: c_ulong = 0x1000;
const READ_IMPLIES_EXEC: u32 = 0x0400000;

/// Exact layout of mm/internal.h's pagetable_move_control in this config.
#[repr(C)]
struct PagetableMoveControl {
    old: *mut bindings::vm_area_struct,
    new: *mut bindings::vm_area_struct,
    old_addr: c_ulong,
    old_end: c_ulong,
    new_addr: c_ulong,
    len_in: c_ulong,
    need_rmap_locks: bool,
    for_stack: bool,
}

/// Exact layout of mm/vma.h's vma_merge_struct in this config.  The empty
/// userfaultfd member occupies no bytes.  `copied_from` is a real pointer
/// field at 0x80 and the trailing bool bitfield byte is at 0x88; omitting
/// either makes vma_expand()/commit_merge() consume uninitialized stack as
/// merge state.  Rust's repr(C) tail padding completes the upstream
/// 144-byte object.
#[repr(C)]
struct VmaMergeStruct {
    mm: *mut bindings::mm_struct,
    vmi: *mut bindings::vma_iterator,
    prev: *mut bindings::vm_area_struct,
    middle: *mut bindings::vm_area_struct,
    next: *mut bindings::vm_area_struct,
    target: *mut bindings::vm_area_struct,
    start: c_ulong,
    end: c_ulong,
    pgoff: c_ulong,
    anon_pgoff: c_ulong,
    vma_flags: c_ulong,
    file: *mut bindings::file,
    anon_vma: *mut bindings::anon_vma,
    policy: *mut c_void,
    anon_name: *mut c_void,
    state: u32,
    copied_from: *mut bindings::vm_area_struct,
    bool_bits: u8,
}

const _: () = {
    assert!(core::mem::size_of::<VmaMergeStruct>() == 0x90);
    assert!(core::mem::offset_of!(VmaMergeStruct, state) == 0x78);
    assert!(core::mem::offset_of!(VmaMergeStruct, copied_from) == 0x80);
    assert!(core::mem::offset_of!(VmaMergeStruct, bool_bits) == 0x88);
};

/// x86-64/asm-generic mmu_gather storage: 128 bytes, 8-byte alignment in
/// this configuration (MMIO gather table-free and local batch enabled).
#[repr(C, align(8))]
struct MmuGatherStorage([u8; 128]);

/// Read current through x86's `%gs`-based const per-cpu alias.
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

/// Compute x86-64 TASK_SIZE_MAX through its LA57 alternative, exactly as
/// arch/x86/include/asm/page_64.h's alternative_io composition.
#[inline(always)]
unsafe fn task_size_max() -> c_ulong {
    let out: u64;
    unsafe {
        core::arch::asm!(
            "# ALT: oldinstr\n\t",
            "771:\n\t",
            "movq $0x7ffffffff000, {out}\n",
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
            "movq $0xfffffffffff000, {out}\n",
            "775:\n\t",
            ".popsection",
            out = out(reg) out,
            options(nostack, att_syntax),
        );
    }
    out as c_ulong
}

#[inline(always)]
unsafe fn vm_start(vma: *const bindings::vm_area_struct) -> c_ulong {
    unsafe { (*vma).__bindgen_anon_1.__bindgen_anon_1.vm_start }
}

#[inline(always)]
unsafe fn vm_end(vma: *const bindings::vm_area_struct) -> c_ulong {
    unsafe { (*vma).__bindgen_anon_1.__bindgen_anon_1.vm_end }
}

#[inline(always)]
unsafe fn set_vm_start(vma: *mut bindings::vm_area_struct, value: c_ulong) {
    unsafe { (*vma).__bindgen_anon_1.__bindgen_anon_1.vm_start = value };
}

#[inline(always)]
unsafe fn set_vm_end(vma: *mut bindings::vm_area_struct, value: c_ulong) {
    unsafe { (*vma).__bindgen_anon_1.__bindgen_anon_1.vm_end = value };
}

#[inline(always)]
unsafe fn vma_iterator_init(
    mm: *mut bindings::mm_struct,
    addr: c_ulong,
) -> bindings::vma_iterator {
    let mut vmi: bindings::vma_iterator = unsafe { core::mem::zeroed() };
    vmi.mas.tree = unsafe { core::ptr::addr_of_mut!((*mm).__bindgen_anon_1.mm_mt) };
    vmi.mas.index = addr;
    vmi.mas.status = bindings::maple_status_ma_start;
    vmi
}

#[inline(always)]
unsafe fn vma_next(vmi: *mut bindings::vma_iterator) -> *mut bindings::vm_area_struct {
    unsafe {
        bindings::mas_find(core::ptr::addr_of_mut!((*vmi).mas), c_ulong::MAX)
            as *mut bindings::vm_area_struct
    }
}

#[inline(always)]
unsafe fn vma_prev(vmi: *mut bindings::vma_iterator) -> *mut bindings::vm_area_struct {
    unsafe {
        bindings::mas_prev(core::ptr::addr_of_mut!((*vmi).mas), 0)
            as *mut bindings::vm_area_struct
    }
}

#[inline(always)]
unsafe fn vma_iter_prev_range(vmi: *mut bindings::vma_iterator) -> *mut bindings::vm_area_struct {
    unsafe {
        bindings::mas_prev_range(core::ptr::addr_of_mut!((*vmi).mas), 0)
            as *mut bindings::vm_area_struct
    }
}

/// vma_start_anon_pgoff(): hi half shifted into the high word plus low half.
#[inline(always)]
unsafe fn vma_start_anon_pgoff(vma: *const bindings::vm_area_struct) -> c_ulong {
    let hi = unsafe { (*vma).__vm_anon_pgoff_hi } as c_ulong;
    let lo = unsafe { (*vma).__vm_anon_pgoff_lo } as c_ulong;
    (hi << 32).wrapping_add(lo)
}

/// mmap_assert_write_locked() with CONFIG_LOCKDEP/CONFIG_BUG off: the WARN
/// machinery is empty, but atomic_long_read() is a volatile load and remains.
#[inline(always)]
unsafe fn mmap_assert_write_locked(mm: *mut bindings::mm_struct) {
    let count_ptr = unsafe {
        core::ptr::addr_of!((*mm).__bindgen_anon_1.mmap_lock.count.counter)
    };
    let count = unsafe { core::ptr::read_volatile(count_ptr) };
    let _warn_condition = (count & 1) == 0;
}

#[inline(always)]
unsafe fn mm_lock_seqcount_begin(mm: *mut bindings::mm_struct) {
    let seq = unsafe { core::ptr::addr_of_mut!((*mm).__bindgen_anon_1.mm_lock_seq.sequence) };
    unsafe {
        *seq = (*seq).wrapping_add(1);
    }
    compiler_fence(Ordering::Release);
}

#[inline(always)]
unsafe fn mm_lock_seqcount_end(mm: *mut bindings::mm_struct) {
    compiler_fence(Ordering::Release);
    let seq = unsafe { core::ptr::addr_of_mut!((*mm).__bindgen_anon_1.mm_lock_seq.sequence) };
    unsafe {
        *seq = (*seq).wrapping_add(1);
    }
}

#[inline(always)]
unsafe fn mmap_write_lock_killable(mm: *mut bindings::mm_struct) -> c_int {
    let ret = unsafe {
        bindings::down_write_killable(core::ptr::addr_of_mut!(
            (*mm).__bindgen_anon_1.mmap_lock
        ))
    };
    if ret == 0 {
        unsafe { mm_lock_seqcount_begin(mm) };
    }
    ret
}

#[inline(always)]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn mmap_write_unlock(mm: *mut bindings::mm_struct) {
    unsafe { mmap_assert_write_locked(mm) };
    unsafe { mm_lock_seqcount_end(mm) };
    if unsafe { (*mm).__bindgen_anon_1.mm_lock_seq.sequence } == 0 {
        unsafe { bindings::__mm_reset_vma_seqcounts(mm) };
    }
    unsafe {
        bindings::up_write(core::ptr::addr_of_mut!(
            (*mm).__bindgen_anon_1.mmap_lock
        ))
    };
}

/// Bare x86 BUG(): ud2 even when CONFIG_BUG is off.
#[inline(always)]
unsafe fn bug() -> ! {
    unsafe { core::arch::asm!("ud2", options(noreturn, nostack, att_syntax)) }
}

/// Relocate a VMA downwards by shift bytes.
///
/// # Safety
///
/// Upstream-internal exec/stack relocation contract: the mmap write lock is
/// held and no VMA may exist between the old and relocated ranges.
#[no_mangle]
pub unsafe extern "C" fn relocate_vma_down(
    vma: *mut bindings::vm_area_struct,
    shift: c_ulong,
) -> c_int {
    let mm = unsafe { (*vma).vm_mm };
    let old_start = unsafe { vm_start(vma) };
    let old_end = unsafe { vm_end(vma) };
    let length = old_end.wrapping_sub(old_start);
    let new_start = old_start.wrapping_sub(shift);
    let new_end = old_end.wrapping_sub(shift);

    let mut vmi = unsafe { vma_iterator_init(mm, new_start) };
    let mut vmg: VmaMergeStruct = unsafe { core::mem::zeroed() };
    vmg.mm = mm;
    vmg.vmi = core::ptr::addr_of_mut!(vmi);
    vmg.start = new_start;
    vmg.end = old_end;
    vmg.vma_flags = 0;
    vmg.pgoff = unsafe { (*vma).vm_pgoff };
    vmg.anon_pgoff = unsafe { vma_start_anon_pgoff(vma) };
    vmg.state = 0; // VMA_MERGE_START

    let mut pmc = PagetableMoveControl {
        old: vma,
        new: vma,
        old_addr: old_start,
        old_end: old_start.wrapping_add(length),
        new_addr: new_start,
        len_in: length,
        need_rmap_locks: false,
        for_stack: false,
    };

    if new_start > new_end {
        unsafe { bug() };
    }

    if vma != unsafe { vma_next(core::ptr::addr_of_mut!(vmi)) } {
        return -EFAULT;
    }

    unsafe { vma_iter_prev_range(core::ptr::addr_of_mut!(vmi)) };
    vmg.target = vma;
    if unsafe { vma_expand(core::ptr::addr_of_mut!(vmg)) } != 0 {
        return -ENOMEM;
    }

    pmc.for_stack = true;
    if length != unsafe { move_page_tables(core::ptr::addr_of_mut!(pmc)) } {
        return -ENOMEM;
    }

    // struct mmu_gather tlb is upstream-uninitialized; tlb_gather_mmu()
    // performs the initialization.  MaybeUninit preserves that composition
    // exactly (no extra zeroing pass).
    let mut tlb: core::mem::MaybeUninit<MmuGatherStorage> = core::mem::MaybeUninit::uninit();
    let tlb_ptr = tlb.as_mut_ptr() as *mut bindings::mmu_gather;
    unsafe { bindings::tlb_gather_mmu(tlb_ptr, mm) };
    let next = unsafe { vma_next(core::ptr::addr_of_mut!(vmi)) };
    let ceiling = if next.is_null() {
        0
    } else {
        unsafe { vm_start(next) }
    };
    if new_end > old_start {
        unsafe { bindings::free_pgd_range(tlb_ptr, new_end, old_end, new_end, ceiling) };
    } else {
        unsafe { bindings::free_pgd_range(tlb_ptr, old_start, old_end, new_end, ceiling) };
    }
    unsafe { bindings::tlb_finish_mmu(tlb_ptr) };

    unsafe { vma_prev(core::ptr::addr_of_mut!(vmi)) };
    unsafe { vma_shrink(core::ptr::addr_of_mut!(vmi), vma, new_end) }
}

/// Establish the initial temporary exec stack VMA.
///
/// # Safety
///
/// Upstream exec setup contract: `vmap` and `top_mem_p` are valid output
/// pointers and `mm` is the exec-time mm being initialized.
#[no_mangle]
pub unsafe extern "C" fn create_init_stack_vma(
    mm: *mut bindings::mm_struct,
    vmap: *mut *mut bindings::vm_area_struct,
    top_mem_p: *mut c_ulong,
) -> c_int {
    // VMA_STACK_INCOMPLETE_SETUP: VMA_SEQ_READ_BIT | VMA_RAND_READ_BIT;
    // VMA_STACK_EARLY is empty when CONFIG_STACK_GROWSUP is off.
    let mut flags: c_ulong = (1usize << 15) | (1usize << 16);

    // The no-overlap VM_WARN_ON_ONCE is compile-time false in this
    // configuration and has no object machinery.
    let vma = unsafe { bindings::vm_area_alloc(mm) };
    if vma.is_null() {
        return -ENOMEM;
    }

    let err: c_int;
    if unsafe { mmap_write_lock_killable(mm) } != 0 {
        err = -EINTR;
        unsafe {
            *vmap = core::ptr::null_mut();
            bindings::vm_area_free(vma);
        }
        return err;
    }

    // ksm_execve(mm) is constant-zero with CONFIG_KSM off; its assignment
    // is dead before insert_vm_struct's exact assignment below.

    // VMA_STACK_FLAGS = READ|WRITE|TASK_EXEC|MAYREAD|MAYWRITE|MAYEXEC|
    // STACK|ACCOUNT.  TASK_EXEC is EXEC (bit 2) when READ_IMPLIES_EXEC is
    // present, otherwise READ (bit 0), which is already represented.
    let task_exec_mask = if unsafe { (*get_current()).personality } & READ_IMPLIES_EXEC != 0 {
        1usize << 2
    } else {
        1usize << 0
    };
    let stack_flags: c_ulong = (1usize << 0)
        | (1usize << 1)
        | task_exec_mask
        | (1usize << 4)
        | (1usize << 5)
        | (1usize << 6)
        | (1usize << 8)
        | (1usize << 20);
    flags |= stack_flags;

    unsafe {
        (*vma).vm_ops = core::ptr::null();
        set_vm_end(vma, task_size_max());
        set_vm_start(vma, vm_end(vma).wrapping_sub(PAGE_SIZE_C));
        // CONFIG_MEM_SOFT_DIRTY is off, so no VMA_SOFTDIRTY_BIT is added.
        (*vma).__bindgen_anon_2.vm_flags = flags;
        (*vma).vm_page_prot = bindings::vm_get_page_prot(flags);
    }

    err = unsafe { insert_vm_struct(mm, vma) };
    if err != 0 {
        // ksm_exit(mm) is empty with CONFIG_KSM off.
        unsafe { mmap_write_unlock(mm) };
        unsafe {
            *vmap = core::ptr::null_mut();
            bindings::vm_area_free(vma);
        }
        return err;
    }

    unsafe {
        // C's chained assignment evaluates the inner total_vm assignment
        // before the outer stack_vm store in the upstream object.
        (*mm).__bindgen_anon_1.total_vm = 1;
        (*mm).__bindgen_anon_1.stack_vm = 1;
        mmap_write_unlock(mm);
        *vmap = vma;
        *top_mem_p = vm_end(vma).wrapping_sub(core::mem::size_of::<*mut c_void>() as c_ulong);
    }
    0
}
