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
