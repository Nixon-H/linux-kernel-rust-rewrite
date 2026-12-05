// SPDX-License-Identifier: GPL-2.0-or-later
/*
 * Hash Info: Hash algorithms information
 *
 * Copyright (c) 2013 Dmitry Kasatkin <d.kasatkin@samsung.com>
 * Copyright (c) 2026 Rust migration
 */

//! Hash algorithm names and digest-size tables.

use core::ffi::{c_char, c_int};

use kernel::prelude::*;

// Digest size constants (mirrors include/crypto/hash_info.h and crypto headers).
const MD5_DIGEST_SIZE: c_int = 16;
const SHA1_DIGEST_SIZE: c_int = 20;
const RMD128_DIGEST_SIZE: c_int = 16;
const RMD160_DIGEST_SIZE: c_int = 20;
const RMD256_DIGEST_SIZE: c_int = 32;
const RMD320_DIGEST_SIZE: c_int = 40;
const SHA224_DIGEST_SIZE: c_int = 28;
const SHA256_DIGEST_SIZE: c_int = 32;
const SHA384_DIGEST_SIZE: c_int = 48;
const SHA512_DIGEST_SIZE: c_int = 64;
const WP256_DIGEST_SIZE: c_int = 32;
const WP384_DIGEST_SIZE: c_int = 48;
const WP512_DIGEST_SIZE: c_int = 64;
const TGR128_DIGEST_SIZE: c_int = 16;
const TGR160_DIGEST_SIZE: c_int = 20;
const TGR192_DIGEST_SIZE: c_int = 24;
const SM3256_DIGEST_SIZE: c_int = 32;
const STREEBOG256_DIGEST_SIZE: c_int = 32;
const STREEBOG512_DIGEST_SIZE: c_int = 64;
const SHA3_256_DIGEST_SIZE: c_int = 32;
const SHA3_384_DIGEST_SIZE: c_int = 48;
const SHA3_512_DIGEST_SIZE: c_int = 64;

// Hash algorithm indices (mirrors uapi/linux/hash_info.h values used by this file).
const HASH_ALGO_MD4: usize = 0;
const HASH_ALGO_MD5: usize = 1;
const HASH_ALGO_SHA1: usize = 2;
const HASH_ALGO_RIPE_MD_160: usize = 3;
const HASH_ALGO_SHA256: usize = 4;
const HASH_ALGO_SHA384: usize = 5;
const HASH_ALGO_SHA512: usize = 6;
const HASH_ALGO_SHA224: usize = 7;
const HASH_ALGO_RIPE_MD_128: usize = 8;
const HASH_ALGO_RIPE_MD_256: usize = 9;
const HASH_ALGO_RIPE_MD_320: usize = 10;
const HASH_ALGO_WP_256: usize = 11;
const HASH_ALGO_WP_384: usize = 12;
const HASH_ALGO_WP_512: usize = 13;
const HASH_ALGO_TGR_128: usize = 14;
const HASH_ALGO_TGR_160: usize = 15;
const HASH_ALGO_TGR_192: usize = 16;
const HASH_ALGO_SM3_256: usize = 17;
const HASH_ALGO_STREEBOG_256: usize = 18;
const HASH_ALGO_STREEBOG_512: usize = 19;
const HASH_ALGO_SHA3_256: usize = 20;
const HASH_ALGO_SHA3_384: usize = 21;
const HASH_ALGO_SHA3_512: usize = 22;
// Verified against uapi/linux/hash_info.h layout used here: indices 0..22 with
// HASH_ALGO__LAST == 23 (MD4 through SHA3-512).
const HASH_ALGO__LAST: usize = 23;

/// Transparent wrapper allowing a static array of C string pointers.
#[repr(transparent)]
pub struct HashAlgoNameTable {
    /// The NUL-terminated algorithm names, indexed by HASH_ALGO_*.
    pub entries: [*const c_char; HASH_ALGO__LAST],
}

// SAFETY: every entry points to a `'static` C string literal; the table is never mutated.
unsafe impl Sync for HashAlgoNameTable {}

/// Hash algorithm name table.
///
/// Preserves exact names and exact indexed positions as in `lib/crypto/hash_info.c`.
/// This is a GPL-exported symbol in C (`EXPORT_SYMBOL_GPL(hash_algo_name)`).
#[no_mangle]
pub static hash_algo_name: HashAlgoNameTable = HashAlgoNameTable { entries: [
    c"md4".as_ptr(),
    c"md5".as_ptr(),
    c"sha1".as_ptr(),
    c"rmd160".as_ptr(),
    c"sha256".as_ptr(),
    c"sha384".as_ptr(),
    c"sha512".as_ptr(),
    c"sha224".as_ptr(),
    c"rmd128".as_ptr(),
    c"rmd256".as_ptr(),
    c"rmd320".as_ptr(),
    c"wp256".as_ptr(),
    c"wp384".as_ptr(),
    c"wp512".as_ptr(),
    c"tgr128".as_ptr(),
    c"tgr160".as_ptr(),
    c"tgr192".as_ptr(),
    c"sm3".as_ptr(),
    c"streebog256".as_ptr(),
    c"streebog512".as_ptr(),
    c"sha3-256".as_ptr(),
    c"sha3-384".as_ptr(),
    c"sha3-512".as_ptr(),
] };

kernel::export_c_symbol_gpl!(hash_algo_name);

/// Hash algorithm digest size table (in bytes).
///
/// Preserves exact values and exact indexed positions as in `lib/crypto/hash_info.c`.
/// This is a GPL-exported symbol in C (`EXPORT_SYMBOL_GPL(hash_digest_size)`).
#[no_mangle]
pub static hash_digest_size: [c_int; HASH_ALGO__LAST] = [
    MD5_DIGEST_SIZE,    // md4
    MD5_DIGEST_SIZE,    // md5
    SHA1_DIGEST_SIZE,
    RMD160_DIGEST_SIZE,
    SHA256_DIGEST_SIZE,
    SHA384_DIGEST_SIZE,
    SHA512_DIGEST_SIZE,
    SHA224_DIGEST_SIZE,
    RMD128_DIGEST_SIZE,
    RMD256_DIGEST_SIZE,
    RMD320_DIGEST_SIZE,
    WP256_DIGEST_SIZE,
    WP384_DIGEST_SIZE,
    WP512_DIGEST_SIZE,
    TGR128_DIGEST_SIZE,
    TGR160_DIGEST_SIZE,
    TGR192_DIGEST_SIZE,
    SM3256_DIGEST_SIZE,
    STREEBOG256_DIGEST_SIZE,
    STREEBOG512_DIGEST_SIZE,
    SHA3_256_DIGEST_SIZE,
    SHA3_384_DIGEST_SIZE,
    SHA3_512_DIGEST_SIZE,
];

kernel::export_c_symbol_gpl!(hash_digest_size);

#[kunit_tests(hash_info_rust)]
mod tests {
    use super::*;
    use core::ffi::CStr;

    #[test]
    fn test_hash_algo_name_all_entries() {
        unsafe {
            assert_eq!(
                CStr::from_ptr(hash_algo_name.entries[HASH_ALGO_MD4]).to_bytes(),
                b"md4"
            );
            assert_eq!(
                CStr::from_ptr(hash_algo_name.entries[HASH_ALGO_MD5]).to_bytes(),
                b"md5"
            );
            assert_eq!(
                CStr::from_ptr(hash_algo_name.entries[HASH_ALGO_SHA1]).to_bytes(),
                b"sha1"
            );
            assert_eq!(
                CStr::from_ptr(hash_algo_name.entries[HASH_ALGO_RIPE_MD_160]).to_bytes(),
                b"rmd160"
            );
            assert_eq!(
                CStr::from_ptr(hash_algo_name.entries[HASH_ALGO_SHA256]).to_bytes(),
                b"sha256"
            );
            assert_eq!(
                CStr::from_ptr(hash_algo_name.entries[HASH_ALGO_SHA384]).to_bytes(),
                b"sha384"
            );
            assert_eq!(
                CStr::from_ptr(hash_algo_name.entries[HASH_ALGO_SHA512]).to_bytes(),
                b"sha512"
            );
            assert_eq!(
                CStr::from_ptr(hash_algo_name.entries[HASH_ALGO_SHA224]).to_bytes(),
                b"sha224"
            );
            assert_eq!(
                CStr::from_ptr(hash_algo_name.entries[HASH_ALGO_RIPE_MD_128]).to_bytes(),
                b"rmd128"
            );
            assert_eq!(
                CStr::from_ptr(hash_algo_name.entries[HASH_ALGO_RIPE_MD_256]).to_bytes(),
                b"rmd256"
            );
            assert_eq!(
                CStr::from_ptr(hash_algo_name.entries[HASH_ALGO_RIPE_MD_320]).to_bytes(),
                b"rmd320"
            );
            assert_eq!(
                CStr::from_ptr(hash_algo_name.entries[HASH_ALGO_WP_256]).to_bytes(),
                b"wp256"
            );
            assert_eq!(
                CStr::from_ptr(hash_algo_name.entries[HASH_ALGO_WP_384]).to_bytes(),
                b"wp384"
            );
            assert_eq!(
                CStr::from_ptr(hash_algo_name.entries[HASH_ALGO_WP_512]).to_bytes(),
                b"wp512"
            );
            assert_eq!(
                CStr::from_ptr(hash_algo_name.entries[HASH_ALGO_TGR_128]).to_bytes(),
                b"tgr128"
            );
            assert_eq!(
                CStr::from_ptr(hash_algo_name.entries[HASH_ALGO_TGR_160]).to_bytes(),
                b"tgr160"
            );
            assert_eq!(
                CStr::from_ptr(hash_algo_name.entries[HASH_ALGO_TGR_192]).to_bytes(),
                b"tgr192"
            );
            assert_eq!(
                CStr::from_ptr(hash_algo_name.entries[HASH_ALGO_SM3_256]).to_bytes(),
                b"sm3"
            );
            assert_eq!(
                CStr::from_ptr(hash_algo_name.entries[HASH_ALGO_STREEBOG_256]).to_bytes(),
                b"streebog256"
            );
            assert_eq!(
                CStr::from_ptr(hash_algo_name.entries[HASH_ALGO_STREEBOG_512]).to_bytes(),
                b"streebog512"
            );
            assert_eq!(
                CStr::from_ptr(hash_algo_name.entries[HASH_ALGO_SHA3_256]).to_bytes(),
                b"sha3-256"
            );
            assert_eq!(
                CStr::from_ptr(hash_algo_name.entries[HASH_ALGO_SHA3_384]).to_bytes(),
                b"sha3-384"
            );
            assert_eq!(
                CStr::from_ptr(hash_algo_name.entries[HASH_ALGO_SHA3_512]).to_bytes(),
                b"sha3-512"
            );
        }
    }

    #[test]
    fn test_hash_digest_size_all_entries() {
        assert_eq!(hash_digest_size[HASH_ALGO_MD4], MD5_DIGEST_SIZE);
        assert_eq!(hash_digest_size[HASH_ALGO_MD5], MD5_DIGEST_SIZE);
        assert_eq!(hash_digest_size[HASH_ALGO_SHA1], SHA1_DIGEST_SIZE);
        assert_eq!(hash_digest_size[HASH_ALGO_RIPE_MD_160], RMD160_DIGEST_SIZE);
        assert_eq!(hash_digest_size[HASH_ALGO_SHA256], SHA256_DIGEST_SIZE);
        assert_eq!(hash_digest_size[HASH_ALGO_SHA384], SHA384_DIGEST_SIZE);
        assert_eq!(hash_digest_size[HASH_ALGO_SHA512], SHA512_DIGEST_SIZE);
        assert_eq!(hash_digest_size[HASH_ALGO_SHA224], SHA224_DIGEST_SIZE);
        assert_eq!(hash_digest_size[HASH_ALGO_RIPE_MD_128], RMD128_DIGEST_SIZE);
        assert_eq!(hash_digest_size[HASH_ALGO_RIPE_MD_256], RMD256_DIGEST_SIZE);
        assert_eq!(hash_digest_size[HASH_ALGO_RIPE_MD_320], RMD320_DIGEST_SIZE);
        assert_eq!(hash_digest_size[HASH_ALGO_WP_256], WP256_DIGEST_SIZE);
        assert_eq!(hash_digest_size[HASH_ALGO_WP_384], WP384_DIGEST_SIZE);
        assert_eq!(hash_digest_size[HASH_ALGO_WP_512], WP512_DIGEST_SIZE);
        assert_eq!(hash_digest_size[HASH_ALGO_TGR_128], TGR128_DIGEST_SIZE);
        assert_eq!(hash_digest_size[HASH_ALGO_TGR_160], TGR160_DIGEST_SIZE);
        assert_eq!(hash_digest_size[HASH_ALGO_TGR_192], TGR192_DIGEST_SIZE);
        assert_eq!(hash_digest_size[HASH_ALGO_SM3_256], SM3256_DIGEST_SIZE);
        assert_eq!(hash_digest_size[HASH_ALGO_STREEBOG_256], STREEBOG256_DIGEST_SIZE);
        assert_eq!(hash_digest_size[HASH_ALGO_STREEBOG_512], STREEBOG512_DIGEST_SIZE);
        assert_eq!(hash_digest_size[HASH_ALGO_SHA3_256], SHA3_256_DIGEST_SIZE);
        assert_eq!(hash_digest_size[HASH_ALGO_SHA3_384], SHA3_384_DIGEST_SIZE);
        assert_eq!(hash_digest_size[HASH_ALGO_SHA3_512], SHA3_512_DIGEST_SIZE);
    }

    #[test]
    fn test_hash_tables_boundary_indices() {
        unsafe {
            assert_eq!(CStr::from_ptr(hash_algo_name.entries[0]).to_bytes(), b"md4");
        }
        assert_eq!(hash_digest_size[0], MD5_DIGEST_SIZE);

        let last = HASH_ALGO__LAST - 1;
        unsafe {
            assert_eq!(CStr::from_ptr(hash_algo_name.entries[last]).to_bytes(), b"sha3-512");
        }
        assert_eq!(hash_digest_size[last], SHA3_512_DIGEST_SIZE);
    }
}
