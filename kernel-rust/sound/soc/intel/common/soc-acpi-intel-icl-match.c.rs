// SPDX-License-Identifier: GPL-2.0-only
//! Source-level Rust implementation of sound/soc/intel/common/soc-acpi-intel-icl-match.c.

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

const fn acpi_id(s: &[u8]) -> [u8; 16] {
    let mut id = [0u8; 16];
    let mut i = 0;
    while i < s.len() && i < 16 {
        id[i] = s[i];
        i += 1;
    }
    id
}

static ESSX_83X6: SndSocAcpiCodecs = SndSocAcpiCodecs {
    num_codecs: 3,
    codecs: [acpi_id(b"ESSX8316"), acpi_id(b"ESSX8326"), acpi_id(b"ESSX8336")],
};

const M0: SndSocAcpiMach = SndSocAcpiMach {
    id: acpi_id(b"INT34C2"),
    drv_name: b"icl_rt274\0".as_ptr() as *const c_char,
    fw_filename: b"intel/dsp_fw_icl.bin\0".as_ptr() as *const c_char,
    sof_tplg_filename: b"sof-icl-rt274.tplg\0".as_ptr() as *const c_char,
    ..ZERO
};

const M1: SndSocAcpiMach = SndSocAcpiMach {
    id: acpi_id(b"10EC5682"),
    drv_name: b"icl_rt5682_def\0".as_ptr() as *const c_char,
    sof_tplg_filename: b"sof-icl-rt5682.tplg\0".as_ptr() as *const c_char,
    ..ZERO
};

const M2: SndSocAcpiMach = SndSocAcpiMach {
    comp_ids: &ESSX_83X6 as *const SndSocAcpiCodecs as *const c_void,
    drv_name: b"sof-essx8336\0".as_ptr() as *const c_char,
    sof_tplg_filename: b"sof-icl-es8336\0".as_ptr() as *const c_char,
    tplg_quirk_mask: 7,
    ..ZERO
};

#[no_mangle]
pub static mut snd_soc_acpi_intel_icl_machines: [SndSocAcpiMach; 4] = [M0, M1, M2, ZERO];

const SINGLE_ENDPOINT: SndSocAcpiEndpoint = SndSocAcpiEndpoint {
    num: 0, aggregated: 0, group_position: 0, group_id: 0,
};
const SPK_L_ENDPOINT: SndSocAcpiEndpoint = SndSocAcpiEndpoint {
    num: 0, aggregated: 1, group_position: 0, group_id: 1,
};
const SPK_R_ENDPOINT: SndSocAcpiEndpoint = SndSocAcpiEndpoint {
    num: 0, aggregated: 1, group_position: 1, group_id: 1,
};

static RT700_0_ADR: [SndSocAcpiAdrDevice; 1] = [SndSocAcpiAdrDevice {
    adr: 0x000010025D070000, num_endpoints: 1,
    endpoints: &SINGLE_ENDPOINT,
    name_prefix: b"rt700\0".as_ptr() as *const c_char,
}];
static ICL_RVP: [SndSocAcpiLinkAdr; 2] = [
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: RT700_0_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 0, num_adr: 0, adr_d: core::ptr::null() },
];

static RT711_0_ADR: [SndSocAcpiAdrDevice; 1] = [SndSocAcpiAdrDevice {
    adr: 0x000020025D071100, num_endpoints: 1,
    endpoints: &SINGLE_ENDPOINT,
    name_prefix: b"rt711\0".as_ptr() as *const c_char,
}];
static RT1308_1_ADR: [SndSocAcpiAdrDevice; 1] = [SndSocAcpiAdrDevice {
    adr: 0x000120025D130800, num_endpoints: 1,
    endpoints: &SINGLE_ENDPOINT,
    name_prefix: b"rt1308-1\0".as_ptr() as *const c_char,
}];
static RT1308_1_GROUP1_ADR: [SndSocAcpiAdrDevice; 1] = [SndSocAcpiAdrDevice {
    adr: 0x000120025D130800, num_endpoints: 1,
    endpoints: &SPK_L_ENDPOINT,
    name_prefix: b"rt1308-1\0".as_ptr() as *const c_char,
}];
static RT1308_2_GROUP1_ADR: [SndSocAcpiAdrDevice; 1] = [SndSocAcpiAdrDevice {
    adr: 0x000220025D130800, num_endpoints: 1,
    endpoints: &SPK_R_ENDPOINT,
    name_prefix: b"rt1308-2\0".as_ptr() as *const c_char,
}];
static RT715_3_ADR: [SndSocAcpiAdrDevice; 1] = [SndSocAcpiAdrDevice {
    adr: 0x000320025D071500, num_endpoints: 1,
    endpoints: &SINGLE_ENDPOINT,
    name_prefix: b"rt715\0".as_ptr() as *const c_char,
}];

static ICL_3_IN_1_DEFAULT: [SndSocAcpiLinkAdr; 5] = [
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: RT711_0_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 2, num_adr: 1, adr_d: RT1308_1_GROUP1_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 4, num_adr: 1, adr_d: RT1308_2_GROUP1_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 8, num_adr: 1, adr_d: RT715_3_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 0, num_adr: 0, adr_d: core::ptr::null() },
];

static ICL_3_IN_1_MONO_AMP: [SndSocAcpiLinkAdr; 4] = [
    SndSocAcpiLinkAdr { mask: 1, num_adr: 1, adr_d: RT711_0_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 2, num_adr: 1, adr_d: RT1308_1_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 8, num_adr: 1, adr_d: RT715_3_ADR.as_ptr() },
    SndSocAcpiLinkAdr { mask: 0, num_adr: 0, adr_d: core::ptr::null() },
];

const SDW0: SndSocAcpiMach = SndSocAcpiMach {
    link_mask: 0xf,
    links: ICL_3_IN_1_DEFAULT.as_ptr() as *const c_void,
    drv_name: b"sof_sdw\0".as_ptr() as *const c_char,
    sof_tplg_filename: b"sof-icl-rt711-rt1308-rt715.tplg\0".as_ptr() as *const c_char,
    ..ZERO
};
const SDW1: SndSocAcpiMach = SndSocAcpiMach {
    link_mask: 0xb,
    links: ICL_3_IN_1_MONO_AMP.as_ptr() as *const c_void,
    drv_name: b"sof_sdw\0".as_ptr() as *const c_char,
    sof_tplg_filename: b"sof-icl-rt711-rt1308-rt715-mono.tplg\0".as_ptr() as *const c_char,
    ..ZERO
};
const SDW2: SndSocAcpiMach = SndSocAcpiMach {
    link_mask: 1,
    links: ICL_RVP.as_ptr() as *const c_void,
    drv_name: b"sof_sdw\0".as_ptr() as *const c_char,
    sof_tplg_filename: b"sof-icl-rt700.tplg\0".as_ptr() as *const c_char,
    ..ZERO
};

#[no_mangle]
pub static mut snd_soc_acpi_intel_icl_sdw_machines: [SndSocAcpiMach; 4] =
    [SDW0, SDW1, SDW2, ZERO];

kernel::export_c_symbol_gpl!(snd_soc_acpi_intel_icl_machines);
kernel::export_c_symbol_gpl!(snd_soc_acpi_intel_icl_sdw_machines);
