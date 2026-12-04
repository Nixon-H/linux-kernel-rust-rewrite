# ratelimit Rust migration evidence (patch 0031)

`lib/ratelimit.c` is replaced by pure Rust `lib/ratelimit_rust.rs`; the original C implementation is removed. There is no C fallback implementation of the ratelimit state machine and no C export shim.

Fidelity preserved: disabled/uninitialized state behavior, exact trylock/irqsave locking protocol, intentional contended-lock lockless burst consumption, snapshot/current-field distinctions, wrapping jiffies comparison, initialization/expiry ordering, missed-count accounting, reset behavior, deferred diagnostic behavior, and plain non-GPL `___ratelimit` export.

Primitive-only Rust helper bindings expose `raw_spin_trylock_irqsave` and the exact fixed-format `WARN_ONCE`/`printk_deferred` kernel primitives. They do not implement the ratelimit algorithm.

Validation: warning-free build #51; embedded `ratelimit_rust` KUnit 7/7 including burst exhaustion, disabled states, reinitialization, expiry, missed reset, release-message state, and contended-lock behavior; boot reached `INITRAMFS_TESTS_COMPLETE`; zero WARNING/BUG/Oops/panic/failing KUnit reports in the scanned final log; `___ratelimit` remains plain `EXPORT_SYMBOL`; exact reconstruction with zero differences.

Limitations: x86-64 tiny-config SMP QEMU/KUnit only; no production workload, non-x86, broad config, sanitizer, fuzzing, or interrupt/NMI stress validation claimed. Negative-warning path is compile/link validated but deliberately not triggered to avoid warning taint.
