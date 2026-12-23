# Evidence: lib/rhashtable.c pure-Rust migration (batch 0148)

## Artifact identity (byte-exact, canonical == tested)
- Rust artifact `lib/rhashtable_rust.rs`
  sha256 `e39528763227679b08e62ba51d569db3b34f3acbc9511a34ce202d3e103cb588`, 79,040 bytes, 2,143 lines
- Migration helpers `rust/helpers/rhashtable.c`
  sha256 `18bdecae33c7a256e02c7f51c3d1cb2fdce5ed4e8b8adaef3710f32e70ec1705`, 11,061 bytes, 327 lines
- Upstream reference `lib/rhashtable.c` (7.3.7), untouched by all prior series patches

## Build validation
- Per-object compile `lib/rhashtable_rust.o`: RC=0, **zero errors, zero warnings**
- Full kernel build (net-enabled validated lineage config): RC=0, bzImage ready, zero errors
- Compile-cycle fixes during validation, all root-caused: `__GFP_NOFAIL` cast-expression
  macro absent from bindings reconstructed exactly via `___GFP_NOFAIL_BIT` bit-shift;
  unnecessary unsafe blocks around `addr_of!` removed; missing documentation added.

## Runtime validation (QEMU boot, rootless harness)
- Boot reached INITRAMFS_TESTS_COMPLETE; zero panics/BUG/WARNINGs in entire log.
- Embedded suite `rhashtable_rust`: **pass 6 / fail 0 / total 6** (`ok 25 rhashtable_rust`)
- Upstream `TEST_RHASHTABLE` boot test against the migrated implementation:
  - Test 00-03: 50,000 keys added per iteration; traversal exact
    (counted=50000, nelems=50000, zero loss, zero table-jumps) in all iterations
  - `Testing rhashtable_next_key: pass`
  - Concurrent access from 10 threads: **0 failed, rhltable test returns 0** (pass)

## Export matrix (binary-verified in object `.export_symbol` section)
- 15/15 exports present, all GPL — exact upstream license matrix (rhashtable exports
  are uniformly EXPORT_SYMBOL_GPL upstream); zero wrongly-plain, zero missing.

## Validation environment note
- First batch validated on the reconstructed local toolchain (rustc 1.100.1 / clang 23.1.7 /
  bindgen 0.72.1 exact-match to VM evidence hashes) after the org billing outage;
  integration tree reconstructed byte-exact against the batch-0147 manifest before integration.
