// SPDX-License-Identifier: GPL-2.0-only

//! Rust implementation of Linux's count-leading/count-trailing-zero compiler-support helpers.
//!
//! Upstream exports these symbols with ELF weak linkage so that an architecture-specific strong
//! definition can replace the generic implementation at link time. Rust stable linkage cannot
//! express a weak function definition, and the kernel's `-Zallow-features` list does not permit the
//! unstable `linkage` feature. The implementation therefore uses hidden unmangled Rust functions
//! plus declarative `global_asm!` ELF metadata (`.weak`/`.set`) that creates the exact weak alias
//! symbols. The metadata contains no executable assembly, no C fallback implementation, and no C
//! export shim.
//!
//! The bit algorithms deliberately avoid Rust's `leading_zeros()` and `trailing_zeros()` methods:
//! on targets without native instructions those intrinsics may be lowered as calls to these very
//! compiler-support symbols, which would make the generic definitions self-recursive.

use kernel::prelude::*;

/// Return the zero-based index of a single set bit in a 32-bit power of two.
///
/// This uses only masks and conditional selects. In particular, it does not lower to a `cttz`
/// intrinsic that could recursively depend on `__ctzsi2` on targets with no native instruction.
fn bit_index32(bit: u32) -> u32 {
    let mut index = 0;
    index |= if bit & 0xffff_0000 != 0 { 16 } else { 0 };
    index |= if bit & 0xff00_ff00 != 0 { 8 } else { 0 };
    index |= if bit & 0xf0f0_f0f0 != 0 { 4 } else { 0 };
    index |= if bit & 0xcccc_cccc != 0 { 2 } else { 0 };
    index |= if bit & 0xaaaa_aaaa != 0 { 1 } else { 0 };
    index
}

/// Return the zero-based index of a single set bit in a 64-bit power of two.
fn bit_index64(bit: u64) -> u32 {
    let mut index = 0;
    index |= if bit & 0xffff_ffff_0000_0000 != 0 {
        32
    } else {
        0
    };
    index |= if bit & 0xffff_0000_ffff_0000 != 0 {
        16
    } else {
        0
    };
    index |= if bit & 0xff00_ff00_ff00_ff00 != 0 {
        8
    } else {
        0
    };
    index |= if bit & 0xf0f0_f0f0_f0f0_f0f0 != 0 {
        4
    } else {
        0
    };
    index |= if bit & 0xcccc_cccc_cccc_cccc != 0 {
        2
    } else {
        0
    };
    index |= if bit & 0xaaaa_aaaa_aaaa_aaaa != 0 {
        1
    } else {
        0
    };
    index
}

fn ctz32_impl(val: i32) -> i32 {
    let x = val as u32;
    if x == 0 {
        // A zero input is outside the defined upstream `__ffs()`/compiler-builtin domain. Keep a
        // deterministic result rather than depending on undefined behavior.
        return 32;
    }
    let lowest = x & x.wrapping_neg();
    bit_index32(lowest) as i32
}

fn clz32_impl(val: i32) -> i32 {
    let mut x = val as u32;
    if x == 0 {
        return 32;
    }

    x |= x >> 1;
    x |= x >> 2;
    x |= x >> 4;
    x |= x >> 8;
    x |= x >> 16;
    let highest = x ^ (x >> 1);
    (31 - bit_index32(highest)) as i32
}

fn ctz64_impl(val: u64) -> i32 {
    if val == 0 {
        // As in the 32-bit helper, zero is outside the defined upstream input domain.
        return 64;
    }
    let lowest = val & val.wrapping_neg();
    bit_index64(lowest) as i32
}

fn clz64_impl(val: u64) -> i32 {
    let mut x = val;
    if x == 0 {
        return 64;
    }

    x |= x >> 1;
    x |= x >> 2;
    x |= x >> 4;
    x |= x >> 8;
    x |= x >> 16;
    x |= x >> 32;
    let highest = x ^ (x >> 1);
    (63 - bit_index64(highest)) as i32
}

/// Hidden Rust implementation backing the weak `__ctzsi2` alias.
///
/// This function has no pointer, lifetime, aliasing, or concurrency requirements.
#[no_mangle]
pub unsafe extern "C" fn rust_ctzsi2_impl(val: i32) -> i32 {
    ctz32_impl(val)
}

/// Hidden Rust implementation backing the weak `__clzsi2` alias.
///
/// This function has no pointer, lifetime, aliasing, or concurrency requirements.
#[no_mangle]
pub unsafe extern "C" fn rust_clzsi2_impl(val: i32) -> i32 {
    clz32_impl(val)
}

/// Hidden Rust implementation backing the weak `__clzdi2` alias.
///
/// This function has no pointer, lifetime, aliasing, or concurrency requirements.
#[no_mangle]
pub unsafe extern "C" fn rust_clzdi2_impl(val: u64) -> i32 {
    clz64_impl(val)
}

/// Hidden Rust implementation backing the weak `__ctzdi2` alias.
///
/// This function has no pointer, lifetime, aliasing, or concurrency requirements.
#[no_mangle]
pub unsafe extern "C" fn rust_ctzdi2_impl(val: u64) -> i32 {
    ctz64_impl(val)
}

// Emit ELF linkage metadata equivalent to upstream's `__weak` function definitions. The aliases
// have the same section, value, size, and type as their Rust implementations. If an architecture
// object supplies a strong definition, normal ELF link resolution selects that strong definition;
// the export entries below contain relocations against the public weak names and therefore follow
// the same override behavior as upstream C.
core::arch::global_asm!(
    ".hidden rust_ctzsi2_impl",
    ".weak __ctzsi2",
    ".set __ctzsi2, rust_ctzsi2_impl",
    ".hidden rust_clzsi2_impl",
    ".weak __clzsi2",
    ".set __clzsi2, rust_clzsi2_impl",
    ".hidden rust_clzdi2_impl",
    ".weak __clzdi2",
    ".set __clzdi2, rust_clzdi2_impl",
    ".hidden rust_ctzdi2_impl",
    ".weak __ctzdi2",
    ".set __ctzdi2, rust_ctzdi2_impl",
);

kernel::export_c_symbol!(__ctzsi2);
kernel::export_c_symbol!(__clzsi2);
kernel::export_c_symbol!(__clzdi2);
kernel::export_c_symbol!(__ctzdi2);

struct ClzCtzModule;

impl kernel::Module for ClzCtzModule {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(Self)
    }
}

module! {
    type: ClzCtzModule,
    name: "clz_ctz",
    authors: ["Chanho Min <chanho.min@lge.com>", "Linux Rust migration contributors"],
    description: "Count leading/trailing zeros compiler helpers implemented in Rust",
    license: "GPL",
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(clz_ctz_rust)]
mod tests {
    use super::*;

    #[test]
    fn ctz32_matches_reference_vectors() {
        assert_eq!(ctz32_impl(1), 0);
        assert_eq!(ctz32_impl(2), 1);
        assert_eq!(ctz32_impl(0x8000), 15);
        assert_eq!(ctz32_impl(0x0001_0000), 16);
        assert_eq!(ctz32_impl(i32::MIN), 31);
        assert_eq!(ctz32_impl(-2), 1);
        assert_eq!(ctz32_impl(-1), 0);
    }

    #[test]
    fn clz32_matches_reference_vectors() {
        assert_eq!(clz32_impl(0), 32);
        assert_eq!(clz32_impl(1), 31);
        assert_eq!(clz32_impl(2), 30);
        assert_eq!(clz32_impl(0x7fff_ffff), 1);
        assert_eq!(clz32_impl(i32::MIN), 0);
        assert_eq!(clz32_impl(-1), 0);
    }

    #[test]
    fn ctz64_matches_reference_vectors() {
        assert_eq!(ctz64_impl(1), 0);
        assert_eq!(ctz64_impl(2), 1);
        assert_eq!(ctz64_impl(0x0000_0001_0000_0000), 32);
        assert_eq!(ctz64_impl(0x8000_0000_0000_0000), 63);
        assert_eq!(ctz64_impl(u64::MAX), 0);
    }

    #[test]
    fn clz64_matches_reference_vectors() {
        assert_eq!(clz64_impl(0), 64);
        assert_eq!(clz64_impl(1), 63);
        assert_eq!(clz64_impl(2), 62);
        assert_eq!(clz64_impl(0x0000_0001_0000_0000), 31);
        assert_eq!(clz64_impl(0x8000_0000_0000_0000), 0);
        assert_eq!(clz64_impl(u64::MAX), 0);
    }

    #[test]
    fn bit_index_helpers_cover_every_bit() {
        for bit in 0..32 {
            assert_eq!(bit_index32(1u32 << bit), bit);
        }
        for bit in 0..64 {
            assert_eq!(bit_index64(1u64 << bit), bit);
        }
    }
}
