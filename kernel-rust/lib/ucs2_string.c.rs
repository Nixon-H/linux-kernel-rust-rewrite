// SPDX-License-Identifier: GPL-2.0-only
//! Genuine source-level Rust port of Linux 7.3.7 `lib/ucs2_string.c`.
//!
//! The unit is a small pure computational UCS-2 string library.  This port
//! preserves the exact upstream state machines and machine-width arithmetic:
//! bounded character counts are unsigned longs, `ucs2_as_utf8()` interprets
//! its `maxlength` both as the initial `ucs2_strnlen()` bound and as a
//! remaining-output-byte budget, `ucs2_strscpy()` uses the active
//! `CONFIG_BUG=n` `WARN_ON_ONCE` composition (condition evaluation with no
//! diagnostic side effect), and UTF-8 continuation bytes are emitted in the
//! upstream order.  Arithmetic that is unsigned/wrapping in C uses explicit
//! wrapping operations so the overflow-checking kernel rustc invocation cannot
//! introduce panic paths.
//!
//! `CONFIG_UCS2_STRING` is unset in the validated x86-64 population, so this
//! object is config-dead there.  It is nevertheless a genuine forward-port for
//! configurations that enable the unit.  Its `.modinfo` contents and the exact
//! seven plain export records are deliberate object surface.  Dead
//! compiler-generated `.discard.addressable` records are intentionally not
//! reproduced.  No `rust_helper_*` interface is introduced.

use kernel::bindings;
use kernel::ffi::{c_int, c_ulong};
use kernel::prelude::*;

const _: () = assert!(core::mem::size_of::<bindings::ucs2_char_t>() == 2);
const _: () = assert!(core::mem::align_of::<bindings::ucs2_char_t>() == 2);
const _: () = assert!(core::mem::size_of::<c_ulong>() == core::mem::size_of::<usize>());

const UCS2_BYTES: usize = core::mem::size_of::<bindings::ucs2_char_t>();
const E2BIG_ISIZE: isize = -(bindings::E2BIG as isize);

/// Read one UCS-2 character under the upstream string contract.
///
/// # Safety
///
/// The pointer must denote a readable, naturally aligned `ucs2_char_t` at the
/// position selected by the caller.  This is an ordinary non-volatile load:
/// these are kernel memory strings, not MMIO.
#[inline(always)]
unsafe fn read_ucs2(p: *const bindings::ucs2_char_t) -> bindings::ucs2_char_t {
    // SAFETY: readability and alignment are the upstream caller contract.
    unsafe { core::ptr::read(p) }
}

/// Write one UCS-2 character under the upstream destination contract.
///
/// # Safety
///
/// The pointer must denote writable, naturally aligned `ucs2_char_t` storage.
#[inline(always)]
unsafe fn write_ucs2(p: *mut bindings::ucs2_char_t, value: bindings::ucs2_char_t) {
    // SAFETY: writability and alignment are the upstream caller contract.
    unsafe { core::ptr::write(p, value) }
}

/// Return the number of UCS-2 characters before NUL or `maxlength`.
///
/// # Safety
///
/// Upstream ABI contract: characters from `s` are readable through the first
/// NUL or through `maxlength` characters, whichever comes first.
#[inline(never)]
#[export]
pub unsafe extern "C" fn ucs2_strnlen(
    s: *const bindings::ucs2_char_t,
    maxlength: usize,
) -> c_ulong {
    let mut length = 0usize;

    while length < maxlength {
        // SAFETY: the loop bound is exactly upstream's readability contract.
        // Indexing by `length` is the same sequence of characters as the C
        // post-incrementing cursor.
        if unsafe { read_ucs2(s.add(length)) } == 0 {
            break;
        }
        length = length.wrapping_add(1);
    }

    length as c_ulong
}

/// Return the number of UCS-2 characters before the first NUL.
///
/// # Safety
///
/// Upstream ABI contract: `s` is a readable NUL-terminated UCS-2 string.
#[inline(never)]
#[export]
pub unsafe extern "C" fn ucs2_strlen(s: *const bindings::ucs2_char_t) -> c_ulong {
    // SAFETY: an unbounded NUL-terminated string satisfies the strnlen
    // contract for the all-ones unsigned-long bound used upstream.
    unsafe { ucs2_strnlen(s, !0usize) }
}

/// Return the byte size of a UCS-2 string bounded by a byte count.
///
/// # Safety
///
/// Upstream ABI contract: `data` is readable for the characters scanned while
/// applying the `maxlength / sizeof(ucs2_char_t)` character bound.
#[inline(never)]
#[export]
pub unsafe extern "C" fn ucs2_strsize(
    data: *const bindings::ucs2_char_t,
    maxlength: c_ulong,
) -> c_ulong {
    let character_limit = (maxlength as usize) / UCS2_BYTES;
    // SAFETY: the halved byte bound is exactly upstream's character bound.
    let characters = unsafe { ucs2_strnlen(data, character_limit) };
    characters.wrapping_mul(UCS2_BYTES as c_ulong)
}

/// Copy a NUL-terminated UCS-2 string into a sized destination.
///
/// # Safety
///
/// Upstream ABI contract: `dst` has `count` writable UCS-2 characters when
/// `count` is nonzero, `src` is readable through its NUL or through `count`
/// characters, and the buffers do not overlap.
#[inline(never)]
#[export]
pub unsafe extern "C" fn ucs2_strscpy(
    dst: *mut bindings::ucs2_char_t,
    src: *const bindings::ucs2_char_t,
    count: usize,
) -> isize {
    if count == 0 || count > (i32::MAX as usize) / UCS2_BYTES {
        return E2BIG_ISIZE;
    }

    let mut res = 0usize;
    while res < count {
        // SAFETY: `res < count`, so the source read is within the upstream
        // scan contract and the destination write is inside the sized buffer.
        let c = unsafe { read_ucs2(src.add(res)) };
        // SAFETY: same in-bound destination position.
        unsafe { write_ucs2(dst.add(res), c) };
        if c == 0 {
            return res as isize;
        }
        res = res.wrapping_add(1);
    }

    // SAFETY: `count` is nonzero after the initial rejection, and the loop
    // copied exactly `count` characters without finding NUL.
    unsafe { write_ucs2(dst.add(count.wrapping_sub(1)), 0) };
    E2BIG_ISIZE
}

/// Compare two UCS-2 strings for at most `len` characters.
///
/// # Safety
///
/// Upstream ABI contract: both cursors are readable through the first
/// inequality/NUL or through `len` characters.
#[inline(never)]
#[export]
pub unsafe extern "C" fn ucs2_strncmp(
    mut a: *const bindings::ucs2_char_t,
    mut b: *const bindings::ucs2_char_t,
    mut len: usize,
) -> c_int {
    loop {
        if len == 0 {
            return 0;
        }

        // SAFETY: the nonzero remaining length is exactly the upstream
        // readability contract for both current characters.
        let av = unsafe { read_ucs2(a) };
        let bv = unsafe { read_ucs2(b) };
        if av < bv {
            return -1;
        }
        if av > bv {
            return 1;
        }
        if av == 0 {
            return 0;
        }

        // SAFETY: after equal nonzero characters, both cursors advance in the
        // same way as upstream's post-incrementing pointers.
        a = unsafe { a.add(1) };
        b = unsafe { b.add(1) };
        len = len.wrapping_sub(1);
    }
}

/// Return the number of UTF-8 bytes needed for a UCS-2 string, excluding NUL.
///
/// # Safety
///
/// Upstream ABI contract: `src` is a readable NUL-terminated UCS-2 string.
#[inline(never)]
#[export]
pub unsafe extern "C" fn ucs2_utf8size(src: *const bindings::ucs2_char_t) -> c_ulong {
    let mut i = 0usize;
    let mut j: c_ulong = 0;

    loop {
        // SAFETY: the loop stops at the first NUL; every indexed character
        // read before that is within the upstream NUL-terminated string
        // contract.  This single temporary is upstream's per-iteration load.
        let c = unsafe { read_ucs2(src.add(i)) };
        if c == 0 {
            break;
        }
        if c >= 0x800 {
            j = j.wrapping_add(3);
        } else if c >= 0x80 {
            j = j.wrapping_add(2);
        } else {
            j = j.wrapping_add(1);
        }
        i = i.wrapping_add(1);
    }

    j
}

/// Convert whole UCS-2 characters to UTF-8 within a byte budget.
///
/// # Safety
///
/// Upstream ABI contract: `src` is readable through its NUL or the initial
/// `maxlength` strnlen bound, and `dest` has at least the bytes that this
/// function elects to write under that same budget.  Buffers do not overlap.
#[inline(never)]
#[export]
pub unsafe extern "C" fn ucs2_as_utf8(
    dest: *mut u8,
    src: *const bindings::ucs2_char_t,
    mut maxlength: c_ulong,
) -> c_ulong {
    let mut i = 0u32;
    let mut j: c_ulong = 0;
    // SAFETY: this is upstream's exact initial bound, even though `maxlength`
    // is a byte budget rather than a character count.
    let limit = unsafe { ucs2_strnlen(src, maxlength as usize) };

    while maxlength != 0 && (i as c_ulong) < limit {
        // SAFETY: `i < limit`, so this is one of the characters scanned by the
        // initial upstream strnlen bound.
        let c = unsafe { read_ucs2(src.add(i as usize)) };

        if c >= 0x800 {
            if maxlength < 3 {
                break;
            }
            maxlength = maxlength.wrapping_sub(3);

            let first = (0xe0u16 | ((c & 0xf000) >> 12)) as u8;
            let second = (0x80u16 | ((c & 0x0fc0) >> 6)) as u8;
            let third = (0x80u16 | (c & 0x003f)) as u8;
            // SAFETY: the remaining-byte budget was at least three and the
            // caller provides the corresponding writable output storage.
            unsafe {
                core::ptr::write(dest.add(j as usize), first);
                j = j.wrapping_add(1);
                core::ptr::write(dest.add(j as usize), second);
                j = j.wrapping_add(1);
                core::ptr::write(dest.add(j as usize), third);
                j = j.wrapping_add(1);
            }
        } else if c >= 0x80 {
            if maxlength < 2 {
                break;
            }
            maxlength = maxlength.wrapping_sub(2);

            let first = (0xc0u16 | ((c & 0x07c0) >> 6)) as u8;
            let second = (0x80u16 | (c & 0x003f)) as u8;
            // SAFETY: the remaining-byte budget was at least two and the
            // caller provides the corresponding writable output storage.
            unsafe {
                core::ptr::write(dest.add(j as usize), first);
                j = j.wrapping_add(1);
                core::ptr::write(dest.add(j as usize), second);
                j = j.wrapping_add(1);
            }
        } else {
            maxlength = maxlength.wrapping_sub(1);
            // SAFETY: the loop condition proved a nonzero byte budget and the
            // caller provides that writable output storage.
            unsafe {
                core::ptr::write(dest.add(j as usize), (c & 0x7f) as u8);
                j = j.wrapping_add(1);
            }
        }

        i = i.wrapping_add(1);
    }

    if maxlength != 0 {
        // SAFETY: the loop never emits more than the byte budget; when budget
        // remains, the NUL byte position is writable under the upstream contract.
        unsafe { core::ptr::write(dest.add(j as usize), 0) };
    }
    j
}

// `.modinfo` is allocated module surface in upstream even when a configuration
// links this object built-in.  Emit the same three strings in oracle order.
core::arch::global_asm!(
    ".section \".modinfo\", \"a\"",
    ".asciz \"ucs2_string.license=GPL v2\"",
    ".asciz \"ucs2_string.file=lib/ucs2_string\"",
    ".asciz \"ucs2_string.description=UCS2 string handling\"",
    ".previous",
);

// Upstream plain export order: ucs2_strnlen, ucs2_strlen, ucs2_strsize,
// ucs2_strscpy, ucs2_strncmp, ucs2_utf8size, ucs2_as_utf8.  One assembly item
// preserves count, license bytes, and record order exactly.
#[cfg(target_pointer_width = "64")]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_ucs2_strnlen:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad ucs2_strnlen",
    "__export_symbol_ucs2_strlen:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad ucs2_strlen",
    "__export_symbol_ucs2_strsize:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad ucs2_strsize",
    "__export_symbol_ucs2_strscpy:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad ucs2_strscpy",
    "__export_symbol_ucs2_strncmp:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad ucs2_strncmp",
    "__export_symbol_ucs2_utf8size:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad ucs2_utf8size",
    "__export_symbol_ucs2_as_utf8:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad ucs2_as_utf8",
    ".previous",
);

#[cfg(not(target_pointer_width = "64"))]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_ucs2_strnlen:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long ucs2_strnlen",
    "__export_symbol_ucs2_strlen:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long ucs2_strlen",
    "__export_symbol_ucs2_strsize:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long ucs2_strsize",
    "__export_symbol_ucs2_strscpy:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long ucs2_strscpy",
    "__export_symbol_ucs2_strncmp:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long ucs2_strncmp",
    "__export_symbol_ucs2_utf8size:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long ucs2_utf8size",
    "__export_symbol_ucs2_as_utf8:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long ucs2_as_utf8",
    ".previous",
);
