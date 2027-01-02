// SPDX-License-Identifier: GPL-2.0-only
//! Source-level Rust implementation of sound/soc/intel/common/soc-acpi-intel-nvl-match.c.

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

#[repr(C)]
pub struct SndSocAcpiLinkAdr {
    mask: u32,
    num_adr: u32,
    adr_d: *const c_void,
}
unsafe impl Sync for SndSocAcpiLinkAdr {}

extern "C" {
    #[cfg(CONFIG_ACPI)]
    fn snd_soc_acpi_codec_list(arg: *mut c_void) -> *mut SndSocAcpiMach;
    static sdw_mockup_headset_2amps_mic: [SndSocAcpiLinkAdr; 0];
    static sdw_mockup_headset_1amp_mic: [SndSocAcpiLinkAdr; 0];
    static sdw_mockup_mic_headset_1amp: [SndSocAcpiLinkAdr; 0];
}

#[cfg(CONFIG_ACPI)]
const CODEC_LIST: Option<unsafe extern "C" fn(*mut c_void) -> *mut SndSocAcpiMach> =
    Some(snd_soc_acpi_codec_list);
#[cfg(not(CONFIG_ACPI))]
const CODEC_LIST: Option<unsafe extern "C" fn(*mut c_void) -> *mut SndSocAcpiMach> = None;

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

static NVL_ESSX_83X6: SndSocAcpiCodecs = SndSocAcpiCodecs {
    num_codecs: 3,
    codecs: [acpi_id(b"ESSX8316"), acpi_id(b"ESSX8326"), acpi_id(b"ESSX8336")],
};

static NVL_LT6911_HDMI: SndSocAcpiCodecs = SndSocAcpiCodecs {
    num_codecs: 1,
    codecs: [acpi_id(b"INTC10B0"), [0u8; 16], [0u8; 16]],
};

static NVL_RT5682_RT5682S_HP: SndSocAcpiCodecs = SndSocAcpiCodecs {
    num_codecs: 2,
    codecs: [acpi_id(b"10EC5682"), acpi_id(b"RTL5682"), [0u8; 16]],
};

const M0: SndSocAcpiMach = SndSocAcpiMach {
    comp_ids: &NVL_ESSX_83X6 as *const SndSocAcpiCodecs as *const c_void,
    drv_name: b"nvl_es83x6_c1_h02\0".as_ptr() as *const c_char,
    machine_quirk: CODEC_LIST,
    quirk_data: &NVL_LT6911_HDMI as *const SndSocAcpiCodecs as *const c_void,
    sof_tplg_filename: b"sof-nvl-es83x6-ssp1-hdmi-ssp02.tplg\0".as_ptr() as *const c_char,
    ..ZERO
};

const M1: SndSocAcpiMach = SndSocAcpiMach {
    comp_ids: &NVL_ESSX_83X6 as *const SndSocAcpiCodecs as *const c_void,
    drv_name: b"sof-essx8336\0".as_ptr() as *const c_char,
    sof_tplg_filename: b"sof-nvl-es8336\0".as_ptr() as *const c_char,
    tplg_quirk_mask: 7,
    ..ZERO
};

const M2: SndSocAcpiMach = SndSocAcpiMach {
    comp_ids: &NVL_RT5682_RT5682S_HP as *const SndSocAcpiCodecs as *const c_void,
    drv_name: b"nvl_rt5682_c1_h02\0".as_ptr() as *const c_char,
    machine_quirk: CODEC_LIST,
    quirk_data: &NVL_LT6911_HDMI as *const SndSocAcpiCodecs as *const c_void,
    sof_tplg_filename: b"sof-nvl-rt5682-ssp1-hdmi-ssp02.tplg\0".as_ptr() as *const c_char,
    ..ZERO
};

const M3: SndSocAcpiMach = SndSocAcpiMach {
    comp_ids: &NVL_RT5682_RT5682S_HP as *const SndSocAcpiCodecs as *const c_void,
    drv_name: b"nvl_rt5682_def\0".as_ptr() as *const c_char,
    sof_tplg_filename: b"sof-nvl\0".as_ptr() as *const c_char,
    tplg_quirk_mask: 24,
    ..ZERO
};

const M4: SndSocAcpiMach = SndSocAcpiMach {
    id: acpi_id(b"INTC10B0"),
    drv_name: b"nvl_lt6911_hdmi_ssp\0".as_ptr() as *const c_char,
    sof_tplg_filename: b"sof-nvl-hdmi-ssp02.tplg\0".as_ptr() as *const c_char,
    ..ZERO
};

#[no_mangle]
pub static mut snd_soc_acpi_intel_nvl_machines: [SndSocAcpiMach; 6] =
    [M0, M1, M2, M3, M4, ZERO];

const SDW0: SndSocAcpiMach = SndSocAcpiMach {
    link_mask: 0xf,
    links: unsafe { sdw_mockup_headset_2amps_mic.as_ptr() } as *const c_void,
    drv_name: b"sof_sdw\0".as_ptr() as *const c_char,
    sof_tplg_filename: b"sof-nvl-rt711-rt1308-rt715.tplg\0".as_ptr() as *const c_char,
    ..ZERO
};

const SDW1: SndSocAcpiMach = SndSocAcpiMach {
    link_mask: (1 << 0) | (1 << 1) | (1 << 3),
    links: unsafe { sdw_mockup_headset_1amp_mic.as_ptr() } as *const c_void,
    drv_name: b"sof_sdw\0".as_ptr() as *const c_char,
    sof_tplg_filename: b"sof-nvl-rt711-rt1308-mono-rt715.tplg\0".as_ptr() as *const c_char,
    ..ZERO
};

const SDW2: SndSocAcpiMach = SndSocAcpiMach {
    link_mask: 0x7,
    links: unsafe { sdw_mockup_mic_headset_1amp.as_ptr() } as *const c_void,
    drv_name: b"sof_sdw\0".as_ptr() as *const c_char,
    sof_tplg_filename: b"sof-nvl-rt715-rt711-rt1308-mono.tplg\0".as_ptr() as *const c_char,
    ..ZERO
};

#[no_mangle]
pub static mut snd_soc_acpi_intel_nvl_sdw_machines: [SndSocAcpiMach; 4] =
    [SDW0, SDW1, SDW2, ZERO];

kernel::export_c_symbol_gpl!(snd_soc_acpi_intel_nvl_machines);
kernel::export_c_symbol_gpl!(snd_soc_acpi_intel_nvl_sdw_machines);
