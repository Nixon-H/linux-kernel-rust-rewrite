# Batch 0206 — mm/init-mm.c — Evidence

## Scope
The kernel's master mm_struct static initializer (init_mm), the
vma_dummy_vm_ops const, and setup_initial_init_mm(). This is the most
consequential static-data migration to date: init_mm is the root of all
memory-management state.

## Object-level ground truth — strongest validation in the program
The batch is pure static data, enabling byte-level comparison against the
pristine C object (captured before deletion):
- .data content [0,1160): BYTE-FOR-BYTE IDENTICAL (all differences zeroed
  relocations excluded)
- Relocations identical: init_top_pgt at 0x68, self-references init_mm+0xb0
  at 0xb0/0xb8 — exactly matching C's R_X86_64_64 output
- Symbol type/section identical

## Ground-truth catches (both fixed pre-boot)
1. swapper_pg_dir is a macro alias — the pristine object relocates to
   init_top_pgt. Initial extern used the macro name; corrected exactly.
2. The flexible-array extension: upstream's static initializer extends
   init_mm 8 bytes past sizeof(mm_struct) for the cpumask tail
   (MM_CID_STATIC_SIZE=0). Initial transcription missed it entirely —
   caught by the size comparison. Wrapper-type adaptation documented.

## Documented size adaptation (program rules)
Rust rounds object size to alignment (mm_struct has a 64-aligned member):
object is 1216 vs upstream 1160, with 56 inert zero bytes after the cpumask
tail. Every byte of the upstream extent is identical; nothing references
the slack. Behavioral equivalence argued and verified at object level.

## Config resolutions
LOCKDEP unset collapses MTREE_INIT_EXT to the zeroed-spinlock form
(evaporating the self-referential lockdep-map problem); RWSEM unlocked=0;
SEQCNT/RCUWAIT/spinlock/mutex static inits all-zero in this config;
x86 INIT_MM_CONTEXT sets ctx_id=1 only.
Nonzero inventory total: ma_flags=0x303, mm_users=2, mm_count=1, ctx_id=1,
plus 3 relocations — all verified in the object bytes.

## Rust capability established (kernel-wide)
rustc 1.100.1 accepts self-referential static addresses in const-eval
initializers (addr_of_mut! of the static being defined) and emits the
identical self-relocation as C. LIST_HEAD-style statics are now migratable
without shims or runtime fixups — a composition class applying to hundreds
of kernel static initializers.
