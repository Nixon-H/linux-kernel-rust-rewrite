# Implementation Log

## 2026-12-04 — initial discovery/foundation checkpoint

- Created repository architecture for a Rust-first Linux migration programme.
- Downloaded upstream Linux 7.3.7 source into the local analysis cache.
- Downloaded the Linux kernel project's public CVE repository into the local analysis cache.
- Implemented dependency-free `no_std` crate `kernel-core` with `#![forbid(unsafe_code)]`.
- Implemented CRC8 table generation and incremental checksum logic in safe Rust using upstream `lib/crc/crc8.c` as the behavioral reference. Status: implemented and host-tested, not integrated into the kernel and therefore not yet counted as migrated upstream coverage.
- Implemented a bounds-checked fixed-capacity bitmap.
- Implemented an allocation-free FIFO ring buffer.
- Implemented typed Linux errno-compatible kernel error values.
- Added inventory collectors for kernel source coverage, syzbot reports, and kernel CVE records.
- Generated initial machine-readable inventories under `data/`.
- Added an executable CRC8 differential harness comparing deterministic Rust output with a transcribed upstream C reference; all compared vectors matched.
- Generated an initial actionable syzbot candidate queue from detail-enriched public records.
- Extracted a conservative include-level dependency graph: 382,280 edges across 50,514 source files.
- Created `CRC8_MIGRATION_DESIGN.md`, including integration options, validation gates, and rollback policy.
- Verified with `cargo fmt --check`, `cargo test --workspace`, `cargo check --workspace --release`, `cargo clippy --workspace --all-targets -- -D warnings`, Python syntax compilation, and the CRC8 differential harness; 10 unit tests passed.

No upstream kernel component is claimed migrated in this checkpoint.

## 2026-12-04 — first target-environment integration checkpoint

- Added repository-wide audit generator `scripts/audit_repository.py`, machine-readable `data/file_audit.json`, and continuously generated `COMPLETION_MATRIX.md`.
- Strengthened host foundation tests with deterministic generated bitmap/ring-buffer model stress tests and ownership/drop validation; `scripts/verify.sh` passes.
- Prepared a rootless free toolchain: kernel.org LLVM 23.1.7 + Rust 1.100.1, bindgen 0.72.1, locally extracted distro build tools/libraries, and locally extracted QEMU 6.2.
- Integrated a safe Rust CRC8 leaf module into the pinned Linux 7.3.7 `rust/kernel` crate with three in-tree KUnit tests.
- Built Linux 7.3.7 x86_64 `bzImage` with `CONFIG_RUST=y`, `CONFIG_KUNIT=y`, and `CONFIG_RUST_CRC8_KUNIT_TEST=y` using `scripts/build_kernel.sh`.
- Booted the built kernel with a static-BusyBox initramfs in QEMU using `scripts/run_qemu_kunit.sh`.
- QEMU verification evidence: QEMU exited 0, `INITRAMFS_ALIVE` and `INITRAMFS_TESTS_COMPLETE` appeared, and filtered KUnit output reported `rust_crc8: pass:3 fail:0 skip:0 total:3`.
- Fixed concrete build blockers encountered during integration: local `m4`/bison data path, missing libelf/zlib host linkage, bindgen 0.71/libclang 23 incompatibility, distro certificate paths, and `MODVERSIONS` incompatibility with Rust.

This checkpoint validates the CRC8 integration pattern in the target environment. It does not constitute migration of the upstream CRC8 C ABI or any complete kernel subsystem.

## 2026-12-04 — second leaf integration validation

- Generalised kernel integration from a CRC8-specific patcher to `scripts/integrate_kernel_rust.sh` plus `scripts/patch_kernel_rust.py`.
- Added safe Rust CRC16 using a compile-time generated reflected-polynomial table matching upstream `lib/crc/crc16.c`.
- Rebuilt Linux 7.3.7 successfully with both Rust CRC modules.
- QEMU verification evidence: `rust_crc8: pass:3 fail:0 skip:0 total:3` and `rust_crc16: pass:3 fail:0 skip:0 total:3`; initramfs boot markers passed and QEMU exited 0.
- Downloaded reproducer/config/crash artifacts for the top three syzbot candidates into `data/reproducibility/` for analysis and reproduction work.

## 2026-12-04 — targeted em28xx fault-injection validation

- Implemented `kernel-integration/fixes/0001-media-em28xx-null-media-device.patch`, guarding optional `media_device_register()` behind a non-NULL `dev->media_dev`.
- Added a test-only deterministic allocation-failure fixture in `kernel-integration/test-fixtures/em28xx-force-media-allocation-failure.patch`; it is never applied by normal builds.
- Corrected `scripts/build_kernel.sh` so positive-control builds can skip project fixes with `SKIP_KERNEL_FIXES=1`; earlier control attempts were invalid because the build script silently reapplied fixes.
- Positive control evidence: unpatched forced-failure kernel produced an oops in `__media_device_register` from `em28xx_usb_probe`; runner result `rc=10` (`data/validation/em28xx/unpatched-positive-control.txt`).
- Negative control evidence: patched forced-failure kernel completed repeated em28xx probe cycles without an oops; runner result `rc=0` (`data/validation/em28xx/patched-negative-control.txt`).
- Exact syzbot `nth=22` reproduction remains inconclusive in this environment and is not claimed as reproduced.

## 2026-12-04 — NTFS proc-registration reproduction and fix validation

- Reproduced the ntfs `remove_proc_entry`/`name 'label'` warning in QEMU on unpatched Linux 7.3.7 using the collected fail-nth reproducer (`data/validation/ntfs/unpatched-positive-control.txt`).
- Implemented `kernel-integration/fixes/0002-ntfs3-proc-entry-creation-failure.patch`, treating proc entries as optional but all-or-nothing and cleaning up partial creation failure.
- Patched validation completed the full fail-nth sweep with no warning (`data/validation/ntfs/patched-negative-control.txt`).

## 2026-12-04 — utf8nlookup reproduction and runtime-casefold fix validation

- Reproduced the syzbot utf8/ext4 NULL dereference in QEMU on unpatched Linux 7.3.7: `utf8nlookup` was reached through `utf8_casefold()` and `ext4_fname_setup_ci_filename()` after the runtime tune-superblock ioctl path (`data/validation/utf8/unpatched-positive-control.txt`).
- Implemented `kernel-integration/fixes/0003-ext4-reject-runtime-casefold.patch`, aligned with the public linux-fsdevel v4 design: reject runtime CASEFOLD enablement because feature/encoding/dcache state cannot be ordered safely for lockless readers.
- Patched validation using the original syzkaller C reproducer completed the bounded QEMU run without an oops (`data/validation/utf8/patched-negative-control.txt`).

## 2026-12-04 — upstream CRC8 C ABI implementation migration validation

- Implemented `kernel-integration/migrations/0001-crc8-c-abi-rust.patch`, a reversible migration patch that keeps the upstream exported `crc8()`, `crc8_populate_msb()`, and `crc8_populate_lsb()` C ABI symbols but delegates their algorithmic implementation to safe Rust through a thin C compatibility shim when `CONFIG_RUST_CRC8_ABI=y`.
- Added compile-time checked Rust FFI entry points using Rust-for-Linux `#[export]`; the kernel build verifies their signatures against the generated bindings declarations in `include/linux/rust_crc8.h`.
- Extended upstream `lib/crc/tests/crc_kunit.c` with MSB and LSB CRC8 variants so the in-kernel C KUnit harness exercises the public C ABI rather than only the idiomatic Rust API.
- Build evidence: Linux 7.3.7 x86_64 build #16 succeeded with `CONFIG_RUST=y`, `CONFIG_CRC8=y`, and `CONFIG_RUST_CRC8_ABI=y`.
- Link evidence: `crc8` disassembles to a direct call to `rust_crc8`; `crc8_populate_msb` disassembles to a direct call to `rust_crc8_populate_msb`.
- QEMU target-environment evidence: `KUNIT_FILTER='crc.crc8*'` boot passed; `crc8_msb_test` and `crc8_lsb_test` both passed (`crc: pass:2 fail:0 skip:0 total:2`) against the upstream generic bitwise reference implementation across the harness's randomized and interrupt-context cases. Evidence is preserved in `data/validation/crc8/rust-abi.txt`.

This is genuine implementation migration of the CRC8 algorithm behind the upstream C ABI. It is still not a complete `lib/crc` subsystem migration: a thin C ABI shim remains, CRC16 and other CRC algorithms remain C implementations, consumers are not exhaustively validated, and performance equivalence is not yet benchmarked.

## 2026-12-04 — CRC16 C ABI implementation migration validation

- Implemented `kernel-integration/migrations/0002-crc16-c-abi-rust.patch`, preserving the exported `crc16()` C ABI while delegating its algorithmic implementation to safe Rust when `CONFIG_RUST_CRC16_ABI=y`.
- Built Linux 7.3.7 x86_64 build #17 successfully with `CONFIG_RUST=y`, `CONFIG_CRC16=y`, and `CONFIG_RUST_CRC16_ABI=y`.
- Link evidence: `crc16` disassembles to a direct call to `rust_crc16`.
- QEMU target-environment evidence: `KUNIT_FILTER='crc.crc*_test'` boot passed; `crc8_msb_test`, `crc8_lsb_test`, and `crc16_test` passed, with the complete filtered CRC suite reporting `pass:9 fail:0 skip:0 total:9`. Evidence is preserved in `data/validation/crc16/rust-abi.txt`.

CRC8 and CRC16 are now leaf-component implementation migrations behind their upstream C ABIs. This remains short of a complete `lib/crc` subsystem migration and lacks performance benchmarking/exhaustive consumer validation.

## 2026-12-04 — CRC ITU-T C ABI implementation migration validation

- Implemented `kernel-integration/rust/kernel/crc_itu_t.rs` with a compile-time generated CRC ITU-T table, safe slice-based logic, compile-time-checked FFI entry point, and three idiomatic Rust KUnit tests.
- Implemented `kernel-integration/migrations/0003-crc-itu-t-c-abi-rust.patch`, preserving the exported `crc_itu_t()` C ABI while delegating its algorithmic implementation to safe Rust when `CONFIG_RUST_CRC_ITU_T_ABI=y`. The exported `crc_itu_t_table` intentionally remains a C data ABI object because inline C callers use it directly.
- Extended upstream CRC KUnit coverage with `crc_itu_t_test`, exercising the public C ABI against the generic bitwise reference implementation.
- Built Linux 7.3.7 x86_64 build #18 successfully with `CONFIG_RUST=y`, `CONFIG_CRC_ITU_T=y`, and `CONFIG_RUST_CRC_ITU_T_ABI=y`.
- Link evidence: `crc_itu_t` disassembles to a direct call to `rust_crc_itu_t`.
- QEMU target-environment evidence: the public-C-ABI CRC suite passed `crc8_msb_test`, `crc8_lsb_test`, `crc16_test`, and `crc_itu_t_test`; total `crc: pass:10 fail:0 skip:0 total:10`. The idiomatic Rust integration suite separately passed `rust_crc_itu_t: pass:3 fail:0 skip:0 total:3`. Evidence is preserved in `data/validation/crc-itu-t/rust-abi.txt`.

## 2026-12-04 — CRC-CCITT C ABI implementation migration validation

- Implemented `kernel-integration/rust/kernel/crc_ccitt.rs` with a compile-time generated reflected-polynomial table, safe slice-based logic, compile-time-checked FFI entry point, and three idiomatic Rust KUnit tests.
- Implemented `kernel-integration/migrations/0004-crc-ccitt-c-abi-rust.patch`, preserving the exported `crc_ccitt()` C ABI while delegating its algorithmic implementation to safe Rust when `CONFIG_RUST_CRC_CCITT_ABI=y`. The exported `crc_ccitt_table` intentionally remains a C data ABI object because inline C callers use it directly.
- Extended upstream CRC KUnit coverage with `crc_ccitt_test`, exercising the public C ABI against the generic bitwise reference implementation.
- Built Linux 7.3.7 x86_64 build #19 successfully with `CONFIG_RUST=y`, `CONFIG_CRC_CCITT=y`, and `CONFIG_RUST_CRC_CCITT_ABI=y`.
- Link evidence: `crc_ccitt` disassembles to a direct call to `rust_crc_ccitt`.
- QEMU target-environment evidence: the public-C-ABI CRC suite passed `crc8_msb_test`, `crc8_lsb_test`, `crc16_test`, `crc_ccitt_test`, and `crc_itu_t_test`; total `crc: pass:11 fail:0 skip:0 total:11`. The idiomatic Rust integration suite separately passed `rust_crc_ccitt: pass:3 fail:0 skip:0 total:3`. Evidence is preserved in `data/validation/crc-ccitt/rust-abi.txt`.

## 2026-12-04 — comparative CRC migration microbenchmarks

- Implemented `kernel-integration/migrations/0005-crc-migration-benchmarks.patch`, adding an in-kernel KUnit microbenchmark comparing the Rust-backed public CRC ABIs with `noinline` exact C reference implementations of the upstream table-driven algorithms.
- Built Linux 7.3.7 x86_64 build #20 and booted it in QEMU twice. Both runs reported `crc: pass:12 fail:0 skip:7 total:19`; the 7 skips are pre-existing optional upstream benchmark cases disabled by `CONFIG_CRC_BENCHMARK`, not failures.
- Result summary: for 1024-byte and 16384-byte buffers, Rust-backed ABI throughput was within approximately 3% of the C reference across CRC8-MSB, CRC16, CRC-CCITT, and CRC ITU-T, often at parity. For 64-byte buffers, the Rust-backed ABI path was approximately 5-9% slower by time, consistent with fixed compatibility-shim/call overhead dominating short calls.
- Full measurements and methodological boundaries are preserved in `data/validation/crc-benchmarks/comparative.txt`.

## 2026-12-04 — CRC7 C ABI implementation migration validation

- Implemented `kernel-integration/rust/kernel/crc7.rs` with a compile-time generated left-aligned CRC7 syndrome table, safe slice-based logic, compile-time-checked FFI entry point, and three idiomatic Rust KUnit tests.
- Implemented `kernel-integration/migrations/0006-crc7-c-abi-rust.patch`, preserving the exported `crc7_be()` C ABI while delegating its algorithmic implementation to safe Rust when `CONFIG_RUST_CRC7_ABI=y`. Unlike the exported CRC-CCITT/ITU-T tables, the private CRC7 C table is compiled out in the migration configuration.
- Built Linux 7.3.7 x86_64 build #21 successfully with `CONFIG_RUST=y`, `CONFIG_CRC7=y`, and `CONFIG_RUST_CRC7_ABI=y`.
- Link evidence: `crc7_be` disassembles to a direct call to `rust_crc7_be`.
- QEMU target-environment evidence: the pre-existing upstream `crc7_be_test` passed through the public C ABI, alongside the migrated CRC8/CRC16/CRC-CCITT/CRC-ITU-T tests; total `crc: pass:13 fail:0 skip:8 total:21`. The idiomatic Rust integration suite separately passed `rust_crc7: pass:3 fail:0 skip:0 total:3`. Evidence is preserved in `data/validation/crc7/rust-abi.txt`.

## 2026-12-04 — repeatable CRC migration regression automation

- Implemented and executed `scripts/verify_crc_migrations.sh`.
- The script extracts the relevant pristine Linux 7.3.7 files from the pinned tarball and verifies that the ordered migration patch series applies cleanly.
- It rebuilds the kernel, checks that public C ABI symbols `crc7_be`, `crc8`, `crc8_populate_msb`, `crc8_populate_lsb`, `crc16`, `crc_ccitt`, and `crc_itu_t` directly call their Rust implementations, boots QEMU, parses the structured KUnit result, requires all migrated CRC public-ABI tests plus the comparative benchmark case, and requires comparative benchmark output lines.
- End-to-end result: `verify_crc_migrations=pass`, with `kunit_crc=pass:13 fail:0 skip:8 total:21`, `crc_abi_delegation=pass`, and `crc_comparative_benchmarks=present`.

## 2026-12-04 — UAC2 memory-leak root-cause fix validation

- Implemented `kernel-integration/fixes/0004-usb-gadget-uac2-single-instance.patch`, conservatively rejecting concurrent binding of multiple UAC2 function instances because `f_uac2` uses shared mutable descriptor/string state and is not multi-instance safe.
- Added `scripts/run_qemu_uac2_multi_instance.sh` as a deterministic targeted regression control. It creates two linked UAC2 instances, attempts binding, unbinds repeatedly, scans kmemleak, and then verifies that a fresh single-instance gadget still binds/unbinds.
- Unpatched positive-control evidence: two linked UAC2 instances were accepted and repeated bind/unbind cycles completed (`data/validation/uac2/unpatched-multi-instance.log`). The global-pointer overwrite follows from source inspection; kmemleak did not deterministically report the orphaned objects, so exact syzbot kmemleak reproduction remains inconclusive.
- Patched negative-control evidence: the second instance was rejected with `EBUSY` and the explicit single-instance diagnostic; a fresh single-instance gadget then bound and unbound successfully (`data/validation/uac2/patched-multi-instance.txt`).

This is a targeted conservative fix with regression evidence, not complete multi-instance support and not an upstream-reviewed fix.

## 2026-12-04 — CRC4 C ABI implementation migration validation

- Implemented `kernel-integration/rust/kernel/crc4.rs` with the upstream fixed nibble table, width masking, bounded/clamped shift handling for out-of-domain widths, a compile-time-checked `#[export]` FFI entry point, and idiomatic Rust KUnit vectors.
- Implemented `kernel-integration/migrations/0007-crc4-c-abi-rust.patch`, preserving the exported `crc4()` C ABI while delegating its algorithmic implementation to safe Rust when `CONFIG_RUST_CRC4_ABI=y` and compiling out the private C table in the migration configuration.
- Extended the upstream CRC KUnit harness with public-C-ABI `crc4_test` coverage.
- End-to-end evidence: `scripts/verify_crc_migrations.sh` rehearsed the ordered patch series against pristine Linux 7.3.7 files, rebuilt kernel build #26, verified `crc4` directly calls `rust_crc4`, booted QEMU successfully, and reported `crc: pass:14 fail:0 skip:8 total:22` with `verify_crc_migrations=pass`. Evidence is preserved in `data/validation/crc4/rust-abi.txt`.

CRC4, CRC7, CRC8, CRC16, CRC-CCITT, and CRC ITU-T are now leaf-component implementation migrations behind their upstream C ABIs. This remains short of complete `lib/crc` subsystem migration.

## 2026-12-04 — KASAN sized_strscpy instrumentation fix validation

- Root-caused the previously failing `kasan_strings` case: on x86, `load_unaligned_zeropad()` is implemented in inline assembly and is invisible to compiler KASAN instrumentation, so `sized_strscpy()` missed an unreadable first source byte even though the upstream KUnit test expects detection.
- Implemented `kernel-integration/fixes/0005-kasan-strscpy-first-byte-check.patch`, explicitly checking only the first byte of each word-at-a-time source chunk. This deliberately does not check whole words because `strscpy()` is allowed to overread poisoned memory after a valid first byte.
- Build/disassembly evidence: patched `sized_strscpy` contains a direct `__kasan_check_read` call.
- QEMU target-environment evidence: KASAN suite improved from the recorded pre-fix `62 pass, 13 skip, 1 fail` to `63 pass, 13 skip, 0 fail`; `qemu_exit=0`. Evidence is preserved in `data/validation/kasan/strscpy-fix.txt`.

## 2026-12-04 — gcd C ABI implementation migration validation

- Implemented `kernel-integration/rust/kernel/gcd.rs`, a safe Rust binary-GCD implementation preserving upstream zero/identity/max-value semantics and using efficient trailing-zero operations rather than division-based Euclidean fallback logic.
- Implemented `kernel-integration/migrations/0008-gcd-c-abi-rust.patch`, preserving the exported `gcd()` C ABI and `efficient_ffs_key` data ABI while delegating the algorithmic implementation to safe Rust when `CONFIG_RUST_GCD_ABI=y`.
- Implemented `scripts/verify_gcd_migration.sh`; end-to-end result: `verify_gcd_migration=pass`, direct `gcd -> rust_gcd` delegation, upstream public-C-ABI `gcd_test` passed 11/11 parameterized cases, and idiomatic `rust_gcd` KUnit passed 3/3 under QEMU. Evidence is preserved in `data/validation/gcd/rust-abi.txt`.

This expands migration beyond CRC leaf routines, but remains a leaf-component migration rather than complete `lib/math` or subsystem migration; performance benchmarking and exhaustive consumer validation remain outstanding.
## 2026-12-04 — Rust-only CRC/gcd migration consolidation

- Replaced the optional per-component migration patch series with `kernel-integration/migrations/0001-rust-only-crc-gcd-migration.patch`.
- Removed every config-selected C fallback implementation for migrated CRC4, CRC7, CRC8, CRC16, CRC ITU-T, CRC-CCITT, and gcd routines. The remaining C functions are thin exported ABI shims that unconditionally call Rust; exported CRC-CCITT/ITU-T tables remain only as C data ABI objects.
- Converted the formerly inline C `crc_ccitt_byte()` and `crc_itu_t_byte()` helper implementations into exported ABI shims delegating to new Rust `rust_crc_ccitt_byte()` and `rust_crc_itu_t_byte()` implementations.
- Added non-optional `RUST_CRC_IMPLEMENTATION` selection so migrated CRC libraries build into the Rust-enabled kernel without presenting a C/Rust implementation choice.
- End-to-end evidence: Linux 7.3.7 build #36 passed `verify_crc_migrations=pass` with `kunit_crc=pass:14 fail:0 skip:8 total:22`, direct public-ABI-to-Rust delegation checks including both byte helpers, and comparative benchmark presence. Consolidated evidence is in `data/validation/rust-only-migration.txt`.

This satisfies the no-C-fallback requirement for migrated routines, but it remains leaf-component migration rather than complete subsystem migration.
## 2026-12-04 — update_super_work reproduction and disposition

- Collected the public syzbot reproducer and upstream workqueue discussion for `syzbot-97fde463a8ffb9e839d2` under `data/reproducibility/update_super_work/`.
- Implemented `scripts/run_qemu_update_super_repro.sh` and reproduced the report in bounded x86_64 QEMU: repeated `BUG: workqueue lockup` diagnostics appeared with `update_super_work` in flight. Evidence is in `data/validation/update-super/reproduced.txt`.
- Established disposition `reproduced-no-fix-intended-watchdog-warning`: the reproducer intentionally starves CPU0 using a pinned `SCHED_FIFO` userspace thread while ext4 work waits on buffer I/O. The public upstream maintainer response identifies this as exactly the condition the watchdog is intended to warn about, so no suppression patch is implemented.
## 2026-12-04 — JFS dbDiscardAG reproduction and fix validation

- Implemented `scripts/run_qemu_jfs_dbdiscard_repro.sh` and reproduced `syzbot-29eda1328acf6cf2dbfb` on Linux 7.3.7 x86_64 QEMU: the unpatched kernel faulted in `dbDiscardAG` after `FITRIM` (`data/validation/jfs-dbdiscard/unpatched-positive-control.txt`).
- Established the root cause as missing validation of on-disk `dn_agfree` allocation-group free counts: a crafted `-1` value makes `max_ranges + 1` wrap to zero, causing a zero-sized trim-range allocation and a write through `ZERO_SIZE_PTR`.
- Implemented `kernel-integration/fixes/0006-jfs-validate-agfree.patch`; patched kernel build #39 rejects the corrupted filesystem with `EINVAL` at mount and completes the reproducer environment without an oops (`data/validation/jfs-dbdiscard/patched-negative-control.txt`).


## 2026-12-04 — RDS zerocopy memory-leak reproduction and fix validation

- Extended `scripts/run_qemu_rds_repro.sh` into a bounded lifecycle-faithful regression harness: exact 111-byte payload, zerocopy cookie `0x42`, blocking `recvmmsg`, close/lifecycle racing, parallel workers, workload quiesce, kmemleak scan, and debugfs kmemleak dump capture.
- Reproduced `syzbot-b3f058b8e3b0d80d5bfb` on unpatched diagnostic Linux 7.3.7 build #45. The kernel repeatedly reached completion-after-`SOCK_DEAD`; kmemleak reported a 64-byte `rds_sendmsg` allocation with repeated list pointers and cookie `0x42`, matching the public syzbot object shape. Evidence: `data/validation/rds/unpatched-positive-control.txt` and `data/validation/rds/unpatched-positive-kmemleak.txt`.
- Established the root cause as a post-`rds_release()` zerocopy completion being appended to `rs_zcookie_queue` after the one-time close purge, making the completion object unreachable when the final message reference drops the socket.
- Implemented `kernel-integration/fixes/0007-rds-zcopy-dead-socket.patch`, dropping completions that arrive after `SOCK_DEAD` because a closing socket can no longer consume them.
- Patched diagnostic build #46 repeatedly exercised the new drop path and produced an empty kmemleak dump. Exact patched build #47, with no diagnostic instrumentation, also completed with `qemu_exit=0`, `rds_repro=no-leak-observed`, and an empty kmemleak dump. Evidence: `data/validation/rds/patched-negative-control.txt` and `data/validation/rds/patched-exact-negative-control.txt`.


## 2026-12-04 — WireGuard/macvtap lock inversion reproduction/fix validation

- Built a lockdep-enabled Linux 7.3.7 QEMU kernel with WireGuard, macvlan/macvtap, TAP, veth, clsact/matchall/mirred and PROVE_LOCKING built in.
- Positive control build #48 reproduced the syzbot lock-order inversion using the public C reproducer: `tap_sock_destruct()` acquired `consumer_lock` while WireGuard held `peer->endpoint_lock`.
- Identified upstream fix commit `b0d3ff0f5a22f6cbe8816815809b2ac6ceac00a1` and imported its exact destructor change as `kernel-integration/fixes/0008-tap-destruct-lockless.patch`.
- Patched build #49 completed the same reproducer with `qemu_exit=0` and no lock-order warning.
- Dispositioned OCFS2 `syzbot-00969d07ff718daa64c0` as not applicable to Linux 7.3.7 because the causal `journal_shutdown_sem` commit is absent from the pinned source.

## 2026-12-04 — JFS rmdir link-count reproduction/fix validation

- Reproduced `syzbot-9c3df8acb6283d0cf12d` in QEMU with the exact public C reproducer: unpatched Linux 7.3.7 emitted the `drop_nlink()` warning from `jfs_rmdir()`.
- Established the root cause as an on-disk parent directory link count inconsistent with existing subdirectory entries.
- Added `kernel-integration/fixes/0009-jfs-rmdir-validate-parent-nlink.patch`; patched build #50 rejected the corrupt operation with `EIO` before mutation and completed without the warning.

## 2026-12-04 — NTFS3/iomap folio-state reproduction/fix validation

- Reproduced `syzbot-daa4cd155cd8696efe4f` in QEMU with the exact public race reproducer: unpatched Linux 7.3.7 emitted the `ifs_free()` folio-uptodate-state warning from `iomap_release_folio()`.
- Established the root cause as `ntfs_read_folio()` using `folio_mark_uptodate()` directly in its beyond-valid fast path, bypassing iomap per-block state.
- Added `kernel-integration/fixes/0010-ntfs3-read-folio-iomap-uptodate.patch`; patched build #51 passed three negative-control QEMU repetitions with 1141/515, 1168/566, and 1383/591 iterations/race faults and no warning.

## 2026-12-05 — F2FS dirty-quota race reproduction/fix validation

- Replaced the F2FS reproducer harness artifacts with a Rust-only controlled-race executable (`data/reproducibility/f2fs_put_super/repro.rs`) plus the compressed crafted filesystem image; generated C reproducer files were removed while `repro.syz` and upstream URLs retain provenance.
- Reproduced `syzbot-467d56faa7809a907f05` on true unpatched Linux 7.3.7 build #57: first raced iteration ended in `F2FS_DIRTY_QDATA` count `1` and `kernel BUG` in `f2fs_put_super`; evidence `data/validation/f2fs-put-super/unpatched-positive-rust.txt`.
- Added `kernel-integration/fixes/0011-f2fs-qdata-transition-accounting.patch`, adapted to Linux 7.3.7 from the public upstream-submitted qdata-transition accounting fix.
- Patched build #58 completed all 30 Rust controlled-race iterations with `qemu_exit=0` and no mismatch/BUG; evidence `data/validation/f2fs-put-super/patched-negative-control.txt`.
