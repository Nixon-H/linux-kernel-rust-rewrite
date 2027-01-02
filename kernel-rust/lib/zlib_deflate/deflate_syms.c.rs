// SPDX-License-Identifier: GPL-2.0-only
//! Source-level Rust implementation of lib/zlib_deflate/deflate_syms.c.

#![allow(missing_docs)]
#![allow(dead_code)]

extern "C" {
    fn zlib_deflate_workspacesize() -> u32;
    fn zlib_deflate_dfltcc_enabled() -> bool;
    fn zlib_deflate(...);
    fn zlib_deflateInit2(...);
    fn zlib_deflateEnd(...);
    fn zlib_deflateReset(...);
}

kernel::export_c_symbol!(zlib_deflate_workspacesize);
kernel::export_c_symbol!(zlib_deflate_dfltcc_enabled);
kernel::export_c_symbol!(zlib_deflate);
kernel::export_c_symbol!(zlib_deflateInit2);
kernel::export_c_symbol!(zlib_deflateEnd);
kernel::export_c_symbol!(zlib_deflateReset);
