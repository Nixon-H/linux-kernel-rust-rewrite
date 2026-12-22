# Integration and ABI Audit: Rust Migration of `lib/percpu-refcount.c`

## 1. Export Surface
**Upstream GPL exports (9 functions):** `percpu_ref_init`, `percpu_ref_exit`, `percpu_ref_switch_to_atomic`, `percpu_ref_switch_to_atomic_sync`, `percpu_ref_switch_to_percpu`, `percpu_ref_kill_and_confirm`, `percpu_ref_resurrect`, `percpu_ref_reinit`, `percpu_ref_is_zero`.

**Rust artifact exports:** Exactly 9 functions via `kernel::export_c_symbol!`:
- `percpu_ref_init` – `pub unsafe extern "C" fn ... -> c_int`
- `percpu_ref_exit` – `pub unsafe extern "C" fn ...`
- `percpu_ref_switch_to_atomic` – `pub unsafe extern "C" fn ...`
- `percpu_ref_switch_to_atomic_sync` – `pub unsafe extern "C" fn ...`
- `percpu_ref_switch_to_percpu` – `pub unsafe extern "C" fn ...`
- `percpu_ref_kill_and_confirm` – `pub unsafe extern "C" fn ...`
- `percpu_ref_resurrect` – `pub unsafe extern "C" fn ...`
- `percpu_ref_reinit` – `pub unsafe extern "C" fn ...`
- `percpu_ref_is_zero` – `pub unsafe extern "C" fn ... -> bool`

**Defects:** None critical. The `-> bool` return on `percpu_ref_is_zero` maps representationally to C `_Bool`; no ABI mismatch in practice. No extra exports, no missing ones. **Verdict: Clean.**

---

## 2. C ABI Compatibility
**Parameter types & calling convention:** `extern "C"` is correct. Parameter types map as follows:
- `*mut bindings::percpu_ref` ↔ `struct percpu_ref *`
- `bindings::percpu_ref_func_t` ↔ `typedef void (percpu_ref_func_t)(struct percpu_ref *)`
- `u32` flags ↔ `unsigned int`
- `bindings::gfp_t` ↔ `gfp_t`

**Struct layout assumptions:** The Rust code directly fields `(*ref_).percpu_count_ptr` and `(*ref_).data`, and `(*data).count`, `(*data).release`, etc. This assumes `bindings::percpu_ref` and `bindings::percpu_ref_data` layouts match the upstream headers exactly.

**Critical defect – field naming mismatch:** 
- Rust `percpu_ref_init` sets `(*data).ref_ = ref_;` (line `(*data).ref_ = ref_;`).
- Upstream `struct percpu_ref_data` defines `struct percpu_ref *ref;` (not `ref_`).
- Rust `percpu_ref_exit` reads `let data = (*ref_).data;` and later `(*ref_).data = core::ptr::null_mut();` – the `data` member is correctly named, but the `ref_` assignment in init writes to a field that does not exist in the upstream bindgen struct. If `bindings` are generated from the upstream header, this will cause a compilation error (“field `ref_` not found”). If the field was manually renamed in the bindings, downstream code that expects `data->ref` (e.g., `percpu_ref_switch_to_atomic_rcu` accessing `(*data).release` via `data_from_rcu` offset math) may exhibit silent corruption.

*Reference:* Rust artifact `percpu_ref_init` body (`(*data).ref_ = ref_;`); upstream header `include/linux/percpu-refcount.h` `struct percpu_ref_data { ... struct percpu_ref *ref; };`.  
**Severity: Critical** – compilation failure or undiagnosed state corruption.

---

## 3. Primitive Helpers
The provided C helpers file (`__rust_helper` functions) covers all primitives the Rust artifact invokes via `bindings::`. Each is genuinely primitive (no refcount logic; exclusively `atomic_long_*`, `this_cpu_*`, `spin_lock_irq`, `wake_up_all`, `WARN_ONCE` with diagnostic strings, `call_rcu_hurry`, etc.).

**Missing helper:** `bindings::mem_dump_obj` is called in the Rust artifact’s `percpu_ref_switch_to_atomic_rcu` (line `bindings::mem_dump_obj(data.cast::<c_void>())`), reproducing the upstream `mem_dump_obj(data)` diagnostic. The C helpers file contains `rust_helper_pcpu_pr_err_underflow` but **no** `rust_helper_pcpu_mem_dump_obj`. If the Rust `bindings` module does not export `mem_dump_obj` (e.g., not bindgen-generated from the kernel header), this is a hard link failure.

*Reference:* Rust artifact `percpu_ref_switch_to_atomic_rcu` (`bindings::mem_dump_obj(data.cast::<c_void>())`); C helpers file lacks any `mem_dump_obj` declaration.  
**Severity: Medium** – may be covered if `bindings` provides it; otherwise link failure.

All other `bindings::` calls (30+ instances) map 1:1 to helpers present in the C file. No helper introduces refcount logic.

---

## 4. Static Storage Initialization
**Zero-init validity:** `PERCPU_REF_SWITCH_LOCK` and `PERCPU_REF_SWITCH_WAITQ` are zero-initialized under `#[cfg(not(any(CONFIG_DEBUG_SPINLOCK, CONFIG_PREEMPT_RT)))]`. This matches the kernel’s `SPIN_LOCK_UNLOCKED` / `DECLARE_WAIT_QUEUE_HEAD` semantics for configurations without debug/RT lockdep. The waitqueue head’s self-linking in `ensure_statics_init` (`(*head).next = head; (*head).prev = head`) is the exact runtime initialization that `DECLARE_WAIT_QUEUE_HEAD` performs, just deferred.

**Once-initialization race analysis:** `ensure_statics_init()` uses double-checked locking:
1. Volatile read of `WAITQ_INIT_DONE` (outside lock).
2. If false, acquire `percpu_ref_switch_lock`, recheck `WAITQ_INIT_DONE`, initialize head if needed, release lock.
This is correct for the defined call sequence: `percpu_ref_init` is the first function that triggers it, and the spinlock serializes concurrent initiations. The documentation (“initialization strictly happens-before any use”) is accurate for all paths that call `percpu_ref_init` first.

**Defect:** The static storage is *not* equivalent to upstream’s `DEFINE_SPINLOCK(percpu_ref_switch_lock)` / `DECLARE_WAIT_QUEUE_HEAD(percpu_ref_switch_waitq)`, which are compile-time constants. The Rust migration defers initialization to the first `percpu_ref_init` call. If `percpu_ref_init` is never invoked (contrary to the “defined call sequences” assumption), the waitqueue remains unusable. The audit accepts this as a documented migration constraint but notes the deviation.

*Reference:* Rust artifact `ensure_statics_init`; file header comment “1. `DECLARE_WAIT_QUEUE_HEAD` cannot be statically self-referential in Rust.”  
**Severity: Low** – design deviation, explicitly documented and validated for intended usage.

---

## 5. `bindgen` Struct Usage
**Bitfield access:** Rust uses `(*data).set_force_atomic(...)` and `(*data).set_allow_reinit(...)` rather than direct `data->force_atomic = ...`. These are bindgen-generated setter methods (or inline functions) that preserve the upstream `bool force_atomic:1; bool allow_reinit:1;` bitfield layout. No evidence of bitfield truncation or sign-error bugs in the provided snippets.

**`container_of`/`offset_of` math:** `data_from_rcu` computes `core::mem::offset_of!(bindings::percpu_ref_data, rcu)` and performs `(rcu as *mut u8).wrapping_sub(off).cast::<bindings::percpu_ref_data>()`. This is the exact Rust equivalent of the upstream `container_of(rcu, struct percpu_ref_data, rcu)`. If `bindings::percpu_ref_data` layout matches the upstream header (with `struct rcu_head rcu` as a member), the offset is correct.

**Critical defect – field naming impact on layout:** The `ref_` vs `ref` field mismatch (Section 2) directly corrupts `offset_of` and `container_of` results. If the bindgen struct has `ref_` (size/alignment possibly differing from upstream `ref`), the `rcu` member offset shifts, making `data_from_rcu` produce wrong pointers. The Rust `percpu_ref_call_confirm_rcu` and `percpu_ref_switch_to_atomic_rcu` functions rely on this container_of to retrieve `struct percpu_ref_data *` from an `struct rcu_head *`. A shifted offset would cause dereferences of arbitrary memory.

*Reference:* Rust artifact `data_from_rcu` (`offset_of!(bindings::percpu_ref_data, rcu)`); upstream header `struct percpu_ref_data { ... struct rcu_head rcu; ... };`. The `ref_`/`ref` naming difference (Section 2) is the root cause.  
**Severity: High** – struct layout corruption; could cause panics or silent data corruption in RCU callback paths.

---

## 6. Hidden Dependency on Original C Implementation
The Rust artifact contains **no** `#include` of C source files, no C fallback shims, and no module metadata (`module_init`, `MODULE_LICENSE`, etc.). All kernel interactions go through `bindings::` FFI. The separate C helpers file is standalone and not linked into the Rust crate (the audit assumes the Rust build system does not `extern "C"`-link it). The only “dependency” is the `bindings` crate, which is a standard bindgen-generated FFI boundary — not a hidden C implementation.

**Verdict: Zero hidden dependency on the original C implementation.** The Rust code is self-contained with respect to the percpu-refcount machinery.

---

## 7. KUnit Test Correctness
Four tests exist under `#[cfg(CONFIG_KUNIT = "y")] ... mod tests`.

### Test 1: `atomic_init_get_put_lifecycle`
- Initializes with `PERCPU_REF_INIT_ATOMIC` (count = 1 in atomic mode).
- Neutral `percpu_ref_get`/`percpu_ref_put` pair leaves `RELEASE_COUNT = 0`.
- Final `percpu_ref_put` fires release exactly once; `percpu_ref_is_zero` returns true.
- **Verdict: Correct.** Upstream atomic-mode `percpu_ref_put_many` calls `atomic_long_sub_and_test`; starting at 1, one put decrements to 0 and triggers release.

### Test 2: `init_dead_then_reinit_revives`
- Initializes with `PERCPU_REF_INIT_DEAD` (count = 0, DEAD flag set).
- Calls `percpu_ref_reinit` → `percpu_ref_resurrect`.
- **Critical flaw:** After `percpu_ref_resurrect`, the ref is in percpu mode with `atomic_long = bias` and per-cpu counters 0. Upstream `percpu_ref_put_many` in percpu mode executes `this_cpu_sub(*percpu_count, nr)` **without checking for 0 or firing release** (release is only triggered in the atomic-else branch). The test then does `percpu_ref_put(ref)` and polls `RELEASE_COUNT >= 1`.
- **Result:** `RELEASE_COUNT` remains 0; `poll_until` times out after 200 × 10 ms = 2 s and returns `false`, causing the `assert!` to fail. The test’s assumption that `percpu_ref_put` after reinit fires release contradicts upstream semantics (release requires `percpu_ref_kill` or an atomic-mode switch).
- **Verdict: Critical test logic error.** The test cannot pass correctly per upstream semantics. If the Rust implementation somehow fires release on percpu put, it is semantically wrong.

*Reference:* Rust test `init_dead_then_reinit_revives` (`unsafe { percpu_ref_put(ref_); assert!(poll_until(&RELEASE_COUNT, 1)); }`); upstream `percpu_ref_put_many` (`this_cpu_sub(*percpu_count, nr);` no release in percpu branch).  
**Severity: Critical** – test validates incorrect semantics; will fail or pass vacuously only if implementation diverges from upstream.

### Test 3: `kill_and_confirm_collects_percpu_counts`
- Init with flags=0 (percpu mode, `atomic_long = bias + 1`).
- `percpu_ref_get` increments a per-cpu counter.
- `percpu_ref_kill_and_confirm` sets DEAD, switches to atomic, RCU callback fires `test_confirm`.
- After confirm poll, the test does `percpu_ref_put(ref)` and polls `RELEASE_COUNT >= 1`.
- **Concerns:** `percpu_ref_kill_and_confirm`’s RCU callback (`percpu_ref_call_confirm_rcu`) calls `__percpu_ref_exit(ref)` (since `allow_reinit` is false) and drops a reference. The subsequent `percpu_ref_put` operates on a ref that may already be in `ATOMIC_DEAD` state or fully exited. The test then polls for `RELEASE_COUNT == 1` with no clear ordering guarantee. The RCU callback’s `percpu_ref_put` and the post-call `percpu_ref_put` may race or double-count.
- **Verdict: High risk of undefined behavior / incorrect `RELEASE_COUNT` timing.** The test’s sequencing does not match any documented upstream lifecycle. It may pass vacuously if the Rust implementation happens to order events favorably, but it does not validate the claimed semantics soundly.

*Reference:* Rust test `kill_and_confirm_collects_percpu_counts`; upstream `percpu_ref_call_confirm_rcu` (`__percpu_ref_exit(ref);` `percpu_ref_put(ref);`).  
**Severity: High** – test ordering/race conditions; may pass vacuously.

### Test 4: `atomic_percpu_atomic_mode_cycle`
- Init with `PERCPU_REF_INIT_ATOMIC`.
- `percpu_ref_switch_to_percpu` → percpu mode; `percpu_ref_get`/`percpu_ref_put` neutral.
- `percpu_ref_switch_to_atomic_sync` → synchronous switch back to atomic, count collection completes before return.
- `percpu_ref_put` fires release exactly once; `percpu_ref_is_zero` true.
- **Verdict: Correct.** The sync switch collects all per-cpu counters (including the neutral get/put pair’s effect) into `atomic_long` before returning; the subsequent put then decrements from the collected total to 0.

---

## Summary of Defects
| # | Defect | Severity | Reference |
|---|--------|----------|-----------|
| 1 | `ref_` vs `ref` field name mismatch in `percpu_ref_data` | Critical | Rust `percpu_ref_init` (`(*data).ref_ = ref_;`); upstream header `struct percpu_ref_data { ... struct percpu_ref *ref; }` |
| 2 | `mem_dump_obj` helper missing from C helpers | Medium | Rust `percpu_ref_switch_to_atomic_rcu` (`bindings::mem_dump_obj`); C helpers lack `rust_helper_pcpu_mem_dump_obj` |
| 3 | Static init deviates from upstream `DEFINE/DECLARE` | Low | Documented; valid for defined call sequences only |
| 4 | Test 2 assumes `percpu_ref_put` fires release in percpu mode | Critical | Upstream `percpu_ref_put_many` has no release in percpu branch; test will timeout/fail |
| 5 | Test 3 RCU callback / `percpu_ref_put` ordering unsafe | High | `percpu_ref_kill_and_confirm` RCU callback exits ref; subsequent `percpu_ref_put` on possibly-exited ref |
| 6 | Bitfield/setter access depends on bindgen correctness | High (struct layout) | `ref_`/`ref` naming mismatch corrupts `offset_of` / `container_of` in `data_from_rcu` |

**Overall audit status:** The Rust migration is structurally functional but contains critical ABI defects (field naming, test semantics) and one medium-severity missing helper. The static initialization and primitive helper sets are acceptable for the documented configuration constraints.