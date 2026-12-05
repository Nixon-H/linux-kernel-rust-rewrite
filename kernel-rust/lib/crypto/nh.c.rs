// SPDX-License-Identifier: GPL-2.0

//! NH almost-universal hash function.
//!
//! Pure-Rust migration of `lib/crypto/nh.c`.

use kernel::prelude::*;

const NH_PAIR_STRIDE: usize = 2;
const NH_MESSAGE_UNIT: usize = NH_PAIR_STRIDE * 2 * core::mem::size_of::<u32>();
const NH_NUM_PASSES: usize = 4;
const NH_NUM_STRIDES: usize = 64;
const NH_MESSAGE_WORDS: usize = NH_PAIR_STRIDE * 2 * NH_NUM_STRIDES;
const NH_MESSAGE_BYTES: usize = NH_MESSAGE_WORDS * core::mem::size_of::<u32>();
const NH_KEY_WORDS: usize = NH_MESSAGE_WORDS + NH_PAIR_STRIDE * 2 * (NH_NUM_PASSES - 1);

const _: () = {
    assert!(NH_PAIR_STRIDE == 2);
    assert!(NH_NUM_PASSES == 4);
    assert!(NH_MESSAGE_UNIT == 16);
    assert!(NH_MESSAGE_BYTES == 1024);
    assert!(NH_KEY_WORDS == 268);
};

module! {
    type: NhModule,
    name: "nh",
    description: "NH almost-universal hash function",
    license: "GPL",
}

struct NhModule;

impl kernel::Module for NhModule {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(NhModule)
    }
}

#[inline(always)]
fn nh_arch(
    _key: *const u32,
    _message: *const u8,
    _message_len: usize,
    _hash: *mut kernel::bindings::__le64,
) -> bool {
    // Generic configuration (`CONFIG_CRYPTO_LIB_NH_ARCH` not enabled):
    // no arch-specific acceleration, so fall back to the generic algorithm.
    false
}

/// Reads a little-endian `u32` from a possibly unaligned byte pointer.
///
/// # Safety
///
/// `ptr` must be valid for reading 4 bytes.
#[inline(always)]
unsafe fn get_unaligned_le32(ptr: *const u8) -> u32 {
    // SAFETY: The caller guarantees that `ptr` is valid for 4 readable bytes.
    let bytes = unsafe { core::ptr::read_unaligned(ptr.cast::<[u8; 4]>()) };
    u32::from_le_bytes(bytes)
}

/// Stores a `u64` value in little-endian form to a possibly unaligned `__le64` pointer.
///
/// # Safety
///
/// `dst` must be valid for writing one `__le64`.
#[inline(always)]
unsafe fn store_le64(dst: *mut kernel::bindings::__le64, val: u64) {
    // SAFETY: The caller guarantees that `dst` is valid for one writable `__le64`.
    unsafe {
        core::ptr::write_unaligned(dst.cast::<u64>(), val.to_le());
    }
}

/// NH hash function for Adiantum.
///
/// # Safety
///
/// - `key` must point to at least `message_len + 48` readable bytes interpreted as `u32` words
///   in the layout expected by NH (i.e. enough words for all processed 16-byte units plus the
///   pass stride), as documented by the C API.
/// - `message` must point to at least `message_len` readable bytes.
/// - `hash` must point to `NH_NUM_PASSES` writable `__le64` values.
/// - `message_len` must be a multiple of `NH_MESSAGE_UNIT` (16) and at most
///   `NH_MESSAGE_BYTES` (1024), as required by the C API.
#[export]
pub unsafe extern "C" fn nh(
    key: *const u32,
    message: *const u8,
    message_len: usize,
    hash: *mut kernel::bindings::__le64,
) {
    // SAFETY: The caller guarantees the pointer validity and length preconditions documented
    // for this C ABI function.
    unsafe {
        nh_impl(key, message, message_len, hash);
    }
}

kernel::export_c_symbol_gpl!(nh);

/// Internal NH implementation.
///
/// # Safety
///
/// Same preconditions as [`nh`].
unsafe fn nh_impl(
    mut key: *const u32,
    mut message: *const u8,
    mut message_len: usize,
    hash: *mut kernel::bindings::__le64,
) {
    let mut sums: [u64; NH_NUM_PASSES] = [0u64; NH_NUM_PASSES];

    if nh_arch(key, message, message_len, hash) {
        return;
    }

    while message_len != 0 {
        // SAFETY: The caller guarantees `message` is valid for `message_len` bytes and
        // `message_len` is a multiple of `NH_MESSAGE_UNIT` (16), so offsets 0..16 are readable.
        let m0 = unsafe { get_unaligned_le32(message.add(0)) };
        // SAFETY: Offset 4 is within the current 16-byte message unit.
        let m1 = unsafe { get_unaligned_le32(message.add(4)) };
        // SAFETY: Offset 8 is within the current 16-byte message unit.
        let m2 = unsafe { get_unaligned_le32(message.add(8)) };
        // SAFETY: Offset 12 is within the current 16-byte message unit.
        let m3 = unsafe { get_unaligned_le32(message.add(12)) };

        // SAFETY: The caller guarantees `key` points to enough readable `u32` words for this
        // iteration. Each iteration consumes 16 key words (indices 0..=15) and then advances by
        // 4 words.
        let (k0, k1, k2, k3, k4, k5, k6, k7, k8, k9, k10, k11, k12, k13, k14, k15) = unsafe {
            (
                *key.add(0),
                *key.add(1),
                *key.add(2),
                *key.add(3),
                *key.add(4),
                *key.add(5),
                *key.add(6),
                *key.add(7),
                *key.add(8),
                *key.add(9),
                *key.add(10),
                *key.add(11),
                *key.add(12),
                *key.add(13),
                *key.add(14),
                *key.add(15),
            )
        };

        sums[0] = sums[0].wrapping_add(
            u64::from(m0.wrapping_add(k0)) * u64::from(m2.wrapping_add(k2)),
        );
        sums[1] = sums[1].wrapping_add(
            u64::from(m0.wrapping_add(k4)) * u64::from(m2.wrapping_add(k6)),
        );
        sums[2] = sums[2].wrapping_add(
            u64::from(m0.wrapping_add(k8)) * u64::from(m2.wrapping_add(k10)),
        );
        sums[3] = sums[3].wrapping_add(
            u64::from(m0.wrapping_add(k12)) * u64::from(m2.wrapping_add(k14)),
        );
        sums[0] = sums[0].wrapping_add(
            u64::from(m1.wrapping_add(k1)) * u64::from(m3.wrapping_add(k3)),
        );
        sums[1] = sums[1].wrapping_add(
            u64::from(m1.wrapping_add(k5)) * u64::from(m3.wrapping_add(k7)),
        );
        sums[2] = sums[2].wrapping_add(
            u64::from(m1.wrapping_add(k9)) * u64::from(m3.wrapping_add(k11)),
        );
        sums[3] = sums[3].wrapping_add(
            u64::from(m1.wrapping_add(k13)) * u64::from(m3.wrapping_add(k15)),
        );

        // SAFETY: Advancing by `NH_MESSAGE_UNIT / sizeof(u32)` (4) words keeps `key` within
        // the caller-provided key region for the next iteration or loop termination.
        key = unsafe { key.add(NH_MESSAGE_UNIT / core::mem::size_of::<u32>()) };
        // SAFETY: Advancing by `NH_MESSAGE_UNIT` (16) bytes keeps `message` within the
        // caller-provided message region for the next iteration or loop termination.
        message = unsafe { message.add(NH_MESSAGE_UNIT) };
        message_len -= NH_MESSAGE_UNIT;
    }

    // SAFETY: The caller guarantees `hash` points to `NH_NUM_PASSES` writable `__le64` values.
    unsafe {
        store_le64(hash.add(0), sums[0]);
        store_le64(hash.add(1), sums[1]);
        store_le64(hash.add(2), sums[2]);
        store_le64(hash.add(3), sums[3]);
    }
}

#[kunit_tests(nh_rust)]
mod tests {
    use super::*;

    fn read_hash(hash: &[u64; NH_NUM_PASSES]) -> [u64; NH_NUM_PASSES] {
        [
            u64::from_le(hash[0]),
            u64::from_le(hash[1]),
            u64::from_le(hash[2]),
            u64::from_le(hash[3]),
        ]
    }

    fn nh_reference(key: &[u32; NH_KEY_WORDS], message: &[u8], message_len: usize) -> [u64; NH_NUM_PASSES] {
        let mut sums: [u64; NH_NUM_PASSES] = [0u64; NH_NUM_PASSES];
        let mut k: usize = 0;
        let mut off: usize = 0;
        let mut remaining: usize = message_len;

        while remaining != 0 {
            let m0 = u32::from_le_bytes([
                message[off + 0],
                message[off + 1],
                message[off + 2],
                message[off + 3],
            ]);
            let m1 = u32::from_le_bytes([
                message[off + 4],
                message[off + 5],
                message[off + 6],
                message[off + 7],
            ]);
            let m2 = u32::from_le_bytes([
                message[off + 8],
                message[off + 9],
                message[off + 10],
                message[off + 11],
            ]);
            let m3 = u32::from_le_bytes([
                message[off + 12],
                message[off + 13],
                message[off + 14],
                message[off + 15],
            ]);

            sums[0] = sums[0].wrapping_add(
                u64::from(m0.wrapping_add(key[k + 0])) * u64::from(m2.wrapping_add(key[k + 2])),
            );
            sums[1] = sums[1].wrapping_add(
                u64::from(m0.wrapping_add(key[k + 4])) * u64::from(m2.wrapping_add(key[k + 6])),
            );
            sums[2] = sums[2].wrapping_add(
                u64::from(m0.wrapping_add(key[k + 8])) * u64::from(m2.wrapping_add(key[k + 10])),
            );
            sums[3] = sums[3].wrapping_add(
                u64::from(m0.wrapping_add(key[k + 12])) * u64::from(m2.wrapping_add(key[k + 14])),
            );
            sums[0] = sums[0].wrapping_add(
                u64::from(m1.wrapping_add(key[k + 1])) * u64::from(m3.wrapping_add(key[k + 3])),
            );
            sums[1] = sums[1].wrapping_add(
                u64::from(m1.wrapping_add(key[k + 5])) * u64::from(m3.wrapping_add(key[k + 7])),
            );
            sums[2] = sums[2].wrapping_add(
                u64::from(m1.wrapping_add(key[k + 9])) * u64::from(m3.wrapping_add(key[k + 11])),
            );
            sums[3] = sums[3].wrapping_add(
                u64::from(m1.wrapping_add(key[k + 13])) * u64::from(m3.wrapping_add(key[k + 15])),
            );

            k += NH_MESSAGE_UNIT / core::mem::size_of::<u32>();
            off += NH_MESSAGE_UNIT;
            remaining -= NH_MESSAGE_UNIT;
        }

        sums
    }

    #[test]
    fn test_zero_vector() {
        let key = [0u32; NH_KEY_WORDS];
        let msg = [0u8; NH_MESSAGE_UNIT];
        let mut hash = [0u64; NH_NUM_PASSES];

        // SAFETY: `key` has `NH_KEY_WORDS` elements, `msg` has 16 bytes, and `hash` has 4
        // writable `__le64`-sized slots; `msg.len()` is 16.
        unsafe {
            nh(
                key.as_ptr(),
                msg.as_ptr(),
                msg.len(),
                hash.as_mut_ptr().cast::<kernel::bindings::__le64>(),
            );
        }

        let got = read_hash(&hash);
        assert_eq!(got[0], 0u64);
        assert_eq!(got[1], 0u64);
        assert_eq!(got[2], 0u64);
        assert_eq!(got[3], 0u64);
    }

    #[test]
    fn test_all_ff_message_zero_key() {
        let key = [0u32; NH_KEY_WORDS];
        let msg = [0xffu8; NH_MESSAGE_UNIT];
        let mut hash = [0u64; NH_NUM_PASSES];

        // SAFETY: `key` has `NH_KEY_WORDS` elements, `msg` has 16 bytes, and `hash` has 4
        // writable `__le64`-sized slots; `msg.len()` is 16.
        unsafe {
            nh(
                key.as_ptr(),
                msg.as_ptr(),
                msg.len(),
                hash.as_mut_ptr().cast::<kernel::bindings::__le64>(),
            );
        }

        let got = read_hash(&hash);
        let expected: u64 = 0xffff_fffc_0000_0002u64;
        assert_eq!(got[0], expected);
        assert_eq!(got[1], expected);
        assert_eq!(got[2], expected);
        assert_eq!(got[3], expected);
    }

    #[test]
    fn test_simple_nonzero() {
        let mut key = [0u32; NH_KEY_WORDS];
        key[0] = 1;
        key[2] = 2;

        let mut msg = [0u8; NH_MESSAGE_UNIT];
        // m0 = 3 (little-endian)
        msg[0] = 3;
        // m2 = 4 (little-endian) at offset 8
        msg[8] = 4;

        let mut hash = [0u64; NH_NUM_PASSES];
        // SAFETY: `key` has `NH_KEY_WORDS` elements, `msg` has 16 bytes, and `hash` has 4
        // writable `__le64`-sized slots; `msg.len()` is 16.
        unsafe {
            nh(
                key.as_ptr(),
                msg.as_ptr(),
                msg.len(),
                hash.as_mut_ptr().cast::<kernel::bindings::__le64>(),
            );
        }

        let got = read_hash(&hash);
        assert_eq!(got[0], 24u64);
        assert_eq!(got[1], 12u64);
        assert_eq!(got[2], 12u64);
        assert_eq!(got[3], 12u64);
    }

    #[test]
    fn test_reference_lengths_and_keys() {
        let mut key = [0u32; NH_KEY_WORDS];
        let mut i: usize = 0;
        while i < NH_KEY_WORDS {
            key[i] = (i as u32)
                .wrapping_mul(0x0101_0101u32)
                .wrapping_add(0x1234_5678u32);
            i += 1;
        }

        let mut msg = [0u8; NH_MESSAGE_BYTES];
        i = 0;
        while i < NH_MESSAGE_BYTES {
            msg[i] = ((i as u32).wrapping_mul(7).wrapping_add(3) & 0xff) as u8;
            i += 1;
        }

        let lengths: [usize; 5] = [16, 32, 64, 256, 1024];
        let mut li: usize = 0;
        while li < lengths.len() {
            let len = lengths[li];
            let mut hash = [0u64; NH_NUM_PASSES];

            // SAFETY: `key` has `NH_KEY_WORDS` elements, `msg` has `NH_MESSAGE_BYTES` bytes,
            // and `hash` has 4 writable `__le64`-sized slots; `len` is a valid NH length.
            unsafe {
                nh(
                    key.as_ptr(),
                    msg.as_ptr(),
                    len,
                    hash.as_mut_ptr().cast::<kernel::bindings::__le64>(),
                );
            }

            let got = read_hash(&hash);
            let expected = nh_reference(&key, &msg, len);

            let mut p: usize = 0;
            while p < NH_NUM_PASSES {
                assert_eq!(got[p], expected[p]);
                p += 1;
            }

            li += 1;
        }
    }

    #[test]
    fn test_reference_wrapping_values() {
        let mut key = [0u32; NH_KEY_WORDS];
        let mut i: usize = 0;
        while i < NH_KEY_WORDS {
            key[i] = 0xffff_ff00u32.wrapping_add(i as u32);
            i += 1;
        }

        let mut msg = [0u8; 64];
        i = 0;
        while i < msg.len() {
            msg[i] = 0xffu8;
            i += 1;
        }

        let mut hash = [0u64; NH_NUM_PASSES];
        // SAFETY: `key` has `NH_KEY_WORDS` elements, `msg` has 64 bytes, and `hash` has 4
        // writable `__le64`-sized slots; `msg.len()` is 64.
        unsafe {
            nh(
                key.as_ptr(),
                msg.as_ptr(),
                msg.len(),
                hash.as_mut_ptr().cast::<kernel::bindings::__le64>(),
            );
        }

        let got = read_hash(&hash);
        let expected = nh_reference(&key, &msg, msg.len());

        let mut p: usize = 0;
        while p < NH_NUM_PASSES {
            assert_eq!(got[p], expected[p]);
            p += 1;
        }
    }
}
