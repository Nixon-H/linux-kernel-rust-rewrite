// SPDX-License-Identifier: GPL-2.0-only
//! Source-level Rust implementation of sound/soc/intel/common/soc-acpi-intel-ptl-match.c.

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

static JACK_DMIC_ENDPOINTS_ENDPOINTS: [SndSocAcpiEndpoint; 2] = [
    SndSocAcpiEndpoint { num: 0, aggregated: 0, group_position: 0, group_id: 0 },
    SndSocAcpiEndpoint { num: 1, aggregated: 0, group_position: 0, group_id: 0 },
];
static JACK_AMP_G1_DMIC_ENDPOINTS_ENDPOINTS: [SndSocAcpiEndpoint; 3] = [
    SndSocAcpiEndpoint { num: 0, aggregated: 0, group_position: 0, group_id: 0 },
    SndSocAcpiEndpoint { num: 1, aggregated: 1, group_position: 0, group_id: 1 },
    SndSocAcpiEndpoint { num: 2, aggregated: 0, group_position: 0, group_id: 0 },
];
static CS42L43_AMP_SPKAGG_ENDPOINTS_ENDPOINTS: [SndSocAcpiEndpoint; 4] = [
    SndSocAcpiEndpoint { num: 0, aggregated: 0, group_position: 0, group_id: 0 },
    SndSocAcpiEndpoint { num: 1, aggregated: 0, group_position: 0, group_id: 0 },
    SndSocAcpiEndpoint { num: 2, aggregated: 0, group_position: 0, group_id: 0 },
    SndSocAcpiEndpoint { num: 3, aggregated: 1, group_position: 0, group_id: 1 },
];
const SINGLE_ENDPOINT_ENDPOINT: SndSocAcpiEndpoint = SndSocAcpiEndpoint { num: 0, aggregated: 0, group_position: 0, group_id: 0 };
const SPK_L_ENDPOINT_ENDPOINT: SndSocAcpiEndpoint = SndSocAcpiEndpoint { num: 0, aggregated: 1, group_position: 0, group_id: 1 };
const SPK_R_ENDPOINT_ENDPOINT: SndSocAcpiEndpoint = SndSocAcpiEndpoint { num: 0, aggregated: 1, group_position: 1, group_id: 1 };
static PTL_RT5682_RT5682S_HP_CODECS: SndSocAcpiCodecs = SndSocAcpiCodecs { num_codecs: 3, codecs: [acpi_id(b"10EC5682"), acpi_id(b"RTL5682"), acpi_id(b"")] };
static PTL_ESSX_83X6_CODECS: SndSocAcpiCodecs = SndSocAcpiCodecs { num_codecs: 3, codecs: [acpi_id(b"ESSX8316"), acpi_id(b"ESSX8326"), acpi_id(b"ESSX8336")] };
static PTL_LT6911_HDMI_CODECS: SndSocAcpiCodecs = SndSocAcpiCodecs { num_codecs: 3, codecs: [acpi_id(b"INTC10B0"), acpi_id(b""), acpi_id(b"")] };
static CS42L43_3_AGG_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 897209981879041, num_endpoints: 4, endpoints: CS42L43_AMP_SPKAGG_ENDPOINTS_ENDPOINTS.as_ptr(), name_prefix: b"cs42l43\0".as_ptr() as *const c_char },
];
static CS35L56_2_LR_ADR_ADR: [SndSocAcpiAdrDevice; 2] = [
    SndSocAcpiAdrDevice { adr: 615735004321281, num_endpoints: 1, endpoints: &SPK_L_ENDPOINT_ENDPOINT, name_prefix: b"AMP1\0".as_ptr() as *const c_char },
    SndSocAcpiAdrDevice { adr: 616834515949057, num_endpoints: 1, endpoints: &SPK_R_ENDPOINT_ENDPOINT, name_prefix: b"AMP2\0".as_ptr() as *const c_char },
];
static RT711_SDCA_0_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 52786708812033, num_endpoints: 1, endpoints: &SINGLE_ENDPOINT_ENDPOINT, name_prefix: b"rt711\0".as_ptr() as *const c_char },
];
static RT712_VB_2_GROUP1_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 615736662233601, num_endpoints: 3, endpoints: JACK_AMP_G1_DMIC_ENDPOINTS_ENDPOINTS.as_ptr(), name_prefix: b"rt712\0".as_ptr() as *const c_char },
];
static RT712_VB_3_GROUP1_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 897211638944257, num_endpoints: 3, endpoints: JACK_AMP_G1_DMIC_ENDPOINTS_ENDPOINTS.as_ptr(), name_prefix: b"rt712\0".as_ptr() as *const c_char },
];
static RT713_VB_2_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 615736662233857, num_endpoints: 2, endpoints: JACK_DMIC_ENDPOINTS_ENDPOINTS.as_ptr(), name_prefix: b"rt713\0".as_ptr() as *const c_char },
];
static RT713_VB_3_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 897211638944513, num_endpoints: 2, endpoints: JACK_DMIC_ENDPOINTS_ENDPOINTS.as_ptr(), name_prefix: b"rt713\0".as_ptr() as *const c_char },
];
static RT1320_3_GROUP1_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 897211639734273, num_endpoints: 1, endpoints: &SPK_R_ENDPOINT_ENDPOINT, name_prefix: b"rt1320-1\0".as_ptr() as *const c_char },
];
static RT722_0_AGG_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 52786708816385, num_endpoints: 3, endpoints: JACK_AMP_G1_DMIC_ENDPOINTS_ENDPOINTS.as_ptr(), name_prefix: b"rt722\0".as_ptr() as *const c_char },
];
static RT1320_1_GROUP1_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 334261686312961, num_endpoints: 1, endpoints: &SPK_R_ENDPOINT_ENDPOINT, name_prefix: b"rt1320-1\0".as_ptr() as *const c_char },
];
static RT1320_1_GROUP2_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 334261686312961, num_endpoints: 1, endpoints: &SPK_L_ENDPOINT_ENDPOINT, name_prefix: b"rt1320-1\0".as_ptr() as *const c_char },
];
static RT1320_2_GROUP1_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 615736663023617, num_endpoints: 1, endpoints: &SPK_R_ENDPOINT_ENDPOINT, name_prefix: b"rt1320-1\0".as_ptr() as *const c_char },
];
static RT1320_2_GROUP2_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 615736663023617, num_endpoints: 1, endpoints: &SPK_R_ENDPOINT_ENDPOINT, name_prefix: b"rt1320-2\0".as_ptr() as *const c_char },
];
static RT1320_2_GROUP2_L_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 615736663023617, num_endpoints: 1, endpoints: &SPK_L_ENDPOINT_ENDPOINT, name_prefix: b"rt1320-1\0".as_ptr() as *const c_char },
];
static RT1320_3_GROUP2_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 897211639734273, num_endpoints: 1, endpoints: &SPK_R_ENDPOINT_ENDPOINT, name_prefix: b"rt1320-2\0".as_ptr() as *const c_char },
];
static PTL_CS42L43_AGG_L3_CS35L56_L2_LINK: [SndSocAcpiLinkAdr; 2] = [
    SndSocAcpiLinkAdr { mask: 8, num_adr: 1, adr_d: CS42L43_3_AGG_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 4, num_adr: 2, adr_d: CS35L56_2_LR_ADR_ADR.as_ptr() },
];
static PTL_RT722_L0_RT1320_L23_LINK: [SndSocAcpiLinkAdr; 3] = [
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: RT722_0_AGG_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 4, num_adr: 1, adr_d: RT1320_2_GROUP2_L_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 8, num_adr: 1, adr_d: RT1320_3_GROUP2_ADR_ADR.as_ptr() },
];
static PTL_RVP_LINK: [SndSocAcpiLinkAdr; 1] = [
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: RT711_SDCA_0_ADR_ADR.as_ptr() },
];
static PTL_SDW_RT713_VB_L2_RT1320_L13_LINK: [SndSocAcpiLinkAdr; 3] = [
    SndSocAcpiLinkAdr { mask: 4, num_adr: 1, adr_d: RT713_VB_2_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 2, num_adr: 1, adr_d: RT1320_1_GROUP2_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 8, num_adr: 1, adr_d: RT1320_3_GROUP2_ADR_ADR.as_ptr() },
];
static PTL_SDW_RT713_VB_L3_RT1320_L12_LINK: [SndSocAcpiLinkAdr; 3] = [
    SndSocAcpiLinkAdr { mask: 8, num_adr: 1, adr_d: RT713_VB_3_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 2, num_adr: 1, adr_d: RT1320_1_GROUP2_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 4, num_adr: 1, adr_d: RT1320_2_GROUP2_ADR_ADR.as_ptr() },
];
static PTL_SDW_RT713_VB_L3_RT1320_L1_LINK: [SndSocAcpiLinkAdr; 2] = [
    SndSocAcpiLinkAdr { mask: 8, num_adr: 1, adr_d: RT713_VB_3_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 2, num_adr: 1, adr_d: RT1320_1_GROUP2_ADR_ADR.as_ptr() },
];
static PTL_SDW_RT712_VB_L2_RT1320_L1_LINK: [SndSocAcpiLinkAdr; 2] = [
    SndSocAcpiLinkAdr { mask: 4, num_adr: 1, adr_d: RT712_VB_2_GROUP1_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 2, num_adr: 1, adr_d: RT1320_1_GROUP1_ADR_ADR.as_ptr() },
];
static PTL_SDW_RT712_VB_L3_RT1320_L2_LINK: [SndSocAcpiLinkAdr; 2] = [
    SndSocAcpiLinkAdr { mask: 8, num_adr: 1, adr_d: RT712_VB_3_GROUP1_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 4, num_adr: 1, adr_d: RT1320_2_GROUP1_ADR_ADR.as_ptr() },
];
static PTL_SDW_RT712_VB_L3_RT1320_L3_LINK: [SndSocAcpiLinkAdr; 2] = [
    SndSocAcpiLinkAdr { mask: 8, num_adr: 1, adr_d: RT712_VB_3_GROUP1_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 8, num_adr: 1, adr_d: RT1320_3_GROUP1_ADR_ADR.as_ptr() },
];
extern "C" { fn sof_sdw_get_tplg_files(card: *mut c_void, mach: *const SndSocAcpiMach, prefix: *const c_char, tplg_files: *mut c_void, best_effort: bool) -> i32; }
extern "C" { fn snd_soc_acpi_intel_no_function_topology(arg: *mut c_void) -> bool; }
extern "C" { fn snd_soc_acpi_intel_rt712_vb_no_function_topology(arg: *mut c_void) -> bool; }
extern "C" { fn snd_soc_acpi_intel_sdca_is_device_rt712_vb(arg: *mut c_void) -> bool; }
extern "C" { static sdw_mockup_headset_1amp_mic: [SndSocAcpiLinkAdr; 0]; }
extern "C" { static sdw_mockup_headset_2amps_mic: [SndSocAcpiLinkAdr; 0]; }
extern "C" { static sdw_mockup_mic_headset_1amp: [SndSocAcpiLinkAdr; 0]; }
extern "C" { static sdw_mockup_multi_func: [SndSocAcpiLinkAdr; 0]; }
const SND_SOC_ACPI_INTEL_PTL_MACHINES_ENTRIES: [SndSocAcpiMach; 6] = [
    SndSocAcpiMach { comp_ids: &PTL_RT5682_RT5682S_HP_CODECS as *const SndSocAcpiCodecs as *const c_void, drv_name: b"ptl_rt5682_c1_h02\0".as_ptr() as *const c_char, machine_quirk: CODEC_LIST, quirk_data: &PTL_LT6911_HDMI_CODECS as *const SndSocAcpiCodecs as *const c_void, sof_tplg_filename: b"sof-ptl-rt5682-ssp1-hdmi-ssp02.tplg\0".as_ptr() as *const c_char, ..ZERO },
    SndSocAcpiMach { comp_ids: &PTL_RT5682_RT5682S_HP_CODECS as *const SndSocAcpiCodecs as *const c_void, drv_name: b"ptl_rt5682_def\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-ptl\0".as_ptr() as *const c_char, tplg_quirk_mask: 24, ..ZERO },
    SndSocAcpiMach { comp_ids: &PTL_ESSX_83X6_CODECS as *const SndSocAcpiCodecs as *const c_void, drv_name: b"ptl_es83x6_c1_h02\0".as_ptr() as *const c_char, machine_quirk: CODEC_LIST, quirk_data: &PTL_LT6911_HDMI_CODECS as *const SndSocAcpiCodecs as *const c_void, sof_tplg_filename: b"sof-ptl-es83x6-ssp1-hdmi-ssp02.tplg\0".as_ptr() as *const c_char, ..ZERO },
    SndSocAcpiMach { comp_ids: &PTL_ESSX_83X6_CODECS as *const SndSocAcpiCodecs as *const c_void, drv_name: b"sof-essx8336\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-ptl-es8336\0".as_ptr() as *const c_char, tplg_quirk_mask: 7, ..ZERO },
    SndSocAcpiMach { id: acpi_id(b"INTC10B0"), drv_name: b"ptl_lt6911_hdmi_ssp\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-ptl-hdmi-ssp02.tplg\0".as_ptr() as *const c_char, ..ZERO },
    ZERO,
];
#[no_mangle]
pub static mut snd_soc_acpi_intel_ptl_machines: [SndSocAcpiMach; 6] = SND_SOC_ACPI_INTEL_PTL_MACHINES_ENTRIES;
const SND_SOC_ACPI_INTEL_PTL_SDW_MACHINES_ENTRIES: [SndSocAcpiMach; 14] = [
    SndSocAcpiMach { link_mask: 15, links: unsafe { sdw_mockup_headset_2amps_mic.as_ptr() } as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-ptl-rt711-rt1308-rt715.tplg\0".as_ptr() as *const c_char, ..ZERO },
    SndSocAcpiMach { link_mask: 11, links: unsafe { sdw_mockup_headset_1amp_mic.as_ptr() } as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-ptl-rt711-rt1308-mono-rt715.tplg\0".as_ptr() as *const c_char, ..ZERO },
    SndSocAcpiMach { link_mask: 7, links: unsafe { sdw_mockup_mic_headset_1amp.as_ptr() } as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-ptl-rt715-rt711-rt1308-mono.tplg\0".as_ptr() as *const c_char, ..ZERO },
    SndSocAcpiMach { link_mask: 1, links: unsafe { sdw_mockup_multi_func.as_ptr() } as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-ptl-rt722.tplg\0".as_ptr() as *const c_char, ..ZERO },
    SndSocAcpiMach { link_mask: 14, links: PTL_SDW_RT713_VB_L2_RT1320_L13_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, machine_check: Some(snd_soc_acpi_intel_sdca_is_device_rt712_vb), sof_tplg_filename: b"sof-ptl-rt713-l2-rt1320-l13.tplg\0".as_ptr() as *const c_char, get_function_tplg_files: Some(sof_sdw_get_tplg_files), ..ZERO },
    SndSocAcpiMach { link_mask: 14, links: PTL_SDW_RT713_VB_L3_RT1320_L12_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, machine_check: Some(snd_soc_acpi_intel_sdca_is_device_rt712_vb), sof_tplg_filename: b"sof-ptl-rt713-l3-rt1320-l12.tplg\0".as_ptr() as *const c_char, get_function_tplg_files: Some(sof_sdw_get_tplg_files), ..ZERO },
    SndSocAcpiMach { link_mask: 10, links: PTL_SDW_RT713_VB_L3_RT1320_L1_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-ptl-rt713-l3-rt1320-l1.tplg\0".as_ptr() as *const c_char, get_function_tplg_files: Some(sof_sdw_get_tplg_files), ..ZERO },
    SndSocAcpiMach { link_mask: 13, links: PTL_RT722_L0_RT1320_L23_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-ptl-rt722-l0-rt1320-l23.tplg\0".as_ptr() as *const c_char, machine_check: Some(snd_soc_acpi_intel_no_function_topology), ..ZERO },
    SndSocAcpiMach { link_mask: 6, links: PTL_SDW_RT712_VB_L2_RT1320_L1_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, machine_check: Some(snd_soc_acpi_intel_sdca_is_device_rt712_vb), sof_tplg_filename: b"sof-ptl-rt712-l2-rt1320-l1.tplg\0".as_ptr() as *const c_char, get_function_tplg_files: Some(sof_sdw_get_tplg_files), ..ZERO },
    SndSocAcpiMach { link_mask: 12, links: PTL_SDW_RT712_VB_L3_RT1320_L2_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, machine_check: Some(snd_soc_acpi_intel_sdca_is_device_rt712_vb), sof_tplg_filename: b"sof-ptl-rt712-l3-rt1320-l2.tplg\0".as_ptr() as *const c_char, get_function_tplg_files: Some(sof_sdw_get_tplg_files), ..ZERO },
    SndSocAcpiMach { link_mask: 12, links: PTL_CS42L43_AGG_L3_CS35L56_L2_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, machine_check: Some(snd_soc_acpi_intel_no_function_topology), sof_tplg_filename: b"sof-ptl-cs42l43-agg-l3-cs35l56-l2.tplg\0".as_ptr() as *const c_char, ..ZERO },
    SndSocAcpiMach { link_mask: 1, links: PTL_RVP_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-ptl-rt711.tplg\0".as_ptr() as *const c_char, get_function_tplg_files: Some(sof_sdw_get_tplg_files), ..ZERO },
    SndSocAcpiMach { link_mask: 8, links: PTL_SDW_RT712_VB_L3_RT1320_L3_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, machine_check: Some(snd_soc_acpi_intel_rt712_vb_no_function_topology), sof_tplg_filename: b"sof-ptl-rt712-l3-rt1320-l3.tplg\0".as_ptr() as *const c_char, ..ZERO },
    ZERO,
];
#[no_mangle]
pub static mut snd_soc_acpi_intel_ptl_sdw_machines: [SndSocAcpiMach; 14] = SND_SOC_ACPI_INTEL_PTL_SDW_MACHINES_ENTRIES;

kernel::export_c_symbol_gpl!(snd_soc_acpi_intel_ptl_machines);
kernel::export_c_symbol_gpl!(snd_soc_acpi_intel_ptl_sdw_machines);

