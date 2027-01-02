# build_policy genuine port — wave22g extern-reference scan resolution

Methodology: `relcmp3.py` (extern-only per-function relocation comparison,
proven in source-reupgrade-workqueue-20270101) run over
oracle `build/kernel/sched/build_policy.o` vs genuine-port `build_policy.c.o`
(compiled by `/tmp/compile_genuine_port.py` under the pinned rustc 1.100.1
kbuild invocation, oracle-local symbols objcopy-localized post-compile).

Interface surface results (fixed object, post-locking-repair):
- undefined symbol surface: IDENTICAL (zero differences either direction)
- global defined surface: IDENTICAL — 117/117 symbols, zero binding-class
  mismatches after localization
- export surface (.export_symbol): IDENTICAL — same 11 entries, same order,
  same offsets: play_idle_precise, get_cpu_idle_time_us,
  get_cpu_iowait_time_us, task_cputime_adjusted, set_user_nice,
  sched_setattr_nocheck, sched_set_fifo, sched_set_fifo_low,
  sched_set_normal, yield, yield_to
- .data..percpu layout: EXACT — all six per-cpu objects (local_cpu_mask_dl,
  dl_pull_head, dl_push_head, local_cpu_mask, rt_pull_head, rt_push_head)
  at identical offsets with identical sizes (0x60 bytes total both)
- .rodata identical layout (sysctl_sched_dl_period_min/max +
  runnable_avg_yN_inv at same offsets), .data..once both 2 bytes,
  .data..read_mostly both 4 bytes, .rodata.str1.1 both 0x88
- .data same size (0xc) but element order differs (layout item, open)
- .bss 0x10 vs oracle 0xc — 4 bytes larger from dl_cookie/
  arch_needs_tick_broadcast ordering-alignment (layout item, open)
- text sizes differ (representation classes — accepted per workqueue
  methodology precedent)

## relcmp3 per-function dispositions (26 flagged functions)

CONFIRMED DEFECT — repaired:
1. raw_spin_rq_lock_irq/raw_spin_rq_unlock_irq composition (affected
   dequeue_task_idle, do_sched_yield, sched_init_dl_servers extern sets):
   the port called the monolithic `_raw_spin_lock_irq`/`_raw_spin_unlock_irq`
   externs — the pi_lock composition — for rq locks.  Upstream rq variants
   are exactly `cli;raw_spin_rq_lock_nested(rq,0)` and
   `_raw_spin_unlock;sti` respectively; the monolithic externs enable
   interrupts before preempt_enable() instead of after, which is observable
   when the preempt count reaches zero at these sites.  Repaired in
   build_policy_abi.rs; post-repair disassembly matches the oracle
   composition instruction-for-instruction at all three sites.

REPRESENTATION CLASSES — no semantic divergence (per-function evidence):
2. __sched_setscheduler (oracle-only __setparam_fair/set_load_weight):
   references moved into the rust-internal __setscheduler_params helper
   (mangled, non-inlined); GCC inlined the helper.  Source-verified:
   __setscheduler_params invokes the same externs.
3. __x64_sys_sched_setaffinity (oracle-only _copy_from_user): same class —
   rust get_user_cpu_mask helper is out-of-line, GCC inlined it.
4. account_process_tick (rust-only kernel_cpustat): rust inlined
   account_idle_time's cpustat access; GCC kept account_idle_time
   out-of-line.  Source-verified identical selection logic including the
   HARDIRQ_OFFSET composition and sign-extension equivalence.
   vtime/kcpustat_idle_dyntick/irqtime/steal pieces are config-inactive
   (TICK_CPU_ACCOUNTING=y, VIRT_CPU_ACCOUNTING_GEN/IRQ_TIME_ACCOUNTING/
   PARAVIRT unset; NO_HZ unset makes kcpustat_tick_overlap the zero
   inline).  account_user_time disassembly matches the oracle exactly
   including the nice-index composition (sub 0x78 vs add -120) and
   task_group_account_field tail call.
5. add/sub_running_bw, enqueue_top_rt_rq (rust-only cpufreq_update_util_data
   +__per_cpu_offset): cpufreq_update_util() inlined — the upstream bw
   functions do call cpufreq_update_util(rq,0); GCC fully inlined the outer
   functions instead.  Source-verified.
6. dequeue_task_idle/do_sched_yield/sched_init_dl_servers: see item 1 —
   defect repaired.
7. dl_add_task_root_domain (oracle-only housekeeping_cpumask/
   housekeeping_enabled/cpuset_cpus_allowed_locked): references moved into
   out-of-line rust helper dl_get_task_effective_cpus; source-verified all
   three calls present in upstream order.
8. dl_bw_manage/sched_dl_overflow/sched_dl_global_validate
   (runqueues/__per_cpu_offset movement): intra-unit inlining movement
   between the three functions; aggregate references preserved.
9. dl_task_timer/find_lock_later_rq/find_lock_lowest_rq/pull_dl_task/
   pull_rt_task (rust-only double_rq_lock): PREEMPTION=y upstream
   double_lock_balance is exactly `raw_spin_rq_unlock;
   double_rq_lock;return 1` — GCC outlined it as _double_lock_balance.isra.0
   so the oracle's double_rq_lock reference lives inside the clone.
   Source-verified against sched.h:3312.
10. init_dl_entity (oracle-only hrtimer_setup x2): references moved into
    rust init_dl_task_timer/init_dl_inactive_task_timer helpers.
11. pull/push/set_next/switched balance_push_callback+__per_cpu_offset:
    deadline_queue_push_tasks/rt_queue_push_tasks inlined into callers by
    rustc; GCC emitted them as .part.0/outline clones.
12. sched_setaffinity (rust-only const_current_task): CONFIG_MULTIUSER=n —
    check_same_owner() collapses to constant true (uid_eq is the constant
    inline), ns_capable() is constant true; the entire privilege block is
    dead.  GCC eliminated the residual current_cred load; LLVM retained it.
    Documented dead-multiuser-eval class (same family as the workqueue
    dead-warn-eval class).  No semantic difference: no privilege outcome
    can differ.
13. wakeup_preempt_dl (rust-only __cpu_present_mask x2): cpudl_find inlined
    into check_preempt_equal_dl into wakeup_preempt_dl by rustc; oracle
    keeps cpudl_find out-of-line.  Both objects' cpudl_find reference the
    mask identically.
14. do_idle (rust-only cpu_idle_poll/do_sched_setscheduler): scan artifact —
    the objdump raw-target decoding of `call arch_cpu_idle_dead` prints the
    next function's symbol; the relocation target is correct.
    cpu_idle_poll difference is clone/inlining placement.
15. enqueue_top_rt_rq/dl_task_timer etc. remaining per-cpu/this-cpu noise:
    same classes as above.

## Targeted source-level audit coverage this segment (all PASS unless noted)

- cpudl heap operations (heapify_down/up/heapify/set/clear/init/find)
  including the max-heap ordering, backpatch idx bookkeeping, IDX_INVALID
  handling, capacity-fallback max_cpu selection, and kmalloc zeroing —
  exact.
- PELT arithmetic: decay_load 32-bit collapse and bounds, accumulate_sum
  wrapping arithmetic including u32 truncation of util_sum decay result,
  period_contrib update ordering, contrib initialization from the original
  delta parameter, __accumulate_pelt_segments c1+c2+c3 wrapping, x86
  mulq+shrd mul_u64_u32_shr composition — exact.
- dl server state machine: dl_server_start/stop, defer_idle clearing order,
  bandwidth-attachment gate, update_curr forwarding through the donor
  class — exact.  sched_init_dl_servers per-cpu lock/update/params/
  entity-init sequence — exact.
- dl_server_timer/dl_task_timer/inactive_task_timer: scoped-lock
  composition, throttle/boost/defer checks, offline-migration pin
  sequencing (lockdep compiled out), TASK_DEAD/non_contending bandwidth
  paths — exact.
- dl_task_offline_migration: fallback cpumask selection, bandwidth
  migration ordering, root-domain dl_bw transfer with cpumask_weight —
  exact.
- push_dl_task/pull_dl_task/pick_next_pushable_dl_task/find_lock_later_rq:
  donor==curr union equivalence verified against CONFIG_SCHED_PROXY_EXEC=n;
  retry conditions, throttle/offline migration checks, dmin ordering —
  exact.
- update_curr_dl_se: delta_exec<=0 yielded fallthrough structure,
  server/special early returns, scaling, defer-idle/defer-running
  transitions, throttle/dequeue/replenish ordering — exact.
  WARN_ON_ONCE(!start_dl_timer()) side-effect evaluation confirmed live
  under CONFIG_BUG=n (condition is evaluated, warning machinery evaporates).
- update_curr_rt: RT_GROUP_SCHED unset — bandwidth block evaporates —
  exact.
- select_task_rq_rt: WF flag gate, curr/donor volatile pair, fits-capacity
  bail ordering, lowest-priority target comparison — exact.
- __sched_setscheduler: policy validation order, recheck loop, dl admission
  control (dl_bandwidth_enabled == sysctl_sched_rt_runtime>=0), dl_prio ==
  prio<0 hence !dl_prio(newprio)==newprio>=0 verified, sched_change
  per-cpu ctx scope semantics including ENQUEUE_HEAD flag mutation before
  sched_change_end, KEEP_PARAMS gate, uclamp compiled out,
  __setscheduler_dl_pi compiled out (RT_MUTEXES unset) — exact.
- sched_copy_attr: copy_struct_from_user ordering (trailing zero-check
  before interoperable copy), -E2BIG conversion with put_user size
  writeback at both exits, VER0/VER1 size gates, nice clamp — exact.
- sched_getattr: DL_DYNAMIC flags validation, get_params masking,
  copy_struct_to_user tail-zero-before-copy ordering — exact.
  security_task_getscheduler compiled out (SECURITY absent).
- sched_setaffinity: MULTIUSER=n privilege evaporation adjudicated (item
  12); kmalloc user_mask path, affinity_context initialization — exact.
- account_process_tick: item 4 — exact.
- enqueue_task_rt/dequeue_task_rt: timeout clearing, pushable interlock —
  exact.
- idle: dequeue_task_idle composition, idle_rq ttwu/nr_running conjunction
  (prior segment repair) — exact.
- dl_add_task_root_domain/dl_clear_root_domain(_cpu)/dl_server_add_bw —
  exact.
- BUG/WARN lowering: BUG_ON compiles to evaluate+ud2 branch in this config
  (oracle evidence: 12 ud2 sites); port replicates via bug_ud2() at the
  same conditions.

## ud2/trap-artifact classification (resolved — benign representation class)

Oracle contains 12 ud2 instructions; the port contains 22.  Per-function
audit shows the rust count is exactly 2x the oracle count at every site
(switching_to_idle, prio_changed_idle, pick_next_pushable_task x5/x10,
pick_task_rt, dequeue_rt_stack, dl_add_task_root_domain, __sched_setscheduler;
oracle-only dl_task_of site inlined away in rust).  Root cause: rust BUG
lowering is `asm!("ud2", options(noreturn, nostack))` inside an
extern-C void function.  Inline asm is not a control-flow terminator in
LLVM IR, so the block terminator `unreachable` remains after the inlined
asm and the x86 backend lowers it to a second adjacent ud2.  Execution
semantics are identical: the first ud2 traps unconditionally at the same
program points as the oracle; the second is unreachable dead padding.
No rust panic paths exist (no core::panicking references in either object;
panic-free confirmed by undefined-surface identity with the C oracle).

## In-tree integration verification (2026-01-02)

- Synced 12 files byte-identically into tree/kernel/sched/
  (build_policy.c.rs → both build_policy.c.rs and build_policy_rust.rs,
  plus the 10 module files).
- Byte-transcription preserved: git history + /tmp/w22g-tree-backup/
  (sha256 2f05e13c571749d4ea9b548fff1a952ff834f0148950c853d8284643d6f0af77,
  matching wave22b pretranscription-hashes.txt).
- rust-localize/build_policy_rust.list created in both tree/ and build/
  rust-localize dirs: 178 oracle-local symbols (overinclusive — objcopy
  ignores absent names; matches the mechanism used by workqueue/
  build_utility waves).
- In-tree compile under the parallel-wave lock: RUSTC
  kernel/sched/build_policy_rust.o, OBJBUILD_RC=0, no warnings.
- Without localization the object exposed 35 extra global symbols
  (upstream-static helpers GCC outlines as locals: decay_load, dl_task_of,
  raw_spin_rq_lock, put_task_struct, task_group_account_field, ...).
  Two of them collide in name with LOCAL symbols in core/fair objects —
  harmless to the link but an interface violation.  With the localize
  list: undefined surface identical, global surface identical 117/117,
  zero binding-class mismatches in the integrated object.

## Controlled boot experiment — fault ownership of the rcu_exp_gp_kthr crash

Context: the shared integration tree is concurrently mutated by multiple
waves (rcu genuine-port sync of kernel/rcu/tree*.rs at 08:53–09:12,
kthread, tty/serial, security).  First boot of the genuine-port kernel
(bzImage #193) progressed through 77 KUnit top-level suites / 603+ passing
tests on SMP2 — threaded context-switch, timer, wakeup, RT-elevation and
idle paths all heavily exercised — then crashed deterministically in
PID 16 `rcu_exp_gp_kthr`: `call *0x10(%rbx)` in kthread_worker_fn jumped
into rcu data (func-pointer corruption in the kthread-work/RCU-expedited
work-item path).  rcu_exp_gp_kworker is the kthread worker created by
kernel/rcu/tree_exp.c and elevated to SCHED_FIFO; the expedited-GP work
items (rew_work) are initialized/queued by the RCU wave's in-progress
genuine port.

Experiment: control kernel built byte-for-byte identically except the
scheduler — build_policy_rust.rs temporarily restored to the prior
byte-transcription (sha256 2f05e13c…, object size 70040 vs genuine 81544,
both verified).  Booted under the same KVM SMP2 stress harness
(tools/run_stress_qemu.sh quick).

RESULT: the control kernel crashes IDENTICALLY — PID 16 rcu_exp_gp_kthr,
same NULL/garbage func-pointer signature, at the same boot phase.
3/3 genuine-scheduler boots and 1/1 control boot all hit the same
deterministic crash.  The defect is therefore independent of the scheduler
subsystem: it belongs to the in-progress RCU/kthread genuine-port state.
The CPU-enumeration symptom separately observed under the rootless TCG
harness (1 CPU) is a harness artifact — the same kernel enumerates
"CPU topo: Max. logical packages: 2" and boots SMP2 under the KVM stress
harness; topology enumeration also precedes all scheduler execution in
setup_arch, so it cannot be scheduler-caused.

Validation status consequence: end-to-end SMP2 userspace stress/soak is
environmentally blocked by the other wave's defect — the boot does not
survive to init for EITHER scheduler build.  Everything up to the crash
(603+ KUnit tests, threaded SMP2 operation across the full boot) executes
correctly with the genuine-port scheduler.  Full stress validation should
be re-run once the RCU/kthread defect is fixed in the shared tree; the
genuine port was restored in tree/kernel/sched/ (byte-identical to the
repo copy) so combined-tree validation uses the upgraded scheduler.

## Diagnostic analysis of the concurrent rcu_exp_gp_kthr corruption (for the rcu wave)

Mechanism analysis of the deterministic crash shared here for the
concurrent wave's debugging — the defect is in their code, but the
mechanism is now precisely constrained:

- `synchronize_rcu_expedited()` queues `rew` — a STACK-allocated
  `struct rcu_exp_work` — onto `rcu_exp_gp_kworker` and then sleeps in
  `wait_event(rnp->exp_wq[...], sync_exp_work_done(s))`.  The C lifetime
  argument: the GP cannot complete unless the worker dequeued and entered
  `wait_rcu_exp_gp()` (which reads `rewp->rew_s` once at entry), so the
  stack frame physically outlives every use.  In LLVM, the bytes can be
  reused as soon as the alloca's live range ends — the wait_queue_entry
  or other temporaries in the same frame can overlap `rew` while it is
  still queued, corrupting the func pointer at +0x10 before the worker
  reads it.  The crash signature (`call *0x10(%rbx)` in kthread_worker_fn
  jumping into rcu data, deterministic PID 16) matches exactly.
- The rcu port already carries a volatile lifetime anchor
  (tree_exp.rs:630-641) but the crash persists — so either the anchor
  does not actually pin the alloca across the wait loop (inspect the
  generated frame layout: if the wait entry overlaps rew the anchor is
  ineffective), or the early-return path is the real culprit:
  `sync_exp_work_done()` returning true before the work is consumed
  would let `synchronize_rcu_expedited` RETURN while the item is still
  queued — no anchor can help after frame destruction.  Prime suspects
  for spurious completion: the wrapping sequence-number comparisons
  (`rcu_exp_gp_seq_done`/`ulong_cmp_lt`/`ulong_cmp_ge` helpers) and the
  funnel-lock fast/slow path ordering in exp_funnel_lock.
- A robust fix independent of compiler lifetime behavior: allocate the
  rew in storage that outlives the handoff by construction — e.g. re-wait
  on work-item completion (kthread_flush_work) instead of only GP
  completion before returning, or use a small pool/static-per-CPU rew
  guarded by the exp_mutex serialization (upstream relies on C lifetime
  semantics that LLVM does not guarantee).
- The scheduler's only role in this path is the TASK_UNINTERRUPTIBLE
  sleep/wake of the waiter, which the byte-transcription control experiment
  shows behaves identically either way.
