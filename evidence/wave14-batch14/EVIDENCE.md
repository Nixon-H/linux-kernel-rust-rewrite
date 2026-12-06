# Wave-14 evidence — batch-14 150-file draft wave, timeconv verified

## Wave funnel (honest counts)

| Stage | Count |
| --- | --- |
| Draft jobs launched | 150 (50 iceman, 50 beam, 50 eco) |
| Drafts returned READY | 30 (iceman 8, beam 19, eco 3) |
| Drafts staged into the private tree | 27 (iceman + beam; eco drafts not staged) |
| Drafts clean under static export/fallback audit | 23 of 27 |
| Drafts that compiled after the revert loop | **1** |
| Drafts that booted + passed KUnit | **1** (`kernel/time/timeconv.c`) |
| New VERIFIED files | **1** (file 137) |

Draft jobs returning `BLOCKED` rather than code: iceman 42/50, beam 31/50.

Eco endpoint: first run at concurrency 8 returned 3 successes, 42× HTTP 429 and
5× 502; a low-concurrency rerun managed 1 success in 4 attempts (3× 502) before
being stopped. Eco drafts are therefore not part of this build wave.

## Why 26 drafts failed

`batch14-failure-ledger.json` records every staged file and its first rustc
error. Representative classes:

- missing bindings/types: `bindings` module not imported, `cyclecounter`,
  `user_regset`, `page_folio`, `__warn_printk`, `sysctl_perf_event_paranoid`;
- wrong binding surface: no `MAJOR`, no `kvmalloc_array`, `GFP_KERNEL` used as a
  value rather than `kernel::alloc::Flags`;
- tty internals: no `tty_kref_get/put`, no `legacy_mutex` field;
- `module_init!` / `register_sysctl_init` not available as drafted;
- one file failed through a compile error at `kernel/range_rust.rs:9`.

These are model/API errors, not integration harness errors; they stay
NOT_STARTED and are listed in the ledger rather than silently dropped.

## timeconv defects found and fixed

Tinsel's first verdict on the draft found two real issues, both fixed:

1. missing `EXPORT_SYMBOL(time64_to_tm)` — added `kernel::export_c_symbol!`;
2. UB from `&mut *result` on a possibly uninitialized caller `struct tm` —
   replaced with raw-pointer field writes and an explicit uninitialized-memory
   safety contract.

Tinsel also claimed `struct tm.tm_year` is `int`; that was rejected against both
`include/linux/time.h` and the generated binding (`tm_year: c_long`). The final
artifact re-verified as **VERDICT: PASS, CONFIDENCE: high**.

## Gates

- Private tree build: `BUILD=0`, 0 warnings/errors; final `bzImage` sha256
  `7d5d823ba51e3670df1b556ed21ff19070a818313fb14ebc4928525e0a3b147a`.
- KUnit (`kunit.filter_glob=timeconv_rust`): `ok 1 known_dates`,
  `# timeconv_rust: pass:1 fail:0`, `INITRAMFS_TESTS_COMPLETE`.
- Tests: epoch, 2000-02-29, 2024-02-29 12:34:56, negative epoch, offset crossing
  the hour, and 2000-03-01.
- Tinsel final verdict: PASS, high confidence, no defects.
- Patch 0128 reconstructs the Rust file and Makefile and removes the C file
  exactly (`patch_rc 0`, recon OK).

## Artifacts

| Artifact | SHA256 |
| --- | --- |
| `kernel-rust/kernel/time/timeconv.c.rs` | `9fd0876c8a85f8427ee61c267c2eeb30d1460169ce98e8fc0e310f6eb85ac7f6` |
| `0128-timeconv-rust.patch` | `f664de283eb7d7cfe0dfefe7cb15e27c8ccf5ce3625affc910f70d319b534161` |

## Not claimed

- This wave did not build or verify the other 26 drafts.
- No KASAN/KCSAN boot for the batch-14 private tree.
- No 32-bit/non-x86, fuzzing, benchmark or consumer test for `time64_to_tm`.
- The eco pool did not complete; its endpoint failures are recorded above.
