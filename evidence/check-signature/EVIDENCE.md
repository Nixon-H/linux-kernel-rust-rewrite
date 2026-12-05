# check_signature Rust migration evidence

- Canonical: `kernel-rust/lib/check_signature.c.rs`
- Canonical SHA256: `20e828351c9c28ed90cbe778f05f17459555044c3a58f66e1538309eba3cbaa5`
- Integrated/tested SHA256: `20e828351c9c28ed90cbe778f05f17459555044c3a58f66e1538309eba3cbaa5`
- Patch: `kernel-integration/linux-7.3.7/0099-check-signature-rust.patch`
- Patch SHA256: `ba7d324070c4f03055fd1b36dc5853d1cb7fc9192439e10854f5f3bd7232348d`
- Reconstruction diff: zero bytes

## Build and runtime

- Final validation build `#39`: zero `warning:` and zero `error:` lines.
- QEMU reached `INITRAMFS_ALIVE` and `INITRAMFS_TESTS_COMPLETE`.
- Embedded `check_signature_rust` KUnit reported `ok 53 check_signature_rust`.
- Negative scan contained no target failure patterns.
- Final `Module.symvers` contains exactly `check_signature` as plain `EXPORT_SYMBOL`, matching upstream; no GPL conversion and no extra target export.

## Scope note

`CONFIG_CHECK_SIGNATURE` is an invisible bool in this configuration and is not user-selectable through `olddefconfig`. For runtime validation only, the object was temporarily force-linked with `obj-y`; the final patch preserves the exact upstream conditional `obj-$(CONFIG_CHECK_SIGNATURE)` linkage shape while replacing the implementation object. Native consumer-path validation on systems enabling the symbol and non-x86 validation are not claimed.

## Independent review

The batch Tinsel audit of the original swarm draft (`audit/audit1-check-signature.md`) found missing export generation and imprecise length/safety contracts. Those defects were corrected in the accepted implementation: exact plain export is generated and the loop reproduces C `while (length--)` wrapping control flow for representable inputs. Final implementation review evidence is retained when available.
