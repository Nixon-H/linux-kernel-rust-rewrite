# Audit adjudication: `lib/dim/net_dim.c` + `lib/dim/rdma_dim.c` migration

All four reviews are preserved under `audit/`. The final post-correction verification review is `audit/final-verify-dim-consumers.md` when present; its raw swarm output is retained in the session swarm directory.

## `netdim-semantics-review.md` — accepted as clean

Returned `No findings.` after checking control flow/fallthrough, arithmetic conversions, RCU/RTNL ordering, allocation failure paths (including the upstream quirk that `dev->irq_moder` is not cleared on failure or free), work/mode handling, export surface, and primitive-only helpers.

## `netdim-integration-review.md` — one valid process finding, corrected

The review's only finding (MAJOR) concerned the internal-helper reborrow pattern: a live `&mut` was coerced to a raw pointer for callees that reconstructed their own `&mut`. Adjudication of the UB claim itself: the pattern is a sequence of non-overlapping reborrows (parent references are only used again after each callee returns), so it is not overlapping-alias UB under the standard stacked-borrows reading; it is the same shape long used elsewhere in early Rust-for-Linux code. However, the reference-based structure is strictly cleaner and removes any audit ambiguity, so it was adopted as a correctness-hardening correction: `net_dim_step`/`net_dim_exit_parking` now take `&mut bindings::dim` end-to-end, with no behavioral change. Everything else in the review was a verification of correctness, not a finding.

## `rdma-semantics-review.md` / `rdma-integration-review.md` — mostly refuted, one process correction adopted

Both reviews partially referenced a stale swarm draft path (`candidate/rust/drivers/net/dim/rdma_dim.rs`) rather than the actual artifact embedded in their prompt, so their line citations are unreliable. Each claim was nevertheless adjudicated on its merits against the real artifact:

1. **"BLOCKER: reference/pointer mismatches fail to compile"** — rejected as false. Rust performs implicit reference-to-raw-pointer coercion in function-call position, and the exact artifact compiled warning-free (`RUSTC lib/dim/rdma_dim_rust.o`, rc 0). Empirical compile evidence overrides the static claim.
2. **"BLOCKER: `ktime_get`/`dim_turn`/`dim_calc_stats`/`schedule_work` are static-inline and unlinkable"** — rejected as false for this tree. `ktime_get`, `dim_calc_stats`, `dim_turn`, `dim_on_top`, `dim_park_on_top`, `dim_park_tired`, and `cancel_work_sync` are real bound symbols in the generated bindings (verified at `bindings_generated.rs` lines 74040 and 119963–119975). `schedule_work` is exactly what the new primitive helper provides; the helper-bindgen pipeline strips the `rust_helper_` prefix, so `bindings::schedule_work` is the correct call name — the same mechanism used by earlier accepted batches.
3. **"MAJOR: overlapping `&mut` aliases"** — same adjudication as net_dim: not overlapping-alias UB as written (sequential reborrows), but the reference-based refactor was adopted anyway for `rdma_dim_step`/`rdma_dim_decision` and their call sites.
4. **"MINOR: KUnit coverage misses fallthrough/turn/scheduling paths"** — partially accepted. The scheduling path cannot be driven without a fully initialized workqueue consumer context, and the upstream runtime consumers (RDMA/network drivers) are absent from the validation configuration. The fallthrough and step/edge/turn logic is covered by the embedded tests that run in QEMU; residual coverage of the `DIM_APPLY_NEW_PROFILE` scheduling edge is documented as a limitation rather than claimed.

## Provider substitution disclosure

DeepSeek v4.1 Flash verification was attempted and remained quota-blocked (OpenCode Go HTTP 429 monthly limit, zero output); it is not counted as evidence. OpenRouter `stealth/tinsel-alpha` previously returned HTTP 404 (model no longer served). Independent review evidence therefore comes from separated Iceman swarm reviewer jobs, exactly as disclosed in the simd-dim batch.
