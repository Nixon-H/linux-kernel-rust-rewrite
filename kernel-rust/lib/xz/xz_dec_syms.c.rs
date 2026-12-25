// SPDX-License-Identifier: 0BSD
//! Object-verified transcription of Linux 7.3.7 `lib/xz/xz_dec_syms.c` (batch C).
//!
//! This translation unit contains only export plumbing and module metadata.  The decoder entry
//! points themselves remain in the sibling decoder objects.  `CONFIG_XZ_DEC=y` and
//! `CONFIG_XZ_DEC_MICROLZMA` is unset, so the four microLZMA exports are compile-time absent here,
//! exactly as upstream.

// Upstream export order: init, reset, run, end.  These are references to sibling-object symbols;
// the export metadata relocations intentionally leave them undefined in this object.  They are
// emitted in one assembly unit because rustc does not guarantee ordering of separate asm items.
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_xz_dec_init:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad xz_dec_init",
    "__export_symbol_xz_dec_reset:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad xz_dec_reset",
    "__export_symbol_xz_dec_run:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad xz_dec_run",
    "__export_symbol_xz_dec_end:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad xz_dec_end",
    ".previous",
    ".section \".discard.addressable\", \"aw\"",
    ".balign 8",
    "__UNIQUE_ID_addressable_xz_dec_end_218:",
    ".quad xz_dec_end",
    "__UNIQUE_ID_addressable_xz_dec_run_217:",
    ".quad xz_dec_run",
    "__UNIQUE_ID_addressable_xz_dec_reset_216:",
    ".quad xz_dec_reset",
    "__UNIQUE_ID_addressable_xz_dec_init_215:",
    ".quad xz_dec_init",
    ".previous",
);

// Exact pristine `.modinfo` byte sequence for composite module `xz_dec` (0xb2 bytes):
// license, file, author, version, description.
#[used]
#[link_section = ".modinfo"]
static MODINFO: [u8; 178] = *b"xz_dec.license=Dual BSD/GPL\0xz_dec.file=lib/xz/xz_dec\0xz_dec.author=Lasse Collin <lasse.collin@tukaani.org> and Igor Pavlov\0xz_dec.version=1.2\0xz_dec.description=XZ decompressor\0";
