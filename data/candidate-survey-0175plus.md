# Candidate survey post-0174 (lib/tests vein state)

## Analyzed and deferred with rationale
- **overflow_kunit** (1262 lines): mechanically extractable arithmetic
  tables (155 rows) + shift semantics + allocation family tests. The
  right next large batch. Key semantics already mapped:
  check_add_overflow = infinite-precision compute + type-fit check
  (Rust: wide-type checked arithmetic); check_shl_overflow has subtle
  C promotion semantics on narrow types (documented in overflow.h
  lines 192-202); allocation tests need 11 allocator families incl.
  devm/kunit_device_register infra. Estimated multi-session batch;
  extractor investment reusable for string_helpers/printf.
- **string_helpers_kunit** (640): dense escape-table conversion, needs
  C-string-literal converter. Target migrated.
- **test_hash**: descoped — targets full_name_hash/hashlen_string are
  still C inside fs/namei.c (lines 2403-2446); cross-validation would
  test C against itself with no migrated implementation validated.
- **bitops_kunit**: needs x86 atomic bitops (set_bit/clear_bit/
  test_and_*) inline-asm migration — infrastructure batch, high value
  kernel-wide. HAVE_ARCH migration candidate.
- **shdi3_kunit**: arch-inapplicable to x86_64 (config dependency).
- **is_signed_type_kunit**: tautological in Rust.
- **kunit_iov_iter** (1250): target migrated — highest-value large
  remaining test.
- **memcpy/fortify/checksum/scanf/printf/string**: arch-asm or
  unmigrated-target coupled.
- **usercopy**: x86 get/put_user exception-table infrastructure.
- **test_objpool**: kthread/hrtimer concurrency infra.

## Strategic note
The lib/tests leaf vein is nearly exhausted. Next phases: (1) the
large remaining tests above, (2) the bulk-migration pipeline the goal
mandates for non-test inventory, (3) arch infrastructure batches that
unblock whole classes (atomic bitops, uaccess, concurrency).
