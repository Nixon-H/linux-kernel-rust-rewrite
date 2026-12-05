# Audit: strict 1:1 Rust migration of `lib/parman.c`

Static, evidence-bounded comparison only. No build or run was
performed by this audit. Integration facts taken as given:
`parman_kzalloc_obj`/`parman_warn_on` wrap `kzalloc(size,GFP_KERNEL)`/
`WARN_ON`; `CONFIG_PARMAN=y`, `CONFIG_TEST_PARMAN=y`, built-in object
compiles warning-free; no runtime validation claimed. Bindings layouts
for `parman_ops/parman_prio/parman_item/list_head` are assumed generated
from the C header.

Classification: **BLOCKER** = valid-input observable state/ABI differs;
**MAJOR** = exact-semantics/UB risk, main indices may still work;
**MINOR** = metadata/diagnostic/build-config divergence;
**NON-ISSUE** = checked, no concrete valid-input defect (invalid-input
divergences noted there).

## BLOCKER

### B1. `list_replace` does not poison the old node — proven

Upstream `list_replace(old,new)` is `__list_replace(old,new)` plus
`old->next=LIST_POISON1; old->prev=LIST_POISON2`.
Candidate `list_replace` implements only `__list_replace`.

Used in `parman_prio_item_remove` (non-last case):
`list_del(last); list_replace(item,last)`.
After a valid `parman_item_remove`, upstream `item->list` is poisoned;
candidate leaves stale neighbour pointers. Array indices/order are
unaffected, but exact list-node state after a valid operation differs,
use-after-remove detection is lost, and it is inconsistent with the
candidate's own `list_del` path. This is the only concrete
valid-input list-state defect found in the lsort core.

## MAJOR

### M1. Poison delta selection is unproven and silently falls back to 0 — uncertain, potentially BLOCKER on affected archs

Candidate:
```rust
#[cfg(CONFIG_ILLEGAL_POINTER_VALUE = "0xdead000000000000")]
const POISON_POINTER_DELTA: usize = 0xdead000000000000;
#[cfg(CONFIG_ILLEGAL_POINTER_VALUE = "0x5deadbeef0000000")]
const POISON_POINTER_DELTA: usize = 0x5deadbeef0000000;
#[cfg(not(any(...)))] const POISON_POINTER_DELTA: usize = 0;
```
Upstream `POISON_POINTER_DELTA` is exactly
`CONFIG_ILLEGAL_POINTER_VALUE` if defined, else 0, for any arch value.

No evidence is given that kernel `rustc_cfg` for a *string* config
produces exactly those two string literals (tristate `"y"` handling
does not prove string handling), that only those two values occur, or
that the integration build exercised a non-zero case — it compiles
identically with fallback 0. On a 64-bit arch with non-zero delta, a
mismatch stores `0x100/0x122` instead of `delta+0x100/0x122` in every
`list_del`ed node. Literals also assume 64-bit `usize`.
Mark: **uncertain** from given facts, but code concretely masks any
mismatch/other value as 0.

### M2. `parman_lsort_new_index_find`: `container_of(head)` reference — UB risk on a valid path

Upstream `list_for_each_entry_from_reverse(prio,head,list)` starts at
`prio` itself, walks `prev`, and tests `&pos->list != head` by address
only. Candidate logic (used-check, `last_index+1`, else `prev`, else 0)
is otherwise correct.

Candidate instead keeps a `*mut parman_prio`, steps with
`prio_from_list((*p).list.prev)`, and at loop top forms
`&mut (*p).list`. When no prio at/before the target is used — e.g.
first insertion into the lowest prio, a normal valid case — `p`
becomes `container_of(head)`, a fictitious `parman_prio` overlapping
`struct Parman`, and a `&mut` to its `list` field is formed.
C only compares the address. Candidate's other loops correctly avoid
this by iterating on `list_head*` and checking `pos != head` before
`container_of`. Current layout (`prio_list` offset 40 > `list` offset
16 on 64-bit) makes the arithmetic land in-allocation and compiled
code will very likely work, but soundness relies on that layout
coincidence/provenance. **MAJOR, uncertain UB**, not a proven
wrong-index bug.

## MINOR

### m1. Module authors / copyright metadata differ — proven
Upstream: `MODULE_AUTHOR("Jiri Pirko <jiri@mellanox.com>")`, full
Mellanox/Jiri copyright + BSD text.
Candidate `module!`: authors `["Jiri Pirko","Linux kernel
contributors","Linux Rust migration contributors"]` (email dropped,
invented contributors added); file header is SPDX-only with no
copyright lines retained. SPDX identifier itself,
`BSD-3-Clause OR GPL-2.0`, and `license:"Dual BSD/GPL"`,
`description:"Priority-based array manager"`, `name:"parman"` match
upstream. Authors/copyright are exact-metadata defects, no functional
effect.

### m2. Extra no-op module init — uncertain
Upstream built-in `parman.o` has no init function/initcall.
Candidate adds `module!{type:ParmanImpl}` + `Module::init -> Ok`.
For `CONFIG_PARMAN=y` this at best adds a no-op initcall/modinfo
artefact absent upstream. Compile fact does not prove link/run
behaviour. **MINOR/uncertain.**

### m3. `WARN_ON` diagnostic location — proven from helper facts
`parman_destroy`/`parman_prio_fini` condition and evaluation count
match, but via C helpers wrapping `WARN_ON`, so `__FILE__/__LINE__`
and splat function are the helper's, not `parman.c`'s. Same class of
issue for allocation-failure traces via `parman_kzalloc_obj`.
**MINOR diagnostic only.**

### m4. KUnit gating/coverage — assertions correct, inclusion unproven
Manual trace: test priorities (prio2=10 before prio1=20), insertions,
`shift_down` first-item rotation, removal `shift_up` rotation, and
all asserted indices (`i3@0,i4@1,i2@2,i0@3,i1@4`, then
`i4@0,i1@1,i2@2,i0@3`) are **correct**. No concrete wrong assertion
found.

Defects are build/coverage: module gated only by
`#[cfg(CONFIG_KUNIT="y")]` (not `CONFIG_TEST_PARMAN`, excludes
`=m`); integration facts do not state `CONFIG_KUNIT=y`, so the
warning-free compile may not have type-checked the test at all
(`mem::zeroed`, `parman_ops` literal, `test_resize/test_move` casts).
Test never exercises enlarge, resize failure, shrink-resize,
poisoning, `limit_count`, or the test-bed `slots/move` contract.
**MINOR** (evidence/coverage), not a wrong-assertion defect.

## NON-ISSUE — explicitly checked, no concrete valid-input defect

- **Enlarge/shrink:** `wrapping_add/sub` matches C `unsigned long`
  wrap; `limit_count` updated only on resize success; error returned
  unchanged; shrink guard `new_count < base_count` and caller ignoring
  shrink return match; `count+1 > limit` and
  `limit-count >= resize_step` match.
- **Rotation:** `shift_down` (first item to `last+1`, `list_move_tail`),
  `shift_up` (last item to `first-1`, `list_move`), and
  `prio_item_remove` move→del→replace→index order match upstream
  (except B1 poison). `new_index` computed before reverse shifts in
  `lsort_item_add`; `continue` loop in `lsort_item_remove` correct.
- **Iteration macros:** `list_for_each` in `prio_init` (stable for
  equal priorities, `>` break, `list_add_tail(new,pos)`),
  `list_for_each_entry_reverse`, `list_for_each_entry_continue`,
  `list_first/last_entry` expansions correct (except M2 form).
- **Other list ops:** `INIT_LIST_HEAD`, `list_empty`, `__list_add`,
  `list_add_tail`, `__list_del` core, `list_del` poisoning,
  `list_move[_tail]` (no poison, correct) match for valid inputs.
  Missing `READ_ONCE/WRITE_ONCE` and `CONFIG_DEBUG_LIST`
  `__list_del_entry_valid` checks are invalid-input/debug-only
  divergences; valid entries pass those checks.
- **Opaque layout:** `#[repr(C)] Parman{ops,priv,algo,count,
  limit_count,prio_list}` order/size/alignment match upstream C
  `struct parman` on LP64/ILP32; allocation size is
  `size_of::<Parman>()`, cast to/from opaque `bindings::parman`
  correct. `ParmanAlgoTable` `unsafe impl Sync` is sound: read-only
  static table of pointers to immutable statics.
- **Function-pointer ABI:** `ops->resize/move` are bindings
  `extern "C"` option pointers, called correctly. Internal
  `ParmanAlgo` uses Rust-ABI `unsafe fn` for both definition and
  call site and is never exposed to C; no observable ABI defect.
  `unwrap()` on null callbacks, array-index panic on out-of-range
  `ops->algo`, and `+=1/-=1` count overflow are invalid-input-only
  divergences (valid ops are non-null, `algo==LSORT`, count bounded
  by successful resize).
- **Allocation/exports:** null `kzalloc` → null return, zeroed
  `count`, init order in `parman_create` match. All six exported
  symbols present with correct C signatures via
  `#[export]`+`export_c_symbol!`; no extra exports.
- **Prio/item helpers:** `prio_used`, first/last item/index,
  `__parman_prio_move` (dropped unused `prio` param, internal only),
  dispatch in `parman_item_add/remove` match.

## Verdict

No concrete valid-input defect was found in lsort indices, move
order, enlarge/shrink arithmetic, prio insertion, allocation failure,
exports, or opaque layout. The migration is **not exact 1:1** until
at least B1 is fixed; M1/M2 must be resolved or proven sound for the
target arch/build, and m1–m4 corrected for metadata/build fidelity.