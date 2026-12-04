// SPDX-License-Identifier: GPL-2.0-only

//! Rust implementation of the kernel's `memweight()` bit-counting helper.
//!
//! The implementation preserves the upstream alignment strategy, byte ordering semantics, exported
//! ABI, and large-input bug behavior. Unsafe code is confined to the type-erased memory reads required
//! by the C ABI and to the architecture BUG entry used for the upstream overflow assertion.

use kernel::ffi::c_void;
use kernel::prelude::*;

#[cfg(all(target_arch = "x86_64", CONFIG_BUG = "y"))]
static MEMWEIGHT_BUG_FILE: [u8; 17] = *b"memweight_rust.rs";
#[cfg(all(target_arch = "x86_64", CONFIG_BUG = "y"))]
static MEMWEIGHT_BUG_FORMAT: [u8; 1] = [0];

/// Emit the same x86 `ud2`/`__bug_table` trap used by the upstream C `BUG_ON()`.
///
/// The condition is impossible for an addressable buffer in normal use; it guards against a bit count
/// overflowing the `unsigned int` return type of the underlying bitmap-weight operation. Keeping this
/// as a bug-table entry preserves the exact failure mode rather than replacing it with a Rust panic.
#[cfg(all(target_arch = "x86_64", CONFIG_BUG = "y"))]
#[inline]
fn bug_on_large_input(condition: bool) {
    if condition {
        // SAFETY: the emitted instruction and metadata reproduce the architecture's BUG() contract.
        // The entry is immutable assembler metadata and the instruction does not return.
        unsafe {
            core::arch::asm!(
                "1: ud2",
                ".pushsection __bug_table,\"aw\"",
                "912:",
                ".pushsection .discard.annotate_data,\"M\",@progbits,8",
                ".long 912b - ., 1",
                ".popsection",
                "2:",
                ".long 1b - .",
                ".long {format} - .",
                ".long {file} - .",
                ".word {line}",
                ".word 0",
                ".org 2b + {size}",
                ".popsection",
                format = sym MEMWEIGHT_BUG_FORMAT,
                file = sym MEMWEIGHT_BUG_FILE,
                line = const line!(),
                size = const core::mem::size_of::<kernel::bindings::bug_entry>(),
                options(noreturn)
            );
        }
    }
}

#[cfg(not(all(target_arch = "x86_64", CONFIG_BUG = "y")))]
#[inline]
fn bug_on_large_input(condition: bool) {
    if condition {
        loop {
            core::hint::spin_loop();
        }
    }
}

/// Count the total number of bits set in a memory area.
///
/// # Safety
///
/// `ptr` must identify a readable contiguous memory area of `bytes` bytes whenever `bytes` is
/// nonzero. As with the C implementation, the result of passing an invalid pointer or length is an
/// invalid memory access rather than a checked error.
#[export]
pub unsafe extern "C" fn memweight(ptr: *const c_void, mut bytes: usize) -> usize {
    const LONG_BYTES: usize = core::mem::size_of::<usize>();
    let mut ret = 0usize;
    let mut bitmap = ptr.cast::<u8>();

    while bytes > 0 && (bitmap as usize) % LONG_BYTES != 0 {
        // SAFETY: the caller guarantees the byte range is readable; the loop bound keeps this read
        // inside that range.
        ret += unsafe { bitmap.read() }.count_ones() as usize;
        bytes -= 1;
        // SAFETY: advancing stays within the caller-provided range because bytes was nonzero.
        bitmap = unsafe { bitmap.add(1) };
    }

    let longs = bytes / LONG_BYTES;
    if longs != 0 {
        bug_on_large_input(longs >= (i32::MAX as usize) / usize::BITS as usize);

        let words = bitmap.cast::<usize>();
        for index in 0..longs {
            // SAFETY: the leading byte loop aligned `bitmap` to unsigned-long granularity and the
            // caller guarantees `longs * size_of::<usize>()` bytes are readable.
            ret += unsafe { words.add(index).read() }.count_ones() as usize;
        }

        let long_bytes = longs * LONG_BYTES;
        bytes -= long_bytes;
        // SAFETY: advancing by the counted words remains inside the caller-provided range.
        bitmap = unsafe { bitmap.add(long_bytes) };
    }

    // This final byte loop is intentionally distinct from word counting so trailing bytes have the
    // same semantics on big-endian systems as the upstream implementation.
    while bytes > 0 {
        // SAFETY: the caller guarantees the remaining byte range is readable.
        ret += unsafe { bitmap.read() }.count_ones() as usize;
        bytes -= 1;
        // SAFETY: advancing stays within the caller-provided range because bytes was nonzero.
        bitmap = unsafe { bitmap.add(1) };
    }

    ret
}

kernel::export_c_symbol!(memweight);

struct MemweightModule;

impl kernel::Module for MemweightModule {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(Self)
    }
}

module! {
    type: MemweightModule,
    name: "memweight",
    authors: ["Linux kernel contributors", "Linux Rust migration contributors"],
    description: "Memory bit-weight helper implemented in Rust",
    license: "GPL",
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(memweight_rust)]
mod tests {
    use super::*;

    #[repr(align(8))]
    struct AlignedBytes<const N: usize>([u8; N]);

    fn expected(bytes: &[u8]) -> usize {
        bytes.iter().map(|byte| byte.count_ones() as usize).sum()
    }

    #[test]
    fn handles_empty_and_unaligned_input_without_reading() {
        assert_eq!(unsafe { memweight(core::ptr::null(), 0) }, 0);

        let data = AlignedBytes([0xffu8; 24]);
        for offset in 0..8 {
            for len in 0..16 {
                let start = unsafe { data.0.as_ptr().add(offset) };
                let slice = unsafe { core::slice::from_raw_parts(start, len) };
                assert_eq!(
                    unsafe { memweight(start.cast(), len) },
                    expected(slice)
                );
            }
        }
    }

    #[test]
    fn counts_words_and_trailing_bytes_exactly() {
        let mut data = AlignedBytes([0u8; 103]);
        for (index, byte) in data.0.iter_mut().enumerate() {
            *byte = (index as u8).wrapping_mul(73).rotate_left((index % 7) as u32) ^ 0xa5;
        }

        for len in [1usize, 7, 8, 9, 15, 16, 17, 63, 64, 65, 102, 103] {
            let slice = &data.0[..len];
            assert_eq!(
                unsafe { memweight(data.0.as_ptr().cast(), len) },
                expected(slice)
            );
        }

        let edge = AlignedBytes([0x00, 0x01, 0x03, 0x0f, 0x80, 0xff, 0x55, 0xaa, 0x7f]);
        assert_eq!(unsafe { memweight(edge.0.as_ptr().cast(), edge.0.len()) }, 31);
    }
}
