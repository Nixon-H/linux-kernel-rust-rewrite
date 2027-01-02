# LINU-3 — Genuine Rust batch 1: drivers/base + drivers/input

## Outcome

Converted 6 integrated byte-exact transcriptions to genuine source-level Rust
under `capy/genuine-batch-1`, each with a kbuild warning-free compile against
the reconstructed Linux 7.3.7 tree (baseline-137 config), oracle symbol/undefined
parity, and zero panic/unwrap relocations:

- `drivers/base/container.c` (patch `0270`)
- `drivers/input/input-compat.c` (patch `0271`)
- `drivers/base/syscore.c` (patch `0272`)
- `drivers/base/driver.c` (patch `0273`)
- `drivers/base/map.c` (patch `0274`)
- `drivers/base/transport_class.c` (patch `0275`)

Each unit has evidence under `evidence/<unit>-genuine-20270102/` and updated
entries in `data/current-verified-manifest.json` and `IMPLEMENTATION_LOG.md`.
Also created `MIGRATION_SPEC.md`, `MIGRATION_STATE.json` and
`PHASE_A_RECONSTRUCTION.md`.

## PR

https://github.com/Nixon-H/linux-kernel-rust-rewrite/pull/9

## Needs

No blocker. Remaining genuine conversions in `drivers/base` and `drivers/input`
follow the same recipe.

## Cost

Single cloud VM, no additional threads or machines. One 162 MB upstream tarball
cached under `.cache/linux-7.3.7.tar.xz`; reconstructed tree and oracle build
under `~/.capy/work`.

## Lesson

The binding helper includes (`<linux/container.h>`, `<linux/syscore_ops.h>`,
the local input-compat header) must be appended in the same patch as the Rust
unit, and bindgen must be re-run through `make O=<build> LLVM=1 rust/kernel.o`.
Rust's `usize` mappings for C `unsigned long` and the `c_char` handling from
`kernel::ffi` are the two API mismatches that surface first when adapting
upstream signatures.
