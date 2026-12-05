No concrete **BLOCKER/MAJOR/MINOR** defects found.

Residual risks / notes:

- **Lines 15–26**: `warn_on_once!` uses `kernel::warn_on!`, so the diagnostic file/line and text differ from C `WARN_ON_ONCE`. This is diagnostic-only and explicitly acknowledged; branch/return semantics match.
- **Lines 64, 79, 241**: casts between `c_ulong` and `usize` assume Linux ABI width equality for `unsigned long`/`size_t`. That invariant holds on Linux targets, but if violated, these conversions could differ from upstream C.
- **Lines 93–94**: the doc says the destination is always NUL-terminated unless zero-sized, but an oversized `count` returns `-E2BIG` without writing. This matches upstream C behavior and doc imprecision, so it is not a migration defect.
- **Lines 223–224**: the doc says the return is a character count, while the implementation returns byte count `j`. This matches upstream C code/comment, so it is an inherited documentation imprecision rather than a Rust migration defect.

All seven plain `EXPORT_SYMBOL` equivalents are present, and module name/description/license metadata match the upstream file.