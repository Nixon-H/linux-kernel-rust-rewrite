# min_heap pure-Rust migration evidence

## Scope

- Deleted `lib/min_heap.c` (70-line translation unit) and replaced it with
  `lib/min_heap_rust.rs`, implementing the full min-heap algorithms from
  `include/linux/min_heap.h` directly in Rust.
- `lib/Makefile`: `CONFIG_MIN_HEAP` now links `min_heap_rust.o`.
- `rust/bindings/bindings_helper.h`: added `#include <linux/min_heap.h>` so `#[export]`
  type-checks every wrapper against the bindgen declaration.
- All ten exports remain plain `EXPORT_SYMBOL` (not GPL): `__min_heap_init`,
  `__min_heap_peek`, `__min_heap_full`, `__min_heap_sift_down`, `__min_heap_sift_up`,
  `__min_heapify_all`, `__min_heap_pop`, `__min_heap_pop_push`, `__min_heap_push`,
  `__min_heap_del`.
- No C fallback, no export shim, and no call into the upstream static inlines.

## Artifact identity

| Artifact | SHA256 |
| --- | --- |
| `kernel-rust/lib/min_heap.c.rs` | `a66bc4e6dd43092487f099f4ff99ebe3ca9750202cfb2d0c9b81956e1650ef81` |
| tested `lib/min_heap_rust.rs` (byte-identical) | `a66bc4e6dd43092487f099f4ff99ebe3ca9750202cfb2d0c9b81956e1650ef81` |
| `kernel-integration/linux-7.3.7/0107-min-heap-rust.patch` | `372dc93a4d52604178dabb79e30eb6740a8133c43ff70a65568f039c586e1a5a` |

`reconstruction.diff` is zero bytes: the canonical source and the built source are identical.

## Build

- Kernel: Linux 7.3.7, x86_64, project LLVM/clang 23.1.7 and project Rust toolchain.
- Final incremental build: `BUILD_EXIT=0`, `grep -ci warning` = 0.
- Integration corrections made to the swarm draft during bring-up (algorithm unchanged):
  - exported signatures use `bindings::min_heap_char` / `bindings::min_heap_callbacks`
    (bindgen maps C `char` to `u8`, and C `char preallocated[0]` to
    `__IncompleteArrayField<u8>`);
  - the `swp` slot is read as raw pointer-sized bits because upstream stores the
    SWAP_WORDS_64/32/BYTES sentinels 0/1/2 there;
  - `pop` uses `ptr::copy` instead of `copy_nonoverlapping` because upstream `memcpy`
    receives identical source/destination when `nr == 1`, which is UB for the latter;
  - missing-doc lints were fixed with real documentation, not suppressed.
- Test harness caveat: the minimal test config does not enable `CONFIG_MIN_HEAP`, so the
  test tree forced `lib-y += min_heap_rust.o`. The final patch keeps the real Kconfig
  conditional. This validates compilation, linkage and KUnit, not the Kconfig path.

## Runtime / KUnit

QEMU boot with the project harness at `-smp 2`:

```
    # Subtest: min_heap_rust
# min_heap_rust: pass:8 fail:0 skip:0 total:8
    # Subtest: ucs2_string_rust
# ucs2_string_rust: pass:6 fail:0 skip:0 total:6
    # Subtest: once_rust
# once_rust: pass:3 fail:0 skip:0 total:3
INITRAMFS_TESTS_COMPLETE
```

The eight min_heap cases cover empty peek/full, init with external and NULL data,
push/pop ordering, pop_push, delete first/middle/last, heapify_all from an arbitrary array,
custom swap-callback invocation, and deterministic comparison against sorted arrays.
An initial `-smp 1` boot made the unrelated `once_rust` concurrency test fail; the same
kernel at the project's normal `-smp 2` passes it. That failure is not caused by this patch.

## Export matrix

- `nm vmlinux`: ten `__ksymtab___min_heap*`/`__ksymtab___min_heapify_all` entries.
- All ten are emitted by `export_c_symbol!` in the plain (non-GPL) form, matching upstream.
- No `min_heap.o` C object exists in the build; only `min_heap_rust.o`.
- The C translation unit had no module metadata; the Rust file correctly adds none.

## Independent audit

- `deepseek-v4.1-flash` adversarial verification: see `audit/verify-deepseek.md` once
  appended. Source-level findings, if any, are resolved before this migration is marked
  verified.

## Not claimed

- No 32-bit or non-x86 build of this object.
- No native consumer (e.g. dm-vdo) runtime test and no performance benchmark.
- The Kconfig selection path (`CONFIG_MIN_HEAP=y`) was not exercised by the forced-link harness.
- No claim is made about unrelated subsystems.
