# kstrtox migration evidence

Scope: Linux 7.3.7, tiny x86-64 QEMU/KUnit configuration only.

This checkpoint migrates `lib/kstrtox.c` to a genuine Rust implementation. There is no C fallback implementation and no C export shim. The Rust object is placed directly at the original `obj-y` position. Export metadata for the historical module-visible symbols is emitted directly from Rust.

Validation recorded here:

- warning-free kernel/module build; `bzImage` build `#23` produced
- embedded `kstrtox_rust` KUnit: pass 4, fail 0
- upstream `test-kstrtox` executed its strict parsing/overflow/boundary vectors with zero kernel WARN reports; its terminal `insmod` `Invalid argument` is the upstream harness artifact because the module intentionally returns `-EINVAL` after running tests
- upstream `scanf` KUnit module loaded and passed 10/10, exercising the cross-object `_parse_integer_fixup_radix`/`_parse_integer_limit` implementation through `simple_strto*` callers
- regression modules loaded; upstream `test_memcat_p` passed; boot reached `INITRAMFS_TESTS_COMPLETE`
- final QEMU log contains zero `WARNING`, zero `BUG:`, zero `Oops`, and zero kernel panic reports; QEMU exit 124 is the expected timeout after the harness halted rather than a test failure
- all historical `kstrto*`/`_kstrto*`/`kstrto*_from_user` exports are present in `Module.symvers`
- patch `0012` applies to the validated eleven-patch reconstruction and reconstructs the tested tree with zero `diff -qr --no-dereference` differences

The first implementation compile exposed a Rust FFI type mistake (`kernel::ffi::c_char` versus `core::ffi::c_char` for `CStr`). That was corrected before validation. The final compile is warning-free.

Limitations: x86-64-only tiny configuration. The `_from_user` functions are compile/link/export validated and use the kernel user-copy API, but no direct userspace-invoked runtime test is claimed in this checkpoint. No broad-config, non-x86, production, sanitizer, fuzzing, or full-subsystem migration claim is made.
