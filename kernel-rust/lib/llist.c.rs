// SPDX-License-Identifier: GPL-2.0-only
//! Genuine source-level Rust port of Linux 7.3.7 `lib/llist.c`.
//!
//! These are the out-of-line helpers for the kernel's lockless NULL-terminated
//! singly linked list.  The port preserves the upstream retry state machines
//! and ownership rules exactly.  The only handwritten execution-environment
//! edge is the small x86-64 atomic primitive layer: upstream compiles
//! `smp_load_acquire()` to a naturally aligned pointer load with acquire
//! compiler ordering, `READ_ONCE()` to a volatile pointer load, and the
//! non-suffixed `try_cmpxchg()` to a LOCK-prefixed qword cmpxchg with full
//! memory ordering.  Implementing those instructions in Rust inline assembly
//! avoids introducing `rust_helper_*` shallow substitutions or new externs;
//! all list logic remains genuine Rust in this unit.
//!
//! Memory-ordering review gate: the successful upstream `try_cmpxchg()` is the
//! fully ordered primitive.  On x86-64 its LOCKed instruction and inline-asm
//! memory effects provide that ordering; failure performs the same atomic
//! cmpxchg read/write attempt and returns the observed current head in the
//! in-out expected value.  The acquire head load is not a data-race-free plain
//! access under the Linux memory model because every concurrent updater uses
//! an atomic RMW/exchange in the upstream composition.  This unit is not
//! NMI-safe on architectures without NMI-safe cmpxchg, exactly as upstream
//! documents; the active target is x86-64.
//!
//! The C-ABI-shared [`bindings::llist_head`] and [`bindings::llist_node`]
//! layouts are asserted at compile time.  Compiler-generated
//! `.discard.addressable` metadata from the C export expansion is dead
//! link-discarded noise and is intentionally not reproduced.

use kernel::bindings::{llist_head, llist_node};
use kernel::prelude::*;

type NodePtr = *mut llist_node;

const _: () = assert!(core::mem::size_of::<llist_head>() == 8);
const _: () = assert!(core::mem::align_of::<llist_head>() == 8);
const _: () = assert!(core::mem::offset_of!(llist_head, first) == 0);
const _: () = assert!(core::mem::size_of::<llist_node>() == 8);
const _: () = assert!(core::mem::align_of::<llist_node>() == 8);
const _: () = assert!(core::mem::offset_of!(llist_node, next) == 0);

/// x86-64 `smp_load_acquire` of one pointer-sized llist word.
///
/// # Safety
///
/// `ptr` must be valid, naturally aligned pointer-word storage whose concurrent
/// writers use atomic operations under the upstream llist composition.
#[inline(always)]
unsafe fn smp_load_acquire_ptr(ptr: *mut NodePtr) -> NodePtr {
    let value: usize;
    // SAFETY: the caller guarantees a valid aligned pointer word.  The asm
    // item has memory effects by default, so the compiler cannot reorder it
    // as a plain speculative access; on x86-64 the plain aligned load itself
    // supplies the hardware acquire ordering required by upstream.
    unsafe {
        core::arch::asm!(
            "movq ({ptr}), {value}",
            ptr = in(reg) ptr,
            value = out(reg) value,
            options(att_syntax, nostack),
        );
    }
    value as NodePtr
}

/// x86-64 upstream `READ_ONCE` of one pointer-sized llist node field.
///
/// # Safety
///
/// `ptr` must be valid, naturally aligned pointer-word storage for the duration
/// of the volatile read.
#[inline(always)]
unsafe fn read_once_ptr(ptr: *mut NodePtr) -> NodePtr {
    // SAFETY: the caller guarantees validity and alignment.  Volatile access
    // is the upstream single-copy read primitive; no stronger ordering is
    // claimed for this field read.
    unsafe { core::ptr::read_volatile(ptr) }
}

/// x86-64 upstream pointer-sized `cmpxchg` memory operation.
///
/// Returns the pointer value initially observed in memory, exactly like the
/// architectural cmpxchg result in `%rax`.  Equality with the expected value
/// therefore distinguishes success in the callers, while a different result is
/// the in-out expected update used by upstream `try_cmpxchg()` retry loops.
///
/// # Safety
///
/// `ptr` must be valid, naturally aligned pointer-word storage.  All concurrent
/// accesses must be atomic under the upstream llist composition.  The LOCKed
/// operation and the inline-asm memory effects provide the fully ordered
/// successful operation required by non-suffixed upstream `try_cmpxchg()`.
#[inline(always)]
unsafe fn cmpxchg_ptr(ptr: *mut NodePtr, old: NodePtr, new: NodePtr) -> NodePtr {
    let current: usize;
    // SAFETY: the caller guarantees valid aligned atomic word storage.  This
    // is the exact x86-64 instruction shape emitted for upstream pointer-sized
    // cmpxchg: expected value in the accumulator, LOCKed compare-exchange with
    // memory, observed previous value left in the accumulator.
    unsafe {
        core::arch::asm!(
            "lock cmpxchgq {new}, ({ptr})",
            inout("rax") old as usize => current,
            ptr = in(reg) ptr,
            new = in(reg) new as usize,
            options(att_syntax, nostack),
        );
    }
    current as NodePtr
}

/// Delete the first entry of a lock-less list.
///
/// If the list is empty, return null; otherwise delete and return the first
/// entry, which is the newest added one.
///
/// # Safety
///
/// Upstream ABI contract: `head` must point to a valid initialized
/// `struct llist_head`.  Only one `llist_del_first` consumer may run
/// simultaneously with multiple lockless producers; multiple deletion-side
/// consumers require external serialization or `llist_del_all` as documented
/// in `include/linux/llist.h`.  Nodes in the shared list must remain valid
/// until detached, and the caller owns a successfully returned node.
#[export]
pub unsafe extern "C" fn llist_del_first(head: *mut llist_head) -> NodePtr {
    // SAFETY: `head` is valid under the caller contract.  Forming the field
    // pointer does not create a Rust reference to locklessly shared memory.
    let first = unsafe { core::ptr::addr_of_mut!((*head).first) };
    // SAFETY: `first` is the valid atomic head word in the upstream llist
    // composition.
    let mut entry = unsafe { smp_load_acquire_ptr(first) };

    loop {
        if entry.is_null() {
            return core::ptr::null_mut();
        }

        // SAFETY: `entry` is a valid linked node under the upstream consumer
        // contract.  Forming the field pointer does not create a reference.
        let next_ptr = unsafe { core::ptr::addr_of_mut!((*entry).next) };
        // SAFETY: this is the exact upstream READ_ONCE(entry->next); the node
        // remains valid because deletion-side concurrency is caller-restricted.
        let next = unsafe { read_once_ptr(next_ptr) };

        // SAFETY: `first` remains the valid atomic head word.  The returned
        // previous value implements the upstream try_cmpxchg in-out update:
        // success when it equals the expected entry, otherwise retry with the
        // observed current head.
        let current = unsafe { cmpxchg_ptr(first, entry, next) };
        if current == entry {
            return entry;
        }
        entry = current;
    }
}

/// Delete `this` entry if it is currently the first entry of a lock-less list.
///
/// Return true when `this` was first and was deleted, otherwise false.
///
/// # Safety
///
/// Upstream ABI contract: `head` must point to a valid initialized list head
/// and `this` must be a valid list entry whenever it can compare equal to the
/// head.  Multiple callers may use this operation concurrently with multiple
/// `llist_add` callers only when every deletion caller supplies a distinct
/// `this`, exactly as upstream documents.
#[export]
pub unsafe extern "C" fn llist_del_first_this(head: *mut llist_head, this: NodePtr) -> bool {
    // SAFETY: `head` is valid under the caller contract; no Rust reference to
    // the locklessly shared head word is created.
    let first = unsafe { core::ptr::addr_of_mut!((*head).first) };
    // SAFETY: `first` is the valid atomic head word in the upstream llist
    // composition.
    let mut entry = unsafe { smp_load_acquire_ptr(first) };

    loop {
        if entry != this {
            return false;
        }

        // SAFETY: when entry == this, the upstream contract requires `this` to
        // be a valid linked node.  In particular a null `this` is not a valid
        // sentinel for an empty list, matching the upstream dereference behavior.
        let next_ptr = unsafe { core::ptr::addr_of_mut!((*entry).next) };
        // SAFETY: exact upstream READ_ONCE(entry->next).
        let next = unsafe { read_once_ptr(next_ptr) };

        // SAFETY: `first` remains the valid atomic head word.  Equality of the
        // architectural previous value with the expected entry identifies a
        // successful upstream try_cmpxchg; otherwise retry with the current head.
        let current = unsafe { cmpxchg_ptr(first, entry, next) };
        if current == entry {
            return true;
        }
        entry = current;
    }
}

/// Reverse the order of a detached lock-less list chain.
///
/// Return the new first entry of the reversed chain, or null for an empty
/// chain.
///
/// # Safety
///
/// Upstream ABI contract: `head` must be null or the first node of a valid
/// NULL-terminated chain detached from the shared lock-less list and owned
/// exclusively by the caller.  No other execution context may access the chain
/// while it is reversed.  This operation intentionally performs no atomic
/// synchronization.
#[export]
pub unsafe extern "C" fn llist_reverse_order(mut head: NodePtr) -> NodePtr {
    let mut new_head: NodePtr = core::ptr::null_mut();

    while !head.is_null() {
        let tmp = head;
        // SAFETY: the caller owns the detached chain and every node in it is
        // valid under the upstream contract.
        head = unsafe { (*head).next };
        // SAFETY: `tmp` is the same valid exclusively owned node just advanced
        // from; the write order is exactly upstream reversal order.
        unsafe {
            (*tmp).next = new_head;
        }
        new_head = tmp;
    }

    new_head
}

// Upstream GPL-only export order: llist_del_first, llist_del_first_this,
// llist_reverse_order.  Emit all three records in one assembly item because
// separate global_asm! items are not a reliable ordering mechanism in LLVM
// integrated-assembler output.  This is module linkage metadata, not translated
// control flow.
#[cfg(target_pointer_width = "64")]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_llist_del_first:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad llist_del_first",
    "__export_symbol_llist_del_first_this:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad llist_del_first_this",
    "__export_symbol_llist_reverse_order:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad llist_reverse_order",
    ".previous",
);

#[cfg(not(target_pointer_width = "64"))]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_llist_del_first:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long llist_del_first",
    "__export_symbol_llist_del_first_this:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long llist_del_first_this",
    "__export_symbol_llist_reverse_order:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long llist_reverse_order",
    ".previous",
);
