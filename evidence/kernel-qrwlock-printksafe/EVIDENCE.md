# Batch 0202 — kernel/locking/qrwlock.c + kernel/printk/printk_safe.c

## Scope and validation teeth

qrwlock: the queued-rwlock slowpaths — contended rwlock acquisition
throughout the kernel. printk_safe: vprintk itself — **every printk in
the boot now flows through Rust** — the entire boot log output is the
differential validation of the passthrough.

## Composition resolutions

- smp_cond_load_acquire/relaxed exact expansion: READ_ONCE/cpu_relax
  spin loop; acquire adds compiler barrier (x86 TSO — smp_rmb is
  compiler-only, KCSAN absent)
- _QR_SHIFT=9/_QR_BIAS=0x200, _QW_LOCKED=0xff, _QW_WAITING=0x100 exact
- qrwlock cnts anonymous-union offset-0 access layout-exact
- arch_spin_lock/unlock whole-composition shims over qspinlock inline
- in_interrupt/in_nmi whole-composition shims (preempt-count mask chain)
- cant_migrate config-verified no-op (DEBUG_PREEMPT unset)
- force_legacy_kthread constant-false (PREEMPT_RT unset) — the
  constant-fold documented
- DEFINE_PER_CPU emission in .data..percpu with shim accessors —
  cpumask-batch precedent
- va_list by-value: x86_64 SysV array-as-pointer ABI documented;
  improper_ctypes_definitions allow with ABI reasoning — first
  va_list-passing migration
- goto-unlock restructure in write slowpath: both paths execute the
  identical arch_spin_unlock exactly; bypass structure preserved

## Harness catches this batch

1. unsafe-block binary-operand parse ambiguity (recurrence of the
   batch-0200 class) — parenthesized operands preserving short-circuit
   structure exactly (the eager-evaluation intermediate form was caught
   in self-review before compile)
2. va_list FFI-safety lint — resolved with documented ABI reasoning
3. helpers concatenation registration confirmed working
4. helper-linkage semantics definitively resolved: __rust_helper functions
   emit real rust_helper_-prefixed symbols in helpers.o; the unprefixed
   names in generated bindings are for the kernel-crate proper only.
   Separate object crates MUST use the prefixed names — batch-0201's
   rust_helper_atomic_xchg usage was already correct precedent. This
   corrects the batch-0198 note's ambiguity.

## Stage-3 review — PASS

- write-slowpath goto restructure: both paths execute identical unlock;
  the fast-path bypass verified against upstream control flow pointwise
- do-while cmpxchg loop: cnts update-on-failure semantics exact through
  the passed-by-pointer old-value
- short-circuit structure in is_printk_legacy_deferred preserved exactly
  (the eager-evaluation intermediate was self-caught pre-compile)
- boolean coercion chains exact (atomic_read != 0, ctx != 0)
- per-cpu storage section placement verified against cpumask precedent
