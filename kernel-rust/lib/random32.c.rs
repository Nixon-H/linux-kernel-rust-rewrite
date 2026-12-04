// SPDX-License-Identifier: GPL-2.0

//! Rust implementation of Linux's state-based pseudo-random 32-bit generator.
//!
//! This is the maximally equidistributed combined Tausworthe generator used by
//! `lib/random32.c` (the LFSR113 construction). The externally visible C ABI,
//! serialized output sequence, native-endian unaligned word stores, and tail-byte
//! least-significant-byte-first order are preserved. There is no C fallback
//! implementation and no C export shim.
//!
//! Upstream permits interrupt/NMI nesting to mutate a per-CPU state while another
//! use is in progress (for example SLUB explicitly relies on this remaining safe).
//! The Rust implementation therefore accesses each 32-bit state word with relaxed
//! atomic operations. This preserves the upstream per-word atomicity required for
//! that intentional race while making the Rust-side memory access discipline
//! explicit. It does not serialize complete generator invocations: callers retain
//! exactly the upstream responsibility for avoiding concurrent use when they need
//! a deterministic sequence.

use core::sync::atomic::{AtomicU32, Ordering};
use kernel::bindings;
use kernel::ffi::c_void;
use kernel::prelude::*;

const _: () = {
    assert!(core::mem::size_of::<AtomicU32>() == core::mem::size_of::<u32>());
    assert!(core::mem::align_of::<AtomicU32>() == core::mem::align_of::<u32>());
};

#[inline]
fn tausworthe(s: u32, a: u32, b: u32, c: u32, d: u32) -> u32 {
    ((s & c) << d) ^ (((s << a) ^ s) >> b)
}

#[inline]
unsafe fn atomic_u32<'a>(ptr: *mut u32) -> &'a AtomicU32 {
    // SAFETY: `AtomicU32` has the same size and alignment as `u32`, as verified
    // by the compile-time assertions above. The caller guarantees that `ptr`
    // designates a valid, live 32-bit state word for the returned lifetime.
    unsafe { &*ptr.cast::<AtomicU32>() }
}

#[inline]
unsafe fn prandom_step(state: *mut bindings::rnd_state) -> u32 {
    // SAFETY: the caller provides a valid `struct rnd_state`. Forming field
    // pointers does not create a Rust reference to the whole shared struct.
    let (s1_ptr, s2_ptr, s3_ptr, s4_ptr) = unsafe {
        (
            core::ptr::addr_of_mut!((*state).s1).cast::<u32>(),
            core::ptr::addr_of_mut!((*state).s2).cast::<u32>(),
            core::ptr::addr_of_mut!((*state).s3).cast::<u32>(),
            core::ptr::addr_of_mut!((*state).s4).cast::<u32>(),
        )
    };

    // SAFETY: all four pointers were formed from valid, live state words above.
    let (s1_atomic, s2_atomic, s3_atomic, s4_atomic) = unsafe {
        (
            atomic_u32(s1_ptr),
            atomic_u32(s2_ptr),
            atomic_u32(s3_ptr),
            atomic_u32(s4_ptr),
        )
    };

    let s1 = tausworthe(s1_atomic.load(Ordering::Relaxed), 6, 13, 4_294_967_294, 18);
    s1_atomic.store(s1, Ordering::Relaxed);

    let s2 = tausworthe(s2_atomic.load(Ordering::Relaxed), 2, 27, 4_294_967_288, 2);
    s2_atomic.store(s2, Ordering::Relaxed);

    let s3 = tausworthe(s3_atomic.load(Ordering::Relaxed), 13, 21, 4_294_967_280, 7);
    s3_atomic.store(s3, Ordering::Relaxed);

    let s4 = tausworthe(s4_atomic.load(Ordering::Relaxed), 3, 12, 4_294_967_168, 13);
    s4_atomic.store(s4, Ordering::Relaxed);

    s1 ^ s2 ^ s3 ^ s4
}

/// Advance a seeded pseudo-random state and return the next 32-bit value.
///
/// # Safety
///
/// `state` must point to a valid, live `struct rnd_state`. The upstream API
/// does not serialize complete invocations. Callers that require deterministic
/// sequencing must provide their own exclusion; per-CPU users must retain the
/// upstream preemption/interrupt discipline. The implementation preserves the
/// upstream per-word atomicity that makes intentional interrupt/NMI nesting
/// safe for non-deterministic users.
#[export]
pub unsafe extern "C" fn prandom_u32_state(state: *mut bindings::rnd_state) -> u32 {
    // SAFETY: the upstream caller contract supplies a valid state object.
    unsafe { prandom_step(state) }
}

/// Fill `buf` with `bytes` pseudo-random bytes from `state`.
///
/// Full 32-bit blocks are emitted with the same native-endian unaligned store
/// used by upstream `put_unaligned()`. A trailing partial word consumes one
/// complete generator output and emits its least-significant bytes first,
/// independent of target endianness.
///
/// # Safety
///
/// `state` must satisfy the requirements of [`prandom_u32_state`]. When
/// `bytes` is nonzero, `buf` must be valid for writing `bytes` bytes; when
/// `bytes` is zero, `buf` is not dereferenced. The buffer must not overlap
/// the generator state in a way forbidden by the upstream C API contract.
#[export]
pub unsafe extern "C" fn prandom_bytes_state(
    state: *mut bindings::rnd_state,
    buf: *mut c_void,
    bytes: usize,
) {
    let mut ptr = buf.cast::<u8>();
    let mut remaining = bytes;

    while remaining >= core::mem::size_of::<u32>() {
        // SAFETY: the caller contract supplies a valid state and a writable
        // buffer. `write_unaligned` is the native-endian unaligned word store
        // corresponding to upstream `put_unaligned()`.
        unsafe {
            core::ptr::write_unaligned(ptr.cast::<u32>(), prandom_step(state));
            ptr = ptr.add(core::mem::size_of::<u32>());
        }
        remaining -= core::mem::size_of::<u32>();
    }

    if remaining > 0 {
        // SAFETY: as above; the tail uses one complete generator output and
        // emits its least-significant bytes first.
        let mut rem = unsafe { prandom_step(state) };
        loop {
            // SAFETY: `remaining` is nonzero on every iteration, so this byte
            // lies within the caller-provided writable range.
            unsafe {
                ptr.write(rem as u8);
                ptr = ptr.add(1);
            }
            remaining -= 1;
            if remaining == 0 {
                break;
            }
            rem >>= 8;
        }
    }
}

#[inline]
unsafe fn prandom_warmup_impl(state: *mut bindings::rnd_state) {
    for _ in 0..10 {
        // SAFETY: the caller provides a valid state object.
        unsafe { prandom_step(state) };
    }
}

/// Run the generator ten times to satisfy the LFSR113 recurrence condition.
///
/// This symbol is globally visible and exported only when KUnit is enabled,
/// matching upstream `VISIBLE_IF_KUNIT` and `EXPORT_SYMBOL_IF_KUNIT` behavior.
///
/// # Safety
///
/// `state` must satisfy the requirements of [`prandom_u32_state`].
#[cfg(any(CONFIG_KUNIT = "y", CONFIG_KUNIT = "m"))]
#[no_mangle]
pub unsafe extern "C" fn prandom_warmup(state: *mut bindings::rnd_state) {
    // SAFETY: forwarded from the caller contract.
    unsafe { prandom_warmup_impl(state) }
}

#[cfg(CONFIG_SMP)]
#[inline]
unsafe fn per_cpu_ptr<T>(ptr: *mut T, cpu: u32) -> *mut T {
    let offsets = core::ptr::addr_of!(bindings::__per_cpu_offset).cast::<kernel::ffi::c_ulong>();
    // SAFETY: callers only supply CPUs present in `cpu_possible_mask`; those IDs
    // are below `nr_cpu_ids` and hence below `NR_CPUS`, so this index is inside
    // the kernel's `__per_cpu_offset[NR_CPUS]` array.
    let offset = unsafe { offsets.add(cpu as usize).read() };
    (ptr as usize).wrapping_add(offset as usize) as *mut T
}

#[cfg(not(CONFIG_SMP))]
#[inline]
unsafe fn per_cpu_ptr<T>(ptr: *mut T, cpu: u32) -> *mut T {
    let _ = cpu;
    ptr
}

#[cfg(CONFIG_SMP)]
#[inline]
unsafe fn cpu_possible(cpu: u32) -> bool {
    let possible = core::ptr::addr_of_mut!(bindings::__cpu_possible_mask);
    // SAFETY: `__cpu_possible_mask` is a valid cpumask object. It is read-only
    // here and fixed at boot, matching upstream `for_each_possible_cpu()` use.
    // `cpumask_test_cpu()` is a simple bitmap test; implement that primitive in
    // Rust rather than adding a C helper. The caller scans below `nr_cpu_ids`,
    // which is bounded by `NR_CPUS`, so the selected bitmap word exists.
    unsafe {
        let bits = core::ptr::addr_of!((*possible).bits);
        let word = cpu as usize / bindings::BITS_PER_LONG as usize;
        let bit = cpu as usize % bindings::BITS_PER_LONG as usize;
        ((*bits)[word] & (1 as kernel::ffi::c_ulong) << bit) != 0
    }
}

#[inline]
fn seed_word(x: u32, minimum: u32) -> u32 {
    if x < minimum {
        x + minimum
    } else {
        x
    }
}

#[inline]
unsafe fn seed_one_possible_cpu(pcpu_state: *mut bindings::rnd_state, cpu: u32) {
    // SAFETY: the caller supplies the base of a valid per-cpu `rnd_state`
    // allocation and `cpu` is a possible CPU.
    let state = unsafe { per_cpu_ptr(pcpu_state, cpu) };
    let mut seeds = [0u32; 4];

    // SAFETY: `seeds` is valid for writing its complete 16-byte object. The
    // resulting u32 values are interpreted in native byte order exactly as in
    // the upstream C array.
    unsafe {
        bindings::get_random_bytes(
            seeds.as_mut_ptr().cast::<c_void>(),
            core::mem::size_of_val(&seeds),
        )
    };

    // SAFETY: `state` denotes the per-CPU object selected above. Each field is
    // a valid 32-bit state word. Atomic stores preserve the upstream field
    // contents without assuming deterministic concurrent whole-state access.
    unsafe {
        atomic_u32(core::ptr::addr_of_mut!((*state).s1).cast::<u32>())
            .store(seed_word(seeds[0], 2), Ordering::Relaxed);
        atomic_u32(core::ptr::addr_of_mut!((*state).s2).cast::<u32>())
            .store(seed_word(seeds[1], 8), Ordering::Relaxed);
        atomic_u32(core::ptr::addr_of_mut!((*state).s3).cast::<u32>())
            .store(seed_word(seeds[2], 16), Ordering::Relaxed);
        atomic_u32(core::ptr::addr_of_mut!((*state).s4).cast::<u32>())
            .store(seed_word(seeds[3], 128), Ordering::Relaxed);
        prandom_warmup_impl(state);
    }
}

/// Seed every possible CPU instance of a per-CPU random state.
///
/// The entropy source remains the kernel's normal `get_random_bytes()` service;
/// it is a dependency, not a fallback implementation of this file.
///
/// # Safety
///
/// `pcpu_state` must be the base address of a valid per-cpu `struct rnd_state`
/// allocation. As upstream, this function does not serialize against concurrent
/// consumers of those states; it is normally reached through `prandom_init_once`
/// before the corresponding users.
#[export]
pub unsafe extern "C" fn prandom_seed_full_state(pcpu_state: *mut bindings::rnd_state) {
    #[cfg(CONFIG_SMP)]
    {
        let mut cpu = 0u32;
        while cpu < kernel::cpu::nr_cpu_ids() {
            // SAFETY: `cpu` is in the scanned `nr_cpu_ids` range; the mask test
            // selects exactly the possible CPUs iterated by upstream.
            if unsafe { cpu_possible(cpu) } {
                // SAFETY: `pcpu_state` and this possible CPU satisfy the helper
                // contract established by the outer caller.
                unsafe { seed_one_possible_cpu(pcpu_state, cpu) };
            }
            cpu += 1;
        }
    }

    #[cfg(not(CONFIG_SMP))]
    {
        // SAFETY: on UP, upstream `for_each_possible_cpu()` is exactly CPU 0.
        unsafe { seed_one_possible_cpu(pcpu_state, 0) };
    }
}

kernel::export_c_symbol!(prandom_u32_state);
kernel::export_c_symbol!(prandom_bytes_state);
#[cfg(any(CONFIG_KUNIT = "y", CONFIG_KUNIT = "m"))]
kernel::export_c_symbol_ns!(prandom_warmup, "EXPORTED_FOR_KUNIT_TESTING");
kernel::export_c_symbol!(prandom_seed_full_state);

struct Random32Module;

impl kernel::Module for Random32Module {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(Self)
    }
}

module! {
    type: Random32Module,
    name: "random32",
    authors: ["Linux kernel contributors", "Linux Rust migration contributors"],
    description: "State-based LFSR113 pseudo-random generator implemented in Rust",
    license: "GPL",
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(random32_rust)]
mod tests {
    use super::*;

    const BOUNDARY_VECTORS: [(u32, u32); 4] = [
        (1, 3484351685),
        (2, 2623130059),
        (3, 3125133893),
        (4, 984847254),
    ];

    const TAUS113_VECTORS: [(u32, u32, u32); 100] = [
        (931557656, 959, 2975593782),
        (1339693295, 876, 3887776532),
        (1545556285, 961, 1615538833),
        (601730776, 723, 1776162651),
        (1027516047, 687, 511983079),
        (416526298, 700, 916156552),
        (1395522032, 652, 2222063676),
        (366221443, 617, 2992857763),
        (1539836965, 714, 3783265725),
        (556206671, 994, 799626459),
        (684907218, 799, 367789491),
        (2121230701, 931, 2115467001),
        (1668516451, 644, 3620590685),
        (768046066, 883, 2034077390),
        (1989159136, 833, 1195767305),
        (536585145, 996, 3577259204),
        (1008129373, 642, 1478080776),
        (1740775604, 939, 1264980372),
        (1967883163, 508, 10734624),
        (1923019697, 730, 3821419629),
        (442079932, 560, 3440032343),
        (1961302714, 845, 841962572),
        (2030205964, 962, 1325144227),
        (1160407529, 507, 240940858),
        (635482502, 779, 4200489746),
        (1252788931, 699, 867195434),
        (1961817131, 719, 668237657),
        (1071468216, 983, 917876630),
        (1281848367, 932, 1003100039),
        (582537119, 780, 1127273778),
        (1973672777, 853, 1071368872),
        (1896756996, 762, 1127851055),
        (847917054, 500, 1717499075),
        (1240520510, 951, 2849576657),
        (1685071682, 567, 1961810396),
        (1516232129, 557, 3173877),
        (1208118903, 612, 1613145022),
        (1817269927, 693, 4279122573),
        (1510091701, 717, 638191229),
        (365916850, 807, 600424314),
        (399324359, 702, 1803598116),
        (1318480274, 779, 2074237022),
        (697758115, 840, 1483639402),
        (1696507773, 840, 577415447),
        (2081979121, 981, 3041486449),
        (955646687, 742, 3846494357),
        (1250683506, 749, 836419859),
        (595003102, 534, 366794109),
        (47485338, 558, 3521120834),
        (619433479, 610, 3991783875),
        (704096520, 518, 4139493852),
        (1712224984, 606, 2393312003),
        (1318233152, 922, 3880361134),
        (855572992, 761, 1472974787),
        (64721421, 703, 683860550),
        (678931758, 840, 380616043),
        (692711973, 778, 1382361947),
        (677703619, 530, 2826914161),
        (92393223, 586, 1522128471),
        (1222592920, 743, 3466726667),
        (358288986, 695, 1091956998),
        (1935056945, 958, 514864477),
        (735675993, 990, 1294239989),
        (1560089402, 897, 2238551287),
        (70616361, 829, 22483098),
        (368234700, 731, 2913875084),
        (20221190, 879, 1564152970),
        (539444654, 682, 1835141259),
        (1314987297, 840, 1801114136),
        (2019295544, 645, 3286438930),
        (469023838, 716, 1637918202),
        (1843754496, 653, 2562092152),
        (400672036, 809, 4264212785),
        (404722249, 965, 2704116999),
        (600702209, 758, 584979986),
        (519953954, 667, 2574436237),
        (1658071126, 694, 2214569490),
        (420480037, 749, 3430010866),
        (690103647, 969, 3700758083),
        (1029424799, 937, 3787746841),
        (2012608669, 506, 3362628973),
        (1535432887, 998, 42610943),
        (1330635533, 857, 3040806504),
        (1223800550, 539, 3954229517),
        (1322411537, 680, 3223250324),
        (1877847898, 945, 2915147143),
        (1646356099, 874, 965988280),
        (805687536, 744, 4032277920),
        (1948093210, 633, 1346597684),
        (392609744, 783, 1636083295),
        (690241304, 770, 1201031298),
        (1360302965, 696, 1665394461),
        (1220090946, 780, 1316922812),
        (447092251, 500, 3438743375),
        (1613868791, 592, 828546883),
        (523430951, 548, 2552392304),
        (726692899, 810, 1656872867),
        (1364340021, 836, 3710513486),
        (1986257729, 931, 935013962),
        (407983964, 921, 728767059),
    ];

    #[inline]
    fn lcg(x: u32) -> u32 {
        x.wrapping_mul(69_069)
    }

    fn test_seed(seed: u32) -> bindings::rnd_state {
        let s1 = seed_word(lcg(seed), 2);
        let s2 = seed_word(lcg(s1), 8);
        let s3 = seed_word(lcg(s2), 16);
        let s4 = seed_word(lcg(s3), 128);
        bindings::rnd_state { s1, s2, s3, s4 }
    }

    fn warmed_state(seed: u32) -> bindings::rnd_state {
        let mut state = test_seed(seed);
        // SAFETY: the state is local, valid, and exclusively owned here.
        unsafe { prandom_warmup(core::ptr::addr_of_mut!(state)) };
        state
    }

    #[test]
    fn seed_boundary_vectors_match_upstream() {
        for (seed, expected) in BOUNDARY_VECTORS {
            let mut state = warmed_state(seed);
            // SAFETY: the state is local, valid, and exclusively owned here.
            let got = unsafe { prandom_u32_state(core::ptr::addr_of_mut!(state)) };
            assert_eq!(got, expected);
        }
    }

    #[test]
    fn gsl_taus113_vectors_match_upstream() {
        for (seed, iteration, expected) in TAUS113_VECTORS {
            let mut state = warmed_state(seed);
            for _ in 0..iteration - 1 {
                // SAFETY: the state is local, valid, and exclusively owned here.
                unsafe { prandom_u32_state(core::ptr::addr_of_mut!(state)) };
            }
            // SAFETY: as above.
            let got = unsafe { prandom_u32_state(core::ptr::addr_of_mut!(state)) };
            assert_eq!(got, expected);
        }
    }

    #[test]
    fn byte_tail_is_lsb_first_and_consumes_a_whole_word() {
        let mut state = warmed_state(1);
        let mut buf = [0u8; 3];

        // SAFETY: state and buffer are valid and exclusively owned. A 3-byte
        // request consumes one complete u32 and emits only its low three bytes.
        unsafe {
            prandom_bytes_state(
                core::ptr::addr_of_mut!(state),
                buf.as_mut_ptr().cast::<c_void>(),
                buf.len(),
            )
        };
        assert_eq!(buf, [0xc5, 0xfc, 0xae]);

        // SAFETY: as above. The next output must be the second post-warmup
        // word, proving that the short byte request consumed the first word.
        let next = unsafe { prandom_u32_state(core::ptr::addr_of_mut!(state)) };
        assert_eq!(next, 0x99d82c78);
    }

    #[test]
    fn full_words_use_native_endian_unaligned_storage() {
        let mut state = warmed_state(1);
        let mut buf = [0xa5u8; 20];
        let expected16: [u8; 16] = if cfg!(target_endian = "little") {
            [
                0xc5, 0xfc, 0xae, 0xcf, 0x78, 0x2c, 0xd8, 0x99, 0xf2, 0x65, 0x46, 0xc9, 0xf9, 0xe6,
                0x78, 0x60,
            ]
        } else {
            [
                0xcf, 0xae, 0xfc, 0xc5, 0x99, 0xd8, 0x2c, 0x78, 0xc9, 0x46, 0x65, 0xf2, 0x60, 0x78,
                0xe6, 0xf9,
            ]
        };

        // SAFETY: writing 16 bytes at offset one exercises unaligned storage
        // while remaining inside the 20-byte buffer.
        unsafe {
            prandom_bytes_state(
                core::ptr::addr_of_mut!(state),
                buf.as_mut_ptr().add(1).cast::<c_void>(),
                16,
            )
        };
        assert_eq!(buf[0], 0xa5);
        assert_eq!(&buf[1..17], &expected16);
        assert_eq!(buf[17], 0xa5);
    }

    #[test]
    fn mixed_full_word_and_tail_order_is_endian_exact() {
        let mut state = warmed_state(1);
        let mut buf = [0u8; 7];
        let expected7: [u8; 7] = if cfg!(target_endian = "little") {
            [0xc5, 0xfc, 0xae, 0xcf, 0x78, 0x2c, 0xd8]
        } else {
            [0xcf, 0xae, 0xfc, 0xc5, 0x78, 0x2c, 0xd8]
        };

        // SAFETY: state and buffer are valid and exclusively owned.
        unsafe {
            prandom_bytes_state(
                core::ptr::addr_of_mut!(state),
                buf.as_mut_ptr().cast::<c_void>(),
                buf.len(),
            )
        };
        assert_eq!(buf, expected7);
    }

    #[test]
    fn zero_length_byte_request_neither_writes_nor_advances() {
        let mut state = warmed_state(1);
        let mut buf = [0x5au8; 4];

        // SAFETY: a zero-length request does not dereference the buffer.
        unsafe {
            prandom_bytes_state(
                core::ptr::addr_of_mut!(state),
                buf.as_mut_ptr().cast::<c_void>(),
                0,
            )
        };
        assert_eq!(buf, [0x5a; 4]);

        // SAFETY: state is valid and exclusively owned.
        let first = unsafe { prandom_u32_state(core::ptr::addr_of_mut!(state)) };
        assert_eq!(first, 0xcfaefcc5);
    }
}
