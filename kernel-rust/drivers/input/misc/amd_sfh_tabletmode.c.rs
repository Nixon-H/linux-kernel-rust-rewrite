// SPDX-License-Identifier: GPL-2.0-or-later
//! Source-level Rust implementation of drivers/input/misc/amd_sfh_tabletmode.c.

#![allow(missing_docs)]
#![allow(unsafe_op_in_unsafe_fn)]
#![allow(dead_code)]
#![allow(non_upper_case_globals)]

use core::ffi::{c_char, c_int, c_uint, c_ulong, c_void};

const EINVAL: c_int = -22;
const ENODEV: c_int = -19;
const ENOMEM: c_int = -12;
const MT_OP_MODE: c_uint = 3;
const SFH_MODE_TABLET: u32 = 3;
const EV_SYN: c_uint = 0;
const EV_SW: c_uint = 5;
const SW_TABLET_MODE: c_uint = 1;
const BUS_HOST: u16 = 0x19;
const PCI_VENDOR_ID_AMD: u16 = 0x1022;
const POLL_INTERVAL_MS: c_uint = 200;
const AUXILIARY_NAME_SIZE: usize = 40;

#[repr(transparent)]
#[derive(Clone, Copy)]
pub struct Ptr(*const c_void);
unsafe impl Sync for Ptr {}

#[repr(C)]
pub struct AuxiliaryDeviceId {
    pub name: [c_char; AUXILIARY_NAME_SIZE],
    pub driver_data: c_ulong,
}

#[repr(C)]
pub struct AuxiliaryDriver {
    pub probe: Option<unsafe extern "C" fn(*mut c_void, *const AuxiliaryDeviceId) -> c_int>,
    pub remove: Option<unsafe extern "C" fn(*mut c_void)>,
    pub shutdown: Option<unsafe extern "C" fn(*mut c_void)>,
    pub suspend: Option<unsafe extern "C" fn(*mut c_void, c_int) -> c_int>,
    pub resume: Option<unsafe extern "C" fn(*mut c_void) -> c_int>,
    pub name: Ptr,
    pub driver: [u8; 0x98],
    pub id_table: Ptr,
}

#[repr(C)]
pub struct AmdSfhInfo {
    pub pad: [u8; 16],
    pub op_mode: u32,
}

extern "C" {
    fn amd_get_sfh_info(info: *mut AmdSfhInfo, msg_type: c_uint) -> c_int;
    fn devm_input_allocate_device(dev: *mut c_void) -> *mut c_void;
    fn input_set_capability(dev: *mut c_void, type_: c_uint, code: c_uint);
    fn input_setup_polling(
        dev: *mut c_void,
        poll_fn: unsafe extern "C" fn(*mut c_void),
    ) -> c_int;
    fn input_set_poll_interval(dev: *mut c_void, interval: c_uint);
    fn input_event(dev: *mut c_void, type_: c_uint, code: c_uint, value: c_int);
    fn input_register_device(dev: *mut c_void) -> c_int;
    fn __auxiliary_driver_register(
        drv: *mut AuxiliaryDriver,
        owner: *mut c_void,
        modname: *const c_char,
    ) -> c_int;
    fn auxiliary_driver_unregister(drv: *mut AuxiliaryDriver);
}

#[no_mangle]
static mut sfh_tm_id_table: [AuxiliaryDeviceId; 2] = [
    AuxiliaryDeviceId {
        name: [
            b'a' as c_char, b'm' as c_char, b'd' as c_char, b'_' as c_char,
            b's' as c_char, b'f' as c_char, b'h' as c_char, b'.' as c_char,
            b't' as c_char, b'a' as c_char, b'b' as c_char, b'l' as c_char,
            b'e' as c_char, b't' as c_char, b'm' as c_char, b'o' as c_char,
            b'd' as c_char, b'e' as c_char, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        ],
        driver_data: 0,
    },
    AuxiliaryDeviceId {
        name: [0; AUXILIARY_NAME_SIZE],
        driver_data: 0,
    },
];

#[no_mangle]
static mut sfh_tm_driver: AuxiliaryDriver = AuxiliaryDriver {
    probe: Some(sfh_tm_probe),
    remove: None,
    shutdown: None,
    suspend: None,
    resume: None,
    name: Ptr(b"tabletmode\0".as_ptr() as *const c_void),
    driver: [0; 0x98],
    id_table: Ptr(core::ptr::null()),
};

#[no_mangle]
pub unsafe extern "C" fn sfh_tm_poll(input: *mut c_void) {
    let mut info = AmdSfhInfo {
        pad: [0; 16],
        op_mode: 0,
    };
    if amd_get_sfh_info(&mut info, MT_OP_MODE) != 0 {
        return;
    }
    let v = if info.op_mode == SFH_MODE_TABLET { 1 } else { 0 };
    input_event(input, EV_SW, SW_TABLET_MODE, v);
    input_event(input, EV_SYN, 0, 0);
}

#[no_mangle]
pub unsafe extern "C" fn sfh_tm_probe(
    auxdev: *mut c_void,
    _id: *const AuxiliaryDeviceId,
) -> c_int {
    let mut info = AmdSfhInfo {
        pad: [0; 16],
        op_mode: 0,
    };
    let error = amd_get_sfh_info(&mut info, MT_OP_MODE);
    if error != 0 {
        return if error == EINVAL { ENODEV } else { error };
    }
    let input = devm_input_allocate_device(auxdev);
    if input.is_null() {
        return ENOMEM;
    }
    *(input as *mut *const c_char) = b"AMD SFH tablet mode switch\0".as_ptr() as *const c_char;
    *(input as *mut *const c_char).add(1) = b"amd-sfh/tabletmode\0".as_ptr() as *const c_char;
    let id = (input as *mut u16).add(0x18 / 2);
    *id = BUS_HOST;
    *id.add(1) = PCI_VENDOR_ID_AMD;
    *id.add(2) = 0;
    *id.add(3) = 0;
    input_set_capability(input, EV_SW, SW_TABLET_MODE);
    let error = input_setup_polling(input, sfh_tm_poll);
    if error != 0 {
        return error;
    }
    input_set_poll_interval(input, POLL_INTERVAL_MS);
    sfh_tm_poll(input);
    input_register_device(input)
}

#[no_mangle]
#[link_section = ".init.text"]
pub unsafe extern "C" fn sfh_tm_driver_init() -> c_int {
    sfh_tm_driver.id_table = Ptr(core::ptr::addr_of!(sfh_tm_id_table) as *const c_void);
    __auxiliary_driver_register(
        core::ptr::addr_of_mut!(sfh_tm_driver),
        core::ptr::null_mut(),
        b"amd_sfh_tabletmode\0".as_ptr() as *const c_char,
    )
}

#[no_mangle]
#[link_section = ".exit.text"]
pub unsafe extern "C" fn sfh_tm_driver_exit() {
    auxiliary_driver_unregister(core::ptr::addr_of_mut!(sfh_tm_driver));
}

core::arch::global_asm!(
    ".pushsection .initcall6.init,\"a\"",
    ".balign 4",
    ".long sfh_tm_driver_init - .",
    ".popsection",
);
