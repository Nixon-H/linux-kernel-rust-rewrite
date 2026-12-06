# Wave-16 evidence — 200 buildable-first drafts, zero compile survivors

## Target selection fix

Wave 16 selected files whose objects are built in the exact gate config:
195 built-in-config files plus the 5 smallest unbuilt files (force-linked).
This was meant to eliminate the disabled-Kconfig false positives from Wave 15.

## Pool funnel

| Pool | Provider/model | Jobs | READY | BLOCKED / failed |
| --- | --- | --- | --- | --- |
| beam | OpenCode `beam-contributor` | 70 | **64** | 6 |
| iceman | OpenCode `iceman-contributor-free` | 70 | 4 before stopped | — |
| eco | OpenKodo `deepseek-v4.1-flash-economy` | 40 | 0 | endpoint 502/stall |
| Tinsel | OpenRouter `stealth/tinsel-alpha` | 20 | 4 before stalled | — |

READY rate on beam rose from 5/70 (Wave 15) to 64/70, confirming that target
feasibility — not wave size — drove the earlier BLOCKED count.

## Build gate

All 64 beam drafts were staged with exact-token swaps plus marker-tagged
`obj-y += <stem>_rust.o # b16force` lines so original Makefile lines could not be
deleted. The build/revert loop converged to `rc=0` only after reverting every
staged draft.

- Round 1 rejections: 17, 21, 9, then the remaining drafts in later iterations.
- Compiler-fed repair round: 38 failing drafts had their exact rustc/linker
  errors fed back to beam/iceman; 19 repaired files were re-staged. The repaired
  files were also fully reverted by the gate.
- Final survivor count: **0 of 64**.
- Final kernel after full revert is the verified baseline (`timeconv_rust`),
  not a batch-16 migration.

Representative binding errors (from `batch16-errors.json`):

- no field `termios` on `tty_struct`, no `tty_kref_get`/`legacy_mutex`;
- no `input_dev` type, no `arch_spinlock`;
- no `kvmalloc_array`, `page_folio`, `__warn_printk`, `cyclecounter`,
  `user_regset`, `MAJOR`, `sysctl_perf_event_paranoid`;
- `GFP_KERNEL` used as a value where `kernel::alloc::Flags` is required.

## Conclusion

The draft generators can produce plausible Rust, but the kernel binding surface
in this tree is too sparse for arbitrary C files: models cannot invent the
missing structs/externs correctly, and error-fed repair did not converge. Wave
sizes of 150–200 do not improve verified yield; they increase the failure
ledger. The next productive work is binding/foundation coverage for the
most-referenced missing APIs, then smaller waves over files that use those
bindings.

## State

- New VERIFIED files: 0.
- Inventory remains 137 VERIFIED / 65,803 NOT_STARTED.
- No batch-16 draft is claimed migrated.
