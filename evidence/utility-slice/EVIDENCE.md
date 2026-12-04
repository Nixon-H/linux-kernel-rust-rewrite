# Utility-library migration evidence

Scope: Linux 7.3.7, tiny x86-64 QEMU/KUnit configuration only.

This checkpoint migrates `lib/ctype.c`, `lib/win_minmax.c`, and `lib/memcat_p.c` to genuine Rust implementations. There is no C fallback implementation or C export shim. Rust objects are placed directly at their original `lib-y` object positions.

Validation recorded here:

- warning-free kernel/module build; `bzImage` produced
- embedded `ctype_rust` KUnit: pass 2, fail 0
- embedded `win_minmax_rust` KUnit: pass 2, fail 0, including upstream-algorithm vectors generated independently from the documented C algorithm
- embedded `memcat_p_rust` KUnit: pass 2, fail 0
- upstream `test_memcat_p` module loaded and printed `test_memcat_p: test passed`
- `_ctype`, `minmax_running_max`, `minmax_running_min`, and GPL-only `__memcat_p` are present in `Module.symvers`
- regression modules loaded and boot reached `INITRAMFS_TESTS_COMPLETE`
- applying patch `0011` to the validated ten-patch state reconstructs the tested tree with zero `diff -qr --no-dereference` differences

One validation defect was corrected before checkpointing: the first win_minmax age-out test incorrectly reused max-tracker state for the independent min-tracker sequence. The implementation was not changed; the test oracle was corrected and the final boot passes.

Limitations: x86-64-only tiny configuration. `memcat_p` uses the underlying `__kmalloc_noprof` allocation entry point because the typed C `kmalloc_array` helper is an inline/macro API; overflow is checked explicitly before allocation. Allocation-profiling hook behavior is therefore not claimed as fully equivalent. No broad-config, non-x86, production, sanitizer, fuzzing, or full subsystem migration claim is made.
