# Wave 18 status (honest)

Updated: 2026-12-07

## Verified (this wave)
6 new files, each with build + boot evidence, committed as patches 0129-0133:
| Patch | File | Evidence |
|---|---|---|
| 0129 | crypto/asymmetric_keys/signature.c | bzImage #13, boot to initramfs complete, no panic |
| 0130 | drivers/base/init.c, drivers/base/test/root-device-test.c | bzImage #14, boot clean |
| 0131 | drivers/acpi/debugfs.c | bzImage #15, boot clean |
| 0132 | drivers/acpi/acpica/uthex.c | bzImage #17, boot clean |
| 0133 | drivers/acpi/acpica/utascii.c | bzImage #19, boot clean |
| 0134 | aegis128-neon, drbd_buildtag, dpmcp, rust_binder_events, nsdumpdv, mt76x2/mac | bzImage #21 + all modules link, boot clean |
| 0135 | three iwlwifi KUnit test modules | bzImage #21 + modules, boot clean |
| 0136 | drivers/gpu/drm/drm_buddy.c | bzImage #22 + modules, boot re-run COMPLETE=1 |

Baseline carried in: 137. **Total verified: 153.**

## Rejected with evidence (not counted)
- `crypto/lzo.c`, `crypto/lzo-rle.c`: kernel panics in init (SIGSEGV) when built in.
- `drivers/acpi/acpica/pswalk.c`: boot hangs in the ACPI namespace walk at ~0.7 s.
- `drivers/gpu/drm/drm_buddy.c`: port omits static helpers it then declares extern
  (gpu_buddy_block_offset/size/driver_lock_held undefined at link).
- `drivers/gpu/drm/drm_bridge_helper.c`, `drm/display/drm_display_helper_mod.c`:
  undeclared inline macros (IS_ERR/PTR_ERR) and module-only symbol references.
- `drivers/acpi/processor_pdc.c`: depends on the non-trivial arch inline
  `arch_acpi_set_proc_cap_bits`, which cannot be reproduced from bindings.

## Baseline fixes required to build at all
- `lib/memweight_rust.rs`: numeric asm labels `1:`/`2:` -> `2:`/`3:`.
- `lib/once_rust.rs`: `static_key` init needs `__bindgen_anon_1` (zeroed fallback).
- `lib/crypto/utils_rust.rs`: `#[export]` -> `#[no_mangle]`.
- `lib/ctype.c` and `lib/cmdline.c` restored as build inputs for the x86 decompressor
  (the decompressor `#include`s them). EFI stub disabled in this build profile.
- Added `export_c_symbol_ns_gpl!` macro (EXPORT_SYMBOL_NS_GPL had no Rust form).

## Draft pipeline
- 971 drafts from three batches + 630 repaired drafts; plus in-flight swarms:
  OpenCode `subq-savant-1.4-free` (2,000-job manifest, ~140 done, ~85% ok) and
  SubQ `subq-savant-latest` at 10 concurrent (1,000-job manifest, ~30 done).
- Structural parity on batch 1: 259/566 fully clean, 15 explicit export-set mismatches.
- Only 35 of the new drafts are buildable under the current config; drivers/wireless
  and similar need additional CONFIG options to be gateable.

## Environment constraints
- Devin VM reboots/suspends every 15-20 min; full broad builds need resumable passes.
- OpenRouter tinsel free quota exhausted; DeepSeek subagents unavailable on this harness.
- Claude subagent cap 20; SSH mux needs periodic rebuild.

## Honest throughput
Verified: ~6 per several hours with full boot gating. Draft generation: ~2-3/min.
10,000 verified files in 24h is not attainable under these constraints; 10,000 drafts
is possible in the pipeline but most would not survive compile/boot gates.
