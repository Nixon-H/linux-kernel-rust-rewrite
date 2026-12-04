# argv_split/dec_and_lock migration evidence

Scope: Linux 7.3.7, x86-64 QEMU/KUnit configuration. This checkpoint also enables `CONFIG_SMP=y`, so the locking implementation is validated in an SMP-capable kernel rather than only a uniprocessor build.

Migrated files: `lib/argv_split.c` and `lib/dec_and_lock.c`. Neither has a C fallback implementation or C export shim. Rust objects occupy the original object positions and exports are emitted directly from Rust.

Validation:

- warning-free kernel/module build; `bzImage` build #27 produced
- embedded `argv_split_rust` KUnit: pass 3, fail 0
- embedded `dec_and_lock_rust` KUnit: pass 4, fail 0
- regression modules load, upstream siphash/kstrtox/scanf/memcat/rbtree validation still executes, and boot reaches `INITRAMFS_TESTS_COMPLETE`
- final QEMU log contains zero WARNING, BUG, Oops, and panic reports
- all four historical atomic decrement-and-lock exports and both argv exports appear in `Module.symvers`
- patch `0014` reconstructs the tested tree with zero `diff -qr --no-dereference` differences

Interop boundary note: the migration adds irq-save/raw-spinlock wrapper functions to upstream Rust-for-Linux `rust/helpers/spinlock.c` because those operations are C macros/inline functions. These helpers expose the kernel primitive to Rust; they are not a fallback implementation of `dec_and_lock`, whose algorithm remains entirely in Rust. This is the same interoperability pattern already used by upstream Rust-for-Linux for spinlocks and atomics.

Limitations: embedded tests establish deterministic zero/nonzero transitions and lock ownership for normal/raw/irqsave variants, but do not yet include a dedicated multi-threaded race stress test. SMP is enabled and QEMU runs with two vCPUs, yet focused contention validation remains future work. No broad-config, non-x86, production, sanitizer, fuzzing, allocation-failure-injection, or subsystem migration claim is made.
