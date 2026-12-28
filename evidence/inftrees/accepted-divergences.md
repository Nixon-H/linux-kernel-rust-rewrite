# lib/zlib_inflate/inftrees — accepted divergences

## lbase.3/lext.2/dbase.1/dext.0 (missing defined) — COMPILER-CLONE NOISE CLASS

GCC emits the static tables with translation-unit-clone suffixes; Rust emits
them under mangled names. CONTENT VERIFIED BYTE-EXACT: all four tables
(lbase 62B, lext 62B, dbase 64B, dext 64B) found byte-identical in both objects
(extraction: objcopy .rodata binary compare). The Huffman table construction
algorithm itself is interface-MATCHED; zlib_inflate_table is the unit's only
exported function and matches exactly.
