// SPDX-License-Identifier: GPL-2.0-only
//! Exported symbols for the zlib inflate functionality.
//!
//! Pure-Rust migration of `lib/zlib_inflate/inflate_syms.c` (batch B,
//! zlib_inflate family). Emits the exact upstream `.export_symbol` entries
//! (16 bytes each: NUL license byte + NUL namespace byte + aligned .quad),
//! the `.discard.addressable` references in the same order as the pristine
//! object, and byte-exact `.modinfo` contents as a single concatenated
//! static (license, file, description — object-verified against pristine).

// Export entries in exact pristine `.export_symbol` order. Each entry is
// self-contained 16 bytes (`\0` license, `\0` namespace, .balign 8, .quad),
// so concatenation order is assembly-order exact.
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_zlib_inflate_workspacesize:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad zlib_inflate_workspacesize",
    "__export_symbol_zlib_inflate:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad zlib_inflate",
    "__export_symbol_zlib_inflateInit2:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad zlib_inflateInit2",
    "__export_symbol_zlib_inflateEnd:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad zlib_inflateEnd",
    "__export_symbol_zlib_inflateReset:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad zlib_inflateReset",
    "__export_symbol_zlib_inflateIncomp:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad zlib_inflateIncomp",
    "__export_symbol_zlib_inflate_blob:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad zlib_inflate_blob",
    ".previous",
);

// `__ADDRESSABLE(sym)` references emitted by EXPORT_SYMBOL in the C object.
// Pristine emits these statics in reverse declaration order (blob first,
// workspacesize last); `.discard.*` is dropped at final link.
core::arch::global_asm!(
    ".section \".discard.addressable\", \"aw\"",
    ".balign 8",
    ".quad zlib_inflate_blob",
    ".quad zlib_inflateIncomp",
    ".quad zlib_inflateReset",
    ".quad zlib_inflateEnd",
    ".quad zlib_inflateInit2",
    ".quad zlib_inflate",
    ".quad zlib_inflate_workspacesize",
    ".previous",
);

// Byte-exact pristine `.modinfo` contents as a single concatenated static
// (rustc does not guarantee ordering of multiple statics in one section):
//   zlib_inflate.license=GPL\0
//   zlib_inflate.file=lib/zlib_inflate/zlib_inflate\0
//   zlib_inflate.description=Data decompression using the deflation algorithm\0
#[used]
#[link_section = ".modinfo"]
static MODINFO: [u8; 0x93] = {
    let mut b = [0u8; 0x93];
    let license = b"zlib_inflate.license=GPL\0";
    let file = b"zlib_inflate.file=lib/zlib_inflate/zlib_inflate\0";
    let description =
        b"zlib_inflate.description=Data decompression using the deflation algorithm\0";
    let mut i = 0;
    let mut j = 0;
    while j < license.len() {
        b[i] = license[j];
        i += 1;
        j += 1;
    }
    j = 0;
    while j < file.len() {
        b[i] = file[j];
        i += 1;
        j += 1;
    }
    j = 0;
    while j < description.len() {
        b[i] = description[j];
        i += 1;
        j += 1;
    }
    b
};
