## Scope

Audited `kernel-rust/lib/crypto/des.c.rs` against upstream `lib/crypto/des.c` (Linux 7.3.7) and the inlined `des3_ede_verify_key` semantics from `include/crypto/internal/des.h`. Object compilation was reported as succeeding; full kernel linking/runtime were not performed and are not claimed.

No concrete semantic defects found.

## Focused checks (no defect found)

- **PC1/RS/PC2/S1-S8 transcription and indexing (NON-ISSUE):** Table lengths and structure match (PC1/RS 256, PC2 1024 with the 512-entry second set, S1-S8 64). Spot-checked boundaries and representative entries match upstream values. `DES_PC2` indexing matches upstream `T1..T4` (`pt + 2*x + {0,1,2,3}` with `pt` base 0 then +512). `rs()` is a zero-extended byte lookup identical to C table indexing.
  - *Uncertainty (clearly marked):* I did not perform an automated byte-for-byte diff of every table entry in this review context; spot/structural checks and successful object compilation do not prove table contents.

- **`des_ekey`/`dkey` ordering (NON-ISSUE):** Initial key-byte extraction, masks/shifts (`0x0e<<4 | 0x1e` first half; `0xe0>>4 | 0xf0` second half) and `pc1[d]`/`pc1[d+1]` indexing match. Round-key write directions match (`ekey` writes `15..0`, `dkey` writes `0..15`). Irregular `rs` updates match the upstream pattern (including the single-`c`/single-`b`/`b,a` cases and the no-update final entry) in both halves of both functions. Fixup loop matches exactly (`d=0..15`, `c=a^b; c&=0xffff0000; a^=c; b^=c; ROL(b,18)`, store back).

- **Weak/semi-weak detection (NON-ISSUE):** `w` is accumulated as `(a^c)|(b^d)|(rs(a)^c)|(b^rs(d))` after each half and returned as zero/nonzero. `des_expand_key` returns `0` on nonzero `w` and `-ENOKEY` on zero `w`, matching `des_ekey(...) ? 0 : -ENOKEY`.

- **`des3_ede_verify_key` semantics / FIPS polarity / zeroization / err propagation (NON-ISSUE):** Initial `ret` is `fips_enabled ? -EINVAL : -ENOKEY` (with errno constants negated once). Key bytes are copied as 24 bytes into a `u32[6]` native-word view and compared with the same equality expressions. `k1==k2 || k2==k3` is bad when `fips_enabled || check_weak`; `k1==k3` is bad only when `fips_enabled`; both `goto bad` paths share the same tail. `ret` becomes `0` only on the non-bad path. `memzero_explicit` equivalent (volatile byte writes + compiler fence) runs on all paths. `des3_ede_expand_key` passes `check_weak=true`, rejects wrong length with `-EINVAL`, propagates `-EINVAL` immediately (`err != 0 && err != ENOKEY`), but expands the three subkeys and returns `err` when `err == -ENOKEY`, matching upstream.

- **Double negation of errno (NON-ISSUE):** `EINVAL`/`ENOKEY` are stored as already-negative `c_int` values (`-(bindings::... as c_int)`) and returned as-is; no second negation.

- **Pointer arithmetic / ordering / endianness / unaligned I/O (NON-ISSUE):** `round()` reads `K[0],K[1]` then advances by `d` (`+2`/`-2`) before use, matching macro order. Decrypt starts at `expkey + DES_EXPKEY_WORDS - 2` / `+ DES3_EDE_EXPKEY_WORDS - 2` and retreats. The post-final-step pre-array pointer advance is never dereferenced; Rust uses `wrapping_offset`, which is semantically equivalent and avoids C pointer-formation UB. `get_unaligned_le32`/`put_unaligned_le32` use byte copies with `from_le_bytes`/`to_le_bytes`, matching unaligned LE access. `src`/`dst` aliasing remains safe because reads complete before writes.

- **Exports / ABI / omissions (NON-ISSUE):** All six upstream `EXPORT_SYMBOL_GPL` symbols are present with `export_c_symbol_gpl!` and matching C signatures/`repr(C)` layouts. No upstream des.c function is omitted. The only additions are a no-op Rust module init/metadata shell and KUnit tests, which do not alter the exported crypto semantics.

## Residual uncertainty

- Table contents were not machine-diffed byte-for-byte here (see note above).
- Runtime behavior under the target kernel's actual FIPS binding/macro plumbing is not claimed beyond the stated successful object compilation; the code's control flow matches the upstream FIPS polarity.