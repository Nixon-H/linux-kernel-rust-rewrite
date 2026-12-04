# Rust Migration Roadmap

## Prioritisation model

Components are ranked by security impact, memory-safety benefit, dependency complexity, test coverage, migration feasibility, performance risk, and architecture coupling.

## Phase 1 — discovery

- Index upstream source and subsystem/language coverage.
- Build architecture and dependency inventories.
- Retrieve kernel CVE and syzbot inventories.
- Separate historical fixed defects from outstanding reports.
- Identify migration blockers and interface contracts.

## Phase 2 — foundation

- Establish reusable `no_std` Rust primitives.
- Keep initial primitives dependency-free and unsafe-free where possible.
- Define error, ownership, lifetime, locking, reference lifetime, and FFI conventions.
- Add host-side unit tests before kernel integration.
- Prepare Rust-for-Linux integration experiments.

Current implementation evidence: CRC4, CRC7, CRC8, CRC16, CRC ITU-T, CRC-CCITT, CRC single-byte helpers, and gcd leaf implementations are unconditionally implemented in Rust behind upstream C ABIs and validated in QEMU/KUnit. Optional C fallback implementations have been removed for these routines. These remain leaf-component migrations, not complete subsystem migrations; thin C ABI shims and exported CRC data-table ABI objects remain.

## Phase 3 — leaf-component migration

Initial candidate classes, in order:

1. fixed-size bit and id allocators in `lib/` and allocator-adjacent code;
2. simple FIFO/queue and intrusive-list-adjacent abstractions;
3. checksum/parsing helpers with deterministic inputs;
4. small driver utility libraries;
5. filesystem parser-adjacent helpers;
6. network packet parser helpers.

Each migration requires an interface map, ownership design, regression tests, comparison with C behaviour, benchmarks, and a documented rollback path.

## Phase 4 — subsystem migration

Only after leaf components are proven: memory-management helper layers, block-layer utilities, VFS-adjacent components, network protocol helpers, driver-framework components, security-policy parsers, and virtualisation helpers.

## Phase 5 — core redesign

Core scheduling, interrupt, memory-management, locking, and architecture-specific paths require formal interface analysis and extensive validation. They must not be mechanically translated.

## Migration acceptance gates

A component can be called migrated only when:

- implementation logic is in Rust, not merely wrapped C;
- public invariants are encoded in types or documented preconditions;
- unsafe blocks are absent or individually justified;
- regression tests pass;
- relevant sanitizers/fuzzers run where available;
- ABI behaviour matches baseline;
- performance is measured and regressions explained;
- remaining C boundary is explicit.
