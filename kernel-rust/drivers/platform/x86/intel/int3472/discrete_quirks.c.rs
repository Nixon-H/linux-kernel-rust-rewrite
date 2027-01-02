// SPDX-License-Identifier: GPL-2.0
//! Source-level Rust implementation of drivers/platform/x86/intel/int3472/discrete_quirks.c.

#![allow(missing_docs)]
#![allow(unsafe_op_in_unsafe_fn)]

use core::ffi::{c_char, c_void};

#[repr(C)]
pub struct Int3472DiscreteQuirks {
    avdd_second_sensor: *const c_char,
}
unsafe impl Sync for Int3472DiscreteQuirks {}

#[repr(C)]
pub struct DmiStrMatch {
    flags: u8,
    substr: [c_char; 79],
}

#[repr(C)]
pub struct DmiSystemId {
    callback: Option<unsafe extern "C" fn(*const DmiSystemId) -> i32>,
    ident: *const c_char,
    matches: [DmiStrMatch; 4],
    driver_data: *mut c_void,
}

unsafe impl Sync for DmiSystemId {}
unsafe impl Sync for DmiStrMatch {}
const _: [(); 0x158] = [(); core::mem::size_of::<DmiSystemId>()];

const ZERO_MATCH: DmiStrMatch = unsafe { core::mem::zeroed() };
const ZERO_ID: DmiSystemId = unsafe { core::mem::zeroed() };

static LENOVO_MIIX_510_QUIRKS: Int3472DiscreteQuirks = Int3472DiscreteQuirks {
    avdd_second_sensor: b"i2c-OVTI2680:00\0".as_ptr() as *const c_char,
};

const fn dmi_match(slot: u8, substr: &'static [u8]) -> DmiStrMatch {
    let mut m = ZERO_MATCH;
    m.flags = slot;
    let mut i = 0;
    while i < substr.len() && i < 79 {
        m.substr[i] = substr[i] as c_char;
        i += 1;
    }
    m
}

const MACHINE: DmiSystemId = DmiSystemId {
    callback: None,
    ident: core::ptr::null(),
    matches: [
        dmi_match(6, b"LENOVO"),
        dmi_match(8, b"MIIX 510-12IKB"),
        ZERO_MATCH,
        ZERO_MATCH,
    ],
    driver_data: &LENOVO_MIIX_510_QUIRKS as *const Int3472DiscreteQuirks as *mut c_void,
};

#[no_mangle]
pub static skl_int3472_discrete_quirks: [DmiSystemId; 2] = [MACHINE, ZERO_ID];
