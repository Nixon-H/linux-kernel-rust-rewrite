// SPDX-License-Identifier: GPL-2.0
//! lib/kunit/attributes.c — KUnit test attributes and attribute filtering —
//! exact Rust port.
//!
//! Batch E (lib/kunit). CONFIG_KUNIT=y. Object-verified layout:
//! sizeof(kunit_suite)=0x250, suite test_cases=0x120, suite speed=0x128,
//! suite log=0x238, suite is_init=0x244; sizeof(kunit_case)=0x48, case
//! speed=0x18, status=0x30, module_name=0x38, log=0x40. struct kunit_attr is
//! name=0x0, get_attr=0x8, to_string=0x10, filter=0x18, attr_default=0x20,
//! print=0x28, size=0x30. KUNIT_SKIPPED=2, KUNIT_INDENT_LEN=4, EINVAL=22,
//! ENOMEM=12, KUNIT_SPEED_NORMAL/MAX=3. The pristine object has no exports,
//! no .bss payload, and no .modinfo.

use kernel::bindings;
use kernel::ffi::{c_char, c_int, c_long, c_uint, c_void};

const EINVAL: c_int = 22;
const ENOMEM: c_int = 12;
const PRINT_ALWAYS: c_int = 0;
const PRINT_SUITE: c_int = 1;
const PRINT_NEVER: c_int = 2;
const KUNIT_INDENT_LEN: c_uint = 4;
const KUNIT_SPEED_MAX: c_int = 3;
const KUNIT_SPEED_NORMAL: usize = 3;
const KUNIT_SUITE_SIZE: usize = core::mem::size_of::<bindings::kunit_suite>();
const KUNIT_CASE_SIZE: usize = core::mem::size_of::<bindings::kunit_case>();
const KUNIT_ATTR_COUNT: usize = 3;

const _: () = assert!(KUNIT_SUITE_SIZE == 0x250);
const _: () = assert!(KUNIT_CASE_SIZE == 0x48);
const _: () = assert!(core::mem::offset_of!(bindings::kunit_suite, test_cases) == 0x120);
const _: () = assert!(core::mem::offset_of!(bindings::kunit_suite, attr) == 0x128);
const _: () = assert!(core::mem::offset_of!(bindings::kunit_suite, log) == 0x238);
const _: () = assert!(core::mem::offset_of!(bindings::kunit_suite, is_init) == 0x244);
const _: () = assert!(core::mem::offset_of!(bindings::kunit_case, attr) == 0x18);
const _: () = assert!(core::mem::offset_of!(bindings::kunit_case, status) == 0x30);
const _: () = assert!(core::mem::offset_of!(bindings::kunit_case, module_name) == 0x38);
const _: () = assert!(core::mem::offset_of!(bindings::kunit_case, log) == 0x40);
const _: () = assert!(core::mem::size_of::<KunitAttr>() == 0x30);
const _: () = assert!(core::mem::offset_of!(KunitAttr, print) == 0x28);
const _: () = assert!(core::mem::size_of::<KunitAttrFilter>() == 0x10);
const _: () = assert!(core::mem::size_of::<AttributesRodata>() == 0x40);
const _: () = assert!(core::mem::offset_of!(AttributesRodata, speed_str_list) == 0x20);

/// Exact concatenated contents of .rodata.str1.1 in the pristine object.
/// Important offsets: true=0x0, false=0x5, invalid-input=0xb, "!="=0x37,
/// invalid-operation=0x3a, empty=0x6a, "<="=0x6b, ">="=0x6e,
/// value-not-found=0x71, test printk format=0x9f, test log format=0xb0,
/// suite printk format=0xbf, suite log format=0xcd, operation-not-found=0xd9,
/// attribute-not-found=0x10b, skip=0x136, speed=0x13b, module=0x141,
/// is_init=0x148, unset=0x150, very_slow=0x156, slow=0x160, normal=0x165;
/// total size=0x16c.
#[link_section = ".rodata.str1.1"]
static ATTRIBUTE_STRINGS: [u8; 0x16c] =
    *b"true\0false\0\x013kunit executor: invalid filter input: %s\n\0!=\0\x013kunit executor: invalid filter operation: %s\n\0\0<=\0>=\0\x013kunit executor: filter value not found: %s\n\0\x016%*s# %s.%s: %s\0%*s# %s.%s: %s\0\x016%*s# %s: %s\0%*s# %s: %s\0\x013kunit executor: filter operation not found: %s\n\0\x013kunit executor: attribute not found: %s\n\0skip\0speed\0module\0is_init\0unset\0very_slow\0slow\0normal\0";

macro_rules! stroff {
    ($off:expr) => {
        (core::ptr::addr_of!(ATTRIBUTE_STRINGS) as *const u8).wrapping_add($off)
    };
}

type GetAttrFn = unsafe extern "C" fn(test_or_suite: *mut c_void, is_test: bool) -> *mut c_void;
type ToStringFn = unsafe extern "C" fn(attr: *mut c_void, to_free: *mut bool) -> *const c_char;
type FilterFn = unsafe extern "C" fn(
    attr: *mut c_void,
    input: *const c_char,
    err: *mut c_int,
) -> c_int;

/// Private attribute descriptor, exactly matching the C file's private type.
#[repr(C)]
struct KunitAttr {
    name: *const c_char,
    get_attr: GetAttrFn,
    to_string: ToStringFn,
    filter: FilterFn,
    attr_default: *mut c_void,
    print: c_int,
}

/// Public by-value filter representation from include/kunit/attributes.h.
#[repr(C)]
pub struct KunitAttrFilter {
    attr: *mut KunitAttr,
    input: *mut c_char,
}

/// Read-only data aggregate in exact pristine .rodata order. op_list is the
/// NUL-terminated five-byte C string "<>!="; padding carries it to offset
/// 0x20, where the four-entry speed string pointer array begins.
#[repr(C, align(8))]
struct AttributesRodata {
    op_list: [u8; 5],
    pad: [u8; 0x1b],
    speed_str_list: [*const c_char; 4],
}

/// Sync wrapper for immutable static data containing raw pointers.
#[repr(transparent)]
struct SyncRodata(AttributesRodata);

unsafe impl Sync for SyncRodata {}

#[link_section = ".rodata"]
static ATTRIBUTES_RODATA: SyncRodata = SyncRodata(AttributesRodata {
    op_list: *b"<>!=\0",
    pad: [0; 0x1b],
    speed_str_list: [
        stroff!(0x150) as *const c_char,
        stroff!(0x156) as *const c_char,
        stroff!(0x160) as *const c_char,
        stroff!(0x165) as *const c_char,
    ],
});

/// Sync wrapper for the immutable-in-practice attribute table. It is placed in
/// .data because the C object is a non-const static array.
#[repr(transparent)]
struct SyncAttrTable([KunitAttr; KUNIT_ATTR_COUNT]);

unsafe impl Sync for SyncAttrTable {}

#[link_section = ".data"]
static mut KUNIT_ATTR_TABLE: SyncAttrTable = SyncAttrTable([
    KunitAttr {
        name: stroff!(0x13b) as *const c_char,
        get_attr: attr_speed_get,
        to_string: attr_speed_to_string,
        filter: attr_speed_filter,
        attr_default: KUNIT_SPEED_NORMAL as *mut c_void,
        print: PRINT_ALWAYS,
    },
    KunitAttr {
        name: stroff!(0x141) as *const c_char,
        get_attr: attr_module_get,
        to_string: attr_string_to_string,
        filter: attr_string_filter,
        attr_default: stroff!(0x6a) as *mut c_void,
        print: PRINT_SUITE,
    },
    KunitAttr {
        name: stroff!(0x148) as *const c_char,
        get_attr: attr_is_init_get,
        to_string: attr_bool_to_string,
        filter: attr_bool_filter,
        attr_default: core::ptr::null_mut(),
        print: PRINT_SUITE,
    },
]);

#[inline(always)]
fn bool_int(value: bool) -> c_int {
    if value { 1 } else { 0 }
}

#[inline(always)]
unsafe fn byte_at(s: *const c_char, index: c_int) -> u8 {
    // SAFETY: caller upholds the upstream C string lifetime/index contract.
    unsafe { *(s as *const u8).offset(index as isize) }
}

#[inline(always)]
unsafe fn print_filter_error(fmt: *const c_char, input: *const c_char) {
    // SAFETY: both pointers satisfy the upstream printk format contract.
    unsafe {
        bindings::_printk(fmt, input);
    }
}

#[inline(always)]
fn op_list_ptr() -> *const c_char {
    core::ptr::addr_of!(ATTRIBUTES_RODATA.0.op_list) as *const c_char
}

#[inline(always)]
fn speed_str_list_ptr() -> *const *const c_char {
    core::ptr::addr_of!(ATTRIBUTES_RODATA.0.speed_str_list) as *const *const c_char
}

#[inline(always)]
unsafe fn attr_table_ptr() -> *const KunitAttr {
    // SAFETY: this only forms a raw pointer to the mutable file-local table;
    // synchronization and mutation rules are the upstream static-array rules.
    unsafe { core::ptr::addr_of_mut!(KUNIT_ATTR_TABLE.0) as *const KunitAttr }
}

#[inline(always)]
fn err_ptr<T>(err: c_int) -> *mut T {
    (err as isize as usize) as *mut T
}

#[inline(always)]
fn size_mul(factor1: usize, factor2: usize) -> usize {
    let (bytes, overflow) = factor1.overflowing_mul(factor2);
    if overflow { usize::MAX } else { bytes }
}

/// Indirect through a non-inlined boundary so LLVM emits the upstream strncmp
/// libcall rather than expanding constant-length comparisons inline.
#[inline(never)]
unsafe fn strncmp_call(a: *const c_char, b: *const c_char, n: usize) -> c_int {
    // SAFETY: forwarded upstream string contract.
    unsafe { bindings::strncmp(a, b, n) }
}

/// Copy one 0x48-byte kunit_case. GCC lowers the C struct assignment to
/// `rep movsl` for this fixed size; inline asm reproduces that exact copy and
/// avoids introducing a memcpy/memmove libcall. The kernel x86 ABI guarantees
/// DF is clear here.
#[inline(always)]
unsafe fn copy_kunit_case(dst: *mut bindings::kunit_case, src: *const bindings::kunit_case) {
    // SAFETY: caller guarantees that both pointers are valid for one complete
    // kunit_case and that the source and destination do not overlap. The count
    // is exactly sizeof(kunit_case)/4.
    unsafe {
        core::arch::asm!(
            "rep movsl",
            inout("rsi") src => _,
            inout("rdi") dst => _,
            inout("rcx") KUNIT_CASE_SIZE / 4 => _,
            options(att_syntax, nostack),
        )
    };
}

unsafe extern "C" fn attr_enum_to_string(
    attr: *mut c_void,
    str_list: *const *const c_char,
    to_free: *mut bool,
) -> *const c_char {
    // SAFETY: caller supplies the enum-value representation and a valid
    // string table exactly as the upstream helper requires.
    unsafe {
        let val = attr as usize as c_long;
        *to_free = false;
        if val == 0 {
            return core::ptr::null();
        }
        *str_list.offset(val as isize)
    }
}

unsafe extern "C" fn attr_bool_to_string(attr: *mut c_void, to_free: *mut bool) -> *const c_char {
    // SAFETY: to_free is valid for the call; attr uses the upstream zero/nonzero
    // boolean representation.
    unsafe {
        *to_free = false;
        if !attr.is_null() {
            stroff!(0) as *const c_char
        } else {
            stroff!(0x5) as *const c_char
        }
    }
}

unsafe extern "C" fn attr_speed_to_string(attr: *mut c_void, to_free: *mut bool) -> *const c_char {
    // SAFETY: forwarded upstream helper contract; the speed table is complete
    // for valid KUnit speed values.
    unsafe { attr_enum_to_string(attr, speed_str_list_ptr(), to_free) }
}

unsafe extern "C" fn attr_string_to_string(attr: *mut c_void, to_free: *mut bool) -> *const c_char {
    // SAFETY: to_free is valid for the call; attr is the upstream string pointer.
    unsafe {
        *to_free = false;
        attr as *const c_char
    }
}

/// Integer filter helper. `input_int` is sign-extended to a long exactly as in C.
unsafe fn int_filter(
    val: c_long,
    op: *const c_char,
    input_int: c_int,
    err: *mut c_int,
) -> c_int {
    // SAFETY: op and err satisfy the upstream helper contract.
    unsafe {
        if strncmp_call(op, stroff!(0x6b) as *const c_char, 2) == 0 {
            return bool_int(val <= input_int as c_long);
        }
        if strncmp_call(op, stroff!(0x6e) as *const c_char, 2) == 0 {
            return bool_int(val >= input_int as c_long);
        }
        if strncmp_call(op, stroff!(0x37) as *const c_char, 2) == 0 {
            return bool_int(val != input_int as c_long);
        }

        let first = byte_at(op, 0);
        if first == b'>' {
            return bool_int(val > input_int as c_long);
        }
        if first == b'<' {
            return bool_int(val < input_int as c_long);
        }
        if first == b'=' {
            return bool_int(val == input_int as c_long);
        }

        *err = -EINVAL;
        print_filter_error(stroff!(0x3a) as *const c_char, op);
        0
    }
}

/// Enum filter helper shared in C by enum-valued attributes.
unsafe fn attr_enum_filter(
    attr: *mut c_void,
    input: *const c_char,
    err: *mut c_int,
    str_list: *const *const c_char,
    max: c_int,
) -> c_int {
    // SAFETY: input, err, and str_list satisfy the upstream helper contract.
    unsafe {
        let test_val = attr as usize as c_long;
        let mut input_val = core::ptr::null::<c_char>();
        let mut input_int: c_int = -1;
        let mut i: c_int = 0;

        loop {
            let ch = byte_at(input, i);
            if ch == 0 {
                break;
            }
            if bindings::strchr(op_list_ptr(), ch as c_int).is_null() {
                input_val = input.offset(i as isize);
                break;
            }
            i = i.wrapping_add(1);
        }

        if input_val.is_null() {
            *err = -EINVAL;
            print_filter_error(stroff!(0x71) as *const c_char, input);
            return 0;
        }

        let mut j: c_int = 0;
        while j <= max {
            if bindings::strcmp(input_val, *str_list.offset(j as isize)) == 0 {
                input_int = j;
            }
            j = j.wrapping_add(1);
        }

        if input_int < 0 {
            *err = -EINVAL;
            print_filter_error(stroff!(0xb) as *const c_char, input);
            return 0;
        }

        int_filter(test_val, input, input_int, err)
    }
}

unsafe extern "C" fn attr_speed_filter(
    attr: *mut c_void,
    input: *const c_char,
    err: *mut c_int,
) -> c_int {
    // SAFETY: forwarded upstream filter contract.
    unsafe { attr_enum_filter(attr, input, err, speed_str_list_ptr(), KUNIT_SPEED_MAX) }
}

unsafe extern "C" fn attr_string_filter(
    attr: *mut c_void,
    input: *const c_char,
    err: *mut c_int,
) -> c_int {
    // SAFETY: attr/input/err satisfy the upstream filter callback contract.
    unsafe {
        let str = attr as *const c_char;
        let first = byte_at(input, 0);

        if first == b'<' {
            *err = -EINVAL;
            print_filter_error(stroff!(0xb) as *const c_char, input);
            return 0;
        }
        if first == b'>' {
            *err = -EINVAL;
            print_filter_error(stroff!(0xb) as *const c_char, input);
            return 0;
        }
        if strncmp_call(input, stroff!(0x37) as *const c_char, 2) == 0 {
            return bool_int(bindings::strcmp(input.offset(2), str) != 0);
        }
        if first == b'=' {
            return bool_int(bindings::strcmp(input.offset(1), str) == 0);
        }

        *err = -EINVAL;
        print_filter_error(stroff!(0x3a) as *const c_char, input);
        0
    }
}

unsafe extern "C" fn attr_bool_filter(
    attr: *mut c_void,
    input: *const c_char,
    err: *mut c_int,
) -> c_int {
    // SAFETY: attr/input/err satisfy the upstream filter callback contract.
    unsafe {
        let val = attr as usize as c_long;
        let mut input_str = core::ptr::null::<c_char>();
        let input_int: c_int;
        let mut i: c_int = 0;

        loop {
            let ch = byte_at(input, i);
            if ch == 0 {
                break;
            }
            if bindings::strchr(op_list_ptr(), ch as c_int).is_null() {
                input_str = input.offset(i as isize);
                break;
            }
            i = i.wrapping_add(1);
        }

        if input_str.is_null() {
            *err = -EINVAL;
            print_filter_error(stroff!(0x71) as *const c_char, input);
            return 0;
        }

        if bindings::strcmp(input_str, stroff!(0) as *const c_char) == 0 {
            input_int = 1;
        } else if bindings::strcmp(input_str, stroff!(0x5) as *const c_char) == 0 {
            input_int = 0;
        } else {
            *err = -EINVAL;
            print_filter_error(stroff!(0xb) as *const c_char, input);
            return 0;
        }

        int_filter(val, input, input_int, err)
    }
}

unsafe extern "C" fn attr_speed_get(test_or_suite: *mut c_void, is_test: bool) -> *mut c_void {
    // SAFETY: forwarded upstream getter contract. As in C, the non-selected
    // null pointer is not used on valid call paths.
    unsafe {
        let suite = if is_test {
            core::ptr::null_mut::<bindings::kunit_suite>()
        } else {
            test_or_suite as *mut bindings::kunit_suite
        };
        let test = if is_test {
            test_or_suite as *mut bindings::kunit_case
        } else {
            core::ptr::null_mut::<bindings::kunit_case>()
        };

        if !test.is_null() {
            (*test).attr.speed as usize as *mut c_void
        } else {
            (*suite).attr.speed as usize as *mut c_void
        }
    }
}

unsafe extern "C" fn attr_module_get(test_or_suite: *mut c_void, is_test: bool) -> *mut c_void {
    // SAFETY: forwarded upstream getter contract. Suite module names come from
    // the first test case exactly as upstream.
    unsafe {
        let suite = if is_test {
            core::ptr::null_mut::<bindings::kunit_suite>()
        } else {
            test_or_suite as *mut bindings::kunit_suite
        };
        let test = if is_test {
            test_or_suite as *mut bindings::kunit_case
        } else {
            core::ptr::null_mut::<bindings::kunit_case>()
        };

        if !test.is_null() {
            (*test).module_name as *mut c_void
        } else if bindings::kunit_suite_num_test_cases(suite) > 0 {
            (*(*suite).test_cases).module_name as *mut c_void
        } else {
            stroff!(0x6a) as *mut c_void
        }
    }
}

unsafe extern "C" fn attr_is_init_get(test_or_suite: *mut c_void, is_test: bool) -> *mut c_void {
    // SAFETY: forwarded upstream getter contract. Tests have no is_init value
    // and therefore yield null.
    unsafe {
        let suite = if is_test {
            core::ptr::null_mut::<bindings::kunit_suite>()
        } else {
            test_or_suite as *mut bindings::kunit_suite
        };
        let test = if is_test {
            test_or_suite as *mut bindings::kunit_case
        } else {
            core::ptr::null_mut::<bindings::kunit_case>()
        };

        if !test.is_null() {
            core::ptr::null_mut()
        } else if (*suite).is_init {
            1usize as *mut c_void
        } else {
            core::ptr::null_mut()
        }
    }
}

/// Return the name of the filter's attribute.
#[no_mangle]
pub extern "C" fn kunit_attr_filter_name(filter: KunitAttrFilter) -> *const c_char {
    // SAFETY: valid upstream callers provide a filter whose attr pointer is live.
    unsafe { (*filter.attr).name }
}

/// Print all printable attributes for a test case or suite.
///
/// # Safety
///
/// `test_or_suite` must satisfy the upstream KUnit test/suite contract for the
/// value of `is_test`.
#[no_mangle]
pub unsafe extern "C" fn kunit_print_attr(
    test_or_suite: *mut c_void,
    is_test: bool,
    test_level: c_uint,
) {
    // SAFETY: forwarded upstream API contract. Attribute callbacks come from
    // the immutable file-local table and use the same lifetime rules as C.
    unsafe {
        let suite = if is_test {
            core::ptr::null_mut::<bindings::kunit_suite>()
        } else {
            test_or_suite as *mut bindings::kunit_suite
        };
        let test = if is_test {
            test_or_suite as *mut bindings::kunit_case
        } else {
            core::ptr::null_mut::<bindings::kunit_case>()
        };
        let mut to_free = false;
        let table = attr_table_ptr();
        let mut i = 0usize;

        while i < KUNIT_ATTR_COUNT {
            let entry = table.add(i);
            let print = (*entry).print;
            if print == PRINT_NEVER || (!test.is_null() && print == PRINT_SUITE) {
                i = i.wrapping_add(1);
                continue;
            }

            let attr = ((*entry).get_attr)(test_or_suite, is_test);
            if !attr.is_null() {
                let attr_name = (*entry).name;
                let attr_str = ((*entry).to_string)(attr, core::ptr::addr_of_mut!(to_free));
                let indent = test_level.wrapping_mul(KUNIT_INDENT_LEN) as c_int;
                let empty = stroff!(0x6a) as *const c_char;

                if !test.is_null() {
                    bindings::_printk(
                        stroff!(0x9f) as *const c_char,
                        indent,
                        empty,
                        (*test).name,
                        attr_name,
                        attr_str,
                    );
                    bindings::kunit_log_append(
                        (*test).log,
                        stroff!(0xb0) as *const c_char,
                        indent,
                        empty,
                        (*test).name,
                        attr_name,
                        attr_str,
                    );
                } else {
                    bindings::_printk(
                        stroff!(0xbf) as *const c_char,
                        indent,
                        empty,
                        attr_name,
                        attr_str,
                    );
                    bindings::kunit_log_append(
                        (*suite).log,
                        stroff!(0xcd) as *const c_char,
                        indent,
                        empty,
                        attr_name,
                        attr_str,
                    );
                }

                if to_free {
                    bindings::kfree(attr_str as *const c_void);
                }
            }

            i = i.wrapping_add(1);
        }
    }
}

/// Return the number of attribute filters in a comma-separated input string.
///
/// # Safety
///
/// `input` must be a live NUL-terminated C string.
#[no_mangle]
pub unsafe extern "C" fn kunit_get_filter_count(input: *mut c_char) -> c_int {
    // SAFETY: forwarded upstream C-string contract. Arithmetic is wrapping to
    // match int arithmetic in the kernel object.
    unsafe {
        let mut i: c_int = 0;
        let mut comma_index: c_int = 0;
        let mut count: c_int = 0;

        loop {
            let ch = byte_at(input, i);
            if ch == 0 {
                break;
            }
            if ch == b',' {
                if i.wrapping_sub(comma_index) > 1 {
                    count = count.wrapping_add(1);
                }
                comma_index = i;
            }
            i = i.wrapping_add(1);
        }

        if i.wrapping_sub(comma_index) > 0 {
            count = count.wrapping_add(1);
        }
        count
    }
}

/// Parse and return the next attribute filter.
///
/// # Safety
///
/// `filters` must point to a live mutable string pointer and `err` must be
/// valid for writes. The input string is temporarily mutated exactly as in C.
#[no_mangle]
pub unsafe extern "C" fn kunit_next_attr_filter(
    filters: *mut *mut c_char,
    err: *mut c_int,
) -> KunitAttrFilter {
    // SAFETY: forwarded upstream parsing contract. Operator and comma bytes are
    // restored or deliberately replaced exactly as in the C implementation.
    unsafe {
        let mut filter = KunitAttrFilter {
            attr: core::ptr::null_mut(),
            input: core::ptr::null_mut(),
        };
        let mut comma_index: c_int = 0;
        let mut new_start_index: c_int = 0;
        let mut op_index: c_int = -1;
        let mut attr_index: c_int = -1;
        let mut i: c_int = 0;
        let input = *filters;

        loop {
            let ch = byte_at(input, i);
            if ch == 0 {
                break;
            }

            if op_index < 0 && !bindings::strchr(op_list_ptr(), ch as c_int).is_null() {
                op_index = i;
            } else if comma_index == 0 && ch == b',' {
                comma_index = i;
            } else if comma_index != 0 && ch != b' ' {
                new_start_index = i;
                break;
            }
            i = i.wrapping_add(1);
        }

        if op_index <= 0 {
            *err = -EINVAL;
            print_filter_error(stroff!(0xd9) as *const c_char, input);
            return filter;
        }

        let op_pos = input.offset(op_index as isize) as *mut u8;
        let op = *op_pos;
        *op_pos = 0;

        let table = attr_table_ptr();
        let mut j: c_int = 0;
        while j < KUNIT_ATTR_COUNT as c_int {
            if bindings::strcmp(input, (*table.offset(j as isize)).name) == 0 {
                attr_index = j;
                break;
            }
            j = j.wrapping_add(1);
        }

        *op_pos = op;

        if attr_index < 0 {
            *err = -EINVAL;
            print_filter_error(stroff!(0x10b) as *const c_char, input);
        } else {
            filter.attr = table.offset(attr_index as isize) as *mut KunitAttr;
        }

        if comma_index > 0 {
            *(input.offset(comma_index as isize) as *mut u8) = 0;
            filter.input = input.offset(op_index as isize);
            *filters = input.offset(new_start_index as isize);
        } else {
            filter.input = input.offset(op_index as isize);
            *filters = core::ptr::null_mut();
        }

        filter
    }
}

/// Return a copy of the suite containing only tests that pass the filter.
///
/// # Safety
///
/// All pointers and the by-value filter must satisfy the upstream C API
/// contract. Ownership of the returned suite and test-case array follows the
/// upstream allocation contract.
#[no_mangle]
pub unsafe extern "C" fn kunit_filter_attr_tests(
    suite: *const bindings::kunit_suite,
    filter: KunitAttrFilter,
    action: *mut c_char,
    err: *mut c_int,
) -> *mut bindings::kunit_suite {
    // SAFETY: forwarded upstream API contract. Allocation multiplication uses
    // size_mul saturation; the error label is reached on both success and
    // failure exactly as in C.
    unsafe {
        let copy = bindings::kmemdup_noprof(
            suite as *const c_void,
            KUNIT_SUITE_SIZE,
            bindings::GFP_KERNEL,
        ) as *mut bindings::kunit_suite;
        if copy.is_null() {
            return err_ptr(-ENOMEM);
        }

        let mut count: c_int = 0;
        let mut test_case = (*suite).test_cases;
        while (*test_case).run_case.is_some() {
            count = count.wrapping_add(1);
            test_case = test_case.add(1);
        }

        let alloc_count = count.wrapping_add(1) as isize as usize;
        let alloc_size = size_mul(alloc_count, KUNIT_CASE_SIZE);
        let filtered = bindings::__kmalloc_noprof(
            alloc_size,
            bindings::GFP_KERNEL | bindings::__GFP_ZERO,
        ) as *mut bindings::kunit_case;
        if filtered.is_null() {
            bindings::kfree(copy as *const c_void);
            return err_ptr(-ENOMEM);
        }

        let mut n: c_int = 0;

        'filtering: {
            let default_result = ((*filter.attr).filter)(
                (*filter.attr).attr_default,
                filter.input,
                err,
            ) != 0;
            if *err != 0 {
                break 'filtering;
            }

            let suite_val = ((*filter.attr).get_attr)(suite as *mut c_void, false);
            let suite_result = ((*filter.attr).filter)(suite_val, filter.input, err) != 0;
            if *err != 0 {
                break 'filtering;
            }

            let mut test_case = (*suite).test_cases;
            while (*test_case).run_case.is_some() {
                let test_val = ((*filter.attr).get_attr)(test_case as *mut c_void, true);
                let test_result = ((*filter.attr).filter)(
                    ((*filter.attr).get_attr)(test_case as *mut c_void, true),
                    filter.input,
                    err,
                ) != 0;
                if *err != 0 {
                    break 'filtering;
                }

                let mut result = false;
                if !test_val.is_null() {
                    if test_result {
                        result = true;
                    }
                } else if !suite_val.is_null() {
                    if suite_result {
                        result = true;
                    }
                } else if default_result {
                    result = true;
                }

                if result {
                    copy_kunit_case(filtered.offset(n as isize), test_case);
                    n = n.wrapping_add(1);
                } else if !action.is_null()
                    && bindings::strcmp(action, stroff!(0x136) as *const c_char) == 0
                {
                    (*test_case).status = bindings::kunit_status_KUNIT_SKIPPED;
                    copy_kunit_case(filtered.offset(n as isize), test_case);
                    n = n.wrapping_add(1);
                }

                test_case = test_case.add(1);
            }
        }

        if n == 0 || *err != 0 {
            bindings::kfree(copy as *const c_void);
            bindings::kfree(filtered as *const c_void);
            return core::ptr::null_mut();
        }

        (*copy).test_cases = filtered;
        copy
    }
}
