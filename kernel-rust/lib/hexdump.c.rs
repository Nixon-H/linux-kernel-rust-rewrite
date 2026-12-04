// SPDX-License-Identifier: GPL-2.0-only

//! Rust implementation of Linux's hexadecimal conversion and hex-dump helpers.
//!
//! The implementation preserves the upstream `lib/hexdump.c` ABI and observable formatting:
//! native-endian unaligned u16/u32/u64 group rendering, exact padding and NUL truncation, ASCII
//! escaping, row-size/group-size canonicalization, and printk prefix selection. Unsafe code is
//! confined to the type-erased C ABI and the kernel `_printk` variadic interface. No C fallback
//! implementation or C export shim is used.

use kernel::bindings;
use kernel::ffi::{c_char, c_void};
use kernel::prelude::*;

#[allow(dead_code)]
const PRINT_HEXDUMP_LINE_BUF_SIZE: usize = 32 * 3 + 2 + 32 + 1;
#[cfg(CONFIG_PRINTK)]
const PREFIX_TYPE_ADDRESS: i32 = 1;
#[cfg(CONFIG_PRINTK)]
const PREFIX_TYPE_OFFSET: i32 = 2;

/// Lowercase hexadecimal digit table, including the upstream C string terminator.
#[allow(non_upper_case_globals)]
#[no_mangle]
pub static hex_asc: [u8; 17] = *b"0123456789abcdef\0";

/// Uppercase hexadecimal digit table, including the upstream C string terminator.
#[allow(non_upper_case_globals)]
#[no_mangle]
pub static hex_asc_upper: [u8; 17] = *b"0123456789ABCDEF\0";

#[inline]
fn einval() -> i32 {
    -(bindings::EINVAL as i32)
}

#[inline]
fn hex_asc_hi(byte: u8) -> u8 {
    hex_asc[(byte >> 4) as usize]
}

#[inline]
fn hex_asc_lo(byte: u8) -> u8 {
    hex_asc[(byte & 0x0f) as usize]
}

/// Branchless conversion used by `hex_to_bin`.
///
/// This is the same sign-bit/mask construction as upstream. In particular, there are no input-
/// dependent branches or table accesses here because `hex_to_bin` is used for cryptographic key
/// material.
#[inline]
const fn hex_to_bin_branchless(ch: u8) -> i32 {
    let ch_i = ch as i32;
    let cu_i = (ch & 0xdf) as i32;

    let decimal_mask = (((ch_i - b'9' as i32 - 1) & (b'0' as i32 - 1 - ch_i)) as u32) >> 8;
    let decimal = ((ch_i - b'0' as i32 + 1) as u32) & decimal_mask;

    let alpha_mask = (((cu_i - b'F' as i32 - 1) & (b'A' as i32 - 1 - cu_i)) as u32) >> 8;
    let alpha = ((cu_i - b'A' as i32 + 11) as u32) & alpha_mask;

    (-1i32)
        .wrapping_add(decimal as i32)
        .wrapping_add(alpha as i32)
}

/// Convert one ASCII hexadecimal digit to its numeric value, or return -1.
///
/// # Safety
///
/// This function has no pointer requirements; it is `unsafe` solely to preserve the exported C
/// function type used by the upstream ABI.
#[export]
pub unsafe extern "C" fn hex_to_bin(ch: u8) -> i32 {
    hex_to_bin_branchless(ch)
}

/// Convert an ASCII hexadecimal string to binary.
///
/// # Safety
///
/// For nonzero `count`, `src` must be readable for `2 * count` bytes and `dst` must be writable
/// for `count` bytes. Null nonzero-length inputs are rejected defensively with `-EINVAL`; all
/// valid-input behavior is exactly upstream, including leaving previously converted output bytes
/// in place when a later digit is invalid.
#[export]
pub unsafe extern "C" fn hex2bin(dst: *mut u8, src: *const c_char, count: usize) -> i32 {
    if count != 0 && (dst.is_null() || src.is_null()) {
        return einval();
    }

    let mut input = src.cast::<u8>();
    let mut output = dst;
    let mut remaining = count;
    while remaining != 0 {
        // SAFETY: the caller contract above makes the high-nibble byte readable.
        let hi = hex_to_bin_branchless(unsafe { *input });
        if hi < 0 {
            return einval();
        }
        // SAFETY: the low-nibble byte is the second byte of this output byte's pair and is
        // readable under the same caller contract.
        let lo = hex_to_bin_branchless(unsafe { *input.add(1) });
        if lo < 0 {
            return einval();
        }
        // SAFETY: `output` is within the caller-provided `count`-byte destination range.
        unsafe { *output = ((hi << 4) | lo) as u8 };

        // SAFETY: advancing by two input nibbles and one output byte remains within the caller's
        // ranges while `remaining` is nonzero; the final advance may be one-past-the-end.
        unsafe {
            input = input.add(2);
            output = output.add(1);
        }
        remaining -= 1;
    }
    0
}

/// Convert binary data to lowercase ASCII hexadecimal.
///
/// # Safety
///
/// For nonzero `count`, `src` must be readable for `count` bytes and `dst` must be writable for
/// `2 * count` bytes. The returned pointer is the upstream end-of-output pointer (`dst + 2 *
/// count`), not a NUL-terminated string.
#[export]
pub unsafe extern "C" fn bin2hex(
    dst: *mut c_char,
    src: *const c_void,
    count: usize,
) -> *mut c_char {
    let mut input = src.cast::<u8>();
    let mut output = dst;
    let mut remaining = count;

    while remaining != 0 {
        // SAFETY: `input` is within the caller-provided source byte range.
        let byte = unsafe { *input };
        // SAFETY: each iteration writes two bytes within the caller-provided destination range.
        unsafe {
            *output.cast::<u8>() = hex_asc_hi(byte);
            *output.cast::<u8>().add(1) = hex_asc_lo(byte);
            input = input.add(1);
            output = output.add(2);
        }
        remaining -= 1;
    }
    output
}

#[inline]
fn normalized_geometry(len: usize, rowsize: i32, groupsize: i32) -> (usize, usize, usize) {
    let rowsize = if rowsize == 16 || rowsize == 32 {
        rowsize as usize
    } else {
        16
    };
    let len = len.min(rowsize);

    // Upstream first requires a power of two and then rejects sizes above eight. For a signed
    // C int input, the accepted set is therefore exactly 1, 2, 4, and 8.
    let mut groupsize = match groupsize {
        1 | 2 | 4 | 8 => groupsize as usize,
        _ => 1,
    };
    if len % groupsize != 0 {
        groupsize = 1;
    }

    (len, rowsize, groupsize)
}

#[inline]
fn ascii_column(rowsize: usize, groupsize: usize) -> usize {
    rowsize * 2 + rowsize / groupsize + 1
}

#[inline]
fn needed_len(len: usize, groupsize: usize, ascii_column: usize, ascii: bool) -> i32 {
    let ngroups = len / groupsize;
    if ascii {
        (ascii_column + len) as i32
    } else {
        ((groupsize * 2 + 1) * ngroups) as i32 - 1
    }
}

#[inline]
fn group_digit(value: u64, digits: usize, index: usize) -> u8 {
    let shift = (digits - 1 - index) * 4;
    hex_asc[((value >> shift) & 0x0f) as usize]
}

#[inline]
fn group_output_byte(value: u64, digits: usize, leading_space: bool, index: usize) -> u8 {
    if leading_space {
        if index == 0 {
            b' '
        } else {
            group_digit(value, digits, index - 1)
        }
    } else {
        group_digit(value, digits, index)
    }
}

struct LineWriter {
    linebuf: *mut u8,
    linebuflen: usize,
    lx: usize,
}

impl LineWriter {
    /// Write one byte using the manual u8/ASCII path's exact space check.
    ///
    /// Returns false after writing the upstream overflow NUL when there is no room for both the
    /// payload byte and the final terminator.
    ///
    /// # Safety
    ///
    /// The constructor contract for `linebuf`/`linebuflen` must hold, and `lx < linebuflen` is an
    /// invariant established by every successful write.
    unsafe fn write_manual_byte(&mut self, byte: u8) -> bool {
        if self.linebuflen < self.lx + 2 {
            // SAFETY: the invariant documented on this method ensures `lx` is in bounds.
            unsafe { *self.linebuf.add(self.lx) = 0 };
            self.lx += 1;
            return false;
        }

        // SAFETY: the check above leaves room for this byte and a subsequent terminator.
        unsafe { *self.linebuf.add(self.lx) = byte };
        self.lx += 1;
        true
    }

    /// Write one fixed-width group exactly as the upstream per-group `snprintf` call does.
    ///
    /// Returns false after reproducing snprintf truncation when the complete group does not fit.
    ///
    /// # Safety
    ///
    /// The constructor contract for `linebuf`/`linebuflen` must hold, and `lx < linebuflen` is an
    /// invariant established by every successful group write.
    unsafe fn write_snprintf_group(
        &mut self,
        value: u64,
        digits: usize,
        leading_space: bool,
    ) -> bool {
        let group_len = digits + usize::from(leading_space);
        let remaining = self.linebuflen - self.lx;
        let payload_len = if group_len < remaining {
            group_len
        } else {
            // Every callsite maintains `remaining > 0`: a group is accepted only when its return
            // length is strictly smaller than the remaining snprintf size.
            remaining - 1
        };

        for index in 0..payload_len {
            let byte = group_output_byte(value, digits, leading_space, index);
            // SAFETY: `payload_len` is bounded by `remaining - 1` on truncation and by the full
            // accepted group length otherwise, so this byte is inside the caller's line buffer.
            unsafe { *self.linebuf.add(self.lx + index) = byte };
        }
        // SAFETY: the byte after the payload is inside the line buffer in both the success and
        // truncation cases. This is the NUL byte emitted by snprintf.
        unsafe { *self.linebuf.add(self.lx + payload_len) = 0 };

        if group_len < remaining {
            self.lx += group_len;
            true
        } else {
            false
        }
    }

    /// Terminate the successful output path.
    ///
    /// # Safety
    ///
    /// The same `lx < linebuflen` invariant applies.
    unsafe fn terminate(&mut self) {
        // SAFETY: the invariant documented on this method ensures `lx` is in bounds.
        unsafe { *self.linebuf.add(self.lx) = 0 };
    }
}

#[inline]
fn ascii_output_byte(byte: u8) -> u8 {
    // Linux's ctype `isprint` covers ASCII space through `~`; bytes with the high bit set are not
    // ASCII and become dots as upstream does.
    if byte.is_ascii_graphic() || byte == b' ' {
        byte
    } else {
        b'.'
    }
}

/// Convert one row of binary data to Linux's hexadecimal dump format.
///
/// # Safety
///
/// `buf` must be readable for `len` bytes (after no more than upstream's row-size truncation is
/// applied) and `linebuf` must be writable for `linebuflen` bytes when `linebuflen` is nonzero.
/// The output is always NUL-terminated when nonzero space is supplied. On truncation the return
/// value is the complete would-have-been length, matching upstream's `snprintf`-style contract.
#[export]
pub unsafe extern "C" fn hex_dump_to_buffer(
    buf: *const c_void,
    len: usize,
    rowsize: i32,
    groupsize: i32,
    linebuf: *mut c_char,
    linebuflen: usize,
    ascii: bool,
) -> i32 {
    let (len, rowsize, groupsize) = normalized_geometry(len, rowsize, groupsize);
    let ngroups = len / groupsize;
    let ascii_column = ascii_column(rowsize, groupsize);
    let needed = needed_len(len, groupsize, ascii_column, ascii);

    if linebuflen == 0 {
        return needed;
    }

    let mut writer = LineWriter {
        linebuf: linebuf.cast::<u8>(),
        linebuflen,
        lx: 0,
    };

    if len == 0 {
        // SAFETY: nonzero line buffer capacity was checked above and `lx` is zero.
        unsafe { writer.terminate() };
        return 0;
    }

    let ptr = buf.cast::<u8>();
    if groupsize == 1 {
        for index in 0..len {
            // SAFETY: `index` is within the caller-provided input row.
            let byte = unsafe { *ptr.add(index) };
            // SAFETY: the writer enforces the same capacity invariant as upstream before every
            // byte. Failure has already written the exact overflow terminator.
            if unsafe { !writer.write_manual_byte(hex_asc_hi(byte)) } {
                return needed;
            }
            if unsafe { !writer.write_manual_byte(hex_asc_lo(byte)) } {
                return needed;
            }
            if unsafe { !writer.write_manual_byte(b' ') } {
                return needed;
            }
        }
        // All bytes completed, so the final byte is the temporary trailing space removed by
        // upstream's `if (j) lx--`.
        writer.lx -= 1;
    } else {
        for group in 0..ngroups {
            let offset = group * groupsize;
            let value = match groupsize {
                8 => {
                    // SAFETY: `offset + 8` is within the input row. `read_unaligned` is the Rust
                    // equivalent of upstream `get_unaligned()` and preserves native endianness.
                    unsafe { core::ptr::read_unaligned(ptr.add(offset).cast::<u64>()) }
                }
                4 => {
                    // SAFETY: same range and native-endian unaligned-load contract as above.
                    u64::from(unsafe { core::ptr::read_unaligned(ptr.add(offset).cast::<u32>()) })
                }
                2 => {
                    // SAFETY: same range and native-endian unaligned-load contract as above.
                    u64::from(unsafe { core::ptr::read_unaligned(ptr.add(offset).cast::<u16>()) })
                }
                _ => 0,
            };
            // SAFETY: the writer reproduces the upstream snprintf capacity and terminator rules.
            if unsafe { !writer.write_snprintf_group(value, groupsize * 2, group != 0) } {
                return needed;
            }
        }
    }

    if ascii {
        while writer.lx < ascii_column {
            // SAFETY: capacity is checked byte-by-byte exactly as upstream does for padding.
            if unsafe { !writer.write_manual_byte(b' ') } {
                return needed;
            }
        }
        for index in 0..len {
            // SAFETY: `index` is within the caller-provided input row.
            let byte = unsafe { *ptr.add(index) };
            // SAFETY: capacity is checked byte-by-byte exactly as upstream does for ASCII text.
            if unsafe { !writer.write_manual_byte(ascii_output_byte(byte)) } {
                return needed;
            }
        }
    }

    // SAFETY: every successful write maintains `lx < linebuflen`.
    unsafe { writer.terminate() };
    writer.lx as i32
}

#[cfg(CONFIG_PRINTK)]
const PRINTK_FORMAT_ADDRESS: &[u8] = b"%s%s%p: %s\n\0";
#[cfg(CONFIG_PRINTK)]
const PRINTK_FORMAT_OFFSET: &[u8] = b"%s%s%.8x: %s\n\0";
#[cfg(CONFIG_PRINTK)]
const PRINTK_FORMAT_NONE: &[u8] = b"%s%s%s\n\0";

/// Print a hexadecimal dump to the kernel log.
///
/// # Safety
///
/// `level` and `prefix_str` must be valid NUL-terminated strings and `buf` must be readable for
/// `len` bytes. These are the upstream C API requirements. `_printk` is used only as the kernel's
/// output transport; row decomposition, formatting input, prefix dispatch, and hex generation are
/// implemented in Rust.
#[cfg(CONFIG_PRINTK)]
#[export]
pub unsafe extern "C" fn print_hex_dump(
    level: *const c_char,
    prefix_str: *const c_char,
    prefix_type: i32,
    rowsize: i32,
    groupsize: i32,
    buf: *const c_void,
    len: usize,
    ascii: bool,
) {
    let rowsize = if rowsize == 16 || rowsize == 32 {
        rowsize
    } else {
        16
    };
    let rowsize_usize = rowsize as usize;
    let ptr = buf.cast::<u8>();
    let mut linebuf = [0 as c_char; PRINT_HEXDUMP_LINE_BUF_SIZE];
    let mut offset = 0usize;

    while offset < len {
        let remaining = len - offset;
        let linelen = remaining.min(rowsize_usize);

        // SAFETY: the input contract makes `offset..offset + linelen` readable, and `linebuf` is
        // writable for its full compile-time size.
        unsafe {
            hex_dump_to_buffer(
                ptr.add(offset).cast::<c_void>(),
                linelen,
                rowsize,
                groupsize,
                linebuf.as_mut_ptr(),
                PRINT_HEXDUMP_LINE_BUF_SIZE,
                ascii,
            );
        }

        // SAFETY: the format strings are static NUL-terminated byte strings, `level`, `prefix`,
        // and `linebuf` are NUL-terminated strings under their respective contracts, and the
        // variadic argument types match the upstream printk calls.
        unsafe {
            if prefix_type == PREFIX_TYPE_ADDRESS {
                bindings::_printk(
                    PRINTK_FORMAT_ADDRESS.as_ptr().cast::<c_char>(),
                    level,
                    prefix_str,
                    ptr.add(offset).cast::<c_void>(),
                    linebuf.as_ptr(),
                );
            } else if prefix_type == PREFIX_TYPE_OFFSET {
                bindings::_printk(
                    PRINTK_FORMAT_OFFSET.as_ptr().cast::<c_char>(),
                    level,
                    prefix_str,
                    offset as u32,
                    linebuf.as_ptr(),
                );
            } else {
                bindings::_printk(
                    PRINTK_FORMAT_NONE.as_ptr().cast::<c_char>(),
                    level,
                    prefix_str,
                    linebuf.as_ptr(),
                );
            }
        }

        if linelen == remaining {
            break;
        }
        offset += rowsize_usize;
    }
}

kernel::export_c_symbol!(hex_asc);
kernel::export_c_symbol!(hex_asc_upper);
kernel::export_c_symbol!(hex_to_bin);
kernel::export_c_symbol!(hex2bin);
kernel::export_c_symbol!(bin2hex);
kernel::export_c_symbol!(hex_dump_to_buffer);
#[cfg(CONFIG_PRINTK)]
kernel::export_c_symbol!(print_hex_dump);

struct HexdumpModule;

impl kernel::Module for HexdumpModule {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(Self)
    }
}

module! {
    type: HexdumpModule,
    name: "hexdump",
    authors: ["Linux kernel contributors", "Linux Rust migration contributors"],
    description: "Hexadecimal conversion and dump helpers implemented in Rust",
    license: "GPL",
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(hexdump_rust)]
mod tests {
    use super::*;

    const TEST_BUF_SIZE: usize = PRINT_HEXDUMP_LINE_BUF_SIZE;
    const FILL: u8 = b'#';
    const DATA: [u8; 32] = [
        0xbe, 0x32, 0xdb, 0x7b, 0x0a, 0x18, 0x93, 0xb2, 0x70, 0xba, 0xc4, 0x24, 0x7d, 0x83, 0x34,
        0x9b, 0xa6, 0x9c, 0x31, 0xad, 0x9c, 0x0f, 0xac, 0xe9, 0x4c, 0xd1, 0x19, 0x99, 0x43, 0xb1,
        0xaf, 0x0c,
    ];

    fn dump(
        data: &[u8],
        len: usize,
        rowsize: i32,
        groupsize: i32,
        buflen: usize,
        ascii: bool,
    ) -> ([u8; TEST_BUF_SIZE], i32) {
        let mut out = [FILL; TEST_BUF_SIZE];
        let ret = unsafe {
            hex_dump_to_buffer(
                data.as_ptr().cast::<c_void>(),
                len,
                rowsize,
                groupsize,
                out.as_mut_ptr().cast::<c_char>(),
                buflen,
                ascii,
            )
        };
        (out, ret)
    }

    fn visible(buf: &[u8; TEST_BUF_SIZE]) -> &[u8] {
        let len = buf
            .iter()
            .position(|byte| *byte == 0)
            .unwrap_or(TEST_BUF_SIZE);
        &buf[..len]
    }

    #[cfg(target_endian = "little")]
    fn expected_hex16(groupsize: usize) -> &'static [u8] {
        match groupsize {
            1 => b"be 32 db 7b 0a 18 93 b2 70 ba c4 24 7d 83 34 9b",
            2 => b"32be 7bdb 180a b293 ba70 24c4 837d 9b34",
            4 => b"7bdb32be b293180a 24c4ba70 9b34837d",
            8 => b"b293180a7bdb32be 9b34837d24c4ba70",
            _ => b"",
        }
    }

    #[cfg(target_endian = "big")]
    fn expected_hex16(groupsize: usize) -> &'static [u8] {
        match groupsize {
            1 => b"be 32 db 7b 0a 18 93 b2 70 ba c4 24 7d 83 34 9b",
            2 => b"be32 db7b 0a18 93b2 70ba c424 7d83 349b",
            4 => b"be32db7b 0a1893b2 70bac424 7d83349b",
            8 => b"be32db7b0a1893b2 70bac4247d83349b",
            _ => b"",
        }
    }

    #[cfg(target_endian = "little")]
    fn expected_ascii16(groupsize: usize) -> &'static [u8] {
        match groupsize {
            1 => b"be 32 db 7b 0a 18 93 b2 70 ba c4 24 7d 83 34 9b  .2.{....p..$}.4.",
            2 => b"32be 7bdb 180a b293 ba70 24c4 837d 9b34  .2.{....p..$}.4.",
            4 => b"7bdb32be b293180a 24c4ba70 9b34837d  .2.{....p..$}.4.",
            8 => b"b293180a7bdb32be 9b34837d24c4ba70  .2.{....p..$}.4.",
            _ => b"",
        }
    }

    #[cfg(target_endian = "big")]
    fn expected_ascii16(groupsize: usize) -> &'static [u8] {
        match groupsize {
            1 => b"be 32 db 7b 0a 18 93 b2 70 ba c4 24 7d 83 34 9b  .2.{....p..$}.4.",
            2 => b"be32 db7b 0a18 93b2 70ba c424 7d83 349b  .2.{....p..$}.4.",
            4 => b"be32db7b 0a1893b2 70bac424 7d83349b  .2.{....p..$}.4.",
            8 => b"be32db7b0a1893b2 70bac4247d83349b  .2.{....p..$}.4.",
            _ => b"",
        }
    }

    #[test]
    fn exported_tables_and_hex_to_bin_match_all_input_bytes() {
        assert_eq!(&hex_asc[..16], b"0123456789abcdef");
        assert_eq!(hex_asc[16], 0);
        assert_eq!(&hex_asc_upper[..16], b"0123456789ABCDEF");
        assert_eq!(hex_asc_upper[16], 0);

        for ch in 0u8..=u8::MAX {
            let expected = match ch {
                b'0'..=b'9' => (ch - b'0') as i32,
                b'a'..=b'f' => (ch - b'a' + 10) as i32,
                b'A'..=b'F' => (ch - b'A' + 10) as i32,
                _ => -1,
            };
            assert_eq!(unsafe { hex_to_bin(ch) }, expected);
        }
    }

    #[test]
    fn hex2bin_and_bin2hex_preserve_exported_helper_contracts() {
        let mut decoded = [0u8; 4];
        assert_eq!(
            unsafe { hex2bin(decoded.as_mut_ptr(), b"be32Db7b".as_ptr().cast(), 4) },
            0
        );
        assert_eq!(decoded, [0xbe, 0x32, 0xdb, 0x7b]);

        let mut partial = [0xaa; 2];
        assert_eq!(
            unsafe { hex2bin(partial.as_mut_ptr(), b"f0xz".as_ptr().cast(), 2) },
            einval()
        );
        assert_eq!(partial, [0xf0, 0xaa]);

        let mut encoded = [0u8; 8];
        let end = unsafe {
            bin2hex(
                encoded.as_mut_ptr().cast::<c_char>(),
                decoded.as_ptr().cast::<c_void>(),
                decoded.len(),
            )
        };
        assert_eq!(end.cast::<u8>(), unsafe { encoded.as_mut_ptr().add(8) });
        assert_eq!(&encoded, b"be32db7b");
    }

    #[test]
    fn full_rows_match_reference_output_for_u8_u16_u32_and_u64_groups() {
        for groupsize in [1usize, 2, 4, 8] {
            let (out, ret) = dump(&DATA, 16, 16, groupsize as i32, TEST_BUF_SIZE, true);
            let expected = expected_ascii16(groupsize);
            assert_eq!(ret, expected.len() as i32);
            assert_eq!(visible(&out), expected);
            assert_eq!(out[expected.len()], 0);
            assert_eq!(out[TEST_BUF_SIZE - 1], FILL);
        }

        let (out, ret) = dump(&DATA, 16, 16, 4, TEST_BUF_SIZE, false);
        assert_eq!(ret, expected_hex16(4).len() as i32);
        assert_eq!(visible(&out), expected_hex16(4));
    }

    #[test]
    fn grouped_output_is_fixed_width_with_leading_zeroes() {
        let input = [0x00, 0x01, 0x00, 0x02, 0x00, 0x00, 0x00, 0x03];
        let (out, ret) = dump(&input, 8, 16, 4, TEST_BUF_SIZE, false);
        assert_eq!(ret, 17);
        #[cfg(target_endian = "little")]
        assert_eq!(visible(&out), b"02000100 03000000");
        #[cfg(target_endian = "big")]
        assert_eq!(visible(&out), b"00010002 00000003");
    }

    #[test]
    fn row_and_group_validation_follow_upstream_fallback_order() {
        let (out, ret) = dump(&DATA, 32, 24, 1, TEST_BUF_SIZE, false);
        assert_eq!(ret, expected_hex16(1).len() as i32);
        assert_eq!(visible(&out), expected_hex16(1));

        let (out, ret) = dump(&DATA, 32, 32, 1, TEST_BUF_SIZE, false);
        assert_eq!(ret, 95);
        assert_eq!(
            visible(&out),
            b"be 32 db 7b 0a 18 93 b2 70 ba c4 24 7d 83 34 9b a6 9c 31 ad 9c 0f ac e9 4c d1 19 99 43 b1 af 0c"
        );

        for groupsize in [-8, 0, 3, 16] {
            let (out, ret) = dump(&DATA, 8, 16, groupsize, TEST_BUF_SIZE, false);
            assert_eq!(ret, 23);
            assert_eq!(visible(&out), b"be 32 db 7b 0a 18 93 b2");
        }

        let (out, ret) = dump(&DATA, 10, 16, 4, TEST_BUF_SIZE, false);
        assert_eq!(ret, 29);
        assert_eq!(visible(&out), b"be 32 db 7b 0a 18 93 b2 70 ba");

        // Truncation to a 16-byte row happens before the divisibility check, so len=20 becomes a
        // valid two-group u64 row rather than falling back to u8 output.
        let (out, ret) = dump(&DATA, 20, 16, 8, TEST_BUF_SIZE, false);
        assert_eq!(ret, expected_hex16(8).len() as i32);
        assert_eq!(visible(&out), expected_hex16(8));
    }

    #[test]
    fn ascii_escaping_uses_linux_printable_range_exactly() {
        let input = [0x1f, 0x20, 0x41, 0x7e, 0x7f, 0x80, 0xff, 0x00];
        let (out, ret) = dump(&input, input.len(), 16, 1, TEST_BUF_SIZE, true);
        let text = visible(&out);
        assert_eq!(ret, 57);
        assert_eq!(&text[..23], b"1f 20 41 7e 7f 80 ff 00");
        assert!(text[23..49].iter().all(|byte| *byte == b' '));
        assert_eq!(&text[49..], b". A~....");
    }

    #[test]
    fn manual_u8_truncation_matches_exact_bytes_and_would_be_length() {
        let (out, ret) = dump(&DATA, 4, 16, 1, 4, false);
        assert_eq!(ret, 11);
        assert_eq!(&out[..4], &[b'b', b'e', b' ', 0]);
        assert_eq!(out[4], FILL);

        let (out, ret) = dump(&DATA, 4, 16, 1, 1, false);
        assert_eq!(ret, 11);
        assert_eq!(out[0], 0);
        assert_eq!(out[1], FILL);
    }

    #[test]
    fn grouped_truncation_matches_snprintf_semantics() {
        let (out, ret) = dump(&DATA, 8, 16, 4, 4, false);
        assert_eq!(ret, 17);
        #[cfg(target_endian = "little")]
        assert_eq!(&out[..4], b"7bd\0");
        #[cfg(target_endian = "big")]
        assert_eq!(&out[..4], b"be3\0");

        // With exactly nine bytes, the first eight-digit u32 group plus its NUL fits. The next
        // snprintf call then has size one and emits only its terminator.
        let (out, ret) = dump(&DATA, 8, 16, 4, 9, false);
        assert_eq!(ret, 17);
        #[cfg(target_endian = "little")]
        assert_eq!(&out[..9], b"7bdb32be\0");
        #[cfg(target_endian = "big")]
        assert_eq!(&out[..9], b"be32db7b\0");
    }

    #[test]
    fn ascii_padding_truncation_and_zero_length_edges_are_exact() {
        let (out, ret) = dump(&DATA, 16, 16, 1, 50, true);
        assert_eq!(ret, 65);
        assert_eq!(visible(&out).len(), 49);
        assert_eq!(&visible(&out)[47..49], b"  ");
        assert_eq!(out[49], 0);
        assert_eq!(out[50], FILL);

        let (_out, ret) = dump(&DATA, 0, 16, 1, 0, false);
        assert_eq!(ret, -1);
        let (_out, ret) = dump(&DATA, 0, 16, 1, 0, true);
        assert_eq!(ret, 49);
        let (out, ret) = dump(&DATA, 0, 16, 1, 1, false);
        assert_eq!(ret, 0);
        assert_eq!(out[0], 0);
    }

    #[cfg(CONFIG_PRINTK)]
    #[test]
    fn print_hex_dump_exercises_all_prefix_modes() {
        let level = b"\x017\0";
        let prefix = b"hexdump-rust test: \0";
        unsafe {
            print_hex_dump(
                level.as_ptr().cast(),
                prefix.as_ptr().cast(),
                0,
                16,
                1,
                DATA.as_ptr().cast(),
                33,
                true,
            );
            print_hex_dump(
                level.as_ptr().cast(),
                prefix.as_ptr().cast(),
                PREFIX_TYPE_ADDRESS,
                16,
                4,
                DATA.as_ptr().cast(),
                16,
                true,
            );
            print_hex_dump(
                level.as_ptr().cast(),
                prefix.as_ptr().cast(),
                PREFIX_TYPE_OFFSET,
                16,
                1,
                DATA.as_ptr().cast(),
                17,
                true,
            );
        }
        assert_eq!(PRINT_HEXDUMP_LINE_BUF_SIZE, 131);
    }
}
