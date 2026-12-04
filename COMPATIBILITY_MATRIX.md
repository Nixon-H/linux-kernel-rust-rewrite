# Compatibility Matrix

No migration is complete enough to change compatibility yet. This matrix is the acceptance framework for future changes.

| Contract | Required behaviour | Current status |
| --- | --- | --- |
| System-call ABI | Same syscall numbers, argument types, errno behaviour, flags, edge cases | Untested |
| Userspace ABI | Existing applications continue without recompilation | Untested |
| Filesystem formats | On-disk formats remain compatible | Untested |
| Network protocols | Wire interoperability remains unchanged | Untested |
| Kernel modules | Transitional C module interface preserved | Untested |
| Device tree | Existing bindings and firmware behaviour preserved | Untested |
| ACPI | Firmware behaviour and power management preserved | Untested |
| Bootloaders | Existing boot paths remain operational | Untested |
| Architecture interfaces | Per-architecture ABI and low-level behaviour preserved | Untested |
| Kernel configuration | Configuration-dependent builds remain valid | Untested |

## Architecture coverage input

The inventory indexed 21 upstream architecture directories. Each migration PR must state whether it is architecture-neutral, architecture-specific, or dependent on architecture hooks, and must identify which architectures were built or only compile-checked.
