// SPDX-License-Identifier: GPL-2.0-only
//! Source-level Rust implementation of sound/soc/intel/common/soc-acpi-intel-sdca-quirks.c.

#![allow(missing_docs)]
#![allow(unsafe_op_in_unsafe_fn)]

use core::ffi::{c_char, c_int, c_void};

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
unsafe impl Sync for DmiStrMatch {}
unsafe impl Sync for DmiSystemId {}
const _: [(); 0x158] = [(); core::mem::size_of::<DmiSystemId>()];

const ZERO_MATCH: DmiStrMatch = unsafe { core::mem::zeroed() };
const ZERO_DMI: DmiSystemId = unsafe { core::mem::zeroed() };

const fn dmi_match(flags: u8, substr: &'static [u8]) -> DmiStrMatch {
    let mut m = ZERO_MATCH;
    m.flags = flags;
    let mut i = 0;
    while i < substr.len() && i < 79 {
        m.substr[i] = substr[i] as c_char;
        i += 1;
    }
    m
}

#[cfg(CONFIG_DMI)]
extern "C" {
    fn dmi_check_system(list: *const DmiSystemId) -> c_int;
}
#[cfg(not(CONFIG_DMI))]
#[inline]
unsafe fn dmi_check_system(_list: *const DmiSystemId) -> c_int {
    0
}

static FUNCTION_TOPOLOGY_QUIRK_TABLE: [DmiSystemId; 2] = [
    DmiSystemId {
        callback: None,
        ident: core::ptr::null(),
        matches: [dmi_match(6, b"Google"), ZERO_MATCH, ZERO_MATCH, ZERO_MATCH],
        driver_data: core::ptr::null_mut(),
    },
    ZERO_DMI,
];

static FORCE_FUNCTION_TOPOLOGY_QUIRK_TABLE: [DmiSystemId; 2] = [
    DmiSystemId {
        callback: None,
        ident: core::ptr::null(),
        matches: [dmi_match(6, b"LENOVO"), dmi_match(7, b"83R0"), ZERO_MATCH, ZERO_MATCH],
        driver_data: core::ptr::null_mut(),
    },
    ZERO_DMI,
];

#[allow(dead_code)]
#[repr(C)]
struct SdwPeripherals {
    num_peripherals: c_int,
    array: [*mut c_void; 0],
}

#[allow(dead_code)]
#[repr(C)]
struct SdwIntelCtx {
    count: c_int,
    _pad0: c_int,
    mmio_base: *mut c_void,
    link_mask: u32,
    _pad1: u32,
    handle: *mut c_void,
    ldev: *mut *mut c_void,
    link_list: [u64; 2],
    shim_lock: [u8; 32],
    shim_mask: u32,
    shim_base: u32,
    alh_base: u32,
    _pad2: u32,
    peripherals: *mut SdwPeripherals,
}

#[cfg(all(CONFIG_ACPI, CONFIG_SND_SOC_SDCA))]
extern "C" {
    fn sdca_device_quirk_match(slave: *mut c_void, quirk: c_int) -> bool;
}

#[cfg(all(CONFIG_ACPI, CONFIG_SND_SOC_SDCA))]
unsafe fn sdca_is_device_rt712_vb(arg: *mut c_void) -> bool {
    let ctx = arg as *mut SdwIntelCtx;
    if ctx.is_null() {
        return false;
    }
    let peripherals = (*ctx).peripherals;
    if peripherals.is_null() {
        return false;
    }
    let mut i: c_int = 0;
    while i < (*peripherals).num_peripherals {
        let slave = (*peripherals).array.as_ptr().add(i as usize).read();
        if sdca_device_quirk_match(slave, 0) {
            return true;
        }
        i += 1;
    }
    false
}
#[cfg(not(all(CONFIG_ACPI, CONFIG_SND_SOC_SDCA)))]
#[inline]
unsafe fn sdca_is_device_rt712_vb(_arg: *mut c_void) -> bool {
    false
}

#[no_mangle]
pub unsafe extern "C" fn snd_soc_acpi_intel_sdca_is_device_rt712_vb(arg: *mut c_void) -> bool {
    sdca_is_device_rt712_vb(arg)
}

#[no_mangle]
pub unsafe extern "C" fn snd_soc_acpi_intel_no_function_topology(_arg: *mut c_void) -> bool {
    dmi_check_system(FUNCTION_TOPOLOGY_QUIRK_TABLE.as_ptr()) != 0
}

#[no_mangle]
pub unsafe extern "C" fn snd_soc_acpi_intel_force_function_topology(_arg: *mut c_void) -> bool {
    dmi_check_system(FORCE_FUNCTION_TOPOLOGY_QUIRK_TABLE.as_ptr()) == 0
}

#[no_mangle]
pub unsafe extern "C" fn snd_soc_acpi_intel_rt712_vb_no_function_topology(arg: *mut c_void) -> bool {
    snd_soc_acpi_intel_sdca_is_device_rt712_vb(arg)
        && snd_soc_acpi_intel_no_function_topology(arg)
}

kernel::export_c_symbol_gpl!(snd_soc_acpi_intel_sdca_is_device_rt712_vb);
kernel::export_c_symbol_gpl!(snd_soc_acpi_intel_no_function_topology);
kernel::export_c_symbol_gpl!(snd_soc_acpi_intel_force_function_topology);
kernel::export_c_symbol_gpl!(snd_soc_acpi_intel_rt712_vb_no_function_topology);
