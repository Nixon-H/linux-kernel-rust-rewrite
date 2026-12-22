// SPDX-License-Identifier: GPL-2.0-only
//!
//! Pure-Rust migration of `lib/string_helpers.c` (Linux 7.3.7).
//!
//! Implements the complete string formatting/escaping/parsing helper family:
//! `string_get_size` size formatting with Napier's algorithm, `parse_int_array` family,
//! `string_unescape`/`string_escape_mem` escape state machines, the `kstrdup_quotable`
//! allocation family, strarray allocation/devres management, whitespace trimming,
//! sysfs string comparison, array matching, `strreplace`, `memcpy_and_pad`, and the
//! CONFIG_FORTIFY_SOURCE-gated fortify diagnostics. Primitive-only helpers expose
//! macro/static-inline allocation primitives, ctype/hex table lookups, `do_div`, and
//! fixed-arity adapters for the exact variadic printf calls upstream makes. There is
//! no C implementation fallback, no C export shim, and no module metadata.
#![allow(non_snake_case)]

use core::ffi::{c_int, c_long, c_uchar, c_uint, c_void};
use kernel::ffi::c_char;
use kernel::prelude::*;
use core::ptr;

use kernel::bindings;

// Primitive-only helpers: macros, static inlines, table lookups, and fixed-arity
// adapters for upstream's exact variadic printf calls. Real exported functions
// (memdup_user_nul, strchr, strlen, strcmp, hex_to_bin, get_cmdline, file_path,
// kstrdup, memcpy, memset, devres_free, devres_add) are called directly through
// kernel::bindings. The extern signatures pass kernel types (task_struct, file,
// device) only as opaque pointers; bindgen emits some inner members as empty
// structs, which trips improper_ctypes even though pointer FFI is exact.
#[allow(improper_ctypes)]
extern "C" {
    // Memory / string primitives
    fn rust_helper_kmalloc(size: usize, flags: bindings::gfp_t) -> *mut c_void;
    fn rust_helper_kfree(ptr: *const c_void);
    fn rust_helper_kcalloc(n: usize, size: usize, flags: bindings::gfp_t) -> *mut c_void;

    // Error-pointer helpers (macros in C)
    fn rust_helper_IS_ERR(ptr: *const c_void) -> bool;
    fn rust_helper_PTR_ERR(ptr: *const c_void) -> c_long;

    // math64 macro
    fn rust_helper_do_div_u64(n: *mut u64, base: u32) -> u32;

    // ctype/hex helpers (macros/static inlines in C)
    fn rust_helper_isodigit(c: c_int) -> c_int;
    fn rust_helper_isspace(c: c_int) -> c_int;
    fn rust_helper_isascii(c: c_int) -> c_int;
    fn rust_helper_isprint(c: c_int) -> c_int;
    fn rust_helper_hex_asc_hi(x: c_uchar) -> c_char;
    fn rust_helper_hex_asc_lo(x: c_uchar) -> c_char;

    // Fixed-arity adapters for the exact upstream variadic formatting calls.
    fn rust_helper_snprintf_rem3(buf: *mut c_char, size: usize, rem: c_uint) -> c_int;
    fn rust_helper_snprintf_size_line(
        buf: *mut c_char,
        size: usize,
        val: c_uint,
        tmp: *const c_char,
        space: *const c_char,
        unit: *const c_char,
        bytes: *const c_char,
    ) -> c_int;
    fn rust_helper_kasprintf_prefix_index(
        gfp: bindings::gfp_t,
        prefix: *const c_char,
        index: usize,
    ) -> *mut c_char;

    // Warning / bug helpers (macros)
    fn rust_helper_WARN_ON(cond: bool);
    #[cfg(CONFIG_FORTIFY_SOURCE = "y")]
    fn rust_helper_WARN_buffer_overflow(
        name: *const c_char,
        size: usize,
        rw: *const c_char,
        avail: usize,
    );
    #[cfg(CONFIG_FORTIFY_SOURCE = "y")]
    fn rust_helper_BUG() -> !;

    // Process / file / devres helpers
    fn rust_helper_devres_alloc(
        release: Option<unsafe extern "C" fn(*mut bindings::device, *mut c_void)>,
        size: usize,
        gfp: bindings::gfp_t,
    ) -> *mut c_void;

}

// Type aliases matching C usage as closely as possible.
#[allow(non_camel_case_types)]
type size_t = usize;
#[allow(non_camel_case_types)]
type gfp_t = bindings::gfp_t;

// Constants expected from bindings; if names differ in the target tree, the
// bindings layer must provide these exact symbols.
const ENOENT: c_int = bindings::ENOENT as c_int;
const ENOMEM: c_int = bindings::ENOMEM as c_int;
const GFP_KERNEL: gfp_t = bindings::GFP_KERNEL;
const PAGE_SIZE: usize = bindings::PAGE_SIZE as usize;
const PATH_MAX: c_int = bindings::PATH_MAX as c_int;

const STRING_UNITS_10: c_uint = bindings::string_size_units_STRING_UNITS_10 as c_uint;
// The positional divisor/units tables inside string_get_size rely on the upstream enum
// ordering (units_10 at index 0, units_2 at index 1), exactly like upstream's designated
// initializers. Pin that dependency at compile time.
const _: () = assert!(STRING_UNITS_10 == 0);
const STRING_UNITS_2: c_uint = bindings::string_size_units_STRING_UNITS_2 as c_uint;
// STRING_UNITS_MASK/NO_SPACE/NO_BYTES are enum constant values BIT(0)/BIT(30)/BIT(31)
// from the header enum; replicated as exact ABI constants.
const STRING_UNITS_MASK: c_uint = 1;
const STRING_UNITS_NO_SPACE: c_uint = 1 << 30;
const STRING_UNITS_NO_BYTES: c_uint = 1 << 31;

// UNESCAPE_*/ESCAPE_* are BIT() macros invisible to bindgen; the values are
// fixed ABI constants of this translation unit's own public contract and are
// replicated exactly from include/linux/string_helpers.h.
const UNESCAPE_SPACE: c_uint = 1 << 0;
const UNESCAPE_OCTAL: c_uint = 1 << 1;
const UNESCAPE_HEX: c_uint = 1 << 2;
const UNESCAPE_SPECIAL: c_uint = 1 << 3;

const ESCAPE_SPACE: c_uint = 1 << 0;
const ESCAPE_SPECIAL: c_uint = 1 << 1;
const ESCAPE_NULL: c_uint = 1 << 2;
const ESCAPE_OCTAL: c_uint = 1 << 3;
const ESCAPE_HEX: c_uint = 1 << 5;
const ESCAPE_NP: c_uint = 1 << 4;
const ESCAPE_NA: c_uint = 1 << 6;
const ESCAPE_NAP: c_uint = 1 << 7;
const ESCAPE_APPEND: c_uint = 1 << 8;

const SIZE_MAX: size_t = usize::MAX;

#[inline(always)]
unsafe fn is_err(ptr: *const c_void) -> bool {unsafe {
    rust_helper_IS_ERR(ptr)
}}

#[inline(always)]
unsafe fn ptr_err(ptr: *const c_void) -> c_long {unsafe {
    rust_helper_PTR_ERR(ptr)
}}

#[inline(always)]
unsafe fn err_ptr(err: c_long) -> *mut c_void {
    err as isize as *mut c_void
}

#[inline(always)]
unsafe fn c_isspace(c: c_char) -> bool {unsafe {
    rust_helper_isspace(c as c_uchar as c_int) != 0
}}

#[inline(always)]
unsafe fn c_isascii(c: c_uchar) -> bool {unsafe {
    rust_helper_isascii(c as c_int) != 0
}}

#[inline(always)]
unsafe fn c_isprint(c: c_uchar) -> bool {unsafe {
    rust_helper_isprint(c as c_int) != 0
}}

#[inline(always)]
unsafe fn c_isodigit(c: c_char) -> bool {unsafe {
    rust_helper_isodigit(c as c_uchar as c_int) != 0
}}

#[inline(always)]
unsafe fn c_hex_asc_hi(c: c_uchar) -> c_char {unsafe {
    rust_helper_hex_asc_hi(c)
}}

#[inline(always)]
unsafe fn c_hex_asc_lo(c: c_uchar) -> c_char {unsafe {
    rust_helper_hex_asc_lo(c)
}}

/// Thin static-string pointer matching upstream's `const char *` unit table entries.
#[repr(transparent)]
#[derive(Clone, Copy)]
struct UnitStr(*const c_char);

// SAFETY: every UnitStr in the immutable tables points at a statically allocated string
// literal. The pointed-to bytes are never mutated, so shared references are thread-safe
// even though raw pointers are not automatically Sync.
unsafe impl Sync for UnitStr {}

/// string_get_size - get the size in the specified units
#[no_mangle]
/// Get the size in the specified units, formatted to 3 significant figures.
/// Exact replication of upstream Napier reduction, remainder rounding, and unit selection.
pub unsafe extern "C" fn string_get_size(
    mut size: u64,
    mut blk_size: u64,
    units: c_uint,
    buf: *mut c_char,
    len: c_int,
) -> c_int {unsafe {
    let units_base: c_uint = units & STRING_UNITS_MASK;

    // Static unit-string tables. Raw pointers are not Sync, so they are wrapped in a
    // transparent newtype; every entry points at an immutable string literal.
    static UNITS_10: [UnitStr; 9] = [
        UnitStr(b"\0".as_ptr() as *const c_char),
        UnitStr(b"k\0".as_ptr() as *const c_char),
        UnitStr(b"M\0".as_ptr() as *const c_char),
        UnitStr(b"G\0".as_ptr() as *const c_char),
        UnitStr(b"T\0".as_ptr() as *const c_char),
        UnitStr(b"P\0".as_ptr() as *const c_char),
        UnitStr(b"E\0".as_ptr() as *const c_char),
        UnitStr(b"Z\0".as_ptr() as *const c_char),
        UnitStr(b"Y\0".as_ptr() as *const c_char),
    ];
    static UNITS_2: [UnitStr; 9] = [
        UnitStr(b"\0".as_ptr() as *const c_char),
        UnitStr(b"Ki\0".as_ptr() as *const c_char),
        UnitStr(b"Mi\0".as_ptr() as *const c_char),
        UnitStr(b"Gi\0".as_ptr() as *const c_char),
        UnitStr(b"Ti\0".as_ptr() as *const c_char),
        UnitStr(b"Pi\0".as_ptr() as *const c_char),
        UnitStr(b"Ei\0".as_ptr() as *const c_char),
        UnitStr(b"Zi\0".as_ptr() as *const c_char),
        UnitStr(b"Yi\0".as_ptr() as *const c_char),
    ];
    let units_str: [*const UnitStr; 2] = [UNITS_10.as_ptr(), UNITS_2.as_ptr()];

    let divisor: [c_uint; 2] = [1000, 1024];
    let rounding: [c_uint; 3] = [500, 50, 5];

    let mut i: c_int = 0;
    let mut j: c_int;
    let mut remainder: u32 = 0;
    let mut sf_cap: u32;
    let mut tmp: [c_char; 12] = [0; 12];
    let unit: *const c_char;

    tmp[0] = 0;

    if blk_size == 0 {
        size = 0;
    }

    if size != 0 {
        // Napier's algorithm.
        while (blk_size >> 32) != 0 {
            rust_helper_do_div_u64(&mut blk_size, divisor[units_base as usize] as u32);
            i += 1;
        }

        while (size >> 32) != 0 {
            rust_helper_do_div_u64(&mut size, divisor[units_base as usize] as u32);
            i += 1;
        }

        // now perform the actual multiplication keeping i as the sum of the
        // two logarithms
        size = size.wrapping_mul(blk_size);

        // and logarithmically reduce it until it's just under the divisor
        while size >= divisor[units_base as usize] as u64 {
            remainder = rust_helper_do_div_u64(&mut size, divisor[units_base as usize] as u32);
            i += 1;
        }

        // work out in j how many digits of precision we need from the
        // remainder
        sf_cap = size as u32;
        j = 0;
        while sf_cap.wrapping_mul(10) < 1000 {
            sf_cap = sf_cap.wrapping_mul(10);
            j += 1;
        }

        if units_base == STRING_UNITS_2 {
            // express the remainder as a decimal.  It's currently the
            // numerator of a fraction whose denominator is
            // divisor[units_base], which is 1 << 10 for STRING_UNITS_2
            remainder = remainder.wrapping_mul(1000);
            remainder >>= 10;
        }

        // add a 5 to the digit below what will be printed to ensure
        // an arithmetical round up and carry it through to size
        remainder = remainder.wrapping_add(rounding[j as usize]);
        if remainder >= 1000 {
            remainder -= 1000;
            size = size.wrapping_add(1);
        }

        if j != 0 {
            rust_helper_snprintf_rem3(
                tmp.as_mut_ptr(),
                core::mem::size_of::<[c_char; 12]>(),
                remainder as c_uint,
            );
            tmp[(j + 1) as usize] = 0;
        }
    }

    if i >= UNITS_2.len() as c_int {
        unit = b"UNK\0".as_ptr() as *const c_char;
    } else {
        let arr = units_str[units_base as usize];
        unit = (*arr.offset(i as isize)).0;
    }

    let space: *const c_char = if (units & STRING_UNITS_NO_SPACE) != 0 {
        b"\0".as_ptr() as *const c_char
    } else {
        b" \0".as_ptr() as *const c_char
    };
    let bytes_s: *const c_char = if (units & STRING_UNITS_NO_BYTES) != 0 {
        b"\0".as_ptr() as *const c_char
    } else {
        b"B\0".as_ptr() as *const c_char
    };

    rust_helper_snprintf_size_line(
        buf,
        len as usize,
        size as u32 as c_uint,
        tmp.as_ptr(),
        space,
        unit,
        bytes_s,
    )
}}

#[no_mangle]
/// Split a string into a sequence of integers using the kernel `get_options` parser.
/// Exact upstream semantics: ENOENT when empty, ENOMEM on allocation failure.
pub unsafe extern "C" fn parse_int_array(
    buf: *const c_char,
    _count: size_t,
    array: *mut *mut c_int,
) -> c_int {unsafe {
    let mut nints: c_int = 0;

    bindings::get_options(buf as *const u8, 0, &mut nints as *mut c_int);
    if nints == 0 {
        return -ENOENT;
    }

    // kzalloc_objs(*ints, nints + 1): COUNT is computed in C int, then the macro
    // performs the overflow-checked sizeof(*ints) * count allocation. kcalloc is the
    // kernel's exact overflow-checked array allocation primitive.
    let count = nints.wrapping_add(1);
    let ints: *mut c_int =
        rust_helper_kcalloc(count as usize, core::mem::size_of::<c_int>(), GFP_KERNEL)
            as *mut c_int;
    if ints.is_null() {
        return -ENOMEM;
    }

    // upstream uses the same `nints + 1` int expression for both the allocation count
    // and the get_options limit; replicate with the identical wrapping value.
    bindings::get_options(buf as *const u8, count, ints);
    *array = ints;
    0
}}

/// parse_int_array_user - Split string into a sequence of integers
#[no_mangle]
/// Split a user-space string into a sequence of integers.
/// Copies in with memdup_user_nul exactly as upstream, then parses.
pub unsafe extern "C" fn parse_int_array_user(
    from: *const c_char,
    count: size_t,
    array: *mut *mut c_int,
) -> c_int {unsafe {
    let buf = bindings::memdup_user_nul(from as *const c_void, count) as *mut c_char;
    if is_err(buf as *const c_void) {
        return ptr_err(buf as *const c_void) as c_int;
    }

    let ret = parse_int_array(buf as *const c_char, count, array);
    rust_helper_kfree(buf as *const c_void);
    ret
}}

unsafe fn unescape_space(src: *mut *mut c_char, dst: *mut *mut c_char) -> bool {unsafe {
    let p = *dst;
    let q = *src;

    match *q as u8 as char {
        'n' => {
            *p = b'\n' as c_char;
        }
        'r' => {
            *p = b'\r' as c_char;
        }
        't' => {
            *p = b'\t' as c_char;
        }
        'v' => {
            *p = 0x0b as c_char;
        }
        'f' => {
            *p = 0x0c as c_char;
        }
        _ => return false,
    }
    *dst = (*dst).add(1);
    *src = (*src).add(1);
    true
}}

unsafe fn unescape_octal(src: *mut *mut c_char, dst: *mut *mut c_char) -> bool {unsafe {
    let p = *dst;
    let mut q = *src;
    let mut num: u8;

    if !c_isodigit(*q) {
        return false;
    }

    num = ((*q as u8) & 7) as u8;
    q = q.add(1);
    while (num as u32) < 32 && c_isodigit(*q) && ((q.offset_from(*src)) < 3) {
        num = num << 3;
        num = num.wrapping_add(((*q as u8) & 7) as u8);
        q = q.add(1);
    }
    *p = num as c_char;
    *dst = (*dst).add(1);
    *src = q;
    true
}}

unsafe fn unescape_hex(src: *mut *mut c_char, dst: *mut *mut c_char) -> bool {unsafe {
    let p = *dst;
    let mut q = *src;
    let mut digit: c_int;
    let mut num: u8;

    if *q != b'x' as c_char {
        return false;
    }
    q = q.add(1);

    digit = bindings::hex_to_bin(*q as c_uchar);
    q = q.add(1);
    if digit < 0 {
        return false;
    }
    num = digit as u8;

    digit = bindings::hex_to_bin(*q as c_uchar);
    if digit >= 0 {
        q = q.add(1);
        num = ((num as c_uint) << 4 | (digit as c_uint)) as u8;
    }
    *p = num as c_char;
    *dst = (*dst).add(1);
    *src = q;
    true
}}

unsafe fn unescape_special(src: *mut *mut c_char, dst: *mut *mut c_char) -> bool {unsafe {
    let p = *dst;
    let q = *src;

    match *q as u8 {
        b'"' => {
            *p = b'"' as c_char;
        }
        b'\\' => {
            *p = b'\\' as c_char;
        }
        b'a' => {
            *p = 0x07 as c_char;
        }
        b'e' => {
            *p = 0x1b as c_char;
        }
        _ => return false,
    }
    *dst = (*dst).add(1);
    *src = (*src).add(1);
    true
}}

/// string_unescape - unquote characters in the given string
#[no_mangle]
/// Unquote characters in the given string per the flag-selected escape classes.
/// Exact upstream state machine: in-place safe, output always NUL-terminated.
pub unsafe extern "C" fn string_unescape(
    mut src: *mut c_char,
    dst: *mut c_char,
    mut size: size_t,
    flags: c_uint,
) -> c_int {unsafe {
    let mut out = dst;

    if size == 0 {
        size = SIZE_MAX;
    }

    while *src != 0 && {
        size -= 1;
        // C loop condition is `*src && --size`; after decrement check != 0
        // but we need to emulate: test --size result is non-zero (truthy).
        // In C: while (*src && --size) means decrement then continue if nonzero.
        size != 0
    } {
        if (*src as u8) == b'\\' && (*src.add(1) as u8) != 0 && size > 1 {
            src = src.add(1);
            size -= 1;

            let mut src_ptr = src;
            let mut out_ptr = out;

            if (flags & UNESCAPE_SPACE) != 0 && unescape_space(&mut src_ptr, &mut out_ptr) {
                src = src_ptr;
                out = out_ptr;
                continue;
            }
            src_ptr = src;
            out_ptr = out;
            if (flags & UNESCAPE_OCTAL) != 0 && unescape_octal(&mut src_ptr, &mut out_ptr) {
                src = src_ptr;
                out = out_ptr;
                continue;
            }
            src_ptr = src;
            out_ptr = out;
            if (flags & UNESCAPE_HEX) != 0 && unescape_hex(&mut src_ptr, &mut out_ptr) {
                src = src_ptr;
                out = out_ptr;
                continue;
            }
            src_ptr = src;
            out_ptr = out;
            if (flags & UNESCAPE_SPECIAL) != 0 && unescape_special(&mut src_ptr, &mut out_ptr) {
                src = src_ptr;
                out = out_ptr;
                continue;
            }

            *out = b'\\' as c_char;
            out = out.add(1);
        }
        *out = *src;
        out = out.add(1);
        src = src.add(1);
    }
    *out = 0;

    out.offset_from(dst) as c_int
}}

unsafe fn escape_passthrough(c: c_uchar, dst: *mut *mut c_char, end: *mut c_char) -> bool {unsafe {
    let mut out = *dst;

    if out < end {
        *out = c as c_char;
    }
    out = out.add(1);
    *dst = out;
    true
}}

unsafe fn escape_space(c: c_uchar, dst: *mut *mut c_char, end: *mut c_char) -> bool {unsafe {
    let mut out = *dst;
    let to: c_uchar;

    match c as u8 {
        b'\n' => {
            to = b'n';
        }
        b'\r' => {
            to = b'r';
        }
        b'\t' => {
            to = b't';
        }
        0x0b => {
            to = b'v';
        }
        0x0c => {
            to = b'f';
        }
        _ => return false,
    }

    if out < end {
        *out = b'\\' as c_char;
    }
    out = out.add(1);
    if out < end {
        *out = to as c_char;
    }
    out = out.add(1);

    *dst = out;
    true
}}

unsafe fn escape_special(c: c_uchar, dst: *mut *mut c_char, end: *mut c_char) -> bool {unsafe {
    let mut out = *dst;
    let to: c_uchar;

    match c as u8 {
        b'\\' => {
            to = b'\\';
        }
        0x07 => {
            to = b'a';
        }
        0x1b => {
            to = b'e';
        }
        b'"' => {
            to = b'"';
        }
        _ => return false,
    }

    if out < end {
        *out = b'\\' as c_char;
    }
    out = out.add(1);
    if out < end {
        *out = to as c_char;
    }
    out = out.add(1);

    *dst = out;
    true
}}

unsafe fn escape_null(c: c_uchar, dst: *mut *mut c_char, end: *mut c_char) -> bool {unsafe {
    let mut out = *dst;

    if c != 0 {
        return false;
    }

    if out < end {
        *out = b'\\' as c_char;
    }
    out = out.add(1);
    if out < end {
        *out = b'0' as c_char;
    }
    out = out.add(1);

    *dst = out;
    true
}}

unsafe fn escape_octal(c: c_uchar, dst: *mut *mut c_char, end: *mut c_char) -> bool {unsafe {
    let mut out = *dst;

    if out < end {
        *out = b'\\' as c_char;
    }
    out = out.add(1);
    if out < end {
        *out = (((c >> 6) & 0x07) + b'0') as c_char;
    }
    out = out.add(1);
    if out < end {
        *out = (((c >> 3) & 0x07) + b'0') as c_char;
    }
    out = out.add(1);
    if out < end {
        *out = (((c >> 0) & 0x07) + b'0') as c_char;
    }
    out = out.add(1);

    *dst = out;
    true
}}

unsafe fn escape_hex(c: c_uchar, dst: *mut *mut c_char, end: *mut c_char) -> bool {unsafe {
    let mut out = *dst;

    if out < end {
        *out = b'\\' as c_char;
    }
    out = out.add(1);
    if out < end {
        *out = b'x' as c_char;
    }
    out = out.add(1);
    if out < end {
        *out = c_hex_asc_hi(c);
    }
    out = out.add(1);
    if out < end {
        *out = c_hex_asc_lo(c);
    }
    out = out.add(1);

    *dst = out;
    true
}}

/// string_escape_mem - quote characters in the given memory buffer
#[no_mangle]
/// Quote characters in the given memory buffer per flag-selected escape classes.
/// Exact upstream rule ordering, write-if-in-bounds but always-advance accounting.
pub unsafe extern "C" fn string_escape_mem(
    src: *const c_char,
    mut isz: size_t,
    dst: *mut c_char,
    osz: size_t,
    flags: c_uint,
    only: *const c_char,
) -> c_int {unsafe {
    let mut p = dst;
    let end = p.add(osz);
    let is_dict = !only.is_null() && *only != 0;
    let is_append = (flags & ESCAPE_APPEND) != 0;
    let mut srcp = src;

    while isz != 0 {
        isz -= 1;
        let c: c_uchar = *srcp as c_uchar;
        srcp = srcp.add(1);
        let in_dict = is_dict && !bindings::strchr(only, c as c_int).is_null();

        /*
         * Apply rules in the following sequence:
         *  - the @only string is supplied and does not contain a
         *    character under question
         *  - the character is printable and ASCII, when @flags has
         *    %ESCAPE_NAP bit set
         *  - the character is printable, when @flags has
         *    %ESCAPE_NP bit set
         *  - the character is ASCII, when @flags has
         *    %ESCAPE_NA bit set
         *  - the character doesn't fall into a class of symbols
         *    defined by given @flags
         * In these cases we just pass through a character to the
         * output buffer.
         *
         * When %ESCAPE_APPEND is passed, the characters from @only
         * have been excluded from the %ESCAPE_NAP, %ESCAPE_NP, and
         * %ESCAPE_NA cases.
         */
        if !(is_append || in_dict) && is_dict && escape_passthrough(c, &mut p, end) {
            continue;
        }

        if !(is_append && in_dict)
            && c_isascii(c)
            && c_isprint(c)
            && (flags & ESCAPE_NAP) != 0
            && escape_passthrough(c, &mut p, end)
        {
            continue;
        }

        if !(is_append && in_dict)
            && c_isprint(c)
            && (flags & ESCAPE_NP) != 0
            && escape_passthrough(c, &mut p, end)
        {
            continue;
        }

        if !(is_append && in_dict)
            && c_isascii(c)
            && (flags & ESCAPE_NA) != 0
            && escape_passthrough(c, &mut p, end)
        {
            continue;
        }

        if (flags & ESCAPE_SPACE) != 0 && escape_space(c, &mut p, end) {
            continue;
        }

        if (flags & ESCAPE_SPECIAL) != 0 && escape_special(c, &mut p, end) {
            continue;
        }

        if (flags & ESCAPE_NULL) != 0 && escape_null(c, &mut p, end) {
            continue;
        }

        /* ESCAPE_OCTAL and ESCAPE_HEX always go last */
        if (flags & ESCAPE_OCTAL) != 0 && escape_octal(c, &mut p, end) {
            continue;
        }

        if (flags & ESCAPE_HEX) != 0 && escape_hex(c, &mut p, end) {
            continue;
        }

        escape_passthrough(c, &mut p, end);
    }

    p.offset_from(dst) as c_int
}}

/*
 * Return an allocated string that has been escaped of special characters
 * and double quotes, making it safe to log in quotes.
 */
#[no_mangle]
/// Return an allocated string escaped of special characters and double quotes.
pub unsafe extern "C" fn kstrdup_quotable(src: *const c_char, gfp: gfp_t) -> *mut c_char {unsafe {
    let slen: size_t;
    let dlen: usize;
    let dst: *mut c_char;
    let flags: c_uint = ESCAPE_HEX;
    // C string literal "\f\n\r\t\v\a\e\\\"" — nine characters plus the
    // implicit NUL terminator; the NUL is required because `only` is consumed
    // as a NUL-terminated string by strchr and the is_dict test.
    static ESC: [u8; 10] = [b'\x0c', b'\n', b'\r', b'\t', 0x0b, 0x07, 0x1b, b'\\', b'"', 0];

    if src.is_null() {
        return ptr::null_mut();
    }
    slen = bindings::strlen(src);

    dlen = string_escape_mem(src, slen, ptr::null_mut(), 0, flags, ESC.as_ptr() as *const c_char)
        as usize;
    dst = rust_helper_kmalloc(dlen + 1, gfp) as *mut c_char;
    if dst.is_null() {
        return ptr::null_mut();
    }

    let written = string_escape_mem(src, slen, dst, dlen, flags, ESC.as_ptr() as *const c_char)
        as usize;
    rust_helper_WARN_ON(written != dlen);
    *dst.add(dlen) = 0;

    dst
}}

/*
 * Returns allocated NULL-terminated string containing process
 * command line, with inter-argument NULLs replaced with spaces,
 * and other special characters escaped.
 */
#[no_mangle]
/// Return allocated printable command line for the task, escaped and quoted.
pub unsafe extern "C" fn kstrdup_quotable_cmdline(
    task: *mut bindings::task_struct,
    gfp: gfp_t,
) -> *mut c_char {unsafe {
    let buffer: *mut c_char;
    let quoted: *mut c_char;
    let mut i: c_int;
    let mut res: c_int;

    buffer = rust_helper_kmalloc(PAGE_SIZE, GFP_KERNEL) as *mut c_char;
    if buffer.is_null() {
        return ptr::null_mut();
    }

    res = bindings::get_cmdline(task, buffer, (PAGE_SIZE as c_int) - 1);
    *buffer.offset(res as isize) = 0;

    /* Collapse trailing NULLs, leave res pointing to last non-NULL. */
    res -= 1;
    while res >= 0 && *buffer.offset(res as isize) == 0 {
        res -= 1;
    }

    /* Replace inter-argument NULLs. */
    i = 0;
    while i <= res {
        if *buffer.offset(i as isize) == 0 {
            *buffer.offset(i as isize) = b' ' as c_char;
        }
        i += 1;
    }

    /* Make sure result is printable. */
    quoted = kstrdup_quotable(buffer as *const c_char, gfp);
    rust_helper_kfree(buffer as *const c_void);
    quoted
}}

/*
 * Returns allocated NULL-terminated string containing pathname,
 * with special characters escaped, able to be safely logged. If
 * there is an error, the leading character will be "<".
 */
#[no_mangle]
/// Return allocated printable pathname for the file, escaped and quoted.
pub unsafe extern "C" fn kstrdup_quotable_file(
    file: *mut bindings::file,
    gfp: gfp_t,
) -> *mut c_char {unsafe {
    let temp: *mut c_char;
    let mut pathname: *mut c_char;

    if file.is_null() {
        return bindings::kstrdup(b"<unknown>\0".as_ptr() as *const c_char, gfp);
    }

    /* We add 11 spaces for ' (deleted)' to be appended */
    temp = rust_helper_kmalloc((PATH_MAX as usize) + 11, GFP_KERNEL) as *mut c_char;
    if temp.is_null() {
        return bindings::kstrdup(b"<no_memory>\0".as_ptr() as *const c_char, gfp);
    }

    pathname = bindings::file_path(file, temp, PATH_MAX + 11);
    if is_err(pathname as *const c_void) {
        pathname = bindings::kstrdup(b"<too_long>\0".as_ptr() as *const c_char, gfp);
    } else {
        pathname = kstrdup_quotable(pathname as *const c_char, gfp);
    }

    rust_helper_kfree(temp as *const c_void);
    pathname
}}

/*
 * Returns duplicate string in which the @old characters are replaced by @new.
 */
#[no_mangle]
/// Duplicate the string with all occurrences of old replaced by new.
pub unsafe extern "C" fn kstrdup_and_replace(
    src: *const c_char,
    old: c_char,
    new: c_char,
    gfp: gfp_t,
) -> *mut c_char {unsafe {
    let dst = bindings::kstrdup(src, gfp);
    if dst.is_null() {
        return ptr::null_mut();
    }

    strreplace(dst, old, new)
}}

/// kasprintf_strarray - allocate and fill array of sequential strings
#[no_mangle]
/// Allocate and fill an array of n sequential "%s-%zu" strings.
pub unsafe extern "C" fn kasprintf_strarray(
    gfp: gfp_t,
    prefix: *const c_char,
    n: size_t,
) -> *mut *mut c_char {unsafe {
    let names: *mut *mut c_char =
        rust_helper_kcalloc(n, core::mem::size_of::<*mut c_char>(), gfp) as *mut *mut c_char;
    if names.is_null() {
        return ptr::null_mut();
    }

    let mut i: size_t = 0;
    while i < n {
        let s = rust_helper_kasprintf_prefix_index(gfp, prefix, i);
        *names.add(i) = s;
        if (*names.add(i)).is_null() {
            kfree_strarray(names, i);
            return ptr::null_mut();
        }
        i += 1;
    }

    names
}}

/// kfree_strarray - free a number of dynamically allocated strings contained
///                  in an array and the array itself
#[no_mangle]
/// Free n strings contained in the array and the array itself.
pub unsafe extern "C" fn kfree_strarray(array: *mut *mut c_char, n: size_t) {unsafe {
    let mut i: c_uint = 0;

    if array.is_null() {
        return;
    }

    while (i as size_t) < n {
        rust_helper_kfree(*array.add(i as usize) as *const c_void);
        i = i.wrapping_add(1);
    }
    rust_helper_kfree(array as *const c_void);
}}

#[repr(C)]
struct strarray {
    array: *mut *mut c_char,
    n: size_t,
}

unsafe extern "C" fn devm_kfree_strarray(dev: *mut bindings::device, res: *mut c_void) {unsafe {
    let _ = dev;
    let array = res as *mut strarray;
    kfree_strarray((*array).array, (*array).n);
}}

#[no_mangle]
/// devres-managed kasprintf_strarray with exact upstream error semantics.
pub unsafe extern "C" fn devm_kasprintf_strarray(
    dev: *mut bindings::device,
    prefix: *const c_char,
    n: size_t,
) -> *mut *mut c_char {unsafe {
    let ptr_res = rust_helper_devres_alloc(
        Some(devm_kfree_strarray),
        core::mem::size_of::<strarray>(),
        GFP_KERNEL,
    ) as *mut strarray;
    if ptr_res.is_null() {
        return err_ptr(-(ENOMEM as c_long)) as *mut *mut c_char;
    }

    (*ptr_res).n = n;
    (*ptr_res).array = kasprintf_strarray(GFP_KERNEL, prefix, n);
    if (*ptr_res).array.is_null() {
        bindings::devres_free(ptr_res as *mut c_void);
        return err_ptr(-(ENOMEM as c_long)) as *mut *mut c_char;
    }

    bindings::devres_add(dev, ptr_res as *mut c_void);

    (*ptr_res).array
}}

/// skip_spaces - Removes leading whitespace from @str.
#[no_mangle]
/// Remove leading whitespace, returning pointer to first non-whitespace char.
pub unsafe extern "C" fn skip_spaces(mut str_: *const c_char) -> *mut c_char {unsafe {
    while c_isspace(*str_) {
        str_ = str_.add(1);
    }
    str_ as *mut c_char
}}

/// strim - Removes leading and trailing whitespace from @s.
#[no_mangle]
/// Remove leading and trailing whitespace in place.
pub unsafe extern "C" fn strim(s: *mut c_char) -> *mut c_char {unsafe {
    let size: size_t;
    let mut end: *mut c_char;

    size = bindings::strlen(s as *const c_char);
    if size == 0 {
        return s;
    }

    end = s.add(size - 1);
    while end >= s && c_isspace(*end) {
        end = end.sub(1);
    }
    *end.add(1) = 0;

    skip_spaces(s as *const c_char)
}}

/// sysfs_streq - return true if strings are equal, modulo trailing newline
#[no_mangle]
/// Return true if strings are equal modulo trailing newline.
pub unsafe extern "C" fn sysfs_streq(mut s1: *const c_char, mut s2: *const c_char) -> bool {unsafe {
    while *s1 != 0 && *s1 == *s2 {
        s1 = s1.add(1);
        s2 = s2.add(1);
    }

    if *s1 == *s2 {
        return true;
    }
    if *s1 == 0 && *s2 == b'\n' as c_char && *s2.add(1) == 0 {
        return true;
    }
    if *s1 == b'\n' as c_char && *s1.add(1) == 0 && *s2 == 0 {
        return true;
    }
    false
}}

/// match_string - matches given string in an array
#[no_mangle]
/// Match a string in an array of strings; index or -EINVAL.
pub unsafe extern "C" fn match_string(
    array: *const *const c_char,
    n: size_t,
    string: *const c_char,
) -> c_int {unsafe {
    let mut index: c_int = 0;
    let mut item: *const c_char;

    while (index as usize) < n {
        item = *array.offset(index as isize);
        if item.is_null() {
            break;
        }
        if bindings::strcmp(item, string) == 0 {
            return index;
        }
        index = index.wrapping_add(1);
    }

    -(bindings::EINVAL as c_int)
}}

/// __sysfs_match_string - matches given string in an array
#[no_mangle]
/// Match a string in an array using sysfs_streq comparison; index or -EINVAL.
pub unsafe extern "C" fn __sysfs_match_string(
    array: *const *const c_char,
    n: size_t,
    str_: *const c_char,
) -> c_int {unsafe {
    let mut item: *const c_char;
    let mut index: c_int = 0;

    while (index as usize) < n {
        item = *array.offset(index as isize);
        if item.is_null() {
            break;
        }
        if sysfs_streq(item, str_) {
            return index;
        }
        index = index.wrapping_add(1);
    }

    -(bindings::EINVAL as c_int)
}}

/// strreplace - Replace all occurrences of character in string.
#[no_mangle]
/// Replace all occurrences of old with new in place; returns the string.
pub unsafe extern "C" fn strreplace(str_: *mut c_char, old: c_char, new: c_char) -> *mut c_char {unsafe {
    let mut s = str_;

    while *s != 0 {
        if *s == old {
            *s = new;
        }
        s = s.add(1);
    }
    str_
}}

/// memcpy_and_pad - Copy one buffer to another with padding
#[no_mangle]
/// Copy one buffer to another with padding.
pub unsafe extern "C" fn memcpy_and_pad(
    dest: *mut c_void,
    dest_len: size_t,
    src: *const c_void,
    count: size_t,
    pad: c_int,
) {unsafe {
    if dest_len > count {
        bindings::memcpy(dest, src, count);
        bindings::memset((dest as *mut u8).add(count) as *mut c_void, pad, dest_len - count);
    } else {
        bindings::memcpy(dest, src, dest_len);
    }
}}

#[cfg(CONFIG_FORTIFY_SOURCE = "y")]
#[no_mangle]
/// Fortify compile-time-warning placeholder, empty-bodied exactly as upstream.
pub unsafe extern "C" fn __read_overflow2_field(_avail: size_t, _wanted: size_t) {unsafe {}}

#[cfg(CONFIG_FORTIFY_SOURCE = "y")]
#[no_mangle]
/// Fortify compile-time-warning placeholder, empty-bodied exactly as upstream.
pub unsafe extern "C" fn __write_overflow_field(_avail: size_t, _wanted: size_t) {unsafe {}}

#[cfg(CONFIG_FORTIFY_SOURCE = "y")]
static FORTIFY_FUNC_NAME: [*const c_char; 16] = [
    b"strnlen\0".as_ptr() as *const c_char,
    b"strlen\0".as_ptr() as *const c_char,
    b"strscpy\0".as_ptr() as *const c_char,
    b"strlcat\0".as_ptr() as *const c_char,
    b"strcat\0".as_ptr() as *const c_char,
    b"strncat\0".as_ptr() as *const c_char,
    b"memset\0".as_ptr() as *const c_char,
    b"memcpy\0".as_ptr() as *const c_char,
    b"memmove\0".as_ptr() as *const c_char,
    b"memscan\0".as_ptr() as *const c_char,
    b"memcmp\0".as_ptr() as *const c_char,
    b"memchr\0".as_ptr() as *const c_char,
    b"memchr_inv\0".as_ptr() as *const c_char,
    b"kmemdup\0".as_ptr() as *const c_char,
    b"strcpy\0".as_ptr() as *const c_char,
    b"UNKNOWN\0".as_ptr() as *const c_char,
];

#[cfg(CONFIG_FORTIFY_SOURCE = "y")]
const FORTIFY_FUNC_UNKNOWN: u8 = 15;

#[cfg(CONFIG_FORTIFY_SOURCE = "y")]
#[no_mangle]
/// Emit the exact upstream fortify buffer-overflow WARN diagnostic.
pub unsafe extern "C" fn __fortify_report(reason: u8, avail: size_t, size: size_t) {unsafe {
    // Exact upstream decoding: FORTIFY_REASON_FUNC(r) = r >> 1, FORTIFY_REASON_DIR(r) = r & 1.
    let func: u8 = reason >> 1;
    let write: bool = (reason & 1) != 0;
    // umin(func, FORTIFY_FUNC_UNKNOWN)
    let idx: u8 = if (func as c_uint) < (FORTIFY_FUNC_UNKNOWN as c_uint) {
        func
    } else {
        FORTIFY_FUNC_UNKNOWN
    };
    let name = FORTIFY_FUNC_NAME[idx as usize];
    // str_read_write(!write): v ? "read" : "write" with v = !write
    let rw: *const c_char = if !write {
        b"read\0".as_ptr() as *const c_char
    } else {
        b"write\0".as_ptr() as *const c_char
    };
    // WARN(1, "%s: detected buffer overflow: %zu byte %s of buffer size %zu\n",
    //      name, size, str_read_write(!write), avail)
    rust_helper_WARN_buffer_overflow(name, size, rw, avail);
}}

#[cfg(CONFIG_FORTIFY_SOURCE = "y")]
#[no_mangle]
/// Report then BUG, exactly as upstream.
pub unsafe extern "C" fn __fortify_panic(reason: u8, avail: size_t, size: size_t) {unsafe {
    __fortify_report(reason, avail, size);
    rust_helper_BUG();
}}

// Export matrix matching upstream exactly: 12 plain EXPORT_SYMBOL in the unconditional
// portion plus 4 plain fortify exports under CONFIG_FORTIFY_SOURCE, and 7 EXPORT_SYMBOL_GPL.
kernel::export_c_symbol!(string_get_size);
kernel::export_c_symbol!(parse_int_array);
kernel::export_c_symbol!(parse_int_array_user);
kernel::export_c_symbol!(string_unescape);
kernel::export_c_symbol!(string_escape_mem);
kernel::export_c_symbol_gpl!(kstrdup_quotable);
kernel::export_c_symbol_gpl!(kstrdup_quotable_cmdline);
kernel::export_c_symbol_gpl!(kstrdup_quotable_file);
kernel::export_c_symbol_gpl!(kstrdup_and_replace);
kernel::export_c_symbol_gpl!(kasprintf_strarray);
kernel::export_c_symbol_gpl!(kfree_strarray);
kernel::export_c_symbol_gpl!(devm_kasprintf_strarray);
kernel::export_c_symbol!(skip_spaces);
kernel::export_c_symbol!(strim);
kernel::export_c_symbol!(sysfs_streq);
kernel::export_c_symbol!(match_string);
kernel::export_c_symbol!(__sysfs_match_string);
kernel::export_c_symbol!(strreplace);
kernel::export_c_symbol!(memcpy_and_pad);
#[cfg(CONFIG_FORTIFY_SOURCE = "y")]
kernel::export_c_symbol!(__read_overflow2_field);
#[cfg(CONFIG_FORTIFY_SOURCE = "y")]
kernel::export_c_symbol!(__write_overflow_field);
#[cfg(CONFIG_FORTIFY_SOURCE = "y")]
kernel::export_c_symbol!(__fortify_report);
#[cfg(CONFIG_FORTIFY_SOURCE = "y")]
kernel::export_c_symbol!(__fortify_panic);

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(string_helpers_rust)]
mod tests {
    use super::*;

    unsafe fn expect_cstr(ptr: *const c_char, expected: &[u8]) {
        assert!(!ptr.is_null());
        for (index, &byte) in expected.iter().enumerate() {
            assert_eq!(unsafe { *ptr.cast::<u8>().add(index) }, byte);
        }
        assert_eq!(unsafe { *ptr.cast::<u8>().add(expected.len()) }, 0);
    }

    #[test]
    fn skip_spaces_and_strim_trim_exactly() {
        // skip_spaces skips only leading ASCII whitespace.
        let leading = b"  \t\nxyz\0";
        let p = unsafe { skip_spaces(leading.as_ptr().cast()) };
        unsafe { expect_cstr(p, b"xyz") };

        let none = b"abc\0";
        let p = unsafe { skip_spaces(none.as_ptr().cast()) };
        unsafe { expect_cstr(p, b"abc") };

        // strim trims leading and trailing whitespace in place.
        let mut buf = *b"  \t hi \n \0\0\0\0\0\0";
        let p = unsafe { strim(buf.as_mut_ptr().cast()) };
        unsafe { expect_cstr(p, b"hi") };
    }

    #[test]
    fn sysfs_streq_newline_and_exact_cases() {
        assert_eq!(unsafe { sysfs_streq(b"on\0".as_ptr().cast(), b"on\n\0".as_ptr().cast()) }, true);
        assert_eq!(unsafe { sysfs_streq(b"on\0".as_ptr().cast(), b"on\0".as_ptr().cast()) }, true);
        assert_eq!(unsafe { sysfs_streq(b"on\n\0".as_ptr().cast(), b"on\n\0".as_ptr().cast()) }, true);
        assert_eq!(unsafe { sysfs_streq(b"on\0".as_ptr().cast(), b"off\0".as_ptr().cast()) }, false);
        assert_eq!(unsafe { sysfs_streq(b"onx\0".as_ptr().cast(), b"on\0".as_ptr().cast()) }, false);
        // trailing newline only counts at string end, not embedded
        assert_eq!(unsafe { sysfs_streq(b"a\nb\0".as_ptr().cast(), b"a\nb\0".as_ptr().cast()) }, true);
        assert_eq!(unsafe { sysfs_streq(b"a\nb\0".as_ptr().cast(), b"a\0".as_ptr().cast()) }, false);
    }

    #[test]
    fn match_string_and_sysfs_match_exact_indices() {
        let table: [*const c_char; 4] = [
            b"alpha\0".as_ptr().cast(),
            b"beta\0".as_ptr().cast(),
            b"gamma\0".as_ptr().cast(),
            core::ptr::null(),
        ];
        assert_eq!(unsafe { match_string(table.as_ptr(), usize::MAX, b"beta\0".as_ptr().cast()) }, 1);
        assert_eq!(unsafe { match_string(table.as_ptr(), usize::MAX, b"gamma\0".as_ptr().cast()) }, 2);
        assert_eq!(unsafe { match_string(table.as_ptr(), usize::MAX, b"delta\0".as_ptr().cast()) }, -(bindings::EINVAL as c_int));
        // n limits the scanned entries
        assert_eq!(unsafe { match_string(table.as_ptr(), 1, b"beta\0".as_ptr().cast()) }, -(bindings::EINVAL as c_int));
        assert_eq!(unsafe { match_string(table.as_ptr(), 2, b"beta\0".as_ptr().cast()) }, 1);
        // sysfs variant tolerates a trailing newline in the lookup string
        assert_eq!(unsafe { __sysfs_match_string(table.as_ptr(), usize::MAX, b"gamma\n\0".as_ptr().cast()) }, 2);
        assert_eq!(unsafe { __sysfs_match_string(table.as_ptr(), usize::MAX, b"delta\n\0".as_ptr().cast()) }, -(bindings::EINVAL as c_int));
    }

    #[test]
    fn strreplace_replaces_all_occurrences_in_place() {
        let mut buf = *b"foo bar foo baz foo\0\0\0";
        let s = buf.as_mut_ptr().cast();
        let ret = unsafe { strreplace(s, b'o', b'0') };
        assert_eq!(ret, s);
        unsafe { expect_cstr(s, b"f00 bar f00 baz f00") };

        // absent character: unchanged, same pointer returned
        let mut buf2 = *b"unchanged\0\0";
        let s2 = buf2.as_mut_ptr().cast();
        let ret2 = unsafe { strreplace(s2, b'z', b'q') };
        assert_eq!(ret2, s2);
        unsafe { expect_cstr(s2, b"unchanged") };
    }

    #[test]
    fn memcpy_and_pad_copies_and_pads_exactly() {
        // copy shorter than dest: remainder padded with pad byte
        let mut dest = [0xAAu8; 8];
        let src = b"abc\0";
        unsafe { memcpy_and_pad(dest.as_mut_ptr().cast(), 8, src.as_ptr().cast(), 4, 0x2E) };
        assert_eq!(&dest[..4], b"abc\0");
        assert_eq!(&dest[4..], &[0x2E, 0x2E, 0x2E, 0x2E]);

        // copy longer than dest: truncated copy, no padding
        let mut dest2 = [0u8; 4];
        let src2 = b"abcdefgh";
        unsafe { memcpy_and_pad(dest2.as_mut_ptr().cast(), 4, src2.as_ptr().cast(), 8, 0x2E) };
        assert_eq!(&dest2, b"abcd");
    }

    #[test]
    fn parse_int_array_parses_count_and_values() {
        let input = b"10,20,30\0";
        let mut array: *mut c_int = core::ptr::null_mut();
        let ret = unsafe { parse_int_array(input.as_ptr().cast(), 9, &mut array) };
        assert_eq!(ret, 0);
        assert!(!array.is_null());
        unsafe {
            // get_options layout: element 0 holds the count of parsed integers.
            assert_eq!(*array.add(0), 3);
            assert_eq!(*array.add(1), 10);
            assert_eq!(*array.add(2), 20);
            assert_eq!(*array.add(3), 30);
            rust_helper_kfree(array.cast());
        }

        // empty input yields ENOENT and no allocation
        let mut array2: *mut c_int = core::ptr::null_mut();
        let ret2 = unsafe { parse_int_array(b"\0".as_ptr().cast(), 0, &mut array2) };
        assert_eq!(ret2, -(bindings::ENOENT as c_int));
    }

    #[test]
    fn strarray_allocates_sequential_strings_and_frees() {
        let arr = unsafe { kasprintf_strarray(bindings::GFP_KERNEL, b"node\0".as_ptr().cast(), 3) };
        assert!(!arr.is_null());
        unsafe {
            expect_cstr(*arr.add(0), b"node-0");
            expect_cstr(*arr.add(1), b"node-1");
            expect_cstr(*arr.add(2), b"node-2");
            // upstream allocates exactly n entries; there is no sentinel slot
            kfree_strarray(arr, 3);
        }
    }

    #[test]
    fn kstrdup_quotable_escapes_dict_characters_as_hex() {
        // upstream: flags are ESCAPE_HEX with dictionary "\f\n\r\t\v\a\e\\\"".
        // newline is in the dictionary, so it becomes the four-character hex escape
        // \x0a; printable non-dictionary bytes pass through. No quotes are added.
        let src = b"a\nb\0";
        let out = unsafe { kstrdup_quotable(src.as_ptr().cast(), bindings::GFP_KERNEL) };
        assert!(!out.is_null());
        unsafe {
            expect_cstr(out, b"a\\x0ab");
            rust_helper_kfree(out.cast());
        }

        // null input returns null, exactly as upstream
        let nullout = unsafe { kstrdup_quotable(core::ptr::null(), bindings::GFP_KERNEL) };
        assert!(nullout.is_null());
    }

    #[test]
    fn string_escape_and_unescape_roundtrip() {
        // escape the non-printable byte 0x07 with ESCAPE_SPECIAL: output is the
        // two-character sequence \a; plain printable bytes pass through unchanged
        let src = b"x\x07y\0";
        let mut outbuf = [0u8; 32];
        let n = unsafe {
            string_escape_mem(
                src.as_ptr().cast(),
                3,
                outbuf.as_mut_ptr().cast(),
                32,
                ESCAPE_SPECIAL,
                core::ptr::null(),
            )
        };
        assert!(n > 0);
        // ESCAPE_SPECIAL maps BEL to the two-character sequence \a
        assert_eq!(outbuf[0], b'x');
        assert_eq!(outbuf[1], b'\\');
        assert_eq!(outbuf[2], b'a');
        assert_eq!(outbuf[3], b'y');
        assert_eq!(n, 4);

        // unescape \a back to BEL in place
        let mut unbuf = *b"x\\ay\0\0\0\0";
        let len = unsafe { string_unescape(unbuf.as_mut_ptr().cast(), unbuf.as_mut_ptr().cast(), 0, UNESCAPE_SPECIAL) };
        assert_eq!(len, 3);
        assert_eq!(unbuf[0], b'x');
        assert_eq!(unbuf[1], 0x07);
        assert_eq!(unbuf[2], b'y');
    }
}
