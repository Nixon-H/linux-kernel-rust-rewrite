// SPDX-License-Identifier: GPL-2.0
//! Pure-Rust migration of `lib/strnlen_user.c` (Linux 7.3.7).
//!
//! Rust implements the complete aligned-scan machinery: the down-alignment
//! of the source with max expansion, the aligned_byte_mask OR-ing that
//! suppresses false NULs in the padding bytes, the word-at-a-time zero
//! detection algebra (x86-64 constant forms exactly as upstream), the
//! exact max-exhaustion/overshoot semantics (return count+1 for too-long,
//! 0 for exceptions), and the wrapper's count-check/masked-access/
//! access-window ordering.
//!
//! Primitive-only helpers in `rust/helpers/userstr.c` expose the
//! architecture user-access primitives. They implement none of the scan
//! logic and export nothing.

#![allow(non_snake_case)]

use kernel::bindings;
use kernel::ffi::{c_long, c_ulong};
use kernel::prelude::*;

extern "C" {
    fn rust_helper_userstr_unsafe_get_user_ulong(
        val: *mut c_ulong,
        addr: *const c_ulong,
    ) -> i32;
    fn rust_helper_userstr_user_read_access_begin(addr: *const u8, size: c_ulong) -> bool;
    fn rust_helper_userstr_user_read_access_end();
    fn rust_helper_userstr_can_do_masked_user_access() -> bool;
    fn rust_helper_userstr_masked_user_read_access_begin(src: *const u8) -> *const u8;
    fn rust_helper_userstr_untagged_addr(addr: c_ulong) -> c_ulong;
    fn rust_helper_userstr_task_size_max() -> c_ulong;
}

const ONE_BITS: c_ulong = 0x0101010101010101;
const HIGH_BITS: c_ulong = 0x8080808080808080;
const WORD_SIZE: usize = core::mem::size_of::<c_ulong>();

/// upstream `has_zero` — exact bit algebra with C wrapping semantics.
#[inline(always)]
fn has_zero(a: c_ulong) -> c_ulong {
    (a.wrapping_sub(ONE_BITS) & !a) & HIGH_BITS
}

/// upstream `create_zero_mask` — identity on 64-bit.
#[inline(always)]
fn create_zero_mask(bits: c_ulong) -> c_ulong {
    bits
}

/// upstream `find_zero` (64-bit): `__ffs(bits) >> 3`; nonzero input only.
#[inline(always)]
fn find_zero(bits: c_ulong) -> c_ulong {
    (bits.trailing_zeros() as c_ulong) >> 3
}

/// upstream `aligned_byte_mask` — little-endian form `(1UL << 8*n) - 1`.
/// align < sizeof(long) here so the shift never reaches BITS_PER_LONG.
#[inline(always)]
fn aligned_byte_mask(n: c_ulong) -> c_ulong {
    ((1 as c_ulong) << (8 * n)).wrapping_sub(1)
}

/// upstream `do_strnlen_user` — exact control flow.
///
/// Returns length INCLUDING the final NUL, count+1 if the user count was
/// exhausted, or 0 on exception/address-space-limit exhaustion.
unsafe fn do_strnlen_user(mut src: *const u8, count: c_ulong, mut max: c_ulong) -> c_long {
    let mut res: c_ulong = 0;

    // Align down to word boundary; expand max correspondingly — exact
    // upstream ordering of the adjustment.
    let align = (src as c_ulong) & (WORD_SIZE as c_ulong - 1);
    src = src.wrapping_sub(align as usize);
    max = max.wrapping_add(align);

    let mut c: c_ulong = 0;
    if unsafe { rust_helper_userstr_unsafe_get_user_ulong(&mut c, src as *const c_ulong) } != 0 {
        return 0; // upstream efault result
    }
    // Suppress padding bytes before the original src from triggering the
    // NUL scan: upstream ORs the mask in (renders them nonzero).
    c |= aligned_byte_mask(align);

    loop {
        let mut data = has_zero(c);
        if data != 0 {
            // prep_zero_mask is identity on x86 — folded, documented.
            data = create_zero_mask(data);
            return res.wrapping_add(find_zero(data)).wrapping_add(1).wrapping_sub(align)
                as c_long;
        }
        res += WORD_SIZE as c_ulong;
        // Already handled WORD_SIZE bytes. Did we do it all?
        if max <= WORD_SIZE as c_ulong {
            break;
        }
        max -= WORD_SIZE as c_ulong;
        if unsafe {
            rust_helper_userstr_unsafe_get_user_ulong(
                &mut c,
                src.wrapping_add(res as usize) as *const c_ulong,
            )
        } != 0
        {
            return 0; // upstream efault result
        }
    }

    res = res.wrapping_sub(align);

    // Hit max. Was it the user-specified maximum? Then the too-long marker.
    if res >= count {
        return (count + 1) as c_long;
    }

    // Otherwise hit the address-space limit: exception result.
    0
}

/// upstream `strnlen_user` (exported).
///
/// # Safety
/// Same calling context as the upstream exported symbol: user context only,
/// may sleep. Reads up to `count` bytes of user memory at `str`.
#[no_mangle]
pub unsafe extern "C" fn strnlen_user(mut str: *const u8, count: c_long) -> c_long {
    if count <= 0 {
        return 0;
    }
    let count = count as c_ulong;

    if unsafe { rust_helper_userstr_can_do_masked_user_access() } {
        str = unsafe { rust_helper_userstr_masked_user_read_access_begin(str) };
        let retval = unsafe { do_strnlen_user(str, count, count) };
        unsafe { rust_helper_userstr_user_read_access_end() };
        return retval;
    }

    let max_addr = unsafe { rust_helper_userstr_task_size_max() };
    let src_addr = unsafe { rust_helper_userstr_untagged_addr(str as c_ulong) };
    if src_addr < max_addr {
        let mut max = max_addr - src_addr;
        if max > count {
            max = count;
        }

        if unsafe { rust_helper_userstr_user_read_access_begin(str, max) } {
            let retval = unsafe { do_strnlen_user(str, count, max) };
            unsafe { rust_helper_userstr_user_read_access_end() };
            return retval;
        }
    }
    0
}
kernel::export_c_symbol!(strnlen_user);

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(strnlen_user_rust)]
mod tests {
    use super::*;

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

    /// Lengths INCLUDE the final NUL for exact strings across word
    /// boundaries and alignment offsets.
    #[test]
    fn length_includes_nul_across_alignments() {
        let Some(user) = map_user_memory(TEST_LEN) else {
            assert!(false);
            return;
        };
        // exercise every alignment residue 0..8 and word-boundary lengths
        for off in 0usize..8 {
            for slen in [1usize, 7, 8, 9, 15, 16, 33] {
                let base = user + off;
                let mut data = [0u8; 64];
                for i in 0..slen {
                    data[i] = b'a' + (i % 26) as u8;
                }
                data[slen] = 0u8;
                unsafe { user_write(base, &data[..slen + 1]) };
                let ret = unsafe { strnlen_user(base as *const u8, 512) };
                assert_eq!(ret, (slen + 1) as c_long);
            }
        }
    }

    /// Too-long marker: no NUL within count returns a value > count
    /// (upstream semantics: count+1 modulo overshoot).
    #[test]
    fn no_nul_returns_overlong_marker() {
        let Some(user) = map_user_memory(TEST_LEN) else {
            assert!(false);
            return;
        };
        let data = [b'x'; 64];
        unsafe { user_write(user, &data) };
        // no NUL anywhere in the first 64 bytes; count 32 must report long
        let ret = unsafe { strnlen_user(user as *const u8, 32) };
        assert!(ret > 32);
    }

    /// Invalid user address returns 0.
    #[test]
    fn invalid_user_pointer_returns_zero() {
        let ret = unsafe { strnlen_user(1 as *const u8, 16) };
        assert_eq!(ret, 0);
    }

    /// count <= 0 returns 0 without touching memory.
    #[test]
    fn nonpositive_count_returns_zero() {
        let ret = unsafe { strnlen_user(1 as *const u8, 0) };
        assert_eq!(ret, 0);
    }
}
