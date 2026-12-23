// SPDX-License-Identifier: (GPL-2.0-only OR BSD-3-Clause)
/*
 * Test cases for siphash.c, migrated from lib/tests/siphash_kunit.c.
 *
 * Test vectors taken from reference source available at:
 *     https://github.com/veorq/SipHash
 *
 * Transcription adaptations (documented):
 * - siphash()/hsiphash() are upstream static inlines dispatching on
 *   CONFIG_HAVE_EFFICIENT_UNALIGNED_ACCESS and pointer alignment. On the
 *   validation architecture (x86-64) the config is set, so both the
 *   "aligned" and "unaligned" upstream invocations reach
 *   __siphash_unaligned / __hsiphash_unaligned; the dispatch structure is
 *   transcribed faithfully with the config as a documented constant.
 * - The len-specialized fast paths inside ___siphash_aligned never trigger
 *   in this test because len is runtime-variable; the aligned fallback is
 *   therefore transcribed as a direct __siphash_aligned call.
 * - siphash_2u32/siphash_4u32 are upstream static-inline compositions of
 *   exported primitives; transcribed as the same compositions.
 * - BITS_PER_LONG == 64 branch transcribed (x86-64 validation target);
 *   hsiphash key/vectors are the 64-bit variants.
 * - Per-check KUNIT expectations transcribed as a failure counter;
 *   check coverage identical (64 aligned + 64 unaligned per algorithm,
 *   plus all Nu64/Nu32 variant vectors).
 */

//! KUnit tests for siphash.

use kernel::bindings;
use kernel::prelude::*;

static TEST_KEY_SIPHASH: bindings::siphash_key_t = bindings::siphash_key_t {
    key: [0x0706050403020100, 0x0f0e0d0c0b0a0908],
};

static TEST_VECTORS_SIPHASH: [u64; 64] = [
    0x726fdb47dd0e0e31, 0x74f839c593dc67fd, 0x0d6c8009d9a94f5a,
    0x85676696d7fb7e2d, 0xcf2794e0277187b7, 0x18765564cd99a68d,
    0xcbc9466e58fee3ce, 0xab0200f58b01d137, 0x93f5f5799a932462,
    0x9e0082df0ba9e4b0, 0x7a5dbbc594ddb9f3, 0xf4b32f46226bada7,
    0x751e8fbc860ee5fb, 0x14ea5627c0843d90, 0xf723ca908e7af2ee,
    0xa129ca6149be45e5, 0x3f2acc7f57c29bdb, 0x699ae9f52cbe4794,
    0x4bc1b3f0968dd39c, 0xbb6dc91da77961bd, 0xbed65cf21aa2ee98,
    0xd0f2cbb02e3b67c7, 0x93536795e3a33e88, 0xa80c038ccd5ccec8,
    0xb8ad50c6f649af94, 0xbce192de8a85b8ea, 0x17d835b85bbb15f3,
    0x2f2e6163076bcfad, 0xde4daaaca71dc9a5, 0xa6a2506687956571,
    0xad87a3535c49ef28, 0x32d892fad841c342, 0x7127512f72f27cce,
    0xa7f32346f95978e3, 0x12e0b01abb051238, 0x15e034d40fa197ae,
    0x314dffbe0815a3b4, 0x027990f029623981, 0xcadcd4e59ef40c4d,
    0x9abfd8766a33735c, 0x0e3ea96b5304a7d0, 0xad0c42d6fc585992,
    0x187306c89bc215a9, 0xd4a60abcf3792b95, 0xf935451de4f21df2,
    0xa9538f0419755787, 0xdb9acddff56ca510, 0xd06c98cd5c0975eb,
    0xe612a3cb9ecba951, 0xc766e62cfcadaf96, 0xee64435a9752fe72,
    0xa192d576b245165a, 0x0a8787bf8ecb74b2, 0x81b3e73d20b49b6f,
    0x7fa8220ba3b2ecea, 0x245731c13ca42499, 0xb78dbfaf3a8d83bd,
    0xea1ad565322a1a0b, 0x60e61c23a3795013, 0x6606d7e446282b93,
    0x6ca4ecb15c5f91e1, 0x9f626da15c9625f3, 0xe51b38608ef25f57,
    0x958a324ceb064572,
];

static TEST_KEY_HSIPHASH: bindings::hsiphash_key_t = bindings::hsiphash_key_t {
    key: [0x0706050403020100, 0x0f0e0d0c0b0a0908],
};

static TEST_VECTORS_HSIPHASH: [u32; 64] = [
    0x050fc4dc, 0x7d57ca93, 0x4dc7d44d,
    0xe7ddf7fb, 0x88d38328, 0x49533b67,
    0xc59f22a7, 0x9bb11140, 0x8d299a8e,
    0x6c063de4, 0x92ff097f, 0xf94dc352,
    0x57b4d9a2, 0x1229ffa7, 0xc0f95d34,
    0x2a519956, 0x7d908b66, 0x63dbd80c,
    0xb473e63e, 0x8d297d1c, 0xa6cce040,
    0x2b45f844, 0xa320872e, 0xdae6c123,
    0x67349c8c, 0x705b0979, 0xca9913a5,
    0x4ade3b35, 0xef6cd00d, 0x4ab1e1f4,
    0x43c5e663, 0x8c21d1bc, 0x16a7b60d,
    0x7a8ff9bf, 0x1f2a753e, 0xbf186b91,
    0xada26206, 0xa3c33057, 0xae3a36a1,
    0x7b108392, 0x99e41531, 0x3f1ad944,
    0xc8138825, 0xc28949a6, 0xfaf8876b,
    0x9f042196, 0x68b1d623, 0x8b5114fd,
    0xdf074c46, 0x12cc86b3, 0x0a52098f,
    0x9d292f9a, 0xa2f41f12, 0x43a71ed0,
    0x73f0bce6, 0x70a7e980, 0x243c6d75,
    0xfdb71513, 0xa67d8a08, 0xb7e8f148,
    0xf7a644ee, 0x0f1837f2, 0x4b6694e0,
    0xb7bbb3a8,
];

const HAVE_EFFICIENT_UNALIGNED_ACCESS: bool = true;
const SIPHASH_ALIGNMENT: usize = 8;
const HSIPHASH_ALIGNMENT: usize = 8;

unsafe fn siphash(data: *const u8, len: usize, key: *const bindings::siphash_key_t) -> u64 {
    if HAVE_EFFICIENT_UNALIGNED_ACCESS || (data as usize) % SIPHASH_ALIGNMENT != 0 {
        unsafe { bindings::__siphash_unaligned(data as *const core::ffi::c_void, len, key) }
    } else {
        unsafe { bindings::__siphash_aligned(data as *const core::ffi::c_void, len, key) }
    }
}

unsafe fn hsiphash(data: *const u8, len: usize, key: *const bindings::hsiphash_key_t) -> u32 {
    if HAVE_EFFICIENT_UNALIGNED_ACCESS || (data as usize) % HSIPHASH_ALIGNMENT != 0 {
        unsafe { bindings::__hsiphash_unaligned(data as *const core::ffi::c_void, len, key) }
    } else {
        unsafe { bindings::__hsiphash_aligned(data as *const core::ffi::c_void, len, key) }
    }
}

unsafe fn siphash_2u32(a: u32, b: u32, key: *const bindings::siphash_key_t) -> u64 {
    unsafe { bindings::siphash_1u64(((b as u64) << 32) | (a as u64), key) }
}

unsafe fn siphash_4u32(a: u32, b: u32, c: u32, d: u32, key: *const bindings::siphash_key_t) -> u64 {
    unsafe { bindings::siphash_2u64(((b as u64) << 32) | (a as u64), ((d as u64) << 32) | (c as u64), key) }
}

#[kunit_tests(siphash_kunit_rust)]
mod tests {
    use super::*;

    #[test]
    fn siphash_test() {
        let mut failures = 0u32;
        #[repr(align(8))]
        struct Aligned64([u8; 64]);
        #[repr(align(8))]
        struct Aligned65([u8; 65]);
        let mut inbuf = Aligned64([0u8; 64]);
        let mut in_unaligned = Aligned65([0u8; 65]);

        for i in 0..64usize {
            inbuf.0[i] = i as u8;
            in_unaligned.0[i + 1] = i as u8;
            let key = &TEST_KEY_SIPHASH as *const bindings::siphash_key_t;
            let hkey = &TEST_KEY_HSIPHASH as *const bindings::hsiphash_key_t;
            unsafe {
                if siphash(inbuf.0.as_ptr(), i, key) != TEST_VECTORS_SIPHASH[i] {
                    failures += 1;
                }
                if siphash(in_unaligned.0.as_ptr().add(1), i, key) != TEST_VECTORS_SIPHASH[i] {
                    failures += 1;
                }
                if hsiphash(inbuf.0.as_ptr(), i, hkey) != TEST_VECTORS_HSIPHASH[i] {
                    failures += 1;
                }
                if hsiphash(in_unaligned.0.as_ptr().add(1), i, hkey) != TEST_VECTORS_HSIPHASH[i] {
                    failures += 1;
                }
            }
        }

        let key = &TEST_KEY_SIPHASH as *const bindings::siphash_key_t;
        let hkey = &TEST_KEY_HSIPHASH as *const bindings::hsiphash_key_t;
        unsafe {
            if bindings::siphash_1u64(0x0706050403020100, key) != TEST_VECTORS_SIPHASH[8] {
                failures += 1;
            }
            if bindings::siphash_2u64(0x0706050403020100, 0x0f0e0d0c0b0a0908, key) != TEST_VECTORS_SIPHASH[16] {
                failures += 1;
            }
            if bindings::siphash_3u64(0x0706050403020100, 0x0f0e0d0c0b0a0908, 0x1716151413121110, key) != TEST_VECTORS_SIPHASH[24] {
                failures += 1;
            }
            if bindings::siphash_4u64(0x0706050403020100, 0x0f0e0d0c0b0a0908, 0x1716151413121110, 0x1f1e1d1c1b1a1918, key) != TEST_VECTORS_SIPHASH[32] {
                failures += 1;
            }
            if bindings::siphash_1u32(0x03020100, key) != TEST_VECTORS_SIPHASH[4] {
                failures += 1;
            }
            if siphash_2u32(0x03020100, 0x07060504, key) != TEST_VECTORS_SIPHASH[8] {
                failures += 1;
            }
            if bindings::siphash_3u32(0x03020100, 0x07060504, 0x0b0a0908, key) != TEST_VECTORS_SIPHASH[12] {
                failures += 1;
            }
            if siphash_4u32(0x03020100, 0x07060504, 0x0b0a0908, 0x0f0e0d0c, key) != TEST_VECTORS_SIPHASH[16] {
                failures += 1;
            }
            if bindings::hsiphash_1u32(0x03020100, hkey) != TEST_VECTORS_HSIPHASH[4] {
                failures += 1;
            }
            if bindings::hsiphash_2u32(0x03020100, 0x07060504, hkey) != TEST_VECTORS_HSIPHASH[8] {
                failures += 1;
            }
            if bindings::hsiphash_3u32(0x03020100, 0x07060504, 0x0b0a0908, hkey) != TEST_VECTORS_HSIPHASH[12] {
                failures += 1;
            }
            if bindings::hsiphash_4u32(0x03020100, 0x07060504, 0x0b0a0908, 0x0f0e0d0c, hkey) != TEST_VECTORS_HSIPHASH[16] {
                failures += 1;
            }
        }
        assert_eq!(failures, 0);
    }
}

struct SiphashKunitRust;

impl kernel::Module for SiphashKunitRust {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(SiphashKunitRust)
    }
}

module! {
    type: SiphashKunitRust,
    name: "siphash_kunit",
    authors: ["Jason A. Donenfeld <Jason@zx2c4.com>"],
    description: "Test cases for siphash.c",
    license: "Dual BSD/GPL",
}
