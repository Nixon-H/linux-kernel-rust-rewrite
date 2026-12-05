# Adversarial audit — `lib/crypto/hash_info.c` → Rust

**Scope / method:** Static comparison only of the C and Rust snippets supplied in the prompt. No compilation, `nm`/`readelf`, header inspection, macro expansion, or KUnit run was performed in this audit; KUnit was ignored per instruction. Header files (`uapi/linux/hash_info.h`, digest-size headers) and the definition of `kernel::export_c_symbol_gpl!` were **not** supplied, so items depending on them are marked uncertain below, not claimed as validated.

## Verdict

- **BLOCKER:** none found in the supplied snippets.
- **MAJOR:** none found in the supplied snippets.
- **MINOR (concrete, on supplied evidence):** none found in the supplied snippets.

Residual risks that could not be closed on the supplied evidence are listed after the evidence summary. They are not reported as concrete defects.

## Evidence summary

### 1. Names, order, and digest sizes — all 23 entries match

C uses designated initializers in `hash_algo_name[HASH_ALGO__LAST]` and `hash_digest_size[HASH_ALGO__LAST]`; Rust uses positional arrays of length `HASH_ALGO__LAST = 23` and its own `HASH_ALGO_*` constants `0..22` in the same sequence. Manual cross-check:

| Idx | C: name (digest macro) | Rust: name (digest const = value) | Match |
|---|---|---|---|
| 0 | MD4 `"md4"` (`MD5_DIGEST_SIZE`) | `"md4"` (`MD5_DIGEST_SIZE=16`) | yes |
| 1 | MD5 `"md5"` (`MD5_DIGEST_SIZE`) | `"md5"` (`16`) | yes |
| 2 | SHA1 `"sha1"` (`SHA1_DIGEST_SIZE`) | `"sha1"` (`20`) | yes |
| 3 | RIPE_MD_160 `"rmd160"` (`RMD160_DIGEST_SIZE`) | `"rmd160"` (`20`) | yes |
| 4 | SHA256 `"sha256"` (`SHA256_DIGEST_SIZE`) | `"sha256"` (`32`) | yes |
| 5 | SHA384 `"sha384"` (`SHA384_DIGEST_SIZE`) | `"sha384"` (`48`) | yes |
| 6 | SHA512 `"sha512"` (`SHA512_DIGEST_SIZE`) | `"sha512"` (`64`) | yes |
| 7 | SHA224 `"sha224"` (`SHA224_DIGEST_SIZE`) | `"sha224"` (`28`) | yes |
| 8 | RIPE_MD_128 `"rmd128"` (`RMD128_DIGEST_SIZE`) | `"rmd128"` (`16`) | yes |
| 9 | RIPE_MD_256 `"rmd256"` (`RMD256_DIGEST_SIZE`) | `"rmd256"` (`32`) | yes |
| 10 | RIPE_MD_320 `"rmd320"` (`RMD320_DIGEST_SIZE`) | `"rmd320"` (`40`) | yes |
| 11 | WP_256 `"wp256"` (`WP256_DIGEST_SIZE`) | `"wp256"` (`32`) | yes |
| 12 | WP_384 `"wp384"` (`WP384_DIGEST_SIZE`) | `"wp384"` (`48`) | yes |
| 13 | WP_512 `"wp512"` (`WP512_DIGEST_SIZE`) | `"wp512"` (`64`) | yes |
| 14 | TGR_128 `"tgr128"` (`TGR128_DIGEST_SIZE`) | `"tgr128"` (`16`) | yes |
| 15 | TGR_160 `"tgr160"` (`TGR160_DIGEST_SIZE`) | `"tgr160"` (`20`) | yes |
| 16 | TGR_192 `"tgr192"` (`TGR192_DIGEST_SIZE`) | `"tgr192"` (`24`) | yes |
| 17 | SM3_256 `"sm3"` (`SM3256_DIGEST_SIZE`) | `"sm3"` (`32`) | yes |
| 18 | STREEBOG_256 `"streebog256"` (`STREEBOG256_DIGEST_SIZE`) | `"streebog256"` (`32`) | yes |
| 19 | STREEBOG_512 `"streebog512"` (`STREEBOG512_DIGEST_SIZE`) | `"streebog512"` (`64`) | yes |
| 20 | SHA3_256 `"sha3-256"` (`SHA3_256_DIGEST_SIZE`) | `"sha3-256"` (`32`) | yes |
| 21 | SHA3_384 `"sha3-384"` (`SHA3_384_DIGEST_SIZE`) | `"sha3-384"` (`48`) | yes |
| 22 | SHA3_512 `"sha3-512"` (`SHA3_512_DIGEST_SIZE`) | `"sha3-512"` (`64`) | yes |

Notes: the MD4→`MD5_DIGEST_SIZE` trap in C is correctly replicated in Rust; spellings including `rmd160`, `sm3` (not `sm3-256`), `streebog256/512`, and hyphenated `sha3-*` match exactly. No missing entries and no NULL/0 holes in either version, on the supplied text.

### 2. Exported array ABI

- **`hash_algo_name`:** C type is `const char *const [23]` — an array of pointers to NUL-terminated `const char`, with const-qualified elements. Rust exports `#[no_mangle] pub static hash_algo_name: HashAlgoNameTable`, where `HashAlgoNameTable` is `#[repr(transparent)]` over `[*const c_char; 23]`, initialized with `c"...".as_ptr()` for each literal. `repr(transparent)` over a single array field gives the field's layout: sequential pointers, no padding/header, size `23 × sizeof(ptr)` (184 bytes/align 8 on 64-bit, 92/4 on 32-bit), matching the C array on the same platform. C `const` on the pointee/elements is a compile-time constraint with no ELF representation; Rust `*const c_char` has identical pointer representation, and an immutable Rust `static` matches the intended read-only use. The wrapper type name does not appear in the C ABI; the symbol address is the address of entry 0, so C indexing `hash_algo_name[i]` computes the same address.
- **`hash_digest_size`:** C type is `const int [23]`; Rust type is `[c_int; 23]` directly (no wrapper). `c_int` is the C `int` type (32-bit on Linux targets), giving 92 bytes/align 4 with no padding, matching C.

No ABI mismatch is evident from the types as written. Actual section placement, relocations, and ELF symbol size/type were not inspected (see residual risks).

### 3. GPL export flavour

C: `EXPORT_SYMBOL_GPL(hash_algo_name)` and `EXPORT_SYMBOL_GPL(hash_digest_size)`. Rust: `kernel::export_c_symbol_gpl!(hash_algo_name)` and `kernel::export_c_symbol_gpl!(hash_digest_size)` — by macro name, the GPL flavour is requested for both symbols, matching C. The macro definition was not supplied, so its expansion (ksymtab section, retention, CRC handling) is **unverified** in this audit.

### 4. `Sync` soundness

`HashAlgoNameTable` contains only raw pointers (`[*const c_char; 23]`), has no interior mutability, and the exported instance is an immutable `static` whose entries point to `'static` C string literals that are never mutated through the table. Sharing `&HashAlgoNameTable` across threads in safe Rust permits only copying/comparing the pointer values; dereferencing a raw pointer requires `unsafe`, whose caller bears the pointee-validity obligation. Concurrent C readers likewise only read the pointers and the immutable literals. On that basis the manual `unsafe impl Sync` is sound for the exported static, and a Rust `static` requires `Sync`. Scope caveat is listed as a residual risk below.

## Residual risks (unverified on supplied evidence — not concrete defects)

1. **Header values not supplied.** Numeric `HASH_ALGO_*` values, `HASH_ALGO__LAST == 23`, and each `*_DIGEST_SIZE` macro value come from Rust's hardcoded constants/comments, not from an inspected header in this audit. The Rust positional arrays rely on header order equalling the C file's initializer order; a header/order change would silently desynchronize the hardcoded copies. No compile-time tie to the C headers is present in the snippet.
2. **`export_c_symbol_gpl!` expansion unverified.** Macro source was not supplied: `__ksymtab_gpl` placement, `#[used]` retention under LTO/dead-code elimination, symbol naming, and `CONFIG_MODVERSIONS` CRC (`__kcrctab`) behaviour for Rust-exported symbols could not be checked.
3. **Object-level ABI unverified.** No object was inspected: `#[no_mangle]` symbol emission for the statics, ELF `STT_OBJECT` size, section choice (`.rodata` vs `.data.rel.ro`), and pointer relocations for the string-literal table remain unconfirmed.
4. **Toolchain const-evaluation unverified.** `c"...".as_ptr()` inside a `static` initializer requires const-stable C-string literal support in the kernel's Rust version; the toolchain version was not supplied.
5. **Lint/build-configuration risk (observable, impact uncertain).** In the production snippet, the private `HASH_ALGO_MD4..HASH_ALGO_SHA3_512` constants (`0..22`) are never referenced (only `HASH_ALGO__LAST` is used), and the exported statics use snake_case names (`hash_algo_name`, `hash_digest_size`). These are observable dead-code / `non_upper_case_globals` warning triggers; whether they are warnings only or build errors depends on the unverified crate lint/`WERROR` configuration and on any test-only use (KUnit ignored per instruction). Not classified as a concrete defect on the available evidence.
6. **`Sync` impl scope.** The impl applies to every `HashAlgoNameTable` instance, while the comment's justification ("entries point to `'static` literals; table never mutated") strictly proves only the exported static. This is not unsound for safe code (raw-pointer dereference is `unsafe`), but future `unsafe` code must not treat `Sync` alone as proof of pointee validity/immutability for arbitrary constructed instances.
7. **Platform variance uninspected.** Pointer/`c_int` sizes and `c_char` signedness scale identically on the C and Rust sides per platform, but no 32-bit or non-x86 object was inspected.
8. **C-side const violation parity.** A buggy C module casting away `const` and writing the table would fault/corrupt in both versions; exact behaviour depends on the unverified section placement in item 3.