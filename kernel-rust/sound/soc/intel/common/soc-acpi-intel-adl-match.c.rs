// SPDX-License-Identifier: GPL-2.0-only
//! Source-level Rust implementation of sound/soc/intel/common/soc-acpi-intel-adl-match.c.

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
const SPK_2_ENDPOINT_ENDPOINT: SndSocAcpiEndpoint = SndSocAcpiEndpoint { num: 0, aggregated: 1, group_position: 2, group_id: 1 };
const SPK_3_ENDPOINT_ENDPOINT: SndSocAcpiEndpoint = SndSocAcpiEndpoint { num: 0, aggregated: 1, group_position: 3, group_id: 1 };
static ESSX_83X6_CODECS: SndSocAcpiCodecs = SndSocAcpiCodecs { num_codecs: 3, codecs: [acpi_id(b"ESSX8316"), acpi_id(b"ESSX8326"), acpi_id(b"ESSX8336")] };
static ADL_MAX98357A_AMP_CODECS: SndSocAcpiCodecs = SndSocAcpiCodecs { num_codecs: 3, codecs: [acpi_id(b"MX98357A"), acpi_id(b""), acpi_id(b"")] };
static ADL_RT5682_RT5682S_HP_CODECS: SndSocAcpiCodecs = SndSocAcpiCodecs { num_codecs: 3, codecs: [acpi_id(b"10EC5682"), acpi_id(b"RTL5682"), acpi_id(b"")] };
static ADL_RT1019P_AMP_CODECS: SndSocAcpiCodecs = SndSocAcpiCodecs { num_codecs: 3, codecs: [acpi_id(b"RTL1019"), acpi_id(b""), acpi_id(b"")] };
static ADL_LT6911_HDMI_CODECS: SndSocAcpiCodecs = SndSocAcpiCodecs { num_codecs: 3, codecs: [acpi_id(b"INTC10B0"), acpi_id(b""), acpi_id(b"")] };
static CS35L56_2_R_ADR_ADR: [SndSocAcpiAdrDevice; 2] = [
    SndSocAcpiAdrDevice { adr: 617934027576833, num_endpoints: 1, endpoints: &SPK_R_ENDPOINT_ENDPOINT, name_prefix: b"AMP3\0".as_ptr() as *const c_char },
    SndSocAcpiAdrDevice { adr: 619033539204609, num_endpoints: 1, endpoints: &SPK_3_ENDPOINT_ENDPOINT, name_prefix: b"AMP4\0".as_ptr() as *const c_char },
];
static CS35L56_3_L_ADR_ADR: [SndSocAcpiAdrDevice; 2] = [
    SndSocAcpiAdrDevice { adr: 897209981031937, num_endpoints: 1, endpoints: &SPK_L_ENDPOINT_ENDPOINT, name_prefix: b"AMP1\0".as_ptr() as *const c_char },
    SndSocAcpiAdrDevice { adr: 898309492659713, num_endpoints: 1, endpoints: &SPK_2_ENDPOINT_ENDPOINT, name_prefix: b"AMP2\0".as_ptr() as *const c_char },
];
static CS42L43_0_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 52785051747073, num_endpoints: 4, endpoints: CS42L43_ENDPOINTS_ENDPOINTS.as_ptr(), name_prefix: b"cs42l43\0".as_ptr() as *const c_char },
];
static RT711_0_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 35194522767616, num_endpoints: 1, endpoints: &SINGLE_ENDPOINT_ENDPOINT, name_prefix: b"rt711\0".as_ptr() as *const c_char },
];
static RT1308_1_GROUP1_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 316669500262400, num_endpoints: 1, endpoints: &SPK_L_ENDPOINT_ENDPOINT, name_prefix: b"rt1308-1\0".as_ptr() as *const c_char },
];
static RT1308_2_GROUP1_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 598144476973056, num_endpoints: 1, endpoints: &SPK_R_ENDPOINT_ENDPOINT, name_prefix: b"rt1308-2\0".as_ptr() as *const c_char },
];
static RT715_3_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 879619452900608, num_endpoints: 1, endpoints: &SINGLE_ENDPOINT_ENDPOINT, name_prefix: b"rt715\0".as_ptr() as *const c_char },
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
    SndSocAcpiAdrDevice { adr: 53886221227521, num_endpoints: 1, endpoints: &SPK_L_ENDPOINT_ENDPOINT, name_prefix: b"rt1316-1\0".as_ptr() as *const c_char },
];
static RT1316_1_GROUP2_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 334261686310401, num_endpoints: 1, endpoints: &SPK_R_ENDPOINT_ENDPOINT, name_prefix: b"rt1316-2\0".as_ptr() as *const c_char },
];
static RT1316_2_GROUP2_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 617935686276609, num_endpoints: 1, endpoints: &SPK_R_ENDPOINT_ENDPOINT, name_prefix: b"rt1316-2\0".as_ptr() as *const c_char },
];
static RT1316_1_SINGLE_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 334261686310401, num_endpoints: 1, endpoints: &SINGLE_ENDPOINT_ENDPOINT, name_prefix: b"rt1316-1\0".as_ptr() as *const c_char },
];
static RT1316_2_SINGLE_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 615736663021057, num_endpoints: 1, endpoints: &SINGLE_ENDPOINT_ENDPOINT, name_prefix: b"rt1316-1\0".as_ptr() as *const c_char },
];
static RT1316_3_SINGLE_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 897211639731713, num_endpoints: 1, endpoints: &SINGLE_ENDPOINT_ENDPOINT, name_prefix: b"rt1316-1\0".as_ptr() as *const c_char },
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
static MX8373_2_ADR_ADR: [SndSocAcpiAdrDevice; 2] = [
    SndSocAcpiAdrDevice { adr: 601439831552768, num_endpoints: 1, endpoints: &SPK_L_ENDPOINT_ENDPOINT, name_prefix: b"Left\0".as_ptr() as *const c_char },
    SndSocAcpiAdrDevice { adr: 605837878063872, num_endpoints: 1, endpoints: &SPK_R_ENDPOINT_ENDPOINT, name_prefix: b"Right\0".as_ptr() as *const c_char },
];
static RT5682_0_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 36294039601664, num_endpoints: 1, endpoints: &SINGLE_ENDPOINT_ENDPOINT, name_prefix: b"rt5682\0".as_ptr() as *const c_char },
];
static ADL_DEFAULT_LINK: [SndSocAcpiLinkAdr; 4] = [
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: RT711_0_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 2, num_adr: 1, adr_d: RT1308_1_GROUP1_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 4, num_adr: 1, adr_d: RT1308_2_GROUP1_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 8, num_adr: 1, adr_d: RT715_3_ADR_ADR.as_ptr() },
];
static ADL_SDCA_DEFAULT_LINK: [SndSocAcpiLinkAdr; 4] = [
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: RT711_SDCA_0_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 2, num_adr: 1, adr_d: RT1316_1_GROUP1_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 4, num_adr: 1, adr_d: RT1316_2_GROUP1_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 8, num_adr: 1, adr_d: RT714_3_ADR_ADR.as_ptr() },
];
static ADL_SDCA_3_IN_1_LINK: [SndSocAcpiLinkAdr; 4] = [
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: RT711_SDCA_0_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 2, num_adr: 1, adr_d: RT1316_1_GROUP1_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 4, num_adr: 1, adr_d: RT714_2_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 8, num_adr: 1, adr_d: RT1316_3_GROUP1_ADR_ADR.as_ptr() },
];
static ADL_SDW_RT711_LINK2_RT1316_LINK01_RT714_LINK3_LINK: [SndSocAcpiLinkAdr; 4] = [
    SndSocAcpiLinkAdr { mask: 4, num_adr: 1, adr_d: RT711_SDCA_2_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: RT1316_0_GROUP2_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 2, num_adr: 1, adr_d: RT1316_1_GROUP2_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 8, num_adr: 1, adr_d: RT714_3_ADR_ADR.as_ptr() },
];
static ADL_SDW_RT711_LINK2_RT1316_LINK01_LINK: [SndSocAcpiLinkAdr; 3] = [
    SndSocAcpiLinkAdr { mask: 4, num_adr: 1, adr_d: RT711_SDCA_2_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: RT1316_0_GROUP2_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 2, num_adr: 1, adr_d: RT1316_1_GROUP2_ADR_ADR.as_ptr() },
];
static ADL_SDW_RT1316_LINK12_RT714_LINK0_LINK: [SndSocAcpiLinkAdr; 3] = [
    SndSocAcpiLinkAdr { mask: 2, num_adr: 1, adr_d: RT1316_1_GROUP1_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 4, num_adr: 1, adr_d: RT1316_2_GROUP1_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: RT714_0_ADR_ADR.as_ptr() },
];
static ADL_SDW_RT1316_LINK1_RT714_LINK0_LINK: [SndSocAcpiLinkAdr; 2] = [
    SndSocAcpiLinkAdr { mask: 2, num_adr: 1, adr_d: RT1316_1_SINGLE_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: RT714_0_ADR_ADR.as_ptr() },
];
static ADL_SDW_RT1316_LINK2_RT714_LINK3_LINK: [SndSocAcpiLinkAdr; 2] = [
    SndSocAcpiLinkAdr { mask: 4, num_adr: 1, adr_d: RT1316_2_SINGLE_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 8, num_adr: 1, adr_d: RT714_3_ADR_ADR.as_ptr() },
];
static ADL_SDW_RT1316_LINK2_RT714_LINK0_LINK: [SndSocAcpiLinkAdr; 2] = [
    SndSocAcpiLinkAdr { mask: 4, num_adr: 1, adr_d: RT1316_2_SINGLE_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: RT714_0_ADR_ADR.as_ptr() },
];
static ADL_SDW_RT711_LINK0_RT1316_LINK3_LINK: [SndSocAcpiLinkAdr; 2] = [
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: RT711_SDCA_0_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 8, num_adr: 1, adr_d: RT1316_3_SINGLE_ADR_ADR.as_ptr() },
];
static ADL_SDW_RT711_LINK0_RT1316_LINK2_LINK: [SndSocAcpiLinkAdr; 2] = [
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: RT711_SDCA_0_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 4, num_adr: 1, adr_d: RT1316_2_SINGLE_ADR_ADR.as_ptr() },
];
static ADL_CS42L43_L0_CS35L56_L23_LINK: [SndSocAcpiLinkAdr; 3] = [
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: CS42L43_0_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 4, num_adr: 2, adr_d: CS35L56_2_R_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 8, num_adr: 2, adr_d: CS35L56_3_L_ADR_ADR.as_ptr() },
];
static ADL_RVP_LINK: [SndSocAcpiLinkAdr; 1] = [
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: RT711_0_ADR_ADR.as_ptr() },
];
static ADLPS_RVP_LINK: [SndSocAcpiLinkAdr; 1] = [
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: RT711_SDCA_0_ADR_ADR.as_ptr() },
];
static ADL_CHROMEBOOK_BASE_LINK: [SndSocAcpiLinkAdr; 2] = [
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: RT5682_0_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 4, num_adr: 2, adr_d: MX8373_2_ADR_ADR.as_ptr() },
];
static ADL_SDW_RT1316_LINK02_LINK: [SndSocAcpiLinkAdr; 2] = [
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: RT1316_0_GROUP2_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 4, num_adr: 1, adr_d: RT1316_2_GROUP2_ADR_ADR.as_ptr() },
];
const SND_SOC_ACPI_INTEL_ADL_MACHINES_ENTRIES: [SndSocAcpiMach; 13] = [
    SndSocAcpiMach { comp_ids: &ADL_RT5682_RT5682S_HP_CODECS as *const SndSocAcpiCodecs as *const c_void, drv_name: b"adl_mx98357_rt5682\0".as_ptr() as *const c_char, machine_quirk: CODEC_LIST, quirk_data: &ADL_MAX98357A_AMP_CODECS as *const SndSocAcpiCodecs as *const c_void, sof_tplg_filename: b"sof-adl-max98357a-rt5682.tplg\0".as_ptr() as *const c_char, ..ZERO },
    SndSocAcpiMach { id: acpi_id(b"10508825"), drv_name: b"adl_rt1019p_8825\0".as_ptr() as *const c_char, machine_quirk: CODEC_LIST, quirk_data: &ADL_RT1019P_AMP_CODECS as *const SndSocAcpiCodecs as *const c_void, sof_tplg_filename: b"sof-adl-rt1019-nau8825.tplg\0".as_ptr() as *const c_char, ..ZERO },
    SndSocAcpiMach { comp_ids: &ADL_RT5682_RT5682S_HP_CODECS as *const SndSocAcpiCodecs as *const c_void, drv_name: b"adl_rt5682_c1_h02\0".as_ptr() as *const c_char, machine_quirk: CODEC_LIST, quirk_data: &ADL_LT6911_HDMI_CODECS as *const SndSocAcpiCodecs as *const c_void, sof_tplg_filename: b"sof-adl-rt5682-ssp1-hdmi-ssp02.tplg\0".as_ptr() as *const c_char, ..ZERO },
    SndSocAcpiMach { comp_ids: &ESSX_83X6_CODECS as *const SndSocAcpiCodecs as *const c_void, drv_name: b"adl_es83x6_c1_h02\0".as_ptr() as *const c_char, machine_quirk: CODEC_LIST, quirk_data: &ADL_LT6911_HDMI_CODECS as *const SndSocAcpiCodecs as *const c_void, sof_tplg_filename: b"sof-adl-es83x6-ssp1-hdmi-ssp02.tplg\0".as_ptr() as *const c_char, ..ZERO },
    SndSocAcpiMach { comp_ids: &ESSX_83X6_CODECS as *const SndSocAcpiCodecs as *const c_void, drv_name: b"sof-essx8336\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-adl-es8336\0".as_ptr() as *const c_char, tplg_quirk_mask: 7, ..ZERO },
    SndSocAcpiMach { id: acpi_id(b"CS42L42_ACPI_HID"), drv_name: b"adl_cs42l42_def\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-adl\0".as_ptr() as *const c_char, tplg_quirk_mask: 24, ..ZERO },
    SndSocAcpiMach { id: acpi_id(b"DA7219_ACPI_HID"), drv_name: b"adl_da7219_def\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-adl\0".as_ptr() as *const c_char, tplg_quirk_mask: 24, ..ZERO },
    SndSocAcpiMach { id: acpi_id(b"NAU8825_ACPI_HID"), drv_name: b"adl_nau8825_def\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-adl\0".as_ptr() as *const c_char, tplg_quirk_mask: 24, ..ZERO },
    SndSocAcpiMach { id: acpi_id(b"RT5650_ACPI_HID"), drv_name: b"adl_rt5682_def\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-adl\0".as_ptr() as *const c_char, tplg_quirk_mask: 24, ..ZERO },
    SndSocAcpiMach { comp_ids: &ADL_RT5682_RT5682S_HP_CODECS as *const SndSocAcpiCodecs as *const c_void, drv_name: b"adl_rt5682_def\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-adl\0".as_ptr() as *const c_char, tplg_quirk_mask: 24, ..ZERO },
    SndSocAcpiMach { id: acpi_id(b"CSC3541"), drv_name: b"adl_cs35l41\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-adl-cs35l41.tplg\0".as_ptr() as *const c_char, ..ZERO },
    SndSocAcpiMach { id: acpi_id(b"INTC10B0"), drv_name: b"adl_lt6911_hdmi_ssp\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-adl-nocodec-hdmi-ssp02.tplg\0".as_ptr() as *const c_char, ..ZERO },
    ZERO,
];
#[no_mangle]
pub static mut snd_soc_acpi_intel_adl_machines: [SndSocAcpiMach; 13] = SND_SOC_ACPI_INTEL_ADL_MACHINES_ENTRIES;
const SND_SOC_ACPI_INTEL_ADL_SDW_MACHINES_ENTRIES: [SndSocAcpiMach; 17] = [
    SndSocAcpiMach { link_mask: 13, links: ADL_CS42L43_L0_CS35L56_L23_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-adl-cs42l43-l0-cs35l56-l23.tplg\0".as_ptr() as *const c_char, ..ZERO },
    SndSocAcpiMach { link_mask: 15, links: ADL_DEFAULT_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-adl-rt711-l0-rt1308-l12-rt715-l3.tplg\0".as_ptr() as *const c_char, ..ZERO },
    SndSocAcpiMach { link_mask: 15, links: ADL_SDCA_DEFAULT_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-adl-rt711-l0-rt1316-l12-rt714-l3.tplg\0".as_ptr() as *const c_char, ..ZERO },
    SndSocAcpiMach { link_mask: 15, links: ADL_SDCA_3_IN_1_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-adl-rt711-l0-rt1316-l13-rt714-l2.tplg\0".as_ptr() as *const c_char, ..ZERO },
    SndSocAcpiMach { link_mask: 15, links: ADL_SDW_RT711_LINK2_RT1316_LINK01_RT714_LINK3_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-adl-rt711-l2-rt1316-l01-rt714-l3.tplg\0".as_ptr() as *const c_char, ..ZERO },
    SndSocAcpiMach { link_mask: 7, links: ADL_SDW_RT711_LINK2_RT1316_LINK01_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-adl-rt711-l2-rt1316-l01.tplg\0".as_ptr() as *const c_char, ..ZERO },
    SndSocAcpiMach { link_mask: 12, links: ADL_SDW_RT1316_LINK2_RT714_LINK3_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-adl-rt1316-l2-mono-rt714-l3.tplg\0".as_ptr() as *const c_char, ..ZERO },
    SndSocAcpiMach { link_mask: 7, links: ADL_SDW_RT1316_LINK12_RT714_LINK0_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-adl-rt1316-l12-rt714-l0.tplg\0".as_ptr() as *const c_char, ..ZERO },
    SndSocAcpiMach { link_mask: 3, links: ADL_SDW_RT1316_LINK1_RT714_LINK0_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-adl-rt1316-l1-mono-rt714-l0.tplg\0".as_ptr() as *const c_char, ..ZERO },
    SndSocAcpiMach { link_mask: 5, links: ADL_SDW_RT1316_LINK2_RT714_LINK0_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-adl-rt1316-l2-mono-rt714-l0.tplg\0".as_ptr() as *const c_char, ..ZERO },
    SndSocAcpiMach { link_mask: 9, links: ADL_SDW_RT711_LINK0_RT1316_LINK3_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-adl-rt711-l0-rt1316-l3.tplg\0".as_ptr() as *const c_char, ..ZERO },
    SndSocAcpiMach { link_mask: 5, links: ADL_SDW_RT711_LINK0_RT1316_LINK2_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-adl-rt711-l0-rt1316-l2.tplg\0".as_ptr() as *const c_char, ..ZERO },
    SndSocAcpiMach { link_mask: 1, links: ADL_RVP_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-adl-rt711.tplg\0".as_ptr() as *const c_char, ..ZERO },
    SndSocAcpiMach { link_mask: 1, links: ADLPS_RVP_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-adl-rt711.tplg\0".as_ptr() as *const c_char, ..ZERO },
    SndSocAcpiMach { link_mask: 5, links: ADL_CHROMEBOOK_BASE_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-adl-sdw-max98373-rt5682.tplg\0".as_ptr() as *const c_char, ..ZERO },
    SndSocAcpiMach { link_mask: 5, links: ADL_SDW_RT1316_LINK02_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-adl-rt1316-l02.tplg\0".as_ptr() as *const c_char, ..ZERO },
    ZERO,
];
#[no_mangle]
pub static mut snd_soc_acpi_intel_adl_sdw_machines: [SndSocAcpiMach; 17] = SND_SOC_ACPI_INTEL_ADL_SDW_MACHINES_ENTRIES;

kernel::export_c_symbol_gpl!(snd_soc_acpi_intel_adl_machines);
kernel::export_c_symbol_gpl!(snd_soc_acpi_intel_adl_sdw_machines);

