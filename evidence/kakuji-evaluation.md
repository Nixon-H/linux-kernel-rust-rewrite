# Kakuji evaluation — applicability to the C-to-Rust migration program

Evaluation of https://github.com/nwtgck/kakuji (v0.2.1-dev) against the
program objectives: comprehensive 1:1 C-to-Rust port, exact source
traceability, zero C dependency, bare-metal bootability.

## What Kakuji actually is

Kakuji runs a Linux kernel as an unprivileged userspace process per guest
(a UML-class architecture, not bare metal), on ARM64. Its pipeline:

1. Applies a small patch series + arch overlay (`arch/kakuji/`) to a pinned
   stable Linux tree (kernel.org stable submodule).
2. **Builds the C kernel normally** with clang — vmlinux is produced by the
   upstream C compiler toolchain.
3. `objcopy -O binary` flattens vmlinux to raw machine code (`linux.bin`).
4. A translator (`src/machine/emit.rs`, ~6.6k lines with decode/loops/paths)
   **decodes ARM64 machine instructions** and emits Rust expressions that
   reproduce each instruction's CPU-semantics effect on a machine-state
   struct. "Never embed guest bytes as Rust source text" — the emitted Rust
   is an instruction-level semantic model, not a source translation. The
   guest PC is the continuation so execution can resume at any instruction;
   identical expressions share one body; specialized paths carry literal
   operands so rustc can constant-fold dispatch.
5. At runtime (`src/machine/translated.rs`) translated straight-line "paths"
   are dispatched with per-page version validation so kernel alternatives
   patching and freed-initmem reuse can never execute stale translations.
6. Execution is a **single-core interpreter** model ("Single-core boot test",
   probes/machine/main.rs); SMP concurrency is not exercised. The board is
   a virtual DTB machine with virtio devices; KVM acceleration via crosvm
   exists as an alternative backend on Linux arm64 hosts.

The result is real and impressive: safe-Rust execution of genuine Linux
kernel behavior, sub-second userspace boot, WireGuard/netns/tun/netem and
module loading demonstrated, ftrace/bpftrace support in tracing builds.

## Why it does not transfer to this program

1. **Different translation level.** Kakuji translates machine code; this
   program translates C source. Its output is CPU-semantics emulation with
   no functions, structs, types, or names from the C source — requirement 2
   (exact C-to-Rust traceability: a reviewer can locate the corresponding C
   implementation) is fundamentally unsatisfiable by that output shape.
   There is no shared intermediate representation to borrow: Kakuji never
   parses C at all.

2. **C dependency is permanent, not eliminated.** Kakuji's build requires
   compiling the C kernel first — the binary is the translation input.
   Requirement 3 (zero C implementation dependency) is structurally
   impossible in its pipeline: delete the C and there is nothing to
   translate. It is a re-hosting of the compiled C kernel, not an
   independent implementation.

3. **Architecture mismatch.** Kakuji is ARM64-only (decoder, emission
   templates, board DTs, KVM backend). This program targets x86-64.

4. **Concurrency model mismatch.** Single-core interpreter execution
   sidesteps the entire SMP/memory-ordering problem space (atomics become
   uncontended, no cross-CPU ordering). This program boots real QEMU SMP
   and must preserve exact concurrency behavior — the hardest part of the
   migration and the part Kakuji does not solve.

5. **Semantic scope.** Large parts of kernel C never survive to machine
   code as distinguishable structure (inlined helpers, macro expansions,
   compile-time constant folding, dead config branches). Even if one
   wanted binary-derived artifacts, they cannot represent the full
   37,000-file source inventory with per-file correspondence.

## What is genuinely worth noting (limited, non-adoptive)

- **Evidence of feasibility at program scale**: a complete real kernel
  executing in safe Rust with production-grade behavior (networking,
  namespaces, modules) demonstrates the end goal is coherent — supporting
  evidence, not a method.
- **The emission-side engineering discipline** (exact continuation
  semantics, validated self-modification handling, constant-foldable
  specialization) is well executed for its own problem, none of which
  exists in source translation.
- **Its patched-arm64-overlay approach to a custom arch (`arch/kakuji`)
  is the inverse direction of portability** — it minimizes arch work by
  inheriting arm64; it has no bearing on x86-64 migration.
- No code, translation machinery, bindings, or validation assets are
  reusable here: the decode/emission layer operates on ARM64 opcodes; the
  runtime (virtio board, interrupt model) targets userspace hosting, not
  the bare-metal/QEMU integration this program uses.

## Verdict

Kakuji is a well-engineered static-binary-translation userspace kernel
with a genuinely different goal: running Linux safely as a library
per-guest. It is not a C-to-Rust source migration and cannot become one
— its input is machine code, its output is emulation, and its build
depends on the C kernel permanently. **Not adopted. No artifacts,
approaches, or machinery are carried into this program.** The evaluation
is recorded so the question is not re-litigated.

## Addendum — architecture details from the project's own AGENTS.md

The Kakuji repository's AGENTS.md (reviewed after the initial evaluation) states:

- "Kakuji runs a separate instance of Linux translated to Safe Rust for each
  guest. Keep Linux in charge of kernel behavior."
- "When a feature is missing, trace the Linux implementation and extend the
  translation to cover the logic and state it needs. Translating only the
  syscall entry point is insufficient."
- "Use handwritten Rust for the execution environment and its interfaces to
  Linux."

This confirms and sharpens the original verdict:

1. The design center is a *runtime* — a per-guest translated kernel executing
   under a handwritten Rust execution environment — not a source-level port.
   Its goal is executing unmodified guest binaries with kernel behavior
   provided by machine-code translation, which is architecturally disjoint
   from producing a reviewable 1:1 C-to-Rust source port.
2. "Translated to Safe Rust" refers to the runtime representation of kernel
   execution semantics (emulated CPU state transitions), not to Rust source
   corresponding to kernel C functions. Traceability requirement 2 remains
   unsatisfiable by design.
3. Their own engineering discipline (trace the C implementation, cover full
   logic and state rather than entry points) is methodologically aligned with
   this program's transcription discipline — but applied to a different
   artifact. Verdict unchanged: NOT ADOPTED, question closed.
