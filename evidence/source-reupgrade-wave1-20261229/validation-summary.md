# Source re-upgrade wave 1 validation summary

Date: 2026-12-29
Branch objective: convert a small contiguous triage batch from explicit
byte-exact transcription artifacts to genuine source-level Rust while keeping
the migration kernel behaviorally unchanged.

## Batch composition and triage correction

Initial triage order selected `lib/llist`, `lib/hweight`, and `lib/list_sort`.
During integration review, `lib/hweight` was found to be platform-config-dead on
x86: the migration config does not select `GENERIC_HWEIGHT`, while
`arch/x86/lib/hweight.o` supplies the active x86 symbols.  This was already
visible as a historical platform-ceiling note in the completion matrix, but the
transcription-first triage queue had treated the presence of an object file as
active-population evidence.  The generic conversion was retained because it is
correct forward progress for `GENERIC_HWEIGHT` platforms and is explicitly
labelled with the narrower validation ceiling.

`lib/cpumask`, the next contiguous triage candidate, was added as the
config-active replacement so the wave still contains three linked boot-critical
units.  Final wave content: `lib/llist`, `lib/hweight`, `lib/cpumask`, and
`lib/list_sort`.

## Per-unit validation

| unit | exact compile | oracle interface | host differential | integration/runtime evidence |
|---|---|---|---|---|
| `lib/llist` | CLEAN, zero warnings | MATCH; zero semantic externs; zero `rust_helper_*`; three GPL exports in upstream order | **2,914,350 checks / 0 failures**, including sequential exactness and a multi-producer/single-consumer ownership multiset matching the upstream single-consumer contract | linked in `lib/built-in.a`; memory-ordering review confirms plain acquire/relaxed x86 loads plus exactly one `lock cmpxchg` per retry; population boot + quick smp2 stress clean |
| `lib/hweight` | CLEAN, zero warnings | MATCH against both standalone and direct-target integrated objects; zero semantic externs; four plain exports in upstream order | **2,393,922 checks / 0 failures** over edge, single-bit/complement, exhaustive low-width, high-bit-leakage, structured, and deterministic pseudo-random inputs | **platform-config-dead on x86**; not present in `lib/built-in.a` because `CONFIG_GENERIC_HWEIGHT` is absent and x86 links `arch/x86/lib/hweight.o`; no linked-population execution claimed |
| `lib/cpumask` | CLEAN, zero warnings | MATCH; exact externs `__cpu_online_mask`, `_find_first_and_bit`, `_find_first_bit`, `nr_cpu_ids`, `__num_online_cpus`; three plain exports in upstream order; local `.data..percpu` storage exact | **59,816 checks / 0 failures**, covering spread matrices plus 20,000 interleaved round-robin operations and exact out-of-line bit-scan event streams | linked and exercised in a two-CPU population; quick smp2 stress reported `activated_cpus=2` with zero failures/anomalies; residual limitation: no direct in-kernel KUnit for the distribute exports, so true SMP evidence is integration-level rather than a race proof |
| `lib/list_sort` | CLEAN, zero warnings | MATCH; zero semantic externs; oracle-local `merge` is LOCAL in integrated object; one plain export | **4,406,375 checks / 0 failures**, comparing comparator event streams, callback context, forward order, backward restored `prev` order, stability, duplicates, and node identity across small/deep inputs | linked in `lib/built-in.a`; direct upstream `CONFIG_TEST_LIST_SORT=y` coverage passed in the population boot; quick smp2 stress clean |

## Object/interface evidence

`object-inspection.txt` records semantic symbols, export relocation order,
localization, percpu section shape, and llist oracle/Rust disassembly.
`export-metadata-evidence.txt` records export license bytes and relocation
order.  `llist-memory-ordering-review.txt` records the synchronization review.
`cpumask-composition-review.txt` records active-config inline composition,
percpu layout, and validation scope.  `hweight-config-dead-evidence.txt` records
the x86 linkage ceiling.  `link-membership-evidence.txt` records final vmlinux
symbols and archive membership for the three x86-linked units.

Strict byteverify divergence is classified in `byteverify-classification.md`.
All four units differ in `.text` representation as expected for rustc/LLVM vs
the C compiler.  `.discard.addressable` dead export metadata is intentionally
omitted; for llist/hweight/cpumask that explains the entire relocation-count
delta, while list_sort additionally has two local `.text` PLT32 relocations to
its localized `merge` helper.

## Kernel build, boot, and stress

Final incremental kernel build: `BUILD_RC=0`; bzImage sha256
`052e7417b0208f1c250cd1e5abd4328856d704366fbb86c20467c8f71eea9ca0`.

Baseline boot audit (`boot-baseline-audit.txt`):

```text
qemu_rc=124
initramfs_alive=1
initramfs_tests_complete=1
top_level_ok_suites=88
kunit_pass=651
kunit_fail=0
kunit_skip=7
kunit_total=658
Kernel panic/BUG/WARNING/Oops/not ok/Call Trace/RIP/general protection: all zero
```

`qemu_rc=124` is the harness's accepted timeout termination after the minimal
initramfs halts.

Quick smp2 stress audit (`stress-quick-runner.txt`):

```text
status=PASS qemu_rc=0 elapsed_seconds=33 mode=quick
tests_started=11 unique_passed_tests=10 battery_tests=11 battery_failures=0
stress_fail_lines=0 activated_cpus=2 clean_shutdown=1 kernel_anomaly_lines=0
KUnit population again: 88 suites, 651 pass, 0 fail, 7 skip, 658 total
```

## Canonical source hashes

```text
llist     506ea78c5fbec3b82594602aa3158ccc701599483c0799be8d56067c23e9986c
hweight   ab0a3d3763932a7c7e8a592bfd908e371bbf00f59458b5761c2582878ebc1a2a
cpumask   be397d3995afd525d8c33bc6b3243b2b509ea672148109cdcbdfd613010874b1
list_sort ce5d87311539a771666adbde4e50a5ab048052596c86cdaf025c02c2d02b5667
```

All four canonical files are byte-identical to their migration-tree copies.
