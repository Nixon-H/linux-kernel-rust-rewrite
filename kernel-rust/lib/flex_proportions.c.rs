// SPDX-License-Identifier: GPL-2.0

//! Rust implementation of Linux's floating proportions with flexible aging periods.
//!
//! The implementation preserves the upstream lazy numerator-aging algorithm, approximate percpu
//! counter semantics, sequence-counter protocol, raw-spinlock/IRQ-context behavior, integer type
//! conversions, and wrapping arithmetic. Kernel primitive wrappers are used only where upstream
//! exposes the primitive as a C macro or inline function (local IRQ masking, seqcount operations,
//! and raw spinlock initialization). There is no C fallback implementation of this file and no C
//! export shim. None of these functions is module-exported upstream, so no export metadata is
//! emitted here either.

use kernel::bindings;
use kernel::ffi::{c_int, c_long, c_ulong};
use kernel::prelude::*;
use kernel::sync::atomic::{Relaxed, atomic_load, atomic_store};


#[inline]
unsafe fn read_once_i64(ptr: *const i64) -> i64 {
    // SAFETY: caller guarantees valid, aligned, live storage. A relaxed kernel atomic load is the
    // LKMM-compatible representation of the intentionally racy upstream scalar read.
    unsafe { atomic_load(ptr.cast_mut(), Relaxed) }
}

#[cfg(not(CONFIG_SMP))]
#[inline]
unsafe fn write_once_i64(ptr: *mut i64, value: i64) {
    // SAFETY: caller guarantees valid, aligned, live storage. A relaxed kernel atomic store is the
    // LKMM-compatible representation of the upstream scalar write.
    unsafe { atomic_store(ptr, value, Relaxed) };
}

#[inline]
unsafe fn read_once_u32(ptr: *const u32) -> u32 {
    // SAFETY: same storage contract as read_once_i64.
    unsafe { atomic_load(ptr.cast_mut(), Relaxed) }
}

#[inline]
unsafe fn write_once_u32(ptr: *mut u32, value: u32) {
    // SAFETY: same storage contract as write_once_i64.
    unsafe { atomic_store(ptr, value, Relaxed) };
}

const FPROP_FRAC_SHIFT: u32 = bindings::FPROP_FRAC_SHIFT;
const FPROP_FRAC_BASE_ULONG: c_ulong = bindings::FPROP_FRAC_BASE as c_ulong;

#[cfg(any(CONFIG_NR_CPUS = "1", CONFIG_FORCE_NR_CPUS))]
#[inline]
fn nr_cpu_ids() -> u32 {
    bindings::NR_CPUS
}

#[cfg(not(any(CONFIG_NR_CPUS = "1", CONFIG_FORCE_NR_CPUS)))]
#[inline]
fn nr_cpu_ids() -> u32 {
    // SAFETY: `nr_cpu_ids` is initialized during early boot before any fprop object can be used.
    // This is the same external object read by the upstream C macro expansion.
    unsafe { bindings::nr_cpu_ids }
}

/// Compute the upstream `PROP_BATCH` expression.
///
/// `nr_cpu_ids` is nonzero in every valid kernel. The zero case is nevertheless expressed exactly
/// like `fls(0) - 1` so the expression has no hidden Rust arithmetic trap.
#[inline]
fn prop_batch() -> i32 {
    let nr = nr_cpu_ids();
    let ilog2 = 31i32 - nr.leading_zeros() as i32;
    8i32.wrapping_mul(1i32.wrapping_add(ilog2))
}

#[cfg(CONFIG_SMP)]
unsafe fn percpu_counter_init(
    fbc: *mut bindings::percpu_counter,
    amount: i64,
    gfp: bindings::gfp_t,
    key: *mut bindings::lock_class_key,
) -> c_int {
    // SAFETY: `fbc` is valid for initialization by the caller, and `key` is a pinned static lock
    // class key. This is the exact SMP primitive used by the upstream `percpu_counter_init` macro.
    unsafe { bindings::__percpu_counter_init_many(fbc, amount, gfp, 1, key) }
}

#[cfg(not(CONFIG_SMP))]
unsafe fn percpu_counter_init(
    fbc: *mut bindings::percpu_counter,
    amount: i64,
    _gfp: bindings::gfp_t,
    _key: *mut bindings::lock_class_key,
) -> c_int {
    // SAFETY: `fbc` is valid for initialization by the caller. UP percpu counters are a single
    // scalar and initialization cannot fail upstream.
    unsafe { write_once_i64(core::ptr::addr_of_mut!((*fbc).count), amount) };
    0
}

#[cfg(CONFIG_SMP)]
unsafe fn percpu_counter_destroy(fbc: *mut bindings::percpu_counter) {
    // SAFETY: `fbc` was successfully initialized and ownership is transferred by the caller.
    unsafe { bindings::percpu_counter_destroy_many(fbc, 1) };
}

#[cfg(not(CONFIG_SMP))]
unsafe fn percpu_counter_destroy(_fbc: *mut bindings::percpu_counter) {
    // UP destruction is a no-op upstream.
}

#[cfg(CONFIG_SMP)]
unsafe fn percpu_counter_set(fbc: *mut bindings::percpu_counter, amount: i64) {
    // SAFETY: `fbc` is a live initialized percpu counter.
    unsafe { bindings::percpu_counter_set(fbc, amount) };
}

#[cfg(not(CONFIG_SMP))]
unsafe fn percpu_counter_set(fbc: *mut bindings::percpu_counter, amount: i64) {
    // SAFETY: `fbc` is a live initialized UP percpu counter.
    unsafe { write_once_i64(core::ptr::addr_of_mut!((*fbc).count), amount) };
}

#[cfg(CONFIG_SMP)]
unsafe fn percpu_counter_add_batch(fbc: *mut bindings::percpu_counter, amount: i64, batch: i32) {
    // SAFETY: `fbc` is a live initialized percpu counter. The exported kernel primitive retains
    // the exact SMP batching, interrupt, and locking behavior.
    unsafe { bindings::percpu_counter_add_batch(fbc, amount, batch) };
}

#[cfg(not(CONFIG_SMP))]
unsafe fn percpu_counter_add_batch(fbc: *mut bindings::percpu_counter, amount: i64, _batch: i32) {
    // SAFETY: `fbc` is a live initialized UP percpu counter. The irqsave/restore pair is the
    // upstream UP implementation; signed overflow is explicitly wrapping just as the kernel's
    // `-fno-strict-overflow` C build semantics require.
    unsafe {
        let flags = bindings::local_irq_save();
        let count = core::ptr::addr_of_mut!((*fbc).count);
        let old = read_once_i64(count);
        write_once_i64(count, old.wrapping_add(amount));
        bindings::local_irq_restore(flags);
    }
}

#[cfg(CONFIG_SMP)]
unsafe fn percpu_counter_add(fbc: *mut bindings::percpu_counter, amount: i64) {
    // SAFETY: `percpu_counter_batch` is the same global batch value read by the upstream inline
    // function, and `fbc` is a live initialized counter.
    unsafe {
        let batch = bindings::percpu_counter_batch;
        bindings::percpu_counter_add_batch(fbc, amount, batch);
    }
}

#[cfg(not(CONFIG_SMP))]
unsafe fn percpu_counter_add(fbc: *mut bindings::percpu_counter, amount: i64) {
    // SAFETY: this forwards to the exact UP add implementation above.
    unsafe { percpu_counter_add_batch(fbc, amount, 0) };
}

#[inline]
unsafe fn percpu_counter_read(fbc: *mut bindings::percpu_counter) -> i64 {
    // SAFETY: `fbc` is a live initialized counter. A relaxed kernel atomic scalar load is used because the
    // upstream counter is intentionally approximate and can race with updates; it preserves the
    // machine-level behavior of the upstream plain load without introducing a Rust data race.
    unsafe { read_once_i64(core::ptr::addr_of!((*fbc).count)) }
}

#[cfg(CONFIG_SMP)]
#[inline]
unsafe fn percpu_counter_read_positive(fbc: *mut bindings::percpu_counter) -> i64 {
    // SAFETY: `fbc` is a live initialized counter. This implements upstream's READ_ONCE and
    // negative-clamping behavior.
    unsafe {
        let ret = read_once_i64(core::ptr::addr_of!((*fbc).count));
        if ret >= 0 { ret } else { 0 }
    }
}

#[cfg(not(CONFIG_SMP))]
#[inline]
unsafe fn percpu_counter_read_positive(fbc: *mut bindings::percpu_counter) -> i64 {
    // SAFETY: `fbc` is a live initialized counter. UP upstream intentionally does not clamp.
    unsafe { read_once_i64(core::ptr::addr_of!((*fbc).count)) }
}

#[cfg(CONFIG_SMP)]
#[inline]
unsafe fn percpu_counter_sum(fbc: *mut bindings::percpu_counter) -> i64 {
    // SAFETY: `fbc` is a live initialized counter; this is upstream's exact summing primitive.
    unsafe { bindings::__percpu_counter_sum(fbc) }
}

#[cfg(not(CONFIG_SMP))]
#[inline]
unsafe fn percpu_counter_sum(fbc: *mut bindings::percpu_counter) -> i64 {
    // SAFETY: UP upstream defines sum as the scalar read.
    unsafe { percpu_counter_read(fbc) }
}

/// Initialize a global floating-proportion object.
///
/// # Safety
///
/// `p` must be valid, aligned, writable storage for `struct fprop_global`. On success it is owned
/// by the caller and must eventually be destroyed with [`fprop_global_destroy`]. `gfp` must be a
/// valid kernel allocation mask for the calling context.
#[export]
pub unsafe extern "C" fn fprop_global_init(
    p: *mut bindings::fprop_global,
    gfp: bindings::gfp_t,
) -> c_int {
    // SAFETY: `p` is valid under the caller contract. The write ordering matches upstream: period
    // is zeroed before counter initialization.
    unsafe { write_once_u32(core::ptr::addr_of_mut!((*p).period), 0) };

    // SAFETY: the key is a distinct pinned static class corresponding to this upstream macro call
    // site; `p` remains valid and `events` is properly contained in it.
    let err = unsafe {
        percpu_counter_init(
            core::ptr::addr_of_mut!((*p).events),
            1,
            gfp,
            kernel::static_lock_class!().as_ptr(),
        )
    };
    if err != 0 {
        return err;
    }

    // SAFETY: the seqcount object is properly contained in the live object initialized above. The
    // name mirrors upstream's stringified argument `&p->sequence`; the helper only invokes the
    // kernel's seqcount initializer primitive.
    unsafe {
        bindings::seqcount_init(
            core::ptr::addr_of_mut!((*p).sequence),
            b"&p->sequence\0".as_ptr().cast(),
            kernel::static_lock_class!().as_ptr(),
        )
    };
    0
}

/// Destroy a global floating-proportion object.
///
/// # Safety
///
/// `p` must have been successfully initialized by [`fprop_global_init`], must still be live, and
/// must not be used after this call.
#[export]
pub unsafe extern "C" fn fprop_global_destroy(p: *mut bindings::fprop_global) {
    // SAFETY: the caller supplies a live initialized object and revokes concurrent access.
    unsafe { percpu_counter_destroy(core::ptr::addr_of_mut!((*p).events)) };
}

/// Declare `periods` new aging periods.
///
/// The caller must serialize period transitions, exactly as upstream. `periods` must be
/// nonnegative; negative shift counts were outside the upstream API contract.
///
/// # Safety
///
/// `p` must be a live initialized global object and the caller must provide the upstream external
/// writer serialization. This function disables local IRQs around the sequence write side.
#[export]
pub unsafe extern "C" fn fprop_new_period(
    p: *mut bindings::fprop_global,
    periods: c_int,
) -> bool {
    // SAFETY: `p` is a live initialized object under the caller contract.
    let mut events = unsafe { percpu_counter_sum(core::ptr::addr_of_mut!((*p).events)) };

    if events <= 1 {
        return false;
    }

    // SAFETY: irqsave/restore and the seqcount write-side helpers are the exact kernel primitives
    // used by upstream. The protected counter and period fields are valid in the live object.
    unsafe {
        let flags = bindings::local_irq_save();
        bindings::write_seqcount_begin(core::ptr::addr_of_mut!((*p).sequence));

        if periods < 64 {
            // Nonnegative valid inputs satisfy Rust's shift-width rules. Signed right shift is
            // arithmetic in Rust, matching the kernel toolchain behavior relied upon by C.
            let shift = (periods as u32) & 63;
            events = events.wrapping_sub(events >> shift);
        }

        percpu_counter_add(
            core::ptr::addr_of_mut!((*p).events),
            events.wrapping_neg(),
        );

        let period_ptr = core::ptr::addr_of_mut!((*p).period);
        let old_period = read_once_u32(period_ptr);
        write_once_u32(period_ptr, old_period.wrapping_add(periods as u32));

        bindings::write_seqcount_end(core::ptr::addr_of_mut!((*p).sequence));
        bindings::local_irq_restore(flags);
    }

    true
}

/// Initialize a per-event-type floating-proportion object.
///
/// # Safety
///
/// `pl` must be valid, aligned, writable storage for `struct fprop_local_percpu`. On success it is
/// owned by the caller and must eventually be destroyed with [`fprop_local_destroy_percpu`].
#[export]
pub unsafe extern "C" fn fprop_local_init_percpu(
    pl: *mut bindings::fprop_local_percpu,
    gfp: bindings::gfp_t,
) -> c_int {
    // SAFETY: `pl` is valid under the caller contract; the key is the distinct pinned static key
    // corresponding to this upstream percpu-counter macro call site.
    let err = unsafe {
        percpu_counter_init(
            core::ptr::addr_of_mut!((*pl).events),
            0,
            gfp,
            kernel::static_lock_class!().as_ptr(),
        )
    };
    if err != 0 {
        return err;
    }

    // SAFETY: the period and lock fields are valid inside the live object. Ordering matches
    // upstream: period is initialized before the raw spinlock.
    unsafe {
        write_once_u32(core::ptr::addr_of_mut!((*pl).period), 0);
        bindings::raw_spin_lock_init_named(
            core::ptr::addr_of_mut!((*pl).lock),
            b"&pl->lock\0".as_ptr().cast(),
            kernel::static_lock_class!().as_ptr(),
        );
    }
    0
}

/// Destroy a per-event-type floating-proportion object.
///
/// # Safety
///
/// `pl` must have been successfully initialized by [`fprop_local_init_percpu`], must still be
/// live, and must not be used after this call.
#[export]
pub unsafe extern "C" fn fprop_local_destroy_percpu(pl: *mut bindings::fprop_local_percpu) {
    // SAFETY: the caller supplies a live initialized object and revokes concurrent access.
    unsafe { percpu_counter_destroy(core::ptr::addr_of_mut!((*pl).events)) };
}

unsafe fn fprop_reflect_period_percpu(
    p: *mut bindings::fprop_global,
    pl: *mut bindings::fprop_local_percpu,
) {
    // SAFETY: both objects are live under the caller contract. Volatile scalar accesses reflect
    // the intentionally racy upstream period reads without introducing Rust data races.
    let period = unsafe { read_once_u32(core::ptr::addr_of!((*p).period)) };
    // SAFETY: as above for `pl->period`.
    let local_period = unsafe { read_once_u32(core::ptr::addr_of!((*pl).period)) };

    if local_period == period {
        return;
    }

    // SAFETY: the raw spinlock is initialized and the irqsave variant is the exact upstream
    // primitive. `flags` is only consumed by the matching restore operation.
    let flags = unsafe { bindings::raw_spin_lock_irqsave(core::ptr::addr_of_mut!((*pl).lock)) };

    // SAFETY: the lock is now held; this re-read is the upstream second check.
    let locked_period = unsafe { read_once_u32(core::ptr::addr_of!((*pl).period)) };
    if locked_period >= period {
        // SAFETY: this thread owns the lock and `flags` came from acquisition.
        unsafe {
            bindings::raw_spin_unlock_irqrestore(
                core::ptr::addr_of_mut!((*pl).lock),
                flags,
            )
        };
        return;
    }

    let elapsed = period.wrapping_sub(locked_period);
    if elapsed < bindings::BITS_PER_LONG {
        // SAFETY: both counters are initialized. The exact upstream heuristic first uses the
        // approximate central count, then sums only when below the batch-dependent threshold.
        let mut val = unsafe { percpu_counter_read(core::ptr::addr_of_mut!((*pl).events)) };
        let threshold = nr_cpu_ids().wrapping_mul(prop_batch() as u32) as i64;
        if val < threshold {
            // SAFETY: as above; summing is the upstream fallback for small approximate values.
            val = unsafe { percpu_counter_sum(core::ptr::addr_of_mut!((*pl).events)) };
        }

        let shift = elapsed & 63;
        let aged = val >> shift;
        let delta = val.wrapping_neg().wrapping_add(aged);
        // SAFETY: the counter is initialized and the local period lock is held as upstream.
        unsafe { percpu_counter_add_batch(core::ptr::addr_of_mut!((*pl).events), delta, prop_batch()) };
    } else {
        // SAFETY: the counter is initialized and the local period lock is held as upstream.
        unsafe { percpu_counter_set(core::ptr::addr_of_mut!((*pl).events), 0) };
    }

    // SAFETY: the lock protects this upstream period publication.
    unsafe { write_once_u32(core::ptr::addr_of_mut!((*pl).period), period) };
    // SAFETY: this thread owns the lock and `flags` came from acquisition.
    unsafe {
        bindings::raw_spin_unlock_irqrestore(
            core::ptr::addr_of_mut!((*pl).lock),
            flags,
        )
    };
}

/// Count `nr` events of type `pl`.
///
/// # Safety
///
/// `p` and `pl` must be live initialized objects. Unlike the inline `fprop_inc_percpu` wrapper,
/// this low-level upstream entry point does not itself disable interrupts; callers retain the
/// upstream context requirements.
#[export]
pub unsafe extern "C" fn __fprop_add_percpu(
    p: *mut bindings::fprop_global,
    pl: *mut bindings::fprop_local_percpu,
    nr: c_long,
) {
    // SAFETY: both objects satisfy the caller contract. Operation order exactly matches upstream.
    unsafe {
        fprop_reflect_period_percpu(p, pl);
        percpu_counter_add_batch(core::ptr::addr_of_mut!((*pl).events), nr as i64, prop_batch());
        percpu_counter_add(core::ptr::addr_of_mut!((*p).events), nr as i64);
    }
}

/// Read the fraction of events represented by `pl`.
///
/// # Safety
///
/// `p` and `pl` must be live initialized objects, and `numerator` and `denominator` must be valid
/// for writes. The sequence-counter retry loop and approximation rules intentionally match upstream.
#[export]
pub unsafe extern "C" fn fprop_fraction_percpu(
    p: *mut bindings::fprop_global,
    pl: *mut bindings::fprop_local_percpu,
    numerator: *mut c_ulong,
    denominator: *mut c_ulong,
) {
    let mut num;
    let mut den;

    loop {
        // SAFETY: the sequence object is initialized. The begin/retry helpers preserve upstream
        // lockdep, acquire, read-barrier, and KCSAN behavior.
        let seq = unsafe {
            bindings::read_seqcount_begin(core::ptr::addr_of_mut!((*p).sequence))
        };
        // SAFETY: both objects satisfy the caller contract.
        unsafe { fprop_reflect_period_percpu(p, pl) };
        // SAFETY: both counters are initialized.
        num = unsafe { percpu_counter_read_positive(core::ptr::addr_of_mut!((*pl).events)) };
        // SAFETY: both counters are initialized.
        den = unsafe { percpu_counter_read_positive(core::ptr::addr_of_mut!((*p).events)) };
        // SAFETY: `seq` came from the matching begin operation on the same sequence object.
        let retry = unsafe {
            bindings::read_seqcount_retry(core::ptr::addr_of_mut!((*p).sequence), seq)
        };
        if retry == 0 {
            break;
        }
    }

    if den <= num {
        if num != 0 {
            den = num;
        } else {
            den = 1;
        }
    }

    // SAFETY: output pointers are valid for writes under the caller contract. Conversion to
    // unsigned long is intentionally modulo the target word width, as in the C ABI.
    unsafe {
        *denominator = den as c_ulong;
        *numerator = num as c_ulong;
    }
}

/// Count events only while the event type remains below `max_frac/FPROP_FRAC_BASE`.
///
/// # Safety
///
/// In addition to the requirements of [`__fprop_add_percpu`], callers must understand that this is
/// the upstream approximate saturation algorithm, including its unsigned conversion behavior for
/// negative `max_frac` values and word-width-dependent overflow for unusual `nr` values.
#[export]
pub unsafe extern "C" fn __fprop_add_percpu_max(
    p: *mut bindings::fprop_global,
    pl: *mut bindings::fprop_local_percpu,
    max_frac: c_int,
    mut nr: c_long,
) {
    // Upstream compares an `int` with an `unsigned long` constant. This conversion is deliberate:
    // negative `max_frac` values are large unsigned values and therefore disable limiting.
    if (max_frac as c_ulong) < FPROP_FRAC_BASE_ULONG {
        let mut numerator: c_ulong = 0;
        let mut denominator: c_ulong = 0;

        // SAFETY: all objects and output pointers are valid in this stack frame.
        unsafe {
            fprop_fraction_percpu(p, pl, &mut numerator, &mut denominator);
        }

        let lhs = (denominator as u64).wrapping_mul(max_frac as u64);
        let rhs = (numerator as u64).wrapping_shl(FPROP_FRAC_SHIFT);
        let tmp_bits = lhs.wrapping_sub(rhs);
        let tmp = tmp_bits as i64;

        if tmp < 0 {
            return;
        }

        let factor = FPROP_FRAC_BASE_ULONG.wrapping_sub(max_frac as c_ulong);
        let product = (nr as c_ulong).wrapping_mul(factor);
        if (tmp as u64) < product as u64 {
            let dividend = (tmp as u64)
                .wrapping_add(FPROP_FRAC_BASE_ULONG as u64)
                .wrapping_sub(max_frac as u64)
                .wrapping_sub(1);
            let divisor = factor as u32;
            // In all in-branch cases `factor` is 1..=1024, so this division cannot divide by zero.
            // It is the exact mathematical result returned by upstream `div_u64` for valid inputs.
            nr = (dividend / divisor as u64) as c_long;
        }
    }

    // SAFETY: the original or saturated `nr` is passed to the same upstream addition sequence.
    unsafe { __fprop_add_percpu(p, pl, nr) };
}

struct FlexProportionsModule;

impl kernel::Module for FlexProportionsModule {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(Self)
    }
}

module! {
    type: FlexProportionsModule,
    name: "flex_proportions",
    authors: ["Linux kernel contributors", "Linux Rust migration contributors"],
    description: "floating proportions with flexible aging implemented in Rust",
    license: "GPL",
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(flex_proportions_rust)]
mod tests {
    use super::*;

    use core::mem::MaybeUninit;
    use kernel::alloc::{flags::GFP_KERNEL as ALLOC_GFP_KERNEL, KBox};

    struct Fixture {
        global: KBox<MaybeUninit<bindings::fprop_global>>,
        local: KBox<MaybeUninit<bindings::fprop_local_percpu>>,
    }

    impl Fixture {
        fn new() -> Self {
            let mut global = KBox::<bindings::fprop_global>::new_uninit(
                ALLOC_GFP_KERNEL,
            )
            .expect("global fprop allocation failed");
            let mut local = KBox::<bindings::fprop_local_percpu>::new_uninit(
                ALLOC_GFP_KERNEL,
            )
            .expect("local fprop allocation failed");

            // SAFETY: both heap allocations are valid uninitialized storage, remain pinned at
            // stable addresses, and are initialized exactly once here before any use.
            unsafe {
                assert_eq!(fprop_global_init(global.as_mut_ptr(), bindings::GFP_KERNEL), 0);
                assert_eq!(
                    fprop_local_init_percpu(local.as_mut_ptr(), bindings::GFP_KERNEL),
                    0
                );
            }
            Self { global, local }
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            // SAFETY: Fixture::new initialized both objects and Drop has exclusive ownership.
            unsafe {
                fprop_local_destroy_percpu(self.local.as_mut_ptr());
                fprop_global_destroy(self.global.as_mut_ptr());
            }
        }
    }

    fn fraction(fixture: &mut Fixture) -> (c_ulong, c_ulong) {
        let mut numerator = 0;
        let mut denominator = 0;
        // SAFETY: the fixture objects and stack outputs are valid.
        unsafe {
            fprop_fraction_percpu(
                fixture.global.as_mut_ptr(),
                fixture.local.as_mut_ptr(),
                &mut numerator,
                &mut denominator,
            );
        }
        (numerator, denominator)
    }

    fn add(fixture: &mut Fixture, nr: c_long) {
        // SAFETY: the fixture objects are valid and the test is single-threaded.
        unsafe {
            __fprop_add_percpu(
                fixture.global.as_mut_ptr(),
                fixture.local.as_mut_ptr(),
                nr,
            )
        };
    }

    fn new_period(fixture: &mut Fixture, periods: c_int) -> bool {
        // SAFETY: the fixture global is valid and the test serializes period transitions.
        unsafe { fprop_new_period(fixture.global.as_mut_ptr(), periods) }
    }

    fn sums(fixture: &mut Fixture) -> (i64, i64) {
        // SAFETY: both counters are initialized for the lifetime of the fixture and the test is
        // single-threaded. `percpu_counter_sum` is the accurate oracle; the approximate central
        // counter intentionally used by `fprop_fraction_percpu` is not an exact oracle on SMP.
        unsafe {
            let local = percpu_counter_sum(core::ptr::addr_of_mut!(
                (*fixture.local.as_mut_ptr()).events
            ));
            let global = percpu_counter_sum(core::ptr::addr_of_mut!(
                (*fixture.global.as_mut_ptr()).events
            ));
            (local, global)
        }
    }

    fn set_sums(fixture: &mut Fixture, local: i64, global: i64) {
        // SAFETY: both counters are initialized and this helper serializes test accesses.
        unsafe {
            bindings::percpu_counter_set(
                core::ptr::addr_of_mut!((*fixture.local.as_mut_ptr()).events),
                local,
            );
            bindings::percpu_counter_set(
                core::ptr::addr_of_mut!((*fixture.global.as_mut_ptr()).events),
                global,
            );
        }
    }

    #[test]
    fn initial_fraction_has_zero_numerator_and_positive_denominator() {
        let mut fixture = Fixture::new();
        assert_eq!(fraction(&mut fixture), (0, 1));
        assert!(!new_period(&mut fixture, 1));
    }

    #[test]
    fn large_addition_and_one_period_age_accurate_sums() {
        let mut fixture = Fixture::new();
        add(&mut fixture, 100);
        assert_eq!(sums(&mut fixture), (100, 101));

        // The public fraction is intentionally approximate on SMP. Validate its invariant without
        // treating the central percpu-counter value as an exact cross-CPU oracle.
        let first = fraction(&mut fixture);
        assert!(first.1 >= first.0);
        assert!(first.1 > 0);

        assert!(new_period(&mut fixture, 1));
        // Local aging is lazy: declaring the period ages only the global counter until this local
        // counter is reflected through a fraction or addition operation.
        assert_eq!(sums(&mut fixture), (100, 50));
        let second = fraction(&mut fixture);
        // Exact aging arithmetic is validated through accurate percpu-counter sums: the global
        // sentinel-inclusive 101 becomes 50 after subtracting the aged value 51, while the local
        // 100 becomes 50 after subtracting its aged deficit.
        assert_eq!(sums(&mut fixture), (50, 50));
        assert!(second.1 >= second.0);
        assert!(second.1 > 0);
    }

    #[test]
    fn local_aging_is_lazy_and_very_old_counters_are_zeroed() {
        let mut fixture = Fixture::new();
        add(&mut fixture, 100);
        assert_eq!(sums(&mut fixture), (100, 101));

        assert!(new_period(&mut fixture, 2));
        assert_eq!(sums(&mut fixture), (100, 25));
        let _ = fraction(&mut fixture);
        // Global: 101 - (101 - (101 >> 2)) = 25. Local: 100 - (100 - (100 >> 2)) = 25.
        assert_eq!(sums(&mut fixture), (25, 25));

        // A single large period jump exercises the upstream elapsed >= BITS_PER_LONG zeroing
        // path. Repeated one-period declarations intentionally stop once the global counter has
        // decayed to one, so they cannot test this path.
        assert!(new_period(&mut fixture, 64));
        assert_eq!(sums(&mut fixture), (25, 0));
        assert_eq!(fraction(&mut fixture).0, 0);
        assert_eq!(sums(&mut fixture), (0, 0));
    }

    #[test]
    fn max_fraction_saturates_and_full_or_negative_limit_is_unlimited() {
        let mut fixture = Fixture::new();
        let global = fixture.global.as_mut_ptr();
        let local = fixture.local.as_mut_ptr();

        // SAFETY: the fixture is valid and the test serializes all accesses.
        unsafe {
            __fprop_add_percpu_max(global, local, 512, 100);
        }
        assert_eq!(sums(&mut fixture), (1, 2));

        // Centralize the exact saturated state because the public fraction is intentionally
        // approximate and otherwise may still observe the initial empty central counters.
        set_sums(&mut fixture, 1, 2);

        // SAFETY: same fixture; at saturation the limiter adds zero.
        unsafe {
            __fprop_add_percpu_max(global, local, 512, 100);
        }
        assert_eq!(sums(&mut fixture), (1, 2));

        // SAFETY: `FPROP_FRAC_BASE` means unlimited upstream.
        unsafe {
            __fprop_add_percpu_max(global, local, 1024, 10);
        }
        assert_eq!(sums(&mut fixture), (11, 12));

        // SAFETY: negative limits are large after upstream unsigned conversion and are unlimited.
        unsafe {
            __fprop_add_percpu_max(global, local, -1, 10);
        }
        assert_eq!(sums(&mut fixture), (21, 22));
    }
}
