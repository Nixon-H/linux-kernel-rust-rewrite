// SPDX-License-Identifier: GPL-2.0

//! Rust implementation of Linux's argv-string splitting helper.
//!
//! The ABI and allocation layout intentionally remain the upstream layout: the public argv pointer
//! is one pointer slot after the start of the pointer-array allocation, and that hidden slot owns
//! the copied string storage. `argv_free` depends on that layout. Unsafe code is confined to C
//! string/vector pointer manipulation and kernel memory allocation. No C fallback implementation
//! or C export shim is used.

use kernel::bindings;
use kernel::ffi::{c_char, c_void};
use kernel::prelude::*;

#[inline]
fn is_kernel_space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c)
}

unsafe fn cstr_len(mut cursor: *const u8) -> usize {
    let mut len = 0usize;
    // SAFETY: callers provide a valid NUL-terminated string under the upstream C-string contract.
    unsafe {
        while *cursor != 0 {
            len += 1;
            cursor = cursor.add(1);
        }
    }
    len
}

fn count_argc(bytes: &[u8]) -> i32 {
    let mut count = 0i32;
    let mut was_space = true;
    for &byte in bytes {
        if is_kernel_space(byte) {
            was_space = true;
        } else if was_space {
            was_space = false;
            count += 1;
        }
    }
    count
}

/// Free an argv vector returned by [`argv_split`].
///
/// # Safety
///
/// `argv` must be a live vector returned by [`argv_split`] and must not have already been freed.
#[export]
pub unsafe extern "C" fn argv_free(argv: *mut *mut c_char) {
    if argv.is_null() {
        return;
    }

    // SAFETY: the upstream allocation layout places the string-storage pointer immediately before
    // the public vector base. Both allocations were created by `argv_split` and ownership is
    // transferred to this function by the caller.
    unsafe {
        let allocation = argv.sub(1);
        bindings::kfree((*allocation).cast::<c_void>());
        bindings::kfree(allocation.cast::<c_void>());
    }
}

/// Split a string at whitespace, returning an argv-like vector.
///
/// The implementation deliberately copies the input before tokenising it, preserving the upstream
/// behaviour for strings that may be concurrently altered through sysctl/userspace activity. The
/// returned vector is NULL-terminated and must eventually be freed with [`argv_free`].
///
/// # Safety
///
/// `str` must point to a valid NUL-terminated string while it is copied. `argcp`, when non-null,
/// must be valid for write. The returned allocation is owned by the caller.
#[export]
pub unsafe extern "C" fn argv_split(
    gfp: bindings::gfp_t,
    str_: *const c_char,
    argcp: *mut i32,
) -> *mut *mut c_char {
    if str_.is_null() {
        return core::ptr::null_mut();
    }

    // SAFETY: `str_` is a valid NUL-terminated string under the caller contract. `kstrndup`
    // performs one bounded copy and returns independently owned kernel memory on success.
    let argv_str =
        unsafe { bindings::kstrndup(str_, bindings::KMALLOC_MAX_SIZE as usize - 1, gfp) };
    if argv_str.is_null() {
        return core::ptr::null_mut();
    }

    // SAFETY: `argv_str` is the NUL-terminated allocation returned above.
    let len = unsafe { cstr_len(argv_str.cast::<u8>()) };
    // SAFETY: the copied string is valid for `len` non-NUL bytes and is not mutated during counting.
    let copied = unsafe { core::slice::from_raw_parts(argv_str.cast::<u8>(), len) };
    let argc = count_argc(copied);

    let Some(elements) = (argc as usize)
        .checked_add(2)
        .and_then(|n| n.checked_mul(core::mem::size_of::<*mut c_char>()))
    else {
        // SAFETY: `argv_str` is owned by this function and has not escaped.
        unsafe { bindings::kfree(argv_str.cast::<c_void>()) };
        return core::ptr::null_mut();
    };

    // SAFETY: allocation size was checked above. On success the allocation is valid for the
    // complete pointer-vector allocation. Passing through `gfp` preserves the upstream caller's
    // allocation context contract.
    let allocation = unsafe { bindings::__kmalloc_noprof(elements, gfp) };
    if allocation.is_null() {
        // SAFETY: `argv_str` is owned by this function and has not escaped.
        unsafe { bindings::kfree(argv_str.cast::<c_void>()) };
        return core::ptr::null_mut();
    }
    let base = allocation.cast::<*mut c_char>();

    // SAFETY: `base` is valid for `argc + 2` pointer slots. Slot zero is hidden string ownership;
    // slots one through argc are argument pointers, followed by the NULL terminator. The copied
    // string is valid for mutation for `len` bytes and remains owned by the vector allocation.
    unsafe {
        *base = argv_str;
        let argv_ret = base.add(1);
        let mut was_space = true;
        let mut output = 0usize;
        for index in 0..len {
            let byte = *argv_str.cast::<u8>().add(index);
            if is_kernel_space(byte) {
                *argv_str.cast::<u8>().add(index) = 0;
                was_space = true;
            } else if was_space {
                was_space = false;
                *argv_ret.add(output) = argv_str.add(index);
                output += 1;
            }
        }
        *argv_ret.add(argc as usize) = core::ptr::null_mut();

        if !argcp.is_null() {
            *argcp = argc;
        }
        argv_ret
    }
}

kernel::export_c_symbol!(argv_free);
kernel::export_c_symbol!(argv_split);

struct ArgvSplitModule;

impl kernel::Module for ArgvSplitModule {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(Self)
    }
}

module! {
    type: ArgvSplitModule,
    name: "argv_split",
    authors: ["Linux kernel contributors", "Linux Rust migration contributors"],
    description: "argv-like string splitting implemented in Rust",
    license: "GPL",
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(argv_split_rust)]
mod tests {
    use super::*;

    unsafe fn expect_cstr(ptr: *const c_char, expected: &[u8]) {
        assert!(!ptr.is_null());
        for (index, &byte) in expected.iter().enumerate() {
            // SAFETY: the test vector is known to point inside the live copied string allocation.
            assert_eq!(unsafe { *ptr.cast::<u8>().add(index) }, byte);
        }
        // SAFETY: same live allocation; the byte after the expected text must be the terminator.
        assert_eq!(unsafe { *ptr.cast::<u8>().add(expected.len()) }, 0);
    }

    #[test]
    fn splits_whitespace_and_preserves_source() {
        let input = b"  alpha beta\t gamma  \0";
        let mut argc = -1i32;
        let argv = unsafe { argv_split(bindings::GFP_KERNEL, input.as_ptr().cast(), &mut argc) };
        assert!(!argv.is_null());
        assert_eq!(argc, 3);
        unsafe {
            expect_cstr(*argv.add(0), b"alpha");
            expect_cstr(*argv.add(1), b"beta");
            expect_cstr(*argv.add(2), b"gamma");
            assert!((*argv.add(3)).is_null());
            argv_free(argv);
        }
        assert_eq!(&input[..], b"  alpha beta\t gamma  \0");
    }

    #[test]
    fn empty_and_whitespace_only_inputs_return_empty_vectors() {
        for input in [b"\0".as_slice(), b" \t\n\r\x0b\x0c \0".as_slice()] {
            let mut argc = -1i32;
            let argv =
                unsafe { argv_split(bindings::GFP_KERNEL, input.as_ptr().cast(), &mut argc) };
            assert!(!argv.is_null());
            assert_eq!(argc, 0);
            unsafe {
                assert!((*argv).is_null());
                argv_free(argv);
            }
        }
    }

    #[test]
    fn null_argcp_is_accepted_and_hidden_layout_is_preserved() {
        let input = b"one two\0";
        let argv = unsafe {
            argv_split(
                bindings::GFP_KERNEL,
                input.as_ptr().cast(),
                core::ptr::null_mut(),
            )
        };
        assert!(!argv.is_null());
        unsafe {
            expect_cstr(*argv.add(0), b"one");
            expect_cstr(*argv.add(1), b"two");
            assert!((*argv.add(2)).is_null());

            let hidden = argv.sub(1);
            let storage = *hidden;
            assert!(!storage.is_null());
            let first = *argv.add(0);
            let second = *argv.add(1);
            assert!(first >= storage);
            assert!(second >= storage);
            argv_free(argv);
        }
    }
}
