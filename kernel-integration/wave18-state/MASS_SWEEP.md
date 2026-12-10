# Tree-wide compile sweep — Linux 7.3.7 + wave-18 drafts

## Measured result (2026-12-10)
- Drafts in tree: 37,078 (`*_rust.rs` restored from the GitHub wave-18 archive).
- Compiled with the kernel's real rustc command line (metadata build, `-A warnings`):
  **4,844 / 37,078 (13.1%)**. A second pass over the 7,922 bindings-affected
  failures added 17 more; final tally **4,861**; a third targeted pass over the 550 header-blocked failures added 14 more, final **4,875**.
- Compiled-list sha256: d75d78f838f9cadc793559e9f6458d2b3547141a513ef6fca74a6fed5c7ede1f
  (`compiled_rust.txt`, 4,844 entries; the 17 pass-2 additions are listed in
  `pass2_list.txt` successes in `mass_pass2.log`).
- Per top-level directory of the 4,844: drivers 2110, tools 1060, arch 904,
  lib 206, fs 133, sound 130, net 85, rust 62, samples 55, kernel 38.

## What was fixed to get here
- `kernel::export_c_symbol*!` compatibility macros added to the stock crate.
- Helper wrappers added to stock `rust/helpers`: spin_lock_bh/unlock_bh,
  refcount_inc_not_zero, schedule_work, list_add/list_move_tail,
  seqcount begin/retry/write, warn_on_once, plus the xfrm helper set.
- Bindings header set extended from 0 to 94 includes (net/xfrm, crypto/aead,
  regmap, regulator, rtc, spi, watchdog, reset, clk, thermal, clocksource,
  rcupdate, input, phy, iio, fb, hid, pm_domain, serial_core, scsi_host).
- 718 explicit-NUL C-string literals repaired; 1,630 `module!` `author:` keys
  renamed to `authors:`; `__LOG_PREFIX` injected where print macros need it;
  `core::ffi`/`size_t` imports injected for the affected files.

## Failure composition (first pass, 32,234 failures)
- Semantic/"other": 23,934 (missing old-tree APIs, mismatched types,
  Send/Sync, parameter/static shadowing).
- Missing type after bindings extension: 6,037 (mostly per-subsystem structs
  still not in bindgen's fixed header set).
- Missing function: 1,885.
- Residual null strings: 364; author key: 8; __LOG_PREFIX: 6.

## Honest limits
- 13% compilation is the real ceiling of these drafts against stock bindings;
  it is not 10k and not tree-wide 1:1.
- Compilation here is rustc metadata acceptance, not kernel linkage. Only
  xfrm_state.c was taken through full `vmlinux` link (63/63 identical symbols).
- Raising the number requires per-file semantic repair (the earlier measured
  acceptance rate for model repair was ~3%), not more compiling.

## Provider repair pass (final)
- 3,000 failing files queued, SubQ savant, 8 concurrent, two attempts each,
  every candidate compile-gated and reverted on failure.
- Accepted: 18 / 3,000 (0.6%), listed in repair_accepted.txt.
- Final compile tally: 4,844 + 17 + 14 + 18 = **4,893 / 37,078 (13.2%)**.

## Function-scoped repair pilot (final)
- 800 smallest failures, error-driven single-function patches, 8 threads, 6
  iterations each, compile-gated with revert.
- Accepted 4/581 attempted (0.7%) before stop — same ceiling as full-file repair.
- Cumulative final compile tally: 4,893 + 4 = **4,897 / 37,078 (13.2%)**.

## Helper-name normalization pass
- 397 failures were exactly `bindings::rust_helper_*` naming; renamed to the
  stock bindgen convention and retested. Only 7 converted (390 still fail), so
  the stock helper table does not expose those callables either.
- Cumulative final compile tally: 4,897 + 7 = **4,904 / 37,078 (13.2%)**.

## Full semantic-rewrite campaign (final)
- 4,000 smallest failures, full regeneration from C against stock bindings,
  explicit API contract, 3 error-feedback iterations, 10-way concurrency.
- Result: **15 accepted / 3,189 attempted (0.47%)**; stopped.
- Cumulative compile tally: 4,904 + 15 = **4,919 / 37,078 (13.2%)**.
