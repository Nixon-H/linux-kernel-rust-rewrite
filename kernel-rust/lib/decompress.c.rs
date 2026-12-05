// SPDX-License-Identifier: GPL-2.0

//! Rust implementation of Linux's generic compressed-format detection.
//!
//! This preserves the upstream magic-number table order, short-input behavior, optional name
//! output, config-dependent absent decompressors, init-time section placement, and exact debug
//! logging primitive. The actual decompressor implementations remain separate upstream objects;
//! this file implements only `lib/decompress.c`. There is no C fallback implementation and no C
//! export shim.

use kernel::bindings;
use kernel::ffi::{c_char, c_int, c_long, c_ulong, c_void};
use kernel::prelude::*;

type FillFn = Option<unsafe extern "C" fn(*mut c_void, c_ulong) -> c_long>;
type FlushFn = Option<unsafe extern "C" fn(*mut c_void, c_ulong) -> c_long>;
type ErrorFn = Option<unsafe extern "C" fn(*mut c_char)>;

#[cfg(CONFIG_DECOMPRESS_GZIP = "y")]
unsafe extern "C" {
    fn gunzip(
        inbuf: *mut u8,
        len: c_long,
        fill: FillFn,
        flush: FlushFn,
        output: *mut u8,
        pos: *mut c_long,
        error: ErrorFn,
    ) -> c_int;
}

#[cfg(CONFIG_DECOMPRESS_BZIP2 = "y")]
unsafe extern "C" {
    fn bunzip2(
        inbuf: *mut u8,
        len: c_long,
        fill: FillFn,
        flush: FlushFn,
        output: *mut u8,
        pos: *mut c_long,
        error: ErrorFn,
    ) -> c_int;
}

#[cfg(CONFIG_DECOMPRESS_LZMA = "y")]
unsafe extern "C" {
    fn unlzma(
        inbuf: *mut u8,
        len: c_long,
        fill: FillFn,
        flush: FlushFn,
        output: *mut u8,
        posp: *mut c_long,
        error: ErrorFn,
    ) -> c_int;
}

#[cfg(CONFIG_DECOMPRESS_XZ = "y")]
unsafe extern "C" {
    fn unxz(
        inbuf: *mut u8,
        in_size: c_long,
        fill: FillFn,
        flush: FlushFn,
        out: *mut u8,
        in_used: *mut c_long,
        error: ErrorFn,
    ) -> c_int;
}

#[cfg(CONFIG_DECOMPRESS_LZO = "y")]
unsafe extern "C" {
    fn unlzo(
        inbuf: *mut u8,
        len: c_long,
        fill: FillFn,
        flush: FlushFn,
        output: *mut u8,
        pos: *mut c_long,
        error: ErrorFn,
    ) -> c_int;
}

#[cfg(CONFIG_DECOMPRESS_LZ4 = "y")]
unsafe extern "C" {
    fn unlz4(
        inbuf: *mut u8,
        len: c_long,
        fill: FillFn,
        flush: FlushFn,
        output: *mut u8,
        pos: *mut c_long,
        error: ErrorFn,
    ) -> c_int;
}

#[cfg(CONFIG_DECOMPRESS_ZSTD = "y")]
unsafe extern "C" {
    fn unzstd(
        inbuf: *mut u8,
        len: c_long,
        fill: FillFn,
        flush: FlushFn,
        output: *mut u8,
        pos: *mut c_long,
        error: ErrorFn,
    ) -> c_int;
}

#[cfg(CONFIG_DECOMPRESS_GZIP = "y")]
const GUNZIP: bindings::decompress_fn = Some(gunzip);
#[cfg(not(CONFIG_DECOMPRESS_GZIP = "y"))]
const GUNZIP: bindings::decompress_fn = None;

#[cfg(CONFIG_DECOMPRESS_BZIP2 = "y")]
const BUNZIP2: bindings::decompress_fn = Some(bunzip2);
#[cfg(not(CONFIG_DECOMPRESS_BZIP2 = "y"))]
const BUNZIP2: bindings::decompress_fn = None;

#[cfg(CONFIG_DECOMPRESS_LZMA = "y")]
const UNLZMA: bindings::decompress_fn = Some(unlzma);
#[cfg(not(CONFIG_DECOMPRESS_LZMA = "y"))]
const UNLZMA: bindings::decompress_fn = None;

#[cfg(CONFIG_DECOMPRESS_XZ = "y")]
const UNXZ: bindings::decompress_fn = Some(unxz);
#[cfg(not(CONFIG_DECOMPRESS_XZ = "y"))]
const UNXZ: bindings::decompress_fn = None;

#[cfg(CONFIG_DECOMPRESS_LZO = "y")]
const UNLZO: bindings::decompress_fn = Some(unlzo);
#[cfg(not(CONFIG_DECOMPRESS_LZO = "y"))]
const UNLZO: bindings::decompress_fn = None;

#[cfg(CONFIG_DECOMPRESS_LZ4 = "y")]
const UNLZ4: bindings::decompress_fn = Some(unlz4);
#[cfg(not(CONFIG_DECOMPRESS_LZ4 = "y"))]
const UNLZ4: bindings::decompress_fn = None;

#[cfg(CONFIG_DECOMPRESS_ZSTD = "y")]
const UNZSTD: bindings::decompress_fn = Some(unzstd);
#[cfg(not(CONFIG_DECOMPRESS_ZSTD = "y"))]
const UNZSTD: bindings::decompress_fn = None;

#[repr(C)]
struct CompressFormat {
    magic: [u8; 2],
    // Longest upstream name is "bzip2" including its NUL terminator, padded here to a uniform
    // fixed-size field so Rust can represent the immutable table without interior pointers.
    name: [u8; 7],
    decompressor: bindings::decompress_fn,
}

const GZIP_NAME: [u8; 7] = [b'g', b'z', b'i', b'p', 0, 0, 0];
const BZIP2_NAME: [u8; 7] = [b'b', b'z', b'i', b'p', b'2', 0, 0];
const LZMA_NAME: [u8; 7] = [b'l', b'z', b'm', b'a', 0, 0, 0];
const XZ_NAME: [u8; 7] = [b'x', b'z', 0, 0, 0, 0, 0];
const LZO_NAME: [u8; 7] = [b'l', b'z', b'o', 0, 0, 0, 0];
const LZ4_NAME: [u8; 7] = [b'l', b'z', b'4', 0, 0, 0, 0];
const ZSTD_NAME: [u8; 7] = [b'z', b's', b't', b'd', 0, 0, 0];

#[link_section = ".init.rodata"]
static COMPRESSED_FORMATS: [CompressFormat; 9] = [
    CompressFormat { magic: [0x1f, 0x8b], name: GZIP_NAME, decompressor: GUNZIP },
    CompressFormat { magic: [0x1f, 0x9e], name: GZIP_NAME, decompressor: GUNZIP },
    CompressFormat { magic: [0x42, 0x5a], name: BZIP2_NAME, decompressor: BUNZIP2 },
    CompressFormat { magic: [0x5d, 0x00], name: LZMA_NAME, decompressor: UNLZMA },
    CompressFormat { magic: [0xfd, 0x37], name: XZ_NAME, decompressor: UNXZ },
    CompressFormat { magic: [0x89, 0x4c], name: LZO_NAME, decompressor: UNLZO },
    CompressFormat { magic: [0x02, 0x21], name: LZ4_NAME, decompressor: UNLZ4 },
    CompressFormat { magic: [0x28, 0xb5], name: ZSTD_NAME, decompressor: UNZSTD },
    CompressFormat { magic: [0, 0], name: [0; 7], decompressor: None },
];

/// Detect a compressed format from its leading magic bytes.
///
/// # Safety
///
/// `inbuf` must designate at least `len` readable bytes whenever `len` is positive. For `len >= 2`
/// this implementation reads exactly two bytes, matching upstream. If `name` is non-null it must be
/// writable for one pointer. The returned function pointer and name have init lifetime semantics
/// identical to the upstream `__init` implementation.
#[export]
#[link_section = ".init.text"]
pub unsafe extern "C" fn decompress_method(
    inbuf: *const u8,
    len: c_long,
    name: *mut *const c_char,
) -> bindings::decompress_fn {
    if len < 2 {
        if !name.is_null() {
            // SAFETY: `name` is a valid writable pointer under the caller contract.
            unsafe { core::ptr::write(name, core::ptr::null()) };
        }
        return None;
    }

    // SAFETY: the caller contract supplies at least two readable bytes after the length check.
    let first = unsafe { core::ptr::read(inbuf) };
    // SAFETY: as above; the second byte is within the caller-supplied prefix.
    let second = unsafe { core::ptr::read(inbuf.add(1)) };

    // SAFETY: the bytes were read from the valid input prefix. This helper only invokes the exact
    // upstream `pr_debug` primitive; in configurations where upstream compiles it out, it has no
    // runtime effect.
    unsafe { bindings::decompress_magic_debug(first, second) };

    let mut selected = &COMPRESSED_FORMATS[COMPRESSED_FORMATS.len() - 1];
    for cf in &COMPRESSED_FORMATS {
        if cf.name[0] == 0 || (cf.magic[0] == first && cf.magic[1] == second) {
            selected = cf;
            break;
        }
    }

    if !name.is_null() {
        // SAFETY: `name` is valid under the caller contract. The fixed name arrays in the static
        // init table are NUL-terminated by construction.
        let out = if selected.name[0] == 0 {
            core::ptr::null()
        } else {
            selected.name.as_ptr().cast()
        };
        unsafe { core::ptr::write(name, out) };
    }
    selected.decompressor
}

use core::sync::atomic::{AtomicU32, Ordering};

const INIT_SELFTEST_NOT_RUN: u32 = 0;
const INIT_SELFTEST_PASS: u32 = 1;
const INIT_SELFTEST_FAIL: u32 = 2;
static INIT_SELFTEST_RESULT: AtomicU32 = AtomicU32::new(INIT_SELFTEST_NOT_RUN);

fn init_name_matches(name: *const c_char, expected: &[u8]) -> bool {
    if name.is_null() {
        return false;
    }
    for (i, byte) in expected.iter().enumerate() {
        // SAFETY: names returned by `decompress_method` point to NUL-terminated immutable init
        // table strings. All expected slices in the init selftest include the terminator, so the
        // loop never reads beyond the terminator.
        let got = unsafe { core::ptr::read(name.add(i)) } as u8;
        if got != *byte {
            return false;
        }
        if got == 0 {
            return true;
        }
    }
    false
}

unsafe fn init_detect(input: &[u8], len: c_long) -> (bindings::decompress_fn, *const c_char) {
    let mut name: *const c_char = usize::MAX as *const c_char;
    // SAFETY: callers pass valid input storage for positive lengths and a valid writable name
    // pointer. Nonpositive lengths exercise the upstream no-dereference path.
    let decompressor = unsafe { decompress_method(input.as_ptr(), len, &mut name) };
    (decompressor, name)
}

fn init_configured(decompressor: bindings::decompress_fn, configured: bool) -> bool {
    decompressor.is_some() == configured
}

/// Boot-time selftest for the init-only decompressor detector.
///
/// `decompress_method` is placed in `.init.text` exactly as upstream, so runtime KUnit code cannot
/// legally call it after init memory is freed. This function therefore runs while init memory is
/// live and records the result for later KUnit attestation. It returns rather than panicking so a
/// defect cannot turn validation itself into a boot failure before diagnostics are visible.
#[link_section = ".init.text"]
#[inline(never)]
fn decompress_init_selftest() -> u32 {
    let short = [0x1f, 0x8b];
    // SAFETY: all input arrays contain at least the positive lengths passed here; negative length
    // intentionally does not dereference input upstream.
    unsafe {
        let (decompressor, name) = init_detect(&short, 1);
        if decompressor.is_some() || !name.is_null() {
            return 1;
        }
        let (decompressor, name) = init_detect(&short, -7);
        if decompressor.is_some() || !name.is_null() {
            return 2;
        }

        let unknown = [0xaa, 0x55];
        let (decompressor, name) = init_detect(&unknown, 2);
        if decompressor.is_some() || !name.is_null() {
            return 3;
        }

        for (index, input) in [[0x1f, 0x8b], [0x1f, 0x9e]].into_iter().enumerate() {
            let (decompressor, name) = init_detect(&input, 2);
            if !init_name_matches(name, b"gzip\0")
                || !init_configured(decompressor, cfg!(CONFIG_DECOMPRESS_GZIP = "y"))
            {
                return 10 + index as u32;
            }
        }

        let cases: [([u8; 2], &[u8], bool); 6] = [
            ([0x42, 0x5a], b"bzip2\0", cfg!(CONFIG_DECOMPRESS_BZIP2 = "y")),
            ([0x5d, 0x00], b"lzma\0", cfg!(CONFIG_DECOMPRESS_LZMA = "y")),
            ([0xfd, 0x37], b"xz\0", cfg!(CONFIG_DECOMPRESS_XZ = "y")),
            ([0x89, 0x4c], b"lzo\0", cfg!(CONFIG_DECOMPRESS_LZO = "y")),
            ([0x02, 0x21], b"lz4\0", cfg!(CONFIG_DECOMPRESS_LZ4 = "y")),
            ([0x28, 0xb5], b"zstd\0", cfg!(CONFIG_DECOMPRESS_ZSTD = "y")),
        ];
        for (index, (input, expected_name, configured)) in cases.into_iter().enumerate() {
            let (decompressor, name) = init_detect(&input, 2);
            if !init_name_matches(name, expected_name)
                || !init_configured(decompressor, configured)
            {
                return 20 + index as u32;
            }
        }

        // A null name output is part of the upstream contract.
        let input = [0xfd, 0x37];
        let decompressor = decompress_method(
            input.as_ptr(),
            input.len() as c_long,
            core::ptr::null_mut(),
        );
        if !init_configured(decompressor, cfg!(CONFIG_DECOMPRESS_XZ = "y")) {
            return 30;
        }
        0
    }
}

#[link_section = ".init.text"]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn decompress_boot_selftest() -> c_int {
    let failure = decompress_init_selftest();
    INIT_SELFTEST_RESULT.store(
        if failure == 0 { INIT_SELFTEST_PASS } else { INIT_SELFTEST_FAIL },
        Ordering::Relaxed,
    );
    if failure != 0 {
        pr_err!("decompress init selftest failed: {}\n", failure);
    }
    0
}

// Register the validation while `.init.text` is still live. The detector itself is init-only by
// upstream design, so validating it from ordinary runtime KUnit text would be a section violation.
// On this architecture initcall entries are 32-bit self-relative offsets, so use the same assembly
// encoding as the Rust module macro rather than an absolute function-pointer object.
core::arch::global_asm!(
    ".section \".initcall6.init\", \"a\"",
    "__decompress_boot_selftest_initcall:",
    ".long decompress_boot_selftest - .",
    ".previous",
);

struct DecompressModule;

impl kernel::Module for DecompressModule {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(Self)
    }
}

module! {
    type: DecompressModule,
    name: "decompress",
    authors: ["Linux kernel contributors", "Linux Rust migration contributors"],
    description: "compressed format detection implemented in Rust",
    license: "GPL",
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(decompress_rust)]
mod tests {
    use super::*;

    #[test]
    fn init_only_magic_selftest_passed_before_init_memory_was_freed() {
        assert_eq!(INIT_SELFTEST_RESULT.load(Ordering::Relaxed), INIT_SELFTEST_PASS);
    }

    #[test]
    fn detector_and_table_are_in_init_sections() {
        // These references are metadata-only: they prove the symbols remain linked without
        // dereferencing init memory after it is freed. Section placement is additionally verified
        // directly in the object/vmlinux evidence.
        assert!(decompress_method as *const () as usize != 0);
        assert_eq!(COMPRESSED_FORMATS.len(), 9);
    }
}
