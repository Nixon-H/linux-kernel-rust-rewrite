# Batch 0161: lib/test-kstrtox.c — upstream kstrto* validation harness

## Scope

`lib/test-kstrtox.c` (924 lines upstream) migrated to `lib/test_kstrtox_rust.rs`;
validation-config flip `CONFIG_TEST_KSTRTOX=m->y`. The harness validates the
already-migrated kstrtox integer-parsing implementation against upstream's
complete vector set: **591 cases across 24 tables** covering every width
(u8/u16/u32/u64), signedness, base (0/2/8/10/16), fixed-point dec64 scales,
overflow boundaries, and rejection classes.

## Validation evidence

1. **Per-object compile**: RC=0, zero errors, zero warnings.
2. **Full build**: RC=0; objtool state identical to baseline (same 7 residual
   altinstr lines, no new classes).
3. **Boot validation** (`qemu-0161.log`) — passed first boot:
   - `ok 1 upstream_kstrtox_vectors_pass`, `ok 41 test_kstrtox_rust`.
   - Pre-existing embedded `kstrtox_rust` suite also passes 4/4.
   - Zero unexpected-accept/unexpected-reject/wrong-value failures — every
     one of the 591 vectors produces exactly upstream's result through the
     migrated implementation, including overflow-boundary and
     fixed-point-scale semantics.
   - Zero `not ok`/panic/BUG/WARNING boot-wide; 790 passing test lines; no
     regressions.
4. **Patch byte-exact**: forward and reverse verified for all touched files.

## Transcription notes

- Tables transcribed **mechanically** (generator script): C string literals
  map to Rust c-string literals (shared escape syntax), octal/hex integer
  literals converted preserving values (`0177ULL` -> `0o177`), symbolic
  constants mapped (`LLONG_MIN` -> `i64::MIN` etc). Row-for-row count
  verified: 591/591.
- TEST_OK/TEST_FAIL macros transcribed as Rust macro_rules with exact
  upstream polarity: ok requires rv == 0 AND res == expected; fail requires
  rv < 0. Failure counting replaces WARN (compiled out under CONFIG_BUG=n —
  the C original is validation-blind in this config), strictly stronger.
- Inline delegations resolved exactly as upstream's preprocessor resolves
  them: kstrtou64/kstrtos64 -> kstrtoull/kstrtoll, kstrtou32/kstrtos32 ->
  kstrtouint/kstrtoint.
- kernel-c_char vs core-c_char pointer type mismatch resolved by explicit
  cast at the FFI boundary — bit-identical pointer value, type-level only.
- Upstream init is non-failing (no EAGAIN quirk here); transcribed as such.
