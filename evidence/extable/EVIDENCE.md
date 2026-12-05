# Evidence: lib/extable.c pure-Rust migration

`lib/extable.c` is verified as a pure-Rust migration in the narrow x86-64 Linux 7.3.7 validation scope. The original C implementation is removed. There is no C fallback implementation, no primitive helper file, and no C export shim.

Rust preserves architecture-specific relative exception-entry decoding, swap-time relative relocation adjustment, sort comparison, binary search comparison, module init trimming, exact public ABI names, and the upstream absence of export metadata. Unsupported Rust target layouts reject the build rather than approximating behavior.

Validation: warning-free kernel/module build #66; embedded `extable_rust` passed 4/4 covering sorting, relative swap adjustment, exact search, and module init trimming; boot reached `INITRAMFS_TESTS_COMPLETE`; no `WARNING`, `BUG:`, `Oops`, panic, or failing-KUnit reports were present apart from literal `panic=-1` command-line text; no extable symbols appear in `Module.symvers`, matching upstream's non-exported status; patch `0037-extable-rust.patch` reconstructs the tested tree with zero differences; canonical source is byte-identical to the tested source.

Scope remains narrow x86-64 tiny QEMU/KUnit validation only. Cross-architecture layouts are source/typechecked by the implementation structure but not boot-validated here.
