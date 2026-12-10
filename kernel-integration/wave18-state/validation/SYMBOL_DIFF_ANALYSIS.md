# Symbol diff analysis (2026-12-10)

121 x86 sample diffs were classified:
- onlyC + matching mangled onlyR name: deterministic fix by adding #[no_mangle]
  (applied; validated on 1 file / 4 symbols). The rest of this class was
  already handled or failed compile and was reverted.
- Missing C globals with no Rust counterpart: functions not yet implemented in
  the draft (semantic gap), or C macro-generated symbols (static_call
  trampolines, e.g. __SCT__apic_call_*) that Rust cannot express directly.
- Extra Rust globals: initcall/static items emitted with global linkage; these
  need per-file linkage alignment.

This confirms the diff queue is a mix of mechanical linkage fixes and genuine
semantic gaps; the mechanical subclass is now automated in fix_syms.py.
