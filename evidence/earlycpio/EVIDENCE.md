# earlycpio Rust migration evidence (patch 0032)

`lib/earlycpio.c` is replaced by pure Rust `lib/earlycpio_rust.rs`; the original C implementation is removed. There is no C fallback implementation or export shim. The Rust object occupies the original unconditional built-in `obj-y` position.

Fidelity preserved: exact `newc` 110-byte header parsing, uppercase/lowercase hex behavior, 070701/070702 acceptance, four-byte NUL-header skipping, alignment and padding, malformed/truncated-input termination, regular-file filtering, path-prefix behavior, 18-byte name truncation, warning record format, `nextoff` write-only-on-success behavior, no-allocation early-boot suitability, and lack of module exports.

Validation: artifact differential validation compared valid archives, exact/directory searches, non-regular entries, padding, all truncation lengths, and 1,200 deterministic mutation/truncation cases with zero differences as supporting evidence. Warning-free kernel build #54. Embedded `earlycpio_rust` KUnit passed 6/6. The QEMU initramfs was successfully unpacked and freed (`Freeing initrd memory: 1156K`), exercising the Rust parser on the real early-boot path before userspace. Regression boot reached `INITRAMFS_TESTS_COMPLETE`; scanned final log has zero WARNING/BUG/Oops/panic/failing-KUnit reports. `find_cpio_data` remains globally visible for built-in callers and absent from module exports, matching upstream. Exact reconstruction has zero differences.

Limitations: x86-64 tiny-config QEMU/KUnit only; no production workload, non-x86 architecture, broad distro config, sanitizer, fuzzing, compressed-initramfs integration, or malicious-archive stress validation claimed.
