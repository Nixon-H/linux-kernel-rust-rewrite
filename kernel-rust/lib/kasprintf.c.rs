// SPDX-License-Identifier: GPL-2.0

//! Rust implementation of Linux's `kasprintf` family.
//!
//! The implementation preserves the upstream two-pass `vsnprintf` sizing algorithm, including the
//! unsigned `int` conversions and wrapping `first + 1` arithmetic, allocation failure behavior, the
//! mismatch `WARN`, and the two `kvasprintf_const` fast paths. `core::ffi::VaList` is the stable,
//! ABI-compatible representation of C `va_list` in the kernel's Rust 1.100 toolchain. Kernel
//! primitives that are macros or variadic consumers (`kmalloc_track_caller`, `WARN`, and
//! `vsnprintf`) are isolated as exact primitive bindings; there is no C fallback implementation and
//! no C export shim.

use core::ffi::VaList;
use kernel::bindings;
use kernel::ffi::{c_char, c_int};
use kernel::prelude::*;

// `vsnprintf` consumes a platform `va_list`. Bindgen exposes the target-specific lowered type,
// whereas `core::ffi::VaList` is defined to have the platform C `va_list` ABI. Declare only this
// primitive here, as in the validated `seq_buf` migration; no C formatting implementation is used.
unsafe extern "C" {
    #[link_name = "vsnprintf"]
    fn kernel_vsnprintf(
        buf: *mut c_char,
        size: usize,
        fmt: *const c_char,
        args: VaList<'_>,
    ) -> c_int;
}

/// Allocate and format a string using a caller-owned kernel printf argument list.
///
/// This is the upstream simplified `asprintf`: measure with `vsnprintf(NULL, 0, ...)` using a
/// copy of the argument cursor, allocate `first + 1` bytes with `kmalloc_track_caller`, then format
/// again with the original cursor. The returned allocation is owned by the caller and is released
/// with `kfree`.
///
/// # Safety
///
/// `fmt` must be a valid NUL-terminated kernel printf format string and `args` must contain
/// exactly the arguments required by that format string. The GFP mask must be valid for the
/// caller's context. The caller owns the returned allocation.
#[no_mangle]
pub unsafe extern "C" fn kvasprintf(
    gfp: bindings::gfp_t,
    fmt: *const c_char,
    args: VaList<'_>,
) -> *mut c_char {
    // `VaList::clone` is `va_copy`. Moving the copy into `vsnprintf` is the Rust ownership model
    // for a consumed C `va_list`; the original `args` cursor remains available for the second pass.
    let copied_args = args.clone();
    // SAFETY: `fmt` and the copied cursor satisfy the kernel printf contract. A null output buffer
    // with size zero is the upstream measurement idiom.
    let first = unsafe { kernel_vsnprintf(core::ptr::null_mut(), 0, fmt, copied_args) } as u32;

    // C performs this addition in `unsigned int` before converting to `size_t`; preserve the wrap
    // exactly even though the kernel's current `vsnprintf` contract normally returns nonnegative
    // `int` values bounded by `INT_MAX`.
    let bytes = first.wrapping_add(1) as usize;

    // SAFETY: the helper invokes the kernel's exact `kmalloc_track_caller` allocation primitive
    // for `bytes` bytes with the caller-provided GFP mask. The returned pointer is checked before
    // use and ownership is either returned to the caller or absent on failure.
    let allocation = unsafe { bindings::kmalloc_track_caller(bytes, gfp) };
    let p = allocation.cast::<c_char>();
    if p.is_null() {
        return core::ptr::null_mut();
    }

    // SAFETY: `p` is valid for `bytes` bytes, and `fmt` plus the original cursor satisfy the
    // kernel printf contract. This is the second and final use of `args`, matching upstream.
    let second = unsafe { kernel_vsnprintf(p, bytes, fmt, args) } as u32;

    // SAFETY: the helper only invokes the kernel's exact `WARN` diagnostic primitive. `fmt` is
    // still a valid C string because the caller contract covers the whole function. The boolean
    // return value is intentionally ignored, as in upstream.
    let _ = unsafe { bindings::kvasprintf_warn_mismatch(first != second, first, second, fmt) };

    p
}

kernel::export_c_symbol!(kvasprintf);

/// Conditionally duplicate or format a string using a caller-owned kernel printf argument list.
///
/// Formats containing no `%` byte and the exact format `"%s"` use `kstrdup_const`, preserving the
/// upstream rodata optimization. All other formats use [`kvasprintf`]. The result must be released
/// with `kfree_const`.
///
/// # Safety
///
/// `fmt` must be a valid NUL-terminated kernel printf format string and `args` must contain the
/// arguments required by it. For the exact `"%s"` format the next variadic argument must be a
/// valid NUL-terminated `const char *`. The GFP mask must be valid for the caller's context.
#[no_mangle]
pub unsafe extern "C" fn kvasprintf_const(
    gfp: bindings::gfp_t,
    fmt: *const c_char,
    mut args: VaList<'_>,
) -> *const c_char {
    // SAFETY: `fmt` is a valid NUL-terminated C string under the caller contract. `strchr` is the
    // exact kernel byte-search primitive used upstream; `%` has the same value as a C int.
    let percent = unsafe { bindings::strchr(fmt, b'%' as c_int) };
    if percent.is_null() {
        // SAFETY: `fmt` is valid for `kstrdup_const`; ownership/rodata classification is the
        // exact upstream primitive's responsibility.
        return unsafe { bindings::kstrdup_const(fmt, gfp) };
    }

    // SAFETY: both strings are valid and NUL-terminated. The literal is static.
    if unsafe { bindings::strcmp(fmt, b"%s\0".as_ptr().cast::<c_char>()) } == 0 {
        // SAFETY: the caller contract requires the sole variadic argument to be a `const char *`.
        // `next_arg` is the Rust equivalent of `va_arg` and advances this local cursor exactly once.
        let string = unsafe { args.next_arg::<*const c_char>() };
        // SAFETY: the argument contract makes `string` valid for `kstrdup_const`.
        return unsafe { bindings::kstrdup_const(string, gfp) };
    }

    // SAFETY: the cursor has not been consumed on this path, so `kvasprintf` observes the caller's
    // argument sequence exactly as upstream does when forwarding `ap`.
    unsafe { kvasprintf(gfp, fmt, args) }
}

kernel::export_c_symbol!(kvasprintf_const);

/// Allocate and format a string from variadic arguments.
///
/// The returned allocation is owned by the caller and must eventually be released with `kfree`.
///
/// # Safety
///
/// `fmt` must be a valid NUL-terminated kernel printf format string and all variadic arguments
/// must match that format. The GFP mask must be valid for the caller's context.
#[export]
pub unsafe extern "C" fn kasprintf(
    gfp: bindings::gfp_t,
    fmt: *const c_char,
    args: ...
) -> *mut c_char {
    // SAFETY: the initialized variadic cursor is forwarded without consuming arguments here, so
    // `kvasprintf` and `vsnprintf` observe exactly the caller's argument sequence.
    unsafe { kvasprintf(gfp, fmt, args) }
}

kernel::export_c_symbol!(kasprintf);

struct KasprintfModule;

impl kernel::Module for KasprintfModule {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(Self)
    }
}

module! {
    type: KasprintfModule,
    name: "kasprintf",
    authors: ["Linux kernel contributors", "Linux Rust migration contributors"],
    description: "kasprintf allocation/string formatting helpers implemented in Rust",
    license: "GPL",
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(kasprintf_rust)]
mod tests {
    use super::*;
    use kernel::ffi::{c_uint, c_void};

    unsafe fn expect_cstr(text: *const c_char, expected: &[u8]) {
        assert!(!text.is_null());
        for (index, &byte) in expected.iter().enumerate() {
            // SAFETY: successful test allocations contain the expected bytes and remain live here.
            assert_eq!(unsafe { *text.cast::<u8>().add(index) }, byte);
        }
        // SAFETY: successful test allocations are NUL-terminated immediately after the expectation.
        assert_eq!(unsafe { *text.cast::<u8>().add(expected.len()) }, 0);
    }

    unsafe extern "C" fn forward_kvasprintf(
        gfp: bindings::gfp_t,
        fmt: *const c_char,
        args: ...
    ) -> *mut c_char {
        // SAFETY: the test forwards arguments matching `fmt` without consuming them first.
        unsafe { kvasprintf(gfp, fmt, args) }
    }

    unsafe extern "C" fn forward_kvasprintf_const(
        gfp: bindings::gfp_t,
        fmt: *const c_char,
        args: ...
    ) -> *const c_char {
        // SAFETY: the test forwards arguments matching `fmt` without consuming them first.
        unsafe { kvasprintf_const(gfp, fmt, args) }
    }

    #[test]
    fn kasprintf_formats_and_nul_terminates() {
        let result = unsafe {
            kasprintf(
                bindings::GFP_KERNEL,
                b"%s=%d/%u\0".as_ptr().cast::<c_char>(),
                b"answer\0".as_ptr().cast::<c_char>(),
                -42 as c_int,
                42 as c_uint,
            )
        };

        assert!(!result.is_null());
        unsafe { expect_cstr(result, b"answer=-42/42") };
        // SAFETY: `result` is a live kmalloc allocation returned by `kasprintf`.
        unsafe { bindings::kfree(result.cast::<c_void>()) };
    }

    #[test]
    fn empty_format_allocates_one_nul_byte() {
        let result = unsafe { kasprintf(bindings::GFP_KERNEL, b"\0".as_ptr().cast::<c_char>()) };

        assert!(!result.is_null());
        unsafe { expect_cstr(result, b"") };
        // SAFETY: `result` is a live kmalloc allocation returned by `kasprintf`.
        unsafe { bindings::kfree(result.cast::<c_void>()) };
    }

    #[test]
    fn forwarded_va_list_survives_measurement_and_formatting_passes() {
        let result = unsafe {
            forward_kvasprintf(
                bindings::GFP_KERNEL,
                b"%s:%u\0".as_ptr().cast::<c_char>(),
                b"copy\0".as_ptr().cast::<c_char>(),
                7 as c_uint,
            )
        };

        assert!(!result.is_null());
        unsafe { expect_cstr(result, b"copy:7") };
        // SAFETY: `result` is a live kmalloc allocation returned by `kvasprintf`.
        unsafe { bindings::kfree(result.cast::<c_void>()) };
    }

    #[test]
    fn const_no_percent_rodata_returns_original_pointer() {
        let fmt = b"plain-rodata\0".as_ptr().cast::<c_char>();
        let result = unsafe { forward_kvasprintf_const(bindings::GFP_KERNEL, fmt) };

        assert_eq!(result, fmt);
        unsafe { expect_cstr(result, b"plain-rodata") };
        // SAFETY: rodata is accepted by `kfree_const`, which is the required release primitive.
        unsafe { bindings::kfree_const(result.cast::<c_void>()) };
    }

    #[test]
    fn const_no_percent_writable_format_is_duplicated() {
        let mut fmt_storage = *b"plain-writable\0";
        // SAFETY: the byte is inside the live local array. The volatile write prevents constant
        // promotion so this test exercises the non-rodata duplication path.
        unsafe { core::ptr::write_volatile(&mut fmt_storage[0], b'p') };
        let fmt = fmt_storage.as_ptr().cast::<c_char>();
        let result = unsafe { forward_kvasprintf_const(bindings::GFP_KERNEL, fmt) };

        assert!(!result.is_null());
        assert_ne!(result, fmt);
        unsafe { expect_cstr(result, b"plain-writable") };
        // SAFETY: a writable input is duplicated, so the result is owned and released const-aware.
        unsafe { bindings::kfree_const(result.cast::<c_void>()) };
    }

    #[test]
    fn const_exact_percent_s_rodata_returns_argument_pointer() {
        let string = b"argument-rodata\0".as_ptr().cast::<c_char>();
        let result = unsafe {
            forward_kvasprintf_const(
                bindings::GFP_KERNEL,
                b"%s\0".as_ptr().cast::<c_char>(),
                string,
            )
        };

        assert_eq!(result, string);
        unsafe { expect_cstr(result, b"argument-rodata") };
        // SAFETY: rodata is accepted by `kfree_const`, which is the required release primitive.
        unsafe { bindings::kfree_const(result.cast::<c_void>()) };
    }

    #[test]
    fn const_exact_percent_s_writable_argument_is_duplicated() {
        let mut string_storage = *b"argument-writable\0";
        // SAFETY: the byte is inside the live local array. The volatile write prevents constant
        // promotion so this test exercises the non-rodata duplication path.
        unsafe { core::ptr::write_volatile(&mut string_storage[0], b'a') };
        let string = string_storage.as_ptr().cast::<c_char>();
        let result = unsafe {
            forward_kvasprintf_const(
                bindings::GFP_KERNEL,
                b"%s\0".as_ptr().cast::<c_char>(),
                string,
            )
        };

        assert!(!result.is_null());
        assert_ne!(result, string);
        unsafe { expect_cstr(result, b"argument-writable") };
        // SAFETY: the duplicated result is owned and released const-aware.
        unsafe { bindings::kfree_const(result.cast::<c_void>()) };
    }

    #[test]
    fn const_other_percent_format_uses_full_formatter() {
        let result = unsafe {
            forward_kvasprintf_const(
                bindings::GFP_KERNEL,
                b"%%%s=%x\0".as_ptr().cast::<c_char>(),
                b"x\0".as_ptr().cast::<c_char>(),
                0x2a as c_uint,
            )
        };

        assert!(!result.is_null());
        unsafe { expect_cstr(result, b"%x=2a") };
        // SAFETY: this path comes from `kvasprintf`/kmalloc; `kfree_const` is also correct for it.
        unsafe { bindings::kfree_const(result.cast::<c_void>()) };
    }
}
