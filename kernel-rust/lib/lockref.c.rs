// SPDX-License-Identifier: GPL-2.0

//! Rust implementation of Linux's locked reference-count helpers.
//!
//! This is a semantic port of `lib/lockref.c`. The cmpxchg fast path is not reimplemented with
//! Rust/C++ atomics: the Linux primitive `try_cmpxchg64_relaxed()` has architecture-specific LKMM
//! semantics, KCSAN instrumentation, and the required in-out `old` update behavior. Likewise,
//! `arch_spin_value_unlocked()` is an architecture-specific interpretation of the embedded raw
//! spinlock word. Those primitives are therefore reached through narrowly scoped kernel primitive
//! bindings. The lockref state machine, retry policy, fallback locking protocol, count arithmetic,
//! and all externally visible entry points are implemented here in Rust. There is no C fallback
//! implementation of this file and no C export shim.

use kernel::bindings;
use kernel::prelude::*;
use kernel::sync::atomic::{atomic_load, atomic_store, Relaxed};

const LOCKREF_DEAD_VAL: i32 = -128;

// `USE_CMPXCHG_LOCKREF` is
//
//     CONFIG_ARCH_USE_CMPXCHG_LOCKREF && CONFIG_SMP && SPINLOCK_SIZE <= 4
//
// In Linux 7.3.7 every architecture selecting ARCH_USE_CMPXCHG_LOCKREF has a four-byte base
// `arch_spinlock_t` under SMP. `spinlock_t` exceeds four bytes exactly when PREEMPT_RT,
// DEBUG_SPINLOCK, or DEBUG_LOCK_ALLOC changes the lock representation. The following cfg is thus
// not an approximation for this kernel; the compile-time assertions below reject the build if that
// layout analysis is ever invalidated rather than selecting the wrong algorithm.
// A byte-exact local representation of the eight bytes used by the cmpxchg fast path. The first
// four bytes are the complete object representation of `spinlock_t` whenever the fast path is
// enabled; the second four bytes are the C `int` count. Count arithmetic is deliberately performed
// through this union rather than by adding a constant to the 64-bit integer: the position of the
// count bytes in the integer byte order differs between little- and big-endian targets.
#[repr(C)]
#[allow(dead_code)]
#[derive(Copy, Clone)]
struct LockrefWordFields {
    // The lock bytes are not interpreted in Rust; they are supplied as part of the covering word
    // to the exact architecture spinlock predicate binding. They are nevertheless essential to
    // reproduce the upstream byte layout.
    #[allow(dead_code)]
    lock: [u8; 4],
    count: i32,
}

#[repr(C)]
#[allow(dead_code)]
#[derive(Copy, Clone)]
union LockrefWord {
    lock_count: u64,
    fields: LockrefWordFields,
}

#[cfg(all(
    CONFIG_ARCH_USE_CMPXCHG_LOCKREF,
    CONFIG_SMP,
    not(CONFIG_PREEMPT_RT),
    not(CONFIG_DEBUG_SPINLOCK),
    not(CONFIG_DEBUG_LOCK_ALLOC)
))]
const _: () = {
    assert!(core::mem::size_of::<LockrefWord>() == 8);
    assert!(core::mem::align_of::<LockrefWord>() == 8);
    assert!(core::mem::size_of::<LockrefWordFields>() == 8);
    assert!(core::mem::size_of::<bindings::lockref>() == 8);
    assert!(core::mem::align_of::<bindings::lockref>() == 8);
    assert!(core::mem::size_of::<bindings::spinlock_t>() <= 4);
    assert!(bindings::SPINLOCK_SIZE as usize <= 4);
};

#[inline]
unsafe fn lock_ptr(lockref: *mut bindings::lockref) -> *mut bindings::spinlock_t {
    // SAFETY: `lockref` is valid under the upstream ABI contract, so the address of its `lock`
    // member is valid. Forming the member pointer does not create a reference to shared memory.
    unsafe { core::ptr::addr_of_mut!((*lockref).__bindgen_anon_1.__bindgen_anon_1.lock) }
}

#[inline]
unsafe fn count_ptr(lockref: *mut bindings::lockref) -> *mut i32 {
    // SAFETY: `lockref` is valid under the upstream ABI contract, so the address of its `count`
    // member is valid. Forming the member pointer does not create a reference to shared memory.
    unsafe { core::ptr::addr_of_mut!((*lockref).__bindgen_anon_1.__bindgen_anon_1.count) }
}

#[inline]
unsafe fn read_count_locked(lockref: *mut bindings::lockref) -> i32 {
    // SAFETY: the caller owns the embedded spinlock. A relaxed kernel atomic load preserves the
    // naturally aligned single-copy machine access while remaining well-defined in Rust when a
    // cmpxchg fast-path reader concurrently reads the covering 64-bit word. LKMM permits the
    // mixed-size atomic accesses involved in this intentional protocol.
    unsafe { atomic_load(count_ptr(lockref), Relaxed) }
}

#[inline]
unsafe fn write_count_locked(lockref: *mut bindings::lockref, value: i32) {
    // SAFETY: the caller owns the embedded spinlock. A relaxed kernel atomic store is the same
    // naturally aligned single-copy machine store as the upstream plain write, but does not create
    // a Rust data race with the covering cmpxchg/read side of the lockref protocol.
    unsafe { atomic_store(count_ptr(lockref), value, Relaxed) };
}

#[cfg(all(
    CONFIG_ARCH_USE_CMPXCHG_LOCKREF,
    CONFIG_SMP,
    not(CONFIG_PREEMPT_RT),
    not(CONFIG_DEBUG_SPINLOCK),
    not(CONFIG_DEBUG_LOCK_ALLOC)
))]
#[inline]
unsafe fn cmpxchg_word(lockref: *mut bindings::lockref, old: *mut u64, new: u64) -> bool {
    // SAFETY: all pointers are valid under the upstream ABI contract. This helper is the exact
    // kernel `try_cmpxchg64_relaxed()` primitive, including its architecture-specific LKMM
    // semantics, instrumentation, and in-out update of `old` on failure.
    unsafe { bindings::lockref_try_cmpxchg64_relaxed(lockref, old, new) }
}

#[cfg(all(
    CONFIG_ARCH_USE_CMPXCHG_LOCKREF,
    CONFIG_SMP,
    not(CONFIG_PREEMPT_RT),
    not(CONFIG_DEBUG_SPINLOCK),
    not(CONFIG_DEBUG_LOCK_ALLOC)
))]
#[inline]
unsafe fn word_spin_unlocked(word: u64) -> bool {
    // SAFETY: every bit pattern of the eight-byte lockref word is valid input for the helper. It
    // performs the same union projection as the upstream local `struct lockref` copy and invokes
    // the exact architecture `arch_spin_value_unlocked()` primitive.
    unsafe { bindings::lockref_spin_value_unlocked(word) }
}

#[cfg(all(
    CONFIG_ARCH_USE_CMPXCHG_LOCKREF,
    CONFIG_SMP,
    not(CONFIG_PREEMPT_RT),
    not(CONFIG_DEBUG_SPINLOCK),
    not(CONFIG_DEBUG_LOCK_ALLOC)
))]
#[inline]
unsafe fn initial_lockref_word(lockref: *mut bindings::lockref) -> LockrefWord {
    LockrefWord {
        // SAFETY: `lockref` is valid. This helper is exactly `READ_ONCE(lockref->lock_count)`.
        lock_count: unsafe { bindings::lockref_read_lock_count(lockref) },
    }
}

/// Increments reference count unconditionally.
///
/// This operation is only valid if the caller already holds a reference to the object, so the
/// count cannot be zero under the upstream API contract.
///
/// # Safety
///
/// `lockref` must point to a valid, initialized `struct lockref` that remains live for the call.
/// Concurrent use must follow the upstream lockref API contract.
#[export]
pub unsafe extern "C" fn lockref_get(lockref: *mut bindings::lockref) {
    #[cfg(all(
        CONFIG_ARCH_USE_CMPXCHG_LOCKREF,
        CONFIG_SMP,
        not(CONFIG_PREEMPT_RT),
        not(CONFIG_DEBUG_SPINLOCK),
        not(CONFIG_DEBUG_LOCK_ALLOC)
    ))]
    {
        let mut retry = 100i32;
        // SAFETY: `lockref` is valid under the function contract.
        let mut old = unsafe { initial_lockref_word(lockref) };

        // SAFETY: `old` is a fully initialized eight-byte local lockref word.
        while unsafe { word_spin_unlocked(old.lock_count) } {
            let mut new = old;
            // SAFETY: the union was initialized through `lock_count`, so both representations are
            // initialized. Wrapping arithmetic is the kernel's two's-complement machine behavior.
            let new_count = unsafe { new.fields.count }.wrapping_add(1);
            // SAFETY: as above; this writes only the local copy before the compare-exchange.
            new.fields.count = new_count;

            let mut old_count = unsafe { old.lock_count };
            let new_count_word = unsafe { new.lock_count };
            // SAFETY: `old_count` is the in-out expected value required by the exact primitive.
            if unsafe { cmpxchg_word(lockref, &mut old_count, new_count_word) } {
                return;
            }
            // SAFETY: the helper updated `old_count` on failure, exactly like the C macro.
            old.lock_count = old_count;
            retry = retry.wrapping_sub(1);
            if retry == 0 {
                break;
            }
        }
    }

    // SAFETY: `lockref` is valid and initialized.
    unsafe { bindings::spin_lock(lock_ptr(lockref)) };
    // SAFETY: the lock is held; wrapping increment is the exact machine arithmetic used upstream.
    let count = unsafe { read_count_locked(lockref) };
    // SAFETY: as above.
    unsafe { write_count_locked(lockref, count.wrapping_add(1)) };
    // SAFETY: this thread owns the embedded spinlock.
    unsafe { bindings::spin_unlock(lock_ptr(lockref)) };
}

/// Increments count unless the count is zero or dead.
///
/// Returns true if the count was updated successfully, false if it was zero or dead.
///
/// # Safety
///
/// `lockref` must point to a valid, initialized `struct lockref` used according to the upstream
/// API contract.
#[export]
pub unsafe extern "C" fn lockref_get_not_zero(lockref: *mut bindings::lockref) -> bool {
    #[cfg(all(
        CONFIG_ARCH_USE_CMPXCHG_LOCKREF,
        CONFIG_SMP,
        not(CONFIG_PREEMPT_RT),
        not(CONFIG_DEBUG_SPINLOCK),
        not(CONFIG_DEBUG_LOCK_ALLOC)
    ))]
    {
        let mut retry = 100i32;
        // SAFETY: `lockref` is valid under the function contract.
        let mut old = unsafe { initial_lockref_word(lockref) };

        while unsafe { word_spin_unlocked(old.lock_count) } {
            let mut new = old;
            // SAFETY: the local union is fully initialized; increment is performed before the
            // old-count test exactly as in the upstream macro expansion.
            let new_count = unsafe { new.fields.count }.wrapping_add(1);
            // SAFETY: as above; this writes only the local copy.
            new.fields.count = new_count;
            // SAFETY: reading the local union count is defined after initialization.
            if unsafe { old.fields.count } <= 0 {
                return false;
            }

            let mut old_count = unsafe { old.lock_count };
            let new_count_word = unsafe { new.lock_count };
            // SAFETY: exact primitive and in-out expected-value contract.
            if unsafe { cmpxchg_word(lockref, &mut old_count, new_count_word) } {
                return true;
            }
            // SAFETY: the failed primitive updated the expected value.
            old.lock_count = old_count;
            retry = retry.wrapping_sub(1);
            if retry == 0 {
                break;
            }
        }
    }

    let mut retval = false;
    // SAFETY: `lockref` is valid and initialized.
    unsafe { bindings::spin_lock(lock_ptr(lockref)) };
    // SAFETY: the lock is held.
    let count = unsafe { read_count_locked(lockref) };
    if count > 0 {
        // SAFETY: the lock is held; wrapping increment is the exact machine arithmetic.
        unsafe { write_count_locked(lockref, count.wrapping_add(1)) };
        retval = true;
    }
    // SAFETY: this thread owns the embedded spinlock.
    unsafe { bindings::spin_unlock(lock_ptr(lockref)) };
    retval
}

/// Decrements reference count if possible and returns the new value.
///
/// Returns -1 if the lockref was dead/zero or the covering lock was held (including when the
/// bounded cmpxchg retry sequence is exhausted). This function intentionally has no locked slow
/// path, exactly as upstream.
///
/// # Safety
///
/// `lockref` must point to a valid, initialized `struct lockref` used according to the upstream
/// API contract.
#[export]
pub unsafe extern "C" fn lockref_put_return(lockref: *mut bindings::lockref) -> i32 {
    #[cfg(all(
        CONFIG_ARCH_USE_CMPXCHG_LOCKREF,
        CONFIG_SMP,
        not(CONFIG_PREEMPT_RT),
        not(CONFIG_DEBUG_SPINLOCK),
        not(CONFIG_DEBUG_LOCK_ALLOC)
    ))]
    {
        let mut retry = 100i32;
        // SAFETY: `lockref` is valid under the function contract.
        let mut old = unsafe { initial_lockref_word(lockref) };

        while unsafe { word_spin_unlocked(old.lock_count) } {
            let mut new = old;
            // SAFETY: the local union is initialized; wrapping arithmetic is exact machine behavior.
            let new_count = unsafe { new.fields.count }.wrapping_sub(1);
            // SAFETY: as above; this writes only the local copy before the count validity test.
            new.fields.count = new_count;
            // SAFETY: reading the local union count is defined after initialization.
            if unsafe { old.fields.count } <= 0 {
                return -1;
            }

            let mut old_count = unsafe { old.lock_count };
            let new_count_word = unsafe { new.lock_count };
            // SAFETY: exact primitive and in-out expected-value contract.
            if unsafe { cmpxchg_word(lockref, &mut old_count, new_count_word) } {
                // SAFETY: the successful store used the complete locally computed word. Returning
                // its count preserves upstream's `return new.count` rather than re-reading memory.
                return unsafe { new.fields.count };
            }
            // SAFETY: the failed primitive updated the expected value.
            old.lock_count = old_count;
            retry = retry.wrapping_sub(1);
            if retry == 0 {
                break;
            }
        }
    }

    // In non-cmpxchg configurations this function intentionally has no slow path. Referencing
    // the parameter here is a no-op that keeps fallback-only builds free of unused-variable warnings.
    let _ = lockref;
    -1
}

/// Decrements count unless count <= 1 before decrement.
///
/// Returns true if the count was updated successfully. Returns false with the embedded spinlock
/// still held when count <= 1; in that case the caller owns the lock and must release it.
///
/// # Safety
///
/// `lockref` must point to a valid, initialized `struct lockref` used according to the upstream
/// API contract. A false return transfers ownership of the embedded spinlock to the caller.
#[export]
pub unsafe extern "C" fn lockref_put_or_lock(lockref: *mut bindings::lockref) -> bool {
    #[cfg(all(
        CONFIG_ARCH_USE_CMPXCHG_LOCKREF,
        CONFIG_SMP,
        not(CONFIG_PREEMPT_RT),
        not(CONFIG_DEBUG_SPINLOCK),
        not(CONFIG_DEBUG_LOCK_ALLOC)
    ))]
    {
        let mut retry = 100i32;
        // SAFETY: `lockref` is valid under the function contract.
        let mut old = unsafe { initial_lockref_word(lockref) };

        while unsafe { word_spin_unlocked(old.lock_count) } {
            let mut new = old;
            // SAFETY: the local union is initialized; wrapping arithmetic is exact machine behavior.
            let new_count = unsafe { new.fields.count }.wrapping_sub(1);
            // SAFETY: as above; this writes only the local copy before the count threshold test.
            new.fields.count = new_count;
            // SAFETY: reading the local union count is defined after initialization. This break
            // leaves the cmpxchg loop and enters the locked path, exactly like upstream.
            if unsafe { old.fields.count } <= 1 {
                break;
            }

            let mut old_count = unsafe { old.lock_count };
            let new_count_word = unsafe { new.lock_count };
            // SAFETY: exact primitive and in-out expected-value contract.
            if unsafe { cmpxchg_word(lockref, &mut old_count, new_count_word) } {
                return true;
            }
            // SAFETY: the failed primitive updated the expected value.
            old.lock_count = old_count;
            retry = retry.wrapping_sub(1);
            if retry == 0 {
                break;
            }
        }
    }

    // SAFETY: `lockref` is valid and initialized.
    unsafe { bindings::spin_lock(lock_ptr(lockref)) };
    // SAFETY: the lock is held.
    let count = unsafe { read_count_locked(lockref) };
    if count <= 1 {
        return false;
    }
    // SAFETY: the lock is held; wrapping decrement is the exact machine arithmetic.
    unsafe { write_count_locked(lockref, count.wrapping_sub(1)) };
    // SAFETY: this thread owns the embedded spinlock.
    unsafe { bindings::spin_unlock(lock_ptr(lockref)) };
    true
}

/// Marks a lockref dead.
///
/// # Safety
///
/// `lockref` must point to a valid, initialized `struct lockref`, and the caller must already own
/// its embedded spinlock. The lock is intentionally not released here, exactly as upstream.
#[export]
pub unsafe extern "C" fn lockref_mark_dead(lockref: *mut bindings::lockref) {
    // SAFETY: the caller contract supplies a valid lockref and ownership of its embedded lock.
    // The helper invokes the exact upstream `assert_spin_locked()` checking primitive.
    unsafe { bindings::lockref_assert_spin_locked(lockref) };
    // SAFETY: the caller owns the lock. The relaxed atomic store is the well-defined Rust form of
    // the aligned single-copy upstream plain store in this intentionally locklessly read word.
    unsafe { write_count_locked(lockref, LOCKREF_DEAD_VAL) };
}

/// Increments count unless the reference is dead.
///
/// Returns true if the count was updated successfully, false if the lockref was dead.
///
/// # Safety
///
/// `lockref` must point to a valid, initialized `struct lockref` used according to the upstream
/// API contract.
#[export]
pub unsafe extern "C" fn lockref_get_not_dead(lockref: *mut bindings::lockref) -> bool {
    #[cfg(all(
        CONFIG_ARCH_USE_CMPXCHG_LOCKREF,
        CONFIG_SMP,
        not(CONFIG_PREEMPT_RT),
        not(CONFIG_DEBUG_SPINLOCK),
        not(CONFIG_DEBUG_LOCK_ALLOC)
    ))]
    {
        let mut retry = 100i32;
        // SAFETY: `lockref` is valid under the function contract.
        let mut old = unsafe { initial_lockref_word(lockref) };

        while unsafe { word_spin_unlocked(old.lock_count) } {
            let mut new = old;
            // SAFETY: the local union is initialized; increment precedes the negative-count test
            // exactly as in the upstream macro expansion.
            let new_count = unsafe { new.fields.count }.wrapping_add(1);
            // SAFETY: as above; this writes only the local copy.
            new.fields.count = new_count;
            // SAFETY: reading the local union count is defined after initialization.
            if unsafe { old.fields.count } < 0 {
                return false;
            }

            let mut old_count = unsafe { old.lock_count };
            let new_count_word = unsafe { new.lock_count };
            // SAFETY: exact primitive and in-out expected-value contract.
            if unsafe { cmpxchg_word(lockref, &mut old_count, new_count_word) } {
                return true;
            }
            // SAFETY: the failed primitive updated the expected value.
            old.lock_count = old_count;
            retry = retry.wrapping_sub(1);
            if retry == 0 {
                break;
            }
        }
    }

    let mut retval = false;
    // SAFETY: `lockref` is valid and initialized.
    unsafe { bindings::spin_lock(lock_ptr(lockref)) };
    // SAFETY: the lock is held.
    let count = unsafe { read_count_locked(lockref) };
    if count >= 0 {
        // SAFETY: the lock is held; wrapping increment is the exact machine arithmetic.
        unsafe { write_count_locked(lockref, count.wrapping_add(1)) };
        retval = true;
    }
    // SAFETY: this thread owns the embedded spinlock.
    unsafe { bindings::spin_unlock(lock_ptr(lockref)) };
    retval
}

kernel::export_c_symbol!(lockref_get);
kernel::export_c_symbol!(lockref_get_not_zero);
kernel::export_c_symbol!(lockref_put_return);
kernel::export_c_symbol!(lockref_put_or_lock);
kernel::export_c_symbol!(lockref_mark_dead);
kernel::export_c_symbol!(lockref_get_not_dead);

struct LockrefModule;

impl kernel::Module for LockrefModule {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(Self)
    }
}

module! {
    type: LockrefModule,
    name: "lockref",
    authors: ["Linux kernel contributors", "Linux Rust migration contributors"],
    description: "Locked reference counts implemented in Rust",
    license: "GPL",
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(lockref_rust)]
mod tests {
    use super::*;

    unsafe fn init_lockref(lockref: *mut bindings::lockref, count: i32) {
        // SAFETY: the caller provides valid storage. The static key is pinned and the name byte
        // string is static and NUL-terminated; this is the kernel's ordinary spinlock initializer.
        unsafe {
            bindings::__spin_lock_init(
                lock_ptr(lockref),
                b"lockref_rust_test\0".as_ptr().cast(),
                kernel::static_lock_class!().as_ptr(),
            )
        };
        // SAFETY: initialization happens before the object is shared.
        unsafe { write_count_locked(lockref, count) };
    }

    fn new_lockref(count: i32) -> bindings::lockref {
        let mut lockref = bindings::lockref::default();
        // SAFETY: `lockref` is valid uninitialized test storage and is not shared yet.
        unsafe { init_lockref(core::ptr::addr_of_mut!(lockref), count) };
        lockref
    }

    fn count_of(lockref: &mut bindings::lockref) -> i32 {
        // SAFETY: the test object is valid and not concurrently accessed while this helper runs.
        unsafe { atomic_load(count_ptr(core::ptr::addr_of_mut!(*lockref)), Relaxed) }
    }

    #[test]
    fn get_and_put_return_follow_count_transitions() {
        let mut lockref = new_lockref(1);

        unsafe {
            lockref_get(core::ptr::addr_of_mut!(lockref));
        }
        assert_eq!(count_of(&mut lockref), 2);
        assert_eq!(
            unsafe { lockref_put_return(core::ptr::addr_of_mut!(lockref)) },
            1
        );
        assert_eq!(
            unsafe { lockref_put_return(core::ptr::addr_of_mut!(lockref)) },
            0
        );
        assert_eq!(
            unsafe { lockref_put_return(core::ptr::addr_of_mut!(lockref)) },
            -1
        );
        assert_eq!(count_of(&mut lockref), 0);
    }

    #[test]
    fn get_not_zero_accepts_positive_and_rejects_zero() {
        let mut lockref = new_lockref(1);

        assert!(unsafe { lockref_get_not_zero(core::ptr::addr_of_mut!(lockref)) });
        assert_eq!(count_of(&mut lockref), 2);
        assert_eq!(
            unsafe { lockref_put_return(core::ptr::addr_of_mut!(lockref)) },
            1
        );
        assert_eq!(
            unsafe { lockref_put_return(core::ptr::addr_of_mut!(lockref)) },
            0
        );
        assert!(!unsafe { lockref_get_not_zero(core::ptr::addr_of_mut!(lockref)) });
        assert_eq!(count_of(&mut lockref), 0);
    }

    #[test]
    fn put_or_lock_leaves_lock_held_at_threshold() {
        let mut lockref = new_lockref(2);

        assert!(unsafe { lockref_put_or_lock(core::ptr::addr_of_mut!(lockref)) });
        assert_eq!(count_of(&mut lockref), 1);
        assert!(!unsafe { lockref_put_or_lock(core::ptr::addr_of_mut!(lockref)) });
        assert_eq!(count_of(&mut lockref), 1);
        // The false return intentionally transferred the embedded lock to this test.
        unsafe { bindings::spin_unlock(lock_ptr(core::ptr::addr_of_mut!(lockref))) };
    }

    #[test]
    fn put_return_is_nonblocking_when_lock_is_held() {
        let mut lockref = new_lockref(3);

        unsafe {
            bindings::spin_lock(lock_ptr(core::ptr::addr_of_mut!(lockref)));
            assert_eq!(lockref_put_return(core::ptr::addr_of_mut!(lockref)), -1);
            assert_eq!(
                atomic_load(count_ptr(core::ptr::addr_of_mut!(lockref)), Relaxed),
                3
            );
            bindings::spin_unlock(lock_ptr(core::ptr::addr_of_mut!(lockref)));
        }
    }

    #[test]
    fn mark_dead_and_get_not_dead_follow_sign_convention() {
        let mut lockref = new_lockref(1);

        unsafe {
            bindings::spin_lock(lock_ptr(core::ptr::addr_of_mut!(lockref)));
            lockref_mark_dead(core::ptr::addr_of_mut!(lockref));
            bindings::spin_unlock(lock_ptr(core::ptr::addr_of_mut!(lockref)));
        }
        assert_eq!(count_of(&mut lockref), LOCKREF_DEAD_VAL);
        assert!(!unsafe { lockref_get_not_dead(core::ptr::addr_of_mut!(lockref)) });
        assert_eq!(count_of(&mut lockref), LOCKREF_DEAD_VAL);
    }

    #[test]
    fn get_not_dead_accepts_nonnegative_count() {
        let mut lockref = new_lockref(0);

        assert!(unsafe { lockref_get_not_dead(core::ptr::addr_of_mut!(lockref)) });
        assert_eq!(count_of(&mut lockref), 1);
    }

    #[cfg(all(
        CONFIG_ARCH_USE_CMPXCHG_LOCKREF,
        CONFIG_SMP,
        not(CONFIG_PREEMPT_RT),
        not(CONFIG_DEBUG_SPINLOCK),
        not(CONFIG_DEBUG_LOCK_ALLOC)
    ))]
    #[test]
    fn cmpxchg_layout_is_eight_bytes() {
        assert_eq!(core::mem::size_of::<bindings::lockref>(), 8);
        assert_eq!(core::mem::align_of::<bindings::lockref>(), 8);
        assert_eq!(core::mem::size_of::<LockrefWord>(), 8);
        assert_eq!(core::mem::align_of::<LockrefWord>(), 8);
        assert!(bindings::SPINLOCK_SIZE as usize <= 4);
    }
}
