// SPDX-License-Identifier: GPL-2.0-only
//! Source-level Rust implementation of sound/soc/intel/common/soc-acpi-intel-byt-match.c.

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
unsafe impl Sync for SndSocAcpiMach {}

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

const fn dmi_match(flags: u8, substr: &'static [u8]) -> DmiStrMatch {
    let mut m = ZERO_MATCH;
    m.flags = flags;
    let mut i = 0;
    while i < substr.len() && i < 79 {
        m.substr[i] = substr[i] as c_char;
        i += 1;
    }
    m
}

static mut BYT_MACHINE_ID: u32 = 0;

unsafe extern "C" fn byt_rt5672_quirk_cb(_id: *const DmiSystemId) -> i32 {
    BYT_MACHINE_ID = 1;
    1
}

unsafe extern "C" fn byt_pov_p1006w_quirk_cb(_id: *const DmiSystemId) -> i32 {
    BYT_MACHINE_ID = 2;
    1
}

static BYT_TABLE: [DmiSystemId; 8] = [
    DmiSystemId {
        callback: Some(byt_rt5672_quirk_cb),
        ident: core::ptr::null(),
        matches: [dmi_match(6, b"LENOVO"), dmi_match(8, b"ThinkPad 8"), ZERO_MATCH, ZERO_MATCH],
        driver_data: core::ptr::null_mut(),
    },
    DmiSystemId {
        callback: Some(byt_rt5672_quirk_cb),
        ident: core::ptr::null(),
        matches: [dmi_match(6, b"LENOVO"), dmi_match(8, b"ThinkPad 10"), ZERO_MATCH, ZERO_MATCH],
        driver_data: core::ptr::null_mut(),
    },
    DmiSystemId {
        callback: Some(byt_rt5672_quirk_cb),
        ident: core::ptr::null(),
        matches: [dmi_match(6, b"LENOVO"), dmi_match(8, b"ThinkPad Tablet B"), ZERO_MATCH, ZERO_MATCH],
        driver_data: core::ptr::null_mut(),
    },
    DmiSystemId {
        callback: Some(byt_rt5672_quirk_cb),
        ident: core::ptr::null(),
        matches: [dmi_match(6, b"LENOVO"), dmi_match(8, b"Lenovo Miix 2 10"), ZERO_MATCH, ZERO_MATCH],
        driver_data: core::ptr::null_mut(),
    },
    DmiSystemId {
        callback: Some(byt_pov_p1006w_quirk_cb),
        ident: core::ptr::null(),
        matches: [
            dmi_match(6 | 0x80, b"Insyde"),
            dmi_match(7 | 0x80, b"BayTrail"),
            dmi_match(13 | 0x80, b"105B"),
            dmi_match(14 | 0x80, b"0E57"),
        ],
        driver_data: core::ptr::null_mut(),
    },
    DmiSystemId {
        callback: Some(byt_rt5672_quirk_cb),
        ident: core::ptr::null(),
        matches: [dmi_match(6, b"AEGEX"), dmi_match(8, b"RU2"), ZERO_MATCH, ZERO_MATCH],
        driver_data: core::ptr::null_mut(),
    },
    DmiSystemId {
        callback: Some(byt_rt5672_quirk_cb),
        ident: core::ptr::null(),
        matches: [dmi_match(6, b"Dell Inc."), dmi_match(7, b"Venue 10 Pro 5055"), ZERO_MATCH, ZERO_MATCH],
        driver_data: core::ptr::null_mut(),
    },
    ZERO_DMI,
];

#[cfg(CONFIG_DMI)]
extern "C" {
    fn dmi_check_system(list: *const DmiSystemId) -> i32;
}
#[cfg(not(CONFIG_DMI))]
#[inline]
unsafe fn dmi_check_system(_list: *const DmiSystemId) -> i32 {
    0
}

static BYT_RT5672_MACH: SndSocAcpiMach = SndSocAcpiMach {
    id: acpi_id(b"10EC5640"),
    drv_name: b"cht-bsw-rt5672\0".as_ptr() as *const c_char,
    fw_filename: b"intel/fw_sst_0f28.bin\0".as_ptr() as *const c_char,
    board: b"cht-bsw\0".as_ptr() as *const c_char,
    sof_tplg_filename: b"sof-byt-rt5670.tplg\0".as_ptr() as *const c_char,
    ..ZERO
};

static BYT_POV_P1006W_MACH: SndSocAcpiMach = SndSocAcpiMach {
    id: acpi_id(b"10EC5640"),
    drv_name: b"bytcr_rt5651\0".as_ptr() as *const c_char,
    fw_filename: b"intel/fw_sst_0f28.bin\0".as_ptr() as *const c_char,
    board: b"bytcr_rt5651\0".as_ptr() as *const c_char,
    sof_tplg_filename: b"sof-byt-rt5651.tplg\0".as_ptr() as *const c_char,
    ..ZERO
};

unsafe extern "C" fn byt_quirk(arg: *mut c_void) -> *mut SndSocAcpiMach {
    let mach = arg as *mut SndSocAcpiMach;
    dmi_check_system(BYT_TABLE.as_ptr());
    match BYT_MACHINE_ID {
        1 => core::ptr::addr_of!(BYT_RT5672_MACH) as *mut SndSocAcpiMach,
        2 => core::ptr::addr_of!(BYT_POV_P1006W_MACH) as *mut SndSocAcpiMach,
        _ => mach,
    }
}

static RT5640_COMP_IDS: SndSocAcpiCodecs = SndSocAcpiCodecs {
    num_codecs: 3,
    codecs: [acpi_id(b"10EC5640"), acpi_id(b"10EC5642"), acpi_id(b"INTCCFFD")],
};
static WM5102_COMP_IDS: SndSocAcpiCodecs = SndSocAcpiCodecs {
    num_codecs: 3,
    codecs: [acpi_id(b"10WM5102"), acpi_id(b"WM510204"), acpi_id(b"WM510205")],
};
static DA7213_COMP_IDS: SndSocAcpiCodecs = SndSocAcpiCodecs {
    num_codecs: 2,
    codecs: [acpi_id(b"DGLS7212"), acpi_id(b"DGLS7213"), [0u8; 16]],
};
static RT5645_COMP_IDS: SndSocAcpiCodecs = SndSocAcpiCodecs {
    num_codecs: 2,
    codecs: [acpi_id(b"10EC5645"), acpi_id(b"10EC5648"), [0u8; 16]],
};

const M0: SndSocAcpiMach = SndSocAcpiMach {
    comp_ids: &RT5640_COMP_IDS as *const SndSocAcpiCodecs as *const c_void,
    drv_name: b"bytcr_rt5640\0".as_ptr() as *const c_char,
    fw_filename: b"intel/fw_sst_0f28.bin\0".as_ptr() as *const c_char,
    board: b"bytcr_rt5640\0".as_ptr() as *const c_char,
    machine_quirk: Some(byt_quirk),
    sof_tplg_filename: b"sof-byt-rt5640.tplg\0".as_ptr() as *const c_char,
    ..ZERO
};
const M1: SndSocAcpiMach = SndSocAcpiMach {
    id: acpi_id(b"10EC5651"),
    drv_name: b"bytcr_rt5651\0".as_ptr() as *const c_char,
    fw_filename: b"intel/fw_sst_0f28.bin\0".as_ptr() as *const c_char,
    board: b"bytcr_rt5651\0".as_ptr() as *const c_char,
    sof_tplg_filename: b"sof-byt-rt5651.tplg\0".as_ptr() as *const c_char,
    ..ZERO
};
const M2: SndSocAcpiMach = SndSocAcpiMach {
    comp_ids: &WM5102_COMP_IDS as *const SndSocAcpiCodecs as *const c_void,
    drv_name: b"bytcr_wm5102\0".as_ptr() as *const c_char,
    fw_filename: b"intel/fw_sst_0f28.bin\0".as_ptr() as *const c_char,
    board: b"bytcr_wm5102\0".as_ptr() as *const c_char,
    sof_tplg_filename: b"sof-byt-wm5102.tplg\0".as_ptr() as *const c_char,
    ..ZERO
};
const M3: SndSocAcpiMach = SndSocAcpiMach {
    comp_ids: &DA7213_COMP_IDS as *const SndSocAcpiCodecs as *const c_void,
    drv_name: b"bytcht_da7213\0".as_ptr() as *const c_char,
    fw_filename: b"intel/fw_sst_0f28.bin\0".as_ptr() as *const c_char,
    board: b"bytcht_da7213\0".as_ptr() as *const c_char,
    sof_tplg_filename: b"sof-byt-da7213.tplg\0".as_ptr() as *const c_char,
    ..ZERO
};
const M4: SndSocAcpiMach = SndSocAcpiMach {
    id: acpi_id(b"ESSX8316"),
    drv_name: b"bytcht_es8316\0".as_ptr() as *const c_char,
    fw_filename: b"intel/fw_sst_0f28.bin\0".as_ptr() as *const c_char,
    board: b"bytcht_es8316\0".as_ptr() as *const c_char,
    sof_tplg_filename: b"sof-byt-es8316.tplg\0".as_ptr() as *const c_char,
    ..ZERO
};
const M5: SndSocAcpiMach = SndSocAcpiMach {
    id: acpi_id(b"10EC5682"),
    drv_name: b"sof_rt5682\0".as_ptr() as *const c_char,
    sof_tplg_filename: b"sof-byt-rt5682.tplg\0".as_ptr() as *const c_char,
    ..ZERO
};
const M6: SndSocAcpiMach = SndSocAcpiMach {
    comp_ids: &RT5645_COMP_IDS as *const SndSocAcpiCodecs as *const c_void,
    drv_name: b"cht-bsw-rt5645\0".as_ptr() as *const c_char,
    fw_filename: b"intel/fw_sst_0f28.bin\0".as_ptr() as *const c_char,
    board: b"cht-bsw\0".as_ptr() as *const c_char,
    sof_tplg_filename: b"sof-byt-rt5645.tplg\0".as_ptr() as *const c_char,
    ..ZERO
};
const M7: SndSocAcpiMach = SndSocAcpiMach {
    id: acpi_id(b"193C9890"),
    drv_name: b"cht-bsw-max98090\0".as_ptr() as *const c_char,
    fw_filename: b"intel/fw_sst_0f28.bin\0".as_ptr() as *const c_char,
    board: b"cht-bsw\0".as_ptr() as *const c_char,
    sof_tplg_filename: b"sof-byt-max98090.tplg\0".as_ptr() as *const c_char,
    ..ZERO
};
const M8: SndSocAcpiMach = SndSocAcpiMach {
    id: acpi_id(b"14F10720"),
    drv_name: b"bytcht_cx2072x\0".as_ptr() as *const c_char,
    fw_filename: b"intel/fw_sst_0f28.bin\0".as_ptr() as *const c_char,
    board: b"bytcht_cx2072x\0".as_ptr() as *const c_char,
    sof_tplg_filename: b"sof-byt-cx2072x.tplg\0".as_ptr() as *const c_char,
    ..ZERO
};
#[cfg(CONFIG_SND_SOC_INTEL_BYT_CHT_NOCODEC_MACH)]
const M9: SndSocAcpiMach = SndSocAcpiMach {
    id: acpi_id(b"80860F28"),
    drv_name: b"bytcht_nocodec\0".as_ptr() as *const c_char,
    fw_filename: b"intel/fw_sst_0f28.bin\0".as_ptr() as *const c_char,
    board: b"bytcht_nocodec\0".as_ptr() as *const c_char,
    ..ZERO
};

#[cfg(CONFIG_SND_SOC_INTEL_BYT_CHT_NOCODEC_MACH)]
#[no_mangle]
pub static mut snd_soc_acpi_intel_baytrail_machines: [SndSocAcpiMach; 11] =
    [M0, M1, M2, M3, M4, M5, M6, M7, M8, M9, ZERO];
#[cfg(not(CONFIG_SND_SOC_INTEL_BYT_CHT_NOCODEC_MACH))]
#[no_mangle]
pub static mut snd_soc_acpi_intel_baytrail_machines: [SndSocAcpiMach; 10] =
    [M0, M1, M2, M3, M4, M5, M6, M7, M8, ZERO];

kernel::export_c_symbol_gpl!(snd_soc_acpi_intel_baytrail_machines);
