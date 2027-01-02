// SPDX-License-Identifier: GPL-2.0-only
//! Source-level Rust implementation of sound/soc/intel/common/soc-acpi-intel-skl-match.c.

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

static SKL_CODECS: SndSocAcpiCodecs = SndSocAcpiCodecs {
    num_codecs: 1,
    codecs: [acpi_id(b"10508825"), [0u8; 16], [0u8; 16]],
};

const M0: SndSocAcpiMach = SndSocAcpiMach {
    id: acpi_id(b"INT343A"),
    drv_name: b"skl_alc286s_i2s\0".as_ptr() as *const c_char,
    fw_filename: b"intel/dsp_fw_release.bin\0".as_ptr() as *const c_char,
    ..ZERO
};

const M1: SndSocAcpiMach = SndSocAcpiMach {
    id: acpi_id(b"INT343B"),
    drv_name: b"skl_n88l25_s4567\0".as_ptr() as *const c_char,
    fw_filename: b"intel/dsp_fw_release.bin\0".as_ptr() as *const c_char,
    machine_quirk: Some(snd_soc_acpi_codec_list),
    quirk_data: &SKL_CODECS as *const SndSocAcpiCodecs as *const c_void,
    ..ZERO
};

const M2: SndSocAcpiMach = SndSocAcpiMach {
    id: acpi_id(b"MX98357A"),
    drv_name: b"skl_n88l25_m98357a\0".as_ptr() as *const c_char,
    fw_filename: b"intel/dsp_fw_release.bin\0".as_ptr() as *const c_char,
    machine_quirk: Some(snd_soc_acpi_codec_list),
    quirk_data: &SKL_CODECS as *const SndSocAcpiCodecs as *const c_void,
    ..ZERO
};

#[no_mangle]
pub static mut snd_soc_acpi_intel_skl_machines: [SndSocAcpiMach; 4] = [M0, M1, M2, ZERO];

kernel::export_c_symbol_gpl!(snd_soc_acpi_intel_skl_machines);
