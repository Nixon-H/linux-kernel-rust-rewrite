**MAJOR — Test input limb type is not `c_ulong`/`usize`**
- Evidence: `let a=[6,2,2]; ... a.as_ptr() as *mut usize` — `a` has no element annotation. The pointer cast does not constrain the pointee type; unconstrained integer array defaults to `[i32;3]` in Rust. `mpihelp_rshift` reads `*mut c_ulong` limbs (8 bytes on 64-bit).
- Impact: Intended `[6,2,2]` as `c_ulong` limbs is never presented. Reinterpretation reads 24 bytes from a 12-byte `[i32;3]`, e.g. first limb `6|(2<<32)`, plus out-of-bounds/misaligned read. Expected `[3,1,1]`, `r=0` is correct for intended input, not for actual input executed. Test is UB/failing, not validation.
- Fix: `let a: [c_ulong; 3] = [6,2,2];` and pass its pointer without pointee-changing cast.
- Uncertainty: Based on Rust integer-defaulting rules by inspection; not compiled/run here.

**MINOR — Test values do not discriminate cross-limb shift or return value**
- Evidence: `a=[6,2,2]`, `cnt=1` (intended). `2<<63==0` wrapping on 64-bit (also `2<<31==0` on 32-bit), and `6` even ⇒ `retval==6<<63==0`.
- Impact: Omitting `(high<<sh2)` in `wp[i-1]=(low>>sh1)|(high<<sh2)` or always returning `0` still passes. No MSB-carry or non-zero shifted-out-bits case asserted.

**MINOR — No coverage of valid aliasing/edge cases**
- Evidence: Single test, `n=3`, separate `wp`/`up`, `cnt=1` only.
- Impact: Valid upstream cases `wp==up`/`wp<up` (read `up[i]` before write `wp[i-1]` lag), `n=1` loop-skip/final-write, and `cnt=BITS-1` are untested. Production indexing `wp.add(i-1)`, final `wp.add(n-1)`, and read-before-write order match upstream by inspection, but test does not validate them.

No concrete BLOCKER/MAJOR divergence in production `mpihelp_rshift` for valid inputs (`n>=1`, `0<cnt<BITS`): limb order, `wp-=1`→`wp.add(i-1)` indexing, wrapping `<<`/`>>`, and `wp<=up` aliasing direction match upstream. ABI equivalence (`c_ulong`/`c_int`/`c_uint`, `#[no_mangle]`) assumes kernel typedefs `mpi_limb_t=unsigned long`, `mpi_size_t=int`, `BITS_PER_MPI_LIMB=BITS_PER_LONG`, not shown in snippet — uncertainty marked, no concrete mismatch evidenced.