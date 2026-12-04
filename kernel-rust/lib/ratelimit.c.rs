// SPDX-License-Identifier: GPL-2.0-only

//! Rust implementation of Linux's generic ratelimit state machine.
//!
//! This is a semantic port of `lib/ratelimit.c`. It preserves the upstream locking protocol,
//! including the intentional lockless burst consumption path when the raw spinlock is contended,
//! the snapshot of `interval`/`burst` paired with sysctl `WRITE_ONCE()` writers, the distinction
//! between disabled and uninitialized states, missed-callback accounting, and wrap-aware jiffies
//! arithmetic. Existing kernel atomic, raw-spinlock, warning, and deferred-printk primitives are
//! used as primitives; there is no C fallback implementation of the ratelimit state machine and no
//! C export shim.

use kernel::bindings;
use kernel::ffi::{c_char, c_int, c_long, c_ulong};
use kernel::prelude::*;
use kernel::sync::atomic::{atomic_load, atomic_store, Relaxed};

const RATELIMIT_MSG_ON_RELEASE: u32 = 1 << 0;
const RATELIMIT_INITIALIZED: u32 = 1 << 1;

#[inline]
unsafe fn read_interval(rs: *mut bindings::ratelimit_state) -> c_int {
    // SAFETY: `rs` is valid under the upstream ABI contract. The field is a naturally aligned
    // C `int`; relaxed atomic access is the Rust-for-Linux representation of `READ_ONCE()` for
    // data shared with C sysctl writers.
    unsafe { atomic_load(core::ptr::addr_of_mut!((*rs).interval), Relaxed) }
}

#[inline]
unsafe fn read_burst(rs: *mut bindings::ratelimit_state) -> c_int {
    // SAFETY: same object/atomic-access contract as `read_interval`.
    unsafe { atomic_load(core::ptr::addr_of_mut!((*rs).burst), Relaxed) }
}

#[inline]
unsafe fn read_flags(rs: *mut bindings::ratelimit_state) -> u32 {
    // SAFETY: `flags` is a naturally aligned C `unsigned int`; relaxed atomic access is the
    // LKMM-compatible form of the upstream single-copy accesses.
    unsafe { atomic_load(core::ptr::addr_of_mut!((*rs).flags), Relaxed) }
}

#[inline]
unsafe fn write_flags(rs: *mut bindings::ratelimit_state, value: u32) {
    // SAFETY: the caller owns `rs->lock` for all writes in this implementation. A relaxed atomic
    // store preserves the upstream single-copy store while remaining well-defined in Rust when
    // lockless readers or `ratelimit_set_flags()` writers exist.
    unsafe { atomic_store(core::ptr::addr_of_mut!((*rs).flags), value, Relaxed) };
}

#[inline]
unsafe fn rs_n_left_ptr(rs: *mut bindings::ratelimit_state) -> *mut bindings::atomic_t {
    // SAFETY: `rs` is valid, so the address of its member is valid.
    unsafe { core::ptr::addr_of_mut!((*rs).rs_n_left) }
}

#[inline]
unsafe fn missed_ptr(rs: *mut bindings::ratelimit_state) -> *mut bindings::atomic_t {
    // SAFETY: `rs` is valid, so the address of its member is valid.
    unsafe { core::ptr::addr_of_mut!((*rs).missed) }
}

#[inline]
unsafe fn inc_miss(rs: *mut bindings::ratelimit_state) {
    // SAFETY: `missed` is a valid kernel atomic object for a valid ratelimit state.
    unsafe { bindings::atomic_inc(missed_ptr(rs)) };
}

#[inline]
unsafe fn finish_without_lock(rs: *mut bindings::ratelimit_state, ret: c_int) -> c_int {
    if ret == 0 {
        // SAFETY: valid state; this is exactly `ratelimit_state_inc_miss()`.
        unsafe { inc_miss(rs) };
    }
    ret
}

#[inline]
fn jiffies_now() -> c_ulong {
    // SAFETY: `jiffies` is a valid kernel global for the lifetime of the kernel. The volatile
    // single-copy read matches the upstream volatile C object access; tearing is impossible for an
    // aligned `unsigned long` on every target for which this type is the machine word.
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!(bindings::jiffies)) }
}

#[inline]
fn time_is_before_jiffies(deadline: c_ulong) -> bool {
    // Upstream: time_after(jiffies, deadline), i.e. (long)(deadline - jiffies) < 0. Wrapping
    // unsigned arithmetic is required for correct half-range jiffies comparison.
    (deadline.wrapping_sub(jiffies_now()) as c_long) < 0
}

#[inline]
unsafe fn try_lock_irqsave(rs: *mut bindings::ratelimit_state, irq_flags: *mut c_ulong) -> bool {
    // SAFETY: `rs` and `irq_flags` are valid. This is the exact kernel primitive exposed by the
    // Rust helper bindings; it performs the required irqsave/trylock/restore-on-failure sequence.
    unsafe { bindings::raw_spin_trylock_irqsave(core::ptr::addr_of_mut!((*rs).lock), irq_flags) }
}

#[inline]
unsafe fn unlock_irqrestore(rs: *mut bindings::ratelimit_state, irq_flags: c_ulong) {
    // SAFETY: the caller owns the raw spinlock and passes the token returned by acquisition.
    unsafe { bindings::raw_spin_unlock_irqrestore(core::ptr::addr_of_mut!((*rs).lock), irq_flags) };
}

/// Rate-limit a callback using the caller-provided state.
///
/// Return zero when the callback is suppressed and one when it is allowed, exactly as upstream.
///
/// # Safety
///
/// `rs` must point to a valid initialized `struct ratelimit_state` and `func` must follow the
/// upstream `%s` printk contract (normally a pointer to the static caller function-name string).
/// The object may be used concurrently according to the upstream ratelimit API contract.
#[export]
pub unsafe extern "C" fn ___ratelimit(
    rs: *mut bindings::ratelimit_state,
    func: *const c_char,
) -> c_int {
    // Null state pointers are outside the upstream API contract. Rejecting them avoids turning
    // that caller bug into Rust UB; no valid caller-visible behavior is changed.
    if rs.is_null() {
        return 0;
    }

    // SAFETY: `rs` is valid under the function contract. These two single-copy reads are paired
    // with the sysctl `WRITE_ONCE()` writers exactly as in the C implementation.
    let interval = unsafe { read_interval(rs) };
    // SAFETY: see above.
    let burst = unsafe { read_burst(rs) };
    let mut irq_flags: c_ulong = 0;
    let mut ret: c_int = 0;

    // Zero interval means never limit; otherwise non-positive burst means always limit.
    if interval <= 0 || burst <= 0 {
        let negative = interval < 0 || burst < 0;
        // SAFETY: this helper invokes the kernel's exact fixed-format `WARN_ONCE()` diagnostic
        // primitive. It is not part of the rate-limit algorithm and has no effect when the
        // condition is false (or when warnings are compiled out).
        unsafe { bindings::warn_once_negative_ratelimit(negative, interval, burst) };

        ret = c_int::from(interval == 0 || burst > 0);

        // Preserve the upstream short-circuit order exactly: no lock attempt is made for an
        // uninitialized state or for the fully disabled zero/zero state.
        let cannot_reinitialize =
            unsafe { read_flags(rs) } & RATELIMIT_INITIALIZED == 0 || (interval == 0 && burst == 0);
        if cannot_reinitialize || !unsafe { try_lock_irqsave(rs, &mut irq_flags) } {
            // SAFETY: valid state and exact upstream nolock exit path.
            return unsafe { finish_without_lock(rs, ret) };
        }

        // Force re-initialization once re-enabled.
        // SAFETY: the lock is held; relaxed accesses model the upstream single-copy RMW while
        // remaining defined in Rust when concurrent lockless readers exist.
        let old_flags = unsafe { read_flags(rs) };
        // SAFETY: same locking/atomic justification as the read above.
        unsafe { write_flags(rs, old_flags & !RATELIMIT_INITIALIZED) };

        // SAFETY: this thread owns the lock and `irq_flags` came from successful acquisition.
        unsafe { unlock_irqrestore(rs, irq_flags) };
        // SAFETY: exact upstream unlock exit path.
        return unsafe { finish_without_lock(rs, ret) };
    }

    // If this state's lock is contended, only check whether the current burst is used. This can
    // intentionally produce a false positive near an interval boundary, as documented upstream.
    if !unsafe { try_lock_irqsave(rs, &mut irq_flags) } {
        // SAFETY: all objects are valid; kernel atomic helpers exactly implement the upstream
        // atomic read/decrement sequence, including the ability of a parallel decrement to produce
        // a negative result.
        if unsafe { read_flags(rs) } & RATELIMIT_INITIALIZED != 0
            && unsafe { bindings::atomic_read(rs_n_left_ptr(rs)) } > 0
            && unsafe { bindings::atomic_dec_return(rs_n_left_ptr(rs)) } >= 0
        {
            ret = 1;
        }
        // SAFETY: exact upstream contended-lock nolock exit path.
        return unsafe { finish_without_lock(rs, ret) };
    }

    // SAFETY: the state lock is held. The atomic load is Rust's well-defined form of the upstream
    // single-copy plain read against lockless readers and external flag writers.
    if unsafe { read_flags(rs) } & RATELIMIT_INITIALIZED == 0 {
        // SAFETY: `begin` is protected by the state lock and the lock is held here.
        unsafe { (*rs).begin = jiffies_now() };
        // SAFETY: same lock/atomic justification as above.
        let old_flags = unsafe { read_flags(rs) };
        // SAFETY: same lock/atomic justification as above.
        unsafe { write_flags(rs, old_flags | RATELIMIT_INITIALIZED) };
        // SAFETY: upstream deliberately uses the current `rs->burst` field here, not the earlier
        // snapshot. The atomic object is valid and the exact primitive is used.
        let current_burst = unsafe { read_burst(rs) };
        // SAFETY: see above.
        unsafe { bindings::atomic_set(rs_n_left_ptr(rs), current_burst) };
    }

    // Positive `interval` is zero-extended in the C unsigned conversion; wrapping addition is the
    // exact machine operation and required for jiffies wraparound.
    // SAFETY: `begin` is protected by the held lock.
    let deadline = unsafe { (*rs).begin }.wrapping_add(interval as c_ulong);
    if time_is_before_jiffies(deadline) {
        // Reset `rs_n_left` as soon as possible to reduce false positives in parallel callers.
        // As in initialization, upstream uses the current field rather than the snapshot.
        // SAFETY: valid atomic object; exact upstream primitive.
        let current_burst = unsafe { read_burst(rs) };
        // SAFETY: valid atomic object; exact upstream primitive.
        unsafe { bindings::atomic_set(rs_n_left_ptr(rs), current_burst) };
        // SAFETY: `begin` is protected by the held lock.
        unsafe { (*rs).begin = jiffies_now() };

        // SAFETY: lock-protected single-copy read, as above.
        if unsafe { read_flags(rs) } & RATELIMIT_MSG_ON_RELEASE == 0 {
            // `ratelimit_state_reset_miss()` is exactly `atomic_xchg_relaxed(&missed, 0)`.
            // SAFETY: valid atomic object.
            let suppressed = unsafe { bindings::atomic_xchg_relaxed(missed_ptr(rs), 0) };
            if suppressed != 0 {
                // SAFETY: this helper invokes the kernel's exact `printk_deferred()` macro with
                // the upstream literal format, preserving compile-out behavior and printk-index
                // metadata. `%s` receives `func` and `%d` receives the suppressed count as C `int`.
                unsafe { bindings::ratelimit_print_callbacks_suppressed(func, suppressed) };
            }
        }
    }

    // The burst might have been consumed by a parallel call while this thread held the lock.
    // SAFETY: valid atomic object; exact upstream read/decrement sequence.
    if unsafe { bindings::atomic_read(rs_n_left_ptr(rs)) } > 0
        && unsafe { bindings::atomic_dec_return(rs_n_left_ptr(rs)) } >= 0
    {
        ret = 1;
    }

    // SAFETY: this thread owns the lock and `irq_flags` came from successful acquisition.
    unsafe { unlock_irqrestore(rs, irq_flags) };
    // SAFETY: exact upstream exit path.
    unsafe { finish_without_lock(rs, ret) }
}

kernel::export_c_symbol!(___ratelimit);

struct RatelimitModule;

impl kernel::Module for RatelimitModule {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(Self)
    }
}

module! {
    type: RatelimitModule,
    name: "ratelimit",
    authors: ["Dave Young", "Linux kernel contributors", "Linux Rust migration contributors"],
    description: "Generic kernel ratelimit state machine implemented in Rust",
    license: "GPL",
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(ratelimit_rust)]
mod tests {
    use super::*;

    fn func_name() -> *const c_char {
        b"ratelimit_test\0".as_ptr().cast()
    }

    fn state(interval: c_int, burst: c_int) -> bindings::ratelimit_state {
        let mut rs = bindings::ratelimit_state::default();
        // SAFETY: the object is valid pinned stack storage for the duration of initialization.
        unsafe { bindings::raw_spin_lock_init(core::ptr::addr_of_mut!(rs.lock)) };
        rs.interval = interval;
        rs.burst = burst;
        rs
    }

    fn call(rs: *mut bindings::ratelimit_state) -> c_int {
        // SAFETY: the test state is valid and the static function name is NUL-terminated.
        unsafe { ___ratelimit(rs, func_name()) }
    }

    fn n_left(rs: &bindings::ratelimit_state) -> c_int {
        // SAFETY: test-only valid atomic object.
        unsafe { bindings::atomic_read(core::ptr::addr_of!(rs.rs_n_left).cast_mut()) }
    }

    fn missed(rs: &bindings::ratelimit_state) -> c_int {
        // SAFETY: test-only valid atomic object.
        unsafe { bindings::atomic_read(core::ptr::addr_of!(rs.missed).cast_mut()) }
    }

    #[test]
    fn first_call_initializes_and_burst_is_exact() {
        let mut rs = state(1000, 2);
        let ptr = core::ptr::addr_of_mut!(rs);

        assert_eq!(call(ptr), 1);
        assert_ne!(rs.flags & RATELIMIT_INITIALIZED, 0);
        assert_eq!(n_left(&rs), 1);
        assert_eq!(call(ptr), 1);
        assert_eq!(n_left(&rs), 0);
        assert_eq!(call(ptr), 0);
        assert_eq!(missed(&rs), 1);
    }

    #[test]
    fn zero_interval_never_limits_and_does_not_initialize() {
        let mut rs = state(0, 3);
        let ptr = core::ptr::addr_of_mut!(rs);

        assert_eq!(call(ptr), 1);
        assert_eq!(call(ptr), 1);
        assert_eq!(rs.flags & RATELIMIT_INITIALIZED, 0);
        assert_eq!(n_left(&rs), 0);
        assert_eq!(missed(&rs), 0);
    }

    #[test]
    fn zero_burst_always_limits_and_counts_misses() {
        let mut rs = state(1000, 0);
        let ptr = core::ptr::addr_of_mut!(rs);

        assert_eq!(call(ptr), 0);
        assert_eq!(call(ptr), 0);
        assert_eq!(missed(&rs), 2);
    }

    #[test]
    fn disabled_initialized_state_is_deinitialized_for_reenablement() {
        let mut rs = state(1000, 1);
        let ptr = core::ptr::addr_of_mut!(rs);

        assert_eq!(call(ptr), 1);
        assert_ne!(rs.flags & RATELIMIT_INITIALIZED, 0);

        rs.interval = 0;
        assert_eq!(call(ptr), 1);
        assert_eq!(rs.flags & RATELIMIT_INITIALIZED, 0);

        rs.interval = 1000;
        assert_eq!(call(ptr), 1);
        assert_ne!(rs.flags & RATELIMIT_INITIALIZED, 0);
    }

    #[test]
    fn expired_interval_resets_burst_and_missed_count() {
        let mut rs = state(100000, 2);
        let ptr = core::ptr::addr_of_mut!(rs);
        assert_eq!(call(ptr), 1);
        assert_eq!(call(ptr), 1);
        assert_eq!(call(ptr), 0);
        assert_eq!(missed(&rs), 1);

        rs.begin = jiffies_now().wrapping_sub(100001);
        assert_eq!(call(ptr), 1);
        assert_eq!(n_left(&rs), 1);
        assert_eq!(missed(&rs), 0);
    }

    #[test]
    fn msg_on_release_keeps_missed_count_for_exit() {
        let mut rs = state(100000, 1);
        let ptr = core::ptr::addr_of_mut!(rs);
        rs.flags = RATELIMIT_INITIALIZED | RATELIMIT_MSG_ON_RELEASE;
        // SAFETY: test-only valid atomics.
        unsafe {
            bindings::atomic_set(core::ptr::addr_of_mut!(rs.rs_n_left), 1);
            bindings::atomic_set(core::ptr::addr_of_mut!(rs.missed), 4);
        }
        rs.begin = jiffies_now().wrapping_sub(100001);

        assert_eq!(call(ptr), 1);
        assert_eq!(missed(&rs), 4);
    }

    #[test]
    fn contended_lock_uses_lockless_burst_path() {
        let mut rs = state(1000, 1);
        let ptr = core::ptr::addr_of_mut!(rs);
        rs.flags = RATELIMIT_INITIALIZED;
        // SAFETY: test-only valid atomic object.
        unsafe { bindings::atomic_set(core::ptr::addr_of_mut!(rs.rs_n_left), 1) };

        // SAFETY: the test state lock is initialized. It is unlocked below with the token.
        let irq_flags =
            unsafe { bindings::raw_spin_lock_irqsave(core::ptr::addr_of_mut!(rs.lock)) };
        let first = call(ptr);
        let remaining = n_left(&rs);
        let second = call(ptr);
        let missed_count = missed(&rs);
        // SAFETY: this thread owns the lock and uses the acquisition token.
        unsafe {
            bindings::raw_spin_unlock_irqrestore(core::ptr::addr_of_mut!(rs.lock), irq_flags)
        };

        // Assertions happen only after irqrestore/unlock so a failure cannot leave interrupts
        // disabled or the test state permanently locked.
        assert_eq!(first, 1);
        assert_eq!(remaining, 0);
        assert_eq!(second, 0);
        assert_eq!(missed_count, 1);
    }
}
