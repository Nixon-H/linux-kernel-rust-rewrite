// SPDX-License-Identifier: GPL-2.0
//! Source-level Rust implementation of sound/firewire/dice/dice-tcelectronic.c.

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
    tx_midi_ports: [u32; 2],
    rx_midi_ports: [u32; 2],
}

#[repr(C)]
pub struct DiceTcSpec {
    tx_pcm_chs: [[u32; 3]; 2],
    rx_pcm_chs: [[u32; 3]; 2],
    has_midi: bool,
}

static DESKTOP_KONNEKT6: DiceTcSpec = DiceTcSpec {
    tx_pcm_chs: [[6, 6, 2], [0, 0, 0]],
    rx_pcm_chs: [[6, 6, 4], [0, 0, 0]],
    has_midi: false,
};
static IMPACT_TWIN: DiceTcSpec = DiceTcSpec {
    tx_pcm_chs: [[14, 10, 6], [0, 0, 0]],
    rx_pcm_chs: [[14, 10, 6], [0, 0, 0]],
    has_midi: true,
};
static KONNEKT_8: DiceTcSpec = DiceTcSpec {
    tx_pcm_chs: [[4, 4, 3], [0, 0, 0]],
    rx_pcm_chs: [[4, 4, 3], [0, 0, 0]],
    has_midi: true,
};
static KONNEKT_24D: DiceTcSpec = DiceTcSpec {
    tx_pcm_chs: [[16, 16, 6], [0, 0, 0]],
    rx_pcm_chs: [[16, 16, 6], [0, 0, 0]],
    has_midi: true,
};
static KONNEKT_LIVE: DiceTcSpec = DiceTcSpec {
    tx_pcm_chs: [[16, 16, 6], [0, 0, 0]],
    rx_pcm_chs: [[16, 16, 6], [0, 0, 0]],
    has_midi: true,
};
static STUDIO_KONNEKT_48: DiceTcSpec = DiceTcSpec {
    tx_pcm_chs: [[16, 16, 8], [16, 16, 7]],
    rx_pcm_chs: [[16, 16, 8], [14, 14, 7]],
    has_midi: true,
};
static DIGITAL_KONNEKT_X32: DiceTcSpec = DiceTcSpec {
    tx_pcm_chs: [[16, 16, 4], [0, 0, 0]],
    rx_pcm_chs: [[16, 16, 4], [0, 0, 0]],
    has_midi: false,
};

#[no_mangle]
pub unsafe extern "C" fn snd_dice_detect_tcelectronic_formats(dice: *mut SndDice) -> c_int {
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
        0x20 => &KONNEKT_24D,
        0x21 => &KONNEKT_8,
        0x22 => &STUDIO_KONNEKT_48,
        0x23 => &KONNEKT_LIVE,
        0x24 => &DESKTOP_KONNEKT6,
        0x27 => &IMPACT_TWIN,
        0x30 => &DIGITAL_KONNEKT_X32,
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
    if spec.has_midi {
        dice.tx_midi_ports[0] = 1;
        dice.rx_midi_ports[0] = 1;
    }
    0
}
