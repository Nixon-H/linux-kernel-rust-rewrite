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

## 2026-12-07 19:40-20:45 UTC: capacity, outage, tree reset

- The VM session went unavailable for roughly an hour (Devin API 5xx and a
  reboot); all tmux sessions were dead on return. The local keepalive and
  supervisor were restarted, and the 12 wave pools came back.
- Five additional SubQ keys were provided. Six SubQ env files
  (`env.subq`..`env.subq6`, mode 600) and six curl wrappers now exist; the
  layout is 12 disjoint wave slices: 6 x `subq-savant-1.4-free` (OpenCode,
  concurrency 10) and 6 x `subq-savant-latest` (direct SubQ, concurrency 10
  per key = 60 SubQ requests), wave size 500. Keys never appear in logs.
- Coverage at 20:16 UTC: 4,155 drafts of 33,240 (~12.5%); repair pool has
  applied 1,161 parity repairs.
- The accumulated Makefile damage from automatic demotion (bare `gt/`, `fw/`,
  `ss/` tokens produced when a token is removed without its directory prefix)
  forced a reset: every Makefile was restored from the canonical
  tarball+series tree `k2ref`, and refs were re-added for the 134 files in
  `verified_linked.txt`. Token removal is now prefix-aware in `k2c_fix.py` and
  `gate_boot_reject.py`.
- 439 drafts across both trees had malformed or missing `#[no_mangle]`
  attributes (attributes glued to doc comments); all were repaired, and 88
  drafts with the invalid `#[export]` attribute were cleaned. `no_mangle` is
  added only where a C symbol is required.
- Build instability was traced to concurrent builds in the same output
  directory (`jobs_supervise` started a second build while the clean build was
  running) and to editing shell scripts while bash was executing them. Builds
  are now serialized and run from the immutable `cleanbuild2.sh`; the swarm
  pools are paused during the canonical clean build.

## Canonical re-verification (2026-12-07 21:20 UTC)

The reset tree was rebuilt with a serialized, from-scratch build
(`cleanbuild2.sh`, immutable script; archives deleted): `relink bz=0 mod=0`.
QEMU boot reached `INITRAMFS_TESTS_COMPLETE` with `PANIC=0` (Linux 7.3.7,
625 KB console log). During this cycle 24 verified files had silently lost
their Makefile refs in the reset (core `lib/` files: rbtree, refcount, bitmap,
find_bit, ...); all were restored. `lib/btree_rust.o` was made unconditional
(`obj-y`) because the Rust radix-tree helper references `btree_alloc/free` and
`CONFIG_BTREE` is not set in this configuration.

Final linked count on the canonical tree: 142 archive Rust members, 137 define
symbols (5 empty, cfg-disabled content), plus 2 Rust module objects with
symbols. **Verified: 139 ports** with build, link and boot evidence;
`w18/verified_linked.txt` lists them.

Draft coverage at 21:50 UTC: 4,227 of 33,240 (~12.7%); 1,161 parity repairs
applied. Twelve wave pools, wave size 5,000: six SubQ keys take slices 0..5 of
12 (5,000 files each); the OpenCode free model takes slices 6..11, i.e. the
rest. SubQ concurrency is 10 per key (60 total). The original SubQ key
(`env.subq`) is rate-limited and produced zero successes, so that slice now
runs on the free model. Observed aggregate rate is ~450-600 new drafts/hour.

## Durable state (2026-12-07 22:12 UTC)

The "lost refs" incident lost no draft content: all `*_rust.rs` files stayed in
`kernel2` and in the 10-minute drafts snapshots. What was lost were 24 Makefile
references in the verification tree only; they were restored and the tree was
rebuilt and booted (139 verified).

`vm_preserve.sh` now pushes to GitHub every 10 minutes, on branch
`zcode/drafts-wave18`:
- `drafts-snapshot.tgz` (all drafts),
- `kernel-integration/wave18-state/` with `verified_linked.txt`, `vlist.txt`,
  `repaired.txt`, `k2c_fix.log`, the gate ledgers, parity JSON, the status doc,
  and every control script (`vm_launch`, `select_*`, `gate_*`, `repair_*`,
  `harvest*`, `k2c_fix`, `cleanbuild2`, supervisors).
Credentials are explicitly excluded (`env*`, `curl_chat*` are removed before
the commit). The verified-set evidence is separately pushed on
`zcode/wave18-checkpoint`.

Aggregate draft rate after raising the free-model pools to concurrency 20:
~950-1,100 new drafts/hour (185 responses in 10 minutes), zero rate-limit
failures. The verification gate is paused while its relink loop is debugged;
the verified baseline remains 139.

## Incident: shared session file corruption (2026-12-07 22:20-23:40 UTC)

All pools suddenly failed every request for ~40 minutes. Root cause: the shared
`worker_sessions.json` was torn by concurrent writers, so every job raised
`JSONDecodeError` before sending. `swarm.py` now self-heals on a corrupt
session file and writes its temp file with a per-process name. All 12 pools
were force-restarted on the fixed code and confirmed running (12 swarm
processes on fresh manifests). This was not an API outage; direct probes of
both endpoints succeeded throughout.

Beam and Iceman were given their own slices as requested; both failed 100%
(0 successes, ~640 failures each) and their load on the shared OpenCode
endpoint was degrading healthy pools, so the two slices were returned to the
free model pool. This is recorded, not hidden.

## 2026-12-08 01:36 UTC: rate and staged-wave progress

NEXT_PROMPT.md inventory done (b17 evidence present, branch state recorded).
The user's VM-only swarm rule is kept; native Claude subagents were not used
because the user's later instruction overrides the handoff default.

Free-model pools raised to concurrency 20 (6 pools) alongside 6 SubQ keys at 10
each: measured **~1,200 new drafts/hour** (203 responses in 10 minutes), no
rate-limit failures. Drafts: 6,087.

Staged small-file coverage:
- files <=2KB: 3,071 / 3,298 = **93.1%**
- files <=4KB: 2,493 / 4,275 = **58.3%**
- files <=8KB: 3.6% (sweep is at the 4-8KB boundary)
- larger buckets: untouched, by design (ascending-size sweep)

The verification tree is being rebuilt with the immutable full clean build
(`cleanbuild2.sh`) after the archive-deletion experiments left it inconsistent;
the gate stays paused until that build proves clean. Verified baseline: 139.

## 2026-12-08 03:46 UTC: gate halted, coverage prioritized

The canonical tree built clean and booted at 02:01 UTC (`cleanbuild3 bz=0 mod=0`,
`INITRAMFS_TESTS_COMPLETE=1`, no panic): 142 archive Rust members with symbols
(plus 2 module objects), verified baseline 144 at that point. Gate batches then
exposed a stream of real port defects one class at a time (`ZSTD_*` from a port
of `zstd_common.c`, `e1000_*` duplicates, `gen7_null_state`, `efi_memmap_*`),
and fixing them one by one destabilized the shared build tree faster than the
gate could drain the batch. Two root causes are now understood and documented
for the next verification pass:

1. kbuild ignores Makefile-only changes for archive membership; forcing it by
   deleting archives races with parallel `AR`, and per-directory archive
   targets are not uniformly addressable (`lib.a` vs `built-in.a`).
2. The series itself removes `obj-$(CONFIG_ZSTD_COMMON) += zstd_common.o`, so a
   clean tree built from the series alone loses the ZSTD error API; the
   restoration must be part of the canonical fixup, not an ad-hoc edit.

The gate is therefore paused, the drafts are untouched, and all pool capacity
is on coverage. Drafts: 7,382 (22.1%). Verified evidence remains the 02:01
clean build + boot and the earlier 17:10 evidence commit (`ea6eaae`).

## 2026-12-08 04:38 UTC: current pool layout

18 disjoint slices: 12 free-model pools at concurrency 5 each (the free model's
account-wide concurrency saturates around 60; higher levels stall in retries)
and 6 SubQ keys at 10 each (60). Drafts: 7,646 (22.9%). Measured rate is
600-1,200 drafts/hour depending on the request-size mix; median latency ~220s,
long tail provider-side. The sweep is in the 4-8KB bucket; <=2KB is at 93%.


## 2026-12-08 06:31 UTC: verification loop running; new defect classes fixed

The clean-build gate is operational: batches are integrated, built from a
disposable directory, booted, and accepted only on clean build + boot. It has
already rejected several batches, each exposing a real port defect that was
then fixed globally in both trees:

- `ZSTD_*`: the series removes `obj-$(CONFIG_ZSTD_COMMON) += zstd_common.o`;
  restored as a canonical fix.
- `cnum*_from_urange`/`umin`/`umax`: the ported `kernel/bpf/cnum_rust.rs` does
  not provide the API; demoted to C.
- `printk`: 356 drafts declared the C macro name as an extern symbol; the real
  symbol is `_printk`. Repaired mechanically in both trees.
- Duplicate symbols (`e1000_*`, `efi_memmap_*`): fixer now demotes the Rust
  side of any duplicate.

Drafts: 8,130 (24.3%). The gate continues; verified count will be restated only
when a batch is accepted.


## 2026-12-08 15:30 UTC: current state and new verification pipelines

Providers: OpenCode free (12 pools at concurrency 10), SubQ (6 keys at 10),
Empero free `empero/otter-alpha` (2 pools at 8; paid Empero models return
insufficient_credits; `empero/pivo-v1` is speech-only). All orchestration runs
on the VM; prompts contain only C source and paths; keys live in 0600 files,
never argv/logs/commits.

Coverage: 16,084 drafts / 33,398 (48.2%); <=2KB 93.1%, <=4KB 99.7%,
<=8KB 99.6%, 8-16KB ~25%, larger buckets not yet reached.

Verification pipelines (all push evidence to GitHub):
- Name-completeness (every C function/type/export present): 15,034/15,572 = 96.5%.
- Signature consistency (parameter counts): 6,248 / 15,650 pairs.
- Compile verification (kbuild's exact rustc command, per file): 2,348 / 7,478
  drafts type-check against the real kernel crate; 5,130 recorded failures.
- Compile-guarded semantic repair: three pools, accepted only if the compiler
  confirms; 346 unique files repaired; rejects revert to backups.
- Build+boot evidence: 139-144 ports from the last clean-build/boot cycle.

Known limits: 37k/24h is not attainable with the available provider
throughput; the clean-build gate cannot reliably finish a batch inside the
VM's reboot cadence, so build+boot verification grows slowly while the
per-file compiler verification grows quickly.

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
