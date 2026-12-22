**Verified earlier corrections (present in final artifact)**
- Errno inversion fixed: `EMSGSIZE = -(bindings::EMSGSIZE as c_int);` / `EBADMSG = -(bindings::EBADMSG as c_int);` (`EMSGSIZE`/`EBADMSG` defs).
- Export present: `kernel::export_c_symbol_gpl!(asn1_ber_decoder);`.
- Log prefix present: `const __LOG_PREFIX: &[u8] = b"asn1\0";`.
- Invalid opcode no longer panics/indexes OOB: explicit `if (op as usize) >= ASN1_OP__NR { ... return EBADMSG; }` before `ASN1_OP_LENGTHS` indexing.
- Action typing/NULL handling fixed: `*const bindings::asn1_action_t` + `core::ptr::read(...)` + `let Some(act_fn) = ... else { return EBADMSG; }`.
- Unsafe-op boundary fixed: `unsafe fn`/`unsafe extern "C"` bodies are wrapped in `unsafe { ... }` blocks.
- EOC cursor increments fixed: helper/main read EOC bytes, then `dp += 1` before next use.
- Recode/KUnit assertions fixed: tests assert concrete return values/bytes (`ret == 0/EIO/EBADMSG`, parsed tag/len/bytes).

**Remaining finding**

- **MAJOR — definite-length size check is stricter than upstream and inconsistent with the Rust helper (valid BER length encoding rejected).**
  Upstream accepts any long-form length whose encoded byte count fits `size_t` (`len` is `size_t`): `n = len - 0x80; if (unlikely(n > sizeof(len) - 1)) goto length_too_long;` Then it reads `n` bytes and only rejects if the decoded value overruns `datalen`. The Rust helper preserves this bound: `let mut n: usize = len - 0x80; if n > core::mem::size_of::<usize>() - 1 { ... "Unsupported length" ... }`. But the main decoder hardcodes `n > 2`: `let mut n: c_int = (len as c_int) - 0x80; if n > 2 { break 'main b"Unsupported length\0".as_ptr() as *const c_char; }` before reading the length bytes. As a result, a BER-valid non-minimal definite length using 3+ length octets (e.g. a 3-byte encoding of a small content length, possible on 64-bit upstream where `sizeof(size_t)-1 >= 3` and `datalen <= 65535` still holds) is accepted by upstream C but rejected by the Rust main path with `-EBADMSG` ("Unsupported length"). This is a semantic decoder regression and an internal inconsistency with `asn1_find_indefinite_length()`.

**No other concrete semantic/safety/integer/pointer/control-flow/export/KUnit defects found** in the audited artifact. The raw action-index dereference (`actions.add(act as usize)`) and raw data/machine pointer dereferences remain within the documented caller contract (malformed decoder tables/bytecode outside that contract are the deliberate safety boundary; the code already rejects reserved opcodes and NULL action entries instead of reproducing those UBs).
