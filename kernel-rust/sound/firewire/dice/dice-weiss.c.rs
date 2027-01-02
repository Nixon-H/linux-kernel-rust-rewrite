// SPDX-License-Identifier: GPL-2.0
//! Source-level Rust implementation of sound/firewire/dice/dice-weiss.c.

#![allow(missing_docs)]
#![allow(unsafe_op_in_unsafe_fn)]

use core::ffi::{c_int, c_void};

unsafe extern "C" {
    fn fw_csr_iterator_init(it: *mut FwCsrIterator, directory: *const c_void);
    fn fw_csr_iterator_next(it: *mut FwCsrIterator, key: *mut c_int, val: *mut c_int) -> c_int;
}

#[repr(C)]
pub struct FwCsrIterator {
    _data: [u64; 2],
}

#[repr(C)]
pub struct SndDiceUnit {
    _pad0: [u8; 0x1d0],
    directory: *const c_void,
}

#[repr(C)]
pub struct SndDice {
    _pad0: [u8; 8],
    unit: *mut SndDiceUnit,
    _pad1: [u8; 0x38],
    tx_pcm_chs: [[u32; 3]; 2],
    rx_pcm_chs: [[u32; 3]; 2],
}

#[repr(C)]
struct DiceWeissSpec {
    tx_pcm_chs: [[u32; 3]; 2],
    rx_pcm_chs: [[u32; 3]; 2],
}

static DAC202: DiceWeissSpec = DiceWeissSpec {
    tx_pcm_chs: [[2, 2, 2], [0, 0, 0]],
    rx_pcm_chs: [[2, 2, 2], [0, 0, 0]],
};

static AFI1: DiceWeissSpec = DiceWeissSpec {
    tx_pcm_chs: [[24, 16, 8], [0, 0, 0]],
    rx_pcm_chs: [[24, 16, 8], [0, 0, 0]],
};

#[no_mangle]
pub unsafe extern "C" fn snd_dice_detect_weiss_formats(dice: *mut SndDice) -> c_int {
    let dice = &mut *dice;
    let mut it = FwCsrIterator { _data: [0, 0] };
    let mut key: c_int = 0;
    let mut val: c_int = 0;
    let mut model_id: c_int = 0;

    fw_csr_iterator_init(&mut it, (*dice.unit).directory);
    while fw_csr_iterator_next(&mut it, &mut key, &mut val) != 0 {
        if key == 0x17 {
            model_id = val;
            break;
        }
    }

    let spec = match model_id {
        0x000007 | 0x000008 => &DAC202,
        0x000006 | 0x00000a | 0x00000b | 0x000001 | 0x000003 | 0x000002 => &DAC202,
        0x000004 => &AFI1,
        _ => return -19,
    };

    core::ptr::copy_nonoverlapping(
        spec.tx_pcm_chs.as_ptr() as *const u32,
        dice.tx_pcm_chs.as_mut_ptr() as *mut u32,
        6,
    );
    core::ptr::copy_nonoverlapping(
        spec.rx_pcm_chs.as_ptr() as *const u32,
        dice.rx_pcm_chs.as_mut_ptr() as *mut u32,
        6,
    );
    0
}
