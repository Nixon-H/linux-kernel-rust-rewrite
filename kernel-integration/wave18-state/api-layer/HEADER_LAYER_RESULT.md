# Bulk header acceptance result (2026-12-10)

- 150 subsystem headers from the failure-derived map were tested one by one:
  each added to rust/bindings/bindings_helper.h, full `prepare` required,
  auto-reverted on failure.
- ACCEPTED: 86; REJECTED: 14 (arch-generic conflicts); rest already present.
- Final include count: 245.
- Recompiled all 6,037 drafts whose first error was `cannot find type`:
  **66 newly compile (1.1%)**; the rest cascade into other missing symbols.
- New tree-wide compile tally: 4,905 + 66 = **4,971 / 37,078 (13.4%)**.
- Method validated: the earlier "all subsystem headers conflict" conclusion was
  an artifact of a broken insertion test; with correct insertion and full
  prepare gating, 86 headers are compatible.

## Missing-function class retest
- 1,885 drafts whose first error was `cannot find function` recompiled against
  the 245-header bindings + 322 inline wrappers: 26 newly compile.
- New tree-wide tally: 4,971 + 26 = **4,997 / 37,078 (13.5%)**.
