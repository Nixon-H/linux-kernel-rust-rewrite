# Batch 0187 continuation surface — printf_kunit + scanf_kunit validation pair

## Why this batch

Both tests validate the batch-0182 migrated vsprintf/vsscanf implementation.
Both configs already enabled (PRINTF_KUNIT_TEST=y, SCANF_KUNIT_TEST=y).
Migrating them converts circular C-harness validation into genuine zero-C
validation and retires two more C files. Sizes: printf 878 lines/28 cases,
scanf 815 lines/10 cases.

## Machinery surface analysis (complete)

### printf_kunit — the most intricate harness yet

1. **Variadic forwarding two layers deep**: `test()` macro → `__test()`
   variadic → `do_test(..., va_list ap)` → vsnprintf. Precedent COMPLETE:
   batch-0182 kasprintf uses `core::ffi::VaList<'_>` (ABI-exact) with
   `.clone()` as va_copy. Rust C-variadic function definitions are stable
   in the 1.100.1 toolchain.
   - do_test receives VaList by value — clone for EACH of the repeated
     vsnprintf passes (BUF_SIZE, random-truncated, zero-size, kvasprintf).
   - The `test()` macro forwarding: macro_rules expansion instantiates
     concrete FFI calls per call site — variadic promotion discipline:
     Rust integer literals default i32 matching C int; longs/pointers need
     explicit typed expressions at call sites. THE CARE POINT: argument
     types must match what the format string reads.
2. **get_random_u32_inclusive** — inline composition (not a vmlinux
   symbol). Check upstream definition in linux/random.h — composition over
   get_random_u32 or the helper family.
3. **kvasprintf** — migrated batch 0182, exported ✓.
4. **kunit_skip** — REQUIRED here (not just benches): hash_pointer skips
   when no_hash_pointers set; plain_hash_to_buffer skips when crng
   uninitialized (`(____ptrval____)` detection). kunit_skip =
   kunit_mark_skipped + kunit_try_catch_throw — the throw machinery needs
   investigation: check whether kunit_try_catch_throw is an exported
   symbol or inline over longjmp-ish internals. IF too deep: documented
   adaptation — since crng IS initialized at KUnit runtime in practice
   and no_hash_pointers is unset, the skip paths are inert in the
   validation config; transcribe the checks with skip-as-return documented.
5. **memchr_inv** — migrated batch 0186 ✓ (validates the validator).
6. RTC/rtc_time machinery, bitmap, socket/in/in6, property/fwnode — the
   %p spec tests exercise cross-subsystem format handlers (already
   transcribed in the batch-0182 engine): check struct availability in
   bindings for rtc_time, sockaddr variants.
7. total_tests static counter — simple.
8. no_hash_pointers — kernel param, binding static check.

### scanf_kunit — inverse harness (10 cases)

Uses the same test() macro variadic-forwarding pattern calling vsscanf
with input/output buffer verification. Read fully before transcription;
machinery is simpler (no hashing, no skips expected) but check for
bitfield/pointer-input patterns.

## Transcription plan

1. Extract all 28 printf + 10 scanf case bodies completely BEFORE writing
   (the test(expect, ...) invocations are terse but dense — ~400 lines of
   cases in printf alone)
2. Write the harness layer: do_test/__test variadic forwarding exact,
   canary verification exact
3. Write cases in family order; compile-validate incrementally through
   the driver per family
4. Wire both Makefiles, delete both C sources, build, boot
   (`kunit.filter_glob=printf*:scanf*` — verify glob syntax), close

## Hazards

- va_list BY-VALUE in do_test: C array-type parameter decay means the
  caller's cursor is SHARED unless copied — upstream va_copies inside
  do_test for each pass. VaList::clone exact.
- The random truncation pass means each case runs vsnprintf 3+ times with
  different sizes — catch size-boundary defects. Do not skip this pass.
- %p hashing cases are crng-state dependent — the `(____ptrval____)`
  fallback IS a valid upstream outcome; the harness handles it via skip.
  In practice crng is initialized by KUnit runtime in the validation boot.
- integer literal types at variadic call sites: `%llx` cases must pass
  i64/u64 explicitly — i32 default would corrupt the va_arg stream.
