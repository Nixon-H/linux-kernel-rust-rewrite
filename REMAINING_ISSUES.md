# Remaining Issues and Blockers

## Current verified scope

The authoritative checkpoint is branch `zcode/parallel-lib-batch-20261205`. The machine-readable inventory records **172 verified implementation files** and **65,768 C/header/assembly implementation files still NOT_STARTED** (2026-12-23 batch-0154 state); 30,153 inventory rows are upstream Rust or otherwise outside the C/header/assembly migration count. The verified files are narrow x86-64 Linux 7.3.7 QEMU/KUnit validations, not subsystem completion and not a bootable predominantly-Rust kernel.

This file is the current blocker list. Historical wave notes below are retained as evidence context; where they conflict with this section, this section and the machine-readable inventory are authoritative.

As of the 2026-12-21 baseline audit, the 137-row tree is reproducibly reconstructable and narrow-boot validated in Devin cloud (`evidence/baseline-137/`). That audit corrected btree helper configuration linkage, exact decompressor-boundary restoration, and a once KUnit task-lifetime race. It did not increase the verified inventory count and did not close the coverage gaps below.

## Candidate triage notes (2026-12-22, dim-consumers batch audit)

The following small `lib/` files look like easy leaf migrations but were analyzed and rejected or deferred for the recorded reasons; do not re-investigate them blindly:

- `lib/hweight.c` — **arch-override trap**: x86 provides its own `arch/x86/lib/hweight.o` implementing only `__sw_hweight32`/`__sw_hweight64`; `CONFIG_GENERIC_HWEIGHT` is unset on x86-64 and the generic file is never compiled, so x86 QEMU validation cannot exercise a migration of it. `__sw_hweight8`/`__sw_hweight16` do not exist in x86 builds at all. Only migrate together with a multi-arch validation strategy. **NOTE: migrated 2026-12-23 (batch 0151) as compile+export-matrix-verified with the validation ceiling explicitly documented; runtime validation on GENERIC_HWEIGHT platforms remains open exactly as analyzed here.**
- `lib/iomem_copy.c` — **arch-override trap**: every function is wrapped in `#ifndef memset_io`/`#ifndef memcpy_fromio`/`#ifndef memcpy_toio` guards; x86 self-defines `memcpy_toio`/`memset_io` macros in `asm/io.h`, so most of the file compiles to nothing on x86. Requires per-arch analysis of which functions the generic file actually provides on the validation architecture.
- `lib/list_debug.c` — `CONFIG_LIST_HARDENED` is not set in the validation configuration (and `CONFIG_DEBUG_LIST` is unset), so the object does not link through ordinary paths. Also depends on the configurable `CHECK_DATA_CORRUPTION` warning machinery and `%px` printing. Defer until the validation config enables the consumer config or a documented forced-link scope is accepted.
- `lib/irq_poll.c` — `CONFIG_IRQ_POLL` is not set in the validation configuration.
- `lib/dynamic_queue_limits.c` — no `dql` object or exports in the validation build.
- `lib/sg_pool.c` — `CONFIG_SGL_ALLOC=y` but the object does not appear in the validation build; investigate consumer linkage before migrating.
- `lib/atomic64.c`, `lib/checksum.c`, `lib/cmpxchg-emu.c` — generic fallbacks for functionality x86 provides natively; same arch-override trap class as hweight.
- `lib/fdt*.c` — two-line libfdt include wrappers, not real migration targets; the implementation meat is in the libfdt sources they include.
- `lib/iomap_copy.c` — already migrated (`kernel-rust/lib/iomap_copy.c.rs`); do not confuse with `lib/iomem_copy.c`.

Iceman swarm leaf-draft batches produced drafts for several of these traps (`hweight`, `iomem_copy`, `list_debug`, `debug_info`, `stmp`). The drafts are volumetrically useful but validation-context-blind: batch candidate selection must start from objects actually linked in the validation kernel (`ls` the object in the build tree) before any implementation work.

## Objtool residual (2026-12-23, batch 0155 follow-up)

The cross-language user-access migration family (usercopy/iov_iter/userstr begin-helpers) required objtool safe-listing — fixed architecturally in patch 0155. Residual open research: 6 `.altinstr_replacement` objtool warnings (3 "recursive UACCESS enable" + 3 "redundant UACCESS disable", one pair per begin-helper) firing in objtool's standalone analysis of the alternatives section. It is unresolved whether these are an objtool false-positive class on cross-language alternative layouts or require deeper state-tracking repair. They are static-analysis hygiene only — runtime uaccess pairing is behaviorally proven by passing fault-injection KUnit tests under SMAP enforcement. Investigate objtool's alt-group uaccess_stack tracking against clang-generated alternative layouts before claiming warning-free vmlinux validation for the uaccess family. Full audit chain in IMPLEMENTATION_LOG 2026-12-23 (0155-0156 entry).

## Not yet complete

- 65,768 upstream C/header/assembly implementation files still have no project Rust implementation.
- No core kernel, memory-management, scheduler, filesystem, networking, driver, security, virtualisation, or architecture subsystem has been migrated as a subsystem.
- Verification is limited primarily to x86-64 and small KUnit-oriented configurations; other architectures, broad distro configurations, production workloads, and full-system interoperability remain untested.
- Many verified leaf files used forced-link or narrowly configured KUnit validation because their upstream Kconfig symbols are not selected in the gate configuration. Real `=y/m` link paths, module loading, downstream consumers, and broad ABI coverage remain open for those files.
- Several crypto/library migrations implement generic paths only; architectural acceleration hooks, constant-time timing evidence, native crypto API consumers, and performance parity remain unvalidated.
- The SIMD test-control object and DIM core are verified only in the recorded x86-64 built-in boot scope. `net_dim.c`/`rdma_dim.c` remain C consumers, exact nosimd-toggle counts are not measured, DIM driver stress is absent, and no DIM subsystem or broad accelerated-crypto coverage is claimed.
- `textsearch` intentionally replaces the upstream RCU reader/list design with a fixed 16-slot raw-spinlock registry. This is documented as a semantic divergence and must be repaired with a real RCU/list foundation before claiming exact semantic equivalence.
- The migrated MPI `mpi_powm` intentionally preserves a latent upstream `assign_rp` alias-growth memory-safety defect for strict parity. It is documented in `evidence/mpi-pow-coder/` and remains uncovered by KUnit because deliberately triggering it would corrupt the test kernel; fixing it would be a deliberate upstream divergence, not part of the strict migration batch.
- LOCKDEP runtime validation remains blocked because PROVE_LOCKING selects DEBUG_SPINLOCK and multiple foreign zeroed-spinlock Rust ports fail to build. UBSAN, KFENCE, KMEMLEAK, syzkaller/fuzzing, 32-bit and non-x86 validation, and meaningful benchmarks remain open.
- `div64` still lacks a faithful Rust weak-symbol strategy and 32-bit validation; zero-divisor behavior is a Rust panic/abort rather than the C trap mechanism.
- ~~`prime_numbers` remains blocked on a faithful const-initializable static mutex/RCU reclamation strategy~~ **RESOLVED 2026-12-23 (batch 0150)**: migrated and boot-validated with upstream math-prime_numbers KUnit pass; the mutex/RCU concern was solved within the transcription (see evidence/prime-numbers/).
- Wave 14/16 bulk draft experiments demonstrate that implementation volume without a bindings/foundation repair pipeline is ineffective: Wave 16 produced zero compile survivors from 64 buildable-first drafts. Bulk generation must not resume as acceptance-oriented work until foundation gaps are closed.
- Symbol-level call graphs and configuration-dependent reachability remain unimplemented; dependency analysis is still include-level.
- Twelve verified rows have actual integrated artifact names that diverge from their canonical target paths (the flat `kernel-rust/lib/crypto-mpi-*`/`crypto-arc4` naming and the combined bsearch header/source artifact). The artifacts are traceable through inventory metadata, but the tree should eventually be normalized without invalidating patch reconstruction evidence.
- No CVE or syzbot security defect has been reproduced and fixed by this project.
- Performance measurements remain smoke evidence only; no controlled C-versus-Rust benchmark programme exists for most migrated files.

## Exact next actions

1. Broaden the now-reproduced Devin-cloud baseline beyond its narrow configuration: config/consumer matrix validation, 32-bit and non-x86 builds, native consumers, sanitizers, stress, and controlled benchmarks. The reconstructed baseline currently builds and boots reproducibly, but only 89 of 136 unique row-derived objects are present in its exact ordinary build.
2. Repair repository state coherence: treat `zcode/parallel-lib-batch-20261205` as authoritative, keep older divergent branches as historical evidence only, and do not import unvalidated artifacts from them without rerunning the full evidence pipeline.
3. Continue expanding the bindings/foundation repair pipeline now created in patch 0132: callable-symbol inventory, type-layout validation, allocation/RCU/static-lock/module-reference helpers, and automated binding-gap feedback. Do not resume acceptance-oriented bulk drafts merely because the first 17 curated gaps are closed.
4. Resume strict migrations in coherent dependency groups. After the MPI arithmetic/utility, division/multiplication, and pow/coder batches, no compiled upstream C implementation file remains in the `lib/crypto/mpi/mpi.o` composite; `mpi-internal.h`, `mpi-inline.h`, upstream `longlong.h`, and public MPI headers remain C support artifacts requiring a separate deliberate header/support scope. Patches 0135 through 0142 additionally verify the generic SHA-512/HMAC and 64-bit Poly1305 files, SHA-3/SHAKE, Curve25519 wrapper/HACL64, GF128MUL, ML-DSA verification library, DES/3DES library, ASN.1 decoder/encoder pair, crypto SIMD test-control object, and DIM core in their recorded narrow scopes. Patch 0141 also repairs the latent `hash_info.o` control-file linkage defect left by patch 0112. The next small coherent candidates include the DIM consumers `lib/dim/net_dim.c`/`rdma_dim.c` after workqueue/RCU semantics are corrected; `lib/crypto/aescfb.c` becomes coherent only after its generic AES core dependency is migrated, and `lib/crypto/gf128hash.c` remains blocked pending exact arch-layout/dispatch design. Every candidate must still pass independent audit, compile/QEMU/export/reconstruction gates.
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

## commit_merge crash — ROOT-CAUSED and repaired (2026-12-28)

The earlier upstream-latent adjudication was wrong.  The crash was a migration
defect in the source-level `mm/vma_exec.c.rs` transcription, not in the
byte-exact `mm/vma.c` object payload and not upstream Linux.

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
- default ASLR boots without `norandmaps`: 5/5 clean
  (`/tmp/commitmerge-fixed-boot-{1..5}.log`), versus 3/3 crashing before the
  fix (`/tmp/commitmerge-repro-{1..3}.log`)


## 2026-12-28 consolidation (wave-1/2 era)

### Resolved this era
- Object-level corpus instrumented-contamination purge + full clean regeneration (26,666 artifacts)
- Comma-filename pipeline escaping (staging + crate sanitization) — corpus attempt coverage 100%
- Config-fidelity doctrine established — oracle-config mirrors vs migration-config reality resolved
- Bindgen allowlist repair: +25K binding lines; netevent/fsstack/hotdata/secure_seq/vivaldi/consolemap classes bound
- Migration-tree header divergence enumerated: exactly 2 files (bsearch.h, objpool.h — deliberate inline reductions)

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
5. Probabilistic boot defect: dup_anon_vma ASLR-correlated upstream mm crash —
   15-boot statistical characterization experiment running (results in /tmp/bootloop-results.txt).
6. xe/display composite-member coverage gap: 879 objects structurally unreachable under
   builtin allyesconfig (DRM_XE=m requirement) — legitimate boundary, documented.

## Terminal residual class: migration-tree header conflicts (4 units)

errname, memregion, oid_registry, test_bitmap cannot regenerate oracles: the migration
tree's headers diverge from upstream for these units (static-inline implementations
removed or restructured), so pristine .c sources no longer compile against tree headers.
Like objpool, these units require migration-tree-specific composition analysis — their
correct oracle is the tree reality, not upstream. Documented as blocked-by-design.

## Helper-layer coupling class (resolved 2025-12-28)

Pre-transcription artifacts exported oracle-local symbols (lazy_list, raised_list,
distribute_cpu_mask_prev, irq_work_NMI_resume per-cpu statics) as convenience globals.
The rust helper layer (rust/helpers/cpu.c, cpumask.c) was written against those exports.
Byte-exact transcription correctly removed the non-oracle exports, exposing the coupling.
Dead helpers excised — zero users in the validated corpus. Lesson: helper-layer additions
must never depend on non-oracle exports; transcription will expose them.

## CRITICAL ROOT CAUSE (2025-12-28): stripped-inline oracle corruption class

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
Scan confirms bsearch.h is the only significantly-stripped header — class contained.

Lesson: byte-exact transcription is only as sound as the oracle. Oracle provenance
audits must verify the oracle compiles correct LOGIC, not merely compile successfully.
