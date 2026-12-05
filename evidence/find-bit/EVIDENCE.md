# Evidence: lib/find_bit.c pure-Rust migration

`lib/find_bit.c` is verified as a pure-Rust migration in the narrow x86-64 Linux 7.3.7 validation scope. The original C implementation is removed. There is no C fallback implementation and no C export shim.

Rust implements the generic word-at-a-time first/next/nth/last bit-search algorithms, boolean bitmap compositions, clump extraction, random-bit selection, exact unsigned wrapping arithmetic, upstream boundary semantics, ABI, and plain exports. Bitmap weighting and random below-range generation remain external kernel primitives; they are not part of this file's migrated algorithm.

Validation: warning-free kernel/module build #83; embedded `find_bit_rust` passed 4/4, covering deterministic first/next searches, boolean compositions, nth/last behavior, clump extraction, and random-bit contract cases against independent bit-by-bit oracles; unchanged upstream `test_bitmap` passed all 391,544 tests; boot reached `INITRAMFS_TESTS_COMPLETE`; no `WARNING`, `BUG:`, `Oops`, kernel panic, or failing-KUnit reports appeared apart from literal `panic=-1` command-line text; exactly the 16 upstream x86-64 plain exports appeared in `Module.symvers`; patch `0046-find-bit-rust.patch` reconstructs the tested tree with zero differences; canonical source is byte-identical to the tested integrated source.

Scope remains narrow x86-64 tiny QEMU/KUnit validation only. Architecture-specific overrides, big-endian little-endian-bitmap variants, non-x86 runtime behavior, performance parity, and broad production configurations are not claimed.
