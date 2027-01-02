// SPDX-License-Identifier: GPL-2.0-or-later
//! Source-level Rust implementation of drivers/input/ff-core.c.

#![allow(missing_docs)]
#![allow(unsafe_op_in_unsafe_fn)]
#![allow(dead_code)]
#![allow(non_upper_case_globals)]

use core::ffi::{c_char, c_int, c_uint, c_ulong, c_void};

const EACCES: c_int = -13;
const EINVAL: c_int = -22;
const ENOMEM: c_int = -12;
const ENOSPC: c_int = -28;
const ENOSYS: c_int = -38;
const EV_FF: u32 = 0x15;
const FF_RUMBLE: u16 = 0x50;
const FF_PERIODIC: u16 = 0x51;
const FF_EFFECT_MIN: u16 = 0x4f;
const FF_EFFECT_MAX: u16 = 0x57;
const FF_WAVEFORM_MIN: u16 = 0x58;
const FF_WAVEFORM_MAX: u16 = 0x5d;
const FF_GAIN: u32 = 0x60;
const FF_AUTOCENTER: u32 = 0x61;
const FF_MAX_EFFECTS: c_uint = 0x60;
const FF_CNT: u32 = 0x80;
const FF_SINE: u16 = 0x5a;
const GFP_KERNEL_ZERO: c_uint = 0xdc0;

const DEV_EVBIT: usize = 0x28;
const DEV_FFBIT: usize = 0xb8;
const DEV_FF: usize = 0xf8;
const DEV_FLUSH: usize = 0x1d8;
const DEV_EVENT: usize = 0x1e0;
const DEV_EVENT_LOCK: usize = 0x1f0;
const DEV_DEVICE: usize = 0x218;

#[repr(C)]
pub struct FfEffect {
    pub type_: u16,
    pub id: i16,
    pub direction: u16,
    pub _pad0: u16,
    pub _trigger: [u8; 4],
    pub _replay: [u8; 4],
    pub u: [u8; 0x20],
}

#[repr(C)]
pub struct FfDevice {
    pub upload: Option<unsafe extern "C" fn(*mut c_void, *mut FfEffect, *mut FfEffect) -> c_int>,
    pub erase: Option<unsafe extern "C" fn(*mut c_void, c_int) -> c_int>,
    pub playback: Option<unsafe extern "C" fn(*mut c_void, c_int, c_int) -> c_int>,
    pub set_gain: Option<unsafe extern "C" fn(*mut c_void, u16)>,
    pub set_autocenter: Option<unsafe extern "C" fn(*mut c_void, u16)>,
    pub destroy: Option<unsafe extern "C" fn(*mut c_void)>,
    pub private: *mut c_void,
    pub ffbit: [u64; 2],
    pub mutex: [u8; 0x18],
    pub max_effects: c_int,
    pub _pad1: c_int,
    pub effects: *mut FfEffect,
}

extern "C" {
    fn __kmalloc_noprof(size: usize, flags: c_uint) -> *mut c_void;
    fn kfree(obj: *const c_void);
    fn mutex_init_generic(lock: *mut c_void);
    fn mutex_lock(lock: *mut c_void);
    fn mutex_unlock(lock: *mut c_void);
    fn _raw_spin_lock_irq(lock: *mut c_void);
    fn _raw_spin_unlock_irq(lock: *mut c_void);
    fn _find_next_bit(addr: *const c_ulong, nbits: c_ulong, start: c_ulong) -> c_ulong;
    fn _dev_err(dev: *const c_void, fmt: *const c_char, ...);
}

#[inline(always)]
unsafe fn bit_test(bitmap: *const u8, bit: u32) -> bool {
    let word = *((bitmap as *const u64).add((bit / 64) as usize));
    ((word >> (bit % 64)) & 1) != 0
}

#[inline(always)]
unsafe fn bit_set(bitmap: *mut u8, bit: u32) {
    let word = (bitmap as *mut u64).add((bit / 64) as usize);
    *word |= 1u64 << (bit % 64);
}

#[inline(always)]
unsafe fn bit_clear(bitmap: *mut u8, bit: u32) {
    let word = (bitmap as *mut u64).add((bit / 64) as usize);
    *word &= !(1u64 << (bit % 64));
}

#[inline(always)]
unsafe fn ff_of(dev: *mut c_void) -> *mut FfDevice {
    *((dev as *const u8).add(DEV_FF) as *const *mut FfDevice)
}

#[inline(always)]
unsafe fn ff_mutex(ff: *mut FfDevice) -> *mut c_void {
    (ff as *mut u8).add(0x48) as *mut c_void
}

#[inline(always)]
unsafe fn ff_owner_slot(ff: *mut FfDevice, id: c_int) -> *mut *mut c_void {
    (ff as *mut u8)
        .add(0x70)
        .add((id as usize) * core::mem::size_of::<*mut c_void>())
        as *mut *mut c_void
}

#[inline(always)]
unsafe fn ff_effect_slot(ff: *mut FfDevice, id: c_int) -> *mut FfEffect {
    (*ff).effects.add(id as usize)
}

#[inline(always)]
unsafe fn dev_ffbit_ptr(dev: *mut c_void) -> *mut u8 {
    (dev as *mut u8).add(DEV_FFBIT)
}

#[inline(always)]
unsafe fn ff_ffbit_ptr(ff: *mut FfDevice) -> *mut u8 {
    core::ptr::addr_of_mut!((*ff).ffbit) as *mut u8
}

#[inline(always)]
unsafe fn check_effect_access(ff: *mut FfDevice, effect_id: c_int, file: *mut c_void) -> c_int {
    if effect_id < 0
        || effect_id >= (*ff).max_effects
        || (*ff_owner_slot(ff, effect_id)).is_null()
    {
        return EINVAL;
    }
    if !file.is_null() && *ff_owner_slot(ff, effect_id) != file {
        return EACCES;
    }
    0
}

#[inline(always)]
unsafe fn check_effects_compatible(e1: *const FfEffect, e2: *const FfEffect) -> bool {
    if (*e1).type_ != (*e2).type_ {
        return false;
    }
    if (*e1).type_ == FF_PERIODIC {
        let w1 = *((e1 as *const u8).add(0x10) as *const u16);
        let w2 = *((e2 as *const u8).add(0x10) as *const u16);
        if w1 != w2 {
            return false;
        }
    }
    true
}

#[inline(always)]
unsafe fn compat_effect(ff: *mut FfDevice, effect: *mut FfEffect) -> c_int {
    if (*effect).type_ == FF_RUMBLE {
        if !bit_test(ff_ffbit_ptr(ff), FF_PERIODIC as u32) {
            return EINVAL;
        }
        let strong = *((effect as *const u8).add(0x10) as *const u16);
        let weak = *((effect as *const u8).add(0x12) as *const u16);
        let magnitude = ((strong as u32) / 3 + (weak as u32) / 6) as u16;
        (*effect).type_ = FF_PERIODIC;
        *((effect as *mut u8).add(0x10) as *mut u16) = FF_SINE;
        *((effect as *mut u8).add(0x12) as *mut u16) = 50;
        *((effect as *mut u8).add(0x14) as *mut u16) = magnitude;
        *((effect as *mut u8).add(0x16) as *mut u64) = 0;
        *((effect as *mut u8).add(0x1e) as *mut u32) = 0;
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn input_ff_upload(
    dev: *mut c_void,
    effect: *mut FfEffect,
    file: *mut c_void,
) -> c_int {
    if !bit_test((dev as *const u8).add(DEV_EVBIT), EV_FF) {
        return ENOSYS;
    }
    let ff = ff_of(dev);
    if (*effect).type_ < FF_EFFECT_MIN || (*effect).type_ > FF_EFFECT_MAX {
        return EINVAL;
    }
    if !bit_test(dev_ffbit_ptr(dev), (*effect).type_ as u32) {
        return EINVAL;
    }
    if (*effect).type_ == FF_PERIODIC {
        let waveform = *((effect as *const u8).add(0x10) as *const u16);
        if waveform < FF_WAVEFORM_MIN
            || waveform > FF_WAVEFORM_MAX
            || !bit_test(dev_ffbit_ptr(dev), waveform as u32)
        {
            return EINVAL;
        }
    }
    if !bit_test(ff_ffbit_ptr(ff), (*effect).type_ as u32) {
        let error = compat_effect(ff, effect);
        if error != 0 {
            return error;
        }
    }

    mutex_lock(ff_mutex(ff));
    let id: c_int;
    let old: *mut FfEffect;
    if (*effect).id == -1 {
        let mut found: c_int = 0;
        while found < (*ff).max_effects {
            if (*ff_owner_slot(ff, found)).is_null() {
                break;
            }
            found += 1;
        }
        if found >= (*ff).max_effects {
            mutex_unlock(ff_mutex(ff));
            return ENOSPC;
        }
        (*effect).id = found as i16;
        id = found;
        old = core::ptr::null_mut();
    } else {
        id = (*effect).id as c_int;
        let error = check_effect_access(ff, id, file);
        if error != 0 {
            mutex_unlock(ff_mutex(ff));
            return error;
        }
        old = ff_effect_slot(ff, id);
        if !check_effects_compatible(effect, old) {
            mutex_unlock(ff_mutex(ff));
            return EINVAL;
        }
    }

    let error = if let Some(upload) = (*ff).upload {
        upload(dev, effect, old)
    } else {
        0
    };
    if error != 0 {
        mutex_unlock(ff_mutex(ff));
        return error;
    }

    _raw_spin_lock_irq((dev as *mut u8).add(DEV_EVENT_LOCK) as *mut c_void);
    let src = effect as *const u64;
    let dst = ff_effect_slot(ff, id) as *mut u64;
    let mut n = 0usize;
    while n < 6 {
        *dst.add(n) = *src.add(n);
        n += 1;
    }
    *ff_owner_slot(ff, id) = file;
    _raw_spin_unlock_irq((dev as *mut u8).add(DEV_EVENT_LOCK) as *mut c_void);
    mutex_unlock(ff_mutex(ff));
    0
}

#[no_mangle]
pub unsafe extern "C" fn input_ff_erase(
    dev: *mut c_void,
    effect_id: c_int,
    file: *mut c_void,
) -> c_int {
    if !bit_test((dev as *const u8).add(DEV_EVBIT), EV_FF) {
        return ENOSYS;
    }
    let ff = ff_of(dev);
    mutex_lock(ff_mutex(ff));
    let error = erase_effect(dev, effect_id, file);
    mutex_unlock(ff_mutex(ff));
    error
}

#[no_mangle]
unsafe extern "C" fn erase_effect(
    dev: *mut c_void,
    effect_id: c_int,
    file: *mut c_void,
) -> c_int {
    let ff = ff_of(dev);
    let error = check_effect_access(ff, effect_id, file);
    if error != 0 {
        return error;
    }
    let lock = (dev as *mut u8).add(DEV_EVENT_LOCK) as *mut c_void;
    _raw_spin_lock_irq(lock);
    if let Some(playback) = (*ff).playback {
        playback(dev, effect_id, 0);
    }
    *ff_owner_slot(ff, effect_id) = core::ptr::null_mut();
    _raw_spin_unlock_irq(lock);

    if let Some(erase) = (*ff).erase {
        let error = erase(dev, effect_id);
        if error != 0 {
            _raw_spin_lock_irq(lock);
            *ff_owner_slot(ff, effect_id) = file;
            _raw_spin_unlock_irq(lock);
            return error;
        }
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn input_ff_flush(dev: *mut c_void, file: *mut c_void) -> c_int {
    let ff = ff_of(dev);
    mutex_lock(ff_mutex(ff));
    let mut i: c_int = 0;
    while i < (*ff).max_effects {
        erase_effect(dev, i, file);
        i += 1;
    }
    mutex_unlock(ff_mutex(ff));
    0
}

#[no_mangle]
pub unsafe extern "C" fn input_ff_event(
    dev: *mut c_void,
    type_: c_uint,
    code: c_uint,
    value: c_int,
) -> c_int {
    if type_ != EV_FF {
        return 0;
    }
    let ff = ff_of(dev);
    if code == FF_AUTOCENTER {
        if value <= 0xffff && bit_test(dev_ffbit_ptr(dev), FF_AUTOCENTER) {
            if let Some(set_autocenter) = (*ff).set_autocenter {
                set_autocenter(dev, value as u16);
            }
        }
    } else if code == FF_GAIN {
        if value <= 0xffff && bit_test(dev_ffbit_ptr(dev), FF_GAIN) {
            if let Some(set_gain) = (*ff).set_gain {
                set_gain(dev, value as u16);
            }
        }
    } else if (code as c_int) >= 0 && (code as c_int) < (*ff).max_effects {
        if !(*ff_owner_slot(ff, code as c_int)).is_null() {
            if let Some(playback) = (*ff).playback {
                playback(dev, code as c_int, value);
            }
        }
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn input_ff_create(
    dev: *mut c_void,
    max_effects: c_uint,
) -> c_int {
    if max_effects == 0 {
        _dev_err(
            (dev as *const u8).add(DEV_DEVICE) as *const c_void,
            b"cannot allocate device without any effects\n\0".as_ptr() as *const c_char,
        );
        return EINVAL;
    }
    if max_effects > FF_MAX_EFFECTS {
        _dev_err(
            (dev as *const u8).add(DEV_DEVICE) as *const c_void,
            b"cannot allocate more than FF_MAX_EFFECTS effects\n\0".as_ptr() as *const c_char,
        );
        return EINVAL;
    }
    let ff = __kmalloc_noprof(0x70 + (max_effects as usize) * 8, GFP_KERNEL_ZERO) as *mut FfDevice;
    if ff.is_null() {
        return ENOMEM;
    }
    let effects = __kmalloc_noprof((max_effects as usize) * 0x30, GFP_KERNEL_ZERO) as *mut FfEffect;
    if effects.is_null() {
        kfree(ff as *const c_void);
        return ENOMEM;
    }
    (*ff).effects = effects;
    (*ff).max_effects = max_effects as c_int;
    mutex_init_generic(ff_mutex(ff));

    *((dev as *mut u8).add(DEV_FLUSH) as *mut *const c_void) = input_ff_flush as *const c_void;
    *((dev as *mut u8).add(DEV_EVENT) as *mut *const c_void) = input_ff_event as *const c_void;
    bit_set((dev as *mut u8).add(DEV_EVBIT), EV_FF);

    let dev_bits = dev_ffbit_ptr(dev);
    let mut i = _find_next_bit(dev_bits as *const c_ulong, FF_CNT as c_ulong, 0);
    while i < FF_CNT as c_ulong {
        bit_set(ff_ffbit_ptr(ff), i as u32);
        i = _find_next_bit(dev_bits as *const c_ulong, FF_CNT as c_ulong, i + 1);
    }
    if bit_test(ff_ffbit_ptr(ff), FF_PERIODIC as u32) {
        bit_set(dev_bits, FF_RUMBLE as u32);
    }
    *((dev as *mut u8).add(DEV_FF) as *mut *mut FfDevice) = ff;
    0
}

#[no_mangle]
pub unsafe extern "C" fn input_ff_destroy(dev: *mut c_void) {
    let ff = ff_of(dev);
    bit_clear((dev as *mut u8).add(DEV_EVBIT), EV_FF);
    if !ff.is_null() {
        if let Some(destroy) = (*ff).destroy {
            destroy(ff as *mut c_void);
        }
        kfree((*ff).private as *const c_void);
        kfree((*ff).effects as *const c_void);
        kfree(ff as *const c_void);
        *((dev as *mut u8).add(DEV_FF) as *mut *mut FfDevice) = core::ptr::null_mut();
    }
}

core::arch::global_asm!(
    ".pushsection .export_symbol,\"a\",@progbits",
    ".p2align 3",
    ".type __export_symbol_input_ff_upload,@object",
    "__export_symbol_input_ff_upload:",
    ".size __export_symbol_input_ff_upload,0x10",
    ".byte 0x47,0x50,0x4c,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".type __export_symbol_input_ff_erase,@object",
    "__export_symbol_input_ff_erase:",
    ".size __export_symbol_input_ff_erase,0x10",
    ".byte 0x47,0x50,0x4c,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".type __export_symbol_input_ff_flush,@object",
    "__export_symbol_input_ff_flush:",
    ".size __export_symbol_input_ff_flush,0x10",
    ".byte 0x47,0x50,0x4c,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".type __export_symbol_input_ff_event,@object",
    "__export_symbol_input_ff_event:",
    ".size __export_symbol_input_ff_event,0x10",
    ".byte 0x47,0x50,0x4c,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".type __export_symbol_input_ff_create,@object",
    "__export_symbol_input_ff_create:",
    ".size __export_symbol_input_ff_create,0x10",
    ".byte 0x47,0x50,0x4c,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".type __export_symbol_input_ff_destroy,@object",
    "__export_symbol_input_ff_destroy:",
    ".size __export_symbol_input_ff_destroy,0x10",
    ".byte 0x47,0x50,0x4c,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".reloc 0x8,R_X86_64_64,input_ff_upload+0x0",
    ".reloc 0x18,R_X86_64_64,input_ff_erase+0x0",
    ".reloc 0x28,R_X86_64_64,input_ff_flush+0x0",
    ".reloc 0x38,R_X86_64_64,input_ff_event+0x0",
    ".reloc 0x48,R_X86_64_64,input_ff_create+0x0",
    ".reloc 0x58,R_X86_64_64,input_ff_destroy+0x0",
    ".popsection",
);

core::arch::global_asm!(
    ".pushsection .discard.addressable,\"wa\",@progbits",
    ".p2align 3",
    ".type __UNIQUE_ID_addressable_input_ff_upload_340,@object",
    "__UNIQUE_ID_addressable_input_ff_upload_340:",
    ".size __UNIQUE_ID_addressable_input_ff_upload_340,0x8",
    ".byte 0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".type __UNIQUE_ID_addressable_input_ff_erase_347,@object",
    "__UNIQUE_ID_addressable_input_ff_erase_347:",
    ".size __UNIQUE_ID_addressable_input_ff_erase_347,0x8",
    ".byte 0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".type __UNIQUE_ID_addressable_input_ff_flush_350,@object",
    "__UNIQUE_ID_addressable_input_ff_flush_350:",
    ".size __UNIQUE_ID_addressable_input_ff_flush_350,0x8",
    ".byte 0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".type __UNIQUE_ID_addressable_input_ff_event_351,@object",
    "__UNIQUE_ID_addressable_input_ff_event_351:",
    ".size __UNIQUE_ID_addressable_input_ff_event_351,0x8",
    ".byte 0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".type __UNIQUE_ID_addressable_input_ff_create_352,@object",
    "__UNIQUE_ID_addressable_input_ff_create_352:",
    ".size __UNIQUE_ID_addressable_input_ff_create_352,0x8",
    ".byte 0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".type __UNIQUE_ID_addressable_input_ff_destroy_353,@object",
    "__UNIQUE_ID_addressable_input_ff_destroy_353:",
    ".size __UNIQUE_ID_addressable_input_ff_destroy_353,0x8",
    ".byte 0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".reloc 0x0,R_X86_64_64,input_ff_upload+0x0",
    ".reloc 0x8,R_X86_64_64,input_ff_erase+0x0",
    ".reloc 0x10,R_X86_64_64,input_ff_flush+0x0",
    ".reloc 0x18,R_X86_64_64,input_ff_event+0x0",
    ".reloc 0x20,R_X86_64_64,input_ff_create+0x0",
    ".reloc 0x28,R_X86_64_64,input_ff_destroy+0x0",
    ".popsection",
);
