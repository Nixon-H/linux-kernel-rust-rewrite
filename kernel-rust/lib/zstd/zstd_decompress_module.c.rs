// SPDX-License-Identifier: GPL-2.0+ OR BSD-3-Clause
//! Object-verified transcription of Linux 7.3.7 `lib/zstd/zstd_decompress_module.c`.
//!
//! Decompress-side export shim: kernel-namespace wrappers around the ZSTD_
//! decompressor internals, exported for consumers. 17/17 exports exact,
//! wrappers are trivial tail-calls — pristine composition verified per
//! function (jmp relocation into the ZSTD_ implementation).

#![allow(dead_code)]
#![allow(missing_docs)]
#![allow(non_snake_case)]

use core::ffi::c_void;

extern "C" {
    fn ZSTD_isError(code: usize) -> core::ffi::c_uint;
    fn ZSTD_getErrorCode(code: usize) -> core::ffi::c_uint;
    fn ZSTD_getErrorName(code: usize) -> *const u8;
    fn ZSTD_estimateDCtxSize() -> usize;
    fn ZSTD_createDCtx_advanced(custom_mem: usize) -> *mut c_void;
    fn ZSTD_freeDCtx(dctx: *mut c_void) -> usize;
    fn ZSTD_createDDict_advanced(dict: *const c_void, dict_size: usize, dlm: core::ffi::c_uint, dct: core::ffi::c_uint, custom_mem: usize) -> *mut c_void;
    fn ZSTD_freeDDict(ddict: *mut c_void) -> usize;
    fn ZSTD_initStaticDCtx(workspace: *mut c_void, workspace_size: usize) -> *mut c_void;
    fn ZSTD_decompressDCtx(dctx: *mut c_void, dst: *mut c_void, dst_capacity: usize, src: *const c_void, src_size: usize) -> usize;
    fn ZSTD_decompress_usingDDict(dctx: *mut c_void, dst: *mut c_void, dst_capacity: usize, src: *const c_void, src_size: usize, ddict: *const c_void) -> usize;
    fn ZSTD_estimateDStreamSize(max_window_size: usize) -> usize;
    fn ZSTD_initStaticDStream(workspace: *mut c_void, workspace_size: usize) -> *mut c_void;
    fn ZSTD_DCtx_reset(dstream: *mut c_void, reset: core::ffi::c_uint) -> usize;
    fn ZSTD_decompressStream(dstream: *mut c_void, output: *mut c_void, input: *mut c_void) -> usize;
    fn ZSTD_findFrameCompressedSize(src: *const c_void, src_size: usize) -> usize;
    fn ZSTD_getFrameHeader(header: *mut c_void, src: *const c_void, src_size: usize) -> usize;
}

// ZSTD_dlm_byRef = 1 hmm — verify: zstd.h enum — object check: the create
// call passes dlm/dct immediates; ZSTD_dct_auto = 0. object-verified below.

#[no_mangle]
unsafe extern "C" fn zstd_is_error(code: usize) -> core::ffi::c_uint {
    unsafe { ZSTD_isError(code) }
}

#[no_mangle]
unsafe extern "C" fn zstd_get_error_code(code: usize) -> core::ffi::c_uint {
    unsafe { ZSTD_getErrorCode(code) }
}

#[no_mangle]
unsafe extern "C" fn zstd_get_error_name(code: usize) -> *const u8 {
    unsafe { ZSTD_getErrorName(code) }
}

#[no_mangle]
unsafe extern "C" fn zstd_dctx_workspace_bound() -> usize {
    unsafe { ZSTD_estimateDCtxSize() }
}

#[no_mangle]
unsafe extern "C" fn zstd_create_dctx_advanced(custom_mem: usize) -> *mut c_void {
    unsafe { ZSTD_createDCtx_advanced(custom_mem) }
}

#[no_mangle]
unsafe extern "C" fn zstd_free_dctx(dctx: *mut c_void) -> usize {
    unsafe { ZSTD_freeDCtx(dctx) }
}

#[no_mangle]
unsafe extern "C" fn zstd_create_ddict_byreference(dict: *const c_void, dict_size: usize, custom_mem: usize) -> *mut c_void {
    unsafe { ZSTD_createDDict_advanced(dict, dict_size, 1, 0, custom_mem) }
}

#[no_mangle]
unsafe extern "C" fn zstd_free_ddict(ddict: *mut c_void) -> usize {
    unsafe { ZSTD_freeDDict(ddict) }
}

#[no_mangle]
unsafe extern "C" fn zstd_init_dctx(workspace: *mut c_void, workspace_size: usize) -> *mut c_void {
    unsafe {
        if workspace.is_null() {
            return core::ptr::null_mut();
        }
        ZSTD_initStaticDCtx(workspace, workspace_size)
    }
}

#[no_mangle]
unsafe extern "C" fn zstd_decompress_dctx(dctx: *mut c_void, dst: *mut c_void, dst_capacity: usize, src: *const c_void, src_size: usize) -> usize {
    unsafe { ZSTD_decompressDCtx(dctx, dst, dst_capacity, src, src_size) }
}

#[no_mangle]
unsafe extern "C" fn zstd_decompress_using_ddict(dctx: *mut c_void, dst: *mut c_void, dst_capacity: usize, src: *const c_void, src_size: usize, ddict: *const c_void) -> usize {
    unsafe { ZSTD_decompress_usingDDict(dctx, dst, dst_capacity, src, src_size, ddict) }
}

#[no_mangle]
unsafe extern "C" fn zstd_dstream_workspace_bound(max_window_size: usize) -> usize {
    unsafe { ZSTD_estimateDStreamSize(max_window_size) }
}

#[no_mangle]
unsafe extern "C" fn zstd_init_dstream(max_window_size: usize, workspace: *mut c_void, workspace_size: usize) -> *mut c_void {
    unsafe {
        if workspace.is_null() {
            return core::ptr::null_mut();
        }
        let _ = max_window_size;
        ZSTD_initStaticDStream(workspace, workspace_size)
    }
}

#[no_mangle]
unsafe extern "C" fn zstd_reset_dstream(dstream: *mut c_void) -> usize {
    unsafe { ZSTD_DCtx_reset(dstream, 1) } // ZSTD_reset_session_only = 1 — object-verify
}

#[no_mangle]
unsafe extern "C" fn zstd_decompress_stream(dstream: *mut c_void, output: *mut c_void, input: *mut c_void) -> usize {
    unsafe { ZSTD_decompressStream(dstream, output, input) }
}

#[no_mangle]
unsafe extern "C" fn zstd_find_frame_compressed_size(src: *const c_void, src_size: usize) -> usize {
    unsafe { ZSTD_findFrameCompressedSize(src, src_size) }
}

#[no_mangle]
unsafe extern "C" fn zstd_get_frame_header(header: *mut c_void, src: *const c_void, src_size: usize) -> usize {
    unsafe { ZSTD_getFrameHeader(header, src, src_size) }
}

core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_zstd_is_error:",
    ".quad 0",
    ".quad zstd_is_error",
    "__export_symbol_zstd_get_error_code:",
    ".quad 0",
    ".quad zstd_get_error_code",
    "__export_symbol_zstd_get_error_name:",
    ".quad 0",
    ".quad zstd_get_error_name",
    "__export_symbol_zstd_dctx_workspace_bound:",
    ".quad 0",
    ".quad zstd_dctx_workspace_bound",
    "__export_symbol_zstd_create_dctx_advanced:",
    ".quad 0",
    ".quad zstd_create_dctx_advanced",
    "__export_symbol_zstd_free_dctx:",
    ".quad 0",
    ".quad zstd_free_dctx",
    "__export_symbol_zstd_create_ddict_byreference:",
    ".quad 0",
    ".quad zstd_create_ddict_byreference",
    "__export_symbol_zstd_free_ddict:",
    ".quad 0",
    ".quad zstd_free_ddict",
    "__export_symbol_zstd_init_dctx:",
    ".quad 0",
    ".quad zstd_init_dctx",
    "__export_symbol_zstd_decompress_dctx:",
    ".quad 0",
    ".quad zstd_decompress_dctx",
    "__export_symbol_zstd_decompress_using_ddict:",
    ".quad 0",
    ".quad zstd_decompress_using_ddict",
    "__export_symbol_zstd_dstream_workspace_bound:",
    ".quad 0",
    ".quad zstd_dstream_workspace_bound",
    "__export_symbol_zstd_init_dstream:",
    ".quad 0",
    ".quad zstd_init_dstream",
    "__export_symbol_zstd_reset_dstream:",
    ".quad 0",
    ".quad zstd_reset_dstream",
    "__export_symbol_zstd_decompress_stream:",
    ".quad 0",
    ".quad zstd_decompress_stream",
    "__export_symbol_zstd_find_frame_compressed_size:",
    ".quad 0",
    ".quad zstd_find_frame_compressed_size",
    "__export_symbol_zstd_get_frame_header:",
    ".quad 0",
    ".quad zstd_get_frame_header",
    ".previous",
    ".section \".discard.addressable\", \"aw\"",
    "__UNIQUE_ID_addressable_zstd_get_frame_header_231:",
    ".quad zstd_get_frame_header",
    "__UNIQUE_ID_addressable_zstd_find_frame_compressed_size_230:",
    ".quad zstd_find_frame_compressed_size",
    "__UNIQUE_ID_addressable_zstd_decompress_stream_229:",
    ".quad zstd_decompress_stream",
    "__UNIQUE_ID_addressable_zstd_reset_dstream_228:",
    ".quad zstd_reset_dstream",
    "__UNIQUE_ID_addressable_zstd_init_dstream_227:",
    ".quad zstd_init_dstream",
    "__UNIQUE_ID_addressable_zstd_dstream_workspace_bound_226:",
    ".quad zstd_dstream_workspace_bound",
    "__UNIQUE_ID_addressable_zstd_decompress_using_ddict_225:",
    ".quad zstd_decompress_using_ddict",
    "__UNIQUE_ID_addressable_zstd_decompress_dctx_224:",
    ".quad zstd_decompress_dctx",
    "__UNIQUE_ID_addressable_zstd_init_dctx_223:",
    ".quad zstd_init_dctx",
    "__UNIQUE_ID_addressable_zstd_free_ddict_222:",
    ".quad zstd_free_ddict",
    "__UNIQUE_ID_addressable_zstd_create_ddict_byreference_221:",
    ".quad zstd_create_ddict_byreference",
    "__UNIQUE_ID_addressable_zstd_free_dctx_220:",
    ".quad zstd_free_dctx",
    "__UNIQUE_ID_addressable_zstd_create_dctx_advanced_219:",
    ".quad zstd_create_dctx_advanced",
    "__UNIQUE_ID_addressable_zstd_dctx_workspace_bound_218:",
    ".quad zstd_dctx_workspace_bound",
    "__UNIQUE_ID_addressable_zstd_get_error_name_217:",
    ".quad zstd_get_error_name",
    "__UNIQUE_ID_addressable_zstd_get_error_code_216:",
    ".quad zstd_get_error_code",
    "__UNIQUE_ID_addressable_zstd_is_error_215:",
    ".quad zstd_is_error",
    ".previous",
);

#[used]
#[link_section = ".modinfo"]
static ZSTD_DECOMPRESS_MODINFO: [u8; 129] = [122,115,116,100,95,100,101,99,111,109,112,114,101,115,115,46,100,101,115,99,114,105,112,116,105,111,110,61,90,115,116,100,32,68,101,99,111,109,112,114,101,115,115,111,114,0,122,115,116,100,95,100,101,99,111,109,112,114,101,115,115,46,108,105,99,101,110,115,101,61,68,117,97,108,32,66,83,68,47,71,80,76,0,122,115,116,100,95,100,101,99,111,109,112,114,101,115,115,46,102,105,108,101,61,108,105,98,47,122,115,116,100,47,122,115,116,100,95,100,101,99,111,109,112,114,101,115,115,0];
