Static review only. No compile, run, or test validation was performed.
Upstream `lib/idr.c` in the prompt is ground truth. Headers,
`bindings::*`, `xas_*`, `rt_*`, `find_next_zero_bit_pure`, Makefile/Kconfig
were not in the prompt; findings depending on them are marked uncertain.

## BLOCKER

### B1. `ida_find_first_range`: `XA_PRESENT=8` is not the upstream filter
Location: `const XA_PRESENT: c_uint = 8;` passed to `xa_find`.

Upstream: `xa_find(&ida->xa,&index,max/IDA_BITMAP_BITS,XA_PRESENT)`.
`xa_find` passes its filter to `xas_find_marked` as a mark index:
`XA_FREE_MARK=0` in the Rust code is correctly used that way for
`xas_find_marked/xas_set_mark/xas_clear_mark`. User marks are
`XA_MARK_0/1/2`; present is the pseudo-mark after them, not bitmask
`1<<3` in this API. `8` is neither the present mark index nor
consistent with `XA_FREE_MARK=0`.

Counterexample, 64-bit:
```
ida_alloc_range(ida,0,100,GFP_KERNEL) == 0   // value entry at root
ida_find_first_range(ida,0,100)              // upstream: 0
                                             // Rust: xa_find(...,8) finds no such mark -> -ENOENT
```
Same for any allocated ID, e.g. allocate 5, `find_first_range(0,100)`
must return 5, Rust returns `-ENOENT` (or indexes `marks[8]` out of
range in a direct C binding).

Confidence: high from API consistency above. Header was not supplied;
verify `XA_PRESENT` in `include/linux/xarray.h` before fixing. No test
in the Rust snippet calls `ida_find_first_range`, so this is uncovered.

### B2. 64-bit word-size hardcoding breaks 32-bit
Locations: `find_next_bit_pure` (`i/64`, `i%64`), bitmap set/clear/test
in `ida_alloc_range`/`ida_free` (`bit/64`, `bit%64`, `1usize<<...`),
full/empty loops `for i in 0..16`.

Upstream uses `BITS_PER_LONG`, `IDA_BITMAP_LONGS`, `test_bit/__set_bit/
__clear_bit/bitmap_full/bitmap_empty`. On 32-bit `c_ulong`/`usize` are
32-bit and `IDA_BITMAP_LONGS != 16` in the `/64` sense.

Counterexamples, 32-bit:
* Allocate ID 700 in chunk 0. Upstream sets bit 700 of the bitmap.
  Rust: word `700/64=10`, shift `700%64=60` on a 32-bit word:
  panic/UB in Rust, and wrong word even where shift is in range,
  e.g. ID 600 maps to word 9 bit 24 = actual bit 312.
* Allocate 600,601; free 600. Upstream bitmap is non-empty.
  Rust empty scan checks only longs 0..15 (bits 0..511 in 32-bit
  layout), misses bit 601 in long 18, frees the bitmap and deletes
  the entry while 601 is still allocated. Later `ida_free(601)`
  warns/loses the ID and 601 can be reallocated while in use.
* Allocate bits 0..511 in a chunk. Rust `bitmap_full` loop sees
  first 16 longs all-ones, clears `XA_FREE_MARK`, although
  bits 512..1023 are free. Next allocation that should return 512
  returns `-ENOSPC` or a later chunk.

No effect on a pure 64-bit build; blocker for any 32-bit config
upstream supports.

### B3. Built-in library converted to a named module; export licence fidelity
Upstream `lib/idr.o` is built-in library code, `EXPORT_SYMBOL`
(non-GPL) for `ida_alloc_range`, `ida_find_first_range`, `ida_free`,
`ida_destroy`. Rust snippet ends with:

```rust
module!{ type: IdrModule, name: "idr_impl", license: "GPL", ... }
kernel::export_c_symbol!(...)
```

Counterexample: build with `idr_impl=m` (if Makefile/Kconfig permits
`m`, not supplied). Built-in kernel objects referencing
`ida_alloc_range` at boot cannot link/resolve it until the module is
loaded; upstream built-in `idr.o` is always available. A non-GPL
module using `ida_alloc_range` is allowed by upstream
`EXPORT_SYMBOL`; kernel-Rust `export_c_symbol!` is normally
GPL-only, which would reject it.

Confidence: medium. Makefile/Kconfig and macro expansion were not
supplied. From the snippet alone this is not a demonstrably built-in
1:1 replacement for `lib/idr.o`.

## MAJOR

### M1. `ida_destroy` iteration: `xas_next_entry` transcription is not 1:1
Locations: `xas_not_node_idr`, `XA_CHUNK_MASK=63`.

Upstream:
```c
xas_not_node(node) == (((unsigned long)node & 3) || !node)
xa_offset != (xa_index & XA_CHUNK_MASK)   // XA_CHUNK_MASK from XA_CHUNK_SHIFT
```
Rust:
```rust
(node as c_ulong) < 4096 || node.is_null()
const XA_CHUNK_MASK: c_ulong = 63;
```

Pure-function counterexamples: `node=0x1001` (value encoding,
`&3=1`): upstream true, Rust false (`>=4096`) -> dereferences
`0x1001` as `xa_node`. `node=0x1002` (node encoding, `&3=2`):
upstream true, Rust false. Real node at `0x800`: upstream false,
Rust true (safe fallback to `xas_find`, but not equivalent).

Reachability uncertainty: in current `ida_destroy` under `xa_lock`,
`xa_node` is normally `NULL`, a real slab node (`>=4096`, aligned),
or `XA_RETRY_ENTRY=xa_mk_internal(0x3ff)=0xffe<4096`. On those
reachable states the predicate coincides. It relies on undocumented
allocator/retry-encoding invariants, not the upstream predicate.

Chunk mask: if `XA_CHUNK_SHIFT != 6` (e.g. 4 in a test config,
mask 15), Rust checks `offset==63` never, reads
`slots[offset+1]` past a 16-slot node in `ida_destroy` with >16
entries -> OOB/UB/garbage `kfree`. If chunk shift is fixed at 6 in
this kernel, latent only. Header/Kconfig not supplied.

Loop structure otherwise matches upstream `xas_for_each`:
`xas_find` then `xas_next_entry`, `kfree` non-value, `xas_store(NULL)`.

### M2. Tests do not cover the difficult cases in this region
Provided tests cover only: `idr_alloc/find/remove` basic,
`idr_alloc` 5..10, `idr_alloc_cyclic` two allocations,
`ida_alloc_range/free` IDs 0,1,0.

Missing, with inputs that would expose B1/M1/B2:
* `ida_find_first_range`: allocate 0/5, call it (B1).
* `ida_destroy`: allocate IDs crossing many chunks/nodes, e.g.
  0..2000, destroy, reallocate (M1, >64 slots, node collapse).
* Value->bitmap upgrade: allocate 0..61 (value full), allocate 62
  (must upgrade, `bitmap[0]=tmp`, search from 62).
* Bitmap-full/chunk crossing: allocate 0..1023, next must be 1024;
  allocate at `bit==BITS_PER_XA_VALUE`.
* Edges: `ida_alloc_range(min=0x80000000)->-ENOSPC`,
  `ida_find_first_range(min=0x80000000)->-EINVAL`,
  `max=0xffffffff` clamp to `INT_MAX`, `min>max`,
  `ida_free(INT_MAX)`, `ida_free(unallocated)` WARN path,
  `ida_free(id<0 as int)` silent.

Basic assertions present are correct for upstream semantics; the
gap is coverage, not a wrong basic expectation found.

### M3. Value-upgrade error path: `bitmap` assigned too late
Upstream assigns `bitmap = alloc/new` before `xas_store`, clears
`bitmap[0]` on error, then at `out:` `if (bitmap!=alloc) kfree(alloc)`.

Rust assigns `bitmap = nb` only after successful store; on error
`bitmap` still holds the old value entry.

Counterexample (double OOM): value-full chunk, preallocated
`alloc` from a prior `goto alloc`, upgrade `nb==alloc`,
`xas_store` fails `-ENOMEM`, `xas_nomem(gfp)` also fails.
Upstream: `bitmap==alloc`, does not `kfree(alloc)` (leaks it),
returns `-ENOMEM`. Rust: `bitmap` (value) `!= alloc`, frees
`alloc`, returns `-ENOMEM`. Return value same; leak/free differs.
Severity limited to this path; normal `xas_nomem` success retry
path is unaffected because `kfree` is not reached.

## MINOR

### m1. Missing `ida_dump` for `!__KERNEL__`
Upstream provides `ida_dump_entry/ida_dump` under `#ifndef __KERNEL__`
for the userspace radix-tree harness. Rust snippet omits it entirely.
Kernel build unaffected; userspace harness linking `ida_dump` fails.

### m2. KUnit cfg excludes module builds
`#[cfg(CONFIG_KUNIT = "y")]` excludes `CONFIG_KUNIT=m` test builds
upstream KUnit allows. No semantic effect on production code.

## False positives / verified correct on 64-bit

* `XA_FREE_MARK=0`: correct mark index for `xas_find_marked`,
  `xas_set_mark`, `xas_clear_mark`.
* Error distinction preserved: `ida_alloc_range(min<0)->-ENOSPC`,
  `ida_find_first_range(min<0)->-EINVAL`, `ida_free(id<0 as int)`
  silent return, `ida_free` unallocated -> unlock then WARN,
  `-ENOMEM` on alloc failure, `-ENOENT` in find.
* Locking: `xas_lock_irqsave`/`xa_lock_irqsave` on all paths,
  unlock before `kzalloc(gfp)` in `alloc:`, before `xas_nomem`,
  before WARN, exactly once on `nospc/out/err` paths. `alloc:`
  uses `xas_set`, `nomem` retry uses direct `xa_index` assignment,
  matching upstream.
* Value upgrade fall-through: `bitmap[0]=tmp`, then bitmap search
  from retained `bit` (62 if value full, or original `>=62`), is
  correctly replicated.
* Free tagging on 64-bit: clear `XA_FREE_MARK` only when bitmap
  becomes full in alloc; set it on clearing a bitmap bit in free;
  value entries never clear it. Loops of 16 are correct only on
  64-bit (see B2).
* Wrapping `xa_index*IDA_BITMAP_BITS+bit`: after clamping
  `max<=INT_MAX`, product fits 64-bit `c_ulong`; wrapping matches
  C unsigned overflow and is not a 64-bit bug.
* `find_next_bit_pure` O(n) loop: correct result for valid 64-bit
  inputs because loop bound is `size`; no masking needed. Its
  `/64` assumption is B2, not a 64-bit logic bug.
* `ida_find_first_range` examining only the first present chunk
  and returning `-ENOENT` if no bit `>=offset` in it: this is
  upstream behaviour in the supplied code, faithfully replicated.
* `kfree(alloc)` guarded by `!alloc.is_null()`: equivalent to
  upstream `kfree(NULL)` no-op, except M3 path.
* `xas_next_entry` loop body (`&3==2` node check, offset/index
  increment, fallback to `xas_find`): matches upstream except
  M1 predicate/mask.
* Basic test expectations for `idr_alloc` end-exclusive,
  `idr_alloc_cyclic` successive IDs, and `ida_alloc/free` 0,1,0
  are correct; `test_idr`/`IDA_INIT_FLAGS` values cannot be
  verified from the snippet (marker/header not supplied) and are
  not counted as concrete findings.

## Unverified dependencies

`find_next_zero_bit_pure`, `xas_init_state`, `xas_find_marked`,
`xas_store`, `xas_nomem`, `rt_kzalloc_obj_ida_bitmap*`,
`xa_lock_irqsave_ida`, `rt_warn_ida_free`, `IDR_RT_MARKER`,
`IDA_BITMAP_BITS_REAL`, and `XA_PRESENT` header definition were
not supplied. Audit assumes bindings match their C counterparts
except where the Rust snippet itself hardcodes a divergent value.
