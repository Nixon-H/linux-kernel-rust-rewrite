# once migration evidence

`lib/once.c` is implemented by canonical pure-Rust source `kernel-rust/lib/once.c.rs`; the original C implementation was removed and the core `obj-y` list now builds `once_rust.o`. There is no C fallback implementation and no C export shim.

Rust implements the hardirq-safe and sleepable once state machines, exact lock/unlock ordering, completion flag updates, deferred static-key disable control flow, allocation-failure behavior, module-reference ordering, workqueue callback lifetime, ABI, module metadata, and all four upstream plain exports.

Primitive-only helpers expose macro/static-inline allocation, workqueue initialization/scheduling, static-key operations, module-reference operations, mutex unlock, and exact `kmalloc_obj` allocation typing. They implement none of the once state machine. The allocation helper duplicates only the private allocation type so the upstream `kmalloc_obj(*w, GFP_ATOMIC)` macro can be applied exactly; it does not implement initialization ordering or callback logic.

## Validation

- Warning-free kernel/module build including objtool; `bzImage` build `#94`.
- QEMU reached `INITRAMFS_TESTS_COMPLETE`.
- Embedded `once_rust` KUnit passed 3/3: hardirq-safe repeated-use behavior, sleepable repeated-use behavior, and a four-kernel-thread contention test in which exactly one contender won.
- Exactly four plain exports are present: `__do_once_start`, `__do_once_done`, `__do_once_sleepable_start`, and `__do_once_sleepable_done`.
- Canonical/tested source sha256 `d68d062b16b2e876651b441814c6a6f90c0359e25c77dbfd676b11c1e8acf837`.
- Patch `0051-once-rust.patch` reconstructs the tested integration tree with zero differences (`reconstruction.diff` is empty).
- Final log scan found no kernel WARNING, BUG, Oops, panic, or failing-KUnit report. `panic=-1` is a command-line parameter, test names containing `noops` are benign, and the intentional upstream `rbtree_test` module-load artifact is previously documented.

## Configuration and scope limitations

The recorded configuration has `CONFIG_JUMP_LABEL` unset, so validation covers the static-key fallback representation rather than jump-label patching behavior. `CONFIG_MODULE_UNLOAD` is unset, so module-reference ordering is compile/flow validated but unload-race behavior is not meaningful in this configuration. Static spinlock/mutex zero representations are validated only for the recorded configuration without `CONFIG_DEBUG_SPINLOCK`, `CONFIG_DEBUG_LOCK_ALLOC`, or `CONFIG_PREEMPT_RT`; other configurations require separate validation. The nested KVM/SeaBIOS environment exposed only one boot CPU in prior runs, so the kernel-thread contention test validates serialized scheduler interleavings but is not claimed as multi-core stress. Broad consumer stress, early-boot consumer coverage, lockdep/KCSAN validation, non-x86 behavior, production readiness, and performance parity are not claimed.

## 2026-12-21 lifetime-race correction

A later SMP=2 baseline audit exposed an intermittent null dereference in `kthread_stop` during `concurrent_irq_once_admits_exactly_one_winner`. The root cause was test-side task lifetime, not the once state machine: contender threads can return before `kthread_stop`, and upstream requires callers to keep the task alive in that case. The KUnit test now takes an extra task reference immediately after creation and releases it with `kthread_stop_put` (`0130-once-kthread-lifetime-fix.patch`). Independent review confirmed the reference ordering and balanced refcounting.

Corrected canonical/tested source sha256: `276aac67ae43f755c60ab413803f38ec849e149fe8b270ef4b17a82a545b3537`. The exact reconstructed baseline passed `once_rust` 3/3 in three independent SMP=2 QEMU boots, with zero panic/BUG/WARNING/Oops/not-ok/call-trace/RIP/general-protection matches; see `evidence/baseline-137/`. The older hash and QEMU claims above describe the pre-correction evidence and are retained only as historical context.
