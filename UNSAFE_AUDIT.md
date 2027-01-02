# Unsafe Audit

## Repository-owned Rust

`crates/kernel-core` uses `#![forbid(unsafe_code)]`; it currently contains no unsafe blocks or unsafe abstractions. The `integration/rust-crc8/rust_crc8.rs` kernel module declares `unsafe extern "C"` bindings to the exported `crc8_populate_msb`, `crc8_populate_lsb`, and `crc8` functions; each call site carries a safety comment stating the table/slice validity contract.

## Upstream Linux Rust baseline

The initial lexical scan found 4,397 occurrences of the token `unsafe` across 477 Rust files in upstream Linux 7.3.7. This is an indicator count, not an audit result: one token may represent a block, function, trait, impl, comment-like contextual text, or multiple operations, and it does not measure soundness.

## Required audit standard

Every unavoidable unsafe implementation must document necessity, ownership, lifetimes, aliasing, concurrency assumptions, safety invariants, FFI contracts, failure behaviour, and tests. Unsafe code must not be introduced merely to bypass type-system design work.

## Outstanding work

No upstream unsafe block has yet been semantically audited. The next tooling milestone is to parse Rust syntax rather than count lexical tokens, group unsafe operations by abstraction boundary, and prioritize FFI and concurrency boundaries.
