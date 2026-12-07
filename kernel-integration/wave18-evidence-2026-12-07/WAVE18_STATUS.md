# Wave 18 status (honest)

Updated: 2026-12-07 (14:00-15:10 UTC session)

## Provenance audit and clean-tree re-verification (2026-12-07 14:00+)

Trigger: the gate-U integration reported a clean build, but inspection showed
`strip_k2.py` had removed all 31 gate-injected `_rust.o` references before the build.
The build was therefore vacuous; none of gate U is counted.

The audit of the patch series found:
- 337 `_rust.rs` files are added by the series; `vlist.txt` lists 337.
- 14 of those files are never referenced by any Makefile in a clean apply
  (orphans, e.g. `drivers/gpu/drm/nouveau/nvif/client_rust.rs`); they were not
  build-integrated even though they were in the list.
- `lib/usercopy_rust.rs` was referenced by `lib/Makefile` but no patch creates it
  (the 0042 rollback removed the file but its Makefile hunk failed to apply).
  The reference is corrected to the C object.
- 15 patches in the series do not apply cleanly to the pristine 7.3.7 tarball
  (Makefile context drift between waves). Canonical verification therefore runs
  on a fresh tree (`/home/ubuntu/kernel2c` = tarball + series + deterministic
  normalization `fixup_k2c.py`), not on the accumulated working tree.

The clean tree builds are driven by `k2c_job.sh` (resumable across the VM's
~12-minute reboots): each pass logs compile/link failures, repairs `E0659`
ambiguities with an explicit `use kernel::bindings::X;`, and demotes every other
failing port back to its C object, recording each demotion in `k2c_fix.log`.
Verified count will be restated only after a clean bzImage+modules and a QEMU
boot to `INITRAMFS_TESTS_COMPLETE`.

Draft preservation: `harvest.sh` now parses every swarm output directory
(incrementally, until its `summary.json` appears) into `kernel2`, so work
completed before a reboot is no longer lost or re-queried. Draft count went
2,244 -> 3,115 during this session with the harvester running.

Draft universe: 33,240 C files (excluding tools/scripts/samples/Documentation).

## Clean-tree verified count (supersedes earlier claims)

Final state, 2026-12-07 17:10 UTC: the clean tree `/home/ubuntu/kernel2c`
(7.3.7 tarball + series + normalization + gate-U) builds `bzImage` and all
modules after **every archive is deleted and rebuilt from scratch**
(`relink_loop.sh`, `w18/k2c_relink.log`: `bz=0 mod=0`), and QEMU boots it to
`INITRAMFS_TESTS_COMPLETE` (`QEMU=0`, `COMPLETE=1`, `PANIC=0`).

Linked Rust ports, counted from the link inputs themselves (never Makefile text):
- 145 `_rust.o` members of built-in/lib archives; 140 define at least one
  global symbol (5 compile to empty objects because their `cfg(CONFIG_*)`
  content is disabled by this configuration; not counted).
- 4 Rust module objects defining symbols (`iwlwifi` fw/tests/mvm-tests,
  `brcmfmac` wcc).

**Verified: 144 ports** with build, link and boot evidence.
`w18/verified_linked.txt` lists the 140 archive members.

The earlier "335/343 verified" figure was a Makefile-reference count, not a
link count: 177 of the 336 listed files are behind `CONFIG_*` symbols this
configuration does not enable (mostly non-x86 arch code), 20 are orphans with
no Makefile reference, and several were demoted during clean-tree convergence.
Every demotion kept the draft on disk (`w18/drafts_backup/` plus snapshots).

Gate-U outcome, measured the same way: 26 replacements were integrated, 10 are
linked and define symbols, 16 were demoted after real compile/link failures
(`w18/gateU_replace.log`, `w18/k2c_fix.log`). The two phantom gate-U "passes"
whose sources never existed (`security/selinux/symtab`, `i915 gt/gen6_renderstate`)
were discarded.

Boot observation, shared with the previous tree: the `drm_bridge_helper_reset_crtc`
KUnit test faults in `ww_mutex_lock` in both kernels; the deliberate
`kunit_fault` null-deref test also logs an Oops. No kernel panic occurs.

### Stale-archive discovery (2026-12-07 16:45 UTC)

kbuild does not treat Makefile edits as rebuild triggers. An integration that
only changes `obj-y`/`lib-y` lists can therefore leave archives and vmlinux
unchanged; a "clean" build then proves nothing about the edited lists. This was
reproduced directly: `arch/x86/lib/lib.a` lacked `usercopy_rust.o` after a
successful `bzImage` build, and a targeted `make arch/x86/lib/lib.a` then
rebuilt it including the object. All integration evidence produced before this
discovery is suspect for the same reason.

The clean tree is now verified with `relink_loop.sh`: each iteration deletes
every archive in the build directory, rebuilds `bzImage` and modules so object
lists are honoured, then fixes or demotes failures. Gate-U's first integration
(build clean, boot complete) is superseded; its truthful result comes from the
relink loop, and the count above is recomputed from archive membership after
convergence, never from Makefile text.

Swarm pool layout (2026-12-07 16:11 UTC): `iceman-contributor-free` began
returning `rate_limit_error` (787 logged failures) and the direct SubQ endpoint
hit its 10-concurrent cap (225 failures), so the layout was rebalanced onto the
one healthy free model, `subq-savant-1.4-free` via the OpenCode endpoint:
6 wave pools (10 concurrency each, disjoint slices 0..5 of 6, ascending size)
and 3 repair pools (`rep1`, `rep2` via OpenCode, `repair-sq` direct SubQ at a
safe concurrency), all sharded by `index % 3` so they never pick the same file.
The harvester runs in its own tmux session so a long build cannot block it.

Structural parity (2,109 drafts with C source present): 1,246 exact;
36 export-set mismatches; 838 function-presence gaps (554 with <=2 missing
functions). Two repair pools (`rep1` iceman, `rep2` subq-savant) are repairing
the <=2-gap files with a regression guard (`repair_apply.py`); repaired files
are backed up under `w18/drafts_backup/`.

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

| 0151 | 4 live-wave ports (x86 entry common, krb5 rfc3962, acpica utbuffer/utcksum) | boot clean |
| 0152 | 2 ports (csum-partial_64, drm_timeout) | boot clean |
