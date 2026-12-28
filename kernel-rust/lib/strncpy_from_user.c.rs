// SPDX-License-Identifier: GPL-2.0
//! Pure-Rust migration of `lib/strncpy_from_user.c` (Linux 7.3.7).
//!
//! Rust implements the complete word-at-a-time scan machinery: the
//! `has_zero`/`prep_zero_mask`/`create_zero_mask`/`zero_bytemask`/`find_zero`
//! bit algebra (x86-64 constant forms exactly as upstream), the aligned
//! word scan loop with fault fallback to byte-at-a-time, the NUL-masking
//! semantics (bytes after the NUL are zeroed in the destination word),
//! the count/max clamping, and the wrapper's exact ordering of
//! might_fault/fault-injection/count-check/kasan/object-size/masked-access/
//! access-window operations.
//!
//! Primitive-only helpers in `rust/helpers/userstr.c` expose the
//! architecture user-access primitives (exception-table loads, access
//! windows, masked-access hooks, instrumentation hooks). They implement
//! none of the scan logic and export nothing.

#![allow(non_snake_case)]

use kernel::bindings;
use kernel::ffi::{c_long, c_ulong};
use kernel::prelude::*;

extern "C" {
    fn rust_helper_userstr_unsafe_get_user_ulong(
        val: *mut c_ulong,
        addr: *const c_ulong,
    ) -> i32;
    fn rust_helper_userstr_unsafe_get_user_u8(val: *mut u8, addr: *const u8) -> i32;
    fn rust_helper_userstr_user_read_access_begin(addr: *const u8, size: c_ulong) -> bool;
    fn rust_helper_userstr_user_read_access_end();
    fn rust_helper_userstr_can_do_masked_user_access() -> bool;
    fn rust_helper_userstr_masked_user_read_access_begin(src: *const u8) -> *const u8;
    fn rust_helper_userstr_untagged_addr(addr: c_ulong) -> c_ulong;
    fn rust_helper_userstr_task_size_max() -> c_ulong;
    fn rust_helper_userstr_might_fault();
    fn rust_helper_userstr_should_fail_usercopy() -> bool;
    fn rust_helper_userstr_kasan_check_write(dst: *const u8, size: u32) -> bool;
    fn rust_helper_userstr_check_object_size(ptr: *const u8, n: c_ulong, to_user: bool);
}

const EFAULT: c_long = 14;

/// x86-64 `REPEAT_BYTE(0x01)` — the one_bits constant.
const ONE_BITS: c_ulong = 0x0101010101010101;
/// x86-64 `REPEAT_BYTE(0x80)` — the high_bits constant.
const HIGH_BITS: c_ulong = 0x8080808080808080;

const WORD_SIZE: usize = core::mem::size_of::<c_ulong>();

/// upstream `has_zero` — exact bit algebra. C unsigned subtraction wraps;
/// wrapping_sub preserves the exact bit pattern.
#[inline(always)]
fn has_zero(a: c_ulong) -> c_ulong {
    (a.wrapping_sub(ONE_BITS) & !a) & HIGH_BITS
}

/// upstream `prep_zero_mask` — identity on x86.
#[inline(always)]
fn prep_zero_mask(bits: c_ulong) -> c_ulong {
    bits
}

/// upstream `create_zero_mask` — identity on 64-bit.
#[inline(always)]
fn create_zero_mask(bits: c_ulong) -> c_ulong {
    bits
}

/// upstream `zero_bytemask` (64-bit form) — exact bit algebra.
#[inline(always)]
fn zero_bytemask(bits: c_ulong) -> c_ulong {
    let b = bits.wrapping_sub(1) & !bits;
    b >> 7
}

/// upstream `find_zero` (64-bit form): `__ffs(bits) >> 3`.
/// __ffs is the 0-based index of the least significant set bit; only called
/// with nonzero bits (guaranteed by the has_zero branch upstream).
#[inline(always)]
fn find_zero(bits: c_ulong) -> c_ulong {
    (bits.trailing_zeros() as c_ulong) >> 3
}

/// upstream `IS_UNALIGNED`. With CONFIG_HAVE_EFFICIENT_UNALIGNED_ACCESS the
/// alignment test is compiled out entirely (constant 0); otherwise it tests
/// natural alignment of both pointers. x86 validation config sets it.
#[inline(always)]
fn is_unaligned(src: *const u8, dst: *mut u8) -> bool {
    #[cfg(CONFIG_HAVE_EFFICIENT_UNALIGNED_ACCESS = "y")]
    {
        let _ = (src, dst);
        false
    }
    #[cfg(not(CONFIG_HAVE_EFFICIENT_UNALIGNED_ACCESS = "y"))]
    {
        ((dst as c_ulong) | (src as c_ulong)) & (WORD_SIZE as c_ulong - 1) != 0
    }
}

/// upstream `do_strncpy_from_user` — the scan engine, exact control flow.
///
/// Copies at most `max` bytes, scanning for NUL word-at-a-time. Falls back
/// to byte-at-a-time on any faulting word access (upstream's shared
/// byte_at_a_time label, reached identically by the initial-unaligned
/// branch, faulting word loads, and normal word-loop exhaustion).
unsafe fn do_strncpy_from_user(
    dst: *mut u8,
    src: *const u8,
    count: c_ulong,
    mut max: c_ulong,
) -> c_long {
    let mut res: c_ulong = 0;

    if !is_unaligned(src, dst) {
        while max >= WORD_SIZE as c_ulong {
            let mut c: c_ulong = 0;
            let faulted = unsafe {
                rust_helper_userstr_unsafe_get_user_ulong(
                    &mut c,
                    src.wrapping_add(res as usize) as *const c_ulong,
                )
            } != 0;
            if faulted {
                break; // -> byte_at_a_time, upstream fault target
            }

            let mut data = has_zero(c);
            if data != 0 {
                data = prep_zero_mask(data);
                data = create_zero_mask(data);
                let mask = zero_bytemask(data);
                // Write the word with post-NUL bytes masked out, exactly as
                // upstream (string-oblivious readers must not see random
                // bytes past the NUL — upstream BPF-map-key comment).
                let out = c & mask;
                unsafe {
                    core::ptr::write_unaligned(
                        dst.wrapping_add(res as usize) as *mut c_ulong,
                        out,
                    )
                };
                return (res + find_zero(data)) as c_long;
            }

            unsafe {
                core::ptr::write_unaligned(dst.wrapping_add(res as usize) as *mut c_ulong, c)
            };

            res += WORD_SIZE as c_ulong;
            max -= WORD_SIZE as c_ulong;
        }
    }

    // byte_at_a_time: while (max) { unsafe_get_user(c); dst[res]=c;
    //                               if (!c) return res; res++; max--; }
    while max != 0 {
        let mut c: u8 = 0;
        let faulted =
            unsafe { rust_helper_userstr_unsafe_get_user_u8(&mut c, src.wrapping_add(res as usize)) }
                != 0;
        if faulted {
            return -EFAULT; // upstream efault label
        }
        unsafe { *dst.wrapping_add(res as usize) = c };
        if c == 0 {
            return res as c_long;
        }
        res += 1;
        max -= 1;
    }

    // Hit max. If that was the user-specified count, success.
    if res >= count {
        return res as c_long;
    }

    // Otherwise hit the address-space limit with more wanted: fault.
    -EFAULT
}

/// upstream `strncpy_from_user` (exported).
///
/// # Safety
/// Same calling context as the upstream exported symbol: user context only,
/// may sleep; `dst` must be valid for at least `count` bytes.
#[no_mangle]
pub unsafe extern "C" fn strncpy_from_user(
    dst: *mut u8,
    mut src: *const u8,
    count: c_long,
) -> c_long {
    unsafe { rust_helper_userstr_might_fault() };
    if unsafe { rust_helper_userstr_should_fail_usercopy() } {
        return -EFAULT;
    }
    if count <= 0 {
        return 0;
    }
    let count = count as c_ulong;

    unsafe { rust_helper_userstr_kasan_check_write(dst, count as u32) };
    unsafe { rust_helper_userstr_check_object_size(dst, count, false) };

    if unsafe { rust_helper_userstr_can_do_masked_user_access() } {
        src = unsafe { rust_helper_userstr_masked_user_read_access_begin(src) };
        let retval = unsafe { do_strncpy_from_user(dst, src, count, count) };
        unsafe { rust_helper_userstr_user_read_access_end() };
        return retval;
    }

    let max_addr = unsafe { rust_helper_userstr_task_size_max() };
    let src_addr = unsafe { rust_helper_userstr_untagged_addr(src as c_ulong) };
    if src_addr < max_addr {
        let mut max = max_addr - src_addr;
        // Truncate max to the user-specified limit so only one limit needs
        // checking in the loop — exact upstream clamp ordering.
        if max > count {
            max = count;
        }

        if unsafe { rust_helper_userstr_user_read_access_begin(src, max) } {
            let retval = unsafe { do_strncpy_from_user(dst, src, count, max) };
            unsafe { rust_helper_userstr_user_read_access_end() };
            return retval;
        }
    }
    -EFAULT
}
kernel::export_c_symbol!(strncpy_from_user);

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(strncpy_from_user_rust)]
mod tests {
    use super::*;

    // Linux UAPI values on all Rust-supported architectures (test-only
    // constants, same provenance as the usercopy migration's tests).
    const PROT_READ_WRITE_EXEC: c_ulong = 1 | 2 | 4;
    const MAP_ANONYMOUS_PRIVATE: c_ulong = 0x20 | 0x2;
    const TEST_LEN: usize = 2048;

    fn map_user_memory(len: usize) -> Option<usize> {
        let test = unsafe { bindings::kunit_get_current_test() };
        if test.is_null() {
            return None;
        }
        let addr = unsafe {
            bindings::kunit_vm_mmap(
                test,
                core::ptr::null_mut(),
                0,
                len as c_ulong,
                PROT_READ_WRITE_EXEC,
                MAP_ANONYMOUS_PRIVATE,
                0,
            )
        };
        if addr == 0 {
            return None;
        }
        Some(addr as usize)
    }

    /// Copy a Rust byte slice into the user mapping verbatim.
    unsafe fn user_write(user: usize, data: &[u8]) {
        use kernel::ffi::c_void;
        extern "C" {
            fn _copy_to_user(to: *mut c_void, from: *const c_void, n: c_ulong) -> c_ulong;
        }
        unsafe {
            _copy_to_user(
                user as *mut c_void,
                data.as_ptr() as *const c_void,
                data.len() as c_ulong,
            )
        };
    }

    /// Roundtrip: strings of several lengths copy back with exact content
    /// and length, including exact word-boundary lengths that exercise the
    /// aligned scan and the tail path.
    #[test]
    fn roundtrip_exact_lengths_and_content() {
        let Some(user) = map_user_memory(TEST_LEN) else {
            assert!(false);
            return;
        };
        for slen in [1usize, 2, 7, 8, 9, 15, 16, 17, 63, 200] {
            // build "abc..." pattern of length slen plus NUL
            let mut data = [0u8; 256];
            for i in 0..slen {
                data[i] = b'a' + (i % 26) as u8;
            }
            data[slen] = 0u8;
            unsafe { user_write(user, &data[..slen + 1]) };

            let mut dst = [0u8; 256];
            for b in dst.iter_mut() {
                *b = 0xff;
            }
            let ret = unsafe {
                strncpy_from_user(dst.as_mut_ptr(), user as *const u8, 256)
            };
            assert_eq!(ret, slen as c_long);
            for i in 0..slen {
                assert_eq!(dst[i], data[i]);
            }
            assert_eq!(dst[slen], 0u8);
        }
    }

    /// Post-NUL masking: bytes after the first NUL inside the final copied
    /// word must be zeroed in the destination (upstream BPF-key semantics).
    #[test]
    fn post_nul_bytes_are_masked_zero() {
        let Some(user) = map_user_memory(TEST_LEN) else {
            assert!(false);
            return;
        };
        // "ab\0" followed by nonzero junk — a string-oblivious full-word copy
        // must not carry the junk into the destination.
        let mut data = [0xffu8; 32];
        data[0] = b'a';
        data[1] = b'b';
        data[2] = 0;
        unsafe { user_write(user, &data) };

        let mut dst = [0xccu8; 32];
        let ret = unsafe { strncpy_from_user(dst.as_mut_ptr(), user as *const u8, 32) };
        assert_eq!(ret, 2);
        assert_eq!(dst[0], b'a');
        assert_eq!(dst[1], b'b');
        // the copied word's tail bytes must be zero, not 0xff junk
        for i in 2..8 {
            assert_eq!(dst[i], 0u8);
        }
    }

    /// Truncation: count smaller than the string returns count.
    #[test]
    fn count_truncation_returns_count() {
        let Some(user) = map_user_memory(TEST_LEN) else {
            assert!(false);
            return;
        };
        let data = b"abcdefghijklmnop\0";
        unsafe { user_write(user, data) };
        let mut dst = [0u8; 64];
        let ret = unsafe { strncpy_from_user(dst.as_mut_ptr(), user as *const u8, 5) };
        assert_eq!(ret, 5);
        assert_eq!(&dst[..5], b"abcde");
    }

    /// Fault: invalid user address returns -EFAULT.
    #[test]
    fn invalid_user_pointer_faults() {
        let mut dst = [0u8; 16];
        let ret = unsafe { strncpy_from_user(dst.as_mut_ptr(), 1 as *const u8, 16) };
        assert_eq!(ret, -14);
    }
}
