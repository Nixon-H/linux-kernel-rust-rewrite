// SPDX-License-Identifier: GPL-2.0-only

//! Rust implementation of Linux's UUID/GUID byte-order and parsing helpers.
//!
//! This preserves the upstream C ABI and data layout exactly: UUID strings are examined only for
//! their first 36 bytes, no trailing NUL or end-of-string check is imposed, GUID parsing uses the
//! fixed little-endian-style byte permutation, and random generation only sets the RFC 4122
//! version/variant bits after filling the caller's buffer from the kernel random provider. There
//! is no C fallback implementation or export shim. Randomness itself remains the kernel's
//! `get_random_bytes` service, just as it was in the upstream implementation.

use kernel::bindings;
use kernel::ffi::{c_char, c_uchar, c_void};
use kernel::prelude::*;

const UUID_SIZE: usize = 16;
const UUID_STRING_LEN: usize = 36;

#[inline]
fn einval() -> i32 {
    -(bindings::EINVAL as i32)
}

/// The all-zero GUID object, with the exact upstream symbol name and data ABI.
#[allow(non_upper_case_globals)]
#[no_mangle]
pub static guid_null: bindings::guid_t = bindings::guid_t { b: [0; UUID_SIZE] };

/// The all-zero UUID object, with the exact upstream symbol name and data ABI.
#[allow(non_upper_case_globals)]
#[no_mangle]
pub static uuid_null: bindings::uuid_t = bindings::uuid_t { b: [0; UUID_SIZE] };

/// Byte permutation used when parsing the text form into a `guid_t`.
///
/// This object is globally visible for built-in C code such as vsprintf, but intentionally has no
/// export metadata because upstream does not `EXPORT_SYMBOL` it.
#[allow(non_upper_case_globals)]
#[no_mangle]
pub static guid_index: [u8; UUID_SIZE] = [3, 2, 1, 0, 5, 4, 7, 6, 8, 9, 10, 11, 12, 13, 14, 15];

/// Identity byte permutation used when parsing the text form into a `uuid_t`.
///
/// This object is globally visible for built-in C code such as vsprintf, but intentionally has no
/// export metadata because upstream does not `EXPORT_SYMBOL` it.
#[allow(non_upper_case_globals)]
#[no_mangle]
pub static uuid_index: [u8; UUID_SIZE] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];

#[inline]
fn is_xdigit(byte: u8) -> bool {
    byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte) || (b'A'..=b'F').contains(&byte)
}

#[inline]
fn hex_to_bin_value(byte: u8) -> i32 {
    match byte {
        b'0'..=b'9' => (byte - b'0') as i32,
        b'a'..=b'f' => (byte - b'a' + 10) as i32,
        b'A'..=b'F' => (byte - b'A' + 10) as i32,
        _ => -1,
    }
}

/// Fill `output` with sixteen random bytes and set the DCE variant bits.
///
/// # Safety
///
/// `output` must be writable for sixteen bytes for the duration of the call.
unsafe fn uuid_gen_common(output: *mut u8) {
    // SAFETY: the caller contract makes `output` writable for sixteen bytes.
    unsafe { bindings::get_random_bytes(output.cast::<c_void>(), UUID_SIZE) };
    // SAFETY: byte eight is inside the same writable sixteen-byte object.
    unsafe {
        let variant = output.add(8);
        *variant = (*variant & 0x3f) | 0x80;
    }
}

/// Generate a random UUID in the wire byte order.
///
/// # Safety
///
/// `uuid` must be writable for sixteen bytes. This is the historical C ABI contract.
#[export]
pub unsafe extern "C" fn generate_random_uuid(uuid: *mut c_uchar) {
    // SAFETY: the caller guarantees a writable sixteen-byte output object.
    unsafe { bindings::get_random_bytes(uuid.cast::<c_void>(), UUID_SIZE) };
    // SAFETY: bytes six and eight are inside the caller-provided sixteen-byte object.
    unsafe {
        let version = uuid.add(6);
        *version = (*version & 0x0f) | 0x40;
        let variant = uuid.add(8);
        *variant = (*variant & 0x3f) | 0x80;
    }
}

/// Generate a random GUID in the byte-swapped `guid_t` order.
///
/// # Safety
///
/// `guid` must be writable for sixteen bytes. This is the historical C ABI contract.
#[export]
pub unsafe extern "C" fn generate_random_guid(guid: *mut c_uchar) {
    // SAFETY: the caller guarantees a writable sixteen-byte output object.
    unsafe { bindings::get_random_bytes(guid.cast::<c_void>(), UUID_SIZE) };
    // SAFETY: bytes seven and eight are inside the caller-provided sixteen-byte object.
    unsafe {
        let version = guid.add(7);
        *version = (*version & 0x0f) | 0x40;
        let variant = guid.add(8);
        *variant = (*variant & 0x3f) | 0x80;
    }
}

/// Generate a random version-4 GUID.
///
/// # Safety
///
/// `u` must point to a writable `guid_t` object. This is the historical C ABI contract.
#[export]
pub unsafe extern "C" fn guid_gen(u: *mut bindings::guid_t) {
    // SAFETY: the caller guarantees that `u` is a valid writable `guid_t`; its only member is the
    // sixteen-byte array at offset zero.
    let bytes = unsafe { core::ptr::addr_of_mut!((*u).b) }.cast::<u8>();
    // SAFETY: `bytes` denotes the sixteen bytes of the caller's GUID object.
    unsafe { uuid_gen_common(bytes) };
    // SAFETY: byte seven is inside the same GUID object.
    unsafe {
        let version = bytes.add(7);
        *version = (*version & 0x0f) | 0x40;
    }
}

/// Generate a random version-4 UUID.
///
/// # Safety
///
/// `u` must point to a writable `uuid_t` object. This is the historical C ABI contract.
#[export]
pub unsafe extern "C" fn uuid_gen(u: *mut bindings::uuid_t) {
    // SAFETY: the caller guarantees that `u` is a valid writable `uuid_t`; its only member is the
    // sixteen-byte array at offset zero.
    let bytes = unsafe { core::ptr::addr_of_mut!((*u).b) }.cast::<u8>();
    // SAFETY: `bytes` denotes the sixteen bytes of the caller's UUID object.
    unsafe { uuid_gen_common(bytes) };
    // SAFETY: byte six is inside the same UUID object.
    unsafe {
        let version = bytes.add(6);
        *version = (*version & 0x0f) | 0x40;
    }
}

/// Check the fixed thirty-six-byte textual UUID shape.
///
/// Unlike a C-string validator, upstream reads exactly bytes zero through thirty-five and does
/// not inspect byte thirty-six. Therefore trailing bytes, including the presence or absence of a
/// NUL terminator, do not affect the result.
///
/// # Safety
///
/// `uuid` must be readable for at least thirty-six bytes. It need not be NUL-terminated.
#[export]
pub unsafe extern "C" fn uuid_is_valid(uuid: *const c_char) -> bool {
    for index in 0..UUID_STRING_LEN {
        // SAFETY: the caller contract makes every index below thirty-six readable.
        let byte = unsafe { *uuid.add(index) };
        if matches!(index, 8 | 13 | 18 | 23) {
            if byte != b'-' {
                return false;
            }
        } else if !is_xdigit(byte) {
            return false;
        }
    }
    true
}

/// Parse a validated textual UUID using upstream's nibble positions and output permutation.
///
/// # Safety
///
/// `uuid` must be readable for thirty-six bytes and `output` must be writable for sixteen bytes.
/// The input is intentionally read again after validation, preserving upstream behavior when the
/// memory is mutated concurrently by the caller's own threading/locking discipline.
unsafe fn uuid_parse_inner(uuid: *const c_char, output: *mut u8, permutation: &[u8; 16]) -> i32 {
    const STRING_INDEX: [usize; 16] = [0, 2, 4, 6, 9, 11, 14, 16, 19, 21, 24, 26, 28, 30, 32, 34];

    // SAFETY: the caller contract for this helper is the same as the exported parse contract.
    if !unsafe { uuid_is_valid(uuid) } {
        return einval();
    }

    for index in 0..UUID_SIZE {
        let string_index = STRING_INDEX[index];
        // SAFETY: all positions in `STRING_INDEX` plus one are below thirty-six, and the caller
        // makes those input bytes readable.
        let (hi, lo) = unsafe {
            (
                hex_to_bin_value(*uuid.add(string_index)),
                hex_to_bin_value(*uuid.add(string_index + 1)),
            )
        };
        // Upstream converts the integer nibble pair to `u8`; modular conversion also covers the
        // theoretically re-read-invalid `-1` case exactly as conversion to unsigned char does in C.
        let value = ((hi << 4) | lo) as u8;
        // SAFETY: every permutation entry is below sixteen and the output object is writable for
        // sixteen bytes.
        unsafe { *output.add(permutation[index] as usize) = value };
    }
    0
}

/// Parse textual UUID form into the byte-swapped `guid_t` representation.
///
/// # Safety
///
/// `uuid` must be readable for thirty-six bytes and `u` must point to a writable `guid_t`.
#[export]
pub unsafe extern "C" fn guid_parse(uuid: *const c_char, u: *mut bindings::guid_t) -> i32 {
    // SAFETY: the caller guarantees a valid writable GUID object; its byte array is at offset zero.
    let output = unsafe { core::ptr::addr_of_mut!((*u).b) }.cast::<u8>();
    // SAFETY: both pointers uphold the exported parse contract.
    unsafe { uuid_parse_inner(uuid, output, &guid_index) }
}

/// Parse textual UUID form into the wire-order `uuid_t` representation.
///
/// # Safety
///
/// `uuid` must be readable for thirty-six bytes and `u` must point to a writable `uuid_t`.
#[export]
pub unsafe extern "C" fn uuid_parse(uuid: *const c_char, u: *mut bindings::uuid_t) -> i32 {
    // SAFETY: the caller guarantees a valid writable UUID object; its byte array is at offset zero.
    let output = unsafe { core::ptr::addr_of_mut!((*u).b) }.cast::<u8>();
    // SAFETY: both pointers uphold the exported parse contract.
    unsafe { uuid_parse_inner(uuid, output, &uuid_index) }
}

kernel::export_c_symbol!(guid_null);
kernel::export_c_symbol!(uuid_null);
kernel::export_c_symbol!(generate_random_uuid);
kernel::export_c_symbol!(generate_random_guid);
kernel::export_c_symbol_gpl!(guid_gen);
kernel::export_c_symbol_gpl!(uuid_gen);
kernel::export_c_symbol!(uuid_is_valid);
kernel::export_c_symbol!(guid_parse);
kernel::export_c_symbol!(uuid_parse);

struct UuidModule;

impl kernel::Module for UuidModule {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(Self)
    }
}

module! {
    type: UuidModule,
    name: "uuid",
    authors: ["Linux kernel contributors", "Linux Rust migration contributors"],
    description: "UUID/GUID generation, validation, and parsing implemented in Rust",
    license: "GPL",
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(uuid_rust)]
mod tests {
    use super::*;

    fn cptr(bytes: &[u8]) -> *const c_char {
        bytes.as_ptr().cast()
    }

    const VALID_GUID_BYTES: [u8; 16] = [
        0x95, 0x49, 0x3f, 0xc3, 0x01, 0x37, 0x0e, 0x45, 0x9f, 0xbf, 0x20, 0x6a, 0x2e, 0x98, 0xe5,
        0x76,
    ];
    const VALID_UUID_BYTES: [u8; 16] = [
        0xc3, 0x3f, 0x49, 0x95, 0x37, 0x01, 0x45, 0x0e, 0x9f, 0xbf, 0x20, 0x6a, 0x2e, 0x98, 0xe5,
        0x76,
    ];

    #[test]
    fn null_objects_and_index_permutations_match_upstream() {
        assert_eq!(guid_null.b, [0; 16]);
        assert_eq!(uuid_null.b, [0; 16]);
        assert_eq!(
            guid_index,
            [3, 2, 1, 0, 5, 4, 7, 6, 8, 9, 10, 11, 12, 13, 14, 15]
        );
        assert_eq!(
            uuid_index,
            [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15]
        );
    }

    #[test]
    fn valid_parse_vectors_match_guid_and_uuid_byte_order() {
        let cases: [(&[u8], [u8; 16], [u8; 16]); 3] = [
            (
                b"c33f4995-3701-450e-9fbf-206a2e98e576\0",
                VALID_GUID_BYTES,
                VALID_UUID_BYTES,
            ),
            (
                b"64b4371c-77c1-48f9-8221-29f054fc023b\0",
                [
                    0x1c, 0x37, 0xb4, 0x64, 0xc1, 0x77, 0xf9, 0x48, 0x82, 0x21, 0x29, 0xf0, 0x54,
                    0xfc, 0x02, 0x3b,
                ],
                [
                    0x64, 0xb4, 0x37, 0x1c, 0x77, 0xc1, 0x48, 0xf9, 0x82, 0x21, 0x29, 0xf0, 0x54,
                    0xfc, 0x02, 0x3b,
                ],
            ),
            (
                b"0cb4ddff-a545-4401-9d06-688af53e7f84\0",
                [
                    0xff, 0xdd, 0xb4, 0x0c, 0x45, 0xa5, 0x01, 0x44, 0x9d, 0x06, 0x68, 0x8a, 0xf5,
                    0x3e, 0x7f, 0x84,
                ],
                [
                    0x0c, 0xb4, 0xdd, 0xff, 0xa5, 0x45, 0x44, 0x01, 0x9d, 0x06, 0x68, 0x8a, 0xf5,
                    0x3e, 0x7f, 0x84,
                ],
            ),
        ];

        for (text, guid_expected, uuid_expected) in cases {
            let mut guid = bindings::guid_t::default();
            let mut uuid = bindings::uuid_t::default();
            assert_eq!(unsafe { guid_parse(cptr(text), &mut guid) }, 0);
            assert_eq!(unsafe { uuid_parse(cptr(text), &mut uuid) }, 0);
            assert_eq!(guid.b, guid_expected);
            assert_eq!(uuid.b, uuid_expected);
        }
    }

    #[test]
    fn uppercase_and_trailing_bytes_are_accepted_exactly_like_upstream() {
        let text = b"C33F4995-3701-450E-9FBF-206A2E98E576 trailing text is not inspected\0";
        assert!(unsafe { uuid_is_valid(cptr(text)) });
        let mut uuid = bindings::uuid_t::default();
        assert_eq!(unsafe { uuid_parse(cptr(text), &mut uuid) }, 0);
        assert_eq!(uuid.b, VALID_UUID_BYTES);
    }

    #[test]
    fn input_need_not_be_nul_terminated() {
        let text = *b"c33f4995-3701-450e-9fbf-206a2e98e576";
        assert!(unsafe { uuid_is_valid(cptr(&text)) });
        let mut uuid = bindings::uuid_t::default();
        assert_eq!(unsafe { uuid_parse(cptr(&text), &mut uuid) }, 0);
        assert_eq!(uuid.b, VALID_UUID_BYTES);
    }

    #[test]
    fn malformed_strings_fail_without_touching_the_output_object() {
        let invalid: [&[u8]; 7] = [
            b"c33f4995-3701-450e-9fbf206a2e98e576 \0",
            b"64b4371c-77c1-48f9-8221-29f054XX023b\0",
            b"0cb4ddff-a545-4401-9d06-688af53e\0",
            b"c33f4995g3701-450e-9fbf-206a2e98e576\0",
            b"c33f4995-3701-450e-9fbf-206a2e98e57\0",
            b"\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0",
            b"------------------------------------\0",
        ];

        for text in invalid {
            let mut guid = bindings::guid_t { b: [0xaa; 16] };
            let mut uuid = bindings::uuid_t { b: [0x55; 16] };
            assert_eq!(unsafe { guid_parse(cptr(text), &mut guid) }, einval());
            assert_eq!(unsafe { uuid_parse(cptr(text), &mut uuid) }, einval());
            assert_eq!(guid.b, [0xaa; 16]);
            assert_eq!(uuid.b, [0x55; 16]);
        }
    }

    #[test]
    fn generation_entry_points_set_rfc4122_version_and_dce_variant_bits() {
        for _ in 0..8 {
            let mut uuid_bytes = [0u8; 16];
            unsafe { generate_random_uuid(uuid_bytes.as_mut_ptr()) };
            assert_eq!(uuid_bytes[6] & 0xf0, 0x40);
            assert_eq!(uuid_bytes[8] & 0xc0, 0x80);

            let mut guid_bytes = [0u8; 16];
            unsafe { generate_random_guid(guid_bytes.as_mut_ptr()) };
            assert_eq!(guid_bytes[7] & 0xf0, 0x40);
            assert_eq!(guid_bytes[8] & 0xc0, 0x80);

            let mut uuid = bindings::uuid_t::default();
            unsafe { uuid_gen(&mut uuid) };
            assert_eq!(uuid.b[6] & 0xf0, 0x40);
            assert_eq!(uuid.b[8] & 0xc0, 0x80);

            let mut guid = bindings::guid_t::default();
            unsafe { guid_gen(&mut guid) };
            assert_eq!(guid.b[7] & 0xf0, 0x40);
            assert_eq!(guid.b[8] & 0xc0, 0x80);
        }
    }
}
