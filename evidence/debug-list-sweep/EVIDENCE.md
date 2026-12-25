# Batch 0213 continuation surface — SYS-DEBUG-LIST refinement sweep

## Objective
Delta-patch exact DEBUG_LIST valid-check guards (and verify poison/volatility
semantics) into every artifact transcribing checked list primitives, using
the batch-0211 series-consistent mechanism with object-level verification
against pristine objects. Origin: batch-0212 systematic audit find
(REMAINING_ISSUES SYS-DEBUG-LIST).

## Upstream primitive ground truth (include/linux/list.h, verified)

CHECKED primitives (carry valid-check guards with CONFIG_DEBUG_LIST=y):
- `__list_add(new, prev, next)`: `if (!__list_add_valid_or_report(new, prev, next)) return;`
  then EXACT ordering: `next->prev = new;` `new->next = next;` `new->prev = prev;`
  `WRITE_ONCE(prev->next, new);`
  Consumers: list_add (prev=head,next=head->next), list_add_tail
  (prev=head->prev,next=head), list_move/list_move_tail (both ends).
- `__list_del_entry(entry)`: `if (!__list_del_entry_valid_or_report(entry)) return;`
  then `__list_del`: `next->prev = prev;` (plain) THEN `WRITE_ONCE(prev->next, next);`
  Consumers: list_del, list_del_init, list_move, list_move_tail.

COMPOUND exact compositions:
- `list_del(entry)` = `__list_del_entry(entry)` THEN poison writes:
  `entry->next = LIST_POISON1; entry->prev = LIST_POISON2;` — poisons are
  UNCONDITIONAL (not ifdef'd). LIST_POISON1 = 0xdead000000000100,
  LIST_POISON2 = 0xdead000000000122 (CONFIG_ILLEGAL_POINTER_VALUE=
  0xdead000000000000 + 0x100/0x122). NOTE: artifacts missing poison writes
  are a SECOND divergence dimension — check every list_del consumer.
  list_del_init does NOT poison (reinitializes instead).
- `list_move` = `__list_del_entry` + `list_add` (no poison — internal op).
- `list_move_tail` = `__list_del_entry` + `list_add_tail`.
- `list_replace(old,new)`: direct surgery, NO valid checks, plain stores in
  7.3.7 exact ordering: `new->next = old->next; new->next->prev = new;
  new->prev = old->prev; new->prev->next = new;`
- list_splice family / llist / hlist / list_del_init_careful: NO checks.

## Per-file primitive inventory (grep-scoped, needs per-site confirmation)
- kernel/irq/resend.c.rs: list_del x4, list_del_init x4 — CHECKED + poison audit
- kernel/irq_work.c.rs: list_add x3 — verify actual usage sites (may be llist-only naming collision)
- mm/mmzone.c.rs: list_del x3 — CHECKED + poison audit
- lib/lwq.c.rs: no direct hits — verify abstraction naming
- lib/klist.c.rs: list_add x5, list_add_tail x13, list_del x15 — large, CHECKED + poison audit
- lib/parman.c.rs: list_add_tail x4, list_del x5, list_move x3, list_move_tail x3,
  list_replace x3 — mixed; list_replace unchecked but ordering-exact
- lib/plist.c.rs: list_add x8, list_add_tail x6, list_del x5, list_del_init x3 —
  hand-rolled through List abstraction (set_next/set_prev); store ORDERING
  diverges from upstream __list_add — needs rewrite not just guards;
  WRITE_ONCE volatility of final store must be verified in set_next/set_prev
- lib/percpu_counter.c.rs: list_add x1, list_del x1 — CHECKED + poison audit
- lib/test_xarray.c.rs, lib/tests/hashtable_test.c.rs — test files, verify usage
- ALSO: full corpus re-grep needed beyond the spot-check list (hlist consumers,
  xarray, sched artifacts) — the inventory above is the known-starting set

## Execution plan (per file, mechanical once started)
1. Read the artifact's list-op implementations; compare against the exact
   compositions above (guards, ordering, volatility, poison writes).
2. Compile the pristine C object with exact build flags (technique in
   batch-0212 evidence: extract .cmd file, retarget paths, LLVM env).
3. Object-verify the upstream check/poison presence per operation.
4. Delta-patch the artifact — batch-0211 series-consistent mechanism:
   single refinement patch in kernel-integration series + manifest hash
   refresh. Correct form: replicate async.c.rs's list_add_raw/list_del_init
   shapes (batch 0212, object-verified).
5. Revalidate per the batch-0211 discipline: compile zero-warning affected
   objects → build → boot 1231/0 → closure verify → audit.
6. Batch completion requires EVERY identified file resolved or explicitly
   adjudicated (e.g. llist-only files documented as not-applicable).

## Reference implementation
kernel-rust/kernel/async.c.rs list_add_raw/list_del_init/list_del_raw —
object-verified exact in batch 0212. Extern symbols:
__list_add_valid_or_report(new, prev, next) -> bool;
__list_del_entry_valid_or_report(entry) -> bool — both already migrated
in lib/list_debug.c.rs.
