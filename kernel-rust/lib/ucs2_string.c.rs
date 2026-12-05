// SPDX-License-Identifier: GPL-2.0
//! Strict pure-Rust migration of `lib/ucs2_string.c`.

use core::sync::atomic::{AtomicBool, Ordering};
use kernel::ffi::{c_int, c_uint, c_ulong};
use kernel::prelude::*;

const UCS2_CHAR_SIZE: usize = core::mem::size_of::<u16>();

/// `WARN_ON_ONCE` analogue with per-call-site once state.
///
/// Returns the condition exactly like the C macro so callers can branch on it.
/// The diagnostic text/location comes from `kernel::warn_on!` (Rust file/line),
/// which differs from the C `WARN_ON_ONCE` message text; this is diagnostic-only.
macro_rules! warn_on_once {
    ($cond:expr) => {{
        let cond = $cond;
        if cond {
            static WARNED: AtomicBool = AtomicBool::new(false);
            if !WARNED.swap(true, Ordering::Relaxed) {
                kernel::warn_on!(cond);
            }
        }
        cond
    }};
}

/// Return the number of unicode characters in `s`, reading at most
/// `maxlength` characters.
///
/// # Safety
///
/// `s` must be readable for up to `maxlength` `ucs2_char_t` elements, or until
/// a NUL element is reached, whichever comes first.
#[export]
pub unsafe extern "C" fn ucs2_strnlen(s: *const u16, maxlength: usize) -> c_ulong {
    let mut length: c_ulong = 0;

    while (length as usize) < maxlength {
        // SAFETY: `length < maxlength`, and the caller guarantees `s` is readable
        // for up to `maxlength` elements or until a NUL terminator is found.
        let ch = unsafe { *s.add(length as usize) };
        if ch == 0 {
            break;
        }
        length = length.wrapping_add(1);
    }

    length
}
kernel::export_c_symbol!(ucs2_strnlen);

/// Return the number of unicode characters in a NUL-terminated `s`.
///
/// # Safety
///
/// `s` must point to a readable NUL-terminated `ucs2_char_t` string.
#[export]
pub unsafe extern "C" fn ucs2_strlen(s: *const u16) -> c_ulong {
    // Upstream uses `~0UL` (unsigned long max) as the unbounded sentinel.
    let max_ul: c_ulong = !0;
    // SAFETY: The caller guarantees `s` is a readable NUL-terminated UCS2 string.
    // The sentinel matches upstream's `~0UL` value converted to `size_t`.
    unsafe { ucs2_strnlen(s, max_ul as usize) }
}
kernel::export_c_symbol!(ucs2_strlen);

/// Return the number of bytes in the UCS2 string `data`, bounded by
/// `maxlength` bytes.
///
/// Note: this is NOT the same as the number of unicode characters.
///
/// # Safety
///
/// `data` must be readable for `maxlength / sizeof(ucs2_char_t)` elements or
/// until a NUL element is reached, whichever comes first.
#[export]
pub unsafe extern "C" fn ucs2_strsize(data: *const u16, maxlength: c_ulong) -> c_ulong {
    let max_chars = (maxlength as usize) / UCS2_CHAR_SIZE;
    // SAFETY: The caller guarantees readability for the bounded character range
    // computed exactly as upstream (`maxlength / sizeof(ucs2_char_t)`).
    let chars = unsafe { ucs2_strnlen(data, max_chars) };
    chars.wrapping_mul(UCS2_CHAR_SIZE as c_ulong)
}
kernel::export_c_symbol!(ucs2_strsize);

/// Copy a UCS2 string into a sized buffer.
///
/// Like `strscpy()`, only for UCS2 strings.
///
/// Copy the source string `src`, or as much of it as fits, into the destination
/// buffer `dst`. The behavior is undefined if the string buffers overlap. The
/// destination buffer `dst` is always NUL-terminated, unless it's zero-sized.
///
/// Return: The number of characters copied into `dst` (excluding the trailing
/// NUL terminator) or `-E2BIG` if `count` is 0 or `src` was truncated due to the
/// destination buffer being too small.
///
/// # Safety
///
/// `dst` must be writable for `count` `ucs2_char_t` elements. `src` must be
/// readable for `count` elements or through its NUL terminator, whichever comes
/// first. The buffers must not overlap.
#[export]
pub unsafe extern "C" fn ucs2_strscpy(dst: *mut u16, src: *const u16, count: usize) -> isize {
    // Ensure that we have a valid amount of space. We need to store at least
    // one NUL-character.
    let too_large = count > (c_int::MAX as usize) / UCS2_CHAR_SIZE;
    if count == 0 || warn_on_once!(too_large) {
        return -((kernel::bindings::E2BIG as isize));
    }

    // Copy at most 'count' characters, return early if we find a NUL-terminator.
    let mut res: usize = 0;
    while res < count {
        // SAFETY: `res < count`; the caller guarantees `src` is readable for
        // `count` elements or until a NUL terminator is encountered.
        let c = unsafe { *src.add(res) };
        // SAFETY: `res < count`; the caller guarantees `dst` is writable for
        // `count` elements and the buffers do not overlap.
        unsafe {
            *dst.add(res) = c;
        }

        if c == 0 {
            return res as isize;
        }

        res += 1;
    }

    // The loop above terminated without finding a NUL-terminator, exceeding
    // 'count': Enforce proper NUL-termination and return error.
    // SAFETY: `count > 0` was established by the guard above, so `count - 1`
    // is in bounds for the writable destination.
    unsafe {
        *dst.add(count - 1) = 0;
    }
    -((kernel::bindings::E2BIG as isize))
}
kernel::export_c_symbol!(ucs2_strscpy);

/// Compare two UCS2 strings over at most `len` characters.
///
/// # Safety
///
/// `a` and `b` must each be readable for `len` characters or through their NUL
/// terminators, whichever comes first.
#[export]
pub unsafe extern "C" fn ucs2_strncmp(
    mut a: *const u16,
    mut b: *const u16,
    mut len: usize,
) -> c_int {
    loop {
        if len == 0 {
            return 0;
        }

        // SAFETY: `len != 0` and the caller guarantees readability for `len`
        // characters or until a NUL terminator is encountered.
        let ca = unsafe { *a };
        // SAFETY: Same contract as `a` above.
        let cb = unsafe { *b };

        if ca < cb {
            return -1;
        }
        if ca > cb {
            return 1;
        }
        if ca == 0 {
            // implies cb == 0
            return 0;
        }

        // SAFETY: The caller-provided readable range covers the next element
        // when the current element was non-NUL and `len` has not been exhausted.
        a = unsafe { a.add(1) };
        // SAFETY: Same as `a` above.
        b = unsafe { b.add(1) };
        len -= 1;
    }
}
kernel::export_c_symbol!(ucs2_strncmp);

/// Return the number of bytes needed to encode `src` as UTF-8.
///
/// # Safety
///
/// `src` must point to a readable NUL-terminated `ucs2_char_t` string.
#[export]
pub unsafe extern "C" fn ucs2_utf8size(src: *const u16) -> c_ulong {
    let mut i: usize = 0;
    let mut j: c_ulong = 0;

    loop {
        // SAFETY: The caller guarantees `src` is a readable NUL-terminated UCS2
        // string; the loop terminates when the NUL terminator is observed.
        let c = unsafe { *src.add(i) };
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
kernel::export_c_symbol!(ucs2_utf8size);

/// Copy at most `maxlength` bytes of whole UTF-8 characters to `dest` from the
/// UCS2 string `src`.
///
/// The return value is the number of characters copied, not including the final
/// NUL character.
///
/// # Safety
///
/// `dest` must be writable for `maxlength` bytes. `src` must be readable for
/// `maxlength` elements or through its NUL terminator, whichever comes first.
/// The buffers must not overlap.
#[export]
pub unsafe extern "C" fn ucs2_as_utf8(
    dest: *mut u8,
    src: *const u16,
    mut maxlength: c_ulong,
) -> c_ulong {
    let mut i: c_uint = 0;
    let mut j: c_ulong = 0;
    // SAFETY: The caller guarantees `src` is readable for `maxlength` elements
    // or until a NUL terminator, matching upstream's bound.
    let limit = unsafe { ucs2_strnlen(src, maxlength as usize) };

    while maxlength != 0 && (i as c_ulong) < limit {
        // SAFETY: `i < limit` and `limit` is within the caller-guaranteed
        // readable range established by `ucs2_strnlen`.
        let c = unsafe { *src.add(i as usize) };

        if c >= 0x800 {
            if maxlength < 3 {
                break;
            }
            maxlength -= 3;
            // SAFETY: At least three output bytes remain in `dest` because
            // `maxlength` was >= 3 before subtraction.
            unsafe {
                *dest.add(j as usize) = (0xe0u16 | ((c & 0xf000) >> 12)) as u8;
                *dest.add(j.wrapping_add(1) as usize) = (0x80u16 | ((c & 0x0fc0) >> 6)) as u8;
                *dest.add(j.wrapping_add(2) as usize) = (0x80u16 | (c & 0x003f)) as u8;
            }
            j = j.wrapping_add(3);
        } else if c >= 0x80 {
            if maxlength < 2 {
                break;
            }
            maxlength -= 2;
            // SAFETY: At least two output bytes remain in `dest` because
            // `maxlength` was >= 2 before subtraction.
            unsafe {
                *dest.add(j as usize) = (0xc0u16 | ((c & 0x7c0) >> 6)) as u8;
                *dest.add(j.wrapping_add(1) as usize) = (0x80u16 | (c & 0x03f)) as u8;
            }
            j = j.wrapping_add(2);
        } else {
            maxlength -= 1;
            // SAFETY: At least one output byte remains in `dest` because the
            // loop condition required `maxlength != 0`.
            unsafe {
                *dest.add(j as usize) = (c & 0x7f) as u8;
            }
            j = j.wrapping_add(1);
        }

        i = i.wrapping_add(1);
    }

    if maxlength != 0 {
        // SAFETY: `maxlength` counts bytes not consumed by the loop; when it is
        // nonzero, there is at least one unwritten byte available at `dest[j]`.
        unsafe {
            *dest.add(j as usize) = b'\0';
        }
    }

    j
}
kernel::export_c_symbol!(ucs2_as_utf8);

struct Ucs2StringModule;

impl kernel::Module for Ucs2StringModule {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(Self)
    }
}

module! {
    type: Ucs2StringModule,
    name: "ucs2_string",
    description: "UCS2 string handling",
    license: "GPL v2",
}

#[kunit_tests(ucs2_string_rust)]
mod tests {
    use super::*;

    fn copy_of(src: &[u16], count: usize) -> ([u16; 16], isize) {
        let mut dst = [0xffffu16; 16];
        // SAFETY: `dst` is writable for `count` elements (count <= 16 in tests)
        // and `src` is readable for its length; buffers do not overlap.
        let ret = unsafe { ucs2_strscpy(dst.as_mut_ptr(), src.as_ptr(), count) };
        (dst, ret)
    }

    #[test]
    fn strlen_family_respects_bounds() {
        let s = [0x41u16, 0x42, 0, 0x43, 0];
        // SAFETY: `s` is a valid UCS2 array; bounds passed are within/around it.
        unsafe {
            assert_eq!(ucs2_strnlen(s.as_ptr(), 5), 2);
            assert_eq!(ucs2_strnlen(s.as_ptr(), 2), 2);
            assert_eq!(ucs2_strnlen(s.as_ptr(), 1), 1);
            assert_eq!(ucs2_strnlen(s.as_ptr(), 0), 0);
            assert_eq!(ucs2_strlen(s.as_ptr()), 2);
            assert_eq!(ucs2_strsize(s.as_ptr(), 10), 4);
            assert_eq!(ucs2_strsize(s.as_ptr(), 3), 2);
            assert_eq!(ucs2_strsize(s.as_ptr(), 0), 0);
            let empty = [0u16];
            assert_eq!(ucs2_strlen(empty.as_ptr()), 0);
            assert_eq!(ucs2_strsize(empty.as_ptr(), 8), 0);
        }
    }

    #[test]
    fn strscpy_copies_and_truncates_like_upstream() {
        let src = [b'h' as u16, b'e' as u16, b'l' as u16, b'l' as u16, b'o' as u16, 0];

        let (dst, ret) = copy_of(&src, 8);
        assert_eq!(ret, 5);
        assert_eq!(&dst[..6], &src);
        assert_eq!(dst[6], 0xffff);

        let (dst, ret) = copy_of(&src, 5);
        assert_eq!(ret, -((kernel::bindings::E2BIG as isize)));
        assert_eq!(
            &dst[..5],
            &[b'h' as u16, b'e' as u16, b'l' as u16, b'l' as u16, 0]
        );
        assert_eq!(dst[5], 0xffff);

        let (dst, ret) = copy_of(&src, 1);
        assert_eq!(ret, -((kernel::bindings::E2BIG as isize)));
        assert_eq!(dst[0], 0);

        let (dst, ret) = copy_of(&src, 0);
        assert_eq!(ret, -((kernel::bindings::E2BIG as isize)));
        assert!(dst.iter().all(|b| *b == 0xffff));

        let exact = [b'a' as u16, b'b' as u16, 0];
        let (dst, ret) = copy_of(&exact, 3);
        assert_eq!(ret, 2);
        assert_eq!(&dst[..3], &exact);

        let embedded = [b'x' as u16, 0, b'y' as u16];
        let (dst, ret) = copy_of(&embedded, 5);
        assert_eq!(ret, 1);
        assert_eq!(&dst[..2], &[b'x' as u16, 0]);
        assert_eq!(dst[2], 0xffff);
    }

    #[test]
    fn strncmp_matches_upstream_ordering() {
        let abc = [b'a' as u16, b'b' as u16, b'c' as u16, 0];
        let abd = [b'a' as u16, b'b' as u16, b'd' as u16, 0];
        let ab = [b'a' as u16, b'b' as u16, 0];
        // SAFETY: All pointers reference valid UCS2 arrays; lengths are within bounds.
        unsafe {
            assert_eq!(ucs2_strncmp(abc.as_ptr(), abc.as_ptr(), 4), 0);
            assert_eq!(ucs2_strncmp(abc.as_ptr(), abd.as_ptr(), 2), 0);
            assert_eq!(ucs2_strncmp(abc.as_ptr(), abd.as_ptr(), 3), -1);
            assert_eq!(ucs2_strncmp(abd.as_ptr(), abc.as_ptr(), 3), 1);
            assert_eq!(ucs2_strncmp(abc.as_ptr(), abd.as_ptr(), 0), 0);
            assert_eq!(ucs2_strncmp(ab.as_ptr(), abc.as_ptr(), 2), 0);
            assert_eq!(ucs2_strncmp(ab.as_ptr(), abc.as_ptr(), 3), -1);
            let nul = [0u16];
            assert_eq!(ucs2_strncmp(nul.as_ptr(), nul.as_ptr(), 1), 0);
        }
    }

    fn utf8_of(src: &[u16], maxlength: usize) -> ([u8; 64], usize) {
        let mut out = [0xaau8; 64];
        // SAFETY: `out` is writable for `maxlength` bytes (maxlength <= 64 in tests)
        // and `src` is readable for its length; buffers do not overlap.
        let ret = unsafe { ucs2_as_utf8(out.as_mut_ptr(), src.as_ptr(), maxlength as c_ulong) };
        (out, ret as usize)
    }

    fn reference_utf8(src: &[u16], maxlength: usize) -> ([u8; 64], usize) {
        let mut out = [0xaau8; 64];
        let mut j = 0usize;
        let mut remaining = maxlength;
        let mut limit = 0usize;
        while limit < maxlength && src[limit] != 0 {
            limit += 1;
        }
        let mut i = 0usize;
        while remaining != 0 && i < limit {
            let c = src[i];
            if c >= 0x800 {
                if remaining < 3 {
                    break;
                }
                remaining -= 3;
                out[j] = (0xe0u16 | ((c & 0xf000) >> 12)) as u8;
                out[j + 1] = (0x80u16 | ((c & 0x0fc0) >> 6)) as u8;
                out[j + 2] = (0x80u16 | (c & 0x003f)) as u8;
                j += 3;
            } else if c >= 0x80 {
                if remaining < 2 {
                    break;
                }
                remaining -= 2;
                out[j] = (0xc0u16 | ((c & 0x7c0) >> 6)) as u8;
                out[j + 1] = (0x80u16 | (c & 0x03f)) as u8;
                j += 2;
            } else {
                remaining -= 1;
                out[j] = (c & 0x7f) as u8;
                j += 1;
            }
            i += 1;
        }
        if remaining != 0 {
            out[j] = 0;
        }
        (out, j)
    }

    #[test]
    fn utf8size_and_conversion_cover_all_encoded_lengths() {
        let ascii = [b'a' as u16, b'b' as u16, b'c' as u16, 0];
        let two = [0x00e9u16, 0];
        let three = [0x20acu16, 0];
        let mixed = [b'A' as u16, 0x00e9, 0x20ac, 0x7f, 0x800, 0x80, 0];
        // SAFETY: All inputs are NUL-terminated UCS2 arrays.
        unsafe {
            assert_eq!(ucs2_utf8size(ascii.as_ptr()), 3);
            assert_eq!(ucs2_utf8size(two.as_ptr()), 2);
            assert_eq!(ucs2_utf8size(three.as_ptr()), 3);
            assert_eq!(ucs2_utf8size(mixed.as_ptr()), 12);
        }

        let (out, n) = utf8_of(&ascii, 8);
        assert_eq!(n, 3);
        assert_eq!(&out[..4], &[b'a', b'b', b'c', 0]);

        let (out, n) = utf8_of(&two, 8);
        assert_eq!(n, 2);
        assert_eq!(&out[..3], &[0xc3, 0xa9, 0]);

        let (out, n) = utf8_of(&three, 8);
        assert_eq!(n, 3);
        assert_eq!(&out[..4], &[0xe2, 0x82, 0xac, 0]);

        // Surrogate code point is encoded by the same byte formula as C (no validation).
        let (out, n) = utf8_of(&[0xd800u16, 0], 8);
        assert_eq!(n, 3);
        assert_eq!(&out[..4], &[0xed, 0xa0, 0x80, 0]);
    }

    #[test]
    fn utf8_conversion_truncates_on_whole_characters_only() {
        let three = [0x20acu16, 0];
        let (out, n) = utf8_of(&three, 3);
        assert_eq!(n, 3);
        assert_eq!(&out[..3], &[0xe2, 0x82, 0xac]);
        assert_eq!(out[3], 0xaa);

        let (out, n) = utf8_of(&three, 2);
        assert_eq!(n, 0);
        assert_eq!(out[0], 0);
        assert_eq!(out[1], 0xaa);

        let two = [0x00e9u16, 0];
        let (out, n) = utf8_of(&two, 1);
        assert_eq!(n, 0);
        assert_eq!(out[0], 0);

        let zero = [0u16];
        let (out, n) = utf8_of(&zero, 0);
        assert_eq!(n, 0);
        assert_eq!(out[0], 0xaa);

        let mixed = [b'A' as u16, 0x20ac, 0];
        let (out, n) = utf8_of(&mixed, 3);
        assert_eq!(n, 1);
        assert_eq!(&out[..2], &[b'A', 0]);

        let (out, n) = utf8_of(&mixed, 4);
        assert_eq!(n, 4);
        assert_eq!(&out[..4], &[b'A', 0xe2, 0x82, 0xac]);
    }

    #[test]
    fn utf8_conversion_matches_independent_reference() {
        let mut src = [0u16; 40];
        let values = [
            0x0000u16, 0x0001, 0x007f, 0x0080, 0x07ff, 0x0800, 0x20ac, 0xd800, 0xffff,
        ];
        let mut idx = 0usize;
        while idx < src.len() - 1 {
            src[idx] = values[(idx * 7 + idx / 3) % values.len()];
            idx += 1;
        }
        src[src.len() - 1] = 0;

        let mut maxlength = 0usize;
        while maxlength < 24usize {
            let expected = reference_utf8(&src, maxlength);
            let actual = utf8_of(&src, maxlength);
            assert_eq!(actual.1, expected.1);
            assert_eq!(actual.0, expected.0);
            maxlength += 1;
        }
    }
}
