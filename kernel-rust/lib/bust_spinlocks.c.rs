// SPDX-License-Identifier: GPL-2.0

//! Generic bust_spinlocks implementation.
//!
//! Preserves Linux's deliberately minimal panic/oops bookkeeping: the counter is
//! updated without locking because this path is used while the system may already
//! be wedged.

use kernel::bindings;
use kernel::prelude::*;

/// Clear or restore the state that allows diagnostic output to proceed.
#[no_mangle]
pub extern "C" fn bust_spinlocks(yes: core::ffi::c_int) {
    // SAFETY: This matches the upstream intentionally lockless panic-time
    // counter. Valid use cannot overflow the kernel-wide counter; wrapping is
    // used only to avoid introducing a Rust overflow trap into an
    // upstream-undefined out-of-contract case.
    unsafe {
        if yes != 0 {
            bindings::oops_in_progress = bindings::oops_in_progress.wrapping_add(1);
        } else {
            bindings::console_unblank();
            bindings::oops_in_progress = bindings::oops_in_progress.wrapping_sub(1);
            if bindings::oops_in_progress == 0 {
                bindings::wake_up_klogd();
            }
        }
    }
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(bust_spinlocks_rust)]
mod tests {
    use super::*;
    use kernel::bindings;

    #[test]
    fn enter_and_exit_restore_counter() {
        // SAFETY: The test is single-threaded in normal KUnit execution and
        // restores the global before returning.
        unsafe {
            assert_eq!(bindings::oops_in_progress, 0);
        }

        bust_spinlocks(1);
        // SAFETY: Read-back of the global manipulated only by this test.
        unsafe {
            assert_eq!(bindings::oops_in_progress, 1);
        }

        bust_spinlocks(0);
        // SAFETY: Read-back after the paired exit operation.
        unsafe {
            assert_eq!(bindings::oops_in_progress, 0);
        }
    }

    #[test]
    fn nested_entrances_require_matching_exits() {
        // SAFETY: Paired operations are performed and restored by this test.
        unsafe {
            assert_eq!(bindings::oops_in_progress, 0);
        }

        bust_spinlocks(1);
        bust_spinlocks(1);
        // SAFETY: Read-back of the global manipulated only by this test.
        unsafe {
            assert_eq!(bindings::oops_in_progress, 2);
        }

        bust_spinlocks(0);
        // SAFETY: One exit must not yet return the global to zero.
        unsafe {
            assert_eq!(bindings::oops_in_progress, 1);
        }

        bust_spinlocks(0);
        // SAFETY: The final exit restores the initial state.
        unsafe {
            assert_eq!(bindings::oops_in_progress, 0);
        }
    }
}
