# Unsafe Audit

## Repository-owned Rust

`crates/kernel-core` uses `#![forbid(unsafe_code)]`; it currently contains no unsafe blocks or unsafe abstractions.

## Upstream Linux Rust baseline

The initial lexical scan found 4,397 occurrences of the token `unsafe` across 477 Rust files in upstream Linux 7.3.7. This is an indicator count, not an audit result: one token may represent a block, function, trait, impl, comment-like contextual text, or multiple operations, and it does not measure soundness.

## Required audit standard

Every unavoidable unsafe implementation must document necessity, ownership, lifetimes, aliasing, concurrency assumptions, safety invariants, FFI contracts, failure behaviour, and tests. Unsafe code must not be introduced merely to bypass type-system design work.

## Outstanding work

No upstream unsafe block has yet been semantically audited. The next tooling milestone is to parse Rust syntax rather than count lexical tokens, group unsafe operations by abstraction boundary, and prioritize FFI and concurrency boundaries.

## 2026-12-04 CRC8 FFI boundary

`kernel-rust/lib/crc/crc8.c.rs` contains three exported C ABI functions. Unsafe operations are limited to constructing Rust slice/array references from raw C pointers. The safety comments document the historical kernel contract: tables must be valid initialized or writable 256-byte regions as appropriate, data must be valid for the supplied length, and a null data pointer is accepted only for zero length. Table generation and checksum logic itself is safe Rust. This audit applies only to the current CRC8 implementation and does not certify any other subsystem.

## 2026-12-04 CRC7/CRC16 FFI boundaries

`kernel-rust/lib/crc/crc7.c.rs` and `kernel-rust/lib/crc/crc16.c.rs` each expose one legacy C ABI function. Unsafe code is limited to constructing a byte slice from the caller-provided raw pointer and length. The checksum loops and lookup-table generation are safe Rust. Safety comments record the inherited C contract: nonzero-length buffers must be readable and stable for the call; null is accepted only for zero length. Rustfmt verification passed for all three current CRC migration files. No broader unsafe audit conclusion is implied.
