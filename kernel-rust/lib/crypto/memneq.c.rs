// SPDX-License-Identifier: GPL-2.0 OR BSD-3-Clause
//
// Constant-time equality testing of memory regions.
//
// Authors:
//   James Yonan <james@openvpn.net>
//   Daniel Borkmann <dborkman@redhat.com>
//
// This file is provided under a dual BSD/GPLv2 license.  When using or
// redistributing this file, you may do so under either license.
//
// Original C implementation: lib/crypto/memneq.c
// Rust migration: preserves constant-time compare semantics.

//! Constant-time equality testing of memory regions.

use core::ffi::{c_uint, c_ulong, c_void};
use kernel::prelude::*;

/// Prevents the compiler from short-circuiting or optimizing away the
/// accumulated difference value by forcing a volatile read and volatile write.
///
/// This is the Rust-side equivalent of the C `OPTIMIZER_HIDE_VAR(neq)` barrier
/// used by the original implementation. The volatile read is the key operation
/// requested by the migration contract; the volatile write-back preserves the
/// value in place.
#[inline(always)]
fn optimizer_hide_var(v: &mut c_ulong) {
    // SAFETY: `v` is a valid, aligned, writable reference to a local `c_ulong`.
    unsafe {
        let val = core::ptr::read_volatile(v as *const c_ulong);
        core::ptr::write_volatile(v as *mut c_ulong, val);
    }
}

/// Generic path for arbitrary size.
///
/// Compares `size` bytes at `a` and `b` in constant time with respect to the
/// compared data: no branch or early return depends on the compared bytes.
/// The loop conditions depend only on `size`.
///
/// # Safety
///
/// - `a` must be valid for reads of `size` bytes.
/// - `b` must be valid for reads of `size` bytes.
#[inline(always)]
unsafe fn __crypto_memneq_generic(a: *const c_void, b: *const c_void, mut size: usize) -> c_ulong {
    let mut neq: c_ulong = 0 as c_ulong;
    let mut pa = a as *const u8;
    let mut pb = b as *const u8;

    #[cfg(CONFIG_HAVE_EFFICIENT_UNALIGNED_ACCESS)]
    {
        while size >= core::mem::size_of::<c_ulong>() {
            // SAFETY: The caller guarantees `pa` and `pb` are valid for reads of
            // `size` bytes; `size >= sizeof(c_ulong)` here. Unaligned reads are
            // permitted under CONFIG_HAVE_EFFICIENT_UNALIGNED_ACCESS.
            let va = unsafe { core::ptr::read_unaligned(pa as *const c_ulong) };
            // SAFETY: Same as above for `pb`.
            let vb = unsafe { core::ptr::read_unaligned(pb as *const c_ulong) };
            neq |= va ^ vb;
            optimizer_hide_var(&mut neq);

            // SAFETY: Advancing by `sizeof(c_ulong)` stays within the caller-provided
            // readable regions because `size >= sizeof(c_ulong)`.
            pa = unsafe { pa.add(core::mem::size_of::<c_ulong>()) };
            // SAFETY: Same as above for `pb`.
            pb = unsafe { pb.add(core::mem::size_of::<c_ulong>()) };
            size -= core::mem::size_of::<c_ulong>();
        }
    }

    while size > 0 {
        // SAFETY: The caller guarantees `pa` and `pb` are valid for reads of
        // `size` bytes; `size > 0` here.
        let va = unsafe { core::ptr::read(pa) } as c_ulong;
        // SAFETY: Same as above for `pb`.
        let vb = unsafe { core::ptr::read(pb) } as c_ulong;
        neq |= va ^ vb;
        optimizer_hide_var(&mut neq);

        // SAFETY: Advancing by 1 stays within the caller-provided readable regions
        // because `size > 0`.
        pa = unsafe { pa.add(1) };
        // SAFETY: Same as above for `pb`.
        pb = unsafe { pb.add(1) };
        size -= 1;
    }

    neq
}

/// Loop-free fast-path for frequently used 16-byte size.
///
/// Compares exactly 16 bytes in constant time with respect to the compared data.
/// No branch or early return depends on the compared bytes.
///
/// # Safety
///
/// - `a` must be valid for reads of 16 bytes.
/// - `b` must be valid for reads of 16 bytes.
#[inline(always)]
unsafe fn __crypto_memneq_16(a: *const c_void, b: *const c_void) -> c_ulong {
    let mut neq: c_ulong = 0 as c_ulong;
    let pa = a as *const u8;
    let pb = b as *const u8;

    #[cfg(CONFIG_HAVE_EFFICIENT_UNALIGNED_ACCESS)]
    {
        if core::mem::size_of::<c_ulong>() == 8 {
            // SAFETY: Caller guarantees 16 readable bytes; unaligned reads are
            // permitted under CONFIG_HAVE_EFFICIENT_UNALIGNED_ACCESS.
            let va = unsafe { core::ptr::read_unaligned(pa as *const c_ulong) };
            // SAFETY: Same as above for `pb`.
            let vb = unsafe { core::ptr::read_unaligned(pb as *const c_ulong) };
            neq |= va ^ vb;
            optimizer_hide_var(&mut neq);

            // SAFETY: Offset 8 is within the 16-byte readable region.
            let va = unsafe { core::ptr::read_unaligned(pa.add(8) as *const c_ulong) };
            // SAFETY: Same as above for `pb`.
            let vb = unsafe { core::ptr::read_unaligned(pb.add(8) as *const c_ulong) };
            neq |= va ^ vb;
            optimizer_hide_var(&mut neq);

            return neq;
        } else if core::mem::size_of::<c_uint>() == 4 {
            // SAFETY: Caller guarantees 16 readable bytes; unaligned reads are
            // permitted under CONFIG_HAVE_EFFICIENT_UNALIGNED_ACCESS.
            let va = unsafe { core::ptr::read_unaligned(pa as *const c_uint) } as c_ulong;
            // SAFETY: Same as above for `pb`.
            let vb = unsafe { core::ptr::read_unaligned(pb as *const c_uint) } as c_ulong;
            neq |= va ^ vb;
            optimizer_hide_var(&mut neq);

            // SAFETY: Offset 4 is within the 16-byte readable region.
            let va = unsafe { core::ptr::read_unaligned(pa.add(4) as *const c_uint) } as c_ulong;
            // SAFETY: Same as above for `pb`.
            let vb = unsafe { core::ptr::read_unaligned(pb.add(4) as *const c_uint) } as c_ulong;
            neq |= va ^ vb;
            optimizer_hide_var(&mut neq);

            // SAFETY: Offset 8 is within the 16-byte readable region.
            let va = unsafe { core::ptr::read_unaligned(pa.add(8) as *const c_uint) } as c_ulong;
            // SAFETY: Same as above for `pb`.
            let vb = unsafe { core::ptr::read_unaligned(pb.add(8) as *const c_uint) } as c_ulong;
            neq |= va ^ vb;
            optimizer_hide_var(&mut neq);

            // SAFETY: Offset 12 is within the 16-byte readable region.
            let va = unsafe { core::ptr::read_unaligned(pa.add(12) as *const c_uint) } as c_ulong;
            // SAFETY: Same as above for `pb`.
            let vb = unsafe { core::ptr::read_unaligned(pb.add(12) as *const c_uint) } as c_ulong;
            neq |= va ^ vb;
            optimizer_hide_var(&mut neq);

            return neq;
        }
        // Fall through to byte-by-byte if CONFIG_HAVE_EFFICIENT_UNALIGNED_ACCESS
        // is enabled but neither sizeof(c_ulong)==8 nor sizeof(c_uint)==4 applies.
    }

    // Byte-by-byte fallback (also used when CONFIG_HAVE_EFFICIENT_UNALIGNED_ACCESS
    // is not enabled).
    // SAFETY: Caller guarantees 16 readable bytes; offset 0 is in range.
    let va = unsafe { core::ptr::read(pa) } as c_ulong;
    // SAFETY: Same as above for `pb`.
    let vb = unsafe { core::ptr::read(pb) } as c_ulong;
    neq |= va ^ vb;
    optimizer_hide_var(&mut neq);

    // SAFETY: Offset 1 is within the 16-byte readable region.
    let va = unsafe { core::ptr::read(pa.add(1)) } as c_ulong;
    // SAFETY: Same as above for `pb`.
    let vb = unsafe { core::ptr::read(pb.add(1)) } as c_ulong;
    neq |= va ^ vb;
    optimizer_hide_var(&mut neq);

    // SAFETY: Offset 2 is within the 16-byte readable region.
    let va = unsafe { core::ptr::read(pa.add(2)) } as c_ulong;
    // SAFETY: Same as above for `pb`.
    let vb = unsafe { core::ptr::read(pb.add(2)) } as c_ulong;
    neq |= va ^ vb;
    optimizer_hide_var(&mut neq);

    // SAFETY: Offset 3 is within the 16-byte readable region.
    let va = unsafe { core::ptr::read(pa.add(3)) } as c_ulong;
    // SAFETY: Same as above for `pb`.
    let vb = unsafe { core::ptr::read(pb.add(3)) } as c_ulong;
    neq |= va ^ vb;
    optimizer_hide_var(&mut neq);

    // SAFETY: Offset 4 is within the 16-byte readable region.
    let va = unsafe { core::ptr::read(pa.add(4)) } as c_ulong;
    // SAFETY: Same as above for `pb`.
    let vb = unsafe { core::ptr::read(pb.add(4)) } as c_ulong;
    neq |= va ^ vb;
    optimizer_hide_var(&mut neq);

    // SAFETY: Offset 5 is within the 16-byte readable region.
    let va = unsafe { core::ptr::read(pa.add(5)) } as c_ulong;
    // SAFETY: Same as above for `pb`.
    let vb = unsafe { core::ptr::read(pb.add(5)) } as c_ulong;
    neq |= va ^ vb;
    optimizer_hide_var(&mut neq);

    // SAFETY: Offset 6 is within the 16-byte readable region.
    let va = unsafe { core::ptr::read(pa.add(6)) } as c_ulong;
    // SAFETY: Same as above for `pb`.
    let vb = unsafe { core::ptr::read(pb.add(6)) } as c_ulong;
    neq |= va ^ vb;
    optimizer_hide_var(&mut neq);

    // SAFETY: Offset 7 is within the 16-byte readable region.
    let va = unsafe { core::ptr::read(pa.add(7)) } as c_ulong;
    // SAFETY: Same as above for `pb`.
    let vb = unsafe { core::ptr::read(pb.add(7)) } as c_ulong;
    neq |= va ^ vb;
    optimizer_hide_var(&mut neq);

    // SAFETY: Offset 8 is within the 16-byte readable region.
    let va = unsafe { core::ptr::read(pa.add(8)) } as c_ulong;
    // SAFETY: Same as above for `pb`.
    let vb = unsafe { core::ptr::read(pb.add(8)) } as c_ulong;
    neq |= va ^ vb;
    optimizer_hide_var(&mut neq);

    // SAFETY: Offset 9 is within the 16-byte readable region.
    let va = unsafe { core::ptr::read(pa.add(9)) } as c_ulong;
    // SAFETY: Same as above for `pb`.
    let vb = unsafe { core::ptr::read(pb.add(9)) } as c_ulong;
    neq |= va ^ vb;
    optimizer_hide_var(&mut neq);

    // SAFETY: Offset 10 is within the 16-byte readable region.
    let va = unsafe { core::ptr::read(pa.add(10)) } as c_ulong;
    // SAFETY: Same as above for `pb`.
    let vb = unsafe { core::ptr::read(pb.add(10)) } as c_ulong;
    neq |= va ^ vb;
    optimizer_hide_var(&mut neq);

    // SAFETY: Offset 11 is within the 16-byte readable region.
    let va = unsafe { core::ptr::read(pa.add(11)) } as c_ulong;
    // SAFETY: Same as above for `pb`.
    let vb = unsafe { core::ptr::read(pb.add(11)) } as c_ulong;
    neq |= va ^ vb;
    optimizer_hide_var(&mut neq);

    // SAFETY: Offset 12 is within the 16-byte readable region.
    let va = unsafe { core::ptr::read(pa.add(12)) } as c_ulong;
    // SAFETY: Same as above for `pb`.
    let vb = unsafe { core::ptr::read(pb.add(12)) } as c_ulong;
    neq |= va ^ vb;
    optimizer_hide_var(&mut neq);

    // SAFETY: Offset 13 is within the 16-byte readable region.
    let va = unsafe { core::ptr::read(pa.add(13)) } as c_ulong;
    // SAFETY: Same as above for `pb`.
    let vb = unsafe { core::ptr::read(pb.add(13)) } as c_ulong;
    neq |= va ^ vb;
    optimizer_hide_var(&mut neq);

    // SAFETY: Offset 14 is within the 16-byte readable region.
    let va = unsafe { core::ptr::read(pa.add(14)) } as c_ulong;
    // SAFETY: Same as above for `pb`.
    let vb = unsafe { core::ptr::read(pb.add(14)) } as c_ulong;
    neq |= va ^ vb;
    optimizer_hide_var(&mut neq);

    // SAFETY: Offset 15 is within the 16-byte readable region.
    let va = unsafe { core::ptr::read(pa.add(15)) } as c_ulong;
    // SAFETY: Same as above for `pb`.
    let vb = unsafe { core::ptr::read(pb.add(15)) } as c_ulong;
    neq |= va ^ vb;
    optimizer_hide_var(&mut neq);

    neq
}

/// Compare two areas of memory without leaking timing information,
/// and with special optimizations for common sizes.  Users should
/// not call this function directly, but should instead use
/// crypto_memneq defined in crypto/utils.h.
///
/// # Safety
///
/// - `a` must be valid for reads of `size` bytes.
/// - `b` must be valid for reads of `size` bytes.
#[no_mangle]
#[inline(never)]
pub unsafe extern "C" fn __crypto_memneq(a: *const c_void, b: *const c_void, size: usize) -> c_ulong {
    match size {
        16 => {
            // SAFETY: Caller guarantees `a` and `b` are valid for 16 bytes.
            unsafe { __crypto_memneq_16(a, b) }
        }
        _ => {
            // SAFETY: Caller guarantees `a` and `b` are valid for `size` bytes.
            unsafe { __crypto_memneq_generic(a, b, size) }
        }
    }
}

kernel::export_c_symbol!(__crypto_memneq);

#[kunit_tests(rust_memneq)]
mod tests {
    use super::*;

    #[test]
    fn test_equal_16() {
        let a: [u8; 16] = [0x42u8; 16];
        let b: [u8; 16] = [0x42u8; 16];
        // SAFETY: `a` and `b` are valid 16-byte buffers.
        let r = unsafe {
            __crypto_memneq(
                a.as_ptr() as *const c_void,
                b.as_ptr() as *const c_void,
                16,
            )
        };
        assert_eq!(r, 0 as c_ulong);
    }

    #[test]
    fn test_diff_every_pos_16() {
        let mut i: usize = 0;
        while i < 16 {
            let a: [u8; 16] = [0x11u8; 16];
            let mut b: [u8; 16] = [0x11u8; 16];
            b[i] ^= 0x01u8;
            // SAFETY: `a` and `b` are valid 16-byte buffers.
            let r = unsafe {
                __crypto_memneq(
                    a.as_ptr() as *const c_void,
                    b.as_ptr() as *const c_void,
                    16,
                )
            };
            let is_zero = r == 0 as c_ulong;
            assert_eq!(is_zero, false);
            i += 1;
        }
    }

    #[test]
    fn test_equal_uneven_len_17() {
        let a: [u8; 17] = [0x33u8; 17];
        let b: [u8; 17] = [0x33u8; 17];
        // SAFETY: `a` and `b` are valid 17-byte buffers.
        let r = unsafe {
            __crypto_memneq(
                a.as_ptr() as *const c_void,
                b.as_ptr() as *const c_void,
                17,
            )
        };
        assert_eq!(r, 0 as c_ulong);
    }

    #[test]
    fn test_diff_every_pos_17() {
        let mut i: usize = 0;
        while i < 17 {
            let a: [u8; 17] = [0x22u8; 17];
            let mut b: [u8; 17] = [0x22u8; 17];
            b[i] ^= 0x80u8;
            // SAFETY: `a` and `b` are valid 17-byte buffers.
            let r = unsafe {
                __crypto_memneq(
                    a.as_ptr() as *const c_void,
                    b.as_ptr() as *const c_void,
                    17,
                )
            };
            let is_zero = r == 0 as c_ulong;
            assert_eq!(is_zero, false);
            i += 1;
        }
    }

    #[test]
    fn test_diff_every_pos_7() {
        let mut i: usize = 0;
        while i < 7 {
            let a: [u8; 7] = [0xaau8; 7];
            let mut b: [u8; 7] = [0xaau8; 7];
            b[i] ^= 0x01u8;
            // SAFETY: `a` and `b` are valid 7-byte buffers.
            let r = unsafe {
                __crypto_memneq(
                    a.as_ptr() as *const c_void,
                    b.as_ptr() as *const c_void,
                    7,
                )
            };
            let is_zero = r == 0 as c_ulong;
            assert_eq!(is_zero, false);
            i += 1;
        }
    }

    #[test]
    fn test_diff_every_pos_31() {
        let mut i: usize = 0;
        while i < 31 {
            let a: [u8; 31] = [0x5cu8; 31];
            let mut b: [u8; 31] = [0x5cu8; 31];
            b[i] ^= 0x40u8;
            // SAFETY: `a` and `b` are valid 31-byte buffers.
            let r = unsafe {
                __crypto_memneq(
                    a.as_ptr() as *const c_void,
                    b.as_ptr() as *const c_void,
                    31,
                )
            };
            let is_zero = r == 0 as c_ulong;
            assert_eq!(is_zero, false);
            i += 1;
        }
    }

    #[test]
    fn test_unaligned_equal_16() {
        let a: [u8; 32] = [0x5au8; 32];
        let b: [u8; 32] = [0x5au8; 32];
        // SAFETY: Offsetting by 1 leaves 31 bytes readable; we compare 16 bytes.
        let r = unsafe {
            __crypto_memneq(
                a.as_ptr().add(1) as *const c_void,
                b.as_ptr().add(1) as *const c_void,
                16,
            )
        };
        assert_eq!(r, 0 as c_ulong);
    }

    #[test]
    fn test_unaligned_diff_16() {
        let a: [u8; 32] = [0x5au8; 32];
        let mut b: [u8; 32] = [0x5au8; 32];
        b[1 + 9] ^= 0x01u8;
        // SAFETY: Offsetting by 1 leaves 31 bytes readable; we compare 16 bytes.
        let r = unsafe {
            __crypto_memneq(
                a.as_ptr().add(1) as *const c_void,
                b.as_ptr().add(1) as *const c_void,
                16,
            )
        };
        let is_zero = r == 0 as c_ulong;
        assert_eq!(is_zero, false);
    }

    #[test]
    fn test_unaligned_equal_17() {
        let a: [u8; 40] = [0x3cu8; 40];
        let b: [u8; 40] = [0x3cu8; 40];
        // SAFETY: Offsetting by 3 leaves 37 bytes readable; we compare 17 bytes.
        let r = unsafe {
            __crypto_memneq(
                a.as_ptr().add(3) as *const c_void,
                b.as_ptr().add(3) as *const c_void,
                17,
            )
        };
        assert_eq!(r, 0 as c_ulong);
    }

    #[test]
    fn test_unaligned_diff_every_pos_17() {
        let mut i: usize = 0;
        while i < 17 {
            let a: [u8; 40] = [0x6du8; 40];
            let mut b: [u8; 40] = [0x6du8; 40];
            b[3 + i] ^= 0x02u8;
            // SAFETY: Offsetting by 3 leaves 37 bytes readable; we compare 17 bytes.
            let r = unsafe {
                __crypto_memneq(
                    a.as_ptr().add(3) as *const c_void,
                    b.as_ptr().add(3) as *const c_void,
                    17,
                )
            };
            let is_zero = r == 0 as c_ulong;
            assert_eq!(is_zero, false);
            i += 1;
        }
    }

    #[test]
    fn test_zero_length() {
        let a: [u8; 1] = [0x00u8; 1];
        let b: [u8; 1] = [0xffu8; 1];
        // SAFETY: Pointers are valid; size is 0 so no bytes are read.
        let r = unsafe {
            __crypto_memneq(
                a.as_ptr() as *const c_void,
                b.as_ptr() as *const c_void,
                0,
            )
        };
        assert_eq!(r, 0 as c_ulong);
    }
}
