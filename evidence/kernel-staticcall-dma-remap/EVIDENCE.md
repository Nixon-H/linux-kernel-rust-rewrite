# Batch 0201 — kernel/static_call.c + kernel/dma.c + kernel/dma/remap.c

## Scope

Three-file batch: static-call return trampoline, the legacy ISA DMA
channel allocator, and the dma-coherent remap helpers.

## Composition resolutions

- xchg(ptr,v) = arch_xchg = the SAME primitive atomic_xchg wraps
  (atomic.h/cmpxchg.h chain-verified); atomic_t layout offset-0 makes the
  established rust_helper_atomic_xchg composition-exact — no new shim
- DEFINE_SPINLOCK(dma_spin_lock) zeroed exact — vmlinux BSS-verified
- CONFIG_BUG unset: WARN instances in remap.c collapse to nothing —
  side-effect-free discarded conditions transcribed as no code,
  documented not dropped
- CONFIG_PROC_FS unset: proc_dma section compiles out
- vm_struct layout prefix reconstructed header-exact (opaque in bindgen)
- kvmalloc_objs: established rust_helper_kvmalloc whole-composition shim
  with batch-0193 size_mul saturation in Rust
- KERN_WARNING printk = _printk with "\x014" level-prefix concatenation

## Honest coverage notes

- request_dma/free_dma: legacy ISA DMA — no consumer in the QEMU boot
  workload; linkage+compositional validation only
- dma_common_*_remap: consumed by dma-direct coherent allocation paths —
  potentially boot-active for virtio devices using coherent memory
- __static_call_return0: patch-target trampoline — present in text,
  invocation depends on static-call site patching

## Stage-3 review — PASS

- device_id store ordering after successful xchg verified exact
- pages[i] = page++ postfix-increment exactness (store-then-advance)
- int count → unsigned long sign-extension chain: Rust `as` matches the
  C conversion semantics exactly at both conversion sites
- KERN_WARNING = "\001" "4" prefix concatenation verified against
  kern_levels.h composition
- WARN collapse: side-effect-free discarded conditions — no-code
  transcription is exact, not a reduction
