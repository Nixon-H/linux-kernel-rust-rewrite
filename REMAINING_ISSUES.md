# Remaining Issues and Blockers

## Current verified scope

Seventy-two library/data-structure implementation files have verified Rust replacements, and only within a tiny x86-64 Linux 7.3.7 KUnit/module configuration under KVM-backed QEMU. This is meaningful integration evidence but is only about 0.109% of the implementation-file migration namespace.

## Not yet complete

- 65,868 upstream C/header/assembly implementation files still have no project Rust implementation.
- No core kernel, memory-management, scheduler, filesystem, networking, driver, security, virtualisation, or architecture subsystem has been migrated.
- Verification is limited to x86-64 and a tiny configuration; other architectures, broad distro configurations, and production workloads remain untested.
- `CONFIG_DEBUG_PLIST` is disabled; upstream debug-plist boot selftest coverage is not claimed, although stronger embedded plist invariant tests pass.
- `memcat_p` allocation uses the underlying kmalloc allocation entry point; allocation-profiling hook equivalence is not claimed.
- `kstrtox` `_from_user` wrappers are compile/link/export validated and use the kernel user-copy API, but direct userspace-invoked runtime validation is not yet claimed.
- `packing` is runtime-validated only on little-endian x86-64; big-endian/non-x86 behavior and `bust_spinlocks` full panic-pipeline validation remain untested.
- `siphash` aligned compile-time fallback variants and the 32-bit HalfSipHash target-width path are implemented but not build/runtime validated in the recorded x86-64 efficient-unaligned configuration.
- `klist` passes an embedded kernel-thread blocking-removal test, but broad consumer stress, lockdep/KCSAN validation, non-x86 runtime behavior, and configuration-dependent static spinlock layouts outside the recorded configuration remain unvalidated.
- `cpumask` nested KVM exposed only one boot CPU despite `-smp 2`; independent multi-CPU distribution state, NUMA behavior, hotplug behavior, and disabled offstack/debug-map configuration paths are not runtime-proven.
- `once` static spinlock/mutex representation and static-key behavior are validated only for the recorded non-jump-label, non-debug-lock, non-RT configuration; module-unload races, early-boot consumers, multi-core contention, and broad consumer stress remain unvalidated.
- `interval_tree` passes deterministic oracle and upstream maple-tree span validation, but broad consumer stress, allocation-failure injection, lockdep/KCSAN validation, non-x86 behavior, meaningful multi-core stress, and performance parity remain unvalidated.
- `linear_ranges` module-object naming follows the project's `_rust` integration object convention; exported-symbol ABI and module metadata are preserved, but broad consumer stress, fault injection, non-x86 validation, and performance parity remain unvalidated.
- `argv_split` lacks allocation-failure injection and concurrent-source mutation stress.
- `base64` validation does not include output-capacity fault injection or malformed-input fuzzing; upstream vector/variant coverage passes.
- Direct out-of-module consumers of the inline `crc_ccitt_byte`/`crc_itu_t_byte` table helpers have not been separately runtime-tested, although the data exports and table contents are verified.
- Performance measurements are smoke evidence only; stronger controlled measurements are needed.
- The CRC benchmark harness zero-time division is locally fixed and verified, but it has not been upstreamed or compared against upstream mainline.
- No CVE or syzbot security defect has been reproduced and fixed by this project yet.
- Syzbot detail enrichment remains incomplete because the public dashboard rate-limited the initial pass.
- Symbol-level call graphs and configuration-dependent reachability remain unimplemented; dependency analysis is include-level.
- Continuous fuzzing, KASAN/KCSAN/UBSAN validation, and broad kselftest integration are not yet operational.
- Heavy build execution remains in the existing Devin cloud VM. aarch64 runtime validation remains blocked because `qemu-system-aarch64` is not installed in that environment.
- The cloud SSH path can sleep and require re-establishing the control connection; this is an infrastructure inconvenience, not a source-tree defect.

## Exact next actions

1. Continue reconciliation of the remaining foreign bitmap-adjacent artifacts (`idr`, `btree`, `sort-composite-fix`, and di3 builtins) one at a time; `dec_and_lock` now has scheduler-interleaving stress but not multi-core proof.
2. Add race-stress validation for `errseq`, `llist`, rbtree lockless-lookup constraints, timerqueue users, and plist consumers.
3. Benchmark the math helpers and core data-structure operations or document why the current harness cannot yet produce meaningful controlled numbers.
4. Add direct module-consumer tests for exported CRC table inline helpers if feasible.
5. Resume syzbot detail enrichment and reproduce the highest-priority candidates in `data/actionable_syzbot_candidates.json`.
6. Generate configuration-specific `compile_commands.json` and symbol-level call graphs for the next migration candidates.
7. Establish cross-architecture compile validation before attempting architecture-dependent files such as `div64`.

## Current local checkpoint

The cloud working branch is `devin/local-continuation-kernel-integration` at the idr/IDA migration checkpoint. Seventy-nine library/data-structure files are verified in the narrow x86-64 scope and use pure-Rust integration without fallback/export-shim C objects.

- `bitmap` NUMA-only onto/fold logic, 32-bit arr64 conversion, non-x86 behavior, broad consumer stress, and performance parity are not runtime-validated in the recorded x86-64 configuration.

- `radix-tree` CONFIG_BASE_SMALL/32-bit/non-x86 runtime behavior, broad consumer stress, true-SMP/fault-injection validation, and performance parity are not validated in the recorded x86-64 configuration.

- `idr/IDA` userspace-only `ida_dump` compatibility, 32-bit/CONFIG_BASE_SMALL/non-x86 runtime behavior, broad consumer stress, true-SMP/fault-injection validation, and performance parity are not validated in the recorded x86-64 configuration.

## ZCode parallel batch checkpoint (2026-12-06)

The parallel branch `zcode/parallel-lib-batch-20261205` carries fourteen migration batches
(`b23b4a1`, `ead709e`, `b049a59`, `db84a81`, `316f53c`, `7a1dd04`, `d5adf5f`, `25bcf04`, `e64e7ef`, `964e8db`, `4367465`, `d7770ab`, `1b047eb`, `3864495`, `a64eba5`, `57ec772`) covering 130 verified files in the
narrow x86_64 scope. Each migrated object has a warning-free build, a QEMU/KUnit pass, an export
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

Suggested next migration candidates, in rough order of readiness:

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
  - Kernel Rust here has no const-initializable static spinlock/mutex path and no `kzalloc`
    binding; several remaining files also need `__kmalloc_noprof` wrappers/zeroing.
  - Next engineering step is a reusable Rust RCU/list/module-ref foundation (and the
    corresponding `bindings_helper.h` includes), then these files can be ported without
    weakening semantics. The exploratory `linux/textsearch.h` bindings change was reverted
    rather than left half-integrated.
