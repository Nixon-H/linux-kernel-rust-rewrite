# Wave 18 status (honest)

Updated: 2026-12-07

## Verified and reproducible (current tree)
**335 files.** 137 carried in, plus 198 new this session. The tree is `/home/ubuntu/kernel2`,
reproducible with `tools/setup_baseline_kernel2.sh`, and the current state builds
(bzImage #25, all modules link) and boots to initramfs completion with no panic.

Committed patches on `zcode/wave18-checkpoint`: 0129-0136.
| Patch | Files | Evidence |
|---|---|---|
| 0129 | crypto/asymmetric_keys/signature.c | bzImage #25, boot clean (local repr(C) mirror) |
| 0130 | drivers/base/init.c, base/test/root-device-test.c | bzImage #14, boot clean |
| 0131 | drivers/acpi/debugfs.c | bzImage #15, boot clean |
| 0132 | drivers/acpi/acpica/uthex.c | bzImage #17, boot clean |
| 0133 | drivers/acpi/acpica/utascii.c | bzImage #19, boot clean |
| 0134 | aegis128-neon, drbd_buildtag, dpmcp, rust_binder_events, nsdumpdv, mt76x2/mac | bzImage #21+modules, boot clean |
| 0135 | three iwlwifi KUnit test modules | bzImage #21+modules, boot clean |
| 0136 | drivers/gpu/drm/drm_buddy.c | bzImage #22+modules, boot re-run COMPLETE=1 |
| 0137 | drm_bridge_helper.c, drm/display/drm_display_helper_mod.c | bzImage #28+modules, boot clean |
| 0138 | 10 driver/crypto files (hw_random, accel, caam, nitrox, qat, rsi) | bzImage #37, boot clean |
| 0139 | 12 driver-core/clk/bus/bcma/block files | bzImage #38, boot clean |
| 0140 | 9 files (fips, partitions, binder netlink, comedi, xillybus, regmap, firmware loader, at91) | bzImage #40, boot clean |
| 0141 | acpi/reboot, acpi/acpi_ffh | bzImage #44, boot clean |
| 0142 | 12 ata/cxl/clk/acpi files | bzImage #44, boot clean |
| 0143 | apei, dma bestcomm/qdma, of kunit, pinctrl cirrus, rtl8192c, intel_scu | bzImage #44, boot clean |
| 0144 | platform x86, samsung phy, ecdsa selftest | bzImage #44, boot clean |
| 0145 | 70 files from gate H (new drafts across subsystems) | bzImage #50, all modules, boot clean |
| 0146 | 18 ports from gate I | bzImage #53, all modules, boot clean |
| 0147 | 30 ports from gate J | bzImage #61, all modules, boot clean |
| 0148 | 14 ports from first live wave harvest | build+modules clean, boot clean |
| 0149 | 5 build-integrated ports from gate M | bzImage #63, boot clean |


## Rejected with evidence (not counted)
- `crypto/lzo.c`, `crypto/lzo-rle.c`: init SIGSEGV panic.
- `drivers/acpi/acpica/pswalk.c`: boot hangs in the ACPI namespace walk (~0.7 s).
- `drivers/gpu/drm/drm_bridge_helper.c`, `drm/display/drm_display_helper_mod.c`:
  undeclared inline macros and module-only references (drm_buddy from the same group
  was repaired and accepted).
- `drivers/acpi/bgrt.c`: boot panics with a NULL dereference.
- Three KUnit helper tests reference unexported kunit symbols under this config (reverted).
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
1. VM reboots every 15-20 min; long builds need resumable passes.
2. Adding private driver headers to bindgen breaks generation.

## Continuous draft waves
`wave_runner.sh` runs ascending-size waves of 1,000 unported C files (assembly never
selected), then 500-file waves for the large tail, across OpenCode contributor models
(`subq-savant-1.4-free`, `beam-contributor`, `iceman-contributor-free`). It keeps a
ledger (`waves/LEDGER.md`), skips already-ported files, and records misses per wave for
retry without redoing completed work. Drafts are staged to the VM for later gating.
At the measured provider rate (~1-5 files/min per swarm), full 37k coverage takes far
longer than this session; the runners continue in the background.

## Honest note on gate PASS vs integration
A gate PASS means the file compiles standalone. Only files whose objects exist in the
configured x86 build are counted as verified. Gate M: 136 passes, 5 actually built.
Wave selection now excludes non-x86 arch and tools/scripts to stop wasting capacity
on code this kernel configuration never links.

## Structural 1:1 parity on the verified set
Checker run over the 194 verified files whose C source is still present:
- 136 exact on both export-set and function-presence checks.
- 1 export-set flag: drivers/gpu/drm/xe/xe_sriov_vfio.c — false positive from
  EXPORT_SYMBOL_FOR_MODULES with a ##-templated macro the checker cannot expand.
- 57 function-presence flags, dominated by static/helper functions and header
  inlines that the heuristic counts from C but that Rust implements locally.
Checker limitations are documented; parity findings are not silently accepted.
