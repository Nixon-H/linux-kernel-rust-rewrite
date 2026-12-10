# x86-scoped per-file symbol parity (2026-12-10)

Method: filter to x86-buildable sources (exclude non-x86 arch, Documentation,
tools, scripts, samples); compile C with generic kernel flags, Rust with the
kernel rustc line to objects; diff global symbols.

Sample of 400 x86 pairs:
- C build success: 248 (150 sources need file-specific flags)
- Rust object success: 248/248 (2 rustc failures)
- IDENTICAL global symbols: 127 (51%)
- DIFFERING: 121, with per-file onlyC/onlyR lists in cobj_ledger_x86_sample.txt

The differing sets are the actionable Gate-B queue: mostly Rust-exported names
that the C object keeps static/local, and missing config-gated exports.
xfrm_state.c remains the full-parity fixture (63/63, link, boot).
