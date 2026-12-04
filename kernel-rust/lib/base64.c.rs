// SPDX-License-Identifier: GPL-2.0

//! Rust implementation of Linux's Base64 encode/decode helpers.
//!
//! The implementation preserves the upstream bit-level format, variant tables, padding behavior,
//! and malformed-input rejection. Unsafe code is confined to the type-erased C buffer ABI. No C
//! fallback implementation or C export shim is used.

use kernel::bindings;
use kernel::ffi::c_char;
use kernel::prelude::*;

const TABLES: [&[u8; 64]; 3] = [
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/",
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_",
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+,",
];

fn reverse(byte: u8, variant: usize) -> i32 {
    match byte {
        b'A'..=b'Z' => (byte - b'A') as i32,
        b'a'..=b'z' => (byte - b'a') as i32 + 26,
        b'0'..=b'9' => (byte - b'0') as i32 + 52,
        b'+' if variant != 1 => 62,
        b'/' if variant == 0 => 63,
        b',' if variant == 2 => 63,
        b'-' if variant == 1 => 62,
        b'_' if variant == 1 => 63,
        _ => -1,
    }
}

/// Encode binary data using the selected Base64 variant.
///
/// # Safety
///
/// `src` must be readable for `len` bytes and `dst` writable for the complete encoded output.
#[export]
pub unsafe extern "C" fn base64_encode(
    src: *const u8,
    len: i32,
    dst: *mut c_char,
    padding: bool,
    variant: bindings::base64_variant,
) -> i32 {
    if len < 0 || dst.is_null() || (len != 0 && src.is_null()) || variant as usize >= 3 {
        return 0;
    }
    let table = TABLES[variant as usize];
    let mut remaining = len as usize;
    let mut input = src;
    let mut out = dst;
    // SAFETY: pointers satisfy the caller contract above; all writes are sequential within the
    // output area required for the supplied input length.
    unsafe {
        while remaining >= 3 {
            let ac =
                ((*input) as u32) << 16 | ((*input.add(1)) as u32) << 8 | (*input.add(2)) as u32;
            for shift in [18, 12, 6, 0] {
                *out = table[((ac >> shift) & 0x3f) as usize] as c_char;
                out = out.add(1);
            }
            input = input.add(3);
            remaining -= 3;
        }
        if remaining == 2 {
            let ac = ((*input) as u32) << 16 | ((*input.add(1)) as u32) << 8;
            for shift in [18, 12, 6] {
                *out = table[((ac >> shift) & 0x3f) as usize] as c_char;
                out = out.add(1);
            }
            if padding {
                *out = b'=' as c_char;
                out = out.add(1);
            }
        } else if remaining == 1 {
            let ac = ((*input) as u32) << 16;
            for shift in [18, 12] {
                *out = table[((ac >> shift) & 0x3f) as usize] as c_char;
                out = out.add(1);
            }
            if padding {
                for _ in 0..2 {
                    *out = b'=' as c_char;
                    out = out.add(1);
                }
            }
        }
        out.offset_from(dst) as i32
    }
}

/// Decode a Base64 string using the selected variant.
///
/// # Safety
///
/// `src` must be readable for `len` bytes and `dst` writable for the maximum decoded output.
#[export]
pub unsafe extern "C" fn base64_decode(
    src: *const c_char,
    len: i32,
    dst: *mut u8,
    padding: bool,
    variant: bindings::base64_variant,
) -> i32 {
    if len < 0 || dst.is_null() || (len != 0 && src.is_null()) || variant as usize >= 3 {
        return -1;
    }
    let v = variant as usize;
    let mut remaining = len as usize;
    let mut input = src.cast::<u8>();
    let mut out = dst;
    let mut expect_padding = padding;
    // SAFETY: pointers satisfy the caller contract. At most three bytes are written per valid
    // four-input quantum, matching upstream output sizing.
    unsafe {
        while remaining >= 4 {
            let s = core::slice::from_raw_parts(input, 4);
            let vals = [
                reverse(s[0], v),
                reverse(s[1], v),
                reverse(s[2], v),
                reverse(s[3], v),
            ];
            let val = vals[0] << 18 | vals[1] << 12 | vals[2] << 6 | vals[3];
            if val < 0 {
                if !expect_padding || remaining != 4 || s[3] != b'=' {
                    return -1;
                }
                expect_padding = false;
                remaining = if s[2] == b'=' { 2 } else { 3 };
                break;
            }
            *out = (val >> 16) as u8;
            *out.add(1) = (val >> 8) as u8;
            *out.add(2) = val as u8;
            out = out.add(3);
            input = input.add(4);
            remaining -= 4;
        }
        if remaining == 0 {
            return out.offset_from(dst) as i32;
        }
        if expect_padding || remaining == 1 {
            return -1;
        }
        let s = core::slice::from_raw_parts(input, remaining);
        let mut val = (reverse(s[0], v) << 12) | (reverse(s[1], v) << 6);
        if remaining == 2 {
            if val & 0x800003ffu32 as i32 != 0 {
                return -1;
            }
            *out = (val >> 10) as u8;
            out = out.add(1);
        } else {
            val |= reverse(s[2], v);
            if val & 0x80000003u32 as i32 != 0 {
                return -1;
            }
            *out = (val >> 10) as u8;
            *out.add(1) = (val >> 2) as u8;
            out = out.add(2);
        }
        out.offset_from(dst) as i32
    }
}

kernel::export_c_symbol_gpl!(base64_encode);
kernel::export_c_symbol_gpl!(base64_decode);

struct Base64Module;

impl kernel::Module for Base64Module {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(Self)
    }
}

module! {
    type: Base64Module,
    name: "base64",
    authors: ["Linux kernel contributors", "Linux Rust migration contributors"],
    description: "Base64 encode/decode implemented in Rust",
    license: "GPL",
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(base64_rust)]
mod tests {
    use super::*;

    #[test]
    fn reference_vectors_match() {
        let input = b"foobar";
        let mut out = [0u8; 32];
        let encoded = unsafe { base64_encode(input.as_ptr(), 6, out.as_mut_ptr().cast(), true, 0) };
        assert_eq!(encoded, 8);
        assert_eq!(&out[..8], b"Zm9vYmFy");
        let mut decoded = [0u8; 16];
        let len =
            unsafe { base64_decode(out.as_ptr().cast(), encoded, decoded.as_mut_ptr(), true, 0) };
        assert_eq!(len, 6);
        assert_eq!(&decoded[..6], input);
    }

    #[test]
    fn unpadded_and_invalid_inputs_match_contract() {
        let mut out = [0u8; 16];
        assert_eq!(
            unsafe { base64_decode(b"Zg".as_ptr().cast(), 2, out.as_mut_ptr(), false, 0) },
            1
        );
        assert_eq!(out[0], b'f');
        assert_eq!(
            unsafe { base64_decode(b"Zg".as_ptr().cast(), 2, out.as_mut_ptr(), true, 0) },
            -1
        );
        assert_eq!(
            unsafe { base64_decode(b"Zg=".as_ptr().cast(), 3, out.as_mut_ptr(), false, 0) },
            -1
        );
        assert_eq!(
            unsafe { base64_decode(b"Z===".as_ptr().cast(), 4, out.as_mut_ptr(), true, 0) },
            -1
        );
    }
}
