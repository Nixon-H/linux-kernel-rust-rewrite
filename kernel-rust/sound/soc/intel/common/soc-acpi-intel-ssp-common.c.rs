// SPDX-License-Identifier: GPL-2.0-only
//! Source-level Rust implementation of sound/soc/intel/common/soc-acpi-intel-ssp-common.c.

#![allow(missing_docs)]
#![allow(unsafe_op_in_unsafe_fn)]

use core::ffi::c_void;
use kernel::ffi::{c_char, c_int};

#[repr(C)]
pub struct CodecMap {
    name: *const c_char,
    tplg_suffix: *const c_char,
    acpi_hid: *const c_char,
    codec_type: c_int,
}
unsafe impl Sync for CodecMap {}

#[cfg(CONFIG_ACPI)]
extern "C" {
    fn acpi_dev_present(hid: *const c_char, uid: *const c_char, hrv: c_int) -> bool;
}

static CODECS: [CodecMap; 9] = [
    CodecMap { name: b"CS42L42\0".as_ptr() as *const c_char, tplg_suffix: b"cs42l42\0".as_ptr() as *const c_char, acpi_hid: b"10134242\0".as_ptr() as *const c_char, codec_type: 1 },
    CodecMap { name: b"DA7219\0".as_ptr() as *const c_char, tplg_suffix: b"da7219\0".as_ptr() as *const c_char, acpi_hid: b"DLGS7219\0".as_ptr() as *const c_char, codec_type: 2 },
    CodecMap { name: b"ES8316\0".as_ptr() as *const c_char, tplg_suffix: b"es8336\0".as_ptr() as *const c_char, acpi_hid: b"ESSX8316\0".as_ptr() as *const c_char, codec_type: 3 },
    CodecMap { name: b"ES8326\0".as_ptr() as *const c_char, tplg_suffix: b"es8336\0".as_ptr() as *const c_char, acpi_hid: b"ESSX8326\0".as_ptr() as *const c_char, codec_type: 4 },
    CodecMap { name: b"ES8336\0".as_ptr() as *const c_char, tplg_suffix: b"es8336\0".as_ptr() as *const c_char, acpi_hid: b"ESSX8336\0".as_ptr() as *const c_char, codec_type: 5 },
    CodecMap { name: b"NAU8825\0".as_ptr() as *const c_char, tplg_suffix: b"nau8825\0".as_ptr() as *const c_char, acpi_hid: b"10508825\0".as_ptr() as *const c_char, codec_type: 6 },
    CodecMap { name: b"RT5650\0".as_ptr() as *const c_char, tplg_suffix: b"rt5650\0".as_ptr() as *const c_char, acpi_hid: b"10EC5650\0".as_ptr() as *const c_char, codec_type: 7 },
    CodecMap { name: b"RT5682\0".as_ptr() as *const c_char, tplg_suffix: b"rt5682\0".as_ptr() as *const c_char, acpi_hid: b"10EC5682\0".as_ptr() as *const c_char, codec_type: 8 },
    CodecMap { name: b"RT5682S\0".as_ptr() as *const c_char, tplg_suffix: b"rt5682\0".as_ptr() as *const c_char, acpi_hid: b"RTL5682\0".as_ptr() as *const c_char, codec_type: 9 },
];

static AMPS: [CodecMap; 13] = [
    CodecMap { name: b"CS35L41\0".as_ptr() as *const c_char, tplg_suffix: b"cs35l41\0".as_ptr() as *const c_char, acpi_hid: b"CSC3541\0".as_ptr() as *const c_char, codec_type: 10 },
    CodecMap { name: b"MAX98357A\0".as_ptr() as *const c_char, tplg_suffix: b"max98357a\0".as_ptr() as *const c_char, acpi_hid: b"MX98357A\0".as_ptr() as *const c_char, codec_type: 11 },
    CodecMap { name: b"MAX98360A\0".as_ptr() as *const c_char, tplg_suffix: b"max98360a\0".as_ptr() as *const c_char, acpi_hid: b"MX98360A\0".as_ptr() as *const c_char, codec_type: 12 },
    CodecMap { name: b"MAX98373\0".as_ptr() as *const c_char, tplg_suffix: b"max98373\0".as_ptr() as *const c_char, acpi_hid: b"MX98373\0".as_ptr() as *const c_char, codec_type: 13 },
    CodecMap { name: b"MAX98390\0".as_ptr() as *const c_char, tplg_suffix: b"max98390\0".as_ptr() as *const c_char, acpi_hid: b"MX98390\0".as_ptr() as *const c_char, codec_type: 14 },
    CodecMap { name: b"NAU8318\0".as_ptr() as *const c_char, tplg_suffix: b"nau8318\0".as_ptr() as *const c_char, acpi_hid: b"NVTN2012\0".as_ptr() as *const c_char, codec_type: 15 },
    CodecMap { name: b"RT1011\0".as_ptr() as *const c_char, tplg_suffix: b"rt1011\0".as_ptr() as *const c_char, acpi_hid: b"10EC1011\0".as_ptr() as *const c_char, codec_type: 16 },
    CodecMap { name: b"RT1015\0".as_ptr() as *const c_char, tplg_suffix: b"rt1015\0".as_ptr() as *const c_char, acpi_hid: b"10EC1015\0".as_ptr() as *const c_char, codec_type: 17 },
    CodecMap { name: b"RT1015P\0".as_ptr() as *const c_char, tplg_suffix: b"rt1015\0".as_ptr() as *const c_char, acpi_hid: b"RTL1015\0".as_ptr() as *const c_char, codec_type: 18 },
    CodecMap { name: b"RT1019P\0".as_ptr() as *const c_char, tplg_suffix: b"rt1019\0".as_ptr() as *const c_char, acpi_hid: b"RTL1019\0".as_ptr() as *const c_char, codec_type: 19 },
    CodecMap { name: b"RT1308\0".as_ptr() as *const c_char, tplg_suffix: b"rt1308\0".as_ptr() as *const c_char, acpi_hid: b"10EC1308\0".as_ptr() as *const c_char, codec_type: 20 },
    CodecMap { name: b"TAS2563\0".as_ptr() as *const c_char, tplg_suffix: b"tas2563\0".as_ptr() as *const c_char, acpi_hid: b"TXNW2563\0".as_ptr() as *const c_char, codec_type: 21 },
    CodecMap { name: b"RT5650\0".as_ptr() as *const c_char, tplg_suffix: b"rt5650\0".as_ptr() as *const c_char, acpi_hid: b"10EC5650\0".as_ptr() as *const c_char, codec_type: 7 },
];

#[no_mangle]
pub unsafe extern "C" fn snd_soc_acpi_intel_detect_codec_type(_dev: *mut c_void) -> c_int {
    #[cfg(CONFIG_ACPI)]
    {
        let mut i: usize = 0;
        while i < CODECS.len() {
            if !acpi_dev_present(CODECS[i].acpi_hid, core::ptr::null(), -1) {
                i += 1;
                continue;
            }
            return CODECS[i].codec_type;
        }
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn snd_soc_acpi_intel_detect_amp_type(_dev: *mut c_void) -> c_int {
    #[cfg(CONFIG_ACPI)]
    {
        let mut i: usize = 0;
        while i < AMPS.len() {
            if !acpi_dev_present(AMPS[i].acpi_hid, core::ptr::null(), -1) {
                i += 1;
                continue;
            }
            return AMPS[i].codec_type;
        }
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn snd_soc_acpi_intel_get_codec_name(codec_type: c_int) -> *const c_char {
    let mut i: usize = 0;
    while i < CODECS.len() {
        if CODECS[i].codec_type == codec_type {
            return CODECS[i].name;
        }
        i += 1;
    }
    i = 0;
    while i < AMPS.len() {
        if AMPS[i].codec_type == codec_type {
            return AMPS[i].name;
        }
        i += 1;
    }
    core::ptr::null()
}

#[no_mangle]
pub unsafe extern "C" fn snd_soc_acpi_intel_get_codec_tplg_suffix(codec_type: c_int) -> *const c_char {
    let mut i: usize = 0;
    while i < CODECS.len() {
        if CODECS[i].codec_type == codec_type {
            return CODECS[i].tplg_suffix;
        }
        i += 1;
    }
    core::ptr::null()
}

#[no_mangle]
pub unsafe extern "C" fn snd_soc_acpi_intel_get_amp_tplg_suffix(codec_type: c_int) -> *const c_char {
    let mut i: usize = 0;
    while i < AMPS.len() {
        if AMPS[i].codec_type == codec_type {
            return AMPS[i].tplg_suffix;
        }
        i += 1;
    }
    core::ptr::null()
}

kernel::export_c_symbol_gpl!(snd_soc_acpi_intel_detect_codec_type);
kernel::export_c_symbol_gpl!(snd_soc_acpi_intel_detect_amp_type);
kernel::export_c_symbol_gpl!(snd_soc_acpi_intel_get_codec_name);
kernel::export_c_symbol_gpl!(snd_soc_acpi_intel_get_codec_tplg_suffix);
kernel::export_c_symbol_gpl!(snd_soc_acpi_intel_get_amp_tplg_suffix);
