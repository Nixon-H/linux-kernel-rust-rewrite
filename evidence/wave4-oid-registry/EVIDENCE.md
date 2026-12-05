# Wave-4 OID registry migration evidence

## Scope

- Deleted `lib/oid_registry.c` and replaced it with `lib/oid_registry_rust.rs`.
- Makefile wiring: `obj-$(CONFIG_OID_REGISTRY) += oid_registry_rust.o`.
- Exports preserved exactly: `look_up_OID`, `parse_OID`, `sprint_oid`
  (`EXPORT_SYMBOL_GPL` in C, `export_c_symbol_gpl!` in Rust).
- No C fallback, shim or `snprintf` delegation: the OID text formatter is
  implemented in Rust with snprintf-compatible truncation/NUL/return semantics.

## Artifact identity

| Artifact | SHA256 |
| --- | --- |
| `kernel-rust/lib/oid_registry.c.rs` | `8b6c4645cf693f66ce144c6152c8561be0ed6741a7059ab9cbca73f5ee3a793f` |
| tested `lib/oid_registry_rust.rs` (byte-identical) | `8b6c4645cf693f66ce144c6152c8561be0ed6741a7059ab9cbca73f5ee3a793f` |
| `kernel-integration/linux-7.3.7/0118-oid-registry-rust.patch` | `5e1bc3a02d802df14184b2a900fa265c0d3edc36dcfc2f8f183628ccd6c7a8ac` |

`reconstruction.diff` is zero bytes: applying patch 0118 reproduces the Rust source
and the Makefile exactly and removes the C file.

## Data-table equivalence

The C file includes `oid_registry_data.c`, generated at build time by
`lib/build_OID_registry` from `include/linux/oid_registry.h`. The Rust port embeds
the equivalent content bytes and rebuilds the index/search table at compile time.

- Ran the real generator on this tree's header and parsed its 106 OID encodings.
- Compared all 106 Rust `OID_ENCODINGS` entries against the generated C bytes:
  **0 mismatches**, same order, same total length (762 bytes).
- The hash function, `(hash, length, reverse-byte)` ordering and reverse binary
  search mirror the C implementation; the search table is built by const insertion
  sort with the same comparator.
- Reconstructed the Rust search-table ordering independently in Python and compared
  it to the generator's `oid_search_table`: **106/106 entries identical** (hash and
  OID index, same order, 0 mismatches).

## Build

- Kernel 7.3.7, x86_64, ClangBuiltLinux clang 23.1.7, rustc 1.100.1.
- Final build: `BUILD_EXIT=0`, `grep -c "warning:"` = 0; `bzImage` #101.
- `CONFIG_OID_REGISTRY` is unset in this minimal config, so the object was
  force-linked `obj-y` for the gate; the production patch keeps the real
  `obj-$(CONFIG_OID_REGISTRY)` composite wiring.
- The enum-value constants are private and complete; `#![allow(dead_code)]` is
  intentional for the unused table entries, with the reason documented in the file.

## Audit correction

Tinsel found one real Rust-specific UB: with `datasize == 0` the initial
`v.add(datasize)` was formed on a possibly NULL pointer before the empty check.
The function now returns `-EBADMSG` (and writes `"(bad)"`) before forming the end
pointer. The build was repeated (#101) and the suite re-run clean. The audit's other
two points (truncated final arc on `-ENOBUFS`, `int` return overflow) match the C
implementation's own snprintf/signed-int behavior and were not changed. The raw
Tinsel output is in `audit/oid.tinsel.md`.

## Runtime / KUnit

QEMU boot at `-smp 2`, KVM, `kunit.enable=1`,
`kunit.filter_glob=rust_oid_registry`:

```
# rust_oid_registry: pass:3 fail:0 skip:0 total:3
ok 1 rust_oid_registry
INITRAMFS_TESTS_COMPLETE
```

Tests: SHA-256 OID round-trip (`look_up_OID`, `parse_OID`, `sprint_oid` giving
`2.16.840.1.101.3.4.2.1`), malformed/truncated/wrong-tag/wrong-length rejection with
`-EBADMSG`, and lookup hit/miss (`OID__NR`).

## Export matrix

`nm vmlinux` shows `__ksymtab_look_up_OID`, `__ksymtab_parse_OID`,
`__ksymtab_sprint_oid` and the corresponding `T` symbols. No `oid_registry.o` C
object is linked.

## Not claimed

- No 32-bit/non-x86 build.
- No consumer stress through X.509/asymmetric-key parsing.
- The `CONFIG_OID_REGISTRY=y/m` composite path was not exercised (forced builtin).
- `sprint_oid` is tested for the normal and error paths above, not exhaustively
  fuzzed for every buffer size.
