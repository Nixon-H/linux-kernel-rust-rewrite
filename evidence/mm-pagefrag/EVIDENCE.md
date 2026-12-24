# Batch 0207 — mm/page_frag_cache.c — Evidence

## Scope
The page fragment allocator — sk_buff backing storage for the network
stack. 4 EXPORT_SYMBOL functions plus the internal refill state machine.

## Composition resolutions (all upstream-verified)
- DEBUG_PAGE_REF unset: page-ref tracepoint layer compiles out entirely —
  all ref operations are pure atomics through the banked prefixed helpers.
- NUMA unset: numa_mem_id() = 0 constant.
- DEBUG_VIRTUAL unset: __pa = __phys_addr_nodebug — the x86 carry-trick
  transcribed in exact wrapping arithmetic (x > y borrow test).
- SPARSEMEM_VMEMMAP: pfn_to_page = vmemmap + pfn over the runtime
  vmemmap_base variable; page_to_pfn pointer-subtraction exactness
  documented (element-unit division on the valid-page domain).
- HIGHMEM unset: page_address = lowmem_page_address = page_to_virt
  composition chain resolved exactly.
- HUGETLB_PAGE_OPTIMIZE_VMEMMAP unset: simple compound-head path
  (batch-folio-compat banked).
- gfp bit positions enum-order-exact through position 19.
- PAGE_SIZE<MAX_SIZE active: high-order-first allocation path present;
  ORDER_MASK=0xff, PFMEMALLOC_BIT=0x100, MAX_ORDER=3.
- alloc_hooks collapse (batch-0205 resolution) → __alloc_pages_noprof direct.

## The goto-refill state machine — key transcription
Upstream threads `goto refill` INTO the refill block skipping its entry
guard; re-entry re-executes the entire size/offset/overflow cascade.
Transcribed as an explicit loop with a do_refill state variable —
control-flow exact, verified pointwise in Stage-3 review. The reuse path's
local-only offset reset (vs the refill path's nc->offset store) preserved.

## Self-review catches this batch
1. Initial draft duplicated post-refill logic inline for goto paths —
   INCORRECT shortcut that skipped cascade re-execution. Caught before
   compile; restructured into the exact loop form.
2. page_ref_count/atomic_read initially transcribed — their only use is
   inside compiled-out VM_BUG_ON_PAGE; elimination documented as exact.
3. volatile reads of runtime base variables corrected to plain loads
   matching upstream access semantics exactly.
