// SPDX-License-Identifier: GPL-2.0-only
//! Genuine source-level Rust port of Linux 7.3.7 `lib/hexdump.c`.
//!
//! The active x86-64 configuration has `CONFIG_PRINTK=y`, so both
//! `print_hex_dump()` and the buffer formatter are compiled in exactly as
//! upstream.  The object has three semantic externs: the `_ctype` constant
//! table (shared with `lib/ctype.c`, an explicit migration boundary C file),
//! variadic `snprintf`, and variadic `_printk`.  Both variadic callees remain
//! separate translation units; the composition here is the exact upstream
//! call-site set with upstream's exact format strings and argument types.
//!
//! All byte/digit arithmetic is in the C `int`/unsigned modulo domain and is
//! written with explicit wrapping operations because kernel rustc is invoked
//! with overflow checks while the C arithmetic domain is wrapping.  Divisions
//! and remainders are upstream unsigned long/int operations whose divisors
//! are nonzero by construction (`groupsize` is validated before use, and
//! `rowsize` is normalized to 16 or 32); they are computed with wrapping or
//! explicit operations so that no Rust panic path is introduced into this
//! freestanding object.
//!
//! `hex_to_bin()` is upstream's deliberately branchless cryptographic-key
//! parser: it has no data-dependent conditions or memory accesses, and that
//! property is preserved exactly.  Compiler-generated `.discard.addressable`
//! export metadata in the C oracle is dead link-discarded data and is
//! intentionally not reproduced.

use kernel::bindings;
use kernel::ffi::{c_char, c_int, c_uchar, c_void};
use kernel::prelude::*;

const _: () = assert!(core::mem::size_of::<c_int>() == 4);
const _: () = assert!(core::mem::size_of::<usize>() == 8);
const _: () = assert!(core::mem::size_of::<bool>() == 1);

const EINVAL: c_int = 22;

/// Upstream `_P|_U|_L|_D|_SP` mask used by the `isprint()` composition.
const ISPRINT_MASK: u8 = 0x10 | 0x01 | 0x02 | 0x04 | 0x80;

/// Upstream `hex_asc`: lowercase hex digit table, NUL terminated.
///
/// The exact symbol is global read-only data in the oracle and is exported.
#[export_name = "hex_asc"]
static HEX_ASC: [u8; 17] = *b"0123456789abcdef\0";

/// Upstream `hex_asc_upper`: uppercase hex digit table, NUL terminated.
///
/// The exact symbol is global read-only data in the oracle and is exported.
#[export_name = "hex_asc_upper"]
static HEX_ASC_UPPER: [u8; 17] = *b"0123456789ABCDEF\0";

extern "C" {
    /// Incomplete upstream ctype table declaration, indexed 0..=255.
    static _ctype: [u8; 0];
}

/// Upstream `__ismask()` read of the shared ctype table.
///
/// # Safety
///
/// Reads the ctype table entry for a byte value.  `_ctype` is the kernel's
/// canonical 256-entry table; the byte index is total.
#[inline(always)]
unsafe fn ctype_mask(c: u8) -> u8 {
    // SAFETY: `_ctype` is the kernel's 256-entry ctype table; indexing it by
    // an unsigned char value is exactly the upstream __ismask composition.
    unsafe { core::ptr::read((&raw const _ctype).cast::<u8>().add(c as usize)) }
}

/// Sign extension of a C `int` to the machine word, as used by the usual
/// arithmetic conversions when an int operand meets a size_t operand.
#[inline(always)]
fn int_as_size(v: c_int) -> usize {
    (v as i64) as usize
}

/// x86-64 unsigned 64-bit division remainder with upstream C trap behavior.
///
/// Rust's `%` operator emits a division-by-zero panic path even though the
/// divisor here is nonzero by construction.  That panic path would introduce
/// a semantic extern absent from the C oracle.  The x86 `div` instruction
/// instead preserves the upstream hardware division exception for a violated
/// contract and has no Rust panic or helper dependency.
#[inline(always)]
fn urem64(dividend: usize, divisor: usize) -> usize {
    let remainder: usize;
    // SAFETY: `div` consumes RDX:RAX.  RDX starts at zero because the C
    // operation is 64-bit unsigned division; the divisor contract is exactly
    // upstream's (nonzero), and a violation raises the same divide exception
    // rather than entering a Rust panic routine.
    unsafe {
        core::arch::asm!(
            "div {divisor}",
            inout("rax") dividend => _,
            inout("rdx") 0usize => remainder,
            divisor = in(reg) divisor,
            options(att_syntax, nostack),
        );
    }
    remainder
}

/// x86-64 unsigned 64-bit division quotient, same contract as [`urem64`].
#[inline(always)]
fn udiv64(dividend: usize, divisor: usize) -> usize {
    let quotient: usize;
    // SAFETY: same division contract as urem64; quotient cannot overflow
    // because RDX is zero.
    unsafe {
        core::arch::asm!(
            "div {divisor}",
            inout("rax") dividend => quotient,
            inout("rdx") 0usize => _,
            divisor = in(reg) divisor,
            options(att_syntax, nostack),
        );
    }
    quotient
}

/// x86-64 signed 32-bit division quotient with upstream C trap behavior.
///
/// `cltd; idiv` is exactly the oracle's composition for the upstream int
/// division: a zero divisor or the INT_MIN/-1 overflow raises the hardware
/// divide exception instead of a Rust panic path.
#[inline(always)]
fn sdiv32(dividend: c_int, divisor: c_int) -> c_int {
    let quotient: c_int;
    // SAFETY: `cltd` sign-extends EAX into EDX exactly as the oracle does for
    // int division; the divisor contract is upstream's and violations raise
    // the same divide exception rather than entering a Rust panic routine.
    unsafe {
        core::arch::asm!(
            "cltd",
            "idiv {divisor:e}",
            inout("eax") dividend => quotient,
            out("edx") _,
            divisor = in(reg) divisor,
            options(att_syntax, nostack),
        );
    }
    quotient
}

/// Convert one hex digit to its value, or -1 for bad input.
///
/// This is upstream's branchless constant-time digit parser bit for bit:
/// both digit classes are decoded with masking arithmetic and the two partial
/// results are summed with -1.  There are no data-dependent branches or
/// memory accesses, as required by its cryptographic-key callers.
#[inline(never)]
#[export]
pub unsafe extern "C" fn hex_to_bin(ch: c_uchar) -> c_int {
    let ch = ch as u32;
    let cu = ch & 0xdf;
    // Each subtraction is int arithmetic modulo 2^32; the casts to unsigned
    // in upstream select logical shifts.  The constant offsets fold the
    // upstream character arithmetic: '0' = 0x30, '9' = 0x39, 'A' = 0x41,
    // 'F' = 0x46.
    let digit_term = ch.wrapping_sub(0x2f) // ch - '0' + 1
        & (ch.wrapping_sub(0x3a) & (0x2fu32).wrapping_sub(ch)).wrapping_shr(8);
    let alpha_term = cu.wrapping_sub(0x36) // cu - 'A' + 11
        & (cu.wrapping_sub(0x47) & (0x40u32).wrapping_sub(cu)).wrapping_shr(8);
    digit_term
        .wrapping_add(alpha_term)
        .wrapping_sub(1) as c_int
}

/// Convert an ASCII hexadecimal string to binary.
///
/// # Safety
///
/// Upstream C ABI contract: `src` references `2 * count` readable bytes and
/// `dst` is writable for `count` bytes.  The partial output written before an
/// invalid digit is part of upstream's observable behavior.
#[inline(never)]
#[export]
pub unsafe extern "C" fn hex2bin(
    mut dst: *mut bindings::u8_,
    mut src: *const c_char,
    mut count: usize,
) -> c_int {
    while count != 0 {
        count = count.wrapping_sub(1);
        // SAFETY: the upstream counted-input contract covers both hex digit
        // bytes of this output byte.
        let hi = unsafe {
            let c = core::ptr::read(src) as u8;
            src = src.wrapping_add(1);
            hex_to_bin(c)
        };
        if hi < 0 {
            return -EINVAL;
        }
        // SAFETY: same counted-input contract for the low digit.
        let lo = unsafe {
            let c = core::ptr::read(src) as u8;
            src = src.wrapping_add(1);
            hex_to_bin(c)
        };
        if lo < 0 {
            return -EINVAL;
        }
        // SAFETY: the upstream output contract provides `count` writable
        // bytes at dst.
        unsafe {
            core::ptr::write(dst, ((hi << 4) | lo) as u8);
        }
        dst = dst.wrapping_add(1);
    }
    0
}

/// Convert binary data to an ASCII hexadecimal string.
///
/// # Safety
///
/// Upstream C ABI contract: `src` references `count` readable bytes and `dst`
/// is writable for `2 * count` bytes.  Output is not NUL terminated, exactly
/// as upstream.
#[inline(never)]
#[export]
pub unsafe extern "C" fn bin2hex(
    mut dst: *mut c_char,
    src: *const c_void,
    mut count: usize,
) -> *mut c_char {
    let mut cur = src.cast::<u8>();
    while count != 0 {
        count = count.wrapping_sub(1);
        // SAFETY: the upstream counted-input contract covers this byte.
        let byte = unsafe { core::ptr::read(cur) };
        cur = cur.wrapping_add(1);
        // SAFETY: the upstream output contract provides two writable bytes
        // per input byte.  This pair of stores is upstream's hex_byte_pack()
        // composition against this object's own hex_asc table.
        unsafe {
            core::ptr::write(dst, HEX_ASC[((byte & 0xf0) >> 4) as usize] as c_char);
            core::ptr::write(dst.wrapping_add(1), HEX_ASC[(byte & 0x0f) as usize] as c_char);
        }
        dst = dst.wrapping_add(2);
    }
    dst
}

/// Compute `linebuflen - lx` in upstream's size_t arithmetic domain, with
/// the int operand sign-extended by the usual arithmetic conversions.
#[inline(always)]
fn remaining_len(linebuflen: usize, lx: c_int) -> usize {
    linebuflen.wrapping_sub(int_as_size(lx))
}

/// Convert a blob of data to "hex ASCII" in memory.
///
/// # Safety
///
/// Upstream C ABI contract: `buf` references `len` readable bytes, and
/// `linebuf` is writable for `linebuflen` bytes.  Output is always NUL
/// terminated within the upstream size arithmetic exactly as in C.
#[inline(never)]
#[export]
pub unsafe extern "C" fn hex_dump_to_buffer(
    buf: *const c_void,
    mut len: usize,
    mut rowsize: c_int,
    mut groupsize: c_int,
    linebuf: *mut c_char,
    linebuflen: usize,
    ascii: bool,
) -> c_int {
    let ptr = buf.cast::<u8>();
    let mut lx: c_int = 0;
    let mut j: c_int = 0;

    if rowsize != 16 && rowsize != 32 {
        rowsize = 16;
    }

    // `len > rowsize`: rowsize is positive int converted to size_t.
    if len > int_as_size(rowsize) {
        len = int_as_size(rowsize);
    }
    // Upstream is_power_of_2() is the unsigned-long expression
    // `n - 1 < (n ^ (n - 1))` applied to the sign-extended int value.
    let gs_long = int_as_size(groupsize);
    let is_pow2 = gs_long.wrapping_sub(1) < (gs_long ^ gs_long.wrapping_sub(1));
    if !is_pow2 || groupsize > 8 {
        groupsize = 1;
    }
    // `(len % groupsize) != 0` in the size_t domain.  The divisor cannot be
    // zero here: a zero input groupsize is not a power of two and was reset
    // to one.
    if urem64(len, int_as_size(groupsize)) != 0 {
        groupsize = 1;
    }

    // ngroups/ascii_column are upstream int arithmetic.  The divisions are
    // signed int divisions whose divisors are nonzero by the validation
    // above (rowsize in {16, 32}, groupsize never zero); wrapping division
    // matches wrapping machine arithmetic for every reachable input.
    let ngroups: c_int = (udiv64(len, int_as_size(groupsize)) as u32) as c_int;
    let ascii_column: c_int = rowsize
        .wrapping_mul(2)
        .wrapping_add(sdiv32(rowsize, groupsize))
        .wrapping_add(1);

    if linebuflen == 0 {
        return hex_dump_overflow_return(ascii, ascii_column, len, groupsize, ngroups);
    }

    if len == 0 {
        // nil: terminating NUL at position zero.
        // SAFETY: linebuflen is nonzero here, so one byte is writable under
        // the upstream contract.
        unsafe {
            core::ptr::write(linebuf, 0);
        }
        return 0;
    }

    // This block mirrors the upstream goto structure with explicit control
    // flow; `overflow2` writes the NUL terminator and falls through to the
    // overflow return value.
    'body: {
        if groupsize == 8 {
            let ptr8 = buf.cast::<u64>();
            while j < ngroups {
                // SAFETY: j < ngroups = len/8 valid input bytes cover this
                // group; the load is upstream's get_unaligned() composition.
                let v = unsafe {
                    core::ptr::read_unaligned(ptr8.wrapping_add(j as usize))
                };
                let space = remaining_len(linebuflen, lx);
                let ret = unsafe {
                    bindings::snprintf(
                        linebuf.wrapping_add(int_as_size(lx) as usize),
                        space,
                        c"%s%16.16llx".as_ptr().cast::<c_char>(),
                        if j != 0 { c" ".as_ptr().cast::<c_char>() } else { c"".as_ptr().cast::<c_char>() },
                        v,
                    )
                };
                // `ret >= linebuflen - lx`: ret is int sign-extended to
                // size_t exactly as upstream's comparison conversion.
                if int_as_size(ret) >= space {
                    return hex_dump_overflow_return(ascii, ascii_column, len, groupsize, ngroups);
                }
                lx = lx.wrapping_add(ret);
                j = j.wrapping_add(1);
            }
        } else if groupsize == 4 {
            let ptr4 = buf.cast::<u32>();
            while j < ngroups {
                // SAFETY: input contract covers this four-byte group;
                // get_unaligned() composition as upstream.
                let v = unsafe {
                    core::ptr::read_unaligned(ptr4.wrapping_add(j as usize))
                };
                let space = remaining_len(linebuflen, lx);
                let ret = unsafe {
                    bindings::snprintf(
                        linebuf.wrapping_add(int_as_size(lx) as usize),
                        space,
                        c"%s%8.8x".as_ptr().cast::<c_char>(),
                        if j != 0 { c" ".as_ptr().cast::<c_char>() } else { c"".as_ptr().cast::<c_char>() },
                        v,
                    )
                };
                if int_as_size(ret) >= space {
                    return hex_dump_overflow_return(ascii, ascii_column, len, groupsize, ngroups);
                }
                lx = lx.wrapping_add(ret);
                j = j.wrapping_add(1);
            }
        } else if groupsize == 2 {
            let ptr2 = buf.cast::<u16>();
            while j < ngroups {
                // SAFETY: input contract covers this two-byte group;
                // get_unaligned() composition as upstream.  Upstream passes
                // the u16 through the variadic default promotion to int.
                let v = unsafe {
                    core::ptr::read_unaligned(ptr2.wrapping_add(j as usize))
                };
                let space = remaining_len(linebuflen, lx);
                let ret = unsafe {
                    bindings::snprintf(
                        linebuf.wrapping_add(int_as_size(lx) as usize),
                        space,
                        c"%s%4.4x".as_ptr().cast::<c_char>(),
                        if j != 0 { c" ".as_ptr().cast::<c_char>() } else { c"".as_ptr().cast::<c_char>() },
                        v as c_int,
                    )
                };
                if int_as_size(ret) >= space {
                    return hex_dump_overflow_return(ascii, ascii_column, len, groupsize, ngroups);
                }
                lx = lx.wrapping_add(ret);
                j = j.wrapping_add(1);
            }
        } else {
            // `j < len`: len is at most rowsize (32) here, and j is int
            // sign-extended to size_t exactly as upstream.
            while int_as_size(j) < len {
                if linebuflen < int_as_size(lx.wrapping_add(2)) {
                    break 'body;
                }
                // SAFETY: the input contract covers len bytes.
                let ch = unsafe { core::ptr::read(ptr.wrapping_add(j as usize)) };
                // SAFETY: the lx+2 check above reproduces upstream's byte
                // availability invariant for this write.
                unsafe {
                    core::ptr::write(
                        linebuf.wrapping_add(int_as_size(lx) as usize),
                        HEX_ASC[((ch & 0xf0) >> 4) as usize] as c_char,
                    );
                }
                lx = lx.wrapping_add(1);
                if linebuflen < int_as_size(lx.wrapping_add(2)) {
                    break 'body;
                }
                // SAFETY: same upstream byte-availability invariant.
                unsafe {
                    core::ptr::write(
                        linebuf.wrapping_add(int_as_size(lx) as usize),
                        HEX_ASC[(ch & 0x0f) as usize] as c_char,
                    );
                }
                lx = lx.wrapping_add(1);
                if linebuflen < int_as_size(lx.wrapping_add(2)) {
                    break 'body;
                }
                // SAFETY: same upstream byte-availability invariant.
                unsafe {
                    core::ptr::write(linebuf.wrapping_add(int_as_size(lx) as usize), b' ' as c_char);
                }
                lx = lx.wrapping_add(1);
                j = j.wrapping_add(1);
            }
            if j != 0 {
                lx = lx.wrapping_sub(1);
            }
        }

        if !ascii {
            // nil
            // SAFETY: the loop invariant matches upstream: lx bytes have
            // been written and the terminating position is inside the
            // upstream caller's buffer arithmetic exactly as in C.
            unsafe {
                core::ptr::write(linebuf.wrapping_add(int_as_size(lx) as usize), 0);
            }
            return lx;
        }

        while lx < ascii_column {
            if linebuflen < int_as_size(lx.wrapping_add(2)) {
                break 'body;
            }
            // SAFETY: same upstream byte-availability invariant.
            unsafe {
                core::ptr::write(linebuf.wrapping_add(int_as_size(lx) as usize), b' ' as c_char);
            }
            lx = lx.wrapping_add(1);
        }
        j = 0;
        while int_as_size(j) < len {
            if linebuflen < int_as_size(lx.wrapping_add(2)) {
                break 'body;
            }
            // SAFETY: the input contract covers len bytes.
            let ch = unsafe { core::ptr::read(ptr.wrapping_add(j as usize)) };
            // (isascii(ch) && isprint(ch)) ? ch : '.', with upstream's
            // short-circuit order: isascii first, then the ctype table read.
            let out = if ch <= 0x7f && unsafe { ctype_mask(ch) } & ISPRINT_MASK != 0 {
                ch
            } else {
                b'.'
            };
            // SAFETY: same upstream byte-availability invariant.
            unsafe {
                core::ptr::write(linebuf.wrapping_add(int_as_size(lx) as usize), out as c_char);
            }
            lx = lx.wrapping_add(1);
            j = j.wrapping_add(1);
        }

        // nil
        // SAFETY: same upstream terminating-NUL invariant.
        unsafe {
            core::ptr::write(linebuf.wrapping_add(int_as_size(lx) as usize), 0);
        }
        return lx;
    }

    // overflow2: NUL-terminate at lx and fall through to the overflow return.
    // SAFETY: the overflow2 edges in upstream write the terminator at the
    // current position; this is the same byte position arithmetic.
    unsafe {
        core::ptr::write(linebuf.wrapping_add(int_as_size(lx) as usize), 0);
    }
    hex_dump_overflow_return(ascii, ascii_column, len, groupsize, ngroups)
}

/// Upstream overflow1 return value:
/// `ascii ? ascii_column + len : (groupsize * 2 + 1) * ngroups - 1`.
///
/// The first form is size_t arithmetic truncated back to int; the second is
/// pure int arithmetic.  Both conversions are the implementation's wrapping
/// modular arithmetic exactly as compiled in the oracle.
#[inline(always)]
fn hex_dump_overflow_return(
    ascii: bool,
    ascii_column: c_int,
    len: usize,
    groupsize: c_int,
    ngroups: c_int,
) -> c_int {
    if ascii {
        int_as_size(ascii_column).wrapping_add(len) as u32 as c_int
    } else {
        groupsize
            .wrapping_mul(2)
            .wrapping_add(1)
            .wrapping_mul(ngroups)
            .wrapping_sub(1)
    }
}

/// Print a text hex dump to syslog for a binary blob of data.
///
/// # Safety
///
/// Upstream C ABI contract: `level` and `prefix_str` are valid NUL-terminated
/// strings and `buf` references `len` readable bytes.
#[inline(never)]
#[export]
pub unsafe extern "C" fn print_hex_dump(
    level: *const c_char,
    prefix_str: *const c_char,
    prefix_type: c_int,
    mut rowsize: c_int,
    groupsize: c_int,
    buf: *const c_void,
    len: usize,
    ascii: bool,
) {
    let ptr = buf.cast::<u8>();
    let mut remaining: c_int = len as c_int;
    // unsigned char linebuf[32 * 3 + 2 + 32 + 1] — upstream leaves this
    // stack storage uninitialized and the oracle performs no zeroing memset.
    // It is written by hex_dump_to_buffer before the printk reads, exactly
    // like upstream.
    let mut linebuf = core::mem::MaybeUninit::<[u8; 32 * 3 + 2 + 32 + 1]>::uninit();

    if rowsize != 16 && rowsize != 32 {
        rowsize = 16;
    }

    let mut i: c_int = 0;
    // `i < len`: int i sign-extended to size_t exactly as upstream.
    while int_as_size(i) < len {
        // min(remaining, rowsize) in int arithmetic.
        let linelen = if remaining < rowsize { remaining } else { rowsize };
        remaining = remaining.wrapping_sub(rowsize);

        // SAFETY: the caller's input contract covers len bytes at buf and
        // linelen is bounded by both rowsize and the remaining input; the
        // linebuf array is this frame's writable storage of 131 bytes.
        unsafe {
            hex_dump_to_buffer(
                ptr.wrapping_add(int_as_size(i) as usize).cast::<c_void>(),
                int_as_size(linelen),
                rowsize,
                groupsize,
                linebuf.as_mut_ptr().cast::<c_char>(),
                32 * 3 + 2 + 32 + 1,
                ascii,
            );
        }

        // The three upstream printk compositions, dispatched by prefix_type.
        // DUMP_PREFIX_ADDRESS is 1 and DUMP_PREFIX_OFFSET is 2 in the active
        // headers.
        if prefix_type == 1 {
            // SAFETY: level/prefix_str are valid upstream strings; the
            // pointer argument and linebuf pointer are upstream's exact
            // variadic argument composition.
            unsafe {
                bindings::_printk(
                    c"%s%s%p: %s\n".as_ptr().cast::<c_char>(),
                    level,
                    prefix_str,
                    ptr.wrapping_add(int_as_size(i) as usize).cast::<c_void>(),
                    linebuf.as_ptr(),
                );
            }
        } else if prefix_type == 2 {
            // SAFETY: as above; i is the int offset argument exactly as
            // upstream's %.8x conversion.
            unsafe {
                bindings::_printk(
                    c"%s%s%.8x: %s\n".as_ptr().cast::<c_char>(),
                    level,
                    prefix_str,
                    i,
                    linebuf.as_ptr(),
                );
            }
        } else {
            // SAFETY: as above.
            unsafe {
                bindings::_printk(
                    c"%s%s%s\n".as_ptr().cast::<c_char>(),
                    level,
                    prefix_str,
                    linebuf.as_ptr(),
                );
            }
        }

        i = i.wrapping_add(rowsize);
    }
}

// Upstream plain EXPORT_SYMBOL order, emitted as one assembly item because
// separate global_asm! items are not an ordering mechanism in LLVM
// integrated-assembler output: hex_asc, hex_asc_upper, hex_to_bin, hex2bin,
// bin2hex, hex_dump_to_buffer, print_hex_dump.  All seven records carry empty
// license bytes.  This is link metadata, not translated control flow.
#[cfg(target_pointer_width = "64")]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_hex_asc:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad hex_asc",
    "__export_symbol_hex_asc_upper:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad hex_asc_upper",
    "__export_symbol_hex_to_bin:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad hex_to_bin",
    "__export_symbol_hex2bin:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad hex2bin",
    "__export_symbol_bin2hex:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad bin2hex",
    "__export_symbol_hex_dump_to_buffer:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad hex_dump_to_buffer",
    "__export_symbol_print_hex_dump:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad print_hex_dump",
    ".previous",
);

#[cfg(not(target_pointer_width = "64"))]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_hex_asc:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long hex_asc",
    "__export_symbol_hex_asc_upper:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long hex_asc_upper",
    "__export_symbol_hex_to_bin:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long hex_to_bin",
    "__export_symbol_hex2bin:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long hex2bin",
    "__export_symbol_bin2hex:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long bin2hex",
    "__export_symbol_hex_dump_to_buffer:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long hex_dump_to_buffer",
    "__export_symbol_print_hex_dump:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long print_hex_dump",
    ".previous",
);
