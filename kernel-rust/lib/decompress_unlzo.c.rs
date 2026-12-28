// SPDX-License-Identifier: GPL-2.0-or-later
//! Object-verified transcription of Linux 7.3.7 `lib/decompress_unlzo.c`.
//!
//! LZO decompressor (lzop format) for the kernel decompressor family.
//! Non-PREBOOT build: parse_header/unlzo are global T symbols in .init.text;
//! malloc/free map to __kmalloc_large_noprof/kfree through decompress-mm.

#![allow(dead_code)]
#![allow(non_snake_case)]

use core::ffi::c_void;

extern "C" {
    fn lzo1x_decompress_safe(src: *const u8, src_len: usize, dst: *mut u8, dst_len: *mut usize) -> i32;
    fn __kmalloc_large_noprof(size: usize, flags: u32) -> *mut c_void;
    fn kfree(ptr: *const c_void);
}

const LZO_BLOCK_SIZE: usize = 256 * 1024;
const HEADER_HAS_FILTER: u32 = 0x00000800;
const HEADER_SIZE_MIN: i64 = 9 + 7 + 4 + 8 + 1 + 4;
const HEADER_SIZE_MAX: usize = 9 + 7 + 1 + 8 + 8 + 4 + 1 + 255 + 4;
const LZO_E_OK: i32 = 0;

#[used]
#[link_section = ".rodata"]
#[no_mangle]
#[export_name = "lzop_magic"]
static LZOP_MAGIC: [u8; 9] = [0x89, 0x4c, 0x5a, 0x4f, 0x00, 0x0d, 0x0a, 0x1a, 0x0a];

// lzo1x_worst_compress(x) = x + x/16 + 64 + 3 — inline composition, object-verified
#[inline]
fn lzo1x_worst_compress(x: usize) -> usize {
    x + x / 16 + 64 + 3
}

#[inline]
unsafe fn get_unaligned_be16(p: *const u8) -> u16 {
    u16::from_be(unsafe { core::ptr::read_unaligned(p as *const u16) })
}

#[inline]
unsafe fn get_unaligned_be32(p: *const u8) -> u32 {
    u32::from_be(unsafe { core::ptr::read_unaligned(p as *const u32) })
}

// decompress-mm malloc: __kmalloc_large_noprof wrapper — object-verified arity/flags
unsafe fn dmalloc(size: usize) -> *mut u8 {
    unsafe { __kmalloc_large_noprof(size, 0x40c0) as *mut u8 }
}

/// parse_header — global T symbol per pristine object.
/// Returns 1 and sets *skip on valid lzop header, 0 otherwise.
#[no_mangle]
#[link_section = ".init.text"]
pub unsafe extern "C" fn parse_header(input: *mut u8, skip: *mut i64, in_len: i64) -> i64 {
    unsafe {
        let mut parse = input;
        let end = input.offset(in_len as isize);

        if in_len < HEADER_SIZE_MIN {
            return 0;
        }

        for l in 0..9 {
            let c = *parse;
            parse = parse.add(1);
            if c != LZOP_MAGIC[l] {
                return 0;
            }
        }

        let version = get_unaligned_be16(parse);
        parse = parse.add(7);
        if version >= 0x0940 {
            parse = parse.add(1);
        }
        if get_unaligned_be32(parse) & HEADER_HAS_FILTER != 0 {
            parse = parse.add(8);
        } else {
            parse = parse.add(4);
        }

        if end.offset_from(parse) < 8 + 1 + 4isize {
            return 0;
        }

        parse = parse.add(8);
        if version >= 0x0940 {
            parse = parse.add(4);
        }

        let l = *parse as i64;
        parse = parse.add(1);
        if end.offset_from(parse) < l as isize + 4 {
            return 0;
        }
        parse = parse.offset(l as isize + 4);

        *skip = parse.offset_from(input) as i64;
        1
    }
}

/// unlzo — the decompressor entry. Exact control-flow transcription.
#[no_mangle]
#[link_section = ".init.text"]
pub unsafe extern "C" fn unlzo(
    input: *mut u8,
    mut in_len: i64,
    fill: Option<unsafe extern "C" fn(*mut c_void, usize) -> i64>,
    flush: Option<unsafe extern "C" fn(*mut c_void, usize) -> i64>,
    output: *mut u8,
    posp: *mut i64,
    error: Option<unsafe extern "C" fn(*mut u8)>,
) -> i32 {
    unsafe {
        let mut skip: i64 = 0;
        let mut ret: i32 = -1;
        let mut out_buf: *mut u8;
        let mut in_buf: *mut u8;
        let in_buf_save: *mut u8;

        macro_rules! err {
            ($s:expr) => {
                if let Some(e) = error {
                    e($s.as_ptr() as *mut u8)
                }
            };
        }

        // 'exit_1 / 'exit_2 / 'exit emulation with labeled blocks
        'outer: {
            if !output.is_null() {
                out_buf = output;
            } else if flush.is_none() {
                err!(c"NULL output pointer and no flush function provided");
                break 'outer;
            } else {
                out_buf = dmalloc(LZO_BLOCK_SIZE);
                if out_buf.is_null() {
                    err!(c"Could not allocate output buffer");
                    break 'outer;
                }
            }

            // exit_1 scope: out_buf may need free
            let free_out = output.is_null();
            'l1: {
                if !input.is_null() && fill.is_some() {
                    err!(c"Both input pointer and fill function provided, don't know what to do");
                    break 'l1;
                } else if !input.is_null() {
                    in_buf = input;
                } else if fill.is_none() {
                    err!(c"NULL input pointer and missing fill function");
                    break 'l1;
                } else {
                    in_buf = dmalloc(lzo1x_worst_compress(LZO_BLOCK_SIZE));
                    if in_buf.is_null() {
                        err!(c"Could not allocate input buffer");
                        break 'l1;
                    }
                }
                let free_in = input.is_null();
                in_buf_save = in_buf;

                if !posp.is_null() {
                    *posp = 0;
                }

                if let Some(f) = fill {
                    in_buf = in_buf.add(HEADER_SIZE_MAX);
                    in_len = f(in_buf as *mut c_void, HEADER_SIZE_MAX);
                }

                if parse_header(in_buf, &mut skip, in_len) == 0 {
                    err!(c"invalid header");
                    // exit_2
                    if free_in { kfree(in_buf_save as *const c_void); }
                    break 'l1;
                }
                in_buf = in_buf.offset(skip as isize);
                in_len = in_len.wrapping_sub(skip);

                if fill.is_some() {
                    core::ptr::copy_nonoverlapping(in_buf, in_buf_save, in_len as usize);
                    in_buf = in_buf_save;
                }

                if !posp.is_null() {
                    *posp = skip;
                }

                let mut ok = false;
                'blk: loop {
                    if let Some(f) = fill {
                        if in_len < 4 {
                            skip = f(in_buf.offset(in_len as isize) as *mut c_void, 4i64.wrapping_sub(in_len) as usize);
                            if skip > 0 {
                                in_len = in_len.wrapping_add(skip);
                            }
                        }
                    }
                    if in_len < 4 {
                        err!(c"file corrupted");
                        break 'blk;
                    }
                    let dst_len = get_unaligned_be32(in_buf);
                    in_buf = in_buf.add(4);
                    in_len = in_len.wrapping_sub(4);

                    if dst_len == 0 {
                        if !posp.is_null() {
                            *posp = (*posp).wrapping_add(4);
                        }
                        ok = true;
                        break 'blk;
                    }

                    if dst_len as usize > LZO_BLOCK_SIZE {
                        err!(c"dest len longer than block size");
                        break 'blk;
                    }

                    if let Some(f) = fill {
                        if in_len < 8 {
                            skip = f(in_buf.offset(in_len as isize) as *mut c_void, 8i64.wrapping_sub(in_len) as usize);
                            if skip > 0 {
                                in_len = in_len.wrapping_add(skip);
                            }
                        }
                    }
                    if in_len < 8 {
                        err!(c"file corrupted");
                        break 'blk;
                    }
                    let src_len = get_unaligned_be32(in_buf);
                    in_buf = in_buf.add(8);
                    in_len = in_len.wrapping_sub(8);

                    if src_len == 0 || src_len > dst_len {
                        err!(c"file corrupted");
                        break 'blk;
                    }

                    if let Some(f) = fill {
                        if (in_len as u32) < src_len {
                            skip = f(in_buf.offset(in_len as isize) as *mut c_void, (src_len as i64).wrapping_sub(in_len) as usize);
                            if skip > 0 {
                                in_len = in_len.wrapping_add(skip);
                            }
                        }
                    }
                    if (in_len as u32) < src_len {
                        err!(c"file corrupted");
                        break 'blk;
                    }
                    let mut tmp: usize = dst_len as usize;

                    if dst_len == src_len {
                        core::ptr::copy_nonoverlapping(in_buf, out_buf, src_len as usize);
                    } else {
                        let r = lzo1x_decompress_safe(in_buf, src_len as usize, out_buf, &mut tmp);
                        if r != LZO_E_OK || dst_len as usize != tmp {
                            err!(c"Compressed data violation");
                            break 'blk;
                        }
                    }

                    if let Some(fl) = flush {
                        if fl(out_buf as *mut c_void, dst_len as usize) != dst_len as i64 {
                            break 'blk;
                        }
                    }
                    if !output.is_null() {
                        out_buf = out_buf.add(dst_len as usize);
                    }
                    if !posp.is_null() {
                        *posp = (*posp).wrapping_add(src_len as i64 + 12);
                    }

                    in_buf = in_buf.add(src_len as usize);
                    in_len = in_len.wrapping_sub(src_len as i64);
                    if fill.is_some() {
                        if in_len > 0 {
                            let mut i: i64 = 0;
                            while i < in_len {
                                *in_buf_save.offset(i as isize) = *in_buf.offset(i as isize);
                                i = i.wrapping_add(1);
                            }
                        }
                        in_buf = in_buf_save;
                    }
                }

                if ok {
                    ret = 0;
                }
                // exit_2
                if free_in {
                    kfree(in_buf_save as *const c_void);
                }
            }
            // exit_1
            if free_out {
                kfree(out_buf as *const c_void);
            }
        }
        ret
    }
}
