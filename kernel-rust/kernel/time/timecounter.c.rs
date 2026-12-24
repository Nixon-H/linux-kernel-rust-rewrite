// SPDX-License-Identifier: GPL-2.0+
//! Rust migration of kernel/time/timecounter.c — the timecounter/cyclecounter
//! nanosecond scaling machinery. Exact transcription: the mult/shift scaling
//! with fractional-nanosecond accumulation is arithmetic-precision content
//! where any deviation corrupts timekeeping in consumers.
//!
//! Upstream exports: timecounter_init, timecounter_read (both GPL).

#![allow(missing_docs)]

use kernel::bindings;
#[allow(unused_imports)]
use kernel::prelude::kunit_tests;

type Cyclecounter = bindings::cyclecounter;
type Timecounter = bindings::timecounter;

/// `cyclecounter_cyc2ns` — exact transcription of the header inline the
/// upstream implementation compiles against: scale by mult, accumulate the
/// fractional remainder into *frac, return the shifted whole nanoseconds.
///
/// C inline semantics: the multiplication `ns * cc->mult` is wrapping u64
/// arithmetic (C unsigned overflow); the frac writeback precedes the shift.
#[inline]
unsafe fn cyclecounter_cyc2ns(cc: *const Cyclecounter, cycles: u64, mask: u64, frac: *mut u64) -> u64 {
    unsafe {
        let mut ns: u64 = cycles;
        ns = ns.wrapping_mul((*cc).mult as u64).wrapping_add(*frac);
        *frac = ns & mask;
        ns >> (*cc).shift
    }
}

/// `timecounter_init` — upstream exact. Note the mask derives from cc->shift
/// (not cc->mask): `(1ULL << cc->shift) - 1`.
#[no_mangle]
pub unsafe extern "C" fn timecounter_init(
    tc: *mut Timecounter,
    cc: *mut Cyclecounter,
    start_tstamp: u64,
) {
    unsafe {
        (*tc).cc = cc;
        (*tc).cycle_last = ((*cc).read.expect("cc->read must be present"))(cc);
        (*tc).nsec = start_tstamp;
        (*tc).mask = (1u64 << (*cc).shift).wrapping_sub(1);
        (*tc).frac = 0;
    }
}

/// `timecounter_read_delta` — upstream static exact: masked two's-complement
/// delta since the previous call, scaled to nanoseconds, cursor advanced.
unsafe fn timecounter_read_delta(tc: *mut Timecounter) -> u64 {
    unsafe {
        let cycle_now: u64 = ((*(*tc).cc).read.expect("cc->read must be present"))((*tc).cc);
        let cycle_delta: u64 = cycle_now.wrapping_sub((*tc).cycle_last) & (*(*tc).cc).mask;
        let ns_offset: u64 = cyclecounter_cyc2ns((*tc).cc, cycle_delta, (*tc).mask, core::ptr::addr_of_mut!((*tc).frac));
        (*tc).cycle_last = cycle_now;
        ns_offset
    }
}

/// `timecounter_read` — upstream exact.
#[no_mangle]
pub unsafe extern "C" fn timecounter_read(tc: *mut Timecounter) -> u64 {
    unsafe {
        let mut nsec: u64 = timecounter_read_delta(tc);
        nsec = nsec.wrapping_add((*tc).nsec);
        (*tc).nsec = nsec;
        nsec
    }
}

kernel::export_c_symbol_gpl!(timecounter_init);
kernel::export_c_symbol_gpl!(timecounter_read);

// ---------- supplementary KUnit validation ----------
//
// Upstream has no timecounter test suite and the validation-config kernel
// links no active consumers — boot regression alone cannot validate this
// arithmetic-precision content. This embedded validation exercises the exact
// mult/shift scaling semantics with fractional-nanosecond accumulation and
// counter wraparound against hand-verified model vectors (computed against
// the documented model in evidence/timecounter/). Additive validation: no
// upstream validation content is reduced because none exists.

#[cfg(CONFIG_KUNIT = "y")]
mod validation {
    use super::{timecounter_init, timecounter_read};
    use kernel::bindings;

    // scripted counter sequence: init at 250, then 252, 254, wrap to 5, then 7
    static mut SCRIPT: [u64; 5] = [250, 252, 254, 5, 7];
    static mut CURSOR: usize = 0;

    unsafe extern "C" fn synthetic_read(_cc: *mut bindings::cyclecounter) -> u64 {
        unsafe {
            let i = core::ptr::read_volatile(core::ptr::addr_of!(CURSOR));
            let v = core::ptr::read_volatile(core::ptr::addr_of!(SCRIPT[i.min(4)]));
            core::ptr::write_volatile(core::ptr::addr_of_mut!(CURSOR), i + 1);
            v
        }
    }

    /// exercise exact init semantics + read progression + wraparound.
    /// vectors hand-verified against the semantic model:
    /// init(250): cycle_last=250 nsec=1000 mask=63 frac=0
    /// ->252: nsec=1003 frac=8 | ->254: nsec=1006 frac=16
    /// ->5 wrap: nsec=1017 frac=12 | ->7: nsec=1020 frac=20
    pub(crate) fn run_validation() {
        unsafe {
            core::ptr::write_volatile(core::ptr::addr_of_mut!(CURSOR), 0);
            let mut cc: bindings::cyclecounter = core::mem::zeroed();
            cc.read = Some(synthetic_read);
            cc.mask = 255; // 8-bit counter
            cc.mult = 100;
            cc.shift = 6;
            let mut tc: bindings::timecounter = core::mem::zeroed();
            timecounter_init(&mut tc, &mut cc, 1000);
            assert_eq!(tc.cycle_last, 250);
            assert_eq!(tc.nsec, 1000);
            assert_eq!(tc.mask, 63);
            assert_eq!(tc.frac, 0);
            assert_eq!(timecounter_read(&mut tc), 1003);
            assert_eq!(tc.frac, 8);
            assert_eq!(timecounter_read(&mut tc), 1006);
            assert_eq!(tc.frac, 16);
            assert_eq!(timecounter_read(&mut tc), 1017);
            assert_eq!(tc.frac, 12);
            assert_eq!(timecounter_read(&mut tc), 1020);
            assert_eq!(tc.frac, 20);
        }
    }
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(timecounter)]
mod tests {
    use super::validation::run_validation;

    #[test]
    fn timecounter_scaling_exact() {
        run_validation();
    }
}
