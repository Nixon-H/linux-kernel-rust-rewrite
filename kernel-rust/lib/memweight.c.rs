// SPDX-License-Identifier: GPL-2.0-only
//! Source-level Rust implementation of lib/memweight.c.

#![allow(missing_docs)]
#![allow(unsafe_op_in_unsafe_fn)]

use core::ffi::{c_int, c_uint, c_ulong};

const BITS_PER_LONG: usize = 64;

extern "C" {
    fn __sw_hweight32(w: c_uint) -> c_uint;
    fn __bitmap_weight(bitmap: *const c_ulong, bits: c_uint) -> c_int;
}

#[no_mangle]
pub unsafe extern "C" fn memweight(ptr: *const core::ffi::c_void, bytes: usize) -> usize {
    let mut ret: usize = 0;
    let mut bytes = bytes;
    let mut bitmap = ptr as *const u8;

    while bytes > 0 && (bitmap as usize) % core::mem::size_of::<c_ulong>() != 0 {
        ret = ret.wrapping_add(__sw_hweight32(*bitmap as c_uint) as usize);
        bytes = bytes.wrapping_sub(1);
        bitmap = bitmap.wrapping_add(1);
    }

    let longs = bytes / core::mem::size_of::<c_ulong>();
    if longs != 0 {
        if longs >= (i32::MAX as usize / BITS_PER_LONG) {
            core::hint::unreachable_unchecked();
        }
        ret = ret.wrapping_add(
            __bitmap_weight(bitmap as *const c_ulong, longs.wrapping_mul(BITS_PER_LONG) as c_uint) as usize,
        );
        bytes = bytes.wrapping_sub(longs.wrapping_mul(core::mem::size_of::<c_ulong>()));
        bitmap = bitmap.wrapping_add(longs.wrapping_mul(core::mem::size_of::<c_ulong>()));
    }

    while bytes > 0 {
        ret = ret.wrapping_add(__sw_hweight32(*bitmap as c_uint) as usize);
        bytes = bytes.wrapping_sub(1);
        bitmap = bitmap.wrapping_add(1);
    }
    ret
}

kernel::export_c_symbol_gpl!(memweight);
