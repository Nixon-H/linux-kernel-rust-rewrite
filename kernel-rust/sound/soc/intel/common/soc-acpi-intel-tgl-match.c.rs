// SPDX-License-Identifier: GPL-2.0-only
//! Source-level Rust implementation of sound/soc/intel/common/soc-acpi-intel-tgl-match.c.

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

static RT712_ENDPOINTS_ENDPOINTS: [SndSocAcpiEndpoint; 2] = [
    SndSocAcpiEndpoint { num: 0, aggregated: 0, group_position: 0, group_id: 0 },
    SndSocAcpiEndpoint { num: 1, aggregated: 0, group_position: 0, group_id: 0 },
];
static CS42L43_ENDPOINTS_ENDPOINTS: [SndSocAcpiEndpoint; 4] = [
    SndSocAcpiEndpoint { num: 0, aggregated: 0, group_position: 0, group_id: 0 },
    SndSocAcpiEndpoint { num: 1, aggregated: 0, group_position: 0, group_id: 0 },
    SndSocAcpiEndpoint { num: 2, aggregated: 0, group_position: 0, group_id: 0 },
    SndSocAcpiEndpoint { num: 3, aggregated: 0, group_position: 0, group_id: 0 },
];
static CS35L56_L_FB_ENDPOINTS_ENDPOINTS: [SndSocAcpiEndpoint; 2] = [
    SndSocAcpiEndpoint { num: 0, aggregated: 1, group_position: 0, group_id: 1 },
    SndSocAcpiEndpoint { num: 1, aggregated: 1, group_position: 0, group_id: 2 },
];
static CS35L56_R_FB_ENDPOINTS_ENDPOINTS: [SndSocAcpiEndpoint; 2] = [
    SndSocAcpiEndpoint { num: 0, aggregated: 1, group_position: 1, group_id: 1 },
    SndSocAcpiEndpoint { num: 1, aggregated: 1, group_position: 1, group_id: 2 },
];
static CS35L56_2_FB_ENDPOINTS_ENDPOINTS: [SndSocAcpiEndpoint; 2] = [
    SndSocAcpiEndpoint { num: 0, aggregated: 1, group_position: 2, group_id: 1 },
    SndSocAcpiEndpoint { num: 1, aggregated: 1, group_position: 2, group_id: 2 },
];
static CS35L56_3_FB_ENDPOINTS_ENDPOINTS: [SndSocAcpiEndpoint; 2] = [
    SndSocAcpiEndpoint { num: 0, aggregated: 1, group_position: 3, group_id: 1 },
    SndSocAcpiEndpoint { num: 1, aggregated: 1, group_position: 3, group_id: 2 },
];
static CS35L56_4_FB_ENDPOINTS_ENDPOINTS: [SndSocAcpiEndpoint; 2] = [
    SndSocAcpiEndpoint { num: 0, aggregated: 1, group_position: 4, group_id: 1 },
    SndSocAcpiEndpoint { num: 1, aggregated: 1, group_position: 4, group_id: 2 },
];
static CS35L56_5_FB_ENDPOINTS_ENDPOINTS: [SndSocAcpiEndpoint; 2] = [
    SndSocAcpiEndpoint { num: 0, aggregated: 1, group_position: 5, group_id: 1 },
    SndSocAcpiEndpoint { num: 1, aggregated: 1, group_position: 5, group_id: 2 },
];
static CS35L56_6_FB_ENDPOINTS_ENDPOINTS: [SndSocAcpiEndpoint; 2] = [
    SndSocAcpiEndpoint { num: 0, aggregated: 1, group_position: 6, group_id: 1 },
    SndSocAcpiEndpoint { num: 1, aggregated: 1, group_position: 6, group_id: 2 },
];
static CS35L56_7_FB_ENDPOINTS_ENDPOINTS: [SndSocAcpiEndpoint; 2] = [
    SndSocAcpiEndpoint { num: 0, aggregated: 1, group_position: 7, group_id: 1 },
    SndSocAcpiEndpoint { num: 1, aggregated: 1, group_position: 7, group_id: 2 },
];
const SINGLE_ENDPOINT_ENDPOINT: SndSocAcpiEndpoint = SndSocAcpiEndpoint { num: 0, aggregated: 0, group_position: 0, group_id: 0 };
const SPK_L_ENDPOINT_ENDPOINT: SndSocAcpiEndpoint = SndSocAcpiEndpoint { num: 0, aggregated: 1, group_position: 0, group_id: 1 };
const SPK_R_ENDPOINT_ENDPOINT: SndSocAcpiEndpoint = SndSocAcpiEndpoint { num: 0, aggregated: 1, group_position: 1, group_id: 1 };
const SPK_2_ENDPOINT_ENDPOINT: SndSocAcpiEndpoint = SndSocAcpiEndpoint { num: 0, aggregated: 1, group_position: 2, group_id: 1 };
const SPK_3_ENDPOINT_ENDPOINT: SndSocAcpiEndpoint = SndSocAcpiEndpoint { num: 0, aggregated: 1, group_position: 3, group_id: 1 };
static ESSX_83X6_CODECS: SndSocAcpiCodecs = SndSocAcpiCodecs { num_codecs: 3, codecs: [acpi_id(b"ESSX8316"), acpi_id(b"ESSX8326"), acpi_id(b"ESSX8336")] };
static TGL_RT5682_RT5682S_HP_CODECS: SndSocAcpiCodecs = SndSocAcpiCodecs { num_codecs: 3, codecs: [acpi_id(b"10EC5682"), acpi_id(b"RTL5682"), acpi_id(b"")] };
static TGL_LT6911_HDMI_CODECS: SndSocAcpiCodecs = SndSocAcpiCodecs { num_codecs: 3, codecs: [acpi_id(b"INTC10B0"), acpi_id(b""), acpi_id(b"")] };
static RT711_0_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 35194522767616, num_endpoints: 1, endpoints: &SINGLE_ENDPOINT_ENDPOINT, name_prefix: b"rt711\0".as_ptr() as *const c_char },
];
static RT711_1_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 316669499478272, num_endpoints: 1, endpoints: &SINGLE_ENDPOINT_ENDPOINT, name_prefix: b"rt711\0".as_ptr() as *const c_char },
];
static RT1308_1_DUAL_ADR_ADR: [SndSocAcpiAdrDevice; 2] = [
    SndSocAcpiAdrDevice { adr: 316669500262400, num_endpoints: 1, endpoints: &SPK_L_ENDPOINT_ENDPOINT, name_prefix: b"rt1308-1\0".as_ptr() as *const c_char },
    SndSocAcpiAdrDevice { adr: 318868523517952, num_endpoints: 1, endpoints: &SPK_R_ENDPOINT_ENDPOINT, name_prefix: b"rt1308-2\0".as_ptr() as *const c_char },
];
static RT1308_1_SINGLE_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 316669500262400, num_endpoints: 1, endpoints: &SINGLE_ENDPOINT_ENDPOINT, name_prefix: b"rt1308-1\0".as_ptr() as *const c_char },
];
static RT1308_2_SINGLE_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 598144476973056, num_endpoints: 1, endpoints: &SINGLE_ENDPOINT_ENDPOINT, name_prefix: b"rt1308-1\0".as_ptr() as *const c_char },
];
static RT1308_1_GROUP1_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 316669500262400, num_endpoints: 1, endpoints: &SPK_L_ENDPOINT_ENDPOINT, name_prefix: b"rt1308-1\0".as_ptr() as *const c_char },
];
static RT1308_2_GROUP1_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 598144476973056, num_endpoints: 1, endpoints: &SPK_R_ENDPOINT_ENDPOINT, name_prefix: b"rt1308-2\0".as_ptr() as *const c_char },
];
static RT715_0_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 36294034396416, num_endpoints: 1, endpoints: &SINGLE_ENDPOINT_ENDPOINT, name_prefix: b"rt715\0".as_ptr() as *const c_char },
];
static RT715_3_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 879619452900608, num_endpoints: 1, endpoints: &SINGLE_ENDPOINT_ENDPOINT, name_prefix: b"rt715\0".as_ptr() as *const c_char },
];
static MX8373_1_ADR_ADR: [SndSocAcpiAdrDevice; 2] = [
    SndSocAcpiAdrDevice { adr: 319964854842112, num_endpoints: 1, endpoints: &SPK_R_ENDPOINT_ENDPOINT, name_prefix: b"Right\0".as_ptr() as *const c_char },
    SndSocAcpiAdrDevice { adr: 324362901353216, num_endpoints: 1, endpoints: &SPK_L_ENDPOINT_ENDPOINT, name_prefix: b"Left\0".as_ptr() as *const c_char },
];
static RT5682_0_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 36294039601664, num_endpoints: 1, endpoints: &SINGLE_ENDPOINT_ENDPOINT, name_prefix: b"rt5682\0".as_ptr() as *const c_char },
];
static RT711_SDCA_0_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 52786708812033, num_endpoints: 1, endpoints: &SINGLE_ENDPOINT_ENDPOINT, name_prefix: b"rt711\0".as_ptr() as *const c_char },
];
static RT1316_1_SINGLE_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 335361197938177, num_endpoints: 1, endpoints: &SINGLE_ENDPOINT_ENDPOINT, name_prefix: b"rt1316-1\0".as_ptr() as *const c_char },
];
static RT712_0_SINGLE_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 52786708812289, num_endpoints: 2, endpoints: RT712_ENDPOINTS_ENDPOINTS.as_ptr(), name_prefix: b"rt712\0".as_ptr() as *const c_char },
];
static RT1712_1_SINGLE_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 334261686571521, num_endpoints: 1, endpoints: &SINGLE_ENDPOINT_ENDPOINT, name_prefix: b"rt712-dmic\0".as_ptr() as *const c_char },
];
static RT1316_1_GROUP1_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 335361197938177, num_endpoints: 1, endpoints: &SPK_L_ENDPOINT_ENDPOINT, name_prefix: b"rt1316-1\0".as_ptr() as *const c_char },
];
static RT1316_2_GROUP1_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 615736663021057, num_endpoints: 1, endpoints: &SPK_R_ENDPOINT_ENDPOINT, name_prefix: b"rt1316-2\0".as_ptr() as *const c_char },
];
static RT714_3_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 897211638944769, num_endpoints: 1, endpoints: &SINGLE_ENDPOINT_ENDPOINT, name_prefix: b"rt714\0".as_ptr() as *const c_char },
];
static CS42L43_3_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 897209981879041, num_endpoints: 4, endpoints: CS42L43_ENDPOINTS_ENDPOINTS.as_ptr(), name_prefix: b"cs42l43\0".as_ptr() as *const c_char },
];
static CS35L56_0_ADR_ADR: [SndSocAcpiAdrDevice; 2] = [
    SndSocAcpiAdrDevice { adr: 56083585783297, num_endpoints: 1, endpoints: &SPK_R_ENDPOINT_ENDPOINT, name_prefix: b"AMP1\0".as_ptr() as *const c_char },
    SndSocAcpiAdrDevice { adr: 54984074155521, num_endpoints: 1, endpoints: &SPK_3_ENDPOINT_ENDPOINT, name_prefix: b"AMP2\0".as_ptr() as *const c_char },
];
static CS35L56_1_ADR_ADR: [SndSocAcpiAdrDevice; 2] = [
    SndSocAcpiAdrDevice { adr: 341956609005057, num_endpoints: 1, endpoints: &SPK_L_ENDPOINT_ENDPOINT, name_prefix: b"AMP3\0".as_ptr() as *const c_char },
    SndSocAcpiAdrDevice { adr: 340857097377281, num_endpoints: 1, endpoints: &SPK_2_ENDPOINT_ENDPOINT, name_prefix: b"AMP4\0".as_ptr() as *const c_char },
];
static CS35L56_SDW_EIGHT_1_4_FB_ADR_ADR: [SndSocAcpiAdrDevice; 4] = [
    SndSocAcpiAdrDevice { adr: 56083585783297, num_endpoints: 2, endpoints: CS35L56_L_FB_ENDPOINTS_ENDPOINTS.as_ptr(), name_prefix: b"AMP1\0".as_ptr() as *const c_char },
    SndSocAcpiAdrDevice { adr: 54984074155521, num_endpoints: 2, endpoints: CS35L56_2_FB_ENDPOINTS_ENDPOINTS.as_ptr(), name_prefix: b"AMP2\0".as_ptr() as *const c_char },
    SndSocAcpiAdrDevice { adr: 53884562527745, num_endpoints: 2, endpoints: CS35L56_4_FB_ENDPOINTS_ENDPOINTS.as_ptr(), name_prefix: b"AMP3\0".as_ptr() as *const c_char },
    SndSocAcpiAdrDevice { adr: 52785050899969, num_endpoints: 2, endpoints: CS35L56_6_FB_ENDPOINTS_ENDPOINTS.as_ptr(), name_prefix: b"AMP4\0".as_ptr() as *const c_char },
];
static CS35L56_SDW_EIGHT_5_8_FB_ADR_ADR: [SndSocAcpiAdrDevice; 4] = [
    SndSocAcpiAdrDevice { adr: 341956609005057, num_endpoints: 2, endpoints: CS35L56_R_FB_ENDPOINTS_ENDPOINTS.as_ptr(), name_prefix: b"AMP8\0".as_ptr() as *const c_char },
    SndSocAcpiAdrDevice { adr: 340857097377281, num_endpoints: 2, endpoints: CS35L56_3_FB_ENDPOINTS_ENDPOINTS.as_ptr(), name_prefix: b"AMP7\0".as_ptr() as *const c_char },
    SndSocAcpiAdrDevice { adr: 339757585749505, num_endpoints: 2, endpoints: CS35L56_5_FB_ENDPOINTS_ENDPOINTS.as_ptr(), name_prefix: b"AMP6\0".as_ptr() as *const c_char },
    SndSocAcpiAdrDevice { adr: 338658074121729, num_endpoints: 2, endpoints: CS35L56_7_FB_ENDPOINTS_ENDPOINTS.as_ptr(), name_prefix: b"AMP5\0".as_ptr() as *const c_char },
];
static TGL_RVP_LINK: [SndSocAcpiLinkAdr; 2] = [
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: RT711_0_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 2, num_adr: 2, adr_d: RT1308_1_DUAL_ADR_ADR.as_ptr() },
];
static TGL_RVP_HEADSET_ONLY_LINK: [SndSocAcpiLinkAdr; 1] = [
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: RT711_0_ADR_ADR.as_ptr() },
];
static TGL_HP_LINK: [SndSocAcpiLinkAdr; 2] = [
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: RT711_0_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 2, num_adr: 1, adr_d: RT1308_1_SINGLE_ADR_ADR.as_ptr() },
];
static TGL_CHROMEBOOK_BASE_LINK: [SndSocAcpiLinkAdr; 2] = [
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: RT5682_0_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 2, num_adr: 2, adr_d: MX8373_1_ADR_ADR.as_ptr() },
];
static TGL_3_IN_1_DEFAULT_LINK: [SndSocAcpiLinkAdr; 4] = [
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: RT711_0_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 2, num_adr: 1, adr_d: RT1308_1_GROUP1_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 4, num_adr: 1, adr_d: RT1308_2_GROUP1_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 8, num_adr: 1, adr_d: RT715_3_ADR_ADR.as_ptr() },
];
static TGL_3_IN_1_MONO_AMP_LINK: [SndSocAcpiLinkAdr; 3] = [
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: RT711_0_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 2, num_adr: 1, adr_d: RT1308_1_SINGLE_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 8, num_adr: 1, adr_d: RT715_3_ADR_ADR.as_ptr() },
];
static TGL_SDW_RT711_LINK1_RT1308_LINK2_RT715_LINK0_LINK: [SndSocAcpiLinkAdr; 3] = [
    SndSocAcpiLinkAdr { mask: 2, num_adr: 1, adr_d: RT711_1_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 4, num_adr: 1, adr_d: RT1308_2_SINGLE_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: RT715_0_ADR_ADR.as_ptr() },
];
static TGL_3_IN_1_SDCA_LINK: [SndSocAcpiLinkAdr; 4] = [
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: RT711_SDCA_0_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 2, num_adr: 1, adr_d: RT1316_1_GROUP1_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 4, num_adr: 1, adr_d: RT1316_2_GROUP1_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 8, num_adr: 1, adr_d: RT714_3_ADR_ADR.as_ptr() },
];
static TGL_3_IN_1_SDCA_MONO_LINK: [SndSocAcpiLinkAdr; 3] = [
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: RT711_SDCA_0_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 2, num_adr: 1, adr_d: RT1316_1_SINGLE_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 8, num_adr: 1, adr_d: RT714_3_ADR_ADR.as_ptr() },
];
static TGL_712_ONLY_LINK: [SndSocAcpiLinkAdr; 2] = [
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: RT712_0_SINGLE_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 2, num_adr: 1, adr_d: RT1712_1_SINGLE_ADR_ADR.as_ptr() },
];
static TGL_CS42L43_CS35L56_LINK: [SndSocAcpiLinkAdr; 3] = [
    SndSocAcpiLinkAdr { mask: 8, num_adr: 1, adr_d: CS42L43_3_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 1, num_adr: 2, adr_d: CS35L56_0_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 2, num_adr: 2, adr_d: CS35L56_1_ADR_ADR.as_ptr() },
];
static UP_EXTREME_CS35L56_SDW_EIGHT_LINK: [SndSocAcpiLinkAdr; 2] = [
    SndSocAcpiLinkAdr { mask: 2, num_adr: 4, adr_d: CS35L56_SDW_EIGHT_5_8_FB_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 1, num_adr: 4, adr_d: CS35L56_SDW_EIGHT_1_4_FB_ADR_ADR.as_ptr() },
];
extern "C" { static sdw_mockup_headset_1amp_mic: [SndSocAcpiLinkAdr; 0]; }
extern "C" { static sdw_mockup_headset_2amps_mic: [SndSocAcpiLinkAdr; 0]; }
extern "C" { static sdw_mockup_mic_headset_1amp: [SndSocAcpiLinkAdr; 0]; }
const SND_SOC_ACPI_INTEL_TGL_MACHINES_ENTRIES: [SndSocAcpiMach; 4] = [
    SndSocAcpiMach { comp_ids: &ESSX_83X6_CODECS as *const SndSocAcpiCodecs as *const c_void, drv_name: b"sof-essx8336\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-tgl-es8336\0".as_ptr() as *const c_char, tplg_quirk_mask: 7, ..ZERO },
    SndSocAcpiMach { comp_ids: &TGL_RT5682_RT5682S_HP_CODECS as *const SndSocAcpiCodecs as *const c_void, drv_name: b"tgl_rt5682_def\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-tgl\0".as_ptr() as *const c_char, tplg_quirk_mask: 24, ..ZERO },
    SndSocAcpiMach { id: acpi_id(b"10EC1308"), drv_name: b"tgl_rt1308_hdmi_ssp\0".as_ptr() as *const c_char, machine_quirk: CODEC_LIST, quirk_data: &TGL_LT6911_HDMI_CODECS as *const SndSocAcpiCodecs as *const c_void, sof_tplg_filename: b"sof-tgl-rt1308-ssp2-hdmi-ssp15.tplg\0".as_ptr() as *const c_char, ..ZERO },
    ZERO,
];
#[no_mangle]
pub static mut snd_soc_acpi_intel_tgl_machines: [SndSocAcpiMach; 4] = SND_SOC_ACPI_INTEL_TGL_MACHINES_ENTRIES;
const SND_SOC_ACPI_INTEL_TGL_SDW_MACHINES_ENTRIES: [SndSocAcpiMach; 16] = [
    SndSocAcpiMach { link_mask: 15, links: unsafe { sdw_mockup_headset_2amps_mic.as_ptr() } as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-tgl-rt711-rt1308-rt715.tplg\0".as_ptr() as *const c_char, ..ZERO },
    SndSocAcpiMach { link_mask: 11, links: unsafe { sdw_mockup_headset_1amp_mic.as_ptr() } as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-tgl-rt711-rt1308-mono-rt715.tplg\0".as_ptr() as *const c_char, ..ZERO },
    SndSocAcpiMach { link_mask: 7, links: unsafe { sdw_mockup_mic_headset_1amp.as_ptr() } as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-tgl-rt715-rt711-rt1308-mono.tplg\0".as_ptr() as *const c_char, ..ZERO },
    SndSocAcpiMach { link_mask: 15, links: TGL_712_ONLY_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-tgl-rt712.tplg\0".as_ptr() as *const c_char, ..ZERO },
    SndSocAcpiMach { link_mask: 7, links: TGL_SDW_RT711_LINK1_RT1308_LINK2_RT715_LINK0_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-tgl-rt715-rt711-rt1308-mono.tplg\0".as_ptr() as *const c_char, ..ZERO },
    SndSocAcpiMach { link_mask: 11, links: TGL_CS42L43_CS35L56_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-tgl-cs42l43-l3-cs35l56-l01.tplg\0".as_ptr() as *const c_char, ..ZERO },
    SndSocAcpiMach { link_mask: 15, links: TGL_3_IN_1_DEFAULT_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-tgl-rt711-rt1308-rt715.tplg\0".as_ptr() as *const c_char, ..ZERO },
    SndSocAcpiMach { link_mask: 15, links: TGL_3_IN_1_MONO_AMP_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-tgl-rt711-rt1308-mono-rt715.tplg\0".as_ptr() as *const c_char, ..ZERO },
    SndSocAcpiMach { link_mask: 15, links: TGL_3_IN_1_SDCA_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-tgl-rt711-rt1316-rt714.tplg\0".as_ptr() as *const c_char, ..ZERO },
    SndSocAcpiMach { link_mask: 15, links: TGL_3_IN_1_SDCA_MONO_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-tgl-rt711-l0-rt1316-l1-mono-rt714-l3.tplg\0".as_ptr() as *const c_char, ..ZERO },
    SndSocAcpiMach { link_mask: 3, links: TGL_HP_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-tgl-rt711-rt1308.tplg\0".as_ptr() as *const c_char, ..ZERO },
    SndSocAcpiMach { link_mask: 3, links: TGL_RVP_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-tgl-rt711-rt1308.tplg\0".as_ptr() as *const c_char, ..ZERO },
    SndSocAcpiMach { link_mask: 3, links: TGL_CHROMEBOOK_BASE_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-tgl-sdw-max98373-rt5682.tplg\0".as_ptr() as *const c_char, ..ZERO },
    SndSocAcpiMach { link_mask: 1, links: TGL_RVP_HEADSET_ONLY_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-tgl-rt711.tplg\0".as_ptr() as *const c_char, ..ZERO },
    SndSocAcpiMach { link_mask: 3, links: UP_EXTREME_CS35L56_SDW_EIGHT_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-tgl-cs35l56-l01-fb8.tplg\0".as_ptr() as *const c_char, ..ZERO },
    ZERO,
];
#[no_mangle]
pub static mut snd_soc_acpi_intel_tgl_sdw_machines: [SndSocAcpiMach; 16] = SND_SOC_ACPI_INTEL_TGL_SDW_MACHINES_ENTRIES;

kernel::export_c_symbol_gpl!(snd_soc_acpi_intel_tgl_machines);
kernel::export_c_symbol_gpl!(snd_soc_acpi_intel_tgl_sdw_machines);

