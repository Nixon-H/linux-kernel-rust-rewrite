**MAJOR — signed-overflow correction is incomplete (one remaining plain signed/isize arithmetic)**

- `lib/crypto/mpi/mpih-mul.c:422` computes `mpi_ptr_t prod_endp = prodp + usize + vsize - 1;` (C signed `mpi_size_t` arithmetic) before the `vsize < KARATSUBA_THRESHOLD` branch.
- `mpih-mul.rs:652-656` preserves ordering but computes the offset as:
  `prodp.wrapping_offset((usize_ as isize) + (vsize as isize) - 1);`
  The `+` and `-` are plain `isize` arithmetic (not `wrapping_*`). Under `CONFIG_RUST_OVERFLOW_CHECKS=y`, this can panic on targets where `isize` is 32-bit when `usize_ + vsize` overflows `i32` (and it runs even on the `vsize == 0` early-return path). This is the same panic class as the earlier MAJOR; the pointer-offset UB was avoided, but the overflow-check panic was not.

**No other signed `mpi_size_t` overflow-check hazards found in the changed arithmetic paths (evidence-based scan):**
- `mpih-mul.rs:203-204,213` (`mpihelp_add_1`): `s1_size.wrapping_sub(1)`, `x.wrapping_add(1)`, loop index `i.wrapping_add(1)` match C `--s1_size` / `++x` / `i++`.
- `mpih-mul.rs:300-306` (`mul_n_basecase`): `i.wrapping_add(1)` matches C `i++`.
- `mpih-mul.rs:337,346,353` (`mul_n` odd): `esize = size.wrapping_sub(1)`, `esize.wrapping_add(esize)`, `esize.wrapping_add(size)` match C `size - 1`, `esize + esize`, `esize + size`.
- `mpih-mul.rs:410-427,438-450` (`mul_n` even): carry accumulation uses `cy.wrapping_sub/wrapping_add` (unsigned limb) and index sums use `wrapping_add`; matches C `cy -=/+ ...` and pointer/index sums.
- `mpih-mul.rs:507` (`mpih_sqr_n_basecase`): `i.wrapping_add(1)` matches C `i++`.
- `mpih-mul.rs:541,550,558` (`mpih_sqr_n` odd): same wrapping pattern as `mul_n`.
- `mpih-mul.rs:610-627,582-603` (`mpihelp_mul_karatsuba_case`): `2 * vsize` allocation sizes become `vsize.wrapping_mul(2)`; `usize_ -= vsize` becomes `wrapping_sub`; loop/guards remain signed comparisons as in C.
- `mpih-mul.rs:691` (`mpihelp_mul` small loop): `i.wrapping_add(1)`.

**Ordering/semantics checks (no new semantic change evidenced):**
- `prod_endp` is still computed before the `vsize < KARATSUBA_THRESHOLD` branch (`mpih-mul.rs:652-659`), matching C evaluation order.
- Karatsuba failure/release behavior remains unchanged: tp-allocation failure frees `tspace` and clears it (`mpih-mul.rs:592-601`), matching C; `mpihelp_mul` still returns `-ENOMEM` without releasing `ctx` on karatsuba-case failure (`mpih-mul.rs:715-721`), matching C.
- `mpn_copy`/`mpn_zero` use `copy_nonoverlapping`/`write_bytes` only after `n <= 0` guard; used pointer ranges correspond to upstream non-overlapping `MPN_COPY/MPN_ZERO` contracts (no overlapping case evidenced).
- `mpihelp_add_1` copy count/advanced-pointer handling matches C (`s1_size-1` limbs after advancing `res`/`s1`) and preserves carry-propagation control flow.

**Residual untested scope (no runtime evidence assumed/performed):**
- No build/runtime/KUnit execution evidence for the patched artifact.
- No exercise of the `prod_endp` overflow-check panic edge on 32-bit/overflow-check configurations.
- No runtime validation of Karatsuba allocation-failure unwind paths (`tspace`/`tp`/recursive `ctx->next` allocation failures).
- No runtime validation of the FFI/bindings assumptions (`__kmalloc_noprof` flags/availability, `karatsuba_ctx` layout parity with bindgen, external MPI helper symbol linkage).
- No benchmark/correctness validation beyond the in-source hand-computed/patterned KUnit cases shown.