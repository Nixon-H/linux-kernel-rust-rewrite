# Kernel API compatibility layer (stock 7.3.7)

- compat_auto.c: generated __rust_helper wrappers for static-inline kernel APIs
  missing from the stock bindings; every wrapper was compiled by the kernel
  build (bindgen_helpers) — incompatible ones were pruned automatically.
  Wrappers: 322
- bindings_helper.h: extended include set (100+ headers) used to regenerate
  kernel bindings.
- helper-names.txt: list of exposed API names.
- Each wrapper forwards exactly to the real kernel inline; no stubs.
