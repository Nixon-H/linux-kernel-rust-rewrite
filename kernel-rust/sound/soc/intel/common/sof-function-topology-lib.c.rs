// SPDX-License-Identifier: (GPL-2.0-only OR BSD-3-Clause)
//! Source-level Rust implementation of sound/soc/intel/common/sof-function-topology-lib.c.

#![allow(missing_docs)]
#![allow(unsafe_op_in_unsafe_fn)]

use core::ffi::{c_char, c_int, c_void};
use kernel::ffi::c_uint;

const SOF_INTEL_PLATFORM_NAME_MAX: usize = 4;
const GFP_KERNEL: c_uint = 0xcc0;
const EINVAL: c_int = -22;
const ENOMEM: c_int = -12;

#[repr(C)]
pub struct SndSocDevice {
    _pad: [u8; 0x70],
    platform_data: *mut c_void,
}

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

#[repr(C)]
pub struct SndSocDaiLink {
    name: *const c_char,
    stream_name: *const c_char,
    cpus: *mut c_void,
    num_cpus: c_uint,
    _pad0: c_uint,
    codecs: *mut c_void,
    num_codecs: c_uint,
    _pad1: c_uint,
    ch_maps: *mut c_void,
    platforms: *mut c_void,
    num_platforms: c_uint,
    id: c_int,
    c2c_params: *const c_void,
    num_c2c_params: c_uint,
    dai_fmt: c_uint,
    trigger: [c_int; 2],
    init: *mut c_void,
    exit: *mut c_void,
    be_hw_params_fixup: *mut c_void,
    ops: *const c_void,
    compr_ops: *const c_void,
    trigger_start: u32,
    trigger_stop: u32,
    flags: u32,
    _pad2: u32,
}
const _: [(); 0x98] = [(); core::mem::size_of::<SndSocDaiLink>()];

#[repr(C)]
pub struct SndSocCard {
    name: *const c_char,
    long_name: *const c_char,
    driver_name: *const c_char,
    components: *const c_char,
    topology_shortname: *mut c_char,
    dev: *mut SndSocDevice,
    snd_card: *mut c_void,
    owner: *mut c_void,
    mutex: [u8; 24],
    dapm_mutex: [u8; 24],
    pcm_mutex: [u8; 24],
    probe: *mut c_void,
    late_probe: *mut c_void,
    fixup_controls: *mut c_void,
    remove: *mut c_void,
    suspend_pre: *mut c_void,
    suspend_post: *mut c_void,
    resume_pre: *mut c_void,
    resume_post: *mut c_void,
    set_bias_level: *mut c_void,
    set_bias_level_post: *mut c_void,
    add_dai_link: *mut c_void,
    remove_dai_link: *mut c_void,
    dai_link: *mut SndSocDaiLink,
    num_links: c_int,
}
const _: [(); 0x28] = [(); core::mem::offset_of!(SndSocCard, dev)];
const _: [(); 0xe8] = [(); core::mem::offset_of!(SndSocCard, dai_link)];
const _: [(); 0xf0] = [(); core::mem::offset_of!(SndSocCard, num_links)];

#[cfg(CONFIG_FW_LOADER)]
#[repr(C)]
struct Firmware {
    _private: [u8; 0],
}

extern "C" {
    fn _dev_err(dev: *mut c_void, fmt: *const c_char, ...);
    fn _dev_warn(dev: *mut c_void, fmt: *const c_char, ...);
    fn devm_kasprintf(dev: *mut c_void, gfp: c_uint, fmt: *const c_char, ...) -> *mut c_char;
    fn sscanf(s: *const c_char, fmt: *const c_char, ...) -> c_int;
    fn strstr(haystack: *const c_char, needle: *const c_char) -> *mut c_char;
    #[cfg(CONFIG_FW_LOADER)]
    fn firmware_request_nowarn(fw: *mut *const Firmware, name: *const c_char, dev: *mut c_void) -> c_int;
    #[cfg(CONFIG_FW_LOADER)]
    fn release_firmware(fw: *const Firmware);
}

#[no_mangle]
pub unsafe extern "C" fn sof_sdw_get_tplg_files(
    card: *mut SndSocCard,
    mach: *const SndSocAcpiMach,
    prefix: *const c_char,
    tplg_files: *mut *mut *mut c_char,
    best_effort: bool,
) -> c_int {
    let card_mach = (*((*card).dev)).platform_data as *mut SndSocAcpiMach;
    let dmic_num = (*card_mach).mach_params.dmic_num;
    let mut platform = [0u8; SOF_INTEL_PLATFORM_NAME_MAX];
    let mut tplg_mask: u64 = 0;
    let mut tplg_num: c_int = 0;
    let ret = sscanf(
        (*mach).sof_tplg_filename,
        b"sof-%3s-*.tplg\0".as_ptr() as *const c_char,
        platform.as_mut_ptr() as *mut c_char,
    );
    if ret != 1 {
        _dev_err(
            (*card).dev as *mut c_void,
            b"Invalid platform name %s of tplg %s\n\0".as_ptr() as *const c_char,
            platform.as_ptr() as *const c_char,
            (*mach).sof_tplg_filename,
        );
        return EINVAL;
    }

    let mut i: c_int = 0;
    while i < (*card).num_links {
        let link = (*card).dai_link.add(i as usize);
        let name = (*link).name;
        let tplg_dev: c_int;
        let tplg_dev_name: *mut c_char;

        if !strstr(name, b"SimpleJack\0".as_ptr() as *const c_char).is_null() {
            tplg_dev = 0;
            tplg_dev_name = b"sdca-jack\0".as_ptr() as *mut c_char;
        } else if !strstr(name, b"SmartAmp\0".as_ptr() as *const c_char).is_null() {
            tplg_dev = 1;
            tplg_dev_name = devm_kasprintf(
                (*card).dev as *mut c_void,
                GFP_KERNEL,
                b"sdca-%damp\0".as_ptr() as *const c_char,
                (*link).num_cpus,
            );
            if tplg_dev_name.is_null() {
                return ENOMEM;
            }
        } else if !strstr(name, b"SmartMic\0".as_ptr() as *const c_char).is_null() {
            tplg_dev = 2;
            tplg_dev_name = b"sdca-mic\0".as_ptr() as *mut c_char;
        } else if !strstr(name, b"dmic\0".as_ptr() as *const c_char).is_null() {
            tplg_dev_name = match dmic_num {
                2 => b"dmic-2ch\0".as_ptr() as *mut c_char,
                4 => b"dmic-4ch\0".as_ptr() as *mut c_char,
                _ => {
                    _dev_warn(
                        (*card).dev as *mut c_void,
                        b"unsupported number of dmics: %d\n\0".as_ptr() as *const c_char,
                        dmic_num,
                    );
                    i = i.wrapping_add(1);
                    continue;
                }
            };
            tplg_dev = 3;
        } else if !strstr(name, b"iDisp\0".as_ptr() as *const c_char).is_null() {
            tplg_dev = 4;
            tplg_dev_name = b"hdmi-pcm5\0".as_ptr() as *mut c_char;
        } else if !strstr(name, b"Loopback_Virtual\0".as_ptr() as *const c_char).is_null() {
            tplg_dev = 5;
            tplg_mask |= 1u64 << tplg_dev;
            i = i.wrapping_add(1);
            continue;
        } else {
            if best_effort {
                i = i.wrapping_add(1);
                continue;
            }
            return 0;
        }

        if (tplg_mask & (1u64 << tplg_dev)) != 0 {
            i = i.wrapping_add(1);
            continue;
        }
        tplg_mask |= 1u64 << tplg_dev;

        let fname = if tplg_dev == 3 {
            devm_kasprintf(
                (*card).dev as *mut c_void,
                GFP_KERNEL,
                b"%s/sof-%s-%s-id%d.tplg\0".as_ptr() as *const c_char,
                prefix,
                platform.as_ptr() as *const c_char,
                tplg_dev_name,
                (*link).id,
            )
        } else {
            devm_kasprintf(
                (*card).dev as *mut c_void,
                GFP_KERNEL,
                b"%s/sof-%s-id%d.tplg\0".as_ptr() as *const c_char,
                prefix,
                tplg_dev_name,
                (*link).id,
            )
        };
        let arr = *tplg_files;
        *arr.add(tplg_num as usize) = fname;
        if fname.is_null() {
            return ENOMEM;
        }
        tplg_num = tplg_num.wrapping_add(1);
        i = i.wrapping_add(1);
    }

    #[cfg(CONFIG_FW_LOADER)]
    {
        let mut j: c_int = 0;
        while j < tplg_num {
            let mut fw: *const Firmware = core::ptr::null();
            let fname = *(*tplg_files).add(j as usize) as *const c_char;
            let ret = firmware_request_nowarn(&mut fw, fname, (*card).dev as *mut c_void);
            if ret == 0 {
                release_firmware(fw);
            } else {
                _dev_warn(
                    (*card).dev as *mut c_void,
                    b"Failed to open topology file: %s, you might need to\n\0".as_ptr() as *const c_char,
                    fname,
                );
                _dev_warn(
                    (*card).dev as *mut c_void,
                    b"download it from https://github.com/thesofproject/sof-bin/\n\0".as_ptr() as *const c_char,
                );
                return 0;
            }
            j = j.wrapping_add(1);
        }
    }
    #[cfg(not(CONFIG_FW_LOADER))]
    {
        if tplg_num > 0 {
            let fname = *(*tplg_files) as *const c_char;
            _dev_warn(
                (*card).dev as *mut c_void,
                b"Failed to open topology file: %s, you might need to\n\0".as_ptr() as *const c_char,
                fname,
            );
            _dev_warn(
                (*card).dev as *mut c_void,
                b"download it from https://github.com/thesofproject/sof-bin/\n\0".as_ptr() as *const c_char,
            );
            return 0;
        }
    }

    tplg_num
}

kernel::export_c_symbol_gpl!(sof_sdw_get_tplg_files);
