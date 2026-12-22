FINDING 1: parse_int_array uses inconsistent `nints + 1` arithmetic for allocation vs. parsing
- Section: `parse_int_array`
- Lines: `let count = nints.wrapping_add(1);` / `rust_helper_kcalloc(count as usize, ...)` / `bindings::get_options(buf as *const u8, nints + 1, ints);`
- Upstream C:
  ```c
  ints = kzalloc_objs(*ints, nints + 1);
  ...
  get_options(buf, nints + 1, ints);
  ```
  The same `nints + 1` C `int` expression is used for both the element count and `get_options`'s `max_count`.
- Issue: The Rust code computes the allocation count as `nints.wrapping_add(1)` but passes the plain Rust `nints + 1` to `get_options`. In debug Rust builds this can panic on signed overflow, and in release it is only incidentally equivalent; it is not the same expression/value source as the allocation count. The second argument should use the same `count` value (or the same wrapping addition) to preserve the upstream single-expression semantics.
- Fix: pass `count` (or `nints.wrapping_add(1)`) to `get_options`.

FINDING 2: helper C file is missing wrappers declared/required by the Rust artifact
- Section: `rust/helpers/string_helpers.c` vs. Rust `extern "C"` block / focus-area call sites (`parse_int_array_user`, `kstrdup_quotable`, `kstrdup_quotable_cmdline`, `kstrdup_quotable_file`, `kfree_strarray`, fortify path)
- Rust declarations present: `rust_helper_kmalloc`, `rust_helper_kfree`, `rust_helper_IS_ERR`, `rust_helper_PTR_ERR`, `rust_helper_WARN_ON`, `rust_helper_BUG`.
- Helper C definitions present: only `kcalloc`, ctype/hex helpers, `do_div_u64`, fixed-arity snprintf/kasprintf adapters, `devres_alloc`, and `WARN_buffer_overflow`; no definitions for the six symbols above.
- Upstream C uses the corresponding primitives/macros: `kmalloc`/`kfree` (`parse_int_array_user`/quotable family/strarray), `IS_ERR`/`PTR_ERR` (`parse_int_array_user`, `kstrdup_quotable_file`), `WARN_ON` (`kstrdup_quotable`), and `BUG()` (`__fortify_panic`).
- Issue: The final artifact cannot link as provided because these declared primitive wrappers have no C definitions. This is an actionable migration defect in the exact artifact (missing primitive-only wrappers required by the contract); it prevents the listed focus-area functions from being built/validated with the same primitives as upstream.
- Fix: add primitive-only wrappers in `rust/helpers/string_helpers.c` for `kmalloc`, `kfree`, `IS_ERR`, `PTR_ERR`, `WARN_ON`, and `BUG()`, matching the existing wrapper style.