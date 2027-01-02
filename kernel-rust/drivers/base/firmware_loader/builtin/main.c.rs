// SPDX-License-Identifier: GPL-2.0

//! Genuine source-level Rust port of Linux 7.3.7
//! `drivers/base/firmware_loader/builtin/main.c`.
//!
//! Upstream guards the entire translation unit with `CONFIG_FW_LOADER`; the
//! baseline migration configuration leaves it unset, so the compiled object is
//! empty exactly like the C oracle.

#[cfg(CONFIG_FW_LOADER)]
mod builtin {
    use core::ffi::{c_char, c_int, c_void};
    use core::ptr;
    use kernel::bindings;
    use kernel::prelude::*;

    #[repr(C)]
    struct BuiltinFw {
        name: *mut c_char,
        data: *mut c_void,
        size: usize,
    }

    extern "C" {
        static mut __start_builtin_fw: BuiltinFw;
        static mut __end_builtin_fw: BuiltinFw;
        fn memcpy(dst: *mut c_void, src: *const c_void, n: usize) -> *mut c_void;
        fn strcmp(s1: *const c_char, s2: *const c_char) -> c_int;
    }

    unsafe fn fw_copy_to_prealloc_buf(
        fw: *mut bindings::firmware,
        buf: *mut c_void,
        size: usize,
    ) -> bool {
        if buf.is_null() {
            return true;
        }
        // SAFETY: fw and buf are caller-provided valid firmware buffers.
        unsafe {
            if size < (*fw).size {
                return false;
            }
            memcpy(buf, (*fw).data, (*fw).size);
        }
        true
    }

    /// Upstream `bool firmware_request_builtin(struct firmware *fw, const char *name)`.
    ///
    /// # Safety
    ///
    /// `fw` and `name` must be valid.
    #[export]
    pub unsafe extern "C" fn firmware_request_builtin(
        fw: *mut bindings::firmware,
        name: *const c_char,
    ) -> bool {
        if fw.is_null() {
            return false;
        }
        // SAFETY: iterates the linker-provided builtin firmware table.
        unsafe {
            let mut b_fw = ptr::addr_of_mut!(__start_builtin_fw);
            let end = ptr::addr_of_mut!(__end_builtin_fw);
            while b_fw != end {
                if strcmp(name, (*b_fw).name) == 0 {
                    if (*b_fw).size == 0 {
                        return false;
                    }
                    (*fw).size = (*b_fw).size;
                    (*fw).data = (*b_fw).data.cast();
                    return true;
                }
                b_fw = b_fw.add(1);
            }
        }
        false
    }

    /// Upstream `bool firmware_request_builtin_buf(...)`.
    ///
    /// # Safety
    ///
    /// All pointers must be valid per the firmware loader contract.
    #[export]
    pub unsafe extern "C" fn firmware_request_builtin_buf(
        fw: *mut bindings::firmware,
        name: *const c_char,
        buf: *mut c_void,
        size: usize,
    ) -> bool {
        // SAFETY: forwards to upstream helpers with caller-valid pointers.
        unsafe {
            if !firmware_request_builtin(fw, name) {
                return false;
            }
            fw_copy_to_prealloc_buf(fw, buf, size)
        }
    }

    /// Upstream `bool firmware_is_builtin(const struct firmware *fw)`.
    ///
    /// # Safety
    ///
    /// `fw` must be a valid firmware pointer.
    #[export]
    pub unsafe extern "C" fn firmware_is_builtin(fw: *const bindings::firmware) -> bool {
        // SAFETY: iterates the linker-provided builtin firmware table.
        unsafe {
            let mut b_fw = ptr::addr_of_mut!(__start_builtin_fw);
            let end = ptr::addr_of_mut!(__end_builtin_fw);
            while b_fw != end {
                if (*fw).data == (*b_fw).data {
                    return true;
                }
                b_fw = b_fw.add(1);
            }
        }
        false
    }
}
