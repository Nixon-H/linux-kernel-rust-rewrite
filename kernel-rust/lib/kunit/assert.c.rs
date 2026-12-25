// SPDX-License-Identifier: GPL-2.0
//! lib/kunit/assert.c — KUnit assertion serialization — exact Rust port.
//!
//! Batch E (lib/kunit). CONFIG_KUNIT=y, so VISIBLE_IF_KUNIT symbols remain
//! globally visible but unexported. Object-verified layout: unary condition=0x0
//! and expected_true=0x8; ptr text=0x0 and value=0x8; binary/str text=0x0,
//! left=0x8, right=0x10; mem additionally size=0x18. Error pointers compare
//! unsigned above 0xfffffffffffff000. is_literal uses dynamic __kmalloc_noprof
//! with GFP_KERNEL=0xcc0. The pristine object has no .modinfo, data, or bss.

use kernel::bindings;
use kernel::ffi::{c_char, c_int, c_long, c_longlong, c_void};

const MAX_ERRNO_RANGE_START: usize = 0xfffffffffffff000;

const _: () = assert!(core::mem::offset_of!(bindings::kunit_unary_assert, condition) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::kunit_unary_assert, expected_true) == 8);
const _: () = assert!(core::mem::offset_of!(bindings::kunit_ptr_not_err_assert, text) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::kunit_ptr_not_err_assert, value) == 8);
const _: () = assert!(core::mem::offset_of!(bindings::kunit_binary_assert, text) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::kunit_binary_assert, left_value) == 8);
const _: () = assert!(core::mem::offset_of!(bindings::kunit_binary_assert, right_value) == 0x10);
const _: () = assert!(core::mem::offset_of!(bindings::kunit_mem_assert, size) == 0x18);

unsafe extern "C" {
    fn string_stream_add(
        stream: *mut bindings::string_stream,
        fmt: *const c_char,
        ...
    ) -> c_int;
}

/// Exact concatenated contents of .rodata.str1.1 in the pristine object.
/// Important offsets: EXPECTATION=0x0, ASSERTION=0xc, prologue=0x16,
/// %pV=0x2a, newline-%pV=0x2e, true=0x33, false=0x5d, not-null=0x87,
/// not-error=0xac, binary=0xd7, ptr-newline=0xf3, ptr=0x106, %lld=0x118,
/// int-newline=0x11d, int=0x13a, str-newline=0x156, str=0x16a,
/// subtest-indent=0x17d, newline-indent=0x186, hexdiff=0x190,
/// hexsame=0x197, mem-label=0x19e, newline=0x1ad; total size=0x1af.
#[link_section = ".rodata.str1.1"]
static ASSERT_STRINGS: [u8; 0x1af] =
    *b"EXPECTATION\0ASSERTION\0%s FAILED at %s:%d\n\0%pV\0\n%pV\0    Expected %s to be true, but is false\n\0    Expected %s to be false, but is true\n\0    Expected %s is not null, but is\n\0    Expected %s is not error, but is: %ld\n\0    Expected %s %s %s, but\n\0        %s == %px\n\0        %s == %px\0%lld\0        %s == %lld (0x%llx)\n\0        %s == %lld (0x%llx)\0        %s == \"%s\"\n\0        %s == \"%s\"\0        \0\n        \0<%02x>\0 %02x \0        %s ==\n\0\n\0";

macro_rules! stroff {
    ($off:expr) => {
        (core::ptr::addr_of!(ASSERT_STRINGS) as *const u8).wrapping_add($off)
            as *const c_char
    };
}

#[inline(always)]
fn is_err(ptr: *const c_void) -> bool {
    ptr as usize > MAX_ERRNO_RANGE_START
}

/// Print the assertion-type prologue to a string stream.
///
/// # Safety
///
/// All pointers must satisfy the upstream KUnit assertion-format contracts.
#[no_mangle]
pub unsafe extern "C" fn kunit_assert_prologue(
    loc: *const bindings::kunit_loc,
    type_: bindings::kunit_assert_type,
    stream: *mut bindings::string_stream,
) {
    // SAFETY: forwarded upstream API contract. Unknown enum values use a null
    // type string exactly as the upstream switch with no default does.
    unsafe {
        let expect_or_assert = match type_ {
            bindings::kunit_assert_type_KUNIT_EXPECTATION => stroff!(0),
            bindings::kunit_assert_type_KUNIT_ASSERTION => stroff!(0xc),
            _ => core::ptr::null(),
        };
        string_stream_add(
            stream,
            stroff!(0x16),
            expect_or_assert,
            (*loc).file,
            (*loc).line,
        );
    }
}

/// Print an optional assertion message.
///
/// # Safety
///
/// `message` and `stream` must satisfy the upstream C API contract.
#[no_mangle]
pub unsafe extern "C" fn kunit_assert_print_msg(
    message: *const bindings::va_format,
    stream: *mut bindings::string_stream,
) {
    // SAFETY: forwarded upstream API contract.
    unsafe {
        if !(*message).fmt.is_null() {
            string_stream_add(stream, stroff!(0x2e), message);
        }
    }
}

/// Format a fail assertion.
///
/// # Safety
///
/// All pointers must satisfy the upstream assertion-format callback contract.
#[no_mangle]
pub unsafe extern "C" fn kunit_fail_assert_format(
    _assert: *const bindings::kunit_assert,
    message: *const bindings::va_format,
    stream: *mut bindings::string_stream,
) {
    // SAFETY: forwarded upstream API contract.
    unsafe {
        string_stream_add(stream, stroff!(0x2a), message);
    }
}

/// Format a unary assertion.
///
/// # Safety
///
/// `assert` must point to a live kunit_unary_assert as in C.
#[no_mangle]
pub unsafe extern "C" fn kunit_unary_assert_format(
    assert: *const bindings::kunit_assert,
    message: *const bindings::va_format,
    stream: *mut bindings::string_stream,
) {
    // SAFETY: assert is the zero-offset first member of kunit_unary_assert,
    // so the enclosing-object cast is exact.
    unsafe {
        let unary_assert = assert as *const bindings::kunit_unary_assert;
        let fmt = if (*unary_assert).expected_true {
            stroff!(0x33)
        } else {
            stroff!(0x5d)
        };
        string_stream_add(stream, fmt, (*unary_assert).condition);
        kunit_assert_print_msg(message, stream);
    }
}

/// Format a pointer-not-error assertion.
///
/// # Safety
///
/// `assert` must point to a live kunit_ptr_not_err_assert as in C.
#[no_mangle]
pub unsafe extern "C" fn kunit_ptr_not_err_assert_format(
    assert: *const bindings::kunit_assert,
    message: *const bindings::va_format,
    stream: *mut bindings::string_stream,
) {
    // SAFETY: assert is the zero-offset first member of the enclosing type.
    unsafe {
        let ptr_assert = assert as *const bindings::kunit_ptr_not_err_assert;
        let value = (*ptr_assert).value;
        if value.is_null() {
            string_stream_add(stream, stroff!(0x87), (*ptr_assert).text);
        } else if is_err(value) {
            string_stream_add(
                stream,
                stroff!(0xac),
                (*ptr_assert).text,
                value as isize as c_long,
            );
        }
        kunit_assert_print_msg(message, stream);
    }
}

/// Check whether `text` is the decimal literal representing `value`.
///
/// # Safety
///
/// `text` must be a valid NUL-terminated C string.
#[no_mangle]
pub unsafe extern "C" fn is_literal(text: *const c_char, value: c_longlong) -> bool {
    // SAFETY: forwarded upstream API contract. The temporary allocation is
    // owned by this function and freed on the success allocation path exactly
    // as in C.
    unsafe {
        let len = bindings::snprintf(
            core::ptr::null_mut(),
            0,
            stroff!(0x118),
            value,
        );
        if bindings::strlen(text) != len as isize as usize {
            return false;
        }

        let alloc_len = len.wrapping_add(1);
        let buffer = bindings::__kmalloc_noprof(
            alloc_len as isize as usize,
            bindings::GFP_KERNEL,
        ) as *mut c_char;
        if buffer.is_null() {
            return false;
        }

        bindings::snprintf(
            buffer,
            alloc_len as isize as usize,
            stroff!(0x118),
            value,
        );
        let ret = bindings::strncmp(buffer, text, len as isize as usize) == 0;
        bindings::kfree(buffer as *const c_void);
        ret
    }
}

/// Format a binary integer assertion.
///
/// # Safety
///
/// `assert` must point to a live kunit_binary_assert as in C.
#[no_mangle]
pub unsafe extern "C" fn kunit_binary_assert_format(
    assert: *const bindings::kunit_assert,
    message: *const bindings::va_format,
    stream: *mut bindings::string_stream,
) {
    // SAFETY: assert is the zero-offset first member of the enclosing type.
    unsafe {
        let binary_assert = assert as *const bindings::kunit_binary_assert;
        let text = (*binary_assert).text;
        string_stream_add(
            stream,
            stroff!(0xd7),
            (*text).left_text,
            (*text).operation,
            (*text).right_text,
        );
        if !is_literal((*text).left_text, (*binary_assert).left_value) {
            string_stream_add(
                stream,
                stroff!(0x11d),
                (*text).left_text,
                (*binary_assert).left_value,
                (*binary_assert).left_value,
            );
        }
        if !is_literal((*text).right_text, (*binary_assert).right_value) {
            string_stream_add(
                stream,
                stroff!(0x13a),
                (*text).right_text,
                (*binary_assert).right_value,
                (*binary_assert).right_value,
            );
        }
        kunit_assert_print_msg(message, stream);
    }
}

/// Format a binary pointer assertion.
///
/// # Safety
///
/// `assert` must point to a live kunit_binary_ptr_assert as in C.
#[no_mangle]
pub unsafe extern "C" fn kunit_binary_ptr_assert_format(
    assert: *const bindings::kunit_assert,
    message: *const bindings::va_format,
    stream: *mut bindings::string_stream,
) {
    // SAFETY: assert is the zero-offset first member of the enclosing type.
    unsafe {
        let binary_assert = assert as *const bindings::kunit_binary_ptr_assert;
        let text = (*binary_assert).text;
        string_stream_add(
            stream,
            stroff!(0xd7),
            (*text).left_text,
            (*text).operation,
            (*text).right_text,
        );
        string_stream_add(
            stream,
            stroff!(0xf3),
            (*text).left_text,
            (*binary_assert).left_value,
        );
        string_stream_add(
            stream,
            stroff!(0x106),
            (*text).right_text,
            (*binary_assert).right_value,
        );
        kunit_assert_print_msg(message, stream);
    }
}

/// Check whether KUNIT_EXPECT_STREQ arguments were string literals.
///
/// # Safety
///
/// `text` and `value` must be valid NUL-terminated C strings.
#[no_mangle]
pub unsafe extern "C" fn is_str_literal(text: *const c_char, value: *const c_char) -> bool {
    // SAFETY: forwarded upstream API contract. The strlen result is truncated
    // to int exactly as the C local variable conversion does.
    unsafe {
        let len = bindings::strlen(text) as c_int;
        if len < 2 {
            return false;
        }
        if *text != b'"' as c_char
            || *text.offset((len - 1) as isize) != b'"' as c_char
        {
            return false;
        }

        bindings::strncmp(
            text.add(1),
            value,
            len.wrapping_sub(2) as isize as usize,
        ) == 0
    }
}

/// Format a binary string assertion.
///
/// # Safety
///
/// `assert` must point to a live kunit_binary_str_assert as in C.
#[no_mangle]
pub unsafe extern "C" fn kunit_binary_str_assert_format(
    assert: *const bindings::kunit_assert,
    message: *const bindings::va_format,
    stream: *mut bindings::string_stream,
) {
    // SAFETY: assert is the zero-offset first member of the enclosing type.
    unsafe {
        let binary_assert = assert as *const bindings::kunit_binary_str_assert;
        let text = (*binary_assert).text;
        string_stream_add(
            stream,
            stroff!(0xd7),
            (*text).left_text,
            (*text).operation,
            (*text).right_text,
        );
        if !is_str_literal((*text).left_text, (*binary_assert).left_value as *const c_char) {
            string_stream_add(
                stream,
                stroff!(0x156),
                (*text).left_text,
                (*binary_assert).left_value,
            );
        }
        if !is_str_literal((*text).right_text, (*binary_assert).right_value as *const c_char) {
            string_stream_add(
                stream,
                stroff!(0x16a),
                (*text).right_text,
                (*binary_assert).right_value,
            );
        }
        kunit_assert_print_msg(message, stream);
    }
}

/// Add a compared hexdump of two buffers to a string stream.
///
/// # Safety
///
/// `buf` and `compared_buf` must each be readable for `len` bytes and `stream`
/// must be live.
#[no_mangle]
pub unsafe extern "C" fn kunit_assert_hexdump(
    stream: *mut bindings::string_stream,
    buf: *const c_void,
    compared_buf: *const c_void,
    len: usize,
) {
    // SAFETY: forwarded upstream API contract. Index arithmetic wraps like
    // C size_t arithmetic, though the loop cannot pass len without wrapping.
    unsafe {
        let buf1 = buf as *const u8;
        let buf2 = compared_buf as *const u8;
        string_stream_add(stream, stroff!(0x17d));

        let mut i = 0usize;
        while i < len {
            if i % 16 == 0 && i != 0 {
                string_stream_add(stream, stroff!(0x186));
            }

            let left = *buf1.add(i);
            let right = *buf2.add(i);
            if left != right {
                string_stream_add(stream, stroff!(0x190), left as c_int);
            } else {
                string_stream_add(stream, stroff!(0x197), left as c_int);
            }
            i = i.wrapping_add(1);
        }
    }
}

/// Format a memory comparison assertion.
///
/// # Safety
///
/// `assert` must point to a live kunit_mem_assert as in C.
#[no_mangle]
pub unsafe extern "C" fn kunit_mem_assert_format(
    assert: *const bindings::kunit_assert,
    message: *const bindings::va_format,
    stream: *mut bindings::string_stream,
) {
    // SAFETY: assert is the zero-offset first member of the enclosing type.
    unsafe {
        let mem_assert = assert as *const bindings::kunit_mem_assert;
        let text = (*mem_assert).text;
        if (*mem_assert).left_value.is_null() {
            string_stream_add(stream, stroff!(0x87), (*text).left_text);
        } else if (*mem_assert).right_value.is_null() {
            string_stream_add(stream, stroff!(0x87), (*text).right_text);
        } else {
            string_stream_add(
                stream,
                stroff!(0xd7),
                (*text).left_text,
                (*text).operation,
                (*text).right_text,
            );
            string_stream_add(stream, stroff!(0x19e), (*text).left_text);
            kunit_assert_hexdump(
                stream,
                (*mem_assert).left_value,
                (*mem_assert).right_value,
                (*mem_assert).size,
            );
            string_stream_add(stream, stroff!(0x1ad));
            string_stream_add(stream, stroff!(0x19e), (*text).right_text);
            kunit_assert_hexdump(
                stream,
                (*mem_assert).right_value,
                (*mem_assert).left_value,
                (*mem_assert).size,
            );
            kunit_assert_print_msg(message, stream);
        }
    }
}

// Ordered pristine export emission. All eight exports are GPL-only; the
// addressable entries are in reverse export order exactly as GCC emits them.
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_kunit_assert_prologue:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad kunit_assert_prologue",
    "__export_symbol_kunit_fail_assert_format:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad kunit_fail_assert_format",
    "__export_symbol_kunit_unary_assert_format:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad kunit_unary_assert_format",
    "__export_symbol_kunit_ptr_not_err_assert_format:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad kunit_ptr_not_err_assert_format",
    "__export_symbol_kunit_binary_assert_format:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad kunit_binary_assert_format",
    "__export_symbol_kunit_binary_ptr_assert_format:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad kunit_binary_ptr_assert_format",
    "__export_symbol_kunit_binary_str_assert_format:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad kunit_binary_str_assert_format",
    "__export_symbol_kunit_mem_assert_format:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad kunit_mem_assert_format",
    ".section \".discard.addressable\", \"aw\"",
    ".balign 8",
    "__UNIQUE_ID_addressable_kunit_mem_assert_format_225:",
    ".quad kunit_mem_assert_format",
    "__UNIQUE_ID_addressable_kunit_binary_str_assert_format_224:",
    ".quad kunit_binary_str_assert_format",
    "__UNIQUE_ID_addressable_kunit_binary_ptr_assert_format_223:",
    ".quad kunit_binary_ptr_assert_format",
    "__UNIQUE_ID_addressable_kunit_binary_assert_format_222:",
    ".quad kunit_binary_assert_format",
    "__UNIQUE_ID_addressable_kunit_ptr_not_err_assert_format_221:",
    ".quad kunit_ptr_not_err_assert_format",
    "__UNIQUE_ID_addressable_kunit_unary_assert_format_220:",
    ".quad kunit_unary_assert_format",
    "__UNIQUE_ID_addressable_kunit_fail_assert_format_219:",
    ".quad kunit_fail_assert_format",
    "__UNIQUE_ID_addressable_kunit_assert_prologue_218:",
    ".quad kunit_assert_prologue",
    ".previous",
);
