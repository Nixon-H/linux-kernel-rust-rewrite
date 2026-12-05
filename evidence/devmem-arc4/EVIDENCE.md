# devmem_is_allowed + ARC4 Rust migration evidence

Covers lib/devmem_is_allowed.c and lib/crypto/arc4.c as one validation batch.

- Canonical files: kernel-rust/lib/devmem_is_allowed.c.rs and kernel-rust/lib/crypto-arc4.c.rs
- Canonical/tested devmem SHA256: 9b332ceaa5af250f8a953351bc78f10126e479233e3c0371d9313fdac4c38272
- Canonical/tested arc4 SHA256: 39d54901aeb7842a48da85212a1ca8c7e3b9bbdd3e9e5ee522d8e142d9f69c54
- Patch: kernel-integration/linux-7.3.7/0102-devmem-arc4-rust.patch
- Patch SHA256: 082a5c630852230a630e02894f2e74eae3b3c7d0d9eee9144ff64c530c9a3c4a
- Reconstruction diff: zero bytes

## Build and runtime

- Final validation build #47: zero warning lines and zero error lines.
- QEMU reached INITRAMFS_ALIVE and INITRAMFS_TESTS_COMPLETE.
- arc4_rust KUnit passed 3/3, including the classic Key/Plaintext vector, a 300-byte independent standard-ARC4 reference comparison, split-stream state continuity, exact in-place ciphertext, key length 256, and zero-length state preservation.
- devmem_is_allowed_rust KUnit passed 2/2, including the exact decision truth table through the same helper used by the implementation plus an exported-entry smoke call.
- Exact export matrix: arc4_setkey and arc4_crypt are plain EXPORT_SYMBOL; devmem_is_allowed is not exported, matching upstream. No extra target export is present.

## Validation harness scope

Both configuration symbols are not enabled in this x86-64 config. Runtime validation temporarily force-linked the Rust objects. x86-64 also has an arch-specific devmem_is_allowed definition, so the validation-only tree temporarily renamed that definition to avoid a duplicate symbol; the final patch does not include that harness change and preserves upstream conditional linkage exactly. Module build behavior for CONFIG_CRYPTO_LIB_ARC4=m, non-x86 validation, 32-bit phys_addr width validation, native consumer stress, and hardware/MMIO stress are not claimed.

## Independent audit adjudication

Tinsel reports are preserved in audit/. Valid findings corrected before acceptance: devmem copyright notices and phys_addr_t width transcription were fixed, the decision helper is now directly tested, ARC4 tests were strengthened from one vector into independent-reference/split-stream/in-place coverage, and the validation duplicate-symbol hazard was diagnosed and isolated as a harness-only rename. Claims about duplicate exports, missing bindings, missing integration, and module-name mismatch were false or out-of-prompt-scope: target compilation succeeded, the composite module target is libarc4, and final Module.symvers proves the exact plain ARC4 export matrix.
