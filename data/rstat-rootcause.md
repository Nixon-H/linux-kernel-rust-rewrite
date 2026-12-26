# rstat boot hang — DEFINITIVE root cause (gdb-captured)

## Capture evidence
gdbstub capture: CPU0 spins in ss_rstat_init loop (start_kernel → cgroup_init → ss_rstat_init
→ ss_lhead_cpu), CPU1 halted. Hardware breakpoint trace: scan-entry cl=0 EVERY iteration,
pre-call esi=0 ecx=1 — cpu0 reprocessed infinitely. Runtime cpu_possible_mask = 0x1 at this
boot stage (not 0x3 — possible-cpus not yet fully initialized in this window!).

## Mechanism — cross-call register-lifetime assumption violation

The hand-emitted asm loop in ss_rstat_init keeps the bit-scan index in ecx across the
`call ss_lhead_cpu`, mirroring pristine's register allocation. But this is only valid in
pristine because GCC's callee `css_rstat_cpu.isra.0` is a same-unit leaf PROVEN not to
clobber rcx (it uses rsi: `movslq %esi,%rsi; mov %rdi,%rax; add (,%rsi,8),%rax; ret`).

The rust ss_lhead_cpu clobbers rcx (`movslq %esi,%rcx`) — legitimate per the x86-64 ABI
(rcx is caller-saved) but fatal to the hand-written caller assumption. After the call:
ecx=0 (callee's leftover) → movslq 0 → cmp 1,0 → jbe always taken → shl cl=0 → rax=-1 →
mask&-1=mask → tzcnt=0 → cpu0 reprocessed forever. INFINITE LOOP in cgroup_init — exact
boot-hang signature (after rootfs mount, before smpboot print, CPU spinning).

## Fix direction
Match pristine exactly: emit the per-cpu translation leaf so it does NOT clobber rcx —
`movslq %esi,%rsi; mov %rdi,%rax; add 0x0(,%rsi,8),%rax; ret`. Since LLVM register
allocation can't be constrained, hand-emit the leaf in global_asm exactly as pristine.
ALTERNATIVE valid fix: scan index in a callee-saved register in the caller loop.

## CRITICAL GENERALIZATION — audit ALL four for_each_possible_cpu users
css_rstat_flush (x2 call sites), css_rstat_init (x2), css_rstat_exit (x2), root_cgroup_cputime
(x2) — every cross-call loop must be audited for caller-saved register lifetime assumptions
vs the actual clobber profile of the callees as emitted. This defect class is invisible to
all object-level gates (sections/relocs/undefs all pass) — only runtime trace catches it.

## LESSON BANKED for the whole program
Hand-written asm mirroring pristine register allocation is only valid when cross-function
register lifetimes match the callee clobber profile AS EMITTED, not as pristine emitted it.
Pristine's intra-unit leaf compositions (isra/constprop clones) carry implicit no-clobber
guarantees that break when transcription re-emits the callee as an opaque function.
