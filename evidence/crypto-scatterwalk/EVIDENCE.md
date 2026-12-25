# crypto/scatterwalk.c — batch 0225 evidence

## Scope
crypto/scatterwalk.c (204 lines): scatterlist walking primitives —
skip/memcpy-from/to scatterwalk, memcpy-from/to sglist, memcpy_sglist
page-crossing copies, ffwd chain splitting. 7 exports.

## Object-verified composition resolutions
- scatterlist bit composition: end bit 1 / chain bit 0 — sg_next object-
  verified instruction sequence (testb end→NULL, chain-bit masked
  pointer vs sg+1 direct).
- scatter_walk layout: union{addr,__addr}@0, sg@8, offset@0x10.
- HIGHMEM unset: kmap/kunmap/flush/copy_page compile out — documented
  compile-out per ksysfs precedent. done_src/dst reduce to advance;
  clamp limit = PAGE_SIZE; map = page_address+offset.
- page_address x86 composition — INSTRUCTION-IDENTICAL: subq (%rip)
  vmemmap_base PC32 load, shlq $6 byte-diff→phys, page_offset_base add.
  Initial transcription loaded the variable's ADDRESS rather than value —
  caught by object verification, fixed to value-read composition.
- sg_page mask constant identical in both objects: movabsq
  0x3fffffffffffffc (LLVM-canonicalized composite).
- ffi::c_ulong is usize in the kernel crate — page_link arithmetic
  usize-typed.
- No module metadata upstream — pristine .modinfo empty — no emission.

## Object verification results
- Undefined symbols: IDENTICAL (memcpy, page_offset_base, sg_init_table,
  vmemmap_base)
- Exported functions: IDENTICAL (7)
- Zero panic machinery
