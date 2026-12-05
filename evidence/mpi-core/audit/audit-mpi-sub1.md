BLOCKER
- B1 ABI/signature: `size: c_int` does not match upstream `mpi_size_t size`. Kernel `mpi_size_t` is `unsigned int` (`c_uint`; typedef not reproduced in snippet). `size as usize` therefore sign-extends negative values on 64-bit instead of zero-extending a 32-bit unsigned count, and gives wrong loop count/pointer range for `size >= 2^31`. Limb/return types `c_ulong` correctly match `mpi_limb_t`/`unsigned long`.

MAJOR
- M1 Unsafe contract incomplete: doc only says pointers must satisfy “upstream limb-array contract”. It does not require `size >= 1`, non-null, `c_ulong`-aligned, initialized readable `s1_ptr`/`s2_ptr` for `size` limbs, writable `res_ptr` for `size` limbs, lifetime covering the call, `size` within allocation/`isize` offset bound for `add(i)`, or aliasing rules. Upstream per-limb read-before-write allows exact `res_ptr == s1_ptr`/`s2_ptr` aliasing, not general overlap.
- M2 `size==0` loop/contract divergence: unconditional first iteration dereferences all three pointers at index 0 and writes `res_ptr[0]` before `i >= size as usize` can break. Upstream do-while also requires `size >= 1` (for `0` it does not terminate normally), so `0` must be excluded by the Rust safety contract; it currently is not.
- M3 Test misses add-carry overflow path: no vector has a subtrahend limb `c_ulong::MAX` with incoming borrow `1`, i.e. `y += cy` wrapping to `0` with `cy_add=1` combined with `cy_sub=0`. Existing vectors never exercise that distinguishing upstream case.
- M4 Test incomplete for borrow-out case: second call `b - a` asserts only `cy == 1`, not expected output limbs `[1, c_ulong::MAX, c_ulong::MAX]`.

MINOR
- m1 Tests use `usize`/`usize::MAX` for limbs instead of `c_ulong`/`c_ulong::MAX`. Coincidentally same width on LP64/ILP32 Linux, but masks limb-width assumptions and type identity with the exported signature.
- m2 Test coverage gaps: no `size==1`, equal-operands/zero-result, long borrow-chain beyond the single vector, or in-place `res_ptr == s1_ptr` aliasing case.