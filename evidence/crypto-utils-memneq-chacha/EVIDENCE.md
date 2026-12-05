# crypto utils, memneq and ChaCha wrapper pure-Rust migration evidence

## Scope

- Deleted `lib/crypto/utils.c` and replaced it with `lib/crypto/utils_rust.rs`
  (`__crypto_xor`, GPL export).
- Deleted `lib/crypto/memneq.c` and replaced it with `lib/crypto/memneq_rust.rs`
  (constant-time `__crypto_memneq`, plain export).
- Deleted `lib/crypto/chacha.c` and replaced it with `lib/crypto/chacha_rust.rs`
  (`chacha_crypt`, `hchacha_block`; GPL exports) on top of the already-Rust ChaCha block core.
- `lib/crypto/Makefile`: `libcryptoutils-y := memneq_rust.o utils_rust.o`,
  `libchacha-y := chacha_rust.o`.
- `rust/bindings/bindings_helper.h`: added `<crypto/utils.h>` (on top of the NH/ChaCha includes
  from 0110).
- No C fallback or shim.

## Artifact identity

| Artifact | SHA256 |
| --- | --- |
| `kernel-rust/lib/crypto/utils.c.rs` | `74134672e6b3f59893a70fdf35cdff7e133400b6817d5a87cfe2d6ce26945cab` |
| tested `lib/crypto/utils_rust.rs` (byte-identical) | `74134672e6b3f59893a70fdf35cdff7e133400b6817d5a87cfe2d6ce26945cab` |
| `kernel-rust/lib/crypto/memneq.c.rs` | `15be4ebfdff1eafc3b23225f088ab9a340f61d1e9786b2dd5097024528f8d999` |
| tested `lib/crypto/memneq_rust.rs` (byte-identical) | `15be4ebfdff1eafc3b23225f088ab9a340f61d1e9786b2dd5097024528f8d999` |
| `kernel-rust/lib/crypto/chacha.c.rs` | `78b58169721d8dac3a9e11fa5a3d7f13a9258bdef58eff747294781f0998d82c` |
| tested `lib/crypto/chacha_rust.rs` (byte-identical) | `78b58169721d8dac3a9e11fa5a3d7f13a9258bdef58eff747294781f0998d82c` |
| `kernel-integration/linux-7.3.7/0111-crypto-utils-memneq-chacha-rust.patch` | `6c387b1093573ee99ca52bb00d8c5f8209891bc4f6a22e3841d989e69314b7fa` |

`reconstruction.diff` is zero bytes.

## Build

- Kernel 7.3.7, x86_64, project LLVM/clang 23.1.7 and project Rust toolchain.
- Final incremental build: `BUILD_EXIT=0`, `grep -c "warning:"` = 0.
- Integration corrections during bring-up:
  - The first `__crypto_xor` draft had std `Vec`/`vec!`/`clone` tests, a confused tail-loop edit
    and invented module identity; it was returned to the swarm and revised to KUnit fixed-array
    tests, a plain `src2.add(1)` tail, and the composite `libcryptoutils` module identity.
  - The ChaCha wrapper now uses `bindings::chacha_state`, an unsafe extern block, no invented
    author metadata, and private constants. Its RFC 8439 §2.4.2 vector uses the correct
    encryption nonce (the draft had used the §2.3.2 block-function nonce); the round-trip test
    also passes.
  - memneq has no `module!` because `libcryptoutils` can only have one module identity/init;
    utils supplies it. The export keeps `#[inline(never)]` to preserve the non-inlined
    constant-time entry point.
- Test wiring caveat: `CONFIG_CRYPTO_LIB_UTILS` and `CONFIG_CRYPTO_LIB_CHACHA` are not enabled
  in the minimal test config, so the test tree linked the Rust objects standalone (`obj-y`).
  The final patch switches the real composite `libcryptoutils-y` and `libchacha-y` lines; the
  composite link itself was not exercised at runtime.

## Runtime / KUnit

QEMU boot with the project harness at `-smp 2`:

```
ok 44 crypto_utils_rust
# rust_memneq: pass:11 fail:0 skip:0 total:11
# rust_chacha: pass:2 fail:0 skip:0 total:2
INITRAMFS_TESTS_COMPLETE
```

- `crypto_utils_rust`: lengths 0..17, unaligned offsets, dst==src1 and dst==src2 aliasing, and
  bytewise reference comparison.
- `rust_memneq`: equal/differing 16-byte and 31-byte buffers, every differing byte position, and
  unaligned equal/differing 16/17-byte comparisons.
- `rust_chacha`: RFC 8439 §2.4.2 ChaCha20 encryption vector and a decrypt round-trip.

## Export matrix

- `nm vmlinux`: `__ksymtab___crypto_xor` (GPL), `__ksymtab___crypto_memneq` (plain),
  `__ksymtab_chacha_crypt` and `__ksymtab_hchacha_block` (GPL), matching upstream flavours.
- `modules.builtin.modinfo`: `libcryptoutils` carries the utils description/license; memneq adds
  no second module identity. `libchacha` carries the ChaCha description/license.
- No `utils.o`, `memneq.o` or `chacha.o` C object is linked.

## Independent audit

Tinsel/OpenRouter audits are in `audit/`. Findings and dispositions:

- memneq: no concrete defect. Residual risks accepted: binary-level constant-time and
  timing are unverified; export flavour was confirmed by the ksymtab check.
- crypto utils: the audit saw the production-code slice without the trailing `module!`, so
  its "metadata missing" blocker does not apply to the full file (the committed file has the
  composite `libcryptoutils` metadata). Its actionable MAJOR was dead helper functions in
  strict-alignment/32-bit configs: the read/write helpers are now cfg-gated to the configs
  that use them. The non-efficient path intentionally uses unaligned Rust accesses (safe,
  functionally equivalent, no aligned-cast performance claim).
- chacha wrapper: arch acceleration is documented as unavailable (generic path required);
  the composite `libchacha` module metadata no-op init is retained to preserve the upstream
  description/license. The actionable MINOR was the stream buffer alignment: it is now an
  `#[repr(align(8))]` wrapper matching the C `__aligned(sizeof(long))` guarantee.
- Constant-time properties have not been timing-tested.

## Not claimed

- No timing side-channel measurement for `__crypto_memneq`; only source-level constant-time
  structure and functional equality tests.
- ChaCha arch acceleration (`CONFIG_CRYPTO_LIB_CHACHA_ARCH`) is not available; the generic path
  is always used. No crypto API (skcipher/Adiantum) consumer test.
- No 32-bit or non-x86 build.
- The composite `libcryptoutils`/`libchacha` link was not runtime-tested; standalone KUnit
  objects were used.
- No performance benchmark and no claim about unrelated subsystems.
