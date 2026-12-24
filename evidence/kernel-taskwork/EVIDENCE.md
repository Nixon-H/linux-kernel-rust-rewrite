# Batch 0209 — kernel/task_work.c — Evidence

## Scope
The task-work callback subsystem — task_work_add/cancel_match/cancel_func/
cancel/run — the LIFO callback chain drained on every exit-to-user and
task exit. Genuine hot-path teeth: task_work_run executes on every
return-to-userspace transition (the cmpxchg detach loop runs even when
the list is empty).

## Composition resolutions (all upstream-verified)
- try_cmpxchg pointer-width chain: instrumented wrappers collapse to
  raw_try_cmpxchg — new shim rust_helper_try_cmpxchg_ptr compiles the
  identical C macro. Used at BOTH sites (the head-of-chain in add/run
  and the interior chain-link in cancel_match).
- cond_resched(): CONFIG_PREEMPTION=y without PREEMPT_DYNAMIC makes
  _cond_resched() constant-0; DEBUG_ATOMIC_SLEEP unset empties
  __might_resched — the macro transcribes to zero code exactly.
- WARN_ON_ONCE: CONFIG_BUG unset — value-using form yields the plain
  condition (task != current check), discarded form (default case) is
  zero code — both exact.
- kasan_record_aux_stack: KASAN unset — zero code.
- irq_work_NMI_resume static: exact IRQ_WORK_INIT_HARD composition —
  node.u_flags=IRQ_WORK_HARD_IRQ(0x08) via the anonymous union, func
  the no-op, rcuwait zeroed, all other bytes zero — .data..percpu.
- this_cpu_ptr consumed through a C shim replicating the macro exactly.
- set/test_and_set_tsk_thread_flag chain: bitops on thread_info.flags
  through the banked rust_helper bitops.
- New generic TIF numbering in 7.3.x confirmed: NOTIFY_RESUME=0,
  NOTIFY_SIGNAL=2 (asm-generic/thread_info_tif.h).

## Self-review catches (pre-compile)
1. Execution-loop func call must be unconditional (upstream assumes
   non-NULL); Option-skipping form corrected to expect().
2. cancel_match cmpxchg-failure path re-verified against upstream:
   work update in place, loop re-evaluates match on the new value —
   loop structure confirmed statement-exact.
3. task_work_run inner do-while: head recomputed per iteration with
   the cmpxchg-updated work — verified exact.

## Validation
- compile: zero errors, zero warnings
- build: PASS (first attempt; helpers rebuilt with the two new shims)
- boot: 1231 passed / 0 failed across 225 suite rows — task_work_run's
  cmpxchg detach loop executing on every exit-to-user through the run
- closure: byte-exact both directions
