# percpu_counter migration evidence

`lib/percpu_counter.c` is implemented by canonical pure-Rust source `kernel-rust/lib/percpu_counter.c.rs`; the original C implementation was removed and `obj-$(CONFIG_SMP)` now builds `percpu_counter_rust.o`. There is no C fallback implementation and no C export shim.

Rust implements initialization/destruction including shared multi-counter allocation, set/add/sync/sum, approximate compare, limited-add, batch recomputation, hotplug CPU-dead folding, conditional cmpxchg and non-cmpxchg implementations, conditional hotplug list handling, debug-object hooks, module-init hotplug registration, ABI, sections, and export metadata. Primitive-only helpers expose percpu/cpu/list/hotplug/lockdep/debug-object macro operations; they implement none of the counter algorithm.

## Validation

- Warning-free final kernel/module build; `bzImage` build `#101` (the percpu object itself compiled warning-free in build `#100` and was unchanged by the subsequent test-only dec_and_lock rebuild).
- QEMU reached `INITRAMFS_TESTS_COMPLETE`.
- Embedded `percpu_counter_rust` KUnit passed 9/9, including exact initialization/set/sum, below-batch and folded adds, sync, compare, limited-add slow and lockless fast paths, unsigned 32-bit batch-width arithmetic, and shared-allocation destroy behavior.
- Exactly the eight expected plain unmangled exports are present: `percpu_counter_set`, `percpu_counter_add_batch`, `percpu_counter_sync`, `__percpu_counter_sum`, `__percpu_counter_init_many`, `percpu_counter_destroy_many`, `percpu_counter_batch`, and `__percpu_counter_compare`. `__percpu_counter_limited_add` is global but unexported, matching upstream.
- Canonical/tested source sha256 `bcab2f978926f0fccc0191b2d8ddfc3d7a38a8eeb8e2707ba82202798e646585`.
- Patches `0052` and `0053` reconstruct the tested integration tree with zero differences (`reconstruction.diff` is empty).
- Final log scan found no kernel WARNING, BUG, Oops, panic, or failing-KUnit report. The intentional upstream `rbtree_test` module-load artifact is previously documented.

## Configuration and scope limitations

Recorded configuration: SMP, HOTPLUG_CPU, and HAVE_CMPXCHG_LOCAL enabled; debug objects for percpu counters disabled. Debug-object code is implemented but not runtime-validated in this configuration. Static global lock representation is valid for the recorded non-debug-spinlock/non-RT configuration and unsupported configurations fail closed at compile time. Nested KVM exposed only one boot CPU, so CPU-hotplug folding and true multi-CPU behavior are not runtime-proven. Allocation-failure injection, consumer stress, lockdep/KCSAN, non-x86 behavior, production readiness, and performance parity are not claimed.
