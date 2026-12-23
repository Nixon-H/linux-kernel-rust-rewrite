// SPDX-License-Identifier: GPL-2.0-only
//! Pure-Rust migration of Linux 7.3.7 lib/math/prime_numbers.c — exact transcription.
//! No C fallback implementation, no C export shim. File-scope RCU/mutex state is
//! accessed through primitive-only helpers; the sieve algorithm, the small-primes
//! bitmap data, and all control flow are pure Rust below.
//!
//! Target note: the tree is x86_64-only, so the upstream `BITS_PER_LONG == 64`
//! small_primes initializer branch is transcribed (upstream also has a 32-bit
//! branch and an `#error` for other widths).

use kernel::bindings;
use kernel::ffi::{c_int, c_ulong, c_void};
use kernel::prelude::*;

const BITS_PER_LONG: c_ulong = 64;

unsafe extern "C" {
    /* primitive-only helpers (rust/helpers/prime_numbers.c) */
    fn rust_helper_prime_mutex_lock();
    fn rust_helper_prime_mutex_unlock();
    fn rust_helper_prime_rcu_dereference(slot: *mut c_void) -> *mut c_void;
    fn rust_helper_prime_rcu_dereference_protected(slot: *mut c_void) -> *mut c_void;
    fn rust_helper_prime_rcu_assign_pointer(slot: *mut c_void, v: *mut c_void);
    fn rust_helper_prime_kmalloc_primes(nbits: c_ulong) -> *mut c_void;
    fn rust_helper_prime_kfree(p: *mut c_void);
    fn rust_helper_prime_kfree_rcu(p: *mut c_void);
    fn rust_helper_prime_clear_bit(nr: c_ulong, addr: *mut c_ulong);
    fn rust_helper_prime_test_bit(nr: c_ulong, addr: *const c_ulong) -> c_int;
    fn rust_helper_prime_bug_on(cond: c_int);
    fn rust_helper_prime_primes_offset() -> c_ulong;

    /* direct links to already-migrated pure-Rust exports */
    fn int_sqrt(x: c_ulong) -> c_ulong;
    fn _find_next_bit(addr: *const c_ulong, nbits: c_ulong, start: c_ulong) -> c_ulong;
}

/* ---- exact upstream struct layout (lib/math/prime_numbers_private.h) ----
 * struct primes {
 *     struct rcu_head rcu;        // two pointers, 16 bytes on x86_64
 *     unsigned long last, sz;
 *     unsigned long primes[];     // flexible array member
 * };
 * The private header is outside the bindgen surface, so the layout is
 * replicated here. repr(C) applies C layout rules; the rcu head is never
 * accessed from Rust (kfree_rcu handles it helper-side at offset 0). */
#[repr(C)]
struct PrimesHeader {
    rcu_next: c_ulong,
    rcu_func: c_ulong,
    last: c_ulong,
    sz: c_ulong,
    /* flexible array `primes[]` begins immediately after `sz` */
}

const PRIMES_HEADER_SIZE: c_ulong = core::mem::size_of::<PrimesHeader>() as c_ulong;

/* small_primes: upstream 64-bit branch.
 * .last = 61, .sz = 64, .primes = { BIT(2)|BIT(3)|...|BIT(61) } */
#[repr(C)]
struct SmallPrimes {
    rcu_next: c_ulong,
    rcu_func: c_ulong,
    last: c_ulong,
    sz: c_ulong,
    primes0: c_ulong,
}

static SMALL_PRIMES: SmallPrimes = SmallPrimes {
    rcu_next: 0,
    rcu_func: 0,
    last: 61,
    sz: 64,
    primes0: (1 as c_ulong) << 2
        | (1 as c_ulong) << 3
        | (1 as c_ulong) << 5
        | (1 as c_ulong) << 7
        | (1 as c_ulong) << 11
        | (1 as c_ulong) << 13
        | (1 as c_ulong) << 17
        | (1 as c_ulong) << 19
        | (1 as c_ulong) << 23
        | (1 as c_ulong) << 29
        | (1 as c_ulong) << 31
        | (1 as c_ulong) << 37
        | (1 as c_ulong) << 41
        | (1 as c_ulong) << 43
        | (1 as c_ulong) << 47
        | (1 as c_ulong) << 53
        | (1 as c_ulong) << 59
        | (1 as c_ulong) << 61,
};

/* static const struct primes __rcu *primes = RCU_INITIALIZER(&small_primes);
 * RCU_INITIALIZER is a plain initializer cast; all later accesses are through
 * the RCU helper primitives on the address of this slot. */
static mut PRIMES: *mut c_void = core::ptr::addr_of!(SMALL_PRIMES) as *mut c_void;

#[inline(always)]
unsafe fn primes_slot() -> *mut c_void {
    core::ptr::addr_of_mut!(PRIMES) as *mut c_void
}

/* layout accessors — byte arithmetic exactly matching the C layout above */
#[inline(always)]
unsafe fn primes_last(p: *const c_void) -> c_ulong {
    unsafe { (*(p as *const PrimesHeader)).last }
}

#[inline(always)]
unsafe fn primes_sz(p: *const c_void) -> c_ulong {
    unsafe { &*(p as *const PrimesHeader) }.sz
}

#[inline(always)]
unsafe fn primes_set_last(p: *mut c_void, v: c_ulong) {
    unsafe { (*(p as *mut PrimesHeader)).last = v };
}

#[inline(always)]
unsafe fn primes_set_sz(p: *mut c_void, v: c_ulong) {
    unsafe { (*(p as *mut PrimesHeader)).sz = v };
}

#[inline(always)]
unsafe fn primes_bitmap(p: *mut c_void) -> *mut c_ulong {
    unsafe { (p as *mut u8).add(PRIMES_HEADER_SIZE as usize) as *mut c_ulong }
}

#[inline(always)]
unsafe fn primes_bitmap_const(p: *const c_void) -> *const c_ulong {
    unsafe { (p as *const u8).add(PRIMES_HEADER_SIZE as usize) as *const c_ulong }
}

/* DIV_ROUND_UP(nbits, BITS_PER_LONG) * sizeof(unsigned long) — the exact
 * arithmetic of bitmap_size() = BITS_TO_LONGS(nbits) * sizeof(long). */
#[inline(always)]
fn bitmap_size_bytes(nbits: c_ulong) -> c_ulong {
    let bits_to_longs = (nbits + (BITS_PER_LONG - 1)) / BITS_PER_LONG;
    bits_to_longs * 8
}

/* roundup(x, y) = (((x) + (y - 1)) / y) * y — exact macro arithmetic. */
#[inline(always)]
fn roundup_prime(x: c_ulong, y: c_ulong) -> c_ulong {
    x.wrapping_add(y - 1) / y * y
}

/* round_up(x, y) = ((((x)-1) | (y-1)) + 1) for power-of-two y — exact macro. */
#[inline(always)]
fn round_up_prime(x: c_ulong, y: c_ulong) -> c_ulong {
    (x.wrapping_sub(1) | (y - 1)).wrapping_add(1)
}

/* bool slow_is_prime_number(unsigned long x)
 * Exported (non-static) under CONFIG_PRIME_NUMBERS_KUNIT_TEST, static otherwise —
 * the cfg-gated export below handles visibility; the body is shared. */
fn slow_is_prime_number_impl(x: c_ulong) -> bool {
    let mut y = unsafe { int_sqrt(x) };

    while y > 1 {
        if x % y == 0 {
            break;
        }
        y -= 1;
    }

    y == 1
}

#[cfg(any(CONFIG_PRIME_NUMBERS_KUNIT_TEST = "y", CONFIG_PRIME_NUMBERS_KUNIT_TEST = "m"))]
#[no_mangle]
/// Exact upstream slow trial-division primality test (test-export build).
pub unsafe extern "C" fn slow_is_prime_number(x: c_ulong) -> bool {
    slow_is_prime_number_impl(x)
}

/* static unsigned long slow_next_prime_number(unsigned long x) */
fn slow_next_prime_number(x: c_ulong) -> c_ulong {
    let mut x = x;
    loop {
        if x >= c_ulong::MAX {
            break;
        }
        x = x.wrapping_add(1);
        if slow_is_prime_number_impl(x) {
            break;
        }
    }
    x
}

/* static unsigned long clear_multiples(unsigned long x, unsigned long *p,
 *                                      unsigned long start, unsigned long end) */
unsafe fn clear_multiples(x: c_ulong, p: *mut c_ulong, start: c_ulong, end: c_ulong) -> c_ulong {
    let mut m = (2 as c_ulong).wrapping_mul(x);

    if m < start {
        m = roundup_prime(start, x);
    }

    while m < end {
        unsafe { rust_helper_prime_clear_bit(m, p) };
        m = m.wrapping_add(x);
    }

    x
}

/* static bool expand_to_next_prime(unsigned long x) */
unsafe fn expand_to_next_prime(x: c_ulong) -> bool {
    /* Bertrand's Postulate doubling, exactly upstream. */
    let mut sz = (2 as c_ulong).wrapping_mul(x);
    if sz < x {
        return false;
    }

    sz = round_up_prime(sz, BITS_PER_LONG);
    let new = unsafe { rust_helper_prime_kmalloc_primes(sz) };
    if new.is_null() {
        return false;
    }

    unsafe { rust_helper_prime_mutex_lock() };
    let p = unsafe { rust_helper_prime_rcu_dereference_protected(primes_slot()) };
    if x < unsafe { primes_last(p) } {
        unsafe { rust_helper_prime_kfree(new) };
        unsafe { rust_helper_prime_mutex_unlock() };
        return true;
    }

    /* Sieve of Eratosthenes — exact upstream sequence:
     * fill new, copy the existing sieve over it, then clear multiples. */
    let new_bits = unsafe { primes_bitmap(new) };
    let nbits_len = bitmap_size_bytes(sz);
    /* bitmap_fill generic path is memset(dst, 0xff, len) — byte-oriented. */
    unsafe { core::ptr::write_bytes(new_bits as *mut u8, 0xff, nbits_len as usize) };
    let p_bits = unsafe { primes_bitmap_const(p) };
    let copy_len = bitmap_size_bytes(unsafe { primes_sz(p) });
    unsafe { core::ptr::copy_nonoverlapping(p_bits, new_bits, (copy_len / 8) as usize) };

    let p_sz = unsafe { primes_sz(p) };
    let mut y = 2 as c_ulong;
    while y < sz {
        let last = unsafe { clear_multiples(y, new_bits, p_sz, sz) };
        unsafe { primes_set_last(new, last) };
        y = unsafe { _find_next_bit(new_bits, sz, y.wrapping_add(1)) };
    }
    unsafe { primes_set_sz(new, sz) };

    if unsafe { primes_last(new) } <= x {
        unsafe { rust_helper_prime_bug_on(1) };
    }

    unsafe { rust_helper_prime_rcu_assign_pointer(primes_slot(), new) };
    if p != core::ptr::addr_of!(SMALL_PRIMES) as *mut c_void {
        unsafe { rust_helper_prime_kfree_rcu(p) };
    }

    unsafe { rust_helper_prime_mutex_unlock() };
    true
}

/* static void free_primes(void) — upstream __exit path */
unsafe fn free_primes() {
    unsafe { rust_helper_prime_mutex_lock() };
    let p = unsafe { rust_helper_prime_rcu_dereference_protected(primes_slot()) };
    if p != core::ptr::addr_of!(SMALL_PRIMES) as *mut c_void {
        unsafe {
            rust_helper_prime_rcu_assign_pointer(
                primes_slot(),
                core::ptr::addr_of!(SMALL_PRIMES) as *mut c_void,
            )
        };
        unsafe { rust_helper_prime_kfree_rcu(p) };
    }
    unsafe { rust_helper_prime_mutex_unlock() };
}

/// Return the next prime number larger than `x`.
///
/// Exact upstream rcu read-side fast path with sieve expansion fallback.
///
/// # Safety
/// Same calling context as the upstream exported symbol.
#[no_mangle]
pub unsafe extern "C" fn next_prime_number(x: c_ulong) -> c_ulong {
    let mut x = x;
    unsafe { bindings::rcu_read_lock() };
    let mut p = unsafe { rust_helper_prime_rcu_dereference(primes_slot()) };
    while x >= unsafe { primes_last(p) } {
        unsafe { bindings::rcu_read_unlock() };

        if !unsafe { expand_to_next_prime(x) } {
            return slow_next_prime_number(x);
        }

        unsafe { bindings::rcu_read_lock() };
        p = unsafe { rust_helper_prime_rcu_dereference(primes_slot()) };
    }
    x = unsafe { _find_next_bit(primes_bitmap_const(p), primes_last(p), x.wrapping_add(1)) };
    unsafe { bindings::rcu_read_unlock() };

    x
}
kernel::export_c_symbol!(next_prime_number);

/// Test whether `x` is prime.
///
/// Exact upstream rcu read-side fast path with sieve expansion fallback.
///
/// # Safety
/// Same calling context as the upstream exported symbol.
#[no_mangle]
pub unsafe extern "C" fn is_prime_number(x: c_ulong) -> bool {
    unsafe { bindings::rcu_read_lock() };
    let mut p = unsafe { rust_helper_prime_rcu_dereference(primes_slot()) };
    while x >= unsafe { primes_sz(p) } {
        unsafe { bindings::rcu_read_unlock() };

        if !unsafe { expand_to_next_prime(x) } {
            return slow_is_prime_number_impl(x);
        }

        unsafe { bindings::rcu_read_lock() };
        p = unsafe { rust_helper_prime_rcu_dereference(primes_slot()) };
    }
    let result = unsafe { rust_helper_prime_test_bit(x, primes_bitmap_const(p)) } != 0;
    unsafe { bindings::rcu_read_unlock() };

    result
}
kernel::export_c_symbol!(is_prime_number);

/* void with_primes(void *ctx, primes_fn fn) — KUnit-test-only export. */
#[cfg(any(CONFIG_PRIME_NUMBERS_KUNIT_TEST = "y", CONFIG_PRIME_NUMBERS_KUNIT_TEST = "m"))]
#[no_mangle]
pub unsafe extern "C" fn with_primes(ctx: *mut c_void, f: unsafe extern "C" fn(*mut c_void, *const c_void)) {
    unsafe { bindings::rcu_read_lock() };
    let p = unsafe { rust_helper_prime_rcu_dereference(primes_slot()) };
    unsafe { f(ctx, p as *const c_void) };
    unsafe { bindings::rcu_read_unlock() };
}
#[cfg(any(CONFIG_PRIME_NUMBERS_KUNIT_TEST = "y", CONFIG_PRIME_NUMBERS_KUNIT_TEST = "m"))]
kernel::export_c_symbol!(with_primes);
#[cfg(any(CONFIG_PRIME_NUMBERS_KUNIT_TEST = "y", CONFIG_PRIME_NUMBERS_KUNIT_TEST = "m"))]
kernel::export_c_symbol!(slow_is_prime_number);

struct PrimeNumbersModule;

impl kernel::Module for PrimeNumbersModule {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        /* Layout cross-check: the replicated struct header must place the
         * flexible array exactly where the real C struct does — every bitmap
         * access depends on this offset. */
        let truth = unsafe { rust_helper_prime_primes_offset() };
        if truth != PRIMES_HEADER_SIZE {
            unsafe { rust_helper_prime_bug_on(1) };
        }
        Ok(Self)
    }
}

impl Drop for PrimeNumbersModule {
    fn drop(&mut self) {
        /* module_exit(primes_exit) — exact upstream exit path. */
        unsafe { free_primes() };
    }
}

module! {
    type: PrimeNumbersModule,
    name: "prime_numbers",
    authors: ["Linux kernel contributors", "Linux Rust migration contributors"],
    description: "Prime number library implemented in Rust",
    license: "GPL",
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(prime_numbers_rust)]
mod tests {
    use super::*;

    const SMALL_PRIMES_LIST: [c_ulong; 18] = [
        2, 3, 5, 7, 11, 13, 17, 19, 23, 29, 31, 37, 41, 43, 47, 53, 59, 61,
    ];

    #[test]
    fn small_primes_lookup_correct() {
        /* every prime in the static sieve must report prime */
        for &p in SMALL_PRIMES_LIST.iter() {
            assert!(unsafe { is_prime_number(p) });
        }
        /* composites in range must report composite */
        for c in [4 as c_ulong, 6, 8, 9, 10, 12, 25, 27, 33, 49, 51, 57] {
            assert!(!unsafe { is_prime_number(c) });
        }
    }

    #[test]
    fn next_prime_small_sequence() {
        /* exact successor chain within the static sieve */
        let cases: [(c_ulong, c_ulong); 8] = [
            (1, 2), (2, 3), (3, 5), (4, 5), (5, 7), (10, 11), (60, 61), (61, 67),
        ];
        for (x, expect) in cases {
            assert_eq!(unsafe { next_prime_number(x) }, expect);
        }
    }

    #[test]
    fn expansion_preserves_correctness() {
        /* force sieve expansion past the static table (last=61) and verify
         * against independent trial division */
        let p = unsafe { next_prime_number(61) };
        assert_eq!(p, 67);
        assert!(unsafe { is_prime_number(67) });
        assert!(!unsafe { is_prime_number(68) });
        assert!(unsafe { is_prime_number(97) });
        assert!(!unsafe { is_prime_number(91) });
        /* after expansion, sequential primes must form a correct chain */
        let mut x = 61 as c_ulong;
        let expect = [67 as c_ulong, 71, 73, 79, 83, 89, 97, 101, 103, 107, 109, 113];
        for e in expect {
            x = unsafe { next_prime_number(x) };
            assert_eq!(x, e);
        }
    }

    #[test]
    fn trial_division_engine_correct() {
        /* slow path agrees with known values, including non-prime edge cases */
        assert!(slow_is_prime_number_impl(2));
        assert!(slow_is_prime_number_impl(3));
        assert!(!slow_is_prime_number_impl(4));
        assert!(slow_is_prime_number_impl(7919));
        assert!(!slow_is_prime_number_impl(7920));
        assert!(slow_is_prime_number_impl(104729));
    }

    #[test]
    fn sieve_agrees_with_trial_division() {
        /* differential check across the expansion boundary: every number in
         * a range crossing past the static table must agree with the slow path */
        for x in (50 as c_ulong)..150 {
            assert_eq!(
                unsafe { is_prime_number(x) },
                slow_is_prime_number_impl(x)
            );
        }
    }
}
