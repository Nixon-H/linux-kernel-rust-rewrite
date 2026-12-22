## Audit scope

Compared `kernel-rust/lib/crypto/des.c.rs` against upstream `lib/crypto/des.c` (Linux 7.3.7) and the referenced `include/crypto/internal/des.h` inline `des3_ede_verify_key` semantics. Focus areas checked: IP/FP, ROUND ordering/cursor advance, encrypt/decrypt/3DES direction, wrapping cursor arithmetic, unaligned LE I/O and aliasing, ABI/layout/exports, errno handling, key expansion/weak-key logic, FIPS/weak-key 3DES behavior, omitted/invented semantics, and unsafe contracts. No rewrite performed. Object compilation was reported successful; full kernel linking/runtime were not verified and are not claimed.

## Concrete defects

No concrete semantic/ABI defect found.

## Evidence-checked non-defect points

- **Errno sign/double-negation:** `EINVAL`/`ENOKEY` are negated once at definition (`-(bindings::... as c_int)`) and returned as-is; no second negation at return sites. Matches upstream `-EINVAL` / `-ENOKEY` returns.
- **IP/FP:** Step order, masks, rotate directions/amounts, and argument ordering match upstream macros (`ip(&mut l,&mut r)`, `fp(&mut r,&mut l)` for encrypt/decrypt finalization).
- **ROUND:** Reads `K[0]`/`K[1]` before cursor advancement, advances by `d` (`+2` forward, `-2` backward) immediately after reads, applies `R` XOR/masks/`ROR(A,4)`, and S-box lookup order `S8,S6,S7,S5,S4,S2,S3,S1` matches upstream exactly. Cursor advancement uses `wrapping_offset`, preserving the intended C pointer-step behavior including the final post-sequence out-of-range-but-not-dereferenced position.
- **Encrypt/decrypt direction:** DES encrypt starts at `expkey[0]` forward; DES decrypt starts at `expkey[DES_EXPKEY_WORDS-2]` backward. 3DES encrypt marches forward over all 96 words with middle third swapped `(R,L),(L,R)`; 3DES decrypt marches backward from `+DES3_EDE_EXPKEY_WORDS-2` with the same middle swap pattern. Matches upstream.
- **Key expansion:** `des_ekey`/`dkey` reproduce PC1/PC2/RS indexing, schedule write order (encryption reversed, decryption forward), second-half `pt += 512`, fixup loop (`ROL(b,18)` equivalent `rotate_left(18)`), and weak-key accumulation/zero-nonzero meaning. `des_expand_key` returns `0` or `-ENOKEY` as upstream.
- **3DES verify/expand:** `des3_ede_verify_key` transcribes the header logic: initial `fips ? -EINVAL : -ENOKEY`, reject `k1==k2 || k2==k3` when `fips_enabled() || check_weak`, reject `k1==k3` only when FIPS, clear to `0` only on non-bad path, and always `memzero_explicit`-equivalent zeroization of the 24-byte key copy. `des3_ede_expand_key` checks length, calls verify with `check_weak == true`, propagates non-`-ENOKEY` errors before expansion, then expands `ekey/dkey/ekey` and returns `err`.
- **Unaligned LE I/O and aliasing:** Input is read as two unaligned LE `u32`s before any output write; output is written as unaligned LE `u32`s. Same in-place aliasing contract as upstream.
- **ABI/layout/exports:** Exported symbol names/signatures match the six upstream GPL exports. `des_ctx`/`des3_ede_ctx` are `#[repr(C)]` with expected `[u32; 32]` / `[u32; 96]` layouts and compile-time size assertions.
- **Module metadata:** `MODULE_DESCRIPTION`/`MODULE_LICENSE("GPL")` semantics are present. No upstream des.c behavior was replaced by a new crypto path; the Rust module shell/init is structural.

## Clearly marked uncertainty

- **MINOR (uncertainty):** Lookup tables (`PC1`, `RS`, `PC2`, `S1`-`S8`) were spot-checked for structure/boundaries and visually match the upstream constants, but I did not run an independent mechanical byte-for-byte diff of every entry in this audit.
- **MINOR (uncertainty):** `fips_enabled()` depends on the expected `bindings::crypto_fips_enabled()` helper contract described in-file. Object compilation succeeded, but helper/runtime linkage and FIPS-mode runtime behavior were not exercised here.