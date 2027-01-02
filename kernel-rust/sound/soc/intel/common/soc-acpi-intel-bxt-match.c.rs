// SPDX-License-Identifier: GPL-2.0-only
//! Source-level Rust implementation of sound/soc/intel/common/soc-acpi-intel-bxt-match.c.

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
pub struct DmiStrMatch {
    flags: u8,
    substr: [c_char; 79],
}

#[repr(C)]
pub struct DmiSystemId {
    callback: Option<unsafe extern "C" fn(*const DmiSystemId) -> i32>,
    ident: *const c_char,
    matches: [DmiStrMatch; 4],
    driver_data: *mut c_void,
}
unsafe impl Sync for DmiStrMatch {}
unsafe impl Sync for DmiSystemId {}
const _: [(); 0x158] = [(); core::mem::size_of::<DmiSystemId>()];

const ZERO: SndSocAcpiMach = unsafe { core::mem::zeroed() };
const ZERO_MATCH: DmiStrMatch = unsafe { core::mem::zeroed() };
const ZERO_DMI: DmiSystemId = unsafe { core::mem::zeroed() };

const fn acpi_id(s: &[u8]) -> [u8; 16] {
    let mut id = [0u8; 16];
    let mut i = 0;
    while i < s.len() && i < 16 {
        id[i] = s[i];
        i += 1;
    }
    id
}

const fn dmi_match(slot: u8, substr: &'static [u8]) -> DmiStrMatch {
    let mut m = ZERO_MATCH;
    m.flags = slot;
    let mut i = 0;
    while i < substr.len() && i < 79 {
        m.substr[i] = substr[i] as c_char;
        i += 1;
    }
    m
}

extern "C" {
    fn snd_soc_acpi_codec_list(arg: *mut c_void) -> *mut SndSocAcpiMach;
    fn dmi_first_match(list: *const DmiSystemId) -> *const DmiSystemId;
}

static ESSX_83X6: SndSocAcpiCodecs = SndSocAcpiCodecs {
    num_codecs: 3,
    codecs: [acpi_id(b"ESSX8316"), acpi_id(b"ESSX8326"), acpi_id(b"ESSX8336")],
};

static BXT_CODECS: SndSocAcpiCodecs = SndSocAcpiCodecs {
    num_codecs: 1,
    codecs: [acpi_id(b"MX98357A"), [0u8; 16], [0u8; 16]],
};

static APL_TABLE: [DmiSystemId; 2] = [
    DmiSystemId {
        callback: None,
        ident: core::ptr::null(),
        matches: [
            dmi_match(6, b"Intel Corp."),
            dmi_match(14, b"Apollolake RVP1A"),
            ZERO_MATCH,
            ZERO_MATCH,
        ],
        driver_data: core::ptr::null_mut(),
    },
    ZERO_DMI,
];

unsafe extern "C" fn apl_quirk(arg: *mut c_void) -> *mut SndSocAcpiMach {
    let mach = arg as *mut SndSocAcpiMach;
    let dmi_id = dmi_first_match(APL_TABLE.as_ptr());
    if !dmi_id.is_null() {
        let apl_machine_id = (*dmi_id).driver_data as usize;
        if apl_machine_id == 0 {
            return core::ptr::null_mut();
        }
    }
    mach
}

const M0: SndSocAcpiMach = SndSocAcpiMach {
    id: acpi_id(b"INT343A"),
    drv_name: b"bxt_alc298s_i2s\0".as_ptr() as *const c_char,
    fw_filename: b"intel/dsp_fw_bxtn.bin\0".as_ptr() as *const c_char,
    sof_tplg_filename: b"sof-apl-rt298.tplg\0".as_ptr() as *const c_char,
    ..ZERO
};
const M1: SndSocAcpiMach = SndSocAcpiMach {
    id: acpi_id(b"DLGS7219"),
    drv_name: b"bxt_da7219_mx98357a\0".as_ptr() as *const c_char,
    fw_filename: b"intel/dsp_fw_bxtn.bin\0".as_ptr() as *const c_char,
    machine_quirk: Some(snd_soc_acpi_codec_list),
    quirk_data: &BXT_CODECS as *const SndSocAcpiCodecs as *const c_void,
    sof_tplg_filename: b"sof-apl-da7219.tplg\0".as_ptr() as *const c_char,
    ..ZERO
};
const M2: SndSocAcpiMach = SndSocAcpiMach {
    id: acpi_id(b"104C5122"),
    drv_name: b"sof_pcm512x\0".as_ptr() as *const c_char,
    sof_tplg_filename: b"sof-apl-pcm512x.tplg\0".as_ptr() as *const c_char,
    ..ZERO
};
const M3: SndSocAcpiMach = SndSocAcpiMach {
    id: acpi_id(b"1AEC8804"),
    drv_name: b"sof-wm8804\0".as_ptr() as *const c_char,
    sof_tplg_filename: b"sof-apl-wm8804.tplg\0".as_ptr() as *const c_char,
    ..ZERO
};
const M4: SndSocAcpiMach = SndSocAcpiMach {
    id: acpi_id(b"INT34C3"),
    drv_name: b"bxt_tdf8532\0".as_ptr() as *const c_char,
    machine_quirk: Some(apl_quirk),
    sof_tplg_filename: b"sof-apl-tdf8532.tplg\0".as_ptr() as *const c_char,
    ..ZERO
};
const M5: SndSocAcpiMach = SndSocAcpiMach {
    comp_ids: &ESSX_83X6 as *const SndSocAcpiCodecs as *const c_void,
    drv_name: b"sof-essx8336\0".as_ptr() as *const c_char,
    sof_tplg_filename: b"sof-apl-es8336\0".as_ptr() as *const c_char,
    tplg_quirk_mask: 7,
    ..ZERO
};

#[no_mangle]
pub static mut snd_soc_acpi_intel_bxt_machines: [SndSocAcpiMach; 7] = [M0, M1, M2, M3, M4, M5, ZERO];

kernel::export_c_symbol_gpl!(snd_soc_acpi_intel_bxt_machines);
