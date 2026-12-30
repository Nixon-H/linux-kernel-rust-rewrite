# Extended source-level re-upgrade triage inventory (wave 10, 2026-12-29)

Scope: the 459 integrated artifacts still labeled `byte-exact-transcription`
after waves 1-9.  The original boot-critical top-20 queue is exhausted, so this
is the next-tier conversion queue across `mm/`, `lib/`, `kernel/`, `fs/`, and
the other integrated directories.  Measurements are from the active x86-64
oracle objects in `/home/nixon/kernel-build-env/build`: `.text` bytes exactly as
in the original inventory, total executable-section bytes where sectioned code
exists, semantic undefined-symbol count, upstream C line count, and export-record
count.  427 of the 459 rows have a `_rust.o` member in `vmlinux.a`; archive
membership alone is not execution proof because some conditional units are
config-empty.  Test-harness artifacts are not conversion candidates, but active
suites are validation leverage for the implementation they exercise.

Ordering is cost-aware rather than a pure size sort: pervasive boot/hot-path
correctness dominates, then small/self-contained units, active KUnit coverage,
and dependency ordering.  The genuine substrate now includes maple tree,
xarray, rbtree, interval tree, idr, bitmap, cpumask, find_bit, llist, lockref,
sort, bsearch, and the string family.  Synchronization/per-CPU units remain
deliberately rate-limited even when small.

| rank | unit | `.text` / exec bytes | ext | lines | exp | active validation leverage | rationale / principal risk |
|---:|---|---:|---:|---:|---:|---|---|
| 1 | `mm/interval_tree.c` | 2,265 / 2,265 | 3 | 135 | 0 | indirect mmap/rmap boot + stress coverage | Highest-value tractable mm unit: file and anonymous reverse-mapping interval indexes on the VMA hot path.  All three externs (`__rb_erase_color`, `__rb_insert_augmented`, `rb_next`) are already genuine.  Risk is exact augmented-rbtree/header-macro expansion and ABI layout, not dependency breadth. |
| 2 | `lib/refcount.c` | 326 / 326 | 6 | 186 | 6 | no active direct suite; pervasive runtime use | Out-of-line saturated-refcount and lock-composition logic used across object lifetime paths.  Compact but synchronization-critical; exact x86 cmpxchg/xadd release/acquire composition and no-WARN active config are mandatory. |
| 3 | `lib/siphash.c` | 5,807 / 5,807 | 0 | 538 | 12 | `CONFIG_SIPHASH_KUNIT_TEST=y` | Pure zero-extern hashing primitive used by networking/hash tables and pointer hashing.  Medium repetitive state machine; unaligned/little-endian tail handling and wrapping round arithmetic are exactness risks. |
| 4 | `lib/rcuref.c` | 103 / 103 | 0 | 280 | 2 | no direct suite | RCU-managed object lifetime slow paths.  Very small object surface but memory-ordering/deconstruction-race semantics are subtle; queued behind the one-synchronization-unit wave rule rather than batched with refcount. |
| 5 | `lib/hexdump.c` | 1,257 / 1,257 | 3 | 296 | 7 | `CONFIG_TEST_HEXDUMP=y` | Hex conversion/dump helpers used by debug, crypto, memory inspection, and printk-adjacent paths.  Small, but variadic `snprintf` remains transcription and `_ctype`/constant tables must be exact. |
| 6 | `lib/kfifo.c` | 2,401 / 2,401 | 7 | 595 | 23 | `CONFIG_KFIFO_KUNIT_TEST=y` | Generic FIFO implementation with excellent direct coverage.  Medium cost; wraparound byte/element arithmetic, user-copy partial-failure arithmetic, scatterlist/DMA layout, write barriers, and 23 ordered exports are the risk. |
| 7 | `kernel/task_work.c` | 613 / 613 | 9 | 238 | 0 | exit/syscall runtime coverage | Small core task-callback machinery on process/exit and io_uring-adjacent paths.  Interrupt/locking state and callback ordering require in-kernel evidence beyond a host harness. |
| 8 | `kernel/irq_work.c` | 768 / 775 | 12 | 334 | 3 | IRQ/scheduler runtime coverage | Small but deeply concurrency-sensitive per-CPU irq-work queue.  cmpxchg/atomic ordering, preempt state, rcuwait, and remote CPU interaction dominate cost. |
| 9 | `kernel/locking/semaphore.c` | 103 / 1,019 | 9 | 354 | 6 | boot-wide semaphore consumers | Core sleeping-lock implementation.  Ordinary `.text` is tiny because most logic is `.sched.text`; scheduler/waiter list state and signal/timeout exactness make it a synchronization wave of its own. |
| 10 | `lib/percpu_counter.c` | 1,450 / 1,523 | 16 | 407 | 8 | mm/vmstat runtime coverage; `CONFIG_PERCPU_TEST` unset | Pervasive accounting primitive.  Moderate size but per-CPU iteration, cpuhotplug, locking, and batching semantics require targeted in-kernel evidence. |
| 11 | `fs/mnt_idmapping.c` | 787 / 787 | 6 | 389 | 9 | VFS/boot runtime coverage | Small VFS idmapping helper surface on mount/open paths.  Depends on allocation/refcount/seq_printf environment; exact namespace semantics matter more than byte count. |
| 12 | `lib/percpu-refcount.c` | 1,637 / 1,637 | 21 | 479 | 9 | cgroup/block/resource runtime coverage | Scalable reference implementation used by lifetime management.  RCU/percpu/atomic state transitions make it a dedicated synchronization conversion. |
| 13 | `lib/once.c` | 360 / 360 | 9 | 98 | 4 | boot/runtime once-init consumers | Small source, but workqueue/mutex-backed once initialization and completion ordering are environment-sensitive. |
| 14 | `lib/uuid.c` | 396 / 396 | 3 | 134 | 9 | `CONFIG_UUID_KUNIT_TEST=y` | Small parse/generate/format helper with direct coverage.  Lower boot-criticality; useful after hexdump because `hex_to_bin` is one of its externs. |
| 15 | `lib/xxhash.c` | 1,978 / 1,978 | 0 | 364 | 5 | no active direct upstream suite | Pure hash implementation, algorithmically similar to siphash but less central in this config.  Good follow-on computational unit. |
| 16 | `lib/scatterlist.c` | 5,087 / 5,087 | 18 | 1,439 | 32 | driver/DMA runtime coverage | DMA/memory-list infrastructure with many ordered exports and allocator/iov_iter coupling.  Important but medium-large. |
| 17 | `mm/mincore.c` | 1,174 / 1,174 | 16 | 343 | 0 | syscall runtime coverage | Smallest remaining non-config-empty mm unit after `interval_tree`; syscall-scoped and tractable, though less hot than the structural mm units. |
| 18 | `mm/pagewalk.c` | 4,042 / 4,131 | 25 | 1,030 | 0 | memory-management runtime coverage | Page-table walker used by several mm operations.  Medium; exact pte/pmd/pud callback ordering and locking state are principal risks. |
| 19 | `mm/readahead.c` | 2,420 / 2,420 | 16 | 861 | 5 | file-I/O runtime coverage | Readahead policy/core logic.  Medium and important, but depends on a broad page-cache/allocator environment. |
| 20 | `mm/truncate.c` | 3,711 / 3,711 | 33 | 937 | 12 | truncate/unlink/eviction runtime coverage | Page-cache invalidation and truncation.  Correctness is high-blast-radius; xarray/folio dependencies are partly genuine but the extern surface remains broad. |
| 21 | `mm/folio.c` | 5,355 / 5,355 | 27 | 1,159 | 6 | allocation/page-cache runtime coverage | Folio lifecycle and batching logic.  Medium-large with per-CPU/workqueue/mlock environment coupling. |
| 22 | `lib/string_helpers.c` | 2,900 / 2,900 | 20 | 1,047 | 19 | `CONFIG_STRING_HELPERS_KUNIT_TEST=y` | Escaping/unescaping/string formatting helper surface with direct tests.  Useful medium lib conversion, but lower boot-criticality than mm/core primitives. |
| 23 | `lib/iov_iter.c` | 16,109 / 16,227 | 28 | 1,989 | 34 | `CONFIG_TEST_IOV_ITER=y` | Central I/O iterator machinery.  Strong direct tests, but user-copy/folio/xarray/extract-pages coupling and export breadth make this a dedicated medium-large wave. |
| 24 | `lib/rhashtable.c` | 5,523 / 5,523 | 23 | 1,409 | 15 | `CONFIG_TEST_RHASHTABLE=y` runtime/selftest | Resizable hashtable used heavily in networking and object lookup.  Concurrency, RCU, resize workflow, and inline-composition complexity exceed a small-wave filler unit. |
| 25 | `kernel/pid.c` | 3,191 / 3,375 | 39 | 945 | 13 | fork/exec/process runtime coverage | PID allocation/lifetime core.  idr is now genuine, but pidfs/fd/ptrace/namespace/RCU extern breadth keeps cost high. |
| 26 | `kernel/time/timer.c` | 3,169 / 3,291 | 23 | 2,583 | 20 | timer/scheduler runtime coverage | Timer-wheel core, extremely hot.  Algorithmic invariants plus locking/preempt/timer migration semantics make it a dedicated conversion despite moderate object size. |
| 27 | `mm/util.c` | 4,287 / 4,318 | 50 | 1,621 | 34 | allocation/string/memory utility runtime coverage | Broad utility surface on allocation and user-memory paths.  34 ordered exports and 50 externs make validation cost high. |
| 28 | `mm/mmap.c` | 8,038 / 8,228 | 76 | 1,894 | 4 | mmap/brk/munmap runtime and stress coverage | Core mmap/munmap/brk implementation.  Boot-critical but clearly dedicated-wave scale: 76 semantic externs and deep maple/VMA/filesystem/locking coupling. |
| 29 | `mm/vma.c` | 16,350 / 16,370 | 63 | 3,574 | 0 | every mmap/munmap/merge/split path | Central VMA merge/split/modify/duplicate machinery.  Highest mm-priority but wave-scale-exceeding; requires a dedicated multi-day conversion like xarray/maple, not mixture into a small-unit wave. |
| 30 | `lib/vsprintf.c` | 15,222 / 15,737 | 38 | 3,750 | 16 | `printf`/`scanf` KUnit population | Pervasive printk/format/parse engine.  Extremely high value but very large and variadic-ABI-sensitive; dedicated conversion wave. |

## Notable exclusions and corrections

- `lib/radix-tree.c` is **not** a remaining transcription candidate: the
  canonical artifact is already source-level Rust (`kernel-rust/lib/radix-tree.c.rs`,
  integrated as `lib/radix_tree_rust.o`).  It therefore has no row in the 459-unit
  re-upgrade population even though its historical validation metadata is weaker
  than the current wave standard.
- `lib/decompress.c`, `lib/xz/xz_dec_stream.c`, and the zstd decompressor units
  are not in the top-30 queue.  They are cross-boundary/dual-use decompression
  surfaces, several are large algorithmic units, and conversion evidence must
  preserve the explicit decompressor-boundary invariant exactly: the manifest's
  two explicit boundary C files are `lib/ctype.c` and `lib/cmdline.c` (2/2).
  They need a dedicated boundary-aware wave rather than opportunistic selection.
- `mm/compaction.c` and `mm/shmem.c` illustrate the config trap corrected in
  wave 1: both have archive members and large upstream line counts, but the
  active configuration emits zero/tiny `.text` because the corresponding feature
  set is disabled.  They are not boot-critical evidence-bearing candidates in
  this population.
- The original top-20 units are omitted even when still important; all have
  already been converted through wave 9.  Giant mm core units (`mm/filemap.c`,
  `mm/memory.c`, `mm/page_alloc.c`, `mm/slub.c`, `mm/vmalloc.c`) are beyond this
  next-tier queue rather than forgotten: each is a dedicated xarray/maple-scale
  program with 71-108 semantic externs and 17.9-27.0 KiB of oracle `.text`.

## Wave-10 selection consequence

The selected conversion set is ranks 1-3: `mm/interval_tree.c`,
`lib/refcount.c`, and `lib/siphash.c`.  This is one structural mm unit whose
dependencies are already genuine, one compact synchronization unit, and one pure
computational unit with direct active KUnit coverage.  Rank 4 (`lib/rcuref.c`)
is deliberately not added because the wave-size doctrine permits at most one
synchronization/memory-ordering unit until targeted in-kernel concurrency
evidence automation improves.
