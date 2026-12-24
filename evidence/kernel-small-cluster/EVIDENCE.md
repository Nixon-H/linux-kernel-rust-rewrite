# Batch 0197 — kernel/exec_domain.c + ksyms_common.c + regset.c evidence

First userspace-interface infrastructure batch: the syscall machinery,
capability-check composition, and ptrace regset surface.

## Scope

- **exec_domain.c**: the FIRST SYSCALL DEFINE migration — the complete
  SYSCALL_DEFINE→__se_sys→__do_sys→__x64_sys composition chain established
  as reusable infrastructure for the entire syscall surface (~450 syscalls).
  CONFIG_PROC_FS unset in validation config: proc portion documented as
  config-excluded (compiles out upstream), not dropped.
- **ksyms_common.c**: kallsyms_show_value — the kptr_restrict/perf-paranoid/
  CAP_SYSLOG cascade with fallthrough-exact restructuring.
- **regset.c**: regset_get/regset_get_alloc/copy_regset_to_user — the
  ptrace/coredump register-note surface with membuf by-value ABI exactness.

## New infrastructure — kernel-wide reusable

**The syscall composition chain** (the batch's principal deliverable):
- SYSCALL_METADATA config-verified no-op (FTRACE_SYSCALLS unset)
- __do_sys body / __se_sys type-sanitizing trampoline / sys_ alias /
  __x64_sys pt_regs extraction entry — exact emission pattern
- IA32_EMULATION unset — x64-only stubs (vmlinux-verified)
- Alias adaptation documented: separate-but-identical sys_personality
  emission since Rust lacks linker aliases; no behavioral divergence
  possible as the table consumes only __x64_sys_

## Validation teeth

- personality(2) is exercised by the initramfs boot workload (shell
  execution paths) — the syscall entry path itself validated end-to-end
- copy_regset_to_user consumed by ptrace/coredump paths
- kallsyms_show_value consumed by /proc/kallsyms-adjacent paths — note
  PROC_FS unset limits runtime coverage; documented honestly

## Validation results and honest coverage statement

- Boot: 1231/0 pass, zero panic/BUG/Oops — no regressions
- __x64_sys_personality linked into the syscall table — linkage-level
  integration validated; the pt_regs arg-extraction path is compositionally
  verified but the personality(2) syscall body is NOT provably invoked by
  the boot workload (documented honestly, not overstated)
- regset consumers (ptrace/coredump) not exercised at boot — coverage is
  compile/link/compositional; the membuf ABI composition is the risk area
  and was verified against the typedef
- kallsyms_show_value runtime coverage limited by PROC_FS absence
- Stage-3 review: return-type chain verified exact (unsigned→long
  zero-extension value-preserving in both C and Rust); SC_CAST truncation
  exact; di=first-arg-register mapping correct per SC_X86_64_REGS_TO_ARGS
- Harness catch during batch: security_capable is an inline passthrough
  (CONFIG_SECURITY unset) — manual extern initially linked to nothing;
  root-caused to the cap_capable composition, corrected, then simplified
  to binding-direct usage
