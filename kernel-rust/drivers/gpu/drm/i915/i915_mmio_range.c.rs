// SPDX-License-Identifier: MIT
//! Source-level Rust implementation of drivers/gpu/drm/i915/i915_mmio_range.c.

#![allow(missing_docs)]
#![allow(improper_ctypes)]
#![allow(unsafe_op_in_unsafe_fn)]

#[repr(C)]
pub struct I915MmioRange {
    pub start: u32,
    pub end: u32,
}

#[no_mangle]
pub unsafe extern "C" fn i915_mmio_range_table_contains(
    addr: u32,
    mut table: *const I915MmioRange,
) -> bool {
    while (*table).start != 0 || (*table).end != 0 {
        if addr >= (*table).start && addr <= (*table).end {
            return true;
        }
        table = table.add(1);
    }
    false
}
