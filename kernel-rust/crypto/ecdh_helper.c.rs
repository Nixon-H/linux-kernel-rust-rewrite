// SPDX-License-Identifier: GPL-2.0-or-later
//! Rust migration of `crypto/ecdh_helper.c`.
//!
//! Provides ECDH key encode/decode helpers with the same ABI and semantics as
//! the original C implementation.

use core::ffi::{c_char, c_int, c_uint, c_ushort};
use kernel::prelude::*;

/// KPP secret type for ECDH, matching `enum kpp_secret_type` in
/// `include/crypto/kpp.h`.
///
/// Value follows the standard Linux enum order:
/// `UNKNOWN = 0`, `DH = 1`, `ECDH = 2`.
const CRYPTO_KPP_SECRET_TYPE_ECDH: c_ushort = 2;

/// `struct kpp_secret` from `include/crypto/kpp.h`.
///
/// Layout must match the C definition exactly because encode/decode copy this
/// structure with raw memory operations.
#[repr(C)]
#[derive(Copy, Clone)]
struct KppSecret {
    type_: c_ushort,
    len: c_ushort,
}

/// `struct ecdh` from `include/crypto/ecdh.h`.
///
/// The C definition uses `const char *key` and `unsigned short key_size`.
/// Pointer constness does not affect layout; decode stores a pointer into the
/// caller-provided buffer (the C code casts away const).
#[repr(C)]
#[derive(Copy, Clone)]
pub struct Ecdh {
    /// Encoded key bytes.
    pub key: *const c_char,
    /// Key length in bytes.
    pub key_size: c_ushort,
}

/// Matches `ECDH_KPP_SECRET_MIN_SIZE` in C:
/// `sizeof(struct kpp_secret) + sizeof(short)`.
const ECDH_KPP_SECRET_MIN_SIZE: usize =
    core::mem::size_of::<KppSecret>() + core::mem::size_of::<c_ushort>();

/// Equivalent of the C `ecdh_pack_data()` helper.
///
/// # Safety
///
/// `dst` must be valid for writes of `sz` bytes and `src` must be valid for
/// reads of `sz` bytes. The regions must not overlap, and `dst` must be
/// advanceable by `sz` bytes within the same allocated object (or one-past).
unsafe fn ecdh_pack_data(dst: *mut u8, src: *const u8, sz: usize) -> *mut u8 {
    // SAFETY: Caller guarantees valid, non-overlapping regions of `sz` bytes.
    unsafe {
        core::ptr::copy_nonoverlapping(src, dst, sz);
    }
    // SAFETY: Caller guarantees `dst` points into a buffer large enough for the
    // packed layout, so advancing by `sz` stays within or one-past the object.
    unsafe { dst.add(sz) }
}

/// Equivalent of the C `ecdh_unpack_data()` helper.
///
/// # Safety
///
/// `dst` must be valid for writes of `sz` bytes and `src` must be valid for
/// reads of `sz` bytes. The regions must not overlap, and `src` must be
/// advanceable by `sz` bytes within the same allocated object (or one-past).
unsafe fn ecdh_unpack_data(dst: *mut u8, src: *const u8, sz: usize) -> *const u8 {
    // SAFETY: Caller guarantees valid, non-overlapping regions of `sz` bytes.
    unsafe {
        core::ptr::copy_nonoverlapping(src, dst, sz);
    }
    // SAFETY: Caller guarantees `src` points into a buffer large enough for the
    // packed layout, so advancing by `sz` stays within or one-past the object.
    unsafe { src.add(sz) }
}

/// Return the encoded key length for an ECDH key.
///
/// Matches C `crypto_ecdh_key_len()`.
///
/// # Safety
///
/// `params` must be a valid pointer to an initialized `struct ecdh`.
#[no_mangle]
pub unsafe extern "C" fn crypto_ecdh_key_len(params: *const Ecdh) -> c_uint {
    // SAFETY: Caller provides a valid `Ecdh` pointer, as required by the C API.
    let key_size = unsafe { (*params).key_size };
    (ECDH_KPP_SECRET_MIN_SIZE as c_uint) + (key_size as c_uint)
}

kernel::export_c_symbol_gpl!(crypto_ecdh_key_len);

/// Encode an ECDH key into the KPP secret format.
///
/// Matches C `crypto_ecdh_encode_key()`.
///
/// # Safety
///
/// `buf` must be writable for `len` bytes when non-null. `params` must point to
/// a valid `struct ecdh`, and `params.key` must be readable for
/// `params.key_size` bytes when encoding is performed.
#[no_mangle]
pub unsafe extern "C" fn crypto_ecdh_encode_key(
    buf: *mut c_char,
    len: c_uint,
    params: *const Ecdh,
) -> c_int {
    if buf.is_null() {
        return kernel::error::code::EINVAL.to_errno();
    }

    // SAFETY: `params` is a valid pointer per the C API contract; checked after
    // the null-buffer check to match C evaluation order.
    let expected_len = unsafe { crypto_ecdh_key_len(params) };
    if len != expected_len {
        return kernel::error::code::EINVAL.to_errno();
    }

    let secret = KppSecret {
        type_: CRYPTO_KPP_SECRET_TYPE_ECDH,
        // Matches C assignment from `unsigned int` to `unsigned short`.
        len: len as c_ushort,
    };

    let mut ptr = buf.cast::<u8>();

    // SAFETY: `buf` is non-null and `len` equals the full encoded size.
    ptr = unsafe {
        ecdh_pack_data(
            ptr,
            (&secret as *const KppSecret).cast::<u8>(),
            core::mem::size_of::<KppSecret>(),
        )
    };

    // SAFETY: `params` is valid; pack the on-struct key_size field as C does.
    let key_size_ptr = unsafe { core::ptr::addr_of!((*params).key_size) };
    // SAFETY: `ptr` is within the caller-provided buffer and `key_size_ptr`
    // points to a valid `c_ushort` field.
    ptr = unsafe {
        ecdh_pack_data(
            ptr,
            key_size_ptr.cast::<u8>(),
            core::mem::size_of::<c_ushort>(),
        )
    };

    // SAFETY: `params` is valid per the C API contract.
    let key_ptr = unsafe { (*params).key }.cast::<u8>();
    // SAFETY: `params.key_size` was validated by the length check above.
    let key_size = unsafe { (*params).key_size } as usize;
    // SAFETY: `key_ptr` is readable for `key_size` bytes and `ptr` points to
    // the remaining key area in `buf`.
    unsafe {
        let _ = ecdh_pack_data(ptr, key_ptr, key_size);
    }

    0
}

kernel::export_c_symbol_gpl!(crypto_ecdh_encode_key);

/// Decode an ECDH key from the KPP secret format.
///
/// Matches C `crypto_ecdh_decode_key()`.
///
/// On success, `params.key` points into `buf` and must not be used after `buf`
/// is no longer valid. No memory is allocated.
///
/// # Safety
///
/// `buf` must be readable for `len` bytes when non-null. `params` must point to
/// a writable `struct ecdh`.
#[no_mangle]
pub unsafe extern "C" fn crypto_ecdh_decode_key(
    buf: *const c_char,
    len: c_uint,
    params: *mut Ecdh,
) -> c_int {
    if buf.is_null() || len < (ECDH_KPP_SECRET_MIN_SIZE as c_uint) {
        return kernel::error::code::EINVAL.to_errno();
    }

    let mut ptr = buf.cast::<u8>();
    let mut secret = KppSecret { type_: 0, len: 0 };

    // SAFETY: `buf` is non-null and `len >= ECDH_KPP_SECRET_MIN_SIZE`, so the
    // secret header is present in the source buffer.
    ptr = unsafe {
        ecdh_unpack_data(
            (&mut secret as *mut KppSecret).cast::<u8>(),
            ptr,
            core::mem::size_of::<KppSecret>(),
        )
    };

    if secret.type_ != CRYPTO_KPP_SECRET_TYPE_ECDH {
        return kernel::error::code::EINVAL.to_errno();
    }

    if len < (secret.len as c_uint) {
        return kernel::error::code::EINVAL.to_errno();
    }

    // SAFETY: `params` is writable per the C API contract.
    let key_size_ptr = unsafe { core::ptr::addr_of_mut!((*params).key_size) };
    // SAFETY: `key_size_ptr` points to a writable `c_ushort` field inside
    // `params`; `ptr` points to the key_size field in the source buffer.
    ptr = unsafe {
        ecdh_unpack_data(
            key_size_ptr.cast::<u8>(),
            ptr,
            core::mem::size_of::<c_ushort>(),
        )
    };

    // SAFETY: `params.key_size` was just unpacked; `params` is valid.
    let expected = unsafe { crypto_ecdh_key_len(params.cast_const()) };
    if (secret.len as c_uint) != expected {
        return kernel::error::code::EINVAL.to_errno();
    }

    // Don't allocate memory. Set pointer to data within the given buffer.
    // SAFETY: `params` is writable per the C API contract.
    unsafe {
        (*params).key = ptr.cast::<c_char>();
    }

    0
}

kernel::export_c_symbol_gpl!(crypto_ecdh_decode_key);

#[kunit_tests(ecdh_helper_rust)]
mod tests {
    use super::*;

    fn einval() -> c_int {
        kernel::error::code::EINVAL.to_errno()
    }

    #[test]
    fn key_len_matches_formula() {
        let params = Ecdh {
            key: core::ptr::null(),
            key_size: 32,
        };
        // SAFETY: `params` is a valid initialized `Ecdh`.
        let got = unsafe { crypto_ecdh_key_len(&params as *const Ecdh) };
        let expected = (ECDH_KPP_SECRET_MIN_SIZE as c_uint) + 32;
        assert_eq!(got, expected);
    }

    #[test]
    fn round_trip() {
        let key_bytes: [u8; 32] = [
            1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23,
            24, 25, 26, 27, 28, 29, 30, 31, 32,
        ];
        let params = Ecdh {
            key: key_bytes.as_ptr().cast::<c_char>(),
            key_size: 32,
        };
        let mut buf = [0u8; 128];
        // SAFETY: `params` is valid.
        let len = unsafe { crypto_ecdh_key_len(&params as *const Ecdh) };
        // SAFETY: `buf` is writable for `len` bytes and `params` is valid.
        let ret = unsafe {
            crypto_ecdh_encode_key(buf.as_mut_ptr().cast::<c_char>(), len, &params as *const Ecdh)
        };
        assert_eq!(ret, 0);

        let mut out = Ecdh {
            key: core::ptr::null(),
            key_size: 0,
        };
        // SAFETY: `buf` contains a valid encoded key and `out` is writable.
        let ret = unsafe {
            crypto_ecdh_decode_key(buf.as_ptr().cast::<c_char>(), len, &mut out as *mut Ecdh)
        };
        assert_eq!(ret, 0);
        assert_eq!(out.key_size, 32);

        let mut i: usize = 0;
        while i < key_bytes.len() {
            // SAFETY: `out.key` points into `buf`, which is still in scope and
            // contains the encoded key bytes.
            let v = unsafe { *out.key.add(i) } as u8;
            assert_eq!(v, key_bytes[i]);
            i += 1;
        }
    }

    #[test]
    fn encode_rejects_null_buf() {
        let key_bytes: [u8; 1] = [7];
        let params = Ecdh {
            key: key_bytes.as_ptr().cast::<c_char>(),
            key_size: 1,
        };
        // SAFETY: `params` is valid; `buf` is intentionally null.
        let len = unsafe { crypto_ecdh_key_len(&params as *const Ecdh) };
        // SAFETY: null buffer is the case under test; `params` is valid.
        let ret =
            unsafe { crypto_ecdh_encode_key(core::ptr::null_mut(), len, &params as *const Ecdh) };
        assert_eq!(ret, einval());
    }

    #[test]
    fn encode_rejects_wrong_len() {
        let key_bytes: [u8; 1] = [7];
        let params = Ecdh {
            key: key_bytes.as_ptr().cast::<c_char>(),
            key_size: 1,
        };
        let mut buf = [0u8; 64];
        // SAFETY: `buf` is writable; `params` is valid; length is intentionally wrong.
        let ret = unsafe {
            crypto_ecdh_encode_key(buf.as_mut_ptr().cast::<c_char>(), 0, &params as *const Ecdh)
        };
        assert_eq!(ret, einval());
    }

    #[test]
    fn decode_rejects_null_buf() {
        let mut out = Ecdh {
            key: core::ptr::null(),
            key_size: 0,
        };
        // SAFETY: null buffer is the case under test; `out` is writable.
        let ret = unsafe { crypto_ecdh_decode_key(core::ptr::null(), 16, &mut out as *mut Ecdh) };
        assert_eq!(ret, einval());
    }

    #[test]
    fn decode_rejects_truncated_len() {
        let buf = [0u8; 2];
        let mut out = Ecdh {
            key: core::ptr::null(),
            key_size: 0,
        };
        // SAFETY: `buf` is readable for 2 bytes; `out` is writable.
        let ret = unsafe {
            crypto_ecdh_decode_key(buf.as_ptr().cast::<c_char>(), 2, &mut out as *mut Ecdh)
        };
        assert_eq!(ret, einval());
    }

    #[test]
    fn decode_rejects_wrong_type() {
        let key_bytes: [u8; 4] = [1, 2, 3, 4];
        let params = Ecdh {
            key: key_bytes.as_ptr().cast::<c_char>(),
            key_size: 4,
        };
        let mut buf = [0u8; 64];
        // SAFETY: `params` is valid.
        let len = unsafe { crypto_ecdh_key_len(&params as *const Ecdh) };
        // SAFETY: `buf` is writable for `len` bytes and `params` is valid.
        let ret = unsafe {
            crypto_ecdh_encode_key(buf.as_mut_ptr().cast::<c_char>(), len, &params as *const Ecdh)
        };
        assert_eq!(ret, 0);

        // Corrupt the secret type field (native layout, matching C memcpy).
        let bad_type: c_ushort = 99;
        // SAFETY: `buf` is large enough for the secret type field.
        unsafe {
            core::ptr::copy_nonoverlapping(
                (&bad_type as *const c_ushort).cast::<u8>(),
                buf.as_mut_ptr(),
                core::mem::size_of::<c_ushort>(),
            );
        }

        let mut out = Ecdh {
            key: core::ptr::null(),
            key_size: 0,
        };
        // SAFETY: `buf` is readable for `len` bytes; `out` is writable.
        let ret = unsafe {
            crypto_ecdh_decode_key(buf.as_ptr().cast::<c_char>(), len, &mut out as *mut Ecdh)
        };
        assert_eq!(ret, einval());
    }

    #[test]
    fn decode_rejects_secret_len_beyond_buffer() {
        let mut buf = [0u8; 64];
        let secret = KppSecret {
            type_: CRYPTO_KPP_SECRET_TYPE_ECDH,
            len: 100,
        };
        // SAFETY: `buf` is large enough for the secret header.
        unsafe {
            core::ptr::copy_nonoverlapping(
                (&secret as *const KppSecret).cast::<u8>(),
                buf.as_mut_ptr(),
                core::mem::size_of::<KppSecret>(),
            );
        }
        let mut out = Ecdh {
            key: core::ptr::null(),
            key_size: 0,
        };
        // Buffer length is 10 (>= MIN_SIZE) but secret.len claims 100.
        // SAFETY: `buf` is readable for 10 bytes; `out` is writable.
        let ret = unsafe {
            crypto_ecdh_decode_key(buf.as_ptr().cast::<c_char>(), 10, &mut out as *mut Ecdh)
        };
        assert_eq!(ret, einval());
    }

    #[test]
    fn decode_rejects_inconsistent_secret_len() {
        let mut buf = [0u8; 64];
        let secret = KppSecret {
            type_: CRYPTO_KPP_SECRET_TYPE_ECDH,
            len: 10,
        };
        let mut ptr = buf.as_mut_ptr();
        // SAFETY: `buf` is large enough for secret and key_size.
        unsafe {
            core::ptr::copy_nonoverlapping(
                (&secret as *const KppSecret).cast::<u8>(),
                ptr,
                core::mem::size_of::<KppSecret>(),
            );
            ptr = ptr.add(core::mem::size_of::<KppSecret>());
            let key_size: c_ushort = 1; // would imply total 7, but secret.len is 10
            core::ptr::copy_nonoverlapping(
                (&key_size as *const c_ushort).cast::<u8>(),
                ptr,
                core::mem::size_of::<c_ushort>(),
            );
        }
        let mut out = Ecdh {
            key: core::ptr::null(),
            key_size: 0,
        };
        // SAFETY: `buf` is readable for 10 bytes; `out` is writable.
        let ret = unsafe {
            crypto_ecdh_decode_key(buf.as_ptr().cast::<c_char>(), 10, &mut out as *mut Ecdh)
        };
        assert_eq!(ret, einval());
    }
}
