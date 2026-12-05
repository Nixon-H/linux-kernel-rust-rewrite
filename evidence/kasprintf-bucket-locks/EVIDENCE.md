# Evidence: kasprintf and bucket_locks pure-Rust migrations

`lib/kasprintf.c` and `lib/bucket_locks.c` are verified pure-Rust migrations in the narrow x86-64 Linux 7.3.7 validation scope. Both original C implementations are removed. There is no C fallback implementation and no C export shim.

`kasprintf` preserves the two-pass `vsnprintf` sizing algorithm, unsigned/wrapping size arithmetic, allocation failure behavior, mismatch warning condition, `kvasprintf_const` no-percent and exact `%s` fast paths, ownership expectations, variadic ABI, and all three export symbols. `bucket_locks` preserves upstream size-selection arithmetic, unsigned truncation/wrapping edge cases, non-power-of-two behavior, zero-sized spinlock behavior, saturated allocation-size arithmetic, per-element initialization ordering, output-write-on-success behavior, and `kvfree` release semantics.

Primitive-only helpers expose macro/config-sensitive kernel primitives: allocation hooks, `WARN`, `num_possible_cpus`, `kvmalloc`, `spin_lock_init`, and `lockdep_init_map`. They implement neither formatting nor bucket-lock allocation policy.

Validation: warning-free kernel/module build #67; `kasprintf_rust` passed 8/8; `bucket_locks_rust` passed 5/5; boot reached `INITRAMFS_TESTS_COMPLETE`; no `WARNING`, `BUG:`, `Oops`, panic, or failing-KUnit reports appeared apart from literal `panic=-1` command-line text; all five historical exports (`kvasprintf`, `kvasprintf_const`, `kasprintf`, `__alloc_bucket_spinlocks`, `free_bucket_spinlocks`) were present as plain `EXPORT_SYMBOL` entries; patch `0038-kasprintf-bucket-locks-rust.patch` reconstructs the tested tree with zero differences; canonical sources are byte-identical to tested integrated sources.

Known `MODULE_LOAD_FAIL` messages for `test-kstrtox` and `rbtree_test` are documented intentional upstream test-module artifacts. Scope remains narrow x86-64 tiny QEMU/KUnit validation only.
