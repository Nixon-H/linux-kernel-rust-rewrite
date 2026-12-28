# kernel/nstree — accepted divergences

## Lns_hw_orig/Lns_hw_repl/nstree_hweight32 (extra defined, unmangled) — NOISE CLASS

Same class as kernel/cred: global_asm-emitted composition elements requiring
referenceable labels where GCC uses symtab-invisible .LCn temporaries. Content
and section composition byte-verified identical; label visibility only differs.
Zero runtime effect. See evidence/cred/accepted-divergences.md for the full
experimental analysis (.L replication produces wrong GOTPCREL relocations).

For nstree specifically: the nstree_hweight32 alternatives-patch composition is
deliberate fidelity work replicating the x86 patched-callsite structure —
upstream achieves it through inline static machinery invisible in the symtab.
