// SPDX-License-Identifier: 0BSD
//! Object-verified transcription of Linux 7.3.7 `lib/xz/xz_dec_stream.c` (xz decoder core batch).
//!
//! .xz Stream decoder.  Config gates: `XZ_DEC_BCJ` defined (all seven BCJ filters enabled),
//! `XZ_DEC_ANY_CHECK` not defined (kernel build), `XZ_DEC_MICROLZMA` unset.
//!
//! Object-verified facts (pristine `xz_dec_stream.o`):
//! - struct xz_dec layout: sequence@0, pos@4, vli@8, in_start@0x10, out_start@0x18,
//!   crc32@0x20, check_type@0x24, mode@0x28, allow_buf_error@0x2c,
//!   block_header.compressed@0x30, .uncompressed@0x38, .size@0x40,
//!   block.compressed@0x48, .uncompressed@0x50, .count@0x58, .hash@0x60..0x78,
//!   index.sequence@0x78, .size@0x80, .count@0x88, .hash@0x90..0xa8,
//!   temp.pos@0xa8, temp.size@0xb0, temp.buf[1024]@0xb8, lzma2@0x4b8, bcj@0x4c0,
//!   bcj_active@0x4c8, sizeof = 0x4d0.
//! - `xz_dec_init` allocates 0x4d0 bytes with `__kmalloc_cache_noprof`, cache pointer at
//!   effective kmalloc_caches+0x58 (kmalloc index 11, the 2048-byte cache), flags 0xcc0.
//! - `.rodata.str1.1` is exactly 9 bytes: fd 37 7a 58 5a 00 (HEADER_MAGIC incl. NUL) then
//!   59 5a 00 (FOOTER_MAGIC "YZ" incl. NUL).
//! - xz_crc32(buf, size, crc) lowers to `~crc32_le(~crc, buf, size)` — extern crc32_le.
//! - xz_dec_reset zeroes block/index as 0xc dwords (48 bytes) each, padding included.
//! - Undefined symbols: crc32_le, kfree, __kmalloc_cache_noprof, kmalloc_caches, memcmp,
//!   xz_dec_bcj_create/reset/run, xz_dec_lzma2_create/end/reset/run.  gcc inlines the
//!   memcpy/memset sites; rustc lowering differs (documented mem* variance).

#![allow(dead_code)]
#![allow(non_snake_case)]
#![allow(clippy::missing_safety_doc)]

use core::ffi::{c_int, c_void};
use core::ptr;

unsafe extern "C" {
    fn crc32_le(crc: u32, buf: *const u8, size: usize) -> u32;
    fn memcmp(s1: *const c_void, s2: *const c_void, n: usize) -> c_int;
    fn kfree(ptr: *const c_void);
    fn __kmalloc_cache_noprof(cache: *const c_void, flags: u32, size: usize) -> *mut c_void;
    static kmalloc_caches: c_void;

    fn xz_dec_bcj_create(single_call: bool) -> *mut c_void;
    fn xz_dec_bcj_reset(s: *mut c_void, id: u8) -> u32;
    fn xz_dec_bcj_run(s: *mut c_void, lzma2: *mut c_void, b: *mut XzBuf) -> u32;
    fn xz_dec_lzma2_create(mode: u32, dict_max: u32) -> *mut c_void;
    fn xz_dec_lzma2_reset(s: *mut c_void, props: u8) -> u32;
    fn xz_dec_lzma2_run(s: *mut c_void, b: *mut XzBuf) -> u32;
    fn xz_dec_lzma2_end(s: *mut c_void);
}

// Exact pristine `.rodata.str1.1` byte sequence (9 bytes): HEADER_MAGIC then FOOTER_MAGIC,
// each NUL-terminated as in the C string literals.
core::arch::global_asm!(
    ".section \".rodata.str1.1\", \"aMS\", @progbits, 1",
    "xzs_header_magic:",
    ".ascii \"\\3757zXZ\\0\"",
    "xzs_footer_magic:",
    ".ascii \"YZ\\0\"",
    ".previous",
);

unsafe extern "C" {
    static xzs_header_magic: u8;
    static xzs_footer_magic: u8;
}

/// struct xz_buf — layout object-verified: in@0, in_pos@8, in_size@16, out@24, out_pos@32, out_size@40
#[repr(C)]
pub struct XzBuf {
    in_: *const u8,
    in_pos: usize,
    in_size: usize,
    out: *mut u8,
    out_pos: usize,
    out_size: usize,
}

// enum xz_ret — object-verified against pristine cmp immediates
const XZ_OK: u32 = 0;
const XZ_STREAM_END: u32 = 1;
const XZ_FORMAT_ERROR: u32 = 5;
const XZ_OPTIONS_ERROR: u32 = 6;
const XZ_DATA_ERROR: u32 = 7;
const XZ_BUF_ERROR: u32 = 8;

// enum xz_mode
const XZ_SINGLE: u32 = 0;

#[inline(always)]
fn dec_is_single(mode: u32) -> bool {
    mode == XZ_SINGLE
}

const STREAM_HEADER_SIZE: usize = 12;
const HEADER_MAGIC_SIZE: usize = 6;
const FOOTER_MAGIC_SIZE: usize = 2;
const VLI_BYTES_MAX: u32 = 8 * 8 / 7; // sizeof(vli_type) * 8 / 7 = 9
const VLI_UNKNOWN: u64 = u64::MAX;
const XZ_CHECK_CRC32: u32 = 1;
const XZ_CHECK_MAX: u8 = 15;

// dec_main sequence positions
const SEQ_STREAM_HEADER: u32 = 0;
const SEQ_BLOCK_START: u32 = 1;
const SEQ_BLOCK_HEADER: u32 = 2;
const SEQ_BLOCK_UNCOMPRESS: u32 = 3;
const SEQ_BLOCK_PADDING: u32 = 4;
const SEQ_BLOCK_CHECK: u32 = 5;
const SEQ_INDEX: u32 = 6;
const SEQ_INDEX_PADDING: u32 = 7;
const SEQ_INDEX_CRC32: u32 = 8;
const SEQ_STREAM_FOOTER: u32 = 9;

// dec_index sequence positions
const SEQ_INDEX_COUNT: u32 = 0;
const SEQ_INDEX_UNPADDED: u32 = 1;
const SEQ_INDEX_UNCOMPRESSED: u32 = 2;

/// Hash used to validate the Index field — sizeof 0x18.
#[repr(C)]
struct XzDecHash {
    unpadded: u64,
    uncompressed: u64,
    crc32: u32,
}

/// struct xz_dec — layout object-verified against pristine offsets.
#[repr(C)]
pub struct XzDec {
    sequence: u32,     // 0x00
    pos: u32,          // 0x04
    vli: u64,          // 0x08
    in_start: usize,   // 0x10
    out_start: usize,  // 0x18
    crc32: u32,        // 0x20
    check_type: u32,   // 0x24
    mode: u32,         // 0x28
    allow_buf_error: bool, // 0x2c
    block_header: XzBlockHeader, // 0x30
    block: XzBlockInfo,  // 0x48
    index: XzIndexInfo,  // 0x78
    temp_pos: usize,     // 0xa8
    temp_size: usize,    // 0xb0
    temp_buf: [u8; 1024], // 0xb8
    lzma2: *mut c_void,  // 0x4b8
    bcj: *mut c_void,    // 0x4c0
    bcj_active: bool,    // 0x4c8
}

#[repr(C)]
struct XzBlockHeader {
    compressed: u64,   // +0x00 (abs 0x30)
    uncompressed: u64, // +0x08 (abs 0x38)
    size: u32,         // +0x10 (abs 0x40)
}

#[repr(C)]
struct XzBlockInfo {
    compressed: u64,   // +0x00 (abs 0x48)
    uncompressed: u64, // +0x08 (abs 0x50)
    count: u64,        // +0x10 (abs 0x58)
    hash: XzDecHash,   // +0x18 (abs 0x60)
}

#[repr(C)]
struct XzIndexInfo {
    sequence: u32,     // +0x00 (abs 0x78)
    size: u64,         // +0x08 (abs 0x80)
    count: u64,        // +0x10 (abs 0x88)
    hash: XzDecHash,   // +0x18 (abs 0x90)
}

const _: () = assert!(core::mem::size_of::<XzDec>() == 0x4d0);
const _: () = assert!(core::mem::offset_of!(XzDec, vli) == 0x08);
const _: () = assert!(core::mem::offset_of!(XzDec, crc32) == 0x20);
const _: () = assert!(core::mem::offset_of!(XzDec, mode) == 0x28);
const _: () = assert!(core::mem::offset_of!(XzDec, block_header) == 0x30);
const _: () = assert!(core::mem::offset_of!(XzDec, block) == 0x48);
const _: () = assert!(core::mem::offset_of!(XzDec, index) == 0x78);
const _: () = assert!(core::mem::offset_of!(XzDec, temp_pos) == 0xa8);
const _: () = assert!(core::mem::offset_of!(XzDec, temp_size) == 0xb0);
const _: () = assert!(core::mem::offset_of!(XzDec, temp_buf) == 0xb8);
const _: () = assert!(core::mem::offset_of!(XzDec, lzma2) == 0x4b8);
const _: () = assert!(core::mem::offset_of!(XzDec, bcj) == 0x4c0);
const _: () = assert!(core::mem::offset_of!(XzDec, bcj_active) == 0x4c8);
const _: () = assert!(core::mem::size_of::<XzDecHash>() == 0x18);
const _: () = assert!(core::mem::size_of::<XzBlockInfo>() == 0x30);
const _: () = assert!(core::mem::size_of::<XzIndexInfo>() == 0x30);

/// xz_crc32(buf, size, crc) == ~crc32_le(~crc, buf, size) — object-verified composition.
#[inline(always)]
unsafe fn xz_crc32(buf: *const u8, size: usize, crc: u32) -> u32 {
    unsafe { !crc32_le(!crc, buf, size) }
}

#[inline(always)]
unsafe fn get_le32(p: *const u8) -> u32 {
    unsafe { u32::from_le(ptr::read_unaligned(p as *const u32)) }
}

/// Fill s->temp by copying data from b->in; true once temp.pos reaches temp.size.
#[inline(always)]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn fill_temp(s: &mut XzDec, b: *mut XzBuf) -> bool {
    unsafe {
        let in_avail = (*b).in_size.wrapping_sub((*b).in_pos);
        let temp_avail = s.temp_size.wrapping_sub(s.temp_pos);
        let copy_size = if in_avail < temp_avail { in_avail } else { temp_avail };

        ptr::copy_nonoverlapping(
            (*b).in_.wrapping_add((*b).in_pos),
            s.temp_buf.as_mut_ptr().wrapping_add(s.temp_pos),
            copy_size,
        );
        (*b).in_pos = (*b).in_pos.wrapping_add(copy_size);
        s.temp_pos = s.temp_pos.wrapping_add(copy_size);

        if s.temp_pos == s.temp_size {
            s.temp_pos = 0;
            return true;
        }

        false
    }
}

/// Decode a variable-length integer (little-endian base-128 encoding).
#[inline(always)]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn dec_vli(s: *mut XzDec, in_: *const u8, in_pos: *mut usize, in_size: usize) -> u32 {
    unsafe {
        if (*s).pos == 0 {
            (*s).vli = 0;
        }

        while *in_pos < in_size {
            let byte = *in_.wrapping_add(*in_pos);
            *in_pos = (*in_pos).wrapping_add(1);

            (*s).vli |= u64::from(byte & 0x7F).wrapping_shl((*s).pos);

            if (byte & 0x80) == 0 {
                // Don't allow non-minimal encodings.
                if byte == 0 && (*s).pos != 0 {
                    return XZ_DATA_ERROR;
                }

                (*s).pos = 0;
                return XZ_STREAM_END;
            }

            (*s).pos = (*s).pos.wrapping_add(7);
            if (*s).pos == 7 * VLI_BYTES_MAX {
                return XZ_DATA_ERROR;
            }
        }

        XZ_OK
    }
}

/// Decode the Compressed Data field from a Block.
#[inline(always)]
unsafe fn dec_block(s: &mut XzDec, b: *mut XzBuf) -> u32 {
    unsafe {
        s.in_start = (*b).in_pos;
        s.out_start = (*b).out_pos;

        let ret = if s.bcj_active {
            xz_dec_bcj_run(s.bcj, s.lzma2, b)
        } else {
            xz_dec_lzma2_run(s.lzma2, b)
        };

        s.block.compressed = s
            .block
            .compressed
            .wrapping_add(((*b).in_pos.wrapping_sub(s.in_start)) as u64);
        s.block.uncompressed = s
            .block
            .uncompressed
            .wrapping_add(((*b).out_pos.wrapping_sub(s.out_start)) as u64);

        /*
         * There is no need to separately check for VLI_UNKNOWN, since
         * the observed sizes are always smaller than VLI_UNKNOWN.
         */
        if s.block.compressed > s.block_header.compressed
            || s.block.uncompressed > s.block_header.uncompressed
        {
            return XZ_DATA_ERROR;
        }

        if s.check_type == XZ_CHECK_CRC32 {
            s.crc32 = xz_crc32(
                (*b).out.wrapping_add(s.out_start),
                (*b).out_pos.wrapping_sub(s.out_start),
                s.crc32,
            );
        }

        if ret == XZ_STREAM_END {
            if s.block_header.compressed != VLI_UNKNOWN
                && s.block_header.compressed != s.block.compressed
            {
                return XZ_DATA_ERROR;
            }

            if s.block_header.uncompressed != VLI_UNKNOWN
                && s.block_header.uncompressed != s.block.uncompressed
            {
                return XZ_DATA_ERROR;
            }

            s.block.hash.unpadded = s
                .block
                .hash
                .unpadded
                .wrapping_add(u64::from(s.block_header.size))
                .wrapping_add(s.block.compressed);

            // XZ_DEC_ANY_CHECK not defined in kernel builds.
            if s.check_type == XZ_CHECK_CRC32 {
                s.block.hash.unpadded = s.block.hash.unpadded.wrapping_add(4);
            }

            s.block.hash.uncompressed = s
                .block
                .hash
                .uncompressed
                .wrapping_add(s.block.uncompressed);
            s.block.hash.crc32 = xz_crc32(
                ptr::addr_of!(s.block.hash) as *const u8,
                core::mem::size_of::<XzDecHash>(),
                s.block.hash.crc32,
            );

            s.block.count = s.block.count.wrapping_add(1);
        }

        ret
    }
}

/// Update the Index size and the CRC32 value.
#[inline(always)]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn index_update(s: &mut XzDec, b: *mut XzBuf) {
    unsafe {
        let in_used = (*b).in_pos.wrapping_sub(s.in_start);
        s.index.size = s.index.size.wrapping_add(in_used as u64);
        s.crc32 = xz_crc32(
            (*b).in_.wrapping_add(s.in_start),
            in_used,
            s.crc32,
        );
    }
}

/// Decode the Number of Records, Unpadded Size, and Uncompressed Size fields
/// from the Index field.
#[inline(always)]
unsafe fn dec_index(s: &mut XzDec, b: *mut XzBuf) -> u32 {
    unsafe {
        loop {
            let ret = dec_vli(s, (*b).in_, &mut (*b).in_pos, (*b).in_size);
            if ret != XZ_STREAM_END {
                index_update(s, b);
                return ret;
            }

            match s.index.sequence {
                SEQ_INDEX_COUNT => {
                    s.index.count = s.vli;

                    /*
                     * Validate that the Number of Records field
                     * indicates the same number of Records as
                     * there were Blocks in the Stream.
                     */
                    if s.index.count != s.block.count {
                        return XZ_DATA_ERROR;
                    }

                    s.index.sequence = SEQ_INDEX_UNPADDED;
                }

                SEQ_INDEX_UNPADDED => {
                    s.index.hash.unpadded = s.index.hash.unpadded.wrapping_add(s.vli);
                    s.index.sequence = SEQ_INDEX_UNCOMPRESSED;
                }

                _ => {
                    s.index.hash.uncompressed = s.index.hash.uncompressed.wrapping_add(s.vli);
                    s.index.hash.crc32 = xz_crc32(
                        ptr::addr_of!(s.index.hash) as *const u8,
                        core::mem::size_of::<XzDecHash>(),
                        s.index.hash.crc32,
                    );
                    s.index.count = s.index.count.wrapping_sub(1);
                    s.index.sequence = SEQ_INDEX_UNPADDED;
                }
            }

            if s.index.count == 0 {
                break;
            }
        }

        XZ_STREAM_END
    }
}

/// Validate that the next four input bytes match the value of s->crc32.
#[inline(always)]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn crc32_validate(s: &mut XzDec, b: *mut XzBuf) -> u32 {
    unsafe {
        loop {
            if (*b).in_pos == (*b).in_size {
                return XZ_OK;
            }

            let byte = *(*b).in_.wrapping_add((*b).in_pos);
            (*b).in_pos = (*b).in_pos.wrapping_add(1);
            if ((s.crc32.wrapping_shr(s.pos)) & 0xFF) != u32::from(byte) {
                return XZ_DATA_ERROR;
            }

            s.pos = s.pos.wrapping_add(8);
            if s.pos >= 32 {
                break;
            }
        }

        s.crc32 = 0;
        s.pos = 0;

        XZ_STREAM_END
    }
}

/// Decode the Stream Header field (the first 12 bytes of the .xz Stream).
#[inline(always)]
unsafe fn dec_stream_header(s: &mut XzDec) -> u32 {
    unsafe {
        if memcmp(
            s.temp_buf.as_ptr() as *const c_void,
            ptr::addr_of!(xzs_header_magic) as *const c_void,
            HEADER_MAGIC_SIZE,
        ) != 0
        {
            return XZ_FORMAT_ERROR;
        }

        if xz_crc32(
            s.temp_buf.as_ptr().wrapping_add(HEADER_MAGIC_SIZE),
            2,
            0,
        ) != get_le32(s.temp_buf.as_ptr().wrapping_add(HEADER_MAGIC_SIZE + 2))
        {
            return XZ_DATA_ERROR;
        }

        if *s.temp_buf.as_ptr().wrapping_add(HEADER_MAGIC_SIZE) != 0 {
            return XZ_OPTIONS_ERROR;
        }

        /*
         * Of integrity checks, we support only none (Check ID = 0) and
         * CRC32 (Check ID = 1).
         */
        if *s.temp_buf.as_ptr().wrapping_add(HEADER_MAGIC_SIZE + 1) > XZ_CHECK_MAX {
            return XZ_OPTIONS_ERROR;
        }

        s.check_type = u32::from(*s.temp_buf.as_ptr().wrapping_add(HEADER_MAGIC_SIZE + 1));

        // XZ_DEC_ANY_CHECK is not defined in kernel builds.
        if s.check_type > XZ_CHECK_CRC32 {
            return XZ_OPTIONS_ERROR;
        }

        XZ_OK
    }
}

/// Decode the Stream Footer field (the last 12 bytes of the .xz Stream).
#[inline(always)]
unsafe fn dec_stream_footer(s: &mut XzDec) -> u32 {
    unsafe {
        if memcmp(
            s.temp_buf.as_ptr().wrapping_add(10) as *const c_void,
            ptr::addr_of!(xzs_footer_magic) as *const c_void,
            FOOTER_MAGIC_SIZE,
        ) != 0
        {
            return XZ_DATA_ERROR;
        }

        if xz_crc32(s.temp_buf.as_ptr().wrapping_add(4), 6, 0)
            != get_le32(s.temp_buf.as_ptr())
        {
            return XZ_DATA_ERROR;
        }

        /*
         * Validate Backward Size.  Note that we never added the size of the
         * Index CRC32 field to s->index.size, thus we use s->index.size / 4
         * instead of s->index.size / 4 - 1.
         */
        if (s.index.size >> 2) as u64 != u64::from(get_le32(s.temp_buf.as_ptr().wrapping_add(4)))
        {
            return XZ_DATA_ERROR;
        }

        if *s.temp_buf.as_ptr().wrapping_add(8) != 0
            || u32::from(*s.temp_buf.as_ptr().wrapping_add(9)) != s.check_type
        {
            return XZ_DATA_ERROR;
        }

        /*
         * Use XZ_STREAM_END instead of XZ_OK to be more convenient
         * for the caller.
         */
        XZ_STREAM_END
    }
}

/// Decode the Block Header and initialize the filter chain.
#[inline(always)]
unsafe fn dec_block_header(s: &mut XzDec) -> u32 {
    unsafe {
        /*
         * Validate the CRC32.  We know that the temp buffer is at least
         * eight bytes so this is safe.
         */
        s.temp_size = s.temp_size.wrapping_sub(4);
        if xz_crc32(s.temp_buf.as_ptr(), s.temp_size, 0)
            != get_le32(s.temp_buf.as_ptr().wrapping_add(s.temp_size))
        {
            return XZ_DATA_ERROR;
        }

        s.temp_pos = 2;

        /*
         * Catch unsupported Block Flags.  We support only one or two filters
         * in the chain, so we catch that with the same test.
         * (XZ_DEC_BCJ is defined: mask is 0x3E.)
         */
        if (*s.temp_buf.as_ptr().wrapping_add(1)) & 0x3E != 0 {
            return XZ_OPTIONS_ERROR;
        }

        // Compressed Size
        if (*s.temp_buf.as_ptr().wrapping_add(1)) & 0x40 != 0 {
            if dec_vli(s as *mut XzDec, s.temp_buf.as_ptr(), ptr::addr_of_mut!(s.temp_pos), s.temp_size) != XZ_STREAM_END {
                return XZ_DATA_ERROR;
            }

            s.block_header.compressed = s.vli;
        } else {
            s.block_header.compressed = VLI_UNKNOWN;
        }

        // Uncompressed Size
        if (*s.temp_buf.as_ptr().wrapping_add(1)) & 0x80 != 0 {
            if dec_vli(s as *mut XzDec, s.temp_buf.as_ptr(), ptr::addr_of_mut!(s.temp_pos), s.temp_size) != XZ_STREAM_END {
                return XZ_DATA_ERROR;
            }

            s.block_header.uncompressed = s.vli;
        } else {
            s.block_header.uncompressed = VLI_UNKNOWN;
        }

        // If there are two filters, the first one must be a BCJ filter.
        s.bcj_active = (*s.temp_buf.as_ptr().wrapping_add(1)) & 0x01 != 0;
        if s.bcj_active {
            if s.temp_size.wrapping_sub(s.temp_pos) < 2 {
                return XZ_OPTIONS_ERROR;
            }

            let id = *s.temp_buf.as_ptr().wrapping_add(s.temp_pos);
            s.temp_pos = s.temp_pos.wrapping_add(1);
            let ret = xz_dec_bcj_reset(s.bcj, id);
            if ret != XZ_OK {
                return ret;
            }

            /*
             * We don't support custom start offset,
             * so Size of Properties must be zero.
             */
            let props_size = *s.temp_buf.as_ptr().wrapping_add(s.temp_pos);
            s.temp_pos = s.temp_pos.wrapping_add(1);
            if props_size != 0x00 {
                return XZ_OPTIONS_ERROR;
            }
        }

        // Valid Filter Flags always take at least two bytes.
        if s.temp_size.wrapping_sub(s.temp_pos) < 2 {
            return XZ_DATA_ERROR;
        }

        // Filter ID = LZMA2
        let fid = *s.temp_buf.as_ptr().wrapping_add(s.temp_pos);
        s.temp_pos = s.temp_pos.wrapping_add(1);
        if fid != 0x21 {
            return XZ_OPTIONS_ERROR;
        }

        // Size of Properties = 1-byte Filter Properties
        let fsize = *s.temp_buf.as_ptr().wrapping_add(s.temp_pos);
        s.temp_pos = s.temp_pos.wrapping_add(1);
        if fsize != 0x01 {
            return XZ_OPTIONS_ERROR;
        }

        // Filter Properties contains LZMA2 dictionary size.
        if s.temp_size.wrapping_sub(s.temp_pos) < 1 {
            return XZ_DATA_ERROR;
        }

        let props = *s.temp_buf.as_ptr().wrapping_add(s.temp_pos);
        s.temp_pos = s.temp_pos.wrapping_add(1);
        let ret = xz_dec_lzma2_reset(s.lzma2, props);
        if ret != XZ_OK {
            return ret;
        }

        // The rest must be Header Padding.
        while s.temp_pos < s.temp_size {
            let pad = *s.temp_buf.as_ptr().wrapping_add(s.temp_pos);
            s.temp_pos = s.temp_pos.wrapping_add(1);
            if pad != 0x00 {
                return XZ_OPTIONS_ERROR;
            }
        }

        s.temp_pos = 0;
        s.block.compressed = 0;
        s.block.uncompressed = 0;

        XZ_OK
    }
}

/// Multi-call decoder main loop.
#[inline(always)]
unsafe fn dec_main(s: &mut XzDec, b: *mut XzBuf) -> u32 {
    unsafe {
        /*
         * Store the start position for the case when we are in the middle
         * of the Index field.
         */
        s.in_start = (*b).in_pos;

        // The upstream loop is `while (true)` and every fallthrough is preceded
        // by setting s->sequence to the fallthrough target, so re-dispatching on
        // s->sequence each iteration is exactly equivalent.
        loop {
            match s.sequence {
                SEQ_STREAM_HEADER => {
                    /*
                     * Stream Header is copied to s->temp, and then
                     * decoded from there.
                     */
                    if !fill_temp(s, b) {
                        return XZ_OK;
                    }

                    /*
                     * If dec_stream_header() returns
                     * XZ_UNSUPPORTED_CHECK, it is still possible
                     * to continue decoding if working in multi-call
                     * mode.  Thus, update s->sequence before calling
                     * dec_stream_header().
                     */
                    s.sequence = SEQ_BLOCK_START;

                    let ret = dec_stream_header(s);
                    if ret != XZ_OK {
                        return ret;
                    }
                    // fallthrough (exact: re-dispatch on updated sequence)
                }

                SEQ_BLOCK_START => {
                    // We need one byte of input to continue.
                    if (*b).in_pos == (*b).in_size {
                        return XZ_OK;
                    }

                    // See if this is the beginning of the Index field.
                    if *(*b).in_.wrapping_add((*b).in_pos) == 0 {
                        s.in_start = (*b).in_pos;
                        (*b).in_pos = (*b).in_pos.wrapping_add(1);
                        s.sequence = SEQ_INDEX;
                        continue;
                    }

                    /*
                     * Calculate the size of the Block Header and
                     * prepare to decode it.
                     */
                    s.block_header.size = (u32::from(*(*b).in_.wrapping_add((*b).in_pos))
                        .wrapping_add(1))
                    .wrapping_mul(4);

                    s.temp_size = s.block_header.size as usize;
                    s.temp_pos = 0;
                    s.sequence = SEQ_BLOCK_HEADER;
                    // fallthrough
                }

                SEQ_BLOCK_HEADER => {
                    if !fill_temp(s, b) {
                        return XZ_OK;
                    }

                    let ret = dec_block_header(s);
                    if ret != XZ_OK {
                        return ret;
                    }

                    s.sequence = SEQ_BLOCK_UNCOMPRESS;
                    // fallthrough
                }

                SEQ_BLOCK_UNCOMPRESS => {
                    let ret = dec_block(s, b);
                    if ret != XZ_STREAM_END {
                        return ret;
                    }

                    s.sequence = SEQ_BLOCK_PADDING;
                    // fallthrough
                }

                SEQ_BLOCK_PADDING => {
                    /*
                     * Size of Compressed Data + Block Padding
                     * must be a multiple of four.
                     */
                    while s.block.compressed & 3 != 0 {
                        if (*b).in_pos == (*b).in_size {
                            return XZ_OK;
                        }

                        let byte = *(*b).in_.wrapping_add((*b).in_pos);
                        (*b).in_pos = (*b).in_pos.wrapping_add(1);
                        if byte != 0 {
                            return XZ_DATA_ERROR;
                        }

                        s.block.compressed = s.block.compressed.wrapping_add(1);
                    }

                    s.sequence = SEQ_BLOCK_CHECK;
                    // fallthrough
                }

                SEQ_BLOCK_CHECK => {
                    if s.check_type == XZ_CHECK_CRC32 {
                        let ret = crc32_validate(s, b);
                        if ret != XZ_STREAM_END {
                            return ret;
                        }
                    }

                    s.sequence = SEQ_BLOCK_START;
                }

                SEQ_INDEX => {
                    let ret = dec_index(s, b);
                    if ret != XZ_STREAM_END {
                        return ret;
                    }

                    s.sequence = SEQ_INDEX_PADDING;
                    // fallthrough
                }

                SEQ_INDEX_PADDING => {
                    while (s.index.size as u64)
                        .wrapping_add(((*b).in_pos.wrapping_sub(s.in_start)) as u64)
                        & 3
                        != 0
                    {
                        if (*b).in_pos == (*b).in_size {
                            index_update(s, b);
                            return XZ_OK;
                        }

                        let byte = *(*b).in_.wrapping_add((*b).in_pos);
                        (*b).in_pos = (*b).in_pos.wrapping_add(1);
                        if byte != 0 {
                            return XZ_DATA_ERROR;
                        }
                    }

                    // Finish the CRC32 value and Index size.
                    index_update(s, b);

                    // Compare the hashes to validate the Index field.
                    if memcmp(
                        ptr::addr_of!(s.block.hash) as *const c_void,
                        ptr::addr_of!(s.index.hash) as *const c_void,
                        core::mem::size_of::<XzDecHash>(),
                    ) != 0
                    {
                        return XZ_DATA_ERROR;
                    }

                    s.sequence = SEQ_INDEX_CRC32;
                    // fallthrough
                }

                SEQ_INDEX_CRC32 => {
                    let ret = crc32_validate(s, b);
                    if ret != XZ_STREAM_END {
                        return ret;
                    }

                    s.temp_size = STREAM_HEADER_SIZE;
                    s.sequence = SEQ_STREAM_FOOTER;
                    // fallthrough
                }

                SEQ_STREAM_FOOTER => {
                    if !fill_temp(s, b) {
                        return XZ_OK;
                    }

                    return dec_stream_footer(s);
                }

                _ => {}
            }
        }
    }
}

/// Run the XZ decoder (multi-call or single-call).
#[no_mangle]
pub unsafe extern "C" fn xz_dec_run(s: *mut XzDec, b: *mut XzBuf) -> u32 {
    unsafe {
        let s = &mut *s;

        if dec_is_single(s.mode) {
            xz_dec_reset(s);
        }

        let in_start = (*b).in_pos;
        let out_start = (*b).out_pos;
        let mut ret = dec_main(s, b);

        if dec_is_single(s.mode) {
            if ret == XZ_OK {
                ret = if (*b).in_pos == (*b).in_size {
                    XZ_DATA_ERROR
                } else {
                    XZ_BUF_ERROR
                };
            }

            if ret != XZ_STREAM_END {
                (*b).in_pos = in_start;
                (*b).out_pos = out_start;
            }
        } else if ret == XZ_OK && in_start == (*b).in_pos && out_start == (*b).out_pos {
            if s.allow_buf_error {
                ret = XZ_BUF_ERROR;
            }

            s.allow_buf_error = true;
        } else {
            s.allow_buf_error = false;
        }

        ret
    }
}

/// Allocate and initialize a XZ decoder state.
#[no_mangle]
pub unsafe extern "C" fn xz_dec_init(mode: u32, dict_max: u32) -> *mut XzDec {
    unsafe {
        // kmalloc(0x4d0, GFP_KERNEL): compile-time size-class dispatch, object-verified
        // composition — cache pointer at effective kmalloc_caches+0x58 (index 11),
        // flags 0xcc0, size 0x4d0.
        let base = &kmalloc_caches as *const c_void as *const u8;
        let cache = ptr::read_unaligned(base.add(0x58) as *const *const c_void);
        let s = __kmalloc_cache_noprof(cache, 0xcc0, 0x4d0) as *mut XzDec;
        if s.is_null() {
            return ptr::null_mut();
        }

        (*s).mode = mode;

        (*s).bcj = xz_dec_bcj_create(dec_is_single(mode));
        if (*s).bcj.is_null() {
            // error_bcj
            kfree(s as *const c_void);
            return ptr::null_mut();
        }

        (*s).lzma2 = xz_dec_lzma2_create(mode, dict_max);
        if (*s).lzma2.is_null() {
            // error_lzma2 — xz_dec_bcj_end() is kfree()
            kfree((*s).bcj as *const c_void);
            kfree(s as *const c_void);
            return ptr::null_mut();
        }

        xz_dec_reset(&mut *s);
        s
    }
}

/// Reset an already allocated decoder state.
#[no_mangle]
pub unsafe extern "C" fn xz_dec_reset(s: *mut XzDec) {
    unsafe {
        (*s).sequence = SEQ_STREAM_HEADER;
        (*s).allow_buf_error = false;
        (*s).pos = 0;
        (*s).crc32 = 0;
        // memzero of the full structs including padding — the padding bytes are
        // part of the object-verified CRC32 input over sizeof(struct xz_dec_hash).
        ptr::write_bytes(
            ptr::addr_of_mut!((*s).block) as *mut u8,
            0,
            core::mem::size_of::<XzBlockInfo>(),
        );
        ptr::write_bytes(
            ptr::addr_of_mut!((*s).index) as *mut u8,
            0,
            core::mem::size_of::<XzIndexInfo>(),
        );
        (*s).temp_pos = 0;
        (*s).temp_size = STREAM_HEADER_SIZE;
    }
}

/// Free the memory allocated for the decoder state.
#[no_mangle]
pub unsafe extern "C" fn xz_dec_end(s: *mut XzDec) {
    unsafe {
        if !s.is_null() {
            xz_dec_lzma2_end((*s).lzma2);
            // xz_dec_bcj_end() is kfree()
            kfree((*s).bcj as *const c_void);
            kfree(s as *const c_void);
        }
    }
}
