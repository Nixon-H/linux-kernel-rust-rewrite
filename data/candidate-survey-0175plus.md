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


## Classifier-validated inventory state (post-0175 audit)
Available-in-validation-config unmigrated files (buildable now):
- test_rhashtable (890) — target migrated, strong candidate
- test_bitmap (1606) — target migrated, strong candidate
- test_xarray (2278) — target migrated, strong candidate
- kunit_iov_iter (1250) — target migrated, strong candidate
- scanf/printf_kunit — unmigrated-target coupled (circular)
- usercopy_kunit — uaccess infrastructure needed
- test_objpool — kthread/hrtimer infrastructure needed

Config-ceilinged small remainder: mostly infrastructure-coupled
(notifier-error-inject family, test_static_keys, test_debug_virtual,
test_ubsan, test_dynamic_debug) or low-validation-value compile-smoke
tests (list-private-test). ref_tracker target unmigrated — test
validates nothing Rust.

## Next-phase guidance for continuation
The micro-batch vein is exhausted. Recommended priority order:
1. test_bitmap (1606) — deepest validation of the migrated bitmap
   machinery that cpumask/bitops infrastructure depends on kernel-wide.
   Mostly mechanical table/macro extraction.
2. overflow_kunit (1262) — extraction analysis already complete (see
   above); pure arithmetic, zero infrastructure blockers.
3. test_rhashtable (890) — concurrency-adjacent validation of migrated
   rhashtable.
4. kunit_iov_iter (1250) — validates migrated iov_iter.
5. Infrastructure batches: x86 atomic bitops (unblocks bitops_kunit +
   kernel-wide migration), uaccess exception tables (unblocks
   usercopy), kthread (unblocks objpool/ratelimit-stress).
