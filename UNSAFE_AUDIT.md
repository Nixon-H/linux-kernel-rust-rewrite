# Unsafe Audit

## Repository-owned Rust

`crates/kernel-core` uses `#![forbid(unsafe_code)]`; it currently contains no unsafe blocks or unsafe abstractions.

## Upstream Linux Rust baseline

The initial lexical scan found 4,397 occurrences of the token `unsafe` across 477 Rust files in upstream Linux 7.3.7. This is an indicator count, not an audit result: one token may represent a block, function, trait, impl, comment-like contextual text, or multiple operations, and it does not measure soundness.

## Required audit standard

Every unavoidable unsafe implementation must document necessity, ownership, lifetimes, aliasing, concurrency assumptions, safety invariants, FFI contracts, failure behaviour, and tests. Unsafe code must not be introduced merely to bypass type-system design work.

## Outstanding work

No upstream unsafe block has yet been semantically audited. The next tooling milestone is to parse Rust syntax rather than count lexical tokens, group unsafe operations by abstraction boundary, and prioritize FFI and concurrency boundaries.

## CRC8 FFI boundary update

The migrated CRC8 implementation contains three small `unsafe extern "C"` FFI boundary functions. Each converts caller-owned raw pointers into bounded Rust slices or fixed-size table references at the FFI edge under documented C ABI contracts; the table generation and checksum logic themselves remain safe Rust. These boundary functions are compile-time signature-checked by Rust-for-Linux `#[export]` and were validated through the in-kernel C KUnit harness under QEMU.
