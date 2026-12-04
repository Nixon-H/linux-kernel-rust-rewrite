# irq_regs Rust migration evidence (patch 0034)

`lib/irq_regs.c` is replaced by pure Rust `lib/irq_regs_rust.rs`; the original C implementation is removed. There is no C fallback implementation or C export shim. The migrated file's only upstream implementation object, per-CPU `__irq_regs` storage, is defined in Rust with zero initial value, correct `.data..percpu` section placement on SMP, correct symbol name, and plain non-GPL `EXPORT_PER_CPU_SYMBOL`-equivalent metadata.

Fidelity preserved: no object is emitted for LoongArch or MIPS, matching `ARCH_HAS_OWN_IRQ_REGS`; x86-64 uses the generic per-CPU object. The architecture-header accessors remain the authority for current-CPU access. A primitive-only helper exposes the existing static-inline accessors to embedded tests; it does not implement the migrated storage object.

Validation: warning-free kernel build #60. Embedded `irq_regs_rust` KUnit passed 2/2, exercising real `get_irq_regs()`/`set_irq_regs()` current-CPU round-trips, restoration, and null values. `__irq_regs` is present in `.data..percpu` and in `Module.symvers` as plain `EXPORT_SYMBOL`. QEMU regression reached `INITRAMFS_TESTS_COMPLETE` with zero WARNING/BUG/Oops/panic/failing-KUnit reports. Exact reconstruction through patch 0034 has zero differences.

Limitations: x86-64 tiny-config QEMU/KUnit only. The validation does not exercise interrupt-entry use beyond normal boot/IRQ activity, LoongArch/MIPS ownership paths, non-x86 percpu relocation details, production workloads, or dedicated interrupt stress.
