// SPDX-License-Identifier: GPL-2.0
//! Source-level Rust implementation of sound/firewire/dice/dice-teac.c.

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

#[no_mangle]
pub unsafe extern "C" fn snd_dice_detect_teac_formats(dice: *mut SndDice) -> c_int {
    let dice = &mut *dice;
    let mut reg: u32 = 0;
    let err = snd_dice_transaction_read(dice as *mut SndDice as *mut c_void, 2, 0, &mut reg, 4);
    if err < 0 {
        return err;
    }
    dice.tx_pcm_chs[0][0] = 16;
    dice.tx_pcm_chs[0][1] = 16;
    dice.tx_midi_ports[0] = 1;
    if u32::from_be(reg) > 1 {
        dice.tx_pcm_chs[1][0] = 16;
        dice.tx_pcm_chs[1][1] = 16;
    }
    let err = snd_dice_transaction_read(dice as *mut SndDice as *mut c_void, 3, 0, &mut reg, 4);
    if err < 0 {
        return err;
    }
    dice.rx_pcm_chs[0][0] = 16;
    dice.rx_pcm_chs[0][1] = 16;
    dice.rx_midi_ports[0] = 1;
    if u32::from_be(reg) > 1 {
        dice.rx_pcm_chs[1][0] = 16;
        dice.rx_pcm_chs[1][1] = 16;
    }
    0
}
