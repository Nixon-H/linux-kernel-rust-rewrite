# Batch 0216 re-scope — kernel/iomem.c deep resolution (continuation surface)

## Re-scope rationale
Original target kernel/utsname.c REJECTED at scoping: CONFIG_UTS_NS unset —
utsname.c never compiles in this configuration (no utsname.o in build),
making object verification impossible. Candidate pool corrected to
compiled-but-unmigrated kernel files: iomem.c (165) selected as smallest.

## File composition
6 functions: memremap(427B), memunmap(57B), devm_memremap(142B),
devm_memunmap(26B), devm_memremap_release/match (tiny statics).
memremap/memunmap/devm_memremap/devm_memunmap exported plain EXPORT_SYMBOL.

## Object-verified resolutions (pristine kernel/iomem.o analyzed)
- x86 DEFINES arch_memremap_wb + arch_memremap_can_ram_remap overrides —
  both static fallback functions compile out ENTIRELY.
- CONFIG_AMD_MEM_ENCRYPT unset → arch_memremap_can_ram_remap is
  static-inline return-true → compiles out; NOT in object.
- CONFIG_HIGHMEM unset → PageHighMem constant-false → !PageHighMem
  constant-true → pfn_to_page argument compiles out dead.
- CONFIG_BUG unset → WARN_ONCE emissions compile to zero bytes —
  .rodata.str1.1 contains ONLY "devm_memremap_release" (devres name).
- region_intersects called with folded constant 0x1000200
  (IORESOURCE_SYSTEM_RAM = MEM|SYSRAM) + desc 0.
- Extern consumption: arch_memremap_wb, ioremap_wt/wc, iounmap,
  region_intersects, devres machinery (__devres_alloc_node/devres_add/
  devres_free/devres_release), mem_section, page_offset_base,
  vmalloc_base, boot_cpu_data, __preempt_count, preempt_schedule_thunk.
- rcu_read_lock_sched = banked preempt-disable/enable pair
  (PREEMPT_RCU unset), banked composition reusable exactly.
- memunmap: is_ioremap_addr = addr >= vmalloc_base(var) &&
  addr < VMEMORY_END — VMALLOC_SIZE_TB itself la57-ternary-dependent.
- __va(x) = x + page_offset_base (runtime variable read).

## THE BLOCKING COMPOSITION — alternative-patched LA57 constants
pfn_valid's inlining involves NR_MEM_SECTIONS = 1 << SECTIONS_SHIFT where
SECTIONS_SHIFT = MAX_PHYSMEM_BITS - 27 and MAX_PHYSMEM_BITS =
pgtable_l5_enabled() ? 52 : 46 — a RUNTIME capability ternary.
The object compiles this as alternative-patched instruction selection:
```
mov $0x80000,%eax      # l4 NR_MEM_SECTIONS (2^19)
jmp .altinstr_aux      # patching fallback
mov $0x2000000,%eax    # l5 NR_MEM_SECTIONS (2^25)
cmp %rax,%rcx
```
plus a second pair 0x20000/0x800 (subsection constants) with its own
.altinstr_aux+0xe fallback. The aux sections contain the
boot_cpu_data.x86_capability bitmap test for X86_FEATURE_LA57.
This is static_cpu_has/asm-alternatives machinery — FIRST-IN-PROGRAM.

## Three options banked for next-turn decision
A. Exact transcription: global_asm emitting the alternative-patching
   sequences + .altinstructions entries + .altinstr_aux fallback code
   manually. Deepest fidelity; first-of-kind machinery; laborious but
   permanently banked for the hundreds of capability-test sites ahead
   (cpu_feature_enabled is pervasive kernel-wide).
B. Helper-mediated: rust/helpers C shim compiling upstream pfn_valid/
   section constants verbatim (the bindings::list_* precedent). Rust
   consumes extern calls. Documented composition deviation — object
   differs (call vs inline-patched) but semantics exact.
C. Hybrid: transcribe Rust-side everything except the la57-ternary
   constants, which consume tiny shim accessors. Documented deviation
   scope minimized to exactly the constants.

Recommendation: B or C for batch 0216 progression, with A queued as a
dedicated infrastructure batch (x86 asm-alternatives transcription)
since the mechanism is pervasive and deserves one correct implementation.

## Remaining resolution detail needed at transcription time
- valid_section: SECTION_MARKED_PRESENT bit test on ms->section_mem_map
  low bits (disassembly: test $0x2 at usage flags — verify exact bit)
- early_section: SECTION_IS_EARLY bit
- pfn_section_valid: bitmap bt at usage+0x10, index = (pfn >> 0x15) & 0x3f
  within subsection bitmap — PFN_SUBSECTION_SHIFT math exact
- mem_section access: SPARSEMEM_EXTREME root-array indexing
  (mem_section[root] dereference then [sec] element) — disassembly shows
  two-level: load mem_section + section_nr*8 then null-tests
- devm_memremap: devres_alloc_node composition — __devres_alloc_node
  extern with devres release-fn pointer + GFP_KERNEL + dev_to_node
  (banked helper exists in devres.c)
- The branchless boolean tail composition — compiler-specific; transcribe
  natural control flow and verify object-level convergence; LLVM
  branchless conversion is optimizer-domain, tolerated if structure
  matches (precedent: async.c tolerances).

## Program state at banking
243 artifacts audit-clean through batch 0215 (commit 7465b16).
Series 185 patches. Disk 3.3GB free — monitor.
