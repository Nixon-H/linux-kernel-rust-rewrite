// SPDX-License-Identifier: GPL-2.0
//! Source-level Rust implementation of sound/firewire/dice/dice-harman.c.

#![allow(missing_docs)]
#![allow(unsafe_op_in_unsafe_fn)]

#[repr(C)]
pub struct SndDice {
    _pad0: [u8; 0x48],
    tx_pcm_chs: [u32; 2],
    _pad1: [u8; 0x10],
    rx_pcm_chs: [u32; 2],
    _pad2: [u8; 0x10],
    tx_midi_ports: [u32; 2],
    rx_midi_ports: [u32; 2],
}

#[no_mangle]
pub unsafe extern "C" fn snd_dice_detect_harman_formats(dice: *mut SndDice) -> i32 {
    let dice = &mut *dice;
    for i in 0..2 {
        dice.tx_pcm_chs[i] = 12;
        dice.tx_midi_ports[0] = 1;
        dice.rx_pcm_chs[i] = 10;
        dice.rx_midi_ports[0] = 1;
    }
    0
}
