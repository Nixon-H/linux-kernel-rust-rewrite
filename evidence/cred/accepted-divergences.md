# kernel/cred — accepted divergences

## cred_cache_name / cred_panic_fmt (extra defined, unmangled) — NOISE CLASS

The oracle contains the same strings byte-for-byte under GCC's auto-generated
`.LCn` labels, which never enter the symbol table. The artifact emits them via
global_asm in the exact upstream section composition (.rodata.str1.1 with
correct entsize/flags), which requires referenceable labels. Rust composition
machinery cannot replicate `.L`-invisibility with correct direct-access
relocations (GOTPCREL indirection results instead — verified experimentally).
Content, section placement, and access semantics are oracle-identical; only
label visibility in the symtab differs. Zero runtime effect.

All instruction-level compositions verified byte-identical, including
refcount_inc (xadd saturation sequence) and the rcu_read_unlock local emission.
