// SPDX-License-Identifier: GPL-2.0-only
//! scanf parser for the modular `lib/vsprintf.c` port.

use core::ffi::VaList;
use kernel::bindings;
use kernel::ffi::{c_char, c_int, c_longlong, c_ulonglong};

use crate::{
    fast_tolower, isdigit, isodigit, isspace, isxdigit, read_char, INT_MAX, SHRT_MAX,
};
use crate::vsprintf_core::{simple_strntoull, simple_strntoll, skip_atoi};

/// Set one bit in the local 256-bit scanset.
#[inline(always)]
fn set_bit256(bit: u8, set: &mut [usize; 4]) {
    set[(bit / 64) as usize] |= 1usize << (bit % 64);
}

/// Clear one bit in the local 256-bit scanset.
#[inline(always)]
fn clear_bit256(bit: u8, set: &mut [usize; 4]) {
    set[(bit / 64) as usize] &= !(1usize << (bit % 64));
}

/// Test one bit in the local 256-bit scanset.
#[inline(always)]
fn test_bit256(bit: u8, set: &[usize; 4]) -> bool {
    set[(bit / 64) as usize] & (1usize << (bit % 64)) != 0
}

/// Unformat a buffer into a list of arguments.
///
/// # Safety
///
/// Upstream scanf ABI contract: `buf` and `fmt` are valid NUL-terminated
/// strings, and the variable arguments are writable output pointers matching
/// the conversions in `fmt`.
#[no_mangle]
pub(crate) unsafe extern "C" fn vsscanf(
    buf: *const c_char,
    fmt_in: *const c_char,
    mut args: VaList<'_>,
) -> c_int {
    let mut str_pos = buf;
    let mut fmt = fmt_in;
    let mut num: c_int = 0;

    // SAFETY: the caller supplies valid NUL-terminated input and format
    // strings.  Every byte read remains within those upstream string contracts;
    // output-pointer writes are the conversion contracts supplied by the caller.
    unsafe {
        while read_char(fmt) != 0 {
            if isspace(read_char(fmt)) {
                fmt = bindings::skip_spaces(fmt.wrapping_add(1));
                str_pos = bindings::skip_spaces(str_pos);
            }

            if read_char(fmt) != b'%' && read_char(fmt) != 0 {
                let f = read_char(fmt);
                let s = read_char(str_pos);
                fmt = fmt.wrapping_add(1);
                str_pos = str_pos.wrapping_add(1);
                if f != s {
                    break;
                }
                continue;
            }

            if read_char(fmt) == 0 {
                break;
            }
            fmt = fmt.wrapping_add(1);

            if read_char(fmt) == b'*' {
                if read_char(str_pos) == 0 {
                    break;
                }
                while !isspace(read_char(fmt)) && read_char(fmt) != b'%' && read_char(fmt) != 0 {
                    if read_char(fmt) == b'[' {
                        return num;
                    }
                    fmt = fmt.wrapping_add(1);
                }
                while !isspace(read_char(str_pos)) && read_char(str_pos) != 0 {
                    str_pos = str_pos.wrapping_add(1);
                }
                continue;
            }

            let mut field_width: i16 = -1;
            if isdigit(read_char(fmt)) {
                let width = skip_atoi(&mut fmt);
                field_width = width as i16;
                if field_width <= 0 {
                    break;
                }
            }

            let mut qualifier: u8 = 0xff;
            let fc = read_char(fmt);
            if fc == b'h' || fast_tolower(fc) == b'l' || fc == b'z' {
                qualifier = fc;
                fmt = fmt.wrapping_add(1);
                if qualifier == read_char(fmt) {
                    if qualifier == b'h' {
                        qualifier = b'H';
                        fmt = fmt.wrapping_add(1);
                    } else if qualifier == b'l' {
                        qualifier = b'L';
                        fmt = fmt.wrapping_add(1);
                    }
                }
            }

            if read_char(fmt) == 0 {
                break;
            }

            if read_char(fmt) == b'n' {
                let out = args.next_arg::<*mut c_int>();
                let n = crate::ptr_distance(str_pos, buf) as c_int;
                // SAFETY: conversion contract supplies writable int storage.
                core::ptr::write(out, n);
                fmt = fmt.wrapping_add(1);
                continue;
            }

            if read_char(str_pos) == 0 {
                break;
            }

            let mut base = 10u32;
            let mut is_sign = false;
            let conversion = read_char(fmt);
            fmt = fmt.wrapping_add(1);

            match conversion {
                b'c' => {
                    let s = args.next_arg::<*mut c_char>();
                    let mut out = s;
                    if field_width == -1 {
                        field_width = 1;
                    }
                    loop {
                        // SAFETY: conversion contract supplies field_width
                        // writable bytes; str_pos begins at a nonzero byte.
                        core::ptr::write(out.cast::<u8>(), read_char(str_pos));
                        out = out.wrapping_add(1);
                        str_pos = str_pos.wrapping_add(1);
                        field_width = field_width.wrapping_sub(1);
                        if !(field_width > 0 && read_char(str_pos) != 0) {
                            break;
                        }
                    }
                    num = num.wrapping_add(1);
                    continue;
                }
                b's' => {
                    let s = args.next_arg::<*mut c_char>();
                    let mut out = s;
                    if field_width == -1 {
                        field_width = SHRT_MAX as i16;
                    }
                    str_pos = bindings::skip_spaces(str_pos);
                    while read_char(str_pos) != 0
                        && !isspace(read_char(str_pos))
                        && {
                            let old = field_width;
                            field_width = field_width.wrapping_sub(1);
                            old != 0
                        }
                    {
                        // SAFETY: conversion contract supplies field_width+1
                        // writable bytes including the terminator.
                        core::ptr::write(out.cast::<u8>(), read_char(str_pos));
                        out = out.wrapping_add(1);
                        str_pos = str_pos.wrapping_add(1);
                    }
                    // SAFETY: terminator byte is inside the conversion output
                    // contract described above.
                    core::ptr::write(out.cast::<u8>(), 0);
                    num = num.wrapping_add(1);
                    continue;
                }
                b'[' => {
                    let s = args.next_arg::<*mut c_char>();
                    let mut out = s;
                    let mut set = [0usize; 4];
                    let mut len = 0u32;
                    let negate = read_char(fmt) == b'^';

                    if field_width == -1 {
                        return num;
                    }
                    if negate {
                        fmt = fmt.wrapping_add(1);
                    }
                    while read_char(fmt) != 0 && read_char(fmt) != b']' {
                        set_bit256(read_char(fmt), &mut set);
                        fmt = fmt.wrapping_add(1);
                        len = len.wrapping_add(1);
                    }
                    if read_char(fmt) == 0 || len == 0 {
                        return num;
                    }
                    fmt = fmt.wrapping_add(1);
                    if negate {
                        // SAFETY: set is upstream's aligned 256-bit bitmap; the
                        // extern operates exactly on those four long words.
                        bindings::__bitmap_complement(set.as_mut_ptr(), set.as_ptr(), 256);
                        clear_bit256(0, &mut set);
                    }
                    if !test_bit256(read_char(str_pos), &set) {
                        return num;
                    }
                    while test_bit256(read_char(str_pos), &set)
                        && {
                            let old = field_width;
                            field_width = field_width.wrapping_sub(1);
                            old != 0
                        }
                    {
                        // SAFETY: conversion contract supplies field_width+1
                        // writable bytes including the terminator.
                        core::ptr::write(out.cast::<u8>(), read_char(str_pos));
                        out = out.wrapping_add(1);
                        str_pos = str_pos.wrapping_add(1);
                    }
                    // SAFETY: terminator byte is inside the conversion output
                    // contract described above.
                    core::ptr::write(out.cast::<u8>(), 0);
                    num = num.wrapping_add(1);
                    continue;
                }
                b'o' => base = 8,
                b'x' | b'X' => base = 16,
                b'i' => {
                    base = 0;
                    is_sign = true;
                }
                b'd' => is_sign = true,
                b'u' => {}
                b'%' => {
                    let c = read_char(str_pos);
                    str_pos = str_pos.wrapping_add(1);
                    if c != b'%' {
                        return num;
                    }
                    continue;
                }
                _ => return num,
            }

            str_pos = bindings::skip_spaces(str_pos);
            let mut digit = read_char(str_pos);
            if is_sign && digit == b'-' {
                if field_width == 1 {
                    break;
                }
                digit = read_char(str_pos.wrapping_add(1));
            }

            if digit == 0
                || (base == 16 && !isxdigit(digit))
                || (base == 10 && !isdigit(digit))
                || (base == 8 && !isodigit(digit))
                || (base == 0 && !isdigit(digit))
            {
                break;
            }

            let mut next: *mut c_char = core::ptr::null_mut();
            let max_chars = if field_width >= 0 {
                field_width as usize
            } else {
                INT_MAX as usize
            };
            let (sval, uval): (c_longlong, c_ulonglong) = if is_sign {
                (
                    simple_strntoll(str_pos, &mut next, base, max_chars),
                    0,
                )
            } else {
                (
                    0,
                    simple_strntoull(str_pos, &mut next, base, max_chars),
                )
            };

            match qualifier {
                b'H' => {
                    if is_sign {
                        let p = args.next_arg::<*mut i8>();
                        // SAFETY: conversion contract supplies writable storage.
                        core::ptr::write(p, sval as i8);
                    } else {
                        let p = args.next_arg::<*mut u8>();
                        // SAFETY: conversion contract supplies writable storage.
                        core::ptr::write(p, uval as u8);
                    }
                }
                b'h' => {
                    if is_sign {
                        let p = args.next_arg::<*mut i16>();
                        // SAFETY: conversion contract supplies writable storage.
                        core::ptr::write(p, sval as i16);
                    } else {
                        let p = args.next_arg::<*mut u16>();
                        // SAFETY: conversion contract supplies writable storage.
                        core::ptr::write(p, uval as u16);
                    }
                }
                b'l' => {
                    if is_sign {
                        let p = args.next_arg::<*mut isize>();
                        // SAFETY: conversion contract supplies writable storage.
                        core::ptr::write(p, sval as isize);
                    } else {
                        let p = args.next_arg::<*mut usize>();
                        // SAFETY: conversion contract supplies writable storage.
                        core::ptr::write(p, uval as usize);
                    }
                }
                b'L' => {
                    if is_sign {
                        let p = args.next_arg::<*mut i64>();
                        // SAFETY: conversion contract supplies writable storage.
                        core::ptr::write(p, sval as i64);
                    } else {
                        let p = args.next_arg::<*mut u64>();
                        // SAFETY: conversion contract supplies writable storage.
                        core::ptr::write(p, uval as u64);
                    }
                }
                b'z' => {
                    let p = args.next_arg::<*mut usize>();
                    // Upstream's val is a signed/unsigned union, not two
                    // independent conversion results; '%zd' therefore uses the
                    // signed parse bits just as '%zu' uses the unsigned bits.
                    let zval = if is_sign { sval as u64 } else { uval };
                    // SAFETY: conversion contract supplies writable storage.
                    core::ptr::write(p, zval as usize);
                }
                _ => {
                    if is_sign {
                        let p = args.next_arg::<*mut i32>();
                        // SAFETY: conversion contract supplies writable storage.
                        core::ptr::write(p, sval as i32);
                    } else {
                        let p = args.next_arg::<*mut u32>();
                        // SAFETY: conversion contract supplies writable storage.
                        core::ptr::write(p, uval as u32);
                    }
                }
            }
            num = num.wrapping_add(1);

            if next.is_null() {
                break;
            }
            str_pos = next;
        }
    }

    num
}

/// Unformat a buffer into a list of variadic arguments.
///
/// # Safety
///
/// Caller must supply writable output pointers exactly matching `fmt`, as in C.
#[no_mangle]
pub(crate) unsafe extern "C" fn sscanf(
    buf: *const c_char,
    fmt: *const c_char,
    args: ...
) -> c_int {
    // SAFETY: Rust's VaList is ABI-compatible with the x86-64 kernel va_list;
    // forwarding it consumes the same arguments as upstream va_start/va_end.
    unsafe { vsscanf(buf, fmt, args) }
}
