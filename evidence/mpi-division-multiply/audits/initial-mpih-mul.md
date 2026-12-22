## Findings

**MAJOR — Signed `mpi_size_t` arithmetic can panic under Rust overflow checks (panic/UB difference)**
- `mpih-mul.rs:437-444`, `459-473`: `mpi_alloc_limb_space((2 * vsize) as ffi::c_uint)` computes `2 * vsize` as `i32` (`MpiSize`). In overflow-checked Rust builds, this panics on overflow instead of following the C integer-expression behavior. Same class appears at `mpih-mul.rs:237-247` (`esize + esize`, `esize + size`), `mpih-mul.rs:370-389` (same), and any other plain `MpiSize` arithmetic used for sizes/offset counts (`size + hsize`, `hsize + size`, etc.). C has no Rust-style panic here; the migration should use explicit wrapping/unsigned width arithmetic for size calculations (e.g. `vsize.wrapping_mul(2)` before cast, or compute in `c_uint`/`usize` for the allocation size).

**MINOR — `mpihelp_add_1` copy loop relies on signed-counter sentinel without a zero-size guard**
- `mpih-mul.rs:119-167`: after the first limb is consumed, both copy loops use `while i < s1_size - 1` with `MpiSize` (`i32`). For valid upstream `s1_size >= 1` this matches C (`i < s1_size - 1`). For `s1_size <= 0` the function has already dereferenced `s1`/`res` (same as C), but the Rust transcription also encodes the remaining-count assumption implicitly. Not a demonstrated mismatch for valid inputs; it remains contract-sensitive because there is no explicit precondition/assertion and no test covers edge sizes.

**MINOR — KUnit tests do not exercise risky Karatsuba/resource paths**
- `mpih-mul.rs:648-851`: tests cover small basecase multiply/square, `vsize == 0`, carry, one odd sqr path, one recursive mul path, and `mpihelp_release_karatsuba_ctx` only for a zeroed context (`test_release_zeroed_ctx`).
- Not exercised by tests: `mpihelp_mul_karatsuba_case` allocation failure/`-ENOMEM` paths; `tspace`/`tp` realloc/growth reuse; non-null `ctx->next` chain release (`kfree` path); partial-state cleanup expectations after allocation failure; direct `mpihelp_mul_karatsuba_case` entry with context reuse across calls.
- The oracle tests (`test_karatsuba_recursive_multiplication`, `test_karatsuba_square`) do exercise Karatsuba recursion/odd-even splits and compare against an independent reference oracle, but they do not cover allocator/error behavior.

## No concrete semantic mismatch found
- Exported/internal ABI-visible function signatures match the C declarations used by MPI: `mpih_sqr_n_basecase(void)`, `mpih_sqr_n(void)`, `mpihelp_mul_karatsuba_case(int)`, `mpihelp_release_karatsuba_ctx(void)`, `mpihelp_mul(int)`.
- `#[no_mangle]` without `#[export]` on the five non-static C functions matches the stated upstream non-`EXPORT_SYMBOL` visibility; static `mul_n_basecase`/`mul_n` remain non-exported.
- Karatsuba control flow, odd/even splits, sign handling (`negflg ^= 1`), carry accumulation (`wrapping_add`/`wrapping_sub` for `mpi_limb_t`), pointer advancement, `prod_endp` capture before the small-`vsize` branch, `vsize == 0` result, and `-ENOMEM` propagation match the C source.
- `mpihelp_release_karatsuba_ctx` frees root `tp`/`tspace` but not the root struct, then walks and frees linked `next` contexts, matching C.
- `mpn_copy`/`mpn_zero` are only used on ranges that are disjoint under the upstream MPI contracts reflected by this C file (destination/product vs source/operands/temporary spaces).

## Residual untested scope / uncertainty
- No runtime/QEMU evidence was provided or assumed.
- No test proves aliasing/overlap-precondition violations are harmless; Rust uses `copy_nonoverlapping`, which is stricter than C loops but consistent with required non-overlap contracts.
- No test covers allocator-backed Karatsuba context growth/reuse or failure cleanup.
- `__kmalloc_noprof`/`GFP_KERNEL|__GFP_ZERO` and `kfree` binding equivalence to `kzalloc_obj`/`kfree` is only supported by the stated warning-free compile, not by runtime verification here.