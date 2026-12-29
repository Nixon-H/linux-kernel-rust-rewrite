# Runtime stress validation — 2026-12-29

## Scope and target

This pack contains the first sustained runtime/stress battery for the migration
kernel, plus the repair validation for the single trivially-localized defect it
exposed.  The pre-repair target was the existing validated build at commit
`e48cb314`, bzImage sha256
`521e6d67c4d8c33d8a1979661a06bc39556b7ac1ac004374a048f1e8a4281363`.
No kernel or tree bytes were changed for those pre-repair runs.

The evidence is deliberately compact: raw kernel serial logs, separated
machine-readable stress serial logs, post-run audits, run/test TSV matrices,
host environment facts, and a host-side CPU-utilization witness.  `SHA256SUMS`
covers the final archived file set except itself and is regenerated when the
pack is updated.

## Harness design

The reusable harness is:

- `tools/run_stress_qemu.sh` — builds a generated initramfs, runs QEMU/KVM,
  captures the two serial streams, and invokes the audit;
- `tools/stress_helper.c` — statically linked syscall/workload binary compiled
  fresh into each initramfs;
- `tools/audit_stress_log.py` — stable machine-parseable audit of completion,
  userspace verdicts, KUnit totals, CPU activation, and kernel defect patterns.

Important design points:

1. QEMU runs as `pc,accel=kvm` with `-cpu host` on a host where `/dev/kvm` is
   accessible.  This is KVM, not TCG.
2. CPU topology is explicit: `-smp N,sockets=N,cores=1,threads=1`.  This is
   required because the validation kernel has `CONFIG_ACPI` unset and relies on
   SeaBIOS's legacy MP table.  Modern QEMU's shorthand `-smp N` prefers multiple
   cores in one socket, while SeaBIOS publishes only the first logical CPU per
   package in the MP table.  With explicit one-core sockets, the migration
   kernel reports `Total of 2 processors activated` at `-smp 2`.  During the
   240-second soak the QEMU process was observed at about 175% host CPU, a
   host-side witness that both vCPUs were doing real concurrent work
   (`soak-qemu-cpu-evidence.txt`).
3. Kernel printk remains on ttyS0.  Userspace verdicts are redirected to an
   independent ttyS1 captured with `-serial file:...`.  This prevents deferred
   boot/KUnit printk drainage from byte-interleaving with machine-parsable
   stress lines.  Early development without this split produced exactly such
   interleaving; it was a harness artifact and is not part of the results.
4. The guest exits through `reboot -f` plus `-no-reboot`, so successful runs
   terminate promptly with `qemu_rc=0` rather than relying on absent ACPI
   poweroff support.
5. Verdicts are atomic single-line writes and use stable key/value fields.
   The auditor separately scans the kernel stream for panic/BUG/WARNING/Oops,
   KUnit `not ok`, call traces, RCU stalls, lockups, hung tasks, OOM, and
   memory-corruption patterns.

## Battery

`quick` mode runs, in order:

- `cpureport` — affinity/sysconf CPU visibility;
- `forkexec` — 500 rounds × width 2 = 1000 child processes, half execing
  `/bin/busybox true`, with exact wait-status validation;
- `mmapchurn` — 1500 variable anonymous mappings with sampled data integrity,
  `mprotect`, `mremap`, and `munmap` (about 102 MiB of mapping traffic);
- `pipeping` — 32 concurrent parent/child pipe rounds, 4 MiB total, byte-exact
  data verification;
- `signalping` — 400 synchronous SIGUSR1 round trips plus a SIGUSR2 shutdown;
- `clocknanosleep` — direct raw syscall relative sleep, negative argument
  validation, and near-future/expired `TIMER_ABSTIME` checks;
- `timerchurn` — 700 `nanosleep(250us)` iterations with monotonicity and broad
  low-resolution timing bounds;
- `tmpfsio` — patterned write/rename/read/hash/unlink files, 160 empty-file
  create/delete cycles, and sparse-file hole/data verification;
- `procscan` — deep `/proc`/`sys` traversal when those filesystems exist;
- `mempressure` — two rounds split between anonymous memory and tiny-tmpfs file
  data at roughly 60% of guest RAM, with byte verification and release;
- `schedyield` — four children plus parent atomically incrementing shared
  anonymous memory while yielding; exact final count required;
- `schedmutex` — pthread mutex/futex contention when futex is configured.

`soak` mode runs `mixedsoak`.  In the current no-futex configuration it uses a
process-based implementation: concurrent mmap, filesystem, syscall, and two
shared-memory/yield workers while the parent continuously fork/execs and runs
pipe rounds.  If futex is available in a future configuration the harness can
select the pthread implementation instead.

`probe` mode runs one helper test selected by `STRESS_PROBE` and is intended
for minimal reproductions.

## Configuration ceilings discovered

These are properties of the small validation config, not automatically kernel
defects:

- `CONFIG_PROC_FS` and `CONFIG_SYSFS` are unset; `/proc` and `/sys` mounts fail
  and `procscan` is skipped.  No procfs/sysfs/kernfs runtime conclusion is
  claimed.
- `CONFIG_FUTEX` is unset; pthread mutex testing is skipped.  The process-based
  scheduler/shared-memory and mixed-soak paths are the relevant concurrency
  evidence for this kernel.
- `CONFIG_ADVISE_SYSCALLS` is unset; `madvise` returns `ENOSYS`.  Memory
  pressure still exercises mmap population/verification/unmap and tiny-tmpfs
  allocation, but not `MADV_DONTNEED` semantics.
- `CONFIG_POSIX_TIMERS` and `CONFIG_HIGH_RES_TIMERS` are unset and `HZ=250`.
  Consequently the active clock implementation is `kernel/time/posix-stubs`;
  ordinary `nanosleep` rounds to approximately 4 ms.  The 700 × 250us timer
  run totaling about 2.8 seconds is therefore expected low-resolution behavior,
  not a timing failure.
- `CONFIG_SHMEM` is unset, but upstream's tiny-shmem/ramfs-backed registration
  is present in this configuration and accepts tmpfs mounts.  The filesystem
  workload is therefore real tiny-tmpfs/ramfs-backed coverage, not full
  swap-backed shmem coverage.  There is no block-device writeback or swap
  reclaim coverage.

## Pre-repair result matrix

Machine-readable forms are in `run-summary.tsv` and `test-matrix.tsv`.

| run | requested SMP | activated CPUs | userspace verdict | kernel-log audit |
|---|---:|---:|---|---|
| quick-smp1 | 1 | 1 | FAIL only on `clocknanosleep` | 88 suites, 651/651 pass-equivalent totals, zero scanned anomalies |
| quick-smp2 | 2 | 2 | FAIL only on `clocknanosleep` | same zero-anomaly result |
| quick-smp4 | 4 | 2 | FAIL only on `clocknanosleep` | same zero-anomaly result |
| soak240-smp2 | 2 | 2 | PASS | same zero-anomaly result |
| repro-clocknanosleep-prefix | 2 | 2 | deterministic FAIL on probe | same zero-anomaly result |

The `-smp 4` row is not a four-CPU execution claim: the kernel is compiled with
`CONFIG_NR_CPUS=2`, and both kernel log and userspace affinity report two
activated/visible CPUs.  It is still useful coverage that exposing extra vCPUs
does not perturb the capped kernel.

### Quick-battery outcomes common to SMP 1/2/4

Unless otherwise noted every row passed at all three levels:

- cpureport, forkexec (1000 children/500 execs), mmapchurn, pipeping,
  signalping, timerchurn, tmpfsio, mempressure, and schedyield: PASS;
- clocknanosleep: deterministic FAIL, `error=14` (`EFAULT`);
- procscan: SKIP, procfs unavailable in config;
- schedmutex: SKIP, futex unavailable in config.

No data-corruption mismatch, unexpected wait status, pipe byte error, signal
loss, monotonic-time regression, filesystem hash error, allocator failure, or
shared-counter loss was observed.

### 240-second mixed soak

`mixedsoak` completed `elapsed_ms=240007` with zero worker errors:

- `mmap_ops=16254523`
- `file_ops=1765274`
- `syscall_ops=3839040`
- `sched_ops=8633045`
- `forks=57404`
- `pipes=2870`

The kernel log remained free of panic, BUG, WARNING, Oops, KUnit failure, call
traces, RCU stalls, hung tasks, lockups, OOM, and scanned corruption patterns.
This is the first evidence that large parts of the migration population survive
sustained concurrent syscall/MM/filesystem/scheduler load, but it is not proof
of subsystem-wide correctness: procfs/sysfs, futexes, high-resolution timers,
writeback, networking, block I/O, fault injection, lockdep, and intentional OOM
remain outside this config/run.

## Finding: `clock_nanosleep` syscall argument transcription reversal

### Minimal reproduction

Command used for the archived probe:

```sh
STRESS_PROBE=clocknanosleep \
  tools/run_stress_qemu.sh \
  /home/nixon/kernel-build-env/build/arch/x86/boot/bzImage \
  /tmp/repro.log 70 512 2 probe
```

Deterministic userspace evidence:

```text
STRESS_BEGIN clocknanosleep
STRESS_FAIL clocknanosleep reason=syscall_error error=14
STRESS_END clocknanosleep rc=1
```

The probe is one valid relative sleep:
`clock_nanosleep(CLOCK_MONOTONIC, 0, {0, 1000000}, NULL)`.  Error 14 is
`EFAULT`.  The same battery's direct `SYS_nanosleep` loop passes, including
correct low-resolution sleep behavior, so the failure is specific to the
`clock_nanosleep` stub wrapper rather than a total inability to sleep or a
broken hrtimer core.

### Root cause

Upstream `kernel/time/posix-stubs.c` defines:

```c
SYSCALL_DEFINE4(clock_nanosleep,
        const clockid_t, which_clock, int, flags,
        const struct __kernel_timespec __user *, rqtp,
        struct __kernel_timespec __user *, rmtp)
```

The x86-64 syscall wrapper ABI maps arguments to `rdi, rsi, rdx, r10` in that
order (`arch/x86/include/asm/syscall_wrapper.h`, especially the comment and
`SC_X86_64_REGS_TO_ARGS`).  Therefore the correct extraction is:

- `which_clock = regs->di`
- `flags = regs->si`
- `rqtp = regs->dx`
- `rmtp = regs->r10`

The genuine-source artifact instead has, at pre-repair
`kernel-rust/kernel/time/posix-stubs.c.rs:168-171` and identically in the
integrated tree copy:

```rust
let which_clock = (*regs).di as c_int;
let flags = (*regs).dx as c_int;
let rqtp = (*regs).si as *const bindings::__kernel_timespec;
let mut rmtp = (*regs).r10 as *mut bindings::__kernel_timespec;
```

`flags` and `rqtp` are reversed.  For the valid relative call `flags` is zero,
so the kernel treats user address zero as the timespec pointer and
`get_timespec64` correctly returns `-EFAULT`.  This is not a user-memory
isolation bug; it is deterministic wrong-argument transcription before the
hrtimer logic is reached.  The minimal correction is exactly:

```rust
let flags = (*regs).si as c_int;
let rqtp = (*regs).dx as *const bindings::__kernel_timespec;
```

Classification: genuine source-level transcription divergence from upstream
argument semantics.  It is not a corrupt-oracle inheritance case and not a
layout defect.  The existing interface-oracle match cannot catch it because the
exported symbol and external interface are correct; boot+KUnit did not exercise
this userspace syscall.  This is precisely the class of defect the runtime
battery was intended to expose.

## Repair and post-repair validation

The mission's one trivially-localized kernel repair was applied after the
baseline evidence above: in `kernel-rust/kernel/time/posix-stubs.c.rs`, only
the two reversed operand sources were changed so `flags` reads `regs->si` and
`rqtp` reads `regs->dx`.  The canonical artifact and integrated copy now have
sha256 `7bfc330cb111d902b42dcc3dbdf53cedc0438f25a97bfc67172d41130e631f4d`;
`data/current-verified-manifest.json` was updated for that artifact.  The
rebuilt bzImage under test has sha256
`24f1da684a0620678cf7af4a0eafdc5516ee7c11f66ed1d22ff35d67b16fbe51`.

Repair-gate evidence is in `posix-stubs-fix-evidence.txt` and
`posix-stubs-register-diff.txt`:

- standalone genuine-port compile is clean with rustc 1.100.1;
- the pristine/Rust interface oracle still matches exactly (4 defined symbols
  on each side, no missing/extra symbols or binding mismatches);
- the integrated rebuild completes with the pre-existing benign objtool
  duplicate-annotation skip as the only warning line;
- objdump shows the precise intended instruction change: pre-repair loaded
  `pt_regs+0x60` (`dx`) as the flags operand and `pt_regs+0x68` (`si`) as the
  timespec pointer, while post-repair loads `+0x68` then `+0x60` in the correct
  roles.  `r10` extraction was already correct and unchanged;
- a full manifest hash consistency check covers all 26,666 artifact rows with
  zero mismatches (`manifest-hash-check.txt`).

### Systematic register-decode audit

Because this defect was an argument-order transcription error, the audit was
generalized rather than treating the one-line repair as sufficient.  The new
`tools/audit_syscall_reg_decode.py` scans the tree for actual handwritten
`fn __x64_sys_*` definitions and compares their first decode order against a
fail-closed upstream-prototype table.  It handles both typed `(*regs).di`
accesses and the object-verified raw-offset style used by `listns`.

Results:

- tree scan finds 19 handwritten native x86-64 syscall wrapper definitions in
  8 files (`syscall-wrapper-population.txt`);
- post-repair all 19 pass: `syscall-reg-audit-postfix.txt`;
- a negative control using the archived pre-repair posix-stubs source fails
  exactly and only at clock_nanosleep with expected `di,si,dx,r10` versus
  observed `di,dx,si,r10` (`syscall-reg-audit-prefix-negative.txt`).

This is a static regression net for the specific register-order class, not a
replacement for runtime syscall validation.  Byte-exact transcription artifacts
are outside its scope because their instruction bytes/relocations are already
oracle-verified rather than handwritten decode logic.

### Post-repair runtime matrix

Machine-readable forms are `postfix-run-summary.tsv` and
`postfix-test-matrix.tsv`; the pre-enhancement quick matrix and soak timeline
is `postfix-matrix-timeline.txt`.

| run | requested SMP | activated CPUs | userspace verdict | kernel-log audit |
|---|---:|---:|---|---|
| postfix-quick-smp1 | 1 | 1 | PASS | 88 suites, 651 pass / 0 fail / 7 skip, zero scanned anomalies |
| postfix-quick-smp2 | 2 | 2 | PASS | same zero-anomaly result |
| postfix-quick-smp4 | 4 | 2 | PASS | same zero-anomaly result; NR_CPUS cap still explicit |
| postfix-soak240-smp2 | 2 | 2 | PASS | same zero-anomaly result |
| repro-clocknanosleep-postfix-raw2 | 2 | 2 | PASS | same zero-anomaly result |
| postfix-final-quick-smp2 | 2 | 2 | PASS | same zero-anomaly result |

The first three quick rows ran immediately after the kernel repair with the
original positive clock probe.  The stress helper was then strengthened to use
`syscall(SYS_clock_nanosleep, ...)` directly and check three negative cases
(NULL request -> `EFAULT`, invalid nanoseconds -> `EINVAL`, unsupported clock
-> `EINVAL`), near-future `TIMER_ABSTIME`, and already-expired `TIMER_ABSTIME`.
`repro-clocknanosleep-postfix-raw2` and the final full quick battery both pass
that stronger contract:

```text
STRESS_PASS clocknanosleep syscall=raw clock=CLOCK_MONOTONIC sleep_ns=1000000 negative_cases=3 abstime=pass expired_abstime=pass
```

The post-repair 240-second process-based mixed soak completed
`elapsed_ms=240004` with zero errors:

- `mmap_ops=16029568`
- `file_ops=1733692`
- `syscall_ops=3839296`
- `sched_ops=4351960`
- `forks=57327`
- `pipes=2866`

Operation counts are workload throughput witnesses, not performance benchmark
claims; they vary with host scheduling.  The important validation result is
zero userspace data/status errors and zero scanned kernel defects across the
entire post-repair matrix.

One harness-development false start is deliberately not archived as a kernel
result: an intermediate version of the raw probe incorrectly assumed that
glibc's `syscall(2)` returns kernel-negative errno values.  It actually
normalizes errors to `-1` plus `errno`; that harness bug was corrected before
the archived raw probe.  It is mentioned here only to prevent misinterpreting
temporary `/tmp` artifacts, which are not evidence of a kernel regression.

## Recommended next extensions

Highest-value additions not covered by this first battery:

1. syscall differential/probe matrix for handwritten `__x64_sys_*` wrappers,
   especially multi-argument syscalls where register order cannot be checked by
   an interface-only oracle;
2. a config-expanded validation kernel with procfs/sysfs, futex,
   advise syscalls, high-resolution timers, lockdep/KASAN/UBSAN where feasible;
3. file-backed/shared mmap, `msync`, partial-unmap/mremap growth patterns, and
   page-fault-driven demand-zero/populate verification;
4. block-backed filesystem/writeback/reclaim testing with a small virtio or
   IDE scratch disk, plus controlled swap/OOM in a child process;
5. networking if enabled, io_uring/epoll/eventfd/timerfd, clone namespaces,
   ptrace, seccomp, and robustness/failure-path probes;
6. SMP scaling on a `CONFIG_NR_CPUS>2` build, CPU hotplug if supported,
   scheduler migration/affinity measurements, and lockdep-enabled contention;
7. intentional memory-pressure near-OOM with a harness distinction between a
   correct child OOM kill and a kernel defect;
8. long multi-hour soaks and reboot-loop longevity after targeted defects are
   fixed.
