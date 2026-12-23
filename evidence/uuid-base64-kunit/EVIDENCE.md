# Batch 0170 — uuid_kunit + base64_kunit migration evidence

## Scope

- `lib/tests/uuid_kunit.c` (8 test cases) → `lib/tests/uuid_kunit_rust.rs`
- `lib/tests/base64_kunit.c` (4 test cases) → `lib/tests/base64_kunit_rust.rs`
- Makefile wiring switched for both. CONFIG_BASE64_KUNIT flipped m→y for
  boot validation (enablement pattern precedent: batches 0157/0166).

## Targets under test

Both validate already-migrated implementations: `lib/uuid_rust.rs`
(parse/generate, byte-order machinery) and `lib/base64_rust.rs`
(encode/decode across STD/URLSAFE/IMAP variants).

## Validation evidence

- Object compiles: both RC=0, zero warnings.
- Full kernel build: RC=0; zero UACCESS objtool warnings.
- QEMU boot validation (`logs/boot-0170.log`):
  - `uuid_kunit_rust: pass:8 fail:0 skip:0 total:8` — parse valid/invalid
    round-trips byte-exact across LE/BE layouts, version/variant bit
    checks on all four generation paths.
  - `base64_kunit_rust: pass:4 fail:0 skip:0 total:4` — full encode/
    decode vector tables with and without padding, all error cases
    including embedded-NUL inputs, URLSAFE/IMAP alphabet-variant
    equivalence and round-trip, plus the upstream performance harness.
  - Zero `not ok` lines boot-wide; 667 pass lines.

## Notable adaptations (documented in artifact headers)

- base64 perf-test kmalloc replaced by fixed stack arrays (max upstream
  case 1024B in / 1368B out); timings informational only.
- ktime_get_ns as ktime_get (ktime_t is the ns scalar here); div64_u64
  as native division.
- kernel FFI c_char is u8 — byte buffers typed accordingly.

## usercopy_kunit deferral note

usercopy_kunit was originally scoped into this batch but requires
transcribing x86 get_user/put_user inline-asm exception-table machinery
(do_get_user_call size dispatch) — a new infrastructure class. Deferred
for a dedicated batch, recorded in REMAINING_ISSUES candidates.

## Closure

- Series patch `0170-uuid-base64-kunit-rust.patch` byte-exact verified
  both directions.
- Manifest: patch_series 140, artifacts 194, deletions 191, control file
  `lib/tests/Makefile` bytes+sha256 refreshed.
