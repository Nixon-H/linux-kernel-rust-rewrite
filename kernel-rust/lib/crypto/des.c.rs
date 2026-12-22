// SPDX-License-Identifier: GPL-2.0-or-later
/*
 * Cryptographic API.
 *
 * DES & Triple DES EDE Cipher Algorithms.
 *
 * Copyright (c) 2005 Dag Arne Osvik <da@osvik.no>
 *
 * Pure-Rust migration of `lib/crypto/des.c` (Linux 7.3.7), including the
 * `des3_ede_verify_key` static-inline semantics of `<crypto/internal/des.h>`
 * exactly where upstream inlines them. No arch acceleration exists upstream
 * for this file; nothing is omitted.
 *
 * Integration binding: `rust/helpers/fips.c` provides
 * `rust_helper_crypto_fips_enabled()`, which evaluates the C `fips_enabled`
 * state and returns it as a C `int` -- the exported `int fips_enabled` when
 * `CONFIG_CRYPTO_FIPS=y`, otherwise the constant `0` that `<linux/fips.h>`
 * substitutes. The bindgen helper pipeline strips the `rust_helper_` prefix,
 * so the Rust call below uses `bindings::crypto_fips_enabled()`.
 */

//! DES & Triple DES EDE cipher algorithms.

use kernel::bindings;
use kernel::ffi::{c_int, c_uint};
use kernel::prelude::*;

const DES_KEY_SIZE: usize = 8;
const DES_EXPKEY_WORDS: usize = 32;
#[allow(dead_code)]
const DES_BLOCK_SIZE: usize = 8;

const DES3_EDE_KEY_SIZE: usize = 3 * DES_KEY_SIZE;
const DES3_EDE_EXPKEY_WORDS: usize = 3 * DES_EXPKEY_WORDS;
#[allow(dead_code)]
const DES3_EDE_BLOCK_SIZE: usize = DES_BLOCK_SIZE;

/* Negative errno returns, matching the upstream `-EINVAL`/`-ENOKEY` ABI.
 * The `bindings::` constants are positive; the negation is applied once here,
 * so these values are already negative and must be returned as-is. */
const EINVAL: c_int = -(bindings::EINVAL as c_int);
const ENOKEY: c_int = -(bindings::ENOKEY as c_int);

/// C `struct des_ctx` from `<crypto/des.h>`.
#[allow(non_camel_case_types)]
#[repr(C)]
#[derive(Copy, Clone)]
pub struct des_ctx {
    expkey: [u32; DES_EXPKEY_WORDS],
}

/// C `struct des3_ede_ctx` from `<crypto/des.h>`.
#[allow(non_camel_case_types)]
#[repr(C)]
#[derive(Copy, Clone)]
pub struct des3_ede_ctx {
    expkey: [u32; DES3_EDE_EXPKEY_WORDS],
}

const _: () = {
    assert!(DES_KEY_SIZE == 8);
    assert!(DES_EXPKEY_WORDS == 32);
    assert!(DES_BLOCK_SIZE == 8);
    assert!(DES3_EDE_KEY_SIZE == 24);
    assert!(DES3_EDE_EXPKEY_WORDS == 96);
    assert!(DES3_EDE_BLOCK_SIZE == 8);
    assert!(core::mem::size_of::<des_ctx>() == 4 * DES_EXPKEY_WORDS);
    assert!(core::mem::size_of::<des3_ede_ctx>() == 4 * DES3_EDE_EXPKEY_WORDS);
};

/// Read the kernel FIPS mode flag, transcribing the C `fips_enabled` access.
///
/// See the file header for the binding expectation; the helper is a pure read
/// of boot-time kernel state.
#[inline(always)]
fn fips_enabled() -> bool {
    // SAFETY: the expected helper only reads the kernel's FIPS state; it is
    // safe to call from any context and has no side effects.
    unsafe { bindings::crypto_fips_enabled() != 0 }
}

#[inline(always)]
unsafe fn get_unaligned_le32(ptr: *const u8) -> u32 {
    // SAFETY: the caller guarantees `ptr` is valid for reading 4 bytes.
    unsafe {
        let mut bytes = [0u8; 4];
        core::ptr::copy_nonoverlapping(ptr, bytes.as_mut_ptr(), 4);
        u32::from_le_bytes(bytes)
    }
}

#[inline(always)]
unsafe fn put_unaligned_le32(val: u32, ptr: *mut u8) {
    // SAFETY: the caller guarantees `ptr` is valid for writing 4 bytes.
    unsafe {
        let bytes = val.to_le_bytes();
        core::ptr::copy_nonoverlapping(bytes.as_ptr(), ptr, 4);
    }
}

/* Lookup tables for key expansion */
static PC1: [u8; 256] = [
    0x00, 0x00, 0x40, 0x04, 0x10, 0x10, 0x50, 0x14,
    0x04, 0x40, 0x44, 0x44, 0x14, 0x50, 0x54, 0x54,
    0x02, 0x02, 0x42, 0x06, 0x12, 0x12, 0x52, 0x16,
    0x06, 0x42, 0x46, 0x46, 0x16, 0x52, 0x56, 0x56,
    0x80, 0x08, 0xc0, 0x0c, 0x90, 0x18, 0xd0, 0x1c,
    0x84, 0x48, 0xc4, 0x4c, 0x94, 0x58, 0xd4, 0x5c,
    0x82, 0x0a, 0xc2, 0x0e, 0x92, 0x1a, 0xd2, 0x1e,
    0x86, 0x4a, 0xc6, 0x4e, 0x96, 0x5a, 0xd6, 0x5e,
    0x20, 0x20, 0x60, 0x24, 0x30, 0x30, 0x70, 0x34,
    0x24, 0x60, 0x64, 0x64, 0x34, 0x70, 0x74, 0x74,
    0x22, 0x22, 0x62, 0x26, 0x32, 0x32, 0x72, 0x36,
    0x26, 0x62, 0x66, 0x66, 0x36, 0x72, 0x76, 0x76,
    0xa0, 0x28, 0xe0, 0x2c, 0xb0, 0x38, 0xf0, 0x3c,
    0xa4, 0x68, 0xe4, 0x6c, 0xb4, 0x78, 0xf4, 0x7c,
    0xa2, 0x2a, 0xe2, 0x2e, 0xb2, 0x3a, 0xf2, 0x3e,
    0xa6, 0x6a, 0xe6, 0x6e, 0xb6, 0x7a, 0xf6, 0x7e,
    0x08, 0x80, 0x48, 0x84, 0x18, 0x90, 0x58, 0x94,
    0x0c, 0xc0, 0x4c, 0xc4, 0x1c, 0xd0, 0x5c, 0xd4,
    0x0a, 0x82, 0x4a, 0x86, 0x1a, 0x92, 0x5a, 0x96,
    0x0e, 0xc2, 0x4e, 0xc6, 0x1e, 0xd2, 0x5e, 0xd6,
    0x88, 0x88, 0xc8, 0x8c, 0x98, 0x98, 0xd8, 0x9c,
    0x8c, 0xc8, 0xcc, 0xcc, 0x9c, 0xd8, 0xdc, 0xdc,
    0x8a, 0x8a, 0xca, 0x8e, 0x9a, 0x9a, 0xda, 0x9e,
    0x8e, 0xca, 0xce, 0xce, 0x9e, 0xda, 0xde, 0xde,
    0x28, 0xa0, 0x68, 0xa4, 0x38, 0xb0, 0x78, 0xb4,
    0x2c, 0xe0, 0x6c, 0xe4, 0x3c, 0xf0, 0x7c, 0xf4,
    0x2a, 0xa2, 0x6a, 0xa6, 0x3a, 0xb2, 0x7a, 0xb6,
    0x2e, 0xe2, 0x6e, 0xe6, 0x3e, 0xf2, 0x7e, 0xf6,
    0xa8, 0xa8, 0xe8, 0xac, 0xb8, 0xb8, 0xf8, 0xbc,
    0xac, 0xe8, 0xec, 0xec, 0xbc, 0xf8, 0xfc, 0xfc,
    0xaa, 0xaa, 0xea, 0xae, 0xba, 0xba, 0xfa, 0xbe,
    0xae, 0xea, 0xee, 0xee, 0xbe, 0xfa, 0xfe, 0xfe,
];

static RS: [u8; 256] = [
    0x00, 0x00, 0x80, 0x80, 0x02, 0x02, 0x82, 0x82,
    0x04, 0x04, 0x84, 0x84, 0x06, 0x06, 0x86, 0x86,
    0x08, 0x08, 0x88, 0x88, 0x0a, 0x0a, 0x8a, 0x8a,
    0x0c, 0x0c, 0x8c, 0x8c, 0x0e, 0x0e, 0x8e, 0x8e,
    0x10, 0x10, 0x90, 0x90, 0x12, 0x12, 0x92, 0x92,
    0x14, 0x14, 0x94, 0x94, 0x16, 0x16, 0x96, 0x96,
    0x18, 0x18, 0x98, 0x98, 0x1a, 0x1a, 0x9a, 0x9a,
    0x1c, 0x1c, 0x9c, 0x9c, 0x1e, 0x1e, 0x9e, 0x9e,
    0x20, 0x20, 0xa0, 0xa0, 0x22, 0x22, 0xa2, 0xa2,
    0x24, 0x24, 0xa4, 0xa4, 0x26, 0x26, 0xa6, 0xa6,
    0x28, 0x28, 0xa8, 0xa8, 0x2a, 0x2a, 0xaa, 0xaa,
    0x2c, 0x2c, 0xac, 0xac, 0x2e, 0x2e, 0xae, 0xae,
    0x30, 0x30, 0xb0, 0xb0, 0x32, 0x32, 0xb2, 0xb2,
    0x34, 0x34, 0xb4, 0xb4, 0x36, 0x36, 0xb6, 0xb6,
    0x38, 0x38, 0xb8, 0xb8, 0x3a, 0x3a, 0xba, 0xba,
    0x3c, 0x3c, 0xbc, 0xbc, 0x3e, 0x3e, 0xbe, 0xbe,
    0x40, 0x40, 0xc0, 0xc0, 0x42, 0x42, 0xc2, 0xc2,
    0x44, 0x44, 0xc4, 0xc4, 0x46, 0x46, 0xc6, 0xc6,
    0x48, 0x48, 0xc8, 0xc8, 0x4a, 0x4a, 0xca, 0xca,
    0x4c, 0x4c, 0xcc, 0xcc, 0x4e, 0x4e, 0xce, 0xce,
    0x50, 0x50, 0xd0, 0xd0, 0x52, 0x52, 0xd2, 0xd2,
    0x54, 0x54, 0xd4, 0xd4, 0x56, 0x56, 0xd6, 0xd6,
    0x58, 0x58, 0xd8, 0xd8, 0x5a, 0x5a, 0xda, 0xda,
    0x5c, 0x5c, 0xdc, 0xdc, 0x5e, 0x5e, 0xde, 0xde,
    0x60, 0x60, 0xe0, 0xe0, 0x62, 0x62, 0xe2, 0xe2,
    0x64, 0x64, 0xe4, 0xe4, 0x66, 0x66, 0xe6, 0xe6,
    0x68, 0x68, 0xe8, 0xe8, 0x6a, 0x6a, 0xea, 0xea,
    0x6c, 0x6c, 0xec, 0xec, 0x6e, 0x6e, 0xee, 0xee,
    0x70, 0x70, 0xf0, 0xf0, 0x72, 0x72, 0xf2, 0xf2,
    0x74, 0x74, 0xf4, 0xf4, 0x76, 0x76, 0xf6, 0xf6,
    0x78, 0x78, 0xf8, 0xf8, 0x7a, 0x7a, 0xfa, 0xfa,
    0x7c, 0x7c, 0xfc, 0xfc, 0x7e, 0x7e, 0xfe, 0xfe,
];

static PC2: [u32; 1024] = [
    0x00000000, 0x00000000, 0x00000000, 0x00000000,
    0x00040000, 0x00000000, 0x04000000, 0x00100000,
    0x00400000, 0x00000008, 0x00000800, 0x40000000,
    0x00440000, 0x00000008, 0x04000800, 0x40100000,
    0x00000400, 0x00000020, 0x08000000, 0x00000100,
    0x00040400, 0x00000020, 0x0c000000, 0x00100100,
    0x00400400, 0x00000028, 0x08000800, 0x40000100,
    0x00440400, 0x00000028, 0x0c000800, 0x40100100,
    0x80000000, 0x00000010, 0x00000000, 0x00800000,
    0x80040000, 0x00000010, 0x04000000, 0x00900000,
    0x80400000, 0x00000018, 0x00000800, 0x40800000,
    0x80440000, 0x00000018, 0x04000800, 0x40900000,
    0x80000400, 0x00000030, 0x08000000, 0x00800100,
    0x80040400, 0x00000030, 0x0c000000, 0x00900100,
    0x80400400, 0x00000038, 0x08000800, 0x40800100,
    0x80440400, 0x00000038, 0x0c000800, 0x40900100,
    0x10000000, 0x00000000, 0x00200000, 0x00001000,
    0x10040000, 0x00000000, 0x04200000, 0x00101000,
    0x10400000, 0x00000008, 0x00200800, 0x40001000,
    0x10440000, 0x00000008, 0x04200800, 0x40101000,
    0x10000400, 0x00000020, 0x08200000, 0x00001100,
    0x10040400, 0x00000020, 0x0c200000, 0x00101100,
    0x10400400, 0x00000028, 0x08200800, 0x40001100,
    0x10440400, 0x00000028, 0x0c200800, 0x40101100,
    0x90000000, 0x00000010, 0x00200000, 0x00801000,
    0x90040000, 0x00000010, 0x04200000, 0x00901000,
    0x90400000, 0x00000018, 0x00200800, 0x40801000,
    0x90440000, 0x00000018, 0x04200800, 0x40901000,
    0x90000400, 0x00000030, 0x08200000, 0x00801100,
    0x90040400, 0x00000030, 0x0c200000, 0x00901100,
    0x90400400, 0x00000038, 0x08200800, 0x40801100,
    0x90440400, 0x00000038, 0x0c200800, 0x40901100,
    0x00000200, 0x00080000, 0x00000000, 0x00000004,
    0x00040200, 0x00080000, 0x04000000, 0x00100004,
    0x00400200, 0x00080008, 0x00000800, 0x40000004,
    0x00440200, 0x00080008, 0x04000800, 0x40100004,
    0x00000600, 0x00080020, 0x08000000, 0x00000104,
    0x00040600, 0x00080020, 0x0c000000, 0x00100104,
    0x00400600, 0x00080028, 0x08000800, 0x40000104,
    0x00440600, 0x00080028, 0x0c000800, 0x40100104,
    0x80000200, 0x00080010, 0x00000000, 0x00800004,
    0x80040200, 0x00080010, 0x04000000, 0x00900004,
    0x80400200, 0x00080018, 0x00000800, 0x40800004,
    0x80440200, 0x00080018, 0x04000800, 0x40900004,
    0x80000600, 0x00080030, 0x08000000, 0x00800104,
    0x80040600, 0x00080030, 0x0c000000, 0x00900104,
    0x80400600, 0x00080038, 0x08000800, 0x40800104,
    0x80440600, 0x00080038, 0x0c000800, 0x40900104,
    0x10000200, 0x00080000, 0x00200000, 0x00001004,
    0x10040200, 0x00080000, 0x04200000, 0x00101004,
    0x10400200, 0x00080008, 0x00200800, 0x40001004,
    0x10440200, 0x00080008, 0x04200800, 0x40101004,
    0x10000600, 0x00080020, 0x08200000, 0x00001104,
    0x10040600, 0x00080020, 0x0c200000, 0x00101104,
    0x10400600, 0x00080028, 0x08200800, 0x40001104,
    0x10440600, 0x00080028, 0x0c200800, 0x40101104,
    0x90000200, 0x00080010, 0x00200000, 0x00801004,
    0x90040200, 0x00080010, 0x04200000, 0x00901004,
    0x90400200, 0x00080018, 0x00200800, 0x40801004,
    0x90440200, 0x00080018, 0x04200800, 0x40901004,
    0x90000600, 0x00080030, 0x08200000, 0x00801104,
    0x90040600, 0x00080030, 0x0c200000, 0x00901104,
    0x90400600, 0x00080038, 0x08200800, 0x40801104,
    0x90440600, 0x00080038, 0x0c200800, 0x40901104,
    0x00000002, 0x00002000, 0x20000000, 0x00000001,
    0x00040002, 0x00002000, 0x24000000, 0x00100001,
    0x00400002, 0x00002008, 0x20000800, 0x40000001,
    0x00440002, 0x00002008, 0x24000800, 0x40100001,
    0x00000402, 0x00002020, 0x28000000, 0x00000101,
    0x00040402, 0x00002020, 0x2c000000, 0x00100101,
    0x00400402, 0x00002028, 0x28000800, 0x40000101,
    0x00440402, 0x00002028, 0x2c000800, 0x40100101,
    0x80000002, 0x00002010, 0x20000000, 0x00800001,
    0x80040002, 0x00002010, 0x24000000, 0x00900001,
    0x80400002, 0x00002018, 0x20000800, 0x40800001,
    0x80440002, 0x00002018, 0x24000800, 0x40900001,
    0x80000402, 0x00002030, 0x28000000, 0x00800101,
    0x80040402, 0x00002030, 0x2c000000, 0x00900101,
    0x80400402, 0x00002038, 0x28000800, 0x40800101,
    0x80440402, 0x00002038, 0x2c000800, 0x40900101,
    0x10000002, 0x00002000, 0x20200000, 0x00001001,
    0x10040002, 0x00002000, 0x24200000, 0x00101001,
    0x10400002, 0x00002008, 0x20200800, 0x40001001,
    0x10440002, 0x00002008, 0x24200800, 0x40101001,
    0x10000402, 0x00002020, 0x28200000, 0x00001101,
    0x10040402, 0x00002020, 0x2c200000, 0x00101101,
    0x10400402, 0x00002028, 0x28200800, 0x40001101,
    0x10440402, 0x00002028, 0x2c200800, 0x40101101,
    0x90000002, 0x00002010, 0x20200000, 0x00801001,
    0x90040002, 0x00002010, 0x24200000, 0x00901001,
    0x90400002, 0x00002018, 0x20200800, 0x40801001,
    0x90440002, 0x00002018, 0x24200800, 0x40901001,
    0x90000402, 0x00002030, 0x28200000, 0x00801101,
    0x90040402, 0x00002030, 0x2c200000, 0x00901101,
    0x90400402, 0x00002038, 0x28200800, 0x40801101,
    0x90440402, 0x00002038, 0x2c200800, 0x40901101,
    0x00000202, 0x00082000, 0x20000000, 0x00000005,
    0x00040202, 0x00082000, 0x24000000, 0x00100005,
    0x00400202, 0x00082008, 0x20000800, 0x40000005,
    0x00440202, 0x00082008, 0x24000800, 0x40100005,
    0x00000602, 0x00082020, 0x28000000, 0x00000105,
    0x00040602, 0x00082020, 0x2c000000, 0x00100105,
    0x00400602, 0x00082028, 0x28000800, 0x40000105,
    0x00440602, 0x00082028, 0x2c000800, 0x40100105,
    0x80000202, 0x00082010, 0x20000000, 0x00800005,
    0x80040202, 0x00082010, 0x24000000, 0x00900005,
    0x80400202, 0x00082018, 0x20000800, 0x40800005,
    0x80440202, 0x00082018, 0x24000800, 0x40900005,
    0x80000602, 0x00082030, 0x28000000, 0x00800105,
    0x80040602, 0x00082030, 0x2c000000, 0x00900105,
    0x80400602, 0x00082038, 0x28000800, 0x40800105,
    0x80440602, 0x00082038, 0x2c000800, 0x40900105,
    0x10000202, 0x00082000, 0x20200000, 0x00001005,
    0x10040202, 0x00082000, 0x24200000, 0x00101005,
    0x10400202, 0x00082008, 0x20200800, 0x40001005,
    0x10440202, 0x00082008, 0x24200800, 0x40101005,
    0x10000602, 0x00082020, 0x28200000, 0x00001105,
    0x10040602, 0x00082020, 0x2c200000, 0x00101105,
    0x10400602, 0x00082028, 0x28200800, 0x40001105,
    0x10440602, 0x00082028, 0x2c200800, 0x40101105,
    0x90000202, 0x00082010, 0x20200000, 0x00801005,
    0x90040202, 0x00082010, 0x24200000, 0x00901005,
    0x90400202, 0x00082018, 0x20200800, 0x40801005,
    0x90440202, 0x00082018, 0x24200800, 0x40901005,
    0x90000602, 0x00082030, 0x28200000, 0x00801105,
    0x90040602, 0x00082030, 0x2c200000, 0x00901105,
    0x90400602, 0x00082038, 0x28200800, 0x40801105,
    0x90440602, 0x00082038, 0x2c200800, 0x40901105,

    0x00000000, 0x00000000, 0x00000000, 0x00000000,
    0x00000000, 0x00000008, 0x00080000, 0x10000000,
    0x02000000, 0x00000000, 0x00000080, 0x00001000,
    0x02000000, 0x00000008, 0x00080080, 0x10001000,
    0x00004000, 0x00000000, 0x00000040, 0x00040000,
    0x00004000, 0x00000008, 0x00080040, 0x10040000,
    0x02004000, 0x00000000, 0x000000c0, 0x00041000,
    0x02004000, 0x00000008, 0x000800c0, 0x10041000,
    0x00020000, 0x00008000, 0x08000000, 0x00200000,
    0x00020000, 0x00008008, 0x08080000, 0x10200000,
    0x02020000, 0x00008000, 0x08000080, 0x00201000,
    0x02020000, 0x00008008, 0x08080080, 0x10201000,
    0x00024000, 0x00008000, 0x08000040, 0x00240000,
    0x00024000, 0x00008008, 0x08080040, 0x10240000,
    0x02024000, 0x00008000, 0x080000c0, 0x00241000,
    0x02024000, 0x00008008, 0x080800c0, 0x10241000,
    0x00000000, 0x01000000, 0x00002000, 0x00000020,
    0x00000000, 0x01000008, 0x00082000, 0x10000020,
    0x02000000, 0x01000000, 0x00002080, 0x00001020,
    0x02000000, 0x01000008, 0x00082080, 0x10001020,
    0x00004000, 0x01000000, 0x00002040, 0x00040020,
    0x00004000, 0x01000008, 0x00082040, 0x10040020,
    0x02004000, 0x01000000, 0x000020c0, 0x00041020,
    0x02004000, 0x01000008, 0x000820c0, 0x10041020,
    0x00020000, 0x01008000, 0x08002000, 0x00200020,
    0x00020000, 0x01008008, 0x08082000, 0x10200020,
    0x02020000, 0x01008000, 0x08002080, 0x00201020,
    0x02020000, 0x01008008, 0x08082080, 0x10201020,
    0x00024000, 0x01008000, 0x08002040, 0x00240020,
    0x00024000, 0x01008008, 0x08082040, 0x10240020,
    0x02024000, 0x01008000, 0x080020c0, 0x00241020,
    0x02024000, 0x01008008, 0x080820c0, 0x10241020,
    0x00000400, 0x04000000, 0x00100000, 0x00000004,
    0x00000400, 0x04000008, 0x00180000, 0x10000004,
    0x02000400, 0x04000000, 0x00100080, 0x00001004,
    0x02000400, 0x04000008, 0x00180080, 0x10001004,
    0x00004400, 0x04000000, 0x00100040, 0x00040004,
    0x00004400, 0x04000008, 0x00180040, 0x10040004,
    0x02004400, 0x04000000, 0x001000c0, 0x00041004,
    0x02004400, 0x04000008, 0x001800c0, 0x10041004,
    0x00020400, 0x04008000, 0x08100000, 0x00200004,
    0x00020400, 0x04008008, 0x08180000, 0x10200004,
    0x02020400, 0x04008000, 0x08100080, 0x00201004,
    0x02020400, 0x04008008, 0x08180080, 0x10201004,
    0x00024400, 0x04008000, 0x08100040, 0x00240004,
    0x00024400, 0x04008008, 0x08180040, 0x10240004,
    0x02024400, 0x04008000, 0x081000c0, 0x00241004,
    0x02024400, 0x04008008, 0x081800c0, 0x10241004,
    0x00000400, 0x05000000, 0x00102000, 0x00000024,
    0x00000400, 0x05000008, 0x00182000, 0x10000024,
    0x02000400, 0x05000000, 0x00102080, 0x00001024,
    0x02000400, 0x05000008, 0x00182080, 0x10001024,
    0x00004400, 0x05000000, 0x00102040, 0x00040024,
    0x00004400, 0x05000008, 0x00182040, 0x10040024,
    0x02004400, 0x05000000, 0x001020c0, 0x00041024,
    0x02004400, 0x05000008, 0x001820c0, 0x10041024,
    0x00020400, 0x05008000, 0x08102000, 0x00200024,
    0x00020400, 0x05008008, 0x08182000, 0x10200024,
    0x02020400, 0x05008000, 0x08102080, 0x00201024,
    0x02020400, 0x05008008, 0x08182080, 0x10201024,
    0x00024400, 0x05008000, 0x08102040, 0x00240024,
    0x00024400, 0x05008008, 0x08182040, 0x10240024,
    0x02024400, 0x05008000, 0x081020c0, 0x00241024,
    0x02024400, 0x05008008, 0x081820c0, 0x10241024,
    0x00000800, 0x00010000, 0x20000000, 0x00000010,
    0x00000800, 0x00010008, 0x20080000, 0x10000010,
    0x02000800, 0x00010000, 0x20000080, 0x00001010,
    0x02000800, 0x00010008, 0x20080080, 0x10001010,
    0x00004800, 0x00010000, 0x20000040, 0x00040010,
    0x00004800, 0x00010008, 0x20080040, 0x10040010,
    0x02004800, 0x00010000, 0x200000c0, 0x00041010,
    0x02004800, 0x00010008, 0x200800c0, 0x10041010,
    0x00020800, 0x00018000, 0x28000000, 0x00200010,
    0x00020800, 0x00018008, 0x28080000, 0x10200010,
    0x02020800, 0x00018000, 0x28000080, 0x00201010,
    0x02020800, 0x00018008, 0x28080080, 0x10201010,
    0x00024800, 0x00018000, 0x28000040, 0x00240010,
    0x00024800, 0x00018008, 0x28080040, 0x10240010,
    0x02024800, 0x00018000, 0x280000c0, 0x00241010,
    0x02024800, 0x00018008, 0x280800c0, 0x10241010,
    0x00000800, 0x01010000, 0x20002000, 0x00000030,
    0x00000800, 0x01010008, 0x20082000, 0x10000030,
    0x02000800, 0x01010000, 0x20002080, 0x00001030,
    0x02000800, 0x01010008, 0x20082080, 0x10001030,
    0x00004800, 0x01010000, 0x20002040, 0x00040030,
    0x00004800, 0x01010008, 0x20082040, 0x10040030,
    0x02004800, 0x01010000, 0x200020c0, 0x00041030,
    0x02004800, 0x01010008, 0x200820c0, 0x10041030,
    0x00020800, 0x01018000, 0x28002000, 0x00200030,
    0x00020800, 0x01018008, 0x28082000, 0x10200030,
    0x02020800, 0x01018000, 0x28002080, 0x00201030,
    0x02020800, 0x01018008, 0x28082080, 0x10201030,
    0x00024800, 0x01018000, 0x28002040, 0x00240030,
    0x00024800, 0x01018008, 0x28082040, 0x10240030,
    0x02024800, 0x01018000, 0x280020c0, 0x00241030,
    0x02024800, 0x01018008, 0x280820c0, 0x10241030,
    0x00000c00, 0x04010000, 0x20100000, 0x00000014,
    0x00000c00, 0x04010008, 0x20180000, 0x10000014,
    0x02000c00, 0x04010000, 0x20100080, 0x00001014,
    0x02000c00, 0x04010008, 0x20180080, 0x10001014,
    0x00004c00, 0x04010000, 0x20100040, 0x00040014,
    0x00004c00, 0x04010008, 0x20180040, 0x10040014,
    0x02004c00, 0x04010000, 0x201000c0, 0x00041014,
    0x02004c00, 0x04010008, 0x201800c0, 0x10041014,
    0x00020c00, 0x04018000, 0x28100000, 0x00200014,
    0x00020c00, 0x04018008, 0x28180000, 0x10200014,
    0x02020c00, 0x04018000, 0x28100080, 0x00201014,
    0x02020c00, 0x04018008, 0x28180080, 0x10201014,
    0x00024c00, 0x04018000, 0x28100040, 0x00240014,
    0x00024c00, 0x04018008, 0x28180040, 0x10240014,
    0x02024c00, 0x04018000, 0x281000c0, 0x00241014,
    0x02024c00, 0x04018008, 0x281800c0, 0x10241014,
    0x00000c00, 0x05010000, 0x20102000, 0x00000034,
    0x00000c00, 0x05010008, 0x20182000, 0x10000034,
    0x02000c00, 0x05010000, 0x20102080, 0x00001034,
    0x02000c00, 0x05010008, 0x20182080, 0x10001034,
    0x00004c00, 0x05010000, 0x20102040, 0x00040034,
    0x00004c00, 0x05010008, 0x20182040, 0x10040034,
    0x02004c00, 0x05010000, 0x201020c0, 0x00041034,
    0x02004c00, 0x05010008, 0x201820c0, 0x10041034,
    0x00020c00, 0x05018000, 0x28102000, 0x00200034,
    0x00020c00, 0x05018008, 0x28182000, 0x10200034,
    0x02020c00, 0x05018000, 0x28102080, 0x00201034,
    0x02020c00, 0x05018008, 0x28182080, 0x10201034,
    0x00024c00, 0x05018000, 0x28102040, 0x00240034,
    0x00024c00, 0x05018008, 0x28182040, 0x10240034,
    0x02024c00, 0x05018000, 0x281020c0, 0x00241034,
    0x02024c00, 0x05018008, 0x281820c0, 0x10241034,
];

/* S-box lookup tables */

static S1: [u32; 64] = [
    0x01010400, 0x00000000, 0x00010000, 0x01010404,
    0x01010004, 0x00010404, 0x00000004, 0x00010000,
    0x00000400, 0x01010400, 0x01010404, 0x00000400,
    0x01000404, 0x01010004, 0x01000000, 0x00000004,
    0x00000404, 0x01000400, 0x01000400, 0x00010400,
    0x00010400, 0x01010000, 0x01010000, 0x01000404,
    0x00010004, 0x01000004, 0x01000004, 0x00010004,
    0x00000000, 0x00000404, 0x00010404, 0x01000000,
    0x00010000, 0x01010404, 0x00000004, 0x01010000,
    0x01010400, 0x01000000, 0x01000000, 0x00000400,
    0x01010004, 0x00010000, 0x00010400, 0x01000004,
    0x00000400, 0x00000004, 0x01000404, 0x00010404,
    0x01010404, 0x00010004, 0x01010000, 0x01000404,
    0x01000004, 0x00000404, 0x00010404, 0x01010400,
    0x00000404, 0x01000400, 0x01000400, 0x00000000,
    0x00010004, 0x00010400, 0x00000000, 0x01010004,
];

static S2: [u32; 64] = [
    0x80108020, 0x80008000, 0x00008000, 0x00108020,
    0x00100000, 0x00000020, 0x80100020, 0x80008020,
    0x80000020, 0x80108020, 0x80108000, 0x80000000,
    0x80008000, 0x00100000, 0x00000020, 0x80100020,
    0x00108000, 0x00100020, 0x80008020, 0x00000000,
    0x80000000, 0x00008000, 0x00108020, 0x80100000,
    0x00100020, 0x80000020, 0x00000000, 0x00108000,
    0x00008020, 0x80108000, 0x80100000, 0x00008020,
    0x00000000, 0x00108020, 0x80100020, 0x00100000,
    0x80008020, 0x80100000, 0x80108000, 0x00008000,
    0x80100000, 0x80008000, 0x00000020, 0x80108020,
    0x00108020, 0x00000020, 0x00008000, 0x80000000,
    0x00008020, 0x80108000, 0x00100000, 0x80000020,
    0x00100020, 0x80008020, 0x80000020, 0x00100020,
    0x00108000, 0x00000000, 0x80008000, 0x00008020,
    0x80000000, 0x80100020, 0x80108020, 0x00108000,
];

static S3: [u32; 64] = [
    0x00000208, 0x08020200, 0x00000000, 0x08020008,
    0x08000200, 0x00000000, 0x00020208, 0x08000200,
    0x00020008, 0x08000008, 0x08000008, 0x00020000,
    0x08020208, 0x00020008, 0x08020000, 0x00000208,
    0x08000000, 0x00000008, 0x08020200, 0x00000200,
    0x00020200, 0x08020000, 0x08020008, 0x00020208,
    0x08000208, 0x00020200, 0x00020000, 0x08000208,
    0x00000008, 0x08020208, 0x00000200, 0x08000000,
    0x08020200, 0x08000000, 0x00020008, 0x00000208,
    0x00020000, 0x08020200, 0x08000200, 0x00000000,
    0x00000200, 0x00020008, 0x08020208, 0x08000200,
    0x08000008, 0x00000200, 0x00000000, 0x08020008,
    0x08000208, 0x00020000, 0x08000000, 0x08020208,
    0x00000008, 0x00020208, 0x00020200, 0x08000008,
    0x08020000, 0x08000208, 0x00000208, 0x08020000,
    0x00020208, 0x00000008, 0x08020008, 0x00020200,
];

static S4: [u32; 64] = [
    0x00802001, 0x00002081, 0x00002081, 0x00000080,
    0x00802080, 0x00800081, 0x00800001, 0x00002001,
    0x00000000, 0x00802000, 0x00802000, 0x00802081,
    0x00000081, 0x00000000, 0x00800080, 0x00800001,
    0x00000001, 0x00002000, 0x00800000, 0x00802001,
    0x00000080, 0x00800000, 0x00002001, 0x00002080,
    0x00800081, 0x00000001, 0x00002080, 0x00800080,
    0x00002000, 0x00802080, 0x00802081, 0x00000081,
    0x00800080, 0x00800001, 0x00802000, 0x00802081,
    0x00000081, 0x00000000, 0x00000000, 0x00802000,
    0x00002080, 0x00800080, 0x00800081, 0x00000001,
    0x00802001, 0x00002081, 0x00002081, 0x00000080,
    0x00802081, 0x00000081, 0x00000001, 0x00002000,
    0x00800001, 0x00002001, 0x00802080, 0x00800081,
    0x00002001, 0x00002080, 0x00800000, 0x00802001,
    0x00000080, 0x00800000, 0x00002000, 0x00802080,
];

static S5: [u32; 64] = [
    0x00000100, 0x02080100, 0x02080000, 0x42000100,
    0x00080000, 0x00000100, 0x40000000, 0x02080000,
    0x40080100, 0x00080000, 0x02000100, 0x40080100,
    0x42000100, 0x42080000, 0x00080100, 0x40000000,
    0x02000000, 0x40080000, 0x40080000, 0x00000000,
    0x40000100, 0x42080100, 0x42080100, 0x02000100,
    0x42080000, 0x40000100, 0x00000000, 0x42000000,
    0x02080100, 0x02000000, 0x42000000, 0x00080100,
    0x00080000, 0x42000100, 0x00000100, 0x02000000,
    0x40000000, 0x02080000, 0x42000100, 0x40080100,
    0x02000100, 0x40000000, 0x42080000, 0x02080100,
    0x40080100, 0x00000100, 0x02000000, 0x42080000,
    0x42080100, 0x00080100, 0x42000000, 0x42080100,
    0x02080000, 0x00000000, 0x40080000, 0x42000000,
    0x00080100, 0x02000100, 0x40000100, 0x00080000,
    0x00000000, 0x40080000, 0x02080100, 0x40000100,
];

static S6: [u32; 64] = [
    0x20000010, 0x20400000, 0x00004000, 0x20404010,
    0x20400000, 0x00000010, 0x20404010, 0x00400000,
    0x20004000, 0x00404010, 0x00400000, 0x20000010,
    0x00400010, 0x20004000, 0x20000000, 0x00004010,
    0x00000000, 0x00400010, 0x20004010, 0x00004000,
    0x00404000, 0x20004010, 0x00000010, 0x20400010,
    0x20400010, 0x00000000, 0x00404010, 0x20404000,
    0x00004010, 0x00404000, 0x20404000, 0x20000000,
    0x20004000, 0x00000010, 0x20400010, 0x00404000,
    0x20404010, 0x00400000, 0x00004010, 0x20000010,
    0x00400000, 0x20004000, 0x20000000, 0x00004010,
    0x20000010, 0x20404010, 0x00404000, 0x20400000,
    0x00404010, 0x20404000, 0x00000000, 0x20400010,
    0x00000010, 0x00004000, 0x20400000, 0x00404010,
    0x00004000, 0x00400010, 0x20004010, 0x00000000,
    0x20404000, 0x20000000, 0x00400010, 0x20004010,
];

static S7: [u32; 64] = [
    0x00200000, 0x04200002, 0x04000802, 0x00000000,
    0x00000800, 0x04000802, 0x00200802, 0x04200800,
    0x04200802, 0x00200000, 0x00000000, 0x04000002,
    0x00000002, 0x04000000, 0x04200002, 0x00000802,
    0x04000800, 0x00200802, 0x00200002, 0x04000800,
    0x04000002, 0x04200000, 0x04200800, 0x00200002,
    0x04200000, 0x00000800, 0x00000802, 0x04200802,
    0x00200800, 0x00000002, 0x04000000, 0x00200800,
    0x04000000, 0x00200800, 0x00200000, 0x04000802,
    0x04000802, 0x04200002, 0x04200002, 0x00000002,
    0x00200002, 0x04000000, 0x04000800, 0x00200000,
    0x04200800, 0x00000802, 0x00200802, 0x04200800,
    0x00000802, 0x04000002, 0x04200802, 0x04200000,
    0x00200800, 0x00000000, 0x00000002, 0x04200802,
    0x00000000, 0x00200802, 0x04200000, 0x00000800,
    0x04000002, 0x04000800, 0x00000800, 0x00200002,
];

static S8: [u32; 64] = [
    0x10001040, 0x00001000, 0x00040000, 0x10041040,
    0x10000000, 0x10001040, 0x00000040, 0x10000000,
    0x00040040, 0x10040000, 0x10041040, 0x00041000,
    0x10041000, 0x00041040, 0x00001000, 0x00000040,
    0x10040000, 0x10000040, 0x10001000, 0x00001040,
    0x00041000, 0x00040040, 0x10040040, 0x10041000,
    0x00001040, 0x00000000, 0x00000000, 0x10040040,
    0x10000040, 0x10001000, 0x00041040, 0x00040000,
    0x00041040, 0x00040000, 0x10041000, 0x00001000,
    0x00000040, 0x10040040, 0x00001000, 0x00041040,
    0x10001000, 0x00000040, 0x10000040, 0x10040000,
    0x10040040, 0x10000000, 0x00040000, 0x10001040,
    0x00000000, 0x10041040, 0x00040040, 0x10000040,
    0x10040000, 0x10001000, 0x10001040, 0x00000000,
    0x10041040, 0x00041000, 0x00041000, 0x00001040,
    0x00001040, 0x00040040, 0x10000000, 0x10041000,
];


/* Encryption components: IP, FP, and round function.
 *
 * `ROL(x, r)`/`ROR(x, r)` of upstream are `u32` rotations throughout: even in
 * `des_ekey`/`dkey`, where the C variables are `unsigned long`, every value
 * already fits in 32 bits and `rol32` truncates to `u32` anyway. */

/// Initial permutation, transcribed from upstream `IP(L, R, T)`.
/// The swap arguments `l`/`r` are the C `L`/`R` lvalues; the C scratch `T`
/// is a per-invocation temporary and becomes a local here.
#[inline(always)]
fn ip(l: &mut u32, r: &mut u32) {
    let mut t: u32;

    *r = (*r).rotate_left(4);
    t = *l;
    *l ^= *r;
    *l &= 0xf0f0f0f0;
    *r ^= *l;
    *l ^= t;
    *r = (*r).rotate_left(12);
    t = *l;
    *l ^= *r;
    *l &= 0xffff0000;
    *r ^= *l;
    *l ^= t;
    *r = (*r).rotate_right(14);
    t = *l;
    *l ^= *r;
    *l &= 0xcccccccc;
    *r ^= *l;
    *l ^= t;
    *r = (*r).rotate_left(6);
    t = *l;
    *l ^= *r;
    *l &= 0xff00ff00;
    *r ^= *l;
    *l ^= t;
    *r = (*r).rotate_right(7);
    t = *l;
    *l ^= *r;
    *l &= 0xaaaaaaaa;
    *r ^= *l;
    *l ^= t;
    *l = (*l).rotate_left(1);
}

/// Final permutation, transcribed from upstream `FP(L, R, T)`.
#[inline(always)]
fn fp(l: &mut u32, r: &mut u32) {
    let mut t: u32;

    *l = (*l).rotate_right(1);
    t = *l;
    *l ^= *r;
    *l &= 0xaaaaaaaa;
    *r ^= *l;
    *l ^= t;
    *r = (*r).rotate_left(7);
    t = *l;
    *l ^= *r;
    *l &= 0xff00ff00;
    *r ^= *l;
    *l ^= t;
    *r = (*r).rotate_right(6);
    t = *l;
    *l ^= *r;
    *l &= 0xcccccccc;
    *r ^= *l;
    *l ^= t;
    *r = (*r).rotate_left(14);
    t = *l;
    *l ^= *r;
    *l &= 0xffff0000;
    *r ^= *l;
    *l ^= t;
    *r = (*r).rotate_right(12);
    t = *l;
    *l ^= *r;
    *l &= 0xf0f0f0f0;
    *r ^= *l;
    *l ^= t;
    *r = (*r).rotate_right(4);
}

/// One DES round, transcribed from upstream `ROUND(L, R, A, B, K, d)`.
///
/// `l` is the C `L` lvalue (the round output), `r` the immutable `R` input,
/// and `k` the key-schedule cursor. Exactly as upstream, the two words `K[0]`
/// and `K[1]` are read first and the cursor is advanced by `d` elements
/// immediately afterwards -- `d` is `2` when marching forward through the
/// schedule (encryption) and `-2` when retreating (decryption). As in
/// upstream, the final advancement of a decryption cascade can leave the
/// cursor pointing before the schedule start; it is never dereferenced there,
/// so the advancement uses wrapping arithmetic.
///
/// The C scratch variables `A`/`B` are written unconditionally at the top of
/// every round, so they are per-round temporaries and become locals here.
///
/// # Safety
///
/// Before advancement, `k` must point to at least two readable `u32` words of
/// a valid key schedule, matching the upstream contract.
#[inline(always)]
unsafe fn round(l: &mut u32, r: u32, k: &mut *const u32, d: isize) {
    // SAFETY: the caller guarantees the two key words are readable.
    unsafe {
        let mut b: u32 = *(*k).add(0);
        let mut a: u32 = *(*k).add(1);
        *k = (*k).wrapping_offset(d);
        b ^= r;
        a ^= r;
        b &= 0x3f3f3f3f;
        a = a.rotate_right(4);
        *l ^= S8[(0xff & b) as usize];
        a &= 0x3f3f3f3f;
        *l ^= S6[(0xff & (b >> 8)) as usize];
        b >>= 16;
        *l ^= S7[(0xff & a) as usize];
        *l ^= S5[(0xff & (a >> 8)) as usize];
        a >>= 16;
        *l ^= S4[(0xff & b) as usize];
        *l ^= S2[(0xff & (b >> 8)) as usize];
        *l ^= S3[(0xff & a) as usize];
        *l ^= S1[(0xff & (a >> 8)) as usize];
    }
}

/*
 * PC2 lookup tables are organized as 2 consecutive sets of 4 interleaved
 * tables of 128 elements.  One set is for C_i and the other for D_i, while
 * the 4 interleaved tables correspond to four 7-bit subsets of C_i or D_i.
 *
 * After PC1 each of the variables a,b,c,d contains a 7 bit subset of C_i
 * or D_i in bits 7-1 (bit 0 being the least significant).
 *
 * `pt` is the table-set base index: 0 for the first set and 512 after
 * upstream's `pt += 512`. All indices stay inside the 1024-entry table
 * because the inputs are even values of at most 0xfe.
 */
#[inline(always)]
fn des_pc2(pt: usize, a: u32, b: u32, c: u32, d: u32) -> u32 {
    PC2[pt + 2 * d as usize + 3]
        | PC2[pt + 2 * c as usize + 2]
        | PC2[pt + 2 * b as usize + 1]
        | PC2[pt + 2 * a as usize]
}

/// `rs[x]` key-schedule rotation lookup, mirroring upstream's table indexing.
#[inline(always)]
fn rs(x: u32) -> u32 {
    u32::from(RS[x as usize])
}

/*
 * Encryption key expansion
 *
 * RFC2451: Weak key checks SHOULD be performed.
 *
 * FIPS 74:
 *
 *   Keys having duals are keys which produce all zeros, all ones, or
 *   alternating zero-one patterns in the C and D registers after Permuted
 *   Choice 1 has operated on the key.
 *
 * Returns zero if the key is weak, nonzero otherwise (upstream returns
 * `unsigned long`; only the zero/nonzero distinction carries meaning).
 *
 * # Safety
 *
 * `pe` must be valid for writing `DES_EXPKEY_WORDS` `u32` words and `k` must
 * be valid for reading `DES_KEY_SIZE` bytes.
 */
unsafe fn des_ekey(pe: *mut u32, k: *const u8) -> u32 {
    /* K&R: long is at least 32 bits */
    let mut a: u32;
    let mut b: u32;
    let mut c: u32;
    let mut d: u32;
    let mut w: u32;
    let mut pt: usize = 0;

    // SAFETY: the caller guarantees the `pe`/`k` validity contract documented
    // above; all writes stay within the 32-word schedule and all reads within
    // the 8 key bytes.
    unsafe {
        d = u32::from(*k.add(4)); d &= 0x0e; d <<= 4; d |= u32::from(*k.add(0)) & 0x1e; d = u32::from(PC1[d as usize]);
        c = u32::from(*k.add(5)); c &= 0x0e; c <<= 4; c |= u32::from(*k.add(1)) & 0x1e; c = u32::from(PC1[c as usize]);
        b = u32::from(*k.add(6)); b &= 0x0e; b <<= 4; b |= u32::from(*k.add(2)) & 0x1e; b = u32::from(PC1[b as usize]);
        a = u32::from(*k.add(7)); a &= 0x0e; a <<= 4; a |= u32::from(*k.add(3)) & 0x1e; a = u32::from(PC1[a as usize]);

        *pe.add(15 * 2 + 0) = des_pc2(pt, a, b, c, d); d = rs(d);
        *pe.add(14 * 2 + 0) = des_pc2(pt, d, a, b, c); c = rs(c); b = rs(b);
        *pe.add(13 * 2 + 0) = des_pc2(pt, b, c, d, a); a = rs(a); d = rs(d);
        *pe.add(12 * 2 + 0) = des_pc2(pt, d, a, b, c); c = rs(c); b = rs(b);
        *pe.add(11 * 2 + 0) = des_pc2(pt, b, c, d, a); a = rs(a); d = rs(d);
        *pe.add(10 * 2 + 0) = des_pc2(pt, d, a, b, c); c = rs(c); b = rs(b);
        *pe.add(9 * 2 + 0) = des_pc2(pt, b, c, d, a); a = rs(a); d = rs(d);
        *pe.add(8 * 2 + 0) = des_pc2(pt, d, a, b, c); c = rs(c);
        *pe.add(7 * 2 + 0) = des_pc2(pt, c, d, a, b); b = rs(b); a = rs(a);
        *pe.add(6 * 2 + 0) = des_pc2(pt, a, b, c, d); d = rs(d); c = rs(c);
        *pe.add(5 * 2 + 0) = des_pc2(pt, c, d, a, b); b = rs(b); a = rs(a);
        *pe.add(4 * 2 + 0) = des_pc2(pt, a, b, c, d); d = rs(d); c = rs(c);
        *pe.add(3 * 2 + 0) = des_pc2(pt, c, d, a, b); b = rs(b); a = rs(a);
        *pe.add(2 * 2 + 0) = des_pc2(pt, a, b, c, d); d = rs(d); c = rs(c);
        *pe.add(1 * 2 + 0) = des_pc2(pt, c, d, a, b); b = rs(b);
        *pe.add(0 * 2 + 0) = des_pc2(pt, b, c, d, a);

        /* Check if first half is weak */
        w = (a ^ c) | (b ^ d) | (rs(a) ^ c) | (b ^ rs(d));

        /* Skip to next table set */
        pt += 512;

        d = u32::from(*k.add(0)); d &= 0xe0; d >>= 4; d |= u32::from(*k.add(4)) & 0xf0; d = u32::from(PC1[d as usize + 1]);
        c = u32::from(*k.add(1)); c &= 0xe0; c >>= 4; c |= u32::from(*k.add(5)) & 0xf0; c = u32::from(PC1[c as usize + 1]);
        b = u32::from(*k.add(2)); b &= 0xe0; b >>= 4; b |= u32::from(*k.add(6)) & 0xf0; b = u32::from(PC1[b as usize + 1]);
        a = u32::from(*k.add(3)); a &= 0xe0; a >>= 4; a |= u32::from(*k.add(7)) & 0xf0; a = u32::from(PC1[a as usize + 1]);

        /* Check if second half is weak */
        w |= (a ^ c) | (b ^ d) | (rs(a) ^ c) | (b ^ rs(d));

        *pe.add(15 * 2 + 1) = des_pc2(pt, a, b, c, d); d = rs(d);
        *pe.add(14 * 2 + 1) = des_pc2(pt, d, a, b, c); c = rs(c); b = rs(b);
        *pe.add(13 * 2 + 1) = des_pc2(pt, b, c, d, a); a = rs(a); d = rs(d);
        *pe.add(12 * 2 + 1) = des_pc2(pt, d, a, b, c); c = rs(c); b = rs(b);
        *pe.add(11 * 2 + 1) = des_pc2(pt, b, c, d, a); a = rs(a); d = rs(d);
        *pe.add(10 * 2 + 1) = des_pc2(pt, d, a, b, c); c = rs(c); b = rs(b);
        *pe.add(9 * 2 + 1) = des_pc2(pt, b, c, d, a); a = rs(a); d = rs(d);
        *pe.add(8 * 2 + 1) = des_pc2(pt, d, a, b, c); c = rs(c);
        *pe.add(7 * 2 + 1) = des_pc2(pt, c, d, a, b); b = rs(b); a = rs(a);
        *pe.add(6 * 2 + 1) = des_pc2(pt, a, b, c, d); d = rs(d); c = rs(c);
        *pe.add(5 * 2 + 1) = des_pc2(pt, c, d, a, b); b = rs(b); a = rs(a);
        *pe.add(4 * 2 + 1) = des_pc2(pt, a, b, c, d); d = rs(d); c = rs(c);
        *pe.add(3 * 2 + 1) = des_pc2(pt, c, d, a, b); b = rs(b); a = rs(a);
        *pe.add(2 * 2 + 1) = des_pc2(pt, a, b, c, d); d = rs(d); c = rs(c);
        *pe.add(1 * 2 + 1) = des_pc2(pt, c, d, a, b); b = rs(b);
        *pe.add(0 * 2 + 1) = des_pc2(pt, b, c, d, a);

        /* Fixup: 2413 5768 -> 1357 2468 */
        d = 0;
        while d < 16 {
            a = *pe.add(2 * d as usize);
            b = *pe.add(2 * d as usize + 1);
            c = a ^ b;
            c &= 0xffff0000;
            a ^= c;
            b ^= c;
            b = b.rotate_left(18);
            *pe.add(2 * d as usize) = a;
            *pe.add(2 * d as usize + 1) = b;
            d += 1;
        }
    }

    /* Zero if weak key */
    w
}

/*
 * Decryption key expansion
 *
 * No weak key checking is performed, as this is only used by triple DES
 *
 * # Safety
 *
 * `pe` must be valid for writing `DES_EXPKEY_WORDS` `u32` words and `k` must
 * be valid for reading `DES_KEY_SIZE` bytes.
 */
unsafe fn dkey(pe: *mut u32, k: *const u8) {
    /* K&R: long is at least 32 bits */
    let mut a: u32;
    let mut b: u32;
    let mut c: u32;
    let mut d: u32;
    let mut pt: usize = 0;

    // SAFETY: the caller guarantees the `pe`/`k` validity contract documented
    // above; all writes stay within the 32-word schedule and all reads within
    // the 8 key bytes.
    unsafe {
        d = u32::from(*k.add(4)); d &= 0x0e; d <<= 4; d |= u32::from(*k.add(0)) & 0x1e; d = u32::from(PC1[d as usize]);
        c = u32::from(*k.add(5)); c &= 0x0e; c <<= 4; c |= u32::from(*k.add(1)) & 0x1e; c = u32::from(PC1[c as usize]);
        b = u32::from(*k.add(6)); b &= 0x0e; b <<= 4; b |= u32::from(*k.add(2)) & 0x1e; b = u32::from(PC1[b as usize]);
        a = u32::from(*k.add(7)); a &= 0x0e; a <<= 4; a |= u32::from(*k.add(3)) & 0x1e; a = u32::from(PC1[a as usize]);

        *pe.add(0 * 2) = des_pc2(pt, a, b, c, d); d = rs(d);
        *pe.add(1 * 2) = des_pc2(pt, d, a, b, c); c = rs(c); b = rs(b);
        *pe.add(2 * 2) = des_pc2(pt, b, c, d, a); a = rs(a); d = rs(d);
        *pe.add(3 * 2) = des_pc2(pt, d, a, b, c); c = rs(c); b = rs(b);
        *pe.add(4 * 2) = des_pc2(pt, b, c, d, a); a = rs(a); d = rs(d);
        *pe.add(5 * 2) = des_pc2(pt, d, a, b, c); c = rs(c); b = rs(b);
        *pe.add(6 * 2) = des_pc2(pt, b, c, d, a); a = rs(a); d = rs(d);
        *pe.add(7 * 2) = des_pc2(pt, d, a, b, c); c = rs(c);
        *pe.add(8 * 2) = des_pc2(pt, c, d, a, b); b = rs(b); a = rs(a);
        *pe.add(9 * 2) = des_pc2(pt, a, b, c, d); d = rs(d); c = rs(c);
        *pe.add(10 * 2) = des_pc2(pt, c, d, a, b); b = rs(b); a = rs(a);
        *pe.add(11 * 2) = des_pc2(pt, a, b, c, d); d = rs(d); c = rs(c);
        *pe.add(12 * 2) = des_pc2(pt, c, d, a, b); b = rs(b); a = rs(a);
        *pe.add(13 * 2) = des_pc2(pt, a, b, c, d); d = rs(d); c = rs(c);
        *pe.add(14 * 2) = des_pc2(pt, c, d, a, b); b = rs(b);
        *pe.add(15 * 2) = des_pc2(pt, b, c, d, a);

        /* Skip to next table set */
        pt += 512;

        d = u32::from(*k.add(0)); d &= 0xe0; d >>= 4; d |= u32::from(*k.add(4)) & 0xf0; d = u32::from(PC1[d as usize + 1]);
        c = u32::from(*k.add(1)); c &= 0xe0; c >>= 4; c |= u32::from(*k.add(5)) & 0xf0; c = u32::from(PC1[c as usize + 1]);
        b = u32::from(*k.add(2)); b &= 0xe0; b >>= 4; b |= u32::from(*k.add(6)) & 0xf0; b = u32::from(PC1[b as usize + 1]);
        a = u32::from(*k.add(3)); a &= 0xe0; a >>= 4; a |= u32::from(*k.add(7)) & 0xf0; a = u32::from(PC1[a as usize + 1]);

        *pe.add(0 * 2 + 1) = des_pc2(pt, a, b, c, d); d = rs(d);
        *pe.add(1 * 2 + 1) = des_pc2(pt, d, a, b, c); c = rs(c); b = rs(b);
        *pe.add(2 * 2 + 1) = des_pc2(pt, b, c, d, a); a = rs(a); d = rs(d);
        *pe.add(3 * 2 + 1) = des_pc2(pt, d, a, b, c); c = rs(c); b = rs(b);
        *pe.add(4 * 2 + 1) = des_pc2(pt, b, c, d, a); a = rs(a); d = rs(d);
        *pe.add(5 * 2 + 1) = des_pc2(pt, d, a, b, c); c = rs(c); b = rs(b);
        *pe.add(6 * 2 + 1) = des_pc2(pt, b, c, d, a); a = rs(a); d = rs(d);
        *pe.add(7 * 2 + 1) = des_pc2(pt, d, a, b, c); c = rs(c);
        *pe.add(8 * 2 + 1) = des_pc2(pt, c, d, a, b); b = rs(b); a = rs(a);
        *pe.add(9 * 2 + 1) = des_pc2(pt, a, b, c, d); d = rs(d); c = rs(c);
        *pe.add(10 * 2 + 1) = des_pc2(pt, c, d, a, b); b = rs(b); a = rs(a);
        *pe.add(11 * 2 + 1) = des_pc2(pt, a, b, c, d); d = rs(d); c = rs(c);
        *pe.add(12 * 2 + 1) = des_pc2(pt, c, d, a, b); b = rs(b); a = rs(a);
        *pe.add(13 * 2 + 1) = des_pc2(pt, a, b, c, d); d = rs(d); c = rs(c);
        *pe.add(14 * 2 + 1) = des_pc2(pt, c, d, a, b); b = rs(b);
        *pe.add(15 * 2 + 1) = des_pc2(pt, b, c, d, a);

        /* Fixup: 2413 5768 -> 1357 2468 */
        d = 0;
        while d < 16 {
            a = *pe.add(2 * d as usize);
            b = *pe.add(2 * d as usize + 1);
            c = a ^ b;
            c &= 0xffff0000;
            a ^= c;
            b ^= c;
            b = b.rotate_left(18);
            *pe.add(2 * d as usize) = a;
            *pe.add(2 * d as usize + 1) = b;
            d += 1;
        }
    }
}

/// Exact transcription of `memzero_explicit` for a small byte buffer.
#[inline(always)]
fn memzero_explicit_bytes(ptr: *mut u8, len: usize) {
    // SAFETY: the caller guarantees `ptr` is valid for writes of `len` bytes.
    unsafe {
        let mut i: usize = 0;
        while i < len {
            core::ptr::write_volatile(ptr.add(i), 0);
            i += 1;
        }
    }
    core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::SeqCst);
}

/*
 * RFC2451:
 *
 *   For DES-EDE3, there is no known need to reject weak or
 *   complementation keys.  Any weakness is obviated by the use of
 *   multiple keys.
 *
 *   However, if the first two or last two independent 64-bit keys are
 *   equal (k1 == k2 or k2 == k3), then the DES3 operation is simply the
 *   same as DES.  Implementers MUST reject keys that exhibit this
 *   property.
 *
 * Exact transcription of the `<crypto/internal/des.h>` static-inline
 * `des3_ede_verify_key`, which upstream `des3_ede_expand_key` calls with
 * `check_weak == true`. Note that, as upstream, the `key_len` parameter is
 * unused: exactly `DES3_EDE_KEY_SIZE` bytes are inspected unconditionally.
 *
 * # Safety
 *
 * `key` must be valid for reading `DES3_EDE_KEY_SIZE` bytes.
 */
unsafe fn des3_ede_verify_key(key: *const u8, _key_len: c_uint, check_weak: bool) -> c_int {
    let mut ret: c_int = if fips_enabled() { EINVAL } else { ENOKEY };
    let mut k: [u32; 6] = [0; 6];

    // SAFETY: the caller guarantees `key` is readable for DES3_EDE_KEY_SIZE
    // bytes; `k` is a writable 24-byte local buffer.
    unsafe {
        /* memcpy(K, key, DES3_EDE_KEY_SIZE) */
        core::ptr::copy_nonoverlapping(key, k.as_mut_ptr().cast::<u8>(), DES3_EDE_KEY_SIZE);
    }

    let k1_eq_k2: bool = ((k[0] ^ k[2]) | (k[1] ^ k[3])) == 0;
    let k2_eq_k3: bool = ((k[2] ^ k[4]) | (k[3] ^ k[5])) == 0;
    let k1_eq_k3: bool = ((k[0] ^ k[4]) | (k[1] ^ k[5])) == 0;

    /* Upstream uses `goto bad` twice; both jumps share the same tail, so the
     * only path that can clear `ret` is the one where neither fires. */
    let mut bad: bool = false;
    if (k1_eq_k2 || k2_eq_k3) && (fips_enabled() || check_weak) {
        bad = true;
    }
    if !bad && k1_eq_k3 && fips_enabled() {
        bad = true;
    }
    if !bad {
        ret = 0;
    }

    memzero_explicit_bytes(k.as_mut_ptr().cast::<u8>(), DES3_EDE_KEY_SIZE);

    ret
}

/// Expand a DES input key into a key schedule.
///
/// Returns 0 on success, `-EINVAL` if the input key is rejected and `-ENOKEY`
/// if the key is accepted but has been found to be weak.
///
/// # Safety
///
/// `ctx` must be valid for writing a `des_ctx` and `key` must be valid for
/// reading `keylen` bytes, as required by the C ABI contract.
#[no_mangle]
pub unsafe extern "C" fn des_expand_key(
    ctx: *mut des_ctx,
    key: *const u8,
    keylen: c_uint,
) -> c_int {
    if keylen != DES_KEY_SIZE as c_uint {
        return EINVAL;
    }

    // SAFETY: the caller guarantees the documented pointer contract; keylen
    // is exactly DES_KEY_SIZE here.
    unsafe {
        if des_ekey(core::ptr::addr_of_mut!((*ctx).expkey).cast::<u32>(), key) != 0 {
            0
        } else {
            ENOKEY
        }
    }
}
kernel::export_c_symbol_gpl!(des_expand_key);

/// Encrypt one DES block.
///
/// Reads the input as two unaligned little-endian words and writes the output
/// the same way; `dst` may alias `src` exactly as upstream because all input
/// reads complete before any output write.
///
/// # Safety
///
/// `ctx` must be an initialized key schedule, `src` readable for
/// `DES_BLOCK_SIZE` bytes and `dst` writable for `DES_BLOCK_SIZE` bytes.
#[no_mangle]
pub unsafe extern "C" fn des_encrypt(ctx: *const des_ctx, dst: *mut u8, src: *const u8) {
    // SAFETY: the caller guarantees the documented pointer contract.
    unsafe {
        let mut kk: *const u32 = core::ptr::addr_of!((*ctx).expkey).cast::<u32>();
        let mut l: u32;
        let mut r: u32;
        let mut i: c_int;

        l = get_unaligned_le32(src);
        r = get_unaligned_le32(src.add(4));

        ip(&mut l, &mut r);
        i = 0;
        while i < 8 {
            round(&mut l, r, &mut kk, 2);
            round(&mut r, l, &mut kk, 2);
            i += 1;
        }
        fp(&mut r, &mut l);

        put_unaligned_le32(r, dst);
        put_unaligned_le32(l, dst.add(4));
    }
}
kernel::export_c_symbol_gpl!(des_encrypt);

/// Decrypt one DES block.
///
/// # Safety
///
/// `ctx` must be an initialized key schedule, `src` readable for
/// `DES_BLOCK_SIZE` bytes and `dst` writable for `DES_BLOCK_SIZE` bytes.
#[no_mangle]
pub unsafe extern "C" fn des_decrypt(ctx: *const des_ctx, dst: *mut u8, src: *const u8) {
    // SAFETY: the caller guarantees the documented pointer contract.
    unsafe {
        let mut kk: *const u32 =
            core::ptr::addr_of!((*ctx).expkey)
                .cast::<u32>()
                .add(DES_EXPKEY_WORDS - 2);
        let mut l: u32;
        let mut r: u32;
        let mut i: c_int;

        l = get_unaligned_le32(src);
        r = get_unaligned_le32(src.add(4));

        ip(&mut l, &mut r);
        i = 0;
        while i < 8 {
            round(&mut l, r, &mut kk, -2);
            round(&mut r, l, &mut kk, -2);
            i += 1;
        }
        fp(&mut r, &mut l);

        put_unaligned_le32(r, dst);
        put_unaligned_le32(l, dst.add(4));
    }
}
kernel::export_c_symbol_gpl!(des_decrypt);

/// Expand a triple DES input key into a key schedule.
///
/// Returns 0 on success, `-EINVAL` if the input key is rejected and `-ENOKEY`
/// if the key is accepted but has been found to be weak. Note that weak keys
/// will be rejected (and `-EINVAL` will be returned) when running in FIPS
/// mode.
///
/// # Safety
///
/// `ctx` must be valid for writing a `des3_ede_ctx` and `key` must be valid
/// for reading `keylen` bytes, as required by the C ABI contract.
#[no_mangle]
pub unsafe extern "C" fn des3_ede_expand_key(
    ctx: *mut des3_ede_ctx,
    key: *const u8,
    keylen: c_uint,
) -> c_int {
    if keylen != DES3_EDE_KEY_SIZE as c_uint {
        return EINVAL;
    }

    // SAFETY: keylen is exactly DES3_EDE_KEY_SIZE here, so `key` is readable
    // for the 24 bytes the verification copies, per the caller contract.
    let err: c_int = unsafe { des3_ede_verify_key(key, keylen, true) };
    if err != 0 && err != ENOKEY {
        return err;
    }

    // SAFETY: the caller guarantees `ctx` is valid for a full des3_ede_ctx,
    // so the three consecutive 32-word sub-schedules are writable, and `key`
    // is readable for its 24 bytes.
    unsafe {
        let mut pe: *mut u32 = core::ptr::addr_of_mut!((*ctx).expkey).cast::<u32>();
        let mut kp: *const u8 = key;

        des_ekey(pe, kp);
        pe = pe.add(DES_EXPKEY_WORDS);
        kp = kp.add(DES_KEY_SIZE);
        dkey(pe, kp);
        pe = pe.add(DES_EXPKEY_WORDS);
        kp = kp.add(DES_KEY_SIZE);
        des_ekey(pe, kp);
    }

    err
}
kernel::export_c_symbol_gpl!(des3_ede_expand_key);

/// Encrypt one triple-DES EDE block.
///
/// The round sequence marches forward through all 96 expanded key words:
/// encryption with the first key, decryption with the second (whose schedule
/// `dkey` stored in reverse order), and encryption with the third, with the
/// middle third of the rounds swapping the order of the `L`/`R` round pairs
/// exactly as upstream.
///
/// # Safety
///
/// `dctx` must be an initialized key schedule, `src` readable for
/// `DES3_EDE_BLOCK_SIZE` bytes and `dst` writable for `DES3_EDE_BLOCK_SIZE`
/// bytes.
#[no_mangle]
pub unsafe extern "C" fn des3_ede_encrypt(
    dctx: *const des3_ede_ctx,
    dst: *mut u8,
    src: *const u8,
) {
    // SAFETY: the caller guarantees the documented pointer contract.
    unsafe {
        let mut kk: *const u32 = core::ptr::addr_of!((*dctx).expkey).cast::<u32>();
        let mut l: u32;
        let mut r: u32;
        let mut i: c_int;

        l = get_unaligned_le32(src);
        r = get_unaligned_le32(src.add(4));

        ip(&mut l, &mut r);
        i = 0;
        while i < 8 {
            round(&mut l, r, &mut kk, 2);
            round(&mut r, l, &mut kk, 2);
            i += 1;
        }
        i = 0;
        while i < 8 {
            round(&mut r, l, &mut kk, 2);
            round(&mut l, r, &mut kk, 2);
            i += 1;
        }
        i = 0;
        while i < 8 {
            round(&mut l, r, &mut kk, 2);
            round(&mut r, l, &mut kk, 2);
            i += 1;
        }
        fp(&mut r, &mut l);

        put_unaligned_le32(r, dst);
        put_unaligned_le32(l, dst.add(4));
    }
}
kernel::export_c_symbol_gpl!(des3_ede_encrypt);

/// Decrypt one triple-DES EDE block.
///
/// # Safety
///
/// `dctx` must be an initialized key schedule, `src` readable for
/// `DES3_EDE_BLOCK_SIZE` bytes and `dst` writable for `DES3_EDE_BLOCK_SIZE`
/// bytes.
#[no_mangle]
pub unsafe extern "C" fn des3_ede_decrypt(
    dctx: *const des3_ede_ctx,
    dst: *mut u8,
    src: *const u8,
) {
    // SAFETY: the caller guarantees the documented pointer contract.
    unsafe {
        let mut kk: *const u32 =
            core::ptr::addr_of!((*dctx).expkey)
                .cast::<u32>()
                .add(DES3_EDE_EXPKEY_WORDS - 2);
        let mut l: u32;
        let mut r: u32;
        let mut i: c_int;

        l = get_unaligned_le32(src);
        r = get_unaligned_le32(src.add(4));

        ip(&mut l, &mut r);
        i = 0;
        while i < 8 {
            round(&mut l, r, &mut kk, -2);
            round(&mut r, l, &mut kk, -2);
            i += 1;
        }
        i = 0;
        while i < 8 {
            round(&mut r, l, &mut kk, -2);
            round(&mut l, r, &mut kk, -2);
            i += 1;
        }
        i = 0;
        while i < 8 {
            round(&mut l, r, &mut kk, -2);
            round(&mut r, l, &mut kk, -2);
            i += 1;
        }
        fp(&mut r, &mut l);

        put_unaligned_le32(r, dst);
        put_unaligned_le32(l, dst.add(4));
    }
}
kernel::export_c_symbol_gpl!(des3_ede_decrypt);

/* Upstream module metadata:
 * MODULE_DESCRIPTION("DES & Triple DES EDE Cipher Algorithms");
 * MODULE_LICENSE("GPL");
 */
module! {
    type: DesModule,
    name: "des",
    description: "DES & Triple DES EDE Cipher Algorithms",
    license: "GPL",
}

struct DesModule;

impl kernel::Module for DesModule {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        // No-op init: upstream has no initcall in this file; the module shell
        // carries only the upstream metadata and KUnit registration.
        Ok(DesModule)
    }
}

#[kunit_tests(des_rust)]
mod tests {
    use super::*;

    /* Real, independently published vectors:
     * - FIPS PUB 46-3 Appendix A: key 133457799BBCDFF1,
     *   plaintext 0123456789ABCDEF, ciphertext 85E813540F0AB405.
     * - Applied Cryptography / kernel testmgr des_tv_template:
     *   key 0123456789ABCDEF, plaintext 0123456789ABCDE7 -> C95744256A5ED31D.
     * - The classic "Now is t" vector: key 0123456789ABCDEF,
     *   plaintext 4E6F772069732074 -> 3FA40E8A984D4815.
     * - Weak-key zero-block vector for key 0101010101010101:
     *   0000000000000000 -> 8CA64DE9C1B123A7 (involution pair).
     * - Triple-DES EDE vectors cross-checked against an independent
     *   implementation (pycryptodome DES3 ECB, which uses the same
     *   E_K3(D_K2(E_K1())) cascade as upstream). */

    const DES_KEY_FIPS46: [u8; 8] = [0x13, 0x34, 0x57, 0x79, 0x9b, 0xbc, 0xdf, 0xf1];
    const DES_PT_FIPS46: [u8; 8] = [0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef];
    const DES_CT_FIPS46: [u8; 8] = [0x85, 0xe8, 0x13, 0x54, 0x0f, 0x0a, 0xb4, 0x05];

    const DES_KEY_AC: [u8; 8] = [0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef];
    const DES_PT_AC: [u8; 8] = [0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xe7];
    const DES_CT_AC: [u8; 8] = [0xc9, 0x57, 0x44, 0x25, 0x6a, 0x5e, 0xd3, 0x1d];
    const DES_PT_NOWIST: [u8; 8] = [0x4e, 0x6f, 0x77, 0x20, 0x69, 0x73, 0x20, 0x74];
    const DES_CT_NOWIST: [u8; 8] = [0x3f, 0xa4, 0x0e, 0x8a, 0x98, 0x4d, 0x48, 0x15];

    const WEAK_KEY_ZERO: [u8; 8] = [0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01];
    const WEAK_CT_ZERO_BLOCK: [u8; 8] = [0x8c, 0xa6, 0x4d, 0xe9, 0xc1, 0xb1, 0x23, 0xa7];
    const WEAK_PT_DEADBEEF: [u8; 8] = [0xde, 0xad, 0xbe, 0xef, 0xca, 0xfe, 0xba, 0xbe];
    const WEAK_CT_DEADBEEF: [u8; 8] = [0x0f, 0x65, 0xbc, 0x91, 0xf0, 0xad, 0xce, 0xfa];

    const TDES_KEY1: [u8; 24] = [
        0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef,
        0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef, 0x01,
        0x45, 0x67, 0x89, 0xab, 0xcd, 0xef, 0x01, 0x23,
    ];
    const TDES_PT1: [u8; 8] = [0x54, 0x68, 0x65, 0x20, 0x71, 0x75, 0x63, 0x6b];
    const TDES_CT1: [u8; 8] = [0xfd, 0x49, 0xdc, 0x75, 0x32, 0x61, 0x76, 0xd8];

    const TDES_KEY2: [u8; 24] = [
        0x9d, 0x40, 0x5d, 0x79, 0xc6, 0x4a, 0xf4, 0x3b,
        0xe2, 0x7b, 0x0c, 0x4e, 0x18, 0xf3, 0x29, 0x51,
        0x6a, 0x8b, 0x0d, 0x3f, 0x27, 0xe1, 0x9c, 0x74,
    ];
    const TDES_CT2: [u8; 8] = [0xab, 0x8f, 0xd3, 0xcd, 0x90, 0xdf, 0x5f, 0x66];

    /* k1 == k2 repeated-key vector (non-FIPS accepts with -ENOKEY):
     * key halves 0123456789ABCDEF | 0123456789ABCDEF | 456789ABCDEF0123,
     * plaintext TDES_PT1 -> 701910B9D533F326. Because D_k2 undoes E_k1 when
     * k1 == k2, this is also the single-DES encryption of TDES_PT1 under
     * 456789ABCDEF0123, independently cross-checking the cascade ordering. */
    const TDES_KEY_K1EQK2: [u8; 24] = [
        0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef,
        0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef,
        0x45, 0x67, 0x89, 0xab, 0xcd, 0xef, 0x01, 0x23,
    ];
    const TDES_CT_K1EQK2: [u8; 8] = [0x70, 0x19, 0x10, 0xb9, 0xd5, 0x33, 0xf3, 0x26];

    /* k1 == k3 (only) vector: accepted with return 0 when not in FIPS mode.
     * key halves 0123456789ABCDEF | 23456789ABCDEF01 | 0123456789ABCDEF,
     * plaintext TDES_PT1 -> AC80E94E4CE75ED3. */
    const TDES_KEY_K1EQK3: [u8; 24] = [
        0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef,
        0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef, 0x01,
        0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef,
    ];
    const TDES_CT_K1EQK3: [u8; 8] = [0xac, 0x80, 0xe9, 0x4e, 0x4c, 0xe7, 0x5e, 0xd3];

    fn expand_des(key: &[u8; 8]) -> (c_int, des_ctx) {
        let mut ctx = des_ctx {
            expkey: [0u32; DES_EXPKEY_WORDS],
        };
        // SAFETY: `ctx` is a valid writable des_ctx and `key` is readable for
        // exactly DES_KEY_SIZE bytes.
        let ret = unsafe {
            des_expand_key(
                core::ptr::addr_of_mut!(ctx),
                key.as_ptr(),
                DES_KEY_SIZE as c_uint,
            )
        };
        (ret, ctx)
    }

    fn encrypt_block(ctx: &des_ctx, pt: &[u8; 8]) -> [u8; 8] {
        let mut out = [0u8; 8];
        // SAFETY: `ctx` is initialized, `pt`/`out` are valid 8-byte buffers.
        unsafe {
            des_encrypt(core::ptr::addr_of!(*ctx), out.as_mut_ptr(), pt.as_ptr());
        }
        out
    }

    fn decrypt_block(ctx: &des_ctx, ct: &[u8; 8]) -> [u8; 8] {
        let mut out = [0u8; 8];
        // SAFETY: `ctx` is initialized, `ct`/`out` are valid 8-byte buffers.
        unsafe {
            des_decrypt(core::ptr::addr_of!(*ctx), out.as_mut_ptr(), ct.as_ptr());
        }
        out
    }

    fn expand_tdes(key: &[u8; 24]) -> (c_int, des3_ede_ctx) {
        let mut ctx = des3_ede_ctx {
            expkey: [0u32; DES3_EDE_EXPKEY_WORDS],
        };
        // SAFETY: `ctx` is a valid writable des3_ede_ctx and `key` is readable
        // for exactly DES3_EDE_KEY_SIZE bytes.
        let ret = unsafe {
            des3_ede_expand_key(
                core::ptr::addr_of_mut!(ctx),
                key.as_ptr(),
                DES3_EDE_KEY_SIZE as c_uint,
            )
        };
        (ret, ctx)
    }

    fn tdes_encrypt_block(ctx: &des3_ede_ctx, pt: &[u8; 8]) -> [u8; 8] {
        let mut out = [0u8; 8];
        // SAFETY: `ctx` is initialized, `pt`/`out` are valid 8-byte buffers.
        unsafe {
            des3_ede_encrypt(core::ptr::addr_of!(*ctx), out.as_mut_ptr(), pt.as_ptr());
        }
        out
    }

    fn tdes_decrypt_block(ctx: &des3_ede_ctx, ct: &[u8; 8]) -> [u8; 8] {
        let mut out = [0u8; 8];
        // SAFETY: `ctx` is initialized, `ct`/`out` are valid 8-byte buffers.
        unsafe {
            des3_ede_decrypt(core::ptr::addr_of!(*ctx), out.as_mut_ptr(), ct.as_ptr());
        }
        out
    }

    #[test]
    fn des_fips46_3_vector_encrypt_decrypt() {
        let (ret, ctx) = expand_des(&DES_KEY_FIPS46);
        assert_eq!(ret, 0);
        assert_eq!(encrypt_block(&ctx, &DES_PT_FIPS46), DES_CT_FIPS46);
        assert_eq!(decrypt_block(&ctx, &DES_CT_FIPS46), DES_PT_FIPS46);
    }

    #[test]
    fn des_applied_cryptography_vectors() {
        let (ret, ctx) = expand_des(&DES_KEY_AC);
        assert_eq!(ret, 0);
        assert_eq!(encrypt_block(&ctx, &DES_PT_AC), DES_CT_AC);
        assert_eq!(decrypt_block(&ctx, &DES_CT_AC), DES_PT_AC);
        assert_eq!(encrypt_block(&ctx, &DES_PT_NOWIST), DES_CT_NOWIST);
        assert_eq!(decrypt_block(&ctx, &DES_CT_NOWIST), DES_PT_NOWIST);
    }

    #[test]
    fn des_weak_keys_return_enokey_but_expand() {
        // The four canonical weak keys plus two semi-weak keys all produce
        // the constant or alternating C/D register patterns that upstream's
        // FIPS 74 based check detects.
        let weak_keys: [[u8; 8]; 6] = [
            [0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01],
            [0xfe, 0xfe, 0xfe, 0xfe, 0xfe, 0xfe, 0xfe, 0xfe],
            [0xe0, 0xe0, 0xe0, 0xe0, 0xf1, 0xf1, 0xf1, 0xf1],
            [0x1f, 0x1f, 0x1f, 0x1f, 0x0e, 0x0e, 0x0e, 0x0e],
            [0x01, 0xfe, 0x01, 0xfe, 0x01, 0xfe, 0x01, 0xfe],
            [0xfe, 0x01, 0xfe, 0x01, 0xfe, 0x01, 0xfe, 0x01],
        ];
        let mut i = 0usize;
        while i < weak_keys.len() {
            let (ret, _ctx) = expand_des(&weak_keys[i]);
            assert_eq!(ret, ENOKEY);
            i += 1;
        }

        // Upstream still writes the schedule for weak keys: encryption with
        // the canonical weak key must match the real published vectors.
        let (ret, ctx) = expand_des(&WEAK_KEY_ZERO);
        assert_eq!(ret, ENOKEY);
        let zero = [0u8; 8];
        assert_eq!(encrypt_block(&ctx, &zero), WEAK_CT_ZERO_BLOCK);
        assert_eq!(encrypt_block(&ctx, &WEAK_PT_DEADBEEF), WEAK_CT_DEADBEEF);
        // Weak-key encryption is an involution: E(E(x)) == x.
        let once = encrypt_block(&ctx, &zero);
        assert_eq!(encrypt_block(&ctx, &once), zero);
    }

    #[test]
    fn des_nonweak_keys_accepted() {
        let (ret, _ctx) = expand_des(&DES_KEY_FIPS46);
        assert_eq!(ret, 0);
        let (ret2, _ctx2) = expand_des(&DES_KEY_AC);
        assert_eq!(ret2, 0);
        let strong: [u8; 8] = [0x9d, 0x40, 0x5d, 0x79, 0xc6, 0x4a, 0xf4, 0x3b];
        let (ret3, _ctx3) = expand_des(&strong);
        assert_eq!(ret3, 0);
    }

    #[test]
    fn des_weak_detection_is_parity_independent() {
        // Upstream's check operates on the PC1 output, in which the parity
        // bit of each key byte never participates. The all-zero key is the
        // parity-stripped twin of 0101010101010101 and is equally weak, as
        // are other parity variants; a near-zero non-weak key is not.
        let zero_key = [0u8; 8];
        let (ret, _ctx) = expand_des(&zero_key);
        assert_eq!(ret, ENOKEY);
        let parity_variant: [u8; 8] = [0x00, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01];
        let (ret2, _ctx2) = expand_des(&parity_variant);
        assert_eq!(ret2, ENOKEY);
        let near_zero: [u8; 8] = [0x02, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00];
        let (ret3, _ctx3) = expand_des(&near_zero);
        assert_eq!(ret3, 0);
    }

    #[test]
    fn des_invalid_key_lengths_rejected() {
        let key = [0u8; 9];
        let mut ctx = des_ctx {
            expkey: [0u32; DES_EXPKEY_WORDS],
        };
        let bad_lens: [c_uint; 4] = [0, 7, 9, 16];
        let mut i = 0usize;
        while i < bad_lens.len() {
            // SAFETY: `ctx` and `key` are valid; no key bytes may be read for
            // the wrong lengths (upstream checks the length first), so passing
            // a null key pointer for one case is contractually safe as well.
            let ret = unsafe {
                des_expand_key(
                    core::ptr::addr_of_mut!(ctx),
                    key.as_ptr(),
                    bad_lens[i],
                )
            };
            assert_eq!(ret, EINVAL);
            i += 1;
        }
        // SAFETY: keylen != DES_KEY_SIZE is rejected before any dereference.
        let ret_null = unsafe { des_expand_key(core::ptr::addr_of_mut!(ctx), core::ptr::null(), 0) };
        assert_eq!(ret_null, EINVAL);
    }

    #[test]
    fn des_unaligned_io_matches_aligned() {
        let (_ret, ctx) = expand_des(&DES_KEY_AC);
        let mut src_backing = [0u8; 16];
        let mut dst_backing = [0u8; 16];
        let mut i = 0usize;
        while i < 8 {
            src_backing[1 + i] = DES_PT_AC[i];
            i += 1;
        }
        // SAFETY: offsets 1..9 of src_backing and 2..10 of dst_backing are
        // valid 8-byte windows and deliberately unaligned.
        unsafe {
            des_encrypt(
                core::ptr::addr_of!(ctx),
                dst_backing.as_mut_ptr().add(2),
                src_backing.as_ptr().add(1),
            );
        }
        let mut j = 0usize;
        while j < 8 {
            assert_eq!(dst_backing[2 + j], DES_CT_AC[j]);
            j += 1;
        }
    }

    #[test]
    fn des_in_place_encrypt_decrypt() {
        let (_ret, ctx) = expand_des(&DES_KEY_AC);
        let mut buf = DES_PT_AC;
        // SAFETY: `buf` is a valid 8-byte buffer; in-place operation is
        // supported by the ABI because input reads precede output writes.
        unsafe {
            des_encrypt(core::ptr::addr_of!(ctx), buf.as_mut_ptr(), buf.as_ptr());
        }
        assert_eq!(buf, DES_CT_AC);
        // SAFETY: same in-place contract for decryption.
        unsafe {
            des_decrypt(core::ptr::addr_of!(ctx), buf.as_mut_ptr(), buf.as_ptr());
        }
        assert_eq!(buf, DES_PT_AC);
    }

    #[test]
    fn des3_ede_vectors_encrypt_decrypt() {
        let (ret, ctx) = expand_tdes(&TDES_KEY1);
        assert_eq!(ret, 0);
        assert_eq!(tdes_encrypt_block(&ctx, &TDES_PT1), TDES_CT1);
        assert_eq!(tdes_decrypt_block(&ctx, &TDES_CT1), TDES_PT1);

        let (ret2, ctx2) = expand_tdes(&TDES_KEY2);
        assert_eq!(ret2, 0);
        assert_eq!(tdes_encrypt_block(&ctx2, &DES_PT_NOWIST), TDES_CT2);
        assert_eq!(tdes_decrypt_block(&ctx2, &TDES_CT2), DES_PT_NOWIST);
    }

    #[test]
    fn des3_invalid_key_lengths_rejected() {
        let key = [0u8; 25];
        let mut ctx = des3_ede_ctx {
            expkey: [0u32; DES3_EDE_EXPKEY_WORDS],
        };
        let bad_lens: [c_uint; 5] = [0, 8, 16, 23, 25];
        let mut i = 0usize;
        while i < bad_lens.len() {
            // SAFETY: `ctx` and `key` are valid; wrong lengths are rejected
            // before any key byte is read.
            let ret = unsafe {
                des3_ede_expand_key(
                    core::ptr::addr_of_mut!(ctx),
                    key.as_ptr(),
                    bad_lens[i],
                )
            };
            assert_eq!(ret, EINVAL);
            i += 1;
        }
        // SAFETY: keylen != DES3_EDE_KEY_SIZE is rejected before any
        // dereference.
        let ret_null =
            unsafe { des3_ede_expand_key(core::ptr::addr_of_mut!(ctx), core::ptr::null(), 16) };
        assert_eq!(ret_null, EINVAL);
    }

    #[test]
    fn des3_repeated_key_semantics_non_fips_and_fips() {
        let fips = fips_enabled();

        // k1 == k2: bad. Non-FIPS (with check_weak == true, as upstream
        // des3_ede_expand_key always passes) yields -ENOKEY yet still expands
        // the schedule; FIPS yields -EINVAL and no expansion.
        let (ret, ctx) = expand_tdes(&TDES_KEY_K1EQK2);
        if fips {
            assert_eq!(ret, EINVAL);
        } else {
            assert_eq!(ret, ENOKEY);
            // The expansion still happened and matches the real vector (which
            // equals single-DES under the third key, cross-checking ordering).
            assert_eq!(tdes_encrypt_block(&ctx, &TDES_PT1), TDES_CT_K1EQK2);
            assert_eq!(tdes_decrypt_block(&ctx, &TDES_CT_K1EQK2), TDES_PT1);
        }

        // k2 == k3: same rejection class as k1 == k2.
        let key_k2eqk3: [u8; 24] = [
            0x45, 0x67, 0x89, 0xab, 0xcd, 0xef, 0x01, 0x23,
            0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef,
            0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef,
        ];
        let (ret2, _ctx2) = expand_tdes(&key_k2eqk3);
        if fips {
            assert_eq!(ret2, EINVAL);
        } else {
            assert_eq!(ret2, ENOKEY);
        }

        // k1 == k3 only: accepted with return 0 when not in FIPS mode, because
        // the k1 == k3 comparison is FIPS-only upstream; rejected with -EINVAL
        // in FIPS mode.
        let (ret3, ctx3) = expand_tdes(&TDES_KEY_K1EQK3);
        if fips {
            assert_eq!(ret3, EINVAL);
        } else {
            assert_eq!(ret3, 0);
            assert_eq!(tdes_encrypt_block(&ctx3, &TDES_PT1), TDES_CT_K1EQK3);
            assert_eq!(tdes_decrypt_block(&ctx3, &TDES_CT_K1EQK3), TDES_PT1);
        }

        // All-distinct keys are accepted in both modes.
        let (ret4, _ctx4) = expand_tdes(&TDES_KEY1);
        assert_eq!(ret4, 0);
    }

    #[test]
    fn des3_in_place_encrypt_decrypt() {
        let (ret, ctx) = expand_tdes(&TDES_KEY1);
        assert_eq!(ret, 0);
        let mut buf = TDES_PT1;
        // SAFETY: `buf` is a valid 8-byte buffer; in-place operation is
        // supported by the ABI because input reads precede output writes.
        unsafe {
            des3_ede_encrypt(core::ptr::addr_of!(ctx), buf.as_mut_ptr(), buf.as_ptr());
        }
        assert_eq!(buf, TDES_CT1);
        // SAFETY: same in-place contract for decryption.
        unsafe {
            des3_ede_decrypt(core::ptr::addr_of!(ctx), buf.as_mut_ptr(), buf.as_ptr());
        }
        assert_eq!(buf, TDES_PT1);
    }
}
