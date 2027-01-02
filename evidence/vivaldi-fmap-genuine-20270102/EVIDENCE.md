# drivers/input/vivaldi-fmap.c — genuine Rust conversion evidence (2027-01-02)

Artifact: `kernel-rust/drivers/input/vivaldi-fmap.c.rs`
Integrated file: `drivers/input/vivaldi-fmap_rust.rs`
Integration patch: `kernel-integration/linux-7.3.7/0266-vivaldi-fmap-genuine-rust.patch`

## What changed

The byte-exact object transcription (7-byte `.text` global_asm emitting `xor eax,eax; ret`)
was replaced with a source-level Rust implementation of
`vivaldi_function_row_physmap_show()` using the generated `vivaldi_data` binding from
`include/linux/input/vivaldi-fmap.h` (header added to `rust/bindings/bindings_helper.h`).
The implementation preserves the upstream loop, `sysfs_emit_at` formatting, separator and
newline branches, and the GPL export. When `CONFIG_SYSFS=n` (baseline configuration) the
upstream `sysfs_emit_at` is a no-op stub and the function returns zero; the Rust port uses
the same configuration-dependent branch.

## Compilation evidence

Reconstructed migration tree (Linux 7.3.7 + series 0001-0266) built with the baseline-137
configuration (`CONFIG_RUST=y`, `CONFIG_TREE_RCU=y`, `CONFIG_SMP=y`, `CONFIG_NR_CPUS=2`):

- `make O=<build> LLVM=1 drivers/input/vivaldi-fmap_rust.o` — warning-free (0 warnings)
- `nm drivers/input/vivaldi-fmap_rust.o`:
  - `T vivaldi_function_row_physmap_show`
  - `r __export_symbol_vivaldi_function_row_physmap_show`
- `nm -u drivers/input/vivaldi-fmap_rust.o` — no undefined symbols
- `objdump -r ... | grep -E 'panic|unwrap'` — 0 panic/unwrap references
- Function disassembly matches the C oracle byte-for-byte:
  ```
  endbr64
  xor    %eax,%eax
  ret
  ```
- `CONFIG_SYSFS=y` toggle compile of the full formatting path also succeeded warning-free.

## Remaining limits

Runtime sysfs attribute formatting was not exercised under QEMU because the migration
configuration disables `CONFIG_SYSFS`; the active-config object matches the C oracle exactly.
