// SPDX-License-Identifier: GPL-2.0
//! Pure-Rust migration of Linux 7.3.7 `drivers/input/vivaldi-fmap.c`.
//!
//! Helpers for ChromeOS Vivaldi keyboard function-row mapping. The port keeps
//! the upstream control flow, C arithmetic, and compile-time sysfs selection
//! exactly for the x86-64 target:
//!
//! - `struct vivaldi_data` is transcribed at its exact header layout: 24
//!   `u32` physical-map entries followed by the unsigned key count at byte
//!   offset 96.
//! - When `CONFIG_SYSFS` is enabled, upstream `sysfs_emit_at` is the extern,
//!   variadic, GPL-exported implementation in `fs/sysfs/file.c`. It is called
//!   across the FFI boundary rather than reimplemented or composed inline.
//! - When `CONFIG_SYSFS` is unset, as in the migration validation
//!   configuration, `include/linux/sysfs.h` instead supplies a static inline
//!   variadic stub whose complete body is `return 0`. The cfg-split adapters
//!   below reproduce exactly that upstream conditional selection: extern in
//!   the enabled configuration, the empty inline stub otherwise.
//! - The signed loop index is converted to unsigned for the upstream
//!   comparison with `num_function_row_keys`, and the array subscript uses
//!   the target's sign-extended pointer-index arithmetic.
//! - `ssize_t size` is the kernel target's signed long. Additions use the
//!   two's-complement wrapping semantics Linux receives from
//!   `-fno-strict-overflow`; no Rust checked-overflow panic path is added.
//!
//! Binding note: the generated bindings used by the standalone compile gate
//! do not yet contain `vivaldi_data`/`vivaldi_function_row_physmap_show` or
//! the conditional `sysfs_emit_at` prototype, so the structure layout and
//! enabled-configuration FFI prototype are declared explicitly here with
//! compile-time layout checks.

use kernel::ffi::{c_char, c_int, c_long, c_uint};
use kernel::prelude::*;

/// Upstream `VIVALDI_MAX_FUNCTION_ROW_KEYS` from
/// `include/linux/input/vivaldi-fmap.h`.
const VIVALDI_MAX_FUNCTION_ROW_KEYS: usize = 24;

/// Exact upstream layout of `struct vivaldi_data`.
///
/// Rust does not need this type to be a bindgen replica internally, but the
/// representation is the ABI of the exported function and is therefore fixed
/// byte-for-byte. The upstream C struct has no padding beyond the key count.
#[allow(non_camel_case_types)]
#[repr(C)]
pub struct vivaldi_data {
    /// Scancodes or equivalent physical identifiers, ordered left to right.
    pub function_row_physmap: [u32; VIVALDI_MAX_FUNCTION_ROW_KEYS],
    /// Number of top-row keys described by `function_row_physmap`.
    pub num_function_row_keys: c_uint,
}

const _: () = assert!(core::mem::size_of::<vivaldi_data>() == 100);
const _: () = assert!(core::mem::align_of::<vivaldi_data>() == 4);
const _: () = assert!(core::mem::offset_of!(vivaldi_data, function_row_physmap) == 0);
const _: () = assert!(core::mem::offset_of!(vivaldi_data, num_function_row_keys) == 96);

static PHYSMAP_FORMAT: [u8; 7] = *b"%s%02X\0";
static SPACE_SEPARATOR: [u8; 2] = *b" \0";
static EMPTY_SEPARATOR: [u8; 1] = *b"\0";
static NEWLINE_FORMAT: [u8; 2] = *b"\n\0";

#[cfg(CONFIG_SYSFS)]
unsafe extern "C" {
    /// Upstream `fs/sysfs/file.c` extern when `CONFIG_SYSFS` is enabled. The
    /// variadic ABI is part of the upstream interface: `%s` consumes the
    /// separator pointer and `%02X` consumes a `u32`.
    fn sysfs_emit_at(buf: *mut c_char, at: c_int, fmt: *const c_char, ...) -> c_int;
}

/// Emit one physmap entry through the upstream-selected `sysfs_emit_at`
/// definition.
///
/// Neither C nor Rust can re-spread an already received variadic argument
/// list into another variadic call, and this unit has only two fixed-arity
/// invocations. This adapter is therefore arity-specific to the file's
/// `"%s%02X"` invocation. The conditional nevertheless matches upstream's
/// `include/linux/sysfs.h` structure exactly: with `CONFIG_SYSFS` the body
/// forwards to the extern above; without it the body is the header's complete
/// static-inline stub, `return 0`. No formatting is implemented locally in
/// either configuration.
#[inline(always)]
unsafe fn sysfs_emit_at_physmap(
    buf: *mut c_char,
    at: c_int,
    fmt: *const c_char,
    separator: *const c_char,
    physmap_entry: u32,
) -> c_int {
    #[cfg(CONFIG_SYSFS)]
    {
        // SAFETY: the caller upholds the sysfs page-buffer contract; `fmt`,
        // `separator`, and `physmap_entry` exactly match the upstream
        // variadic format invocation.
        unsafe { sysfs_emit_at(buf, at, fmt, separator, physmap_entry) }
    }

    #[cfg(not(CONFIG_SYSFS))]
    {
        // The upstream inline stub receives these arguments and does not use
        // them. Since they are all side-effect-free values here, discarding
        // them is the exact observable stub composition.
        let _ = (buf, at, fmt, separator, physmap_entry);
        0
    }
}

/// Emit the trailing newline through the upstream-selected `sysfs_emit_at`
/// definition, using the same conditional split described above.
#[inline(always)]
unsafe fn sysfs_emit_at_newline(buf: *mut c_char, at: c_int, fmt: *const c_char) -> c_int {
    #[cfg(CONFIG_SYSFS)]
    {
        // SAFETY: the caller upholds the sysfs page-buffer contract, and
        // `fmt` is the exact upstream NUL-terminated newline format.
        unsafe { sysfs_emit_at(buf, at, fmt) }
    }

    #[cfg(not(CONFIG_SYSFS))]
    {
        let _ = (buf, at, fmt);
        0
    }
}

/// Print the Vivaldi function-row physmap attribute.
///
/// # Safety
///
/// Upstream contract: `data` must point to a valid `struct vivaldi_data`, and
/// `buf` must be the start of a writable sysfs `PAGE_SIZE` buffer. As in the
/// C implementation, no clamp is added to `num_function_row_keys`; callers
/// are responsible for the header's 24-entry physical-map bound.
///
/// Binding note: `#[no_mangle]` plus `export_c_symbol_gpl!` is used because
/// `include/linux/input/vivaldi-fmap.h` is not yet in the generated-binding
/// surface needed by the `#[export]` signature checker. The export license
/// remains exactly upstream `EXPORT_SYMBOL_GPL`.
#[no_mangle]
pub unsafe extern "C" fn vivaldi_function_row_physmap_show(
    data: *const vivaldi_data,
    buf: *mut c_char,
) -> c_long {
    // SAFETY: the caller upholds the upstream valid-data and sysfs-page
    // contract. Every raw-pointer access below is within that contract; the
    // loop deliberately has no additional Rust-only bounds policy.
    unsafe {
        let mut size: c_long = 0;
        let physmap = core::ptr::addr_of!((*data).function_row_physmap).cast::<u32>();

        if (*data).num_function_row_keys == 0 {
            return 0;
        }

        let mut i: c_int = 0;
        // In C, the signed `int` on the left of `<` is converted to unsigned
        // int for comparison with `num_function_row_keys`. The explicit cast
        // preserves that exact unsigned ordering.
        while (i as c_uint) < (*data).num_function_row_keys {
            let separator = if size != 0 {
                core::ptr::addr_of!(SPACE_SEPARATOR).cast::<c_char>()
            } else {
                core::ptr::addr_of!(EMPTY_SEPARATOR).cast::<c_char>()
            };
            // C array subscripting sign-extends the signed index on x86-64
            // before scaling it. Casting through isize preserves that target
            // arithmetic even though valid callers use nonnegative indexes.
            let physmap_entry = *physmap.add((i as isize) as usize);
            let emitted = sysfs_emit_at_physmap(
                buf,
                size as c_int,
                core::ptr::addr_of!(PHYSMAP_FORMAT).cast::<c_char>(),
                separator,
                physmap_entry,
            );
            size = size.wrapping_add(emitted as c_long);
            i = i.wrapping_add(1);
        }

        if size != 0 {
            let emitted = sysfs_emit_at_newline(
                buf,
                size as c_int,
                core::ptr::addr_of!(NEWLINE_FORMAT).cast::<c_char>(),
            );
            size = size.wrapping_add(emitted as c_long);
        }

        size
    }
}
kernel::export_c_symbol_gpl!(vivaldi_function_row_physmap_show);

type VivaldiPhysmapShowFn =
    unsafe extern "C" fn(*const vivaldi_data, *mut c_char) -> c_long;

// EXPORT_SYMBOL_GPL upstream also emits an `__ADDRESSABLE` reference in the
// discardable addressability section. Keeping it as a Rust function-pointer
// static preserves that object-level ABI detail without inventing executable
// or data semantics; the final link discards the section.
#[used]
#[link_section = ".discard.addressable"]
static mut VIVALDI_FUNCTION_ROW_PHYSMAP_SHOW_ADDRESSABLE: VivaldiPhysmapShowFn =
    vivaldi_function_row_physmap_show;

// Upstream module metadata. In the built-in validation configurations,
// `KBUILD_MODNAME` is `vivaldi_fmap` and `KBUILD_MODFILE` is
// `drivers/input/vivaldi-fmap`. These are three independent source strings,
// exactly as produced by MODULE_LICENSE/MODULE_FILE/MODULE_DESCRIPTION; their
// section is metadata consumed by modinfo, not executable code.
#[used]
#[link_section = ".modinfo"]
static MODINFO_LICENSE: [u8; 25] = *b"vivaldi_fmap.license=GPL\0";

#[used]
#[link_section = ".modinfo"]
static MODINFO_FILE: [u8; 45] = *b"vivaldi_fmap.file=drivers/input/vivaldi-fmap\0";

#[used]
#[link_section = ".modinfo"]
static MODINFO_DESCRIPTION: [u8; 84] =
    *b"vivaldi_fmap.description=Helpers for ChromeOS Vivaldi keyboard function row mapping\0";

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(vivaldi_fmap_rust)]
mod tests {
    use super::*;
    use kernel::bindings;

    // sysfs_emit_at requires `buf` to have zero offset within its page. The
    // validation target has 4 KiB pages; distinct aligned static pages make
    // every test deterministic without allocator dependencies or cross-test
    // mutable-sharing hazards.
    #[repr(align(4096))]
    #[allow(dead_code)]
    struct PageFixture([u8; bindings::PAGE_SIZE]);

    const _: () = assert!(core::mem::align_of::<PageFixture>() == 4096);
    const _: () = assert!(core::mem::size_of::<PageFixture>() == bindings::PAGE_SIZE);

    const CAPTURE_LEN: usize = 128;
    const PREFILL: u8 = 0xa5;

    static mut ZERO_KEYS_PAGE: PageFixture = PageFixture([0; bindings::PAGE_SIZE]);
    static mut MIXED_KEYS_PAGE: PageFixture = PageFixture([0; bindings::PAGE_SIZE]);
    static mut FULL_ROW_PAGE: PageFixture = PageFixture([0; bindings::PAGE_SIZE]);

    fn empty_data() -> vivaldi_data {
        vivaldi_data {
            function_row_physmap: [0; VIVALDI_MAX_FUNCTION_ROW_KEYS],
            num_function_row_keys: 0,
        }
    }

    /// Render into a valid page-aligned sysfs buffer and copy the capture out
    /// before any KUnit assertion can abort the test thread.
    unsafe fn render(
        data: &vivaldi_data,
        page: *mut PageFixture,
    ) -> (c_long, [u8; CAPTURE_LEN]) {
        let mut capture = [0u8; CAPTURE_LEN];
        // SAFETY: `page` is one of the static, page-aligned fixtures owned by
        // the caller. `CAPTURE_LEN` is far below one page, and `data` is a
        // live plain-data fixture for the call.
        unsafe {
            let bytes = page.cast::<u8>();
            core::ptr::write_bytes(bytes, PREFILL, CAPTURE_LEN);
            let written = vivaldi_function_row_physmap_show(
                core::ptr::from_ref(data),
                bytes.cast::<c_char>(),
            );
            core::ptr::copy_nonoverlapping(bytes, capture.as_mut_ptr(), CAPTURE_LEN);
            (written, capture)
        }
    }

    #[test]
    fn zero_keys_returns_zero_and_writes_nothing() {
        let data = empty_data();
        // SAFETY: the static page fixture is valid writable storage for the
        // entire call and this suite runs each test against its own page.
        let (written, capture) = unsafe {
            render(&data, core::ptr::addr_of_mut!(ZERO_KEYS_PAGE))
        };

        assert_eq!(written, 0);
        assert!(capture[..8].iter().all(|&byte| byte == PREFILL));
    }

    #[test]
    fn mixed_width_keys_follow_configured_sysfs_composition() {
        let mut data = empty_data();
        data.function_row_physmap[0] = 0x00;
        data.function_row_physmap[1] = 0x09;
        data.function_row_physmap[2] = 0x0a;
        data.function_row_physmap[3] = 0xff;
        data.function_row_physmap[4] = 0x100;
        data.num_function_row_keys = 5;

        // SAFETY: as above; the input entries and count form a valid Vivaldi
        // fixture within the upstream 24-entry array bound.
        let (written, capture) = unsafe {
            render(&data, core::ptr::addr_of_mut!(MIXED_KEYS_PAGE))
        };

        #[cfg(CONFIG_SYSFS)]
        {
            let expected: &[u8] = b"00 09 0A FF 100\n";
            assert_eq!(written, expected.len() as c_long);
            assert_eq!(&capture[..expected.len()], expected);
            assert_eq!(capture[expected.len()], 0);
        }

        #[cfg(not(CONFIG_SYSFS))]
        {
            // The migration configuration selects the upstream empty inline
            // sysfs_emit_at stub: even a nonempty row writes nothing and the
            // accumulated ssize_t result remains zero.
            assert_eq!(written, 0);
            assert!(capture.iter().all(|&byte| byte == PREFILL));
        }
    }

    #[test]
    fn maximum_function_row_follows_configured_sysfs_composition() {
        let mut data = empty_data();
        data.function_row_physmap = [
            0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19,
            20, 21, 22, 23,
        ];
        data.num_function_row_keys = VIVALDI_MAX_FUNCTION_ROW_KEYS as c_uint;

        // SAFETY: as above; this is the largest valid upstream fixture.
        let (written, capture) = unsafe {
            render(&data, core::ptr::addr_of_mut!(FULL_ROW_PAGE))
        };

        #[cfg(CONFIG_SYSFS)]
        {
            let expected: &[u8] = b"00 01 02 03 04 05 06 07 08 09 0A 0B 0C 0D 0E 0F 10 11 12 13 14 15 16 17\n";
            assert_eq!(written, expected.len() as c_long);
            assert_eq!(&capture[..expected.len()], expected);
            assert_eq!(capture[expected.len()], 0);
        }

        #[cfg(not(CONFIG_SYSFS))]
        {
            // The largest valid row exercises the complete loop while the
            // upstream CONFIG_SYSFS=n stub still produces no output bytes.
            assert_eq!(written, 0);
            assert!(capture.iter().all(|&byte| byte == PREFILL));
        }
    }
}
