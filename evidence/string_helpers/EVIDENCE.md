# Evidence — lib/string_helpers.c pure-Rust migration (batch 0147)

## Artifact

- Canonical: `kernel-rust/lib/string_helpers.c.rs`
- sha256: `eb3375047be5705bbb244d6c3389a9456c8b3b3fe4df5d6512f7a630c04b94ff` (45,670 bytes)
- Migration helper: `rust/helpers/string_helpers.c` sha256 `03dc31fa05de134f6fc1eb27d1a9445b4394a915bac9fec434987936b819083c` (3,192 bytes)
- Byte identity between canonical artifact, VM integration copy, and the exact binary-tested artifact verified by hash before evidence writing.

## Scope

Complete 1:1 migration of upstream `lib/string_helpers.c` (Linux 7.3.7, 1,047 lines):
`string_get_size` (Napier reduction, remainder rounding, unit tables), `parse_int_array` family,
`string_unescape` state machine with all four unescape classes, `string_escape_mem` with all six
escape classes and exact write-if-in-bounds/always-advance accounting, the `kstrdup_quotable`
allocation family (plain/cmdline/file/and_replace), `kasprintf_strarray`/`kfree_strarray`/
`devm_kasprintf_strarray`, `skip_spaces`/`strim`, `sysfs_streq`, `match_string`/`__sysfs_match_string`,
`strreplace`, `memcpy_and_pad`, and the CONFIG_FORTIFY_SOURCE-gated fortify diagnostics.
No C fallback implementation, no C export shim, no module metadata.

## Export matrix (binary-verified in Module.symvers)

Unconditional: 12 plain EXPORT_SYMBOL (`string_get_size`, `parse_int_array`, `parse_int_array_user`,
`string_unescape`, `string_escape_mem`, `skip_spaces`, `strim`, `sysfs_streq`, `match_string`,
`__sysfs_match_string`, `strreplace`, `memcpy_and_pad`) + 7 EXPORT_SYMBOL_GPL (`kstrdup_quotable`,
`kstrdup_quotable_cmdline`, `kstrdup_quotable_file`, `kstrdup_and_replace`, `kasprintf_strarray`,
`kfree_strarray`, `devm_kasprintf_strarray`) — exact upstream match. The 4 fortify exports are
correctly absent under the validation config (CONFIG_FORTIFY_SOURCE=n) and cfg-gated in the artifact
exactly as upstream's `#ifdef CONFIG_FORTIFY_SOURCE` section.

## Build validation

Final build #22: zero errors, zero warnings, rc=0, bzImage ready. The artifact compiles through the
ordinary unconditional `obj-y` link path. 4,025 rust_helper symbols resident in vmlinux; zero undefined
references at link.

## Runtime validation (QEMU/KUnit, final binary)

- Embedded `string_helpers_rust` suite: pass:9 fail:0 skip:0 — covers skip_spaces/strim trimming,
  sysfs_streq newline semantics (including embedded-newline negatives), match_string/__sysfs_match_string
  indices and n-limiting, strreplace in-place replacement, memcpy_and_pad copy/pad/truncation branches,
  parse_int_array count-layout and ENOENT path, strarray allocation/contents/free, kstrdup_quotable
  hex-escaping and null-input path, escape/unescape roundtrip through ESCAPE_SPECIAL/UNESCAPE_SPECIAL.
- Unmodified upstream consumer harness `string_helpers` (lib/tests/string_helpers_kunit.c, enabled via
  CONFIG_STRING_HELPERS_KUNIT_TEST=y for validation): pass:4 fail:0 skip:0 — test_get_size formatting
  vectors, test_upper_lower, test_unescape, test_escape upstream matrices unchanged.
- Aggregate boot: 257 suite-result rows, 1695 pass / 0 fail / 28 skip (same counting methodology as
  batch 0146's 253 rows / 1669 pass — the +26 pass delta equals exactly the 13 new tests x2 nested-row
  duplication). Zero `not ok` lines, zero kernel panics, zero BUG:, zero WARNING:.

## Independent post-correction reviews

Three independent reviewers (iceman-contributor-free) audited the exact final artifact against upstream:
- revB (escape/unescape state machines, flag constants): NO FINDINGS
- revA: one valid exactness improvement (parse_int_array count arithmetic consistency — applied before
  final validation; behaviorally identical for all reachable inputs) plus one false positive
- revC: one false positive (same shared-helper-unit misunderstanding)
Full adjudication in `audit-adjudication.md` with empirical link evidence for the false positives.

## Not claimed

CONFIG_FORTIFY_SOURCE=y runtime fortify-diagnostic execution (validation config has FORTIFY off; the
section is compile-validated only through the cfg gate), 32-bit/non-x86 runtime, lockdep configurations,
fuzzing, performance parity, get_options range-expansion inputs beyond the comma-list matrix exercised.

## Rolling reconstruction proof (post-commit, canonical a340f44)

`reconstruct_baseline.py` against the committed 118-patch series: **status PASS** —
165/165 artifact rows verified, 69/69 control files verified, 162/162 deleted C sources
verified, zero errors; observed patch failures exactly equal the eight documented historical
anomalies (0107/0109/0110/0111/0114/0123/0124/0132). Machine summary:
`reconstruction-0147-summary.json`.
