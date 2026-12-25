// SPDX-License-Identifier: GPL-2.0-only
//! One-shot zlib inflate helper (`zlib_inflate_blob`).
//!
//! Pure-Rust migration of `lib/zlib_inflate/infutil.c` (batch B,
//! zlib_inflate family). Exact upstream semantics and object-verified
//! allocation chain: constant-size `kmalloc_obj(*strm)` compiles through the
//! `kmalloc_caches[KMALLOC_NORMAL][1]` (96-byte bucket) +
//! `__kmalloc_cache_noprof` fast path exactly as the pristine object;
//! the workspace allocation is a runtime-size `__kmalloc_noprof` call.
//! `zlib_inflate_blob` is composite-internal (no EXPORT_SYMBOL in this
//! object; the export lives in `inflate_syms.o`), matching pristine.

use kernel::bindings;
use kernel::ffi::c_void;

const MAX_WBITS: i32 = 15;
const Z_OK: i32 = 0;
const Z_FINISH: i32 = 5;
const Z_STREAM_END: i32 = 1;
const ENOMEM: i32 = 12;
const EINVAL: i32 = 22;

/// C-layout stream mirrored from `include/linux/zlib.h` (offsets object-
/// verified against pristine `infutil.o` disassembly: sizeof == 0x60).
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
    fn zlib_inflate_workspacesize() -> i32;
    fn zlib_inflateInit2(strm: *mut ZStream, window_bits: i32) -> i32;
    fn zlib_inflate(strm: *mut ZStream, flush: i32) -> i32;
    fn zlib_inflateEnd(strm: *mut ZStream) -> i32;
}

/// Exact upstream `zlib_inflate_blob` semantics: initialize zlib, unpack
/// binary blob, clean up zlib, return len or negative error code.
///
/// # Safety
///
/// Caller must uphold the upstream contract: `gunzip_buf` valid for `sz`
/// writable bytes, `buf` valid for `len` readable bytes, gzip header already
/// stripped from the input.
#[no_mangle]
pub unsafe extern "C" fn zlib_inflate_blob(
    gunzip_buf: *mut c_void,
    sz: u32,
    buf: *const c_void,
    len: u32,
) -> i32 {
    // SAFETY: the caller upholds the buffer contracts; allocations use the
    // exact upstream kmalloc chain and every dereference mirrors the C
    // control flow.
    unsafe {
        let zbuf = buf as *const u8;
        let mut rc: i32 = -ENOMEM;

        /* kmalloc_obj(*strm): constant size 96 (0x60), GFP_KERNEL.
           Compile-time kmalloc_index(96) == 1, kmalloc_type == KMALLOC_NORMAL
           == 0 — same cache+__kmalloc_cache_noprof fast path as pristine. */
        let cache = bindings::kmalloc_caches[0][1];
        let strm = bindings::__kmalloc_cache_noprof(
            cache,
            bindings::GFP_KERNEL,
            core::mem::size_of::<ZStream>(),
        ) as *mut ZStream;
        if strm.is_null() {
            return rc; /* gunzip_nomem1 */
        }

        let ws_size = zlib_inflate_workspacesize();
        (*strm).workspace =
            bindings::__kmalloc_noprof(ws_size as usize, bindings::GFP_KERNEL);
        if (*strm).workspace.is_null() {
            /* gunzip_nomem2 */
            bindings::kfree(strm as *const c_void);
            return rc;
        }

        /* gzip header (1f,8b,08... 10 bytes total + possible asciz filename)
         * expected to be stripped from input
         */
        (*strm).next_in = zbuf;
        (*strm).avail_in = len as u64;
        (*strm).next_out = gunzip_buf as *mut u8;
        (*strm).avail_out = sz as u64;

        rc = zlib_inflateInit2(strm, -MAX_WBITS);
        if rc == Z_OK {
            rc = zlib_inflate(strm, Z_FINISH);
            /* after Z_FINISH, only Z_STREAM_END is "we unpacked it all" */
            if rc == Z_STREAM_END {
                rc = (sz as u64).wrapping_sub((*strm).avail_out) as i32;
            } else {
                rc = -EINVAL;
            }
            zlib_inflateEnd(strm);
        } else {
            rc = -EINVAL;
        }

        bindings::kfree((*strm).workspace as *const c_void);
        /* gunzip_nomem2: */
        bindings::kfree(strm as *const c_void);
        /* gunzip_nomem1: */
        rc /* returns Z_OK (0) if successful */
    }
}
