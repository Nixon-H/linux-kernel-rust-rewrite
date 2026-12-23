# LINUX-RUST — Full 1:1 Port Implementation Plan

Status: planning artifact. No migration status is changed by this document.
Current checkpoint: 118 VERIFIED files on `zcode/parallel-lib-batch-20261205`
(`25bcf04`), x86_64-only validation scope.

## 1. What "all 66k files" actually contains

The inventory indexes 96,093 files:

| Kind | Count | Portable to a Rust translation unit? |
| --- | ---: | --- |
| C source | 37,387 | Yes — primary target |
| C header | 27,194 | No. Headers are API/bindings surfaces, not standalone TUs; covered through their C consumers and `bindings_helper.h` |
| Assembly | 1,359 | Only with per-arch Rust `asm!` or a documented block |
| Devicetree | 6,466 | Data, not code — `NOT_APPLICABLE` |
| Build/tooling | 6,820 | Scripts/Kconfig/Makefiles — separate modernization track, not kernel Rust |
| Non-implementation | 16,371 | Docs/config/licences — `NOT_APPLICABLE` |
| Rust source | 496 | Already Rust |
| **Total** | **96,093** | |

Applicable status today: 65,940 (118 VERIFIED + 65,822 NOT_STARTED); 30,153 N/A.

A literal "one Rust file per one of 66k files" is not technically meaningful: 27k headers,
6.5k DTS and 6.8k tooling files do not become kernel Rust TUs. The meaningful full-port scope is:

- **S1:** 37,387 C sources → Rust translation units.
- **S2:** 1,359 assembly files → Rust `asm!`/arch modules or explicit BLOCKED.
- **S3:** 27,194 headers → consumed via bindings/API reconstruction; audited through S1 consumers.
- **S4:** 13,286 DTS/tooling/non-implementation files → N/A or a separate tooling rewrite.

## 2. Wave model

A wave is the atomic unit of work and evidence:

1. Draft phase — 50–60 parallel swarm jobs (one file per job).
2. Audit phase — risk-based Tinsel/deepseek review.
3. Integration phase — patches, build fixes, one branch.
4. Gate phase — one `make` + one QEMU/KUnit boot + export/hash/reconstruction checks.
5. Evidence phase — per-file hashes, export lines, evidence tree, inventory update, commit.

Drafts remain `NOT_STARTED` until every file in the wave passes the gate. A wave with any
failed file is split: passing files are committed, failures return to the queue.

### Wave sizing by risk tier

| Tier | Examples | Files/wave | Wave count estimate |
| --- | --- | ---: | ---: |
| A — tests/tables/lookup helpers | KUnit ports, hash tables | 40–60 | ~450 |
| B — small leaf algorithms | SM3/SHA-style cores, XOR/hash helpers | 15–25 | ~560 |
| C — wrappers over migrated Rust cores | shash/cipher wrappers, crypto glue | 10–20 | ~450 |
| D — stateful/complex/arch code | MM, net, FS, drivers, SMP, asm | 3–8 | ~750+ |

Using a 60/30/10 split of S1 (small/medium/complex) gives roughly **1,700–1,800 waves for C
sources alone**; counting every applicable file in uniform 50-file waves gives a floor of
**1,319 waves**. S2 adds ~136 waves at 10 asm files/wave. Plan on **1,700–2,000 waves** for the
full S1+S2 scope, plus S4 as a separate track.

## 3. Time estimate

Per 50-file wave, realistic wall time:

| Stage | Small/table wave | Complex wave |
| --- | ---: | ---: |
| Parallel drafting | 10–20 min | 20–40 min |
| Audit | 20–40 min | 60–120 min |
| Integration/build fixes | 30–60 min | 2–6 h |
| Build + QEMU gate | 10–20 min | 20–40 min |
| Evidence/inventory/commit | 10–20 min | 30–60 min |
| **Total** | **1.5–2.5 h** | **4–8 h** |

At 1,700–2,000 waves and a 2.5 h weighted average: **4,250–5,000 engineering hours**.
That is **~18–24 months at 8 h/day**, or **~3.5–4 years at 4 h/day**. The optimistic bound
(60 files/wave, 1.5 h/wave, 1,100 waves) is **~1,650 h ≈ 7–9 months at 8 h/day**. The
pessimistic bound (complex-heavy waves at 6 h) is **>3 years at 8 h/day**.

These estimates exclude:
- host/VM suspension and SSH re-authorization losses (already observed as the main wildcard);
- provider throttling and retry storms;
- files that end BLOCKED because no test/consumer harness exists;
- performance benchmarking and cross-arch validation.

## 4. Stable concurrency

Observed facts from this run:
- a shared OpenCode session with 2–6 concurrent jobs **livelocked** (queue behind one session,
  260 s client timeouts, retries);
- dedicated persistent sessions fixed it; 3–5 jobs per pool were stable;
- Tinsel handled 3–4 concurrent audits;
- deepseek-flash timed out at 16–32 KB prompts and succeeded only on small prompts.

Target topology for 50–60 total workers:

| Pool | Workers | Models | Role |
| --- | ---: | --- | --- |
| OpenCode A | 15 | iceman-contributor-free | implementation |
| OpenCode B | 15 | beam contributor (`reflection/beam-1.0-501b-a23b`) | implementation / second opinion |
| OpenRouter | 15 | stealth/tinsel-alpha | adversarial audit |
| deepseek | 5 | deepseek-v4.1-flash | verification only, small prompts |
| Spare | 5 | any above | retry/absorption |

**Stability rule:** 50–60 is the dispatch target, but the *sustained* ceiling is whatever passes
three consecutive 30-minute windows with ≥95% success and p95 latency ≤10 min. Until measured,
assume a stable ceiling of **30–40 total** and ramp 20 → 40 → 60. If the success rate drops below
95%, reduce in-flight jobs, do not fan out more retries.

### Failure and load redistribution

- One worker dies at 50 in-flight: one job is requeued → **+2%** in-flight load. Negligible.
- One pool dies (e.g., 15 workers): remaining 35 absorb 15 retries → **+43%** offered load;
  cap the queue and pause the wave rather than doubling retries.
- One model endpoint throttles: throughput is fixed, so more workers only increase latency.
  Circuit-break that pool and keep the other pools at their measured ceiling.
- Retry policy: max 2 attempts per job, exponential backoff 5–45 s, then dead-letter. A dead
  letter is never counted as VERIFIED.
- Duplicate retries are keyed by `(source_path, sha256)`; only one draft may survive per key.

## 5. Per-worker context and file allocation

Empirical prompt ceilings in this environment:

| Model | Safe prompt | Hard timeout observed | File policy |
| --- | ---: | ---: | --- |
| iceman | ≤20–25 KB | >25 KB slow/timeout | 1 file per job |
| beam | assume same as iceman until measured | unknown | 1 file per job |
| Tinsel | ≤35 KB | none at 35 KB | 1 audit per job |
| deepseek-flash | ≤8–10 KB | 16–32 KB timeouts | verification slices only |

Rules:
- One source file per implementation job. A coupled group (header + impl + test, or a
  header-only family) may share a job only when the total prompt is ≤25 KB and the group is ≤3
  files with one owner.
- Never send a whole subsystem. Send the file, its directly included headers, and the exact ABI
  contract.
- Rotate sessions every wave (or every 5 jobs in a large wave) so context does not accumulate
  stale drafts. Record `session_id`, model, prompt bytes, response bytes and latency per job.
- If a file exceeds the prompt ceiling, split by function groups (e.g., compression core vs
  wrappers) and reassemble in one TU during integration.

## 6. File ownership, duplicates and sync

- **One writer to the repository:** the integrator agent. Workers never push or edit the branch
  directly; they only produce text artifacts.
- **One owner per file per wave:** the manifest preallocates `source_path`, SHA256, tier, owner,
  session and model. A file may not appear twice in a wave.
- **Duplicate handling:** key = `source_path + source_sha256`. If two drafts exist (retry or two
  models), the verifier score and audit findings decide; the loser is kept under
  `evidence/drafts/<sha>/` but never integrated. Inventory has one record per source.
- **Cross-wave sync:** fetch/rebase the integration branch at the start of each wave. If Devin
  changed the same source, the file is skipped, not overwritten. If a header/bindings change is
  shared, it is applied once in the wave’s integration patch.
- **Checkpointing:** tag every wave `wave-NNNN`; commit per wave; push to the mirror and GitHub
  after the gate. A wave is recoverable from its tag and evidence tree.
- **Branch strategy:** one long integration branch is acceptable at this volume; open a PR to
  Devin’s branch every 20 waves to avoid one enormous merge.

## 7. Exactness and zero-regression gates

"1:1 port" means semantic + ABI + export fidelity, not textual similarity:
- every branch, error path, config conditional, type width, wrap, memory order and locking rule
  is accounted for;
- exports are checked by `__ksymtab` flavour; module metadata and composite names are exact;
- source hash of the canonical file equals the tested file; reconstruction diff is zero bytes.

A file is VERIFIED only when the tier gate passes:

| Tier | Required evidence |
| --- | --- |
| A | build + KUnit/table oracle + export/hash checks |
| B | build + known-vector KUnit + Tinsel/deepseek audit + export/hash checks |
| C | build + consumer KUnit (or a documented consumer test) + audit + export/hash checks |
| D | build + subsystem tests/kselftest/fuzzing differential where available; otherwise **BLOCKED**, never VERIFIED |

A QEMU boot is necessary but not sufficient. 32-bit, non-x86, arch hooks, weak symbols and
native consumers remain explicit gaps; no global "zero regressions" claim is made until those
matrices exist.

## 8. First ten waves after resume

1. **W1:** finish `polynomial_kunit` (staged, ungated) + `test_hexdump` + `test_linear_ranges`-class
   low-risk tests (10–15 files).
2. **W2:** remaining math KUnit/table files and simple lookup helpers (15–20 files).
3. **W3–W4:** SM3/SHA-style leaf cores in small groups, with known-vector audits (10–15 files per
   wave).
4. **W5–W6:** wrappers over already-migrated Rust cores (ChaCha/NH pattern), 10–15 files.
5. **W7–W10:** first complex-tier subsystem files only after a differential harness exists;
   otherwise mark BLOCKED with a precise reason.

The `xxhash_generic` wrapper and `crypto/dh_helper` remain blocked until a raw-bindings crypto
framework path and an MPILIB-enabled test config exist, respectively.

## 9. Immediate hard rules

1. Dispatch 50–60 parallel jobs per wave when the measured ceiling allows; never share a live
   session between concurrent jobs.
2. iceman + beam author; Tinsel audits; deepseek-flash verifies only.
3. One file per job; coupled groups ≤3 files and ≤25 KB.
4. Drafts stay `NOT_STARTED`; only the wave gate can set `VERIFIED`.
5. One writer, no duplicate file ownership, no worker pushes.
6. Requeue failures once or twice, then dead-letter; never mass-fan-out retries.
7. Tag and push every wave; leave a checkpoint on any stop.

## 10. Non-claims

This plan does not claim that 66k files can be mechanically converted, that all files are
portable, that 50–60 workers will be stable without measurement, or that the resulting kernel is
production-ready. It defines the wave machinery, the realistic scope, the failure model and the
evidence standard under which such claims could later be made.


## 11. lib/ root inventory analysis (2026-06 session, batch 0148/0149 era)

Exact v7.3.7 scan of `lib/*.c` root: 212 files. 103 migrated, 38 test/harness (excluded —
they validate rather than migrate), 2 pending integration (`rhashtable.c` batch 0148,
`iov_iter.c` batch 0149 — both desk-complete awaiting VM quota), leaving **79 migration
candidates** in the root plus subdirectory inventory (`lib/math`, `lib/crc`, `lib/crypto`,
`lib/raid` etc. — separate scan needed).

### Template families (bulk-pipeline wave candidates — same-shape files processable in parallel)

| Family | Files | Notes |
| --- | --- | --- |
| decompress | `decompress_bunzip2.c` `decompress_inflate.c` `decompress_unlz4.c` `decompress_unlzma.c` `decompress_unlzo.c` `decompress_unxz.c` `decompress_unzstd.c` `inflate.c` | self-contained wrappers; shared shape; boot-critical only via initramfs configs |
| fdt | `fdt.c` `fdt_addresses.c` `fdt_empty_tree.c` `fdt_ro.c` `fdt_rw.c` `fdt_strerror.c` `fdt_sw.c` `fdt_wip.c` | libfdt-derived pure computation over flat trees; no mm/concurrency coupling |
| notifier-error-inject | 5 files `*-notifier-error-inject.c` + `notifier-error-inject.c` | near-identical trivial notifier hooks — ideal template batch |
| usercopy-str | `strncpy_from_user.c` `strnlen_user.c` | small, uaccess-coupled (usercopy.c precedent exists) |

### Heavy-coupling tier (hand-crafted batches with execution validation — the 0148/0149 process)

`maple_tree.c` (largest remaining lib file — intricate RCU tree), `string.c` + `vsprintf.c`
(core, subtle semantics, heavy consumer surface), `kobject.c`/`kobject_uevent.c` (object model),
`debugobjects.c`, `stackdepot.c`, `sbitmap.c`, `iomap.c`, `bootconfig.c`, `genalloc.c`,
`assoc_array.c`, `closure.c`, `sg_pool.c`, `irq_poll.c`, `objagg.c`, `lru_cache.c`,
`dynamic_debug.c`, `devres.c`, `fw_table.c`, `nlattr.c`, `bch.c`, `cpu_rmap.c`.

### Moderate tier (standard batch process, mostly pure computation)

`hweight.c` `checksum.c` `cmpxchg-emu.c` `atomic64.c` `logic_pio.c` `logic_iomem.c`
`stmp_device.c` `smp_processor_id.c` `dump_stack.c` `ubsan.c` `audit.c` `compat_audit.c`
`buildid.c` `iomem_copy.c` `syscall.c` `trace_readwrite.c` `nmi_backtrace.c` `cache_maint.c`
`codetag.c` `debug_info.c` `list_debug.c` `ref_tracker.c` `dynamic_queue_limits.c`
`error-inject.c` `fault-inject.c` `fault-inject-usercopy.c` `digsig.c` `bug.c`.

### Low-value/defer tier

`dhry_1.c` `dhry_2.c` `dhry_run.c` (benchmark), `find_bit_benchmark.c`,
`region_alloc_benchmark.c` (benchmark), `locking-selftest.c` (selftest harness),
`compat_audit.c` (trivial). These are validation-adjacent rather than functional.

Subdirectory completion state (exact v7.3.7 cross-reference): `lib/math` 10/11 done
(prime_numbers.c remaining); `lib/crc` 6/10 (crc32-main.c crc64-main.c crc64-neon.c
crc-t10dif-main.c remaining — the mains are table-driven shared-shape files);
`lib/crypto` 23/29 (aes.c aescfb.c arc4.c curve25519-fiat32.c gf128hash.c
poly1305-donna32.c remaining). Subdirectories are nearly complete — the root inventory
above is the dominant remaining lib work.

Pipeline implication: the template families (21 files) are the first true bulk-parallel wave —
one careful migration of the family shape, then mechanical replication with per-file verification.
Heavy-tier files continue the proven hand-crafted batch process (0148/0149 pattern: desk authoring
+ upstream byte-exact verification + VM compile + execution validation + upstream KUnit where present).

Template similarity evidence (exact v7.3.7 diff analysis): the notifier-error-inject family
(49–56 lines each) differs ONLY in mechanical substitutions — the subsystem include, the action
enum list, the debugfs name string, and the register/unregister call. One verified template
migration plus per-member instantiation covers the family. These tiny files are also ideal
pipeline-validation pilots: low per-file verification cost, immediate similarity ground truth.


### Desk-authoring workflow (proven repeatable pre-VM pipeline phase, batches 0148–0151)

The cloud-quota outage forced development of a VM-independent authoring pipeline that converts
blocked time into integration-ready inventory. Per-file sequence, ~2–4h depending on size:

1. Fetch exact v7.3.7 sources (git.kernel.org stable mirror — cgit plain-file URLs; byte-verify
   against known-good copies where available). Capture upstream KUnit consumers at the same time —
   they are the differential validation assets (`lib/math/tests/`, `lib/tests/`).
2. Classify machinery: file-scope statics, struct layout replication needs (private headers are
   outside the bindgen surface), RCU/mutex/locking primitives, allocation sites, bitops,
   config-conditional branches. Map each to an established precedent pattern from the integrated
   tree (`bindings::` direct for real bound symbols, `rust_helper_*` for inlines/macros/type-dependent
   operations, direct links to already-migrated Rust exports).
3. Author artifact + primitive-only helper C file + integration script (exact Makefile sed form —
   VERIFY token position: mid-continuation vs line-final) + embedded KUnit tests with independently
   computed reference values.
4. Desk verification passes (each has caught real bugs): line-by-line upstream comparison of the
   highest-risk conversions; error-pointer algebra polarity; wrapping arithmetic at overflow-load-
   bearing sites; extern-surface duality (declared == defined, zero orphans); static-inline linkage
   class scan; unsafe-op-in-unsafe-fn idiom; cfg branch structural validity (statement-form, not
   tail-position blocks); memset/memcpy byte-vs-element semantics.
5. Preserve with sha256 hashes + running notes documenting every decision, caught bug, and
   compile-risk item for the VM iteration.

Integration then batches multiple files per VM session: per-object compile isolation attributes
errors to their batch, followed by one shared kernel build and one boot-validation pass scanning
all suites. This amortizes the expensive full-build/boot cycles across the queue.