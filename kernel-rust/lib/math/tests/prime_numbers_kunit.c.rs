// SPDX-License-Identifier: GPL-2.0-only
/*
 * Prime number library KUnit test, migrated from
 * lib/math/tests/prime_numbers_kunit.c.
 *
 * Transcription adaptations (documented):
 * - slow_is_prime_number/with_primes are exported by the migrated
 *   implementation through prime_numbers_private.h, which is not in the
 *   bindgen input; declared extern here exactly as upstream includes the
 *   private header.
 * - The suite_exit bitmap dump is informational-only (no assertions);
 *   not transcribed. Check coverage identical: the single test case
 *   cross-validates slow_is_prime_number vs is_prime_number over all
 *   x in 2..65536 and chains next_prime_number across every prime.
 */

//! Prime number library KUnit test.

use kernel::prelude::*;

unsafe extern "C" {
    fn slow_is_prime_number(x: kernel::ffi::c_ulong) -> bool;
    fn is_prime_number(x: kernel::ffi::c_ulong) -> bool;
    fn next_prime_number(x: kernel::ffi::c_ulong) -> kernel::ffi::c_ulong;
}

#[kunit_tests(math_prime_numbers_rust)]
mod tests {
    use super::*;

    #[test]
    fn prime_numbers_test() {
        const MAX: usize = 65536;
        let mut failures = 0u32;
        let mut last: usize = 0;
        let mut x: usize = 2;
        while x < MAX {
            let slow = unsafe { slow_is_prime_number(x) };
            let fast = unsafe { is_prime_number(x) };
            if slow != fast {
                failures += 1;
            }
            if slow {
                let next = unsafe { next_prime_number(last) };
                if next != x {
                    failures += 1;
                }
                last = next;
            }
            x += 1;
        }
        assert_eq!(failures, 0);
    }
}

struct PrimeNumbersKunitRust;

impl kernel::Module for PrimeNumbersKunitRust {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(PrimeNumbersKunitRust)
    }
}

module! {
    type: PrimeNumbersKunitRust,
    name: "prime_numbers_kunit",
    authors: ["Intel Corporation"],
    description: "Prime number library",
    license: "GPL",
}
