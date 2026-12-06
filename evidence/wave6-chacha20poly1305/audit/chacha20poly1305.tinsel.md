Verify-only review. I did not build this code and did not run KUnit.
The KUnit pass for RFC 8439 2.8.2, non-sg round-trip, non-sg
tamper, and XChaCha round-trip is user-reported, not independently
verified here.  Those tests, as listed, do not exercise the sg
paths, a C caller, tag-split sg cases, or zeroization.
Headers/bindings were not supplied; conclusions depending on them
are marked uncertain below.  No rewrite is provided.

## Concrete defects

### D1. `xchacha20poly1305_decrypt` never zeroizes `chacha_state`

`__chacha20poly1305_decrypt` in the Rust port zeroizes only `b`:

```rust
memzero_explicit_bytes((&mut b as *mut DecBlock).cast::<u8>(), size_of_val(&b));
ret == 0
```

It does not call `chacha_zeroize_state`.  The non-XChaCha public
wrapper compensates:

```rust
ret = __chacha20poly1305_decrypt(...);
chacha_zeroize_state(&mut chacha_state);
```

`xchacha20poly1305_decrypt` does not:

```rust
xchacha_init(&mut chacha_state, key, nonce);
__chacha20poly1305_decrypt(dst, src, src_len, ad, ad_len, &mut chacha_state)
```

Hence on success, on tag mismatch, and on the early
`src_len < 16` return, the HChaCha-derived subkey state remains
in the stack `ChachaState` at return.  This is asymmetric with
`__chacha20poly1305_encrypt`, which does zeroize the state, and
with Rust `chacha20poly1305_decrypt`.  Exact C placement of the
zeroization — in `__decrypt` or in the public XChaCha wrapper —
is uncertain from the supplied material, but end-to-end C
behaviour is that the state is cleared before return; the Rust
XChaCha decrypt path does not clear it on any path.

### D2. Exported ABI: `usize` lengths do not match C `unsigned int`

All six exports declare, in Rust, `src_len: usize, ad_len: usize`.
The C header `crypto/chacha20poly1305.h` declares
`unsigned int src_len, unsigned int ad_len` for all six.
`unsigned int` is 32-bit; `usize` is 64-bit on 64-bit platforms.

Consequences, not detectable by Rust-to-Rust KUnit calls:

* C callers pass 32-bit lengths; Rust callees read 64-bit.
  Upper bits are unspecified on some ABIs, e.g. AAPCS64.
* Rust code uses the full `usize` for `dst.add(src_len)`,
  `src.add(dst_len)`, `(ad_len as u64).to_le()` /
  `(src_len as u64).to_le()` lens, padding masks, and the sg
  `INT_MAX` check, but truncates with `as c_uint` for
  `chacha20_crypt` and `poly1305_update`.  A length
  `> UINT_MAX`, or garbage upper bits, therefore gives
  inconsistent encryption/MAC length, lens, and tag pointer.
* The sg `src_len > INT_MAX` check mitigates sg `src_len`
  only; it does not fix `ad_len` or the non-sg lengths.

On x86-64 System V, zero-extension by the caller may mask this
in practice.  That does not make the types match.

### D3. Minor fidelity deviation: `WARN_ON` omitted

`WARN_ON(src_len > INT_MAX)` in sg crypt,
`WARN_ON(src_len < POLY1305_DIGEST_SIZE)` in `__decrypt` and in
`chacha20poly1305_decrypt_sg_inplace`, are preserved as
early-return branches returning `false`, as the comments state,
but the warning itself is not emitted.  Return values match C;
diagnostics do not.  No effect on valid inputs.

## Checks with no concrete defect found

### RFC 8439 counter/nonce construction — none

* Constants `expand 32-byte k` correct; key loaded LE32;
  IV words LE32.
* ChaCha20-Poly1305: `iv = 0u64.to_le() || nonce.to_le()`,
  i.e. counter word 0, nonce words `0, nonce_lo, nonce_hi`.
  Block 0 at counter 0 generates the Poly1305 key; data starts
  at counter 1.  Correct.
* XChaCha: `iv[8..16] = nonce[16..24]`, first HChaCha with
  `nonce[0..16]`, second init with counter 0 and
  `0 || nonce[16..24]`.  Correct.
* `hchacha_block(...,20)`, `chacha20_crypt(...,20)` correct.

### Poly1305 328-byte context — none proven, with uncertainty

Rust layout: `buf[16] @0, buflen @16, s[4] @20, state @40`,
`state.h @0` size 24, `state.key @24`, total asserted 328.
Offsets match the recalled C `poly1305_desc_ctx` /
`poly1305_state` for `RSIZE==11`.  `precomputed_s` is modelled
as 24 bytes rather than C `s[4]`/16 bytes, but its offset, 24
in the core, is unchanged and it lies inside the opaque union.

The Rust `const _: () = assert!(size_of::<Poly1305DescCtx>() == 328)`
proves only the Rust size, not C compatibility.  If C
`opaque_r` is `u32[11*5]`, C size is 288 and Rust over-allocates
by 40 bytes, which is safe for the C `poly1305_*` functions
given matching field offsets.  If C opaque is an array of
11 key-sized objects, 328 matches.  No under-allocation is
proven for the stated `RSIZE==11` case, and the user-reported
RFC vector exercises `poly1305_init/update/final` in their
build.  Hard-coding `RSIZE==11` with no cfg/static assert
against the actual C bindings size is fragile if an arch
config needs more; header not supplied, so this is uncertainty,
not a proven overflow.

### Padding / length encoding — none

* AD padded to 16 with zero `PAD0` iff `ad_len & 0xf`;
  ciphertext padded iff data length `& 0xf`.
* Lens are LE64 `ad_len || data_len`, in that order, 16 bytes:
  encrypt `src_len`, decrypt `dst_len = src_len-16`, sg data
  length.  Correct RFC 8439 construction.
* `PAD0` is 64 read-only zero bytes; maximum reads are
  32-byte block0, 15-byte pads, and 64-byte sg stream block.
  No over-read of `PAD0` in Rust.

### Decrypt tag compare / no-plaintext-on-failure — none for non-sg

`__decrypt` computes Poly1305 over ciphertext, compares with
`crypto_memneq(mac, src+dst_len, 16)`, and only then calls
`chacha20_crypt(dst, src, dst_len)`.  On mismatch `dst` is not
written by this function.  Early `src_len < 16` return prevents
underflow.  Functional compare is correct: OR-accumulation over
all 16 bytes, zero iff equal.

Timing guarantee is not proven: `black_box(diff)` after the loop
discourages, but does not formally prove, no early-exit
optimisation.  Marked uncertain, not a functional defect.

Sg in-place decrypt necessarily decrypts in place before final
tag verification, as in C; on failure the buffer contains
unauthenticated plaintext and the caller must discard it on
`false`.  Rust matches C here.

### `sg_miter` in-place partial-block handling — none by inspection

Traced against C: decrypt Poly1305 before xor, encrypt after;
`partial` consumption from `b.chacha_stream[partial..]`,
`partial = (partial+l) & 63`; direct crypt iff
`length >= 64 || length == sl` with masking to a 64-byte
multiple iff `length < sl`; otherwise generate a full block
from `PAD0`, xor the `<64` remainder, set `partial = length`;
`sl -= miter.length` full segment, giving negative overshoot
when the last segment contains the tag.  The
`length == sl` test after partial consumption, inherited from
C, falls through to the buffering path in some final-segment
cases; counter sequence remains correct.  Empty data, exact
block boundaries, mid-block segment splits, and final partial
blocks trace correctly.

Runtime sg correctness is not evidenced by the listed KUnit
tests.  Compile/runtime also depends on supplied-tree bindings
types for `sg_mapping_iter.length/addr`, `sg_miter_next`
return, and `SG_MITER_*`, not supplied here: uncertain.

### `sg_copy_buffer` final-tag path — none by inspection, conditional on bindings semantics

Likely path `sl <= -16`: tag pointer
`miter.addr + miter.length + sl`, final written/read before
`sg_miter_stop`.  Unlikely path `sl > -16`: final to
`b.mac[1]`, `sg_copy_buffer(src, sg_nents(src),
b.mac[encrypt ? 1 : 0], 16, src_len, !encrypt)`, after
`sg_miter_stop`; encrypt copies computed tag to sg, decrypt
copies sg tag to `mac[0]` and compares `mac[0]` vs `mac[1]`.
Rust matches this, including `size_of_val(&b.mac[1]) == 16`
and `encrypt == 0` for `to_buffer`, assuming bindings
`sg_copy_buffer` has C semantics `to_buffer = sg -> buf`.
Tag contiguous, tag split across segments, extra trailing sg
space, and zero-length data trace correctly under the caller
contract that sg covers data+tag.

### Zeroization — none except D1

Correct in Rust: `__encrypt` zeroizes state and `b`;
non-sg public encrypt zeroizes `k,iv`; non-sg public decrypt
zeroizes state, `k,iv` even on early `__decrypt` return;
`xchacha_init` zeroizes its `k,iv`; sg crypt zeroizes state
and whole 64-byte `b` including `kiv`, stream, macs, lens;
sg early returns occur before secret load.  `memzero_explicit`
uses volatile byte writes plus a compiler fence.

`poly1305_state` is not zeroized in Rust or, to my recollection,
in C; key material remains there as in C.  Inherited residual,
not a port divergence.  Union field address-of/punning mirrors
C; strict Rust union-read UB model is uncertain, but values are
accessed via raw pointers/C functions in the main paths.

### Six non-GPL exports — names present, except D2

All six symbols are present with `#[no_mangle]` and
`kernel::export_c_symbol!`: `chacha20poly1305_encrypt`,
`xchacha20poly1305_encrypt`, `chacha20poly1305_decrypt`,
`xchacha20poly1305_decrypt`,
`chacha20poly1305_encrypt_sg_inplace`,
`chacha20poly1305_decrypt_sg_inplace`.  No `module!`.
Assuming `export_c_symbol!` is the non-GPL variant, as opposed
to the GPL variant, this matches C `EXPORT_SYMBOL`.
Pointer, `u64` nonce, and `bool` return types match C;
length types do not — see D2.

### Pointer/length validity — none except D2/D3

Under the C caller contract — valid key/nonce/AD/data buffers,
dst space for data+16, sg covering data+tag, decrypt
`src_len >= 16` — pointer arithmetic for tag locations,
partial-stream offsets, `src.add(dst_len)`, and
`dst.add(src_len)` is in-bounds.  Zero-length AD/data handling
matches C calls to `poly1305_update`/`chacha20_crypt` with
length 0.  No other concrete invalid pointer/length defect
found by inspection.

## Verdict

Functionally faithful by inspection for the tested non-sg
RFC 8439 paths, and sg logic matches C by inspection.
Concrete defects: D1 XChaCha-decrypt state zeroization missing,
D2 exported length ABI mismatch with truncation consequences,
and minor D3 `WARN_ON` omission.  No other concrete defects
proven from the supplied snippet; sg runtime, Poly1305 RSIZE
header size, and bindings types remain unverified here.