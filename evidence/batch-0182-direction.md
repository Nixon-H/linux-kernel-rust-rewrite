# Batch 0182 direction — vsprintf.c migration (the printf/scanf engine)

## Inventory finding (banked)
vsprintf.c is NOT migrated — only kasprintf.c wrappers are. PRINTF_KUNIT_TEST=y
and SCANF_KUNIT_TEST=m are enabled in the validation config but currently
validate the C implementation — circular. Migrating vsprintf.c converts two
already-enabled comprehensive test suites into genuine validation of the
migration, kernel-wide. This is the highest-validation-value remaining lib file.

## Scale and shape
- 3750 lines containing BOTH the printf engine AND the scanf engine (sscanf
  family shares the file upstream). One batch covers both validation suites.
- ~155 function definitions, 16 EXPORT_SYMBOL entries.
- Internal structure: simple_strntoull/strtoll parsers, number-formatting core
  (put_dec machinery), format specifier dispatch (format_decode), string/hex/
  address families, the %p extension zoo, vsscanf/kstrtoX conversion paths.

## Dependency surface (mapped categories)
- %pD/%pD dentry/file names: dentry_name/file_dentry_name — small name-field
  extraction over dcache structures (d_in_lookup etc.)
- %pblk bdev_name, %pU uuid/guid, %pen netdev_bits, %pC clk, %pOF device_node,
  %pfw fwnode — cross-subsystem struct field extraction, mechanically simple
  but requires exact struct layouts (bindgen availability TBD per category)
- kallsyms/sprint_symbol for %pS/%ps symbol resolution
- The core formatting machinery itself is self-contained arithmetic/string logic.

## Execution guidance for next session
1. Read the full upstream file once end-to-end, catalog the %p dispatch table
   completely (the specifier matrix is the dependency checklist).
2. Resolve bindgen availability for each dependency struct/symbol.
3. Transcribe in file order — the file is already dependency-ordered
   (parsers, primitives, families, dispatch).
4. printf_kunit + scanf_kunit both validate. Both KUnit suites already wired
   as .o targets — bitops-style Makefile swap + artifact, configs already on.
5. printf validation is HIGHEST sensitivity: printk powers every boot log
   line — defects are immediately visible in boot output. The harness is
   validation-of-record but boot-log sanity is a free cross-check.
