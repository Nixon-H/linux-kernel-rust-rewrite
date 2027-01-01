# Tier-A/B wave preparation analysis — 2026-12-31 (mainline)

Companion to triage-inventory-full-20261231.md. Deep structure analysis performed while waves 20a/20b run,
to de-risk the two hardest upcoming conversion classes.

## 1. Scheduler mega-wave decomposition (kernel/sched)

The scheduler is NOT one translation unit — it is FOUR separately-compiled units:

| unit | .text bytes | defined text syms | undefined | composition |
|------|------------|-------------------|-----------|-------------|
| core.o | 20,219 | 140 | 175 | core.c standalone |
| fair.o | 28,511 | 139 | 86 | fair.c standalone (CFS proper) |
| build_policy.o | 32,093 | 253 | 119 | textual inclusion: idle.c, rt.c, cpudeadline.c, pelt.c, cputime.c, deadline.c, syscalls.c |
| build_utility.o | 35,959 | 210 | 141 | textual inclusion: clock.c, debug.c, loadavg.c, completion.c, swait.c, wait_bit.c, wait.c, cpupri.c, stop_task.c, topology.c |

Total ~117KB — roughly 4x maple_tree. Makefile: `obj-y += core.o fair.o build_policy.o build_utility.o`.

### Cross-unit coupling graph (sched-internal symbols only)

Every pair is CYCLICALLY coupled:
- core ↔ fair: 10 in / 13 out
- core ↔ build_policy: 13 in / 24 out
- core ↔ build_utility: 24 in / 12 out
- fair ↔ build_policy: 9 in / 3 out (incl. PELT: __update_load_avg_* family exported by build_policy's pelt.c inclusion)
- fair ↔ build_utility: 4 in / 11 out
- build_policy ↔ build_utility: 10 in / 8 out

### Conversion implications

1. Cyclic coupling does NOT block independent conversion: ABI boundaries are extern-frozen and
   oracle-validated per unit. Each unit composes against the others' symbols whether genuine or transcription.
2. File-disjointness means lanes COULD parallelize units — but DO NOT: a boot regression with two
   partially-validated scheduler units in the tree is an undebuggable bisect. Serialize all four.
3. HIGHEST layout risk in the program: struct rq/cfs_rq/sched_entity mirrors are shared through
   sched.h across all four units. A layout divergence in ANY unit corrupts cross-unit interaction
   silently. Mandatory: cross-unit layout-consistency audit as part of EACH unit's validation, plus
   the layout-audit discipline from the crypto/kpp repair wave.
4. PELT lives inside build_policy textually but its inline machinery (sched-pelt.h) is shared by fair.
   Shared static-inline composition must be semantically identical across units — diffs invisible to
   interface validation. The differential harness must exercise PELT paths cross-unit.
5. Validation leans boot/stress-heavy: host ring-3 cannot meaningfully simulate SMP scheduling.
   Budget multi-day per unit. rbtree/timer genuine status helps composition reading.
6. Suggested order: build_utility → build_policy → fair → core (utility-ward to heart). Order affects
   comprehension value only, not correctness.

## 2. Tier-C batch-conversion feasibility (93 small production units <=1KB)

### Sub-classification discovered

- **Config-folded-empty trap**: several units compile to (near-)empty objects in this config —
  VERIFIED mm/compaction.c: 3,363 upstream lines, object contains zero symbols (CONFIG_COMPACTION
  unset). Same suspected for security/device_cgroup.c, drivers/irqchip/irq-pic32-evic.c,
  drivers/tty/vt/consolemap_deftbl.c. Genuine conversion is busywork UNTIL THE CONFIG CHANGES —
  deprioritize entirely (transcription of an empty oracle is correct-by-construction). New sub-tier:
  C0-config-folded. VERIFY PER-UNIT at wave time: zero-byte .text alone is not proof — data-only
  units (lib/irq_regs.c carries the __irq_regs percpu data symbol + export; init/version-timestamp.c
  similar) are real tiny conversions, not config-folds.
- **Batch-prime low-coupling**: 31 units with <=5 externs — lib/math/* (int_log, reciprocal_div, lcm),
  lib/linear_ranges, lib/win_minmax, lib/memweight, lib/bucket_locks, lib/lwq, lib/memcat_p,
  lib/list_debug, lib/net_utils etc. Pure leaf-computational. Batch conversion 4-8 per wave realistic
  using the wave-4/5 template: per-unit interface oracle + small differential matrices.
- **Mid-coupling small**: 51 units with 6-15 externs — standard small waves, 2-4 per wave.
- **High-coupling small**: 11 units >15 externs — treat as standard solo/pair conversions.

### Batch methodology note

Small units have proportionally LESS differential-harness cost (small state spaces — several are
total functions enumerable exhaustively, e.g. int_log over all 2^32 inputs is feasible in ring-3).
Recommend exhaustive-input validation where input space permits — stronger than oracle sampling.

## 3. Medium-tier note (153 units, 1-4KB)

The medium bulk is where most of the remaining transcription mass sits after Tier-A. Subsystem-affinity
grouping recommended: net (36), drivers (27), fs (25), lib (22), kernel (15), crypto (10), mm (5).
Convert in dependency order within each subsystem cluster (leaf-ward: helpers before their consumers)
to maximize genuine-composition chains. Detailed medium-tier wave planning should follow completion
of Tier-A — premature now since dependency edges shift as conversions land.

## 4. Net-core cluster decomposition (added by mainline analysis)

Unlike the scheduler, net/core has ZERO textual inclusion — every unit is an independent
compilation unit. Structure is hub-and-satellite rather than concatenated:

**Twin hubs**: skbuff (48 sibling-imported exports) and dev (66) — the fundamental data structure
and the device core. rtnetlink is nearly a dev satellite (47 of its 51 internal imports come from dev).
Leaves: neighbour (0 export fanout — pure consumer), datagram (5 internal imports), flow_dissector (1).

Cycles exist (dev ↔ skbuff: 20/4; sock ↔ filter) but per established doctrine cyclic coupling does
not block conversion — ABI boundaries are extern-frozen and oracle-validated per unit.

**Sizes**: dev 52,474b / skbuff 37,493b / filter 48,659b / rtnetlink 34,440b / sock 18,987b /
neighbour 19,970b — each is giant-scale alone; the cluster is ~172KB+ for the big four.

**Recommended conversion order**: warmup leaves first to establish net-composition conventions
(datagram → flow_dissector → neighbour), then skbuff (the data-structure heart — deepest layout
exactness requirements: struct sk_buff shared across the entire stack), then dev, then filter/sock,
rtnetlink last (heaviest consumer benefits from all-genuine composition context).

**Open validation question**: how much does the stress battery actually exercise the net stack?
Loopback-only traffic exercises skbuff/dev/filter partially; rtnetlink needs netlink operations.
Measure before converting — if coverage is thin, the net waves need harness extension (e.g. a
netlink-operation workload in the stress battery) BEFORE conversion starts, since differential+boot
evidence alone is thin for a subsystem this concurrent. Documented as a wave prerequisite.

## 5. Validation-reality stratification (added by mainline config analysis) — REVISES TIER-A ORDERING

Config analysis of the validation kernel (701 enabled options, 1051 unset) reveals several Tier-A/B
units are wired but RUNTIME-INERT in this config — conversion evidence for them would rest almost
entirely on host differential harnesses, with boot/stress providing near-zero execution coverage.

### Confirmed inert or near-inert (REPRIORITIZED DOWN)

- **net core cluster (dev/skbuff/filter/rtnetlink/sock/neighbour ~172KB)**: CONFIG_INET unset,
  CONFIG_UNIX unset — no socket protocol families exist. skbuff data-path (xmit/receive) never runs.
  Partially-live surface: loopback netdevice registers at boot (dev core executes), AF_NETLINK is
  always available under CONFIG_NET — userspace CAN exercise netlink+rtnetlink+skbuff-alloc paths.
  But the deep concurrent data plane is unreachable. Conversion value is semantic-genuineness only.
- **net/core/filter.c (48KB, BPF engine)**: CONFIG_BPF_SYSCALL unset — the bpf() syscall does not
  exist; verifier/JIT paths unreachable from userspace. Near-totally inert.
- **lib/zstd decompressors (73KB combined)**: runtime users (btrfs/squashfs/initramfs-decompression)
  absent or boot-time-only. Verify per-unit; treat as low priority until a runtime consumer exists.

### Confirmed live (HIGH PRIORITY UNCHANGED OR RAISED)

- **kernel/sched quartet**: SMP=y, HOTPLUG_CPU=y, soak exercises scheduling hard (schedyield/schedmutex
  workloads exist). Fully live. NOTE: HIGH_RES_TIMERS/NO_HZ_IDLE unset — tick behavior is simpler;
  conversion lanes must document config-fold scope like wave-19b did for vma.
- **kernel/workqueue (in flight), kernel/rcu/tree**: unconditionally live in SMP.
- **mm/memory, mm/page_alloc, mm/slub**: fully live, hammered by mmapchurn/mempressure.
- **fs/namei+namespace+dcache**: live — procscan/tmpfsio/forkexec exercise heavily.
- **kernel/cgroup**: CGROUPS=y but CGROUP_SCHED unset — core live, sched-integration inert.
- **kernel/events/core (perf)**: PERF_EVENTS=y — live but ZERO soak coverage (no perf workload exists).
  Harness gap noted; perf is observability with lower corruption blast radius — acceptable ordering.

### Revised Tier-A conversion order

1. kernel/sched quartet (serialized internally per section 1)
2. kernel/rcu/tree
3. mm/memory → mm/page_alloc+slub (allocator pair)
4. fs/namei+namespace+dcache (VFS family)
5. kernel/cgroup, kernel/printk, kernel/signal
6. kernel/events/core (consider perf workload harness extension first)
7. net cluster + filter — ONLY after all live subsystems, or if config evolves to enable INET/UNIX
8. zstd decompressors — lowest

### Harness-extension scope revision

The net soak workload scope shrinks to netlink-only (viable: AF_NETLINK always present). INET/UNIX
socket coverage is impossible in this config — a workload emitting skip is correct but low-value.
Decision deferred: netlink-only harness extension is worthwhile only immediately before net waves.

## 6. Tier-B/C liveness scan (mainline, config-heuristic)

Bulk stratification of the 348 tier-B/C production units against config enablers: 231 live-core
(unconditional subsystems), 117 live-conditional, only 3 inert (drivers/net/loopback.c — NETDEVICES
unset, consistent with the inert net cluster; rtc-mc146818-lib, vgacon). Driver-family distribution:
tty 26 (console/serial — BOOT-EXECUTED through printk console and ttyS0), input 18, base 16 (driver
core — boot-executed). Tier-B ordering guidance: drivers/tty+base early (boot execution evidence
exists), drivers/input+hid mid (device-presence-dependent execution), rest by subsystem affinity.
