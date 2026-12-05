# di3 compiler-builtins Rust migration evidence

Covers lib/ashldi3.c, lib/ashrdi3.c, lib/lshrdi3.c, lib/muldi3.c, lib/cmpdi2.c, and lib/ucmpdi2.c as one validated batch.

- Canonical files: kernel-rust/lib/{ashldi3,ashrdi3,lshrdi3,muldi3,cmpdi2,ucmpdi2}.c.rs
- Representative canonical hash for ashldi3: 7707cb5bb2eaf39f05997d2797fb605f752ae091dcc7c3f0dd2bd33309ad15ec
- Patch: kernel-integration/linux-7.3.7/0100-di3-builtins-rust.patch
- Patch SHA256: 34799b5166eca31b81d4231df5f1fd52c33e182f6bce9da59d5aef0a9e14a0fb
- Reconstruction diff: zero bytes

## Build and runtime

- Final validation build #40: zero warning lines and zero error lines.
- QEMU reached INITRAMFS_ALIVE and INITRAMFS_TESTS_COMPLETE.
- Embedded KUnit suites all passed: ashldi3_rust, ashrdi3_rust, lshrdi3_rust, muldi3_rust, cmpdi2_rust, and ucmpdi2_rust.
- Tests cover zero/one/sign/min/max/cross-half/carry/wrapping edge cases and shift counts 0 through 63.
- Exact six plain upstream exports are present in module-symvers.txt; no GPL conversion and no extra target exports.

## Scope note

The GENERIC_LIB_* symbols are invisible architecture-selected bools and are not enabled by this x86-64 config. For runtime validation only, the six objects were temporarily force-linked with obj-y so their embedded KUnit tests executed. The final patch preserves the exact upstream conditional obj-config linkage shape for every file while replacing only implementation objects. Native 32-bit architecture/runtime validation, compiler-runtime consumer stress, and non-x86 validation are not claimed.

## Independent review

Independent verification reports are preserved in audit/ when available. Manual strict review corrected the foreign draft class of defects: invented module metadata was omitted, exact plain exports are generated, libgcc.h bindings were added, ucmpdi2 uses the upstream unsigned-long-long ABI, unused helpers and warnings were removed, and direct wrapping multiplication/comparison implementations preserve exact observable semantics.
