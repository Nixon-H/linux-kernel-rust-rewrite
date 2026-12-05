Strict adversarial audit — provided C/header vs Rust snippet only. No build, `modpost`, macro expansion, or KUnit run performed; items depending on target-tree `ffi`/`export`/`kunit_tests` definitions are marked UNCERTAIN. Core algorithm manually traced: wrapping arithmetic, `u32` truncation of `index`, `size-1`, loop/`goto`, `ULONG_MAX` return match C for valid inputs. Blockers below are export/build/test, plus invalid-input divergences noted separately.

## BLOCKER

**B1 [Valid-input deployment] Duplicate/conflicting export flavor, no verified `ksymtab`**
- Evidence: `#[export] pub unsafe extern "C" fn iommu_area_alloc(...)` **and** `kernel::export_c_symbol!(iommu_area_alloc);`
- `#[export]` on the definition and `export_c_symbol!` wrapper are upstream alternatives, not cumulative. Combined: duplicate `export_name`/duplicate `__ksymtab` entry → linker multiple-definition or `modpost` duplicate; or duplicate Rust definition if macro emits a wrapper. UNCERTAIN: expansion not verified in tree, no evidence it is idempotent.
- No evidence in snippet of matching upstream `EXPORT_SYMBOL[_GPL]` semantics, license flag, or `MODVERSIONS` CRC for module users. Ground-truth snippet omits the export line, so GPL vs non-GPL cannot be verified from provided material. Keep exactly one flavor proven to generate the correct `ksymtab` entry.

**B2 [Valid-input test] Tests do not compile as written; 32-bit UB**
- Evidence: `let mut map=[0usize;2]; iommu_area_alloc(map.as_mut_ptr(),128,...)`, `[0usize;4]` with `256`, `[usize::MAX;1]` with `64`. Function expects `*mut c_ulong` (`u64`/`u32` via `core::ffi`), not `*mut usize` — distinct Rust types, E0308 on upstream `ffi` definition. UNCERTAIN only if tree-local `ffi` defines `c_ulong:=usize`.
- Even if coerced: hard-coded bit sizes assume 64-bit words. On 32-bit, allocations are 64/128/32 bits but calls claim 128/256/64 bits → `bitmap_find_next_zero_area_off`/`__bitmap_set` read/write out of bounds. Manual 64-bit trace of expectations is correct; tests are nevertheless unusable/portable-unsafe. Use `[c_ulong; BITS/BITS_PER_LONG]`.

**B3 [Valid-input deployment] No config/build integration in audited material**
- Evidence: single file only; no `mod` declaration in `rust/kernel/lib.rs`, no `#[cfg(CONFIG_IOMMU_HELPER)]`, no Kconfig `depends on RUST` conditional, no Makefile exclusion of `lib/iommu-helper.o` when Rust version selected.
- As presented: orphan file → symbol missing if C removed; or unconditional inclusion → duplicate symbol with C object when `RUST=y && IOMMU_HELPER=y`, stray symbol when `IOMMU_HELPER=n`, broken `RUST=n` build if C removed unconditionally. UNCERTAIN if integration exists outside snippet — none provided to verify.

## MAJOR

**M1 [Invalid-input/UB] Unsafe safety contract incomplete**
- Evidence: doc only says "`map` must point to a writable bitmap of at least `size` bits, with same synchronization as C."
- Omits preconditions actually required by implementation/bindings: `size>=1` (`size.wrapping_sub(1)` wraps `0→MAX` → binding OOB read, same UB as C but undocumented for Rust callers); `boundary_size` non-zero power-of-two; `map` aligned, dereferenceable for rounded-up words read by `bitmap_find_next_zero_area_off`, non-null when `size>1`; exclusivity/synchronization/no concurrent unsynchronized mutation; inherited `align_mask`/`nr`/`start` constraints. Implementation creates no Rust references, so no new aliasing UB for valid C callers — contract, not algorithm, is deficient.

**M2 [Build/Test, UNCERTAIN] KUnit gating/import not proven**
- Evidence: `#[kunit_tests(iommu_helper_rust)] mod tests` with no `#[cfg(test)]`, relying on `kernel::prelude::*` glob + `use super::*`.
- If target-tree macro does not internally `#[cfg(test)]`-gate the module, production build includes test code or fails attribute resolution. Some upstream versions do gate internally — must be verified in tree; no build evidence provided.

## MINOR

**m1 [Invalid-input only] `panic!` vs `BUG_ON`**
- Evidence: `panic!("...boundary_size is not a power of two")` vs C `BUG_ON(!is_power_of_2(...))`. Unreachable for valid power-of-two inputs. For invalid inputs both fatal, but message, location, `CONFIG_BUG` behavior, and panic-handler path differ.

**m2 [Invalid-input only] `nr as c_int` conversion**
- Evidence: `bindings::__bitmap_set(map, index as c_uint, nr as c_int)`. For valid `nr` fitting `int`, identical to C `bitmap_set`. For `nr>INT_MAX`, Rust wrapping vs C implementation-defined conversion (same bit pattern on gcc in practice); negative `len` then passed to binding in both.

**m3 [Maintainability] Direct `__bitmap_set` bypasses `bitmap_set` wrapper**
- Currently identical: upstream `bitmap_set` is a one-line inline to `__bitmap_set`. Fragile if wrapper gains checks; no valid-input divergence today.

**m4 [Test coverage] Valid edge cases untested**
- Present tests (64-bit manual trace): first allocation, one boundary retry with `align_mask=3,shift=7,boundary=8`, full bitmap. Missing: `size=1` (always `-1`), `start>=size`, multiple boundary retries, unaligned `start`+`align_mask`, boundary at end-of-bitmap.