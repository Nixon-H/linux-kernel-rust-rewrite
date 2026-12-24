# Batch 0188 printf_kunit — continuation surface

## State at consolidation

- Harness foundation COMPILE-VALIDATED zero-error zero-warning in
  lib/tests/printf_kunit_rust.rs (220 lines, unwired — no Makefile entry,
  C source intact)
- scanf half CLOSED audit-clean as batch 0187

## What the foundation contains (validated machinery)

1. do_test — upstream six-check validation core exact: return-length,
   before-buffer canary (memchr_inv PAD_SIZE), zero-size write check,
   NUL-termination, beyond-NUL canary, beyond-buffer canary, content memcmp.
   Canary layout exact: test_buffer = alloced_buffer + PAD_SIZE, total
   BUF_SIZE + 2*PAD_SIZE.
2. test_passes — the C-variadic __test exact: four passes (full BUF_SIZE,
   random truncation get_random_u32_inclusive(1, elen+1), size 0, kvasprintf
   allocation path with elen+1 memcmp including NUL). VaList::clone per pass
   reproduces the exact upstream va_copy discipline — va_list ownership
   lesson: vsnprintf CONSUMES the passed VaList (drop = va_end per kasprintf
   precedent); never drop() after passing.
3. get_random_u32_inclusive composed from exported __get_random_u32_below
   with exact rejection-free width semantics.
4. suite_buffers_init composition with TOTAL_TESTS static.

## Case transcription roadmap (28 upstream cases)

SIMPLE (no fixtures — transcribe first):
- test_basic, test_number, test_string — pure format-string validation
- null_pointer, error_pointer, invalid_pointer — constant expectations
  (ZEROS/ONES 64-bit constants; PTR/PTR_STR/PTR_VAL_NO_CRNG exact)

MEDIUM (global-state reads):
- hash_pointer — needs kunit_skip machinery when CRNG uninitialized:
  INVESTIGATE skip semantics first (kunit_try_catch_throw); alternative
  documented adaptation: treat skip as early-return pass with documentation.
  no_hash_pointers static read — bindings has it.
- kernel_ptr — kptr_restrict static (bindings has it); case analysis exact
- symbol_ptr — empty upstream, trivial
- struct_resource, struct_range — struct resource layout from bindings

DEEP (fixtures — last):
- addr, escaped_str, hex_string, mac, ip4, ip6, uuid — socket/inet layouts
- dentry — dentry/vfsmount construction fixtures (deepest)
- struct_va_format, time_and_date, struct_clk, bitmap, netdev_features,
  flags, errptr, fwnode_pointer, fourcc_pointer

## Machinery notes

- test() macro composition: elen = strlen(expect) — use CStr byte count.
- Variadic promotion: SAME VarargPromote discipline as scanf batch —
  narrow types promote to c_int at variadic call sites. printf's %hh*
  tests DEPEND on exact promotion — never pass u8/i8/u16/i16 directly.
- test_hashed macro: snprintf to buf FIRST (direct variadic snprintf call),
  then test(buf-content, fmt, p) — two-layer validation.
- Registration: literal fn expansion per batch-0184 lesson; flattened
  non-parameterized (printf has no parameterized cases).
- kunit_skip UNRESOLVED — decide during hash_pointer transcription.

## Wiring sequence when cases complete

1. Makefile: printf_kunit.o → printf_kunit_rust.o
2. Delete lib/tests/printf_kunit.c
3. Canonical artifact kernel-rust/lib/tests/printf_kunit.c.rs
4. CONFIG_PRINTF_KUNIT_TEST=y already set in build config
5. Compile gate → build gate → filtered boot printf* → full boot → closure
