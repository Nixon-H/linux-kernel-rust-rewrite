// SPDX-License-Identifier: GPL-2.0
//! Source-level Rust implementation of drivers/media/dvb-frontends/cxd2880/cxd2880_io.c.

#![allow(missing_docs)]
#![allow(unsafe_op_in_unsafe_fn)]

use core::ffi::{c_int, c_void};

#[repr(C)]
pub struct Cxd2880RegValue {
    addr: u8,
    value: u8,
}

#[repr(C)]
pub struct Cxd2880Io {
    read_regs: unsafe extern "C" fn(*mut Cxd2880Io, c_int, u8, *mut u8, u32) -> c_int,
    write_regs: unsafe extern "C" fn(*mut Cxd2880Io, c_int, u8, *const u8, u32) -> c_int,
    write_reg: unsafe extern "C" fn(*mut Cxd2880Io, c_int, u8, u8) -> c_int,
    if_object: *mut c_void,
    i2c_address_sys: u8,
    i2c_address_demod: u8,
    slave_select: u8,
    _padding: [u8; 5],
    user: *mut c_void,
}

#[no_mangle]
pub unsafe extern "C" fn cxd2880_io_common_write_one_reg(
    io: *mut Cxd2880Io,
    tgt: c_int,
    sub_address: u8,
    data: u8,
) -> c_int {
    if io.is_null() {
        return -22;
    }
    ((*io).write_regs)(io, tgt, sub_address, &data as *const u8, 1)
}

#[no_mangle]
pub unsafe extern "C" fn cxd2880_io_set_reg_bits(
    io: *mut Cxd2880Io,
    tgt: c_int,
    sub_address: u8,
    mut data: u8,
    mask: u8,
) -> c_int {
    if io.is_null() {
        return -22;
    }
    if mask == 0x00 {
        return 0;
    }
    if mask != 0xff {
        let mut rdata: u8 = 0;
        let ret = ((*io).read_regs)(io, tgt, sub_address, &mut rdata, 1);
        if ret != 0 {
            return ret;
        }
        data = (data & mask) | (rdata & (mask ^ 0xff));
    }
    ((*io).write_reg)(io, tgt, sub_address, data)
}

#[no_mangle]
pub unsafe extern "C" fn cxd2880_io_write_multi_regs(
    io: *mut Cxd2880Io,
    tgt: c_int,
    reg_value: *const Cxd2880RegValue,
    size: u8,
) -> c_int {
    if io.is_null() {
        return -22;
    }
    let mut i: u8 = 0;
    while i < size {
        let entry = &*reg_value.add(i as usize);
        let ret = ((*io).write_reg)(io, tgt, entry.addr, entry.value);
        if ret != 0 {
            return ret;
        }
        i += 1;
    }
    0
}
