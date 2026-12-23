// SPDX-License-Identifier: GPL-2.0
//! Pure-Rust migration of Linux 7.3.7 lib/hweight.c — exact transcription.
//! No C fallback implementation, no C export shim. Pure bit-parallel
//! population-count computation; zero kernel-service dependencies.
//!
//! Config matrix transcribed exactly: CONFIG_ARCH_HAS_FAST_MULTIPLIER selects
//! the multiply finalize branch per width; __sw_hweight64 additionally depends
//! on BITS_PER_LONG (the tree is x86_64-only, and the 32-bit branch is kept
//! behind cfg exactly as upstream).

use kernel::ffi::{c_uint, c_ulong};
use kernel::prelude::*;

/// Hamming weight of a 32-bit word — exact upstream SWAR algorithm.
///
/// This function has no pointer, lifetime, aliasing, or concurrency requirements.
#[no_mangle]
pub unsafe extern "C" fn __sw_hweight32(w: c_uint) -> c_uint {
    let result: c_uint;
    #[cfg(CONFIG_ARCH_HAS_FAST_MULTIPLIER = "y")]
    {
        let mut w = w;
        w = w.wrapping_sub((w >> 1) & 0x55555555);
        w = (w & 0x33333333).wrapping_add((w >> 2) & 0x33333333);
        w = w.wrapping_add(w >> 4) & 0x0f0f0f0f;
        result = w.wrapping_mul(0x01010101) >> 24;
    }
    #[cfg(not(CONFIG_ARCH_HAS_FAST_MULTIPLIER = "y"))]
    {
        let mut res = w.wrapping_sub((w >> 1) & 0x55555555);
        res = (res & 0x33333333).wrapping_add((res >> 2) & 0x33333333);
        res = res.wrapping_add(res >> 4) & 0x0F0F0F0F;
        res = res.wrapping_add(res >> 8);
        result = res.wrapping_add(res >> 16) & 0x000000FF;
    }
    result
}
kernel::export_c_symbol!(__sw_hweight32);

/// Hamming weight of a 16-bit word — exact upstream SWAR algorithm.
///
/// This function has no pointer, lifetime, aliasing, or concurrency requirements.
#[no_mangle]
pub unsafe extern "C" fn __sw_hweight16(w: c_uint) -> c_uint {
    let mut res = w.wrapping_sub((w >> 1) & 0x5555);
    res = (res & 0x3333).wrapping_add((res >> 2) & 0x3333);
    res = res.wrapping_add(res >> 4) & 0x0F0F;
    res.wrapping_add(res >> 8) & 0x00FF
}
kernel::export_c_symbol!(__sw_hweight16);

/// Hamming weight of an 8-bit word — exact upstream SWAR algorithm.
///
/// This function has no pointer, lifetime, aliasing, or concurrency requirements.
#[no_mangle]
pub unsafe extern "C" fn __sw_hweight8(w: c_uint) -> c_uint {
    let mut res = w.wrapping_sub((w >> 1) & 0x55);
    res = (res & 0x33).wrapping_add((res >> 2) & 0x33);
    res.wrapping_add(res >> 4) & 0x0F
}
kernel::export_c_symbol!(__sw_hweight8);

/// Hamming weight of a 64-bit word — exact upstream SWAR algorithm.
///
/// This function has no pointer, lifetime, aliasing, or concurrency requirements.
#[no_mangle]
pub unsafe extern "C" fn __sw_hweight64(w: u64) -> c_ulong {
    let result: c_ulong;
    #[cfg(target_pointer_width = "32")]
    {
        result = unsafe {
            (__sw_hweight32((w >> 32) as c_uint) + __sw_hweight32(w as c_uint)) as c_ulong
        };
    }
    #[cfg(not(target_pointer_width = "32"))]
    {
        #[cfg(CONFIG_ARCH_HAS_FAST_MULTIPLIER = "y")]
        {
            let mut w = w;
            w = w.wrapping_sub((w >> 1) & 0x5555555555555555u64);
            w = (w & 0x3333333333333333u64).wrapping_add((w >> 2) & 0x3333333333333333u64);
            w = w.wrapping_add(w >> 4) & 0x0f0f0f0f0f0f0f0fu64;
            result = (w.wrapping_mul(0x0101010101010101u64) >> 56) as c_ulong;
        }
        #[cfg(not(CONFIG_ARCH_HAS_FAST_MULTIPLIER = "y"))]
        {
            let mut res = w.wrapping_sub((w >> 1) & 0x5555555555555555u64);
            res = (res & 0x3333333333333333u64).wrapping_add((res >> 2) & 0x3333333333333333u64);
            res = res.wrapping_add(res >> 4) & 0x0F0F0F0F0F0F0F0Fu64;
            res = res.wrapping_add(res >> 8);
            res = res.wrapping_add(res >> 16);
            result = (res.wrapping_add(res >> 32) & 0x00000000000000FFu64) as c_ulong;
        }
    }
    result
}
kernel::export_c_symbol!(__sw_hweight64);

struct HweightModule;

impl kernel::Module for HweightModule {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(Self)
    }
}

module! {
    type: HweightModule,
    name: "hweight",
    authors: ["Linux kernel contributors", "Linux Rust migration contributors"],
    description: "Hamming weight helpers implemented in Rust",
    license: "GPL",
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(hweight_rust)]
mod tests {
    use super::*;

    #[test]
    fn hweight32_reference_vectors() {
        let cases: [(c_uint, c_uint); 10] = [
            (0, 0),
            (1, 1),
            (0xffffffff, 32),
            (0x80000000, 1),
            (0x55555555, 16),
            (0xaaaaaaaa, 16),
            (0x01010101, 4),
            (0x12345678, 13),
            (0xdeadbeef, 24),
            (0x0f0f0f0f, 16),
        ];
        for (w, expect) in cases {
            assert_eq!(unsafe { __sw_hweight32(w) }, expect);
        }
    }

    #[test]
    fn hweight16_reference_vectors() {
        let cases: [(c_uint, c_uint); 6] = [
            (0, 0),
            (1, 1),
            (0xffff, 16),
            (0x8000, 1),
            (0x5555, 8),
            (0x1234, 5),
        ];
        for (w, expect) in cases {
            assert_eq!(unsafe { __sw_hweight16(w) }, expect);
        }
    }

    #[test]
    fn hweight8_reference_vectors() {
        let cases: [(c_uint, c_uint); 5] = [(0, 0), (1, 1), (0xff, 8), (0x80, 1), (0x55, 4)];
        for (w, expect) in cases {
            assert_eq!(unsafe { __sw_hweight8(w) }, expect);
        }
    }

    #[test]
    fn hweight64_reference_vectors() {
        let cases: [(u64, c_ulong); 9] = [
            (0, 0),
            (1, 1),
            (0xffffffffffffffff, 64),
            (0x8000000000000000, 1),
            (0x5555555555555555, 32),
            (0x0101010101010101, 8),
            (0x123456789abcdef0, 32),
            (0xffffffff, 32),
            (0xffffffff00000000, 32),
        ];
        for (w, expect) in cases {
            assert_eq!(unsafe { __sw_hweight64(w) }, expect);
        }
    }

    #[test]
    fn hweight64_matches_dual32_decomposition() {
        /* the BITS_PER_LONG==32 upstream branch defines hweight64 as the sum of
         * the two halfword hweight32 applications — verify equivalence holds for
         * the 64-bit direct algorithm across structured inputs */
        for w in [0x123456789abcdef0u64, 0xffffffffffffffff, 0xdeadbeefcafebabe, 1] {
            let dual = unsafe {
                __sw_hweight32((w >> 32) as c_uint) + __sw_hweight32(w as c_uint)
            } as c_ulong;
            assert_eq!(unsafe { __sw_hweight64(w) }, dual);
        }
    }
}
