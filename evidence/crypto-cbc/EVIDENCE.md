# crypto/cbc.c — batch 0228 evidence

## Scope
crypto/cbc.c (187 lines): CBC mode template — xor-chain walking loops
(segment/in-place encrypt+decrypt) + shared-simple lskcipher
instantiation. Template-registered module (no exports).

## Object-verified composition resolutions
- crypto_lskcipher_encrypt/decrypt are EXTERN calls in this config —
  not the indirect-call inlines — object ground truth.
- crypto_xor with dynamic bsize externs to __crypto_xor.
- blocksize composition: ctx ptr at tfm+0x20, cipher crt_alg at +0x18,
  cra_blocksize at alg+0x24 — emitted identically.
- is_power_of_2 upstream exact form n-1 < (n^(n-1)) reproduces the
  pristine leaq/xorq/cmpq/jae sequence exactly.
- create: blocksize read inst+0x6c, statesize inst+0x40, EINVAL
  immediate 0xffffffea, encrypt/decrypt stores inst+0x10/+0x18, free
  indirect call at inst+0 — near instruction-identical to pristine.
- FINAL flag testb $0x2 cmov-chain composition; wrapping loop arithmetic.
- reverse-walk decrypt_inplace with last_iv[16] stack snapshot.
- template 208 bytes; exit tail-call composition identical.
- no import_ns modinfo (externs not namespace-imported) — 5 entries.
- CRYPTO_LSKCIPHER_FLAG_FINAL correct value 0x2 — collision with ecb's
  inherited dead wrong-value definition logged as SYS-ECB-FINAL-CONST
  (cosmetic; ecb object unaffected).

## Object verification results
- undefineds IDENTICAL (empty diff, no shim — pure extern consumption)
- 5 functions both objects; zero panic machinery
- create composition near instruction-identical including all offsets

## Stage-3 failure analysis — initcall emission corruption (RESOLVED)

First boot PANICKED: divide error executing the .initcall6.init table —
zero entry at exact level-6 start (__initcall6_start). Root cause: my
initial global_asm used `.section .initcall6.init,"a",@init_array` with
`.align 8` — deviating from the banked decompress/ecb form
(`.section ".initcall6.init", "a"` bare). The @init_array type +
alignment-8 input section corrupted the linker merge: padding at the
level start decoded as initcall entries, execution wandered into the
table bytes (RIP inside table, f7 byte decoded as div).

Fix: exact banked emission — section became PROGBITS/align-1 matching
ecb. vmlinux-level verification pre-boot: first entry nonzero, zero
zero-entries across level 6, both ecb/cbc entries resolving correctly.

**New object-verification check class banked**: initcall sections must
be PROGBITS/align-1 — INIT_ARRAY type or alignment>1 is a reject
criterion pre-boot. Object-level inspection alone was insufficient; the
corruption only manifests at link-merge — section TYPE/ALIGNMENT of the
object is the verifiable proxy.
