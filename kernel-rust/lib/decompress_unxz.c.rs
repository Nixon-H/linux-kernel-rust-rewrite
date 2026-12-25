// SPDX-License-Identifier: GPL-2.0-or-later
//! Object-verified transcription of Linux 7.3.7 `lib/decompress_unxz.c`.
//!
//! XZ decompressor wrapper: single `unxz` T symbol consuming xz_dec_init/
//! xz_dec_run/xz_dec_end from the xz decoder objects. Multi-call mode uses
//! 4096-byte IO buffers through decompress-mm malloc/free.

#![allow(dead_code)]
#![allow(non_snake_case)]

use core::ffi::c_void;

extern "C" {
    fn xz_dec_init(mode: u32, dict_max: u32) -> *mut c_void;
    fn xz_dec_run(s: *mut c_void, b: *mut XzBuf) -> u32;
    fn xz_dec_end(s: *mut c_void);
    fn __kmalloc_cache_noprof(cache: *const c_void, flags: u32, size: usize) -> *mut c_void;
    fn kfree(ptr: *const c_void);
    static kmalloc_caches: c_void;
}

// struct xz_buf — layout object-verified: in@0, in_pos@8, in_size@16, out@24, out_pos@32, out_size@40
#[repr(C)]
struct XzBuf {
    in_: *const u8,
    in_pos: usize,
    in_size: usize,
    out: *mut u8,
    out_pos: usize,
    out_size: usize,
}

const XZ_IOBUF_SIZE: usize = 4096;
const XZ_SINGLE: u32 = 0;
const XZ_DYNALLOC: u32 = 1;
// enum xz_ret — values object-verified against pristine cmp immediates
const XZ_OK: u32 = 0;
const XZ_STREAM_END: u32 = 1;
const XZ_MEM_ERROR: u32 = 3; // XZ_MEMLIMIT_ERROR position — object cmp $0x3
const XZ_FORMAT_ERROR: u32 = 4;
const XZ_OPTIONS_ERROR: u32 = 5; // object cmp $0x5
const XZ_DATA_ERROR: u32 = 6; // object cmp $0x6
const XZ_BUF_ERROR: u32 = 7;

// kmalloc(4096) compile-time size-class dispatch — object-verified composition:
// cache pointer loaded at kmalloc_caches+0x5c, flags 0xcc0, size 0x1000.
unsafe fn dmalloc4k() -> *mut u8 {
    unsafe {
        let base = &kmalloc_caches as *const c_void as *const u8;
        let cache = core::ptr::read_unaligned(base.add(0x5c) as *const *const c_void);
        __kmalloc_cache_noprof(cache, 0xcc0, 0x1000) as *mut u8
    }
}

/// unxz — kernel XZ decompressor entry, single-call or multi-call per fill/flush presence.
#[no_mangle]
#[link_section = ".init.text"]
pub unsafe extern "C" fn unxz(
    mut input: *mut u8,
    mut in_size: i64,
    fill: Option<unsafe extern "C" fn(*mut c_void, usize) -> i64>,
    flush: Option<unsafe extern "C" fn(*mut c_void, usize) -> i64>,
    out: *mut u8,
    in_used: *mut i64,
    error: Option<unsafe extern "C" fn(*mut u8)>,
) -> i32 {
    unsafe {
        let mut b = XzBuf {
            in_: core::ptr::null(),
            in_pos: 0,
            in_size: 0,
            out: core::ptr::null_mut(),
            out_pos: 0,
            out_size: 0,
        };
        let mut ret: u32;
        let mut must_free_in = false;

        macro_rules! err {
            ($s:expr) => {
                if let Some(e) = error {
                    e($s.as_ptr() as *mut u8)
                }
            };
        }

        if !in_used.is_null() {
            *in_used = 0;
        }

        let s = if fill.is_none() && flush.is_none() {
            xz_dec_init(XZ_SINGLE, 0)
        } else {
            xz_dec_init(XZ_DYNALLOC, u32::MAX)
        };

        if s.is_null() {
            // error_alloc_state
            err!(c"XZ decompressor ran out of memory");
            return -1;
        }

        // alloc-failure cascading labels emulated with inner closure-free control flow
        'cleanup: {
            let mut out_allocated = false;
            if flush.is_none() {
                b.out = out;
                b.out_size = usize::MAX;
            } else {
                b.out_size = XZ_IOBUF_SIZE;
                b.out = dmalloc4k();
                if b.out.is_null() {
                    // error_alloc_out
                    xz_dec_end(s);
                    err!(c"XZ decompressor ran out of memory");
                    return -1;
                }
                out_allocated = true;
            }

            if input.is_null() {
                must_free_in = true;
                input = dmalloc4k();
                if input.is_null() {
                    // error_alloc_in
                    if flush.is_some() {
                        kfree(b.out as *const c_void);
                    }
                    xz_dec_end(s);
                    err!(c"XZ decompressor ran out of memory");
                    return -1;
                }
            }

            b.in_ = input;
            b.in_pos = 0;
            b.in_size = in_size as usize;
            b.out_pos = 0;

            if fill.is_none() && flush.is_none() {
                ret = xz_dec_run(s, &mut b);
            } else {
                loop {
                    if b.in_pos == b.in_size && fill.is_some() {
                        if !in_used.is_null() {
                            *in_used = (*in_used).wrapping_add(b.in_pos as i64);
                        }
                        b.in_pos = 0;
                        in_size = fill.unwrap()(input as *mut c_void, XZ_IOBUF_SIZE);
                        if in_size < 0 {
                            ret = XZ_BUF_ERROR;
                            break;
                        }
                        b.in_size = in_size as usize;
                    }

                    ret = xz_dec_run(s, &mut b);

                    if flush.is_some()
                        && (b.out_pos == b.out_size || (ret != XZ_OK && b.out_pos > 0))
                    {
                        if flush.unwrap()(b.out as *mut c_void, b.out_pos) != b.out_pos as i64 {
                            ret = XZ_BUF_ERROR;
                        }
                        b.out_pos = 0;
                    }

                    if ret != XZ_OK {
                        break;
                    }
                }

                if must_free_in {
                    kfree(input as *const c_void);
                }
                if flush.is_some() && out_allocated {
                    kfree(b.out as *const c_void);
                }
            }

            if !in_used.is_null() {
                *in_used = (*in_used).wrapping_add(b.in_pos as i64);
            }

            xz_dec_end(s);

            match ret {
                XZ_STREAM_END => return 0,
                XZ_MEM_ERROR => {
                    err!(c"XZ decompressor ran out of memory");
                }
                XZ_FORMAT_ERROR => {
                    err!(c"Input is not in the XZ format (wrong magic bytes)");
                }
                XZ_OPTIONS_ERROR => {
                    err!(c"Input was encoded with settings that are not supported by this XZ decoder");
                }
                XZ_DATA_ERROR | XZ_BUF_ERROR => {
                    err!(c"XZ-compressed data is corrupt");
                }
                _ => {
                    err!(c"Bug in the XZ decompressor");
                }
            }
            break 'cleanup;
        }
        -1
    }
}
