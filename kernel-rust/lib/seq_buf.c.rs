// SPDX-License-Identifier: GPL-2.0
//! Source-level Rust implementation of lib/seq_buf.c.

#![allow(missing_docs)]
#![allow(unsafe_op_in_unsafe_fn)]
#![allow(dead_code)]

use core::ffi::{c_char, c_int, c_uint, c_ulong, c_void, VaList};

const EBUSY: c_int = -16;
const EFAULT: c_int = -14;
const MAX_MEMHEX_BYTES: c_uint = 8;
const HEX_CHARS: usize = 17;

#[repr(C)]
pub struct SeqBuf {
    pub buffer: *mut c_char,
    pub size: usize,
    pub len: usize,
}

extern "C" {
    fn vsnprintf(buf: *mut c_char, size: usize, fmt: *const c_char, ap: VaList<'_>) -> c_int;
    fn memcpy(dst: *mut c_void, src: *const c_void, n: usize) -> *mut c_void;
    fn strlen(s: *const c_char) -> usize;
    fn strchr(s: *const c_char, c: c_int) -> *mut c_char;
    fn _printk(fmt: *const c_char, ...) -> c_int;
    fn seq_write(seq: *mut c_void, data: *const c_void, len: usize) -> c_int;
    fn d_path(path: *const c_void, buf: *mut c_char, buflen: c_int) -> *mut c_char;
    fn seq_mangle_path(s: *mut c_char, p: *const c_char, esc: *const c_char) -> *mut c_char;
    fn hex_dump_to_buffer(
        buf: *const c_void,
        len: usize,
        rowsize: c_int,
        groupsize: c_int,
        linebuf: *mut c_char,
        linebuflen: usize,
        ascii: bool,
    ) -> c_int;
    fn _copy_to_user(to: *mut c_void, from: *const c_void, n: c_ulong) -> c_ulong;
    static hex_asc: [c_char; 16];
}

#[inline]
unsafe fn seq_buf_used(s: *const SeqBuf) -> c_uint {
    if (*s).len < (*s).size {
        (*s).len as c_uint
    } else {
        (*s).size as c_uint
    }
}

#[inline]
unsafe fn seq_buf_has_overflowed(s: *const SeqBuf) -> bool {
    (*s).len > (*s).size
}

#[inline]
unsafe fn seq_buf_set_overflow(s: *mut SeqBuf) {
    (*s).len = (*s).size.wrapping_add(1);
}

#[inline]
unsafe fn seq_buf_buffer_left(s: *const SeqBuf) -> c_uint {
    if seq_buf_has_overflowed(s) {
        0
    } else {
        (*s).size.wrapping_sub((*s).len) as c_uint
    }
}

#[inline]
unsafe fn seq_buf_can_fit(s: *const SeqBuf, len: usize) -> bool {
    (*s).len.wrapping_add(len) <= (*s).size
}

#[inline]
unsafe fn seq_buf_get_buf(s: *mut SeqBuf, bufp: *mut *mut c_char) -> usize {
    if (*s).len < (*s).size {
        *bufp = (*s).buffer.add((*s).len);
        (*s).size.wrapping_sub((*s).len)
    } else {
        *bufp = core::ptr::null_mut();
        0
    }
}

#[inline]
unsafe fn seq_buf_commit(s: *mut SeqBuf, num: c_int) {
    if num < 0 {
        seq_buf_set_overflow(s);
    } else {
        (*s).len = (*s).len.wrapping_add(num as usize);
    }
}

#[inline]
unsafe fn seq_buf_str(s: *mut SeqBuf) -> *const c_char {
    if seq_buf_buffer_left(s) != 0 {
        *(*s).buffer.add((*s).len) = 0;
    } else {
        *(*s).buffer.add((*s).size.wrapping_sub(1)) = 0;
    }
    (*s).buffer
}

#[no_mangle]
pub unsafe extern "C" fn seq_buf_print_seq(m: *mut c_void, s: *mut SeqBuf) -> c_int {
    let len = seq_buf_used(s);
    seq_write(m, (*s).buffer as *const c_void, len as usize)
}

#[no_mangle]
pub unsafe extern "C" fn seq_buf_vprintf(
    s: *mut SeqBuf,
    fmt: *const c_char,
    args: VaList<'_>,
) -> c_int {
    if (*s).len < (*s).size {
        let len = vsnprintf(
            (*s).buffer.add((*s).len),
            (*s).size.wrapping_sub((*s).len),
            fmt,
            args,
        );
        if (*s).len.wrapping_add(len as isize as usize) < (*s).size {
            (*s).len = (*s).len.wrapping_add(len as isize as usize);
            return 0;
        }
    }
    seq_buf_set_overflow(s);
    -1
}

#[no_mangle]
pub unsafe extern "C" fn seq_buf_printf(
    s: *mut SeqBuf,
    fmt: *const c_char,
    args: ...,
) -> c_int {
    seq_buf_vprintf(s, fmt, args)
}

#[no_mangle]
pub unsafe extern "C" fn seq_buf_do_printk(s: *mut SeqBuf, lvl: *const c_char) {
    if (*s).size == 0 || (*s).len == 0 {
        return;
    }
    let mut start = seq_buf_str(s);
    loop {
        let lf = strchr(start, b'\n' as c_int);
        if lf.is_null() {
            break;
        }
        let len = lf.offset_from(start).wrapping_add(1) as c_int;
        _printk(
            b"%s%.*s\0".as_ptr() as *const c_char,
            lvl,
            len,
            start,
        );
        start = lf.wrapping_add(1);
    }
    if *start != 0 {
        _printk(
            b"%s%s\n\0".as_ptr() as *const c_char,
            lvl,
            start,
        );
    }
}

#[no_mangle]
pub unsafe extern "C" fn seq_buf_puts(s: *mut SeqBuf, str_: *const c_char) -> c_int {
    let len = strlen(str_).wrapping_add(1);
    if seq_buf_can_fit(s, len) {
        memcpy(
            (*s).buffer.add((*s).len) as *mut c_void,
            str_ as *const c_void,
            len,
        );
        (*s).len = (*s).len.wrapping_add(len.wrapping_sub(1));
        return 0;
    }
    seq_buf_set_overflow(s);
    -1
}

#[no_mangle]
pub unsafe extern "C" fn seq_buf_putc(s: *mut SeqBuf, c: u8) -> c_int {
    if seq_buf_can_fit(s, 1) {
        *(*s).buffer.add((*s).len) = c as c_char;
        (*s).len = (*s).len.wrapping_add(1);
        return 0;
    }
    seq_buf_set_overflow(s);
    -1
}

#[no_mangle]
pub unsafe extern "C" fn seq_buf_putmem(
    s: *mut SeqBuf,
    mem: *const c_void,
    len: c_uint,
) -> c_int {
    if seq_buf_can_fit(s, len as usize) {
        memcpy(
            (*s).buffer.add((*s).len) as *mut c_void,
            mem,
            len as usize,
        );
        (*s).len = (*s).len.wrapping_add(len as usize);
        return 0;
    }
    seq_buf_set_overflow(s);
    -1
}

#[no_mangle]
pub unsafe extern "C" fn seq_buf_putmem_hex(
    s: *mut SeqBuf,
    mem: *const c_void,
    mut len: c_uint,
) -> c_int {
    let mut hex = core::mem::MaybeUninit::<[u8; HEX_CHARS]>::uninit();
    let hexp = hex.as_mut_ptr() as *mut u8;
    let mut data = mem as *const u8;
    while len != 0 {
        let start_len = if len < MAX_MEMHEX_BYTES { len } else { MAX_MEMHEX_BYTES };
        let mut i: c_int = start_len.wrapping_sub(1) as c_int;
        let mut j: c_int = 0;
        while i >= 0 {
            let b = *data.add(i as usize);
            *hexp.add(j as usize) =
                *hex_asc.as_ptr().add(((b & 0xf0) >> 4) as usize) as u8;
            j = j.wrapping_add(1);
            *hexp.add(j as usize) = *hex_asc.as_ptr().add((b & 0x0f) as usize) as u8;
            j = j.wrapping_add(1);
            i = i.wrapping_sub(1);
        }
        if j == 0 || (j as c_uint) / 2 > len {
            break;
        }
        *hexp.add(j as usize) = b' ';
        j = j.wrapping_add(1);
        seq_buf_putmem(s, hexp as *const c_void, j as c_uint);
        if seq_buf_has_overflowed(s) {
            return -1;
        }
        len = len.wrapping_sub(start_len);
        data = data.add(start_len as usize);
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn seq_buf_path(
    s: *mut SeqBuf,
    path: *const c_void,
    esc: *const c_char,
) -> c_int {
    let mut buf: *mut c_char = core::ptr::null_mut();
    let size = seq_buf_get_buf(s, &mut buf);
    let mut res: c_int = -1;
    if size != 0 {
        let p = d_path(path, buf, size as c_int);
        if (p as usize) < (usize::MAX - 4095usize) {
            let end = seq_mangle_path(buf, p, esc);
            if !end.is_null() {
                res = end.offset_from(buf) as c_int;
            }
        }
    }
    seq_buf_commit(s, res);
    res
}

#[no_mangle]
pub unsafe extern "C" fn seq_buf_to_user(
    s: *mut SeqBuf,
    ubuf: *mut c_char,
    start: usize,
    mut cnt: c_int,
) -> c_int {
    if cnt == 0 {
        return 0;
    }
    let mut len = seq_buf_used(s) as c_int;
    if (len as usize) <= start {
        return EBUSY;
    }
    len = len.wrapping_sub(start as c_int);
    if cnt > len {
        cnt = len;
    }
    let ret = _copy_to_user(
        ubuf as *mut c_void,
        (*s).buffer.add(start) as *const c_void,
        cnt as c_ulong,
    );
    if ret == cnt as c_ulong {
        return EFAULT;
    }
    cnt.wrapping_sub(ret as c_int)
}

#[no_mangle]
pub unsafe extern "C" fn seq_buf_hex_dump(
    s: *mut SeqBuf,
    prefix_str: *const c_char,
    prefix_type: c_int,
    mut rowsize: c_int,
    groupsize: c_int,
    buf: *const c_void,
    len: usize,
    ascii: bool,
) -> c_int {
    let ptr = buf as *const u8;
    let mut linebuf = core::mem::MaybeUninit::<[u8; 32 * 3 + 2 + 32 + 1]>::uninit();
    let linebuf_ptr = linebuf.as_mut_ptr() as *mut u8;
    if rowsize != 16 && rowsize != 32 {
        rowsize = 16;
    }
    let mut remaining = len as c_int;
    let mut i: c_int = 0;
    while (i as usize) < len {
        let linelen = if remaining < rowsize { remaining } else { rowsize };
        remaining = remaining.wrapping_sub(rowsize);
        hex_dump_to_buffer(
            ptr.add(i as usize) as *const c_void,
            linelen as usize,
            rowsize,
            groupsize,
            linebuf_ptr as *mut c_char,
            32 * 3 + 2 + 32 + 1,
            ascii,
        );
        let ret = match prefix_type {
            1 => seq_buf_printf(
                s,
                b"%s%p: %s\n\0".as_ptr() as *const c_char,
                prefix_str,
                ptr.add(i as usize) as *const c_void,
                linebuf_ptr as *const c_char,
            ),
            2 => seq_buf_printf(
                s,
                b"%s%.8x: %s\n\0".as_ptr() as *const c_char,
                prefix_str,
                i as c_uint,
                linebuf_ptr as *const c_char,
            ),
            _ => seq_buf_printf(
                s,
                b"%s%s\n\0".as_ptr() as *const c_char,
                prefix_str,
                linebuf_ptr as *const c_char,
            ),
        };
        if ret != 0 {
            return ret;
        }
        i = i.wrapping_add(rowsize);
    }
    0
}

kernel::export_c_symbol_gpl!(seq_buf_printf);
kernel::export_c_symbol_gpl!(seq_buf_do_printk);
kernel::export_c_symbol_gpl!(seq_buf_puts);
kernel::export_c_symbol_gpl!(seq_buf_putc);
kernel::export_c_symbol_gpl!(seq_buf_putmem);
kernel::export_c_symbol_gpl!(seq_buf_putmem_hex);
kernel::export_c_symbol_gpl!(seq_buf_path);
kernel::export_c_symbol_gpl!(seq_buf_hex_dump);
