# Kernel Architecture

Baseline: upstream Linux 7.3.7, indexed locally from the pinned tarball in `data/source_manifest.json`.

## Major architectural layers

| Layer | Primary directories | Migration notes |
| --- | --- | --- |
| Architecture and boot | `arch/`, `init/` | Highest coupling to assembly, MMU, interrupt, bootloader, and CPU model interfaces. Migrate last. |
| Core kernel | `kernel/`, `ipc/`, `io_uring/` | Scheduling, tasks, signals, timers, locking, workqueues, syscalls. Deep dependency graph. |
| Memory management | `mm/` | Page/frame lifecycle, slab, vmalloc, reclaim, NUMA, swap, huge pages. Requires ownership-aware redesign. |
| Storage | `block/`, portions of `drivers/` | Queueing, scheduling, writeback, device mapping, storage drivers. |
| Filesystems | `fs/` | VFS and per-filesystem implementations; parser/cache objects are early candidates. |
| Networking | `net/`, network portions of `drivers/` | Protocol correctness and packet parsers are safety-critical. |
| Drivers | `drivers/`, `sound/` | Largest source area; broad hardware coupling. Begin with leaf utility code and encapsulated drivers. |
| Security | `security/`, `crypto/`, `certs/` | Policy parsing, key handling, cryptographic API boundaries. Correctness requirements are strict. |
| Virtualisation | `virt/`, KVM portions of `arch/` | Hardware virtualization and userspace ABI coupling. |
| Rust infrastructure | `rust/`, Rust portions of other directories | Existing Rust-for-Linux abstractions and drivers are the integration baseline. |
| Tooling/documentation | `scripts/`, `tools/`, `Documentation/` | Build, verification, maintainer, and ABI documentation inputs. |

## Initial source-scale observations

The generated inventory counted approximately 26.7 million C source lines, 11.0 million C header lines, 371 thousand assembly lines, and 190 thousand Rust lines across the tree. These are raw line counts, not migrated implementation coverage.

Twenty-one architecture directories were indexed. The presence of an architecture directory does not mean all its functionality is migration-ready.

## Dependency mapping status

Directory-level inventory is complete for the pinned tree. `scripts/extract_dependencies.py` generated a conservative include-level graph with 382,280 edges across 50,514 source files: 332,851 edges resolved to files and 49,429 remained unresolved because generated, configuration-specific, or search-path-dependent headers cannot be resolved by lexical scanning alone.

`scripts/extract_call_graph.py` now adds a symbol-level graph for `lib/`, `mm/`, `kernel/`, and `fs/`: 3,777 files scanned, 76,466 function definitions, 199,543 resolved caller→callee edges, and 225,247 unresolved call sites (macros, indirect calls, and callees outside the scanned directories). A Clang 18 build of Linux 7.3.7 produced `compile_commands.json` with 1,034 entries under those four directories (summarised in `data/compile_commands_summary.json`); configuration-aware call resolution using those commands remains future work. Machine-readable edges are in `data/include_dependencies.jsonl.gz`; summary data is in `data/dependency_summary.json`.

This is not a complete call graph. Symbol-level dependencies, macro-generated relationships, configuration-dependent reachability, indirect dependencies, and architecture-specific conditional compilation maps remain outstanding. They require `compile_commands.json` generation per configuration and free cross-reference tooling before high-confidence migration sequencing.
