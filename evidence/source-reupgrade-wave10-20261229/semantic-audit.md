# Wave-10 semantic/layout/memory-ordering audit

Scope: exact active-config source composition for the three converted units.
This is the compact human audit backing the interface, export, byteverify, and
differential artifacts.  The upstream tree read was Linux 7.3.7 in
`/home/nixon/kernel-build-env/pristine-7.3.7`.

## Common active configuration

Relevant `.config` facts:

- `CONFIG_X86_64=y`, `CONFIG_64BIT=y`, `CONFIG_MMU=y`;
- `CONFIG_HAVE_EFFICIENT_UNALIGNED_ACCESS=y`;
- `CONFIG_DCACHE_WORD_ACCESS=y`;
- `CONFIG_SIPHASH_KUNIT_TEST=y`;
- `# CONFIG_BUG is not set`;
- `# CONFIG_DEBUG_VM is not set`, and `CONFIG_DEBUG_VM_RB` is absent/unset;
- `# CONFIG_REFCOUNT_INTERRUPT_KUNIT_TEST is not set`.

## `lib/siphash.c`

- On x86-64, `BITS_PER_LONG=64`; the optional aligned out-of-line implementations
  are compiled out.  The active object contains only the unaligned byte-input
  implementations plus fixed-width exported compositions.
- On 64-bit, HalfSipHash is upstream's SipHash1-3 composition over 64-bit state,
  not the 32-bit HalfSipHash permutation.
- `siphash_key_t` and `hsiphash_key_t` are both 16 bytes, align 8, in this
  configuration.  Compile-time assertions enforce size/alignment.
- Full eight-byte blocks use unaligned 64-bit little-endian loads, as selected
  by the active efficient-unaligned configuration.
- Partial tails use x86 `load_unaligned_zeropad()` masked by
  `bytemask_from_count()`.  This can deliberately perform a wider word load and
  relies on the kernel exception-table contract for page-crossing over-read;
  replacing it with a byte loop would not be an exact active-composition port.
- The Rust implementation emits the same EX_TYPE_ZEROPAD (20) record format:
  `.long (from)-.`, `.long (to)-.`, `.long 20` in `__ex_table` with
  `"aM", @progbits, 12`.  Both oracle and Rust objects have two 12-byte records
  and four `R_X86_64_PC32` relocations; target offsets differ only because
  independent compiler text layout differs.
- All additions are explicitly wrapping; round rotations/counts and the b-length
  high-byte composition match upstream.  No extern symbols exist.

## `lib/refcount.c`

- `refcount_t` wraps `atomic_t`: size 4, align 4, counter at offset 0.  Spinlock
  and raw-spinlock representations are both 4 bytes/align 4 in the active
  non-lockdep/non-RT configuration.  Compile-time assertions enforce these
  facts; mutex is passed only as an opaque exact ABI pointer.
- With `CONFIG_BUG=n`, `refcount_warn_saturate()` has no diagnostic/printk
  extern.  Its machine-visible behavior is the saturation store of
  `REFCOUNT_SATURATED` (`0xc0000000`, `INT_MIN/2`) and return.
- Oracle undefined symbols are exactly `_raw_spin_lock`, `_raw_spin_unlock`,
  `_raw_spin_lock_irqsave`, `_raw_spin_unlock_irqrestore`, `mutex_lock`, and
  `mutex_unlock`; the Rust object has the same set.
- Exact atomic composition:
  - `atomic_read()` is a volatile single-copy dword load;
  - `atomic_set()`/`refcount_set()` is a volatile/WRITE_ONCE dword store;
  - `atomic_try_cmpxchg_release()` is LOCK-prefixed dword cmpxchg with the
    in-out expected value in `%eax` and ZF capturing success;
  - `atomic_fetch_sub_release(1)` is LOCK-prefixed xadd of -1 returning the
    preceding value;
  - `smp_acquire__after_ctrl_dep()` is a compiler acquire fence on x86 and emits
    no additional machine fence.  Rust inline assembly has memory effects by
    default, so compiler ordering is preserved at the RMW boundary as in the
    established wave-8 lockref/dec_and_lock conversions.
- `refcount_dec_not_one()` preserves unsigned wraparound comparison semantics
  for hostile/corrupted states.  LLVM algebraically spells `new > val` as a
  zero test after `new=val-1`; this is equivalent to the oracle's unsigned
  compare and is adjudicated as compiler representation.
- `refcount_dec_and_test()` is an oracle-local outlined helper.  Rust emits the
  exact local name and objcopy localization makes it lowercase-`t`, matching
  the oracle binding class.  The helper saturates after nonpositive old values
  and returns success only for the exact one-to-zero transition.
- Lock compositions preserve upstream ordering: fast `dec_not_one` first, lock
  only on the slow path, dec-and-test while locked, unlock/irqrestore only on
  failure, and retain lock/irq state on success.

## `mm/interval_tree.c`

- This is not the already-converted generic `lib/interval_tree.c`; it is the
  mm-specific double instantiation of `INTERVAL_TREE_DEFINE()` for:
  - `struct vm_area_struct`, rb field `shared.rb`, augmented field
    `shared.rb_subtree_last`, endpoints `vma_start_pgoff()`/
    `vma_last_pgoff()`;
  - `struct anon_vma_chain`, rb field `rb`, augmented field `rb_subtree_last`,
    endpoints through `avc_start_pgoff()`/`avc_last_pgoff()`.
- With `CONFIG_DEBUG_VM_RB` unset, the cached debug verify helper and
  `VM_WARN_ON_ONCE_VMA()` diagnostic are absent exactly as in the oracle.
- Exact active offsets asserted or oracle-disassembly confirmed:
  - VMA `vm_pgoff` 0x50, anon-pgoff low 0x2c, anon-pgoff high 0x84,
    `shared` 0x88, `shared.rb` 0x88, `shared.rb_subtree_last` 0xa0;
  - `address_space.i_mmap` 0x40;
  - `anon_vma_chain.rb` 0x20, `rb_subtree_last` 0x38, chain size 64;
  - `anon_vma.rb_root` 0x48, cached-leftmost at 0x50;
  - `rb_node` 24 bytes/align 8; `rb_root_cached` 16 bytes with root at 0 and
    leftmost at 8;
  - `vm_area_struct` is cacheline-aligned (align 64), which is asserted.
- Bindgen exposes `anon_vma` and `anon_vma_chain` as opaque incomplete types.
  The exported signatures retain those exact types; internally the Rust unit
  uses `repr(C)` layout mirrors whose relevant offsets/sizes are compile-time
  asserted and independently match oracle machine-code offsets.
- Endpoint arithmetic is exact active-config unsigned-long arithmetic:
  - file start is `vm_pgoff`;
  - file last is `vm_pgoff + ((vm_end-vm_start)>>PAGE_SHIFT) - 1`;
  - anonymous start is `(hi << 32) + lo` on the active 64-bit split-word layout;
  - anonymous last uses the same page-count shape;
  - `PAGE_SHIFT=12` is asserted.
- Insertion updates ancestor `subtree_last` during descent, initializes the new
  node's augmented maximum, links it, publishes cached leftmost before calling
  `__rb_insert_augmented` for cached insertion, and uses noncached augmented
  insertion only in `mapping_rmap_tree_insert_after` exactly as upstream.
- Erase uses the exact augmented three-case successor state machine from
  `include/linux/rbtree_augmented.h`: copy before successor installation,
  propagate from parent-to-successor in case 3, propagate from the exact final
  tmp node, and invoke `__rb_erase_color` only when a black-height rebalance
  parent is returned.
- Iteration uses inclusive endpoints, the root/leftmost fast-path range
  rejection, subtree search under the upstream invariant, and the exact
  climb-from-right-child iteration logic.
- The execution boundary is exactly three externs: `__rb_erase_color`,
  `__rb_insert_augmented`, and `rb_next`.  No exports are present in either
  object.

## Interface and localization result

All three standalone and integrated objects are oracle-interface MATCH with:
no missing/extra semantic definitions, no missing/extra undefined symbols, no
binding mismatches, and no `rust_helper_*`/shim contamination.  The generated
localization lists correctly localize `refcount_dec_and_test` and the mm
interval-tree exact oracle-local callback/search/vma-last helpers.  Siphash
has no oracle-local exact-name symbols requiring localization.
