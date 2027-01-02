// SPDX-License-Identifier: GPL-2.0-or-later
//! Source-level Rust implementation of lib/stmp_device.c.

#![allow(missing_docs)]
#![allow(unsafe_op_in_unsafe_fn)]

use core::ffi::c_void;
use kernel::ffi::{c_char, c_int, c_uint, c_ulong};

const STMP_MODULE_CLKGATE: c_uint = 1 << 30;
const STMP_MODULE_SFTRST: c_uint = 1 << 31;
const STMP_OFFSET_REG_SET: isize = 0x4;
const STMP_OFFSET_REG_CLR: isize = 0x8;

extern "C" {
    fn __const_udelay(xloops: c_ulong);
    fn _printk(fmt: *const c_char, ...);
}

#[inline]
unsafe fn readl(addr: *mut c_void) -> c_uint {
    core::ptr::read_volatile(addr as *const c_uint)
}

#[inline]
unsafe fn writel(val: c_uint, addr: *mut c_void) {
    core::ptr::write_volatile(addr as *mut c_uint, val);
}

#[inline]
unsafe fn udelay_one() {
    __const_udelay(0x10c7);
}

unsafe fn stmp_clear_poll_bit(addr: *mut c_void, mask: c_uint) -> c_int {
    let mut timeout: c_int = 0x400;
    writel(mask, addr.offset(STMP_OFFSET_REG_CLR));
    udelay_one();
    loop {
        if (readl(addr) & mask) == 0 {
            break;
        }
        timeout = timeout.wrapping_sub(1);
        if timeout == 0 {
            break;
        }
    }
    (timeout == 0) as c_int
}

#[no_mangle]
pub unsafe extern "C" fn stmp_reset_block(reset_addr: *mut c_void) -> c_int {
    let mut timeout: c_int = 0x400;
    let ret = stmp_clear_poll_bit(reset_addr, STMP_MODULE_SFTRST);
    if ret != 0 {
        return error(reset_addr);
    }
    writel(STMP_MODULE_CLKGATE, reset_addr.offset(STMP_OFFSET_REG_CLR));
    writel(STMP_MODULE_SFTRST, reset_addr.offset(STMP_OFFSET_REG_SET));
    udelay_one();
    loop {
        if (readl(reset_addr) & STMP_MODULE_CLKGATE) != 0 {
            break;
        }
        timeout = timeout.wrapping_sub(1);
        if timeout == 0 {
            break;
        }
    }
    if timeout == 0 {
        return error(reset_addr);
    }
    let ret = stmp_clear_poll_bit(reset_addr, STMP_MODULE_SFTRST);
    if ret != 0 {
        return error(reset_addr);
    }
    let ret = stmp_clear_poll_bit(reset_addr, STMP_MODULE_CLKGATE);
    if ret != 0 {
        return error(reset_addr);
    }
    0
}

#[inline]
unsafe fn error(reset_addr: *mut c_void) -> c_int {
    _printk(
        b"%s(%p): module reset timeout\n\0".as_ptr() as *const c_char,
        b"stmp_reset_block\0".as_ptr() as *const c_char,
        reset_addr,
    );
    -110
}

kernel::export_c_symbol!(stmp_reset_block);
