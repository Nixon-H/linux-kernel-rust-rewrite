# Symbol-parity audit attempt (2026-12-10)

- Pairs attempted: 4,864 compiled drafts with corresponding C sources.
- C objects built via explicit kbuild targets failed for 4,863 because sources
  are non-x86, Documentation/, tools/, or not in any enabled obj-y rule in this
  x86 config. Explicit make targets cannot build them.
- Identical: 1. Diff: 0. No C object: 4,863.
- Meaning: kbuild-based symbol parity is only applicable to the x86-buildable
  subset (the earlier ~140 gate set). The proven fixture remains xfrm_state.c
  (63/63 identical symbols, link, boot).
- Next step: per-file C compilation using kbuild's c_flags for the file rather
  than obj-y targets.
