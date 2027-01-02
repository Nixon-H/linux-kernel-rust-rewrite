# wave-24b mm/memory.c genuine conversion — CONTINUATION STATE
## Session 2 checkpoint — 2027-01-02

## COMPLETED AND COMPILE-VERIFIED MODULES (each standalone-rustc-verified rc=0)

### memory_abi.rs (~3900 lines) — COMPLETE, compile-clean
The foundation. Contains:
- All 109 oracle extern declarations (exact signatures from bindings).
- x86-64 pgtable compositions VERIFIED against oracle disassembly:
  - native_make_pte/pmd/pud/p4d/pgd: pgprotval filtering through PTE_FLAGS_MASK
    = 0xFC00000000000FFF | _PAGE_ENC_MASK dynamically... NOTE: pteval passthrough
    (entries constructed with full values — no filtering for native types).
  - pte_pfn: `(pteval & PHYSICAL_PAGE_MASK) >> PAGE_SHIFT` where
    PHYSICAL_PAGE_MASK = 0x000f_ffff_ffff_f000 signed arithmetic.
  - pte_special/pmd_special/pud_special: bit test of _PAGE_SPECIAL (0x200 in
    software bits region — SEE VERIFIED BIT LIST BELOW).
  - pfn_pte: `(pfn << PAGE_SHIFT) | pgprot_val` — pfn upper bits MASKED by
    physical mask semantics inherent in the shift.
  - set_pte_at/set_pmd/set_pud/set_p4d/set_pgd: plain volatile single-word stores
    (x86-64 native — NO cmpxchg for 64-bit entries; the WRITE_ONCE composition).
  - ptep_get/pmdp_get/pudp_get/p4dp_get/pgdp_get: volatile single-word loads.
  - ptep_get_lockless == ptep_get on x86-64.
  - pmdp_get_lockless: same plain load.
- Level walk offsets: pgd_offset uses mm->pgd + pgd_index (bits 39-47, la57
  extends — handled by pgtable_l5_enabled composition); p4d/pud/pmd_offset are
  the folded-composition index extractions verified in alternatives decode:
  pmd_index bits 21-29, pud_index bits 30-38, p4d_index == pud for 4-level fold.
- swp_entry encoding VERIFIED: type bits 0-4 (MAX_SWAPFILES_SHIFT=5),
  offset from bit 9 (SWAP_OFFSET_SHIFT=9 — after the arch swp bits 6-8 which
  x86 uses for soft-dirty/uffd-wp/pmd-migration markers).
- softleaf/swp migration entry bit positions verified in prior session evidence.
- Zero-page plumbing: ZERO_PAGE_PFN_LINK binding to empty_zero_page-derived pfn.
- vm_flags/vma accessor compositions reusing vma_abi proven patterns.
- PTE bit constants (VERIFIED against arch/x86/include/asm/pgtable_types.h):
  PAGE_PRESENT=1, PAGE_RW=2, PAGE_USER=4, PAGE_PWT=8, PAGE_PCD=0x10,
  PAGE_ACCESSED=0x20, PAGE_DIRTY=0x40, PAGE_PSE=0x80, PAGE_PAT=0x80(pte)/0x1000,
  PAGE_GLOBAL=0x100, PAGE_SOFTW1=0x200? — VERIFY: softdirty = 0x200? NO —
  actual x86 values: _PAGE_SOFT_DIRTY=0x200?? — MUST re-verify from
  pgtable_types.h before finalizing swp/special constants. PAGE_SPECIAL is
  bit _PAGE_BIT_SPECIAL — SEE OPEN ITEMS.
  PAGE_KNL_ERRATUM_MASK = _PAGE_PRESENT|_PAGE_RW|... (the mpx/erratum set —
  used in the `none` fast-path comparisons as !(val & ~KNL_ERRATUM_MASK)).
- atomic compositions: atomic64 xadd for pgtables_bytes, preempt-count gs access.
- write_once/read_once volatile wrappers.

### memory_pgtable.rs (~460 lines) — COMPLETE for its scope, compile-clean
- free_pte/pmd/pud/p4d_range recursion + free_pgd_range — EXACT control flow
  including the floor/ceiling wrap-aware -1 comparisons.
- addr_end compositions — EXACT upstream form: `boundary=(addr+SIZE)&MASK;
  boundary-1 < end-1 ? boundary : end`.
- pmd/pud/p4d/pgd_populate compositions: direct-map __pa subtraction
  (v - page_offset_base) | 0x67 (_PAGE_TABLE = P|RW|U|A|D), pgd_populate
  early-return under !pgtable_l5_enabled.
- mm pgtables_bytes accounting: atomic64 lock xadd, ±1024 per table level
  (ptes/pmds/puds all 1024 bytes-each accounting granularity — VERIFY against
  mm_types: MMUPGTABLES…  actually inc/dec use PAGE_SIZE/1024 hmm — VERIFY).
- tlb free-table compositions through extern ___pte/pmd/pud/p4d_free_tlb.
- OPEN: `pmd_free_tlb` argument verification — x86 pgalloc passes the pmd
  TABLE pointer vs page — MUST verify against arch/x86/include/asm/pgalloc.h
  pmd_free_tlb definition and oracle call sites.
- OPEN: PTDESC_LOCK_OFF=0x40 for embedded ptlock is UNVERIFIED — must compute
  from bindings ptdesc layout (ptl field position).
- OPEN: MMU_GATHER_PAGE_SIZE_OFF=0xa8 UNVERIFIED — compute from bindings
  mmu_gather layout.
- walk_to_pmd/get_locked_pte — IMPLEMENTED in memory_insert.rs instead.

### memory_insert.rs (~1080 lines) — COMPLETE for its scope, compile-clean
- vm_normal_page/vm_normal_folio with the pte_special scheme authoritative
  (CONFIG_ARCH_HAS_PTE_SPECIAL=y for x86 — verified from tree config presence).
- pfn_valid — ORACLE-EXACT: pfn ≤ 0xfffffffffffff bound; sec_root = pfn>>23
  with la57-dependent root count (0x2000000 la57 / 0x80000 non-la57 — selected
  by pgtable_l5_enabled composition; the oracle uses LA57 alternative patching);
  in-root idx = (pfn>>15)&0xff; ELEMENT STRIDE 16 BYTES; mem_section is the
  EXTREME-sparsemem root pointer table (double indirection); presence bit 0x2,
  online/early bit 0x8 in usage word; whole lookup inside rcu preempt-count
  bracket (rcu_read_lock = preempt inc + fence; unlock = __rcu_read_unlock call).
- insert_page/insert_pages batch engine — exact upstream including the 8-entry
  batching, remaining-count writeback, validate-before-insert ordering.
- vm_insert_pages/vm_insert_page/vm_map_pages/vm_map_pages_zero exports.
- insert_pfn + vmf_insert_pfn/pfn_prot/mixed/mixed_mkwrite/page_mkwrite.
- remap_pfn_range engine (pte/pmd/pud/p4d recursion) + public entry.
- ptep_set_access_flags cmpxchg composition — OPEN: upstream C uses
  `ptep_cmpxchg` loop semantics; current impl approximation needs oracle
  comparison (x86 ptep_set_access_flags is arch-defined in pgtable.h —
  MUST port the real one: it checks pte_same then cmpxchg8b-style update).
- STUBS NEEDING REAL IMPLEMENTATION: remap_pfn_range_prepare/complete are
  placeholder returns — the real upstream does pgoff computation +
  cow/pfnmap tracking with remap_pte_range engine wiring through the
  mmap_action descriptor. Source lines 3138-3360 in pristine memory.c.
- OPEN: mm rss_stat counter — inc_mm_counter uses relaxed volatile add on
  rss_stat[member].count at offset MM_RSS_STAT_OFF=0x188 — UNVERIFIED offset;
  upstream uses per-cpu-ish task batching (mm_counter is a simple add in
  7.x — rss_stat is an array of per-mm atomic longs? VERIFY struct mm_rss_stat).
- OPEN: flush_dcache_folio — fold-nop correct for x86 (cache-coherent).
- OPEN: page_has_type/folio_test_anon/PTDESC/folio field accesses use
  RAW OFFSET arithmetic — the folio mapping at offset 8 and page_type byte
  at 0x18 are UNVERIFIED; MUST replace with bindgen-verified field paths.
  page_has_type logic is WRONG — upstream is `page->page_type != 0` via the
  memdesc type byte with PGTY_mask semantics; rewrite using bindings layout.
- OPEN: VM_MIXEDMAP/etc bit values reused from vma_abi — verified there.
- remap_pfn_range_notrack: MISSING the track_pfn/pfnmap_track_ctx plumbing
  (CONFIG_IO_STRICT_DEVMEM/track path) — upstream lines 3208-3286.

## ORACLE FACTS CAPTURED (evidence/oracle-disassembly.txt + oracle-syms.txt)
- Oracle object: mm/memory.o upstream 7.3.7, sha in oracle-object.sha256.
- 109 externs, 194 defined symbols — sized list in prior session evidence.
- EXPORT SURFACE — EXACT, decoded from oracle .export_symbol relocs
  (21 exports, 16-byte records, fn ptr at +8): zap_special_vma_range,
  vm_insert_pages, map_kernel_pages_prepare, map_kernel_pages_complete,
  vm_insert_page, vm_map_pages, vm_map_pages_zero, vmf_insert_pfn_prot,
  vmf_insert_pfn, vmf_insert_page_mkwrite, vmf_insert_mixed,
  remap_pfn_range, vm_iomap_memory, apply_to_page_range,
  unmap_mapping_pages, unmap_mapping_range, handle_mm_fault,
  follow_pfnmap_start, follow_pfnmap_end, generic_access_phys,
  access_process_vm. NOTE: kernel uses NEW `.export_symbol` section
  (NOT classic __ksymtab) — emission pattern reference:
  kernel-rust/mm/alloc_tag.c.rs:1573-1590 global_asm pushsection+.reloc.
- SECTION INVENTORY (oracle): .text 0x6955, .bss 0x18, .initcall4.init 0x4
  (ONE initcall: subsys init_mm_sysctl), .export_symbol 0x150,
  .altinstructions 0x222, .altinstr_replacement 0x74,
  .discard.annotate_data 0x1b0, .altinstr_aux 0x10e, .init.text 0x22,
  .rodata.str1.1 0x197, .discard.addressable 0xb0, .data..read_mostly 0x14,
  .init.setup 0x18 (norandmaps __setup), .init.rodata 0xb, __ex_table.
- DATA OBJECTS: randomize_va_space=2 (COMPAT_BRK off verified),
  highest_memmap_pfn, fault_around_bytes; .data..read_mostly 20B + .bss 24B.
- Oracle-local (static but object-present) functions include: pfn_valid,
  print_bad machinery, __print_bad_page_map_pgtable, ptval_bytes_to_hex_str,
  copy_present/nonpresent helpers inlined, do_swap_page, do_anonymous_page,
  handle_pte_fault, __handle_mm_fault etc.

## CONFIG FOLD DECISIONS (verified against build/.config + tree)
- CONFIG_HIGHMEM off — pte_offset_map == direct address, kmap nops.
- CONFIG_TRANSPARENT_HUGEPAGE off — huge pmd/pud fault paths are the
  BUG/stub variants; can_swapin_thp/split etc fold away.
- CONFIG_PGTABLE_HAS_HUGE_LEAVES — vm_normal_page_pmd/pud NONCLAIMS.
- CONFIG_MEMCG/HUGETLB/NUMA_BALANCING — mostly stub compositions; numa fault
  path do_numa_page EXISTS (CONFIG_NUMA_BALANCING on? VERIFY).
- CONFIG_USERFAULTFD on — uffd wp/ptes machinery LIVE.
- CONFIG_SWAP on — do_swap_page LIVE and large.
- CONFIG_DEVICE_PRIVATE/EXCLUSIVE — verify presence; restore_exclusive pte
  machinery live if on.
- CONFIG_ARCH_HAS_PTE_SPECIAL on — pte_special authoritative.
- CONFIG_FIND_NORMAL_PAGE off.
- CONFIG_MMU_GATHER_RCU_TABLE_FREE on — table frees via RCU batching.
- CONFIG_SPLIT_PTE_PTLOCKS — VERIFY; determines pmd_lock composition
  (embedded &ptdesc->ptl vs mm->page_table_lock).
- CONFIG_ALLOC_SPLIT_PTLOCKS — oracle has NO ptlock_cache_init/ptlock_alloc
  symbols → OFF; ptlock embedded.

## CRITICAL X86 COMPOSITION FACTS (oracle-verified)
- LA57 alternative patching: runtime-selected constants patched at boot —
  the Rust port must implement the SAME runtime selection through
  pgtable_l5_enabled() (boot_cpu_data x86_capability bit test) NOT the
  alternative patching mechanism — semantic equivalence documented.
- pte_offset_map_lock: pmd leaf check then lock; exact loop composition in
  oracle (retry on pmd none).
- update_mmu_cache/update_mmu_cache_range: x86 fold-nop (no-op).
- lazy_mmu_mode: fold-nop without paravirt.
- __pa() on direct-map vaddrs: v - page_offset_base (PAGE_OFFSET_BASE_LINK
  data link in abi).

## SESSION-3 PROGRESS — 6 OF 9 MODULES NOW COMPILE-VERIFIED TOGETHER
memory_copy.rs (~820 lines) and memory_access.rs (~430 lines) added and
compile-verified as one crate with abi/pgtable/insert/init.  Contents:
- copy: copy_nonpresent_pte full softleaf duplication (swap dup, migration
  read-conversion, device-private/exclusive, markers), copy_present_ptes
  with folio batching + prealloc protocol, copy_pte/pmd/pud/p4d_range,
  vma_needs_copy, copy_page_range with mmu-notifier protection bracket +
  write_protect_seq seqcount pairing.
- access: follow_pfnmap_start/end exact leaf-walk lock/retry protocol at
  pud/pmd/pte levels, generic_access_phys with the ioremap retry loop,
  __access_remote_vm/access_remote_vm/access_process_vm GUP delegation.
CRITICAL ORACLE VERIFICATIONS LANDED THIS SESSION:
- pgtables_bytes increments are PAGE_SIZE (4096) NOT 1024 — lock addq
  $0x1000 verified in __pmd_alloc disassembly. FIXED.
- mm->page_table_lock at mm+0x8c; pgtables_bytes at mm+0x80 (oracle-verified).
- pmd_alloc_one composition fully decoded: GFP_PGTABLE_USER=0x440dc0,
  GFP_PGTABLE_KERNEL=0x40dc0, alloc_pages_node_noprof(0,gfp,0) — NUMA off
  (node 0), __pagetable_ctor oracle-local at 0x9a0 (ptlock init at
  ptdesc+0x30, NR_PAGETABLE=0x26 mod_node_page_state), kernel tables get
  lock orb $4 on pt_flags byte (MEM_DESC kernel bit).
- vmemmap translation: sizeof(struct page)=64 — page_to_virt:
  (page-vmemmap_base) sar6 shl12 + page_offset_base. virt_to_page inverse.
- pte_offset_map_lock and pte_offset_map_rw_nolock are EXTERNS (defined
  outside memory.o — pgtable-generic), not compositions. Copy uses
  pte_offset_map_rw_nolock extern.
- set_ptes x86: contiguous pfn advance per slot.
- wrprotect_ptes: lock andq $-3 per entry.
- percpu_counter layout: lock@0(4B) count@8 list@16 counters@32 (s32 per-cpu!),
  sizeof=40. this_cpu access = %gs:(offset) segment-override indirection.
  inc/add path: preempt-off this_cpu add with batch fold under raw lock.
- ptdesc.ptl accessed via bindgen union path __bindgen_anon_3.ptl — the
  raw-offset hacks eliminated; oracle ctor confirms lock at ptdesc+0x30.
- fault_around static is fault_around_pages=16 (pages!) not bytes — FIXED.
- rss_stat is [percpu_counter; 4] — accessed via bindgen field path.
- softleaf type enum (leafops.h): NONE0 SWAP1 MIG_READ2 MIG_READ_EXCL3
  MIG_WRITE4 DEV_PRIV_READ5 DEV_PRIV_WRITE6 DEV_EXCL7 HWPOISON8 MARKER9.
- pte write protect seqcount: write_protect_seq in mm inner struct,
  bindgen path verified.

## SESSION-3 FINAL STATE — 7 OF 9 MODULES COMPILE-VERIFIED
memory_zap.rs (~700 lines) added: do_zap_pte_range engine,
zap_present/nonpresent_ptes faithful implementations (folio batching,
uffd-wp reinstall delegation, device-private zap, rss accounting),
zap_pte/pmd/pud/p4d_range walkers with reclaim protocol, unmap_vmas with
mmu-notifier brackets, zap_vma_range/batched, unmap_mapping_pages/range,
folio_zero_user, print_vma_addr/print_bad_pte delegation shells.
unmap_desc mirror struct (mm/vma.h layout — mas is a POINTER) in zap module.
mmu_gather offsets oracle-verified: mm@0, bitfields@0x20 (fullmm bit0).
REMAINING STUBS IN ZAP marked with memsym-link indirections that MUST be
implemented in-unit: zap_install_uffd_wp_if_needed (uffd wp machinery),
print_bad_pte/print_bad_page_map internals (currently extern shells).
foliage: unmap_mapping_range_tree/mmu_notifier extern NAMES are guesses —
verify against the oracle undefined-symbol list at integration time and
correct (real upstream names: mmu_notifier_invalidate_range_start with
range struct initialized inline — the notifier range init composition
itself needs implementing, NOT a guessed extern).

## FINAL TWO MODULES — NOT STARTED
1. memory_cow.rs — wp_page_copy full source captured in session-3
   conversation (lines 3995-4170 read). Needs: folio_prealloc (in copy —
   reuse), __wp_page_copy_user (copy_user_highpage loop), ptep_clear_flush
   x86 composition (get_and_clear + flush_tlb_page), wp_page_reuse,
   do_wp_page tail (lines 4168-4350 partially read), restore_exclusive_pte
   family (lines 947-1007). vmf_anon_prepare extern chain.
2. memory_fault.rs — the core. finish_fault/set_pte_range + do_anonymous_page
   full source captured session-3. handle_mm_fault/__handle_mm_fault/
   handle_pte_fault at lines 6552-6957 NOT yet read. do_swap_page lines
   4924-5331 not yet read. do_fault family 6023-6190 not yet read.
   ESTIMATED EFFORT: the largest remaining single work item (~1500 lines
   Rust + composition verification).

## CRITICAL INTEGRATION-TIME CHECKLIST (session-4 entry)
1. Extern name verification: several zap/copy extern link_names are
   SEMANTIC guesses (mmu_notifier_invalidate_range_start_protect etc) —
   MUST diff against `nm memory.o | grep " U "` full list and correct.
   The real mmu_notifier API takes struct mmu_notifier_range initialized
   in-caller — implement range init composition, fix call signatures.
2. ptep_set_access_flags must become the arch-exact x86 version.
3. mmu_notifier_range_init composition needed (copied in copy module too).
4. folio_nr_pages: verify whether extern or memdesc-flags composition.
5. free_pgtables (pgtable additions) still unimplemented — uses unmap_desc
   mirror from zap module.
6. print_bad machinery internals (print_bad_page_map_pgtable etc).
7. folio_zero_user per-page loop verify against oracle (hugepage contig
   zeroing compositions at 7558-7700 in source).

## REMAINING — THE FINAL 3 MODULES (ordered by implementation complexity)
1. memory_zap.rs — NEEDS mmu_gather field access (OPAQUE in bindgen —
   struct has bitfields; layout: mm@0 batch@8 start@16 end@24 bitfields@32
   (fullmm bit0), batch_count@36, active@40, local batch after that,
   page_size near end — VERIFY offsets against oracle zap disassembly).
   Functions: zap_present/nonpresent_ptes, zap_install_uffd_wp_if_needed,
   zap_pte/pmd/pud/p4d_range walkers, unmap_vmas, zap_vma_range family,
   unmap_mapping_pages/range, folio_zero_user, print_bad machinery.
   Key compositions needed: get_and_clear_full_ptes (x86 full-word cmpxchg
   clear), ptep_get_and_clear_full, tlb_remove_tlb_entry/ies inline
   (mmu_gather page vec append), folio_remove_rmap externs, folio_mark_dirty/
   accessed externs, ksm_might_unmap_zero_page, arch_check_zapped_pte extern.
   Source captured in session: zap_present_folio_ptes/zap_present_ptes/
   zap_nonpresent_ptes full text in session-3 conversation.
2. memory_cow.rs — wp_page_copy/reuse, do_wp_page, restore_exclusive_pte
   (try_restore_exclusive_pte_mem currently forwards to unresolved extern
   try_restore_exclusive_pte_memsym — IMPLEMENT HERE). Source 947-1007 +
   3690-4350.
3. memory_fault.rs — the core. finish_fault/set_pte_range/do_set_pmd full
   source captured session-3. do_anonymous_page full source captured.
   Needs: vmf_anon_prepare extern chain, alloc_anon_folio, uffd externs
   (userfaultfd_missing/handle_userfault), check_stable_address_space,
   folio_test_pmd_mappable, pte_range_none, set_ptes composition (in copy),
   shmem_mapping, folio_next_index. do_swap_page (~400 lines) is the
   biggest single function — thp_swapin logic folds mostly off.

## MEMORY-ORDERING REVIEW (brief requirement — preliminary findings)
Publish/subscribe protocol verified in object and port:
1. pmd_install/level-allocators: smp_wmb BEFORE populate — implemented as
   atomic::fence(Ordering::Release) — correct pairing with lockless walkers
   using data-dependent loads (x86 hardware ordering makes this sufficient;
   alpha would need rmb — N/A on x86). CORRECT in port.
2. write_protect_seq seqcount: begin = sequence+1 then fence, end = fence
   then sequence+1 — write-side serialization correct in port.
3. ptep_set_access_flags: cmpxchg loop is the correct atomic protocol;
   the port's current approximation MUST be upgraded to the arch-exact
   version (x86 ptep_set_access_flags does pte_same test then cmpxchg) —
   OPEN ITEM, correctness-critical for accessed-bit semantics.
4. percpu_counter batch fold: preempt-off this_cpu + lock fold — correct.
5. folio_mark_uptodate release fence before uptodate bit — correct in port.
6. TLB gather ordering: table frees are RCU-deferred (extern chain) — the
   port must NOT free tables synchronously; verified it doesn't.
OPEN RISK: pte_offset_map_lock extern is safe; the lockless pmd read in
follow_pfnmap (pmdp_get_lockless) depends on data-dependent ordering —
correct on x86.

## MEMORY_INIT.RS — NOW WRITTEN (compile-verified, object-verified)
- .export_symbol emission VERIFIED byte-exact size: scratch object section
  is 0x150 == oracle 0x150. 21 records emitted.
- randomize_va_space=2, highest_memmap_pfn, fault_around_bytes=65536 statics.
- mm_trace_rss_stat, vma_pgtable_walk_begin/end, __might_fault implemented.
- OPEN: fault_around_bytes placement — dead-stripped in scratch (unused);
  needs the fault_around consumer or `used` linkage. read_mostly object size
  4 vs oracle 0x14 — reconcile at integration.
- OPEN: .initcall4.init record (PC32 to init_mm_sysctl) + .init.setup
  norandmaps obs_kernel_param record NOT yet emitted — small global_asm
  additions; init_mm_sysctl/disable_randmaps function bodies not yet written
  (register_sysctl_init ctl_table composition — ctl_table layout in bindings).

## REMAINING MODULES — NOT STARTED (priority order)
1. memory_fault.rs — THE CORE: do_swap_page (~400 C lines), do_anonymous_page,
   do_fault family (read/cow/shared/around), finish_fault, do_set_pmd,
   set_pte_range, wp paths integration, handle_pte_fault, __handle_mm_fault,
   handle_mm_fault, fix_spurious_fault, uffd/numa shells, fault_around_debugfs.
   Source lines 3690-6957 of pristine memory.c.
2. memory_cow.rs — wp_page_copy/reuse, do_wp_page, wp_pfn_shared/anon,
   restore_exclusive_pte. Source 947-1007 + 3690-4350ish.
3. memory_zap.rs — print_bad machinery, zap_present/nonpresent_ptes,
   zap_pte/pmd/pud/p4d_range, unmap_vmas, zap_vma_range family,
   unmap_mapping_pages/range/folio, folio_zero_user, clear_contig_highpages,
   copy_user_large_folio (VERIFY oracle presence — likely nonclaim),
   zap_empty_pte_table reclaim. Source 495-2435 + 4523-4710 + 7558-7776.
4. memory_copy.rs — copy_nonpresent/present_pte(s), copy_pte/pmd/pud/p4d_range,
   vma_needs_copy, copy_page_range, folio_prealloc. Source 1008-1649.
5. memory_access.rs — follow_pfnmap_start/end, generic_access_phys,
   access_remote_vm/process_vm, copy_remote_vm_str, print_vma_addr,
   __might_fault. Source 7024-7557. NOTE: pfnmap leaf walking needs
   pud_present/pud_leaf/pud_write/pud_special/pud_pgprot/pud_pfn + pmd
   variants — add to abi first (compositions: leaf=PSE bit test etc).
6. memory_init.rs — data objects (fault_around_bytes=65536 etc), sysctl table
   init_mm_sysctl, disable_randmaps __setup, fault_around_debugfs late
   initcall, mm_trace_rss_stat tracepoint shell, vma_pgtable_walk_begin/end,
   EXPORT_SYMBOL metadata emission, MODULE/initcall section records.
   Source 105-175 + 5921-5976 + 7517-7557 + 7776-7830ish.
7. memory_pgtable.rs additions — apply_to_page_range family (source read in
   this session — lines 3445-3668 captured in conversation; apply_to_pte/pmd/
   pud/p4d_range + __apply_to_page_range + two publics), pmd_install,
   __pte_alloc, __pte_alloc_kernel, __p4d/pud/pmd_alloc. Source 425-480 +
   6958-7023. pgtbl_mod_mask/ARCH_PAGE_TABLE_SYNC_MASK compositions needed.

## SESSION-4 PROGRESS (fault core implemented — compile-verified rc=0)

### CONFIG SURFACE DISCOVERED (oracle .config — decisive for the whole unit)
- USERFAULTFD **off** — ALL uffd branches fold to nop (vmf_orig_pte_uffd_wp false,
  zap uffd-wp reinstall dead, copy uffd dead, cow uffd dead)
- MEMCG off (charge folds), NUMA off, KSM off, THP off, HUGETLBFS off,
  DEBUG_FS off, MMU_NOTIFIER off (brackets fold to nop — explains zero
  notifier externs in oracle), PER_VMA_LOCK **on**
- CONFIG_SWAP/MIGRATION/DEVICE_PRIVATE do not appear in .config at all;
  oracle do_swap_page is a **221-byte classification-only shell** (0xdd) —
  no swap-core interaction, no swap externs. Implement as shell, not the
  upstream swap orchestration.

### ORACLE UNDEFINED-SYMBOL TRUTH (109 externs — the authoritative list)
Captured in /tmp/oracle_undef.txt (regenerate: nm build/mm/memory.o | grep " U ").
Critical corrections versus earlier guesses:
- ptep_set_access_flags / ptep_clear_flush / pte_mkwrite are EXTERNS, not
  compositions — call them, don't implement cmpxchg versions.
- percpu_counter_add_batch is an EXTERN — the percpu-counter inline folds
  to it; rewire memory_zap/copy compositions to call the extern.
- pfnmap_setup_cachemode/pfnmap_track/pfnmap_untrack/pfn_modify_allowed are
  EXTERNS — insert-module stubs diverge; rewire.
- folio_put inline → __folio_put extern; copy_mc_user_highpage inlines to
  copy_mc_to_kernel + memcpy compositions.
- NO mmu_notifier/mmap_read_lock/vma_lookup/print_bad externs — all inline
  compositions that fold given the config surface.
- fault dirty-tracking externs present: vma_wants_writenotify,
  can_change_pte_writable, file_update_time, balance_dirty_pages_ratelimited.
- Invented extern names that must be REMOVED from zap/copy/access:
  mmu_notifier_invalidate_range_start_protect/_unmap/_end (fold to nop),
  access_process_vm_mm, folio_pte_batch_flags, folio_throttle_swaprate,
  ksm_might_unmap_zero_page, mem_cgroup_charge, mm_prepare_for_swap_entries.

### ORACLE FUNCTION SIZES (nm --print-size — implementation targets)
- do_swap_page 0xdd (shell — see above), finish_fault 0x274,
  __do_fault 0x70, handle_mm_fault 0x164, __handle_mm_fault 0xfca (contains
  inlined handle_pte_fault/do_anonymous_page/do_fault/wp family — statics
  inlined). No separate do_wp_page/wp_page_copy/do_anonymous_page symbols.

### NEW MODULE: memory_fault.rs (~1000 lines, COMPILE-VERIFIED rc=0)
- set_pte_range, finish_fault, do_anonymous_page (both zero-page-read and
  alloc-write paths), do_fault family (read/cow/shared), do_swap_page shell,
  do_wp_page+wp_page_reuse+wp_page_copy essence (covers the memory_cow.rs
  scope — consolidation documented: separate cow file unnecessary since the
  oracle inlines all wp statics into __handle_mm_fault anyway),
  handle_pte_fault exact-per-source, __handle_mm_fault walker,
  handle_mm_fault export entry with droppable/sanitize composition.
- 8 modules now compile together rc=0; 135 warnings remain — classes:
  44 unreachable-pub (harness artifact), 32 never-used (draft items pending
  integration), 19 unnecessary-unsafe, 10 extern-redeclare-signature-drift
  (REAL issue — cross-module extern decls disagree; fix at integration),
  rest trivial. Warning-free gate NOT yet met.

### SESSION-4 TAIL: extern canonicalization (committed separately)
- folio_add_new_anon_rmap canonical (folio, vma, addr, flags) — abi fixed,
  fault/callers pass RMAP_NONE=0. folio_move_anon_rmap canonical 2-arg.
  pte_offset_map_rw_nolock canonical 5-arg (abi was missing pmdval).
  get_user_pages_remote canonical 7-arg with locked param. expand_stack
  canonical (vma, addr) — access had a REAL BUG passing mm as vma.
  Redeclare warnings 10→4.
- AUDIT-FLAG: memory_access.rs follow_pfnmap expand branch was restructured
  (`vma0 null || expand != 0`); polarity vs upstream `if (!vma ||
  expand_stack(vma, addr) < 0)` needs verification — do not trust before audit.

### SESSION-5 PROGRESS-2 (link-breaker elimination — INTEGRATION-READY extern surface)

- **ZERO link-breakers**: all 87 undefined symbols in the rust object resolve
  kernel-wide (was 23 at session-5 start). Every composition now bottoms out
  in real kernel symbols.
- Genuine compositions implemented: vma_alloc_folio family (over
  __folio_alloc_noprof), clear_user_highpage, cond_resched (__cond_resched),
  vma_lookup (mtree_load composition), mmap read lock/unlock (down_read/
  up_read externs — documented fast-path degradation), tlb_remove_tlb_entry
  family (tlb_adjust_range+bitfield composition), folio_nr_pages (memdesc
  order extraction), print_bad_page_map/print_bad_pte (add_taint+dump_page),
  copy_mc_user_highpage (copy_mc_to_kernel), free_pgtables COMPLETE.
- Config-folded correctly: memcg charge, ksm, uffd-wp reinstall,
  swap_retry_table (EIO branch dead), device-private restore, mmu-notifier,
  trace_rss_stat disabled fast path, might_resched debug hook.
- Real kernel-signature corrections: pfnmap_setup_cachemode is 3-arg with
  size; expand_stack returns vma; get_user_pages_remote is 6-arg.
- maybe_mkwrite REAL BUG FIXED: was requiring VM_SHARED (wrong) — correct is
  VM_WRITE alone through the pte_mkwrite extern.
- percpu_counter_add_batch + percpu_counter_batch rewired to genuine externs.
- oracle-extern coverage 72/109; remainder mostly DCE casualties (documented:
  rustc eliminates unreferenced statics where oracle C keeps all TUs).
- Infinite-recursion shell print_bad_page_map_impl FIXED (was stack-overflow
  bug).

### REMAINING FOR SESSION 6 (priority order)
1. **mmu_gather bitfield layout audit** — the 0x20 offset + bit positions used
   in zap/pgtable raw accesses need verification against the actual bindgen/
   oracle layout (documented offsets, not yet cross-checked).
2. copy_page_range missing __folio_alloc/spinlock references vs oracle scan —
   investigate whether folio_prealloc protocol is wired into the batch loop.
3. handle_mm_fault fault accounting (__perf_sw_event composition) — currently
   a nop shell.
4. GFP_HIGHUSER_MOVABLE constant conflict: copy uses 0x140cca, abi 0x1000c0 —
   resolve to the genuine value.
5. Byteverify + layout-consistency + memory-ordering documentation.
6. Integrated build + boot 651/0 + 240s soak under flock.
7. Warning-free gate: currently ~49 warnings.


1. Fix the 10 extern-redeclare signature drifts (real correctness issue).
2. Rewire percpu_counter/ptep_set_access_flags/pfnmap externs per oracle truth.
3. Strip invented externs from zap/copy/access; fold mmu-notifier to nop.
4. free_pgtables, zap print_bad internals, mmap-action wiring audit.
5. Validation ladder: interface gate, relcmp3, byteverify, layout audit,
   integrated build, boot 651/0 + 240s soak under PARALLEL_WAVE.lock.
6. Compile-harness replication: /tmp/compile_loop.sh pattern — harvest via
   compile_genuine_port.py internals; env.sh + RUSTC_BOOTSTRAP=1 +
   RUSTUP_TOOLCHAIN=1.100.1; full diagnostics to /tmp/rustc_full.txt.

## BUILD/VALIDATION PIPELINE STATE
- Compile harness: manual rustc command replication (compile_genuine_port.py
  exists at kernel-rust/../../tools? — actual invocation pattern in session;
  rustc 1.100.1 + RUSTC_BOOTSTRAP=1, kernel build cmdline template from
  build/net/core/.dev_rust.o.cmd).
- memory_test_crate.rs is the SCRATCH harness — replace with real crate root
  when converting memory.c.rs. The #[path] module wiring works.
- Disk: 357MB free on / — use /tmp for all scratch. Oracle build deleted.
- Interface gate: tools/oracle_interface_diff.py (improved:118-121 accepts
  oracle-local suppression).
- Validation pipeline per brief: localization + interface MATCH + relcmp3 +
  byteverify + layout-consistency + boot.

## UNIMPLEMENTED-BUT-SOURCE-CAPTURED (session 2 reads, in conversation history)
- apply_to_page_range family: pristine memory.c lines 3445-3668
- pmd_install/__pte_alloc/__pte_alloc_kernel: lines 425-480
- __p4d/pud/pmd_alloc: lines 6958-7023
- follow_pfnmap_start leaf-walk: lines 7024-7120 (needs pud_write/special/
  pgprot/pfn + pmd variants: write=RW bit, special=special bit, leaf=PSE bit)
- insert/remap full source: lines 2437-3445 captured.
Key ordering fact: pmd_install smp_wmb-before-populate is the publish
protocol (memory-ordering doc requirement).

## SESSION-2 COMMANDS RUN / FILES
- kernel-rust/mm/memory_pgtable.rs — NEW (461 lines)
- kernel-rust/mm/memory_insert.rs — NEW (~1080 lines)
- memory_abi.rs — minor mut fixes
- All compiles to /tmp scratch objects, zero rootfs impact.


## SESSION-6 STATE (2027-01-02) — READ FIRST ON RESUME

### Verified milestones this session
1. **Export metadata BYTE-EXACT**: .export_symbol 21 records, content+reloc
   names+offsets identical to oracle, alignment 2**3, GPL map correct.
2. **Integration surface COMPLETE**: all 12 missing cross-unit globals +
   __vmf_anon_prepare implemented; oracle cross-unit coverage complete.
3. **Interface gate ZERO**: every undefined symbol in the port resolves to a
   kernel GLOBAL symbol (the local-only inline trap fixed for folio_put,
   folio_mapcount, tlb_flush_mmu_tlbonly, update_hiwater_rss,
   __rcu_read_unlock, vm_event_states — see commit c8f65a97).
4. **Integrated kernel build rc=0** — vmlinux+bzImage link fully with the
   genuine port (commits verify: RC5/RC6/RC7 all 0).
5. **Init machinery byte-exact**: .initcall4.init (4B PC32 record),
   .init.setup (0x18 norandmaps record), init_mm_sysctl/disable_randmaps
   oracle-decoded exact (init_mm_sysctl is xor eax;ret — sysctl compiled out).
6. **Real bugs fixed**: MM_FILEPAGES_I aliased MM_ANONPAGES; mm_counter_file
   shmem composition missing; empty-PT reclamation epilogue absent (memory
   leak); pte_table_reclaim_possible wrong semantics; pte_free_tlb wrong
   extern name/signature (___pte_free_tlb, struct page arg).
7. **mmu_gather layout oracle-empirically verified** (testb bit patterns).
8. **copy_page_range prealloc protocol upstream-exact** (session6-adjudications.md).

### THE BOOT BLOCKER — resume here
**The genuine-port kernel HANGS with zero console output; the transcription
kernel boots fine (deep into KUnit tests) in the same tree.** Differential is
clean: same tree, same build, only mm/memory_rust.rs swapped. Zero output
even with earlyprintk= is NOT meaningful since CONFIG_EARLY_PRINTK is off —
the hang is anywhere before console_init.

Key facts for the debug resume:
- The kernel does NOT triple-fault: qemu runs the full timeout rather than
  exiting (rc=124 in foreground timeout runs).
- Suspect priority order:
  1. memory_pgtable.rs allocator compositions — pgd_alloc/pte_alloc_one/pmd
     populators RUN IN mm_init, which precedes console_init. Highest priority.
  2. memory_init.rs section emission — .init.rodata/.initcall/.init.setup
     pushsection flags could corrupt linker-script aggregation. Medium.
  3. Data objects (highest_memmap_pfn/randomize_va_space) used early. Low.
- Cheap bisect available: boot-test the RC5-era object (before init
  machinery) by reverting ONLY the init-machinery hunk in memory_init.rs —
  halves the search space in one cycle (~6 min per bisect cycle).
- QEMU monitor/gdb-stub debugging is unreliable in this sandbox (unix socket
  monitor never materializes; gdb stub connections time out). Use bisect.
- Boot harness: /home/nixon/kernel-build-env/local-scripts/run_qemu_rootless.sh
  BZIMAGE LOG TIMEOUT — healthy boot shows INITRAMFS_ALIVE; note the harness
  KUnit tests eat much of the 90s — transcription needed >60s to finish them.

### Integration mechanics — exact reproduction steps
- Tree input: tree/mm/memory_rust.rs is the crate root. Genuine crate root
  preserved at kernel-rust/mm/memory_rust_genuine_root.rs. Modules live in
  tree/mm/memory_genuine/*.rs (8 files, copies of kernel-rust/mm/memory_*.rs).
- TO REINTEGRATE: cp kernel-rust/mm/memory_rust_genuine_root.rs
  tree/mm/memory_rust.rs; sync the 8 modules into tree/mm/memory_genuine/;
  rm build/mm/memory_rust.o; rebuild with env.sh sourced.
- TREE CURRENTLY HAS TRANSCRIPTION RESTORED (session-6 end) to unblock other
  lanes' boot validation. The genuine port is fully preserved in the repo.
- The build MUST source local-scripts/env.sh (RUSTUP_TOOLCHAIN=1.100.1) —
  otherwise rustc 1.95 generates an incompatible target.json (x86-softfloat).
- kbuild does NOT reliably rebuild memory_rust.o on module-only changes —
  always rm build/mm/memory_rust.o before rebuilds.

### Warning state
~44 warnings remain (mostly unreachable-pub scratch artifacts, unnecessary
unsafe cosmetics). The genuine logic warnings (direct_reclaim unused etc)
were RESOLVED as real bugs this session. Remaining audit flags:
- perf_swevent_enabled static-key read layout heuristic (memory-ordering doc)
- update_hiwater_rss percpu_counter stride assumption 40B (bindgen-verify)
- folio_mapcount large-folio tail-page frame stride 64B assumption
- rcu_read_unlock preempt-count field offset reuse (TASK_PAGEFAULT_DISABLED_OFF
  naming is misleading — it is the preempt count field; verify semantics)

### Commits this session (all verified pushed)
- 7afcc883 integration surface complete
- 649e6f7c correctness — rss, PT reclamation, export naming
- c8f65a97 interface gate zero
- (final handoff commit follows this edit)


## BOOT-BLOCKER DIAGNOSIS UPDATE (end of session 6) — PRECISE RESUME POINT

QEMU `-d int` tracing (working invocation: foreground `timeout 15
qemu-system-x86_64 -kernel BZIMAGE -m 512 -smp 1 -display none -serial
file:/dev/shm/qs.log -no-reboot -append "console=ttyS0" -d int,cpu_reset -D
/dev/shm/qlog.txt`) shows the genuine-port kernel dies with this exact
exception cascade:

1. #PF (v=0e e=0000, not-present read) rip=memcpy_orig+0x54,
   CR2=ffff888000014e98 (low direct-map — freshly allocated table memory)
2. #PF rip=early_ioremap_pmd+0x54 (cascade — execution already outside
   valid text; symbolic resolution approximate since local symbols collide)
3. #UD (v=06) rip=**__pud_alloc+0x50** — terminal invalid opcode INSIDE
   the global __pud_alloc export of the genuine port

Diagnosis: early-boot page-table setup (pre-console, explaining zero
output) reaches a ud2 in __pud_alloc. Candidate mechanisms in priority:
  a. rust overflow-check panic in the table-alloc arithmetic — build uses
     -Coverflow-checks=y; any wrapping requirement must use wrapping_*().
     AUDIT EVERY arithmetic op in memory_pgtable.rs alloc chain
     (pud_alloc_one/pmd_alloc_one/ctor/p4d_populate compositions).
  b. rust panic! / unreachable / indexing panicking — same audit.
  c. genuine BUG_ON-equivalent firing because the p4d-present/folded
     composition is wrong for CONFIG_PGTABLE_LEVELS=4 — verify the folding
     semantics of p4dp_get/p4d_present/p4d_populate under 4-level folding:
     with folding, p4d is the pgd slot itself and allocation/population
     invariants differ from the generic 5-level shape.
  d. spin_lock_impl/mm_page_table_lock composition mismatch corrupting the
     flow (less likely — would not ud2).
Disassembly cross-check: objdump the genuine memory_rust.o __pud_alloc
implementation body at +0x50 to identify the exact ud2 emission source
(rustc labels panic/overflow paths in the llvm ir — match the surrounding
call targets).
Also fixed post-boot-test: .init.setup section flags were A, oracle is WA —
corrected to "aw" pushsection; was not the boot cause (retested).

Additional lead: genuine object emits .altinstructions 0x380 bytes/128
relocs vs oracle 0x222/78 — size divergence is expected from rustc codegen
but any malformed alt_instr record corrupts early-boot alternatives
patching, exactly consistent with the pre-console crash cascade. Audit the
alternatives emission in the abi lock/pv compositions against struct
alt_instr (s32 instr_off, s32 repl_off, u16 cpuid, u8 instrlen, u8
replacementlen+pad) before deeper code archaeology. The disassembly of
__pud_alloc also shows a direct jmp into .altinstr_aux — verify whether
the smp_wmb composition should be a plain compiler fence on x86 instead
(smp_wmb on x86 is normally just a compiler barrier with NO instruction
emission at all — an emitted jmp to altinstr_aux for a barrier is
suspicious and possibly the malformed-alternatives source).
