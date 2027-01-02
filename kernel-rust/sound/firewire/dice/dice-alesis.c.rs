// SPDX-License-Identifier: GPL-2.0
//! Source-level Rust implementation of sound/firewire/dice/dice-alesis.c.

#![allow(missing_docs)]
#![allow(unsafe_op_in_unsafe_fn)]

use core::ffi::{c_int, c_uint, c_void};

unsafe extern "C" {
    fn snd_dice_transaction_read(
        dice: *mut c_void,
        section: c_uint,
        offset: c_uint,
        buf: *mut u32,
        len: c_uint,
    ) -> c_int;
}

#[repr(C)]
pub struct SndDice {
    _pad0: [u8; 0x48],
    tx_pcm_chs: [[u32; 3]; 2],
    rx_pcm_chs: [[u32; 3]; 2],
    tx_midi_ports: [u32; 2],
    rx_midi_ports: [u32; 2],
}

static ALESIS_IO14_TX_PCM_CHS: [[u32; 3]; 2] = [[6, 6, 4], [8, 4, 0]];
static ALESIS_IO26_TX_PCM_CHS: [[u32; 3]; 2] = [[10, 10, 4], [16, 4, 0]];

#[no_mangle]
pub unsafe extern "C" fn snd_dice_detect_alesis_formats(dice: *mut SndDice) -> c_int {
    let dice = &mut *dice;
    let mut reg: u32 = 0;
    let err = snd_dice_transaction_read(dice as *mut SndDice as *mut c_void, 2, 12, &mut reg, 4);
    if err < 0 {
        return err;
    }
    let data = u32::from_be(reg);
    let table = if data == 4 || data == 6 {
        &ALESIS_IO14_TX_PCM_CHS
    } else {
        &ALESIS_IO26_TX_PCM_CHS
    };
    core::ptr::copy_nonoverlapping(
        table.as_ptr() as *const u32,
        dice.tx_pcm_chs.as_mut_ptr() as *mut u32,
        6,
    );
    for i in 0..3 {
        dice.rx_pcm_chs[0][i] = 8;
    }
    dice.tx_midi_ports[0] = 1;
    dice.rx_midi_ports[0] = 1;
    0
}

#[no_mangle]
pub unsafe extern "C" fn snd_dice_detect_alesis_mastercontrol_formats(
    dice: *mut SndDice,
) -> c_int {
    let dice = &mut *dice;
    dice.tx_pcm_chs[0][0] = 16;
    dice.tx_pcm_chs[1][0] = 12;
    dice.tx_pcm_chs[0][1] = 12;
    dice.tx_pcm_chs[1][1] = 4;
    dice.tx_pcm_chs[0][2] = 8;
    dice.tx_pcm_chs[1][2] = 0;
    for i in 0..3 {
        dice.rx_pcm_chs[0][i] = 6;
        dice.rx_pcm_chs[1][i] = 0;
    }
    for i in 0..2 {
        dice.tx_midi_ports[i] = 2;
        dice.rx_midi_ports[i] = 2;
    }
    0
}
