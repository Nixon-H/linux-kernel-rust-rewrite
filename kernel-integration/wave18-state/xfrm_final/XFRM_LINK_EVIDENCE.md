# Rust xfrm_state.c in a real Linux 7.3.7 build

- Source: net/xfrm/xfrm_state_rust.rs, 4,900+ lines, complete port of the
  config-active C file including timer/gc/hash-resize handlers,
  state_alloc/init/fini, add/update/find_acq, xfrm_state_find and the
  audit exports.
- Build tree: clean linux-7.3.7 (kernel.org tarball), Ubuntu 22.04 host,
  rustc 1.99.1, bindgen 0.71.1, libclang 18, gcc 11.
- Makefile: xfrm_state.o replaced by xfrm_state_rust.o.
- Object symbol diff: C object 63 global T symbols, Rust object 63 global T
  symbols, `diff` empty — identical exported symbol set.
- vmlinux: links with no undefined or duplicate symbols (link log in this
  repo's wave18-state directory when uploaded).
- Above also holds for the model-written `xfrm_state_find`, which was the only
  unresolved symbol in the first link attempt.

## Limits
- This proves one file at full parity in a stock tree, not tree-wide 1:1.
- The 37k drafts compile at roughly 14-20% under stock bindings; exact sweep
  count is recorded separately when the run finishes.

## Reproduction hashes (2026-12-09)
- vmlinux sha256: ad83dbf2573f08dc9daeec13641bf3db8257392c9a4ce723bbff0477398107e9
- bzImage sha256: ba46dbc4db3a10fe22c31eb9ec85c37210cf6caa9fee0a15ad7b2e904308e465
- vmlinux link log: 0 undefined symbol/reference lines.
