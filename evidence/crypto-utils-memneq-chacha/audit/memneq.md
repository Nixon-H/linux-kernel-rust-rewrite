## Verdict

**No concrete BLOCKER / MAJOR / MINOR defect found in the provided
`memneq` C→Rust source comparison.**

This is a source-only audit. No compilation, execution, disassembly,
`Makefile`/`Kconfig`, macro definition, or ChaCha source was provided
or validated here. KUnit was ignored per instruction.

## Evidence checked

- **Dispatch:** C `__crypto_memneq: switch(size){case 16:…default:…}`
  vs Rust `match size {16=>__crypto_memneq_16,_=>__crypto_memneq_generic}`.
  Identical. `#[inline(never)]` vs C `noinline` at source level.
- **Generic word loop:** C `#if CONFIG_HAVE_EFFICIENT_UNALIGNED_ACCESS
  while(size>=sizeof(unsigned long)) get_unaligned…OPTIMIZER_HIDE_VAR`
  vs Rust `#[cfg(CONFIG_HAVE_EFFICIENT_UNALIGNED_ACCESS)]
  while(size>=size_of::<c_ulong>()) read_unaligned…optimizer_hide_var`.
  Same condition, order, increments, remainder handling.
- **Generic byte loop:** C `while(size>0) *(u8*)a^* (u8*)b` vs Rust
  `while(size>0) read(pa) as c_ulong ^ read(pb) as c_ulong`.
  Zero-extension gives identical low-byte result and exact return value.
  Covers `size==0` (no deref/add), non-multiple-of-word, and cfg-off cases.
- **`_16` ulong path:** C `sizeof(ulong)==8`: offsets 0,8 vs Rust
  `size_of::<c_ulong>()==8`: `read_unaligned` at 0,8, early `return`.
  Semantically identical to C fall-through to `return neq`.
- **`_16` uint path:** C `else if sizeof(uint)==4`: offsets 0,4,8,12 vs
  Rust `else if size_of::<c_uint>()==4`: same offsets, `c_uint as c_ulong`
  zero-extension matches C `unsigned int`→`unsigned long` conversion.
- **`_16` byte path:** C unrolled bytes 0–15, executed when cfg-off or
  neither size condition holds, vs Rust identical unrolled 0–15 fall-through.
  No missing/duplicate offset found.
- **ABI widths:** C `unsigned long/unsigned int/size_t/const void*` vs
  Rust `c_ulong/c_uint/usize/*const c_void`, `extern "C"`, `#[no_mangle]`.
  Matches on Linux LP64/ILP32 at source level.
- **Alignment/aliasing:** C `get_unaligned` vs Rust `read_unaligned`
  for word/uint; `read(*const u8)` for bytes. No references to `a`/`b`
  are created; overlapping `a==b` reads are read-only in both.
- **Constant-time, source level:** No branch/early-exit depends on
  compared bytes in either. Loops/dispatch depend only on `size`;
  `size_of` branches are compile-time constants. Hide-var is after
  every OR in both. Rust uses volatile load/store to the local `neq`
  instead of C `OPTIMIZER_HIDE_VAR` asm; volatile accesses cannot be
  eliminated/skipped per iteration at source/IR level.

## Residual risks — unverified, not concrete defects

1. **ChaCha block/XOR: not auditable.** No ChaCha C or Rust was
   provided, despite being in scope. No claim is made about
   `chacha_block`/`chacha_xor`, rounds, state, counter, or XOR behaviour.
2. **Export flavour unverified from evidence.** C:
   `EXPORT_SYMBOL(__crypto_memneq)` (non-GPL). Rust:
   `kernel::export_c_symbol!(__crypto_memneq)`. Macro definition was
   not provided, so `__ksymtab` flavour/namespace/modversions generation
   is **uncertain** here. If that macro were GPL-only, this would be a
   BLOCKER; that is not established by the snippet alone.
3. **Module/composite metadata unverified.** No `Makefile`/`Kconfig`
   diff provided: composite object name (`crypto_lib_utils`), built-in
   vs module, Rust-object integration, and module license metadata
   cannot be checked.
4. **Constant-time at binary level unverified.** No LLVM IR/disassembly
   or timing evidence provided. Source is branchless w.r.t. data and
   uses a volatile barrier, but compiler transformation to a
   data-dependent branch/early-exit memcmp, and microarchitectural
   effects, were not validated.
5. **Cfg generation unverified.** Mapping of
   `CONFIG_HAVE_EFFICIENT_UNALIGNED_ACCESS` to Rust `--cfg` was not
   provided. A wrong mapping would still be functionally correct here
   (`read_unaligned`/byte fallback are correct on any arch), affecting
   performance only — but this was not build-tested.
6. **Target ABI/build unverified.** No 32-bit, 64-bit, BE/LE, or LTO
   build evidence provided for `c_ulong`/`c_uint`/`usize` widths,
   `#[inline(never)]` enforcement, or `optimizer_hide_var`
   `&mut`→raw-volatile provenance under Miri/UBSan.
7. **Edge-case contract ambiguity.** `size==0` with null pointers
   performs no dereference in either implementation, matching C
   behaviour in practice; Rust safety wording (“valid for reads of
   `size` bytes”) is stricter than that case. No code defect found,
   but the contract was not formally verified.