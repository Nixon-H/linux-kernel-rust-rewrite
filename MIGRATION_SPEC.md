# Rust migration specification

This file records the quality gates for the Linux 7.3.7 -> Rust migration and
is the operational reference for phase accounting in `MIGRATION_STATE.json`.

## Phases

- **Phase A — reconstruction**: reconstruct the migration tree from pristine
  linux-7.3.7.tar.xz by applying `kernel-integration/linux-7.3.7/series` with
  `patch -p1 -N --fuzz=5`; configure with `evidence/baseline-137/config` and
  `make O=<build> LLVM=1 olddefconfig`.
- **Phase B — transcription inventory**: units are recorded in
  `data/current-verified-manifest.json`.
- **Phase C — genuine source-level conversion**: replace byte-exact object
  transcriptions with source-level Rust that implements the upstream C logic.
- **Phase D — oracle parity**: compare `nm`, `nm -u`, export metadata and
  `objdump -d` against a C oracle built from pristine source with the same
  configuration.
- **Phase E — evidence**: one directory per unit under
  `evidence/<unit>-genuine-YYYYMMDD/` with `EVIDENCE.md`.
- **Phase F — integration**: each unit gets a patch under
  `kernel-integration/linux-7.3.7/` using the next free number and is appended
  to `series`; the matching artifact is replaced under `kernel-rust/`.
- **Phase G — reporting**: update `MIGRATION_STATE.json`,
  `data/current-verified-manifest.json` and `IMPLEMENTATION_LOG.md`.


## 1:1 source-level C-to-Rust port rule

Every pending kernel-runtime C file must be migrated as a genuine 1:1
source-level C-to-Rust port that preserves behavior, data layouts, ABI/FFI,
memory and ownership semantics, concurrency, error handling, config-dependent
behavior, and subsystem integration. Wrappers, C delegation, stubs, empty
modules, and object transcriptions are not acceptable.

## Unit gate

A unit is accepted only when all of the following hold:

1. Genuine source-level Rust — no byte-exact object transcription and no
   `global_asm` of compiled C function bodies.
2. Warning-free kbuild compile for the active baseline-137 configuration.
3. Oracle symbol, undefined-symbol, export and disassembly parity.
4. Zero panic/unwrap relocations.
5. Evidence written and manifest/log/state updated.
