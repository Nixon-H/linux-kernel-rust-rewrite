// SPDX-License-Identifier: GPL-2.0-or-later
/*
 * Crypto library utility functions (Rust port of lib/crypto/utils.c)
 *
 * Copyright (c) 2006 Herbert Xu <herbert@gondor.apana.org.au>
 */

//! Crypto library utility functions (`__crypto_xor`).

use kernel::ffi::c_uint;
use kernel::prelude::*;

// Required includes for the exported C prototype visibility through
// rust/bindings/bindings_helper.h (per task contract):
// - <crypto/utils.h>
// - <linux/export.h>
// - <linux/module.h>
// - <linux/unaligned.h>
// (Also typically <linux/types.h> via headers; the prototype uses u8*/const u8*/unsigned int.)

#[cfg(CONFIG_HAVE_EFFICIENT_UNALIGNED_ACCESS)]
#[inline(always)]
fn read_u16_unaligned(p: *const u8) -> u16 {
    // SAFETY: Caller ensures `p` points to at least 2 readable bytes for the duration of this read.
    unsafe { core::ptr::read_unaligned(p.cast::<u16>()) }
}

#[cfg(CONFIG_HAVE_EFFICIENT_UNALIGNED_ACCESS)]
#[inline(always)]
fn write_u16_unaligned(p: *mut u8, v: u16) {
    // SAFETY: Caller ensures `p` points to at least 2 writable bytes for the duration of this write.
    unsafe { core::ptr::write_unaligned(p.cast::<u16>(), v) }
}

#[cfg(CONFIG_HAVE_EFFICIENT_UNALIGNED_ACCESS)]
#[inline(always)]
fn read_u32_unaligned(p: *const u8) -> u32 {
    // SAFETY: Caller ensures `p` points to at least 4 readable bytes for the duration of this read.
    unsafe { core::ptr::read_unaligned(p.cast::<u32>()) }
}

#[cfg(CONFIG_HAVE_EFFICIENT_UNALIGNED_ACCESS)]
#[inline(always)]
fn write_u32_unaligned(p: *mut u8, v: u32) {
    // SAFETY: Caller ensures `p` points to at least 4 writable bytes for the duration of this write.
    unsafe { core::ptr::write_unaligned(p.cast::<u32>(), v) }
}

#[cfg(CONFIG_64BIT)]
#[cfg(CONFIG_HAVE_EFFICIENT_UNALIGNED_ACCESS)]
#[inline(always)]
fn read_u64_unaligned(p: *const u8) -> u64 {
    // SAFETY: Caller ensures `p` points to at least 8 readable bytes for the duration of this read.
    unsafe { core::ptr::read_unaligned(p.cast::<u64>()) }
}

#[cfg(CONFIG_64BIT)]
#[cfg(CONFIG_HAVE_EFFICIENT_UNALIGNED_ACCESS)]
#[inline(always)]
fn write_u64_unaligned(p: *mut u8, v: u64) {
    // SAFETY: Caller ensures `p` points to at least 8 writable bytes for the duration of this write.
    unsafe { core::ptr::write_unaligned(p.cast::<u64>(), v) }
}

/// XOR `len` bytes from `src1` and `src2` together, writing the result to `dst`.
///
/// This is a pure-Rust port of `__crypto_xor` from `lib/crypto/utils.c`.
///
/// Semantics preserved:
/// - If `CONFIG_HAVE_EFFICIENT_UNALIGNED_ACCESS` is not enabled, compute
///   `d = ((dst^src1) | (dst^src2)) & (sizeof(unsigned long)-1)`, set
///   `relalign = if d != 0 { 1<<ffs(d) } else { sizeof(unsigned long) }`,
///   then advance while `((dst as usize) & (relalign-1)) != 0 && len > 0` by
///   bytewise XOR.
/// - Then, if 64-bit and `len >= 8 && (relalign & 7) == 0`, process 8-byte chunks:
///   - if `CONFIG_HAVE_EFFICIENT_UNALIGNED_ACCESS`: use unaligned 64-bit reads/writes
///   - else: unaligned 64-bit reads/writes (functionally equivalent; no performance claim)
/// - Then while `len >= 4 && (relalign & 3) == 0`, process 4-byte chunks with the same
///   unaligned-access policy.
/// - Then while `len >= 2 && (relalign & 1) == 0`, process 2-byte chunks with the same
///   unaligned-access policy.
/// - Then bytewise XOR for the remainder.
///
/// `dst` may alias `src1` and/or `src2` (same as C).
#[export]
pub unsafe extern "C" fn __crypto_xor(
    dst: *mut u8,
    src1: *const u8,
    src2: *const u8,
    len: c_uint,
) {
    // SAFETY: This function mirrors the C implementation's pointer arithmetic and
    // memory accesses. Callers must uphold the C ABI preconditions (valid pointers
    // for the accessed ranges, etc.), as in upstream.
    unsafe {
        let mut dst_p: *mut u8 = dst;
        let mut src1_p: *const u8 = src1;
        let mut src2_p: *const u8 = src2;
        let mut remaining: usize = len as usize;

        #[cfg(CONFIG_HAVE_EFFICIENT_UNALIGNED_ACCESS)]
        let relalign: usize = 0;
        #[cfg(not(CONFIG_HAVE_EFFICIENT_UNALIGNED_ACCESS))]
        let mut relalign: usize = 0;

        // Match: if (!IS_ENABLED(CONFIG_HAVE_EFFICIENT_UNALIGNED_ACCESS)) { ... }
        #[cfg(not(CONFIG_HAVE_EFFICIENT_UNALIGNED_ACCESS))]
        {
            let size_of_ulong: usize = core::mem::size_of::<usize>();
            let d: usize = ((dst_p as usize ^ src1_p as usize) | (dst_p as usize ^ src2_p as usize))
                & (size_of_ulong.wrapping_sub(1));
            relalign = if d != 0 {
                // __ffs(d): index of least significant set bit
                1usize << d.trailing_zeros()
            } else {
                size_of_ulong
            };

            while ((dst_p as usize) & (relalign.wrapping_sub(1))) != 0 && remaining > 0 {
                let b1 = *src1_p;
                let b2 = *src2_p;
                *dst_p = b1 ^ b2;
                dst_p = dst_p.add(1);
                src1_p = src1_p.add(1);
                src2_p = src2_p.add(1);
                remaining = remaining.wrapping_sub(1);
            }
        }

        // 8-byte path (64-bit)
        #[cfg(CONFIG_64BIT)]
        {
            while remaining >= 8 && (relalign & 7) == 0 {
                #[cfg(CONFIG_HAVE_EFFICIENT_UNALIGNED_ACCESS)]
                {
                    let l1 = read_u64_unaligned(src1_p);
                    let l2 = read_u64_unaligned(src2_p);
                    write_u64_unaligned(dst_p, l1 ^ l2);
                }
                #[cfg(not(CONFIG_HAVE_EFFICIENT_UNALIGNED_ACCESS))]
                {
                    let v1 = (src1_p as *const u64).read_unaligned();
                    let v2 = (src2_p as *const u64).read_unaligned();
                    let vd = v1 ^ v2;
                    (dst_p as *mut u64).write_unaligned(vd);
                }
                dst_p = dst_p.add(8);
                src1_p = src1_p.add(8);
                src2_p = src2_p.add(8);
                remaining = remaining.wrapping_sub(8);
            }
        }

        // 4-byte path
        while remaining >= 4 && (relalign & 3) == 0 {
            #[cfg(CONFIG_HAVE_EFFICIENT_UNALIGNED_ACCESS)]
            {
                let l1 = read_u32_unaligned(src1_p);
                let l2 = read_u32_unaligned(src2_p);
                write_u32_unaligned(dst_p, l1 ^ l2);
            }
            #[cfg(not(CONFIG_HAVE_EFFICIENT_UNALIGNED_ACCESS))]
            {
                let v1 = (src1_p as *const u32).read_unaligned();
                let v2 = (src2_p as *const u32).read_unaligned();
                let vd = v1 ^ v2;
                (dst_p as *mut u32).write_unaligned(vd);
            }
            dst_p = dst_p.add(4);
            src1_p = src1_p.add(4);
            src2_p = src2_p.add(4);
            remaining = remaining.wrapping_sub(4);
        }

        // 2-byte path
        while remaining >= 2 && (relalign & 1) == 0 {
            #[cfg(CONFIG_HAVE_EFFICIENT_UNALIGNED_ACCESS)]
            {
                let l1 = read_u16_unaligned(src1_p);
                let l2 = read_u16_unaligned(src2_p);
                write_u16_unaligned(dst_p, l1 ^ l2);
            }
            #[cfg(not(CONFIG_HAVE_EFFICIENT_UNALIGNED_ACCESS))]
            {
                let v1 = (src1_p as *const u16).read_unaligned();
                let v2 = (src2_p as *const u16).read_unaligned();
                let vd = v1 ^ v2;
                (dst_p as *mut u16).write_unaligned(vd);
            }
            dst_p = dst_p.add(2);
            src1_p = src1_p.add(2);
            src2_p = src2_p.add(2);
            remaining = remaining.wrapping_sub(2);
        }

        // Tail bytes
        while remaining > 0 {
            let b1 = *src1_p;
            let b2 = *src2_p;
            *dst_p = b1 ^ b2;
            dst_p = dst_p.add(1);
            src1_p = src1_p.add(1);
            src2_p = src2_p.add(1);
            remaining = remaining.wrapping_sub(1);
        }
    }
}

// Export with GPL flavour to match EXPORT_SYMBOL_GPL(__crypto_xor).
kernel::export_c_symbol_gpl!(__crypto_xor);

#[kunit_tests(crypto_utils_rust)]
mod tests {
    use super::*;

    fn fill_pattern(buf: &mut [u8], base: u8) {
        let mut i = 0;
        while i < buf.len() {
            buf[i] = base.wrapping_add(i as u8).wrapping_mul(31).wrapping_add(7);
            i += 1;
        }
    }

    fn ref_xor(dst: &mut [u8], src1: &[u8], src2: &[u8], len: usize) {
        let mut i = 0;
        while i < len {
            dst[i] = src1[i] ^ src2[i];
            i += 1;
        }
    }

    #[test]
    fn test_crypto_xor_lengths_and_cases() {
        let mut s1 = [0u8; 32];
        let mut s2 = [0u8; 32];
        fill_pattern(&mut s1, 1);
        fill_pattern(&mut s2, 2);

        let mut lenv: usize = 0;
        while lenv <= 17 {
            // Bytewise reference expected output.
            let mut expected = [0u8; 32];
            ref_xor(&mut expected, &s1, &s2, lenv);

            // Normal case.
            let mut dst = [0u8; 32];
            // SAFETY: pointers valid for `lenv` bytes.
            unsafe {
                __crypto_xor(dst.as_mut_ptr(), s1.as_ptr(), s2.as_ptr(), lenv as c_uint);
            }
            let mut i = 0;
            while i < lenv {
                assert_eq!(dst[i], expected[i]);
                i += 1;
            }

            // Unaligned dst/src offsets in larger backing buffers.
            let mut backing1 = [0u8; 40];
            let mut backing2 = [0u8; 40];
            let mut backingd = [0u8; 40];
            let mut bi = 0;
            while bi < 40 {
                backing1[bi] = 0xA5;
                backing2[bi] = 0x5A;
                backingd[bi] = 0;
                bi += 1;
            }
            let mut off: usize = 0;
            while off <= 7 {
                if lenv == 0 || off <= 40 - lenv {
                    if lenv > 0 {
                        let mut k = 0;
                        while k < lenv {
                            backing1[off + k] = s1[k];
                            backing2[off + k] = s2[k];
                            k += 1;
                        }
                    }
                    // SAFETY: pointers valid for `lenv` bytes at offset `off`.
                    unsafe {
                        __crypto_xor(
                            backingd.as_mut_ptr().add(off),
                            backing1.as_ptr().add(off),
                            backing2.as_ptr().add(off),
                            lenv as c_uint,
                        );
                    }
                    let mut k2 = 0;
                    while k2 < lenv {
                        assert_eq!(backingd[off + k2], expected[k2]);
                        k2 += 1;
                    }
                }
                off += 1;
            }

            // Alias case: dst == src1.
            let mut dstbuf = [0u8; 32];
            let mut ci = 0;
            while ci < lenv {
                dstbuf[ci] = s1[ci];
                ci += 1;
            }
            let mut exp_alias1 = [0u8; 32];
            ci = 0;
            while ci < lenv {
                exp_alias1[ci] = dstbuf[ci] ^ s2[ci];
                ci += 1;
            }
            // SAFETY: pointers valid for `lenv` bytes; aliasing dst==src1 permitted.
            unsafe {
                __crypto_xor(dstbuf.as_mut_ptr(), dstbuf.as_ptr(), s2.as_ptr(), lenv as c_uint);
            }
            ci = 0;
            while ci < lenv {
                assert_eq!(dstbuf[ci], exp_alias1[ci]);
                ci += 1;
            }

            // Alias case: dst == src2.
            let mut dstbuf2 = [0u8; 32];
            ci = 0;
            while ci < lenv {
                dstbuf2[ci] = s2[ci];
                ci += 1;
            }
            let mut exp_alias2 = [0u8; 32];
            ci = 0;
            while ci < lenv {
                exp_alias2[ci] = s1[ci] ^ dstbuf2[ci];
                ci += 1;
            }
            // SAFETY: pointers valid for `lenv` bytes; aliasing dst==src2 permitted.
            unsafe {
                __crypto_xor(dstbuf2.as_mut_ptr(), s1.as_ptr(), dstbuf2.as_ptr(), lenv as c_uint);
            }
            ci = 0;
            while ci < lenv {
                assert_eq!(dstbuf2[ci], exp_alias2[ci]);
                ci += 1;
            }

            lenv += 1;
        }
    }
}

module! {
    type: LibCryptoUtils,
    name: "libcryptoutils",
    description: "Crypto library utility functions",
    license: "GPL",
}

struct LibCryptoUtils;

impl kernel::Module for LibCryptoUtils {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(LibCryptoUtils)
    }
}
