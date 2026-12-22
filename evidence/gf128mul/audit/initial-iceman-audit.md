## Verdict

**ACCEPT WITH MINOR ISSUES**

No arithmetic, control-flow, endianness, ABI-layout, allocation-failure-path, or export-surface mismatch was found against the shown C/header for the validated x86-64 built-in generic software scope. The main problems are a Rust-doc/null-handling contract mismatch, raw-pointer/reference hygiene issues, and a few kernel-Rust integration/compile-form items that are not verifiable from this file alone.

## Line-by-line / block evidence

### Scope / assumptions
- `1-24`: Scope notes are accurate and appropriately narrow (generic software only; no arch acceleration/FIPS/module-init/non-x86 validation/perf parity claim). The binding-availability note is honest and does not invent a fallback allocator.
- Not validated here: actual compilation in the target tree, KUnit execution, or non-x86 behavior.

### ABI/layout/type mapping
- `31-40` `Be128` (`#[repr(C)]`, `u64 a,b`): matches `be128 { __be64 a; __be64 b; }` layout/width/field order. `Copy/Clone` is harmless.
- `44-52` `Le128`: matches `le128 { __le64 a; __le64 b; }`.
- `54-60` `Gf128mul64kTable { t: [Be128; 256] }`: matches anonymous `struct { be128 t[256]; }` layout.
- `62-68` `Gf128mul64k { t: [*mut Gf128mul64kTable; 16] }`: matches `struct { ... } *t[16];` as an array of 16 pointers. Layout is ABI-compatible for the C use.
- `26-29`: `core::mem`, `core::ptr`, `kernel::bindings` are plausible; `kernel::bindings` path is tree-dependent (not proven by this audit).

### Constants / tables / arithmetic
- `70-92` `xda_be`/`xda_le`: bitwise expressions match the C macros exactly (`0x4380..0x0087` and `0xe100..0x01c2`).
- `94-105` `make_gf128mul_table_be` + `static GF128MUL_TABLE_BE`: equivalent to `static const u16 gf128mul_table_be[256] = gf128mul_dat(xda_be);`. Const initialization is fine.
- `107-112` `gf128mul_mask_from_bit`: matches C `((s64)(x << (63 - which)) >> 63)`. Integer widths are correct (`u64` input/result, `i32 which`, `u32` shift). Rust `i64 >>` is arithmetic, as required. Call sites only use `which=0` and `which=63`, so shift range is valid.

### Helper semantics
- `114-124` `be128_xor`: reads both operands into locals, then writes XOR result. This preserves C semantics and is alias-safe for `r == p` / `r == q`.
- `126-142` `gf128mul_x_lle`: matches header inline exactly (`from_be`/`to_be` correspond to `be64_to_cpu`/`cpu_to_be64`; `_tt` mask and shifts match).
- `144-160` `gf128mul_x_bbe`: matches header inline exactly.
- `185-197` `gf128mul_x8_lle_ti`: matches C static function (`xda_le(b & 0xff)`, shifts, BE conversions).
- `199-211` `gf128mul_x8_bbe`: matches C static function (BE table lookup by `a >> 56`).

### Exported function bodies
- `162-183` `gf128mul_x8_ble`: signature/ABI matches `void gf128mul_x8_ble(le128 *r, const le128 *x)`. Body matches C exactly (LE loads/stores, BE reduction table `GF128MUL_TABLE_BE[a >> 56]`).
- `213-287` `gf128mul_lle`:
  - `226-231`: zeroed stack array of 19 `Be128`s and manual 32-byte alignment (`2 * sizeof(Be128)`) match C's `array[16 + 3] = {}` and `PTR_ALIGN`.
  - `233-244`: `p[0] = *r` and generation of `p[2,4,6,8,10,12,14]` via `gf128mul_x_lle` match C loop `i < 7`.
  - `246`: `ptr::write_bytes(r, 0u8, 1)` is equivalent to `memset(r, 0, sizeof(*r))`.
  - `248-283`: byte load `b[15 - i]` and the 8 constant-time XOR selections use the same masks/offsets as C (`0x80->0`, ..., `0x01->14`; odd "NOP" slots are zero because array is zeroed). Loop termination after 16 bytes and `gf128mul_x8_lle_ti(r)` only between bytes match C.
  - No table lookup on secret-dependent `ch` is introduced; the C timing-invariant pattern is preserved.
- `313-399` `gf128mul_init_64k_bbe`:
  - `320-331`: `kzalloc(sizeof(Gf128mul64k), GFP_KERNEL)` and null return on failure match C.
  - `333-351`: per-table `kzalloc` loop; on partial failure calls `gf128mul_free_64k(t)` and returns null, matching C. This is safe because `t` was zeroed, so unallocated entries remain null.
  - `353-366`: `t->t[0]->t[1] = *g`; then powers `j=1,2,4,8,16,32,64` produce indices 2..128 via `gf128mul_x_bbe`, matching C.
  - `368-396`: combination fill and cross-table propagation loops match C's control flow exactly (including the `i` increment/break placement and `j=128 >>= 1` propagation from `i-1` to `i`).
  - `398`: returns `t`.
- `401-434` `gf128mul_64k_bbe`:
  - Reads input bytes as `u8` from `a` (`ap[15]` down to `ap[0]`), accumulates into stack `r[0]`, then stores back to `*a`. This matches C and correctly handles the in-place update.
  - Indexing (`t->t[i]->t[ap[15-i]]`) matches C.

### Sensitive zeroization / allocation behavior
- `333-351`, `320-331`: allocation failure behavior matches C (null on top-level failure; cleanup and null on partial failure).
- `291-311` `gf128mul_free_64k`: uses `bindings::kfree_sensitive` for every table and the top-level object, matching C's sensitive-zeroization/free intent. No plaintext table data is manually retained after free.
- **Minor issue (contract/UB):** `295-297`/`304-309` dereference `t` unconditionally (`(*t).t[...]`), but the safety doc at `293-295` states "`t` must be null or ...". C does not accept null either (`t->t[i]` dereferences). The doc should not claim null is accepted unless code checks for null. As written, following the Rust doc can cause a null dereference/UB.

### Export surface / symbol form
- `183`, `289`, `311`, `399`, `434`: exported symbols are exactly the C-exported set: `gf128mul_x8_ble`, `gf128mul_lle`, `gf128mul_free_64k`, `gf128mul_init_64k_bbe`, `gf128mul_64k_bbe`. No extra exports.
- **Integration/compile uncertainty (not proven):** `kernel::export_c_symbol!(...)` is tree/macro-form dependent. C uses `EXPORT_SYMBOL(...)` (non-GPL). The exact Rust macro name/namespace and GPL-vs-non-GPL semantics must match the target kernel Rust tree.
- `bindings::kzalloc` / `bindings::kfree_sensitive` / `bindings::GFP_KERNEL` (`320-326`, `335-341`, `305`, `308`): plausible but binding-name/type availability is target-tree dependent; the file already notes this as an integration blocker.

### Rust hygiene / minor code issues
- `419-429`, `247-283`: uses `&r[0]` / `&mut r[0]` / `&(*(*t).t[i]).t[idx]` reference casts from raw dereferences. Prefer `core::ptr::addr_of!` / `addr_of_mut!` in kernel Rust to avoid creating intermediate references during raw-pointer traversal. Low risk here because objects are valid plain data, but avoidable.
- `233`: `ptr::write(p, *r)` copies by value (fine for `Copy` `Be128`); `ptr::read(r)` would be the more explicit raw-pointer read idiom. Semantically equivalent.
- `1`: SPDX is GPL-2.0-or-later, consistent with the source file's "GPLv2 or later" notice. The C file also contains module metadata (`MODULE_LICENSE/description`) not represented here; omission is not a semantic translation bug for this function file, but module wiring must exist elsewhere.

### KUnit tests
- `436-473`: tests cover only `xda_be`, `xda_le`, table consistency, and `gf128mul_mask_from_bit` edge values. They are not wrong and do not claim full validation.
- **Integration/compile uncertainty (not proven):** `#[kunit_tests(name = "gf128mul")]` / `#[test]` macro form is kernel-Rust-tree specific; exact attribute/macro spelling may differ.

## Missing/invented semantics check
- No placeholders, TODOs, stubbed algorithms, or invented fallback allocators.
- No behavior outside the requested generic software scope is added.
- The only invented contract is the null-accepting `gf128mul_free_64k` safety comment (`293-295`), which is inconsistent with both the implementation and C behavior.

## Required fixes before calling it fully strict-clean
1. Make `gf128mul_free_64k` null handling and documentation consistent: either reject null in docs (matching C) or add an explicit `if t.is_null() { return; }`.
2. Confirm/adjust `export_c_symbol!`, bindings names/types, and KUnit macro forms to the exact target kernel Rust tree.
3. Prefer `addr_of!`/`addr_of_mut!` over reference-casts when forming pointers into raw dereferenced structs/arrays.