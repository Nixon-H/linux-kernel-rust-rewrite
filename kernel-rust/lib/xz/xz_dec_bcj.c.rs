// SPDX-License-Identifier: 0BSD
//! Object-verified transcription of Linux 7.3.7 `lib/xz/xz_dec_bcj.c` (xz decoder core batch).
//!
//! Branch/Call/Jump (BCJ) filter decoders.  Config gates active in this build:
//! `XZ_DEC_BCJ` plus all seven filters (`XZ_DEC_X86`, `XZ_DEC_POWERPC`, `XZ_DEC_ARM`,
//! `XZ_DEC_ARMTHUMB`, `XZ_DEC_SPARC`, `XZ_DEC_ARM64`, `XZ_DEC_RISCV`); `XZ_DEC_MICROLZMA` unset.
//!
//! Object-verified facts (pristine `xz_dec_bcj.o`):
//! - `struct xz_dec_bcj` layout: type@0, ret@4, single_call@8, pos@0xc, x86_prev_mask@0x10,
//!   out@0x18, out_pos@0x20, out_size@0x28, temp.filtered@0x30, temp.size@0x38, temp.buf@0x40,
//!   sizeof = 0x50.
//! - `xz_dec_bcj_create` allocates with `__kmalloc_cache_noprof`, cache pointer loaded at
//!   effective `kmalloc_caches + 0x8` (kmalloc index 1, the 96-byte cache for the 80-byte
//!   object), flags 0xcc0, size 0x50.
//! - `.rodata` is exactly 16 bytes: mask_to_allowed_status (8) then mask_to_bit_num (8).
//! - Undefined symbols: `__kmalloc_cache_noprof`, `kmalloc_caches`, `memmove`, `xz_dec_lzma2_run`.
//!   gcc inlines all memcpy as `rep movsb`; rustc lowering differs (documented mem* variance).

#![allow(dead_code)]
#![allow(non_snake_case)]
#![allow(clippy::missing_safety_doc)]

use core::ffi::c_void;
use core::ptr;

unsafe extern "C" {
    fn __kmalloc_cache_noprof(cache: *const c_void, flags: u32, size: usize) -> *mut c_void;
    fn memmove(dst: *mut c_void, src: *const c_void, n: usize) -> *mut c_void;
    fn xz_dec_lzma2_run(s: *mut c_void, b: *mut XzBuf) -> u32;
    static kmalloc_caches: c_void;
}

// Exact pristine `.rodata` byte sequence (16 bytes): the two x86 filter tables in order.
core::arch::global_asm!(
    ".section \".rodata\", \"a\"",
    "mask_to_allowed_status.0:",
    "bcj_mask_to_allowed_status:",
    ".byte 1, 1, 1, 0, 1, 0, 0, 0",
    "mask_to_bit_num.1:",
    "bcj_mask_to_bit_num:",
    ".byte 0, 1, 2, 2, 3, 3, 3, 3",
    ".previous",
);

unsafe extern "C" {
    static bcj_mask_to_allowed_status: [u8; 8];
    static bcj_mask_to_bit_num: [u8; 8];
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

// enum xz_ret values — object-verified against pristine cmp immediates
const XZ_OK: u32 = 0;
const XZ_STREAM_END: u32 = 1;
const XZ_OPTIONS_ERROR: u32 = 6;

// BCJ filter IDs
const BCJ_X86: u32 = 4;
const BCJ_POWERPC: u32 = 5;
const BCJ_ARM: u32 = 7;
const BCJ_ARMTHUMB: u32 = 8;
const BCJ_SPARC: u32 = 9;
const BCJ_ARM64: u32 = 10;
const BCJ_RISCV: u32 = 11;

/// struct xz_dec_bcj — layout object-verified against pristine offsets.
#[repr(C)]
pub struct XzDecBcj {
    type_: u32,          // 0x00
    ret: u32,            // 0x04
    single_call: bool,   // 0x08
    pos: u32,            // 0x0c
    x86_prev_mask: u32,  // 0x10
    out: *mut u8,        // 0x18
    out_pos: usize,      // 0x20
    out_size: usize,     // 0x28
    temp_filtered: usize, // 0x30
    temp_size: usize,    // 0x38
    temp_buf: [u8; 16],  // 0x40
}

const _: () = assert!(core::mem::size_of::<XzDecBcj>() == 0x50);
const _: () = assert!(core::mem::offset_of!(XzDecBcj, pos) == 0x0c);
const _: () = assert!(core::mem::offset_of!(XzDecBcj, out) == 0x18);
const _: () = assert!(core::mem::offset_of!(XzDecBcj, temp_filtered) == 0x30);
const _: () = assert!(core::mem::offset_of!(XzDecBcj, temp_buf) == 0x40);

#[inline(always)]
unsafe fn bcj_x86_test_msbyte(b: u8) -> bool {
    b == 0x00 || b == 0xFF
}

/// x86 or x86-64 BCJ filter.
unsafe fn bcj_x86(s: *mut XzDecBcj, buf: *mut u8, mut size: usize) -> usize {
    unsafe {
        let mut i: usize;
        let mut prev_pos: usize = usize::MAX; // (size_t)-1
        let mut prev_mask: u32 = (*s).x86_prev_mask;
        let mut src: u32;
        let mut dest: u32;
        let mut j: u32;
        let mut b: u8;

        if size <= 4 {
            return 0;
        }

        size = size.wrapping_sub(4);
        i = 0;
        while i < size {
            if (*buf.wrapping_add(i) & 0xFE) != 0xE8 {
                i = i.wrapping_add(1);
                continue;
            }

            prev_pos = i.wrapping_sub(prev_pos);
            if prev_pos > 3 {
                prev_mask = 0;
            } else {
                prev_mask = prev_mask.wrapping_shl(prev_pos.wrapping_sub(1) as u32) & 7;
                if prev_mask != 0 {
                    b = *buf.wrapping_add(
                        i.wrapping_add(4)
                            .wrapping_sub(bcj_mask_to_bit_num[prev_mask as usize] as usize),
                    );
                    if bcj_mask_to_allowed_status[prev_mask as usize] == 0
                        || bcj_x86_test_msbyte(b)
                    {
                        prev_pos = i;
                        prev_mask = (prev_mask << 1) | 1;
                        i = i.wrapping_add(1);
                        continue;
                    }
                }
            }

            prev_pos = i;

            if bcj_x86_test_msbyte(*buf.wrapping_add(i.wrapping_add(4))) {
                src = u32::from_le(ptr::read_unaligned(
                    buf.wrapping_add(i.wrapping_add(1)) as *const u32,
                ));
                loop {
                    dest = src.wrapping_sub(
                        (*s).pos.wrapping_add(i as u32).wrapping_add(5),
                    );
                    if prev_mask == 0 {
                        break;
                    }

                    j = u32::from(bcj_mask_to_bit_num[prev_mask as usize]).wrapping_mul(8);
                    b = (dest.wrapping_shr(24u32.wrapping_sub(j))) as u8;
                    if !bcj_x86_test_msbyte(b) {
                        break;
                    }

                    src = dest
                        ^ (1u32.wrapping_shl(32u32.wrapping_sub(j)).wrapping_sub(1));
                }

                dest &= 0x01FF_FFFF;
                dest |= 0u32.wrapping_sub(dest & 0x0100_0000);
                ptr::write_unaligned(
                    buf.wrapping_add(i.wrapping_add(1)) as *mut u32,
                    dest.to_le(),
                );
                i = i.wrapping_add(4);
            } else {
                prev_mask = (prev_mask << 1) | 1;
            }
            i = i.wrapping_add(1);
        }

        prev_pos = i.wrapping_sub(prev_pos);
        (*s).x86_prev_mask = if prev_pos > 3 {
            0
        } else {
            prev_mask.wrapping_shl(prev_pos.wrapping_sub(1) as u32)
        };
        i
    }
}

/// PowerPC (big endian) BCJ filter.
unsafe fn bcj_powerpc(s: *mut XzDecBcj, buf: *mut u8, mut size: usize) -> usize {
    unsafe {
        let mut i: usize = 0;
        size &= !3usize;

        while i < size {
            let mut instr = u32::from_be(ptr::read_unaligned(
                buf.wrapping_add(i) as *const u32,
            ));
            if (instr & 0xFC00_0003) == 0x4800_0001 {
                instr &= 0x03FF_FFFC;
                instr = instr.wrapping_sub((*s).pos.wrapping_add(i as u32));
                instr &= 0x03FF_FFFC;
                instr |= 0x4800_0001;
                ptr::write_unaligned(buf.wrapping_add(i) as *mut u32, instr.to_be());
            }
            i = i.wrapping_add(4);
        }

        i
    }
}

/// ARM (little endian) BCJ filter.
unsafe fn bcj_arm(s: *mut XzDecBcj, buf: *mut u8, mut size: usize) -> usize {
    unsafe {
        let mut i: usize = 0;
        size &= !3usize;

        while i < size {
            if *buf.wrapping_add(i.wrapping_add(3)) == 0xEB {
                let mut addr: u32 = u32::from(*buf.wrapping_add(i))
                    | (u32::from(*buf.wrapping_add(i.wrapping_add(1))) << 8)
                    | (u32::from(*buf.wrapping_add(i.wrapping_add(2))) << 16);
                addr <<= 2;
                addr = addr.wrapping_sub((*s).pos.wrapping_add(i as u32).wrapping_add(8));
                addr >>= 2;
                *buf.wrapping_add(i) = addr as u8;
                *buf.wrapping_add(i.wrapping_add(1)) = (addr >> 8) as u8;
                *buf.wrapping_add(i.wrapping_add(2)) = (addr >> 16) as u8;
            }
            i = i.wrapping_add(4);
        }

        i
    }
}

/// ARM-Thumb (little endian) BCJ filter.
unsafe fn bcj_armthumb(s: *mut XzDecBcj, buf: *mut u8, mut size: usize) -> usize {
    unsafe {
        let mut i: usize = 0;

        if size < 4 {
            return 0;
        }

        size = size.wrapping_sub(4);

        while i <= size {
            if (*buf.wrapping_add(i.wrapping_add(1)) & 0xF8) == 0xF0
                && (*buf.wrapping_add(i.wrapping_add(3)) & 0xF8) == 0xF8
            {
                let mut addr: u32 = ((u32::from(*buf.wrapping_add(i.wrapping_add(1))) & 0x07) << 19)
                    | (u32::from(*buf.wrapping_add(i)) << 11)
                    | ((u32::from(*buf.wrapping_add(i.wrapping_add(3))) & 0x07) << 8)
                    | u32::from(*buf.wrapping_add(i.wrapping_add(2)));
                addr <<= 1;
                addr = addr.wrapping_sub((*s).pos.wrapping_add(i as u32).wrapping_add(4));
                addr >>= 1;
                *buf.wrapping_add(i.wrapping_add(1)) = (0xF0 | ((addr >> 19) & 0x07)) as u8;
                *buf.wrapping_add(i) = (addr >> 11) as u8;
                *buf.wrapping_add(i.wrapping_add(3)) = (0xF8 | ((addr >> 8) & 0x07)) as u8;
                *buf.wrapping_add(i.wrapping_add(2)) = addr as u8;
                i = i.wrapping_add(2);
            }
            i = i.wrapping_add(2);
        }

        i
    }
}

/// SPARC BCJ filter.
unsafe fn bcj_sparc(s: *mut XzDecBcj, buf: *mut u8, mut size: usize) -> usize {
    unsafe {
        let mut i: usize = 0;
        size &= !3usize;

        while i < size {
            let mut instr = u32::from_be(ptr::read_unaligned(
                buf.wrapping_add(i) as *const u32,
            ));
            if (instr >> 22) == 0x100 || (instr >> 22) == 0x1FF {
                instr <<= 2;
                instr = instr.wrapping_sub((*s).pos.wrapping_add(i as u32));
                instr >>= 2;
                instr = (0x4000_0000u32.wrapping_sub(instr & 0x40_0000))
                    | 0x4000_0000
                    | (instr & 0x3F_FFFF);
                ptr::write_unaligned(buf.wrapping_add(i) as *mut u32, instr.to_be());
            }
            i = i.wrapping_add(4);
        }

        i
    }
}

/// ARM64 (AArch64) BCJ filter.
unsafe fn bcj_arm64(s: *mut XzDecBcj, buf: *mut u8, mut size: usize) -> usize {
    unsafe {
        let mut i: usize = 0;
        size &= !3usize;

        while i < size {
            let mut instr = u32::from_le(ptr::read_unaligned(
                buf.wrapping_add(i) as *const u32,
            ));

            if (instr >> 26) == 0x25 {
                // BL instruction
                let addr = instr.wrapping_sub(((*s).pos.wrapping_add(i as u32)) >> 2);
                instr = 0x9400_0000 | (addr & 0x03FF_FFFF);
                ptr::write_unaligned(buf.wrapping_add(i) as *mut u32, instr.to_le());
            } else if (instr & 0x9F00_0000) == 0x9000_0000 {
                // ADRP instruction
                let mut addr =
                    ((instr >> 29) & 3) | ((instr >> 3) & 0x1F_FFFC);

                // Only convert values in the range +/-512 MiB.
                if addr.wrapping_add(0x02_0000) & 0x1C_0000 != 0 {
                    i = i.wrapping_add(4);
                    continue;
                }

                addr = addr.wrapping_sub(((*s).pos.wrapping_add(i as u32)) >> 12);

                instr &= 0x9000_001F;
                instr |= (addr & 3) << 29;
                instr |= (addr & 0x03_FFFC) << 3;
                instr |= 0u32.wrapping_sub(addr & 0x02_0000) & 0xE0_0000;

                ptr::write_unaligned(buf.wrapping_add(i) as *mut u32, instr.to_le());
            }
            i = i.wrapping_add(4);
        }

        i
    }
}

/// RISC-V BCJ filter.
unsafe fn bcj_riscv(s: *mut XzDecBcj, buf: *mut u8, mut size: usize) -> usize {
    unsafe {
        let mut i: usize = 0;

        if size < 8 {
            return 0;
        }

        size = size.wrapping_sub(8);

        while i <= size {
            let mut instr: u32 = u32::from(*buf.wrapping_add(i));

            if instr == 0xEF {
                // JAL
                let b1: u32 = u32::from(*buf.wrapping_add(i.wrapping_add(1)));
                if (b1 & 0x0D) != 0 {
                    i = i.wrapping_add(2);
                    continue;
                }

                let b2: u32 = u32::from(*buf.wrapping_add(i.wrapping_add(2)));
                let b3: u32 = u32::from(*buf.wrapping_add(i.wrapping_add(3)));

                let mut addr: u32 = ((b1 & 0xF0) << 13) | (b2 << 9) | (b3 << 1);
                addr = addr.wrapping_sub((*s).pos.wrapping_add(i as u32));

                *buf.wrapping_add(i.wrapping_add(1)) =
                    ((b1 & 0x0F) | ((addr >> 8) & 0xF0)) as u8;

                *buf.wrapping_add(i.wrapping_add(2)) = (((addr >> 16) & 0x0F)
                    | ((addr >> 7) & 0x10)
                    | ((addr << 4) & 0xE0))
                    as u8;

                *buf.wrapping_add(i.wrapping_add(3)) =
                    (((addr >> 4) & 0x7F) | ((addr >> 13) & 0x80)) as u8;

                i = i.wrapping_add(4).wrapping_sub(2);
            } else if (instr & 0x7F) == 0x17 {
                // AUIPC
                instr |= u32::from(*buf.wrapping_add(i.wrapping_add(1))) << 8;
                instr |= u32::from(*buf.wrapping_add(i.wrapping_add(2))) << 16;
                instr |= u32::from(*buf.wrapping_add(i.wrapping_add(3))) << 24;

                let mut instr2: u32;
                if instr & 0xE80 != 0 {
                    // AUIPC's rd doesn't equal x0 or x2.
                    instr2 = u32::from_le(ptr::read_unaligned(
                        buf.wrapping_add(i.wrapping_add(4)) as *const u32,
                    ));

                    if ((instr << 8) ^ instr2.wrapping_sub(3)) & 0xF8003 != 0 {
                        // C: i += 6 - 2 followed by the for-loop increment i += 2.
                        i = i.wrapping_add(6);
                        continue;
                    }

                    let addr: u32 =
                        (instr & 0xFFFF_F000).wrapping_add(instr2 >> 20);

                    instr = 0x17 | (2 << 7) | (instr2 << 12);
                    instr2 = addr;

                    ptr::write_unaligned(buf.wrapping_add(i) as *mut u32, instr.to_le());
                    ptr::write_unaligned(
                        buf.wrapping_add(i.wrapping_add(4)) as *mut u32,
                        instr2.to_le(),
                    );
                } else {
                    // AUIPC's rd equals x0 or x2.
                    let instr2_rs1: u32 = instr >> 27;

                    if (instr.wrapping_sub(0x3117) << 18) >= (instr2_rs1 & 0x1D) {
                        // C: i += 4 - 2 followed by the for-loop increment i += 2.
                        i = i.wrapping_add(4);
                        continue;
                    }

                    let mut addr: u32 = u32::from_be(ptr::read_unaligned(
                        buf.wrapping_add(i.wrapping_add(4)) as *const u32,
                    ));
                    addr = addr.wrapping_sub((*s).pos.wrapping_add(i as u32));

                    instr2 = (instr >> 12) | (addr << 20);

                    instr = 0x17
                        | (instr2_rs1 << 7)
                        | (addr.wrapping_add(0x800) & 0xFFFF_F000);

                    ptr::write_unaligned(buf.wrapping_add(i) as *mut u32, instr.to_le());
                    ptr::write_unaligned(
                        buf.wrapping_add(i.wrapping_add(4)) as *mut u32,
                        instr2.to_le(),
                    );
                }

                i = i.wrapping_add(8).wrapping_sub(2);
            }
            i = i.wrapping_add(2);
        }

        i
    }
}

/// Apply the selected BCJ filter, updating `*pos` and `s->pos` by the filtered amount.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn bcj_apply(s: *mut XzDecBcj, buf: *mut u8, pos: *mut usize, mut size: usize) {
    unsafe {
        let filtered: usize;

        let buf = buf.wrapping_add(*pos);
        size = size.wrapping_sub(*pos);

        match (*s).type_ {
            BCJ_X86 => {
                filtered = bcj_x86(s, buf, size);
            }
            BCJ_POWERPC => {
                filtered = bcj_powerpc(s, buf, size);
            }
            BCJ_ARM => {
                filtered = bcj_arm(s, buf, size);
            }
            BCJ_ARMTHUMB => {
                filtered = bcj_armthumb(s, buf, size);
            }
            BCJ_SPARC => {
                filtered = bcj_sparc(s, buf, size);
            }
            BCJ_ARM64 => {
                filtered = bcj_arm64(s, buf, size);
            }
            BCJ_RISCV => {
                filtered = bcj_riscv(s, buf, size);
            }
            _ => {
                // Never reached but silence compiler warnings.
                filtered = 0;
            }
        }

        *pos = (*pos).wrapping_add(filtered);
        (*s).pos = (*s).pos.wrapping_add(filtered as u32);
    }
}

/// Flush pending filtered data from temp to the output buffer; compact temp.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn bcj_flush(s: *mut XzDecBcj, b: *mut XzBuf) {
    unsafe {
        let avail = (*b).out_size.wrapping_sub((*b).out_pos);
        let copy_size = if (*s).temp_filtered < avail {
            (*s).temp_filtered
        } else {
            avail
        };

        ptr::copy_nonoverlapping(
            (*s).temp_buf.as_ptr(),
            (*b).out.wrapping_add((*b).out_pos),
            copy_size,
        );
        (*b).out_pos = (*b).out_pos.wrapping_add(copy_size);

        (*s).temp_filtered = (*s).temp_filtered.wrapping_sub(copy_size);
        (*s).temp_size = (*s).temp_size.wrapping_sub(copy_size);
        memmove(
            (*s).temp_buf.as_mut_ptr() as *mut c_void,
            (*s).temp_buf.as_ptr().wrapping_add(copy_size) as *const c_void,
            (*s).temp_size,
        );
    }
}

/// Decode raw BCJ + LZMA2 stream.
#[no_mangle]
pub unsafe extern "C" fn xz_dec_bcj_run(
    s: *mut XzDecBcj,
    lzma2: *mut c_void,
    b: *mut XzBuf,
) -> u32 {
    unsafe {
        let mut out_start: usize;

        /*
         * Flush pending already filtered data to the output buffer. Return
         * immediately if we couldn't flush everything, or if the next
         * filter in the chain had already returned XZ_STREAM_END.
         */
        if (*s).temp_filtered > 0 {
            bcj_flush(s, b);
            if (*s).temp_filtered > 0 {
                return XZ_OK;
            }

            if (*s).ret == XZ_STREAM_END {
                return XZ_STREAM_END;
            }
        }

        /*
         * If we have more output space than what is currently pending in
         * temp, copy the unfiltered data from temp to the output buffer
         * and try to fill the output buffer by decoding more data from the
         * next filter in the chain. Apply the BCJ filter on the new data
         * in the output buffer. If everything cannot be filtered, copy it
         * to temp and rewind the output buffer position accordingly.
         */
        if (*s).temp_size < (*b).out_size.wrapping_sub((*b).out_pos) || (*s).temp_size == 0 {
            out_start = (*b).out_pos;
            ptr::copy_nonoverlapping(
                (*s).temp_buf.as_ptr(),
                (*b).out.wrapping_add((*b).out_pos),
                (*s).temp_size,
            );
            (*b).out_pos = (*b).out_pos.wrapping_add((*s).temp_size);

            (*s).ret = xz_dec_lzma2_run(lzma2, b);
            if (*s).ret != XZ_STREAM_END && ((*s).ret != XZ_OK || (*s).single_call) {
                return (*s).ret;
            }

            bcj_apply(s, (*b).out, &mut out_start, (*b).out_pos);

            /*
             * As an exception, if the next filter returned XZ_STREAM_END,
             * we can do that too, since the last few bytes that remain
             * unfiltered are meant to remain unfiltered.
             */
            if (*s).ret == XZ_STREAM_END {
                return XZ_STREAM_END;
            }

            (*s).temp_size = (*b).out_pos.wrapping_sub(out_start);
            (*b).out_pos = (*b).out_pos.wrapping_sub((*s).temp_size);
            ptr::copy_nonoverlapping(
                (*b).out.wrapping_add((*b).out_pos),
                (*s).temp_buf.as_mut_ptr(),
                (*s).temp_size,
            );

            /*
             * If there wasn't enough input to the next filter to fill
             * the output buffer with unfiltered data, there's no point
             * to try decoding more data to temp.
             */
            if (*b).out_pos.wrapping_add((*s).temp_size) < (*b).out_size {
                return XZ_OK;
            }
        }

        /*
         * We have unfiltered data in temp. If the output buffer isn't full
         * yet, try to fill the temp buffer by decoding more data from the
         * next filter. Apply the BCJ filter on temp. Then we hopefully can
         * fill the actual output buffer by copying filtered data from temp.
         */
        if (*b).out_pos < (*b).out_size {
            // Make b->out{,_pos,_size} temporarily point to s->temp.
            (*s).out = (*b).out;
            (*s).out_pos = (*b).out_pos;
            (*s).out_size = (*b).out_size;
            (*b).out = (*s).temp_buf.as_mut_ptr();
            (*b).out_pos = (*s).temp_size;
            (*b).out_size = 16; // sizeof(s->temp.buf)

            (*s).ret = xz_dec_lzma2_run(lzma2, b);

            (*s).temp_size = (*b).out_pos;
            (*b).out = (*s).out;
            (*b).out_pos = (*s).out_pos;
            (*b).out_size = (*s).out_size;

            if (*s).ret != XZ_OK && (*s).ret != XZ_STREAM_END {
                return (*s).ret;
            }

            let filtered_ptr: *mut usize = &mut (*s).temp_filtered;
            bcj_apply(s, (*s).temp_buf.as_mut_ptr(), filtered_ptr, (*s).temp_size);

            /*
             * If the next filter returned XZ_STREAM_END, we mark that
             * everything is filtered, since the last unfiltered bytes
             * of the stream are meant to be left as is.
             */
            if (*s).ret == XZ_STREAM_END {
                (*s).temp_filtered = (*s).temp_size;
            }

            bcj_flush(s, b);
            if (*s).temp_filtered > 0 {
                return XZ_OK;
            }
        }

        (*s).ret
    }
}

/// Allocate memory for BCJ decoders.
#[no_mangle]
pub unsafe extern "C" fn xz_dec_bcj_create(single_call: bool) -> *mut XzDecBcj {
    unsafe {
        // kmalloc(0x50, GFP_KERNEL): compile-time size-class dispatch, object-verified
        // composition — cache pointer at effective kmalloc_caches+0x8 (index 1),
        // flags 0xcc0, size 0x50.
        let base = &kmalloc_caches as *const c_void as *const u8;
        let cache = ptr::read_unaligned(base.add(0x8) as *const *const c_void);
        let s = __kmalloc_cache_noprof(cache, 0xcc0, 0x50) as *mut XzDecBcj;
        if !s.is_null() {
            (*s).single_call = single_call;
        }
        s
    }
}

/// Decode the Filter ID of a BCJ filter and reset the decoder state.
#[no_mangle]
pub unsafe extern "C" fn xz_dec_bcj_reset(s: *mut XzDecBcj, id: u8) -> u32 {
    unsafe {
        match u32::from(id) {
            BCJ_X86 | BCJ_POWERPC | BCJ_ARM | BCJ_ARMTHUMB | BCJ_SPARC | BCJ_ARM64 | BCJ_RISCV => {}
            _ => {
                // Unsupported Filter ID
                return XZ_OPTIONS_ERROR;
            }
        }

        (*s).type_ = u32::from(id);
        (*s).ret = XZ_OK;
        (*s).pos = 0;
        (*s).x86_prev_mask = 0;
        (*s).temp_filtered = 0;
        (*s).temp_size = 0;

        XZ_OK
    }
}
