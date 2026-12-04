// SPDX-License-Identifier: GPL-2.0

//! Rust implementation of Linux's packed-BCD conversion helpers.
//!
//! The implementation preserves the upstream arithmetic exactly, including wrapping 32-bit
//! multiplication/truncation behavior for out-of-range `_bin2bcd` inputs. No C fallback
//! implementation or C export shim is used.

use kernel::prelude::*;

/// Convert a packed BCD byte to binary using the upstream bit operations.
#[export]
pub extern "C" fn _bcd2bin(val: u8) -> u32 {
    u32::from(val & 0x0f) + u32::from(val >> 4) * 10
}

/// Convert binary to packed BCD using the upstream constant-time reciprocal multiplication.
///
/// Multiplication intentionally wraps as `unsigned int` arithmetic does in C; the returned byte
/// intentionally truncates to `unsigned char`.
#[export]
pub extern "C" fn _bin2bcd(val: u32) -> u8 {
    let t = val.wrapping_mul(103) >> 10;
    ((t << 4) | val.wrapping_sub(t.wrapping_mul(10))) as u8
}

kernel::export_c_symbol!(_bcd2bin);
kernel::export_c_symbol!(_bin2bcd);

struct BcdModule;

impl kernel::Module for BcdModule {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(Self)
    }
}

module! {
    type: BcdModule,
    name: "bcd",
    authors: ["Linux kernel contributors", "Linux Rust migration contributors"],
    description: "Packed BCD conversion helpers implemented in Rust",
    license: "GPL",
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(bcd_rust)]
mod tests {
    use super::*;

    #[test]
    fn reference_and_boundary_vectors_match() {
        for (bcd, binary) in [
            (0x00u8, 0u32),
            (0x09, 9),
            (0x10, 10),
            (0x42, 42),
            (0x99, 99),
        ] {
            assert_eq!(_bcd2bin(bcd), binary);
            assert_eq!(_bin2bcd(binary), bcd);
        }
        assert_eq!(_bcd2bin(0xff), 165);
    }

    #[test]
    fn wrapping_out_of_range_inputs_match_c_unsigned_arithmetic() {
        assert_eq!(_bin2bcd(100), 0xa0);
        assert_eq!(_bin2bcd(255), 0x95);
        assert_eq!(_bin2bcd(u32::MAX), 0xf9);
    }
}
