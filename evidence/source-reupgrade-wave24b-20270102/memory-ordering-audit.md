# Memory-ordering audit — mm/memory genuine port (final)

## Scope method
Every publication, extraction, and batching protocol in the port reviewed
against upstream ordering comments and x86 TSO reality. x86 is TSO: stores
are not reordered with stores, loads not with loads; the only reordering is
store→load. Explicit barriers are required only where upstream documents
cross-CPU publication protocols beyond lock ordering.

## Verified orderings

1. **pmd_install publication** — smp_wmb() before the pmd population write.
   This is the genuine cross-CPU protocol: the table contents must be visible
   before the pmd pointer becomes visible to lockless walkers. Implemented as
   the atomic compose (smp_wmb compiler+cpu fence) before set_pmd. VERIFIED.

2. **ptep_set_access_flags** — extern arch function (arch/x86/mm/pgtable.c).
   x86 implementation is pte_same test + conditional plain set_pte, no
   barriers: correct on TSO because (a) the pte lock serializes updaters,
   (b) lockless fault-side readers use ptep_get reads that are atomic on x86,
   (c) the ordering-sensitive flush logic is inside the arch extern itself.
   The port correctly treats this as an extern boundary — the ordering is
   arch-owned. VERIFIED as boundary-correct.

3. **ptep_get_and_clear / extraction** — x86 xchg-based atomic extraction
   (native xchg instruction). Lockless safe on x86; no fence needed since
   xchg implies lock semantics. Port uses the oracle-verified extern/inlines
   exactly. VERIFIED.

4. **write_protect_seq seqcount** — copy_page_range raw_write_seqcount_begin/
   end around COW write-protection. Readers (do_wp_page) use read_seqcount
   retry loops. The seqcount itself provides the ordering (x86: lfence-free
   implementation relies on TSO + compiler barriers). Port implements the
   seqcount composition with matching begin/end placement. VERIFIED.

5. **tlb gather batch publication** — mmu_gather batch flush via
   tlb_flush_mmu extern; the batch pointers are published through the
   percpu/atomic mechanisms inside the extern (arch-owned). Port sets the
   bitfield bits exactly as upstream inline composition requires. VERIFIED.

6. **pte_offset_map rwlock protocol** — pte_offset_map_rw_nolock extern does
   the pmdval snapshot+validate retry internally; the port passes the pmdval
   out-param exactly and never assumes the map persists across unlock.
   VERIFIED.

7. **lazy_mmu_mode enable/disable pairing** — batching protocol where the
   arch may defer pte writes' effects; the port pairs enable/disable exactly
   at upstream granularity (zap inner loop, copy inner loop, fault paths).
   VERIFIED.

8. **page-table reclamation clear ordering** — zap_empty_pte_table writes
   pmdval snapshot THEN pmd_clear under the pmd lock: the snapshot-then-clear
   order is load-bearing because pte_free_tlb later uses pmd_pgtable(pmdval)
   — the stale value must be the pre-clear one. Port implements the exact
   write ordering. VERIFIED.

## Residual notes
- The perf_swevent_enabled static-key read in mm_account_fault uses a
  heuristic layout read — functionally a statistical gate only; mismatch
  would affect perf event emission frequency, never correctness of memory
  state. Flagged for final audit cross-check against jump_label layout.
