# errseq memory-ordering correction evidence

This is a correctness correction to the already-counted `lib/errseq.c` migration. It does not increase the verified-file count.

## Defect corrected

The previously integrated implementation used Rust/C++ `core::sync::atomic` compare-exchange ordering (`Acquire`/`AcqRel`) to approximate upstream non-suffixed LKMM `cmpxchg()` semantics. That is not an exact representation of the upstream Linux Kernel Memory Model operation.

The corrected implementation uses Rust-for-Linux `kernel::sync::atomic` primitives:

- relaxed atomic loads for upstream `READ_ONCE()`;
- `cmpxchg(..., Full)` for upstream non-suffixed `cmpxchg()`;
- explicit wrapping arithmetic for unsigned counter arithmetic.

The bit layout and algorithm remain upstream-compatible: errno mask `0x0fff`, SEEN bit `0x1000`, and counter increment `0x2000`.

## Helper boundary

`rust/helpers/errseq.c` contains one primitive-only diagnostic binding:

```c
__rust_helper bool rust_helper_errseq_warn_invalid(bool condition, int err)
{
	return WARN(condition, "err = %d\n", err);
}
```

The helper performs only the upstream `WARN()` primitive with the exact diagnostic payload. The condition, retry policy, sequence arithmetic, control flow, and all externally visible errseq behavior are implemented in Rust. This is not a C fallback implementation or export shim.

## Validation performed

- Final kernel build: warning-free; `bzImage` build `#7` in `build.log`.
- QEMU reached `INITRAMFS_TESTS_COMPLETE` exactly once in `qemu.log`.
- Embedded `errseq_rust` KUnit result: **9/9 pass**.
- No `WARNING:`, `BUG:`, `Oops`, kernel panic, or failing-KUnit report was present in the final failure scan.
- Export matrix in `module-symvers.txt`: exactly four plain exports and no GPL exports:
  - `errseq_set`
  - `errseq_sample`
  - `errseq_check`
  - `errseq_check_and_advance`
- Canonical `kernel-rust/lib/errseq.c.rs` and tested `lib/errseq_rust.rs` are byte-identical.
- Patch `kernel-integration/linux-7.3.7/0062-errseq-memory-ordering-fix.patch` applied to the committed post-`0060` reconstruction base and reconstructed the tested files with zero differences; `reconstruction.diff` is empty.

## Configuration-dependent warning-test note

The recorded configuration has `# CONFIG_BUG is not set`. In this configuration upstream `WARN()` compiles to the no-output form while still returning its condition. Therefore the invalid-input test validates the exact return/state behavior and asserts a suppressed-warning count of zero for this configuration. Warning text emission is not claimed as runtime-validated under this configuration. In a `CONFIG_BUG=y` configuration the test expects four suppressed warnings for the four invalid calls.

## Explicit limitations

The concurrency test is a smoke test in a nested mostly-single-CPU environment, not a production multicore stress proof. Lockdep/KCSAN validation, fault injection, non-x86 validation, broad consumer stress, production readiness, and performance parity remain unclaimed.
