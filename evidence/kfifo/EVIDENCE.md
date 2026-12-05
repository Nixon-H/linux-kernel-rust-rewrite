# kfifo migration evidence

`lib/kfifo.c` is migrated to pure Rust in `kernel-rust/lib/kfifo.c.rs`. This validates one newly counted migration.

## Implementation boundary

All ring-buffer arithmetic, wrapping copies, usercopy accounting, record poke/peek logic, scatterlist segmentation, DMA preparation/finish logic, and object lifetime logic are Rust. The only C helpers are primitive bindings for upstream macro/static-inline facilities: allocation, power-of-two rounding, scatterlist field assignment, native-width `DMA_MAPPING_ERROR` comparison, exact `BUG_ON(!nents)`, and `smp_wmb`. There is no C fallback kfifo implementation and no C export shim. Upstream `lib/kfifo.c` is removed by the patch.

## Independent review

An adversarial Tinsel audit (`kfifo-independent-audit.md`) found concrete defects in the foreign draft: missing `data_offset` in DMA addresses, incorrect 32-bit `len + recsize` comparison, malformed hand-emitted `BUG_ON`, premature unsigned-long truncation in usercopy paths, DMA-width truncation, and invented module metadata. The candidate was corrected before validation: DMA addresses now add `data_offset` at native `dma_addr_t` width; record arithmetic uses size_t-width addition before unsigned-int truncation; `BUG_ON` is an exact primitive helper; usercopy lengths clamp at unsigned-long width; copy fault arithmetic uses unsigned-long width; the no-op module artifact and invented metadata were removed. Focused independent re-review (`kfifo-rereview.md`) returned **MINOR-ONLY** with no remaining BLOCKER or MAJOR valid-input divergence.

DeepSeek Flash verification was attempted as requested, but OpenRouter rejected it with HTTP 402 because the shared account had only hundreds of affordable tokens while the runner requested a much larger completion budget. This is disclosed rather than misrepresented; the completed independent static verification here is the Tinsel re-review.

Remaining non-blocking invalid/extreme-input limitations acknowledged by review include plain arithmetic that can differ for invalid `recsize`/null/zero-length extreme misuse and >allocation fifo corruption; valid-input semantics were not found to diverge.

## Validation performed

- Correct LLVM/Clang kernel toolchain (`CONFIG_CC_IS_CLANG=y`, `CONFIG_LD_IS_LLD=y`).
- Full build `build.log`: zero errors and zero warning lines; `bzImage` build `#17` completed.
- QEMU reached `INITRAMFS_ALIVE` and `INITRAMFS_TESTS_COMPLETE` in `qemu.log` under the Clang-built kernel.
- Unchanged upstream `kfifo` KUnit suite passed 10/10.
- Embedded KUnit `kfifo_rust` passed 7/7.
- Failure scan count for WARNING/BUG/Oops/panic/not-ok/positive-failing-KUnit patterns: 0.
- Exact 23 non-GPL exports observed in `module-symvers.txt`: `__kfifo_alloc_node`, `__kfifo_free`, `__kfifo_init`, `__kfifo_in`, `__kfifo_out_peek`, `__kfifo_out_linear`, `__kfifo_out`, `__kfifo_from_user`, `__kfifo_to_user`, `__kfifo_dma_in_prepare`, `__kfifo_dma_out_prepare`, `__kfifo_max_r`, `__kfifo_len_r`, `__kfifo_in_r`, `__kfifo_out_peek_r`, `__kfifo_out_linear_r`, `__kfifo_out_r`, `__kfifo_skip_r`, `__kfifo_from_user_r`, `__kfifo_to_user_r`, `__kfifo_dma_in_prepare_r`, `__kfifo_dma_in_finish_r`, `__kfifo_dma_out_prepare_r`; no other `__kfifo` exports and no GPL target exports.
- Canonical/tested Rust byte identity: SHA256 `bd668dd2191b4df5b66d28d52eb2599eab453b3ca3d618d7dd60dd12f197fb41` / `bd668dd2191b4df5b66d28d52eb2599eab453b3ca3d618d7dd60dd12f197fb41`.
- Patch SHA256 `e48f59e51e8d0d69469a5c6cd63f7a329fd517b10c47d11e426ca304f211deb0`; `kernel-integration/linux-7.3.7/0093-kfifo-rust.patch` reconstructs the tested integration with zero differences; `reconstruction.diff` is empty.

## Explicit limitations

x86-64 QEMU/KUnit evidence only. DMA hardware transfer correctness, usercopy fault injection, true multi-producer/consumer stress, KCSAN/lockdep stress, non-x86 validation, production readiness, performance parity, and proprietary-module compatibility beyond exact non-GPL export preservation are not claimed. The foreign unvalidated kfifo draft/evidence was not trusted as validation; preserved copies remain outside the accepted evidence claims.
