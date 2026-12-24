# Batch 0195b — kernel/irq/spurious.c evidence

The spurious-interrupt detection state machine — completes the irq
flow-handling core pair with batch-0195a's handle.c. note_interrupt executes
for EVERY interrupt at boot — maximum validation teeth.

## Scope

- try_one_irq/misrouted_irq/poll_spurious_irqs: the misrouted-irq recovery
  polling machinery with DEFINE_TIMER static exact composition
  (TIMER_ENTRY_STATIC poison sentinel 0xdead000000000300 config-verified)
- bad_action_ret/__report_bad_irq/report_bad_irq: the diagnostic chain with
  embedded per-site static count
- try_misrouted_irq/note_interrupt: the full spurious-detection state
  machine — SPURIOUS_DEFERRED bit-31 logic, threaded-handler deferral,
  99900/100000 threshold, IRQ kill path
- noirqdebug/irqfixup/irqpoll boot params (.init.setup exact) and
  module_param emissions (noirqdebug bool, irqfixup int) with full modinfo

## New infrastructure — kernel-wide reusable

- **module_param emission**: first-ever kernel_param structs in Rust —
  __param section, bindgen-exact layout, param_ops externs, modinfo
  .modinfo entries (parmtype + parm desc). KBUILD_MODNAME string adaptation
  documented: object renamed spurious_rust.o but parameter naming hardcoded
  upstream-exact ("spurious.xxx") because the semantic is the string
- **timer machinery**: first DEFINE_TIMER static — poison-sentinel hlist
  entry, exact field composition; mod_timer/jiffies consumption pattern
- time_after signed-wrap comparison composition documented
- jiffies volatile-access pattern

## Harness/self-review caught defects

1. misrouted_irq/poll iteration indexing initially botched (i-1 arithmetic
   mess) — caught in self-review BEFORE compile; rewritten to exact
   macro-expansion structure (i/desc advance together, null-skips)
2. kernel-ffi type divergence: c_ulong=isize-ish usize, c_char=u8 in kernel
   — core::ffi types diverge; fixed to kernel::ffi imports (established
   artifact convention)
3. Rust duplicate-definition: C-style forward declaration unnecessary
4. string array lengths hand-miscounted — caught by automated length check
5. poll_spurious_irqs early-exit path control flow — verified against
   upstream goto-out semantics (atomic_dec + mod_timer on BOTH paths)

## RAII adaptation — documented

try_one_irq's guard(raw_spinlock) body has FOUR early returns — transcribed
as pointwise unlock-before-each-return (exact lock-pairing semantics).
Single-exit restructuring rejected: would alter control-flow shape.
__report_bad_irq uses raw_spin_lock_irqsave/restore with explicit flags
local — exact pairing.

## Validation design

note_interrupt runs for every interrupt at boot. The state machine's
deferral logic is exercised by threaded handlers in the boot workload.
Zero-tolerance adverse lines: "nobody cared", "Disabling IRQ", "bogus
return value", "long duration", misrouted-irq reports.

## Stage-3 review results — expansion-chain verification complete

**spurious.c (batch 0196)**: PASS
- Volatile-access audit: exactly 2 READ_ONCE points upstream, both volatile
  in transcription; istate |=/&= manipulations plain upstream, plain in
  transcription; jiffies volatile throughout
- note_interrupt ordering verified statement-by-statement against upstream:
  unhandled-count reset/increment, time_after signed-wrap composition,
  misrouted subtraction before threshold check, irq_count increment →
  early-return → reset ordering, kill-path sequence exact
- for_each_irq_desc iteration: macro-expansion structure exact (i/desc
  advance together, null-skip else-guard, one-shot outer loop)

**handle.c (batch 0195a) retroactive review**: PASS
- __handle_irq_event_percpu control flow verified: switch-case break
  semantics correctly transcribed as if/else (warn_no_thread breaks before
  __irq_wake_thread — transcription equivalent); retval bitwise-or
  accumulation of RAW res exact; loop traversal exact
- WARN_ONCE polarity verified: shim returns true when irqs enabled,
  print-once/condition-always semantics exact
- static_branch composition: key starts disabled, runtime-patched enable,
  else-path boot behavior validated by 1231/0 boot
