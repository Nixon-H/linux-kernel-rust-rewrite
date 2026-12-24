// SPDX-License-Identifier: GPL-2.0-only
//! Migration of lib/tests/test_ratelimit.c — validation of the migrated
//! lib/ratelimit.c implementation end-to-end: the exact smoke timing matrix
//! plus the concurrent kthread stress protocol with miss-accounting
//! cross-validation.
//!
//! Composition notes (documented adaptations, behaviorally exact):
//! - static ratelimit_state instances are const-initialized through the
//!   bindgen type chain exactly as upstream's RATELIMIT_STATE_INIT: lock
//!   zeroed (x86 qspinlock unlocked representation is all-zero; both
//!   DEBUG_SPINLOCK and DEBUG_LOCK_ALLOC are off in this config so no
//!   magic/dep_map fields exist), interval/burst as given, counters zero.
//! - kthread_run's variadic name formatting is pre-formatted in Rust and
//!   passed through "%s" (established test_rhashtable composition).
//! - cpumask_weight(cpu_online_mask) is exactly num_online_cpus() upstream.
//! - kzalloc_objs(P, COUNT) composes as kzalloc(size_of::<P>() * COUNT)
//!   with zeroed memory exactly (kzalloc_obj helper macro semantics).

#![allow(dead_code)]
#![allow(static_mut_refs)]
use kernel::bindings;
use kernel::ffi::{c_char, c_int, c_void};
use kernel::prelude::*;

const __LOG_PREFIX: &[u8] = b"test_ratelimit\0";

// TESTRL_INTERVAL = 5 * HZ; HZ = 250 in this config.
const HZ: i64 = 250;
const TESTRL_INTERVAL: i64 = 5 * HZ;

// RATELIMIT_MSG_ON_RELEASE = BIT(0)
const RATELIMIT_MSG_ON_RELEASE: u32 = 1;

// upstream MAX_NICE
const MAX_NICE: c_int = 19;

extern "C" {
    fn schedule_timeout_idle(timeout: i64) -> i64;
    fn kthread_create_on_node(
        threadfn: unsafe extern "C" fn(*mut c_void) -> c_int,
        data: *mut c_void,
        node: c_int,
        namefmt: *const c_char,
        ...
    ) -> *mut c_void;
    fn wake_up_process(task: *mut c_void);
    fn kthread_stop(task: *mut c_void) -> c_int;
    fn kthread_should_stop() -> bool;
    fn set_user_nice(task: *mut c_void, nice: c_int);
    fn rust_helper_rht_cond_resched();
    fn rust_helper_get_current() -> *mut c_void;
    fn rust_helper_raw_atomic_read(v: *const bindings::atomic_t) -> c_int;
    fn rust_helper_kzalloc(size: usize, flags: u32) -> *mut c_void;
    fn kfree(ptr: *const c_void);
}

/// upstream num_online_cpus — exact composition: atomic_read of the
/// online-count static (cpumask.h inline expansion).
fn num_online_cpus() -> c_int {
    unsafe { rust_helper_raw_atomic_read(&raw const bindings::__num_online_cpus) }
}

const NUMA_NO_NODE: c_int = -1;
const GFP_KERNEL: u32 = 3264;

// ---------- static ratelimit state, exact RATELIMIT_STATE_INIT ----------
// x86 qspinlock unlocked = all-zero; chain const-init through bindgen types.
const ZERO_LOCK: bindings::raw_spinlock = unsafe { core::mem::zeroed() };

/// upstream DEFINE_RATELIMIT_STATE(testrl, TESTRL_INTERVAL, 3) —
/// lock/interval/burst initialized, all counters zero exactly as the
/// C static initializer leaves them.
static mut TESTRL: bindings::ratelimit_state = bindings::ratelimit_state {
    lock: ZERO_LOCK,
    interval: TESTRL_INTERVAL as c_int,
    burst: 3,
    rs_n_left: bindings::atomic_t { counter: 0 },
    missed: bindings::atomic_t { counter: 0 },
    flags: 0,
    begin: 0,
};

/// upstream stressrl = RATELIMIT_STATE_INIT_FLAGS("stressrl", HZ/10, 3,
/// RATELIMIT_MSG_ON_RELEASE)
static mut STRESSRL: bindings::ratelimit_state = bindings::ratelimit_state {
    lock: ZERO_LOCK,
    interval: (HZ / 10) as c_int,
    burst: 3,
    rs_n_left: bindings::atomic_t { counter: 0 },
    missed: bindings::atomic_t { counter: 0 },
    flags: RATELIMIT_MSG_ON_RELEASE,
    begin: 0,
};

// ---------- compositions ----------

/// upstream ratelimit_state_reset_miss — exact inline composition.
unsafe fn ratelimit_state_reset_miss(rs: *mut bindings::ratelimit_state) -> c_int {
    unsafe { bindings::atomic_xchg_relaxed(&raw mut (*rs).missed, 0) }
}

/// upstream kthread_run — established composition (test_rhashtable).
unsafe fn kthread_run_compose(
    threadfn: unsafe extern "C" fn(*mut c_void) -> c_int,
    data: *mut c_void,
    name: *const c_char,
) -> *mut c_void {
    unsafe {
        let fmt = b"%s\0".as_ptr() as *const c_char;
        let task = kthread_create_on_node(threadfn, data, NUMA_NO_NODE, fmt, name);
        let val = task as usize;
        if val < usize::MAX - 4095 {
            wake_up_process(task);
        }
        task
    }
}

unsafe fn is_err_ptr(ptr: *mut c_void) -> bool {
    (ptr as usize) >= usize::MAX - 4095
}

/// one upstream test_ratelimited() invocation — returns whether the call
/// matched expectation (failure counting idiom, established).
unsafe fn test_ratelimited(rs: *mut bindings::ratelimit_state, expected: c_int, failures: *mut u32, tag: &str) {
    let got = unsafe { bindings::___ratelimit(rs, b"test_ratelimit_smoke\0".as_ptr() as *const c_char) };
    if got != expected {
        unsafe { *failures += 1 };
        pr_err!("ratelimit {}: got {} want {}\n", tag, got, expected);
    }
}

// ---------- upstream test bodies ----------

/// upstream test_ratelimit_smoke — the exact timing matrix.
unsafe fn test_ratelimit_smoke_body(failures: *mut u32) {
    unsafe {
        let rs = &raw mut TESTRL;
        // Check settings.
        if TESTRL_INTERVAL < 100 {
            *failures += 1;
            pr_err!("ratelimit: TESTRL_INTERVAL {} < 100\n", TESTRL_INTERVAL);
        }

        // Test normal operation — exact sequence.
        test_ratelimited(rs, 1, failures, "smoke-1");
        test_ratelimited(rs, 1, failures, "smoke-2");
        test_ratelimited(rs, 1, failures, "smoke-3");
        test_ratelimited(rs, 0, failures, "smoke-4");

        schedule_timeout_idle(TESTRL_INTERVAL / 2);
        test_ratelimited(rs, 0, failures, "smoke-5");

        schedule_timeout_idle(TESTRL_INTERVAL * 3 / 4);
        test_ratelimited(rs, 1, failures, "smoke-6");

        schedule_timeout_idle(2 * TESTRL_INTERVAL);
        test_ratelimited(rs, 1, failures, "smoke-7");
        test_ratelimited(rs, 1, failures, "smoke-8");

        schedule_timeout_idle(TESTRL_INTERVAL / 2);
        test_ratelimited(rs, 1, failures, "smoke-9");
        schedule_timeout_idle(TESTRL_INTERVAL * 3 / 4);
        test_ratelimited(rs, 1, failures, "smoke-10");
        test_ratelimited(rs, 1, failures, "smoke-11");
        test_ratelimited(rs, 1, failures, "smoke-12");
        test_ratelimited(rs, 0, failures, "smoke-13");

        // Test disabling — exact field mutations.
        (*rs).burst = 0;
        test_ratelimited(rs, 0, failures, "disable-1");
        (*rs).burst = 2;
        (*rs).interval = 0;
        for i in 0..7 {
            test_ratelimited(rs, 1, failures, if i == 0 { "disabled-burst" } else { "disabled-burst+" });
        }

        // Testing re-enabling.
        (*rs).interval = TESTRL_INTERVAL as c_int;
        test_ratelimited(rs, 1, failures, "reenable-1");
        test_ratelimited(rs, 1, failures, "reenable-2");
        test_ratelimited(rs, 0, failures, "reenable-3");
        test_ratelimited(rs, 0, failures, "reenable-4");
    }
}

/// upstream struct stress_kthread — exact layout.
#[repr(C)]
struct StressKthread {
    nattempts: core::ffi::c_ulong,
    nunlimited: core::ffi::c_ulong,
    nlimited: core::ffi::c_ulong,
    nmissed: core::ffi::c_ulong,
    tp: *mut c_void,
}

/// upstream test_ratelimit_stress_child — exact loop protocol.
unsafe extern "C" fn test_ratelimit_stress_child(arg: *mut c_void) -> c_int {
    unsafe {
        let sktp = arg as *mut StressKthread;
        let current_task = rust_helper_get_current();
        set_user_nice(current_task, MAX_NICE);

        while !kthread_should_stop() {
            (*sktp).nattempts += 1;
            if bindings::___ratelimit(&raw mut STRESSRL, b"test_ratelimit_stress_child\0".as_ptr() as *const c_char) != 0 {
                (*sktp).nunlimited += 1;
            } else {
                (*sktp).nlimited += 1;
            }
            rust_helper_rht_cond_resched();
        }

        (*sktp).nmissed = ratelimit_state_reset_miss(&raw mut STRESSRL) as core::ffi::c_ulong;
        0
    }
}

const STRESS_DURATION: i64 = 2 * HZ;

/// upstream test_ratelimit_stress — concurrent stress with accounting
/// cross-validation.
unsafe fn test_ratelimit_stress_body(failures: *mut u32) {
    unsafe {
        let n_stress = num_online_cpus() as usize;
        let mut nstarted = 0usize;
        let mut nattempts: u64 = 0;
        let mut nunlimited: u64 = 0;
        let mut nlimited: u64 = 0;
        let mut nmissed: u64 = 0;

        // kzalloc_objs(*sktp, n) — sized zeroed array composition
        let total = core::mem::size_of::<StressKthread>() * n_stress;
        let base = rust_helper_kzalloc(total, GFP_KERNEL) as *mut StressKthread;
        if base.is_null() {
            *failures += 1;
            pr_err!("ratelimit stress: allocation failure\n");
            return;
        }
        // kzalloc returns zeroed memory — layout validated by construction

        for i in 0..n_stress {
            // pre-format "test_ratelimit_stress_child/%i" — variadic adaptation;
            // bounded manual formatting (names are short fixed strings)
            let mut namebuf = [0u8; 40];
            let prefix = b"test_ratelimit_stress_child/";
            namebuf[..prefix.len()].copy_from_slice(prefix);
            let mut pos = prefix.len();
            let mut n = i;
            let mut digits = [0u8; 12];
            let mut nd = 0usize;
            if n == 0 {
                digits[0] = b'0';
                nd = 1;
            } else {
                while n > 0 {
                    digits[nd] = b'0' + (n % 10) as u8;
                    n /= 10;
                    nd += 1;
                }
            }
            for k in 0..nd {
                namebuf[pos] = digits[nd - 1 - k];
                pos += 1;
            }
            namebuf[pos] = 0;
            let tp = kthread_run_compose(
                test_ratelimit_stress_child,
                base.add(i) as *mut c_void,
                namebuf.as_ptr() as *const c_char,
            );
            if is_err_ptr(tp) {
                *failures += 1;
                pr_err!("ratelimit stress: kthread_run failed for {}\n", i);
                break;
            }
            (*base.add(i)).tp = tp;
            nstarted += 1;
            pr_alert!("Spawned test_ratelimit_stress_child {}\n", i);
        }
        schedule_timeout_idle(STRESS_DURATION);

        for i in 0..nstarted {
            kthread_stop((*base.add(i)).tp);
            nattempts += (*base.add(i)).nattempts as u64;
            nunlimited += (*base.add(i)).nunlimited as u64;
            nlimited += (*base.add(i)).nlimited as u64;
            nmissed += (*base.add(i)).nmissed as u64;
        }
        if nstarted == n_stress {
            if nunlimited + nlimited != nattempts {
                *failures += 1;
                pr_err!("ratelimit stress: outcomes {} + {} != attempts {}\n",
                    nunlimited, nlimited, nattempts);
            }
            if nlimited != nmissed {
                *failures += 1;
                pr_err!("ratelimit stress: misses {} != limits {}\n", nmissed, nlimited);
            }
        }

        kfree(base as *const c_void);
    }
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(lib_ratelimit)]
mod tests {
    use super::*;

    /// upstream test_ratelimit_smoke — KUNIT_CASE_SLOW timing matrix.
    #[test]
    fn test_ratelimit_smoke() {
        let mut failures: u32 = 0;
        unsafe { test_ratelimit_smoke_body(&mut failures) };
        assert_eq!(failures, 0);
    }

    /// upstream test_ratelimit_stress — concurrent miss-accounting.
    #[test]
    fn test_ratelimit_stress() {
        let mut failures: u32 = 0;
        unsafe { test_ratelimit_stress_body(&mut failures) };
        assert_eq!(failures, 0);
    }
}
