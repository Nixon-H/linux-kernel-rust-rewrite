# Linux 7.3.7 137-row baseline reconstruction evidence

Date: 2026-12-21 UTC. All compilation and QEMU execution was performed in the Devin-cloud environment, not on the maintainer's local machine.

This checkpoint validates reconstruction and narrow x86-64 runtime behavior of the existing 137 verified inventory rows. It is not a full-kernel completion claim, not evidence that every verified artifact was linked or exercised, and not evidence for configurations or architectures outside the recorded scope.

## Inputs and reconstruction result

- Upstream tarball: Linux 7.3.7, sha256 `c4cbb90c12f90d59e49320b9ab0b5e7b7de0c15dd56ede5bc0c81ba16b30e59d`.
- Machine manifest: `data/baseline-137-manifest.json`, sha256 `af9b140ce9f17cd9a59821d6132e5617c7082802be63a9336b5ef990ed82be98` at the time of this checkpoint.
- Patch series: 101 entries, ending with `0130-once-kthread-lifetime-fix.patch`.
- Inventory rows represented: 137.
- Unique canonical Rust artifacts: 136 (the bsearch source and header rows intentionally share one implementation artifact).
- Integration-control files verified byte-for-byte: 53/53.
- Migrated upstream C sources verified absent outside the explicit decompressor boundary: 134/134.
- Explicit decompressor-boundary files verified byte-for-byte against the tarball: 2/2 (`lib/ctype.c`, `lib/cmdline.c`).
- Reconstruction status: `PASS` (`reconstruction-summary.json`).

The historical series is evidence-bearing but is not a clean quilt series. Seven patches have overlapping insertion anchors and produce expected rejects:

- `0107-min-heap-rust.patch` -> `rust/bindings/bindings_helper.h.rej`
- `0109-int-log-int-pow-memregion-rust.patch` -> `lib/math/tests/Makefile.rej`
- `0110-nh-chacha-block-rust.patch` -> `rust/bindings/bindings_helper.h.rej`
- `0111-crypto-utils-memneq-chacha-rust.patch` -> `rust/bindings/bindings_helper.h.rej`
- `0114-polynomial-kunit-rust.patch` -> `lib/math/tests/Makefile.rej`
- `0123-ts-bm-rust.patch` -> `lib/Makefile.rej`
- `0124-ts-fsm-rust.patch` -> `lib/textsearch_rust.rs.rej`

`tools/reconstruct_baseline.py` preserves those rejects per patch, copies canonical artifacts after patching, applies the small deterministic integration repairs, and verifies artifact, control-file, deletion, patch-failure, and boundary hashes. This makes the reconstruction defect explicit instead of hiding it behind manual edits.

## Defects found and corrected during this audit

1. **btree helper linkage defect.** The original btree integration placed helpers in the always-linked `rust/helpers/radix_tree.c` object while `btree_rust.o` was correctly conditional on `CONFIG_BTREE`. With the exact baseline configuration, helpers referenced undefined `btree_alloc`/`btree_free` and `.tmp_vmlinux1` did not link. Patch `0129-btree-helper-config-guard.patch` guards those helpers with `CONFIG_BTREE`. The earlier successful boot had masked this defect by a temporary forced-`obj-y` test deviation.
2. **Decompressor-boundary restoration defect.** The first reconstruction helper selected the first tarball member ending in `/lib/cmdline.c`, which is the MIPS firmware file, rather than the root-relative generic `lib/cmdline.c`. The tool now selects the shallowest unambiguous root-relative member and verifies exact sha256/size for both boundary files. The correct generic cmdline sha256 is `ab8dea19d720ea8ea974a090e63f927ac7f8d2a37241732875b8b5abbbf1083e`; ctype is `1675d7654e76e66979b031d05570f73438f1f3808fca8c6f1d51274181ad2d59`.
3. **once KUnit task-lifetime race.** The once contention test used `kthread_stop` after contender threads could already have exited. Upstream documents that callers must keep the task alive in that case; intermittent QEMU runs showed a null dereference in `kthread_stop`. Patch `0130-once-kthread-lifetime-fix.patch` takes an extra task reference immediately after creation and releases it through `kthread_stop_put`. Independent review found the reference ordering correct and balanced.

## Clean build evidence

Toolchain recorded in `build.log`:

- `rustc 1.100.1 (20ddd0171 2026-11-25)`
- `rustfmt 1.11.0-stable (20ddd01716 2026-11-25)`
- `clang version 23.1.7` (`6532c21545b74e8dbc62183785d397da73e2442e`)
- `bindgen 0.72.1`

Build results:

- Clean out-of-tree build of the reconstructed source completed with `BUILD_RC=0`.
- Warning-count scan of `build.log`: 0 `warning:` lines.
- Error-count scan of `build.log`: 0 `error:` lines.
- `build.log` size/sha256: 56,794 bytes, `cc69320f0e7738039cd9306df11798ffa9d2833637b61b697a2a3bbfaad01c6d`.
- Resulting `bzImage` sha256 in the cloud build: `0e555992ab4896e88c6a50af29c7ea8b9235ddf7266e0d1f9bd6b29d2b271b4f`.
- Recorded config size/sha256: 59,445 bytes, `d03e234a9717a7f3814b57353f20df397534e0636ed638f38964f86a5b2b33de`.

## QEMU/KUnit evidence

Three independent QEMU boots of the same reconstructed `bzImage` were run at `-smp 2` with the recorded initramfs. Every boot:

- printed `INITRAMFS_ALIVE` exactly once;
- printed `INITRAMFS_TESTS_COMPLETE` exactly once;
- completed 91 top-level passing suites;
- aggregated 531 pass / 0 fail / 6 skip / 537 total;
- passed `once_rust` 3/3;
- had zero occurrences of `Kernel panic`, `BUG:`, `WARNING:`, `Oops`, `not ok`, `Call Trace`, `RIP:`, or `general protection`.

Boot log hashes:

1. `qemu-boot1.log`: 71,624 bytes, sha256 `0ab8711b4349bf06f4bc00250a2940a9b21350f90702a4e64407c80d17c89f4e` (preserved here).
2. boot 2: 71,577 bytes, sha256 `6562c7a979bc7cfa3fad3bd011bde7c830d244ff951661e088f0bd28d27195c4` (cloud evidence only).
3. boot 3: 71,624 bytes, sha256 `534340e95d67dfcc819fb259f302702ed6c7448e15cab35f6903179cf537c55c` (cloud evidence only).

## Configuration and coverage limitations

The exact reconstructed configuration has `CONFIG_RUST=y`, `CONFIG_KUNIT=y`, `CONFIG_SMP=y`, and `CONFIG_NR_CPUS=2`. `CONFIG_MPILIB`, `CONFIG_BTREE`, `CONFIG_TEXTSEARCH`, and `CONFIG_MIN_HEAP` are not enabled. Consequently this boot did not exercise those implementations.

Object coverage in the clean exact build is recorded in `object-coverage.txt`:

- 136 unique row-derived object targets;
- 89 objects present after the ordinary build;
- 47 objects absent because their configuration or consumer path is not enabled in this exact configuration.

Object presence means compilation in this configuration; it does not by itself prove runtime execution or linkage into every final image. The 47 absent objects include most MPI, textsearch, several crypto, min-heap, btree, and libgcc-style arithmetic objects. Prior per-file forced-link evidence remains important for those files, but it must not be misrepresented as exact-baseline runtime coverage.

`lib/ctype.c` and `lib/cmdline.c` remain as exact upstream C bytes only because x86's separate pre-boot decompressor textually includes them. They are not linked as kernel-proper `ctype.o`/`cmdline.o` fallbacks. `CONFIG_RANDOMIZE_BASE` is not enabled in this configuration, so that decompressor inclusion path is not runtime-exercised here.

Twelve verified rows still have canonical-target versus actual-artifact naming divergence (primarily flat `kernel-rust/lib/crypto-mpi-*` names, `crypto-arc4`, and the shared bsearch artifact). The manifest records exact source/artifact/integrated-path hashes. This is traceability debt, not missing implementation evidence, but it should be normalized deliberately rather than by broad renaming.

## Reproduction commands

On a Devin-cloud Linux/x86-64 worker with the pinned tarball, LLVM/Rust toolchain, QEMU, busybox, and repository checkout:

```sh
python3 tools/reconstruct_baseline.py \
  --tarball /path/to/linux-7.3.7.tar.xz \
  --repo /path/to/linux-kernel-rust-rewrite \
  --manifest /path/to/linux-kernel-rust-rewrite/data/baseline-137-manifest.json \
  --output /path/to/reconstructed-baseline \
  --force

tools/build_baseline_kernel.sh \
  /path/to/reconstructed-baseline \
  /path/to/build \
  evidence/baseline-137/config \
  2 >build.log 2>&1

tools/run_baseline_qemu.sh \
  /path/to/build/arch/x86/boot/bzImage \
  qemu.log 60 1024 2
```

`RUST_LOG` is deliberately unset during builds because it contaminates bindgen output in this environment.
