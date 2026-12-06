# Wave-12 evidence — lib/sys_info.c migrated to Rust

## Scope

`lib/sys_info.c` (3,842 bytes) is replaced by `lib/sys_info_rust.rs`. No C
fallback, shim, or delegation. `lib/Makefile` now builds `sys_info_rust.o` in the
same `lib-y` list position.

## Behavior preservation

- `si_names[8]` keeps the original designated-initializer mapping
  (`tasks, mem, timers, locks, ftrace, "", all_bt, blocked_tasks`), including the
  empty name for `SYS_INFO_PANIC_CONSOLE_REPLAY`.
- `sys_info_parse_param()` still uses `strsep()` and `match_string()` semantics:
  an unknown non-empty token is ignored, but an **empty token terminates the
  scan** (`while ((name = strsep(...)) && *name)`), so `"mem,,tasks"` returns
  only `mem`.
- `sys_info()` resolves a zero argument to the global default mask and calls the
  same actions: `show_state_filter(0)`, `__show_mem(0, NULL, MAX_NR_ZONES-1)`,
  `sysrq_timer_list_show()`, `debug_show_all_locks()` (CONFIG_LOCKDEP),
  `ftrace_dump(DUMP_ALL)` (CONFIG_TRACING), `cpumask_backtrace(cpu_online_mask,
  -1)`, and `show_state_filter(TASK_UNINTERRUPTIBLE)`.
- With CONFIG_SYSCTL: the `kernel/kernel_sys_info` table has the same
  procname/data/maxlen/mode/proc_handler, the handler still allocates a
  `maxlen = sum(strlen(name)+1) = 52` temporary buffer with `kzalloc` semantics
  (`__kmalloc_noprof` + zeroing) and frees it, write uses `proc_dostring(..., 1)`
  then parses and `WRITE_ONCE`s the mask, read uses `READ_ONCE` and appends names
  with `scnprintf`-equivalent bounded truncation before `proc_dostring(..., 0)`.
- The C file's `subsys_initcall()` registration is emitted as the same
  `.initcall4.init` entry. This kernel uses `CONFIG_HAVE_ARCH_PREL32_RELOCATIONS`,
  so the entry is a 4-byte `.long sys_info_sysctl_init - .` (a first attempt with
  an 8-byte function-pointer static corrupted the table and double-faulted;
  the init function is also placed in `.init.text`, matching the C `__init`).

## Artifact identity

| Artifact | SHA256 |
| --- | --- |
| removed `lib/sys_info.c` | `a40dfbc27b666dbe7a09cfbfdddc59ed5418bf1bedd8076c0a00c457798295e0` |
| `kernel-rust/lib/sys_info.c.rs` | `66cd0e955f7e85c9d64bf50fcde68db145a59296a11fa59585b125030cd646c9` |
| tested `lib/sys_info_rust.rs` (byte-identical) | `66cd0e955f7e85c9d64bf50fcde68db145a59296a11fa59585b125030cd646c9` |
| `kernel-integration/linux-7.3.7/0126-sys-info-rust.patch` | `baeb6bbabb48be7ddd4eaf49757f5f853ad5dc8352d9742831d4f64770800c41` |

`reconstruction.diff` is zero bytes: patch 0126 applied to the pre-wave tree
reproduces the Rust file and Makefile byte-for-byte and removes the C file
(self-check `patch_rc 0`, `recon OK`, `removed OK`).

## Builds and gates

| Kernel | Config | bzImage | Build |
| --- | --- | --- | --- |
| base | SYSCTL=n, no sanitizer | #117 `b1953fc9…` | 0 warnings/errors |
| sysctl | SYSCTL=y | #3 `59bc5878…` | 0 warnings/errors |
| KASAN | SYSCTL=n, KASAN generic+inline | #3 `71c05755…` | 0 warnings/errors |
| KASAN+sysctl | SYSCTL=y, KASAN generic+inline | #1 `8eb22ff4…` | 0 warnings/errors |

QEMU/KUnit (`console=ttyS0 panic=-1 kunit.enable=1
kunit.filter_glob=sys_info_rust`, `-smp 2`, KVM):

| Kernel | Result | KASAN reports |
| --- | --- | --- |
| base | pass 4, fail 0, skip 1 (sysctl test cfg'd out) | 0 |
| sysctl | pass 5, fail 0, skip 0 | n/a |
| KASAN | pass 4, fail 0, skip 1 | 0 |
| KASAN+sysctl | pass 5, fail 0, skip 0 | 0 |

Tests: three parse vectors (`0xdf` full list, empty-token stop behavior with
`"mem,,tasks,"`/`",tasks"`/`"mem,tasks"`, exact-match rejection), zero-mask no-op,
and the sysctl write/read round trip (`"tasks,mem"` → mask `0x03` → readback
`"tasks,mem\n"`, including `proc_dostring`'s trailing newline).

`lib/lib.a` contains `sys_info_rust.o` and no C `sys_info.o`; `vmlinux` exports
`sys_info` and `sys_info_parse_param` from the Rust object.

## Not claimed

- The CONFIG_LOCKDEP and CONFIG_TRACING action branches are cfg-gated in Rust but
  were not compiled in these four configs (all have LOCKDEP/TRACING off); their
  extern calls are not runtime-tested.
- Sysctl write coverage is one vector without a trailing newline; strict write
  modes (`sysctl_writes_strict`), partial offsets and read pagination are not
  exercised.
- KCSAN does not instrument Rust in this tree; no KCSAN claim.
- No 32-bit/non-x86 build, no fuzzing or benchmark.
