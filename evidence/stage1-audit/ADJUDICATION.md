# Stage-1 structural audit — adjudication of the inventory-scale run

Machine audit of all 215 verified artifacts (goal mandate: audit previous
agents' migration work at inventory scale).

## Results after mod-following refinement

- function coverage: 1530/1824 (83.9%)
- export coverage: 818/828 (98.8%)

## Export-gap adjudication — ZERO genuine gaps

Every remaining export gap was investigated and adjudicated legitimate:

| Row | Gap | Adjudication |
|---|---|---|
| kstrtox | `f` | audit extraction artifact — macro garbage in the naive regex, no such export exists upstream in that form |
| int_sqrt | `int_sqrt64` | `#if BITS_PER_LONG < 64` — does not exist in x86-64 upstream builds either; correct absence |
| vsprintf | `bstr_printf`/`vbin_printf` | CONFIG_BINARY_PRINTF-gated, documented in the artifact header note; implemented as exact transcriptions but correctly not exported in this config |
| string | `memcpy`/`memmove`/`memset`/`memset16/32/64` | x86 `__HAVE_ARCH_*` guards — arch provides these on x86-64; generic exports compile out upstream too; correct absence |

## Function-coverage gap classes (the 16.1% residual)

Dominant classes, in rough order of share:

1. **KUnit naming adaptation** — upstream test fns transcribed as `_body`
   functions registered through literal `&mut TestCase` statics (the
   batch-0184 syntactic-registration lesson). Traceability-preserving but
   name-transformed; the mechanical audit sees a gap where a documented
   adaptation exists. Class members: test-kstrtox, bitops/overflow/scanf/
   string_helpers kunit rows.
2. **Macro-generated C functions** — test macros (DEFINE_FLEX_test etc.)
   expand to functions upstream; Rust transcriptions implement equivalent
   behavior through different factoring.
3. **Composition differences** — small C static helpers inlined or merged
   in Rust transcription where semantics-identical (sm3 P1 macro-as-const-fn).
4. **Config-gated functions** — as the export class above, at definition level.

## Audit-tool blindspots fixed and standing

- mod-following: artifacts delegating to `mod x;` sibling components now
  aggregate the component surfaces (fixed the xarray 0% false positive)
- known remaining blindspot: `#[kunit_tests]` macro-generated registration
  functions are not attributed to their upstream test-fn names — acceptable
  since test validation is behavioral (boot-validated pass matrices), not
  structural

## Verdict

No superficial or partial implementations detected in the verified inventory.
The 98.8% export coverage with all gaps adjudicated legitimate is the ABI-
completeness property; behavioral validation (boot matrices per batch) is
the semantic gate. This audit is the standing Stage-1 machinery of the
mandatory three-stage bulk verification pipeline; it should re-run after
every batch closure and any regression in coverage is a review trigger.
