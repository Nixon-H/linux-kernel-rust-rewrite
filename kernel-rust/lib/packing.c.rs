// SPDX-License-Identifier: BSD-3-Clause OR GPL-2.0
//! Source-level Rust implementation of lib/packing.c.

#![allow(missing_docs)]
#![allow(unsafe_op_in_unsafe_fn)]

use core::ffi::{c_int, c_void};

const EINVAL: c_int = -22;
const ERANGE: c_int = -34;
const BITS_PER_BYTE: usize = 8;
const QUIRK_MSB_ON_THE_RIGHT: u8 = 1 << 0;
const QUIRK_LITTLE_ENDIAN: u8 = 1 << 1;
const QUIRK_LSW32_IS_FIRST: u8 = 1 << 2;
const PACK: c_int = 0;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct PackedFieldU8 {
    pub startbit: u8,
    pub endbit: u8,
    pub offset: u8,
    pub size: u8,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct PackedFieldU16 {
    pub startbit: u16,
    pub endbit: u16,
    pub offset: u16,
    pub size: u16,
}

extern "C" {
    static byte_rev_table: [u8; 256];
}

#[inline]
fn genmask(high: usize, low: usize) -> u64 {
    let upper = if high >= 63 {
        u64::MAX
    } else {
        (1u64).wrapping_shl(high.wrapping_add(1) as u32).wrapping_sub(1)
    };
    let lower = if low == 0 {
        0
    } else {
        (1u64).wrapping_shl(low as u32).wrapping_sub(1)
    };
    upper & !lower
}

#[inline]
fn bitrev8(v: u64) -> u64 {
    unsafe { *byte_rev_table.as_ptr().add((v as u8) as usize) as u64 }
}

#[inline]
fn calculate_box_addr(box_: usize, len: usize, quirks: u8) -> usize {
    let this_group = box_ / 4;
    let offset_of_group = if (quirks & QUIRK_LSW32_IS_FIRST) != 0 {
        this_group.wrapping_mul(4)
    } else {
        len.wrapping_sub(this_group.wrapping_add(1).wrapping_mul(4))
    };
    let group_size = core::cmp::min(4, len.wrapping_sub(offset_of_group));
    let offset_in_group = if (quirks & QUIRK_LITTLE_ENDIAN) != 0 {
        box_.wrapping_sub(this_group.wrapping_mul(4))
    } else {
        group_size
            .wrapping_sub(box_.wrapping_sub(this_group.wrapping_mul(4)))
            .wrapping_sub(1)
    };
    offset_of_group.wrapping_add(offset_in_group)
}

unsafe fn __pack(
    pbuf: *mut c_void,
    uval: u64,
    startbit: usize,
    endbit: usize,
    pbuflen: usize,
    quirks: u8,
) {
    let plogical_first_u8 = (startbit / BITS_PER_BYTE) as c_int;
    let plogical_last_u8 = (endbit / BITS_PER_BYTE) as c_int;
    let mut box_: c_int = plogical_first_u8;
    while box_ >= plogical_last_u8 {
        let b = box_ as usize;
        let box_start_bit = if box_ == plogical_first_u8 {
            startbit % BITS_PER_BYTE
        } else {
            7
        };
        let box_end_bit = if box_ == plogical_last_u8 {
            endbit % BITS_PER_BYTE
        } else {
            0
        };
        let proj_start_bit = b
            .wrapping_mul(BITS_PER_BYTE)
            .wrapping_add(box_start_bit)
            .wrapping_sub(endbit);
        let proj_end_bit = b
            .wrapping_mul(BITS_PER_BYTE)
            .wrapping_add(box_end_bit)
            .wrapping_sub(endbit);
        let proj_mask = genmask(proj_start_bit, proj_end_bit);
        let mut box_mask = genmask(box_start_bit, box_end_bit) as u8;
        let box_addr = calculate_box_addr(b, pbuflen, quirks);

        let mut pval = (uval & proj_mask).wrapping_shr(proj_end_bit as u32);
        pval = pval.wrapping_shl(box_end_bit as u32);
        if (quirks & QUIRK_MSB_ON_THE_RIGHT) != 0 {
            pval = bitrev8(pval);
            box_mask = bitrev8(box_mask as u64) as u8;
        }
        let cell = (pbuf as *mut u8).add(box_addr);
        *cell &= !box_mask;
        *cell |= pval as u8;
        box_ = box_.wrapping_sub(1);
    }
}

#[no_mangle]
pub unsafe extern "C" fn pack(
    pbuf: *mut c_void,
    uval: u64,
    startbit: usize,
    endbit: usize,
    pbuflen: usize,
    quirks: u8,
) -> c_int {
    if startbit < endbit || startbit >= BITS_PER_BYTE.wrapping_mul(pbuflen) {
        return EINVAL;
    }
    if startbit.wrapping_sub(endbit) >= 64 {
        return ERANGE;
    }
    __pack(pbuf, uval, startbit, endbit, pbuflen, quirks);
    0
}

unsafe fn __unpack(
    pbuf: *const c_void,
    uval: *mut u64,
    startbit: usize,
    endbit: usize,
    pbuflen: usize,
    quirks: u8,
) {
    let plogical_first_u8 = (startbit / BITS_PER_BYTE) as c_int;
    let plogical_last_u8 = (endbit / BITS_PER_BYTE) as c_int;
    *uval = 0;
    let mut box_: c_int = plogical_first_u8;
    while box_ >= plogical_last_u8 {
        let b = box_ as usize;
        let box_start_bit = if box_ == plogical_first_u8 {
            startbit % BITS_PER_BYTE
        } else {
            7
        };
        let box_end_bit = if box_ == plogical_last_u8 {
            endbit % BITS_PER_BYTE
        } else {
            0
        };
        let proj_start_bit = b
            .wrapping_mul(BITS_PER_BYTE)
            .wrapping_add(box_start_bit)
            .wrapping_sub(endbit);
        let proj_end_bit = b
            .wrapping_mul(BITS_PER_BYTE)
            .wrapping_add(box_end_bit)
            .wrapping_sub(endbit);
        let proj_mask = genmask(proj_start_bit, proj_end_bit);
        let box_mask = genmask(box_start_bit, box_end_bit) as u8;
        let box_addr = calculate_box_addr(b, pbuflen, quirks);

        let mut pval = *(pbuf as *const u8).add(box_addr) as u64;
        if (quirks & QUIRK_MSB_ON_THE_RIGHT) != 0 {
            pval = bitrev8(pval);
        }
        pval &= box_mask as u64;
        pval = pval.wrapping_shr(box_end_bit as u32);
        pval = pval.wrapping_shl(proj_end_bit as u32);
        *uval &= !proj_mask;
        *uval |= pval;
        box_ = box_.wrapping_sub(1);
    }
}

#[no_mangle]
pub unsafe extern "C" fn unpack(
    pbuf: *const c_void,
    uval: *mut u64,
    startbit: usize,
    endbit: usize,
    pbuflen: usize,
    quirks: u8,
) -> c_int {
    if startbit < endbit || startbit >= BITS_PER_BYTE.wrapping_mul(pbuflen) {
        return EINVAL;
    }
    let value_width = startbit.wrapping_sub(endbit).wrapping_add(1);
    if value_width > 64 {
        return ERANGE;
    }
    __unpack(pbuf, uval, startbit, endbit, pbuflen, quirks);
    0
}

#[no_mangle]
pub unsafe extern "C" fn packing(
    pbuf: *mut c_void,
    uval: *mut u64,
    startbit: c_int,
    endbit: c_int,
    pbuflen: usize,
    op: c_int,
    quirks: u8,
) -> c_int {
    if op == PACK {
        pack(
            pbuf,
            *uval,
            startbit as usize,
            endbit as usize,
            pbuflen,
            quirks,
        )
    } else {
        unpack(
            pbuf,
            uval,
            startbit as usize,
            endbit as usize,
            pbuflen,
            quirks,
        )
    }
}

unsafe fn ustruct_field_to_u64(
    ustruct: *const c_void,
    field_offset: usize,
    field_size: usize,
) -> u64 {
    let p = (ustruct as *const u8).add(field_offset);
    match field_size {
        1 => core::ptr::read_unaligned(p) as u64,
        2 => core::ptr::read_unaligned(p as *const u16) as u64,
        4 => core::ptr::read_unaligned(p as *const u32) as u64,
        _ => core::ptr::read_unaligned(p as *const u64),
    }
}

unsafe fn u64_to_ustruct_field(
    ustruct: *mut c_void,
    field_offset: usize,
    field_size: usize,
    uval: u64,
) {
    let p = (ustruct as *mut u8).add(field_offset);
    match field_size {
        1 => core::ptr::write_unaligned(p, uval as u8),
        2 => core::ptr::write_unaligned(p as *mut u16, uval as u16),
        4 => core::ptr::write_unaligned(p as *mut u32, uval as u32),
        _ => core::ptr::write_unaligned(p as *mut u64, uval),
    }
}

#[no_mangle]
pub unsafe extern "C" fn pack_fields_u8(
    pbuf: *mut c_void,
    pbuflen: usize,
    ustruct: *const c_void,
    fields: *const PackedFieldU8,
    num_fields: usize,
    quirks: u8,
) {
    let mut i = 0usize;
    while i < num_fields {
        let field = fields.add(i);
        let uval = ustruct_field_to_u64(
            ustruct,
            (*field).offset as usize,
            (*field).size as usize,
        );
        __pack(
            pbuf,
            uval,
            (*field).startbit as usize,
            (*field).endbit as usize,
            pbuflen,
            quirks,
        );
        i = i.wrapping_add(1);
    }
}

#[no_mangle]
pub unsafe extern "C" fn pack_fields_u16(
    pbuf: *mut c_void,
    pbuflen: usize,
    ustruct: *const c_void,
    fields: *const PackedFieldU16,
    num_fields: usize,
    quirks: u8,
) {
    let mut i = 0usize;
    while i < num_fields {
        let field = fields.add(i);
        let uval = ustruct_field_to_u64(
            ustruct,
            (*field).offset as usize,
            (*field).size as usize,
        );
        __pack(
            pbuf,
            uval,
            (*field).startbit as usize,
            (*field).endbit as usize,
            pbuflen,
            quirks,
        );
        i = i.wrapping_add(1);
    }
}

#[no_mangle]
pub unsafe extern "C" fn unpack_fields_u8(
    pbuf: *const c_void,
    pbuflen: usize,
    ustruct: *mut c_void,
    fields: *const PackedFieldU8,
    num_fields: usize,
    quirks: u8,
) {
    let mut i = 0usize;
    while i < num_fields {
        let field = fields.add(i);
        let mut uval = 0u64;
        __unpack(
            pbuf,
            &mut uval,
            (*field).startbit as usize,
            (*field).endbit as usize,
            pbuflen,
            quirks,
        );
        u64_to_ustruct_field(
            ustruct,
            (*field).offset as usize,
            (*field).size as usize,
            uval,
        );
        i = i.wrapping_add(1);
    }
}

#[no_mangle]
pub unsafe extern "C" fn unpack_fields_u16(
    pbuf: *const c_void,
    pbuflen: usize,
    ustruct: *mut c_void,
    fields: *const PackedFieldU16,
    num_fields: usize,
    quirks: u8,
) {
    let mut i = 0usize;
    while i < num_fields {
        let field = fields.add(i);
        let mut uval = 0u64;
        __unpack(
            pbuf,
            &mut uval,
            (*field).startbit as usize,
            (*field).endbit as usize,
            pbuflen,
            quirks,
        );
        u64_to_ustruct_field(
            ustruct,
            (*field).offset as usize,
            (*field).size as usize,
            uval,
        );
        i = i.wrapping_add(1);
    }
}

kernel::export_c_symbol!(pack);
kernel::export_c_symbol!(unpack);
kernel::export_c_symbol!(packing);
kernel::export_c_symbol!(pack_fields_u8);
kernel::export_c_symbol!(pack_fields_u16);
kernel::export_c_symbol!(unpack_fields_u8);
kernel::export_c_symbol!(unpack_fields_u16);
