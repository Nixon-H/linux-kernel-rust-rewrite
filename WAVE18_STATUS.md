# Wave 18 status (honest)

Updated: 2026-12-07

## Carried-in baseline
137 VERIFIED files, committed at `f2c1d58` on `zcode/parallel-lib-batch-20261205`.
Batch-17 "22 survivors" were never compiled by their gate (CONFIG_NET off, kunit.enable=0)
and remain drafts. They were quarantined to `/home/ubuntu/w18/quarantine/`.

## Draft pipeline this session
| Batch | Pool | Drafts written | Notes |
|---|---|---|---|
| w18 batch 1 | 600 smallest C files | 566 | tinsel (90), beam (218+147), deepseek (111) |
| w18 batch 2 | next 300 C files | 264 | beam |
| w18 batch 3 | next 300 C files | 141 | beam, 154 provider failures |
| repair round 1 | 122 failures | 120 | compiler-error-fed |
| repair round 2 | 513 failures | 510 | compiler-error-fed |

Drafts are on local disk (`src600`, `src1200`, `src1500`) and staged on the VM.

## Gate results (per-object compile, wave config)
- First gate: 53 PASS / 513 FAIL of 566 (9.4%).
- Post-repair audit by a second agent: 85 / 566 compile-clean, 78 with exact export parity.
- 0 files are verified end-to-end (no full link + boot + KUnit evidence yet).

## Incident: shared build tree
Automated gate/revert scripts removed and duplicated Makefile lines in the shared VM tree
(`/home/ubuntu/zcode-lockdep-src`), including lines belonging to the 137 verified files.
The link now fails on a handful of symbols (`group_cpus_evenly`, `polynomial_calc`,
`real_mode_blob`). Recovery in progress from a pristine linux-7.3.7 tarball plus the
integration patch series 0116-0128.

## Environment constraints
- Devin VM reboots roughly every 15-20 minutes; long builds are frequently killed.
- Tinsel: OpenRouter free daily quota exhausted (1000/day).
- DeepSeek subagents in the Claude harness return model_not_found; OpenCode HTTP swarms work.
- Claude subagent concurrency cap: 20.

## Next
1. Pristine tree + patches = ground-truth integration of the 137 verified files.
2. Integrate wave-18 compile-clean files in small batches with incremental build + boot.
3. Commit and push after each accepted batch.
