// SPDX-License-Identifier: GPL-2.0-only

//! Rust implementation of Linux's bitmap string parsing and printing helpers.
//!
//! This preserves the upstream `lib/bitmap-str.c` C ABI: reverse-order 32-bit hexadecimal
//! chunk parsing, dynamic `N` and `all` list syntax, region-pattern arithmetic, partial writes
//! on errors, input-length/NUL/newline handling, the 64-bit big-endian u32 lane swap, and exact
//! exported-symbol surface. Hex/list formatting remains delegated to the upstream kernel printf
//! implementation through `kasprintf("%*pb[l]")`, exactly as the C implementation does; that
//! formatter is an external dependency of this file, not a C fallback implementation of the
//! functions migrated here. No C fallback implementation or C export shim is used.
//!
//! Negative bitmap widths and null/invalid pointers are outside the upstream API contract. Where
//! upstream's integer conversions would make negative widths unrepresentable or memory-unsafe in
//! the parsers, this implementation rejects them with `-EINVAL` rather than approximating memory
//! corruption. Printing retains the exact upstream `printf` width behavior, including width
//! clamping/sign normalization, because it uses the same upstream formatter.

use kernel::bindings;
use kernel::ffi::{c_char, c_int, c_longlong, c_uint, c_ulong, c_void};
use kernel::prelude::*;

const KSTRTOX_OVERFLOW: u32 = 1u32 << 31;
const MAX_ERRNO_VALUE: usize = 4095;

#[inline]
fn einval() -> i32 {
    -(bindings::EINVAL as i32)
}

#[inline]
fn erange() -> i32 {
    -(bindings::ERANGE as i32)
}

#[inline]
fn eoverflow() -> i32 {
    -(bindings::EOVERFLOW as i32)
}

#[inline]
fn enomem() -> i32 {
    -(bindings::ENOMEM as i32)
}

#[inline]
fn is_err_ptr(ptr: *const c_void) -> bool {
    (ptr as usize) >= 0usize.wrapping_sub(MAX_ERRNO_VALUE)
}

#[inline]
fn ptr_err(ptr: *const c_void) -> i32 {
    (ptr as isize) as i32
}

#[inline]
fn byte_at(bytes: &[u8], index: usize) -> u8 {
    bytes.get(index).copied().unwrap_or(0)
}

#[inline]
fn ascii_lower(c: u8) -> u8 {
    if c.is_ascii_uppercase() {
        c + 32
    } else {
        c
    }
}

#[inline]
fn is_space(c: u8) -> bool {
    matches!(c, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r')
}

#[inline]
fn end_of_str(c: u8) -> bool {
    c == 0 || c == b'\n'
}

#[inline]
fn end_of_region_separator(c: u8) -> bool {
    is_space(c) || c == b','
}

#[inline]
fn end_of_region(c: u8) -> bool {
    end_of_region_separator(c) || end_of_str(c)
}

#[inline]
fn hex_to_bin(c: u8) -> i32 {
    match c {
        b'0'..=b'9' => (c - b'0') as i32,
        b'a'..=b'f' => (c - b'a' + 10) as i32,
        b'A'..=b'F' => (c - b'A' + 10) as i32,
        _ => -1,
    }
}

#[inline]
fn bits_per_long() -> usize {
    usize::BITS as usize
}

/// Number of bytes zeroed by `bitmap_zero()` for a runtime bit count.
#[inline]
fn bitmap_size(nbits: u32) -> usize {
    let mask = bits_per_long() as u32 - 1;
    let aligned = nbits.wrapping_add(mask) & !mask;
    (aligned / 8) as usize
}

/// Zero the complete unsigned-long words covered by `nbits`, including don't-care tail bits.
///
/// # Safety
///
/// `map` must be writable for the unsigned-long words covered by `nbits`.
unsafe fn bitmap_zero(map: *mut c_ulong, nbits: u32) {
    let len = bitmap_size(nbits);
    if len != 0 {
        // SAFETY: the caller contract covers the complete aligned byte range.
        unsafe { core::ptr::write_bytes(map.cast::<u8>(), 0, len) };
    }
}

/// Set a contiguous logical bit range in native unsigned-long bitmap representation.
///
/// # Safety
///
/// The complete range must be writable through `map`.
unsafe fn bitmap_set(map: *mut c_ulong, start: u32, nbits: u32) {
    let mut bit = start as usize;
    let mut remaining = nbits as usize;
    let width = bits_per_long();

    while remaining != 0 {
        let word = bit / width;
        let offset = bit % width;
        let count = remaining.min(width - offset);
        let value_mask = if count == width {
            usize::MAX
        } else {
            (1usize << count) - 1
        };
        let mask = value_mask << offset;

        // SAFETY: `word` is within the caller-provided bitmap allocation for this range.
        unsafe {
            let word_ptr = map.add(word);
            *word_ptr |= mask;
        }
        bit += count;
        remaining -= count;
    }
}

/// Clear a contiguous logical bit range in native unsigned-long bitmap representation.
///
/// # Safety
///
/// The complete range must be writable through `map`.
unsafe fn bitmap_clear(map: *mut c_ulong, start: u32, nbits: u32) {
    let mut bit = start as usize;
    let mut remaining = nbits as usize;
    let width = bits_per_long();

    while remaining != 0 {
        let word = bit / width;
        let offset = bit % width;
        let count = remaining.min(width - offset);
        let value_mask = if count == width {
            usize::MAX
        } else {
            (1usize << count) - 1
        };
        let mask = value_mask << offset;

        // SAFETY: `word` is within the caller-provided bitmap allocation for this range.
        unsafe {
            let word_ptr = map.add(word);
            *word_ptr &= !mask;
        }
        bit += count;
        remaining -= count;
    }
}

/// Test one logical bitmap bit.
///
/// # Safety
///
/// `bit` must be readable through `bitmap`.
unsafe fn test_bit(bitmap: *const c_ulong, bit: usize) -> bool {
    let width = bits_per_long();
    // SAFETY: the caller contract says this bit is within the readable bitmap.
    unsafe { ((*bitmap.add(bit / width)) >> (bit % width)) & 1 != 0 }
}

/// Return the first set bit in `[start, size)`, or `size` if none exists.
///
/// # Safety
///
/// Bits below `size` must be readable through `bitmap` whenever the search reaches them.
unsafe fn find_next_bit(bitmap: *const c_ulong, size: usize, start: usize) -> usize {
    if start >= size {
        return size;
    }
    let mut bit = start;
    while bit < size {
        // SAFETY: `bit` is bounded by `size`, whose storage requirement is a caller contract.
        if unsafe { test_bit(bitmap, bit) } {
            return bit;
        }
        bit += 1;
    }
    size
}

#[derive(Clone, Copy)]
struct Region {
    start: u32,
    off: u32,
    group_len: u32,
    end: u32,
    nbits: u32,
}

/// Set all groups described by a parsed list region.
///
/// # Safety
///
/// All bits below `r.nbits` must be writable through `bitmap`.
unsafe fn bitmap_set_region(r: &Region, bitmap: *mut c_ulong) {
    let mut start = r.start;

    loop {
        let span = r.end.wrapping_sub(start).wrapping_add(1);
        let len = span.min(r.off);
        // SAFETY: `bitmap_check_region` has bounded every emitted bit by `r.nbits`.
        unsafe { bitmap_set(bitmap, start, len) };

        let (next, overflow) = start.overflowing_add(r.group_len);
        start = next;
        if overflow || start > r.end {
            break;
        }
    }
}

fn bitmap_check_region(r: &Region) -> i32 {
    if r.start > r.end || r.group_len == 0 || r.off > r.group_len {
        return einval();
    }
    if r.end >= r.nbits {
        return erange();
    }
    0
}

/// Parse a decimal list number or dynamic `N` token.
///
/// Returns `(value, next_index)` or the exact negative kernel errno.
fn bitmap_getnum(bytes: &[u8], index: usize, lastbit: u32) -> Result<(u32, usize), i32> {
    if byte_at(bytes, index) == b'N' {
        return Ok((lastbit, index + 1));
    }

    let mut value = 0u64;
    let mut overflow = false;
    let mut consumed = 0usize;

    // `_parse_integer(..., 10, ...)` accepts only decimal digits here. Its overflow bit is
    // separate from the consumed count, so digit consumption continues after u64 overflow.
    while let Some(digit) = byte_at(bytes, index + consumed).checked_sub(b'0') {
        if digit > 9 {
            break;
        }
        if !overflow {
            match value
                .checked_mul(10)
                .and_then(|product| product.checked_add(digit as u64))
            {
                Some(next) => value = next,
                None => {
                    value = u64::MAX;
                    overflow = true;
                }
            }
        }
        consumed += 1;

        // The upstream helper is limited to INT_MAX characters. Overflow is already guaranteed
        // long before this point for every possible decimal input, so this boundary does not
        // change the public error result.
        if consumed == i32::MAX as usize {
            break;
        }
    }

    if consumed == 0 {
        return Err(einval());
    }
    if overflow || value > u32::MAX as u64 {
        return Err(eoverflow());
    }
    Ok((value as u32, index + consumed))
}

fn bitmap_find_region(bytes: &[u8], mut index: usize) -> Option<usize> {
    while end_of_region_separator(byte_at(bytes, index)) {
        index += 1;
    }
    if end_of_str(byte_at(bytes, index)) {
        None
    } else {
        Some(index)
    }
}

fn strncasecmp_all(bytes: &[u8], index: usize) -> bool {
    // Kernel strncasecmp compares exact bytes first and then ASCII-lowercase bytes. Since the
    // literal is lowercase ASCII, this is equivalent to a three-byte case-insensitive comparison
    // that stops at NUL. `byte_at` supplies the virtual terminator without reading past it.
    byte_at(bytes, index) != 0
        && byte_at(bytes, index + 1) != 0
        && byte_at(bytes, index + 2) != 0
        && ascii_lower(byte_at(bytes, index)) == b'a'
        && ascii_lower(byte_at(bytes, index + 1)) == b'l'
        && ascii_lower(byte_at(bytes, index + 2)) == b'l'
}

/// Parse one list region. `Ok(None)` corresponds to upstream returning a NULL cursor.
fn bitmap_parse_region(bytes: &[u8], index: usize, r: &mut Region) -> Result<Option<usize>, i32> {
    let lastbit = r.nbits.wrapping_sub(1);
    let mut cursor = index;

    if strncasecmp_all(bytes, cursor) {
        r.start = 0;
        r.end = lastbit;
        cursor += 3;
    } else {
        let (start, next) = bitmap_getnum(bytes, cursor, lastbit)?;
        r.start = start;
        cursor = next;

        if end_of_region(byte_at(bytes, cursor)) {
            // `no_end` falls through to `no_pattern` upstream.
            r.end = r.start;
            r.off = r.end.wrapping_add(1);
            r.group_len = r.end.wrapping_add(1);
            return Ok(if end_of_str(byte_at(bytes, cursor)) {
                None
            } else {
                Some(cursor)
            });
        }

        if byte_at(bytes, cursor) != b'-' {
            return Err(einval());
        }
        let (end, next) = bitmap_getnum(bytes, cursor + 1, lastbit)?;
        r.end = end;
        cursor = next;
    }

    // check_pattern:
    if end_of_region(byte_at(bytes, cursor)) {
        // no_pattern:
        r.off = r.end.wrapping_add(1);
        r.group_len = r.end.wrapping_add(1);
        return Ok(if end_of_str(byte_at(bytes, cursor)) {
            None
        } else {
            Some(cursor)
        });
    }

    if byte_at(bytes, cursor) != b':' {
        return Err(einval());
    }
    let (off, next) = bitmap_getnum(bytes, cursor + 1, lastbit)?;
    r.off = off;
    cursor = next;

    if byte_at(bytes, cursor) != b'/' {
        return Err(einval());
    }
    let (group_len, next) = bitmap_getnum(bytes, cursor + 1, lastbit)?;
    r.group_len = group_len;
    cursor = next;

    if !end_of_region(byte_at(bytes, cursor)) {
        return Err(einval());
    }

    Ok(if end_of_str(byte_at(bytes, cursor)) {
        None
    } else {
        Some(cursor)
    })
}

/// Parse list bytes into an already-zeroed bitmap.
///
/// # Safety
///
/// `maskp` must be writable for `nmaskbits` bits.
unsafe fn bitmap_parselist_bytes(bytes: &[u8], maskp: *mut c_ulong, nmaskbits: c_int) -> i32 {
    let mut region = Region {
        start: 0,
        off: 0,
        group_len: 0,
        end: 0,
        nbits: nmaskbits as u32,
    };
    let mut cursor = Some(0usize);

    while let Some(index) = cursor {
        let Some(region_start) = bitmap_find_region(bytes, index) else {
            return 0;
        };

        cursor = match bitmap_parse_region(bytes, region_start, &mut region) {
            Ok(next) => next,
            Err(error) => return error,
        };

        let ret = bitmap_check_region(&region);
        if ret != 0 {
            return ret;
        }

        // SAFETY: the region was bounded by `nbits` immediately above.
        unsafe { bitmap_set_region(&region, maskp) };
    }

    0
}

/// Read a byte in the already length-validated input prefix.
///
/// # Safety
///
/// `index` must be less than the validated prefix length.
unsafe fn input_byte(start: *const c_char, index: usize) -> u8 {
    // SAFETY: bounded by the caller against the validated input prefix.
    unsafe { *start.add(index) }
}

/// Scan the same prefix selected by `strnchrnul(start, buflen, '\n')`.
///
/// # Safety
///
/// `start` must satisfy the same upstream input contract: bytes are readable until the first
/// NUL/newline or for `buflen` bytes when neither occurs earlier.
unsafe fn hex_input_len(start: *const c_char, buflen: c_uint) -> usize {
    let mut len = 0usize;
    while len < buflen as usize {
        // SAFETY: this is the same read sequence performed by upstream strnchrnul().
        let c = unsafe { input_byte(start, len) };
        if c == 0 || c == b'\n' {
            break;
        }
        len += 1;
    }
    len
}

/// Parse one hexadecimal u32 chunk backwards from `end` (inclusive).
///
/// On success returns `(value, next_end)`, where `next_end` is the preceding separator index or
/// `-1` when the beginning of input was consumed.
///
/// # Safety
///
/// Indexes up to the original `end` must be readable through `start`.
unsafe fn bitmap_get_x32_reverse(start: *const c_char, end: usize) -> Result<(u32, isize), i32> {
    let mut ret = 0u32;
    let mut pos = end as isize;
    let mut shift = 0u32;

    while shift < 32 {
        // SAFETY: `pos` is within the validated prefix on every digit read.
        let c = hex_to_bin(unsafe { input_byte(start, pos as usize) });
        if c < 0 {
            return Err(einval());
        }
        ret |= (c as u32) << shift;

        if pos == 0 {
            return Ok((ret, -1));
        }
        pos -= 1;
        // SAFETY: `pos` is still inside the validated input prefix.
        if end_of_region_separator(unsafe { input_byte(start, pos as usize) }) {
            return Ok((ret, pos));
        }
        shift += 4;
    }

    // After eight digits, a preceding hexadecimal digit is overflow; any other non-separator is
    // an illegal character. The preceding byte exists here because the success cases above exit
    // whenever the beginning or a separator was reached.
    // SAFETY: see the loop invariant above.
    let c = hex_to_bin(unsafe { input_byte(start, pos as usize) });
    Err(if c >= 0 { eoverflow() } else { einval() })
}

#[inline]
fn bits_to_u32_positive(nmaskbits: c_int) -> i32 {
    // Positive signed input is first converted to an unsigned size type in the upstream macro;
    // for nonnegative `int`, this is ordinary ceil division and cannot overflow u32.
    (((nmaskbits as u32) + 31) / 32) as i32
}

#[inline]
fn chunk_u32_index(chunk: usize) -> usize {
    // On 64-bit big-endian targets the low logical u32 lane is the second u32 in each unsigned
    // long. This is exactly the upstream `chunk ^ 1` conditional. All other targets are direct.
    if cfg!(all(target_pointer_width = "64", target_endian = "big")) {
        chunk ^ 1
    } else {
        chunk
    }
}

/// Store one complete u32 chunk in the same memory lane used by upstream.
///
/// # Safety
///
/// The u32 lane must be writable inside the caller-provided bitmap storage.
unsafe fn store_u32_chunk(bitmap: *mut c_ulong, chunk: usize, value: u32) {
    let index = chunk_u32_index(chunk);
    // SAFETY: unsigned-long bitmap storage is aligned for u32, and `index` is bounded by the
    // caller's chunk-capacity contract. The conditional index exactly reproduces upstream.
    unsafe { bitmap.cast::<u32>().add(index).write(value) };
}

/// Convert an ASCII hexadecimal string into a bitmap.
///
/// # Safety
///
/// `buf` must satisfy the upstream readable-length contract for `buflen`; `dst` must point to
/// writable bitmap storage for `nbits` bits. `nbits` must be nonnegative. Partial writes may be
/// visible when an error is returned, exactly as upstream.
#[export]
#[inline(never)]
pub unsafe extern "C" fn bitmap_parse(
    buf: *const c_char,
    buflen: c_uint,
    dst: *mut c_ulong,
    nbits: c_int,
) -> c_int {
    if nbits < 0 || buf.is_null() || dst.is_null() {
        return einval();
    }

    // SAFETY: caller guarantees the upstream input contract.
    let input_len = unsafe { hex_input_len(buf, buflen) };
    let mut end = input_len as isize - 1;
    let chunks_total = bits_to_u32_positive(nbits);
    let mut chunks = chunks_total;
    let mut chunk = 0usize;

    loop {
        while end >= 0 {
            // SAFETY: nonnegative `end` is within the validated input prefix.
            if end_of_region_separator(unsafe { input_byte(buf, end as usize) }) {
                end -= 1;
            } else {
                break;
            }
        }
        if end < 0 {
            break;
        }

        if chunks == 0 {
            return eoverflow();
        }
        chunks -= 1;

        // SAFETY: `end` is inside the validated input prefix.
        let parsed = unsafe { bitmap_get_x32_reverse(buf, end as usize) };
        let (value, next_end) = match parsed {
            Ok(result) => result,
            Err(error) => return error,
        };

        // SAFETY: the capacity test above limits writes to the u32 chunks covered by `nbits`.
        unsafe { store_u32_chunk(dst, chunk, value) };
        chunk += 1;
        end = next_end;
    }

    // Linux is built with wrapping signed-overflow semantics. The multiplication is therefore
    // deliberately wrapping. If it does wrap, upstream would pass a negative start into the bitmap
    // clearer and corrupt memory; reject that unrepresentable case instead of approximating it.
    let unset_bit = chunks_total.wrapping_sub(chunks).wrapping_mul(32);
    if unset_bit < nbits {
        if unset_bit < 0 {
            return erange();
        }
        // SAFETY: the cleared interval is inside the caller-provided `nbits` bitmap.
        unsafe { bitmap_clear(dst, unset_bit as u32, (nbits - unset_bit) as u32) };
        return 0;
    }

    // SAFETY: the checked tail is bounded by the chunks written above, hence by bitmap storage.
    if unsafe { find_next_bit(dst, unset_bit as usize, nbits as usize) } != unset_bit as usize {
        return eoverflow();
    }

    0
}

/// Convert list-format ASCII to a bitmap.
///
/// # Safety
///
/// `buf` must be a valid NUL-terminated C string and `maskp` must point to writable bitmap
/// storage for `nmaskbits` bits. `nmaskbits` must be nonnegative. The bitmap is zeroed before
/// parsing and partial writes may remain after an error, exactly as upstream.
#[export]
#[inline(never)]
pub unsafe extern "C" fn bitmap_parselist(
    buf: *const c_char,
    maskp: *mut c_ulong,
    nmaskbits: c_int,
) -> c_int {
    if nmaskbits < 0 || buf.is_null() || maskp.is_null() {
        return einval();
    }

    // SAFETY: the caller contract makes `buf` a valid NUL-terminated string for this call.
    let bytes = unsafe { core::ffi::CStr::from_ptr(buf.cast()).to_bytes() };

    // SAFETY: the caller contract covers all words needed for `nmaskbits`.
    unsafe { bitmap_zero(maskp, nmaskbits as u32) };

    // SAFETY: same bitmap storage contract.
    unsafe { bitmap_parselist_bytes(bytes, maskp, nmaskbits) }
}

/// Duplicate a user buffer with a NUL terminator using the upstream mm helper.
///
/// # Safety
///
/// `ubuf` must satisfy the kernel userspace-access contract for `ulen` bytes.
unsafe fn memdup_user_nul(ubuf: *const c_char, ulen: c_uint) -> Result<*mut c_void, i32> {
    // SAFETY: the userspace pointer contract is exactly the upstream helper's contract.
    let data = unsafe { bindings::memdup_user_nul(ubuf.cast::<c_void>(), ulen as usize) };
    if is_err_ptr(data) {
        Err(ptr_err(data))
    } else {
        Ok(data)
    }
}

/// Convert an ASCII hex string in a user buffer into a bitmap.
///
/// # Safety
///
/// `ubuf` is a userspace pointer valid for `ulen` bytes; `dst` must satisfy the bitmap storage
/// contract of [`bitmap_parse`].
#[export]
#[inline(never)]
pub unsafe extern "C" fn bitmap_parse_user(
    ubuf: *const c_char,
    ulen: c_uint,
    dst: *mut c_ulong,
    nbits: c_int,
) -> c_int {
    let buf = match unsafe { memdup_user_nul(ubuf, ulen) } {
        Ok(buf) => buf,
        Err(error) => return error,
    };

    // SAFETY: successful memdup_user_nul returns a NUL-terminated kernel buffer. `dst` is
    // unchanged from the caller and upholds the bitmap contract.
    let ret = unsafe { bitmap_parse(buf.cast::<c_char>(), u32::MAX, dst, nbits) };
    // SAFETY: `buf` was returned by memdup_user_nul and is freed exactly once here.
    unsafe { bindings::kfree(buf) };
    ret
}

/// Convert a user buffer's list-format ASCII string to a bitmap.
///
/// # Safety
///
/// `ubuf` is a userspace pointer valid for `ulen` bytes; `maskp` must satisfy the bitmap storage
/// contract of [`bitmap_parselist`].
#[export]
#[inline(never)]
pub unsafe extern "C" fn bitmap_parselist_user(
    ubuf: *const c_char,
    ulen: c_uint,
    maskp: *mut c_ulong,
    nmaskbits: c_int,
) -> c_int {
    let buf = match unsafe { memdup_user_nul(ubuf, ulen) } {
        Ok(buf) => buf,
        Err(error) => return error,
    };

    // SAFETY: successful memdup_user_nul returns a NUL-terminated kernel buffer. `maskp` is
    // unchanged from the caller and upholds the bitmap contract.
    let ret = unsafe { bitmap_parselist(buf.cast::<c_char>(), maskp, nmaskbits) };
    // SAFETY: `buf` was returned by memdup_user_nul and is freed exactly once here.
    unsafe { bindings::kfree(buf) };
    ret
}

/// Shared implementation of the two print-to-buffer entry points.
///
/// This deliberately uses the same upstream printf formatter and libfs copy helper used by C:
/// `%*pb[l]` is not reimplemented here because it is a `vsprintf.c` dependency, complete with
/// printf width clamping/sign normalization, invalid-pointer formatting, and architecture-width
/// behavior. Reproducing those semantics locally would be an approximation, not exact migration.
///
/// # Safety
///
/// The bitmap pointer and destination buffer must satisfy the upstream API contract. In addition,
/// printf's effective bit width (after width normalization) determines how much of `maskp` is read.
unsafe fn bitmap_print_to_buf(
    list: bool,
    buf: *mut c_char,
    maskp: *const c_ulong,
    nmaskbits: c_int,
    off: c_longlong,
    count: usize,
) -> c_int {
    let fmt = if list {
        b"%*pbl\n\0".as_ptr().cast::<c_char>()
    } else {
        b"%*pb\n\0".as_ptr().cast::<c_char>()
    };

    // SAFETY: the static format strings are NUL-terminated and exactly match upstream. Varargs
    // types are the C int width argument and the bitmap pointer required by `%*pb[l]`.
    let data = unsafe { bindings::kasprintf(bindings::GFP_KERNEL, fmt, nmaskbits, maskp) };
    if data.is_null() {
        return enomem();
    }

    // SAFETY: successful kasprintf returns a NUL-terminated kernel string.
    let len = unsafe { core::ffi::CStr::from_ptr(data.cast()).to_bytes().len() + 1 };
    let mut pos = off;
    // SAFETY: `buf` is writable for `count` bytes under the caller contract; `data` is valid
    // for `len` bytes. `memory_read_from_buffer` implements the exact libfs offset semantics.
    let size = unsafe {
        bindings::memory_read_from_buffer(
            buf.cast::<c_void>(),
            count,
            &mut pos,
            data.cast::<c_void>(),
            len,
        )
    };
    // SAFETY: `data` was returned by kasprintf and is freed exactly once here.
    unsafe { bindings::kfree(data.cast::<c_void>()) };

    // The upstream public return type is int while memory_read_from_buffer returns ssize_t.
    // Rust's `as` conversion is the same two's-complement truncation used by the kernel C build.
    size as c_int
}

/// Convert a bitmap to hexadecimal bitmask format and copy a window of it to `buf`.
///
/// # Safety
///
/// See [`bitmap_print_to_buf`].
#[export]
#[inline(never)]
pub unsafe extern "C" fn bitmap_print_bitmask_to_buf(
    buf: *mut c_char,
    maskp: *const c_ulong,
    nmaskbits: c_int,
    off: c_longlong,
    count: usize,
) -> c_int {
    // SAFETY: forwarded unchanged from the caller under the same contract.
    unsafe { bitmap_print_to_buf(false, buf, maskp, nmaskbits, off, count) }
}

/// Convert a bitmap to decimal list format and copy a window of it to `buf`.
///
/// # Safety
///
/// See [`bitmap_print_to_buf`].
#[export]
#[inline(never)]
pub unsafe extern "C" fn bitmap_print_list_to_buf(
    buf: *mut c_char,
    maskp: *const c_ulong,
    nmaskbits: c_int,
    off: c_longlong,
    count: usize,
) -> c_int {
    // SAFETY: forwarded unchanged from the caller under the same contract.
    unsafe { bitmap_print_to_buf(true, buf, maskp, nmaskbits, off, count) }
}

kernel::export_c_symbol!(bitmap_parse_user);
kernel::export_c_symbol!(bitmap_print_bitmask_to_buf);
kernel::export_c_symbol!(bitmap_print_list_to_buf);
kernel::export_c_symbol!(bitmap_parse);
kernel::export_c_symbol!(bitmap_parselist);
kernel::export_c_symbol!(bitmap_parselist_user);

struct BitmapStrModule;

impl kernel::Module for BitmapStrModule {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(Self)
    }
}

module! {
    type: BitmapStrModule,
    name: "bitmap_str",
    authors: ["Linux kernel contributors", "Linux Rust migration contributors"],
    description: "Bitmap string parsing and printing helpers implemented in Rust",
    license: "GPL",
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(bitmap_str_rust)]
mod tests {
    use super::*;

    const EI: i32 = -(bindings::EINVAL as i32);
    const ER: i32 = -(bindings::ERANGE as i32);
    const EO: i32 = -(bindings::EOVERFLOW as i32);

    fn cstr(bytes: &'static [u8]) -> *const c_char {
        bytes.as_ptr().cast()
    }

    fn logical_bits(bitmap: &[usize; 4], nbits: usize) -> u128 {
        let mut value = 0u128;
        let width = usize::BITS as usize;
        for bit in 0..nbits.min(128) {
            if (bitmap[bit / width] >> (bit % width)) & 1 != 0 {
                value |= 1u128 << bit;
            }
        }
        value
    }

    fn fill_pattern(bitmap: &mut [usize; 4], value: u128) {
        bitmap.fill(0);
        for bit in 0..128 {
            if (value >> bit) & 1 != 0 {
                // SAFETY: the test bitmap has four words, enough for 128 bits on either width.
                unsafe { bitmap_set(bitmap.as_mut_ptr(), bit as u32, 1) };
            }
        }
    }

    fn expect_bits(bitmap: &[usize; 4], expected: u128, nbits: i32) {
        let actual = logical_bits(bitmap, nbits as usize);
        assert_eq!(actual, expected);
    }

    type ListCase = (i32, &'static [u8], u128, i32);

    fn upstream_parselist_cases() -> &'static [ListCase] {
        &[
            (0, b"0\0", 0x1, 8),
            (0, b"1\0", 0x2, 8),
            (0, b"0-15\0", 0x0000ffff, 32),
            (0, b"16-31\0", 0xffff0000, 32),
            (0, b"0-31:1/2\0", 0x55555555, 32),
            (0, b"1-31:1/2\0", 0xaaaaaaaa, 32),
            (0, b"0-31:1/4\0", 0x11111111, 32),
            (0, b"1-31:1/4\0", 0x22222222, 32),
            (0, b"0-31:4/4\0", 0xffffffff, 32),
            (0, b"1-31:4/4\0", 0xfffffffe, 32),
            (0, b"0-31:1/4,32-63:2/4\0", 0x3333333311111111, 64),
            (0, b"0-31:3/4,32-63:4/4\0", 0xffffffff77777777, 64),
            (
                0,
                b"  ,,  0-31:3/4  ,, 32-63:4/4  ,,  \0",
                0xffffffff77777777,
                64,
            ),
            (
                0,
                b"0-31:1/4,32-63:2/4,64-95:3/4,96-127:4/4\0",
                0xffffffff777777773333333311111111,
                128,
            ),
            (0, b"\0", 0, 8),
            (0, b"\n\0", 0, 8),
            (0, b",,  ,,  , ,  ,\0", 0, 8),
            (0, b" ,  ,,  , ,   \0", 0, 8),
            (0, b" ,  ,,  , ,   \n\0", 0, 8),
            (0, b"0-0\0", 0x1, 32),
            (0, b"1-1\0", 0x2, 32),
            (0, b"15-15\0", 0x8000, 32),
            (0, b"31-31\0", 0x80000000, 32),
            (0, b"0-0:0/1\0", 0, 32),
            (0, b"0-0:1/1\0", 0x1, 32),
            (0, b"0-0:1/31\0", 0x1, 32),
            (0, b"0-0:31/31\0", 0x1, 32),
            (0, b"1-1:1/1\0", 0x2, 32),
            (0, b"0-15:16/31\0", 0x0000ffff, 32),
            (0, b"15-15:1/2\0", 0x8000, 32),
            (0, b"15-15:31/31\0", 0x8000, 32),
            (0, b"15-31:1/31\0", 0x8000, 32),
            (0, b"16-31:16/31\0", 0xffff0000, 32),
            (0, b"31-31:31/31\0", 0x80000000, 32),
            (0, b"N-N\0", 0x80000000, 32),
            (0, b"0-0:1/N\0", 0x1, 32),
            (0, b"0-0:N/N\0", 0x1, 32),
            (0, b"0-15:16/N\0", 0x0000ffff, 32),
            (0, b"15-15:N/N\0", 0x8000, 32),
            (0, b"15-N:1/N\0", 0x8000, 32),
            (0, b"16-N:16/N\0", 0xffff0000, 32),
            (0, b"N-N:N/N\0", 0x80000000, 32),
            (0, b"0-N:1/3,1-N:1/3,2-N:1/3\0", 0xffffffff, 32),
            (0, b"0-31:1/3,1-31:1/3,2-31:1/3\0", 0xffffffff, 32),
            (0, b"1-10:8/12,8-31:24/29,0-31:0/3\0", 0xfffffffe, 32),
            (0, b"all\0", 0xffffffff, 32),
            (0, b"0, 1, all,  \0", 0xffffffff, 32),
            (0, b"all:1/2\0", 0x55555555, 32),
            (0, b"ALL:1/2\0", 0x55555555, 32),
            (EI, b"al\0", 0, 8),
            (EI, b"alll\0", 0, 8),
            (EI, b"-1\0", 0, 8),
            (EI, b"-0\0", 0, 8),
            (EI, b"10-1\0", 0, 8),
            (ER, b"8-8\0", 0, 8),
            (ER, b"0-31\0", 0, 8),
            (EI, b"0-31:\0", 0, 32),
            (EI, b"0-31:0\0", 0, 32),
            (EI, b"0-31:0/\0", 0, 32),
            (EI, b"0-31:0/0\0", 0, 32),
            (EI, b"0-31:1/0\0", 0, 32),
            (EI, b"0-31:10/1\0", 0, 32),
            (EO, b"0-98765432123456789:10/1\0", 0, 8),
            (EI, b"a-31\0", 0, 8),
            (EI, b"0-a1\0", 0, 8),
            (EI, b"a-31:10/1\0", 0, 8),
            (EI, b"0-31:a/1\0", 0, 8),
            (EI, b"0-\n\0", 0, 8),
        ]
    }

    #[test]
    fn upstream_parselist_vectors_match() {
        for &(expected_err, input, expected, nbits) in upstream_parselist_cases() {
            let mut bitmap = [!0usize; 4];
            let ret = unsafe { bitmap_parselist(cstr(input), bitmap.as_mut_ptr(), nbits) };
            assert_eq!(ret, expected_err);
            if ret == 0 {
                expect_bits(&bitmap, expected, nbits);
            }
        }
    }

    #[test]
    fn parselist_newline_and_partial_write_edges_are_exact() {
        let mut bitmap = [0usize; 4];

        // Newline is whitespace at a region boundary and is skipped there.
        assert_eq!(
            unsafe { bitmap_parselist(cstr(b"\n1\0"), bitmap.as_mut_ptr(), 8) },
            0
        );
        expect_bits(&bitmap, 0x2, 8);

        // Newline immediately after a region terminates the entire parse.
        bitmap.fill(0);
        assert_eq!(
            unsafe { bitmap_parselist(cstr(b"0\n1\0"), bitmap.as_mut_ptr(), 8) },
            0
        );
        expect_bits(&bitmap, 0x1, 8);

        // Earlier regions remain written after a later error.
        bitmap.fill(!0usize);
        assert_eq!(
            unsafe { bitmap_parselist(cstr(b"0,a\0"), bitmap.as_mut_ptr(), 8) },
            einval()
        );
        expect_bits(&bitmap, 0x1, 8);
    }

    #[test]
    fn parselist_integer_overflow_and_error_precedence_are_exact() {
        let mut bitmap = [0usize; 4];

        assert_eq!(
            unsafe { bitmap_parselist(cstr(b"4294967296\0"), bitmap.as_mut_ptr(), 32) },
            eoverflow()
        );
        assert_eq!(
            unsafe {
                bitmap_parselist(cstr(b"999999999999999999999999\0"), bitmap.as_mut_ptr(), 32)
            },
            eoverflow()
        );

        // The no-pattern end+1 assignment wraps to zero, so group_len==0 is diagnosed before
        // the range check. An explicit nonzero pattern reaches the range check instead.
        assert_eq!(
            unsafe { bitmap_parselist(cstr(b"4294967295\0"), bitmap.as_mut_ptr(), 32) },
            einval()
        );
        assert_eq!(
            unsafe { bitmap_parselist(cstr(b"0-4294967295\0"), bitmap.as_mut_ptr(), 32) },
            einval()
        );
        assert_eq!(
            unsafe {
                bitmap_parselist(
                    cstr(b"4294967295-4294967295:1/1\0"),
                    bitmap.as_mut_ptr(),
                    32,
                )
            },
            erange()
        );

        // checked group-length addition terminates even when the increment is UINT_MAX.
        assert_eq!(
            unsafe { bitmap_parselist(cstr(b"1-31:1/4294967295\0"), bitmap.as_mut_ptr(), 32) },
            0
        );
        expect_bits(&bitmap, 0x2, 32);
    }

    type ParseCase = (i32, &'static [u8], u128, i32);

    fn upstream_parse_cases() -> &'static [ParseCase] {
        &[
            (0, b"\0", 0, 32),
            (0, b" \0", 0, 32),
            (0, b"0\0", 0, 32),
            (0, b"0\n\0", 0, 32),
            (0, b"1\0", 1, 32),
            (0, b"deadbeef\0", 0xdeadbeef, 32),
            (0, b"1,0\0", 0x100000000, 33),
            (0, b"deadbeef,\n,0,1\0", 0xdeadbeef, 96),
            (0, b"deadbeef,1,0\0", 0xdeadbeef0000000100000000, 96),
            (
                0,
                b"baadf00d,deadbeef,1,0\0",
                0xbaadf00ddeadbeef0000000100000000,
                128,
            ),
            (
                0,
                b"badf00d,deadbeef,1,0\0",
                0x0badf00ddeadbeef0000000100000000,
                124,
            ),
            (
                0,
                b"  badf00d,deadbeef,1,0  \0",
                0x0badf00ddeadbeef0000000100000000,
                124,
            ),
            (
                0,
                b" , badf00d,deadbeef,1,0 , \0",
                0x0badf00ddeadbeef0000000100000000,
                124,
            ),
            (
                0,
                b" , badf00d, ,, ,,deadbeef,1,0 , \0",
                0x0badf00ddeadbeef0000000100000000,
                124,
            ),
            (EI, b"goodfood,deadbeef,1,0\0", 0, 128),
            (EO, b"3,0\0", 0, 33),
            (EO, b"123badf00d,deadbeef,1,0\0", 0, 128),
            (EO, b"badf00d,deadbeef,1,0\0", 0, 90),
            (EO, b"fbadf00d,deadbeef,1,0\0", 0, 95),
            (EO, b"badf00d,deadbeef,1,0\0", 0, 100),
        ]
    }

    fn strlen_bytes(bytes: &[u8]) -> u32 {
        bytes.iter().position(|&c| c == 0).unwrap_or(bytes.len()) as u32
    }

    #[test]
    fn upstream_parse_vectors_match() {
        for &(expected_err, input, expected, nbits) in upstream_parse_cases() {
            let mut bitmap = [!0usize; 4];
            let len = strlen_bytes(input);
            let ret = unsafe { bitmap_parse(cstr(input), len, bitmap.as_mut_ptr(), nbits) };
            assert_eq!(ret, expected_err);
            if ret == 0 {
                expect_bits(&bitmap, expected, nbits);
            }
        }

        // This is the upstream NO_LEN variant: UINT_MAX scans to the embedded terminator.
        let input = b"badf00d,deadbeef,1,0\0";
        let mut bitmap = [!0usize; 4];
        assert_eq!(
            unsafe { bitmap_parse(cstr(input), u32::MAX, bitmap.as_mut_ptr(), 124) },
            0
        );
        expect_bits(&bitmap, 0x0badf00ddeadbeef0000000100000000, 124);
    }

    #[test]
    fn parse_input_length_and_newline_edges_are_exact() {
        let mut bitmap = [!0usize; 4];

        // buflen=0 selects an empty input.
        assert_eq!(
            unsafe { bitmap_parse(cstr(b"1\0"), 0, bitmap.as_mut_ptr(), 32) },
            0
        );
        expect_bits(&bitmap, 0, 32);

        // Truncation before a comma means the high chunk is never seen.
        bitmap.fill(!0usize);
        assert_eq!(
            unsafe { bitmap_parse(cstr(b"1,0\0"), 1, bitmap.as_mut_ptr(), 64) },
            0
        );
        expect_bits(&bitmap, 1, 64);

        // An embedded NUL terminates scanning even when buflen includes later bytes.
        bitmap.fill(!0usize);
        assert_eq!(
            unsafe { bitmap_parse(b"1\0ffff".as_ptr().cast(), 6, bitmap.as_mut_ptr(), 64) },
            0
        );
        expect_bits(&bitmap, 1, 64);

        // Newline terminates before reverse parsing, regardless of later separators/chunks.
        bitmap.fill(!0usize);
        assert_eq!(
            unsafe { bitmap_parse(cstr(b"1\n0\0"), 3, bitmap.as_mut_ptr(), 64) },
            0
        );
        expect_bits(&bitmap, 1, 64);
    }

    #[test]
    fn parse_error_precedence_and_partial_writes_are_exact() {
        let mut bitmap = [!0usize; 4];

        // The rightmost/low chunks are written before capacity exhaustion discovers the third chunk.
        assert_eq!(
            unsafe { bitmap_parse(cstr(b"1,0,0\0"), 5, bitmap.as_mut_ptr(), 64) },
            eoverflow()
        );
        expect_bits(&bitmap, 0, 64);

        // Capacity is checked before validating an additional high chunk.
        bitmap.fill(!0usize);
        assert_eq!(
            unsafe { bitmap_parse(cstr(b"x,1\0"), 3, bitmap.as_mut_ptr(), 32) },
            eoverflow()
        );
        // The high lane beyond the 32-bit API width is don't-care and remains poisoned.
        expect_bits(&bitmap, 0xffffffff00000001, 64);

        // But an invalid low chunk is diagnosed before any later chunk is examined.
        bitmap.fill(!0usize);
        assert_eq!(
            unsafe { bitmap_parse(cstr(b"1,x\0"), 3, bitmap.as_mut_ptr(), 64) },
            einval()
        );
        assert_eq!(logical_bits(&bitmap, 64), (1u128 << 64) - 1);

        // Nine digits overflow even when the numeric value would still be zero.
        bitmap.fill(0);
        assert_eq!(
            unsafe { bitmap_parse(cstr(b"000000000\0"), 9, bitmap.as_mut_ptr(), 32) },
            eoverflow()
        );

        // Whitespace is a chunk separator, not a character ignored inside a chunk.
        bitmap.fill(0);
        assert_eq!(
            unsafe { bitmap_parse(cstr(b"de adbeef\0"), 9, bitmap.as_mut_ptr(), 64) },
            0
        );
        expect_bits(&bitmap, 0xde00adbeef, 64);
    }

    #[test]
    fn print_bitmask_and_list_exact_output_and_offsets() {
        let mut bitmap = [0usize; 4];
        fill_pattern(&mut bitmap, 0x3333333311111111);
        let mut out = [0u8; 256];

        let mask = b"33333333,11111111\n";
        let n = unsafe {
            bitmap_print_bitmask_to_buf(out.as_mut_ptr().cast(), bitmap.as_ptr(), 64, 0, out.len())
        };
        assert_eq!(n as usize, mask.len() + 1);
        assert_eq!(&out[..mask.len()], mask);
        assert_eq!(out[mask.len()], 0);

        let list = b"0,4,8,12,16,20,24,28,32-33,36-37,40-41,44-45,48-49,52-53,56-57,60-61\n";
        out.fill(0xaa);
        let n = unsafe {
            bitmap_print_list_to_buf(out.as_mut_ptr().cast(), bitmap.as_ptr(), 64, 0, out.len())
        };
        assert_eq!(n as usize, list.len() + 1);
        assert_eq!(&out[..list.len()], list);
        assert_eq!(out[list.len()], 0);

        // A nonzero offset copies the corresponding byte window, including no implicit NUL.
        out.fill(0xaa);
        let n =
            unsafe { bitmap_print_list_to_buf(out.as_mut_ptr().cast(), bitmap.as_ptr(), 64, 1, 4) };
        assert_eq!(n, 4);
        assert_eq!(&out[..4], &list[1..5]);

        assert_eq!(
            unsafe { bitmap_print_list_to_buf(out.as_mut_ptr().cast(), bitmap.as_ptr(), 64, 0, 0) },
            0
        );
        assert_eq!(
            unsafe {
                bitmap_print_list_to_buf(out.as_mut_ptr().cast(), bitmap.as_ptr(), 64, -1, 4)
            },
            einval()
        );
        assert_eq!(
            unsafe {
                bitmap_print_list_to_buf(
                    out.as_mut_ptr().cast(),
                    bitmap.as_ptr(),
                    64,
                    (list.len() + 2) as i64,
                    4,
                )
            },
            0
        );
    }

    #[test]
    fn print_widths_and_logical_chunk_order_are_exact() {
        let mut bitmap = [0usize; 4];
        // Only logical bit zero is set. Hex output remains architecture-independent.
        fill_pattern(&mut bitmap, 1);
        let mut out = [0u8; 128];

        let n = unsafe {
            bitmap_print_bitmask_to_buf(out.as_mut_ptr().cast(), bitmap.as_ptr(), 64, 0, out.len())
        };
        let expected = b"00000000,00000001\n";
        assert_eq!(n as usize, expected.len() + 1);
        assert_eq!(&out[..expected.len()], expected);

        // A 33-bit mask uses a one-digit leading partial chunk followed by an eight-digit chunk.
        out.fill(0);
        let n = unsafe {
            bitmap_print_bitmask_to_buf(out.as_mut_ptr().cast(), bitmap.as_ptr(), 33, 0, out.len())
        };
        let expected = b"0,00000001\n";
        assert_eq!(n as usize, expected.len() + 1);
        assert_eq!(&out[..expected.len()], expected);

        // Zero bits produce an empty bitmap payload followed by the newline.
        out.fill(0);
        let n = unsafe {
            bitmap_print_bitmask_to_buf(out.as_mut_ptr().cast(), bitmap.as_ptr(), 0, 0, out.len())
        };
        assert_eq!(n, 2);
        assert_eq!(&out[..2], b"\n\0");
    }
}
