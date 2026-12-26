# rstat repair briefing — resume of Q2 (agent_id=ac790816)

## Confirmed facts
- kernel/cgroup/rstat.c rust artifact (sha256 eaf86181b4d0...) causes a REPRODUCIBLE boot hang:
  boot stops at 97-99 lines immediately after "VFS: Finished mounting rootfs on nullfs" and
  "random: crng init done"; QEMU CPU 0%. Healthy boot continues into smpboot/RCU/SMP init.
  Isolated by bisection: rcu_segcblist exonerated, nstree exonerated, rstat re-add = hang.
- Artifact exists UNWIRED at /home/nixon/kernel-build-env/tree/kernel/cgroup/rstat_rust.rs
  (the Makefile was reverted to rstat.o; do NOT rewire — parent wires after repair).

## Prime defect: css_rstat_init cpu-mask iteration loop is garbled

Rust (objdump, annotated):
```
aa1: mov $0x1,%cl          ; cl = 1
aa3: mov 0x0(%rip),%rax    ; cpu mask word load
aaa: xor %edx,%edx         ; rdx = 0 (bit index)
aac: bt %rdx,%rax          ; test bit rdx
ab0: jae ad0               ; skip if clear
ab2..acd: list insertion into per-cpu lhead
ad0: xor %ebp,%ebp
ad2: mov $0x1,%edx         ; rdx RESET to constant 1 — never advances beyond 1!
ad7: test $0x1,%cl
ada: mov $0x0,%ecx
adf: jne aac               ; at most 2 total iterations regardless of mask width
```
vs pristine: proper for_each_possible_cpu bit-scan iteration:
```
5cf: tzcnt %rcx,%rcx       ; bit-scan the mask
5d4: mov %ecx,%esi
5d6: cmp $0x1,%ecx
5d9: ja  ...
```
The rust loop processes at most cpus 0-1 no matter how many bits cpu_possible_mask has.
Per-cpu rstat lheads for any cpu beyond 1 stay ZEROED instead of initialized — subsequent
flush/lockless operations on those cpus traverse corrupt list state → hang.

## Secondary divergences (assess after loop fix)
- Rust lacks pristine's `__css_rstat_lock.isra.0`/`css_rstat_cpu.isra.0` (likely inlined — not
  necessarily wrong, but verify lock composition: upstream is spin_trylock_irq + fallthrough,
  see lines 359-380 of the C).
- `cgroup_base_stat_add`/`root_cgroup_cputime` absent as discrete symbols in rust — verify
  inlining correctness inside css_rstat_flush.
- List insertion block at ab2-acd writes `%rbx` at 0x8(%rdx) and -0x10(%rdx), and self-link
  `mov %rdx,(%rdx)` — verify against upstream lhead composition exactly.

## Repair requirements
1. Retranscribe the cpu-mask iteration in css_rstat_init with correct for_each_possible_cpu
   semantics: bit-scan advance (tzcnt-style or explicit per-bit loop over ALL mask bits up to
   nr_cpu_ids — small_nr_cpus/mask width per config).
2. Full gate sweep per standard: inventory/bytes/relocs/undef-parity/zero-warnings/zero-panics.
3. Report the final artifact sha256. Parent handles wiring + boot validation.
