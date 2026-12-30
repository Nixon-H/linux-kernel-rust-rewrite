# Unsafe Audit

## Repository-owned Rust

`crates/kernel-core` uses `#![forbid(unsafe_code)]`; it currently contains no unsafe blocks or unsafe abstractions.

## Upstream Linux Rust baseline

The initial lexical scan found 4,397 occurrences of the token `unsafe` across 477 Rust files in upstream Linux 7.3.7. This is an indicator count, not an audit result: one token may represent a block, function, trait, impl, comment-like contextual text, or multiple operations, and it does not measure soundness.

## Required audit standard

Every unavoidable unsafe implementation must document necessity, ownership, lifetimes, aliasing, concurrency assumptions, safety invariants, FFI contracts, failure behaviour, and tests. Unsafe code must not be introduced merely to bypass type-system design work.

## Outstanding work

No upstream unsafe block has yet been semantically audited. The next tooling milestone is to parse Rust syntax rather than count lexical tokens, group unsafe operations by abstraction boundary, and prioritize FFI and concurrency boundaries.

## 2026-12-04 CRC8 FFI boundary

`kernel-rust/lib/crc/crc8.c.rs` contains three exported C ABI functions. Unsafe operations are limited to constructing Rust slice/array references from raw C pointers. The safety comments document the historical kernel contract: tables must be valid initialized or writable 256-byte regions as appropriate, data must be valid for the supplied length, and a null data pointer is accepted only for zero length. Table generation and checksum logic itself is safe Rust. This audit applies only to the current CRC8 implementation and does not certify any other subsystem.

## 2026-12-04 CRC7/CRC16 FFI boundaries

`kernel-rust/lib/crc/crc7.c.rs` and `kernel-rust/lib/crc/crc16.c.rs` each expose one legacy C ABI function. Unsafe code is limited to constructing a byte slice from the caller-provided raw pointer and length. The checksum loops and lookup-table generation are safe Rust. Safety comments record the inherited C contract: nonzero-length buffers must be readable and stable for the call; null is accepted only for zero length. Rustfmt verification passed for all three current CRC migration files. No broader unsafe audit conclusion is implied.

## 2026-12-04 CRC4/CCITT/ITU-T boundaries

`kernel-rust/lib/crc/crc4.c.rs` exposes a value-only C ABI function and contains no repository-authored unsafe block; its Rust implementation also removes undefined/out-of-bounds behavior for invalid bit counts and invalid initial CRC nibbles while preserving behavior for API-conforming callers.

`kernel-rust/lib/crc/crc-ccitt.c.rs` and `kernel-rust/lib/crc/crc-itu-t.c.rs` expose one legacy C ABI function each. Unsafe code is limited to constructing a byte slice from the caller-provided raw pointer and length under the inherited kernel contract. Both files also export immutable lookup-table statics (`crc_ccitt_table` and `crc_itu_t_table`) because upstream inline C helpers index those tables directly; preserving that data ABI is required for module compatibility. The tables are immutable Rust statics, generated at compile time, and verified against Linux reference entries in KUnit.

The small `*_export.c` files are export-metadata shims only: they do not implement checksum logic. They exist because current Rust-for-Linux cannot directly emit the historical `EXPORT_SYMBOL`/`EXPORT_SYMBOL_GPL` module metadata. Their presence is documented as an interoperability boundary, not as delegation of the algorithm back to C.

## 2026-12-04 math leaf FFI boundaries

`kernel-rust/lib/math/gcd.c.rs`, `lcm.c.rs`, `int_pow.c.rs`, and `int_sqrt.c.rs` expose value-only C ABI arithmetic functions. Their exported FFI entry points are `unsafe extern "C"` to satisfy Rust-for-Linux `#[export]` type checking, but they impose no pointer, lifetime, aliasing, ownership, or concurrency requirements. Arithmetic implementations are safe Rust; `lcm` contains one documented unsafe call to the exported `gcd` FFI symbol solely because cross-object C ABI calls are unsafe at the Rust boundary. Unsigned overflow behavior is deliberately wrapping where the historical C ABI wraps.

`gcd_export.c` also retains `DEFINE_STATIC_KEY_TRUE(efficient_ffs_key)` for architecture compatibility. As with CRC, the export shims provide metadata/ABI compatibility only and do not implement arithmetic logic.

## 2026-12-04 fixed-point/rational/reciprocal math boundaries

`kernel-rust/lib/math/int_log.c.rs` exposes two value-only C ABI functions. The lookup/interpolation implementation is safe Rust and has no pointer, ownership, aliasing, or concurrency requirements. Zero input remains outside the upstream API contract; the numerical zero result is preserved but the C `WARN_ON` diagnostic is not reproduced.

`kernel-rust/lib/math/reciprocal_div.c.rs` exposes two value/struct-return C ABI functions using the exact bindgen-generated structure types. Arithmetic is safe Rust. There is no pointer dereference. Invalid zero divisors and unsupported advanced-division inputs return zero-initialized control values deterministically rather than causing divide/shift faults; valid-caller behavior is unchanged.

`kernel-rust/lib/math/rational.c.rs` keeps unsafe code confined to two writes through caller-provided output pointers. The continued-fraction algorithm itself is safe Rust. The safety comment records the inherited validity and non-aliasing requirements. Null output pointers are invalid callers and are treated as a no-op instead of being dereferenced. Arithmetic that can overflow in C uses explicit wrapping operations so behavior does not depend on `CONFIG_RUST_OVERFLOW_CHECKS`.

## 2026-12-04 generic sorting FFI boundaries

`kernel-rust/lib/sort.c.rs` necessarily uses unsafe code for type-erased element memory, raw pointer arithmetic, and C comparison/swap callbacks. The heapsort control flow and index calculations are explicit Rust; word/byte swapping and callback invocation are isolated in small unsafe operations. The caller must provide valid contiguous element storage and ordering-consistent callbacks. Null comparison callbacks are invalid callers and are deterministic no-ops. Custom callbacks retain their C ABI contracts.

`kernel-rust/lib/list_sort.c.rs` necessarily uses unsafe raw-pointer operations because Linux intrusive lists are circular doubly-linked raw `list_head` structures. The caller must provide a valid sentinel, live nodes, ordering-consistent comparison behavior, and external synchronization. The merge and final relinking logic is implemented in Rust; no part of the sorting algorithm remains in C.

Both files use the pure-Rust `.export_symbol` metadata implementation in `rust/kernel/export.rs`. There is no C fallback or C export shim for these migrations.

## 2026-12-04 pure-Rust static key boundary

`kernel-rust/lib/math/gcd.c.rs` now defines `efficient_ffs_key` directly in Rust. The static key object must match the configuration-dependent C ABI exactly; object evidence confirms 4-byte layout without `CONFIG_JUMP_LABEL` and 16-byte layout with it on x86-64. Static-key mutation remains under the kernel jump-label/atomic implementation. This boundary is compile/object-layout validated, but non-x86 runtime validation remains future work.

## 2026-12-04 math flexible-array and concurrency boundaries

`kernel-rust/lib/math/polynomial.c.rs` necessarily walks a C flexible array using bindgen-generated layout types. The unsafe boundary is confined to raw pointer advancement and reads of caller-owned polynomial storage; divider, leftover, wrapping arithmetic, and degree-loop semantics are explicit Rust. The caller must provide a valid polynomial object terminated by a zero-degree term under the upstream contract.

`kernel-rust/lib/errseq.c.rs` maps the shared `errseq_t` word onto atomic operations. The implementation avoids locking, matching the upstream any-context design; compare-exchange ordering is deliberately at least as strong as the upstream sequence. Caller-owned `since` storage remains non-atomic exactly as documented upstream, so synchronization of concurrent advances is the caller's responsibility.

`kernel-rust/lib/llist.c.rs` necessarily treats the first pointer word as an atomic pointer and performs volatile reads of linked node `next` fields. This reflects the upstream type-erased lockless-list contract. The implementation relies on the documented single-consumer deletion discipline and caller ownership of detached nodes; it does not claim to remove the upstream ABA/usage constraints.

`kernel-rust/lib/math/cordic.c.rs` is value-only arithmetic with no pointer/ownership boundary. All four files are pure Rust with no C fallback or C export shim.

## 2026-12-04 red-black tree intrusive-memory boundary

`kernel-rust/lib/rbtree.c.rs` necessarily uses unsafe raw-pointer operations because Linux rbtrees are intrusive, type-erased, parent/color-packed data structures shared with existing C callers. Volatile child writes mirror upstream `WRITE_ONCE` requirements; RCU replacement uses release publication ordering for the final child/root pointer update. Safety depends on the upstream contract: valid live nodes, externally synchronized structural modification, correct caller ordering, and preservation of the documented lockless-lookup limitations. The implementation does not claim to make rotations atomic or remove the need for caller synchronization.

## 2026-12-04 timerqueue/plist intrusive-memory boundaries

`kernel-rust/lib/timerqueue.c.rs` embeds `rb_node` objects inside timerqueue nodes and uses raw-pointer operations because the ABI is intrusive and shared with existing C callers. Structural mutation relies on the upstream external-synchronization contract. The implementation uses the verified Rust rbtree operations; export metadata is emitted directly from Rust.

`kernel-rust/lib/plist.c.rs` necessarily uses unsafe raw-pointer operations for Linux's two-level intrusive circular lists. The caller must provide valid live plist nodes/head and externally synchronize structural mutation. Representative-list membership cannot be determined solely from whether a priority list is self-linked; validation therefore reconstructs ordering, FIFO behavior, and the representative ring. Unsafe operations are confined to intrusive-list pointer manipulation and bindgen layout access. Neither file has a C fallback or C export shim.

## 2026-12-04 ctype/windowed-minmax/memcat FFI boundaries

`kernel-rust/lib/ctype.c.rs` is immutable shared data and contains no repository-authored unsafe algorithmic operations. Its exported data ABI is required because existing C macros index `_ctype` directly.

`kernel-rust/lib/win_minmax.c.rs` uses unsafe accesses only for caller-owned `struct minmax` storage. The upstream API requires valid writable storage and external synchronization for concurrent mutation. Time differences use explicit wrapping arithmetic because the C ABI uses unsigned `u32` wraparound semantics.

`kernel-rust/lib/memcat_p.c.rs` necessarily uses unsafe raw-pointer traversal because its ABI accepts type-erased NULL-terminated C pointer arrays and returns kmalloc-owned memory. Input arrays must remain valid and unmodified for the call; the caller owns and must free the returned array. Allocation multiplication is checked before calling the underlying kmalloc allocation entry point. No C fallback or C export shim exists.

## 2026-12-04 kstrtox FFI/user-memory boundary

`kernel-rust/lib/kstrtox.c.rs` necessarily uses unsafe code at the C string and output-pointer ABI boundary. Parsing itself operates on byte slices copied from NUL-terminated strings and uses checked or explicitly wrapping arithmetic where required by the C contract. Result pointers are written only on success for the strict numeric APIs, preserving the upstream no-partial-result contract. `_from_user` entry points use Rust-for-Linux `UserSlice` copying into fixed type-sized kernel buffers rather than direct user-memory dereference. Invalid user memory returns `-EFAULT` through the kernel user-copy API. No C fallback or C export shim exists. Direct userspace-invoked runtime validation of the `_from_user` wrappers remains a documented evidence gap.

## 2026-12-04 siphash raw-input and config ABI boundaries

`kernel-rust/lib/siphash.c.rs` uses unsafe code at the C ABI boundary for caller-provided data pointers plus lengths, bindgen key objects, explicit unaligned word loads, and x86 `load_unaligned_zeropad()` inline assembly. Callers retain the upstream contract that the input and key memory are readable and stable. In the active x86-64 efficient-unaligned/`DCACHE_WORD_ACCESS` composition, a nonzero partial tail intentionally uses the upstream wide zeropad load and `EX_TYPE_ZEROPAD` exception-table record; bytes outside the logical input are masked off after any architectural fault fixup. This is not an exact-width byte-loop substitute. Hash arithmetic is explicit wrapping arithmetic, and there is no C fallback or export shim. The userspace differential harness cannot execute kernel extable fault recovery; the 32-bit HalfSipHash path and inactive aligned/non-efficient-unaligned variants remain unvalidated in the recorded configuration.

## 2026-12-04 argv allocation and dec_and_lock synchronization boundaries

`kernel-rust/lib/argv_split.c.rs` uses unsafe code for C-string scanning, kmalloc allocation, in-place tokenisation, and the hidden pre-vector ownership layout required by `argv_free`. The implementation copies the input before mutation, checks allocation-size arithmetic, and preserves NULL termination. `kernel-rust/lib/dec_and_lock.c.rs` uses unsafe code at raw atomic/spinlock FFI boundaries; the two-phase zero-transition protocol is unchanged. irqsave/raw locking operations are exposed through small Rust-for-Linux helper wrappers because they are C macros/inline functions. Neither migrated file has a C fallback implementation or export shim. Dedicated contention stress remains a validation gap.

## 2026-12-04 base64 buffer ABI

`kernel-rust/lib/base64.c.rs` confines unsafe code to raw input/output buffer access required by the C ABI. Encode/decode bit manipulation and variant validation are implemented in Rust; malformed input remains deterministic. No C fallback or export shim exists.

## 2026-12-04 bsearch type-erased ABI

`kernel-rust/lib/bsearch.c.rs` confines unsafe code to type-erased array pointer arithmetic and invocation of the caller-provided C comparison callback. The search arithmetic and result control flow are implemented in Rust. The kprobe-blacklist entry is a Rust linker-section static containing the exact function address. No C fallback implementation or C export shim exists.

## 2026-12-05 seq_buf raw-buffer ABI

`kernel-rust/lib/seq_buf.c.rs` confines unsafe code to the upstream raw-buffer/struct FFI, user-copy boundary, variadic printf/d_path/printk primitive invocation, and type-erased memory access required by the C ABI. Buffer state transitions and overflow semantics are implemented in Rust. No C fallback implementation or export shim exists.

## 2026-12-05 glob raw-string ABI

`kernel-rust/lib/glob.c.rs` confines unsafe code to reads of the caller-supplied NUL-terminated pattern, NUL-terminated string, or length-bounded string required by the upstream C ABI. The backtracking matcher itself is implemented in Rust with explicit byte indexing; no C fallback implementation or export shim exists. Validation includes the unchanged upstream 64-case glob KUnit suite.

## 2026-12-05 packing type-erased buffer ABI

`kernel-rust/lib/packing.c.rs` uses unsafe code for caller-provided packed buffers, output integers, type-erased structure storage, and bindgen-generated packed-field arrays. Byte indexing, projection arithmetic, quirk handling, validation, and wrapper dispatch are implemented in Rust. Typed field loads/stores use unaligned access operations to avoid imposing Rust alignment requirements beyond the upstream C ABI. No C fallback implementation or export shim exists. Runtime evidence remains little-endian x86-64 only.

## 2026-12-05 bust_spinlocks panic-time global boundary

`kernel-rust/lib/bust_spinlocks.c.rs` intentionally performs lockless manipulation of the global `oops_in_progress` counter because that is the upstream panic/oops contract: this path must remain usable when normal locking may already be broken. Unsafe code is confined to the global counter write and calls to the existing console/klogd primitives. The implementation does not claim to make the panic pipeline race-free; it preserves the exact upstream protocol. No C fallback implementation or export shim exists.


## 2026-12-05 uuid raw-memory ABI

`kernel-rust/lib/uuid.c.rs` confines unsafe code to caller-provided UUID/GUID objects, raw output byte arrays, fixed 36-byte input reads, and kernel random-provider FFI. Parsing, validation, permutation, and version/variant bit manipulation are implemented in Rust. The upstream non-NUL/trailing-byte contract is preserved intentionally. No C fallback implementation or export shim exists.

## 2026-12-05 parser raw-string and capture ABI

`kernel-rust/lib/parser.c.rs` uses unsafe code for NUL-terminated token/input scanning, match-table walking, caller-provided substring capture arrays, raw substring memory, and exact kernel numeric/allocation FFI. Match control flow, capture counting, width conversion, wildcard backtracking, and error decisions are implemented in Rust. Failed-pattern capture side effects are intentionally preserved as upstream observable behavior. No C fallback implementation or export shim exists.

## 2026-12-05 is_single_threaded RCU task-list ABI

`kernel-rust/lib/is_single_threaded.c.rs` necessarily uses unsafe raw-pointer operations because the function inspects scheduler-owned intrusive RCU task lists and C-owned task/mm/signal objects. Atomic relaxed accesses represent upstream single-copy/READ_ONCE behavior without inventing stronger ordering. The scan logic, fast paths, exclusions, and barrier placement are Rust. No C fallback implementation or export shim exists.

## 2026-12-05 random32/debug_locks raw ABI

`kernel-rust/lib/random32.c.rs` confines unsafe code to the externally supplied state object, caller output buffer, per-CPU pointer translation, fixed boot-time cpumask read, and kernel randomness FFI. The recurrence, byte ordering, seed adjustment, and traversal logic are Rust. Relaxed atomic word accesses preserve upstream per-word atomicity without serializing complete generator invocations. `kernel-rust/lib/debug_locks.c.rs` uses Rust atomics for the exported control words while preserving their four-byte C ABI layout. No C fallback implementation or export shim exists.

## 2026-12-05 ratelimit raw-state ABI

`kernel-rust/lib/ratelimit.c.rs` confines unsafe code to the caller-owned ratelimit state, exact kernel atomic/raw-spinlock/jiffies FFI, and diagnostic primitive FFI. Locking decisions, state transitions, jiffies arithmetic, and burst/missed accounting are implemented in Rust. Relaxed atomic accesses represent upstream single-copy fields shared with sysctl writers and lockless readers. No C fallback implementation of the ratelimit state machine or export shim exists.

## 2026-12-05 earlycpio raw-archive ABI

`kernel-rust/lib/earlycpio.c.rs` confines unsafe code to caller-provided archive bytes, C strings, raw output structure writes, fixed-field pointer arithmetic, and exact printk FFI. Header decoding, alignment, validation, path comparison, truncation, and parser control flow are implemented in Rust without allocation or slice/index panic paths. No C fallback implementation or export shim exists.

## 2026-12-05 klist intrusive lifetime and scheduler boundary

`kernel-rust/lib/klist.c.rs` necessarily uses unsafe raw-pointer operations because Linux klists are intrusive, type-erased, refcounted list nodes shared with existing C callers. The low-bit tagged ownership pointer, kref object memory, circular list nodes, embedding-object callbacks, per-list spinlocks, and iterator references must preserve the exact upstream C ABI. The removal waiter is pinned stack storage whose address is deliberately published to the release path; release/acquire atomics and a full memory barrier preserve the upstream wakeup protocol. Unsafe code also invokes scheduler, task-reference, and kernel-thread primitives required by the ABI and tests. The locking order, callback deferral, tagged-pointer masking, and waiter removal logic are explicit Rust. Primitive-only helpers expose list insertion/deletion, `refcount_inc_not_zero`, and task-state macros; they implement no klist algorithm and are not a fallback or export shim. Validation includes a real concurrent kernel-thread `klist_remove` wakeup test. Configuration-dependent static spinlock initialization outside the recorded configuration remains a documented validation gap.


## 2026-12-05 cpumask raw cpumask/per-CPU ABI

`kernel-rust/lib/cpumask.c.rs` necessarily uses unsafe raw-pointer operations because upstream cpumasks are type-erased C bitmap objects shared across the kernel, and the distribution cursor is Linux per-CPU storage. Unsafe code is confined to cpumask bit-array access, FFI bit-search/allocation/memblock operations, online-mask storage, per-CPU accessor bindings, and conditional offstack ABI casts. Wrap arithmetic, intersection selection, modulo spreading, state-update conditions, sizing arithmetic, and export/section placement are explicit Rust. Primitive helpers implement no selection algorithm and are not a fallback or export shim.

## 2026-12-05 xxhash raw-input ABI

`kernel-rust/lib/xxhash.c.rs` confines unsafe code to caller-supplied input bytes, explicitly unaligned little-endian word loads, ABI-compatible streaming state memory, and bounded byte copies. Hash arithmetic, buffering decisions, chunk processing, wrapping length arithmetic, and avalanche finalization are implemented in Rust. The caller contract requires input memory to remain readable for the supplied length and state storage to remain valid and unaliased, matching upstream. No C fallback implementation or export shim exists.

## 2026-12-05 once static-lock and deferred-work ABI

`kernel-rust/lib/once.c.rs` necessarily uses unsafe code for the global once lock/mutex, caller-supplied completion/key/module pointers, static key manipulation, workqueue object lifetime, module references, and final object free. Locking/state transition order, exactly-once admission decisions, deferred-disable control flow, and callback lifetime ordering are explicit Rust. The zero static-lock representation is configuration-scoped and documented; other lock-debug/RT configurations require separate validation. No C fallback implementation or export shim exists.

## 2026-12-05 percpu_counter FFI boundaries

`kernel-rust/lib/percpu_counter.c.rs` uses unsafe raw-pointer access because the upstream ABI exposes type-erased percpu allocation storage, intrusive hotplug list linkage, raw spinlocks, and caller-owned counter arrays. Primitive helpers expose kernel percpu/cpu/hotplug/list/debug-object macro operations. The cmpxchg helper intentionally preserves upstreams width-punned retry writeback from an s64 local through an s32 percpu operation under the kernels no-strict-aliasing object model. Unsigned batch multiplication explicitly reproduces C `unsigned int` wraparound. No algorithmic logic is implemented in C, and there is no C fallback or export shim.

## 2026-12-05 interval_tree intrusive rbtree ABI

`kernel-rust/lib/interval_tree.c.rs` necessarily uses unsafe raw-pointer operations because Linux interval trees are intrusive, type-erased red-black nodes shared with existing C callers. Unsafe code is confined to embedded-node pointer translation, packed parent/color bit manipulation, volatile child-link writes matching `WRITE_ONCE`, union-aliased span iterator fields, and calls into the already verified Rust rbtree rebalancing ABI. The augmentation propagation/copy/rotation policy, insertion ordering, erase restructuring cases, overlap search/iteration, span consolidation, and export metadata are explicit Rust. No C fallback implementation, C export shim, or C implementation of any interval-tree algorithm exists.

## 2026-12-05 linear_ranges raw ABI

`kernel-rust/lib/linear_ranges.c.rs` uses unsafe raw-pointer access because the upstream C ABI exposes nullable/typed range pointers, output pointers, and arrays whose valid length is caller-supplied. Unsafe code is confined to those object accesses; range scanning, selector rounding, error control flow, zero-step handling, and explicit wrapping unsigned arithmetic are implemented in Rust. No C fallback implementation or export shim exists.

## 2026-12-05 bitmap raw-memory and FFI boundary

`kernel-rust/lib/bitmap.c.rs` uses unsafe raw-pointer arithmetic because the upstream bitmap ABI operates on caller-owned `unsigned long` arrays without ownership or length metadata. Rust performs exact word indexing, shifts, masks, overlapping-copy semantics, allocation lifetime calls, and find-bit FFI use under the upstream validity contracts. Primitive bindings expose allocation/free/devm and already migrated find-bit operations only; no bitmap algorithm is delegated to C. NUMA-only and 32-bit width paths are cfg-transcribed but not runtime-validated in the recorded x86-64 configuration.


## 2026-12-05 radix-tree raw ABI and RCU boundary

`kernel-rust/lib/radix-tree.c.rs` necessarily uses unsafe raw-pointer operations because the upstream radix-tree ABI exposes intrusive caller-owned objects, type-erased entries, RCU-protected slots, slab-cache nodes, per-cpu preload state, and C iterator structures without ownership or lifetime metadata. Unsafe code is confined to those object accesses, exact volatile/release helper calls, address-of-slot manipulation, and FFI calls into kernel services. Tree shape, counts, tags, iterator state, IDR free-list state, preload accounting, and deletion/shrinkage policy are implemented in Rust. Primitive-only helper/data files provide kernel-service access and upstream data instantiation but no radix-tree algorithm or export shim.


## 2026-12-05 idr/IDA raw ABI, xarray, and RCU boundary

`kernel-rust/lib/idr.c.rs` necessarily uses unsafe raw-pointer operations because the upstream IDR/IDA ABI exposes caller-owned intrusive objects, type-erased entries, xarray iterator state, RCU-protected slots, locking lifetime discipline, and kernel allocation interfaces without Rust ownership metadata. Unsafe code is confined to raw object/slot access, exact xarray/radix primitive transcription, bit manipulation, and FFI calls into kernel services. IDR/IDA allocation policy, cyclic state publication, iteration control flow, value compression, bitmap upgrade, free-mark handling, destruction, and error propagation are implemented in Rust. Primitive-only helper code exposes kernel services and the exact upstream WARN macro but contains no IDR/IDA algorithm or export shim.

## 2026-12-30 refcount machine-atomic and lock ABI boundary

`kernel-rust/lib/refcount.c.rs` necessarily uses unsafe code because the upstream ABI operates on caller-owned four-byte refcount/atomic storage shared across arbitrary kernel subsystems. Unsafe operations are confined to volatile single-copy dword loads/stores, LOCK-prefixed dword cmpxchg and xadd inline assembly matching the active x86 release operations, compiler-acquire ordering after the successful control-dependent decrement, and exact mutex/spinlock/irqsave FFI composition. Callers must provide valid aligned refcount and lock storage and obey the upstream atomic/lock lifetime protocol; hostile or corrupted counter states intentionally retain the upstream saturation/wrapping behavior. With `CONFIG_BUG` unset the saturation-warning diagnostic has no machine-visible side effect, while the saturation store remains. There is no helper-mediated atomic implementation, C fallback, export shim, or `rust_helper_*` edge. Formal memory-model proof and non-x86 validation remain outside the recorded evidence scope.

## 2026-12-30 mm interval-tree intrusive VMA/anon-vma ABI boundary

`kernel-rust/mm/interval_tree.c.rs` necessarily uses unsafe raw-pointer operations because the mm reverse-mapping trees are intrusive red-black nodes embedded in `vm_area_struct` and `anon_vma_chain` objects owned by existing C mm code. Unsafe code is confined to embedded-node container arithmetic, packed parent/color word manipulation, volatile child/root pointer stores matching `WRITE_ONCE`, cached-leftmost publication, exact bindgen/opaque-layout casts through compile-time-asserted `repr(C)` mirrors, span iteration, and calls to the upstream rbtree extern boundary. Structural mutation remains externally serialized under the upstream VMA/anon-vma locking contracts; the implementation does not make lookups or rotations independently safe against concurrent mutation. Augmentation, endpoint arithmetic, insertion ordering, three-case erase restructuring, copy/propagate/rotate positions, and `mapping_rmap_tree_insert_after` are explicit Rust, with no generic-container substitution, C fallback, export shim, or `rust_helper_*` interface. Debug-VM and non-x86 layout configurations remain validation gaps.
