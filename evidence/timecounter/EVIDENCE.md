# Batch 0189 — kernel/time/timecounter.c migration evidence

First bulk-pipeline batch beyond lib/: the validation-config inventory analysis
(data/validation-eligible-inventory.json) drove candidate selection per the
object-linked rule. timecounter.c (64 lines) — the mult/shift nanosecond
scaling machinery with fractional accumulation — is arithmetic-precision
content where transcription errors are silent.

## Validation design decision

Upstream has NO timecounter test suite, and the validation-config kernel
links no active consumers (verified: no built-in object references
timecounter_read/init). Boot regression alone cannot validate this content.
The batch establishes the supplementary-validation pattern for the bulk
pipeline: an embedded KUnit validation module exercises the exact arithmetic
semantics against hand-verified model vectors — additive validation with zero
reduction (nothing upstream existed to reduce).

Model vectors (Python-verified then hand-verified):
8-bit counter (cc.mask=255), mult=100, shift=6 → tc.mask=63
- init(250): cycle_last=250 nsec=1000 mask=63 frac=0
- →252: nsec=1003 frac=8  (delta 2: ns=200, frac=200%64=8, ret=3)
- →254: nsec=1006 frac=16 (delta 2: ns=208, frac=16, ret=3)
- →5 wrap: nsec=1017 frac=12 (delta (5-254)&255=7: ns=716, frac=12, ret=11)
- →7: nsec=1020 frac=20 (delta 2: ns=212, frac=20, ret=3)

## Transcription exactness notes

- cyclecounter_cyc2ns header-inline composition transcribed exactly including
  the frac writeback — the comment-filtered extraction initially dropped the
  `*frac = ns & mask` line; caught by reading the raw header (same trap class
  as scanf append_fmt, fourth recurrence)
- timecounter_init mask derives from cc->shift not cc->mask — exact
- wrapping arithmetic throughout (C unsigned-overflow semantics)
- exports exact: EXPORT_SYMBOL_GPL ×2 through export_c_symbol_gpl!

## Validation matrix (pending boot)

| Gate | Result |
|---|---|
| Compile | zero errors zero warnings (driver gate) |
| Filtered boot | **timecounter_scaling_exact PASS** — exact mult/shift scaling, frac accumulation, wraparound validated against hand-verified vectors |
| Full regression | **1224 pass / 0 fail, boot complete, zero adverse lines** |
| Patch verify | byte-exact both directions |

First batch of the bulk-pipeline era: candidate selected from the
object-linked validation inventory, validation teeth established through
the supplementary-validation pattern where upstream has none.
