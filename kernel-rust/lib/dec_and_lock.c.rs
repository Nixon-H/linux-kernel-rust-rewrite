// SPDX-License-Identifier: GPL-2.0

//! Rust implementation of Linux's atomic-decrement-and-lock helpers.
//!
//! The algorithmic contract is subtle: the atomic decrement and lock acquisition must be ordered
//! as a single reference-counting protocol, not as an unconditional decrement followed by a later
//! lock acquisition. The Rust implementation preserves the upstream two-phase algorithm directly.
//! Existing Rust-for-Linux helper bindings are used only for kernel atomic and spinlock primitives;
//! there is no C fallback implementation of this file and no C export shim.

use kernel::bindings;
use kernel::ffi::c_void;
use kernel::prelude::*;

/// Decrement `atomic` and return with `lock` held if the value reached zero.
///
/// # Safety
///
/// `atomic` and `lock` must be valid, live objects with the upstream synchronization contract.
/// When this returns nonzero, the caller owns the lock and must release it.
#[export]
pub unsafe extern "C" fn atomic_dec_and_lock(
    atomic: *mut bindings::atomic_t,
    lock: *mut bindings::spinlock_t,
) -> i32 {
    if atomic.is_null() || lock.is_null() {
        return 0;
    }

    // SAFETY: caller provides a valid atomic object. The helper is the kernel's exact atomic
    // primitive, preserving the required memory ordering of the upstream algorithm.
    if unsafe { bindings::atomic_add_unless(atomic, -1, 1) } {
        return 0;
    }

    // SAFETY: caller provides a valid initialized spinlock.
    unsafe { bindings::spin_lock(lock) };
    // SAFETY: as above; the lock serializes the zero transition slow path.
    if unsafe { bindings::atomic_dec_and_test(atomic) } {
        return 1;
    }
    // SAFETY: this thread owns the lock and is not taking the zero transition.
    unsafe { bindings::spin_unlock(lock) };
    0
}

/// IRQ-save variant of [`atomic_dec_and_lock`].
///
/// # Safety
///
/// In addition to the requirements of [`atomic_dec_and_lock`], `flags` must be valid for write.
/// When this returns nonzero, the caller owns the lock and must restore with the returned flags.
#[export]
pub unsafe extern "C" fn _atomic_dec_and_lock_irqsave(
    atomic: *mut bindings::atomic_t,
    lock: *mut bindings::spinlock_t,
    flags: *mut kernel::ffi::c_ulong,
) -> i32 {
    if atomic.is_null() || lock.is_null() || flags.is_null() {
        return 0;
    }

    // SAFETY: caller provides a valid atomic object.
    if unsafe { bindings::atomic_add_unless(atomic, -1, 1) } {
        return 0;
    }

    // SAFETY: caller provides valid lock and flags storage. The helper preserves the kernel's
    // exact irqsave locking primitive.
    let irq_flags = unsafe { bindings::spin_lock_irqsave(lock) };
    // SAFETY: `flags` was checked non-null and is valid under the ABI contract.
    unsafe { *flags = irq_flags };
    // SAFETY: as in the non-IRQ variant, the lock serializes the zero transition slow path.
    if unsafe { bindings::atomic_dec_and_test(atomic) } {
        return 1;
    }
    // SAFETY: this thread owns the lock and `irq_flags` is the state returned by acquisition.
    unsafe { bindings::spin_unlock_irqrestore(lock, irq_flags) };
    0
}

/// Raw-spinlock variant of [`atomic_dec_and_lock`].
///
/// # Safety
///
/// `atomic` and `lock` must be valid, live objects with the upstream raw-spinlock contract.
/// When this returns nonzero, the caller owns the raw lock and must release it.
#[export]
pub unsafe extern "C" fn atomic_dec_and_raw_lock(
    atomic: *mut bindings::atomic_t,
    lock: *mut bindings::raw_spinlock_t,
) -> i32 {
    if atomic.is_null() || lock.is_null() {
        return 0;
    }

    // SAFETY: caller provides a valid atomic object.
    if unsafe { bindings::atomic_add_unless(atomic, -1, 1) } {
        return 0;
    }

    // SAFETY: caller provides a valid initialized raw spinlock.
    unsafe { bindings::raw_spin_lock(lock) };
    // SAFETY: as above; the raw lock serializes the zero transition slow path.
    if unsafe { bindings::atomic_dec_and_test(atomic) } {
        return 1;
    }
    // SAFETY: this thread owns the raw lock and is not taking the zero transition.
    unsafe { bindings::raw_spin_unlock(lock) };
    0
}

/// IRQ-save raw-spinlock variant of [`atomic_dec_and_lock`].
///
/// # Safety
///
/// In addition to the requirements of [`atomic_dec_and_raw_lock`], `flags` must be valid for
/// write. When this returns nonzero, the caller owns the raw lock and must restore with the flags.
#[export]
pub unsafe extern "C" fn _atomic_dec_and_raw_lock_irqsave(
    atomic: *mut bindings::atomic_t,
    lock: *mut bindings::raw_spinlock_t,
    flags: *mut kernel::ffi::c_ulong,
) -> i32 {
    if atomic.is_null() || lock.is_null() || flags.is_null() {
        return 0;
    }

    // SAFETY: caller provides a valid atomic object.
    if unsafe { bindings::atomic_add_unless(atomic, -1, 1) } {
        return 0;
    }

    // SAFETY: caller provides valid raw lock and flags storage.
    let irq_flags = unsafe { bindings::raw_spin_lock_irqsave(lock) };
    // SAFETY: `flags` was checked non-null and is valid under the ABI contract.
    unsafe { *flags = irq_flags };
    // SAFETY: as in the non-raw variant, the lock serializes the zero transition slow path.
    if unsafe { bindings::atomic_dec_and_test(atomic) } {
        return 1;
    }
    // SAFETY: this thread owns the raw lock and `irq_flags` is the state returned by acquisition.
    unsafe { bindings::raw_spin_unlock_irqrestore(lock, irq_flags) };
    0
}

kernel::export_c_symbol!(atomic_dec_and_lock);
kernel::export_c_symbol!(_atomic_dec_and_lock_irqsave);
kernel::export_c_symbol!(atomic_dec_and_raw_lock);
kernel::export_c_symbol!(_atomic_dec_and_raw_lock_irqsave);

struct DecAndLockModule;

impl kernel::Module for DecAndLockModule {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(Self)
    }
}

module! {
    type: DecAndLockModule,
    name: "dec_and_lock",
    authors: ["Linux kernel contributors", "Linux Rust migration contributors"],
    description: "atomic decrement-and-lock helpers implemented in Rust",
    license: "GPL",
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(dec_and_lock_rust)]
mod tests {
    use super::*;
    use core::mem::MaybeUninit;

    unsafe fn init_spinlock(lock: *mut bindings::spinlock_t) {
        // SAFETY: the caller provides valid uninitialized storage; the static key is pinned and
        // never dropped, and the name byte string is NUL-terminated and static.
        unsafe {
            bindings::__spin_lock_init(
                lock,
                b"dec_and_lock_test\0".as_ptr().cast(),
                kernel::static_lock_class!().as_ptr(),
            )
        };
    }

    unsafe fn init_raw_spinlock(lock: *mut bindings::raw_spinlock_t) {
        // SAFETY: the caller provides valid uninitialized storage and the helper performs the
        // kernel's ordinary raw-spinlock initialization.
        unsafe { bindings::raw_spin_lock_init(lock) };
    }

    #[test]
    fn spinlock_zero_transition_returns_locked_once() {
        let mut atomic = MaybeUninit::<bindings::atomic_t>::uninit();
        let mut lock = MaybeUninit::<bindings::spinlock_t>::uninit();
        unsafe {
            bindings::atomic_set(atomic.as_mut_ptr(), 3);
            init_spinlock(lock.as_mut_ptr());

            assert_eq!(
                atomic_dec_and_lock(atomic.as_mut_ptr(), lock.as_mut_ptr()),
                0
            );
            assert_eq!(bindings::atomic_read(atomic.as_ptr()), 2);
            assert_eq!(
                atomic_dec_and_lock(atomic.as_mut_ptr(), lock.as_mut_ptr()),
                0
            );
            assert_eq!(bindings::atomic_read(atomic.as_ptr()), 1);
            assert_eq!(
                atomic_dec_and_lock(atomic.as_mut_ptr(), lock.as_mut_ptr()),
                1
            );
            assert_eq!(bindings::atomic_read(atomic.as_ptr()), 0);
            bindings::spin_unlock(lock.as_mut_ptr());
        }
    }

    #[test]
    fn spinlock_irqsave_zero_transition_returns_locked_once() {
        let mut atomic = MaybeUninit::<bindings::atomic_t>::uninit();
        let mut lock = MaybeUninit::<bindings::spinlock_t>::uninit();
        let mut flags: kernel::ffi::c_ulong = 0;
        unsafe {
            bindings::atomic_set(atomic.as_mut_ptr(), 2);
            init_spinlock(lock.as_mut_ptr());

            assert_eq!(
                _atomic_dec_and_lock_irqsave(atomic.as_mut_ptr(), lock.as_mut_ptr(), &mut flags),
                0
            );
            assert_eq!(bindings::atomic_read(atomic.as_ptr()), 1);
            assert_eq!(
                _atomic_dec_and_lock_irqsave(atomic.as_mut_ptr(), lock.as_mut_ptr(), &mut flags),
                1
            );
            assert_eq!(bindings::atomic_read(atomic.as_ptr()), 0);
            bindings::spin_unlock_irqrestore(lock.as_mut_ptr(), flags);
        }
    }

    #[test]
    fn raw_spinlock_zero_transition_returns_locked_once() {
        let mut atomic = MaybeUninit::<bindings::atomic_t>::uninit();
        let mut lock = MaybeUninit::<bindings::raw_spinlock_t>::uninit();
        unsafe {
            bindings::atomic_set(atomic.as_mut_ptr(), 2);
            init_raw_spinlock(lock.as_mut_ptr());

            assert_eq!(
                atomic_dec_and_raw_lock(atomic.as_mut_ptr(), lock.as_mut_ptr()),
                0
            );
            assert_eq!(bindings::atomic_read(atomic.as_ptr()), 1);
            assert_eq!(
                atomic_dec_and_raw_lock(atomic.as_mut_ptr(), lock.as_mut_ptr()),
                1
            );
            assert_eq!(bindings::atomic_read(atomic.as_ptr()), 0);
            bindings::raw_spin_unlock(lock.as_mut_ptr());
        }
    }

    #[test]
    fn raw_spinlock_irqsave_zero_transition_returns_locked_once() {
        let mut atomic = MaybeUninit::<bindings::atomic_t>::uninit();
        let mut lock = MaybeUninit::<bindings::raw_spinlock_t>::uninit();
        let mut flags: kernel::ffi::c_ulong = 0;
        unsafe {
            bindings::atomic_set(atomic.as_mut_ptr(), 2);
            init_raw_spinlock(lock.as_mut_ptr());

            assert_eq!(
                _atomic_dec_and_raw_lock_irqsave(
                    atomic.as_mut_ptr(),
                    lock.as_mut_ptr(),
                    &mut flags
                ),
                0
            );
            assert_eq!(bindings::atomic_read(atomic.as_ptr()), 1);
            assert_eq!(
                _atomic_dec_and_raw_lock_irqsave(
                    atomic.as_mut_ptr(),
                    lock.as_mut_ptr(),
                    &mut flags
                ),
                1
            );
            assert_eq!(bindings::atomic_read(atomic.as_ptr()), 0);
            bindings::raw_spin_unlock_irqrestore(lock.as_mut_ptr(), flags);
        }
    }
    #[repr(C)]
    struct StressContext {
        atomic: bindings::atomic_t,
        lock: bindings::spinlock_t,
        winners: kernel::ffi::c_int,
        started: bindings::atomic_t,
    }

    unsafe extern "C" fn stress_contender(data: *mut c_void) -> kernel::ffi::c_int {
        let ctx = data.cast::<StressContext>();
        unsafe { bindings::atomic_inc(core::ptr::addr_of_mut!((*ctx).started)) };
        if unsafe {
            atomic_dec_and_lock(
                core::ptr::addr_of_mut!((*ctx).atomic),
                core::ptr::addr_of_mut!((*ctx).lock),
            )
        } != 0 {
            unsafe { (*ctx).winners += 1 };
            unsafe { bindings::spin_unlock(core::ptr::addr_of_mut!((*ctx).lock)) };
        }
        0
    }

    #[test]
    fn concurrent_decrementers_produce_exactly_one_locked_zero_transition() {
        const THREADS: i32 = 4;
        let mut context = core::pin::pin!(StressContext {
            atomic: bindings::atomic_t { counter: THREADS },
            lock: bindings::spinlock_t::default(),
            winners: 0,
            started: bindings::atomic_t { counter: 0 },
        });
        let ctx = unsafe { core::pin::Pin::get_unchecked_mut(context.as_mut()) } as *mut StressContext;
        unsafe { init_spinlock(core::ptr::addr_of_mut!((*ctx).lock)) };
        let mut tasks = [core::ptr::null_mut::<bindings::task_struct>(); THREADS as usize];
        for task in &mut tasks {
            *task = unsafe {
                bindings::kthread_create_on_node(
                    Some(stress_contender),
                    ctx.cast::<c_void>(),
                    -1,
                    b"dec_lock_stress\0".as_ptr().cast(),
                )
            };
            assert!(!unsafe { bindings::IS_ERR((*task).cast::<c_void>()) });
            // The test threads are intentionally short-lived. Take the
            // caller-side task reference required before wake-up; otherwise a
            // thread may exit and release its kthread state before
            // kthread_stop_put() inspects it.
            unsafe { bindings::get_task_struct(*task) };
        }
        for task in tasks {
            unsafe { bindings::wake_up_process(task) };
        }
        for _ in 0..100 {
            if unsafe { bindings::atomic_read(core::ptr::addr_of!((*ctx).started)) } == THREADS {
                break;
            }
            unsafe { bindings::msleep(10) };
        }
        assert_eq!(unsafe { bindings::atomic_read(core::ptr::addr_of!((*ctx).started)) }, THREADS);
        for task in tasks {
            unsafe { bindings::kthread_stop_put(task) };
        }
        assert_eq!(unsafe { bindings::atomic_read(core::ptr::addr_of!((*ctx).atomic)) }, 0);
        assert_eq!(unsafe { (*ctx).winners }, 1);
    }

}
