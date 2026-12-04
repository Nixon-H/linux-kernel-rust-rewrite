# Generic sorting Rust migration evidence

Scope: Linux 7.3.7, x86-64, tiny cloud QEMU/KUnit configuration. This evidence covers `lib/sort.c` and `lib/list_sort.c` only. It is not subsystem migration, production validation, non-x86 validation, sanitizer validation, broad-config validation, or a controlled performance benchmark.

## Verified files

- `lib/sort.c` -> `kernel-rust/lib/sort.c.rs`
- `lib/list_sort.c` -> `kernel-rust/lib/list_sort.c.rs`

## Pure-Rust integration evidence

Unlike the earlier transitional CRC/math slices, these two migrations use **no C fallback implementation and no C export shim**. The upstream C files are removed by the integration patch and the composite objects consist only of Rust objects:

- `sort-y := sort_rust.o`
- `list_sort-y := list_sort_rust.o`

A reusable Rust export-metadata implementation was added at `rust/kernel/export.rs`. It emits Linux `.export_symbol` section entries directly with Rust `global_asm!`. Object relocation inspection shows entries for `sort_r`, `sort`, `sort_nonatomic`, `sort_r_nonatomic`, and `list_sort`; `module-symvers-generic-sorting.txt` records all five historical exports in `Module.symvers` as `EXPORT_SYMBOL` entries without any C shim object.

## Build and test evidence

- `build-generic-sorting.log` records successful compilation of `lib/sort_rust.o` and `lib/list_sort_rust.o` with no compiler warnings and production of `arch/x86/boot/bzImage`.
- `qemu-generic-sorting.log` records embedded Rust suites `sort_rust` 4/4 and `list_sort_rust` 2/2.
- The upstream C KUnit suites pass against the Rust implementations: `lib_sort` passes and `list_sort/list_sort_test` passes.
- Prior math fixed-point suites and rational module validation continued passing in the same boot; no panic, Oops, or BUG occurred in the final run.
- The six-patch series applies to pristine Linux 7.3.7 and reconstructs the tested integration tree with zero `diff -qr --no-dereference` differences.

## Implementation safety/semantic notes

- `sort` implements the upstream bottom-up heapsort over type-erased memory. Unsafe code is necessary for raw element memory and C callback invocation; index arithmetic is explicit and wrapping where the C unsigned arithmetic can wrap.
- Both legacy callback ABI forms (`sort`/`sort_nonatomic`) and private-data callback forms (`sort_r`/`sort_r_nonatomic`) are implemented and tested. A custom legacy swap callback is exercised.
- `list_sort` implements the stable mergesort and restores circular doubly-linked list structure in Rust. Unsafe raw-pointer operations are required by the intrusive-list ABI and are documented against the upstream validity/synchronization contract.
- Null comparison callbacks are invalid API input and are deterministic no-ops rather than null-pointer calls.
- Scheduler behavior for nonatomic sort is implemented without a C helper. On the validated full-preemption configuration `cond_resched` is a no-op apart from debug annotations. Dynamic-preemption configurations use a conservative direct `__cond_resched` path; broader configuration validation remains future work.

## Test correction during validation

The first QEMU boot failed one newly added embedded test because that test used signed multiplication that overflowed `i32` while kernel Rust overflow checks were enabled. The upstream `lib_sort` and `list_sort` tests already passed, indicating that the defect was in the newly written test generator rather than the sorting algorithm. The test was corrected to explicit `wrapping_mul` and the final boot passed without panic, Oops, or taint from that failure.

## Limitations

No controlled performance comparison, non-x86 validation, production workload, sanitizer/fuzzing evidence, or broad-config validation has been performed. Earlier CRC/math migrations still have transitional C fallback/export artifacts pending retrofit; they are not evidence for the pure-Rust integration model used by this sorting slice.
