// SPDX-License-Identifier: GPL-2.0+
//! Source-level Rust port of drivers/net/phy/linkmode.c.

#![allow(missing_docs)]
#![allow(non_upper_case_globals)]

use kernel::ffi::c_ulong;

const ETHTOOL_LINK_MODE_Pause_BIT: u32 = 13;
const ETHTOOL_LINK_MODE_Asym_Pause_BIT: u32 = 14;
const ETHTOOL_LINK_MODE_MASK_NBITS: u32 = 125;

unsafe extern "C" {
    fn __bitmap_and(dst: *mut c_ulong, a: *const c_ulong, b: *const c_ulong, bits: u32);
}

unsafe fn test_bit(bit: u32, addr: *const c_ulong) -> bool {
    let word = unsafe { *addr.add((bit / 64) as usize) };
    (word & ((1 as c_ulong) << (bit % 64))) != 0
}

unsafe fn assign_bit(bit: u32, addr: *mut c_ulong, value: bool) {
    let word = unsafe { &mut *addr.add((bit / 64) as usize) };
    let mask = (1 as c_ulong) << (bit % 64);
    if value {
        *word |= mask;
    } else {
        *word &= !mask;
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn linkmode_resolve_pause(
    local_adv: *const c_ulong,
    partner_adv: *const c_ulong,
    tx_pause: *mut bool,
    rx_pause: *mut bool,
) {
    let mut m = [0 as c_ulong; 2];
    unsafe {
        __bitmap_and(
            m.as_mut_ptr(),
            local_adv,
            partner_adv,
            ETHTOOL_LINK_MODE_MASK_NBITS,
        );
        if test_bit(ETHTOOL_LINK_MODE_Pause_BIT, m.as_ptr()) {
            *tx_pause = true;
            *rx_pause = true;
        } else if test_bit(ETHTOOL_LINK_MODE_Asym_Pause_BIT, m.as_ptr()) {
            *tx_pause = test_bit(ETHTOOL_LINK_MODE_Pause_BIT, partner_adv);
            *rx_pause = test_bit(ETHTOOL_LINK_MODE_Pause_BIT, local_adv);
        } else {
            *tx_pause = false;
            *rx_pause = false;
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn linkmode_set_pause(
    advertisement: *mut c_ulong,
    tx: bool,
    rx: bool,
) {
    unsafe {
        assign_bit(ETHTOOL_LINK_MODE_Pause_BIT, advertisement, rx);
        assign_bit(ETHTOOL_LINK_MODE_Asym_Pause_BIT, advertisement, rx ^ tx);
    }
}

kernel::export_c_symbol_gpl!(linkmode_resolve_pause);
kernel::export_c_symbol_gpl!(linkmode_set_pause);

core::arch::global_asm!(
    ".pushsection .discard.addressable,\"aw\",@progbits",
    ".balign 8",
    ".type __UNIQUE_ID_addressable_linkmode_resolve_pause_466,@object",
    "__UNIQUE_ID_addressable_linkmode_resolve_pause_466:",
    ".size __UNIQUE_ID_addressable_linkmode_resolve_pause_466,0x8",
    ".quad linkmode_resolve_pause",
    ".type __UNIQUE_ID_addressable_linkmode_set_pause_467,@object",
    "__UNIQUE_ID_addressable_linkmode_set_pause_467:",
    ".size __UNIQUE_ID_addressable_linkmode_set_pause_467,0x8",
    ".quad linkmode_set_pause",
    ".popsection",
);
