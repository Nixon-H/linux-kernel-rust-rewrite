// SPDX-License-Identifier: GPL-2.0
//! Genuine source-level Rust port of Linux 7.3.7 `lib/check_signature.c`.
//!
//! The implementation performs the same byte-at-a-time MMIO/signature comparison
//! as upstream, including C's post-decrement loop control and bytewise pointer
//! advancement.  `readb()` is a volatile byte load in the active x86
//! configuration.  Compiler-generated `.discard.addressable` export metadata is
//! dead link-discarded data and is intentionally not reproduced.
//!
//! Active-configuration note: `CONFIG_CHECK_SIGNATURE` is not selected in the
//! validated x86-64 kernel, so this unit is not linked into the boot image.
//! Its validation claim is compile/interface/host-differential only; that is
//! deliberately distinguished from the boot-linked bcd conversion.

use kernel::ffi::{c_int, c_uchar, c_void};
use kernel::prelude::*;

/// Compare `length` bytes of memory-mapped I/O space with a signature.
///
/// Returns one on a complete match and zero on the first mismatch, exactly as
/// upstream.  A zero length matches vacuously.  Negative lengths are outside
/// the useful caller contract; the arithmetic is wrapping so this Rust object
/// introduces no overflow-check panic path even on that C-undefined edge.
///
/// # Safety
///
/// Upstream ABI contract: `io_addr` must be a valid ioremap-derived byte
/// address for every byte read, and `signature` must be valid for the same
/// number of bytes actually read.  The caller is responsible for the lifetime
/// and mapping properties of both regions.
#[export]
pub(crate) unsafe extern "C" fn check_signature(
    io_addr: *const c_void,
    signature: *const c_uchar,
    length: c_int,
) -> c_int {
    let mut remaining = length;
    let mut io = io_addr.cast::<c_uchar>();
    let mut sig = signature;

    loop {
        let condition = remaining;
        remaining = remaining.wrapping_sub(1);
        if condition == 0 {
            return 1;
        }

        // SAFETY: the caller supplies valid MMIO/signature storage for each
        // iteration reached.  The MMIO side is volatile; the signature side is
        // the ordinary upstream byte load.
        let io_byte = unsafe { core::ptr::read_volatile(io) };
        let sig_byte = unsafe { core::ptr::read(sig) };
        if io_byte != sig_byte {
            return 0;
        }
        io = io.wrapping_add(1);
        sig = sig.wrapping_add(1);
    }
}

// One plain upstream EXPORT_SYMBOL record.  The assembly item is link metadata
// only, not translated control flow.
#[cfg(target_pointer_width = "64")]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_check_signature:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad check_signature",
    ".previous",
);

#[cfg(not(target_pointer_width = "64"))]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_check_signature:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long check_signature",
    ".previous",
);
