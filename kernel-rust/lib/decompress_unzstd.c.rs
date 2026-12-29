// SPDX-License-Identifier: GPL-2.0-or-later
//! Object-verified transcription of Linux 7.3.7 `lib/decompress_unzstd.c`.
//!
//! ZSTD decompressor wrapper. Consumes the zstd_* export family Rust-to-Rust
//! (zstd_decompress_module, batch 0245). large_malloc/free = vmalloc/vfree
//! composition object-verified from pristine undefineds.

#![allow(dead_code)]
#![allow(non_snake_case)]

use core::ffi::c_void;

extern "C" {
    fn zstd_is_error(code: usize) -> u32;
    fn zstd_get_error_code(code: usize) -> u32;
    fn zstd_dctx_workspace_bound() -> usize;
    fn zstd_init_dctx(workspace: *mut c_void, workspace_size: usize) -> *mut c_void;
    fn zstd_decompress_dctx(dctx: *mut c_void, dst: *mut c_void, dst_capacity: usize, src: *const c_void, src_size: usize) -> usize;
    fn zstd_dstream_workspace_bound(max_window_size: usize) -> usize;
    fn zstd_init_dstream(max_window_size: usize, workspace: *mut c_void, workspace_size: usize) -> *mut c_void;
    fn zstd_decompress_stream(dstream: *mut c_void, output: *mut c_void, input: *mut c_void) -> usize;
    fn zstd_find_frame_compressed_size(src: *const c_void, src_size: usize) -> usize;
    fn zstd_get_frame_header(header: *mut c_void, src: *const c_void, src_size: usize) -> usize;
    fn vmalloc_noprof(size: usize) -> *mut c_void;
    fn vfree(ptr: *const c_void);
}

const ZSTD_WINDOWSIZE_MAX: usize = 1 << 27; // ZSTD_WINDOWLOG_MAX object-verify
const ZSTD_IOBUF_SIZE: usize = 1 << 17;

// zstd error codes — enum values from zstd_errors.h ordering
const ZSTD_ERROR_MEMORY_ALLOCATION: u32 = 64; // object-verified cmp 0x40
const ZSTD_ERROR_PREFIX_UNKNOWN: u32 = 10;
const ZSTD_ERROR_DSTSIZE_TOOSMALL: u32 = 70;
const ZSTD_ERROR_CORRUPTION_DETECTED: u32 = 20;
const ZSTD_ERROR_CHECKSUM_WRONG: u32 = 22;

// ZSTD_inBuffer layout: src@0 size@8 pos@16 — zstd ABI-stable
#[repr(C)]
struct ZstdInBuffer {
    src: *const c_void,
    size: usize,
    pos: usize,
}
// ZSTD_outBuffer layout: dst@0 size@8 pos@16
#[repr(C)]
struct ZstdOutBuffer {
    dst: *mut c_void,
    size: usize,
    pos: usize,
}
// ZSTD_FrameHeader exact upstream layout (include/linux/zstd_lib.h):
// frameContentSize@0 windowSize@8 blockSizeMax@16 frameType@20
// headerSize@24 dictID@28 checksumFlag@32 _reserved1@36 _reserved2@40,
// sizeof 48.  The C callee writes the complete 48-byte structure.
#[repr(C)]
struct ZstdFrameHeader {
    frame_content_size: u64,
    window_size: u64,
    block_size_max: u32,
    frame_type: u32,
    header_size: u32,
    dict_id: u32,
    checksum_flag: u32,
    reserved1: u32,
    reserved2: u32,
}

const _: () = assert!(core::mem::size_of::<ZstdFrameHeader>() == 48);
const _: () = assert!(core::mem::align_of::<ZstdFrameHeader>() == 8);
const _: () = assert!(core::mem::offset_of!(ZstdFrameHeader, frame_content_size) == 0);
const _: () = assert!(core::mem::offset_of!(ZstdFrameHeader, window_size) == 8);
const _: () = assert!(core::mem::offset_of!(ZstdFrameHeader, block_size_max) == 16);
const _: () = assert!(core::mem::offset_of!(ZstdFrameHeader, frame_type) == 20);
const _: () = assert!(core::mem::offset_of!(ZstdFrameHeader, header_size) == 24);
const _: () = assert!(core::mem::offset_of!(ZstdFrameHeader, dict_id) == 28);
const _: () = assert!(core::mem::offset_of!(ZstdFrameHeader, checksum_flag) == 32);
const _: () = assert!(core::mem::offset_of!(ZstdFrameHeader, reserved1) == 36);
const _: () = assert!(core::mem::offset_of!(ZstdFrameHeader, reserved2) == 40);

unsafe fn large_malloc(size: usize) -> *mut c_void {
    unsafe { vmalloc_noprof(size) }
}

#[link_section = ".init.text"]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn handle_zstd_error(ret: usize, error: Option<unsafe extern "C" fn(*mut u8)>) -> i32 {
    unsafe {
        let err = zstd_get_error_code(ret);
        if zstd_is_error(ret) == 0 {
            return 0;
        }
        macro_rules! errout {
            ($s:expr) => {
                if let Some(e) = error {
                    e($s.as_ptr() as *mut u8)
                }
            };
        }
        match err {
            ZSTD_ERROR_MEMORY_ALLOCATION => errout!(c"ZSTD decompressor ran out of memory"),
            ZSTD_ERROR_PREFIX_UNKNOWN => errout!(c"Input is not in the ZSTD format (wrong magic bytes)"),
            ZSTD_ERROR_DSTSIZE_TOOSMALL | ZSTD_ERROR_CORRUPTION_DETECTED | ZSTD_ERROR_CHECKSUM_WRONG => {
                errout!(c"ZSTD-compressed data is corrupt")
            }
            _ => errout!(c"ZSTD-compressed data is probably corrupt"),
        }
        -1
    }
}

#[link_section = ".init.text"]
unsafe fn decompress_single(
    in_buf: *const u8,
    in_len: i64,
    out_buf: *mut u8,
    out_len: i64,
    in_pos: *mut i64,
    error: Option<unsafe extern "C" fn(*mut u8)>,
) -> i32 {
    unsafe {
        let wksp_size = zstd_dctx_workspace_bound();
        let wksp = large_malloc(wksp_size);
        let dctx = zstd_init_dctx(wksp, wksp_size);
        let mut err: i32;

        macro_rules! errout {
            ($s:expr) => {
                if let Some(e) = error {
                    e($s.as_ptr() as *mut u8)
                }
            };
        }

        'out: {
            if dctx.is_null() {
                errout!(c"Out of memory while allocating zstd_dctx");
                err = -1;
                break 'out;
            }
            let ret = zstd_find_frame_compressed_size(in_buf as *const c_void, in_len as usize);
            err = handle_zstd_error(ret, error);
            if err != 0 {
                break 'out;
            }
            let in_len = ret as i64;

            let ret = zstd_decompress_dctx(dctx, out_buf as *mut c_void, out_len as usize, in_buf as *const c_void, in_len as usize);
            err = handle_zstd_error(ret, error);
            if err != 0 {
                break 'out;
            }

            if !in_pos.is_null() {
                *in_pos = in_len;
            }
            err = 0;
        }
        if !wksp.is_null() {
            vfree(wksp as *const c_void);
        }
        err
    }
}

#[link_section = ".init.text"]
unsafe fn __unzstd(
    mut in_buf: *mut u8,
    mut in_len: i64,
    fill: Option<unsafe extern "C" fn(*mut c_void, usize) -> i64>,
    flush: Option<unsafe extern "C" fn(*mut c_void, usize) -> i64>,
    mut out_buf: *mut u8,
    mut out_len: i64,
    in_pos: *mut i64,
    error: Option<unsafe extern "C" fn(*mut u8)>,
) -> i32 {
    unsafe {
        macro_rules! errout {
            ($s:expr) => {
                if let Some(e) = error {
                    e($s.as_ptr() as *mut u8)
                }
            };
        }

        let mut in_allocated: *mut c_void = core::ptr::null_mut();
        let mut out_allocated: *mut c_void = core::ptr::null_mut();
        let mut wksp: *mut c_void = core::ptr::null_mut();
        #[allow(unused_assignments)]
        let mut err: i32 = 0;

        if out_len == 0 {
            out_len = (usize::MAX - out_buf as usize) as i64;
        }

        if fill.is_none() && flush.is_none() {
            return decompress_single(in_buf, in_len, out_buf, out_len, in_pos, error);
        }

        'out: {
            if in_buf.is_null() {
                in_allocated = large_malloc(ZSTD_IOBUF_SIZE);
                if in_allocated.is_null() {
                    errout!(c"Out of memory while allocating input buffer");
                    err = -1;
                    break 'out;
                }
                in_buf = in_allocated as *mut u8;
                in_len = 0;
            }
            if let Some(f) = fill {
                in_len = f(in_buf as *mut c_void, ZSTD_IOBUF_SIZE);
            }
            if in_len < 0 {
                errout!(c"ZSTD-compressed data is truncated");
                err = -1;
                break 'out;
            }

            let mut inb = ZstdInBuffer { src: in_buf as *const c_void, pos: 0, size: in_len as usize };
            // note: field order in struct def is src/size/pos; pos assigned below matches C order
            inb.pos = 0;
            inb.size = in_len as usize;

            if flush.is_some() {
                out_allocated = large_malloc(ZSTD_IOBUF_SIZE);
                if out_allocated.is_null() {
                    errout!(c"Out of memory while allocating output buffer");
                    err = -1;
                    break 'out;
                }
                out_buf = out_allocated as *mut u8;
                out_len = ZSTD_IOBUF_SIZE as i64;
            }

            let mut outb = ZstdOutBuffer { dst: out_buf as *mut c_void, pos: 0, size: out_len as usize };
            outb.pos = 0;
            outb.size = out_len as usize;

            let mut header = ZstdFrameHeader {
                frame_content_size: 0,
                window_size: 0,
                block_size_max: 0,
                frame_type: 0,
                header_size: 0,
                dict_id: 0,
                checksum_flag: 0,
                reserved1: 0,
                reserved2: 0,
            };
            let ret = zstd_get_frame_header(&mut header as *mut _ as *mut c_void, inb.src, inb.size);
            err = handle_zstd_error(ret, error);
            if err != 0 {
                break 'out;
            }
            if ret != 0 {
                errout!(c"ZSTD-compressed data has an incomplete frame header");
                err = -1;
                break 'out;
            }
            if header.window_size as usize > ZSTD_WINDOWSIZE_MAX {
                errout!(c"ZSTD-compressed data has too large a window size");
                err = -1;
                break 'out;
            }

            let wksp_size = zstd_dstream_workspace_bound(header.window_size as usize);
            wksp = large_malloc(wksp_size);
            let dstream = zstd_init_dstream(header.window_size as usize, wksp, wksp_size);
            if dstream.is_null() {
                errout!(c"Out of memory while allocating ZSTD_DStream");
                err = -1;
                break 'out;
            }

            if !in_pos.is_null() {
                *in_pos = 0;
            }
            let mut ret: usize;
            loop {
                if inb.pos == inb.size {
                    if !in_pos.is_null() {
                        *in_pos = (*in_pos).wrapping_add(inb.pos as i64);
                    }
                    in_len = match fill {
                        Some(f) => f(in_buf as *mut c_void, ZSTD_IOBUF_SIZE),
                        None => -1,
                    };
                    if in_len < 0 {
                        errout!(c"ZSTD-compressed data is truncated");
                        err = -1;
                        break 'out;
                    }
                    inb.pos = 0;
                    inb.size = in_len as usize;
                }
                ret = zstd_decompress_stream(dstream, &mut outb as *mut _ as *mut c_void, &mut inb as *mut _ as *mut c_void);
                err = handle_zstd_error(ret, error);
                if err != 0 {
                    break 'out;
                }
                if flush.is_some() && outb.pos > 0 {
                    if outb.pos as i64 != flush.unwrap()(outb.dst, outb.pos) {
                        errout!(c"Failed to flush()");
                        err = -1;
                        break 'out;
                    }
                    outb.pos = 0;
                }
                if ret == 0 {
                    break;
                }
            }

            if err == 0 {
                if !in_pos.is_null() {
                    *in_pos = (*in_pos).wrapping_add(inb.pos as i64);
                }
            } else {
                break 'out;
            }
            err = 0;
        }

        if !in_allocated.is_null() {
            vfree(in_allocated as *const c_void);
        }
        if !out_allocated.is_null() {
            vfree(out_allocated as *const c_void);
        }
        if !wksp.is_null() {
            vfree(wksp as *const c_void);
        }
        err
    }
}

/// unzstd — kernel ZSTD decompressor entry.
#[no_mangle]
#[link_section = ".init.text"]
pub unsafe extern "C" fn unzstd(
    buf: *mut u8,
    len: i64,
    fill: Option<unsafe extern "C" fn(*mut c_void, usize) -> i64>,
    flush: Option<unsafe extern "C" fn(*mut c_void, usize) -> i64>,
    out_buf: *mut u8,
    pos: *mut i64,
    error: Option<unsafe extern "C" fn(*mut u8)>,
) -> i32 {
    unsafe { __unzstd(buf, len, fill, flush, out_buf, 0, pos, error) }
}
