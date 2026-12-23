// SPDX-License-Identifier: GPL-2.0-only
/*
 * Test cases for the min max heap, migrated from
 * lib/tests/min_heap_kunit.c.
 *
 * Transcription adaptations (documented):
 * - Upstream invokes the type-generic min_heap_*_inline macros, which
 *   expand to the static-always-inline __min_heap_*_inline core with
 *   elem_size = sizeof(int) and a container_of cast to min_heap_char.
 *   This transcription calls the exported __min_heap_* entry points
 *   directly with explicit elem_size=4; upstream defines those exports
 *   as wrappers over the identical inline core, so the validated code
 *   path is the same heap machinery. The migrated implementation in
 *   lib/min_heap.c.rs is what is exercised.
 * - KUNIT_CASE_PARAM min/max parameterization transcribed as an inner
 *   loop over both variants per test body; validation coverage
 *   identical (4 tests x 2 modes).
 * - Per-element KUNIT_EXPECT comparisons transcribed as failure
 *   counters asserted at test end (established batch convention).
 * - C int literals 0x80000000/0x7FFFFFFF transcribed as i32::MIN/
 *   i32::MAX (identical two's-complement bit patterns); note upstream
 *   heapify/del tests use the distinct positive values 0x8000000 and
 *   0x7FFFFFF -- per-test fidelity preserved exactly.
 * - int values[13] uninitialized upstream in push/pop_push tests;
 *   transcribed zero-initialized. No upstream read observes the
 *   pre-push state (nr starts at 0), so behaviour is identical.
 */

//! KUnit tests for the min max heap.

use kernel::bindings;
use kernel::ffi;
use kernel::prelude::*;

const ELEM_SIZE: usize = 4; // sizeof(int)
const N: usize = 13;

/// Layout-compatible transcription of DEFINE_MIN_HEAP(int, min_heap_test):
/// { size_t nr; size_t size; int *data; int preallocated[0]; }.
#[repr(C)]
struct MinHeapTest {
    nr: usize,
    size: usize,
    data: *mut i32,
    preallocated: [i32; 0],
}

unsafe extern "C" fn less_than(lhs: *const ffi::c_void, rhs: *const ffi::c_void, _args: *mut ffi::c_void) -> bool {
    unsafe { *(lhs as *const i32) < *(rhs as *const i32) }
}

unsafe extern "C" fn greater_than(lhs: *const ffi::c_void, rhs: *const ffi::c_void, _args: *mut ffi::c_void) -> bool {
    unsafe { *(lhs as *const i32) > *(rhs as *const i32) }
}

fn make_funcs(min_heap: bool) -> bindings::min_heap_callbacks {
    bindings::min_heap_callbacks {
        less: Some(if min_heap { less_than } else { greater_than }),
        swp: None,
    }
}

#[inline]
fn as_heap_char(heap: *mut MinHeapTest) -> *mut bindings::min_heap_char {
    heap as *mut bindings::min_heap_char
}

/// Transcription of upstream pop_verify_heap: pops every element and
/// verifies non-decreasing (min) or non-increasing (max) order.
/// Returns the number of ordering violations observed.
unsafe fn pop_verify_heap(min_heap: bool, heap: *mut MinHeapTest, funcs: *const bindings::min_heap_callbacks) -> u32 {
    let mut failures = 0u32;
    unsafe {
        let values = (*heap).data;
        let mut last = *values;
        bindings::__min_heap_pop(as_heap_char(heap), ELEM_SIZE, funcs, core::ptr::null_mut());
        while (*heap).nr > 0 {
            let cur = *values;
            let ok = if min_heap { last <= cur } else { last >= cur };
            if !ok {
                failures += 1;
            }
            last = cur;
            bindings::__min_heap_pop(as_heap_char(heap), ELEM_SIZE, funcs, core::ptr::null_mut());
        }
    }
    failures
}

#[kunit_tests(min_heap_rust)]
mod tests {
    use super::*;

    #[test]
    fn test_heapify_all() {
        let mut failures = 0u32;
        for min_heap in [true, false] {
            // Upstream distinct positive constants for this test.
            let mut values: [i32; N] = [3, 1, 2, 4, 0x8000000, 0x7FFFFFF, 0, -3, -1, -2, -4, 0x8000000, 0x7FFFFFF];
            let mut heap = MinHeapTest {
                data: values.as_mut_ptr(),
                nr: N,
                size: N,
                preallocated: [],
            };
            let funcs = make_funcs(min_heap);
            unsafe {
                // Known set of values.
                bindings::__min_heapify_all(as_heap_char(&mut heap), ELEM_SIZE, &funcs, core::ptr::null_mut());
                failures += pop_verify_heap(min_heap, &mut heap, &funcs);

                // Randomly generated values.
                heap.nr = N;
                for i in 0..heap.nr {
                    values[i] = bindings::get_random_u32() as i32;
                }
                bindings::__min_heapify_all(as_heap_char(&mut heap), ELEM_SIZE, &funcs, core::ptr::null_mut());
                failures += pop_verify_heap(min_heap, &mut heap, &funcs);
            }
        }
        assert_eq!(failures, 0);
    }

    #[test]
    fn test_heap_push() {
        let mut failures = 0u32;
        for min_heap in [true, false] {
            let data: [i32; N] = [3, 1, 2, 4, i32::MIN, i32::MAX, 0, -3, -1, -2, -4, i32::MIN, i32::MAX];
            let mut values = [0i32; N];
            let mut heap = MinHeapTest {
                data: values.as_mut_ptr(),
                nr: 0,
                size: N,
                preallocated: [],
            };
            let funcs = make_funcs(min_heap);
            unsafe {
                // Known set of values copied from data.
                for i in 0..N {
                    bindings::__min_heap_push(as_heap_char(&mut heap), data.as_ptr().add(i) as *const ffi::c_void, ELEM_SIZE, &funcs, core::ptr::null_mut());
                }
                failures += pop_verify_heap(min_heap, &mut heap, &funcs);

                // Randomly generated values.
                while heap.nr < heap.size {
                    let temp = bindings::get_random_u32() as i32;
                    bindings::__min_heap_push(as_heap_char(&mut heap), &temp as *const i32 as *const ffi::c_void, ELEM_SIZE, &funcs, core::ptr::null_mut());
                }
                failures += pop_verify_heap(min_heap, &mut heap, &funcs);
            }
        }
        assert_eq!(failures, 0);
    }

    #[test]
    fn test_heap_pop_push() {
        let mut failures = 0u32;
        for min_heap in [true, false] {
            let data: [i32; N] = [3, 1, 2, 4, i32::MIN, i32::MAX, 0, -3, -1, -2, -4, i32::MIN, i32::MAX];
            let mut values = [0i32; N];
            let mut heap = MinHeapTest {
                data: values.as_mut_ptr(),
                nr: 0,
                size: N,
                preallocated: [],
            };
            let funcs = make_funcs(min_heap);
            unsafe {
                // Fill values with data to pop and replace.
                let fill: i32 = if min_heap { i32::MIN } else { i32::MAX };
                for _ in 0..N {
                    bindings::__min_heap_push(as_heap_char(&mut heap), &fill as *const i32 as *const ffi::c_void, ELEM_SIZE, &funcs, core::ptr::null_mut());
                }

                // Known set of values copied from data.
                for i in 0..N {
                    bindings::__min_heap_pop_push(as_heap_char(&mut heap), data.as_ptr().add(i) as *const ffi::c_void, ELEM_SIZE, &funcs, core::ptr::null_mut());
                }
                failures += pop_verify_heap(min_heap, &mut heap, &funcs);

                heap.nr = 0;
                for _ in 0..N {
                    bindings::__min_heap_push(as_heap_char(&mut heap), &fill as *const i32 as *const ffi::c_void, ELEM_SIZE, &funcs, core::ptr::null_mut());
                }

                // Randomly generated values.
                for _ in 0..N {
                    let temp = bindings::get_random_u32() as i32;
                    bindings::__min_heap_pop_push(as_heap_char(&mut heap), &temp as *const i32 as *const ffi::c_void, ELEM_SIZE, &funcs, core::ptr::null_mut());
                }
                failures += pop_verify_heap(min_heap, &mut heap, &funcs);
            }
        }
        assert_eq!(failures, 0);
    }

    #[test]
    fn test_heap_del() {
        let mut failures = 0u32;
        for min_heap in [true, false] {
            // Upstream distinct positive constants for this test.
            let mut values: [i32; N] = [3, 1, 2, 4, 0x8000000, 0x7FFFFFF, 0, -3, -1, -2, -4, 0x8000000, 0x7FFFFFF];
            let mut heap = MinHeapTest {
                nr: 0,
                size: 0,
                data: core::ptr::null_mut(),
                preallocated: [],
            };
            let funcs = make_funcs(min_heap);
            unsafe {
                bindings::__min_heap_init(as_heap_char(&mut heap), values.as_mut_ptr() as *mut ffi::c_void, N);
                heap.nr = N;

                // Known set of values.
                bindings::__min_heapify_all(as_heap_char(&mut heap), ELEM_SIZE, &funcs, core::ptr::null_mut());
                for _ in 0..N / 2 {
                    let idx = (bindings::get_random_u32() as usize) % heap.nr;
                    bindings::__min_heap_del(as_heap_char(&mut heap), ELEM_SIZE, idx, &funcs, core::ptr::null_mut());
                }
                failures += pop_verify_heap(min_heap, &mut heap, &funcs);

                // Randomly generated values.
                heap.nr = N;
                for i in 0..heap.nr {
                    values[i] = bindings::get_random_u32() as i32;
                }
                bindings::__min_heapify_all(as_heap_char(&mut heap), ELEM_SIZE, &funcs, core::ptr::null_mut());
                for _ in 0..N / 2 {
                    let idx = (bindings::get_random_u32() as usize) % heap.nr;
                    bindings::__min_heap_del(as_heap_char(&mut heap), ELEM_SIZE, idx, &funcs, core::ptr::null_mut());
                }
                failures += pop_verify_heap(min_heap, &mut heap, &funcs);
            }
        }
        assert_eq!(failures, 0);
    }
}

struct MinHeapKunitRust;

impl kernel::Module for MinHeapKunitRust {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(MinHeapKunitRust)
    }
}

module! {
    type: MinHeapKunitRust,
    name: "min_heap_kunit",
    authors: ["Linux kernel contributors"],
    description: "Test cases for the min max heap",
    license: "GPL",
}
