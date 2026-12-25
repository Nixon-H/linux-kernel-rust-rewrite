// SPDX-License-Identifier: GPL-2.0-only
//! Object-verified transcription of Linux 7.3.7 `lib/decompress_unlz4.c`
//! (batch F), initramfs variant: STATIC/PREBOOT undefined, so `unlz4` is the
//! only surviving function (in `.init.text`) and LZ4_decompress_safe is the
//! extern decoder entry.
//!
//! Object-verified compositions:
//! - large_malloc/large_free are vmalloc_noprof/vfree exactly;
//! - LZ4_DEFAULT_UNCOMPRESSED_CHUNK_SIZE == 0x800000;
//! - LZ4_compressBound(0x800000) folds to the constant 0x808090;
//! - ARCHIVE_MAGICNUMBER == 0x184c2102; get_unaligned_le32 is a plain
//!   unaligned u32 load on x86;
//! - chunk bookkeeping compares are the upstream unsigned (size_t) compares;
//! - LZ4_decompress_safe(inp, outp, chunksize, 0x800000), dest_len = ret
//!   sign-extended.

use kernel::ffi::{c_int, c_long, c_ulong, c_void};

const LZ4_DEFAULT_UNCOMPRESSED_CHUNK_SIZE: usize = 8 << 20;
const ARCHIVE_MAGICNUMBER: u32 = 0x184C2102;
/// LZ4_compressBound(0x800000) — compile-time folded, object-verified.
const COMPRESSBOUND_DEFAULT: usize = 0x808090;

type FillFn = unsafe extern "C" fn(*mut c_void, c_ulong) -> c_long;
type FlushFn = unsafe extern "C" fn(*mut c_void, c_ulong) -> c_long;
type ErrorFn = unsafe extern "C" fn(*mut core::ffi::c_char);

unsafe extern "C" {
    fn LZ4_decompress_safe(
        source: *const u8,
        dest: *mut u8,
        compressed_size: c_int,
        max_decompressed_size: c_int,
    ) -> c_int;
    fn vmalloc_noprof(size: c_ulong) -> *mut c_void;
    fn vfree(addr: *const c_void);
}

// Error strings in exact pristine `.rodata.str1.1` order/offsets:
//   null-output@0, output-alloc@0x33, both-input@0x54, null-input@0x83,
//   input-alloc@0xb0, data-corrupted@0xd0, invalid-header@0xdf,
//   chunk-length@0xee, decoding-failed@0x114 (total 0x124).
core::arch::global_asm!(
    ".section \".rodata.str1.1\", \"aMS\", @progbits, 1",
    "lz4str_nullout:",
    ".asciz \"NULL output pointer and no flush function provided\"",
    "lz4str_outalloc:",
    ".asciz \"Could not allocate output buffer\"",
    "lz4str_bothinput:",
    ".asciz \"Both input pointer and fill function provided,\"",
    "lz4str_nullinput:",
    ".asciz \"NULL input pointer and missing fill function\"",
    "lz4str_inalloc:",
    ".asciz \"Could not allocate input buffer\"",
    "lz4str_datacorrupt:",
    ".asciz \"data corrupted\"",
    "lz4str_badheader:",
    ".asciz \"invalid header\"",
    "lz4str_chunklen:",
    ".asciz \"chunk length is longer than allocated\"",
    "lz4str_decoding:",
    ".asciz \"Decoding failed\"",
    ".previous",
);

unsafe extern "C" {
    static lz4str_nullout: core::ffi::c_char;
    static lz4str_outalloc: core::ffi::c_char;
    static lz4str_bothinput: core::ffi::c_char;
    static lz4str_nullinput: core::ffi::c_char;
    static lz4str_inalloc: core::ffi::c_char;
    static lz4str_datacorrupt: core::ffi::c_char;
    static lz4str_badheader: core::ffi::c_char;
    static lz4str_chunklen: core::ffi::c_char;
    static lz4str_decoding: core::ffi::c_char;
}

/// `get_unaligned_le32` — the x86 plain unaligned little-endian u32 load.
#[inline(always)]
unsafe fn get_unaligned_le32(p: *const u8) -> u32 {
    // SAFETY: caller guarantees 4 readable bytes at p, exactly as upstream.
    u32::from_le(unsafe { (p as *const u32).read_unaligned() })
}

/// Exact upstream `unlz4` semantics.
///
/// # Safety
///
/// Caller upholds the upstream decompressor contract: valid fill/flush
/// callbacks and buffers, non-null error callback, exactly as the C.
#[no_mangle]
#[link_section = ".init.text"]
pub unsafe extern "C" fn unlz4(
    input: *mut u8,
    in_len: c_long,
    fill: Option<FillFn>,
    flush: Option<FlushFn>,
    output: *mut u8,
    posp: *mut c_long,
    error: ErrorFn,
) -> c_int {
    // SAFETY: the caller upholds the upstream contracts; allocations use the
    // exact upstream vmalloc chain, every dereference mirrors the C control
    // flow, and the goto-cleanup cascade is reproduced by the nested labeled
    // blocks (each break lands exactly on the matching upstream free point).
    unsafe {
        let mut ret: c_int = -1;
        // upstream `size_t chunksize = 0` — the initializer is a dead store in
        // both C and Rust; declared uninitialized here (assigned before every
        // read) to keep the transcription warning-free.
        let mut chunksize: usize;
        let uncomp_chunksize: usize = LZ4_DEFAULT_UNCOMPRESSED_CHUNK_SIZE;
        let mut inp: *mut u8;
        let inp_start: *mut u8;
        let mut outp: *mut u8;
        let mut size: c_long = in_len;
        let mut dest_len: usize;

        'exit0: {
            if !output.is_null() {
                outp = output;
            } else if flush.is_none() {
                error(&raw const lz4str_nullout as *mut core::ffi::c_char);
                break 'exit0;
            } else {
                outp = vmalloc_noprof(uncomp_chunksize as c_ulong) as *mut u8;
                if outp.is_null() {
                    error(&raw const lz4str_outalloc as *mut core::ffi::c_char);
                    break 'exit0;
                }
            }

            'exit1: {
                if !input.is_null() && fill.is_some() {
                    error(&raw const lz4str_bothinput as *mut core::ffi::c_char);
                    break 'exit1;
                } else if !input.is_null() {
                    inp = input;
                } else if fill.is_none() {
                    error(&raw const lz4str_nullinput as *mut core::ffi::c_char);
                    break 'exit1;
                } else {
                    inp = vmalloc_noprof(COMPRESSBOUND_DEFAULT as c_ulong) as *mut u8;
                    if inp.is_null() {
                        error(&raw const lz4str_inalloc as *mut core::ffi::c_char);
                        break 'exit1;
                    }
                }
                inp_start = inp;

                'exit2: {
                    if !posp.is_null() {
                        *posp = 0;
                    }

                    if let Some(fill_fn) = fill {
                        size = fill_fn(inp as *mut c_void, 4);
                        if size < 4 {
                            error(&raw const lz4str_datacorrupt
                                as *mut core::ffi::c_char);
                            break 'exit2;
                        }
                    }

                    chunksize = get_unaligned_le32(inp) as usize;
                    if chunksize == ARCHIVE_MAGICNUMBER as usize {
                        if fill.is_none() {
                            inp = inp.add(4);
                            size = size.wrapping_sub(4);
                        }
                    } else {
                        error(&raw const lz4str_badheader as *mut core::ffi::c_char);
                        break 'exit2;
                    }

                    if !posp.is_null() {
                        *posp = (*posp).wrapping_add(4);
                    }

                    loop {
                        if let Some(fill_fn) = fill {
                            size = fill_fn(inp as *mut c_void, 4);
                            if size == 0 {
                                break;
                            }
                            if size < 4 {
                                error(&raw const lz4str_datacorrupt
                                    as *mut core::ffi::c_char);
                                break 'exit2;
                            }
                        } else if size < 4 {
                            /* empty or end-of-file */
                            break;
                        }

                        chunksize = get_unaligned_le32(inp) as usize;
                        if chunksize == ARCHIVE_MAGICNUMBER as usize {
                            if fill.is_none() {
                                inp = inp.add(4);
                                size = size.wrapping_sub(4);
                            }
                            if !posp.is_null() {
                                *posp = (*posp).wrapping_add(4);
                            }
                            continue;
                        }

                        if fill.is_none() && chunksize == 0 {
                            /* empty or end-of-file */
                            break;
                        }

                        if !posp.is_null() {
                            *posp = (*posp).wrapping_add(4);
                        }

                        if fill.is_none() {
                            inp = inp.add(4);
                            size = size.wrapping_sub(4);
                            if chunksize > size as usize {
                                error(&raw const lz4str_datacorrupt
                                    as *mut core::ffi::c_char);
                                break 'exit2;
                            }
                        } else {
                            if chunksize > COMPRESSBOUND_DEFAULT {
                                error(&raw const lz4str_chunklen
                                    as *mut core::ffi::c_char);
                                break 'exit2;
                            }
                            size = fill.unwrap_unchecked()(
                                inp as *mut c_void,
                                chunksize as c_ulong,
                            );
                            if (size as usize) < chunksize {
                                error(&raw const lz4str_datacorrupt
                                    as *mut core::ffi::c_char);
                                break 'exit2;
                            }
                        }

                        dest_len = uncomp_chunksize;

                        ret = LZ4_decompress_safe(
                            inp,
                            outp,
                            chunksize as c_int,
                            dest_len as c_int,
                        );
                        dest_len = ret as i64 as usize;
                        if ret < 0 {
                            error(&raw const lz4str_decoding
                                as *mut core::ffi::c_char);
                            break 'exit2;
                        }

                        ret = -1;
                        if let Some(flush_fn) = flush {
                            if flush_fn(outp as *mut c_void, dest_len as c_ulong)
                                != dest_len as c_long
                            {
                                break 'exit2;
                            }
                        }
                        if !output.is_null() {
                            outp = outp.add(dest_len);
                        }
                        if !posp.is_null() {
                            *posp = (*posp).wrapping_add(chunksize as c_long);
                        }

                        if fill.is_none() {
                            size = size.wrapping_sub(chunksize as c_long);

                            if size == 0 {
                                break;
                            } else if size < 0 {
                                error(&raw const lz4str_datacorrupt
                                    as *mut core::ffi::c_char);
                                break 'exit2;
                            }
                            inp = inp.add(chunksize);
                        }
                    }

                    /* exit_3: */
                    ret = 0;
                }
                if input.is_null() {
                    vfree(inp_start as *const c_void);
                }
            }
            if output.is_null() {
                vfree(outp as *const c_void);
            }
        }

        ret
    }
}
