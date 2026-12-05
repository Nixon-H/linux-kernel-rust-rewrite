// SPDX-License-Identifier: GPL-2.0-only

//! Rust implementation of Linux's generic MMIO copy routines.
//!
//! The upstream ordering, native-width raw I/O accesses, count units,
//! conditional-definition matrix, ABI, and GPL exports of `lib/iomap_copy.c`
//! are preserved. Primitive-only helpers expose architecture `__raw_*`
//! accessors and the visible `__iowrite32_copy` operation needed by the
//! 32-bit write64 fallback. There is no C fallback implementation and no C
//! export shim.

use kernel::bindings;
use kernel::ffi::c_void;
use kernel::prelude::*;

/// Copy data to MMIO space in 32-bit units where the architecture does not
/// provide its own `__iowrite32_copy` implementation.
///
/// # Safety
///
/// `to` and `from` must be valid 32-bit-aligned ranges of `count` units under
/// the upstream MMIO/RAM caller contract. I/O writes may have device-visible
/// side effects.
#[cfg(not(any(CONFIG_X86, CONFIG_ARM64, CONFIG_S390)))]
#[export]
pub unsafe extern "C" fn __iowrite32_copy(
    to: *mut c_void,
    from: *const c_void,
    count: usize,
) {
    let mut dst = to.cast::<u32>();
    let mut src = from.cast::<u32>();
    let end = src.wrapping_add(count);

    while src < end {
        // SAFETY: the caller guarantees one readable u32 at `src` and one
        // writable MMIO u32 at `dst`. This is exactly one upstream raw write.
        unsafe {
            bindings::copyio_raw_writel(src.read(), dst.cast::<c_void>());
        }
        src = src.wrapping_add(1);
        dst = dst.wrapping_add(1);
    }
}

/// Copy data from MMIO space in 32-bit units.
///
/// # Safety
///
/// `to` and `from` must be valid 32-bit-aligned ranges of `count` units under
/// the upstream MMIO/RAM caller contract. I/O reads may have device-visible
/// side effects.
#[export]
pub unsafe extern "C" fn __ioread32_copy(
    to: *mut c_void,
    from: *const c_void,
    count: usize,
) {
    let mut dst = to.cast::<u32>();
    let mut src = from.cast::<u32>();
    let end = src.wrapping_add(count);

    while src < end {
        // SAFETY: the caller guarantees one readable MMIO u32 at `src` and one
        // writable RAM u32 at `dst`. This is exactly one upstream raw read.
        let value = unsafe { bindings::copyio_raw_readl(src.cast::<c_void>()) };
        // SAFETY: `dst` is valid for one u32 by the caller contract.
        unsafe { dst.write(value) };
        src = src.wrapping_add(1);
        dst = dst.wrapping_add(1);
    }
}

/// Copy data to MMIO space in 64-bit units, using 64-bit raw writes on
/// 64-bit kernels and the upstream 32-bit-copy fallback on 32-bit kernels.
///
/// # Safety
///
/// `to` and `from` must be valid 64-bit-aligned ranges of `count` units under
/// the upstream MMIO/RAM caller contract. I/O writes may have device-visible
/// side effects.
#[cfg(not(any(CONFIG_ARM64, CONFIG_S390)))]
#[export]
pub unsafe extern "C" fn __iowrite64_copy(
    to: *mut c_void,
    from: *const c_void,
    count: usize,
) {
    #[cfg(CONFIG_64BIT)]
    {
        let mut dst = to.cast::<u64>();
        let mut src = from.cast::<u64>();
        let end = src.wrapping_add(count);

        while src < end {
            // SAFETY: the caller guarantees one readable u64 at `src` and one
            // writable MMIO u64 at `dst`. This is exactly one upstream raw write.
            unsafe {
                bindings::copyio_raw_writeq(src.read(), dst.cast::<c_void>());
            }
            src = src.wrapping_add(1);
            dst = dst.wrapping_add(1);
        }
    }

    #[cfg(not(CONFIG_64BIT))]
    {
        // SAFETY: forwarded caller contract. The helper exposes the exact
        // visible upstream `__iowrite32_copy` operation used by the C fallback.
        unsafe { bindings::copyio_iowrite32_copy(to, from, count.wrapping_mul(2)) };
    }
}

#[cfg(not(any(CONFIG_X86, CONFIG_ARM64, CONFIG_S390)))]
kernel::export_c_symbol_gpl!(__iowrite32_copy);
kernel::export_c_symbol_gpl!(__ioread32_copy);
#[cfg(not(any(CONFIG_ARM64, CONFIG_S390)))]
kernel::export_c_symbol_gpl!(__iowrite64_copy);

struct IomapCopyModule;

impl kernel::Module for IomapCopyModule {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(Self)
    }
}

module! {
    type: IomapCopyModule,
    name: "iomap_copy",
    authors: ["Linux kernel contributors", "Linux Rust migration contributors"],
    description: "MMIO copy helpers implemented in Rust",
    license: "GPL",
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(iomap_copy_rust)]
mod tests {
    use super::*;

    #[test]
    fn read32_copy_preserves_units_and_order() {
        let mut io = [0u32; 6];
        let mut out = [0u32; 6];
        for (i, v) in io.iter_mut().enumerate() {
            *v = 0x10203040u32.wrapping_add(i as u32);
        }
        unsafe {
            __ioread32_copy(
                out.as_mut_ptr().cast(),
                io.as_ptr().cast(),
                io.len(),
            );
        }
        assert_eq!(out, io);
    }

    #[cfg(CONFIG_64BIT)]
    #[test]
    fn write64_copy_preserves_units_and_order() {
        let input = [
            0x0102030405060708u64,
            0x1122334455667788u64,
            0xa1a2a3a4a5a6a7a8u64,
        ];
        let mut io = [0u64; 3];
        unsafe {
            __iowrite64_copy(
                io.as_mut_ptr().cast(),
                input.as_ptr().cast(),
                input.len(),
            );
        }
        assert_eq!(io, input);
    }

    #[cfg(CONFIG_64BIT)]
    #[test]
    fn zero_count_performs_no_accesses() {
        let input = [0x1122334455667788u64];
        let mut io = [0xdeadbeefcafebabeu64];
        unsafe {
            __iowrite64_copy(io.as_mut_ptr().cast(), input.as_ptr().cast(), 0);
        }
        assert_eq!(io[0], 0xdeadbeefcafebabeu64);
    }
}
