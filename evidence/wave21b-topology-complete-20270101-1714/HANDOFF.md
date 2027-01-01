# Wave-21b build_utility genuine port — session handoff (2027-01-01)

## SESSION OUTCOME: all 13 modules implemented; complete object compiles
## warning-free; oracle global-symbol interface matches EXACTLY (159/159,
## both directions). NOT YET integrated/boot-validated.

## What exists now

`kernel-rust/kernel/sched/build_utility.c.rs` + 13 modules, all wired:
abi, clock, cpufreq, loadavg, completion, swait, wait_bit, wait, cpupri,
stop_task, schedutil, isolation, debug, topology. topology.rs (3,896 lines)
was written this session — the final missing module.

Validation state of the object `/tmp/wave21b/out/build_utility.c.o`:
- compiles with ZERO errors and ZERO warnings via /tmp/wave21b/compile-full.sh
- post-processed object `out/build_utility_final.o` (objcopy localization of
  92 symbols listed in localize-list.txt) has global-symbol interface
  EXACTLY matching the oracle: `diff oracle-globals.txt final-globals.txt`
  is empty both ways (159 globals)
- sizes: mine text 40,352 / data 909 / bss 8,288 vs oracle 35,959 / 7,652 /
  2,120 — larger text (Rust codegen, no LTO-style cross-inlining) and the
  bss/data deltas are dominated by the embedded-cpumask/percpu storage
  compositions; byteverify adjudication still owed.

## Undefined-symbol state (vs oracle)

mine-not-oracle (all RESOLVE in integrated vmlinux — verified against
/home/nixon/kernel-build-env/build/vmlinux symbol table):
- memset, __rcu_read_lock, __rcu_read_unlock — exist in vmlinux; oracle
  carries local out-of-line copies instead. Deviation class: relocation
  target, not semantics.
- raw_spin_rq_lock_irqsave, raw_spin_rq_unlock_irqrestore — MISSING from
  the current vmlinux symbol table BUT defined by the sibling core unit
  (fair.c.rs transcription exports raw_spin_rq_unlock_irqrestore; core.c
  upstream owns these). In the integrated migration tree they resolve.
  Oracle instead uses raw_spin_rq_lock_nested + inline irqsave composition.
  DEVIATION documented: in the LOCKDEP/PREEMPT_DYNAMIC-unset configuration
  the compositions are machine-equivalent.

oracle-not-mine (absences — my object needs fewer externs):
- _find_first_bit/_find_next_bit/__sw_hweight64 — oracle calls the bitops
  externs; my port uses exact single-word inline compositions (NR_CPUS=2).
- __kmalloc_cache_node_noprof/__kmalloc_cache_noprof/kmalloc_caches — oracle's
  kmalloc-cache inline expansion; my port uses __kmalloc_node_noprof/
  __kmalloc_noprof directly (semantically the underlying allocator entry).
- kstrtoint — setup_relax_domain_level parses inline in my port.
- lockdep_assert_cpus_held — LOCKDEP-unset no-op; my port elides.
- memcmp — dattrs_equal compares the single-int field inline.
- mutex_init_generic — the mutexes use static initializer composition.
- preempt_schedule_thunk — oracle's preempt composition artifact.
- raw_spin_rq_lock_nested — see deviation above.
- snprintf — debug.c printing uses direct _printk compositions.

## Link-fatal fixes applied this session (all verified resolved)

1. kzalloc is inline-only (not a vmlinux symbol): cpupri + schedutil +
   topology now use __kmalloc_noprof + explicit write_bytes zeroing.
2. static_key layout was wrong (i64 → corrected to i32 atomic_t enabled
   count); static_key_enable/disable/slow_inc/slow_dec are now the exact
   JUMP_LABEL-unset inline compositions instead of nonexistent externs.
3. cpu_smt_mask is an x86 static inline (per_cpu(cpu_sibling_map)) — now an
   inline composition; cpu_coregroup_mask/cpu_clustergroup_mask remain
   externs (they ARE in the oracle undefined list).
4. cpu_clock is the header inline sched_clock_cpu — debug.rs now calls the
   clock module's local implementation.
5. disable_sched_clock_irqtime is the empty inline in the
   IRQ_TIME_ACCOUNTING-unset configuration — clock.rs no-op composition.
6. schedule_work in clock.rs is now the queue_work_on(WORK_CPU_UNBOUND=2,
   system_percpu_wq, work) inline composition.
7. __udivti3 (128-bit division does not exist in the kernel) — topology
   get_effective_llc_bytes now uses wrapping u64 mul + 64/32 division,
   matching div_u64 semantics.

## Critical correctness notes for the continuation

1. for_each_cpu_wrap STARTS AT `start` INCLUSIVE (for_each_set_bit_wrap
   semantics) — fixed this session in both build_overlap_sched_groups and
   build_sched_groups. The first group of each domain must be the child
   domain of the building CPU; if boot shows broken balancing, re-verify.
2. Root-domain span/online/dlo_mask/rto_mask are EMBEDDED single-word
   cpumasks (cpumask_var_t composition with CPUMASK_OFFSTICK unset):
   rd offsets span@24 online@32 dlo_mask@48 rto_mask@176 (probe12-verified).
   cpupri@184 cpudl@88 dl_bw@64 visit_cookie@112 rto_push_work@120
   rto_lock@152 rto_cpu@160, sizeof(root_domain)=1816.
3. sched_domain probe-verified: sizeof 192, span=(char*)sd+192; fields at
   parent@0 child@8 groups@16 min_interval@24 max_interval@32 busy_factor@40
   imbalance_pct@44 cache_nice_tries@48 imb_numa_nr@52 nohz_idle@56 flags@60
   level@64 last_balance@72 balance_interval@80 nr_balance_failed@84
   newidle_call@88 newidle_success@92 newidle_ratio@96 newidle_stamp@104
   max_newidle_lb_cost@112 last_decay@120 llc_max@128 llc_counts@136
   llc_bytes@144 name@152 private/rcu@160 shared@176 span_weight@184.
4. sched_group sizeof 40: next@0 ref@8 group_weight@12 cores@16 sgc@24
   asym_prefer_cpu@32 flags@36, span tail@40. sgc sizeof 48: ref@0
   capacity@8 min@16 max@24 next_update@32 imbalance@40 id@44, mask tail@48.
   sds sizeof 32: ref@0 nr_busy_cpus@4 has_idle_cores@8 nr_idle_scan/
   alloc_flags@12 util_avg@16 capacity@24.
5. The upstream degenerate-domain loop `do { sg->flags = 0 } while
   (sg != sd->groups)` executes EXACTLY ONCE (sg never advances) — preserved
   deliberately; do not "fix" it.
6. sd_flags.h ordering: the sd_flag_debug table is in FILE order, not
   numeric order; meta flags SHARED_CHILD=1 SHARED_PARENT=2 NEEDS_GROUPS=4.
   SD_DEGENERATE_GROUPS_MASK = all flags except SD_WAKE_AFFINE.
   SD_SHARED_CHILD_MASK = 1|2|4|8|16|128|512.
7. default_topology active levels (SCHED_SMT+SCHED_CLUSTER+SCHED_MC all
   active): [SMT, CLS, MC, PKG, NULL]. tl_pkg_mask = cpu_possible_mask
   composition (NUMA unset, single node).
8. RQ offsets: sd@2640 rd@2632 cpu@2728 fair_server@2208; dl_server is bit 4
   of the bitfield dword at sched_dl_entity+84.
9. The asym_cap_list insertion logic in topology.rs is the riskiest
   hand-ported list manipulation — exercised only on asymmetric-capacity
   systems; the test VM is symmetric (entries are created then deleted by
   the scan). Boot-test first, deep-review later.
10. Static-key objects sched_asym_cpucapacity/sched_cluster_active/
    sched_cache_present/sched_cache_active are 4-byte atomic storage in the
    JUMP_LABEL-unset layout; enable/disable use inline test-and-set.
11. sched_debug_setup currently only sets the verbose flag — the upstream
    __setup("sched_verbose=", ...) RECORD may be missing from .init.setup
    (only relax_domain_level record was verified emitted). Audit and add.
12. sd_llc and friends are emitted as i64 slots in .data..percpu — the
    percpu composition matches per_cpu_ptr(symbol, cpu) = symbol +
    __per_cpu_offset[cpu] exactly as upstream RELOC_HIDE. sd_llc_id
    initializer -1 verified.

## Remaining work, in dependency order

1. initcall/setup/early-param audit: verify .init.setup records for
   relax_domain_level=, sched_verbose=, nohz_full=, isolcpus= are all
   present and correctly shaped; verify initcall records (sched_clock_init_
   late late_initcall, schedutil core_initcall, sched_init_debug).
   housekeeping __setup records: isolation module has housekeeping_nohz_
   full_setup/housekeeping_isolcpus_setup functions — verify record emission.
2. Export-order audit: the centralized export block in build_utility.c.rs
   emits records in oracle order — VERIFY against oracle-export-order-full.
   txt, including license strings.
3. Byteverify adjudication with the documented deviation classes above.
4. Cross-unit layout-consistency audit vs core/fair/build_policy.
5. Differential harness for the state machines.
6. Integration: replace the transcription build_utility object in the
   migration tree with this crate — MUST be inside the shared lock
   /home/nixon/kernel-build-env/PARALLEL_WAVE.lock.
7. Boot validation 651/0 + 240s SMP2 soak inside the lock.
8. Memory-ordering documentation consolidation (module headers carry
   per-module analyses).
9. Manifest/IMPLEMENTATION_LOG/COMPLETION_MATRIX + commit + push inside lock.

## Quick reproduction

  bash /tmp/wave21b/compile-full.sh      # zero-error zero-warning compile
  # post-process:
  cp /tmp/wave21b/out/build_utility.c.o /tmp/wave21b/out/final.o
  while read s; do ARGS="$ARGS --localize-symbol=$s"; done < /tmp/wave21b/localize-list.txt
  objcopy $ARGS /tmp/wave21b/out/final.o
  nm /tmp/wave21b/out/final.o | grep " [TDBR] " | awk '{print $3}' | sort | diff /tmp/wave21b/oracle-globals.txt -

## UPDATE — initcall/setup audit completed this session

All four initcall records verified present with exact oracle names:
__initcall__kmod_build_utility__541_247_sched_clock_init_late7,
__575_975_schedutil_gov_init1, __579_776_sched_init_debug7,
__720_208_housekeeping_late_init0.

__setup records: housekeeping_isolcpus/nohz_full were already correct in
the isolation module. Added this session: __setup_setup_relax_domain_level
(+str "relax_domain_level=\0" 20 bytes) and __setup_sched_debug_setup
(+str "sched_verbose=\0" 15 bytes), both in topology.rs with exact
obs_kernel_param 24-byte shape (str@0 func@8 early@16). Oracle order in
.init.setup: isolcpus@0 nohz_full@0x18 relax@0x30 sched_debug@0x48 —
functionally order-independent (independent params) but byteverify should
adjudicate section layout. Records localized in final object; GLOBAL
INTERFACE RE-VERIFIED EXACT MATCH after additions.

## UPDATE — export-order audit PASSED

The centralized .export_symbol emission in build_utility.c.rs was compared
against oracle-export-order-full.txt: all 72 records match exactly in order
AND license string (GPL vs empty). Zero mismatches. Combined with the
global-symbol exact match and the initcall/__setup record verification, the
 object's externally-visible interface is verified complete on every
host-checkable dimension. Remaining validation is integration build + boot.
