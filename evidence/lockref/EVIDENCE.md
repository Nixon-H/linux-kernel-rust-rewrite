# Evidence: lib/lockref.c pure-Rust migration

## Verdict

`lib/lockref.c` is verified as a pure-Rust migration in the recorded narrow x86-64 Linux 7.3.7 validation scope. The original C implementation is removed. There is no C fallback implementation and no C export shim.

## Implementation fidelity

Rust implements all six upstream entry points and owns the lockref state machine: 100-iteration cmpxchg retry policy, unlocked-lock fast-path predicate, per-operation count transitions, fallback spinlock behavior, `put_or_lock` lock ownership transfer, `put_return` nonfallback semantics, exact `-128` dead marker, and wrapping machine-count arithmetic. All six historical plain `EXPORT_SYMBOL` entries are emitted directly from Rust and were present in `Module.symvers`.

## Primitive-only helper boundary

`rust/helpers/lockref.c` exposes only exact kernel primitives that stable Rust cannot represent faithfully: `READ_ONCE(lock_count)`, `arch_spin_value_unlocked`, `try_cmpxchg64_relaxed` with its in-out expected-value update/LKMM semantics, and `assert_spin_locked`. It implements no lockref policy and exports no lockref entry point.

## Validation evidence

- warning-free kernel/module build produced `bzImage` build `#65`;
- embedded `lockref_rust`: 7 passed, 0 failed;
- tests cover increment/decrement transitions, zero/nonzero behavior, lock-held threshold transfer, nonblocking `put_return`, dead marking, and get-not-dead behavior;
- boot reached `INITRAMFS_TESTS_COMPLETE`;
- scanned final QEMU log contained no `WARNING`, `BUG:`, `Oops`, kernel panic, or failing-KUnit reports apart from literal `panic=-1` command-line text;
- all six plain `EXPORT_SYMBOL` entries for lockref appeared in `Module.symvers`;
- applying patch `0036-lockref-rust.patch` to the patch-0035 reconstruction produced a tree exactly matching the tested integration tree (`reconstruction.diff` is empty);
- canonical source `kernel-rust/lib/lockref.c.rs` is byte-identical to the tested integrated source.

## Regression artifacts

Known `MODULE_LOAD_FAIL` messages for `test-kstrtox` and `rbtree_test` are the previously documented intentional upstream test-module artifacts, not migration failures.

## Scope limitations

Validation is narrow: Linux 7.3.7, x86-64, tiny QEMU/KUnit configuration. This does not claim broad-config, non-x86, RT/debug-spinlock-layout, sanitizer, fuzzing, production, or subsystem validation. Compile-time layout assertions guard the cmpxchg fast-path assumptions rather than silently selecting the wrong algorithm.
