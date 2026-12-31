// SPDX-License-Identifier: GPL-2.0-only
//! Genuine source-level Rust port of Linux 7.3.7 `lib/rhashtable.c` in the
//! active x86-64 validation configuration.
//!
//! The resizable RCU hashtable is a concurrency primitive, so this port keeps
//! upstream's exact state machines and publication order rather than recasting
//! them into idiomatic ownership abstractions:
//!
//! - bucket words are qwords whose low bit is the per-bucket bitlock; an empty
//!   bucket stores zero, while chain-terminal `nulls` values are the bucket
//!   address with bit zero set and are never themselves stored in the bucket;
//! - insertion publishes the object's next pointer before the bucket/head
//!   update, moves duplicate rhlist objects with the same upstream two-link
//!   surgery, and preserves the lock bit when the bucket head is replaced
//!   while locked;
//! - resize attaches `future_tbl` with a LOCKed qword cmpxchg, migrates the
//!   tail entry of each old chain into the last table first, publishes the new
//!   table with RCU release composition, detaches walkers under `ht->lock`,
//!   and frees the old table through `call_rcu`;
//! - readers/walkers use single-copy volatile pointer reads, the x86 compiler
//!   barrier form of `smp_rmb()`, and the exact retry-on-wrong-nulls chain
//!   termination semantics;
//! - the walker state machine preserves upstream's slot/skip/list rewinding,
//!   resize `-EAGAIN` restart behavior, peek rollback, walker-list relinking,
//!   and `rcu_head_after_call_rcu()` discrimination.
//!
//! Active configuration facts: SMP tree RCU, preemption/counting enabled,
//! `NR_CPUS=2`, `CONFIG_PROVE_LOCKING`/lockdep absent, `CONFIG_DEBUG_LIST=y`,
//! `CONFIG_BUG` absent (warning-only edges have no diagnostic extern), memory
//! allocation profiling absent (`alloc_hooks_tag` and the alloc-tag field are
//! compiled out), `CONFIG_SLAB_BUCKETS` absent, MEMCG/DMA extra kmalloc types
//! absent, and 4 KiB pages.  In that configuration RCU read locking is the
//! upstream preempt-disable/enable composition, bit zero bucket locking is the
//! exact LOCK `btsq`/LOCK byte-clear machine form, `smp_rmb()` is a compiler
//! barrier on x86, `cond_resched()` is empty, and mutex/spinlock/workqueue/
//! RCU/allocation primitives remain the exact 23-symbol extern surface of the
//! C oracle.  No `rust_helper_*` edge, kernel C fallback, panic path,
//! byte-payload transcription, or object-level substitution is present.
//!
//! `bucket_table` has a flexible bucket member in C and is opaque in bindgen.
//! The fixed 56-byte header is mirrored below, while the flexible array begins
//! at byte 64 because of the upstream cacheline-aligned member annotation.
//! This is layout representation only; all table logic is translated Rust.
//! Compiler-generated `.discard.addressable` metadata in the C oracle is dead
//! link-discarded data and is intentionally not reproduced.

use kernel::bindings;
use kernel::ffi::{c_int, c_uint, c_ulong, c_void};
use kernel::prelude::*;

type Gfp = bindings::gfp_t;

const ENOMEM_C: c_int = 12;
const ENOENT_C: c_int = 2;
const EAGAIN_C: c_int = 11;
const EEXIST_C: c_int = 17;
const EBUSY_C: c_int = 16;
const E2BIG_C: c_int = 7;
const EINVAL_C: c_int = 22;
const EOPNOTSUPP_C: c_int = 95;

const HASH_DEFAULT_SIZE_C: usize = 64;
const HASH_MIN_SIZE_C: u16 = 4;
const RHT_ELASTICITY_C: c_int = 16;
const PAGE_SHIFT_C: u32 = 12;
const PAGE_SIZE_C: usize = 1 << PAGE_SHIFT_C;
const PTR_SHIFT_C: u32 = 3;
const NESTED_SHIFT_C: u32 = PAGE_SHIFT_C - PTR_SHIFT_C;
const NESTED_LEN_C: usize = 1 << NESTED_SHIFT_C;
const BUCKET_ARRAY_OFFSET_C: usize = 64;
const NUMA_NO_NODE_C: c_int = -1;
const SINGLE_DEPTH_NESTING_C: c_uint = 1;
const GFP_DIRECT_RECLAIM_C: Gfp = 1 << 10;
const GFP_RECLAIMABLE_C: Gfp = 1 << 4;
const GFP_NOFAIL_C: Gfp = 1 << 15;
const KMALLOC_BUCKET_LEN_C: usize = bindings::KMALLOC_SHIFT_HIGH as usize + 1;
const KMALLOC_INDEX_96_C: usize = 1;
const KMALLOC_INDEX_4096_C: usize = 12;
const MAX_ERRNO_C: usize = 4095;
const LIST_POISON1_C: usize = 0xdead000000000100;
const LIST_POISON2_C: usize = 0xdead000000000122;
const WORK_CPU_UNBOUND_C: c_int = bindings::NR_CPUS as c_int;
const WORK_OFFQ_POOL_SHIFT_C: u32 = 21;
const WORK_OFFQ_POOL_NONE_C: usize = (1usize << 31) - 1;
const WORK_STRUCT_NO_POOL_C: usize = WORK_OFFQ_POOL_NONE_C << WORK_OFFQ_POOL_SHIFT_C;

/// Fixed portion of upstream `struct bucket_table`.  The flexible bucket
/// array is deliberately not represented here; it starts at byte 64.  With
/// lockdep compiled out this fixed prefix is also upstream `sizeof(*tbl)`.
#[repr(C)]
pub struct BucketTable {
    size: c_uint,
    nest: c_uint,
    hash_rnd: u32,
    _pad0: u32,
    walkers: bindings::list_head,
    rcu: bindings::callback_head,
    future_tbl: *mut BucketTable,
    /// Zero-sized lockdep map is compiled out; these eight bytes are the
    /// padding to the cacheline-aligned flexible bucket member at byte 64.
    _pad_to_buckets: [u8; 8],
}

const _: () = assert!(core::mem::size_of::<BucketTable>() == 64);
const _: () = assert!(core::mem::align_of::<BucketTable>() == 8);
const _: () = assert!(core::mem::offset_of!(BucketTable, size) == 0);
const _: () = assert!(core::mem::offset_of!(BucketTable, nest) == 4);
const _: () = assert!(core::mem::offset_of!(BucketTable, hash_rnd) == 8);
const _: () = assert!(core::mem::offset_of!(BucketTable, walkers) == 16);
const _: () = assert!(core::mem::offset_of!(BucketTable, rcu) == 32);
const _: () = assert!(core::mem::offset_of!(BucketTable, future_tbl) == 48);

const _: () = assert!(core::mem::size_of::<bindings::rhashtable>() == 0xa0);
const _: () = assert!(core::mem::align_of::<bindings::rhashtable>() == 8);
const _: () = assert!(core::mem::offset_of!(bindings::rhashtable, tbl) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::rhashtable, key_len) == 8);
const _: () = assert!(core::mem::offset_of!(bindings::rhashtable, max_elems) == 12);
const _: () = assert!(core::mem::offset_of!(bindings::rhashtable, p) == 16);
const _: () = assert!(core::mem::offset_of!(bindings::rhashtable, rhlist) == 56);
const _: () = assert!(core::mem::offset_of!(bindings::rhashtable, run_work) == 0x40);
const _: () = assert!(core::mem::offset_of!(bindings::rhashtable, run_irq_work) == 0x60);
const _: () = assert!(core::mem::offset_of!(bindings::rhashtable, mutex) == 0x80);
const _: () = assert!(core::mem::offset_of!(bindings::rhashtable, lock) == 0x98);
const _: () = assert!(core::mem::offset_of!(bindings::rhashtable, nelems) == 0x9c);

const _: () = assert!(core::mem::size_of::<bindings::rhashtable_params>() == 40);
const _: () = assert!(core::mem::align_of::<bindings::rhashtable_params>() == 8);
const _: () = assert!(core::mem::offset_of!(bindings::rhashtable_params, nelem_hint) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::rhashtable_params, key_len) == 2);
const _: () = assert!(core::mem::offset_of!(bindings::rhashtable_params, key_offset) == 4);
const _: () = assert!(core::mem::offset_of!(bindings::rhashtable_params, head_offset) == 6);
const _: () = assert!(core::mem::offset_of!(bindings::rhashtable_params, max_size) == 8);
const _: () = assert!(core::mem::offset_of!(bindings::rhashtable_params, min_size) == 12);
const _: () = assert!(core::mem::offset_of!(bindings::rhashtable_params, insecure_elasticity) == 14);
const _: () = assert!(core::mem::offset_of!(bindings::rhashtable_params, automatic_shrinking) == 15);
const _: () = assert!(core::mem::offset_of!(bindings::rhashtable_params, hashfn) == 16);
const _: () = assert!(core::mem::offset_of!(bindings::rhashtable_params, obj_hashfn) == 24);
const _: () = assert!(core::mem::offset_of!(bindings::rhashtable_params, obj_cmpfn) == 32);

const _: () = assert!(core::mem::size_of::<bindings::rhash_head>() == 8);
const _: () = assert!(core::mem::offset_of!(bindings::rhash_head, next) == 0);
const _: () = assert!(core::mem::size_of::<bindings::rhlist_head>() == 16);
const _: () = assert!(core::mem::offset_of!(bindings::rhlist_head, rhead) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::rhlist_head, next) == 8);
const _: () = assert!(core::mem::size_of::<bindings::rhashtable_iter>() == 64);
const _: () = assert!(core::mem::offset_of!(bindings::rhashtable_iter, ht) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::rhashtable_iter, p) == 8);
const _: () = assert!(core::mem::offset_of!(bindings::rhashtable_iter, list) == 16);
const _: () = assert!(core::mem::offset_of!(bindings::rhashtable_iter, walker) == 24);
const _: () = assert!(core::mem::offset_of!(bindings::rhashtable_iter, slot) == 48);
const _: () = assert!(core::mem::offset_of!(bindings::rhashtable_iter, skip) == 52);
const _: () = assert!(core::mem::offset_of!(bindings::rhashtable_iter, end_of_table) == 56);
const _: () = assert!(core::mem::size_of::<bindings::rhashtable_walker>() == 24);
const _: () = assert!(core::mem::offset_of!(bindings::rhashtable_walker, list) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::rhashtable_walker, tbl) == 16);
const _: () = assert!(core::mem::size_of::<bindings::callback_head>() == 16);
const _: () = assert!(core::mem::size_of::<bindings::list_head>() == 16);
const _: () = assert!(core::mem::size_of::<bindings::work_struct>() == 32);
const _: () = assert!(core::mem::size_of::<bindings::irq_work>() == 32);
const _: () = assert!(core::mem::size_of::<bindings::mutex>() == 24);
const _: () = assert!(core::mem::size_of::<bindings::spinlock_t>() == 4);
const _: () = assert!(bindings::NR_CPUS == 2);
const _: () = assert!(bindings::PAGE_SIZE == PAGE_SIZE_C);
const _: () = assert!(KMALLOC_BUCKET_LEN_C == 14);

// Upstream GPL export records in exact source order.  All fifteen records are
// emitted by one assembly item because independent `global_asm!` items do not
// reliably preserve item order in LLVM integrated-assembler output.  This is
// link metadata only; all referenced logic is Rust below.
#[cfg(target_pointer_width = "64")]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_rhashtable_insert_slow:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad rhashtable_insert_slow",
    "__export_symbol_rhashtable_next_key:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad rhashtable_next_key",
    "__export_symbol_rhashtable_walk_enter:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad rhashtable_walk_enter",
    "__export_symbol_rhashtable_walk_exit:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad rhashtable_walk_exit",
    "__export_symbol_rhashtable_walk_start_check:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad rhashtable_walk_start_check",
    "__export_symbol_rhashtable_walk_next:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad rhashtable_walk_next",
    "__export_symbol_rhashtable_walk_peek:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad rhashtable_walk_peek",
    "__export_symbol_rhashtable_walk_stop:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad rhashtable_walk_stop",
    "__export_symbol___rhashtable_init_noprof:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad __rhashtable_init_noprof",
    "__export_symbol___rhltable_init_noprof:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad __rhltable_init_noprof",
    "__export_symbol_rhashtable_free_and_destroy:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad rhashtable_free_and_destroy",
    "__export_symbol_rhashtable_destroy:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad rhashtable_destroy",
    "__export_symbol___rht_bucket_nested:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad __rht_bucket_nested",
    "__export_symbol_rht_bucket_nested:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad rht_bucket_nested",
    "__export_symbol_rht_bucket_nested_insert:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad rht_bucket_nested_insert",
    ".previous",
);

#[cfg(not(target_pointer_width = "64"))]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_rhashtable_insert_slow:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long rhashtable_insert_slow",
    "__export_symbol_rhashtable_next_key:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long rhashtable_next_key",
    "__export_symbol_rhashtable_walk_enter:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long rhashtable_walk_enter",
    "__export_symbol_rhashtable_walk_exit:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long rhashtable_walk_exit",
    "__export_symbol_rhashtable_walk_start_check:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long rhashtable_walk_start_check",
    "__export_symbol_rhashtable_walk_next:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long rhashtable_walk_next",
    "__export_symbol_rhashtable_walk_peek:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long rhashtable_walk_peek",
    "__export_symbol_rhashtable_walk_stop:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long rhashtable_walk_stop",
    "__export_symbol___rhashtable_init_noprof:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long __rhashtable_init_noprof",
    "__export_symbol___rhltable_init_noprof:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long __rhltable_init_noprof",
    "__export_symbol_rhashtable_free_and_destroy:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long rhashtable_free_and_destroy",
    "__export_symbol_rhashtable_destroy:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long rhashtable_destroy",
    "__export_symbol___rht_bucket_nested:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long __rht_bucket_nested",
    "__export_symbol_rht_bucket_nested:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long rht_bucket_nested",
    "__export_symbol_rht_bucket_nested_insert:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long rht_bucket_nested_insert",
    ".previous",
);

// `rht_bucket_nested()` fallback storage: upstream's zeroed static qword,
// with the compiler's oracle-local object name and binding.  INIT_RHT_NULLS
// writes NULL, so the zero initial value is the upstream steady state.
core::arch::global_asm!(
    ".section .bss,\"aw\",@nobits",
    ".balign 8",
    ".type rhnull.0,@object",
    "rhnull.0:",
    ".zero 8",
    ".size rhnull.0,8",
    ".previous",
);

unsafe extern "C" {
    #[link_name = "rhnull.0"]
    static RHNULL_STORAGE: usize;

    #[link_name = "__list_add_valid_or_report"]
    fn list_add_valid_or_report(
        new: *mut bindings::list_head,
        prev: *mut bindings::list_head,
        next: *mut bindings::list_head,
    ) -> bool;
    #[link_name = "__list_del_entry_valid_or_report"]
    fn list_del_entry_valid_or_report(entry: *mut bindings::list_head) -> bool;
}

/// Compiler barrier — empty assembly with the kernel `barrier()` memory
/// clobber contract.  On x86 this is also the entire machine form of
/// `smp_rmb()`/`smp_wmb()` at the points used by this translation unit.
#[inline(always)]
fn compiler_barrier() {
    // SAFETY: empty compiler barrier; no machine state is altered.  `nomem`
    // is deliberately absent so LLVM cannot move memory accesses across it.
    unsafe { core::arch::asm!("", options(att_syntax, nostack)) };
}

/// x86 native `local_irq_save()` — pushf/pop flags then cli, inlined.
#[inline(always)]
fn local_irq_save_exact() -> c_ulong {
    let flags: c_ulong;
    // SAFETY: exact x86 native irq-save composition used by the oracle.
    unsafe {
        core::arch::asm!(
            "pushf",
            "pop {}",
            "cli",
            out(reg) flags,
            options(att_syntax, nostack),
        );
    }
    flags
}

/// x86 native `local_irq_restore()` — test IF (bit 9) and execute `sti` only
/// when interrupts were enabled in the saved flags.
#[inline(always)]
fn local_irq_restore_exact(flags: c_ulong) {
    // SAFETY: exact x86 native irq-restore composition used by the oracle.
    unsafe {
        core::arch::asm!(
            "btq $9, {flags}",
            "jae 1f",
            "sti",
            "1:",
            flags = in(reg) flags,
            options(att_syntax, nostack),
        );
    }
}

/// `preempt_disable()` composition: one non-LOCKed current-CPU qword inc.
#[inline(always)]
fn preempt_disable_exact() {
    // SAFETY: per-CPU RMW on the current CPU; upstream's exact machine form.
    unsafe {
        core::arch::asm!(
            "incq %gs:__preempt_count(%rip)",
            options(att_syntax, nostack),
        );
    }
}

/// `preempt_enable()` composition: current-CPU decrement and exact thunk edge.
#[inline(always)]
fn preempt_enable_exact() {
    // SAFETY: paired with the disable above.  The decrement/test/thunk shape
    // is the oracle's preempt-enable machine composition.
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

/// Active tree-RCU read lock in this configuration: preempt disable.
#[inline(always)]
fn rcu_read_lock_exact() {
    preempt_disable_exact();
}

/// Active tree-RCU read unlock in this configuration: preempt enable.
#[inline(always)]
fn rcu_read_unlock_exact() {
    preempt_enable_exact();
}

/// x86 LOCKed qword cmpxchg returning the preceding memory value.  The LOCKed
/// instruction is upstream's full barrier and the required publication form
/// for `rhashtable_rehash_attach()`.
///
/// # Safety
///
/// `ptr` must be valid aligned qword storage accessed under the upstream
/// atomic protocol.
#[inline(always)]
unsafe fn cmpxchg_u64(ptr: *mut usize, old: usize, new: usize) -> usize {
    let observed: usize;
    // SAFETY: valid aligned atomic qword storage is the caller contract.
    unsafe {
        core::arch::asm!(
            "lock cmpxchgq {new}, ({ptr})",
            inout("rax") old => observed,
            new = in(reg) new,
            ptr = in(reg) ptr,
            options(att_syntax, nostack),
        );
    }
    observed
}

/// x86 `test_and_set_bit_lock(0, addr)`: one LOCKed `btsq` and the prior bit
/// in CF.  Only bit zero is used by rhashtable bucket locks.
///
/// # Safety
///
/// `addr` must be valid aligned qword storage obeying the bitlock protocol.
#[inline(always)]
unsafe fn test_and_set_bit0_lock(addr: *mut usize) -> bool {
    let old: u8;
    // SAFETY: valid bitlock storage is the caller contract; exact machine form.
    unsafe {
        core::arch::asm!(
            "lock btsq $0, ({ptr})",
            "setc {old}",
            ptr = in(reg) addr,
            old = out(reg_byte) old,
            options(att_syntax, nostack),
        );
    }
    old != 0
}

/// x86 `clear_bit_unlock(0, addr)` for bit zero: LOCKed byte clear.
///
/// # Safety
///
/// `addr` must be valid bitlock storage owned by the caller.
#[inline(always)]
unsafe fn clear_bit0_unlock(addr: *mut usize) {
    // SAFETY: valid owned bitlock storage is the caller contract.
    unsafe {
        core::arch::asm!(
            "lock andb $0xfe, ({ptr})",
            ptr = in(reg) addr,
            options(att_syntax, nostack),
        );
    }
}

/// Non-atomic bit-zero test used inside the bitlock contention loop.
///
/// # Safety
///
/// `addr` must be valid qword storage.
#[inline(always)]
unsafe fn test_bit0(addr: *const usize) -> bool {
    // SAFETY: valid storage is the caller contract; single-copy volatile read.
    unsafe { core::ptr::read_volatile(addr) & 1 != 0 }
}

/// x86 `cpu_relax()`.
#[inline(always)]
fn cpu_relax_exact() {
    // SAFETY: pause is a pure scheduling hint in this context.
    unsafe { core::arch::asm!("pause", options(att_syntax, nostack, nomem)) };
}

/// Upstream `bit_spin_lock(0, addr)` including its preempt-count state
/// machine.  Interrupts are saved by the caller-visible `rht_lock` wrapper.
///
/// # Safety
///
/// `addr` must be valid bitlock storage.
#[inline(always)]
unsafe fn bit_spin_lock0(addr: *mut usize) {
    preempt_disable_exact();
    // SAFETY: the loop is the upstream test/set, preempt-drop, pause, reacquire
    // composition verbatim.
    unsafe {
        while test_and_set_bit0_lock(addr) {
            preempt_enable_exact();
            loop {
                cpu_relax_exact();
                if !test_bit0(addr.cast_const()) {
                    break;
                }
            }
            preempt_disable_exact();
        }
    }
}

/// Upstream `bit_spin_unlock(0, addr)` including preempt enable.
///
/// # Safety
///
/// The caller must own the bitlock.
#[inline(always)]
unsafe fn bit_spin_unlock0(addr: *mut usize) {
    // SAFETY: ownership is the caller contract.
    unsafe { clear_bit0_unlock(addr) };
    preempt_enable_exact();
}

/// Exact oracle-local bucket-lock acquisition helper.  Lockdep is compiled
/// out in the active configuration, so nested and nonnested acquisition have
/// the same machine composition.
///
/// # Safety
///
/// `bkt` must be a valid bucket-word cell.
#[inline(never)]
#[export_name = "rht_lock.isra.0"]
unsafe extern "C" fn rht_lock_impl(bkt: *mut usize) -> c_ulong {
    let flags = local_irq_save_exact();
    // SAFETY: valid bucket cell is the caller contract.
    unsafe { bit_spin_lock0(bkt) };
    flags
}

/// Exact oracle-local bucket unlock helper.
///
/// # Safety
///
/// The caller must own the bucket bitlock and supply the saved flags.
#[inline(never)]
#[export_name = "rht_unlock.isra.0"]
unsafe extern "C" fn rht_unlock_impl(bkt: *mut usize, flags: c_ulong) {
    // SAFETY: ownership/flags are upstream's lock contract.
    unsafe { bit_spin_unlock0(bkt) };
    local_irq_restore_exact(flags);
}

/// Single-copy volatile qword read (`READ_ONCE` composition).
///
/// # Safety
///
/// `ptr` must be valid qword storage for the duration of the read.
#[inline(always)]
unsafe fn read_qword(ptr: *const usize) -> usize {
    // SAFETY: valid storage is the caller contract.
    unsafe { core::ptr::read_volatile(ptr) }
}

/// Single-copy volatile qword write (`WRITE_ONCE` composition).
///
/// # Safety
///
/// `ptr` must be valid qword storage with upstream synchronization.
#[inline(always)]
unsafe fn write_qword(ptr: *mut usize, value: usize) {
    // SAFETY: valid synchronized storage is the caller contract.
    unsafe { core::ptr::write_volatile(ptr, value) };
}

/// x86 `rcu_assign_pointer()` over one pointer-sized cell: compiler ordering,
/// then a volatile single-copy store.  TSO supplies store-release ordering.
///
/// # Safety
///
/// `ptr` must be valid publication storage synchronized as upstream requires.
#[inline(always)]
unsafe fn rcu_assign_qword(ptr: *mut usize, value: usize) {
    compiler_barrier();
    // SAFETY: valid publication storage is the caller contract.
    unsafe { core::ptr::write_volatile(ptr, value) };
}

/// Atomic dword read of `ht->nelems`.
///
/// # Safety
///
/// `ht` must be valid initialized rhashtable storage.
#[inline(always)]
unsafe fn nelems_read(ht: *const bindings::rhashtable) -> c_int {
    // SAFETY: valid table storage is the caller contract; scalar volatile read.
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*ht).nelems.counter)) }
}

/// Atomic dword write of `ht->nelems` during initialization.
///
/// # Safety
///
/// `ht` must be valid rhashtable storage owned by the initializer.
#[inline(always)]
unsafe fn nelems_write(ht: *mut bindings::rhashtable, value: c_int) {
    // SAFETY: owned valid table storage is the caller contract.
    unsafe { core::ptr::write_volatile(core::ptr::addr_of_mut!((*ht).nelems.counter), value) };
}

/// x86 atomic increment of `ht->nelems` (LOCKed dword RMW).
///
/// # Safety
///
/// `ht` must be valid initialized rhashtable storage.
#[inline(always)]
unsafe fn nelems_inc(ht: *mut bindings::rhashtable) {
    // SAFETY: valid counter storage is the caller contract; exact atomic RMW.
    unsafe {
        core::arch::asm!(
            "lock incl ({ptr})",
            ptr = in(reg) core::ptr::addr_of_mut!((*ht).nelems.counter),
            options(att_syntax, nostack),
        );
    }
}

/// `ERR_PTR` bit representation for a negative errno value.
#[inline(always)]
fn err_bits(negative_errno: c_int) -> usize {
    negative_errno as isize as usize
}

/// `PTR_ERR` bit interpretation as a signed machine word.
#[inline(always)]
fn ptr_err_bits(ptr: usize) -> isize {
    ptr as isize
}

/// `IS_ERR_VALUE` exact unsigned comparison against `-4095`.
#[inline(always)]
fn is_err_bits(ptr: usize) -> bool {
    ptr >= (-(MAX_ERRNO_C as isize)) as usize
}

/// `IS_ERR_OR_NULL` exact composition.
#[inline(always)]
fn is_err_or_null_bits(ptr: usize) -> bool {
    ptr == 0 || is_err_bits(ptr)
}

#[inline(always)]
fn err_ptr<T>(negative_errno: c_int) -> *mut T {
    err_bits(negative_errno) as *mut T
}

/// Upstream `rht_is_a_nulls()`.
#[inline(always)]
fn rht_is_a_nulls(ptr: *const bindings::rhash_head) -> bool {
    ptr as usize & 1 != 0
}

/// The terminal nulls value for a bucket cell.  Because bucket cells are
/// qword aligned, shifting down/up one bit preserves every significant bit
/// and sets bit zero exactly like `RHT_NULLS_MARKER()`.
#[inline(always)]
fn rht_nulls_marker(bkt: *const usize) -> usize {
    bkt as usize | 1
}

/// Decode a bucket word: clear the lock bit, or synthesize the nulls marker
/// when the bucket stores zero for an empty chain.
///
/// # Safety
///
/// `bkt` must be a valid bucket-word cell.
#[inline(always)]
unsafe fn rht_ptr_decode(bkt: *const usize) -> *mut bindings::rhash_head {
    // SAFETY: valid bucket cell is the caller contract.
    let value = unsafe { read_qword(bkt) } & !1usize;
    if value != 0 {
        value as *mut bindings::rhash_head
    } else {
        rht_nulls_marker(bkt) as *mut bindings::rhash_head
    }
}

/// Exact oracle-local RCU bucket decode helper.
///
/// # Safety
///
/// `bkt` must be a valid bucket-word cell under the RCU lifetime contract.
#[inline(never)]
#[export_name = "rht_ptr_rcu"]
unsafe extern "C" fn rht_ptr_rcu_impl(bkt: *const usize) -> *mut bindings::rhash_head {
    // SAFETY: same contract as the caller-visible upstream inline.
    unsafe { rht_ptr_decode(bkt) }
}

/// Locked/protected bucket decode.  The active no-lockdep composition is the
/// same volatile machine read as the RCU form; use sites document protection.
///
/// # Safety
///
/// `bkt` must be valid and protected as upstream requires.
#[inline(always)]
unsafe fn rht_ptr_locked(bkt: *const usize) -> *mut bindings::rhash_head {
    // SAFETY: valid protected bucket cell is the caller contract.
    unsafe { rht_ptr_decode(bkt) }
}

/// Exclusive destroy-time bucket decode.
///
/// # Safety
///
/// `bkt` must be valid and exclusively owned.
#[inline(always)]
unsafe fn rht_ptr_exclusive(bkt: *const usize) -> *mut bindings::rhash_head {
    // SAFETY: valid exclusive bucket cell is the caller contract.
    unsafe { rht_ptr_decode(bkt) }
}

/// Read one `rhash_head.next` chain pointer with the active RCU single-copy
/// composition.
///
/// # Safety
///
/// `pos` must be a valid non-nulls chain node for the upstream read duration.
#[inline(always)]
unsafe fn rhash_next_read(pos: *const bindings::rhash_head) -> *mut bindings::rhash_head {
    // SAFETY: valid node is the caller contract; volatile pointer read.
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*pos).next)) }
}

/// Write one `rhash_head.next` chain pointer (`RCU_INIT_POINTER`).
///
/// # Safety
///
/// `pos` must be valid mutable node storage synchronized as upstream requires.
#[inline(always)]
unsafe fn rhash_next_init(pos: *mut bindings::rhash_head, next: *mut bindings::rhash_head) {
    // SAFETY: valid synchronized node is the caller contract.
    unsafe { core::ptr::write_volatile(core::ptr::addr_of_mut!((*pos).next), next) };
}

/// Write one rhlist duplicate-list next pointer (`RCU_INIT_POINTER`).
///
/// # Safety
///
/// `list` must be valid mutable rhlist storage synchronized as upstream requires.
#[inline(always)]
unsafe fn rhlist_next_init(
    list: *mut bindings::rhlist_head,
    next: *mut bindings::rhlist_head,
) {
    // SAFETY: valid synchronized node is the caller contract.
    unsafe { core::ptr::write_volatile(core::ptr::addr_of_mut!((*list).next), next) };
}

/// Read one rhlist duplicate-list next pointer.
///
/// # Safety
///
/// `list` must be valid rhlist storage for the upstream read duration.
#[inline(always)]
unsafe fn rhlist_next_read(list: *const bindings::rhlist_head) -> *mut bindings::rhlist_head {
    // SAFETY: valid node is the caller contract; volatile pointer read.
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*list).next)) }
}

/// Store a chain pointer through a previous-next link with RCU publication.
///
/// # Safety
///
/// `link` must be valid chain-link storage and the caller must own the chain
/// mutation context required by upstream.
#[inline(always)]
unsafe fn rcu_assign_chain(link: *mut *mut bindings::rhash_head, value: *mut bindings::rhash_head) {
    compiler_barrier();
    // SAFETY: valid publication storage is the caller contract.
    unsafe { core::ptr::write_volatile(link, value) };
}

/// Store a bucket word while preserving the low lock bit (`rht_assign_locked`).
///
/// # Safety
///
/// `bkt` must be valid and bitlocked by the caller.
#[inline(always)]
unsafe fn rht_assign_locked(bkt: *mut usize, obj: *mut bindings::rhash_head) {
    let mut value = obj as usize;
    if value & 1 != 0 {
        value = 0;
    }
    // SAFETY: valid locked bucket storage is the caller contract.
    unsafe { rcu_assign_qword(bkt, value | 1) };
}

/// Publish a bucket head and release the bitlock/preempt/IRQ state exactly as
/// upstream `rht_assign_unlock()`.  The publication store is the unlock.
///
/// # Safety
///
/// `bkt` must be valid and bitlocked; `flags` must come from acquisition.
#[inline(always)]
unsafe fn rht_assign_unlock(
    bkt: *mut usize,
    obj: *mut bindings::rhash_head,
    flags: c_ulong,
) {
    let mut value = obj as usize;
    if value & 1 != 0 {
        value = 0;
    }
    // SAFETY: valid locked bucket storage and flags are the caller contract.
    unsafe { rcu_assign_qword(bkt, value) };
    preempt_enable_exact();
    local_irq_restore_exact(flags);
}

/// Initialize a list head to point at itself.
///
/// # Safety
///
/// `head` must be valid writable list-head storage.
#[inline(always)]
unsafe fn init_list_head_exact(head: *mut bindings::list_head) {
    // SAFETY: valid storage is the caller contract.
    unsafe {
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*head).next), head);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*head).prev), head);
    }
}

/// Upstream `list_add()` in the active CONFIG_DEBUG_LIST composition.
///
/// # Safety
///
/// `new` and `head` must satisfy the upstream linked-list mutation contract.
#[inline(always)]
unsafe fn list_add_exact(new: *mut bindings::list_head, head: *mut bindings::list_head) {
    // SAFETY: valid list storage is the caller contract.  Validation's early
    // false return suppresses only the link writes, exactly like upstream.
    unsafe {
        let next = core::ptr::read_volatile(core::ptr::addr_of!((*head).next));
        if list_add_valid_or_report(new, head, next) {
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*next).prev), new);
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*new).next), next);
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*new).prev), head);
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*head).next), new);
        }
    }
}

/// Upstream `list_del()` in the active CONFIG_DEBUG_LIST composition.  The
/// poison writes are outside the validation conditional, exactly as upstream.
///
/// # Safety
///
/// `entry` must satisfy the upstream linked-list deletion contract.
#[inline(always)]
unsafe fn list_del_exact(entry: *mut bindings::list_head) {
    // SAFETY: valid list storage is the caller contract.
    unsafe {
        if list_del_entry_valid_or_report(entry) {
            let next = core::ptr::read_volatile(core::ptr::addr_of!((*entry).next));
            let prev = core::ptr::read_volatile(core::ptr::addr_of!((*entry).prev));
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*next).prev), prev);
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*prev).next), next);
        }
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*entry).next),
            LIST_POISON1_C as *mut bindings::list_head,
        );
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*entry).prev),
            LIST_POISON2_C as *mut bindings::list_head,
        );
    }
}

/// Spin lock helper exact in the active configuration: direct `_raw_spin_lock`.
///
/// # Safety
///
/// `lock` must be valid initialized spinlock storage.
#[inline(always)]
unsafe fn spin_lock_exact(lock: *mut bindings::spinlock_t) {
    // SAFETY: valid lock is the caller contract.
    unsafe { bindings::_raw_spin_lock(lock.cast::<bindings::raw_spinlock_t>()) };
}

/// Spin unlock helper exact in the active configuration.
///
/// # Safety
///
/// `lock` must be owned by the caller.
#[inline(always)]
unsafe fn spin_unlock_exact(lock: *mut bindings::spinlock_t) {
    // SAFETY: ownership is the caller contract.
    unsafe { bindings::_raw_spin_unlock(lock.cast::<bindings::raw_spinlock_t>()) };
}

// ---------------------------------------------------------------------------
// Jenkins hash — exact unsigned wrapping arithmetic and byte order.
// ---------------------------------------------------------------------------

#[inline(always)]
fn jhash_mix(mut a: u32, mut b: u32, mut c: u32) -> (u32, u32, u32) {
    a = a.wrapping_sub(c); a ^= c.rotate_left(4); c = c.wrapping_add(b);
    b = b.wrapping_sub(a); b ^= a.rotate_left(6); a = a.wrapping_add(c);
    c = c.wrapping_sub(b); c ^= b.rotate_left(8); b = b.wrapping_add(a);
    a = a.wrapping_sub(c); a ^= c.rotate_left(16); c = c.wrapping_add(b);
    b = b.wrapping_sub(a); b ^= a.rotate_left(19); a = a.wrapping_add(c);
    c = c.wrapping_sub(b); c ^= b.rotate_left(4); b = b.wrapping_add(a);
    (a, b, c)
}

#[inline(always)]
fn jhash_final(mut a: u32, mut b: u32, mut c: u32) -> u32 {
    c ^= b; c = c.wrapping_sub(b.rotate_left(14));
    a ^= c; a = a.wrapping_sub(c.rotate_left(11));
    b ^= a; b = b.wrapping_sub(a.rotate_left(25));
    c ^= b; c = c.wrapping_sub(b.rotate_left(16));
    a ^= c; a = a.wrapping_sub(c.rotate_left(4));
    b ^= a; b = b.wrapping_sub(a.rotate_left(14));
    c ^= b; c = c.wrapping_sub(b.rotate_left(24));
    c
}

/// Upstream `jhash()` for arbitrary bytes.  This exact-name helper is local in
/// the integrated object; it is out-of-line because the address is stored in
/// `ht->p.hashfn` when byte-oriented hashing is selected.
///
/// # Safety
///
/// `key` must be readable for `length` bytes under the upstream caller contract.
#[inline(never)]
#[export_name = "jhash"]
unsafe extern "C" fn jhash_impl(key: *const c_void, length: u32, initval: u32) -> u32 {
    let mut len = length;
    let mut k = key.cast::<u8>();
    let mut a = 0xdeadbeefu32.wrapping_add(length).wrapping_add(initval);
    let mut b = a;
    let mut c = a;

    // SAFETY: the caller upholds the readable-byte contract; unaligned u32
    // loads are the exact x86 unaligned-access composition of upstream.
    unsafe {
        while len > 12 {
            a = a.wrapping_add(core::ptr::read_unaligned(k.cast::<u32>()));
            b = b.wrapping_add(core::ptr::read_unaligned(k.add(4).cast::<u32>()));
            c = c.wrapping_add(core::ptr::read_unaligned(k.add(8).cast::<u32>()));
            (a, b, c) = jhash_mix(a, b, c);
            len = len.wrapping_sub(12);
            k = k.add(12);
        }

        if len >= 12 { c = c.wrapping_add((*k.add(11) as u32) << 24); }
        if len >= 11 { c = c.wrapping_add((*k.add(10) as u32) << 16); }
        if len >= 10 { c = c.wrapping_add((*k.add(9) as u32) << 8); }
        if len >= 9 { c = c.wrapping_add(*k.add(8) as u32); }
        if len >= 8 { b = b.wrapping_add((*k.add(7) as u32) << 24); }
        if len >= 7 { b = b.wrapping_add((*k.add(6) as u32) << 16); }
        if len >= 6 { b = b.wrapping_add((*k.add(5) as u32) << 8); }
        if len >= 5 { b = b.wrapping_add(*k.add(4) as u32); }
        if len >= 4 { a = a.wrapping_add((*k.add(3) as u32) << 24); }
        if len >= 3 { a = a.wrapping_add((*k.add(2) as u32) << 16); }
        if len >= 2 { a = a.wrapping_add((*k.add(1) as u32) << 8); }
        if len >= 1 {
            a = a.wrapping_add(*k as u32);
            c = jhash_final(a, b, c);
        }
    }
    c
}

/// Upstream `jhash2()` for native-endian u32 words.
///
/// # Safety
///
/// `key` must be readable for `length` u32 words under the upstream contract.
#[inline(never)]
#[export_name = "jhash2"]
unsafe extern "C" fn jhash2_impl(key: *const u32, length: u32, initval: u32) -> u32 {
    let mut len = length;
    let mut k = key;
    let mut a = 0xdeadbeefu32
        .wrapping_add(length.wrapping_shl(2))
        .wrapping_add(initval);
    let mut b = a;
    let mut c = a;

    // SAFETY: the caller upholds the readable-word contract.
    unsafe {
        while len > 3 {
            a = a.wrapping_add(core::ptr::read_unaligned(k));
            b = b.wrapping_add(core::ptr::read_unaligned(k.add(1)));
            c = c.wrapping_add(core::ptr::read_unaligned(k.add(2)));
            (a, b, c) = jhash_mix(a, b, c);
            len = len.wrapping_sub(3);
            k = k.add(3);
        }

        if len >= 3 { c = c.wrapping_add(core::ptr::read_unaligned(k.add(2))); }
        if len >= 2 { b = b.wrapping_add(core::ptr::read_unaligned(k.add(1))); }
        if len >= 1 {
            a = a.wrapping_add(core::ptr::read_unaligned(k));
            c = jhash_final(a, b, c);
        }
    }
    c
}

/// Small named wrapper stored in `ht->p.hashfn` when the upstream fixed-key
/// optimization selects word-oriented hashing.  It remains a distinct function
/// pointer exactly like upstream.
///
/// # Safety
///
/// Same readable-input contract as `jhash2()`.
#[inline(never)]
#[export_name = "rhashtable_jhash2"]
unsafe extern "C" fn rhashtable_jhash2_impl(key: *const c_void, length: u32, seed: u32) -> u32 {
    // SAFETY: forwarded upstream contract.
    unsafe { jhash2_impl(key.cast::<u32>(), length, seed) }
}

/// Exact oracle-local `fls_long()` composition semantics: zero yields zero;
/// otherwise one plus the index of the most-significant set bit.
#[inline(never)]
#[export_name = "fls_long"]
unsafe extern "C" fn fls_long_impl(x: c_ulong) -> c_int {
    if x == 0 {
        0
    } else {
        (c_ulong::BITS - x.leading_zeros()) as c_int
    }
}

/// Upstream `roundup_pow_of_two()` in the validated positive input domain.
#[inline(always)]
fn roundup_pow_of_two_exact(n: usize) -> usize {
    let fls = if n.wrapping_sub(1) == 0 {
        0
    } else {
        // SAFETY: pure local scalar computation.
        unsafe { fls_long_impl(n.wrapping_sub(1) as c_ulong) }
    };
    1usize.wrapping_shl(fls as u32)
}

/// Upstream `rounddown_pow_of_two()` for nonzero input.
#[inline(always)]
fn rounddown_pow_of_two_exact(n: usize) -> usize {
    // SAFETY: callers preserve the upstream nonzero domain.
    let fls = unsafe { fls_long_impl(n as c_ulong) };
    1usize.wrapping_shl((fls - 1) as u32)
}

/// Upstream `ilog2()` for nonzero input.
#[inline(always)]
fn ilog2_exact(n: usize) -> u32 {
    // SAFETY: callers preserve the upstream nonzero domain.
    let fls = unsafe { fls_long_impl(n as c_ulong) };
    (fls - 1) as u32
}

// ---------------------------------------------------------------------------
// Bucket-table allocation, nested-table encoding, and destruction.
// ---------------------------------------------------------------------------

/// Address of the flexible bucket array.
///
/// # Safety
///
/// `tbl` must be valid bucket-table storage allocated by upstream layout.
#[inline(always)]
unsafe fn buckets_base(tbl: *mut BucketTable) -> *mut usize {
    // SAFETY: valid allocated table and exact fixed 64-byte array offset.
    unsafe { (tbl as *mut u8).add(BUCKET_ARRAY_OFFSET_C).cast::<usize>() }
}

/// Direct mutable bucket-cell address in a nonnested table.
///
/// # Safety
///
/// `tbl` must be valid and `hash` must satisfy upstream indexing invariants.
#[inline(always)]
unsafe fn direct_bucket(tbl: *mut BucketTable, hash: c_uint) -> *mut usize {
    // SAFETY: caller upholds upstream table-size/index invariant.
    unsafe { buckets_base(tbl).add(hash as usize) }
}

/// Constant-size active kmalloc composition used for the two upstream nested
/// allocation sizes.  Type selection preserves the active normal/reclaim
/// dimension; with no DMA/MEMCG/object-ext type expansion these are the only
/// dimensions relevant to the gfp values used by this translation unit.
///
/// # Safety
///
/// The returned allocation follows the kernel allocator contract.
#[inline(always)]
unsafe fn kmalloc_const_size(size: usize, flags: Gfp) -> *mut c_void {
    let index = match size {
        72 => KMALLOC_INDEX_96_C,
        PAGE_SIZE_C => KMALLOC_INDEX_4096_C,
        // Internal call domain is exactly 72 and 4096 bytes; all other
        // values select the large-power-of-two slot rather than panicking.
        _ => KMALLOC_INDEX_4096_C,
    };
    let type_index = ((flags & GFP_RECLAIMABLE_C) != 0) as usize;
    // SAFETY: kmalloc_caches is initialized kernel storage; the flattened
    // index is the exact active [type][bucket] layout.
    let cache = unsafe {
        let base = core::ptr::addr_of!(bindings::kmalloc_caches)
            .cast::<*mut bindings::kmem_cache>();
        core::ptr::read_volatile(base.add(type_index * KMALLOC_BUCKET_LEN_C + index))
    };
    // SAFETY: allocator extern contract.
    unsafe { bindings::__kmalloc_cache_noprof(cache, flags, size) }
}

/// Upstream nested page allocator.  `prev` is the qword union slot that either
/// names an already-published nested page or is atomically claimed by this
/// allocation.  The LOCKed cmpxchg is required because concurrent inserters
/// may race here.
///
/// # Safety
///
/// `prev` must be valid nested-table slot storage under the upstream protocol.
#[inline(never)]
#[export_name = "nested_table_alloc.isra.0"]
unsafe extern "C" fn nested_table_alloc_impl(prev: *mut usize, leaf: bool) -> *mut usize {
    // SAFETY: valid slot storage is the caller contract.
    unsafe {
        let existing = read_qword(prev);
        if existing != 0 {
            return existing as *mut usize;
        }

        let ntbl = kmalloc_const_size(PAGE_SIZE_C, bindings::GFP_ATOMIC | bindings::__GFP_ZERO)
            .cast::<usize>();
        if !ntbl.is_null() && leaf {
            for i in 0..NESTED_LEN_C {
                write_qword(ntbl.add(i), 0);
            }
        }

        if cmpxchg_u64(prev, 0, ntbl as usize) == 0 {
            return ntbl;
        }
        bindings::kfree(ntbl.cast::<c_void>());
        read_qword(prev) as *mut usize
    }
}

/// Read the top-level nested-table pointer stored in bucket slot zero.
///
/// # Safety
///
/// `tbl` must be valid nested bucket-table storage.
#[inline(always)]
unsafe fn nested_table_top(tbl: *const BucketTable) -> *mut usize {
    // SAFETY: valid table storage is the caller contract; no RCU protection is
    // needed because this is established when nest is established upstream.
    unsafe { read_qword(buckets_base(tbl as *mut _).cast_const()) as *mut usize }
}

/// Allocate the compact header used when a large atomic table allocation
/// cannot be vmalloc'd and nested pages are required.
///
/// # Safety
///
/// Allocation follows the upstream allocator contract; failure returns null.
#[inline(always)]
unsafe fn nested_bucket_table_alloc(nbuckets: usize, gfp: Gfp) -> *mut BucketTable {
    if nbuckets < (1usize << (NESTED_SHIFT_C + 1)) {
        return core::ptr::null_mut();
    }

    // SAFETY: allocator contract.  The object is the fixed header plus the
    // first bucket qword (64 + 8 = 72 bytes), exactly as upstream.
    unsafe {
        let tbl = kmalloc_const_size(72, gfp | bindings::__GFP_ZERO).cast::<BucketTable>();
        if tbl.is_null() {
            return core::ptr::null_mut();
        }
        if nested_table_alloc_impl(buckets_base(tbl), false).is_null() {
            bindings::kfree(tbl.cast::<c_void>());
            return core::ptr::null_mut();
        }
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*tbl).nest),
            ilog2_exact(nbuckets).wrapping_sub(1) % NESTED_SHIFT_C + 1,
        );
        tbl
    }
}

/// `struct_size(tbl, buckets, nbuckets)` exact overflow-to-size-max arithmetic.
#[inline(always)]
fn bucket_alloc_size(nbuckets: usize) -> usize {
    nbuckets
        .checked_mul(core::mem::size_of::<usize>())
        .unwrap_or(usize::MAX)
        .checked_add(BUCKET_ARRAY_OFFSET_C)
        .unwrap_or(usize::MAX)
}

/// Exact oracle-local bucket-table allocator clone.  Memory allocation
/// profiling is compiled out, so the `ht` argument upstream uses only for an
/// alloc tag is eliminated just as in the oracle clone.
///
/// # Safety
///
/// Allocates and initializes upstream-layout storage; failure returns null.
#[inline(never)]
#[export_name = "bucket_table_alloc.isra.0"]
unsafe extern "C" fn bucket_table_alloc_impl(nbuckets: usize, gfp: Gfp) -> *mut BucketTable {
    // SAFETY: allocator and table-layout contracts are established here.
    unsafe {
        let mut init_buckets = nbuckets;
        let table_size = nbuckets;
        let bytes = bucket_alloc_size(nbuckets);
        let mut tbl = bindings::__kvmalloc_node_noprof(
            bytes,
            1,
            gfp | bindings::__GFP_ZERO,
            NUMA_NO_NODE_C,
        )
        .cast::<BucketTable>();

        if tbl.is_null() && (gfp & GFP_DIRECT_RECLAIM_C) == 0 {
            tbl = nested_bucket_table_alloc(nbuckets, gfp);
            init_buckets = 0;
        }
        if tbl.is_null() {
            return core::ptr::null_mut();
        }

        core::ptr::write_volatile(core::ptr::addr_of_mut!((*tbl).size), table_size as c_uint);
        // rcu_head_init(): callback function word becomes all ones.  The
        // callback_head layout is two qwords and func is the second.
        write_qword((tbl as *mut u8).add(32 + 8).cast::<usize>(), usize::MAX);
        init_list_head_exact(core::ptr::addr_of_mut!((*tbl).walkers));
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*tbl).hash_rnd),
            bindings::get_random_u32(),
        );
        for i in 0..init_buckets {
            write_qword(buckets_base(tbl).add(i), 0);
        }
        tbl
    }
}

/// Recursive nested-page teardown worker.  Input is one union slot; its qword
/// names the child page (or null).  Exact upstream recursion and size shifting.
///
/// # Safety
///
/// `entry` must belong to the nested allocation being exclusively destroyed.
#[inline(never)]
#[export_name = "nested_table_free.isra.0"]
unsafe extern "C" fn nested_table_free_impl(entry: *mut usize, size: c_uint) {
    // SAFETY: exclusive teardown ownership is the caller contract.
    unsafe {
        let child = read_qword(entry) as *mut usize;
        if child.is_null() {
            return;
        }
        let mut subsize = size;
        if subsize as usize > NESTED_LEN_C {
            subsize = size.wrapping_shr(NESTED_SHIFT_C);
            for i in 0..NESTED_LEN_C {
                nested_table_free_impl(child.add(i), subsize);
            }
        }
        bindings::kfree(child.cast::<c_void>());
    }
}

/// Exact oracle-local nested table teardown.
///
/// # Safety
///
/// `tbl` must be a nested bucket table exclusively owned by the caller.
#[inline(never)]
#[export_name = "nested_bucket_table_free"]
unsafe extern "C" fn nested_bucket_table_free_impl(tbl: *mut BucketTable) {
    // SAFETY: exclusive teardown ownership is the caller contract.
    unsafe {
        let nest = core::ptr::read_volatile(core::ptr::addr_of!((*tbl).nest));
        let size = core::ptr::read_volatile(core::ptr::addr_of!((*tbl).size)).wrapping_shr(nest);
        let len = 1usize.wrapping_shl(nest);
        let top = nested_table_top(tbl);
        for i in 0..len {
            nested_table_free_impl(top.add(i), size);
        }
        bindings::kfree(top.cast::<c_void>());
    }
}

/// Exact oracle-local bucket-table teardown.
///
/// # Safety
///
/// `tbl` must be valid bucket-table storage exclusively owned by the caller.
#[inline(never)]
#[export_name = "bucket_table_free"]
unsafe extern "C" fn bucket_table_free_impl(tbl: *mut BucketTable) {
    // SAFETY: exclusive teardown ownership is the caller contract.
    unsafe {
        if core::ptr::read_volatile(core::ptr::addr_of!((*tbl).nest)) != 0 {
            nested_bucket_table_free_impl(tbl);
        }
        bindings::kvfree(tbl.cast::<c_void>());
    }
}

/// Atomic-context variant used by insert-triggered rehash cleanup.
///
/// # Safety
///
/// Same exclusive ownership contract as `bucket_table_free_impl()`.
#[inline(always)]
unsafe fn bucket_table_free_atomic_impl(tbl: *mut BucketTable) {
    // SAFETY: exclusive teardown ownership is the caller contract.
    unsafe {
        if core::ptr::read_volatile(core::ptr::addr_of!((*tbl).nest)) != 0 {
            nested_bucket_table_free_impl(tbl);
        }
        bindings::kvfree_atomic(tbl.cast::<c_void>());
    }
}

/// RCU callback for table teardown.  `struct rcu_head` is at byte 32 of the
/// fixed bucket-table header.
///
/// # Safety
///
/// RCU invokes this with the exact callback-head pointer after the grace period.
#[inline(never)]
#[export_name = "bucket_table_free_rcu"]
unsafe extern "C" fn bucket_table_free_rcu_impl(head: *mut bindings::callback_head) {
    // SAFETY: RCU callback contract supplies the embedded head pointer.
    unsafe {
        let tbl = (head as *mut u8).sub(core::mem::offset_of!(BucketTable, rcu))
            .cast::<BucketTable>();
        bucket_table_free_impl(tbl);
    }
}

// ---------------------------------------------------------------------------
// Hash/key composition and bucket addressing.
// ---------------------------------------------------------------------------

/// Object base from embedded rhash head.
///
/// # Safety
///
/// `ht`/`he` must satisfy the upstream embedded-head layout contract.
#[inline(always)]
unsafe fn rht_obj(ht: *const bindings::rhashtable, he: *const bindings::rhash_head) -> *mut c_void {
    // SAFETY: valid object/head layout is the upstream API contract.
    unsafe {
        let off = core::ptr::read_volatile(core::ptr::addr_of!((*ht).p.head_offset)) as usize;
        (he as *mut u8).sub(off).cast::<c_void>()
    }
}

/// Object base from embedded rhlist head's rhead member (offset zero upstream).
///
/// # Safety
///
/// Same embedded-head layout contract as `rht_obj()`.
#[inline(always)]
unsafe fn rht_obj_from_rhlist(
    ht: *const bindings::rhashtable,
    list: *const bindings::rhlist_head,
) -> *mut c_void {
    // SAFETY: valid object/list layout is the upstream API contract.
    unsafe { rht_obj(ht, list.cast::<bindings::rhash_head>()) }
}

/// Mask a full hash to a bucket index.
///
/// # Safety
///
/// `tbl` must be valid bucket-table storage.
#[inline(always)]
unsafe fn bucket_index(tbl: *const BucketTable, hash: u32) -> c_uint {
    // SAFETY: valid table storage is the caller contract.
    unsafe { hash & core::ptr::read_volatile(core::ptr::addr_of!((*tbl).size)).wrapping_sub(1) }
}

/// Default object/key comparison: memcmp at the configured key offset.
///
/// # Safety
///
/// Upstream callback contract: object/key storage is readable for key_len bytes.
#[inline(always)]
unsafe fn rhashtable_compare_exact(
    arg: *mut bindings::rhashtable_compare_arg,
    obj: *const c_void,
) -> c_int {
    // SAFETY: valid arg/object/key storage is the upstream contract.
    unsafe {
        let ht = core::ptr::read_volatile(core::ptr::addr_of!((*arg).ht));
        let key_offset = core::ptr::read_volatile(core::ptr::addr_of!((*ht).p.key_offset)) as usize;
        let key_len = core::ptr::read_volatile(core::ptr::addr_of!((*ht).p.key_len)) as usize;
        bindings::memcmp((obj as *const u8).add(key_offset).cast::<c_void>(), (*arg).key, key_len)
    }
}

/// Invoke obj_cmpfn when configured, otherwise the exact memcmp comparison.
///
/// # Safety
///
/// Upstream key/object comparison contract.
#[inline(always)]
unsafe fn object_compare(
    ht: *mut bindings::rhashtable,
    key: *const c_void,
    obj: *const c_void,
) -> c_int {
    let mut arg = bindings::rhashtable_compare_arg { ht, key };
    // SAFETY: valid initialized params/function pointer are upstream invariants.
    unsafe {
        let cmpfn = core::ptr::read(core::ptr::addr_of!((*ht).p.obj_cmpfn));
        if let Some(cmp) = cmpfn {
            cmp(core::ptr::addr_of_mut!(arg), obj)
        } else {
            rhashtable_compare_exact(core::ptr::addr_of_mut!(arg), obj)
        }
    }
}

/// Hash an arbitrary key through the table's initialized hash function.  This
/// is the non-constant-params composition used throughout `lib/rhashtable.c`.
///
/// # Safety
///
/// `key` must satisfy the configured hash function contract.
#[inline(always)]
unsafe fn key_get_hash(
    ht: *mut bindings::rhashtable,
    key: *const c_void,
    hash_rnd: u32,
) -> u32 {
    // SAFETY: ht->p.hashfn is initialized by successful table initialization.
    unsafe {
        let hashfn = core::ptr::read(core::ptr::addr_of!((*ht).p.hashfn));
        hashfn.unwrap_unchecked()(key, (*ht).key_len, hash_rnd)
    }
}

/// Hash a key and mask it to the table index.
///
/// # Safety
///
/// Upstream key/hash contract.
#[inline(always)]
unsafe fn key_hashfn(
    ht: *mut bindings::rhashtable,
    tbl: *mut BucketTable,
    key: *const c_void,
) -> c_uint {
    // SAFETY: valid table/key are the caller contract.
    unsafe {
        let rnd = core::ptr::read_volatile(core::ptr::addr_of!((*tbl).hash_rnd));
        bucket_index(tbl, key_get_hash(ht, key, rnd))
    }
}

/// Hash an embedded object head exactly as `rht_head_hashfn()`.
///
/// # Safety
///
/// `obj` must be embedded under the table's configured layout.
#[inline(always)]
unsafe fn head_hashfn(
    ht: *mut bindings::rhashtable,
    tbl: *mut BucketTable,
    he: *const bindings::rhash_head,
) -> c_uint {
    // SAFETY: valid object/table configuration is the upstream contract.
    unsafe {
        let ptr = rht_obj(ht, he);
        let rnd = core::ptr::read_volatile(core::ptr::addr_of!((*tbl).hash_rnd));
        let obj_hashfn = core::ptr::read(core::ptr::addr_of!((*ht).p.obj_hashfn));
        let hash = if let Some(hashfn) = obj_hashfn {
            let key_len = core::ptr::read_volatile(core::ptr::addr_of!((*ht).p.key_len)) as u32;
            hashfn(ptr, key_len, rnd)
        } else {
            let key_offset = core::ptr::read_volatile(core::ptr::addr_of!((*ht).p.key_offset)) as usize;
            key_get_hash(ht, (ptr as *const u8).add(key_offset).cast::<c_void>(), rnd)
        };
        bucket_index(tbl, hash)
    }
}

/// Exact oracle-local 75%-load growth predicate.
///
/// # Safety
///
/// `ht` and `tbl` must be valid initialized storage.
#[inline(never)]
#[export_name = "rht_grow_above_75"]
unsafe extern "C" fn rht_grow_above_75_impl(
    ht: *mut bindings::rhashtable,
    tbl: *mut BucketTable,
) -> bool {
    // SAFETY: valid storage is the caller contract.
    unsafe {
        let size = core::ptr::read_volatile(core::ptr::addr_of!((*tbl).size));
        let max_size = core::ptr::read_volatile(core::ptr::addr_of!((*ht).p.max_size));
        nelems_read(ht) as c_uint > size / 4 * 3 && (max_size == 0 || size < max_size)
    }
}

/// Upstream 30%-load shrink predicate.
///
/// # Safety
///
/// `ht` and `tbl` must be valid initialized storage.
#[inline(always)]
unsafe fn rht_shrink_below_30(ht: *mut bindings::rhashtable, tbl: *mut BucketTable) -> bool {
    // SAFETY: valid storage is the caller contract.
    unsafe {
        let size = core::ptr::read_volatile(core::ptr::addr_of!((*tbl).size));
        let min_size = core::ptr::read_volatile(core::ptr::addr_of!((*ht).p.min_size)) as c_uint;
        (nelems_read(ht) as c_uint) < size.wrapping_mul(3) / 10 && size > min_size
    }
}

/// Upstream 100%-load growth predicate.
///
/// # Safety
///
/// `ht` and `tbl` must be valid initialized storage.
#[inline(always)]
unsafe fn rht_grow_above_100(ht: *mut bindings::rhashtable, tbl: *mut BucketTable) -> bool {
    // SAFETY: valid storage is the caller contract.
    unsafe {
        let size = core::ptr::read_volatile(core::ptr::addr_of!((*tbl).size));
        let max_size = core::ptr::read_volatile(core::ptr::addr_of!((*ht).p.max_size));
        nelems_read(ht) as c_uint > size && (max_size == 0 || size < max_size)
    }
}

/// Upstream maximum-entry predicate.
///
/// # Safety
///
/// `ht` must be valid initialized storage.  `tbl` is part of the upstream
/// interface but is unused by the predicate.
#[inline(always)]
unsafe fn rht_grow_above_max(ht: *mut bindings::rhashtable, _tbl: *mut BucketTable) -> bool {
    // SAFETY: valid storage is the caller contract.
    unsafe { nelems_read(ht) as c_uint >= core::ptr::read_volatile(core::ptr::addr_of!((*ht).max_elems)) }
}

/// Exported exact nested lookup worker.  Null is returned when the required
/// nested leaf page does not yet exist.
///
/// # Safety
///
/// `tbl` must be valid nested bucket-table storage; `hash` follows upstream masking.
#[export_name = "__rht_bucket_nested"]
pub unsafe extern "C" fn __rht_bucket_nested(
    tbl: *mut BucketTable,
    mut hash: c_uint,
) -> *mut usize {
    // SAFETY: valid nested table storage is the upstream caller contract.
    unsafe {
        let nest = core::ptr::read_volatile(core::ptr::addr_of!((*tbl).nest));
        let mut index = hash & (1u32.wrapping_shl(nest).wrapping_sub(1));
        let mut size = core::ptr::read_volatile(core::ptr::addr_of!((*tbl).size)).wrapping_shr(nest);
        let mut ntbl = nested_table_top(tbl);
        if ntbl.is_null() {
            return core::ptr::null_mut();
        }
        ntbl = read_qword(ntbl.add(index as usize)) as *mut usize;
        hash = hash.wrapping_shr(nest);

        while !ntbl.is_null() && size as usize > NESTED_LEN_C {
            index = hash & ((1u32 << NESTED_SHIFT_C) - 1);
            ntbl = read_qword(ntbl.add(index as usize)) as *mut usize;
            size = size.wrapping_shr(NESTED_SHIFT_C);
            hash = hash.wrapping_shr(NESTED_SHIFT_C);
        }

        if ntbl.is_null() {
            core::ptr::null_mut()
        } else {
            ntbl.add(hash as usize)
        }
    }
}

/// Exported nested lookup with the upstream static null-bucket fallback.
///
/// # Safety
///
/// Same contract as `__rht_bucket_nested()`.
#[export_name = "rht_bucket_nested"]
pub unsafe extern "C" fn rht_bucket_nested(tbl: *mut BucketTable, hash: c_uint) -> *mut usize {
    // SAFETY: the static storage is emitted above and lives for the kernel.
    unsafe {
        // INIT_RHT_NULLS_HEAD(rhnull) is `(rhnull) = NULL` in this active
        // composition.  Since the static is born zero, the oracle compiler
        // eliminates the entire conditional initialization; do likewise.
        let rhnull = core::ptr::addr_of!(RHNULL_STORAGE).cast_mut().cast::<usize>();
        let ret = __rht_bucket_nested(tbl, hash);
        if ret.is_null() { rhnull } else { ret }
    }
}

/// Exported nested insertion lookup, allocating missing nested pages exactly
/// like upstream.  Existing-page publication races are resolved by cmpxchg.
///
/// # Safety
///
/// `tbl` must be valid nested bucket-table storage.  `ht` is unused in the
/// active no-alloc-profiling composition but remains the upstream ABI shape.
#[export_name = "rht_bucket_nested_insert"]
pub unsafe extern "C" fn rht_bucket_nested_insert(
    _ht: *mut bindings::rhashtable,
    tbl: *mut BucketTable,
    mut hash: c_uint,
) -> *mut usize {
    // SAFETY: valid nested table storage is the upstream caller contract.
    unsafe {
        let nest = core::ptr::read_volatile(core::ptr::addr_of!((*tbl).nest));
        let mut index = hash & (1u32.wrapping_shl(nest).wrapping_sub(1));
        let mut size = core::ptr::read_volatile(core::ptr::addr_of!((*tbl).size)).wrapping_shr(nest);
        let mut ntbl = nested_table_top(tbl);
        if ntbl.is_null() {
            return core::ptr::null_mut();
        }
        hash = hash.wrapping_shr(nest);
        ntbl = nested_table_alloc_impl(
            ntbl.add(index as usize),
            size as usize <= NESTED_LEN_C,
        );

        while !ntbl.is_null() && size as usize > NESTED_LEN_C {
            index = hash & ((1u32 << NESTED_SHIFT_C) - 1);
            size = size.wrapping_shr(NESTED_SHIFT_C);
            hash = hash.wrapping_shr(NESTED_SHIFT_C);
            ntbl = nested_table_alloc_impl(
                ntbl.add(index as usize),
                size as usize <= NESTED_LEN_C,
            );
        }

        if ntbl.is_null() {
            core::ptr::null_mut()
        } else {
            ntbl.add(hash as usize)
        }
    }
}

/// Exact oracle-local bucket selection helper: nested lookup when required,
/// otherwise the flexible-array cell directly.
///
/// # Safety
///
/// `tbl` must be valid bucket-table storage and `hash` a valid masked index.
#[inline(never)]
#[export_name = "rht_bucket"]
unsafe extern "C" fn rht_bucket_impl(tbl: *mut BucketTable, hash: c_uint) -> *mut usize {
    // SAFETY: valid table/index are the caller contract.
    unsafe {
        if core::ptr::read_volatile(core::ptr::addr_of!((*tbl).nest)) != 0 {
            rht_bucket_nested(tbl, hash)
        } else {
            direct_bucket(tbl, hash)
        }
    }
}

/// Mutable bucket selection which may return null for a missing nested leaf.
///
/// # Safety
///
/// Same upstream table/index contract.
#[inline(always)]
unsafe fn rht_bucket_var(tbl: *mut BucketTable, hash: c_uint) -> *mut usize {
    // SAFETY: valid table/index are the caller contract.
    unsafe {
        if core::ptr::read_volatile(core::ptr::addr_of!((*tbl).nest)) != 0 {
            __rht_bucket_nested(tbl, hash)
        } else {
            direct_bucket(tbl, hash)
        }
    }
}

/// Insert-time bucket selection which allocates missing nested leaf pages.
///
/// # Safety
///
/// Same upstream table/index contract.
#[inline(always)]
unsafe fn rht_bucket_insert_select(
    ht: *mut bindings::rhashtable,
    tbl: *mut BucketTable,
    hash: c_uint,
) -> *mut usize {
    // SAFETY: valid table/index are the caller contract.
    unsafe {
        if core::ptr::read_volatile(core::ptr::addr_of!((*tbl).nest)) != 0 {
            rht_bucket_nested_insert(ht, tbl, hash)
        } else {
            direct_bucket(tbl, hash)
        }
    }
}

/// Read the current table pointer.
///
/// # Safety
///
/// `ht` must be valid initialized rhashtable storage.
#[inline(always)]
unsafe fn ht_table_read(ht: *mut bindings::rhashtable) -> *mut BucketTable {
    // SAFETY: valid table storage is the caller contract; volatile pointer read.
    unsafe {
        core::ptr::read_volatile(core::ptr::addr_of!((*ht).tbl)).cast::<BucketTable>()
    }
}

/// Publish the current table pointer.
///
/// # Safety
///
/// `ht` must be valid and synchronized under the upstream resize mutex.
#[inline(always)]
unsafe fn ht_table_assign(ht: *mut bindings::rhashtable, tbl: *mut BucketTable) {
    compiler_barrier();
    // SAFETY: valid table storage is the caller contract.
    unsafe {
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*ht).tbl),
            tbl.cast::<bindings::bucket_table>(),
        )
    };
}

/// Read a table's future-table pointer.
///
/// # Safety
///
/// `tbl` must be valid bucket-table storage under upstream lifetime rules.
#[inline(always)]
unsafe fn future_table_read(tbl: *const BucketTable) -> *mut BucketTable {
    // SAFETY: valid table storage is the caller contract.
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*tbl).future_tbl)) }
}

/// Follow the future-table chain to the last table.
///
/// # Safety
///
/// `tbl` must be valid and part of the table chain owned by ht's resize protocol.
#[inline(always)]
unsafe fn rhashtable_last_table(
    _ht: *mut bindings::rhashtable,
    tbl: *mut BucketTable,
) -> *mut BucketTable {
    // SAFETY: valid chain is the caller contract.
    unsafe {
        let mut cur = tbl;
        loop {
            let next = future_table_read(cur);
            if next.is_null() {
                return cur;
            }
            cur = next;
        }
    }
}

// ---------------------------------------------------------------------------
// Resize/rehash state machine.
// ---------------------------------------------------------------------------

/// Move the tail entry of one locked old-chain bucket into the final future
/// table.  This preserves upstream's unusual but deliberate tail-first order.
///
/// # Safety
///
/// The caller must own `bkt`'s old-table bitlock and ht's resize serialization.
#[inline(always)]
unsafe fn rhashtable_rehash_one(
    ht: *mut bindings::rhashtable,
    bkt: *mut usize,
    _old_hash: c_uint,
) -> c_int {
    // SAFETY: bucket ownership/resize serialization are upstream contracts.
    unsafe {
        let old_tbl = ht_table_read(ht);
        let new_tbl = rhashtable_last_table(ht, old_tbl);
        let mut err = -EAGAIN_C;
        let mut pprev = core::ptr::null_mut::<*mut bindings::rhash_head>();
        let mut next = core::ptr::null_mut::<bindings::rhash_head>();

        if core::ptr::read_volatile(core::ptr::addr_of!((*new_tbl).nest)) != 0 {
            return err;
        }

        err = -ENOENT_C;
        let mut entry = rht_ptr_locked(bkt);
        while !rht_is_a_nulls(entry) {
            err = 0;
            next = rhash_next_read(entry);
            if rht_is_a_nulls(next) {
                break;
            }
            pprev = core::ptr::addr_of_mut!((*entry).next);
            entry = next;
        }

        if err != 0 {
            return err;
        }

        let new_hash = head_hashfn(ht, new_tbl, entry);
        let new_bkt = direct_bucket(new_tbl, new_hash);
        let flags = rht_lock_impl(new_bkt);
        let head = rht_ptr_locked(new_bkt);

        rhash_next_init(entry, head);
        rht_assign_unlock(new_bkt, entry, flags);

        if !pprev.is_null() {
            rcu_assign_chain(pprev, next);
        } else {
            rht_assign_locked(bkt, next);
        }

        let _ = SINGLE_DEPTH_NESTING_C;
        0
    }
}

/// Rehash one complete old-table chain.
///
/// # Safety
///
/// ht's resize mutex must be held and the table chain must be valid.
#[inline(always)]
unsafe fn rhashtable_rehash_chain(ht: *mut bindings::rhashtable, old_hash: c_uint) -> c_int {
    // SAFETY: upstream resize serialization is the caller contract.
    unsafe {
        let old_tbl = ht_table_read(ht);
        let bkt = rht_bucket_var(old_tbl, old_hash);
        if bkt.is_null() {
            return 0;
        }
        let flags = rht_lock_impl(bkt);
        let mut err;
        loop {
            err = rhashtable_rehash_one(ht, bkt, old_hash);
            if err != 0 {
                break;
            }
        }
        if err == -ENOENT_C {
            err = 0;
        }
        rht_unlock_impl(bkt, flags);
        err
    }
}

/// Attach a new future table with one LOCKed qword cmpxchg.  No separate RCU
/// assignment is used because the cmpxchg provides upstream's strong barrier.
///
/// # Safety
///
/// `old_tbl` must be valid and resize serialization must be held.
#[inline(always)]
unsafe fn rhashtable_rehash_attach(
    old_tbl: *mut BucketTable,
    new_tbl: *mut BucketTable,
) -> c_int {
    // SAFETY: valid table storage/serialization are caller contracts.
    unsafe {
        let slot = core::ptr::addr_of_mut!((*old_tbl).future_tbl).cast::<usize>();
        if cmpxchg_u64(slot, 0, new_tbl as usize) != 0 {
            -EEXIST_C
        } else {
            0
        }
    }
}

/// Migrate all chains, publish the final table, detach walkers, and schedule
/// the old table for RCU teardown.
///
/// # Safety
///
/// ht's resize mutex must be held.
#[inline(always)]
unsafe fn rhashtable_rehash_table(ht: *mut bindings::rhashtable) -> c_int {
    // SAFETY: resize mutex ownership is the upstream contract.
    unsafe {
        let old_tbl = ht_table_read(ht);
        let new_tbl = future_table_read(old_tbl);
        if new_tbl.is_null() {
            return 0;
        }

        let size = core::ptr::read_volatile(core::ptr::addr_of!((*old_tbl).size));
        for old_hash in 0..size {
            let err = rhashtable_rehash_chain(ht, old_hash);
            if err != 0 {
                return err;
            }
            // cond_resched() is empty in the active non-dynamic preemption build.
        }

        ht_table_assign(ht, new_tbl);

        let lock = core::ptr::addr_of_mut!((*ht).lock);
        spin_lock_exact(lock);
        let walkers = core::ptr::addr_of_mut!((*old_tbl).walkers);
        let mut pos = core::ptr::read_volatile(core::ptr::addr_of!((*walkers).next));
        while pos != walkers {
            let walker = pos.cast::<bindings::rhashtable_walker>();
            core::ptr::write_volatile(
                core::ptr::addr_of_mut!((*walker).tbl),
                core::ptr::null_mut(),
            );
            pos = core::ptr::read_volatile(core::ptr::addr_of!((*pos).next));
        }
        bindings::call_rcu(
            core::ptr::addr_of_mut!((*old_tbl).rcu),
            Some(bucket_table_free_rcu_impl),
        );
        spin_unlock_exact(lock);

        if future_table_read(new_tbl).is_null() { 0 } else { -EAGAIN_C }
    }
}

/// Exact oracle-local rehash allocation clone.  In the no-alloc-tag config the
/// ht input is entirely eliminated, exactly like the C compiler clone.
///
/// # Safety
///
/// ht's resize mutex must be held and `old_tbl` must be the current tail table.
#[inline(never)]
#[export_name = "rhashtable_rehash_alloc.isra.0"]
unsafe extern "C" fn rhashtable_rehash_alloc_impl(
    old_tbl: *mut BucketTable,
    size: c_uint,
) -> c_int {
    // SAFETY: resize mutex ownership is the caller contract.
    unsafe {
        let new_tbl = bucket_table_alloc_impl(size as usize, bindings::GFP_KERNEL);
        if new_tbl.is_null() {
            return -ENOMEM_C;
        }
        let err = rhashtable_rehash_attach(old_tbl, new_tbl);
        if err != 0 {
            bucket_table_free_impl(new_tbl);
        }
        err
    }
}

/// Compute the smallest shrink target that will not immediately regrow.
///
/// # Safety
///
/// ht's resize mutex must be held.
#[inline(always)]
unsafe fn rhashtable_shrink(ht: *mut bindings::rhashtable) -> c_int {
    // SAFETY: resize mutex ownership is the caller contract.
    unsafe {
        let old_tbl = ht_table_read(ht);
        let nelems = nelems_read(ht) as c_uint;
        let mut size = 0usize;
        if nelems != 0 {
            size = roundup_pow_of_two_exact((nelems.wrapping_mul(3) / 2) as usize);
        }
        let min_size = core::ptr::read_volatile(core::ptr::addr_of!((*ht).p.min_size)) as usize;
        if size < min_size {
            size = min_size;
        }
        if core::ptr::read_volatile(core::ptr::addr_of!((*old_tbl).size)) as usize <= size {
            return 0;
        }
        if !future_table_read(old_tbl).is_null() {
            return -EEXIST_C;
        }
        rhashtable_rehash_alloc_impl(old_tbl, size as c_uint)
    }
}

/// Schedule work on the system per-cpu workqueue exactly like `schedule_work()`.
///
/// # Safety
///
/// `work` must be valid initialized work storage.
#[inline(always)]
unsafe fn schedule_work_exact(work: *mut bindings::work_struct) {
    // SAFETY: workqueue static and work object are valid kernel storage.
    unsafe {
        let wq = core::ptr::read_volatile(core::ptr::addr_of!(bindings::system_percpu_wq));
        bindings::queue_work_on(WORK_CPU_UNBOUND_C, wq, work);
    }
}

/// Deferred resize worker.  This exact-name helper is oracle-local in the
/// integrated object but is the function pointer stored by INIT_WORK.
///
/// # Safety
///
/// Workqueue invokes this with the embedded `run_work` pointer.
#[inline(never)]
#[export_name = "rht_deferred_worker"]
unsafe extern "C" fn rht_deferred_worker_impl(work: *mut bindings::work_struct) {
    // SAFETY: workqueue contract supplies embedded work storage.
    unsafe {
        let ht = (work as *mut u8)
            .sub(core::mem::offset_of!(bindings::rhashtable, run_work))
            .cast::<bindings::rhashtable>();
        let mutex = core::ptr::addr_of_mut!((*ht).mutex);
        bindings::mutex_lock(mutex);

        let mut tbl = ht_table_read(ht);
        tbl = rhashtable_last_table(ht, tbl);
        let mut err = 0;

        if rht_grow_above_75_impl(ht, tbl) {
            let size = core::ptr::read_volatile(core::ptr::addr_of!((*tbl).size));
            err = rhashtable_rehash_alloc_impl(tbl, size.wrapping_mul(2));
        } else if core::ptr::read_volatile(core::ptr::addr_of!((*ht).p.automatic_shrinking))
            && rht_shrink_below_30(ht, tbl)
        {
            err = rhashtable_shrink(ht);
        } else if core::ptr::read_volatile(core::ptr::addr_of!((*tbl).nest)) != 0 {
            let size = core::ptr::read_volatile(core::ptr::addr_of!((*tbl).size));
            err = rhashtable_rehash_alloc_impl(tbl, size);
        }

        if err == 0 || err == -EEXIST_C {
            let nerr = rhashtable_rehash_table(ht);
            err = if err != 0 { err } else { nerr };
        }

        bindings::mutex_unlock(mutex);

        // Self-requeue through run_work, not run_irq_work: upstream's teardown
        // ordering relies on cancel_work_sync() observing this requeue edge.
        if err != 0 {
            schedule_work_exact(work);
        }
    }
}

/// Hardirq-context bounce for the deferred worker.
///
/// # Safety
///
/// irq-work invokes this with the embedded `run_irq_work` pointer.
#[inline(never)]
#[export_name = "rht_deferred_irq_work"]
unsafe extern "C" fn rht_deferred_irq_work_impl(irq_work: *mut bindings::irq_work) {
    // SAFETY: irq-work contract supplies embedded irq-work storage.
    unsafe {
        let ht = (irq_work as *mut u8)
            .sub(core::mem::offset_of!(bindings::rhashtable, run_irq_work))
            .cast::<bindings::rhashtable>();
        schedule_work_exact(core::ptr::addr_of_mut!((*ht).run_work));
    }
}

/// Allocate/attach an atomic rehash table for the insert slow path.
///
/// # Safety
///
/// The caller is inside the upstream insert/rehash protocol.
#[inline(always)]
unsafe fn rhashtable_insert_rehash(
    ht: *mut bindings::rhashtable,
    tbl: *mut BucketTable,
) -> c_int {
    // SAFETY: valid table chain/insert protocol are upstream contracts.
    unsafe {
        let old_tbl = ht_table_read(ht);
        let mut size = core::ptr::read_volatile(core::ptr::addr_of!((*tbl).size));
        let mut err = -EBUSY_C;

        if rht_grow_above_75_impl(ht, tbl) {
            size = size.wrapping_mul(2);
        } else if old_tbl != tbl {
            // Do not schedule more than one rehash.
            if !future_table_read(tbl).is_null() {
                return 0;
            }
            return err;
        }

        err = -ENOMEM_C;
        let new_tbl = bucket_table_alloc_impl(
            size as usize,
            bindings::GFP_ATOMIC | bindings::__GFP_NOWARN,
        );
        if new_tbl.is_null() {
            if !future_table_read(tbl).is_null() {
                return 0;
            }
            bindings::irq_work_queue(core::ptr::addr_of_mut!((*ht).run_irq_work));
            return err;
        }

        err = rhashtable_rehash_attach(tbl, new_tbl);
        if err != 0 {
            bucket_table_free_atomic_impl(new_tbl);
            if err == -EEXIST_C {
                err = 0;
            }
        } else {
            bindings::irq_work_queue(core::ptr::addr_of_mut!((*ht).run_irq_work));
        }
        err
    }
}

// ---------------------------------------------------------------------------
// Insertion state machine.
// ---------------------------------------------------------------------------

/// Lookup inside one locked table/bucket pair, including exact rhlist duplicate
/// insertion semantics when a matching key already exists.
///
/// # Safety
///
/// The caller must own `bkt`'s bitlock and follow the upstream insert protocol.
#[inline(always)]
unsafe fn rhashtable_lookup_one(
    ht: *mut bindings::rhashtable,
    bkt: *mut usize,
    tbl: *mut BucketTable,
    hash: c_uint,
    key: *const c_void,
    obj: *mut bindings::rhash_head,
) -> *mut c_void {
    // SAFETY: bucket lock ownership is the caller contract.
    unsafe {
        let mut pprev = core::ptr::null_mut::<*mut bindings::rhash_head>();
        let mut elasticity = RHT_ELASTICITY_C;
        let mut head = rht_ptr_locked(bkt);

        while !rht_is_a_nulls(head) {
            elasticity = elasticity.wrapping_sub(1);
            let obj_base = rht_obj(ht, head);
            if key.is_null() || object_compare(ht, key, obj_base) != 0 {
                pprev = core::ptr::addr_of_mut!((*head).next);
                head = rhash_next_read(head);
                continue;
            }

            if !core::ptr::read_volatile(core::ptr::addr_of!((*ht).rhlist)) {
                return obj_base;
            }

            let list = obj.cast::<bindings::rhlist_head>();
            let plist = head.cast::<bindings::rhlist_head>();
            rhlist_next_init(list, plist);
            let following = rhash_next_read(head);
            rhash_next_init(core::ptr::addr_of_mut!((*list).rhead), following);
            if !pprev.is_null() {
                rcu_assign_chain(pprev, obj);
            } else {
                rht_assign_locked(bkt, obj);
            }
            return core::ptr::null_mut();
        }

        if elasticity <= 0
            && !core::ptr::read_volatile(core::ptr::addr_of!((*ht).p.insecure_elasticity))
        {
            return err_ptr(-EAGAIN_C);
        }
        let _ = tbl;
        let _ = hash;
        err_ptr(-ENOENT_C)
    }
}

/// Insert into one locked table/bucket pair, or report the future table/error
/// through upstream's overloaded pointer-return protocol.
///
/// # Safety
///
/// The caller must own `bkt`'s bitlock and follow the upstream insert protocol.
#[inline(always)]
unsafe fn rhashtable_insert_one(
    ht: *mut bindings::rhashtable,
    bkt: *mut usize,
    tbl: *mut BucketTable,
    hash: c_uint,
    obj: *mut bindings::rhash_head,
    data: *mut c_void,
) -> *mut BucketTable {
    // SAFETY: bucket lock ownership is the caller contract.
    unsafe {
        let data_bits = data as usize;
        if !is_err_or_null_bits(data_bits) {
            return err_ptr(-EEXIST_C);
        }
        if ptr_err_bits(data_bits) != -EAGAIN_C as isize
            && ptr_err_bits(data_bits) != -ENOENT_C as isize
        {
            return data.cast::<BucketTable>();
        }

        let new_tbl = future_table_read(tbl);
        if !new_tbl.is_null() {
            return new_tbl;
        }

        if ptr_err_bits(data_bits) != -ENOENT_C as isize {
            return data.cast::<BucketTable>();
        }

        if rht_grow_above_max(ht, tbl) {
            return err_ptr(-E2BIG_C);
        }
        if rht_grow_above_100(ht, tbl)
            && !core::ptr::read_volatile(core::ptr::addr_of!((*ht).p.insecure_elasticity))
        {
            return err_ptr(-EAGAIN_C);
        }

        let head = rht_ptr_locked(bkt);
        rhash_next_init(obj, head);
        if core::ptr::read_volatile(core::ptr::addr_of!((*ht).rhlist)) {
            rhlist_next_init(obj.cast::<bindings::rhlist_head>(), core::ptr::null_mut());
        }
        let _ = hash;
        // The bucket head is written while still locked, preserving bit zero.
        rht_assign_locked(bkt, obj);
        core::ptr::null_mut()
    }
}

/// Try insertion in the current or attached future tables.  The overloaded
/// `data`/`new_tbl` bit protocol is intentionally upstream-exact.
///
/// # Safety
///
/// Caller must hold the active RCU read-side critical section.
#[inline(always)]
unsafe fn rhashtable_try_insert(
    ht: *mut bindings::rhashtable,
    key: *const c_void,
    obj: *mut bindings::rhash_head,
) -> *mut c_void {
    // SAFETY: RCU read-side protection is the caller contract.
    unsafe {
        let mut new_tbl = ht_table_read(ht);
        let mut tbl: *mut BucketTable;
        let mut data: *mut c_void;

        loop {
            tbl = new_tbl;
            let hash = head_hashfn(ht, tbl, obj);
            let bkt = if !future_table_read(tbl).is_null() {
                rht_bucket_var(tbl, hash)
            } else {
                rht_bucket_insert_select(ht, tbl, hash)
            };

            let new_tbl_bits: usize;
            if bkt.is_null() {
                new_tbl = future_table_read(tbl);
                new_tbl_bits = new_tbl as usize;
                data = err_ptr(-EAGAIN_C);
            } else {
                let flags = rht_lock_impl(bkt);
                data = rhashtable_lookup_one(ht, bkt, tbl, hash, key, obj);
                let inserted_tbl = rhashtable_insert_one(ht, bkt, tbl, hash, obj, data);
                new_tbl_bits = inserted_tbl as usize;
                let inserted = !data.is_null() && new_tbl_bits == 0;
                if inserted {
                    nelems_inc(ht);
                }
                if ptr_err_bits(new_tbl_bits) != -EEXIST_C as isize {
                    data = inserted_tbl.cast::<c_void>();
                }

                rht_unlock_impl(bkt, flags);

                if inserted && rht_grow_above_75_impl(ht, tbl) {
                    bindings::irq_work_queue(core::ptr::addr_of_mut!((*ht).run_irq_work));
                }
            }

            if is_err_or_null_bits(new_tbl_bits) {
                break;
            }
            new_tbl = new_tbl_bits as *mut BucketTable;
        }

        if ptr_err_bits(data as usize) == -EAGAIN_C as isize {
            let rehash_err = rhashtable_insert_rehash(ht, tbl);
            data = err_ptr(if rehash_err != 0 { rehash_err } else { -EAGAIN_C });
        }

        data
    }
}

/// Exported slow insertion path used when the inline fast path encounters a
/// resize/future table or elasticity boundary.
///
/// # Safety
///
/// Upstream ABI contract: `ht` is initialized and `obj` is an embedded head.
#[export_name = "rhashtable_insert_slow"]
pub unsafe extern "C" fn rhashtable_insert_slow(
    ht: *mut bindings::rhashtable,
    key: *const c_void,
    obj: *mut bindings::rhash_head,
) -> *mut c_void {
    // SAFETY: upstream table/object contract; each retry enters RCU exactly.
    unsafe {
        loop {
            rcu_read_lock_exact();
            let data = rhashtable_try_insert(ht, key, obj);
            rcu_read_unlock_exact();
            if ptr_err_bits(data as usize) != -EAGAIN_C as isize {
                return data;
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Best-effort next-key walk.
// ---------------------------------------------------------------------------

/// Scan one element forward from `prev_key`'s position in one table.
///
/// # Safety
///
/// Caller must hold RCU and `tbl` must be live under the upstream walk contract.
#[inline(always)]
unsafe fn rhashtable_next_in_table(
    ht: *mut bindings::rhashtable,
    tbl: *mut BucketTable,
    prev_key: *const c_void,
) -> *mut bindings::rhash_head {
    // SAFETY: RCU/table lifetime are caller contracts.
    unsafe {
        let mut b: c_uint = 0;
        let mut found = false;

        if !prev_key.is_null() {
            b = key_hashfn(ht, tbl, prev_key);
            compiler_barrier(); // rht_for_each_rcu() initialization barrier.
            let mut he = rht_ptr_rcu_impl(rht_bucket_impl(tbl, b));
            while !rht_is_a_nulls(he) {
                let obj = rht_obj(ht, he);
                let matches = object_compare(ht, prev_key, obj) == 0;
                if found {
                    if matches {
                        he = rhash_next_read(he);
                        continue;
                    }
                    return he;
                }
                if matches {
                    found = true;
                }
                he = rhash_next_read(he);
            }
            if !found {
                return err_ptr(-ENOENT_C);
            }
            b = b.wrapping_add(1);
        }

        let size = core::ptr::read_volatile(core::ptr::addr_of!((*tbl).size));
        while b < size {
            compiler_barrier(); // each rht_for_each_rcu() scan initialization.
            let he = rht_ptr_rcu_impl(rht_bucket_impl(tbl, b));
            if !rht_is_a_nulls(he) {
                return he;
            }
            b = b.wrapping_add(1);
        }
        core::ptr::null_mut()
    }
}

/// Exported best-effort next-key iterator.  Caller holds RCU; unstable resize
/// and duplicate-key semantics are exactly upstream's documented contract.
///
/// # Safety
///
/// Upstream ABI contract: `ht` is initialized and RCU protection is held.
#[export_name = "rhashtable_next_key"]
pub unsafe extern "C" fn rhashtable_next_key(
    ht: *mut bindings::rhashtable,
    mut prev_key: *const c_void,
) -> *mut c_void {
    // SAFETY: upstream RCU/table contract.
    unsafe {
        if core::ptr::read_volatile(core::ptr::addr_of!((*ht).rhlist)) {
            return err_ptr(-EOPNOTSUPP_C);
        }

        let mut tbl = ht_table_read(ht);
        loop {
            let he = rhashtable_next_in_table(ht, tbl, prev_key);
            let he_bits = he as usize;
            if !is_err_or_null_bits(he_bits) {
                return rht_obj(ht, he);
            }
            if he_bits == 0 {
                prev_key = core::ptr::null();
            }
            compiler_barrier(); // x86 smp_rmb(): see any newly attached future table.
            tbl = future_table_read(tbl);
            if tbl.is_null() {
                return he.cast::<c_void>();
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Walker/iteration machinery.
// ---------------------------------------------------------------------------

/// Exported iterator initialization.
///
/// # Safety
///
/// Upstream ABI contract: `ht` is initialized and `iter` is valid storage.
#[export_name = "rhashtable_walk_enter"]
pub unsafe extern "C" fn rhashtable_walk_enter(
    ht: *mut bindings::rhashtable,
    iter: *mut bindings::rhashtable_iter,
) {
    // SAFETY: valid ht/iter storage is the upstream ABI contract.
    unsafe {
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*iter).ht), ht);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*iter).p), core::ptr::null_mut());
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*iter).slot), 0);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*iter).skip), 0);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*iter).end_of_table), false);

        let lock = core::ptr::addr_of_mut!((*ht).lock);
        spin_lock_exact(lock);
        let tbl = ht_table_read(ht);
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*iter).walker.tbl),
            tbl.cast::<bindings::bucket_table>(),
        );
        list_add_exact(
            core::ptr::addr_of_mut!((*iter).walker.list),
            core::ptr::addr_of_mut!((*tbl).walkers),
        );
        spin_unlock_exact(lock);
    }
}

/// Exported iterator teardown.
///
/// # Safety
///
/// Upstream ABI contract: `iter` was initialized by walk_enter.
#[export_name = "rhashtable_walk_exit"]
pub unsafe extern "C" fn rhashtable_walk_exit(iter: *mut bindings::rhashtable_iter) {
    // SAFETY: initialized iterator is the upstream ABI contract.
    unsafe {
        let ht = core::ptr::read_volatile(core::ptr::addr_of!((*iter).ht));
        let lock = core::ptr::addr_of_mut!((*ht).lock);
        spin_lock_exact(lock);
        if !core::ptr::read_volatile(core::ptr::addr_of!((*iter).walker.tbl)).is_null() {
            list_del_exact(core::ptr::addr_of_mut!((*iter).walker.list));
        }
        spin_unlock_exact(lock);
    }
}

/// Exported walk-start variant that reports resize restarts.  It always takes
/// the RCU read lock, including error returns, exactly like upstream.
///
/// # Safety
///
/// Upstream ABI contract: `iter` was initialized by walk_enter.
#[export_name = "rhashtable_walk_start_check"]
pub unsafe extern "C" fn rhashtable_walk_start_check(
    iter: *mut bindings::rhashtable_iter,
) -> c_int {
    // SAFETY: initialized iterator is the upstream ABI contract.
    unsafe {
        let ht = core::ptr::read_volatile(core::ptr::addr_of!((*iter).ht));
        let rhlist = core::ptr::read_volatile(core::ptr::addr_of!((*ht).rhlist));

        rcu_read_lock_exact();

        let lock = core::ptr::addr_of_mut!((*ht).lock);
        spin_lock_exact(lock);
        if !core::ptr::read_volatile(core::ptr::addr_of!((*iter).walker.tbl)).is_null() {
            list_del_exact(core::ptr::addr_of_mut!((*iter).walker.list));
        }
        spin_unlock_exact(lock);

        if core::ptr::read_volatile(core::ptr::addr_of!((*iter).end_of_table)) {
            return 0;
        }
        if core::ptr::read_volatile(core::ptr::addr_of!((*iter).walker.tbl)).is_null() {
            let tbl = ht_table_read(ht);
            core::ptr::write_volatile(
                core::ptr::addr_of_mut!((*iter).walker.tbl),
                tbl.cast::<bindings::bucket_table>(),
            );
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*iter).slot), 0);
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*iter).skip), 0);
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*iter).p), core::ptr::null_mut());
            return -EAGAIN_C;
        }

        let iter_p = core::ptr::read_volatile(core::ptr::addr_of!((*iter).p));
        if !iter_p.is_null() && !rhlist {
            let tbl = core::ptr::read_volatile(core::ptr::addr_of!((*iter).walker.tbl))
                .cast::<BucketTable>();
            let slot = core::ptr::read_volatile(core::ptr::addr_of!((*iter).slot));
            let mut skip: c_int = 0;
            compiler_barrier(); // rht_for_each_rcu() initialization barrier.
            let mut p = rht_ptr_rcu_impl(rht_bucket_impl(tbl, slot));
            while !rht_is_a_nulls(p) {
                skip = skip.wrapping_add(1);
                if p == iter_p {
                    core::ptr::write_volatile(
                        core::ptr::addr_of_mut!((*iter).skip),
                        skip as c_uint,
                    );
                    return 0;
                }
                p = rhash_next_read(p);
            }
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*iter).p), core::ptr::null_mut());
        } else if !iter_p.is_null() && rhlist {
            let tbl = core::ptr::read_volatile(core::ptr::addr_of!((*iter).walker.tbl))
                .cast::<BucketTable>();
            let slot = core::ptr::read_volatile(core::ptr::addr_of!((*iter).slot));
            let iter_list = core::ptr::read_volatile(core::ptr::addr_of!((*iter).list));
            let mut skip: c_int = 0;
            compiler_barrier(); // rht_for_each_rcu() initialization barrier.
            let mut p = rht_ptr_rcu_impl(rht_bucket_impl(tbl, slot));
            while !rht_is_a_nulls(p) {
                let mut list = p.cast::<bindings::rhlist_head>();
                while !list.is_null() {
                    skip = skip.wrapping_add(1);
                    if list == iter_list {
                        core::ptr::write_volatile(core::ptr::addr_of_mut!((*iter).p), p);
                        core::ptr::write_volatile(
                            core::ptr::addr_of_mut!((*iter).skip),
                            skip as c_uint,
                        );
                        return 0;
                    }
                    list = rhlist_next_read(list);
                }
                p = rhash_next_read(p);
            }
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*iter).p), core::ptr::null_mut());
        }
        0
    }
}

/// Exact oracle-local worker for finding the next object in the walk table.
/// Returns an object pointer, null at end, or ERR_PTR(-EAGAIN) on resize.
///
/// # Safety
///
/// Caller must be inside the upstream walker RCU critical section.
#[inline(never)]
#[export_name = "__rhashtable_walk_find_next"]
unsafe extern "C" fn rhashtable_walk_find_next_impl(
    iter: *mut bindings::rhashtable_iter,
) -> *mut c_void {
    // SAFETY: walker RCU/lifetime contract is upstream's caller contract.
    unsafe {
        let mut tbl = core::ptr::read_volatile(core::ptr::addr_of!((*iter).walker.tbl))
            .cast::<BucketTable>();
        let ht = core::ptr::read_volatile(core::ptr::addr_of!((*iter).ht));
        let rhlist = core::ptr::read_volatile(core::ptr::addr_of!((*ht).rhlist));

        if tbl.is_null() {
            return core::ptr::null_mut();
        }

        loop {
            let size = core::ptr::read_volatile(core::ptr::addr_of!((*tbl).size));
            while core::ptr::read_volatile(core::ptr::addr_of!((*iter).slot)) < size {
                let slot = core::ptr::read_volatile(core::ptr::addr_of!((*iter).slot));
                let mut skip = core::ptr::read_volatile(core::ptr::addr_of!((*iter).skip)) as c_int;
                compiler_barrier(); // rht_for_each_rcu() initialization barrier.
                let mut p = rht_ptr_rcu_impl(rht_bucket_impl(tbl, slot));
                let mut list = core::ptr::read_volatile(core::ptr::addr_of!((*iter).list));

                while !rht_is_a_nulls(p) {
                    if rhlist {
                        list = p.cast::<bindings::rhlist_head>();
                        let mut advanced = false;
                        while !list.is_null() {
                            if skip == 0 {
                                advanced = true;
                                break;
                            }
                            skip = skip.wrapping_sub(1);
                            list = rhlist_next_read(list);
                        }
                        if advanced {
                            break;
                        }
                        p = rhash_next_read(p);
                        continue;
                    }
                    if skip == 0 {
                        break;
                    }
                    skip = skip.wrapping_sub(1);
                    p = rhash_next_read(p);
                }

                if !rht_is_a_nulls(p) {
                    let old_skip = core::ptr::read_volatile(core::ptr::addr_of!((*iter).skip));
                    core::ptr::write_volatile(
                        core::ptr::addr_of_mut!((*iter).skip),
                        old_skip.wrapping_add(1),
                    );
                    core::ptr::write_volatile(core::ptr::addr_of_mut!((*iter).p), p);
                    core::ptr::write_volatile(core::ptr::addr_of_mut!((*iter).list), list);
                    return if rhlist {
                        rht_obj_from_rhlist(ht, list)
                    } else {
                        rht_obj(ht, p)
                    };
                }

                core::ptr::write_volatile(core::ptr::addr_of_mut!((*iter).skip), 0);
                let old_slot = core::ptr::read_volatile(core::ptr::addr_of!((*iter).slot));
                core::ptr::write_volatile(
                    core::ptr::addr_of_mut!((*iter).slot),
                    old_slot.wrapping_add(1),
                );
            }

            core::ptr::write_volatile(core::ptr::addr_of_mut!((*iter).p), core::ptr::null_mut());
            compiler_barrier(); // x86 smp_rmb() before observing future_tbl.
            tbl = future_table_read(tbl);
            core::ptr::write_volatile(
                core::ptr::addr_of_mut!((*iter).walker.tbl),
                tbl.cast::<bindings::bucket_table>(),
            );
            if !tbl.is_null() {
                core::ptr::write_volatile(core::ptr::addr_of_mut!((*iter).slot), 0);
                core::ptr::write_volatile(core::ptr::addr_of_mut!((*iter).skip), 0);
                return err_ptr(-EAGAIN_C);
            }
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*iter).end_of_table), true);
            return core::ptr::null_mut();
        }
    }
}

/// Exported advancing walker.
///
/// # Safety
///
/// Caller must be inside the upstream walker RCU critical section.
#[export_name = "rhashtable_walk_next"]
pub unsafe extern "C" fn rhashtable_walk_next(
    iter: *mut bindings::rhashtable_iter,
) -> *mut c_void {
    // SAFETY: walker RCU/lifetime contract is upstream's caller contract.
    unsafe {
        let ht = core::ptr::read_volatile(core::ptr::addr_of!((*iter).ht));
        let rhlist = core::ptr::read_volatile(core::ptr::addr_of!((*ht).rhlist));
        let mut p = core::ptr::read_volatile(core::ptr::addr_of!((*iter).p));
        let mut list = core::ptr::read_volatile(core::ptr::addr_of!((*iter).list));

        if !p.is_null() {
            if !rhlist || {
                list = rhlist_next_read(list);
                list.is_null()
            } {
                p = rhash_next_read(p);
                list = p.cast::<bindings::rhlist_head>();
            }
            if !rht_is_a_nulls(p) {
                let skip = core::ptr::read_volatile(core::ptr::addr_of!((*iter).skip));
                core::ptr::write_volatile(
                    core::ptr::addr_of_mut!((*iter).skip),
                    skip.wrapping_add(1),
                );
                core::ptr::write_volatile(core::ptr::addr_of_mut!((*iter).p), p);
                core::ptr::write_volatile(core::ptr::addr_of_mut!((*iter).list), list);
                return if rhlist {
                    rht_obj_from_rhlist(ht, list)
                } else {
                    rht_obj(ht, p)
                };
            }

            core::ptr::write_volatile(core::ptr::addr_of_mut!((*iter).skip), 0);
            let slot = core::ptr::read_volatile(core::ptr::addr_of!((*iter).slot));
            core::ptr::write_volatile(
                core::ptr::addr_of_mut!((*iter).slot),
                slot.wrapping_add(1),
            );
        }

        rhashtable_walk_find_next_impl(iter)
    }
}

/// Exported nonadvancing walker peek.
///
/// # Safety
///
/// Caller must be inside the upstream walker RCU critical section.
#[export_name = "rhashtable_walk_peek"]
pub unsafe extern "C" fn rhashtable_walk_peek(
    iter: *mut bindings::rhashtable_iter,
) -> *mut c_void {
    // SAFETY: walker RCU/lifetime contract is upstream's caller contract.
    unsafe {
        let ht = core::ptr::read_volatile(core::ptr::addr_of!((*iter).ht));
        let rhlist = core::ptr::read_volatile(core::ptr::addr_of!((*ht).rhlist));
        let p = core::ptr::read_volatile(core::ptr::addr_of!((*iter).p));
        if !p.is_null() {
            let list = core::ptr::read_volatile(core::ptr::addr_of!((*iter).list));
            return if rhlist {
                rht_obj_from_rhlist(ht, list)
            } else {
                rht_obj(ht, p)
            };
        }

        let skip = core::ptr::read_volatile(core::ptr::addr_of!((*iter).skip));
        if skip != 0 {
            core::ptr::write_volatile(
                core::ptr::addr_of_mut!((*iter).skip),
                skip.wrapping_sub(1),
            );
        }
        rhashtable_walk_find_next_impl(iter)
    }
}

/// Exported walk stop.  Re-links the walker unless its table has already been
/// passed to `call_rcu`, then drops the RCU read lock in all paths.
///
/// # Safety
///
/// Upstream ABI contract: `iter` is inside or after a walk_start critical section.
#[export_name = "rhashtable_walk_stop"]
pub unsafe extern "C" fn rhashtable_walk_stop(iter: *mut bindings::rhashtable_iter) {
    // SAFETY: upstream iterator/RCU contract.
    unsafe {
        let tbl = core::ptr::read_volatile(core::ptr::addr_of!((*iter).walker.tbl))
            .cast::<BucketTable>();
        if !tbl.is_null() {
            let ht = core::ptr::read_volatile(core::ptr::addr_of!((*iter).ht));
            let lock = core::ptr::addr_of_mut!((*ht).lock);
            spin_lock_exact(lock);
            let rcu_func = read_qword((tbl as *mut u8).add(32 + 8).cast::<usize>());
            let expected = bucket_table_free_rcu_impl as *const () as usize;
            if rcu_func == expected {
                core::ptr::write_volatile(
                    core::ptr::addr_of_mut!((*iter).walker.tbl),
                    core::ptr::null_mut(),
                );
            } else {
                // WARN_ON_ONCE(func != ~0) has no diagnostic side effect under
                // the active CONFIG_BUG=n composition; the comparison result is
                // discarded exactly like upstream.
                list_add_exact(
                    core::ptr::addr_of_mut!((*iter).walker.list),
                    core::ptr::addr_of_mut!((*tbl).walkers),
                );
            }
            spin_unlock_exact(lock);
        }
        rcu_read_unlock_exact();
    }
}

// ---------------------------------------------------------------------------
// Initialization and destruction.
// ---------------------------------------------------------------------------

/// Upstream rounded initial-table size.
#[inline(always)]
fn rounded_hashtable_size(params: *const bindings::rhashtable_params) -> usize {
    // SAFETY: valid params storage is the caller contract.
    unsafe {
        let min_size = core::ptr::read_volatile(core::ptr::addr_of!((*params).min_size)) as usize;
        let hint = core::ptr::read_volatile(core::ptr::addr_of!((*params).nelem_hint)) as usize;
        if hint != 0 {
            roundup_pow_of_two_exact(hint.wrapping_mul(4) / 3).max(min_size)
        } else {
            HASH_DEFAULT_SIZE_C.max(min_size)
        }
    }
}

/// Copy the 40-byte params object without invoking a memcpy extern; five
/// volatile qwords are the exact active scalar composition.
///
/// # Safety
///
/// Source and destination must be valid for 40 bytes and not overlap in a way
/// outside upstream's initializer contract.
#[inline(always)]
unsafe fn copy_params_exact(
    dst: *mut bindings::rhashtable_params,
    src: *const bindings::rhashtable_params,
) {
    // SAFETY: both objects are valid aligned 40-byte storage under the ABI.
    unsafe {
        for i in 0..5usize {
            let v = core::ptr::read_volatile((src as *const u64).add(i));
            core::ptr::write_volatile((dst as *mut u64).add(i), v);
        }
    }
}

/// Zero the 160-byte rhashtable object with volatile qword stores so no memset
/// extern enters the object interface.
///
/// # Safety
///
/// `ht` must be valid writable rhashtable storage.
#[inline(always)]
unsafe fn zero_rhashtable_exact(ht: *mut bindings::rhashtable) {
    // SAFETY: valid aligned object storage is the caller contract.
    unsafe {
        for i in 0..20usize {
            core::ptr::write_volatile((ht as *mut u64).add(i), 0);
        }
    }
}

/// Initialize embedded work exactly as active-config INIT_WORK: no lockdep or
/// debug-objects side effects, NO_POOL data, self-linked entry, exact callback.
///
/// # Safety
///
/// `work` must be valid writable work storage.
#[inline(always)]
unsafe fn init_work_exact(work: *mut bindings::work_struct) {
    // SAFETY: valid storage is the caller contract.
    unsafe {
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*work).data.counter),
            WORK_STRUCT_NO_POOL_C as i64,
        );
        init_list_head_exact(core::ptr::addr_of_mut!((*work).entry));
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*work).func),
            Some(rht_deferred_worker_impl),
        );
    }
}

/// Initialize embedded irq_work exactly as active-config init_irq_work: the
/// complete 32-byte object is zeroed except for the callback.
///
/// # Safety
///
/// `work` must be valid writable irq-work storage.
#[inline(always)]
unsafe fn init_irq_work_exact(work: *mut bindings::irq_work) {
    // SAFETY: valid storage/layout assertions are the caller contract.
    unsafe {
        let raw = work.cast::<u8>();
        core::ptr::write_volatile(raw.cast::<u64>(), 0);
        core::ptr::write_volatile(raw.add(8).cast::<u64>(), 0);
        core::ptr::write_volatile(raw.add(24).cast::<u64>(), 0);
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*work).func),
            Some(rht_deferred_irq_work_impl),
        );
    }
}

/// Initialize spinlock storage in the active no-lockdep composition.
///
/// # Safety
///
/// `lock` must be valid writable spinlock storage.
#[inline(always)]
unsafe fn spin_lock_init_exact(lock: *mut bindings::spinlock_t) {
    // SAFETY: valid 4-byte opaque spinlock storage is the caller contract.
    unsafe { core::ptr::write_volatile(lock.cast::<u32>(), 0) };
}

/// Exported fixed-key/hash-list table initializer behind the upstream
/// alloc-hooks noprof ABI.
///
/// # Safety
///
/// Upstream ABI contract: `ht` is uninitialized valid storage and `params` is
/// valid initialized parameter storage.
#[export]
pub unsafe extern "C" fn __rhashtable_init_noprof(
    ht: *mut bindings::rhashtable,
    params: *const bindings::rhashtable_params,
    key: *mut bindings::lock_class_key,
) -> c_int {
    let _lock_class_key = key;
    // SAFETY: upstream initializer ABI contract.
    unsafe {
        let key_len0 = core::ptr::read_volatile(core::ptr::addr_of!((*params).key_len));
        let obj_hashfn0 = core::ptr::read(core::ptr::addr_of!((*params).obj_hashfn));
        let obj_cmpfn0 = core::ptr::read(core::ptr::addr_of!((*params).obj_cmpfn));
        if (key_len0 == 0 && obj_hashfn0.is_none())
            || (obj_hashfn0.is_some() && obj_cmpfn0.is_none())
        {
            return -EINVAL_C;
        }

        zero_rhashtable_exact(ht);
        bindings::mutex_init_generic(core::ptr::addr_of_mut!((*ht).mutex));
        spin_lock_init_exact(core::ptr::addr_of_mut!((*ht).lock));
        copy_params_exact(
            core::ptr::addr_of_mut!((*ht).p),
            params,
        );

        let min_size = core::ptr::read_volatile(core::ptr::addr_of!((*ht).p.min_size));
        if min_size != 0 {
            let rounded = roundup_pow_of_two_exact(min_size as usize);
            core::ptr::write_volatile(
                core::ptr::addr_of_mut!((*ht).p.min_size),
                rounded as u16,
            );
        }

        core::ptr::write_volatile(core::ptr::addr_of_mut!((*ht).max_elems), 1u32 << 31);
        let max_size_param = core::ptr::read_volatile(core::ptr::addr_of!((*ht).p.max_size));
        if max_size_param != 0 {
            let rounded_max = rounddown_pow_of_two_exact(max_size_param as usize) as c_uint;
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*ht).p.max_size), rounded_max);
            let max_elems = core::ptr::read_volatile(core::ptr::addr_of!((*ht).max_elems));
            if rounded_max < max_elems / 2 {
                core::ptr::write_volatile(
                    core::ptr::addr_of_mut!((*ht).max_elems),
                    rounded_max.wrapping_mul(2),
                );
            }
        }

        let cur_min = core::ptr::read_volatile(core::ptr::addr_of!((*ht).p.min_size));
        let min = cur_min.max(HASH_MIN_SIZE_C);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*ht).p.min_size), min);

        let mut size = rounded_hashtable_size(core::ptr::addr_of!((*ht).p));
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*ht).key_len),
            core::ptr::read_volatile(core::ptr::addr_of!((*ht).p.key_len)) as c_uint,
        );

        if core::ptr::read(core::ptr::addr_of!((*ht).p.hashfn)).is_none() {
            core::ptr::write_volatile(
                core::ptr::addr_of_mut!((*ht).p.hashfn),
                Some(jhash_impl),
            );
            if (core::ptr::read_volatile(core::ptr::addr_of!((*ht).key_len)) & 3) == 0 {
                core::ptr::write_volatile(
                    core::ptr::addr_of_mut!((*ht).key_len),
                    core::ptr::read_volatile(core::ptr::addr_of!((*ht).key_len)) / 4,
                );
                core::ptr::write_volatile(
                    core::ptr::addr_of_mut!((*ht).p.hashfn),
                    Some(rhashtable_jhash2_impl),
                );
            }
        }

        let mut tbl = bucket_table_alloc_impl(size, bindings::GFP_KERNEL);
        if tbl.is_null() {
            size = (core::ptr::read_volatile(core::ptr::addr_of!((*ht).p.min_size)) as usize)
                .max(HASH_MIN_SIZE_C as usize);
            tbl = bucket_table_alloc_impl(size, bindings::GFP_KERNEL | GFP_NOFAIL_C);
        }

        nelems_write(ht, 0);
        ht_table_assign(ht, tbl);
        init_work_exact(core::ptr::addr_of_mut!((*ht).run_work));
        init_irq_work_exact(core::ptr::addr_of_mut!((*ht).run_irq_work));
        0
    }
}

/// Exported duplicate-list table initializer.
///
/// # Safety
///
/// Same upstream ABI contract as `__rhashtable_init_noprof`.
#[export]
pub unsafe extern "C" fn __rhltable_init_noprof(
    hlt: *mut bindings::rhltable,
    params: *const bindings::rhashtable_params,
    key: *mut bindings::lock_class_key,
) -> c_int {
    // SAFETY: rhltable embeds rhashtable at offset zero.
    unsafe {
        let err = __rhashtable_init_noprof(core::ptr::addr_of_mut!((*hlt).ht), params, key);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*hlt).ht.rhlist), true);
        err
    }
}

/// Free one chain object or one rhlist duplicate run exactly as upstream.
///
/// # Safety
///
/// Teardown exclusivity and callback ownership are upstream caller contracts.
#[inline(always)]
unsafe fn rhashtable_free_one(
    ht: *mut bindings::rhashtable,
    obj: *mut bindings::rhash_head,
    free_fn: unsafe extern "C" fn(*mut c_void, *mut c_void),
    arg: *mut c_void,
) {
    // SAFETY: exclusive teardown ownership is the caller contract.
    unsafe {
        if !core::ptr::read_volatile(core::ptr::addr_of!((*ht).rhlist)) {
            free_fn(rht_obj(ht, obj), arg);
            return;
        }

        let mut list = obj.cast::<bindings::rhlist_head>();
        loop {
            let rhead = core::ptr::addr_of_mut!((*list).rhead);
            list = rhlist_next_read(list);
            free_fn(rht_obj(ht, rhead), arg);
            if list.is_null() {
                break;
            }
        }
    }
}

type RhashtableFreeFn = unsafe extern "C" fn(*mut c_void, *mut c_void);

/// Exported object-and-table teardown.  Async irq/work resizing is quiesced
/// before exclusive table traversal; no ht mutex is acquired, matching the
/// upstream reclaim-locking contract.
///
/// # Safety
///
/// Upstream ABI contract: no concurrent mutation or resize remains.
#[export_name = "rhashtable_free_and_destroy"]
pub unsafe extern "C" fn rhashtable_free_and_destroy(
    ht: *mut bindings::rhashtable,
    free_fn: Option<RhashtableFreeFn>,
    arg: *mut c_void,
) {
    // SAFETY: upstream teardown contract.
    unsafe {
        bindings::irq_work_sync(core::ptr::addr_of_mut!((*ht).run_irq_work));
        bindings::cancel_work_sync(core::ptr::addr_of_mut!((*ht).run_work));

        let mut tbl = ht_table_read(ht);
        loop {
            if let Some(callback) = free_fn {
                let size = core::ptr::read_volatile(core::ptr::addr_of!((*tbl).size));
                for i in 0..size {
                    // cond_resched() is empty in this configuration.
                    let bkt = rht_bucket_impl(tbl, i);
                    let mut pos = rht_ptr_exclusive(bkt);
                    while !rht_is_a_nulls(pos) {
                        let next = rhash_next_read(pos);
                        rhashtable_free_one(ht, pos, callback, arg);
                        pos = next;
                    }
                }
            }

            let next_tbl = future_table_read(tbl);
            bucket_table_free_impl(tbl);
            if next_tbl.is_null() {
                break;
            }
            tbl = next_tbl;
        }
    }
}

/// Exported teardown convenience wrapper.
///
/// # Safety
///
/// Same upstream teardown contract as `rhashtable_free_and_destroy`.
#[export_name = "rhashtable_destroy"]
pub unsafe extern "C" fn rhashtable_destroy(ht: *mut bindings::rhashtable) {
    // SAFETY: upstream teardown contract.
    unsafe { rhashtable_free_and_destroy(ht, None, core::ptr::null_mut()) };
}
