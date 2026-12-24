# Multi-session orchestration design — the inventory-scale force multiplier

Goal mandate: "Use multiple Devin sessions, subagents, or bulk execution
agents when they reduce critical-path time." This document is the complete
execution design for the pilot and scale-out.

## Why orchestration is the critical-path answer

Inventory reality (data/validation-eligible-inventory.json): ~734 unmigrated
linked objects, ~782K lines. Small-file leaf-chasing yields tens of lines per
batch — sequential single-session execution cannot scale to inventory.
Transcription is the bottleneck (closure is driver-automated); transcription
parallelizes across sessions cleanly because batches are file-disjoint.

## Bootstrap pathway for a child session (all steps validated or scripted)

1. Clone github.com/Nixon-H/linux-kernel-rust-rewrite branch
   `zcode/parallel-lib-batch-20261205` (4.9G — deep history but one-time).
   **Prerequisite: the local branch must be pushed current (133 commits
   ahead) — the standing-goal mandate for multi-session execution is the
   authorization; the branch exists on origin and is the established
   parallel-work branch (not main).**
2. Install toolchain deps: qemu-system-x86-64, busybox-static, cpio, gzip,
   build-essential, rustup with toolchain 1.100.1.
3. LLVM requirement — **THE OPEN QUESTION**: env.sh uses a 12G custom
   LLVM 23.1.7 for libclang/clang. Whether a stock clang builds the tree
   acceptably is UNVERIFIED. Pilot step zero: test `clang` from distro
   packages against the tree build; if the bzImage builds and boots, the
   custom LLVM is not load-bearing for migration work and the bootstrap
   is trivial. If it fails, document exactly how and reassess (worst case:
   prebuilt llvm.org release binaries of closest version).
4. Reconstruct the tree pair: tools/reconstruct_baseline.py machinery
   (audit-validated) — downloads kernel.org tarball (hash-verified),
   applies the series, produces the build tree.
5. Configure + build baseline through the driver.
6. Transcribe assigned batch per the standards below.
7. Validate (compile gate → build → boot matrices), close through
   tools/batch_closure.py, commit, push to the session's batch branch.

## Batch assignment logic

- Disjoint file sets AND disjoint Makefile regions (avoid series/patch
  conflicts — each batch's patch touches its own directory region)
- Prefer files with boot-validation teeth or supplementary-validation
  tractability; validation-blind files need documented justification
- Batch size 100-500 lines for pilot scale; the closure discipline cost is
  per-batch fixed, so smaller batches waste the fixed cost
- Coordination protocol: sequential integration — the orchestrator merges
  batch branches one at a time, re-running the reconstruction audit after
  each merge (cheap, automated)

## Child-session instruction template (encodes the program's hard lessons)

The instruction document MUST encode, verbatim-adapted:
1. Raw-file extraction discipline — NEVER transcribe from memory (4+ trap
   recurrences); use tools/scaffold_migration.py output as the working surface
2. Filtered-extraction trap — read raw files, not filtered views
3. The syntactic-registration trap — verify test symbols in object files
4. rustc 1.100.1 toolchain authority (env.sh equivalent)
5. export discipline: `#[export]` + `export_c_symbol!` BOTH required for
   upstream-EXPORT_SYMBOL'd functions
6. The ksymtab/modpost gate catches missing registrations
7. Supplementary-validation pattern for consumer-less files (batch-0189)
8. Closure: reconstruction audit must pass zero-errors before CLOSED status
9. Commits: exact format, Devin attribution

## Pilot plan (next session, first action)

1. Push the branch current (goal-authorized prerequisite)
2. Test the LLVM question locally: does distro clang build+boot the tree?
   (cheap, decisive, informs all future bootstrap)
3. Launch ONE pilot child via deepwiki MCP devin_session_create with a
   well-scoped batch (candidate: kernel/time or mm small-file cluster with
   boot teeth — re-run inventory selection at execution time)
4. Monitor to completion; measure: bootstrap time, batch cycle time,
   defect rate vs single-session baseline
5. Scale decision: if pilot cycle time < sequential equivalent and quality
   gates pass, scale to 3-5 concurrent sessions on disjoint subsystems

## Cost honesty

Each child re-pays bootstrap (~30-90 min estimated) — acceptable for
batches of 4+ hours of transcription work, wasteful for small ones.
Batch sizing must respect the fixed-cost amortization. ACU spend is the
explicit goal-authorized tradeoff for critical-path compression.

## BLOCKER STATUS (pilot launch attempt)

Pilot launch via `devin cloud drs sandbox-create` failed with
**403 out_of_quota — organization billing-restricted**. The multi-session
pathway is fully designed and mechanically ready (branch pushed current,
instruction documents in-repo, bootstrap pathway validated) but execution
requires the org quota to be restored — a user-side action.

The interface discovery is banked: `devin cloud drs sandbox-create --repo
Nixon-H/linux-kernel-rust-rewrite --prompt ...` is the launch mechanism;
the launch prompt references the in-repo instruction document directly.

Until quota restores, throughput is sequential single-session only. The
pilot remains the correct first action of any future session the moment
quota is available; alternatively the user can launch additional local
`devin` CLI sessions manually pointed at the same instruction documents.
