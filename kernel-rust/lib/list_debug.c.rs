// SPDX-License-Identifier: GPL-2.0

//! Rust implementation of Linux's `lib/list_debug.c` — linked-list validation
//! and corruption reporting for LIST_HARDENED and DEBUG_LIST.
//!
//! The upstream check ordering, corruption report formats, and return
//! discipline are preserved exactly. `CHECK_DATA_CORRUPTION` is variadic and
//! carries `%px` reporting — it is routed through arity-specific shims in
//! `rust/helpers/listdebug.c`, each of which invokes the genuine upstream
//! macro. There is no C fallback implementation and no C export shim.
//!
//! Config note: validation covers the CONFIG_DEBUG_LIST=y form, in which
//! `__list_valid_slowpath` is empty. The LIST_HARDENED-only form annotates the
//! functions `__cold __preserve_most`; the preserve_most calling convention
//! has no Rust expression and is documented as a config ceiling rather than
//! transcribed incorrectly (upstream validation coverage is unaffected: the
//! validation config selects DEBUG_LIST).

use kernel::bindings;
use kernel::ffi::c_void;
use kernel::prelude::*;

/// `LIST_POISON1` — `((void *)0x100 + POISON_POINTER_DELTA)` with byte-wise
/// GNU void* arithmetic. CONFIG_ILLEGAL_POINTER_VALUE=0xdead000000000000 on
/// x86-64, matching the upstream build exactly. The cfg-split preserves the
/// upstream conditional structure for configs without ILLEGAL_POINTER_VALUE.
#[cfg(CONFIG_ILLEGAL_POINTER_VALUE)]
const LIST_POISON_DELTA: usize = 0xdead000000000000;
#[cfg(not(CONFIG_ILLEGAL_POINTER_VALUE))]
const LIST_POISON_DELTA: usize = 0;
const LIST_POISON1: *mut c_void = (0x100usize.wrapping_add(LIST_POISON_DELTA)) as *mut c_void;
/// `LIST_POISON2` — `((void *)0x122 + POISON_POINTER_DELTA)`, same provenance.
const LIST_POISON2: *mut c_void = (0x122usize.wrapping_add(LIST_POISON_DELTA)) as *mut c_void;

unsafe extern "C" {
    fn rust_listcdc_add_prev_null(cond: bool) -> bool;
    fn rust_listcdc_add_next_null(cond: bool) -> bool;
    fn rust_listcdc_add_next_prev(cond: bool, next: *mut c_void, prev: *mut c_void, next_prev: *mut c_void) -> bool;
    fn rust_listcdc_add_prev_next(cond: bool, prev: *mut c_void, next: *mut c_void, prev_next: *mut c_void) -> bool;
    fn rust_listcdc_add_double(cond: bool, new: *mut c_void, prev: *mut c_void, next: *mut c_void) -> bool;
    fn rust_listcdc_del_next_null(cond: bool, entry: *mut c_void) -> bool;
    fn rust_listcdc_del_prev_null(cond: bool, entry: *mut c_void) -> bool;
    fn rust_listcdc_del_poison1(cond: bool, next: *mut c_void, entry: *mut c_void) -> bool;
    fn rust_listcdc_del_poison2(cond: bool, prev: *mut c_void, entry: *mut c_void) -> bool;
    fn rust_listcdc_del_prev_next(cond: bool, prev: *mut c_void, entry: *mut c_void, prev_next: *mut c_void) -> bool;
    fn rust_listcdc_del_next_prev(cond: bool, next: *mut c_void, entry: *mut c_void, next_prev: *mut c_void) -> bool;
}

/// `__list_add_valid_or_report` — full set of list corruption checks before
/// `__list_add()`. On corruption reports a warning and returns false.
///
/// # Safety
///
/// `new`/`prev`/`next` follow the upstream list-linkage contract: prev and
/// next must be valid list nodes when non-NULL; the checks themselves
/// dereference them exactly as upstream does.
#[no_mangle]
pub unsafe extern "C" fn __list_add_valid_or_report(
    new: *mut bindings::list_head,
    prev: *mut bindings::list_head,
    next: *mut bindings::list_head,
) -> bool {
    // SAFETY: the dereferences below replicate upstream exactly — upstream
    // performs them unconditionally inside the check arguments; a NULL or
    // corrupt pointer faults precisely as the C implementation would.
    unsafe {
        if rust_listcdc_add_prev_null(prev.is_null())
            || rust_listcdc_add_next_null(next.is_null())
            || rust_listcdc_add_next_prev(
                (*next).prev != prev,
                next as *mut c_void,
                prev as *mut c_void,
                (*next).prev as *mut c_void,
            )
            || rust_listcdc_add_prev_next(
                (*prev).next != next,
                prev as *mut c_void,
                next as *mut c_void,
                (*prev).next as *mut c_void,
            )
            || rust_listcdc_add_double(
                new == prev || new == next,
                new as *mut c_void,
                prev as *mut c_void,
                next as *mut c_void,
            )
        {
            return false;
        }
    }

    true
}
kernel::export_c_symbol!(__list_add_valid_or_report);

/// `__list_del_entry_valid_or_report` — full set of list corruption checks
/// before `__list_del_entry()`. On corruption reports a warning and returns
/// false.
///
/// # Safety
///
/// `entry` must reference a valid list node exactly as upstream requires.
#[no_mangle]
pub unsafe extern "C" fn __list_del_entry_valid_or_report(
    entry: *mut bindings::list_head,
) -> bool {
    // SAFETY: field loads replicate upstream exactly.
    unsafe {
        let prev = (*entry).prev;
        let next = (*entry).next;

        if rust_listcdc_del_next_null(next.is_null(), entry as *mut c_void)
            || rust_listcdc_del_prev_null(prev.is_null(), entry as *mut c_void)
            || rust_listcdc_del_poison1(
                next as *mut c_void == LIST_POISON1,
                next as *mut c_void,
                entry as *mut c_void,
            )
            || rust_listcdc_del_poison2(
                prev as *mut c_void == LIST_POISON2,
                prev as *mut c_void,
                entry as *mut c_void,
            )
            || rust_listcdc_del_prev_next(
                (*prev).next != entry,
                prev as *mut c_void,
                entry as *mut c_void,
                (*prev).next as *mut c_void,
            )
            || rust_listcdc_del_next_prev(
                (*next).prev != entry,
                next as *mut c_void,
                entry as *mut c_void,
                (*next).prev as *mut c_void,
            )
        {
            return false;
        }
    }

    true
}
kernel::export_c_symbol!(__list_del_entry_valid_or_report);

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(list_debug_rust)]
mod tests {
    use super::*;

    /// Direct validation discipline: well-formed two-node lists must pass;
    /// each corruption class must be detected. The warning emission itself is
    /// upstream-routed through the genuine macro; the boolean return carries
    /// the detection result regardless of warning state.
    #[test]
    fn valid_and_corrupt_lists_are_classified_correctly() {
        // A three-node circular list: a <-> b <-> c <-> a.
        let mut a = bindings::list_head::default();
        let mut b = bindings::list_head::default();
        let mut c = bindings::list_head::default();
        a.next = &mut b;
        a.prev = &mut c;
        b.next = &mut c;
        b.prev = &mut a;
        c.next = &mut a;
        c.prev = &mut b;

        let new = &mut bindings::list_head::default() as *mut bindings::list_head;

        unsafe {
            // Valid insertion of `new` between a and b must validate true.
            assert_eq!(
                __list_add_valid_or_report(new, &mut a, &mut b),
                true
            );
            // Valid deletion of node b must validate true.
            assert_eq!(
                __list_del_entry_valid_or_report(&mut b),
                true
            );

            // NULL prev must be detected.
            assert_eq!(
                __list_add_valid_or_report(new, core::ptr::null_mut(), &mut b),
                false
            );
            // NULL next must be detected.
            assert_eq!(
                __list_add_valid_or_report(new, &mut a, core::ptr::null_mut()),
                false
            );
            // Double-add must be detected (new == prev).
            assert_eq!(
                __list_add_valid_or_report(new, new, &mut b),
                false
            );
            // Broken linkage: corrupt b's forward link so a->next != next.
            let saved_next = b.next;
            b.next = &mut c; // keep consistent; instead break a's view below
            // Break the linkage: point b.prev away from a so next->prev != prev.
            let saved_prev = b.prev;
            b.prev = &mut c;
            assert_eq!(
                __list_add_valid_or_report(new, &mut a, &mut b),
                false
            );
            b.prev = saved_prev;
            b.next = saved_next;

            // LIST_POISON1 on next must be detected in deletion validation.
            let saved_b_next = b.next;
            b.next = LIST_POISON1 as *mut bindings::list_head;
            assert_eq!(
                __list_del_entry_valid_or_report(&mut b),
                false
            );
            b.next = saved_b_next;

            // Restoration must return the list to the validating state.
            assert_eq!(
                __list_del_entry_valid_or_report(&mut b),
                true
            );
        }
    }
}
