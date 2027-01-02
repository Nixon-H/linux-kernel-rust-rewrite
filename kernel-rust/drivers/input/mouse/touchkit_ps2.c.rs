// SPDX-License-Identifier: GPL-2.0-or-later
//! Source-level Rust implementation of drivers/input/mouse/touchkit_ps2.c.

#![allow(missing_docs)]
#![allow(unsafe_op_in_unsafe_fn)]

use core::ffi::c_void;
use kernel::bindings;
use kernel::ffi::{c_char, c_int, c_uint};

#[repr(C)]
pub struct Psmouse {
    private: *mut c_void,
    dev: *mut bindings::input_dev,
    _pad0: [u8; 0x80],
    vendor: *const c_char,
    name: *const c_char,
    protocol: *const c_void,
    packet: [u8; 8],
    badbyte: u8,
    pktcnt: u8,
    pktsize: u8,
    _pad1: [u8; 0x9d],
    protocol_handler: Option<unsafe extern "C" fn(*mut Psmouse) -> c_int>,
}

const _: [(); 0x90] = [(); core::mem::offset_of!(Psmouse, vendor)];
const _: [(); 0xa8] = [(); core::mem::offset_of!(Psmouse, packet)];
const _: [(); 0xb1] = [(); core::mem::offset_of!(Psmouse, pktcnt)];
const _: [(); 0x150] = [(); core::mem::offset_of!(Psmouse, protocol_handler)];

extern "C" {
    fn ps2_command(ps2dev: *mut c_void, param: *mut u8, command: c_int) -> c_int;
    fn input_set_abs_params(
        dev: *mut c_void,
        axis: c_uint,
        min: c_int,
        max: c_int,
        fuzz: c_int,
        flat: c_int,
    );
    fn input_event(
        dev: *mut c_void,
        type_: c_uint,
        code: c_uint,
        value: c_int,
    );
}

unsafe extern "C" fn touchkit_ps2_process_byte(psmouse: *mut Psmouse) -> c_int {
    if (*psmouse).pktcnt != 5 {
        return 1;
    }
    let packet = (*psmouse).packet.as_ptr();
    let dev = (*psmouse).dev;
    let x = ((*packet.add(1) as i32) << 7) | (*packet.add(2) as i32);
    let y = ((*packet.add(3) as i32) << 7) | (*packet.add(4) as i32);
    input_event(dev as *mut c_void, 3, 0, x);
    input_event(dev as *mut c_void, 3, 1, y);
    input_event(dev as *mut c_void, 1, 0x14a, (*packet & 1) as c_int);
    input_event(dev as *mut c_void, 0, 0, 0);
    2
}

#[no_mangle]
pub unsafe extern "C" fn touchkit_ps2_detect(psmouse: *mut Psmouse, set_properties: bool) -> c_int {
    let dev = (*psmouse).dev;
    let mut param = [0u8; 3];
    param[0] = 1;
    param[1] = b'A';
    let command: c_int = (2 << 12) | (3 << 8) | 0x0a;
    if ps2_command(
        (psmouse as *mut u8).add(0x10) as *mut c_void,
        param.as_mut_ptr(),
        command,
    ) != 0
    {
        return -19;
    }
    if param[0] != 0x0a || param[1] != 0x01 || param[2] != b'A' {
        return -19;
    }
    if set_properties {
        (*dev).evbit[0] = (1 << 1) | (1 << 3);
        (*dev).keybit[4] = 0;
        (*dev).keybit[5] = 1 << 0x14a % 64;
        input_set_abs_params(dev as *mut c_void, 0, 0, 0x7ff, 0, 0);
        input_set_abs_params(dev as *mut c_void, 1, 0, 0x7ff, 0, 0);
        (*psmouse).vendor = b"eGalax\0".as_ptr() as *const c_char;
        (*psmouse).name = b"Touchscreen\0".as_ptr() as *const c_char;
        (*psmouse).protocol_handler = Some(touchkit_ps2_process_byte);
        (*psmouse).pktsize = 5;
    }
    0
}
