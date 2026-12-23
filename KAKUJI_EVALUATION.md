# Kakuji Evaluation — relevance to the source-level Linux-to-Rust migration

Investigation of https://github.com/nwtgck/kakuji (v0.2.1-dev checkout), per project
mandate. Verdict first, evidence after.

## Verdict

**Kakuji is not adoptable for this project's core objective, and was never trying to
be.** It answers a different question. The project must not switch approach — but
kakuji is valuable as (a) feasibility evidence that a Linux kernel can execute as
safe-Rust-translated code with full behavioral fidelity, and (b) a reference design
for runtime/validation architecture.

## What kakuji actually is

Kakuji runs Docker-image workloads inside an unprivileged userspace process, powered
by "a Linux kernel translated into safe Rust". Investigation of the pipeline
(`tools/kernel-build/`, `src/machine/emit.rs`) shows the translation is
**static binary recompilation**, not source translation:

1. The pinned upstream Linux kernel is built **normally** with clang for arm64
   (`ARCH=kakuji`, a thin arm64-derived arch port plus 4 small patches), producing
   a standard linked `vmlinux` ELF.
2. `sections.rs` extracts the **executable sections** of the ELF — machine code,
   stripped of all C-level structure.
3. `emit.rs` decodes aarch64 instructions and emits Rust **source expressions
   implementing machine-instruction semantics** — continuation-passing, with the
   guest PC as continuation so execution can resume at any instruction after an
   interrupt. Hot paths (page-table operations in fork/teardown) are specialized
   from symbol hints; identical expressions share one body.
4. The emitted instruction-level Rust is compiled by rustc into the host binary.
   The kernel runs as recompiled machine code in userspace, with a handwritten
   virtual machine around it (ram, block, console, network, interrupt delivery).

The kernel configuration is a small curated fragment (222 lines, ~106 CONFIG
entries) — enough for container/networking workloads, not the full kernel feature
set — though the mechanism itself is coverage-agnostic.

## Why it cannot serve this project's objective

The mandate is a **source-to-source, 1:1, traceable** Rust port of the kernel's C
implementation. Kakuji's output fails every traceability requirement by
construction:

- **No file/function correspondence.** Emitted Rust represents machine
  instructions, not C functions. There is no `lib/rhashtable.rs` a reviewer can map
  back to `lib/rhashtable.c`; the concept does not exist in the output.
- **No naming/type/module preservation.** C types, struct layouts, macro
  abstractions, and symbol relationships are erased at compile time, before their
  pipeline even starts.
- **Not a maintainable kernel.** The output is a recompiled binary in Rust form.
  You cannot read it as a kernel, review it as a kernel, or evolve it as a kernel.
- **Zero-C-dependency in a different sense.** Kakuji eliminates the C *runtime*
  dependency but only by consuming the C *build* — the C implementation remains
  the sole authoritative source, recompiled every time. Our objective is a Rust
  implementation that stands as the implementation.

Adopting anything like kakuji's approach would mean abandoning objectives 1-3 of
the mandate outright. It must be rejected as a migration strategy.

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

## Conclusion

Kakuji is a sophisticated static binary recompiler that proves Linux can run as
safe Rust in userspace. It is not a source-level migration and cannot contribute
translation machinery to this project: the emitted artifact fails every
traceability requirement by construction. Its value here is as feasibility
evidence, as a correctness-hazard foil clarifying why source-level verification
must be strict, and as a reference architecture for runtime validation. No change
to this project's pipeline is warranted.
