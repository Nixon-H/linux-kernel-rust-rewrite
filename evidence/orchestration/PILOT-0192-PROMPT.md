You are executing one migration batch in the linux-kernel-rust-rewrite program: replacing Linux kernel C sources with exact Rust transcriptions, validated in-kernel. The repository is Nixon-H/linux-kernel-rust-rewrite, branch zcode/parallel-lib-batch-20261205. Work on a NEW branch named batch-0192-dummychip created from that branch.

## Bootstrap (do first, in order)

1. Clone the repo and checkout the branch, then create batch-0192-dummychip.
2. Install: qemu-system-x86-64, busybox-static, cpio, gzip, build-essential, flex, bison, bc, libssl-dev, rsync, curl, clang (17+; distro clang is fine — kernel minimum is 17.0.1), libclang-dev (for bindgen), and rustup with toolchain 1.100.1 (rustup toolchain install 1.100.1).
3. Recreate the build environment layout at /home/nixon/kernel-build-env (or $HOME/kernel-build-env — but the tools hardcode /home/nixon/kernel-build-env so prefer exactly that; use sudo or a symlink if needed):
   - env file at kernel-build-env/local-scripts/env.sh exporting: LLVM_ROOT + PATH pointing at your clang install, LIBCLANG_PATH, RUSTUP_TOOLCHAIN=1.100.1, TREE=/home/nixon/kernel-build-env/tree, BUILD=/home/nixon/kernel-build-env/build
   - download linux-7.3.7.tar.xz from kernel.org into kernel-build-env/ (sha256 must match the manifest entry in data/current-verified-manifest.json — check tools/reconstruct_baseline.py for the expected hash)
   - run the reconstruction machinery: python3 tools/reconstruct_baseline.py (inspect it first; it extracts the pristine tree and applies the quilt series in kernel-integration/linux-7.3.7/series producing kernel-build-env/tree)
4. Build the baseline: source env.sh, configure the tree per the documented config (see how tools/batch_closure.py drives the build — it is the authoritative driver; read it fully before proceeding), and produce a booting bzImage. Validate boot once with tools/batch_closure.py boot BEFORE making any change — this proves your environment end-to-end. Do not proceed until a clean boot passes.

## The batch: kernel/irq/dummychip.c → kernel-rust/kernel/irq/dummychip.c.rs

Migrate kernel/irq/dummychip.c to Rust EXACTLY. The complete upstream source is in the pristine tree. Content: static fns ack_bad/noop/noop_ret, two struct irq_chip instances (no_irq_chip, dummy_irq_chip) with exact field assignments, EXPORT_SYMBOL_GPL(dummy_irq_chip) only (no_irq_chip is not exported).

## Non-negotiable transcription standards (hard-won program lessons)

1. NEVER transcribe from memory. Work from the raw upstream file text only. Use tools/scaffold_migration.py kernel/irq/dummychip.c to generate the extraction scaffold. The filtered-extraction trap is real: read raw files.
2. Exact upstream semantics: no simplification, no "improvement", no modernization. Data layouts through bindgen types (struct irq_chip is in bindings — verify field names exactly).
3. Both `#[export]` and kernel::export_c_symbol_gpl!(dummy_irq_chip) are required for the exported symbol — the export attribute gives visibility, the macro gives the ksymtab entry. modpost will catch a missing ksymtab entry at link time.
4. Verify config-conditional composition: print_irq_desc may be config-gated — check how upstream guards it (GENERIC_IRQ_DEBUGFS or similar) and replicate the exact config behavior for the validation config (the tiny config in the tree's build setup).
5. rustfmt-style is irrelevant; semantic exactness is everything.

## Validation requirements

- Compile gate: zero errors zero warnings through tools/batch_closure.py compile (it sources env.sh; rustc MUST be 1.100.1)
- Wire the migration: Makefile object replacement per the established pattern in tree mm/ and lib/ Makefiles (inspect how prior batches wired theirs — e.g. mm/folio-compat.c.rs wired as folio_compat_rust.rs in tree mm/)
- Build: full kernel links RC=0
- Boot validation: tools/batch_closure.py boot — full boot must complete with zero not-ok lines boot-wide and zero WARN/BUG/Oops/panic. The irq subsystem is boot-critical: a correct boot IS the differential validation for this batch.
- Closure: patchgen + byte-exact verify + manifest update + reconstruction audit zero-errors. Follow exactly how prior batches closed — inspect git log for batch-0191 and mimic the sequence through tools/batch_closure.py subcommands.
- Evidence: write evidence/dummychip/EVIDENCE.md documenting the validation matrix and any composition decisions.

## Git discipline

Commit with the established format (inspect git log). Push the batch-0192-dummychip branch to origin when the reconstruction audit passes. Do NOT merge or rebase onto the base branch — integration is the orchestrator's job.

## If blocked

Document the blocker precisely in evidence/dummychip/BLOCKED.md and stop — do not improvise around validation failures. A boot regression means the transcription is wrong; fix the transcription, never weaken the validation.
