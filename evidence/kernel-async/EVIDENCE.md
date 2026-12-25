# Batch 0212 — kernel/async.c — CONTINUATION SURFACE (resolution complete, transcription pending)

Status: composition resolution COMPLETE and verified against upstream
sources; artifact transcription not yet written. This document is the
mechanical continuation specification — next turn executes it directly.

## File facts (upstream kernel/async.c, 362 lines)
- Statics: LIST_HEAD(async_global_pending), ASYNC_DOMAIN(async_dfl_domain)
  = { .pending = LIST_HEAD_INIT, .registered = 1 }, DEFINE_SPINLOCK(async_lock),
  async_wq (NULL), DECLARE_WAIT_QUEUE_HEAD(async_done), entry_count (atomic 0),
  next_cookie = 1 (async_cookie_t = u64).
- Exports (all GPL): async_schedule_node_domain, async_schedule_node,
  async_synchronize_full, async_synchronize_full_domain,
  async_synchronize_cookie_domain, async_synchronize_cookie, current_is_async.
- async_schedule_dev_nocall: NOT exported but non-static.
- async_init: __init, called explicitly from init/main.c:1671 — NOT an
  initcall; plain .init.text placement.
- Internal: microseconds_since, lowest_in_progress, async_run_entry_fn,
  __async_schedule_node_domain.

## Composition resolutions (all upstream-verified)
- spin_lock_irqsave/irqrestore: banked pass-through to _raw_spin_*
  exported symbols (batch-0200 resolution — exported symbols embody
  preempt/irq chain exactly).
- pr_debug = no_printk (no DYNAMIC_DEBUG, no DEBUG): args dead — BUT
  calltime = ktime_get() in async_run_entry_fn is OUTSIDE pr_debug and
  the call survives in upstream (non-pure function call, dead result);
  transcribe the call unconditionally. microseconds_since only ever
  appears inside pr_debug args — its body can compile out with the
  call sites, but keep the helper transcribed faithfully regardless.
- ktime_get: real exported T symbol. ktime_sub = s64 subtraction;
  ktime_to_ns = identity (ktime_t IS s64); microseconds_since =
  (now - start) >> 10 with wrapping s64 arithmetic.
- kzalloc_obj(P, [gfp]) = kzalloc(size_mul(sizeof(P),1), gfp-or-default):
  size_mul banked (batch-0193), alloc-hooks collapse banked
  (MEM_ALLOC_PROFILING unset → direct calls). GFP_ATOMIC = 2080 (bindgen).
  Two call forms used: with GFP_ATOMIC (schedule_node_domain) and
  without (dev_nocall — default_gfp → GFP_KERNEL).
- list machinery: banked exact incl. WRITE_ONCE volatility.
- wait_event(async_done, lowest_in_progress(domain) >= cookie): banked
  batch-0200 composition (TASK_UNINTERRUPTIBLE constant-folding).
- INIT_WORK: LOCKDEP unset → __init_work(_work,0) + data =
  ATOMIC_LONG_INIT(WORK_STRUCT_NO_POOL) + INIT_LIST_HEAD + func.
  WORK_STRUCT_NO_POOL = WORK_OFFQ_POOL_NONE << WORK_OFFQ_POOL_SHIFT —
  resolve these two constants during transcription (small remaining bit).
  __init_work: LOCKDEP-off is empty/zero or trivial — verify exact body.
  work_struct layout IN BINDINGS: data(atomic_long)/entry/func — no
  lockdep_map in this config.
- queue_work_node, workqueue_set_min_active, alloc_workqueue_noprof:
  real exported symbols. alloc_workqueue = alloc_hooks(...) → direct
  alloc_workqueue_noprof(fmt,flags,max_active,...) — C-VARIADIC extern;
  called as alloc_workqueue("async", WQ_UNBOUND, 0) — resolve how the
  variadic fmt args pass with zero varargs (plain call).
- WQ_UNBOUND = 1<<1 = 2; WQ_MAX_ACTIVE = 2048; WQ_DFL_ACTIVE = 1024.
- BUG_ON: zero code (banked).
- current_wq_worker composition: in_task() && (current->flags &
  PF_WQ_WORKER) ? kthread_data(current) : NULL.
  in_task (non-RT) = !(preempt_count() & (NMI|HARDIRQ|SOFTIRQ_OFFSET)) —
  banked preempt-count composition (vsprintf/irq_work forms).
  PF_WQ_WORKER = 32 (bindgen). kthread_data: REAL EXPORTED symbol.
  struct worker is internal — manual offset: union{entry(16)/hentry}
  at 0, current_work at 16, current_func at 24 (verify alignment:
  pointers 8-aligned, union is 16 bytes list_head).
  current_is_async: worker && worker->current_func == async_run_entry_fn —
  fn-pointer comparison as bits.
- dev_to_node = dev->numa_node — device struct field: verify bindgen
  device layout; if opaque/truncated, resolve offset from upstream
  device.h line 783 with manual reconstruction or byte arithmetic.
- async_domain bitfield: unsigned registered:1 — x86 LE bitfield bit 0
  of the u32 at offset 16; read-only in this file.
- container_of(work, async_entry, work): standard byte arithmetic;
  async_entry layout manual reconstruction: domain_list(16)/global_list(16)/
  work(work_struct: atomic_long 8 + list 16 + fn 8 = 32)/cookie(8)/func(8)/
  data(8)/domain(8) — 16+16+32+8+8+8+8 = 96 bytes total, verify alignment.

## Remaining micro-resolutions during transcription
1. WORK_OFFQ_POOL_NONE/WORK_OFFQ_POOL_SHIFT values (workqueue.h enum).
2. __init_work exact LOCKDEP-off body.
3. device numa_node bindgen presence/offset.
4. Variadic alloc_workqueue_noprof Rust extern declaration form.

## Batch plan
Solo batch. Wire as kernel/async_rust.rs, object kernel/async_rust.o.
Validate compile zero-warning/build/boot 1231-0/closure byte-exact.
Object-level comparison available: upstream kernel/async.o for symbol
inventory and static-data shapes.
