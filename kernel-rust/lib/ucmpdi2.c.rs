// SPDX-License-Identifier: GPL-2.0-or-later
//! Source-level Rust implementation of lib/ucmpdi2.c.

#![allow(missing_docs)]
#![allow(improper_ctypes)]
#![allow(unsafe_op_in_unsafe_fn)]

use kernel::ffi::c_int;
use kernel::prelude::*;

/// Exact upstream unsigned `__ucmpdi2` comparison result.
#[no_mangle]
pub extern "C" fn __ucmpdi2(a: u64, b: u64) -> c_int {
    let a_high = (a >> 32) as u32;
    let b_high = (b >> 32) as u32;
    if a_high < b_high {
        return 0;
    }
    if a_high > b_high {
        return 2;
    }
    let a_low = a as u32;
    let b_low = b as u32;
    if a_low < b_low {
        return 0;
    }
    if a_low > b_low {
        return 2;
    }
    1
}

kernel::export_c_symbol!(__ucmpdi2);

#[kunit_tests(ucmpdi2_rust)]
mod tests {
    use super::*;

    #[test]
    fn exact_edge_and_wrapping_semantics() {
        for (a, b, r) in [
            (0i64, 0i64, 1isize),
            (-1, 0, 2),
            (0, -1, 0),
            (i64::MIN, i64::MAX, 2),
            (i64::MAX, i64::MIN, 0),
            (1, -1, 0),
        ] {
            assert_eq!(__ucmpdi2(a as u64, b as u64) as isize, r);
        }
    }
}
