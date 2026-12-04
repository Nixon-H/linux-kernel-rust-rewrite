# Cloud reproduction evidence

Scope: reproduction of the existing ten-file leaf-library checkpoint inside the existing Devin cloud VM `devin-3ebab2ef798a40789db0f10f12975be1`, without creating a new cloud session and without relying on the local machine build cache.

## Environment transfer and source integrity

- The local `devin/continuation-kernel-integration` commits were transferred as a Git bundle into the existing cloud VM and checked out as `devin/local-continuation-kernel-integration` in `~/linux-rust-continuation`.
- The bundle SHA-256 on both sides was `8d32c4987a490da907e96a1252b6cc5ac698390e058f8216cfa33bad1759cafa`.
- The Linux 7.3.7 tarball SHA-256 was `c4cbb90c12f90d59e49320b9ab0b5e7b7de0c15dd56ede5bc0c81ba16b30e59d`.
- The four-patch series under `kernel-integration/linux-7.3.7/` applied to the extracted cloud-side tree with `patch -p1`.
- All ten canonical `kernel-rust/` implementations compared byte-for-byte with the Rust files compiled in the integrated tree.

## Build and ABI evidence

`build-cloud.log` records compilation of `gcd_rust.o`, `lcm_rust.o`, `int_pow_rust.o`, and `int_sqrt_rust.o`, linking the CRC module objects, and producing `arch/x86/boot/bzImage`.

`module-symvers-cloud.txt` records the historical exported CRC and math symbols, including the exported CRC-CCITT and CRC-ITU-T data tables.

`cloud-config.txt` preserves the kernel configuration used for the cloud reproduction.

## QEMU/KUnit evidence

`qemu-cloud-smoke.log` records module-load success for crc4, crc7, crc8, crc16, crc-ccitt, crc-itu-t, crc-t10dif, crc64, and crc_kunit.

The log records zero failures across the visible suites:

- embedded math Rust suites: gcd 3/3, lcm 2/2, int_pow 2/2, int_sqrt 2/2
- upstream math KUnit suites: math-gcd 11/11, math-int_pow 9/9, math-int_sqrt 21/21
- embedded CRC Rust suites: crc4 3/3, crc7 4/4, crc8 4/4, crc16 4/4, crc-ccitt 3/3, crc-itu-t 3/3
- complete C ABI CRC suite with benchmarks: 26/26

QEMU exits with timeout status because this tiny VM cannot power off (`Power off not available: System halted instead`); the KUnit and module markers completed before timeout.

## Limitations

This is a cloud reproduction of the existing x86-64 tiny-QEMU checkpoint, not a new migration slice, production validation, multi-architecture validation, sanitizer result, or controlled performance benchmark.
