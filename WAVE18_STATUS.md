# Wave 18 status (honest)

Updated: 2026-12-07

## Baseline (rebuilt clean)
A pristine linux-7.3.7 tree plus the integration patch series (0110-0128, 92 applied clean,
7 conflicted and resolved manually) is now the canonical tree:
`/home/ubuntu/kernel2`, reproducible with `tools/setup_baseline_kernel2.sh`.

Real defects found and fixed while rebuilding the baseline:
1. `lib/memweight_rust.rs` used inline-asm label `1:`, which current rustc rejects. Changed to
   `2:`/`3:` with matching `2b`/`3b` references.
2. `lib/once_rust.rs` `static_key` initialiser missed the new `__bindgen_anon_1` field; added
   `..unsafe { core::mem::zeroed() }`.
3. `lib/crypto/utils_rust.rs` used `#[export]`; changed to `#[no_mangle]`.
4. `lib/ctype.c`, `lib/cmdline.c` are `#include`d as source by the x86 decompressor / EFI stub.
   The migration deletes them, so they are restored as build-time inputs for boot stubs only
   (the kernel runtime uses the Rust ports). EFI stub is disabled in this build profile.
   This is a documented compatibility blocker, not a silent fallback.

Build/boot evidence: broad config builds clean (`bzImage #2`) and the kernel boots in QEMU.

## Drafts
- 566 drafts (batch 1) + 264 (batch 2) + 141 (batch 3) + 630 repaired drafts produced.
- Structural parity (exports + function presence) on batch 1: 259/566 fully clean,
  15 export-set mismatches identified explicitly (e.g. `crypto/cipher.c`,
  `drivers/clk/meson/meson-clkc-utils.c`, `drivers/gpu/drm/drm_eld.c`).
- Compile gates: 53/566 in the earlier tree; 14/36 and 13/33 on the two clean-tree gates.
- These numbers are drafts/gate results only. Nothing from the wave is VERIFIED yet.

## Environment constraints
- Devin VM reboots roughly every 15-20 min; a full broad build needs repeated resumable passes.
- Tinsel: OpenRouter free daily quota exhausted (1000/day).
- DeepSeek subagents on the Claude harness: model_not_found; OpenCode HTTP swarms work.
- Claude subagent concurrency cap: 20.

## Next
1. Finish integrated build with the 13 accepted files, boot, and only then mark them VERIFIED.
2. Repeat gate/repair on the remaining buildable drafts.
3. Commit each accepted batch as its own patch and push to `zcode/wave18-checkpoint`.
