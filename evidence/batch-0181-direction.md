# Batch 0181 direction — post-validation-vein pivot

With batch 0180 closed, the survey's test-validation vein is exhausted
(test_bitmap 0176, string_helpers 0178, kunit_iov_iter 0179,
test_rhashtable 0180; overflow_kunit rejected as circular). Per the
survey priority order, the program now pivots to infrastructure:

## Candidate 1: x86 atomic bitops infrastructure (unblocks bitops_kunit + kernel-wide)

Facts gathered:
- arch/x86/include/asm/bitops.h: 432 lines, only 7 raw inline-asm sites;
  the remainder are builtins (__builtin_ffs constant-folding paths),
  macros, and compositions over the atomic core.
- Rust `asm!` transcription precedent exists in the migration
  (lib/clz_ctz_rust.rs, sys_info_rust.rs, memweight_rust.rs compile-validated).
- Structure: arch_test_bit/arch_set_bit/arch_clear_bit etc as exact asm!
  transcriptions (LOCK_PREFIXed bt/bts/btr/btc memory-operand forms), the
  constant-mask byte-addressed fast paths preserved verbatim; ffz/__ffs/ffs/
  fls family over the same; then asm-generic layer composition status audit.
- Consumers: kernel-wide — every subsystem using set_bit/test_bit et al.
  The migration currently binds these as externs per-consumer; a canonical
  migrated layer replaces that pattern incrementally.
- Validation: bitops_kunit (config-disabled currently — needs enablement),
  plus kernel-wide regression boot.

## Candidate 2: kthread infrastructure (unblocks objpool, ratelimit-stress)

- batch-0180 already transcribed the kthread composition pattern
  (create_on_node + wake_up_process) consumer-side for the rhashtable
  threaded test. A canonical layer would generalize it.

## Candidate 3: uaccess exception tables (unblocks usercopy)

- Requires x86 extable machinery transcription — the deepest of the three;
  exception-table fixup wiring is linker/arch-dependent.

Recommended order: bitops first (smallest asm surface, widest unblocking),
then kthread (pattern already proven in 0180), then uaccess.
