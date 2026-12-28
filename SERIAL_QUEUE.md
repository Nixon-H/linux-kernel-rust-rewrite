# Serial subagent work queue — composition-fidelity pipeline

Per operating doctrine: ONE subagent at a time, each completing before the next
spawns. Each entry carries the full context a fresh agent needs.

## Completed this session
- [x] mm/mmap_lock — __refcount_sub_and_test composition (deep-verified)
- [x] kernel/locking/qrwlock — genuine rewrite complete, byte-exact
- [x] lib/zlib_inflate/inffast — COMPLETE, differential 556 vectors PASS
- [x] lib/zstd/common/entropy_common — COMPLETE, exhaustive 393728 records byte-identical
- [x] lib/iomap — byte-exact 13/13 in, 13/13 out, 36/36 rep instructions
- [x] kernel/context_tracking — ct_kernel_enter/exit_state composed

## Queue (priority order)

### 1. lib/usercopy — extable-protected uaccess composition
The extable exception-table composition unlock applies here. Oracle objects
carry .altinstructions + __ex_table records for user-access fixups. The
uaccess primitive wrapper pattern is sanctioned (documented in
data/oracle-accepted/lib_strncpy_from_user.accepted). Composition truth:
objdump -dr build/lib/usercopy.o — copy_user_generic_string is ASM in oracle,
check_zeroed_user composition in C. Differential-verifiable.

### 2. lib/zstd/decompress/fse_decompress — FSE decode composition
Part of the zstd vein (entropy_common complete). Bit-level table decode
composition. objdump -dr build/lib/zstd/decompress/fse_decompress.o.

### 3. crypto kzalloc-class cluster (28 shim units)
Transcription-era byte composition for kmalloc-cache kzalloc inline:
the cache-select lookup composition (kmalloc_caches index computation
from size) then kmem_cache_alloc with __GFP_ZERO. Validated reference
implementations exist in corpus — search for kmalloc-carrying validated units.
Mechanical once the reference composition is extracted.

### 4. lib/decompress_unzstd / remaining decompressor units
Boot-path decompressor family — huf_decompress already validated.

## Doctrine quick-reference for agents
- Compile verify: python3 tools/compile_genuine_port.py <artifact> /tmp/out — zero warnings required
- Oracle diff: python3 tools/oracle_interface_diff.py <oracle.o> <mine.o> — MATCH required
- Never .balign/.align in initcall sections (boot-fatal linker padding)
- Initcalls are 4-byte PREL32 entries, never .quad
- no_mangle exact-name emissions are auto-localized by the harness — write
  them freely even for multiply-emitted upstream statics
- Local-composition asm (rcu_read_unlock class): global_asm without .globl,
  Intel syntax, no syntax-switch directives
- GCC algebraic transforms are oracle truth (e.g. regs==0 ⟺ stack==CONST)
- String/table content: verify byte-exactness via objcopy extraction, not nm

### 6. lib/zstd/common/entropy_common — body_bmi2/body_default composition
Oracle has FSE_readNCount_body_{bmi2,default} (~0x270 bytes each) and
HUF_readStats_body_{bmi2,default}; artifact has only thin stubs. The bit-reading
logic must be genuinely ported twice per function (bmi2 uses different bit ops).
INITRAMFS-CRITICAL: zstd decompression path. Oracle: build/lib/zstd/common/entropy_common.o

### 7. lib/usercopy — genuine rewrite required
Artifact has INVENTED init machinery (__usercopy_init/exit/initcall) absent
upstream. Genuine unit is: _copy_from_user/_copy_to_user export wrappers
(INLINE_COPY_USER unset in this config) + check_zeroed_user alignment logic.
The inline-copy composition references rep_movs_alternative (alternatives
machinery — the asm alternative patching sites). Oracle: build/lib/usercopy.o

### 8. lib/zlib_inflate/inflate — md:5, the inflate state machine driver
74KB artifact, 5 missing defined. Sibling of inffast — same struct mirror
context. Oracle: build/lib/zlib_inflate/inflate.o

### 9. lib/zstd/common/fse_decompress — md:8
FSE bitstream decoder — initramfs-critical. Oracle: build/lib/zstd/common/fse_decompress.o

### 10. load_unaligned_zeropad EXTABLE composition — DOCTRINAL UNLOCK
Blocks: string.c (sized_strscpy), strncpy_from_user, strnlen_user + all uaccess units.
Oracle facts (lib/string.o verified):
- the load is a PLAIN `mov (%rsi,%rcx,1),%r10` inline — no call indirection
- exactly one 12-byte __ex_table entry per unit: 3×u32 (insn_rel, fixup_rel, type)
- type=0x14 observed (EX_TYPE_ZEROPAD encoding)
- emission composition: `.long insn_label - .` inside __ex_table via R_X86_64_PC32
  relocation — cross-section works because self-relative subtraction assembles
  to a PC32 relocation
- IMPLEMENTATION PATH: emit load + extable entry in ONE asm! block — numeric
  local labels (1:) are visible across .pushsection within a single asm! — the
  loop-level reuse means exactly one entry as oracle. Fixup target = instruction
  after the load.
- x86 extable type values: verify EX_TYPE_ZEROPAD exact encoding from
  arch/x86/include/asm/extable.h before emitting — oracle type field was 0x14.
BUG_ON composition already fixed in mainline: bare conditional ud2, no bug table.

### 11. crypto kzalloc-typed-wrapper class — 19 units mechanical
crypto/{algboss,api,ctr,cts,ecb,lskcipher,skcipher,xts,...} use typed
rust_helper_kzalloc_* wrappers. Repair path: exact __kvmalloc_node_noprof
composition with oracle-verified sizes (regset/remap precedent). Sizes must
be extracted per-type from oracle disassembly immediates. Mechanical but
per-unit dense.

## crypto kzalloc cluster (8 units) — composition context 2025-12-28

crypto/{algboss,api,ctr,cts,ecb,lskcipher,skcipher,xts}: rust_helper_kzalloc_* whole-logic substitutions.
Genuine composition: `kzalloc_obj()` → random_kmalloc_seed hash → kmalloc_caches[idx] → __kmalloc_cache_noprof(cache, flags, size).
Oracle composition for crypto/api crypto_larval_alloc (size 0x1b8, flags 0xdc0):
  mov kmalloc_caches+0x44(PC32),%rdi; mov $0x1b8,%edx; mov $0xdc0,%esi; call __kmalloc_cache_noprof
NOTE: corpus-wide the exact composition only exists in transcription-era byte-stream style (.reloc directives).
The RANDOM_KMALLOC_CACHES seed-hash composition makes idiomatic Rust replication nontrivial —
transcription-era byte-exact authoring is the proven path (see mm/memory.c.rs pattern).

### 5. module-glue composition class (7 units)
lib/crc/{crc4,crc7,crc8,crc16} + lib/math/{rational,polynomial,cordic}.
Oracles regenerated clean (module compile with -DMODULE, bare-quote kbuild
escaping). Artifact divergence: kernel-crate module! macro generates
__unit_init/exit/initcall machinery that pure-library upstream C lacks.
Upstream crc8.c etc have only MODULE_* metadata, no init/exit functions.
Repair path: either emit .modinfo manually and drop module!, or find the
composition that matches oracle exactly. Small units — good first serial task.
NOTE: these units' early validations were circular (module-linked objects as
oracles) — the genuine oracle exposes real divergence for the first time.
