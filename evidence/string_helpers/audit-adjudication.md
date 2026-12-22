# Audit adjudication — lib/string_helpers.c migration (batch 0147)

## Draft-stage audit (pre-integration, iceman-contributor-free)

The initial swarm audit of the implementation draft produced the following findings. Disposition:

1. **kstrdup_quotable ESC dictionary missing NUL terminator** — VALID. Fixed before integration:
   the dictionary is a 10-byte array `[0x0c,\n,\r,\t,0x0b,0x07,0x1b,\\,",0]` with explicit NUL,
   consumed by `strchr` as a NUL-terminated string exactly as upstream's `"\f\n\r\t\v\a\e\\\""` literal.
2. **string_get_size unit/divisor tables misindexed** — VALID in the draft. Fixed: tables are positional
   arrays indexed by `units_base` (STRING_UNITS_10=0, STRING_UNITS_2=1), matching upstream's designated
   initializers. A compile-time assertion `assert!(STRING_UNITS_10 == 0)` pins the ordering dependency.
3. **parse_int_array lost kzalloc_objs overflow-checked sizing** — VALID. Fixed: allocation uses kcalloc
   (the kernel's exact overflow-checked array allocation primitive) with count computed in wrapping c_int
   arithmetic, replicating `nints + 1` int semantics.
4. **match_string/__sysfs_match_string loop-counter width** — VALID in draft. Fixed: `index` is c_int,
   comparison `(index as usize) < n` replicates C's int→size_t usual-arithmetic conversion, increment is
   wrapping_add exactly as C int wraparound.
5. **Variadic FFI calls to snprintf/kasprintf unsound** — VALID. Fixed: fixed-arity adapter helpers
   (`rust_helper_snprintf_rem3`, `rust_helper_snprintf_size_line`, `rust_helper_kasprintf_prefix_index`)
   forward exactly the format strings and argument types of the upstream call sites.
6. **Export matrix missing** — VALID. Fixed: exact replication — 12 plain + 7 GPL unconditional exports,
   4 CONFIG_FORTIFY_SOURCE-gated plain exports with `#[cfg(CONFIG_FORTIFY_SOURCE = "y")]`.

## Post-correction independent reviews (final artifact, 3 reviewers)

- **revB (escape/unescape state machines, flag constants): NO FINDINGS.**
- **revA finding 1 — parse_int_array inconsistent count arithmetic** (`nints.wrapping_add(1)` for
  allocation vs plain `nints + 1` for get_options): VALID as an exactness improvement. Upstream uses the
  same int expression for both; plain Rust addition is not overflow-wrapping. Fixed in the final artifact:
  both sites use the same wrapping-computed `count` value. Behaviorally identical for all reachable inputs
  (nints is bounded by input string length), but the replication is now exact.
- **revA finding 2 / revC finding 1 — "missing C helper definitions for kmalloc/kfree/IS_ERR/PTR_ERR/
  WARN_ON/BUG"**: FALSE POSITIVE. Both reviewers saw only `rust/helpers/string_helpers.c` in isolation and
  revC explicitly hedged "unless supplied by another compiled helper unit, which is not shown in the
  provided artifacts". These primitive wrappers are shared across the migration series and live in other
  helper units: `rust_helper_kmalloc` in rust/helpers/slab.c, `rust_helper_kfree` in
  rust/helpers/scatterlist.c, `rust_helper_IS_ERR`/`rust_helper_PTR_ERR` in rust/helpers/err.c,
  `rust_helper_WARN_ON`/`rust_helper_BUG` in rust/helpers/bug.c. Empirical proof: the final kernel links
  with zero undefined symbols (ld rc=0) and `nm vmlinux` shows 4025 rust_helper symbols resident.

## Self-review exactness verifications performed

- string_unescape size accounting: SIZE_MAX substitution, pre-decrement loop condition, no underflow path
  (loop-exit invariant guarantees size >= 1 at every decrement), backslash-fallback write replication.
- unescape_hex/octal/space/special pointer advancement in success AND failure paths — exact.
- escape_passthrough/space/special/null/octal/hex write-if-in-bounds-but-always-advance accounting — exact.
- escape rule ordering and is_dict/is_append passthrough boolean structure — exact replication of upstream's
  `!(is_append || in_dict) && is_dict` / `!(is_append && in_dict)` forms.
- Flag constants verified bit-for-bit against include/linux/string_helpers.h: UNESCAPE bits 0-3, ESCAPE bits 0-8.
- kstrdup_quotable: flags ESCAPE_HEX, dictionary exactness, measurement-then-write double pass, WARN_ON recheck,
  dst[dlen] termination. NOT quote-wrapping (upstream name refers to quotable-safety, no quotes are added).
- kstrdup_quotable_cmdline trailing-NULL collapse: artifact's decrement-before-loop + test + decrement-in-body
  sequence is operation-identical to upstream's `while (--res >= 0 && buffer[res] == '\0')` pre-decrement loop.
- string_get_size verified line-by-line against upstream: Napier loops, remainder decimal conversion for
  STRING_UNITS_2 (>>10 after *1000), rounding carry propagation, tmp[j+1] truncation, UNK overflow case,
  final "%u%s%s%s%s" argument order.
- kasprintf_strarray allocates exactly n entries with no sentinel (test initially asserted a null terminator
  at index n — corrected as an out-of-bounds test bug, not an artifact bug).
- memcpy_and_pad copy/pad branch structure exact.
