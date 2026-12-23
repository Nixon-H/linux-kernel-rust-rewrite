# Kakuji investigation and evaluation

Investigated 2026-12-24 per project goal mandate. Source:
https://github.com/nwtgck/kakuji (inspected checkout at commit `6dc4b85`,
"0.2.1-dev"). Linux submodule pin `d88db0afbbce4f1e9d73fcd16ec4ed872b6a5bc5`.

## What kakuji is

Kakuji runs a complete Linux kernel, translated to **safe Rust**, as an
unprivileged userspace process — one kernel instance per guest container.
Full root inside the guest, ordinary user privileges outside. Boot to shell
in under a second. Guests get real kernel behavior: namespaces, WireGuard,
virtual wifi, TAP, netem, device mapper, dm-crypt, loadable kernel modules,
ftrace/bpftrace. Hosts: Linux (with optional crosvm-derived KVM acceleration
on arm64) and Windows.

## How it actually works — the architecture

The translation is at the **machine-code level, not the source level**:

1. A pinned upstream Linux is compiled normally with Clang for aarch64, using
   a tiny custom `arch/kakuji` overlay (6 files total — Kconfig, Makefile,
   observation.c, little else) because nearly all architecture machinery is
   meaningless on virtual hardware.
2. `objcopy` extracts the raw kernel binary. A build-time translator decodes
   the aarch64 executable sections instruction by instruction and emits
   equivalent **safe Rust** expressions: they maintain a complete aarch64
   semantics implementation in Rust (`src/machine/cpu/` — decode.rs 993
   lines, float.rs 1489, vector.rs 1860 — integer, FP, and SIMD semantics).
   "Never embed guest bytes as Rust source text" — translations are semantic
   re-expressions, not byte embedding.
3. The generated Rust compiles into the runtime with rustc optimizations.
   Hot paths (page-table work in fork/teardown — `copy_page_range`,
   `vm_normal_page`, etc.) get specialized literal-operand emission so rustc
   can fold dispatch — execution speed is an explicit design requirement,
   measured on real workloads.
4. Only the execution environment is handwritten: virtual hardware (virtio,
   block, console, interrupt, RAM), FDT board descriptions, host interface.
   Their AGENTS.md forbids handwritten substitutes for kernel logic: "When a
   feature is missing, trace the Linux implementation and extend the
   translation... Translating only the syscall entry point is insufficient."
5. The runtime is `#![forbid(unsafe_code)]` — a genuinely safe-Rust kernel
   execution, not unsafe-heavy FFI. Guest continuations are kept as PCs so
   tasks can resume at any instruction after interrupts; a versioned index
   guards against stale code after Linux installs alternatives or reuses
   initmem pages.

## Evaluation against this project's approach

The two efforts occupy **different, complementary points** in the design
space:

| Dimension | kakuji | this project |
|---|---|---|
| Translation unit | compiled machine code, whole kernel at once | C source, file by file |
| Human involvement | fully automatic | manual transcription + validation |
| Output nature | build artifact, not maintainable source | idiomatic, reviewable, upstreamable Rust |
| Safety claim | `#![forbid(unsafe_code)]` end-to-end | unsafe at object boundaries, shrinking |
| Execution target | userspace process (UML-like), aarch64 only | bootable x86-64 kernel on real hardware/QEMU |
| Correctness argument | by construction (machine semantics exact) | empirical (harness cross-validation per batch) |
| Relationship to upstream | pinned version + 4 small patches, translated at build time | patch series transforming the tree itself |

### What kakuji validates for us

1. **The feasibility premise is independently confirmed**: Linux's behavior,
   including deep subsystems (netfilter, wireguard, dm, vfs, namespaces), can
   be captured completely in safe Rust with acceptable performance. The
   semantic ceiling this project migrates toward is demonstrably reachable.
2. **The deep-fidelity lesson matches ours**: their "translating only the
   syscall entry point is insufficient" is the same lesson this project
   learned through the uaccess/objtool audit chain — kernel semantics live
   in cross-cutting machinery, not entry points.
3. **Performance is achievable** without abandoning fidelity — their
   specialized-path emission mirrors what the compiler already recovers in
   our transcription hot paths.

### What kakuji does not do (and therefore does not invalidate this project)

1. **It is not a migration of Linux.** The C kernel remains the source of
   truth; the Rust is a non-maintainable build artifact. Nobody can review,
   upstream, or incrementally improve the translated output. If the goal is
   a Rust kernel *codebase*, machine translation does not provide one.
2. **It does not run on real hardware** — the arch/kakuji overlay exists
   precisely because virtual hardware needs almost no arch machinery. Real
   hardware needs exactly the arch-coupled deep territory (exception tables,
   alternatives, entry code, uaccess) that this project is migrating
   file-by-file, and which kakuji's approach sidesteps entirely rather than
   solves.
3. **Its correctness-by-construction argument is only as strong as the
   lifter's semantics** — 4300+ lines of hand-written aarch64 semantics in
   the cpu/ directory, written (per the README) by AI "with less human
   review than usual". A lifter bug silently corrupts everything below it;
   there is no oracle cross-check like this project's harness validation.
   Their approach trades our validation burden for a different, concentrated
   one.
4. **aarch64-only, userspace-only, stripped config** (98 =y options). Full
   kernel coverage in the upstream-config sense is not claimed or possible.

### Reusable intelligence for this project

- Their section-hints mechanism (specialize hot paths, leave general
  translation intact) is a pattern worth remembering when optimizing
  transcribed hot paths: specialize where measured, never wholesale.
- The versioning guard against stale translated code (alternatives patching,
  initmem reuse) is a reminder that kernel self-modification semantics are
  real. In this project's context the same machinery appears as the objtool
  `.altinstr_replacement` analysis — the open residual in REMAINING_ISSUES.
- Their config minimality shows how much kernel surface a container workload
  actually exercises — relevant to validation-config design here.

### Verdict

Complementary prior art that validates the goal but not the method-substitute.
Kakuji proves a safe-Rust Linux execution is possible and performant; it does
not produce a migrated kernel, cannot run on hardware, and cannot be
upstreamed. This project's manual transcription + harness-validation pipeline
remains the only approach that produces reviewable, upstreamable,
hardware-bootable Rust kernel code. The projects would converge if machine
translation were ever used to bootstrap per-file migrations — but the output
quality gap (machine expressions vs idiomatic Rust) means human-grade
transcription remains necessary for the final artifact regardless.
