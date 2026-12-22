# ML-DSA audit adjudication

## Independent review path

A separate read-only adversarial reviewer compared the Rust artifact with upstream `lib/crypto/mldsa.c` and the public header. The initial review returned **REJECT** because every errno return was sign-flipped. That finding was valid and material: positive values would have made malformed-input and signature-rejection paths look like success to normal kernel callers. The returns were corrected before integration validation.

The reviewer also questioned the use of `bindings::kmalloc`. That concern was adjudicated as not applicable to the actual integration because the patch intentionally adds `rust_helper_kmalloc(size, flags)`, whose body directly invokes the real upstream `kmalloc(size, flags)` static-inline/macro primitive. The final review explicitly accepted this as preferable to substituting `kmalloc_track_caller`; it is exact allocation-boundary infrastructure rather than migrated algorithm logic in C.

Additional corrections before final validation:

- removed the dead `_r1_unused` declaration;
- removed the one unnecessary nested `unsafe` block;
- replaced the inaccurate implication that `kmalloc` memory was already zeroed with explicit initialization of the fixed workspace before forming a Rust reference. This is a documented Rust initialization requirement; all logical fields retain upstream overwrite-before-use ordering, and the variable-length `z`/`h` regions are still first written by their decoders.

The final independent read-only review of the corrected artifact returned **ACCEPT WITH MINOR ISSUES**, with no blocker or major correctness, ABI, export, memory-layout, arithmetic, endianness, malformed-input, or KUnit-validity defect. A separate focused review of the exact final fixed-workspace initialization delta returned **ACCEPT**.

## External provider attempts

Per the requested swarm/provider split, two OpenRouter `stealth/tinsel-alpha` audit jobs were attempted. Both failed with HTTP 404 because the model is no longer served by any OpenRouter provider. A DeepSeek `deepseek-v4.1-flash` verification-only job was also attempted through OpenCode and failed with HTTP 429 because the OpenCode Go monthly usage limit is exhausted. These failed calls are recorded transparently and are **not** counted as review evidence.

The accepted independent review evidence is therefore the separate read-only adversarial review recorded in `audit/initial-readonly-review.md` and `audit/final-readonly-review.md`, plus the zero-warning clean build, exact export matrix, upstream in-kernel ML-DSA KUnit suite, embedded Rust KUnit suite, QEMU boot log, and byte-exact reconstruction evidence.

## Residual scope not claimed

- `CONFIG_CRYPTO_FIPS` boot-time ML-DSA self-test/module-init behavior;
- migration of `crypto/mldsa.c` and the crypto-API wrapper;
- migration of `include/crypto/mldsa.h` or FIPS test-vector headers as separate inventory rows;
- architecture-specific acceleration;
- loadable-module behavior and module metadata parity;
- non-x86 or big-endian runtime validation;
- broad consumer/runtime stress beyond the upstream KUnit suite;
- allocation-failure injection, sanitizers, randomized differential fuzzing, measured constant-time behavior, and performance parity.
