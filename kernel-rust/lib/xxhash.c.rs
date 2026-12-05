// SPDX-License-Identifier: GPL-2.0-only OR BSD-2-Clause

//! Pure-Rust implementation of Linux's xxHash library operations.
//!
//! This preserves the upstream arithmetic, little-endian input encoding,
//! state layout, error behavior, ABI, and exports of `lib/xxhash.c`. No C
//! fallback implementation or C export shim is used.

use kernel::bindings;
use kernel::ffi::{c_int, c_void};
use kernel::prelude::*;

const PRIME32_1: u32 = 2654435761;
const PRIME32_2: u32 = 2246822519;
const PRIME32_3: u32 = 3266489917;
const PRIME32_4: u32 = 668265263;
const PRIME32_5: u32 = 374761393;

const PRIME64_1: u64 = 11400714785074694791;
const PRIME64_2: u64 = 14029467366897019727;
const PRIME64_3: u64 = 1609587929392839161;
const PRIME64_4: u64 = 9650029242287828579;
const PRIME64_5: u64 = 2870177450012600261;

#[inline(always)]
unsafe fn read_le32(p: *const u8) -> u32 {
    // SAFETY: caller guarantees the pointed word is readable; read_unaligned
    // encodes the same byte sequence independently of alignment.
    u32::from_le(unsafe { p.cast::<u32>().read_unaligned() })
}

#[inline(always)]
unsafe fn read_le64(p: *const u8) -> u64 {
    // SAFETY: caller guarantees the pointed word is readable; read_unaligned
    // encodes the same byte sequence independently of alignment.
    u64::from_le(unsafe { p.cast::<u64>().read_unaligned() })
}

#[inline(always)]
fn xxh32_round(seed: u32, input: u32) -> u32 {
    seed.wrapping_add(input.wrapping_mul(PRIME32_2))
        .rotate_left(13)
        .wrapping_mul(PRIME32_1)
}

#[inline(always)]
fn xxh64_round(acc: u64, input: u64) -> u64 {
    acc.wrapping_add(input.wrapping_mul(PRIME64_2))
        .rotate_left(31)
        .wrapping_mul(PRIME64_1)
}

#[inline(always)]
fn xxh64_merge_round(acc: u64, val: u64) -> u64 {
    (acc ^ xxh64_round(0, val))
        .wrapping_mul(PRIME64_1)
        .wrapping_add(PRIME64_4)
}

/// Calculate the 32-bit xxHash of `len` bytes at `input`.
///
/// # Safety
///
/// `input` must designate `len` readable bytes. Unlike the streaming update
/// API, upstream does not special-case a null pointer for zero length.
#[export]
pub unsafe extern "C" fn xxh32(input: *const c_void, len: usize, seed: u32) -> u32 {
    let mut p = input.cast::<u8>();
    let b_end = unsafe { p.add(len) };
    let mut h32;

    if len >= 16 {
        let limit = unsafe { b_end.sub(16) };
        let mut v1 = seed.wrapping_add(PRIME32_1).wrapping_add(PRIME32_2);
        let mut v2 = seed.wrapping_add(PRIME32_2);
        let mut v3 = seed;
        let mut v4 = seed.wrapping_sub(PRIME32_1);

        loop {
            v1 = xxh32_round(v1, unsafe { read_le32(p) });
            p = unsafe { p.add(4) };
            v2 = xxh32_round(v2, unsafe { read_le32(p) });
            p = unsafe { p.add(4) };
            v3 = xxh32_round(v3, unsafe { read_le32(p) });
            p = unsafe { p.add(4) };
            v4 = xxh32_round(v4, unsafe { read_le32(p) });
            p = unsafe { p.add(4) };
            if p > limit { break; }
        }

        h32 = v1.rotate_left(1)
            .wrapping_add(v2.rotate_left(7))
            .wrapping_add(v3.rotate_left(12))
            .wrapping_add(v4.rotate_left(18));
    } else {
        h32 = seed.wrapping_add(PRIME32_5);
    }

    h32 = h32.wrapping_add(len as u32);

    while unsafe { p.add(4) } <= b_end {
        h32 = h32.wrapping_add(unsafe { read_le32(p) }.wrapping_mul(PRIME32_3));
        h32 = h32.rotate_left(17).wrapping_mul(PRIME32_4);
        p = unsafe { p.add(4) };
    }
    while p < b_end {
        h32 = h32.wrapping_add((unsafe { *p } as u32).wrapping_mul(PRIME32_5));
        h32 = h32.rotate_left(11).wrapping_mul(PRIME32_1);
        p = unsafe { p.add(1) };
    }

    h32 ^= h32 >> 15;
    h32 = h32.wrapping_mul(PRIME32_2);
    h32 ^= h32 >> 13;
    h32 = h32.wrapping_mul(PRIME32_3);
    h32 ^ (h32 >> 16)
}

/// Calculate the 64-bit xxHash of `len` bytes at `input`.
///
/// # Safety
///
/// `input` must designate `len` readable bytes.
#[export]
pub unsafe extern "C" fn xxh64(input: *const c_void, len: usize, seed: u64) -> u64 {
    let mut p = input.cast::<u8>();
    let b_end = unsafe { p.add(len) };
    let mut h64;

    if len >= 32 {
        let limit = unsafe { b_end.sub(32) };
        let mut v1 = seed.wrapping_add(PRIME64_1).wrapping_add(PRIME64_2);
        let mut v2 = seed.wrapping_add(PRIME64_2);
        let mut v3 = seed;
        let mut v4 = seed.wrapping_sub(PRIME64_1);
        loop {
            v1 = xxh64_round(v1, unsafe { read_le64(p) });
            p = unsafe { p.add(8) };
            v2 = xxh64_round(v2, unsafe { read_le64(p) });
            p = unsafe { p.add(8) };
            v3 = xxh64_round(v3, unsafe { read_le64(p) });
            p = unsafe { p.add(8) };
            v4 = xxh64_round(v4, unsafe { read_le64(p) });
            p = unsafe { p.add(8) };
            if p > limit { break; }
        }
        h64 = v1.rotate_left(1)
            .wrapping_add(v2.rotate_left(7))
            .wrapping_add(v3.rotate_left(12))
            .wrapping_add(v4.rotate_left(18));
        h64 = xxh64_merge_round(h64, v1);
        h64 = xxh64_merge_round(h64, v2);
        h64 = xxh64_merge_round(h64, v3);
        h64 = xxh64_merge_round(h64, v4);
    } else {
        h64 = seed.wrapping_add(PRIME64_5);
    }

    h64 = h64.wrapping_add(len as u64);
    while unsafe { p.add(8) } <= b_end {
        let k1 = xxh64_round(0, unsafe { read_le64(p) });
        h64 ^= k1;
        h64 = h64.rotate_left(27).wrapping_mul(PRIME64_1).wrapping_add(PRIME64_4);
        p = unsafe { p.add(8) };
    }
    if unsafe { p.add(4) } <= b_end {
        h64 ^= (unsafe { read_le32(p) } as u64).wrapping_mul(PRIME64_1);
        h64 = h64.rotate_left(23).wrapping_mul(PRIME64_2).wrapping_add(PRIME64_3);
        p = unsafe { p.add(4) };
    }
    while p < b_end {
        h64 ^= (unsafe { *p } as u64).wrapping_mul(PRIME64_5);
        h64 = h64.rotate_left(11).wrapping_mul(PRIME64_1);
        p = unsafe { p.add(1) };
    }

    h64 ^= h64 >> 33;
    h64 = h64.wrapping_mul(PRIME64_2);
    h64 ^= h64 >> 29;
    h64 = h64.wrapping_mul(PRIME64_3);
    h64 ^ (h64 >> 32)
}

/// Reset streaming xxh64 state.
///
/// # Safety
///
/// `state` must be valid writable `struct xxh64_state` storage.
#[export]
pub unsafe extern "C" fn xxh64_reset(state: *mut bindings::xxh64_state, seed: u64) {
    // SAFETY: valid state storage; every field is overwritten and padding, if
    // any in the C representation, need not be preserved because the public ABI
    // treats the object as opaque private state.
    unsafe {
        core::ptr::write(state, bindings::xxh64_state {
            total_len: 0,
            v1: seed.wrapping_add(PRIME64_1).wrapping_add(PRIME64_2),
            v2: seed.wrapping_add(PRIME64_2),
            v3: seed,
            v4: seed.wrapping_sub(PRIME64_1),
            mem64: [0; 4],
            memsize: 0,
        });
    }
}

/// Update streaming xxh64 state.
///
/// # Safety
///
/// `state` must be valid and `input` must designate `len` readable bytes.
#[export]
pub unsafe extern "C" fn xxh64_update(
    state: *mut bindings::xxh64_state,
    input: *const c_void,
    len: usize,
) -> c_int {
    if input.is_null() {
        return -(bindings::EINVAL as c_int);
    }
    let s = unsafe { &mut *state };
    let mut p = input.cast::<u8>();
    let b_end = unsafe { p.add(len) };
    s.total_len = s.total_len.wrapping_add(len as u64);

    if s.memsize as usize + len < 32 {
        unsafe {
            core::ptr::copy_nonoverlapping(
                p,
                s.mem64.as_mut_ptr().cast::<u8>().add(s.memsize as usize),
                len,
            );
        }
        s.memsize = s.memsize.wrapping_add(len as u32);
        return 0;
    }

    if s.memsize != 0 {
        let fill = 32 - s.memsize as usize;
        unsafe {
            core::ptr::copy_nonoverlapping(
                p,
                s.mem64.as_mut_ptr().cast::<u8>().add(s.memsize as usize),
                fill,
            );
        }
        let words = s.mem64.as_ptr().cast::<u8>();
        s.v1 = xxh64_round(s.v1, unsafe { read_le64(words) });
        s.v2 = xxh64_round(s.v2, unsafe { read_le64(words.add(8)) });
        s.v3 = xxh64_round(s.v3, unsafe { read_le64(words.add(16)) });
        s.v4 = xxh64_round(s.v4, unsafe { read_le64(words.add(24)) });
        p = unsafe { p.add(fill) };
        s.memsize = 0;
    }

    if unsafe { p.add(32) } <= b_end {
        let limit = unsafe { b_end.sub(32) };
        let (mut v1, mut v2, mut v3, mut v4) = (s.v1, s.v2, s.v3, s.v4);
        loop {
            v1 = xxh64_round(v1, unsafe { read_le64(p) });
            p = unsafe { p.add(8) };
            v2 = xxh64_round(v2, unsafe { read_le64(p) });
            p = unsafe { p.add(8) };
            v3 = xxh64_round(v3, unsafe { read_le64(p) });
            p = unsafe { p.add(8) };
            v4 = xxh64_round(v4, unsafe { read_le64(p) });
            p = unsafe { p.add(8) };
            if p > limit { break; }
        }
        (s.v1, s.v2, s.v3, s.v4) = (v1, v2, v3, v4);
    }

    if p < b_end {
        let rem = unsafe { b_end.offset_from(p) } as usize;
        unsafe { core::ptr::copy_nonoverlapping(p, s.mem64.as_mut_ptr().cast::<u8>(), rem) };
        s.memsize = rem as u32;
    }
    0
}

/// Produce the current streaming xxh64 digest.
///
/// # Safety
///
/// `state` must be valid initialized xxh64 state.
#[export]
pub unsafe extern "C" fn xxh64_digest(state: *const bindings::xxh64_state) -> u64 {
    let s = unsafe { &*state };
    let mut p = s.mem64.as_ptr().cast::<u8>();
    let b_end = unsafe { p.add(s.memsize as usize) };
    let mut h64 = if s.total_len >= 32 {
        let mut h = s.v1.rotate_left(1)
            .wrapping_add(s.v2.rotate_left(7))
            .wrapping_add(s.v3.rotate_left(12))
            .wrapping_add(s.v4.rotate_left(18));
        h = xxh64_merge_round(h, s.v1);
        h = xxh64_merge_round(h, s.v2);
        h = xxh64_merge_round(h, s.v3);
        xxh64_merge_round(h, s.v4)
    } else {
        s.v3.wrapping_add(PRIME64_5)
    };

    h64 = h64.wrapping_add(s.total_len);
    while unsafe { p.add(8) } <= b_end {
        let k1 = xxh64_round(0, unsafe { read_le64(p) });
        h64 ^= k1;
        h64 = h64.rotate_left(27).wrapping_mul(PRIME64_1).wrapping_add(PRIME64_4);
        p = unsafe { p.add(8) };
    }
    if unsafe { p.add(4) } <= b_end {
        h64 ^= (unsafe { read_le32(p) } as u64).wrapping_mul(PRIME64_1);
        h64 = h64.rotate_left(23).wrapping_mul(PRIME64_2).wrapping_add(PRIME64_3);
        p = unsafe { p.add(4) };
    }
    while p < b_end {
        h64 ^= (unsafe { *p } as u64).wrapping_mul(PRIME64_5);
        h64 = h64.rotate_left(11).wrapping_mul(PRIME64_1);
        p = unsafe { p.add(1) };
    }
    h64 ^= h64 >> 33;
    h64 = h64.wrapping_mul(PRIME64_2);
    h64 ^= h64 >> 29;
    h64 = h64.wrapping_mul(PRIME64_3);
    h64 ^ (h64 >> 32)
}

kernel::export_c_symbol!(xxh32);
kernel::export_c_symbol!(xxh64);
kernel::export_c_symbol!(xxh64_reset);
kernel::export_c_symbol!(xxh64_update);
kernel::export_c_symbol!(xxh64_digest);

struct XxhashModule;
impl kernel::Module for XxhashModule {
    fn init(_module: &'static ThisModule) -> Result<Self> { Ok(Self) }
}
module! {
    type: XxhashModule,
    name: "xxhash",
    authors: ["Yann Collet", "Linux kernel contributors", "Linux Rust migration contributors"],
    description: "xxHash implemented in Rust",
    license: "Dual BSD/GPL",
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(xxhash_rust)]
mod tests {
    use super::*;

    #[test]
    fn one_shot_reference_vectors_match() {
        let abc = b"abc";
        assert_eq!(unsafe { xxh32(abc.as_ptr().cast(), 0, 0) }, 0x02cc5d05);
        assert_eq!(unsafe { xxh32(abc.as_ptr().cast(), 3, 0) }, 0x32d153ff);
        assert_eq!(unsafe { xxh64(abc.as_ptr().cast(), 0, 0) }, 0xef46db3751d8e999);
        assert_eq!(unsafe { xxh64(abc.as_ptr().cast(), 3, 0) }, 0x44bc2cf5ad770999);
    }

    #[test]
    fn streaming_matches_one_shot_across_chunk_boundaries() {
        let mut data = [0u8; 257];
        for (i, b) in data.iter_mut().enumerate() { *b = (i as u32).wrapping_mul(131) as u8; }
        for len in [0usize, 1, 3, 4, 8, 15, 16, 31, 32, 33, 64, 97, 256] {
            let expected = unsafe { xxh64(data.as_ptr().cast(), len, 0x123456789abcdef0) };
            for chunk in [1usize, 2, 7, 31, 32, 63] {
                let mut st = bindings::xxh64_state { total_len:0,v1:0,v2:0,v3:0,v4:0,mem64:[0;4],memsize:0 };
                unsafe { xxh64_reset(&mut st, 0x123456789abcdef0) };
                let mut off = 0;
                while off < len {
                    let n = chunk.min(len - off);
                    assert_eq!(unsafe { xxh64_update(&mut st, data.as_ptr().add(off).cast(), n) }, 0);
                    off += n;
                }
                assert_eq!(unsafe { xxh64_digest(&st) }, expected);
            }
        }
    }

    #[test]
    fn update_null_is_einval_and_unaligned_input_is_exact() {
        let mut raw = [0u8; 80];
        for (i,b) in raw.iter_mut().enumerate() { *b = (i * 17 + 3) as u8; }
        let mut st = bindings::xxh64_state { total_len:0,v1:0,v2:0,v3:0,v4:0,mem64:[0;4],memsize:0 };
        unsafe { xxh64_reset(&mut st, 0) };
        assert_eq!(unsafe { xxh64_update(&mut st, core::ptr::null(), 0) }, -(bindings::EINVAL as c_int));
        for off in 0..8usize {
            let len = 48usize;
            let direct = unsafe { xxh64(raw.as_ptr().add(off).cast(), len, 42) };
            unsafe { xxh64_reset(&mut st, 42) };
            assert_eq!(unsafe { xxh64_update(&mut st, raw.as_ptr().add(off).cast(), len) }, 0);
            assert_eq!(unsafe { xxh64_digest(&st) }, direct);
        }
    }
}
