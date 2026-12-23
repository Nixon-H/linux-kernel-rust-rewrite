# Batch 0167 — lib/tests/seq_buf_kunit.c migration evidence

## Scope
- `lib/tests/seq_buf_kunit.c` (416 lines, 13 KUnit tests) migrated; canonical artifact `kernel-rust/lib/tests/seq_buf_kunit.c.rs`.
- Config `CONFIG_SEQ_BUF_KUNIT_TEST` already `=y`. Target (seq_buf) already migrated; suite validates it plus the header inline layer transcribed into the artifact.

## Validation
- Object compile: RC=0 zero warnings on first compile after desk-check corrections (KERN_INFO is SOH+"6" not \x06; console static-mut not const-evaluable — transcribed as kernel allocation with equivalent lifetime guarantees; kernel c_char=u8 cast discipline).
- Full build RC=0; no new batch-attributable warnings.
- QEMU/KUnit boot validation: **13/13 pass** — init/declare/clear/puts/puts-overflow/putc/pop/printf/printf-overflow/get-buf-commit/putmem-hex/putmem-hex-overflow/do-printk. The do_printk test exercises live console registration end-to-end (boot log shows `legacy console [sbufcap-1] enabled/disabled`), with variadic seq_buf_printf calls through the migrated implementation.
- Zero `not ok` whole boot; zero panic/BUG/WARN; 671 pass lines; no regressions.

## Transcription adaptations (documented in artifact headers)
- seq_buf inline helpers transcribed as direct Rust equivalents (BUG_ON/WARN_ON compile out exactly as upstream under this config).
- Capture console transcribed as kernel allocation held across registrations and freed after final unregister — same object-lifetime guarantee as upstream's static storage.
- KERN_SOH-prefixed printk level byte string transcribed exactly.
- Atomic counters replace static-mutable test counters (console callbacks can arrive from any CPU).
