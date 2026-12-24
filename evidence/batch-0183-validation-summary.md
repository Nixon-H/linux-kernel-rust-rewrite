# Batch 0183 validation summary — lib/test_objpool.c -> pure Rust module

## Closure verdict: PASS (audit-clean)
- Reconstruction audit: status PASS, errors [], 207/207 artifact rows,
  70/70 control files, 204/204 deletions, 153 patches.
- Patch: byte-exact both directions (forward+reverse sandbox-verified).

## Firsts in the program
- First LOADABLE-MODULE migration. Module links against exported Rust
  objpool symbols + rust_helper shims (all EXPORT_SYMBOL_GPL, verified in
  Module.symvers); modpost resolution clean.
- Module-validation harness delivered as a permanent tool:
  tools/run_qemu_module_validation.sh — gen_init_cpio spec with /modules,
  busybox insmod, ordered MODULE_LOAD_BEGIN/END markers + insmod_rc capture.

## Validation matrix (vs pre-migration C golden reference)
| signal | C reference | Rust result | verdict |
|---|---|---|---|
| insmod_rc | 11 (EAGAIN) | 11 | exact |
| testcase count | 10 summaries | 10 | exact |
| sync miss | 0 | 0 | exact |
| overrun hits==miss | exact equality | exact equality | exact |
| async no-hrtimer hits | 10 | 10 | exact |
| memory balance | alloc==free | kmalloc 96-96=0, vmalloc 0-0=0 x20 | exact |
| faults | none | zero WARN/Oops/panic/BUG | exact |
| durations | ~1032-1040ms/case | same range | exact |

## Defect caught pre-closure
per_cpu_ptr wrapping arithmetic — third instance of the C-total-vs-
Rust-checked arithmetic class (documented in batch-0183-design-scaffold.md).
