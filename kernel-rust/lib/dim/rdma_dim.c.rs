// SPDX-License-Identifier: GPL-2.0 OR Linux-OpenIB

//! Pure-Rust migration of `lib/dim/rdma_dim.c`.
//!
//! This implements the RDMA Dynamic Interrupt Moderation consumer state machine exactly as
//! upstream. The DIM core and `net_dim` consumer remain separate translation units in the
//! `dimlib` composite. No C implementation fallback or export shim is used.

use kernel::bindings;
use kernel::ffi::c_ulong;
use kernel::prelude::*;

const DIM_PARKING_ON_TOP: u8 = bindings::dim_tune_state_DIM_PARKING_ON_TOP as u8;
const DIM_PARKING_TIRED: u8 = bindings::dim_tune_state_DIM_PARKING_TIRED as u8;
const DIM_GOING_RIGHT: u8 = bindings::dim_tune_state_DIM_GOING_RIGHT as u8;
const DIM_GOING_LEFT: u8 = bindings::dim_tune_state_DIM_GOING_LEFT as u8;
const DIM_START_MEASURE: u8 = bindings::dim_state_DIM_START_MEASURE as u8;
const DIM_MEASURE_IN_PROGRESS: u8 = bindings::dim_state_DIM_MEASURE_IN_PROGRESS as u8;
const DIM_APPLY_NEW_PROFILE: u8 = bindings::dim_state_DIM_APPLY_NEW_PROFILE as u8;
const DIM_STATS_WORSE: i32 = bindings::dim_stats_state_DIM_STATS_WORSE as i32;
const DIM_STATS_SAME: i32 = bindings::dim_stats_state_DIM_STATS_SAME as i32;
const DIM_STATS_BETTER: i32 = bindings::dim_stats_state_DIM_STATS_BETTER as i32;
const DIM_STEPPED: i32 = bindings::dim_step_result_DIM_STEPPED as i32;
const DIM_ON_EDGE: i32 = bindings::dim_step_result_DIM_ON_EDGE as i32;
const DIM_NEVENTS: u32 = bindings::DIM_NEVENTS;
const RDMA_DIM_PARAMS_NUM_PROFILES: u8 = bindings::RDMA_DIM_PARAMS_NUM_PROFILES as u8;

/// Upstream `IS_SIGNIFICANT_DIFF(val, ref)` macro.
///
/// The multiplication and division are unsigned-long operations after C's usual arithmetic
/// conversions. Valid upstream inputs do not overflow the signed `val - ref` subtraction; the
/// wrapping subtraction here only avoids a Rust panic at the same undefined-input boundary.
#[inline]
fn is_significant_diff(val: i32, reference: i32) -> bool {
    if reference == 0 {
        return false;
    }

    let diff = val.wrapping_sub(reference).wrapping_abs();
    let numerator = (100 as c_ulong).wrapping_mul(diff as c_ulong);
    numerator / (reference as c_ulong) > 10
}

/// Upstream `dim_update_sample()` followed by the completion-counter assignment.
///
/// # Safety
///
/// `s` must be a valid writable sample pointer, exactly as in the upstream inline helper.
#[inline]
unsafe fn dim_update_sample_with_comps(
    event_ctr: u16,
    packets: u64,
    bytes: u64,
    comps: u64,
    s: *mut bindings::dim_sample,
) {
    // SAFETY: forwarded from the upstream helper contract.
    unsafe {
        (*s).time = bindings::ktime_get();
        (*s).pkt_ctr = packets as u32;
        (*s).byte_ctr = bytes as u32;
        (*s).event_ctr = event_ctr;
        (*s).comp_ctr = comps as u32;
    }
}

/// Move one RDMA moderation-profile step in the current direction.
///
/// # Safety
///
/// `dim` must be a valid writable DIM object, exactly as in upstream.
unsafe fn rdma_dim_step(dim: &mut bindings::dim) -> i32 {
    if dim.tune_state == DIM_GOING_RIGHT {
        if dim.profile_ix == RDMA_DIM_PARAMS_NUM_PROFILES - 1 {
            return DIM_ON_EDGE;
        }
        dim.profile_ix = dim.profile_ix.wrapping_add(1);
        dim.steps_right = dim.steps_right.wrapping_add(1);
    }

    if dim.tune_state == DIM_GOING_LEFT {
        if dim.profile_ix == 0 {
            return DIM_ON_EDGE;
        }
        dim.profile_ix = dim.profile_ix.wrapping_sub(1);
        dim.steps_left = dim.steps_left.wrapping_add(1);
    }

    DIM_STEPPED
}

/// Compare current and previous RDMA rate statistics.
///
/// # Safety
///
/// Both pointers must reference valid statistics objects, exactly as in upstream.
unsafe fn rdma_dim_stats_compare(
    curr: *const bindings::dim_stats,
    prev: *const bindings::dim_stats,
) -> i32 {
    // SAFETY: forwarded from the upstream function contract.
    let (curr, prev) = unsafe { (&*curr, &*prev) };

    if prev.cpms == 0 {
        return DIM_STATS_SAME;
    }

    if is_significant_diff(curr.cpms, prev.cpms) {
        return if curr.cpms > prev.cpms {
            DIM_STATS_BETTER
        } else {
            DIM_STATS_WORSE
        };
    }

    if is_significant_diff(curr.cpe_ratio, prev.cpe_ratio) {
        return if curr.cpe_ratio > prev.cpe_ratio {
            DIM_STATS_BETTER
        } else {
            DIM_STATS_WORSE
        };
    }

    DIM_STATS_SAME
}

/// Apply the RDMA DIM decision state machine.
///
/// # Safety
///
/// Both pointers must reference valid writable objects, exactly as in upstream.
unsafe fn rdma_dim_decision(
    curr_stats: *const bindings::dim_stats,
    dim: &mut bindings::dim,
) -> bool {
    // SAFETY: forwarded from the upstream function contract.
    let curr_stats = unsafe { &*curr_stats };
    let prev_ix = dim.profile_ix;
    let state = dim.tune_state;

    if state != DIM_PARKING_ON_TOP && state != DIM_PARKING_TIRED {
        let stats_res = unsafe {
            rdma_dim_stats_compare(curr_stats, core::ptr::addr_of!(dim.prev_stats))
        };

        if stats_res == DIM_STATS_SAME {
            if curr_stats.cpe_ratio <= 50 * i32::from(prev_ix) {
                dim.profile_ix = 0;
            }
        } else {
            if stats_res == DIM_STATS_WORSE {
                unsafe { bindings::dim_turn(dim) };
            }
            // Upstream `DIM_STATS_WORSE` deliberately falls through into the
            // `DIM_STATS_BETTER` case after turning.
            let step_res = unsafe { rdma_dim_step(dim) };
            if step_res == DIM_ON_EDGE {
                unsafe { bindings::dim_turn(dim) };
            }
        }
    }

    // `struct dim_stats` is a C POD object; copy all five scalar fields as upstream's struct
    // assignment does. Explicit fields avoid any Rust move/raw-pointer ownership ambiguity.
    dim.prev_stats.ppms = curr_stats.ppms;
    dim.prev_stats.bpms = curr_stats.bpms;
    dim.prev_stats.epms = curr_stats.epms;
    dim.prev_stats.cpms = curr_stats.cpms;
    dim.prev_stats.cpe_ratio = curr_stats.cpe_ratio;

    dim.profile_ix != prev_ix
}

/// RDMA DIM main algorithm entry point.
///
/// # Safety
///
/// `dim` must be a valid writable DIM object whose embedded work item has been initialized by
/// its consumer, exactly as required by upstream.
#[no_mangle]
pub unsafe extern "C" fn rdma_dim(dim: *mut bindings::dim, completions: u64) {
    // SAFETY: forwarded from the upstream exported-function contract.
    let dim = unsafe { &mut *dim };
    let curr_sample = core::ptr::addr_of_mut!(dim.measuring_sample);
    let mut curr_stats = bindings::dim_stats {
        ppms: 0,
        bpms: 0,
        epms: 0,
        cpms: 0,
        cpe_ratio: 0,
    };

    // SAFETY: `curr_sample` is the embedded measuring sample of the valid DIM object.
    unsafe {
        dim_update_sample_with_comps(
            (*curr_sample).event_ctr.wrapping_add(1),
            0,
            0,
            u64::from((*curr_sample).comp_ctr).wrapping_add(completions),
            core::ptr::addr_of_mut!(dim.measuring_sample),
        );
    }

    match dim.state {
        DIM_MEASURE_IN_PROGRESS => {
            // The C operands are promoted to `int` and the result is converted to u32. For
            // all representable u16 inputs this is the same modulo-2^32 value as this wrapping
            // subtraction.
            let nevents = u32::from(unsafe { (*curr_sample).event_ctr })
                .wrapping_sub(u32::from(dim.start_sample.event_ctr));
            if nevents < DIM_NEVENTS {
                return;
            }

            // SAFETY: all three objects are valid embedded/local objects as required upstream.
            if !unsafe {
                bindings::dim_calc_stats(
                    core::ptr::addr_of!(dim.start_sample),
                    curr_sample,
                    core::ptr::addr_of_mut!(curr_stats),
                )
            } {
                return;
            }

            // SAFETY: both objects remain valid for the duration of the call.
            if unsafe {
                rdma_dim_decision(core::ptr::addr_of!(curr_stats), dim)
            } {
                dim.state = DIM_APPLY_NEW_PROFILE;
                // SAFETY: upstream requires the consumer to initialize the embedded work item
                // before passing the DIM object to this function.
                unsafe { bindings::schedule_work(core::ptr::addr_of_mut!(dim.work)) };
                return;
            }

            // Deliberate upstream fallthrough from `DIM_MEASURE_IN_PROGRESS` to
            // `DIM_START_MEASURE` when no new profile must be applied.
            dim.state = DIM_MEASURE_IN_PROGRESS;
            // SAFETY: both sample objects are valid embedded objects.
            unsafe {
                dim_update_sample_with_comps(
                    (*curr_sample).event_ctr,
                    0,
                    0,
                    u64::from((*curr_sample).comp_ctr),
                    core::ptr::addr_of_mut!(dim.start_sample),
                );
            }
        }
        DIM_START_MEASURE => {
            dim.state = DIM_MEASURE_IN_PROGRESS;
            // SAFETY: both sample objects are valid embedded objects.
            unsafe {
                dim_update_sample_with_comps(
                    (*curr_sample).event_ctr,
                    0,
                    0,
                    u64::from((*curr_sample).comp_ctr),
                    core::ptr::addr_of_mut!(dim.start_sample),
                );
            }
        }
        DIM_APPLY_NEW_PROFILE => {}
        _ => {}
    }
}

kernel::export_c_symbol!(rdma_dim);

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(rdma_dim_rust)]
mod tests {
    use super::*;

    fn stats(cpms: i32, cpe_ratio: i32) -> bindings::dim_stats {
        bindings::dim_stats {
            ppms: 0,
            bpms: 0,
            epms: 0,
            cpms,
            cpe_ratio,
        }
    }

    unsafe fn zeroed_dim() -> bindings::dim {
        // SAFETY: `struct dim` is C POD storage for these tests. The embedded work object is
        // not initialized because none of these tests reaches the scheduling path.
        unsafe { core::mem::zeroed() }
    }

    #[test]
    fn significant_diff_uses_reference_scaled_unsigned_arithmetic() {
        assert!(is_significant_diff(112, 100));
        assert!(is_significant_diff(88, 100));
        assert!(!is_significant_diff(110, 100));
        assert!(!is_significant_diff(90, 100));
        assert!(!is_significant_diff(1, 0));
    }

    #[test]
    fn step_and_stats_comparison_match_upstream() {
        let mut dim = unsafe { zeroed_dim() };
        let p = core::ptr::addr_of_mut!(dim);

        dim.tune_state = DIM_GOING_RIGHT;
        dim.profile_ix = 3;
        assert_eq!(unsafe { rdma_dim_step(&mut *p) }, DIM_STEPPED);
        assert_eq!(dim.profile_ix, 4);
        assert_eq!(dim.steps_right, 1);

        dim.profile_ix = RDMA_DIM_PARAMS_NUM_PROFILES - 1;
        assert_eq!(unsafe { rdma_dim_step(&mut *p) }, DIM_ON_EDGE);

        dim.tune_state = DIM_GOING_LEFT;
        dim.profile_ix = 1;
        assert_eq!(unsafe { rdma_dim_step(&mut *p) }, DIM_STEPPED);
        assert_eq!(dim.profile_ix, 0);
        assert_eq!(dim.steps_left, 1);
        assert_eq!(unsafe { rdma_dim_step(&mut *p) }, DIM_ON_EDGE);

        let zero_prev = stats(0, 0);
        let hundred = stats(100, 100);
        let better = stats(112, 100);
        let worse = stats(88, 100);
        assert_eq!(
            unsafe { rdma_dim_stats_compare(&hundred, &zero_prev) },
            DIM_STATS_SAME
        );
        assert_eq!(
            unsafe { rdma_dim_stats_compare(&better, &hundred) },
            DIM_STATS_BETTER
        );
        assert_eq!(
            unsafe { rdma_dim_stats_compare(&worse, &hundred) },
            DIM_STATS_WORSE
        );
    }

    #[test]
    fn decision_and_start_measure_preserve_control_flow() {
        let mut dim = unsafe { zeroed_dim() };
        let p = core::ptr::addr_of_mut!(dim);
        let current = stats(100, 100);

        dim.tune_state = DIM_GOING_RIGHT;
        dim.profile_ix = 2;
        dim.prev_stats = current;
        assert!(unsafe { rdma_dim_decision(&current, &mut *p) });
        assert_eq!(dim.profile_ix, 0);
        assert_eq!(dim.prev_stats.cpms, 100);
        assert_eq!(dim.prev_stats.cpe_ratio, 100);

        dim.state = DIM_START_MEASURE;
        dim.measuring_sample.event_ctr = 7;
        dim.measuring_sample.comp_ctr = 70;
        unsafe { rdma_dim(p, 0) };
        assert_eq!(dim.state, DIM_MEASURE_IN_PROGRESS);
        assert_eq!(dim.measuring_sample.event_ctr, 8);
        assert_eq!(dim.start_sample.event_ctr, 8);
        assert_eq!(dim.start_sample.comp_ctr, 70);
    }
}
