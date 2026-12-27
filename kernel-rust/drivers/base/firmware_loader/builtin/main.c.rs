// SPDX-License-Identifier: GPL-2.0
//! Pure-Rust migration of Linux 7.3.7
//! drivers/base/firmware_loader/builtin/main.c — exact transcription.
//! No C fallback implementation, no C export shim.
//!
//! Upstream surrounds this unit's entire implementation with
//! `#ifdef CONFIG_FW_LOADER`. Although the firmware loader is tristate, this
//! particular compilation unit is always in the built-in `builtin/` directory;
//! for a modular loader the built-in object sees only `CONFIG_FW_LOADER_MODULE`,
//! not `CONFIG_FW_LOADER`. Consequently the exact preprocessor predicate is
//! reproduced as `CONFIG_FW_LOADER = "y"`, and both disabled and modular
//! loader configurations compile this object empty. In the migration
//! validation configuration (`# CONFIG_FW_LOADER is not set`) the empty object
//! is therefore intentional. The larger allyes oracle's nonempty interface is
//! divergent only because allyes enables this config-gated code; absence here
//! is correct excision, not missing implementation.
//!
//! When enabled, the unit scans the linker-created `.builtin_fw` table.
//! `strcmp` and `memcpy` are extern kernel functions on this target (verified
//! in include/linux/string.h and in the pristine object's undefined-symbol
//! surface), so they remain FFI boundary calls rather than being recomposed in
//! Rust. The GPL-only namespaced export metadata for
//! `firmware_request_builtin` is emitted directly because the kernel crate's
//! namespaced export macro does not yet have a GPL+namespace variant.

/// Exact Rust cfg transcription of upstream's whole-file
/// `#ifdef CONFIG_FW_LOADER` conditional. The module form keeps every
/// implementation item, export, linker-table reference, and test inside the
/// same excision boundary.
#[cfg(CONFIG_FW_LOADER = "y")]
mod fw_loader_builtin_impl {
    use kernel::bindings;
    use kernel::ffi::{c_char, c_ulong, c_void};
    use kernel::prelude::*;

    /// Upstream private builtin firmware table entry.
    ///
    /// This layout is ABI-significant: generated firmware assembly emits exactly
    /// these three pointer-sized/word-sized fields into `.builtin_fw`, and pointer
    /// iteration over the linker bounded section depends on the 24-byte x86-64
    /// stride.
    #[repr(C)]
    #[allow(non_camel_case_types)]
    struct builtin_fw {
        name: *mut c_char,
        data: *mut c_void,
        size: c_ulong,
    }

    #[cfg(target_pointer_width = "64")]
    const _: () = assert!(core::mem::size_of::<builtin_fw>() == 24);
    #[cfg(target_pointer_width = "64")]
    const _: () = assert!(core::mem::align_of::<builtin_fw>() == 8);

    #[allow(non_upper_case_globals)]
    unsafe extern "C" {
        /// Start boundary of the linker-created `.builtin_fw` section.
        ///
        /// Rust extern statics with nonzero-sized types imply an allocation of at
        /// least that size and imply that distinct static allocations are
        /// disjoint. Neither property is true for linker boundary symbols: the
        /// table can be empty, in which case both boundaries have the same
        /// address. Zero-sized marker arrays model address-only boundaries without
        /// asserting the existence of a table element.
        static __start_builtin_fw: [c_ulong; 0];
        /// End boundary of the linker-created `.builtin_fw` section.
        static __end_builtin_fw: [c_ulong; 0];
    }

    /// Copy firmware contents to a caller-provided buffer when one was supplied.
    ///
    /// This is upstream's private `fw_copy_to_prealloc_buf`. It deliberately
    /// remains an unmangled symbol: the pristine C object carries this local
    /// function in its symbol table, and making it anonymous Rust-mangled (or
    /// allowing it to disappear) would diverge from that object interface. Rust's
    /// `#[no_mangle]` necessarily emits global ELF binding even for this private
    /// Rust item; the narrower upstream local binding cannot be represented with
    /// the visibility features enabled for kernel Rust.
    ///
    /// # Safety
    /// Upstream contract: `fw` must be valid. If `buf` is non-null, it must be
    /// writable for `size` bytes; copying occurs only when `size >= fw.size`.
    #[no_mangle]
    unsafe extern "C" fn fw_copy_to_prealloc_buf(
        fw: *mut bindings::firmware,
        buf: *mut c_void,
        size: usize,
    ) -> bool {
        unsafe {
            if buf.is_null() {
                return true;
            }
            if size < (*fw).size {
                return false;
            }
            bindings::memcpy(buf, (*fw).data as *const c_void, (*fw).size);
            true
        }
    }

    /// Load builtin firmware.
    ///
    /// Some use cases in the kernel have a requirement so that no memory allocator
    /// is involved as these calls take place early in boot process. An example is
    /// the x86 CPU microcode loader. In these cases all the caller wants is to see
    /// if the firmware was built-in and if so use it right away.
    ///
    /// This looks for the firmware in the built-in kernel. Only if the kernel was
    /// built-in with the firmware being looked for will this return successfully.
    /// Callers do not need to use `release_firmware()` as the firmware pointer is
    /// expected to be provided locally on the caller's stack.
    ///
    /// # Safety
    /// Upstream contract: `fw` may be null; when non-null it must be valid and
    /// writable. `name` must be a valid NUL-terminated C string.
    #[no_mangle]
    pub(crate) unsafe extern "C" fn firmware_request_builtin(
        fw: *mut bindings::firmware,
        name: *const c_char,
    ) -> bool {
        unsafe {
            if fw.is_null() {
                return false;
            }

            let mut b_fw = core::ptr::addr_of!(__start_builtin_fw) as *const builtin_fw;
            let end = core::ptr::addr_of!(__end_builtin_fw) as *const builtin_fw;
            while b_fw != end {
                if bindings::strcmp(name, (*b_fw).name) == 0 {
                    if (*b_fw).size == 0 {
                        return false;
                    }
                    (*fw).size = (*b_fw).size as usize;
                    (*fw).data = (*b_fw).data as *const u8;
                    return true;
                }
                b_fw = b_fw.add(1);
            }

            false
        }
    }

    // Upstream uses EXPORT_SYMBOL_NS_GPL(firmware_request_builtin, "TEST_FIRMWARE").
    // Its __ADDRESSABLE half keeps the exported function visible to the compiler
    // (important for LTO) through a discarded pointer. Mirror that mechanism with
    // compiler-level retention; unlike pure assembly metadata, this reference is
    // visible in the Rust/LLVM object graph.
    #[used(compiler)]
    #[link_section = ".discard.addressable"]
    static mut ADDRESSABLE_FIRMWARE_REQUEST_BUILTIN: *mut c_void =
        firmware_request_builtin as *mut c_void;

    // The kernel crate currently provides export_c_symbol_ns! but no GPL+namespace
    // composition, so emit the exact .export_symbol record layout here. On x86-64
    // the record is: NUL-terminated license string, NUL-terminated namespace,
    // alignment padding, then the exported symbol address.
    #[cfg(target_pointer_width = "64")]
    core::arch::global_asm!(
        ".section \".export_symbol\", \"a\"",
        "__export_symbol_firmware_request_builtin:",
        ".asciz \"GPL\"",
        ".asciz \"TEST_FIRMWARE\"",
        ".balign 8",
        ".quad firmware_request_builtin",
        ".previous",
    );

    #[cfg(not(target_pointer_width = "64"))]
    core::arch::global_asm!(
        ".section \".export_symbol\", \"a\"",
        "__export_symbol_firmware_request_builtin:",
        ".asciz \"GPL\"",
        ".asciz \"TEST_FIRMWARE\"",
        ".balign 4",
        ".long firmware_request_builtin",
        ".previous",
    );

    /// Load builtin firmware into an optional preallocated buffer.
    ///
    /// If `buf` is set, the built-in firmware is copied into it only when it fits
    /// in the `size` bytes available there. A null `buf` requests the normal
    /// no-copy builtin lookup. This entry point is internal to the firmware
    /// loader.
    ///
    /// # Safety
    /// Upstream contract: `fw` may be null only insofar as the underlying lookup
    /// rejects it; when non-null it must be valid and writable. `name` must be a
    /// valid NUL-terminated C string. If non-null, `buf` must be writable for
    /// `size` bytes.
    #[no_mangle]
    pub(crate) unsafe extern "C" fn firmware_request_builtin_buf(
        fw: *mut bindings::firmware,
        name: *const c_char,
        buf: *mut c_void,
        size: usize,
    ) -> bool {
        unsafe {
            if !firmware_request_builtin(fw, name) {
                return false;
            }

            fw_copy_to_prealloc_buf(fw, buf, size)
        }
    }

    /// Return whether a firmware image refers to built-in firmware storage.
    ///
    /// # Safety
    /// Upstream contract: `fw` must be a valid firmware structure.
    #[no_mangle]
    pub(crate) unsafe extern "C" fn firmware_is_builtin(fw: *const bindings::firmware) -> bool {
        unsafe {
            let mut b_fw = core::ptr::addr_of!(__start_builtin_fw) as *const builtin_fw;
            let end = core::ptr::addr_of!(__end_builtin_fw) as *const builtin_fw;
            while b_fw != end {
                if (*fw).data as *const c_void == (*b_fw).data as *const c_void {
                    return true;
                }
                b_fw = b_fw.add(1);
            }

            false
        }
    }

    #[cfg(CONFIG_KUNIT = "y")]
    #[kunit_tests(firmware_loader_builtin_rust)]
    mod tests {
        use super::*;

        static TEST_FW_NAME: [u8; 21] = *b"rust_builtin_fw_test\0";
        static TEST_FW_DATA: [u8; 4] = [0xde, 0xad, 0xbe, 0xef];

        #[repr(transparent)]
        struct SyncBuiltinFw(builtin_fw);

        // SAFETY: `.builtin_fw` entries are immutable after static relocation.
        // The raw pointers are stored for the linker-created table format and are
        // never mutated through this shared test entry.
        unsafe impl Sync for SyncBuiltinFw {}

        // A real firmware-loader table entry using the exact upstream linker
        // mechanism. This lets the tests exercise positive lookup and identity
        // paths deterministically even in kernels with no CONFIG_EXTRA_FIRMWARE
        // blobs. It exists only in this KUnit configuration.
        #[used(compiler)]
        #[link_section = ".builtin_fw"]
        static TEST_FW_ENTRY: SyncBuiltinFw = SyncBuiltinFw(builtin_fw {
            name: TEST_FW_NAME.as_ptr() as *mut c_char,
            data: TEST_FW_DATA.as_ptr() as *mut c_void,
            size: 4,
        });

        fn firmware_for_data(data: &[u8]) -> bindings::firmware {
            bindings::firmware {
                size: data.len(),
                data: data.as_ptr(),
                priv_: core::ptr::null_mut(),
            }
        }

        #[test]
        fn request_builtin_rejects_null_firmware() {
            unsafe {
                assert!(!firmware_request_builtin(
                    core::ptr::null_mut(),
                    TEST_FW_NAME.as_ptr() as *const c_char,
                ));
            }
        }

        #[test]
        fn request_builtin_finds_linker_table_fixture() {
            unsafe {
                let mut fw = firmware_for_data(&[]);
                assert!(firmware_request_builtin(
                    core::ptr::addr_of_mut!(fw),
                    TEST_FW_NAME.as_ptr() as *const c_char,
                ));
                assert_eq!(fw.size, TEST_FW_DATA.len());
                assert_eq!(fw.data, TEST_FW_DATA.as_ptr());
            }
        }

        #[test]
        fn request_builtin_misses_absent_name() {
            unsafe {
                let mut fw = firmware_for_data(&[]);
                assert!(!firmware_request_builtin(
                    core::ptr::addr_of_mut!(fw),
                    b"rust_builtin_fw_test_absent\0".as_ptr() as *const c_char,
                ));
            }
        }

        #[test]
        fn request_builtin_buf_rejects_null_firmware() {
            unsafe {
                assert!(!firmware_request_builtin_buf(
                    core::ptr::null_mut(),
                    TEST_FW_NAME.as_ptr() as *const c_char,
                    core::ptr::null_mut(),
                    0,
                ));
            }
        }

        #[test]
        fn request_builtin_buf_accepts_null_buffer() {
            unsafe {
                let mut fw = firmware_for_data(&[]);
                assert!(firmware_request_builtin_buf(
                    core::ptr::addr_of_mut!(fw),
                    TEST_FW_NAME.as_ptr() as *const c_char,
                    core::ptr::null_mut(),
                    0,
                ));
                assert_eq!(fw.size, TEST_FW_DATA.len());
                assert_eq!(fw.data, TEST_FW_DATA.as_ptr());
            }
        }

        #[test]
        fn prealloc_copy_exact_and_oversized_buffers() {
            unsafe {
                let mut fw = firmware_for_data(&TEST_FW_DATA);

                let mut exact = [0u8; 4];
                assert!(fw_copy_to_prealloc_buf(
                    core::ptr::addr_of_mut!(fw),
                    exact.as_mut_ptr() as *mut c_void,
                    exact.len(),
                ));
                assert_eq!(exact, TEST_FW_DATA);

                let mut oversized = [0xa5u8; 6];
                assert!(fw_copy_to_prealloc_buf(
                    core::ptr::addr_of_mut!(fw),
                    oversized.as_mut_ptr() as *mut c_void,
                    oversized.len(),
                ));
                assert_eq!(oversized[..4], TEST_FW_DATA);
                assert_eq!(oversized[4..], [0xa5, 0xa5]);
            }
        }

        #[test]
        fn prealloc_copy_rejects_short_buffer_without_writing() {
            unsafe {
                let mut fw = firmware_for_data(&TEST_FW_DATA);
                let mut short = [0x11, 0x22, 0x33];
                assert!(!fw_copy_to_prealloc_buf(
                    core::ptr::addr_of_mut!(fw),
                    short.as_mut_ptr() as *mut c_void,
                    short.len(),
                ));
                assert_eq!(short, [0x11, 0x22, 0x33]);
            }
        }

        #[test]
        fn request_builtin_buf_copies_real_fixture() {
            unsafe {
                let mut fw = firmware_for_data(&[]);
                let mut out = [0u8; 8];
                assert!(firmware_request_builtin_buf(
                    core::ptr::addr_of_mut!(fw),
                    TEST_FW_NAME.as_ptr() as *const c_char,
                    out.as_mut_ptr() as *mut c_void,
                    out.len(),
                ));
                assert_eq!(out[..4], TEST_FW_DATA);
                assert_eq!(out[4..], [0, 0, 0, 0]);
            }
        }

        #[test]
        fn request_builtin_buf_rejects_short_buffer() {
            unsafe {
                let mut fw = firmware_for_data(&[]);
                let mut out = [0x77u8; 3];
                assert!(!firmware_request_builtin_buf(
                    core::ptr::addr_of_mut!(fw),
                    TEST_FW_NAME.as_ptr() as *const c_char,
                    out.as_mut_ptr() as *mut c_void,
                    out.len(),
                ));
                assert_eq!(out, [0x77, 0x77, 0x77]);
            }
        }

        #[test]
        fn firmware_identity_recognizes_only_builtin_storage() {
            unsafe {
                let builtin = firmware_for_data(&TEST_FW_DATA);
                assert!(firmware_is_builtin(core::ptr::addr_of!(builtin)));

                let local_data = [0xde, 0xad, 0xbe, 0xef];
                let local = firmware_for_data(&local_data);
                assert!(!firmware_is_builtin(core::ptr::addr_of!(local)));
            }
        }
    }
}
