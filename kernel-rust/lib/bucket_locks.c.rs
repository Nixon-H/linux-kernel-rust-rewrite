// SPDX-License-Identifier: GPL-2.0

//! Rust implementation of Linux's bucketed spinlock allocation helpers.
//!
//! The implementation preserves the upstream size-selection arithmetic exactly, including its
//! `unsigned int` truncation/wrapping corner cases, the absence of power-of-two rounding despite
//! the stale C comment, zero-sized spinlock handling, saturated `size_mul` allocation arithmetic,
//! per-element initialization order, output-write-on-success behavior, and `kvfree` release
//! semantics. Configuration-dependent kernel primitives (`num_possible_cpus`, `kvmalloc`,
//! `spin_lock_init`, and `lockdep_init_map`) are isolated as exact helper bindings because they are
//! macros/inline functions or operate on the opaque `spinlock_t` representation. There is no C
//! fallback implementation and no C export shim.

use kernel::bindings;
use kernel::ffi::{c_char, c_int, c_uint, c_void};
use kernel::prelude::*;

/// Allocate an array of spinlocks to be accessed by a hash.
///
/// `max_size` is the maximum number of elements and `cpu_mult` is the number of locks per CPU.
/// The upstream ABI stores the allocated pointer (or NULL for zero-sized spinlocks) and
/// `size - 1` in the output arguments only on success. The element count is *not* rounded to a
/// power of two; this intentionally preserves the actual upstream behavior.
///
/// # Safety
///
/// `locks` and `locks_mask` must be valid for writes. `gfp` must be valid in the caller's context.
/// `name` must be a valid NUL-terminated lock name whenever lockdep observes it, and `key` must be
/// a valid static or registered lock class key with a lifetime at least as long as the locks.
/// The returned allocation must eventually be released with [`free_bucket_spinlocks`].
#[export]
pub unsafe extern "C" fn __alloc_bucket_spinlocks(
    locks: *mut *mut bindings::spinlock_t,
    locks_mask: *mut c_uint,
    max_size: usize,
    cpu_mult: c_uint,
    gfp: bindings::gfp_t,
    name: *const c_char,
    key: *mut bindings::lock_class_key,
) -> c_int {
    let mut tlocks: *mut bindings::spinlock_t = core::ptr::null_mut();

    #[cfg(CONFIG_PROVE_LOCKING = "y")]
    let mut nr_pcpus: c_uint = 2;
    #[cfg(not(CONFIG_PROVE_LOCKING = "y"))]
    // SAFETY: the helper is the kernel's exact `num_possible_cpus()` primitive. It is a momentary
    // snapshot by design, exactly as in the upstream allocator sizing calculation.
    let mut nr_pcpus: c_uint = unsafe { bindings::num_possible_cpus() };

    let size: c_uint = if cpu_mult != 0 {
        // Both operands are `unsigned int` in C. The multiplication intentionally wraps, and
        // `max_size` is intentionally truncated to `unsigned int` before comparison by `min_t`.
        nr_pcpus = core::cmp::min(nr_pcpus, 64);
        core::cmp::min(nr_pcpus.wrapping_mul(cpu_mult), max_size as c_uint)
    } else {
        // Assignment to the local `unsigned int size` truncates a wider `size_t` in C. Rust's
        // `as` conversion has the same modulo-2^32 semantics.
        max_size as c_uint
    };

    if core::mem::size_of::<bindings::spinlock_t>() != 0 {
        // `kvmalloc_objs(type, count)` uses `size_mul`: multiplication in `size_t` with overflow
        // saturated to SIZE_MAX. Preserve that allocation-size calculation independently of the
        // host pointer width before invoking the exact kvmalloc primitive.
        let bytes = core::mem::size_of::<bindings::spinlock_t>()
            .checked_mul(size as usize)
            .unwrap_or(usize::MAX);

        // SAFETY: the helper invokes the kernel's exact `kvmalloc` primitive. When non-null, the
        // result is valid for `bytes` bytes and ownership is held locally until returned through
        // `locks` on success.
        let allocation = unsafe { bindings::kvmalloc(bytes, gfp) };
        tlocks = allocation.cast::<bindings::spinlock_t>();
        if tlocks.is_null() {
            return -(bindings::ENOMEM as c_int);
        }

        for index in 0..size as usize {
            // SAFETY: `index < size`, and the allocation is valid for `size` spinlock elements.
            // Element traversal cannot overlap because the element type has nonzero size here.
            let lock = unsafe { tlocks.add(index) };
            // SAFETY: `lock` designates uninitialized storage owned by this allocation. The helper
            // invokes the exact upstream spinlock initialization primitive.
            unsafe { bindings::bucket_spin_lock_init(lock) };
            // SAFETY: `lock` is initialized storage and `name`/`key` satisfy the caller contract.
            // The helper invokes the exact upstream lockdep primitive, including its compiled-out
            // no-op form when lockdep is disabled. Initialization order is unchanged.
            unsafe { bindings::bucket_lockdep_init_map(lock, name, key) };
        }
    }

    // SAFETY: both output pointers are valid under the caller contract. Upstream writes them only
    // after allocation/initialization succeeds; allocation failure returns before these writes.
    unsafe {
        *locks = tlocks;
        *locks_mask = size.wrapping_sub(1);
    }

    0
}

kernel::export_c_symbol!(__alloc_bucket_spinlocks);

/// Free an array of bucket spinlocks allocated by [`__alloc_bucket_spinlocks`].
///
/// # Safety
///
/// `locks` must be NULL or the live allocation previously returned through
/// [`__alloc_bucket_spinlocks`], and it must not have already been freed.
#[export]
pub unsafe extern "C" fn free_bucket_spinlocks(locks: *mut bindings::spinlock_t) {
    // SAFETY: the caller contract gives ownership of a live kvmalloc-compatible allocation or
    // NULL. `kvfree` is the exact upstream release primitive.
    unsafe { bindings::kvfree(locks.cast::<c_void>()) };
}

kernel::export_c_symbol!(free_bucket_spinlocks);

struct BucketLocksModule;

impl kernel::Module for BucketLocksModule {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(Self)
    }
}

module! {
    type: BucketLocksModule,
    name: "bucket_locks",
    authors: ["Linux kernel contributors", "Linux Rust migration contributors"],
    description: "Bucketed spinlock allocation helpers implemented in Rust",
    license: "GPL",
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(bucket_locks_rust)]
mod tests {
    use super::*;

    unsafe fn allocate(
        max_size: usize,
        cpu_mult: c_uint,
        locks: *mut *mut bindings::spinlock_t,
        locks_mask: *mut c_uint,
    ) -> c_int {
        // SAFETY: the output pointers are supplied by the test, the name is static, and the
        // lock class is the statically pinned class created by the kernel macro.
        unsafe {
            __alloc_bucket_spinlocks(
                locks,
                locks_mask,
                max_size,
                cpu_mult,
                bindings::GFP_KERNEL,
                b"bucket_locks_test\0".as_ptr().cast::<c_char>(),
                kernel::static_lock_class!().as_ptr(),
            )
        }
    }

    #[test]
    fn zero_cpu_multiplier_preserves_unrounded_size() {
        let mut locks = core::ptr::null_mut::<bindings::spinlock_t>();
        let mut mask = 0xa5a5a5a5u32;

        let rc = unsafe { allocate(7, 0, &mut locks, &mut mask) };

        assert_eq!(rc, 0);
        assert_eq!(mask, 6);
        if core::mem::size_of::<bindings::spinlock_t>() != 0 {
            assert!(!locks.is_null());
            // SAFETY: allocation succeeded with seven initialized elements and index zero exists.
            unsafe {
                bindings::spin_lock(locks);
                bindings::spin_unlock(locks);
            }
        } else {
            assert!(locks.is_null());
        }

        // SAFETY: `locks` is the successful allocation returned above or NULL for a ZST spinlock.
        unsafe { free_bucket_spinlocks(locks) };
    }

    #[test]
    fn zero_elements_wraps_mask_and_remains_successful() {
        let mut locks = core::ptr::null_mut::<bindings::spinlock_t>();
        let mut mask = 0;

        let rc = unsafe { allocate(0, 0, &mut locks, &mut mask) };

        assert_eq!(rc, 0);
        assert_eq!(mask, u32::MAX);
        if core::mem::size_of::<bindings::spinlock_t>() != 0 {
            // `kvmalloc(0)` follows the kernel zero-size allocation contract and is not a failure.
            assert!(!locks.is_null());
        } else {
            assert!(locks.is_null());
        }

        // SAFETY: ownership is as returned by the successful zero-element allocation above.
        unsafe { free_bucket_spinlocks(locks) };
    }

    #[test]
    fn cpu_multiplier_uses_possible_cpu_cap_and_mask_minus_one() {
        let mut locks = core::ptr::null_mut::<bindings::spinlock_t>();
        let mut mask = 0;

        #[cfg(CONFIG_PROVE_LOCKING = "y")]
        let possible = 2u32;
        #[cfg(not(CONFIG_PROVE_LOCKING = "y"))]
        // SAFETY: this is the same exact read-only CPU-count primitive used by the implementation.
        let possible = unsafe { bindings::num_possible_cpus() };

        let expected_size = core::cmp::min(core::cmp::min(possible, 64).wrapping_mul(10), 1024);
        let rc = unsafe { allocate(1024, 10, &mut locks, &mut mask) };

        assert_eq!(rc, 0);
        assert_eq!(mask, expected_size.wrapping_sub(1));
        if core::mem::size_of::<bindings::spinlock_t>() != 0 {
            assert!(!locks.is_null());
            assert!(expected_size > 0);
            // SAFETY: the final element is within the successful allocation and was initialized.
            unsafe {
                let last = locks.add(expected_size as usize - 1);
                bindings::spin_lock(last);
                bindings::spin_unlock(last);
            }
        }

        // SAFETY: `locks` is the successful allocation returned above or NULL for a ZST spinlock.
        unsafe { free_bucket_spinlocks(locks) };
    }

    #[cfg(target_pointer_width = "64")]
    #[test]
    fn size_t_max_is_truncated_before_element_count_selection() {
        let mut locks = core::ptr::null_mut::<bindings::spinlock_t>();
        let mut mask = 0;

        // On 64-bit this value becomes zero when converted to the upstream local `unsigned int`.
        let rc = unsafe { allocate(1usize << 32, 0, &mut locks, &mut mask) };

        assert_eq!(rc, 0);
        assert_eq!(mask, u32::MAX);
        // SAFETY: ownership is as returned by the successful zero-element allocation above.
        unsafe { free_bucket_spinlocks(locks) };
    }

    #[test]
    fn free_null_is_a_noop() {
        // SAFETY: NULL is explicitly accepted by the underlying `kvfree` primitive.
        unsafe { free_bucket_spinlocks(core::ptr::null_mut()) };
    }
}
