# Evidence: bindings/foundation surface repair (`0132`)

## Scope and status

`kernel-integration/linux-7.3.7/0132-bindings-foundation-surface.patch` is a
non-migration infrastructure repair. It does **not** migrate any upstream C
file and must not increment the verified migration count. Its purpose is to
close a small, curated set of missing primitive binding/helper surfaces needed
by subsequent strict migrations.

The patch changes only Rust support infrastructure:

- `rust/bindings/bindings_helper.h`
- `rust/helpers/helpers.c`
- `rust/helpers/fs.c`
- `rust/helpers/list.c`
- `rust/helpers/page.c`
- `rust/helpers/slab.c`
- new `rust/helpers/kdev_t.c`
- new `rust/helpers/rtc.c`
- new `rust/helpers/tty.c`

## Canonical hashes

- patch SHA-256: `55ac079a798755ab9dd588099c22ccad98b8cfd729de997526a3c2a6f73f0a96`
- full-build log SHA-256: `c240c156ef078438760efcc8af7939e28ce2e5a6184cf756afd0e910097d876d`
- QEMU boot log SHA-256: `3d50ed32c48eb300d9c97dde328f13335541c579b93dfe2c3a464d50d61c21d4`
- patch-apply log SHA-256: `5b9586a647e664d0defe75a9e23e671eb291e0b10edaa5d9faf3fdabcd4b8088`
- reconstruction-diff SHA-256: `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855` (zero bytes)
- validated probe bzImage SHA-256: `8dd263cd354998707d46d422c38c5a35986c6d420ea10116d730e75091de2a39`

The corresponding raw logs are retained beside this file:

- `build.log`
- `qemu-boot1.log`
- `patch-apply.log`
- `reconstruction.diff`

## Stage 1: structural/binding verification

The final generated surface was measured with `tools/audit_binding_surface.py`
against the exact generated `bindings_generated.rs` and
`bindings_helpers_generated.rs` from the validated probe build.

Final surface counts:

- constants: 25,010
- functions: 10,352
- statics: 747
- types: 5,292

Curated seed/failure-ledger gaps:

- before repair: 22 missing
- after repair: 17 present, 5 missing

Now present as generated binding/helper functions, types, or statics:

- `MAJOR`, `MINOR`
- `S_DT`
- `cyclecounter`
- `hid_driver`
- `hlist_del_init`
- `i_size_read`
- `input_dev`
- `is_leap_year`
- `kobj_probe_t`
- `kvmalloc_array`
- `page_folio`
- `remove_inode_hash`
- `sysctl_perf_event_paranoid`
- `tty_kref_get`, `tty_kref_put`
- `user_regset`

Still missing and explicitly deferred:

- `__warn_printk` (arch/config-dependent warn machinery)
- `arch_spinlock` (must not be de-opaqued casually)
- `c_long` (a report/type-mapping item, not a kernel API migration)
- `tty_struct.legacy_mutex` field access (needs deliberate tty locking design)
- `tty_struct.termios` field access (needs deliberate tty projection/accessor design)

The machine-readable report is `data/binding_surface_report.json`.

## Stage 2: build and runtime verification

A full x86-64 LLVM kernel build of the probe tree completed with:

- return code 0
- zero `warning:` lines
- zero compiler error lines
- `bzImage` produced successfully

The validated kernel was booted under the repository's existing narrow QEMU
initramfs harness:

- `INITRAMFS_ALIVE`: present once
- `INITRAMFS_TESTS_COMPLETE`: present once
- top-level suites: 91
- KUnit aggregate: 531 pass / 0 fail / 6 skip / 537 total
- failure-pattern scan: zero matches for kernel panic, `BUG:`, `WARNING:`,
  `Oops`, `not ok`, `Call Trace`, `RIP:`, or general-protection text

The QEMU wrapper's outer process timeout returned 124 even though both boot
and test-completion markers were present; the audit script treated this as a
successful narrow boot because completion was proven from the log rather than
from process exit status.

## Stage 3: independent review and adjudication

The exact final patch was independently reviewed read-only. The reviewer found
no blockers and no major findings. Every helper was confirmed to dispatch to
the real upstream inline/macro rather than reimplementing its guards or
arithmetic.

All concrete findings and their adjudications are recorded in
`audit-adjudication.md`. The required outcome is:

- acceptable as non-migration infrastructure;
- no patch change is mandatory;
- limitations must be documented rather than hidden.

External Tinsel review could not be used because OpenRouter now reports that
`stealth/tinsel-alpha` has no provider. DeepSeek verification could not be used
because the OpenCode organization reports its monthly usage limit reached.
Those service outages are recorded here rather than silently treated as
successful independent reviews. The review used for acceptance was a separate
read-only audit process with exact final patch bytes and exact upstream header
copies.

## Semantic review summary

Verified exact passthrough/helper behavior:

- `i_size_read`: exact const-correct inline dispatch.
- `remove_inode_hash`: dispatches to upstream inline, preserving its
  unhashed/fake-node guard.
- `S_DT`: numerically exact mode-to-dirent shift.
- `hlist_del_init`: dispatches to upstream inline rather than duplicating list
  poisoning/reinitialization logic.
- `page_folio`: exposes the non-const `struct page *` to `struct folio *`
  `_Generic` arm.
- `kvmalloc_array`: dispatches to the public upstream macro, preserving
  multiplication-overflow checking and allocation hooks.
- `MAJOR`, `MINOR`, `MKDEV`: exact device-number shifts/masks/composition.
- `is_leap_year`: exact leap-year arithmetic.
- `tty_kref_get`: exact null-tolerant upstream inline passthrough.

## Required limitations and hazards

These limitations are accepted explicitly:

1. Under partition-sensitive allocation configurations, `kvmalloc_array`'s
   allocation token/callsite attribution collapses to the common C helper
   location rather than each eventual Rust caller. Correctness is unchanged;
   partition/profiling granularity is reduced. This matches the existing
   primitive-helper trade-off in the tree but must not be misrepresented as
   perfect attribution.
2. `tty_kref_get` inherits the upstream contract that the caller must already
   hold sufficient locks/counts so its existing reference cannot disappear.
   Rust users must repeat that contract in safety documentation; the helper
   cannot enforce it.
3. `linux/bug.h` may expose `__warn_printk` only on architectures/configurations
   using the `__WARN_FLAGS` warn machinery; that symbol is not yet repaired or
   promised cross-platform.
4. Heavy bindgen inputs such as `perf_event.h`, `input.h`, `hid.h`, and
   `tty.h` are configuration- and architecture-sensitive. x86-64 baseline
   validation is evidence for this baseline, not a universal all-config proof.
5. Only the non-const `page_folio` conversion arm is exposed. Const callers
   need a separately reviewed helper.
6. The binding include file already contains migration-appended includes that
   are not globally alphabetically sorted. The new includes follow the existing
   appended integration style; no broader reordering is attempted here.
7. Validation proves baseline compilation/linking/boot compatibility of the
   primitive surface. It does not prove eventual semantic correctness of future
   consumers; each consumer still requires its own three-stage migration
   validation.

## Reconstruction evidence

Applying `0132-bindings-foundation-surface.patch` to the pre-patch
reconstructed tree and comparing all nine touched Rust-infrastructure paths
produced a zero-byte diff. The empty diff file and patch-apply log are retained
here.

The full rolling reconstruction auditor was then extended to treat `0132` as
the eighth documented overlapping-anchor patch (the bindgen include hunk overlaps
with earlier migration-appended include anchors). With deterministic include
repairs recorded explicitly, end-to-end reconstruction of the 142-row plus
foundation state passed:

- 103 patches
- 142/142 artifact rows
- 59/59 control files
- 139/139 deleted upstream C sources
- 2/2 decompressor-boundary files
- zero reconstruction errors
- rolling summary SHA-256 `13bd07c9b89d156bb705d29436725b9a704ecad66f18f6418bdcea1249f60fe9`
- rolling patch-log SHA-256 `0cfcc77782bbb01a53e4b3e5a7aef68b76801b5a3c617d364a7b0f2793c047e4`

The rolling summary/log are retained as `rolling-reconstruction-summary.json`
and `rolling-patch.log`.

## Acceptance statement

Accepted strictly as binding/foundation infrastructure. This patch repairs
primitive interfaces needed by later migrations. It does not represent a Linux
C source file migration, does not remove any upstream implementation, and does
not increase the verified migration count.
