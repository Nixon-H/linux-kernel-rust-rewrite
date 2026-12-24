# Batch 0186 continuation surface — string.c + string_kunit coupled migration

## State at consolidation

- `kernel-rust/lib/string.c.rs` — COMPLETE compile-validated zero-warning
  transcription of the live x86-64 surface, committed as checkpoint
  (unwired). Copy in build tree: `tree/lib/string_rust.rs` (identical).
- `rust/helpers/string.c` — gained `rust_helper_load_unaligned_zeropad`
  (compiles, exported in helpers.o). NOT yet in any closure patch.
- string_kunit.c — NOT yet transcribed. 27 KUNIT_CASEs.

## Critical continuity facts

1. **Toolchain**: authoritative rustc is 1.100.1 — `source
   kernel-build-env/local-scripts/env.sh` (or use the driver, which does).
   Direct make without env.sh silently uses rustup default 1.95.
2. The runtime-symbol lint: `#![allow(suspicious_runtime_symbol_definitions)]`
   + `#![allow(unknown_lints)]` already in the artifact — do not remove.
3. sized_strscpy is in the artifact and passes `#[export]` signature
   verification. The word-at-a-time bit tricks are LE-exact; the zeropad
   load is the documented helper composition (extable cannot be emitted
   from Rust asm).
4. Driver parser fixed (warning-summary double-count). Driver compile gate
   is the authoritative zero-warning check.

## string_kunit transcription analysis (27 cases)

Structure is mechanical: vmalloc/kunit_kzalloc buffers + nested loop
matrices + KUNIT_ASSERT/EXPECT_MSG with printf-formatted messages.

Constants: STRING_TEST_MAX_LEN=128, STRING_TEST_MAX_OFFSET=16.

Cases: memset16/32/64 (arch asm versions — still valid validation),
strlen/strnlen/strchr/strnchr/strrchr/strspn, strcmp/strncmp/strcasecmp/
strncasecmp each ×2 (normal + long_strings variants), strscpy (see below),
strcat/strncat/strlcat, strtomem/memtostr/strends (string_helpers —
already migrated!), plus string_bench_strlen/strnlen/strchr/strrchr
benchmark cases (ktime_get_ns timing — check upstream; benchmarks may be
KUNIT_CASE or separate — verify exact registration).

### Machinery surface gaps to resolve first

- `strscpy()` proper: NOT exported by lib/string.c — it is the inline
  wrapper in include/linux/string.h over sized_strscpy with
  `__must_be_size` compile-time machinery. Check how upstream string.h
  composes it (inline `strscpy(dest, src, count)` calls sized_strscpy
  when count nonzero...); the Rust transcription of the test must either
  compose identically or implement the same wrapper.
- `kunit_kzalloc`: NOT in bindings (only kunit_kfree is). Composition:
  the overflow_kunit batch used rust_helper_kzalloc + manual free; the
  KUnit allocation-tracking semantics (auto-free at test end) need the
  real kunit_kzalloc or documented equivalent. Check if a helper shim
  precedent exists or add one to rust/helpers/kunit.c.
- vmalloc/vfree: shims exist (rust_helper___vmalloc proven in batch 0184).
- memset16/32/64: arch asm — plain externs, check binding/export state.
- KUNIT_ASSERT_EQ_MSG format args: check the Rust kunit macro surface in
  rust/kernel/kunit.rs — the bitops artifact is the proven reference.
- prandom/prandom_u32 for fuzz-style cases — check exact usage in the
  long_strings variants before transcribing.

### Wiring sequence (continuation)

1. Transcribe string_kunit.c → tree/lib/tests/string_kunit_rust.rs
2. Driver compile both artifacts; wire lib/Makefile (string.o removal)
   + lib/tests/Makefile; delete both C sources
3. Enable CONFIG_STRING_KUNIT_TEST=y (currently unset!)
4. Driver build — watch for link surface: any file in the kernel calling
   the string functions links against the Rust objects now
5. Boot validation — STRING tests + boot-wide regression
6. Closure patch covers: lib/string.c deletion + lib/Makefile control +
   lib/tests/string_kunit.c deletion + lib/tests/Makefile control +
   rust/helpers/string.c control + artifact adds
7. Manifest 210 artifacts / 207 deleted / 156 patches / 73 controls
   expected post-closure

### Hazards documented

- LLVM idiom-recognition recursion: volatile rd8/wr8 discipline in the
  artifact prevents LLVM lowering the byte loops back into strlen/memcmp
  calls (which would infinitely recurse). Do not "optimize" them away.
- memcmp's word pass: exact fallthrough semantics — a word mismatch must
  re-scan byte-wise from the mismatching word position, not return a
  word-derived difference.
- sized_strscpy create_zero_mask is applied AFTER prep_zero_mask which is
  identity on LE — do not reintroduce BE logic.
