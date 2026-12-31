// SPDX-License-Identifier: GPL-2.0-only
//! Kernel `%p` extension formatters for the modular `lib/vsprintf.c` port.

use core::ffi::VaList;
use kernel::bindings;
use kernel::ffi::{c_char, c_int, c_uint, c_ulong, c_void};

use crate::{
    debug_weak_hash_enabled, isalpha, isascii, isprint, kptr_restrict_value,
    no_hash_pointers_enabled, ptr_lt, ptr_to_hashval_impl, read_char, read_once, write_char,
    PrintfSpec, LEFT, MAX_ERRNO, SMALL, SPECIAL, ZEROPAD,
};
use crate::vsprintf_core::{
    err_ptr, error_string, hex_asc_hi, hex_asc_lo, hex_byte_pack, hex_byte_pack_upper, number,
    pointer_string, put_dec_trunc8, special_hex_number, string, string_nocheck, widen_string,
};
use crate::vsprintf_core::check_pointer;

pub(crate) const DEFAULT_STR_SPEC: PrintfSpec = PrintfSpec {
    flags: 0,
    base: 0,
    precision: -1,
    field_width: -1,
};
pub(crate) const DEFAULT_FLAG_SPEC: PrintfSpec = PrintfSpec {
    flags: SPECIAL | SMALL,
    base: 16,
    precision: -1,
    field_width: 0,
};
pub(crate) const DEFAULT_DEC_SPEC: PrintfSpec = PrintfSpec {
    flags: 0,
    base: 10,
    precision: -1,
    field_width: 0,
};
const DEFAULT_DEC02_SPEC: PrintfSpec = PrintfSpec {
    flags: ZEROPAD,
    base: 10,
    precision: -1,
    field_width: 2,
};
const DEFAULT_DEC04_SPEC: PrintfSpec = PrintfSpec {
    flags: ZEROPAD,
    base: 10,
    precision: -1,
    field_width: 4,
};
const DEFAULT_DEC09_SPEC: PrintfSpec = PrintfSpec {
    flags: ZEROPAD,
    base: 10,
    precision: -1,
    field_width: 9,
};

/// Upstream `default_dec_spec` object.  Besides being passed by value, its
/// address is retained in the page-flags field table exactly as upstream.
#[export_name = "default_dec_spec"]
#[allow(non_upper_case_globals)]
static default_dec_spec: PrintfSpec = DEFAULT_DEC_SPEC;

/// Upstream `default_flag_spec` object, likewise addressable through `pff`.
#[export_name = "default_flag_spec"]
#[allow(non_upper_case_globals)]
static default_flag_spec: PrintfSpec = DEFAULT_FLAG_SPEC;

/// Upstream `resource_string.io_spec` object.
#[export_name = "resource_string.io_spec"]
#[allow(non_upper_case_globals)]
static resource_string_io_spec: PrintfSpec = PrintfSpec {
    flags: SPECIAL | SMALL | ZEROPAD,
    base: 16,
    precision: -1,
    field_width: 6,
};

/// Upstream `resource_string.mem_spec` object.
#[export_name = "resource_string.mem_spec"]
#[allow(non_upper_case_globals)]
static resource_string_mem_spec: PrintfSpec = PrintfSpec {
    flags: SPECIAL | SMALL | ZEROPAD,
    base: 16,
    precision: -1,
    field_width: 10,
};

/// Upstream `resource_string.bus_spec` object.
#[export_name = "resource_string.bus_spec"]
#[allow(non_upper_case_globals)]
static resource_string_bus_spec: PrintfSpec = PrintfSpec {
    flags: SMALL | ZEROPAD,
    base: 16,
    precision: -1,
    field_width: 2,
};

const KSYM_SYMBOL_LEN: usize = 674;
const AF_INET: u16 = bindings::AF_INET as u16;
const AF_INET6: u16 = bindings::AF_INET6 as u16;
const ESCAPE_SPACE: c_uint = 1 << 0;
const ESCAPE_SPECIAL: c_uint = 1 << 1;
const ESCAPE_NULL: c_uint = 1 << 2;
const ESCAPE_OCTAL: c_uint = 1 << 3;
const ESCAPE_ANY: c_uint = ESCAPE_SPACE | ESCAPE_SPECIAL | ESCAPE_NULL | ESCAPE_OCTAL;
const ESCAPE_NP: c_uint = 1 << 4;
const ESCAPE_ANY_NP: c_uint = ESCAPE_ANY | ESCAPE_NP;
const ESCAPE_HEX: c_uint = 1 << 5;

const IORESOURCE_IO: c_ulong = 0x0000_0100;
const IORESOURCE_MEM: c_ulong = 0x0000_0200;
const IORESOURCE_IRQ: c_ulong = 0x0000_0400;
const IORESOURCE_DMA: c_ulong = 0x0000_0800;
const IORESOURCE_BUS: c_ulong = 0x0000_1000;
const IORESOURCE_PREFETCH: c_ulong = 0x0000_2000;
const IORESOURCE_MEM_64: c_ulong = 0x0010_0000;
const IORESOURCE_WINDOW: c_ulong = 0x0020_0000;
const IORESOURCE_DISABLED: c_ulong = 0x1000_0000;
const IORESOURCE_UNSET: c_ulong = 0x2000_0000;

const NR_PAGEFLAGS: c_int = 21;
const ZONES_WIDTH: c_int = 2;
const SECTIONS_WIDTH: c_int = 0;
const NODES_WIDTH: c_int = 0;
const LAST_CPUPID_WIDTH: c_int = 0;
const KASAN_TAG_WIDTH: c_int = 0;
const ZONES_PGSHIFT: c_int = 62;
const SECTIONS_PGSHIFT: c_int = 0;
const NODES_PGSHIFT: c_int = 0;
const LAST_CPUPID_PGSHIFT: c_int = 0;
const KASAN_TAG_PGSHIFT: c_int = 0;
const PAGEFLAGS_MASK: c_ulong = (1 << NR_PAGEFLAGS) - 1;

unsafe extern "C" {
    static pageflag_names: [bindings::trace_print_flags; 0usize];
    static vmaflag_names: [bindings::trace_print_flags; 0usize];
    static gfpflag_names: [bindings::trace_print_flags; 0usize];
}

/// x86-64 upstream `hash_long(ptr, 32)` for the weak early-boot mode.
#[inline(always)]
fn hash_long(val: c_ulong, bits: c_uint) -> c_ulong {
    const GOLDEN_RATIO_64: u64 = 0x61c8_8646_80b5_83eb;
    let hash = (val as u64).wrapping_mul(GOLDEN_RATIO_64);
    (hash >> (64 - bits)) as c_ulong
}

/// Whether a pointer is in upstream's error range.
#[inline(always)]
fn is_err(ptr: *const c_void) -> bool {
    (ptr as usize) >= usize::MAX.wrapping_sub(MAX_ERRNO).wrapping_add(1)
}

/// Whether a pointer is NULL or in upstream's error range.
#[inline(always)]
fn is_err_or_null(ptr: *const c_void) -> bool {
    ptr.is_null() || is_err(ptr)
}

/// Upstream hashed/stable identifier formatting.
///
/// # Safety
///
/// Standard upstream virtual-end output contract.
pub(crate) unsafe extern "C" fn ptr_to_id(
    buf: *mut c_char,
    end: *mut c_char,
    ptr: *const c_void,
    mut spec: PrintfSpec,
) -> *mut c_char {
    if is_err_or_null(ptr) {
        // SAFETY: forwarded output contract.
        return unsafe { pointer_string(buf, end, ptr, spec) };
    }

    // SAFETY: read-only access to the upstream static policy scalar.
    if unsafe { debug_weak_hash_enabled() } {
        let hashval = hash_long(ptr as c_ulong, 32);
        // SAFETY: forwarded output contract.
        return unsafe { pointer_string(buf, end, hashval as *const c_void, spec) };
    }

    let mut hashval: c_ulong = 0;
    // SAFETY: hashval is writable local storage.
    let ret = unsafe { ptr_to_hashval_impl(ptr, &mut hashval) };
    if ret != 0 {
        spec.field_width = 2 * core::mem::size_of::<*const c_void>() as c_int;
        // SAFETY: static valid NUL-terminated string/output contract.
        return unsafe { error_string(buf, end, c"(____ptrval____)".as_ptr().cast::<c_char>(), spec) };
    }
    // SAFETY: forwarded output contract.
    unsafe { pointer_string(buf, end, hashval as *const c_void, spec) }
}

/// Upstream default hashed-pointer policy.
///
/// # Safety
///
/// Standard upstream virtual-end output contract.
#[export_name = "default_pointer"]
pub(crate) unsafe extern "C" fn default_pointer(
    buf: *mut c_char,
    end: *mut c_char,
    ptr: *const c_void,
    spec: PrintfSpec,
) -> *mut c_char {
    // SAFETY: read-only access to exported upstream policy scalar.
    if unsafe { no_hash_pointers_enabled() } {
        // SAFETY: forwarded output contract.
        return unsafe { pointer_string(buf, end, ptr, spec) };
    }
    // SAFETY: forwarded output contract.
    unsafe { ptr_to_id(buf, end, ptr, spec) }
}

/// Active-config `%pK` restricted-pointer policy.
///
/// With `CONFIG_MULTIUSER` unset, upstream's capability and credential tests
/// compile to success, so only interrupt-context discrimination remains.
///
/// # Safety
///
/// Standard upstream virtual-end output contract.
#[export_name = "restricted_pointer"]
pub(crate) unsafe extern "C" fn restricted_pointer(
    buf: *mut c_char,
    end: *mut c_char,
    ptr: *const c_void,
    mut spec: PrintfSpec,
) -> *mut c_char {
    // SAFETY: read-only scalar policy access and per-CPU context reads are
    // upstream's exact active-config composition.
    unsafe {
        match kptr_restrict_value() {
            0 => return default_pointer(buf, end, ptr, spec),
            1 => {
                if crate::in_hardirq() || crate::in_serving_softirq() || crate::in_nmi() {
                    if spec.field_width == -1 {
                        spec.field_width = 2 * core::mem::size_of::<*const c_void>() as c_int;
                    }
                    return error_string(buf, end, c"pK-error".as_ptr().cast::<c_char>(), spec);
                }
            }
            _ => {
                // CONFIG_MULTIUSER=n makes the capability/credential rejection
                // impossible; cases 2/default still force a NULL pointer.
                return pointer_string(buf, end, core::ptr::null(), spec);
            }
        }
        pointer_string(buf, end, ptr, spec)
    }
}

/// x86 identity of `__builtin_extract_return_addr` and function descriptors.
#[inline(always)]
fn dereference_symbol_descriptor(ptr: *mut c_void) -> *mut c_void {
    ptr
}

/// Upstream symbolic pointer formatting.
///
/// # Safety
///
/// `ptr` is passed to the kernel symbol externs; output follows the standard
/// virtual-end contract.
#[export_name = "symbol_string"]
pub(crate) unsafe extern "C" fn symbol_string(
    buf: *mut c_char,
    end: *mut c_char,
    mut ptr: *mut c_void,
    spec: PrintfSpec,
    fmt: *const c_char,
) -> *mut c_char {
    let mut sym = [0u8; KSYM_SYMBOL_LEN];
    // SAFETY: one-byte suffix reads remain within the NUL-terminated format
    // string under the printf parser contract.
    unsafe {
        if read_char(fmt.wrapping_add(1)) == b'R' {
            ptr = dereference_symbol_descriptor(ptr);
        }
        let value = ptr as c_ulong;
        let f0 = read_char(fmt);
        let f1 = read_char(fmt.wrapping_add(1));
        if f0 == b'B' && f1 == b'b' {
            bindings::sprint_backtrace_build_id(sym.as_mut_ptr().cast(), value);
        } else if f0 == b'B' {
            bindings::sprint_backtrace(sym.as_mut_ptr().cast(), value);
        } else if f0 == b'S'
            && (f1 == b'b' || (f1 == b'R' && read_char(fmt.wrapping_add(2)) == b'b'))
        {
            bindings::sprint_symbol_build_id(sym.as_mut_ptr().cast(), value);
        } else if f0 != b's' {
            bindings::sprint_symbol(sym.as_mut_ptr().cast(), value);
        } else {
            bindings::sprint_symbol_no_offset(sym.as_mut_ptr().cast(), value);
        }
        string_nocheck(buf, end, sym.as_ptr().cast(), spec)
    }
}

/// Upstream inclusive-range numeric composition.
///
/// # Safety
///
/// Standard upstream virtual-end output contract.
#[export_name = "hex_range"]
pub(crate) unsafe extern "C" fn hex_range(
    buf: *mut c_char,
    end: *mut c_char,
    start_val: u64,
    end_val: u64,
    spec: PrintfSpec,
) -> *mut c_char {
    // SAFETY: forwarded output contract.
    let mut out = unsafe { number(buf, end, start_val, spec) };
    if start_val == end_val {
        return out;
    }
    if ptr_lt(out, end) {
        // SAFETY: output position passed upstream's in-range test.
        unsafe { write_char(out, b'-') };
    }
    out = out.wrapping_add(1);
    // SAFETY: forwarded output contract.
    unsafe { number(out, end, end_val, spec) }
}

/// Upstream `resource_size`.
#[inline(always)]
fn resource_size(res: *const bindings::resource) -> u64 {
    // SAFETY: caller provides a valid resource object after check_pointer.
    unsafe {
        let r = core::ptr::read(res);
        r.end.wrapping_sub(r.start).wrapping_add(1)
    }
}

/// Format a struct resource in raw or decoded form.
///
/// # Safety
///
/// `res` must satisfy upstream's valid-object contract after the standard
/// pointer validation discrimination.
#[export_name = "resource_string"]
pub(crate) unsafe extern "C" fn resource_string(
    buf: *mut c_char,
    end: *mut c_char,
    res: *mut bindings::resource,
    spec: PrintfSpec,
    fmt: *const c_char,
) -> *mut c_char {
    const STR_SPEC: PrintfSpec = PrintfSpec {
        flags: LEFT,
        base: 0,
        precision: 10,
        field_width: -1,
    };
    const RSRC_BUF_SIZE: usize = 2 * core::mem::size_of::<u64>() + 4;
    const DECODED_BUF_SIZE: usize = b"[mem - 64bit pref window disabled]\0".len();
    const RAW_BUF_SIZE: usize = b"[mem - flags 0x]\0".len();
    const A: usize = 2 * RSRC_BUF_SIZE + DECODED_BUF_SIZE;
    const B: usize = 2 * RSRC_BUF_SIZE + 2 * core::mem::size_of::<c_ulong>() + RAW_BUF_SIZE;
    const SYM_SIZE: usize = if A > B { A } else { B };

    let mut sym = [0u8; SYM_SIZE];
    let sym_begin = sym.as_mut_ptr().cast::<c_char>();
    let pend = sym_begin.wrapping_add(SYM_SIZE);
    let mut p = sym_begin;
    let mut out = buf;
    // SAFETY: one-byte format read is within the NUL-terminated suffix.
    let mut decode = unsafe { read_char(fmt) } == b'R';
    let specp: *const PrintfSpec;

    // SAFETY: out is local cursor storage; res itself is only validated here.
    if unsafe { check_pointer(&mut out, end, res.cast_const().cast(), spec) } != 0 {
        return out;
    }

    // SAFETY: scratch object has space for the opening byte.
    unsafe { write_char(p, b'[') };
    p = p.wrapping_add(1);

    // SAFETY: validated upstream resource object.
    let rv = unsafe { core::ptr::read(res) };
    if rv.flags & IORESOURCE_IO != 0 {
        // SAFETY: static literal and scratch output contract.
        unsafe { p = string_nocheck(p, pend, c"io  ".as_ptr().cast::<c_char>(), STR_SPEC) };
        specp = &raw const resource_string_io_spec;
    } else if rv.flags & IORESOURCE_MEM != 0 {
        // SAFETY: static literal and scratch output contract.
        unsafe { p = string_nocheck(p, pend, c"mem ".as_ptr().cast::<c_char>(), STR_SPEC) };
        specp = &raw const resource_string_mem_spec;
    } else if rv.flags & IORESOURCE_IRQ != 0 {
        // SAFETY: static literal and scratch output contract.
        unsafe { p = string_nocheck(p, pend, c"irq ".as_ptr().cast::<c_char>(), STR_SPEC) };
        specp = &raw const default_dec_spec;
    } else if rv.flags & IORESOURCE_DMA != 0 {
        // SAFETY: static literal and scratch output contract.
        unsafe { p = string_nocheck(p, pend, c"dma ".as_ptr().cast::<c_char>(), STR_SPEC) };
        specp = &raw const default_dec_spec;
    } else if rv.flags & IORESOURCE_BUS != 0 {
        // SAFETY: static literal and scratch output contract.
        unsafe { p = string_nocheck(p, pend, c"bus ".as_ptr().cast::<c_char>(), STR_SPEC) };
        specp = &raw const resource_string_bus_spec;
    } else {
        // SAFETY: static literal and scratch output contract.
        unsafe { p = string_nocheck(p, pend, c"??? ".as_ptr().cast::<c_char>(), STR_SPEC) };
        specp = &raw const resource_string_mem_spec;
        decode = false;
    }

    if decode && rv.flags & IORESOURCE_UNSET != 0 {
        // SAFETY: static literal/scratch contracts and numeric formatter.
        unsafe {
            p = string_nocheck(p, pend, c"size ".as_ptr().cast::<c_char>(), STR_SPEC);
            // SAFETY: specp always names one of the upstream-equivalent static
            // printf-spec objects selected above; PrintfSpec has packed
            // alignment one, so a single-copy read is correctly aligned.
            p = number(p, pend, resource_size(res), core::ptr::read(specp));
        }
    } else {
        // SAFETY: scratch range formatter contract and the same static specp
        // object invariant as the size path.
        unsafe { p = hex_range(p, pend, rv.start, rv.end, core::ptr::read(specp)) };
    }

    if decode {
        if rv.flags & IORESOURCE_MEM_64 != 0 {
            // SAFETY: static literal and scratch output contract.
            unsafe { p = string_nocheck(p, pend, c" 64bit".as_ptr().cast::<c_char>(), STR_SPEC) };
        }
        if rv.flags & IORESOURCE_PREFETCH != 0 {
            // SAFETY: static literal and scratch output contract.
            unsafe { p = string_nocheck(p, pend, c" pref".as_ptr().cast::<c_char>(), STR_SPEC) };
        }
        if rv.flags & IORESOURCE_WINDOW != 0 {
            // SAFETY: static literal and scratch output contract.
            unsafe { p = string_nocheck(p, pend, c" window".as_ptr().cast::<c_char>(), STR_SPEC) };
        }
        if rv.flags & IORESOURCE_DISABLED != 0 {
            // SAFETY: static literal and scratch output contract.
            unsafe { p = string_nocheck(p, pend, c" disabled".as_ptr().cast::<c_char>(), STR_SPEC) };
        }
    } else {
        // SAFETY: static literal/scratch contracts and numeric formatter.
        unsafe {
            p = string_nocheck(p, pend, c" flags ".as_ptr().cast::<c_char>(), STR_SPEC);
            // SAFETY: default_flag_spec is the static upstream-equivalent
            // packed printf-spec object.
            p = number(p, pend, rv.flags as u64, core::ptr::read(&raw const default_flag_spec));
        }
    }

    // SAFETY: upstream scratch buffer sizing covers the fixed text/range plus
    // closing bytes generated above.
    unsafe {
        write_char(p, b']');
        p = p.wrapping_add(1);
        write_char(p, 0);
        string_nocheck(out, end, sym_begin, spec)
    }
}

/// Format a struct range.
///
/// # Safety
///
/// `range` must satisfy upstream's valid-object contract after validation.
#[export_name = "range_string"]
pub(crate) unsafe extern "C" fn range_string(
    buf: *mut c_char,
    end: *mut c_char,
    range: *mut bindings::range,
    spec: PrintfSpec,
    _fmt: *const c_char,
) -> *mut c_char {
    const SYM_SIZE: usize = b"[range 0x0123456789abcdef-0x0123456789abcdef]\0".len();
    let mut sym = [0u8; SYM_SIZE];
    let sym_begin = sym.as_mut_ptr().cast::<c_char>();
    let pend = sym_begin.wrapping_add(SYM_SIZE);
    let mut p = sym_begin;
    let mut out = buf;

    // SAFETY: out is local cursor storage; range itself is validated only.
    if unsafe { check_pointer(&mut out, end, range.cast_const().cast(), spec) } != 0 {
        return out;
    }

    // SAFETY: validated range object, fixed literals, and bounded scratch end
    // satisfy upstream formatting contracts.
    unsafe {
        let r = core::ptr::read(range);
        p = string_nocheck(p, pend, c"[range ".as_ptr().cast::<c_char>(), DEFAULT_STR_SPEC);
        p = hex_range(p, pend, r.start, r.end, crate::vsprintf_core::special_hex_spec(8));
        write_char(p, b']');
        p = p.wrapping_add(1);
        write_char(p, 0);
        string_nocheck(out, end, sym_begin, spec)
    }
}

/// Format a byte buffer as hexadecimal with the selected separator.
///
/// # Safety
///
/// `addr` must be readable for the selected length after validation.
#[export_name = "hex_string"]
pub(crate) unsafe extern "C" fn hex_string(
    buf: *mut c_char,
    end: *mut c_char,
    addr: *mut u8,
    spec: PrintfSpec,
    fmt: *const c_char,
) -> *mut c_char {
    let mut len: c_int = 1;
    let separator = match unsafe { read_char(fmt.wrapping_add(1)) } {
        b'C' => b':',
        b'D' => b'-',
        b'N' => 0,
        _ => b' ',
    };

    if spec.field_width == 0 {
        return buf;
    }
    let mut out = buf;
    // SAFETY: out is cursor storage and addr itself is only validated here.
    if unsafe { check_pointer(&mut out, end, addr.cast_const().cast(), spec) } != 0 {
        return out;
    }
    if spec.field_width > 0 {
        len = spec.field_width.min(64);
    }

    let mut i = 0 as c_int;
    while i < len {
        // SAFETY: caller supplies len readable bytes at addr; output positions
        // are guarded with upstream's virtual-end test.
        unsafe {
            let byte = core::ptr::read(addr.wrapping_add(i as usize));
            if ptr_lt(out, end) {
                write_char(out, hex_asc_hi(byte));
            }
            out = out.wrapping_add(1);
            if ptr_lt(out, end) {
                write_char(out, hex_asc_lo(byte));
            }
            out = out.wrapping_add(1);
            if separator != 0 && i != len - 1 {
                if ptr_lt(out, end) {
                    write_char(out, separator);
                }
                out = out.wrapping_add(1);
            }
        }
        i = i.wrapping_add(1);
    }
    out
}

/// Upstream bitmap hex formatter.
///
/// # Safety
///
/// `bitmap` must cover the bit count selected by field width.
#[export_name = "bitmap_string"]
pub(crate) unsafe extern "C" fn bitmap_string(
    buf: *mut c_char,
    end: *mut c_char,
    bitmap: *const c_ulong,
    spec_in: PrintfSpec,
    _fmt: *const c_char,
) -> *mut c_char {
    const CHUNKSZ: c_int = 32;
    let nr_bits = spec_in.field_width.max(0);
    let mut first = true;
    let mut out = buf;

    // SAFETY: out is cursor storage and bitmap itself is validated only.
    if unsafe { check_pointer(&mut out, end, bitmap.cast(), spec_in) } != 0 {
        return out;
    }

    let mut spec = PrintfSpec {
        flags: SMALL | ZEROPAD,
        base: 16,
        precision: 0,
        field_width: 0,
    };
    let mut chunksz = nr_bits & (CHUNKSZ - 1);
    if chunksz == 0 {
        chunksz = CHUNKSZ;
    }
    let mut i = (nr_bits.wrapping_add(CHUNKSZ - 1) & !(CHUNKSZ - 1)).wrapping_sub(CHUNKSZ);
    while i >= 0 {
        let chunkmask = (1usize << chunksz).wrapping_sub(1);
        let word = (i / 64) as usize;
        let bit = (i % 64) as u32;
        // SAFETY: caller supplies enough upstream bitmap words for nr_bits.
        let val = unsafe {
            ((core::ptr::read(bitmap.wrapping_add(word)) >> bit) & chunkmask) as u32
        };

        if !first {
            if ptr_lt(out, end) {
                // SAFETY: output position passed upstream's in-range test.
                unsafe { write_char(out, b',') };
            }
            out = out.wrapping_add(1);
        }
        first = false;

        spec.field_width = chunksz.wrapping_add(3) / 4;
        // SAFETY: forwarded output contract.
        out = unsafe { number(out, end, val as u64, spec) };
        chunksz = CHUNKSZ;
        i = i.wrapping_sub(CHUNKSZ);
    }
    out
}

/// Upstream bitmap range-list formatter.
///
/// # Safety
///
/// `bitmap` must cover the bit count selected by field width.
#[export_name = "bitmap_list_string"]
pub(crate) unsafe extern "C" fn bitmap_list_string(
    buf: *mut c_char,
    end: *mut c_char,
    bitmap: *const c_ulong,
    spec: PrintfSpec,
    _fmt: *const c_char,
) -> *mut c_char {
    let nr_bits = spec.field_width.max(0) as c_ulong;
    let mut first = true;
    let mut out = buf;

    // SAFETY: out is cursor storage and bitmap itself is validated only.
    if unsafe { check_pointer(&mut out, end, bitmap.cast(), spec) } != 0 {
        return out;
    }

    let mut rbot = 0 as c_ulong;
    loop {
        // SAFETY: caller supplies bitmap storage covering nr_bits; these are
        // upstream's exact bit-finder externs for nonconstant sizes.
        unsafe {
            rbot = bindings::_find_next_bit(bitmap, nr_bits, rbot);
            let rtop = bindings::_find_next_zero_bit(bitmap, nr_bits, rbot.wrapping_add(1));
            if rbot >= nr_bits {
                break;
            }

            if !first {
                if ptr_lt(out, end) {
                    write_char(out, b',');
                }
                out = out.wrapping_add(1);
            }
            first = false;

            out = number(out, end, rbot as u64, DEFAULT_DEC_SPEC);
            if rtop == rbot.wrapping_add(1) {
                rbot = rtop.wrapping_add(1);
                continue;
            }
            if ptr_lt(out, end) {
                write_char(out, b'-');
            }
            out = out.wrapping_add(1);
            out = number(out, end, rtop.wrapping_sub(1) as u64, DEFAULT_DEC_SPEC);
            rbot = rtop.wrapping_add(1);
        }
    }
    out
}

/// Upstream MAC/FDDI/Bluetooth address formatting.
///
/// # Safety
///
/// `addr` must be readable for six bytes after validation.
#[export_name = "mac_address_string"]
pub(crate) unsafe extern "C" fn mac_address_string(
    buf: *mut c_char,
    end: *mut c_char,
    addr: *mut u8,
    spec: PrintfSpec,
    fmt: *const c_char,
) -> *mut c_char {
    let mut mac_addr = [0u8; b"xx:xx:xx:xx:xx:xx\0".len()];
    let mut p = mac_addr.as_mut_ptr().cast::<c_char>();
    let mut separator = b':';
    let mut reversed = false;
    let mut uc = false;
    let mut out = buf;

    // SAFETY: out is cursor storage and addr itself is validated only.
    if unsafe { check_pointer(&mut out, end, addr.cast_const().cast(), spec) } != 0 {
        return out;
    }

    // SAFETY: short suffix reads remain inside the NUL-terminated format.
    unsafe {
        match read_char(fmt.wrapping_add(1)) {
            b'F' => {
                uc = read_char(fmt.wrapping_add(2)) == b'U';
                separator = b'-';
            }
            b'R' => {
                uc = read_char(fmt.wrapping_add(2)) == b'U';
                reversed = true;
            }
            b'U' => uc = true,
            _ => {}
        }

        for i in 0..6usize {
            let byte = core::ptr::read(addr.wrapping_add(if reversed { 5 - i } else { i }));
            if uc {
                p = hex_byte_pack_upper(p, byte);
            } else {
                p = hex_byte_pack(p, byte);
            }
            if read_char(fmt) == b'M' && i != 5 {
                write_char(p, separator);
                p = p.wrapping_add(1);
            }
        }
        write_char(p, 0);
        string_nocheck(out, end, mac_addr.as_ptr().cast(), spec)
    }
}

/// Write one IPv4 dotted quad into an unbounded upstream scratch object.
///
/// # Safety
///
/// `p` must have space for the full IPv4 representation and `addr` for four
/// bytes.  This is upstream's internal scratch formatter, not end-limited.
#[export_name = "ip4_string"]
pub(crate) unsafe extern "C" fn ip4_string(
    mut p: *mut c_char,
    addr: *const u8,
    fmt: *const c_char,
) -> *mut c_char {
    #[repr(C, align(2))]
    struct Tmp([u8; 4]);
    let leading_zeros = unsafe { read_char(fmt) } == b'i';
    let (mut index, step): (isize, isize) = match unsafe { read_char(fmt.wrapping_add(2)) } {
        b'h' => (3, -1),
        b'l' => (3, -1),
        _ => (0, 1),
    };

    for i in 0..4 {
        let mut temp = Tmp([0; 4]);
        // SAFETY: index always remains 0..3 by the upstream stepping logic;
        // addr has four readable bytes and temp is aligned decimal scratch.
        unsafe {
            let byte = core::ptr::read(addr.wrapping_add(index as usize));
            let dend = put_dec_trunc8(temp.0.as_mut_ptr().cast(), byte as c_uint);
            let mut digits = crate::ptr_distance(dend, temp.0.as_ptr().cast()) as c_int;
            if leading_zeros {
                if digits < 3 {
                    write_char(p, b'0');
                    p = p.wrapping_add(1);
                }
                if digits < 2 {
                    write_char(p, b'0');
                    p = p.wrapping_add(1);
                }
            }
            loop {
                digits = digits.wrapping_sub(1);
                if digits < 0 {
                    break;
                }
                let digit = read_char(temp.0.as_ptr().cast::<c_char>().wrapping_add(digits as usize));
                write_char(p, digit);
                p = p.wrapping_add(1);
            }
            if i < 3 {
                write_char(p, b'.');
                p = p.wrapping_add(1);
            }
        }
        index = index.wrapping_add(step);
    }
    // SAFETY: caller provides scratch space for the terminator.
    unsafe { write_char(p, 0) };
    p
}

/// Whether the copied IPv6 bytes are an IPv4-mapped address.
fn ipv6_addr_v4mapped_bytes(a: &[u8; 16]) -> bool {
    a[..10].iter().all(|v| *v == 0) && a[10] == 0xff && a[11] == 0xff
}

/// Whether the copied IPv6 bytes are an ISATAP address.
fn ipv6_addr_is_isatap_bytes(a: &[u8; 16]) -> bool {
    (a[8] == 0x00 || a[8] == 0x02) && a[9] == 0x00 && a[10] == 0x5e && a[11] == 0xfe
}

/// Compressed RFC5952 IPv6 scratch formatting.
///
/// # Safety
///
/// `p` must have scratch space for the complete representation and `addr` for
/// sixteen bytes.
#[export_name = "ip6_compressed_string"]
pub(crate) unsafe extern "C" fn ip6_compressed_string(mut p: *mut c_char, addr: *const c_char) -> *mut c_char {
    let mut in6 = [0u8; 16];
    let mut zerolength = [0u8; 8];
    let mut longest: c_int = 1;
    let mut colonpos: c_int = -1;
    let mut needcolon = false;

    // SAFETY: caller supplies 16 readable address bytes and the destination is
    // a 16-byte local object.
    unsafe {
        bindings::memcpy(
            in6.as_mut_ptr().cast::<c_void>(),
            addr.cast::<c_void>(),
            16,
        );
    }
    let use_ipv4 = ipv6_addr_v4mapped_bytes(&in6) || ipv6_addr_is_isatap_bytes(&in6);
    let range = if use_ipv4 { 6usize } else { 8usize };

    // SAFETY: `range` is at most 8, so `j` indexes the 16 input bytes and `i`
    // indexes the eight zero-run counters exactly as upstream.  The arithmetic
    // cannot leave these fixed local arrays on any control path.
    unsafe {
        for i in 0..range {
            for j in i..range {
                let idx = 2usize.wrapping_mul(j);
                if core::ptr::read(in6.as_ptr().add(idx)) != 0
                    || core::ptr::read(in6.as_ptr().add(idx.wrapping_add(1))) != 0
                {
                    break;
                }
                core::ptr::write(
                    zerolength.as_mut_ptr().add(i),
                    core::ptr::read(zerolength.as_ptr().add(i)).wrapping_add(1),
                );
            }
        }
        for i in 0..range {
            if core::ptr::read(zerolength.as_ptr().add(i)) as c_int > longest {
                longest = core::ptr::read(zerolength.as_ptr().add(i)) as c_int;
                colonpos = i as c_int;
            }
        }
    }
    if longest == 1 {
        colonpos = -1;
    }

    let mut i = 0usize;
    while i < range {
        if i as c_int == colonpos {
            if needcolon || i == 0 {
                // SAFETY: scratch output contract.
                unsafe { write_char(p, b':') };
                p = p.wrapping_add(1);
            }
            // SAFETY: scratch output contract.
            unsafe { write_char(p, b':') };
            p = p.wrapping_add(1);
            needcolon = false;
            i = i.wrapping_add(longest as usize);
            continue;
        }
        if needcolon {
            // SAFETY: scratch output contract.
            unsafe { write_char(p, b':') };
            p = p.wrapping_add(1);
        }
        let idx = 2 * i;
        let word = u16::from_be_bytes([in6[idx], in6[idx + 1]]);
        let hi = (word >> 8) as u8;
        let lo = (word & 0xff) as u8;
        // SAFETY: scratch output contract; nibble indexes are table bounded.
        unsafe {
            if hi != 0 {
                if hi > 0x0f {
                    p = hex_byte_pack(p, hi);
                } else {
                    write_char(p, hex_asc_lo(hi));
                    p = p.wrapping_add(1);
                }
                p = hex_byte_pack(p, lo);
            } else if lo > 0x0f {
                p = hex_byte_pack(p, lo);
            } else {
                write_char(p, hex_asc_lo(lo));
                p = p.wrapping_add(1);
            }
        }
        needcolon = true;
        i = i.wrapping_add(1);
    }

    if use_ipv4 {
        if needcolon {
            // SAFETY: scratch output contract.
            unsafe { write_char(p, b':') };
            p = p.wrapping_add(1);
        }
        // SAFETY: final four input bytes and scratch output contract.
        p = unsafe { ip4_string(p, in6.as_ptr().wrapping_add(12), c"I4".as_ptr().cast::<c_char>()) };
    }
    // SAFETY: scratch output contract.
    unsafe { write_char(p, 0) };
    p
}

/// Uncompressed IPv6 scratch formatting.
///
/// # Safety
///
/// `p` must have scratch space for the complete representation and `addr` for
/// sixteen bytes.
#[export_name = "ip6_string"]
pub(crate) unsafe extern "C" fn ip6_string(
    mut p: *mut c_char,
    mut addr: *const c_char,
    fmt: *const c_char,
) -> *mut c_char {
    for i in 0..8 {
        // SAFETY: caller supplies sixteen input bytes and scratch output space.
        unsafe {
            let b0 = read_char(addr);
            addr = addr.wrapping_add(1);
            let b1 = read_char(addr);
            addr = addr.wrapping_add(1);
            p = hex_byte_pack(p, b0);
            p = hex_byte_pack(p, b1);
            if read_char(fmt) == b'I' && i != 7 {
                write_char(p, b':');
                p = p.wrapping_add(1);
            }
        }
    }
    // SAFETY: scratch output contract.
    unsafe { write_char(p, 0) };
    p
}

/// End-limited IPv6 output wrapper.
///
/// # Safety
///
/// `addr` must be readable for sixteen bytes after validation.
#[export_name = "ip6_addr_string"]
pub(crate) unsafe extern "C" fn ip6_addr_string(
    buf: *mut c_char,
    end: *mut c_char,
    addr: *const u8,
    spec: PrintfSpec,
    fmt: *const c_char,
) -> *mut c_char {
    let mut ip6_addr = [0u8; b"xxxx:xxxx:xxxx:xxxx:xxxx:xxxx:255.255.255.255\0".len()];
    // SAFETY: suffix reads are inside the NUL-terminated format; the scratch
    // object is sized exactly as upstream.
    unsafe {
        if read_char(fmt) == b'I' && read_char(fmt.wrapping_add(2)) == b'c' {
            ip6_compressed_string(ip6_addr.as_mut_ptr().cast(), addr.cast());
        } else {
            ip6_string(ip6_addr.as_mut_ptr().cast(), addr.cast(), fmt);
        }
        string_nocheck(buf, end, ip6_addr.as_ptr().cast(), spec)
    }
}

/// End-limited IPv4 output wrapper.
///
/// # Safety
///
/// `addr` must be readable for four bytes after validation.
#[export_name = "ip4_addr_string"]
pub(crate) unsafe extern "C" fn ip4_addr_string(
    buf: *mut c_char,
    end: *mut c_char,
    addr: *const u8,
    spec: PrintfSpec,
    fmt: *const c_char,
) -> *mut c_char {
    let mut ip4_addr = [0u8; b"255.255.255.255\0".len()];
    // SAFETY: validated input/scratch contracts.
    unsafe {
        ip4_string(ip4_addr.as_mut_ptr().cast(), addr, fmt);
        string_nocheck(buf, end, ip4_addr.as_ptr().cast(), spec)
    }
}

/// Socket IPv6 formatting with optional port/flowinfo/scope fields.
///
/// # Safety
///
/// `sa` must reference a valid sockaddr_in6 after validation.
#[export_name = "ip6_addr_string_sa"]
pub(crate) unsafe extern "C" fn ip6_addr_string_sa(
    buf: *mut c_char,
    end: *mut c_char,
    sa: *const bindings::sockaddr_in6,
    spec: PrintfSpec,
    fmt: *const c_char,
) -> *mut c_char {
    let mut have_p = false;
    let mut have_s = false;
    let mut have_f = false;
    let mut have_c = false;
    let mut ip6_addr = [0u8; b"[xxxx:xxxx:xxxx:xxxx:xxxx:xxxx:255.255.255.255]:12345/123456789%1234567890\0".len()];
    let base = ip6_addr.as_mut_ptr().cast::<c_char>();
    let pend = base.wrapping_add(ip6_addr.len());
    let mut p = base;
    let addr = unsafe { core::ptr::addr_of!((*sa).sin6_addr).cast::<u8>() };
    let mut fmt6 = [0u8; 2];
    let mut off = 0usize;

    // SAFETY: initial suffix and valid format terminator are guaranteed by the
    // parser contract; sockaddr fields are read only after pointer validation.
    unsafe {
        fmt6[0] = read_char(fmt);
        fmt6[1] = b'6';
        let mut f = fmt.wrapping_add(1);
        loop {
            f = f.wrapping_add(1);
            let c = read_char(f);
            if !isalpha(c) {
                break;
            }
            match c {
                b'p' => have_p = true,
                b'f' => have_f = true,
                b's' => have_s = true,
                b'c' => have_c = true,
                _ => {}
            }
        }

        if have_p || have_s || have_f {
            write_char(p, b'[');
            off = 1;
        }

        if fmt6[0] == b'I' && have_c {
            p = ip6_compressed_string(base.wrapping_add(off), addr.cast());
        } else {
            p = ip6_string(base.wrapping_add(off), addr.cast(), fmt6.as_ptr().cast());
        }

        if have_p || have_s || have_f {
            write_char(p, b']');
            p = p.wrapping_add(1);
        }
        let sav = core::ptr::read(sa);
        if have_p {
            write_char(p, b':');
            p = p.wrapping_add(1);
            p = number(p, pend, u16::from_be(sav.sin6_port) as u64, spec);
        }
        if have_f {
            write_char(p, b'/');
            p = p.wrapping_add(1);
            p = number(
                p,
                pend,
                u32::from_be(sav.sin6_flowinfo & 0xffff_ff0f) as u64,
                spec,
            );
        }
        if have_s {
            write_char(p, b'%');
            p = p.wrapping_add(1);
            p = number(p, pend, sav.sin6_scope_id as u64, spec);
        }
        write_char(p, 0);
        string_nocheck(buf, end, base, spec)
    }
}

/// Socket IPv4 formatting with optional port.
///
/// # Safety
///
/// `sa` must reference a valid sockaddr_in after validation.
#[export_name = "ip4_addr_string_sa"]
pub(crate) unsafe extern "C" fn ip4_addr_string_sa(
    buf: *mut c_char,
    end: *mut c_char,
    sa: *const bindings::sockaddr_in,
    spec: PrintfSpec,
    fmt: *const c_char,
) -> *mut c_char {
    let mut have_p = false;
    let mut ip4_addr = [0u8; b"255.255.255.255:12345\0".len()];
    let base = ip4_addr.as_mut_ptr().cast::<c_char>();
    let pend = base.wrapping_add(ip4_addr.len());
    let addr = unsafe { core::ptr::addr_of!((*sa).sin_addr).cast::<u8>() };
    let mut fmt4 = [0u8; 3];

    // SAFETY: valid format terminator and validated object contracts.
    unsafe {
        fmt4[0] = read_char(fmt);
        fmt4[1] = b'4';
        let mut f = fmt.wrapping_add(1);
        loop {
            f = f.wrapping_add(1);
            let c = read_char(f);
            if !isalpha(c) {
                break;
            }
            match c {
                b'p' => have_p = true,
                b'h' | b'l' | b'n' | b'b' => fmt4[2] = c,
                _ => {}
            }
        }
        let mut p = ip4_string(base, addr, fmt4.as_ptr().cast());
        if have_p {
            write_char(p, b':');
            p = p.wrapping_add(1);
            p = number(p, pend, u16::from_be(core::ptr::read(core::ptr::addr_of!((*sa).sin_port))) as u64, spec);
        }
        write_char(p, 0);
        string_nocheck(buf, end, base, spec)
    }
}

/// Dispatch IPv4/IPv6/socket formatting.
///
/// # Safety
///
/// `ptr` must satisfy the object contract implied by the selected suffix.
#[export_name = "ip_addr_string"]
pub(crate) unsafe extern "C" fn ip_addr_string(
    buf: *mut c_char,
    end: *mut c_char,
    ptr: *const c_void,
    spec: PrintfSpec,
    fmt: *const c_char,
) -> *mut c_char {
    let mut out = buf;
    // SAFETY: out is local cursor storage; ptr itself is only validated here.
    if unsafe { check_pointer(&mut out, end, ptr, spec) } != 0 {
        return out;
    }

    // SAFETY: suffix reads are within the NUL-terminated format; validated
    // object contracts are forwarded by the user of each conversion.
    unsafe {
        match read_char(fmt.wrapping_add(1)) {
            b'6' => ip6_addr_string(out, end, ptr.cast(), spec, fmt),
            b'4' => ip4_addr_string(out, end, ptr.cast(), spec, fmt),
            b'S' => {
                let family = core::ptr::read(ptr.cast::<u16>());
                match family {
                    x if x == AF_INET => ip4_addr_string_sa(out, end, ptr.cast(), spec, fmt),
                    x if x == AF_INET6 => ip6_addr_string_sa(out, end, ptr.cast(), spec, fmt),
                    _ => error_string(out, end, c"(einval)".as_ptr().cast::<c_char>(), spec),
                }
            }
            _ => {
                let msg = if read_char(fmt) == b'i' {
                    c"(%pi?)".as_ptr().cast::<c_char>()
                } else {
                    c"(%pI?)".as_ptr().cast::<c_char>()
                };
                error_string(out, end, msg, spec)
            }
        }
    }
}

/// Escaped-buffer `%pE` formatting.
///
/// # Safety
///
/// `addr` must be readable for the selected byte length after validation.
#[export_name = "escaped_string"]
pub(crate) unsafe extern "C" fn escaped_string(
    buf: *mut c_char,
    end: *mut c_char,
    addr: *mut u8,
    spec: PrintfSpec,
    fmt: *const c_char,
) -> *mut c_char {
    let mut found = true;
    let mut count = 1usize;
    let mut flags: c_uint = 0;

    if spec.field_width == 0 {
        return buf;
    }
    let mut out = buf;
    // SAFETY: out is local cursor storage; addr itself is only validated here.
    if unsafe { check_pointer(&mut out, end, addr.cast_const().cast(), spec) } != 0 {
        return out;
    }

    // SAFETY: suffix reads are within the NUL-terminated format.
    unsafe {
        while found {
            let c = read_char(fmt.wrapping_add(count));
            count = count.wrapping_add(1);
            match c {
                b'a' => flags |= ESCAPE_ANY,
                b'c' => flags |= ESCAPE_SPECIAL,
                b'h' => flags |= ESCAPE_HEX,
                b'n' => flags |= ESCAPE_NULL,
                b'o' => flags |= ESCAPE_OCTAL,
                b'p' => flags |= ESCAPE_NP,
                b's' => flags |= ESCAPE_SPACE,
                _ => found = false,
            }
        }
    }
    if flags == 0 {
        flags = ESCAPE_ANY_NP;
    }
    let len = if spec.field_width < 0 { 1 } else { spec.field_width as usize };
    let avail = if ptr_lt(out, end) {
        crate::ptr_distance(end, out) as usize
    } else {
        0
    };
    // SAFETY: validated input length and output size are passed exactly as
    // upstream; string_escape_mem observes its own truncation contract.
    let written = unsafe {
        bindings::string_escape_mem(addr.cast(), len, out, avail, flags, core::ptr::null())
    };
    out.wrapping_add(written as usize)
}

/// Recursive `%pV` formatting.
///
/// # Safety
///
/// `va_fmt` must reference a valid upstream va_format object; its pointed-to
/// va_list must match the pointed-to format string.
pub(crate) unsafe extern "C" fn va_format(
    buf: *mut c_char,
    end: *mut c_char,
    va_fmt: *mut bindings::va_format,
    spec: PrintfSpec,
) -> *mut c_char {
    let mut out = buf;
    // SAFETY: out is local cursor storage; va_fmt itself is only validated here.
    if unsafe { check_pointer(&mut out, end, va_fmt.cast_const().cast(), spec) } != 0 {
        return out;
    }

    // SAFETY: the upstream object is valid by caller contract.  Rust's VaList
    // is layout/ABI compatible with the x86-64 single-element-array C va_list;
    // viewing the object address as VaList and cloning performs exactly the
    // memcpy composition of va_copy, while drop performs upstream va_end.
    unsafe {
        let v = core::ptr::read(va_fmt);
        let original = &*(v.va as *const VaList<'_>);
        let copied = original.clone();
        let avail = if ptr_lt(end, out) {
            0
        } else {
            crate::ptr_distance(end, out) as usize
        };
        let written = crate::vsprintf_core::vsnprintf(out, avail, v.fmt, copied);
        out.wrapping_add(written as usize)
    }
}

/// UUID/GUID formatting through the exported permutation tables.
///
/// # Safety
///
/// `addr` must be readable for sixteen bytes after validation.
#[export_name = "uuid_string"]
pub(crate) unsafe extern "C" fn uuid_string(
    buf: *mut c_char,
    end: *mut c_char,
    addr: *mut u8,
    spec: PrintfSpec,
    fmt: *const c_char,
) -> *mut c_char {
    let mut uuid = [0u8; 37];
    let mut p = uuid.as_mut_ptr().cast::<c_char>();
    let mut use_upper = false;
    let mut use_guid = false;
    let mut out = buf;

    // SAFETY: out is cursor storage; addr itself is validated only.
    if unsafe { check_pointer(&mut out, end, addr.cast_const().cast(), spec) } != 0 {
        return out;
    }

    // SAFETY: one-byte suffix read is inside the format string.
    unsafe {
        match read_char(fmt.wrapping_add(1)) {
            b'L' => {
                use_upper = true;
                use_guid = true;
            }
            b'l' => use_guid = true,
            b'B' => use_upper = true,
            _ => {}
        }
        for i in 0..16usize {
            let table = if use_guid {
                bindings::guid_index.as_ptr()
            } else {
                bindings::uuid_index.as_ptr()
            };
            let idx = core::ptr::read(table.wrapping_add(i)) as usize;
            let byte = core::ptr::read(addr.wrapping_add(idx));
            if use_upper {
                p = hex_byte_pack_upper(p, byte);
            } else {
                p = hex_byte_pack(p, byte);
            }
            if matches!(i, 3 | 5 | 7 | 9) {
                write_char(p, b'-');
                p = p.wrapping_add(1);
            }
        }
        write_char(p, 0);
        string_nocheck(out, end, uuid.as_ptr().cast(), spec)
    }
}

/// Netdev feature bitmap formatting.
///
/// # Safety
///
/// `addr` must reference a valid netdev_features_t object after validation.
#[export_name = "netdev_bits"]
pub(crate) unsafe extern "C" fn netdev_bits(
    buf: *mut c_char,
    end: *mut c_char,
    addr: *const c_void,
    spec: PrintfSpec,
    fmt: *const c_char,
) -> *mut c_char {
    let mut out = buf;
    // SAFETY: out is cursor storage; addr itself is validated only.
    if unsafe { check_pointer(&mut out, end, addr, spec) } != 0 {
        return out;
    }
    // SAFETY: suffix is in the format string and validated object contract is
    // the caller's upstream contract.
    unsafe {
        if read_char(fmt.wrapping_add(1)) != b'F' {
            return error_string(out, end, c"(%pN?)".as_ptr().cast::<c_char>(), spec);
        }
        let num = core::ptr::read(addr.cast::<u64>());
        special_hex_number(out, end, num, core::mem::size_of::<u64>() as c_int)
    }
}

/// Byte-swap helper corresponding to upstream `swab32`.
#[inline(always)]
fn swab32(x: u32) -> u32 {
    x.swap_bytes()
}

/// FourCC formatting.
///
/// # Safety
///
/// `fourcc` must reference four readable bytes after validation.
#[export_name = "fourcc_string"]
pub(crate) unsafe extern "C" fn fourcc_string(
    buf: *mut c_char,
    end: *mut c_char,
    fourcc: *const u32,
    spec: PrintfSpec,
    fmt: *const c_char,
) -> *mut c_char {
    let mut output = [0u8; b"0123 little-endian (0x01234567)\0".len()];
    let mut p = output.as_mut_ptr().cast::<c_char>();
    let mut pixel_fmt = false;
    let mut orig: u32;

    // SAFETY: suffix reads remain within the NUL-terminated format.
    unsafe {
        if read_char(fmt.wrapping_add(1)) != b'c' {
            return error_string(buf, end, c"(%p4?)".as_ptr().cast::<c_char>(), spec);
        }
    }
    let mut out = buf;
    // SAFETY: out is cursor storage; fourcc itself is validated only.
    if unsafe { check_pointer(&mut out, end, fourcc.cast(), spec) } != 0 {
        return out;
    }

    // SAFETY: validated input is readable for one u32; output scratch sizing is
    // upstream's fixed maximum.
    unsafe {
        orig = core::ptr::read_unaligned(fourcc);
        match read_char(fmt.wrapping_add(2)) {
            b'h' => {
                if read_char(fmt.wrapping_add(3)) == b'R' {
                    orig = swab32(orig);
                }
            }
            b'l' => orig = orig.to_le(),
            b'b' => orig = orig.to_be(),
            b'c' => pixel_fmt = true,
            _ => return error_string(out, end, c"(%p4?)".as_ptr().cast::<c_char>(), spec),
        }

        let val = if pixel_fmt { swab32(orig & !(1u32 << 31)) } else { orig };
        for i in 0..4u32 {
            let c = (val >> ((3 - i) * 8)) as u8;
            let printable = isascii(c) && isprint(c);
            write_char(p, if printable { c } else { b'.' });
            p = p.wrapping_add(1);
        }
        if pixel_fmt {
            write_char(p, b' ');
            p = p.wrapping_add(1);
            let lit = if orig & (1u32 << 31) != 0 {
                c"big-endian".as_ptr().cast::<c_char>()
            } else {
                c"little-endian".as_ptr().cast::<c_char>()
            };
            bindings::strcpy(p, lit);
            p = p.wrapping_add(bindings::strlen(p));
        }
        write_char(p, b' ');
        p = p.wrapping_add(1);
        write_char(p, b'(');
        p = p.wrapping_add(1);
        let scratch_end = output.as_mut_ptr().cast::<c_char>().wrapping_add(output.len() - 2);
        p = special_hex_number(p, scratch_end, orig as u64, 4);
        write_char(p, b')');
        p = p.wrapping_add(1);
        write_char(p, 0);
        string(out, end, output.as_ptr().cast(), spec)
    }
}

/// phys_addr_t/dma_addr_t value formatting.
///
/// # Safety
///
/// `addr` must reference a valid u64 object after validation.
#[export_name = "address_val"]
pub(crate) unsafe extern "C" fn address_val(
    buf: *mut c_char,
    end: *mut c_char,
    addr: *const c_void,
    spec: PrintfSpec,
    fmt: *const c_char,
) -> *mut c_char {
    let mut out = buf;
    // SAFETY: out is cursor storage; addr itself is validated only.
    if unsafe { check_pointer(&mut out, end, addr, spec) } != 0 {
        return out;
    }
    // SAFETY: validated upstream u64 object read and in-format suffix read.
    unsafe {
        let num = core::ptr::read(addr.cast::<u64>());
        let _kind = read_char(fmt.wrapping_add(1));
        special_hex_number(out, end, num, core::mem::size_of::<u64>() as c_int)
    }
}

/// Upstream RTC date component.
///
/// # Safety
///
/// `tm` must reference a valid rtc_time object; output contract is standard.
#[export_name = "date_str"]
pub(crate) unsafe extern "C" fn date_str(
    buf: *mut c_char,
    end: *mut c_char,
    tm: *const bindings::rtc_time,
    r: bool,
) -> *mut c_char {
    // SAFETY: valid upstream object contract.
    let tmv = unsafe { core::ptr::read(tm) };
    let year = tmv.tm_year.wrapping_add(if r { 0 } else { 1900 });
    let mon = tmv.tm_mon.wrapping_add(if r { 0 } else { 1 });
    // SAFETY: forwarded output contract.
    unsafe {
        let mut out = number(buf, end, year as i64 as u64, DEFAULT_DEC04_SPEC);
        if ptr_lt(out, end) {
            write_char(out, b'-');
        }
        out = out.wrapping_add(1);
        out = number(out, end, mon as i64 as u64, DEFAULT_DEC02_SPEC);
        if ptr_lt(out, end) {
            write_char(out, b'-');
        }
        out = out.wrapping_add(1);
        number(out, end, tmv.tm_mday as i64 as u64, DEFAULT_DEC02_SPEC)
    }
}

/// Upstream RTC time component.
///
/// # Safety
///
/// `tm` must reference a valid rtc_time object; output contract is standard.
#[export_name = "time_str"]
pub(crate) unsafe extern "C" fn time_str(
    buf: *mut c_char,
    end: *mut c_char,
    tm: *const bindings::rtc_time,
    _r: bool,
) -> *mut c_char {
    // SAFETY: valid upstream object contract.
    let tmv = unsafe { core::ptr::read(tm) };
    // SAFETY: forwarded output contract.
    unsafe {
        let mut out = number(buf, end, tmv.tm_hour as i64 as u64, DEFAULT_DEC02_SPEC);
        if ptr_lt(out, end) {
            write_char(out, b':');
        }
        out = out.wrapping_add(1);
        out = number(out, end, tmv.tm_min as i64 as u64, DEFAULT_DEC02_SPEC);
        if ptr_lt(out, end) {
            write_char(out, b':');
        }
        out = out.wrapping_add(1);
        number(out, end, tmv.tm_sec as i64 as u64, DEFAULT_DEC02_SPEC)
    }
}

/// Upstream `%ptR` date/time flag parser and composition.
///
/// # Safety
///
/// `tm` must reference a valid rtc_time object; output contract is standard.
#[export_name = "rtc_str"]
pub(crate) unsafe extern "C" fn rtc_str(
    buf: *mut c_char,
    end: *mut c_char,
    tm: *const bindings::rtc_time,
    _spec: PrintfSpec,
    fmt: *const c_char,
) -> *mut c_char {
    let mut have_t = true;
    let mut have_d = true;
    let mut raw = false;
    let mut iso8601_separator = true;
    let mut found = true;
    let mut count = 2usize;

    // SAFETY: suffix reads stay inside the NUL-terminated format.
    unsafe {
        match read_char(fmt.wrapping_add(count)) {
            b'd' => {
                have_t = false;
                count = count.wrapping_add(1);
            }
            b't' => {
                have_d = false;
                count = count.wrapping_add(1);
            }
            _ => {}
        }
        while found {
            let c = read_char(fmt.wrapping_add(count));
            count = count.wrapping_add(1);
            match c {
                b'r' => raw = true,
                b's' => iso8601_separator = false,
                _ => found = false,
            }
        }

        let mut out = buf;
        if have_d {
            out = date_str(out, end, tm, raw);
        }
        if have_d && have_t {
            if ptr_lt(out, end) {
                write_char(out, if iso8601_separator { b'T' } else { b' ' });
            }
            out = out.wrapping_add(1);
        }
        if have_t {
            out = time_str(out, end, tm, raw);
        }
        out
    }
}

/// Convert a time64 value and format it as date/time.
///
/// # Safety
///
/// Output contract is upstream's standard virtual-end contract.
#[export_name = "time64_str"]
pub(crate) unsafe extern "C" fn time64_str(
    buf: *mut c_char,
    end: *mut c_char,
    time: i64,
    spec: PrintfSpec,
    fmt: *const c_char,
) -> *mut c_char {
    let mut tmv = bindings::tm {
        tm_sec: 0,
        tm_min: 0,
        tm_hour: 0,
        tm_mday: 0,
        tm_mon: 0,
        tm_year: 0,
        tm_wday: 0,
        tm_yday: 0,
    };
    // SAFETY: tmv is valid writable storage for the exact extern output type.
    unsafe { bindings::time64_to_tm(time, 0, &mut tmv) };
    let rtc = bindings::rtc_time {
        tm_sec: tmv.tm_sec,
        tm_min: tmv.tm_min,
        tm_hour: tmv.tm_hour,
        tm_mday: tmv.tm_mday,
        tm_mon: tmv.tm_mon,
        tm_year: tmv.tm_year as c_int,
        tm_wday: tmv.tm_wday,
        tm_yday: tmv.tm_yday,
        tm_isdst: 0,
    };
    // SAFETY: local valid object and forwarded output contract.
    unsafe { rtc_str(buf, end, &rtc, spec, fmt) }
}

/// Format a timespec64.
///
/// # Safety
///
/// `ts` must reference a valid timespec64 object after validation.
#[export_name = "timespec64_str"]
pub(crate) unsafe extern "C" fn timespec64_str(
    buf: *mut c_char,
    end: *mut c_char,
    ts: *const bindings::timespec64,
    spec: PrintfSpec,
    fmt: *const c_char,
) -> *mut c_char {
    // SAFETY: valid upstream object contract.
    unsafe {
        let tsv = core::ptr::read(ts);
        let mut out = if read_char(fmt.wrapping_add(2)) == b'p' {
            number(buf, end, tsv.tv_sec as u64, DEFAULT_DEC_SPEC)
        } else {
            time64_str(buf, end, tsv.tv_sec, spec, fmt)
        };
        if ptr_lt(out, end) {
            write_char(out, b'.');
        }
        out = out.wrapping_add(1);
        number(out, end, tsv.tv_nsec as u64, DEFAULT_DEC09_SPEC)
    }
}

/// Dispatch time/date formats.
///
/// # Safety
///
/// `ptr` must satisfy the object contract implied by the selected suffix.
#[export_name = "time_and_date"]
pub(crate) unsafe extern "C" fn time_and_date(
    buf: *mut c_char,
    end: *mut c_char,
    ptr: *mut c_void,
    spec: PrintfSpec,
    fmt: *const c_char,
) -> *mut c_char {
    let mut out = buf;
    // SAFETY: out is cursor storage; ptr itself is validated only.
    if unsafe { check_pointer(&mut out, end, ptr.cast_const(), spec) } != 0 {
        return out;
    }
    // SAFETY: validated object contracts are forwarded exactly as upstream.
    unsafe {
        match read_char(fmt.wrapping_add(1)) {
            b'R' => rtc_str(out, end, ptr.cast(), spec, fmt),
            b'S' => timespec64_str(out, end, ptr.cast(), spec, fmt),
            b'T' => time64_str(out, end, core::ptr::read(ptr.cast::<i64>()), spec, fmt),
            _ => error_string(out, end, c"(%pt?)".as_ptr().cast::<c_char>(), spec),
        }
    }
}

/// Clock formatting in the active `CONFIG_HAVE_CLK=n` configuration.
///
/// # Safety
///
/// Only address validation-independent error output occurs in the active
/// configuration.
#[export_name = "clock"]
pub(crate) unsafe extern "C" fn clock(
    buf: *mut c_char,
    end: *mut c_char,
    _clk: *mut c_void,
    spec: PrintfSpec,
    _fmt: *const c_char,
) -> *mut c_char {
    // SAFETY: fixed valid string/output contract.
    unsafe { error_string(buf, end, c"(%pC?)".as_ptr().cast::<c_char>(), spec) }
}

/// Iterate and format one symbolic flag table.
///
/// # Safety
///
/// `names` must reference an upstream NUL-name-terminated trace_print_flags
/// table; output contract is standard.
#[export_name = "format_flags"]
pub(crate) unsafe extern "C" fn format_flags(
    buf: *mut c_char,
    end: *mut c_char,
    mut flags: c_ulong,
    names: *const bindings::trace_print_flags,
) -> *mut c_char {
    let mut out = buf;
    let mut cursor = names;
    // SAFETY: caller supplies the upstream terminated table contract.
    unsafe {
        while flags != 0 && !core::ptr::read(core::ptr::addr_of!((*cursor).name)).is_null() {
            let entry = core::ptr::read(cursor);
            let mask = entry.mask;
            if flags & mask == mask {
                out = string(out, end, entry.name, DEFAULT_STR_SPEC);
                flags &= !mask;
                if flags != 0 {
                    if ptr_lt(out, end) {
                        write_char(out, b'|');
                    }
                    out = out.wrapping_add(1);
                }
            }
            cursor = cursor.wrapping_add(1);
        }
    }
    if flags != 0 {
        // SAFETY: forwarded output contract.
        out = unsafe { number(out, end, flags as u64, DEFAULT_FLAG_SPEC) };
    }
    out
}

#[repr(C)]
#[derive(Clone, Copy)]
struct PageFlagsField {
    width: c_int,
    shift: c_int,
    mask: c_ulong,
    spec: *const PrintfSpec,
    name: *const c_char,
}

// SAFETY: PFF is immutable after relocation and is only read during formatting;
// its raw pointers designate static upstream-equivalent objects.
unsafe impl Sync for PageFlagsField {}

#[export_name = "pff"]
static PFF: [PageFlagsField; 5] = [
    PageFlagsField {
        width: SECTIONS_WIDTH,
        shift: SECTIONS_PGSHIFT,
        mask: (1usize << SECTIONS_WIDTH).wrapping_sub(1),
        spec: &default_dec_spec,
        name: c"section".as_ptr().cast::<c_char>(),
    },
    PageFlagsField {
        width: NODES_WIDTH,
        shift: NODES_PGSHIFT,
        mask: (1usize << NODES_WIDTH).wrapping_sub(1),
        spec: &default_dec_spec,
        name: c"node".as_ptr().cast::<c_char>(),
    },
    PageFlagsField {
        width: ZONES_WIDTH,
        shift: ZONES_PGSHIFT,
        mask: (1usize << ZONES_WIDTH).wrapping_sub(1),
        spec: &default_dec_spec,
        name: c"zone".as_ptr().cast::<c_char>(),
    },
    PageFlagsField {
        width: LAST_CPUPID_WIDTH,
        shift: LAST_CPUPID_PGSHIFT,
        mask: (1usize << LAST_CPUPID_WIDTH).wrapping_sub(1),
        spec: &default_flag_spec,
        name: c"lastcpupid".as_ptr().cast::<c_char>(),
    },
    PageFlagsField {
        width: KASAN_TAG_WIDTH,
        shift: KASAN_TAG_PGSHIFT,
        mask: (1usize << KASAN_TAG_WIDTH).wrapping_sub(1),
        spec: &default_flag_spec,
        name: c"kasantag".as_ptr().cast::<c_char>(),
    },
];

/// Format page flags including active layout fields.
///
/// # Safety
///
/// Output contract is standard upstream virtual-end output.
pub(crate) unsafe extern "C" fn format_page_flags(
    buf: *mut c_char,
    end: *mut c_char,
    flags: c_ulong,
) -> *mut c_char {
    let main_flags = flags & PAGEFLAGS_MASK;
    let mut append = false;
    // SAFETY: forwarded output contract.
    let mut out = unsafe { number(buf, end, flags as u64, DEFAULT_FLAG_SPEC) };
    if ptr_lt(out, end) {
        // SAFETY: output position passed upstream's in-range test.
        unsafe { write_char(out, b'(') };
    }
    out = out.wrapping_add(1);

    if main_flags != 0 {
        // SAFETY: pageflag_names is upstream's terminated table.
        unsafe {
            out = format_flags(out, end, main_flags, pageflag_names.as_ptr());
        }
        append = true;
    }

    let mut field_index = 0usize;
    while field_index < 5 {
        // SAFETY: field_index is bounded by the upstream five-entry static pff
        // table; raw indexing avoids a bounds panic path absent from C.
        let field = unsafe { core::ptr::read(PFF.as_ptr().add(field_index)) };
        field_index = field_index.wrapping_add(1);
        if field.width == 0 {
            continue;
        }
        if append {
            if ptr_lt(out, end) {
                // SAFETY: output position passed upstream's in-range test.
                unsafe { write_char(out, b'|') };
            }
            out = out.wrapping_add(1);
        }
        // SAFETY: static field names and spec objects are valid.
        unsafe {
            out = string(out, end, field.name, DEFAULT_STR_SPEC);
        }
        if ptr_lt(out, end) {
            // SAFETY: output position passed upstream's in-range test.
            unsafe { write_char(out, b'=') };
        }
        out = out.wrapping_add(1);
        let value = flags.wrapping_shr(field.shift as u32) & field.mask;
        // SAFETY: static spec and forwarded output contract.
        unsafe {
            out = number(out, end, value as u64, core::ptr::read(field.spec));
        }
        append = true;
    }
    if ptr_lt(out, end) {
        // SAFETY: output position passed upstream's in-range test.
        unsafe { write_char(out, b')') };
    }
    out.wrapping_add(1)
}

/// Dispatch symbolic gfp/page/vma flag formatting.
///
/// # Safety
///
/// `flags_ptr` must reference a valid scalar of the selected type.
#[export_name = "flags_string"]
pub(crate) unsafe extern "C" fn flags_string(
    buf: *mut c_char,
    end: *mut c_char,
    flags_ptr: *mut c_void,
    spec: PrintfSpec,
    fmt: *const c_char,
) -> *mut c_char {
    let mut out = buf;
    // SAFETY: out is cursor storage; flags_ptr itself is validated only.
    if unsafe { check_pointer(&mut out, end, flags_ptr.cast_const(), spec) } != 0 {
        return out;
    }

    // SAFETY: validated object reads match the selected upstream scalar type.
    unsafe {
        match read_char(fmt.wrapping_add(1)) {
            b'p' => format_page_flags(out, end, core::ptr::read(flags_ptr.cast::<c_ulong>())),
            b'v' => format_flags(
                out,
                end,
                core::ptr::read(flags_ptr.cast::<c_ulong>()),
                vmaflag_names.as_ptr(),
            ),
            b'g' => format_flags(
                out,
                end,
                core::ptr::read(flags_ptr.cast::<u32>()) as c_ulong,
                gfpflag_names.as_ptr(),
            ),
            _ => error_string(out, end, c"(%pG?)".as_ptr().cast::<c_char>(), spec),
        }
    }
}

/// Compiler barrier used by upstream preempt-count composition.
#[inline(always)]
fn compiler_barrier() {
    // SAFETY: empty asm is the upstream compiler-only ordering barrier.
    unsafe { core::arch::asm!("", options(nostack)) }
}

/// Active-config preempt_disable().
#[inline(always)]
unsafe fn preempt_disable() {
    compiler_barrier();
    // SAFETY: exact current-CPU increment in kernel context.
    unsafe {
        core::arch::asm!(
            "incq %gs:__preempt_count(%rip)",
            options(nostack, att_syntax),
        );
    }
}

/// Active-config preempt_enable().
#[inline(always)]
unsafe fn preempt_enable() {
    compiler_barrier();
    // SAFETY: exact current-CPU decrement plus conditional rescheduling thunk
    // composition in kernel context.
    unsafe {
        core::arch::asm!(
            "decq %gs:__preempt_count(%rip)",
            "jne 1f",
            "call preempt_schedule_thunk",
            "1:",
            options(nostack, att_syntax),
            clobber_abi("C"),
        );
    }
}

/// Non-PREEMPT_RCU rcu_read_lock(), active upstream inline form.
#[inline(always)]
unsafe fn rcu_read_lock() {
    // SAFETY: kernel preempt-count contract.
    unsafe { preempt_disable() }
}

/// Non-PREEMPT_RCU rcu_read_unlock(), active upstream inline form.
#[inline(always)]
unsafe fn rcu_read_unlock() {
    // SAFETY: kernel preempt-count contract.
    unsafe { preempt_enable() }
}

/// Format the final components of a dentry path.
///
/// # Safety
///
/// `d` must satisfy upstream's valid dentry-object contract after validation.
#[export_name = "dentry_name"]
pub(crate) unsafe extern "C" fn dentry_name(
    buf: *mut c_char,
    end: *mut c_char,
    d_in: *const bindings::dentry,
    spec: PrintfSpec,
    fmt: *const c_char,
) -> *mut c_char {
    let mut array: [*const c_char; 4] = [core::ptr::null(); 4];
    // SAFETY: suffix read is within the NUL-terminated format.
    let depth: c_int = match unsafe { read_char(fmt.wrapping_add(1)) } {
        b'2' => 2,
        b'3' => 3,
        b'4' => 4,
        _ => 1,
    };
    let mut out = buf;
    let mut d = d_in;
    let mut i: c_int = 0;

    // SAFETY: upstream RCU/read-once dentry traversal contract.
    unsafe {
        rcu_read_lock();
        while i < depth {
            if check_pointer(&mut out, end, d.cast(), spec) != 0 {
                rcu_read_unlock();
                return out;
            }
            let p = read_once(core::ptr::addr_of!((*d).d_parent));
            let name = read_once(core::ptr::addr_of!((*d).__bindgen_anon_1.d_name.name));
            core::ptr::write(array.as_mut_ptr().add(i as usize), name);
            if p as *const bindings::dentry == d {
                if i != 0 {
                    core::ptr::write(array.as_mut_ptr().add(i as usize), c"".as_ptr().cast::<c_char>());
                }
                i = i.wrapping_add(1);
                break;
            }
            d = p;
            i = i.wrapping_add(1);
        }

        i = i.wrapping_sub(1);
        let mut s = core::ptr::read(array.as_ptr().add(i as usize));
        let mut n: c_int = 0;
        while n != spec.precision as c_int {
            let mut c = read_char(s);
            s = s.wrapping_add(1);
            if c == 0 {
                if i == 0 {
                    break;
                }
                c = b'/';
                i = i.wrapping_sub(1);
                s = core::ptr::read(array.as_ptr().add(i as usize));
            }
            if ptr_lt(out, end) {
                write_char(out, c);
            }
            out = out.wrapping_add(1);
            n = n.wrapping_add(1);
        }
        rcu_read_unlock();
        widen_string(out, n, end, spec)
    }
}

/// `%pD` file-dentry formatting.
///
/// # Safety
///
/// `f` must satisfy upstream's valid file-object contract after validation.
#[export_name = "file_dentry_name"]
pub(crate) unsafe extern "C" fn file_dentry_name(
    buf: *mut c_char,
    end: *mut c_char,
    f: *const bindings::file,
    spec: PrintfSpec,
    fmt: *const c_char,
) -> *mut c_char {
    let mut out = buf;
    // SAFETY: out is cursor storage; f itself is validated only.
    if unsafe { check_pointer(&mut out, end, f.cast(), spec) } != 0 {
        return out;
    }
    // SAFETY: validated file object; union access selects f_path exactly as
    // upstream's first union member/layout.
    unsafe {
        let dentry = core::ptr::read(core::ptr::addr_of!((*f).__bindgen_anon_1.f_path.dentry));
        dentry_name(out, end, dentry, spec, fmt)
    }
}

/// Drop a fwnode reference through upstream's optional operations table.
///
/// # Safety
///
/// `fwnode` follows upstream's fwnode_handle_put contract.
#[inline(always)]
unsafe fn fwnode_handle_put(fwnode: *mut bindings::fwnode_handle) {
    // SAFETY: optional-op discrimination exactly matches fwnode_call_void_op;
    // object validity is the caller's upstream contract.
    unsafe {
        if !is_err_or_null(fwnode.cast_const().cast()) {
            let ops = core::ptr::read(core::ptr::addr_of!((*fwnode).ops));
            if !ops.is_null() {
                if let Some(put) = core::ptr::read(core::ptr::addr_of!((*ops).put)) {
                    put(fwnode);
                }
            }
        }
    }
}

/// Format a full firmware-node name from root to leaf.
///
/// # Safety
///
/// `fwnode` must satisfy upstream's valid object contract; output contract is
/// standard.
#[export_name = "fwnode_full_name_string"]
pub(crate) unsafe extern "C" fn fwnode_full_name_string(
    fwnode: *mut bindings::fwnode_handle,
    buf: *mut c_char,
    end: *mut c_char,
) -> *mut c_char {
    // SAFETY: valid fwnode contract and upstream extern behavior.
    unsafe {
        let mut depth = bindings::fwnode_count_parents(fwnode) as c_int;
        let mut out = buf;
        while depth >= 0 {
            let current = if depth != 0 {
                bindings::fwnode_get_nth_parent(fwnode, depth as c_uint)
            } else {
                fwnode
            };
            out = string(out, end, bindings::fwnode_get_name_prefix(current), DEFAULT_STR_SPEC);
            out = string(out, end, bindings::fwnode_get_name(current), DEFAULT_STR_SPEC);
            if depth != 0 {
                fwnode_handle_put(current);
            }
            depth = depth.wrapping_sub(1);
        }
        out
    }
}

/// Device-tree node formatting in the active `CONFIG_OF=n` configuration.
///
/// # Safety
///
/// No node object is dereferenced because the active-config early error path
/// is exact.
#[export_name = "device_node_string"]
pub(crate) unsafe extern "C" fn device_node_string(
    buf: *mut c_char,
    end: *mut c_char,
    _dn: *mut c_void,
    spec: PrintfSpec,
    fmt: *const c_char,
) -> *mut c_char {
    // SAFETY: fixed strings/output contract and in-format first-byte read.
    unsafe {
        if read_char(fmt) != b'F' {
            return error_string(buf, end, c"(%pO?)".as_ptr().cast::<c_char>(), spec);
        }
        error_string(buf, end, c"(%pOF?)".as_ptr().cast::<c_char>(), spec)
    }
}

/// Firmware-node formatting.
///
/// # Safety
///
/// `fwnode` must satisfy upstream's valid object contract after validation.
#[export_name = "fwnode_string"]
pub(crate) unsafe extern "C" fn fwnode_string(
    buf: *mut c_char,
    end: *mut c_char,
    fwnode: *mut bindings::fwnode_handle,
    spec: PrintfSpec,
    fmt: *const c_char,
) -> *mut c_char {
    let mut str_spec = spec;
    str_spec.field_width = -1;
    let buf_start = buf;
    let mut out = buf;

    // SAFETY: first suffix read is inside the NUL-terminated format.
    unsafe {
        if read_char(fmt) != b'w' {
            return error_string(out, end, c"(%pf?)".as_ptr().cast::<c_char>(), spec);
        }
        if check_pointer(&mut out, end, fwnode.cast_const().cast(), spec) != 0 {
            return out;
        }
        match read_char(fmt.wrapping_add(1)) {
            b'P' => {
                out = string(out, end, bindings::fwnode_get_name(fwnode), str_spec);
            }
            _ => {
                out = fwnode_full_name_string(fwnode, out, end);
            }
        }
        widen_string(out, crate::ptr_distance(out, buf_start) as c_int, end, spec)
    }
}

/// Resource/range conversion dispatch.
///
/// # Safety
///
/// `ptr` must satisfy the selected upstream object contract.
#[export_name = "resource_or_range"]
pub(crate) unsafe extern "C" fn resource_or_range(
    fmt: *const c_char,
    buf: *mut c_char,
    end: *mut c_char,
    ptr: *mut c_void,
    spec: PrintfSpec,
) -> *mut c_char {
    // SAFETY: in-format suffix reads and forwarded object contracts.
    unsafe {
        if read_char(fmt) == b'r' && read_char(fmt.wrapping_add(1)) == b'a' {
            range_string(buf, end, ptr.cast(), spec, fmt)
        } else {
            resource_string(buf, end, ptr.cast(), spec, fmt)
        }
    }
}

/// Upstream `%p` extension dispatcher.
///
/// # Safety
///
/// `fmt` is the format cursor at the `%p` suffix, `ptr` is the variadic
/// pointer argument, and output obeys upstream's virtual-end protocol.
#[export_name = "pointer"]
pub(crate) unsafe extern "C" fn pointer(
    fmt: *const c_char,
    buf: *mut c_char,
    end: *mut c_char,
    ptr: *mut c_void,
    spec: PrintfSpec,
) -> *mut c_char {
    // SAFETY: suffix bytes are within the NUL-terminated format string and all
    // object contracts are forwarded exactly as upstream.
    unsafe {
        match read_char(fmt) {
            b'S' | b's' => {
                let p = dereference_symbol_descriptor(ptr);
                symbol_string(buf, end, p, spec, fmt)
            }
            b'B' => symbol_string(buf, end, ptr, spec, fmt),
            b'R' | b'r' => resource_or_range(fmt, buf, end, ptr, spec),
            b'h' => hex_string(buf, end, ptr.cast(), spec, fmt),
            b'b' => {
                if read_char(fmt.wrapping_add(1)) == b'l' {
                    bitmap_list_string(buf, end, ptr.cast(), spec, fmt)
                } else {
                    bitmap_string(buf, end, ptr.cast(), spec, fmt)
                }
            }
            b'M' | b'm' => mac_address_string(buf, end, ptr.cast(), spec, fmt),
            b'I' | b'i' => ip_addr_string(buf, end, ptr, spec, fmt),
            b'E' => escaped_string(buf, end, ptr.cast(), spec, fmt),
            b'U' => uuid_string(buf, end, ptr.cast(), spec, fmt),
            b'V' => va_format(buf, end, ptr.cast(), spec),
            b'K' => restricted_pointer(buf, end, ptr, spec),
            b'N' => netdev_bits(buf, end, ptr, spec, fmt),
            b'4' => fourcc_string(buf, end, ptr.cast(), spec, fmt),
            b'a' => address_val(buf, end, ptr, spec, fmt),
            b'd' => dentry_name(buf, end, ptr.cast(), spec, fmt),
            b't' => time_and_date(buf, end, ptr, spec, fmt),
            b'C' => clock(buf, end, ptr, spec, fmt),
            b'D' => file_dentry_name(buf, end, ptr.cast(), spec, fmt),
            b'G' => flags_string(buf, end, ptr, spec, fmt),
            b'O' => device_node_string(buf, end, ptr, spec, fmt.wrapping_add(1)),
            b'f' => fwnode_string(buf, end, ptr.cast(), spec, fmt.wrapping_add(1)),
            b'A' => bindings::rust_fmt_argument(buf, end, ptr.cast_const()),
            b'x' => pointer_string(buf, end, ptr, spec),
            b'e' => {
                if !is_err(ptr) {
                    default_pointer(buf, end, ptr, spec)
                } else {
                    err_ptr(buf, end, ptr, spec)
                }
            }
            b'u' | b'k' => {
                if read_char(fmt.wrapping_add(1)) == b's' {
                    string(buf, end, ptr.cast(), spec)
                } else {
                    error_string(buf, end, c"(einval)".as_ptr().cast::<c_char>(), spec)
                }
            }
            _ => default_pointer(buf, end, ptr, spec),
        }
    }
}
