// SPDX-License-Identifier: GPL-2.0

//! Rust implementation of Kathleen Nichols' windowed min/max tracker.
//!
//! The upstream ABI exposes the caller-owned `struct minmax` storage directly. Unsafe code is
//! confined to accessing that raw structure; the algorithm itself preserves the exact unsigned
//! wrapping-time semantics of the C implementation.

use kernel::bindings;
use kernel::prelude::*;

type Minmax = bindings::minmax;
type Sample = bindings::minmax_sample;

#[inline]
fn sample(t: u32, v: u32) -> Sample {
    Sample { t, v }
}

#[inline]
fn reset(m: *mut Minmax, t: u32, meas: u32) -> u32 {
    let val = sample(t, meas);
    // SAFETY: callers pass valid, exclusively writable minmax storage under the upstream API
    // contract. The structure contains only plain integer samples.
    unsafe { (*m).s = [val, val, val] };
    meas
}

unsafe fn subwin_update(m: *mut Minmax, win: u32, val: &Sample) -> u32 {
    // SAFETY: `m` is valid under the exported-function contract. Time subtraction deliberately
    // wraps because the C API uses unsigned `u32` time differences.
    unsafe {
        let dt = val.t.wrapping_sub((*m).s[0].t);

        if dt > win {
            (*m).s[0] = (*m).s[1];
            (*m).s[1] = (*m).s[2];
            (*m).s[2] = *val;
            if val.t.wrapping_sub((*m).s[0].t) > win {
                (*m).s[0] = (*m).s[1];
                (*m).s[1] = (*m).s[2];
                (*m).s[2] = *val;
            }
        } else if (*m).s[1].t == (*m).s[0].t && dt > win / 4 {
            (*m).s[2] = *val;
            (*m).s[1] = *val;
        } else if (*m).s[2].t == (*m).s[1].t && dt > win / 2 {
            (*m).s[2] = *val;
        }
        (*m).s[0].v
    }
}

/// Update the running maximum over a time window.
///
/// # Safety
///
/// `m` must point to valid initialized `struct minmax` storage that remains valid for the call.
/// Concurrent mutation is externally synchronized by the caller, as with the C implementation.
#[export]
pub unsafe extern "C" fn minmax_running_max(m: *mut Minmax, win: u32, t: u32, meas: u32) -> u32 {
    let val = sample(t, meas);

    // SAFETY: `m` is valid under the function contract.
    unsafe {
        if val.v >= (*m).s[0].v || val.t.wrapping_sub((*m).s[2].t) > win {
            return reset(m, t, meas);
        }

        if val.v >= (*m).s[1].v {
            (*m).s[2] = val;
            (*m).s[1] = val;
        } else if val.v >= (*m).s[2].v {
            (*m).s[2] = val;
        }

        subwin_update(m, win, &val)
    }
}

/// Update the running minimum over a time window.
///
/// # Safety
///
/// `m` must point to valid initialized `struct minmax` storage that remains valid for the call.
/// Concurrent mutation is externally synchronized by the caller, as with the C implementation.
#[export]
pub unsafe extern "C" fn minmax_running_min(m: *mut Minmax, win: u32, t: u32, meas: u32) -> u32 {
    let val = sample(t, meas);

    // SAFETY: `m` is valid under the function contract.
    unsafe {
        if val.v <= (*m).s[0].v || val.t.wrapping_sub((*m).s[2].t) > win {
            return reset(m, t, meas);
        }

        if val.v <= (*m).s[1].v {
            (*m).s[2] = val;
            (*m).s[1] = val;
        } else if val.v <= (*m).s[2].v {
            (*m).s[2] = val;
        }

        subwin_update(m, win, &val)
    }
}

kernel::export_c_symbol!(minmax_running_max);
kernel::export_c_symbol!(minmax_running_min);

struct WinMinmaxModule;

impl kernel::Module for WinMinmaxModule {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(Self)
    }
}

module! {
    type: WinMinmaxModule,
    name: "win_minmax",
    authors: ["Kathleen Nichols", "Van Jacobson", "Linux Rust migration contributors"],
    description: "Windowed minimum and maximum tracker implemented in Rust",
    license: "GPL",
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(win_minmax_rust)]
mod tests {
    use super::*;

    fn zero_state() -> Minmax {
        Minmax {
            s: [sample(0, 0), sample(0, 0), sample(0, 0)],
        }
    }

    #[test]
    fn running_max_matches_upstream_algorithm_vectors() {
        let mut m = zero_state();
        let mp = core::ptr::addr_of_mut!(m);
        let samples = [
            (0u32, 903u32),
            (17, 262),
            (34, 146),
            (51, 901),
            (68, 598),
            (85, 771),
            (102, 393),
            (119, 93),
            (136, 381),
            (153, 275),
            (170, 330),
            (187, 866),
        ];
        let expected = [
            903u32, 903, 903, 903, 903, 903, 901, 901, 901, 771, 771, 866,
        ];
        for (index, &(t, value)) in samples.iter().enumerate() {
            assert_eq!(
                unsafe { minmax_running_max(mp, 100, t, value) },
                expected[index]
            );
        }
    }

    #[test]
    fn min_and_max_reset_and_age_out() {
        let mut m = zero_state();
        let mp = core::ptr::addr_of_mut!(m);
        assert_eq!(unsafe { minmax_running_max(mp, 100, 0, 10) }, 10);
        assert_eq!(unsafe { minmax_running_max(mp, 100, 20, 7) }, 10);
        assert_eq!(unsafe { minmax_running_max(mp, 100, 200, 5) }, 5);

        let mut m = zero_state();
        let mp = core::ptr::addr_of_mut!(m);
        assert_eq!(unsafe { minmax_running_min(mp, 100, 300, 10) }, 10);
        assert_eq!(unsafe { minmax_running_min(mp, 100, 320, 12) }, 10);
        assert_eq!(unsafe { minmax_running_min(mp, 100, 500, 8) }, 8);
    }
}
