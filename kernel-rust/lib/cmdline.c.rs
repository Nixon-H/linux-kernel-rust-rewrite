// SPDX-License-Identifier: GPL-2.0-only
//! Genuine source-level Rust port of Linux 7.3.7 `lib/cmdline.c`.
//!
//! Active configuration facts: the target is x86-64 and this object is linked
//! through `lib/lib.a` for early command-line consumers.  The object boundary
//! is exactly upstream `lib/cmdline.c`: numeric simple-string conversion,
//! ctype storage, and string primitives remain the same externs used by the C
//! oracle (`simple_strtol`, `simple_strtoull`, `_ctype`, `skip_spaces`,
//! `strlen`, and `strncmp`).
//!
//! The port preserves upstream integer truncation and overflow state machines,
//! including range subtraction overflow discrimination, validation-mode array
//! behavior, suffix shift saturation in `memparse`, quote-aware in-place
//! tokenization in `next_arg`, and the upstream sentinel ambiguity of an
//! equals sign at byte index zero.  There is no hyphen-to-underscore rewrite
//! in this object: upstream's comment describes the broader parameter-parser
//! convention, but `next_arg()` itself performs no such canonicalization.
//! Compiler-generated `.discard.addressable` export metadata in the C oracle
//! is dead link-discarded noise and is intentionally not reproduced.

use kernel::bindings;
use kernel::ffi::{c_char, c_int, c_uchar, c_uint, c_ulonglong};
use kernel::prelude::*;

const INT_MAX_C: c_int = c_int::MAX;

const _: () = assert!(core::mem::size_of::<c_int>() == 4);
const _: () = assert!(core::mem::size_of::<c_uint>() == 4);
const _: () = assert!(core::mem::size_of::<c_ulonglong>() == 8);
const _: () = assert!(core::mem::size_of::<bool>() == 1);

/// Return the head of the immutable upstream `_ctype` table.
///
/// # Safety
///
/// The returned pointer is valid for the 256-entry byte classification table.
/// Indexed dereference remains an unsafe upstream ctype contract.
#[inline(always)]
unsafe fn ctype_ptr() -> *const c_uchar {
    // SAFETY: taking the head address of the immutable extern table is the
    // same address-of operation as upstream's `_ctype[]` array expression.
    unsafe { bindings::_ctype.as_ptr() }
}

/// Upstream `isspace()` for one possibly signed C char.
///
/// # Safety
///
/// The extern table is immutable and indexed only modulo the byte width.
#[inline(always)]
unsafe fn isspace_c(ch: c_char) -> bool {
    const SPACE_MASK: c_uchar = 0x20;
    // SAFETY: upstream's ctype macro indexes by `(unsigned char)c`, bounded
    // to the 256-entry table.
    unsafe {
        (core::ptr::read(ctype_ptr().add((ch as c_uchar) as usize)) & SPACE_MASK) != 0
    }
}

/// Read one C character.
///
/// # Safety
///
/// `p` must reference readable storage under the caller's upstream string
/// contract.
#[inline(always)]
unsafe fn read_ch(p: *const c_char) -> c_char {
    // SAFETY: caller supplies readable string storage; this is the same plain
    // scalar load as upstream.
    unsafe { core::ptr::read(p) }
}

/// Write one C character.
///
/// # Safety
///
/// `p` must reference writable storage under the caller's upstream string
/// contract.
#[inline(always)]
unsafe fn write_ch(p: *mut c_char, value: c_char) {
    // SAFETY: caller supplies writable string storage; this is the same plain
    // scalar store as upstream.
    unsafe { core::ptr::write(p, value) }
}

/// Write one output pointer or integer.
///
/// # Safety
///
/// `out` must be writable for `T` under the exported function contract.
#[inline(always)]
unsafe fn write_out<T>(out: *mut T, value: T) {
    // SAFETY: the caller supplies writable output storage.
    unsafe { core::ptr::write(out, value) }
}

/// Read one output pointer or integer.
///
/// # Safety
///
/// `input` must be readable for `T` under the exported function contract.
#[inline(always)]
unsafe fn read_out<T: Copy>(input: *const T) -> T {
    // SAFETY: the caller supplies readable input storage.
    unsafe { core::ptr::read(input) }
}

/// Expand the upstream `M-N` range after `get_option()` returns 3.
///
/// # Safety
///
/// `str` and `pint` must satisfy the same pointer/output contracts as the
/// upstream static helper.  In non-validation mode `n` is the remaining array
/// capacity supplied by `get_options()`.
#[inline(always)]
unsafe fn get_range(str_: *mut *mut c_char, pint: *mut c_int, n: c_int) -> c_int {
    // SAFETY: upstream consumes the hyphen by advancing the caller's string
    // cursor before parsing the upper bound.
    unsafe {
        let cur = read_out::<*mut c_char>(str_ as *const *mut c_char);
        write_out(str_, cur.wrapping_add(1));
    }

    // SAFETY: simple_strtol is the exact upstream extern composition; a null
    // end pointer requests no end update.
    let upper_range = unsafe {
        bindings::simple_strtol(read_out::<*mut c_char>(str_ as *const *mut c_char), core::ptr::null_mut(), 0) as c_int
    };
    // SAFETY: `pint` is readable under the caller contract and still contains
    // the lower value stored by get_option.
    let lower = unsafe { read_out(pint) };
    let (difference, overflowed) = upper_range.overflowing_sub(lower);
    let inc_counter = if overflowed {
        if upper_range < lower { -1 } else { INT_MAX_C }
    } else {
        difference
    };

    let mut x = lower;
    let mut remaining = n;
    let mut out = pint;
    while remaining != 0 && x < upper_range {
        // SAFETY: `get_options` bounds this store by the remaining array
        // capacity; validation mode supplies n=0 and performs no stores.
        unsafe { write_out(out, x) };
        out = out.wrapping_add(1);
        x = x.wrapping_add(1);
        remaining = remaining.wrapping_sub(1);
    }

    inc_counter
}

/// Parse an integer from an option string.
///
/// # Safety
///
/// Upstream C ABI contract: `str_` is a valid pointer-to-cursor for a readable
/// NUL-terminated string, and `pint` is either null or writable int storage.
#[export]
pub unsafe extern "C" fn get_option(str_: *mut *mut c_char, pint: *mut c_int) -> c_int {
    // SAFETY: the caller supplies valid cursor storage.
    let cur0 = unsafe { read_out::<*mut c_char>(str_ as *const *mut c_char) };
    if cur0.is_null() {
        return 0;
    }
    // SAFETY: a non-null cursor satisfies the upstream string contract.
    if unsafe { read_ch(cur0) } == 0 {
        return 0;
    }

    let mut cur = cur0;
    let value: c_int;
    // SAFETY: cursor bytes are readable under the string contract.
    if unsafe { read_ch(cur) } == b'-' as c_char {
        cur = cur.wrapping_add(1);
        // SAFETY: simple_strtoull is the exact upstream extern composition.
        let parsed = unsafe { bindings::simple_strtoull(cur, str_, 0) };
        value = 0_u64.wrapping_sub(parsed) as c_int;
    } else {
        // SAFETY: simple_strtoull is the exact upstream extern composition.
        let parsed = unsafe { bindings::simple_strtoull(cur, str_, 0) };
        value = parsed as c_int;
    }

    if !pint.is_null() {
        // SAFETY: non-null pint is writable under the exported contract.
        unsafe { write_out(pint, value) };
    }

    // SAFETY: simple_strtoull updated the cursor storage.
    let end = unsafe { read_out::<*mut c_char>(str_ as *const *mut c_char) };
    if cur == end {
        return 0;
    }
    // SAFETY: the updated cursor is readable string storage.
    let delimiter = unsafe { read_ch(end) };
    if delimiter == b',' as c_char {
        // SAFETY: the caller's cursor storage remains writable.
        unsafe { write_out(str_, end.wrapping_add(1)) };
        return 2;
    }
    if delimiter == b'-' as c_char {
        return 3;
    }
    1
}

/// Parse a comma-separated integer list or bounded integer ranges.
///
/// # Safety
///
/// Upstream C ABI contract: `ints` references writable storage for at least
/// one int and, when `nints > 0`, at least `nints` ints.  Validation mode
/// (`nints == 0`) still permits the single scratch element used upstream.
#[export]
pub unsafe extern "C" fn get_options(
    str_: *const c_char,
    nints: c_int,
    ints: *mut c_int,
) -> *mut c_char {
    let validate = nints == 0;
    let mut i: c_int = 1;
    let mut cursor = str_ as *mut c_char;

    while i < nints || validate {
        let pint = if validate {
            ints
        } else {
            ints.wrapping_offset(i as isize)
        };
        // SAFETY: the cursor and output pointer contracts are forwarded to the
        // same-object upstream helper.
        let res = unsafe { get_option(&mut cursor, pint) };
        if res == 0 {
            break;
        }
        if res == 3 {
            let n = if validate { 0 } else { nints.wrapping_sub(i) };
            // SAFETY: the range helper receives the same live cursor, lower
            // value slot, and remaining capacity as upstream.
            let range_nums = unsafe { get_range(&mut cursor, pint, n) };
            if range_nums < 0 {
                break;
            }
            if !validate && range_nums > n {
                i = nints;
                break;
            }
            if range_nums >= INT_MAX_C.wrapping_sub(i) {
                break;
            }
            i = i.wrapping_add(range_nums.wrapping_sub(1));
        }
        i = i.wrapping_add(1);
        if res == 1 {
            break;
        }
    }

    // SAFETY: upstream requires at least one writable output element even in
    // validation mode.
    unsafe { write_out(ints, i.wrapping_sub(1)) };
    cursor
}

/// Parse a memory-size number with K/M/G/T/P/E binary suffixes.
///
/// # Safety
///
/// Upstream C ABI contract: `ptr` is a readable NUL-terminated string and
/// `retptr` is null or writable pointer storage.
#[export]
pub unsafe extern "C" fn memparse(
    ptr: *const c_char,
    retptr: *mut *mut c_char,
) -> c_ulonglong {
    let mut endptr: *mut c_char = core::ptr::null_mut();
    // SAFETY: simple_strtoull is the exact upstream extern composition.
    let mut ret = unsafe { bindings::simple_strtoull(ptr, &mut endptr, 0) };
    // SAFETY: simple_strtoull initialized endptr and the byte belongs to the
    // caller's string storage.
    let suffix = unsafe { read_ch(endptr) } as u8;
    let shl: c_uint = match suffix {
        b'E' | b'e' => 60,
        b'P' | b'p' => 50,
        b'T' | b't' => 40,
        b'G' | b'g' => 30,
        b'M' | b'm' => 20,
        b'K' | b'k' => 10,
        _ => 0,
    };

    if shl != 0 && ptr != endptr {
        // `shl` is at most 60, so both shifts are in range.  The round-trip
        // comparison is exactly check_shl_overflow for this unsigned u64 case.
        let shifted = ret << shl;
        if (shifted >> shl) != ret {
            ret = u64::MAX;
        } else {
            ret = shifted;
        }
        endptr = endptr.wrapping_add(1);
    }

    if !retptr.is_null() {
        // SAFETY: non-null retptr is writable under the exported contract.
        unsafe { write_out(retptr, endptr) };
    }
    ret
}

/// Test whether a comma-separated option list contains an exact option.
///
/// # Safety
///
/// Upstream C ABI contract: both pointers reference readable NUL-terminated
/// strings.
#[export]
pub unsafe extern "C" fn parse_option_str(
    str_: *const c_char,
    option: *const c_char,
) -> bool {
    let mut cur = str_;
    // SAFETY: both strings satisfy the upstream readable-string contract.
    while unsafe { read_ch(cur) } != 0 {
        // SAFETY: strlen/strncmp are the exact upstream extern composition.
        // Upstream evaluates strlen once for the bounded comparison and then
        // evaluates it again in the taken-prefix branch for the cursor advance.
        let compare_len = unsafe { bindings::strlen(option) };
        // SAFETY: the bounded comparison is forwarded unchanged.
        if unsafe { bindings::strncmp(cur, option, compare_len) } == 0 {
            // SAFETY: the second upstream strlen call has the same readable
            // option-string contract.
            let advance_len = unsafe { bindings::strlen(option) };
            cur = cur.wrapping_add(advance_len);
            // SAFETY: the advanced cursor remains inside or at the terminator
            // of the original string.
            let delimiter = unsafe { read_ch(cur) };
            if delimiter == 0 || delimiter == b',' as c_char {
                return true;
            }
        }

        // SAFETY: scanning stops at NUL or comma within the caller's string.
        while unsafe { read_ch(cur) } != 0 && unsafe { read_ch(cur) } != b',' as c_char {
            cur = cur.wrapping_add(1);
        }
        // SAFETY: the delimiter byte is readable.
        if unsafe { read_ch(cur) } == b',' as c_char {
            cur = cur.wrapping_add(1);
        }
    }
    false
}

/// Parse one in-place kernel-argument token into parameter/value pieces.
///
/// # Safety
///
/// Upstream C ABI contract: `args` is writable NUL-terminated storage, and
/// `param`/`val` are writable output pointer slots.  This function
/// deliberately mutates delimiter and selected quote bytes in place.
#[export]
pub unsafe extern "C" fn next_arg(
    args: *mut c_char,
    param: *mut *mut c_char,
    val: *mut *mut c_char,
) -> *mut c_char {
    let mut cursor = args;
    let mut equals: c_uint = 0;
    let mut in_quote = false;
    let mut quoted = false;

    // SAFETY: the input string is readable under the exported contract.
    if unsafe { read_ch(cursor) } == b'"' as c_char {
        cursor = cursor.wrapping_add(1);
        in_quote = true;
        quoted = true;
    }

    let mut i: c_uint = 0;
    loop {
        // SAFETY: indices scanned by this loop stay within the upstream
        // NUL-terminated token storage until the terminator/delimiter byte.
        let ch = unsafe { read_ch(cursor.wrapping_add(i as usize)) };
        if ch == 0 {
            break;
        }
        // SAFETY: ctype classification uses the same extern table composition.
        if unsafe { isspace_c(ch) } && !in_quote {
            break;
        }
        if equals == 0 && ch == b'=' as c_char {
            equals = i;
        }
        if ch == b'"' as c_char {
            in_quote = !in_quote;
        }
        i = i.wrapping_add(1);
    }

    // SAFETY: the caller supplies writable output pointer slots.
    unsafe { write_out(param, cursor) };
    if equals == 0 {
        // SAFETY: as above.
        unsafe { write_out(val, core::ptr::null_mut()) };
    } else {
        // SAFETY: `equals` is a scanned byte inside writable token storage.
        unsafe { write_ch(cursor.wrapping_add(equals as usize), 0) };
        let mut value = cursor
            .wrapping_add(equals as usize)
            .wrapping_add(1);
        // SAFETY: output slot is writable.  The intermediate assignment is
        // the same order as upstream before optional quote removal.
        unsafe { write_out(val, value) };
        // SAFETY: `value` is inside the scanned string storage.
        if unsafe { read_ch(value) } == b'"' as c_char {
            value = value.wrapping_add(1);
            // SAFETY: output slot remains writable.
            unsafe { write_out(val, value) };
            let last = i.wrapping_sub(1);
            // SAFETY: when a value quote exists, upstream's scan guarantees
            // i > 0; the byte is inside writable token storage.
            if unsafe { read_ch(cursor.wrapping_add(last as usize)) } == b'"' as c_char {
                // SAFETY: same writable byte.
                unsafe { write_ch(cursor.wrapping_add(last as usize), 0) };
            }
        }
    }

    if quoted && i > 0 {
        let last = i - 1;
        // SAFETY: `last` is inside scanned writable token storage.
        if unsafe { read_ch(cursor.wrapping_add(last as usize)) } == b'"' as c_char {
            // SAFETY: same writable byte.
            unsafe { write_ch(cursor.wrapping_add(last as usize), 0) };
        }
    }

    let end_index = i as usize;
    // SAFETY: the delimiter byte is inside scanned storage.
    let delimiter = unsafe { read_ch(cursor.wrapping_add(end_index)) };
    let next = if delimiter != 0 {
        // SAFETY: upstream replaces the delimiter with NUL in place.
        unsafe { write_ch(cursor.wrapping_add(end_index), 0) };
        cursor.wrapping_add(end_index).wrapping_add(1)
    } else {
        cursor.wrapping_add(end_index)
    };

    // SAFETY: skip_spaces is the exact upstream extern composition.  The
    // pointer still references the original writable string allocation.
    unsafe { bindings::skip_spaces(next) }
}

// Upstream export order: get_option, get_options, memparse, next_arg.  All
// four records are plain empty-license/namespace exports.  They are emitted in
// one assembly item because separate global_asm! items do not reliably retain
// source order in LLVM integrated-assembler output.
#[cfg(target_pointer_width = "64")]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_get_option:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad get_option",
    "__export_symbol_get_options:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad get_options",
    "__export_symbol_memparse:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad memparse",
    "__export_symbol_next_arg:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad next_arg",
    ".previous",
);

#[cfg(not(target_pointer_width = "64"))]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_get_option:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long get_option",
    "__export_symbol_get_options:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long get_options",
    "__export_symbol_memparse:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long memparse",
    "__export_symbol_next_arg:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 4",
    ".long next_arg",
    ".previous",
);
