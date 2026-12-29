# Source-level re-upgrade triage inventory (2026-12-29)

Scope: the 489 integrated artifacts whose manifest validation was
`byte-exact-transcription` when this pre-pilot inventory was captured.  This is
a priority queue for replacing scaffolding with genuine source-level Rust, not
a claim that every row is equally feasible as a one-unit patch.  After the
completed rank-1/rank-2 bsearch/sort pilots, 487 integrated explicit
transcription artifacts remain.  Metrics are measured from the active oracle
object in `/home/nixon/kernel-build-env/build`: `.text` byte total, semantic
undefined symbols after the `oracle_interface_diff.py` instrumentation-noise
filter, and upstream C line count.

Ordering rationale: early-boot/pervasive-core criticality dominates, then cost
(small first), direct KUnit coverage, and self-containedness.  Concurrency or
C-ABI layout risk can lower an otherwise small unit.  Test-harness artifacts
are excluded as conversion candidates, but their coverage is credited to the
implementation they exercise.

| rank | unit | oracle `.text` bytes | semantic externs | upstream lines | active KUnit evidence | rationale / principal risk |
|---:|---|---:|---:|---:|---|---|
| 1 | `lib/bsearch` | 90 | 0 | 36 | no direct suite; exercised by extable/boot | Early exception-table searches depend on it; a corrupt recursive oracle once hung boot before console use. Tiny, pure, zero-extern pilot. |
| 2 | `lib/sort` | 857 | 0 | 357 | `CONFIG_TEST_SORT=y` | Sorts exception tables and other boot arrays; pure computation with strong in-tree behavioral coverage. Sentinel-valued swap/compare composition and exact bottom-up heapsort are the fidelity risks. |
| 3 | `lib/llist` | 115 | 0 | 94 | no direct suite | Lockless-list primitive used by core allocation, IRQ, scheduler, and workqueue-adjacent machinery. Tiny, but atomic ordering/cmpxchg semantics are the dominant risk. |
| 4 | `lib/hweight` | 270 | 0 | 68 | indirect through bitops/bitmap tests | Population-count primitive behind bitmap/cpumask arithmetic. Pure and small; useful early wave after direct validation is strengthened. |
| 5 | `lib/cpumask` | 275 | 5 | 168 | `CONFIG_CPUMASK_KUNIT_TEST=y` | Early CPU-topology and SMP-boot surface. Small, but depends on bit scanning, CPU masks, and `nr_cpu_ids`; exact config composition matters. |
| 6 | `lib/list_sort` | 435 | 0 | 247 | `CONFIG_TEST_LIST_SORT=y` | Core linked-list ordering primitive. Self-contained pure algorithm with direct KUnit coverage; pointer/list invariants are the risk. |
| 7 | `lib/rbtree` | 2,227 | 0 | 618 | `CONFIG_RBTREE_TEST=y` | Fundamental mm/timer/scheduler data structure and prerequisite for interval trees. Zero externs and direct coverage, but rotation/augmentation fidelity is substantial. |
| 8 | `lib/find_bit` | 1,432 | 3 | 310 | partial `bitops_kunit`, indirect bitmap coverage | Bit-scanning primitive used by cpumask, bitmaps, allocators, and early boot. Small dependency set; random nth-bit paths need careful input-class validation. |
| 9 | `lib/bitmap` | 2,874 | 10 | 901 | `CONFIG_TEST_BITMAP=y` | Pervasive bit-vector machinery with excellent direct tests. Medium cost; allocation/devres paths are separable from pure bit operations but share the object. |
| 10 | `lib/xarray` | 10,517 | 16 | 2,484 | `CONFIG_TEST_XARRAY=y` | Page-cache/address-space and indexed-storage core; among the most important boot-critical transcriptions. Strong tests, but genuinely wave-scale rather than a single low-cost conversion. |
| 11 | `lib/idr` | 2,568 | 26 | 668 | `CONFIG_TEST_IDA=y` | ID allocation and radix-tree/xarray-adjacent behavior. Direct coverage, but large extern surface means dependency-order conversion or carefully documented boundaries. |
| 12 | `lib/maple_tree` | 24,194 | 13 | 7,163 | runtime mmap/boot coverage, no equivalent focused KUnit oracle in this list | Now central to VMA management and therefore boot-critical, but far beyond pilot scale; treat as a dedicated multi-wave program after smaller methodology-proven units. |
| 13 | `lib/cmdline` | 899 | 6 | 296 | `CONFIG_CMDLINE_KUNIT_TEST=y` | Boot-parameter parsing helpers. Direct coverage and moderate size; depends on ctype/string/kstrtox-family behavior. |
| 14 | `lib/kstrtox` | 2,186 | 3 | 541 | `CONFIG_TEST_KSTRTOX=y` | Integer/boolean conversion surface used by boot parameters, sysfs, and parsers. Strong tests; user-copy entry points and overflow exactness are the risks. |
| 15 | `lib/plist` | 581 | 2 | 318 | no direct suite | Priority-list primitive used by scheduler/PI-style machinery. Moderate size; list-debug validation coupling must be preserved. |
| 16 | `lib/interval_tree` | 1,303 | 3 | 156 | `CONFIG_INTERVAL_TREE_TEST=y` | VMA/address-space interval indexing. Very favorable source-line-to-test ratio once `rbtree` conventions are established. |
| 17 | `lib/timerqueue` | 377 | 3 | 98 | no direct suite | Small rbtree-backed timer queue used in timekeeping/RTC/hrtimer-adjacent paths. Good dependency-order candidate after rbtree. |
| 18 | `lib/errseq` | 184 | 0 | 215 | no direct suite | Small pure bit/state-machine implementation for writeback error reporting. Low cost, though less centrally boot-critical than the structural units above. |
| 19 | `lib/dec_and_lock` | 339 | 4 | 82 | no direct suite | Small but synchronization-heavy refcount/lock composition. Atomic ordering exactness is more important than its byte count suggests. |
| 20 | `lib/lockref` | 480 | 2 | 163 | no direct suite | Core lockref primitive on dentry/mm hot paths. Compact, but cmpxchg/spinning semantics require a memory-ordering review before conversion. |

Near-term watchlist (useful small pure units, but lower boot-critical priority):
`lib/math/int_pow` (34 text bytes, 0 externs, direct KUnit), `lib/math/int_sqrt`
(58, 0, direct KUnit), `lib/math/gcd` (180, 0, direct KUnit), `lib/bcd` (57, 0),
`lib/check_signature` (37, 0), `lib/clz_ctz` (83, 0), `lib/iomap_copy` (66, 0),
`lib/glob` (348, 0, direct KUnit), `lib/base64` (618, 0, direct KUnit), and
`lib/ucs2_string` (438, 0).

Boundary notes:

- `lib/ctype` and `lib/string` are already semantic genuine-source-level ports
  in the current census, so they are not re-upgrade candidates even though the
  user-facing signal class mentions them.
- No integrated explicit transcription whose source name is a checksum/csum
  implementation was found.  The visible checksum conversion surface is either
  already genuine (for example `net/ipv6/ip6_checksum`) or arch-provided rather
  than part of the 489-unit re-upgrade population.
- `lib/test_*`, `lib/tests/*`, and KUnit implementation artifacts are evidence
  infrastructure.  They are not prioritized as production re-upgrade targets,
  although their continued 651/651 pass count is part of the validation ladder.

## 2026-12-29 wave-1 postscript

Ranks 1–6 are now genuine source-level Rust in the migration tree.  The wave-1
conversions are `lib/llist`, `lib/hweight`, `lib/cpumask`, and `lib/list_sort`,
following the rank-1/rank-2 `lib/bsearch`/`lib/sort` pilots.  Wave evidence is
in `../source-reupgrade-wave1-20261229/`.

Important inventory correction discovered during integration: rank-4
`lib/hweight` is **not config-active on x86**.  `CONFIG_GENERIC_HWEIGHT` is
absent because `arch/x86/lib/hweight.o` supplies the active x86 symbols, and
`lib/hweight_rust.o` is not a member of `lib/built-in.a`.  The generic conversion
is correct forward progress for `GENERIC_HWEIGHT` platforms and is validated by
compile/interface/2,393,922-check host differential evidence, but it cannot be
claimed as x86 population-boot-executed.  Future triage must check config-active
archive/link membership, not merely the existence of an object file in the
objtree, before describing a unit as boot-critical.  `lib/cpumask` was therefore
added as the config-active replacement and validated in the linked two-CPU
population.

The next unconverted structural candidates begin at rank-7 `lib/rbtree`, then
`lib/find_bit` and `lib/bitmap`.  Do not treat rank order as a batch-size
license: rbtree is substantially larger and should not be mixed with another
synchronization/per-CPU/environment-sensitive unit.  A practical wave-size rule
from wave 1 is 3–5 purely computational units, but at most one
synchronization/per-CPU/environment-sensitive unit until targeted in-kernel
evidence automation improves.
