Static audit only. No build or test was performed here; KUnit ignored as instructed. Header `crypto/sm3.h`, Makefile/Kconfig and arch headers were not provided - marked below as uncertainty.

## Concrete defects

### MAJOR-1: ARCH/composite path in C is dropped in Rust
- C: `#ifdef CONFIG_CRYPTO_LIB_SM3_ARCH` includes arch `sm3.h` and uses arch `sm3_blocks`, otherwise `#define sm3_blocks sm3_blocks_generic`; `#ifdef sm3_mod_init_arch` provides `subsys_initcall(sm3_mod_init)` calling `sm3_mod_init_arch()` and `module_exit`.
- Rust: `sm3_blocks()` unconditionally calls `sm3_blocks_generic()`; no `cfg`, arch include, FFI, or arch-init call anywhere. `Sm3RustModule::init` unconditionally returns `Ok(...)` via `module!`.
- Impact, conditional on the production Makefile retaining the arch composite object as the C code anticipates: arch `sm3_blocks` and arch init are dead, losing acceleration and any feature-selection init, while generic correctness is preserved. If the Makefile intentionally removes arch objects for a generic-only pure-Rust build, this is a scope limitation - not verifiable from the two files provided. Timing also differs: C arch glue is `subsys_initcall`, Rust `module!` init is not.

### MINOR-1: K cacheline alignment guarantee dropped
- C: `static const u32 ____cacheline_aligned K[64]`.
- Rust: `static K: [u32; 64]` with only the 4-byte alignment of `u32`.
- No correctness impact for the scalar generic loads in the Rust code; performance/false-sharing guarantee from C is lost, and any arch SIMD expectation is covered by MAJOR-1.

No other concrete correctness defect was found in the areas checked below.

## Verified against C - no concrete defect

**Constants:** IV words in Rust `SM3_IVA..IVH` are in C macro order and match the standard GM/T 0004-2012 values; header macros themselves were not provided. All 64 `K` values match the C `K[64]` list sequentially, including the repeated `0x9d8a7a87...` tail segment.

**Compression:** `FF1/FF2/GG1/GG2`, `P0` rol 9/17, `P1` rol 15/23, and `R` rol 12/7, `ss1/ss2`, `d+=FF+ss2+(w1^w2)`, `h+=GG+ss1+w1`, then `b=rol9`, `f=rol19`, `h=P0(h)` match in `r1/r2`. All 64 call sites match the C permutation cycle `a,b,c,d,e,f,g,h` / `d,a,b,c,h,e,f,g` / `c,d,a,b,g,h,e,f` / `b,c,d,a,f,g,h,e`, with `K[0..63]`, `r1` for 0-15 and `r2` for 16-63. Each Rust call passes the 8 variables exactly once, by-value vs `&mut` disjoint, matching C macro lvalues.

**Message expansion:** `I(i)=get_unaligned_be32`, `W1(i)=W[i&15]`, `W2(i)=P1(W[i&15]^W[(i-9)&15]^rol15(W[(i-3)&15]))^rol7(W[(i-13)&15])^W[(i-6)&15]` match. Rust pre-evaluating `t1/t2` is equivalent to C macro re-evaluation: `W1(i)` slot `i&15` is distinct from `W2(i+4)` write slot `(i+4)&15`, and `I` writes are to distinct slots.

**State update:** `state.h[0..7] ^= a..h` matches.

**Update buffering:** `partial=bytecount%64`, `bytecount+=len` (Rust `wrapping_add`), `partial+len>=64` path, partial-block fill/process, `nblocks=len/64`, remainder to `buf[partial]` with `partial=0` after block processing, all match C `sm3_update`, including exact-fill and `len==0` cases.

**Padding/length boundaries:** `bitcount=bytecount<<3`, `buf[partial++]=0x80`, `partial>56` extra block, zero to byte 56, BE64 length at 56..64 match C `__sm3_final`:
- 55: 55->56, not >56, one final block.
- 56: 56->57 >56, pad/process, second length block.
- 63: 63->64 >56, empty pad/process, second length block.
- 64: `%64==0`, 0->1, padding-only final block.
57-62 behave as 56; 0 as 64.

**Byte order:** Input `from_be_bytes`, output `to_be_bytes`, length `to_be_bytes` match `get_unaligned_be32`, `put_unaligned_be32`, `cpu_to_be64`.

**GPL exports / metadata fields:** `sm3_init`, `sm3_update`, `sm3_final`, `sm3` are `#[no_mangle] extern "C"` and `export_c_symbol_gpl!`, matching the four C `EXPORT_SYMBOL_GPL` symbols. `module!` license `"GPL v2"` and description `"SM3 library functions"` match C `MODULE_LICENSE`/`MODULE_DESCRIPTION`. `sm3_final` zeroes the whole context size; `sm3_blocks_generic` zeroes `W`, matching C `memzero_explicit` intent.

## Residual risks / unverified
- **Uncertainty:** `struct sm3_ctx`/`sm3_block_state` layout and `SM3_IVA..` macro values are in the unprovided header; Rust `#[repr(C)]` layout/order appears to match the conventional header, not proven from provided evidence.
- **Uncertainty:** Makefile composite object name and arch objects not provided; Rust `name: "libsm3"` must match the composite target (e.g. `libsm3.o`) in the full patch, otherwise `MODULE_NAME` mismatch. See MAJOR-1.
- **Uncertainty:** `kernel::export_c_symbol_gpl!` and `module!` semantics for the target kernel version not provided.
- Preconditions are the same as C and assumed: `nblocks>=1` in `sm3_blocks_generic` (C do-while/Rust loop both invalid for 0, callers guard), no `partial+len`/`bytecount<<3` overflow from valid API use, non-null/non-overlapping buffers. Rust `copy_nonoverlapping` vs C `memcpy` overlap is UB in both contracts.
