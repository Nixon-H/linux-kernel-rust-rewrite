# Batch 0183 design scaffold — test_objpool (module-only validation pivot)
## Strategic significance
First LOADABLE-MODULE migration in the program. Required harness extension:
in-initramfs insmod harness (gen_init_cpio spec with /modules, busybox insmod,
ordered load markers). The C reference golden output was captured pre-migration
(boot with the original test_objpool.ko): insmod_rc=11 (EAGAIN self-unload),
all 10 testcase summaries, hit/miss signatures, zero faults.

## Machinery resolutions (all verified against upstream inlines/bindings)
- kthread_run_on_cpu: kthread_create_on_cpu (REAL symbol, non-variadic —
  cpu-number formatting internal to C kthread.c) + wake_up_process unless
  IS_ERR. The 0180 variadic-format workaround NOT needed here.
- hrtimer family: all real exports (setup/cancel/forward/cb_get_time/
  start_range_ns); hrtimer_start/forward_now transcribed as exact inline
  compositions; ktime_set/us_delta exact s64 arithmetic.
- rwsem ops: real exports. completion: wait/complete real exports;
  init_completion is header-inline — transcribed exactly (done=0 +
  __init_swait_queue_head with per-site static lock key).
- atomic read_acquire/set_release/inc/dec_and_test/set: helpers-shim
  (established consumer pattern, symbols EXPORT_SYMBOL_GPL visible in
  Module.symvers — module-bindable). atomic_long_add transcribed as x86-64
  LOCK addq asm! per bitops-0181 layer; atomic_long_read plain volatile.
- preempt layer: exact vsprintf-0182 validated per-cpu preempt_count RMW
  transcription (addq/decq %gs:__preempt_count(%rip) with symbolic
  relocation), including the dec-and-test + preempt_schedule path.
- num_possible_cpus: read __num_possible_cpus; cpu_online/cpu_possible:
  cpumask bit-test composition over __cpu_online_mask/__cpu_possible_mask.
- Static per-cpu ot_pcup_items: irq_regs-established .data..percpu section
  pattern. per_cpu_ptr = byte-wise addition of __per_cpu_offset[cpu].
- msecs_to_jiffies: HZ=250 first upstream branch (m+3)/4 exactly.
- objpool API: real exported Rust symbols from the migrated objpool.c —
  the validation target itself.

## Defect caught by harness pre-closure
per_cpu_ptr: RELOC_HIDE semantics require modulo-2^64 wrapping addition —
cpu bases are biased so template-relative offsets wrap into the cpu-local
instance. Rust debug-checked arithmetic panicked on the intended wrap
("attempt to add with overflow", caught red-handed in the boot Oops with
exact file:line). THIRD instance of the documented class: C pointer
arithmetic is total/wrapping; Rust arithmetic is checked. Audit rule
extension: ANY address computation transcribed from C must use wrapping_*
ops — the compiler cannot be trusted to preserve C's total arithmetic
semantics, and runtime checked arithmetic will panic where C wraps.
Fixed with wrapping_add, documented inline.

## Validation design
Compare Rust-module boot output against the C golden reference:
- insmod_rc must be 11 (EAGAIN) — the self-unload protocol
- all 10 testcase summary lines present with correct names
- hit/miss signatures: sync cases miss==0; overrun cases hits==miss exactly
  (bulk 16 > nr_objs 8 per cpu with single cpu online); async low-hit counts
- memory allocation summaries balanced
- zero WARN/BUG/panic/oops boot-wide; INITRAMFS_TESTS_COMPLETE
