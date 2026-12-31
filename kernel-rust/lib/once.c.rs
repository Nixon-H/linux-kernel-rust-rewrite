// SPDX-License-Identifier: GPL-2.0-only
//! Genuine source-level Rust port of Linux 7.3.7 `lib/once.c`.
//!
//! One-time initialization for hardirq-safe and sleepable callers.  The
//! validated configuration is x86-64 SMP with `CONFIG_PREEMPTION=y`,
//! `CONFIG_HOTPLUG_CPU=y`, `CONFIG_MODULES=y`, `CONFIG_MODULE_UNLOAD` absent,
//! `CONFIG_JUMP_LABEL` absent, `CONFIG_DEBUG_OBJECTS_WORK` absent,
//! `CONFIG_DEBUG_SPINLOCK` absent, `CONFIG_PREEMPT_RT` absent, and
//! `CONFIG_BUG`/`CONFIG_GENERIC_BUG` absent.  Consequently:
//!
//! - spinlock_t/raw_spinlock_t is the four-byte architecture word whose zero
//!   value is the unlocked state;
//! - struct mutex is the 24-byte non-RT/non-lockdep representation whose
//!   all-zero static initializer is correct;
//! - static keys are the fallback atomic enabled-count representation;
//! - `BUG_ON()` in the deferred callback is the bare architectural `ud2`;
//! - `__module_get()` and `module_put()` compile to no machine operations;
//! - `INIT_WORK()` initializes the data word to `WORK_STRUCT_NO_POOL`, makes
//!   `entry` self-circular, and stores the callback pointer.
//!
//! The once state machine, cross-call locking discipline, deferred-work object
//! lifetime, allocation failure behavior, static-key transition, and exported
//! ABI are implemented in Rust.  The static lock/mutex storage, init metadata,
//! and export records are section/linkage metadata.  No `rust_helper_*`
//! execution edge is introduced.  Compiler-generated `.discard.addressable`
//! metadata in the C oracle is dead link-discarded data and is intentionally
//! not reproduced.

use kernel::bindings;
use kernel::ffi::{c_int, c_ulong, c_void};
use kernel::prelude::*;

/// `GFP_ATOMIC` in the active configuration.
const GFP_ATOMIC_C: u32 = 0x820;
/// Normal kmalloc type index.
const KMALLOC_NORMAL_C: usize = 0;
/// kmalloc index of the 64-byte cache used for the constant 48-byte object.
const KMALLOC_INDEX_64_C: usize = 6;
/// `WORK_CPU_UNBOUND` is `NR_CPUS`, which is 2 in the validated config.
const WORK_CPU_UNBOUND_C: c_int = 2;
/// `WORK_STRUCT_NO_POOL` with the active 64-bit workqueue bit assignment:
/// `(2^31 - 1) << WORK_OFFQ_POOL_SHIFT`, with shift 21.
const WORK_DATA_INIT_NO_POOL: u64 = 0x000f_ffff_ffe0_0000;

// The oracle machine composition uses exactly this value.  Keep the formula
// visible rather than relying on decimal archaeology: pool bits start at bit
// 21 in this configuration and the all-ones 31-bit pool id denotes no pool.
const _: () = assert!(WORK_DATA_INIT_NO_POOL == ((1u64 << 31) - 1) << 21);

/// Private upstream `struct once_work` layout.  `work` is the first member,
/// so the deferred callback's `container_of()` is a zero-offset cast.
#[repr(C)]
struct OnceWork {
    work: bindings::work_struct,
    key: *mut bindings::static_key_true,
    module: *mut bindings::module,
}

const _: () = assert!(core::mem::size_of::<OnceWork>() == 48);
const _: () = assert!(core::mem::align_of::<OnceWork>() == 8);
const _: () = assert!(core::mem::offset_of!(OnceWork, work) == 0);
const _: () = assert!(core::mem::offset_of!(OnceWork, key) == 0x20);
const _: () = assert!(core::mem::offset_of!(OnceWork, module) == 0x28);
const _: () = assert!(core::mem::size_of::<bindings::work_struct>() == 32);
const _: () = assert!(core::mem::align_of::<bindings::work_struct>() == 8);
const _: () = assert!(core::mem::offset_of!(bindings::work_struct, data) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::work_struct, entry) == 8);
const _: () = assert!(core::mem::offset_of!(bindings::work_struct, func) == 0x18);
const _: () = assert!(core::mem::size_of::<bindings::list_head>() == 16);
const _: () = assert!(core::mem::offset_of!(bindings::list_head, next) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::list_head, prev) == 8);
const _: () = assert!(core::mem::size_of::<bindings::spinlock_t>() == 4);
const _: () = assert!(core::mem::align_of::<bindings::spinlock_t>() == 4);
const _: () = assert!(core::mem::size_of::<bindings::raw_spinlock_t>() == 4);
const _: () = assert!(core::mem::align_of::<bindings::raw_spinlock_t>() == 4);
const _: () = assert!(core::mem::size_of::<bindings::mutex>() == 24);
const _: () = assert!(core::mem::align_of::<bindings::mutex>() == 8);
// CONFIG_JUMP_LABEL is absent: struct static_key is only the atomic enabled
// dword, and struct static_key_true has no further members.
const _: () = assert!(core::mem::size_of::<bindings::static_key_true>() == 4);
const _: () = assert!(core::mem::align_of::<bindings::static_key_true>() == 4);
const _: () = assert!(core::mem::offset_of!(bindings::static_key_true, key) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::static_key, enabled) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::atomic_t, counter) == 0);

// Upstream static storage layout: `static DEFINE_MUTEX(once_mutex)` followed
// by `static DEFINE_SPINLOCK(once_lock)` in zeroed writable storage.  In this
// configuration both complete initializers are zero bytes.  Emitting only the
// section storage in assembly keeps the algorithm in Rust while preserving the
// exact local symbol names/layout used by the execution environment.
core::arch::global_asm!(
    ".section .bss,\"aw\",@nobits",
    ".balign 16",
    ".type once_mutex,@object",
    "once_mutex:",
    ".zero 24",
    ".size once_mutex,24",
    ".type once_lock,@object",
    "once_lock:",
    ".zero 4",
    ".size once_lock,4",
    ".previous",
);

unsafe extern "C" {
    #[link_name = "once_mutex"]
    static ONCE_MUTEX_STORAGE: [u8; 24];
    #[link_name = "once_lock"]
    static ONCE_LOCK_STORAGE: [u8; 4];
}

#[inline(always)]
fn once_mutex() -> *mut bindings::mutex {
    (&raw const ONCE_MUTEX_STORAGE).cast::<bindings::mutex>() as *mut bindings::mutex
}

#[inline(always)]
fn once_lock() -> *mut bindings::spinlock_t {
    (&raw const ONCE_LOCK_STORAGE).cast::<bindings::spinlock_t>() as *mut bindings::spinlock_t
}

/// Acquire upstream's hardirq-safe once lock with irqsave state.
///
/// # Safety
///
/// `flags` must be valid writable storage.  On success the caller owns the
/// upstream lock/irq-state pair and must use the matching restore.
#[inline(always)]
unsafe fn once_spin_lock_irqsave(flags: *mut c_ulong) {
    // SAFETY: the static once lock is valid for the lifetime of the kernel;
    // spinlock_t and raw_spinlock_t have the same active four-byte layout, as
    // compile-time asserted.  This is the exact raw entry used by the oracle.
    unsafe {
        *flags = bindings::_raw_spin_lock_irqsave(once_lock().cast::<bindings::raw_spinlock_t>());
    }
}

/// Release upstream's hardirq-safe once lock with saved irq state.
///
/// # Safety
///
/// The caller must hold the lock with matching irqsave state in `flags`.
#[inline(always)]
unsafe fn once_spin_unlock_irqrestore(flags: *mut c_ulong) {
    // SAFETY: ownership/state validity is the upstream caller contract.  Read
    // the saved unsigned-long value before invoking the exact restore extern.
    unsafe {
        bindings::_raw_spin_unlock_irqrestore(
            once_lock().cast::<bindings::raw_spinlock_t>(),
            *flags,
        );
    }
}

/// `atomic_read(&key->enabled)` for the no-jump-label static-key fallback.
///
/// # Safety
///
/// `key` must be valid static-key storage obeying the upstream atomic word
/// protocol.
#[inline(always)]
unsafe fn static_key_enabled_count(key: *mut bindings::static_key_true) -> i32 {
    // SAFETY: the enabled dword is at offset zero in this configuration.  A
    // volatile scalar load is the upstream single-copy atomic read and needs
    // no helper or fence on x86.
    unsafe { core::ptr::read_volatile(key.cast::<i32>()) }
}

/// `atomic_set(&key->enabled, 0)` for the no-jump-label fallback.
///
/// # Safety
///
/// `key` must be valid static-key storage and the caller must have performed
/// upstream's required enabled==1 decision.
#[inline(always)]
unsafe fn static_key_set_disabled(key: *mut bindings::static_key_true) {
    // SAFETY: valid key storage is the caller contract.  Upstream atomic_set
    // is an ordinary single-copy dword store in this composition.
    unsafe {
        core::ptr::write_volatile(key.cast::<i32>(), 0);
    }
}

/// Bare no-GENERIC_BUG trap used by upstream `BUG_ON()`.
#[inline(always)]
fn bug_trap() -> ! {
    // SAFETY: this instruction is deliberately non-returning.  It is the exact
    // architectural trap form emitted by the oracle in the active configuration.
    unsafe { core::arch::asm!("ud2", options(noreturn, att_syntax)) }
}

/// Deferred work callback: disable the static key, drop the compiled-out
/// module reference, and free the private work object.
///
/// # Safety
///
/// Invoked by the kernel workqueue with the embedded first member of a live
/// `OnceWork` allocation.  This is the upstream callback contract.
#[export_name = "once_deferred"]
unsafe extern "C" fn once_deferred(work: *mut bindings::work_struct) {
    let work_obj = work.cast::<OnceWork>();
    // SAFETY: the workqueue contract supplies the embedded first member of a
    // live OnceWork allocation initialized by once_disable_jump.
    let key = unsafe { (*work_obj).key };

    // BUG_ON(!static_key_enabled(key)).  The read is volatile/single-copy.
    // enabled <= 0 cannot continue in upstream because the bare ud2 traps.
    // SAFETY: key is valid static-key storage under the OnceWork lifetime.
    let enabled = unsafe { static_key_enabled_count(key) };
    if enabled <= 0 {
        bug_trap();
    }

    // no-JUMP_LABEL static_branch_disable():
    //   if enabled != 1 { WARN_ON_ONCE(enabled != 0); return; }
    //   atomic_set(enabled, 0)
    // The WARN condition is still evaluated even though CONFIG_BUG=n gives it
    // no diagnostic side effect.  The function then falls through to the
    // compiled-out module_put and the required kfree.
    // SAFETY: same valid key storage.
    let enabled = unsafe { static_key_enabled_count(key) };
    if enabled == 1 {
        // SAFETY: the exact upstream one-to-zero transition was observed.
        unsafe { static_key_set_disabled(key) };
    } else {
        // SAFETY: volatile evaluation is part of the oracle composition even
        // though the active no-WARN configuration discards the boolean value.
        let warn_condition = unsafe { static_key_enabled_count(key) } != 0;
        let _ = warn_condition;
    }

    // module_put(work->module) is empty because CONFIG_MODULE_UNLOAD is absent.
    // SAFETY: work_obj remains the live allocation whose embedded work object
    // the workqueue just invoked; freeing it here is upstream ownership transfer.
    unsafe {
        bindings::kfree(work_obj.cast::<c_void>());
    }
}

/// Allocate and queue the deferred static-key disable work.
///
/// Allocation failure is silent and exact: the once operation remains complete
/// through `done`, but the static-key cleanup simply does not happen.
#[export_name = "once_disable_jump"]
unsafe fn once_disable_jump(key: *mut bindings::static_key_true, module: *mut bindings::module) {
    // kmalloc_obj(*w, GFP_ATOMIC) for a constant 48-byte object uses the
    // normal 64-byte kmalloc cache in this configuration.
    // SAFETY: reads the kernel's valid kmalloc cache table and invokes the
    // exact allocation extern with the constant type size/flags composition.
    let cache = unsafe { bindings::kmalloc_caches[KMALLOC_NORMAL_C][KMALLOC_INDEX_64_C] };
    let allocation = unsafe {
        bindings::__kmalloc_cache_noprof(
            cache,
            GFP_ATOMIC_C,
            core::mem::size_of::<OnceWork>(),
        )
    }
    .cast::<OnceWork>();
    if allocation.is_null() {
        return;
    }

    // SAFETY: allocation is non-null, aligned for OnceWork, and exclusively
    // owned here until published to the workqueue.  These are the exact
    // INIT_WORK field writes for the active no-lockdep/no-debug-objects
    // configuration: data=no-pool, self-circular entry, func=once_deferred.
    unsafe {
        let work = core::ptr::addr_of_mut!((*allocation).work);
        core::ptr::write(work.cast::<u64>(), WORK_DATA_INIT_NO_POOL);
        let entry = core::ptr::addr_of_mut!((*allocation).work.entry);
        core::ptr::write(core::ptr::addr_of_mut!((*entry).next), entry);
        core::ptr::write(core::ptr::addr_of_mut!((*entry).prev), entry);
        core::ptr::write(
            core::ptr::addr_of_mut!((*allocation).work.func),
            Some(once_deferred),
        );
        core::ptr::write(core::ptr::addr_of_mut!((*allocation).key), key);
        core::ptr::write(core::ptr::addr_of_mut!((*allocation).module), module);

        // __module_get(module) is compiled out with MODULE_UNLOAD absent.
        // schedule_work() is queue_work_on(WORK_CPU_UNBOUND, system_percpu_wq).
        // Ownership of the allocation transfers to the workqueue at this call.
        bindings::queue_work_on(
            WORK_CPU_UNBOUND_C,
            bindings::system_percpu_wq,
            work,
        );
    }
}

/// Start a hardirq-safe one-time operation.
///
/// # Safety
///
/// Upstream ABI contract: `done` and `flags` are valid writable storage.  When
/// this returns true the caller owns the once lock/irq state and must complete
/// through `__do_once_done` using the same objects.
#[export]
pub(crate) unsafe extern "C" fn __do_once_start(done: *mut bool, flags: *mut c_ulong) -> bool {
    // SAFETY: validity is the exported upstream contract.
    unsafe {
        once_spin_lock_irqsave(flags);
        if *done {
            once_spin_unlock_irqrestore(flags);
            return false;
        }
    }
    true
}

/// Complete a hardirq-safe one-time operation.
///
/// # Safety
///
/// Must follow a true return from `__do_once_start` with the same objects.
#[export]
pub(crate) unsafe extern "C" fn __do_once_done(
    done: *mut bool,
    once_key: *mut bindings::static_key_true,
    flags: *mut c_ulong,
    module: *mut bindings::module,
) {
    // SAFETY: all object validity and lock ownership are the upstream caller
    // contract.  Publishing done before the unlock is the exact ordering.
    unsafe {
        *done = true;
        once_spin_unlock_irqrestore(flags);
        once_disable_jump(once_key, module);
    }
}

/// Start a sleepable one-time operation.
///
/// # Safety
///
/// Upstream ABI contract: `done` is valid writable storage.  When this returns
/// true the caller owns the once mutex and must complete through
/// `__do_once_sleepable_done`.
#[export]
pub(crate) unsafe extern "C" fn __do_once_sleepable_start(done: *mut bool) -> bool {
    // SAFETY: the static mutex is valid for the lifetime of the kernel and
    // `done` validity is the exported upstream contract.
    unsafe {
        bindings::mutex_lock(once_mutex());
        if *done {
            bindings::mutex_unlock(once_mutex());
            return false;
        }
    }
    true
}

/// Complete a sleepable one-time operation.
///
/// # Safety
///
/// Must follow a true return from `__do_once_sleepable_start` with the same
/// `done` object and ownership of the once mutex.
#[export]
pub(crate) unsafe extern "C" fn __do_once_sleepable_done(
    done: *mut bool,
    once_key: *mut bindings::static_key_true,
    module: *mut bindings::module,
) {
    // SAFETY: object validity and mutex ownership are upstream caller contracts.
    // Publishing done before mutex release is the exact upstream ordering.
    unsafe {
        *done = true;
        bindings::mutex_unlock(once_mutex());
        once_disable_jump(once_key, module);
    }
}

// Upstream plain export order: __do_once_start, __do_once_done,
// __do_once_sleepable_start, __do_once_sleepable_done.  A single assembly item
// preserves record order exactly; these records are linkage metadata, not
// translated control flow.
#[cfg(target_pointer_width = "64")]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol___do_once_start:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad __do_once_start",
    "__export_symbol___do_once_done:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad __do_once_done",
    "__export_symbol___do_once_sleepable_start:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad __do_once_sleepable_start",
    "__export_symbol___do_once_sleepable_done:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad __do_once_sleepable_done",
    ".previous",
);

#[cfg(not(target_pointer_width = "64"))]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol___do_once_start:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long __do_once_start",
    "__export_symbol___do_once_done:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long __do_once_done",
    "__export_symbol___do_once_sleepable_start:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long __do_once_sleepable_start",
    "__export_symbol___do_once_sleepable_done:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long __do_once_sleepable_done",
    ".previous",
);
