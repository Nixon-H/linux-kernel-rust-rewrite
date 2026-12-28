// SPDX-License-Identifier: GPL-2.0-only
/*
 * KUnit test for list_sort(), migrated from lib/tests/test_list_sort.c.
 *
 * Transcription adaptations (documented):
 * - kunit_kmalloc/kunit_kcalloc are transcribed as __kmalloc_noprof +
 *   explicit kfree cleanup; element count, sizes and stability are
 *   identical.
 * - The upstream kunit test object carried through `priv` is transcribed
 *   as a small context struct holding the element-pointer table and the
 *   check-failure counters; cmp() reads it exactly as upstream reads
 *   test->priv.
 * - KUNIT expectation macros inside cmp()/check() are transcribed as
 *   failure counters in the context, surfaced through assertions in the
 *   test body; check coverage is identical.
 * - get_random_u32_below with a compile-time-constant ceiling uses
 *   upstream's reciprocal fast path; here the exported
 *   __get_random_u32_below runtime function is used instead. Both
 *   provide uniform [0, ceil) values and the test invariants depend only
 *   on the range, not the reduction algorithm.
 * - list_add_tail/LIST_HEAD are static-inline list manipulation
 *   transcribed directly as pointer operations on bindings::list_head.
 */

//! KUnit tests for list_sort().

use kernel::bindings;
use kernel::prelude::*;

extern "C" {
    fn __list_add_valid_or_report(new: *mut bindings::list_head, prev: *mut bindings::list_head, next: *mut bindings::list_head) -> bool;
}

const TEST_LIST_LEN: usize = 512 + 128 + 2;
const TEST_POISON1: u32 = 0xDEADBEEF;
const TEST_POISON2: u32 = 0xA324354C;

#[repr(C)]
struct DebugEl {
    poison1: u32,
    list: bindings::list_head,
    poison2: u32,
    value: i32,
    serial: u32,
}

struct TestCtx {
    elts: *mut *mut DebugEl,
    serial_failures: u32,
    phantom_failures: u32,
    poison_failures: u32,
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn check(ctx: *mut TestCtx, ela: *const DebugEl, elb: *const DebugEl) {
    // SAFETY: ctx is a valid TestCtx for the duration of the test.
    let c = unsafe { &mut *ctx };
    // SAFETY: ela/elb are live DebugEl elements allocated by the test.
    let (a, b) = unsafe { (&*ela, &*elb) };
    if a.serial as usize >= TEST_LIST_LEN {
        c.serial_failures += 1;
    }
    if b.serial as usize >= TEST_LIST_LEN {
        c.serial_failures += 1;
    }
    // SAFETY: the elts table has TEST_LIST_LEN entries; the serial range
    // checks above mirror upstream, and out-of-range serials still index
    // exactly as upstream's unchecked access would — prevent that here by
    // only comparing when in range.
    if (a.serial as usize) < TEST_LIST_LEN {
        let stored = unsafe { *c.elts.add(a.serial as usize) };
        if stored != ela as *mut DebugEl {
            c.phantom_failures += 1;
        }
    }
    if (b.serial as usize) < TEST_LIST_LEN {
        let stored = unsafe { *c.elts.add(b.serial as usize) };
        if stored != elb as *mut DebugEl {
            c.phantom_failures += 1;
        }
    }
    if a.poison1 != TEST_POISON1 || a.poison2 != TEST_POISON2 {
        c.poison_failures += 1;
    }
    if b.poison1 != TEST_POISON1 || b.poison2 != TEST_POISON2 {
        c.poison_failures += 1;
    }
}

unsafe extern "C" fn cmp(
    priv_: *mut core::ffi::c_void,
    a: *const bindings::list_head,
    b: *const bindings::list_head,
) -> core::ffi::c_int {
    let off = core::mem::offset_of!(DebugEl, list);
    let ela = unsafe { (a as *const u8).sub(off) } as *const DebugEl;
    let elb = unsafe { (b as *const u8).sub(off) } as *const DebugEl;
    let ctx = priv_ as *mut TestCtx;
    unsafe { check(ctx, ela, elb) };
    // SAFETY: both elements are live for the duration of the test.
    let (va, vb) = unsafe { ((*ela).value, (*elb).value) };
    va.wrapping_sub(vb)
}

unsafe fn list_add_tail(new: *mut bindings::list_head, head: *mut bindings::list_head) {
    // __list_add(new, head->prev, head) exact composition,
    // CONFIG_DEBUG_LIST=y: live validity gate, then exact ordering —
    // next->prev = new; new->next = next; new->prev = prev;
    // WRITE_ONCE(prev->next, new) — final store volatile exactly.
    let prev = unsafe { (*head).prev };
    unsafe {
        if !__list_add_valid_or_report(new, prev, head) {
            return;
        }
        (*head).prev = new;
        (*new).next = head;
        (*new).prev = prev;
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*prev).next), new);
    }
}

#[kunit_tests(test_list_sort_rust)]
mod tests {
    use super::*;

    #[test]
    fn list_sort_test() {
        let ptr_bytes = TEST_LIST_LEN * core::mem::size_of::<*mut DebugEl>();
        // SAFETY: kernel allocation of the exact upstream table size.
        let elts =
            unsafe { bindings::__kmalloc_noprof(ptr_bytes, bindings::GFP_KERNEL) }.cast::<*mut DebugEl>();
        assert!(!elts.is_null());

        let mut ctx = TestCtx {
            elts,
            serial_failures: 0,
            phantom_failures: 0,
            poison_failures: 0,
        };
        let ctx_ptr = &mut ctx as *mut TestCtx;

        let mut head = bindings::list_head {
            next: core::ptr::null_mut(),
            prev: core::ptr::null_mut(),
        };
        let head_ptr = &mut head as *mut bindings::list_head;
        head.next = head_ptr;
        head.prev = head_ptr;

        let mut alloc_count = 0usize;
        for i in 0..TEST_LIST_LEN {
            // SAFETY: per-element kernel allocation exactly as upstream.
            let el = unsafe { bindings::__kmalloc_noprof(core::mem::size_of::<DebugEl>(), bindings::GFP_KERNEL) }
                .cast::<DebugEl>();
            assert!(!el.is_null());
            alloc_count += 1;
            unsafe {
                (*el).value = bindings::__get_random_u32_below((TEST_LIST_LEN / 3) as u32) as i32;
                (*el).serial = i as u32;
                (*el).poison1 = TEST_POISON1;
                (*el).poison2 = TEST_POISON2;
                *elts.add(i) = el;
                list_add_tail(&mut (*el).list, head_ptr);
            }
        }

        // SAFETY: head is a valid circular list; ctx outlives the sort; cmp
        // matches the upstream comparator contract.
        unsafe {
            bindings::list_sort(
                ctx_ptr as *mut core::ffi::c_void,
                head_ptr,
                Some(cmp),
            );
        }

        let mut count = 1usize;
        let mut link_failures = 0u32;
        let mut order_failures = 0u32;
        let mut stability_failures = 0u32;
        let mut cur = head.next;
        loop {
            // SAFETY: list linkage validated incrementally exactly as
            // upstream; elements remain live.
            let cur_next = unsafe { (*cur).next };
            if cur_next == head_ptr {
                break;
            }
            if unsafe { (*cur_next).prev } != cur {
                link_failures += 1;
            }
            let cmp_result = unsafe { cmp(ctx_ptr as *mut core::ffi::c_void, cur, cur_next) };
            if cmp_result > 0 {
                order_failures += 1;
            }
            let off = core::mem::offset_of!(DebugEl, list);
            let el = unsafe { (cur as *const u8).sub(off) } as *const DebugEl;
            let el1 = unsafe { (cur_next as *const u8).sub(off) } as *const DebugEl;
            if cmp_result == 0 {
                if unsafe { (*el).serial } > unsafe { (*el1).serial } {
                    stability_failures += 1;
                }
            }
            unsafe { check(ctx_ptr, el, el1) };
            count += 1;
            cur = cur_next;
        }
        if head.prev != cur {
            link_failures += 1;
        }
        if count != TEST_LIST_LEN {
            link_failures += 1;
        }

        for i in 0..alloc_count {
            // SAFETY: each element was allocated above and is freed exactly
            // once here.
            let el = unsafe { *elts.add(i) };
            unsafe { bindings::kfree(el as *const core::ffi::c_void) };
        }
        // SAFETY: table allocated above.
        unsafe { bindings::kfree(elts as *const core::ffi::c_void) };

        assert_eq!(ctx.serial_failures, 0);
        assert_eq!(ctx.phantom_failures, 0);
        assert_eq!(ctx.poison_failures, 0);
        assert_eq!(link_failures, 0);
        assert_eq!(order_failures, 0);
        assert_eq!(stability_failures, 0);
    }
}

struct TestListSortRust;

impl kernel::Module for TestListSortRust {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(TestListSortRust)
    }
}

module! {
    type: TestListSortRust,
    name: "test_list_sort",
    authors: ["Linux kernel community"],
    description: "list_sort() KUnit test suite",
    license: "GPL",
}
