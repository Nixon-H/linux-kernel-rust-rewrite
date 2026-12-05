# cpumask migration evidence

`lib/cpumask.c` is implemented by canonical pure-Rust source `kernel-rust/lib/cpumask.c.rs`; the original C implementation was removed and `lib-$(CONFIG_SMP)` now builds `cpumask_rust.o`. There is no C fallback implementation and no C export shim.

## Implementation scope

Rust implements small/large cpumask-bit arithmetic, wrapped forward/intersection bit selection, NUMA/non-NUMA local-spread selection, per-CPU round-robin distribution state updates, conditional offstack allocation/free and bootmem allocation/free paths, ABI, sections, and export metadata. The file-local `distribute_cpu_mask_prev` object is genuine `.data..percpu` storage (verified in the object and linked kernel), accessed only through primitive helpers that invoke the exact `__this_cpu_read`/`__this_cpu_write` operations. Primitive-only helpers also expose raw atomic read, allocation/memblock operations, and exact fixed diagnostic behavior; they implement none of the selection, wrapping, or distribution algorithms.

## Recorded configuration

`CONFIG_SMP=y`, `CONFIG_NR_CPUS=2`, `CONFIG_NUMA` unset, `CONFIG_DEBUG_PER_CPU_MAPS` unset, and `CONFIG_CPUMASK_OFFSTACK` absent/unset. Consequently the exact runtime export matrix is the three upstream plain exports: `cpumask_local_spread`, `cpumask_any_and_distribute`, and `cpumask_any_distribute`. All three are present in `module-symvers.txt`. Conditional offstack allocation exports are correctly absent in this configuration.

## Validation

- Warning-free kernel/module build; `bzImage` build `#90`.
- QEMU boot reached `INITRAMFS_TESTS_COMPLETE`.
- Embedded `cpumask_rust` KUnit passed 3/3: distribution state retention/wrapping, intersection and empty-intersection behavior, and non-NUMA modulo/nth-online local-spread behavior.
- Unchanged upstream `cpumask` KUnit passed 6/6.
- Canonical source and tested integrated source have identical sha256 `916606c58f4e924880b2cbb99730bafcedf654f9e8f82d6178ddf12e4b482e88`.
- Patch `0049-cpumask-rust.patch` reconstructs the tested integration tree with zero differences (`reconstruction.diff` is empty).
- Final log scan found no kernel WARNING, BUG, Oops, panic, or failing-KUnit report. `panic=-1` is a benign command-line parameter and test names containing `noops` are not kernel failures. `MODULE_LOAD_FAIL` lines for intentional upstream test modules `test-kstrtox`, `rbtree_test`, and `test_objpool` are previously documented test artifacts.

## Scope limitations

The QEMU invocation requested `-smp 2`, but the nested KVM/SeaBIOS environment exposed only one boot CPU (`Processors: 1`, `nr_cpu_ids:1`). The per-CPU object placement/accessor correctness and wrap/state algorithm are validated on CPU0, but independent multi-CPU distribution state is not runtime-proven. Offstack allocation/bootmem/debug-map paths are implemented but not build/runtime validated because those configuration options are disabled. NUMA-aware behavior is not runtime-validated because `CONFIG_NUMA` is unset. No broad consumer stress, hotplug, non-x86, production, or performance validation is claimed.
