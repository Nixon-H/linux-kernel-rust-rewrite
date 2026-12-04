// SPDX-License-Identifier: GPL-2.0-only

//! Rust implementation of the kernel errseq error-sequence helpers.

use core::sync::atomic::{AtomicU32, Ordering};
use kernel::prelude::*;

const ERRSEQ_SHIFT: u32 = 12;
const ERRSEQ_SEEN: u32 = 1 << ERRSEQ_SHIFT;
const ERRNO_MASK: u32 = ERRSEQ_SEEN - 1;
const ERRSEQ_CTR_INC: u32 = 1 << (ERRSEQ_SHIFT + 1);

#[inline]
fn atomic_errseq(eseq: *mut u32) -> &'static AtomicU32 {
    // SAFETY: `errseq_t` is `u32`, and `AtomicU32` has the same size and alignment as `u32`.
    // The pointer is a valid errseq object under the upstream API contract. Atomic operations
    // are the correct synchronization mechanism for this shared word.
    unsafe { &*eseq.cast::<AtomicU32>() }
}

/// Set an errseq value for later reporting.
///
/// # Safety
///
/// `eseq` must point to a valid, live `errseq_t`. It may be shared concurrently according to
/// the upstream atomic errseq API contract.
#[export]
pub unsafe extern "C" fn errseq_set(eseq: *mut u32, err: i32) -> u32 {
    let atomic = atomic_errseq(eseq);
    let mut old = atomic.load(Ordering::Acquire);

    let neg_err = err.wrapping_neg() as u32;
    if kernel::warn_on!(err == 0 || neg_err > ERRNO_MASK) {
        return old;
    }

    loop {
        let mut new = (old & !(ERRNO_MASK | ERRSEQ_SEEN)) | neg_err;
        if old & ERRSEQ_SEEN != 0 {
            new = new.wrapping_add(ERRSEQ_CTR_INC);
        }
        if new == old {
            return new;
        }

        match atomic.compare_exchange(old, new, Ordering::AcqRel, Ordering::Acquire) {
            Ok(_) => return old,
            Err(cur) if cur == new => return cur,
            Err(cur) => old = cur,
        }
    }
}

/// Sample the current errseq value.
///
/// # Safety
///
/// `eseq` must point to a valid, live `errseq_t` using the upstream synchronization contract.
#[export]
pub unsafe extern "C" fn errseq_sample(eseq: *mut u32) -> u32 {
    let old = atomic_errseq(eseq).load(Ordering::Acquire);
    if old & ERRSEQ_SEEN == 0 {
        0
    } else {
        old
    }
}

/// Check whether an error occurred since a prior sample.
///
/// # Safety
///
/// `eseq` must point to a valid, live `errseq_t` using the upstream synchronization contract.
#[export]
pub unsafe extern "C" fn errseq_check(eseq: *mut u32, since: u32) -> i32 {
    let cur = atomic_errseq(eseq).load(Ordering::Acquire);
    if cur == since {
        0
    } else {
        -(cur & ERRNO_MASK) as i32
    }
}

/// Check an errseq value and advance a caller-owned sample point.
///
/// # Safety
///
/// `eseq` must point to a valid, live `errseq_t`. `since` must point to writable memory owned by
/// the caller; synchronization of concurrent `since` accesses is the caller's responsibility, as
/// documented by the upstream API.
#[export]
pub unsafe extern "C" fn errseq_check_and_advance(eseq: *mut u32, since: *mut u32) -> i32 {
    let atomic = atomic_errseq(eseq);
    let mut old = atomic.load(Ordering::Acquire);

    while old != unsafe { since.read() } {
        let new = old | ERRSEQ_SEEN;
        if new != old {
            match atomic.compare_exchange(old, new, Ordering::AcqRel, Ordering::Acquire) {
                Ok(_) => {}
                Err(cur) => {
                    old = cur;
                    continue;
                }
            }
        }
        unsafe { since.write(new) };
        return -(new & ERRNO_MASK) as i32;
    }

    0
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

    #[test]
    fn records_and_reports_errors() {
        let mut value = 0u32;
        let ptr = core::ptr::addr_of_mut!(value);
        assert_eq!(unsafe { errseq_sample(ptr) }, 0);
        unsafe { errseq_set(ptr, -5) };
        let sample = unsafe { errseq_sample(ptr) };
        assert_eq!(sample, 0);
        assert_eq!(unsafe { errseq_check(ptr, sample) }, -5);
    }

    #[test]
    fn advance_marks_seen_and_reports_once() {
        let mut value = 0u32;
        let mut since = 0u32;
        let ptr = core::ptr::addr_of_mut!(value);
        let since_ptr = core::ptr::addr_of_mut!(since);
        unsafe { errseq_set(ptr, -22) };
        assert_eq!(unsafe { errseq_check_and_advance(ptr, since_ptr) }, -22);
        assert_eq!(unsafe { errseq_check_and_advance(ptr, since_ptr) }, 0);
        assert_ne!(since & ERRSEQ_SEEN, 0);
    }

    #[test]
    fn invalid_error_is_rejected() {
        let mut value = 7u32;
        let ptr = core::ptr::addr_of_mut!(value);
        unsafe { errseq_set(ptr, 0) };
        assert_eq!(value, 7);
    }
}
