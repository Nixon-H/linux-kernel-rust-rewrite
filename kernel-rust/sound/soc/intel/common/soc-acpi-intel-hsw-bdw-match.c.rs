// SPDX-License-Identifier: GPL-2.0-only
//! Source-level Rust implementation of sound/soc/intel/common/soc-acpi-intel-hsw-bdw-match.c.

#![allow(missing_docs)]
#![allow(unsafe_op_in_unsafe_fn)]

use core::ffi::{c_char, c_void};
use kernel::ffi::c_uint;

#[repr(C)]
pub struct SndSocAcpiMachParams {
    acpi_ipc_irq_index: c_uint,
    platform: *const c_char,
    codec_mask: c_uint,
    dmic_num: c_uint,
    link_mask: c_uint,
    links: *const c_void,
    i2s_link_mask: c_uint,
    num_dai_drivers: c_uint,
    dai_drivers: *mut c_void,
    subsystem_vendor: u16,
    subsystem_device: u16,
    subsystem_rev: u16,
    subsystem_id_set: bool,
    bt_link_mask: c_uint,
}

#[repr(C)]
pub struct SndSocAcpiMach {
    id: [u8; 16],
    uid: *const c_char,
    comp_ids: *const c_void,
    link_mask: c_uint,
    links: *const c_void,
    drv_name: *const c_char,
    fw_filename: *const c_char,
    tplg_filename: *const c_char,
    board: *const c_char,
    machine_quirk: Option<unsafe extern "C" fn(*mut c_void) -> *mut SndSocAcpiMach>,
    quirk_data: *const c_void,
    machine_check: Option<unsafe extern "C" fn(*mut c_void) -> bool>,
    pdata: *mut c_void,
    mach_params: SndSocAcpiMachParams,
    sof_tplg_filename: *const c_char,
    tplg_quirk_mask: c_uint,
    get_function_tplg_files: Option<
        unsafe extern "C" fn(*mut c_void, *const SndSocAcpiMach, *const c_char, *mut c_void, bool) -> i32,
    >,
}

const _: [(); 0xd0] = [(); core::mem::size_of::<SndSocAcpiMach>()];
const ZERO: SndSocAcpiMach = unsafe { core::mem::zeroed() };

const fn acpi_id(s: &[u8]) -> [u8; 16] {
    let mut id = [0u8; 16];
    let mut i = 0;
    while i < s.len() && i < 16 {
        id[i] = s[i];
        i += 1;
    }
    id
}

const M0: SndSocAcpiMach = SndSocAcpiMach {
    id: acpi_id(b"INT343A"),
    drv_name: b"bdw_rt286\0".as_ptr() as *const c_char,
    sof_tplg_filename: b"sof-bdw-rt286.tplg\0".as_ptr() as *const c_char,
    ..ZERO
};

const M1: SndSocAcpiMach = SndSocAcpiMach {
    id: acpi_id(b"10EC5650"),
    drv_name: b"bdw-rt5650\0".as_ptr() as *const c_char,
    sof_tplg_filename: b"sof-bdw-rt5650.tplg\0".as_ptr() as *const c_char,
    ..ZERO
};

const M2: SndSocAcpiMach = SndSocAcpiMach {
    id: acpi_id(b"RT5677CE"),
    drv_name: b"bdw-rt5677\0".as_ptr() as *const c_char,
    sof_tplg_filename: b"sof-bdw-rt5677.tplg\0".as_ptr() as *const c_char,
    ..ZERO
};

const M3: SndSocAcpiMach = SndSocAcpiMach {
    id: acpi_id(b"INT33CA"),
    drv_name: b"hsw_rt5640\0".as_ptr() as *const c_char,
    sof_tplg_filename: b"sof-bdw-rt5640.tplg\0".as_ptr() as *const c_char,
    ..ZERO
};

#[no_mangle]
pub static mut snd_soc_acpi_intel_broadwell_machines: [SndSocAcpiMach; 5] = [M0, M1, M2, M3, ZERO];

kernel::export_c_symbol_gpl!(snd_soc_acpi_intel_broadwell_machines);
