# Batch 0188 — printf_kunit migration evidence

## Scope

`lib/tests/printf_kunit.c` (upstream 1139 lines) → `lib/tests/printf_kunit_rust.rs`
(1137 lines Rust). The complete upstream printf validation suite — the widest
behavioral surface over the migrated vsprintf — with zero reduction: all 28
upstream case families transcribed exactly.

This closes the validation circle: Rust vsprintf validated by Rust printf
tests through the real kernel variadic ABI.

## Validation matrix

| Gate | Result |
|---|---|
| Compile | zero errors, zero warnings (driver gate) |
| Filtered boot `kunit.filter_glob=printf` | **24 pass / 4 skip / 0 fail** |
| Full boot regression | **1224 pass / 0 fail / 20 skip aggregate, zero WARN/BUG/Oops/panic** |
| Test registration | TEST_CASES object-verified, 28 literal registrations |

The 4 skips are exact upstream behavior: `hash_pointer`, `invalid_pointer`,
`kernel_ptr`, `errptr` invoke upstream's `kunit_skip` when the CRNG is not yet
initialized at test time — the skip composition (WRITE_ONCE status + scnprintf
comment + diverging `kunit_try_catch_throw`) validated live in-kernel.

## Implementation content

- **Six-check validation core exact** (upstream do_test): return-length check,
  pre/post-buffer canary verification, NUL-termination, beyond-NUL and
  beyond-buffer write detection, content comparison — each pass with
  C-variadic forwarding (va_copy clone semantics through VaList::clone)
- **Random truncation pass** through get_random_u32_inclusive + the
  kvasprintf allocation pass — upstream's four-pass structure exact
- **dentry runtime fixture**: upstream's self-referential static dentry array
  (impossible as a Rust static) constructed at runtime with byte-identical
  memory semantics — qstr union len/hash, d_shortname back-pointers, parent
  topology foo/bravo/alfa/romeo verified against upstream
- **fwnode**: software_node group registration, %pfw/%pfwf/%pfwP validation,
  exact kunit_skip composition on registration failure
- **flags**: page-flags decomposition (pft table), VM flag names, GFP name
  decoding + numeric fallback — config-derived constants computed from the
  actual enum order

## Defect caught by the harness (working as designed)

**`__GFP_BITS_MASK` off by one bit**: hardcoded as 0x7fffff from a preliminary
extraction; the correct config-derived value is 0xffffff (enum ends at
ZEROTAGS bit 23 since CONFIG_LOCKDEP and CONFIG_KASAN_HW_TAGS are absent;
LAST_BIT=24). The numeric-fallback %pGg cases failed `ret != elen` because
vsprintf — using the real compiled constants — correctly decoded bit 23 as
the named ZEROTAGS flag, producing longer output than the erroneous
expectation. The harness caught it on first boot; the audit red flag in
PRINTF-CONTINUATION.md had predicted exactly this weakness. Fixed by
computing the full chain from gfp_types.h with explicit config verification:
GFP_TRANSHUGE_LIGHT=0x1c20ca, GFP_TRANSHUGE=0x1c24ca, GFP_ATOMIC=0x820
(composites verified correct — they touch only low bits), MASK corrected.

Also during development: `kunit_get_current_test` is a static inline —
link error caught at vmlinux link, resolved through the established
`rust_helper_kunit_get_current_test` shim composition.

## Artifacts

- Canonical: `kernel-rust/lib/tests/printf_kunit.c.rs` (byte-exact with integrated)
- Integrated: `lib/tests/printf_kunit_rust.rs`
- Makefile: `printf_kunit.o` → `printf_kunit_rust.o`
- Upstream `lib/tests/printf_kunit.c` removed from the integration tree
- Boot logs: `boot-printf-final.log`, `boot-full-regression.log` in this directory
