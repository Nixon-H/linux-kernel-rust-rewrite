# crypto/algboss.c — batch 0229 evidence

## Scope
crypto/algboss.c (254 lines): crypto algorithm manager — template-instantiation
probe threads, nested-parenthesis template-name parser, self-test scheduling,
notifier dispatch. Composite object: cryptomgr-y := algboss_rust.o testmgr.o —
KBUILD_MODNAME cryptomgr — first-in-program composite-object wiring.

## Object-verified composition resolutions
- cryptomgr_param layout algebra fully closed: tb[34]@0, type@0x110,
  attrs[32]×0x84@0x11c, template@0x119c, larval@0x1220, otype@0x1228,
  sizeof 0x1230 — alloc immediate object-verified in both pristine and
  helper (movl $0x1230, cache chain kmalloc_caches+0x64, GFP 0xdc0 —
  instruction-identical).
- crypto_test_param sizeof 0x104 (align-4 no trailing pad — object
  corrected the initial 0x108 transcription).
- crypto_larval: alg 0x188, adult@0x188, completion@0x190 — probe
  arithmetic instruction-identical (movq 0x1220/cltq/movq 0x188/
  orb $0x20 at +0x20/leaq 0x190).
- tmpl->create at tmpl+0x48 — instruction-identical indirect call after
  fixing the Option-null-check divergence (upstream dereferences
  unconditionally; the Option field is ABI-identical, transmuted).
- signal_pending bit composition present: TIF bit tests testb $4/$2,
  PF_NO_NOTIFY bit-23 mask at task+0x2c — semantically exact, minor
  width variance vs pristine testq/btl (documented LLVM selection).
- parser: ctype table alnum mask, packed rtattr write movl $0x10084 at
  -0x4(%rdi) instruction-identical; wrapping arithmetic in recursion/
  index/pointer-difference (C semantics — three panic-overflow fixes).
- crypto_alg_put outlined locally — matches pristine structure.
- notifier_block 24 bytes; exit is call+testl+BUG_ON-ud2 (not tail-call).
- initcall emission banked PROGBITS/align-1 form (batch 0228 check class).
- modinfo: cryptomgr.file/license/description — composite modname.

## Object verification results
- undefineds IDENTICAL modulo shim (18 externs); zero panic machinery
- probe composition near instruction-identical including all offsets
