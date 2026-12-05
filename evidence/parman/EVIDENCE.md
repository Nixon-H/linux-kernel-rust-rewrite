# parman migration evidence

`lib/parman.c` is migrated to pure Rust in `kernel-rust/lib/parman.c.rs`. This validates one newly counted migration.

## Implementation boundary

All priority-array algorithms, list traversal/control flow, resize/shrink logic, dispatch, and object lifetime logic are Rust. The only C helpers are primitive bindings for upstream macro/static-inline facilities: exact mutating list primitives, `kzalloc`, and `WARN_ON`. There is no C fallback parman implementation and no C export shim. Upstream `lib/parman.c` is removed by the patch.

## Independent review

An adversarial Tinsel audit (`parman-independent-audit.md`) found one concrete list-state blocker, one poison-configuration risk, one fictitious-container UB risk, and metadata defects. The candidate was corrected: mutating list operations now use exact upstream primitive helpers; poison behavior is therefore exact including `CONFIG_DEBUG_LIST`/illegal-pointer configuration; the reverse iteration avoids `container_of(head)`; module author/copyright metadata was corrected. Focused independent re-review (`parman-rereview.md`) returned **MINOR-ONLY** with no new BLOCKER or MAJOR valid-input divergence.

Remaining non-blocking limitations acknowledged by review: the Rust module macro creates a no-op init artifact not present in the upstream built-in; warning/allocation diagnostic locations are helper locations; embedded test coverage is narrow; null-callback/invalid-algo/count-overflow behavior is invalid-input-only.

## Validation performed

- Correct LLVM/Clang kernel toolchain (`CONFIG_CC_IS_CLANG=y`, `CONFIG_LD_IS_LLD=y`).
- Full build `build.log`: zero errors and zero warning lines; `bzImage` build `#15` completed.
- QEMU reached `INITRAMFS_ALIVE` and `INITRAMFS_TESTS_COMPLETE` in `qemu.log` under the Clang-built kernel.
- Unchanged upstream `test_parman` randomized priority-array oracle printed `Priority array check successful`.
- Embedded KUnit `parman_rust` passed its exact rotation/removal test (`ok 58 parman_rust`; one subtest pass, no failures).
- Failure scan found no `WARNING:`, `BUG:`, `Oops`, kernel panic, `not ok`, or positive failing-KUnit count.
- Exact six non-GPL exports observed in `module-symvers.txt`: `parman_create`, `parman_destroy`, `parman_prio_init`, `parman_prio_fini`, `parman_item_add`, `parman_item_remove`; no other parman exports.
- Canonical/tested Rust byte identity: SHA256 `50c23f22009594e3464fb50ecc51c032934d103f2130a12f3457ff17ef152390`.
- Patch `kernel-integration/linux-7.3.7/0092-parman-rust.patch` reconstructs the tested integration with zero differences; `reconstruction.diff` is empty.

## Explicit limitations

x86-64 QEMU/KUnit evidence only. True multi-CPU stress was not exercised by this single-threaded upstream oracle even though QEMU was invoked with two vCPUs. KCSAN/lockdep stress, non-x86 validation, production readiness, fault injection, performance parity, and proprietary-module compatibility beyond exact non-GPL export preservation are not claimed. The foreign unvalidated parman draft/evidence was not trusted as validation; preserved copies remain outside the accepted evidence claims.
