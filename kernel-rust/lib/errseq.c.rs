// SPDX-License-Identifier: GPL-2.0

//! Rust implementation of Linux's `errseq_t` error-sequence helpers.
//!
//! This is a semantic port of `lib/errseq.c` from Linux 7.3.7. All sequence-state transitions,
//! validation, retry policy, wrapping arithmetic, and externally visible entry points are
//! implemented here in Rust. Linux-kernel atomic primitives are used through Rust-for-Linux's
//! LKMM-compatible atomic facade: relaxed loads model `READ_ONCE()`, and `Full` cmpxchg models
//! the unprefixed kernel `cmpxchg()` operation. There is no C fallback implementation and no C
//! export shim.
//!
//! One primitive-only helper binding is required for the exact formatted kernel warning:
//! `bindings::errseq_warn_invalid(condition, err)`. The helper performs the upstream `WARN()`
//! operation with the Rust-evaluated condition and exact `"err = %d\n"` payload. It is a
//! diagnostic primitive binding only; the condition expression and all errseq control flow remain
//! in this Rust file.

use kernel::bindings;
use kernel::prelude::*;
use kernel::sync::atomic::{Full, Relaxed, atomic_load, cmpxchg};

const MAX_ERRNO_U32: u32 = bindings::MAX_ERRNO;
const ERRSEQ_SHIFT: u32 = MAX_ERRNO_U32.ilog2() + 1;
const ERRSEQ_SEEN: u32 = 1 << ERRSEQ_SHIFT;
const ERRNO_MASK: u32 = ERRSEQ_SEEN - 1;
const ERRSEQ_CTR_INC: u32 = 1 << (ERRSEQ_SHIFT + 1);

// Linux 7.3.7 has MAX_ERRNO == 4095, giving the documented layout:
// bits 31..13: wrapping sequence counter, bit 12: seen flag, bits 11..0: errno magnitude.
const _: () = {
    assert!(MAX_ERRNO_U32 == 4095);
    assert!(ERRSEQ_SHIFT == 12);
    assert!(ERRSEQ_SEEN == 0x1000);
    assert!(ERRNO_MASK == 0x0fff);
    assert!(ERRSEQ_CTR_INC == 0x2000);
    assert!(core::mem::size_of::<bindings::errseq_t>() == core::mem::size_of::<u32>());
    assert!(core::mem::align_of::<bindings::errseq_t>() == core::mem::align_of::<u32>());
};

#[inline(always)]
fn errno_result(value: bindings::errseq_t) -> c_int {
    // In C the operand of unary '-' is the masked `unsigned int` value, so the negation is
    // performed modulo 2^32 before conversion to `int`. For the only possible magnitudes
    // (0..=4095) this is the familiar negative errno value; writing it this way makes the machine
    // arithmetic explicit and cannot overflow in Rust debug builds.
    (value & ERRNO_MASK).wrapping_neg() as c_int
}

/// Set an errseq value for later reporting.
///
/// Any error set overwrites the error bits. The sequence counter is incremented only when the
/// previous value had been marked seen. On success this normally returns the preceding value; in
/// the exact upstream race case where another actor has already stored the same target value, the
/// returned cmpxchg witness is that target value.
///
/// # Safety
///
/// `eseq` must point to a valid, live, naturally aligned `errseq_t`. Initialization before
/// publication and all concurrent accesses must follow the upstream errseq contract. The object
/// may be accessed from any processor or interrupt context.
#[export]
pub unsafe extern "C" fn errseq_set(
    eseq: *mut bindings::errseq_t,
    err: c_int,
) -> bindings::errseq_t {
    // SAFETY: `eseq` is valid under the upstream contract. A relaxed kernel atomic load is the
    // LKMM-compatible form of the upstream `READ_ONCE(*eseq)`.
    let mut old = unsafe { atomic_load(eseq, Relaxed) };

    // The kernel is compiled with signed wraparound semantics. `wrapping_neg` exactly preserves
    // the value used by `(unsigned int)-err`, including for positive inputs and `c_int::MIN`.
    let err_bits = err.wrapping_neg() as u32;
    let invalid = err == 0 || err_bits > MAX_ERRNO_U32;
    // SAFETY: this primitive-only helper performs the exact formatted `WARN()` operation. It has
    // no pointer or state requirements; `invalid` was evaluated in Rust and the helper's boolean
    // result is the condition, exactly as the upstream `WARN()` result controls this return.
    if unsafe { bindings::errseq_warn_invalid(invalid, err) } {
        return old;
    }

    loop {
        // Preserve only the counter bits, clear the errno and seen bits, and install the new
        // positive errno magnitude.
        let mut new = (old & !(ERRNO_MASK | ERRSEQ_SEEN)) | err_bits;

        // A seen value advances the 19-bit counter field by adding bit 13. The addition is
        // deliberately wrapping modulo 2^32, exactly as unsigned arithmetic in the C source.
        if old & ERRSEQ_SEEN != 0 {
            new = new.wrapping_add(ERRSEQ_CTR_INC);
        }

        // Re-recording the same unseen error is a no-op. In this case `new == old`, which is
        // also the value assigned to `cur` by the upstream implementation.
        if new == old {
            return new;
        }

        // SAFETY: `eseq` remains valid and all concurrent writers use atomic errseq operations.
        // `Full` selects the unprefixed, fully ordered kernel cmpxchg primitive. Rust-for-Linux
        // returns `Ok(old)` after a successful operation and `Err(current)` after a failed one;
        // collapsing the result reproduces raw cmpxchg's "initial value in memory" return.
        let cur = unsafe { cmpxchg(eseq, old, new, Full) }.unwrap_or_else(|cur| cur);

        // Success is either installing `new` ourselves or losing a race to another actor that
        // already installed the identical target value. Otherwise retry with the observed value.
        if cur == old || cur == new {
            return cur;
        }
        old = cur;
    }
}

/// Grab the current errseq value as a new sample point.
///
/// If an error has not yet been seen, the caller starts at the zero epoch so it can still observe
/// that error. If the error has been seen, the complete current value is returned.
///
/// # Safety
///
/// `eseq` must point to a valid, live `errseq_t` used according to the upstream contract.
#[export]
pub unsafe extern "C" fn errseq_sample(eseq: *mut bindings::errseq_t) -> bindings::errseq_t {
    // SAFETY: as in `errseq_set`; relaxed atomic load is upstream `READ_ONCE()`.
    let mut old = unsafe { atomic_load(eseq, Relaxed) };
    if old & ERRSEQ_SEEN == 0 {
        old = 0;
    }
    old
}

/// Check whether an error occurred since a prior sample point without advancing that point.
///
/// # Safety
///
/// `eseq` must point to a valid, live `errseq_t` used according to the upstream contract.
#[export]
pub unsafe extern "C" fn errseq_check(
    eseq: *mut bindings::errseq_t,
    since: bindings::errseq_t,
) -> c_int {
    // SAFETY: as in `errseq_set`; relaxed atomic load is upstream `READ_ONCE()`.
    let cur = unsafe { atomic_load(eseq, Relaxed) };
    if cur == since {
        return 0;
    }
    errno_result(cur)
}

/// Check an errseq value and advance a caller-owned sample cursor.
///
/// The cursor is only ever advanced to a value that either already had the seen bit set or was
/// installed by this operation with that bit set. No synchronization is provided for the cursor
/// itself; callers that share a cursor must serialize it exactly as documented upstream.
///
/// # Safety
///
/// `eseq` must point to a valid, live `errseq_t`. `since` must point to valid writable memory
/// for the duration of the call. Concurrent access to `*since` must be externally serialized by
/// the caller. The two objects are expected to satisfy the upstream API's distinct-object usage
/// contract.
#[export]
pub unsafe extern "C" fn errseq_check_and_advance(
    eseq: *mut bindings::errseq_t,
    since: *mut bindings::errseq_t,
) -> c_int {
    let mut err = 0;
    // SAFETY: `eseq` is valid; relaxed atomic load is upstream `READ_ONCE()`.
    let mut old = unsafe { atomic_load(eseq, Relaxed) };

    // SAFETY: `since` is valid readable memory and externally serialized by the caller. This is
    // the same intentionally non-atomic cursor access as the upstream plain `*since` read.
    while old != unsafe { since.read() } {
        let new = old | ERRSEQ_SEEN;
        if new != old {
            // SAFETY: as in `errseq_set`; the result is collapsed to raw cmpxchg's initial-value
            // return. A failed cmpxchg retries with the current value supplied by the primitive.
            let cur = unsafe { cmpxchg(eseq, old, new, Full) }.unwrap_or_else(|cur| cur);
            if cur != old {
                old = cur;
                continue;
            }
        }

        // SAFETY: `since` is valid writable memory and externally serialized by the caller. This
        // intentionally remains a plain, non-atomic cursor write, as in the C implementation.
        unsafe { since.write(new) };
        err = errno_result(new);
        break;
    }
    err
}

kernel::export_c_symbol!(errseq_set);
kernel::export_c_symbol!(errseq_sample);
kernel::export_c_symbol!(errseq_check);
kernel::export_c_symbol!(errseq_check_and_advance);

struct ErrseqModule;

impl kernel::Module for ErrseqModule {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(Self)
    }
}

module! {
    type: ErrseqModule,
    name: "errseq",
    authors: ["Linux kernel contributors", "Linux Rust migration contributors"],
    description: "Atomic error-sequence helpers implemented in Rust",
    license: "GPL",
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(errseq_rust)]
mod tests {
    use super::*;

    fn raw(eseq: *mut bindings::errseq_t) -> bindings::errseq_t {
        // SAFETY: each test owns its local value and is not racing while this helper executes.
        unsafe { atomic_load(eseq, Relaxed) }
    }

    #[test]
    fn constants_match_linux_7_3_7_layout() {
        assert_eq!(ERRSEQ_SHIFT, 12);
        assert_eq!(ERRSEQ_SEEN, 0x1000);
        assert_eq!(ERRNO_MASK, 0x0fff);
        assert_eq!(ERRSEQ_CTR_INC, 0x2000);
    }

    #[test]
    fn first_error_is_unseen_and_sample_uses_zero_epoch() {
        let mut value = 0u32;
        let ptr = core::ptr::addr_of_mut!(value);

        assert_eq!(unsafe { errseq_sample(ptr) }, 0);
        assert_eq!(unsafe { errseq_set(ptr, -5) }, 0);
        assert_eq!(raw(ptr), 5);
        assert_eq!(unsafe { errseq_sample(ptr) }, 0);
        assert_eq!(unsafe { errseq_check(ptr, 0) }, -5);
        assert_eq!(unsafe { errseq_check(ptr, 5) }, 0);
    }

    #[test]
    fn repeated_unseen_error_does_not_increment_counter() {
        let mut value = 0u32;
        let ptr = core::ptr::addr_of_mut!(value);

        assert_eq!(unsafe { errseq_set(ptr, -5) }, 0);
        let first = raw(ptr);
        assert_eq!(unsafe { errseq_set(ptr, -22) }, first);
        assert_eq!(raw(ptr), 22);
        assert_eq!(unsafe { errseq_set(ptr, -22) }, 22);
        assert_eq!(raw(ptr), 22);
    }

    #[test]
    fn advance_marks_seen_and_reports_error_once() {
        let mut value = 0u32;
        let mut since = 0u32;
        let ptr = core::ptr::addr_of_mut!(value);
        let since_ptr = core::ptr::addr_of_mut!(since);

        unsafe { errseq_set(ptr, -22) };
        assert_eq!(unsafe { errseq_check_and_advance(ptr, since_ptr) }, -22);
        assert_eq!(since, ERRSEQ_SEEN | 22);
        assert_eq!(raw(ptr), ERRSEQ_SEEN | 22);
        assert_eq!(unsafe { errseq_sample(ptr) }, ERRSEQ_SEEN | 22);
        assert_eq!(unsafe { errseq_check_and_advance(ptr, since_ptr) }, 0);
        assert_eq!(since, ERRSEQ_SEEN | 22);
    }

    #[test]
    fn setting_after_seen_increments_counter_and_returns_previous() {
        let mut value = 0u32;
        let mut since = 0u32;
        let ptr = core::ptr::addr_of_mut!(value);
        let since_ptr = core::ptr::addr_of_mut!(since);

        assert_eq!(unsafe { errseq_set(ptr, -5) }, 0);
        assert_eq!(unsafe { errseq_check_and_advance(ptr, since_ptr) }, -5);
        let seen_value = raw(ptr);
        assert_eq!(seen_value, ERRSEQ_SEEN | 5);

        assert_eq!(unsafe { errseq_set(ptr, -22) }, seen_value);
        assert_eq!(raw(ptr), ERRSEQ_CTR_INC | 22);
        assert_eq!(unsafe { errseq_check_and_advance(ptr, since_ptr) }, -22);
        assert_eq!(since, ERRSEQ_CTR_INC | ERRSEQ_SEEN | 22);
    }

    #[test]
    fn counter_increment_wraps_without_disturbing_errno_bits() {
        let mut value = 0xffff_e000u32 | ERRSEQ_SEEN | 1;
        let ptr = core::ptr::addr_of_mut!(value);
        let old = raw(ptr);

        assert_eq!(unsafe { errseq_set(ptr, -1) }, old);
        assert_eq!(raw(ptr), 1);
    }

    #[test]
    fn boundary_error_codes_are_accepted() {
        let mut value = 0u32;
        let ptr = core::ptr::addr_of_mut!(value);

        assert_eq!(unsafe { errseq_set(ptr, -1) }, 0);
        assert_eq!(raw(ptr), 1);

        // SAFETY: the test is not concurrent here and owns `value`; this is test setup, not an
        // errseq API operation.
        unsafe { ptr.write(0) };
        assert_eq!(unsafe { errseq_set(ptr, -(MAX_ERRNO_U32 as c_int)) }, 0);
        assert_eq!(raw(ptr), MAX_ERRNO_U32);
    }

    #[test]
    fn invalid_error_codes_warn_and_leave_value_unchanged() {
        let mut value = 0x1234_5678u32;
        let mut valid_value = 0u32;
        let ptr = core::ptr::addr_of_mut!(value);
        let valid_ptr = core::ptr::addr_of_mut!(valid_value);
        let old = raw(ptr);

        // SAFETY: KUnit runs this function on the test thread, so the current-test pointer is
        // valid whenever the test body is executing.
        let test = unsafe { bindings::kunit_get_current_test() };
        assert!(!test.is_null());
        // SAFETY: `test` is the current valid KUnit test object. No nested suppression is active.
        let suppressed = unsafe { bindings::kunit_start_suppress_warning(test) };
        assert!(!suppressed.is_null());

        let returns = (
            unsafe { errseq_set(valid_ptr, -1) },
            unsafe { errseq_set(ptr, 0) },
            unsafe { errseq_set(ptr, 1) },
            unsafe { errseq_set(ptr, -4096) },
            unsafe { errseq_set(ptr, c_int::MIN) },
        );

        // SAFETY: this ends the exact suppression scope started above on the same task.
        unsafe { bindings::kunit_end_suppress_warning(test, suppressed) };
        // SAFETY: the allocation remains owned by KUnit until test cleanup, so the count remains
        // readable after ending suppression as documented by the KUnit API.
        let warnings = unsafe { bindings::kunit_suppressed_warning_count(suppressed) };

        assert_eq!(returns, (0, old, old, old, old));
        assert_eq!(raw(valid_ptr), 1);
        assert_eq!(raw(ptr), old);
        if cfg!(CONFIG_BUG) {
            assert_eq!(warnings, 4);
        } else {
            assert_eq!(warnings, 0);
        }
    }

    unsafe extern "C" fn stress_writer(data: *mut c_void) -> c_int {
        let eseq = data.cast::<bindings::errseq_t>();

        // Write once before looking at the stop flag so even immediate stop delivery leaves a
        // valid error in the shared object.
        unsafe { errseq_set(eseq, -5) };
        for i in 0..100_000i32 {
            if unsafe { bindings::kthread_should_stop() } {
                return 1;
            }
            let err = if i & 1 == 0 { -5 } else { -22 };
            unsafe { errseq_set(eseq, err) };
            if i & 0xff == 0 {
                unsafe { bindings::msleep(1) };
            }
        }
        0
    }

    #[test]
    fn concurrent_set_and_advance_smoke_test_reports_only_valid_errors() {
        let mut value = 0u32;
        let mut since = 0u32;
        let ptr = core::ptr::addr_of_mut!(value);
        let since_ptr = core::ptr::addr_of_mut!(since);

        // SAFETY: the context is the raw errseq object itself. The object outlives the thread
        // because the thread is stopped before this stack frame can exit.
        let task = unsafe {
            bindings::kthread_create_on_cpu(
                Some(stress_writer),
                ptr.cast::<c_void>(),
                0,
                b"errseq_stress\0".as_ptr().cast(),
            )
        };
        assert!(!unsafe { bindings::IS_ERR(task.cast()) });

        since = unsafe { errseq_sample(ptr) };
        unsafe { bindings::wake_up_process(task) };

        let mut bad_results = 0;
        for i in 0..20_000 {
            if i & 0x3f == 0 {
                unsafe { bindings::msleep(1) };
            }
            let err = unsafe { errseq_check_and_advance(ptr, since_ptr) };
            if err != 0 && err != -5 && err != -22 {
                bad_results += 1;
            }
            if err != 0 && since & ERRSEQ_SEEN == 0 {
                bad_results += 1;
            }
        }

        // Do not assert before this point: `kthread_stop()` both prevents further access to the
        // stack object and synchronizes with the writer before it can go out of scope.
        unsafe { bindings::kthread_stop(task) };

        assert_eq!(bad_results, 0);
        let final_error = raw(ptr) & ERRNO_MASK;
        assert!(final_error == 5 || final_error == 22);
    }
}
