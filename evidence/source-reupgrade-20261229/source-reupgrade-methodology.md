# Source-level re-upgrade methodology and scaling playbook

Date: 2026-12-29
Pilot wave: `lib/bsearch` and `lib/sort` only, as explicitly capped.

## 1. What changed in the validation meaning

`byte-exact-transcription` and `source-level-genuine` are different claims.

A transcription is correct when its section bytes and relocation application
reproduce the oracle object.  That is exactly what the mass transcription wave
needed, but it is the wrong terminal correctness gate for a genuine Rust port:
a source-level Rust implementation is compiled by rustc/LLVM, not by the C
compiler that produced the oracle.  Different instruction selection, local
clone structure, relocation spelling, and dead compiler metadata are expected.

The re-upgraded claim is therefore:

1. the Rust source implements the upstream C logic and active-config semantics;
2. the externally visible object interface matches the oracle, including
   semantic defined/undefined symbols, export metadata, and binding class;
3. there is no `rust_helper_*` shallow-substitution contamination;
4. behavioral differential evidence matches the oracle on the input classes
   that matter for the unit;
5. the integrated kernel builds and passes the population boot/KUnit gate;
6. remaining byte-level differences are enumerated and adjudicated as compiler
   representation noise rather than hidden.

Strict `mass_byteverify.py` remains useful evidence, but as a divergence
classifier.  It is no longer the pass/fail correctness oracle for these rows.

## 2. Triage method

The authoritative queue is `triage-inventory.md`.  It was built from the 489
integrated rows then labeled `byte-exact-transcription` before the pilots,
using:

- early-boot and pervasive-core criticality first;
- oracle `.text` size and semantic undefined-symbol count as cost proxies;
- upstream C line count as implementation-cost proxy;
- direct KUnit coverage as validation leverage;
- self-containedness and concurrency/ABI risk as modifiers.

The first two rows were deliberate opposites in scale:

| pilot | why first | oracle `.text` | semantic externs | principal fidelity risk |
|---|---|---:|---:|---|
| `lib/bsearch` | tiny pure boot-critical exception-table search primitive | 90 bytes | 0 | stripped migration header had previously produced a self-recursive corrupt oracle; exact unsigned binary-search state and no-panic freestanding behavior |
| `lib/sort` | still self-contained but algorithmically nontrivial, boot-critical exception-table sorting, direct KUnit coverage | 857 bytes | 0 | byte-offset bottom-up heapsort state machine, private sentinel-valued callback encoding, config-dependent alignment and swap selection |

This ordering is preferable to converting many easy leaf units first: it tests
the methodology against both a minimal metadata/composition case and a real
algorithm while keeping blast radius small.

## 3. Conversion protocol

### 3.1 Freeze the correct oracle and configuration facts

Use the pristine upstream source and the active oracle object.  Never infer
upstream semantics from a deliberately stripped migration header or compatibility
shim.  Record:

- oracle hash and provenance;
- active config paths that affect compilation;
- generated macro/config visibility in Rust (`--cfg` flags);
- whether the migration tree intentionally redirects inline C helper use to an
  out-of-line Rust symbol.

For `bsearch`, this step was decisive: pristine `include/linux/bsearch.h`
contains the real loop, while the migration header intentionally reduces the
inline helper to a call to the out-of-line symbol.  Compiling pristine
`lib/bsearch.c` against the stripped header once produced a six-byte
self-recursive object.  The active repaired oracle hash is
`45a5b1641ea9d4fbf3a7007547563614f01485e3f7c437101fdafd211f91838e`.

### 3.2 Inventory interface and integration before writing Rust

Inspect, at minimum:

- pristine source, public header prototypes, bindgen exposure;
- oracle defined/undefined symbols and binding classes (`T/t/D/d/R/r/B/b`);
- export records and their order (`.export_symbol` relocations);
- extra symbol metadata such as `NOKPROBE_SYMBOL` sections;
- compiler-local helper names and whether exact names matter;
- Makefile wiring and integrated `_rust.rs` filename;
- callers, especially early-boot/noinstr or fragile exception-table users;
- module metadata.  Pure library units with no upstream module init/exit must
  not gain `module!` glue.

### 3.3 Port logic, not object bytes

Preserve the upstream state machine and arithmetic domain.  In particular:

- use pre-scaled byte offsets or element indices exactly as upstream when the
  algorithm's behavior depends on overflow/wraparound or traversal order;
- use `wrapping_*` for C unsigned arithmetic that can wrap because kernel rustc
  is invoked with overflow checks enabled;
- preserve signed comparison polarity and exact branch/evaluation order;
- preserve callback argument order and private-data propagation;
- mirror private structs with `#[repr(C)]` and compile-time layout assertions
  whenever they form an internal ABI;
- represent config-dependent primitive selection explicitly and document the
  active configuration;
- do not introduce panic paths, allocation, runtime helpers, or unnecessary
  externs into freestanding/boot-critical code.

Where upstream abuses a function-pointer type to carry small integer sentinel
values, do not force those sentinels into Rust `Option<extern fn>` values.
Transport them as pointer-sized bits and convert back to a callable function
pointer only in the non-sentinel branch.  `lib/sort` required this for the
private `SWAP_WORDS_64=0`, `SWAP_WORDS_32=1`, `SWAP_BYTES=2`,
`SWAP_WRAPPER=3`, and `CMP_WRAPPER=0` encoding.

Unsafe code is unavoidable at the C ABI/raw-memory edge of these units, but it
must be narrow and every block must carry the upstream contract reason.  Do not
substitute handwritten logic for missing translated Linux logic; the unsafe
edge is only the execution-environment interface.

### 3.4 Compile with the exact kbuild rustc invocation

Use:

```sh
RUSTUP_TOOLCHAIN=1.100.1 python3 tools/compile_genuine_port.py \
  kernel-rust/<path>.c.rs <scratch-dir> --verbose
```

Warnings are failure.  Do not weaken the harness.  The pinned toolchain matters:
using the wrong rustup toolchain can corrupt `scripts/target.json`.

`compile_genuine_port.py` also localizes exact-name globals whose oracle
counterparts are local.  That is necessary because rustc emits
`#[export_name]`/exact-name functions as GLOBAL even when the Rust item is
private.

### 3.5 Generate integrated localization lists before the kernel build

Run:

```sh
python3 tools/gen_localize_lists.py
```

and confirm any expected list, for example
`build/rust-localize/sort_rust.list`.  Then sync the canonical artifact
byte-identically to the migration tree and perform an incremental kernel build
with `RUSTUP_TOOLCHAIN=1.100.1`.

Important pitfall discovered in this wave: kbuild notices list addition or
removal because the objcopy fragment appears/disappears in the command string,
but it does **not** notice a content-only edit to an existing list.  For the
unit under conversion, and for every unit whose list content changed, touch the
Rust source or remove its object so the integrated object is definitely
regenerated.  A broader forced rebuild/reconstruction protocol is needed when
lists are regenerated globally.

The pilot also exposed and repaired three generator defects:

- exact-name detection missed `static mut`, Rust-ABI `#[no_mangle]` helpers,
  and dotted compiler-generated names such as `CSWTCH.58`/`distfix.0`;
- writing lists one unit at a time was nondeterministic for shared object
  basenames (`devres`, `namespace`) and could erase the list entirely; lists
  are now deterministic basename unions, with the collision risk documented;
- `printk_context` cannot be localized under the current execution-environment
  composition because `rust/helpers/printkqrw.c` references that exact percpu
  symbol across objects.  It is an explicit exclusion in
  `data/localize-exclusions.json`, not a silent exception.

These repairs are necessary infrastructure for scaling, but they are not yet a
complete architecture: the lists are objtree-generated rather than
reconstruction-controlled, and basename-keyed lookup should eventually become
path/key/content-aware.

### 3.6 Interface gate

Run `tools/oracle_interface_diff.py` against the oracle object and the
integrated Rust object.  Required for these pilots:

- no missing semantic defined symbols;
- no missing semantic undefined symbols;
- no unmangled extra public symbols;
- no `rust_helper_*` contamination;
- no binding-class mismatches.

The binding-class requirement was added during this wave after `sort` exposed a
blind spot: the old name-set comparison reported MATCH even when oracle-local
`do_cmp`/`do_swap` were still GLOBAL in an integrated object that had been built
before the localization list existed.  The strengthened tool now reports entries
such as `do_cmp:oracle-local/rust-global` and fails the match.  The negative
control is archived as `sort-interface-binding-negative-control.json`.

Rust-mangled private implementation symbols may remain as extras; they are
crate-internal compiler representation noise.  Compiler clones such as `.isra`
or `.constprop` are likewise not semantic interface.

For multi-export units, also inspect `.export_symbol` relocation order as a
representation-fidelity check.  The final runtime kernel does not depend on
in-object export order here: modpost emits per-symbol `___ksymtab+<name>`
sections and the vmlinux linker script applies `SORT(___ksymtab+*)`.
Nevertheless, order/count/name differences are part of the object audit trail.
`tools/audit_export_order.py` scanned the 200 active-objtree source-level
rows: 83 oracle objects had multiple exports, 53 matched exactly,
and 30 differed.  Twenty-nine of those 30 are pre-existing order-only cases;
one (`objpool`) is a count/name case with extra Rust export records
`objpool_pop`/`objpool_push`.  The objpool case is already adjudicated as the
documented inline-to-cross-object composition deviation and remains
`SYS-OBJPOOL-INLINE` structural debt; it is not a newly discovered unexplained
export surface.  Sort is the one pilot repair in this wave and now matches
exactly.  The scan is archived as `export-order-scan.json`; do not mass-edit
the other rows from this evidence alone.

### 3.7 Byteverify as adjudicated divergence evidence

Run strict byteverify and preserve the output.  Do not require equality.  Each
failure class must be explained.

Pilot results:

- `lib/bsearch`: `missing:.discard.addressable`, `diff:.text(90vs102)`,
  `reloc:3vs2`;
- `lib/sort`: `missing:.discard.addressable`, `diff:.text(857vs859)`,
  `reloc:8vs12`.

`.discard.addressable` is compiler-generated dead metadata discarded at link
time.  Genuine ports intentionally do not reproduce it.  Text-size and
relocation-count differences are expected from rustc codegen and from the
different local-helper call representation.  Any divergence outside the
enumerated dead-metadata/codegen classes would require investigation.

### 3.8 Differential behavior gate

For pure computational units, host-link the renamed oracle object and genuine
Rust object into one harness.  Compare exact behavior, not only high-level
properties such as sortedness.

`lib/bsearch` (`bsearch_differential.c`):

- 401,784 checks, zero failures;
- sizes 1/2/3/4/7/8/12/16/24/32 and lengths up to representable limits;
- hit/miss/boundary/gap keys, duplicates, canonical `+/-1` and
  `INT_MIN`/`INT_MAX` comparator signs;
- exact pivot probe traces and returned element identity;
- zero-sized-element state-machine cases and `num=0` with null base.

`lib/sort` (`sort_differential.c`):

- 71,940 checks, zero failures;
- sizes 1/2/3/4/5/7/8/12/16/24/32, lengths 0..64 in the broad matrix;
- aligned and deliberately misaligned bases;
- ascending, descending, all-equal, duplicate-triple, sawtooth, and xorshift
  inputs;
- canonical and extreme comparator signs;
- default 64/32/byte swap selection;
- custom compare/swap callbacks, including private-data propagation;
- all four exported entry points, including both nonatomic variants, plus
  deep-heap lengths up to 512 elements and zero-sized-element early-return cases;
- full output bytes plus exact callback event type/order/offsets/values/count.

Host object differential validation is strong for zero-extern pure computation
because it executes the exact linked machine code from both objects.  It is not
sufficient for units whose behavior depends on kernel memory ordering, locking,
interrupt state, allocator context, or other execution environment; those need
in-kernel differential or purpose-built KUnit evidence.

### 3.9 Integrated build and population boot

The incremental kernel must link with no new semantic externs and no shim
contamination.  Then run the baseline QEMU harness.  `qemu_rc=124` is normal
harness timeout termination; the substantive criteria are:

- exactly one `INITRAMFS_ALIVE`;
- exactly one `INITRAMFS_TESTS_COMPLETE`;
- zero failure-pattern hits;
- zero KUnit failures.

Final combined genuine-bsearch+genuine-sort boot (post-export-order kernel #193;
final bzImage sha256
`521e6d67c4d8c33d8a1979661a06bc39556b7ac1ac004374a048f1e8a4281363`):

```text
initramfs_alive=1
initramfs_tests_complete=1
top_level_ok_suites=88
kunit_pass=651
kunit_fail=0
kunit_skip=7
kunit_total=658
Kernel panic/BUG/WARNING/Oops/not ok/Call Trace/RIP/general protection: all zero
```

Full log: `bsearch-sort-boot-qemu.log` (sha256
`b2ce153a92274df60391d0e240f3d0bf5a8043369f52f06a7009356decb2d90a`);
corrected offline audit output is `bsearch-sort-boot-qemu.audit`.  The
committed serial logs are the raw captures; a scoped `.gitattributes` entry
only prevents terminal carriage returns/trailing whitespace in them from being
misreported as patch whitespace errors.  Direct `lib_sort/test_sort` passed,
as did the extable-focused tests visible in the log.

Suite-count audit correction: the baseline harness originally matched only
alphanumeric/underscore top-level suite names.  Seven hyphenated upstream
suites (`math-gcd`, `math-int_log`, `math-int_pow`, `math-int_sqrt`,
`math-prime_numbers`, `bits-test`, and `linear-ranges-test`) were therefore
omitted and older audit lines report 81.  The top-level KTAP plan in the final
log is `1..88`; after repairing the regex to accept non-whitespace suite
names, re-auditing the same serial log reports 88 passing top-level suites.
This is a parser correction to the exact existing boot evidence, not a kernel
or test-population change.  The `kunit_*` audit fields remain sums of explicit
`# Totals` lines for historical comparability; a few minimal migration TAP
suites omit those aggregate lines.  They are still gated by their top-level
`ok` results, the zero-`not ok` scan, and the kernel failure-pattern scan.

## 4. Pilot-specific lessons

### `lib/bsearch`

- The smallest unit was not trivial because oracle provenance was safety-critical.
  A stripped migration header once caused a self-recursive oracle and early boot
  hang.
- The final Rust artifact is 93 lines versus 36 upstream C lines; most of the
  difference is explicit contract/config/metadata documentation, not logic.
- `NOKPROBE_SYMBOL` is link metadata and is correctly emitted with a tiny
  assembly item.  `#[export]` plus `export_c_symbol!` covers the machine symbol
  and ksymtab record.
- Integrated object: 1,336 bytes, sha256
  `fe81e75a70870b75b6d6db86ad2d460380d24ccb1e2eb38dde7ce2c951d0753c`.
- Final canonical artifact sha256 is recorded in the manifest, not the object
  hash.

### `lib/sort`

- The exact byte-offset state machine matters.  Reshaping it into idiomatic
  element indices would risk changing wraparound, extraction, and final
  correction behavior.
- One compile iteration was needed for Rust dead-assignment warnings caused by
  the C comma-operator child-selection loop.  The loop was restructured to
  return `(next_c, next_d)` while preserving C evaluation order; the harness was
  not weakened.
- `#[export_name]`/exact-name private functions are GLOBAL in raw rustc output.
  Integrated builds therefore need generated localization lists.  Missing this
  step is not benign interface noise; it can create cross-object symbol
  collisions.
- In the active no-op-`cond_resched` configuration, rustc aliases behaviorally
  identical public entry bodies (`sort`/`sort_nonatomic` and
  `sort_r`/`sort_r_nonatomic`).  Upstream keeps distinct entry addresses.  This
  does not change sorting behavior, callback traces, or observed in-tree use,
  but distinct-function address identity is an oracle representation divergence
  and is documented rather than hidden.
- Separate `global_asm!` items are not a reliable ordering mechanism for
  multiple `.export_symbol` records in LLVM integrated-assembler output.  The
  first sort draft emitted the four records in a non-upstream order even though
  the macro invocations were ordered in source.  Emit order-sensitive records
  from one assembly item (width-configured for 32/64-bit) or extend the export
  macro infrastructure to do so; do not rely on item ordering.  The final sort
  order is exactly `sort_r`, `sort_r_nonatomic`, `sort`, `sort_nonatomic`.
- Oracle object sha256
  `ee81ba29fcd522476c1d5c24e1ef68a796a54d748b379ef504a0d58d596d3ed5`.
  Integrated object: 2,680 bytes, sha256
  `27ce2e62a9a461c5edf886b882abd682ad0e5abffda3eda76fef58fc1f4892fc`; canonical
  source sha256
  `a6186ad3aa827b4e75abfc529e971dd8783da7d9f398d2c54833f03a85daa720`.

## 5. Cost observations

Do not extrapolate cost from upstream line count alone.

- `bsearch` logic is tiny, but most cost was oracle provenance, migration-header
  archaeology, fragile-caller analysis, export/kprobe metadata, and boot-risk
  validation.  Compile itself was clean once the source was written.
- `sort` is 357 upstream lines and became a 682-line Rust artifact including
  contracts, layout/config documentation, and explicit ordered export metadata.
  Most cost was understanding the bottom-up heapsort exactly and encoding
  sentinel/config behavior without panic paths.  There was one warning-fix
  compile iteration, one integration iteration for localization binding, and one
  metadata-order iteration for multi-export `global_asm!` emission.
- Differential harnesses are cheap relative to boot-critical correctness for
  pure zero-extern units: roughly 4.8 KiB of C for bsearch and 11.5 KiB for
  sort, each producing far stronger evidence than a sortedness smoke test.
- The full population boot remains necessary even after strong host
  differential evidence because integration metadata, linking, extable use, and
  the real KUnit population are not represented in the host harness.

No wall-clock unit-cost claim is made here: this pilot intentionally included
methodology construction and tool repair, so its elapsed time is not a clean
steady-state conversion measurement.

## 6. Scaling recommendations

1. Follow `triage-inventory.md`; do not re-prioritize from memory.  The next
   candidates are `lib/llist`, `lib/hweight`, `lib/cpumask`, `lib/list_sort`,
   and `lib/rbtree`, with atomic/memory-ordering review gates for `llist` and
   other synchronization primitives.
2. Convert in small waves.  Two units was correct for methodology creation.
   After the tooling improvements are bedded in, pure zero-extern units can
   perhaps move in waves of three to five; concurrency or extern-heavy units
   should remain one-at-a-time until dependency-order patterns exist.
3. Automate the repetitive evidence pack: compile log, interface JSON,
   byteverify JSON, object hashes, source hashes, boot audit, and differential
   result.  Manual evidence assembly does not scale.
4. Extend validation tooling further:
   - make localization-list generation/rebuild ordering reproducible rather
     than dependent on manual touch/removal;
   - emit per-unit binding reports;
   - extend ordered multi-export emission beyond the hand-written one-item
     pattern used by sort, then remediate/adjudicate the pre-existing
     `export-order-scan.json` population deliberately rather than by mass edit;
   - template common callback-trace differential harness patterns;
   - record active-config assumptions in machine-readable form.
5. Treat binding hygiene as a population infrastructure gate, not a per-unit
   afterthought.  The initial 198-row scan found 26 units/54 mismatches
   (`binding-exposure-audit.json`).  After extractor repair, deterministic
   basename unions, the explicit `printk_context` exclusion, and forced rebuild
   of content-stale objects, the final 200-row active-objtree scan found zero
   unaccepted binding mismatches (`binding-repair-validation.json`).  This
   result is active-objtree evidence only; making it reproducible requires the
   reconstruction/control-file work called out above.
6. Do not mass-convert synchronization primitives merely because they are
   small.  `llist`, `lockref`, and `dec_and_lock` require explicit atomic
   ordering and cmpxchg semantics review; a host functional harness alone is
   insufficient.
7. Do not use strict byteverify as a gate for genuine ports, but do not delete
   it either.  Its exact failure classes are the audit trail proving that the
   team knows which representation differences are expected.
8. Keep the population boot/KUnit count as a regression gate.  A conversion is
   not complete at interface MATCH.

## 6a. Wave-1 correction/addendum (2026-12-29)

Wave 1 converted `lib/llist`, `lib/hweight`, `lib/cpumask`, and `lib/list_sort`.
It also exposed a missing candidate-selection invariant: object-file existence in
the objtree is not proof of config-active linkage.  `lib/hweight` had an object
file but is not a member of the linked x86 population because x86 does not select
`GENERIC_HWEIGHT` and instead links `arch/x86/lib/hweight.o`.  Triage must inspect
built-in archive/final-link membership before calling a unit boot-critical.

Config-dead units may still be converted when they are correct forward progress
for other platforms, but their validation label must not claim population-boot
execution.  The hweight row therefore records
`interface-oracle-match+differential-functional-verified+platform-config-dead`;
the linked x86 wave units are llist, cpumask, and list_sort.  Future batch
acceptance should either choose config-active replacements or explicitly scope a
config-dead conversion before authorship begins.

Wave-1 cost refinement: pure zero-extern SWAR units are cheap; exact algorithmic
state machines cost mostly invariant fidelity and harness construction; cpumask
is environment-sensitive despite few exports because bit-scan composition,
per-CPU `%gs` state, runtime CPU masks, and no-panic division behavior matter;
llist is tiny but remains a synchronization-review unit.  A practical sizing
rule is 3–5 purely computational units per wave, but at most one
synchronization/per-CPU/environment-sensitive unit per wave until targeted
in-kernel evidence automation improves.

## 7. Acceptance checklist for each future row

Before updating a manifest row to a genuine tier, require all of the following:

- [ ] canonical artifact is genuine source-level Rust, not byte payload or
      transcription hybrid;
- [ ] exact compile harness passes warning-free under `RUSTUP_TOOLCHAIN=1.100.1`;
- [ ] migration-tree copy is byte-identical to canonical artifact;
- [ ] for a modular crate composition, every sibling component file is likewise
      canonical and byte-identical in the migration tree, is recorded in the
      artifact row's machine-readable `component_files` metadata rather than
      as a separate upstream-source artifact or stale integration control, and
      is copied/verified by the reconstruction audit;
- [ ] generated localization list is correct and the integrated object was
      actually rebuilt after it appeared;
- [ ] strengthened interface diff matches with zero binding mismatches and zero
      shim contamination;
- [ ] multi-export `.export_symbol` count/name/order is inspected, with any
      divergence classified as representation-only or semantic debt;
- [ ] byteverify failure classes are enumerated and adjudicated;
- [ ] behavior evidence is proportionate: exact host differential for pure
      computational units, or in-kernel targeted evidence where environment
      matters;
- [ ] for config-active units, full population boot passes with zero KUnit
      failures and zero failure patterns; for explicitly declared platform-
      config-dead units, the validation label instead records that ceiling and
      must not claim population-boot execution;
- [ ] representation divergences (compiler metadata, aliasing, local clones)
      are explicitly documented;
- [ ] manifest artifact sha256 is the source-file hash, `kind`/`paradigm`/tier
      metadata are consistent, and the validation label does not claim byte
      exactness.

## Addendum 2026-01-01: fixed-stride linker-table emission (wave-21b boot-hang forensics)

A pre-console boot hang in the first integrated build_utility kernel was root-caused (KVM gdbstub +
hardware breakpoints; GP fault in `parameqn` walking the `__setup` table) to a NEW defect class:

**Mixing Rust `#[link_section]` statics with `global_asm` pushsection/popsection emission for the same
named section creates incompatible same-named section variants the linker cannot merge.** The result
silently corrupts fixed-stride linker-gathered tables — in the observed case `.init.setup` entries no
longer occupied exact 24-byte `obs_kernel_param` strides (and string data landed inside the table
itself), so early-param walking dereferenced garbage before console init.

MANDATORY PATTERN for all fixed-stride linker tables — `.init.setup` (early params), `.initcall*`
levels, `__param`, `.exitcall`, security/late/console initcall variants:
1. Emit ALL records of a given table in ONE unified `global_asm` block per compilation unit —
   never mix emission mechanisms for the same section name.
2. Verify post-link byte structure: record count x stride == section size, alignment exact, relocs exact.
   wave-21b evidence: post-fix object is byte-identical to oracle for `.init.setup` (size 0x60, align 2**3).
3. Scale note: 48 wired units carry `.init.setup` (scan of 663 rust objects, 2026-01-01) — every
   conversion of an init-record-carrying unit hits this. Affected upcoming conversions include
   workqueue, fair, core, cgroup, printk, signal, cpufreq.

Forensic pattern for pre-console hangs: gdbstub + hardware breakpoint on first exception vector;
table-walking code faults (parameqn/initcall iterators/exeption-table bsearch) are the prime suspects;
verify fixed-stride table integrity before investigating logic. The 2025 bsearch-jmp-self episode and
this episode share the meta-lesson: boot-critical fixed-format data corruption defeats logic-level review;
verify FORMAT first.

Reference evidence: evidence/wave21b-build-utility-20270101/ (boot regression section),
kernel-rust/kernel/sched/build_utility_isolation.rs (the unified-emission reference implementation).

## Addendum 2026-01-01: toolchain-pin verification (wave-20a contamination episode)

A rustc-1.95 contamination in wave-20a produced objects requiring expunging. MANDATORY for every lane:
verify `rustc +1.100.1` (or RUSTUP_TOOLCHAIN=1.100.1) before every kernel build, and scan the objtree
post-build when any doubt exists — method in evidence/source-reupgrade-mmap-20270101/rust-toolchain-scan.txt
(672/673 objects verified in the reference scan; the remainder is the C-generated rust/exports.o).
