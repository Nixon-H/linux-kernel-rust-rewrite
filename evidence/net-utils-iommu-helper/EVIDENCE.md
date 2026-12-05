# net_utils + iommu-helper Rust migration evidence

Covers lib/net_utils.c and lib/iommu-helper.c as one validation batch.

- Canonical files: kernel-rust/lib/net_utils.c.rs and kernel-rust/lib/iommu-helper.c.rs
- Canonical/tested net_utils SHA256: 7c343615cd74eff8134c0b1886d6a93c3e31bcb0a4043e925dadfde19cd26ce3
- Canonical/tested iommu-helper SHA256: d5c6494df2df3e76cd913706f4d9809efb6b3fcd26db44d2c40528a600dd992e
- Patch: kernel-integration/linux-7.3.7/0101-net-utils-iommu-helper-rust.patch
- Reconstruction diff: zero bytes

## Build and runtime

- Final validation build #43: zero warning lines and zero error lines.
- QEMU reached INITRAMFS_ALIVE and INITRAMFS_TESTS_COMPLETE.
- iommu_helper_rust KUnit passed 3/3.
- net_utils_rust KUnit passed 2/2.
- No WARNING/BUG/Oops/panic/not-ok failure pattern was observed in the validation scan.
- Exact export matrix: mac_pton is present as plain EXPORT_SYMBOL; iommu_area_alloc is not exported, matching upstream. No extra target export is present.

## Scope note

GENERIC_NET_UTILS and IOMMU_HELPER are invisible architecture-selected bools not enabled by this x86-64 config. Runtime validation therefore temporarily force-linked both objects with obj-y so embedded KUnit executed. The final patch preserves exact upstream conditional linkage while replacing only implementation objects. x86-64 runtime validation is claimed; 32-bit, non-x86, native consumer stress, and SMP stress are not claimed.

## Independent audit adjudication

Tinsel reports are preserved in audit/. Valid consequences addressed before acceptance: net_utils coverage was strengthened for trailing and exactly-17-byte inputs; iommu_area_alloc was corrected to an unexported no-mangle symbol because upstream has no EXPORT_SYMBOL; the first iommu boundary test was corrected after QEMU exposed an invalid boundary_size/nr combination that cannot make progress. Claims of duplicate exports, c_char ABI mismatch, and missing integration were adjudicated false or out-of-prompt-scope by successful target-tree compilation and the final exact export matrix. Test portability remains scoped to x86-64 validation.
