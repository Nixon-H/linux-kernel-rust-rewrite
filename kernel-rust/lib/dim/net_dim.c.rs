// SPDX-License-Identifier: GPL-2.0 OR Linux-OpenIB

//! Pure-Rust migration of `lib/dim/net_dim.c`.
//!
//! This implements the network Dynamic Interrupt Moderation consumer exactly as upstream.
//! The DIM core is a separate Rust object and `rdma_dim` is a separate consumer object in the
//! `dimlib` composite. No C implementation fallback or export shim is used. Primitive-only
//! helpers expose kernel RCU/workqueue/memory accessor operations that bindgen cannot call.

use kernel::bindings;
use kernel::ffi::{c_int, c_ulong, c_void};
use kernel::prelude::*;

const NET_DIM_PARAMS_NUM_PROFILES: usize = bindings::NET_DIM_PARAMS_NUM_PROFILES as usize;
const DIM_CQ_PERIOD_NUM_MODES: usize = bindings::dim_cq_period_mode_DIM_CQ_PERIOD_NUM_MODES as usize;
const NET_DIM_DEFAULT_RX_CQ_PKTS_FROM_EQE: u16 =
    bindings::NET_DIM_DEFAULT_RX_CQ_PKTS_FROM_EQE as u16;
const NET_DIM_DEFAULT_TX_CQ_PKTS_FROM_EQE: u16 =
    bindings::NET_DIM_DEFAULT_TX_CQ_PKTS_FROM_EQE as u16;
const NET_DIM_DEF_PROFILE_CQE: u8 = bindings::NET_DIM_DEF_PROFILE_CQE as u8;
const NET_DIM_DEF_PROFILE_EQE: u8 = bindings::NET_DIM_DEF_PROFILE_EQE as u8;
const DIM_NEVENTS: u16 = bindings::DIM_NEVENTS as u16;

// Upstream `#define DIM_PROFILE_RX BIT(0)` and `#define DIM_PROFILE_TX BIT(1)`;
// bindgen does not materialize the BIT() macro forms, so the exact values are spelled out.
const DIM_PROFILE_RX: u8 = 1;
const DIM_PROFILE_TX: u8 = 2;

const DIM_CQ_PERIOD_MODE_START_FROM_CQE: u8 =
    bindings::dim_cq_period_mode_DIM_CQ_PERIOD_MODE_START_FROM_CQE as u8;

const DIM_START_MEASURE: u8 = bindings::dim_state_DIM_START_MEASURE as u8;
const DIM_MEASURE_IN_PROGRESS: u8 = bindings::dim_state_DIM_MEASURE_IN_PROGRESS as u8;
const DIM_APPLY_NEW_PROFILE: u8 = bindings::dim_state_DIM_APPLY_NEW_PROFILE as u8;

const DIM_PARKING_ON_TOP: u8 = bindings::dim_tune_state_DIM_PARKING_ON_TOP as u8;
const DIM_PARKING_TIRED: u8 = bindings::dim_tune_state_DIM_PARKING_TIRED as u8;
const DIM_GOING_RIGHT: u8 = bindings::dim_tune_state_DIM_GOING_RIGHT as u8;
const DIM_GOING_LEFT: u8 = bindings::dim_tune_state_DIM_GOING_LEFT as u8;

const DIM_STATS_WORSE: i32 = bindings::dim_stats_state_DIM_STATS_WORSE as i32;
const DIM_STATS_SAME: i32 = bindings::dim_stats_state_DIM_STATS_SAME as i32;
const DIM_STATS_BETTER: i32 = bindings::dim_stats_state_DIM_STATS_BETTER as i32;

const DIM_STEPPED: i32 = bindings::dim_step_result_DIM_STEPPED as i32;
const DIM_TOO_TIRED: i32 = bindings::dim_step_result_DIM_TOO_TIRED as i32;
const DIM_ON_EDGE: i32 = bindings::dim_step_result_DIM_ON_EDGE as i32;

const fn empty_rcu_head() -> bindings::callback_head {
    bindings::callback_head {
        next: core::ptr::null_mut(),
        func: None,
    }
}

const fn cq_moder(usec: u16, pkts: u16) -> bindings::dim_cq_moder {
    bindings::dim_cq_moder {
        usec,
        pkts,
        comps: 0,
        cq_period_mode: 0,
        rcu: empty_rcu_head(),
    }
}

struct ProfileTable(
    [[bindings::dim_cq_moder; NET_DIM_PARAMS_NUM_PROFILES]; DIM_CQ_PERIOD_NUM_MODES],
);

// SAFETY: the tables are immutable for the lifetime of the kernel image, exactly like the
// upstream `static const` arrays. The embedded zeroed `rcu_head` members in the shared table
// are never accessed through the static; RCU operations only ever run on the per-device copies
// produced by `kmemdup`.
unsafe impl Sync for ProfileTable {}

static RX_PROFILE: ProfileTable = ProfileTable([
    [
        cq_moder(1, NET_DIM_DEFAULT_RX_CQ_PKTS_FROM_EQE),
        cq_moder(8, NET_DIM_DEFAULT_RX_CQ_PKTS_FROM_EQE),
        cq_moder(64, NET_DIM_DEFAULT_RX_CQ_PKTS_FROM_EQE),
        cq_moder(128, NET_DIM_DEFAULT_RX_CQ_PKTS_FROM_EQE),
        cq_moder(256, NET_DIM_DEFAULT_RX_CQ_PKTS_FROM_EQE),
    ],
    [
        cq_moder(2, 256),
        cq_moder(8, 128),
        cq_moder(16, 64),
        cq_moder(32, 64),
        cq_moder(64, 64),
    ],
]);

static TX_PROFILE: ProfileTable = ProfileTable([
    [
        cq_moder(1, NET_DIM_DEFAULT_TX_CQ_PKTS_FROM_EQE),
        cq_moder(8, NET_DIM_DEFAULT_TX_CQ_PKTS_FROM_EQE),
        cq_moder(32, NET_DIM_DEFAULT_TX_CQ_PKTS_FROM_EQE),
        cq_moder(64, NET_DIM_DEFAULT_TX_CQ_PKTS_FROM_EQE),
        cq_moder(128, NET_DIM_DEFAULT_TX_CQ_PKTS_FROM_EQE),
    ],
    [
        cq_moder(5, 128),
        cq_moder(8, 64),
        cq_moder(16, 32),
        cq_moder(32, 32),
        cq_moder(64, 32),
    ],
]);

/// Upstream `IS_SIGNIFICANT_DIFF(val, ref)` macro.
///
/// The multiplication/division are unsigned-long operations after C's usual arithmetic
/// conversions. Valid upstream inputs do not overflow the signed subtraction; wrapping here only
/// avoids a Rust panic at the same undefined-input boundary.
#[inline]
fn is_significant_diff(val: i32, reference: i32) -> bool {
    if reference == 0 {
        return false;
    }

    let diff = val.wrapping_sub(reference).wrapping_abs();
    let numerator = (100 as c_ulong).wrapping_mul(diff as c_ulong);
    numerator / (reference as c_ulong) > 10
}

/// Upstream `dim_update_sample()` inline helper, implemented in Rust rather than delegated to C.
///
/// # Safety
///
/// `s` must be a valid writable sample pointer, exactly as in the upstream inline helper.
#[inline]
unsafe fn dim_update_sample(
    event_ctr: u16,
    packets: u64,
    bytes: u64,
    s: *mut bindings::dim_sample,
) {
    // SAFETY: forwarded from the upstream helper contract.
    unsafe {
        (*s).time = bindings::ktime_get();
        (*s).pkt_ctr = packets as u32;
        (*s).byte_ctr = bytes as u32;
        (*s).event_ctr = event_ctr;
    }
}

/// Return an RX moderation profile.
///
/// # Safety
///
/// As in upstream, `cq_period_mode` and `ix` must be valid profile-table indices.
#[no_mangle]
pub unsafe extern "C" fn net_dim_get_rx_moderation(
    cq_period_mode: u8,
    ix: c_int,
) -> bindings::dim_cq_moder {
    let mut cq_moder = RX_PROFILE.0[cq_period_mode as usize][ix as usize];
    cq_moder.cq_period_mode = cq_period_mode;
    cq_moder
}

kernel::export_c_symbol!(net_dim_get_rx_moderation);

/// Return the default RX moderation profile for a period mode.
///
/// # Safety
///
/// `cq_period_mode` must be valid, as in upstream.
#[no_mangle]
pub unsafe extern "C" fn net_dim_get_def_rx_moderation(
    cq_period_mode: u8,
) -> bindings::dim_cq_moder {
    let profile_ix = if cq_period_mode == DIM_CQ_PERIOD_MODE_START_FROM_CQE {
        NET_DIM_DEF_PROFILE_CQE
    } else {
        NET_DIM_DEF_PROFILE_EQE
    };
    // SAFETY: the selected constant index is inside the upstream profile table.
    unsafe { net_dim_get_rx_moderation(cq_period_mode, c_int::from(profile_ix)) }
}

kernel::export_c_symbol!(net_dim_get_def_rx_moderation);

/// Return a TX moderation profile.
///
/// # Safety
///
/// As in upstream, `cq_period_mode` and `ix` must be valid profile-table indices.
#[no_mangle]
pub unsafe extern "C" fn net_dim_get_tx_moderation(
    cq_period_mode: u8,
    ix: c_int,
) -> bindings::dim_cq_moder {
    let mut cq_moder = TX_PROFILE.0[cq_period_mode as usize][ix as usize];
    cq_moder.cq_period_mode = cq_period_mode;
    cq_moder
}

kernel::export_c_symbol!(net_dim_get_tx_moderation);

/// Return the default TX moderation profile for a period mode.
///
/// # Safety
///
/// `cq_period_mode` must be valid, as in upstream.
#[no_mangle]
pub unsafe extern "C" fn net_dim_get_def_tx_moderation(
    cq_period_mode: u8,
) -> bindings::dim_cq_moder {
    let profile_ix = if cq_period_mode == DIM_CQ_PERIOD_MODE_START_FROM_CQE {
        NET_DIM_DEF_PROFILE_CQE
    } else {
        NET_DIM_DEF_PROFILE_EQE
    };
    // SAFETY: the selected constant index is inside the upstream profile table.
    unsafe { net_dim_get_tx_moderation(cq_period_mode, c_int::from(profile_ix)) }
}

kernel::export_c_symbol!(net_dim_get_def_tx_moderation);

/// Initialize the DIM irq-moderation state hanging off a network device.
///
/// # Safety
///
/// `dev` must be a valid writable network-device pointer and the function pointers must obey
/// the upstream work-callback contracts.
#[no_mangle]
pub unsafe extern "C" fn net_dim_init_irq_moder(
    dev: *mut bindings::net_device,
    profile_flags: u8,
    coal_flags: u8,
    rx_mode: u8,
    tx_mode: u8,
    rx_dim_work: bindings::work_func_t,
    tx_dim_work: bindings::work_func_t,
) -> c_int {
    // SAFETY: primitive helper performs the upstream typed zeroed allocation and assignment.
    let moder = unsafe { bindings::dim_alloc_irq_moder(dev) };
    if moder.is_null() {
        return -(bindings::ENOMEM as c_int);
    }

    let len = NET_DIM_PARAMS_NUM_PROFILES * core::mem::size_of::<bindings::dim_cq_moder>();
    // SAFETY: the allocation was just successfully created.
    unsafe {
        (*moder).coal_flags = coal_flags;
        (*moder).profile_flags = profile_flags;
    }

    let mut rxp = core::ptr::null_mut::<bindings::dim_cq_moder>();
    if profile_flags & DIM_PROFILE_RX != 0 {
        // SAFETY: the moderator object is valid and the callback contract is upstream's.
        unsafe {
            (*moder).rx_dim_work = rx_dim_work;
            (*moder).dim_rx_mode = rx_mode;
            rxp = bindings::dim_kmemdup(
                RX_PROFILE.0[rx_mode as usize].as_ptr().cast::<c_void>(),
                len,
                bindings::GFP_KERNEL,
            )
            .cast::<bindings::dim_cq_moder>();
        }
        if rxp.is_null() {
            // SAFETY: `moder` came from the allocation above. Upstream intentionally leaves
            // `dev->irq_moder` unchanged on this error path; preserve that exact behavior.
            unsafe { bindings::kfree(moder.cast::<c_void>()) };
            return -(bindings::ENOMEM as c_int);
        }
        // SAFETY: primitive RCU assignment to the valid moderator field.
        unsafe {
            bindings::dim_rcu_assign_cq_moder(
                core::ptr::addr_of_mut!((*moder).rx_profile),
                rxp,
            )
        };
    }

    if profile_flags & DIM_PROFILE_TX != 0 {
        // SAFETY: the moderator object is valid and the callback contract is upstream's.
        let txp = unsafe {
            (*moder).tx_dim_work = tx_dim_work;
            (*moder).dim_tx_mode = tx_mode;
            bindings::dim_kmemdup(
                TX_PROFILE.0[tx_mode as usize].as_ptr().cast::<c_void>(),
                len,
                bindings::GFP_KERNEL,
            )
            .cast::<bindings::dim_cq_moder>()
        };
        if txp.is_null() {
            // SAFETY: upstream uses plain kfree for the not-yet-published RX copy on this
            // failure path and plain kfree for the moderator.
            unsafe {
                bindings::kfree(rxp.cast::<c_void>());
                bindings::kfree(moder.cast::<c_void>());
            }
            return -(bindings::ENOMEM as c_int);
        }
        // SAFETY: primitive RCU assignment to the valid moderator field.
        unsafe {
            bindings::dim_rcu_assign_cq_moder(
                core::ptr::addr_of_mut!((*moder).tx_profile),
                txp,
            )
        };
    }

    0
}

kernel::export_c_symbol!(net_dim_init_irq_moder);

/// Free DIM irq-moderation state. The caller must hold RTNL, exactly as upstream.
///
/// # Safety
///
/// `dev` must be a valid network-device pointer and RTNL must be held.
#[no_mangle]
pub unsafe extern "C" fn net_dim_free_irq_moder(dev: *mut bindings::net_device) {
    // SAFETY: primitive net_device field access; validity/RTNL contract is upstream's.
    let moder = unsafe { bindings::dim_dev_irq_moder(dev) };
    if moder.is_null() {
        return;
    }

    // SAFETY: primitive RTNL dereferences of the two profile fields.
    let (rxp, txp) = unsafe {
        (
            bindings::dim_rtnl_dereference_cq_moder(core::ptr::addr_of_mut!((*moder).rx_profile)),
            bindings::dim_rtnl_dereference_cq_moder(core::ptr::addr_of_mut!((*moder).tx_profile)),
        )
    };

    // SAFETY: primitive RCU assignments clear both fields before deferred frees.
    unsafe {
        bindings::dim_rcu_assign_cq_moder(
            core::ptr::addr_of_mut!((*moder).rx_profile),
            core::ptr::null_mut(),
        );
        bindings::dim_rcu_assign_cq_moder(
            core::ptr::addr_of_mut!((*moder).tx_profile),
            core::ptr::null_mut(),
        );
        bindings::dim_kfree_rcu_cq_moder(rxp);
        bindings::dim_kfree_rcu_cq_moder(txp);
        bindings::kfree(moder.cast::<c_void>());
    }
}

kernel::export_c_symbol!(net_dim_free_irq_moder);

/// Initialize a DIM instance's work and mode for the selected direction.
///
/// # Safety
///
/// `dev` and `dim` must be valid and the device must have initialized moderation state when
/// required by the upstream caller contract.
#[no_mangle]
pub unsafe extern "C" fn net_dim_setting(
    dev: *mut bindings::net_device,
    dim: *mut bindings::dim,
    is_tx: bool,
) {
    // SAFETY: primitive field access under the upstream caller contract.
    let irq_moder = unsafe { bindings::dim_dev_irq_moder(dev) };
    if irq_moder.is_null() {
        return;
    }

    // SAFETY: both objects are valid for the duration of the call.
    unsafe {
        if is_tx {
            bindings::dim_init_work(
                core::ptr::addr_of_mut!((*dim).work),
                (*irq_moder).tx_dim_work,
            );
            (*dim).mode = bindings::dim_read_once_u8(core::ptr::addr_of!(
                (*irq_moder).dim_tx_mode
            ));
            return;
        }

        bindings::dim_init_work(
            core::ptr::addr_of_mut!((*dim).work),
            (*irq_moder).rx_dim_work,
        );
        (*dim).mode = bindings::dim_read_once_u8(core::ptr::addr_of!(
            (*irq_moder).dim_rx_mode
        ));
    }
}

kernel::export_c_symbol!(net_dim_setting);

/// Cancel a DIM instance's work synchronously.
///
/// # Safety
///
/// `dim` must be valid and its embedded work must have been initialized.
#[no_mangle]
pub unsafe extern "C" fn net_dim_work_cancel(dim: *mut bindings::dim) {
    // SAFETY: forwarded from upstream; the return value is deliberately ignored upstream.
    unsafe {
        bindings::cancel_work_sync(core::ptr::addr_of_mut!((*dim).work));
    }
}

kernel::export_c_symbol!(net_dim_work_cancel);

/// Read the currently selected RX irq-moderation profile under RCU.
///
/// # Safety
///
/// `dev` and `dim` must be valid and the RX profile must exist, as in upstream.
#[no_mangle]
pub unsafe extern "C" fn net_dim_get_rx_irq_moder(
    dev: *mut bindings::net_device,
    dim: *mut bindings::dim,
) -> bindings::dim_cq_moder {
    // SAFETY: the upstream caller contract supplies valid objects/profile.
    unsafe {
        bindings::rcu_read_lock();
        let moder = bindings::dim_dev_irq_moder(dev);
        let profile = bindings::dim_rcu_dereference_cq_moder(core::ptr::addr_of_mut!((*moder).rx_profile));
        let mut res = *profile.add((*dim).profile_ix as usize);
        bindings::rcu_read_unlock();

        res.cq_period_mode = (*dim).mode;
        res
    }
}

kernel::export_c_symbol!(net_dim_get_rx_irq_moder);

/// Read the currently selected TX irq-moderation profile under RCU.
///
/// # Safety
///
/// `dev` and `dim` must be valid and the TX profile must exist, as in upstream.
#[no_mangle]
pub unsafe extern "C" fn net_dim_get_tx_irq_moder(
    dev: *mut bindings::net_device,
    dim: *mut bindings::dim,
) -> bindings::dim_cq_moder {
    // SAFETY: the upstream caller contract supplies valid objects/profile.
    unsafe {
        bindings::rcu_read_lock();
        let moder = bindings::dim_dev_irq_moder(dev);
        let profile = bindings::dim_rcu_dereference_cq_moder(core::ptr::addr_of_mut!((*moder).tx_profile));
        let mut res = *profile.add((*dim).profile_ix as usize);
        bindings::rcu_read_unlock();

        res.cq_period_mode = (*dim).mode;
        res
    }
}

kernel::export_c_symbol!(net_dim_get_tx_irq_moder);

/// Set the RX DIM period mode with upstream `WRITE_ONCE` semantics.
///
/// # Safety
///
/// `dev` and its moderation object must be valid.
#[no_mangle]
pub unsafe extern "C" fn net_dim_set_rx_mode(dev: *mut bindings::net_device, rx_mode: u8) {
    // SAFETY: forwarded from the upstream caller contract.
    unsafe {
        let moder = bindings::dim_dev_irq_moder(dev);
        bindings::dim_write_once_u8(core::ptr::addr_of_mut!((*moder).dim_rx_mode), rx_mode);
    }
}

kernel::export_c_symbol!(net_dim_set_rx_mode);

/// Set the TX DIM period mode with upstream `WRITE_ONCE` semantics.
///
/// # Safety
///
/// `dev` and its moderation object must be valid.
#[no_mangle]
pub unsafe extern "C" fn net_dim_set_tx_mode(dev: *mut bindings::net_device, tx_mode: u8) {
    // SAFETY: forwarded from the upstream caller contract.
    unsafe {
        let moder = bindings::dim_dev_irq_moder(dev);
        bindings::dim_write_once_u8(core::ptr::addr_of_mut!((*moder).dim_tx_mode), tx_mode);
    }
}

kernel::export_c_symbol!(net_dim_set_tx_mode);

/// Move one network moderation-profile step in the current direction.
///
/// # Safety
///
/// `dim` must be valid and writable.
unsafe fn net_dim_step(dim: &mut bindings::dim) -> i32 {
    if dim.tired == (NET_DIM_PARAMS_NUM_PROFILES as u8) * 2 {
        return DIM_TOO_TIRED;
    }

    match dim.tune_state {
        DIM_PARKING_ON_TOP | DIM_PARKING_TIRED => {}
        DIM_GOING_RIGHT => {
            if dim.profile_ix == (NET_DIM_PARAMS_NUM_PROFILES as u8) - 1 {
                return DIM_ON_EDGE;
            }
            dim.profile_ix = dim.profile_ix.wrapping_add(1);
            dim.steps_right = dim.steps_right.wrapping_add(1);
        }
        DIM_GOING_LEFT => {
            if dim.profile_ix == 0 {
                return DIM_ON_EDGE;
            }
            dim.profile_ix = dim.profile_ix.wrapping_sub(1);
            dim.steps_left = dim.steps_left.wrapping_add(1);
        }
        _ => {}
    }

    dim.tired = dim.tired.wrapping_add(1);
    DIM_STEPPED
}

/// Leave a parking state in the direction implied by the current profile index.
///
/// # Safety
///
/// `dim` must be valid and writable.
unsafe fn net_dim_exit_parking(dim: &mut bindings::dim) {
    dim.tune_state = if dim.profile_ix != 0 {
        DIM_GOING_LEFT
    } else {
        DIM_GOING_RIGHT
    };
    unsafe { net_dim_step(dim) };
}

fn net_dim_stats_compare(
    curr: &bindings::dim_stats,
    prev: &bindings::dim_stats,
) -> i32 {
    if prev.bpms == 0 {
        return if curr.bpms != 0 {
            DIM_STATS_BETTER
        } else {
            DIM_STATS_SAME
        };
    }

    if is_significant_diff(curr.bpms, prev.bpms) {
        return if curr.bpms > prev.bpms {
            DIM_STATS_BETTER
        } else {
            DIM_STATS_WORSE
        };
    }

    if prev.ppms == 0 {
        return if curr.ppms != 0 {
            DIM_STATS_BETTER
        } else {
            DIM_STATS_SAME
        };
    }

    if is_significant_diff(curr.ppms, prev.ppms) {
        return if curr.ppms > prev.ppms {
            DIM_STATS_BETTER
        } else {
            DIM_STATS_WORSE
        };
    }

    if prev.epms == 0 {
        return DIM_STATS_SAME;
    }

    if is_significant_diff(curr.epms, prev.epms) {
        return if curr.epms < prev.epms {
            DIM_STATS_BETTER
        } else {
            DIM_STATS_WORSE
        };
    }

    DIM_STATS_SAME
}

/// Apply the network DIM decision state machine.
///
/// # Safety
///
/// `dim` must be valid and writable.
unsafe fn net_dim_decision(
    curr_stats: &bindings::dim_stats,
    dim: *mut bindings::dim,
) -> bool {
    // SAFETY: forwarded from the upstream static-function contract.
    let dim = unsafe { &mut *dim };
    let prev_state = dim.tune_state;
    let prev_ix = dim.profile_ix;

    match dim.tune_state {
        DIM_PARKING_ON_TOP => {
            let stats_res = net_dim_stats_compare(curr_stats, &dim.prev_stats);
            if stats_res != DIM_STATS_SAME {
                unsafe { net_dim_exit_parking(dim) };
            }
        }
        DIM_PARKING_TIRED => {
            dim.tired = dim.tired.wrapping_sub(1);
            if dim.tired == 0 {
                unsafe { net_dim_exit_parking(dim) };
            }
        }
        DIM_GOING_RIGHT | DIM_GOING_LEFT => {
            let stats_res = net_dim_stats_compare(curr_stats, &dim.prev_stats);
            if stats_res != DIM_STATS_BETTER {
                unsafe { bindings::dim_turn(dim) };
            }

            if unsafe { bindings::dim_on_top(dim) } {
                unsafe { bindings::dim_park_on_top(dim) };
            } else {
                let step_res = unsafe { net_dim_step(dim) };
                if step_res == DIM_ON_EDGE {
                    unsafe { bindings::dim_park_on_top(dim) };
                } else if step_res == DIM_TOO_TIRED {
                    unsafe { bindings::dim_park_tired(dim) };
                }
            }
        }
        _ => {}
    }

    if prev_state != DIM_PARKING_ON_TOP || dim.tune_state != DIM_PARKING_ON_TOP {
        dim.prev_stats = *curr_stats;
    }

    dim.profile_ix != prev_ix
}

/// Copy the end-sample counters into the start sample, then enter measurement state.
///
/// # Safety
///
/// Both objects must be valid.
unsafe fn net_dim_start_measure(
    dim: *mut bindings::dim,
    end_sample: *const bindings::dim_sample,
) {
    // SAFETY: forwarded from the upstream control-flow contract.
    unsafe {
        dim_update_sample(
            (*end_sample).event_ctr,
            u64::from((*end_sample).pkt_ctr),
            u64::from((*end_sample).byte_ctr),
            core::ptr::addr_of_mut!((*dim).start_sample),
        );
        (*dim).state = DIM_MEASURE_IN_PROGRESS;
    }
}

/// Network DIM main algorithm entry point.
///
/// # Safety
///
/// `dim` and `end_sample` must be valid, and the embedded work item must have been initialized
/// by the consumer, exactly as required upstream.
#[no_mangle]
pub unsafe extern "C" fn net_dim(
    dim: *mut bindings::dim,
    end_sample: *const bindings::dim_sample,
) {
    // SAFETY: forwarded from the upstream exported-function contract.
    unsafe {
        match (*dim).state {
            DIM_MEASURE_IN_PROGRESS => {
                // BIT_GAP(BITS_PER_TYPE(u16), end, start) is modulo-2^16 subtraction.
                let nevents = (*end_sample)
                    .event_ctr
                    .wrapping_sub((*dim).start_sample.event_ctr);
                if nevents < DIM_NEVENTS {
                    return;
                }

                let mut curr_stats = bindings::dim_stats {
                    ppms: 0,
                    bpms: 0,
                    epms: 0,
                    cpms: 0,
                    cpe_ratio: 0,
                };
                if !bindings::dim_calc_stats(
                    core::ptr::addr_of!((*dim).start_sample),
                    end_sample,
                    core::ptr::addr_of_mut!(curr_stats),
                ) {
                    return;
                }

                if net_dim_decision(&curr_stats, dim) {
                    (*dim).state = DIM_APPLY_NEW_PROFILE;
                    bindings::schedule_work(core::ptr::addr_of_mut!((*dim).work));
                    return;
                }

                // Deliberate upstream fallthrough to DIM_START_MEASURE.
                net_dim_start_measure(dim, end_sample);
            }
            DIM_START_MEASURE => {
                net_dim_start_measure(dim, end_sample);
            }
            DIM_APPLY_NEW_PROFILE => {}
            _ => {}
        }
    }
}

kernel::export_c_symbol!(net_dim);

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(net_dim_rust)]
mod tests {
    use super::*;

    fn stats(bpms: i32, ppms: i32, epms: i32) -> bindings::dim_stats {
        bindings::dim_stats {
            ppms,
            bpms,
            epms,
            cpms: 0,
            cpe_ratio: 0,
        }
    }

    unsafe fn zeroed_dim() -> bindings::dim {
        // SAFETY: `struct dim` is C POD storage for these tests. The embedded work object is
        // not initialized because these tests do not reach the scheduling path.
        unsafe { core::mem::zeroed() }
    }

    #[test]
    fn profile_tables_and_defaults_match_upstream() {
        let rx0 = unsafe { net_dim_get_rx_moderation(0, 0) };
        assert_eq!((rx0.usec, rx0.pkts, rx0.cq_period_mode), (1, 256, 0));
        let rx_cqe = unsafe { net_dim_get_rx_moderation(1, 4) };
        assert_eq!((rx_cqe.usec, rx_cqe.pkts, rx_cqe.cq_period_mode), (64, 64, 1));
        let tx0 = unsafe { net_dim_get_tx_moderation(0, 0) };
        assert_eq!((tx0.usec, tx0.pkts, tx0.cq_period_mode), (1, 128, 0));
        let tx_cqe = unsafe { net_dim_get_tx_moderation(1, 4) };
        assert_eq!((tx_cqe.usec, tx_cqe.pkts, tx_cqe.cq_period_mode), (64, 32, 1));

        let def_rx = unsafe { net_dim_get_def_rx_moderation(1) };
        assert_eq!((def_rx.usec, def_rx.pkts, def_rx.cq_period_mode), (8, 128, 1));
        let def_tx = unsafe { net_dim_get_def_tx_moderation(0) };
        assert_eq!((def_tx.usec, def_tx.pkts, def_tx.cq_period_mode), (8, 128, 0));
    }

    #[test]
    fn stats_compare_uses_bandwidth_then_packets_then_events() {
        let prev = stats(1000, 100, 100);
        assert_eq!(net_dim_stats_compare(&stats(1120, 100, 100), &prev), DIM_STATS_BETTER);
        assert_eq!(net_dim_stats_compare(&stats(880, 100, 100), &prev), DIM_STATS_WORSE);
        assert_eq!(net_dim_stats_compare(&stats(1000, 112, 100), &prev), DIM_STATS_BETTER);
        assert_eq!(net_dim_stats_compare(&stats(1000, 100, 88), &prev), DIM_STATS_BETTER);
        assert_eq!(net_dim_stats_compare(&stats(1000, 100, 112), &prev), DIM_STATS_WORSE);
        assert_eq!(net_dim_stats_compare(&stats(1000, 100, 100), &prev), DIM_STATS_SAME);

        let zero = stats(0, 0, 0);
        assert_eq!(net_dim_stats_compare(&stats(1, 0, 0), &zero), DIM_STATS_BETTER);
        assert_eq!(net_dim_stats_compare(&stats(0, 0, 0), &zero), DIM_STATS_SAME);
    }

    #[test]
    fn step_parking_and_tired_edges_match_upstream() {
        let mut dim = unsafe { zeroed_dim() };
        let p = core::ptr::addr_of_mut!(dim);

        dim.tune_state = DIM_GOING_RIGHT;
        dim.profile_ix = 3;
        assert_eq!(unsafe { net_dim_step(&mut *p) }, DIM_STEPPED);
        assert_eq!(dim.profile_ix, 4);
        assert_eq!(dim.steps_right, 1);
        assert_eq!(dim.tired, 1);
        assert_eq!(unsafe { net_dim_step(&mut *p) }, DIM_ON_EDGE);

        dim.tune_state = DIM_GOING_LEFT;
        dim.profile_ix = 1;
        dim.tired = 0;
        assert_eq!(unsafe { net_dim_step(&mut *p) }, DIM_STEPPED);
        assert_eq!(dim.profile_ix, 0);
        assert_eq!(dim.steps_left, 1);
        assert_eq!(unsafe { net_dim_step(&mut *p) }, DIM_ON_EDGE);

        // Move off the left edge before exercising the tired counter: at index 0 in
        // DIM_GOING_LEFT the correct result is DIM_ON_EDGE regardless of tiredness.
        dim.profile_ix = 2;
        dim.tired = 9;
        assert_eq!(unsafe { net_dim_step(&mut *p) }, DIM_STEPPED);
        assert_eq!(dim.tired, 10);
        assert_eq!(unsafe { net_dim_step(&mut *p) }, DIM_TOO_TIRED);

        dim.tired = 0;
        dim.profile_ix = 2;
        dim.tune_state = DIM_PARKING_ON_TOP;
        unsafe { net_dim_exit_parking(&mut *p) };
        assert_eq!(dim.tune_state, DIM_GOING_LEFT);
        assert_eq!(dim.profile_ix, 1);
    }

    #[test]
    fn start_measure_uses_end_sample_then_sets_state() {
        let mut dim = unsafe { zeroed_dim() };
        let end = bindings::dim_sample {
            time: 0,
            pkt_ctr: 123,
            byte_ctr: 456,
            event_ctr: 7,
            comp_ctr: 0,
        };

        dim.state = DIM_START_MEASURE;
        unsafe { net_dim(core::ptr::addr_of_mut!(dim), &end) };
        assert_eq!(dim.state, DIM_MEASURE_IN_PROGRESS);
        assert_eq!(dim.start_sample.event_ctr, 7);
        assert_eq!(dim.start_sample.pkt_ctr, 123);
        assert_eq!(dim.start_sample.byte_ctr, 456);
    }
    #[test]
    fn init_setting_get_and_free_lifecycle() {
        unsafe {
            let size = bindings::dim_net_device_size();
            let dev = bindings::kzalloc(size, bindings::GFP_KERNEL) as *mut bindings::net_device;
            assert!(!dev.is_null());

            let rc = net_dim_init_irq_moder(
                dev,
                DIM_PROFILE_RX | DIM_PROFILE_TX,
                0,
                0,
                0,
                None,
                None,
            );
            assert_eq!(rc, 0);

            let moder = bindings::dim_dev_irq_moder(dev);
            assert!(!moder.is_null());
            assert!(!(*moder).rx_profile.is_null());
            assert!(!(*moder).tx_profile.is_null());

            net_dim_set_rx_mode(dev, 1);
            net_dim_set_tx_mode(dev, 1);
            assert_eq!((*moder).dim_rx_mode, 1);
            assert_eq!((*moder).dim_tx_mode, 1);

            let mut dim = zeroed_dim();
            dim.profile_ix = 2;
            dim.mode = 1;
            let rxm = net_dim_get_rx_irq_moder(dev, core::ptr::addr_of_mut!(dim));
            assert_eq!((rxm.usec, rxm.pkts, rxm.cq_period_mode), (64, 256, 1));
            let txm = net_dim_get_tx_irq_moder(dev, core::ptr::addr_of_mut!(dim));
            assert_eq!((txm.usec, txm.pkts, txm.cq_period_mode), (32, 128, 1));

            net_dim_setting(dev, core::ptr::addr_of_mut!(dim), false);
            assert_eq!(dim.mode, 1);
            net_dim_work_cancel(core::ptr::addr_of_mut!(dim));

            bindings::dim_rtnl_lock();
            net_dim_free_irq_moder(dev);
            bindings::dim_rtnl_unlock();

            bindings::kfree(dev.cast::<c_void>());
        }
    }
}

