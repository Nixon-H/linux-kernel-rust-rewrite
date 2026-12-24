# Batch 0180 design scaffold — lib/test_rhashtable.c (890 lines)

## Target and value

Upstream `lib/test_rhashtable.c` — concurrency-adjacent validation of the
MIGRATED `lib/rhashtable.c` (rhashtable_rust.o already linked). Priority
per candidate-survey-0175plus.md item 3. Validates insert/lookup/remove/
expand/shrink/duplicates/walk-iteration against the migration under
10-thread concurrency.

Config state: `CONFIG_TEST_RHASHTABLE=y` already live; upstream wiring
`obj-$(CONFIG_TEST_RHASHTABLE) += test_rhashtable.o` at lib/Makefile:88.
The C test currently RUNS in the validation kernel (boot log shows
"test 3125 random rhlist add/delete operations / Started 10 threads,
0 failed") — direct before/after comparison possible.

## Test shape (NOT KUnit — module init/exit style)

Harness pattern: per test_xarray/test_bitmap — `__init test_rht_init` /
`__exit test_rht_exit` become the established Rust module-init harness.
Module params become compile-time constants (built-in =y): entries=50000
(parm_entries), runs=4, tcount=10, size=8, max_size=0, shrinking=false,
enomem_retry=false.

Structure:
- test_rhashtable() — single-threaded insert/lookup/remove with expand/
  shrink stats (runs × entries loop)
- test_rhltable() — rhltable API incl duplicates + print_ht walk
- test_insert_dup(s) — duplicate insertion matrix (2/3 x nulls/non)
- threadfunc × tcount — concurrent insert/lookup/remove with
  insert_retry ENOMEM handling
- test_rhashtable_max — max_size enforcement
- test_rhashtable_next_key — next-key iteration
- thread_data/test_obj/test_obj_rhl structs

## Export surface verified — migration complete

Upstream exports exactly match migration exports (17 GPL exports incl
__rhashtable_init_noprof, __rhltable_init_noprof, insert_slow, walk
machinery, destroy, next_key, bucket helpers). Public API is upstream
`static __always_inline` header machinery — transcribe per established
inline-composition pattern:
- rhashtable_lookup_fast = rcu_read_lock + rhashtable_lookup +
  rcu_read_unlock (rhashtable.h:703)
- rhashtable_insert_fast = __rhashtable_insert_fast composition (:880)
- rhashtable_remove_fast, rhltable_insert/lookup/remove compositions
- rhashtable_init/rhltable_init = __*_noprof + alloc-hooks adaptation
  (profiling behavior-neutral, documented precedent)
RCU helpers exist: rust_helper_rcu_read_lock/unlock.

## Binding inventory

RESOLVED:
- kthread_create_on_node EXPORT_SYMBOL; kthread_should_stop EXPORT_SYMBOL;
  kthread_stop EXPORT_SYMBOL (verify exact export name)
- kthread_run = macro: kthread_create(...) + wake_up_process — composition
- kthread_create itself is a macro over kthread_create_on_node —
  extract exact arg composition (node=-1/NUMA_NO_NODE)
- wake_up_process: present in bindings_generated (5 hits)
- wake_up/wake_up_all: EXPORT_SYMBOL upstream — extern-declare
  (__wake_up is the real symbol — wake_up is a macro: __wake_up(x,1,1,NULL))
- atomic_t ops: migration uses atomics — check helpers for
  atomic_dec_and_test/atomic_read/atomic_set/atomic_dec
- cond_resched/schedule/set_current_state: scheduler — check bindings;
  TASK_INTERRUPTIBLE constant; set_current_state is inline composition

RISK / DEEP MACHINERY:
- wait_event_interruptible — multi-layer macro expansion
  (___wait_event: wait_queue_entry init + prepare_to_wait_event loop +
  finish_wait). prepare_to_wait_event/finish_wait are EXPORT_SYMBOL
  upstream; autoremove_wake_function default waker; WQ_FLAG_EXCLUSIVE.
  Transcribe the macro expansion exactly per upstream wait.h.
- DECLARE_WAIT_QUEUE_HEAD — static initializer; transcribe as runtime
  init_waitqueue_head composition (init_waitqueue_head is inline over
  __init_waitqueue_head EXPORT) — document initializer-vs-runtime
  adaptation.
- rhashtable_params struct: bindgen layout check needed; hashfn/cmpfn
  are extern "C" callback fn pointers — Rust fns with C ABI.
- my_hashfn = jhash composition (jhash exported? check — rhashtable
  migration has rhashtable_jhash internal); my_cmpfn uses
  rhashtable_compare_arg struct.
- insert_retry ENOMEM-retry semantics: uses gfpflags/retry loop.
- print_ht uses rhashtable_walk machinery incl. iter — walk_enter/exit
  state machine care.
- RCU-head free semantics: test objects freed after remove — check
  upstream test memory management (kfree after remove or at exit).

## Execution order

1. Foundation: structs, params tables, hashfn/cmpfn callbacks, atomic
   helpers, wait-queue init + wait_event_interruptible machinery,
   kthread composition layer — compile-smoke early.
2. Single-threaded paths: test_rhashtable + test_insert_dup family.
3. rhltable paths incl print_ht walk.
4. Concurrency: threadfunc + kthread harness + startup synchronization.
5. test_rhashtable_next_key + max.
6. Harness + validation: boot-log comparison against the C baseline
   output already present in validation logs.

## Inline-machinery extraction complete (session 2 additions)

Verbatim reference banked at `evidence/batch-0180-inline-reference.c`
(1097 lines — the full upstream inline region). Key transcription notes:

### Lookup chain (deepest surface)
- `rhashtable_lookup_fast` = rcu_read_lock + rhashtable_lookup + unlock
- `rhashtable_lookup` = `__rhashtable_lookup(ht,key,params,RHT_LOOKUP_NORMAL)`
  + `rht_obj` = `(char*)he - ht->p.head_offset`
- `__rhashtable_lookup`: restart-loop walking `tbl` then `tbl->future_tbl`
  (expansion/shrinking chase) with `smp_rmb()` barrier between;
  per-bucket chain walk `rht_for_each_rcu_from`; compare dispatch
  `params.obj_cmpfn ? obj_cmpfn(&arg, rht_obj) : rhashtable_compare(&arg, rht_obj)`
  — rhashtable_compare itself is header-inline memcmp composition (needs
  memcmp binding — kernel memcmp exported/bound)
- loop-termination subtlety: `while (he != RHT_NULLS_MARKER(bkt))` —
  object-moved retry semantics; RHT_NULLS_MARKER(bkt) encodes the bucket
  pointer as a nulls marker — extract exact form from reference (grep
  RHT_NULLS_MARKER — it's in rhashtable-types region or rhashtable.c)
- nulls test: `rht_is_a_nulls(ptr) = ((unsigned long)ptr & 1)`
- `__rht_ptr_rcu(bkt, freq)` = `__rht_ptr(rcu_dereference_all(*bkt), bkt, freq)`
  — freq-conditional (RHT_LOOKUP_NORMAL vs LIKELY) nulls decoding
- `rht_bucket(tbl, hash)` = nested-bucket dispatch (`tbl->nest` unlikely)
  calling EXPORTED `rht_bucket_nested` — migration has it
- `rht_key_hashfn` = `rht_key_get_hash(ht, key, params, tbl->hash_rnd)` then
  `rht_bucket_index(tbl, hash)` — get_hash dispatches params.key_len==0 ?
  obj_hashfn : key hashfn w/ jhash composition — extract exact from reference
- rcu_dereference_all_check / rcu_dereference_all / rcu_dereference:
  on non-debug non-preempt builds these reduce to volatile/dependency-
  ordered loads — the rust-helper RCU layer or plain volatile reads;
  check how the migration itself implements dereferences in rhashtable_rust.rs
  and FOLLOW THE MIGRATION'S OWN PATTERN (it walks the same structures!)
- lockdep_rht_bucket_is_held exported by migration — the check composition
  is lockdep-only; on this config likely compile-time false — verify

### KEY INSIGHT — mirror the migration
`lib/rhashtable_rust.rs` internally implements insert/rehash/walk against
the SAME bucket-table layout with the SAME dereference needs. Before
transcribing any dereference/nulls/bucket primitive, read how the
migration does it and replicate its exact accessor pattern — consistency
with the migrated implementation is both easier and more correct than
re-deriving from C semantics.

### Insert/remove chains
- `rhashtable_insert_fast` = `__rhashtable_insert_fast(ht, NULL, obj, params, false)`
  — the internal is header-inline: takes mutex? No — lockless try_insert
  loop with rhashtable_try_insert (migration-internal! not exported) —
  CHECK: upstream try_insert is static-in-c or inline? If static-in-c,
  the migration's rhashtable_try_insert is static-in-rust and the header
  inline CANNOT be transcribed directly — this is the critical composition
  question. Resolve first: grep upstream rhashtable.c for try_insert export
  status. If unexported, the test must compose differently — possibly the
  migration needs extension (extend-the-translation mandate) to export the
  needed layer, exactly as upstream's header/c compilation does.
- `rhashtable_remove_fast` similar chain through `__rhashtable_remove_fast`.

### Binding resolutions confirmed
- atomics: direct bindgen fns + rust_helper variants both exist
- jhash: NOT bound — extern-declare (non-static upstream lib/jhash.c,
  links built-in)
- __might_resched/_cond_resched: extern-declare (non-static, built-in links)
- init_wait_entry/prepare_to_wait_event/finish_wait/schedule/__wake_up:
  all non-static upstream — extern or direct bindings
- init_waitqueue_head: upstream inline over __init_waitqueue_head (exported)
- kthread_create = macro over kthread_create_on_node (exact args: extract)
- TASK_INTERRUPTIBLE constant: extract value from sched.h (bit mask)
- WQ_FLAG_EXCLUSIVE, wait_queue_entry init flags: extract constants

### Remaining extraction needed next session
1. insert/remove inline chains from the reference file
2. test struct layouts (test_obj etc are test-local, simple)
3. rhashtable_params exact constant tables in the test (test_rht_params)
4. walk/iter machinery usage in print_ht
5. module-init harness pattern copy from test_xarray artifact

## Foundation status (session 2 close)

`evidence/batch-0180-foundation-draft.rs` — 247 lines, COMPILE-VALIDATED
zero-error zero-warning (smoke wiring reverted; tree Makefile restored
byte-exact ecd0b3cd...). Contents: externs, constants, test structs
(layout-corrected: test_obj_val is {id,tid} NOT {tid,id}; test_obj_rhl
member is list_node; thread_data field order entries/id/task/objs),
genuine atomic-RMW compositions (core::sync::atomic — obligatory for the
concurrent startup_count), wait_event_interruptible full macro expansion,
kthread_run composition (pre-formatted name + "%s" varargs adaptation),
cond_resched composition.

KEY LINK FACT: jhash has NO exported/global symbol in 7.3.7 — it is
header-inline only (vmlinux shows local 't' clones). Transcribe jhash as
Rust inline arithmetic (reference: upstream jhash.h, 176 lines) and pass
it as an extern "C" fn pointer in params. DO NOT extern-declare jhash.

OPEN ITEMS for next session (in order):
1. ~~wait_event finish_wait flow~~ RESOLVED: upstream `goto __out` jumps
   PAST finish_wait — interrupt path skips it (autoremove-on-wake already
   dequeued the entry). Foundation corrected accordingly.
2. ~~jhash inline~~ DONE — exact transcription in the foundation draft,
   compile-validated. wrapping arithmetic, rotate_left for rol32,
   fallthrough tail as cumulative descending-case adds. NOTE: jhash
   correctness is NOT independently validated by the rhashtable test
   (hash self-consistency suffices for table operation) — fidelity rests
   on the mechanical transcription alone; consider adding one reference
   vector to the test harness if cheap.
3. Transcribe the rhashtable public-API inline layer — mirror the
   migration's own dereference/bucket-walk patterns (rhashtable_rust.rs)
   rather than re-deriving. The insert chain needs rht_lock bit-spinlock
   machinery — extract from reference file before writing.
4. Test bodies in upstream order; threadfunc last.
5. Harness: module-init style per test_xarray_rust.rs pattern + boot-log
   comparison validation (C baseline output exists in prior boot logs:
   "test 3125 random rhlist add/delete operations / Started 10 threads").

## Inline-layer concrete guidance (session 2 final extraction)

The migration exposes a COMPLETE rust_helper accessor layer for every
RCU-dereference flavor (rhashtable_rust.rs lines 66-112):
- rust_helper_rht_rcu_dereference / _raw / _protected / _all (slot-based)
- rust_helper_rht_dereference / _rcu (slot + ht, lockdep-checked flavors)
- rust_helper_rht_dereference_bucket / _rcu (slot + tbl + hash)
- rust_helper_rht_rcu_dereference_protected_lockdep

The test's inline-layer transcription composes over these helpers directly
— NO re-derivation of dereference semantics needed. Pattern reference:
rhashtable_rust.rs line 211 (`rht_ptr_rcu` composition) and line 518
(`tbl_future` composition) show the exact usage idiom. Remaining
transcription work for the public-API layer is mechanical composition:
rht_key_hashfn/rht_bucket/rht_obj arithmetic + the chain-walk loops +
bit-lock machinery (rht_lock — extract bit-spinlock helpers the migration
uses for its rehash engine, same primitives).

The insert/remove chains additionally need: elasticity accounting
(RHT_ELASTICITY constant — extract value), rht_bucket_insert composition,
nulls-marker encode/decode (RHT_NULLS_MARKER — extract exact encoding
from reference), RCU_INIT_POINTER assignments (plain volatile stores per
migration precedent).

## Inline-layer progress (session 3)

`evidence/batch-0180-inline-layer-draft.rs` — 260 lines appended-section
draft, COMPILE-VALIDATED zero-error in combination with the foundation.
Completed: nulls/lock-bit encoding, rht_ptr family, rht_obj/bucket_index/
bucket/bucket_insert (opaque bucket_table handled via the migration's
rust_helper_rht_tbl_bucket_addr idiom — NEVER sizeof arithmetic on opaque
types), key/head hashfn compositions with constant-folding documented,
rhashtable_compare inline, the full lookup chain (__rhashtable_lookup with
correct raw/decoded pointer discipline, disturbed-chain retry, future_tbl
chase) + rhashtable_lookup + lookup_fast.

KEY pointer-discipline note for the remaining chains: initial chain entry
decodes through __rht_ptr_rcu (NULL→nulls marker); iteration advances RAW
(rcu_dereference_all of pos->next, no re-decode); termination is bit-0
test on the raw pointer; post-walk terminal must equal RHT_NULLS_MARKER(bkt)
or the chain was disturbed and the walk retries (upstream do/while).

REMAINING (next session, in order):
1. insert chain: __rhashtable_insert_fast — elasticity accounting, the
   duplicate-detection chain walk, rhlist splice logic, growth triggers
   (rht_grow_above_max/100/75 extracted verbatim in scaffold), the
   rht_assign_unlock fused publish (helper exists), irq_work_queue on
   75% growth, slow-path escape to exported rhashtable_insert_slow.
   Upstream verbatim in the reference file lines ~756-864.
2. remove chain: __rhashtable_remove_fast — similar lock/walk/unlink
   structure with shrink triggers; extract from reference before writing.
3. rhashtable_init/rhltable_init compositions over __*_noprof exports.
4. rhltable_lookup/insert/remove wrappers (list-node variants).
5. Test bodies in upstream order; threadfunc last; harness + validation.

## Inline-layer complete (session 3 continued)

`evidence/batch-0180-inline-layer-draft.rs` now 585+ lines, compile-validated
zero-error: complete lookup + insert + remove chains. Key fidelity notes
banked:
- insert walk iteration: RAW advance (no re-decode) matching upstream
  rht_for_each_from exactly
- insert_fast key=NULL means duplicate-compare never runs for plain inserts
  (upstream semantics — duplicates insert freely; compare only for keyed
  rhltable inserts)
- remove chain err-state machine: -ENOENT initial, 1=removed-needs-decrement,
  0=done; rhlist sub-scan is do-while (runs at least once); rht_bucket_var
  uses non-allocating __rht_bucket_nested (migration export, NOT in bindgen —
  extern-declare)
- public wrapper exact: IS_ERR→PTR_ERR, NULL→0, collision→-EEXIST

REMAINING (next session):
1. rhashtable_init/rhltable_init compositions over __*_noprof (alloc-hooks
   adaptation documented); rhashtable_destroy is migration-exported
2. rhltable_lookup/insert/remove wrappers (rhashtable_insert_key_fast etc —
   keyed variants; extract exact upstream before writing)
3. walk/iter usage for print_ht — rhashtable_walk_enter/exit/start/stop/next
   are migration-exported; usage pattern from upstream test
4. Test bodies in upstream order; threadfunc last
5. Harness + validation

## Defect class: C usual-arithmetic-conversion sign mixing (NEW — banked)

Caught by boot validation 0180: `rht_grow_above_max` upstream compares
`atomic_read(&ht->nelems) >= ht->max_elems` — int vs unsigned int, so C
converts BOTH to unsigned. max_elems defaults to 1u<<31 (0x80000000).
Transcribing as signed i32 comparison makes max_elems negative →
`0 >= negative` always true → every fast-path insert fails -E2BIG at
element 0. Slow path unaffected (no grow_above_max check), which made
the signature distinctive: fast-only failure, first element.

Rule: ANY C comparison mixing signed/unsigned operands must be
transcribed with the C conversion applied explicitly — when either
operand is unsigned, compare in the unsigned type. Audit pattern:
`atomic_read(...) [<>]= expr as i32` is a red flag whenever expr can
exceed i32::MAX or the other operand is unsigned in C.

Also fixed same-class comparisons in grow_above_100/75/shrink_below_30
for exactness (small-positive values made them behaviorally benign).
