# Independent audit adjudication — Wave 7 textsearch core

Model: `stealth/tinsel-alpha` via OpenRouter, verify-only. Claims checked against
`lib/textsearch.c`, `include/linux/textsearch.h`, and the gate configuration.

## Accepted and fixed

- **D3 — misaligned `TsLinearState` dereference.** `ts_state.cb` is at offset 4, so
  casting it to an 8-byte-aligned Rust struct was UB. The code now reads/writes the
  length and pointer with `ptr::read_unaligned`/`write_unaligned` at explicit offsets
  (`0` and `8`), matching the C `ts_linear_state` layout.
- **D4 — duplicate scan dereferenced a possibly-NULL `entry.name`.** A NULL check was
  added, matching `lookup_locked`.
- **D9 — missing layout guards.** Compile-time assertions were added:
  `TsOps == 72`, `TsConfig == 32`, `TsState == 52`, `offset_of!(TsState, cb) == 4`.
- **D10 — `errno_of(NULL)` returned success.** It now returns `c_int::MIN` for NULL, so
  a NULL configuration fails the KUnit assertion instead of passing and crashing later.
- **D1 — raw zeroed spinlock.** Accepted as config-scoped. The source now refuses to
  compile when `CONFIG_DEBUG_SPINLOCK`, `CONFIG_PROVE_LOCKING` or `CONFIG_LOCKDEP` is
  enabled. The gate has all three off, where zero is the unlocked representation. The
  non-zero-unlocked architecture case is not portably detectable and remains a stated
  limitation.

## Accepted as documented limitations

- **D2 — no module pin between lookup and destroy.** `CONFIG_MODULE_UNLOAD=n` in this
  build, where C `try_module_get`/`module_put` are compile-time no-ops. With unload
  enabled this port would need a real pin; that configuration is explicitly out of
  scope. The ops-lifetime contract is documented in the safety comments.
- **D5 — fixed 16-slot registry.** In-tree `kmp`/`bm`/`fsm` fit; the 17th registration
  returns `-ENOMEM`, unlike the unbounded C list.
- **D6 — autoload names >60 chars are truncated.** This mirrors the C `request_module`
  format buffer truncation; no overflow.
- **D7 — NULL from an algorithm init becomes `-ENOMEM`.** C would dereference NULL;
  correct C inits always return `ERR_PTR`, so this is unreachable in practice.
- **D11 — KUnit depends on built-in `kmp`/`bm`.** The gate force-builds those C
  algorithms; this is test-harness wiring, not a production behavior claim.
- **D12 — dummy stack ops could remain registered on a KUnit panic.** Test-only; a
  failed assertion aborts the suite.
- **D13 — second-match test uses the private `ts_next`.** The C public API exposes
  `textsearch_next` only as a header inline over the same callback, so this is the
  same operation; coverage wording is noted.

## Rejected with source evidence

- **D8 — export licence.** The audit guessed `EXPORT_SYMBOL_GPL`. This tree's
  `lib/textsearch.c` uses plain `EXPORT_SYMBOL` for all five symbols
  (`textsearch_register`, `textsearch_unregister`, `textsearch_find_continuous`,
  `textsearch_prepare`, `textsearch_destroy`). The Rust `export_c_symbol!` calls are
  therefore correct, not a GPL regression.

## Residual risk

Model review is not proof. The binding evidence is the warning-free build, the 4/4 KUnit
suite with real C algorithm consumers, the export matrix and the exact reconstruction.
RCU-reader serialization, module-unload pinning, non-x86 unlocked-spinlock layout and the
16-slot cap remain explicit limitations.
