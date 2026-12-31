// SPDX-License-Identifier: GPL-2.0-only
//! Core printf formatting engine for the modular `lib/vsprintf.c` port.

use core::ffi::VaList;
use kernel::bindings;
use kernel::ffi::{c_char, c_int, c_long, c_longlong, c_uint, c_ulong, c_ulonglong, c_void};

use crate::{
    isalnum, isdigit, ptr_distance, ptr_lt, read_char, write_char, FmtCursor,
    FormatState, PrintfSpec, EFAULT, FIELD_WIDTH_MAX, INT_MAX, LEFT, MAX_ERRNO, PAGE_SIZE,
    PLUS, PRECISION_MAX, SIGN, SMALL, SPACE, SPECIAL, ZEROPAD,
};
use crate::vsprintf_pointer::pointer;

const KSTRTOX_OVERFLOW: c_uint = 1 << 31;

/// Construct the upstream little-endian decimal-pair table.
const fn make_decpair() -> [u16; 100] {
    let mut out = [0u16; 100];
    let mut x = 0usize;
    while x < 100 {
        let low = (x % 10) as u16;
        let high = (x / 10) as u16;
        out[x] = (low | (high << 8)).wrapping_add(0x3030).to_le();
        x += 1;
    }
    out
}

#[export_name = "decpair"]
static DECPAIR: [u16; 100] = make_decpair();

/// Read a decimal pair whose quotient/remainder proof bounds it below 100.
///
/// # Safety
///
/// `idx` must be below 100.  All call sites carry the upstream reciprocal
/// division invariant documented there; using the raw table access avoids a
/// Rust panic path that does not exist in the C arithmetic.
#[inline(always)]
unsafe fn decpair_at(idx: usize) -> u16 {
    // SAFETY: caller supplies the proven upstream table index invariant.
    unsafe { core::ptr::read(DECPAIR.as_ptr().add(idx)) }
}

/// Write one upstream decimal pair without imposing a Rust alignment contract.
///
/// # Safety
///
/// `buf` must be writable for two bytes.  x86 permits the same unaligned u16
/// store as upstream.
#[inline(always)]
unsafe fn write_decpair(buf: *mut c_char, value: u16) {
    // SAFETY: caller contract documented at the helper; write_unaligned is the
    // correct representation of upstream's potentially unaligned u16 store.
    unsafe { core::ptr::write_unaligned(buf.cast::<u16>(), value) }
}

/// Lookup one byte in the exported uppercase hex table.
///
/// # Safety
///
/// `idx` must be below 16, as guaranteed by the numeric formatting masks.
#[inline(always)]
unsafe fn hex_upper(idx: usize) -> u8 {
    // SAFETY: the upstream table has 16 entries and all callers mask to that
    // domain.  Bindgen models extern arrays as length zero.
    unsafe { bindings::hex_asc_upper.as_ptr().add(idx).read() as u8 }
}

/// Lookup one byte in the exported lowercase hex table.
///
/// # Safety
///
/// `idx` must be below 16.
#[inline(always)]
pub(crate) unsafe fn hex_lower(idx: usize) -> u8 {
    // SAFETY: the upstream table has 16 entries and all callers mask to that
    // domain.  Bindgen models extern arrays as length zero.
    unsafe { bindings::hex_asc.as_ptr().add(idx).read() as u8 }
}

/// Upstream `hex_asc_hi`.
///
/// # Safety
///
/// Uses the exported table at its macro-selected bounded index.
#[inline(always)]
pub(crate) unsafe fn hex_asc_hi(x: u8) -> u8 {
    // SAFETY: high nibble is at most 15.
    unsafe { hex_lower(((x & 0xf0) >> 4) as usize) }
}

/// Upstream `hex_asc_lo`.
///
/// # Safety
///
/// Uses the exported table at its macro-selected bounded index.
#[inline(always)]
pub(crate) unsafe fn hex_asc_lo(x: u8) -> u8 {
    // SAFETY: low nibble is at most 15.
    unsafe { hex_lower((x & 0x0f) as usize) }
}

/// Upstream lowercase `hex_byte_pack`.
///
/// # Safety
///
/// `p` must be writable for two bytes.
#[inline(always)]
pub(crate) unsafe fn hex_byte_pack(p: *mut c_char, byte: u8) -> *mut c_char {
    // SAFETY: caller supplies the two-byte output contract; both table indexes
    // are nibble bounded.
    unsafe {
        write_char(p, hex_asc_hi(byte));
        write_char(p.wrapping_add(1), hex_asc_lo(byte));
    }
    p.wrapping_add(2)
}

/// Uppercase two-byte hex packing used by UUID/MAC formats.
///
/// # Safety
///
/// `p` must be writable for two bytes.
#[inline(always)]
pub(crate) unsafe fn hex_byte_pack_upper(p: *mut c_char, byte: u8) -> *mut c_char {
    // SAFETY: caller supplies the two-byte output contract; uppercase table
    // indexes are nibble bounded.
    unsafe {
        write_char(p, hex_upper(((byte & 0xf0) >> 4) as usize));
        write_char(p.wrapping_add(1), hex_upper((byte & 0x0f) as usize));
    }
    p.wrapping_add(2)
}

/// Decimal conversion of a possibly truncated final eight-digit group.
///
/// # Safety
///
/// `buf` must be writable for the digits generated from `r` (at most eight
/// bytes plus pair-store slack exactly as upstream).
#[export_name = "put_dec_trunc8"]
pub(crate) unsafe extern "C" fn put_dec_trunc8(buf: *mut c_char, r_in: c_uint) -> *mut c_char {
    let mut buf = buf;
    let mut r = r_in;
    let mut q: c_uint;

    if r < 100 {
        // out_r with q not yet meaningful; upstream joins the paths below.
        // SAFETY: caller provides the upstream decimal buffer contract.
        unsafe {
            write_decpair(buf, decpair_at((r as usize) as usize));
        }
        return buf.wrapping_add(if r < 10 { 1 } else { 2 });
    }

    q = (((r as u64).wrapping_mul(0x28f5c29)) >> 32) as c_uint;
    // SAFETY: output buffer contract.
    unsafe { write_decpair(buf, decpair_at((r.wrapping_sub(100u32.wrapping_mul(q)) as usize) as usize)) };
    buf = buf.wrapping_add(2);

    if q < 100 {
        r = q;
        // SAFETY: output buffer contract.
        unsafe { write_decpair(buf, decpair_at((r as usize) as usize)) };
        return buf.wrapping_add(if r < 10 { 1 } else { 2 });
    }

    r = (((q as u64).wrapping_mul(0x28f5c29)) >> 32) as c_uint;
    // SAFETY: output buffer contract.
    unsafe { write_decpair(buf, decpair_at((q.wrapping_sub(100u32.wrapping_mul(r)) as usize) as usize)) };
    buf = buf.wrapping_add(2);

    if r < 100 {
        // SAFETY: output buffer contract.
        unsafe { write_decpair(buf, decpair_at((r as usize) as usize)) };
        return buf.wrapping_add(if r < 10 { 1 } else { 2 });
    }

    q = (r.wrapping_mul(0x147b) >> 19) as c_uint;
    // SAFETY: output buffer contract.
    unsafe { write_decpair(buf, decpair_at((r.wrapping_sub(100u32.wrapping_mul(q)) as usize) as usize)) };
    buf = buf.wrapping_add(2);

    r = q;
    // SAFETY: output buffer contract.
    unsafe { write_decpair(buf, decpair_at((r as usize) as usize)) };
    buf.wrapping_add(if r < 10 { 1 } else { 2 })
}

/// Decimal conversion of a full eight-digit group.
///
/// # Safety
///
/// `buf` must be writable for eight bytes.
#[export_name = "put_dec_full8"]
pub(crate) unsafe extern "C" fn put_dec_full8(buf: *mut c_char, r_in: c_uint) -> *mut c_char {
    let mut buf = buf;
    let mut r = r_in;
    let mut q = (((r as u64).wrapping_mul(0x28f5c29)) >> 32) as c_uint;
    // SAFETY: caller provides eight writable bytes.
    unsafe { write_decpair(buf, decpair_at((r.wrapping_sub(100u32.wrapping_mul(q)) as usize) as usize)) };
    buf = buf.wrapping_add(2);

    r = (((q as u64).wrapping_mul(0x28f5c29)) >> 32) as c_uint;
    // SAFETY: caller provides eight writable bytes.
    unsafe { write_decpair(buf, decpair_at((q.wrapping_sub(100u32.wrapping_mul(r)) as usize) as usize)) };
    buf = buf.wrapping_add(2);

    q = (r.wrapping_mul(0x147b) >> 19) as c_uint;
    // SAFETY: caller provides eight writable bytes.
    unsafe { write_decpair(buf, decpair_at((r.wrapping_sub(100u32.wrapping_mul(q)) as usize) as usize)) };
    buf = buf.wrapping_add(2);

    // SAFETY: caller provides eight writable bytes.
    unsafe { write_decpair(buf, decpair_at((q as usize) as usize)) };
    buf.wrapping_add(2)
}

/// Write a nonzero u64 in upstream's reverse-decimal pair representation.
///
/// # Safety
///
/// `buf` must reference the aligned temporary decimal buffer used by upstream.
#[export_name = "put_dec"]
pub(crate) unsafe extern "C" fn put_dec(buf: *mut c_char, n_in: c_ulonglong) -> *mut c_char {
    let mut buf = buf;
    let mut n = n_in;
    const DIVISOR: u64 = 100_000_000;

    if n >= DIVISOR {
        let rem = (n % DIVISOR) as c_uint;
        n /= DIVISOR;
        // SAFETY: decimal temporary buffer contract.
        unsafe { buf = put_dec_full8(buf, rem) };
    }
    if n >= DIVISOR {
        let rem = (n % DIVISOR) as c_uint;
        n /= DIVISOR;
        // SAFETY: decimal temporary buffer contract.
        unsafe { buf = put_dec_full8(buf, rem) };
    }
    // SAFETY: decimal temporary buffer contract.
    unsafe { put_dec_trunc8(buf, n as c_uint) }
}

/// Bounded upstream simple unsigned conversion.
///
/// # Safety
///
/// Upstream simple-string contract: `startp` is readable string storage,
/// `endp` is either null or writable, and at most `max_chars` bytes are scanned.
#[export_name = "simple_strntoull"]
pub(crate) unsafe extern "C" fn simple_strntoull(
    startp: *const c_char,
    endp: *mut *mut c_char,
    base: c_uint,
    max_chars: usize,
) -> c_ulonglong {
    let mut base = base;
    // SAFETY: caller supplies the upstream readable string and writable base
    // temporary contract.
    let mut cp = unsafe { bindings::_parse_integer_fixup_radix(startp, &mut base) };
    let prefix_chars = ptr_distance(cp, startp) as usize;
    let mut result = 0u64;

    if prefix_chars < max_chars {
        // SAFETY: `cp` remains within the upstream input contract and result
        // storage is the local scalar whose address is passed here.
        let rv = unsafe {
            bindings::_parse_integer_limit(cp, base, &mut result, max_chars.wrapping_sub(prefix_chars), 0)
        };
        cp = cp.wrapping_add((rv & !KSTRTOX_OVERFLOW) as usize);
    } else {
        cp = startp.wrapping_add(max_chars);
    }

    if !endp.is_null() {
        // SAFETY: caller supplies writable end-pointer storage.
        unsafe { core::ptr::write(endp, cp as *mut c_char) };
    }
    result
}

/// Convert a string to an unsigned long long.
///
/// # Safety
///
/// Upstream simple-string ABI contract.
#[no_mangle]
pub(crate) unsafe extern "C" fn simple_strtoull(
    cp: *const c_char,
    endp: *mut *mut c_char,
    base: c_uint,
) -> c_ulonglong {
    // SAFETY: forwarded upstream contract.
    unsafe { simple_strntoull(cp, endp, base, INT_MAX as usize) }
}

/// Convert a string to an unsigned long.
///
/// # Safety
///
/// Upstream simple-string ABI contract.
#[no_mangle]
pub(crate) unsafe extern "C" fn simple_strtoul(
    cp: *const c_char,
    endp: *mut *mut c_char,
    base: c_uint,
) -> c_ulong {
    // SAFETY: forwarded upstream contract.
    unsafe { simple_strtoull(cp, endp, base) as c_ulong }
}

/// Convert a string to a signed long.
///
/// # Safety
///
/// Upstream simple-string ABI contract.
#[no_mangle]
pub(crate) unsafe extern "C" fn simple_strtol(
    cp: *const c_char,
    endp: *mut *mut c_char,
    base: c_uint,
) -> c_long {
    // SAFETY: upstream reads the first input byte under the string contract.
    unsafe {
        if read_char(cp) == b'-' {
            let magnitude = simple_strtoul(cp.wrapping_add(1), endp, base);
            return (magnitude as isize).wrapping_neg() as c_long;
        }
        simple_strtoul(cp, endp, base) as c_long
    }
}

/// Bounded upstream simple signed long-long conversion.
///
/// # Safety
///
/// Upstream simple-string contract.
#[export_name = "simple_strntoll"]
pub(crate) unsafe extern "C" fn simple_strntoll(
    cp: *const c_char,
    endp: *mut *mut c_char,
    base: c_uint,
    max_chars: usize,
) -> c_longlong {
    // SAFETY: upstream reads the first byte only to discriminate the sign;
    // simple_strntoull safely handles the max_chars==0 edge documented in C.
    unsafe {
        if read_char(cp) == b'-' && max_chars > 0 {
            let magnitude = simple_strntoull(
                cp.wrapping_add(1),
                endp,
                base,
                max_chars.wrapping_sub(1),
            );
            return (magnitude as i64).wrapping_neg() as c_longlong;
        }
        simple_strntoull(cp, endp, base, max_chars) as c_longlong
    }
}

/// Convert a string to a signed long long.
///
/// # Safety
///
/// Upstream simple-string ABI contract.
#[no_mangle]
pub(crate) unsafe extern "C" fn simple_strtoll(
    cp: *const c_char,
    endp: *mut *mut c_char,
    base: c_uint,
) -> c_longlong {
    // SAFETY: forwarded upstream contract.
    unsafe { simple_strntoll(cp, endp, base, INT_MAX as usize) }
}

/// Upstream `skip_atoi`, including wrapping int accumulation for long input.
///
/// # Safety
///
/// `s` must point to a valid cursor whose initial byte is a decimal digit.
#[inline(always)]
pub(crate) unsafe fn skip_atoi(s: *mut *const c_char) -> c_int {
    // SAFETY: caller supplies the cursor contract documented upstream.
    unsafe {
        let mut p = core::ptr::read(s);
        let mut i: c_int = 0;
        loop {
            let digit = read_char(p) as c_int;
            p = p.wrapping_add(1);
            i = i
                .wrapping_mul(10)
                .wrapping_add(digit.wrapping_sub(b'0' as c_int));
            if !isdigit(read_char(p)) {
                break;
            }
        }
        core::ptr::write(s, p);
        i
    }
}

/// Convert passed number to a decimal string.
///
/// # Safety
///
/// `buf` must be writable for `size` bytes when `size` is positive, exactly as
/// upstream.
#[no_mangle]
pub(crate) unsafe extern "C" fn num_to_str(
    buf: *mut c_char,
    size: c_int,
    num: c_ulonglong,
    width: c_uint,
) -> c_int {
    #[repr(C, align(2))]
    struct Tmp([u8; 24]);
    let mut tmp = Tmp([0; 24]);
    let tmp_ptr = tmp.0.as_mut_ptr().cast::<c_char>();
    let len: c_int;

    if num <= 9 {
        // SAFETY: temporary buffer is 24 bytes.
        unsafe { write_char(tmp_ptr, b'0' + num as u8) };
        len = 1;
    } else {
        // SAFETY: temporary buffer is upstream's aligned decimal scratch.
        let end = unsafe { put_dec(tmp_ptr, num) };
        len = ptr_distance(end, tmp_ptr) as c_int;
    }

    if len > size || (len <= size && width as c_ulonglong > size as c_uint as c_ulonglong) {
        return 0;
    }

    let pad = if width as c_int > len {
        width.wrapping_sub(len as c_uint)
    } else {
        0
    };
    let mut idx = 0u32;
    while idx < pad {
        // SAFETY: width was checked against the positive caller size above.
        unsafe { write_char(buf.wrapping_add(idx as usize), b' ') };
        idx = idx.wrapping_add(1);
    }

    let mut idx = 0i32;
    while idx < len {
        // SAFETY: output width was checked and tmp indexes stay inside the
        // 24-byte reverse-decimal scratch buffer.
        unsafe {
            let digit = read_char(tmp_ptr.wrapping_add(len.wrapping_sub(idx).wrapping_sub(1) as usize));
            write_char(buf.wrapping_add((idx as u32).wrapping_add(pad) as usize), digit);
        }
        idx = idx.wrapping_add(1);
    }

    len.wrapping_add(pad as c_int)
}

/// Upstream `number()` integer formatter.
///
/// # Safety
///
/// Output positions obey the same virtual-end protocol as upstream vsnprintf:
/// bytes are written only while the current position is below `end`, but the
/// logical position advances regardless so truncation lengths remain exact.
#[export_name = "number"]
pub(crate) unsafe extern "C" fn number(
    buf: *mut c_char,
    end: *mut c_char,
    num_in: c_ulonglong,
    spec_in: PrintfSpec,
) -> *mut c_char {
    #[repr(C, align(2))]
    struct Tmp([u8; 24]);
    let mut tmp = Tmp([0; 24]);
    let tmp_ptr = tmp.0.as_mut_ptr().cast::<c_char>();
    let mut spec = spec_in;
    let mut num = num_in;
    let mut sign = 0u8;
    let locase = spec.flags & SMALL;
    let need_pfx = (spec.flags & SPECIAL) != 0 && spec.base != 10;
    let is_zero = num == 0;
    let mut field_width = spec.field_width;
    let mut precision = spec.precision as c_int;
    let mut i: c_int = 0;
    let mut buf = buf;

    if spec.flags & LEFT != 0 {
        spec.flags &= !ZEROPAD;
    }
    if spec.flags & SIGN != 0 {
        if (num as i64) < 0 {
            sign = b'-';
            num = (num as i64).wrapping_neg() as u64;
            field_width = field_width.wrapping_sub(1);
        } else if spec.flags & PLUS != 0 {
            sign = b'+';
            field_width = field_width.wrapping_sub(1);
        } else if spec.flags & SPACE != 0 {
            sign = b' ';
            field_width = field_width.wrapping_sub(1);
        }
    }
    if need_pfx {
        if spec.base == 16 {
            field_width = field_width.wrapping_sub(2);
        } else if !is_zero {
            field_width = field_width.wrapping_sub(1);
        }
    }

    if num < spec.base as u64 {
        // SAFETY: tmp has space for every possible digit and the table index
        // is below the selected base (and hence below 16).
        unsafe {
            write_char(tmp_ptr, hex_upper(num as usize) | locase);
        }
        i = 1;
    } else if spec.base != 10 {
        let mask = spec.base.wrapping_sub(1) as u64;
        let shift = if spec.base == 16 { 4 } else { 3 };
        loop {
            // SAFETY: tmp has capacity for at most 22 octal digits plus the
            // first digit; mask constrains the table index below base <= 16.
            unsafe {
                write_char(
                    tmp_ptr.wrapping_add(i as usize),
                    hex_upper((num as u8 as u64 & mask) as usize) | locase,
                );
            }
            i = i.wrapping_add(1);
            num >>= shift;
            if num == 0 {
                break;
            }
        }
    } else {
        // SAFETY: tmp is upstream's aligned decimal scratch object.
        let dend = unsafe { put_dec(tmp_ptr, num) };
        i = ptr_distance(dend, tmp_ptr) as c_int;
    }

    if i > precision {
        precision = i;
    }
    field_width = field_width.wrapping_sub(precision);

    if spec.flags & (ZEROPAD | LEFT) == 0 {
        loop {
            field_width = field_width.wrapping_sub(1);
            if field_width < 0 {
                break;
            }
            if ptr_lt(buf, end) {
                // SAFETY: output position passed upstream's in-range test.
                unsafe { write_char(buf, b' ') };
            }
            buf = buf.wrapping_add(1);
        }
    }

    if sign != 0 {
        if ptr_lt(buf, end) {
            // SAFETY: output position passed upstream's in-range test.
            unsafe { write_char(buf, sign) };
        }
        buf = buf.wrapping_add(1);
    }

    if need_pfx {
        if spec.base == 16 || !is_zero {
            if ptr_lt(buf, end) {
                // SAFETY: output position passed upstream's in-range test.
                unsafe { write_char(buf, b'0') };
            }
            buf = buf.wrapping_add(1);
        }
        if spec.base == 16 {
            if ptr_lt(buf, end) {
                // SAFETY: output position passed upstream's in-range test.
                unsafe { write_char(buf, b'X' | locase) };
            }
            buf = buf.wrapping_add(1);
        }
    }

    if spec.flags & LEFT == 0 {
        let padc = b' '.wrapping_add(spec.flags & ZEROPAD);
        loop {
            field_width = field_width.wrapping_sub(1);
            if field_width < 0 {
                break;
            }
            if ptr_lt(buf, end) {
                // SAFETY: output position passed upstream's in-range test.
                unsafe { write_char(buf, padc) };
            }
            buf = buf.wrapping_add(1);
        }
    }

    loop {
        precision = precision.wrapping_sub(1);
        if i > precision {
            break;
        }
        if ptr_lt(buf, end) {
            // SAFETY: output position passed upstream's in-range test.
            unsafe { write_char(buf, b'0') };
        }
        buf = buf.wrapping_add(1);
    }

    loop {
        i = i.wrapping_sub(1);
        if i < 0 {
            break;
        }
        if ptr_lt(buf, end) {
            // SAFETY: i is a valid reverse-digit index constructed above and
            // the output position passed upstream's in-range test.
            unsafe {
                let digit = read_char(tmp_ptr.wrapping_add(i as usize));
                write_char(buf, digit);
            }
        }
        buf = buf.wrapping_add(1);
    }

    loop {
        field_width = field_width.wrapping_sub(1);
        if field_width < 0 {
            break;
        }
        if ptr_lt(buf, end) {
            // SAFETY: output position passed upstream's in-range test.
            unsafe { write_char(buf, b' ') };
        }
        buf = buf.wrapping_add(1);
    }

    buf
}

/// Active-width specialized hexadecimal spec.
pub(crate) const fn special_hex_spec(size: usize) -> PrintfSpec {
    PrintfSpec {
        flags: SPECIAL | SMALL | ZEROPAD,
        base: 16,
        precision: -1,
        field_width: (2 as c_int).wrapping_add((2 as c_int).wrapping_mul(size as c_int)),
    }
}

/// Upstream `special_hex_number`.
///
/// # Safety
///
/// Standard upstream virtual-end output contract.
#[export_name = "special_hex_number"]
pub(crate) unsafe extern "C" fn special_hex_number(
    buf: *mut c_char,
    end: *mut c_char,
    num: c_ulonglong,
    size: c_int,
) -> *mut c_char {
    // SAFETY: forwarded output contract.
    unsafe { number(buf, end, num, special_hex_spec(size as usize)) }
}

/// Move existing output right and fill the opening with spaces.
///
/// # Safety
///
/// The `[buf,end)` region must be writable under upstream's bounded-output
/// contract.
pub(crate) unsafe extern "C" fn move_right(
    buf: *mut c_char,
    end: *mut c_char,
    len: c_uint,
    spaces: c_uint,
) {
    if !ptr_lt(buf, end) {
        return;
    }
    let size = (end as usize).wrapping_sub(buf as usize);
    if size <= spaces as usize {
        // SAFETY: the whole remaining writable region is bounded by end-buf.
        unsafe {
            bindings::memset(buf.cast::<c_void>(), b' ' as c_int, size);
        }
        return;
    }
    let mut len = len as usize;
    if len != 0 {
        if len > size.wrapping_sub(spaces as usize) {
            len = size.wrapping_sub(spaces as usize);
        }
        // SAFETY: ranges are inside the writable output region; overlapping
        // movement is exactly why upstream uses memmove.
        unsafe {
            bindings::memmove(buf.wrapping_add(spaces as usize).cast::<c_void>(), buf.cast::<c_void>(), len);
        }
    }
    // SAFETY: spaces is smaller than the writable region in this branch.
    unsafe {
        bindings::memset(buf.cast::<c_void>(), b' ' as c_int, spaces as usize);
    }
}

/// Upstream `widen_string` field-width padding.
///
/// # Safety
///
/// Standard upstream virtual-end output contract.  `buf` may be the logical
/// end of an already copied string, including beyond the writable end.
#[export_name = "widen_string"]
pub(crate) unsafe extern "C" fn widen_string(
    buf: *mut c_char,
    n: c_int,
    end: *mut c_char,
    spec: PrintfSpec,
) -> *mut c_char {
    if n >= spec.field_width {
        return buf;
    }
    let mut spaces = spec.field_width.wrapping_sub(n) as c_uint;
    if spec.flags & LEFT == 0 {
        // SAFETY: subtracting n is upstream's logical start-of-string pointer;
        // move_right performs all writable-range checks before touching memory.
        unsafe { move_right(buf.wrapping_sub(n as usize), end, n as c_uint, spaces) };
        return buf.wrapping_add(spaces as usize);
    }
    let mut out = buf;
    while spaces != 0 {
        spaces = spaces.wrapping_sub(1);
        if ptr_lt(out, end) {
            // SAFETY: output position passed upstream's in-range test.
            unsafe { write_char(out, b' ') };
        }
        out = out.wrapping_add(1);
    }
    out
}

/// Format a trusted NUL-terminated string without validating its address.
///
/// # Safety
///
/// `s` must be a valid NUL-terminated string; output follows the upstream
/// virtual-end protocol.
#[export_name = "string_nocheck"]
pub(crate) unsafe extern "C" fn string_nocheck(
    buf: *mut c_char,
    end: *mut c_char,
    s: *const c_char,
    spec: PrintfSpec,
) -> *mut c_char {
    let mut len = 0 as c_int;
    let mut lim = spec.precision as c_int;
    let mut cur = s;
    let mut out = buf;

    loop {
        let old = lim;
        lim = lim.wrapping_sub(1);
        if old == 0 {
            break;
        }
        // SAFETY: caller guarantees a valid NUL-terminated string.  Upstream
        // reads each byte before deciding whether the string ended.
        let c = unsafe { read_char(cur) };
        cur = cur.wrapping_add(1);
        if c == 0 {
            break;
        }
        if ptr_lt(out, end) {
            // SAFETY: output position passed upstream's in-range test.
            unsafe { write_char(out, c) };
        }
        out = out.wrapping_add(1);
        len = len.wrapping_add(1);
    }
    // SAFETY: forwarded output contract.
    unsafe { widen_string(out, len, end, spec) }
}

/// `%pe` error-value formatting in the active `CONFIG_SYMBOLIC_ERRNAME=n`
/// configuration.
///
/// # Safety
///
/// Standard upstream virtual-end output contract.
pub(crate) unsafe extern "C" fn err_ptr(
    buf: *mut c_char,
    end: *mut c_char,
    ptr: *mut c_void,
    spec_in: PrintfSpec,
) -> *mut c_char {
    let err = ptr as isize as c_int;
    let mut spec = spec_in;
    spec.flags |= SIGN;
    spec.base = 10;
    // SAFETY: forwarded output contract.
    unsafe { number(buf, end, err as c_ulonglong, spec) }
}

/// Format one of vsprintf's fixed error-message strings.
///
/// # Safety
///
/// `s` must be a valid static NUL-terminated string.
pub(crate) unsafe extern "C" fn error_string(
    buf: *mut c_char,
    end: *mut c_char,
    s: *const c_char,
    spec_in: PrintfSpec,
) -> *mut c_char {
    let mut spec = spec_in;
    if spec.precision == -1 {
        spec.precision = (2 * core::mem::size_of::<*mut c_void>()) as i16;
    }
    // SAFETY: forwarded valid string/output contracts.
    unsafe { string_nocheck(buf, end, s, spec) }
}

/// Upstream pointer-validation message discriminator.
///
/// # Safety
///
/// `ptr` is inspected as an address only; no memory is dereferenced.
pub(crate) unsafe fn check_pointer_msg(ptr: *const c_void) -> *const c_char {
    if ptr.is_null() {
        return c"(null)".as_ptr().cast::<c_char>();
    }
    let addr = ptr as usize;
    if addr < PAGE_SIZE || addr >= usize::MAX.wrapping_sub(MAX_ERRNO).wrapping_add(1) {
        return c"(efault)".as_ptr().cast::<c_char>();
    }
    core::ptr::null()
}

/// Validate a dereferenceable pointer or format its fixed error string.
///
/// # Safety
///
/// `buf` output contract is upstream's; `ptr` itself is only address-checked.
#[export_name = "check_pointer"]
pub(crate) unsafe extern "C" fn check_pointer(
    buf: *mut *mut c_char,
    end: *mut c_char,
    ptr: *const c_void,
    spec: PrintfSpec,
) -> c_int {
    // SAFETY: pointer is not dereferenced; buf is writable cursor storage
    // supplied by the upstream internal caller.
    unsafe {
        let msg = check_pointer_msg(ptr);
        if !msg.is_null() {
            let pos = core::ptr::read(buf);
            core::ptr::write(buf, error_string(pos, end, msg, spec));
            return -EFAULT;
        }
    }
    0
}

/// Upstream checked `%s` string formatter.
///
/// # Safety
///
/// `s` must satisfy the upstream `%s` readable-string contract after the
/// standard null/invalid-pointer discrimination.
#[export_name = "string"]
pub(crate) unsafe extern "C" fn string(
    buf: *mut c_char,
    end: *mut c_char,
    s: *const c_char,
    spec: PrintfSpec,
) -> *mut c_char {
    let mut pos = buf;
    // SAFETY: pos is local cursor storage and s is only validated here.
    if unsafe { check_pointer(&mut pos, end, s.cast::<c_void>(), spec) } != 0 {
        return pos;
    }
    // SAFETY: validated upstream string/output contracts.
    unsafe { string_nocheck(pos, end, s, spec) }
}

/// Upstream direct pointer-value formatting.
///
/// # Safety
///
/// Standard upstream virtual-end output contract.
pub(crate) unsafe extern "C" fn pointer_string(
    buf: *mut c_char,
    end: *mut c_char,
    ptr: *const c_void,
    spec_in: PrintfSpec,
) -> *mut c_char {
    let mut spec = spec_in;
    spec.base = 16;
    spec.flags |= SMALL;
    if spec.field_width == -1 {
        spec.field_width = 2 * core::mem::size_of::<*const c_void>() as c_int;
        spec.flags |= ZEROPAD;
    }
    // SAFETY: forwarded output contract.
    unsafe { number(buf, end, ptr as c_ulonglong, spec) }
}

/// Upstream clamped field-width assignment.
pub(crate) fn set_field_width(spec: *mut PrintfSpec, width: c_int) {
    let clamped = width.clamp(-FIELD_WIDTH_MAX, FIELD_WIDTH_MAX);
    // SAFETY: caller supplies valid spec storage in the format parser.
    unsafe { core::ptr::write_unaligned(core::ptr::addr_of_mut!((*spec).field_width), clamped) };
}

/// Upstream clamped precision assignment.
pub(crate) fn set_precision(spec: *mut PrintfSpec, prec: c_int) {
    let clamped = prec.clamp(0, PRECISION_MAX) as i16;
    // SAFETY: caller supplies valid spec storage in the format parser.
    unsafe { core::ptr::write_unaligned(core::ptr::addr_of_mut!((*spec).precision), clamped) };
}

/// Construct upstream's sparse printf flag lookup table.
const fn make_spec_flag_array() -> [u8; 17] {
    let mut table = [0u8; 17];
    table[(b' ' - 32) as usize] = SPACE;
    table[(b'#' - 32) as usize] = SPECIAL;
    table[(b'+' - 32) as usize] = PLUS;
    table[(b'-' - 32) as usize] = LEFT;
    table[(b'0' - 32) as usize] = ZEROPAD;
    table
}

/// Upstream `spec_flag.spec_flag_array`, retained as the same explicit lookup
/// object rather than compressed into a compiler-only match.
#[export_name = "spec_flag.spec_flag_array"]
#[allow(non_upper_case_globals)]
static spec_flag_array: [u8; 17] = make_spec_flag_array();

/// Flag-byte lookup for printf format flags.
#[inline(always)]
fn spec_flag(c: u8) -> u8 {
    let c = c.wrapping_sub(32);
    if c < spec_flag_array.len() as u8 {
        // SAFETY: the wrapping unsigned-byte index is explicitly bounded by the
        // upstream seventeen-entry table length immediately above.  A raw read
        // avoids a Rust bounds-panic path absent from C.
        unsafe { core::ptr::read(spec_flag_array.as_ptr().add(c as usize)) }
    } else {
        0
    }
}

/// Decode one printf token, upstream `format_decode`.
///
/// # Safety
///
/// `fmt.str` must be a valid NUL-terminated format-string position and `spec`
/// must be valid parser state storage.
#[export_name = "format_decode"]
pub(crate) unsafe extern "C" fn format_decode(fmt_in: FmtCursor, spec: *mut PrintfSpec) -> FmtCursor {
    let mut fmt = fmt_in;
    let start = fmt.str;

    if fmt.state == FormatState::Width as u8 {
        // SAFETY: spec is valid parser state.
        unsafe {
            let width = core::ptr::read_unaligned(core::ptr::addr_of!((*spec).field_width));
            if width < 0 {
                core::ptr::write_unaligned(core::ptr::addr_of_mut!((*spec).field_width), width.wrapping_neg());
                let flags = core::ptr::read_unaligned(core::ptr::addr_of!((*spec).flags)) | LEFT;
                core::ptr::write_unaligned(core::ptr::addr_of_mut!((*spec).flags), flags);
            }
        }
        fmt.state = FormatState::None as u8;
        // SAFETY: same live parser state contract.
        return unsafe { format_decode_precision(fmt, spec) };
    }

    if fmt.state == FormatState::Precision as u8 {
        // SAFETY: spec is valid parser state.
        unsafe {
            let precision = core::ptr::read_unaligned(core::ptr::addr_of!((*spec).precision));
            if precision < 0 {
                core::ptr::write_unaligned(core::ptr::addr_of_mut!((*spec).precision), 0i16);
            }
        }
        fmt.state = FormatState::None as u8;
        // SAFETY: same live parser state contract.
        return unsafe { format_decode_qualifier(fmt, spec) };
    }

    fmt.state = FormatState::None as u8;
    // SAFETY: format string is NUL terminated by caller contract.
    unsafe {
        while read_char(fmt.str) != 0 && read_char(fmt.str) != b'%' {
            fmt.str = fmt.str.wrapping_add(1);
        }
    }

    // SAFETY: one-byte format read under the caller contract.
    if fmt.str != start || unsafe { read_char(fmt.str) } == 0 {
        return fmt;
    }

    // Process flags; the first iteration also skips the percent byte.
    // SAFETY: spec is valid parser state.
    unsafe {
        core::ptr::write_unaligned(core::ptr::addr_of_mut!((*spec).flags), 0u8);
        loop {
            fmt.str = fmt.str.wrapping_add(1);
            let flag = spec_flag(read_char(fmt.str));
            let old = core::ptr::read_unaligned(core::ptr::addr_of!((*spec).flags));
            core::ptr::write_unaligned(core::ptr::addr_of_mut!((*spec).flags), old | flag);
            if flag == 0 {
                break;
            }
        }
        core::ptr::write_unaligned(core::ptr::addr_of_mut!((*spec).field_width), -1);
        if isdigit(read_char(fmt.str)) {
            let width = skip_atoi(&mut fmt.str);
            set_field_width(spec, width);
        } else if read_char(fmt.str) == b'*' {
            fmt.state = FormatState::Width as u8;
            fmt.str = fmt.str.wrapping_add(1);
            return fmt;
        }
    }

    // SAFETY: same live parser state contract.
    unsafe { format_decode_precision(fmt, spec) }
}

/// Decode the precision portion after width processing.
///
/// # Safety
///
/// Same parser-state contract as [`format_decode`].
unsafe fn format_decode_precision(mut fmt: FmtCursor, spec: *mut PrintfSpec) -> FmtCursor {
    // SAFETY: spec and format-string pointers satisfy parser contracts.
    unsafe {
        core::ptr::write_unaligned(core::ptr::addr_of_mut!((*spec).precision), -1i16);
        if read_char(fmt.str) == b'.' {
            fmt.str = fmt.str.wrapping_add(1);
            if isdigit(read_char(fmt.str)) {
                let precision = skip_atoi(&mut fmt.str);
                set_precision(spec, precision);
            } else if read_char(fmt.str) == b'*' {
                fmt.state = FormatState::Precision as u8;
                fmt.str = fmt.str.wrapping_add(1);
                return fmt;
            }
        }
    }
    // SAFETY: same live parser state contract.
    unsafe { format_decode_qualifier(fmt, spec) }
}

/// Upstream `struct format_state` lookup row.
#[repr(C)]
#[derive(Clone, Copy)]
struct FormatStateRow {
    state: u8,
    size: u8,
    flags_or_double_size: u8,
    base: u8,
}

impl FormatStateRow {
    const ZERO: Self = Self {
        state: 0,
        size: 0,
        flags_or_double_size: 0,
        base: 0,
    };
}

/// Construct upstream's sparse 256-entry format-state lookup table.
const fn make_lookup_state() -> [FormatStateRow; 256] {
    let mut table = [FormatStateRow::ZERO; 256];

    // Length qualifiers.  x86-64 LP64 makes long, long long, size_t, and
    // ptrdiff_t all eight bytes, exactly as in the active oracle object.
    table[b'l' as usize] = FormatStateRow { state: 0, size: 8, flags_or_double_size: 8, base: 0 };
    table[b'L' as usize] = FormatStateRow { state: 0, size: 8, flags_or_double_size: 0, base: 0 };
    table[b'h' as usize] = FormatStateRow { state: 0, size: 2, flags_or_double_size: 1, base: 0 };
    table[b'H' as usize] = FormatStateRow { state: 0, size: 1, flags_or_double_size: 0, base: 0 };
    table[b'z' as usize] = FormatStateRow { state: 0, size: 8, flags_or_double_size: 0, base: 0 };
    table[b't' as usize] = FormatStateRow { state: 0, size: 8, flags_or_double_size: 0, base: 0 };

    // Non-numeric formats.
    table[b'c' as usize] = FormatStateRow { state: FormatState::Char as u8, size: 0, flags_or_double_size: 0, base: 0 };
    table[b's' as usize] = FormatStateRow { state: FormatState::Str as u8, size: 0, flags_or_double_size: 0, base: 0 };
    table[b'p' as usize] = FormatStateRow { state: FormatState::Ptr as u8, size: 0, flags_or_double_size: 0, base: 0 };
    table[b'%' as usize] = FormatStateRow { state: FormatState::PercentChar as u8, size: 0, flags_or_double_size: 0, base: 0 };

    // Numeric formats.
    table[b'o' as usize] = FormatStateRow { state: FormatState::Num as u8, size: 0, flags_or_double_size: 0, base: 8 };
    table[b'x' as usize] = FormatStateRow { state: FormatState::Num as u8, size: 0, flags_or_double_size: SMALL, base: 16 };
    table[b'X' as usize] = FormatStateRow { state: FormatState::Num as u8, size: 0, flags_or_double_size: 0, base: 16 };
    table[b'd' as usize] = FormatStateRow { state: FormatState::Num as u8, size: 0, flags_or_double_size: SIGN, base: 10 };
    table[b'i' as usize] = FormatStateRow { state: FormatState::Num as u8, size: 0, flags_or_double_size: SIGN, base: 10 };
    table[b'u' as usize] = FormatStateRow { state: FormatState::Num as u8, size: 0, flags_or_double_size: 0, base: 10 };
    table
}

/// Upstream `format_decode.lookup_state`, retained as the same explicit
/// 256-entry lookup object rather than compressed into a compiler-only match.
#[export_name = "format_decode.lookup_state"]
#[allow(non_upper_case_globals)]
static lookup_state: [FormatStateRow; 256] = make_lookup_state();

/// Read one lookup row.
#[inline(always)]
fn lookup_state_row(c: u8) -> FormatStateRow {
    // SAFETY: u8 is exactly the upstream table index domain 0..=255, so the
    // row is always in bounds.  A raw read avoids a Rust bounds-panic path
    // absent from C.
    unsafe { core::ptr::read(lookup_state.as_ptr().add(c as usize)) }
}

/// Decode the length qualifier and conversion byte.
///
/// # Safety
///
/// Same parser-state contract as [`format_decode`].
unsafe fn format_decode_qualifier(mut fmt: FmtCursor, spec: *mut PrintfSpec) -> FmtCursor {
    // SAFETY: format string and spec satisfy parser contracts.
    unsafe {
        core::ptr::write_unaligned(core::ptr::addr_of_mut!((*spec).base), 10u8);
        fmt.state = FormatState::Num as u8;
        fmt.size = core::mem::size_of::<c_int>() as u8;

        let c0 = read_char(fmt.str);
        let mut row = lookup_state_row(c0);
        if row.size != 0 {
            fmt.size = row.size;
            fmt.str = fmt.str.wrapping_add(1);
            if row.flags_or_double_size != 0 && c0 == read_char(fmt.str) {
                fmt.size = row.flags_or_double_size;
                fmt.str = fmt.str.wrapping_add(1);
            }
            row = lookup_state_row(read_char(fmt.str));
        }
        if row.state != 0 {
            if row.base != 0 {
                core::ptr::write_unaligned(core::ptr::addr_of_mut!((*spec).base), row.base);
            }
            let flags = core::ptr::read_unaligned(core::ptr::addr_of!((*spec).flags)) | row.flags_or_double_size;
            core::ptr::write_unaligned(core::ptr::addr_of_mut!((*spec).flags), flags);
            fmt.state = row.state;
            fmt.str = fmt.str.wrapping_add(1);
            return fmt;
        }
    }

    fmt.state = FormatState::Invalid as u8;
    fmt
}

/// Turn a 1/2/4-byte variadic integer into upstream's 64-bit numeric domain.
#[inline(always)]
pub(crate) fn convert_num_spec(val: c_uint, size: usize, spec: PrintfSpec) -> c_ulonglong {
    let shift = 32u32.wrapping_sub((size as u32).wrapping_mul(8));
    let shifted = val.wrapping_shl(shift);
    if spec.flags & SIGN == 0 {
        (shifted.wrapping_shr(shift)) as c_ulonglong
    } else {
        ((shifted as i32).wrapping_shr(shift)) as i64 as c_ulonglong
    }
}

/// Format a string into a bounded buffer.
///
/// # Safety
///
/// Upstream printf ABI contract.  `buf` is writable for `size` bytes when
/// `size` is nonzero, `fmt` is a valid format string, and the variable
/// arguments match it.
#[no_mangle]
pub(crate) unsafe extern "C" fn vsnprintf(
    buf: *mut c_char,
    size: usize,
    fmt_str: *const c_char,
    mut args: VaList<'_>,
) -> c_int {
    let mut spec = PrintfSpec::new();
    let mut fmt = FmtCursor::new(fmt_str);
    let mut str_pos = buf;
    let mut size = size;
    let mut end = buf.wrapping_add(size);

    if size > INT_MAX as usize {
        return 0;
    }

    if (end as usize) < (buf as usize) {
        end = usize::MAX as *mut c_char;
        size = (end as usize).wrapping_sub(buf as usize);
    }

    // SAFETY: fmt is a valid NUL-terminated string under the caller contract.
    while unsafe { read_char(fmt.str) } != 0 {
        let old_fmt = fmt.str;
        // SAFETY: parser state storage is live for the entire function.
        fmt = unsafe { format_decode(fmt, &mut spec) };

        match fmt.state {
            x if x == FormatState::None as u8 => {
                let read = ptr_distance(fmt.str, old_fmt) as c_int;
                if ptr_lt(str_pos, end) {
                    let mut copy = read as isize;
                    let avail = ptr_distance(end, str_pos);
                    if copy > avail {
                        copy = avail;
                    }
                    // SAFETY: copy is bounded by both the literal token and
                    // writable output range under the upstream contract.
                    unsafe {
                        bindings::memcpy(
                            str_pos.cast::<c_void>(),
                            old_fmt.cast::<c_void>(),
                            copy as usize,
                        );
                    }
                }
                str_pos = str_pos.wrapping_add(read as usize);
                continue;
            }
            x if x == FormatState::Num as u8 => {
                let num: c_ulonglong;
                if fmt.size as usize > core::mem::size_of::<c_int>() {
                    // SAFETY: the format contract supplies a long-long-width
                    // variadic integer for this conversion.
                    num = unsafe { args.next_arg::<c_longlong>() } as c_ulonglong;
                } else {
                    // SAFETY: the format contract supplies an int-width
                    // variadic integer for this conversion.
                    let val = unsafe { args.next_arg::<c_int>() } as c_uint;
                    num = convert_num_spec(val, fmt.size as usize, spec);
                }
                // SAFETY: output virtual-end contract is maintained here.
                str_pos = unsafe { number(str_pos, end, num, spec) };
                continue;
            }
            x if x == FormatState::Width as u8 => {
                // SAFETY: '*' width consumes one int according to the format ABI.
                let width = unsafe { args.next_arg::<c_int>() };
                set_field_width(&mut spec, width);
                continue;
            }
            x if x == FormatState::Precision as u8 => {
                // SAFETY: '.*' precision consumes one int according to ABI.
                let precision = unsafe { args.next_arg::<c_int>() };
                set_precision(&mut spec, precision);
                continue;
            }
            x if x == FormatState::Char as u8 => {
                if spec.flags & LEFT == 0 {
                    loop {
                        spec.field_width = spec.field_width.wrapping_sub(1);
                        if spec.field_width <= 0 {
                            break;
                        }
                        if ptr_lt(str_pos, end) {
                            // SAFETY: output position passed in-range test.
                            unsafe { write_char(str_pos, b' ') };
                        }
                        str_pos = str_pos.wrapping_add(1);
                    }
                }
                // SAFETY: %c consumes one promoted int according to the C ABI.
                let c = unsafe { args.next_arg::<c_int>() } as u8;
                if ptr_lt(str_pos, end) {
                    // SAFETY: output position passed in-range test.
                    unsafe { write_char(str_pos, c) };
                }
                str_pos = str_pos.wrapping_add(1);
                loop {
                    spec.field_width = spec.field_width.wrapping_sub(1);
                    if spec.field_width <= 0 {
                        break;
                    }
                    if ptr_lt(str_pos, end) {
                        // SAFETY: output position passed in-range test.
                        unsafe { write_char(str_pos, b' ') };
                    }
                    str_pos = str_pos.wrapping_add(1);
                }
                continue;
            }
            x if x == FormatState::Str as u8 => {
                // SAFETY: %s consumes one character pointer according to ABI.
                let s = unsafe { args.next_arg::<*mut c_char>() };
                // SAFETY: validated string/output contracts are upstream's.
                str_pos = unsafe { string(str_pos, end, s, spec) };
                continue;
            }
            x if x == FormatState::Ptr as u8 => {
                // SAFETY: %p consumes one pointer according to ABI.
                let ptr = unsafe { args.next_arg::<*mut c_void>() };
                // SAFETY: pointer formatter receives the same output contract.
                str_pos = unsafe { pointer(fmt.str, str_pos, end, ptr, spec) };
                // SAFETY: one-byte suffix reads are within the NUL-terminated
                // format string and isalnum uses the byte ctype domain.
                unsafe {
                    while isalnum(read_char(fmt.str)) {
                        fmt.str = fmt.str.wrapping_add(1);
                    }
                }
                continue;
            }
            x if x == FormatState::PercentChar as u8 => {
                if ptr_lt(str_pos, end) {
                    // SAFETY: output position passed in-range test.
                    unsafe { write_char(str_pos, b'%') };
                }
                str_pos = str_pos.wrapping_add(1);
                continue;
            }
            _ => break,
        }
    }

    if size > 0 {
        if ptr_lt(str_pos, end) {
            // SAFETY: output position passed in-range test.
            unsafe { write_char(str_pos, 0) };
        } else {
            // SAFETY: end-1 is inside the caller's positive-size output buffer
            // exactly as upstream's truncation terminator.
            unsafe { write_char(end.wrapping_sub(1), 0) };
        }
    }

    let ret_size = ptr_distance(str_pos, buf) as usize;
    if ret_size > INT_MAX as usize {
        return INT_MAX;
    }
    ret_size as c_int
}

/// Format a string and return the length actually written.
///
/// # Safety
///
/// Upstream vscnprintf ABI contract.
#[no_mangle]
pub(crate) unsafe extern "C" fn vscnprintf(
    buf: *mut c_char,
    size: usize,
    fmt: *const c_char,
    args: VaList<'_>,
) -> c_int {
    if size == 0 {
        return 0;
    }
    // SAFETY: forwarded upstream contract.
    let i = unsafe { vsnprintf(buf, size, fmt, args) };
    if (i as usize) < size {
        return i;
    }
    size.wrapping_sub(1) as c_int
}

/// Format a string into a bounded buffer using variadic arguments.
///
/// # Safety
///
/// Caller must supply arguments exactly matching `fmt`, as in C.
#[no_mangle]
pub(crate) unsafe extern "C" fn snprintf(
    buf: *mut c_char,
    size: usize,
    fmt: *const c_char,
    args: ...
) -> c_int {
    // SAFETY: Rust's VaList is ABI-compatible with the x86-64 kernel va_list;
    // forwarding it consumes the same arguments as upstream va_start/va_end.
    unsafe { vsnprintf(buf, size, fmt, args) }
}

/// Format a bounded string and return the written length.
///
/// # Safety
///
/// Caller must supply arguments exactly matching `fmt`, as in C.
#[no_mangle]
pub(crate) unsafe extern "C" fn scnprintf(
    buf: *mut c_char,
    size: usize,
    fmt: *const c_char,
    args: ...
) -> c_int {
    // SAFETY: forwarded ABI-compatible variadic cursor.
    unsafe { vscnprintf(buf, size, fmt, args) }
}

/// Format into an unbounded caller buffer.
///
/// # Safety
///
/// `buf` must have enough writable storage for the complete formatted output,
/// exactly as upstream vsprintf.
#[no_mangle]
pub(crate) unsafe extern "C" fn vsprintf(
    buf: *mut c_char,
    fmt: *const c_char,
    args: VaList<'_>,
) -> c_int {
    // SAFETY: forwarded upstream contract.
    unsafe { vsnprintf(buf, INT_MAX as usize, fmt, args) }
}

/// Format into an unbounded caller buffer using variadic arguments.
///
/// # Safety
///
/// `buf` must have enough writable storage for the complete formatted output
/// and the variadic arguments must match `fmt`.
#[no_mangle]
pub(crate) unsafe extern "C" fn sprintf(
    buf: *mut c_char,
    fmt: *const c_char,
    args: ...
) -> c_int {
    // SAFETY: forwarded ABI-compatible variadic cursor.
    unsafe { vsnprintf(buf, INT_MAX as usize, fmt, args) }
}
