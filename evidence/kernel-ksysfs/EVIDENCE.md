# kernel/ksysfs.c — batch 0217 evidence

## Scope
kernel/ksysfs.c (246 lines): /sys/kernel attribute infrastructure.
One EXPORT_SYMBOL_GPL (kernel_kobj). Compiled unconditionally.

## THE central finding — CONFIG_SYSFS unset collapse
CONFIG_SYSFS is UNSET. The pristine object (2088 bytes) disassembled
before transcription; the compile-time collapse is total:
- sysfs_create_group/create_bin_file/remove_group are zero-stub inlines
- ALL attribute tables, show/store functions, notes bin-attribute writes
  (dead stores), linker-symbol arithmetic garbage-collect
- defined symbols surviving: kernel_kobj, ksysfs_init, rcu_expedited,
  rcu_normal — nothing else
- undefined: kobject_create_and_add, _printk — nothing else
- kobject_put absent: sysfs_create_group's error return is constant-0,
  making `goto kset_exit` dead — the only surviving error path is
  `!kernel_kobj` straight to pr_err. Object-verified control flow.

## Config-dead surface documented (not transcribed)
The upstream file is mostly sysfs attribute machinery: uevent_seqnum,
cpu_byteorder, address_bits, fscaps, rcu_expedited/normal show/store
with sysfs_emit/kstrtoint compositions, uevent_helper (UEVENT_HELPER
unset), profiling (PROFILING unset), vmcoreinfo (VMCORE_INFO unset),
the notes binary attribute with __start_notes/__stop_notes linker
symbols, and the kernel_attrs/group tables. All compile out in this
config. Transcribing them would be unverifiable dead weight — Rust
cfg-gated transcription requires the unbanked kobj_attribute/sysfs_emit
machinery and produces zero testable emission. If a future config flip
or consumer requires it, the exact upstream structure is preserved in
pristine-7.3.7 and this document records the collapse chain.

## Object verification results
- Undefined symbols: IDENTICAL (kobject_create_and_add, _printk)
- .bss: 0x10 both (kernel_kobj 8 + rcu_expedited 4 + rcu_normal 4)
- .export_symbol: identical 0x10 with GPL license record
- .rodata.str1.1: byte-identical layout (kernel\0 then \x013failed...)
  — the KERN_ERR prefix composition (KERN_SOH "3") caught in review
  and corrected to the banked dma.c pattern
- .init.text: pristine 0x30 vs rust 0x35 — documented tolerance: Rust
  zeroes AL for the variadic _printk call (ABI-correct; clang's tail
  call passes through entry-state AL) plus stack-frame alignment.
  Control-flow shape instruction-identical otherwise.
- ksysfs_init placement in .init.text verified both objects.

## Systematic find — SYS-EXPORT-ADDRESSABLE
upstream EXPORT_SYMBOL* emits __ADDRESSABLE(sym) (.discard.addressable
section entry) with every export; the banked macros don't reproduce it.
Zero runtime impact (linker-discarded; the .quad reference already
forces emission). Logged in REMAINING_ISSUES with macro-extension path.

## pr_err composition
KERN_ERR = KERN_SOH("x01") + "3" concatenated at compile time —
transcribed as the banked literal prefix pattern.
