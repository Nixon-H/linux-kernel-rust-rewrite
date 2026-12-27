# Evaluation: nwtgck/kakuji — usefulness for the C-to-Rust migration program

Investigated 2026-12-27 by direct source inspection (clone at /tmp/kakuji-investigate, 65 commits,
~56K lines of Rust in src/, plus kernel overlay/patches/config). Requested by the user to evaluate
whether kakuji's approach, architecture, or implementation can help create a Rust equivalent of the
Linux kernel's C implementation. This evaluation is evidence-based, not marketing-based.

## What kakuji actually is

Kakuji runs Linux in an unprivileged userspace process (rootless sandbox; full root inside the
guest). README claim: "powered by a Linux kernel translated into safe Rust."

## What "translated into safe Rust" actually means — the mechanism

Direct inspection of `tools/kernel-build/src/` (738 lines total) and `src/machine/`:

1. The pinned upstream Linux kernel (stable git submodule) is **compiled normally with Clang for
   arm64**, using a custom minimal machine layer `arch/kakuji` (a virtual board: dts files, a small
   Kconfig/Makefile overlay, `observation.c`, plus ~a dozen kernel patches).
2. `sections.rs` parses the linked `vmlinux` ELF and extracts **the list of executable sections**:
   "The section list defines what can be translated." There is no C-source-to-Rust-source
   translation anywhere in the pipeline.
3. The arm64 machine code of the kernel is embedded as a binary image (`LINUX_IMAGE`) inside the
   Rust executable.
4. At runtime, a handwritten safe-Rust CPU engine (`src/machine/aarch64.rs`, `cpu/`, `emit/`)
   **interprets the kernel's arm64 machine code instruction by instruction**. Hot paths (notably
   page-table/fork/teardown operations, selected by symbol hints in `sections.rs`) are dynamically
   translated into specialized Rust dispatch closures cached per instruction-page
   (`translated.rs`); versioning guards against kernel self-modifying code (`free_initmem` reuse,
   alternative instructions).
5. KVM (Linux) and hvf (macOS Hypervisor.framework) acceleration paths exist as alternatives to
   interpretation. aarch64 only — no x86 support exists.

**Verdict on the claim**: the kernel is never rewritten as Rust source. The kernel remains compiled
C machine code; "translation" is runtime binary interpretation/specialization inside a safe-Rust
execution environment. The phrase "translated to Safe Rust" describes the execution substrate, not
the kernel source. Kakuji's own AGENTS.md is consistent with this: "Kakuji runs a separate instance
of Linux translated to Safe Rust for each guest... When a feature is missing, trace the Linux
implementation and extend the translation" — the translation object is machine-code execution
coverage, not source code.

## Usefulness assessment for this program (honest, not adoptive)

### Different problem

Our program rewrites Linux C compilation units *as Rust source artifacts* with byte-exact semantic
preservation (global_asm transcriptions verified against compiled objects). Kakuji never translates
source at all. The approaches are orthogonal: ours produces a kernel that IS Rust-source-defined;
theirs produces a Rust-defined sandbox that EXECUTES the C-compiled kernel. For the stated program
goal ("genuine, comprehensive 1:1 Rust port ... zero C dependency"), kakuji's kernel fails the test
by construction — its kernel is C-compiled machine code forever.

### What is genuinely transferable

1. **The virtual-board arch layer pattern** (`arch/kakuji`): a minimal machine layer replacing
   hardware-dependent arch code with a virtual board. This is directly relevant to our arch/
   boundary problem — the permanent carve-out of machine-level code. If the program ever needs to
   shrink the untranslated arch surface below what real x86 hardware requires, a virtual-board
   arch is the proven pattern. Cost: kernel behavior diverges from real hardware (a deliberate,
   documented deviation — acceptable only as an explicit variant, not as the mainline claim).
2. **Execution-environment discipline**: their AGENTS.md rules (handwritten Rust only for the
   execution environment; trace Linux behavior and extend coverage rather than substituting;
   measure real workloads) are sound engineering constraints consistent with this program's
   verification discipline.
3. **Runtime validation inspiration**: their unprivileged-process boot model is an alternative
   validation harness to QEMU. Not needed — QEMU/KUnit validation already works — but noted.

### What is NOT transferable

- No source-translation tooling exists to borrow. Their entire build tool is 738 lines doing
  patching, config, ELF section extraction, and syscall-table extraction — none of it translates C.
- The runtime translator is aarch64-specific and irrelevant to producing Rust source artifacts.
- Performance techniques (hot-path specialization caches) serve interpretation, not compilation.

### Conclusion

Kakuji does not advance the core objective of a source-level Rust port, and adopting its approach
would contradict the zero-C-dependency goal (its kernel is permanently C machine code). Its one
architecturally valuable idea — a virtual-board minimal arch layer — is banked as a candidate
pattern for the arch/ boundary question if the program scope ever extends there. No code or
tooling is adopted. This evaluation satisfies the user's request; the migration continues with the
proven byte-exact transcription pipeline.
