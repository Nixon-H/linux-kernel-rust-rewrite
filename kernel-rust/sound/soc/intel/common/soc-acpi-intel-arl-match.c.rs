// SPDX-License-Identifier: GPL-2.0-only
//! Source-level Rust implementation of sound/soc/intel/common/soc-acpi-intel-arl-match.c.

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
unsafe impl Sync for SndSocAcpiMach {}
const _: [(); 0xd0] = [(); core::mem::size_of::<SndSocAcpiMach>()];

#[repr(C)]
pub struct SndSocAcpiCodecs {
    num_codecs: i32,
    codecs: [[u8; 16]; 3],
}
unsafe impl Sync for SndSocAcpiCodecs {}

#[repr(C)]
pub struct SndSocAcpiEndpoint {
    num: u8,
    aggregated: u8,
    group_position: u8,
    group_id: u8,
}
unsafe impl Sync for SndSocAcpiEndpoint {}

#[repr(C)]
pub struct SndSocAcpiAdrDevice {
    adr: u64,
    num_endpoints: u8,
    endpoints: *const SndSocAcpiEndpoint,
    name_prefix: *const c_char,
}
unsafe impl Sync for SndSocAcpiAdrDevice {}

#[repr(C)]
pub struct SndSocAcpiLinkAdr {
    mask: u32,
    num_adr: u32,
    adr_d: *const SndSocAcpiAdrDevice,
}
unsafe impl Sync for SndSocAcpiLinkAdr {}

#[cfg(CONFIG_ACPI)]
extern "C" {
    fn snd_soc_acpi_codec_list(arg: *mut c_void) -> *mut SndSocAcpiMach;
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

static JACK_AMP_G1_DMIC_ENDPOINTS_ENDPOINTS: [SndSocAcpiEndpoint; 3] = [
    SndSocAcpiEndpoint { num: 0, aggregated: 0, group_position: 0, group_id: 0 },
    SndSocAcpiEndpoint { num: 1, aggregated: 1, group_position: 0, group_id: 1 },
    SndSocAcpiEndpoint { num: 2, aggregated: 0, group_position: 0, group_id: 0 },
];
static CS42L43_ENDPOINTS_ENDPOINTS: [SndSocAcpiEndpoint; 4] = [
    SndSocAcpiEndpoint { num: 0, aggregated: 0, group_position: 0, group_id: 0 },
    SndSocAcpiEndpoint { num: 1, aggregated: 0, group_position: 0, group_id: 0 },
    SndSocAcpiEndpoint { num: 2, aggregated: 0, group_position: 0, group_id: 0 },
    SndSocAcpiEndpoint { num: 3, aggregated: 0, group_position: 0, group_id: 0 },
];
static ES9356_ENDPOINTS_ENDPOINTS: [SndSocAcpiEndpoint; 4] = [
    SndSocAcpiEndpoint { num: 0, aggregated: 0, group_position: 0, group_id: 0 },
    SndSocAcpiEndpoint { num: 1, aggregated: 0, group_position: 0, group_id: 0 },
    SndSocAcpiEndpoint { num: 2, aggregated: 0, group_position: 0, group_id: 0 },
    SndSocAcpiEndpoint { num: 3, aggregated: 0, group_position: 0, group_id: 0 },
];
const SINGLE_ENDPOINT_ENDPOINT: SndSocAcpiEndpoint = SndSocAcpiEndpoint { num: 0, aggregated: 0, group_position: 0, group_id: 0 };
const SPK_L_ENDPOINT_ENDPOINT: SndSocAcpiEndpoint = SndSocAcpiEndpoint { num: 0, aggregated: 1, group_position: 0, group_id: 1 };
const SPK_R_ENDPOINT_ENDPOINT: SndSocAcpiEndpoint = SndSocAcpiEndpoint { num: 0, aggregated: 1, group_position: 1, group_id: 1 };
const SPK_2_ENDPOINT_ENDPOINT: SndSocAcpiEndpoint = SndSocAcpiEndpoint { num: 0, aggregated: 1, group_position: 2, group_id: 1 };
const SPK_3_ENDPOINT_ENDPOINT: SndSocAcpiEndpoint = SndSocAcpiEndpoint { num: 0, aggregated: 1, group_position: 3, group_id: 1 };
static ARL_ESSX_83X6_CODECS: SndSocAcpiCodecs = SndSocAcpiCodecs { num_codecs: 3, codecs: [acpi_id(b"ESSX8316"), acpi_id(b"ESSX8326"), acpi_id(b"ESSX8336")] };
static ARL_RT5682_HP_CODECS: SndSocAcpiCodecs = SndSocAcpiCodecs { num_codecs: 3, codecs: [acpi_id(b"10EC5682"), acpi_id(b"RTL5682"), acpi_id(b"")] };
static ARL_LT6911_HDMI_CODECS: SndSocAcpiCodecs = SndSocAcpiCodecs { num_codecs: 3, codecs: [acpi_id(b"INTC10B0"), acpi_id(b""), acpi_id(b"")] };
static CS35L56_2_LR_ADR_ADR: [SndSocAcpiAdrDevice; 2] = [
    SndSocAcpiAdrDevice { adr: 615735004321281, num_endpoints: 1, endpoints: &SPK_L_ENDPOINT_ENDPOINT, name_prefix: b"AMP1\0".as_ptr() as *const c_char },
    SndSocAcpiAdrDevice { adr: 616834515949057, num_endpoints: 1, endpoints: &SPK_R_ENDPOINT_ENDPOINT, name_prefix: b"AMP2\0".as_ptr() as *const c_char },
];
static CS35L56_3_LR_ADR_ADR: [SndSocAcpiAdrDevice; 2] = [
    SndSocAcpiAdrDevice { adr: 897209981031937, num_endpoints: 1, endpoints: &SPK_L_ENDPOINT_ENDPOINT, name_prefix: b"AMP1\0".as_ptr() as *const c_char },
    SndSocAcpiAdrDevice { adr: 901608027543041, num_endpoints: 1, endpoints: &SPK_R_ENDPOINT_ENDPOINT, name_prefix: b"AMP2\0".as_ptr() as *const c_char },
];
static CS35L56_2_R_ADR_ADR: [SndSocAcpiAdrDevice; 2] = [
    SndSocAcpiAdrDevice { adr: 617934027576833, num_endpoints: 1, endpoints: &SPK_R_ENDPOINT_ENDPOINT, name_prefix: b"AMP3\0".as_ptr() as *const c_char },
    SndSocAcpiAdrDevice { adr: 619033539204609, num_endpoints: 1, endpoints: &SPK_3_ENDPOINT_ENDPOINT, name_prefix: b"AMP4\0".as_ptr() as *const c_char },
];
static CS35L56_3_L_ADR_ADR: [SndSocAcpiAdrDevice; 2] = [
    SndSocAcpiAdrDevice { adr: 897209981031937, num_endpoints: 1, endpoints: &SPK_L_ENDPOINT_ENDPOINT, name_prefix: b"AMP1\0".as_ptr() as *const c_char },
    SndSocAcpiAdrDevice { adr: 898309492659713, num_endpoints: 1, endpoints: &SPK_2_ENDPOINT_ENDPOINT, name_prefix: b"AMP2\0".as_ptr() as *const c_char },
];
static CS35L56_2_R1_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 616834515949057, num_endpoints: 1, endpoints: &SPK_R_ENDPOINT_ENDPOINT, name_prefix: b"AMP2\0".as_ptr() as *const c_char },
];
static CS35L56_3_L3_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 900508515915265, num_endpoints: 1, endpoints: &SPK_L_ENDPOINT_ENDPOINT, name_prefix: b"AMP1\0".as_ptr() as *const c_char },
];
static CS35L56_2_R3_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 619033539204609, num_endpoints: 1, endpoints: &SPK_R_ENDPOINT_ENDPOINT, name_prefix: b"AMP2\0".as_ptr() as *const c_char },
];
static CS35L56_3_L1_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 898309492659713, num_endpoints: 1, endpoints: &SPK_L_ENDPOINT_ENDPOINT, name_prefix: b"AMP1\0".as_ptr() as *const c_char },
];
static ES9356_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 334271727490561, num_endpoints: 4, endpoints: ES9356_ENDPOINTS_ENDPOINTS.as_ptr(), name_prefix: b"es9356\0".as_ptr() as *const c_char },
];
static CS42L43_0_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 52785051747073, num_endpoints: 4, endpoints: CS42L43_ENDPOINTS_ENDPOINTS.as_ptr(), name_prefix: b"cs42l43\0".as_ptr() as *const c_char },
];
static CS42L43_2_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 615735005168385, num_endpoints: 4, endpoints: CS42L43_ENDPOINTS_ENDPOINTS.as_ptr(), name_prefix: b"cs42l43\0".as_ptr() as *const c_char },
];
static RT711_0_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 35194522767616, num_endpoints: 1, endpoints: &SINGLE_ENDPOINT_ENDPOINT, name_prefix: b"rt711\0".as_ptr() as *const c_char },
];
static RT711_SDCA_0_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 52786708812033, num_endpoints: 1, endpoints: &SINGLE_ENDPOINT_ENDPOINT, name_prefix: b"rt711\0".as_ptr() as *const c_char },
];
static RT722_0_AGG_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 52786708816385, num_endpoints: 3, endpoints: JACK_AMP_G1_DMIC_ENDPOINTS_ENDPOINTS.as_ptr(), name_prefix: b"rt722\0".as_ptr() as *const c_char },
];
static RT712_0_AGG_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 52786708812289, num_endpoints: 3, endpoints: JACK_AMP_G1_DMIC_ENDPOINTS_ENDPOINTS.as_ptr(), name_prefix: b"rt712\0".as_ptr() as *const c_char },
];
static RT1316_3_SINGLE_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 897211639731713, num_endpoints: 1, endpoints: &SINGLE_ENDPOINT_ENDPOINT, name_prefix: b"rt1316-1\0".as_ptr() as *const c_char },
];
static RT1320_2_SINGLE_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 615736663023617, num_endpoints: 1, endpoints: &SINGLE_ENDPOINT_ENDPOINT, name_prefix: b"rt1320-1\0".as_ptr() as *const c_char },
];
static RT1320_3_GROUP1_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 897211639734273, num_endpoints: 1, endpoints: &SPK_R_ENDPOINT_ENDPOINT, name_prefix: b"rt1320-1\0".as_ptr() as *const c_char },
];
static ARL_N_MRD_ES9356_LINK1_LINK: [SndSocAcpiLinkAdr; 1] = [
    SndSocAcpiLinkAdr { mask: 2, num_adr: 1, adr_d: ES9356_ADR_ADR.as_ptr() },
];
static ARL_CS42L43_L0_LINK: [SndSocAcpiLinkAdr; 1] = [
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: CS42L43_0_ADR_ADR.as_ptr() },
];
static ARL_CS42L43_L2_LINK: [SndSocAcpiLinkAdr; 1] = [
    SndSocAcpiLinkAdr { mask: 4, num_adr: 1, adr_d: CS42L43_2_ADR_ADR.as_ptr() },
];
static ARL_CS42L43_L2_CS35L56_L3_LINK: [SndSocAcpiLinkAdr; 2] = [
    SndSocAcpiLinkAdr { mask: 4, num_adr: 1, adr_d: CS42L43_2_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 8, num_adr: 2, adr_d: CS35L56_3_LR_ADR_ADR.as_ptr() },
];
static ARL_CS42L43_L0_CS35L56_L2_LINK: [SndSocAcpiLinkAdr; 2] = [
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: CS42L43_0_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 4, num_adr: 2, adr_d: CS35L56_2_LR_ADR_ADR.as_ptr() },
];
static ARL_CS42L43_L0_CS35L56_L23_LINK: [SndSocAcpiLinkAdr; 3] = [
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: CS42L43_0_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 4, num_adr: 2, adr_d: CS35L56_2_R_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 8, num_adr: 2, adr_d: CS35L56_3_L_ADR_ADR.as_ptr() },
];
static ARL_CS42L43_L0_CS35L56_2_L23_LINK: [SndSocAcpiLinkAdr; 3] = [
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: CS42L43_0_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 4, num_adr: 1, adr_d: CS35L56_2_R1_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 8, num_adr: 1, adr_d: CS35L56_3_L3_ADR_ADR.as_ptr() },
];
static ARL_CS42L43_L0_CS35L56_3_L23_LINK: [SndSocAcpiLinkAdr; 3] = [
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: CS42L43_0_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 4, num_adr: 1, adr_d: CS35L56_2_R3_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 8, num_adr: 1, adr_d: CS35L56_3_L1_ADR_ADR.as_ptr() },
];
static ARL_RVP_LINK: [SndSocAcpiLinkAdr; 1] = [
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: RT711_0_ADR_ADR.as_ptr() },
];
static ARL_SDCA_RVP_LINK: [SndSocAcpiLinkAdr; 1] = [
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: RT711_SDCA_0_ADR_ADR.as_ptr() },
];
static ARL_RT711_L0_RT1316_L3_LINK: [SndSocAcpiLinkAdr; 2] = [
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: RT711_SDCA_0_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 8, num_adr: 1, adr_d: RT1316_3_SINGLE_ADR_ADR.as_ptr() },
];
static ARL_RT722_L0_RT1320_L2_LINK: [SndSocAcpiLinkAdr; 2] = [
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: RT722_0_AGG_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 4, num_adr: 1, adr_d: RT1320_2_SINGLE_ADR_ADR.as_ptr() },
];
static ARL_RT712_L0_RT1320_L3_LINK: [SndSocAcpiLinkAdr; 2] = [
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: RT712_0_AGG_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 8, num_adr: 1, adr_d: RT1320_3_GROUP1_ADR_ADR.as_ptr() },
];
extern "C" { fn sof_sdw_get_tplg_files(card: *mut c_void, mach: *const SndSocAcpiMach, prefix: *const c_char, tplg_files: *mut c_void, best_effort: bool) -> i32; }
extern "C" { fn snd_soc_acpi_intel_sdca_is_device_rt712_vb(arg: *mut c_void) -> bool; }
const SND_SOC_ACPI_INTEL_ARL_MACHINES_ENTRIES: [SndSocAcpiMach; 5] = [
    SndSocAcpiMach { comp_ids: &ARL_ESSX_83X6_CODECS as *const SndSocAcpiCodecs as *const c_void, drv_name: b"arl_es83x6_c1_h02\0".as_ptr() as *const c_char, machine_quirk: CODEC_LIST, quirk_data: &ARL_LT6911_HDMI_CODECS as *const SndSocAcpiCodecs as *const c_void, sof_tplg_filename: b"sof-arl-es83x6-ssp1-hdmi-ssp02.tplg\0".as_ptr() as *const c_char, ..ZERO },
    SndSocAcpiMach { comp_ids: &ARL_ESSX_83X6_CODECS as *const SndSocAcpiCodecs as *const c_void, drv_name: b"sof-essx8336\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-arl-es8336\0".as_ptr() as *const c_char, tplg_quirk_mask: 7, ..ZERO },
    SndSocAcpiMach { comp_ids: &ARL_RT5682_HP_CODECS as *const SndSocAcpiCodecs as *const c_void, drv_name: b"arl_rt5682_c1_h02\0".as_ptr() as *const c_char, machine_quirk: CODEC_LIST, quirk_data: &ARL_LT6911_HDMI_CODECS as *const SndSocAcpiCodecs as *const c_void, sof_tplg_filename: b"sof-arl-rt5682-ssp1-hdmi-ssp02.tplg\0".as_ptr() as *const c_char, ..ZERO },
    SndSocAcpiMach { id: acpi_id(b"INTC10B0"), drv_name: b"arl_lt6911_hdmi_ssp\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-arl-hdmi-ssp02.tplg\0".as_ptr() as *const c_char, ..ZERO },
    ZERO,
];
#[no_mangle]
pub static mut snd_soc_acpi_intel_arl_machines: [SndSocAcpiMach; 5] = SND_SOC_ACPI_INTEL_ARL_MACHINES_ENTRIES;
const SND_SOC_ACPI_INTEL_ARL_SDW_MACHINES_ENTRIES: [SndSocAcpiMach; 14] = [
    SndSocAcpiMach { link_mask: 13, links: ARL_CS42L43_L0_CS35L56_L23_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-arl-cs42l43-l0-cs35l56-l23.tplg\0".as_ptr() as *const c_char, get_function_tplg_files: Some(sof_sdw_get_tplg_files), ..ZERO },
    SndSocAcpiMach { link_mask: 13, links: ARL_CS42L43_L0_CS35L56_2_L23_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-arl-cs42l43-l0-cs35l56-l23.tplg\0".as_ptr() as *const c_char, get_function_tplg_files: Some(sof_sdw_get_tplg_files), ..ZERO },
    SndSocAcpiMach { link_mask: 13, links: ARL_CS42L43_L0_CS35L56_3_L23_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-arl-cs42l43-l0-cs35l56-l23.tplg\0".as_ptr() as *const c_char, get_function_tplg_files: Some(sof_sdw_get_tplg_files), ..ZERO },
    SndSocAcpiMach { link_mask: 5, links: ARL_CS42L43_L0_CS35L56_L2_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-arl-cs42l43-l0-cs35l56-l2.tplg\0".as_ptr() as *const c_char, get_function_tplg_files: Some(sof_sdw_get_tplg_files), ..ZERO },
    SndSocAcpiMach { link_mask: 5, links: ARL_RT722_L0_RT1320_L2_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-arl-rt722-l0_rt1320-l2.tplg\0".as_ptr() as *const c_char, get_function_tplg_files: Some(sof_sdw_get_tplg_files), ..ZERO },
    SndSocAcpiMach { link_mask: 9, links: ARL_RT711_L0_RT1316_L3_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-arl-rt711-l0-rt1316-l3.tplg\0".as_ptr() as *const c_char, get_function_tplg_files: Some(sof_sdw_get_tplg_files), ..ZERO },
    SndSocAcpiMach { link_mask: 9, links: ARL_RT712_L0_RT1320_L3_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, machine_check: Some(snd_soc_acpi_intel_sdca_is_device_rt712_vb), sof_tplg_filename: b"sof-arl-rt712-l0-rt1320-l3.tplg\0".as_ptr() as *const c_char, get_function_tplg_files: Some(sof_sdw_get_tplg_files), ..ZERO },
    SndSocAcpiMach { link_mask: 12, links: ARL_CS42L43_L2_CS35L56_L3_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-arl-cs42l43-l2-cs35l56-l3.tplg\0".as_ptr() as *const c_char, get_function_tplg_files: Some(sof_sdw_get_tplg_files), ..ZERO },
    SndSocAcpiMach { link_mask: 1, links: ARL_CS42L43_L0_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-arl-cs42l43-l0.tplg\0".as_ptr() as *const c_char, get_function_tplg_files: Some(sof_sdw_get_tplg_files), ..ZERO },
    SndSocAcpiMach { link_mask: 1, links: ARL_RVP_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-arl-rt711.tplg\0".as_ptr() as *const c_char, get_function_tplg_files: Some(sof_sdw_get_tplg_files), ..ZERO },
    SndSocAcpiMach { link_mask: 1, links: ARL_SDCA_RVP_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-arl-rt711-l0.tplg\0".as_ptr() as *const c_char, get_function_tplg_files: Some(sof_sdw_get_tplg_files), ..ZERO },
    SndSocAcpiMach { link_mask: 4, links: ARL_CS42L43_L2_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-arl-cs42l43-l2.tplg\0".as_ptr() as *const c_char, get_function_tplg_files: Some(sof_sdw_get_tplg_files), ..ZERO },
    SndSocAcpiMach { link_mask: 2, links: ARL_N_MRD_ES9356_LINK1_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-arl-es9356.tplg\0".as_ptr() as *const c_char, get_function_tplg_files: Some(sof_sdw_get_tplg_files), ..ZERO },
    ZERO,
];
#[no_mangle]
pub static mut snd_soc_acpi_intel_arl_sdw_machines: [SndSocAcpiMach; 14] = SND_SOC_ACPI_INTEL_ARL_SDW_MACHINES_ENTRIES;

kernel::export_c_symbol_gpl!(snd_soc_acpi_intel_arl_machines);
kernel::export_c_symbol_gpl!(snd_soc_acpi_intel_arl_sdw_machines);

