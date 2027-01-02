// SPDX-License-Identifier: GPL-2.0-only
//! Source-level Rust implementation of sound/soc/intel/common/soc-acpi-intel-mtl-match.c.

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

static TAC5XX2_ENDPOINTS_ENDPOINTS: [SndSocAcpiEndpoint; 3] = [
    SndSocAcpiEndpoint { num: 0, aggregated: 0, group_position: 0, group_id: 0 },
    SndSocAcpiEndpoint { num: 1, aggregated: 0, group_position: 0, group_id: 0 },
    SndSocAcpiEndpoint { num: 2, aggregated: 0, group_position: 0, group_id: 0 },
];
static TAS2883_ENDPOINTS_ENDPOINTS: [SndSocAcpiEndpoint; 2] = [
    SndSocAcpiEndpoint { num: 0, aggregated: 0, group_position: 0, group_id: 0 },
    SndSocAcpiEndpoint { num: 1, aggregated: 0, group_position: 0, group_id: 0 },
];
static RT712_ENDPOINTS_ENDPOINTS: [SndSocAcpiEndpoint; 2] = [
    SndSocAcpiEndpoint { num: 0, aggregated: 0, group_position: 0, group_id: 0 },
    SndSocAcpiEndpoint { num: 1, aggregated: 0, group_position: 0, group_id: 0 },
];
static RT712_VB_ENDPOINTS_ENDPOINTS: [SndSocAcpiEndpoint; 3] = [
    SndSocAcpiEndpoint { num: 0, aggregated: 0, group_position: 0, group_id: 0 },
    SndSocAcpiEndpoint { num: 1, aggregated: 0, group_position: 0, group_id: 0 },
    SndSocAcpiEndpoint { num: 2, aggregated: 0, group_position: 0, group_id: 0 },
];
static RT722_ENDPOINTS_ENDPOINTS: [SndSocAcpiEndpoint; 3] = [
    SndSocAcpiEndpoint { num: 0, aggregated: 0, group_position: 0, group_id: 0 },
    SndSocAcpiEndpoint { num: 1, aggregated: 0, group_position: 0, group_id: 0 },
    SndSocAcpiEndpoint { num: 2, aggregated: 0, group_position: 0, group_id: 0 },
];
static CS42L43_ENDPOINTS_ENDPOINTS: [SndSocAcpiEndpoint; 4] = [
    SndSocAcpiEndpoint { num: 0, aggregated: 0, group_position: 0, group_id: 0 },
    SndSocAcpiEndpoint { num: 1, aggregated: 0, group_position: 0, group_id: 0 },
    SndSocAcpiEndpoint { num: 2, aggregated: 0, group_position: 0, group_id: 0 },
    SndSocAcpiEndpoint { num: 3, aggregated: 0, group_position: 0, group_id: 0 },
];
static CS42L43_4AMP_SPKAGG_ENDPOINTS_ENDPOINTS: [SndSocAcpiEndpoint; 4] = [
    SndSocAcpiEndpoint { num: 0, aggregated: 0, group_position: 0, group_id: 0 },
    SndSocAcpiEndpoint { num: 1, aggregated: 0, group_position: 0, group_id: 0 },
    SndSocAcpiEndpoint { num: 2, aggregated: 0, group_position: 0, group_id: 0 },
    SndSocAcpiEndpoint { num: 3, aggregated: 1, group_position: 4, group_id: 1 },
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
static MTL_RT5682_RT5682S_HP_CODECS: SndSocAcpiCodecs = SndSocAcpiCodecs { num_codecs: 3, codecs: [acpi_id(b"10EC5682"), acpi_id(b"RTL5682"), acpi_id(b"")] };
static MTL_ESSX_83X6_CODECS: SndSocAcpiCodecs = SndSocAcpiCodecs { num_codecs: 3, codecs: [acpi_id(b"ESSX8316"), acpi_id(b"ESSX8326"), acpi_id(b"ESSX8336")] };
static MTL_LT6911_HDMI_CODECS: SndSocAcpiCodecs = SndSocAcpiCodecs { num_codecs: 3, codecs: [acpi_id(b"INTC10B0"), acpi_id(b""), acpi_id(b"")] };
static RT711_SDCA_0_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 52786708812033, num_endpoints: 1, endpoints: &SINGLE_ENDPOINT_ENDPOINT, name_prefix: b"rt711\0".as_ptr() as *const c_char },
];
static RT712_0_SINGLE_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 52786708812289, num_endpoints: 2, endpoints: RT712_ENDPOINTS_ENDPOINTS.as_ptr(), name_prefix: b"rt712\0".as_ptr() as *const c_char },
];
static RT712_VB_0_SINGLE_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 52786708812289, num_endpoints: 3, endpoints: RT712_VB_ENDPOINTS_ENDPOINTS.as_ptr(), name_prefix: b"rt712\0".as_ptr() as *const c_char },
];
static RT1712_3_SINGLE_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 897211639992833, num_endpoints: 1, endpoints: &SINGLE_ENDPOINT_ENDPOINT, name_prefix: b"rt712-dmic\0".as_ptr() as *const c_char },
];
static RT722_0_SINGLE_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 52786708816385, num_endpoints: 3, endpoints: RT722_ENDPOINTS_ENDPOINTS.as_ptr(), name_prefix: b"rt722\0".as_ptr() as *const c_char },
];
static RT713_0_SINGLE_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 53886220440321, num_endpoints: 1, endpoints: &SINGLE_ENDPOINT_ENDPOINT, name_prefix: b"rt713\0".as_ptr() as *const c_char },
];
static RT1713_3_SINGLE_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 898311151620865, num_endpoints: 1, endpoints: &SINGLE_ENDPOINT_ENDPOINT, name_prefix: b"rt713-dmic\0".as_ptr() as *const c_char },
];
static MX8373_0_ADR_ADR: [SndSocAcpiAdrDevice; 2] = [
    SndSocAcpiAdrDevice { adr: 38489878131456, num_endpoints: 1, endpoints: &SPK_L_ENDPOINT_ENDPOINT, name_prefix: b"Left\0".as_ptr() as *const c_char },
    SndSocAcpiAdrDevice { adr: 42887924642560, num_endpoints: 1, endpoints: &SPK_R_ENDPOINT_ENDPOINT, name_prefix: b"Right\0".as_ptr() as *const c_char },
];
static RT5682_2_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 599243993022976, num_endpoints: 1, endpoints: &SINGLE_ENDPOINT_ENDPOINT, name_prefix: b"rt5682\0".as_ptr() as *const c_char },
];
static RT1316_2_GROUP1_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 615736663021057, num_endpoints: 1, endpoints: &SPK_L_ENDPOINT_ENDPOINT, name_prefix: b"rt1316-1\0".as_ptr() as *const c_char },
];
static RT1316_3_GROUP1_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 898311151359489, num_endpoints: 1, endpoints: &SPK_R_ENDPOINT_ENDPOINT, name_prefix: b"rt1316-2\0".as_ptr() as *const c_char },
];
static RT1316_1_GROUP2_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 335361197938177, num_endpoints: 1, endpoints: &SPK_L_ENDPOINT_ENDPOINT, name_prefix: b"rt1316-1\0".as_ptr() as *const c_char },
];
static RT1316_2_GROUP2_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 615736663021057, num_endpoints: 1, endpoints: &SPK_R_ENDPOINT_ENDPOINT, name_prefix: b"rt1316-2\0".as_ptr() as *const c_char },
];
static RT1316_3_SINGLE_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 897211639731713, num_endpoints: 1, endpoints: &SINGLE_ENDPOINT_ENDPOINT, name_prefix: b"rt1316-1\0".as_ptr() as *const c_char },
];
static RT1318_1_SINGLE_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 334261686310913, num_endpoints: 1, endpoints: &SINGLE_ENDPOINT_ENDPOINT, name_prefix: b"rt1318-1\0".as_ptr() as *const c_char },
];
static RT1318_1_GROUP1_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 334261686310913, num_endpoints: 1, endpoints: &SPK_L_ENDPOINT_ENDPOINT, name_prefix: b"rt1318-1\0".as_ptr() as *const c_char },
];
static RT1318_2_GROUP1_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 617935686277121, num_endpoints: 1, endpoints: &SPK_R_ENDPOINT_ENDPOINT, name_prefix: b"rt1318-2\0".as_ptr() as *const c_char },
];
static RT714_0_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 52786708812801, num_endpoints: 1, endpoints: &SINGLE_ENDPOINT_ENDPOINT, name_prefix: b"rt714\0".as_ptr() as *const c_char },
];
static RT714_1_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 334261685523457, num_endpoints: 1, endpoints: &SINGLE_ENDPOINT_ENDPOINT, name_prefix: b"rt714\0".as_ptr() as *const c_char },
];
static CS42L43_0_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 52785051747073, num_endpoints: 4, endpoints: CS42L43_ENDPOINTS_ENDPOINTS.as_ptr(), name_prefix: b"cs42l43\0".as_ptr() as *const c_char },
];
static CS42L43_L3_4AMP_SPKAGG_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 897209981879041, num_endpoints: 4, endpoints: CS42L43_4AMP_SPKAGG_ENDPOINTS_ENDPOINTS.as_ptr(), name_prefix: b"cs42l43\0".as_ptr() as *const c_char },
];
static CS35L56_0_ADR_ADR: [SndSocAcpiAdrDevice; 2] = [
    SndSocAcpiAdrDevice { adr: 56083585783297, num_endpoints: 1, endpoints: &SPK_L_ENDPOINT_ENDPOINT, name_prefix: b"AMP1\0".as_ptr() as *const c_char },
    SndSocAcpiAdrDevice { adr: 54984074155521, num_endpoints: 1, endpoints: &SPK_2_ENDPOINT_ENDPOINT, name_prefix: b"AMP2\0".as_ptr() as *const c_char },
];
static CS35L56_1_ADR_ADR: [SndSocAcpiAdrDevice; 2] = [
    SndSocAcpiAdrDevice { adr: 341956609005057, num_endpoints: 1, endpoints: &SPK_R_ENDPOINT_ENDPOINT, name_prefix: b"AMP3\0".as_ptr() as *const c_char },
    SndSocAcpiAdrDevice { adr: 340857097377281, num_endpoints: 1, endpoints: &SPK_3_ENDPOINT_ENDPOINT, name_prefix: b"AMP4\0".as_ptr() as *const c_char },
];
static CS35L56_2_ADR_ADR: [SndSocAcpiAdrDevice; 2] = [
    SndSocAcpiAdrDevice { adr: 619033539204609, num_endpoints: 1, endpoints: &SPK_L_ENDPOINT_ENDPOINT, name_prefix: b"AMP1\0".as_ptr() as *const c_char },
    SndSocAcpiAdrDevice { adr: 617934027576833, num_endpoints: 1, endpoints: &SPK_2_ENDPOINT_ENDPOINT, name_prefix: b"AMP2\0".as_ptr() as *const c_char },
];
static CS35L56_0_FB_ADR_ADR: [SndSocAcpiAdrDevice; 4] = [
    SndSocAcpiAdrDevice { adr: 56083585783297, num_endpoints: 2, endpoints: CS35L56_L_FB_ENDPOINTS_ENDPOINTS.as_ptr(), name_prefix: b"AMP1\0".as_ptr() as *const c_char },
    SndSocAcpiAdrDevice { adr: 54984074155521, num_endpoints: 2, endpoints: CS35L56_2_FB_ENDPOINTS_ENDPOINTS.as_ptr(), name_prefix: b"AMP2\0".as_ptr() as *const c_char },
    SndSocAcpiAdrDevice { adr: 53884562527745, num_endpoints: 2, endpoints: CS35L56_4_FB_ENDPOINTS_ENDPOINTS.as_ptr(), name_prefix: b"AMP3\0".as_ptr() as *const c_char },
    SndSocAcpiAdrDevice { adr: 52785050899969, num_endpoints: 2, endpoints: CS35L56_6_FB_ENDPOINTS_ENDPOINTS.as_ptr(), name_prefix: b"AMP4\0".as_ptr() as *const c_char },
];
static CS35L56_1_FB_ADR_ADR: [SndSocAcpiAdrDevice; 4] = [
    SndSocAcpiAdrDevice { adr: 341956609005057, num_endpoints: 2, endpoints: CS35L56_R_FB_ENDPOINTS_ENDPOINTS.as_ptr(), name_prefix: b"AMP8\0".as_ptr() as *const c_char },
    SndSocAcpiAdrDevice { adr: 340857097377281, num_endpoints: 2, endpoints: CS35L56_3_FB_ENDPOINTS_ENDPOINTS.as_ptr(), name_prefix: b"AMP7\0".as_ptr() as *const c_char },
    SndSocAcpiAdrDevice { adr: 339757585749505, num_endpoints: 2, endpoints: CS35L56_5_FB_ENDPOINTS_ENDPOINTS.as_ptr(), name_prefix: b"AMP6\0".as_ptr() as *const c_char },
    SndSocAcpiAdrDevice { adr: 338658074121729, num_endpoints: 2, endpoints: CS35L56_7_FB_ENDPOINTS_ENDPOINTS.as_ptr(), name_prefix: b"AMP5\0".as_ptr() as *const c_char },
];
static CS35L56_6AMP_1_FB_ADR_ADR: [SndSocAcpiAdrDevice; 3] = [
    SndSocAcpiAdrDevice { adr: 341956609005057, num_endpoints: 2, endpoints: CS35L56_R_FB_ENDPOINTS_ENDPOINTS.as_ptr(), name_prefix: b"AMP6\0".as_ptr() as *const c_char },
    SndSocAcpiAdrDevice { adr: 340857097377281, num_endpoints: 2, endpoints: CS35L56_3_FB_ENDPOINTS_ENDPOINTS.as_ptr(), name_prefix: b"AMP5\0".as_ptr() as *const c_char },
    SndSocAcpiAdrDevice { adr: 339757585749505, num_endpoints: 2, endpoints: CS35L56_5_FB_ENDPOINTS_ENDPOINTS.as_ptr(), name_prefix: b"AMP4\0".as_ptr() as *const c_char },
];
static CS35L63_6AMP_3_FB_ADR_ADR: [SndSocAcpiAdrDevice; 3] = [
    SndSocAcpiAdrDevice { adr: 897209981035265, num_endpoints: 2, endpoints: CS35L56_L_FB_ENDPOINTS_ENDPOINTS.as_ptr(), name_prefix: b"AMP1\0".as_ptr() as *const c_char },
    SndSocAcpiAdrDevice { adr: 899409004290817, num_endpoints: 2, endpoints: CS35L56_2_FB_ENDPOINTS_ENDPOINTS.as_ptr(), name_prefix: b"AMP3\0".as_ptr() as *const c_char },
    SndSocAcpiAdrDevice { adr: 901608027546369, num_endpoints: 2, endpoints: CS35L56_4_FB_ENDPOINTS_ENDPOINTS.as_ptr(), name_prefix: b"AMP5\0".as_ptr() as *const c_char },
];
static CS35L63_6AMP_2_FB_ADR_ADR: [SndSocAcpiAdrDevice; 3] = [
    SndSocAcpiAdrDevice { adr: 616834515952385, num_endpoints: 2, endpoints: CS35L56_R_FB_ENDPOINTS_ENDPOINTS.as_ptr(), name_prefix: b"AMP2\0".as_ptr() as *const c_char },
    SndSocAcpiAdrDevice { adr: 619033539207937, num_endpoints: 2, endpoints: CS35L56_3_FB_ENDPOINTS_ENDPOINTS.as_ptr(), name_prefix: b"AMP4\0".as_ptr() as *const c_char },
    SndSocAcpiAdrDevice { adr: 621232562463489, num_endpoints: 2, endpoints: CS35L56_5_FB_ENDPOINTS_ENDPOINTS.as_ptr(), name_prefix: b"AMP6\0".as_ptr() as *const c_char },
];
static CS35L56_2_R_ADR_ADR: [SndSocAcpiAdrDevice; 2] = [
    SndSocAcpiAdrDevice { adr: 617934027576833, num_endpoints: 2, endpoints: CS35L56_R_FB_ENDPOINTS_ENDPOINTS.as_ptr(), name_prefix: b"AMP3\0".as_ptr() as *const c_char },
    SndSocAcpiAdrDevice { adr: 619033539204609, num_endpoints: 2, endpoints: CS35L56_3_FB_ENDPOINTS_ENDPOINTS.as_ptr(), name_prefix: b"AMP4\0".as_ptr() as *const c_char },
];
static CS35L56_3_L_ADR_ADR: [SndSocAcpiAdrDevice; 2] = [
    SndSocAcpiAdrDevice { adr: 897209981031937, num_endpoints: 2, endpoints: CS35L56_L_FB_ENDPOINTS_ENDPOINTS.as_ptr(), name_prefix: b"AMP1\0".as_ptr() as *const c_char },
    SndSocAcpiAdrDevice { adr: 898309492659713, num_endpoints: 2, endpoints: CS35L56_2_FB_ENDPOINTS_ENDPOINTS.as_ptr(), name_prefix: b"AMP2\0".as_ptr() as *const c_char },
];
static CS35L63_1_FB_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 334260027613953, num_endpoints: 2, endpoints: CS35L56_L_FB_ENDPOINTS_ENDPOINTS.as_ptr(), name_prefix: b"AMP1\0".as_ptr() as *const c_char },
];
static CS35L63_3_FB_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 898309492663041, num_endpoints: 2, endpoints: CS35L56_R_FB_ENDPOINTS_ENDPOINTS.as_ptr(), name_prefix: b"AMP2\0".as_ptr() as *const c_char },
];
static MX8363_2_ADR_ADR: [SndSocAcpiAdrDevice; 2] = [
    SndSocAcpiAdrDevice { adr: 615733482709760, num_endpoints: 1, endpoints: &SPK_L_ENDPOINT_ENDPOINT, name_prefix: b"Left\0".as_ptr() as *const c_char },
    SndSocAcpiAdrDevice { adr: 616832994337536, num_endpoints: 1, endpoints: &SPK_R_ENDPOINT_ENDPOINT, name_prefix: b"Right\0".as_ptr() as *const c_char },
];
static CS42L42_0_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 17600679657984, num_endpoints: 1, endpoints: &SINGLE_ENDPOINT_ENDPOINT, name_prefix: b"cs42l42\0".as_ptr() as *const c_char },
];
static TAC5572_0_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 52780892254721, num_endpoints: 3, endpoints: TAC5XX2_ENDPOINTS_ENDPOINTS.as_ptr(), name_prefix: b"tac5572\0".as_ptr() as *const c_char },
];
static TAC5672_0_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 52780892320257, num_endpoints: 3, endpoints: TAC5XX2_ENDPOINTS_ENDPOINTS.as_ptr(), name_prefix: b"tac5672\0".as_ptr() as *const c_char },
];
static TAC5682_0_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 52780892324353, num_endpoints: 3, endpoints: TAC5XX2_ENDPOINTS_ENDPOINTS.as_ptr(), name_prefix: b"tac5682\0".as_ptr() as *const c_char },
];
static TAS2783_0_ADR_ADR: [SndSocAcpiAdrDevice; 4] = [
    SndSocAcpiAdrDevice { adr: 65975026188289, num_endpoints: 1, endpoints: &SPK_L_ENDPOINT_ENDPOINT, name_prefix: b"tas2783-1\0".as_ptr() as *const c_char },
    SndSocAcpiAdrDevice { adr: 62676491304961, num_endpoints: 1, endpoints: &SPK_R_ENDPOINT_ENDPOINT, name_prefix: b"tas2783-2\0".as_ptr() as *const c_char },
    SndSocAcpiAdrDevice { adr: 67074537816065, num_endpoints: 1, endpoints: &SPK_L_ENDPOINT_ENDPOINT, name_prefix: b"tas2783-3\0".as_ptr() as *const c_char },
    SndSocAcpiAdrDevice { adr: 63776002932737, num_endpoints: 1, endpoints: &SPK_R_ENDPOINT_ENDPOINT, name_prefix: b"tas2783-4\0".as_ptr() as *const c_char },
];
static TAS2883_0_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 52780889309953, num_endpoints: 2, endpoints: TAS2883_ENDPOINTS_ENDPOINTS.as_ptr(), name_prefix: b"tas2883\0".as_ptr() as *const c_char },
];
static MTL_712_L0_1712_L3_LINK: [SndSocAcpiLinkAdr; 2] = [
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: RT712_0_SINGLE_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 8, num_adr: 1, adr_d: RT1712_3_SINGLE_ADR_ADR.as_ptr() },
];
static MTL_712_L0_LINK: [SndSocAcpiLinkAdr; 1] = [
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: RT712_0_SINGLE_ADR_ADR.as_ptr() },
];
static MTL_712_VB_L0_LINK: [SndSocAcpiLinkAdr; 1] = [
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: RT712_VB_0_SINGLE_ADR_ADR.as_ptr() },
];
static RT5682_LINK2_MAX98373_LINK0_LINK: [SndSocAcpiLinkAdr; 2] = [
    SndSocAcpiLinkAdr { mask: 4, num_adr: 1, adr_d: RT5682_2_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 1, num_adr: 2, adr_d: MX8373_0_ADR_ADR.as_ptr() },
];
static MTL_RVP_LINK: [SndSocAcpiLinkAdr; 1] = [
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: RT711_SDCA_0_ADR_ADR.as_ptr() },
];
static MTL_RT722_ONLY_LINK: [SndSocAcpiLinkAdr; 1] = [
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: RT722_0_SINGLE_ADR_ADR.as_ptr() },
];
static MTL_3_IN_1_SDCA_LINK: [SndSocAcpiLinkAdr; 4] = [
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: RT711_SDCA_0_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 4, num_adr: 1, adr_d: RT1316_2_GROUP1_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 8, num_adr: 1, adr_d: RT1316_3_GROUP1_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 2, num_adr: 1, adr_d: RT714_1_ADR_ADR.as_ptr() },
];
static MTL_SDW_RT1318_L12_RT714_L0_LINK: [SndSocAcpiLinkAdr; 3] = [
    SndSocAcpiLinkAdr { mask: 2, num_adr: 1, adr_d: RT1318_1_GROUP1_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 4, num_adr: 1, adr_d: RT1318_2_GROUP1_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: RT714_0_ADR_ADR.as_ptr() },
];
static MTL_RT713_L0_RT1316_L12_RT1713_L3_LINK: [SndSocAcpiLinkAdr; 4] = [
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: RT713_0_SINGLE_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 2, num_adr: 1, adr_d: RT1316_1_GROUP2_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 4, num_adr: 1, adr_d: RT1316_2_GROUP2_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 8, num_adr: 1, adr_d: RT1713_3_SINGLE_ADR_ADR.as_ptr() },
];
static MTL_RT713_L0_RT1318_L1_RT1713_L3_LINK: [SndSocAcpiLinkAdr; 3] = [
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: RT713_0_SINGLE_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 2, num_adr: 1, adr_d: RT1318_1_SINGLE_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 8, num_adr: 1, adr_d: RT1713_3_SINGLE_ADR_ADR.as_ptr() },
];
static MTL_RT713_L0_RT1318_L12_RT1713_L3_LINK: [SndSocAcpiLinkAdr; 4] = [
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: RT713_0_SINGLE_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 2, num_adr: 1, adr_d: RT1318_1_GROUP1_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 4, num_adr: 1, adr_d: RT1318_2_GROUP1_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 8, num_adr: 1, adr_d: RT1713_3_SINGLE_ADR_ADR.as_ptr() },
];
static MTL_RT713_L0_RT1316_L12_LINK: [SndSocAcpiLinkAdr; 3] = [
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: RT713_0_SINGLE_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 2, num_adr: 1, adr_d: RT1316_1_GROUP2_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 4, num_adr: 1, adr_d: RT1316_2_GROUP2_ADR_ADR.as_ptr() },
];
static MTL_RT711_L0_RT1316_L3_LINK: [SndSocAcpiLinkAdr; 2] = [
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: RT711_SDCA_0_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 8, num_adr: 1, adr_d: RT1316_3_SINGLE_ADR_ADR.as_ptr() },
];
static TAC5572_L0_LINK: [SndSocAcpiLinkAdr; 1] = [
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: TAC5572_0_ADR_ADR.as_ptr() },
];
static TAC5672_L0_LINK: [SndSocAcpiLinkAdr; 1] = [
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: TAC5672_0_ADR_ADR.as_ptr() },
];
static TAC5682_L0_LINK: [SndSocAcpiLinkAdr; 1] = [
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: TAC5682_0_ADR_ADR.as_ptr() },
];
static TAS2783_LINK0_LINK: [SndSocAcpiLinkAdr; 1] = [
    SndSocAcpiLinkAdr { mask: 1, num_adr: 4, adr_d: TAS2783_0_ADR_ADR.as_ptr() },
];
static TAS2883_L0_LINK: [SndSocAcpiLinkAdr; 1] = [
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: TAS2883_0_ADR_ADR.as_ptr() },
];
static CS42L42_LINK0_MAX98363_LINK2_LINK: [SndSocAcpiLinkAdr; 2] = [
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: CS42L42_0_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 4, num_adr: 2, adr_d: MX8363_2_ADR_ADR.as_ptr() },
];
static MTL_CS42L43_L0_LINK: [SndSocAcpiLinkAdr; 1] = [
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: CS42L43_0_ADR_ADR.as_ptr() },
];
static MTL_CS42L43_CS35L56_LINK: [SndSocAcpiLinkAdr; 3] = [
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: CS42L43_0_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 2, num_adr: 2, adr_d: CS35L56_1_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 4, num_adr: 2, adr_d: CS35L56_2_ADR_ADR.as_ptr() },
];
static CS42L43_LINK0_CS35L56_LINK2_LINK3_LINK: [SndSocAcpiLinkAdr; 3] = [
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: CS42L43_0_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 4, num_adr: 2, adr_d: CS35L56_2_R_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 8, num_adr: 2, adr_d: CS35L56_3_L_ADR_ADR.as_ptr() },
];
static CS42L43_LINK3_CS35L56_X4_LINK0_LINK1_SPKAGG_LINK: [SndSocAcpiLinkAdr; 3] = [
    SndSocAcpiLinkAdr { mask: 8, num_adr: 1, adr_d: CS42L43_L3_4AMP_SPKAGG_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 2, num_adr: 2, adr_d: CS35L56_1_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 1, num_adr: 2, adr_d: CS35L56_0_ADR_ADR.as_ptr() },
];
static MTL_CS35L56_X8_LINK0_LINK1_FB_LINK: [SndSocAcpiLinkAdr; 2] = [
    SndSocAcpiLinkAdr { mask: 2, num_adr: 4, adr_d: CS35L56_1_FB_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 1, num_adr: 4, adr_d: CS35L56_0_FB_ADR_ADR.as_ptr() },
];
static MTL_CS35L56_X6_LINK0_LINK1_FB_LINK: [SndSocAcpiLinkAdr; 2] = [
    SndSocAcpiLinkAdr { mask: 2, num_adr: 3, adr_d: CS35L56_6AMP_1_FB_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 1, num_adr: 4, adr_d: CS35L56_0_FB_ADR_ADR.as_ptr() },
];
static MTL_CS35L63_X6_LINK2_LINK3_FB_LINK: [SndSocAcpiLinkAdr; 2] = [
    SndSocAcpiLinkAdr { mask: 8, num_adr: 3, adr_d: CS35L63_6AMP_3_FB_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 4, num_adr: 3, adr_d: CS35L63_6AMP_2_FB_ADR_ADR.as_ptr() },
];
static MTL_CS35L63_X2_LINK1_LINK3_FB_LINK: [SndSocAcpiLinkAdr; 2] = [
    SndSocAcpiLinkAdr { mask: 8, num_adr: 1, adr_d: CS35L63_3_FB_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 2, num_adr: 1, adr_d: CS35L63_1_FB_ADR_ADR.as_ptr() },
];
extern "C" { fn sof_sdw_get_tplg_files(card: *mut c_void, mach: *const SndSocAcpiMach, prefix: *const c_char, tplg_files: *mut c_void, best_effort: bool) -> i32; }
extern "C" { fn snd_soc_acpi_intel_sdca_is_device_rt712_vb(arg: *mut c_void) -> bool; }
extern "C" { static sdw_mockup_headset_1amp_mic: [SndSocAcpiLinkAdr; 0]; }
extern "C" { static sdw_mockup_headset_2amps_mic: [SndSocAcpiLinkAdr; 0]; }
extern "C" { static sdw_mockup_mic_headset_1amp: [SndSocAcpiLinkAdr; 0]; }
const SND_SOC_ACPI_INTEL_MTL_MACHINES_ENTRIES: [SndSocAcpiMach; 10] = [
    SndSocAcpiMach { comp_ids: &MTL_ESSX_83X6_CODECS as *const SndSocAcpiCodecs as *const c_void, drv_name: b"mtl_es83x6_c1_h02\0".as_ptr() as *const c_char, machine_quirk: CODEC_LIST, quirk_data: &MTL_LT6911_HDMI_CODECS as *const SndSocAcpiCodecs as *const c_void, sof_tplg_filename: b"sof-mtl-es83x6-ssp1-hdmi-ssp02.tplg\0".as_ptr() as *const c_char, ..ZERO },
    SndSocAcpiMach { comp_ids: &MTL_ESSX_83X6_CODECS as *const SndSocAcpiCodecs as *const c_void, drv_name: b"sof-essx8336\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-mtl-es8336\0".as_ptr() as *const c_char, tplg_quirk_mask: 7, ..ZERO },
    SndSocAcpiMach { comp_ids: &MTL_RT5682_RT5682S_HP_CODECS as *const SndSocAcpiCodecs as *const c_void, drv_name: b"mtl_rt5682_c1_h02\0".as_ptr() as *const c_char, machine_quirk: CODEC_LIST, quirk_data: &MTL_LT6911_HDMI_CODECS as *const SndSocAcpiCodecs as *const c_void, sof_tplg_filename: b"sof-mtl-rt5682-ssp1-hdmi-ssp02.tplg\0".as_ptr() as *const c_char, ..ZERO },
    SndSocAcpiMach { id: acpi_id(b"CS42L42_ACPI_HID"), drv_name: b"mtl_cs42l42_def\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-mtl\0".as_ptr() as *const c_char, tplg_quirk_mask: 24, ..ZERO },
    SndSocAcpiMach { id: acpi_id(b"DA7219_ACPI_HID"), drv_name: b"mtl_da7219_def\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-mtl\0".as_ptr() as *const c_char, tplg_quirk_mask: 24, ..ZERO },
    SndSocAcpiMach { id: acpi_id(b"NAU8825_ACPI_HID"), drv_name: b"mtl_nau8825_def\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-mtl\0".as_ptr() as *const c_char, tplg_quirk_mask: 24, ..ZERO },
    SndSocAcpiMach { id: acpi_id(b"RT5650_ACPI_HID"), drv_name: b"mtl_rt5682_def\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-mtl\0".as_ptr() as *const c_char, tplg_quirk_mask: 24, ..ZERO },
    SndSocAcpiMach { comp_ids: &MTL_RT5682_RT5682S_HP_CODECS as *const SndSocAcpiCodecs as *const c_void, drv_name: b"mtl_rt5682_def\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-mtl\0".as_ptr() as *const c_char, tplg_quirk_mask: 24, ..ZERO },
    SndSocAcpiMach { id: acpi_id(b"INTC10B0"), drv_name: b"mtl_lt6911_hdmi_ssp\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-mtl-hdmi-ssp02.tplg\0".as_ptr() as *const c_char, ..ZERO },
    ZERO,
];
#[no_mangle]
pub static mut snd_soc_acpi_intel_mtl_machines: [SndSocAcpiMach; 10] = SND_SOC_ACPI_INTEL_MTL_MACHINES_ENTRIES;
const SND_SOC_ACPI_INTEL_MTL_SDW_MACHINES_ENTRIES: [SndSocAcpiMach; 31] = [
    SndSocAcpiMach { link_mask: 15, links: unsafe { sdw_mockup_headset_2amps_mic.as_ptr() } as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-mtl-rt711-rt1308-rt715.tplg\0".as_ptr() as *const c_char, ..ZERO },
    SndSocAcpiMach { link_mask: 11, links: unsafe { sdw_mockup_headset_1amp_mic.as_ptr() } as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-mtl-rt711-rt1308-mono-rt715.tplg\0".as_ptr() as *const c_char, ..ZERO },
    SndSocAcpiMach { link_mask: 7, links: unsafe { sdw_mockup_mic_headset_1amp.as_ptr() } as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-mtl-rt715-rt711-rt1308-mono.tplg\0".as_ptr() as *const c_char, ..ZERO },
    SndSocAcpiMach { link_mask: 1, links: TAC5572_L0_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-mtl-tac5572.tplg\0".as_ptr() as *const c_char, get_function_tplg_files: Some(sof_sdw_get_tplg_files), ..ZERO },
    SndSocAcpiMach { link_mask: 1, links: TAC5672_L0_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-mtl-tac5672.tplg\0".as_ptr() as *const c_char, get_function_tplg_files: Some(sof_sdw_get_tplg_files), ..ZERO },
    SndSocAcpiMach { link_mask: 1, links: TAC5682_L0_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-mtl-tac5682.tplg\0".as_ptr() as *const c_char, get_function_tplg_files: Some(sof_sdw_get_tplg_files), ..ZERO },
    SndSocAcpiMach { link_mask: 1, links: TAS2783_LINK0_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-mtl-tas2783.tplg\0".as_ptr() as *const c_char, get_function_tplg_files: Some(sof_sdw_get_tplg_files), ..ZERO },
    SndSocAcpiMach { link_mask: 1, links: TAS2883_L0_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-mtl-tas2883.tplg\0".as_ptr() as *const c_char, get_function_tplg_files: Some(sof_sdw_get_tplg_files), ..ZERO },
    SndSocAcpiMach { link_mask: 15, links: MTL_RT713_L0_RT1316_L12_RT1713_L3_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-mtl-rt713-l0-rt1316-l12-rt1713-l3.tplg\0".as_ptr() as *const c_char, get_function_tplg_files: Some(sof_sdw_get_tplg_files), ..ZERO },
    SndSocAcpiMach { link_mask: 15, links: MTL_RT713_L0_RT1318_L12_RT1713_L3_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-mtl-rt713-l0-rt1318-l12-rt1713-l3.tplg\0".as_ptr() as *const c_char, get_function_tplg_files: Some(sof_sdw_get_tplg_files), ..ZERO },
    SndSocAcpiMach { link_mask: 11, links: MTL_RT713_L0_RT1318_L1_RT1713_L3_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-mtl-rt713-l0-rt1318-l1-rt1713-l3.tplg\0".as_ptr() as *const c_char, get_function_tplg_files: Some(sof_sdw_get_tplg_files), ..ZERO },
    SndSocAcpiMach { link_mask: 7, links: MTL_RT713_L0_RT1316_L12_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-mtl-rt713-l0-rt1316-l12.tplg\0".as_ptr() as *const c_char, get_function_tplg_files: Some(sof_sdw_get_tplg_files), ..ZERO },
    SndSocAcpiMach { link_mask: 9, links: MTL_712_L0_1712_L3_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-mtl-rt712-l0-rt1712-l3.tplg\0".as_ptr() as *const c_char, get_function_tplg_files: Some(sof_sdw_get_tplg_files), ..ZERO },
    SndSocAcpiMach { link_mask: 1, links: MTL_712_VB_L0_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, machine_check: Some(snd_soc_acpi_intel_sdca_is_device_rt712_vb), sof_tplg_filename: b"sof-mtl-rt712-vb-l0.tplg\0".as_ptr() as *const c_char, get_function_tplg_files: Some(sof_sdw_get_tplg_files), ..ZERO },
    SndSocAcpiMach { link_mask: 1, links: MTL_712_L0_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-mtl-rt712-l0.tplg\0".as_ptr() as *const c_char, get_function_tplg_files: Some(sof_sdw_get_tplg_files), ..ZERO },
    SndSocAcpiMach { link_mask: 7, links: MTL_SDW_RT1318_L12_RT714_L0_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-mtl-rt1318-l12-rt714-l0.tplg\0".as_ptr() as *const c_char, get_function_tplg_files: Some(sof_sdw_get_tplg_files), ..ZERO },
    SndSocAcpiMach { link_mask: 13, links: CS42L43_LINK0_CS35L56_LINK2_LINK3_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-mtl-cs42l43-l0-cs35l56-l23.tplg\0".as_ptr() as *const c_char, get_function_tplg_files: Some(sof_sdw_get_tplg_files), ..ZERO },
    SndSocAcpiMach { link_mask: 11, links: CS42L43_LINK3_CS35L56_X4_LINK0_LINK1_SPKAGG_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-mtl-cs42l43-l3-cs35l56-l01-spkagg.tplg\0".as_ptr() as *const c_char, get_function_tplg_files: Some(sof_sdw_get_tplg_files), ..ZERO },
    SndSocAcpiMach { link_mask: 7, links: MTL_CS42L43_CS35L56_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-mtl-cs42l43-l0-cs35l56-l12.tplg\0".as_ptr() as *const c_char, get_function_tplg_files: Some(sof_sdw_get_tplg_files), ..ZERO },
    SndSocAcpiMach { link_mask: 3, links: MTL_CS35L56_X8_LINK0_LINK1_FB_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-mtl-cs35l56-l01-fb8.tplg\0".as_ptr() as *const c_char, get_function_tplg_files: Some(sof_sdw_get_tplg_files), ..ZERO },
    SndSocAcpiMach { link_mask: 3, links: MTL_CS35L56_X6_LINK0_LINK1_FB_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-mtl-cs35l56-l01-fb6.tplg\0".as_ptr() as *const c_char, ..ZERO },
    SndSocAcpiMach { link_mask: 1, links: MTL_CS42L43_L0_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-mtl-cs42l43-l0.tplg\0".as_ptr() as *const c_char, get_function_tplg_files: Some(sof_sdw_get_tplg_files), ..ZERO },
    SndSocAcpiMach { link_mask: 10, links: MTL_CS35L63_X2_LINK1_LINK3_FB_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-mtl-cs35l56-l01-fb8.tplg\0".as_ptr() as *const c_char, ..ZERO },
    SndSocAcpiMach { link_mask: 12, links: MTL_CS35L63_X6_LINK2_LINK3_FB_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-mtl-cs35l56-l01-fb6.tplg\0".as_ptr() as *const c_char, ..ZERO },
    SndSocAcpiMach { link_mask: 15, links: MTL_3_IN_1_SDCA_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-mtl-rt711-l0-rt1316-l23-rt714-l1.tplg\0".as_ptr() as *const c_char, get_function_tplg_files: Some(sof_sdw_get_tplg_files), ..ZERO },
    SndSocAcpiMach { link_mask: 9, links: MTL_RT711_L0_RT1316_L3_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-mtl-rt711-l0-rt1316-l3.tplg\0".as_ptr() as *const c_char, get_function_tplg_files: Some(sof_sdw_get_tplg_files), ..ZERO },
    SndSocAcpiMach { link_mask: 1, links: MTL_RT722_ONLY_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-mtl-rt722-l0.tplg\0".as_ptr() as *const c_char, get_function_tplg_files: Some(sof_sdw_get_tplg_files), ..ZERO },
    SndSocAcpiMach { link_mask: 1, links: MTL_RVP_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-mtl-rt711.tplg\0".as_ptr() as *const c_char, get_function_tplg_files: Some(sof_sdw_get_tplg_files), ..ZERO },
    SndSocAcpiMach { link_mask: 5, links: RT5682_LINK2_MAX98373_LINK0_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-mtl-sdw-rt5682-l2-max98373-l0.tplg\0".as_ptr() as *const c_char, get_function_tplg_files: Some(sof_sdw_get_tplg_files), ..ZERO },
    SndSocAcpiMach { link_mask: 5, links: CS42L42_LINK0_MAX98363_LINK2_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-mtl-sdw-cs42l42-l0-max98363-l2.tplg\0".as_ptr() as *const c_char, get_function_tplg_files: Some(sof_sdw_get_tplg_files), ..ZERO },
    ZERO,
];
#[no_mangle]
pub static mut snd_soc_acpi_intel_mtl_sdw_machines: [SndSocAcpiMach; 31] = SND_SOC_ACPI_INTEL_MTL_SDW_MACHINES_ENTRIES;

kernel::export_c_symbol_gpl!(snd_soc_acpi_intel_mtl_machines);
kernel::export_c_symbol_gpl!(snd_soc_acpi_intel_mtl_sdw_machines);

