// SPDX-License-Identifier: GPL-2.0

//! Genuine source-level Rust port of Linux 7.3.7 `drivers/input/vivaldi-fmap.c`.
//!
//! Formats the ChromeOS Vivaldi function-row physical map for the sysfs attribute. The layout of
//! `struct vivaldi_data` comes from `include/linux/input/vivaldi-fmap.h` through the generated
//! bindings. When `CONFIG_SYSFS` is disabled, `include/linux/sysfs.h` provides a no-op
//! `sysfs_emit_at()` stub and the upstream function compiles to a constant zero return; the
//! corresponding Rust branch preserves that configuration-dependent behaviour.

use kernel::bindings::vivaldi_data as VivaldiData;
use kernel::ffi::c_char;
use kernel::prelude::*;

#[cfg(CONFIG_SYSFS = "y")]
use core::ffi::{c_int, c_uint};

#[cfg(all(CONFIG_SYSFS = "y", CONFIG_KUNIT = "y"))]
const VIVALDI_MAX_FUNCTION_ROW_KEYS: usize = 24;

#[cfg(CONFIG_SYSFS = "y")]
extern "C" {
    fn sysfs_emit_at(buf: *mut c_char, at: c_int, fmt: *const c_char, ...) -> c_int;
}

/// Print the vivaldi function row physmap attribute into `buf`.
///
/// # Safety
///
/// Upstream sysfs attribute contract: `data` must point to a valid `struct vivaldi_data` and
/// `buf` must be valid for writes up to the sysfs attribute buffer size.
#[cfg(not(CONFIG_SYSFS = "y"))]
#[export]
pub unsafe extern "C" fn vivaldi_function_row_physmap_show(
    _data: *const VivaldiData,
    _buf: *mut c_char,
) -> isize {
    0
}

/// Print the vivaldi function row physmap attribute into `buf`.
///
/// # Safety
///
/// Upstream sysfs attribute contract: `data` must point to a valid `struct vivaldi_data` and
/// `buf` must be valid for writes up to the sysfs attribute buffer size.
#[cfg(CONFIG_SYSFS = "y")]
#[export]
pub unsafe extern "C" fn vivaldi_function_row_physmap_show(
    data: *const VivaldiData,
    buf: *mut c_char,
) -> isize {
    // SAFETY: the caller guarantees a valid `struct vivaldi_data` pointer.
    let data = unsafe { &*data };
    let mut size: isize = 0;

    if data.num_function_row_keys == 0 {
        return 0;
    }

    let mut i: c_uint = 0;
    while i < data.num_function_row_keys {
        let separator = if size != 0 {
            b" \0".as_ptr() as *const c_char
        } else {
            b"\0".as_ptr() as *const c_char
        };
        // SAFETY: the loop is bounded by the upstream contract that
        // `num_function_row_keys <= VIVALDI_MAX_FUNCTION_ROW_KEYS`, exactly as the C code assumes.
        let codepoint = unsafe { *data.function_row_physmap.as_ptr().add(i as usize) };
        // SAFETY: `buf` is a valid sysfs output buffer; `sysfs_emit_at` bounded-writes at `size`.
        let written = unsafe {
            sysfs_emit_at(
                buf,
                size as c_int,
                b"%s%02X\0".as_ptr() as *const c_char,
                separator,
                codepoint,
            )
        };
        size = size.wrapping_add(written as isize);
        i = i.wrapping_add(1);
    }

    if size != 0 {
        // SAFETY: `buf` is a valid sysfs output buffer; `sysfs_emit_at` bounded-writes at `size`.
        let written =
            unsafe { sysfs_emit_at(buf, size as c_int, b"\n\0".as_ptr() as *const c_char) };
        size = size.wrapping_add(written as isize);
    }

    size
}

kernel::export_c_symbol_gpl!(vivaldi_function_row_physmap_show);

#[cfg(all(CONFIG_KUNIT = "y", CONFIG_SYSFS = "y"))]
#[kunit_tests(vivaldi_fmap_rust)]
mod tests {
    use super::*;

    fn sample_data() -> VivaldiData {
        let mut physmap = [0u32; VIVALDI_MAX_FUNCTION_ROW_KEYS];
        physmap[0] = 0x0400;
        physmap[1] = 0x0401;
        VivaldiData {
            function_row_physmap: physmap,
            num_function_row_keys: 2,
        }
    }

    #[test]
    fn empty_map_emits_nothing() {
        let data = VivaldiData {
            function_row_physmap: [0u32; VIVALDI_MAX_FUNCTION_ROW_KEYS],
            num_function_row_keys: 0,
        };
        let mut buf = [0u8; 128];
        let size = unsafe { vivaldi_function_row_physmap_show(&data, buf.as_mut_ptr()) };
        assert_eq!(size, 0);
    }

    #[test]
    fn formats_separator_spacing_and_newline() {
        let data = sample_data();
        let mut buf = [0u8; 128];
        let size = unsafe { vivaldi_function_row_physmap_show(&data, buf.as_mut_ptr()) };
        assert_eq!(size, 10);
        let bytes = unsafe { core::slice::from_raw_parts(buf.as_ptr(), 10) };
        assert_eq!(bytes, b"0400 0401\n");
    }
}
