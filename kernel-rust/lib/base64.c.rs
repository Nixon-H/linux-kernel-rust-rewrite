// SPDX-License-Identifier: GPL-2.0
//! Genuine source-level Rust port of Linux 7.3.7 `lib/base64.c`.
//!
//! The object has no semantic undefined externs.  It preserves upstream's
//! exact table-driven encoder/decoder state machines, including non-NUL
//! output, caller-controlled padding mode, unpadded-tail rejection masks,
//! signed reverse-table entries, partial-output behavior before an error, and
//! enum-indexed unchecked table selection under the upstream ABI contract.
//! The two reverse/forward tables are immutable exact-name oracle-local data
//! and are localized to the oracle binding class during object composition.
//! Compiler-generated `.discard.addressable` export metadata is dead
//! link-discarded noise and is intentionally not reproduced.

use kernel::ffi::{c_char, c_int, c_uint};
use kernel::prelude::*;

const _: () = assert!(core::mem::size_of::<bool>() == 1);
const _: () = assert!(core::mem::size_of::<c_int>() == 4);
const _: () = assert!(core::mem::size_of::<c_uint>() == 4);

const BASE64_STD: c_uint = 0;
const BASE64_URLSAFE: c_uint = 1;
const BASE64_IMAP: c_uint = 2;

const _: () = assert!(BASE64_STD == 0 && BASE64_URLSAFE == 1 && BASE64_IMAP == 2);

const fn rev_entry(v: u8, ch62: u8, ch63: u8) -> i8 {
    if v >= b'A' && v <= b'Z' {
        (v - b'A') as i8
    } else if v >= b'a' && v <= b'z' {
        (v - b'a') as i8 + 26
    } else if v >= b'0' && v <= b'9' {
        (v - b'0') as i8 + 52
    } else if v == ch62 {
        62
    } else if v == ch63 {
        63
    } else {
        -1
    }
}

const fn build_rev_map(ch62: u8, ch63: u8) -> [i8; 256] {
    let mut table = [-1_i8; 256];
    let mut v = 0usize;
    while v < 256 {
        table[v] = rev_entry(v as u8, ch62, ch63);
        v += 1;
    }
    table
}

/// Upstream `base64_rev_maps`: signed reverse lookup tables for STD,
/// URLSAFE, and IMAP variants in enum order.  The exact symbol is localized
/// after compile because the oracle table is TU-local.
#[export_name = "base64_rev_maps"]
static BASE64_REV_MAPS: [[i8; 256]; 3] = [
    build_rev_map(b'+', b'/'),
    build_rev_map(b'-', b'_'),
    build_rev_map(b'+', b','),
];

/// Upstream `base64_tables`: three NUL-terminated 64-byte alphabets in enum
/// order.  The exact symbol is localized after compile because the oracle
/// table is TU-local.
#[export_name = "base64_tables"]
static BASE64_TABLES: [[u8; 65]; 3] = [
    *b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/\0",
    *b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_\0",
    *b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+,\0",
];

const _: () = assert!(BASE64_TABLES[0][64] == 0);
const _: () = assert!(BASE64_TABLES[1][64] == 0);
const _: () = assert!(BASE64_TABLES[2][64] == 0);
const _: () = assert!(BASE64_REV_MAPS[BASE64_STD as usize][b'A' as usize] == 0);
const _: () = assert!(BASE64_REV_MAPS[BASE64_STD as usize][b'/' as usize] == 63);
const _: () = assert!(BASE64_REV_MAPS[BASE64_URLSAFE as usize][b'-' as usize] == 62);
const _: () = assert!(BASE64_REV_MAPS[BASE64_IMAP as usize][b',' as usize] == 63);

/// Return the unchecked enum-selected forward table row.
#[inline(always)]
fn forward_table(variant: c_uint) -> *const u8 {
    // Upstream indexes the table without a runtime validity branch; a valid
    // enum value is part of the ABI contract.  Raw row arithmetic avoids
    // introducing a panic path that does not exist in C.
    core::ptr::addr_of!(BASE64_TABLES)
        .cast::<[u8; 65]>()
        .wrapping_add(variant as usize)
        .cast::<u8>()
}

/// Return the unchecked enum-selected signed reverse table row.
#[inline(always)]
fn reverse_table(variant: c_uint) -> *const i8 {
    // Same unchecked upstream enum-index contract as forward_table().
    core::ptr::addr_of!(BASE64_REV_MAPS)
        .cast::<[i8; 256]>()
        .wrapping_add(variant as usize)
        .cast::<i8>()
}

/// Read input bytes.
///
/// # Safety
///
/// The caller must satisfy the exported function's counted input-storage
/// contract.
#[inline(always)]
unsafe fn read_u8(p: *const u8) -> u8 {
    // SAFETY: the counted input contract makes this byte readable.
    unsafe { core::ptr::read(p) }
}

/// Write one encoded output character.
///
/// # Safety
///
/// `dst` must be writable under the caller's output-size contract.
#[inline(always)]
unsafe fn write_char(dst: *mut c_char, value: u8) {
    // SAFETY: output storage is writable under the caller contract.
    unsafe { core::ptr::write(dst, value as c_char) }
}

/// Write one decoded output byte.
///
/// # Safety
///
/// `dst` must be writable under the caller's output-size contract.
#[inline(always)]
unsafe fn write_u8(dst: *mut u8, value: u8) {
    // SAFETY: output storage is writable under the caller contract.
    unsafe { core::ptr::write(dst, value) }
}

/// Base64-encode binary data.
///
/// # Safety
///
/// Upstream C ABI contract: `srclen` bytes at `src` are readable when the
/// length is positive, and `dst` is writable for the encoded length selected
/// by `padding`.  `variant` is a valid base64 variant.
#[inline(never)]
#[export]
pub unsafe extern "C" fn base64_encode(
    mut src: *const u8,
    mut srclen: c_int,
    dst: *mut c_char,
    padding: bool,
    variant: c_uint,
) -> c_int {
    let mut ac: u32;
    let mut cp = dst;
    let table = forward_table(variant);

    while srclen >= 3 {
        // SAFETY: the loop bound makes three input bytes readable.
        ac = unsafe {
            ((read_u8(src) as u32) << 16)
                | ((read_u8(src.wrapping_add(1)) as u32) << 8)
                | (read_u8(src.wrapping_add(2)) as u32)
        };
        // SAFETY: the upstream output-size contract provides four bytes for
        // every complete input triple.
        unsafe {
            write_char(cp, core::ptr::read(table.add((ac >> 18) as usize)));
            cp = cp.wrapping_add(1);
            write_char(cp, core::ptr::read(table.add(((ac >> 12) & 0x3f) as usize)));
            cp = cp.wrapping_add(1);
            write_char(cp, core::ptr::read(table.add(((ac >> 6) & 0x3f) as usize)));
            cp = cp.wrapping_add(1);
            write_char(cp, core::ptr::read(table.add((ac & 0x3f) as usize)));
            cp = cp.wrapping_add(1);
        }

        src = src.wrapping_add(3);
        srclen = srclen.wrapping_sub(3);
    }

    match srclen {
        2 => {
            // SAFETY: the residual length makes two input bytes readable.
            ac = unsafe {
                ((read_u8(src) as u32) << 16)
                    | ((read_u8(src.wrapping_add(1)) as u32) << 8)
            };
            // SAFETY: the upstream output-size contract covers this tail and
            // optional padding byte.
            unsafe {
                write_char(cp, core::ptr::read(table.add((ac >> 18) as usize)));
                cp = cp.wrapping_add(1);
                write_char(cp, core::ptr::read(table.add(((ac >> 12) & 0x3f) as usize)));
                cp = cp.wrapping_add(1);
                write_char(cp, core::ptr::read(table.add(((ac >> 6) & 0x3f) as usize)));
                cp = cp.wrapping_add(1);
                if padding {
                    write_char(cp, b'=');
                    cp = cp.wrapping_add(1);
                }
            }
        }
        1 => {
            // SAFETY: the residual length makes one input byte readable.
            ac = unsafe { (read_u8(src) as u32) << 16 };
            // SAFETY: the upstream output-size contract covers this tail and
            // optional padding bytes.
            unsafe {
                write_char(cp, core::ptr::read(table.add((ac >> 18) as usize)));
                cp = cp.wrapping_add(1);
                write_char(cp, core::ptr::read(table.add(((ac >> 12) & 0x3f) as usize)));
                cp = cp.wrapping_add(1);
                if padding {
                    write_char(cp, b'=');
                    cp = cp.wrapping_add(1);
                    write_char(cp, b'=');
                    cp = cp.wrapping_add(1);
                }
            }
        }
        _ => {}
    }

    (cp as usize).wrapping_sub(dst as usize) as c_int
}

/// Decode a Base64 string.
///
/// # Safety
///
/// Upstream C ABI contract: `srclen` bytes at `src` are readable when the
/// length is positive and `dst` is writable for every complete output quantum
/// produced before the first error.  `variant` is a valid base64 variant.
#[inline(never)]
#[export]
pub unsafe extern "C" fn base64_decode(
    src: *const c_char,
    mut srclen: c_int,
    dst: *mut u8,
    mut padding: bool,
    variant: c_uint,
) -> c_int {
    let mut bp = dst;
    let table = reverse_table(variant);
    let mut s = src.cast::<u8>();

    while srclen >= 4 {
        // SAFETY: the loop bound makes four input bytes readable.
        let input = unsafe {
            [
                core::ptr::read(table.add(read_u8(s) as usize)),
                core::ptr::read(table.add(read_u8(s.wrapping_add(1)) as usize)),
                core::ptr::read(table.add(read_u8(s.wrapping_add(2)) as usize)),
                core::ptr::read(table.add(read_u8(s.wrapping_add(3)) as usize)),
            ]
        };
        let val = ((input[0] as i32) << 18)
            | ((input[1] as i32) << 12)
            | ((input[2] as i32) << 6)
            | (input[3] as i32);

        if val < 0 {
            // SAFETY: bytes two and three are inside the same four-byte
            // quantum bounded above.
            if !padding
                || srclen != 4
                || unsafe { read_u8(s.wrapping_add(3)) } != b'='
            {
                return -1;
            }
            padding = false;
            // SAFETY: byte two is inside the same quantum.
            srclen = if unsafe { read_u8(s.wrapping_add(2)) } == b'=' {
                2
            } else {
                3
            };
            break;
        }

        // SAFETY: every complete valid quantum produces exactly three writable
        // output bytes under the upstream output-size contract.
        unsafe {
            write_u8(bp, (val >> 16) as u8);
            bp = bp.wrapping_add(1);
            write_u8(bp, (val >> 8) as u8);
            bp = bp.wrapping_add(1);
            write_u8(bp, val as u8);
            bp = bp.wrapping_add(1);
        }

        s = s.wrapping_add(4);
        srclen = srclen.wrapping_sub(4);
    }

    if srclen == 0 {
        return (bp as usize).wrapping_sub(dst as usize) as c_int;
    }
    if padding || srclen == 1 {
        return -1;
    }

    // SAFETY: the residual length is at least two here, and the upstream
    // counted-input contract covers bytes zero and one.
    let mut val = unsafe {
        ((core::ptr::read(table.add(read_u8(s) as usize)) as i32) << 12)
            | ((core::ptr::read(table.add(read_u8(s.wrapping_add(1)) as usize)) as i32) << 6)
    };

    if srclen == 2 {
        if ((val as u32) & 0x8000_03ff) != 0 {
            return -1;
        }
        // SAFETY: one output byte is writable for a valid two-character tail.
        unsafe {
            write_u8(bp, (val >> 10) as u8);
            bp = bp.wrapping_add(1);
        }
    } else {
        // SAFETY: the residual length is at least three in this branch.
        val |= unsafe {
            core::ptr::read(table.add(read_u8(s.wrapping_add(2)) as usize)) as i32
        };
        if ((val as u32) & 0x8000_0003) != 0 {
            return -1;
        }
        // SAFETY: two output bytes are writable for a valid three-character tail.
        unsafe {
            write_u8(bp, (val >> 10) as u8);
            bp = bp.wrapping_add(1);
            write_u8(bp, (val >> 2) as u8);
            bp = bp.wrapping_add(1);
        }
    }

    (bp as usize).wrapping_sub(dst as usize) as c_int
}

// Upstream export order is base64_encode then base64_decode, and both records
// carry GPL license bytes.  One assembly item preserves that order.
#[cfg(target_pointer_width = "64")]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_base64_encode:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad base64_encode",
    "__export_symbol_base64_decode:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad base64_decode",
    ".previous",
);

#[cfg(not(target_pointer_width = "64"))]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_base64_encode:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long base64_encode",
    "__export_symbol_base64_decode:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long base64_decode",
    ".previous",
);
