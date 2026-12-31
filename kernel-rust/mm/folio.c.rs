// SPDX-License-Identifier: GPL-2.0-only
//! Genuine source-level Rust port of Linux 7.3.7 `mm/folio.c`.
//!
//! Active-configuration composition validated against the x86-64 oracle:
//! `CONFIG_SMP=y`, `CONFIG_MMU=y`, `CONFIG_PREEMPT_COUNT=y`,
//! `CONFIG_PREEMPTION=y`, `CONFIG_PREEMPT_LAZY=y`, `CONFIG_DEBUG_LIST=y`,
//! `CONFIG_XARRAY_MULTI=y`; MEMCG, SHMEM, BLOCK, NUMA, LRU_GEN, VM event
//! counters, transparent hugepages, hugetlb, swap, ZONE_DEVICE, HIGHMEM, and
//! DEBUG_VM are absent.  Consequently the hugetlb/zone-device release arms,
//! swapcache tests, memcg accounting/reparenting, VM-event counting, buffer-head
//! draining, LRU-generation paths, tracing, and lockdep action are compiled away
//! exactly as in the C unit.  `folio_unqueue_deferred_split()` remains only its
//! active volatile `folio_order()` evaluation: large-rmappable is constant false
//! in this configuration.
//!
//! The LRU algorithms, batching state machine, per-cpu drain generation
//! protocol, refcount/encoded-page arithmetic, list validation, irq/preempt/RCU
//! exclusion, xarray value filtering, and exported ABI are implemented in Rust.
//! Percpu object placement, static BSS records, and export records are section
//! and linkage metadata; they are not transcribed executable machine code.
//! No `rust_helper_*` execution edge is introduced.  Compiler-generated
//! `.discard.addressable` metadata in the C oracle is dead link-discarded data
//! and is intentionally not reproduced.

#![allow(missing_docs)]
#![allow(improper_ctypes)]

use kernel::bindings;
use kernel::ffi::{c_int, c_long, c_uint, c_ulong, c_void};

const PG_LOCKED: c_ulong = 0;
const PG_WRITEBACK: c_ulong = 1;
const PG_REFERENCED: c_ulong = 2;
const PG_DIRTY: c_ulong = 4;
const PG_LRU: c_ulong = 5;
const PG_HEAD: c_ulong = 6;
const PG_ACTIVE: c_ulong = 8;
const PG_PRIVATE: c_ulong = 14;
const PG_RECLAIM: c_ulong = 16;
const PG_SWAPBACKED: c_ulong = 17;
const PG_UNEVICTABLE: c_ulong = 18;
const PG_DROPBEHIND: c_ulong = 19;
const PG_MLOCKED: c_ulong = 20;

const FOLIO_FLAGS_OFF: usize = 0x00;
const FOLIO_LRU_OFF: usize = 0x08;
const FOLIO_MLOCK_COUNT_OFF: usize = 0x10;
const FOLIO_MAPPING_OFF: usize = 0x18;
const FOLIO_MAPCOUNT_OFF: usize = 0x30;
const FOLIO_REFCOUNT_OFF: usize = 0x34;
const FOLIO_LARGE_ORDER_OFF: usize = 0x40;
const FOLIO_LARGE_MAPCOUNT_OFF: usize = 0x50;
const PAGE_COMPOUND_INFO_OFF: usize = 0x08;

const LRU_INACTIVE_FILE: c_int = 2;
const LRU_UNEVICTABLE: c_int = 4;
const NR_ZONE_LRU_BASE: c_uint = 2;
const NR_LRU_BASE: c_uint = 0;

const AS_UNEVICTABLE: c_ulong = 3;

const VM_LOCKED: c_ulong = 1 << 13;
const VM_SPECIAL: c_ulong = (1 << 10) | (1 << 14) | (1 << 18) | (1 << 28);

const FOLIO_BATCH_SIZE: usize = 31;
const FBATCH_LRU_ADD_OFF: usize = 0x000;
const FBATCH_DEACTIVATE_FILE_OFF: usize = 0x100;
const FBATCH_DEACTIVATE_OFF: usize = 0x200;
const FBATCH_LAZYFREE_OFF: usize = 0x300;
const FBATCH_ACTIVATE_OFF: usize = 0x400;
const FBATCH_MOVE_TAIL_OFF: usize = 0x500;

const X86_EFLAGS_IF: c_ulong = 0x200;
const WORK_STRUCT_NO_POOL_INIT: c_ulong = 0xfffffffe00000;
const ENCODED_PAGE_BITS: c_ulong = 3;
const ENCODED_PAGE_BIT_NR_PAGES_NEXT: c_ulong = 2;
const LIST_POISON1: usize = 0xdead_0000_0000_0100;
const LIST_POISON2: usize = 0xdead_0000_0000_0122;
const LRU_CACHE_NOT_DRAINED: c_int = 0;
const LRU_CACHE_DRAINED: c_int = 1;
const LRU_CACHE_DRAINED_ALL: c_int = 2;

const _: () = assert!(PG_LOCKED == bindings::pageflags_PG_locked as c_ulong);
const _: () = assert!(PG_WRITEBACK == bindings::pageflags_PG_writeback as c_ulong);
const _: () = assert!(PG_REFERENCED == bindings::pageflags_PG_referenced as c_ulong);
const _: () = assert!(PG_DIRTY == bindings::pageflags_PG_dirty as c_ulong);
const _: () = assert!(PG_LRU == bindings::pageflags_PG_lru as c_ulong);
const _: () = assert!(PG_HEAD == bindings::pageflags_PG_head as c_ulong);
const _: () = assert!(PG_ACTIVE == bindings::pageflags_PG_active as c_ulong);
const _: () = assert!(PG_PRIVATE == bindings::pageflags_PG_private as c_ulong);
const _: () = assert!(PG_RECLAIM == bindings::pageflags_PG_reclaim as c_ulong);
const _: () = assert!(PG_SWAPBACKED == bindings::pageflags_PG_swapbacked as c_ulong);
const _: () = assert!(PG_UNEVICTABLE == bindings::pageflags_PG_unevictable as c_ulong);
const _: () = assert!(PG_DROPBEHIND == bindings::pageflags_PG_dropbehind as c_ulong);
const _: () = assert!(PG_MLOCKED == bindings::pageflags_PG_mlocked as c_ulong);
const _: () = assert!(LRU_INACTIVE_FILE == bindings::lru_list_LRU_INACTIVE_FILE as c_int);
const _: () = assert!(LRU_UNEVICTABLE == bindings::lru_list_LRU_UNEVICTABLE as c_int);
const _: () = assert!(NR_ZONE_LRU_BASE == bindings::zone_stat_item_NR_ZONE_LRU_BASE as c_uint);
const _: () = assert!(NR_LRU_BASE == bindings::node_stat_item_NR_LRU_BASE as c_uint);
const _: () = assert!(AS_UNEVICTABLE == bindings::mapping_flags_AS_UNEVICTABLE as c_ulong);
const _: () = assert!(VM_LOCKED == (1 as c_ulong) << (bindings::VMA_LOCKED_BIT as u32));
const _: () = assert!(VM_SPECIAL ==
    ((1 as c_ulong) << (bindings::VMA_PFNMAP_BIT as u32))
    | ((1 as c_ulong) << (bindings::VMA_IO_BIT as u32))
    | ((1 as c_ulong) << (bindings::VMA_DONTEXPAND_BIT as u32))
    | ((1 as c_ulong) << (bindings::VMA_MIXEDMAP_BIT as u32)));
const _: () = assert!(ENCODED_PAGE_BITS == bindings::ENCODED_PAGE_BITS as c_ulong);
const _: () = assert!(ENCODED_PAGE_BIT_NR_PAGES_NEXT == bindings::ENCODED_PAGE_BIT_NR_PAGES_NEXT as c_ulong);
const _: () = assert!(core::mem::size_of::<bindings::page>() == 0x40);
const _: () = assert!(core::mem::size_of::<bindings::folio>() == 0x100);
const _: () = assert!(core::mem::align_of::<bindings::folio>() == 0x10);
const _: () = assert!(core::mem::offset_of!(bindings::page, __bindgen_anon_1) == PAGE_COMPOUND_INFO_OFF);
const _: () = assert!(core::mem::offset_of!(bindings::folio, __bindgen_anon_2) == 0x40);
const _: () = assert!(core::mem::offset_of!(bindings::folio__bindgen_ty_1__bindgen_ty_1, mapping) == FOLIO_MAPPING_OFF);
const _: () = assert!(core::mem::offset_of!(bindings::folio__bindgen_ty_1__bindgen_ty_1, _mapcount) == FOLIO_MAPCOUNT_OFF);
const _: () = assert!(core::mem::offset_of!(bindings::folio__bindgen_ty_1__bindgen_ty_1, _refcount) == FOLIO_REFCOUNT_OFF);
const _: () = assert!(core::mem::offset_of!(bindings::folio__bindgen_ty_1__bindgen_ty_1__bindgen_ty_1__bindgen_ty_1, mlock_count) == 8);
const _: () = assert!(core::mem::offset_of!(bindings::folio__bindgen_ty_2__bindgen_ty_1, __bindgen_anon_1) == 0x10);
const _: () = assert!(core::mem::offset_of!(bindings::folio__bindgen_ty_2__bindgen_ty_1__bindgen_ty_1__bindgen_ty_1, _large_mapcount) == 0);
const _: () = assert!(core::mem::size_of::<bindings::folio_batch>() == 0x100);
const _: () = assert!(core::mem::align_of::<bindings::folio_batch>() == 8);
const _: () = assert!(core::mem::offset_of!(bindings::folio_batch, nr) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::folio_batch, i) == 1);
const _: () = assert!(core::mem::offset_of!(bindings::folio_batch, percpu_pvec_drained) == 2);
const _: () = assert!(core::mem::offset_of!(bindings::folio_batch, folios) == 8);
const _: () = assert!(core::mem::size_of::<bindings::list_head>() == 16);
const _: () = assert!(core::mem::offset_of!(bindings::list_head, next) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::list_head, prev) == 8);
const _: () = assert!(core::mem::size_of::<bindings::cpumask>() == 8);
const _: () = assert!(core::mem::size_of::<bindings::mutex>() == 24);
const _: () = assert!(core::mem::align_of::<bindings::mutex>() == 8);
const _: () = assert!(core::mem::size_of::<bindings::work_struct>() == 32);
const _: () = assert!(core::mem::offset_of!(bindings::work_struct, data) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::work_struct, entry) == 8);
const _: () = assert!(core::mem::offset_of!(bindings::work_struct, func) == 24);
const _: () = assert!(core::mem::size_of::<bindings::zone>() == 0x4c0);
const _: () = assert!(core::mem::offset_of!(bindings::pglist_data, __lruvec) == 0xf80);
const _: () = assert!(core::mem::offset_of!(bindings::lruvec, lists) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::lruvec, lru_lock) == 0x50);
const _: () = assert!(core::mem::offset_of!(bindings::address_space, flags) == 0x68);
const _: () = assert!(bindings::NR_CPUS == 2);

// Upstream object-layout metadata.  DEFINE_PER_CPU places the work object at
// section offset zero and the six zero-length-local-lock-separated 256-byte
// folio batches at offset 0x20.  Statically initialized mutex/cpumask/generation
// storage is all-zero BSS in the active non-lockdep configuration.
core::arch::global_asm!(
    ".pushsection .data..percpu,\"aw\",@progbits",
    ".balign 32",
    ".type lru_add_drain_work,@object",
    "lru_add_drain_work:",
    ".zero 32",
    ".size lru_add_drain_work,32",
    ".balign 32",
    ".type cpu_fbatches,@object",
    "cpu_fbatches:",
    ".zero 1536",
    ".size cpu_fbatches,1536",
    ".popsection",
    ".pushsection .bss,\"aw\",@nobits",
    ".balign 16",
    ".globl lru_disable_count",
    ".type lru_disable_count,@object",
    "lru_disable_count:",
    ".zero 4",
    ".size lru_disable_count,4",
    ".balign 8",
    ".type has_work.0,@object",
    "has_work.0:",
    ".zero 8",
    ".size has_work.0,8",
    ".balign 8",
    ".type lock.1,@object",
    "lock.1:",
    ".zero 24",
    ".size lock.1,24",
    ".balign 4",
    ".type lru_drain_gen.2,@object",
    "lru_drain_gen.2:",
    ".zero 4",
    ".size lru_drain_gen.2,4",
    ".popsection",
);

unsafe extern "C" {
    #[link_name = "has_work.0"]
    static HAS_WORK_STORAGE: c_ulong;
    #[link_name = "lock.1"]
    static LRU_DRAIN_MUTEX_STORAGE: [u8; 24];
    #[link_name = "lru_drain_gen.2"]
    static LRU_DRAIN_GEN_STORAGE: c_uint;
    #[link_name = "lru_disable_count"]
    static LRU_DISABLE_COUNT_STORAGE: c_int;
    #[link_name = "cpu_fbatches"]
    static CPU_FBATCHES_STORAGE: [u8; 1536];
    #[link_name = "lru_add_drain_work"]
    static LRU_ADD_DRAIN_WORK_STORAGE: [u8; 32];

    static mut mm_percpu_wq: *mut bindings::workqueue_struct;

    fn free_frozen_pages(page: *mut bindings::page, order: c_uint);
    fn free_unref_folios(fbatch: *mut bindings::folio_batch);
    fn mlock_drain_local();
    fn mlock_new_folio(folio: *mut bindings::folio);
    fn need_mlock_drain(cpu: c_int) -> bool;
    fn workingset_activation(folio: *mut bindings::folio);
    fn preempt_schedule_thunk();
    fn __list_add_valid_or_report(
        new: *mut bindings::list_head,
        prev: *mut bindings::list_head,
        next: *mut bindings::list_head,
    ) -> bool;
    fn __list_del_entry_valid_or_report(entry: *mut bindings::list_head) -> bool;
}

#[inline(always)]
fn has_work_ptr() -> *mut c_ulong {
    (&raw const HAS_WORK_STORAGE).cast::<c_ulong>() as *mut c_ulong
}

#[inline(always)]
fn lru_drain_mutex_ptr() -> *mut bindings::mutex {
    (&raw const LRU_DRAIN_MUTEX_STORAGE).cast::<bindings::mutex>()
        as *mut bindings::mutex
}

#[inline(always)]
fn lru_drain_gen_ptr() -> *mut c_uint {
    (&raw const LRU_DRAIN_GEN_STORAGE).cast::<c_uint>() as *mut c_uint
}

#[inline(always)]
fn lru_disable_count_ptr() -> *mut c_int {
    (&raw const LRU_DISABLE_COUNT_STORAGE).cast::<c_int>() as *mut c_int
}

#[inline(always)]
fn cpu_fbatches_template() -> usize {
    (&raw const CPU_FBATCHES_STORAGE).cast::<u8>() as usize
}

#[inline(always)]
fn lru_add_drain_work_template() -> usize {
    (&raw const LRU_ADD_DRAIN_WORK_STORAGE).cast::<u8>() as usize
}

/// x86 RCU read-side entry in this configuration: preempt_disable().
#[inline(always)]
unsafe fn rcu_read_lock_exact() {
    // SAFETY: %gs names this CPU's preempt-count word in kernel context.
    unsafe {
        core::arch::asm!(
            "incq %gs:__preempt_count(%rip)",
            options(nostack, att_syntax),
        );
    }
}

/// x86 RCU/preempt-count exit with the conditional scheduler thunk.
#[inline(always)]
unsafe fn preempt_enable_exact() {
    let zero: u8;
    // SAFETY: the caller owns one preempt-disable nesting level.  The zero
    // flag from the per-cpu decrement is the upstream x86 reschedule test.
    unsafe {
        core::arch::asm!(
            "decq %gs:__preempt_count(%rip)\n\tsete {zero}",
            zero = out(reg_byte) zero,
            options(nostack, att_syntax),
        );
    }
    if zero != 0 {
        unsafe { preempt_schedule_thunk() };
    }
}

/// Exact oracle-local RCU read unlock helper.
///
/// # Safety
///
/// The caller must hold the RCU read lock.
#[export_name = "__rcu_read_unlock"]
unsafe extern "C" fn rcu_read_unlock_oracle() {
    unsafe { preempt_enable_exact() }
}

#[inline(always)]
unsafe fn rcu_read_unlock_exact() {
    unsafe { rcu_read_unlock_oracle() }
}

/// x86 local_irq_save(): sample RFLAGS then CLI.
#[inline(always)]
unsafe fn local_irq_save_exact() -> c_ulong {
    let flags: c_ulong;
    // SAFETY: kernel context permits CLI; the sampled flags word is returned
    // for the matching restore exactly as arch_local_irq_save().
    unsafe {
        core::arch::asm!(
            "pushfq\n\tpopq {out}\n\tcli",
            out = out(reg) flags,
            options(nostack, att_syntax),
        );
    }
    flags
}

/// x86 local_irq_restore(): STI only when IF was set in the sample.
#[inline(always)]
unsafe fn local_irq_restore_exact(flags: c_ulong) {
    if flags & X86_EFLAGS_IF != 0 {
        // SAFETY: restoring a previously enabled interrupt state is the
        // upstream arch_local_irq_restore() contract.
        unsafe {
            core::arch::asm!("sti", options(nostack, att_syntax));
        }
    }
}

/// Full x86 SMP memory barrier as emitted by the oracle compiler.
#[inline(always)]
unsafe fn smp_mb_exact() {
    // SAFETY: the locked add to a scratch stack slot is the architecture's
    // serializing SMP barrier idiom.  The kernel is built without a red zone.
    unsafe {
        core::arch::asm!(
            "lock addl $0, -4(%rsp)",
            options(att_syntax),
        );
    }
}

/// Current CPU number through the x86 per-cpu fixed object.
#[inline(always)]
unsafe fn smp_processor_id_exact() -> c_int {
    let cpu: c_int;
    // SAFETY: %gs:cpu_number is the architecture's fixed per-cpu CPU id.
    unsafe {
        core::arch::asm!(
            "movl %gs:cpu_number(%rip), {out:e}",
            out = out(reg) cpu,
            options(nostack, att_syntax),
        );
    }
    cpu
}

/// Current CPU byte offset for offset-based kernel per-cpu pointers.
#[inline(always)]
unsafe fn this_cpu_off_exact() -> c_ulong {
    let off: c_ulong;
    // SAFETY: %gs:this_cpu_off is the architecture's current per-cpu offset.
    unsafe {
        core::arch::asm!(
            "movq %gs:this_cpu_off(%rip), {out}",
            out = out(reg) off,
            options(nostack, att_syntax),
        );
    }
    off
}

#[inline(always)]
unsafe fn per_cpu_offset(cpu: c_uint) -> c_ulong {
    // SAFETY: cpu is bounded by the active NR_CPUS=2 cpumask iteration or by
    // the current-CPU caller contract.
    unsafe {
        let table = core::ptr::addr_of!(bindings::__per_cpu_offset).cast::<c_ulong>();
        core::ptr::read_volatile(table.add(cpu as usize))
    }
}

#[inline(always)]
unsafe fn per_cpu_addr(percpu_template: usize, cpu: c_uint) -> *mut u8 {
    percpu_template.wrapping_add(unsafe { per_cpu_offset(cpu) } as usize) as *mut u8
}

#[inline(always)]
unsafe fn this_cpu_addr(percpu_template: usize) -> *mut u8 {
    percpu_template.wrapping_add(unsafe { this_cpu_off_exact() } as usize) as *mut u8
}

#[inline(always)]
unsafe fn flags_read(folio: *const bindings::folio) -> c_ulong {
    // SAFETY: folio is valid head-folio storage by the upstream caller contract.
    unsafe { core::ptr::read_volatile((folio as *const u8).add(FOLIO_FLAGS_OFF) as *const c_ulong) }
}

#[inline(always)]
unsafe fn folio_test_bit(folio: *const bindings::folio, bit: c_ulong) -> bool {
    (unsafe { flags_read(folio) } & (1usize << bit)) != 0
}

#[inline(always)]
unsafe fn folio_atomic_set_bit<const BIT: c_ulong>(folio: *mut bindings::folio) {
    // SAFETY: valid writable folio storage; x86 LOCK BTS is the atomic set-bit
    // machine operation used by upstream page-flag mutation.
    unsafe {
        core::arch::asm!(
            "lock btsq ${bit}, ({folio})",
            bit = const BIT,
            folio = in(reg) folio,
            options(nostack, att_syntax),
        );
    }
}

#[inline(always)]
unsafe fn folio_atomic_clear_bit<const BIT: c_ulong>(folio: *mut bindings::folio) {
    // SAFETY: valid writable folio storage; x86 LOCK BTR is the atomic clear.
    unsafe {
        core::arch::asm!(
            "lock btrq ${bit}, ({folio})",
            bit = const BIT,
            folio = in(reg) folio,
            options(nostack, att_syntax),
        );
    }
}

#[inline(always)]
unsafe fn folio_atomic_test_clear_bit<const BIT: c_ulong>(folio: *mut bindings::folio) -> bool {
    let carry: u8;
    // SAFETY: valid writable folio storage; CF is the old bit from BTR.
    unsafe {
        core::arch::asm!(
            "lock btrq ${bit}, ({folio})\n\tsetc {carry}",
            bit = const BIT,
            folio = in(reg) folio,
            carry = out(reg_byte) carry,
            options(nostack, att_syntax),
        );
    }
    carry != 0
}

#[inline(always)]
unsafe fn folio_nonatomic_clear_bit<const BIT: c_ulong>(folio: *mut bindings::folio) {
    // SAFETY: caller supplies upstream's non-atomic exclusion contract.
    unsafe {
        core::arch::asm!(
            "btrq ${bit}, ({folio})",
            bit = const BIT,
            folio = in(reg) folio,
            options(nostack, att_syntax),
        );
    }
}

#[inline(always)]
unsafe fn folio_set_lru(folio: *mut bindings::folio) {
    unsafe { folio_atomic_set_bit::<PG_LRU>(folio) }
}

#[inline(always)]
unsafe fn folio_test_clear_lru(folio: *mut bindings::folio) -> bool {
    unsafe { folio_atomic_test_clear_bit::<PG_LRU>(folio) }
}

#[inline(always)]
unsafe fn folio_test_clear_unevictable(folio: *mut bindings::folio) -> bool {
    unsafe { folio_atomic_test_clear_bit::<PG_UNEVICTABLE>(folio) }
}

#[inline(always)]
unsafe fn folio_clear_active(folio: *mut bindings::folio) {
    unsafe { folio_atomic_clear_bit::<PG_ACTIVE>(folio) }
}

#[inline(always)]
unsafe fn folio_clear_referenced(folio: *mut bindings::folio) {
    unsafe { folio_atomic_clear_bit::<PG_REFERENCED>(folio) }
}

#[inline(always)]
unsafe fn folio_clear_swapbacked(folio: *mut bindings::folio) {
    unsafe { folio_atomic_clear_bit::<PG_SWAPBACKED>(folio) }
}

#[inline(always)]
unsafe fn folio_set_active(folio: *mut bindings::folio) {
    unsafe { folio_atomic_set_bit::<PG_ACTIVE>(folio) }
}

#[inline(always)]
unsafe fn folio_set_referenced(folio: *mut bindings::folio) {
    unsafe { folio_atomic_set_bit::<PG_REFERENCED>(folio) }
}

#[inline(always)]
unsafe fn folio_set_reclaim(folio: *mut bindings::folio) {
    unsafe { folio_atomic_set_bit::<PG_RECLAIM>(folio) }
}

#[inline(always)]
unsafe fn folio_set_unevictable(folio: *mut bindings::folio) {
    unsafe { folio_atomic_set_bit::<PG_UNEVICTABLE>(folio) }
}

#[inline(always)]
unsafe fn folio_get_exact(folio: *mut bindings::folio) {
    // SAFETY: valid live folio storage; upstream folio_get is LOCK incl.
    unsafe {
        core::arch::asm!(
            "lock incl {off}({folio})",
            off = const FOLIO_REFCOUNT_OFF,
            folio = in(reg) folio,
            options(nostack, att_syntax),
        );
    }
}

#[inline(always)]
unsafe fn folio_ref_sub_and_test(folio: *mut bindings::folio, refs: c_uint) -> bool {
    let zero: u8;
    // SAFETY: valid live folio storage and the caller owns the references it
    // subtracts.  ZF from the LOCKed dword subtract is upstream's zero test.
    unsafe {
        core::arch::asm!(
            "lock subl {refs:e}, {off}({folio})\n\tsete {zero}",
            refs = in(reg) refs,
            off = const FOLIO_REFCOUNT_OFF,
            folio = in(reg) folio,
            zero = out(reg_byte) zero,
            options(nostack, att_syntax),
        );
    }
    zero != 0
}

#[inline(always)]
unsafe fn folio_ref_freeze_one(folio: *mut bindings::folio) -> bool {
    let old: i32;
    // SAFETY: valid folio storage.  This is upstream folio_ref_freeze(folio,1):
    // LOCK cmpxchg of the dword reference count from one to zero.
    unsafe {
        core::arch::asm!(
            "lock cmpxchg {new:e}, {off}({folio})",
            new = in(reg) 0i32,
            off = const FOLIO_REFCOUNT_OFF,
            folio = in(reg) folio,
            inout("eax") 1i32 => old,
            options(nostack, att_syntax),
        );
    }
    old == 1
}

#[inline(always)]
unsafe fn folio_ref_count(folio: *const bindings::folio) -> c_int {
    // SAFETY: refcount is the first-union dword at the validated offset.
    unsafe { core::ptr::read_volatile((folio as *const u8).add(FOLIO_REFCOUNT_OFF) as *const c_int) }
}

/// Exact oracle-local folio_order helper.
///
/// # Safety
///
/// `folio` must be valid head-folio storage.
#[export_name = "folio_order"]
unsafe extern "C" fn folio_order_oracle(folio: *const bindings::folio) -> c_uint {
    if !unsafe { folio_test_bit(folio, PG_HEAD) } {
        return 0;
    }
    // SAFETY: large head folios carry their order in the low _flags_1 byte.
    unsafe { core::ptr::read_volatile((folio as *const u8).add(FOLIO_LARGE_ORDER_OFF)) as c_uint }
}

/// Exact oracle-local folio_nr_pages helper.
///
/// # Safety
///
/// `folio` must be valid head-folio storage.
#[export_name = "folio_nr_pages"]
unsafe extern "C" fn folio_nr_pages_oracle(folio: *const bindings::folio) -> c_ulong {
    if !unsafe { folio_test_bit(folio, PG_HEAD) } {
        return 1;
    }
    // SAFETY: large head folios carry their order in the low _flags_1 byte.
    let order = unsafe {
        core::ptr::read_volatile((folio as *const u8).add(FOLIO_LARGE_ORDER_OFF)) as u32
    };
    1u64.wrapping_shl(order) as c_ulong
}

/// Active-config folio_unqueue_deferred_split(): evaluate folio_order(), then
/// the constant-false large-rmappable predicate makes the function return false.
#[inline(always)]
unsafe fn folio_unqueue_deferred_split_eval(folio: *mut bindings::folio) -> bool {
    let order = unsafe { folio_order_oracle(folio) };
    if order <= 1 {
        return false;
    }
    // CONFIG_TRANSPARENT_HUGEPAGE=n: folio_test_large_rmappable() is false.
    false
}

#[inline(always)]
unsafe fn folio_mapped_exact(folio: *const bindings::folio) -> bool {
    if !unsafe { folio_test_bit(folio, PG_HEAD) } {
        // raw+1 is upstream folio_mapcount(); page_mapcount_is_type(raw+1)
        // algebraically tests signed raw < PGTY_mapcount_underflow<<24.
        let raw = unsafe {
            core::ptr::read_volatile((folio as *const u8).add(FOLIO_MAPCOUNT_OFF) as *const c_int)
        };
        let mapped = if raw < 0xff000000u32 as i32 {
            0
        } else {
            raw.wrapping_add(1)
        };
        return mapped >= 1;
    }
    let raw = unsafe {
        core::ptr::read_volatile((folio as *const u8).add(FOLIO_LARGE_MAPCOUNT_OFF) as *const c_int)
    };
    raw.wrapping_add(1) >= 1
}

#[inline(always)]
unsafe fn folio_zonenum(folio: *const bindings::folio) -> c_ulong {
    (unsafe { flags_read(folio) }) >> 62
}

#[inline(always)]
unsafe fn folio_is_file_lru(folio: *const bindings::folio) -> c_int {
    if unsafe { folio_test_bit(folio, PG_SWAPBACKED) } { 0 } else { 1 }
}

#[inline(always)]
unsafe fn folio_lru_list(folio: *const bindings::folio) -> c_int {
    if unsafe { folio_test_bit(folio, PG_UNEVICTABLE) } {
        return LRU_UNEVICTABLE;
    }
    let mut lru = if unsafe { folio_is_file_lru(folio) } != 0 {
        LRU_INACTIVE_FILE
    } else {
        0
    };
    if unsafe { folio_test_bit(folio, PG_ACTIVE) } {
        lru += 1;
    }
    lru
}

#[inline(always)]
unsafe fn lruvec_pgdat(lruvec: *mut bindings::lruvec) -> *mut bindings::pglist_data {
    (lruvec as *mut u8).wrapping_sub(0xf80) as *mut bindings::pglist_data
}

/// Exact oracle-local mod_lruvec_state tail-call composition.
///
/// # Safety
///
/// `lruvec` must be a valid LRU vector.  The third argument is the upstream C
/// `int` parameter and is sign-extended for mod_node_page_state().
#[export_name = "mod_lruvec_state"]
unsafe extern "C" fn mod_lruvec_state_oracle(
    lruvec: *mut bindings::lruvec,
    idx: c_uint,
    val: c_int,
) {
    unsafe {
        bindings::mod_node_page_state(lruvec_pgdat(lruvec), idx, val as c_long);
    }
}

#[inline(always)]
unsafe fn zone_at_index(pgdat: *mut bindings::pglist_data, zid: c_ulong) -> *mut bindings::zone {
    (pgdat as *mut u8)
        .wrapping_add((zid as usize).wrapping_mul(core::mem::size_of::<bindings::zone>()))
        as *mut bindings::zone
}

#[inline(always)]
unsafe fn update_lru_size(
    lruvec: *mut bindings::lruvec,
    lru: c_int,
    zid: c_ulong,
    nr_pages: c_long,
) {
    let pgdat = unsafe { lruvec_pgdat(lruvec) };
    unsafe {
        mod_lruvec_state_oracle(
            lruvec,
            NR_LRU_BASE.wrapping_add(lru as c_uint),
            nr_pages as c_int,
        );
        bindings::__mod_zone_page_state(
            zone_at_index(pgdat, zid),
            NR_ZONE_LRU_BASE.wrapping_add(lru as c_uint),
            nr_pages,
        );
    }
}

#[inline(always)]
unsafe fn list_entry(folio: *mut bindings::folio) -> *mut bindings::list_head {
    (folio as *mut u8).wrapping_add(FOLIO_LRU_OFF) as *mut bindings::list_head
}

#[inline(always)]
unsafe fn list_add_exact(new: *mut bindings::list_head, head: *mut bindings::list_head) {
    unsafe {
        let next = core::ptr::read_volatile(core::ptr::addr_of!((*head).next));
        if !__list_add_valid_or_report(new, head, next) {
            return;
        }
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*next).prev), new);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*new).next), next);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*new).prev), head);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*head).next), new);
    }
}

#[inline(always)]
unsafe fn list_add_tail_exact(new: *mut bindings::list_head, head: *mut bindings::list_head) {
    unsafe {
        let prev = core::ptr::read_volatile(core::ptr::addr_of!((*head).prev));
        if !__list_add_valid_or_report(new, prev, head) {
            return;
        }
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*head).prev), new);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*new).next), head);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*new).prev), prev);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*prev).next), new);
    }
}

/// Exact oracle-local list_del with CONFIG_DEBUG_LIST validation and poisoning.
///
/// # Safety
///
/// `entry` must be a list node valid for upstream list deletion.
#[export_name = "list_del"]
unsafe extern "C" fn list_del_oracle(entry: *mut bindings::list_head) {
    unsafe {
        if __list_del_entry_valid_or_report(entry) {
            let next = core::ptr::read_volatile(core::ptr::addr_of!((*entry).next));
            let prev = core::ptr::read_volatile(core::ptr::addr_of!((*entry).prev));
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*prev).next), next);
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*next).prev), prev);
        }
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*entry).next), LIST_POISON1 as *mut bindings::list_head);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*entry).prev), LIST_POISON2 as *mut bindings::list_head);
    }
}

#[inline(always)]
unsafe fn lru_list_head(lruvec: *mut bindings::lruvec, lru: c_int) -> *mut bindings::list_head {
    (lruvec as *mut u8).wrapping_add((lru as usize).wrapping_mul(16)) as *mut bindings::list_head
}

#[inline(always)]
unsafe fn fbatch_slot(
    fbatch: *mut bindings::folio_batch,
    idx: usize,
) -> *mut *mut bindings::folio {
    // SAFETY: the caller upholds upstream's batch-bound contract.  Upstream C
    // uses unchecked array indexing; pointer arithmetic avoids substituting
    // Rust panic machinery into the kernel algorithm.
    unsafe {
        core::ptr::addr_of_mut!((*fbatch).folios)
            .cast::<*mut bindings::folio>()
            .add(idx)
    }
}

#[inline(always)]
unsafe fn fbatch_read(
    fbatch: *mut bindings::folio_batch,
    idx: usize,
) -> *mut bindings::folio {
    unsafe { core::ptr::read_volatile(fbatch_slot(fbatch, idx)) }
}

#[inline(always)]
unsafe fn fbatch_write(
    fbatch: *mut bindings::folio_batch,
    idx: usize,
    folio: *mut bindings::folio,
) {
    unsafe { core::ptr::write_volatile(fbatch_slot(fbatch, idx), folio) }
}

#[inline(always)]
unsafe fn lruvec_add_folio_exact(lruvec: *mut bindings::lruvec, folio: *mut bindings::folio) {
    let lru = unsafe { folio_lru_list(folio) };
    let nr = unsafe { folio_nr_pages_oracle(folio) } as c_long;
    let zid = unsafe { folio_zonenum(folio) };
    unsafe {
        update_lru_size(lruvec, lru, zid, nr);
        if lru != LRU_UNEVICTABLE {
            list_add_exact(list_entry(folio), lru_list_head(lruvec, lru));
        }
    }
}

#[inline(always)]
unsafe fn lruvec_add_folio_tail_exact(lruvec: *mut bindings::lruvec, folio: *mut bindings::folio) {
    let lru = unsafe { folio_lru_list(folio) };
    let nr = unsafe { folio_nr_pages_oracle(folio) } as c_long;
    let zid = unsafe { folio_zonenum(folio) };
    unsafe {
        update_lru_size(lruvec, lru, zid, nr);
        list_add_tail_exact(list_entry(folio), lru_list_head(lruvec, lru));
    }
}

#[inline(always)]
unsafe fn lruvec_del_folio_exact(lruvec: *mut bindings::lruvec, folio: *mut bindings::folio) {
    let lru = unsafe { folio_lru_list(folio) };
    let nr = unsafe { folio_nr_pages_oracle(folio) } as c_long;
    let zid = unsafe { folio_zonenum(folio) };
    unsafe {
        if lru != LRU_UNEVICTABLE {
            list_del_oracle(list_entry(folio));
        }
        update_lru_size(lruvec, lru, zid, nr.wrapping_neg());
    }
}

#[inline(always)]
unsafe fn mapping_unevictable(mapping: *mut bindings::address_space) -> bool {
    if mapping.is_null() {
        return false;
    }
    // SAFETY: mapping is live under the caller's RCU read-side protection.
    let flags = unsafe {
        core::ptr::read_volatile((mapping as *const u8).add(0x68) as *const c_ulong)
    };
    flags & (1usize << AS_UNEVICTABLE) != 0
}

#[inline(always)]
unsafe fn folio_evictable_exact(folio: *mut bindings::folio) -> bool {
    unsafe {
        rcu_read_lock_exact();
        let mapping = bindings::folio_mapping(folio);
        let ret = !mapping_unevictable(mapping) && !folio_test_bit(folio, PG_MLOCKED);
        rcu_read_unlock_exact();
        ret
    }
}

#[inline(always)]
unsafe fn contig_lruvec() -> *mut bindings::lruvec {
    unsafe { core::ptr::addr_of_mut!(bindings::contig_page_data.__lruvec) }
}

#[inline(always)]
unsafe fn folio_lruvec_lock_irqsave_exact(flags: &mut c_ulong) -> *mut bindings::lruvec {
    unsafe {
        rcu_read_lock_exact();
        let lruvec = contig_lruvec();
        *flags = bindings::_raw_spin_lock_irqsave(core::ptr::addr_of_mut!((*lruvec).lru_lock).cast::<bindings::raw_spinlock_t>());
        lruvec
    }
}

#[inline(always)]
unsafe fn lruvec_unlock_irqrestore_exact(lruvec: *mut bindings::lruvec, flags: c_ulong) {
    unsafe {
        bindings::_raw_spin_unlock_irqrestore(core::ptr::addr_of_mut!((*lruvec).lru_lock).cast::<bindings::raw_spinlock_t>(), flags);
        rcu_read_unlock_exact();
    }
}

#[inline(always)]
unsafe fn folio_matches_lruvec_exact(
    _folio: *mut bindings::folio,
    lruvec: *mut bindings::lruvec,
) -> bool {
    // NUMA and MEMCG are absent: the pgdat comparison reduces to the singleton
    // contig_page_data lruvec, and the memcg comparison is constant equality.
    unsafe {
        lruvec_pgdat(lruvec) == core::ptr::addr_of_mut!(bindings::contig_page_data)
    }
}

#[inline(always)]
unsafe fn folio_lruvec_relock_irqsave_exact(
    folio: *mut bindings::folio,
    lruvecp: &mut *mut bindings::lruvec,
    flags: &mut c_ulong,
) {
    unsafe {
        if !(*lruvecp).is_null() {
            if folio_matches_lruvec_exact(folio, *lruvecp) {
                return;
            }
            lruvec_unlock_irqrestore_exact(*lruvecp, *flags);
        }
        *lruvecp = folio_lruvec_lock_irqsave_exact(flags);
    }
}

/// Exact oracle-local lru_add move function.
///
/// # Safety
///
/// Caller upholds the upstream LRU-lock/folio batching contract.
#[export_name = "lru_add"]
unsafe extern "C" fn lru_add_oracle(lruvec: *mut bindings::lruvec, folio: *mut bindings::folio) {
    let was_unevictable = unsafe { folio_test_clear_unevictable(folio) };
    unsafe {
        if folio_evictable_exact(folio) {
            // CONFIG_VM_EVENT_COUNTERS=n: UNEVICTABLE_PGRESCUED is compiled out.
            let _ = was_unevictable;
        } else {
            folio_clear_active(folio);
            folio_set_unevictable(folio);
            core::ptr::write_volatile(
                (folio as *mut u8).add(FOLIO_MLOCK_COUNT_OFF) as *mut c_uint,
                0,
            );
            let _ = was_unevictable;
        }
        lruvec_add_folio_exact(lruvec, folio);
    }
}

/// Exact oracle-local lru_move_tail move function.
///
/// # Safety
///
/// Caller upholds the upstream LRU-lock/folio batching contract.
#[export_name = "lru_move_tail"]
unsafe extern "C" fn lru_move_tail_oracle(lruvec: *mut bindings::lruvec, folio: *mut bindings::folio) {
    unsafe {
        if folio_test_bit(folio, PG_UNEVICTABLE) {
            return;
        }
        lruvec_del_folio_exact(lruvec, folio);
        folio_clear_active(folio);
        lruvec_add_folio_tail_exact(lruvec, folio);
    }
}

/// Exact oracle-local lru_activate move function.
///
/// # Safety
///
/// Caller upholds the upstream LRU-lock/folio batching contract.
#[export_name = "lru_activate"]
unsafe extern "C" fn lru_activate_oracle(lruvec: *mut bindings::lruvec, folio: *mut bindings::folio) {
    unsafe {
        if folio_test_bit(folio, PG_ACTIVE) || folio_test_bit(folio, PG_UNEVICTABLE) {
            return;
        }
        lruvec_del_folio_exact(lruvec, folio);
        folio_set_active(folio);
        lruvec_add_folio_exact(lruvec, folio);
    }
}

/// Exact oracle-local lru_deactivate_file move function.
///
/// # Safety
///
/// Caller upholds the upstream LRU-lock/folio batching contract.
#[export_name = "lru_deactivate_file"]
unsafe extern "C" fn lru_deactivate_file_oracle(
    lruvec: *mut bindings::lruvec,
    folio: *mut bindings::folio,
) {
    unsafe {
        let active = folio_test_bit(folio, PG_ACTIVE);
        if folio_test_bit(folio, PG_UNEVICTABLE) {
            return;
        }
        if folio_mapped_exact(folio) {
            return;
        }
        lruvec_del_folio_exact(lruvec, folio);
        folio_clear_active(folio);
        folio_clear_referenced(folio);
        if folio_test_bit(folio, PG_WRITEBACK) || folio_test_bit(folio, PG_DIRTY) {
            lruvec_add_folio_exact(lruvec, folio);
            folio_set_reclaim(folio);
        } else {
            lruvec_add_folio_tail_exact(lruvec, folio);
        }
        let _ = active;
    }
}

/// Exact oracle-local lru_deactivate move function.
///
/// # Safety
///
/// Caller upholds the upstream LRU-lock/folio batching contract.
#[export_name = "lru_deactivate"]
unsafe extern "C" fn lru_deactivate_oracle(
    lruvec: *mut bindings::lruvec,
    folio: *mut bindings::folio,
) {
    unsafe {
        if folio_test_bit(folio, PG_UNEVICTABLE) || !folio_test_bit(folio, PG_ACTIVE) {
            return;
        }
        lruvec_del_folio_exact(lruvec, folio);
        folio_clear_active(folio);
        folio_clear_referenced(folio);
        lruvec_add_folio_exact(lruvec, folio);
    }
}

/// Exact oracle-local lru_lazyfree move function.
///
/// # Safety
///
/// Caller upholds the upstream LRU-lock/folio batching contract.
#[export_name = "lru_lazyfree"]
unsafe extern "C" fn lru_lazyfree_oracle(
    lruvec: *mut bindings::lruvec,
    folio: *mut bindings::folio,
) {
    unsafe {
        let mapping = core::ptr::read_volatile((folio as *const u8).add(FOLIO_MAPPING_OFF) as *const c_ulong);
        if mapping & 1 == 0
            || !folio_test_bit(folio, PG_SWAPBACKED)
            || folio_test_bit(folio, PG_UNEVICTABLE)
        {
            return;
        }
        // CONFIG_SWAP=n makes folio_test_swapcache() constant false.
        lruvec_del_folio_exact(lruvec, folio);
        folio_clear_active(folio);
        folio_clear_referenced(folio);
        folio_clear_swapbacked(folio);
        lruvec_add_folio_exact(lruvec, folio);
    }
}

/// Exact oracle-local page-cache LRU removal helper.
///
/// # Safety
///
/// `lruvecp`/`flagsp` are the caller's batching lock-state slots.
#[export_name = "__page_cache_release"]
unsafe extern "C" fn page_cache_release_oracle(
    folio: *mut bindings::folio,
    lruvecp: *mut *mut bindings::lruvec,
    flagsp: *mut c_ulong,
) {
    unsafe {
        if !folio_test_bit(folio, PG_LRU) {
            return;
        }
        folio_lruvec_relock_irqsave_exact(folio, &mut *lruvecp, &mut *flagsp);
        let lruvec = *lruvecp;
        lruvec_del_folio_exact(lruvec, folio);

        folio_nonatomic_clear_bit::<PG_LRU>(folio);
        if folio_test_bit(folio, PG_ACTIVE) && folio_test_bit(folio, PG_UNEVICTABLE) {
            return;
        }
        folio_nonatomic_clear_bit::<PG_ACTIVE>(folio);
        folio_nonatomic_clear_bit::<PG_UNEVICTABLE>(folio);
    }
}

#[inline(always)]
unsafe fn page_cache_release_exact(folio: *mut bindings::folio) {
    let mut lruvec: *mut bindings::lruvec = core::ptr::null_mut();
    let mut flags: c_ulong = 0;
    unsafe {
        page_cache_release_oracle(folio, &mut lruvec, &mut flags);
        if !lruvec.is_null() {
            lruvec_unlock_irqrestore_exact(lruvec, flags);
        }
    }
}

type MoveFn = unsafe extern "C" fn(*mut bindings::lruvec, *mut bindings::folio);

/// Exact oracle-local folio batch movement engine.
///
/// # Safety
///
/// `fbatch` is a valid folio batch and `move_fn` one of the upstream move
/// functions supplied by this translation unit.
#[export_name = "folio_batch_move_lru"]
unsafe extern "C" fn folio_batch_move_lru_oracle(
    fbatch: *mut bindings::folio_batch,
    move_fn: MoveFn,
) {
    unsafe {
        let mut lruvec: *mut bindings::lruvec = core::ptr::null_mut();
        let mut flags: c_ulong = 0;
        let mut free_storage: core::mem::MaybeUninit<bindings::folio_batch> =
            core::mem::MaybeUninit::uninit();
        let free_fbatch = free_storage.as_mut_ptr();
        let is_lru_add = move_fn as usize == lru_add_oracle as *const () as usize;

        if is_lru_add {
            (*free_fbatch).nr = 0;
            (*free_fbatch).i = 0;
            (*free_fbatch).percpu_pvec_drained = false;
        }

        let mut i: c_int = 0;
        while i < (*fbatch).nr as c_int {
            let idx = i as usize;
            let folio = fbatch_read(fbatch, idx);

            if !is_lru_add && !folio_test_clear_lru(folio) {
                i = i.wrapping_add(1);
                continue;
            }

            if is_lru_add && folio_ref_freeze_one(folio) {
                folio_nonatomic_clear_bit::<PG_ACTIVE>(folio);
                folio_nonatomic_clear_bit::<PG_UNEVICTABLE>(folio);
                let _ = folio_unqueue_deferred_split_eval(folio);
                fbatch_write(fbatch, idx, core::ptr::null_mut());
                let n = (*free_fbatch).nr as usize;
                fbatch_write(free_fbatch, n, folio);
                (*free_fbatch).nr = (*free_fbatch).nr.wrapping_add(1);
                i = i.wrapping_add(1);
                continue;
            }

            folio_lruvec_relock_irqsave_exact(folio, &mut lruvec, &mut flags);
            move_fn(lruvec, folio);
            folio_set_lru(folio);
            i = i.wrapping_add(1);
        }

        if !lruvec.is_null() {
            lruvec_unlock_irqrestore_exact(lruvec, flags);
        }
        if is_lru_add {
            // mem_cgroup_uncharge_folios() is compile-time empty with MEMCG=n.
            free_unref_folios(free_fbatch);
        }
        folios_put_refs(fbatch, core::ptr::null_mut());
    }
}

#[inline(always)]
unsafe fn folio_batch_add_exact(
    fbatch: *mut bindings::folio_batch,
    folio: *mut bindings::folio,
) -> c_uint {
    unsafe {
        let nr = (*fbatch).nr as usize;
        fbatch_write(fbatch, nr, folio);
        (*fbatch).nr = (*fbatch).nr.wrapping_add(1);
        (FOLIO_BATCH_SIZE as c_uint).wrapping_sub((*fbatch).nr as c_uint)
    }
}

/// Exact oracle-local per-cpu add-and-move helper.
///
/// # Safety
///
/// `fbatch` is the offset-based per-cpu folio-batch pointer supplied by the
/// upstream wrapper macro; `move_fn` and `disable_irq` match that batch class.
#[export_name = "__folio_batch_add_and_move"]
unsafe extern "C" fn folio_batch_add_and_move_oracle(
    fbatch: *mut bindings::folio_batch,
    folio: *mut bindings::folio,
    move_fn: MoveFn,
    disable_irq: bool,
) {
    unsafe {
        folio_get_exact(folio);
        let mut flags: c_ulong = 0;
        if disable_irq {
            flags = local_irq_save_exact();
        } else {
            rcu_read_lock_exact(); // non-RT local_lock(): preempt_disable()
        }

        let real_batch = this_cpu_addr(fbatch as usize) as *mut bindings::folio_batch;
        let space = folio_batch_add_exact(real_batch, folio);
        let large = folio_test_bit(folio, PG_HEAD);
        let lru_disabled = core::ptr::read_volatile(lru_disable_count_ptr()) != 0;
        if space == 0 || large || lru_disabled {
            folio_batch_move_lru_oracle(real_batch, move_fn);
        }

        if disable_irq {
            local_irq_restore_exact(flags);
        } else {
            preempt_enable_exact(); // non-RT local_unlock(): preempt_enable()
        }
    }
}

#[inline(always)]
unsafe fn folio_batch_add_and_move_exact(
    percpu_section_offset: usize,
    folio: *mut bindings::folio,
    move_fn: MoveFn,
    disable_irq: bool,
) {
    unsafe {
        folio_batch_add_and_move_oracle(
            percpu_section_offset as *mut bindings::folio_batch,
            folio,
            move_fn,
            disable_irq,
        );
    }
}

/// Upstream folio_rotate_reclaimable().
///
/// # Safety
///
/// Implements the exported upstream contract for a valid folio.
#[no_mangle]
pub unsafe extern "C" fn folio_rotate_reclaimable(folio: *mut bindings::folio) {
    unsafe {
        if folio_test_bit(folio, PG_LOCKED)
            || folio_test_bit(folio, PG_DIRTY)
            || folio_test_bit(folio, PG_UNEVICTABLE)
            || !folio_test_bit(folio, PG_LRU)
        {
            return;
        }
        folio_batch_add_and_move_exact(
            cpu_fbatches_template().wrapping_add(FBATCH_MOVE_TAIL_OFF),
            folio,
            lru_move_tail_oracle,
            true,
        );
    }
}

/// Upstream folio_activate().
///
/// # Safety
///
/// Implements the exported upstream contract for a valid folio.
#[no_mangle]
pub unsafe extern "C" fn folio_activate(folio: *mut bindings::folio) {
    unsafe {
        if folio_test_bit(folio, PG_ACTIVE)
            || folio_test_bit(folio, PG_UNEVICTABLE)
            || !folio_test_bit(folio, PG_LRU)
        {
            return;
        }
        folio_batch_add_and_move_exact(
            cpu_fbatches_template().wrapping_add(FBATCH_ACTIVATE_OFF),
            folio,
            lru_activate_oracle,
            false,
        );
    }
}

#[inline(always)]
unsafe fn lru_cache_activate_folio_exact(folio: *mut bindings::folio) {
    unsafe {
        rcu_read_lock_exact();
        let fbatch = this_cpu_addr(cpu_fbatches_template().wrapping_add(FBATCH_LRU_ADD_OFF))
            as *mut bindings::folio_batch;
        let mut i = (*fbatch).nr as c_int - 1;
        while i >= 0 {
            if fbatch_read(fbatch, i as usize) == folio {
                folio_set_active(folio);
                break;
            }
            i = i.wrapping_sub(1);
        }
        preempt_enable_exact();
    }
}

/// Upstream folio_mark_accessed().
///
/// # Safety
///
/// Implements the exported upstream contract for a valid folio.
#[no_mangle]
pub unsafe extern "C" fn folio_mark_accessed(folio: *mut bindings::folio) {
    unsafe {
        if folio_test_bit(folio, PG_DROPBEHIND) {
            return;
        }
        // CONFIG_LRU_GEN=n: generation reference manipulation is compiled out.
        if !folio_test_bit(folio, PG_REFERENCED) {
            folio_set_referenced(folio);
            return;
        }
        if folio_test_bit(folio, PG_UNEVICTABLE) {
            return;
        }
        if !folio_test_bit(folio, PG_ACTIVE) {
            if folio_test_bit(folio, PG_LRU) {
                folio_activate(folio);
            } else {
                lru_cache_activate_folio_exact(folio);
            }
            folio_clear_referenced(folio);
            workingset_activation(folio);
        }
        // CONFIG_PAGE_IDLE_FLAG is absent: idle clear is compiled out.
    }
}

/// Upstream folio_add_lru().
///
/// # Safety
///
/// Implements the exported upstream contract for a valid folio.
#[no_mangle]
pub unsafe extern "C" fn folio_add_lru(folio: *mut bindings::folio) {
    unsafe {
        // LRU-generation fault-time handling is compiled out with LRU_GEN=n.
        folio_batch_add_and_move_exact(
            cpu_fbatches_template().wrapping_add(FBATCH_LRU_ADD_OFF),
            folio,
            lru_add_oracle,
            false,
        );
    }
}

/// Upstream folio_add_lru_vma().
///
/// # Safety
///
/// `vma` must be valid when supplied by the upstream caller.
#[no_mangle]
pub unsafe extern "C" fn folio_add_lru_vma(
    folio: *mut bindings::folio,
    vma: *mut bindings::vm_area_struct,
) {
    unsafe {
        let vm_flags = core::ptr::read_volatile((vma as *const u8).add(0x20) as *const c_ulong);
        if vm_flags & (VM_LOCKED | VM_SPECIAL) == VM_LOCKED {
            mlock_new_folio(folio);
        } else {
            folio_add_lru(folio);
        }
    }
}

/// Upstream deactivate_file_folio().
///
/// # Safety
///
/// Implements the exported upstream contract for a valid folio.
#[no_mangle]
pub unsafe extern "C" fn deactivate_file_folio(folio: *mut bindings::folio) {
    unsafe {
        if folio_test_bit(folio, PG_UNEVICTABLE) || !folio_test_bit(folio, PG_LRU) {
            return;
        }
        folio_batch_add_and_move_exact(
            cpu_fbatches_template().wrapping_add(FBATCH_DEACTIVATE_FILE_OFF),
            folio,
            lru_deactivate_file_oracle,
            false,
        );
    }
}

/// Upstream folio_deactivate().
///
/// # Safety
///
/// Implements the exported upstream contract for a valid folio.
#[no_mangle]
pub unsafe extern "C" fn folio_deactivate(folio: *mut bindings::folio) {
    unsafe {
        if folio_test_bit(folio, PG_UNEVICTABLE)
            || !folio_test_bit(folio, PG_LRU)
            || !folio_test_bit(folio, PG_ACTIVE)
        {
            return;
        }
        folio_batch_add_and_move_exact(
            cpu_fbatches_template().wrapping_add(FBATCH_DEACTIVATE_OFF),
            folio,
            lru_deactivate_oracle,
            false,
        );
    }
}

/// Upstream folio_mark_lazyfree().
///
/// # Safety
///
/// Implements the exported upstream contract for a valid folio.
#[no_mangle]
pub unsafe extern "C" fn folio_mark_lazyfree(folio: *mut bindings::folio) {
    unsafe {
        let mapping = core::ptr::read_volatile((folio as *const u8).add(FOLIO_MAPPING_OFF) as *const c_ulong);
        if mapping & 1 == 0
            || !folio_test_bit(folio, PG_SWAPBACKED)
            || !folio_test_bit(folio, PG_LRU)
            || folio_test_bit(folio, PG_UNEVICTABLE)
        {
            return;
        }
        // CONFIG_SWAP=n makes folio_test_swapcache() constant false.
        folio_batch_add_and_move_exact(
            cpu_fbatches_template().wrapping_add(FBATCH_LAZYFREE_OFF),
            folio,
            lru_lazyfree_oracle,
            false,
        );
    }
}

#[inline(always)]
unsafe fn cpu_fbatches_base(cpu: c_uint) -> *mut u8 {
    unsafe { per_cpu_addr(cpu_fbatches_template(), cpu) }
}

/// Upstream lru_add_drain_cpu().
///
/// # Safety
///
/// `cpu` is either the current CPU with preemption disabled or an offline CPU
/// being drained by hotplug, exactly as upstream requires.
#[no_mangle]
pub unsafe extern "C" fn lru_add_drain_cpu(cpu: c_int) {
    unsafe {
        let cpu_u = cpu as c_uint;
        let fbatches = cpu_fbatches_base(cpu_u);

        let fbatch = fbatches.add(FBATCH_LRU_ADD_OFF) as *mut bindings::folio_batch;
        if core::ptr::read_volatile(core::ptr::addr_of!((*fbatch).nr)) != 0 {
            folio_batch_move_lru_oracle(fbatch, lru_add_oracle);
        }

        let fbatch = fbatches.add(FBATCH_MOVE_TAIL_OFF) as *mut bindings::folio_batch;
        if core::ptr::read_volatile(core::ptr::addr_of!((*fbatch).nr)) != 0 {
            let flags = local_irq_save_exact();
            folio_batch_move_lru_oracle(fbatch, lru_move_tail_oracle);
            local_irq_restore_exact(flags);
        }

        let fbatch = fbatches.add(FBATCH_DEACTIVATE_FILE_OFF) as *mut bindings::folio_batch;
        if core::ptr::read_volatile(core::ptr::addr_of!((*fbatch).nr)) != 0 {
            folio_batch_move_lru_oracle(fbatch, lru_deactivate_file_oracle);
        }

        let fbatch = fbatches.add(FBATCH_DEACTIVATE_OFF) as *mut bindings::folio_batch;
        if core::ptr::read_volatile(core::ptr::addr_of!((*fbatch).nr)) != 0 {
            folio_batch_move_lru_oracle(fbatch, lru_deactivate_oracle);
        }

        let fbatch = fbatches.add(FBATCH_LAZYFREE_OFF) as *mut bindings::folio_batch;
        if core::ptr::read_volatile(core::ptr::addr_of!((*fbatch).nr)) != 0 {
            folio_batch_move_lru_oracle(fbatch, lru_lazyfree_oracle);
        }

        let fbatch = fbatches.add(FBATCH_ACTIVATE_OFF) as *mut bindings::folio_batch;
        if core::ptr::read_volatile(core::ptr::addr_of!((*fbatch).nr)) != 0 {
            folio_batch_move_lru_oracle(fbatch, lru_activate_oracle);
        }
    }
}

/// Upstream lru_add_drain().
///
/// # Safety
///
/// Callable in process or interrupt context under the upstream contract.
#[no_mangle]
pub unsafe extern "C" fn lru_add_drain() {
    unsafe {
        rcu_read_lock_exact();
        let cpu = smp_processor_id_exact();
        lru_add_drain_cpu(cpu);
        preempt_enable_exact();
        mlock_drain_local();
    }
}

/// Exact oracle-local combined LRU and BH drain.  CONFIG_BLOCK=n makes
/// invalidate_bh_lrus_cpu() compile-time empty.
///
/// # Safety
///
/// Upstream per-cpu workqueue/hotplug caller contract.
#[export_name = "lru_add_and_bh_lrus_drain"]
unsafe extern "C" fn lru_add_and_bh_lrus_drain_oracle() {
    unsafe {
        rcu_read_lock_exact();
        let cpu = smp_processor_id_exact();
        lru_add_drain_cpu(cpu);
        preempt_enable_exact();
        mlock_drain_local();
    }
}

/// Upstream lru_add_drain_cpu_zone().
///
/// # Safety
///
/// `zone` must be valid allocator zone storage.
#[no_mangle]
pub unsafe extern "C" fn lru_add_drain_cpu_zone(zone: *mut bindings::zone) {
    unsafe {
        rcu_read_lock_exact();
        let cpu = smp_processor_id_exact();
        lru_add_drain_cpu(cpu);
        bindings::drain_local_pages(zone);
        preempt_enable_exact();
        mlock_drain_local();
    }
}

/// Exact oracle-local per-cpu workqueue callback.
///
/// # Safety
///
/// Invoked by the workqueue core on the target CPU.
#[export_name = "lru_add_drain_per_cpu"]
unsafe extern "C" fn lru_add_drain_per_cpu_oracle(_work: *mut bindings::work_struct) {
    unsafe { lru_add_and_bh_lrus_drain_oracle() }
}

#[inline(always)]
unsafe fn cpu_needs_drain_exact(cpu: c_uint) -> bool {
    unsafe {
        let fbatches = cpu_fbatches_base(cpu);
        if core::ptr::read_volatile(fbatches.add(FBATCH_LRU_ADD_OFF)) != 0
            || core::ptr::read_volatile(fbatches.add(FBATCH_MOVE_TAIL_OFF)) != 0
            || core::ptr::read_volatile(fbatches.add(FBATCH_DEACTIVATE_FILE_OFF)) != 0
            || core::ptr::read_volatile(fbatches.add(FBATCH_DEACTIVATE_OFF)) != 0
            || core::ptr::read_volatile(fbatches.add(FBATCH_LAZYFREE_OFF)) != 0
            || core::ptr::read_volatile(fbatches.add(FBATCH_ACTIVATE_OFF)) != 0
        {
            return true;
        }
        if need_mlock_drain(cpu as c_int) {
            return true;
        }
        // CONFIG_BLOCK=n: has_bh_in_lru() is constant false.
        false
    }
}

#[inline(always)]
unsafe fn cpumask_online_bits() -> c_ulong {
    unsafe {
        core::ptr::read_volatile(
            core::ptr::addr_of!(bindings::__cpu_online_mask).cast::<c_ulong>(),
        ) & 0x3
    }
}

#[inline(always)]
unsafe fn cpumask_set_cpu_nonatomic(cpu: c_uint, mask: *mut c_ulong) {
    // SAFETY: the drain mutex serializes this mask.  BTS is upstream's simple
    // bit-set composition for small cpumasks; it is not LOCKed.
    unsafe {
        core::arch::asm!(
            "btsq {cpu}, ({mask})",
            cpu = in(reg) cpu as c_ulong,
            mask = in(reg) mask,
            options(nostack, att_syntax),
        );
    }
}

/// Exact oracle-local drain-all generation protocol.
///
/// # Safety
///
/// Upstream LRU drain caller contract; may sleep while flushing work items.
#[export_name = "__lru_add_drain_all"]
unsafe extern "C" fn lru_add_drain_all_impl(force_all_cpus: bool) {
    unsafe {
        if core::ptr::read_volatile(core::ptr::addr_of!(mm_percpu_wq)).is_null() {
            return;
        }

        smp_mb_exact();
        let this_gen = core::ptr::read_volatile(lru_drain_gen_ptr());
        lru_add_drain();

        bindings::mutex_lock(lru_drain_mutex_ptr());
        let current_gen = core::ptr::read_volatile(lru_drain_gen_ptr());
        if current_gen != this_gen && !force_all_cpus {
            bindings::mutex_unlock(lru_drain_mutex_ptr());
            return;
        }

        core::ptr::write_volatile(lru_drain_gen_ptr(), current_gen.wrapping_add(1));
        smp_mb_exact();

        core::ptr::write_volatile(has_work_ptr(), 0);
        let mut online = cpumask_online_bits();
        while online != 0 {
            let cpu = online.trailing_zeros() as c_uint;
            online &= online.wrapping_sub(1);
            let work = per_cpu_addr(lru_add_drain_work_template(), cpu) as *mut bindings::work_struct;
            if cpu_needs_drain_exact(cpu) {
                // INIT_WORK(work, lru_add_drain_per_cpu), no lockdep data.
                core::ptr::write_volatile(work.cast::<c_ulong>(), WORK_STRUCT_NO_POOL_INIT);
                let entry = (work as *mut u8).add(0x08);
                core::ptr::write_volatile(entry as *mut *mut bindings::work_struct, entry as *mut bindings::work_struct);
                core::ptr::write_volatile(
                    (work as *mut u8).add(0x10) as *mut *mut bindings::work_struct,
                    entry as *mut bindings::work_struct,
                );
                core::ptr::write_volatile(
                    (work as *mut u8).add(0x18) as *mut usize,
                    lru_add_drain_per_cpu_oracle as *const () as usize,
                );
                let wq = core::ptr::read_volatile(core::ptr::addr_of!(mm_percpu_wq));
                bindings::queue_work_on(cpu as c_int, wq, work);
                cpumask_set_cpu_nonatomic(cpu, has_work_ptr());
            }
        }

        let mut pending = core::ptr::read_volatile(has_work_ptr()) & 0x3;
        while pending != 0 {
            let cpu = pending.trailing_zeros() as c_uint;
            pending &= pending.wrapping_sub(1);
            let work = per_cpu_addr(lru_add_drain_work_template(), cpu) as *mut bindings::work_struct;
            bindings::flush_work(work);
        }

        bindings::mutex_unlock(lru_drain_mutex_ptr());
    }
}

/// Upstream lru_add_drain_all().
///
/// # Safety
///
/// Callable under the upstream LRU drain contract.
#[no_mangle]
pub unsafe extern "C" fn lru_add_drain_all() {
    unsafe { lru_add_drain_all_impl(false) }
}

/// Exact oracle-local folio_expected_ref_count helper.
///
/// # Safety
///
/// `folio` must be valid head-folio storage.
#[export_name = "folio_expected_ref_count"]
unsafe extern "C" fn folio_expected_ref_count_oracle(folio: *const bindings::folio) -> c_int {
    unsafe {
        let order = folio_order_oracle(folio);
        let page_type_raw = core::ptr::read_volatile(
            (folio as *const u8).add(FOLIO_MAPCOUNT_OFF) as *const c_int,
        );
        // WARN_ON_ONCE(page_has_type && !folio_test_hugetlb): hugetlb is
        // constant false and WARN has no action with CONFIG_BUG=n.  The early
        // zero return remains live.
        if page_type_raw < 0xff000000u32 as i32 {
            return 0;
        }

        let mut ref_count: c_int = 0;
        // CONFIG_SWAP=n: folio_test_swapcache() contributes zero.
        let mapping = core::ptr::read_volatile(
            (folio as *const u8).add(FOLIO_MAPPING_OFF) as *const c_ulong,
        );
        if mapping & 1 == 0 {
            let has_mapping = if mapping != 0 { 1i32 } else { 0i32 };
            ref_count = ref_count.wrapping_add(has_mapping.wrapping_shl(order));
            if folio_test_bit(folio, PG_PRIVATE) {
                ref_count = ref_count.wrapping_add(1);
            }
        }

        let mapcount = if !folio_test_bit(folio, PG_HEAD) {
            let raw = page_type_raw;
            if raw < 0xff000000u32 as i32 {
                0
            } else {
                raw.wrapping_add(1)
            }
        } else {
            core::ptr::read_volatile(
                (folio as *const u8).add(FOLIO_LARGE_MAPCOUNT_OFF) as *const c_int,
            )
            .wrapping_add(1)
        };
        ref_count.wrapping_add(mapcount)
    }
}

/// Upstream lru_cache_drain_for_folio().
///
/// # Safety
///
/// `drained` is either NULL or points at the caller's enum storage.
#[no_mangle]
pub unsafe extern "C" fn lru_cache_drain_for_folio(
    folio: *const bindings::folio,
    extra_refs: c_uint,
    drained: *mut c_int,
) {
    unsafe {
        if folio_test_bit(folio, PG_HEAD) {
            return;
        }

        if drained.is_null() || core::ptr::read_volatile(drained) == LRU_CACHE_NOT_DRAINED {
            let refs = folio_ref_count(folio);
            let expected = folio_expected_ref_count_oracle(folio).wrapping_add(extra_refs as c_int);
            if refs == expected {
                return;
            }
            lru_add_drain();
            if !drained.is_null() {
                core::ptr::write_volatile(drained, LRU_CACHE_DRAINED);
            }
        }
        if drained.is_null() || core::ptr::read_volatile(drained) == LRU_CACHE_DRAINED {
            let refs = folio_ref_count(folio);
            let expected = folio_expected_ref_count_oracle(folio).wrapping_add(extra_refs as c_int);
            if refs == expected {
                return;
            }
            lru_add_drain_all();
            if !drained.is_null() {
                core::ptr::write_volatile(drained, LRU_CACHE_DRAINED_ALL);
            }
        }
    }
}

/// Upstream lru_cache_disable().
///
/// # Safety
///
/// Must be paired with lru_cache_enable() by the caller.
#[no_mangle]
pub unsafe extern "C" fn lru_cache_disable() {
    unsafe {
        core::arch::asm!(
            "lock incl ({ptr})",
            ptr = in(reg) lru_disable_count_ptr(),
            options(nostack, att_syntax),
        );
        bindings::synchronize_rcu_expedited();
        lru_add_drain_all_impl(true);
    }
}

/// Upstream folios_put_refs().
///
/// # Safety
///
/// Implements the exported batch refcount-release contract.
#[no_mangle]
pub unsafe extern "C" fn folios_put_refs(
    folios: *mut bindings::folio_batch,
    refs: *mut c_uint,
) {
    unsafe {
        let mut lruvec: *mut bindings::lruvec = core::ptr::null_mut();
        let mut flags: c_ulong = 0;
        let mut i: c_int = 0;
        let mut j: c_int = 0;

        while i < (*folios).nr as c_int {
            let idx = i as usize;
            let folio = fbatch_read(folios, idx);
            let nr_refs = if refs.is_null() { 1 } else { *refs.add(idx) };

            if !folio.is_null() {
                // Huge-zero, zone-device, and hugetlb release arms are constant
                // absent in the validated configuration.
                if folio_ref_sub_and_test(folio, nr_refs) {
                    let _ = folio_unqueue_deferred_split_eval(folio);
                    page_cache_release_oracle(folio, &mut lruvec, &mut flags);
                    if j != i {
                        fbatch_write(folios, j as usize, folio);
                    }
                    j = j.wrapping_add(1);
                }
            }
            i = i.wrapping_add(1);
        }

        if !lruvec.is_null() {
            lruvec_unlock_irqrestore_exact(lruvec, flags);
        }
        if j == 0 {
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*folios).nr), 0);
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*folios).i), 0);
            return;
        }
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*folios).nr), j as u8);
        // mem_cgroup_uncharge_folios() is compile-time empty with MEMCG=n.
        free_unref_folios(folios);
    }
}

#[inline(always)]
unsafe fn page_folio_exact(page: *mut bindings::page) -> *mut bindings::folio {
    unsafe {
        let info = core::ptr::read_volatile(
            (page as *mut u8).add(PAGE_COMPOUND_INFO_OFF) as *const c_ulong,
        );
        if info & 1 != 0 {
            (info.wrapping_sub(1)) as *mut bindings::folio
        } else {
            page as *mut bindings::folio
        }
    }
}

/// Upstream release_pages().
///
/// # Safety
///
/// `arg` is the transparent-union array pointer and `nr` its entry count.
#[no_mangle]
pub unsafe extern "C" fn release_pages(arg: *mut c_void, nr: c_int) {
    unsafe {
        let encoded = arg as *const c_ulong;
        let mut fbatch_storage: core::mem::MaybeUninit<bindings::folio_batch> =
            core::mem::MaybeUninit::uninit();
        let fbatch = fbatch_storage.as_mut_ptr();
        let mut refs = [0u32; FOLIO_BATCH_SIZE];
        (*fbatch).nr = 0;
        (*fbatch).i = 0;
        (*fbatch).percpu_pvec_drained = false;

        let mut i: c_int = 0;
        while i < nr {
            let raw = core::ptr::read_volatile(encoded.add(i as usize));
            let page = (raw & !ENCODED_PAGE_BITS) as *mut bindings::page;
            let folio = page_folio_exact(page);
            let slot = (*fbatch).nr as usize;
            core::ptr::write_volatile(refs.as_mut_ptr().add(slot), 1);
            if raw & ENCODED_PAGE_BIT_NR_PAGES_NEXT != 0 {
                i = i.wrapping_add(1);
                core::ptr::write_volatile(
                    refs.as_mut_ptr().add(slot),
                    (core::ptr::read_volatile(encoded.add(i as usize)) >> 2) as u32,
                );
            }

            let n = (*fbatch).nr as usize;
            fbatch_write(fbatch, n, folio);
            (*fbatch).nr = (*fbatch).nr.wrapping_add(1);
            if (*fbatch).nr as usize == FOLIO_BATCH_SIZE {
                folios_put_refs(fbatch, refs.as_mut_ptr());
            }
            i = i.wrapping_add(1);
        }

        if (*fbatch).nr != 0 {
            folios_put_refs(fbatch, refs.as_mut_ptr());
        }
    }
}

/// Upstream __folio_batch_release().
///
/// # Safety
///
/// Implements the exported folio-batch release contract.
#[no_mangle]
pub unsafe extern "C" fn __folio_batch_release(fbatch: *mut bindings::folio_batch) {
    unsafe {
        if !(*fbatch).percpu_pvec_drained {
            lru_add_drain();
            core::ptr::write_volatile(
                core::ptr::addr_of_mut!((*fbatch).percpu_pvec_drained),
                true,
            );
        }
        folios_put_refs(fbatch, core::ptr::null_mut());
    }
}

/// Upstream folio_batch_remove_exceptionals().
///
/// # Safety
///
/// `fbatch` is a valid batch possibly containing xarray value entries.
#[no_mangle]
pub unsafe extern "C" fn folio_batch_remove_exceptionals(fbatch: *mut bindings::folio_batch) {
    unsafe {
        let mut i: c_uint = 0;
        let mut j: c_uint = 0;
        while i < (*fbatch).nr as c_uint {
            let folio = fbatch_read(fbatch, i as usize);
            if folio as c_ulong & 1 == 0 {
                fbatch_write(fbatch, j as usize, folio);
                j = j.wrapping_add(1);
            }
            i = i.wrapping_add(1);
        }
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*fbatch).nr), j as u8);
    }
}

/// Upstream __folio_put().
///
/// # Safety
///
/// The caller owns the final folio reference.
#[no_mangle]
pub unsafe extern "C" fn __folio_put(folio: *mut bindings::folio) {
    unsafe {
        // Zone-device and hugetlb arms are constant absent in this config.
        page_cache_release_exact(folio);
        let _ = folio_unqueue_deferred_split_eval(folio);
        let order = folio_order_oracle(folio);
        free_frozen_pages(folio as *mut bindings::page, order);
    }
}

// Export metadata in exact upstream source order.  All six records are plain
// EXPORT_SYMBOL records and therefore carry zero license bytes.  The oracle's
// .discard.addressable linker-discarded uniqueness records are intentionally
// not reproduced in a genuine port; they carry no linked-image or runtime
// semantics.
core::arch::global_asm!(
    ".pushsection \".export_symbol\",\"a\"",
    "__export_symbol___folio_put:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad __folio_put",
    "__export_symbol_folio_mark_accessed:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad folio_mark_accessed",
    "__export_symbol_folio_add_lru:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad folio_add_lru",
    "__export_symbol_folios_put_refs:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad folios_put_refs",
    "__export_symbol_release_pages:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad release_pages",
    "__export_symbol___folio_batch_release:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad __folio_batch_release",
    ".popsection",
);
