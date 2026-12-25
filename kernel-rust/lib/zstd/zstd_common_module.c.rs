// SPDX-License-Identifier: GPL-2.0+ OR BSD-3-Clause
//! Object-verified transcription of Linux 7.3.7 `lib/zstd/zstd_common_module.c` (batch C).
//!
//! This file is the common-module export shim: it exports symbols implemented by sibling objects
//! in composite module `zstd_common`.  `CONFIG_ZSTD_COMMON=y`; no decompressor/compressor config
//! gate affects these six exports in the verified build.

// Upstream export order, emitted in one assembly unit because rustc does not guarantee ordering
// of separate asm items.  The referenced implementations intentionally remain undefined here.
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_FSE_readNCount:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad FSE_readNCount",
    "__export_symbol_HUF_readStats:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad HUF_readStats",
    "__export_symbol_HUF_readStats_wksp:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad HUF_readStats_wksp",
    "__export_symbol_ZSTD_isError:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad ZSTD_isError",
    "__export_symbol_ZSTD_getErrorName:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad ZSTD_getErrorName",
    "__export_symbol_ZSTD_getErrorCode:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad ZSTD_getErrorCode",
    ".previous",
    ".section \".discard.addressable\", \"aw\"",
    ".balign 8",
    "__UNIQUE_ID_addressable_ZSTD_getErrorCode_220:",
    ".quad ZSTD_getErrorCode",
    "__UNIQUE_ID_addressable_ZSTD_getErrorName_219:",
    ".quad ZSTD_getErrorName",
    "__UNIQUE_ID_addressable_ZSTD_isError_218:",
    ".quad ZSTD_isError",
    "__UNIQUE_ID_addressable_HUF_readStats_wksp_217:",
    ".quad HUF_readStats_wksp",
    "__UNIQUE_ID_addressable_HUF_readStats_216:",
    ".quad HUF_readStats",
    "__UNIQUE_ID_addressable_FSE_readNCount_215:",
    ".quad FSE_readNCount",
    ".previous",
);

// Exact pristine `.modinfo` byte sequence for composite module `zstd_common` (0x6b bytes):
// description, license, file.
#[used]
#[link_section = ".modinfo"]
static MODINFO: [u8; 107] = *b"zstd_common.description=Zstd Common\0zstd_common.license=Dual BSD/GPL\0zstd_common.file=lib/zstd/zstd_common\0";
