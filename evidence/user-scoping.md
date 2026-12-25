# Batch 0218 scoping — kernel/user.c (continuation surface)

## Target confirmation
kernel/user.c (261 lines) — compiled-unmigrated, object exists (6048
bytes). Config gates resolved: KEYS/BINFMT_MISC/BASE_SMALL all unset —
init_binfmt_misc, keyring machinery compile out; UIDHASH_BITS = 7 (128
buckets). init_user_ns survives unconditionally.

## Object-verified survivor surface
Defined: alloc_uid, find_user, free_uid, init_user_ns, root_user,
uid_cache_init, uid_cachep, uid_hash_find, uidhash_lock, uidhash_table.
Undefined (extern consumption): kmem_cache_alloc_noprof,
__kmem_cache_create_args, kmem_cache_free, memset,
_raw_spin_lock_irq/_irqsave + unlock variants,
refcount_dec_and_lock_irqsave, refcount_warn_saturate.
Note: NO exports of uid functions — grep upstream for exact export
sites (init_user_ns is EXPORT_SYMBOL_GPL; check free_uid/others).

## Composition inventory requiring resolution
1. init_user_ns static initializer — THE CRUX. NS_COMMON_INIT macro
   layer resolves through _Generic to user_ns constants:
   USER_NS_INIT_INO/USER_NS_INIT_ID + userns_operations pointer +
   REFCOUNT_INIT/ATOMIC_INIT + four LIST_HEAD_INIT self-referential
   entries (ns_unified_node/ns_tree_node/ns_owner_node list_entry +
   ns_owner_root list_head). uid/gid/projid_map: nested struct with
   extent[0] = {0,0,0xffffffff} + nr_extents=1 — exact layout
   reconstruction needed (bindgen opacity likely). flags =
   USERNS_INIT_FLAGS — resolve value. The banked init_mm self-referential
   static pattern (addr_of_mut in const init) applies to the LIST_HEAD
   entries.
2. root_user static: REFCOUNT_INIT(1) + GLOBAL_ROOT_UID +
   RATELIMIT_STATE_INIT — ratelimit struct layout (banked from
   test_ratelimit migration?).
3. uidhash machinery: hlist compositions (banked hlist shim/composition
   class), spinlock irq/irqsave variants (banked spinlock composition —
   the irqsave flags pattern exists in objpool evidence),
   refcount_dec_and_lock_irqsave extern, kmem_cache chain —
   __kmem_cache_create_args is 7.3.x args-struct form — resolve exact
   composition (differs from banked kmem_cache_create).
4. alloc_uid/find_user/free_uid/uid_hash_find/uid_hash_insert/
   uid_cache_init — the function bodies: uidhashentry macro arithmetic,
   GFP flags, in_interrupt/composition gates, memset extern.
5. uid_cache_init: __init or initcall? — check upstream annotation and
   caller; kmem_cache_create args composition.

## Open resolution items for next turn
- Exact struct layouts: user_namespace/ns_common (7.3.x NEW layout with
  ns_id + three list-entry nodes + owner root), user_struct, uidmap
  extents — check bindgen exposure before manual reconstruction
- USERNS_INIT_FLAGS / USER_NS_INIT_INO / USER_NS_INIT_ID values
- __kmem_cache_create_args exact signature (7.3.x form)
- ratelimit_state layout — banked?
- spin_lock_irqsave vs irq variants exact selection per call site
- export matrix: verify which of init_user_ns/free_uid carry exports
  upstream (init_user_ns GPL confirmed; addressable objects present for
  free_uid/init_user_ns/uid_cache_init in pristine)

## Program state at banking
245 artifacts audit-clean through batch 0217 (commit e5cff9c).
recon-0217 preserved as next patchgen reference. Disk 8.4GB free.
