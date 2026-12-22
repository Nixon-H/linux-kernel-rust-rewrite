## Verdict

**REJECT**

The wrapper captures the core control flow, but it has blocking interaction-surface/compile issues (export mechanism, missing module metadata, and reimplemented memneq helper instead of upstream helper binding).

## Evidence-based findings

### 1) Compile validity
- **Likely compile/blocking issue:** `export_symbol!(curve25519);` and `export_symbol!(curve25519_generate_public);` are used (lines 90, 112) but no such kernel Rust macro is imported/defined in this draft. `use kernel::prelude::*;` (line 14) is not evidence that this macro exists. This is not the C `EXPORT_SYMBOL()` mechanism and is unlikely to compile/export as intended.
- **Likely compile/blocking issue:** KUnit wiring is unverified/nonstandard on its face: `#[kunit_tests(curve25519_rust)]` and `#[test]` (lines 114, 140, 175, 209, 221, 238) have no shown import/supporting macro contract in this file. I cannot claim build failure without compilation, but the symbols/macros are not evidenced.
- **No validation performed:** I did not compile or run this code.

### 2) Exact export macros/types
- **Mismatch:** Upstream exports with `EXPORT_SYMBOL(curve25519);` / `EXPORT_SYMBOL(curve25519_generate_public);` (C lines 60, 72). Rust draft uses `export_symbol!` (Rust lines 90, 112), which is not an exact equivalent and is not evidenced as the kernel Rust export facility.
- **Type/ABI caution:** Rust returns `bool` from `extern "C"` functions (lines 75-79, 94-97). Rust `bool` is commonly C-FFI compatible with C `_Bool`, but the draft does not use an explicit kernel/C FFI bool type/binding. This is a minor ABI-surface uncertainty, not a proven mismatch.
- **Missing attribute parity:** Upstream declares `__must_check` (C header lines 20-23, 25-28; C defs 50-54, 62-65). No Rust equivalent is represented; not ABI-breaking, but not exact API annotation parity.

### 3) Upstream helper semantics (`crypto_memneq` / `__crypto_memneq`)
- **Fail (blocking for requested semantics):** The draft reimplements `crypto_memneq` locally (Rust lines 40-51) instead of calling the upstream helper (`crypto_memneq` from `crypto/utils.h`, used by C lines 58-59, 66-68, 71). This does not satisfy “use of upstream helper semantics”.
- The local implementation is a simple bytewise XOR/OR accumulator returning `diff != 0` (lines 43-50), which matches the high-level “different?” result for 32 bytes, but it is not the upstream helper and does not prove identical constant-time/wording/arch-helper semantics or future helper changes.
- No `__crypto_memneq`/`crypto_memneq` extern binding is present.

### 4) Null-point behavior
- **Matches core logic:** `curve25519()` computes then returns `crypto_memneq(mypublic, CURVE25519_NULL_POINT, 32)` (Rust lines 81-89), matching C (C lines 56-60).
- **Matches core logic:** `curve25519_generate_public()` rejects an all-zero secret by checking memneq against null point and returning `false` before writing/computing (Rust lines 98-105), matching C (C lines 66-70) except missing the `unlikely()` hint.
- **Minor behavior gap:** On secret-null rejection, C/Rust both avoid writing `pubkey`; the test only asserts `!ok` (Rust lines 209-218) and does not assert `pubkey` remains unchanged.

### 5) Arch scope
- **Not 1:1 with upstream wrapper scope:** Upstream selects arch implementation when `CONFIG_CRYPTO_LIB_CURVE25519_ARCH` is enabled and otherwise uses generic wrappers (C lines 25-47), and includes arch init/exit hooks (C lines 76-93). The Rust draft hardcodes generic-only paths (`curve25519_arch` / `curve25519_base_arch` always call `curve25519_generic`, Rust lines 53-66) and explicitly disclaims arch acceleration (lines 9-12). This is a functional scope reduction, not an equivalent wrapper.

### 6) Module metadata
- **Missing:** Upstream provides `MODULE_LICENSE("GPL v2")`, `MODULE_DESCRIPTION("Curve25519 algorithm")`, `MODULE_AUTHOR(...)` (C lines 95-97) and conditional `subsys_initcall/module_exit` (C lines 76-93). The Rust draft has only SPDX/copyright comments (lines 1-12) and no module registration/metadata/init/exit surface.

### 7) Static alignment
- **Acceptable:** `#[repr(align(32))] struct Aligned32([u8; 32])` with `static CURVE25519_NULL_POINT` and `static CURVE25519_BASE_POINT` (Rust lines 18-25) matches the upstream 32-byte aligned static arrays (C lines 22-23).

### 8) ABI bool/pointer signatures
- **Pointer signatures match expected C ABI shape:** Both exported functions take `(*mut u8, *const u8, *const u8)` / `(*mut u8, *const u8)` and `curve25519_generic` is declared as `extern "C"` with matching pointer args and no return (Rust lines 27-33, 75-79, 94-97). This matches the C pointer-level ABI.
- **Bool return ABI is plausible but not explicitly pinned to kernel helper type:** see section 2.
- **No null-pointer/safety contract changes visible:** functions remain `unsafe extern "C"` and dereference/call through raw pointers as in C.

### 9) KUnit correctness
- **Positive:** RFC 7748 Section 6.1 vectors are encoded correctly in structure (Alice/Bob keygen + shared secret equality) (Rust lines 140-207). The selected constants match the expected RFC 7748 test vector values shown in the test literals.
- **Positive:** Null-basepoint test checks both return value `false` and all-zero output (Rust lines 221-235), which matches the intended null-point result.
- **Positive:** Determinism/consistency smoke test is reasonable (Rust lines 238-269).
- **Minor gap:** Null-secret test does not assert the output buffer is unmodified (Rust lines 209-218).
- **Framework uncertainty:** The KUnit macro/attribute usage is not evidenced against the target kernel Rust test API (lines 114-140). Correctness of test *logic* is mostly fine; correctness of test *wiring* is unverified.

## Required fixes before acceptance
1. Replace local `crypto_memneq` with a binding/call to the upstream kernel helper (`crypto_memneq`/`__crypto_memneq` as appropriate for the target kernel API) and preserve its semantics.
2. Use the actual kernel Rust symbol export mechanism equivalent to `EXPORT_SYMBOL` (or document/prove the macro used), not an unevidenced `export_symbol!`.
3. Add the missing module metadata and required arch init/exit behavior (or explicitly gate/split scope so the wrapper is not presented as equivalent when arch/module hooks are required).
4. Confirm/adjust FFI bool type to the kernel’s expected C bool ABI/type.
5. Confirm KUnit macro wiring against the target kernel Rust framework; optionally strengthen the null-secret test to assert no output write.