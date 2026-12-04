# memweight migration evidence

Scope: Linux 7.3.7, tiny x86-64 QEMU/KUnit configuration only.

This checkpoint migrates `lib/memweight.c` to a genuine pure-Rust implementation (`lib/memweight_rust.rs`). There is no C fallback implementation and no C export shim. The Rust object is placed directly at the original `obj-y` position in `lib/Makefile`, and the `memweight` EXPORT_SYMBOL metadata is emitted directly from Rust. The original `lib/memweight.c` is deleted in this patch after the replacement was build-validated.

Upstream semantics preserved:

- byte-wise counting of leading bytes until unsigned-long alignment
- word-wise counting of the aligned interior
- byte-wise counting of trailing bytes (the big-endian-correct upstream behavior)
- the large-input `BUG_ON(longs >= INT_MAX / BITS_PER_LONG)` guard: in this validation configuration `CONFIG_BUG` is unset, so upstream `BUG_ON` compiles to a non-returning infinite loop; the Rust implementation reproduces exactly that behavior for this configuration and additionally carries an x86 `ud2`/`__bug_table` implementation behind `CONFIG_BUG = "y"` for configurations where BUG is enabled. The guard is unreachable for any addressable buffer in practice and is not runtime-exercised.

Validation recorded here:

- warning-free kernel/module build; `bzImage` build `#33` produced (zero compiler warnings/errors in build log)
- embedded `memweight_rust` KUnit: pass 2, fail 0, covering empty/null input, all byte offsets 0-7 across lengths 0-15 (alignment/leading-byte behavior), word-aligned interiors, trailing bytes, and mixed bit patterns
- full QEMU regression boot reached `INITRAMFS_TESTS_COMPLETE`; final log contains zero WARNING/BUG/Oops/panic reports (the only `panic` matches are the kernel command-line parameter `panic=-1`)
- `memweight` export present in Module.symvers as EXPORT_SYMBOL; `memweight` present in System.map
- patch `0017` applies cleanly to the validated sixteen-patch reconstruction and reconstructs all memweight-touched files byte-for-byte (Makefile memweight token, memweight.c deletion, memweight_rust.rs addition verified identical via cmp)

Limitations: x86-64-only tiny configuration. Full-tree `diff -qr` after reconstruction shows residual differences confined to other workers' in-flight files (`bcd.c`/`bcd_rust.rs`, the `bcd.o`/`bcd_rust.o` Makefile token, and `rust/bindings/bindings_helper.h`), which this worker did not touch; memweight-scoped reconstruction is exact. No broad-config, non-x86, production, sanitizer, fuzzing, or subsystem migration claim is made. The `CONFIG_BUG=y` `ud2`/`__bug_table` path is compile-gated but not build-validated in this `CONFIG_BUG`-unset configuration.
