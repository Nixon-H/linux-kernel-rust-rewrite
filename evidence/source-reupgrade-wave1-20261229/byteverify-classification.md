# Wave-1 strict-byteverify divergence classification

Strict byteverify is used here as a divergence classifier, not as the acceptance
gate: these artifacts are genuine Rust source compiled by rustc/LLVM, while the
oracle objects were compiled by the kernel C compiler.  Exact compile, semantic
interface equality, behavioral differentials, integrated build, boot, and stress
are the correctness gates.

| unit | strict result | section/relocation delta | classification |
|---|---|---|---|
| `lib/llist` | expected FAIL | `.text` 115 oracle bytes vs 99 Rust bytes; relocations 6 vs 3; missing `.discard.addressable` | The entire relocation delta is exactly the three dead `.discard.addressable` export-addressability records.  The remaining text delta is ordinary compiler representation for the same acquire-load/retry/`lock cmpxchg` algorithm. |
| `lib/hweight` | expected FAIL | `.text` 270 vs 238; relocations 8 vs 4; missing `.discard.addressable` | The entire relocation delta is exactly the four dead `.discard.addressable` export records.  The SWAR arithmetic is pure and differentially exact; text layout is compiler representation.  This unit is config-dead on x86 because x86 does not select `GENERIC_HWEIGHT`; standalone oracle/interface/differential evidence applies, not linked-population execution. |
| `lib/list_sort` | expected FAIL | `.text` 435 vs 502; relocations 2 vs 3; missing `.discard.addressable` | Omitting the one dead `.discard.addressable` record would reduce the count by one, but rustc's localized `merge` helper has two explicit local `.text` PLT32 relocations where the C compiler's code shape does not.  Net +1 relocation and larger text are compiler representation, not interface or algorithm divergence. |
| `lib/cpumask` | expected FAIL | `.text` 275 vs 272; relocations 16 vs 13; missing `.discard.addressable` | The entire relocation-count delta is exactly the three dead `.discard.addressable` export records.  The ten semantic `.text` relocations are the same external/percpu composition in both objects, merely at different offsets and instruction ordering. |

`.discard.addressable` is intentionally omitted.  It is compiler-generated
`__ADDRESSABLE` export-expansion metadata discarded by the final link; carrying
dead bytes solely to satisfy strict byteverify would not improve behavioral or
interface fidelity.

Machine verifier outputs: `byteverify-expected-fail.json` for the original
three-unit batch and `byteverify-cpumask.json` for the cpumask replacement unit.
