# Expedited-RCU runtime crash root cause and repair

Date: 2027-01-02.

## Failing evidence

The first quick SMP2 stress boot of the pre-repair final kernel
(`stress-quick-smp2.kernel.log`) did not complete. It reached 77 KUnit
top-level suites / 603 passing tests, then faulted in PID 16,
`rcu_exp_gp_kthr`:

- `BUG: kernel NULL pointer dereference, address: 0000000000000000`
- `Oops: 0000 [#1] SMP`
- `RIP: 0010:0xffffffff8189674a`, an address inside `.data`, not text
- call tail through `kthread_worker_fn+0x7e/0xb0`
- audit result: `STRESS_AUDIT status=FAIL`, `kernel_anomaly_lines=6`,
  `rcu_stall:0`, KUnit `77/603/0/7/610` because the run stopped early.

The pre-repair standalone localized object is preserved as
`pre-runtimefix-tree.c.o`, sha256
`03c311ccc1b30eb075875fda03361964af82db23544dca6fee7d9fe130f07293`.

## Mechanism

`synchronize_rcu_expedited()` follows upstream by placing `struct
rcu_exp_work rew` on the caller's kernel stack, queueing `rew.rew_work` to
`rcu_exp_gp_kworker`, and then sleeping until the expedited sequence
completes. In C, the function-scope object storage remains reserved for the
whole activation. LLVM's Rust lifetime lowering may end the alloca's live
range after the final source-level use and reuse its bytes for the later
wait-queue entry in the same function.

That is exactly what the pre-repair object did. In
`synchronize_rcu_expedited-prefix.objdump.txt`:

- the frame allocates only `0x30` bytes;
- `rew` starts at `%rsp` and `rew.rew_work` at `%rsp+8`;
- `wait_rcu_exp_gp` is stored at `%rsp+0x18`, the correct `kthread_work.func`
  offset;
- after queueing, the wait-queue entry is initialized at `%rsp` as well
  (`mov %rsp,%r15`), overwriting the queued work item;
- the kthread subsequently executes `call *0x10(%rbx)` in
  `kthread_worker_fn` with a corrupted func pointer, jumping into data.

This is not an upstream algorithmic divergence. It is a Rust/LLVM local
object-lifetime representation hazard in an asynchronous handoff of stack
storage whose C lifetime is lexical function scope.

## Repair

`kernel-rust/kernel/rcu/tree_exp.rs` now keeps a volatile completion-time
read of `rew.rew_s` after `wait_event_sync_exp()` and the `exp_mutex`
unlock. This read is semantically inert: once `sync_exp_work_done()` has
completed, `wait_rcu_exp_gp()` has already copied `rew_s` and neither the
callback nor `kthread_worker_fn` writes the work object. Its purpose is to
preserve the exact C storage lifetime across the asynchronous handoff.

The repaired standalone object is preserved as `../tree.c.o` (compiled as
`/tmp/tree-validate/tree.c.o`), sha256
`07f01ba7496e0d7db095fa7a9b7c20e8bf4fa4c9b8c09c44a9deb3eef1e383ec`.
In `synchronize_rcu_expedited-runtimefix.objdump.txt`:

- the frame allocates `0x60` bytes;
- `rew` occupies `%rsp+0x08..0x37`;
- the wait-queue entry occupies `%rsp+0x38..0x5f`;
- the wait-queue entry no longer overlaps `rew`;
- the final `mov 0x8(%rsp),%rax` after `mutex_unlock` is the volatile
  lifetime anchor.

Sequence logic excludes the theoretical early-completion lifetime escape:
in the queued path `exp_funnel_lock(s)` has already started this expedited
GP and holds `exp_mutex`; only the queued work can drive that GP to the
completed sequence state observed by the waiter. Therefore completion cannot
be observed before the worker has consumed the queued work item.

## Immediate repair validation

The repaired integrated kernel was built as:

- `kernel/rcu/tree_rust.o`: 102784 bytes, sha256
  `267fc2b66dd48130a547ac0bc4616112b4ec25e8bf6e66e9ae062407614e9e50`
- `vmlinux`: 17230880 bytes, sha256
  `803f3f3d95e6ee96e8e8ff2863016153b2d5aecc7fb5e8c20e1d795695eb60ab`
- `arch/x86/boot/bzImage`: 2151424 bytes, sha256
  `4ad7e2eba82f72f32342cb412c3bd483cd55578979bba21fa1a780df53f63d7f`

The first post-repair quick SMP2 stress boot
(`stress-quick-runtimefix-smp2.kernel.log` and `.stress.log`) passed:

```text
STRESS_AUDIT status=PASS qemu_rc=0 elapsed_seconds=36 mode=quick tests_started=11 stress_pass_lines=10 stress_fail_lines=0 stress_skip_lines=4 unique_passed_tests=10 unique_failed_tests=0 battery_complete=1 battery_tests=11 battery_failures=0 initramfs_alive=1 activated_cpus=2 cpureport_affinity=2 cpureport_sysconf=2 cpureport_sysfs_online=unavailable clean_shutdown=1 kernel_anomaly_lines=0
STRESS_AUDIT_KUNIT top_level_ok_suites=88 pass=651 fail=0 skip=7 total=658
STRESS_AUDIT_KERNEL_PATTERNS kernel_panic:0 bug:0 warning:0 oops:0 kunit_not_ok:0 call_trace:0 rip:0 general_protection:0 rcu_stall:0 hung_task:0 soft_lockup:0 hard_lockup:0 null_pointer:0 unable_to_handle:0 oom:0 oom_kill:0 memory_corruption:0
```

This quick-boot result is necessary but not sufficient; final acceptance
uses the separate unshortened 240-second SMP2 soak evidence.
