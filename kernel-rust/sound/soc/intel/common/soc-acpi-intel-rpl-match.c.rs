// SPDX-License-Identifier: GPL-2.0-only
//! Source-level Rust implementation of sound/soc/intel/common/soc-acpi-intel-rpl-match.c.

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

static CS42L43_ENDPOINTS_ENDPOINTS: [SndSocAcpiEndpoint; 4] = [
    SndSocAcpiEndpoint { num: 0, aggregated: 0, group_position: 0, group_id: 0 },
    SndSocAcpiEndpoint { num: 1, aggregated: 0, group_position: 0, group_id: 0 },
    SndSocAcpiEndpoint { num: 2, aggregated: 0, group_position: 0, group_id: 0 },
    SndSocAcpiEndpoint { num: 3, aggregated: 0, group_position: 0, group_id: 0 },
];
const SINGLE_ENDPOINT_ENDPOINT: SndSocAcpiEndpoint = SndSocAcpiEndpoint { num: 0, aggregated: 0, group_position: 0, group_id: 0 };
const SPK_L_ENDPOINT_ENDPOINT: SndSocAcpiEndpoint = SndSocAcpiEndpoint { num: 0, aggregated: 1, group_position: 0, group_id: 1 };
const SPK_R_ENDPOINT_ENDPOINT: SndSocAcpiEndpoint = SndSocAcpiEndpoint { num: 0, aggregated: 1, group_position: 1, group_id: 1 };
static RPL_RT5682_HP_CODECS: SndSocAcpiCodecs = SndSocAcpiCodecs { num_codecs: 3, codecs: [acpi_id(b"10EC5682"), acpi_id(b"RTL5682"), acpi_id(b"")] };
static RPL_ESSX_83X6_CODECS: SndSocAcpiCodecs = SndSocAcpiCodecs { num_codecs: 3, codecs: [acpi_id(b"ESSX8316"), acpi_id(b"ESSX8326"), acpi_id(b"ESSX8336")] };
static RPL_MAX98357A_AMP_CODECS: SndSocAcpiCodecs = SndSocAcpiCodecs { num_codecs: 3, codecs: [acpi_id(b"MX98357A"), acpi_id(b""), acpi_id(b"")] };
static RPL_LT6911_HDMI_CODECS: SndSocAcpiCodecs = SndSocAcpiCodecs { num_codecs: 3, codecs: [acpi_id(b"INTC10B0"), acpi_id(b""), acpi_id(b"")] };
static CS42L43_0_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 52785051747073, num_endpoints: 4, endpoints: CS42L43_ENDPOINTS_ENDPOINTS.as_ptr(), name_prefix: b"cs42l43\0".as_ptr() as *const c_char },
];
static RT711_0_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 35194522767616, num_endpoints: 1, endpoints: &SINGLE_ENDPOINT_ENDPOINT, name_prefix: b"rt711\0".as_ptr() as *const c_char },
];
static RT711_SDCA_0_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 52786708812033, num_endpoints: 1, endpoints: &SINGLE_ENDPOINT_ENDPOINT, name_prefix: b"rt711\0".as_ptr() as *const c_char },
];
static RT711_SDCA_2_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 615736662233345, num_endpoints: 1, endpoints: &SINGLE_ENDPOINT_ENDPOINT, name_prefix: b"rt711\0".as_ptr() as *const c_char },
];
static RT1316_1_GROUP1_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 335361197938177, num_endpoints: 1, endpoints: &SPK_L_ENDPOINT_ENDPOINT, name_prefix: b"rt1316-1\0".as_ptr() as *const c_char },
];
static RT1316_2_GROUP1_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 615736663021057, num_endpoints: 1, endpoints: &SPK_R_ENDPOINT_ENDPOINT, name_prefix: b"rt1316-2\0".as_ptr() as *const c_char },
];
static RT1316_3_GROUP1_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 897211639731713, num_endpoints: 1, endpoints: &SPK_R_ENDPOINT_ENDPOINT, name_prefix: b"rt1316-2\0".as_ptr() as *const c_char },
];
static RT1316_0_GROUP2_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 52786709599745, num_endpoints: 1, endpoints: &SPK_L_ENDPOINT_ENDPOINT, name_prefix: b"rt1316-1\0".as_ptr() as *const c_char },
];
static RT1316_1_GROUP2_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 335361197938177, num_endpoints: 1, endpoints: &SPK_R_ENDPOINT_ENDPOINT, name_prefix: b"rt1316-2\0".as_ptr() as *const c_char },
];
static RT1318_1_GROUP1_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 336460709566465, num_endpoints: 1, endpoints: &SPK_L_ENDPOINT_ENDPOINT, name_prefix: b"rt1318-1\0".as_ptr() as *const c_char },
];
static RT1318_2_GROUP1_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 615736663021569, num_endpoints: 1, endpoints: &SPK_R_ENDPOINT_ENDPOINT, name_prefix: b"rt1318-2\0".as_ptr() as *const c_char },
];
static RT714_0_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 52786708812801, num_endpoints: 1, endpoints: &SINGLE_ENDPOINT_ENDPOINT, name_prefix: b"rt714\0".as_ptr() as *const c_char },
];
static RT714_2_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 615736662234113, num_endpoints: 1, endpoints: &SINGLE_ENDPOINT_ENDPOINT, name_prefix: b"rt714\0".as_ptr() as *const c_char },
];
static RT714_3_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 897211638944769, num_endpoints: 1, endpoints: &SINGLE_ENDPOINT_ENDPOINT, name_prefix: b"rt714\0".as_ptr() as *const c_char },
];
static RPL_RVP_LINK: [SndSocAcpiLinkAdr; 1] = [
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: RT711_0_ADR_ADR.as_ptr() },
];
static RPL_CS42L43_L0_LINK: [SndSocAcpiLinkAdr; 1] = [
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: CS42L43_0_ADR_ADR.as_ptr() },
];
static RPL_SDCA_3_IN_1_LINK: [SndSocAcpiLinkAdr; 4] = [
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: RT711_SDCA_0_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 2, num_adr: 1, adr_d: RT1316_1_GROUP1_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 4, num_adr: 1, adr_d: RT714_2_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 8, num_adr: 1, adr_d: RT1316_3_GROUP1_ADR_ADR.as_ptr() },
];
static RPL_SDW_RT711_LINK0_RT1316_LINK12_RT714_LINK3_LINK: [SndSocAcpiLinkAdr; 4] = [
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: RT711_SDCA_0_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 2, num_adr: 1, adr_d: RT1316_1_GROUP1_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 4, num_adr: 1, adr_d: RT1316_2_GROUP1_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 8, num_adr: 1, adr_d: RT714_3_ADR_ADR.as_ptr() },
];
static RPL_SDW_RT711_LINK2_RT1316_LINK01_RT714_LINK3_LINK: [SndSocAcpiLinkAdr; 4] = [
    SndSocAcpiLinkAdr { mask: 4, num_adr: 1, adr_d: RT711_SDCA_2_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: RT1316_0_GROUP2_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 2, num_adr: 1, adr_d: RT1316_1_GROUP2_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 8, num_adr: 1, adr_d: RT714_3_ADR_ADR.as_ptr() },
];
static RPL_SDW_RT711_LINK2_RT1316_LINK01_LINK: [SndSocAcpiLinkAdr; 3] = [
    SndSocAcpiLinkAdr { mask: 4, num_adr: 1, adr_d: RT711_SDCA_2_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: RT1316_0_GROUP2_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 2, num_adr: 1, adr_d: RT1316_1_GROUP2_ADR_ADR.as_ptr() },
];
static RPL_SDW_RT711_LINK0_RT1316_LINK12_LINK: [SndSocAcpiLinkAdr; 3] = [
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: RT711_SDCA_0_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 2, num_adr: 1, adr_d: RT1316_1_GROUP1_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 4, num_adr: 1, adr_d: RT1316_2_GROUP1_ADR_ADR.as_ptr() },
];
static RPL_SDW_RT711_LINK0_RT1318_LINK12_RT714_LINK3_LINK: [SndSocAcpiLinkAdr; 4] = [
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: RT711_SDCA_0_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 2, num_adr: 1, adr_d: RT1318_1_GROUP1_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 4, num_adr: 1, adr_d: RT1318_2_GROUP1_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 8, num_adr: 1, adr_d: RT714_3_ADR_ADR.as_ptr() },
];
static RPL_SDW_RT711_LINK0_RT1318_LINK12_LINK: [SndSocAcpiLinkAdr; 3] = [
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: RT711_SDCA_0_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 2, num_adr: 1, adr_d: RT1318_1_GROUP1_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 4, num_adr: 1, adr_d: RT1318_2_GROUP1_ADR_ADR.as_ptr() },
];
static RPL_SDW_RT1316_LINK12_RT714_LINK0_LINK: [SndSocAcpiLinkAdr; 3] = [
    SndSocAcpiLinkAdr { mask: 2, num_adr: 1, adr_d: RT1316_1_GROUP1_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 4, num_adr: 1, adr_d: RT1316_2_GROUP1_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: RT714_0_ADR_ADR.as_ptr() },
];
static RPL_SDCA_RVP_LINK: [SndSocAcpiLinkAdr; 1] = [
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: RT711_SDCA_0_ADR_ADR.as_ptr() },
];
static RPLP_CRB_LINK: [SndSocAcpiLinkAdr; 1] = [
    SndSocAcpiLinkAdr { mask: 4, num_adr: 1, adr_d: RT711_SDCA_2_ADR_ADR.as_ptr() },
];
const SND_SOC_ACPI_INTEL_RPL_MACHINES_ENTRIES: [SndSocAcpiMach; 11] = [
    SndSocAcpiMach { comp_ids: &RPL_RT5682_HP_CODECS as *const SndSocAcpiCodecs as *const c_void, drv_name: b"rpl_mx98357_rt5682\0".as_ptr() as *const c_char, machine_quirk: CODEC_LIST, quirk_data: &RPL_MAX98357A_AMP_CODECS as *const SndSocAcpiCodecs as *const c_void, sof_tplg_filename: b"sof-rpl-max98357a-rt5682.tplg\0".as_ptr() as *const c_char, ..ZERO },
    SndSocAcpiMach { comp_ids: &RPL_RT5682_HP_CODECS as *const SndSocAcpiCodecs as *const c_void, drv_name: b"rpl_rt5682_c1_h02\0".as_ptr() as *const c_char, machine_quirk: CODEC_LIST, quirk_data: &RPL_LT6911_HDMI_CODECS as *const SndSocAcpiCodecs as *const c_void, sof_tplg_filename: b"sof-rpl-rt5682-ssp1-hdmi-ssp02.tplg\0".as_ptr() as *const c_char, ..ZERO },
    SndSocAcpiMach { comp_ids: &RPL_ESSX_83X6_CODECS as *const SndSocAcpiCodecs as *const c_void, drv_name: b"rpl_es83x6_c1_h02\0".as_ptr() as *const c_char, machine_quirk: CODEC_LIST, quirk_data: &RPL_LT6911_HDMI_CODECS as *const SndSocAcpiCodecs as *const c_void, sof_tplg_filename: b"sof-rpl-es83x6-ssp1-hdmi-ssp02.tplg\0".as_ptr() as *const c_char, ..ZERO },
    SndSocAcpiMach { comp_ids: &RPL_ESSX_83X6_CODECS as *const SndSocAcpiCodecs as *const c_void, drv_name: b"sof-essx8336\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-rpl-es83x6\0".as_ptr() as *const c_char, tplg_quirk_mask: 7, ..ZERO },
    SndSocAcpiMach { id: acpi_id(b"CS42L42_ACPI_HID"), drv_name: b"rpl_cs42l42_def\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-rpl\0".as_ptr() as *const c_char, tplg_quirk_mask: 24, ..ZERO },
    SndSocAcpiMach { id: acpi_id(b"DA7219_ACPI_HID"), drv_name: b"rpl_da7219_def\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-rpl\0".as_ptr() as *const c_char, tplg_quirk_mask: 24, ..ZERO },
    SndSocAcpiMach { id: acpi_id(b"NAU8825_ACPI_HID"), drv_name: b"rpl_nau8825_def\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-rpl\0".as_ptr() as *const c_char, tplg_quirk_mask: 24, ..ZERO },
    SndSocAcpiMach { id: acpi_id(b"RT5650_ACPI_HID"), drv_name: b"rpl_rt5682_def\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-rpl\0".as_ptr() as *const c_char, tplg_quirk_mask: 24, ..ZERO },
    SndSocAcpiMach { comp_ids: &RPL_RT5682_HP_CODECS as *const SndSocAcpiCodecs as *const c_void, drv_name: b"rpl_rt5682_def\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-rpl\0".as_ptr() as *const c_char, tplg_quirk_mask: 24, ..ZERO },
    SndSocAcpiMach { id: acpi_id(b"INTC10B0"), drv_name: b"rpl_lt6911_hdmi_ssp\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-rpl-nocodec-hdmi-ssp02.tplg\0".as_ptr() as *const c_char, ..ZERO },
    ZERO,
];
#[no_mangle]
pub static mut snd_soc_acpi_intel_rpl_machines: [SndSocAcpiMach; 11] = SND_SOC_ACPI_INTEL_RPL_MACHINES_ENTRIES;
const SND_SOC_ACPI_INTEL_RPL_SDW_MACHINES_ENTRIES: [SndSocAcpiMach; 13] = [
    SndSocAcpiMach { link_mask: 1, links: RPL_CS42L43_L0_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-rpl-cs42l43-l0.tplg\0".as_ptr() as *const c_char, ..ZERO },
    SndSocAcpiMach { link_mask: 15, links: RPL_SDCA_3_IN_1_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-rpl-rt711-l0-rt1316-l13-rt714-l2.tplg\0".as_ptr() as *const c_char, ..ZERO },
    SndSocAcpiMach { link_mask: 15, links: RPL_SDW_RT711_LINK2_RT1316_LINK01_RT714_LINK3_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-rpl-rt711-l2-rt1316-l01-rt714-l3.tplg\0".as_ptr() as *const c_char, ..ZERO },
    SndSocAcpiMach { link_mask: 15, links: RPL_SDW_RT711_LINK0_RT1316_LINK12_RT714_LINK3_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-rpl-rt711-l0-rt1316-l12-rt714-l3.tplg\0".as_ptr() as *const c_char, ..ZERO },
    SndSocAcpiMach { link_mask: 15, links: RPL_SDW_RT711_LINK0_RT1318_LINK12_RT714_LINK3_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-rpl-rt711-l0-rt1318-l12-rt714-l3.tplg\0".as_ptr() as *const c_char, ..ZERO },
    SndSocAcpiMach { link_mask: 7, links: RPL_SDW_RT711_LINK0_RT1316_LINK12_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-rpl-rt711-l0-rt1316-l12.tplg\0".as_ptr() as *const c_char, ..ZERO },
    SndSocAcpiMach { link_mask: 7, links: RPL_SDW_RT711_LINK0_RT1318_LINK12_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-rpl-rt711-l0-rt1318-l12.tplg\0".as_ptr() as *const c_char, ..ZERO },
    SndSocAcpiMach { link_mask: 7, links: RPL_SDW_RT1316_LINK12_RT714_LINK0_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-rpl-rt1316-l12-rt714-l0.tplg\0".as_ptr() as *const c_char, ..ZERO },
    SndSocAcpiMach { link_mask: 7, links: RPL_SDW_RT711_LINK2_RT1316_LINK01_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-rpl-rt711-l2-rt1316-l01.tplg\0".as_ptr() as *const c_char, ..ZERO },
    SndSocAcpiMach { link_mask: 1, links: RPL_RVP_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-rpl-rt711-l0.tplg\0".as_ptr() as *const c_char, ..ZERO },
    SndSocAcpiMach { link_mask: 1, links: RPL_SDCA_RVP_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-rpl-rt711-l0.tplg\0".as_ptr() as *const c_char, ..ZERO },
    SndSocAcpiMach { link_mask: 4, links: RPLP_CRB_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-rpl-rt711-l2.tplg\0".as_ptr() as *const c_char, ..ZERO },
    ZERO,
];
#[no_mangle]
pub static mut snd_soc_acpi_intel_rpl_sdw_machines: [SndSocAcpiMach; 13] = SND_SOC_ACPI_INTEL_RPL_SDW_MACHINES_ENTRIES;

kernel::export_c_symbol_gpl!(snd_soc_acpi_intel_rpl_machines);
kernel::export_c_symbol_gpl!(snd_soc_acpi_intel_rpl_sdw_machines);

