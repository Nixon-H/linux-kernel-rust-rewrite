// SPDX-License-Identifier: GPL-2.0-only
//! Source-level Rust implementation of lib/bitmap-str.c.

#![allow(missing_docs)]
#![allow(unsafe_op_in_unsafe_fn)]

use core::ffi::{c_char, c_int, c_long, c_uint, c_ulong, c_void};

const EINVAL: c_int = -22;
const ERANGE: c_int = -34;
const EOVERFLOW: c_int = -75;
const ENOMEM: c_int = -12;
const KSTRTOX_OVERFLOW: c_uint = 1 << 31;
const GFP_KERNEL: c_uint = 0xcc0;
const BITS_PER_LONG: c_uint = 64;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Region {
    start: c_uint,
    off: c_uint,
    group_len: c_uint,
    end: c_uint,
    nbits: c_uint,
}

extern "C" {
    fn memdup_user_nul(src: *const c_void, len: usize) -> *mut c_char;
    fn kfree(obj: *const c_void);
    fn kasprintf(gfp: c_uint, fmt: *const c_char, ...) -> *mut c_char;
    fn memory_read_from_buffer(
        to: *mut c_void,
        count: usize,
        ppos: *mut c_long,
        from: *const c_void,
        available: usize,
    ) -> isize;
    fn strlen(s: *const c_char) -> usize;
    fn memset(s: *mut c_void, c: c_int, n: usize) -> *mut c_void;
    fn strncasecmp(s1: *const c_char, s2: *const c_char, n: usize) -> c_int;
    fn strnchrnul(s: *const c_char, n: usize, c: c_int) -> *mut c_char;
    fn __bitmap_set(map: *mut c_ulong, start: c_uint, len: c_int);
    fn __bitmap_clear(map: *mut c_ulong, start: c_uint, len: c_int);
    fn _find_next_bit(addr: *const c_ulong, nbits: c_ulong, offset: c_ulong) -> c_ulong;
    fn _parse_integer_limit(
        s: *const c_char,
        base: c_uint,
        res: *mut u64,
        max_chars: usize,
        init: u64,
    ) -> c_uint;
    fn hex_to_bin(ch: u8) -> c_int;
    static _ctype: [u8; 0];
}

#[inline]
unsafe fn is_space(c: c_char) -> bool {
    (*_ctype.as_ptr().add((c as u8 as usize).wrapping_add(1)) & 0x20) != 0
}

#[inline]
unsafe fn is_region(c: c_char) -> bool {
    is_space(c) || c as u8 == b','
}

#[inline]
unsafe fn is_str_end(c: c_char) -> bool {
    c == 0 || c as u8 == b'\n'
}

#[inline]
unsafe fn end_of_region(c: c_char) -> bool {
    is_region(c) || is_str_end(c)
}

#[inline]
fn err_ptr(code: c_int) -> *const c_char {
    code as isize as *const c_char
}

#[inline]
fn ptr_err(p: *const c_char) -> c_int {
    p as isize as c_int
}

#[inline]
unsafe fn min_u32(a: c_uint, b: c_uint) -> c_uint {
    if a < b { a } else { b }
}

#[inline]
fn bits_to_u32(nbits: c_uint) -> c_int {
    (nbits.wrapping_add(31) / 32) as c_int
}

#[inline]
unsafe fn bitmap_zero(mask: *mut c_ulong, nbits: c_uint) {
    let len = (nbits as usize).wrapping_add((BITS_PER_LONG - 1) as usize)
        .wrapping_div(BITS_PER_LONG as usize).wrapping_mul(8);
    if len != 0 {
        memset(mask as *mut c_void, 0, len);
    }
}

#[inline]
unsafe fn bitmap_set(mask: *mut c_ulong, start: c_uint, nbits: c_uint) {
    __bitmap_set(mask, start, nbits as c_int);
}

#[inline]
unsafe fn bitmap_clear(mask: *mut c_ulong, start: c_uint, nbits: c_uint) {
    __bitmap_clear(mask, start, nbits as c_int);
}

#[inline]
unsafe fn find_next_bit(mask: *const c_ulong, size: c_ulong, offset: c_ulong) -> c_ulong {
    _find_next_bit(mask, size, offset)
}

#[no_mangle]
pub unsafe extern "C" fn bitmap_parse_user(
    ubuf: *const c_void,
    ulen: c_uint,
    maskp: *mut c_ulong,
    nmaskbits: c_int,
) -> c_int {
    let buf = memdup_user_nul(ubuf, ulen as usize);
    if (buf as usize) >= (usize::MAX - 4095usize) {
        return ptr_err(buf);
    }
    let ret = bitmap_parse(buf, u32::MAX, maskp, nmaskbits);
    kfree(buf as *const c_void);
    ret
}

unsafe fn bitmap_print_to_buf(
    list: bool,
    buf: *mut c_char,
    maskp: *const c_ulong,
    nmaskbits: c_int,
    mut off: c_long,
    count: usize,
) -> c_int {
    let fmt: *const c_char = if list {
        b"%*pbl\n\0".as_ptr() as *const c_char
    } else {
        b"%*pb\n\0".as_ptr() as *const c_char
    };
    let data = kasprintf(GFP_KERNEL, fmt, nmaskbits, maskp);
    if data.is_null() {
        return ENOMEM;
    }
    let size = memory_read_from_buffer(
        buf as *mut c_void,
        count,
        &mut off,
        data as *const c_void,
        strlen(data).wrapping_add(1),
    );
    kfree(data as *const c_void);
    size as c_int
}

#[no_mangle]
pub unsafe extern "C" fn bitmap_print_bitmask_to_buf(
    buf: *mut c_char,
    maskp: *const c_ulong,
    nmaskbits: c_int,
    off: c_long,
    count: usize,
) -> c_int {
    bitmap_print_to_buf(false, buf, maskp, nmaskbits, off, count)
}

#[no_mangle]
pub unsafe extern "C" fn bitmap_print_list_to_buf(
    buf: *mut c_char,
    maskp: *const c_ulong,
    nmaskbits: c_int,
    off: c_long,
    count: usize,
) -> c_int {
    bitmap_print_to_buf(true, buf, maskp, nmaskbits, off, count)
}

unsafe fn bitmap_set_region(r: *const Region, bitmap: *mut c_ulong) {
    let end = (*r).end;
    let mut start = (*r).start;
    loop {
        let span = end.wrapping_sub(start).wrapping_add(1);
        let len = min_u32(span, (*r).off);
        bitmap_set(bitmap, start, len);
        let sum = start.overflowing_add((*r).group_len);
        if sum.1 {
            break;
        }
        start = sum.0;
        if start > end {
            break;
        }
    }
}

unsafe fn bitmap_check_region(r: *const Region) -> c_int {
    if (*r).start > (*r).end || (*r).group_len == 0 || (*r).off > (*r).group_len {
        return EINVAL;
    }
    if (*r).end >= (*r).nbits {
        return ERANGE;
    }
    0
}

unsafe fn bitmap_getnum(
    str: *const c_char,
    num: *mut c_uint,
    lastbit: c_uint,
) -> *const c_char {
    if *str as u8 == b'N' {
        *num = lastbit;
        return str.wrapping_add(1);
    }
    let mut n: u64 = 0;
    let len = _parse_integer_limit(str, 10, &mut n, i32::MAX as usize, 0);
    if len == 0 {
        return err_ptr(EINVAL);
    }
    if (len & KSTRTOX_OVERFLOW) != 0 || n != (n as c_uint as u64) {
        return err_ptr(EOVERFLOW);
    }
    *num = n as c_uint;
    str.wrapping_add(len as usize)
}

unsafe fn bitmap_find_region(mut str: *const c_char) -> *const c_char {
    while is_region(*str) {
        str = str.wrapping_add(1);
    }
    if is_str_end(*str) { core::ptr::null() } else { str }
}

unsafe fn bitmap_find_region_reverse(
    start: *const c_char,
    mut end: *const c_char,
) -> *const c_char {
    while start <= end && is_region(*end) {
        end = end.wrapping_sub(1);
    }
    end
}

unsafe fn bitmap_parse_region(mut str: *const c_char, r: *mut Region) -> *const c_char {
    let lastbit = (*r).nbits.wrapping_sub(1);
    if strncasecmp(str, b"all\0".as_ptr() as *const c_char, 3) == 0 {
        (*r).start = 0;
        (*r).end = lastbit;
        str = str.wrapping_add(3);
    } else {
        str = bitmap_getnum(str, &mut (*r).start, lastbit);
        if (str as usize) >= (usize::MAX - 4095usize) {
            return str;
        }
        if end_of_region(*str) {
            (*r).end = (*r).start;
            (*r).off = (*r).end.wrapping_add(1);
            (*r).group_len = (*r).end.wrapping_add(1);
            return if is_str_end(*str) { core::ptr::null() } else { str };
        }
        if *str as u8 != b'-' {
            return err_ptr(EINVAL);
        }
        str = bitmap_getnum(str.wrapping_add(1), &mut (*r).end, lastbit);
        if (str as usize) >= (usize::MAX - 4095usize) {
            return str;
        }
    }

    if end_of_region(*str) {
        (*r).off = (*r).end.wrapping_add(1);
        (*r).group_len = (*r).end.wrapping_add(1);
        return if is_str_end(*str) { core::ptr::null() } else { str };
    }
    if *str as u8 != b':' {
        return err_ptr(EINVAL);
    }
    str = bitmap_getnum(str.wrapping_add(1), &mut (*r).off, lastbit);
    if (str as usize) >= (usize::MAX - 4095usize) {
        return str;
    }
    if *str as u8 != b'/' {
        return err_ptr(EINVAL);
    }
    str = bitmap_getnum(str.wrapping_add(1), &mut (*r).group_len, lastbit);
    if (str as usize) >= (usize::MAX - 4095usize) {
        return str;
    }
    if !end_of_region(*str) {
        return err_ptr(EINVAL);
    }
    if is_str_end(*str) { core::ptr::null() } else { str }
}

#[no_mangle]
pub unsafe extern "C" fn bitmap_parselist(
    mut buf: *const c_char,
    maskp: *mut c_ulong,
    nmaskbits: c_int,
) -> c_int {
    let mut r = Region::default();
    r.nbits = nmaskbits as c_uint;
    bitmap_zero(maskp, r.nbits);
    while !buf.is_null() {
        buf = bitmap_find_region(buf);
        if buf.is_null() {
            return 0;
        }
        buf = bitmap_parse_region(buf, &mut r);
        if (buf as usize) >= (usize::MAX - 4095usize) {
            return ptr_err(buf);
        }
        let ret = bitmap_check_region(&r) as c_long;
        if ret != 0 {
            return ret as c_int;
        }
        bitmap_set_region(&r, maskp);
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn bitmap_parselist_user(
    ubuf: *const c_void,
    ulen: c_uint,
    maskp: *mut c_ulong,
    nmaskbits: c_int,
) -> c_int {
    let buf = memdup_user_nul(ubuf, ulen as usize);
    if (buf as usize) >= (usize::MAX - 4095usize) {
        return ptr_err(buf);
    }
    let ret = bitmap_parselist(buf, maskp, nmaskbits);
    kfree(buf as *const c_void);
    ret
}

unsafe fn bitmap_get_x32_reverse(
    start: *const c_char,
    mut end: *const c_char,
    num: *mut u32,
) -> *const c_char {
    let mut ret: u32 = 0;
    let mut i = 0;
    while i < 32 {
        let c = hex_to_bin(*end as u8);
        if c < 0 {
            return err_ptr(EINVAL);
        }
        ret |= (c as u32) << i;
        if start > end || is_region(*end) {
            *num = ret;
            return end;
        }
        end = end.wrapping_sub(1);
        i += 4;
    }
    err_ptr(if hex_to_bin(*end as u8) >= 0 { EOVERFLOW } else { EINVAL })
}

#[no_mangle]
pub unsafe extern "C" fn bitmap_parse(
    start: *const c_char,
    buflen: c_uint,
    maskp: *mut c_ulong,
    nmaskbits: c_int,
) -> c_int {
    let mut end = strnchrnul(start, buflen as usize, b'\n' as c_int)
        .wrapping_offset(-1) as *const c_char;
    let mut chunks = bits_to_u32(nmaskbits as c_uint);
    let bitmap = maskp as *mut u32;
    let mut chunk: c_int = 0;
    loop {
        end = bitmap_find_region_reverse(start, end);
        if start > end {
            break;
        }
        let old = chunks;
        chunks = chunks.wrapping_sub(1);
        if old == 0 {
            return EOVERFLOW;
        }
        let p = bitmap_get_x32_reverse(start, end, bitmap.wrapping_add(chunk as usize));
        if (p as usize) >= (usize::MAX - 4095usize) {
            return ptr_err(p);
        }
        end = p;
        chunk = chunk.wrapping_add(1);
    }

    let unset_bit = (bits_to_u32(nmaskbits as c_uint).wrapping_sub(chunks)).wrapping_mul(32);
    if unset_bit < nmaskbits {
        bitmap_clear(maskp, unset_bit as c_uint, nmaskbits.wrapping_sub(unset_bit) as c_uint);
        return 0;
    }

    if find_next_bit(maskp, unset_bit as c_ulong, nmaskbits as c_ulong)
        != unset_bit as c_ulong
    {
        return EOVERFLOW;
    }
    0
}

kernel::export_c_symbol!(bitmap_parse_user);
kernel::export_c_symbol!(bitmap_print_bitmask_to_buf);
kernel::export_c_symbol!(bitmap_print_list_to_buf);
kernel::export_c_symbol!(bitmap_parselist);
kernel::export_c_symbol!(bitmap_parselist_user);
kernel::export_c_symbol!(bitmap_parse);
