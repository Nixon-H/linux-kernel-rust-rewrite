// SPDX-License-Identifier: GPL-2.0

//! Rust implementation of Linux's generic out-of-line user-copy entry points
//! and `check_zeroed_user()`.
//!
//! The control flow, byte masking, zero-padding, fault-injection ordering,
//! access-check ordering, instrumentation ordering, exported ABI, and wrapping
//! unsigned arithmetic of `lib/usercopy.c` are preserved. Architecture user
//! access primitives remain architecture primitives: they are invoked through
//! the binding-only helpers documented in `required_binding_helpers.c`. Those
//! helpers expose existing macros/static inline primitives and are neither a C
//! fallback implementation nor a C export shim.
//!
//! `_copy_from_user()` and `_copy_to_user()` exist only on architectures that
//! do not define `INLINE_COPY_USER`. In this tree those are alpha, csky,
//! powerpc, riscv with `CONFIG_MMU`, and x86. Rust-for-Linux support further
//! limits the practically relevant set to x86_64, powerpc, and riscv/MMU.
//!
//! This file must not be used as evidence that architecture-specific behavior
//! was validated merely because it was tested on x86. The raw copy, masking,
//! access-control, speculation barrier, and unsafe single-word access behavior
//! are architecture-specific on x86, powerpc, and riscv.

use kernel::bindings;
use kernel::ffi::{c_int, c_ulong, c_void};
use kernel::prelude::*;

/// Zero the uncopied tail exactly as the failure/fault exit of
/// `_inline_copy_from_user()` does.
///
/// # Safety
///
/// `to` must be valid for writes of `n` bytes under the same contract as the
/// upstream C function. The primitive invoked before this path is required to
/// return `res <= n`; wrapping subtraction is nevertheless used because the C
/// operation is unsigned arithmetic rather than a checked subtraction.
#[inline]
unsafe fn copy_from_user_zero_tail(to: *mut c_void, n: c_ulong, res: c_ulong) {
    let offset = n.wrapping_sub(res) as usize;
    let tail = to.cast::<u8>().wrapping_byte_add(offset).cast::<c_void>();

    // SAFETY: the caller contract covers `n` bytes at `to`. `memset` is the
    // same kernel primitive used by the C implementation. The conversion is
    // width-preserving on kernel targets because `unsigned long` and `size_t`
    // have the same width there.
    unsafe {
        bindings::memset(tail, 0, res as usize);
    }
}

/// Shared implementation of the upstream `_inline_copy_from_user()` body.
///
/// This is a direct transcription rather than a call to the C inline function;
/// calling that function would make the original C implementation the real
/// implementation and is intentionally not done.
///
/// # Safety
///
/// Same caller contract as upstream `_copy_from_user()`: `to` is a kernel
/// writable range of `n` bytes and `from` is a user-space pointer. Invalid
/// user memory is reported by the return value; invalid kernel memory remains
/// invalid, as in C.
#[inline]
unsafe fn inline_copy_from_user_impl(to: *mut c_void, from: *const c_void, n: c_ulong) -> c_ulong {
    let mut res = n;
    let mut from = from;

    // SAFETY: binding-only exposure of the upstream `might_fault()` primitive.
    unsafe { bindings::copyio_might_fault() };

    // SAFETY: binding-only exposure of the upstream usercopy fault-injection
    // primitive. Its position before access validation and copying is part of
    // the upstream semantics.
    if unsafe { bindings::copyio_should_fail_usercopy() } {
        unsafe { copy_from_user_zero_tail(to, n, res) };
        return res;
    }

    // SAFETY: binding-only exposure of the upstream architecture primitive.
    if unsafe { bindings::copyio_can_do_masked_user_access() } {
        // SAFETY: binding-only exposure of `mask_user_address()`. Masking is
        // deliberately not an access check and deliberately skips the explicit
        // speculation barrier, exactly as upstream.
        from = unsafe { bindings::copyio_mask_user_address(from) }.cast_const();
    } else {
        // SAFETY: binding-only exposure of `access_ok()`.
        if !unsafe { bindings::copyio_access_ok(from, n) } {
            unsafe { copy_from_user_zero_tail(to, n, res) };
            return res;
        }

        // SAFETY: binding-only exposure of `barrier_nospec()`. It is required
        // only on the `access_ok()` path, not on the masked-user-access path.
        unsafe { bindings::copyio_barrier_nospec() };
    }

    // SAFETY: binding-only exposure of the upstream instrumentation primitive.
    unsafe { bindings::copyio_instrument_copy_from_user_before(to, from, n) };

    // SAFETY: `raw_copy_from_user()` is the architecture primitive used by the
    // upstream implementation. Access validation/masking has been performed in
    // the upstream order above.
    res = unsafe { bindings::copyio_raw_copy_from_user(to, from, n) };

    // SAFETY: binding-only exposure of the upstream instrumentation primitive.
    unsafe { bindings::copyio_instrument_copy_from_user_after(to, from, n, res) };

    if res == 0 {
        return 0;
    }

    unsafe { copy_from_user_zero_tail(to, n, res) };
    res
}

/// Shared implementation of the upstream `_inline_copy_to_user()` body.
///
/// # Safety
///
/// Same caller contract as upstream `_copy_to_user()`: `from` is a kernel
/// readable range of `n` bytes and `to` is a user-space pointer. Invalid user
/// memory is reported by the return value; invalid kernel memory remains
/// invalid, as in C.
#[inline]
unsafe fn inline_copy_to_user_impl(to: *mut c_void, from: *const c_void, n: c_ulong) -> c_ulong {
    // SAFETY: binding-only exposure of the upstream `might_fault()` primitive.
    unsafe { bindings::copyio_might_fault() };

    // SAFETY: binding-only exposure of the upstream fault-injection primitive.
    if unsafe { bindings::copyio_should_fail_usercopy() } {
        return n;
    }

    // SAFETY: binding-only exposure of `access_ok()`.
    if unsafe { bindings::copyio_access_ok(to.cast_const(), n) } {
        // SAFETY: binding-only exposure of the upstream instrumentation primitive.
        unsafe { bindings::copyio_instrument_copy_to_user(to, from, n) };

        // SAFETY: `raw_copy_to_user()` is the architecture primitive used by
        // the upstream implementation after the successful `access_ok()` check.
        return unsafe { bindings::copyio_raw_copy_to_user(to, from, n) };
    }

    n
}

/// Out-of-line `_copy_from_user()` implementation.
///
/// # Safety
///
/// See [`inline_copy_from_user_impl`]. The symbol is exported only where the
/// upstream C file would define it.
#[cfg(any(
    CONFIG_ALPHA,
    CONFIG_CSKY,
    CONFIG_PPC,
    all(CONFIG_RISCV, CONFIG_MMU),
    CONFIG_X86,
))]
#[export]
pub unsafe extern "C" fn _copy_from_user(
    to: *mut c_void,
    from: *const c_void,
    n: c_ulong,
) -> c_ulong {
    // SAFETY: same contract and body as the upstream out-of-line wrapper.
    unsafe { inline_copy_from_user_impl(to, from, n) }
}

/// Out-of-line `_copy_to_user()` implementation.
///
/// # Safety
///
/// See [`inline_copy_to_user_impl`]. The symbol is exported only where the
/// upstream C file would define it.
#[cfg(any(
    CONFIG_ALPHA,
    CONFIG_CSKY,
    CONFIG_PPC,
    all(CONFIG_RISCV, CONFIG_MMU),
    CONFIG_X86,
))]
#[export]
pub unsafe extern "C" fn _copy_to_user(
    to: *mut c_void,
    from: *const c_void,
    n: c_ulong,
) -> c_ulong {
    // SAFETY: same contract and body as the upstream out-of-line wrapper.
    unsafe { inline_copy_to_user_impl(to, from, n) }
}

#[cfg(any(
    CONFIG_ALPHA,
    CONFIG_CSKY,
    CONFIG_PPC,
    all(CONFIG_RISCV, CONFIG_MMU),
    CONFIG_X86,
))]
mod copy_symbol_exports {
    kernel::export_c_symbol!(_copy_from_user);
    kernel::export_c_symbol!(_copy_to_user);
}

/// Return the `aligned_byte_mask(n)` value for the target endianness.
///
/// `n` must be smaller than the number of bytes in `unsigned long`; all call
/// sites in `check_zeroed_user()` satisfy that invariant. The formula is the
/// exact native-endianness formula from `include/linux/wordpart.h`.
#[inline]
fn aligned_byte_mask(n: usize) -> c_ulong {
    const BITS_PER_LONG: usize = core::mem::size_of::<c_ulong>() * 8;

    #[cfg(target_endian = "little")]
    {
        ((1 as c_ulong) << (8 * n)) - 1
    }

    #[cfg(target_endian = "big")]
    {
        (!(0xff as c_ulong)) << (BITS_PER_LONG - 8 - 8 * n)
    }
}

/// Check whether a userspace buffer contains only zero bytes.
///
/// Returns the upstream tri-state result:
///
/// - `0`: at least one non-zero byte was present;
/// - `1`: the requested byte range was all zero (including `size == 0`);
/// - `-EFAULT`: the user access failed.
///
/// # Safety
///
/// `from` is interpreted as a userspace pointer under exactly the same rules
/// as the C API. The implementation intentionally performs the same aligned
/// word reads as upstream, including reads of padding bytes in the first and
/// final machine words after `user_read_access_begin()` has accepted the
/// corresponding widened range.
#[export]
pub unsafe extern "C" fn check_zeroed_user(from: *const c_void, mut size: usize) -> c_int {
    const WORD_BYTES: usize = core::mem::size_of::<c_ulong>();

    let align = (from as usize) % WORD_BYTES;
    let mut val: c_ulong = 0;
    let mut fault = false;

    if size == 0 {
        return 1;
    }

    // GNU C void-pointer arithmetic and `size_t` addition are wrapping machine
    // operations in this kernel code. Preserve that behavior even when Rust
    // overflow checks are enabled; this matters for adversarial huge sizes.
    let mut from_addr = (from as usize).wrapping_sub(align);
    size = size.wrapping_add(align);

    // SAFETY: binding-only exposure of `user_read_access_begin()`. If it
    // fails, upstream returns before any user access and before the end hook.
    if !unsafe {
        bindings::copyio_user_read_access_begin(from_addr as *const c_void, size as c_ulong)
    } {
        return -(bindings::EFAULT as c_int);
    }

    'user_load: {
        // SAFETY: the access window was opened above. `from_addr` was rounded
        // down to unsigned-long granularity exactly as in upstream. The helper
        // performs precisely one architecture `unsafe_get_user()` operation.
        if unsafe {
            bindings::copyio_unsafe_get_user_ulong(
                core::ptr::from_mut(&mut val),
                from_addr as *const c_ulong,
            )
        } != 0
        {
            fault = true;
            break 'user_load;
        }

        if align != 0 {
            val &= !aligned_byte_mask(align);
        }

        while size > WORD_BYTES {
            if val != 0 {
                break 'user_load;
            }

            from_addr = from_addr.wrapping_add(WORD_BYTES);
            size -= WORD_BYTES;

            // SAFETY: the cursor remains inside the widened range accepted by
            // `user_read_access_begin()` and the window is still open.
            if unsafe {
                bindings::copyio_unsafe_get_user_ulong(
                    core::ptr::from_mut(&mut val),
                    from_addr as *const c_ulong,
                )
            } != 0
            {
                fault = true;
                break 'user_load;
            }
        }

        if size < WORD_BYTES {
            val &= aligned_byte_mask(size);
        }
    }

    // SAFETY: binding-only exposure of `user_read_access_end()`. It runs
    // exactly once on both the success and fault paths, as in upstream.
    unsafe { bindings::copyio_user_read_access_end() };

    if fault {
        return -(bindings::EFAULT as c_int);
    }

    (val == 0) as c_int
}

kernel::export_c_symbol!(check_zeroed_user);

struct UsercopyModule;

impl kernel::Module for UsercopyModule {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(Self)
    }
}

module! {
    type: UsercopyModule,
    name: "usercopy",
    authors: ["Linux kernel contributors", "Linux Rust migration contributors"],
    description: "Out-of-line user copy helpers and zeroed-user check implemented in Rust",
    license: "GPL",
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(usercopy_rust)]
mod tests {
    use super::*;

    // Linux UAPI values on all Rust-supported architectures relevant to this
    // migration (x86_64, powerpc, riscv, arm, arm64, loongarch, s390, UML).
    // They are test constants only. Architectures with non-generic UAPI values
    // are not Rust-supported in Linux 7.3.7.
    const PROT_READ_WRITE_EXEC: c_ulong = 1 | 2 | 4;
    const MAP_ANONYMOUS_PRIVATE: c_ulong = 0x20 | 0x2;
    const TEST_LEN: usize = 2048;

    fn map_user_memory(len: usize) -> Option<usize> {
        // SAFETY: always safe to query; a null result means there is no current
        // KUnit test and mapping cannot be resource-tracked.
        let test = unsafe { bindings::kunit_get_current_test() };
        if test.is_null() {
            return None;
        }

        // SAFETY: `test` is the current valid KUnit test. The null file,
        // zero address hint, zero offset, protection, and flags match the
        // upstream C usercopy KUnit test's anonymous private mapping. The
        // mapping is automatically cleaned up as a KUnit resource.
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

        (addr != 0).then_some(addr as usize)
    }

    fn copy_kernel_data_to_user(user: usize, data: &[u8]) {
        // SAFETY: `user` is a valid writable user mapping of at least
        // `data.len()` bytes, and `data` is a valid kernel slice. The return
        // is asserted so a setup failure cannot silently validate downstream
        // tests.
        let left = unsafe {
            bindings::copy_to_user(
                user as *mut c_void,
                data.as_ptr().cast::<c_void>(),
                data.len() as c_ulong,
            )
        };
        assert_eq!(left, 0);
    }

    #[cfg(all(
        CONFIG_MMU,
        any(
            CONFIG_ALPHA,
            CONFIG_CSKY,
            CONFIG_PPC,
            all(CONFIG_RISCV, CONFIG_MMU),
            CONFIG_X86,
        )
    ))]
    #[test]
    fn copy_to_and_from_user_roundtrip_valid_lengths() {
        let Some(user) = map_user_memory(TEST_LEN) else {
            assert!(false);
            return;
        };
        let mut src = [0u8; TEST_LEN];
        let mut dst = [0u8; TEST_LEN];

        for (index, byte) in src.iter_mut().enumerate() {
            *byte = (index as u8).wrapping_mul(73) ^ 0x5a;
        }

        for len in [0usize, 1, 2, 7, 8, 9, 31, 32, 33, 511, 1024, TEST_LEN] {
            dst.fill(0);

            // SAFETY: the mapping is valid for `TEST_LEN` bytes and `src` is a
            // valid kernel buffer of at least `len` bytes.
            assert_eq!(
                unsafe {
                    _copy_to_user(
                        user as *mut c_void,
                        src.as_ptr().cast::<c_void>(),
                        len as c_ulong,
                    )
                },
                0
            );

            // SAFETY: `dst` is valid for `len` bytes and the user mapping is
            // valid and initialized by the preceding successful copy.
            assert_eq!(
                unsafe {
                    _copy_from_user(
                        dst.as_mut_ptr().cast::<c_void>(),
                        user as *const c_void,
                        len as c_ulong,
                    )
                },
                0
            );
            assert_eq!(&dst[..len], &src[..len]);
        }
    }

    #[cfg(CONFIG_MMU)]
    #[test]
    fn check_zeroed_user_matches_byte_model_across_alignment_windows() {
        const SIZE: usize = 128;
        const ZERO_START: usize = SIZE / 4;
        const ZERO_END: usize = SIZE - ZERO_START;

        let Some(user) = map_user_memory(TEST_LEN) else {
            assert!(false);
            return;
        };
        let mut data = [0u8; SIZE];

        for i in (1..ZERO_START).step_by(2) {
            data[i] = 0xff;
        }
        for i in (ZERO_END..SIZE).step_by(2) {
            data[i] = 0xff;
        }
        copy_kernel_data_to_user(user, &data);

        for start in 0..=SIZE {
            for end in start..=SIZE {
                let len = end - start;
                let expected = data[start..end].iter().all(|byte| *byte == 0) as c_int;

                // SAFETY: `user + start` lies inside the valid mapping and
                // `len` bytes remain within it. KUnit compares the exact
                // tri-state value; valid memory must never produce -EFAULT.
                let actual = unsafe { check_zeroed_user((user + start) as *const c_void, len) };
                assert_eq!(actual, expected);
            }
        }
    }

    #[cfg(CONFIG_MMU)]
    #[test]
    fn check_zeroed_user_zero_length_and_edge_offsets() {
        let Some(user) = map_user_memory(TEST_LEN) else {
            assert!(false);
            return;
        };
        copy_kernel_data_to_user(user, &[0u8; TEST_LEN]);

        for offset in 0..(2 * core::mem::size_of::<c_ulong>() + 1) {
            // SAFETY: zero length is defined to return 1 without accessing the
            // user address, even when the address is unaligned.
            assert_eq!(
                unsafe { check_zeroed_user((user + offset) as *const c_void, 0) },
                1
            );

            for len in 1..=(3 * core::mem::size_of::<c_ulong>() + 1) {
                // SAFETY: the mapping is zero-filled and large enough for all
                // generated offset/length pairs.
                assert_eq!(
                    unsafe { check_zeroed_user((user + offset) as *const c_void, len) },
                    1
                );
            }
        }
    }
}
