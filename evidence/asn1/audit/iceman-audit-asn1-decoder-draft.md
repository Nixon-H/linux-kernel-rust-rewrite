## Findings

### BLOCKER 1 — Out-of-range opcode indexes `ASN1_OP_LENGTHS` and panics before the reserved-opcode path
- **Location:** `asn1_ber_decoder`, opcode fetch/length check (`op = *machine.add(pc); ... ASN1_OP_LENGTHS[op as usize] ...`), and every later `ASN1_OP_LENGTHS[op as usize]` use (tag-skip path, leaf/JUMP/ACT/END/MAYBE_ACT pc advance). Same class exists for any byte value `op >= ASN1_OP__NR` (including holes above `0x28`).
- **Upstream:** C indexes `asn1_op_lengths[op]` (UB for out-of-range bytes) but the decoder's defined failure path for bad opcodes is the `default:` case: print `"Found reserved opcode (%u) pc=%zu"` and return `-EBADMSG`. It does not panic.
- **Rust draft:** Rust array indexing is bounds-checked; `op as usize >= 41` panics the kernel. This is reachable from malformed bytecode/data-driven machine bytes and happens before any controlled `EBADMSG` return.
- **Exact corrected semantics:** Read `op` as `u8`, convert once to `usize`, and reject `op_index >= ASN1_OP__NR` before any table lookup. On rejection, execute the same reserved-opcode error path as upstream (`pr_err!("ASN.1 decoder error: Found reserved opcode ({}) pc={}\n", op as c_uint, pc); return EBADMSG;`). Only after validation may `ASN1_OP_LENGTHS[op_index]` be read; no panic on malformed/reserved opcodes.

### BLOCKER 2 — Draft does not compile as written (missing imports / unresolved error-string type)
- **Location:** error path `unsafe { CStr::from_char_ptr(errmsg) }.to_str().unwrap_or("")`; debug/action formatting uses `c_uint`.
- **Upstream:** N/A (C compiles with its includes).
- **Rust draft:** `CStr` is not imported, and `c_uint` is not imported. `CStr::from_char_ptr` is also not the right unqualified symbol in this scope. The function will fail to compile before any runtime behavior can be compared.
- **Exact corrected semantics:** Use a compiling kernel-Rust string/type path for the static NUL-terminated error messages and imported integer types. The runtime behavior must remain identical: on error print `"\nASN1: %s [m=%zu d=%zu ot=%02x t=%02x l=%zu]\n"` with the selected `errmsg`, `pc`, `dp`, `optag`, `tag`, `len`, then return `-EBADMSG`.

### BLOCKER 3 — Upstream GPL export/module metadata is missing
- **Location:** end of file (no export/module metadata).
- **Upstream:** `EXPORT_SYMBOL_GPL(asn1_ber_decoder);`, `MODULE_DESCRIPTION(...)`, `MODULE_LICENSE("GPL")`.
- **Rust draft:** Defines only `#[no_mangle] pub unsafe extern "C" fn asn1_ber_decoder(...)`; no GPL symbol export and no module metadata.
- **Exact corrected semantics:** Preserve the same exported symbol name and GPL-only export semantics as upstream (`asn1_ber_decoder`, GPL-exported). The Rust integration must also provide the equivalent module description/license metadata required by the kernel build for this object.

### MAJOR 1 — Invalid/missing EOC error paths do not advance `dp` the same way as upstream
- **Location:** `asn1_find_indefinite_length` EOC handling (`if *data.add(dp) != 0 { break ... invalid_eoc; }`); main decoder indefinite-consumption EOC handling (`if *data.add(dp) != 0 { ... break missing_eoc; }` and second-byte `if *data.add(dp) != 0 { break invalid_eoc; }`).
- **Upstream:**
  - Scanner: `if (data[dp++] != 0) goto invalid_eoc;` increments `dp` before taking the error path; `error:` stores `*_dp = dp`.
  - Main indefinite EOC: `if (data[dp++] != 0) { ... goto missing_eoc; }` increments `dp` before `missing_eoc`; for the valid first byte it then does `if (data[dp++] != 0) goto invalid_eoc;`, also incrementing before `invalid_eoc`.
- **Rust draft:** On these error branches it `break`s without consuming the offending byte. `dp` remains one byte earlier than upstream on invalid EOC / missing-EOC-after-nonzero cases.
- **Exact corrected semantics:** Consume the EOC length byte unconditionally, exactly as C post-increment does. Scanner: read byte at `dp`, increment `dp`, then test for nonzero -> invalid EOC. Main: read first byte at `dp`, increment `dp`; if nonzero and not OF -> missing EOC; if nonzero and OF -> restore cursor (`dp -= 1`) only for the continue case. For the second byte, read at `dp`, increment `dp`, then nonzero -> invalid EOC. The `dp` reported/stored on error must match upstream's post-increment cursor.

### MAJOR 2 — Checked Rust addition can panic in debug builds where C uses wrapping `size_t` arithmetic
- **Location:** bounds/advance calculations such as `pc + (ASN1_OP_LENGTHS[op as usize] as usize) > machlen`, `dp + len` (cons stack push), and similar `pc + ...` / `dp + ...` updates.
- **Upstream:** C performs unsigned `size_t` arithmetic; overflow would wrap (the source already constrains `datalen <= 65535`, but the Rust semantics differ at the language level).
- **Rust draft:** In debug/kernel-debug configurations these additions panic on overflow. `wrapping_sub` is used for some comparisons, but addition is not consistently overflow-safe.
- **Exact corrected semantics:** Use overflow-safe unsigned arithmetic equivalent to C's `size_t` domain. In particular, length/advance checks should not panic: compute `oplen` after bounds validation and test `pc > machlen - oplen` / `oplen > machlen - pc`; compute `dp_end = dp.wrapping_add(len)` when mirroring C addition. No debug panic for arithmetic overflow.

### MINOR 1 — Action-function pointer typing/bindings assumptions are fragile
- **Location:** `type Asn1Action = unsafe extern "C" fn(*mut c_void, usize, c_uchar, *const c_void, usize) -> c_int;`, `(*decoder).actions.cast::<Asn1Action>()`, `core::ptr::read(actions.add(act as usize))`.
- **Upstream:** Uses generated `asn1_action_t` from the C header (`int (*)(void *, size_t, unsigned char, const void *, size_t)`), directly indexed/called.
- **Rust draft:** Hard-codes a separate Rust fn-pointer alias and casts the bindings field. This is ABI-compatible in principle but bypasses the bindgen-generated action type/layout and may fail to compile if bindings represent actions as `Option<extern "C" fn ...>` or a different typedef.
- **Exact corrected semantics:** Use the bindgen-generated decoder/action types from `bindings` (or an ABI-identical alias derived from them) without ad hoc casts. Call the action with the same arguments/order as upstream: `(context, hdrlen, tag, value_ptr, len)`, returning the negative error code unchanged on `< 0`.

### Notes checked with no mismatch found
- Opcode constants/bit masks and the `ASN1_OP_LENGTHS` table entries match upstream for all defined opcodes; zero holes match C static zero initialization.
- `FLAG_LAST_MATCHED` clear uses Rust integer bitwise-not (`flags &= !FLAG_LAST_MATCHED`) and has the same bit effect as C `flags &= ~FLAG_LAST_MATCHED`.
- COND/JUMP/RETURN/END fallthrough and stack operations match upstream control flow, including `RETURN` setting `FLAG_MATCHED | FLAG_LAST_MATCHED`, END_SET/END_SET_ACT tag-mismatch gating, OF-continue restoring `csp` and jumping to `machine[pc+1]`, and `dp` not advancing on OF-continue in indefinite EOC.
- Indefinite primitive/length/EOC scanning logic matches upstream except the error-cursor increment noted above.
- `datalen > 65535 -> -EMSGSIZE` and callback return-value polarity (`ret < 0` returned unchanged) match upstream.
