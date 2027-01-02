# Session-6 Adjudications — wave-24b mm/memory genuine port

## 1. copy_page_range prealloc scan — VERIFIED CORRECT, upstream-exact

Line-by-line comparison against pristine-7.3.7 mm/memory.c:

- `copy_present_page` (memory_copy.rs:559-598) is exact: read prealloc, -EAGAIN
  when null, copy_mc_user_highpage with -EHWPOISON propagation, consume-and-null,
  mark uptodate, exclusive anon rmap, lru, rss[MM_ANONPAGES]++, folio_mk_pte,
  mkdirty+maybe_mkwrite, uffd fold, set_pte_at.
- Batch branch requires null prealloc — identical to upstream line 1231.
- -EAGAIN/-EHWPOISON break-drop-retry protocol with folio_prealloc exact.
- In-loop free of unused prealloc after each successful batch (lines 841-844) —
  the mempolicy-strictness semantics match upstream exactly.
- Oracle scan differences were rustc inlining granularity, not behavioral.

### Real bugs found and fixed during adjudication
1. **MM_FILEPAGES_I was 1 — aliasing MM_ANONPAGES.** Enum truth: MM_FILEPAGES=0.
   File-page rss accounting wrote into the anon slot — rss corruption for every
   file-mapping fork. Fixed to 0 with MM_SHMEMPAGES_I=3 added.
2. **mm_counter_file composition missing.** Upstream counts swapbacked (shmem)
   folios to MM_SHMEMPAGES, not MM_FILEPAGES. Both batch and single-page file
   paths hardcoded the file counter. Implemented folio_test_swapbacked
   (PG_swapbacked = flags bit 17, verified against page-flags.h enum order:
   locked0 writeback1 referenced2 uptodate3 dirty4 lru5 head6 waiters7 active8
   workingset9 owner_priv_1=10 owner_2=11 arch_1=12 reserved13 private14
   private_2=15 reclaim16 swapbacked17) and wired both paths through
   mm_counter_file_mem.

## 2. Fault accounting — IMPLEMENTED (was stubbed)

mm_account_fault_mem is now the exact upstream composition:
- VM_FAULT_RETRY early-out (incomplete faults accounted at completion)
- count_vm_event(PGFAULT) for ALL faults — this_cpu_inc on vm_event_states[0]
  through the %gs per-cpu composition
- VM_FAULT_ERROR early-out (perf/maj/min only for successful faults)
- major = VM_FAULT_MAJOR || FAULT_FLAG_TRIED; current->maj_flt/min_flt++
- regs null check skips perf (GUP paths)
- perf_sw_event composition: perf_swevent_enabled static test then
  __perf_sw_event extern (both oracle-verified undefineds); event ids
  PERF_COUNT_SW_PAGE_FAULTS_MAJ=3 / MIN=2
- AUDIT FLAG: the perf_swevent_enabled read layout is a static-key structure;
  current implementation reads the key word heuristically — needs cross-check
  against jump_label layout in the final audit.

## 3. Export metadata — BYTE-EXACT VERIFIED

- .export_symbol: 21 records × 16 bytes = 0x150 exact; content bytes identical;
  all 21 R_X86_64_64 relocs match oracle names AND offsets; alignment 2**3.
- GPL license map: 9 GPL records at indices 0,9,13,14,16,17,18,19,20 (ASCII
  "GPL\0" at record starts) — byte-exact.

## 4. mmu_gather layout — ORACLE-EMPIRICALLY VERIFIED

Not merely analytic: oracle disassembly shows testb $0x1,0x20(%rbx) (fullmm
bit 0), testb $0x2 (need_flush_all bit 1), testb $0x8 (delayed_rmap bit 3),
testw $0x8f4 (multi-bit cleared-mask), testb $0x88 — all at offset 0x20,
confirming mm@0 batch@8 start@0x10 end@0x18 bitfields@0x20 exactly as used.
CONFIG_MMU_GATHER_PAGE_SIZE absent — no page_size field.

## 5. Integration surface — COMPLETE

All 12 missing cross-unit globals implemented (see commit 7afcc883) plus
__vmf_anon_prepare. Oracle cross-unit global coverage: complete except
statics/DCE. Export records byte-exact. vm_iomap_memory oracle-decoded:
inline validation arithmetic then tail-call into in-unit remap_pfn_range
(oracle jump target 0x50c0 confirms).

## 6. Integrated build environment note

target.json rustc-abi trap: generate_rust_target.rs emits x86-softfloat for
rustc 1.86-1.97 but softfloat for >= 1.98. Building WITHOUT sourcing env.sh
picks rustc 1.95 (rustup default) which generates an incompatible target.json
for the pinned 1.100.1. All builds MUST source env.sh first — the first
integrated attempt failed in another lane's sched crate partly for this
reason. Harness compiles pause until the correct build regenerates
target.json with softfloat.
