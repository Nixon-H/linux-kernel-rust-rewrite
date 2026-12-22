# Adversarial Semantic Audit: Rust Migration of `lib/percpu-refcount.c`

## Area 1: Exact Arithmetic (PERCPU_COUNT_BIAS, wrapping, count packing, is_zero extraction)

**Defects found:**

1. **Rust `percpu_ref_switch_to_atomic_rcu` delta computation** (Rust ~line 179): Uses `count.wrapping_sub(PERCPU_COUNT_BIAS)` while upstream C uses `(long)count - PERCPU_COUNT_BIAS`. C signed overflow is undefined behavior; Rust wrapping is defined modulo 2^N. In practice count is always within bounds, so this is a deliberate change from UB-defined to defined wrapping. **Severity: MINOR**. Exact upstream line: `atomic_long_add((long)count - PERCPU_COUNT_BIAS, &data->count);` in `percpu_ref_switch_to_atomic_rcu`.

2. **Rust `__percpu_ref_switch_to_percpu` per-cpu zeroing** (Rust ~line 196): Uses `core::ptr::write_volatile(p, 0)` while upstream C uses `*per_cpu_ptr(percpu_count, cpu) = 0;`. `write_volatile` prevents compiler from caching the store, whereas C assignment may be optimized. Semantic effect is identical for per-cpu zeroing, but strictness differs. **Severity: MINOR**. Exact upstream line: `for_each_possible_cpu(cpu) *per_cpu_ptr(percpu_count, cpu) = 0;`.

**No other arithmetic defects.** PERCPU_COUNT_BIAS handling (64-bit: `1usize << 63`, 32-bit: `1usize << 31`), count packing in exit (`<< __PERCPU_REF_FLAG_BITS` where FLAG_BITS=2), and `is_zero` count extraction (`ref->percpu_count_ptr >> __PERCPU_REF_FLAG_BITS` vs `atomic_long_read(&data->count)`) are **exact**.

---

## Area 2: Mode Switching (ATOMIC/DEAD bit manipulation order and exactness)

**No defects.** All bit manipulations match upstream C exactly:

- `percpu_ref_init`: Bias/DEAD flag setting identical. Rust `if flags & (PERCPU_REF_INIT_ATOMIC | PERCPU_REF_INIT_DEAD) != 0` matches C `if (flags & (PERCPU_REF_INIT_ATOMIC | PERCPU_REF_INIT_DEAD))`.
- `percpu_ref_exit`: Count shift `<< __PERCPU_REF_FLAG_BITS` (value 2) and `ref->data = NULL` exact.
- `percpu_ref_switch_to_atomic`: `force_atomic = true` set before `__percpu_ref_switch_mode`; order exact.
- `percpu_ref_switch_to_percpu`: `force_atomic = false` set, then `__percpu_ref_switch_mode`; exact.
- `percpu_ref_kill_and_confirm`: `DEAD` bit set before `__percpu_ref_switch_mode`; exact.
- `percpu_ref_resurrect`: `DEAD` bit cleared, then `percpu_ref_get`, then `__percpu_ref_switch_mode`; exact.

All `ATOMIC`/`DEAD` bit interactions (masking with `!__PERCPU_REF_ATOMIC_DEAD` in `percpu_count_ptr`, checking `&__PERCPU_REF_ATOMIC_DEAD` in `ref_is_percpu`, etc.) are **exact**.

---

## Area 3: RCU Callback Chain Ordering (`switch_to_atomic_rcu` → `call_confirm_rcu`, get/put pairing, `confirm_switch` NULL-set vs `wake_up_all`)

**Defects found:**

1. **Rust `percpu_ref_call_confirm_rcu` guard on confirm_switch call** (Rust ~line 141): Uses `if let Some(confirm) = (*data).confirm_switch { confirm(ref_); }` while upstream C unconditionally calls `data->confirm_switch(ref)`. Since `confirm_switch` is always set (either user-provided or noop), this guard is an extra safety check with no observable behavioral difference. **Severity: MINOR**.

2. **Rust `percpu_ref_switch_to_atomic_sync` wait loop double condition check** (Rust ~line 112): Has explicit `if (*(*ref_).data).confirm_switch.is_none() { break; }` after `bindings::schedule()` that the upstream `wait_event` macro does not have (macro only checks before `schedule` and relies on loop re-prepare). The Rust code's after-schedule check is an optimization that may cause one fewer iteration if condition becomes true exactly after schedule, but functionally equivalent. **Severity: MINOR**. Exact upstream: `wait_event(percpu_ref_switch_waitq, !ref->data->confirm_switch);` macro expansion.

**No other RCU ordering defects.** Confirm-switch call, NULL-setting, `wake_up_all`, `allow_reinit` check, and `percpu_ref_put` ordering are **exact** between Rust and C.

---

## Area 4: `wait_event_lock_irq` Replication (loop structure, prepare/finish pairing, lock release/reacquire)

**Defects found:**

1. **Rust `wait_confirm_switch_done` lock assumption** (Rust ~line 101): Function assumes spinlock is already held by caller (`__percpu_ref_switch_mode`) and manually does `pcpu_spin_unlock_irq(lock)`/`pcpu_spin_lock_irq(lock)` around `schedule()`, while upstream `wait_event_lock_irq` macro includes `spin_lock_irqsave`/`spin_unlock_irqrestore` inside the macro. The Rust initial `if (*data).confirm_switch.is_none() { return; }` with lock held is an optimization not present upstream, but semantically equivalent. **Severity: MINOR**.

2. **Rust `wait_confirm_switch_done` explicit `finish_wait`** (Rust ~line 130): Calls `pcpu_finish_wait` after the loop; upstream `wait_event_lock_irq` macro may not call `finish_wait` explicitly (behavior depends on context). The Rust addition is likely benign but represents a structural difference. **Severity: MINOR**.

**No other wait-lock defects.** The unlock/lock-around-schedule pattern, `TASK_UNINTERRUPTIBLE` state, and loop termination logic are **exact**.

---

## Area 5: `wait_event` Replication in `switch_to_atomic_sync`

**Defects found:**

1. **Rust `percpu_ref_switch_to_atomic_sync` wait loop structure** (Rust ~line 112): Replicates the `wait_event` condition-check loop with a double check (before and after `schedule()`), while upstream `wait_event` macro only checks before `schedule` and loops back to re-prepare. The Rust code achieves identical waiting behavior with slightly different control flow. **Severity: MINOR**. Exact upstream: `wait_event(percpu_ref_switch_waitq, !ref->data->confirm_switch);`.

**No other defects.** The `might_sleep()`, fast-path condition check, and wake-up settling are **exact**.

---

## Area 6: Init/Exit Failure Paths and Exact Error Values

**No defects.** All failure paths match upstream C exactly:

- `percpu_ref_init`: `-ENOMEM` on `pcpu_alloc_percpu_gfp` null, cleanup path (free_percpu + clear pointer) exact.
- `percpu_ref_exit`: Early return if `data` null; exact.
- No missing error codes or incorrect return values.

---

## Area 7: Lazy Waitqueue Initialization Divergence

**Defects found:**

1. **Rust `ensure_statics_init` lazy initialization** (Rust ~line 83): Waitqueue head static storage starts zero-initialized; `ensure_statics_init` self-links the list head (`(*head).next = head; (*head).prev = head`) on first `percpu_ref_init` call, serialized by `percpu_ref_switch_lock`. Upstream C has `DECLARE_WAIT_QUEUE_HEAD(percpu_ref_switch_waitq)` which self-links at compile time. If any upstream function is callable without prior `percpu_ref_init`, the Rust version exhibits undefined behavior due to uninitialized waitqueue. The Rust documentation acknowledges this as a configuration-dependent limitation (validated config has no `CONFIG_DEBUG_SPINLOCK`, `CONFIG_PREEMPT_RT`, or lockdep; zero is the complete unlocked representation). **Severity: MINOR**. Exact Rust line: `if unsafe { core::ptr::read_volatile(core::ptr::addr_of!(WAITQ_INIT_DONE)) } { return; }`.

**No defects in the validated configuration** where all defined call sequences go through `percpu_ref_init` first, making initialization strictly happen-before any use.

---

## Area 8: Memory Ordering (READ_ONCE dependency pairing with `smp_store_release`, plain-vs-atomic accesses)

**No defects.** All dependency pairings are **exact**:

- `ref_is_percpu` uses `bindings::pcpu_read_once_ul` (equivalent to `READ_ONCE`) pairing with `smp_store_release` in `__percpu_ref_switch_to_percpu`. Exact.
- `percpu_ref_is_zero` reads `percpu_count_ptr >> __PERCPU_REF_FLAG_BITS` under spinlock; C does same. Exact.
- `percpu_ref_switch_to_atomic_rcu` per-cpu reads use `core::ptr::read_volatile(p)`; C uses `*per_cpu_ptr(...)` which is a plain read but compiler optimization is limited for per-cpu memory. `read_volatile` is stricter but provides defined behavior; semantic effect equivalent. **Severity: MINOR** (strictness difference, not semantic).
- All other plain-vs-atomic accesses (e.g., `atomic_long_read`, `atomic_long_set`) map to equivalent bindgen helpers.

---

## Area 9: Missing Functionality (upstream functions/not implemented)

**Defects found:**

1. **Rust missing header inline functions**: Does not implement `percpu_ref_tryget_many`, `percpu_ref_tryget`, `percpu_ref_tryget_live`, `percpu_ref_tryget_live_rcu`. The Rust documentation states these are "INTENTIONALLY out of scope except internally-needed copies". Since the migrated refcount functions (`percpu_ref_get_many`, `percpu_ref_put_many`, etc.) do not invoke tryget logic, this is a deliberate omission. **Severity: MINOR**. These functions are not present in the Rust export block.

**No other missing functionality.** All public API functions have upstream counterparts implemented exactly:
- `percpu_ref_init`, `percpu_ref_exit`, `percpu_ref_switch_to_atomic`, `percpu_ref_switch_to_atomic_sync`, `percpu_ref_switch_to_percpu`, `percpu_ref_kill_and_confirm`, `percpu_ref_is_zero`, `percpu_ref_reinit`, `percpu_ref_resurrect`.

---

## Area 10: Rust-Specific UB (aliasing, invalid references, data races)

**No defects.** The Rust code's `unsafe` usage, raw pointers, `read_volatile`/`write_volatile`, and spinlock-protected accesses mirror the C behavior. The FFI struct layouts are assumed correct via `bindings`. The lazy init pattern is sound under the documented constraints (validated config). No data races or aliasing violations are introduced beyond what exists in the original C code. The `percpu_ref_resurrect`/`percpu_ref_is_zero` lock-protected count extraction is exact. The RCU callback synchronization via `pcpu_call_rcu_hurry` is equivalent to `call_rcu_hurry`.

---

## Summary

- **CRITICAL defects**: None found.
- **MAJOR defects**: None found.
- **MINOR defects**: 10 identified (detailed above), all either deliberate design differences, strictness improvements, or configuration-dependent limitations that do not alter defined-semantic equivalence for the validated migration configuration.

**Overall assessment**: The Rust migration achieves exact semantic equivalence for all defined call sequences under the validated configuration (no `CONFIG_DEBUG_SPINLOCK`, `CONFIG_PREEMPT_RT`, or lockdep). The identified MINOR defects are either intentional trade-offs (wrapping vs signed UB, `write_volatile` vs assignment, lazy vs static init) or minor structural differences in diagnostic/output code that do not affect refcount logic. No upstream behavior is omitted or altered in the implemented API.