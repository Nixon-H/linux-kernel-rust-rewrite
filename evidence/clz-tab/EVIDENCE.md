# clz_tab Rust migration evidence

- Canonical: `kernel-rust/lib/clz_tab.c.rs`
- Canonical SHA256: `d8c311ea58d825ad33378fb2c4054797c0fc5ee86440b32ba447e5616d882d55`
- Integrated SHA256: `d8c311ea58d825ad33378fb2c4054797c0fc5ee86440b32ba447e5616d882d55`
- Canonical and tested Rust files are byte-identical.
- Patch: `kernel-integration/linux-7.3.7/0098-clz-tab-rust.patch`
- Patch SHA256: `a9eee30957c0d9bacebf26022f82f95add8e38972ac2e5b3da5ad1a1ea478f75`
- Reconstruction diff: zero bytes.

## Build and runtime

- Final validation build: `#37`, zero `warning:` lines and zero `error:` lines.
- `CONFIG_RUST=y`; `CONFIG_CLZ_TAB=y` was enabled for validation.
- QEMU reached `INITRAMFS_ALIVE` and `INITRAMFS_TESTS_COMPLETE`.
- Embedded `clz_tab_rust` KUnit reported `1..1` and `ok 61 clz_tab_rust`.
- Negative scan: `WARNING:` 0, `BUG:` 0, `not ok` 0.
- `module-symvers.txt` contains no `__clz_tab` export, exactly matching upstream's unexported global data symbol.

## Scope note

Upstream builds this data object through `lib-$(CONFIG_CLZ_TAB)`. On x86-64 no consumer references the symbol, so the object is not linked into the booted kernel in a purely native x86 configuration. For runtime validation only, the integrated Makefile was temporarily force-linked with `obj-y` so the embedded KUnit test executed. The final patch preserves the exact upstream conditional `lib-$(CONFIG_CLZ_TAB)` linkage shape while replacing only the object implementation with `clz_tab_rust.o`. Sparc consumer/runtime validation and non-x86 validation are not claimed.

## Independent review

Tinsel audit `audit/audit1-clz-tab.md` found no table/type/export blocker. It correctly identified a documentation semantic error in the draft; the accepted file documents the table as bit-length (`floor(log2(x))+1`) and the KUnit test checks all 256 entries with that exact semantics. Final DeepSeek verification is `audit/deepseek-verify.md` when present.
