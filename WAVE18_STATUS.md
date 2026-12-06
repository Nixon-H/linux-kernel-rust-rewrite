# Wave 18 status (honest)

Updated: 2026-12-07

## Verified and reproducible (current tree)
**152 files.** 137 carried in, plus 15 new this wave. The tree is `/home/ubuntu/kernel2`,
reproducible with `tools/setup_baseline_kernel2.sh`, and the current state builds
(bzImage #24, all modules link) and boots to initramfs completion with no panic.

Committed patches on `zcode/wave18-checkpoint`: 0129-0136.
| Patch | Files | Evidence |
|---|---|---|
| 0129 | crypto/asymmetric_keys/signature.c | built+booted, but see caveat below |
| 0130 | drivers/base/init.c, base/test/root-device-test.c | bzImage #14, boot clean |
| 0131 | drivers/acpi/debugfs.c | bzImage #15, boot clean |
| 0132 | drivers/acpi/acpica/uthex.c | bzImage #17, boot clean |
| 0133 | drivers/acpi/acpica/utascii.c | bzImage #19, boot clean |
| 0134 | aegis128-neon, drbd_buildtag, dpmcp, rust_binder_events, nsdumpdv, mt76x2/mac | bzImage #21+modules, boot clean |
| 0135 | three iwlwifi KUnit test modules | bzImage #21+modules, boot clean |
| 0136 | drivers/gpu/drm/drm_buddy.c | bzImage #22+modules, boot re-run COMPLETE=1 |

### Caveat on 0129
`signature.c` was verified against the bindings generation that existed at the time.
A forced bindgen regeneration changed the `struct key` anonymous-union field names
(`payload`/`type_` are now inside `__bindgen_anon_3/4`). The committed patch no longer
compiles against a freshly generated bindings file, so it is excluded from the active
152 and marked needs-rework. The other 152 are unaffected.

## Rejected with evidence (not counted)
- `crypto/lzo.c`, `crypto/lzo-rle.c`: init SIGSEGV panic.
- `drivers/acpi/acpica/pswalk.c`: boot hangs in the ACPI namespace walk (~0.7 s).
- `drivers/gpu/drm/drm_bridge_helper.c`, `drm/display/drm_display_helper_mod.c`:
  undeclared inline macros and module-only references (drm_buddy from the same group
  was repaired and accepted).
- `drivers/acpi/processor_pdc.c`: depends on the non-trivial arch inline
  `arch_acpi_set_proc_cap_bits`, not reproducible from bindings.

## Draft pipeline
- 971 batch drafts + 630 repairs, plus in-flight OpenCode Savant and SubQ Savant swarms
  (SubQ: `temperature` must be 1, concurrency cap 10, 250 RPM).
- Structural parity: 259/566 fully clean on batch 1; 15 export-set mismatches recorded.
- Only ~35 drafts are buildable under the current config; driver-private types need
  local mirrors or headers.

## Throughput (measured)
- Drafts: ~2-3 per minute across both swarms.
- Verified: single-digit per hour with full build+module+boot gating and bisection.
- 10,000 verified files in 24h is not achievable under these constraints; 10,000 drafts
  is plausible for the pipeline but most would fail the gates.

## Open blockers
1. Bindings regeneration drift for `struct key` (affects 0129).
2. VM reboots every 15-20 min; long builds need resumable passes.
3. Adding private driver headers to bindgen breaks generation.
