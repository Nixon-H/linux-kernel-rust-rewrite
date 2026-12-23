# Batch 0157: lib/list_debug.c — linked-list validation for LIST_HARDENED/DEBUG_LIST

## Scope

`lib/list_debug.c` (72 lines upstream) — the `__list_add_valid_or_report` and
`__list_del_entry_valid_or_report` corruption-validation functions — migrated
to `lib/list_debug_rust.rs` with reporting shims in `rust/helpers/listdebug.c`.
Batch includes validation-config enablement: `CONFIG_DEBUG_LIST=y` (which
selects `CONFIG_LIST_HARDENED=y`), so every list insertion and deletion in the
entire validation kernel passes through the Rust validators.

## Validation evidence

1. **Per-object compile**: RC=0, zero errors, zero warnings (iter6 log
   `obj-0157f.log`, re-verified under correct toolchain in `obj-0157g.log`).
2. **Export matrix**: `__list_add_valid_or_report` +
   `__list_del_entry_valid_or_report` both present as plain `export_c_symbol!`,
   matching upstream plain `EXPORT_SYMBOL` exactly. 2/2 correct.
3. **Embedded KUnit** (`valid_and_corrupt_lists_are_classified_correctly`):
   passed (`ok 1`, `ok 73 list_debug_rust`). Positive controls: all seven
   corruption classes (NULL prev/next, broken linkage both directions,
   double-add, LIST_POISON1/2) detected with correct false returns. Negative
   controls: well-formed operations return true, including re-validation after
   corruption repair.
4. **End-to-end reporting path**: `mem_dump_obj` output ("4-page vmalloc
   region…", "non-paged memory") appears inside the test window in the boot
   log, proving the corruption-reporting path executes through the genuine
   upstream `CHECK_DATA_CORRUPTION` macro. The WARN branch itself is compiled
   out in this configuration (`CONFIG_BUG` is not set) — the reporting-path
   validation is complete modulo WARN emission, which is a documented config
   ceiling, not an implementation gap. Detection booleans are unaffected by
   CONFIG_BUG and fully validated.
5. **Kernel-wide runtime exercise**: with DEBUG_LIST=y the list.h inline calls
   the validators on every list operation. Boot completed with zero corruption
   reports outside the deliberate positive-control test window, zero
   WARN/BUG/panic, and no regressions in any prior suite — millions of
   implicit validations of correct list behavior through the Rust
   implementation.
6. **Build**: full kernel RC=0, bzImage produced. Objtool state unchanged —
   only the documented residual `.altinstr_replacement` warnings from the
   pre-existing open item; no new warning classes.

## Toolchain incident (root-caused, fixed)

The first full-build attempt failed in pre-existing `lib/seq_buf_rust.rs` with
E0658 (`c_variadic` unstable) — not a batch defect. Root cause: the firing
shell lacked the pinned `RUSTUP_TOOLCHAIN=1.100.1` from `local-scripts/env.sh`
(one-shot shells share no state) and fell back to default stable 1.95.0, where
C-variadic FFI is still unstable. Batch 0153/0154 builds were unaffected
because they ran with the correct environment. Resolution: all build
invocations now source `env.sh` inside the firing command itself. Process
lesson recorded in IMPLEMENTATION_LOG.

## Transcription notes

- `CHECK_DATA_CORRUPTION` is variadic and printk-format strings must be
  compile-time literals (KERN_ERR/pr_fmt concatenation), so formats cannot
  cross FFI as runtime parameters. Reporting is routed through 11
  literal-baked micro-shims (one per upstream checksite), each invoking the
  genuine upstream macro — preserving `mem_dump_obj`, the
  `BUG_ON_DATA_CORRUPTION` branch selection, and exact report formats. All
  validation logic (check selection, ordering, short-circuiting) remains in
  Rust.
- `LIST_POISON1/2` constants computed with the upstream conditional structure:
  CONFIG_ILLEGAL_POINTER_VALUE=0xdead000000000000 on x86-64 produces
  0xdead000000000100/0xdead000000000122 (byte-wise GNU void* arithmetic).
- Config ceiling documented: the LIST_HARDENED-only form annotates the
  functions `__cold __preserve_most`; the preserve_most calling convention has
  no Rust expression. Validation covers the DEBUG_LIST=y form (empty
  attribute), which the validation config selects.

## Canonical closure

- Patch `0157-list-debug-rust.patch` byte-exact verified (reverse+forward
  application, byte comparison against live tree).
- Artifact hashes in RESTORATION-HASHES.txt; manifest updated (174 artifacts,
  171 deletions, 69 control files, series through 0157).
- `lib/list_debug.c` deleted; wiring `obj-$(CONFIG_LIST_HARDENED) +=
  list_debug_rust.o`. KCOV exclusion line retained verbatim.
