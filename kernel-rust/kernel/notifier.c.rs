// SPDX-License-Identifier: GPL-2.0-only

//! Rust implementation of kernel/notifier.c — notifier chain core.
//!
//! # Object-verified composition resolutions (batch 0218)
//!
//! - CONFIG_DEBUG_NOTIFIERS unset: the func_ptr_is_kernel_text guard in
//!   notifier_call_chain compiles out entirely.
//! - TRACEPOINTS unset: trace_notifier_register/unregister/run compile
//!   to zero — CREATE_TRACE_POINTS emits nothing for these events.
//! - CONFIG_BUG unset: WARN emissions are zero-byte; control flow intact.
//!   BUG() in srcu_init_notifier_head compiles to `ud2` even without
//!   CONFIG_BUG — object-verified (the js/ud2 sequence at 0x89b/0x8aa).
//! - rcu_read_lock/unlock: the banked preempt-disable/enable composition
//!   with asm `call preempt_schedule_thunk` conditional — exact x86 form
//!   object-verified in batch 0210/0211.
//! - spin_lock_irqsave/irqrestore: direct _raw_spin_lock_irqsave /
//!   _raw_spin_unlock_irqrestore extern calls — object-verified.
//! - rwsem down_read/up_read/down_write/up_write, mutex_lock/unlock,
//!   synchronize_rcu, __srcu_read_lock/unlock, synchronize_srcu,
//!   init_srcu_struct_generic, mutex_init_generic: extern consumption
//!   exactly as upstream inlines reduce.
//! - rcu_assign_pointer for non-constant values: smp_store_release =
//!   compiletime type assert + compiler barrier + WRITE_ONCE volatile
//!   store — x86 TSO means zero fence instructions.
//! - rcu_dereference_raw/rcu_access_pointer: volatile reads exactly
//!   (smp_read_barrier_depends empty on x86).
//! - system_state: extern global read — SYSTEM_BOOTING = 0.
//! - die_chain static: all-zero composition (__SPIN_LOCK_UNLOCKED is
//!   zero-init with DEBUG_SPINLOCK/LOCK_ALLOC unset — banked init-mm
//!   finding) — 16 bytes in .bss exactly (object-verified).
//! - NOKPROBE_SYMBOL: first-in-program emission — `_kbl_addr_<fn>` local
//!   8-byte objects in the `_kprobe_blacklist` section, one per marked
//!   function (3 total: notifier_call_chain, atomic_notifier_call_chain,
//!   notify_die — object-verified).
//! - notify_die is `notrace`: with no tracing configs the attribute
//!   residue is zero — plain function.

use kernel::bindings;
use kernel::ffi::{c_int, c_long, c_ulong, c_void};

const EEXIST: c_int = 17;
const EBUSY: c_int = 16;
const ENOENT: c_int = 2;
const NOTIFY_DONE: c_int = 0x0000;
const NOTIFY_STOP_MASK: c_int = 0x8000u32 as i32;
const SYSTEM_BOOTING: c_int = 0;

#[allow(improper_ctypes)]
unsafe extern "C" {
    fn _raw_spin_lock_irqsave(lock: *mut bindings::raw_spinlock_t) -> c_ulong;
    fn _raw_spin_unlock_irqrestore(lock: *mut bindings::raw_spinlock_t, flags: c_ulong);
    fn down_read(sem: *mut bindings::rw_semaphore);
    fn down_write(sem: *mut bindings::rw_semaphore);
    fn up_read(sem: *mut bindings::rw_semaphore);
    fn up_write(sem: *mut bindings::rw_semaphore);
    fn mutex_lock(lock: *mut bindings::mutex);
    fn mutex_unlock(lock: *mut bindings::mutex);
    fn mutex_init_generic(lock: *mut bindings::mutex);
    fn synchronize_rcu();
    fn synchronize_srcu(ssp: *mut bindings::srcu_struct);
    fn __srcu_read_lock(ssp: *mut bindings::srcu_struct) -> c_int;
    fn __srcu_read_unlock(ssp: *mut bindings::srcu_struct, idx: c_int);
    fn init_srcu_struct_generic(ssp: *mut bindings::srcu_struct) -> c_int;
    static system_state: c_int;
}

// ---------------------------------------------------------------------------
// preempt/rcu compositions — authoritative banked forms (vsprintf.c.rs)
// ---------------------------------------------------------------------------

/// compiler barrier — exact upstream barrier().
#[inline(always)]
fn barrier() {
    core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::SeqCst);
}

/// `preempt_count_inc` — exact per-cpu increment RMW.
#[inline(always)]
unsafe fn preempt_count_inc() {
    unsafe {
        core::arch::asm!(
            "addq $1, %gs:__preempt_count(%rip)",
            options(nostack, att_syntax),
        );
    }
}

/// `preempt_count_dec_and_test` — exact GEN_UNARY_RMWcc composition:
/// decq the per-cpu counter, capture the zero flag. Upstream's inverted
/// need-resched design makes zero mean "count zero AND resched needed".
#[inline(always)]
unsafe fn preempt_count_dec_and_test() -> bool {
    let zf: u8;
    unsafe {
        core::arch::asm!(
            "decq %gs:__preempt_count(%rip)",
            "setz {zf}",
            zf = out(reg_byte) zf,
            options(nostack, att_syntax),
        );
    }
    zf != 0
}

/// `preempt_disable` — exact.
#[inline(always)]
unsafe fn preempt_disable() {
    unsafe {
        preempt_count_inc();
        barrier();
    }
}

/// `preempt_enable` — exact CONFIG_PREEMPTION composition.
#[inline(always)]
unsafe fn preempt_enable() {
    unsafe {
        barrier();
        if preempt_count_dec_and_test() {
            // exact x86 composition: asm volatile("call
            // preempt_schedule_thunk" : ASM_CALL_CONSTRAINT) — a plain
            // extern-call to preempt_schedule is object-level divergent
            // (batch-0210 ground-truth find, corrected batch 0211).
            core::arch::asm!("call preempt_schedule_thunk", options(att_syntax));
        }
    }
}

/// `rcu_read_lock`/`rcu_read_unlock` — exact non-PREEMPT_RCU composition.
#[inline(always)]
unsafe fn rcu_read_lock() {
    unsafe { preempt_disable() }
}
#[inline(always)]
unsafe fn rcu_read_unlock() {
    unsafe {
        // CONFIG_RCU_STRICT_GRACE_PERIOD unset — no strict unlock call
        preempt_enable()
    }
}

// ---------------------------------------------------------------------------
// rcu pointer compositions — exact x86 forms
// ---------------------------------------------------------------------------

/// rcu_dereference_raw — volatile read; smp_read_barrier_depends is
/// empty on x86.
#[inline(always)]
unsafe fn rcu_dereference_raw<T>(p: *const *mut T) -> *mut T {
    unsafe { core::ptr::read_volatile(p) }
}

/// rcu_access_pointer — plain volatile read.
#[inline(always)]
unsafe fn rcu_access_pointer<T>(p: *const *mut T) -> *mut T {
    unsafe { core::ptr::read_volatile(p) }
}

/// rcu_assign_pointer — smp_store_release: compiler barrier + WRITE_ONCE
/// volatile store; zero fence instructions on x86.
#[inline(always)]
unsafe fn rcu_assign_pointer<T>(p: *mut *mut T, v: *mut T) {
    barrier();
    unsafe { core::ptr::write_volatile(p, v) };
}

// ---------------------------------------------------------------------------
// core chain machinery — upstream file-local
// ---------------------------------------------------------------------------

/// `notifier_chain_register` — upstream file-local. Priority-ordered
/// insertion with duplicate/unique-priority detection; publication via
/// rcu_assign_pointer exactly.
unsafe fn notifier_chain_register(
    nl: *mut *mut bindings::notifier_block,
    n: *mut bindings::notifier_block,
    unique_priority: bool,
) -> c_int {
    let mut nl = nl;
    // SAFETY: chain links valid per the notifier contract.
    unsafe {
        while !(*nl).is_null() {
            if *nl == n {
                // WARN compiles to zero bytes (CONFIG_BUG unset); the
                // branch and return survive exactly.
                return -EEXIST;
            }
            if (*n).priority > (**nl).priority {
                break;
            }
            if (*n).priority == (**nl).priority && unique_priority {
                return -EBUSY;
            }
            nl = core::ptr::addr_of_mut!((**nl).next);
        }
        (*n).next = *nl;
        rcu_assign_pointer(nl, n);
        // trace_notifier_register compiles out (TRACEPOINTS unset).
    }
    0
}

/// `notifier_chain_unregister` — upstream file-local.
unsafe fn notifier_chain_unregister(
    nl: *mut *mut bindings::notifier_block,
    n: *mut bindings::notifier_block,
) -> c_int {
    let mut nl = nl;
    // SAFETY: chain links valid per the notifier contract.
    unsafe {
        while !(*nl).is_null() {
            if *nl == n {
                rcu_assign_pointer(nl, (*n).next);
                // trace_notifier_unregister compiles out.
                return 0;
            }
            nl = core::ptr::addr_of_mut!((**nl).next);
        }
    }
    -ENOENT
}

/// `notifier_call_chain` — upstream file-local. RCU-protected traversal
/// with nr_to_call accounting and NOTIFY_STOP_MASK early exit.
/// — upstream file-local static (no export, internal linkage).
///
/// # Safety
///
/// Upstream contract: `nl` chain RCU-protected by the caller variant.
unsafe fn notifier_call_chain(
    nl: *mut *mut bindings::notifier_block,
    val: c_ulong,
    v: *mut c_void,
    nr_to_call: c_int,
    nr_calls: *mut c_int,
) -> c_int {
    let mut ret = NOTIFY_DONE;
    let mut nr_to_call = nr_to_call;

    // SAFETY: upstream traversal contract.
    unsafe {
        let mut nb = rcu_dereference_raw(nl as *const *mut bindings::notifier_block);

        while !nb.is_null() && nr_to_call != 0 {
            let next_nb = rcu_dereference_raw(core::ptr::addr_of!((*nb).next));

            // CONFIG_DEBUG_NOTIFIERS unset — validity guard compiles out.
            // trace_notifier_run compiles out.
            // Unconditional indirect call exactly — no NULL test
            // upstream (the batch-0212 object-level rule).
            let f: unsafe extern "C" fn(*mut bindings::notifier_block, c_ulong, *mut c_void) -> c_int =
                core::mem::transmute((*nb).notifier_call);
            ret = f(nb, val, v);

            if !nr_calls.is_null() {
                *nr_calls = (*nr_calls).wrapping_add(1);
            }

            if ret & NOTIFY_STOP_MASK != 0 {
                break;
            }
            nb = next_nb;
            nr_to_call = nr_to_call.wrapping_sub(1);
        }
    }
    ret
}

// NOKPROBE_SYMBOL(notifier_call_chain) — exact emission below.

/// `notifier_call_chain_robust` — upstream file-local.
unsafe fn notifier_call_chain_robust(
    nl: *mut *mut bindings::notifier_block,
    val_up: c_ulong,
    val_down: c_ulong,
    v: *mut c_void,
) -> c_int {
    let mut nr: c_int = 0;

    // SAFETY: upstream contract — chain unchanged between invocations.
    unsafe {
        let ret = notifier_call_chain(nl, val_up, v, -1, &mut nr);
        if ret & NOTIFY_STOP_MASK != 0 {
            notifier_call_chain(nl, val_down, v, nr.wrapping_sub(1), core::ptr::null_mut());
        }
        ret
    }
}

// ---------------------------------------------------------------------------
// atomic notifier chain — spinlock irqsave + RCU synchronization
// ---------------------------------------------------------------------------

/// `atomic_notifier_chain_register` — exact.
///
/// # Safety
///
/// `nh`/`n` valid per upstream contract.
#[no_mangle]
pub unsafe extern "C" fn atomic_notifier_chain_register(
    nh: *mut bindings::atomic_notifier_head,
    n: *mut bindings::notifier_block,
) -> c_int {
    // SAFETY: upstream locking contract; head at fixed offset in struct.
    unsafe {
        let flags = _raw_spin_lock_irqsave(core::ptr::addr_of_mut!((*nh).lock) as *mut bindings::raw_spinlock_t);
        let ret = notifier_chain_register(core::ptr::addr_of_mut!((*nh).head), n, false);
        _raw_spin_unlock_irqrestore(core::ptr::addr_of_mut!((*nh).lock) as *mut bindings::raw_spinlock_t, flags);
        ret
    }
}
kernel::export_c_symbol_gpl!(atomic_notifier_chain_register);

/// `atomic_notifier_chain_register_unique_prio` — exact.
///
/// # Safety
///
/// `nh`/`n` valid per upstream contract.
#[no_mangle]
pub unsafe extern "C" fn atomic_notifier_chain_register_unique_prio(
    nh: *mut bindings::atomic_notifier_head,
    n: *mut bindings::notifier_block,
) -> c_int {
    // SAFETY: upstream locking contract.
    unsafe {
        let flags = _raw_spin_lock_irqsave(core::ptr::addr_of_mut!((*nh).lock) as *mut bindings::raw_spinlock_t);
        let ret = notifier_chain_register(core::ptr::addr_of_mut!((*nh).head), n, true);
        _raw_spin_unlock_irqrestore(core::ptr::addr_of_mut!((*nh).lock) as *mut bindings::raw_spinlock_t, flags);
        ret
    }
}
kernel::export_c_symbol_gpl!(atomic_notifier_chain_register_unique_prio);

/// `atomic_notifier_chain_unregister` — exact; synchronize_rcu after
/// removal exactly.
///
/// # Safety
///
/// `nh`/`n` valid per upstream contract.
#[no_mangle]
pub unsafe extern "C" fn atomic_notifier_chain_unregister(
    nh: *mut bindings::atomic_notifier_head,
    n: *mut bindings::notifier_block,
) -> c_int {
    // SAFETY: upstream locking contract.
    unsafe {
        let flags = _raw_spin_lock_irqsave(core::ptr::addr_of_mut!((*nh).lock) as *mut bindings::raw_spinlock_t);
        let ret = notifier_chain_unregister(core::ptr::addr_of_mut!((*nh).head), n);
        _raw_spin_unlock_irqrestore(core::ptr::addr_of_mut!((*nh).lock) as *mut bindings::raw_spinlock_t, flags);
        synchronize_rcu();
        ret
    }
}
kernel::export_c_symbol_gpl!(atomic_notifier_chain_unregister);

/// `atomic_notifier_call_chain` — exact; rcu_read_lock preempt pair.
///
/// # Safety
///
/// `nh` valid; callable in atomic context per upstream contract.
#[no_mangle]
pub unsafe extern "C" fn atomic_notifier_call_chain(
    nh: *mut bindings::atomic_notifier_head,
    val: c_ulong,
    v: *mut c_void,
) -> c_int {
    // SAFETY: upstream contract.
    unsafe {
        rcu_read_lock();
        let ret = notifier_call_chain(core::ptr::addr_of_mut!((*nh).head), val, v, -1, core::ptr::null_mut());
        rcu_read_unlock();
        ret
    }
}
kernel::export_c_symbol_gpl!(atomic_notifier_call_chain);

// NOKPROBE_SYMBOL(atomic_notifier_call_chain) — exact emission below.

/// `atomic_notifier_call_chain_is_empty` — exact.
///
/// # Safety
///
/// `nh` valid per upstream contract.
#[no_mangle]
pub unsafe extern "C" fn atomic_notifier_call_chain_is_empty(
    nh: *mut bindings::atomic_notifier_head,
) -> bool {
    // SAFETY: volatile read exactly.
    unsafe { rcu_access_pointer(core::ptr::addr_of!((*nh).head) as *const *mut bindings::notifier_block).is_null() }
}

// ---------------------------------------------------------------------------
// blocking notifier chain — rwsem synchronization
// ---------------------------------------------------------------------------

/// `__blocking_notifier_chain_register` — upstream file-local; boot-time
/// rwsem bypass exactly.
unsafe fn __blocking_notifier_chain_register(
    nh: *mut bindings::blocking_notifier_head,
    n: *mut bindings::notifier_block,
    unique_priority: bool,
) -> c_int {
    // SAFETY: upstream contract.
    unsafe {
        if core::ptr::read_volatile(core::ptr::addr_of!(system_state)) == SYSTEM_BOOTING {
            return notifier_chain_register(core::ptr::addr_of_mut!((*nh).head), n, unique_priority);
        }

        down_write(core::ptr::addr_of_mut!((*nh).rwsem));
        let ret = notifier_chain_register(core::ptr::addr_of_mut!((*nh).head), n, unique_priority);
        up_write(core::ptr::addr_of_mut!((*nh).rwsem));
        ret
    }
}

/// `blocking_notifier_chain_register` — exact.
///
/// # Safety
///
/// `nh`/`n` valid; process context per upstream contract.
#[no_mangle]
pub unsafe extern "C" fn blocking_notifier_chain_register(
    nh: *mut bindings::blocking_notifier_head,
    n: *mut bindings::notifier_block,
) -> c_int {
    unsafe { __blocking_notifier_chain_register(nh, n, false) }
}
kernel::export_c_symbol_gpl!(blocking_notifier_chain_register);

/// `blocking_notifier_chain_register_unique_prio` — exact.
///
/// # Safety
///
/// `nh`/`n` valid; process context per upstream contract.
#[no_mangle]
pub unsafe extern "C" fn blocking_notifier_chain_register_unique_prio(
    nh: *mut bindings::blocking_notifier_head,
    n: *mut bindings::notifier_block,
) -> c_int {
    unsafe { __blocking_notifier_chain_register(nh, n, true) }
}
kernel::export_c_symbol_gpl!(blocking_notifier_chain_register_unique_prio);

/// `blocking_notifier_chain_unregister` — exact.
///
/// # Safety
///
/// `nh`/`n` valid; process context per upstream contract.
#[no_mangle]
pub unsafe extern "C" fn blocking_notifier_chain_unregister(
    nh: *mut bindings::blocking_notifier_head,
    n: *mut bindings::notifier_block,
) -> c_int {
    // SAFETY: upstream contract.
    unsafe {
        if core::ptr::read_volatile(core::ptr::addr_of!(system_state)) == SYSTEM_BOOTING {
            return notifier_chain_unregister(core::ptr::addr_of_mut!((*nh).head), n);
        }

        down_write(core::ptr::addr_of_mut!((*nh).rwsem));
        let ret = notifier_chain_unregister(core::ptr::addr_of_mut!((*nh).head), n);
        up_write(core::ptr::addr_of_mut!((*nh).rwsem));
        ret
    }
}
kernel::export_c_symbol_gpl!(blocking_notifier_chain_unregister);

/// `blocking_notifier_call_chain_robust` — exact; lockless precheck with
/// locked recheck exactly.
///
/// # Safety
///
/// `nh` valid; process context per upstream contract.
#[no_mangle]
pub unsafe extern "C" fn blocking_notifier_call_chain_robust(
    nh: *mut bindings::blocking_notifier_head,
    val_up: c_ulong,
    val_down: c_ulong,
    v: *mut c_void,
) -> c_int {
    let mut ret = NOTIFY_DONE;

    // SAFETY: upstream contract — racy precheck is upstream-intended.
    unsafe {
        if !rcu_access_pointer(core::ptr::addr_of!((*nh).head) as *const *mut bindings::notifier_block).is_null() {
            down_read(core::ptr::addr_of_mut!((*nh).rwsem));
            ret = notifier_call_chain_robust(core::ptr::addr_of_mut!((*nh).head), val_up, val_down, v);
            up_read(core::ptr::addr_of_mut!((*nh).rwsem));
        }
    }
    ret
}
kernel::export_c_symbol_gpl!(blocking_notifier_call_chain_robust);

/// `blocking_notifier_call_chain` — exact.
///
/// # Safety
///
/// `nh` valid; process context per upstream contract.
#[no_mangle]
pub unsafe extern "C" fn blocking_notifier_call_chain(
    nh: *mut bindings::blocking_notifier_head,
    val: c_ulong,
    v: *mut c_void,
) -> c_int {
    let mut ret = NOTIFY_DONE;

    // SAFETY: upstream contract — racy precheck is upstream-intended.
    unsafe {
        if !rcu_access_pointer(core::ptr::addr_of!((*nh).head) as *const *mut bindings::notifier_block).is_null() {
            down_read(core::ptr::addr_of_mut!((*nh).rwsem));
            ret = notifier_call_chain(core::ptr::addr_of_mut!((*nh).head), val, v, -1, core::ptr::null_mut());
            up_read(core::ptr::addr_of_mut!((*nh).rwsem));
        }
    }
    ret
}
kernel::export_c_symbol_gpl!(blocking_notifier_call_chain);

// ---------------------------------------------------------------------------
// raw notifier chain — caller-provided locking
// ---------------------------------------------------------------------------

/// `raw_notifier_chain_register` — exact.
///
/// # Safety
///
/// `nh`/`n` valid; caller provides locking per upstream contract.
#[no_mangle]
pub unsafe extern "C" fn raw_notifier_chain_register(
    nh: *mut bindings::raw_notifier_head,
    n: *mut bindings::notifier_block,
) -> c_int {
    unsafe { notifier_chain_register(core::ptr::addr_of_mut!((*nh).head), n, false) }
}
kernel::export_c_symbol_gpl!(raw_notifier_chain_register);

/// `raw_notifier_chain_unregister` — exact.
///
/// # Safety
///
/// `nh`/`n` valid; caller provides locking per upstream contract.
#[no_mangle]
pub unsafe extern "C" fn raw_notifier_chain_unregister(
    nh: *mut bindings::raw_notifier_head,
    n: *mut bindings::notifier_block,
) -> c_int {
    unsafe { notifier_chain_unregister(core::ptr::addr_of_mut!((*nh).head), n) }
}
kernel::export_c_symbol_gpl!(raw_notifier_chain_unregister);

/// `raw_notifier_call_chain_robust` — exact.
///
/// # Safety
///
/// `nh` valid; caller provides locking per upstream contract.
#[no_mangle]
pub unsafe extern "C" fn raw_notifier_call_chain_robust(
    nh: *mut bindings::raw_notifier_head,
    val_up: c_ulong,
    val_down: c_ulong,
    v: *mut c_void,
) -> c_int {
    unsafe { notifier_call_chain_robust(core::ptr::addr_of_mut!((*nh).head), val_up, val_down, v) }
}
kernel::export_c_symbol_gpl!(raw_notifier_call_chain_robust);

/// `raw_notifier_call_chain` — exact.
///
/// # Safety
///
/// `nh` valid; caller provides locking per upstream contract.
#[no_mangle]
pub unsafe extern "C" fn raw_notifier_call_chain(
    nh: *mut bindings::raw_notifier_head,
    val: c_ulong,
    v: *mut c_void,
) -> c_int {
    unsafe { notifier_call_chain(core::ptr::addr_of_mut!((*nh).head), val, v, -1, core::ptr::null_mut()) }
}
kernel::export_c_symbol_gpl!(raw_notifier_call_chain);

// ---------------------------------------------------------------------------
// srcu notifier chain — mutex registration, SRCU call-side
// ---------------------------------------------------------------------------

/// `srcu_notifier_chain_register` — exact; boot-time mutex bypass.
///
/// # Safety
///
/// `nh`/`n` valid; process context per upstream contract.
#[no_mangle]
pub unsafe extern "C" fn srcu_notifier_chain_register(
    nh: *mut bindings::srcu_notifier_head,
    n: *mut bindings::notifier_block,
) -> c_int {
    // SAFETY: upstream contract.
    unsafe {
        if core::ptr::read_volatile(core::ptr::addr_of!(system_state)) == SYSTEM_BOOTING {
            return notifier_chain_register(core::ptr::addr_of_mut!((*nh).head), n, false);
        }

        mutex_lock(core::ptr::addr_of_mut!((*nh).mutex));
        let ret = notifier_chain_register(core::ptr::addr_of_mut!((*nh).head), n, false);
        mutex_unlock(core::ptr::addr_of_mut!((*nh).mutex));
        ret
    }
}
kernel::export_c_symbol_gpl!(srcu_notifier_chain_register);

/// `srcu_notifier_chain_unregister` — exact; synchronize_srcu after
/// removal exactly.
///
/// # Safety
///
/// `nh`/`n` valid; process context per upstream contract.
#[no_mangle]
pub unsafe extern "C" fn srcu_notifier_chain_unregister(
    nh: *mut bindings::srcu_notifier_head,
    n: *mut bindings::notifier_block,
) -> c_int {
    // SAFETY: upstream contract.
    unsafe {
        if core::ptr::read_volatile(core::ptr::addr_of!(system_state)) == SYSTEM_BOOTING {
            return notifier_chain_unregister(core::ptr::addr_of_mut!((*nh).head), n);
        }

        mutex_lock(core::ptr::addr_of_mut!((*nh).mutex));
        let ret = notifier_chain_unregister(core::ptr::addr_of_mut!((*nh).head), n);
        mutex_unlock(core::ptr::addr_of_mut!((*nh).mutex));
        synchronize_srcu(core::ptr::addr_of_mut!((*nh).srcu));
        ret
    }
}
kernel::export_c_symbol_gpl!(srcu_notifier_chain_unregister);

/// `srcu_notifier_call_chain` — exact; srcu index lock/unlock pair.
///
/// # Safety
///
/// `nh` valid; process context per upstream contract.
#[no_mangle]
pub unsafe extern "C" fn srcu_notifier_call_chain(
    nh: *mut bindings::srcu_notifier_head,
    val: c_ulong,
    v: *mut c_void,
) -> c_int {
    // SAFETY: upstream contract.
    unsafe {
        let idx = __srcu_read_lock(core::ptr::addr_of_mut!((*nh).srcu));
        let ret = notifier_call_chain(core::ptr::addr_of_mut!((*nh).head), val, v, -1, core::ptr::null_mut());
        __srcu_read_unlock(core::ptr::addr_of_mut!((*nh).srcu), idx);
        ret
    }
}
kernel::export_c_symbol_gpl!(srcu_notifier_call_chain);

/// `srcu_init_notifier_head` — exact: mutex_init_generic then
/// init_srcu_struct_generic with the ud2 BUG on failure, then head NULL.
/// Field offsets object-verified: mutex at 0, srcu at 0x190, head at
/// 0x1b0 — the struct layout is bindgen-exact.
///
/// # Safety
///
/// `nh` must reference uninitialized-but-valid memory per upstream.
#[no_mangle]
pub unsafe extern "C" fn srcu_init_notifier_head(nh: *mut bindings::srcu_notifier_head) {
    // SAFETY: upstream contract.
    unsafe {
        mutex_init_generic(core::ptr::addr_of_mut!((*nh).mutex));
        if init_srcu_struct_generic(core::ptr::addr_of_mut!((*nh).srcu)) < 0 {
            // BUG() — ud2 exactly (object-verified: survives even without
            // CONFIG_BUG). Unreachable in practice.
            core::arch::asm!("ud2", options(noreturn, nostack, att_syntax));
        }
        (*nh).head = core::ptr::null_mut();
    }
}
kernel::export_c_symbol_gpl!(srcu_init_notifier_head);

// ---------------------------------------------------------------------------
// die chain — static ATOMIC_NOTIFIER_HEAD, all-zero .bss composition
// ---------------------------------------------------------------------------

/// `die_chain` — upstream file-local static. ATOMIC_NOTIFIER_INIT is an
/// all-zero composition in this config (__SPIN_LOCK_UNLOCKED zero-init
/// with DEBUG_SPINLOCK/LOCK_ALLOC unset — banked init-mm finding);
/// 16 bytes in .bss exactly as object-verified.
static mut DIE_CHAIN: bindings::atomic_notifier_head = unsafe { core::mem::zeroed() };

/// `notify_die` — exact; RCU_LOCKDEP_WARN compiles out (lockdep off).
///
/// # Safety
///
/// Upstream die-notifier contract.
#[no_mangle]
pub unsafe extern "C" fn notify_die(
    val: c_int,
    str_: *const core::ffi::c_char,
    regs: *mut bindings::pt_regs,
    err: c_long,
    trap: c_int,
    sig: c_int,
) -> c_int {
    let mut args: bindings::die_args = unsafe { core::mem::zeroed() };
    args.regs = regs;
    args.str_ = str_ as *const u8;
    args.err = err;
    args.trapnr = trap;
    args.signr = sig;

    // SAFETY: static chain valid after zero-init (empty chain).
    unsafe {
        atomic_notifier_call_chain(core::ptr::addr_of_mut!(DIE_CHAIN), val as c_ulong, core::ptr::addr_of_mut!(args) as *mut c_void)
    }
}

// NOKPROBE_SYMBOL(notify_die) — exact emission below.

/// `register_die_notifier` — exact.
///
/// # Safety
///
/// `nb` valid per upstream contract.
#[no_mangle]
pub unsafe extern "C" fn register_die_notifier(nb: *mut bindings::notifier_block) -> c_int {
    // SAFETY: static chain valid.
    unsafe { atomic_notifier_chain_register(core::ptr::addr_of_mut!(DIE_CHAIN), nb) }
}
kernel::export_c_symbol_gpl!(register_die_notifier);

/// `unregister_die_notifier` — exact.
///
/// # Safety
///
/// `nb` valid per upstream contract.
#[no_mangle]
pub unsafe extern "C" fn unregister_die_notifier(nb: *mut bindings::notifier_block) -> c_int {
    // SAFETY: static chain valid.
    unsafe { atomic_notifier_chain_unregister(core::ptr::addr_of_mut!(DIE_CHAIN), nb) }
}
kernel::export_c_symbol_gpl!(unregister_die_notifier);

// ---------------------------------------------------------------------------
// NOKPROBE_SYMBOL emission — exact upstream shape: local 8-byte objects in
// the _kprobe_blacklist section ("aw" flags), one per marked function,
// no .globl so symbols stay local exactly as upstream's static objects.
// notifier_call_chain is internal-linkage; the label references force
// emission exactly like upstream's __used statics.
// ---------------------------------------------------------------------------
core::arch::global_asm!(
    ".pushsection _kprobe_blacklist,\"aw\"",
    "_kbl_addr_notifier_call_chain:",
    ".quad {ncc}",
    "_kbl_addr_atomic_notifier_call_chain:",
    ".quad atomic_notifier_call_chain",
    "_kbl_addr_notify_die:",
    ".quad notify_die",
    ".popsection",
    ncc = sym notifier_call_chain,
);
