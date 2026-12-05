# Independent audit adjudication — Wave 2

Model: `stealth/tinsel-alpha` via OpenRouter, adversarial review prompt with both final
sources. Static review only; it did not build or run the code.

## Poly1305

Result: "No concrete defects found." No action required. The RFC 7539 vector, update
edge cases, emit carry/selection and the corrected r3 mask (`0x03f0_3fff`) were part of
the reviewed scope.

## BLAKE2s

Result: one "Critical" finding claiming the context layout is wrong because
`buflen`/`outlen` are `u8` upstream and the Rust port uses `c_uint`, causing OOB writes
for C-allocated contexts.

**Rejected — the finding compares against the userspace/RFC struct, not this kernel.**
The authoritative header in this tree,
`include/crypto/blake2s.h:34-42`, defines:

```c
struct blake2s_ctx {
	/* 'h', 't', and 'f' are used in assembly code, so keep them as-is. */
	u32 h[8];
	u32 t[2];
	u32 f[2];
	u8 buf[BLAKE2S_BLOCK_SIZE];
	unsigned int buflen;
	unsigned int outlen;
};
```

This is exactly the Rust `#[repr(C)]` layout (`[u32;8]`, `[u32;2]`, `[u32;2]`,
`[u8;64]`, `c_uint`, `c_uint`): offsets 112 and 116, `size_of == 120` on the tested
ABI. The claimed `u8` fields, offsets 112/113 and size 116 do not exist in this kernel,
so the OOB-write scenario does not apply. No code change was made.

The audit otherwise reported no defect in keyed init, update fill/block branches,
final padding, counter/finalization flags, little-endian loads/stores or exports, and
confirmed by manual trace that the code computes the two stated keyed digests.

## Residual risk statement

The audit is a model review, not a proof. The binding evidence for this wave is the
warning-free build, the QEMU/KUnit vectors, the export matrix and the exact
reconstruction; constant-time behaviour and arch-accelerated paths remain unverified.
