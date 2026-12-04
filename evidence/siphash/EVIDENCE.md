# siphash migration evidence

Scope: Linux 7.3.7, tiny x86-64 QEMU/KUnit configuration only.

This checkpoint migrates `lib/siphash.c` to a genuine Rust implementation. There is no C fallback implementation and no C export shim. The Rust object is placed directly at the original `obj-y` position. Export metadata is emitted directly from Rust.

Implemented algorithm coverage:

- SipHash2-4 buffer hashing and specialized numeric-input helpers
- 64-bit-build `hsiphash` semantics using SipHash1-3
- 32-bit-build HalfSipHash1-3 implementation behind the corresponding target-width configuration
- aligned/unaligned entry-point split behind `CONFIG_HAVE_EFFICIENT_UNALIGNED_ACCESS`

The implementation deliberately does not reproduce the optional `DCACHE_WORD_ACCESS` tail-overread optimization. It performs exact-width little-endian tail loading only, which is stricter for memory safety and semantically equivalent for the hash result.

Validation recorded here:

- warning-free kernel/module build; `bzImage` build `#25` produced
- embedded `siphash_rust` KUnit: pass 4, fail 0
- upstream `siphash` KUnit: pass 1/1; this suite covers all 64 reference-vector lengths for aligned and unaligned input placements plus the specialized numeric-input helpers
- regression modules loaded; boot reached `INITRAMFS_TESTS_COMPLETE`
- final QEMU log contains zero `WARNING`, zero `BUG:`, zero `Oops`, and zero kernel panic reports
- x86-64 configuration exports match the expected efficient-unaligned configuration: `__siphash_unaligned`, `__hsiphash_unaligned`, and all specialized numeric helpers are present in `Module.symvers`; aligned variants are correctly absent because `CONFIG_HAVE_EFFICIENT_UNALIGNED_ACCESS=y`
- patch `0013` applies to the validated twelve-patch reconstruction and reconstructs the tested tree with zero `diff -qr --no-dereference` differences

One validation defect was corrected before checkpointing: the embedded test initially used the index-13 SipHash vector as the expected `siphash_2u64` value instead of the correct index-16 vector. The implementation itself was already passing the complete upstream vector suite; only the embedded test oracle was corrected.

Limitations: x86-64-only tiny configuration. Because `CONFIG_HAVE_EFFICIENT_UNALIGNED_ACCESS=y`, upstream inline callers dispatch to the unaligned implementation even for aligned input placements; the compile-time aligned fallback variants are not runtime-validated in this configuration. The 32-bit HalfSipHash target-width path is implemented but not build- or runtime-validated here. No broad-config, non-x86, production, sanitizer, fuzzing, constant-time certification, or full-subsystem migration claim is made.
