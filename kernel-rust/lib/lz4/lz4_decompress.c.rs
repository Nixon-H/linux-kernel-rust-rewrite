// SPDX-License-Identifier: BSD-2-Clause
//! Object-verified Rust transcription of Linux 7.3.7
//! `lib/lz4/lz4_decompress.c`.
//!
//! The C file is dual-use: `lib/decompress_unlz4.c` textually includes it for
//! the preboot decompressor.  This artifact therefore leaves the C translation
//! unit untouched and reproduces only the normal kernel object's ABI, exports,
//! module metadata, tables, and decompression semantics.
//!
//! Object-verified configuration/compositions:
//! - x86-64 little-endian kernel: all `get_unaligned*`/`put_unaligned*`
//!   operations are single unaligned machine accesses;
//! - `LZ4_memcpy`/`LZ4_memmove` with variable extent use the kernel `memcpy`
//!   and `memmove` externs, while constant-size decompressor copies are inline
//!   machine-word copies;
//! - `CONFIG_BUG` and debugging instrumentation are absent and contribute no
//!   instructions in the pristine object;
//! - all size/pointer arithmetic is wrapping exactly like the C object code.

#![allow(non_snake_case)]

use kernel::ffi::{c_char, c_int, c_void};

const MINMATCH: usize = 4;
const WILDCOPYLENGTH: usize = 8;
const LASTLITERALS: usize = 5;
const MFLIMIT: usize = WILDCOPYLENGTH + MINMATCH;
const MATCH_SAFEGUARD_DISTANCE: usize = 2 * WILDCOPYLENGTH - MINMATCH;
const ML_BITS: u32 = 4;
const ML_MASK: usize = (1 << ML_BITS) - 1;
const RUN_MASK: usize = 0xf;
const KB: usize = 1 << 10;

const NO_DICT: u8 = 0;
const WITH_PREFIX64K: u8 = 1;
const USING_EXT_DICT: u8 = 2;

unsafe extern "C" {
    fn memcpy(dst: *mut c_void, src: *const c_void, len: usize) -> *mut c_void;
    fn memmove(dst: *mut c_void, src: *const c_void, len: usize) -> *mut c_void;

    #[link_name = "dec64table.0"]
    static DEC64TABLE: [i32; 8];
    #[link_name = "inc32table.1"]
    static INC32TABLE: [u32; 8];
}

// The pristine compiler emits dec64table first and inc32table second in one
// 64-byte `.rodata` object area.  Keep both order and byte contents exact.
core::arch::global_asm!(
    ".section \".rodata\", \"a\"",
    ".balign 32",
    ".type dec64table.0,@object",
    "dec64table.0:",
    ".long 0, 0, 0, -1, -4, 1, 2, 3",
    ".size dec64table.0, 32",
    ".type inc32table.1,@object",
    "inc32table.1:",
    ".long 0, 1, 2, 1, 0, 4, 4, 4",
    ".size inc32table.1, 32",
    ".previous",
    // The C object carries empty .data and .bss section headers; switching
    // through them here reproduces that inventory without emitting content.
    ".section \".data\", \"wa\"",
    ".previous",
    ".section \".bss\", \"wa\"",
    ".previous",
);

// Exact pristine `.modinfo` byte sequence (description, license, file) and
// pristine local object symbols.  One assembly unit preserves ordering and
// avoids the SHF_RETAIN flag that a `#[used]` Rust static would carry.
core::arch::global_asm!(
    ".section \".modinfo\", \"a\"",
    ".type __UNIQUE_ID_modinfo_235,@object",
    "__UNIQUE_ID_modinfo_235:",
    ".asciz \"lz4_decompress.description=LZ4 decompressor\"",
    ".size __UNIQUE_ID_modinfo_235, 44",
    ".type __UNIQUE_ID_modinfo_234,@object",
    "__UNIQUE_ID_modinfo_234:",
    ".asciz \"lz4_decompress.license=Dual BSD/GPL\"",
    ".size __UNIQUE_ID_modinfo_234, 36",
    ".type __UNIQUE_ID_modinfo_233,@object",
    "__UNIQUE_ID_modinfo_233:",
    ".asciz \"lz4_decompress.file=lib/lz4/lz4_decompress\"",
    ".size __UNIQUE_ID_modinfo_233, 43",
    ".previous",
);

/// Byte-distance from `start` to `ptr`, with machine wrapping semantics.
#[inline(always)]
fn byte_distance(ptr: *const u8, start: *const u8) -> usize {
    (ptr as usize).wrapping_sub(start as usize)
}

/// The object's `_output_error` result: `-((ip - src)) - 1` modulo 2^32.
#[inline(always)]
fn output_error(ip: *const u8, src: *const u8) -> c_int {
    byte_distance(ip, src).wrapping_neg().wrapping_sub(1) as u32 as c_int
}

/// `LZ4_readLE16` — one unaligned little-endian u16 load.
///
/// # Safety
///
/// `p` must be readable for two bytes, exactly as required by the upstream
/// macro.
#[inline(always)]
unsafe fn read_le16(p: *const u8) -> u16 {
    // SAFETY: the caller upholds the upstream unaligned-load memory contract.
    u16::from_le(unsafe { core::ptr::read_unaligned(p.cast::<u16>()) })
}

/// `LZ4_write32` — one unaligned u32 store.
///
/// # Safety
///
/// `p` must be writable for four bytes, exactly as required by the upstream
/// macro.
#[inline(always)]
unsafe fn write32(p: *mut u8, value: u32) {
    // SAFETY: the caller upholds the upstream unaligned-store memory contract.
    unsafe { core::ptr::write_unaligned(p.cast::<u32>(), value) };
}

/// `LZ4_copy8` — one unaligned u64 copy on x86-64.
///
/// # Safety
///
/// `src` must be readable and `dst` writable for eight bytes.  This helper has
/// the upstream non-overlapping fast-copy contract.
#[inline(always)]
unsafe fn copy8(dst: *mut u8, src: *const u8) {
    // SAFETY: the caller upholds the upstream LZ4_copy8 memory contract.
    unsafe {
        let value = core::ptr::read_unaligned(src.cast::<u64>());
        core::ptr::write_unaligned(dst.cast::<u64>(), value);
    }
}

/// Inline constant-size copy of four bytes used by `LZ4_memcpy(..., 4)`.
///
/// # Safety
///
/// `src` must be readable and `dst` writable for four bytes under the upstream
/// non-overlapping-copy contract.
#[inline(always)]
unsafe fn copy4(dst: *mut u8, src: *const u8) {
    // SAFETY: the caller upholds the upstream constant-size memcpy contract.
    unsafe {
        let value = core::ptr::read_unaligned(src.cast::<u32>());
        core::ptr::write_unaligned(dst.cast::<u32>(), value);
    }
}

/// Inline constant-size copy of sixteen bytes used by safe-mode literals.
///
/// # Safety
///
/// `src` must be readable and `dst` writable for sixteen bytes under the
/// upstream constant-size memcpy contract.
#[inline(always)]
unsafe fn copy16(dst: *mut u8, src: *const u8) {
    // SAFETY: the caller upholds the upstream constant-size memcpy contract.
    unsafe {
        copy8(dst, src);
        copy8(dst.wrapping_add(8), src.wrapping_add(8));
    }
}

/// Inline copy of the eighteen bytes in the two-stage shortcut's fast match.
///
/// # Safety
///
/// `src` must be readable and `dst` writable for eighteen bytes under the
/// upstream constant-size memcpy contract.
#[inline(always)]
unsafe fn copy18(dst: *mut u8, src: *const u8) {
    // SAFETY: the caller upholds the upstream constant-size memcpy contract.
    unsafe {
        copy8(dst, src);
        copy8(dst.wrapping_add(8), src.wrapping_add(8));
        let tail = core::ptr::read_unaligned(src.wrapping_add(16).cast::<u16>());
        core::ptr::write_unaligned(dst.wrapping_add(16).cast::<u16>(), tail);
    }
}

/// `LZ4_wildCopy` — copy in eight-byte steps, overwriting up to seven bytes
/// beyond `dst_end`.
///
/// # Safety
///
/// The caller must uphold the upstream overwrite-margin contract for both
/// source and destination windows.
#[inline(always)]
unsafe fn wild_copy(mut dst: *mut u8, mut src: *const u8, dst_end: *mut u8) {
    // SAFETY: the caller upholds the upstream LZ4_wildCopy overwrite contract.
    unsafe {
        loop {
            copy8(dst, src);
            dst = dst.wrapping_add(8);
            src = src.wrapping_add(8);
            if (dst as usize) >= (dst_end as usize) {
                break;
            }
        }
    }
}

/// Forward byte-copy epilogue used at the end of a match.
///
/// This is the object-verified shape of GCC's vectorized lowering of the
/// upstream `while (op < cpy) *op++ = *match++` loop: when the count is at
/// least eight, the copy is not a destructive short forward overlap, and both
/// pointers are eight-byte aligned, copy eight-byte words first; otherwise use
/// the byte loop.  The first-overlap test is exactly `(dst - (src + 1)) <= 6`
/// in wrapping address arithmetic, so backward overlap remains eligible for
/// word copies just as in the pristine object.
///
/// # Safety
///
/// The caller must uphold the upstream end-of-match copy contract: bytes up
/// to `dst_end` are writable and the corresponding source bytes are readable.
#[inline(always)]
unsafe fn copy_match_tail(mut dst: *mut u8, mut src: *const u8, dst_end: *mut u8) {
    // SAFETY: the caller upholds the upstream end-of-match memory contract.
    unsafe {
        if (dst as usize) >= (dst_end as usize) {
            return;
        }
        let len = byte_distance(dst_end, dst);
        let forward_gap = (dst as usize).wrapping_sub((src as usize).wrapping_add(1));
        if len >= 8
            && forward_gap > 6
            && ((dst as usize) | (src as usize)) & 7 == 0
        {
            let word_len = len & !7usize;
            let word_end = dst.wrapping_add(word_len);
            loop {
                copy8(dst, src);
                dst = dst.wrapping_add(8);
                src = src.wrapping_add(8);
                if (dst as usize) >= (word_end as usize) {
                    break;
                }
            }
            if word_len == len {
                return;
            }

            // The word loop leaves one to seven bytes.  Preserve the
            // pristine object's unrolled epilogue rather than re-entering
            // the general overlap-copy loop.
            *dst = *src;
            dst = dst.wrapping_add(1);
            src = src.wrapping_add(1);
            if (dst as usize) == (dst_end as usize) {
                return;
            }
            *dst = *src;
            dst = dst.wrapping_add(1);
            src = src.wrapping_add(1);
            if (dst as usize) == (dst_end as usize) {
                return;
            }
            *dst = *src;
            dst = dst.wrapping_add(1);
            src = src.wrapping_add(1);
            if (dst as usize) == (dst_end as usize) {
                return;
            }
            *dst = *src;
            dst = dst.wrapping_add(1);
            src = src.wrapping_add(1);
            if (dst as usize) == (dst_end as usize) {
                return;
            }
            *dst = *src;
            dst = dst.wrapping_add(1);
            src = src.wrapping_add(1);
            if (dst as usize) == (dst_end as usize) {
                return;
            }
            *dst = *src;
            dst = dst.wrapping_add(1);
            src = src.wrapping_add(1);
            if (dst as usize) == (dst_end as usize) {
                return;
            }
            *dst = *src;
            return;
        }

        while (dst as usize) < (dst_end as usize) {
            *dst = *src;
            dst = dst.wrapping_add(1);
            src = src.wrapping_add(1);
        }
    }
}

/// Variable-length `memcpy` invocation retained as an extern call.
///
/// # Safety
///
/// Standard kernel `memcpy` object contract: non-overlapping `len`-byte
/// readable/writable objects.
#[inline(always)]
unsafe fn kernel_memcpy(dst: *mut u8, src: *const u8, len: usize) {
    // SAFETY: the caller upholds the kernel memcpy memory contract.
    unsafe {
        memcpy(dst.cast::<c_void>(), src.cast::<c_void>(), len);
    }
}

/// Variable-length `memmove` invocation retained as an extern call.
///
/// # Safety
///
/// Standard kernel `memmove` object contract: `len` bytes are readable at the
/// source and writable at the destination; overlap is permitted.
#[inline(always)]
unsafe fn kernel_memmove(dst: *mut u8, src: *const u8, len: usize) {
    // SAFETY: the caller upholds the kernel memmove memory contract.
    unsafe {
        memmove(dst.cast::<c_void>(), src.cast::<c_void>(), len);
    }
}

/// Exact transcription of the upstream statically specialized
/// `LZ4_decompress_generic` body.
///
/// `END_ON_INPUT` selects endOnInputSize, `PARTIAL` selects partial_decode,
/// and `DICT` is one of noDict/withPrefix64k/usingExtDict.  All arithmetic is
/// wrapping machine arithmetic as in the pristine object.
///
/// # Safety
///
/// This is the upstream decompressor contract.  In safe mode, `src` must be
/// readable for `src_size` bytes and `dst` writable for `output_size` bytes.
/// Fast mode deliberately trusts input layout exactly like upstream and uses
/// `output_size` as the output limit.  Dictionary pointers must describe the
/// caller-supplied prefix/external dictionary regions.
#[inline(always)]
#[expect(clippy::too_many_arguments)]
unsafe fn decompress_generic<const END_ON_INPUT: bool, const PARTIAL: bool, const DICT: u8>(
    src: *const u8,
    dst: *mut u8,
    src_size: c_int,
    output_size: c_int,
    low_prefix: *const u8,
    dict_start: *const u8,
    dict_size: usize,
) -> c_int {
    // SAFETY: this whole body is the raw-pointer transcription of the C
    // decompressor.  Its reads, writes, intentionally oversized constant
    // copies, overlap copies, and dictionary accesses are all governed by the
    // upstream contract in the enclosing safety documentation.
    unsafe {
        let mut ip = src;
        let iend = ip.wrapping_add(src_size as usize);
        let mut op = dst;
        let oend = op.wrapping_add(output_size as usize);
        let dict_end = dict_start.wrapping_add(dict_size);

        let check_offset = END_ON_INPUT && dict_size < 64 * KB;
        let short_iend = iend
            .wrapping_sub(if END_ON_INPUT { 14 } else { 8 })
            .wrapping_sub(2);
        let short_oend = oend
            .wrapping_sub(if END_ON_INPUT { 14 } else { 8 })
            .wrapping_sub(18);

        if END_ON_INPUT && output_size == 0 {
            return if src_size == 1 && *ip == 0 { 0 } else { -1 };
        }
        if !END_ON_INPUT && output_size == 0 {
            return if *ip == 0 { 1 } else { -1 };
        }
        if END_ON_INPUT && src_size == 0 {
            return -1;
        }

        'main_loop: loop {
            let mut length: usize;
            let mut match_ptr: *const u8 = core::ptr::null();
            let mut offset: usize = 0;

            let token = *ip;
            ip = ip.wrapping_add(1);
            length = (token as usize) >> ML_BITS;

            let literal_shortcut = if END_ON_INPUT {
                length != RUN_MASK
            } else {
                length <= 8
            };
            let input_shortcut = if END_ON_INPUT {
                (ip as usize) < (short_iend as usize)
            } else {
                true
            };
            let output_shortcut = (op as usize) <= (short_oend as usize);
            let mut copy_match_ready = false;

            if literal_shortcut && input_shortcut && output_shortcut {
                if END_ON_INPUT {
                    copy16(op, ip);
                } else {
                    copy8(op, ip);
                }
                op = op.wrapping_add(length);
                ip = ip.wrapping_add(length);

                length = (token as usize) & ML_MASK;
                offset = read_le16(ip) as usize;
                ip = ip.wrapping_add(2);
                match_ptr = op.wrapping_sub(offset);

                if length != ML_MASK
                    && offset >= 8
                    && (DICT == WITH_PREFIX64K
                        || (match_ptr as usize) >= (low_prefix as usize))
                {
                    copy18(op, match_ptr);
                    op = op.wrapping_add(length.wrapping_add(MINMATCH));
                    continue 'main_loop;
                }

                copy_match_ready = true;
            }

            if !copy_match_ready {
                if length == RUN_MASK {
                    if END_ON_INPUT
                        && (ip as usize) >= (iend.wrapping_sub(RUN_MASK) as usize)
                    {
                        return output_error(ip, src);
                    }
                    loop {
                        let s = *ip as usize;
                        ip = ip.wrapping_add(1);
                        length = length.wrapping_add(s);
                        let input_remains = if END_ON_INPUT {
                            (ip as usize) < (iend.wrapping_sub(RUN_MASK) as usize)
                        } else {
                            true
                        };
                        if !(input_remains && s == 255) {
                            break;
                        }
                    }

                    if END_ON_INPUT
                        && (op as usize).wrapping_add(length) < op as usize
                    {
                        return output_error(ip, src);
                    }
                    if END_ON_INPUT
                        && (ip as usize).wrapping_add(length) < ip as usize
                    {
                        return output_error(ip, src);
                    }
                }

                let mut cpy = op.wrapping_add(length);
                let end_literals = if END_ON_INPUT {
                    (cpy as usize) > (oend.wrapping_sub(MFLIMIT) as usize)
                        || (ip.wrapping_add(length) as usize)
                            > (iend.wrapping_sub(2 + 1 + LASTLITERALS) as usize)
                } else {
                    (cpy as usize) > (oend.wrapping_sub(WILDCOPYLENGTH) as usize)
                };

                if end_literals {
                    if PARTIAL {
                        if (cpy as usize) > (oend as usize) {
                            cpy = oend;
                            length = byte_distance(oend, op);
                        }
                        if END_ON_INPUT
                            && ((ip.wrapping_add(length) as usize) > (iend as usize))
                        {
                            return output_error(ip, src);
                        }
                    } else {
                        if !END_ON_INPUT && (cpy as usize) != (oend as usize) {
                            return output_error(ip, src);
                        }
                        if END_ON_INPUT
                            && (((ip.wrapping_add(length) as usize) != (iend as usize))
                                || ((cpy as usize) > (oend as usize)))
                        {
                            return output_error(ip, src);
                        }
                    }

                    kernel_memmove(op, ip, length);
                    ip = ip.wrapping_add(length);
                    op = op.wrapping_add(length);

                    if !PARTIAL
                        || (cpy as usize) == (oend as usize)
                        || (ip as usize) >= (iend.wrapping_sub(2) as usize)
                    {
                        break 'main_loop;
                    }
                } else {
                    wild_copy(op, ip, cpy);
                    ip = ip.wrapping_add(length);
                    op = cpy;
                }

                offset = read_le16(ip) as usize;
                ip = ip.wrapping_add(2);
                match_ptr = op.wrapping_sub(offset);
                length = (token as usize) & ML_MASK;
            }

            if check_offset
                && (match_ptr.wrapping_add(dict_size) as usize) < low_prefix as usize
            {
                return output_error(ip, src);
            }

            if !PARTIAL {
                write32(op, offset as u32);
            }

            if length == ML_MASK {
                loop {
                    let s = *ip as usize;
                    ip = ip.wrapping_add(1);
                    if END_ON_INPUT
                        && (ip as usize) > (iend.wrapping_sub(LASTLITERALS) as usize)
                    {
                        return output_error(ip, src);
                    }
                    length = length.wrapping_add(s);
                    if s != 255 {
                        break;
                    }
                }

                if END_ON_INPUT
                    && (op as usize).wrapping_add(length) < op as usize
                {
                    return output_error(ip, src);
                }
            }

            length = length.wrapping_add(MINMATCH);

            if DICT == USING_EXT_DICT && (match_ptr as usize) < (low_prefix as usize) {
                if (op.wrapping_add(length) as usize)
                    > (oend.wrapping_sub(LASTLITERALS) as usize)
                {
                    if !PARTIAL {
                        return output_error(ip, src);
                    }
                    length = length.min(byte_distance(oend, op));
                }

                if length <= byte_distance(low_prefix, match_ptr) {
                    let from = dict_end.wrapping_sub(byte_distance(low_prefix, match_ptr));
                    kernel_memmove(op, from, length);
                    op = op.wrapping_add(length);
                } else {
                    let copy_size = byte_distance(low_prefix, match_ptr);
                    let rest_size = length.wrapping_sub(copy_size);
                    kernel_memcpy(op, dict_end.wrapping_sub(copy_size), copy_size);
                    op = op.wrapping_add(copy_size);
                    if rest_size > byte_distance(op, low_prefix) {
                        let end_of_match = op.wrapping_add(rest_size);
                        let mut copy_from = low_prefix;
                        while (op as usize) < (end_of_match as usize) {
                            *op = *copy_from;
                            op = op.wrapping_add(1);
                            copy_from = copy_from.wrapping_add(1);
                        }
                    } else {
                        kernel_memcpy(op, low_prefix, rest_size);
                        op = op.wrapping_add(rest_size);
                    }
                }
                continue 'main_loop;
            }

            let cpy = op.wrapping_add(length);

            if PARTIAL
                && (cpy as usize) > (oend.wrapping_sub(MATCH_SAFEGUARD_DISTANCE) as usize)
            {
                let mlen = length.min(byte_distance(oend, op));
                let match_end = match_ptr.wrapping_add(mlen);
                let copy_end = op.wrapping_add(mlen);

                if (match_end as usize) > (op as usize) {
                    while (op as usize) < (copy_end as usize) {
                        *op = *match_ptr;
                        op = op.wrapping_add(1);
                        match_ptr = match_ptr.wrapping_add(1);
                    }
                } else {
                    kernel_memcpy(op, match_ptr, mlen);
                }
                op = copy_end;
                if (op as usize) == (oend as usize) {
                    break 'main_loop;
                }
                continue 'main_loop;
            }

            if offset < 8 {
                *op = *match_ptr;
                *op.wrapping_add(1) = *match_ptr.wrapping_add(1);
                *op.wrapping_add(2) = *match_ptr.wrapping_add(2);
                *op.wrapping_add(3) = *match_ptr.wrapping_add(3);
                match_ptr = match_ptr.wrapping_add(INC32TABLE[offset] as usize);
                copy4(op.wrapping_add(4), match_ptr);
                match_ptr = match_ptr.wrapping_sub(DEC64TABLE[offset] as usize);
            } else {
                copy8(op, match_ptr);
                match_ptr = match_ptr.wrapping_add(8);
            }

            op = op.wrapping_add(8);

            if (cpy as usize) > (oend.wrapping_sub(MATCH_SAFEGUARD_DISTANCE) as usize) {
                let ocopy_limit = oend.wrapping_sub(WILDCOPYLENGTH - 1);

                if (cpy as usize) > (oend.wrapping_sub(LASTLITERALS) as usize) {
                    return output_error(ip, src);
                }

                if (op as usize) < (ocopy_limit as usize) {
                    wild_copy(op, match_ptr, ocopy_limit);
                    match_ptr = match_ptr.wrapping_add(byte_distance(ocopy_limit, op));
                    op = ocopy_limit;
                }
                copy_match_tail(op, match_ptr, cpy);
            } else {
                copy8(op, match_ptr);
                if length > 16 {
                    wild_copy(
                        op.wrapping_add(8),
                        match_ptr.wrapping_add(8),
                        cpy,
                    );
                }
            }
            op = cpy;
        }

        if END_ON_INPUT {
            byte_distance(op, dst) as u32 as c_int
        } else {
            byte_distance(ip, src) as u32 as c_int
        }
    }
}

/// Internal implementation of `LZ4_decompress_safe`.
///
/// Keeping the body private lets intra-object callers avoid PLT-style
/// relocations against the exported wrapper, exactly as required by the
/// migration calling convention; the exported wrapper below is a thin tail
/// call to this body.
///
/// # Safety
///
/// `source` must be readable for `compressedSize` bytes and `dest` writable
/// for `maxDecompressedSize` bytes, exactly as upstream.
#[inline(never)]
unsafe extern "C" fn decompress_safe_impl(
    source: *const c_char,
    dest: *mut c_char,
    compressedSize: c_int,
    maxDecompressedSize: c_int,
) -> c_int {
    // SAFETY: the caller upholds the upstream decompress_safe contract.
    unsafe {
        decompress_generic::<true, false, NO_DICT>(
            source.cast::<u8>(),
            dest.cast::<u8>(),
            compressedSize,
            maxDecompressedSize,
            dest.cast::<u8>(),
            core::ptr::null(),
            0,
        )
    }
}

/// Decompress a complete LZ4 block with full input/output validation.
///
/// # Safety
///
/// `source` must be readable for `compressedSize` bytes and `dest` writable
/// for `maxDecompressedSize` bytes, exactly as upstream.
#[no_mangle]
#[inline(never)]
pub unsafe extern "C" fn LZ4_decompress_safe(
    source: *const c_char,
    dest: *mut c_char,
    compressedSize: c_int,
    maxDecompressedSize: c_int,
) -> c_int {
    // SAFETY: the caller upholds the upstream decompress_safe contract; the
    // implementation function has the same contract and ABI.
    unsafe { decompress_safe_impl(source, dest, compressedSize, maxDecompressedSize) }
}

/// Internal implementation of upstream's static withPrefix64k instantiation.
///
/// # Safety
///
/// Same upstream compressed block contract as `LZ4_decompress_safe`, with a
/// full 64 KiB prefix ending at `dest`.
#[inline(never)]
unsafe fn safe_with_prefix64k_impl(
    source: *const u8,
    dest: *mut u8,
    compressed_size: c_int,
    max_output_size: c_int,
) -> c_int {
    // SAFETY: the caller upholds the upstream helper contract.
    unsafe {
        decompress_generic::<true, false, WITH_PREFIX64K>(
            source,
            dest,
            compressed_size,
            max_output_size,
            dest.wrapping_sub(64 * KB),
            core::ptr::null(),
            0,
        )
    }
}

core::arch::global_asm!(
    ".type LZ4_decompress_safe_withPrefix64k,@function",
    ".set LZ4_decompress_safe_withPrefix64k, {impl_}",
    impl_ = sym safe_with_prefix64k_impl,
);

/// Internal implementation of upstream's static small-prefix instantiation.
///
/// # Safety
///
/// Same upstream compressed block contract as `LZ4_decompress_safe`; the
/// caller supplies the exact contiguous prefix size.
#[inline(never)]
unsafe fn safe_with_small_prefix_impl(
    source: *const u8,
    dest: *mut u8,
    compressed_size: c_int,
    max_output_size: c_int,
    prefix_size: usize,
) -> c_int {
    // SAFETY: the caller upholds the upstream helper contract.
    unsafe {
        decompress_generic::<true, false, NO_DICT>(
            source,
            dest,
            compressed_size,
            max_output_size,
            dest.wrapping_sub(prefix_size),
            core::ptr::null(),
            0,
        )
    }
}

core::arch::global_asm!(
    ".type LZ4_decompress_safe_withSmallPrefix,@function",
    ".set LZ4_decompress_safe_withSmallPrefix, {impl_}",
    impl_ = sym safe_with_small_prefix_impl,
);

/// Internal implementation of upstream's static safe external-dictionary
/// instantiation.
///
/// # Safety
///
/// `dict_start`/`dict_size` must describe the external dictionary, and the
/// compressed input/output contract is the upstream one.
#[inline(never)]
unsafe fn safe_force_ext_dict_impl(
    source: *const u8,
    dest: *mut u8,
    compressed_size: c_int,
    max_output_size: c_int,
    dict_start: *const u8,
    dict_size: usize,
) -> c_int {
    // SAFETY: the caller upholds the upstream helper contract.
    unsafe {
        decompress_generic::<true, false, USING_EXT_DICT>(
            source,
            dest,
            compressed_size,
            max_output_size,
            dest,
            dict_start,
            dict_size,
        )
    }
}

core::arch::global_asm!(
    ".type LZ4_decompress_safe_forceExtDict,@function",
    ".set LZ4_decompress_safe_forceExtDict, {impl_}",
    impl_ = sym safe_force_ext_dict_impl,
);

/// Internal implementation of upstream's static fast external-dictionary
/// instantiation.
///
/// # Safety
///
/// Fast mode has the upstream trusting-input contract; dictionary arguments
/// must describe the external dictionary.
#[inline(never)]
unsafe fn fast_ext_dict_impl(
    source: *const u8,
    dest: *mut u8,
    original_size: c_int,
    dict_start: *const u8,
    dict_size: usize,
) -> c_int {
    // SAFETY: the caller upholds the upstream helper contract.
    unsafe {
        decompress_generic::<false, false, USING_EXT_DICT>(
            source,
            dest,
            0,
            original_size,
            dest,
            dict_start,
            dict_size,
        )
    }
}

core::arch::global_asm!(
    ".type LZ4_decompress_fast_extDict,@function",
    ".set LZ4_decompress_fast_extDict, {impl_}",
    impl_ = sym fast_ext_dict_impl,
);

/// Decompress a block until either the target output or destination capacity
/// is reached.
///
/// # Safety
///
/// `src` must be readable for `compressedSize` bytes and `dst` writable for
/// `dstCapacity` bytes, exactly as upstream.
#[no_mangle]
#[inline(never)]
pub unsafe extern "C" fn LZ4_decompress_safe_partial(
    src: *const c_char,
    dst: *mut c_char,
    compressedSize: c_int,
    targetOutputSize: c_int,
    dstCapacity: c_int,
) -> c_int {
    // SAFETY: the caller upholds the upstream partial-decode contract.
    unsafe {
        let capacity = targetOutputSize.min(dstCapacity);
        decompress_generic::<true, true, NO_DICT>(
            src.cast::<u8>(),
            dst.cast::<u8>(),
            compressedSize,
            capacity,
            dst.cast::<u8>(),
            core::ptr::null(),
            0,
        )
    }
}

/// Internal implementation of `LZ4_decompress_fast`.
///
/// # Safety
///
/// This is upstream fast mode: `dest` must be writable for `originalSize`
/// bytes and the compressed input must be structurally valid for that output.
#[inline(never)]
unsafe extern "C" fn decompress_fast_impl(
    source: *const c_char,
    dest: *mut c_char,
    originalSize: c_int,
) -> c_int {
    // SAFETY: the caller upholds the upstream fast-decode contract.
    unsafe {
        decompress_generic::<false, false, WITH_PREFIX64K>(
            source.cast::<u8>(),
            dest.cast::<u8>(),
            0,
            originalSize,
            (dest.cast::<u8>()).wrapping_sub(64 * KB),
            core::ptr::null(),
            0,
        )
    }
}

/// Decompress a trusted LZ4 block whose decompressed size is known.
///
/// # Safety
///
/// This is upstream fast mode: `dest` must be writable for `originalSize`
/// bytes and the compressed input must be structurally valid for that output.
#[no_mangle]
#[inline(never)]
pub unsafe extern "C" fn LZ4_decompress_fast(
    source: *const c_char,
    dest: *mut c_char,
    originalSize: c_int,
) -> c_int {
    // SAFETY: the caller upholds the upstream fast-decode contract; the
    // implementation function has the same contract and ABI.
    unsafe { decompress_fast_impl(source, dest, originalSize) }
}

#[repr(C)]
struct StreamDecodeInternal {
    external_dict: *const u8,
    ext_dict_size: usize,
    prefix_end: *const u8,
    prefix_size: usize,
}

/// Opaque streaming decode state with the upstream 32-byte/8-byte-aligned
/// `LZ4_streamDecode_t` storage layout.
#[repr(C, align(8))]
pub struct LZ4StreamDecode {
    table: [u64; 4],
}

/// Initialize streaming decode state with an optional dictionary.
///
/// # Safety
///
/// `LZ4_streamDecode` must point to writable upstream stream storage, and
/// `dictionary` must be valid for the positive byte count represented by
/// `dictSize` when that size is nonzero.
#[no_mangle]
#[inline(never)]
pub unsafe extern "C" fn LZ4_setStreamDecode(
    LZ4_streamDecode: *mut LZ4StreamDecode,
    dictionary: *const c_char,
    dictSize: c_int,
) -> c_int {
    // SAFETY: the caller supplies valid upstream stream storage.
    unsafe {
        let lz4sd = LZ4_streamDecode.cast::<StreamDecodeInternal>();
        (*lz4sd).prefix_size = dictSize as usize;
        (*lz4sd).prefix_end = (dictionary.cast::<u8>()).wrapping_add(dictSize as usize);
        (*lz4sd).external_dict = core::ptr::null();
        (*lz4sd).ext_dict_size = 0;
        1
    }
}

/// Continue safe decompression on a streaming decode state.
///
/// # Safety
///
/// All pointers and prior-prefix memory must satisfy the upstream streaming
/// decoder contract; compressed input and output buffer sizes are validated
/// in safe mode.
#[no_mangle]
#[inline(never)]
pub unsafe extern "C" fn LZ4_decompress_safe_continue(
    LZ4_streamDecode: *mut LZ4StreamDecode,
    source: *const c_char,
    dest: *mut c_char,
    compressedSize: c_int,
    maxOutputSize: c_int,
) -> c_int {
    // SAFETY: the caller upholds the upstream streaming decode contract.
    unsafe {
        let lz4sd = LZ4_streamDecode.cast::<StreamDecodeInternal>();
        let src = source.cast::<u8>();
        let dst = dest.cast::<u8>();
        let result: c_int;

        if (*lz4sd).prefix_size == 0 {
            result = decompress_safe_impl(source, dest, compressedSize, maxOutputSize);
            if result <= 0 {
                return result;
            }
            (*lz4sd).prefix_size = result as usize;
            (*lz4sd).prefix_end = dst.wrapping_add(result as usize);
        } else if (*lz4sd).prefix_end == dst.cast_const() {
            if (*lz4sd).prefix_size >= 64 * KB - 1 {
                result = safe_with_prefix64k_impl(
                    src,
                    dst,
                    compressedSize,
                    maxOutputSize,
                );
            } else if (*lz4sd).ext_dict_size == 0 {
                result = safe_with_small_prefix_impl(
                    src,
                    dst,
                    compressedSize,
                    maxOutputSize,
                    (*lz4sd).prefix_size,
                );
            } else {
                result = decompress_generic::<true, false, USING_EXT_DICT>(
                    src,
                    dst,
                    compressedSize,
                    maxOutputSize,
                    dst.wrapping_sub((*lz4sd).prefix_size),
                    (*lz4sd).external_dict,
                    (*lz4sd).ext_dict_size,
                );
            }
            if result <= 0 {
                return result;
            }
            (*lz4sd).prefix_size = (*lz4sd).prefix_size.wrapping_add(result as usize);
            (*lz4sd).prefix_end = (*lz4sd).prefix_end.wrapping_add(result as usize);
        } else {
            (*lz4sd).ext_dict_size = (*lz4sd).prefix_size;
            (*lz4sd).external_dict = (*lz4sd)
                .prefix_end
                .wrapping_sub((*lz4sd).ext_dict_size);
            result = safe_force_ext_dict_impl(
                src,
                dst,
                compressedSize,
                maxOutputSize,
                (*lz4sd).external_dict,
                (*lz4sd).ext_dict_size,
            );
            if result <= 0 {
                return result;
            }
            (*lz4sd).prefix_size = result as usize;
            (*lz4sd).prefix_end = dst.wrapping_add(result as usize);
        }

        result
    }
}

/// Continue fast decompression on a streaming decode state.
///
/// # Safety
///
/// All pointers and prior-prefix memory must satisfy the upstream streaming
/// decoder contract, including fast mode's trusted-input requirement.
#[no_mangle]
#[inline(never)]
pub unsafe extern "C" fn LZ4_decompress_fast_continue(
    LZ4_streamDecode: *mut LZ4StreamDecode,
    source: *const c_char,
    dest: *mut c_char,
    originalSize: c_int,
) -> c_int {
    // SAFETY: the caller upholds the upstream streaming decode contract.
    unsafe {
        let lz4sd = LZ4_streamDecode.cast::<StreamDecodeInternal>();
        let src = source.cast::<u8>();
        let dst = dest.cast::<u8>();
        let result: c_int;

        if (*lz4sd).prefix_size == 0 {
            result = decompress_fast_impl(source, dest, originalSize);
            if result <= 0 {
                return result;
            }
            (*lz4sd).prefix_size = originalSize as usize;
            (*lz4sd).prefix_end = dst.wrapping_add(originalSize as usize);
        } else if (*lz4sd).prefix_end == dst.cast_const() {
            if (*lz4sd).prefix_size >= 64 * KB - 1 || (*lz4sd).ext_dict_size == 0 {
                result = decompress_fast_impl(source, dest, originalSize);
            } else {
                result = decompress_generic::<false, false, USING_EXT_DICT>(
                    src,
                    dst,
                    0,
                    originalSize,
                    dst.wrapping_sub((*lz4sd).prefix_size),
                    (*lz4sd).external_dict,
                    (*lz4sd).ext_dict_size,
                );
            }
            if result <= 0 {
                return result;
            }
            (*lz4sd).prefix_size = (*lz4sd)
                .prefix_size
                .wrapping_add(originalSize as usize);
            (*lz4sd).prefix_end = (*lz4sd)
                .prefix_end
                .wrapping_add(originalSize as usize);
        } else {
            (*lz4sd).ext_dict_size = (*lz4sd).prefix_size;
            (*lz4sd).external_dict = (*lz4sd)
                .prefix_end
                .wrapping_sub((*lz4sd).ext_dict_size);
            result = fast_ext_dict_impl(
                src,
                dst,
                originalSize,
                (*lz4sd).external_dict,
                (*lz4sd).ext_dict_size,
            );
            if result <= 0 {
                return result;
            }
            (*lz4sd).prefix_size = originalSize as usize;
            (*lz4sd).prefix_end = dst.wrapping_add(originalSize as usize);
        }

        result
    }
}

/// Decompress safely using a caller-supplied dictionary.
///
/// # Safety
///
/// Input, output, and dictionary memory must satisfy the upstream usingDict
/// contract.
#[no_mangle]
#[inline(never)]
pub unsafe extern "C" fn LZ4_decompress_safe_usingDict(
    source: *const c_char,
    dest: *mut c_char,
    compressedSize: c_int,
    maxOutputSize: c_int,
    dictStart: *const c_char,
    dictSize: c_int,
) -> c_int {
    // SAFETY: the caller upholds the upstream usingDict contract.
    unsafe {
        let src = source.cast::<u8>();
        let dst = dest.cast::<u8>();
        let dict = dictStart.cast::<u8>();

        if dictSize == 0 {
            return decompress_safe_impl(source, dest, compressedSize, maxOutputSize);
        }
        if dict.wrapping_add(dictSize as usize) == dst {
            if dictSize >= (64 * KB - 1) as c_int {
                return safe_with_prefix64k_impl(src, dst, compressedSize, maxOutputSize);
            }
            return safe_with_small_prefix_impl(
                src,
                dst,
                compressedSize,
                maxOutputSize,
                dictSize as usize,
            );
        }
        safe_force_ext_dict_impl(
            src,
            dst,
            compressedSize,
            maxOutputSize,
            dict,
            dictSize as usize,
        )
    }
}

/// Decompress in fast mode using a caller-supplied dictionary.
///
/// # Safety
///
/// Input, output, and dictionary memory must satisfy the upstream usingDict
/// contract, including fast mode's trusted-input requirement.
#[no_mangle]
#[inline(never)]
pub unsafe extern "C" fn LZ4_decompress_fast_usingDict(
    source: *const c_char,
    dest: *mut c_char,
    originalSize: c_int,
    dictStart: *const c_char,
    dictSize: c_int,
) -> c_int {
    // SAFETY: the caller upholds the upstream fast usingDict contract.
    unsafe {
        let src = source.cast::<u8>();
        let dst = dest.cast::<u8>();
        let dict = dictStart.cast::<u8>();

        if dictSize == 0 || dict.wrapping_add(dictSize as usize) == dst {
            return decompress_fast_impl(source, dest, originalSize);
        }

        fast_ext_dict_impl(src, dst, originalSize, dict, dictSize as usize)
    }
}

// Export records in exact upstream source order.  They are emitted in one
// assembly unit because rustc does not guarantee ordering of separate asm
// items.  Each record is license NUL + namespace NUL + aligned symbol quad.
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_LZ4_decompress_safe:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad LZ4_decompress_safe",
    "__export_symbol_LZ4_decompress_safe_partial:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad LZ4_decompress_safe_partial",
    "__export_symbol_LZ4_decompress_fast:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad LZ4_decompress_fast",
    "__export_symbol_LZ4_setStreamDecode:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad LZ4_setStreamDecode",
    "__export_symbol_LZ4_decompress_safe_continue:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad LZ4_decompress_safe_continue",
    "__export_symbol_LZ4_decompress_fast_continue:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad LZ4_decompress_fast_continue",
    "__export_symbol_LZ4_decompress_safe_usingDict:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad LZ4_decompress_safe_usingDict",
    "__export_symbol_LZ4_decompress_fast_usingDict:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad LZ4_decompress_fast_usingDict",
    ".previous",
);

// `__ADDRESSABLE(sym)` references emitted by EXPORT_SYMBOL in the pristine C
// object.  Pristine emits reverse order with these exact UNIQUE_ID names.
core::arch::global_asm!(
    ".section \".discard.addressable\", \"aw\"",
    ".balign 8",
    ".type __UNIQUE_ID_addressable_LZ4_decompress_fast_usingDict_232,@object",
    "__UNIQUE_ID_addressable_LZ4_decompress_fast_usingDict_232:",
    ".quad LZ4_decompress_fast_usingDict",
    ".size __UNIQUE_ID_addressable_LZ4_decompress_fast_usingDict_232, 8",
    ".type __UNIQUE_ID_addressable_LZ4_decompress_safe_usingDict_231,@object",
    "__UNIQUE_ID_addressable_LZ4_decompress_safe_usingDict_231:",
    ".quad LZ4_decompress_safe_usingDict",
    ".size __UNIQUE_ID_addressable_LZ4_decompress_safe_usingDict_231, 8",
    ".type __UNIQUE_ID_addressable_LZ4_decompress_fast_continue_230,@object",
    "__UNIQUE_ID_addressable_LZ4_decompress_fast_continue_230:",
    ".quad LZ4_decompress_fast_continue",
    ".size __UNIQUE_ID_addressable_LZ4_decompress_fast_continue_230, 8",
    ".type __UNIQUE_ID_addressable_LZ4_decompress_safe_continue_229,@object",
    "__UNIQUE_ID_addressable_LZ4_decompress_safe_continue_229:",
    ".quad LZ4_decompress_safe_continue",
    ".size __UNIQUE_ID_addressable_LZ4_decompress_safe_continue_229, 8",
    ".type __UNIQUE_ID_addressable_LZ4_setStreamDecode_228,@object",
    "__UNIQUE_ID_addressable_LZ4_setStreamDecode_228:",
    ".quad LZ4_setStreamDecode",
    ".size __UNIQUE_ID_addressable_LZ4_setStreamDecode_228, 8",
    ".type __UNIQUE_ID_addressable_LZ4_decompress_fast_227,@object",
    "__UNIQUE_ID_addressable_LZ4_decompress_fast_227:",
    ".quad LZ4_decompress_fast",
    ".size __UNIQUE_ID_addressable_LZ4_decompress_fast_227, 8",
    ".type __UNIQUE_ID_addressable_LZ4_decompress_safe_partial_226,@object",
    "__UNIQUE_ID_addressable_LZ4_decompress_safe_partial_226:",
    ".quad LZ4_decompress_safe_partial",
    ".size __UNIQUE_ID_addressable_LZ4_decompress_safe_partial_226, 8",
    ".type __UNIQUE_ID_addressable_LZ4_decompress_safe_225,@object",
    "__UNIQUE_ID_addressable_LZ4_decompress_safe_225:",
    ".quad LZ4_decompress_safe",
    ".size __UNIQUE_ID_addressable_LZ4_decompress_safe_225, 8",
    ".previous",
);
