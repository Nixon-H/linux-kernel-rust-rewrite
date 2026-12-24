# PRINTF BATCH — COMPLETE (batch 0188)

**Status: CLOSED-pending-audit. All 28 families transcribed, compile-validated,
wired, boot-validated 24/24+4skip filtered, zero-failure full regression.**
See EVIDENCE-printf.md in this directory for the closure matrix. The
defect-analysis below remains as process documentation.

---

# Batch 0188 printf_kunit — continuation surface

## State at consolidation (updated — medium layer banked)

- Harness foundation + simple families + medium pointer families
  COMPILE-VALIDATED zero-error zero-warning in lib/tests/printf_kunit_rust.rs
  (494 lines, unwired — no Makefile entry, C source intact)
- scanf half CLOSED audit-clean as batch 0187
- kunit_skip RESOLVED EXACTLY: bindings has struct kunit layout,
  kunit_try_catch_throw (diverging), kunit_get_current_test; composition is
  WRITE_ONCE status + scnprintf status_comment + throw. The documented
  blocker is cleared.

## Compile-validated case families so far

- test_basic, test_number, test_string — simple format validation exact
  (including the narrowing %hh* matrix with exact integer promotion)
- null_pointer, error_pointer — constant expectations exact
- invalid_pointer — test_hashed macro exact
- hash_pointer — CRNG skip gate exact; hash is 32-bit so top-8 zeros
  MEMEQ semantics verified
- kernel_ptr — kptr_restrict case analysis exact
- symbol_ptr — trivially empty upstream

## What the foundation contains (validated machinery)

1. do_test — upstream six-check validation core exact: return-length,
   before-buffer canary (memchr_inv PAD_SIZE), zero-size write check,
   NUL-termination, beyond-NUL canary, beyond-buffer canary, content memcmp.
   Canary layout exact: test_buffer = alloced_buffer + PAD_SIZE, total
   BUF_SIZE + 2*PAD_SIZE.
2. test_passes — the C-variadic __test exact: four passes (full BUF_SIZE,
   random truncation get_random_u32_inclusive(1, elen+1), size 0, kvasprintf
   allocation path with elen+1 memcmp including NUL). VaList::clone per pass
   reproduces the exact upstream va_copy discipline — va_list ownership
   lesson: vsnprintf CONSUMES the passed VaList (drop = va_end per kasprintf
   precedent); never drop() after passing.
3. get_random_u32_inclusive composed from exported __get_random_u32_below
   with exact rejection-free width semantics.
4. suite_buffers_init composition with TOTAL_TESTS static.

## Case transcription roadmap (28 upstream cases)

SIMPLE (no fixtures — transcribe first):
- test_basic, test_number, test_string — pure format-string validation
- null_pointer, error_pointer, invalid_pointer — constant expectations
  (ZEROS/ONES 64-bit constants; PTR/PTR_STR/PTR_VAL_NO_CRNG exact)

COMPILE-VALIDATED SINCE (23 of 28 cases in artifact, zero-warning):
- struct_resource, struct_range — fixtures exact, ulong type discipline
- errptr — CONFIG_SYMBOLIC_ERRNAME unset, errname block documented gated
- hex_string, mac, uuid — data fixtures exact
- ip4, ip6 — sockaddr layouts, transmute byte-array composition for in6_addr
- time_and_date — rtc_time/timespec64 exact
- struct_clk, netdev_features — trivially empty upstream

REMAINING 3 families — extraction COMPLETE in this doc, transcription pending
(bitmap and fourcc DONE compile-validated since — inline compositions exact:
bitmap_zero/fill small-const paths transcribed as direct word writes, NOT
externs — __bitmap_zero/__bitmap_fill have no symbols; __bitmap_set exported):

1. bitmap: DONE — compile-validated. Original notes: bitmap_zero/fill/set are INLINE compositions over __bitmap_set/
   __bitmap_zero/__bitmap_fill exports. set_bit is x86 header asm — use the
   batch-0181 migrated bitops composition (check how bitops_kunit_rust.rs
   invokes it). large_bitmap uses bitmap_zalloc(1<<16)/bitmap_set(1,20)/
   bitmap_set(60000,15)/bitmap_free. Test matrix extracted verbatim in the
   upstream file lines 583-617.

2. fourcc_pointer: DONE — compile-validated. Original notes: five static tables extracted verbatim (try_cc 4 rows,
   try_ch/chR/cl/cb 1 row each), format family %p4cc/ch/chR/cl/cb. Simple
   data-driven — easiest remaining family.

3. dentry: fixture is self-referential static array test_dentry[4] —
   d_parent links + QSTR_INIT pointing name at each entry's own d_iname
   (d_shortname.string union access in 7.3.7). Rust statics cannot
   self-reference — construct at RUNTIME in the test body (stack or
   leaked allocation): semantically identical validation content,
   documented adaptation. qstr layout: anon union {hash,len},name.
   Width-format cases %-12pd2/%12pd2 included.

4. flags: page_flags_test fully extracted upstream lines 620-680 — builds
   cmp_buf with the SAME pft layout constants then validates %pGp against it
   (self-consistent construction). pft constants for THIS config already
   solved in vsprintf_rust.rs lines 2703-2720: SECTIONS/NODES/LAST_CPUPID/
   KASAN width 0, ZONES width 2 shift 62 mask 3. NR_PAGEFLAGS=21,
   PAGEFLAGS_MASK=0x1fffff, PG_uptodate=3/dirty=4/lru=5/active=8/
   swapbacked=17 all in bindings. VM_READ=1/EXEC=4/MAYREAD=16/MAYWRITE=32/
   MAYEXEC=64 in bindings. GFP constants NOT in bindings — enum-order chain
   in include/linux/gfp_types.h lines 27-67: extract ___GFP_DMA_BIT/
   ___GFP_HIGH_BIT positions and __GFP_BITS_SHIFT carefully; GFP_ATOMIC=2080
   in bindings as anchor verification. GFP_TRANSHUGE =
   GFP_TRANSHUGE_LIGHT|__GFP_DIRECT_RECLAIM chain needs full resolution.
   kunit_kmalloc precedent: plain kzalloc composition per string_helpers
   migration. The numeric-remainder cases use snprintf into cmp_buffer with
   %#lx runtime formatting — transcribe exactly.

5. fwnode_pointer: software_node fixtures + software_node_register_
   node_group/software_node_fwnode/unregister exports + kunit_skip on
   registration failure (machinery now available exactly).

ORIGINAL EXTRACTION-BASED PLAN (superseded by the above):
- struct_resource, struct_range — struct resource layout from bindings
  (start/end/flags fields; IORESOURCE_MEM constant)
- errptr — IS_ERR/PTR_ERR composition
- flags, bitmap — bitmap machinery (migrated bitmap layer exists)
- struct_va_format — va_format struct trivial

DEEP FIXTURES (highest trap risk — never transcribe from memory):
- addr, escaped_str, hex_string, mac, ip4, ip6, uuid — socket/inet layouts
- dentry — dentry/vfsmount construction fixtures (deepest)
- struct_va_format, time_and_date, struct_clk, bitmap, netdev_features,
  flags, errptr, fwnode_pointer, fourcc_pointer

## Machinery notes

- test() macro composition: elen = strlen(expect) — use CStr byte count.
- Variadic promotion: SAME VarargPromote discipline as scanf batch —
  narrow types promote to c_int at variadic call sites. printf's %hh*
  tests DEPEND on exact promotion — never pass u8/i8/u16/i16 directly.
- test_hashed macro: snprintf to buf FIRST (direct variadic snprintf call),
  then test(buf-content, fmt, p) — two-layer validation.
- Registration: literal fn expansion per batch-0184 lesson; flattened
  non-parameterized (printf has no parameterized cases).
- kunit_skip UNRESOLVED — decide during hash_pointer transcription.

## Wiring sequence when cases complete

1. Makefile: printf_kunit.o → printf_kunit_rust.o
2. Delete lib/tests/printf_kunit.c
3. Canonical artifact kernel-rust/lib/tests/printf_kunit.c.rs
4. CONFIG_PRINTF_KUNIT_TEST=y already set in build config
5. Compile gate → build gate → filtered boot printf* → full boot → closure
