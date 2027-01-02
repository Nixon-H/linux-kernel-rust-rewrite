// SPDX-License-Identifier: GPL-2.0-only
//! Source-level Rust implementation of sound/soc/intel/common/soc-acpi-intel-sdw-mockup-match.c.

#![allow(missing_docs)]
#![allow(unsafe_op_in_unsafe_fn)]

use core::ffi::c_char;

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

const SINGLE_ENDPOINT: SndSocAcpiEndpoint = SndSocAcpiEndpoint {
    num: 0, aggregated: 0, group_position: 0, group_id: 0,
};
const L_ENDPOINT: SndSocAcpiEndpoint = SndSocAcpiEndpoint {
    num: 0, aggregated: 1, group_position: 0, group_id: 1,
};
const R_ENDPOINT: SndSocAcpiEndpoint = SndSocAcpiEndpoint {
    num: 0, aggregated: 1, group_position: 1, group_id: 1,
};

static JACK_AMP_G1_DMIC_ENDPOINTS: [SndSocAcpiEndpoint; 3] = [
    SndSocAcpiEndpoint { num: 0, aggregated: 0, group_position: 0, group_id: 0 },
    SndSocAcpiEndpoint { num: 1, aggregated: 1, group_position: 0, group_id: 1 },
    SndSocAcpiEndpoint { num: 2, aggregated: 0, group_position: 0, group_id: 0 },
];

static HEADSET_0_ADR: [SndSocAcpiAdrDevice; 1] = [SndSocAcpiAdrDevice {
    adr: 0x0000000105AA5500, num_endpoints: 1, endpoints: &SINGLE_ENDPOINT,
    name_prefix: b"sdw_mockup_headset0\0".as_ptr() as *const c_char,
}];
static HEADSET_1_ADR: [SndSocAcpiAdrDevice; 1] = [SndSocAcpiAdrDevice {
    adr: 0x0001000105AA5500, num_endpoints: 1, endpoints: &SINGLE_ENDPOINT,
    name_prefix: b"sdw_mockup_headset1\0".as_ptr() as *const c_char,
}];
static AMP_1_ADR: [SndSocAcpiAdrDevice; 1] = [SndSocAcpiAdrDevice {
    adr: 0x000100010555AA00, num_endpoints: 1, endpoints: &SINGLE_ENDPOINT,
    name_prefix: b"sdw_mockup_amp1\0".as_ptr() as *const c_char,
}];
static AMP_2_ADR: [SndSocAcpiAdrDevice; 1] = [SndSocAcpiAdrDevice {
    adr: 0x000200010555AA00, num_endpoints: 1, endpoints: &SINGLE_ENDPOINT,
    name_prefix: b"sdw_mockup_amp2\0".as_ptr() as *const c_char,
}];
static MIC_0_ADR: [SndSocAcpiAdrDevice; 1] = [SndSocAcpiAdrDevice {
    adr: 0x0000000105555500, num_endpoints: 1, endpoints: &SINGLE_ENDPOINT,
    name_prefix: b"sdw_mockup_mic0\0".as_ptr() as *const c_char,
}];
static MIC_3_ADR: [SndSocAcpiAdrDevice; 1] = [SndSocAcpiAdrDevice {
    adr: 0x0003000105555500, num_endpoints: 1, endpoints: &SINGLE_ENDPOINT,
    name_prefix: b"sdw_mockup_mic3\0".as_ptr() as *const c_char,
}];
static AMP_1_GROUP1_ADR: [SndSocAcpiAdrDevice; 1] = [SndSocAcpiAdrDevice {
    adr: 0x000100010555AA00, num_endpoints: 1, endpoints: &L_ENDPOINT,
    name_prefix: b"sdw_mockup_amp1_l\0".as_ptr() as *const c_char,
}];
static AMP_2_GROUP1_ADR: [SndSocAcpiAdrDevice; 1] = [SndSocAcpiAdrDevice {
    adr: 0x000200010555AA00, num_endpoints: 1, endpoints: &R_ENDPOINT,
    name_prefix: b"sdw_mockup_amp2_r\0".as_ptr() as *const c_char,
}];
static MULTI_FUNCTION_ADR: [SndSocAcpiAdrDevice; 1] = [SndSocAcpiAdrDevice {
    adr: 0x0000000105AAAA01, num_endpoints: 3,
    endpoints: JACK_AMP_G1_DMIC_ENDPOINTS.as_ptr(),
    name_prefix: b"sdw_mockup_mmulti-function\0".as_ptr() as *const c_char,
}];

#[no_mangle]
pub static sdw_mockup_headset_1amp_mic: [SndSocAcpiLinkAdr; 4] = [
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: HEADSET_0_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 2, num_adr: 1, adr_d: AMP_1_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 8, num_adr: 1, adr_d: MIC_3_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 0, num_adr: 0, adr_d: core::ptr::null() },
];

#[no_mangle]
pub static sdw_mockup_headset_2amps_mic: [SndSocAcpiLinkAdr; 5] = [
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: HEADSET_0_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 2, num_adr: 1, adr_d: AMP_1_GROUP1_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 4, num_adr: 1, adr_d: AMP_2_GROUP1_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 8, num_adr: 1, adr_d: MIC_3_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 0, num_adr: 0, adr_d: core::ptr::null() },
];

#[no_mangle]
pub static sdw_mockup_mic_headset_1amp: [SndSocAcpiLinkAdr; 4] = [
    SndSocAcpiLinkAdr { mask: 2, num_adr: 1, adr_d: HEADSET_1_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 4, num_adr: 1, adr_d: AMP_2_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: MIC_0_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 0, num_adr: 0, adr_d: core::ptr::null() },
];

#[no_mangle]
pub static sdw_mockup_multi_func: [SndSocAcpiLinkAdr; 2] = [
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: MULTI_FUNCTION_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 0, num_adr: 0, adr_d: core::ptr::null() },
];
