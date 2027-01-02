// SPDX-License-Identifier: GPL-2.0-only
//! Source-level Rust implementation of sound/soc/intel/common/soc-acpi-intel-cht-match.c.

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

#[cfg(CONFIG_DMI)]
extern "C" {
    fn dmi_check_system(list: *const DmiSystemId) -> i32;
}
#[cfg(not(CONFIG_DMI))]
#[inline]
unsafe fn dmi_check_system(_list: *const DmiSystemId) -> i32 {
    0
}

static mut CHT_MACHINE_ID: u64 = 0;

unsafe extern "C" fn cht_surface_quirk_cb(_id: *const DmiSystemId) -> i32 {
    CHT_MACHINE_ID = 1;
    1
}

static CHT_TABLE: [DmiSystemId; 2] = [
    DmiSystemId {
        callback: Some(cht_surface_quirk_cb),
        ident: core::ptr::null(),
        matches: [
            dmi_match(6, b"Microsoft Corporation"),
            dmi_match(7, b"Surface 3"),
            ZERO_MATCH,
            ZERO_MATCH,
        ],
        driver_data: core::ptr::null_mut(),
    },
    ZERO_DMI,
];

static CHT_SURFACE_MACH: SndSocAcpiMach = SndSocAcpiMach {
    id: acpi_id(b"10EC5640"),
    drv_name: b"cht-bsw-rt5645\0".as_ptr() as *const c_char,
    fw_filename: b"intel/fw_sst_22a8.bin\0".as_ptr() as *const c_char,
    board: b"cht-bsw\0".as_ptr() as *const c_char,
    sof_tplg_filename: b"sof-cht-rt5645.tplg\0".as_ptr() as *const c_char,
    ..ZERO
};

unsafe extern "C" fn cht_quirk(arg: *mut c_void) -> *mut SndSocAcpiMach {
    let mach = arg as *mut SndSocAcpiMach;
    dmi_check_system(CHT_TABLE.as_ptr());
    if CHT_MACHINE_ID == 1 {
        core::ptr::addr_of!(CHT_SURFACE_MACH) as *mut SndSocAcpiMach
    } else {
        mach
    }
}

static CHT_ESS8316_NOT_PRESENT_TABLE: [DmiSystemId; 2] = [
    DmiSystemId {
        callback: None,
        ident: core::ptr::null(),
        matches: [
            dmi_match(6, b"Insyde"),
            dmi_match(7, b"CherryTrail"),
            dmi_match(2, b"M882"),
            ZERO_MATCH,
        ],
        driver_data: core::ptr::null_mut(),
    },
    ZERO_DMI,
];

unsafe extern "C" fn cht_ess8316_quirk(arg: *mut c_void) -> *mut SndSocAcpiMach {
    if dmi_check_system(CHT_ESS8316_NOT_PRESENT_TABLE.as_ptr()) != 0 {
        return core::ptr::null_mut();
    }
    arg as *mut SndSocAcpiMach
}

static LENOVO_YOGA_TAB3_X90: [DmiSystemId; 2] = [
    DmiSystemId {
        callback: None,
        ident: core::ptr::null(),
        matches: [
            dmi_match(6, b"Intel Corporation"),
            dmi_match(8, b"Blade3-10A-001"),
            ZERO_MATCH,
            ZERO_MATCH,
        ],
        driver_data: core::ptr::null_mut(),
    },
    ZERO_DMI,
];

static CHT_LENOVO_YOGA_TAB3_X90_MACH: SndSocAcpiMach = SndSocAcpiMach {
    id: acpi_id(b"10WM5102"),
    drv_name: b"bytcr_wm5102\0".as_ptr() as *const c_char,
    fw_filename: b"intel/fw_sst_22a8.bin\0".as_ptr() as *const c_char,
    board: b"bytcr_wm5102\0".as_ptr() as *const c_char,
    sof_tplg_filename: b"sof-cht-wm5102.tplg\0".as_ptr() as *const c_char,
    ..ZERO
};

unsafe extern "C" fn lenovo_yt3_x90_quirk(_arg: *mut c_void) -> *mut SndSocAcpiMach {
    if dmi_check_system(LENOVO_YOGA_TAB3_X90.as_ptr()) != 0 {
        return core::ptr::addr_of!(CHT_LENOVO_YOGA_TAB3_X90_MACH) as *mut SndSocAcpiMach;
    }
    core::ptr::null_mut()
}

static RT5640_COMP_IDS: SndSocAcpiCodecs = SndSocAcpiCodecs {
    num_codecs: 2,
    codecs: [acpi_id(b"10EC5640"), acpi_id(b"10EC3276"), [0u8; 16]],
};
static RT5670_COMP_IDS: SndSocAcpiCodecs = SndSocAcpiCodecs {
    num_codecs: 2,
    codecs: [acpi_id(b"10EC5670"), acpi_id(b"10EC5672"), [0u8; 16]],
};
static RT5645_COMP_IDS: SndSocAcpiCodecs = SndSocAcpiCodecs {
    num_codecs: 3,
    codecs: [acpi_id(b"10EC5645"), acpi_id(b"10EC5650"), acpi_id(b"10EC3270")],
};
static DA7213_COMP_IDS: SndSocAcpiCodecs = SndSocAcpiCodecs {
    num_codecs: 2,
    codecs: [acpi_id(b"DGLS7212"), acpi_id(b"DGLS7213"), [0u8; 16]],
};

const M0: SndSocAcpiMach = SndSocAcpiMach {
    comp_ids: &RT5670_COMP_IDS as *const SndSocAcpiCodecs as *const c_void,
    drv_name: b"cht-bsw-rt5672\0".as_ptr() as *const c_char,
    fw_filename: b"intel/fw_sst_22a8.bin\0".as_ptr() as *const c_char,
    board: b"cht-bsw\0".as_ptr() as *const c_char,
    sof_tplg_filename: b"sof-cht-rt5670.tplg\0".as_ptr() as *const c_char,
    ..ZERO
};
const M1: SndSocAcpiMach = SndSocAcpiMach {
    comp_ids: &RT5645_COMP_IDS as *const SndSocAcpiCodecs as *const c_void,
    drv_name: b"cht-bsw-rt5645\0".as_ptr() as *const c_char,
    fw_filename: b"intel/fw_sst_22a8.bin\0".as_ptr() as *const c_char,
    board: b"cht-bsw\0".as_ptr() as *const c_char,
    sof_tplg_filename: b"sof-cht-rt5645.tplg\0".as_ptr() as *const c_char,
    ..ZERO
};
const M2: SndSocAcpiMach = SndSocAcpiMach {
    id: acpi_id(b"193C9890"),
    drv_name: b"cht-bsw-max98090\0".as_ptr() as *const c_char,
    fw_filename: b"intel/fw_sst_22a8.bin\0".as_ptr() as *const c_char,
    board: b"cht-bsw\0".as_ptr() as *const c_char,
    sof_tplg_filename: b"sof-cht-max98090.tplg\0".as_ptr() as *const c_char,
    ..ZERO
};
const M3: SndSocAcpiMach = SndSocAcpiMach {
    id: acpi_id(b"10508824"),
    drv_name: b"cht-bsw-nau8824\0".as_ptr() as *const c_char,
    fw_filename: b"intel/fw_sst_22a8.bin\0".as_ptr() as *const c_char,
    board: b"cht-bsw\0".as_ptr() as *const c_char,
    sof_tplg_filename: b"sof-cht-nau8824.tplg\0".as_ptr() as *const c_char,
    ..ZERO
};
const M4: SndSocAcpiMach = SndSocAcpiMach {
    comp_ids: &DA7213_COMP_IDS as *const SndSocAcpiCodecs as *const c_void,
    drv_name: b"bytcht_da7213\0".as_ptr() as *const c_char,
    fw_filename: b"intel/fw_sst_22a8.bin\0".as_ptr() as *const c_char,
    board: b"bytcht_da7213\0".as_ptr() as *const c_char,
    sof_tplg_filename: b"sof-cht-da7213.tplg\0".as_ptr() as *const c_char,
    ..ZERO
};
const M5: SndSocAcpiMach = SndSocAcpiMach {
    id: acpi_id(b"ESSX8316"),
    drv_name: b"bytcht_es8316\0".as_ptr() as *const c_char,
    fw_filename: b"intel/fw_sst_22a8.bin\0".as_ptr() as *const c_char,
    board: b"bytcht_es8316\0".as_ptr() as *const c_char,
    machine_quirk: Some(cht_ess8316_quirk),
    sof_tplg_filename: b"sof-cht-es8316.tplg\0".as_ptr() as *const c_char,
    ..ZERO
};
const M6: SndSocAcpiMach = SndSocAcpiMach {
    comp_ids: &RT5640_COMP_IDS as *const SndSocAcpiCodecs as *const c_void,
    drv_name: b"bytcr_rt5640\0".as_ptr() as *const c_char,
    fw_filename: b"intel/fw_sst_22a8.bin\0".as_ptr() as *const c_char,
    board: b"bytcr_rt5640\0".as_ptr() as *const c_char,
    machine_quirk: Some(cht_quirk),
    sof_tplg_filename: b"sof-cht-rt5640.tplg\0".as_ptr() as *const c_char,
    ..ZERO
};
const M7: SndSocAcpiMach = SndSocAcpiMach {
    id: acpi_id(b"10EC5682"),
    drv_name: b"sof_rt5682\0".as_ptr() as *const c_char,
    sof_tplg_filename: b"sof-cht-rt5682.tplg\0".as_ptr() as *const c_char,
    ..ZERO
};
const M8: SndSocAcpiMach = SndSocAcpiMach {
    id: acpi_id(b"10EC5651"),
    drv_name: b"bytcr_rt5651\0".as_ptr() as *const c_char,
    fw_filename: b"intel/fw_sst_22a8.bin\0".as_ptr() as *const c_char,
    board: b"bytcr_rt5651\0".as_ptr() as *const c_char,
    sof_tplg_filename: b"sof-cht-rt5651.tplg\0".as_ptr() as *const c_char,
    ..ZERO
};
const M9: SndSocAcpiMach = SndSocAcpiMach {
    id: acpi_id(b"14F10720"),
    drv_name: b"bytcht_cx2072x\0".as_ptr() as *const c_char,
    fw_filename: b"intel/fw_sst_22a8.bin\0".as_ptr() as *const c_char,
    board: b"bytcht_cx2072x\0".as_ptr() as *const c_char,
    sof_tplg_filename: b"sof-cht-cx2072x.tplg\0".as_ptr() as *const c_char,
    ..ZERO
};
const M10: SndSocAcpiMach = SndSocAcpiMach {
    id: acpi_id(b"104C5122"),
    drv_name: b"sof_pcm512x\0".as_ptr() as *const c_char,
    sof_tplg_filename: b"sof-cht-src-50khz-pcm512x.tplg\0".as_ptr() as *const c_char,
    ..ZERO
};
const M11: SndSocAcpiMach = SndSocAcpiMach {
    id: acpi_id(b"808622A8"),
    machine_quirk: Some(lenovo_yt3_x90_quirk),
    ..ZERO
};
#[cfg(CONFIG_SND_SOC_INTEL_BYT_CHT_NOCODEC_MACH)]
const M12: SndSocAcpiMach = SndSocAcpiMach {
    id: acpi_id(b"808622A8"),
    drv_name: b"bytcht_nocodec\0".as_ptr() as *const c_char,
    fw_filename: b"intel/fw_sst_22a8.bin\0".as_ptr() as *const c_char,
    board: b"bytcht_nocodec\0".as_ptr() as *const c_char,
    ..ZERO
};

#[cfg(CONFIG_SND_SOC_INTEL_BYT_CHT_NOCODEC_MACH)]
#[no_mangle]
pub static mut snd_soc_acpi_intel_cherrytrail_machines: [SndSocAcpiMach; 14] =
    [M0, M1, M2, M3, M4, M5, M6, M7, M8, M9, M10, M11, M12, ZERO];
#[cfg(not(CONFIG_SND_SOC_INTEL_BYT_CHT_NOCODEC_MACH))]
#[no_mangle]
pub static mut snd_soc_acpi_intel_cherrytrail_machines: [SndSocAcpiMach; 13] =
    [M0, M1, M2, M3, M4, M5, M6, M7, M8, M9, M10, M11, ZERO];

kernel::export_c_symbol_gpl!(snd_soc_acpi_intel_cherrytrail_machines);
