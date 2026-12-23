# Batch 0174 — hashtable_test migration evidence

## Scope
`lib/tests/hashtable_test.c` -> `lib/tests/hashtable_test_rust.rs`
(canonical `kernel-rust/lib/tests/hashtable_test.c.rs`). Validates the
intrusive hlist/hashtable macro-layer semantics (bucket selection via
golden-ratio hash_32, head insertion, safe deletion during iteration,
possible-bucket iteration) transcribed into Rust.

## Validation
- Compile: RC=0, zero warnings.
- Full build: RC=0.
- QEMU boot (`logs/boot-0174.log`): `hashtable_rust: pass:9 fail:0`,
  `ok 69 hashtable_rust`; zero boot-wide failures, no panic/Oops.
- Patch byte-exact verified forward and reverse.

## Transcription notes
- hlist machinery transcribed as unsafe fns mirroring list.h exactly
  (WRITE_ONCE as plain writes — single-threaded KUnit context).
- hash_min for int keys: hash_32 = golden-ratio wrapping multiply,
  high bits — transcribed exactly.
- DEFINE_HASHTABLE static zero-init mirrored with fixed const arrays
  (def_hashtable! macro computing 1<<bits in type position).
- Documented upstream-adjacent note: upstream's buckets[] locals are
  technically read uninitialized in edge paths; transcription
  zero-initializes with identical validation coverage (the count- and
  visited-based assertions carry the actual invariants).
