# Evaluation — nwtgck/kakuji

Mandated by the session goal: thorough evaluation of the kakuji project for
relevance to the Linux C-to-Rust migration program. Source inspected:
/tmp/kakuji-inspect (v0.2.1-dev, MIT license, Ryo Ota 2026).

## What kakuji actually is

**Kakuji is a static binary translator plus machine emulator, not a
source-level migration.** The pipeline:

1. Linux ARM64 is compiled normally with Clang — the kernel source remains C
   (four small patches: loop-shutdown, share-watch, software-perf — driver
   environment adaptation, not translation)
2. `objcopy -O binary vmlinux linux.bin` produces the flat machine image
3. `emit` (src/machine/emit.rs) translates the ARM64 **machine code** into
   safe Rust: each instruction becomes Rust implementing its semantics;
   templates share bodies across identical expressions with operand pooling;
   the guest PC is the continuation so tasks resume at any instruction
   across interrupts
4. The runtime (src/machine/, ~5,900 lines) is a handwritten virtual board:
   RAM, virtio devices, interrupt controller, boot protocol, console
5. The result boots Docker-image userspaces in an unprivileged process,
   optionally KVM-accelerated on Linux arm64 (crosvm-derived)

## Architectural comparison with this program

| Dimension | This program | kakuji |
|---|---|---|
| Translation level | C source → idiomatic Rust functions | ARM64 machine code → safe Rust instruction semantics |
| Output character | Readable migratable kernel source, compiled into the real kernel | Emitted instruction-per-instruction recompilation, not human-meaningful source |
| Execution target | Bare metal / real hardware, in-place in the kernel tree | Userspace process on a virtual board |
| Semantic judgment | Required — transcription exactness, arithmetic semantics, ABI discipline | None — mechanical instruction reimplementation |
| Coverage claim | Per-unit migrated with validation | Whole kernel trivially — because coverage is machine-code coverage |
| Kernel behaviors | Migrated semantics replace C semantics | Original compiled semantics executed through reimplementation |
| unsafe | FFI boundary during transition | `#![forbid(unsafe_code)]` in the translator/emulator core |

## Relevance assessment for this program

**Direct artifact reuse: none.** Kakuji produces no migratable Rust source.
Its emitted output is machine-code recompilation — templates plus operand
pools keyed by guest PC — useless as kernel-source migration material. The
programs solve different problems: kakuji needs Linux behavior running in a
process; this program needs Linux source semantics re-expressed in Rust.

**Architectural validation: significant.** Kakuji demonstrates at production
quality that Linux-compiled behavior executes correctly and fast through
safe-Rust reimplementation — real Docker userspaces, kernel modules
(dummy.ko, exfat.ko built with ARCH=kakuji), networking, namespaces. The
safe-Rust-Linux concept is validated independently of approach.

**Technique transfer candidates:**
1. The continuation design — guest-PC-as-continuation for interrupt-safe
   resumption — is instructive for reasoning about preemptibility in any
   reimplemented execution context
2. The validation infrastructure (14,685 lines of behavioral integration
   tests against real userspace workloads) contrasts with this program's
   KUnit-based in-kernel validation; the lesson is that behavioral
   end-to-end validation catches what unit tests miss, and vice versa
3. The emit machinery's template+operand-pool design is prior art for
   mechanical translation at scale — relevant if this program ever builds
   the bulk-transcription automation the goal mandates, though at a
   different abstraction level
4. `ARCH=kakuji` as a full arch port of Linux demonstrates what a minimal
   arch-environment contract looks like — informative for this program's
   arch-coupled migration batches (extable, uaccess, memcpy families)

**Licensing: MIT — no barrier** to technique adoption. The kernel patches
are GPL-inheriting kernel work.

**Development-method note:** the README discloses the codebase was mostly
AI-written with reduced human review — same generation class as this
program's automation. Its AGENTS.md shows mature discipline rules
(guest errno must not abort the guest; scrutinize `?` like a panic;
exhaustive error matching) worth cribbing for this program's own agent rules.

## What kakuji does NOT solve (the hard part it avoids)

Because translation is machine-code-level, kakuji never confronts:
- semantic exactness of arithmetic in source terms (this program's
  recurring C-total-vs-Rust-checked-arithmetic defect class)
- idiomatic readability or maintainability of the output
- variadic/generic/type-level source semantics
- compilation-unit replacement inside the kernel build system
- upstream mergeability of migrated code

The machine-code approach is correct for its goal and useless for those.

## Verdict

Kakuji is a well-engineered, orthogonal project: same destination (Linux
behavior through safe Rust), different road (machine-code recompilation vs
source migration). Nothing in it accelerates this program's transcription
pipeline directly; its validation philosophy and execution-environment
design are worth study. The evaluation is complete: inspect further only if
the program pivots toward binary-level verification or arch-port scaffolding.

Evidence basis: full read of tools/kernel-build pipeline, src/machine
architecture, emit design, licensing, docs/development.md, test inventory.

---

## Consolidated comparative analysis

This section consolidates the evaluation variants previously scattered across
top-level KAKUJI-EVALUATION.md and KAKUJI_EVALUATION.md (both removed in favor
of this single authoritative document, per the repository-hygiene mandate).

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

## What kakuji nevertheless proves and offers

1. **Feasibility evidence at full behavioral fidelity.** A Linux kernel translated
   into safe Rust boots in under a second and runs real workloads: WireGuard
   tunnels across network namespaces, simulated Wi-Fi (hostapd/iw), TAP devices,
   netem, mounts, namespace isolation, loadable kernel modules. Whatever
   translation strategy this project pursues, "a Linux kernel running as safe
   Rust" is demonstrably achievable — kakuji is the existence proof.

2. **A correctness argument worth internalizing.** They translate at the one
   level where semantics are fully pinned: machine code. C-level hazards that
   plague source translation — UB, inline assembly, macro expansion order,
   compiler-dependent width/signedness behavior, memory-ordering intrinsics —
   are all resolved by the compiler before translation. Our source-level pipeline
   must instead resolve these hazards semantically, file by file; this is exactly
   why our verification standard (byte-exact upstream comparison, execution
   simulation, boot validation) has to be as strict as it is. Batch 0148's
   simulation-caught `err = -ENOENT` reset bug is a perfect instance of a hazard
   their approach is immune to by construction.

3. **Runtime and validation architecture.** The handwritten execution
   environment — interrupt delivery into resumable continuations, memory
   ballooning, device models, syscall observation — is a worked example of what
   a Rust-hosted kernel needs around it. Relevant when this project's QEMU/boot
   validation work deepens, and their test methodology (real protocol workloads,
   not smoke tests) is the right validation bar.

4. **The `arch/kakuji` port pattern.** Their thin architecture shim (overlay +
   symlinks over arm64) shows the minimum surface an architecture port must
   provide — a useful reference for scoping what architecture-specific code this
   project must treat as explicitly platform-bound (mandate item 3).

5. **Performance engineering honesty.** They measure real workloads and
   specialize hot paths (fork/teardown page-table work) rather than claiming
   translation correctness implies acceptable performance. The same discipline
   applies here.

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

---

## Independent re-verification (parallel-wave epoch, batch 0243+)

Re-inspected during the parallel-wave era with fresh eyes; every load-bearing
claim confirmed against source:

- `tools/kernel-build/src/command.rs:282` — the translate step objcopies the
  compiled vmlinux to a flat binary, then runs a probe-generated translator
  over it: machine code in, Rust out. No C source is ever translated.
- `src/machine/cpu.rs` — instruction-level decode/emit with explicit
  `untranslated kernel instruction` / `unsupported instruction` diagnostics;
  `#![forbid(unsafe_code)]` in the translation probe.
- The guest execution model is an aarch64 interpreter/translator pair with
  virtual board hardware — a UML-class runtime, not a kernel-tree port.

Verdict unchanged: orthogonal. The evaluation remains closed — no artifact,
pipeline component, or verification technique transfers to source-level
migration beyond the documented validation-philosophy lessons.
