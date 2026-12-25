# crypto/api.c — batch 0226 evidence — the crypto core capstone

## Scope
crypto/api.c (687 lines): the cryptographic core API — algorithm registry
(crypto_alg_list/crypto_alg_sem/crypto_chain), larval lifecycle with
completion-based waiting, tfm alloc/create/destroy, refcounted module/alg
references. 19 exports. Eliminates the extern boundary for the entire
migrated crypto family (zero-C-dependency objective).

## Object-verified composition resolutions
- crypto_alg full layout cross-verified at 7 offsets (0x20/0x28/0x2c/0x38/
  0x140/0x168/0x180) against mod_get/alloc_tfm/create_tfm disassembly.
- MODULE_UNLOAD unset: try_module_get = state!=GOING check (cmpl $2 at
  module+0 — instruction-identical); module_put zero-code.
- refcount_inc inline: lock xaddl at cra_refcnt+0x38 INSTRUCTION-IDENTICAL
  with saturation edges calling refcount_warn_saturate.
- JUMP_LABEL unset: static key = 4-byte atomic; plain load/store.
- fatal_signal_pending object-verified: current_task load, testq $2 at +0
  (TIF_SIGPENDING), testb $1 at +0x609 (SIGKILL mask).
- kzalloc_obj constant-size kmem_buckets chain via rust/helpers/crypto_api.c
  shim — helper object emits kmalloc_caches+0x44 PC32 + movl $0x1b8
  byte-identical to pristine larval_alloc.
- create_tfm/alloc_tfm dynamic paths: direct __kmalloc_node_noprof/
  __kmalloc_noprof with 0xdc0 (GFP_KERNEL|__GFP_ZERO folded).
- LIST_HEAD self-referential statics; rwsem/blocking-notifier-head zero-init
  (32/40-byte objects verified).
- list_add/del_init: DEBUG_LIST valid_or_report extern + inline stores.
- 60*HZ=15000 killable timeout; NOTIFY_STOP=0x8001.

## SYS-COMPLETION-KEY systematic finding
init_swait_queue_head macro carries a function-scope static lock_class_key
(1-byte bss) whose address is passed to __init_swait_queue_head even with
LOCKDEP unset — object-verified in pristine api/akcipher/test_objpool.
Batch 0223 akcipher and the earlier test_objpool transcription pass NULL —
a real divergence class logged as SYS-COMPLETION-KEY in REMAINING_ISSUES
for the batch-0227 refinement sweep. api.c emits the correct composition.

## Object verification results
- Exported functions: IDENTICAL (19)
- Undefined symbols: exact documented shape (cache chain helper-mediated)
- Zero panic machinery; zero warnings
