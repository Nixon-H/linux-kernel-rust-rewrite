// SPDX-License-Identifier: GPL-2.0-or-later
//! GF(2^128) multiplication functions.
//!
//! Transcription of `lib/crypto/gf128mul.c` with the inline ABI semantics of
//! `include/crypto/gf128mul.h`.
//!
//! # Scope
//! - Generic software implementation only.
//! - Architecture acceleration, FIPS/module-init behavior, non-x86 validation,
//!   and performance parity are out of scope for this transcription.
//! - The generic software implementation is intended to be complete.
//!
//! # Notes
//! - Allocation uses the exact kernel `kzalloc` macro through the Rust C-helper
//!   binding, plus `kfree_sensitive` and `GFP_KERNEL`, preserving the upstream
//!   allocation failure cleanup and sensitive zeroization behavior.
//! - `be128_xor`, `gf128mul_mask_from_bit`, and the `gf128mul_x_*` helpers are
//!   local implementations of the header's inline semantics; they are not
//!   exported kernel helper duplicates.

use core::mem;
use core::ptr;

use kernel::prelude::*;

use kernel::bindings;

/// GF(2^128) element in big-endian representation (`__be64 a, b`).
#[repr(C)]
#[derive(Copy, Clone)]
pub struct Be128 {
    /// High 64 bits in big-endian representation.
    pub a: u64,
    /// Low 64 bits in big-endian representation.
    pub b: u64,
}

impl Be128 {
    const ZERO: Self = Self { a: 0, b: 0 };
}

/// GF(2^128) element in little-endian representation (`__le64 a, b`).
#[repr(C)]
#[derive(Copy, Clone)]
pub struct Le128 {
    /// High 64 bits in little-endian representation.
    pub a: u64,
    /// Low 64 bits in little-endian representation.
    pub b: u64,
}

/// One 64k-table page: 256 field elements.
#[repr(C)]
pub struct Gf128mul64kTable {
    /// Table entries indexed by byte value.
    pub t: [Be128; 256],
}

/// 64k table optimization for bbe multiplication.
#[repr(C)]
pub struct Gf128mul64k {
    /// 16 pointers to 256-entry tables.
    pub t: [*mut Gf128mul64kTable; 16],
}

#[inline]
const fn xda_be(i: u16) -> u16 {
    (if (i & 0x80) != 0 { 0x4380 } else { 0 })
        ^ (if (i & 0x40) != 0 { 0x21c0 } else { 0 })
        ^ (if (i & 0x20) != 0 { 0x10e0 } else { 0 })
        ^ (if (i & 0x10) != 0 { 0x0870 } else { 0 })
        ^ (if (i & 0x08) != 0 { 0x0438 } else { 0 })
        ^ (if (i & 0x04) != 0 { 0x021c } else { 0 })
        ^ (if (i & 0x02) != 0 { 0x010e } else { 0 })
        ^ (if (i & 0x01) != 0 { 0x0087 } else { 0 })
}

#[inline]
const fn xda_le(i: u16) -> u16 {
    (if (i & 0x80) != 0 { 0xe100 } else { 0 })
        ^ (if (i & 0x40) != 0 { 0x7080 } else { 0 })
        ^ (if (i & 0x20) != 0 { 0x3840 } else { 0 })
        ^ (if (i & 0x10) != 0 { 0x1c20 } else { 0 })
        ^ (if (i & 0x08) != 0 { 0x0e10 } else { 0 })
        ^ (if (i & 0x04) != 0 { 0x0708 } else { 0 })
        ^ (if (i & 0x02) != 0 { 0x0384 } else { 0 })
        ^ (if (i & 0x01) != 0 { 0x01c2 } else { 0 })
}

const fn make_gf128mul_table_be() -> [u16; 256] {
    let mut t = [0u16; 256];
    let mut i: u16 = 0;
    while i < 256 {
        t[i as usize] = xda_be(i);
        i += 1;
    }
    t
}

static GF128MUL_TABLE_BE: [u16; 256] = make_gf128mul_table_be();

#[inline]
fn gf128mul_mask_from_bit(x: u64, which: i32) -> u64 {
    // A constant-time version of 'x & ((u64)1 << which) ? (u64)-1 : 0'.
    let shift = (63 - which) as u32;
    (((x << shift) as i64) >> 63) as u64
}

#[inline]
unsafe fn be128_xor(r: *mut Be128, p: *const Be128, q: *const Be128) {
    let pa = unsafe { (*p).a };
    let pb = unsafe { (*p).b };
    let qa = unsafe { (*q).a };
    let qb = unsafe { (*q).b };
    unsafe {
        (*r).a = pa ^ qa;
        (*r).b = pb ^ qb;
    }
}

#[inline]
unsafe fn gf128mul_x_lle(r: *mut Be128, x: *const Be128) {
    let a = u64::from_be(unsafe { (*x).a });
    let b = u64::from_be(unsafe { (*x).b });

    // equivalent to gf128mul_table_le[(b << 7) & 0xff] << 48
    // (see crypto/gf128mul.c):
    let _tt = gf128mul_mask_from_bit(b, 0) & (0xe1u64 << 56);

    let rb = ((b >> 1) | (a << 63)).to_be();
    let ra = ((a >> 1) ^ _tt).to_be();
    unsafe {
        (*r).b = rb;
        (*r).a = ra;
    }
}

#[inline]
unsafe fn gf128mul_x_bbe(r: *mut Be128, x: *const Be128) {
    let a = u64::from_be(unsafe { (*x).a });
    let b = u64::from_be(unsafe { (*x).b });

    // equivalent to gf128mul_table_be[a >> 63] (see crypto/gf128mul.c):
    let _tt = gf128mul_mask_from_bit(a, 63) & 0x87u64;

    let ra = ((a << 1) | (b >> 63)).to_be();
    let rb = ((b << 1) ^ _tt).to_be();
    unsafe {
        (*r).a = ra;
        (*r).b = rb;
    }
}

/// Multiplies a GF(2^128) little-endian element by x^8.
///
/// # Safety
/// `r` and `x` must be valid pointers to `Le128` values. They may alias.
#[no_mangle]
pub unsafe extern "C" fn gf128mul_x8_ble(r: *mut Le128, x: *const Le128) {
    let a = u64::from_le(unsafe { (*x).a });
    let b = u64::from_le(unsafe { (*x).b });
    let _tt = GF128MUL_TABLE_BE[(a >> 56) as usize] as u64;

    let ra = ((a << 8) | (b >> 56)).to_le();
    let rb = ((b << 8) ^ _tt).to_le();
    unsafe {
        (*r).a = ra;
        (*r).b = rb;
    }
}

kernel::export_c_symbol!(gf128mul_x8_ble);

/* A table-less implementation of multiplying by x^8 */
unsafe fn gf128mul_x8_lle_ti(x: *mut Be128) {
    let a = u64::from_be(unsafe { (*x).a });
    let b = u64::from_be(unsafe { (*x).b });
    let _tt = xda_le((b & 0xff) as u16) as u64; /* avoid table lookup */

    let xb = ((b >> 8) | (a << 56)).to_be();
    let xa = ((a >> 8) ^ (_tt << 48)).to_be();
    unsafe {
        (*x).b = xb;
        (*x).a = xa;
    }
}

unsafe fn gf128mul_x8_bbe(x: *mut Be128) {
    let a = u64::from_be(unsafe { (*x).a });
    let b = u64::from_be(unsafe { (*x).b });
    let _tt = GF128MUL_TABLE_BE[(a >> 56) as usize] as u64;

    let xa = ((a << 8) | (b >> 56)).to_be();
    let xb = ((b << 8) ^ _tt).to_be();
    unsafe {
        (*x).a = xa;
        (*x).b = xb;
    }
}

/// Multiplies `r` by `b` in GF(2^128) (lle representation), storing the result in `r`.
///
/// This uses a timing-invariant table-less accumulation pattern matching the
/// upstream implementation.
///
/// # Safety
/// `r` and `b` must be valid pointers to `Be128` values.
#[no_mangle]
pub unsafe extern "C" fn gf128mul_lle(r: *mut Be128, b: *const Be128) {
    /*
     * The p array should be aligned to twice the size of its element type,
     * so that every even/odd pair is guaranteed to share a cacheline
     * (assuming a cacheline size of 32 bytes or more, which is by far the
     * most common). This ensures that each be128_xor() call in the loop
     * takes the same amount of time regardless of the value of 'ch', which
     * is derived from function parameter 'b', which is commonly used as a
     * key, e.g., for GHASH. The odd array elements are all set to zero,
     * making each be128_xor() a NOP if its associated bit in 'ch' is not
     * set, and this is equivalent to calling be128_xor() conditionally.
     * This approach aims to avoid leaking information about such keys
     * through execution time variances.
     *
     * Unfortunately, __aligned(16) or higher does not work on x86 for
     * variables on the stack so we need to perform the alignment by hand.
     */
    let mut array: [Be128; 16 + 3] = [Be128::ZERO; 16 + 3];
    let p_base = array.as_mut_ptr();
    let align = 2 * mem::size_of::<Be128>();
    let p = (((p_base as usize) + align - 1) & !(align - 1)) as *mut Be128;
    let mut i: i32 = 0;

    unsafe {
        ptr::write(p, *r);
    }
    while i < 7 {
        let src = unsafe { p.add((2 * i) as usize) };
        let dst = unsafe { p.add((2 * i + 2) as usize) };
        unsafe {
            gf128mul_x_lle(dst, src as *const Be128);
        }
        i += 1;
    }

    unsafe {
        ptr::write_bytes(r, 0u8, 1);
    }

    i = 0;
    loop {
        let ch = unsafe { *(b as *const u8).add((15 - i) as usize) };

        unsafe {
            be128_xor(r, r as *const Be128, p.add((0 + usize::from((ch & 0x80) == 0)) as usize) as *const Be128);
            be128_xor(r, r as *const Be128, p.add((2 + usize::from((ch & 0x40) == 0)) as usize) as *const Be128);
            be128_xor(r, r as *const Be128, p.add((4 + usize::from((ch & 0x20) == 0)) as usize) as *const Be128);
            be128_xor(r, r as *const Be128, p.add((6 + usize::from((ch & 0x10) == 0)) as usize) as *const Be128);
            be128_xor(r, r as *const Be128, p.add((8 + usize::from((ch & 0x08) == 0)) as usize) as *const Be128);
            be128_xor(r, r as *const Be128, p.add((10 + usize::from((ch & 0x04) == 0)) as usize) as *const Be128);
            be128_xor(r, r as *const Be128, p.add((12 + usize::from((ch & 0x02) == 0)) as usize) as *const Be128);
            be128_xor(r, r as *const Be128, p.add((14 + usize::from((ch & 0x01) == 0)) as usize) as *const Be128);
        }

        i += 1;
        if i >= 16 {
            break;
        }

        unsafe {
            gf128mul_x8_lle_ti(r);
        } /* use the time invariant version */
    }
}

kernel::export_c_symbol!(gf128mul_lle);

/// Frees a 64k bbe multiplication table, zeroizing sensitive contents.
///
/// # Safety
/// `t` must be a valid pointer returned by `gf128mul_init_64k_bbe` that is no
/// longer in use. The pointed-to structure must have the upstream layout. As in
/// upstream C, passing null is invalid.
#[no_mangle]
pub unsafe extern "C" fn gf128mul_free_64k(t: *mut Gf128mul64k) {
    let mut i: i32 = 0;

    while i < 16 {
        let p = unsafe { (*t).t[i as usize] };
        unsafe {
            bindings::kfree_sensitive(p as *const core::ffi::c_void);
        }
        i += 1;
    }
    unsafe {
        bindings::kfree_sensitive(t as *const core::ffi::c_void);
    }
}

kernel::export_c_symbol!(gf128mul_free_64k);

/// Initializes a 64k bbe multiplication table for the constant factor `g`.
///
/// Returns null on allocation failure. On partial allocation failure, any
/// allocated sensitive memory is freed with `kfree_sensitive`.
///
/// # Safety
/// `g` must be a valid pointer to a `Be128` value.
#[no_mangle]
pub unsafe extern "C" fn gf128mul_init_64k_bbe(g: *const Be128) -> *mut Gf128mul64k {
    let mut i: i32;
    let mut j: i32;
    let mut k: i32;

    let t = unsafe {
        bindings::kzalloc(
            mem::size_of::<Gf128mul64k>(),
            bindings::GFP_KERNEL as _,
        ) as *mut Gf128mul64k
    };
    if t.is_null() {
        return ptr::null_mut();
    }

    i = 0;
    while i < 16 {
        let tbl = unsafe {
            bindings::kzalloc(
                mem::size_of::<Gf128mul64kTable>(),
                bindings::GFP_KERNEL as _,
            ) as *mut Gf128mul64kTable
        };
        if tbl.is_null() {
            unsafe {
                gf128mul_free_64k(t);
            }
            return ptr::null_mut();
        }
        unsafe {
            (*t).t[i as usize] = tbl;
        }
        i += 1;
    }

    unsafe {
        (*(*t).t[0]).t[1] = *g;
    }

    j = 1;
    while j <= 64 {
        let src = unsafe { &(*(*t).t[0]).t[j as usize] as *const Be128 };
        let dst = unsafe { &mut (*(*t).t[0]).t[(j + j) as usize] as *mut Be128 };
        unsafe {
            gf128mul_x_bbe(dst, src);
        }
        j <<= 1;
    }

    i = 0;
    loop {
        j = 2;
        while j < 256 {
            k = 1;
            while k < j {
                let dst = unsafe { &mut (*(*t).t[i as usize]).t[(j + k) as usize] as *mut Be128 };
                let p = unsafe { &(*(*t).t[i as usize]).t[j as usize] as *const Be128 };
                let q = unsafe { &(*(*t).t[i as usize]).t[k as usize] as *const Be128 };
                unsafe {
                    be128_xor(dst, p, q);
                }
                k += 1;
            }
            j += j;
        }

        i += 1;
        if i >= 16 {
            break;
        }

        j = 128;
        while j > 0 {
            let val = unsafe { (*(*t).t[(i - 1) as usize]).t[j as usize] };
            unsafe {
                (*(*t).t[i as usize]).t[j as usize] = val;
            }
            let p = unsafe { &mut (*(*t).t[i as usize]).t[j as usize] as *mut Be128 };
            unsafe {
                gf128mul_x8_bbe(p);
            }
            j >>= 1;
        }
    }

    t
}

kernel::export_c_symbol!(gf128mul_init_64k_bbe);

/// Multiplies `a` by the constant factor represented by the 64k bbe table `t`.
///
/// # Safety
/// `a` must be a valid pointer to a `Be128` value. `t` must be a valid
/// initialized table returned by `gf128mul_init_64k_bbe`.
#[no_mangle]
pub unsafe extern "C" fn gf128mul_64k_bbe(a: *mut Be128, t: *const Gf128mul64k) {
    let ap = a as *mut u8;
    let mut r: [Be128; 1] = [Be128::ZERO; 1];
    let mut i: i32;

    let idx0 = unsafe { *ap.add(15) } as usize;
    unsafe {
        r[0] = (*(*t).t[0]).t[idx0];
    }

    i = 1;
    while i < 16 {
        let idx = unsafe { *ap.add((15 - i) as usize) } as usize;
        let p = unsafe { &(*(*t).t[i as usize]).t[idx] as *const Be128 };
        unsafe {
            be128_xor(&mut r[0] as *mut Be128, &r[0] as *const Be128, p);
        }
        i += 1;
    }

    unsafe {
        *a = r[0];
    }
}

kernel::export_c_symbol!(gf128mul_64k_bbe);


#[kunit_tests(gf128mul_rust)]
mod tests {
    use super::*;

    fn bytes_eq(a: &[u8], b: &[u8]) -> bool {
        a.len() == b.len() && a.iter().zip(b.iter()).all(|(x, y)| x == y)
    }

    fn be128_from_bytes(bytes: &[u8; 16]) -> Be128 {
        let mut value = Be128::ZERO;
        // SAFETY: both objects are 16 bytes and the source/destination do not overlap.
        unsafe {
            ptr::copy_nonoverlapping(
                bytes.as_ptr(),
                &mut value as *mut Be128 as *mut u8,
                16,
            );
        }
        value
    }

    fn le128_from_bytes(bytes: &[u8; 16]) -> Le128 {
        let mut value = Le128 { a: 0, b: 0 };
        // SAFETY: both objects are 16 bytes and the source/destination do not overlap.
        unsafe {
            ptr::copy_nonoverlapping(
                bytes.as_ptr(),
                &mut value as *mut Le128 as *mut u8,
                16,
            );
        }
        value
    }

    fn be128_bytes(value: &Be128) -> [u8; 16] {
        let mut bytes = [0u8; 16];
        // SAFETY: both objects are 16 bytes and the source/destination do not overlap.
        unsafe {
            ptr::copy_nonoverlapping(
                value as *const Be128 as *const u8,
                bytes.as_mut_ptr(),
                16,
            );
        }
        bytes
    }

    fn le128_bytes(value: &Le128) -> [u8; 16] {
        let mut bytes = [0u8; 16];
        // SAFETY: both objects are 16 bytes and the source/destination do not overlap.
        unsafe {
            ptr::copy_nonoverlapping(
                value as *const Le128 as *const u8,
                bytes.as_mut_ptr(),
                16,
            );
        }
        bytes
    }

    /// Independent schoolbook multiplication oracle for the bbe representation.
    ///
    /// In bbe memory order the big-endian integer bit `k` is the coefficient of
    /// x^k. Multiplication is carryless multiplication reduced by
    /// x^128 = x^7 + x^2 + x + 1. This deliberately does not use the table or
    /// byte-at-a-time implementation being tested.
    fn reference_mul_bbe(a: &[u8; 16], b: &[u8; 16]) -> [u8; 16] {
        let mut multiplicand = u128::from_be_bytes(*a);
        let multiplier = u128::from_be_bytes(*b);
        let mut result = 0u128;
        let mut bit = 0u32;
        while bit < 128 {
            if ((multiplier >> bit) & 1) != 0 {
                result ^= multiplicand;
            }
            let carry = (multiplicand >> 127) & 1;
            multiplicand = multiplicand.wrapping_shl(1);
            if carry != 0 {
                multiplicand ^= 0x87;
            }
            bit += 1;
        }
        result.to_be_bytes()
    }

    fn gf128mul_lle_bytes(a: &[u8; 16], b: &[u8; 16]) -> [u8; 16] {
        let mut av = be128_from_bytes(a);
        let bv = be128_from_bytes(b);
        // SAFETY: both pointed-to objects are valid for the duration of the call.
        unsafe {
            gf128mul_lle(&mut av as *mut Be128, &bv as *const Be128);
        }
        be128_bytes(&av)
    }

    fn gf128mul_64k_bbe_bytes(a: &[u8; 16], g: &[u8; 16]) -> [u8; 16] {
        let mut av = be128_from_bytes(a);
        let gv = be128_from_bytes(g);
        // SAFETY: `gv` is valid for initialization, and the returned table is freed below.
        let table = unsafe { gf128mul_init_64k_bbe(&gv as *const Be128) };
        assert!(!table.is_null());
        // SAFETY: `av` and the initialized table are valid for the duration of the call.
        unsafe {
            gf128mul_64k_bbe(&mut av as *mut Be128, table as *const Gf128mul64k);
            gf128mul_free_64k(table);
        }
        be128_bytes(&av)
    }

    #[test]
    fn reduction_tables_match_const_generators() {
        let mut i = 0usize;
        while i < 256 {
            assert_eq!(super::GF128MUL_TABLE_BE[i] as u16, super::xda_be(i as u16));
            i += 1;
        }
        assert_eq!(super::xda_be(0x00), 0x0000);
        assert_eq!(super::xda_be(0x01), 0x0087);
        assert_eq!(super::xda_be(0x80), 0x4380);
        assert_eq!(super::xda_be(0xff), 0x7d7d);
        assert_eq!(super::xda_le(0x00), 0x0000);
        assert_eq!(super::xda_le(0x01), 0x01c2);
        assert_eq!(super::xda_le(0x80), 0xe100);
        assert_eq!(super::xda_le(0xff), 0xbebe);
    }

    #[test]
    fn mask_from_bit_exact_edges() {
        assert_eq!(super::gf128mul_mask_from_bit(1, 0), u64::MAX);
        assert_eq!(super::gf128mul_mask_from_bit(0, 0), 0);
        assert_eq!(super::gf128mul_mask_from_bit(1u64 << 63, 63), u64::MAX);
        assert_eq!(super::gf128mul_mask_from_bit(0, 63), 0);
    }

    #[test]
    fn x8_ble_upstream_oracle_vectors_and_aliasing() {
        let vectors: [([u8; 16], [u8; 16]); 3] = [
            (
                [0x11, 0x22, 0x36, 0x47, 0x5b, 0x6c, 0x80, 0x91,
                 0xa5, 0xb6, 0xca, 0xdb, 0xef, 0x00, 0x14, 0x25],
                [0x25, 0x11, 0x22, 0x36, 0x47, 0x5b, 0x6c, 0x80,
                 0x77, 0xee, 0xb6, 0xca, 0xdb, 0xef, 0x00, 0x14],
            ),
            (
                [0x22, 0x33, 0x47, 0x58, 0x6c, 0x7d, 0x91, 0xa2,
                 0xb6, 0xc7, 0xdb, 0xec, 0x00, 0x11, 0x25, 0x36],
                [0x36, 0x22, 0x33, 0x47, 0x58, 0x6c, 0x7d, 0x91,
                 0x6e, 0xe4, 0xc7, 0xdb, 0xec, 0x00, 0x11, 0x25],
            ),
            (
                [0x33, 0x44, 0x58, 0x69, 0x7d, 0x8e, 0xa2, 0xb3,
                 0xc7, 0xd8, 0xec, 0xfd, 0x11, 0x22, 0x36, 0x47],
                [0x47, 0x33, 0x44, 0x58, 0x69, 0x7d, 0x8e, 0xa2,
                 0x99, 0x9d, 0xd8, 0xec, 0xfd, 0x11, 0x22, 0x36],
            ),
        ];
        let mut i = 0usize;
        while i < vectors.len() {
            let input = le128_from_bytes(&vectors[i].0);
            let mut output = Le128 { a: 0, b: 0 };
            // SAFETY: separate valid input/output objects.
            unsafe {
                gf128mul_x8_ble(&mut output as *mut Le128, &input as *const Le128);
            }
            assert!(bytes_eq(&le128_bytes(&output), &vectors[i].1));

            let mut inplace = le128_from_bytes(&vectors[i].0);
            // SAFETY: the implementation reads the input before writing the result, as upstream does.
            unsafe {
                gf128mul_x8_ble(&mut inplace as *mut Le128, &inplace as *const Le128);
            }
            assert!(bytes_eq(&le128_bytes(&inplace), &vectors[i].1));
            i += 1;
        }
    }

    #[test]
    fn lle_upstream_oracle_vectors() {
        let vectors: [([u8; 16], [u8; 16], [u8; 16]); 3] = [
            (
                [0x11, 0x22, 0x36, 0x47, 0x5b, 0x6c, 0x80, 0x91,
                 0xa5, 0xb6, 0xca, 0xdb, 0xef, 0x00, 0x14, 0x25],
                [0x2e, 0x3f, 0x53, 0x64, 0x78, 0x89, 0x9d, 0xae,
                 0xc2, 0xd3, 0xe7, 0xf8, 0x0c, 0x1d, 0x31, 0x42],
                [0xcd, 0xdf, 0x8f, 0xd7, 0x74, 0x44, 0xf0, 0x98,
                 0x18, 0x49, 0x5f, 0x49, 0xb4, 0x76, 0x30, 0x9f],
            ),
            (
                [0x22, 0x33, 0x47, 0x58, 0x6c, 0x7d, 0x91, 0xa2,
                 0xb6, 0xc7, 0xdb, 0xec, 0x00, 0x11, 0x25, 0x36],
                [0x57, 0x68, 0x7c, 0x8d, 0xa1, 0xb2, 0xc6, 0xd7,
                 0xeb, 0xfc, 0x10, 0x21, 0x35, 0x46, 0x5a, 0x6b],
                [0xba, 0x84, 0x66, 0xb1, 0x7c, 0xb6, 0x9f, 0x7f,
                 0x3b, 0xb0, 0x1e, 0x55, 0xef, 0x48, 0xdd, 0xb0],
            ),
            (
                [0x33, 0x44, 0x58, 0x69, 0x7d, 0x8e, 0xa2, 0xb3,
                 0xc7, 0xd8, 0xec, 0xfd, 0x11, 0x22, 0x36, 0x47],
                [0x80, 0x91, 0xa5, 0xb6, 0xca, 0xdb, 0xef, 0x00,
                 0x14, 0x25, 0x39, 0x4a, 0x5e, 0x6f, 0x83, 0x94],
                [0x56, 0xd6, 0xbc, 0x3b, 0xe5, 0x45, 0xf9, 0x1e,
                 0x4b, 0x73, 0x11, 0xa1, 0xcb, 0x03, 0xf1, 0x0d],
            ),
        ];
        let mut i = 0usize;
        while i < vectors.len() {
            assert!(bytes_eq(&gf128mul_lle_bytes(&vectors[i].0, &vectors[i].1), &vectors[i].2));
            i += 1;
        }
    }

    #[test]
    fn lle_zero_and_identity_properties() {
        let input: [u8; 16] = [0x11, 0x22, 0x36, 0x47, 0x5b, 0x6c, 0x80, 0x91,
                               0xa5, 0xb6, 0xca, 0xdb, 0xef, 0x00, 0x14, 0x25];
        let zero = [0u8; 16];
        let mut one_lle = [0u8; 16];
        one_lle[0] = 0x80;
        assert!(bytes_eq(&gf128mul_lle_bytes(&input, &zero), &zero));
        assert!(bytes_eq(&gf128mul_lle_bytes(&input, &one_lle), &input));
        assert!(bytes_eq(&gf128mul_lle_bytes(&zero, &input), &zero));
    }

    #[test]
    fn bbe_64k_matches_independent_reference() {
        let vectors: [([u8; 16], [u8; 16]); 5] = [
            (
                [0x11, 0x22, 0x36, 0x47, 0x5b, 0x6c, 0x80, 0x91,
                 0xa5, 0xb6, 0xca, 0xdb, 0xef, 0x00, 0x14, 0x25],
                [0x2e, 0x3f, 0x53, 0x64, 0x78, 0x89, 0x9d, 0xae,
                 0xc2, 0xd3, 0xe7, 0xf8, 0x0c, 0x1d, 0x31, 0x42],
            ),
            (
                [0x22, 0x33, 0x47, 0x58, 0x6c, 0x7d, 0x91, 0xa2,
                 0xb6, 0xc7, 0xdb, 0xec, 0x00, 0x11, 0x25, 0x36],
                [0x57, 0x68, 0x7c, 0x8d, 0xa1, 0xb2, 0xc6, 0xd7,
                 0xeb, 0xfc, 0x10, 0x21, 0x35, 0x46, 0x5a, 0x6b],
            ),
            (
                [0x33, 0x44, 0x58, 0x69, 0x7d, 0x8e, 0xa2, 0xb3,
                 0xc7, 0xd8, 0xec, 0xfd, 0x11, 0x22, 0x36, 0x47],
                [0x80, 0x91, 0xa5, 0xb6, 0xca, 0xdb, 0xef, 0x00,
                 0x14, 0x25, 0x39, 0x4a, 0x5e, 0x6f, 0x83, 0x94],
            ),
            ([0u8; 16], [0x80, 0x91, 0xa5, 0xb6, 0xca, 0xdb, 0xef, 0x00,
                         0x14, 0x25, 0x39, 0x4a, 0x5e, 0x6f, 0x83, 0x94]),
            ([0x80, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
              0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00],
             [0x80, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
              0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00]),
        ];
        let mut i = 0usize;
        while i < vectors.len() {
            let expected = reference_mul_bbe(&vectors[i].0, &vectors[i].1);
            assert!(bytes_eq(&gf128mul_64k_bbe_bytes(&vectors[i].0, &vectors[i].1), &expected));
            i += 1;
        }
    }

    #[test]
    fn bbe_64k_upstream_oracle_and_identity() {
        let a: [u8; 16] = [0x11, 0x22, 0x36, 0x47, 0x5b, 0x6c, 0x80, 0x91,
                           0xa5, 0xb6, 0xca, 0xdb, 0xef, 0x00, 0x14, 0x25];
        let g: [u8; 16] = [0x2e, 0x3f, 0x53, 0x64, 0x78, 0x89, 0x9d, 0xae,
                           0xc2, 0xd3, 0xe7, 0xf8, 0x0c, 0x1d, 0x31, 0x42];
        let expected: [u8; 16] = [0x21, 0x2e, 0xe8, 0x9e, 0x16, 0xe5, 0x28, 0x0b,
                                  0x79, 0x9f, 0x2b, 0xf9, 0x8d, 0xf2, 0xc0, 0xdb];
        assert!(bytes_eq(&gf128mul_64k_bbe_bytes(&a, &g), &expected));

        let mut one = [0u8; 16];
        one[15] = 1;
        assert!(bytes_eq(&gf128mul_64k_bbe_bytes(&one, &one), &one));
        assert!(bytes_eq(&gf128mul_64k_bbe_bytes(&a, &one), &a));
    }
}
