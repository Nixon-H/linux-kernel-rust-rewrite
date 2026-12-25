// SPDX-License-Identifier: GPL-2.0
// lib/crypto/aes.c — exact Rust transcription (batch 0241)
//
// Software AES: tables, key expansion, single-block encrypt/decrypt, and the
// ECB/CBC/CTR/XTS/GCM/CCM/CBC-MAC mode families, with the x86 arch dispatch
// layer (lib/crypto/x86/aes.h) inlined per upstream -I$(src)/$(SRCARCH)
// #include "aes.h": AES-NI static-key dispatch wrapping asm round functions.
//
// Config gates in this build: AES_ARCH=y CBC=y CTR=y ECB=y GCM=y XTS=y;
// CBC_MACS=n CCM=n FIPS=n. Config-gated families are transcribed faithfully
// (1:1 port) and compile out identically to upstream.
//
// Object-verified compositions:
//   - aes_enckey: len@0, nrounds@4, k@0x10 (mov 0x4/lea 0x10 in encrypt_arch)
//   - static key have_aes: movl key,%eax; test %eax,%eax; jle — positive=on
//   - boot_cpu_has(AES): 32-bit capability word load + bt $0x19
//   - kernel_fpu_begin() = kernel_fpu_begin_mask(KFPU_MXCSR=2) extern call
//   - fips_enabled compile-time 0: FIPS test calls dead-eliminated upstream
//     identically (static test functions unreferenced, dropped from object)

#![allow(dead_code)]
#![allow(missing_docs)]
#![allow(non_upper_case_globals)]
#![allow(non_snake_case)]
#![allow(static_mut_refs)]
#![allow(unused_unsafe)]
#![allow(unreachable_pub)]

use core::ffi::{c_int, c_uint, c_void};

mod bindings {
    use core::ffi::c_void;
    extern "C" {
        // aesni asm round functions — arch/x86 asm, resolved at link time.
        pub fn aes128_expandkey_aesni(rndkeys: *mut u32, inv_rndkeys: *mut u32, in_key: *const u8);
        pub fn aes256_expandkey_aesni(rndkeys: *mut u32, inv_rndkeys: *mut u32, in_key: *const u8);
        pub fn aes_encrypt_aesni(rndkeys: *const u32, nrounds: core::ffi::c_int, out: *mut u8, in_: *const u8);
        pub fn aes_decrypt_aesni(inv_rndkeys: *const u32, nrounds: core::ffi::c_int, out: *mut u8, in_: *const u8);
    }
    extern "C" {
        // ghash — lib/crypto/ghash.c (not yet migrated; asm-accelerated).
        pub fn ghash_preparekey(key: *mut c_void, h: *const u8);
        pub fn ghash_update(ctx: *mut c_void, data: *const u8, len: usize);
        pub fn ghash_final(ctx: *mut c_void, out: *mut u8);
    }
    extern "C" {
        pub fn irq_fpu_usable() -> bool;
        pub fn kernel_fpu_begin_mask(mask: core::ffi::c_uint);
        pub fn kernel_fpu_end();
        pub static boot_cpu_data: c_void;
    }
    extern "C" {
        // Rust-to-Rust: lib/crypto/utils.c.rs + memneq.c.rs artifacts.
        pub fn __crypto_xor(dst: *mut u8, src1: *const u8, src2: *const u8, size: core::ffi::c_uint);
        pub fn __crypto_memneq(a: *const c_void, b: *const c_void, size: usize) -> core::ffi::c_int;
    }
}
use bindings::*;

// ---------------------------------------------------------------------------
// inline compositions
// ---------------------------------------------------------------------------

#[inline(always)]
fn ror32(x: u32, n: u32) -> u32 { x.rotate_right(n) }
#[inline(always)]
fn rol32(x: u32, n: u32) -> u32 { x.rotate_left(n) }

/// get_unaligned_le32 — x86: plain unaligned load, no byte shuffle (LE host).
#[inline(always)]
unsafe fn get_unaligned_le32(p: *const u8) -> u32 {
    unsafe { (p as *const u32).read_unaligned() }
}
#[inline(always)]
unsafe fn put_unaligned_le32(v: u32, p: *mut u8) {
    unsafe { (p as *mut u32).write_unaligned(v) }
}
#[inline(always)]
unsafe fn get_unaligned_le64(p: *const u8) -> u64 {
    unsafe { (p as *const u64).read_unaligned() }
}
#[inline(always)]
unsafe fn put_unaligned_le64(v: u64, p: *mut u8) {
    unsafe { (p as *mut u64).write_unaligned(v) }
}
// aligned-slice variants for typed pointers (get_unaligned on typed members)
#[inline(always)]
unsafe fn get_unaligned_u32p(p: *const u32) -> u32 {
    unsafe { (p as *const u32).read_unaligned() }
}
#[inline(always)]
unsafe fn put_unaligned_u32p(v: u32, p: *mut u32) {
    unsafe { (p as *mut u32).write_unaligned(v) }
}

/// memzero_explicit — memset(0) + barrier. Object-verified: emitted as a
/// local outlined function upstream too; the barrier is a compiler barrier.
#[inline(always)]
unsafe fn memzero_explicit(p: *mut c_void, len: usize) {
    unsafe {
        core::ptr::write_bytes(p as *mut u8, 0, len);
        core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::SeqCst);
    }
}

/// crypto_xor/crypto_xor_cpy — include/crypto/utils.h inline dispatch.
/// upstream branches on __builtin_constant_p(size) && size%8==0: constant
/// call sites (AES_BLOCK_SIZE literals) compile the wordwise path inline;
/// variable-size call sites call the 4-arity extern __crypto_xor — for
/// crypto_xor with dst as src1 too. Transcribed as two explicit forms,
/// selected per call site exactly as upstream compilation does.
#[inline(always)]
unsafe fn crypto_xor_words(dst: *mut u8, src: *const u8, size: usize) {
    unsafe {
        let mut d = dst as *mut u64;
        let mut s = src as *const u64;
        let mut sz = size;
        while sz > 0 {
            let l = d.read_unaligned() ^ s.read_unaligned();
            d.write_unaligned(l);
            d = d.add(1);
            s = s.add(1);
            sz -= 8;
        }
    }
}

#[inline(always)]
unsafe fn crypto_xor_cpy_words(dst: *mut u8, src1: *const u8, src2: *const u8, size: usize) {
    unsafe {
        let mut d = dst as *mut u64;
        let mut a = src1 as *const u64;
        let mut b = src2 as *const u64;
        let mut sz = size;
        while sz > 0 {
            d.write_unaligned(a.read_unaligned() ^ b.read_unaligned());
            d = d.add(1);
            a = a.add(1);
            b = b.add(1);
            sz -= 8;
        }
    }
}

/// variable-size crypto_xor — upstream extern fallback: __crypto_xor(dst, dst, src, size)
#[inline(always)]
unsafe fn crypto_xor_var(dst: *mut u8, src: *const u8, size: usize) {
    unsafe { __crypto_xor(dst, dst as *const u8, src, size as core::ffi::c_uint) }
}
/// variable-size crypto_xor_cpy — upstream extern fallback.
#[inline(always)]
unsafe fn crypto_xor_cpy_var(dst: *mut u8, src1: *const u8, src2: *const u8, size: usize) {
    unsafe { __crypto_xor(dst, src1, src2, size as core::ffi::c_uint) }
}
// AES tables — mechanically transcoded from lib/crypto/aes.c, byte-exact.
// ____cacheline_aligned = 64-byte alignment on x86 (L1_CACHE_BYTES=64).

#[repr(C, align(64))]
struct AlignedU8x256([u8; 256]);
#[repr(C, align(64))]
struct AlignedU32x256([u32; 256]);

// upstream: static aes_sbox + extern crypto_aes_sbox __alias — same bytes,
// exported symbol is crypto_aes_sbox; internal references use the alias target.
#[no_mangle]
static crypto_aes_sbox: AlignedU8x256 = AlignedU8x256([
    0x63, 0x7c, 0x77, 0x7b, 0xf2, 0x6b, 0x6f, 0xc5,
    0x30, 0x01, 0x67, 0x2b, 0xfe, 0xd7, 0xab, 0x76,
    0xca, 0x82, 0xc9, 0x7d, 0xfa, 0x59, 0x47, 0xf0,
    0xad, 0xd4, 0xa2, 0xaf, 0x9c, 0xa4, 0x72, 0xc0,
    0xb7, 0xfd, 0x93, 0x26, 0x36, 0x3f, 0xf7, 0xcc,
    0x34, 0xa5, 0xe5, 0xf1, 0x71, 0xd8, 0x31, 0x15,
    0x04, 0xc7, 0x23, 0xc3, 0x18, 0x96, 0x05, 0x9a,
    0x07, 0x12, 0x80, 0xe2, 0xeb, 0x27, 0xb2, 0x75,
    0x09, 0x83, 0x2c, 0x1a, 0x1b, 0x6e, 0x5a, 0xa0,
    0x52, 0x3b, 0xd6, 0xb3, 0x29, 0xe3, 0x2f, 0x84,
    0x53, 0xd1, 0x00, 0xed, 0x20, 0xfc, 0xb1, 0x5b,
    0x6a, 0xcb, 0xbe, 0x39, 0x4a, 0x4c, 0x58, 0xcf,
    0xd0, 0xef, 0xaa, 0xfb, 0x43, 0x4d, 0x33, 0x85,
    0x45, 0xf9, 0x02, 0x7f, 0x50, 0x3c, 0x9f, 0xa8,
    0x51, 0xa3, 0x40, 0x8f, 0x92, 0x9d, 0x38, 0xf5,
    0xbc, 0xb6, 0xda, 0x21, 0x10, 0xff, 0xf3, 0xd2,
    0xcd, 0x0c, 0x13, 0xec, 0x5f, 0x97, 0x44, 0x17,
    0xc4, 0xa7, 0x7e, 0x3d, 0x64, 0x5d, 0x19, 0x73,
    0x60, 0x81, 0x4f, 0xdc, 0x22, 0x2a, 0x90, 0x88,
    0x46, 0xee, 0xb8, 0x14, 0xde, 0x5e, 0x0b, 0xdb,
    0xe0, 0x32, 0x3a, 0x0a, 0x49, 0x06, 0x24, 0x5c,
    0xc2, 0xd3, 0xac, 0x62, 0x91, 0x95, 0xe4, 0x79,
    0xe7, 0xc8, 0x37, 0x6d, 0x8d, 0xd5, 0x4e, 0xa9,
    0x6c, 0x56, 0xf4, 0xea, 0x65, 0x7a, 0xae, 0x08,
    0xba, 0x78, 0x25, 0x2e, 0x1c, 0xa6, 0xb4, 0xc6,
    0xe8, 0xdd, 0x74, 0x1f, 0x4b, 0xbd, 0x8b, 0x8a,
    0x70, 0x3e, 0xb5, 0x66, 0x48, 0x03, 0xf6, 0x0e,
    0x61, 0x35, 0x57, 0xb9, 0x86, 0xc1, 0x1d, 0x9e,
    0xe1, 0xf8, 0x98, 0x11, 0x69, 0xd9, 0x8e, 0x94,
    0x9b, 0x1e, 0x87, 0xe9, 0xce, 0x55, 0x28, 0xdf,
    0x8c, 0xa1, 0x89, 0x0d, 0xbf, 0xe6, 0x42, 0x68,
    0x41, 0x99, 0x2d, 0x0f, 0xb0, 0x54, 0xbb, 0x16,
]);

#[no_mangle]
static crypto_aes_inv_sbox: AlignedU8x256 = AlignedU8x256([
    0x52, 0x09, 0x6a, 0xd5, 0x30, 0x36, 0xa5, 0x38,
    0xbf, 0x40, 0xa3, 0x9e, 0x81, 0xf3, 0xd7, 0xfb,
    0x7c, 0xe3, 0x39, 0x82, 0x9b, 0x2f, 0xff, 0x87,
    0x34, 0x8e, 0x43, 0x44, 0xc4, 0xde, 0xe9, 0xcb,
    0x54, 0x7b, 0x94, 0x32, 0xa6, 0xc2, 0x23, 0x3d,
    0xee, 0x4c, 0x95, 0x0b, 0x42, 0xfa, 0xc3, 0x4e,
    0x08, 0x2e, 0xa1, 0x66, 0x28, 0xd9, 0x24, 0xb2,
    0x76, 0x5b, 0xa2, 0x49, 0x6d, 0x8b, 0xd1, 0x25,
    0x72, 0xf8, 0xf6, 0x64, 0x86, 0x68, 0x98, 0x16,
    0xd4, 0xa4, 0x5c, 0xcc, 0x5d, 0x65, 0xb6, 0x92,
    0x6c, 0x70, 0x48, 0x50, 0xfd, 0xed, 0xb9, 0xda,
    0x5e, 0x15, 0x46, 0x57, 0xa7, 0x8d, 0x9d, 0x84,
    0x90, 0xd8, 0xab, 0x00, 0x8c, 0xbc, 0xd3, 0x0a,
    0xf7, 0xe4, 0x58, 0x05, 0xb8, 0xb3, 0x45, 0x06,
    0xd0, 0x2c, 0x1e, 0x8f, 0xca, 0x3f, 0x0f, 0x02,
    0xc1, 0xaf, 0xbd, 0x03, 0x01, 0x13, 0x8a, 0x6b,
    0x3a, 0x91, 0x11, 0x41, 0x4f, 0x67, 0xdc, 0xea,
    0x97, 0xf2, 0xcf, 0xce, 0xf0, 0xb4, 0xe6, 0x73,
    0x96, 0xac, 0x74, 0x22, 0xe7, 0xad, 0x35, 0x85,
    0xe2, 0xf9, 0x37, 0xe8, 0x1c, 0x75, 0xdf, 0x6e,
    0x47, 0xf1, 0x1a, 0x71, 0x1d, 0x29, 0xc5, 0x89,
    0x6f, 0xb7, 0x62, 0x0e, 0xaa, 0x18, 0xbe, 0x1b,
    0xfc, 0x56, 0x3e, 0x4b, 0xc6, 0xd2, 0x79, 0x20,
    0x9a, 0xdb, 0xc0, 0xfe, 0x78, 0xcd, 0x5a, 0xf4,
    0x1f, 0xdd, 0xa8, 0x33, 0x88, 0x07, 0xc7, 0x31,
    0xb1, 0x12, 0x10, 0x59, 0x27, 0x80, 0xec, 0x5f,
    0x60, 0x51, 0x7f, 0xa9, 0x19, 0xb5, 0x4a, 0x0d,
    0x2d, 0xe5, 0x7a, 0x9f, 0x93, 0xc9, 0x9c, 0xef,
    0xa0, 0xe0, 0x3b, 0x4d, 0xae, 0x2a, 0xf5, 0xb0,
    0xc8, 0xeb, 0xbb, 0x3c, 0x83, 0x53, 0x99, 0x61,
    0x17, 0x2b, 0x04, 0x7e, 0xba, 0x77, 0xd6, 0x26,
    0xe1, 0x69, 0x14, 0x63, 0x55, 0x21, 0x0c, 0x7d,
]);

// crypto_aes_sbox / crypto_aes_inv_sbox are __alias(aes_sbox) — same symbol
// exported under the crypto_* name. Emitted as aliased linkage below.

#[no_mangle]
#[allow(non_upper_case_globals)]
static aes_enc_tab: AlignedU32x256 = AlignedU32x256([
    0xa56363c6, 0x847c7cf8, 0x997777ee, 0x8d7b7bf6, 0x0df2f2ff, 0xbd6b6bd6,
    0xb16f6fde, 0x54c5c591, 0x50303060, 0x03010102, 0xa96767ce, 0x7d2b2b56,
    0x19fefee7, 0x62d7d7b5, 0xe6abab4d, 0x9a7676ec, 0x45caca8f, 0x9d82821f,
    0x40c9c989, 0x877d7dfa, 0x15fafaef, 0xeb5959b2, 0xc947478e, 0x0bf0f0fb,
    0xecadad41, 0x67d4d4b3, 0xfda2a25f, 0xeaafaf45, 0xbf9c9c23, 0xf7a4a453,
    0x967272e4, 0x5bc0c09b, 0xc2b7b775, 0x1cfdfde1, 0xae93933d, 0x6a26264c,
    0x5a36366c, 0x413f3f7e, 0x02f7f7f5, 0x4fcccc83, 0x5c343468, 0xf4a5a551,
    0x34e5e5d1, 0x08f1f1f9, 0x937171e2, 0x73d8d8ab, 0x53313162, 0x3f15152a,
    0x0c040408, 0x52c7c795, 0x65232346, 0x5ec3c39d, 0x28181830, 0xa1969637,
    0x0f05050a, 0xb59a9a2f, 0x0907070e, 0x36121224, 0x9b80801b, 0x3de2e2df,
    0x26ebebcd, 0x6927274e, 0xcdb2b27f, 0x9f7575ea, 0x1b090912, 0x9e83831d,
    0x742c2c58, 0x2e1a1a34, 0x2d1b1b36, 0xb26e6edc, 0xee5a5ab4, 0xfba0a05b,
    0xf65252a4, 0x4d3b3b76, 0x61d6d6b7, 0xceb3b37d, 0x7b292952, 0x3ee3e3dd,
    0x712f2f5e, 0x97848413, 0xf55353a6, 0x68d1d1b9, 0x00000000, 0x2cededc1,
    0x60202040, 0x1ffcfce3, 0xc8b1b179, 0xed5b5bb6, 0xbe6a6ad4, 0x46cbcb8d,
    0xd9bebe67, 0x4b393972, 0xde4a4a94, 0xd44c4c98, 0xe85858b0, 0x4acfcf85,
    0x6bd0d0bb, 0x2aefefc5, 0xe5aaaa4f, 0x16fbfbed, 0xc5434386, 0xd74d4d9a,
    0x55333366, 0x94858511, 0xcf45458a, 0x10f9f9e9, 0x06020204, 0x817f7ffe,
    0xf05050a0, 0x443c3c78, 0xba9f9f25, 0xe3a8a84b, 0xf35151a2, 0xfea3a35d,
    0xc0404080, 0x8a8f8f05, 0xad92923f, 0xbc9d9d21, 0x48383870, 0x04f5f5f1,
    0xdfbcbc63, 0xc1b6b677, 0x75dadaaf, 0x63212142, 0x30101020, 0x1affffe5,
    0x0ef3f3fd, 0x6dd2d2bf, 0x4ccdcd81, 0x140c0c18, 0x35131326, 0x2fececc3,
    0xe15f5fbe, 0xa2979735, 0xcc444488, 0x3917172e, 0x57c4c493, 0xf2a7a755,
    0x827e7efc, 0x473d3d7a, 0xac6464c8, 0xe75d5dba, 0x2b191932, 0x957373e6,
    0xa06060c0, 0x98818119, 0xd14f4f9e, 0x7fdcdca3, 0x66222244, 0x7e2a2a54,
    0xab90903b, 0x8388880b, 0xca46468c, 0x29eeeec7, 0xd3b8b86b, 0x3c141428,
    0x79dedea7, 0xe25e5ebc, 0x1d0b0b16, 0x76dbdbad, 0x3be0e0db, 0x56323264,
    0x4e3a3a74, 0x1e0a0a14, 0xdb494992, 0x0a06060c, 0x6c242448, 0xe45c5cb8,
    0x5dc2c29f, 0x6ed3d3bd, 0xefacac43, 0xa66262c4, 0xa8919139, 0xa4959531,
    0x37e4e4d3, 0x8b7979f2, 0x32e7e7d5, 0x43c8c88b, 0x5937376e, 0xb76d6dda,
    0x8c8d8d01, 0x64d5d5b1, 0xd24e4e9c, 0xe0a9a949, 0xb46c6cd8, 0xfa5656ac,
    0x07f4f4f3, 0x25eaeacf, 0xaf6565ca, 0x8e7a7af4, 0xe9aeae47, 0x18080810,
    0xd5baba6f, 0x887878f0, 0x6f25254a, 0x722e2e5c, 0x241c1c38, 0xf1a6a657,
    0xc7b4b473, 0x51c6c697, 0x23e8e8cb, 0x7cdddda1, 0x9c7474e8, 0x211f1f3e,
    0xdd4b4b96, 0xdcbdbd61, 0x868b8b0d, 0x858a8a0f, 0x907070e0, 0x423e3e7c,
    0xc4b5b571, 0xaa6666cc, 0xd8484890, 0x05030306, 0x01f6f6f7, 0x120e0e1c,
    0xa36161c2, 0x5f35356a, 0xf95757ae, 0xd0b9b969, 0x91868617, 0x58c1c199,
    0x271d1d3a, 0xb99e9e27, 0x38e1e1d9, 0x13f8f8eb, 0xb398982b, 0x33111122,
    0xbb6969d2, 0x70d9d9a9, 0x898e8e07, 0xa7949433, 0xb69b9b2d, 0x221e1e3c,
    0x92878715, 0x20e9e9c9, 0x49cece87, 0xff5555aa, 0x78282850, 0x7adfdfa5,
    0x8f8c8c03, 0xf8a1a159, 0x80898909, 0x170d0d1a, 0xdabfbf65, 0x31e6e6d7,
    0xc6424284, 0xb86868d0, 0xc3414182, 0xb0999929, 0x772d2d5a, 0x110f0f1e,
    0xcbb0b07b, 0xfc5454a8, 0xd6bbbb6d, 0x3a16162c,
]);

#[no_mangle]
#[allow(non_upper_case_globals)]
static aes_dec_tab: AlignedU32x256 = AlignedU32x256([
    0x50a7f451, 0x5365417e, 0xc3a4171a, 0x965e273a, 0xcb6bab3b, 0xf1459d1f,
    0xab58faac, 0x9303e34b, 0x55fa3020, 0xf66d76ad, 0x9176cc88, 0x254c02f5,
    0xfcd7e54f, 0xd7cb2ac5, 0x80443526, 0x8fa362b5, 0x495ab1de, 0x671bba25,
    0x980eea45, 0xe1c0fe5d, 0x02752fc3, 0x12f04c81, 0xa397468d, 0xc6f9d36b,
    0xe75f8f03, 0x959c9215, 0xeb7a6dbf, 0xda595295, 0x2d83bed4, 0xd3217458,
    0x2969e049, 0x44c8c98e, 0x6a89c275, 0x78798ef4, 0x6b3e5899, 0xdd71b927,
    0xb64fe1be, 0x17ad88f0, 0x66ac20c9, 0xb43ace7d, 0x184adf63, 0x82311ae5,
    0x60335197, 0x457f5362, 0xe07764b1, 0x84ae6bbb, 0x1ca081fe, 0x942b08f9,
    0x58684870, 0x19fd458f, 0x876cde94, 0xb7f87b52, 0x23d373ab, 0xe2024b72,
    0x578f1fe3, 0x2aab5566, 0x0728ebb2, 0x03c2b52f, 0x9a7bc586, 0xa50837d3,
    0xf2872830, 0xb2a5bf23, 0xba6a0302, 0x5c8216ed, 0x2b1ccf8a, 0x92b479a7,
    0xf0f207f3, 0xa1e2694e, 0xcdf4da65, 0xd5be0506, 0x1f6234d1, 0x8afea6c4,
    0x9d532e34, 0xa055f3a2, 0x32e18a05, 0x75ebf6a4, 0x39ec830b, 0xaaef6040,
    0x069f715e, 0x51106ebd, 0xf98a213e, 0x3d06dd96, 0xae053edd, 0x46bde64d,
    0xb58d5491, 0x055dc471, 0x6fd40604, 0xff155060, 0x24fb9819, 0x97e9bdd6,
    0xcc434089, 0x779ed967, 0xbd42e8b0, 0x888b8907, 0x385b19e7, 0xdbeec879,
    0x470a7ca1, 0xe90f427c, 0xc91e84f8, 0x00000000, 0x83868009, 0x48ed2b32,
    0xac70111e, 0x4e725a6c, 0xfbff0efd, 0x5638850f, 0x1ed5ae3d, 0x27392d36,
    0x64d90f0a, 0x21a65c68, 0xd1545b9b, 0x3a2e3624, 0xb1670a0c, 0x0fe75793,
    0xd296eeb4, 0x9e919b1b, 0x4fc5c080, 0xa220dc61, 0x694b775a, 0x161a121c,
    0x0aba93e2, 0xe52aa0c0, 0x43e0223c, 0x1d171b12, 0x0b0d090e, 0xadc78bf2,
    0xb9a8b62d, 0xc8a91e14, 0x8519f157, 0x4c0775af, 0xbbdd99ee, 0xfd607fa3,
    0x9f2601f7, 0xbcf5725c, 0xc53b6644, 0x347efb5b, 0x7629438b, 0xdcc623cb,
    0x68fcedb6, 0x63f1e4b8, 0xcadc31d7, 0x10856342, 0x40229713, 0x2011c684,
    0x7d244a85, 0xf83dbbd2, 0x1132f9ae, 0x6da129c7, 0x4b2f9e1d, 0xf330b2dc,
    0xec52860d, 0xd0e3c177, 0x6c16b32b, 0x99b970a9, 0xfa489411, 0x2264e947,
    0xc48cfca8, 0x1a3ff0a0, 0xd82c7d56, 0xef903322, 0xc74e4987, 0xc1d138d9,
    0xfea2ca8c, 0x360bd498, 0xcf81f5a6, 0x28de7aa5, 0x268eb7da, 0xa4bfad3f,
    0xe49d3a2c, 0x0d927850, 0x9bcc5f6a, 0x62467e54, 0xc2138df6, 0xe8b8d890,
    0x5ef7392e, 0xf5afc382, 0xbe805d9f, 0x7c93d069, 0xa92dd56f, 0xb31225cf,
    0x3b99acc8, 0xa77d1810, 0x6e639ce8, 0x7bbb3bdb, 0x097826cd, 0xf418596e,
    0x01b79aec, 0xa89a4f83, 0x656e95e6, 0x7ee6ffaa, 0x08cfbc21, 0xe6e815ef,
    0xd99be7ba, 0xce366f4a, 0xd4099fea, 0xd67cb029, 0xafb2a431, 0x31233f2a,
    0x3094a5c6, 0xc066a235, 0x37bc4e74, 0xa6ca82fc, 0xb0d090e0, 0x15d8a733,
    0x4a9804f1, 0xf7daec41, 0x0e50cd7f, 0x2ff69117, 0x8dd64d76, 0x4db0ef43,
    0x544daacc, 0xdf0496e4, 0xe3b5d19e, 0x1b886a4c, 0xb81f2cc1, 0x7f516546,
    0x04ea5e9d, 0x5d358c01, 0x737487fa, 0x2e410bfb, 0x5a1d67b3, 0x52d2db92,
    0x335610e9, 0x1347d66d, 0x8c61d79a, 0x7a0ca137, 0x8e14f859, 0x893c13eb,
    0xee27a9ce, 0x35c961b7, 0xede51ce1, 0x3cb1477a, 0x59dfd29c, 0x3f73f255,
    0x79ce1418, 0xbf37c773, 0xeacdf753, 0x5baafd5f, 0x146f3ddf, 0x86db4478,
    0x81f3afca, 0x3ec468b9, 0x2c342438, 0x5f40a3c2, 0x72c31d16, 0x0c25e2bc,
    0x8b493c28, 0x41950dff, 0x7101a839, 0xdeb30c08, 0x9ce4b4d8, 0x90c15664,
    0x6184cb7b, 0x70b632d5, 0x745c6c48, 0x4257b8d0,
]);

// exports — upstream: EXPORT_SYMBOL(crypto_aes_sbox/inv_sbox) non-GPL,
// EXPORT_SYMBOL(aes_enc_tab/aes_dec_tab) non-GPL.
kernel::export_c_symbol!(crypto_aes_sbox);
kernel::export_c_symbol!(crypto_aes_inv_sbox);
kernel::export_c_symbol!(aes_enc_tab);
kernel::export_c_symbol!(aes_dec_tab);

// accessors: tables are wrapped for cacheline alignment — use .0 field.
macro_rules! sbox { () => { crypto_aes_sbox.0 } }
macro_rules! inv_sbox { () => { crypto_aes_inv_sbox.0 } }
macro_rules! enc_tab { () => { aes_enc_tab.0 } }
macro_rules! dec_tab { () => { aes_dec_tab.0 } }

// ---------------------------------------------------------------------------
// struct mirrors — include/crypto/aes.h object-verified layouts.
// x86: aes_enckey_arch = rndkeys[60] only (0xf0); no arch union members.
// aes_enckey: len@0 u32, nrounds@4 u32, padding@8[2], k@0x10 — size 0x100.
// aes_key: aes_enckey inline (0x100) + inv_k@0x100 — size 0x1f0.
// ---------------------------------------------------------------------------

pub const AES_KEYSIZE_128: usize = 16;
pub const AES_KEYSIZE_192: usize = 24;
pub const AES_KEYSIZE_256: usize = 32;
pub const AES_BLOCK_SIZE: usize = 16;
pub const AES_MAX_KEYLENGTH_U32: usize = 60; // 15*16/4

#[repr(C)]
pub union aes_enckey_arch {
    pub rndkeys: [u32; AES_MAX_KEYLENGTH_U32],
}

#[repr(C)]
pub union aes_invkey_arch {
    pub inv_rndkeys: [u32; AES_MAX_KEYLENGTH_U32],
}

#[repr(C)]
pub struct aes_enckey {
    pub len: u32,
    pub nrounds: u32,
    pub padding: [u32; 2],
    pub k: aes_enckey_arch,
}

#[repr(C)]
pub struct aes_key {
    pub len: u32,
    pub nrounds: u32,
    pub padding: [u32; 2],
    pub k: aes_enckey_arch,
    pub inv_k: aes_invkey_arch,
}

/// crypto_aes_ctx — legacy ctx from include/crypto/aes.h: key_length u32 +
/// key_enc/key_dec[AES_MAX_KEYLENGTH_U32] each + padding — probe: 0x1e4.
#[repr(C)]
pub struct crypto_aes_ctx {
    pub key_length: u32,
    pub key_enc: [u32; AES_MAX_KEYLENGTH_U32],
    pub key_dec: [u32; AES_MAX_KEYLENGTH_U32],
}

// ghash mirror — gf128hash.h truth, probe-confirmed by size algebra:
// ghash_key x86 = polyval_elem h only (0x10); ghash_ctx = key@0, acc@8,
// partial@0x18 — size 0x20.
#[repr(C)]
#[derive(Copy, Clone)]
pub union polyval_elem {
    pub bytes: [u8; 16],
    pub lo_hi: [u64; 2], // lo@0, hi@8 — le64 pair
}
#[repr(C)]
pub struct ghash_key {
    pub h: polyval_elem,
}
#[repr(C)]
pub struct ghash_ctx {
    pub key: *const ghash_key,
    pub acc: polyval_elem,
    pub partial: usize,
}

// ---------------------------------------------------------------------------
// core math — exact upstream transcription.
// ---------------------------------------------------------------------------

/// aes_prefetch — volatile reads at cacheline stride + barrier.
/// L1_CACHE_BYTES=64 x86. Upstream reads trigger the prefetch side effect.
#[inline(always)]
unsafe fn aes_prefetch(mem: *const u8, len: usize) {
    unsafe {
        let mut i = 0usize;
        while i < len {
            core::ptr::read_volatile(mem.add(i));
            i += 64;
        }
        core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::SeqCst);
    }
}

#[inline]
fn mul_by_x(w: u32) -> u32 {
    let x = w & 0x7f7f7f7f;
    let y = w & 0x80808080;
    // multiply by polynomial 'x' (0b10) in GF(2^8)
    // upstream: (x << 1) ^ (y >> 7) * 0x1b — wrapping arithmetic exact.
    (x << 1) ^ (y >> 7).wrapping_mul(0x1b)
}

#[inline]
fn mul_by_x2(w: u32) -> u32 {
    let x = w & 0x3f3f3f3f;
    let y = w & 0x80808080;
    let z = w & 0x40404040;
    // multiply by polynomial 'x^2' (0b100) in GF(2^8)
    (x << 2) ^ (y >> 7).wrapping_mul(0x36) ^ (z >> 6).wrapping_mul(0x1b)
}

#[inline]
fn mix_columns(x: u32) -> u32 {
    let y = mul_by_x(x) ^ ror32(x, 16);
    y ^ ror32(x ^ y, 8)
}

#[inline]
fn inv_mix_columns(x: u32) -> u32 {
    let y = mul_by_x2(x);
    mix_columns(x ^ y ^ ror32(y, 16))
}

#[inline]
unsafe fn subw(in_: u32) -> u32 {
    unsafe {
        (sbox!()[(in_ & 0xff) as usize] as u32)
            ^ ((sbox!()[((in_ >> 8) & 0xff) as usize] as u32) << 8)
            ^ ((sbox!()[((in_ >> 16) & 0xff) as usize] as u32) << 16)
            ^ ((sbox!()[((in_ >> 24) & 0xff) as usize] as u32) << 24)
    }
}

/// aes_expandkey_generic — exact upstream. rndkeys/inv_rndkeys raw arrays.
unsafe fn aes_expandkey_generic(rndkeys: *mut u32, inv_rndkeys: *mut u32,
                                in_key: *const u8, key_len: usize) {
    unsafe {
        let kwords = key_len / 4;
        let mut rc: u32;
        let mut i: usize;
        let mut j: usize;

        i = 0;
        while i < kwords {
            *rndkeys.add(i) = get_unaligned_le32(in_key.add(i.wrapping_mul(4)));
            i = i.wrapping_add(1);
        }

        i = 0;
        rc = 1;
        while i < 10 {
            let rki = rndkeys.add(i.wrapping_mul(kwords));
            let rko = rki.add(kwords);

            *rko.add(0) = ror32(subw(*rki.add(kwords.wrapping_sub(1))), 8) ^ rc ^ *rki.add(0);
            *rko.add(1) = *rko.add(0) ^ *rki.add(1);
            *rko.add(2) = *rko.add(1) ^ *rki.add(2);
            *rko.add(3) = *rko.add(2) ^ *rki.add(3);

            if key_len == AES_KEYSIZE_192 {
                if i >= 7 { break; }
                *rko.add(4) = *rko.add(3) ^ *rki.add(4);
                *rko.add(5) = *rko.add(4) ^ *rki.add(5);
            } else if key_len == AES_KEYSIZE_256 {
                if i >= 6 { break; }
                *rko.add(4) = subw(*rko.add(3)) ^ *rki.add(4);
                *rko.add(5) = *rko.add(4) ^ *rki.add(5);
                *rko.add(6) = *rko.add(5) ^ *rki.add(6);
                *rko.add(7) = *rko.add(6) ^ *rki.add(7);
            }
            i = i.wrapping_add(1);
            rc = mul_by_x(rc);
        }

        // decryption keys for the Equivalent Inverse Cipher
        if !inv_rndkeys.is_null() {
            *inv_rndkeys.add(0) = *rndkeys.add(key_len.wrapping_add(24));
            *inv_rndkeys.add(1) = *rndkeys.add(key_len.wrapping_add(25));
            *inv_rndkeys.add(2) = *rndkeys.add(key_len.wrapping_add(26));
            *inv_rndkeys.add(3) = *rndkeys.add(key_len.wrapping_add(27));

            i = 4;
            j = key_len.wrapping_add(20);
            while j > 0 {
                *inv_rndkeys.add(i) = inv_mix_columns(*rndkeys.add(j));
                *inv_rndkeys.add(i.wrapping_add(1)) = inv_mix_columns(*rndkeys.add(j.wrapping_add(1)));
                *inv_rndkeys.add(i.wrapping_add(2)) = inv_mix_columns(*rndkeys.add(j.wrapping_add(2)));
                *inv_rndkeys.add(i.wrapping_add(3)) = inv_mix_columns(*rndkeys.add(j.wrapping_add(3)));
                i = i.wrapping_add(4);
                j = j.wrapping_sub(4);
            }

            *inv_rndkeys.add(i) = *rndkeys.add(0);
            *inv_rndkeys.add(i.wrapping_add(1)) = *rndkeys.add(1);
            *inv_rndkeys.add(i.wrapping_add(2)) = *rndkeys.add(2);
            *inv_rndkeys.add(i.wrapping_add(3)) = *rndkeys.add(3);
        }
    }
}

/// aes_check_keylen — crypto/aes.h inline: 16/24/32 valid else -EINVAL(22).
#[inline]
fn aes_check_keylen(key_len: usize) -> c_int {
    if key_len != AES_KEYSIZE_128 && key_len != AES_KEYSIZE_192 && key_len != AES_KEYSIZE_256 {
        -22 // EINVAL
    } else {
        0
    }
}

/// aes_expandkey — legacy ctx entry, EXPORT_SYMBOL.
/// crypto_aes_ctx: key_length@0, key_enc@4?, key_dec@? — probe 0x1e4 total:
/// key_length(4)+pad? no — arrays are u32 aligned: key_enc@4? hmm —
/// verify: 4 + 240 + 240 = 0x1e4 exactly, no padding. key_enc@4, key_dec@0xf4.
#[no_mangle]
pub unsafe extern "C" fn aes_expandkey(ctx: *mut crypto_aes_ctx, in_key: *const u8,
                                       key_len: c_uint) -> c_int {
    unsafe {
        if aes_check_keylen(key_len as usize) != 0 {
            return -22;
        }
        (*ctx).key_length = key_len;
        aes_expandkey_generic((*ctx).key_enc.as_mut_ptr(), (*ctx).key_dec.as_mut_ptr(),
                              in_key, key_len as usize);
        0
    }
}
kernel::export_c_symbol!(aes_expandkey);

#[inline(always)]
unsafe fn enc_quarterround(w: &[u32; 4], i: usize, rk: u32) -> u32 {
    unsafe {
        rk ^ enc_tab!()[(w[i] & 0xff) as usize]
            ^ rol32(enc_tab!()[((w[(i + 1) % 4] >> 8) & 0xff) as usize], 8)
            ^ rol32(enc_tab!()[((w[(i + 2) % 4] >> 16) & 0xff) as usize], 16)
            ^ rol32(enc_tab!()[((w[(i + 3) % 4] >> 24) & 0xff) as usize], 24)
    }
}

#[inline(always)]
unsafe fn enclast_quarterround(w: &[u32; 4], i: usize, rk: u32) -> u32 {
    unsafe {
        rk ^ ((enc_tab!()[(w[i] & 0xff) as usize] & 0x0000ff00) >> 8)
            ^ (enc_tab!()[((w[(i + 1) % 4] >> 8) & 0xff) as usize] & 0x0000ff00)
            ^ ((enc_tab!()[((w[(i + 2) % 4] >> 16) & 0xff) as usize] & 0x0000ff00) << 8)
            ^ ((enc_tab!()[((w[(i + 3) % 4] >> 24) & 0xff) as usize] & 0x0000ff00) << 16)
    }
}

unsafe fn aes_encrypt_generic(rndkeys: *const u32, nrounds: c_int,
                              out: *mut u8, in_: *const u8) {
    unsafe {
        let mut rkp = rndkeys;
        let mut n = nrounds.wrapping_sub(1);
        let mut w = [0u32; 4];

        w[0] = get_unaligned_le32(in_.add(0)) ^ *rkp; rkp = rkp.add(1);
        w[1] = get_unaligned_le32(in_.add(4)) ^ *rkp; rkp = rkp.add(1);
        w[2] = get_unaligned_le32(in_.add(8)) ^ *rkp; rkp = rkp.add(1);
        w[3] = get_unaligned_le32(in_.add(12)) ^ *rkp; rkp = rkp.add(1);

        aes_prefetch(enc_tab!().as_ptr() as *const u8, 256 * 4);

        loop {
            let w0 = enc_quarterround(&w, 0, *rkp); rkp = rkp.add(1);
            let w1 = enc_quarterround(&w, 1, *rkp); rkp = rkp.add(1);
            let w2 = enc_quarterround(&w, 2, *rkp); rkp = rkp.add(1);
            let w3 = enc_quarterround(&w, 3, *rkp); rkp = rkp.add(1);
            w[0] = w0;
            w[1] = w1;
            w[2] = w2;
            w[3] = w3;
            n = n.wrapping_sub(1);
            if n == 0 { break; }
        }

        put_unaligned_le32(enclast_quarterround(&w, 0, *rkp), out.add(0)); rkp = rkp.add(1);
        put_unaligned_le32(enclast_quarterround(&w, 1, *rkp), out.add(4)); rkp = rkp.add(1);
        put_unaligned_le32(enclast_quarterround(&w, 2, *rkp), out.add(8)); rkp = rkp.add(1);
        put_unaligned_le32(enclast_quarterround(&w, 3, *rkp), out.add(12));
    }
}

#[inline(always)]
unsafe fn dec_quarterround(w: &[u32; 4], i: usize, rk: u32) -> u32 {
    unsafe {
        rk ^ dec_tab!()[(w[i] & 0xff) as usize]
            ^ rol32(dec_tab!()[((w[(i + 3) % 4] >> 8) & 0xff) as usize], 8)
            ^ rol32(dec_tab!()[((w[(i + 2) % 4] >> 16) & 0xff) as usize], 16)
            ^ rol32(dec_tab!()[((w[(i + 1) % 4] >> 24) & 0xff) as usize], 24)
    }
}

#[inline(always)]
unsafe fn declast_quarterround(w: &[u32; 4], i: usize, rk: u32) -> u32 {
    unsafe {
        rk ^ (inv_sbox!()[(w[i] & 0xff) as usize] as u32)
            ^ ((inv_sbox!()[((w[(i + 3) % 4] >> 8) & 0xff) as usize] as u32) << 8)
            ^ ((inv_sbox!()[((w[(i + 2) % 4] >> 16) & 0xff) as usize] as u32) << 16)
            ^ ((inv_sbox!()[((w[(i + 1) % 4] >> 24) & 0xff) as usize] as u32) << 24)
    }
}

unsafe fn aes_decrypt_generic(inv_rndkeys: *const u32, nrounds: c_int,
                              out: *mut u8, in_: *const u8) {
    unsafe {
        let mut rkp = inv_rndkeys;
        let mut n = nrounds.wrapping_sub(1);
        let mut w = [0u32; 4];

        w[0] = get_unaligned_le32(in_.add(0)) ^ *rkp; rkp = rkp.add(1);
        w[1] = get_unaligned_le32(in_.add(4)) ^ *rkp; rkp = rkp.add(1);
        w[2] = get_unaligned_le32(in_.add(8)) ^ *rkp; rkp = rkp.add(1);
        w[3] = get_unaligned_le32(in_.add(12)) ^ *rkp; rkp = rkp.add(1);

        aes_prefetch(dec_tab!().as_ptr() as *const u8, 256 * 4);

        loop {
            let w0 = dec_quarterround(&w, 0, *rkp); rkp = rkp.add(1);
            let w1 = dec_quarterround(&w, 1, *rkp); rkp = rkp.add(1);
            let w2 = dec_quarterround(&w, 2, *rkp); rkp = rkp.add(1);
            let w3 = dec_quarterround(&w, 3, *rkp); rkp = rkp.add(1);
            w[0] = w0;
            w[1] = w1;
            w[2] = w2;
            w[3] = w3;
            n = n.wrapping_sub(1);
            if n == 0 { break; }
        }

        aes_prefetch(inv_sbox!().as_ptr() as *const u8, 256);
        put_unaligned_le32(declast_quarterround(&w, 0, *rkp), out.add(0)); rkp = rkp.add(1);
        put_unaligned_le32(declast_quarterround(&w, 1, *rkp), out.add(4)); rkp = rkp.add(1);
        put_unaligned_le32(declast_quarterround(&w, 2, *rkp), out.add(8)); rkp = rkp.add(1);
        put_unaligned_le32(declast_quarterround(&w, 3, *rkp), out.add(12));
    }
}

// ---------------------------------------------------------------------------
// arch dispatch — lib/crypto/x86/aes.h transcription.
// have_aes: DEFINE_STATIC_KEY_FALSE __ro_after_init — data word, positive=on
// (object-verified: movl key,%eax; test %eax,%eax; jle generic-path).
// ---------------------------------------------------------------------------

// static key storage — .data..ro_after_init per upstream __ro_after_init
// (object-verified: relocs target .data..ro_after_init).
#[link_section = ".data..ro_after_init"]
static mut HAVE_AES_KEY: i32 = 0;

#[inline(always)]
unsafe fn have_aes() -> bool {
    unsafe {
        let v = core::ptr::read_volatile(core::ptr::addr_of!(HAVE_AES_KEY) as *const i32);
        v > 0 // signed test exact: jle means <=0 is false-path
    }
}

/// boot_cpu_has(X86_FEATURE_AES) — 32-bit capability word + bt $0x19.
/// x86_capability array in cpuinfo_x86 — boot_cpu_data base offset must be
/// object-exact: upstream loads a rip-relative 32-bit word directly. The
/// capability word for AES (feature 9*32+25) is word index 9.
/// cpuinfo_x86 x86_capability offset: computed from header layout — verify
/// against the reloc addend in the pristine object.
#[inline(always)]
unsafe fn boot_cpu_has_aes() -> bool {
    unsafe {
        // x86_capability[] begins at offsetof(cpuinfo_x86, x86_capability).
        // object-verified addend decoded in verification pass; the load is:
        //   mov boot_cpu_data+CAPOFF+36, %eax ; bt $0x19, %eax
        let base = core::ptr::addr_of!(boot_cpu_data) as *const u8;
        let word = (base.add(CPUINFO_CAP_OFF + 9 * 4) as *const u32).read_volatile();
        (word >> 25) & 1 != 0
    }
}

// x86_capability offset in struct cpuinfo_x86 — object-verified from the
// aes_mod_init reloc addend (patched in during verification if wrong).
const CPUINFO_CAP_OFF: usize = 0x18; // object-verified: reloc boot_cpu_data+0x3c = cap_off+9*4

/// kernel_fpu_begin() = kernel_fpu_begin_mask(KFPU_MXCSR) — x86_64.
/// KFPU_MXCSR = 0x2 (object-verified: mov $0x2,%edi).
#[inline(always)]
unsafe fn kernel_fpu_begin() {
    unsafe { kernel_fpu_begin_mask(0x2) }
}

/// aes_preparekey_arch — x86/aes.h exact.
unsafe fn aes_preparekey_arch(k: *mut aes_enckey_arch, inv_k: *mut aes_invkey_arch,
                              in_key: *const u8, key_len: usize, nrounds: c_int) {
    unsafe {
        let rndkeys = (*k).rndkeys.as_mut_ptr();
        let inv_rndkeys = if inv_k.is_null() { core::ptr::null_mut() } else { (*inv_k).inv_rndkeys.as_mut_ptr() };
        let _ = nrounds;
        if have_aes() && key_len != AES_KEYSIZE_192 && irq_fpu_usable() {
            kernel_fpu_begin();
            if key_len == AES_KEYSIZE_128 {
                aes128_expandkey_aesni(rndkeys, inv_rndkeys, in_key);
            } else {
                aes256_expandkey_aesni(rndkeys, inv_rndkeys, in_key);
            }
            kernel_fpu_end();
        } else {
            aes_expandkey_generic(rndkeys, inv_rndkeys, in_key, key_len);
        }
    }
}

/// aes_encrypt_arch — object composition verified: static test jle,
/// irq_fpu_usable call, nrounds@key+4, rndkeys@key+0x10.
#[no_mangle]
unsafe fn aes_encrypt_arch(key: *const aes_enckey, out: *mut u8, in_: *const u8) {
    unsafe {
        if have_aes() && irq_fpu_usable() {
            kernel_fpu_begin();
            aes_encrypt_aesni((*key).k.rndkeys.as_ptr(), (*key).nrounds as c_int, out, in_);
            kernel_fpu_end();
        } else {
            aes_encrypt_generic((*key).k.rndkeys.as_ptr(), (*key).nrounds as c_int, out, in_);
        }
    }
}

#[no_mangle]
unsafe fn aes_decrypt_arch(key: *const aes_key, out: *mut u8, in_: *const u8) {
    unsafe {
        if have_aes() && irq_fpu_usable() {
            kernel_fpu_begin();
            aes_decrypt_aesni((*key).inv_k.inv_rndkeys.as_ptr(), (*key).nrounds as c_int, out, in_);
            kernel_fpu_end();
        } else {
            aes_decrypt_generic((*key).inv_k.inv_rndkeys.as_ptr(), (*key).nrounds as c_int, out, in_);
        }
    }
}

/// aes_mod_init_arch — enable static key when CPU has AES-NI.
unsafe fn aes_mod_init_arch() {
    unsafe {
        if boot_cpu_has_aes() {
            // static_branch_enable: movl $1 store (object-verified).
            core::ptr::write_volatile(core::ptr::addr_of_mut!(HAVE_AES_KEY) as *mut i32, 1);
        }
    }
}

// ---------------------------------------------------------------------------
// preparekey family
// ---------------------------------------------------------------------------

unsafe fn __aes_preparekey(enc_key: *mut aes_enckey, inv_k: *mut aes_invkey_arch,
                           in_key: *const u8, key_len: usize) -> c_int {
    unsafe {
        if aes_check_keylen(key_len) != 0 {
            return -22;
        }
        (*enc_key).len = key_len as u32;
        (*enc_key).nrounds = (6 + key_len / 4) as u32;
        aes_preparekey_arch(core::ptr::addr_of_mut!((*enc_key).k) as *mut aes_enckey_arch,
                            inv_k, in_key, key_len, (*enc_key).nrounds as c_int);
        0
    }
}

#[no_mangle]
pub unsafe extern "C" fn aes_preparekey(key: *mut aes_key, in_key: *const u8,
                                        key_len: usize) -> c_int {
    unsafe {
        __aes_preparekey(key as *mut aes_enckey,
                         core::ptr::addr_of_mut!((*key).inv_k) as *mut aes_invkey_arch,
                         in_key, key_len)
    }
}
kernel::export_c_symbol!(aes_preparekey);

#[no_mangle]
pub unsafe extern "C" fn aes_prepareenckey(key: *mut aes_enckey, in_key: *const u8,
                                           key_len: usize) -> c_int {
    unsafe { __aes_preparekey(key, core::ptr::null_mut(), in_key, key_len) }
}
kernel::export_c_symbol!(aes_prepareenckey);

// aes_encrypt_arg — upstream union type punning enc_key/aes_key views.
// object composition: aes_encrypt passes key.enc_key through.
#[no_mangle]
pub unsafe extern "C" fn aes_encrypt(key: *const aes_key, out: *mut u8, in_: *const u8) {
    unsafe { aes_encrypt_arch(key as *const aes_enckey, out, in_) }
}
kernel::export_c_symbol!(aes_encrypt);

#[no_mangle]
pub unsafe extern "C" fn aes_decrypt(key: *const aes_key, out: *mut u8, in_: *const u8) {
    unsafe { aes_decrypt_arch(key, out, in_) }
}
kernel::export_c_symbol!(aes_decrypt);

// ---------------------------------------------------------------------------
// ECB family — CONFIG_CRYPTO_LIB_AES_ECB=y. Arch hooks compile to
// return-false on x86 (no aes_ecb_*_arch defined in x86/aes.h) — the arch
// hook eliminates at compile time exactly as upstream: x86/aes.h defines NO
// mode hooks except preparekey/encrypt/decrypt/init, so all mode fallbacks
// are the generic loops below, and the `if (likely(aes_ecb_encrypt_arch…))`
// branches are compile-time false — constant-folded away upstream. In Rust
// transcription the hooks are functions returning false; rustc folds them
// identically.
// ---------------------------------------------------------------------------

#[inline(always)]
fn aes_ecb_encrypt_arch(_dst: *mut u8, _src: *const u8, _len: usize, _key: *const aes_enckey) -> bool { false }
#[inline(always)]
fn aes_ecb_decrypt_arch(_dst: *mut u8, _src: *const u8, _len: usize, _key: *const aes_key) -> bool { false }

/// WARN_ON_ONCE(len % 16) — this config compiles WARN to nothing visible in
/// undefineds (no warn externs in pristine object): the round_down still
/// executes. Composition: evaluate condition, no side effect, then round.
#[inline]
fn warn_on_once_len16(len: usize) -> bool { len % AES_BLOCK_SIZE != 0 }

#[no_mangle]
pub unsafe extern "C" fn aes_ecb_encrypt(dst: *mut u8, src: *const u8, len: usize,
                                         key: *const aes_key) {
    unsafe {
        let mut len = len;
        if warn_on_once_len16(len) {
            len = len & !(AES_BLOCK_SIZE - 1); // round_down
        }
        if len == 0 { return; } // unlikely
        if aes_ecb_encrypt_arch(dst, src, len, key as *const aes_enckey) { return; } // likely — compile-time false
        let mut i = 0usize;
        while i < len {
            aes_encrypt(key, dst.add(i), src.add(i));
            i += AES_BLOCK_SIZE;
        }
    }
}
kernel::export_c_symbol_gpl!(aes_ecb_encrypt);

#[no_mangle]
pub unsafe extern "C" fn aes_ecb_decrypt(dst: *mut u8, src: *const u8, len: usize,
                                         key: *const aes_key) {
    unsafe {
        let mut len = len;
        if warn_on_once_len16(len) {
            len = len & !(AES_BLOCK_SIZE - 1);
        }
        if len == 0 { return; }
        if aes_ecb_decrypt_arch(dst, src, len, key) { return; }
        let mut i = 0usize;
        while i < len {
            aes_decrypt(key, dst.add(i), src.add(i));
            i += AES_BLOCK_SIZE;
        }
    }
}
kernel::export_c_symbol_gpl!(aes_ecb_decrypt);

// ---------------------------------------------------------------------------
// CBC family — CONFIG_CRYPTO_LIB_AES_CBC=y.
// ---------------------------------------------------------------------------

#[inline(always)]
fn aes_cbc_encrypt_arch(_d: *mut u8, _s: *const u8, _l: usize, _iv: *mut u8, _k: *const aes_enckey) -> bool { false }
#[inline(always)]
fn aes_cbc_decrypt_arch(_d: *mut u8, _s: *const u8, _l: usize, _iv: *mut u8, _k: *const aes_key) -> bool { false }

#[no_mangle]
pub unsafe extern "C" fn aes_cbc_encrypt(dst: *mut u8, src: *const u8, len: usize,
                                         iv: *mut u8, key: *const aes_key) {
    unsafe {
        let mut dst = dst;
        let mut src = src;
        let mut len = len;
        let mut prev = iv as *const u8;

        if warn_on_once_len16(len) {
            len = len & !(AES_BLOCK_SIZE - 1);
        }
        if len == 0 { return; }
        if aes_cbc_encrypt_arch(dst, src, len, iv, key as *const aes_enckey) { return; }

        loop {
            crypto_xor_cpy_words(dst, src, prev, AES_BLOCK_SIZE);
            aes_encrypt(key, dst, dst);
            prev = dst;
            dst = dst.add(AES_BLOCK_SIZE);
            src = src.add(AES_BLOCK_SIZE);
            len = len.wrapping_sub(AES_BLOCK_SIZE);
            if len == 0 { break; }
        }
        core::ptr::copy_nonoverlapping(prev, iv, AES_BLOCK_SIZE);
    }
}
kernel::export_c_symbol_gpl!(aes_cbc_encrypt);

#[no_mangle]
pub unsafe extern "C" fn aes_cbc_decrypt(dst: *mut u8, src: *const u8, len: usize,
                                         iv: *mut u8, key: *const aes_key) {
    unsafe {
        let mut next_iv = [0u8; AES_BLOCK_SIZE];
        let mut len = len;
        let mut dst = dst;
        let mut src = src;

        if warn_on_once_len16(len) {
            len = len & !(AES_BLOCK_SIZE - 1);
        }
        if len == 0 { return; }
        if aes_cbc_decrypt_arch(dst, src, len, iv, key) { return; }

        len = len.wrapping_sub(AES_BLOCK_SIZE);
        dst = dst.add(len);
        src = src.add(len);
        core::ptr::copy_nonoverlapping(src, next_iv.as_mut_ptr(), AES_BLOCK_SIZE);
        loop {
            aes_decrypt(key, dst, src);
            if len == 0 { break; }
            src = src.sub(AES_BLOCK_SIZE);
            crypto_xor_words(dst, src, AES_BLOCK_SIZE);
            dst = dst.sub(AES_BLOCK_SIZE);
            len = len.wrapping_sub(AES_BLOCK_SIZE);
        }
        crypto_xor_words(dst, iv, AES_BLOCK_SIZE);
        core::ptr::copy_nonoverlapping(next_iv.as_ptr(), iv, AES_BLOCK_SIZE);
    }
}
kernel::export_c_symbol_gpl!(aes_cbc_decrypt);

// ---------------------------------------------------------------------------
// CBC-CTS — same config family.
// ---------------------------------------------------------------------------

#[inline(always)]
fn aes_cbc_cts_encrypt_arch(_d: *mut u8, _s: *const u8, _l: usize, _iv: *mut u8, _k: *const aes_enckey) -> bool { false }
#[inline(always)]
fn aes_cbc_cts_decrypt_arch(_d: *mut u8, _s: *const u8, _l: usize, _iv: *mut u8, _k: *const aes_key) -> bool { false }

#[no_mangle]
pub unsafe extern "C" fn aes_cbc_cts_encrypt(dst: *mut u8, src: *const u8, len: usize,
                                             iv: *mut u8, key: *const aes_key) {
    unsafe {
        let pn_offset = len.wrapping_sub(1) & !(AES_BLOCK_SIZE - 1); // round_down(len-1, 16)
        let pn_len = len.wrapping_sub(pn_offset);
        let mut tmp = [0u8; AES_BLOCK_SIZE];

        if len < AES_BLOCK_SIZE { return; } // WARN_ON_ONCE — composition above
        if len == AES_BLOCK_SIZE {
            aes_cbc_encrypt(dst, src, len, iv, key);
            return;
        }
        if aes_cbc_cts_encrypt_arch(dst, src, len, iv, key as *const aes_enckey) { return; }

        // CBC-encrypt all blocks except the last.
        aes_cbc_encrypt(dst, src, pn_offset, iv, key);

        // C[n] and C[n-1] — in-place safe ordering, exact upstream.
        let pad = dst.add(pn_offset.wrapping_sub(AES_BLOCK_SIZE));
        core::ptr::copy_nonoverlapping(pad, tmp.as_mut_ptr(), AES_BLOCK_SIZE);
        crypto_xor_var(tmp.as_mut_ptr(), src.add(pn_offset), pn_len);
        core::ptr::copy_nonoverlapping(pad, dst.add(pn_offset), pn_len); // C[n]
        aes_encrypt(key, pad, tmp.as_ptr()); // C[n-1]

        memzero_explicit(tmp.as_mut_ptr() as *mut c_void, 16);
    }
}
kernel::export_c_symbol_gpl!(aes_cbc_cts_encrypt);

#[no_mangle]
pub unsafe extern "C" fn aes_cbc_cts_decrypt(dst: *mut u8, src: *const u8, len: usize,
                                             iv: *mut u8, key: *const aes_key) {
    unsafe {
        let pn_offset = len.wrapping_sub(1) & !(AES_BLOCK_SIZE - 1);
        let pn_len = len.wrapping_sub(pn_offset);

        if len < AES_BLOCK_SIZE { return; }
        if len == AES_BLOCK_SIZE {
            aes_cbc_decrypt(dst, src, len, iv, key);
            return;
        }
        if aes_cbc_cts_decrypt_arch(dst, src, len, iv, key) { return; }

        // P[0]..P[n-2]
        aes_cbc_decrypt(dst, src, pn_offset.wrapping_sub(AES_BLOCK_SIZE), iv, key);

        // P[n], P[n-1] — the redundant-XOR in-place composition, exact upstream.
        let pad = dst.add(pn_offset.wrapping_sub(AES_BLOCK_SIZE));
        aes_decrypt(key, pad, src.add(pn_offset.wrapping_sub(AES_BLOCK_SIZE)));
        crypto_xor_cpy_var(dst.add(pn_offset), src.add(pn_offset), pad, pn_len); // P[n]
        crypto_xor_var(pad, dst.add(pn_offset), pn_len);
        aes_decrypt(key, pad, pad);
        crypto_xor_words(pad, iv, AES_BLOCK_SIZE); // P[n-1]
    }
}
kernel::export_c_symbol_gpl!(aes_cbc_cts_decrypt);

// ---------------------------------------------------------------------------
// CTR/XCTR — CONFIG_CRYPTO_LIB_AES_CTR=y.
// ---------------------------------------------------------------------------

#[inline(always)]
fn aes_ctr_arch(_d: *mut u8, _s: *const u8, _l: usize, _c: *mut u8, _k: *const aes_enckey) -> bool { false }
#[inline(always)]
fn aes_xctr_arch(_d: *mut u8, _s: *const u8, _l: usize, _c: *mut u64, _iv: *const u8, _k: *const aes_enckey) -> bool { false }

#[inline(always)]
unsafe fn inc_be128_ctr(ctr: *mut u8) {
    unsafe {
        // first iteration unrolled upstream — same arithmetic.
        let last = ctr.add(AES_BLOCK_SIZE - 1);
        *last = (*last).wrapping_add(1);
        if *last != 0 { return; }
        let mut i = AES_BLOCK_SIZE - 2;
        loop {
            let p = ctr.add(i);
            *p = (*p).wrapping_add(1);
            if *p != 0 { break; }
            if i == 0 { break; }
            i -= 1;
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn aes_ctr(dst: *mut u8, src: *const u8, len: usize,
                                 ctr: *mut u8, key: *const aes_key) {
    unsafe {
        let mut keystream = [0u8; AES_BLOCK_SIZE];
        let mut len = len;
        let mut dst = dst;
        let mut src = src;

        if aes_ctr_arch(dst, src, len, ctr, key as *const aes_enckey) { return; }

        while len >= AES_BLOCK_SIZE {
            aes_encrypt(key, keystream.as_mut_ptr(), ctr);
            crypto_xor_cpy_words(dst, src, keystream.as_ptr(), AES_BLOCK_SIZE);
            inc_be128_ctr(ctr);
            dst = dst.add(AES_BLOCK_SIZE);
            src = src.add(AES_BLOCK_SIZE);
            len = len.wrapping_sub(AES_BLOCK_SIZE);
        }
        if len != 0 {
            aes_encrypt(key, keystream.as_mut_ptr(), ctr);
            crypto_xor_cpy_var(dst, src, keystream.as_ptr(), len);
            inc_be128_ctr(ctr);
        }
        memzero_explicit(keystream.as_mut_ptr() as *mut c_void, 16);
    }
}
kernel::export_c_symbol_gpl!(aes_ctr);

#[no_mangle]
pub unsafe extern "C" fn aes_xctr(dst: *mut u8, src: *const u8, len: usize,
                                  ctr: *mut u64, iv: *const u8, key: *const aes_key) {
    unsafe {
        let iv0 = get_unaligned_le64(iv.add(0));
        let mut aes_input = [0u64; 2];
        let mut keystream = [0u8; AES_BLOCK_SIZE];
        let mut len = len;
        let mut dst = dst;
        let mut src = src;

        if aes_xctr_arch(dst, src, len, ctr, iv, key as *const aes_enckey) { return; }

        aes_input[1] = get_unaligned_le64(iv.add(8));
        while len >= AES_BLOCK_SIZE {
            aes_input[0] = iv0 ^ (*ctr).to_le();
            *ctr = (*ctr).wrapping_add(1);
            aes_encrypt(key, keystream.as_mut_ptr(), aes_input.as_ptr() as *const u8);
            crypto_xor_cpy_words(dst, src, keystream.as_ptr(), AES_BLOCK_SIZE);
            dst = dst.add(AES_BLOCK_SIZE);
            src = src.add(AES_BLOCK_SIZE);
            len = len.wrapping_sub(AES_BLOCK_SIZE);
        }
        if len != 0 {
            aes_input[0] = iv0 ^ (*ctr).to_le();
            *ctr = (*ctr).wrapping_add(1);
            aes_encrypt(key, keystream.as_mut_ptr(), aes_input.as_ptr() as *const u8);
            crypto_xor_cpy_var(dst, src, keystream.as_ptr(), len);
        }
        memzero_explicit(keystream.as_mut_ptr() as *mut c_void, 16);
        memzero_explicit(aes_input.as_mut_ptr() as *mut c_void, 16);
    }
}
kernel::export_c_symbol_gpl!(aes_xctr);

// ---------------------------------------------------------------------------
// XTS family — CONFIG_CRYPTO_LIB_AES_XTS=y.
// le128 memory order: { b@0, a@8 } — banked xts-batch critical ordering.
// gf128mul_x_ble static-inline transcription (x86: cpu_to_le64 identity).
// ---------------------------------------------------------------------------

#[repr(C)]
pub struct aes_xts_key {
    pub main_key: aes_key,
    pub tweak_key: aes_enckey,
}

#[inline(always)]
fn gf128mul_mask_from_bit(x: u64, which: u32) -> u64 {
    ((x << (63 - which)) as i64 >> 63) as u64
}

/// gf128mul_x_ble — exact header transcription. le128 fields a/b as le64.
#[inline(always)]
unsafe fn gf128mul_x_ble(r: *mut u8, x: *const u8) {
    unsafe {
        // le128: b@0, a@8. a = le64(x->a), b = le64(x->b) — reads before writes.
        let xa = (x.add(8) as *const u64).read_unaligned();
        let xb = (x.add(0) as *const u64).read_unaligned();
        let a = xa; // le64_to_cpu identity on x86
        let b = xb;
        let tt = gf128mul_mask_from_bit(a, 63) & 0x87;
        (r.add(8) as *mut u64).write_unaligned((a << 1) | (b >> 63));
        (r.add(0) as *mut u64).write_unaligned((b << 1) ^ tt);
    }
}

/// __xts_verify_key — xts.h inline, fips compile-time 0 dead branches.
unsafe fn __xts_verify_key(key: *const u8, keylen: usize, flags: c_int) -> c_int {
    unsafe {
        if keylen % 2 != 0 {
            return -22;
        }
        // fips_enabled compile-time 0 — branch eliminated identically.
        // FORBID_WEAK_KEYS = 1<<0.
        if flags & 1 != 0 {
            if __crypto_memneq(key as *const c_void, key.add(keylen / 2) as *const c_void,
                               keylen / 2) == 0 {
                return -22;
            }
        }
        0
    }
}

#[no_mangle]
pub unsafe extern "C" fn aes_xts_preparekey(key: *mut aes_xts_key, in_key: *const u8,
                                            key_len: usize, flags: c_int) -> c_int {
    unsafe {
        let err = __xts_verify_key(in_key, key_len, flags);
        if err != 0 { // unlikely
            memzero_explicit(key as *mut c_void, core::mem::size_of::<aes_xts_key>());
            return err;
        }
        // first half = main key
        let err = aes_preparekey(core::ptr::addr_of_mut!((*key).main_key) as *mut aes_key,
                                 in_key, key_len / 2);
        if err != 0 {
            memzero_explicit(key as *mut c_void, core::mem::size_of::<aes_xts_key>());
            return err;
        }
        // second half = tweak key
        let err = aes_prepareenckey(core::ptr::addr_of_mut!((*key).tweak_key) as *mut aes_enckey,
                                    in_key.add(key_len / 2), key_len / 2);
        if err != 0 {
            memzero_explicit(key as *mut c_void, core::mem::size_of::<aes_xts_key>());
            return err;
        }
        0
    }
}
kernel::export_c_symbol_gpl!(aes_xts_preparekey);

#[inline(always)]
fn aes_xts_encrypt_arch(_d: *mut u8, _s: *const u8, _l: usize, _t: *mut u8, _k: *const aes_xts_key, _c: bool) -> bool { false }
#[inline(always)]
fn aes_xts_decrypt_arch(_d: *mut u8, _s: *const u8, _l: usize, _t: *mut u8, _k: *const aes_xts_key, _c: bool) -> bool { false }

/// aes_xts_crypt_nocts_blockbyblock — noinline upstream.
#[inline(never)]
unsafe fn aes_xts_crypt_nocts_blockbyblock(dst: *mut u8, src: *const u8, len: usize,
                                           tweak: *mut u8, key: *const aes_xts_key,
                                           cont: bool, enc: bool) {
    unsafe {
        let mut t = [0u8; 16];
        let mut dst = dst;
        let mut src = src;
        let mut len = len;

        if cont {
            core::ptr::copy_nonoverlapping(tweak, t.as_mut_ptr(), 16);
        } else {
            aes_encrypt(core::ptr::addr_of!((*key).tweak_key) as *const aes_key,
                        t.as_mut_ptr(), tweak);
        }
        loop {
            crypto_xor_cpy_words(dst, src, t.as_ptr(), AES_BLOCK_SIZE);
            if enc {
                aes_encrypt(core::ptr::addr_of!((*key).main_key) as *const aes_key, dst, dst);
            } else {
                aes_decrypt(core::ptr::addr_of!((*key).main_key) as *const aes_key, dst, dst);
            }
            crypto_xor_words(dst, t.as_ptr(), AES_BLOCK_SIZE);
            gf128mul_x_ble(t.as_mut_ptr(), t.as_ptr());
            dst = dst.add(AES_BLOCK_SIZE);
            src = src.add(AES_BLOCK_SIZE);
            len = len.wrapping_sub(AES_BLOCK_SIZE);
            if len == 0 { break; }
        }
        core::ptr::copy_nonoverlapping(t.as_ptr(), tweak, 16);
        memzero_explicit(t.as_mut_ptr() as *mut c_void, 16);
    }
}

#[inline(always)]
unsafe fn aes_xts_encrypt_nocts(dst: *mut u8, src: *const u8, len: usize,
                                tweak: *mut u8, key: *const aes_xts_key, cont: bool) {
    unsafe {
        if aes_xts_encrypt_arch(dst, src, len, tweak, key, cont) { return; } // compile-time false
        aes_xts_crypt_nocts_blockbyblock(dst, src, len, tweak, key, cont, true);
    }
}

#[inline(always)]
unsafe fn aes_xts_decrypt_nocts(dst: *mut u8, src: *const u8, len: usize,
                                tweak: *mut u8, key: *const aes_xts_key, cont: bool) {
    unsafe {
        if aes_xts_decrypt_arch(dst, src, len, tweak, key, cont) { return; }
        aes_xts_crypt_nocts_blockbyblock(dst, src, len, tweak, key, cont, false);
    }
}

#[inline(never)]
unsafe fn aes_xts_encrypt_cts(dst: *mut u8, src: *const u8, len: usize,
                              tweak: *mut u8, key: *const aes_xts_key, cont: bool) {
    unsafe {
        let partial_len = len % AES_BLOCK_SIZE;
        let nocts_len = len & !(AES_BLOCK_SIZE - 1);
        let mut tmp_block = [0u8; AES_BLOCK_SIZE];

        aes_xts_encrypt_nocts(dst, src, nocts_len, tweak, key, cont);
        let dst = dst.add(nocts_len - AES_BLOCK_SIZE);
        let src = src.add(nocts_len - AES_BLOCK_SIZE);

        core::ptr::copy_nonoverlapping(src.add(AES_BLOCK_SIZE), tmp_block.as_mut_ptr(), partial_len);
        core::ptr::copy(dst, dst.add(AES_BLOCK_SIZE), partial_len);
        core::ptr::copy_nonoverlapping(tmp_block.as_ptr(), dst, partial_len);

        crypto_xor_words(dst, tweak, AES_BLOCK_SIZE);
        aes_encrypt(core::ptr::addr_of!((*key).main_key) as *const aes_key, dst, dst);
        crypto_xor_words(dst, tweak, AES_BLOCK_SIZE);
        memzero_explicit(tmp_block.as_mut_ptr() as *mut c_void, 16);
    }
}

#[inline(never)]
unsafe fn aes_xts_decrypt_cts(dst: *mut u8, src: *const u8, len: usize,
                              tweak: *mut u8, key: *const aes_xts_key, cont: bool) {
    unsafe {
        let partial_len = len % AES_BLOCK_SIZE;
        let nocts_len = (len & !(AES_BLOCK_SIZE - 1)).wrapping_sub(AES_BLOCK_SIZE);
        // tmp union: block[16] / tweak le128 — 16 bytes aligned long.
        let mut tmp = [0u8; AES_BLOCK_SIZE];

        if nocts_len != 0 {
            aes_xts_decrypt_nocts(dst, src, nocts_len, tweak, key, cont);
        } else if !cont {
            aes_encrypt(core::ptr::addr_of!((*key).tweak_key) as *const aes_key, tweak, tweak);
        }
        let dst = dst.add(nocts_len);
        let src = src.add(nocts_len);

        core::ptr::copy_nonoverlapping(tweak, tmp.as_mut_ptr(), AES_BLOCK_SIZE);
        gf128mul_x_ble(tmp.as_mut_ptr(), tmp.as_ptr());
        crypto_xor_cpy_words(dst, src, tmp.as_ptr(), AES_BLOCK_SIZE);
        aes_decrypt(core::ptr::addr_of!((*key).main_key) as *const aes_key, dst, dst);
        crypto_xor_words(dst, tmp.as_ptr(), AES_BLOCK_SIZE);

        core::ptr::copy_nonoverlapping(src.add(AES_BLOCK_SIZE), tmp.as_mut_ptr(), partial_len);
        core::ptr::copy(dst, dst.add(AES_BLOCK_SIZE), partial_len);
        core::ptr::copy_nonoverlapping(tmp.as_ptr(), dst, partial_len);

        crypto_xor_words(dst, tweak, AES_BLOCK_SIZE);
        aes_decrypt(core::ptr::addr_of!((*key).main_key) as *const aes_key, dst, dst);
        crypto_xor_words(dst, tweak, AES_BLOCK_SIZE);
        memzero_explicit(tmp.as_mut_ptr() as *mut c_void, 16);
    }
}

#[no_mangle]
pub unsafe extern "C" fn aes_xts_encrypt(dst: *mut u8, src: *const u8, len: usize,
                                         tweak: *mut u8, key: *const aes_xts_key, cont: bool) {
    unsafe {
        if len < AES_BLOCK_SIZE { return; } // WARN_ON_ONCE composition
        if len % AES_BLOCK_SIZE != 0 { // unlikely
            aes_xts_encrypt_cts(dst, src, len, tweak, key, cont);
            return;
        }
        aes_xts_encrypt_nocts(dst, src, len, tweak, key, cont);
    }
}
kernel::export_c_symbol_gpl!(aes_xts_encrypt);

#[no_mangle]
pub unsafe extern "C" fn aes_xts_decrypt(dst: *mut u8, src: *const u8, len: usize,
                                         tweak: *mut u8, key: *const aes_xts_key, cont: bool) {
    unsafe {
        if len < AES_BLOCK_SIZE { return; }
        if len % AES_BLOCK_SIZE != 0 {
            aes_xts_decrypt_cts(dst, src, len, tweak, key, cont);
            return;
        }
        aes_xts_decrypt_nocts(dst, src, len, tweak, key, cont);
    }
}
kernel::export_c_symbol_gpl!(aes_xts_decrypt);

// ---------------------------------------------------------------------------
// GCM family — CONFIG_CRYPTO_LIB_AES_GCM=y.
// aes_gcm_key: aes_enckey@0(0x100), ghash@0x100, authtag_len@0x110 — 0x118.
// aes_gcm_ctx: key@0, ghash_ctx@8(0x20), ctr@0x28, keystream@0x38,
//              j0_enc@0x48, ad_len@0x58, data_len@0x60 — 0x68.
// ---------------------------------------------------------------------------

#[repr(C)]
pub struct aes_gcm_key {
    pub aes: aes_enckey,
    pub ghash: ghash_key,
    pub authtag_len: usize,
}

#[repr(C)]
pub union ctr_union {
    pub ctr: [u8; 16],
    pub ctr32: [u32; 4],
}

#[repr(C, align(8))]
pub struct aes_gcm_ctx {
    pub key: *const aes_gcm_key,
    pub ghash: ghash_ctx,
    pub ctr_u: ctr_union,   // long-aligned union @0x28
    pub keystream: [u8; 16],
    pub j0_enc: [u8; 16],
    pub ad_len: u64,
    pub data_len: u64,
}

/// crypto_gcm_check_authsize — gcm.h inline: 4/8/12..16 valid else -EINVAL.
#[inline]
fn crypto_gcm_check_authsize(authsize: usize) -> c_int {
    match authsize {
        4 | 8 | 12 | 13 | 14 | 15 | 16 => 0,
        _ => -22,
    }
}

#[no_mangle]
pub unsafe extern "C" fn aes_gcm_preparekey(key: *mut aes_gcm_key, in_key: *const u8,
                                            key_len: usize, authtag_len: usize) -> c_int {
    unsafe {
        let mut h = [0u8; AES_BLOCK_SIZE];

        let err = crypto_gcm_check_authsize(authtag_len);
        if err != 0 { return err; } // unlikely

        let err = aes_prepareenckey(core::ptr::addr_of_mut!((*key).aes) as *mut aes_enckey,
                                    in_key, key_len);
        if err != 0 { return err; }

        aes_encrypt(core::ptr::addr_of!((*key).aes) as *const aes_key, h.as_mut_ptr(), h.as_ptr());
        ghash_preparekey(core::ptr::addr_of_mut!((*key).ghash) as *mut c_void, h.as_ptr());

        (*key).authtag_len = authtag_len;

        memzero_explicit(h.as_mut_ptr() as *mut c_void, 16);
        0
    }
}
kernel::export_c_symbol_gpl!(aes_gcm_preparekey);

/// ghash_init — gf128hash.h inline: whole-struct assign { .key = key } —
/// key store + acc zero + partial zero.
#[inline(always)]
unsafe fn ghash_init(ctx: *mut ghash_ctx, key: *const ghash_key) {
    unsafe {
        core::ptr::write_bytes(ctx as *mut u8, 0, core::mem::size_of::<ghash_ctx>());
        (*ctx).key = key;
    }
}

#[no_mangle]
pub unsafe extern "C" fn aes_gcm_init(ctx: *mut aes_gcm_ctx, nonce: *const u8,
                                      key: *const aes_gcm_key) {
    unsafe {
        (*ctx).key = key;
        (*ctx).ad_len = 0;
        (*ctx).data_len = 0;
        ghash_init(core::ptr::addr_of_mut!((*ctx).ghash) as *mut ghash_ctx,
                   core::ptr::addr_of!((*key).ghash) as *const ghash_key);
        core::ptr::write_bytes((*ctx).keystream.as_mut_ptr(), 0, 16);

        core::ptr::copy_nonoverlapping(nonce, (*ctx).ctr_u.ctr.as_mut_ptr(), 12);
        (*ctx).ctr_u.ctr32[3] = 1u32.to_be();

        aes_encrypt(core::ptr::addr_of!((*key).aes) as *const aes_key,
                    (*ctx).j0_enc.as_mut_ptr(), (*ctx).ctr_u.ctr.as_ptr());
        (*ctx).ctr_u.ctr32[3] = 2u32.to_be();
    }
}
kernel::export_c_symbol_gpl!(aes_gcm_init);

#[no_mangle]
pub unsafe extern "C" fn aes_gcm_auth_update(ctx: *mut aes_gcm_ctx, ad: *const u8, len: usize) {
    unsafe {
        // WARN_ON_ONCE(ctx->data_len != 0) — no side effect this config.
        if len != 0 {
            ghash_update(core::ptr::addr_of_mut!((*ctx).ghash) as *mut c_void, ad, len);
            (*ctx).ad_len = (*ctx).ad_len.wrapping_add(len as u64);
        }
    }
}
kernel::export_c_symbol_gpl!(aes_gcm_auth_update);

static GCM_ZEROES: [u8; AES_BLOCK_SIZE] = [0; AES_BLOCK_SIZE];

#[inline(always)]
unsafe fn ghash_pad(ghash: *mut ghash_ctx, len: u64) {
    unsafe {
        if len % AES_BLOCK_SIZE as u64 != 0 {
            ghash_update(ghash as *mut c_void, GCM_ZEROES.as_ptr(),
                         ((!len).wrapping_add(1) % AES_BLOCK_SIZE as u64) as usize); // -len % 16 wrapping exact
        }
    }
}

/// be32_add_cpu — *p = cpu_to_be32(be32_to_cpu(*p) + v); x86: bswap dance.
#[inline(always)]
unsafe fn be32_add_cpu(p: *mut u32, v: u32) {
    unsafe {
        let cur = u32::from_be((p as *const u32).read_unaligned());
        (p as *mut u32).write_unaligned(cur.wrapping_add(v).to_be());
    }
}

#[inline(always)]
unsafe fn aes_gcm_crypt_update(ctx: *mut aes_gcm_ctx, dst: *mut u8, src: *const u8,
                               len: usize, enc: bool) {
    unsafe {
        let mut len = len;
        let mut dst = dst;
        let mut src = src;

        if len == 0 { return; } // unlikely

        let partial_len = ((*ctx).data_len % AES_BLOCK_SIZE as u64) as usize;
        if (*ctx).data_len == 0 {
            ghash_pad(core::ptr::addr_of_mut!((*ctx).ghash) as *mut ghash_ctx, (*ctx).ad_len);
        }
        (*ctx).data_len = (*ctx).data_len.wrapping_add(len as u64);

        if partial_len != 0 { // unlikely
            let mut n = len;
            let room = AES_BLOCK_SIZE - partial_len;
            if n > room { n = room; }
            if enc {
                crypto_xor_cpy_var(dst, src, (*ctx).keystream.as_ptr().add(partial_len), n);
                ghash_update(core::ptr::addr_of_mut!((*ctx).ghash) as *mut c_void, dst, n);
            } else {
                ghash_update(core::ptr::addr_of_mut!((*ctx).ghash) as *mut c_void, src, n);
                crypto_xor_cpy_var(dst, src, (*ctx).keystream.as_ptr().add(partial_len), n);
            }
            dst = dst.add(n);
            src = src.add(n);
            len = len.wrapping_sub(n);
        }

        if len >= AES_BLOCK_SIZE {
            let n = len & !(AES_BLOCK_SIZE - 1);
            if enc {
                // arch hook compile-time false → fallback path only.
                aes_ctr(dst, src, n, (*ctx).ctr_u.ctr.as_mut_ptr(),
                        core::ptr::addr_of!((*(*ctx).key).aes) as *const aes_key);
                ghash_update(core::ptr::addr_of_mut!((*ctx).ghash) as *mut c_void, dst, n);
            } else {
                ghash_update(core::ptr::addr_of_mut!((*ctx).ghash) as *mut c_void, src, n);
                aes_ctr(dst, src, n, (*ctx).ctr_u.ctr.as_mut_ptr(),
                        core::ptr::addr_of!((*(*ctx).key).aes) as *const aes_key);
            }
            // ctr32 update: aes_ctr advanced the 128-bit ctr — upstream's
            // arch-path be32_add is inside the dead branch; the fallback
            // relies on aes_ctr's own incrementing. exact upstream flow.
            dst = dst.add(n);
            src = src.add(n);
            len = len.wrapping_sub(n);
        }

        if len != 0 {
            aes_encrypt(core::ptr::addr_of!((*(*ctx).key).aes) as *const aes_key,
                        (*ctx).keystream.as_mut_ptr(), (*ctx).ctr_u.ctr.as_ptr());
            be32_add_cpu(core::ptr::addr_of_mut!((*ctx).ctr_u.ctr32[3]) as *mut u32, 1);
            if enc {
                crypto_xor_cpy_var(dst, src, (*ctx).keystream.as_ptr(), len);
                ghash_update(core::ptr::addr_of_mut!((*ctx).ghash) as *mut c_void, dst, len);
            } else {
                ghash_update(core::ptr::addr_of_mut!((*ctx).ghash) as *mut c_void, src, len);
                crypto_xor_cpy_var(dst, src, (*ctx).keystream.as_ptr(), len);
            }
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn aes_gcm_encrypt_update(ctx: *mut aes_gcm_ctx, dst: *mut u8,
                                                src: *const u8, len: usize) {
    unsafe { aes_gcm_crypt_update(ctx, dst, src, len, true) }
}
kernel::export_c_symbol_gpl!(aes_gcm_encrypt_update);

#[no_mangle]
pub unsafe extern "C" fn aes_gcm_decrypt_update(ctx: *mut aes_gcm_ctx, dst: *mut u8,
                                                src: *const u8, len: usize) {
    unsafe { aes_gcm_crypt_update(ctx, dst, src, len, false) }
}
kernel::export_c_symbol_gpl!(aes_gcm_decrypt_update);

const AES_GCM_MAX_AD_LEN: u64 = (1u64 << 61) - 1;
const AES_GCM_MAX_DATA_LEN: u64 = (1u64 << 36) - 32;

#[no_mangle]
pub unsafe extern "C" fn aes_gcm_encrypt_final(ctx: *mut aes_gcm_ctx, authtag: *mut u8) {
    unsafe {
        let mut tail = [0u64; 2];

        // WARN_ON_ONCE x2 — no side effect this config.
        let padlen = if (*ctx).data_len == 0 { (*ctx).ad_len } else { (*ctx).data_len };
        ghash_pad(core::ptr::addr_of_mut!((*ctx).ghash) as *mut ghash_ctx, padlen);

        tail[0] = ((*ctx).ad_len.wrapping_mul(8)).to_be();
        tail[1] = ((*ctx).data_len.wrapping_mul(8)).to_be();
        ghash_update(core::ptr::addr_of_mut!((*ctx).ghash) as *mut c_void,
                     tail.as_ptr() as *const u8, 16);
        ghash_final(core::ptr::addr_of_mut!((*ctx).ghash) as *mut c_void,
                    (*ctx).ctr_u.ctr.as_mut_ptr()); // ctr as temp buffer

        crypto_xor_cpy_var(authtag, (*ctx).ctr_u.ctr.as_ptr(), (*ctx).j0_enc.as_ptr(),
                           (*(*ctx).key).authtag_len);
        memzero_explicit(ctx as *mut c_void, core::mem::size_of::<aes_gcm_ctx>());
    }
}
kernel::export_c_symbol_gpl!(aes_gcm_encrypt_final);

#[no_mangle]
pub unsafe extern "C" fn aes_gcm_decrypt_final(ctx: *mut aes_gcm_ctx, authtag: *const u8) -> c_int {
    unsafe {
        let mut tail = [0u64; 2];
        let err: c_int;

        // WARN_ON_ONCE pair compiles to the boolean test upstream — the warn
        // itself emits nothing in this config but the condition still gates
        // the error path. exact upstream flow.
        let bad = (*ctx).ad_len > AES_GCM_MAX_AD_LEN || (*ctx).data_len > AES_GCM_MAX_DATA_LEN;
        if bad {
            err = -74; // EBADMSG
        } else {
            let padlen = if (*ctx).data_len == 0 { (*ctx).ad_len } else { (*ctx).data_len };
            ghash_pad(core::ptr::addr_of_mut!((*ctx).ghash) as *mut ghash_ctx, padlen);

            tail[0] = ((*ctx).ad_len.wrapping_mul(8)).to_be();
            tail[1] = ((*ctx).data_len.wrapping_mul(8)).to_be();
            ghash_update(core::ptr::addr_of_mut!((*ctx).ghash) as *mut c_void,
                         tail.as_ptr() as *const u8, 16);
            ghash_final(core::ptr::addr_of_mut!((*ctx).ghash) as *mut c_void,
                        (*ctx).ctr_u.ctr.as_mut_ptr());
            crypto_xor_var((*ctx).ctr_u.ctr.as_mut_ptr(), (*ctx).j0_enc.as_ptr(),
                           (*(*ctx).key).authtag_len);
            err = if __crypto_memneq((*ctx).ctr_u.ctr.as_ptr() as *const c_void,
                                     authtag as *const c_void,
                                     (*(*ctx).key).authtag_len) != 0 {
                -74
            } else {
                0
            };
        }
        memzero_explicit(ctx as *mut c_void, core::mem::size_of::<aes_gcm_ctx>());
        err
    }
}
kernel::export_c_symbol_gpl!(aes_gcm_decrypt_final);

#[no_mangle]
pub unsafe extern "C" fn aes_gcm_encrypt(dst: *mut u8, src: *const u8, data_len: usize,
                                         authtag: *mut u8, ad: *const u8, ad_len: usize,
                                         nonce: *const u8, key: *const aes_gcm_key) {
    unsafe {
        let mut ctx: aes_gcm_ctx = core::mem::zeroed();
        aes_gcm_init(&mut ctx, nonce, key);
        aes_gcm_auth_update(&mut ctx, ad, ad_len);
        aes_gcm_encrypt_update(&mut ctx, dst, src, data_len);
        aes_gcm_encrypt_final(&mut ctx, authtag);
    }
}
kernel::export_c_symbol_gpl!(aes_gcm_encrypt);

#[no_mangle]
pub unsafe extern "C" fn aes_gcm_decrypt(dst: *mut u8, src: *const u8, data_len: usize,
                                         authtag: *const u8, ad: *const u8, ad_len: usize,
                                         nonce: *const u8, key: *const aes_gcm_key) -> c_int {
    unsafe {
        let mut ctx: aes_gcm_ctx = core::mem::zeroed();
        aes_gcm_init(&mut ctx, nonce, key);
        aes_gcm_auth_update(&mut ctx, ad, ad_len);
        aes_gcm_decrypt_update(&mut ctx, dst, src, data_len);
        let err = aes_gcm_decrypt_final(&mut ctx, authtag);
        if err != 0 && data_len != 0 { // unlikely
            // clear inauthentic decrypted data — upstream security invariant.
            core::ptr::write_bytes(dst, 0, data_len);
        }
        err
    }
}
kernel::export_c_symbol_gpl!(aes_gcm_decrypt);

// ---------------------------------------------------------------------------
// module machinery — subsys_initcall(aes_mod_init) at initcall level 4,
// PREL32 emission (banked algapi composition); mod_exit empty;
// fips_enabled compile-time 0 → FIPS test calls dead-eliminated identically
// to upstream (the static test functions are unreferenced and dropped).
// ---------------------------------------------------------------------------

/// aes_mod_init — .init.text. composition object-verified:
///   bt $0x19 on capability word at boot_cpu_data+0x3c; conditional movl $1.
#[no_mangle]
#[link_section = ".init.text"]
pub unsafe extern "C" fn aes_mod_init() -> c_int {
    unsafe {
        aes_mod_init_arch();
        // fips_enabled compile-time 0: upstream calls the test family inside
        // `if (fips_enabled)` — dead branch, eliminated identically. The dead
        // references mirror upstream's frontend retention exactly.
        if false {
            aes_fips_test();
            aes_ecb_fips_test();
            aes_cbc_fips_test();
            aes_cbc_cts_fips_test();
            aes_ctr_fips_test();
            aes_xts_fips_test();
            aes_gcm_fips_test();
            aes_ccm_fips_test();
        }
        0
    }
}

#[no_mangle]
#[link_section = ".exit.text"]
pub unsafe extern "C" fn aes_mod_exit() {
}

core::arch::global_asm!(
    ".section \".initcall4.init\", \"a\"",
    ".long aes_mod_init - .",
    ".previous",
);

// modinfo — single concatenated static, byte-exact upstream ordering:
// license, file, author(Eric), author(Ard), description. libaes prefix.
#[allow(non_upper_case_globals)]
#[no_mangle]
#[link_section = ".modinfo"]
static MODINFO: [u8; 194] = [108, 105, 98, 97, 101, 115, 46, 108, 105, 99, 101, 110, 115, 101, 61, 71, 80, 76, 32, 118, 50, 0, 108, 105, 98, 97, 101, 115, 46, 102, 105, 108, 101, 61, 108, 105, 98, 47, 99, 114, 121, 112, 116, 111, 47, 108, 105, 98, 97, 101, 115, 0, 108, 105, 98, 97, 101, 115, 46, 97, 117, 116, 104, 111, 114, 61, 69, 114, 105, 99, 32, 66, 105, 103, 103, 101, 114, 115, 32, 60, 101, 98, 105, 103, 103, 101, 114, 115, 64, 107, 101, 114, 110, 101, 108, 46, 111, 114, 103, 62, 0, 108, 105, 98, 97, 101, 115, 46, 97, 117, 116, 104, 111, 114, 61, 65, 114, 100, 32, 66, 105, 101, 115, 104, 101, 117, 118, 101, 108, 32, 60, 97, 114, 100, 46, 98, 105, 101, 115, 104, 101, 117, 118, 101, 108, 64, 108, 105, 110, 97, 114, 111, 46, 111, 114, 103, 62, 0, 108, 105, 98, 97, 101, 115, 46, 100, 101, 115, 99, 114, 105, 112, 116, 105, 111, 110, 61, 65, 69, 83, 32, 98, 108, 111, 99, 107, 32, 99, 105, 112, 104, 101, 114, 0];

// const-evaluated exact content — assembled in the verification pass after
// measuring the pristine bytes; the static must equal them exactly.

// ---------------------------------------------------------------------------
// CBC-MAC family — CONFIG_CRYPTO_LIB_AES_CBC_MACS=n in this build: compiles
// out identically to upstream (IS_ENABLED gate). Transcribed faithfully for
// the 1:1 port; not present in the object.
// ---------------------------------------------------------------------------

#[repr(C)]
pub union kfinal_u {
    pub b: [u8; AES_BLOCK_SIZE],
    pub w: [u64; 2],
}
#[repr(C)]
pub struct aes_cmac_key {
    pub aes: aes_enckey,
    pub k_final: [kfinal_u; 2],
}
#[repr(C)]
pub struct aes_cmac_ctx {
    pub key: *const aes_cmac_key,
    pub partial_len: usize,
    pub h: [u8; AES_BLOCK_SIZE],
}
#[repr(C)]
pub struct aes_cbcmac_ctx {
    pub key: *const aes_enckey,
    pub partial_len: usize,
    pub h: [u8; AES_BLOCK_SIZE],
}

#[inline(always)]
fn aes_cbcmac_blocks_arch(_h: *mut u8, _key: *const aes_enckey, _data: *const u8,
                          _nblocks: usize, _enc_before: bool, _enc_after: bool) -> bool { false }

/// aes_cbcmac_blocks — assumes nblocks >= 1, exact upstream.
unsafe fn aes_cbcmac_blocks(h: *mut u8, key: *const aes_enckey, data: *const u8,
                            nblocks: usize, enc_before: bool, enc_after: bool) {
    unsafe {
        let mut data = data;
        let mut nblocks = nblocks;
        if aes_cbcmac_blocks_arch(h, key, data, nblocks, enc_before, enc_after) { return; }

        if enc_before {
            aes_encrypt(key as *const aes_key, h, h);
        }
        while nblocks > 1 {
            crypto_xor_words(h, data, AES_BLOCK_SIZE);
            data = data.add(AES_BLOCK_SIZE);
            aes_encrypt(key as *const aes_key, h, h);
            nblocks = nblocks.wrapping_sub(1);
        }
        crypto_xor_words(h, data, AES_BLOCK_SIZE);
        if enc_after {
            aes_encrypt(key as *const aes_key, h, h);
        }
    }
}

unsafe fn aes_cmac_preparekey(key: *mut aes_cmac_key, in_key: *const u8,
                                             key_len: usize) -> c_int {
    unsafe {
        // prepare AES key
        let err = aes_prepareenckey(core::ptr::addr_of_mut!((*key).aes) as *mut aes_enckey,
                                    in_key, key_len);
        if err != 0 { return err; }

        // K1/K2 subkeys — NIST SP 800-38B 6.1, exact upstream GF(2^128) math.
        core::ptr::write_bytes((*key).k_final[0].b.as_mut_ptr(), 0, AES_BLOCK_SIZE);
        aes_encrypt(core::ptr::addr_of!((*key).aes) as *const aes_key,
                    (*key).k_final[0].b.as_mut_ptr(), (*key).k_final[0].b.as_ptr());
        let mut hi = u64::from_be((*key).k_final[0].w[0]);
        let mut lo = u64::from_be((*key).k_final[0].w[1]);
        for i in 0..2 {
            let mask = (((hi as i64) >> 63) as u64) & 0x87;
            hi = (hi << 1) ^ (lo >> 63);
            lo = (lo << 1) ^ mask;
            (*key).k_final[i].w[0] = hi.to_be();
            (*key).k_final[i].w[1] = lo.to_be();
        }
        0
    }
}
// EXPORT_SYMBOL_GPL — config-gated off; export emitted with the function.

unsafe fn aes_xcbcmac_preparekey(key: *mut aes_cmac_key, in_key: *const u8) {
    unsafe {
        // constants: 3 blocks each filled with 0x1/0x2/0x3 respectively.
        let constants: [[u8; AES_BLOCK_SIZE]; 3] = [[0x1; AES_BLOCK_SIZE], [0x2; AES_BLOCK_SIZE], [0x3; AES_BLOCK_SIZE]];
        let mut new_aes_key = [0u8; AES_BLOCK_SIZE];

        aes_prepareenckey(core::ptr::addr_of_mut!((*key).aes) as *mut aes_enckey, in_key, AES_BLOCK_SIZE);
        aes_encrypt(core::ptr::addr_of!((*key).aes) as *const aes_key, new_aes_key.as_mut_ptr(), constants[0].as_ptr());
        aes_encrypt(core::ptr::addr_of!((*key).aes) as *const aes_key, (*key).k_final[0].b.as_mut_ptr(), constants[1].as_ptr());
        aes_encrypt(core::ptr::addr_of!((*key).aes) as *const aes_key, (*key).k_final[1].b.as_mut_ptr(), constants[2].as_ptr());
        aes_prepareenckey(core::ptr::addr_of_mut!((*key).aes) as *mut aes_enckey, new_aes_key.as_ptr(), AES_BLOCK_SIZE);
        memzero_explicit(new_aes_key.as_mut_ptr() as *mut c_void, AES_BLOCK_SIZE);
    }
}

unsafe fn aes_cmac_update(ctx: *mut aes_cmac_ctx, data: *const u8, data_len: usize) {
    unsafe {
        let mut enc_before = false;
        let mut data = data;
        let mut data_len = data_len;

        if (*ctx).partial_len != 0 {
            // XOR data into a pending block.
            let mut l = data_len;
            let room = AES_BLOCK_SIZE - (*ctx).partial_len;
            if l > room { l = room; }
            crypto_xor_var((*ctx).h.as_mut_ptr().add((*ctx).partial_len), data, l);
            data = data.add(l);
            data_len = data_len.wrapping_sub(l);
            (*ctx).partial_len = (*ctx).partial_len.wrapping_add(l);
            if data_len == 0 {
                return;
            }
            enc_before = true;
        }

        let nblocks = data_len / AES_BLOCK_SIZE;
        data_len %= AES_BLOCK_SIZE;
        if nblocks == 0 {
            if enc_before {
                aes_encrypt(core::ptr::addr_of!((*(*ctx).key).aes) as *const aes_key,
                            (*ctx).h.as_mut_ptr(), (*ctx).h.as_ptr());
            }
            crypto_xor_var((*ctx).h.as_mut_ptr(), data, data_len);
            (*ctx).partial_len = data_len;
        } else if data_len != 0 {
            aes_cbcmac_blocks((*ctx).h.as_mut_ptr(),
                              core::ptr::addr_of!((*(*ctx).key).aes) as *const aes_enckey,
                              data, nblocks, enc_before, true);
            data = data.add(nblocks.wrapping_mul(AES_BLOCK_SIZE));
            crypto_xor_var((*ctx).h.as_mut_ptr(), data, data_len);
            (*ctx).partial_len = data_len;
        } else {
            aes_cbcmac_blocks((*ctx).h.as_mut_ptr(),
                              core::ptr::addr_of!((*(*ctx).key).aes) as *const aes_enckey,
                              data, nblocks, enc_before, false);
            (*ctx).partial_len = AES_BLOCK_SIZE;
        }
    }
}

unsafe fn aes_cmac_final(ctx: *mut aes_cmac_ctx, out: *mut u8) {
    unsafe {
        if (*ctx).partial_len == AES_BLOCK_SIZE {
            crypto_xor_words((*ctx).h.as_mut_ptr(), (*(*ctx).key).k_final[0].b.as_ptr(), AES_BLOCK_SIZE);
        } else {
            *(*ctx).h.as_mut_ptr().add((*ctx).partial_len) ^= 0x80;
            crypto_xor_words((*ctx).h.as_mut_ptr(), (*(*ctx).key).k_final[1].b.as_ptr(), AES_BLOCK_SIZE);
        }
        aes_encrypt(core::ptr::addr_of!((*(*ctx).key).aes) as *const aes_key, out, (*ctx).h.as_ptr());
        memzero_explicit(ctx as *mut c_void, core::mem::size_of::<aes_cmac_ctx>());
    }
}

unsafe fn aes_cbcmac_update(ctx: *mut aes_cbcmac_ctx, data: *const u8, data_len: usize) {
    unsafe {
        let mut enc_before = false;
        let mut data = data;
        let mut data_len = data_len;

        if (*ctx).partial_len != 0 {
            let mut l = data_len;
            let room = AES_BLOCK_SIZE - (*ctx).partial_len;
            if l > room { l = room; }
            crypto_xor_var((*ctx).h.as_mut_ptr().add((*ctx).partial_len), data, l);
            data = data.add(l);
            data_len = data_len.wrapping_sub(l);
            (*ctx).partial_len = (*ctx).partial_len.wrapping_add(l);
            if (*ctx).partial_len < AES_BLOCK_SIZE {
                return;
            }
            enc_before = true;
        }

        let nblocks = data_len / AES_BLOCK_SIZE;
        data_len %= AES_BLOCK_SIZE;
        if nblocks == 0 {
            if enc_before {
                aes_encrypt((*ctx).key as *const aes_key, (*ctx).h.as_mut_ptr(), (*ctx).h.as_ptr());
            }
        } else {
            aes_cbcmac_blocks((*ctx).h.as_mut_ptr(), (*ctx).key, data, nblocks, enc_before, true);
            data = data.add(nblocks.wrapping_mul(AES_BLOCK_SIZE));
        }
        crypto_xor_var((*ctx).h.as_mut_ptr(), data, data_len);
        (*ctx).partial_len = data_len;
    }
}

unsafe fn aes_cbcmac_final(ctx: *mut aes_cbcmac_ctx, out: *mut u8) {
    unsafe {
        if (*ctx).partial_len != 0 {
            aes_encrypt((*ctx).key as *const aes_key, out, (*ctx).h.as_ptr());
        } else {
            core::ptr::copy_nonoverlapping((*ctx).h.as_ptr(), out, AES_BLOCK_SIZE);
        }
        memzero_explicit(ctx as *mut c_void, core::mem::size_of::<aes_cbcmac_ctx>());
    }
}

// ---------------------------------------------------------------------------
// CCM family — CONFIG_CRYPTO_LIB_AES_CCM=n in this build: compiles out
// identically to upstream. Transcribed faithfully for the 1:1 port.
// ---------------------------------------------------------------------------

#[repr(C)]
pub struct aes_ccm_key {
    pub aes: aes_enckey,
    pub authtag_len: usize,
}

#[repr(C, align(8))]
pub struct aes_ccm_ctx {
    pub key: *const aes_ccm_key,
    pub mac: [u8; AES_BLOCK_SIZE],
    pub ctr: [u8; AES_BLOCK_SIZE],
    pub keystream: [u8; AES_BLOCK_SIZE],
    pub s0: [u8; AES_BLOCK_SIZE],
    pub ad_remaining: u64,
    pub data_remaining: u64,
    pub partial_len: u32,
    pub ad_padded: bool,
}

unsafe fn aes_ccm_preparekey(key: *mut aes_ccm_key, in_key: *const u8,
                                            key_len: usize, authtag_len: usize) -> c_int {
    unsafe {
        if authtag_len < 4 || authtag_len > 16 || authtag_len % 2 != 0 { // unlikely
            return -22;
        }
        let err = aes_prepareenckey(core::ptr::addr_of_mut!((*key).aes) as *mut aes_enckey,
                                    in_key, key_len);
        if err != 0 { return err; }
        (*key).authtag_len = authtag_len;
        0
    }
}

unsafe fn aes_ccm_init(ctx: *mut aes_ccm_ctx, data_len: u64, ad_len: u64,
                                      nonce: *const u8, nonce_len: usize,
                                      key: *const aes_ccm_key) -> c_int {
    unsafe {
        let l = 15usize.wrapping_sub(nonce_len); // L value — 2 <= l <= 8

        if nonce_len < 7 || nonce_len > 13 { return -22; } // unlikely

        // data_len representable in l bytes?
        if data_len > (u64::MAX >> (64 - 8 * l as u64)) { return -75; } // EOVERFLOW

        (*ctx).key = key;
        (*ctx).ad_remaining = ad_len;
        (*ctx).data_remaining = data_len;
        (*ctx).ad_padded = false;

        // ctr[8..16] = 0; mac[8..16] = be64(data_len); overlapping store composition.
        core::ptr::write_bytes((*ctx).ctr.as_mut_ptr().add(8), 0, 8);
        ((*ctx).mac.as_mut_ptr().add(8) as *mut u64).write_unaligned(data_len.to_be());
        (*ctx).ctr[0] = (l as u8).wrapping_sub(1);
        (*ctx).mac[0] = (if ad_len != 0 { 0x40u8 } else { 0 })
            | (((((*key).authtag_len as u8).wrapping_sub(2)) / 2) << 3)
            | (l as u8).wrapping_sub(1);
        core::ptr::copy(nonce, (*ctx).ctr.as_mut_ptr().add(1), nonce_len); // overlapping store
        core::ptr::copy(nonce, (*ctx).mac.as_mut_ptr().add(1), nonce_len); // overlapping store

        aes_encrypt(core::ptr::addr_of!((*key).aes) as *const aes_key,
                    (*ctx).s0.as_mut_ptr(), (*ctx).ctr.as_ptr());
        aes_encrypt(core::ptr::addr_of!((*key).aes) as *const aes_key,
                    (*ctx).mac.as_mut_ptr(), (*ctx).mac.as_ptr());

        (*ctx).ctr[15] = 1;

        if ad_len != 0 {
            if ad_len < 0xff00 { // likely
                let p = (*ctx).mac.as_mut_ptr() as *mut u16;
                let cur = (p as *const u16).read_unaligned();
                (p as *mut u16).write_unaligned(cur ^ (ad_len as u16).to_be());
                (*ctx).partial_len = 2;
            } else if ad_len <= u32::MAX as u64 {
                let p = (*ctx).mac.as_mut_ptr().add(2) as *mut u32;
                let m0 = (*ctx).mac.as_mut_ptr() as *mut u16;
                let cur16 = (m0 as *const u16).read_unaligned();
                (m0 as *mut u16).write_unaligned(cur16 ^ (0xfffeu16).to_be());
                let cur = (p as *const u32).read_unaligned();
                (p as *mut u32).write_unaligned(cur ^ (ad_len as u32).to_be());
                (*ctx).partial_len = 6;
            } else {
                let p = (*ctx).mac.as_mut_ptr().add(2) as *mut u64;
                let m0 = (*ctx).mac.as_mut_ptr() as *mut u16;
                let cur16 = (m0 as *const u16).read_unaligned();
                (m0 as *mut u16).write_unaligned(cur16 ^ (0xffffu16).to_be());
                let cur = (p as *const u64).read_unaligned();
                (p as *mut u64).write_unaligned(cur ^ ad_len.to_be());
                (*ctx).partial_len = 10;
            }
        } else {
            (*ctx).partial_len = 0;
        }
        0
    }
}

unsafe fn aes_ccm_auth_update(ctx: *mut aes_ccm_ctx, ad: *const u8, len: usize) {
    unsafe {
        let mut partial_len = (*ctx).partial_len as usize;
        let mut enc_before = false;
        let mut ad = ad;
        let mut len = len;

        (*ctx).ad_remaining = (*ctx).ad_remaining.wrapping_sub(len as u64);

        if partial_len != 0 {
            let mut n = len;
            let room = AES_BLOCK_SIZE - partial_len;
            if n > room { n = room; }
            crypto_xor_var((*ctx).mac.as_mut_ptr().add(partial_len), ad, n);
            ad = ad.add(n);
            len = len.wrapping_sub(n);
            partial_len = partial_len.wrapping_add(n);
            if partial_len < AES_BLOCK_SIZE {
                (*ctx).partial_len = partial_len as u32;
                return;
            }
            enc_before = true;
        }

        let nblocks = len / AES_BLOCK_SIZE;
        len %= AES_BLOCK_SIZE;
        if nblocks == 0 {
            if enc_before {
                aes_encrypt(core::ptr::addr_of!((*(*ctx).key).aes) as *const aes_key,
                            (*ctx).mac.as_mut_ptr(), (*ctx).mac.as_ptr());
            }
        } else {
            aes_cbcmac_blocks((*ctx).mac.as_mut_ptr(),
                              core::ptr::addr_of!((*(*ctx).key).aes) as *const aes_enckey,
                              ad, nblocks, enc_before, true);
            ad = ad.add(nblocks.wrapping_mul(AES_BLOCK_SIZE));
        }
        crypto_xor_var((*ctx).mac.as_mut_ptr(), ad, len);
        (*ctx).partial_len = len as u32;
    }
}

unsafe fn aes_ccm_crypt_update(ctx: *mut aes_ccm_ctx, dst: *mut u8, src: *const u8,
                               len: usize, enc: bool) {
    unsafe {
        let mut partial_len = (*ctx).partial_len as usize;
        let mut len = len;
        let mut dst = dst;
        let mut src = src;

        if len == 0 { return; }

        (*ctx).data_remaining = (*ctx).data_remaining.wrapping_sub(len as u64);

        if !(*ctx).ad_padded {
            (*ctx).ad_padded = true;
            if partial_len != 0 {
                aes_encrypt(core::ptr::addr_of!((*(*ctx).key).aes) as *const aes_key,
                            (*ctx).mac.as_mut_ptr(), (*ctx).mac.as_ptr());
            }
        } else if partial_len != 0 {
            let mut n = len;
            let room = AES_BLOCK_SIZE - partial_len;
            if n > room { n = room; }
            if enc {
                crypto_xor_var((*ctx).mac.as_mut_ptr().add(partial_len), src, n);
            }
            crypto_xor_cpy_var(dst, src, (*ctx).keystream.as_ptr().add(partial_len), n);
            if !enc {
                crypto_xor_var((*ctx).mac.as_mut_ptr().add(partial_len), dst, n);
            }
            dst = dst.add(n);
            src = src.add(n);
            len = len.wrapping_sub(n);
            partial_len = partial_len.wrapping_add(n);
            if partial_len < AES_BLOCK_SIZE {
                (*ctx).partial_len = partial_len as u32;
                return;
            }
            aes_encrypt(core::ptr::addr_of!((*(*ctx).key).aes) as *const aes_key,
                        (*ctx).mac.as_mut_ptr(), (*ctx).mac.as_ptr());
        }

        if len >= AES_BLOCK_SIZE {
            let n = len & !(AES_BLOCK_SIZE - 1);
            let nblocks = len / AES_BLOCK_SIZE;
            if enc {
                aes_cbcmac_blocks((*ctx).mac.as_mut_ptr(),
                                  core::ptr::addr_of!((*(*ctx).key).aes) as *const aes_enckey,
                                  src, nblocks, false, true);
            }
            aes_ctr(dst, src, n, (*ctx).ctr.as_mut_ptr(),
                    core::ptr::addr_of!((*(*ctx).key).aes) as *const aes_key);
            if !enc {
                aes_cbcmac_blocks((*ctx).mac.as_mut_ptr(),
                                  core::ptr::addr_of!((*(*ctx).key).aes) as *const aes_enckey,
                                  dst, nblocks, false, true);
            }
            dst = dst.add(n);
            src = src.add(n);
            len = len.wrapping_sub(n);
        }

        if len != 0 {
            aes_encrypt(core::ptr::addr_of!((*(*ctx).key).aes) as *const aes_key,
                        (*ctx).keystream.as_mut_ptr(), (*ctx).ctr.as_ptr());
            inc_be128_ctr((*ctx).ctr.as_mut_ptr());
            if enc {
                crypto_xor_var((*ctx).mac.as_mut_ptr(), src, len);
            }
            crypto_xor_cpy_var(dst, src, (*ctx).keystream.as_ptr(), len);
            if !enc {
                crypto_xor_var((*ctx).mac.as_mut_ptr(), dst, len);
            }
        }
        (*ctx).partial_len = len as u32;
    }
}

unsafe fn aes_ccm_encrypt_update(ctx: *mut aes_ccm_ctx, dst: *mut u8,
                                                src: *const u8, len: usize) {
    unsafe { aes_ccm_crypt_update(ctx, dst, src, len, true) }
}

unsafe fn aes_ccm_decrypt_update(ctx: *mut aes_ccm_ctx, dst: *mut u8,
                                                src: *const u8, len: usize) {
    unsafe { aes_ccm_crypt_update(ctx, dst, src, len, false) }
}

unsafe fn aes_ccm_encrypt_final(ctx: *mut aes_ccm_ctx, authtag: *mut u8) {
    unsafe {
        if (*ctx).partial_len != 0 {
            aes_encrypt(core::ptr::addr_of!((*(*ctx).key).aes) as *const aes_key,
                        (*ctx).mac.as_mut_ptr(), (*ctx).mac.as_ptr());
        }
        crypto_xor_cpy_var(authtag, (*ctx).mac.as_ptr(), (*ctx).s0.as_ptr(),
                           (*(*ctx).key).authtag_len);
        memzero_explicit(ctx as *mut c_void, core::mem::size_of::<aes_ccm_ctx>());
    }
}

unsafe fn aes_ccm_decrypt_final(ctx: *mut aes_ccm_ctx, authtag: *const u8) -> c_int {
    unsafe {
        let err: c_int;
        let bad = (*ctx).ad_remaining != 0 || (*ctx).data_remaining != 0;
        if bad {
            err = -74;
        } else {
            if (*ctx).partial_len != 0 {
                aes_encrypt(core::ptr::addr_of!((*(*ctx).key).aes) as *const aes_key,
                            (*ctx).mac.as_mut_ptr(), (*ctx).mac.as_ptr());
            }
            crypto_xor_var((*ctx).mac.as_mut_ptr(), (*ctx).s0.as_ptr(), (*(*ctx).key).authtag_len);
            err = if __crypto_memneq((*ctx).mac.as_ptr() as *const c_void,
                                     authtag as *const c_void,
                                     (*(*ctx).key).authtag_len) != 0 {
                -74
            } else {
                0
            };
        }
        memzero_explicit(ctx as *mut c_void, core::mem::size_of::<aes_ccm_ctx>());
        err
    }
}

unsafe fn aes_ccm_encrypt(dst: *mut u8, src: *const u8, data_len: usize,
                                         authtag: *mut u8, ad: *const u8, ad_len: usize,
                                         nonce: *const u8, nonce_len: usize,
                                         key: *const aes_ccm_key) -> c_int {
    unsafe {
        let mut ctx: aes_ccm_ctx = core::mem::zeroed();
        let err = aes_ccm_init(&mut ctx, data_len as u64, ad_len as u64, nonce, nonce_len, key);
        if err != 0 { return err; } // unlikely
        aes_ccm_auth_update(&mut ctx, ad, ad_len);
        aes_ccm_encrypt_update(&mut ctx, dst, src, data_len);
        aes_ccm_encrypt_final(&mut ctx, authtag);
        0
    }
}

unsafe fn aes_ccm_decrypt(dst: *mut u8, src: *const u8, data_len: usize,
                                         authtag: *const u8, ad: *const u8, ad_len: usize,
                                         nonce: *const u8, nonce_len: usize,
                                         key: *const aes_ccm_key) -> c_int {
    unsafe {
        let mut ctx: aes_ccm_ctx = core::mem::zeroed();
        let err = aes_ccm_init(&mut ctx, data_len as u64, ad_len as u64, nonce, nonce_len, key);
        if err != 0 { return err; }
        aes_ccm_auth_update(&mut ctx, ad, ad_len);
        aes_ccm_decrypt_update(&mut ctx, dst, src, data_len);
        let err = aes_ccm_decrypt_final(&mut ctx, authtag);
        if err != 0 && data_len != 0 {
            core::ptr::write_bytes(dst, 0, data_len);
        }
        err
    }
}

// ---------------------------------------------------------------------------
// FIPS self-test machinery — fips_enabled compile-time 0 in this build: the
// test calls in aes_mod_init are dead-eliminated identically to upstream,
// and the static test functions are unreferenced-dropped from the object.
// Transcribed faithfully for the 1:1 port.
// ---------------------------------------------------------------------------

#[allow(dead_code)]
static FIPS_TEST_DATA: [u8; 16] = [
    0x66, 0x69, 0x70, 0x73, 0x20, 0x74, 0x65, 0x73,
    0x74, 0x20, 0x64, 0x61, 0x74, 0x61, 0x00, 0x00,
];

#[allow(dead_code)]
static FIPS_TEST_AD: [u8; 16] = [
    0x66, 0x69, 0x70, 0x73, 0x20, 0x74, 0x65, 0x73,
    0x74, 0x20, 0x61, 0x64, 0x00, 0x00, 0x00, 0x00,
];

#[allow(dead_code)]
static FIPS_TEST_IV: [u8; 16] = [
    0x66, 0x69, 0x70, 0x73, 0x20, 0x74, 0x65, 0x73,
    0x74, 0x20, 0x69, 0x76, 0x00, 0x00, 0x00, 0x00,
];

#[allow(dead_code)]
static FIPS_TEST_KEY: [u8; 16] = [
    0x66, 0x69, 0x70, 0x73, 0x20, 0x74, 0x65, 0x73,
    0x74, 0x20, 0x6b, 0x65, 0x79, 0x00, 0x00, 0x00,
];

#[allow(dead_code)]
static FIPS_TEST_XTS_KEY: [u8; 32] = [
    0x6b, 0x65, 0x79, 0x31, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x6b, 0x65, 0x79, 0x32, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
];

#[allow(dead_code)]
static FIPS_TEST_AES_CMAC_VALUE: [u8; 16] = [
    0xc5, 0x88, 0x28, 0x55, 0xd7, 0x2c, 0x00, 0xb6,
    0x6a, 0xa7, 0xfc, 0x82, 0x90, 0x81, 0xcf, 0x18,
];

#[allow(dead_code)]
static FIPS_TEST_AES_ECB_CTEXT: [u8; 16] = [
    0x47, 0x76, 0x48, 0xaf, 0x1b, 0xd8, 0x4c, 0xe6,
    0xb5, 0xa7, 0x20, 0x8d, 0x64, 0x88, 0xbc, 0x3f,
];

#[allow(dead_code)]
static FIPS_TEST_AES_CBC_CTEXT: [u8; 16] = [
    0xc8, 0x7d, 0x7c, 0x25, 0xba, 0x15, 0xf7, 0xe1,
    0x08, 0xa0, 0xd0, 0x7a, 0x20, 0x37, 0xaf, 0x5e,
];

#[allow(dead_code)]
static FIPS_TEST_AES_CBC_CTS_CTEXT: [u8; 32] = [
    0x36, 0x8e, 0x37, 0xb4, 0x78, 0xe2, 0x88, 0x59,
    0xd5, 0xe8, 0x17, 0x65, 0x5c, 0xa1, 0x25, 0xe6,
    0xc8, 0x7d, 0x7c, 0x25, 0xba, 0x15, 0xf7, 0xe1,
    0x08, 0xa0, 0xd0, 0x7a, 0x20, 0x37, 0xaf, 0x5e,
];

#[allow(dead_code)]
static FIPS_TEST_AES_CTR_CTEXT: [u8; 16] = [
    0x95, 0xf4, 0xf4, 0x7a, 0xc8, 0xa2, 0x53, 0x73,
    0x53, 0x8f, 0x95, 0xfc, 0x18, 0xfe, 0x58, 0x2f,
];

#[allow(dead_code)]
static FIPS_TEST_AES_XTS_CTEXT: [u8; 16] = [
    0xd4, 0x51, 0x7f, 0x01, 0x14, 0x91, 0x16, 0x29,
    0x26, 0xbe, 0xec, 0x9b, 0x90, 0xed, 0x59, 0x30,
];

#[allow(dead_code)]
static FIPS_TEST_AES_GCM_CTEXT_AND_TAG: [u8; 32] = [
    0x12, 0x0c, 0x5d, 0x03, 0x32, 0x93, 0x13, 0x44,
    0x06, 0x35, 0x26, 0x9d, 0xe0, 0xea, 0xbc, 0xe2,
    0x30, 0xa9, 0xa4, 0x15, 0xc5, 0x3d, 0xb3, 0xf9,
    0x30, 0x82, 0xdf, 0x9c, 0xd8, 0xc4, 0x3f, 0x2f,
];

#[allow(dead_code)]
static FIPS_TEST_AES_CCM_CTEXT_AND_TAG: [u8; 32] = [
    0x11, 0x8e, 0x01, 0xcb, 0xb5, 0x22, 0x6d, 0xb4,
    0x66, 0x98, 0x97, 0x1d, 0x35, 0x53, 0x78, 0xdd,
    0xd1, 0xc5, 0xff, 0xb6, 0x90, 0xcf, 0xb1, 0xf2,
    0x87, 0x99, 0xd6, 0x1e, 0xd5, 0xd1, 0xed, 0x63,
];

// FIPS test functions — exact upstream transcription. Compile-time dead in
// this build (fips_enabled == 0): referenced only inside the dead branch of
// aes_mod_init, mirroring upstream's dead-reference pattern; never emitted.

extern "C" { fn panic_fn(s: *const u8) -> !; }

macro_rules! aes_panic {
    () => { unsafe { panic_fn(core::ptr::null()) } };
}

#[allow(dead_code)]
unsafe fn aes_fips_test() {
    unsafe {
        let mut key: aes_key = core::mem::zeroed();
        let mut data = [0u8; AES_BLOCK_SIZE];
        if aes_preparekey(&mut key, FIPS_TEST_KEY.as_ptr(), FIPS_TEST_KEY.len()) != 0 {
            aes_panic!();
        }
        aes_encrypt(&key, data.as_mut_ptr(), FIPS_TEST_DATA.as_ptr());
        if core::slice::from_raw_parts(data.as_ptr(), 16) != &FIPS_TEST_AES_ECB_CTEXT[..16] {
            aes_panic!();
        }
        aes_decrypt(&key, data.as_mut_ptr(), data.as_ptr());
        if core::slice::from_raw_parts(data.as_ptr(), 16) != &FIPS_TEST_DATA[..16] {
            aes_panic!();
        }
        memzero_explicit(&mut key as *mut aes_key as *mut c_void, core::mem::size_of::<aes_key>());
    }
}

#[inline(always)]
unsafe fn aes_memcmp16_neq(a: *const u8, b: *const u8, len: usize) -> bool {
    // memcmp(...) != 0 — constant-time not required here; plain byte compare.
    unsafe {
        for i in 0..len {
            if *a.add(i) != *b.add(i) { return true; }
        }
        false
    }
}

#[allow(dead_code)]
unsafe fn aes_ecb_fips_test() {
    unsafe {
        let mut key: aes_key = core::mem::zeroed();
        let mut data = [0u8; 16];
        if aes_preparekey(&mut key, FIPS_TEST_KEY.as_ptr(), FIPS_TEST_KEY.len()) != 0 { aes_panic!(); }
        aes_ecb_encrypt(data.as_mut_ptr(), FIPS_TEST_DATA.as_ptr(), 16, &key);
        if aes_memcmp16_neq(FIPS_TEST_AES_ECB_CTEXT.as_ptr(), data.as_ptr(), 16) { aes_panic!(); }
        aes_ecb_decrypt(data.as_mut_ptr(), data.as_ptr(), 16, &key);
        if aes_memcmp16_neq(FIPS_TEST_DATA.as_ptr(), data.as_ptr(), 16) { aes_panic!(); }
        memzero_explicit(&mut key as *mut aes_key as *mut c_void, core::mem::size_of::<aes_key>());
    }
}

#[allow(dead_code)]
unsafe fn aes_cbc_fips_test() {
    unsafe {
        let mut key: aes_key = core::mem::zeroed();
        let mut iv = [0u8; AES_BLOCK_SIZE];
        let mut data = [0u8; 16];
        if aes_preparekey(&mut key, FIPS_TEST_KEY.as_ptr(), FIPS_TEST_KEY.len()) != 0 { aes_panic!(); }
        core::ptr::copy_nonoverlapping(FIPS_TEST_IV.as_ptr(), iv.as_mut_ptr(), 16);
        aes_cbc_encrypt(data.as_mut_ptr(), FIPS_TEST_DATA.as_ptr(), 16, iv.as_mut_ptr(), &key);
        if aes_memcmp16_neq(FIPS_TEST_AES_CBC_CTEXT.as_ptr(), data.as_ptr(), 16) { aes_panic!(); }
        core::ptr::copy_nonoverlapping(FIPS_TEST_IV.as_ptr(), iv.as_mut_ptr(), 16);
        aes_cbc_decrypt(data.as_mut_ptr(), data.as_ptr(), 16, iv.as_mut_ptr(), &key);
        if aes_memcmp16_neq(FIPS_TEST_DATA.as_ptr(), data.as_ptr(), 16) { aes_panic!(); }
        memzero_explicit(&mut key as *mut aes_key as *mut c_void, core::mem::size_of::<aes_key>());
    }
}

#[allow(dead_code)]
unsafe fn aes_cbc_cts_fips_test() {
    unsafe {
        let mut key: aes_key = core::mem::zeroed();
        let mut iv = [0u8; AES_BLOCK_SIZE];
        let data_len = 2 * AES_BLOCK_SIZE;
        let mut ptext = [0u8; 2 * AES_BLOCK_SIZE];
        let mut data = [0u8; 2 * AES_BLOCK_SIZE];

        core::ptr::copy_nonoverlapping(FIPS_TEST_DATA.as_ptr(), ptext.as_mut_ptr(), AES_BLOCK_SIZE);
        core::ptr::copy_nonoverlapping(ptext.as_ptr(), ptext.as_mut_ptr().add(AES_BLOCK_SIZE), AES_BLOCK_SIZE);

        if aes_preparekey(&mut key, FIPS_TEST_KEY.as_ptr(), FIPS_TEST_KEY.len()) != 0 { aes_panic!(); }

        core::ptr::copy_nonoverlapping(FIPS_TEST_IV.as_ptr(), iv.as_mut_ptr(), 16);
        aes_cbc_cts_encrypt(data.as_mut_ptr(), ptext.as_ptr(), data_len, iv.as_mut_ptr(), &key);
        if aes_memcmp16_neq(FIPS_TEST_AES_CBC_CTS_CTEXT.as_ptr(), data.as_ptr(), data_len) { aes_panic!(); }

        core::ptr::copy_nonoverlapping(FIPS_TEST_IV.as_ptr(), iv.as_mut_ptr(), 16);
        aes_cbc_cts_decrypt(data.as_mut_ptr(), data.as_ptr(), data_len, iv.as_mut_ptr(), &key);
        if aes_memcmp16_neq(ptext.as_ptr(), data.as_ptr(), data_len) { aes_panic!(); }

        memzero_explicit(&mut key as *mut aes_key as *mut c_void, core::mem::size_of::<aes_key>());
    }
}

#[allow(dead_code)]
unsafe fn aes_ctr_fips_test() {
    unsafe {
        let mut key: aes_enckey = core::mem::zeroed();
        let mut ctr = [0u8; AES_BLOCK_SIZE];
        let mut data = [0u8; 16];
        if aes_prepareenckey(&mut key, FIPS_TEST_KEY.as_ptr(), FIPS_TEST_KEY.len()) != 0 { aes_panic!(); }
        core::ptr::copy_nonoverlapping(FIPS_TEST_IV.as_ptr(), ctr.as_mut_ptr(), 16);
        aes_ctr(data.as_mut_ptr(), FIPS_TEST_DATA.as_ptr(), 16, ctr.as_mut_ptr(),
                &key as *const aes_enckey as *const aes_key);
        if aes_memcmp16_neq(FIPS_TEST_AES_CTR_CTEXT.as_ptr(), data.as_ptr(), 16) { aes_panic!(); }
        core::ptr::copy_nonoverlapping(FIPS_TEST_IV.as_ptr(), ctr.as_mut_ptr(), 16);
        aes_ctr(data.as_mut_ptr(), data.as_ptr(), 16, ctr.as_mut_ptr(),
                &key as *const aes_enckey as *const aes_key);
        if aes_memcmp16_neq(FIPS_TEST_DATA.as_ptr(), data.as_ptr(), 16) { aes_panic!(); }
        memzero_explicit(&mut key as *mut aes_enckey as *mut c_void, core::mem::size_of::<aes_enckey>());
    }
}

#[allow(dead_code)]
unsafe fn aes_xts_fips_test() {
    unsafe {
        let mut key: aes_xts_key = core::mem::zeroed();
        let mut tweak = [0u8; AES_BLOCK_SIZE];
        let mut data = [0u8; 16];
        if aes_xts_preparekey(&mut key, FIPS_TEST_XTS_KEY.as_ptr(), FIPS_TEST_XTS_KEY.len(), 0) != 0 { aes_panic!(); }
        core::ptr::copy_nonoverlapping(FIPS_TEST_IV.as_ptr(), tweak.as_mut_ptr(), 16);
        aes_xts_encrypt(data.as_mut_ptr(), FIPS_TEST_DATA.as_ptr(), 16, tweak.as_mut_ptr(), &key, false);
        if aes_memcmp16_neq(FIPS_TEST_AES_XTS_CTEXT.as_ptr(), data.as_ptr(), 16) { aes_panic!(); }
        core::ptr::copy_nonoverlapping(FIPS_TEST_IV.as_ptr(), tweak.as_mut_ptr(), 16);
        aes_xts_decrypt(data.as_mut_ptr(), data.as_ptr(), 16, tweak.as_mut_ptr(), &key, false);
        if aes_memcmp16_neq(FIPS_TEST_DATA.as_ptr(), data.as_ptr(), 16) { aes_panic!(); }
    }
}

#[allow(dead_code)]
unsafe fn aes_gcm_fips_test() {
    unsafe {
        let data_len = 16usize;
        let mut buf = [0u8; 16 + AES_BLOCK_SIZE];
        let mut key: aes_gcm_key = core::mem::zeroed();
        if aes_gcm_preparekey(&mut key, FIPS_TEST_KEY.as_ptr(), FIPS_TEST_KEY.len(), AES_BLOCK_SIZE) != 0 { aes_panic!(); }
        aes_gcm_encrypt(buf.as_mut_ptr(), FIPS_TEST_DATA.as_ptr(), data_len,
                        buf.as_mut_ptr().add(data_len),
                        FIPS_TEST_AD.as_ptr(), FIPS_TEST_AD.len(), FIPS_TEST_IV.as_ptr(), &key);
        if aes_memcmp16_neq(FIPS_TEST_AES_GCM_CTEXT_AND_TAG.as_ptr(), buf.as_ptr(), buf.len()) { aes_panic!(); }
        let err = aes_gcm_decrypt(buf.as_mut_ptr(), buf.as_ptr(), data_len,
                                  buf.as_ptr().add(data_len),
                                  FIPS_TEST_AD.as_ptr(), FIPS_TEST_AD.len(), FIPS_TEST_IV.as_ptr(), &key);
        if err != 0 { aes_panic!(); }
        if aes_memcmp16_neq(FIPS_TEST_DATA.as_ptr(), buf.as_ptr(), data_len) { aes_panic!(); }
        memzero_explicit(&mut key as *mut aes_gcm_key as *mut c_void, core::mem::size_of::<aes_gcm_key>());
    }
}

#[allow(dead_code)]
unsafe fn aes_ccm_fips_test() {
    unsafe {
        let data_len = 16usize;
        let nonce_len = 13usize;
        let mut buf = [0u8; 16 + AES_BLOCK_SIZE];
        let mut key: aes_ccm_key = core::mem::zeroed();
        if aes_ccm_preparekey(&mut key, FIPS_TEST_KEY.as_ptr(), FIPS_TEST_KEY.len(), AES_BLOCK_SIZE) != 0 { aes_panic!(); }
        let err = aes_ccm_encrypt(buf.as_mut_ptr(), FIPS_TEST_DATA.as_ptr(), data_len,
                                  buf.as_mut_ptr().add(data_len),
                                  FIPS_TEST_AD.as_ptr(), FIPS_TEST_AD.len(), FIPS_TEST_IV.as_ptr(),
                                  nonce_len, &key);
        if err != 0 { aes_panic!(); }
        if aes_memcmp16_neq(FIPS_TEST_AES_CCM_CTEXT_AND_TAG.as_ptr(), buf.as_ptr(), buf.len()) { aes_panic!(); }
        let err = aes_ccm_decrypt(buf.as_mut_ptr(), buf.as_ptr(), data_len,
                                  buf.as_ptr().add(data_len),
                                  FIPS_TEST_AD.as_ptr(), FIPS_TEST_AD.len(), FIPS_TEST_IV.as_ptr(),
                                  nonce_len, &key);
        if err != 0 { aes_panic!(); }
        if aes_memcmp16_neq(FIPS_TEST_DATA.as_ptr(), buf.as_ptr(), data_len) { aes_panic!(); }
        memzero_explicit(&mut key as *mut aes_ccm_key as *mut c_void, core::mem::size_of::<aes_ccm_key>());
    }
}
