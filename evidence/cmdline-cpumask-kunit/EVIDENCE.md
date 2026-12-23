# Batch 0169 — cmdline_kunit + cpumask_kunit migration evidence

## Scope

- `lib/tests/cmdline_kunit.c` (9 test cases) → `lib/tests/cmdline_kunit_rust.rs`
- `lib/tests/cpumask_kunit.c` (6 test cases) → `lib/tests/cpumask_kunit_rust.rs`
- Makefile wiring switched for both; both configs already `=y`.

## Targets under test

- cmdline validates the migrated `lib/cmdline_rust.rs` (`get_option`,
  `get_options`, `next_arg`, `memparse`).
- cpumask validates the migrated bitmap/find machinery
  (`lib/bitmap_rust.rs`, `lib/find_bit_rust.rs`) through the full header
  inline chain — the deepest static-inline transcription to date:
  cpumask ops → bitmap ops → find bit ops, including exact
  small_const_nbits compile-time dispatch (single-word inline paths for
  compile-time-constant sizes, exported `_find_*` paths for runtime
  sizes, transcribed per-callsite exactly as upstream compiles).

## Validation evidence

- Object compiles: both RC=0, zero warnings.
- Full kernel build: RC=0; zero UACCESS objtool warnings.
- QEMU boot validation (`logs/boot-0169.log`):
  - `cmdline_kunit_rust: pass:9 fail:0 skip:0 total:9` — including the
    quoted-value/bare-quote/mixed-token next_arg regressions and the
    30-vector memparse table with overflow saturation cases.
  - `cpumask_kunit_rust: pass:6 fail:0 skip:0 total:6` — weight/first/
    last/next/iterators/builtin-iterators (incl. cpu_hotplug_disable/
    enable round-trip and runtime dynamic-mask stability).
  - Zero `not ok` lines boot-wide; 662 pass lines.

## Transcription adaptations (documented in artifact headers)

- cmdline: c-string literals for tables; first-byte reads of empty
  strings via first().unwrap_or(0) matching C NUL reads; sprintf through
  the variadic export with explicit C argument promotions; SZ_1T/4T/1P
  as u64 shift literals (absent from u32-typed bindings).
- cpumask: file-scope static masks transcribed as AtomicU64 bit storage
  (single-word in this config) with per-access materialization —
  behaviorally identical in single-threaded KUnit context; suite-init
  idempotent initialization moved to test heads; constant-propagation
  semantics of the always_inline chain transcribed per-callsite
  (`__for_each_wrap` inner searches take small paths for the propagated
  constant size but the exported path for the runtime start operand).

## Closure

- Series patch `0169-cmdline-cpumask-kunit-rust.patch` byte-exact
  verified both directions.
- Manifest: patch_series 139, artifacts 192, deletions 189, control file
  `lib/tests/Makefile` bytes+sha256 refreshed.
