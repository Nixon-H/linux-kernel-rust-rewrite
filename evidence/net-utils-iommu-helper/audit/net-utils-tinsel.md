**Audit basis:** Static inspection only. No compile, `modpost`, or KUnit run performed. Target kernel version, `bindings_helper.h`/bindgen allowlist, macro expansions for `#[export]`/`export_c_symbol!`, Makefile/Kconfig were not supplied. Items marked `[UNVERIFIED]` depend on those.

Core logic for stable, non-overlapping, readable `s` and writable `mac` matches C for pattern/length/don't-dirty. Blockers below are ABI/export/build, not that logic.

### BLOCKER

**B1. ABI type mismatch: `s`**
- C: `mac_pton(const char *s, u8 *mac)`, `strnlen(const char*, size_t)`
- Rust: `mac_pton(s: *const u8, mac: *mut c_uchar)`, `bindings::strnlen(s, MAC_ADDR_STR_LEN)`, `let sp = s.cast::<u8>()`
- On signed-`char` targets (e.g. x86_64) bindgen `strnlen` is `*const c_char` (`i8`); `*const u8` is a type error, no implicit cast. The redundant `cast::<u8>()` does not fix the `strnlen` call. On unsigned-`char` targets it may compile — arch-dependent failure.
- Machine ABI of pointers is identical; this is a compile-time blocker. Fix: `s: *const c_char`, derive `sp` from it, keep `mac: *mut c_uchar` (`u8` correct).
- `[UNVERIFIED]` exact `bindings::strnlen` signature/presence in target tree. If `strnlen` is not allowlisted/generated, same call site is unresolved-symbol compile failure.

**B2. Export flavor duplication / license mismatch**
- C: `EXPORT_SYMBOL(mac_pton)` — non-GPL `__ksymtab`, no namespace.
- Rust: both `#[export]` on the fn and `kernel::export_c_symbol!(mac_pton);`
- At most one mechanism is correct per tree version: `#[export]` in kernel-macros already emits `#[no_mangle]`+ksymtab registration in current trees; adding `export_c_symbol!` risks duplicate `__ksymtab`/symbol at link/`modpost`. In older trees `#[export]` may be unresolved. No evidence supplied that either emits non-GPL section vs `__ksymtab_gpl`, or no-namespace entry matching C. GPL-default would break existing non-GPL module users at `modpost`.
- `[UNVERIFIED]` macro definitions/version not supplied; expansion must be checked. Also unverified: `#[export]` symbol name is exactly `mac_pton` (extern "C" alone mangles).

**B3. Config/build integration absent**
- Supplied Rust is a single file. No Kconfig (`depends on RUST`), Makefile (`obj-... += net_utils_rust.o`), removal/conditionalisation of C `lib-y += net_utils.o`, built-in vs module decision, or `RUST=n` fallback.
- Consequences: symbol never built; or duplicate `mac_pton` if C+Rust both built; or unconditional C callers fail to link when `CONFIG_RUST=n` or Rust object is a module. Upstream merge impossible on this evidence.

### MAJOR

**M1. Unsafe contract incomplete — overlap/mutation `[INVALID-INPUT/UB ONLY]`**
- Doc requires readable `s`/writable `mac`, but does not forbid `s`/`mac` overlap or concurrent mutation of `s` during the call.
- Second loop re-reads `s[i*3]`, `s[i*3+1]` after writing `mac[i]`. Overlapping `mac==s` corrupts later reads (e.g. `mac[3]` overwrites `s[3]` needed for `i=1`). C has same re-read flaw; not a valid-input regression, but Rust unsafe contract must forbid overlap/race or cache validated bytes in loop 1.
- Null/short non-terminated `s`, short `mac`: UB in both C and Rust, excluded by readable/writable wording — not a regression. Doc should state non-null, stable, non-overlapping explicitly.

**M2. Hardcoded constants, unverified macro value**
- Rust: `ETH_ALEN=6`, `MAC_ADDR_STR_LEN=17`. Supplied C uses macros without values.
- `17` is deduced necessary for C code to accept valid MACs, but not verifiable from supplied ground truth. If upstream macro differs, all valid inputs break or over-read occurs. Prefer `bindings::ETH_ALEN`/`MAC_ADDR_STR_LEN` if generated; `[UNVERIFIED]` availability.

**M3. Tests do not lock exact semantics**
Existing: valid lower/upper, short, late invalid `g` at index 16, early `-` separator, don't-dirty for those.
Missing, concrete:
- Valid `len>17`: `01:23:45:67:89:abX`, `...ab:00` — C/Rust accept, ignore `s[17..]`. Surprising semantics untested.
- Valid mixed-case per nibble, `00:...`, `ff:...` boundaries.
- Invalid: `""`, length 16, embedded NUL `<17`, invalid hex at first/middle positions, invalid separator at last checked position index 14 (`i=4`), bytes `>=0x80`.
- Don't-dirty on failure at index 14 separator.
- Exactly-17-byte non-NUL-terminated buffer (CStr tests always NUL-terminated, would miss over-read of `s[17]`).
- `[UNVERIFIED]` `#[kunit_tests(net_utils_rust)]` name/build config matches Makefile crate; `c"..."` literals supported by target Rust version.

**M4. Per-unsafe-block SAFETY justification missing**
Each `strnlen`, `*sp.add(...)`, `*mac.add(...)` lacks inline `// SAFETY:` linking loop bounds + `strnlen>=17` guarantee + contract. Function doc alone likely fails kernel Rust review/lint.

### MINOR

**m1. `hex_to_bin_valid` invalid divergence `[INVALID-INPUT/UB ONLY]`**
- C `hex_to_bin(invalid) == -1`; Rust returns `0`. Unreachable for stable valid inputs (loop 1 validates). Reachable only if `s` mutated/aliased between loops: C `( -1<<4)|-1` truncated to `u8` differs from Rust `0x00`. Silent `0` masks the bug; add `debug_assert` or document precondition.

**m2. Type/cast inconsistency**
- `s: *const u8` vs `mac: *mut c_uchar`; redundant `s.cast::<u8>()`. Symptom of B1.

**m3. Safety doc phrasing**
- “NUL-terminated, or at least 17 readable bytes” should be: readable up to first NUL or 17 bytes, whichever first; non-null; no concurrent mutation; non-overlapping `s`/`mac`; `mac` writable for 6 bytes.

No other valid-input semantic divergence found by inspection: `is_ascii_hexdigit` matches kernel `isxdigit` for all `u8` (including `>=0x80` → false), separator short-circuit avoids reading `s[17]` for `i=5`, validation completes before any writes, `strnlen <17` check and ignore-trailing behaviour match C.