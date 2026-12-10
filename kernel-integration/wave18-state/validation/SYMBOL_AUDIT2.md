# Per-file symbol-parity audit v2 (2026-12-10)

Method: compile the original C source with its own kbuild .cmd flags (or a
generic kernel flag set when absent), compile the Rust draft to an object with
the kernel rustc line, and diff global symbols (T/D/B/C/R).

Sample of 300 compiled drafts:
- C build with available flags: 54
- Rust object build: 54/54
- IDENTICAL global symbol sets: 44
- DIFFERING: 10 (see cobj_ledger2.txt: onlyC/onlyR lists)
- C build unavailable (no .cmd, non-obj-y): 246

Interpretation: for files where the C object can be built, 81% (44/54) have
exactly matching global symbols; the 10 diffs are concrete, reviewable parity
defects. The fully proven fixture remains xfrm_state.c (63/63, link, boot).
