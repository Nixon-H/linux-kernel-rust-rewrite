**CLEAN (no concrete semantic/ABI defect found in the compared control/data flow).**

Checked against the upstream C:
- Function signatures/ABI/visibility: `mpi_fdiv_r`, `mpi_tdiv_r`, `mpi_tdiv_qr` are `#[no_mangle] pub unsafe extern "C"` with matching C argument/return types (`MPI`/`*mut gcry_mpi`, `c_int`). No `#[export]` matches “no EXPORT_SYMBOL in this C file” context given.
- `mpi_fdiv_r`: alias `rem == divisor` copy path, `-ENOMEM` on `mpi_copy` null, `mpi_tdiv_r` error unwind, sign-adjust condition `((divisor_sign?1:0) ^ (dividend->sign?1:0)) && rem->nlimbs`, adjustment uses original divisor value (`divisor_arg`), and unconditional `mpi_free(temp_divisor)` all match.
- `mpi_tdiv_qr`: resize/realloc sequencing, `qsize <= 0` early return (including `num != rem` copy, `quot`-after-`rem` update), single-limb `dsize == 1` fast path (`divmod_1`/`mod_1`, quotient top-limb trim, signs/remainder size), `quot == NULL` quotient placement at `rp + dsize`, `np == qp` temp copy, normalization branch (temp denominator shift + numerator shift into remainder with carry limb/rsize update), non-normalization overlap copy for `dp == rp || (quot && dp == qp)`, `rp != np` numerator copy, `mpihelp_divrem` call, quotient `q_limb` extension, `MPN_NORMALIZE`/post-rshift top-limb trim, sign writes, and reverse `marker` unwind all match.
- Ownership/unwind: marker slots are stored before null checks and freed in reverse order on every exit; `mpi_free_limb_space` is called on the stored pointer as in C.
- Arithmetic/signedness: limb counts remain signed (`mpi_size_t`/`c_int`) where C uses signed counts; index conversions are guarded by control flow (`qsize > 0`, `rsize/dsize/nsize` positive in used paths). `sign_quotient` preserves raw XOR of C `int` signs.
- Aliasing/pointer movement: pointer equality tests mirror C; source pointers are passed as raw pointers to the same C helpers (const-to-mut casts are ABI-neutral).

**Minor uncertainty (not a proven semantic mismatch for valid inputs):**
- **MINOR (debug-only panic difference):** `mpi_size_to_alloc()` debug-asserts `nlimbs >= 0`, and Rust debug builds would also panic on signed overflow such as `nsize + 1` for extreme invalid counts. C would perform unsigned conversion / signed-overflow UB under those invalid-precondition inputs. Reachable only outside valid MPI object-size preconditions, but it is a panic-vs-C behavior difference.

**Residual untested scope (tests/oracles do not prove these paths):**
- Multi-limb non-normalized-denominator path (`normalization_steps == 0`, `dsize > 1`), including overlap copy `dp == rp || (quot && dp == qp)`.
- Multi-limb case where `mpihelp_divrem` returns a nonzero `q_limb` carry (not explicitly asserted by the chosen deterministic patterns).
- Single-limb (`dsize == 1`) with `quot == NULL` (`mpi_tdiv_r`/mod-only path).
- `mpi_resize` / `mpi_alloc_limb_space` / `mpi_copy` allocation-failure and error-propagation paths.
- `mpi_fdiv_r` non-alias path and the “no adjustment” sign combinations (only the aliased negative-adjustment case is tested).
- Runtime/QEMU execution evidence (explicitly not assumed).