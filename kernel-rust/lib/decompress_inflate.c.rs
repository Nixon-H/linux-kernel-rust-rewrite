// SPDX-License-Identifier: GPL-2.0
//! Object-verified transcription of Linux 7.3.7 `lib/decompress_inflate.c`
//! (batch F), initramfs variant: STATIC/PREBOOT undefined,
//! `CONFIG_ZLIB_DFLTCC` unset, so only `gunzip` and the local `nofill`
//! survive in the object (both in `.init.text`).
//!
//! Object-verified compositions:
//! - out_buf/zbuf constant-size allocations (0x8000/0x4000, both above the
//!   config's cache ceiling) compile to `__kmalloc_large_noprof(size, 0xcc0)`;
//! - sizeof(ZStream)==0x60 compiles through `kmalloc_caches[0][1]` +
//!   `__kmalloc_cache_noprof(cache, 0xcc0, 0x60)` exactly as pristine;
//! - the workspace allocation is a runtime-size `__kmalloc_noprof(sz, 0xcc0)`;
//! - inflate_state wsize @+0x2c / window @+0x38 zeroed through the workspace
//!   pointer when no flush callback is supplied;
//! - -MAX_WBITS == 0xfffffff1; Z_OK==0, Z_STREAM_END==1.

use kernel::bindings;
use kernel::ffi::{c_int, c_long, c_ulong, c_void};

const GZIP_IOBUF_SIZE: usize = 16 * 1024;
const MAX_WBITS: c_int = 15;
const Z_OK: c_int = 0;
const Z_STREAM_END: c_int = 1;

/// C-layout stream mirrored from `include/linux/zlib.h` (offsets object-
/// verified: next_in@0 avail_in@8 total_in@16 next_out@0x18 avail_out@0x20
/// total_out@0x28 msg@0x30 state@0x38 workspace@0x40, sizeof == 0x60).
#[repr(C)]
pub struct ZStream {
    next_in: *const u8,
    avail_in: u64,
    total_in: u64,
    next_out: *mut u8,
    avail_out: u64,
    total_out: u64,
    msg: *mut core::ffi::c_char,
    state: *mut c_void,
    workspace: *mut c_void,
    data_type: i32,
    adler: u64,
    reserved: u64,
}

unsafe extern "C" {
    fn zlib_inflate_workspacesize() -> c_int;
    fn zlib_inflateInit2(strm: *mut ZStream, window_bits: c_int) -> c_int;
    fn zlib_inflate(strm: *mut ZStream, flush: c_int) -> c_int;
    fn zlib_inflateEnd(strm: *mut ZStream) -> c_int;
}

type FillFn = unsafe extern "C" fn(*mut c_void, c_ulong) -> c_long;
type FlushFn = unsafe extern "C" fn(*mut c_void, c_ulong) -> c_long;
type ErrorFn = unsafe extern "C" fn(*mut core::ffi::c_char);

// Error strings in exact pristine `.rodata.str1.1` order/offsets:
//   output@0, input@0x2d, z_stream@0x59, workspace@0x81, notgzip@0xaa,
//   header@0xba, read@0xc7, write@0xd2, uncompression@0xde (total 0xf2).
core::arch::global_asm!(
    ".section \".rodata.str1.1\", \"aMS\", @progbits, 1",
    "gzstr_output:",
    ".asciz \"Out of memory while allocating output buffer\"",
    "gzstr_input:",
    ".asciz \"Out of memory while allocating input buffer\"",
    "gzstr_zstream:",
    ".asciz \"Out of memory while allocating z_stream\"",
    "gzstr_workspace:",
    ".asciz \"Out of memory while allocating workspace\"",
    "gzstr_notgzip:",
    ".asciz \"Not a gzip file\"",
    "gzstr_header:",
    ".asciz \"header error\"",
    "gzstr_read:",
    ".asciz \"read error\"",
    "gzstr_write:",
    ".asciz \"write error\"",
    "gzstr_uncompression:",
    ".asciz \"uncompression error\"",
    ".previous",
);

unsafe extern "C" {
    static gzstr_output: core::ffi::c_char;
    static gzstr_input: core::ffi::c_char;
    static gzstr_zstream: core::ffi::c_char;
    static gzstr_workspace: core::ffi::c_char;
    static gzstr_notgzip: core::ffi::c_char;
    static gzstr_header: core::ffi::c_char;
    static gzstr_read: core::ffi::c_char;
    static gzstr_write: core::ffi::c_char;
    static gzstr_uncompression: core::ffi::c_char;
}

/// Upstream `nofill` — the never-read fallback fill callback, returns -1.
#[link_section = ".init.text"]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn nofill(_buffer: *mut c_void, _len: c_ulong) -> c_long {
    -1
}

/// Exact upstream `gunzip` semantics (with `__gunzip` inlined, as pristine).
///
/// # Safety
///
/// Caller upholds the upstream decompressor contract: valid fill/flush
/// callbacks, buffers, and a non-null error callback exactly as the C.
#[no_mangle]
#[link_section = ".init.text"]
pub unsafe extern "C" fn gunzip(
    buf: *mut u8,
    mut len: c_long,
    fill: Option<FillFn>,
    flush: Option<FlushFn>,
    out_buf_arg: *mut u8,
    pos: *mut c_long,
    error: ErrorFn,
) -> c_int {
    // SAFETY: the caller upholds the upstream contracts; allocations use the
    // exact upstream kmalloc chain, every dereference mirrors the C control
    // flow, and the goto-cleanup cascade is reproduced by the nested labeled
    // blocks (each break lands exactly on the matching upstream free point).
    unsafe {
        let mut rc: c_int = -1;
        let mut out_len: c_long = 0;
        let mut out_buf: *mut u8 = out_buf_arg;

        'nomem1: {
            if flush.is_some() {
                out_len = 0x8000; /* 32 K */
                out_buf = bindings::__kmalloc_large_noprof(
                    0x8000,
                    bindings::GFP_KERNEL,
                ) as *mut u8;
            } else {
                /* no limit: ((size_t)~0) - (size_t)out_buf — the upstream
                   `if (!out_len)` check; gunzip always passes out_len 0. */
                if out_len == 0 {
                    out_len =
                        (usize::MAX).wrapping_sub(out_buf as usize) as c_long;
                }
            }
            if out_buf.is_null() {
                error(&raw const gzstr_output as *mut core::ffi::c_char);
                break 'nomem1;
            }

            'zbuf_cleanup: {
                let zbuf: *mut u8;
                if !buf.is_null() {
                    zbuf = buf;
                } else {
                    zbuf = bindings::__kmalloc_large_noprof(
                        GZIP_IOBUF_SIZE,
                        bindings::GFP_KERNEL,
                    ) as *mut u8;
                    len = 0;
                }
                if zbuf.is_null() {
                    error(&raw const gzstr_input as *mut core::ffi::c_char);
                    break 'zbuf_cleanup;
                }

                'strm_cleanup: {
                    /* kmalloc(sizeof(*strm)): constant size 96 (0x60),
                       GFP_KERNEL — the compile-time kmalloc_index(96) == 1
                       cache fast path exactly as pristine. */
                    let cache = bindings::kmalloc_caches[0][1];
                    let strm = bindings::__kmalloc_cache_noprof(
                        cache,
                        bindings::GFP_KERNEL,
                        core::mem::size_of::<ZStream>(),
                    ) as *mut ZStream;
                    if strm.is_null() {
                        error(&raw const gzstr_zstream as *mut core::ffi::c_char);
                        break 'strm_cleanup;
                    }

                    'ws_cleanup: {
                        (*strm).workspace = if flush.is_some() {
                            let sz = zlib_inflate_workspacesize();
                            bindings::__kmalloc_noprof(
                                sz as usize,
                                bindings::GFP_KERNEL,
                            )
                        } else {
                            bindings::__kmalloc_noprof(
                                0x2548, /* sizeof(struct inflate_state) — object-verified */
                                bindings::GFP_KERNEL,
                            )
                        };
                        if (*strm).workspace.is_null() {
                            error(&raw const gzstr_workspace
                                as *mut core::ffi::c_char);
                            break 'ws_cleanup;
                        }

                        'main: {
                            let fill_fn: FillFn = match fill {
                                Some(f) => f,
                                None => nofill,
                            };

                            if len == 0 {
                                len = fill_fn(
                                    zbuf as *mut c_void,
                                    GZIP_IOBUF_SIZE as c_ulong,
                                );
                            }

                            /* verify the gzip header */
                            if len < 10
                                || *zbuf != 0x1f
                                || *zbuf.add(1) != 0x8b
                                || *zbuf.add(2) != 0x08
                            {
                                if !pos.is_null() {
                                    *pos = 0;
                                }
                                error(&raw const gzstr_notgzip
                                    as *mut core::ffi::c_char);
                                break 'main;
                            }

                            /* skip over gzip header (10 bytes + asciz name) */
                            (*strm).next_in = zbuf.add(10);
                            (*strm).avail_in = len.wrapping_sub(10) as u64;
                            /* skip over asciz filename */
                            if *zbuf.add(3) & 0x8 != 0 {
                                loop {
                                    /*
                                     * If the filename doesn't fit into the
                                     * buffer, the file is very probably
                                     * corrupt. Don't try to read more data.
                                     */
                                    if (*strm).avail_in == 0 {
                                        error(&raw const gzstr_header
                                            as *mut core::ffi::c_char);
                                        break 'main;
                                    }
                                    (*strm).avail_in = (*strm).avail_in.wrapping_sub(1);
                                    let c = *(*strm).next_in;
                                    (*strm).next_in = (*strm).next_in.add(1);
                                    if c == 0 {
                                        break;
                                    }
                                }
                            }

                            (*strm).next_out = out_buf;
                            (*strm).avail_out = out_len as u64;

                            rc = zlib_inflateInit2(strm, -MAX_WBITS);

                            if flush.is_none() {
                                /* WS(strm)->inflate_state.wsize/window —
                                   offsets object-verified (+0x2c/+0x38). */
                                let ws = (*strm).workspace as *mut u8;
                                (ws.add(0x2c) as *mut u32).write(0);
                                (ws.add(0x38) as *mut usize).write(0);
                            }

                            while rc == Z_OK {
                                if (*strm).avail_in == 0 {
                                    /* TODO: handle case where both pos and
                                     * fill are set */
                                    len = fill_fn(
                                        zbuf as *mut c_void,
                                        GZIP_IOBUF_SIZE as c_ulong,
                                    );
                                    if len < 0 {
                                        rc = -1;
                                        error(&raw const gzstr_read
                                            as *mut core::ffi::c_char);
                                        break;
                                    }
                                    (*strm).next_in = zbuf;
                                    (*strm).avail_in = len as u64;
                                }
                                rc = zlib_inflate(strm, 0);

                                /* Write any data generated */
                                if flush.is_some()
                                    && (*strm).next_out > out_buf
                                {
                                    let l = ((*strm).next_out as usize)
                                        .wrapping_sub(out_buf as usize)
                                        as c_long;
                                    if l != flush.unwrap_unchecked()(
                                        out_buf as *mut c_void,
                                        l as c_ulong,
                                    ) {
                                        rc = -1;
                                        error(&raw const gzstr_write
                                            as *mut core::ffi::c_char);
                                        break;
                                    }
                                    (*strm).next_out = out_buf;
                                    (*strm).avail_out = out_len as u64;
                                }

                                /* after Z_FINISH, only Z_STREAM_END is
                                 * "we unpacked it all" */
                                if rc == Z_STREAM_END {
                                    rc = 0;
                                    break;
                                } else if rc != Z_OK {
                                    error(&raw const gzstr_uncompression
                                        as *mut core::ffi::c_char);
                                    rc = -1;
                                }
                            }

                            zlib_inflateEnd(strm);
                            if !pos.is_null() {
                                /* add + 8 to skip over trailer */
                                *pos = ((((*strm).next_in as usize)
                                    .wrapping_sub(zbuf as usize))
                                    as c_long)
                                    .wrapping_add(8);
                            }
                        }

                        bindings::kfree((*strm).workspace as *const c_void);
                    }
                    bindings::kfree(strm as *const c_void);
                }
                if buf.is_null() {
                    bindings::kfree(zbuf as *const c_void);
                }
            }
            if flush.is_some() {
                bindings::kfree(out_buf as *const c_void);
            }
        }

        rc /* returns Z_OK (0) if successful */
    }
}
