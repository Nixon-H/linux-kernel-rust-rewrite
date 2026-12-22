# Initial adversarial review: `mpicoder.c.rs`

Date: 2026-12-22 UTC.

## Verdict

PASS for the implementation transcription after separating implementation evidence from an initially invalid test harness.

## Invalid test-harness diagnosis

An early adversarial test attempt constructed an invalid artificial scatterlist by manually assigning `page_link` and length fields without the scatterlist end marker/chain representation required by the kernel iterator. That test input could not establish an implementation defect. It was replaced by valid `sg_init_one`-constructed entries and an explicit end-marker manipulation only for the controlled two-entry contiguous test.

## Implementation correspondence confirmed

- `nbytes` validation, zero-byte handling, EOVERFLOW behavior, leading-zero accounting, and ERR_PTR propagation correspond to upstream.
- `mpi_read_buffer` validates `nbits <= nbytes*8` exactly where upstream does.
- Positive/negative sign handling, endianness-aware limb assembly, zero-padding, and allocation sizing match upstream.
- `mpi_write_to_sgl` preserves sg_mapping_iter stop/resume behavior, `miter.consumed` accounting, cross-entry zero padding, and big-endian limb byte emission.
- `mpi_read_raw_from_sgl` preserves leading-zero scan semantics, resume state, and read-size accounting.
- Negative `ENOMEM` encoding through `ERR_PTR` is representation-correct on x86-64.
- All six upstream exports are present and GPL-only.

## Compile integration correction

The first object compile exposed a macro-crate-boundary defect rather than an algorithm defect: `pr_info!` expands through kernel print internals that reference `crate::__LOG_PREFIX`; each separately compiled Rust object is its own crate. The implementation defines `const __LOG_PREFIX: &[u8] = b"mpi\0";`, matching the MPI compilation-unit logging prefix expectation.

## Arithmetic-order correction before final acceptance

A later final audit found that an intermediate revision had truncated `nbytes` to `u32` before round-up division. The exact final implementation computes round-up division in `usize` first and only then truncates the resulting limb count to `c_uint`, preserving upstream ordering for ordinary inputs and reducing pathological-input divergence. This correction is included in the final audited artifact.

This was an initial review. Acceptance required the later exact-final independent audit and runtime evidence.
