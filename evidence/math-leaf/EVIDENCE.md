# Math leaf-library Rust migration evidence

Scope: Linux 7.3.7, x86-64, tiny KVM-backed QEMU configuration. This evidence covers four always-built-in math leaf files only and is not subsystem migration.

## Verified files

- `lib/math/gcd.c` -> `kernel-rust/lib/math/gcd.c.rs`
- `lib/math/lcm.c` -> `kernel-rust/lib/math/lcm.c.rs`
- `lib/math/int_pow.c` -> `kernel-rust/lib/math/int_pow.c.rs`
- `lib/math/int_sqrt.c` -> `kernel-rust/lib/math/int_sqrt.c.rs`

## Evidence

- `build-rust-math-leaf.log` records successful compilation of `gcd_rust.o`, `lcm_rust.o`, `int_pow_rust.o`, and `int_sqrt_rust.o` into the kernel.
- `module-symvers-math.txt` records the historical exports `gcd`, `lcm`, `lcm_not_zero`, `int_pow`, and `int_sqrt` from `vmlinux`.
- `qemu-math-leaf-kunit.log` records embedded Rust suites: gcd 3/3, lcm 2/2, int_pow 2/2, int_sqrt 2/2.
- The existing upstream C KUnit suites also pass against the Rust ABI implementations: math-gcd 11/11, math-int_pow 9/9, math-int_sqrt 21/21.
- The same boot still records the prior CRC module suite `pass:26 fail:0`, so the new math migration did not regress that validated slice in this configuration.
- `kernel-integration/linux-7.3.7/series` applies cleanly and reconstructs all 37 integration files byte-for-byte.

## Interoperability note

`gcd_export.c` retains `DEFINE_STATIC_KEY_TRUE(efficient_ffs_key)` because architecture code references that key. The Rust implementation uses an equivalent binary-GCD algorithm unconditionally; the key is ABI/architecture compatibility state, not checksum logic. The other small export shims emit only historical module-export metadata.

## Limitations

No performance comparison, non-x86 validation, production workload, sanitizer, or broad-config validation has been performed. These are built-in objects because upstream places them in `obj-y`; loadable-module object packaging is not applicable in the same way as the CRC tristate libraries.
