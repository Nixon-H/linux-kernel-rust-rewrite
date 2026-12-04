// SPDX-License-Identifier: (GPL-2.0-only OR BSD-3-Clause)

//! Rust implementation of Linux's SipHash and HalfSipHash helpers.
//!
//! The implementation preserves the upstream algorithm contract: SipHash2-4 for the secure PRF,
//! SipHash1-3 as the 64-bit `hsiphash` implementation, and HalfSipHash1-3 for 32-bit builds.
//! Data loading is explicit little-endian byte loading. Unlike the optional upstream
//! `DCACHE_WORD_ACCESS` fast path, this implementation never reads beyond the supplied tail; that
//! is a stricter memory-safety boundary with identical hash semantics. No C fallback or C export
//! shim is used.

use kernel::bindings;
use kernel::ffi::c_void;
use kernel::prelude::*;

const SIP_CONST_0: u64 = 0x736f6d6570736575;
const SIP_CONST_1: u64 = 0x646f72616e646f6d;
const SIP_CONST_2: u64 = 0x6c7967656e657261;
const SIP_CONST_3: u64 = 0x7465646279746573;
#[cfg(target_pointer_width = "32")]
const HSIP_CONST_2: u32 = 0x6c796765;
#[cfg(target_pointer_width = "32")]
const HSIP_CONST_3: u32 = 0x74656462;

#[allow(non_snake_case)]
fn SIPROUND(v0: &mut u64, v1: &mut u64, v2: &mut u64, v3: &mut u64) {
    *v0 = v0.wrapping_add(*v1);
    *v1 = v1.rotate_left(13);
    *v1 ^= *v0;
    *v0 = v0.rotate_left(32);
    *v2 = v2.wrapping_add(*v3);
    *v3 = v3.rotate_left(16);
    *v3 ^= *v2;
    *v0 = v0.wrapping_add(*v3);
    *v3 = v3.rotate_left(21);
    *v3 ^= *v0;
    *v2 = v2.wrapping_add(*v1);
    *v1 = v1.rotate_left(17);
    *v1 ^= *v2;
    *v2 = v2.rotate_left(32);
}

#[cfg(target_pointer_width = "32")]
#[allow(non_snake_case)]
fn HSIPROUND(v0: &mut u32, v1: &mut u32, v2: &mut u32, v3: &mut u32) {
    *v0 = v0.wrapping_add(*v1);
    *v1 = v1.rotate_left(5);
    *v1 ^= *v0;
    *v0 = v0.rotate_left(16);
    *v2 = v2.wrapping_add(*v3);
    *v3 = v3.rotate_left(8);
    *v3 ^= *v2;
    *v0 = v0.wrapping_add(*v3);
    *v3 = v3.rotate_left(7);
    *v3 ^= *v0;
    *v2 = v2.wrapping_add(*v1);
    *v1 = v1.rotate_left(13);
    *v1 ^= *v2;
    *v2 = v2.rotate_left(16);
}

fn load_le64(bytes: &[u8]) -> u64 {
    u64::from_le_bytes([
        bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
    ])
}

#[cfg(target_pointer_width = "32")]
fn load_le32(bytes: &[u8]) -> u32 {
    u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
}

fn tail64(bytes: &[u8]) -> u64 {
    let mut value = 0u64;
    for (index, byte) in bytes.iter().enumerate() {
        value |= (*byte as u64) << (index * 8);
    }
    value
}

#[cfg(target_pointer_width = "32")]
fn tail32(bytes: &[u8]) -> u32 {
    let mut value = 0u32;
    for (index, byte) in bytes.iter().enumerate() {
        value |= (*byte as u32) << (index * 8);
    }
    value
}

struct SipState {
    v0: u64,
    v1: u64,
    v2: u64,
    v3: u64,
    b: u64,
}

impl SipState {
    fn new(len: usize, key0: u64, key1: u64) -> Self {
        Self {
            v0: SIP_CONST_0 ^ key0,
            v1: SIP_CONST_1 ^ key1,
            v2: SIP_CONST_2 ^ key0,
            v3: SIP_CONST_3 ^ key1,
            b: (len as u64) << 56,
        }
    }

    #[inline]
    fn round(&mut self) {
        SIPROUND(&mut self.v0, &mut self.v1, &mut self.v2, &mut self.v3);
    }

    fn compress24(&mut self, word: u64) {
        self.v3 ^= word;
        self.round();
        self.round();
        self.v0 ^= word;
    }

    #[cfg(target_pointer_width = "64")]
    fn compress13(&mut self, word: u64) {
        self.v3 ^= word;
        self.round();
        self.v0 ^= word;
    }

    fn finish24(mut self) -> u64 {
        self.v3 ^= self.b;
        self.round();
        self.round();
        self.v0 ^= self.b;
        self.v2 ^= 0xff;
        self.round();
        self.round();
        self.round();
        self.round();
        (self.v0 ^ self.v1) ^ (self.v2 ^ self.v3)
    }

    #[cfg(target_pointer_width = "64")]
    fn finish13(mut self) -> u64 {
        self.v3 ^= self.b;
        self.round();
        self.v0 ^= self.b;
        self.v2 ^= 0xff;
        self.round();
        self.round();
        self.round();
        (self.v0 ^ self.v1) ^ (self.v2 ^ self.v3)
    }
}

fn siphash24_bytes(bytes: &[u8], key0: u64, key1: u64) -> u64 {
    let mut state = SipState::new(bytes.len(), key0, key1);
    let mut chunks = bytes.chunks_exact(8);
    for chunk in &mut chunks {
        state.compress24(load_le64(chunk));
    }
    state.b |= tail64(chunks.remainder());
    state.finish24()
}

#[cfg(target_pointer_width = "64")]
fn siphash13_bytes(bytes: &[u8], key0: u64, key1: u64) -> u64 {
    let mut state = SipState::new(bytes.len(), key0, key1);
    let mut chunks = bytes.chunks_exact(8);
    for chunk in &mut chunks {
        state.compress13(load_le64(chunk));
    }
    state.b |= tail64(chunks.remainder());
    state.finish13()
}

unsafe fn input_bytes<'a>(data: *const c_void, len: usize) -> Option<&'a [u8]> {
    if len == 0 {
        return Some(&[]);
    }
    if data.is_null() {
        return None;
    }
    // SAFETY: The caller inherits the upstream contract that `data` is readable for `len` bytes
    // and stable for the duration of the call. Null non-zero inputs are rejected above.
    Some(unsafe { core::slice::from_raw_parts(data.cast::<u8>(), len) })
}

unsafe fn sip_key(key: *const bindings::siphash_key_t) -> Option<(u64, u64)> {
    if key.is_null() {
        return None;
    }
    // SAFETY: caller provides a valid key under the upstream ABI.
    unsafe { Some(((*key).key[0], (*key).key[1])) }
}

#[cfg(target_pointer_width = "64")]
unsafe fn hsip_key64(key: *const bindings::hsiphash_key_t) -> Option<(u64, u64)> {
    if key.is_null() {
        return None;
    }
    // SAFETY: caller provides a valid key under the upstream ABI.
    unsafe { Some(((*key).key[0] as u64, (*key).key[1] as u64)) }
}

unsafe fn hash_siphash(
    data: *const c_void,
    len: usize,
    key: *const bindings::siphash_key_t,
) -> u64 {
    let Some(bytes) = (unsafe { input_bytes(data, len) }) else {
        return 0;
    };
    let Some((key0, key1)) = (unsafe { sip_key(key) }) else {
        return 0;
    };
    siphash24_bytes(bytes, key0, key1)
}

#[cfg(not(CONFIG_HAVE_EFFICIENT_UNALIGNED_ACCESS))]
/// Compute SipHash2-4 over aligned input.
///
/// # Safety
///
/// `data` must be readable for `len` bytes and `key` must be valid. Alignment is an upstream
/// performance contract; this implementation's explicit byte loading is correct for either case.
#[export]
pub unsafe extern "C" fn __siphash_aligned(
    data: *const c_void,
    len: usize,
    key: *const bindings::siphash_key_t,
) -> u64 {
    unsafe { hash_siphash(data, len, key) }
}

/// Compute SipHash2-4 over possibly unaligned input.
///
/// # Safety
///
/// `data` must be readable for `len` bytes and `key` must be valid.
#[export]
pub unsafe extern "C" fn __siphash_unaligned(
    data: *const c_void,
    len: usize,
    key: *const bindings::siphash_key_t,
) -> u64 {
    unsafe { hash_siphash(data, len, key) }
}

macro_rules! sip_input_impl {
    ($name:ident, $len:expr, $($value:ident),+) => {
        /// Compute SipHash2-4 over the numeric input words.
        ///
        /// # Safety
        ///
        /// `key` must point to a valid SipHash key.
        #[export]
        pub unsafe extern "C" fn $name($($value: u64,)+ key: *const bindings::siphash_key_t) -> u64 {
            let Some((key0, key1)) = (unsafe { sip_key(key) }) else {
                return 0;
            };
            let mut bytes = [0u8; $len];
            let mut offset = 0usize;
            $(
                bytes[offset..offset + 8].copy_from_slice(&$value.to_le_bytes());
                offset += 8;
            )+
            let _ = offset;
            siphash24_bytes(&bytes, key0, key1)
        }
    };
}

sip_input_impl!(siphash_1u64, 8, first);
sip_input_impl!(siphash_2u64, 16, first, second);
sip_input_impl!(siphash_3u64, 24, first, second, third);
sip_input_impl!(siphash_4u64, 32, first, second, third, forth);

/// Compute SipHash2-4 over one u32 input.
///
/// # Safety
///
/// `key` must point to a valid SipHash key.
#[export]
pub unsafe extern "C" fn siphash_1u32(first: u32, key: *const bindings::siphash_key_t) -> u64 {
    let Some((key0, key1)) = (unsafe { sip_key(key) }) else {
        return 0;
    };
    siphash24_bytes(&first.to_le_bytes(), key0, key1)
}

/// Compute SipHash2-4 over three u32 inputs.
///
/// # Safety
///
/// `key` must point to a valid SipHash key.
#[export]
pub unsafe extern "C" fn siphash_3u32(
    first: u32,
    second: u32,
    third: u32,
    key: *const bindings::siphash_key_t,
) -> u64 {
    let Some((key0, key1)) = (unsafe { sip_key(key) }) else {
        return 0;
    };
    let mut bytes = [0u8; 12];
    bytes[0..4].copy_from_slice(&first.to_le_bytes());
    bytes[4..8].copy_from_slice(&second.to_le_bytes());
    bytes[8..12].copy_from_slice(&third.to_le_bytes());
    siphash24_bytes(&bytes, key0, key1)
}

#[cfg(target_pointer_width = "64")]
unsafe fn hash_hsiphash64(
    data: *const c_void,
    len: usize,
    key: *const bindings::hsiphash_key_t,
) -> u32 {
    let Some(bytes) = (unsafe { input_bytes(data, len) }) else {
        return 0;
    };
    let Some((key0, key1)) = (unsafe { hsip_key64(key) }) else {
        return 0;
    };
    siphash13_bytes(bytes, key0, key1) as u32
}

#[cfg(all(
    target_pointer_width = "64",
    not(CONFIG_HAVE_EFFICIENT_UNALIGNED_ACCESS)
))]
/// Compute the 64-bit-build hsiphash over aligned input.
///
/// # Safety
///
/// `data` must be readable for `len` bytes and `key` must be valid.
#[export]
pub unsafe extern "C" fn __hsiphash_aligned(
    data: *const c_void,
    len: usize,
    key: *const bindings::hsiphash_key_t,
) -> u32 {
    unsafe { hash_hsiphash64(data, len, key) }
}

#[cfg(target_pointer_width = "64")]
/// Compute the 64-bit-build hsiphash over possibly unaligned input.
///
/// # Safety
///
/// `data` must be readable for `len` bytes and `key` must be valid.
#[export]
pub unsafe extern "C" fn __hsiphash_unaligned(
    data: *const c_void,
    len: usize,
    key: *const bindings::hsiphash_key_t,
) -> u32 {
    unsafe { hash_hsiphash64(data, len, key) }
}

#[cfg(target_pointer_width = "64")]
fn hsiphash64_inputs(key: *const bindings::hsiphash_key_t, values: &[u32]) -> u32 {
    let Some((key0, key1)) = (unsafe { hsip_key64(key) }) else {
        return 0;
    };
    let mut bytes = [0u8; 16];
    for (index, value) in values.iter().enumerate() {
        bytes[index * 4..index * 4 + 4].copy_from_slice(&value.to_le_bytes());
    }
    siphash13_bytes(&bytes[..values.len() * 4], key0, key1) as u32
}

#[cfg(target_pointer_width = "64")]
/// Compute hsiphash over one u32 input.
///
/// # Safety
///
/// `key` must point to a valid hsiphash key.
#[export]
pub unsafe extern "C" fn hsiphash_1u32(first: u32, key: *const bindings::hsiphash_key_t) -> u32 {
    hsiphash64_inputs(key, &[first])
}

#[cfg(target_pointer_width = "64")]
/// Compute hsiphash over two u32 inputs.
///
/// # Safety
///
/// `key` must point to a valid hsiphash key.
#[export]
pub unsafe extern "C" fn hsiphash_2u32(
    first: u32,
    second: u32,
    key: *const bindings::hsiphash_key_t,
) -> u32 {
    hsiphash64_inputs(key, &[first, second])
}

#[cfg(target_pointer_width = "64")]
/// Compute hsiphash over three u32 inputs.
///
/// # Safety
///
/// `key` must point to a valid hsiphash key.
#[export]
pub unsafe extern "C" fn hsiphash_3u32(
    first: u32,
    second: u32,
    third: u32,
    key: *const bindings::hsiphash_key_t,
) -> u32 {
    hsiphash64_inputs(key, &[first, second, third])
}

#[cfg(target_pointer_width = "64")]
/// Compute hsiphash over four u32 inputs.
///
/// # Safety
///
/// `key` must point to a valid hsiphash key.
#[export]
pub unsafe extern "C" fn hsiphash_4u32(
    first: u32,
    second: u32,
    third: u32,
    forth: u32,
    key: *const bindings::hsiphash_key_t,
) -> u32 {
    hsiphash64_inputs(key, &[first, second, third, forth])
}

#[cfg(target_pointer_width = "32")]
struct HSipState {
    v0: u32,
    v1: u32,
    v2: u32,
    v3: u32,
    b: u32,
}

#[cfg(target_pointer_width = "32")]
impl HSipState {
    fn new(len: usize, key0: u32, key1: u32) -> Self {
        Self {
            v0: key0,
            v1: key1,
            v2: HSIP_CONST_2 ^ key0,
            v3: HSIP_CONST_3 ^ key1,
            b: (len as u32) << 24,
        }
    }

    #[inline]
    fn round(&mut self) {
        HSIPROUND(&mut self.v0, &mut self.v1, &mut self.v2, &mut self.v3);
    }

    fn compress(&mut self, word: u32) {
        self.v3 ^= word;
        self.round();
        self.v0 ^= word;
    }

    fn finish(mut self) -> u32 {
        self.v3 ^= self.b;
        self.round();
        self.v0 ^= self.b;
        self.v2 ^= 0xff;
        self.round();
        self.round();
        self.round();
        self.v1 ^ self.v3
    }
}

#[cfg(target_pointer_width = "32")]
fn hsiphash32_bytes(bytes: &[u8], key0: u32, key1: u32) -> u32 {
    let mut state = HSipState::new(bytes.len(), key0, key1);
    let mut chunks = bytes.chunks_exact(4);
    for chunk in &mut chunks {
        state.compress(load_le32(chunk));
    }
    state.b |= tail32(chunks.remainder());
    state.finish()
}

#[cfg(target_pointer_width = "32")]
unsafe fn hsip_key32(key: *const bindings::hsiphash_key_t) -> Option<(u32, u32)> {
    if key.is_null() {
        return None;
    }
    // SAFETY: caller provides a valid key under the upstream ABI.
    unsafe { Some(((*key).key[0] as u32, (*key).key[1] as u32)) }
}

#[cfg(target_pointer_width = "32")]
unsafe fn hash_hsiphash32(
    data: *const c_void,
    len: usize,
    key: *const bindings::hsiphash_key_t,
) -> u32 {
    let Some(bytes) = (unsafe { input_bytes(data, len) }) else {
        return 0;
    };
    let Some((key0, key1)) = (unsafe { hsip_key32(key) }) else {
        return 0;
    };
    hsiphash32_bytes(bytes, key0, key1)
}

#[cfg(all(
    target_pointer_width = "32",
    not(CONFIG_HAVE_EFFICIENT_UNALIGNED_ACCESS)
))]
/// Compute HalfSipHash1-3 over aligned input.
///
/// # Safety
///
/// `data` must be readable for `len` bytes and `key` must be valid.
#[export]
pub unsafe extern "C" fn __hsiphash_aligned(
    data: *const c_void,
    len: usize,
    key: *const bindings::hsiphash_key_t,
) -> u32 {
    unsafe { hash_hsiphash32(data, len, key) }
}

#[cfg(target_pointer_width = "32")]
/// Compute HalfSipHash1-3 over possibly unaligned input.
///
/// # Safety
///
/// `data` must be readable for `len` bytes and `key` must be valid.
#[export]
pub unsafe extern "C" fn __hsiphash_unaligned(
    data: *const c_void,
    len: usize,
    key: *const bindings::hsiphash_key_t,
) -> u32 {
    unsafe { hash_hsiphash32(data, len, key) }
}

#[cfg(target_pointer_width = "32")]
fn hsiphash32_inputs(key: *const bindings::hsiphash_key_t, values: &[u32]) -> u32 {
    let Some((key0, key1)) = (unsafe { hsip_key32(key) }) else {
        return 0;
    };
    let mut bytes = [0u8; 16];
    for (index, value) in values.iter().enumerate() {
        bytes[index * 4..index * 4 + 4].copy_from_slice(&value.to_le_bytes());
    }
    hsiphash32_bytes(&bytes[..values.len() * 4], key0, key1)
}

#[cfg(target_pointer_width = "32")]
/// Compute HalfSipHash1-3 over one u32 input.
///
/// # Safety
///
/// `key` must point to a valid hsiphash key.
#[export]
pub unsafe extern "C" fn hsiphash_1u32(first: u32, key: *const bindings::hsiphash_key_t) -> u32 {
    hsiphash32_inputs(key, &[first])
}

#[cfg(target_pointer_width = "32")]
/// Compute HalfSipHash1-3 over two u32 inputs.
///
/// # Safety
///
/// `key` must point to a valid hsiphash key.
#[export]
pub unsafe extern "C" fn hsiphash_2u32(
    first: u32,
    second: u32,
    key: *const bindings::hsiphash_key_t,
) -> u32 {
    hsiphash32_inputs(key, &[first, second])
}

#[cfg(target_pointer_width = "32")]
/// Compute HalfSipHash1-3 over three u32 inputs.
///
/// # Safety
///
/// `key` must point to a valid hsiphash key.
#[export]
pub unsafe extern "C" fn hsiphash_3u32(
    first: u32,
    second: u32,
    third: u32,
    key: *const bindings::hsiphash_key_t,
) -> u32 {
    hsiphash32_inputs(key, &[first, second, third])
}

#[cfg(target_pointer_width = "32")]
/// Compute HalfSipHash1-3 over four u32 inputs.
///
/// # Safety
///
/// `key` must point to a valid hsiphash key.
#[export]
pub unsafe extern "C" fn hsiphash_4u32(
    first: u32,
    second: u32,
    third: u32,
    forth: u32,
    key: *const bindings::hsiphash_key_t,
) -> u32 {
    hsiphash32_inputs(key, &[first, second, third, forth])
}

#[cfg(not(CONFIG_HAVE_EFFICIENT_UNALIGNED_ACCESS))]
kernel::export_c_symbol!(__siphash_aligned);
kernel::export_c_symbol!(__siphash_unaligned);
kernel::export_c_symbol!(siphash_1u64);
kernel::export_c_symbol!(siphash_2u64);
kernel::export_c_symbol!(siphash_3u64);
kernel::export_c_symbol!(siphash_4u64);
kernel::export_c_symbol!(siphash_1u32);
kernel::export_c_symbol!(siphash_3u32);

#[cfg(all(
    target_pointer_width = "64",
    not(CONFIG_HAVE_EFFICIENT_UNALIGNED_ACCESS)
))]
kernel::export_c_symbol!(__hsiphash_aligned);
#[cfg(all(
    target_pointer_width = "32",
    not(CONFIG_HAVE_EFFICIENT_UNALIGNED_ACCESS)
))]
kernel::export_c_symbol!(__hsiphash_aligned);
kernel::export_c_symbol!(__hsiphash_unaligned);
kernel::export_c_symbol!(hsiphash_1u32);
kernel::export_c_symbol!(hsiphash_2u32);
kernel::export_c_symbol!(hsiphash_3u32);
kernel::export_c_symbol!(hsiphash_4u32);

struct SiphashModule;

impl kernel::Module for SiphashModule {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(Self)
    }
}

module! {
    type: SiphashModule,
    name: "siphash",
    authors: ["Jason A. Donenfeld", "Linux kernel contributors", "Linux Rust migration contributors"],
    description: "SipHash and HalfSipHash implemented in Rust",
    license: "GPL",
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(siphash_rust)]
mod tests {
    use super::*;

    const SIP_KEY: bindings::siphash_key_t = bindings::siphash_key_t {
        key: [0x0706050403020100, 0x0f0e0d0c0b0a0908],
    };

    #[cfg(target_pointer_width = "64")]
    const HSIP_KEY: bindings::hsiphash_key_t = bindings::hsiphash_key_t {
        key: [0x0706050403020100, 0x0f0e0d0c0b0a0908],
    };

    #[test]
    fn siphash_reference_vectors_match() {
        let mut input = [0u8; 64];
        for (index, byte) in input.iter_mut().enumerate() {
            *byte = index as u8;
        }
        assert_eq!(
            siphash24_bytes(&input[..0], SIP_KEY.key[0], SIP_KEY.key[1]),
            0x726fdb47dd0e0e31
        );
        assert_eq!(
            siphash24_bytes(&input[..8], SIP_KEY.key[0], SIP_KEY.key[1]),
            0x93f5f5799a932462
        );
        assert_eq!(
            siphash24_bytes(&input[..15], SIP_KEY.key[0], SIP_KEY.key[1]),
            0xa129ca6149be45e5
        );
        assert_eq!(
            siphash24_bytes(&input[..63], SIP_KEY.key[0], SIP_KEY.key[1]),
            0x958a324ceb064572
        );
    }

    #[test]
    fn unaligned_abi_matches_reference_vector() {
        let mut input = [0u8; 65];
        for index in 0..64 {
            input[index + 1] = index as u8;
        }
        let hash = unsafe { __siphash_unaligned(input.as_ptr().add(1).cast(), 32, &SIP_KEY) };
        assert_eq!(hash, 0x7127512f72f27cce);
    }

    #[test]
    fn numeric_siphash_variants_match_reference_vectors() {
        assert_eq!(
            unsafe { siphash_1u64(0x0706050403020100, &SIP_KEY) },
            0x93f5f5799a932462
        );
        assert_eq!(
            unsafe { siphash_2u64(0x0706050403020100, 0x0f0e0d0c0b0a0908, &SIP_KEY) },
            0x3f2acc7f57c29bdb
        );
        assert_eq!(
            unsafe { siphash_1u32(0x03020100, &SIP_KEY) },
            0xcf2794e0277187b7
        );
        assert_eq!(
            unsafe { siphash_3u32(0x03020100, 0x07060504, 0x0b0a0908, &SIP_KEY) },
            0x751e8fbc860ee5fb
        );
    }

    #[cfg(target_pointer_width = "64")]
    #[test]
    fn hsiphash_reference_vectors_match_on_64_bit() {
        let mut input = [0u8; 64];
        for (index, byte) in input.iter_mut().enumerate() {
            *byte = index as u8;
        }
        assert_eq!(
            siphash13_bytes(&input[..0], HSIP_KEY.key[0] as u64, HSIP_KEY.key[1] as u64) as u32,
            0x050fc4dc
        );
        assert_eq!(
            siphash13_bytes(&input[..8], HSIP_KEY.key[0] as u64, HSIP_KEY.key[1] as u64) as u32,
            0x8d299a8e
        );
        assert_eq!(unsafe { hsiphash_1u32(0x03020100, &HSIP_KEY) }, 0x88d38328);
        assert_eq!(
            unsafe { hsiphash_2u32(0x03020100, 0x07060504, &HSIP_KEY) },
            0x8d299a8e
        );
    }
}
