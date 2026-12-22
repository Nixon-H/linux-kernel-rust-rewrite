## Findings (adversarial, no rewrite)

### BLOCKER — Inverted errno sign makes every `-EINVAL` path return `+EINVAL` (and breaks error propagation)
- **Upstream:** `lib/asn1_encoder.c` uses `ERR_PTR(-EINVAL)` throughout (`asn1_encode_integer` on negative/short buffer; `asn1_encode_oid` on bad oid_len/short buffer/helper failure; `asn1_encode_tag`/`asn1_encode_octet_string`/`asn1_encode_sequence`/`asn1_encode_boolean` on errors) and helper returns `-EINVAL` (`asn1_encode_oid_digit`: `return -EINVAL;` / `ret = -EINVAL;`; `asn1_encode_length`: `return -EINVAL;`).
- **Draft:** `const EINVAL: c_int = -(bindings::EINVAL as c_int);` then uses `err_ptr(-EINVAL)` and `return -EINVAL;` everywhere (`asn1_encode_integer`, `asn1_encode_oid_digit`, `asn1_encode_oid`, `asn1_encode_length`, `asn1_encode_tag`, `asn1_encode_octet_string`, `asn1_encode_sequence`, `asn1_encode_boolean`).
- **Why broken:** if `bindings::EINVAL` is 22, draft `EINVAL` is -22 and `-EINVAL`/`err_ptr(-EINVAL)` produce +22. Callers receive `ERR_PTR(22)` (not an error errno) and helper callers miss failures: `asn1_encode_oid_digit` returns +22 but `asn1_encode_oid` checks `if ret < 0`; `asn1_encode_tag` checks `if ret < 0`; `asn1_encode_octet_string`/`asn1_encode_sequence` check `if ret != 0` but would pass `err_ptr(+22)`.
- **Corrected semantic required:** preserve C polarity exactly. Define/use a positive `EINVAL` value (`bindings::EINVAL as c_int`) and return `err_ptr(-EINVAL)` / `-EINVAL` as in C; alternatively keep the negative constant but pass/return it without negating again. All `IS_ERR`/`ret < 0`/`ret != 0` paths must observe `-EINVAL`.

### BLOCKER — `asn1_encode_octet_string` truncates `u32` length to `c_int`, changing comparison/encoding for large lengths
- **Upstream:** `lib/asn1_encoder.c:asn1_encode_octet_string` takes `u32 len`; compares `if (data_len < len) return ERR_PTR(-EINVAL);` (C usual-arithmetic conversion makes this an unsigned-safe comparison for 32-bit `int`) and passes `len` to `asn1_encode_length(..., int len)`.
- **Draft:** `asn1_encode_octet_string` takes `len: u32` but does `ret = asn1_encode_length(&mut data, &mut data_len, len as c_int);` and `if data_len < len as c_int { return err_ptr(-EINVAL); }`.
- **Why broken:** for `len > i32::MAX` (e.g. `0x8000_0000`), `len as c_int` becomes negative. The draft then encodes a negative length as a zero-length tag (`asn1_encode_length`'s `len < 0` branch) and the signed bounds check passes (`data_len < negative` is false), leading to `copy_nonoverlapping(string, data, len as usize)` past the buffer. Upstream rejects the same case (`data_len < len` unsigned compare).
- **Corrected semantic required:** do not narrow `u32` to `c_int` before bounds checking. Compare using an unsigned/widened length (`data_len < 0 || (data_len as u32) < len` or equivalent) and pass a length value to `asn1_encode_length` only with the same domain/overflow behavior as C. If C's `int` parameter is retained, reject values not representable as non-negative `c_int` before calling.

### MAJOR — Pointer arithmetic / `offset_from` occurs before `IS_ERR(data)` (UB on ERR_PTR inputs)
- **Upstream:** `asn1_encode_integer` computes `int data_len = end_data - data; unsigned char *d = &data[2];` before `if (IS_ERR(data)) return data;`. Same ordering exists in `asn1_encode_oid` (`end_data - data`, `data + 2` before `IS_ERR`), `asn1_encode_tag`/`asn1_encode_octet_string`/`asn1_encode_sequence`/`asn1_encode_boolean` (`end_data - data` before `IS_ERR`).
- **Draft:** mirrors this with Rust raw-pointer ops: `end_data.offset_from(data as *const c_uchar)` and `data.add(2)`/`data.sub(2)` are evaluated before `is_err(data)`.
- **Why broken:** `offset_from` requires both pointers to be derived from the same allocated object (or one-past). An `ERR_PTR` value is not such a pointer; evaluating `offset_from` is Rust UB. `add`/`sub` on an invalid pointer is also UB. Upstream C pointer subtraction is likewise only defined for same-object pointers, but the Rust migration makes this a concrete UB site in generated code.
- **Corrected semantic required:** preserve the C observable contract (`IS_ERR` inputs returned unchanged) without performing invalid pointer arithmetic on them. Check `is_err(data)` (and any needed null/validity preconditions) before `offset_from`/`add`/`sub`; only compute `data_len`/`d` for non-error pointers.

### MAJOR — Rust debug overflow/panic behavior changes C unsigned/wrapping semantics
- **Upstream locations:**
  - `asn1_encode_oid`: `*d++ = oid[0] * 40 + oid[1];` (u32 arithmetic, stored truncated to byte).
  - `asn1_encode_integer`: `data[1] = d - data - 2;` (result converted to `unsigned char`).
  - `asn1_encode_oid`: `data[1] = d - data - 2;`.
  - `asn1_encode_oid_digit`: `oid = oid - (byte << start);` (unsigned arithmetic).
- **Draft locations:**
  - `asn1_encode_oid`: `*d = (*oid.add(0) * 40 + *oid.add(1)) as c_uchar;` (`u32` mul/add panics on overflow in debug Rust).
  - `asn1_encode_integer` / `asn1_encode_oid`: `*data.add(1) = d.offset_from(data) as c_uchar - 2;` (`u8` subtraction panics on underflow in debug Rust, e.g. if offset low byte is 0/1 after truncation).
  - `asn1_encode_oid_digit`: `oid = oid - ((byte as u32) << start);` (`u32` subtraction panics on underflow in debug Rust).
- **Why broken:** C permits the unsigned arithmetic/wrapping/truncation behavior here; the draft introduces kernel panic risk under Rust overflow checks for inputs/lengths that C would process (or at least not panic before returning).
- **Corrected semantic required:** use explicit wrapping/truncating integer operations where C has unsigned/truncating semantics (`wrapping_mul`/`wrapping_add`/`wrapping_sub`, or widen then mask), and compute stored length bytes as `((d.offset_from(data) as usize) - 2) as c_uchar` (or equivalent checked conversion) without intermediate `u8` underflow.

### MAJOR — KUnit recode tests assert the wrong return pointer (tests would fail against correct C semantics)
- **Upstream contract:** `asn1_encode_tag`/`asn1_encode_sequence` recode mode: “repeat expects to be called with @data pointing to where the first encode returned it…” and returns the pointer to the tag contents / after the encoded header (same header position as initial encode), not the end of the payload.
- **Draft tests:**
  - `test_tag_recode`: initial `p = asn1_encode_tag(start, ..., NULL, -1)` returns `start+2`; after writing 3 bytes and recoding, `p2` is again `start+2`, but test asserts `p2.offset_from(start) == 5`.
  - `test_sequence_octet_boolean`: initial `p = asn1_encode_sequence(start, ..., NULL, -1)` returns `start+2`; after encoding contents, recode returns `start+2`, but test asserts `p3 == p2` (`p2` is end of encoded contents, `start+9`).
- **Why broken:** both assertions contradict the upstream recode return contract and the draft's own implementation.
- **Corrected semantic required:** `test_tag_recode` should expect `p2 == p` (offset 2 from start) while still validating the encoded header/content bytes; `test_sequence_octet_boolean` should expect `p3 == p` (and may separately assert final end is `p2`).

### MINOR — OID pointer mutability differs from C/API intent
- **Upstream:** `asn1_encode_oid(unsigned char *data, const unsigned char *end_data, u32 oid[], int oid_len)` takes an unmodified OID array.
- **Draft:** `pub unsafe extern "C" fn asn1_encode_oid(..., oid: *mut u32, oid_len: c_int)` uses `*mut u32`.
- **Why it matters:** ABI is the same, but the signature unnecessarily permits/requires mutable pointers and diverges from the source contract; it can force needless mutability at call sites/bindings.
- **Corrected semantic required:** take `oid: *const u32` (read-only), matching the upstream non-mutating use.

### MINOR — `copy_nonoverlapping` zero-length/null precondition is stricter than needed
- **Upstream:** `memcpy(data, string, len)` / `memcpy(data, seq, len)` is called only after length checks; C does not special-case `len == 0`, but Rust `copy_nonoverlapping` additionally requires non-null/non-aliased pointers even for zero-length copies.
- **Draft:** `asn1_encode_octet_string` and the non-recode copy paths in `asn1_encode_tag`/`asn1_encode_sequence` call `core::ptr::copy_nonoverlapping` unconditionally when `len >= 0`/non-null path is taken.
- **Why it matters:** a zero-length encode with a null data pointer (if ever passed) is defined-unsafe in Rust but may not have been exercised in C; this is a stricter-than-C precondition.
- **Corrected semantic required:** preserve C-visible behavior but avoid zero-length `copy_nonoverlapping` on potentially null pointers (guard `len != 0`), unless the binding contract explicitly forbids null+zero.

## Missing generated-binding/helper integration requirements

1. **`bindings::asn1_encoder_warn_fmt(cond: c_int, fmt: *const c_char) -> c_int` (missing helper, not a generated binding):** required. Contract must match the C `WARN(condition, fmt)` uses in this file: evaluate `cond`; emit the kernel warning/message only when `cond != 0`; print the supplied NUL-terminated fixed string; return nonzero iff the warning condition triggered. It must not unconditionally warn when `cond == 0`. Without this, the draft cannot preserve C warning side effects/messages (`WARN_ON` is insufficient).
2. **ASN.1 tag/class constants:** draft assumes `bindings::ASN1_UNIV`, `ASN1_PRIM`, `ASN1_CONT`, `ASN1_CONS`, `ASN1_INT`, `ASN1_OID`, `ASN1_OTS`, `ASN1_SEQ`, `ASN1_BOOL` with the same numeric values used by C `_tag/_tagn` macros. Verify generated-binding names/values against the target headers; add mappings if names differ.
3. **Error helpers/constants:** `bindings::EINVAL`, `bindings::ERR_PTR`, `bindings::IS_ERR` must be available with kernel ABI semantics (EINVAL positive constant; `ERR_PTR` accepts negative errno long; `IS_ERR` detects error-pointer range on `*const c_void`).
4. **Export/module integration:** C provides `EXPORT_SYMBOL_GPL` for all 6 public symbols and `MODULE_DESCRIPTION`/`MODULE_LICENSE("GPL")`. Draft preserves GPL exports via `kernel::export_c_symbol_gpl!`; module metadata must be supplied by the final build unit/module wrapper if this object is not emitted as a standalone Rust kernel module.
5. **KUnit wiring:** `#[kunit_tests(rust_asn1_encoder)]` requires the kernel Rust KUnit test harness/integration for this target to build and run the test module under the expected config.
