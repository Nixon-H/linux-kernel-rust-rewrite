// SPDX-License-Identifier: GPL-2.0 OR Linux-OpenIB

//! Pure-Rust migration of `lib/dim/dim.c`.
//!
//! This implements the generic Dynamic Interrupt Moderation state machine and rate-statistics
//! arithmetic exactly as upstream. The `net_dim`/`rdma_dim` consumers in the surrounding
//! composite remain separate upstream translation units in this batch; only `dim.c` is migrated.

use kernel::bindings;
use kernel::prelude::*;

const DIM_PARKING_ON_TOP: u8 = 0;
const DIM_PARKING_TIRED: u8 = 1;
const DIM_GOING_RIGHT: u8 = 2;
const DIM_GOING_LEFT: u8 = 3;
const DIM_NEVENTS: u32 = 64;
const NSEC_PER_USEC: i64 = 1000;

#[inline]
fn bit_gap_u32(end: u32, start: u32) -> u32 {
    // Upstream BIT_GAP(BITS_PER_TYPE(u32), end, start) is modulo-2^32 subtraction.
    end.wrapping_sub(start)
}

#[inline]
fn div_round_down_ull(numerator: u64, divisor: u32) -> u64 {
    numerator / u64::from(divisor)
}

#[inline]
fn div_round_up_ull(numerator: u64, divisor: u32) -> u64 {
    // Upstream uses unsigned arithmetic, so the `(ll) + (d) - 1` addition wraps modulo 2^64.
    div_round_down_ull(
        numerator.wrapping_add(u64::from(divisor) - 1),
        divisor,
    )
}

/// Check whether the current state is a good place to stop.
///
/// # Safety
///
/// `dim` must be a valid, non-null pointer to a live `struct dim`, exactly as required by the
/// upstream C ABI. The object must remain valid for the duration of the call.
#[no_mangle]
pub unsafe extern "C" fn dim_on_top(dim: *mut bindings::dim) -> bool {
    // SAFETY: forwarded from the upstream function contract.
    let dim = unsafe { &*dim };

    match dim.tune_state {
        DIM_PARKING_ON_TOP | DIM_PARKING_TIRED => true,
        DIM_GOING_RIGHT => dim.steps_left > 1 && dim.steps_right == 1,
        _ => dim.steps_right > 1 && dim.steps_left == 1,
    }
}

/// Change the profile-altering direction, leaving parking states unchanged.
///
/// # Safety
///
/// `dim` must be a valid, non-null pointer to a live, writable `struct dim`, exactly as required
/// by the upstream C ABI.
#[no_mangle]
pub unsafe extern "C" fn dim_turn(dim: *mut bindings::dim) {
    // SAFETY: forwarded from the upstream function contract.
    let dim = unsafe { &mut *dim };

    match dim.tune_state {
        DIM_PARKING_ON_TOP | DIM_PARKING_TIRED => {}
        DIM_GOING_RIGHT => {
            dim.tune_state = DIM_GOING_LEFT;
            dim.steps_left = 0;
        }
        DIM_GOING_LEFT => {
            dim.tune_state = DIM_GOING_RIGHT;
            dim.steps_right = 0;
        }
        _ => {}
    }
}

/// Enter the on-top parking state and clear movement history.
///
/// # Safety
///
/// `dim` must be a valid, non-null pointer to a live, writable `struct dim`.
#[no_mangle]
pub unsafe extern "C" fn dim_park_on_top(dim: *mut bindings::dim) {
    // SAFETY: forwarded from the upstream function contract.
    let dim = unsafe { &mut *dim };

    dim.steps_right = 0;
    dim.steps_left = 0;
    dim.tired = 0;
    dim.tune_state = DIM_PARKING_ON_TOP;
}

/// Enter the tired parking state and clear movement history.
///
/// # Safety
///
/// `dim` must be a valid, non-null pointer to a live, writable `struct dim`.
#[no_mangle]
pub unsafe extern "C" fn dim_park_tired(dim: *mut bindings::dim) {
    // SAFETY: forwarded from the upstream function contract.
    let dim = unsafe { &mut *dim };

    dim.steps_right = 0;
    dim.steps_left = 0;
    dim.tune_state = DIM_PARKING_TIRED;
}

/// Calculate rate statistics from two samples.
///
/// # Safety
///
/// `start` and `end` must be valid, non-null pointers to live `struct dim_sample` objects, and
/// `curr_stats` must be a valid, non-null pointer to a writable `struct dim_stats` object,
/// exactly as required by the upstream C ABI.
#[no_mangle]
pub unsafe extern "C" fn dim_calc_stats(
    start: *const bindings::dim_sample,
    end: *const bindings::dim_sample,
    curr_stats: *mut bindings::dim_stats,
) -> bool {
    // SAFETY: forwarded from the upstream function contract.
    let (start, end, curr_stats) = unsafe { (&*start, &*end, &mut *curr_stats) };

    // `ktime_us_delta()` is `(end - start) / 1000` in signed nanoseconds on 64-bit, followed
    // by upstream's implicit conversion to u32. Use wrapping subtraction to avoid a Rust panic
    // for extreme caller-supplied timestamps; ordinary in-contract samples do not overflow.
    let delta_us = (end.time.wrapping_sub(start.time) / NSEC_PER_USEC) as u32;
    let npkts = bit_gap_u32(end.pkt_ctr, start.pkt_ctr);
    let nbytes = bit_gap_u32(end.byte_ctr, start.byte_ctr);
    let ncomps = bit_gap_u32(end.comp_ctr, start.comp_ctr);

    if delta_us == 0 {
        return false;
    }

    curr_stats.ppms = div_round_up_ull(
        u64::from(npkts) * u64::from(bindings::USEC_PER_MSEC),
        delta_us,
    ) as i32;
    curr_stats.bpms = div_round_up_ull(
        u64::from(nbytes) * u64::from(bindings::USEC_PER_MSEC),
        delta_us,
    ) as i32;
    // Unlike the three rate values above, upstream uses `DIV_ROUND_UP` rather than
    // `DIV_ROUND_UP_ULL` here. `USEC_PER_MSEC` is a C long. On LP64 the round-up addition is
    // 64-bit signed arithmetic because long represents every u32 value; on 32-bit targets the
    // usual C conversions use unsigned long and the addition wraps modulo 2^32.
    #[cfg(CONFIG_64BIT)]
    {
        let epms_numerator = i64::from(DIM_NEVENTS) * i64::from(bindings::USEC_PER_MSEC);
        let epms_divisor = i64::from(delta_us);
        curr_stats.epms = ((epms_numerator + epms_divisor - 1) / epms_divisor) as i32;
    }
    #[cfg(not(CONFIG_64BIT))]
    {
        let epms_numerator = DIM_NEVENTS.wrapping_mul(bindings::USEC_PER_MSEC);
        curr_stats.epms = (epms_numerator.wrapping_add(delta_us.wrapping_sub(1)) / delta_us) as i32;
    }
    curr_stats.cpms = div_round_up_ull(
        u64::from(ncomps) * u64::from(bindings::USEC_PER_MSEC),
        delta_us,
    ) as i32;
    if curr_stats.epms != 0 {
        // Upstream performs `cpms * 100` in signed C `int`, then `DIV_ROUND_DOWN_ULL`
        // converts that signed product to unsigned long long before division. Wrapping
        // multiplication avoids a Rust panic where upstream signed overflow would be undefined;
        // the sign-extension and final truncation follow the C conversion/narrowing behavior.
        let numerator = (curr_stats.cpms.wrapping_mul(100) as i64) as u64;
        curr_stats.cpe_ratio = div_round_down_ull(numerator, curr_stats.epms as u32) as i32;
    } else {
        curr_stats.cpe_ratio = 0;
    }

    true
}

kernel::export_c_symbol!(dim_on_top);
kernel::export_c_symbol!(dim_turn);
kernel::export_c_symbol!(dim_park_on_top);
kernel::export_c_symbol!(dim_park_tired);
kernel::export_c_symbol!(dim_calc_stats);

struct DimModule;

impl kernel::Module for DimModule {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(Self)
    }
}

module! {
    type: DimModule,
    name: "dimlib",
    description: "Dynamic Interrupt Moderation (DIM) library",
    license: "Dual BSD/GPL",
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(dim_rust)]
mod tests {
    use super::*;

    unsafe fn zeroed_dim() -> bindings::dim {
        // SAFETY: `struct dim` is a C POD type in this use; all-zero bits are valid for the
        // fields manipulated by these tests. The embedded work structure is not initialized
        // or used here, exactly as in upstream consumers that only test the state helpers.
        unsafe { core::mem::zeroed() }
    }

    fn sample(
        time: i64,
        pkt_ctr: u32,
        byte_ctr: u32,
        event_ctr: u16,
        comp_ctr: u32,
    ) -> bindings::dim_sample {
        bindings::dim_sample {
            time,
            pkt_ctr,
            byte_ctr,
            event_ctr,
            comp_ctr,
        }
    }

    #[test]
    fn state_machine_transitions_match_upstream() {
        let mut dim = unsafe { zeroed_dim() };
        let p = core::ptr::addr_of_mut!(dim);

        dim.tune_state = DIM_PARKING_ON_TOP;
        assert!(unsafe { dim_on_top(p) });
        dim.tune_state = DIM_PARKING_TIRED;
        assert!(unsafe { dim_on_top(p) });

        dim.tune_state = DIM_GOING_RIGHT;
        dim.steps_left = 2;
        dim.steps_right = 1;
        assert!(unsafe { dim_on_top(p) });
        dim.steps_right = 2;
        assert!(!unsafe { dim_on_top(p) });
        unsafe { dim_turn(p) };
        assert_eq!(dim.tune_state, DIM_GOING_LEFT);
        assert_eq!(dim.steps_left, 0);

        dim.steps_right = 2;
        dim.steps_left = 1;
        assert!(unsafe { dim_on_top(p) });
        dim.steps_left = 2;
        assert!(!unsafe { dim_on_top(p) });
        unsafe { dim_turn(p) };
        assert_eq!(dim.tune_state, DIM_GOING_RIGHT);
        assert_eq!(dim.steps_right, 0);

        dim.steps_right = 9;
        dim.steps_left = 8;
        dim.tired = 7;
        unsafe { dim_park_on_top(p) };
        assert_eq!(dim.tune_state, DIM_PARKING_ON_TOP);
        assert_eq!((dim.steps_right, dim.steps_left, dim.tired), (0, 0, 0));

        dim.steps_right = 9;
        dim.steps_left = 8;
        dim.tired = 7;
        unsafe { dim_park_tired(p) };
        assert_eq!(dim.tune_state, DIM_PARKING_TIRED);
        assert_eq!((dim.steps_right, dim.steps_left, dim.tired), (0, 0, 7));
    }

    #[test]
    fn calc_stats_matches_upstream_vectors_and_counter_wrap() {
        let base = 1_000_000_000_000i64;
        let cases = [
            // delta_us, end packets, end bytes, end comps, ppms, bpms, cpms, epms
            (1000u32, 640u32, 640u32 * 1500, 64u32, 640i32, 960000i32, 64i32, 64i32),
            (3000, 10, 10, 1, 4, 4, 1, 22),
            (10000, 20000, 30000000, 64, 2000, 3000000, 7, 7),
            (16000, 2900, 4300000, 64, 182, 268750, 4, 4),
            (40000, 3300, 5000000, 64, 83, 125000, 2, 2),
            (2000000, 5000000, 5000000, 5000000, 2500, 2500, 2500, 1),
        ];

        for (delta_us, end_pkts, end_bytes, end_comps, ppms, bpms, cpms, epms) in cases {
            let start = sample(base, 0, 0, 0, 0);
            let end = sample(
                base + i64::from(delta_us) * NSEC_PER_USEC,
                end_pkts,
                end_bytes,
                DIM_NEVENTS as u16,
                end_comps,
            );
            let mut stats = bindings::dim_stats {
                ppms: 0,
                bpms: 0,
                epms: 0,
                cpms: 0,
                cpe_ratio: 0,
            };
            assert!(unsafe {
                dim_calc_stats(&start, &end, core::ptr::addr_of_mut!(stats))
            });
            assert_eq!(stats.ppms, ppms);
            assert_eq!(stats.bpms, bpms);
            assert_eq!(stats.cpms, cpms);
            assert_eq!(stats.epms, epms);
        }

        let start = sample(base, 0xffffff00, 0xfffff000, 0, 0xfffffff0);
        let end = sample(
            base + 1000 * NSEC_PER_USEC,
            0x100,
            0x1000,
            DIM_NEVENTS as u16,
            0x10,
        );
        let mut stats = bindings::dim_stats {
            ppms: 0,
            bpms: 0,
            epms: 0,
            cpms: 0,
            cpe_ratio: 0,
        };
        assert!(unsafe { dim_calc_stats(&start, &end, core::ptr::addr_of_mut!(stats)) });
        assert_eq!((stats.ppms, stats.bpms, stats.cpms), (0x200, 0x2000, 0x20));

        // `DIV_ROUND_UP` uses C long arithmetic for the event rate on LP64. This large
        // microsecond delta distinguishes that from a 32-bit wrapping numerator: the exact
        // upstream result is one event per millisecond, not zero.
        let large_delta_us = u32::MAX - 1000;
        let start = sample(base, 0, 0, 0, 0);
        let end = sample(
            base + i64::from(large_delta_us) * NSEC_PER_USEC,
            0,
            0,
            DIM_NEVENTS as u16,
            0,
        );
        let mut stats = bindings::dim_stats {
            ppms: 0,
            bpms: 0,
            epms: 0,
            cpms: 0,
            cpe_ratio: 0,
        };
        assert!(unsafe { dim_calc_stats(&start, &end, core::ptr::addr_of_mut!(stats)) });
        #[cfg(CONFIG_64BIT)]
        let expected_epms = 1;
        #[cfg(not(CONFIG_64BIT))]
        let expected_epms = 0;
        assert_eq!(stats.epms, expected_epms);

        // A one-microsecond sample with a fully wrapped completion counter truncates the
        // upstream 64-bit quotient to the signed int value -1000. The completions-per-event
        // ratio first forms -100000 in signed int, then converts it to unsigned long long for
        // DIV_ROUND_DOWN_ULL and finally narrows the quotient back to signed int.
        let start = sample(base, 0, 0, 0, 1);
        let end = sample(
            base + NSEC_PER_USEC,
            0,
            0,
            DIM_NEVENTS as u16,
            0,
        );
        let mut stats = bindings::dim_stats {
            ppms: 0,
            bpms: 0,
            epms: 0,
            cpms: 0,
            cpe_ratio: 0,
        };
        assert!(unsafe { dim_calc_stats(&start, &end, core::ptr::addr_of_mut!(stats)) });
        assert_eq!(stats.cpms, -1000);
        assert_eq!(stats.epms, 64000);
        assert_eq!(stats.cpe_ratio, -584115554);
    }

    #[test]
    fn calc_stats_rejects_zero_time_delta_without_touching_output() {
        let sample = sample(123456789, 100, 1000, 10, 10);
        let mut stats = bindings::dim_stats {
            ppms: 11,
            bpms: 22,
            epms: 33,
            cpms: 44,
            cpe_ratio: 55,
        };
        assert!(!unsafe {
            dim_calc_stats(&sample, &sample, core::ptr::addr_of_mut!(stats))
        });
        assert_eq!(
            (
                stats.ppms,
                stats.bpms,
                stats.epms,
                stats.cpms,
                stats.cpe_ratio
            ),
            (11, 22, 33, 44, 55)
        );
    }
}
