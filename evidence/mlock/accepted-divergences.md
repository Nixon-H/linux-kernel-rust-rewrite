# mm/mlock — accepted divergences

## mlock_walk_ops.1 (missing defined) — COMPILER-CLONE NOISE CLASS

The oracle's `mlock_walk_ops.1` is a GCC constant-clone of the walk_ops struct.
Content verified byte-composition-equal: single pointer relocation targeting
mlock_pte_range in both objects (oracle spells it .text+0xe80 section-relative,
rust uses the symbol name — both resolve to the same localized function at
final link; documented representation class). The struct is eleven callback
slots of which exactly one (pte_entry=mlock_pte_range) is non-null in both.
GCC's clone-suffix naming is compiler-representation noise, not semantics.
