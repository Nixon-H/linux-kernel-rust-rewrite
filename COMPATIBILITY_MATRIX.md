# Compatibility Matrix

No migration is complete enough to change compatibility yet. This matrix is the acceptance framework for future changes.

| Contract | Required behaviour | Current status |
| --- | --- | --- |
| System-call ABI | Same syscall numbers, argument types, errno behaviour, flags, edge cases | Untested |
| Userspace ABI | Existing applications continue without recompilation | Untested |
| Filesystem formats | On-disk formats remain compatible | Untested |
| Network protocols | Wire interoperability remains unchanged | Untested |
| Kernel modules | Transitional C module interface preserved | VERIFIED only for six CRC leaf libraries in x86-64 QEMU module test |
| Device tree | Existing bindings and firmware behaviour preserved | Untested |
| ACPI | Firmware behaviour and power management preserved | Untested |
| Bootloaders | Existing boot paths remain operational | Untested |
| Architecture interfaces | Per-architecture ABI and low-level behaviour preserved | Untested |
| Kernel configuration | Configuration-dependent builds remain valid | Untested |

## Architecture coverage input

The inventory indexed 21 upstream architecture directories. Each migration PR must state whether it is architecture-neutral, architecture-specific, or dependent on architecture hooks, and must identify which architectures were built or only compile-checked.

## CRC module compatibility evidence

For `crc4`, `crc7`, `crc8`, `crc16`, `crc-ccitt`, and `crc-itu-t`, the historical exported function symbols are present in `Module.symvers`; `crc_ccitt_table` and `crc_itu_t_table` data exports are also preserved for inline C helper consumers. All six Rust-built modules loaded in the KVM-backed initramfs test and their KUnit suites passed. This narrow result does not validate general kernel-module ABI compatibility, other architectures, or other subsystems.

## Non-x86 portability assessment, 2026-12-04

The host has `aarch64-linux-gnu-gcc` and the `aarch64-unknown-linux-gnu` Rust target installed, so aarch64 compile validation is potentially feasible. It is currently blocked in practice by two constraints: only about 969 MiB of disk remains, insufficient for another kernel build tree, and no `qemu-system-aarch64` executable is installed for runtime validation. No non-x86 build or runtime result is claimed.

## Math fixed-point/rational/reciprocal ABI evidence, 2026-12-04

`intlog2`, `intlog10`, `rational_best_approximation`, `reciprocal_value`, and `reciprocal_value_adv` are present in `Module.symvers` with their historical export types in the recorded x86-64 configuration. `CONFIG_COMMON_CLK=y` selects `RATIONAL` through a real consumer path. Upstream int_log and rational KUnit tests pass against the Rust implementations. This remains narrow built-in x86-64 evidence; `CONFIG_RATIONAL=m` module packaging and downstream consumer stress testing remain untested.

Module-mode follow-up: `CONFIG_RATIONAL=m` also built and loaded successfully. `rational_best_approximation` is exported, embedded Rust tests pass 4/4, upstream rational tests pass 8/8, and the real `imx` serial consumer module loads after `rational.ko`.
