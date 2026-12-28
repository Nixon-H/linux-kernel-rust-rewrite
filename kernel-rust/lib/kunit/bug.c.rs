// SPDX-License-Identifier: GPL-2.0
//! lib/kunit/bug.c — KUnit warning-suppression bookkeeping — exact Rust port.
//!
//! Batch E (lib/kunit). CONFIG_KUNIT=y, CONFIG_DEBUG_LIST=y,
//! CONFIG_LIST_HARDENED=y, CONFIG_PREEMPTION=y, CONFIG_PREEMPT_RCU unset.
//! Object-verified layout: node=0x0, task=0x10, test=0x18, counter=0x20,
//! sizeof(kunit_suppressed_warning)=0x28. Failure source lines are 56, 62,
//! and 76; GFP_KERNEL|__GFP_ZERO=0xdc0. The pristine object has no .modinfo.

use core::sync::atomic::{AtomicI32, AtomicPtr, Ordering};

use kernel::bindings;
use kernel::ffi::{c_int, c_ulong, c_void};

const LIST_POISON2: usize = 0xdead000000000122;

unsafe extern "C" {
    fn __list_add_valid_or_report(
        new: *mut bindings::list_head,
        prev: *mut bindings::list_head,
        next: *mut bindings::list_head,
    ) -> bool;
    fn __list_del_entry_valid_or_report(entry: *mut bindings::list_head) -> bool;
}

// String symbols are emitted as local labels in .rodata.str1.1 by the ordered
// global_asm block at the end of this file. Taking their addresses yields the
// same section-relative relocations as C string literals.
unsafe extern "C" {
    static BUG_FILE_STR: u8;
    static BUG_ACTIVE_MSG: u8;
    static BUG_ALLOC_MSG: u8;
    static BUG_ADD_CLEANUP_MSG: u8;
}

unsafe extern "C" {
    static BUG_LOC_ADD_CLEANUP: bindings::kunit_loc;
    static BUG_LOC_ALLOC: bindings::kunit_loc;
    static BUG_LOC_ACTIVE: bindings::kunit_loc;
}

/// Exact private C struct layout from lib/kunit/bug.c.
#[repr(C)]
pub struct KunitSuppressedWarning {
    node: bindings::list_head,
    task: *mut bindings::task_struct,
    test: *mut bindings::kunit,
    counter: bindings::atomic_t,
}


// The self-referential list head is emitted in .data by global_asm so its
// 16-byte section alignment exactly matches the pristine object.
unsafe extern "C" {
    #[link_name = "suppressed_warnings"]
    static mut SUPPRESSED_WARNINGS: bindings::list_head;
}

/// suppressed_warnings_lock — DEFINE_SPINLOCK zero-init composition exact.
#[export_name = "suppressed_warnings_lock"]
static mut SUPPRESSED_WARNINGS_LOCK: bindings::spinlock_t = unsafe { core::mem::zeroed() };

/// compiler barrier — exact upstream barrier().
#[inline(always)]
fn barrier() {
    core::sync::atomic::compiler_fence(Ordering::SeqCst);
}

/// preempt_count_inc — exact x86-64 per-cpu RMW.
#[inline(always)]
unsafe fn preempt_count_inc() {
    // SAFETY: this is the exact x86 per-cpu preempt-count add used by the
    // upstream preempt_disable composition.
    unsafe {
        core::arch::asm!(
            "incq %gs:__preempt_count(%rip)",
            options(nostack, att_syntax),
        );
    }
}

/// preempt_disable — exact composition.
#[inline(always)]
unsafe fn preempt_disable() {
    // SAFETY: exact architecture preempt-count operation plus compiler barrier.
    unsafe {
        preempt_count_inc();
    }
    barrier();
}

/// preempt_enable — exact CONFIG_PREEMPTION composition.
#[inline(always)]
unsafe fn preempt_enable() {
    barrier();
    // SAFETY: exact architecture decrement-and-test and conditional schedule.
    // Encoding both in one asm statement preserves upstream's direct use of the
    // zero flag without materializing a Rust boolean.
    unsafe {
        core::arch::asm!(
            "decq %gs:__preempt_count(%rip)",
            "jne 1f",
            "call preempt_schedule_thunk",
            "1:",
            options(nostack, att_syntax),
        );
    }
}

/// rcu_read_lock — exact non-PREEMPT_RCU composition.
#[inline(always)]
unsafe fn rcu_read_lock() {
    // SAFETY: in this configuration rcu_read_lock is exactly preempt_disable.
    unsafe { preempt_disable() }
}

/// rcu_read_unlock — exact non-PREEMPT_RCU composition.
#[inline(always)]
unsafe fn rcu_read_unlock() {
    // SAFETY: CONFIG_RCU_STRICT_GRACE_PERIOD is unset, so this is exactly
    // preempt_enable.
    unsafe { preempt_enable() }
}

/// Read the current task through the x86 `%gs`-based const per-cpu alias.
#[inline(always)]
unsafe fn get_current() -> *mut bindings::task_struct {
    let out: u64;
    // SAFETY: exact x86 const current-task per-cpu read; no state is mutated.
    unsafe {
        core::arch::asm!(
            "movq %gs:const_current_task(%rip), {out}",
            out = out(reg) out,
            options(nostack, att_syntax),
        );
    }
    out as *mut bindings::task_struct
}

#[inline(always)]
unsafe fn atomic_fetch_add_relaxed(i: c_int, v: *mut bindings::atomic_t) -> c_int {
    // SAFETY: caller supplies a valid atomic_t object; AtomicI32 is layout- and
    // operation-compatible with Linux atomic_t on x86-64.
    unsafe { &*(v as *const AtomicI32) }.fetch_add(i, Ordering::Relaxed)
}

#[inline(always)]
unsafe fn atomic_fetch_sub_release(i: c_int, v: *mut bindings::atomic_t) -> c_int {
    // SAFETY: caller supplies a valid atomic_t object; AtomicI32 is layout- and
    // operation-compatible with Linux atomic_t on x86-64.
    unsafe { &*(v as *const AtomicI32) }.fetch_sub(i, Ordering::Release)
}

#[inline(always)]
unsafe fn atomic_inc(v: *mut bindings::atomic_t) {
    // SAFETY: caller supplies a valid atomic_t object.
    unsafe { &*(v as *const AtomicI32) }.fetch_add(1, Ordering::Relaxed);
}

#[inline(always)]
unsafe fn atomic_read(v: *const bindings::atomic_t) -> c_int {
    // SAFETY: caller supplies a valid atomic_t object.
    unsafe { &*(v as *const AtomicI32) }.load(Ordering::Relaxed)
}

#[inline(always)]
unsafe fn refcount_inc(r: *mut bindings::refcount_t) {
    // SAFETY: caller guarantees `r` is valid; `refs` is its upstream counter.
    let refs = unsafe { core::ptr::addr_of_mut!((*r).refs) };
    // SAFETY: `refs` is valid as established above.
    let old = unsafe { atomic_fetch_add_relaxed(1, refs) };

    if old == 0 {
        // SAFETY: `r` is valid and this is the upstream UAF saturation diagnostic.
        unsafe {
            bindings::refcount_warn_saturate(
                r,
                bindings::refcount_saturation_type_REFCOUNT_ADD_UAF,
            )
        };
    } else if old < 0 || old.wrapping_add(1) < 0 {
        // SAFETY: `r` is valid and this is the upstream overflow diagnostic.
        unsafe {
            bindings::refcount_warn_saturate(
                r,
                bindings::refcount_saturation_type_REFCOUNT_ADD_OVF,
            )
        };
    }
}

#[inline(always)]
unsafe fn refcount_dec_and_test(r: *mut bindings::refcount_t) -> bool {
    // SAFETY: caller guarantees `r` is valid; `refs` is its upstream counter.
    let refs = unsafe { core::ptr::addr_of_mut!((*r).refs) };
    // SAFETY: `refs` is valid as established above.
    let old = unsafe { atomic_fetch_sub_release(1, refs) };

    if old > 0 && old == 1 {
        // x86 smp_acquire__after_ctrl_dep() is a compiler barrier; it has no
        // instruction emission but is part of the exact memory ordering.
        core::sync::atomic::compiler_fence(Ordering::Acquire);
        return true;
    }

    if old <= 0 || old.wrapping_sub(1) < 0 {
        // SAFETY: `r` is valid and this is the upstream underflow diagnostic.
        unsafe {
            bindings::refcount_warn_saturate(
                r,
                bindings::refcount_saturation_type_REFCOUNT_SUB_UAF,
            )
        };
    }

    false
}

#[inline(always)]
unsafe fn get_task_struct(t: *mut bindings::task_struct) -> *mut bindings::task_struct {
    // SAFETY: caller guarantees `t` is a valid task.
    unsafe { refcount_inc(core::ptr::addr_of_mut!((*t).usage)) };
    t
}

#[inline(always)]
unsafe fn put_task_struct(t: *mut bindings::task_struct) {
    // SAFETY: caller guarantees `t` is a valid task.
    if !unsafe { refcount_dec_and_test(core::ptr::addr_of_mut!((*t).usage)) } {
        return;
    }

    // SAFETY: the zero transition permits upstream deferred task destruction
    // through the task's rcu callback head.
    unsafe {
        bindings::call_rcu(
            core::ptr::addr_of_mut!((*t).rcu),
            Some(bindings::__put_task_struct_rcu_cb),
        )
    };
}

#[inline(always)]
unsafe fn spin_lock_irqsave(lock: *mut bindings::spinlock_t) -> c_ulong {
    // SAFETY: caller supplies a valid initialized spinlock. spinlock_t begins
    // with the raw spinlock representation in this configuration.
    unsafe { bindings::_raw_spin_lock_irqsave(lock as *mut bindings::raw_spinlock_t) }
}

#[inline(always)]
unsafe fn spin_unlock_irqrestore(lock: *mut bindings::spinlock_t, flags: c_ulong) {
    // SAFETY: caller owns the lock and supplies the flags returned by the
    // matching irqsave acquisition.
    unsafe { bindings::_raw_spin_unlock_irqrestore(lock as *mut bindings::raw_spinlock_t, flags) }
}

#[inline(always)]
unsafe fn list_del_rcu(entry: *mut bindings::list_head) {
    // SAFETY: caller guarantees `entry` is a live linked list node protected by
    // the suppressed-warnings lock.
    unsafe {
        if __list_del_entry_valid_or_report(entry) {
            let next = (*entry).next;
            let prev = (*entry).prev;
            (*next).prev = prev;
            // __list_del uses WRITE_ONCE(prev->next, next).
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*prev).next), next);
        }
        (*entry).prev = LIST_POISON2 as *mut bindings::list_head;
    }
}

#[inline(always)]
unsafe fn list_add_rcu(new: *mut bindings::list_head, head: *mut bindings::list_head) {
    // SAFETY: caller guarantees `new` and `head` are live nodes and the update
    // is serialized by the suppressed-warnings lock.
    unsafe {
        let next = (*head).next;
        if !__list_add_valid_or_report(new, head, next) {
            return;
        }

        (*new).next = next;
        (*new).prev = head;
        // rcu_assign_pointer(head->next, new) is a release store.
        (&*(core::ptr::addr_of_mut!((*head).next) as *const AtomicPtr<bindings::list_head>))
            .store(new, Ordering::Release);
        (*next).prev = new;
    }
}

#[inline(always)]
unsafe fn kunit_fail(test: *mut bindings::kunit, loc: *const bindings::kunit_loc, fmt: *const u8) {
    // SAFETY: caller supplies a live test and a static C string. This is the
    // exact KUNIT_FAIL macro composition for KUNIT_EXPECTATION: save location,
    // invoke the failed-expectation formatter path, and do not abort.
    unsafe {
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*test).last_seen.file),
            core::ptr::addr_of!(BUG_FILE_STR),
        );
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*test).last_seen.line), (*loc).line);

        let assertion = bindings::kunit_assert {};
        bindings::__kunit_do_failed_assertion(
            test,
            loc,
            bindings::kunit_assert_type_KUNIT_EXPECTATION,
            core::ptr::addr_of!(assertion),
            Some(bindings::kunit_fail_assert_format),
            fmt,
        );
    }
}

unsafe extern "C" fn kunit_suppress_warning_remove(w: *mut KunitSuppressedWarning) {
    // SAFETY: KUnit supplies the live suppression object whose removal was
    // deferred. The lock/list/task operations are the exact upstream forms.
    unsafe {
        let lock = core::ptr::addr_of_mut!(SUPPRESSED_WARNINGS_LOCK);
        let flags = spin_lock_irqsave(lock);
        list_del_rcu(core::ptr::addr_of_mut!((*w).node));
        spin_unlock_irqrestore(lock, flags);
        put_task_struct((*w).task);
    }
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn kunit_suppress_warning_cleanup(in_: *mut c_void) {
    let arg = in_ as *mut KunitSuppressedWarning;
    // SAFETY: the action wrapper receives the same pointer type it registered.
    unsafe { kunit_suppress_warning_remove(arg) };
}

/// Return whether the current task has an active suppression block.
///
/// # Safety
///
/// Has the same thread-context requirements as the upstream C hook.
#[inline(never)]
#[no_mangle]
pub unsafe extern "C" fn kunit_has_active_suppress_warning() -> bool {
    // SAFETY: forwarded upstream hook contract.
    unsafe { __kunit_is_suppressed_warning_impl(false) }
}

/// Start suppressing warnings for the current task.
///
/// # Safety
///
/// `test` must be a live KUnit test object and the call must occur in the
/// task whose warnings are to be suppressed, exactly as in C.
#[no_mangle]
pub unsafe extern "C" fn kunit_start_suppress_warning(
    test: *mut bindings::kunit,
) -> *mut KunitSuppressedWarning {
    // SAFETY: forwarded upstream API contract. Allocation, list insertion,
    // task refcounting, and deferred-action registration mirror the C object.
    unsafe {
        if kunit_has_active_suppress_warning() {
            kunit_fail(
                test,
                core::ptr::addr_of!(BUG_LOC_ACTIVE),
                core::ptr::addr_of!(BUG_ACTIVE_MSG),
            );
            return core::ptr::null_mut();
        }

        let w = bindings::kunit_kmalloc_array(
            test,
            1,
            core::mem::size_of::<KunitSuppressedWarning>(),
            bindings::GFP_KERNEL | bindings::__GFP_ZERO,
        ) as *mut KunitSuppressedWarning;
        if w.is_null() {
            kunit_fail(
                test,
                core::ptr::addr_of!(BUG_LOC_ALLOC),
                core::ptr::addr_of!(BUG_ALLOC_MSG),
            );
            return core::ptr::null_mut();
        }

        (*w).task = get_task_struct(get_current());
        (*w).test = test;

        let lock = core::ptr::addr_of_mut!(SUPPRESSED_WARNINGS_LOCK);
        let flags = spin_lock_irqsave(lock);
        list_add_rcu(
            core::ptr::addr_of_mut!((*w).node),
            core::ptr::addr_of_mut!(SUPPRESSED_WARNINGS),
        );
        spin_unlock_irqrestore(lock, flags);

        let ret = bindings::kunit_add_action_or_reset(
            test,
            Some(kunit_suppress_warning_cleanup),
            w as *mut c_void,
        );
        if ret != 0 {
            kunit_fail(
                test,
                core::ptr::addr_of!(BUG_LOC_ADD_CLEANUP),
                core::ptr::addr_of!(BUG_ADD_CLEANUP_MSG),
            );
            return core::ptr::null_mut();
        }

        w
    }
}

/// End a warning-suppression block.
///
/// # Safety
///
/// `test` and `w` must satisfy the upstream C API ownership contract.
#[inline(never)]
#[no_mangle]
pub unsafe extern "C" fn kunit_end_suppress_warning(
    test: *mut bindings::kunit,
    w: *mut KunitSuppressedWarning,
) {
    if w.is_null() {
        return;
    }
    // SAFETY: forwarded upstream API contract.
    unsafe {
        bindings::kunit_release_action(
            test,
            Some(kunit_suppress_warning_cleanup),
            w as *mut c_void,
        )
    };
}

/// Cleanup helper for the suppression auto-cleanup attribute.
///
/// # Safety
///
/// `wp` must point to the suppression-handle pointer owned by the upstream
/// cleanup variable.
#[no_mangle]
pub unsafe extern "C" fn __kunit_suppress_auto_cleanup(
    wp: *mut *mut KunitSuppressedWarning,
) {
    // SAFETY: forwarded cleanup contract; `wp` is valid for one pointer read.
    unsafe {
        let w = *wp;
        if !w.is_null() {
            kunit_end_suppress_warning((*w).test, w);
        }
    }
}

/// Read a suppression warning counter.
///
/// # Safety
///
/// `w` must be null or a live suppression handle, as required by the C API.
#[no_mangle]
pub unsafe extern "C" fn kunit_suppressed_warning_count(
    w: *mut KunitSuppressedWarning,
) -> c_int {
    if w.is_null() {
        return 0;
    }
    // SAFETY: non-null `w` is live under the forwarded caller contract.
    unsafe { atomic_read(core::ptr::addr_of!((*w).counter)) }
}

/// Implementation hook returning whether this task is suppressing warnings.
///
/// # Safety
///
/// Uses the same RCU/list traversal contract as the upstream hook.
#[inline(never)]
#[no_mangle]
pub unsafe extern "C" fn __kunit_is_suppressed_warning_impl(count: bool) -> bool {
    // SAFETY: the RCU read-side critical section protects the exact upstream
    // list traversal; the node member is at offset zero, so list node pointers
    // and containing-object pointers are numerically identical.
    unsafe {
        rcu_read_lock();

        let head = core::ptr::addr_of_mut!(SUPPRESSED_WARNINGS);
        let mut node = core::ptr::read_volatile(core::ptr::addr_of!(SUPPRESSED_WARNINGS.next));
        let current = get_current();
        let mut found = false;

        while node != head {
            let w = node as *mut KunitSuppressedWarning;
            if (*w).task == current {
                if count {
                    atomic_inc(core::ptr::addr_of_mut!((*w).counter));
                }
                found = true;
                break;
            }
            node = core::ptr::read_volatile(core::ptr::addr_of!((*w).node.next));
        }

        rcu_read_unlock();
        found
    }
}

// One ordered emission is required: independent global_asm blocks do not have
// a guaranteed relative order in rustc, while upstream export order is part of
// the object ABI shape.
core::arch::global_asm!(
    // Exact self-referential LIST_HEAD object, including pristine .data
    // alignment 16. Local references are section-relative as upstream.
    ".section \".data\", \"aw\"",
    ".balign 16",
    ".type suppressed_warnings, @object",
    "suppressed_warnings:",
    ".quad suppressed_warnings",
    ".quad suppressed_warnings",
    ".size suppressed_warnings, 16",
    ".previous",
    // Exact ordered C string literals; local labels are reduced by the
    // assembler to section-relative relocations, just like upstream.
    ".section \".rodata.str1.1\", \"aMS\", @progbits, 1",
    "BUG_FILE_STR:",
    ".asciz \"lib/kunit/bug.c\"",
    "BUG_ACTIVE_MSG:",
    ".asciz \"Another suppression block is already active\"",
    "BUG_ALLOC_MSG:",
    ".asciz \"Failed to allocate suppression handle.\"",
    "BUG_ADD_CLEANUP_MSG:",
    ".asciz \"Failed to add suppression cleanup action.\"",
    ".previous",
    // Exact .rodata objects in pristine order: line 76, line 62, line 56.
    ".section \".rodata\", \"a\"",
    ".balign 16",
    "__loc.0:",
    "BUG_LOC_ADD_CLEANUP:",
    ".long 76",
    ".zero 4",
    ".quad BUG_FILE_STR",
    "__loc.1:",
    "BUG_LOC_ALLOC:",
    ".long 62",
    ".zero 4",
    ".quad BUG_FILE_STR",
    "__loc.2:",
    "BUG_LOC_ACTIVE:",
    ".long 56",
    ".zero 4",
    ".quad BUG_FILE_STR",
    ".previous",
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_kunit_has_active_suppress_warning:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad kunit_has_active_suppress_warning",
    "__export_symbol_kunit_start_suppress_warning:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad kunit_start_suppress_warning",
    "__export_symbol_kunit_end_suppress_warning:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad kunit_end_suppress_warning",
    "__export_symbol___kunit_suppress_auto_cleanup:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad __kunit_suppress_auto_cleanup",
    "__export_symbol_kunit_suppressed_warning_count:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad kunit_suppressed_warning_count",
    ".section \".discard.addressable\", \"aw\"",
    ".balign 8",
    // __ADDRESSABLE entries appear in reverse export order in the pristine
    // object because GCC lays out these static pointer objects that way.
    ".type __UNIQUE_ID_addressable_kunit_suppressed_warning_count_267, @object",
    "__UNIQUE_ID_addressable_kunit_suppressed_warning_count_267:",
    ".quad kunit_suppressed_warning_count",
    ".size __UNIQUE_ID_addressable_kunit_suppressed_warning_count_267, 8",
    ".type __UNIQUE_ID_addressable___kunit_suppress_auto_cleanup_266, @object",
    "__UNIQUE_ID_addressable___kunit_suppress_auto_cleanup_266:",
    ".quad __kunit_suppress_auto_cleanup",
    ".size __UNIQUE_ID_addressable___kunit_suppress_auto_cleanup_266, 8",
    ".type __UNIQUE_ID_addressable_kunit_end_suppress_warning_265, @object",
    "__UNIQUE_ID_addressable_kunit_end_suppress_warning_265:",
    ".quad kunit_end_suppress_warning",
    ".size __UNIQUE_ID_addressable_kunit_end_suppress_warning_265, 8",
    ".type __UNIQUE_ID_addressable_kunit_start_suppress_warning_264, @object",
    "__UNIQUE_ID_addressable_kunit_start_suppress_warning_264:",
    ".quad kunit_start_suppress_warning",
    ".size __UNIQUE_ID_addressable_kunit_start_suppress_warning_264, 8",
    ".type __UNIQUE_ID_addressable_kunit_has_active_suppress_warning_257, @object",
    "__UNIQUE_ID_addressable_kunit_has_active_suppress_warning_257:",
    ".quad kunit_has_active_suppress_warning",
    ".size __UNIQUE_ID_addressable_kunit_has_active_suppress_warning_257, 8",
    ".previous",
);
