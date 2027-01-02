// SPDX-License-Identifier: GPL-2.0-only
//! Source-level Rust implementation of sound/soc/intel/common/soc-acpi-intel-kbl-match.c.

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


static KBL_CODECS: SndSocAcpiCodecs = SndSocAcpiCodecs { num_codecs: 1, codecs: [acpi_id(b"10508825"), [0u8; 16], [0u8; 16]] };

static KBL_POPPY_CODECS: SndSocAcpiCodecs = SndSocAcpiCodecs { num_codecs: 1, codecs: [acpi_id(b"10EC5663"), [0u8; 16], [0u8; 16]] };

static KBL_5663_5514_CODECS: SndSocAcpiCodecs = SndSocAcpiCodecs { num_codecs: 2, codecs: [acpi_id(b"10EC5663"), acpi_id(b"10EC5514"), [0u8; 16]] };

static KBL_7219_98357_CODECS: SndSocAcpiCodecs = SndSocAcpiCodecs { num_codecs: 1, codecs: [acpi_id(b"MX98357A"), [0u8; 16], [0u8; 16]] };

static KBL_7219_98927_CODECS: SndSocAcpiCodecs = SndSocAcpiCodecs { num_codecs: 1, codecs: [acpi_id(b"MX98927"), [0u8; 16], [0u8; 16]] };

static KBL_7219_98373_CODECS: SndSocAcpiCodecs = SndSocAcpiCodecs { num_codecs: 1, codecs: [acpi_id(b"MX98373"), [0u8; 16], [0u8; 16]] };

const M0: SndSocAcpiMach = SndSocAcpiMach {
    id: acpi_id(b"INT343A"),
    drv_name: b"kbl_alc286s_i2s\0".as_ptr() as *const c_char,
    fw_filename: b"intel/dsp_fw_kbl.bin\0".as_ptr() as *const c_char,
    ..ZERO
};

const M1: SndSocAcpiMach = SndSocAcpiMach {
    id: acpi_id(b"INT343B"),
    drv_name: b"kbl_n88l25_s4567\0".as_ptr() as *const c_char,
    fw_filename: b"intel/dsp_fw_kbl.bin\0".as_ptr() as *const c_char,
    machine_quirk: Some(snd_soc_acpi_codec_list),
    quirk_data: &KBL_CODECS as *const SndSocAcpiCodecs as *const c_void,
    ..ZERO
};

const M2: SndSocAcpiMach = SndSocAcpiMach {
    id: acpi_id(b"MX98357A"),
    drv_name: b"kbl_n88l25_m98357a\0".as_ptr() as *const c_char,
    fw_filename: b"intel/dsp_fw_kbl.bin\0".as_ptr() as *const c_char,
    machine_quirk: Some(snd_soc_acpi_codec_list),
    quirk_data: &KBL_CODECS as *const SndSocAcpiCodecs as *const c_void,
    ..ZERO
};

const M3: SndSocAcpiMach = SndSocAcpiMach {
    id: acpi_id(b"MX98927"),
    drv_name: b"kbl_r5514_5663_max\0".as_ptr() as *const c_char,
    fw_filename: b"intel/dsp_fw_kbl.bin\0".as_ptr() as *const c_char,
    machine_quirk: Some(snd_soc_acpi_codec_list),
    quirk_data: &KBL_5663_5514_CODECS as *const SndSocAcpiCodecs as *const c_void,
    ..ZERO
};

const M4: SndSocAcpiMach = SndSocAcpiMach {
    id: acpi_id(b"MX98927"),
    drv_name: b"kbl_rt5663_m98927\0".as_ptr() as *const c_char,
    fw_filename: b"intel/dsp_fw_kbl.bin\0".as_ptr() as *const c_char,
    machine_quirk: Some(snd_soc_acpi_codec_list),
    quirk_data: &KBL_POPPY_CODECS as *const SndSocAcpiCodecs as *const c_void,
    ..ZERO
};

const M5: SndSocAcpiMach = SndSocAcpiMach {
    id: acpi_id(b"10EC5663"),
    drv_name: b"kbl_rt5663\0".as_ptr() as *const c_char,
    fw_filename: b"intel/dsp_fw_kbl.bin\0".as_ptr() as *const c_char,
    ..ZERO
};

const M6: SndSocAcpiMach = SndSocAcpiMach {
    id: acpi_id(b"DLGS7219"),
    drv_name: b"kbl_da7219_mx98357a\0".as_ptr() as *const c_char,
    fw_filename: b"intel/dsp_fw_kbl.bin\0".as_ptr() as *const c_char,
    machine_quirk: Some(snd_soc_acpi_codec_list),
    quirk_data: &KBL_7219_98357_CODECS as *const SndSocAcpiCodecs as *const c_void,
    ..ZERO
};

const M7: SndSocAcpiMach = SndSocAcpiMach {
    id: acpi_id(b"DLGS7219"),
    drv_name: b"kbl_da7219_max98927\0".as_ptr() as *const c_char,
    fw_filename: b"intel/dsp_fw_kbl.bin\0".as_ptr() as *const c_char,
    machine_quirk: Some(snd_soc_acpi_codec_list),
    quirk_data: &KBL_7219_98927_CODECS as *const SndSocAcpiCodecs as *const c_void,
    ..ZERO
};

const M8: SndSocAcpiMach = SndSocAcpiMach {
    id: acpi_id(b"10EC5660"),
    drv_name: b"kbl_rt5660\0".as_ptr() as *const c_char,
    fw_filename: b"intel/dsp_fw_kbl.bin\0".as_ptr() as *const c_char,
    ..ZERO
};

const M9: SndSocAcpiMach = SndSocAcpiMach {
    id: acpi_id(b"10EC3277"),
    drv_name: b"kbl_rt5660\0".as_ptr() as *const c_char,
    fw_filename: b"intel/dsp_fw_kbl.bin\0".as_ptr() as *const c_char,
    ..ZERO
};

const M10: SndSocAcpiMach = SndSocAcpiMach {
    id: acpi_id(b"DLGS7219"),
    drv_name: b"kbl_da7219_mx98373\0".as_ptr() as *const c_char,
    fw_filename: b"intel/dsp_fw_kbl.bin\0".as_ptr() as *const c_char,
    machine_quirk: Some(snd_soc_acpi_codec_list),
    quirk_data: &KBL_7219_98373_CODECS as *const SndSocAcpiCodecs as *const c_void,
    ..ZERO
};

const M11: SndSocAcpiMach = SndSocAcpiMach {
    id: acpi_id(b"MX98373"),
    drv_name: b"kbl_max98373\0".as_ptr() as *const c_char,
    fw_filename: b"intel/dsp_fw_kbl.bin\0".as_ptr() as *const c_char,
    ..ZERO
};

#[no_mangle]
pub static mut snd_soc_acpi_intel_kbl_machines: [SndSocAcpiMach; 13] = [M0, M1, M2, M3, M4, M5, M6, M7, M8, M9, M10, M11, ZERO];

kernel::export_c_symbol_gpl!(snd_soc_acpi_intel_kbl_machines);
