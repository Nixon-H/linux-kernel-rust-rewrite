// SPDX-License-Identifier: GPL-2.0
/*
 * KUnit test for the generic kernel FIFO implementation, migrated from
 * lib/tests/kfifo_kunit.c.
 *
 * Transcription adaptations (documented):
 * - The upstream type-generic macro layer is transcribed monomorphically
 *   for the tested type (u8, no record fields). __is_kfifo_ptr is
 *   compile-time type machinery; the correct branch is transcribed per
 *   fifo kind and documented. STRUCT_KFIFO's union overlays type-punning
 *   members with no runtime representation on the __kfifo member at
 *   offset 0; the Rust repr(C) struct is layout-compatible for every
 *   member that exists at runtime.
 * - kfifo_put/get/peek are upstream-open-coded macro logic (direct masked
 *   indexing + smp_wmb + counter update), NOT calls into the exported
 *   core; transcribed exactly, with smp_wmb as a release fence (exact on
 *   x86, where the barrier is compiler-only).
 * - kfifo_in/out dispatch to the migrated __kfifo_in/__kfifo_out core,
 *   as upstream.
 * - __kfifo_alloc is an upstream static inline over __kfifo_alloc_node
 *   with NUMA_NO_NODE; transcribed as such.
 * - KUNIT expectations transcribed as per-test failure counters; check
 *   coverage identical.
 * - Rust move semantics vs self-referential fifo data pointer: upstream
 *   DEFINE_KFIFO initializes `data` at the variable's final address. In
 *   Rust a constructor returning the struct by value would leave `data`
 *   pointing at dead stack memory after the move; init therefore runs
 *   in place at each test's final binding (init_kfifo_inplace).
 */

//! KUnit tests for kfifo.

use kernel::bindings;
use kernel::prelude::*;
use core::sync::atomic::{fence, Ordering};

const KFIFO_SIZE: usize = 32;
const N_ELEMENTS: usize = 5;
const NUMA_NO_NODE: i32 = -1;

#[repr(C)]
struct KfifoU8x32 {
    kfifo: bindings::__kfifo,
    buf: [u8; KFIFO_SIZE],
}

#[repr(C)]
struct KfifoU8Ptr {
    kfifo: bindings::__kfifo,
    buf: [u8; 0],
}

unsafe fn init_kfifo_inplace(f: *mut KfifoU8x32) {
    unsafe {
        (*f).kfifo.in_ = 0;
        (*f).kfifo.out = 0;
        (*f).kfifo.mask = (KFIFO_SIZE - 1) as u32;
        (*f).kfifo.esize = 1;
        (*f).kfifo.data = (*f).buf.as_mut_ptr() as *mut core::ffi::c_void;
    }
}

unsafe fn init_kfifo_ptr(f: *mut KfifoU8Ptr) {
    unsafe {
        (*f).kfifo.in_ = 0;
        (*f).kfifo.out = 0;
        (*f).kfifo.mask = 0;
        (*f).kfifo.esize = 1;
        (*f).kfifo.data = core::ptr::null_mut();
    }
}

fn zeroed() -> KfifoU8x32 {
    // NOTE: the fifo data pointer is self-referential. C initializes it at
    // the variable's final address; Rust moves struct values, so init MUST
    // run at the final binding site — call init_kfifo_inplace(&mut f)
    // immediately after binding, before any use.
    KfifoU8x32 {
        kfifo: bindings::__kfifo {
            in_: 0,
            out: 0,
            mask: 0,
            esize: 0,
            data: core::ptr::null_mut(),
        },
        buf: [0u8; KFIFO_SIZE],
    }
}

unsafe fn kfifo_len(k: *const bindings::__kfifo) -> u32 {
    unsafe { (*k).in_.wrapping_sub((*k).out) }
}

unsafe fn kfifo_is_empty(k: *const bindings::__kfifo) -> bool {
    unsafe { (*k).in_ == (*k).out }
}

unsafe fn kfifo_is_full(k: *const bindings::__kfifo) -> bool {
    unsafe { kfifo_len(k) > (*k).mask }
}

unsafe fn kfifo_put(f: *mut KfifoU8x32, val: u8) -> u32 {
    unsafe {
        let k = &mut (*f).kfifo as *mut bindings::__kfifo;
        let ret = !kfifo_is_full(k);
        if ret {
            *((*f).buf.as_mut_ptr()).add(((*k).in_ & (*k).mask) as usize) = val;
            fence(Ordering::Release);
            (*k).in_ = (*k).in_.wrapping_add(1);
        }
        ret as u32
    }
}

unsafe fn kfifo_get(f: *mut KfifoU8x32, val: *mut u8) -> u32 {
    unsafe {
        let k = &mut (*f).kfifo as *mut bindings::__kfifo;
        let ret = !kfifo_is_empty(k);
        if ret {
            *val = *((*f).buf.as_ptr()).add(((*k).out & (*k).mask) as usize);
            fence(Ordering::Release);
            (*k).out = (*k).out.wrapping_add(1);
        }
        ret as u32
    }
}

unsafe fn kfifo_peek(f: *mut KfifoU8x32, val: *mut u8) -> u32 {
    unsafe {
        let k = &mut (*f).kfifo as *mut bindings::__kfifo;
        let ret = !kfifo_is_empty(k);
        if ret {
            *val = *((*f).buf.as_ptr()).add(((*k).out & (*k).mask) as usize);
            fence(Ordering::Release);
        }
        ret as u32
    }
}

#[kunit_tests(kfifo_kunit_rust)]
mod tests {
    use super::*;

    #[test]
    fn kfifo_test_reset_should_clear_the_fifo() {
        let mut f = zeroed();
        unsafe { init_kfifo_inplace(&mut f) };
        let mut failures = 0u32;
        unsafe {
            kfifo_put(&mut f, 1);
            kfifo_put(&mut f, 2);
            kfifo_put(&mut f, 3);
            if kfifo_len(&f.kfifo) != 3 { failures += 1; }
            f.kfifo.in_ = 0;
            f.kfifo.out = 0;
            if kfifo_len(&f.kfifo) != 0 { failures += 1; }
            if !kfifo_is_empty(&f.kfifo) { failures += 1; }
        }
        assert_eq!(failures, 0);
    }

    #[test]
    fn kfifo_test_define_should_define_an_empty_fifo() {
        let mut f = zeroed();
        unsafe { init_kfifo_inplace(&mut f) };
        let f = f;
        let mut failures = 0u32;
        unsafe {
            if f.kfifo.mask == 0 { failures += 1; }
            if !kfifo_is_empty(&f.kfifo) { failures += 1; }
            if kfifo_len(&f.kfifo) != 0 { failures += 1; }
        }
        assert_eq!(failures, 0);
    }

    #[test]
    fn kfifo_test_len_should_ret_n_of_stored_elements() {
        let mut buffer1 = [0u8; N_ELEMENTS];
        for i in 0..N_ELEMENTS {
            buffer1[i] = (i + 1) as u8;
        }
        let mut f = zeroed();
        unsafe { init_kfifo_inplace(&mut f) };
        let mut failures = 0u32;
        unsafe {
            if kfifo_len(&f.kfifo) != 0 { failures += 1; }
            bindings::__kfifo_in(&mut f.kfifo, buffer1.as_ptr() as *const core::ffi::c_void, N_ELEMENTS as u32);
            if kfifo_len(&f.kfifo) != N_ELEMENTS as u32 { failures += 1; }
            bindings::__kfifo_in(&mut f.kfifo, buffer1.as_ptr() as *const core::ffi::c_void, N_ELEMENTS as u32);
            if kfifo_len(&f.kfifo) != (N_ELEMENTS * 2) as u32 { failures += 1; }
            f.kfifo.in_ = 0;
            f.kfifo.out = 0;
            if kfifo_len(&f.kfifo) != 0 { failures += 1; }
        }
        assert_eq!(failures, 0);
    }

    #[test]
    fn kfifo_test_put_should_insert_and_get_should_pop() {
        let mut out_data: u8 = 0;
        let elements: [u8; 3] = [3, 5, 11];
        let mut f = zeroed();
        unsafe { init_kfifo_inplace(&mut f) };
        let mut failures = 0u32;
        unsafe {
            let mut processed = kfifo_get(&mut f, &mut out_data);
            if processed != 0 { failures += 1; }
            if out_data != 0 { failures += 1; }
            for i in 0..3 {
                kfifo_put(&mut f, elements[i]);
            }
            for i in 0..3 {
                processed = kfifo_get(&mut f, &mut out_data);
                if processed != 1 { failures += 1; }
                if out_data != elements[i] { failures += 1; }
            }
        }
        assert_eq!(failures, 0);
    }

    #[test]
    fn kfifo_test_in_should_insert_multiple_elements() {
        let in_buffer: [u8; 3] = [11, 25, 65];
        let mut out_data: u8 = 0;
        let mut f = zeroed();
        unsafe { init_kfifo_inplace(&mut f) };
        let mut failures = 0u32;
        unsafe {
            bindings::__kfifo_in(&mut f.kfifo, in_buffer.as_ptr() as *const core::ffi::c_void, 3);
            for i in 0..3 {
                let processed = kfifo_get(&mut f, &mut out_data);
                if processed != 1 { failures += 1; }
                if out_data != in_buffer[i] { failures += 1; }
            }
        }
        assert_eq!(failures, 0);
    }

    #[test]
    fn kfifo_test_out_should_pop_multiple_elements() {
        let in_buffer: [u8; 3] = [11, 25, 65];
        let mut out_buffer = [0u8; 3];
        let mut f = zeroed();
        unsafe { init_kfifo_inplace(&mut f) };
        let mut failures = 0u32;
        unsafe {
            for i in 0..3 {
                kfifo_put(&mut f, in_buffer[i]);
            }
            let copied = bindings::__kfifo_out(&mut f.kfifo, out_buffer.as_mut_ptr() as *mut core::ffi::c_void, 3);
            if copied != 3 { failures += 1; }
            for i in 0..3 {
                if out_buffer[i] != in_buffer[i] { failures += 1; }
            }
            if !kfifo_is_empty(&f.kfifo) { failures += 1; }
        }
        assert_eq!(failures, 0);
    }

    #[test]
    fn kfifo_test_dec_init_should_define_an_empty_fifo() {
        let mut f = KfifoU8x32 {
            kfifo: bindings::__kfifo {
                in_: 0,
                out: 0,
                mask: 0,
                esize: 0,
                data: core::ptr::null_mut(),
            },
            buf: [0u8; KFIFO_SIZE],
        };
        let mut failures = 0u32;
        unsafe {
            init_kfifo_inplace(&mut f);
            // sizeof(f) != sizeof(pointer-fifo) — in-place is never a ptr fifo.
            if core::mem::size_of::<KfifoU8x32>() == core::mem::size_of::<KfifoU8Ptr>() {
                failures += 1;
            }
            if f.kfifo.mask == 0 { failures += 1; }
        }
        assert_eq!(failures, 0);
    }

    #[test]
    fn kfifo_test_define_should_equal_declare_init() {
        let mut f1 = KfifoU8x32 {
            kfifo: bindings::__kfifo {
                in_: 0,
                out: 0,
                mask: 0,
                esize: 0,
                data: core::ptr::null_mut(),
            },
            buf: [0u8; KFIFO_SIZE],
        };
        unsafe { init_kfifo_inplace(&mut f1) };
        let mut f2 = zeroed();
        unsafe { init_kfifo_inplace(&mut f2) };
        let mut failures = 0u32;
        unsafe {
            if core::mem::size_of::<KfifoU8x32>() != core::mem::size_of::<KfifoU8x32>() {
                failures += 1;
            }
            if (f1.kfifo.mask != 0) != (f2.kfifo.mask != 0) { failures += 1; }
            if kfifo_is_empty(&f1.kfifo) != kfifo_is_empty(&f2.kfifo) { failures += 1; }
        }
        assert_eq!(failures, 0);
    }

    #[test]
    fn kfifo_test_alloc_should_initiliaze_a_ptr_fifo() {
        let mut f = KfifoU8Ptr {
            kfifo: bindings::__kfifo {
                in_: 0,
                out: 0,
                mask: 0,
                esize: 0,
                data: core::ptr::null_mut(),
            },
            buf: [],
        };
        let mut failures = 0u32;
        unsafe {
            init_kfifo_ptr(&mut f);
            // initialized reads mask nonzero; a fresh ptr fifo has mask 0.
            if f.kfifo.mask != 0 { failures += 1; }
            let ret = bindings::__kfifo_alloc_node(
                &mut f.kfifo,
                KFIFO_SIZE as u32,
                1,
                bindings::GFP_KERNEL,
                NUMA_NO_NODE,
            );
            if ret != 0 { failures += 1; }
            if f.kfifo.mask == 0 { failures += 1; }
            bindings::__kfifo_free(&mut f.kfifo);
        }
        assert_eq!(failures, 0);
    }

    #[test]
    fn kfifo_test_peek_should_not_remove_elements() {
        let mut out_data: u8 = 0;
        let mut f = zeroed();
        unsafe { init_kfifo_inplace(&mut f) };
        let mut failures = 0u32;
        unsafe {
            let mut processed = kfifo_peek(&mut f, &mut out_data);
            if processed != 0 { failures += 1; }
            kfifo_put(&mut f, 3);
            kfifo_put(&mut f, 5);
            kfifo_put(&mut f, 11);
            if kfifo_len(&f.kfifo) != 3 { failures += 1; }
            processed = kfifo_peek(&mut f, &mut out_data);
            if processed != 1 { failures += 1; }
            if out_data != 3 { failures += 1; }
            if kfifo_len(&f.kfifo) != 3 { failures += 1; }
            processed = kfifo_peek(&mut f, &mut out_data);
            if processed != 1 { failures += 1; }
            if out_data != 3 { failures += 1; }
            if kfifo_len(&f.kfifo) != 3 { failures += 1; }
        }
        assert_eq!(failures, 0);
    }
}

struct KfifoKunitRust;

impl kernel::Module for KfifoKunitRust {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(KfifoKunitRust)
    }
}

module! {
    type: KfifoKunitRust,
    name: "kfifo_kunit",
    authors: ["Diego Vieira <diego.daniel.professional@gmail.com>"],
    description: "KUnit test for the kernel FIFO",
    license: "GPL",
}
