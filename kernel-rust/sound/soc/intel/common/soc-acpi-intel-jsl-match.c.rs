// SPDX-License-Identifier: GPL-2.0-only
//! Source-level Rust implementation of sound/soc/intel/common/soc-acpi-intel-jsl-match.c.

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


#[repr(C)]
pub struct SndSocAcpiCodecs {
    num_codecs: i32,
    codecs: [[u8; 16]; 3],
}
unsafe impl Sync for SndSocAcpiCodecs {}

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

extern "C" {
    fn snd_soc_acpi_codec_list(arg: *mut c_void) -> *mut SndSocAcpiMach;
}


static ESSX_83X6: SndSocAcpiCodecs = SndSocAcpiCodecs { num_codecs: 3, codecs: [acpi_id(b"ESSX8316"), acpi_id(b"ESSX8326"), acpi_id(b"ESSX8336")] };

static MX98373_SPK: SndSocAcpiCodecs = SndSocAcpiCodecs { num_codecs: 1, codecs: [acpi_id(b"MX98373"), [0u8; 16], [0u8; 16]] };

static RT1015_SPK: SndSocAcpiCodecs = SndSocAcpiCodecs { num_codecs: 1, codecs: [acpi_id(b"10EC1015"), [0u8; 16], [0u8; 16]] };

static RT1015P_SPK: SndSocAcpiCodecs = SndSocAcpiCodecs { num_codecs: 1, codecs: [acpi_id(b"RTL1015"), [0u8; 16], [0u8; 16]] };

static MX98360A_SPK: SndSocAcpiCodecs = SndSocAcpiCodecs { num_codecs: 1, codecs: [acpi_id(b"MX98360A"), [0u8; 16], [0u8; 16]] };

static RT5650_SPK: SndSocAcpiCodecs = SndSocAcpiCodecs { num_codecs: 1, codecs: [acpi_id(b"10EC5650"), [0u8; 16], [0u8; 16]] };

static RT5682_RT5682S_HP: SndSocAcpiCodecs = SndSocAcpiCodecs { num_codecs: 2, codecs: [acpi_id(b"10EC5682"), acpi_id(b"RTL5682"), [0u8; 16]] };

const M0: SndSocAcpiMach = SndSocAcpiMach {
    id: acpi_id(b"DLGS7219"),
    drv_name: b"jsl_da7219_def\0".as_ptr() as *const c_char,
    machine_quirk: Some(snd_soc_acpi_codec_list),
    quirk_data: &MX98373_SPK as *const SndSocAcpiCodecs as *const c_void,
    sof_tplg_filename: b"sof-jsl-da7219.tplg\0".as_ptr() as *const c_char,
    ..ZERO
};

const M1: SndSocAcpiMach = SndSocAcpiMach {
    id: acpi_id(b"DLGS7219"),
    drv_name: b"jsl_da7219_def\0".as_ptr() as *const c_char,
    machine_quirk: Some(snd_soc_acpi_codec_list),
    quirk_data: &MX98360A_SPK as *const SndSocAcpiCodecs as *const c_void,
    sof_tplg_filename: b"sof-jsl-da7219-mx98360a.tplg\0".as_ptr() as *const c_char,
    ..ZERO
};

const M2: SndSocAcpiMach = SndSocAcpiMach {
    comp_ids: &RT5682_RT5682S_HP as *const SndSocAcpiCodecs as *const c_void,
    drv_name: b"jsl_rt5682_def\0".as_ptr() as *const c_char,
    machine_quirk: Some(snd_soc_acpi_codec_list),
    quirk_data: &RT1015_SPK as *const SndSocAcpiCodecs as *const c_void,
    sof_tplg_filename: b"sof-jsl-rt5682-rt1015.tplg\0".as_ptr() as *const c_char,
    ..ZERO
};

const M3: SndSocAcpiMach = SndSocAcpiMach {
    comp_ids: &RT5682_RT5682S_HP as *const SndSocAcpiCodecs as *const c_void,
    drv_name: b"jsl_rt5682_def\0".as_ptr() as *const c_char,
    machine_quirk: Some(snd_soc_acpi_codec_list),
    quirk_data: &RT1015P_SPK as *const SndSocAcpiCodecs as *const c_void,
    sof_tplg_filename: b"sof-jsl-rt5682-rt1015.tplg\0".as_ptr() as *const c_char,
    ..ZERO
};

const M4: SndSocAcpiMach = SndSocAcpiMach {
    comp_ids: &RT5682_RT5682S_HP as *const SndSocAcpiCodecs as *const c_void,
    drv_name: b"jsl_rt5682_def\0".as_ptr() as *const c_char,
    machine_quirk: Some(snd_soc_acpi_codec_list),
    quirk_data: &MX98360A_SPK as *const SndSocAcpiCodecs as *const c_void,
    sof_tplg_filename: b"sof-jsl-rt5682-mx98360a.tplg\0".as_ptr() as *const c_char,
    ..ZERO
};

const M5: SndSocAcpiMach = SndSocAcpiMach {
    comp_ids: &RT5682_RT5682S_HP as *const SndSocAcpiCodecs as *const c_void,
    drv_name: b"jsl_rt5682_def\0".as_ptr() as *const c_char,
    sof_tplg_filename: b"sof-jsl-rt5682.tplg\0".as_ptr() as *const c_char,
    ..ZERO
};

const M6: SndSocAcpiMach = SndSocAcpiMach {
    id: acpi_id(b"10134242"),
    drv_name: b"jsl_cs4242_mx98360a\0".as_ptr() as *const c_char,
    machine_quirk: Some(snd_soc_acpi_codec_list),
    quirk_data: &MX98360A_SPK as *const SndSocAcpiCodecs as *const c_void,
    sof_tplg_filename: b"sof-jsl-cs42l42-mx98360a.tplg\0".as_ptr() as *const c_char,
    ..ZERO
};

const M7: SndSocAcpiMach = SndSocAcpiMach {
    comp_ids: &ESSX_83X6 as *const SndSocAcpiCodecs as *const c_void,
    drv_name: b"sof-essx8336\0".as_ptr() as *const c_char,
    sof_tplg_filename: b"sof-jsl-es8336\0".as_ptr() as *const c_char,
    tplg_quirk_mask: 7,
    ..ZERO
};

const M8: SndSocAcpiMach = SndSocAcpiMach {
    id: acpi_id(b"10EC5650"),
    drv_name: b"jsl_rt5682_def\0".as_ptr() as *const c_char,
    machine_quirk: Some(snd_soc_acpi_codec_list),
    quirk_data: &RT5650_SPK as *const SndSocAcpiCodecs as *const c_void,
    sof_tplg_filename: b"sof-jsl-rt5650.tplg\0".as_ptr() as *const c_char,
    ..ZERO
};

#[no_mangle]
pub static mut snd_soc_acpi_intel_jsl_machines: [SndSocAcpiMach; 10] = [M0, M1, M2, M3, M4, M5, M6, M7, M8, ZERO];

kernel::export_c_symbol_gpl!(snd_soc_acpi_intel_jsl_machines);
