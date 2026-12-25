# Batch 0210 — kernel/irq_work.c — Evidence

## Scope
The NMI-safe hardirq-context callback framework — queue/queue_on/run/tick/
sync/single — completing the subsystem chain whose consumer side
(irq_work_NMI_resume) was migrated in batch 0209.

## Object-level ground truth (the decisive technique again)
The pristine C object was captured and compared before deletion:
- .initcallearly.init: 4 bytes, identical alignment — the FIRST initcall
  migration in the program; exact PREL32 emission (.long fn - .) via
  global_asm producing the same R_X86_64_PC32 relocation shape.
- .data..percpu: exactly 0x10 bytes in BOTH objects — proof that the
  PREEMPT_RT thread machinery (irqwork_threads/irq_workd/irq_work_wakeup/
  wake_irq_workd/run_irq_workd/irq_workd_setup) is compile-time
  eliminated upstream identically to here.
- Undefined-reference inventory matches: boot_cpu_data, cpu_number,
  __cpu_online_mask, preempt_schedule_thunk, finish_rcuwait, rcuwait_wake_up,
  schedule, synchronize_rcu, __smp_call_single_queue, __preempt_count.
- ksymtab export entries present for the three GPL exports.

## Systematic exactness catches this batch — all object-verified
1. **preempt_enable's conditional schedule is NOT a C call**: x86 emits
   `asm volatile("call preempt_schedule_thunk" : ASM_CALL_CONSTRAINT)`.
   The banked composition in vsprintf/test_objpool (extern-call to
   preempt_schedule) is a DIVERGENCE — boot-tolerated because the path
   rarely fires, but object-level wrong. Correct here; banked artifacts
   flagged for refinement (logged in REMAINING_ISSUES).
2. **WARN_ON_ONCE collapse refined**: the pure condition evaluations
   SURVIVE in upstream's object — proven by the __cpu_online_mask
   reference. The batch-0200 documented resolution ("no code at all")
   is wrong for memory-reading conditions: cpu_is_offline/in_nmi are
   evaluated and discarded exactly. Correction documented.
3. **smp_store_mb is an xchg on x86** — the locked exchange IS the full
   barrier; not a store-plus-fence. set_current_state transcribes to a
   single xchg_uint.
4. **arch_irq_work_has_interrupt is runtime** — boot_cpu_has(APIC) is a
   capability-bitmap test (APIC absent from REQUIRED_MASK0), so the
   rcuwait arms in single/sync are genuinely live conditional code.
5. **guard(rcu) collapses to preempt_disable/enable** — PREEMPT_RCU
   unset; the exported preemptible-RCU __rcu_read_lock isn't even compiled.
6. **signal_pending_state(TASK_UNINTERRUPTIBLE)** compile-time-collapses
   — no shared bits with INTERRUPTIBLE|WAKEKILL.

## Composition inventory banked
- llist cmpxchg-chain add/del_all/empty exact (reusing 0209's shim)
- %gs:cpu_number direct per-cpu read; smp_processor_id inline form
- unconditional function-pointer call through transmute (no panic path)
- this_cpu_ptr consumed through C shims — identical composition, with
  the object-cosmetic divergence documented (upstream inlines the
  this_cpu_off addition; here it lives in helpers.o)

## Validation
- compile: zero errors, zero warnings
- build: PASS after the tick_nohz constant-collapse fix (NO_HZ unset)
- boot: 1231 passed / 0 failed across 225 suite rows — the initcall
  entry is invoked during early init; table integrity plus the queue/
  claim/cmpxchg machinery exercised through irq_work users at boot
- closure: byte-exact both directions

## Harness catch
tick_nohz_tick_stopped is a constant-0 static inline with CONFIG_NO_HZ
unset — first-pass link failure root-caused and collapsed exactly. Dead
per-cpu shims referencing eliminated statics were the second link
failure class — removed with the same object-truth justification.
