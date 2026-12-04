# flex_proportions Rust migration evidence (patch 0033)

`lib/flex_proportions.c` is replaced by pure Rust `lib/flex_proportions_rust.rs`; the original C implementation is removed. There is no C fallback implementation or export shim. Primitive-only helper bindings expose macro-only kernel primitives for local IRQ masking, seqcount operations, and raw spinlock initialization; the flexible-proportions algorithm itself is entirely Rust.

Fidelity preserved: initial global sentinel event, lazy per-event-type aging, approximate percpu-counter semantics, sequence-counter protocol, IRQ-safe period transitions, raw-spinlock double-checked local updates, saturation/max-fraction arithmetic and conversions, large-elapsed-period zeroing, and absence of module exports.

Validation: warning-free kernel build #59. Embedded `flex_proportions_rust` KUnit passed 4/4. The initial exact-value test oracle was corrected because upstream percpu counters are intentionally approximate on SMP and `percpu_counter_sync()` is current-CPU-only; the final tests validate exact aging arithmetic through accurate percpu-counter sums while treating public fractions as approximate. The test fixture uses stable kernel heap allocations so initialized lock/seqcount objects are not moved. QEMU regression reached `INITRAMFS_TESTS_COMPLETE`; scanned final log has zero WARNING/BUG/Oops/panic/failing-KUnit reports. Exact reconstruction through patch 0033 has zero differences.

Limitations: x86-64 tiny-config QEMU/KUnit only; no production writeback workload, dedicated multicore race stress, non-x86 validation, sanitizer, fuzzing, or broad-config validation claimed.
