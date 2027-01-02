// SPDX-License-Identifier: GPL-2.0
//! Source-level Rust implementation of sound/firewire/dice/dice-mytek.c.

#![allow(missing_docs)]
#![allow(unsafe_op_in_unsafe_fn)]

#[repr(C)]
pub struct SndDice {
    _pad0: [u8; 0x48],
    tx_pcm_chs: [[u32; 3]; 2],
    rx_pcm_chs: [[u32; 3]; 2],
    tx_midi_ports: [u32; 2],
    rx_midi_ports: [u32; 2],
}

#[repr(C)]
pub struct DiceMytekSpec {
    tx_pcm_chs: [[u32; 3]; 2],
    rx_pcm_chs: [[u32; 3]; 2],
}

static STEREO_192_DSD_DAC: DiceMytekSpec = DiceMytekSpec {
    tx_pcm_chs: [[8, 8, 8], [0, 0, 0]],
    rx_pcm_chs: [[4, 4, 4], [0, 0, 0]],
};

#[no_mangle]
pub unsafe extern "C" fn snd_dice_detect_mytek_formats(dice: *mut SndDice) -> i32 {
    let dice = &mut *dice;
    core::ptr::copy_nonoverlapping(
        STEREO_192_DSD_DAC.tx_pcm_chs.as_ptr() as *const u32,
        dice.tx_pcm_chs.as_mut_ptr() as *mut u32,
        6,
    );
    core::ptr::copy_nonoverlapping(
        STEREO_192_DSD_DAC.rx_pcm_chs.as_ptr() as *const u32,
        dice.rx_pcm_chs.as_mut_ptr() as *mut u32,
        6,
    );
    for i in 0..2 {
        dice.tx_midi_ports[i] = 0;
        dice.rx_midi_ports[i] = 0;
    }
    0
}
