# Batch 0180 validation summary — test_rhashtable

Boot log evidence: /tmp/b0180/boot3.log equivalent (validation-of-record boot).

## Results
- 4x single-threaded runs x 50000 entries: insert/lookup/remove cycles
- 8/8 bucket-walk traversals conform exactly: counted=50000 nelems=50000 entries=50000
- max_size boundary: `-E2BIG` expectation correct ("test max_size: no, ok")
- keyed insert-duplicates family: fast+slow x cnt 2/3, zero element errors
- rhashtable_next_key: pass (full-coverage iteration + ERR_PTR(-ENOENT) missing-key)
- 10-thread concurrent access: startup-barrier protocol, stepped remove/relookup — zero errors
- rhltable random add/delete bitmap cross-validation: zero errors
- `test_rhashtable: all tests passed` printed
- Zero Test-failed / WARN / BUG / panic / object-mismatch lines boot-wide

## Defect caught pre-closure (harness working as designed)
C usual-arithmetic-conversion sign mixing in rht_grow_above_max:
upstream compares int nelems >= unsigned max_elems (default 1u<<31);
signed i32 transcription made max_elems negative -> every fast-path
insert failed -E2BIG at element 0. Signature: fast-only failure, slow
path unaffected. Fixed with explicit unsigned comparison; same-class
corrections in grow_above_100/75/shrink_below_30.

## Reconstruction audit
PASS — 204 artifact rows, 150 patches, 201/201 deletions, 70/70 control
files, zero errors (evidence/batch-0180-reconstruction-audit.log).
