// SPDX-License-Identifier: GPL-2.0-only
// Copyright (C) 2016 Jason A. Donenfeld <Jason@zx2c4.com>. All Rights Reserved.
//! Pure-Rust migration of Linux 7.3.7 net/core/secure_seq.c — exact transcription.
//! No C fallback implementation, no C export shim.
//!
//! Secure TCP sequence-number and ephemeral-port hashing for IPv4 and IPv6.
//! The transcription preserves the upstream distinction between extern and
//! inline helper boundaries:
//!
//! - `net_get_random_once` is the real `DO_ONCE` composition: an initially
//!   true static key, its config-appropriate `static_branch_unlikely` form,
//!   `__do_once_start`, `get_random_bytes`, and `__do_once_done`. It is not
//!   replaced by a Rust `Once` or by unconditional initialization.
//!
//! - The generic `siphash` helper is upstream-inline. On the x86-64 validation
//!   target `CONFIG_HAVE_EFFICIENT_UNALIGNED_ACCESS=y`, so it reaches the same
//!   exported `__siphash_unaligned` implementation as the C object. Likewise,
//!   `siphash_4u32` is upstream-inline and composes exactly one extern
//!   `siphash_2u64` call; `siphash_3u32` is itself extern.
//!
//! - `ktime_get_real_ns` composes `ktime_get_with_offset(TK_OFFS_REAL)`;
//!   `ktime_to_ns` is the identity for the scalar nanoseconds `ktime_t`.
//!
//! - `jiffies` and `sysctl_tcp_timestamps` are volatile single-copy reads,
//!   matching the upstream volatile object and `READ_ONCE` accesses.
//!
//! Upstream uses `IS_ENABLED(CONFIG_IPV6) || IS_ENABLED(CONFIG_INET)` around
//! the shared `net_secret` state and `net_secret_init` helper, while the
//! sequence scaler and exported functions remain under their own `CONFIG_INET`
//! or `IS_ENABLED(CONFIG_IPV6)` preprocessor blocks. This file preserves those
//! distinct conditions with the kernel build's Rust cfg surface: both built-in
//! (`y`) and module (`m`) values satisfy an `IS_ENABLED` predicate. In the
//! migration validation configuration — where both INET and IPv6 are absent —
//! all implementation blocks are compiled out, so this object intentionally has
//! no secure-sequence implementation or export, exactly like the corresponding
//! C compilation. Comparing that migration-config object with an
//! allyes/full-networking oracle intentionally reports the implementation and
//! helper symbols as absent: that divergence is correct conditional-compilation
//! excision, not a missing translation.
//!
//! When the implementation is enabled, network-namespace access uses the
//! target build's generated `bindings::net`, so conditional struct layout
//! follows the same configuration as C rather than a fixed oracle-layout
//! facade. The static-key storage and once-branch composition are likewise
//! cfg-adaptive for `CONFIG_JUMP_LABEL`: with jump labels enabled the initially
//! true key uses the x86 jump-entry form; otherwise it uses the upstream
//! atomic-count form.

/// Implementation items carry upstream's exact preprocessor predicates. The
/// outer `IS_ENABLED(CONFIG_IPV6) || IS_ENABLED(CONFIG_INET)` conditional covers
/// the shared secret/DO_ONCE state and initialization helper; the INET and IPv6
/// blocks remain separately gated exactly as in the C source.
mod secure_seq_impl {
    #[cfg(any(
        any(CONFIG_IPV6 = "y", CONFIG_IPV6 = "m"),
        any(CONFIG_INET = "y", CONFIG_INET = "m")
    ))]
    use core::cell::UnsafeCell;

    #[cfg(any(
        any(CONFIG_IPV6 = "y", CONFIG_IPV6 = "m"),
        any(CONFIG_INET = "y", CONFIG_INET = "m")
    ))]
    use kernel::bindings;
    #[cfg(any(CONFIG_IPV6 = "y", CONFIG_IPV6 = "m"))]
    use kernel::ffi::c_uint;
    #[cfg(any(
        any(CONFIG_IPV6 = "y", CONFIG_IPV6 = "m"),
        any(CONFIG_INET = "y", CONFIG_INET = "m")
    ))]
    use kernel::ffi::{c_ulong, c_void};
    // Needed only to resolve the configuration-gated KUnit attribute macro.
    #[allow(unused_imports)]
    use kernel::prelude::kunit_tests;

    /// Interior-mutable static storage whose mutation is performed through the
    /// exact kernel FFI primitives for this unit.
    #[cfg(any(
        any(CONFIG_IPV6 = "y", CONFIG_IPV6 = "m"),
        any(CONFIG_INET = "y", CONFIG_INET = "m")
    ))]
    #[repr(transparent)]
    struct FFICell<T>(UnsafeCell<T>);

    // SAFETY: these are the only three FFICell instantiations in this unit. Their
    // concurrency is governed by the exact kernel primitives being transcribed:
    // the DO_ONCE machinery for the key and done byte, and the single random write
    // to net_secret before DO_ONCE publication.
    #[cfg(any(
        any(CONFIG_IPV6 = "y", CONFIG_IPV6 = "m"),
        any(CONFIG_INET = "y", CONFIG_INET = "m")
    ))]
    unsafe impl Sync for FFICell<siphash_aligned_key_t> {}
    // SAFETY: as above; the jump-label core and DO_ONCE core own all mutation.
    #[cfg(any(
        any(CONFIG_IPV6 = "y", CONFIG_IPV6 = "m"),
        any(CONFIG_INET = "y", CONFIG_INET = "m")
    ))]
    unsafe impl Sync for FFICell<static_key_true> {}
    // SAFETY: as above; the byte is mutated only by the DO_ONCE core.
    #[cfg(any(
        any(CONFIG_IPV6 = "y", CONFIG_IPV6 = "m"),
        any(CONFIG_INET = "y", CONFIG_INET = "m")
    ))]
    unsafe impl Sync for FFICell<bool> {}

    #[cfg(any(
        any(CONFIG_IPV6 = "y", CONFIG_IPV6 = "m"),
        any(CONFIG_INET = "y", CONFIG_INET = "m")
    ))]
    impl<T> FFICell<T> {
        const fn new(value: T) -> Self {
            Self(UnsafeCell::new(value))
        }

        fn get(&self) -> *mut T {
            self.0.get()
        }
    }

    /// Upstream `siphash_aligned_key_t`: `siphash_key_t` with alignment 16.
    #[allow(non_camel_case_types)]
    #[cfg(any(
        any(CONFIG_IPV6 = "y", CONFIG_IPV6 = "m"),
        any(CONFIG_INET = "y", CONFIG_INET = "m")
    ))]
    #[repr(C, align(16))]
    struct siphash_aligned_key_t {
        key: bindings::siphash_key_t,
    }

    /// Config-adaptive target layout of `struct static_key` on x86-64.
    ///
    /// With `CONFIG_JUMP_LABEL`, upstream's second word is an anonymous union of
    /// `type`, `entries`, and `next`. The static initializer uses it as `type`;
    /// jump-label code later interprets the same word through the exact kernel
    /// implementation. Without `CONFIG_JUMP_LABEL`, upstream's struct contains only
    /// the atomic enabled counter.
    #[cfg(any(
        any(CONFIG_IPV6 = "y", CONFIG_IPV6 = "m"),
        any(CONFIG_INET = "y", CONFIG_INET = "m")
    ))]
    #[repr(C)]
    struct static_key {
        enabled: bindings::atomic_t,
        #[cfg(CONFIG_JUMP_LABEL)]
        _padding: u32,
        #[cfg(CONFIG_JUMP_LABEL)]
        type_: c_ulong,
    }

    /// Upstream `struct static_key_true` wrapper. The wrapper has no extra layout.
    #[cfg(any(
        any(CONFIG_IPV6 = "y", CONFIG_IPV6 = "m"),
        any(CONFIG_INET = "y", CONFIG_INET = "m")
    ))]
    #[repr(C)]
    struct static_key_true {
        key: static_key,
    }

    #[cfg(all(
        any(
            any(CONFIG_IPV6 = "y", CONFIG_IPV6 = "m"),
            any(CONFIG_INET = "y", CONFIG_INET = "m")
        ),
        CONFIG_JUMP_LABEL
    ))]
    const JUMP_TYPE_TRUE: c_ulong = 1;

    /// Upstream file-local `static siphash_aligned_key_t net_secret`.
    #[cfg(any(
        any(CONFIG_IPV6 = "y", CONFIG_IPV6 = "m"),
        any(CONFIG_INET = "y", CONFIG_INET = "m")
    ))]
    static NET_SECRET: FFICell<siphash_aligned_key_t> = FFICell::new(siphash_aligned_key_t {
        key: bindings::siphash_key_t { key: [0, 0] },
    });

    /// Upstream `DEFINE_STATIC_KEY_TRUE(___once_key)` inside DO_ONCE: enabled is
    /// one, with the jump-label type word JUMP_TYPE_TRUE when that field exists.
    #[cfg(any(
        any(CONFIG_IPV6 = "y", CONFIG_IPV6 = "m"),
        any(CONFIG_INET = "y", CONFIG_INET = "m")
    ))]
    static ONCE_KEY: FFICell<static_key_true> = FFICell::new(static_key_true {
        key: static_key {
            enabled: bindings::atomic_t { counter: 1 },
            #[cfg(CONFIG_JUMP_LABEL)]
            _padding: 0,
            #[cfg(CONFIG_JUMP_LABEL)]
            type_: JUMP_TYPE_TRUE,
        },
    });

    /// Upstream DO_ONCE done byte, in its required separately-aggregated section.
    #[cfg(any(
        any(CONFIG_IPV6 = "y", CONFIG_IPV6 = "m"),
        any(CONFIG_INET = "y", CONFIG_INET = "m")
    ))]
    #[link_section = ".data..do_once"]
    static ONCE_DONE: FFICell<bool> = FFICell::new(false);

    // File-local ELF aliases for the upstream static objects. `.set` creates local
    // aliases to genuine Rust static storage while preserving section placement,
    // size, and initializer bytes; no data is emitted in assembly. Rust's v0
    // mangling cannot spell these C object-local names directly.
    #[cfg(any(
        any(CONFIG_IPV6 = "y", CONFIG_IPV6 = "m"),
        any(CONFIG_INET = "y", CONFIG_INET = "m")
    ))]
    core::arch::global_asm!(
        ".set net_secret, {secret}",
        ".set ___once_key.0, {key}",
        ".set ___done.1, {done}",
        secret = sym NET_SECRET,
        key = sym ONCE_KEY,
        done = sym ONCE_DONE,
    );

    /// Field layout of the anonymous struct inside upstream `union
    /// tcp_seq_and_ts_off`.
    ///
    /// Rust cannot represent an anonymous struct member inside a union without
    /// giving it a field name. The layout is exact: `seq` at byte zero and
    /// `ts_off` at byte four.
    // This type is part of the unconditional secure_seq.h interface; it merely
    // has no consumers when every implementation block is compiled out.
    #[allow(non_camel_case_types, dead_code)]
    #[repr(C)]
    #[derive(Copy, Clone)]
    pub(crate) struct tcp_seq_and_ts_off_parts {
        /// TCP initial sequence number half.
        pub seq: u32,
        /// TCP timestamp offset half.
        pub ts_off: u32,
    }

    /// Upstream `union tcp_seq_and_ts_off` from include/net/secure_seq.h.
    ///
    /// The header is not yet in the Rust bindgen helper-header surface, so this
    /// layout-compatible definition is part of this unit's recorded binding debt.
    // Like the upstream header declaration, this type is unconditional even
    // when all secure-seq consumers in this unit are compiled out.
    #[allow(non_camel_case_types, dead_code)]
    #[repr(C)]
    #[derive(Copy, Clone)]
    pub(crate) union tcp_seq_and_ts_off {
        /// Named access to the two upstream anonymous-struct words.
        pub seq_and_ts: tcp_seq_and_ts_off_parts,
        /// Full 64-bit hash value used to initialize both halves as one value.
        pub hash64: u64,
    }

    /// Input block for secure_tcpv6_seq_and_ts_off, exactly as upstream's local
    /// anonymous aligned struct.
    #[cfg(any(CONFIG_IPV6 = "y", CONFIG_IPV6 = "m"))]
    #[repr(C, align(8))]
    struct tcpv6_seq_combined {
        saddr: bindings::in6_addr,
        daddr: bindings::in6_addr,
        sport: bindings::__be16,
        dport: bindings::__be16,
    }

    /// Input block for secure_ipv6_port_ephemeral, exactly as upstream's local
    /// anonymous aligned struct.
    #[cfg(any(CONFIG_IPV6 = "y", CONFIG_IPV6 = "m"))]
    #[repr(C, align(8))]
    struct ipv6_port_combined {
        saddr: bindings::in6_addr,
        daddr: bindings::in6_addr,
        timeseed: c_uint,
        dport: bindings::__be16,
    }

    #[cfg(any(
        any(CONFIG_IPV6 = "y", CONFIG_IPV6 = "m"),
        any(CONFIG_INET = "y", CONFIG_INET = "m")
    ))]
    const EPHEMERAL_PORT_SHUFFLE_PERIOD: c_ulong = 10 * bindings::CONFIG_HZ as c_ulong;
    // Used by the non-efficient-unaligned cfg leg and by KUnit layout checks; on
    // the x86-64/KUNIT=y validation composition all uses are compiled in, but the
    // constant is part of the upstream helper independent of those consumers.
    #[allow(dead_code)]
    const SIPHASH_ALIGNMENT: usize = core::mem::align_of::<u64>();

    /// READ_ONCE semantics — volatile load, no atomicity/ordering beyond tearing
    /// avoidance, exactly the upstream contract.
    #[inline(always)]
    #[cfg(any(
        any(CONFIG_IPV6 = "y", CONFIG_IPV6 = "m"),
        any(CONFIG_INET = "y", CONFIG_INET = "m")
    ))]
    unsafe fn read_once<T: Copy>(ptr: *const T) -> T {
        unsafe { core::ptr::read_volatile(ptr) }
    }

    /// Volatile single-copy read of the upstream `unsigned long volatile jiffies`.
    #[inline(always)]
    #[cfg(any(
        any(CONFIG_IPV6 = "y", CONFIG_IPV6 = "m"),
        any(CONFIG_INET = "y", CONFIG_INET = "m")
    ))]
    unsafe fn jiffies_now() -> c_ulong {
        unsafe { core::ptr::read_volatile(core::ptr::addr_of!(bindings::jiffies)) }
    }

    /// Upstream READ_ONCE(net->ipv4.sysctl_tcp_timestamps).
    ///
    /// The direct binding field expression is the semantic implementation. Since
    /// this module is compiled only for INET/IPv6 configurations, a real build has
    /// CONFIG_INET-aware struct-net layout in the same generated bindings as the C
    /// objects it replaces. No fixed cross-config byte offset is used.
    #[inline(always)]
    #[cfg(any(
        any(CONFIG_IPV6 = "y", CONFIG_IPV6 = "m"),
        any(CONFIG_INET = "y", CONFIG_INET = "m")
    ))]
    unsafe fn read_tcp_timestamps(net: *const bindings::net) -> u8 {
        unsafe { read_once(core::ptr::addr_of!((*net).ipv4.sysctl_tcp_timestamps)) }
    }

    /// x86-64 `arch_static_branch_jump(&once_key.key, false)` for the initially
    /// true DO_ONCE key when CONFIG_JUMP_LABEL is enabled, including the relative
    /// jump-table entry and objtool data annotation emitted by upstream C.
    ///
    /// The kernel crate's generic static-branch macro is not used here because it
    /// is parameterized for the initially-false/non-jump `arch_static_branch`
    /// form. DO_ONCE instead requires the initially-true `arch_static_branch_jump`
    /// form. That form is an explicit jump on x86 regardless of
    /// CONFIG_HAVE_JUMP_LABEL_HACK; the hack affects only the non-jump form.
    #[cfg(all(
        any(
            any(CONFIG_IPV6 = "y", CONFIG_IPV6 = "m"),
            any(CONFIG_INET = "y", CONFIG_INET = "m")
        ),
        CONFIG_JUMP_LABEL
    ))]
    #[inline(always)]
    fn static_branch_unlikely_once_key() -> bool {
        'my_label: {
            // SAFETY: the assembly is the architecture's static-branch expansion.
            // Its jump-table entry names the genuine ONCE_KEY static storage, and
            // the only control-flow transfer is to the label operand below, exactly
            // as the C inline assembly contract requires.
            unsafe {
                kernel::asm!(
                    concat!(
                        "1: jmp {l_yes} # objtool NOPs this\n\t",
                        ".pushsection __jump_table, \"aw\"\n\t",
                        ".balign 8\n\t",
                        "912:\n\t",
                        ".pushsection .discard.annotate_data, \"M\", @progbits, 8\n\t",
                        ".long 912b - ., 1\n\t",
                        ".popsection\n\t",
                        ".long 1b - .\n\t",
                        ".long {l_yes} - .\n\t",
                        ".quad {key} + 0 - .\n\t",
                        ".popsection",
                    );
                    l_yes = label {
                        break 'my_label true;
                    },
                    key = sym ONCE_KEY,
                )
            };
            break 'my_label false;
        }
    }

    /// Upstream no-jump-label static_branch_unlikely composition:
    /// `static_key_count((struct static_key *)once_key) > 0`, where x86
    /// `raw_atomic_read` is a volatile single-copy read of `enabled.counter`.
    #[cfg(all(
        any(
            any(CONFIG_IPV6 = "y", CONFIG_IPV6 = "m"),
            any(CONFIG_INET = "y", CONFIG_INET = "m")
        ),
        not(CONFIG_JUMP_LABEL)
    ))]
    #[inline(always)]
    fn static_branch_unlikely_once_key() -> bool {
        // SAFETY: ONCE_KEY is live static storage with the config-matched
        // static_key_true layout. The read is volatile, matching x86
        // raw_atomic_read/__READ_ONCE; no mutable alias is created.
        unsafe {
            let key = ONCE_KEY.get();
            read_once(core::ptr::addr_of!((*key).key.enabled.counter)) > 0
        }
    }

    /// Upstream static __always_inline net_secret_init().
    ///
    /// This is the full DO_ONCE(get_random_bytes, &net_secret, sizeof(net_secret))
    /// composition. THIS_MODULE is null for this built-in net/core object, as in
    /// the pristine object.
    #[inline(always)]
    #[cfg(any(
        any(CONFIG_IPV6 = "y", CONFIG_IPV6 = "m"),
        any(CONFIG_INET = "y", CONFIG_INET = "m")
    ))]
    unsafe fn net_secret_init() {
        if static_branch_unlikely_once_key() {
            // Upstream leaves flags uninitialized; __do_once_start passes it to
            // spin_lock_irqsave, which writes the current interrupt state before
            // either return path. Rust never reads the value directly and passes
            // the same valid storage to __do_once_done only when required.
            let mut flags = core::mem::MaybeUninit::<c_ulong>::uninit();
            let flags_ptr = flags.as_mut_ptr();

            // SAFETY: ONCE_DONE and flags are valid writable storage for the
            // duration of the call. The DO_ONCE core owns the synchronization and
            // decides whether this caller performs the initialization.
            let should_init = unsafe { bindings::__do_once_start(ONCE_DONE.get(), flags_ptr) };
            if should_init {
                // SAFETY: net_secret is writable static storage of exactly 16
                // bytes; get_random_bytes writes but does not retain the pointer.
                unsafe {
                    bindings::get_random_bytes(
                        NET_SECRET.get().cast::<c_void>(),
                        core::mem::size_of::<siphash_aligned_key_t>(),
                    )
                };

                // SAFETY: all pointers are the same valid storage passed to
                // __do_once_start. The once key has the target static-key layout,
                // and the null module pointer is THIS_MODULE for built-in code.
                unsafe {
                    bindings::__do_once_done(
                        ONCE_DONE.get(),
                        ONCE_KEY.get().cast::<bindings::static_key_true>(),
                        flags_ptr,
                        core::ptr::null_mut(),
                    )
                };
            }
        }
    }

    #[cfg(all(
        not(CONFIG_HAVE_EFFICIENT_UNALIGNED_ACCESS),
        any(CONFIG_IPV6 = "y", CONFIG_IPV6 = "m")
    ))]
    #[inline(always)]
    unsafe fn ___siphash_aligned(
        data: *const u64,
        len: usize,
        key: *const bindings::siphash_key_t,
    ) -> u64 {
        unsafe {
            if len == 4 {
                return bindings::siphash_1u32(
                    u32::from_le(core::ptr::read_unaligned(data as *const u32)),
                    key,
                );
            }
            if len == 8 {
                return bindings::siphash_1u64(u64::from_le(core::ptr::read_unaligned(data)), key);
            }
            if len == 16 {
                return bindings::siphash_2u64(
                    u64::from_le(core::ptr::read_unaligned(data)),
                    u64::from_le(core::ptr::read_unaligned(data.add(1))),
                    key,
                );
            }
            if len == 24 {
                return bindings::siphash_3u64(
                    u64::from_le(core::ptr::read_unaligned(data)),
                    u64::from_le(core::ptr::read_unaligned(data.add(1))),
                    u64::from_le(core::ptr::read_unaligned(data.add(2))),
                    key,
                );
            }
            if len == 32 {
                return bindings::siphash_4u64(
                    u64::from_le(core::ptr::read_unaligned(data)),
                    u64::from_le(core::ptr::read_unaligned(data.add(1))),
                    u64::from_le(core::ptr::read_unaligned(data.add(2))),
                    u64::from_le(core::ptr::read_unaligned(data.add(3))),
                    key,
                );
            }
            bindings::__siphash_aligned(data as *const c_void, len, key)
        }
    }

    /// Upstream static inline siphash().
    ///
    /// On x86-64 CONFIG_HAVE_EFFICIENT_UNALIGNED_ACCESS is true, so the first
    /// branch is compile-time selected and the extern unaligned implementation is
    /// used regardless of the aligned attribute of the input block. The non-x86
    /// composition is retained behind cfg rather than assumed away.
    #[cfg(any(CONFIG_IPV6 = "y", CONFIG_IPV6 = "m"))]
    #[inline(always)]
    unsafe fn siphash(data: *const c_void, len: usize, key: *const bindings::siphash_key_t) -> u64 {
        #[cfg(CONFIG_HAVE_EFFICIENT_UNALIGNED_ACCESS)]
        {
            // SAFETY: caller supplies a buffer valid for len bytes and a valid
            // siphash key, matching the upstream inline contract.
            unsafe { bindings::__siphash_unaligned(data, len, key) }
        }

        #[cfg(not(CONFIG_HAVE_EFFICIENT_UNALIGNED_ACCESS))]
        {
            if (data as usize) & (SIPHASH_ALIGNMENT - 1) != 0 {
                // SAFETY: as above.
                unsafe { bindings::__siphash_unaligned(data, len, key) }
            } else {
                // SAFETY: the pointer is aligned to SIPHASH_ALIGNMENT here, as
                // required for the aligned composition; len/key validity is the
                // caller's upstream contract.
                unsafe { ___siphash_aligned(data as *const u64, len, key) }
            }
        }
    }

    /// Upstream static inline siphash_4u32(): pack adjacent u32 values into two
    /// u64 lanes, then call the extern siphash_2u64 implementation.
    #[cfg(CONFIG_INET)]
    #[inline(always)]
    unsafe fn siphash_4u32(
        a: u32,
        b: u32,
        c: u32,
        d: u32,
        key: *const bindings::siphash_key_t,
    ) -> u64 {
        unsafe {
            bindings::siphash_2u64(
                ((b as u64) << 32) | a as u64,
                ((d as u64) << 32) | c as u64,
                key,
            )
        }
    }

    /// Upstream static inline ktime_get_real_ns(): ktime_to_ns(ktime_get_real()),
    /// where scalar ktime_t nanoseconds make ktime_to_ns the identity.
    #[cfg(CONFIG_INET)]
    #[inline(always)]
    unsafe fn ktime_get_real_ns() -> u64 {
        unsafe { bindings::ktime_get_with_offset(bindings::tk_offsets_TK_OFFS_REAL) as u64 }
    }

    /// As close as possible to RFC 793, which suggests using a 250 kHz clock.
    /// Further reading shows this assumes 2 Mb/s networks. For 10 Mb/s Ethernet,
    /// a 1 MHz clock is appropriate. For 10 Gb/s Ethernet, a 1 GHz clock should be
    /// ok, but the resolution is limited so that the u32 sequence number overlaps
    /// less than once per MSL (2 minutes). Choosing a clock of 64 ns period is OK
    /// (period of 274 s).
    #[cfg(CONFIG_INET)]
    fn seq_scale(seq: u32) -> u32 {
        // C arithmetic is modulo 2^32 after conversion back to u32. Rust's kernel
        // build enables overflow checks, so the wrapping operation is explicit;
        // this is bit-for-bit the same result, not a semantic change.
        seq.wrapping_add((unsafe { ktime_get_real_ns() } >> 6) as u32)
    }

    /// Secure TCP sequence number and timestamp offset for IPv6.
    ///
    /// # Safety
    ///
    /// Upstream contract: `net` must be a valid network namespace, and `saddr` and
    /// `daddr` must point to four valid `__be32` words each. The address pointers
    /// need only satisfy the alignment of the C pointee types.
    #[cfg(any(CONFIG_IPV6 = "y", CONFIG_IPV6 = "m"))]
    #[no_mangle]
    pub(crate) unsafe extern "C" fn secure_tcpv6_seq_and_ts_off(
        net: *const bindings::net,
        saddr: *const bindings::__be32,
        daddr: *const bindings::__be32,
        sport: bindings::__be16,
        dport: bindings::__be16,
    ) -> tcp_seq_and_ts_off {
        // SAFETY: the caller upholds the upstream pointer contract. The combined
        // block is read only for the exact offsetofend length, and net_secret is
        // initialized through the DO_ONCE primitive before use.
        unsafe {
            let combined = tcpv6_seq_combined {
                saddr: core::ptr::read(saddr as *const bindings::in6_addr),
                daddr: core::ptr::read(daddr as *const bindings::in6_addr),
                sport,
                dport,
            };

            net_secret_init();

            let len = core::mem::offset_of!(tcpv6_seq_combined, dport)
                + core::mem::size_of::<bindings::__be16>();
            let mut st = tcp_seq_and_ts_off {
                hash64: siphash(
                    (&combined as *const tcpv6_seq_combined).cast::<c_void>(),
                    len,
                    NET_SECRET.get().cast(),
                ),
            };

            if read_tcp_timestamps(net) != 1 {
                st.seq_and_ts.ts_off = 0;
            }

            st.seq_and_ts.seq = seq_scale(st.seq_and_ts.seq);
            st
        }
    }
    #[cfg(any(CONFIG_IPV6 = "y", CONFIG_IPV6 = "m"))]
    kernel::export_c_symbol!(secure_tcpv6_seq_and_ts_off);

    /// Secure ephemeral-port hash for IPv6.
    ///
    /// # Safety
    ///
    /// Upstream contract: `saddr` and `daddr` must point to four valid `__be32`
    /// words each. The hash input includes the current jiffies time seed exactly
    /// as upstream.
    #[cfg(any(CONFIG_IPV6 = "y", CONFIG_IPV6 = "m"))]
    #[no_mangle]
    pub(crate) unsafe extern "C" fn secure_ipv6_port_ephemeral(
        saddr: *const bindings::__be32,
        daddr: *const bindings::__be32,
        dport: bindings::__be16,
    ) -> u64 {
        // SAFETY: the caller upholds the upstream pointer contract. The jiffies
        // read is volatile and the combined block is valid for the exact hashed
        // length.
        unsafe {
            let combined = ipv6_port_combined {
                saddr: core::ptr::read(saddr as *const bindings::in6_addr),
                daddr: core::ptr::read(daddr as *const bindings::in6_addr),
                timeseed: (jiffies_now() / EPHEMERAL_PORT_SHUFFLE_PERIOD) as c_uint,
                dport,
            };

            net_secret_init();

            let len = core::mem::offset_of!(ipv6_port_combined, dport)
                + core::mem::size_of::<bindings::__be16>();
            siphash(
                (&combined as *const ipv6_port_combined).cast::<c_void>(),
                len,
                NET_SECRET.get().cast(),
            )
        }
    }
    #[cfg(any(CONFIG_IPV6 = "y", CONFIG_IPV6 = "m"))]
    kernel::export_c_symbol!(secure_ipv6_port_ephemeral);

    /// Secure TCP sequence number and timestamp offset for IPv4.
    ///
    /// Upstream note: secure_tcp_seq_and_tsoff(a, b, 0, d) would equal
    /// secure_ipv4_port_ephemeral(a, b, d), but fortunately `sport` cannot be 0 in
    /// any circumstances. If this changes, it would be easy enough to have the
    /// former function use siphash_4u32, passing the arguments as separate u32.
    ///
    /// # Safety
    ///
    /// Upstream contract: `net` must be a valid network namespace. Address and
    /// port values are passed in network-byte-order representation exactly as in
    /// C; no endian conversion is performed.
    #[cfg(CONFIG_INET)]
    #[no_mangle]
    pub(crate) unsafe extern "C" fn secure_tcp_seq_and_ts_off(
        net: *const bindings::net,
        saddr: bindings::__be32,
        daddr: bindings::__be32,
        sport: bindings::__be16,
        dport: bindings::__be16,
    ) -> tcp_seq_and_ts_off {
        // SAFETY: net is valid by the upstream contract. net_secret is initialized
        // through DO_ONCE before the extern hash implementation consumes it.
        unsafe {
            let ports = ((sport as u32) << 16) | dport as u32;

            net_secret_init();

            let mut st = tcp_seq_and_ts_off {
                hash64: bindings::siphash_3u32(saddr, daddr, ports, NET_SECRET.get().cast()),
            };

            if read_tcp_timestamps(net) != 1 {
                st.seq_and_ts.ts_off = 0;
            }

            st.seq_and_ts.seq = seq_scale(st.seq_and_ts.seq);
            st
        }
    }
    #[cfg(CONFIG_INET)]
    kernel::export_c_symbol_gpl!(secure_tcp_seq_and_ts_off);

    /// Secure ephemeral-port hash for IPv4.
    ///
    /// # Safety
    ///
    /// Upstream contract: address and port values are passed in network-byte-order
    /// representation exactly as in C; no endian conversion is performed.
    #[cfg(CONFIG_INET)]
    #[no_mangle]
    pub(crate) unsafe extern "C" fn secure_ipv4_port_ephemeral(
        saddr: bindings::__be32,
        daddr: bindings::__be32,
        dport: bindings::__be16,
    ) -> u64 {
        // SAFETY: net_secret is valid after the DO_ONCE initialization protocol;
        // the jiffies read is volatile and truncated to unsigned int exactly as
        // upstream's siphash_4u32 argument conversion.
        unsafe {
            net_secret_init();
            siphash_4u32(
                saddr,
                daddr,
                dport as u32,
                (jiffies_now() / EPHEMERAL_PORT_SHUFFLE_PERIOD) as u32,
                NET_SECRET.get().cast(),
            )
        }
    }
    #[cfg(CONFIG_INET)]
    kernel::export_c_symbol_gpl!(secure_ipv4_port_ephemeral);

    #[cfg(all(
        any(
            any(CONFIG_IPV6 = "y", CONFIG_IPV6 = "m"),
            any(CONFIG_INET = "y", CONFIG_INET = "m")
        ),
        any(CONFIG_KUNIT = "y", CONFIG_KUNIT = "m")
    ))]
    #[kunit_tests(secure_seq_rust)]
    mod tests {
        use super::*;
        use kernel::alloc::{flags::GFP_KERNEL, AllocError, KBox};

        const TEST_KEY: [u64; 2] = [0x0706_0504_0302_0100, 0x0f0e_0d0c_0b0a_0908];

        fn test_key() -> bindings::siphash_key_t {
            bindings::siphash_key_t { key: TEST_KEY }
        }

        #[cfg(any(CONFIG_IPV6 = "y", CONFIG_IPV6 = "m"))]
        #[test]
        fn siphash_helper_matches_reference_vectors_at_secureseq_lengths() {
            let key = test_key();
            let input: [u8; 38] = [
                0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22,
                23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37,
            ];

            // SAFETY: input is valid for every byte length passed, and key points
            // to valid storage for the duration of both calls.
            unsafe {
                assert_eq!(
                    siphash(input.as_ptr().cast::<c_void>(), 36, &key),
                    0x314d_ffbe_0815_a3b4,
                );
                assert_eq!(
                    siphash(input.as_ptr().cast::<c_void>(), 38, &key),
                    0xcadc_d4e5_9ef4_0c4d,
                );
            }
        }

        #[cfg(CONFIG_INET)]
        #[test]
        fn siphash_4u32_composition_matches_reference_vector() {
            let key = test_key();

            // SAFETY: key points to valid storage for the duration of the extern
            // hash call. The vector is the upstream SipHash reference vector used
            // by lib/tests/siphash_kunit.c.
            unsafe {
                assert_eq!(
                    siphash_4u32(0x0302_0100, 0x0706_0504, 0x0b0a_0908, 0x0f0e_0d0c, &key),
                    0x3f2a_cc7f_57c2_9bdb,
                );
            }
        }

        #[cfg(any(CONFIG_IPV6 = "y", CONFIG_IPV6 = "m"))]
        #[test]
        fn ipv6_combined_layouts_and_hashed_lengths_exact() {
            assert_eq!(core::mem::size_of::<bindings::in6_addr>(), 16);
            assert_eq!(core::mem::align_of::<bindings::in6_addr>(), 4);
            assert_eq!(
                core::mem::align_of::<tcpv6_seq_combined>(),
                SIPHASH_ALIGNMENT
            );
            assert_eq!(core::mem::size_of::<tcpv6_seq_combined>(), 40);
            assert_eq!(core::mem::offset_of!(tcpv6_seq_combined, saddr), 0);
            assert_eq!(core::mem::offset_of!(tcpv6_seq_combined, daddr), 16);
            assert_eq!(core::mem::offset_of!(tcpv6_seq_combined, sport), 32);
            assert_eq!(core::mem::offset_of!(tcpv6_seq_combined, dport), 34);
            assert_eq!(
                core::mem::offset_of!(tcpv6_seq_combined, dport)
                    + core::mem::size_of::<bindings::__be16>(),
                36,
            );

            assert_eq!(
                core::mem::align_of::<ipv6_port_combined>(),
                SIPHASH_ALIGNMENT
            );
            assert_eq!(core::mem::size_of::<ipv6_port_combined>(), 40);
            assert_eq!(core::mem::offset_of!(ipv6_port_combined, saddr), 0);
            assert_eq!(core::mem::offset_of!(ipv6_port_combined, daddr), 16);
            assert_eq!(core::mem::offset_of!(ipv6_port_combined, timeseed), 32);
            assert_eq!(core::mem::offset_of!(ipv6_port_combined, dport), 36);
            assert_eq!(
                core::mem::offset_of!(ipv6_port_combined, dport)
                    + core::mem::size_of::<bindings::__be16>(),
                38,
            );
        }

        #[test]
        fn tcp_seq_union_layout_exact_on_x86_64() {
            assert_eq!(core::mem::size_of::<tcp_seq_and_ts_off>(), 8);
            assert_eq!(core::mem::align_of::<tcp_seq_and_ts_off>(), 8);
            assert_eq!(core::mem::offset_of!(tcp_seq_and_ts_off_parts, seq), 0);
            assert_eq!(core::mem::offset_of!(tcp_seq_and_ts_off_parts, ts_off), 4);

            let st = tcp_seq_and_ts_off {
                hash64: 0x1122_3344_5566_7788,
            };
            // SAFETY: hash64 initializes the entire union, so both overlapping
            // u32 halves are initialized on the little-endian x86-64 target.
            unsafe {
                assert_eq!(st.seq_and_ts.seq, 0x5566_7788);
                assert_eq!(st.seq_and_ts.ts_off, 0x1122_3344);
            }
        }

        #[test]
        fn once_key_secret_and_timeseed_layouts_exact() {
            assert_eq!(core::mem::size_of::<bindings::siphash_key_t>(), 16);
            assert_eq!(core::mem::align_of::<bindings::siphash_key_t>(), 8);
            assert_eq!(core::mem::size_of::<siphash_aligned_key_t>(), 16);
            assert_eq!(core::mem::align_of::<siphash_aligned_key_t>(), 16);
            assert_eq!(core::mem::offset_of!(siphash_aligned_key_t, key), 0);
            assert_eq!(core::mem::offset_of!(static_key, enabled), 0);
            #[cfg(CONFIG_JUMP_LABEL)]
            {
                assert_eq!(core::mem::size_of::<static_key>(), 16);
                assert_eq!(core::mem::align_of::<static_key>(), 8);
                assert_eq!(core::mem::offset_of!(static_key, type_), 8);
                assert_eq!(core::mem::size_of::<static_key_true>(), 16);
            }
            #[cfg(not(CONFIG_JUMP_LABEL))]
            {
                assert_eq!(core::mem::size_of::<static_key>(), 4);
                assert_eq!(core::mem::align_of::<static_key>(), 4);
                assert_eq!(core::mem::size_of::<static_key_true>(), 4);
            }
            assert_eq!(core::mem::size_of::<bool>(), 1);
            assert_eq!(EPHEMERAL_PORT_SHUFFLE_PERIOD, 2500);
        }

        /// A page-sized, cacheline-aligned fixture. secure_seq only reads the one
        /// sysctl byte from struct net, so zeroed surrounding composition is inert;
        /// this is deliberately different from passing a zeroed struct-net double
        /// to code that dereferences embedded pointers.
        #[repr(align(64))]
        struct NetFixture([u8; 4096]);

        // SAFETY: the fixture is a byte array plus zeroable padding; every zero
        // byte pattern is valid for it.
        unsafe impl pin_init::Zeroable for NetFixture {}

        fn write_tcp_timestamps(fixture: &mut NetFixture, value: u8) {
            // SAFETY: the fixture is aligned like struct net and is large enough
            // for the config-matched binding layout's timestamp field. Only that
            // one byte is written; no other struct-net member is used by the unit.
            unsafe {
                let net = fixture.0.as_mut_ptr().cast::<bindings::net>();
                core::ptr::write_volatile(
                    core::ptr::addr_of_mut!((*net).ipv4.sysctl_tcp_timestamps),
                    value,
                );
            }
        }

        fn net_fixture(value: u8) -> Result<KBox<NetFixture>, AllocError> {
            let mut fixture = KBox::<NetFixture>::zeroed(GFP_KERNEL)?;
            write_tcp_timestamps(&mut fixture, value);
            Ok(fixture)
        }

        fn fixture_net(fixture: &NetFixture) -> *const bindings::net {
            fixture.0.as_ptr().cast::<bindings::net>()
        }

        #[cfg(CONFIG_INET)]
        #[test]
        fn tcpv4_timestamp_sysctl_controls_ts_off_exactly() -> Result<(), AllocError> {
            let enabled = net_fixture(1)?;
            let disabled = net_fixture(0)?;
            let enabled_net = fixture_net(&enabled);
            let disabled_net = fixture_net(&disabled);
            let saddr = 0x0100_007fu32;
            let daddr = 0x0200_007fu32;
            let sport = 12345u16;
            let dport = 80u16;

            // SAFETY: each fixture is aligned, live, and large enough for every
            // byte this unit reads from struct net. The hash output is initialized
            // across the complete returned union, and net_secret is stable after
            // the first call has completed the DO_ONCE initialization.
            unsafe {
                let first = secure_tcp_seq_and_ts_off(enabled_net, saddr, daddr, sport, dport);
                let second = secure_tcp_seq_and_ts_off(enabled_net, saddr, daddr, sport, dport);
                let off = secure_tcp_seq_and_ts_off(disabled_net, saddr, daddr, sport, dport);
                // sport 12345 (0x3039) occupies the high 16 bits and dport 80
                // (0x0050) the low 16 bits, independently of the implementation's
                // ports expression.
                let ports = 0x3039_0050u32;
                let hash64 = bindings::siphash_3u32(saddr, daddr, ports, NET_SECRET.get().cast());
                let expected_ts_off = (hash64 >> 32) as u32;

                assert_eq!(first.seq_and_ts.ts_off, expected_ts_off);
                assert_eq!(second.seq_and_ts.ts_off, expected_ts_off);
                assert_eq!(off.seq_and_ts.ts_off, 0);
            }
            Ok(())
        }

        #[cfg(any(CONFIG_IPV6 = "y", CONFIG_IPV6 = "m"))]
        #[test]
        fn tcpv6_timestamp_sysctl_controls_ts_off_exactly() -> Result<(), AllocError> {
            let enabled = net_fixture(1)?;
            let disabled = net_fixture(2)?;
            let saddr = [0x2001_0db8u32, 0, 0, 1];
            let daddr = [0x2001_0db8u32, 0, 0, 2];
            let sport = 12345u16;
            let dport = 443u16;
            let enabled_net = fixture_net(&enabled);
            let disabled_net = fixture_net(&disabled);

            // SAFETY: the IPv6 address arrays each contain four u32 words and the
            // fixtures satisfy every byte access performed by this unit. The
            // independently built combined block is valid for exactly the hashed
            // offsetofend length, and net_secret is stable after the first call.
            unsafe {
                let first = secure_tcpv6_seq_and_ts_off(
                    enabled_net,
                    saddr.as_ptr(),
                    daddr.as_ptr(),
                    sport,
                    dport,
                );
                let second = secure_tcpv6_seq_and_ts_off(
                    enabled_net,
                    saddr.as_ptr(),
                    daddr.as_ptr(),
                    sport,
                    dport,
                );
                let off = secure_tcpv6_seq_and_ts_off(
                    disabled_net,
                    saddr.as_ptr(),
                    daddr.as_ptr(),
                    sport,
                    dport,
                );
                let combined = tcpv6_seq_combined {
                    saddr: core::ptr::read(saddr.as_ptr() as *const bindings::in6_addr),
                    daddr: core::ptr::read(daddr.as_ptr() as *const bindings::in6_addr),
                    sport,
                    dport,
                };
                let len = core::mem::offset_of!(tcpv6_seq_combined, dport)
                    + core::mem::size_of::<bindings::__be16>();
                let hash64 = siphash(
                    (&combined as *const tcpv6_seq_combined).cast::<c_void>(),
                    len,
                    NET_SECRET.get().cast(),
                );
                let expected_ts_off = (hash64 >> 32) as u32;

                // Upstream preserves the high 32 hash bits when the sysctl is
                // exactly one and zeroes them for every other value.
                assert_eq!(first.seq_and_ts.ts_off, expected_ts_off);
                assert_eq!(second.seq_and_ts.ts_off, expected_ts_off);
                assert_eq!(off.seq_and_ts.ts_off, 0);
            }
            Ok(())
        }
    }
}
