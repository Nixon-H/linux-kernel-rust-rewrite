# Scatterlist audit adjudication — batch 0146

Scope: `lib/scatterlist.c` (Linux 7.3.7, 1439 lines) migration to pure Rust.
Three chunk audits (audit-c1 allocation/chaining, audit-c2 iov_iter extraction,
audit-c3 miter/copy) preceded assembly; three independent post-correction
reviews (revA/revB/revC, iceman-contributor-free) examined the final assembled,
compiled, runtime-validated artifact. All three final reviews returned
NO FINDINGS with evidence-backed per-area verification.

## Findings from chunk audits — disposition

### audit-c1 (allocation/chaining) — applied
1. Missing WARN helper extern declarations — FIXED before first compile.
2. `sg_nents_for_dma` len==0: upstream relies on hardware division fault for
   the impossible len==0 case; Rust cannot replicate a division exception and
   panics instead. No caller passes len==0 (it is a DMA segment granularity).
   ADJUDICATED: documented, semantically equivalent for all real inputs;
   failure mode for the impossible input is a controlled panic rather than a
   division fault — accepted, matches project overflow-check discipline.
3. `next_pfn` phys-address width — FIXED: arithmetic performed in c_ulonglong
   (phys_addr_t width) before narrowing to c_ulong, exact per upstream.
4. `sgl_alloc_order` overflow-check width — FIXED post-compile-review:
   `nent << (PAGE_SHIFT + order)` must evaluate in unsigned-int width
   (32-bit wrapping) before zero-extension for the u64 comparison, exactly
   matching C. Confirmed correct by revA final review.

### audit-c2 (iov_iter extraction) — applied
1. HIGH: array_size() overflow protection lost — FIXED: checked_mul with
   usize::MAX saturation replicates upstream array_size saturation.
2. iov_iter_extract_pages maxsize signedness — FIXED in helper signature
   (size_t); internal conversion chain verified in final review.
3. xarray negative-start division signedness — ADJUDICATED FALSE POSITIVE:
   PAGE_SIZE is unsigned long, so the C division is unsigned; the draft was
   already exact. Documented in-session with upstream evidence.
4. folioq double-read of folioq->next — initially adjudicated as matching
   upstream (upstream reads twice); single-read form applied anyway as a
   semantics-preserving hardening. Verified by revC.

### audit-c3 (miter/copy) — applied
1. `offset + length` must wrap in 32-bit unsigned int before widening —
   FIXED everywhere (page counts, miter arithmetic).
2. `sg_copy_buffer`/`sg_zero_buffer` offset/len must be unsigned int not
   usize — FIXED; caught again at compile time (E0308 cascade) and corrected
   to exact upstream widths; zero_buffer was already correct.
3. `off_t` as c_long — CORRECT as written: kernel off_t is long on both
   64- and 32-bit; no change needed.
4. PAGE_ALIGN promotion widths — FIXED per upstream width analysis.

## Compile-driven corrections (evidence of exactness work)
153 initial compile errors resolved without semantic compromise:
- 129 unsafe-op-in-unsafe-fn in the five extract functions — bodies wrapped
  in explicit unsafe blocks per project idiom.
- Missing macro constants (SG_MAX_SINGLE_ALLOC, GFP_DMA) — helper constant
  functions added; upstream uses GFP_DMA (not ___GFP_DMA as the draft had).
- 18 type mismatches — all width corrections per upstream unsigned-int
  semantics (page iter, miter, copy paths).
- KUnit assert macro accepts only bare conditions inside #[test] fns —
  message arguments stripped (the kunit_tests proc-macro rewrites test-body
  asserts; helper-fn asserts may keep format args).

## Independent post-correction reviews — final gate
- revA-alloc-chain: NO FINDINGS (chain encoding bit semantics, alloc/free
  unwinding order, width/wrapping exactness all verified against upstream).
- revB-sgl-miter-copy: NO FINDINGS (sgl family, page iterators, miter control
  flow, copy/zero widths verified).
- revC-extract-tests: NO FINDINGS (all five extract functions, dispatcher,
  and the embedded KUnit test assertions verified to encode upstream
  semantics correctly).
