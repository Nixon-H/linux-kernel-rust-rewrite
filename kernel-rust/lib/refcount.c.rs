// SPDX-License-Identifier: GPL-2.0

//! Rust implementation of Linux's out-of-line refcount helpers.
//!
//! The saturation state machine, cmpxchg retry protocol, release ordering,
//! control-flow shape, warning selection, lock acquisition/unwind behavior,
//! ABI, and export metadata of `lib/refcount.c` are preserved. Existing
//! Rust-for-Linux bindings and tiny primitive-only helpers expose atomic,
//! mutex, spinlock, and fixed-format `WARN_ONCE` operations. There is no C
//! fallback implementation and no C export shim.

use kernel::bindings;
use kernel::ffi::{c_int, c_ulong};
use kernel::prelude::*;

const REFCOUNT_SATURATED_BITS: u32 = (c_int::MIN / 2) as u32;

#[inline]
fn refs_ptr(r: *mut bindings::refcount_t) -> *mut bindings::atomic_t {
    // SAFETY: callers provide a valid refcount_t object; `refs` is its only
    // upstream counter field and remains layout-compatible through bindgen.
    unsafe { core::ptr::addr_of_mut!((*r).refs) }
}

/// Shared exact implementation of `refcount_dec_not_one()`.
///
/// # Safety
///
/// `r` must be a valid live refcount object. The operation has the upstream
/// release ordering and control-dependency contract.
#[inline]
unsafe fn dec_not_one_impl(r: *mut bindings::refcount_t) -> bool {
    // SAFETY: caller guarantees a valid refcount object.
    let refs = refs_ptr(r);
    // SAFETY: valid atomic object; the kernel helper is the exact primitive.
    let mut val_bits = unsafe { bindings::atomic_read(refs) } as u32;

    loop {
        if val_bits == REFCOUNT_SATURATED_BITS {
            return true;
        }
        if val_bits == 1 {
            return false;
        }

        let new_bits = val_bits.wrapping_sub(1);
        if new_bits > val_bits {
            // SAFETY: primitive-only exact fixed-format WARN_ONCE helper.
            unsafe { bindings::refcount_warn_underflow_once() };
            return true;
        }

        let mut old = val_bits as c_int;
        // SAFETY: valid atomic object and old-value storage. This is the exact
        // upstream release cmpxchg primitive and updates `old` on contention.
        if unsafe { bindings::atomic_try_cmpxchg_release(refs, &mut old, new_bits as c_int) } {
            return true;
        }
        val_bits = old as u32;
    }
}

/// Set a refcount to saturation and emit the upstream saturation warning.
///
/// # Safety
///
/// `r` must be a valid live refcount object.
#[export]
pub unsafe extern "C" fn refcount_warn_saturate(
    r: *mut bindings::refcount_t,
    t: bindings::refcount_saturation_type,
) {
    // SAFETY: caller provides a valid refcount object; helper is exact primitive.
    unsafe { bindings::refcount_set(r, c_int::MIN / 2) };

    // SAFETY: each helper only exposes the corresponding fixed-format upstream
    // WARN_ONCE operation; event selection remains in the Rust implementation.
    unsafe {
        if t == bindings::refcount_saturation_type_REFCOUNT_ADD_NOT_ZERO_OVF
            || t == bindings::refcount_saturation_type_REFCOUNT_ADD_OVF
        {
            bindings::refcount_warn_saturated_leaking_once();
        } else if t == bindings::refcount_saturation_type_REFCOUNT_ADD_UAF {
            bindings::refcount_warn_addition_on_zero_once();
        } else if t == bindings::refcount_saturation_type_REFCOUNT_SUB_UAF {
            bindings::refcount_warn_underflow_once();
        } else if t == bindings::refcount_saturation_type_REFCOUNT_DEC_LEAK {
            bindings::refcount_warn_decrement_hit_zero_once();
        } else {
            bindings::refcount_warn_unknown_saturation_once();
        }
    }
}

/// Decrement a refcount only when its value is exactly one.
///
/// # Safety
///
/// `r` must be a valid live refcount object. Success is the upstream 1-to-0
/// release transition.
#[export]
pub unsafe extern "C" fn refcount_dec_if_one(r: *mut bindings::refcount_t) -> bool {
    let mut val: c_int = 1;
    // SAFETY: caller provides a valid refcount object and local old-value storage;
    // the helper is the exact upstream release cmpxchg primitive.
    unsafe { bindings::atomic_try_cmpxchg_release(refs_ptr(r), &mut val, 0) }
}

/// Decrement a refcount unless it is exactly one or saturated.
///
/// # Safety
///
/// `r` must be a valid live refcount object with the upstream synchronization contract.
#[export]
pub unsafe extern "C" fn refcount_dec_not_one(r: *mut bindings::refcount_t) -> bool {
    // SAFETY: forwarded caller contract.
    unsafe { dec_not_one_impl(r) }
}

/// Decrement to zero and return holding `lock` when successful.
///
/// # Safety
///
/// `r` and `lock` must be valid live objects. On true the caller owns the mutex.
#[export]
pub unsafe extern "C" fn refcount_dec_and_mutex_lock(
    r: *mut bindings::refcount_t,
    lock: *mut bindings::mutex,
) -> bool {
    // SAFETY: forwarded caller contract.
    if unsafe { dec_not_one_impl(r) } {
        return false;
    }

    // SAFETY: caller provides a valid initialized mutex.
    unsafe { bindings::mutex_lock(lock) };
    // SAFETY: exact upstream refcount primitive; lock serializes the slow path.
    if !unsafe { bindings::refcount_dec_and_test(r) } {
        // SAFETY: this thread owns the mutex and is not taking the zero transition.
        unsafe { bindings::mutex_unlock(lock) };
        return false;
    }
    true
}

/// Decrement to zero and return holding `lock` when successful.
///
/// # Safety
///
/// `r` and `lock` must be valid live objects. On true the caller owns the spinlock.
#[export]
pub unsafe extern "C" fn refcount_dec_and_lock(
    r: *mut bindings::refcount_t,
    lock: *mut bindings::spinlock_t,
) -> bool {
    // SAFETY: forwarded caller contract.
    if unsafe { dec_not_one_impl(r) } {
        return false;
    }

    // SAFETY: caller provides a valid initialized spinlock.
    unsafe { bindings::spin_lock(lock) };
    // SAFETY: exact upstream refcount primitive; lock serializes the slow path.
    if !unsafe { bindings::refcount_dec_and_test(r) } {
        // SAFETY: this thread owns the spinlock and is not taking the zero transition.
        unsafe { bindings::spin_unlock(lock) };
        return false;
    }
    true
}

/// IRQ-save variant of [`refcount_dec_and_lock`].
///
/// # Safety
///
/// `flags` must be valid for write. On true the caller owns the spinlock and
/// must restore using the written flags.
#[export]
pub unsafe extern "C" fn refcount_dec_and_lock_irqsave(
    r: *mut bindings::refcount_t,
    lock: *mut bindings::spinlock_t,
    flags: *mut c_ulong,
) -> bool {
    // SAFETY: forwarded caller contract.
    if unsafe { dec_not_one_impl(r) } {
        return false;
    }

    // SAFETY: caller provides valid lock and flags storage; exact irqsave primitive.
    let irq_flags = unsafe { bindings::spin_lock_irqsave(lock) };
    // SAFETY: `flags` is valid under the upstream ABI contract.
    unsafe { *flags = irq_flags };
    // SAFETY: exact upstream refcount primitive; lock serializes the slow path.
    if !unsafe { bindings::refcount_dec_and_test(r) } {
        // SAFETY: this thread owns the spinlock and irq_flags is its acquisition state.
        unsafe { bindings::spin_unlock_irqrestore(lock, irq_flags) };
        return false;
    }
    true
}

kernel::export_c_symbol!(refcount_warn_saturate);
kernel::export_c_symbol!(refcount_dec_if_one);
kernel::export_c_symbol!(refcount_dec_not_one);
kernel::export_c_symbol!(refcount_dec_and_mutex_lock);
kernel::export_c_symbol!(refcount_dec_and_lock);
kernel::export_c_symbol!(refcount_dec_and_lock_irqsave);

struct RefcountModule;

impl kernel::Module for RefcountModule {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(Self)
    }
}

module! {
    type: RefcountModule,
    name: "refcount",
    authors: ["Linux kernel contributors", "Linux Rust migration contributors"],
    description: "Out-of-line refcount helpers implemented in Rust",
    license: "GPL",
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(refcount_rust)]
mod tests {
    use super::*;
    use core::mem::MaybeUninit;

    unsafe fn init_refcount(r: *mut bindings::refcount_t, n: c_int) {
        // SAFETY: caller provides valid storage; exact upstream initializer primitive.
        unsafe { bindings::refcount_set(r, n) };
    }

    unsafe fn read_refcount(r: *mut bindings::refcount_t) -> c_int {
        // SAFETY: caller provides valid object; exact atomic read primitive.
        unsafe { bindings::atomic_read(refs_ptr(r)) }
    }

    unsafe fn init_spinlock(lock: *mut bindings::spinlock_t) {
        // SAFETY: valid uninitialized storage, static name, and pinned class key.
        unsafe {
            bindings::__spin_lock_init(
                lock,
                b"refcount_test\0".as_ptr().cast(),
                kernel::static_lock_class!().as_ptr(),
            )
        };
    }

    #[test]
    fn dec_if_one_only_takes_exact_one_to_zero() {
        let mut r = MaybeUninit::<bindings::refcount_t>::uninit();
        unsafe {
            init_refcount(r.as_mut_ptr(), 2);
            assert!(!refcount_dec_if_one(r.as_mut_ptr()));
            assert_eq!(read_refcount(r.as_mut_ptr()), 2);
            init_refcount(r.as_mut_ptr(), 1);
            assert!(refcount_dec_if_one(r.as_mut_ptr()));
            assert_eq!(read_refcount(r.as_mut_ptr()), 0);
        }
    }

    #[test]
    fn dec_not_one_preserves_one_and_saturated_states() {
        let mut r = MaybeUninit::<bindings::refcount_t>::uninit();
        unsafe {
            init_refcount(r.as_mut_ptr(), 3);
            assert!(refcount_dec_not_one(r.as_mut_ptr()));
            assert_eq!(read_refcount(r.as_mut_ptr()), 2);
            assert!(refcount_dec_not_one(r.as_mut_ptr()));
            assert_eq!(read_refcount(r.as_mut_ptr()), 1);
            assert!(!refcount_dec_not_one(r.as_mut_ptr()));
            assert_eq!(read_refcount(r.as_mut_ptr()), 1);
            init_refcount(r.as_mut_ptr(), c_int::MIN / 2);
            assert!(refcount_dec_not_one(r.as_mut_ptr()));
            assert_eq!(read_refcount(r.as_mut_ptr()), c_int::MIN / 2);
        }
    }

    #[test]
    fn mutex_zero_transition_returns_locked_once() {
        let mut r = MaybeUninit::<bindings::refcount_t>::uninit();
        let mut lock = MaybeUninit::<bindings::mutex>::uninit();
        unsafe {
            bindings::__mutex_init(
                lock.as_mut_ptr(),
                b"refcount_mutex_test\0".as_ptr().cast(),
                kernel::static_lock_class!().as_ptr(),
            );
            init_refcount(r.as_mut_ptr(), 2);
            assert!(!refcount_dec_and_mutex_lock(r.as_mut_ptr(), lock.as_mut_ptr()));
            assert_eq!(read_refcount(r.as_mut_ptr()), 1);
            assert!(refcount_dec_and_mutex_lock(r.as_mut_ptr(), lock.as_mut_ptr()));
            assert_eq!(read_refcount(r.as_mut_ptr()), 0);
            bindings::mutex_unlock(lock.as_mut_ptr());
        }
    }

    #[test]
    fn spinlock_and_irqsave_zero_transitions_return_locked_once() {
        let mut r = MaybeUninit::<bindings::refcount_t>::uninit();
        let mut lock = MaybeUninit::<bindings::spinlock_t>::uninit();
        let mut flags: c_ulong = 0;
        unsafe {
            init_spinlock(lock.as_mut_ptr());
            init_refcount(r.as_mut_ptr(), 2);
            assert!(!refcount_dec_and_lock(r.as_mut_ptr(), lock.as_mut_ptr()));
            assert_eq!(read_refcount(r.as_mut_ptr()), 1);
            assert!(refcount_dec_and_lock(r.as_mut_ptr(), lock.as_mut_ptr()));
            assert_eq!(read_refcount(r.as_mut_ptr()), 0);
            bindings::spin_unlock(lock.as_mut_ptr());

            init_refcount(r.as_mut_ptr(), 1);
            assert!(refcount_dec_and_lock_irqsave(
                r.as_mut_ptr(),
                lock.as_mut_ptr(),
                &mut flags
            ));
            assert_eq!(read_refcount(r.as_mut_ptr()), 0);
            bindings::spin_unlock_irqrestore(lock.as_mut_ptr(), flags);
        }
    }
}
