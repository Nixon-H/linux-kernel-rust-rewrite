// SPDX-License-Identifier: GPL-2.0
//! Batch 0182 foundation — lib/vsprintf.c transcription (printf+scanf
//! engine). Linux 7.3.7 upstream, exact semantics.
//!
//! FOUNDATION DRAFT: parsers and decimal-conversion machinery. The file
//! is dependency-ordered upstream; transcription follows file order.

#![allow(dead_code)]

use kernel::bindings;
use kernel::prelude::*;
use kernel::ffi::{c_char, c_void};

// ---------------------------------------------------------------------------
// extern declarations — migrated kstrtox exports + bindgen symbols
// ---------------------------------------------------------------------------

#[allow(improper_ctypes)]
unsafe extern "C" {
    fn _parse_integer_fixup_radix(s: *const c_char, base: *mut u32) -> *const c_char;
    fn _parse_integer_limit(s: *const c_char, base: u32, res: *mut u64, max_chars: usize, init: u64) -> u32;
}

const KSTRTOX_OVERFLOW: u32 = 1 << 31;

/// `simple_strntoull` — exact transcription including the FIXME comment
/// semantics: cp advances by digits-count masked of the overflow bit.
unsafe fn simple_strntoull(
    startp: *const c_char,
    endp: *mut *mut c_char,
    base: u32,
    max_chars: usize,
) -> u64 {
    unsafe {
        let mut base = base;
        let mut result: u64 = 0;
        let mut cp = _parse_integer_fixup_radix(startp, &mut base);
        let prefix_chars = cp as usize - startp as usize;
        if prefix_chars < max_chars {
            let rv = _parse_integer_limit(cp, base, &mut result, max_chars - prefix_chars, 0);
            // FIXME upstream: advance by the digit count with the overflow
            // bit masked off exactly as written
            cp = cp.add((rv & !KSTRTOX_OVERFLOW) as usize);
        } else {
            // Field too short for prefix + digit, skip over without converting
            cp = startp.add(max_chars);
        }

        if !endp.is_null() {
            *endp = cp as *mut c_char;
        }

        result
    }
}

/// `simple_strtoull` — exact: simple_strntoull with INT_MAX. noinline
/// upstream — the export boundary is what matters here.
#[export]
#[inline(never)]
pub unsafe extern "C" fn simple_strtoull(
    cp: *const c_char,
    endp: *mut *mut c_char,
    base: kernel::ffi::c_uint,
) -> kernel::ffi::c_ulonglong {
    unsafe { simple_strntoull(cp, endp, base, i32::MAX as usize) }
}

/// `simple_strtoul` — exact: truncation to unsigned long of the ull result.
#[export]
#[inline(never)]
pub unsafe extern "C" fn simple_strtoul(
    cp: *const c_char,
    endp: *mut *mut c_char,
    base: kernel::ffi::c_uint,
) -> kernel::ffi::c_ulong {
    unsafe { simple_strtoull(cp, endp, base) as kernel::ffi::c_ulong }
}

/// `simple_strtol` — exact: minus-sign branch then unsigned conversion.
#[export]
#[inline(never)]
pub unsafe extern "C" fn simple_strtol(
    cp: *const c_char,
    endp: *mut *mut c_char,
    base: kernel::ffi::c_uint,
) -> kernel::ffi::c_long {
    unsafe {
        if *cp == b'-' {
            return (simple_strtoul(cp.add(1), endp, base) as isize).wrapping_neg() as kernel::ffi::c_long;
        }
        simple_strtoul(cp, endp, base) as kernel::ffi::c_long
    }
}

/// `simple_strntoll` — exact: the documented max_chars edge semantics.
unsafe fn simple_strntoll(
    cp: *const c_char,
    endp: *mut *mut c_char,
    base: u32,
    max_chars: usize,
) -> i64 {
    unsafe {
        // upstream comment verbatim: simple_strntoull() safely handles
        // receiving max_chars==0 in the case cp[0] == '-' && max_chars == 1.
        // If max_chars == 0 we can drop through and pass it to
        // simple_strntoull() and the content of *cp is irrelevant.
        if *cp == b'-' && max_chars > 0 {
            return ((simple_strntoull(cp.add(1), endp, base, max_chars - 1) as i64).wrapping_neg()) as kernel::ffi::c_longlong;
        }
        simple_strntoull(cp, endp, base, max_chars) as kernel::ffi::c_longlong
    }
}

/// `simple_strtoll` — exact: simple_strntoll with INT_MAX.
#[export]
#[inline(never)]
pub unsafe extern "C" fn simple_strtoll(
    cp: *const c_char,
    endp: *mut *mut c_char,
    base: kernel::ffi::c_uint,
) -> kernel::ffi::c_longlong {
    unsafe { simple_strntoll(cp, endp, base, i32::MAX as usize) }
}

/// `skip_atoi` — exact: decimal scan advancing the string pointer.
#[inline(always)]
unsafe fn skip_atoi(s: *mut *const c_char) -> i32 {
    unsafe {
        let mut i: i32 = 0;
        // upstream do-while: the first character is consumed unconditionally
        // (caller guarantees a digit), then the loop continues while isdigit
        loop {
            let c = **s as u8;
            i = i.wrapping_mul(10).wrapping_add((c as i32).wrapping_sub(b'0' as i32));
            *s = (*s).add(1);
            let n = **s as u8;
            if !(b'0'..=b'9').contains(&n) {
                break;
            }
        }
        i
    }
}

// ---------------------------------------------------------------------------
// put_dec decimal-conversion machinery (upstream lines 214-417)
// x86-64 branch: BITS_PER_LONG == 64 && BITS_PER_LONG_LONG == 64
// ---------------------------------------------------------------------------

/// `decpair` — digit pairs as little-endian ASCII u16. On x86-64
/// cpu_to_le16 is the identity: low byte = units ASCII, high byte = tens.
const fn decpair_entry(x: u16) -> u16 {
    ((x % 10) | ((x / 10) << 8)) + 0x3030
}

static DECPAIR: [u16; 100] = {
    let mut t = [0u16; 100];
    let mut i = 0;
    while i < 100 {
        t[i] = decpair_entry(i as u16);
        i += 1;
    }
    t
};

#[inline(always)]
unsafe fn write_decpair(buf: *mut c_char, idx: u32) {
    unsafe {
        core::ptr::write_unaligned(buf as *mut u16, DECPAIR[idx as usize]);
    }
}

/// `put_dec_trunc8` — exact transcription of the goto cascade as nested
/// conditional flow. Write order and arithmetic exact. Caller contract:
/// 1 <= r < 10^8 (prints a single '0' even if r == 0 per upstream comment).
unsafe fn put_dec_trunc8(buf: *mut c_char, mut r: u32) -> *mut c_char {
    unsafe {
        let mut buf = buf;
        if r >= 100 {
            let q1 = ((r as u64 * 0x28f5c29u64) >> 32) as u32;
            write_decpair(buf, r - 100 * q1);
            buf = buf.add(2);

            if q1 >= 100 {
                let r2 = ((q1 as u64 * 0x28f5c29u64) >> 32) as u32;
                write_decpair(buf, q1 - 100 * r2);
                buf = buf.add(2);

                if r2 >= 100 {
                    let q3 = (r2 * 0x147b) >> 19;
                    write_decpair(buf, r2 - 100 * q3);
                    buf = buf.add(2);
                    r = q3;
                } else {
                    r = r2;
                }
            } else {
                r = q1;
            }
        }
        // out_r: 1 <= r < 100
        write_decpair(buf, r);
        buf = buf.add(if r < 10 { 1 } else { 2 });
        buf
    }
}

/// `put_dec_full8` — exact: four unconditional pair writes, 0 <= r < 10^8.
unsafe fn put_dec_full8(buf: *mut c_char, r: u32) -> *mut c_char {
    unsafe {
        let mut buf = buf;
        let q = ((r as u64 * 0x28f5c29u64) >> 32) as u32;
        write_decpair(buf, r - 100 * q);
        buf = buf.add(2);

        let r2 = ((q as u64 * 0x28f5c29u64) >> 32) as u32;
        write_decpair(buf, q - 100 * r2);
        buf = buf.add(2);

        let q3 = (r2 * 0x147b) >> 19;
        write_decpair(buf, r2 - 100 * q3);
        buf = buf.add(2);

        write_decpair(buf, q3);
        buf = buf.add(2);
        buf
    }
}

/// `do_div` semantics on the x86-64 branch: in-place divide returning
/// remainder.
#[inline(always)]
fn do_div(n: &mut u64, base: u64) -> u64 {
    let rem = *n % base;
    *n /= base;
    rem
}

/// `put_dec` — exact x86-64 branch.
unsafe fn put_dec(buf: *mut c_char, mut n: u64) -> *mut c_char {
    unsafe {
        let mut buf = buf;
        if n >= 100 * 1000 * 1000 {
            let rem = do_div(&mut n, 100 * 1000 * 1000);
            buf = put_dec_full8(buf, rem as u32);
        }
        if n >= 100 * 1000 * 1000 {
            let rem = do_div(&mut n, 100 * 1000 * 1000);
            buf = put_dec_full8(buf, rem as u32);
        }
        put_dec_trunc8(buf, n as u32)
    }
}

/// `num_to_str` — exact including the num <= 9 special case, size/width
/// overflow returns, space-padding loop, and reversed copy.
#[export]
#[inline(never)]
pub unsafe extern "C" fn num_to_str(
    buf: *mut c_char,
    size: i32,
    num: u64,
    width: u32,
) -> i32 {
    unsafe {
        let mut tmp = [0u8; 24];
        let tmp_ptr = tmp.as_mut_ptr() as *mut c_char;

        let len: usize;
        if num <= 9 {
            tmp[0] = b'0' + num as u8;
            len = 1;
        } else {
            len = put_dec(tmp_ptr, num) as usize - tmp_ptr as usize;
        }

        // exact C usual-conversion semantics: `len > size` compares int vs
        // int (signed); `width > size` compares unsigned vs int — size
        // bit-converts to unsigned, so negative size becomes huge positive
        if len as i32 > size || width > size as u32 {
            return 0;
        }

        let mut width = width as usize;
        if width > len {
            width -= len;
            let mut idx = 0;
            while idx < width {
                *buf.add(idx) = b' ' as c_char;
                idx += 1;
            }
        } else {
            width = 0;
        }

        let mut idx = 0;
        while idx < len {
            *buf.add(idx + width) = tmp[len - idx - 1] as c_char;
            idx += 1;
        }

        (len + width) as i32
    }
}

// ---------------------------------------------------------------------------
// printf_spec, format flags, number() core (upstream 419-585)
// ---------------------------------------------------------------------------

// format flags — exact upstream values with semantic constraints noted
pub(crate) const SIGN: u8 = 1; // unsigned/signed
pub(crate) const LEFT: u8 = 2; // left justified
pub(crate) const PLUS: u8 = 4; // show plus
pub(crate) const SPACE: u8 = 8; // space if plus
pub(crate) const ZEROPAD: u8 = 16; // pad with zero, must be 16 == '0' - ' '
pub(crate) const SMALL: u8 = 32; // lowercase hex (must be 32 == 0x20)
pub(crate) const SPECIAL: u8 = 64; // prefix hex "0x", octal "0"

const _: () = assert!(ZEROPAD == b'0' - b' ');
const _: () = assert!(SMALL == (b'a' ^ b'A'));

pub(crate) const FIELD_WIDTH_MAX: i32 = (1 << 23) - 1;
pub(crate) const PRECISION_MAX: i32 = (1 << 15) - 1;

/// `struct printf_spec` — exact upstream packed layout, static_assert
/// size 8. Fields are copied to locals at use sites per upstream practice;
/// packed-field references are never materialized.
#[repr(C, packed)]
#[derive(Copy, Clone)]
pub(crate) struct PrintfSpec {
    pub(crate) flags: u8,   // flags to number()
    pub(crate) base: u8,    // number base, 8, 10 or 16 only
    pub(crate) precision: i16, // # of digits/chars
    pub(crate) field_width: i32, // width of output field
}
const _: () = assert!(core::mem::size_of::<PrintfSpec>() == 8);

#[allow(improper_ctypes)]
unsafe extern "C" {
    /// Uppercase hex digit table — migration-defined in hexdump_rust.rs
    /// (no_mangle exact type); bindgen declares the incomplete-array form
    /// which Rust cannot index — declared here with the exact object type.
    static hex_asc_upper: [u8; 17];
}

/// `number` — the formatting core, exact transcription. All padding loops
/// preserve the upstream pre-decrement iteration (off-by-one semantics
/// included: `--field_width >= 0` iterates field_width+1 decrements worth
/// of body executions only while the pre-decremented value stays >= 0).
unsafe fn number(buf: *mut c_char, end: *mut c_char, mut num: u64, spec: PrintfSpec) -> *mut c_char {
    unsafe {
        // put_dec requires 2-byte alignment of the buffer
        let mut tmp = [0u8; 24];
        let locase: u8;
        let mut sign: u8 = 0;
        let need_pfx = (spec.flags & SPECIAL) != 0 && spec.base != 10;
        let mut i: i32;
        let is_zero = num == 0;
        let mut field_width: i32 = spec.field_width;
        let mut precision: i32 = spec.precision as i32;

        // locase = 0 or 0x20. ORing digits or letters with 'locase'
        // produces same digits or (maybe lowercased) letters
        locase = spec.flags & SMALL;
        let mut flags = spec.flags;
        if flags & LEFT != 0 {
            flags &= !ZEROPAD;
        }
        if flags & SIGN != 0 {
            if (num as i64) < 0 {
                sign = b'-';
                num = (num as i64).wrapping_neg() as u64;
                field_width -= 1;
            } else if flags & PLUS != 0 {
                sign = b'+';
                field_width -= 1;
            } else if flags & SPACE != 0 {
                sign = b' ';
                field_width -= 1;
            }
        }
        if need_pfx {
            if spec.base == 16 {
                field_width -= 2;
            } else if !is_zero {
                field_width -= 1;
            }
        }

        // generate full string in tmp[], in reverse order
        i = 0;
        let hex_base = hex_asc_upper.as_ptr();
        if num < spec.base as u64 {
            tmp[i as usize] = *hex_base.add(num as usize) | locase;
            i += 1;
        } else if spec.base != 10 {
            // 8 or 16
            let mask = (spec.base as u64) - 1;
            let shift = if spec.base == 16 { 4 } else { 3 };
            loop {
                tmp[i as usize] = *hex_base.add((num as u8 & mask as u8) as usize) | locase;
                i += 1;
                num >>= shift;
                if num == 0 {
                    break;
                }
            }
        } else {
            // base 10
            let tmp_ptr = tmp.as_mut_ptr() as *mut c_char;
            i = (put_dec(tmp_ptr, num) as usize - tmp_ptr as usize) as i32;
        }

        // printing 100 using %2d gives "100", not "00"
        if i > precision {
            precision = i;
        }
        // leading space padding
        field_width -= precision;
        let mut buf = buf;
        if flags & (ZEROPAD | LEFT) == 0 {
            loop {
                field_width -= 1;
                if field_width < 0 {
                    break;
                }
                if buf < end {
                    *buf = b' ' as c_char;
                }
                buf = buf.add(1);
            }
        }
        // sign
        if sign != 0 {
            if buf < end {
                *buf = sign as c_char;
            }
            buf = buf.add(1);
        }
        // "0x" / "0" prefix
        if need_pfx {
            if spec.base == 16 || !is_zero {
                if buf < end {
                    *buf = b'0' as c_char;
                }
                buf = buf.add(1);
            }
            if spec.base == 16 {
                if buf < end {
                    *buf = (b'X' | locase) as c_char;
                }
                buf = buf.add(1);
            }
        }
        // zero or space padding
        if flags & LEFT == 0 {
            let c = (b' ' + (flags & ZEROPAD)) as c_char;
            loop {
                field_width -= 1;
                if field_width < 0 {
                    break;
                }
                if buf < end {
                    *buf = c;
                }
                buf = buf.add(1);
            }
        }
        // hmm even more zero padding?
        loop {
            precision -= 1;
            if i > precision {
                break;
            }
            if buf < end {
                *buf = b'0' as c_char;
            }
            buf = buf.add(1);
        }
        // actual digits of result
        loop {
            i -= 1;
            if i < 0 {
                break;
            }
            if buf < end {
                *buf = tmp[i as usize] as c_char;
            }
            buf = buf.add(1);
        }
        // trailing space padding
        loop {
            field_width -= 1;
            if field_width < 0 {
                break;
            }
            if buf < end {
                *buf = b' ' as c_char;
            }
            buf = buf.add(1);
        }

        buf
    }
}

// ---------------------------------------------------------------------------
// move_right / widen_string / string family (upstream 593-720)
// ---------------------------------------------------------------------------

#[allow(improper_ctypes)]
unsafe extern "C" {
    fn memset(s: *mut c_void, c: i32, n: usize) -> *mut c_void;
    fn memmove(dest: *mut c_void, src: *const c_void, count: usize) -> *mut c_void;
    fn errname(err: i32) -> *const c_char;
}

/// `move_right` — exact: nowhere-to-put guard, size<=spaces fill,
/// len clamp, memmove, space fill.
unsafe fn move_right(buf: *mut c_char, end: *mut c_char, len: u32, spaces: u32) {
    unsafe {
        if buf >= end {
            // nowhere to put anything
            return;
        }
        let size = end as usize - buf as usize;
        if size <= spaces as usize {
            memset(buf as *mut c_void, b' ' as i32, size);
            return;
        }
        let mut len = len as usize;
        if len != 0 {
            if len > size - spaces as usize {
                len = size - spaces as usize;
            }
            memmove(
                buf.add(spaces as usize) as *mut c_void,
                buf as *const c_void,
                len,
            );
        }
        memset(buf as *mut c_void, b' ' as i32, spaces as usize);
    }
}

/// `widen_string` — exact: early return on fit, move_right for right
/// justification, post-decrement space loop for left.
unsafe fn widen_string(buf: *mut c_char, n: i32, end: *mut c_char, spec: PrintfSpec) -> *mut c_char {
    unsafe {
        let mut buf = buf;
        if n >= spec.field_width {
            // upstream likely() — behavior identical
            return buf;
        }
        // we want to pad the sucker
        let mut spaces: u32 = (spec.field_width - n) as u32;
        if spec.flags & LEFT == 0 {
            move_right(buf.sub(n as usize), end, n as u32, spaces);
            return buf.add(spaces as usize);
        }
        loop {
            let cur = spaces;
            spaces = spaces.wrapping_sub(1);
            if cur == 0 {
                break;
            }
            if buf < end {
                *buf = b' ' as c_char;
            }
            buf = buf.add(1);
        }
        buf
    }
}

/// `string_nocheck` — exact including the post-decrement precision loop:
/// precision -1 scans until NUL by design (lim never compares equal to
/// zero on the unlimited path before the terminator).
unsafe fn string_nocheck(buf: *mut c_char, end: *mut c_char, s: *const c_char, spec: PrintfSpec) -> *mut c_char {
    unsafe {
        let mut len: i32 = 0;
        let mut lim: i32 = spec.precision as i32;
        let mut buf = buf;
        let mut s = s;
        loop {
            let cur = lim;
            lim = lim.wrapping_sub(1);
            if cur == 0 {
                break;
            }
            let c = *s;
            s = s.add(1);
            if c == 0 {
                break;
            }
            if buf < end {
                *buf = c;
            }
            buf = buf.add(1);
            len += 1;
        }
        widen_string(buf, len, end, spec)
    }
}

/// `err_ptr` — exact: symbolic errname fallback to signed decimal.
unsafe fn err_ptr(buf: *mut c_char, end: *mut c_char, ptr: *mut c_void, mut spec: PrintfSpec) -> *mut c_char {
    unsafe {
        let err = ptr as isize as i32;
        let sym = errname(err);
        if !sym.is_null() {
            return string_nocheck(buf, end, sym, spec);
        }
        // Somebody passed ERR_PTR(-1234) or some other non-existing
        // Efoo — fall back to decimal representation
        spec.flags |= SIGN;
        spec.base = 10;
        // exact C conversion: int -> unsigned long long sign-extends
        number(buf, end, err as i64 as u64, spec)
    }
}

/// `error_string` — exact: the insane-message hard limit.
unsafe fn error_string(buf: *mut c_char, end: *mut c_char, s: *const c_char, mut spec: PrintfSpec) -> *mut c_char {
    unsafe {
        // Hard limit to avoid a completely insane messages
        if spec.precision == -1 {
            spec.precision = (2 * core::mem::size_of::<*const c_void>()) as i16;
        }
        string_nocheck(buf, end, s, spec)
    }
}

/// `check_pointer_msg` — exact. PAGE_SIZE bound plus IS_ERR_VALUE
/// composition (unsigned comparison against -MAX_ERRNO).
unsafe fn check_pointer_msg(ptr: *const c_void) -> *const c_char {
    {
        if ptr.is_null() {
            return b"(null)\0".as_ptr() as *const c_char;
        }
        let uptr = ptr as usize;
        // IS_ERR_VALUE(x): x >= (unsigned long)-MAX_ERRNO
        if uptr < bindings::PAGE_SIZE as usize || uptr >= (0usize).wrapping_sub(bindings::MAX_ERRNO as usize) {
            return b"(efault)\0".as_ptr() as *const c_char;
        }
        core::ptr::null()
    }
}

/// `check_pointer` — exact: error-string substitution returns -EFAULT.
unsafe fn check_pointer(buf: *mut *mut c_char, end: *mut c_char, ptr: *const c_void, spec: PrintfSpec) -> i32 {
    unsafe {
        let err_msg = check_pointer_msg(ptr);
        if !err_msg.is_null() {
            *buf = error_string(*buf, end, err_msg, spec);
            return -(bindings::EFAULT as i32);
        }
        0
    }
}

// ---------------------------------------------------------------------------
// pointer_string + ptr-key hashing + ptr_to_id/default_pointer
// (upstream 722-850). Composition decisions documented inline.
// ---------------------------------------------------------------------------

/// `string` — exact: check_pointer gate then string_nocheck.
unsafe fn string(buf: *mut c_char, end: *mut c_char, s: *const c_char, spec: PrintfSpec) -> *mut c_char {
    unsafe {
        let mut buf = buf;
        if check_pointer(&mut buf, end, s as *const c_void, spec) != 0 {
            return buf;
        }
        string_nocheck(buf, end, s, spec)
    }
}

/// `pointer_string` — exact: base 16 small, width default 2*sizeof(ptr)
/// with zeropad.
unsafe fn pointer_string(buf: *mut c_char, end: *mut c_char, ptr: *const c_void, mut spec: PrintfSpec) -> *mut c_char {
    unsafe {
        spec.base = 16;
        spec.flags |= SMALL;
        if spec.field_width == -1 {
            spec.field_width = (2 * core::mem::size_of::<*const c_void>()) as i32;
            spec.flags |= ZEROPAD;
        }
        number(buf, end, ptr as usize as u64, spec)
    }
}

// Make pointers available for printing early in the boot sequence.
// __ro_after_init composition: mutable statics behind unsafe access,
// matching upstream lifetime (written only during init/param parsing).
static mut DEBUG_BOOT_WEAK_HASH: i32 = 0;

static mut FILLED_RANDOM_PTR_KEY: bool = false;
static mut PTR_KEY: bindings::siphash_key_t = bindings::siphash_key_t { key: [0; 2] };

#[allow(improper_ctypes)]
unsafe extern "C" {
    fn get_random_bytes(buf: *mut c_void, len: usize);
    fn siphash_1u64(first: u64, key: *const bindings::siphash_key_t) -> u64;
}

/// WRITE_ONCE composition — volatile write, exact kernel semantics.
#[inline(always)]
unsafe fn write_once_bool(slot: *mut bool, val: bool) {
    unsafe { core::ptr::write_volatile(slot, val) }
}

/// READ_ONCE composition — volatile read.
#[inline(always)]
unsafe fn read_once_bool(slot: *const bool) -> bool {
    unsafe { core::ptr::read_volatile(slot) }
}

/// smp_wmb/smp_rmb composition — on x86-64 these are compiler barriers
/// (TSO hardware ordering); upstream asm barrier() transcribed as
/// compiler_fence. Exact architectural semantics.
#[inline(always)]
fn smp_wmb() {
    core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::SeqCst);
}
#[inline(always)]
fn smp_rmb() {
    core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::SeqCst);
}

/// `fill_ptr_key` — exact notifier callback.
unsafe extern "C" fn fill_ptr_key(
    _nb: *mut bindings::notifier_block,
    _action: kernel::ffi::c_ulong,
    _data: *mut c_void,
) -> i32 {
    unsafe {
        get_random_bytes(
            core::ptr::addr_of_mut!(PTR_KEY) as *mut c_void,
            core::mem::size_of::<bindings::siphash_key_t>(),
        );
        // Pairs with smp_rmb() before reading ptr_key
        smp_wmb();
        write_once_bool(core::ptr::addr_of_mut!(FILLED_RANDOM_PTR_KEY), true);
        0 // NOTIFY_DONE
    }
}

/// `hash_long` composition — x86-64: hash_64_generic = multiply by
/// GOLDEN_RATIO_64 (wrapping) and take the high bits.
#[inline(always)]
fn hash_long(val: u64, bits: u32) -> u64 {
    (val.wrapping_mul(bindings::GOLDEN_RATIO_64) >> (64 - bits)) as u32 as u64
}

/// `__ptr_to_hashval` — exact CONFIG_64BIT branch: siphash masked to 32
/// bits. Returns -EBUSY when the key is unfilled.
unsafe fn __ptr_to_hashval(ptr: *const c_void, hashval_out: *mut u64) -> i32 {
    unsafe {
        if !read_once_bool(core::ptr::addr_of!(FILLED_RANDOM_PTR_KEY)) {
            return -(bindings::EBUSY as i32);
        }
        // Pairs with smp_wmb() after writing ptr_key
        smp_rmb();
        // CONFIG_64BIT branch
        let mut hashval = siphash_1u64(ptr as u64, core::ptr::addr_of!(PTR_KEY));
        // Mask off the first 32 bits — explicit address modification,
        // 32 bits is plenty for a unique ID
        hashval &= 0xffffffff;
        *hashval_out = hashval;
        0
    }
}

/// `ptr_to_hashval` — exported pass-through, exact.
#[export]
#[inline(never)]
pub unsafe extern "C" fn ptr_to_hashval(ptr: *const c_void, hashval_out: *mut kernel::ffi::c_ulong) -> i32 {
    unsafe { __ptr_to_hashval(ptr, hashval_out as *mut u64) }
}

/// `ptr_to_id` — exact: IS_ERR_OR_NULL passthrough, weak-hash debug path,
/// unready-key error string, otherwise hashed pointer_string.
unsafe fn ptr_to_id(buf: *mut c_char, end: *mut c_char, ptr: *const c_void, mut spec: PrintfSpec) -> *mut c_char {
    unsafe {
        // sizeof(ptr) == 8 on x86-64
        let str8 = b"(____ptrval____)\0".as_ptr() as *const c_char;
        let mut hashval: u64 = 0;

        // Print the real pointer value for NULL and error pointers,
        // as they are not actual addresses
        let uptr = ptr as usize;
        let is_err_or_null = ptr.is_null() || uptr >= (0usize).wrapping_sub(bindings::MAX_ERRNO as usize);
        if is_err_or_null {
            return pointer_string(buf, end, ptr, spec);
        }

        // When debugging early boot use non-cryptographically secure hash
        if core::ptr::addr_of!(DEBUG_BOOT_WEAK_HASH).read_volatile() != 0 {
            hashval = hash_long(uptr as u64, 32);
            return pointer_string(buf, end, hashval as *const c_void, spec);
        }

        let ret = __ptr_to_hashval(ptr, &mut hashval);
        if ret != 0 {
            spec.field_width = (2 * core::mem::size_of::<*const c_void>()) as i32;
            // string length must be less than default_width
            return error_string(buf, end, str8, spec);
        }

        pointer_string(buf, end, hashval as *const c_void, spec)
    }
}

/// no_hash_pointers — upstream static __ro_after_init, written by the
/// early param / initcall path (transcribed with the init machinery).
static mut NO_HASH_POINTERS: bool = false;

/// `default_pointer` — exact: hash unless no_hash_pointers.
unsafe fn default_pointer(buf: *mut c_char, end: *mut c_char, ptr: *const c_void, spec: PrintfSpec) -> *mut c_char {
    unsafe {
        // default is to _not_ leak addresses, so hash before printing,
        // unless no_hash_pointers is specified on the command line
        if core::ptr::addr_of!(NO_HASH_POINTERS).read_volatile() {
            return pointer_string(buf, end, ptr, spec);
        }
        ptr_to_id(buf, end, ptr, spec)
    }
}

// ---------------------------------------------------------------------------
// preempt-count machinery + restricted_pointer (upstream 852-900)
//
// COMPOSITION NOTES:
// - x86-64 preempt_count: per-cpu __preempt_count read via %gs segment —
//   transcribed as exact asm matching the kernel's own emission
//   (objdump-verified: mov %gs:0x0(%rip),%rax with R_X86_64_PC32 relocation,
//   byte-identical encoding to kernel C per-cpu accesses).
// - PREEMPT_NEED_RESCHED is the MSB (inverted need-resched); preempt_count()
//   masks it off per upstream.
// - Bit layout exact: SOFTIRQ_MASK=0xff00 (bits 8-15), SOFTIRQ_OFFSET=0x100,
//   HARDIRQ_MASK=0x0f000000 (bits 24-27), NMI_MASK=0xf0000000 (bits 28-31,
//   NMI_BITS=4 with CONFIG_HAS_SEPARATE_PREEMPT_RESCHED_BITS=y).
// - CONFIG_MULTIUSER is UNSET in this build: has_capability_noaudit is the
//   capability.h header stub returning true — transcribed as the constant,
//   documented here. uid_eq/gid_eq remain genuine cred field comparisons.
// ---------------------------------------------------------------------------

/// raw per-cpu u64 read — exact x86-64 emission form.
macro_rules! raw_cpu_read64 {
    ($sym:literal) => {{
        let val: u64;
        core::arch::asm!(
            concat!("movq %gs:", $sym, "(%rip), {out}"),
            out = out(reg) val,
            options(nostack, att_syntax),
        );
        val
    }};
}

const PREEMPT_NEED_RESCHED: u64 = !(u64::MAX >> 1); // MSB

/// `preempt_count` — exact: per-cpu read with the need-resched bit masked.
#[inline(always)]
unsafe fn preempt_count() -> u32 {
    let raw = unsafe { raw_cpu_read64!("__preempt_count") };
    (raw & !PREEMPT_NEED_RESCHED) as u32
}

const NMI_MASK: u32 = 0xf << 28;
const HARDIRQ_MASK: u32 = 0xf << 24;
const SOFTIRQ_MASK: u32 = 0xff << 8;
const SOFTIRQ_OFFSET: u32 = 1 << 8;

#[inline(always)]
unsafe fn in_nmi() -> u32 {
    unsafe { preempt_count() & NMI_MASK }
}
#[inline(always)]
unsafe fn in_hardirq() -> u32 {
    unsafe { preempt_count() & HARDIRQ_MASK }
}
#[inline(always)]
unsafe fn in_serving_softirq() -> u32 {
    unsafe { preempt_count() & SOFTIRQ_MASK & SOFTIRQ_OFFSET }
}

/// `current` — per-cpu current_task read, exact x86-64 composition.
#[inline(always)]
unsafe fn current_task() -> *mut bindings::task_struct {
    unsafe { raw_cpu_read64!("current_task") as *mut bindings::task_struct }
}

/// `current_cred` — rcu_dereference_protected(current->cred, 1) composes
/// to a READ_ONCE of the cred pointer (non-PROVE_RCU build).
#[inline(always)]
unsafe fn current_cred() -> *const bindings::cred {
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*current_task()).cred) as *const *const bindings::cred) }
}

/// `uid_eq`/`gid_eq` — exact header inline: kuid_t/kgid_t val comparison.
#[inline(always)]
fn uid_eq(left: bindings::kuid_t, right: bindings::kuid_t) -> bool {
    left.val == right.val
}
#[inline(always)]
fn gid_eq(left: bindings::kgid_t, right: bindings::kgid_t) -> bool {
    left.val == right.val
}

/// kptr_restrict — upstream `int kptr_restrict __read_mostly` with
/// EXPORT_SYMBOL_FOR_MODULES(kptr_restrict, "printf_kunit"). Transcribed
/// as exported mutable static; the export wiring completes at integration.
#[no_mangle]
pub static mut kptr_restrict: i32 = 0;

/// `restricted_pointer` — exact transcription. CONFIG_MULTIUSER=n stub
/// semantics documented above: the capability predicate is constant true,
/// so `!has_capability_noaudit(...)` is false; the uid/gid comparisons
/// remain live exactly as upstream.
unsafe fn restricted_pointer(buf: *mut c_char, end: *mut c_char, ptr: *const c_void, mut spec: PrintfSpec) -> *mut c_char {
    unsafe {
        let mut ptr = ptr;
        match core::ptr::read_volatile(core::ptr::addr_of!(kptr_restrict)) {
            0 => {
                // Handle as %p, hash and do _not_ leak addresses
                return default_pointer(buf, end, ptr, spec);
            }
            1 => {
                // kptr_restrict==1 cannot be used in IRQ context because
                // its test for CAP_SYSLOG would be meaningless
                if in_hardirq() != 0 || in_serving_softirq() != 0 || in_nmi() != 0 {
                    if spec.field_width == -1 {
                        spec.field_width = (2 * core::mem::size_of::<*const c_void>()) as i32;
                    }
                    return error_string(buf, end, b"pK-error\0".as_ptr() as *const c_char, spec);
                }

                // Only print the real pointer value if the current process
                // has CAP_SYSLOG and is running with the same credentials
                // it started with.
                let cred = current_cred();
                let cap_ok = true; // has_capability_noaudit — CONFIG_MULTIUSER=n header stub
                if !cap_ok
                    || !uid_eq((*cred).euid, (*cred).uid)
                    || !gid_eq((*cred).egid, (*cred).gid)
                {
                    ptr = core::ptr::null();
                }
            }
            _ => {
                // case 2 / default: always print 0's for %pK
                ptr = core::ptr::null();
            }
        }

        pointer_string(buf, end, ptr, spec)
    }
}

// ---------------------------------------------------------------------------
// preempt/RCU machinery + dentry_name/file_dentry_name/bdev_name
// (upstream 902-985)
//
// COMPOSITION NOTES:
// - preempt_disable/enable exact for CONFIG_PREEMPTION=y x86-64:
//   inc/dec are per-cpu RMW on __preempt_count; dec-and-test uses the
//   zero flag exactly as upstream GEN_UNARY_RMWcc (decq + setz).
//   __preempt_schedule resolves to preempt_schedule (exported T symbol).
//   barrier() = compiler_fence exact.
// - rcu_read_lock/unlock for TREE_RCU non-PREEMPT_RCU: preempt_disable/
//   enable with RCU_STRICT_GRACE_PERIOD unset (no strict unlock call).
// ---------------------------------------------------------------------------

#[allow(improper_ctypes)]
unsafe extern "C" {
    fn preempt_schedule();
    fn strlen(s: *const core::ffi::c_char) -> usize;
}

/// compiler barrier — exact upstream barrier().
#[inline(always)]
fn barrier() {
    core::sync::atomic::compiler_fence(core::sync::atomic::Ordering::SeqCst);
}

/// `preempt_count_inc` — exact per-cpu increment RMW.
#[inline(always)]
unsafe fn preempt_count_inc() {
    unsafe {
        core::arch::asm!(
            "addq $1, %gs:__preempt_count(%rip)",
            options(nostack, att_syntax),
        );
    }
}

/// `preempt_count_dec_and_test` — exact GEN_UNARY_RMWcc composition:
//  decq the per-cpu counter, capture the zero flag. Upstream's inverted
//  need-resched design makes zero mean "count zero AND resched needed".
#[inline(always)]
unsafe fn preempt_count_dec_and_test() -> bool {
    let zf: u8;
    unsafe {
        core::arch::asm!(
            "decq %gs:__preempt_count(%rip)",
            "setz {zf}",
            zf = out(reg_byte) zf,
            options(nostack, att_syntax),
        );
    }
    zf != 0
}

/// `preempt_disable` — exact.
#[inline(always)]
unsafe fn preempt_disable() {
    unsafe {
        preempt_count_inc();
        barrier();
    }
}

/// `preempt_enable` — exact CONFIG_PREEMPTION composition.
#[inline(always)]
unsafe fn preempt_enable() {
    unsafe {
        barrier();
        if preempt_count_dec_and_test() {
            preempt_schedule();
        }
    }
}

/// `rcu_read_lock`/`rcu_read_unlock` — exact non-PREEMPT_RCU composition.
#[inline(always)]
unsafe fn rcu_read_lock() {
    unsafe { preempt_disable() }
}
#[inline(always)]
unsafe fn rcu_read_unlock() {
    unsafe {
        // CONFIG_RCU_STRICT_GRACE_PERIOD unset — no strict unlock call
        preempt_enable()
    }
}

/// `dentry_name` — exact transcription: depth-parse, rcu-protected parent
/// walk with READ_ONCE, the root self-parent break, precision-bounded
/// reverse emit with '/' substitution.
unsafe fn dentry_name(
    buf: *mut c_char,
    end: *mut c_char,
    mut d: *const bindings::dentry,
    spec: PrintfSpec,
    fmt: *const c_char,
) -> *mut c_char {
    unsafe {
        let mut array: [*const c_char; 4] = [core::ptr::null(); 4];
        let depth: i32;
        let mut buf = buf;

        match *fmt.add(1) as u8 {
            b'2' | b'3' | b'4' => depth = (*fmt.add(1) as u8 - b'0') as i32,
            _ => depth = 1,
        }

        rcu_read_lock();
        let mut i: i32 = 0;
        let mut p: *const bindings::dentry;
        loop {
            if check_pointer(&mut buf, end, d as *const c_void, spec) != 0 {
                rcu_read_unlock();
                return buf;
            }

            p = core::ptr::read_volatile(core::ptr::addr_of!((*d).d_parent) as *const *mut bindings::dentry) as *const bindings::dentry;
            // d_name is a qstr member — access its name field exactly
            array[i as usize] = core::ptr::read_volatile(core::ptr::addr_of!((*d).__bindgen_anon_1.d_name.name) as *const *const u8) as *const c_char;
            if p == d {
                if i != 0 {
                    array[i as usize] = b"\0".as_ptr() as *const c_char;
                }
                i += 1;
                break;
            }
            i += 1;
            d = p;
            if i >= depth {
                break;
            }
        }
        i -= 1;
        let mut s = array[i as usize];
        let mut n: i32 = 0;
        loop {
            if n == spec.precision as i32 {
                break;
            }
            n += 1;
            let mut c = *s as u8;
            s = s.add(1);
            if c == 0 {
                if i == 0 {
                    break;
                }
                c = b'/';
                i -= 1;
                s = array[i as usize];
            }
            if buf < end {
                *buf = c as c_char;
            }
            buf = buf.add(1);
        }
        rcu_read_unlock();
        widen_string(buf, n, end, spec)
    }
}

/// `file_dentry_name` — exact.
unsafe fn file_dentry_name(
    buf: *mut c_char,
    end: *mut c_char,
    f: *const bindings::file,
    spec: PrintfSpec,
    fmt: *const c_char,
) -> *mut c_char {
    unsafe {
        let mut buf = buf;
        if check_pointer(&mut buf, end, f as *const c_void, spec) != 0 {
            return buf;
        }
        dentry_name(buf, end, (*f).__bindgen_anon_1.f_path.dentry, spec, fmt)
    }
}

/// `bdev_name` — exact CONFIG_BLOCK transcription.
/// bdev_is_partition/bdev_partno compose over bd_partno/bd_disk fields.
unsafe fn bdev_name(
    buf: *mut c_char,
    end: *mut c_char,
    bdev: *mut bindings::block_device,
    spec: PrintfSpec,
    _fmt: *const c_char,
) -> *mut c_char {
    unsafe {
        let mut buf = buf;
        if check_pointer(&mut buf, end, bdev as *const c_void, spec) != 0 {
            return buf;
        }

        let hd = (*bdev).bd_disk;
        buf = string(buf, end, (*hd).disk_name.as_ptr(), spec);
        // bdev_partno exact: atomic_read(&__bd_flags) & BD_PARTNO (255,
        // lower 8 bits, assign-once) — 7.3 composition, no struct field
        let partno = core::ptr::read_volatile(core::ptr::addr_of!((*bdev).__bd_flags.counter) as *const i32) & 255;
        // bdev_is_partition: bdev_partno != 0
        if partno != 0 {
            let name_len = strlen((*hd).disk_name.as_ptr() as *const core::ffi::c_char);
            // isdigit exact
            let last = *(*hd).disk_name.as_ptr().add(name_len - 1) as u8;
            if (b'0'..=b'9').contains(&last) {
                if buf < end {
                    *buf = b'p' as c_char;
                }
                buf = buf.add(1);
            }
            buf = number(buf, end, partno as u64, spec);
        }
        buf
    }
}

// ---------------------------------------------------------------------------
// symbol_string + default specs + hex_range/resource/range/hex/bitmap
// (upstream 986-1297)
// ---------------------------------------------------------------------------

#[allow(improper_ctypes)]
unsafe extern "C" {
    fn sprint_symbol(buffer: *mut c_char, address: kernel::ffi::c_ulong) -> i32;
    fn sprint_symbol_build_id(buffer: *mut c_char, address: kernel::ffi::c_ulong) -> i32;
    fn sprint_symbol_no_offset(buffer: *mut c_char, address: kernel::ffi::c_ulong) -> i32;
    fn sprint_backtrace(buffer: *mut c_char, address: kernel::ffi::c_ulong) -> i32;
    fn sprint_backtrace_build_id(buffer: *mut c_char, address: kernel::ffi::c_ulong) -> i32;
    fn _find_next_bit(addr: *const kernel::ffi::c_ulong, nbits: kernel::ffi::c_ulong, start: kernel::ffi::c_ulong) -> kernel::ffi::c_ulong;
    fn _find_next_zero_bit(addr: *const kernel::ffi::c_ulong, nbits: kernel::ffi::c_ulong, start: kernel::ffi::c_ulong) -> kernel::ffi::c_ulong;
}

/// KSYM_SYMBOL_LEN exact composition:
/// sizeof("%s+%#lx/%#lx [%s %s]") + (KSYM_NAME_LEN-1) + 2*(BITS_PER_LONG*3/10)
/// + (MODULE_NAME_LEN-1) + (BUILD_ID_SIZE_MAX*2) + 1
/// x86-64: 23 + 511 + 38 + 55 + 41 = 668
const KSYM_SYMBOL_LEN: usize = 23 + (512 - 1) + 2 * (64 * 3 / 10) + ((64 - 8) - 1) + (20 * 2) + 1;

/// hex_asc_hi/lo — exact header-inline composition over the migration's
/// lowercase hex table.
#[inline(always)]
unsafe fn hex_asc_hi(byte: u8) -> u8 {
    unsafe { HEX_ASC[(byte >> 4) as usize] }
}
#[inline(always)]
unsafe fn hex_asc_lo(byte: u8) -> u8 {
    unsafe { HEX_ASC[(byte & 0x0f) as usize] }
}
#[allow(improper_ctypes)]
unsafe extern "C" {
    #[link_name = "hex_asc"]
    static HEX_ASC: [u8; 17];
}

/// `symbol_string` — exact CONFIG_KALLSYMS transcription. The 'R' return
/// address extraction composes to identity on x86-64 (no MCSAFE mangling
/// of return addresses) — documented.
unsafe fn symbol_string(
    buf: *mut c_char,
    end: *mut c_char,
    mut ptr: *mut c_void,
    spec: PrintfSpec,
    fmt: *const c_char,
) -> *mut c_char {
    unsafe {
        let mut sym = [0u8; KSYM_SYMBOL_LEN];
        let symp = sym.as_mut_ptr() as *mut c_char;

        // fmt[1]=='R': __builtin_extract_return_addr — identity on x86-64
        let value = ptr as kernel::ffi::c_ulong;
        let _ = &mut ptr;

        let f0 = *fmt as u8;
        let f1 = *fmt.add(1) as u8;
        let f2 = *fmt.add(2) as u8;

        if f0 == b'B' && f1 == b'b' {
            sprint_backtrace_build_id(symp, value);
        } else if f0 == b'B' {
            sprint_backtrace(symp, value);
        } else if f0 == b'S' && (f1 == b'b' || (f1 == b'R' && f2 == b'b')) {
            sprint_symbol_build_id(symp, value);
        } else if f0 != b's' {
            sprint_symbol(symp, value);
        } else {
            sprint_symbol_no_offset(symp, value);
        }

        string_nocheck(buf, end, symp, spec)
    }
}

/// Default printf_spec constants — exact upstream initializers.
const DEFAULT_STR_SPEC: PrintfSpec = PrintfSpec { flags: 0, base: 0, precision: -1, field_width: -1 };
const DEFAULT_FLAG_SPEC: PrintfSpec = PrintfSpec { flags: SPECIAL | SMALL, base: 16, precision: -1, field_width: 0 };
const DEFAULT_DEC_SPEC: PrintfSpec = PrintfSpec { flags: 0, base: 10, precision: -1, field_width: 0 };
const DEFAULT_DEC02_SPEC: PrintfSpec = PrintfSpec { flags: ZEROPAD, base: 10, precision: -1, field_width: 2 };
const DEFAULT_DEC04_SPEC: PrintfSpec = PrintfSpec { flags: ZEROPAD, base: 10, precision: -1, field_width: 4 };

/// `special_hex_number` — exact: number() with the special hex spec
/// composition (0x + hex width for the size).
unsafe fn special_hex_number(buf: *mut c_char, end: *mut c_char, num: u64, size: i32) -> *mut c_char {
    unsafe {
        let spec = PrintfSpec {
            field_width: 2 + 2 * size, // 0x + hex
            flags: SPECIAL | SMALL | ZEROPAD,
            base: 16,
            precision: -1,
        };
        number(buf, end, num, spec)
    }
}

/// `hex_range` — exact: start, '-' separator only when different, end.
unsafe fn hex_range(buf: *mut c_char, end: *mut c_char, start_val: u64, end_val: u64, spec: PrintfSpec) -> *mut c_char {
    unsafe {
        let mut buf = number(buf, end, start_val, spec);
        if start_val == end_val {
            return buf;
        }
        if buf < end {
            *buf = b'-' as c_char;
        }
        buf = buf.add(1);
        number(buf, end, end_val, spec)
    }
}

/// `resource_size` — exact inline: end - start + 1.
#[inline(always)]
fn resource_size(res: *const bindings::resource) -> u64 {
    unsafe { ((*res).end - (*res).start + 1) as u64 }
}

/// `resource_string` — exact transcription including the decode/raw branch
/// structure and the intermediate sym buffer build.
unsafe fn resource_string(
    buf: *mut c_char,
    end: *mut c_char,
    res: *mut bindings::resource,
    spec: PrintfSpec,
    fmt: *const c_char,
) -> *mut c_char {
    unsafe {
        const IO_RSRC_PRINTK_SIZE: i32 = 6;
        const MEM_RSRC_PRINTK_SIZE: i32 = 10;
        let io_spec = PrintfSpec { base: 16, field_width: IO_RSRC_PRINTK_SIZE, precision: -1, flags: SPECIAL | SMALL | ZEROPAD };
        let mem_spec = PrintfSpec { base: 16, field_width: MEM_RSRC_PRINTK_SIZE, precision: -1, flags: SPECIAL | SMALL | ZEROPAD };
        let bus_spec = PrintfSpec { base: 16, field_width: 2, precision: -1, flags: SMALL | ZEROPAD };
        let str_spec = PrintfSpec { field_width: -1, precision: 10, flags: LEFT, base: 0 };

        // 32-bit res: 10 chars dec, 10 hex; 64-bit: 20 dec, 18 hex
        const RSRC_BUF_SIZE: usize = 2 * 8 + 4;
        const FLAG_BUF_SIZE: usize = 2 * 4;
        const DECODED_BUF_SIZE: usize = 36; // sizeof("[mem - 64bit pref window disabled]")
        const RAW_BUF_SIZE: usize = 16; // sizeof("[mem - flags 0x]")
        const SYM_SIZE: usize = if 2 * RSRC_BUF_SIZE + DECODED_BUF_SIZE > 2 * RSRC_BUF_SIZE + FLAG_BUF_SIZE + RAW_BUF_SIZE {
            2 * RSRC_BUF_SIZE + DECODED_BUF_SIZE
        } else {
            2 * RSRC_BUF_SIZE + FLAG_BUF_SIZE + RAW_BUF_SIZE
        };

        let mut sym = [0u8; SYM_SIZE];
        let mut p = sym.as_mut_ptr() as *mut c_char;
        let pend = p.add(SYM_SIZE);
        let mut decode = *fmt as u8 == b'R';
        let specp: PrintfSpec;

        let mut buf = buf;
        if check_pointer(&mut buf, end, res as *const c_void, spec) != 0 {
            return buf;
        }

        *p = b'[' as c_char;
        p = p.add(1);
        let flags = (*res).flags;
        if flags & bindings::IORESOURCE_IO as usize != 0 {
            p = string_nocheck(p, pend, b"io  \0".as_ptr() as *const c_char, str_spec);
            specp = io_spec;
        } else if flags & bindings::IORESOURCE_MEM as usize != 0 {
            p = string_nocheck(p, pend, b"mem \0".as_ptr() as *const c_char, str_spec);
            specp = mem_spec;
        } else if flags & bindings::IORESOURCE_IRQ as usize != 0 {
            p = string_nocheck(p, pend, b"irq \0".as_ptr() as *const c_char, str_spec);
            specp = DEFAULT_DEC_SPEC;
        } else if flags & bindings::IORESOURCE_DMA as usize != 0 {
            p = string_nocheck(p, pend, b"dma \0".as_ptr() as *const c_char, str_spec);
            specp = DEFAULT_DEC_SPEC;
        } else if flags & bindings::IORESOURCE_BUS as usize != 0 {
            p = string_nocheck(p, pend, b"bus \0".as_ptr() as *const c_char, str_spec);
            specp = bus_spec;
        } else {
            p = string_nocheck(p, pend, b"??? \0".as_ptr() as *const c_char, str_spec);
            specp = mem_spec;
            decode = false;
        }
        if decode && flags & bindings::IORESOURCE_UNSET as usize != 0 {
            p = string_nocheck(p, pend, b"size \0".as_ptr() as *const c_char, str_spec);
            p = number(p, pend, resource_size(res), specp);
        } else {
            p = hex_range(p, pend, (*res).start as u64, (*res).end as u64, specp);
        }
        if decode {
            if flags & bindings::IORESOURCE_MEM_64 as usize != 0 {
                p = string_nocheck(p, pend, b" 64bit\0".as_ptr() as *const c_char, str_spec);
            }
            if flags & bindings::IORESOURCE_PREFETCH as usize != 0 {
                p = string_nocheck(p, pend, b" pref\0".as_ptr() as *const c_char, str_spec);
            }
            if flags & bindings::IORESOURCE_WINDOW as usize != 0 {
                p = string_nocheck(p, pend, b" window\0".as_ptr() as *const c_char, str_spec);
            }
            if flags & bindings::IORESOURCE_DISABLED as usize != 0 {
                p = string_nocheck(p, pend, b" disabled\0".as_ptr() as *const c_char, str_spec);
            }
        } else {
            p = string_nocheck(p, pend, b" flags \0".as_ptr() as *const c_char, str_spec);
            p = number(p, pend, flags as usize as u64, DEFAULT_FLAG_SPEC);
        }
        *p = b']' as c_char;
        p = p.add(1);
        *p = 0;

        string_nocheck(buf, end, sym.as_ptr() as *const c_char, spec)
    }
}

/// `range_string` — exact.
unsafe fn range_string(
    buf: *mut c_char,
    end: *mut c_char,
    range: *const bindings::range,
    spec: PrintfSpec,
    _fmt: *const c_char,
) -> *mut c_char {
    unsafe {
        // sizeof("[range 0x0123456789abcdef-0x0123456789abcdef]")
        let mut sym = [0u8; 46];
        let mut p = sym.as_mut_ptr() as *mut c_char;
        let pend = p.add(46);

        let mut buf = buf;
        if check_pointer(&mut buf, end, range as *const c_void, spec) != 0 {
            return buf;
        }

        p = string_nocheck(p, pend, b"[range \0".as_ptr() as *const c_char, DEFAULT_STR_SPEC);
        let size = core::mem::size_of_val(&(*range).start) as i32;
        p = hex_range(p, pend, (*range).start as u64, (*range).end as u64, {
            let s = PrintfSpec { field_width: 2 + 2 * size, flags: SPECIAL | SMALL | ZEROPAD, base: 16, precision: -1 };
            s
        });
        *p = b']' as c_char;
        p = p.add(1);
        *p = 0;

        string_nocheck(buf, end, sym.as_ptr() as *const c_char, spec)
    }
}

/// `hex_string` — exact: separators by fmt[1], width cap at 64, hex pairs.
unsafe fn hex_string(
    buf: *mut c_char,
    end: *mut c_char,
    addr: *const u8,
    spec: PrintfSpec,
    fmt: *const c_char,
) -> *mut c_char {
    unsafe {
        let mut len: i32 = 1; // negative field width falls back to default
        let separator: u8;

        if spec.field_width == 0 {
            // nothing to print
            return buf;
        }

        let mut buf = buf;
        if check_pointer(&mut buf, end, addr as *const c_void, spec) != 0 {
            return buf;
        }

        match *fmt.add(1) as u8 {
            b'C' => separator = b':',
            b'D' => separator = b'-',
            b'N' => separator = 0,
            _ => separator = b' ',
        }

        if spec.field_width > 0 {
            len = if spec.field_width < 64 { spec.field_width } else { 64 };
        }

        let mut i = 0;
        while i < len {
            if buf < end {
                *buf = hex_asc_hi(*addr.add(i as usize)) as c_char;
            }
            buf = buf.add(1);
            if buf < end {
                *buf = hex_asc_lo(*addr.add(i as usize)) as c_char;
            }
            buf = buf.add(1);

            if separator != 0 && i != len - 1 {
                if buf < end {
                    *buf = separator as c_char;
                }
                buf = buf.add(1);
            }
            i += 1;
        }

        buf
    }
}

/// `bitmap_string` — exact: 32-bit chunks high-to-low, comma separated.
unsafe fn bitmap_string(
    buf: *mut c_char,
    end: *mut c_char,
    bitmap: *const kernel::ffi::c_ulong,
    spec: PrintfSpec,
    _fmt: *const c_char,
) -> *mut c_char {
    unsafe {
        const CHUNKSZ: i32 = 32;
        let nr_bits = if spec.field_width > 0 { spec.field_width } else { 0 };
        let mut first = true;

        let mut buf = buf;
        if check_pointer(&mut buf, end, bitmap as *const c_void, spec) != 0 {
            return buf;
        }

        // reused to print numbers
        let mut spec = PrintfSpec { flags: SMALL | ZEROPAD, base: 16, precision: 0, field_width: 0 };

        let mut chunksz = nr_bits & (CHUNKSZ - 1);
        if chunksz == 0 {
            chunksz = CHUNKSZ;
        }

        // ALIGN(nr_bits, CHUNKSZ) - CHUNKSZ
        let mut i = ((nr_bits + CHUNKSZ - 1) & !(CHUNKSZ - 1)) - CHUNKSZ;
        while i >= 0 {
            let chunkmask = ((1u64 << chunksz) - 1) as u32;
            let word = (i / 64) as usize; // BITS_PER_LONG = 64
            let bit = i % 64;
            let val = (((*bitmap.add(word)) as u64 >> bit) as u32) & chunkmask;

            if !first {
                if buf < end {
                    *buf = b',' as c_char;
                }
                buf = buf.add(1);
            }
            first = false;

            spec.field_width = (chunksz + 3) / 4; // DIV_ROUND_UP(chunksz, 4)
            buf = number(buf, end, val as u64, spec);

            chunksz = CHUNKSZ;
            i -= CHUNKSZ;
        }
        buf
    }
}

/// `bitmap_list_string` — exact: set-bit ranges with '-' continuation.
/// find_next_bit/find_next_zero_bit runtime-size path composes to the
/// exported underscored symbols (upstream inline small-size fast path is
/// compile-time-only; behavior identical — documented).
unsafe fn bitmap_list_string(
    buf: *mut c_char,
    end: *mut c_char,
    bitmap: *const kernel::ffi::c_ulong,
    spec: PrintfSpec,
    _fmt: *const c_char,
) -> *mut c_char {
    unsafe {
        let nr_bits = if spec.field_width > 0 { spec.field_width } else { 0 };
        let mut first = true;

        let mut buf = buf;
        if check_pointer(&mut buf, end, bitmap as *const c_void, spec) != 0 {
            return buf;
        }

        // for_each_set_bitrange exact expansion
        let size = nr_bits as kernel::ffi::c_ulong;
        let mut rbot: kernel::ffi::c_ulong = 0;
        loop {
            rbot = _find_next_bit(bitmap, size, rbot);
            let rtop = _find_next_zero_bit(bitmap, size, rbot + 1);
            if rbot >= size {
                break;
            }
            if !first {
                if buf < end {
                    *buf = b',' as c_char;
                }
                buf = buf.add(1);
            }
            first = false;

            buf = number(buf, end, rbot as u64, DEFAULT_DEC_SPEC);
            if rtop == rbot + 1 {
                rbot = rtop + 1;
                continue;
            }

            if buf < end {
                *buf = b'-' as c_char;
            }
            buf = number(buf.add(1), end, (rtop - 1) as u64, DEFAULT_DEC_SPEC);
            rbot = rtop + 1;
        }
        buf
    }
}

// ---------------------------------------------------------------------------
// mac/ip address handlers (upstream 1297-1560)
// ---------------------------------------------------------------------------

/// hex_byte_pack/upper — exact header-inline composition.
#[inline(always)]
unsafe fn hex_byte_pack(buf: *mut c_char, byte: u8) -> *mut c_char {
    unsafe {
        *buf = hex_asc_hi(byte) as c_char;
        *buf.add(1) = hex_asc_lo(byte) as c_char;
        buf.add(2)
    }
}
#[inline(always)]
unsafe fn hex_byte_pack_upper(buf: *mut c_char, byte: u8) -> *mut c_char {
    unsafe {
        *buf = HEX_ASC_UPPER[(byte >> 4) as usize] as c_char;
        *buf.add(1) = HEX_ASC_UPPER[(byte & 0x0f) as usize] as c_char;
        buf.add(2)
    }
}
#[allow(improper_ctypes)]
unsafe extern "C" {
    #[link_name = "hex_asc_upper"]
    static HEX_ASC_UPPER: [u8; 17];
}

/// `mac_address_string` — exact.
unsafe fn mac_address_string(
    buf: *mut c_char,
    end: *mut c_char,
    addr: *const u8,
    spec: PrintfSpec,
    fmt: *const c_char,
) -> *mut c_char {
    unsafe {
        let mut mac_addr = [0u8; 18]; // sizeof("xx:xx:xx:xx:xx:xx")
        let mut p = mac_addr.as_mut_ptr() as *mut c_char;
        let mut separator: u8 = b':';
        let mut reversed = false;
        let mut uc = false;

        let mut buf = buf;
        if check_pointer(&mut buf, end, addr as *const c_void, spec) != 0 {
            return buf;
        }

        match *fmt.add(1) as u8 {
            b'F' => {
                uc = *fmt.add(2) as u8 == b'U';
                separator = b'-';
            }
            b'R' => {
                uc = *fmt.add(2) as u8 == b'U';
                reversed = true;
            }
            b'U' => {
                uc = true;
            }
            _ => {}
        }

        let mut i = 0;
        while i < 6 {
            let byte = if reversed { *addr.add(5 - i) } else { *addr.add(i) };
            if uc {
                p = hex_byte_pack_upper(p, byte);
            } else {
                p = hex_byte_pack(p, byte);
            }
            if *fmt as u8 == b'M' && i != 5 {
                *p = separator as c_char;
                p = p.add(1);
            }
            i += 1;
        }
        *p = 0;

        string_nocheck(buf, end, mac_addr.as_ptr() as *const c_char, spec)
    }
}

/// `ip4_string` — exact: endian-dependent index order, leading zeros for
/// 'i' fmt, reverse-order digit emit using put_dec_trunc8.
unsafe fn ip4_string(mut p: *mut c_char, addr: *const u8, fmt: *const c_char) -> *mut c_char {
    unsafe {
        let leading_zeros = *fmt as u8 == b'i';
        let mut index: i32;
        let step: i32;

        match *fmt.add(2) as u8 {
            b'h' => {
                // little-endian branch (x86-64)
                index = 3;
                step = -1;
            }
            b'l' => {
                index = 3;
                step = -1;
            }
            _ => {
                // 'n', 'b', default
                index = 0;
                step = 1;
            }
        }
        let mut i = 0;
        while i < 4 {
            let mut temp = [0u8; 4]; // hold each IP quad in reverse order, aligned(2)
            let temp_ptr = temp.as_mut_ptr() as *mut c_char;
            let mut digits = put_dec_trunc8(temp_ptr, *addr.add(index as usize) as u32) as usize - temp_ptr as usize;
            if leading_zeros {
                if digits < 3 {
                    *p = b'0' as c_char;
                    p = p.add(1);
                }
                if digits < 2 {
                    *p = b'0' as c_char;
                    p = p.add(1);
                }
            }
            // reverse the digits in the quad
            while digits > 0 {
                digits -= 1;
                *p = temp[digits] as c_char;
                p = p.add(1);
            }
            if i < 3 {
                *p = b'.' as c_char;
                p = p.add(1);
            }
            index += step;
            i += 1;
        }
        *p = 0;

        p
    }
}

/// ntohs exact composition — x86-64 little-endian: byte swap.
#[inline(always)]
fn ntohs(x: u16) -> u16 {
    x.to_be()
}
/// htonl exact composition.
#[inline(always)]
fn htonl(x: u32) -> u32 {
    x.to_be()
}

/// ipv6_addr_v4mapped — exact CONFIG_HAVE_EFFICIENT_UNALIGNED_ACCESS+64bit
/// branch: unaligned u64 read of first 8 bytes OR'd with the xor-checked
/// third be32 word.
#[inline(always)]
unsafe fn ipv6_addr_v4mapped(a: *const bindings::in6_addr) -> bool {
    unsafe {
        let first = core::ptr::read_unaligned(a as *const u64);
        let w2 = (*a).in6_u.u6_addr32[2];
        let be_ffff = htonl(0x0000ffff);
        (first | (w2 ^ be_ffff) as u64) == 0
    }
}

/// ipv6_addr_is_isatap — exact.
#[inline(always)]
unsafe fn ipv6_addr_is_isatap(addr: *const bindings::in6_addr) -> bool {
    unsafe {
        ((*addr).in6_u.u6_addr32[2] | htonl(0x02000000)) == htonl(0x02005EFE)
    }
}

/// `ip6_compressed_string` — exact transcription: longest zero-run
/// compression, word emit without leading zeros, v4 tail composition.
unsafe fn ip6_compressed_string(mut p: *mut c_char, addr: *const c_char) -> *mut c_char {
    unsafe {
        let mut zerolength = [0u8; 8];
        let mut longest: i32 = 1;
        let mut colonpos: i32 = -1;
        let mut needcolon = false;

        let mut in6: bindings::in6_addr = core::mem::zeroed();
        core::ptr::copy_nonoverlapping(addr as *const bindings::in6_addr, &mut in6, 1);

        let useipv4 = ipv6_addr_v4mapped(&in6) || ipv6_addr_is_isatap(&in6);

        let range = if useipv4 { 6 } else { 8 };

        // find position of longest 0 run
        let mut i = 0;
        while i < range {
            let mut j = i;
            while j < range {
                if in6.in6_u.u6_addr16[j] != 0 {
                    break;
                }
                zerolength[i] += 1;
                j += 1;
            }
            i += 1;
        }
        let mut i = 0;
        while i < range {
            if zerolength[i] as i32 > longest {
                longest = zerolength[i] as i32;
                colonpos = i as i32;
            }
            i += 1;
        }
        if longest == 1 {
            // don't compress a single 0
            colonpos = -1;
        }

        // emit address
        let mut i: i32 = 0;
        while i < range as i32 {
            if i == colonpos {
                if needcolon || i == 0 {
                    *p = b':' as c_char;
                    p = p.add(1);
                }
                *p = b':' as c_char;
                p = p.add(1);
                needcolon = false;
                i += longest - 1;
                i += 1;
                continue;
            }
            if needcolon {
                *p = b':' as c_char;
                p = p.add(1);
                needcolon = false;
            }
            // hex u16 without leading 0s — ntohs exact on the be16 word
            let word = ntohs(in6.in6_u.u6_addr16[i as usize]);
            let hi = (word >> 8) as u8;
            let lo = (word & 0xff) as u8;
            if hi != 0 {
                if hi > 0x0f {
                    p = hex_byte_pack(p, hi);
                } else {
                    *p = hex_asc_lo(hi) as c_char;
                    p = p.add(1);
                }
                p = hex_byte_pack(p, lo);
            } else if lo > 0x0f {
                p = hex_byte_pack(p, lo);
            } else {
                *p = hex_asc_lo(lo) as c_char;
                p = p.add(1);
            }
            needcolon = true;
            i += 1;
        }

        if useipv4 {
            if needcolon {
                *p = b':' as c_char;
                p = p.add(1);
            }
            p = ip4_string(p, in6.in6_u.u6_addr8.as_ptr().add(12), b"I4\0".as_ptr() as *const c_char);
        }
        *p = 0;

        p
    }
}

/// `ip6_string` — exact.
unsafe fn ip6_string(mut p: *mut c_char, mut addr: *const c_char, fmt: *const c_char) -> *mut c_char {
    unsafe {
        let mut i = 0;
        while i < 8 {
            p = hex_byte_pack(p, *addr as u8);
            addr = addr.add(1);
            p = hex_byte_pack(p, *addr as u8);
            addr = addr.add(1);
            if *fmt as u8 == b'I' && i != 7 {
                *p = b':' as c_char;
                p = p.add(1);
            }
            i += 1;
        }
        *p = 0;

        p
    }
}

/// `ip6_addr_string` — exact.
unsafe fn ip6_addr_string(
    buf: *mut c_char,
    end: *mut c_char,
    addr: *const u8,
    spec: PrintfSpec,
    fmt: *const c_char,
) -> *mut c_char {
    unsafe {
        // sizeof("xxxx:xxxx:xxxx:xxxx:xxxx:xxxx:255.255.255.255")
        let mut ip6_addr = [0u8; 46];
        if *fmt as u8 == b'I' && *fmt.add(2) as u8 == b'c' {
            ip6_compressed_string(ip6_addr.as_mut_ptr() as *mut c_char, addr as *const c_char);
        } else {
            ip6_string(ip6_addr.as_mut_ptr() as *mut c_char, addr as *const c_char, fmt);
        }
        string_nocheck(buf, end, ip6_addr.as_ptr() as *const c_char, spec)
    }
}

/// `ip4_addr_string` — exact.
unsafe fn ip4_addr_string(
    buf: *mut c_char,
    end: *mut c_char,
    addr: *const u8,
    spec: PrintfSpec,
    fmt: *const c_char,
) -> *mut c_char {
    unsafe {
        // sizeof("255.255.255.255")
        let mut ip4_addr = [0u8; 16];
        ip4_string(ip4_addr.as_mut_ptr() as *mut c_char, addr, fmt);
        string_nocheck(buf, end, ip4_addr.as_ptr() as *const c_char, spec)
    }
}
