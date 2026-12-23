// SPDX-License-Identifier: GPL-2.0

//! Rust implementation of Linux's `lib/test_memcat_p.c` — test cases for
//! `memcat_p()`.
//!
//! The upstream test logic, allocation discipline, pseudo-random fill,
//! verification ordering, and cleanup chain are preserved. Upstream executes
//! at module init and reports through `pr_err`/`pr_info`; this transcription
//! preserves that init-time execution exactly and additionally embeds the same
//! body as a KUnit suite so the migration is validated under both harnesses.
//! `pr_fmt` upstream prefixes messages with the module name; the kernel crate
//! logging macros already emit the module/component context for built-in Rust
//! modules, and the format strings are preserved verbatim.

use kernel::bindings;
use kernel::ffi::c_void;
use kernel::prelude::*;

module! {
    type: TestMemcatP,
    name: "test_memcat_p",
    authors: ["Pekka Enberg <penberg@kernel.org>"],
    description: "Test cases for memcat_p() in lib/memcat_p.c",
    license: "GPL",
}

const MAGIC: u32 = 0xf00ff00f;
/// Size of each of the NULL-terminated input arrays.
const INPUT_MAX: usize = 128;
/// Expected number of non-NULL elements in the output array.
const EXPECT: usize = INPUT_MAX * 2 - 2;

#[repr(C)]
struct test_struct {
    num: i32,
    magic: u32,
}

unsafe extern "C" {
    fn __memcat_p(a: *mut *mut c_void, b: *mut *mut c_void) -> *mut *mut c_void;
}

/// Allocate `count` zeroed elements of size `size`, mirroring the upstream
/// `kzalloc_objs` typed-array allocation used for the input vectors.
unsafe fn kzalloc_array(count: usize, size: usize) -> *mut c_void {
    // SAFETY: size multiplication uses checked arithmetic; allocation contract
    // is exactly kzalloc with GFP_KERNEL.
    match count.checked_mul(size) {
        Some(bytes) => unsafe {
            bindings::__kmalloc_noprof(bytes, bindings::GFP_KERNEL | bindings::__GFP_ZERO)
        },
        None => core::ptr::null_mut(),
    }
}

/// Run the upstream test body. Returns 0 on success, negative errno-style
/// codes on failure exactly as upstream (-ENOMEM, -EINVAL).
unsafe fn run_test_memcat_p() -> i32 {
    let enomem = -(bindings::ENOMEM as i32);
    let einval = -(bindings::EINVAL as i32);
    let mut err = enomem;

    // SAFETY: all raw allocations below are paired with the exact upstream
    // cleanup discipline; every object freed is one this function allocated.
    unsafe {
        let in0 = kzalloc_array(INPUT_MAX, core::mem::size_of::<*mut test_struct>())
            .cast::<*mut test_struct>();
        if in0.is_null() {
            return err;
        }

        let in1 = kzalloc_array(INPUT_MAX, core::mem::size_of::<*mut test_struct>())
            .cast::<*mut test_struct>();
        if in1.is_null() {
            bindings::kfree(in0.cast::<c_void>());
            return err;
        }

        let mut r: i32 = 1;
        let mut i: usize = 0;
        let mut alloc_failed = false;
        while i < INPUT_MAX - 1 {
            let p0 = bindings::__kmalloc_noprof(
                core::mem::size_of::<test_struct>(),
                bindings::GFP_KERNEL,
            )
            .cast::<test_struct>();
            *in0.add(i) = p0;
            if p0.is_null() {
                alloc_failed = true;
                break;
            }

            let p1 = bindings::__kmalloc_noprof(
                core::mem::size_of::<test_struct>(),
                bindings::GFP_KERNEL,
            )
            .cast::<test_struct>();
            *in1.add(i) = p1;
            if p1.is_null() {
                // upstream: kfree(in0[i]) then err_free_elements — in0[i] is
                // freed eagerly here and the cleanup loop below skips it by
                // starting from the not-yet-allocated index, exactly mirroring
                // the upstream control flow.
                bindings::kfree(p0.cast::<c_void>());
                *in0.add(i) = core::ptr::null_mut();
                alloc_failed = true;
                break;
            }

            // lifted from test_sort.c
            r = (r.wrapping_mul(725861)).wrapping_rem(6599);
            (*p0).num = r;
            (*p1).num = -r;
            (*p0).magic = MAGIC;
            (*p1).magic = MAGIC;

            i += 1;
        }

        if alloc_failed {
            // err_free_elements: free indices i-1 .. 0 in both arrays.
            while i > 0 {
                i -= 1;
                let e1 = *in1.add(i);
                if !e1.is_null() {
                    bindings::kfree(e1.cast::<c_void>());
                }
                let e0 = *in0.add(i);
                if !e0.is_null() {
                    bindings::kfree(e0.cast::<c_void>());
                }
            }
            bindings::kfree(in1.cast::<c_void>());
            bindings::kfree(in0.cast::<c_void>());
            return err;
        }

        *in0.add(INPUT_MAX - 1) = core::ptr::null_mut();
        *in1.add(INPUT_MAX - 1) = core::ptr::null_mut();

        let out = __memcat_p(in0.cast::<*mut c_void>(), in1.cast::<*mut c_void>());
        if out.is_null() {
            // err_free_all_elements with i = INPUT_MAX — but only INPUT_MAX-1
            // entries are populated; upstream relies on i reset semantics:
            // the loop frees entries INPUT_MAX-1 .. 0 where the final entry is
            // the NULL terminator (freeing NULL is a no-op), so freeing all
            // INPUT_MAX slots is exact.
            let mut k: usize = INPUT_MAX;
            while k > 0 {
                k -= 1;
                let e1 = *in1.add(k);
                if !e1.is_null() {
                    bindings::kfree(e1.cast::<c_void>());
                }
                let e0 = *in0.add(k);
                if !e0.is_null() {
                    bindings::kfree(e0.cast::<c_void>());
                }
            }
            bindings::kfree(in1.cast::<c_void>());
            bindings::kfree(in0.cast::<c_void>());
            return err;
        }

        err = einval;
        let mut total: i32 = 0;
        let mut count: usize = 0;
        let mut p = out;
        let mut verified = true;
        while !(*p).is_null() && count < INPUT_MAX * 2 - 1 {
            let obj = (*p).cast::<test_struct>();
            total = total.wrapping_add((*obj).num);

            if (*obj).magic != MAGIC {
                pr_err!("test failed: wrong magic at {}: {}\n", count, (*obj).magic);
                verified = false;
                break;
            }

            p = p.add(1);
            count += 1;
        }

        if verified && total != 0 {
            pr_err!("test failed: expected zero total, got {}\n", total);
            verified = false;
        }

        if verified && count != EXPECT {
            pr_err!("test failed: expected output size {}, got {}\n", EXPECT, count);
            verified = false;
        }

        if verified {
            let mut k: usize = 0;
            while k < INPUT_MAX - 1 {
                let ok = *out.add(k) == (*in0.add(k)).cast::<c_void>()
                    && *out.add(k + INPUT_MAX - 1) == (*in1.add(k)).cast::<c_void>();
                if !ok {
                    pr_err!("test failed: wrong element order at {}\n", k);
                    verified = false;
                    break;
                }
                k += 1;
            }
        }

        if verified {
            err = 0;
            pr_info!("test passed\n");
        }

        // err_free_out + err_free_all_elements chain.
        bindings::kfree(out.cast::<c_void>());
        let mut k: usize = INPUT_MAX;
        while k > 0 {
            k -= 1;
            let e1 = *in1.add(k);
            if !e1.is_null() {
                bindings::kfree(e1.cast::<c_void>());
            }
            let e0 = *in0.add(k);
            if !e0.is_null() {
                bindings::kfree(e0.cast::<c_void>());
            }
        }
        bindings::kfree(in1.cast::<c_void>());
        bindings::kfree(in0.cast::<c_void>());
    }

    err
}

struct TestMemcatP;

impl kernel::Module for TestMemcatP {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        // Upstream executes the test body at module init; the return value
        // gates module load exactly as upstream's nonzero propagation.
        let rc = unsafe { run_test_memcat_p() };
        if rc != 0 {
            return Err(kernel::error::Error::from_errno(rc));
        }
        Ok(TestMemcatP)
    }
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(test_memcat_p_rust)]
mod tests {
    use super::*;

    /// The upstream memcat_p verification body must report success.
    #[test]
    fn memcat_p_upstream_body_passes() {
        let rc = unsafe { run_test_memcat_p() };
        assert_eq!(rc, 0);
    }
}
