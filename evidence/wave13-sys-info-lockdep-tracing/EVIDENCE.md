# Wave-13 evidence — sys_info LOCKDEP/TRACING branch gate

## Scope

Adds two cfg-gated KUnit tests to the verified Rust `lib/sys_info.c` migration and
records the strongest currently possible LOCKDEP/TRACING gate. The implementation
is unchanged.

- `locks_action_runs` — `CONFIG_LOCKDEP` only; calls `sys_info(SYS_INFO_LOCKS)` so
  `debug_show_all_locks()` is compiled **and executed**.
- `ftrace_action_runs` — `CONFIG_TRACING` only; calls `sys_info(SYS_INFO_FTRACE)`
  so `ftrace_dump(DUMP_ALL)` is compiled **and executed**.

## Artifact identity

| Artifact | SHA256 |
| --- | --- |
| Wave-12 `lib/sys_info_rust.rs` (pre-wave) | `66cd0e955f7e85c9d64bf50fcde68db145a59296a11fa59585b125030cd646c9` |
| Wave-13 `lib/sys_info_rust.rs` / `kernel-rust/lib/sys_info.c.rs` | `e6a2fef44e69ac9e47126ad7c4955340a1bdeb3c1d1b38ac9dc88853cdd389a4` |
| `0127-sys-info-lockdep-tracing-tests.patch` | `a60160395dbc56b4a8416f49334a690850234fce37f3c46d7afca5cbd6f0b178` |

`reconstruction.diff` is zero bytes: patch 0127 applied to the Wave-12 file
reproduces the new file exactly (`patch_rc 0`, `recon OK`).

## Gate matrix

All boots used `kunit.enable=1 kunit.filter_glob=sys_info_rust`, `-smp 2`, KVM.

| Kernel | Config | bzImage | Result | Sanitizer |
| --- | --- | --- | --- | --- |
| base | SYSCTL=n, no sanitizer | #118 `518d5af3…` | pass 4, skip 3 | — |
| sysctl | SYSCTL=y | #4 `9562fa57…` | pass 5, skip 2 | — |
| KASAN | SYSCTL=n, KASAN generic+inline | #4 `b4bc0e62…` | pass 4, skip 3 | 0 reports |
| KASAN+sysctl | SYSCTL=y, KASAN generic+inline | #2 `2aa62d0b…` | pass 5, skip 2 | 0 reports |
| TRACING | TRACING=y, FTRACE=y, LOCKDEP=n | #1 `169e63cf…` | pass 5, skip 2 | — |

Skipped cases are the cfg'd-out ones (sysctl in non-sysctl kernels, locks outside
LOCKDEP, ftrace outside TRACING).

TRACING runtime evidence (test 6 executed):

```
Dumping ftrace buffer:
   (ftrace buffer empty)
    # ftrace_action_runs.speed: normal
    ok 6 ftrace_action_runs
```

## LOCKDEP result — compile gate only

`CONFIG_PROVE_LOCKING=y` selects `CONFIG_DEBUG_SPINLOCK=y`, which the shared tree's
foreign Rust ports do not tolerate. A full LOCKDEP kernel fails to build before
link (`lib/textsearch_rust.rs` deliberately `compile_error!`s; `klist_rust`,
`once_rust` and `percpu_counter_rust` reference config-gated zeroed-spinlock
statics), so a LOCKDEP **boot** of the whole tree is currently blocked by those
unrelated objects, not by `sys_info`.

A targeted object build in the LOCKDEP config succeeds:

- `make O=/home/ubuntu/zcode-lockdep-build LLVM=1 lib/sys_info_rust.o`
  → `OBJ_EXIT=0`, 0 warnings/errors.
- Object sha256 `28ad07ea5bdef329f2988633488e748c406db92a90455c2a1706819cf8b83267`.
- Undefined symbols include `debug_show_all_locks` and `ftrace_dump`, proving both
  configured branches compile against the LOCKDEP bindings and reference the real
  kernel functions.

## Not claimed

- `debug_show_all_locks()` is **not executed** in this wave; only compiled in the
  LOCKDEP configuration. Runtime LOCKDEP execution needs the project-wide
  lockdep-safe static-lock work (textsearch/klist/once/percpu_counter).
- No UBSAN/KFENCE/KMEMLEAK, fuzzing, benchmark or non-x86 result.
