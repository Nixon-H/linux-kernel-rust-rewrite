// SPDX-License-Identifier: GPL-2.0-only

//! Pure-Rust migration of `lib/percpu-refcount.c`.
//!
//! Implements the complete percpu refcount machinery: initialization, exit, atomic/percpu
//! mode switching with RCU-callback count collection, kill/confirm/resurrect lifecycle, and
//! the exact internal copies of the header-inline fast-path semantics (`__ref_is_percpu`,
//! get/put/tryget/is_dying) that this file uses. Primitive-only helpers expose percpu
//! allocation/pointer resolution, atomic-long operations, ordering primitives, waitqueue
//! primitives, and exact diagnostic operations. They implement no refcount logic. There is
//! no C implementation fallback, no C export shim, and no module metadata.
//!
//! Documented implementation-strategy differences required by Rust:
//!
//! 1. `DECLARE_WAIT_QUEUE_HEAD(percpu_ref_switch_waitq)` cannot be statically
//!    self-referential in Rust. The waitqueue head static storage starts zeroed and its list
//!    head is initialized exactly once inside the first `percpu_ref_init` call, serialized by
//!    `percpu_ref_switch_lock` (double-checked). Every wait usage requires a previously
//!    initialized ref, so initialization strictly happens-before any use; behavior is
//!    equivalent for all defined call sequences.
//! 2. Static lock/waitqueue storage is zero-initialized, which is the complete representation
//!    only in configurations without CONFIG_DEBUG_SPINLOCK, CONFIG_PREEMPT_RT, and lockdep.
//!    The validation configuration satisfies this; other configurations require separate
//!    validation, exactly as documented for `lib/once.c.rs`.
//! 3. `pr_debug`/`pr_err` diagnostic strings originate from helper-relative locations rather
//!    than `percpu_ref_switch_to_atomic_rcu` itself. Diagnostic output only; no logic change.

use kernel::bindings;
use kernel::ffi::{c_int, c_long, c_ulong, c_void};
use kernel::prelude::*;

// Exact upstream constants from include/linux/percpu-refcount.h and lib/percpu-refcount.c.
const __PERCPU_REF_ATOMIC: c_ulong = 1;
const __PERCPU_REF_DEAD: c_ulong = 1 << 1;
const __PERCPU_REF_ATOMIC_DEAD: c_ulong = __PERCPU_REF_ATOMIC | __PERCPU_REF_DEAD;
const __PERCPU_REF_FLAG_BITS: c_ulong = 2;

const PERCPU_REF_INIT_ATOMIC: u32 = 1;
const PERCPU_REF_INIT_DEAD: u32 = 1 << 1;
const PERCPU_REF_ALLOW_REINIT: u32 = 1 << 2;

// Upstream `PERCPU_COUNT_BIAS = (1LU << (BITS_PER_LONG - 1))`.
#[cfg(CONFIG_64BIT)]
const PERCPU_COUNT_BIAS: c_ulong = 1usize << 63;
#[cfg(not(CONFIG_64BIT))]
const PERCPU_COUNT_BIAS: c_ulong = 1usize << 31;

const TASK_UNINTERRUPTIBLE: c_int = 2;

// The validated configuration has neither CONFIG_DEBUG_SPINLOCK nor CONFIG_PREEMPT_RT nor
// lockdep; zero is the complete unlocked representation, exactly as in `lib/once.c.rs`.
// Other configurations require separate validation.
#[cfg(not(any(CONFIG_DEBUG_SPINLOCK, CONFIG_PREEMPT_RT)))]
static mut PERCPU_REF_SWITCH_LOCK: bindings::spinlock_t =
    bindings::spinlock {
        _bindgen_opaque_blob: 0,
    };

// Static waitqueue head storage; the list head is self-linked once by `ensure_statics_init`.
#[cfg(not(any(CONFIG_DEBUG_SPINLOCK, CONFIG_PREEMPT_RT)))]
static mut PERCPU_REF_SWITCH_WAITQ: bindings::wait_queue_head =
    bindings::wait_queue_head {
        lock: bindings::spinlock {
            _bindgen_opaque_blob: 0,
        },
        head: bindings::list_head {
            next: core::ptr::null_mut(),
            prev: core::ptr::null_mut(),
        },
    };

static mut WAITQ_INIT_DONE: bool = false;

// Static underflow diagnostic counter, upstream `static atomic_t underflows`.
static mut UNDERFLOWS: bindings::atomic_t = bindings::atomic_t { counter: 0 };

#[inline(always)]
fn switch_lock() -> *mut bindings::spinlock_t {
    core::ptr::addr_of_mut!(PERCPU_REF_SWITCH_LOCK)
}

#[inline(always)]
fn switch_waitq() -> *mut bindings::wait_queue_head {
    core::ptr::addr_of_mut!(PERCPU_REF_SWITCH_WAITQ)
}

/// One-time waitqueue-head initialization, documented at the file header.
///
/// # Safety
///
/// Idempotent; the inner check is serialized by `percpu_ref_switch_lock`.
unsafe fn ensure_statics_init() {
    // SAFETY: once set, the flag never clears and initialization is idempotent.
    if unsafe { core::ptr::read_volatile(core::ptr::addr_of!(WAITQ_INIT_DONE)) } {
        return;
    }
    // SAFETY: the static lock is valid zero-initialized storage in this configuration.
    let flags = unsafe { bindings::spin_lock_irqsave(switch_lock()) };
    // SAFETY: serialized by the held lock.
    unsafe {
        if !WAITQ_INIT_DONE {
            let wq = switch_waitq();
            let head = core::ptr::addr_of_mut!((*wq).head);
            (*head).next = head;
            (*head).prev = head;
            WAITQ_INIT_DONE = true;
        }
        bindings::spin_unlock_irqrestore(switch_lock(), flags);
    }
}

/// Upstream `percpu_count_ptr()` helper: mask the flag bits off the packed pointer.
///
/// # Safety
///
/// `ref` must be valid.
#[inline]
unsafe fn percpu_count_ptr(ref_: *mut bindings::percpu_ref) -> c_ulong {
    // SAFETY: forwarded from upstream.
    unsafe { (*ref_).percpu_count_ptr & !__PERCPU_REF_ATOMIC_DEAD }
}

/// Exact internal copy of the upstream header inline `__ref_is_percpu()`.
///
/// Returns the percpu counter pointer (flags masked) when the ref is in percpu mode.
///
/// # Safety
///
/// `ref` must be valid between init and exit, exactly as upstream.
#[inline]
unsafe fn ref_is_percpu(
    ref_: *mut bindings::percpu_ref,
    percpu_countp: *mut c_ulong,
) -> bool {
    // SAFETY: READ_ONCE dependency ordering pairs with smp_store_release in
    // __percpu_ref_switch_to_percpu, exactly as documented in the upstream header.
    let percpu_ptr = unsafe {
        bindings::pcpu_read_once_ul(core::ptr::addr_of!((*ref_).percpu_count_ptr))
    };
    if percpu_ptr & __PERCPU_REF_ATOMIC_DEAD != 0 {
        return false;
    }
    // SAFETY: single-word out-parameter write, exactly as upstream.
    unsafe { *percpu_countp = percpu_ptr };
    true
}

/// Exact internal copy of upstream header inline `percpu_ref_is_dying()`.
///
/// # Safety
///
/// `ref` must be valid.
#[inline]
unsafe fn percpu_ref_is_dying(ref_: *mut bindings::percpu_ref) -> bool {
    // SAFETY: plain flag test, exactly as upstream.
    unsafe { (*ref_).percpu_count_ptr & __PERCPU_REF_DEAD != 0 }
}

/// Exact internal copy of upstream header inline `percpu_ref_get_many()` semantics.
///
/// # Safety
///
/// `ref` must be between init and exit.
#[inline]
unsafe fn percpu_ref_get_many(ref_: *mut bindings::percpu_ref, nr: c_ulong) {
    let mut percpu_count: c_ulong = 0;
    // SAFETY: rcu-protected fast path exactly as upstream.
    unsafe {
        bindings::rcu_read_lock();
        if ref_is_percpu(ref_, core::ptr::addr_of_mut!(percpu_count)) {
            bindings::pcpu_this_cpu_add_ul(percpu_count as *mut c_ulong, nr);
        } else {
            bindings::pcpu_atomic_long_add(
                nr as c_long,
                core::ptr::addr_of_mut!((*(*ref_).data).count),
            );
        }
        bindings::rcu_read_unlock();
    }
}

/// Exact internal copy of upstream header inline `percpu_ref_get()`.
///
/// # Safety
///
/// `ref` must be between init and exit.
#[inline]
unsafe fn percpu_ref_get(ref_: *mut bindings::percpu_ref) {
    // SAFETY: forwarded.
    unsafe { percpu_ref_get_many(ref_, 1) };
}

/// Exact internal copy of upstream header inline `percpu_ref_put_many()` semantics.
///
/// # Safety
///
/// `ref` must be between init and exit; the caller owns the references being dropped.
#[inline]
unsafe fn percpu_ref_put_many(ref_: *mut bindings::percpu_ref, nr: c_ulong) {
    let mut percpu_count: c_ulong = 0;
    // SAFETY: rcu-protected fast path exactly as upstream.
    unsafe {
        bindings::rcu_read_lock();
        if ref_is_percpu(ref_, core::ptr::addr_of_mut!(percpu_count)) {
            bindings::pcpu_this_cpu_sub_ul(percpu_count as *mut c_ulong, nr);
        } else if bindings::pcpu_atomic_long_sub_and_test(
            nr as c_long,
            core::ptr::addr_of_mut!((*(*ref_).data).count),
        ) {
            if let Some(release) = (*(*ref_).data).release {
                release(ref_);
            }
        }
        bindings::rcu_read_unlock();
    }
}

/// Exact internal copy of upstream header inline `percpu_ref_put()`.
///
/// # Safety
///
/// `ref` must be between init and exit.
#[inline]
unsafe fn percpu_ref_put(ref_: *mut bindings::percpu_ref) {
    // SAFETY: forwarded.
    unsafe { percpu_ref_put_many(ref_, 1) };
}

/// Initialize a percpu refcount.
///
/// # Safety
///
/// `ref` must be valid writable storage for `struct percpu_ref`; `release` must obey the
/// upstream callback contract (may be invoked from RCU callback context and must not sleep).
#[no_mangle]
pub unsafe extern "C" fn percpu_ref_init(
    ref_: *mut bindings::percpu_ref,
    release: bindings::percpu_ref_func_t,
    flags: u32,
    gfp: bindings::gfp_t,
) -> c_int {
    // Upstream: max_t(size_t, 1 << __PERCPU_REF_FLAG_BITS, __alignof__(unsigned long)).
    let align = (1usize << __PERCPU_REF_FLAG_BITS).max(core::mem::align_of::<c_ulong>());
    let mut start_count: c_ulong = 0;

    // One-time waitqueue static initialization; see the file-header documentation. This is
    // the only externally visible ordering addition and it strictly precedes any wait use.
    unsafe { ensure_statics_init() };

    // SAFETY: primitive percpu allocation with exact upstream size/alignment/gfp.
    let pcpu = unsafe { bindings::pcpu_alloc_percpu_gfp(core::mem::size_of::<c_ulong>(), align, gfp) };
    // SAFETY: `ref` validity is the caller contract; store exactly as upstream.
    unsafe { (*ref_).percpu_count_ptr = pcpu as c_ulong };
    if pcpu.is_null() {
        return -(bindings::ENOMEM as c_int);
    }

    // SAFETY: primitive zeroed allocation of the exact upstream object size.
    let data = unsafe {
        bindings::kzalloc(core::mem::size_of::<bindings::percpu_ref_data>(), gfp)
            .cast::<bindings::percpu_ref_data>()
    };
    if data.is_null() {
        // SAFETY: exact upstream failure path: free the percpu allocation, clear the pointer.
        unsafe {
            bindings::free_percpu(pcpu);
            (*ref_).percpu_count_ptr = 0;
        }
        return -(bindings::ENOMEM as c_int);
    }

    // SAFETY: `data` is valid zeroed storage; bitfield accessors are bindgen-generated.
    unsafe {
        (*data).set_force_atomic(flags & PERCPU_REF_INIT_ATOMIC != 0);
        (*data).set_allow_reinit(flags & PERCPU_REF_ALLOW_REINIT != 0);

        if flags & (PERCPU_REF_INIT_ATOMIC | PERCPU_REF_INIT_DEAD) != 0 {
            (*ref_).percpu_count_ptr |= __PERCPU_REF_ATOMIC;
            (*data).set_allow_reinit(true);
        } else {
            start_count = start_count.wrapping_add(PERCPU_COUNT_BIAS);
        }

        if flags & PERCPU_REF_INIT_DEAD != 0 {
            (*ref_).percpu_count_ptr |= __PERCPU_REF_DEAD;
        } else {
            start_count = start_count.wrapping_add(1);
        }

        bindings::pcpu_atomic_long_set(
            core::ptr::addr_of_mut!((*data).count),
            start_count as c_long,
        );

        (*data).release = release;
        (*data).confirm_switch = None;
        (*data).ref_ = ref_;
        (*ref_).data = data;
    }
    0
}

kernel::export_c_symbol_gpl!(percpu_ref_init);

/// Upstream internal `__percpu_ref_exit()`.
///
/// # Safety
///
/// `ref` must be valid.
unsafe fn __percpu_ref_exit(ref_: *mut bindings::percpu_ref) {
    // SAFETY: forwarded.
    let percpu_count = unsafe { percpu_count_ptr(ref_) };
    if percpu_count != 0 {
        // SAFETY: warn if switching is still in progress, exactly as upstream, then free.
        unsafe {
            bindings::pcpu_warn_on_once(
                !(*ref_).data.is_null() && (*(*ref_).data).confirm_switch.is_some(),
            );
            bindings::free_percpu(percpu_count as *mut c_void);
            (*ref_).percpu_count_ptr = __PERCPU_REF_ATOMIC_DEAD;
        }
    }
}

/// Undo `percpu_ref_init`.
///
/// # Safety
///
/// The caller must ensure `ref` is no longer in active use, exactly as upstream.
#[no_mangle]
pub unsafe extern "C" fn percpu_ref_exit(ref_: *mut bindings::percpu_ref) {
    // SAFETY: forwarded from upstream caller contract.
    unsafe {
        let data = (*ref_).data;
        __percpu_ref_exit(ref_);
        if data.is_null() {
            return;
        }

        let flags = bindings::spin_lock_irqsave(switch_lock());
        (*ref_).percpu_count_ptr |= (bindings::pcpu_atomic_long_read(
            core::ptr::addr_of_mut!((*data).count),
        ) as c_ulong)
            << __PERCPU_REF_FLAG_BITS;
        (*ref_).data = core::ptr::null_mut();
        bindings::spin_unlock_irqrestore(switch_lock(), flags);

        bindings::kfree(data.cast::<c_void>());
    }
}

kernel::export_c_symbol_gpl!(percpu_ref_exit);

/// Offset-based container_of for `struct percpu_ref_data` member `rcu`.
///
/// # Safety
///
/// `rcu` must point at the embedded `rcu` member of a valid `percpu_ref_data`.
#[inline]
unsafe fn data_from_rcu(rcu: *mut bindings::callback_head) -> *mut bindings::percpu_ref_data {
    let off = core::mem::offset_of!(bindings::percpu_ref_data, rcu);
    (rcu as *mut u8).wrapping_sub(off).cast::<bindings::percpu_ref_data>()
}

/// Upstream `percpu_ref_call_confirm_rcu` RCU callback.
///
/// # Safety
///
/// Invoked by the RCU core with the embedded head of a valid `percpu_ref_data`.
unsafe extern "C" fn percpu_ref_call_confirm_rcu(rcu: *mut bindings::callback_head) {
    // SAFETY: RCU callback contract.
    unsafe {
        let data = data_from_rcu(rcu);
        let ref_ = (*data).ref_;

        if let Some(confirm) = (*data).confirm_switch {
            confirm(ref_);
        }
        (*data).confirm_switch = None;
        bindings::pcpu_wake_up_all(switch_waitq());

        if !(*data).allow_reinit() {
            __percpu_ref_exit(ref_);
        }

        // Drop the reference taken in __percpu_ref_switch_to_atomic().
        percpu_ref_put(ref_);
    }
}

/// Upstream `percpu_ref_switch_to_atomic_rcu` RCU callback.
///
/// # Safety
///
/// Invoked by the RCU core with the embedded head of a valid `percpu_ref_data`.
unsafe extern "C" fn percpu_ref_switch_to_atomic_rcu(rcu: *mut bindings::callback_head) {
    // SAFETY: RCU callback contract.
    unsafe {
        let data = data_from_rcu(rcu);
        let ref_ = (*data).ref_;
        let percpu_count = percpu_count_ptr(ref_);
        let mut count: c_ulong = 0;

        let nr_cpus = core::ptr::read_volatile(core::ptr::addr_of!(bindings::nr_cpu_ids));
        for cpu in 0..nr_cpus {
            if bindings::pcpu_cpu_possible(cpu) {
                let p = bindings::pcpu_per_cpu_ptr_ul(percpu_count as *mut c_ulong, cpu);
                count = count.wrapping_add(core::ptr::read_volatile(p));
            }
        }

        bindings::pcpu_pr_debug_counts(
            bindings::pcpu_atomic_long_read(core::ptr::addr_of_mut!((*data).count))
                as c_ulong,
            count,
        );

        // Exact upstream arithmetic: (long)count - PERCPU_COUNT_BIAS is computed modulo
        // 2^BITS in unsigned arithmetic by C's usual conversions; wrapping ops reproduce the
        // exact bit pattern passed to atomic_long_add.
        let delta = count.wrapping_sub(PERCPU_COUNT_BIAS);
        bindings::pcpu_atomic_long_add(
            delta as c_long,
            core::ptr::addr_of_mut!((*data).count),
        );

        let after = bindings::pcpu_atomic_long_read(core::ptr::addr_of_mut!((*data).count));
        let release_ptr = match (*data).release {
            Some(f) => f as *const c_void,
            None => core::ptr::null(),
        };
        if bindings::pcpu_warn_once_le_zero(after <= 0, release_ptr, after)
            && bindings::pcpu_atomic_inc_return(core::ptr::addr_of_mut!(UNDERFLOWS)) < 4
        {
            bindings::pcpu_pr_err_underflow();
            bindings::mem_dump_obj(data.cast::<c_void>());
        }

        // Upstream tail-calls the confirmation step.
        percpu_ref_call_confirm_rcu(rcu);
    }
}

/// Upstream no-op confirmation callback.
///
/// # Safety
///
/// Never dereferences its argument, exactly as upstream.
unsafe extern "C" fn percpu_ref_noop_confirm_switch(_ref: *mut bindings::percpu_ref) {}

/// Upstream internal `__percpu_ref_switch_to_atomic()`.
///
/// # Safety
///
/// `ref` must be valid and the caller must hold `percpu_ref_switch_lock` where upstream does.
unsafe fn __percpu_ref_switch_to_atomic(
    ref_: *mut bindings::percpu_ref,
    confirm_switch: bindings::percpu_ref_func_t,
) {
    // SAFETY: forwarded.
    unsafe {
        if (*ref_).percpu_count_ptr & __PERCPU_REF_ATOMIC != 0 {
            if let Some(confirm) = confirm_switch {
                confirm(ref_);
            }
            return;
        }

        // Switching from percpu to atomic mode.
        (*ref_).percpu_count_ptr |= __PERCPU_REF_ATOMIC;

        (*(*ref_).data).confirm_switch =
            if confirm_switch.is_some() {
                confirm_switch
            } else {
                Some(percpu_ref_noop_confirm_switch)
            };

        percpu_ref_get(ref_);
        bindings::pcpu_call_rcu_hurry(
            core::ptr::addr_of_mut!((*(*ref_).data).rcu),
            Some(percpu_ref_switch_to_atomic_rcu),
        );
    }
}

/// Upstream internal `__percpu_ref_switch_to_percpu()`.
///
/// # Safety
///
/// `ref` must be valid and the switch lock must be held, exactly as upstream.
unsafe fn __percpu_ref_switch_to_percpu(ref_: *mut bindings::percpu_ref) {
    // SAFETY: forwarded.
    unsafe {
        let percpu_count = percpu_count_ptr(ref_);
        bindings::pcpu_bug_on(percpu_count == 0);

        if (*ref_).percpu_count_ptr & __PERCPU_REF_ATOMIC == 0 {
            return;
        }

        if bindings::pcpu_warn_on_once(!(*(*ref_).data).allow_reinit()) {
            return;
        }

        // Same unsigned wrapping arithmetic as upstream's atomic_long_add(PERCPU_COUNT_BIAS).
        bindings::pcpu_atomic_long_add(
            PERCPU_COUNT_BIAS as c_long,
            core::ptr::addr_of_mut!((*(*ref_).data).count),
        );

        let nr_cpus = core::ptr::read_volatile(core::ptr::addr_of!(bindings::nr_cpu_ids));
        for cpu in 0..nr_cpus {
            if bindings::pcpu_cpu_possible(cpu) {
                let p = bindings::pcpu_per_cpu_ptr_ul(percpu_count as *mut c_ulong, cpu);
                core::ptr::write_volatile(p, 0);
            }
        }

        bindings::pcpu_smp_store_release_ul(
            core::ptr::addr_of_mut!((*ref_).percpu_count_ptr),
            (*ref_).percpu_count_ptr & !__PERCPU_REF_ATOMIC,
        );
    }
}

/// Exact replication of upstream `wait_event_lock_irq(waitq, !data->confirm_switch, lock)`
/// with `TASK_UNINTERRUPTIBLE` state: the interruptible-only branch is compile-time dead in
/// upstream and deliberately absent here.
///
/// # Safety
///
/// Must be called with `lock` held; the lock is released/reacquired around sleep exactly as
/// upstream.
unsafe fn wait_confirm_switch_done(
    data: *mut bindings::percpu_ref_data,
    lock: *mut bindings::spinlock_t,
) {
    // SAFETY: forwarded; `data` outlives the wait because the caller holds the initial
    // reference/context exactly as upstream.
    unsafe {
        if (*data).confirm_switch.is_none() {
            return;
        }

        let mut wq_entry: bindings::wait_queue_entry = core::mem::zeroed();
        bindings::pcpu_init_wait_entry(core::ptr::addr_of_mut!(wq_entry), 0);
        loop {
            bindings::pcpu_prepare_to_wait_event(
                switch_waitq(),
                core::ptr::addr_of_mut!(wq_entry),
                TASK_UNINTERRUPTIBLE,
            );
            if (*data).confirm_switch.is_none() {
                break;
            }

            bindings::pcpu_spin_unlock_irq(lock);
            bindings::schedule();
            bindings::pcpu_spin_lock_irq(lock);

            if (*data).confirm_switch.is_none() {
                break;
            }
        }
        bindings::pcpu_finish_wait(switch_waitq(), core::ptr::addr_of_mut!(wq_entry));
    }
}

/// Upstream internal `__percpu_ref_switch_mode()`.
///
/// # Safety
///
/// `ref` must be valid and the switch lock must be held.
unsafe fn __percpu_ref_switch_mode(
    ref_: *mut bindings::percpu_ref,
    confirm_switch: bindings::percpu_ref_func_t,
    lock: *mut bindings::spinlock_t,
) {
    // SAFETY: forwarded.
    unsafe {
        let data = (*ref_).data;
        bindings::spin_assert_is_held(switch_lock());

        wait_confirm_switch_done(data, lock);

        if (*data).force_atomic() || percpu_ref_is_dying(ref_) {
            __percpu_ref_switch_to_atomic(ref_, confirm_switch);
        } else {
            __percpu_ref_switch_to_percpu(ref_);
        }
    }
}

/// Switch a percpu_ref to atomic mode.
///
/// # Safety
///
/// `ref` must be valid; see upstream contract. May block if switching is in progress.
#[no_mangle]
pub unsafe extern "C" fn percpu_ref_switch_to_atomic(
    ref_: *mut bindings::percpu_ref,
    confirm_switch: bindings::percpu_ref_func_t,
) {
    // SAFETY: forwarded.
    unsafe {
        let flags = bindings::spin_lock_irqsave(switch_lock());
        (*(*ref_).data).set_force_atomic(true);
        __percpu_ref_switch_mode(ref_, confirm_switch, switch_lock());
        bindings::spin_unlock_irqrestore(switch_lock(), flags);
    }
}

kernel::export_c_symbol_gpl!(percpu_ref_switch_to_atomic);

/// Switch a percpu_ref to atomic mode and wait for completion.
///
/// # Safety
///
/// `ref` must be valid; caller must ensure no other thread switches back to percpu mode.
#[no_mangle]
pub unsafe extern "C" fn percpu_ref_switch_to_atomic_sync(ref_: *mut bindings::percpu_ref) {
    // SAFETY: forwarded.
    unsafe {
        percpu_ref_switch_to_atomic(ref_, None);

        // Exact upstream `wait_event(waitq, !ref->data->confirm_switch)` replication:
        // might_sleep, fast-path condition check, then the uninterruptible wait loop.
        bindings::pcpu_might_sleep();
        if (*(*ref_).data).confirm_switch.is_some() {
            let mut wq_entry: bindings::wait_queue_entry = core::mem::zeroed();
            bindings::pcpu_init_wait_entry(core::ptr::addr_of_mut!(wq_entry), 0);
            loop {
                bindings::pcpu_prepare_to_wait_event(
                    switch_waitq(),
                    core::ptr::addr_of_mut!(wq_entry),
                    TASK_UNINTERRUPTIBLE,
                );
                if (*(*ref_).data).confirm_switch.is_none() {
                    break;
                }
                bindings::schedule();
                if (*(*ref_).data).confirm_switch.is_none() {
                    break;
                }
            }
            bindings::pcpu_finish_wait(switch_waitq(), core::ptr::addr_of_mut!(wq_entry));
        }
    }
}

kernel::export_c_symbol_gpl!(percpu_ref_switch_to_atomic_sync);

/// Switch a percpu_ref to percpu mode.
///
/// # Safety
///
/// `ref` must be valid; may block if atomic switching is in progress.
#[no_mangle]
pub unsafe extern "C" fn percpu_ref_switch_to_percpu(ref_: *mut bindings::percpu_ref) {
    // SAFETY: forwarded.
    unsafe {
        let flags = bindings::spin_lock_irqsave(switch_lock());
        (*(*ref_).data).set_force_atomic(false);
        __percpu_ref_switch_mode(ref_, None, switch_lock());
        bindings::spin_unlock_irqrestore(switch_lock(), flags);
    }
}

kernel::export_c_symbol_gpl!(percpu_ref_switch_to_percpu);

/// Drop the initial ref and schedule kill confirmation.
///
/// # Safety
///
/// `ref` must be valid; see the upstream contract for exact semantics.
#[no_mangle]
pub unsafe extern "C" fn percpu_ref_kill_and_confirm(
    ref_: *mut bindings::percpu_ref,
    confirm_kill: bindings::percpu_ref_func_t,
) {
    // SAFETY: forwarded.
    unsafe {
        let flags = bindings::spin_lock_irqsave(switch_lock());

        // WARN_ONCE("%s called more than once on %ps!", ...) — exact once semantics and
        // message; the function-name argument is helper-relative, diagnostic-only.
        let kill_release_ptr = match (*(*ref_).data).release {
            Some(f) => f as *const c_void,
            None => core::ptr::null(),
        };
        bindings::pcpu_warn_once_double_kill(percpu_ref_is_dying(ref_), kill_release_ptr);

        (*ref_).percpu_count_ptr |= __PERCPU_REF_DEAD;
        __percpu_ref_switch_mode(ref_, confirm_kill, switch_lock());
        percpu_ref_put(ref_);

        bindings::spin_unlock_irqrestore(switch_lock(), flags);
    }
}

kernel::export_c_symbol_gpl!(percpu_ref_kill_and_confirm);

/// Test whether a percpu refcount reached zero.
///
/// # Safety
///
/// `ref` must be between init and exit.
#[no_mangle]
pub unsafe extern "C" fn percpu_ref_is_zero(ref_: *mut bindings::percpu_ref) -> bool {
    let mut percpu_count: c_ulong = 0;
    // SAFETY: forwarded.
    unsafe {
        if ref_is_percpu(ref_, core::ptr::addr_of_mut!(percpu_count)) {
            return false;
        }

        let flags = bindings::spin_lock_irqsave(switch_lock());
        let count = if !(*ref_).data.is_null() {
            bindings::pcpu_atomic_long_read(core::ptr::addr_of_mut!((*(*ref_).data).count))
                as c_ulong
        } else {
            (*ref_).percpu_count_ptr >> __PERCPU_REF_FLAG_BITS
        };
        bindings::spin_unlock_irqrestore(switch_lock(), flags);

        count == 0
    }
}

kernel::export_c_symbol_gpl!(percpu_ref_is_zero);

/// Re-initialize a percpu refcount.
///
/// # Safety
///
/// `ref` must have been initialized and reached zero but not exited.
#[no_mangle]
pub unsafe extern "C" fn percpu_ref_reinit(ref_: *mut bindings::percpu_ref) {
    // SAFETY: forwarded.
    unsafe {
        bindings::pcpu_warn_on_once(!percpu_ref_is_zero(ref_));
        percpu_ref_resurrect(ref_);
    }
}

kernel::export_c_symbol_gpl!(percpu_ref_reinit);

/// Resurrect a dead percpu refcount.
///
/// # Safety
///
/// `ref` must be dead but not exited; see the upstream contract.
#[no_mangle]
pub unsafe extern "C" fn percpu_ref_resurrect(ref_: *mut bindings::percpu_ref) {
    let mut percpu_count: c_ulong = 0;
    // SAFETY: forwarded.
    unsafe {
        let flags = bindings::spin_lock_irqsave(switch_lock());

        bindings::pcpu_warn_on_once(!percpu_ref_is_dying(ref_));
        bindings::pcpu_warn_on_once(ref_is_percpu(ref_, core::ptr::addr_of_mut!(percpu_count)));

        (*ref_).percpu_count_ptr &= !__PERCPU_REF_DEAD;
        percpu_ref_get(ref_);
        __percpu_ref_switch_mode(ref_, None, switch_lock());

        bindings::spin_unlock_irqrestore(switch_lock(), flags);
    }
}

kernel::export_c_symbol_gpl!(percpu_ref_resurrect);

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(percpu_refcount_rust)]
mod tests {
    use super::*;
    use core::sync::atomic::{AtomicUsize, Ordering};

    static RELEASE_COUNT: AtomicUsize = AtomicUsize::new(0);
    static CONFIRM_COUNT: AtomicUsize = AtomicUsize::new(0);

    unsafe extern "C" fn test_release(_ref: *mut bindings::percpu_ref) {
        RELEASE_COUNT.fetch_add(1, Ordering::Relaxed);
    }

    unsafe extern "C" fn test_confirm(_ref: *mut bindings::percpu_ref) {
        CONFIRM_COUNT.fetch_add(1, Ordering::Relaxed);
    }

    fn reset_counters() {
        RELEASE_COUNT.store(0, Ordering::Relaxed);
        CONFIRM_COUNT.store(0, Ordering::Relaxed);
    }

    /// Poll with sleep until `counter` reaches `target` or the iteration budget expires.
    /// RCU callbacks and their confirmation ordering are asynchronous; KUnit runs in
    /// process context where sleeping is valid. The 10-second budget tolerates grace-period
    /// delays on small boot-time VMs without masking a genuinely missing callback: any
    /// correct implementation completes within milliseconds on an idle system.
    fn poll_until(counter: &AtomicUsize, target: usize) -> bool {
        for _ in 0..1000 {
            if counter.load(Ordering::Relaxed) >= target {
                return true;
            }
            unsafe { bindings::msleep(10) };
        }
        counter.load(Ordering::Relaxed) >= target
    }

    unsafe fn alloc_zeroed_ref() -> *mut bindings::percpu_ref {
        // SAFETY: primitive zeroed allocation; freed by each test after exit.
        unsafe {
            bindings::kzalloc(
                core::mem::size_of::<bindings::percpu_ref>(),
                bindings::GFP_KERNEL,
            )
            .cast::<bindings::percpu_ref>()
        }
    }

    #[test]
    fn atomic_init_get_put_lifecycle() {
        reset_counters();
        let ref_ = unsafe { alloc_zeroed_ref() };
        assert!(!ref_.is_null());

        // SAFETY: valid storage, valid release callback, exact upstream init contract.
        let rc = unsafe { percpu_ref_init(ref_, Some(test_release), PERCPU_REF_INIT_ATOMIC, bindings::GFP_KERNEL) };
        assert_eq!(rc, 0);

        // Atomic mode with count 1: not zero.
        assert!(unsafe { !percpu_ref_is_zero(ref_) });

        // get/put pair is neutral.
        unsafe {
            percpu_ref_get(ref_);
            percpu_ref_put(ref_);
        }
        assert_eq!(RELEASE_COUNT.load(Ordering::Relaxed), 0);

        // Dropping the initial reference hits zero and fires release exactly once.
        unsafe { percpu_ref_put(ref_) };
        assert_eq!(RELEASE_COUNT.load(Ordering::Relaxed), 1);
        assert!(unsafe { percpu_ref_is_zero(ref_) });

        // SAFETY: no active use remains, matching the upstream exit contract.
        unsafe { percpu_ref_exit(ref_) };
        unsafe { bindings::kfree(ref_.cast::<c_void>()) };
    }

    #[test]
    fn init_dead_then_reinit_revives() {
        reset_counters();
        let ref_ = unsafe { alloc_zeroed_ref() };
        assert!(!ref_.is_null());

        // SAFETY: as above.
        let rc = unsafe { percpu_ref_init(ref_, Some(test_release), PERCPU_REF_INIT_DEAD, bindings::GFP_KERNEL) };
        assert_eq!(rc, 0);

        // Starts dead with count zero.
        assert!(unsafe { percpu_ref_is_zero(ref_) });

        // SAFETY: the ref reached zero and was not exited — the exact reinit contract.
        unsafe { percpu_ref_reinit(ref_) };
        assert!(unsafe { !percpu_ref_is_zero(ref_) });

        // Exact upstream semantics: reinit restores the state the ref had after init
        // *ignoring* PERCPU_REF_INIT_DEAD. INIT_DEAD-only flags therefore revive into
        // percpu mode (force_atomic was never set), where a plain put only decrements the
        // per-cpu counter and can never fire release. Reaching zero requires the upstream
        // kill path, exactly as with any live percpu-mode ref. The initial reference is
        // dropped inside kill_and_confirm; release then fires from the count-collection
        // RCU callback chain.
        unsafe { percpu_ref_kill_and_confirm(ref_, Some(test_confirm)) };
        assert!(poll_until(&CONFIRM_COUNT, 1));
        assert!(poll_until(&RELEASE_COUNT, 1));
        assert_eq!(RELEASE_COUNT.load(Ordering::Relaxed), 1);
        assert!(unsafe { percpu_ref_is_zero(ref_) });

        unsafe { percpu_ref_exit(ref_) };
        unsafe { bindings::kfree(ref_.cast::<c_void>()) };
    }

    #[test]
    fn kill_and_confirm_collects_percpu_counts() {
        reset_counters();
        let ref_ = unsafe { alloc_zeroed_ref() };
        assert!(!ref_.is_null());

        // SAFETY: flags=0 gives the upstream percpu-mode initial state (count 1 + bias).
        let rc = unsafe { percpu_ref_init(ref_, Some(test_release), 0, bindings::GFP_KERNEL) };
        assert_eq!(rc, 0);
        assert!(unsafe { !percpu_ref_is_zero(ref_) });

        // Take one extra reference through the percpu fast path.
        unsafe { percpu_ref_get(ref_) };

        // SAFETY: precise-once kill contract; confirmation callback observes completion.
        unsafe { percpu_ref_kill_and_confirm(ref_, Some(test_confirm)) };

        // Confirmation fires after all CPUs are guaranteed to see the ref as dead.
        assert!(poll_until(&CONFIRM_COUNT, 1));

        // The outstanding extra reference keeps the count above zero, so release must not
        // have fired yet regardless of internal-reference timing.
        // (The internal switch reference is dropped inside the confirm RCU callback; poll
        // one extra sleep window to let that ordering settle before the final put.)
        unsafe { bindings::msleep(20) };
        assert!(unsafe { !percpu_ref_is_zero(ref_) });

        // Final put drops the count to zero and fires release exactly once. Depending on
        // callback timing the release may execute in the confirm callback's internal put
        // instead of this one, so poll rather than assuming synchronous context.
        unsafe { percpu_ref_put(ref_) };
        assert!(poll_until(&RELEASE_COUNT, 1));
        assert_eq!(RELEASE_COUNT.load(Ordering::Relaxed), 1);
        assert!(unsafe { percpu_ref_is_zero(ref_) });

        unsafe { percpu_ref_exit(ref_) };
        unsafe { bindings::kfree(ref_.cast::<c_void>()) };
    }

    #[test]
    fn atomic_percpu_atomic_mode_cycle() {
        reset_counters();
        let ref_ = unsafe { alloc_zeroed_ref() };
        assert!(!ref_.is_null());

        // SAFETY: INIT_ATOMIC implies ALLOW_REINIT upstream, permitting the mode cycle.
        let rc = unsafe { percpu_ref_init(ref_, Some(test_release), PERCPU_REF_INIT_ATOMIC, bindings::GFP_KERNEL) };
        assert_eq!(rc, 0);

        // Switch to percpu mode; this is synchronous under the switch lock.
        unsafe { percpu_ref_switch_to_percpu(ref_) };

        // Percpu fast-path get/put pairs are neutral and must not fire release.
        unsafe {
            percpu_ref_get(ref_);
            percpu_ref_put(ref_);
        }
        assert_eq!(RELEASE_COUNT.load(Ordering::Relaxed), 0);

        // Switch back synchronously: count collection completes before return.
        unsafe { percpu_ref_switch_to_atomic_sync(ref_) };
        assert!(unsafe { !percpu_ref_is_zero(ref_) });

        // Drop the initial reference; count hits zero exactly once.
        unsafe { percpu_ref_put(ref_) };
        assert!(poll_until(&RELEASE_COUNT, 1));
        assert_eq!(RELEASE_COUNT.load(Ordering::Relaxed), 1);

        unsafe { percpu_ref_exit(ref_) };
        unsafe { bindings::kfree(ref_.cast::<c_void>()) };
    }
}
