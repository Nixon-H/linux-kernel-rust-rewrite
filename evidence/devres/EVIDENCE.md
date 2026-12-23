# Evidence: lib/devres.c pure-Rust migration (batch 0154)

Managed (devres) I/O memory / IO-port resource management — the device IO-memory
batch. Pairing candidate `lib/iomem_copy.c` was evaluated and dropped pre-integration:
all three of its functions (memset_io/memcpy_fromio/memcpy_toio) are arch-defined on
x86, so the file compiles to literally nothing on the validation platform (worse
than the hweight ceiling — zero runtime coverage is possible even in principle).

## Artifact identity (byte-exact, canonical == tested)
- Rust artifact `lib/devres_rust.rs` — 577 lines
  sha256 `9cb3b95e2c941025affdebda608f08f8b43eb13618cecd8059f36956358bc7a6`
- Helper file `rust/helpers/devres.c` — new
  sha256 `3ef83c34d60923cf8ad5bf99b4e4b30d569d26589b6c4224814753a91cad023d`
- Helper modification: `rust/helpers/bug.c` — `rust_helper_BUG_ON` added
  sha256 `5a4ea632e1d23bec72f6f520b8fd65c25ef3cc85827163a429aa1f63eecd4500`
- Upstream reference `lib/devres.c` (399 lines), deleted by the patch

## Wiring
- `obj-$(CONFIG_HAS_IOMEM) += iomap_copy_rust.o devres_rust.o` (lib/Makefile:132,
  in-place replacement on the shared line); CONFIG_HAS_IOMEM=y on x86 — normal-path coverage
- `#include "devres.c"` appended as final line of rust/helpers/helpers.c

## Dependency routing (probe-driven, zero direct-extern defects)
- Direct bindings: `__devres_alloc_node` (the macro's expansion target — devres_alloc_node
  itself is a stringifying macro, replicated exactly by passing the same release-name
  strings upstream would stringify), devres_add/free/release, ioremap/uc/wc, iounmap,
  ioport_map/unmap, devm_kstrdup; constants IORESOURCE_MEM/MEM_NONPOSTED/TYPE_BITS,
  GFP_KERNEL, ENOMEM/EINVAL/EBUSY
- Rust-native arithmetic: resource_type (flags & TYPE_BITS), resource_size (end-start+1)
- Reused validated helpers: rust_helper_ioremap_np, rust_helper_dev_name (deduplicated
  against io.c/device.c after compile-caught collision — the documented convergence class),
  rust_helper_ERR_PTR (IOMEM_ERR_PTR is bit-identical), rust_helper_WARN_ON
- New helpers: dev_to_node, dev_err_probe (%pR format family — variadic, one shim covers
  all four upstream sites with format text as runtime parameter), devm_kasprintf ("%s %s"),
  of_address_to_resource, arch_phys_wc_add/del, arch_io_reserve/free_memtype_wc,
  devm_request/release_mem_region, BUG_ON (bug.c)
- `#[allow(improper_ctypes)]` on the extern block per the validated iov_iter precedent
  (bindgen zero-sized member renderings in driver-model structs; pointers opaque across FFI)

## Compile validation
- RC=0, **zero errors, zero warnings** (4 iterations: helper-collision dedup,
  c-string literal pointer signedness vs kernel unsigned-char ffi, module privacy)
- WARN_ON/BUG_ON semantics exact: WARN_ON evaluates its condition in all configs —
  devres_release always invoked exactly as upstream; BUG_ON wrapped as condition-passing shim

## Export matrix (binary-verified)
- 11/11 exports present, `.export_symbol` section exactly 11 entries (0xb0 bytes)
- License fidelity exact: devm_ioremap_uc GPL-only; the other 10 plain EXPORT_SYMBOL
- Symbols present at exported vmlinux text addresses (nm-verified)

## Runtime validation (QEMU boot, bzImage #5, 2026-12-23)
- Boot to INITRAMFS_TESTS_COMPLETE: zero not-ok tree-wide, zero panic/BUG/WARNING,
  zero devres/ioremap/probe error lines; 113 passing suites, no regressions
- **Documented exercise caveat**: in this minimal QEMU config the in-vmlinux consumer
  base is thin (tegra_uart_probe is compiled in but never probes on x86 hardware);
  the broad consumer base (platform/pci drivers using devm_ioremap_resource et al.)
  is largely module-side or absent in this configuration. Runtime-path coverage is
  therefore limited to what the boot exercises transitively; compile + export matrix +
  vmlinux linkage + regression-free boot constitute the validated scope. Error paths
  (dev_err_probe family) are not hit in normal boot — same upstream.
- No upstream KUnit suite exists for devres; embedded tests were not authored because
  meaningful exercise requires fabricating a live struct device through the driver core
  (root_device_register family) — recorded as a possible future strengthening.

## Patch verification
- `kernel-integration/linux-7.3.7/0154-devres-rust.patch` reverse+forward applied on
  scratch copies; all five affected files byte-exact identical to the validated tree;
  upstream deletion correct; includes the bug.c modification hunk (first non-new-file
  helper modification in the series)

## Post-validation audit amendment (2026-12-23)

The original "warning-free" claim covers per-object compile output only. Build-log archaeology later established that the vmlinux objtool pass carried UACCESS warnings for the cross-language user-access helpers (this batch's helpers in the iov/userstr cases; devres is unaffected but was validated in a kernel carrying them). Root cause fixed in patch 0155 (objtool curatorial safe-list); residual altinstr-class analysis warnings documented in REMAINING_ISSUES. Runtime behavior was never defective — fault-injection tests pass under SMAP enforcement in every boot including the original validation. Validation scans now include build-log objtool output.
