// SPDX-License-Identifier: GPL-2.0-only
//! Source-level Rust implementation of sound/soc/intel/common/soc-acpi-intel-lnl-match.c.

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

const ZERO: SndSocAcpiMach = unsafe { core::mem::zeroed() };


static RT712_ENDPOINTS_ENDPOINTS: [SndSocAcpiEndpoint; 2] = [
    SndSocAcpiEndpoint { num: 0, aggregated: 0, group_position: 0, group_id: 0 },
    SndSocAcpiEndpoint { num: 1, aggregated: 0, group_position: 0, group_id: 0 },
];
static RT722_ENDPOINTS_ENDPOINTS: [SndSocAcpiEndpoint; 3] = [
    SndSocAcpiEndpoint { num: 0, aggregated: 0, group_position: 0, group_id: 0 },
    SndSocAcpiEndpoint { num: 1, aggregated: 0, group_position: 0, group_id: 0 },
    SndSocAcpiEndpoint { num: 2, aggregated: 0, group_position: 0, group_id: 0 },
];
static JACK_DMIC_ENDPOINTS_ENDPOINTS: [SndSocAcpiEndpoint; 2] = [
    SndSocAcpiEndpoint { num: 0, aggregated: 0, group_position: 0, group_id: 0 },
    SndSocAcpiEndpoint { num: 1, aggregated: 0, group_position: 0, group_id: 0 },
];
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
static CS42L43_AMP_SPKAGG_ENDPOINTS_ENDPOINTS: [SndSocAcpiEndpoint; 4] = [
    SndSocAcpiEndpoint { num: 0, aggregated: 0, group_position: 0, group_id: 0 },
    SndSocAcpiEndpoint { num: 1, aggregated: 0, group_position: 0, group_id: 0 },
    SndSocAcpiEndpoint { num: 2, aggregated: 0, group_position: 0, group_id: 0 },
    SndSocAcpiEndpoint { num: 3, aggregated: 1, group_position: 0, group_id: 1 },
];
const SINGLE_ENDPOINT_ENDPOINT: SndSocAcpiEndpoint = SndSocAcpiEndpoint { num: 0, aggregated: 0, group_position: 0, group_id: 0 };
const SPK_L_ENDPOINT_ENDPOINT: SndSocAcpiEndpoint = SndSocAcpiEndpoint { num: 0, aggregated: 1, group_position: 0, group_id: 1 };
const SPK_R_ENDPOINT_ENDPOINT: SndSocAcpiEndpoint = SndSocAcpiEndpoint { num: 0, aggregated: 1, group_position: 1, group_id: 1 };
const SPK_1_ENDPOINT_ENDPOINT: SndSocAcpiEndpoint = SndSocAcpiEndpoint { num: 0, aggregated: 1, group_position: 1, group_id: 1 };
const SPK_2_ENDPOINT_ENDPOINT: SndSocAcpiEndpoint = SndSocAcpiEndpoint { num: 0, aggregated: 1, group_position: 2, group_id: 1 };
const SPK_3_ENDPOINT_ENDPOINT: SndSocAcpiEndpoint = SndSocAcpiEndpoint { num: 0, aggregated: 1, group_position: 3, group_id: 1 };
const SPK_4_ENDPOINT_ENDPOINT: SndSocAcpiEndpoint = SndSocAcpiEndpoint { num: 0, aggregated: 1, group_position: 4, group_id: 1 };
const SPK_5_ENDPOINT_ENDPOINT: SndSocAcpiEndpoint = SndSocAcpiEndpoint { num: 0, aggregated: 1, group_position: 5, group_id: 1 };
const SPK_6_ENDPOINT_ENDPOINT: SndSocAcpiEndpoint = SndSocAcpiEndpoint { num: 0, aggregated: 1, group_position: 6, group_id: 1 };
static CS35L56_2_L_ADR_ADR: [SndSocAcpiAdrDevice; 2] = [
    SndSocAcpiAdrDevice { adr: 615735004321281, num_endpoints: 1, endpoints: &SPK_L_ENDPOINT_ENDPOINT, name_prefix: b"AMP1\0".as_ptr() as *const c_char },
    SndSocAcpiAdrDevice { adr: 616834515949057, num_endpoints: 1, endpoints: &SPK_2_ENDPOINT_ENDPOINT, name_prefix: b"AMP2\0".as_ptr() as *const c_char },
];
static CS35L56_3_R_ADR_ADR: [SndSocAcpiAdrDevice; 2] = [
    SndSocAcpiAdrDevice { adr: 899409004287489, num_endpoints: 1, endpoints: &SPK_R_ENDPOINT_ENDPOINT, name_prefix: b"AMP3\0".as_ptr() as *const c_char },
    SndSocAcpiAdrDevice { adr: 900508515915265, num_endpoints: 1, endpoints: &SPK_3_ENDPOINT_ENDPOINT, name_prefix: b"AMP4\0".as_ptr() as *const c_char },
];
static CS35L56_3_LR_ADR_ADR: [SndSocAcpiAdrDevice; 2] = [
    SndSocAcpiAdrDevice { adr: 897209981031937, num_endpoints: 1, endpoints: &SPK_L_ENDPOINT_ENDPOINT, name_prefix: b"AMP1\0".as_ptr() as *const c_char },
    SndSocAcpiAdrDevice { adr: 898309492659713, num_endpoints: 1, endpoints: &SPK_R_ENDPOINT_ENDPOINT, name_prefix: b"AMP2\0".as_ptr() as *const c_char },
];
static CS35L56_1_3AMP_ADR_ADR: [SndSocAcpiAdrDevice; 3] = [
    SndSocAcpiAdrDevice { adr: 334260027610625, num_endpoints: 1, endpoints: &SPK_1_ENDPOINT_ENDPOINT, name_prefix: b"AMP1\0".as_ptr() as *const c_char },
    SndSocAcpiAdrDevice { adr: 335359539238401, num_endpoints: 1, endpoints: &SPK_2_ENDPOINT_ENDPOINT, name_prefix: b"AMP2\0".as_ptr() as *const c_char },
    SndSocAcpiAdrDevice { adr: 336459050866177, num_endpoints: 1, endpoints: &SPK_3_ENDPOINT_ENDPOINT, name_prefix: b"AMP3\0".as_ptr() as *const c_char },
];
static CS35L56_3_3AMP_ADR_ADR: [SndSocAcpiAdrDevice; 3] = [
    SndSocAcpiAdrDevice { adr: 900508515915265, num_endpoints: 1, endpoints: &SPK_4_ENDPOINT_ENDPOINT, name_prefix: b"AMP4\0".as_ptr() as *const c_char },
    SndSocAcpiAdrDevice { adr: 901608027543041, num_endpoints: 1, endpoints: &SPK_5_ENDPOINT_ENDPOINT, name_prefix: b"AMP5\0".as_ptr() as *const c_char },
    SndSocAcpiAdrDevice { adr: 902707539170817, num_endpoints: 1, endpoints: &SPK_6_ENDPOINT_ENDPOINT, name_prefix: b"AMP6\0".as_ptr() as *const c_char },
];
static CS42L43_0_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 52785051747073, num_endpoints: 4, endpoints: CS42L43_ENDPOINTS_ENDPOINTS.as_ptr(), name_prefix: b"cs42l43\0".as_ptr() as *const c_char },
];
static CS42L43_2_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 615735005168385, num_endpoints: 4, endpoints: CS42L43_AMP_SPKAGG_ENDPOINTS_ENDPOINTS.as_ptr(), name_prefix: b"cs42l43\0".as_ptr() as *const c_char },
];
static RT711_SDCA_0_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 52786708812033, num_endpoints: 1, endpoints: &SINGLE_ENDPOINT_ENDPOINT, name_prefix: b"rt711\0".as_ptr() as *const c_char },
];
static RT712_2_SINGLE_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 615736662233601, num_endpoints: 2, endpoints: RT712_ENDPOINTS_ENDPOINTS.as_ptr(), name_prefix: b"rt712\0".as_ptr() as *const c_char },
];
static RT1712_3_SINGLE_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 897211639992833, num_endpoints: 1, endpoints: &SINGLE_ENDPOINT_ENDPOINT, name_prefix: b"rt712-dmic\0".as_ptr() as *const c_char },
];
static RT712_VB_2_GROUP1_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 615736662233601, num_endpoints: 3, endpoints: JACK_AMP_G1_DMIC_ENDPOINTS_ENDPOINTS.as_ptr(), name_prefix: b"rt712\0".as_ptr() as *const c_char },
];
static RT722_0_SINGLE_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 52786708816385, num_endpoints: 3, endpoints: RT722_ENDPOINTS_ENDPOINTS.as_ptr(), name_prefix: b"rt722\0".as_ptr() as *const c_char },
];
static RT1316_2_GROUP1_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 615736663021057, num_endpoints: 1, endpoints: &SPK_L_ENDPOINT_ENDPOINT, name_prefix: b"rt1316-1\0".as_ptr() as *const c_char },
];
static RT1316_3_GROUP1_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 898311151359489, num_endpoints: 1, endpoints: &SPK_R_ENDPOINT_ENDPOINT, name_prefix: b"rt1316-2\0".as_ptr() as *const c_char },
];
static RT1318_1_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 337560221194241, num_endpoints: 1, endpoints: &SINGLE_ENDPOINT_ENDPOINT, name_prefix: b"rt1318-1\0".as_ptr() as *const c_char },
];
static RT1318_1_GROUP1_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 334261686310913, num_endpoints: 1, endpoints: &SPK_L_ENDPOINT_ENDPOINT, name_prefix: b"rt1318-1\0".as_ptr() as *const c_char },
];
static RT1318_2_GROUP1_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 617935686277121, num_endpoints: 1, endpoints: &SPK_R_ENDPOINT_ENDPOINT, name_prefix: b"rt1318-2\0".as_ptr() as *const c_char },
];
static RT1320_1_GROUP1_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 334261686312961, num_endpoints: 1, endpoints: &SPK_R_ENDPOINT_ENDPOINT, name_prefix: b"rt1320-1\0".as_ptr() as *const c_char },
];
static RT1320_2_GROUP2_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 616836174651393, num_endpoints: 1, endpoints: &SPK_R_ENDPOINT_ENDPOINT, name_prefix: b"rt1320-2\0".as_ptr() as *const c_char },
];
static RT1320_1_GROUP2_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 334261686312961, num_endpoints: 1, endpoints: &SPK_L_ENDPOINT_ENDPOINT, name_prefix: b"rt1320-1\0".as_ptr() as *const c_char },
];
static RT1320_3_GROUP2_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 897211639734273, num_endpoints: 1, endpoints: &SPK_R_ENDPOINT_ENDPOINT, name_prefix: b"rt1320-2\0".as_ptr() as *const c_char },
];
static RT713_0_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 53886220440321, num_endpoints: 1, endpoints: &SINGLE_ENDPOINT_ENDPOINT, name_prefix: b"rt713\0".as_ptr() as *const c_char },
];
static RT713_VB_2_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 615736662233857, num_endpoints: 2, endpoints: JACK_DMIC_ENDPOINTS_ENDPOINTS.as_ptr(), name_prefix: b"rt713\0".as_ptr() as *const c_char },
];
static RT714_0_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 52786708812801, num_endpoints: 1, endpoints: &SINGLE_ENDPOINT_ENDPOINT, name_prefix: b"rt714\0".as_ptr() as *const c_char },
];
static RT714_1_ADR_ADR: [SndSocAcpiAdrDevice; 1] = [
    SndSocAcpiAdrDevice { adr: 334261685523457, num_endpoints: 1, endpoints: &SINGLE_ENDPOINT_ENDPOINT, name_prefix: b"rt714\0".as_ptr() as *const c_char },
];
static LNL_CS42L43_L0_LINK: [SndSocAcpiLinkAdr; 1] = [
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: CS42L43_0_ADR_ADR.as_ptr() },
];
static LNL_CS42L43_L0_CS35L56_L3_LINK: [SndSocAcpiLinkAdr; 2] = [
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: CS42L43_0_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 8, num_adr: 2, adr_d: CS35L56_3_LR_ADR_ADR.as_ptr() },
];
static LNL_CS42L43_L0_CS35L56_L23_LINK: [SndSocAcpiLinkAdr; 3] = [
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: CS42L43_0_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 4, num_adr: 2, adr_d: CS35L56_2_L_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 8, num_adr: 2, adr_d: CS35L56_3_R_ADR_ADR.as_ptr() },
];
static LNL_CS42L43_L2_CS35L56X6_L13_LINK: [SndSocAcpiLinkAdr; 3] = [
    SndSocAcpiLinkAdr { mask: 4, num_adr: 1, adr_d: CS42L43_2_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 2, num_adr: 3, adr_d: CS35L56_1_3AMP_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 8, num_adr: 3, adr_d: CS35L56_3_3AMP_ADR_ADR.as_ptr() },
];
static LNL_RVP_LINK: [SndSocAcpiLinkAdr; 1] = [
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: RT711_SDCA_0_ADR_ADR.as_ptr() },
];
static LNL_712_ONLY_LINK: [SndSocAcpiLinkAdr; 2] = [
    SndSocAcpiLinkAdr { mask: 4, num_adr: 1, adr_d: RT712_2_SINGLE_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 8, num_adr: 1, adr_d: RT1712_3_SINGLE_ADR_ADR.as_ptr() },
];
static LNL_RT722_ONLY_LINK: [SndSocAcpiLinkAdr; 1] = [
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: RT722_0_SINGLE_ADR_ADR.as_ptr() },
];
static LNL_3_IN_1_SDCA_LINK: [SndSocAcpiLinkAdr; 4] = [
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: RT711_SDCA_0_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 4, num_adr: 1, adr_d: RT1316_2_GROUP1_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 8, num_adr: 1, adr_d: RT1316_3_GROUP1_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 2, num_adr: 1, adr_d: RT714_1_ADR_ADR.as_ptr() },
];
static LNL_SDW_RT1318_L12_RT714_L0_LINK: [SndSocAcpiLinkAdr; 3] = [
    SndSocAcpiLinkAdr { mask: 2, num_adr: 1, adr_d: RT1318_1_GROUP1_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 4, num_adr: 1, adr_d: RT1318_2_GROUP1_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: RT714_0_ADR_ADR.as_ptr() },
];
static LNL_SDW_RT1320_L12_RT714_L0_LINK: [SndSocAcpiLinkAdr; 3] = [
    SndSocAcpiLinkAdr { mask: 2, num_adr: 1, adr_d: RT1320_1_GROUP2_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 4, num_adr: 1, adr_d: RT1320_2_GROUP2_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: RT714_0_ADR_ADR.as_ptr() },
];
static LNL_SDW_RT713_L0_RT1318_L1_LINK: [SndSocAcpiLinkAdr; 2] = [
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: RT713_0_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 2, num_adr: 1, adr_d: RT1318_1_ADR_ADR.as_ptr() },
];
static LNL_SDW_RT713_VB_L2_RT1320_L13_LINK: [SndSocAcpiLinkAdr; 3] = [
    SndSocAcpiLinkAdr { mask: 4, num_adr: 1, adr_d: RT713_VB_2_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 2, num_adr: 1, adr_d: RT1320_1_GROUP2_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 8, num_adr: 1, adr_d: RT1320_3_GROUP2_ADR_ADR.as_ptr() },
];
static LNL_SDW_RT712_VB_L2_RT1320_L1_LINK: [SndSocAcpiLinkAdr; 2] = [
    SndSocAcpiLinkAdr { mask: 4, num_adr: 1, adr_d: RT712_VB_2_GROUP1_ADR_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 2, num_adr: 1, adr_d: RT1320_1_GROUP1_ADR_ADR.as_ptr() },
];
extern "C" { fn sof_sdw_get_tplg_files(card: *mut c_void, mach: *const SndSocAcpiMach, prefix: *const c_char, tplg_files: *mut c_void, best_effort: bool) -> i32; }
extern "C" { fn snd_soc_acpi_intel_force_function_topology(arg: *mut c_void) -> bool; }
extern "C" { fn snd_soc_acpi_intel_sdca_is_device_rt712_vb(arg: *mut c_void) -> bool; }
extern "C" { static sdw_mockup_headset_1amp_mic: [SndSocAcpiLinkAdr; 0]; }
extern "C" { static sdw_mockup_headset_2amps_mic: [SndSocAcpiLinkAdr; 0]; }
extern "C" { static sdw_mockup_mic_headset_1amp: [SndSocAcpiLinkAdr; 0]; }
extern "C" { static sdw_mockup_multi_func: [SndSocAcpiLinkAdr; 0]; }
const SND_SOC_ACPI_INTEL_LNL_MACHINES_ENTRIES: [SndSocAcpiMach; 1] = [
    ZERO,
];
#[no_mangle]
pub static mut snd_soc_acpi_intel_lnl_machines: [SndSocAcpiMach; 1] = SND_SOC_ACPI_INTEL_LNL_MACHINES_ENTRIES;
const SND_SOC_ACPI_INTEL_LNL_SDW_MACHINES_ENTRIES: [SndSocAcpiMach; 18] = [
    SndSocAcpiMach { link_mask: 15, links: unsafe { sdw_mockup_headset_2amps_mic.as_ptr() } as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-lnl-rt711-rt1308-rt715.tplg\0".as_ptr() as *const c_char, ..ZERO },
    SndSocAcpiMach { link_mask: 11, links: unsafe { sdw_mockup_headset_1amp_mic.as_ptr() } as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-lnl-rt711-rt1308-mono-rt715.tplg\0".as_ptr() as *const c_char, ..ZERO },
    SndSocAcpiMach { link_mask: 7, links: unsafe { sdw_mockup_mic_headset_1amp.as_ptr() } as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-lnl-rt715-rt711-rt1308-mono.tplg\0".as_ptr() as *const c_char, ..ZERO },
    SndSocAcpiMach { link_mask: 1, links: unsafe { sdw_mockup_multi_func.as_ptr() } as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-lnl-rt722-l0.tplg\0".as_ptr() as *const c_char, ..ZERO },
    SndSocAcpiMach { link_mask: 15, links: LNL_3_IN_1_SDCA_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-lnl-rt711-l0-rt1316-l23-rt714-l1.tplg\0".as_ptr() as *const c_char, get_function_tplg_files: Some(sof_sdw_get_tplg_files), ..ZERO },
    SndSocAcpiMach { link_mask: 13, links: LNL_CS42L43_L0_CS35L56_L23_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-lnl-cs42l43-l0-cs35l56-l23.tplg\0".as_ptr() as *const c_char, get_function_tplg_files: Some(sof_sdw_get_tplg_files), ..ZERO },
    SndSocAcpiMach { link_mask: 14, links: LNL_CS42L43_L2_CS35L56X6_L13_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-lnl-cs42l43-l2-cs35l56x6-l13.tplg\0".as_ptr() as *const c_char, get_function_tplg_files: Some(sof_sdw_get_tplg_files), ..ZERO },
    SndSocAcpiMach { link_mask: 9, links: LNL_CS42L43_L0_CS35L56_L3_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-lnl-cs42l43-l0-cs35l56-l3.tplg\0".as_ptr() as *const c_char, get_function_tplg_files: Some(sof_sdw_get_tplg_files), ..ZERO },
    SndSocAcpiMach { link_mask: 1, links: LNL_CS42L43_L0_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-lnl-cs42l43-l0.tplg\0".as_ptr() as *const c_char, machine_check: Some(snd_soc_acpi_intel_force_function_topology), get_function_tplg_files: Some(sof_sdw_get_tplg_files), ..ZERO },
    SndSocAcpiMach { link_mask: 1, links: LNL_RVP_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-lnl-rt711.tplg\0".as_ptr() as *const c_char, get_function_tplg_files: Some(sof_sdw_get_tplg_files), ..ZERO },
    SndSocAcpiMach { link_mask: 12, links: LNL_712_ONLY_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-lnl-rt712-l2-rt1712-l3.tplg\0".as_ptr() as *const c_char, get_function_tplg_files: Some(sof_sdw_get_tplg_files), ..ZERO },
    SndSocAcpiMach { link_mask: 1, links: LNL_RT722_ONLY_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-lnl-rt722-l0.tplg\0".as_ptr() as *const c_char, get_function_tplg_files: Some(sof_sdw_get_tplg_files), ..ZERO },
    SndSocAcpiMach { link_mask: 7, links: LNL_SDW_RT1318_L12_RT714_L0_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-lnl-rt1318-l12-rt714-l0.tplg\0".as_ptr() as *const c_char, get_function_tplg_files: Some(sof_sdw_get_tplg_files), ..ZERO },
    SndSocAcpiMach { link_mask: 7, links: LNL_SDW_RT1320_L12_RT714_L0_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-lnl-rt1320-l12-rt714-l0.tplg\0".as_ptr() as *const c_char, get_function_tplg_files: Some(sof_sdw_get_tplg_files), ..ZERO },
    SndSocAcpiMach { link_mask: 3, links: LNL_SDW_RT713_L0_RT1318_L1_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, sof_tplg_filename: b"sof-lnl-rt713-l0-rt1318-l1.tplg\0".as_ptr() as *const c_char, get_function_tplg_files: Some(sof_sdw_get_tplg_files), ..ZERO },
    SndSocAcpiMach { link_mask: 6, links: LNL_SDW_RT712_VB_L2_RT1320_L1_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, machine_check: Some(snd_soc_acpi_intel_sdca_is_device_rt712_vb), sof_tplg_filename: b"sof-lnl-rt712-l2-rt1320-l1.tplg\0".as_ptr() as *const c_char, get_function_tplg_files: Some(sof_sdw_get_tplg_files), ..ZERO },
    SndSocAcpiMach { link_mask: 14, links: LNL_SDW_RT713_VB_L2_RT1320_L13_LINK.as_ptr() as *const c_void, drv_name: b"sof_sdw\0".as_ptr() as *const c_char, machine_check: Some(snd_soc_acpi_intel_sdca_is_device_rt712_vb), sof_tplg_filename: b"sof-lnl-rt713-l2-rt1320-l13.tplg\0".as_ptr() as *const c_char, get_function_tplg_files: Some(sof_sdw_get_tplg_files), ..ZERO },
    ZERO,
];
#[no_mangle]
pub static mut snd_soc_acpi_intel_lnl_sdw_machines: [SndSocAcpiMach; 18] = SND_SOC_ACPI_INTEL_LNL_SDW_MACHINES_ENTRIES;

kernel::export_c_symbol_gpl!(snd_soc_acpi_intel_lnl_machines);
kernel::export_c_symbol_gpl!(snd_soc_acpi_intel_lnl_sdw_machines);

