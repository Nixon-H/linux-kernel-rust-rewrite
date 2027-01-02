// SPDX-License-Identifier: GPL-2.0
//! Source-level Rust implementation of drivers/media/dvb-frontends/cxd2880/cxd2880_devio_spi.c.

#![allow(missing_docs)]
#![allow(unsafe_op_in_unsafe_fn)]

use core::ffi::{c_int, c_void};

const CXD2880_IO_TGT_SYS: c_int = 0;
const BURST_WRITE_MAX: usize = 128;

#[repr(C)]
pub struct Cxd2880Spi {
    read: unsafe extern "C" fn(*mut Cxd2880Spi, *const u8, u32) -> c_int,
    write: unsafe extern "C" fn(*mut Cxd2880Spi, *const u8, u32) -> c_int,
    write_read: unsafe extern "C" fn(*mut Cxd2880Spi, *const u8, u32, *mut u8, u32) -> c_int,
    flags: u32,
    _padding: [u8; 4],
    user: *mut c_void,
}

type IoReadRegs = unsafe extern "C" fn(*mut Cxd2880Io, c_int, u8, *mut u8, u32) -> c_int;
type IoWriteRegs = unsafe extern "C" fn(*mut Cxd2880Io, c_int, u8, *const u8, u32) -> c_int;
type IoWriteReg = unsafe extern "C" fn(*mut Cxd2880Io, c_int, u8, u8) -> c_int;

#[repr(C)]
pub struct Cxd2880Io {
    read_regs: IoReadRegs,
    write_regs: IoWriteRegs,
    write_reg: IoWriteReg,
    if_object: *mut c_void,
    i2c_address_sys: u8,
    i2c_address_demod: u8,
    slave_select: u8,
    _padding: [u8; 5],
    user: *mut c_void,
}

unsafe extern "C" {
    fn cxd2880_io_common_write_one_reg(
        io: *mut Cxd2880Io,
        tgt: c_int,
        sub_address: u8,
        data: u8,
    ) -> c_int;
}

unsafe extern "C" fn cxd2880_io_spi_read_reg(
    io: *mut Cxd2880Io,
    tgt: c_int,
    sub_address: u8,
    data: *mut u8,
    size: u32,
) -> c_int {
    let mut send_data = core::mem::MaybeUninit::<[u8; 6]>::uninit();
    let s = send_data.as_mut_ptr() as *mut u8;
    let mut read_data_top = data;
    let mut sub_address = sub_address;
    let mut size = size;

    if io.is_null() || (*io).if_object.is_null() || data.is_null() {
        return -22;
    }
    if (sub_address as u32).wrapping_add(size) > 0x100 {
        return -22;
    }
    let spi = (*io).if_object as *mut Cxd2880Spi;
    *s = if tgt == CXD2880_IO_TGT_SYS { 0x0b } else { 0x0a };
    *s.add(3) = 0;
    *s.add(4) = 0;
    *s.add(5) = 0;
    while size > 0 {
        *s.add(1) = sub_address;
        let count = if size > 255 { 255 } else { size as u8 };
        *s.add(2) = count;
        let ret = ((*spi).write_read)(spi, s, 6, read_data_top, count as u32);
        if ret != 0 {
            return ret;
        }
        sub_address = sub_address.wrapping_add(count);
        read_data_top = read_data_top.add(count as usize);
        size = size.wrapping_sub(count as u32);
    }
    0
}

unsafe extern "C" fn cxd2880_io_spi_write_reg(
    io: *mut Cxd2880Io,
    tgt: c_int,
    sub_address: u8,
    data: *const u8,
    size: u32,
) -> c_int {
    let mut send_data = core::mem::MaybeUninit::<[u8; BURST_WRITE_MAX + 4]>::uninit();
    let s = send_data.as_mut_ptr() as *mut u8;
    let mut write_data_top = data;
    let mut sub_address = sub_address;
    let mut size = size;

    if io.is_null() || (*io).if_object.is_null() || data.is_null() {
        return -22;
    }
    if size > BURST_WRITE_MAX as u32 {
        return -22;
    }
    if (sub_address as u32).wrapping_add(size) > 0x100 {
        return -22;
    }
    let spi = (*io).if_object as *mut Cxd2880Spi;
    *s = if tgt == CXD2880_IO_TGT_SYS { 0x0f } else { 0x0e };
    while size > 0 {
        *s.add(1) = sub_address;
        let count = if size > 255 { 255 } else { size as u8 };
        *s.add(2) = count;
        let n = count as usize;
        core::ptr::copy_nonoverlapping(write_data_top, s.add(3), n);
        let ret = if tgt == CXD2880_IO_TGT_SYS {
            *s.add(3 + n) = 0x00;
            ((*spi).write)(spi, s, count as u32 + 4)
        } else {
            ((*spi).write)(spi, s, count as u32 + 3)
        };
        if ret != 0 {
            return ret;
        }
        sub_address = sub_address.wrapping_add(count);
        write_data_top = write_data_top.add(n);
        size = size.wrapping_sub(count as u32);
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn cxd2880_io_spi_create(
    io: *mut Cxd2880Io,
    spi: *mut Cxd2880Spi,
    slave_select: u8,
) -> c_int {
    if io.is_null() || spi.is_null() {
        return -22;
    }
    (*io).read_regs = cxd2880_io_spi_read_reg;
    (*io).write_regs = cxd2880_io_spi_write_reg;
    (*io).write_reg = cxd2880_io_common_write_one_reg;
    (*io).if_object = spi as *mut c_void;
    (*io).i2c_address_sys = 0;
    (*io).i2c_address_demod = 0;
    (*io).slave_select = slave_select;
    0
}
