# ASN.1 audit adjudication

This file records how every independent audit finding for batch 0141 was resolved. The audit reports themselves are in `audit/`.

## Encoder draft audit

The initial encoder audit reported concrete defects. All were corrected before compilation and runtime validation:

1. **BLOCKER: inverted errno polarity.** The draft defined a negative `EINVAL` and then negated it again at return sites, producing positive error values. The final artifact defines `EINVAL` as `-bindings::EINVAL` exactly once and thereafter returns/uses it without a second negation.
2. **BLOCKER: `u32` octet-string length truncation.** The draft narrowed `len` before the bounds comparison. The final artifact preserves the upstream conversion only for the `asn1_encode_length(..., int)` call, while performing the buffer comparison as `(data_len as u32) < len`; oversized lengths are rejected exactly as upstream.
3. **MAJOR: raw pointer arithmetic before `IS_ERR`.** The final artifact checks error-pointer input before `add`/pointer-distance arithmetic in the public entry points, so `ERR_PTR` passthrough does not perform Rust UB.
4. **MAJOR: checked arithmetic panic risk.** The final artifact uses explicit wrapping operations where upstream relies on unsigned wrapping/truncation, including OID first-arc multiplication/addition, OID digit subtraction, and stored length-byte calculation.
5. **MAJOR: incorrect recode-test expectations.** The final KUnit tests assert the upstream recode contract: recode returns the tag-content/header position rather than the end of the payload.
6. **MINOR: OID mutability.** The final artifact takes the OID array as `*const u32`.
7. **MINOR: zero-length copy precondition.** The final artifact guards `copy_nonoverlapping` with `len != 0`.

The final encoder re-audit reported **No findings**. It explicitly recognized the deliberate negative-length safety boundary described below.

## Decoder draft audit

The initial decoder audit also reported concrete defects. All were corrected before acceptance:

1. **BLOCKER: reserved opcode panic before error handling.** The final artifact explicitly rejects `op >= ASN1_OP__NR` through the upstream reserved-opcode `-EBADMSG` path before indexing `ASN1_OP_LENGTHS`.
2. **BLOCKER: missing imports/non-compiling error formatting.** The final artifact compiles cleanly in the overflow-checking kernel configuration.
3. **BLOCKER: missing GPL export.** The final artifact uses `kernel::export_c_symbol_gpl!(asn1_ber_decoder)` and the clean `Module.symvers` contains exactly that GPL implementation export.
4. **MAJOR: EOC error cursor increments.** Final scanner and main-loop EOC paths consume bytes with the same post-increment cursor behavior as upstream before taking error paths.
5. **MAJOR: checked-addition panic risk.** Length/advance calculations use the upstream-constrained arithmetic form; no defect was reproducible in the overflow-checking validation build.
6. **MINOR: action-function typing.** The final artifact uses the bindgen-generated `bindings::asn1_action_t` representation, `core::ptr::read`, and an explicit `Some` check before invocation.

## Final decoder audit: one false positive

The final decoder audit verified all corrections but reported one remaining supposed MAJOR: that the main decoder's `n > 2` definite-length rejection is stricter than upstream because the helper `asn1_find_indefinite_length()` uses `sizeof(len) - 1`.

That finding is a **false positive caused by conflating two different upstream loops**. Upstream `lib/asn1_decoder.c` lines 270-272 in the main decoder loop are:

```c
int n = len - 0x80;
if (unlikely(n > 2))
	goto length_too_long;
```

The broader `sizeof(len) - 1` bound appears only inside `asn1_find_indefinite_length()` at upstream lines 107-109. The Rust artifact preserves the main-loop `n > 2` check exactly and also preserves the helper's separate bound. No correction was needed or made.

## Final integration audit

The final integration audit reported **No findings** across the exact Rust artifacts, ordinary Makefile object replacement, deletion/no-C-fallback state, bindings includes, warning helper, GPL exports, KUnit tests, and documented safety boundaries.

The same audit added a validation note interpreting undefined ASN.1 symbols in `trusted_tpm2.o` as a possible link failure. That note is rejected as a category error: undefined `U` references in a relocatable object are the normal way a consumer object references symbols before final built-in linking. They are positive consumer-reference evidence, not unresolved-link evidence. Final link evidence is the completed clean vmlinux build plus `T` definitions for `asn1_ber_decoder` and all six encoder functions in vmlinux, with all seven implementation exports present exactly once as GPL exports in `Module.symvers`.

## Deliberate safety boundaries, not hidden semantic changes

The final artifacts intentionally do not reproduce upstream undefined/memory-corrupting behavior for inputs outside the documented caller contract:

- negative-length recode with a non-NULL payload returns `-EINVAL` instead of upstream's negative-to-`size_t` huge copy;
- reserved opcode bytes at or beyond `ASN1_OP__NR` return `-EBADMSG` instead of out-of-bounds C table access;
- NULL action entries return `-EBADMSG` instead of a C NULL indirect call.

These boundaries are documented in source and do not alter valid-input success-path semantics.

## Warning helper diagnostic limitation

`rust_helper_warn_message(bool, const char *)` is primitive warning-boundary infrastructure that evaluates the real kernel `WARN(cond, "%s", message)` operation. It preserves warning trigger/result behavior and the fixed message text, but kernel warning location metadata necessarily refers to the helper C file rather than the original upstream encoder line. These WARN paths are upstream contract-violation diagnostics, not normal encoding behavior. Full general WARN machinery remains a deferred foundation gap; this narrow helper is not counted as a migration of kernel warning infrastructure.

## Provider attempt not counted as evidence

DeepSeek v4.1 Flash final verification was attempted as requested, but OpenCode returned HTTP 429 monthly Go quota exhaustion with zero output. It is recorded in `audit/provider-attempts.txt` and `audit/deepseek-final-asn1-verification.json`, and it is not counted as independent verification evidence.
