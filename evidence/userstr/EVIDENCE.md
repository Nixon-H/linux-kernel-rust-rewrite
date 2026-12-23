# Evidence: lib/strncpy_from_user.c + lib/strnlen_user.c pure-Rust migration (batch 0153)

Paired batch — the complete user string-access family, reusing the validated copyio
helper layer from batch 0040 (usercopy) plus one new helper file.

## Artifact identity (byte-exact, canonical == tested)
- Rust artifact `lib/strncpy_from_user_rust.rs` — 354 lines, 12,422 bytes
  sha256 `552bdc1aee4819a2bc74e1161edc06abb62d33d6af306d61170211a6606ebf4e`
- Rust artifact `lib/strnlen_user_rust.rs` — 247 lines, 8,406 bytes
  sha256 `91663a788ed4d979410432c0cf276635cea186572e6cb9767f56a2a43c239238`
- Helper file `rust/helpers/userstr.c` — 93 lines, 2,285 bytes
  sha256 `637bd871a610ca7267413989ff1256b694214612b5218c86083fc6ab467adf73`
- Upstream references: `lib/strncpy_from_user.c` (156 lines), `lib/strnlen_user.c` (129 lines),
  both 7.3.7-pristine, both deleted by the patch

## Wiring
- `obj-$(CONFIG_GENERIC_STRNCPY_FROM_USER) += strncpy_from_user_rust.o` (lib/Makefile:241)
- `obj-$(CONFIG_GENERIC_STRNLEN_USER) += strnlen_user_rust.o` (lib/Makefile:242)
- Both configs =y on x86 — objects enter vmlinux through the normal path; full boot coverage applies
- `#include "userstr.c"` added as final line of rust/helpers/helpers.c

## Transcription notes
- x86 `aligned_byte_mask(n) = (1UL << 8*n) - 1` (little-endian form); `find_zero(bits) = __ffs(bits) >> 3`
- `WORD_AT_A_TIME_CONSTANTS = { REPEAT_BYTE(0x01), REPEAT_BYTE(0x80) }` transcribed exactly
- On x86 masked access is the generic null variant (can_do_masked_user_access() false) —
  transcribed faithfully regardless per migration policy
- strncpy_from_user: might_fault + should_fail_usercopy + kasan_check_write(dst,count) +
  check_object_size(dst,count,false) all transcribed (upstream semantics)
- strnlen_user: no might_fault/check_object_size — matching upstream exactly
- strnlen returns 0 on fault (not -EFAULT) — upstream semantics preserved
- EFAULT via bindings (=14); __check_object_size/kasan_check_write/check_object_size
  are not in bindings — routed through the userstr.c helper layer
- Helper reuse: user_read_access_begin/end, unsafe_get_user_ulong, can_do_masked_user_access,
  mask_user_address, might_fault, should_fail_usercopy all reused from validated batch-0040 copyio layer

## Build validation
- Per-object compiles: RC=0, **zero errors, zero warnings** for both objects
- 8 compile iterations; error classes fixed:
  - E0133: crate enforces unsafe_op_in_unsafe_fn — explicit unsafe blocks inside unsafe fns
  - kernel Vec::push requires GFP flags — test data construction switched to fixed arrays
  - unused-import cleanup for the warning-free standard

## Runtime validation (QEMU boot, bzImage #4, 2026-12-23)
- Embedded KUnit `strncpy_from_user_rust`: **4/4 pass**
  roundtrip_exact_lengths_and_content / post_nul_bytes_are_masked_zero /
  count_truncation_returns_count / invalid_user_pointer_faults
- Embedded KUnit `strnlen_user_rust`: **4/4 pass**
  length_includes_nul_across_alignments / no_nul_returns_overlong_marker /
  invalid_user_pointer_returns_zero / nonpositive_count_returns_zero
- Embedded tests use the validated usercopy map_user_memory pattern
  (kunit_get_current_test + kunit_vm_mmap, PROT_READ_WRITE_EXEC, MAP_ANONYMOUS_PRIVATE)
- Regression scan: zero `not ok` tree-wide (637 ok lines), zero panic/BUG/WARNING;
  sibling usercopy_rust 3/3 and upstream usercopy 4/4 still passing;
  iov_iter 17/17, rhashtable, prime suites all green

## Export matrix (binary-verified)
- `strncpy_from_user`: plain EXPORT_SYMBOL — exact upstream
- `strnlen_user`: plain EXPORT_SYMBOL — exact upstream
- `.export_symbol` sections present in both objects with empty license strings (plain form)

## Patch verification
- `kernel-integration/linux-7.3.7/0153-userstr-rust.patch` reverse+forward applied on scratch copies;
  all five affected files byte-exact identical to the validated tree; both upstream deletions correct

## Post-validation audit amendment (2026-12-23)

The original "warning-free" claim covers per-object compile output only. Build-log archaeology later established that the vmlinux objtool pass carried UACCESS warnings for the cross-language user-access helpers (this batch's helpers in the iov/userstr cases; devres is unaffected but was validated in a kernel carrying them). Root cause fixed in patch 0155 (objtool curatorial safe-list); residual altinstr-class analysis warnings documented in REMAINING_ISSUES. Runtime behavior was never defective — fault-injection tests pass under SMAP enforcement in every boot including the original validation. Validation scans now include build-log objtool output.
