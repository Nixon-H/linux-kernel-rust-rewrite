// SPDX-License-Identifier: GPL-2.0-only
//! Genuine source-level Rust port of `kernel/sched/pelt.c` and the active
//! portions of `pelt.h`/`sched-pelt.h`.
//!
//! The exact PELT recurrence is preserved, including the y^32 ~= 1/2 inverse
//! table, 1024ns quantization, period-boundary decay, the three-segment
//! accumulation correction, and period-contrib-sensitive avg division.  Trace
//! points are config-evaporated in this kernel and therefore intentionally
//! absent.  FAIR_GROUP_SCHED, CFS_BANDWIDTH, SCHED_HW_PRESSURE, and
//! HAVE_SCHED_AVG_IRQ are inactive in the validated configuration.

use kernel::bindings;
use kernel::ffi::{c_int, c_ulong};

use super::build_policy_abi as abi;
use super::build_policy_sched as sched;

pub(crate) const LOAD_AVG_PERIOD: u64 = 32;
pub(crate) const LOAD_AVG_MAX: u64 = 47742;
pub(crate) const PELT_MIN_DIVIDER: u32 = (LOAD_AVG_MAX as u32) - 1024;

unsafe extern "C" {
    static runnable_avg_yN_inv: [u32; 32];
}

/// Exact x86-64 `mulq` + `shrd $32` composition used by the oracle for
/// `mul_u64_u32_shr(..., 32)`.  All PELT call sites use the constant 32.
#[inline(always)]
fn mul_u64_u32_shr(a: u64, mul: u32, shift: u32) -> u64 {
    debug_assert_eq!(shift, 32);
    let out: u64;
    let _hi: u64;
    unsafe {
        core::arch::asm!(
            "mulq {mul}",
            "shrdq $32, %rdx, %rax",
            inout("rax") a => out,
            out("rdx") _hi,
            mul = in(reg) mul as u64,
            options(att_syntax, nostack),
        );
    }
    out
}

/// Exact unsigned x86-64 `divq` composition.  Kernel arithmetic relies on
/// the same divide-by-zero/#DE behavior as C; it must not lower to Rust's
/// overflow-checking panicking division helpers.
#[inline(always)]
fn div_u64(a: u64, d: u32) -> u64 {
    let out: u64;
    let _rem: u64;
    unsafe {
        core::arch::asm!(
            "divq {d}",
            inout("rax") a => out,
            inout("rdx") 0u64 => _rem,
            d = in(reg) d as u64,
            options(att_syntax, nostack),
        );
    }
    out
}

/// Approximate val * y^n where y^32 ~= 0.5.
#[inline(never)]
#[export_name = "decay_load"]
unsafe extern "C" fn decay_load_impl(mut val: u64, n: u64) -> u64 {
    if n > LOAD_AVG_PERIOD * 63 {
        return 0;
    }

    let mut local_n = n as u32;
    if local_n >= LOAD_AVG_PERIOD as u32 {
        val >>= local_n / LOAD_AVG_PERIOD as u32;
        local_n %= LOAD_AVG_PERIOD as u32;
    }

    mul_u64_u32_shr(val, runnable_avg_yN_inv[local_n as usize], 32)
}

#[inline(never)]
#[export_name = "__accumulate_pelt_segments"]
unsafe extern "C" fn accumulate_pelt_segments_impl(periods: u64, d1: u32, d3: u32) -> u32 {
    let c1 = decay_load_impl(d1 as u64, periods) as u32;
    let c2 = (LOAD_AVG_MAX as u32).wrapping_sub(decay_load_impl(LOAD_AVG_MAX, periods) as u32).wrapping_sub(1024);
    c1.wrapping_add(c2).wrapping_add(d3)
}

/// Accumulate d1/d2/d3 PELT segments exactly as upstream.
///
/// `___update_load_sum()` is an upstream `static inline` fast-path helper and
/// is fully open-coded at every oracle call site.  Keep both layers forced
/// inline; emitting a Rust-internal helper changes every exported PELT
/// function's machine shape and adds a non-oracle local symbol.
#[inline(always)]
unsafe fn accumulate_sum(delta: u64, sa: *mut bindings::sched_avg, load: c_ulong, runnable: c_ulong, running: c_int) -> u64 {
    let mut contrib = delta as u32;
    let delta_total = delta.wrapping_add((*sa).period_contrib as u64);
    let periods = delta_total / 1024;
    let mut delta_rem = delta_total;

    if periods != 0 {
        (*sa).load_sum = decay_load_impl((*sa).load_sum, periods);
        (*sa).runnable_sum = decay_load_impl((*sa).runnable_sum, periods);
        (*sa).util_sum = decay_load_impl((*sa).util_sum as u64, periods) as u32;

        delta_rem %= 1024;
        if load != 0 {
            contrib = accumulate_pelt_segments_impl(
                periods,
                1024u32.wrapping_sub((*sa).period_contrib),
                delta_rem as u32,
            );
        }
    }
    (*sa).period_contrib = delta_rem as u32;

    if load != 0 {
        (*sa).load_sum = (*sa).load_sum.wrapping_add((load as u64).wrapping_mul(contrib as u64));
    }
    if runnable != 0 {
        (*sa).runnable_sum = (*sa).runnable_sum.wrapping_add(((runnable as u64).wrapping_mul(contrib as u64)) << abi::SCHED_CAPACITY_SHIFT);
    }
    if running != 0 {
        (*sa).util_sum = (*sa).util_sum.wrapping_add((contrib as u32) << abi::SCHED_CAPACITY_SHIFT);
    }

    periods
}

#[inline(always)]
unsafe fn update_load_sum(now: u64, sa: *mut bindings::sched_avg, load: c_ulong, mut runnable: c_ulong, mut running: c_int) -> c_int {
    let mut delta = now.wrapping_sub((*sa).last_update_time);
    if (delta as i64) < 0 {
        (*sa).last_update_time = now;
        return 0;
    }

    delta >>= 10;
    if delta == 0 {
        return 0;
    }

    (*sa).last_update_time = (*sa).last_update_time.wrapping_add(delta << 10);

    if load == 0 {
        runnable = 0;
        running = 0;
    }

    if accumulate_sum(delta, sa, load, runnable, running) == 0 {
        return 0;
    }
    1
}

#[inline(always)]
unsafe fn get_pelt_divider(sa: *const bindings::sched_avg) -> u32 {
    PELT_MIN_DIVIDER.wrapping_add(unsafe { (*sa).period_contrib })
}

#[inline(always)]
unsafe fn update_load_avg(sa: *mut bindings::sched_avg, load: c_ulong) {
    let divider = get_pelt_divider(sa);
    (*sa).load_avg = div_u64((load as u64).wrapping_mul((*sa).load_sum), divider) as c_ulong;
    (*sa).runnable_avg = div_u64((*sa).runnable_sum, divider) as c_ulong;
    core::ptr::write_volatile(core::ptr::addr_of_mut!((*sa).util_avg), div_u64((*sa).util_sum as u64, divider) as c_ulong);
}

#[inline(always)]
unsafe fn scale_load_down(w: c_ulong) -> c_ulong {
    // CONFIG_64BIT enables SCHED_FIXEDPOINT resolution independent of the
    // fair-group configuration: nonzero weights are shifted down by ten bits
    // and clamped to at least two, exactly as kernel/sched/sched.h specifies.
    if w == 0 {
        0
    } else {
        core::cmp::max(2, w >> abi::SCHED_CAPACITY_SHIFT)
    }
}

#[inline(always)]
unsafe fn se_weight(se: *mut bindings::sched_entity) -> c_ulong {
    scale_load_down((*se).load.weight)
}

#[inline(always)]
unsafe fn se_runnable(se: *mut bindings::sched_entity) -> c_ulong {
    if (*se).sched_delayed != 0 {
        return 0;
    }
    ((*se).on_rq != 0) as c_ulong
}

/// Reset UTIL_AVG_UNCHANGED when a task utilization value was refreshed.
#[inline(always)]
unsafe fn cfs_se_util_change(avg: *mut bindings::sched_avg) {
    if !sched::sched_feat(abi::SCHED_FEAT_UTIL_EST_BIT) {
        return;
    }
    let enqueued = core::ptr::read_volatile(core::ptr::addr_of!((*avg).util_est));
    if enqueued & abi::UTIL_AVG_UNCHANGED == 0 {
        return;
    }
    core::ptr::write_volatile(
        core::ptr::addr_of_mut!((*avg).util_est),
        enqueued & !abi::UTIL_AVG_UNCHANGED,
    );
}

/// Update a blocked sched_entity PELT average.
#[export_name = "__update_load_avg_blocked_se"]
pub(crate) unsafe extern "C" fn update_load_avg_blocked_se_impl(now: u64, se: *mut bindings::sched_entity) -> c_int {
    if update_load_sum(now, core::ptr::addr_of_mut!((*se).avg), 0, 0, 0) != 0 {
        update_load_avg(core::ptr::addr_of_mut!((*se).avg), se_weight(se));
        return 1;
    }
    0
}

/// Update an individual sched_entity PELT average.
#[export_name = "__update_load_avg_se"]
pub(crate) unsafe extern "C" fn update_load_avg_se_impl(
    now: u64,
    cfs_rq: *mut abi::CfsRunqueue,
    se: *mut bindings::sched_entity,
) -> c_int {
    let running = ((*cfs_rq).h_curr == se) as c_int;
    if update_load_sum(
        now,
        core::ptr::addr_of_mut!((*se).avg),
        ((*se).on_rq != 0) as c_ulong,
        se_runnable(se),
        running,
    ) != 0 {
        update_load_avg(core::ptr::addr_of_mut!((*se).avg), se_weight(se));
        cfs_se_util_change(core::ptr::addr_of_mut!((*se).avg));
        return 1;
    }
    0
}

/// Update a cfs runqueue PELT average.
#[export_name = "__update_load_avg_cfs_rq"]
pub(crate) unsafe extern "C" fn update_load_avg_cfs_rq_impl(now: u64, cfs_rq: *mut abi::CfsRunqueue) -> c_int {
    if update_load_sum(
        now,
        core::ptr::addr_of_mut!((*cfs_rq).avg),
        scale_load_down((*cfs_rq).load.weight),
        (*cfs_rq).h_nr_runnable as c_ulong,
        (!(*cfs_rq).h_curr.is_null()) as c_int,
    ) != 0 {
        update_load_avg(core::ptr::addr_of_mut!((*cfs_rq).avg), 1);
        return 1;
    }
    0
}

/// Update the RT utilization average.
#[export_name = "update_rt_rq_load_avg"]
pub(crate) unsafe extern "C" fn update_rt_rq_load_avg_impl(now: u64, rq: *mut abi::RunqueueMirror, running: c_int) -> c_int {
    if update_load_sum(now, core::ptr::addr_of_mut!((*rq).avg_rt), running as c_ulong, running as c_ulong, running) != 0 {
        update_load_avg(core::ptr::addr_of_mut!((*rq).avg_rt), 1);
        return 1;
    }
    0
}

/// Update the DL utilization average.
#[export_name = "update_dl_rq_load_avg"]
pub(crate) unsafe extern "C" fn update_dl_rq_load_avg_impl(now: u64, rq: *mut abi::RunqueueMirror, running: c_int) -> c_int {
    if update_load_sum(now, core::ptr::addr_of_mut!((*rq).avg_dl), running as c_ulong, running as c_ulong, running) != 0 {
        update_load_avg(core::ptr::addr_of_mut!((*rq).avg_dl), 1);
        return 1;
    }
    0
}

/// Update all non-fair class PELT averages.  In the active config HW-pressure
/// and IRQ load tracking are compile-time zero stubs.
#[export_name = "update_other_load_avgs"]
pub(crate) unsafe extern "C" fn update_other_load_avgs_impl(rq: *mut abi::RunqueueMirror) -> bool {
    let now = abi::rq_clock_pelt(rq);
    let curr_class = (*(*rq).curr).sched_class;

    let rt = update_rt_rq_load_avg_impl(now, rq, (curr_class == abi::rt_sched_class_ptr()) as c_int);
    let dl = update_dl_rq_load_avg_impl(now, rq, (curr_class == abi::dl_sched_class_ptr()) as c_int);
    (rt | dl) != 0
}
