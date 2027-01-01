// SPDX-License-Identifier: GPL-2.0-only
//! Genuine source-level Rust port of Linux 7.3.7 `kernel/sched/loadavg.c`
//! as textually included by `kernel/sched/build_utility.c`.
//!
//! Global load-average calculation: exponentially decaying average of
//! nr_running + nr_uninterruptible, distributed per-CPU with a global fold.
//!
//! Exact arithmetic preservation:
//! - `calc_load` composes `load * exp + active * (FIXED_1 - exp)` with the
//!   conditional `FIXED_1 - 1` rounding add when `active >= load`, then
//!   divides by FIXED_1 — all wrapping unsigned-long arithmetic, exactly
//!   upstream.
//! - `fixed_power_int` is the exact O(log n) fixed-point exponentiation with
//!   the same rounding composition at each squaring/multiply step.
//! - The NO_HZ machinery is entirely config-inactive (NO_HZ_COMMON unset):
//!   `calc_load_nohz_read` is the zero constant and `calc_global_nohz` is
//!   empty, exactly the upstream !CONFIG_NO_HZ_COMMON expansion.
//! - time_before/time_after wrap-around comparisons use signed-long
//!   subtraction arithmetic exactly as upstream.
//!
//! Memory ordering: `calc_load_update` reads use READ_ONCE composition and
//! the final write uses WRITE_ONCE; the atomic_long operations on
//! calc_load_tasks are LOCKed x86 forms.  No ordering is added or removed.
//!
//! CONFIG dependency edges: NO_HZ_COMMON unset eliminates the entire nohz
//! delta-index machinery including calc_load_nohz_{start,stop,remote}.

use kernel::ffi::{c_int, c_long, c_uint, c_ulong};

use super::build_utility_abi as abi;

unsafe extern "C" {
    static jiffies: c_ulong;
}

/// Upstream `atomic_long_t calc_load_tasks` — global accumulated active count.
#[export_name = "calc_load_tasks"]
static mut CALC_LOAD_TASKS: c_long = 0;

/// Upstream `unsigned long calc_load_update` — next global sample window end.
#[export_name = "calc_load_update"]
static mut CALC_LOAD_UPDATE: c_ulong = 0;

/// Upstream `unsigned long avenrun[3]` — the exported load average array.
#[export_name = "avenrun"]
static mut AVENRUN: [c_ulong; 3] = [0; 3];

/// Upstream `time_after` — wrapping signed-long comparison.
#[inline(always)]
fn time_after(a: c_ulong, b: c_ulong) -> bool {
    (b as c_long).wrapping_sub(a as c_long) < 0
}

/// Upstream `time_before`.
#[inline(always)]
fn time_before(a: c_ulong, b: c_ulong) -> bool {
    time_after(b, a)
}

/// Upstream `calc_load` inline from sched.h — see module header.
#[inline(always)]
fn calc_load(load: c_ulong, exp: c_ulong, active: c_ulong) -> c_ulong {
    let mut newload = load
        .wrapping_mul(exp)
        .wrapping_add(active.wrapping_mul(abi::FIXED_1.wrapping_sub(exp)));
    if active >= load {
        newload = newload.wrapping_add(abi::FIXED_1 - 1);
    }
    newload / abi::FIXED_1
}

/// Upstream `get_avenrun`.  Absent from bindgen — exact-name emission.
///
/// # Safety
///
/// `loads` must reference valid writable storage for three unsigned longs.
#[inline(never)]
#[export_name = "get_avenrun"]
pub(crate) unsafe extern "C" fn get_avenrun_impl(loads: *mut c_ulong, offset: c_ulong, shift: c_int) {
    // SAFETY: valid storage is the upstream caller contract.  avenrun reads
    // are plain single-copy reads — no locking, exactly upstream.
    unsafe {
        let a0 = core::ptr::read_volatile(core::ptr::addr_of!(AVENRUN[0]));
        let a1 = core::ptr::read_volatile(core::ptr::addr_of!(AVENRUN[1]));
        let a2 = core::ptr::read_volatile(core::ptr::addr_of!(AVENRUN[2]));
        core::ptr::write_volatile(
            loads,
            a0.wrapping_add(offset) << shift,
        );
        core::ptr::write_volatile(
            loads.add(1),
            a1.wrapping_add(offset) << shift,
        );
        core::ptr::write_volatile(
            loads.add(2),
            a2.wrapping_add(offset) << shift,
        );
    }
}

/// Upstream `calc_load_fold_active` — per-CPU delta computation.  Absent
/// from bindgen (struct rq is scheduler-internal), exact-name emission.
///
/// # Safety
///
/// `this_rq` must reference valid runqueue storage.
#[inline(never)]
#[export_name = "calc_load_fold_active"]
pub(crate) unsafe extern "C" fn calc_load_fold_active_impl(
    this_rq: *mut abi::RunqueueMirror,
    adjust: c_long,
) -> c_long {
    // SAFETY: valid runqueue storage is the upstream caller contract.
    unsafe {
        let mut delta: c_long = 0;
        let nr_running = core::ptr::read_volatile(core::ptr::addr_of!((*this_rq).nr_running));
        let mut nr_active = (nr_running as c_long).wrapping_sub(adjust);
        let nr_unint = core::ptr::read_volatile(core::ptr::addr_of!((*this_rq).nr_uninterruptible));
        nr_active = nr_active.wrapping_add(nr_unint as c_long);

        let cur = core::ptr::read_volatile(core::ptr::addr_of!((*this_rq).calc_load_active));
        if nr_active != cur {
            delta = nr_active.wrapping_sub(cur);
            core::ptr::write_volatile(
                core::ptr::addr_of_mut!((*this_rq).calc_load_active),
                nr_active,
            );
        }

        delta
    }
}

/// Upstream `fixed_power_int` — oracle-local fixed-point exponentiation.
/// See the module header for the exact rounding composition.
#[inline(never)]
#[export_name = "fixed_power_int"]
unsafe extern "C" fn fixed_power_int_impl(x: c_ulong, frac_bits: c_ulong, n: c_uint) -> c_ulong {
    let mut result: c_ulong = 1 << frac_bits;
    let mut x = x;
    let mut n = n;

    if n != 0 {
        loop {
            if n & 1 != 0 {
                result = result.wrapping_mul(x);
                result = result.wrapping_add(1 << (frac_bits - 1));
                result >>= frac_bits;
            }
            n >>= 1;
            if n == 0 {
                break;
            }
            x = x.wrapping_mul(x);
            x = x.wrapping_add(1 << (frac_bits - 1));
            x >>= frac_bits;
        }
    }

    result
}

/// Upstream `calc_load_n`.
///
/// # Safety
///
/// Upstream C ABI contract (pure arithmetic, no memory access).
#[inline(never)]
#[export_name = "calc_load_n"]
pub(crate) unsafe extern "C" fn calc_load_n_impl(
    load: c_ulong,
    exp: c_ulong,
    active: c_ulong,
    n: c_uint,
) -> c_ulong {
    // SAFETY: pure arithmetic composition.
    unsafe { calc_load(load, fixed_power_int_impl(exp, abi::FSHIFT as c_ulong, n), active) }
}

/// Upstream `calc_load_nohz_read` — !CONFIG_NO_HZ_COMMON expansion: zero.
#[inline(always)]
fn calc_load_nohz_read() -> c_long {
    0
}

/// Upstream `calc_global_load` — the periodic global update, called from the
/// timer code.
///
/// # Safety
///
/// Upstream C ABI contract.
#[inline(never)]
#[export_name = "calc_global_load"]
pub(crate) unsafe extern "C" fn calc_global_load_impl() {
    // SAFETY: upstream contract.  All arithmetic wraps exactly like upstream.
    unsafe {
        let j = core::ptr::read_volatile(core::ptr::addr_of!(jiffies));
        let sample_window = core::ptr::read_volatile(core::ptr::addr_of!(CALC_LOAD_UPDATE));
        if time_before(j, sample_window.wrapping_add(10)) {
            return;
        }

        // Fold the 'old' NO_HZ delta — a zero constant in this configuration.
        let delta = calc_load_nohz_read();
        if delta != 0 {
            abi::atomic_long_add(
                delta,
                core::ptr::addr_of_mut!(CALC_LOAD_TASKS),
            );
        }

        let mut active = abi::atomic_long_read(core::ptr::addr_of!(CALC_LOAD_TASKS));
        active = if active > 0 {
            active.wrapping_mul(abi::FIXED_1 as c_long)
        } else {
            0
        };
        let active = active as c_ulong;

        let a0 = core::ptr::read_volatile(core::ptr::addr_of!(AVENRUN[0]));
        let a1 = core::ptr::read_volatile(core::ptr::addr_of!(AVENRUN[1]));
        let a2 = core::ptr::read_volatile(core::ptr::addr_of!(AVENRUN[2]));
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!(AVENRUN[0]),
            calc_load(a0, abi::EXP_1, active),
        );
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!(AVENRUN[1]),
            calc_load(a1, abi::EXP_5, active),
        );
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!(AVENRUN[2]),
            calc_load(a2, abi::EXP_15, active),
        );

        core::ptr::write_volatile(
            core::ptr::addr_of_mut!(CALC_LOAD_UPDATE),
            sample_window.wrapping_add(abi::LOAD_FREQ),
        );

        // calc_global_nohz() — empty in the !CONFIG_NO_HZ_COMMON expansion.
    }
}

/// Upstream `calc_global_load_tick` — per-CPU periodic active-count update
/// called from sched_tick.
///
/// # Safety
///
/// `this_rq` must reference valid runqueue storage.
#[inline(never)]
#[export_name = "calc_global_load_tick"]
pub(crate) unsafe extern "C" fn calc_global_load_tick_impl(this_rq: *mut abi::RunqueueMirror) {
    // SAFETY: upstream contract.
    unsafe {
        let j = core::ptr::read_volatile(core::ptr::addr_of!(jiffies));
        let update = core::ptr::read_volatile(core::ptr::addr_of!((*this_rq).calc_load_update));
        if time_before(j, update) {
            return;
        }

        let delta = calc_load_fold_active_impl(this_rq, 0);
        if delta != 0 {
            abi::atomic_long_add(delta, core::ptr::addr_of_mut!(CALC_LOAD_TASKS));
        }

        let cur = core::ptr::read_volatile(core::ptr::addr_of!((*this_rq).calc_load_update));
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*this_rq).calc_load_update),
            cur.wrapping_add(abi::LOAD_FREQ),
        );
    }
}
