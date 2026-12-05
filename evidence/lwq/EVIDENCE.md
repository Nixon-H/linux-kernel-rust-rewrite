# Evidence: lib/lwq.c pure-Rust migration

`lib/lwq.c` is verified as a pure-Rust migration in the narrow x86-64 Linux 7.3.7 validation scope. The original C implementation is removed. There is no C fallback implementation and no C export shim.

Rust implements the complete dequeue-side state machine: empty precheck, spinlock serialization, staged-ready consumption, sentinel publication with release ordering, refresh from the lockless producer list in oldest-first order, null-refresh recovery, single-item dequeue, dequeue-all concatenation, ABI, and GPL exports. Primitive-only helpers expose the external inline `lwq`/`llist` primitives used by the implementation; the list reversal operation itself is already the migrated Rust `llist_reverse_order` implementation.

Validation: warning-free kernel/module build #80; embedded `lwq_rust` passed 2/2, covering oldest-first refresh and ready-plus-new dequeue-all concatenation; `refcount_rust` regression remained 4/4 and `rcuref_rust` regression remained 4/4; boot reached `INITRAMFS_TESTS_COMPLETE`; no `WARNING`, `BUG:`, `Oops`, kernel panic, or failing-KUnit reports appeared apart from literal `panic=-1` command-line text; exactly two GPL exports (`__lwq_dequeue`, `lwq_dequeue_all`) appeared in `Module.symvers`; patch `0044-lwq-rust.patch` reconstructs the tested tree with zero differences; canonical source is byte-identical to the tested integrated source.

Scope remains narrow x86-64 tiny QEMU/KUnit validation only. The tests validate representative ordering and state transitions but do not claim formal lockless-memory-model proof, adversarial multi-producer stress, non-x86 validation, or production readiness. Known MODULE_LOAD_FAIL messages for upstream test modules are documented intentional artifacts.
