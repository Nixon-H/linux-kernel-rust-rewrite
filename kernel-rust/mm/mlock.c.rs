// SPDX-License-Identifier: GPL-2.0
//! mm/mlock.c — exact Rust transcription.
//!
//! Config-verified compositions for this build:
//! - CONFIG_MEMCG/NUMA unset: folio_lruvec() is always &contig_page_data
//!   .__lruvec at contig_page_data+0xf80, lru_lock at lruvec+0x50 (contig
//!   +0xfd0), and folio_matches_lruvec reduces to the single-node lruvec
//!   pointer equality test.
//! - CONFIG_VM_EVENT_COUNTERS unset: every __count_vm_events composition is
//!   empty; only the volatile flag reads that feed it survive.
//! - CONFIG_TRANSPARENT_HUGEPAGE unset: pmd_trans_huge_lock() is constant
//!   NULL and the entire huge-pmd side of mlock_pte_range compiles out.
//! - CONFIG_PREEMPT unset (PREEMPT_COUNT on): spin_lock/unlock are bare
//!   _raw_spin extern calls, while local_lock/unlock retain the preempt
//!   count inc/dec plus the conditional preempt_schedule_thunk slow path.
//! - CONFIG_MULTIUSER unset: capable(CAP_IPC_LOCK) is constant true, so
//!   can_do_mlock is the dead rlimit chain plus `return 1`, and every
//!   lock_limit comparison in do_mlock/mlockall/user_shm_lock is dead.
//! - CONFIG_SECRETMEM/FS_DAX/HUGETLB_PAGE unset: vma_is_secretmem,
//!   vma_is_dax and is_vm_hugetlb_page compile out of vma_supports_mlock.
//! - CONFIG_HIGHPTE unset: pte_unmap() is exactly rcu_read_unlock().
//! - struct offsets object-verified: vma vm_start+0, vm_end+8, vm_mm+0x10,
//!   vm_flags word+0x20, vm_lock_seq+0x28, __vm_anon_pgoff_lo+0x2c,
//!   vm_pgoff+0x50, __vm_anon_pgoff_hi+0x84; mm mm_mt+0x40, mmap_lock+0x90,
//!   mm_lock_seq+0xc8, locked_vm+0xe8, def_vma_flags+0x110; task mm+0x3c8,
//!   signal+0x5d0 then rlim+0x208, thread_info.flags+0, personality top byte
//!   +0x3fb; folio flags+0, lru+8, mlock_count+0x10, mapping+0x18,
//!   index+0x20, refcount+0x34, large-order byte+0x40; ucounts count+0x30.
//! - VMA flag bits: PFNMAP 10, MAYBE_GUARD 11, LOCKED 13, IO 14,
//!   DONTEXPAND 18, LOCKONFAULT 19, MIXEDMAP 28, DROPPABLE 40.
//! - Page flag bits: lru 5, head 6, active 8, swapbacked 17, unevictable 18,
//!   mlocked 20.  lru composition active+2*file with UNEVICTABLE=4; zone
//!   stat item lru+2, node stat item lru+0, NR_MLOCK 8, zone size 0x4c0.

#![allow(missing_docs)]
#![allow(improper_ctypes)]

use kernel::bindings;
use kernel::ffi::{c_int, c_long, c_uint, c_ulong, c_void};
use core::sync::atomic::{compiler_fence, Ordering};

unsafe extern "C" {
    fn mas_walk(mas: *mut bindings::ma_state) -> *mut c_void;
    fn mas_prev(mas: *mut bindings::ma_state, min: c_ulong) -> *mut c_void;
    fn mas_find(mas: *mut bindings::ma_state, max: c_ulong) -> *mut c_void;
    fn down_write_killable(sem: *mut c_void) -> c_int;
    fn up_write(sem: *mut c_void);
    fn __mm_reset_vma_seqcounts(mm: *mut bindings::mm_struct);
    fn __vma_start_write(vma: *mut bindings::vm_area_struct, state: c_int) -> c_int;
    fn vma_modify_flags(
        vmi: *mut bindings::vma_iterator,
        prev: *mut bindings::vm_area_struct,
        vma: *mut bindings::vm_area_struct,
        start: c_ulong,
        end: c_ulong,
        vma_flags: *mut bindings::vma_flags_t,
    ) -> *mut bindings::vm_area_struct;
    fn get_gate_vma(mm: *mut bindings::mm_struct) -> *mut bindings::vm_area_struct;
    fn lru_add_drain();
    fn walk_page_range_vma(
        vma: *mut bindings::vm_area_struct,
        start: c_ulong,
        end: c_ulong,
        ops: *const MmWalkOps,
        private: *mut c_void,
    ) -> c_int;
    fn __mm_populate(addr: c_ulong, len: c_ulong, ignore_errors: c_int) -> c_int;
    fn pte_offset_map_lock(
        mm: *mut bindings::mm_struct,
        pmd: *mut bindings::pmd_t,
        addr: c_ulong,
        ptl: *mut *mut bindings::spinlock_t,
    ) -> *mut bindings::pte_t;
    fn vm_normal_folio(
        vma: *mut bindings::vm_area_struct,
        addr: c_ulong,
        pte: bindings::pte_t,
    ) -> *mut bindings::folio;
    fn folio_pte_batch(
        folio: *mut bindings::folio,
        pte: *mut bindings::pte_t,
        ptent: bindings::pte_t,
        nr: c_uint,
    ) -> c_uint;
    fn folio_mapping(folio: *mut bindings::folio) -> *mut bindings::address_space;
    fn folios_put_refs(fbatch: *mut bindings::folio_batch, refs: *mut c_int);
    fn mod_node_page_state(pgdat: *mut bindings::pglist_data, item: c_int, delta: c_long);
    fn __mod_zone_page_state(zone: *mut bindings::zone, item: c_int, delta: c_long);
    fn mod_zone_page_state(zone: *mut bindings::zone, item: c_int, delta: c_long);
    fn _raw_spin_lock(lock: *mut bindings::raw_spinlock_t);
    fn _raw_spin_unlock(lock: *mut bindings::raw_spinlock_t);
    fn _raw_spin_lock_irq(lock: *mut bindings::raw_spinlock_t);
    fn _raw_spin_unlock_irq(lock: *mut bindings::raw_spinlock_t);
    fn __list_add_valid_or_report(
        new: *mut bindings::list_head,
        prev: *mut bindings::list_head,
        next: *mut bindings::list_head,
    ) -> bool;
    fn __list_del_entry_valid_or_report(entry: *mut bindings::list_head) -> bool;
    fn inc_rlimit_ucounts(ucounts: *mut bindings::ucounts, type_: c_int, v: c_long) -> c_long;
    fn dec_rlimit_ucounts(ucounts: *mut bindings::ucounts, type_: c_int, v: c_long);
    fn put_ucounts(ucounts: *mut bindings::ucounts);
    fn rcuref_get_slowpath(ref_: *mut c_void) -> bool;

    static lru_disable_count: c_int;
    static __per_cpu_offset: [c_ulong; 0];
    static contig_page_data: bindings::pglist_data;
}

const EPERM: c_int = 1;
const EINTR: c_int = 4;
const EAGAIN: c_int = 11;
const ENOMEM: c_int = 12;
const EFAULT: c_int = 14;
const EINVAL: c_int = 22;
const PAGE_SHIFT_C: c_ulong = 12;
const PAGE_SIZE_C: c_ulong = 0x1000;
const PAGE_MASK_LOW: c_ulong = 0xfff;
const TASK_UNINTERRUPTIBLE_C: c_int = 2;
const ERR_PTR_BASE: c_ulong = 0xfffffffffffff000;
const LONG_MAX_C: c_long = c_long::MAX;
const UCOUNT_RLIMIT_MEMLOCK_C: c_int = 3;
const MCL_CURRENT_C: c_int = 1;
const MCL_FUTURE_C: c_int = 2;
const MCL_ONFAULT_C: c_int = 4;
const MLOCK_ONFAULT_C: c_int = 1;
const PGWALK_WRLOCK_VERIFY_C: c_int = 2;
const ACTION_AGAIN_C: c_int = 2;

// VMA flag bit numbers.
const VMA_PFNMAP_BIT: c_ulong = 10;
const VMA_MAYBE_GUARD_BIT: c_ulong = 11;
const VMA_LOCKED_BIT: c_ulong = 13;
const VMA_IO_BIT: c_ulong = 14;
const VMA_DONTEXPAND_BIT: c_ulong = 18;
const VMA_LOCKONFAULT_BIT: c_ulong = 19;
const VMA_MIXEDMAP_BIT: c_ulong = 28;
const VMA_DROPPABLE_BIT: c_ulong = 40;

// Page flag bit numbers.
const PG_HEAD_BIT: u32 = 6;
const PG_ACTIVE_BIT: u32 = 8;
const PG_SWAPBACKED_BIT: u32 = 17;
const PG_UNEVICTABLE_BIT: u32 = 18;
const PG_MLOCKED_BIT: u32 = 20;

const LRU_UNEVICTABLE_C: c_int = 4;
const NR_MLOCK_C: c_int = 8;
const ZONE_SIZE_C: c_ulong = 0x4c0;

// Object-verified struct offsets.
const VMA_VM_START: usize = 0x0;
const VMA_VM_END: usize = 0x8;
const VMA_VM_MM: usize = 0x10;
const VMA_VM_FLAGS: usize = 0x20;
const VMA_VM_LOCK_SEQ: usize = 0x28;
const VMA_ANON_PGOFF_LO: usize = 0x2c;
const VMA_VM_PGOFF: usize = 0x50;
const VMA_ANON_PGOFF_HI: usize = 0x84;
const MM_MT: usize = 0x40;
const MM_MMAP_LOCK: usize = 0x90;
const MM_LOCK_SEQ: usize = 0xc8;
const MM_LOCKED_VM: usize = 0xe8;
const MM_DEF_VMA_FLAGS: usize = 0x110;
const TASK_MM: usize = 0x3c8;
const TASK_SIGNAL: usize = 0x5d0;
const SIGNAL_RLIM_MEMLOCK: usize = 0x208;
const TASK_PERSONALITY_HI: usize = 0x3fb;
const FOLIO_FLAGS: usize = 0x0;
const FOLIO_LRU: usize = 0x8;
const FOLIO_MLOCK_COUNT: usize = 0x10;
const FOLIO_MAPPING: usize = 0x18;
const FOLIO_INDEX: usize = 0x20;
const FOLIO_ORDER_BYTE: usize = 0x40;
const UCOUNTS_COUNT: usize = 0x30;
const PGDAT_LRUVEC: usize = 0xf80;
const LRUVEC_LRU_LOCK: usize = 0x50;
const MAPPING_FLAGS: usize = 0x68;
const AS_UNEVICTABLE_MASK: c_ulong = 0x8;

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

type TableEntryFn = unsafe extern "C" fn(*mut c_void, c_ulong, c_ulong, *mut MmWalk) -> c_int;

/// struct mm_walk_ops: eleven callback pointers followed by walk_lock.
#[repr(C)]
pub struct MmWalkOps {
    pub pgd_entry: Option<TableEntryFn>,
    pub p4d_entry: Option<TableEntryFn>,
    pub pud_entry: Option<TableEntryFn>,
    pub pmd_entry: Option<TableEntryFn>,
    pub pte_entry: Option<TableEntryFn>,
    pub pte_hole: Option<TableEntryFn>,
    pub hugetlb_entry: Option<TableEntryFn>,
    pub test_walk: Option<TableEntryFn>,
    pub pre_vma: Option<TableEntryFn>,
    pub post_vma: Option<TableEntryFn>,
    pub install_pte: Option<TableEntryFn>,
    pub walk_lock: c_int,
}

#[repr(C, align(32))]
struct AlignedMmWalkOps(MmWalkOps);

const _: () = assert!(core::mem::size_of::<MmWalkOps>() == 0x60);
const _: () = assert!(core::mem::size_of::<MmWalk>() == 0x30);

/// Read current through x86's %gs-based const per-cpu alias.
#[inline(always)]
unsafe fn current_task() -> *mut c_void {
    let out: u64;
    unsafe {
        core::arch::asm!(
            "movq %gs:const_current_task(%rip), {out}",
            out = out(reg) out,
            options(nostack, att_syntax),
        );
    }
    out as *mut c_void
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

/// rcu_read_unlock()/preempt_enable() slow-path composition, outlined exactly
/// like the pristine local helper: decrement then conditional thunk call.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn __rcu_read_unlock() {
    unsafe {
        core::arch::asm!(
            "decq %gs:__preempt_count(%rip)",
            "jne 1f",
            "call preempt_schedule_thunk",
            "1:",
            options(att_syntax, nostack),
        );
    }
}

/// preempt_enable() — inlined decrement-and-test plus conditional thunk.
#[inline(always)]
unsafe fn preempt_enable() {
    unsafe {
        compiler_fence(Ordering::SeqCst);
        core::arch::asm!(
            "decq %gs:__preempt_count(%rip)",
            "jne 1f",
            "call preempt_schedule_thunk",
            "1:",
            options(att_syntax, nostack),
        );
    }
}

/// preempt_disable() — increment only (non-preempt config keeps the count).
#[inline(always)]
unsafe fn preempt_disable() {
    unsafe {
        core::arch::asm!(
            "incq %gs:__preempt_count(%rip)",
            options(att_syntax, nostack),
        );
        compiler_fence(Ordering::SeqCst);
    }
}

#[inline(always)]
unsafe fn read_volatile_u64(ptr: *const u8) -> c_ulong {
    unsafe { core::ptr::read_volatile(ptr as *const c_ulong) }
}

#[inline(always)]
unsafe fn vma_flags_word(vma: *const bindings::vm_area_struct) -> c_ulong {
    unsafe { read_volatile_u64((vma as *const u8).add(VMA_VM_FLAGS)) }
}

#[inline(always)]
unsafe fn set_vma_flags_word(vma: *mut bindings::vm_area_struct, value: c_ulong) {
    unsafe {
        core::ptr::write_volatile((vma as *mut u8).add(VMA_VM_FLAGS) as *mut c_ulong, value)
    };
}

#[inline(always)]
unsafe fn vm_start(vma: *const bindings::vm_area_struct) -> c_ulong {
    unsafe { core::ptr::read_volatile((vma as *const u8).add(VMA_VM_START) as *const c_ulong) }
}

#[inline(always)]
unsafe fn vm_end(vma: *const bindings::vm_area_struct) -> c_ulong {
    unsafe { core::ptr::read_volatile((vma as *const u8).add(VMA_VM_END) as *const c_ulong) }
}

/// vma_overwrite_flags(): preserve the atomic MAYBE_GUARD bit (11) from the
/// old word while taking every other bit from the new word; single WRITE_ONCE.
#[inline(never)]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn vma_overwrite_flags(vma: *mut bindings::vm_area_struct, new_flags: c_ulong) {
    let atomic_mask: c_ulong = 1 << VMA_MAYBE_GUARD_BIT;
    let old = unsafe { vma_flags_word(vma) } & atomic_mask;
    let value = (new_flags & !atomic_mask) | old;
    unsafe { set_vma_flags_word(vma, value) };
}

/// list_del() with the DEBUG_LIST validity-report composition; both poisons
/// written afterwards, POISON2 as POISON1+0x22 like the pristine constant
/// folding.
#[inline(never)]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn list_del(entry: *mut bindings::list_head) {
    unsafe {
        if __list_del_entry_valid_or_report(entry) {
            let next = (*entry).next;
            let prev = (*entry).prev;
            (*next).prev = prev;
            (*prev).next = next;
        }
        (*entry).next = 0xdead000000000100usize as *mut bindings::list_head;
        (*entry).prev = 0xdead000000000122usize as *mut bindings::list_head;
    }
}

/// list_add() with the DEBUG_LIST validity-report composition.
#[inline(always)]
unsafe fn list_add(new: *mut bindings::list_head, head: *mut bindings::list_head) {
    unsafe {
        let next = (*head).next;
        if !__list_add_valid_or_report(new, head, next) {
            return;
        }
        (*next).prev = new;
        (*new).next = next;
        (*new).prev = head;
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*head).next), new);
    }
}

/// mmap_write_lock_killable(): down_write_killable plus the seqcount begin.
#[inline(never)]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn mmap_write_lock_killable(mm: *mut bindings::mm_struct) -> c_int {
    let ret = unsafe {
        down_write_killable((mm as *mut u8).add(MM_MMAP_LOCK) as *mut c_void)
    };
    if ret == 0 {
        // mm_lock_seqcount_begin(): increment then x86 compiler barrier.
        unsafe {
            let seq = (mm as *mut u8).add(MM_LOCK_SEQ) as *mut u32;
            *seq = (*seq).wrapping_add(1);
        }
        compiler_fence(Ordering::Release);
    }
    ret
}

/// mmap_write_unlock(): seqcount end with the wraparound reset, then up_write.
#[inline(never)]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn mmap_write_unlock(mm: *mut bindings::mm_struct) {
    compiler_fence(Ordering::Release);
    unsafe {
        let seq = (mm as *mut u8).add(MM_LOCK_SEQ) as *mut u32;
        *seq = (*seq).wrapping_add(1);
        if *seq == 0 {
            __mm_reset_vma_seqcounts(mm);
        }
        up_write((mm as *mut u8).add(MM_MMAP_LOCK) as *mut c_void);
    }
}

/// vma_start_write(): skip the slow call when the VMA seqcount already equals
/// the mm seqcount; otherwise TASK_UNINTERRUPTIBLE (2).
#[inline(never)]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn vma_start_write(vma: *mut bindings::vm_area_struct) {
    unsafe {
        let mm = core::ptr::read_volatile((vma as *const u8).add(VMA_VM_MM) as *const *mut bindings::mm_struct);
        let mm_seq = core::ptr::read_volatile((mm as *const u8).add(MM_LOCK_SEQ) as *const u32);
        let vma_seq = core::ptr::read_volatile((vma as *const u8).add(VMA_VM_LOCK_SEQ) as *const u32);
        if vma_seq != mm_seq {
            __vma_start_write(vma, TASK_UNINTERRUPTIBLE_C);
        }
    }
}

/// VMA_ITERATOR(vmi, mm, addr): tree/index/status initialization with all
/// other ma_state fields zero.
#[inline(always)]
unsafe fn vma_iterator_init(
    mm: *mut bindings::mm_struct,
    addr: c_ulong,
) -> bindings::vma_iterator {
    let mut vmi: bindings::vma_iterator = unsafe { core::mem::zeroed() };
    vmi.mas.tree = unsafe { (mm as *mut u8).add(MM_MT) } as *mut bindings::maple_tree;
    vmi.mas.index = addr;
    vmi.mas.status = bindings::maple_status_ma_start;
    vmi
}

#[inline(always)]
unsafe fn vma_iter_load(vmi: *mut bindings::vma_iterator) -> *mut bindings::vm_area_struct {
    unsafe { mas_walk(core::ptr::addr_of_mut!((*vmi).mas)) as *mut bindings::vm_area_struct }
}

#[inline(always)]
unsafe fn vma_prev(vmi: *mut bindings::vma_iterator) -> *mut bindings::vm_area_struct {
    unsafe { mas_prev(core::ptr::addr_of_mut!((*vmi).mas), 0) as *mut bindings::vm_area_struct }
}

/// vma_find(): mas_find with end-1.
#[inline(always)]
unsafe fn vma_find(vmi: *mut bindings::vma_iterator, max: c_ulong) -> *mut bindings::vm_area_struct {
    unsafe {
        mas_find(
            core::ptr::addr_of_mut!((*vmi).mas),
            max.wrapping_sub(1),
        ) as *mut bindings::vm_area_struct
    }
}

/// vma_next(): mas_find with ULONG_MAX unmodified.
#[inline(always)]
unsafe fn vma_next(vmi: *mut bindings::vma_iterator) -> *mut bindings::vm_area_struct {
    unsafe { mas_find(core::ptr::addr_of_mut!((*vmi).mas), c_ulong::MAX) as *mut bindings::vm_area_struct }
}

/// test_bit() composition — volatile read, shift, mask.
#[inline(always)]
unsafe fn test_bit64(nr: u32, addr: *const c_ulong) -> bool {
    let v = unsafe { core::ptr::read_volatile(addr) };
    v.wrapping_shr(nr) & 1 != 0
}

/// folio->flags volatile word.
#[inline(always)]
unsafe fn folio_flags(folio: *const bindings::folio) -> c_ulong {
    unsafe { core::ptr::read_volatile((folio as *const u8).add(FOLIO_FLAGS) as *const c_ulong) }
}

/// folio_nr_pages() — 1 << order for large folios, order byte at +0x40.
#[inline(never)]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn folio_nr_pages(folio: *const bindings::folio) -> c_long {
    let flags = unsafe { folio_flags(folio) };
    let mut nr: c_long = 1;
    if flags & 0x40 != 0 {
        let order = unsafe {
            core::ptr::read_volatile((folio as *const u8).add(FOLIO_ORDER_BYTE))
        };
        nr = (1i64 as c_long).wrapping_shl(order as u32);
    }
    nr
}

/// can_do_mlock() — capable() is constant true in this !MULTIUSER config, so
/// only the volatile rlimit chain loads survive ahead of the constant return.
///
/// # Safety
///
/// Implements the upstream contract; exported non-GPL exactly like upstream.
#[inline(never)]
#[no_mangle]
pub unsafe extern "C" fn can_do_mlock() -> bool {
    let current = unsafe { current_task() };
    // rlimit(RLIMIT_MEMLOCK): plain signal-pointer load feeding the volatile
    // READ_ONCE of rlim_cur; both survive exactly like the pristine object.
    let signal = unsafe {
        core::ptr::read_volatile((current as *const u8).add(TASK_SIGNAL) as *const *mut c_void)
    };
    let _value = unsafe {
        core::ptr::read_volatile((signal as *const u8).add(SIGNAL_RLIM_MEMLOCK) as *const c_ulong)
    };
    true
}

/// rlimit(RLIMIT_MEMLOCK) as a standalone value feed; the use sites fold to
/// dead code because capable() is constant true, but the volatile loads stay.
#[inline(always)]
unsafe fn rlimit_memlock_dead() -> c_ulong {
    let current = unsafe { current_task() };
    let signal = unsafe {
        core::ptr::read_volatile((current as *const u8).add(TASK_SIGNAL) as *const *mut c_void)
    };
    unsafe {
        core::ptr::read_volatile((signal as *const u8).add(SIGNAL_RLIM_MEMLOCK) as *const c_ulong)
    }
}

/// capable(CAP_IPC_LOCK) — constant true with CONFIG_MULTIUSER unset.
#[inline(always)]
unsafe fn capable_ipc_lock() -> bool {
    true
}

/// folio_test_bit helpers via volatile reads.
#[inline(always)]
unsafe fn folio_test_bit(folio: *const bindings::folio, bit: u32) -> bool {
    unsafe { test_bit64(bit, (folio as *const u8).add(FOLIO_FLAGS) as *const c_ulong) }
}

/// folio_test_clear_lru() — lock btrq $5 with the carry flag captured.
#[inline(always)]
unsafe fn folio_test_clear_lru(folio: *mut bindings::folio) -> bool {
    let mut oldbit: u8;
    unsafe {
        core::arch::asm!(
            "lock btrq $0x5, ({mem})",
            "setc {old}",
            mem = in(reg) (folio as *mut u8).add(FOLIO_FLAGS),
            old = out(reg_byte) oldbit,
            options(att_syntax, nostack),
        );
    }
    oldbit != 0
}

/// folio_test_clear_mlocked() — lock btrq $0x14 with the carry flag captured.
#[inline(always)]
unsafe fn folio_test_clear_mlocked(folio: *mut bindings::folio) -> bool {
    let mut oldbit: u8;
    unsafe {
        core::arch::asm!(
            "lock btrq $0x14, ({mem})",
            "setc {old}",
            mem = in(reg) (folio as *mut u8).add(FOLIO_FLAGS),
            old = out(reg_byte) oldbit,
            options(att_syntax, nostack),
        );
    }
    oldbit != 0
}

/// folio_test_set_mlocked() — lock btsq $0x14 with the carry flag captured.
#[inline(always)]
unsafe fn folio_test_set_mlocked(folio: *mut bindings::folio) -> bool {
    let mut oldbit: u8;
    unsafe {
        core::arch::asm!(
            "lock btsq $0x14, ({mem})",
            "setc {old}",
            mem = in(reg) (folio as *mut u8).add(FOLIO_FLAGS),
            old = out(reg_byte) oldbit,
            options(att_syntax, nostack),
        );
    }
    oldbit != 0
}

/// folio_set_lru() — lock orb $0x20 on flags byte 0.
#[inline(always)]
unsafe fn folio_set_lru(folio: *mut bindings::folio) {
    unsafe {
        core::arch::asm!(
            "lock orb $0x20, ({mem})",
            mem = in(reg) folio as *mut u8,
            options(att_syntax, nostack),
        );
    }
}

/// folio_set_unevictable() — lock orb $0x4 on flags byte 2 (bit 18).
#[inline(always)]
unsafe fn folio_set_unevictable(folio: *mut bindings::folio) {
    unsafe {
        core::arch::asm!(
            "lock orb $0x4, 0x2({mem})",
            mem = in(reg) folio as *mut u8,
            options(att_syntax, nostack),
        );
    }
}

/// folio_clear_unevictable() — lock andb $0xfb on flags byte 2 (bit 18).
#[inline(always)]
unsafe fn folio_clear_unevictable(folio: *mut bindings::folio) {
    unsafe {
        core::arch::asm!(
            "lock andb $0xfb, 0x2({mem})",
            mem = in(reg) folio as *mut u8,
            options(att_syntax, nostack),
        );
    }
}

/// folio_clear_active() — lock andb $0xfe on flags byte 1 (bit 8).
#[inline(always)]
unsafe fn folio_clear_active(folio: *mut bindings::folio) {
    unsafe {
        core::arch::asm!(
            "lock andb $0xfe, 0x1({mem})",
            mem = in(reg) folio as *mut u8,
            options(att_syntax, nostack),
        );
    }
}

/// folio_set_mlocked() — lock orb $0x10 on flags byte 2 (bit 20).
#[inline(always)]
unsafe fn folio_set_mlocked(folio: *mut bindings::folio) {
    unsafe {
        core::arch::asm!(
            "lock orb $0x10, 0x2({mem})",
            mem = in(reg) folio as *mut u8,
            options(att_syntax, nostack),
        );
    }
}

/// folio_get() — lock incl on the refcount word at +0x34.
#[inline(always)]
unsafe fn folio_get(folio: *mut bindings::folio) {
    unsafe {
        core::arch::asm!(
            "lock incl 0x34({mem})",
            mem = in(reg) folio as *mut u8,
            options(att_syntax, nostack),
        );
    }
}

/// folio_evictable() — rcu-protected mapping/unevictable plus mlocked test.
#[inline(never)]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn folio_evictable(folio: *mut bindings::folio) -> bool {
    unsafe {
        rcu_read_lock();
        let mapping = folio_mapping(folio);
        let mut unevictable = false;
        if !mapping.is_null() {
            let aflags = core::ptr::read_volatile(
                (mapping as *const u8).add(MAPPING_FLAGS) as *const c_ulong,
            );
            if aflags & AS_UNEVICTABLE_MASK != 0 {
                unevictable = true;
            }
        }
        // ret = !mapping_unevictable && !folio_test_mlocked, short-circuited.
        let ret = if unevictable {
            false
        } else {
            !test_bit64(
                PG_MLOCKED_BIT,
                (folio as *const u8).add(FOLIO_FLAGS) as *const c_ulong,
            )
        };
        __rcu_read_unlock();
        ret
    }
}

/// folio_lruvec_relock_irq() — memcg/NUMA-off constant-folded composition:
/// the only possible lruvec is contig_page_data.__lruvec.
#[inline(never)]
unsafe fn folio_lruvec_relock_irq(
    _folio: *mut bindings::folio,
    locked_lruvec: *mut bindings::lruvec,
) -> *mut bindings::lruvec {
    unsafe {
        let node_lruvec = (core::ptr::addr_of!(contig_page_data) as *mut u8).add(PGDAT_LRUVEC)
            as *mut bindings::lruvec;
        if !locked_lruvec.is_null() {
            if locked_lruvec == node_lruvec {
                return locked_lruvec;
            }
            _raw_spin_unlock_irq(
                (locked_lruvec as *mut u8).add(LRUVEC_LRU_LOCK) as *mut bindings::raw_spinlock_t,
            );
            __rcu_read_unlock();
        }
        rcu_read_lock();
        _raw_spin_lock_irq(
            (core::ptr::addr_of!(contig_page_data) as *mut u8)
                .add(PGDAT_LRUVEC + LRUVEC_LRU_LOCK) as *mut bindings::raw_spinlock_t,
        );
        node_lruvec
    }
}

/// folio_lru_list() — UNEVICTABLE(4) or active+2*file composition.
#[inline(always)]
unsafe fn folio_lru_list(folio: *const bindings::folio) -> c_int {
    let flags = unsafe { folio_flags(folio) };
    if flags.wrapping_shr(PG_UNEVICTABLE_BIT) & 1 != 0 {
        return LRU_UNEVICTABLE_C;
    }
    let active = (flags.wrapping_shr(PG_ACTIVE_BIT) & 1) as c_int;
    let file = 1 - (flags.wrapping_shr(PG_SWAPBACKED_BIT) & 1) as c_int;
    active + 2 * file
}

/// folio_zonenum() — top two flag bits (ZONES_WIDTH 2, NUMA off).
#[inline(always)]
unsafe fn folio_zonenum(folio: *const bindings::folio) -> c_ulong {
    (unsafe { folio_flags(folio) }) >> 0x3e
}

/// update_lru_size() — memcg-off composition: mod_node_page_state on the
/// pgdat plus __mod_zone_page_state on node_zones[zid].
#[inline(always)]
unsafe fn update_lru_size(
    lruvec: *mut bindings::lruvec,
    lru: c_int,
    zid: c_ulong,
    nr_pages: c_long,
) {
    unsafe {
        let pgdat = (lruvec as *mut u8).sub(PGDAT_LRUVEC) as *mut bindings::pglist_data;
        mod_node_page_state(pgdat, lru, nr_pages);
        let zone = (pgdat as *mut u8)
            .wrapping_add((zid as usize).wrapping_mul(ZONE_SIZE_C as usize))
            as *mut bindings::zone;
        __mod_zone_page_state(zone, lru + 2, nr_pages);
    }
}

/// lruvec_del_folio() — LRU_GEN-off composition.
#[inline(always)]
unsafe fn lruvec_del_folio(lruvec: *mut bindings::lruvec, folio: *mut bindings::folio) {
    unsafe {
        let lru = folio_lru_list(folio);
        if lru != LRU_UNEVICTABLE_C {
            list_del((folio as *mut u8).add(FOLIO_LRU) as *mut bindings::list_head);
        }
        let nr = folio_nr_pages(folio);
        update_lru_size(lruvec, lru, folio_zonenum(folio), nr.wrapping_neg());
    }
}

/// lruvec_add_folio() — LRU_GEN-off composition.
#[inline(always)]
unsafe fn lruvec_add_folio(lruvec: *mut bindings::lruvec, folio: *mut bindings::folio) {
    unsafe {
        let lru = folio_lru_list(folio);
        let nr = folio_nr_pages(folio);
        update_lru_size(lruvec, lru, folio_zonenum(folio), nr);
        if lru != LRU_UNEVICTABLE_C {
            let head = (lruvec as *mut u8).wrapping_add((lru as usize) << 4) as *mut bindings::list_head;
            list_add(
                (folio as *mut u8).add(FOLIO_LRU) as *mut bindings::list_head,
                head,
            );
        }
    }
}

/// zone_stat_mod_folio() — mod_zone_page_state on the flag-derived zone.
#[inline(always)]
unsafe fn zone_stat_mod_folio(folio: *mut bindings::folio, item: c_int, nr: c_long) {
    unsafe {
        let zid = folio_zonenum(folio);
        let zone = (core::ptr::addr_of!(contig_page_data) as *mut u8)
            .wrapping_add((zid as usize).wrapping_mul(ZONE_SIZE_C as usize))
            as *mut bindings::zone;
        mod_zone_page_state(zone, item, nr);
    }
}

/// __mlock_folio() — exact upstream.
#[inline(always)]
unsafe fn __mlock_folio(
    folio: *mut bindings::folio,
    lruvec: *mut bindings::lruvec,
) -> *mut bindings::lruvec {
    unsafe {
        let mut lruvec = lruvec;
        if !folio_test_clear_lru(folio) {
            return lruvec;
        }
        lruvec = folio_lruvec_relock_irq(folio, lruvec);
        if folio_evictable(folio) {
            if folio_test_bit(folio, PG_UNEVICTABLE_BIT) {
                lruvec_del_folio(lruvec, folio);
                folio_clear_unevictable(folio);
                lruvec_add_folio(lruvec, folio);
                // __count_vm_events(UNEVICTABLE_PGRESCUED) is empty.
            }
            folio_set_lru(folio);
            return lruvec;
        }
        if folio_test_bit(folio, PG_UNEVICTABLE_BIT) {
            if folio_test_bit(folio, PG_MLOCKED_BIT) {
                let mc = (folio as *mut u8).add(FOLIO_MLOCK_COUNT) as *mut c_int;
                *mc = (*mc).wrapping_add(1);
            }
            folio_set_lru(folio);
            return lruvec;
        }
        lruvec_del_folio(lruvec, folio);
        folio_clear_active(folio);
        folio_set_unevictable(folio);
        let mlocked = folio_test_bit(folio, PG_MLOCKED_BIT) as c_int;
        core::ptr::write_volatile(
            (folio as *mut u8).add(FOLIO_MLOCK_COUNT) as *mut c_int,
            mlocked,
        );
        lruvec_add_folio(lruvec, folio);
        // __count_vm_events(UNEVICTABLE_PGCULLED) is empty.
        folio_set_lru(folio);
        lruvec
    }
}

/// __mlock_new_folio() — exact upstream.
#[inline(always)]
unsafe fn __mlock_new_folio(
    folio: *mut bindings::folio,
    lruvec: *mut bindings::lruvec,
) -> *mut bindings::lruvec {
    unsafe {
        let mut lruvec = folio_lruvec_relock_irq(folio, lruvec);
        if !folio_evictable(folio) {
            folio_set_unevictable(folio);
            let mlocked = folio_test_bit(folio, PG_MLOCKED_BIT) as c_int;
            core::ptr::write_volatile(
                (folio as *mut u8).add(FOLIO_MLOCK_COUNT) as *mut c_int,
                mlocked,
            );
            // __count_vm_events(UNEVICTABLE_PGCULLED) is empty.
        }
        lruvec_add_folio(lruvec, folio);
        folio_set_lru(folio);
        let out = lruvec;
        lruvec = out;
        lruvec
    }
}

/// __munlock_folio() — exact upstream.
#[inline(always)]
unsafe fn __munlock_folio(
    folio: *mut bindings::folio,
    lruvec: *mut bindings::lruvec,
) -> *mut bindings::lruvec {
    unsafe {
        let mut lruvec = lruvec;
        let nr_pages = folio_nr_pages(folio);
        let mut isolated = false;
        let mut skip_isolated = false;
        if !folio_test_clear_lru(folio) {
            skip_isolated = true;
        } else {
            isolated = true;
            lruvec = folio_lruvec_relock_irq(folio, lruvec);
            if folio_test_bit(folio, PG_UNEVICTABLE_BIT) {
                let mc = (folio as *mut u8).add(FOLIO_MLOCK_COUNT) as *mut c_int;
                let mut count = core::ptr::read_volatile(mc);
                if count != 0 {
                    count = count.wrapping_sub(1);
                    core::ptr::write_volatile(mc, count);
                    if count != 0 {
                        folio_set_lru(folio);
                        return lruvec;
                    }
                }
            }
        }

        // munlock: clear mlocked first; evictable is checked after clearing.
        if folio_test_clear_mlocked(folio) {
            zone_stat_mod_folio(folio, NR_MLOCK_C, nr_pages.wrapping_neg());
            if isolated || !folio_test_bit(folio, PG_UNEVICTABLE_BIT) {
                // __count_vm_events(UNEVICTABLE_PGMUNLOCKED) is empty.
            } else {
                // __count_vm_events(UNEVICTABLE_PGSTRANDED) is empty.
            }
        }

        if isolated
            && folio_test_bit(folio, PG_UNEVICTABLE_BIT)
            && folio_evictable(folio)
        {
            lruvec_del_folio(lruvec, folio);
            folio_clear_unevictable(folio);
            lruvec_add_folio(lruvec, folio);
            // __count_vm_events(UNEVICTABLE_PGRESCUED) is empty.
        }
        if isolated && !skip_isolated {
            folio_set_lru(folio);
        }
        lruvec
    }
}

/// this_cpu pointer to the per-cpu mlock batch; the lea carries the exact
/// section-relative .data..percpu relocation through the assembler.
#[inline(always)]
unsafe fn this_cpu_fbatch() -> *mut u8 {
    let ptr: *mut u8;
    unsafe {
        core::arch::asm!(
            "movq %gs:this_cpu_off(%rip), %rax",
            "lea mlock_fbatch(%rax), %rax",
            out("rax") ptr,
            options(nostack, att_syntax),
        );
    }
    ptr
}

/// per_cpu pointer to another cpu's batch through __per_cpu_offset.
#[inline(always)]
unsafe fn per_cpu_fbatch(cpu: c_int) -> *mut u8 {
    unsafe {
        let idx = cpu as i64 as usize;
        let base = core::ptr::read_volatile((core::ptr::addr_of!(__per_cpu_offset) as *const c_ulong).add(idx));
        (core::ptr::addr_of!(mlock_fbatch_storage) as usize).wrapping_add(base as usize) as *mut u8
    }
}

unsafe extern "C" {
    // Storage defined in the global_asm per-cpu emission below; the symbol is
    // only used for its relative placement in that emission.
    #[link_name = "mlock_fbatch"]
    static mlock_fbatch_storage: u8;
}

/// mlock_folio_batch() — exact upstream batch drain composition.
#[inline(never)]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn mlock_folio_batch(fbatch: *mut u8) {
    unsafe {
        let mut lruvec: *mut bindings::lruvec = core::ptr::null_mut();
        let count = core::ptr::read_volatile(fbatch) as c_int;
        let mut i: c_int = 0;
        while i < count {
            let slot = fbatch.add(8).add((i as usize) << 3) as *mut *mut bindings::folio;
            let encoded = core::ptr::read_volatile(slot) as usize as c_ulong;
            let mlock = encoded & 3;
            let folio = (encoded - mlock) as *mut bindings::folio;
            core::ptr::write_volatile(slot, folio);

            if mlock & 1 != 0 {
                lruvec = __mlock_folio(folio, lruvec);
            } else if mlock & 2 != 0 {
                lruvec = __mlock_new_folio(folio, lruvec);
            } else {
                lruvec = __munlock_folio(folio, lruvec);
            }
            i = i.wrapping_add(1);
        }

        if !lruvec.is_null() {
            _raw_spin_unlock_irq(
                (lruvec as *mut u8).add(LRUVEC_LRU_LOCK) as *mut bindings::raw_spinlock_t,
            );
            __rcu_read_unlock();
        }
        folios_put_refs(
            fbatch as *mut bindings::folio_batch,
            core::ptr::null_mut(),
        );
    }
}

/// folio_batch_count() — nr byte at offset 0.
#[inline(always)]
unsafe fn fbatch_count(fbatch: *const u8) -> c_int {
    unsafe { core::ptr::read_volatile(fbatch) as c_int }
}

/// folio_batch_add() — store entry at 8+nr*8, increment nr byte, return the
/// remaining space exactly like upstream (FOLIO_BATCH_SIZE - nr).
#[inline(always)]
unsafe fn fbatch_add(fbatch: *mut u8, entry: *mut bindings::folio) -> c_int {
    unsafe {
        let nr = core::ptr::read_volatile(fbatch) as c_int;
        let slot = fbatch.add(8).add((nr as usize) << 3) as *mut *mut bindings::folio;
        core::ptr::write_volatile(slot, entry);
        core::ptr::write_volatile(fbatch, (nr + 1) as u8);
        31 - (nr + 1)
    }
}

/// folio_may_be_lru_cached() — !folio_test_large: head bit 6 test.
#[inline(always)]
unsafe fn folio_may_be_lru_cached(folio: *mut bindings::folio) -> bool {
    (unsafe { folio_flags(folio) }) & 0x40 == 0
}

/// lru_cache_disabled() — plain extern counter read.
#[inline(always)]
unsafe fn lru_cache_disabled() -> bool {
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!(lru_disable_count)) != 0 }
}

/// mlock_drain_local().
///
/// # Safety
///
/// Implements the upstream contract.
#[no_mangle]
pub unsafe extern "C" fn mlock_drain_local() {
    unsafe {
        preempt_disable();
        let fbatch = this_cpu_fbatch();
        if fbatch_count(fbatch) != 0 {
            mlock_folio_batch(fbatch);
        }
        preempt_enable();
    }
}

/// mlock_drain_remote().  WARN_ON_ONCE emits no object code in this config;
/// the cpu_online bit test remains evaluated exactly like upstream.
///
/// # Safety
///
/// Implements the upstream contract.
#[no_mangle]
pub unsafe extern "C" fn mlock_drain_remote(cpu: c_int) {
    unsafe {
        // WARN_ON_ONCE(cpu_online(cpu)): the warn machinery is object-empty,
        // but the x86 bitop bt composition remains evaluated exactly like
        // upstream's cpumask_test_cpu.
        core::arch::asm!(
            "btq {c}, __cpu_online_mask(%rip)",
            c = in(reg) cpu as u32 as u64,
            options(att_syntax, nostack),
        );
        let fbatch = per_cpu_fbatch(cpu);
        if fbatch_count(fbatch) != 0 {
            mlock_folio_batch(fbatch);
        }
    }
}

/// need_mlock_drain().
///
/// # Safety
///
/// Implements the upstream contract.
#[no_mangle]
pub unsafe extern "C" fn need_mlock_drain(cpu: c_int) -> bool {
    unsafe { fbatch_count(per_cpu_fbatch(cpu)) != 0 }
}

/// mlock_folio() — exact upstream.
///
/// # Safety
///
/// Implements the upstream contract.
#[no_mangle]
pub unsafe extern "C" fn mlock_folio(folio: *mut bindings::folio) {
    unsafe {
        preempt_disable();
        let fbatch = this_cpu_fbatch();

        if !folio_test_set_mlocked(folio) {
            let nr_pages = folio_nr_pages(folio);
            zone_stat_mod_folio(folio, NR_MLOCK_C, nr_pages);
            // __count_vm_events(UNEVICTABLE_PGMLOCKED) is empty.
        }

        folio_get(folio);
        let encoded = (folio as usize).wrapping_add(1) as *mut bindings::folio;
        if fbatch_add(fbatch, encoded) == 0
            || !folio_may_be_lru_cached(folio)
            || lru_cache_disabled()
        {
            mlock_folio_batch(fbatch);
        }
        preempt_enable();
    }
}

/// mlock_new_folio() — exact upstream.
///
/// # Safety
///
/// Implements the upstream contract.
#[no_mangle]
pub unsafe extern "C" fn mlock_new_folio(folio: *mut bindings::folio) {
    unsafe {
        let nr_pages = folio_nr_pages(folio);
        preempt_disable();
        let fbatch = this_cpu_fbatch();
        folio_set_mlocked(folio);

        zone_stat_mod_folio(folio, NR_MLOCK_C, nr_pages);
        // __count_vm_events(UNEVICTABLE_PGMLOCKED) is empty.

        folio_get(folio);
        let encoded = (folio as usize).wrapping_add(2) as *mut bindings::folio;
        if fbatch_add(fbatch, encoded) == 0
            || !folio_may_be_lru_cached(folio)
            || lru_cache_disabled()
        {
            mlock_folio_batch(fbatch);
        }
        preempt_enable();
    }
}

/// munlock_folio() — exact upstream.
///
/// # Safety
///
/// Implements the upstream contract.
#[no_mangle]
pub unsafe extern "C" fn munlock_folio(folio: *mut bindings::folio) {
    unsafe {
        preempt_disable();
        let fbatch = this_cpu_fbatch();
        folio_get(folio);
        if fbatch_add(fbatch, folio) == 0
            || !folio_may_be_lru_cached(folio)
            || lru_cache_disabled()
        {
            mlock_folio_batch(fbatch);
        }
        preempt_enable();
    }
}

/// folio_mlock_step() — exact upstream inline.
#[inline(always)]
unsafe fn folio_mlock_step(
    folio: *mut bindings::folio,
    pte: *mut bindings::pte_t,
    addr: c_ulong,
    end: c_ulong,
) -> c_uint {
    unsafe {
        let count = ((end.wrapping_sub(addr)) >> PAGE_SHIFT_C) as c_uint;
        let ptent = core::ptr::read_volatile(pte);
        if !folio_test_bit(folio, PG_HEAD_BIT) {
            return 1;
        }
        folio_pte_batch(folio, pte, ptent, count)
    }
}

/// in_range() — unsigned wraparound comparison.
#[inline(always)]
fn in_range(value: c_ulong, start: c_ulong, len: c_ulong) -> bool {
    value.wrapping_sub(start) < len
}

/// folio_size() — PAGE_SIZE << order for large folios.
#[inline(always)]
unsafe fn folio_size(folio: *const bindings::folio) -> c_ulong {
    let mut order: u32 = 0;
    if (unsafe { folio_flags(folio) }) & 0x40 != 0 {
        order = unsafe { core::ptr::read_volatile((folio as *const u8).add(FOLIO_ORDER_BYTE)) as u32 };
    }
    PAGE_SIZE_C.wrapping_shl(order)
}

/// folio_within_range() — exact upstream composition.
#[inline(always)]
unsafe fn folio_within_range(
    folio: *mut bindings::folio,
    vma: *mut bindings::vm_area_struct,
    start: c_ulong,
    end: c_ulong,
) -> bool {
    unsafe {
        let vma_pglen = (vm_end(vma).wrapping_sub(vm_start(vma))) >> PAGE_SHIFT_C;
        if start > end {
            return false;
        }
        let pgoff_folio = core::ptr::read_volatile(
            (folio as *const u8).add(FOLIO_INDEX) as *const c_ulong,
        );
        let mapping = core::ptr::read_volatile(
            (folio as *const u8).add(FOLIO_MAPPING) as *const c_ulong,
        );
        let pgoff_vma_start = if mapping & 1 != 0 {
            // vma_start_anon_pgoff(): hi<<32 | lo on 64-bit.
            let lo = core::ptr::read_volatile(
                (vma as *const u8).add(VMA_ANON_PGOFF_LO) as *const u32,
            ) as c_ulong;
            let hi = core::ptr::read_volatile(
                (vma as *const u8).add(VMA_ANON_PGOFF_HI) as *const u32,
            ) as c_ulong;
            (hi << 32).wrapping_add(lo)
        } else {
            core::ptr::read_volatile((vma as *const u8).add(VMA_VM_PGOFF) as *const c_ulong)
        };

        let mut start = start;
        let mut end = end;
        if start < vm_start(vma) {
            start = vm_start(vma);
        }
        if end > vm_end(vma) {
            end = vm_end(vma);
        }

        if !in_range(pgoff_folio, pgoff_vma_start, vma_pglen) {
            return false;
        }

        let addr = vm_start(vma).wrapping_add(
            pgoff_folio.wrapping_sub(pgoff_vma_start) << PAGE_SHIFT_C,
        );
        !(addr < start || end.wrapping_sub(addr) < folio_size(folio))
    }
}

/// allow_mlock_munlock() — exact upstream inline.
#[inline(always)]
unsafe fn allow_mlock_munlock(
    folio: *mut bindings::folio,
    vma: *mut bindings::vm_area_struct,
    start: c_ulong,
    end: c_ulong,
    step: c_uint,
) -> bool {
    unsafe {
        if vma_flags_word(vma) & (1 << VMA_LOCKED_BIT) == 0 {
            return true;
        }
        if !folio_test_bit(folio, PG_HEAD_BIT) {
            return true;
        }
        if !folio_within_range(folio, vma, start, end) {
            return false;
        }
        if step as c_long != folio_nr_pages(folio) {
            return false;
        }
        true
    }
}

/// mlock_pte_range() — exact upstream, huge-pmd side compiled out.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn mlock_pte_range(
    pmd: *mut c_void,
    addr: c_ulong,
    end: c_ulong,
    walk: *mut MmWalk,
) -> c_int {
    unsafe {
        let vma = (*walk).vma;
        let mut ptl: *mut bindings::spinlock_t = core::ptr::null_mut();
        let mm = core::ptr::read_volatile(
            (vma as *const u8).add(VMA_VM_MM) as *const *mut bindings::mm_struct,
        );

        let start_pte = pte_offset_map_lock(mm, pmd as *mut bindings::pmd_t, addr, core::ptr::addr_of_mut!(ptl));
        if start_pte.is_null() {
            (*walk).action = ACTION_AGAIN_C;
            return 0;
        }

        let mut pte = start_pte;
        let mut addr = addr;
        let start = addr;
        while addr != end {
            let ptent = core::ptr::read_volatile(pte);
            if ptent.pte & 0x101 != 0 {
                let folio = vm_normal_folio(vma, addr, ptent);
                if !folio.is_null() {
                    let step = folio_mlock_step(folio, pte, addr, end);
                    if allow_mlock_munlock(folio, vma, start, end, step) {
                        if vma_flags_word(vma) & (1 << VMA_LOCKED_BIT) != 0 {
                            mlock_folio(folio);
                        } else {
                            munlock_folio(folio);
                        }
                    }
                    // next_entry: advance by step-1 before the loop increment.
                    let extra = (step as c_ulong).wrapping_sub(1);
                    pte = pte.wrapping_add(extra as usize);
                    addr = addr.wrapping_add(extra << PAGE_SHIFT_C);
                }
            }
            pte = pte.wrapping_add(1);
            addr = addr.wrapping_add(PAGE_SIZE_C);
        }
        // pte_unmap() is exactly rcu_read_unlock() in this configuration.
        __rcu_read_unlock();
        _raw_spin_unlock(ptl as *mut bindings::raw_spinlock_t);
        // cond_resched() compiles away in this non-preempt configuration.
        0
    }
}

/// mlock_vma_pages_range() — exact upstream composition with the write-held
/// VMA_IO communication dance.
#[inline(always)]
unsafe fn mlock_vma_pages_range(
    vma: *mut bindings::vm_area_struct,
    start: c_ulong,
    end: c_ulong,
    new_vma_flags: *mut c_ulong,
) {
    unsafe {
        if (*new_vma_flags) & (1 << VMA_LOCKED_BIT) != 0 {
            *new_vma_flags |= 1 << VMA_IO_BIT;
        }
        vma_start_write(vma);
        vma_overwrite_flags(vma, *new_vma_flags);

        lru_add_drain();
        walk_page_range_vma(
            vma,
            start,
            end,
            core::ptr::addr_of!(MLOCK_WALK_OPS_ALIGNED.0),
            core::ptr::null_mut(),
        );
        lru_add_drain();

        if (*new_vma_flags) & (1 << VMA_IO_BIT) != 0 {
            *new_vma_flags &= !(1 << VMA_IO_BIT);
            vma_overwrite_flags(vma, *new_vma_flags);
        }
    }
}

/// mlock_fixup() — exact upstream.
#[inline(never)]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn mlock_fixup(
    vmi: *mut bindings::vma_iterator,
    vma_in: *mut bindings::vm_area_struct,
    prev: *mut *mut bindings::vm_area_struct,
    start: c_ulong,
    end: c_ulong,
    new_vma_flags: *mut c_ulong,
) -> c_int {
    unsafe {
        let mut vma = vma_in;
        let old_vma_flags = vma_flags_word(vma);
        let mm = core::ptr::read_volatile(
            (vma as *const u8).add(VMA_VM_MM) as *const *mut bindings::mm_struct,
        );
        let mut ret: c_int = 0;

        // vma_flags_same_pair(): xor, then clear MAYBE_GUARD(11), test empty.
        let diff = old_vma_flags ^ (*new_vma_flags);
        let special_mask = (1 << VMA_PFNMAP_BIT)
            | (1 << VMA_IO_BIT)
            | (1 << VMA_DONTEXPAND_BIT)
            | (1 << VMA_MIXEDMAP_BIT);
        // vma_is_secretmem() compiles out in this configuration; dax and
        // hugetlb tests are constant-false, leaving the gate-vma comparison.
        let skip = diff & !(1 << VMA_MAYBE_GUARD_BIT) == 0
            || old_vma_flags & special_mask != 0
            || old_vma_flags & (1 << VMA_DROPPABLE_BIT) != 0
            || vma == get_gate_vma(current_task_mm());

        if !skip {
            vma = vma_modify_flags(
                vmi,
                *prev,
                vma,
                start,
                end,
                new_vma_flags as *mut bindings::vma_flags_t,
            );
            if (vma as c_ulong) > ERR_PTR_BASE {
                ret = vma as usize as c_int;
                *prev = vma;
                return ret;
            }

            // Keep track of amount of locked VM.
            let mut nr_pages = ((end.wrapping_sub(start)) >> PAGE_SHIFT_C) as c_long;
            if (*new_vma_flags) & (1 << VMA_LOCKED_BIT) == 0 {
                nr_pages = nr_pages.wrapping_neg();
            } else if old_vma_flags & (1 << VMA_LOCKED_BIT) != 0 {
                nr_pages = 0;
            }
            let locked_vm = (mm as *mut u8).add(MM_LOCKED_VM) as *mut c_ulong;
            *locked_vm = (*locked_vm).wrapping_add(nr_pages as c_ulong);

            if (*new_vma_flags) & (1 << VMA_LOCKED_BIT) != 0
                && old_vma_flags & (1 << VMA_LOCKED_BIT) != 0
            {
                // No work to do, and mlocking twice would be wrong.
                vma_start_write(vma);
                vma_overwrite_flags(vma, *new_vma_flags);
            } else {
                mlock_vma_pages_range(vma, start, end, new_vma_flags);
            }
        }

        *prev = vma;
        ret
    }
}

#[inline(always)]
unsafe fn current_task_mm() -> *mut bindings::mm_struct {
    let current = unsafe { current_task() };
    unsafe {
        core::ptr::read_volatile((current as *const u8).add(TASK_MM) as *const *mut bindings::mm_struct)
    }
}

/// apply_vma_lock_flags() — exact upstream.
#[inline(never)]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn apply_vma_lock_flags(start: c_ulong,
    len: usize,
    flags: *const c_ulong,) -> c_int{
    unsafe {
        let mm = current_task_mm();
        let mut vmi = vma_iterator_init(mm, start);
        // VM_BUG_ONs compile out; end arithmetic exactly as upstream.
        let end = start.wrapping_add(len as c_ulong);
        if end < start {
            return -EINVAL;
        }
        if end == start {
            return 0;
        }
        let vma_first = vma_iter_load(core::ptr::addr_of_mut!(vmi));
        if vma_first.is_null() {
            return -ENOMEM;
        }

        let mut prev = vma_prev(core::ptr::addr_of_mut!(vmi));
        if start > vm_start(vma_first) {
            prev = vma_first;
        }

        let mut nstart = start;
        let mut tmp = vm_start(vma_first);
        loop {
            // for_each_vma_range(vmi, vma, end).
            let vma = vma_find(core::ptr::addr_of_mut!(vmi), end);
            if vma.is_null() {
                break;
            }
            if vm_start(vma) != tmp {
                return -ENOMEM;
            }

            let mut newflags = vma_flags_word(vma);
            // clear_mask VMA_LOCKED_MASK (bits 13+19), then set_mask *flags.
            newflags &= !((1 << VMA_LOCKED_BIT) | (1 << VMA_LOCKONFAULT_BIT));
            newflags |= *flags;

            // Here we know that vma->vm_start <= nstart < vma->vm_end.
            tmp = vm_end(vma);
            if tmp > end {
                tmp = end;
            }
            let error = mlock_fixup(
                core::ptr::addr_of_mut!(vmi),
                vma,
                core::ptr::addr_of_mut!(prev),
                nstart,
                tmp,
                core::ptr::addr_of_mut!(newflags),
            );
            if error != 0 {
                return error;
            }
            // vma_iter_end(): mas.last + 1.
            tmp = vmi.mas.last.wrapping_add(1);
            nstart = tmp;
        }

        if tmp < end {
            return -ENOMEM;
        }
        0
    }
}

/// count_mm_mlocked_page_nr() — exact upstream; dead in this build because
/// the capable() check is constant true, but transcribed for fidelity.
#[allow(dead_code)]
#[inline(never)]
unsafe fn count_mm_mlocked_page_nr(
    mm: *mut bindings::mm_struct,
    start: c_ulong,
    len: usize,
) -> c_ulong {
    unsafe {
        let mut count: c_ulong = 0;
        let end = if c_ulong::MAX.wrapping_sub(len as c_ulong) < start {
            c_ulong::MAX
        } else {
            start.wrapping_add(len as c_ulong)
        };
        let mut vmi = vma_iterator_init(mm, start);
        loop {
            let vma = vma_find(core::ptr::addr_of_mut!(vmi), end);
            if vma.is_null() {
                break;
            }
            if vma_flags_word(vma) & (1 << VMA_LOCKED_BIT) != 0 {
                if start > vm_start(vma) {
                    count = count.wrapping_sub(start.wrapping_sub(vm_start(vma)));
                }
                if end < vm_end(vma) {
                    count = count.wrapping_add(end.wrapping_sub(vm_start(vma)));
                    break;
                }
                count = count.wrapping_add(vm_end(vma).wrapping_sub(vm_start(vma)));
            }
        }
        count >> PAGE_SHIFT_C
    }
}

/// __mlock_posix_error_return() — exact upstream.
#[inline(always)]
fn __mlock_posix_error_return(retval: c_int) -> c_int {
    if retval == -EFAULT {
        -ENOMEM
    } else if retval == -ENOMEM {
        -EAGAIN
    } else {
        retval
    }
}

/// do_mlock() — exact upstream with the constant-capable dead compositions.
#[inline(never)]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn do_mlock(start: c_ulong, len: usize, flags: *const c_ulong) -> c_int{
    unsafe {
        let mut error: c_int = -ENOMEM;
        // untagged_addr() is identity in this configuration.
        if !can_do_mlock() {
            return -EPERM;
        }

        let len_aligned = (len as c_ulong)
            .wrapping_add(start & PAGE_MASK_LOW)
            .wrapping_add(PAGE_MASK_LOW)
            & !PAGE_MASK_LOW;
        let start = start & !PAGE_MASK_LOW;

        // rlimit loads are dead but volatile; the comparison logic is dead
        // because capable() is constant true.
        let lock_limit = rlimit_memlock_dead() >> PAGE_SHIFT_C;
        let mut locked = len_aligned >> PAGE_SHIFT_C;

        let mm = current_task_mm();
        if mmap_write_lock_killable(mm) != 0 {
            return -EINTR;
        }

        locked = locked.wrapping_add(*((mm as *const u8).add(MM_LOCKED_VM) as *const c_ulong));
        if locked > lock_limit && !capable_ipc_lock() {
            locked = locked.wrapping_sub(count_mm_mlocked_page_nr(mm, start, len_aligned as usize));
        }

        if locked <= lock_limit || capable_ipc_lock() {
            error = apply_vma_lock_flags(start, len_aligned as usize, flags);
        }

        mmap_write_unlock(mm);
        if error != 0 {
            return error;
        }

        let error = __mm_populate(start, len_aligned, 0);
        if error != 0 {
            return __mlock_posix_error_return(error);
        }
        0
    }
}

/// apply_mlockall_flags() — exact upstream.
#[inline(never)]
unsafe fn apply_mlockall_flags(flags: c_int) -> c_int {
    unsafe {
        let mm = current_task_mm();
        let mut to_add: c_ulong = 0;

        // vma_flags_clear_mask(&mm->def_vma_flags, VMA_LOCKED_MASK).
        let def = (mm as *mut u8).add(MM_DEF_VMA_FLAGS) as *mut c_ulong;
        core::ptr::write_volatile(
            def,
            core::ptr::read_volatile(def)
                & !((1 << VMA_LOCKED_BIT) | (1 << VMA_LOCKONFAULT_BIT)),
        );

        if flags & MCL_FUTURE_C != 0 {
            core::ptr::write_volatile(def, core::ptr::read_volatile(def) | (1 << VMA_LOCKED_BIT));
            if flags & MCL_ONFAULT_C != 0 {
                core::ptr::write_volatile(
                    def,
                    core::ptr::read_volatile(def) | (1 << VMA_LOCKONFAULT_BIT),
                );
            }
            if flags & MCL_CURRENT_C == 0 {
                return 0;
            }
        }

        if flags & MCL_CURRENT_C != 0 {
            to_add |= 1 << VMA_LOCKED_BIT;
            if flags & MCL_ONFAULT_C != 0 {
                to_add |= 1 << VMA_LOCKONFAULT_BIT;
            }
        }

        let mut vmi = vma_iterator_init(mm, 0);
        let mut prev: *mut bindings::vm_area_struct = core::ptr::null_mut();
        loop {
            let vma = vma_next(core::ptr::addr_of_mut!(vmi));
            if vma.is_null() {
                break;
            }
            let mut newflags = vma_flags_word(vma);
            newflags &= !((1 << VMA_LOCKED_BIT) | (1 << VMA_LOCKONFAULT_BIT));
            newflags |= to_add;

            let error = mlock_fixup(
                core::ptr::addr_of_mut!(vmi),
                vma,
                core::ptr::addr_of_mut!(prev),
                vm_start(vma),
                vm_end(vma),
                core::ptr::addr_of_mut!(newflags),
            );
            // Ignore errors, but prev needs fixing up.
            if error != 0 {
                prev = vma;
            }
            // cond_resched() compiles away in this configuration.
        }
        0
    }
}

/// task_size_max() with the exact LA57 alternatives record.  Both old and
/// replacement instructions are the ten-byte movabs forms targeting %rsi.
#[inline(always)]
unsafe fn task_size_max() -> usize {
    let ret: usize;
    unsafe {
        core::arch::asm!(
            "# ALT: oldinstr\n\t",
            "771:\n\t",
            "movabs $0x7ffffffff000, %rsi",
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
            "movabs $0xfffffffffff000, %rsi",
            "775:\n\t",
            ".popsection",
            out("rsi") ret,
            options(nostack, att_syntax),
        );
    }
    ret
}

/// x86 task_size composition: TIF_ADDR32 (bit 27) selects the 32-bit forms,
/// with ADDR_LIMIT_3GB (personality top byte bit 3) dropping to 0xc0000000.
#[inline(always)]
unsafe fn task_size() -> usize {
    let current = unsafe { current_task() };
    let thread_flags = unsafe { core::ptr::read_volatile(current as *const c_ulong) };
    if thread_flags.wrapping_shr(0x1b) & 1 != 0 {
        let personality_hi = unsafe {
            core::ptr::read_volatile((current as *const u8).add(TASK_PERSONALITY_HI))
        };
        let mut size: usize = 0xffffe000;
        if personality_hi & 0x8 != 0 {
            size = size.wrapping_sub(0x3fffe000);
        }
        size
    } else {
        unsafe { task_size_max() }
    }
}

/// Native x86-64 mlock syscall entry.
///
/// # Safety
///
/// `regs` must be the syscall register frame supplied by the x86 entry path.
#[no_mangle]
pub unsafe extern "C" fn __x64_sys_mlock(regs: *const bindings::pt_regs) -> c_long {
    unsafe {
        let start = (*regs).di;
        let len = (*regs).si;
        let mut flags: c_ulong = 0;
        flags |= 1 << VMA_LOCKED_BIT;
        do_mlock(start, len as usize, core::ptr::addr_of!(flags)) as c_long
    }
}

/// Native x86-64 mlock2 syscall entry.
///
/// # Safety
///
/// `regs` must be the syscall register frame supplied by the x86 entry path.
#[no_mangle]
pub unsafe extern "C" fn __x64_sys_mlock2(regs: *const bindings::pt_regs) -> c_long {
    unsafe {
        let start = (*regs).di;
        let len = (*regs).si;
        let flags = (*regs).dx as c_int;
        let mut vma_flags: c_ulong = 0;
        vma_flags |= 1 << VMA_LOCKED_BIT;

        if flags as c_uint > 1 {
            return -(EINVAL as c_long);
        }
        if flags & MLOCK_ONFAULT_C != 0 {
            vma_flags |= 1 << VMA_LOCKONFAULT_BIT;
        }
        do_mlock(start, len as usize, core::ptr::addr_of!(vma_flags)) as c_long
    }
}

/// Native x86-64 munlock syscall entry.
///
/// # Safety
///
/// `regs` must be the syscall register frame supplied by the x86 entry path.
#[no_mangle]
pub unsafe extern "C" fn __x64_sys_munlock(regs: *const bindings::pt_regs) -> c_long {
    unsafe {
        let start = (*regs).di;
        let len = (*regs).si;
        // untagged_addr() is identity in this configuration.
        let len_aligned = (len as c_ulong)
            .wrapping_add(start & PAGE_MASK_LOW)
            .wrapping_add(PAGE_MASK_LOW)
            & !PAGE_MASK_LOW;
        let start = start & !PAGE_MASK_LOW;

        let flags: c_ulong = 0;
        let mm = current_task_mm();
        if mmap_write_lock_killable(mm) != 0 {
            return -(EINTR as c_long);
        }
        let ret = apply_vma_lock_flags(start, len_aligned as usize, core::ptr::addr_of!(flags));
        mmap_write_unlock(mm);
        ret as c_long
    }
}

/// Native x86-64 mlockall syscall entry.
///
/// # Safety
///
/// `regs` must be the syscall register frame supplied by the x86 entry path.
#[no_mangle]
pub unsafe extern "C" fn __x64_sys_mlockall(regs: *const bindings::pt_regs) -> c_long {
    unsafe {
        let flags = (*regs).di as c_int;
        // if (!flags || (flags & ~(MCL_CURRENT|MCL_FUTURE|MCL_ONFAULT)) ||
        //     flags == MCL_ONFAULT) return -EINVAL — the pristine unsigned
        // (flags-1) > 6 composition.
        if (flags as c_uint).wrapping_sub(1) > 6 || flags == MCL_ONFAULT_C {
            return -(EINVAL as c_long);
        }

        if !can_do_mlock() {
            return -EPERM as c_long;
        }

        // rlimit chain dead but volatile.
        let lock_limit = rlimit_memlock_dead() >> PAGE_SHIFT_C;
        let _ = lock_limit;

        let mm = current_task_mm();
        if mmap_write_lock_killable(mm) != 0 {
            return -(EINTR as c_long);
        }

        // !(flags & MCL_CURRENT) || total_vm <= lock_limit || capable() —
        // capable() is constant true, so the whole condition is constant
        // true and the plain total_vm read is dead exactly like pristine.
        let ret: c_int = apply_mlockall_flags(flags);
        mmap_write_unlock(mm);
        if ret == 0 && flags & MCL_CURRENT_C != 0 {
            // mm_populate(0, TASK_SIZE) — errors ignored by upstream.
            let size = task_size();
            __mm_populate(0, size as c_ulong, 1);
        }
        ret as c_long
    }
}

/// munlockall body shared by both symbol names.
#[inline(always)]
unsafe fn do_sys_munlockall_impl() -> c_long {
    unsafe {
        let mm = current_task_mm();
        if mmap_write_lock_killable(mm) != 0 {
            return -(EINTR as c_long);
        }
        let ret = apply_mlockall_flags(0);
        mmap_write_unlock(mm);
        ret as c_long
    }
}

/// Native x86-64 munlockall syscall entry; __do_sys_munlockall aliases it in
/// the global_asm emission exactly like the pristine shared body.
///
/// # Safety
///
/// `regs` must be the syscall register frame supplied by the x86 entry path.
#[no_mangle]
pub unsafe extern "C" fn __x64_sys_munlockall(_regs: *const bindings::pt_regs) -> c_long {
    unsafe { do_sys_munlockall_impl() }
}

/// user_shm_lock() — exact upstream with the constant-capable dead compare.
///
/// # Safety
///
/// Implements the upstream contract.
#[no_mangle]
pub unsafe extern "C" fn user_shm_lock(
    size: usize,
    ucounts: *mut bindings::ucounts,
) -> c_int {
    unsafe {
        let locked = (size as c_ulong).wrapping_add(PAGE_SIZE_C - 1) >> PAGE_SHIFT_C;
        // lock_limit composition: volatile rlimit chain, RLIM_INFINITY check
        // and shift are dead because the comparison is constant-folded away.
        let lock_limit = rlimit_memlock_dead();
        let mut lock_limit = lock_limit;
        if lock_limit != c_ulong::MAX {
            lock_limit >>= PAGE_SHIFT_C;
        }
        let _ = lock_limit;

        bindings_spin_lock_shmlock();
        let memlock = inc_rlimit_ucounts(ucounts, UCOUNT_RLIMIT_MEMLOCK_C, locked as c_long);

        let mut allowed: c_int = 0;
        // (memlock == LONG_MAX || memlock > lock_limit) && !capable() — dead
        // because capable() is constant true.
        let over = memlock == LONG_MAX_C || memlock as c_ulong > lock_limit;
        if over && !capable_ipc_lock() {
            dec_rlimit_ucounts(ucounts, UCOUNT_RLIMIT_MEMLOCK_C, locked as c_long);
        } else {
            // get_ucounts(): rcuref_get composition.
            let got = rcuref_get_ucounts(ucounts);
            if !got {
                dec_rlimit_ucounts(ucounts, UCOUNT_RLIMIT_MEMLOCK_C, locked as c_long);
                allowed = 0;
            } else {
                allowed = 1;
            }
        }
        bindings_spin_unlock_shmlock();
        allowed
    }
}

#[inline(always)]
unsafe fn rcuref_get_ucounts(ucounts: *mut bindings::ucounts) -> bool {
    unsafe {
        let count_ptr = (ucounts as *mut u8).add(UCOUNTS_COUNT);
        let mut negative: u8;
        core::arch::asm!(
            "lock addl $0x1, ({mem})",
            "sets {neg}",
            mem = in(reg) count_ptr,
            neg = out(reg_byte) negative,
            options(att_syntax, nostack),
        );
        if negative == 0 {
            // rcuref fast path succeeded: get_ucounts returns the input.
            return !ucounts.is_null();
        }
        let ok = rcuref_get_slowpath(count_ptr as *mut c_void);
        if ok {
            !ucounts.is_null()
        } else {
            false
        }
    }
}

#[inline(always)]
unsafe fn bindings_spin_lock_shmlock() {
    unsafe {
        _raw_spin_lock(shmlock_ptr());
    }
}

#[inline(always)]
fn shmlock_ptr() -> *mut bindings::raw_spinlock_t {
    core::ptr::addr_of_mut!(shmlock_user_lock_storage) as *mut bindings::raw_spinlock_t
}

#[inline(always)]
unsafe fn bindings_spin_unlock_shmlock() {
    unsafe {
        _raw_spin_unlock(shmlock_ptr());
    }
}

unsafe extern "C" {
    #[link_name = "shmlock_user_lock"]
    static mut shmlock_user_lock_storage: u8;
}

/// user_shm_unlock() — exact upstream.
///
/// # Safety
///
/// Implements the upstream contract.
#[no_mangle]
pub unsafe extern "C" fn user_shm_unlock(
    size: usize,
    ucounts: *mut bindings::ucounts,
) {
    unsafe {
        bindings_spin_lock_shmlock();
        dec_rlimit_ucounts(
            ucounts,
            UCOUNT_RLIMIT_MEMLOCK_C,
            ((size as c_ulong).wrapping_add(PAGE_SIZE_C - 1) >> PAGE_SHIFT_C) as c_long,
        );
        bindings_spin_unlock_shmlock();
        put_ucounts(ucounts);
    }
}

#[link_section = ".rodata"]
#[no_mangle]
#[export_name = "mlock_walk_ops.1"]
static MLOCK_WALK_OPS_ALIGNED: AlignedMmWalkOps = AlignedMmWalkOps(MmWalkOps {
    pgd_entry: None,
    p4d_entry: None,
    pud_entry: None,
    pmd_entry: Some(mlock_pte_range),
    pte_entry: None,
    pte_hole: None,
    hugetlb_entry: None,
    test_walk: None,
    pre_vma: None,
    post_vma: None,
    install_pte: None,
    walk_lock: PGWALK_WRLOCK_VERIFY_C,
});

// Static data emission in pristine order: the shmlock spinlock in .bss, the
// per-cpu mlock batch (256 zero bytes) in .data..percpu, the export metadata
// with an empty license string, the addressable record, and the munlockall
// body alias.
core::arch::global_asm!(
    ".section .bss,\"aw\",@nobits",
    ".balign 4",
    ".type shmlock_user_lock,@object",
    "shmlock_user_lock:",
    ".zero 4",
    ".size shmlock_user_lock, .-shmlock_user_lock",
    ".previous",
    ".section .data..percpu,\"aw\"",
    ".balign 32",
    ".type mlock_fbatch,@object",
    "mlock_fbatch:",
    ".zero 256",
    ".size mlock_fbatch, .-mlock_fbatch",
    ".previous",
    ".set __do_sys_munlockall, __x64_sys_munlockall",
    ".section \".export_symbol\",\"a\"",
    "__export_symbol_can_do_mlock:",
    ".asciz \"\"",
    ".balign 8",
    ".quad can_do_mlock",
    ".previous",
    ".section \".discard.addressable\",\"aw\"",
    ".balign 8",
    "__UNIQUE_ID_addressable_can_do_mlock_494:",
    ".quad can_do_mlock",
    ".previous",
    options(att_syntax),
);
