// SPDX-License-Identifier: GPL-2.0-only

//! Rust implementation of Linux's out-of-line rcuref slow paths.
//!
//! The saturation/dead-zone state machine, exact atomic operations, release
//! cmpxchg final transition, acquire ordering after the successful control
//! dependency, warning behavior, ABI, and GPL export metadata of
//! `lib/rcuref.c` are preserved. Primitive-only helpers expose fixed-format
//! `WARN_ONCE` operations and `smp_acquire__after_ctrl_dep()`. There is no C
//! fallback implementation and no C export shim.

use kernel::bindings;
use kernel::ffi::{c_int, c_uint};
use kernel::prelude::*;

#[inline]
fn refcnt_ptr(r: *mut bindings::rcuref_t) -> *mut bindings::atomic_t {
    // SAFETY: callers provide a valid rcuref_t object; `refcnt` is its sole
    // upstream counter field and is layout-visible through bindgen.
    unsafe { core::ptr::addr_of_mut!((*r).refcnt) }
}

/// Slow path of `rcuref_get()` after the unconditional increment produced a
/// negative fast-path result.
///
/// # Safety
///
/// `r` must be a valid live rcuref object protected by the upstream RCU
/// lifetime contract.
#[export]
pub unsafe extern "C" fn rcuref_get_slowpath(r: *mut bindings::rcuref_t) -> bool {
    // SAFETY: caller provides a valid object; exact upstream atomic primitive.
    let cnt = unsafe { bindings::atomic_read(refcnt_ptr(r)) } as u32;

    if cnt >= bindings::RCUREF_RELEASED {
        // SAFETY: exact upstream atomic reset to the middle of the dead zone.
        unsafe { bindings::atomic_set(refcnt_ptr(r), bindings::RCUREF_DEAD as c_int) };
        return false;
    }

    if cnt > bindings::RCUREF_MAXREF {
        // SAFETY: primitive-only exact fixed-format WARN_ONCE helper.
        unsafe { bindings::rcuref_warn_saturated_once() };
        // SAFETY: exact upstream restoration of the saturation-zone midpoint.
        unsafe { bindings::atomic_set(refcnt_ptr(r), bindings::RCUREF_SATURATED as c_int) };
    }
    true
}

/// Slow path of `__rcuref_put()` after the unconditional decrement produced a
/// negative fast-path result.
///
/// # Safety
///
/// `r` must be a valid live rcuref object. The caller must have used the
/// upstream preemption/RCU protocol that prevents a deconstruction grace
/// period during this operation.
#[export]
pub unsafe extern "C" fn rcuref_put_slowpath(
    r: *mut bindings::rcuref_t,
    cnt: c_uint,
) -> bool {
    if cnt == bindings::RCUREF_NOREF {
        let mut old = cnt as c_int;
        // SAFETY: valid atomic object and old-value storage. This is the exact
        // upstream release cmpxchg primitive. Failure without retry preserves
        // the upstream race semantics.
        if !unsafe {
            bindings::atomic_try_cmpxchg_release(
                refcnt_ptr(r),
                &mut old,
                bindings::RCUREF_DEAD as c_int,
            )
        } {
            return false;
        }

        // SAFETY: primitive-only exposure of the upstream acquire operation
        // after the successful control dependency.
        unsafe { bindings::rcuref_smp_acquire_after_ctrl_dep() };
        return true;
    }

    if cnt >= bindings::RCUREF_RELEASED {
        // SAFETY: primitive-only exact fixed-format WARN_ONCE helper.
        unsafe { bindings::rcuref_warn_imbalanced_put_once() };
        // SAFETY: exact upstream restoration of the dead-zone midpoint.
        unsafe { bindings::atomic_set(refcnt_ptr(r), bindings::RCUREF_DEAD as c_int) };
        return false;
    }

    if cnt > bindings::RCUREF_MAXREF {
        // SAFETY: exact upstream restoration of the saturation-zone midpoint.
        unsafe { bindings::atomic_set(refcnt_ptr(r), bindings::RCUREF_SATURATED as c_int) };
    }
    false
}

kernel::export_c_symbol_gpl!(rcuref_get_slowpath);
kernel::export_c_symbol_gpl!(rcuref_put_slowpath);

struct RcurefModule;

impl kernel::Module for RcurefModule {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(Self)
    }
}

module! {
    type: RcurefModule,
    name: "rcuref",
    authors: ["Linux kernel contributors", "Linux Rust migration contributors"],
    description: "RCU reference-count slow paths implemented in Rust",
    license: "GPL",
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(rcuref_rust)]
mod tests {
    use super::*;
    use core::mem::MaybeUninit;

    unsafe fn set_raw(r: *mut bindings::rcuref_t, value: u32) {
        // SAFETY: caller provides valid storage; exact atomic primitive.
        unsafe { bindings::atomic_set(refcnt_ptr(r), value as c_int) };
    }

    unsafe fn raw(r: *mut bindings::rcuref_t) -> u32 {
        // SAFETY: caller provides valid object; exact atomic primitive.
        unsafe { bindings::atomic_read(refcnt_ptr(r)) as u32 }
    }

    #[test]
    fn get_slowpath_dead_zone_fails_and_restores_dead_midpoint() {
        let mut r = MaybeUninit::<bindings::rcuref_t>::uninit();
        unsafe {
            set_raw(r.as_mut_ptr(), bindings::RCUREF_DEAD + 1);
            assert!(!rcuref_get_slowpath(r.as_mut_ptr()));
            assert_eq!(raw(r.as_mut_ptr()), bindings::RCUREF_DEAD);
        }
    }

    #[test]
    fn put_slowpath_final_reference_transitions_to_dead() {
        let mut r = MaybeUninit::<bindings::rcuref_t>::uninit();
        unsafe {
            set_raw(r.as_mut_ptr(), bindings::RCUREF_NOREF);
            assert!(rcuref_put_slowpath(r.as_mut_ptr(), bindings::RCUREF_NOREF));
            assert_eq!(raw(r.as_mut_ptr()), bindings::RCUREF_DEAD);
        }
    }

    #[test]
    fn put_slowpath_raced_final_transition_does_not_deconstruct() {
        let mut r = MaybeUninit::<bindings::rcuref_t>::uninit();
        unsafe {
            // A concurrent get lifted NOREF back to ONEREF before the cmpxchg.
            set_raw(r.as_mut_ptr(), bindings::RCUREF_ONEREF);
            assert!(!rcuref_put_slowpath(r.as_mut_ptr(), bindings::RCUREF_NOREF));
            assert_eq!(raw(r.as_mut_ptr()), bindings::RCUREF_ONEREF);
        }
    }

    #[test]
    fn put_slowpath_saturation_zone_restores_saturation_midpoint() {
        let mut r = MaybeUninit::<bindings::rcuref_t>::uninit();
        unsafe {
            let saturated_edge = bindings::RCUREF_MAXREF + 1;
            set_raw(r.as_mut_ptr(), saturated_edge);
            assert!(!rcuref_put_slowpath(r.as_mut_ptr(), saturated_edge));
            assert_eq!(raw(r.as_mut_ptr()), bindings::RCUREF_SATURATED);
        }
    }
}
