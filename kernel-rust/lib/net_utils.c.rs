// SPDX-License-Identifier: GPL-2.0
//! Strict pure-Rust migration of `lib/net_utils.c`.

use core::ffi::c_uchar;
use kernel::prelude::*;
use kernel::bindings;

const ETH_ALEN: usize = 6;
const MAC_ADDR_STR_LEN: usize = 17;

#[inline(always)]
fn is_xdigit(c: u8) -> bool {
    c.is_ascii_hexdigit()
}

#[inline(always)]
fn hex_to_bin_valid(c: u8) -> u8 {
    match c {
        b'0'..=b'9' => c - b'0',
        b'a'..=b'f' => c - b'a' + 10,
        b'A'..=b'F' => c - b'A' + 10,
        _ => 0,
    }
}

/// Converts a colon-separated MAC address string to binary form.
///
/// # Safety
/// `s` must point to a readable NUL-terminated string, or at least
/// `MAC_ADDR_STR_LEN` readable bytes. `mac` must be writable for `ETH_ALEN`
/// bytes. As in upstream C, the output is not modified unless the complete
/// input format is valid.
#[export]
pub unsafe extern "C" fn mac_pton(s: *const u8, mac: *mut c_uchar) -> bool {
    let sp = s.cast::<u8>();
    if unsafe { bindings::strnlen(s, MAC_ADDR_STR_LEN) } < MAC_ADDR_STR_LEN {
        return false;
    }

    for i in 0..ETH_ALEN {
        let hi = unsafe { *sp.add(i * 3) };
        let lo = unsafe { *sp.add(i * 3 + 1) };
        if !is_xdigit(hi) || !is_xdigit(lo) {
            return false;
        }
        if i != ETH_ALEN - 1 && unsafe { *sp.add(i * 3 + 2) } != b':' {
            return false;
        }
    }

    for i in 0..ETH_ALEN {
        let hi = unsafe { *sp.add(i * 3) };
        let lo = unsafe { *sp.add(i * 3 + 1) };
        unsafe { *mac.add(i) = (hex_to_bin_valid(hi) << 4) | hex_to_bin_valid(lo) };
    }
    true
}
kernel::export_c_symbol!(mac_pton);

#[kunit_tests(net_utils_rust)]
mod tests {
    use super::*;

    #[test]
    fn valid_lowercase_and_uppercase() {
        let mut mac = [0u8; 6];
        unsafe {
            assert!(mac_pton(c"01:23:45:67:89:ab".as_ptr().cast(), mac.as_mut_ptr()));
            assert_eq!(mac, [0x01, 0x23, 0x45, 0x67, 0x89, 0xab]);
            assert!(mac_pton(c"AA:BB:CC:DD:EE:FF".as_ptr().cast(), mac.as_mut_ptr()));
            assert_eq!(mac, [0xaa, 0xbb, 0xcc, 0xdd, 0xee, 0xff]);
            assert!(mac_pton(c"01:23:45:67:89:abTRAILING".as_ptr().cast(), mac.as_mut_ptr()));
            assert_eq!(mac, [0x01, 0x23, 0x45, 0x67, 0x89, 0xab]);
            let exact17 = *b"01:23:45:67:89:ab";
            assert!(mac_pton(exact17.as_ptr(), mac.as_mut_ptr()));
            assert_eq!(mac, [0x01, 0x23, 0x45, 0x67, 0x89, 0xab]);
        }
    }

    #[test]
    fn invalid_input_does_not_dirty_output() {
        let mut mac = [0xa5u8; 6];
        unsafe {
            assert!(!mac_pton(c"01:23:45:67:89".as_ptr().cast(), mac.as_mut_ptr()));
            assert_eq!(mac, [0xa5; 6]);
            assert!(!mac_pton(c"01:23:45:67:89:ag".as_ptr().cast(), mac.as_mut_ptr()));
            assert_eq!(mac, [0xa5; 6]);
            assert!(!mac_pton(c"01-23:45:67:89:ab".as_ptr().cast(), mac.as_mut_ptr()));
            assert_eq!(mac, [0xa5; 6]);
        }
    }
}
