// SPDX-License-Identifier: GPL-2.0-only
//! Strict pure-Rust migration of `lib/devmem_is_allowed.c`.
//!
//! Based on arch/arm64/mm/mmap.c
//! Copyright (C) 2020 Google, Inc.
//! Copyright (C) 2012 ARM Ltd.

use kernel::prelude::*;
use kernel::ffi::{c_int,c_ulong};
use kernel::bindings;

#[inline(always)]
fn devmem_decision(exclusive: bool, ram: bool) -> c_int {
    if exclusive {
        0
    } else if !ram {
        1
    } else {
        0
    }
}

/// Checks whether /dev/mem access to a physical page frame is allowed.
#[no_mangle]
pub extern "C" fn devmem_is_allowed(pfn: c_ulong) -> c_int {
    let phys = (pfn as bindings::phys_addr_t) << bindings::PAGE_SHIFT;
    devmem_decision(
        unsafe { bindings::iomem_is_exclusive(phys) },
        unsafe { bindings::page_is_ram(pfn) } != 0,
    )
}

#[kunit_tests(devmem_is_allowed_rust)]
mod tests {
    use super::*;

    #[test]
    fn truth_table_is_exact() {
        assert_eq!(devmem_decision(true, true), 0);
        assert_eq!(devmem_decision(true, false), 0);
        assert_eq!(devmem_decision(false, false), 1);
        assert_eq!(devmem_decision(false, true), 0);
    }

    #[test]
    fn exported_entry_is_callable() {
        let r = devmem_is_allowed(0);
        assert!(r == 0 || r == 1);
    }
}
