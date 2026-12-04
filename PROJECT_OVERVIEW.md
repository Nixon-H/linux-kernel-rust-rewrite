# Project Overview

## Mission

Progressively transform Linux into a Rust-first kernel while preserving established functionality, compatibility, performance, hardware support, and operational reliability.

The target is not an arbitrary 100% Rust source-tree percentage. Architecture-specific assembly, hardware interfaces, and transitional C interoperability boundaries may remain where technically justified. The meaningful objective is demonstrable memory safety, concurrency safety, correctness, maintainability, and compatibility.

## Scope

The programme covers core kernel execution, memory management, block/storage, filesystems, networking, device drivers, security, virtualisation, architecture support, build infrastructure, testing, fuzzing, benchmarks, defect remediation, and continuous maintenance.

## Current phase

**Phase 1/2 checkpoint:** discovery automation and Rust foundation established. No Linux subsystem is yet claimed migrated.

Completed in this checkpoint:

- upstream Linux 7.3.7 source acquisition;
- Linux kernel public CVE repository acquisition;
- syzbot upstream inventory acquisition;
- language/subsystem inventory generation;
- machine-readable defect inventory generation;
- first dependency-free `no_std` Rust foundation crate;
- initial unit verification.

## Architectural strategy

1. Keep upstream Linux as an external reproducible baseline.
2. Maintain three defect inventories: historical upstream-fixed, outstanding reported, and newly discovered.
3. Build migration boundaries around well-specified internal interfaces rather than translating directories mechanically.
4. Begin with leaf libraries and synchronous data structures where ownership and lifetime behaviour can be proven locally.
5. Integrate through Rust-for-Linux abstractions once candidate components are validated.
6. Preserve C implementations behind explicit interoperability boundaries until replacement coverage is tested and benchmarked.

## Evidence policy

Status labels must remain distinct: audited, investigated, reproduced, confirmed, implemented, built, tested, verified, upstream-fixed, not applicable, blocked, unresolved. Compilation alone is not completion; a patch alone is not a fix; a Rust wrapper around C is not migration.
