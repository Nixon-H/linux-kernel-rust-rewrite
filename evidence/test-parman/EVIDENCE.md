# Batch 0162 — lib/test_parman.c migration evidence

## Scope
- Upstream `lib/test_parman.c` migrated as `lib/test_parman_rust.rs`; canonical artifact `kernel-rust/lib/test_parman.c.rs`.
- Config `CONFIG_TEST_PARMAN` already `=y`; Makefile wiring switched to `test_parman_rust.o`.

## Validation
- Object compile: RC=0, zero errors, zero warnings (E0428 module-type/struct name collision fixed by renaming module type to `TestParmanModule`; unused-mut corrected).
- Full kernel build: RC=0; objtool `.altinstr_replacement` count 7 — within documented residual range (6-7), no new batch-attributable warnings.
- QEMU/KUnit boot validation:
  - `test_parman: Priority array check successful` printed twice (init-level final validation exactly as upstream).
  - `ok 1 upstream_parman_lsort_passes` — full deterministic random run executed, runtime 29.88s (2,097,152-budget operation mix) with exact final arrangement validation: gaplessness, nondecreasing priority order, exact per-item index equality, used-count equality, trailing-unused < resize step.
  - `ok 42 test_parman_rust`, `ok 94 parman_rust` embedded harness suites pass.
  - Zero `not ok` lines whole boot; zero panic/BUG/WARN; 792 total pass lines; no regressions in sibling suites.

## Transcription notes
- Test state embeds 128 priority objects + 8192 item objects in one zeroed allocation, exactly as upstream.
- Module params via kernel crate (`run_budget` omitted — compile-time constant upstream-consistent).
- Resize callback: `krealloc` with zero-fill of extension only; `new_count == 0` treated as success before null test; move callback: memmove + memset of source range.
- ERR_PTR/PTR_ERR machine-word semantics implemented explicitly (sign-extended errno; IS_ERR top-4095 range) — initial inverted arithmetic caught and fixed at desk-check.
- Error reporting uses explicit failure counters surfaced through KUnit, not invisible WARN paths (CONFIG_BUG unset in validation config).

## Artifact hashes
- integrated `lib/test_parman_rust.rs` sha256: `a5728020005bde99ce28b7e196a520d1be18d578ba6b4846aef2880138af026c` (pre-closure canonical copy identical bytes)
- patch `0162-test-parman-rust.patch` verified byte-exact forward and reverse, including deletion/restoration of `lib/test_parman.c` and creation/removal of the Rust artifact.
