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

## Batch 0212 closure segment — object-verified resolutions (pristine clang-23 ground truth)

Pristine object compiled with exact build flags; disassembly adjudicated
every open composition question before transcription:

1. **ktime_get survival — exactly 2 calls object-wide** (one per function).
   `calltime/starttime = ktime_get()` are real surviving statements; the
   microseconds_since expressions inside dead pr_debug are eliminated as
   UNREACHABLE code (no_printk's argument context), taking even the
   non-pure nested ktime_get with them. Transcription mirrors with
   `if false {}` unreachable contexts — verified final count exactly 2.
   (First draft with reachable dead expressions emitted 4 — caught and
   corrected pre-deletion.)

2. **DEBUG_LIST=y valid-checks are LIVE**: `__list_add_valid_or_report` /
   `__list_del_entry_valid_or_report` conditional guards on every list
   insertion/deletion — real calls in the pristine object, exact ordering
   transcribed. NOTE: this is a systematic audit consideration — other
   artifacts consuming list_add/list_del must carry these guards;
   spot-check queued.

3. **`__list_del` exact ordering**: `next->prev = prev` (plain) THEN
   `WRITE_ONCE(prev->next, next)` — first draft had them reversed; caught
   against the upstream header pre-compile.

4. **`__init_work` zero-code**: LOCKDEP-off empty header inline — pristine
   reloc inventory contains NO __init_work reference despite the exported
   symbol existing. INIT_WORK = data/entry/func assignments only.

5. **kzalloc constant-size fast path** inlines the kmem_buckets chain
   (`kmalloc_caches` + `__kmalloc_cache_noprof` relocs) — composition-exact
   C shim rust/helpers/async.c compiles the literal upstream expression
   with a mirror-layout struct (96 bytes, offsets 0/16/32/64/72/80/88
   object-verified).

6. **Unconditional indirect func call** — pristine `callq *0x28(%r14)`
   with no NULL test; if-let forms are object-level wrong here. Transmute
   form transcribed.

7. **wake_up = `__wake_up(wq, TASK_NORMAL=3, 1, NULL)`** — immediates
   object-verified; prepare_to_wait_event state is c_int (`movl $0x2`).

8. **File-statics are local-binding**: first draft's `#[no_mangle]`
   emitted globals — corrected; final object has local `d`/`b` symbols
   exactly as pristine.

9. **Section convergence verified**: `.data` exactly 0x48 bytes in both
   objects with 6 self-referential list-head relocations in identical
   structural arrangement; `.bss` exactly 0x10 in both; `.export_symbol`
   hex dumps byte-identical including GPL license strings.

10. **SYS-EXPORT-GPL systematic find**: upstream uses EXPORT_SYMBOL_GPL
    but prior artifacts emitted plain exports — divergence class logged
    in REMAINING_ISSUES.md with program-wide sweep queued; async.c uses
    export_c_symbol_gpl! correctly (object-verified).

11. `newcookie = entry->cookie = next_cookie++` chained assignment
    transcribed with exact value flow; sync-fallback ordering exact
    (kfree BEFORE cookie allocation inside the lock).

12. alloc_workqueue_noprof direct call (alloc_hooks collapse) —
    `.rodata.str1.1` "async" string present in both objects.
