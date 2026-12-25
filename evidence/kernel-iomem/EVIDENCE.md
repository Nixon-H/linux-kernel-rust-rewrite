# kernel/iomem.c — batch 0216 evidence

## Scope
kernel/iomem.c (165 lines): memremap/memunmap + devm variants.
4 plain EXPORT_SYMBOL sites. Compiled under CONFIG_HAS_IOMEM=y.

## Re-scope record
Original batch-0216 target utsname.c rejected at scoping: CONFIG_UTS_NS
unset — never compiles in this configuration (no utsname.o exists),
object verification impossible. Re-scoped to iomem.c as smallest
compiled-unmigrated kernel file. Scoping analysis in
evidence/iomem-scoping.md.

## Object-verified composition resolutions
Pristine kernel/iomem.o analyzed before transcription:
- x86 overrides BOTH arch_memremap_* — static fallbacks compile out.
- CONFIG_AMD_MEM_ENCRYPT unset: can_ram_remap is inline return-true,
  constant-folds with unevaluated arguments.
- CONFIG_HIGHMEM unset: PageHighMem = PAGEFLAG_FALSE; the pfn_to_page
  argument never evaluates upstream.
- CONFIG_BUG unset: WARN_ONCE/WARN_ON emit zero bytes (.rodata.str1.1
  contains only the devres release name). Control flow survives;
  devm_memunmap's devres_release side-effect call survives with the
  result discarded — exact upstream residue.
- region_intersects folded constants 0x1000200/0 object-verified.
- __va = offset + page_offset_base runtime variable read.
- rcu_read_lock_sched inside pfn_valid = preempt pair (banked class),
  shim-internal here.

## THE key finding — asm-alternatives LA57 constant patching
7.3.x has no CONFIG_X86_5LEVEL — LA57 is unconditionally runtime-detected.
MAX_PHYSMEM_BITS / VMALLOC_SIZE_TB are pgtable_l5_enabled() ternaries
compiled as alternative-patched instruction selections:
  mov $0x80000,%eax / jmp .altinstr_aux / mov $0x2000000,%eax (NR_MEM_SECTIONS)
  movabs $0x200000000000 / jmp .altinstr_aux+0x20 / movabs $0x32000000000000 (VMALLOC size)
with .altinstructions descriptors + .altinstr_aux bitmap-test fallbacks.

FIRST-IN-PROGRAM machinery. Decision (banked in iomem-scoping.md):
shim-mediate the two pervaded header inlines — rust_helper_pfn_valid,
rust_helper_is_ioremap_addr in rust/helpers/io.c compile upstream
verbatim INCLUDING the alternatives. Verified: helpers.o contains
.altinstructions/.altinstr_replacement sections and consumes
boot_cpu_data/mem_section/vmalloc_base/__preempt_count/
preempt_schedule_thunk exactly — the symbols MOVED, none vanished.

## Documented composition deviation
Extern call vs inline-patched sequence for pfn_valid/is_ioremap_addr,
semantics exact by verbatim compilation. Refinement queued behind the
asm-alternatives transcription infrastructure batch (x86 cpu_feature
machinery is pervasive — deserves one correct implementation; queued in
REMAINING_ISSUES).

## Object verification results
- Undefined symbols: pristine set minus shimmed-composition internals
  (all five moved-symbols confirmed inside helpers.o) plus the four
  rust_helper mediation symbols — exactly the predicted shape.
- .export_symbol: identical 0x40-byte sections, same four records
  (memremap/memunmap/devm_memremap/devm_memunmap), empty license
  strings both — plain exports exact.

## ERR_PTR composition
rust_helper_ERR_PTR banked (devres precedent); ERR_PTR(-ENOMEM)/(-ENXIO)
exact. devm_memremap_release/match transcribed as file-local callbacks
with the #release stringification ("devm_memremap_release") passed to
__devres_alloc_node exactly.
