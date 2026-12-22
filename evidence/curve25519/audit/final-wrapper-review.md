## Scope

Audited only the provided Rust wrapper against the provided upstream C and the provided validation evidence. No tools were used and no build/runtime validation was performed by me. The following are treated as **documented scope exclusions** (not implementation defects in this batch): generic-software-only path (no x86 BMI2/ADX/Ever64 arch fast path, no other arch dispatch), static-branch/module init/exit behavior, non-x86 builds, and performance parity.

## Evidence-based comparison

### Constants / layout
- Upstream: `curve25519_null_point` / `curve25519_base_point` are `static const u8[32]` with `__aligned(32)` (`{0}` and `{9}`) (C lines 23-24).
- Rust: `#[repr(align(32))] struct Aligned32([u8; 32])` with `CURVE25519_NULL_POINT` all-zero and `CURVE25519_BASE_POINT` starting with `9` followed by zeros (Rust lines 23-30).
- Match: size, alignment, and contents match.

### Exported ABI / symbols
- Upstream exports two `bool __must_check` functions via `EXPORT_SYMBOL(curve25519)` / `EXPORT_SYMBOL(curve25519_generate_public)` (C lines 46-66).
- Rust exports `#[no_mangle] pub unsafe extern "C" fn curve25519(...) -> bool` and `...curve25519_generate_public(...) -> bool` with `kernel::export_c_symbol!` for both (Rust lines 74-89, 92-115).
- Parameter ABI matches C array-parameter decay (`*mut u8` / `*const u8`, 32-byte contract). Rust `bool` return is the expected C ABI bool in this environment; provided evidence reports exact plain exports once each in `Module.symvers`.
- `__must_check` is not represented in Rust; this is a compile-time annotation difference only, not an ABI/export defect.

### Control flow / semantics
- `curve25519`: both call arch/generic scalar-multiply helper, then return `crypto_memneq(result, null_point, 32)` (C lines 52-59; Rust lines 81-89). Same return meaning (non-null => true).
- `curve25519_generate_public`: both reject all-zero secret by `!crypto_memneq(secret, null_point, 32)` returning `false` before public-key generation, then compute basepoint multiplication and return non-null result (C lines 61-72; Rust lines 98-115). Early-return-before-write behavior matches.
- `unlikely()` hint is omitted in Rust (Rust line 99-106); no semantic change.

### Helper / FFI bindings
- Rust binds `curve25519_generic(mypublic, secret, basepoint)` as `extern "C"` with raw pointers (Rust lines 33-39), matching the C generic call shape used by the wrapper.
- Rust implements `crypto_memneq` as a thin wrapper over `extern "C" fn __crypto_memneq(*const c_void, *const c_void, usize) -> c_ulong`, returning `!= 0` (Rust lines 41-53). This matches the C wrapper's nonzero-means-different contract and the upstream usage. The symbol-name/signature binding is an assumption, but the provided compile/KUnit evidence is consistent with it.
- `curve25519_arch` / `curve25519_base_arch` always call `curve25519_generic` (Rust lines 55-72). This is the documented generic-only scope exclusion, not a divergence from the selected non-arch C path.

### Safety
- All pointer-taking/FFI functions are `unsafe` and FFI calls are inside `unsafe` blocks (Rust lines 49-53, 62-71, 81-115). No null-pointer checks are added; this matches upstream's contract. No Rust-side aliasing/safe-reference assumptions are introduced.

### Tests (wrapper-level)
- RFC 7748 section 6.1 vectors 1 and 2 are exercised through both exported functions, including shared-secret equality (Rust lines 143-199). Hardcoded expected values match the standard RFC 7748 vectors.
- Null-secret rejection and null-basepoint behavior are covered (Rust lines 201-225).
- Determinism/consistency is covered (Rust lines 227-255).
- Minor test gap: `null_secret_rejected` asserts only `!ok` (Rust lines 201-210) and does not assert that `pubkey` remains unchanged; the wrapper itself does return before `curve25519_base_arch` (Rust lines 99-108), so this is a test weakness, not an observed wrapper defect.
- Minor test gap: `basepoint_and_consistency` checks determinism but not a known-answer basepoint multiplication output.

### Metadata / out-of-scope C module behavior
- Upstream C contains `MODULE_LICENSE/DESCRIPTION/AUTHOR` and conditional `curve25519_mod_init_arch` subsys init/exit (C lines 74-96). The Rust file has SPDX/copyright and no module/init metadata. Given the stated scope excludes static-branch/module init behavior and provided build/export evidence passes, this is not counted as a blocking wrapper defect for the audited batch; it remains a visible file-level difference from the standalone C source.

## Defects / residual risk

- **Blocking correctness/ABI/export/helper/safety defect within stated scope:** none identified from the provided source and evidence.
- **Minor issues (non-blocking):**
  1. `__must_check` and `unlikely()` hints are not preserved (annotation/optimization-hint only).
  2. `null_secret_rejected` test does not verify the output buffer is unmodified on rejection (wrapper logic is correct by inspection).
  3. Basepoint test lacks a known-answer expected public key; it only proves determinism.
  4. Direct `__crypto_memneq` symbol binding is an implementation assumption (validated by provided evidence, but less abstract than the C inline wrapper name).

## Verdict

**ACCEPT WITH MINOR ISSUES**