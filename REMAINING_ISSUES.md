# Remaining Issues and Blockers

## Current verified scope and semantic census

The authoritative checkpoint is branch `zcode/parallel-lib-batch-20261205`. Validation, inventory-accounting, and semantic-census scopes must not be conflated:

- the historical file-level evidence matrix records **171 corrected non-test implementation rows verified in narrow x86-64 Linux 7.3.7 QEMU/KUnit scopes** (legacy accounting said 172 by miscounting one test harness), with **65,768 C/header/assembly implementation files still NOT_STARTED** only as the derived 2026-12-23 batch-0154 complement. The inventory jsonl drift recorded at that closure (`evidence/session-closure-20261228/inventory-status-drift-audit.txt`) was reconciled on 2026-12-29 — the jsonl now counts 191 `VERIFIED` and 65,749 `NOT_STARTED` with the 26 evidence-backed rows flipped and `lib/hweight.c` deliberately left unflipped because its runtime evidence remains platform-inaccessible (`evidence/debt-closure-20261229/inventory-reconciliation-evidence.txt`); 30,153 inventory rows are upstream Rust or otherwise outside the C/header/assembly migration count. This is historical validation evidence, not current paradigm state: a 2026-12-28 content audit found 107 of those 171 rows holding byte-exact object-level transcription payloads and only 64 retaining source-level content; after the bsearch/sort pilots plus the llist/hweight/cpumask/list_sort wave the current matrix-local split is 101 transcription-converted / 70 source-level (`evidence/session-closure-20261228/matrix-paradigm-drift-audit.txt`);
- the current post-wave manifest contains **223 legacy tier rows** (222 `source-level-genuine`, one `source-level-composition` for `objpool`) among 26,666 total rows, with no duplicate artifact path. These tier rows are validation/accounting metadata, not a semantic genuine-port count. Exactly **485 rows** still carry `validation_level: byte-exact-transcription`: 483 integrated plus 2 coverage-only rows (`drivers/net/phy/ax88796b`, `lib/find_bit_benchmark`). The malformed duplicate `lzo1x_decompress_safe` row is collapsed, stale source-level tier claims are removed from generated payload rows, and the paradigm/tier union remains exactly the 726 integrated migration artifacts, now split 487/239 by the coarse binary paradigm field. The surviving binary `paradigm` field is still coarse for handwritten object-composition edges, so the six-class semantic census plus `evidence/source-reupgrade-20261229/` are authoritative. Repair evidence: `evidence/semantic-reclassification-20261229/manifest-repair-report.json`.

Tree-wide semantic census: the pre-repair paradigm/tier union had 732 distinct readable migration-era artifact paths; **491 carried explicit byte-exact object-level transcription headers** (489 integrated, 2 coverage-only). The other 241 artifacts are now classified as **216 genuine-source-level-port, 8 data-layout-only, 5 support/glue, 2 test-only, 6 empty/stub, and 4 transcription-hybrid**. After removing the four coverage-only zero-byte iio placeholders from the migration-era metadata union, the integrated non-explicit counts are 216/8/5/2/2/4 across the same class order, totaling 237; together with 489 integrated explicit transcriptions they exactly account for the 726 integrated artifacts. The pre-pilot tree-wide genuine-source-level implementation total was therefore **216 artifacts** under the primary taxonomy, or **210** for the narrower production-only subtotal excluding six KUnit framework implementation units. Four zero-byte iio trigger files are junk/placeholder candidates but are coverage-only, not wired into the build; `mm/highmem` and `lib/zstd/common/debug` are config-faithful empty artifacts, not junk. Evidence: `evidence/semantic-reclassification-20261229/semantic-census-summary.txt`.

Post-census re-upgrade update: `lib/bsearch`, `lib/sort`, `lib/llist`, `lib/hweight`, `lib/cpumask`, and `lib/list_sort` are no longer transcription rows; all six are genuine source-level Rust ports. The current semantic taxonomy is **222 genuine source-level implementations** (**216** production-only excluding six KUnit framework units), **483 integrated explicit byte-exact transcriptions**, and unchanged residual data/support/test/empty/hybrid classes, still totaling 726 integrated artifacts. Pilot conversion protocol evidence is in `evidence/source-reupgrade-20261229/`; wave-1 validation evidence, including the hweight x86 config-dead ceiling and cpumask per-CPU validation scope, is in `evidence/source-reupgrade-wave1-20261229/`.

Strict byteverify closure now has two linked results. The original sweep in `data/byteverify-mass-20261228.json` covered 196 artifacts: 191 rows whose `validation_level` is exactly `byte-exact-transcription` plus five source-level/composition artifacts. All **191/191 swept transcription artifacts** are section-byte/reloc `BYTE-EXACT`; the five non-transcription mismatches are documented below and are not failed transcription rows. A follow-up content-based sweep (`data/byteverify-definite-input-20261228.txt`) covered all **491 definite migration-era object-level transcription artifacts** — exactly the original 191 plus the 300 initially unswept definite rows — and the repaired verifier reports **491/491 BYTE-EXACT** (`evidence/session-closure-20261228/byteverify-definite-postrepair.{json,log}`). This closes strict byte/reloc validation for the explicit migration-era transcription population, but not for the coverage-only allyesconfig corpus or genuine source-level authorship. Post-`vma_exec` boot closure has 88 actual top-level KTAP suites (archived pre-repair audit regex count 81) with **651 KUnit passes, 0 failures, 7 skips (658 total)**, `INITRAMFS_ALIVE` plus `INITRAMFS_TESTS_COMPLETE`, and **5/5 clean default-ASLR boots** without `norandmaps` (`evidence/session-closure-20261228/`). None of this by itself satisfies the stricter whole-kernel genuine-source-level Rust objective.

This file is the current blocker list. Historical wave notes below are retained as evidence context; where they conflict with this section, this section plus the 2026-12-29 semantic census and source-reupgrade pilot evidence are authoritative. Explicit `validation_level` is useful evidence, but legacy `tier`/`paradigm` labels remain accounting hints where the binary schema cannot express the six-class semantic taxonomy.

## Runtime stress validation findings (2026-12-29)

The first sustained userspace stress battery (`evidence/runtime-stress-20261229/`) is now committed infrastructure and evidence.  It uses true KVM SMP where the kernel config permits it: explicit QEMU socket topology is required because `CONFIG_ACPI=n` makes CPU discovery depend on SeaBIOS's legacy MP table.  Quick stress passed process, mmap, pipe, signal, ordinary-nanosleep, tiny-tmpfs, memory-pressure, and process-shared-memory scheduler tests at SMP 1/2/4 (with SMP=4 capped to two activated CPUs by `CONFIG_NR_CPUS=2`), and a 240-second mixed soak completed with zero kernel-log anomalies.

**Resolved runtime defect:** `kernel-rust/kernel/time/posix-stubs.c.rs` originally mis-decoded the native x86-64 `clock_nanosleep` syscall arguments.  `flags` was incorrectly read from `regs->dx` and `rqtp` from `regs->si`; upstream argument order makes them `regs->si` and `regs->dx` respectively.  Every valid ordinary relative `clock_nanosleep` therefore returned `EFAULT` before reaching hrtimer logic.  The exact two-register correction was applied and validated post-repair: direct raw relative sleep, NULL/invalid/unsupported-clock negative cases, near-future and expired `TIMER_ABSTIME`, quick mode at SMP 1/2/4, and a fresh 240-second mixed soak all pass with zero scanned kernel-log anomalies.  A fail-closed tree-wide audit of all 19 handwritten native x86-64 syscall wrappers in 8 files now passes, and its negative control detects the archived pre-repair decode exactly (`evidence/runtime-stress-20261229/syscall-reg-audit-*`).

Runtime-validation scope ceilings now explicit: `CONFIG_PROC_FS=n`, `CONFIG_SYSFS=n`, `CONFIG_FUTEX=n`, `CONFIG_ADVISE_SYSCALLS=n`, `CONFIG_POSIX_TIMERS=n`, `CONFIG_HIGH_RES_TIMERS=n`, and `CONFIG_NR_CPUS=2`.  Tiny-shmem tmpfs is present despite `CONFIG_SHMEM=n`; full shmem/writeback/swap, procfs/sysfs traversal, pthread/futex contention, `madvise`, high-resolution timer behavior, and >2 CPU execution remain unvalidated in this configuration.  Time-namespace behavior is also outside the current no-`NAMESPACES` config; the posix-stubs repair validated the active upstream configuration only, not a future `CONFIG_TIME_NS=y` expansion.  No networking, block-device writeback, intentional-OOM, fault-injection, lockdep/sanitizer, or multi-hour longevity claim is made.

## 2026-12-29 header-divergence audit correction

The prior statement that an exhaustive audit found **103 divergent migration-tree headers** (96 content-divergent plus seven availability-only) is **withdrawn as unsupported and irreproducible**. The session-closure evidence directory contains neither the 103-file list nor an enumeration script. A fresh audit compared `/home/nixon/kernel-build-env/tree` with `/home/nixon/kernel-build-env/pristine-7.3.7`; the pristine reference was itself verified against `linux-7.3.7.tar.xz` (27,171 regular headers exact, 23/23 symlink targets exact, zero availability/content drift). Results:

- `diff -rq` of `include/`: exactly **2** divergent headers, `include/linux/bsearch.h` and `include/linux/objpool.h`
- `diff -rq` of `arch/x86/include/`: **0** divergent headers
- full recursive source-tree `.h` census: 27,194 headers in each tree, zero availability-only or kind/symlink differences, exactly **3** content-divergent files (the two kernel headers plus `rust/bindings/bindings_helper.h`)

| header | classification | audit result / exposure |
|---|---|---|
| `include/linux/bsearch.h` | **STRIPPED-DANGEROUS** | Removes the upstream `static __always_inline __inline_bsearch` body and aliases it to `bsearch`. A migration-header control compile of `lib/bsearch.c` reproduces the six-byte `endbr64; jmp-self` infinite-recursion object; the pristine-header control is the real 90-byte search loop. The active oracle is already repaired: sha256 `45a5b1641ea9d4fbf3a7007547563614f01485e3f7c437101fdafd211f91838e`, byte-identical to the fresh pristine-header compile. No active corrupt bsearch oracle remains. |
| `include/linux/objpool.h` | **DELIBERATE migration composition** | Removes inline `objpool_pop`/`objpool_push` implementations and declares linkable exports resolved by the Rust objpool implementation. `lib/test_objpool` is byte-identical to a migration-header control compile; differences from a pristine-header compile are the intended out-of-line composition, not hidden corruption. |
| `rust/bindings/bindings_helper.h` | **DELIBERATE bindgen surface** | Purely additive 109-include diff, zero removals; used by `rust/Makefile` as bindgen input and not included by C oracle units. |

Oracle exposure census: exactly **127** of the 491 definite byte-exact transcription artifacts have 2026-12-28 pristine-source regen oracles/depfiles. Six of the 127 depfiles reference a divergent header: `crypto/acompress`, `drivers/net/phy/ax88796b`, `kernel/notifier`, `lib/bsearch`, `lib/dim/net_dim`, and `lib/test_objpool`. A broader conservative scan of all 172 pristine-source regen depfiles adds `lib/extable` and `lib/objpool`. Recompile comparison found no semantic exposure in the transitive-only units: `lib/extable`, `crypto/acompress`, `lib/dim/net_dim`, and `drivers/net/phy/ax88796b` are byte-identical between migration-header and pristine-header compiles; `kernel/notifier` differs only in `__UNIQUE_ID` symbol-counter metadata while allocated payload bytes and relocation tuples are identical. A raw disassembly scan of all 491 definite transcription oracle objects found zero exact `endbr64; jmp-to-itself` degenerate functions; the 127-object regen-era tight-loop scan was likewise clean. **Active confirmed-corrupt oracles: zero; oracle repairs required/applied: zero.**

Tooling hardening applied: `tools/regen_oracle.py` now gives `lib/bsearch` pristine source-header precedence so routine regeneration cannot recreate the self-recursive oracle. An end-to-end out-of-tree `regen('lib/bsearch')` test produced sha256 `45a5b1641ea9d4fbf3a7007547563614f01485e3f7c437101fdafd211f91838e` (exactly the repaired active oracle), with output/depfile confined to `/tmp` and the build-tree oracle files untouched.

Residual non-oracle design risk: direct consumers still reflect the deliberate inline-to-FFI composition. Most sharply, migration-header `arch/x86/kernel/alternative.o` emits a `call bsearch` from `smp_text_poke_int3_handler` in `.noinstr.text` (relocation at handler +0x7d), while the pristine-header object has no undefined `bsearch` because the search is inlined. Upstream introduced `__inline_bsearch` specifically for consumers needing ultimate performance or external-call avoidance. The current minimal config has FTRACE/KCOV/UBSAN/DEBUG_ENTRY off and boots clean, so this is not an observed crash; it is still an upstream-contract/performance divergence requiring an explicit migration-design decision, not a byteverify corruption finding. The linked transcription objects confirm the same composition elsewhere: `drivers/tty/vt/ucs_rust.o` has undefined `bsearch` and `kernel/trace/rethook_rust.o` has undefined `objpool_pop/push`, where pristine C compiles inline those bodies; `kprobes_rust.o` has no active objpool extern in this config. Additional direct `__inline_bsearch` users in `kernel/trace/trace.c` and the SMB client error maps are config-inactive today but become exposure under tracing/CIFS expansion. Full evidence: `evidence/header-divergence-audit-20261229.txt`.

As of the 2026-12-21 baseline audit, the 137-row tree is reproducibly reconstructable and narrow-boot validated in Devin cloud (`evidence/baseline-137/`). That audit corrected btree helper configuration linkage, exact decompressor-boundary restoration, and a once KUnit task-lifetime race. It did not increase the verified inventory count and did not close the coverage gaps below.

## Candidate triage notes (2026-12-22, dim-consumers batch audit)

The following small `lib/` files look like easy leaf migrations but were analyzed and rejected or deferred for the recorded reasons; do not re-investigate them blindly:

- `lib/hweight.c` — **arch-override trap**: x86 provides its own `arch/x86/lib/hweight.o` implementing only `__sw_hweight32`/`__sw_hweight64`; `CONFIG_GENERIC_HWEIGHT` is unset on x86-64 and the generic file is never compiled, so x86 QEMU validation cannot exercise a migration of it. `__sw_hweight8`/`__sw_hweight16` do not exist in x86 builds at all. Only migrate together with a multi-arch validation strategy. **NOTE: re-upgraded 2026-12-29 as a genuine source-level Rust port with exact compile, oracle-interface MATCH, correct four-export order/license, and 2,393,922/0 host differential checks. The x86 runtime ceiling remains exactly as analyzed here because the generic object is not linked on x86; runtime validation on GENERIC_HWEIGHT platforms remains open. See `evidence/source-reupgrade-wave1-20261229/hweight-config-dead-evidence.txt`.**
- `lib/iomem_copy.c` — **arch-override trap**: every function is wrapped in `#ifndef memset_io`/`#ifndef memcpy_fromio`/`#ifndef memcpy_toio` guards; x86 self-defines `memcpy_toio`/`memset_io` macros in `asm/io.h`, so most of the file compiles to nothing on x86. Requires per-arch analysis of which functions the generic file actually provides on the validation architecture.
- `lib/list_debug.c` — at the 2026-12-22 triage, `CONFIG_DEBUG_LIST` was unset and the object looked validation-ceilinged. **SUPERSEDED 2026-12-23 (batch 0157): historically migrated together with CONFIG_DEBUG_LIST=y enablement; kernel-wide list validation is active in boots. Remaining ceiling: the WARN branch is compiled out under CONFIG_BUG=n. The current artifact was later transcription-converted, so this is not current genuine-port state.**
- `lib/irq_poll.c` — `CONFIG_IRQ_POLL` is not set in the validation configuration.
- `lib/dynamic_queue_limits.c` — no `dql` object or exports in the validation build.
- `lib/sg_pool.c` — `CONFIG_SGL_ALLOC=y` but the object does not appear in the validation build; investigate consumer linkage before migrating.
- `lib/atomic64.c`, `lib/checksum.c`, `lib/cmpxchg-emu.c` — generic fallbacks for functionality x86 provides natively; same arch-override trap class as hweight.
- `lib/fdt*.c` — two-line libfdt include wrappers, not real migration targets; the implementation meat is in the libfdt sources they include.
- `lib/iomap_copy.c` — already migrated (`kernel-rust/lib/iomap_copy.c.rs`); do not confuse with `lib/iomem_copy.c`.

Iceman swarm leaf-draft batches produced drafts for several of these traps (`hweight`, `iomem_copy`, `list_debug`, `debug_info`, `stmp`). The drafts are volumetrically useful but validation-context-blind: batch candidate selection must start from objects actually linked in the validation kernel before any implementation work. Merely `ls`-ing an object in the build tree is insufficient because stale/direct-target objects can exist for config-dead units; inspect built-in archive membership or the final link composition. The 2026-12-29 hweight wave-1 correction is the concrete proof of this requirement.

## Objtool UACCESS residual — RESOLVED 2026-12-29 (patch 0264)

**Resolved.** The seven 2026-12-28 UACCESS diagnostics (three `call to __access_ok() with UACCESS enabled` in the begin helpers, three `.altinstr_replacement` redundant UACCESS disables from the end helpers' replacement `clac`, one recursive enable from the masked begin helper's replacement `stac`) were root-caused as benign migration/tooling-model artifacts, not upstream warnings and not guest-memory correctness bugs: (1) patch 0155 had mis-listed the four begin helpers in `uaccess_safe_builtin[]`, whose "entered with UACCESS already enabled" semantics seeded validation inside a phantom window; (2) the standalone end helpers' correct bare `clac` is invisible-to-objtool paired with a `stac` that executes across the language boundary. Series patch `0264-objtool-uaccess-edge.patch` removes the 0155 mis-listing and classifies the helpers as precise cross-language edge functions: begin helpers validate with the default disabled entry state — so access_ok-before-`stac` ordering and no-calls-inside-the-window are still enforced exactly as if inlined — with only the return-edge diagnostic suppressed; end helpers suppress only the redundant-disable diagnostic while a return with UACCESS still enabled keeps full force. Validation: zero UACCESS diagnostics in the 2026-12-29 full rebuild, zero rustc warnings, boot gate 651/651 KUnit with `INITRAMFS_ALIVE`/`INITRAMFS_TESTS_COMPLETE` and zero failure patterns. Full verdict chain: `evidence/debt-closure-20261229/objtool-uaccess-fix-evidence.txt`. The separate `file already has .ibt_endbr_seal, skipping` note is a benign duplicate-annotation skip (section inherited from already-annotated input objects; sealing unaffected), remains as the single objtool line in the build log, and is documented in the same evidence file.

## Oracle-emission rustc attribute warnings — RESOLVED 2026-12-29

**Resolved.** The class was swept tree-wide on 2026-12-29. A full scan of all
26,622 kernel-rust files corrected the incremental-log counts: the complete
population was 26 contradictory/duplicate inline-attribute sites in 14 files
(not 20 in 11), 9 `#[no_mangle]`+`#[export_name]` redundant pairs in 5 files
(not 4 in 3), and zero standalone exported-inline sites — every exported-inline
warning was the first member of a contradictory pair, not an independent class.
Key rustc 1.100.1 semantics established empirically: in a contradictory pair the
first attribute is effective and the second an unused duplicate; despite the
warning text, `inline(always)`/`inline` on an exported function still drives
inlining into in-crate callers (the warning only means it does not suppress
standalone export emission); a single `#[inline(never)]` on an exported function
is honored and warning-free; no warning-free inlining directive exists for
exported renditions. Adjudication: both attributes removed from the 20
contradictory-pair sites (the pair is a sweep artifact; removal is behaviorally
exact — inlining reverts to optimizer discretion), duplicate copies removed from
the 7 never+never sites (including a duplicated `#[no_mangle]` in
decompress_bunzip2's `nofill`), and `#[no_mangle]` removed from the 9 redundant
`export_name` pairs. The 215 warning-free single-`#[inline(never)]` exported
functions were deliberately not touched. All 19 files are source-level
artifacts, not byte-exact transcriptions. Per-unit verification through exact
kbuild `.cmd` recipes: 12/19 objects byte-identical after editing; 5 differ only
in caller-side inlining decisions (semantically neutral, all exports and
relocations unchanged); 2 differ only in panic-location line-number constants
correct-by-construction for the edited sources. Full gate: 2026-12-29 rebuild
with **zero rustc warnings of any kind** (previously 38+), boot 651/651 KUnit
with zero failure patterns. Full analysis: `evidence/debt-closure-20261229/rustc-attribute-hygiene-evidence.txt`.

## Not yet complete

- Inventory status metadata was reconciled on 2026-12-29 (`evidence/debt-closure-20261229/inventory-reconciliation-evidence.txt`): 26 audit-listed rows (13 implementation + 13 test) whose matrix rows record `VERIFIED in recorded narrow scope` were flipped in the jsonl, and `tools/regenerate_inventory_summary.py` now derives `data/rust_migration_targets_summary.json` purely from the jsonl (191 `VERIFIED` / 65,749 `NOT_STARTED` / 30,153 `NOT_APPLICABLE` of 96,093 rows; the stale summary's internal inconsistencies are eliminated). One audit-listed row, `lib/hweight.c`, was deliberately NOT flipped: it is the matrix's only `COMPILE-VERIFIED (platform ceiling)` row — compile/link/export-matrix evidence with runtime validation platform-inaccessible — a weaker evidence class than every VERIFIED row. `migration_status` remains historical validation accounting tied to the matrix evidence chain, not a current genuine-port or paradigm census. The post-wave semantic count is **222 integrated genuine-source-level implementation artifacts** (**216** for the narrower production-only subtotal excluding six KUnit framework implementation units). Do not confuse the 191 inventory `VERIFIED` rows with either semantic total.
- No core kernel, memory-management, scheduler, filesystem, networking, driver, security, virtualisation, or architecture subsystem has been migrated as a subsystem at the genuine source-level Rust bar. Byte-exact transcription closure of config-enabled non-`arch/` C units is scaffolding/oracle coverage and does not change this subsystem-migration status.
- Verification is limited primarily to x86-64 and small KUnit-oriented configurations; other architectures, broad distro configurations, production workloads, and full-system interoperability remain untested.
- Many verified leaf files used forced-link or narrowly configured KUnit validation because their upstream Kconfig symbols are not selected in the gate configuration. Real `=y/m` link paths, module loading, downstream consumers, and broad ABI coverage remain open for those files.
- Several crypto/library migrations implement generic paths only; architectural acceleration hooks, constant-time timing evidence, native crypto API consumers, and performance parity remain unvalidated.
- DIM validation remains narrow: the genuine source-level `dim` core is verified only in the recorded x86-64 built-in boot scope, while `simd`, `net_dim`, and `rdma_dim` are now byte-exact object-level transcriptions rather than source-level consumer ports. Exact nosimd-toggle counts are not measured, DIM driver stress is absent, and no DIM subsystem or broad accelerated-crypto coverage is claimed.
- `textsearch` was historically source-level-ported with a fixed 16-slot raw-spinlock registry replacing the upstream RCU reader/list design. The current artifact is a byte-exact object-level transcription of the upstream object, so that fixed-registry divergence is not present as the live implementation; any future source-level re-upgrade must use a real RCU/list foundation rather than reintroducing the shortcut.
- The migrated MPI `mpi_powm` intentionally preserves a latent upstream `assign_rp` alias-growth memory-safety defect for strict parity. It is documented in `evidence/mpi-pow-coder/` and remains uncovered by KUnit because deliberately triggering it would corrupt the test kernel; fixing it would be a deliberate upstream divergence, not part of the strict migration batch.
- LOCKDEP runtime validation remains blocked because PROVE_LOCKING selects DEBUG_SPINLOCK and multiple foreign zeroed-spinlock Rust ports fail to build. UBSAN, KFENCE, KMEMLEAK, syzkaller/fuzzing, 32-bit and non-x86 validation, and meaningful benchmarks remain open.
- `div64` still lacks a faithful Rust weak-symbol strategy and 32-bit validation; zero-divisor behavior is a Rust panic/abort rather than the C trap mechanism.
- ~~`prime_numbers` remains blocked on a faithful const-initializable static mutex/RCU reclamation strategy~~ **RESOLVED 2026-12-23 (batch 0150)**: migrated and boot-validated with upstream math-prime_numbers KUnit pass; the mutex/RCU concern was solved within the transcription (see evidence/prime-numbers/).
- Wave 14/16 bulk draft experiments demonstrate that implementation volume without a bindings/foundation repair pipeline is ineffective: Wave 16 produced zero compile survivors from 64 buildable-first drafts. Bulk generation must not resume as acceptance-oriented work until foundation gaps are closed.
- Symbol-level call graphs and configuration-dependent reachability remain unimplemented; dependency analysis is still include-level.
- Twelve verified rows have actual integrated artifact names that diverge from their canonical target paths (the flat `kernel-rust/lib/crypto-mpi-*`/`crypto-arc4` naming and the combined bsearch header/source artifact). The artifacts are traceable through inventory metadata, but the tree should eventually be normalized without invalidating patch reconstruction evidence.
- The historical genuine-port matrix has paradigm drift: after correcting the legacy 172 count for one miscounted test harness, 171 non-test implementation rows remain; 107 were later converted to byte-exact object-level transcription payloads, leaving only 64 implementation rows with retained source-level content at that audit. After the bsearch/sort pilots plus the llist/hweight/cpumask/list_sort wave the split is 101/70. Those rows are still valid historical validation evidence, but they are matrix-local history rather than a tree-wide total. The post-wave whole-tree count is **222 integrated genuine-source-level implementation artifacts** under the primary taxonomy (**216** if the six KUnit framework implementation units are also excluded from a production-only subtotal). Do not cite 171/172 as the current genuine implementation count. The remaining work is to re-upgrade converted artifacts or explicitly accept them as scaffolding. `mass_transcribe.py`'s pre-transcription backups are in volatile `/tmp/transcription-backups` (203 files at audit time), so durable recovery/re-review must use git history and evidence chains.
- Mass-validation manifest accounting schema/reconciliation: **RESOLVED 2026-12-29**. The repaired manifest has 26,666 rows and no duplicate artifact path; exactly the 491 content-identified explicit transcriptions then carried `validation_level: byte-exact-transcription` (485 remain after the bsearch/sort pilots plus the llist/hweight/cpumask/list_sort wave); all 491 stale source-level tier claims were removed rather than inventing an object-level tier; 202 stale `kind` values were normalized to `bulk-transcription`; 199 payload rows were corrected to object paradigm; all 289 stale validation labels were corrected; 39 later source-level rewrites were corrected back to source paradigm; eight stale byte-payload `reclassified_reason` strings were removed; the malformed duplicate `lzo1x_decompress_safe` row was merged into the complete integrated row; and the paradigm/tier union was then exactly the 726 integrated migration artifacts. Residual caveat: the then-surviving 217 tier rows were legacy validation accounting (223 after the two pilot and four wave-1 tier upgrades), not a semantic genuine count; the coarse binary paradigm field still cannot represent handwritten hybrid/data/export edge cases, and the three non-explicit `init/init_task`, `init/version-timestamp`, and `init/version` rows retain `kind=bulk-transcription` as coarse residual schema debt. Use `evidence/semantic-reclassification-20261229/` for semantic truth. The original drift was accounting debt, not evidence of runtime defects.
- `tools/mass_byteverify.py` was hardened after the archived sweep: future JSON is exhaustive and carries `issue_count`; same-name allocated sections are size-aggregated and byte-compared as ordered concatenations; relocation comparison now uses full `(offset, type, target/addend)` tuples per section, ordered within each relocation section while relocation-container order remains outside the contract; nonallocated relocation/symtab/string-table containers remain outside the byte surface by design. The original-input post-repair sweep reproduces exactly 191 BYTE-EXACT plus the five documented non-transcription FAIL rows (`byteverify-mass-postrepair.{json,log}`), and the expanded definite-content sweep validates all 491 explicit migration-era transcriptions as BYTE-EXACT (`byteverify-definite-postrepair.{json,log}`). The verifier still does not compare section flags, per-section layout identity, or other ELF metadata outside its byte/reloc contract; add a separate whole-object metadata comparator if that stricter claim is ever needed.
- Multi-export `.export_symbol` representation fidelity is unresolved outside the sort pilot and the wave-1 multi-export rows. After the wave-1 conversions and hweight direct-target object refresh, `tools/audit_export_order.py` found 86 active-objtree source-level rows whose oracle has multiple export records: 56 match exactly, 29 are pre-existing order-only divergences, and `objpool` is a count/name case with extra Rust `objpool_pop`/`objpool_push` records (`evidence/source-reupgrade-wave1-20261229/export-order-scan.json`; the pre-wave scan is retained in `evidence/source-reupgrade-20261229/export-order-scan.json`). The objpool count/name case is already adjudicated as the documented inline-to-cross-object composition deviation (`SYS-OBJPOOL-INLINE` structural debt), not a new unexplained export surface. In-object export order is not a proven runtime ordering semantic in this build because modpost emits per-symbol `___ksymtab+<name>` sections and the linker script sorts them, but the scan is still object-fidelity debt; do not mass-repair it without per-unit review.
- No CVE or syzbot security defect has been reproduced and fixed by this project.
- Performance measurements remain smoke evidence only; no controlled C-versus-Rust benchmark programme exists for most migrated files.

## Exact next actions

0. Semantic/schema reconciliation is **COMPLETE** (2026-12-29): the 241 non-explicit artifacts are classified, manifest `kind`/`tier`/`paradigm`/`validation_level` drift is repaired, the malformed duplicate lzo row is collapsed, inventory status is reconciled, and reconstruction passes 726/726. Use `evidence/semantic-reclassification-20261229/` before citing current totals. The remaining program-level decision is triage rather than census: use the boot-criticality triage inventory and two-pilot scaling playbook in `evidence/source-reupgrade-20261229/` to decide which of the remaining 483 integrated explicit byte-exact transcriptions (and four transcription-hybrids) are acceptable long-term oracle/scaffolding and which should be prioritized next for source-level re-upgrade. Durable re-review must use git/evidence chains, not volatile `/tmp/transcription-backups`.
1. Broaden validation beyond the narrow x86-64 KUnit-oriented configurations: config/consumer matrix validation, 32-bit and non-x86 builds, native consumers, sanitizers, stress, production workloads, and controlled benchmarks. The historical reconstructed 137-row baseline builds and boots reproducibly, but only 89 of 136 unique row-derived objects are present in its exact ordinary build; the 2026-12-28 closure boot likewise does not exercise config-dead artifacts.
2. Repair repository state coherence: treat `zcode/parallel-lib-batch-20261205` as authoritative, keep older divergent branches as historical evidence only, and do not import unvalidated artifacts from them without rerunning the full evidence pipeline.
3. Continue expanding the bindings/foundation repair pipeline now created in patch 0132: callable-symbol inventory, type-layout validation, allocation/RCU/static-lock/module-reference helpers, and automated binding-gap feedback. Do not resume acceptance-oriented bulk drafts merely because the first 17 curated gaps are closed.
4. Continue strict source-level migrations or re-upgrades using the completed semantic census and the two-pilot scaling playbook. The pre-closure candidate queue is stale: for example the DIM consumers `lib/dim/net_dim.c`/`rdma_dim.c` were subsequently migrated and are now object-level transcription artifacts rather than pending genuine-port candidates. Select the next coherent dependency groups primarily from the remaining 483 integrated explicit transcription artifacts and four transcription-hybrids, while treating data-layout/support/test/config-empty units according to their census role rather than as automatic logic-port gaps; require independent audit plus compile/QEMU/export/reconstruction or byteverify gates appropriate to the artifact class.
5. Extend validation beyond the narrow gate: 32-bit and non-x86 compile/boot, UBSAN/KFENCE/KMEMLEAK, LOCKDEP after spinlock repair, native consumers, differential stress, and controlled benchmarks.
6. Use external projects only as evidence/oracles after explicit evaluation. In particular, kakuji is not a source-level C-to-Rust translation path and must not be counted as migration coverage.

## ZCode parallel batch checkpoint (2026-12-06)

The parallel branch `zcode/parallel-lib-batch-20261205` carries fourteen migration batches
(`b23b4a1`, `ead709e`, `b049a59`, `db84a81`, `316f53c`, `7a1dd04`, `d5adf5f`, `25bcf04`, `e64e7ef`, `964e8db`, `4367465`, `d7770ab`, `1b047eb`, `3864495`, `a64eba5`, `57ec772`) covering 130 verified files at that checkpoint in the
narrow x86_64 scope; later recorded waves brought the current total to 137. Each migrated object has a warning-free build, a QEMU/KUnit pass, an export
matrix, byte-identical canonical/tested sources and a zero-byte reconstruction diff.

Known limitations introduced or confirmed by this batch:

- `div64`: Rust cannot express the C `__weak` attribute on `__div64_32` or the `#ifndef`
  arch/header override guards, so the generic 32-bit implementations are emitted as strong
  symbols. The 32-bit helpers route through `__div64_32` and avoid u64 division libcalls, but
  the 32-bit translation unit is not compiled or executed here. The zero-divisor path reports a
  Rust panic/abort rather than reproducing the C hardware trap mechanism.
- `min_heap`: 32-bit swap paths and non-x86 alignment configurations are not executed. The exact
  `WARN_ONCE` message text is not emitted; per-site once flags, return values and no-mutation
  behaviour are preserved.
- `ucs2_string`: the once-per-call-site warning reports Rust file/line text rather than the C
  message; unsigned long/size_t width equality is assumed per Linux ABI.
- `int_log`/`int_pow`/`gcd`/`int_sqrt` KUnit suites: Rust identifiers cannot contain hyphens, so
  suite names are `math_int_*`/`math_gcd` rather than the upstream `math-*`; parameterized cases
  report as one KUnit loop per upstream case function.
- `memregion`: the `CONFIG_MEMREGION=y` selection path was not exercised (forced-link harness);
  the static IDA initializer assumes the zeroed spinlock/xarray representation is unlocked, which
  is validated only on x86_64.
- `nh`: `CONFIG_CRYPTO_LIB_NH_ARCH` acceleration is not implemented; the generic hook always
  returns false.
- `blake2s`: the Rust port always uses the generic compression function. With
  `CONFIG_CRYPTO_LIB_BLAKE2S_ARCH=y`, upstream dispatches to arch assembly, which this port does
  not call; the unused arch objects remain in the tree and no performance parity is claimed.
- `poly1305`: the generic path is ported, arch acceleration is not wired, and the
- `sha1`/`sha256`/`md5`: the Rust ports always use the generic compression functions.
  `CONFIG_CRYPTO_LIB_SHA1_ARCH` and `CONFIG_CRYPTO_LIB_SHA256_ARCH` are enabled, but the arch
  assembly is not dispatched to; no performance parity is claimed. SHA-1/MD5 composite links
  were force-tested because their Kconfigs are unset; SHA-256 used its real composite link.
- `blake2b`: only `blake2b_update` and `blake2b_final` are exported, matching upstream; the
  context uses upstream `unsigned int` buflen/outlen, and the composite link was force-tested
  because `CONFIG_CRYPTO_LIB_BLAKE2B` is unset in the gate config.
- `sg_split`: the `CONFIG_SG_SPLIT=y/m` composite path was not exercised (forced builtin
  link); only the physical (unmapped) split has a KUnit vector, and `nb_splits == 0`
  returns -ENOMEM instead of reproducing the C `ZERO_SIZE_PTR` dereference.
- `oid_registry`: the 106 OID encodings were checked byte-for-byte against the real
  `build_OID_registry` output, but the `CONFIG_OID_REGISTRY=y/m` composite path was not
  exercised (forced builtin link), and no X.509 consumer stress or 32-bit build is claimed.
  `CONFIG_CRYPTO_LIB_POLY1305=y/m` composite link was not exercised (forced builtin link in the
  gate). The r3 clamp mask was corrected to upstream `0x3f03fff`; the RFC 7539 vector passes.
- `chacha-block-generic`: generic permutation only; architectural ChaCha cores are not ported.
- `crypto utils`/`memneq`/`chacha`: constant-time timing is unmeasured; the ChaCha wrapper
  always uses the generic path and a no-op composite init; the composite libcryptoutils/libchacha
  link was not runtime-tested (standalone objects were used); the utils non-efficient path uses
  unaligned accesses (functionally safe, no aligned performance claim).
- `xxhash_generic`: draft blocked; the tree lacks a `rust/kernel/crypto` shash framework, so this
  wrapper needs a raw-bindings rewrite before it can compile.
- `rational_kunit`: the KUnit gate forced `obj-y` and the migrated rational implementation in
  (`CONFIG_RATIONAL=n`, `CONFIG_RATIONAL_KUNIT_TEST=m`); the tristate/module path is unverified.
- `hash_info`/`SM3`: audits found no correctness defect; SM3 arch acceleration is generic-only,
  its K table now keeps the cacheline alignment, and the composite libsm3 link was not
  runtime-tested.
- `crypto/dh_helper.c`: drafted but blocked from validation because MPILIB is not enabled in the
  test configuration.

Next actions:

1. Establish at least a 32-bit compile/link validation target and exercise the
   `cfg(not(CONFIG_64BIT))` code, including the div64 generic helpers.
2. Decide and document a Rust weak-symbol strategy for `__div64_32`, or mark the affected
   architectures as unsupported in the migration inventory.
3. Implement or explicitly block the NH and ChaCha arch hooks on each architecture.
4. Add native consumer tests for the crypto, memregion, and heap users; current tests are
   in-kernel KUnit only.
5. Re-run a complete security scan before making any project-wide security claim; the last
   pre-push scan reported incomplete library/callgraph coverage.

## ZCode session handoff (2026-12-06)

State: 137 VERIFIED / 65,803 NOT_STARTED / 30,153 NOT_APPLICABLE (Wave-14
evidence `evidence/wave14-batch14/`; Wave-13 `20663fb`; Wave-12 `4dc0345`;
Wave-11 `8804b99`; Wave-9/10 `a67f9b9`; Wave-8 `89b1dd5`; Wave-6 `b4f6118`).
Latest waves and evidence:

- Wave 3: `lib/crypto/{sha1,sha256,md5,blake2b}.c` (commits `1b047eb`, `3864495`); KUnit
  5/5, 11/11, 10/10, 5/5; zero-block helpers fixed after audit.
- Wave 4: `lib/oid_registry.c` (commits `a64eba5`, `0ecf5cd`); KUnit 3/3; all 106 OID
  encodings and all 106 search-table entries match the real generator output.
- Wave 5: `lib/sg_split.c` (commits `57ec772`, `2678679`); KUnit 2/2 including mapped.
- Wave 6: `lib/crypto/chacha20poly1305.c`; KUnit 4/4 (RFC 8439 vector, round-trip, tamper
  rejection, XChaCha); six exports; uses the corrected Poly1305 C layout.
- Wave 7: `lib/textsearch.c` core; KUnit 4/4 with built-in C kmp/bm consumers; five
  exports; fixed 16-slot raw-spinlock registry; `TS_AUTOLOAD` via `__request_module`.
- Wave 8: `lib/ts_kmp.c`; KUnit 2/2 (icase + pattern round-trip); lazy Rust registration.
- Wave 9: `lib/ts_bm.c`; KUnit 2/2; bad/good-shift tables and block-local matching.
- Wave 10: `lib/ts_fsm.c`; KUnit 2/2; ctype lookup table derived in Rust and verified
  256/256 against the C initializer; `textsearch_rust` 4/4 cross-module with all three.
- Sanitizer gate (2026-12-06): KASAN and KCSAN kernels built from the same base
  config (separate builds because KCSAN depends on `!KASAN`). All 13 migrated suites
  passed under both (59/59 tests); 0 KASAN reports, 0 KCSAN data races, KCSAN selftest
  3/3. KASAN instruments Rust, KCSAN does not in this tree. Evidence:
  `evidence/sanitizer-gate-20261206/`.
- Wave 11: `chacha20poly1305` sg_inplace KUnit coverage; four new tests
  (sg-vs-linear ciphertext, sg round-trip, tampered-tag rejection, empty-message
  `sg_copy_buffer` branch), 8/8 on the plain and KASAN kernels, patch 0125
  reconstructs the update exactly. Multi-entry scatterlists remain uncovered.
- Wave 12: `lib/sys_info.c` migrated to pure Rust as verified file 136
  (`lib/sys_info_rust.rs`), patch 0126. Gates: base 4/4 (+1 cfg skip), SYSCTL=y
  5/5, KASAN 4/4 (+1 skip, 0 reports), KASAN+SYSCTL 5/5 (0 reports). Preserved
  `strsep` stop-at-empty-token semantics and `proc_dostring` newline behavior.
  `subsys_initcall` was emitted as a 4-byte `.long sym - .` entry after an
  8-byte pointer attempt double-faulted (kernel uses PREL32 initcall entries).
  Evidence: `evidence/wave12-sys-info/`.
- Wave 13: added cfg-gated `locks_action_runs` and `ftrace_action_runs` tests and
  re-gated all four configs (base 4 pass/3 skip, SYSCTL 5/2, KASAN 4/3 with 0
  reports, KASAN+SYSCTL 5/2 with 0 reports). A TRACING kernel executed
  `ftrace_dump(DUMP_ALL)` (`Dumping ftrace buffer: (ftrace buffer empty)`).
  LOCKDEP runtime is blocked: PROVE_LOCKING selects DEBUG_SPINLOCK, and foreign
  zeroed-spinlock Rust ports (textsearch/klist/once/percpu_counter) fail to
  build; the LOCKDEP config only compiles `sys_info_rust.o` (0 warnings, refs
  `debug_show_all_locks`/`ftrace_dump`). Patch 0127, evidence
  `evidence/wave13-sys-info-lockdep-tracing/`.
- Wave 14: 150-file batch (50 iceman + 50 beam + 50 eco). READY 30 (8/19/3),
  BLOCKED 73; eco also hit 42x429 and 5x502. 27 staged, 1 compiled/booted/passed:
  `kernel/time/timeconv.c` (file 137). 26 rejected drafts are recorded with their
  first rustc error in `evidence/wave14-batch14/batch14-failure-ledger.json`.
  Tinsel found two real defects in the timeconv draft (missing export, UB on an
  uninitialized `struct tm` via `&mut`), both fixed; its `tm_year` type claim was
  rejected against the `c_long` binding. Final Tinsel PASS/high; build 0
  warnings; `timeconv_rust` 1/1; patch 0128.
- Wave 16: 200 buildable-first targets (195 built in config + 5 forced). beam
  64 READY/6 BLOCKED, eco 0 (502/stall), Tinsel 4/20 before stall, iceman 4
  before stopped. All 64 beam drafts were staged with marker-safe swaps; the
  build/revert loop reverted **all 64**, including after a compiler-fed repair
  round (19 repaired files re-staged). Final survivor count 0. The shared tree
  is unchanged; verified count stays 137. Evidence:
  `evidence/wave16-batch16/EVIDENCE.md`.

Pending in this session:

- Tinsel audits completed: OID found one real NULL+`add(0)` UB for zero-size input
  (fixed, rebuilt #101, re-gated 3/3); sg_split reported no concrete defects (2/2 KUnit,
  including the mapped case); textsearch found the `ts_state.cb` alignment UB and the
  duplicate-registration NULL-name issue, both fixed and re-gated. deepseek-v4.1-flash
  fallback verification returned empty responses twice and is not counted.
- The shared `zcode-batch1-src` tree contains an unrelated foreign `once_rust` KUnit crash
  (`kthread_stop` NULL dereference). It is not part of these waves; the evidence uses
  per-suite `kunit.filter_glob` boots to avoid it.

Suggested next migration candidates, in rough order of readiness (historical session snapshot, now superseded: prime_numbers/list_debug/sys_info were subsequently migrated and prime_numbers/list_debug/sys_info are among artifacts later affected by the mass-transcription paradigm shift; use the closure-aware "Exact next actions" above rather than treating this as a current queue):

1. `lib/math/prime_numbers.c` (262 lines; test at `lib/math/tests/prime_numbers_kunit.c`;
   `CONFIG_PRIME_NUMBERS` is unset, so the test needs the symbol enabled and the
   implementation object renamed). The RCU reader is no longer a blocker:
   `kernel::sync::rcu::Guard` wraps the `rust_helper_rcu_read_lock/unlock`
   helpers, and `bindings::kvfree_call_rcu` is available (the C macro itself
   casts `&p->rcu` to `kvfree_rcu_head *`). The remaining blocker is the static
   `DEFINE_MUTEX`: Rust's `GlobalLock` needs a runtime `init()`, which leaves a
   pre-init window that C does not have, and the raw `bindings::mutex`
   self-referential `wait_list` cannot be const-initialized safely. A faithful
   static-mutex strategy is required before porting.
2. `lib/objagg.c` (existing `test_objagg` module; needs `rhashtable`/`ida` headers added to
   `rust/bindings/bindings_helper.h` first).
3. `lib/list_debug.c` / remaining small lib files that are built in this config (each needs
   its own KUnit harness; several debug-only files are not built on x86).
4. Native consumer tests for the migrated AEAD/crypto paths (IPsec/WireGuard-style).
   The scatterlist in-place vector for `chacha20poly1305_*_sg_inplace` is now covered
   by Wave 11; multi-entry scatterlists remain open.
5. `lib/sys_info.c` is done (Wave 12). The reusable finding is that initcalls are
   4-byte `.long sym - .` entries under `CONFIG_HAVE_ARCH_PREL32_RELOCATIONS`, and
   sysctl registration can use a local `__register_sysctl_init` extern plus a
   cfg-gated handler, so no bindgen change is required.
   `lib/iomem_copy.c` was rejected for now: on x86 it compiles to an empty object
   (`arch/x86/lib/iomem.c` owns the live symbols), so a Rust replacement could not be
   linked or gated here without arch-conditional exports.
   `lib/usercopy.c` remains rejected: its implementation is built from `__user`
   inline accessors/asm (`user_read_access_begin`, `unsafe_get_user`,
   `_inline_copy_from_user`) that have no callable symbols.

### Open global blockers (not satisfied by any wave so far)

- **Full security scan**: the last pre-push Mimosa scan reported incomplete
  `library_source` and partial `callgraph` coverage. No project-wide security claim is made
  and a complete scan must be re-run before one can be.
- **Sanitizers**: KASAN and KCSAN boot gates are now closed for the 13 migrated
  crypto/lib suites (2026-12-06): KASAN `GENERIC`+`INLINE` 13/13 suites, 59/59
  tests, 0 reports; KCSAN 13/13 suites, 59/59 tests, 0 data races, selftest 3/3.
  KASAN instruments Rust (`RUSTFLAGS_KASAN`); KCSAN does not instrument Rust in
  this tree (no `RUSTFLAGS_KCSAN`), so its result covers C and the C/Rust
  boundary only. Evidence: `evidence/sanitizer-gate-20261206/`.
  UBSAN, KFENCE and KMEMLEAK boots remain outstanding. LOCKDEP boot is blocked
  by zeroed-spinlock Rust ports under the DEBUG_SPINLOCK that PROVE_LOCKING
  forces; only targeted object compilation is possible (see Wave 13).
- **Fuzzing**: no syzkaller/syzbot reproduction or continuous fuzzing has been run against
  the migrated crypto/lib interfaces.
- **Performance**: no benchmark comparison against the C implementations; `BENCHMARKS.md`
  has no measurements for these waves.
- **Architectures**: no 32-bit, ARM, ARM64, RISC-V or other non-x86 build/boot; arch
  acceleration hooks are generic-only and documented per file.
- **ABI coverage**: several composite `lib*` objects were force-linked because their Kconfig
  symbols are unset in the minimal gate config; the real `=y/m` link path and module loading
  are unverified for those files.
- **Remaining foundation gaps**:
  - `lib/textsearch.c` and its three algorithms (`ts_kmp.c`, `ts_bm.c`, `ts_fsm.c`) are
    migrated with a raw-spinlock registry; the RCU reader path is intentionally replaced and
    this concurrency/performance difference is documented. No C textsearch object remains.
  - `lib/prime_numbers.c` relies on RCU readers and `kfree_rcu` reclamation for its global
    sieve. A spinlock/mutex substitute would either serialize atomic readers or leak; this
    is a semantic change, not a 1:1 port.
  - Kernel Rust here has no const-initializable static spinlock/mutex path. Patches
    `0138-gf128mul-rust.patch` and `0139-mldsa-rust.patch` add only the exact
    `rust_helper_kzalloc` and `rust_helper_kmalloc` primitives needed by those
    migrations; several remaining files still need `__kmalloc_noprof` wrappers or
    other allocation/zeroing forms.
  - Next engineering step is a reusable Rust RCU/list/module-ref foundation (and the
    corresponding `bindings_helper.h` includes), then these files can be ported without
    weakening semantics. The exploratory `linux/textsearch.h` bindings change was reverted
    rather than left half-integrated.

### Binding/foundation surface status after patch 0132

Patch `0132-bindings-foundation-surface.patch` is accepted only as primitive
infrastructure, not as migrated implementation coverage. It closes 17 of 22
curated binding gaps. The remaining explicitly deferred gaps are:

- `__warn_printk` and full WARN machinery (arch/config-dependent);
- `arch_spinlock` internals (must not be de-opaqued casually);
- `c_long` report/type-mapping cleanup;
- direct `tty_struct.legacy_mutex` access (needs exact tty lock-order design);
- direct `tty_struct.termios` access (needs deliberate projection/accessor design).

Accepted instrumentation/config limitations are recorded in
`evidence/bindings-foundation/EVIDENCE.md`; future consumers must restate and
validate their own locking, allocation, constness, and configuration contracts.

## Build environment recovery facts (learned 2026-12-22, cost-heavy rediscovery)

The validation build environment on the cloud VM requires all of the following,
and silently breaks in costly ways when any piece is missing:

1. clang/bindgen toolchain is NOT on the default PATH. It lives at
   `/home/ubuntu/.cache/llvm-rust/bin` with libclang at
   `/home/ubuntu/.cache/llvm-rust/lib`. Correct invocation:
   `env PATH=/home/ubuntu/.cache/llvm-rust/bin:$PATH LIBCLANG_PATH=/home/ubuntu/.cache/llvm-rust/lib make O=<builddir> LLVM=1 ...`
   run with cwd = the source tree, NOT inside the build directory.
2. The correct validation `.config` for the simd-dim-net tree is the net-enabled
   lineage (`/home/ubuntu/bindgen-control-build/.config` on the VM), carrying
   `CONFIG_NET=y` (required since batch 0143 dim helpers reference `rtnl_lock`/
   `rtnl_unlock`), `CONFIG_RUST=y`, and `CONFIG_RUST_OVERFLOW_CHECKS=y`. The
   asn1-era config lacks CONFIG_NET and its use in the shared build directory
   silently broke the final link until root-caused on 2026-12-22.
3. `CONFIG_RUST_OVERFLOW_CHECKS=y` means Rust integer overflow checks are active
   in ALL builds: exact C wrapping arithmetic must use explicit `wrapping_*`
   operations in every artifact, always.
4. `make olddefconfig` CANONICALLY REORDERS `.config`: `CONFIG_RUST=y` moves from
   the top-of-file area to its Kconfig position (~line 258). Checking with
   `grep ^CONFIG_RUST | head` produces a false "dropped" diagnosis; always use
   `grep -n "^CONFIG_RUST="` exactly. (Misdiagnosis of this cost significant time
   on 2026-12-22.)
5. `make <obj>.o` object-only builds do not run the rust crate/bindings pipeline.
   After changing `rust/helpers/*` or bindings inputs, regenerate with
   `make O=<builddir> LLVM=1 rust/` from the tree first.
6. Helper bindings: bindgen exposes `rust_helper_foo` as `bindings::foo` — the
   `rust_helper_` prefix is stripped in the Rust-visible name but kept as the
   link symbol. Artifacts must call the stripped names.

## 2026-12-22 — preempt_enable composition divergence in banked artifacts (batch-0210 find)

Object-level comparison during batch 0210 (kernel/irq_work.c) established
that x86 `preempt_enable()`'s conditional schedule is the inline-asm call
`asm volatile("call preempt_schedule_thunk" : ASM_CALL_CONSTRAINT)`, NOT
a C function call. The composition banked in lib/vsprintf.c.rs and
lib/test_objpool.c.rs uses an extern call to `preempt_schedule` — a real
vmlinux symbol but the wrong entry discipline (the thunk exists for
asm-level calling-convention reasons). Boot-tolerated because the
conditional-schedule path rarely fires in exercised paths and the two
symbols converge in practice, but object-level divergent. Refinement
queued: replicate the asm-call-thunk form in both banked artifacts and
revalidate. Same caution applies to any future preempt_enable consumer.

## 2026-12-22 — WARN_ON_ONCE collapse refinement (batch-0210 find)

The batch-0200 resolution "discarded side-effect-free WARN conditions
transcribe to no code at all" is partially wrong: object-level evidence
in kernel/irq_work.o shows pure memory-reading conditions (cpu_is_offline,
in_nmi) DO survive in upstream's compiled object (the __cpu_online_mask
undefined reference proves it). Correct resolution: the warn machinery
collapses but the condition evaluation is emitted and discarded. Audit
note: re-audit of task_work.c (batch 0209) shows NO divergence — its only
WARN sites are the value-used WARN_ON_ONCE(task != current) (correctly
transcribed) and the constant WARN_ON_ONCE(1) (genuinely zero code). The
refined rule applies only to memory-reading discarded conditions;
task_work needs no change.

## SYS-EXPORT-GPL — export license-string divergence (2025-12 batch-0212 audit find) — RESOLVED batch 0214

**Class**: systematic, object-level observable, boot-tolerated.
**Finding**: upstream `kernel/irq_work.c` (and the majority of migrated
files) use `EXPORT_SYMBOL_GPL`, whose `.export_symbol` records carry the
license string `"GPL"`. Migrated artifacts emit plain
`kernel::export_c_symbol!` records with an empty license string. Verified
for irq_work_queue/run/sync; very probably program-wide wherever the
macro was applied. `kernel::export_c_symbol_gpl!` exists in
rust/kernel/export.rs and emits the correct `"GPL"` record.
**Impact**: module-linkage semantics only (GPL-only symbol resolution);
built-in boot unaffected — validated by 1231/0 across all batches.
**Treatment**: (1) all new migrations must use the GPL variant where
upstream uses EXPORT_SYMBOL_GPL — implemented in batch 0212 (async.c);
(2) program-wide sweep + delta-patch refinement queued as a standalone
batch (same mechanism as batch-0211 preempt refinement). Audit scope:
every `.rs` artifact's export set vs upstream EXPORT_SYMBOL*_GPL lines.

## SYS-DEBUG-LIST — missing valid-check guards across list consumers (2025-12 batch-0212 audit find) — RESOLVED batch 0213

**Class**: systematic, object-level observable, behaviorally observable
under memory corruption (upstream reports+skips insertion/deletion;
migrated artifacts corrupt silently). Boot-tolerated in validation so
far because validation does not inject list corruption.
**Finding**: CONFIG_DEBUG_LIST=y makes `__list_add_valid_or_report` /
`__list_del_entry_valid_or_report` live conditional guards in
`__list_add` / `__list_del_entry` — proven in the pristine async.o
disassembly (batch 0212 evidence). Spot-check of the corpus shows the
guards present ONLY in kernel/async.c.rs; missing in at least:
kernel/irq/resend.c.rs, kernel/irq_work.c.rs, mm/mmzone.c.rs,
lib/lwq.c.rs, lib/klist.c.rs, lib/parman.c.rs, lib/plist.c.rs,
lib/test_xarray.c.rs, lib/percpu_counter.c.rs,
lib/tests/hashtable_test.c.rs (grep-scoped; per-file applicability
depends on which list primitives each uses — list_splice/llist/
careful variants carry no checks; __list_add and __list_del_entry
consumers do). plist.c.rs additionally hand-rolls store ordering
through a List abstraction — ordering exactness of the plain stores
is compiler-reorderable but must be re-verified during the sweep;
WRITE_ONCE volatility of the final store must be confirmed per file.
**Treatment**: batch 0212 implements exact guards in async.c. A
dedicated refinement batch must: (1) enumerate every list-operation
transcription corpus-wide; (2) per file, determine which primitives
route through the checked paths in upstream 7.3.7; (3) delta-patch
exact guards (+ volatility confirmation) using the batch-0211
series-consistent mechanism with object-level verification against
pristine objects; (4) full revalidation per file.


### SYS-DEBUG-LIST resolution record (batch 0213)
Full corpus inventory adjudicated: klist/parman/percpu_counter use
bindings:: shims compiling exact upstream macros (exact by construction);
hlist/llist consumers (resend/irq_work/lwq/hashtable_test) not applicable
(DEBUG_LIST covers circular list_head only). Five files delta-patched:
async.c.rs (guard-scoping correction — INIT_LIST_HEAD unconditional),
mmzone.c.rs (guard inserted), plist.c.rs (three primitives rewritten to
exact ordering/WRITE_ONCE/guards; list_empty READ_ONCE volatility),
test_xarray.c.rs (list_del_init poison-free exact composition + READ_ONCE),
test_list_sort.c.rs (exact ordering/WRITE_ONCE/guard). Object-verified:
pristine plist.o has exactly 6 valid_or_report references; corrected
plist_rust.o exactly 6. Boot 1231/0 on refined artifacts; byte-exact
closure both directions. Composition note: CONFIG_DEBUG_LIST=y compiles
out the CONFIG_LIST_HARDENED fast-path inline checks — the or_report
symbols are called directly exactly as transcribed.

## SYS-OBJPOOL-INLINE — objpool pop/push header-inline layer unmigrated (batch-0214 find)

**Class**: structural divergence, load-bearing deviation, documented.
**Finding**: upstream objpool_pop/push are `static inline` header functions
(include/linux/objpool.h) compiled inline by every consumer; upstream
exports nothing for them. The migration transcribed them as real
cross-object functions with EXPORT_SYMBOL_GPL records upstream never has.
test_objpool.ko (module) resolves them through the export mechanism —
removing the exports fails modpost (verified). The boot-passing state
requires this deviation until the exact fix lands.
**Exact fix path**: transcribe the objpool.h inline layer (pop/push +
__objpool_try_get_slot/__objpool_try_add_slot chains — cmpxchg_acquire,
per-cpu wrap iteration, raw_local_irq machinery — all banked composition
classes) as per-consumer inline compositions in test_objpool and any
future consumers; then remove the real symbols and spurious exports.
**Scope note**: this is the general header-inline transcription question
— functions upstream consumers compile inline vs migration's cross-object
real symbols. The xarray xas_* "missing exports" finding is the same
class: upstream exports real xas functions; the migration transcribed
xas machinery as per-consumer compositions — the exports can't exist
because the real symbols don't. Both documented here as one structural
class: HEADER-INLINE TRANSCRIPTION STRATEGY.

## SYS-ASM-ALTERNATIVES — x86 asm-alternatives transcription infrastructure (batch-0216 find)

**Class**: infrastructure gap, pervasive, documented deviation path exists.
**Finding**: 7.3.x removed CONFIG_X86_5LEVEL — LA57 detection is
unconditionally runtime. Every pgtable_l5_enabled() ternary
(MAX_PHYSMEM_BITS, VMALLOC_SIZE_TB, virtual mask shift) compiles as
alternative-patched instruction selection with .altinstructions
descriptors and .altinstr_aux fallback bitmap tests. The same
static_cpu_has/asm-alternatives machinery underlies hundreds of
cpu_feature_enabled sites kernel-wide. Rust cannot yet emit these
sections. **Current path**: shim-mediation (rust/helpers compiles
upstream inline verbatim — alternatives included, semantics exact,
documented deviation: extern call vs inline-patched). First consumers:
rust_helper_pfn_valid, rust_helper_is_ioremap_addr (batch 0216 iomem).
**Exact fix**: implement .altinstructions/.altinstr_aux emission via
global_asm with exact struct alt_instr descriptor format, then refine
shim-mediated sites (the 0213/0214 sweep pattern). High value — the
mechanism is pervasive across future arch-facing migration.

## SYS-EXPORT-ADDRESSABLE — .discard.addressable export micro-divergence (batch-0217 find)

**Class**: systematic micro-divergence, zero runtime impact, documented.
**Finding**: upstream EXPORT_SYMBOL* emits __ADDRESSABLE(sym) with every
export — a .discard.addressable section entry forcing symbol emission.
The banked export_c_symbol* macros do not reproduce the section. Impact:
zero — .discard sections are linker-discarded before vmlinux, and the
macro's .quad reference already forces emission (the section's only
purpose). Object-level exactness diverges by one 8-byte discard-section
entry per export. Verified in pristine ksysfs.o (one entry for
kernel_kobj). Fix path: extend banked macros with the discard-section
emission — uniform since every artifact uses the same macros; refinement
sweep would re-verify emission shape across the corpus.

## SYS-COMPLETION-KEY — CLOSED: false alarm, verified correct

**Raised batch 0226, resolved batch 0227.** The sweep's object-level
verification disproved the central claim: all three artifacts already
emit the correct composition — a real bss key pointer (not NULL) with
1-byte LOCAL key objects byte-matching pristine:

- akcipher_rust.o: `.bss` rdx relocation identical to pristine; key
  object 1 byte both (rustc emits the zero-length-array static as a
  1-byte minimum object — object-level convergence regardless)
- test_objpool_rust.o: `.bss+0x1` relocation identical to pristine at
  both call sites; 1-byte keys both
- api_rust.o: 1-byte key exactly as pristine

Root cause of the false positive: misreading of batch-0223 evidence
notation ("zero-static key" meant zero-initialized static, not NULL).
Audit discipline note: verification-before-correction prevented an
unneeded artifact modification. No action required — entry retained as
a diligence record.

## SYS-ECB-FINAL-CONST — cosmetic dead-constant error in ecb.c.rs

kernel-rust/crypto/ecb.c.rs carries a dead definition
`CRYPTO_LSKCIPHER_FLAG_FINAL = 0x1` — the correct upstream value is 0x2
(CRYPTO_LSKCIPHER_FLAG_FINAL bit 1; CONT is bit 0). Dead code in ecb —
the constant is never used there (ecb_crypt ignores flags) so the
verified object is unaffected. Discovered in batch 0228 when the
inherited definition collided with cbc's correct load-bearing use
(pristine object-verified testb $0x2). Fix class: single-line correction
to ecb.c.rs; no object impact; do with any future ecb-adjacent batch.

## SYS-REQ-MASK — RESOLVED: wrong CRYPTO_TFM_REQ_MASK in four closed artifacts

Found during batch 0231 (lskcipher) constant cross-verification: the
ecb-derived shared infrastructure carried CRYPTO_TFM_REQ_MASK =
0x00000700 vs the header-authoritative 0x000fff00 (include/linux/
crypto.h:149). Impact assessment:
- **ecb.c.rs: LOAD-BEARING** — lskcipher_setkey_simple2 is ecb-local
  upstream machinery emitted in the object; the wrong mask produced
  movl $0x700/movl $0xfffff8ff vs pristine movl $0xfff00/
  movl $0xfff000ff — a real semantic divergence in flags propagation
  (bits 0x800-0xff000 incorrectly stripped/passed). Boot passed because
  the flags exercised in practice (MAY_SLEEP 0x200 family) sit within
  the wrong mask's coverage — latent, not benign.
- cbc/algboss/crypto_null: dead constants (cbc/crypto_null use the
  shared-simple machinery from lskcipher.c, not local copies) —
  cosmetic, zero object effect.
Resolution (same-day corrective sweep amending the already-pushed series): all four artifacts corrected to
0x000fff00; ecb object re-verified instruction-identical to pristine
(both immediates); patches 0227-0230 embedded artifact content
surgically corrected (content-only, hunk structure unchanged);
manifest shas updated; full rebuild + boot revalidation; reconstruction
audit re-run. Also fixed pre-existing latent algboss unnecessary-unsafe
warnings surfaced during the rebuild.
**Verification-gap lesson banked**: object comparison spot-checks must
include flag-mask immediates, not just sizes/offsets — same-length
instructions with wrong immediates pass size comparison silently.
Root cause: the constant was transcribed from memory during the ecb
batch rather than header-verified; the object-verification composition
checks in that batch did not cover the setkey propagation immediates.

## qrwlock artifact REJECTED at integration verification (batch 0250)
Subagent G's qrwlock_rust.rs uses `rust_helper_*` extern wrappers
(rust_helper_arch_spin_lock etc) — symbols of the upstream Rust-for-Linux
framework that do not exist in this transcription architecture. Correct
composition: inline cmpxchg fast path + queued_spin_lock_slowpath extern +
__preempt_count, as the verified qspinlock artifact demonstrates.
Needs retranscription from the qspinlock pattern.

## version-timestamp banner regeneration (documented debt, batch 0255)

The C build regenerates init/version-timestamp.o at final-link time with a
fresh UTS_VERSION (build number + timestamp) via scripts/link-vmlinux.sh and
the generated utsversion.h. The Rust transcription emits the banner and the
init_uts_ns version field as fixed global_asm strings captured at migration
time (#190). Cosmetic only — uname/banner text; no behavioral impact; boot
comparisons already filter the banner line. Proper fix: Makefile rule
generating a per-build asm fragment (parallel to utsversion.h) included by
the rust global_asm via .include — deferred as build-system machinery work.

## version-timestamp banner regeneration debt (0255, unresolved)

`init/version-timestamp.c` is a hybrid file: real translatable content (init_uts_ns,
linux_banner composition) but embeds UTS_VERSION which upstream refreshes at final-link
via regenerated `include/generated/compile.h`+`utsversion.h`. The Rust artifact hardcodes
the banner (currently #190 while build count is #193+ — observable drift, boot banner
shows stale number). kbuild freshness mechanism (dependency-triggered rebuild) does not
propagate generated-header values into rustc compilation.

Proper fix (future): generate a rust-include fragment at final-link time mirroring the C
mechanism — moderate build-machinery surgery in scripts/link-vmlinux.sh + kbuild rust rules.

Interim mitigation executed at batch closeout: refresh the hardcoded string in
kernel-rust/init/version-timestamp.c.rs from build/include/generated/utsversion.h so each
closed batch carries a banner consistent with its own final link.

## Scope anomaly: config-dead migrations (adjudicated 2026-12-27 — ACCEPTED, documented)

Discovery: Q56's pcips2 caveat exposed that ~29 wired `_rust.o` objects sit behind unset-CONFIG Makefile conditionals — files migrated (mostly early closed batches: lib/btree, hweight, oid_registry, ts_*, asn1, sg_split, ucs2_string, memregion, iommu-helper, errname, check_signature, clz_tab, ashldi3/ashrdi3/lshrdi3/muldi3/cmpdi2/ucmpdi2, devmem_is_allowed, hash_info, test_div64, test_mul_u64, find_bit_benchmark, textsearch, spinlock-debug lines, ax88796b) that are NOT compiled under the current kernel config.

Adjudication: ACCEPTED, no remediation. Rationale:
- Zero kernel-binary impact: dead conditional lines evaluate to nothing; vmlinux identical either way
- Transcriptions are byte-exact verified — correct artifacts, merely outside config-enabled scope
- Any complete C-to-Rust conversion needs them eventually — ahead-of-schedule completions
- Closed-batch revert surgery costs hours for zero binary difference

Corrected in-batch cases (zero cost): pcips2 + ff-memless (batch-0261 era composition errors) — Makefile reverted, C restored, artifacts purged.

Hardened discipline going forward: vein composition strictly from compiled-object presence in the pre-migration build, cross-checked against CONFIG states. Subagents forbidden from self-compiling missing references — absence of a pristine reference is now a STOP condition (it indicates out-of-scope).

## /init ENOENT boot failure — RESOLVED as harness defect (2026-12-28)

The boot failure ending in `Kernel panic - not syncing: No working init found`
was not a kernel exec/binfmt defect. The harness initramfs contained a
dynamically linked host busybox whose ELF interpreter
(`/lib64/ld-linux-x86-64.so.2`), libc, and libresolv were absent; every exec
therefore failed with ENOENT before userspace started. Evidence:
`evidence/session-closure-20261228/enoent-initramfs-evidence.txt`.

Three positive controls proved the kernel machinery: a static binary as `/init`
booted, a static-busybox shell-script `/init` booted, and dynamic busybox booted
when the interpreter and libraries were deliberately included. Commit
`e0b2ade0` repaired `tools/run_baseline_qemu.sh` to use the project static
busybox and rootless `gen_init_cpio` device-node generation. Do not treat the
historical ENOENT panic as an open kernel issue.

## commit_merge crash — ROOT-CAUSED and repaired (2026-12-28)

The earlier upstream-latent adjudication was wrong.  The crash was a migration
defect in the source-level `mm/vma_exec.c.rs` port, not in the byte-exact
`mm/vma.c` object payload and not upstream Linux.

Mechanism:
- upstream `struct vma_merge_struct` is 0x90 bytes in this config;
  `copied_from` is at 0x80 and the bool-bitfield byte is at 0x88
  (verified with a migration-config layout probe)
- the Rust mirror omitted `copied_from`, making the object only 0x80 bytes.
  `relocate_vma_down()` therefore zeroed only the tail through 0x7f while
  upstream zeroes through 0x8f.  `copied_from` and the adjust/remove bitfield
  byte consumed stale kernel-stack memory
- `vma_expand()` reads `copied_from` at 0x80; `commit_merge()` reads the
  bitfield at 0x88.  When stale bit 0x10 (`__adjust_next_start`) was set while
  `next==NULL` (as VMG_STATE correctly leaves it in this path), the
  `vmg->next->vm_end` load at `commit_merge+0x26` faulted at address 8
- gdb capture before the fix: one exec had `copied_from=0xffffffff8100134a`,
  the next had `copied_from` equal to a kernel-stack pointer and
  `boolbyte=ff` with `next=0` at the faulting instruction
- mm/vma.c, mm/mmap.c and lib/maple_tree.c all re-verified BYTE-EXACT against
  their oracles; their oracle objects have no bsearch/objpool relocations, so
  the stripped-header corruption class is not implicated

Repair and validation:
- `kernel-rust/mm/vma_exec.c.rs` now represents `copied_from` and carries
  compile-time size/offset assertions (0x90/0x78/0x80/0x88); synced to
  `tree/mm/vma_exec_rust.rs`
- oracle interface comparison remains MATCH; fixed gdb capture shows
  `copied_from=0 boolbyte=00` at `vma_expand` entry
- default ASLR boots without `norandmaps`: 5/5 clean, versus 3/3 crashing before
  the fix. Archived audit summary:
  `evidence/session-closure-20261228/commitmerge-boot-audits.txt`; forensic
  extract: `evidence/session-closure-20261228/commitmerge-final-evidence.txt`


## 2026-12-28 consolidation (wave-1/2 era)

### Resolved this era
- Object-level corpus instrumented-contamination purge + full clean regeneration (26,666 artifacts at that snapshot; the manifest later had 26,667 rows before the 2026-12-29 duplicate-lzo collapse and now has 26,666)
- Comma-filename pipeline escaping (staging + crate sanitization) — corpus attempt coverage 100%
- Config-fidelity doctrine established — oracle-config mirrors vs migration-config reality resolved
- Bindgen allowlist repair: +25K binding lines; netevent/fsstack/hotdata/secure_seq/vivaldi/consolemap classes bound
- Migration-tree header divergence was initially hand-enumerated as exactly 2 files (bsearch.h, objpool.h). A later undocumented 103-file claim was audited on 2026-12-29 and withdrawn as irreproducible: the include-tree census is exactly those 2 files, with only `rust/bindings/bindings_helper.h` additional in the full-source `.h` census. `bsearch.h` was the corrupt-oracle inline-reduction case and remains stripped-dangerous by construction (active oracle repaired); `objpool.h` remains a deliberate composition divergence. See `evidence/header-divergence-audit-20261229.txt`.

### Open — structural
1. Validation envelope bounded by minimal migration config (~1,066 units meaningful; 314 frontier).
   Expansion sequencing proposed in COMPLETION_MATRIX — awaits frontier progress or direction.
2. icmp6_send/firmware_request_builtin binding absences are config-faithful — would resolve
   automatically under expanded config.
3. Dependency-graph quality follow-ups: cycle-detection levels>2 surprise, edge-extraction
   completeness for asm-level references, compiler-generated boundary-symbol noise.
4. Binding-debt classes remaining: driver-internal headers (drivers/tty/tty.h,
   firmware_loader/firmware.h) are not include/-visible to bindgen without path plumbing;
   sysfs variadic tracepoint macro composition (unrepresentable — documented permanent).
5. ~~Probabilistic boot defect~~ RESOLVED as a pipeline blocker: the 15-boot
   characterization completed 15/15 clean, and the separate `commit_merge+0x26`
   ASLR-sensitive crash was root-caused to the `vma_exec` `copied_from` layout
   omission and repaired in commit `b8b08ab4` (5/5 default-ASLR boots clean).
   Intermittent boot incidents still require per-incident forensics, but no open
   statistical boot-crash class remains.
6. xe/display composite-member coverage gap: 879 objects structurally unreachable under
   builtin allyesconfig (DRM_XE=m requirement) — legitimate boundary, documented.

## Terminal residual class for the current byte-exact wave (4 units)

The earlier blanket explanation ("migration-tree headers diverge for errname,
memregion, oid_registry, and test_bitmap") was too broad. Direct probes show four
distinct mechanisms; the probed unit-specific headers named in the evidence are
byte-identical to pristine 7.3.7. These units remain excluded from the current
automated wave, but not because of one shared header-conflict class. Full probe
record:
`evidence/session-closure-20261228/terminal-residual-probes.txt`.

- `lib/errname`: `CONFIG_SYMBOLIC_ERRNAME` is unset, so the pristine-identical
  header activates its fallback `static inline const char *errname(int err)`.
  Compiling pristine `errname.c` then fails with `redefinition of 'errname'` at
  `errname.c:217` versus `include/linux/errname.h:10`. A diagnostic
  `-DCONFIG_SYMBOLIC_ERRNAME` compile succeeds and its transcription can be
  byte-exact, but that is a hypothetical enabled-config object, not a
  migration-config-faithful oracle.
- `lib/memregion`: `CONFIG_MEMREGION` is absent/off, so the pristine-identical
  header activates fallback static-inline `memregion_alloc`/`memregion_free`.
  Pristine `memregion.c` fails with redefinitions at `memregion.c:9/15` versus
  `include/linux/memregion.h:18/22`. As with errname, `-DCONFIG_MEMREGION` is a
  successful hypothetical-config probe only.
- `lib/oid_registry`: stock `regen_oracle.py` fails with
  `fatal error: oid_registry_data.c: No such file or directory` because it does
  not replicate the kbuild generated-source rule
  (`build_OID_registry` → `oid_registry_data.c`). This is a generator harness
  gap, not a header conflict. Manually generating that file in `/tmp` allowed a
  probe compile and byte-exact transcription, but `CONFIG_OID_REGISTRY` is off,
  so this is still outside the config-faithful automated oracle pipeline.
- `lib/test_bitmap`: `CONFIG_TEST_BITMAP=y`, the oracle exists, and a pristine
  probe compile succeeds; oracle absence is not the blocker. The oracle contains
  two distinct ELF sections both named `.init.rodata`: one 0x2258-byte
  `A`/progbits/align-16 section and one 8-byte `AM`/progbits/align-1/entsize-8
  section. The transcription emits both with `.pushsection .init.rodata`; LLVM's integrated
  assembler resolves the second by name and rejects it with `changed section
  flags` and `changed section entsize`. `mass_transcribe` therefore reports
  `compile-fail-restored`. This is a duplicate-same-name-section representation
  boundary in the transcription generator/assembler, not a header conflict.

Disposition: no repair was integrated in this closure pass. The first three are
terminal for the minimal migration config unless that config is deliberately
expanded or a documented hypothetical-config oracle class is accepted;
`test_bitmap` requires generator support for same-name sections with different
flags/entities (or an explicit accepted-divergence policy).

## Strict byteverify sweeps: 491/491 transcriptions BYTE-EXACT; five non-transcription FAIL rows (2026-12-28)

Machine-readable closure data: `data/byteverify-mass-20261228.json` (raw
results), `data/byteverify-input-20261228.txt` (original input artifact list),
`data/byteverify-definite-input-20261228.txt` (expanded definite-transcription
input), and `evidence/session-closure-20261228/byteverify-summary.txt`
(population split plus harness caveats). The original sweep verdicts are 191
`BYTE-EXACT` plus five `FAIL`, but the input list was not 196 transcriptions:
exactly 191 rows carry `validation_level='byte-exact-transcription'`, and all
191 pass. The five FAIL rows are source-level/composition artifacts included in
the same file list; strict object byte/reloc equality was never their
validation claim.

Expanded post-repair closure: the definite-transcription input contains all 491
migration-era artifacts with explicit object-level transcription headers —
exactly the original 191 transcription rows plus the 300 rows initially absent
because validation metadata was stale or the input list omitted them. The
repaired verifier reports **491/491 BYTE-EXACT** with zero issues
(`evidence/session-closure-20261228/byteverify-definite-postrepair.{json,log}`).
This is strict section-byte/relocation validation for the explicit migration-
era transcription population only; it is not evidence of genuine source-level
Rust authorship and does not cover the coverage-only allyesconfig corpus.

Two harness caveats are part of the archived result interpretation. First, the
pre-repair archived JSON truncates each issue list at eight entries, so the
md5/objpool rows omit later text/relocation scale differences. Second, the
pre-repair `mass_byteverify.py` extracted sections by name through objcopy and
could not represent multiple same-name sections. For aead/kpp the Rust
artifacts emit `.modinfo` as three same-name file/license/description sections
while the C oracle has one contiguous section; direct ELF extraction shows the
concatenated modinfo bytes are exactly identical. The archived
`diff:.modinfo(109vs70)`/`diff:.modinfo(86vs50)` entries are therefore harness
extraction artifacts, not missing metadata keys. The verifier has since been
hardened; the original-input post-repair sweep in
`evidence/session-closure-20261228/byteverify-mass-postrepair.{json,log}`
reproduces exactly 191 BYTE-EXACT plus these five FAIL rows and removes the
false aead/kpp modinfo entries. The residual differences are:

- `crypto/aead`: interface-oracle-match source-level artifact. Real strict
  differences: duplicate-section `.modinfo` layout/flags, missing
  `.discard.addressable` export-addressable metadata, `.text` 975→884 bytes,
  relocation count 50→37. The text/reloc deltas are source-level function
  ordering/codegen representation differences.
- `crypto/kpp`: same class: duplicate-section `.modinfo` layout/flags, missing
  `.discard.addressable`, `.text` 287→233, relocations 27→21.
- `lib/crypto/md5`: source-level artifact with embedded validation content.
  Strict diff includes `.data` 0→1456, missing `.modinfo` and
  `.discard.addressable`, extra `.kunit_test_suites`/rodata/`.text.unlikely`
  content, `.text` 2873→7900, relocations 29→490. The enlarged text/data
  population is deliberate validation content absent from the production C
  oracle; missing module metadata/export-addressable emission is a source-level
  representation divergence.
- `lib/math/div64`: same embedded-validation/representation class: `.data`
  0→952, extra `.kunit_test_suites`/rodata sections, `.text` 24→2188,
  relocations 2→173. The tiny oracle text reflects the x86 arch-override scope;
  the artifact carries validation and cfg-preserving source-level structure.
- `lib/objpool`: migration-tree-composition artifact. The migration tree
  deliberately restructures upstream `include/linux/objpool.h`: pop/push are no
  longer upstream static-inline bodies and are instead implemented out-of-line
  by Rust. An upstream-inline-flavored oracle is therefore invalid by design.
  Strict diff includes `.data` 0→1240, `.export_symbol` 64→96 (the out-of-line
  pop/push export surface), missing `.discard.addressable`, extra
  initcall/KUnit/modinfo/rodata/`.text.unlikely` content, `.text` 907→14414,
  relocations 21→1355.

The archived objpool validation object's `objpool.file=net/core/dev_rust`
modinfo string was investigated and is a standalone-harness defect, not
integrated-tree metadata leakage: `compile_genuine_port.py` inherited the
dev_rust template's `RUST_MODFILE` while the real integrated object correctly
has `objpool.file=lib/objpool_rust`. The harness is repaired to derive the
manifest integrated modfile; objpool remains a deliberate non-byte-exact
composition row for the independent reasons above.

These five rows are documented validation-boundary differences, not newly
discovered semantic defects and not failures among the swept transcription
artifacts (191 in the original input, 491 in the expanded definite-content
sweep). Do not lump them into the separate rbtree/interval-tree
module-vs-builtin oracle-flavor repair class resolved in `5f0fae35`; the
inspected mechanisms here are source-level validation content, codegen/section
representation, and deliberate migration-tree composition.

## Helper-layer coupling class (resolved 2026-12-28)

Pre-transcription artifacts exported oracle-local symbols (lazy_list, raised_list,
distribute_cpu_mask_prev, irq_work_NMI_resume per-cpu statics) as convenience globals.
The rust helper layer (rust/helpers/cpu.c, cpumask.c) was written against those exports.
Byte-exact transcription correctly removed the non-oracle exports, exposing the coupling.
Dead helpers excised — zero users in the validated corpus. Lesson: helper-layer additions
must never depend on non-oracle exports; transcription will expose them.

## CRITICAL ROOT CAUSE (2026-12-28): stripped-inline oracle corruption class

The migration tree's bsearch.h replaces the pristine `__inline_bsearch` implementation
with `#define __inline_bsearch bsearch` — correct for C callers (redirects to the extern),
but catastrophic when compiling bsearch.c itself: the implementation becomes infinite
recursion, which clang tail-collapses into `endbr64; jmp self` — a 5-byte infinite loop.

Chain of destruction: regen_oracle compiled pristine bsearch.c against TREE headers →
corrupt oracle → transcription faithfully copied it byte-exact → validation passed
(byte-exact to corrupt oracle) → vmlinux bsearch = infinite loop → early-boot extable
search (fixup_exception → search_extable → bsearch) spins forever → boot hangs after
"Calibrating delay loop" with zero exceptions, zero output.

Detection: QEMU gdbstub capture of spin RIP + vmlinux symbol resolution.
Fix: regenerate oracles for inline-stripped units with PRISTINE include precedence.
Scan confirms bsearch.h is the only significantly-stripped header — class contained
(`evidence/session-closure-20261228/bsearch-oracle-scan-evidence.txt`).

Lesson: byte-exact transcription is only as sound as the oracle. Oracle provenance
audits must verify the oracle compiles correct LOGIC, not merely compile successfully.
