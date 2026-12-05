# bitmap migration evidence

`lib/bitmap.c` is migrated to pure Rust in `kernel-rust/lib/bitmap.c.rs`. This validates one newly counted migration.

## Implementation boundary

All bitmap word iteration, masking, shifting, cutting, logic operations, weight calculations, set/clear ranges, zero-area search, remap/bitremap logic, NUMA-only onto/fold logic, allocation/devm lifetime logic, and arr32/arr64 width-conditional conversions are Rust. There is no C fallback bitmap implementation and no C export shim. Upstream `lib/bitmap.c` is removed by the patch. The implementation depends on the already migrated Rust `find_bit` symbols for the same upstream primitive operations that C `bitmap.c` obtains from `find_bit.o`; this is dependency reuse, not a C fallback. Allocation uses the existing primitive-only kmalloc-array-node binding.

## Independent review and disposition

Independent chunked Tinsel audits are preserved in `audit/`. They found real defects in the foreign draft/candidate, including hard-coded 64-bit word assumptions, hard-coded allocation element width, invented module metadata/init artifacts, missing/incomplete 32-bit arr64 transcription, incorrect width gating, extra export metadata for upstream-unexported `bitmap_onto`/`bitmap_fold`, and a 32-bit-only KUnit arr32 compile hazard. These were corrected before final validation: word size now derives from `usize`/`c_ulong`, allocation uses `size_of::<c_ulong>()`, module artifacts are removed, arr32 is 64-bit-only, arr64 is 32-bit-only, `bitmap_onto`/`bitmap_fold` emit no `EXPORT_SYMBOL` metadata, and the arr32 test is width-gated.

The core shift/cut audit returned CLEAN for its region. The focused tail verification found no valid-input BLOCKER/MAJOR logic divergence, with its only uncertainty being whether the NUMA wrapper was cfg-gated; the final source explicitly contains `#[cfg(CONFIG_NUMA = "y")] mod numa_impl` and therefore resolves that packet-visibility uncertainty. A second full-tail review reported two alleged defects, but both were objectively refuted by upstream evidence. Final independent adjudication (`audit/bitmap-tail-adjudication.md`) explicitly rejected both alleged defects and returned **CLEAN** for the visible tail; arr32/arr64 and devm coverage comes from the separate contiguous tail verification. The false-positive allegations were:

1. It assumed `___GFP_ZERO_BIT` was `0x100`; upstream defines the enum bit index as 8 and `___GFP_ZERO` as `BIT(___GFP_ZERO_BIT)`, and the generated Rust binding value is 8. Thus `1u32 << ___GFP_ZERO_BIT` is exactly the upstream mask.
2. It claimed upstream computes `bitmap_weight(new)` before zeroing `dst`; upstream lines zero `dst` before computing the weight, exactly as the Rust does.

DeepSeek Flash verification remains unavailable because the shared OpenRouter account previously rejected the runner's completion budget with HTTP 402. This is disclosed rather than misrepresented; completed independent verification is Tinsel static review plus upstream-oracle runtime validation. Remaining minor review notes concern invalid or undefined inputs (for example zero fold size, impossible allocation-scale bitmap sizes, null/out-of-contract buffers, or overflow-check behavior on inputs already outside the upstream contract).

## Validation performed

- Correct LLVM/Clang kernel toolchain (`CONFIG_CC_IS_CLANG=y`, `CONFIG_LD_IS_LLD=y`).
- Final full build `build.log`: zero errors and zero warning lines; `bzImage` build `#20` completed.
- QEMU reached `INITRAMFS_ALIVE` and `INITRAMFS_TESTS_COMPLETE` in `qemu.log` under the final corrected source.
- Unchanged upstream `test_bitmap` passed all 391544 tests.
- Embedded KUnit `bitmap_rust` passed 6/6.
- Failure scan count for WARNING/BUG/Oops/panic/not-ok/positive-failing-KUnit patterns: 0.
- Exact x86-64 export matrix in `module-symvers.txt`: all 32 applicable upstream exports are present; `bitmap_from_arr64`/`bitmap_to_arr64` are correctly absent on 64-bit; no forbidden `bitmap_onto`/`bitmap_fold` module exports exist; exactly `devm_bitmap_alloc` and `devm_bitmap_zalloc` are GPL target exports.
- Canonical/tested Rust byte identity: SHA256 `2f73f581b423df28db57b334f78b69ae04f1aca1df369e121b9465985568e9f3` / `2f73f581b423df28db57b334f78b69ae04f1aca1df369e121b9465985568e9f3`.
- Patch SHA256 `080cfd6f3f5650c832f409400843e75bed31ba3f1b160f8cbc238fbec4caa55b`; `kernel-integration/linux-7.3.7/0094-bitmap-rust.patch` reconstructs the tested integration with zero differences; `reconstruction.diff` is empty.

## Explicit limitations

x86-64 QEMU/KUnit evidence only. The CONFIG_NUMA-only `bitmap_onto`/`bitmap_fold` bodies are strict transcriptions but are not runtime-compiled in the recorded non-NUMA configuration. 32-bit arr64 and other non-x86 paths are implemented behind exact width configuration but are not runtime-validated. True multi-core stress, KASAN/KCSAN/lockdep fault injection, broad consumer validation, performance parity, production readiness, and non-x86 validation are not claimed. The foreign bitmap evidence was preserved but never trusted as validation.
