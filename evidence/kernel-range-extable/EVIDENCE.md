# Batch 0199 — kernel/range.c + kernel/extable.c evidence

## Scope

- **range.c**: add/subtract/merge/sort range arithmetic — consumed by
  x86 e820 memory setup at boot. Notable: consumed sort() and memmove()
  are themselves ALREADY-RUST symbols — cross-Rust linkage with zero C
  path, an implementation-independence milestone.
- **extable.c**: exception-table sorting/search and kernel text address
  classification — sort_main_extable runs during boot init; core_kernel_text
  is consumed by exception/fixup paths.

## New infrastructure — mutex static composition

First DEFINE_MUTEX migration: zeroed-static exact composition verified
(owner atomic64 zero, wait_lock zeroed raw spinlock per batch-0194
analysis, osq/first_waiter zero) with DEBUG_LOCK_ALLOC config-verified
absent. Kernel-wide reusable across hundreds of DEFINE_MUTEX sites.

## Config-verified resolutions

- FTRACE unset: is_ftrace_trampoline constant-false inline stub — the
  branch transcribed unreachable exactly as upstream compiles it
- BPF_JIT unset: search_bpf_extables/is_bpf_text_address NULL/false stubs
- HAVE_FUNCTION_DESCRIPTORS unset: identity macro, block compiles out
- KPROBES=y/OPTPROBES=y: real extern slot functions — manual declarations
- notrace: hotpatch attribute noise documented
- Linker section symbols (__start/__stop___ex_table, _stext/_etext,
  _sinittext/_einittext) as opaque address externs — exact

## Control-flow fidelity notes

- kernel_text_address goto-out cascade restructured as if/else-if chain —
  semantics verified pointwise: any-hit keeps ret=1, none-hit ret=0
- add_range_with_merge loop with interior i-- restructured exact
  (net-zero index mutation = same-index recheck)
- clean_sort_range inner-scan break semantics verified against upstream

## Validation results and honest coverage

- Boot 1231/0 on the final artifact — range.c arithmetic exercised by
  x86 e820 memory-map processing during early boot (genuine teeth)
- "Sorting __ex_table..." absent from boot log — EXPECTED: the build-time
  sorttable tool zeroes main_extable_sort_needed when pre-sorted; the
  sort_main_extable check itself executes at boot (partial coverage)
- kernel_text_address consumers (stack traces, unwind) not heavily
  exercised in a fault-free boot — linkage+compositional validation noted

## Harness catches this batch

1. is_kprobe_insn_slot/optinsn_slot treated as real externs — LINK FAILURE
   root-caused: with __ARCH_WANT_KPROBES_INSN_SLOT they are header inlines
   wrapping __is_insn_slot_addr(&kprobe_*_slots) — DEFINE_INSN_CACHE_OPS
   expansion. Corrected to exact composition; kprobe_insn_cache opaque-
   typed (address-only usage, documented).
2. kprobe_insn_cache absent from bindgen — opaque c_void typing exact
   since usage is purely by-address passthrough.
3. SyncStatic privacy lint — kernel pub visibility requirement.

## Stage-3 review — PASS

- Pointer-arithmetic exactness: stop-start element-count via offset_from
- goto-cascade restructure verified pointwise (any-hit ret=1 semantics)
- ct_nmi enter/exit ordering exact around the check cascade
