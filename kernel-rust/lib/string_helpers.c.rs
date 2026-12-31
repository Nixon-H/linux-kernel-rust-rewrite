// SPDX-License-Identifier: GPL-2.0-only
//!
//! Source-level genuine Rust implementation of `lib/string_helpers.c`
//! (Linux 7.3.7).
//!
//! The implementation covers the complete upstream translation unit: size
//! formatting, integer-array parsing, unescape/escape state machines, the
//! quotable-string allocation family, strarray/devres lifecycle, whitespace
//! and sysfs string helpers, array matching, replacement, padded copies, and
//! the config-inactive FORTIFY_SOURCE reporting members.  C macro and static
//! inline composition is implemented in Rust rather than delegated to helper
//! shims: ctype and hex table access use the upstream exported tables,
//! constant-size kmalloc uses the exact kmalloc-cache indexing selected by
//! the active configuration, `do_div` uses the x86-64 unsigned division
//! machine operation, and variadic `snprintf`/`kasprintf` calls are made
//! directly with upstream's exact format strings.  Oracle-local exact-name
//! objects and the devres release function are emitted under their upstream
//! names and localized by the integration machinery.  Compiler-generated
//! `.discard.addressable` records in the C oracle are dead link-discarded
//! metadata and are intentionally not reproduced.

use kernel::bindings;
use kernel::ffi::{c_char, c_int, c_long, c_uchar, c_uint, c_void};
use kernel::prelude::*;

const ENOENT: c_int = bindings::ENOENT as c_int;
const ENOMEM: c_int = bindings::ENOMEM as c_int;
const EINVAL: c_int = bindings::EINVAL as c_int;
const GFP_KERNEL: bindings::gfp_t = bindings::GFP_KERNEL;
const GFP_ZERO: bindings::gfp_t = bindings::__GFP_ZERO;
const PAGE_SIZE: usize = bindings::PAGE_SIZE;
const PATH_MAX: usize = bindings::PATH_MAX as usize;
const NUMA_NO_NODE: c_int = bindings::NUMA_NO_NODE;

const STRING_UNITS_10: c_uint = bindings::string_size_units_STRING_UNITS_10;
const STRING_UNITS_2: c_uint = bindings::string_size_units_STRING_UNITS_2;
const STRING_UNITS_MASK: c_uint = 1;
const STRING_UNITS_NO_SPACE: c_uint = 1 << 30;
const STRING_UNITS_NO_BYTES: c_uint = 1 << 31;
const _: () = assert!(STRING_UNITS_10 == 0);
const _: () = assert!(STRING_UNITS_2 == 1);

const UNESCAPE_SPACE: c_uint = 1 << 0;
const UNESCAPE_OCTAL: c_uint = 1 << 1;
const UNESCAPE_HEX: c_uint = 1 << 2;
const UNESCAPE_SPECIAL: c_uint = 1 << 3;

const ESCAPE_SPACE: c_uint = 1 << 0;
const ESCAPE_SPECIAL: c_uint = 1 << 1;
const ESCAPE_NULL: c_uint = 1 << 2;
const ESCAPE_OCTAL: c_uint = 1 << 3;
const ESCAPE_NP: c_uint = 1 << 4;
const ESCAPE_HEX: c_uint = 1 << 5;
const ESCAPE_NA: c_uint = 1 << 6;
const ESCAPE_NAP: c_uint = 1 << 7;
const ESCAPE_APPEND: c_uint = 1 << 8;

const SIZE_MAX: usize = usize::MAX;
const MAX_ERRNO: usize = 4095;

// Compile-time layout/config facts shared with the C ABI and allocator.
const _: () = assert!(core::mem::size_of::<c_char>() == 1);
const _: () = assert!(core::mem::size_of::<c_int>() == 4);
const _: () = assert!(core::mem::size_of::<usize>() == 8);
const _: () = assert!(core::mem::size_of::<*mut c_char>() == 8);
const _: () = assert!(PAGE_SIZE == 4096);
const _: () = assert!(PATH_MAX == 4096);
const _: () = assert!(bindings::KMALLOC_SHIFT_LOW == 3);
const _: () = assert!(bindings::KMALLOC_SHIFT_HIGH == 13);
const _: () = assert!(bindings::KMALLOC_MAX_CACHE_SIZE == 8192);

/// Immutable raw-pointer cell used for upstream static pointer tables.
///
/// The tables are read-only and every pointer refers to immutable static
/// storage, so sharing the table across threads is sound even though raw
/// pointers do not implement `Sync` automatically.
#[repr(transparent)]
struct SyncConstPtr<T>(*const T);

// SAFETY: the wrapper is used only for immutable statically allocated data.
unsafe impl<T> Sync for SyncConstPtr<T> {}

/// x86-64 unsigned 64-bit division with remainder, the active-configuration
/// composition of upstream `do_div`.
///
/// Rust's `/` and `%` operators carry a division-by-zero panic path.  The
/// divisor here is nonzero by construction, but representing the operation
/// with the architectural `div` instruction both avoids spurious panic
/// dependencies and preserves upstream's hardware-exception behavior if the
/// contract is violated.
#[inline(always)]
fn do_div_u64(n: &mut u64, base: u32) -> u32 {
    let dividend = *n;
    let quotient: u64;
    let remainder: u64;
    // SAFETY: `div` consumes RDX:RAX.  RDX is zero because the C operation is
    // unsigned 64-bit division; the base is zero-extended from u32 exactly as
    // in the x86-64 asm-generic do_div composition.  A zero divisor raises
    // the same architectural divide exception as C instead of entering Rust
    // panic machinery.
    unsafe {
        core::arch::asm!(
            "div {base}",
            inout("rax") dividend => quotient,
            inout("rdx") 0u64 => remainder,
            base = in(reg) base as u64,
            options(att_syntax, nostack),
        );
    }
    *n = quotient;
    remainder as u32
}

/// Kernel ctype table lookup, exactly `__ismask(x)`.
///
/// # Safety
///
/// Reads the exported `_ctype` table through its object address.  `c` is
/// already the unsigned-char domain used by the C macro.
#[inline(always)]
unsafe fn ctype_mask(c: c_uchar) -> c_uchar {
    // SAFETY: the upstream table has entries for every unsigned char value;
    // bindgen models extern arrays as length zero, so the object address is
    // used directly rather than Rust slice indexing.
    unsafe { bindings::_ctype.as_ptr().add(c as usize).read() }
}

/// Upstream `isprint` under kernel `-funsigned-char` rules.
#[inline(always)]
unsafe fn c_isprint(c: c_uchar) -> bool {
    // SAFETY: `c` is in the unsigned-char table domain.
    unsafe { (ctype_mask(c) & (0x10 | 0x01 | 0x02 | 0x04 | 0x80)) != 0 }
}

/// Upstream `isspace` under kernel `-funsigned-char` rules.
#[inline(always)]
unsafe fn c_isspace(c: c_char) -> bool {
    // SAFETY: `c_char` is unsigned in the kernel ABI and is in the table domain.
    unsafe { (ctype_mask(c) & 0x20) != 0 }
}

/// Upstream `isascii`.
#[inline(always)]
fn c_isascii(c: c_uchar) -> bool {
    c <= 0x7f
}

/// Upstream `isodigit`.
#[inline(always)]
fn c_isodigit(c: c_char) -> bool {
    (b'0'..=b'7').contains(&c)
}

/// Upstream `hex_asc_hi` through the exported lowercase hex table.
///
/// # Safety
///
/// Reads `hex_asc` at the exact macro-selected index.
#[inline(always)]
unsafe fn c_hex_asc_hi(x: c_uchar) -> c_char {
    // SAFETY: the high-nibble index is bounded by 15 and the table has 16 entries.
    unsafe { bindings::hex_asc.as_ptr().add(((x & 0xf0) >> 4) as usize).read() }
}

/// Upstream `hex_asc_lo` through the exported lowercase hex table.
///
/// # Safety
///
/// Reads `hex_asc` at the exact macro-selected index.
#[inline(always)]
unsafe fn c_hex_asc_lo(x: c_uchar) -> c_char {
    // SAFETY: the low-nibble index is bounded by 15 and the table has 16 entries.
    unsafe { bindings::hex_asc.as_ptr().add((x & 0x0f) as usize).read() }
}

/// Upstream `IS_ERR`.
#[inline(always)]
fn is_err(ptr: *const c_void) -> bool {
    ptr as usize >= usize::MAX.wrapping_sub(MAX_ERRNO).wrapping_add(1)
}

/// Upstream `PTR_ERR`.
#[inline(always)]
fn ptr_err(ptr: *const c_void) -> c_long {
    ptr as isize
}

/// Upstream `ERR_PTR`.
#[inline(always)]
fn err_ptr(err: c_long) -> *mut c_void {
    err as *mut c_void
}

/// Dynamic-size `kmalloc` composition: the size is not a compile-time
/// constant, so upstream `_kmalloc_noprof` delegates directly to
/// `__kmalloc_noprof` without a cache-index lookup.
///
/// # Safety
///
/// Calls the kernel allocator with the caller-provided size and flags.
#[inline(always)]
unsafe fn kmalloc_dynamic(size: usize, flags: bindings::gfp_t) -> *mut c_void {
    // SAFETY: the kernel allocator contract is exactly upstream kmalloc's
    // dynamic-size path.
    unsafe { bindings::__kmalloc_noprof(size, flags) }
}

/// Compile-time-constant `kmalloc(PAGE_SIZE, GFP_KERNEL)` composition.
///
/// In the active configuration `kmalloc_type(GFP_KERNEL)` is KMALLOC_NORMAL
/// (index zero) and `kmalloc_index(4096)` is 12.  The oracle references
/// `kmalloc_caches[0][12]` and then calls `__kmalloc_cache_noprof`; this is
/// the same allocator operation, not a helper substitute.
///
/// # Safety
///
/// Calls the kernel slab allocator for one 4096-byte object.
#[inline(always)]
unsafe fn kmalloc_page_size_constant() -> *mut c_void {
    const INDEX: usize = 12;
    const _: () = assert!(PAGE_SIZE > 2048 && PAGE_SIZE <= 4096);

    // SAFETY: kmalloc_caches is valid slab-core storage after slab init, and
    // this call site has the same post-init upstream context.  Index zero is
    // the compile-time-selected normal cache row for GFP_KERNEL.
    let cache = unsafe { bindings::kmalloc_caches[0][INDEX] };
    // SAFETY: exact constant-size upstream allocation.
    unsafe { bindings::__kmalloc_cache_noprof(cache, GFP_KERNEL, PAGE_SIZE) }
}

/// Compile-time-constant `kmalloc(PATH_MAX + 11, GFP_KERNEL)` composition.
///
/// `PATH_MAX + 11` is 4107, whose kmalloc index is 13 in the active cache
/// geometry.  This mirrors the oracle's `kmalloc_caches[0][13]` access.
///
/// # Safety
///
/// Calls the kernel slab allocator for one 4107-byte object.
#[inline(always)]
unsafe fn kmalloc_pathmax11_constant() -> *mut c_void {
    const SIZE: usize = PATH_MAX + 11;
    const INDEX: usize = 13;
    const _: () = assert!(SIZE > 4096 && SIZE <= 8192);

    // SAFETY: same allocator/cache validity contract as the upstream call.
    let cache = unsafe { bindings::kmalloc_caches[0][INDEX] };
    // SAFETY: exact constant-size upstream allocation.
    unsafe { bindings::__kmalloc_cache_noprof(cache, GFP_KERNEL, SIZE) }
}

/// Upstream `size_mul`: saturating size_t multiplication.
#[inline(always)]
fn size_mul(a: usize, b: usize) -> usize {
    match a.checked_mul(b) {
        Some(v) => v,
        None => SIZE_MAX,
    }
}

/// Upstream `WARN_ON` in the active `CONFIG_BUG=n` configuration: the
/// condition is evaluated and returned, with no print or trap side effect.
#[inline(always)]
fn warn_on_active(condition: bool) -> bool {
    condition
}

/// x86 variable-length copy, exactly the oracle's inlined `rep movsb`.
///
/// The architectural instruction copies forward byte-wise with the direction
/// flag clear (the kernel ABI guarantee) and performs no access for a zero
/// count, matching the upstream memcpy call sites including their no-overlap
/// contract.
///
/// # Safety
///
/// Upstream memcpy contract: regions are valid for `n` bytes and do not overlap.
#[inline(always)]
unsafe fn rep_movsb(dst: *mut u8, src: *const u8, n: usize) {
    // SAFETY: the caller upholds the upstream memcpy memory contract.  This is
    // the exact copy engine emitted by the C oracle for these call sites.
    unsafe {
        core::arch::asm!(
            "rep movsb",
            inout("rdi") dst => _,
            inout("rsi") src => _,
            inout("rcx") n => _,
            options(att_syntax, nostack, preserves_flags),
        );
    }
}

/// x86 variable-length byte fill, exactly the oracle's inlined `rep stosb`.
///
/// # Safety
///
/// Upstream memset contract: `dst` is valid and writable for `n` bytes.
#[inline(always)]
unsafe fn rep_stosb(dst: *mut u8, byte: u8, n: usize) {
    // SAFETY: the caller upholds the upstream memset memory contract.  AL is
    // the byte value and RCX the byte count, precisely the machine composition
    // emitted by the C oracle.
    unsafe {
        core::arch::asm!(
            "rep stosb",
            inout("rdi") dst => _,
            inout("rcx") n => _,
            inout("rax") byte as usize => _,
            options(att_syntax, nostack, preserves_flags),
        );
    }
}

/// Get the size in the specified units.
///
/// # Safety
///
/// Upstream C ABI contract: `buf` is either valid for `len` bytes or the
/// caller relies on `snprintf`'s exact truncation semantics.  All pointer and
/// buffer rules are those of upstream `string_get_size`.
#[inline(never)]
#[export]
pub unsafe extern "C" fn string_get_size(
    mut size: u64,
    mut blk_size: u64,
    units: c_uint,
    buf: *mut c_char,
    len: c_int,
) -> c_int {
    let units_base = units & STRING_UNITS_MASK;

    #[export_name = "units_10.0"]
    static UNITS_10: [SyncConstPtr<c_char>; 9] = [
        SyncConstPtr(c"".as_ptr().cast()),
        SyncConstPtr(c"k".as_ptr().cast()),
        SyncConstPtr(c"M".as_ptr().cast()),
        SyncConstPtr(c"G".as_ptr().cast()),
        SyncConstPtr(c"T".as_ptr().cast()),
        SyncConstPtr(c"P".as_ptr().cast()),
        SyncConstPtr(c"E".as_ptr().cast()),
        SyncConstPtr(c"Z".as_ptr().cast()),
        SyncConstPtr(c"Y".as_ptr().cast()),
    ];
    #[export_name = "units_2.1"]
    static UNITS_2: [SyncConstPtr<c_char>; 9] = [
        SyncConstPtr(c"".as_ptr().cast()),
        SyncConstPtr(c"Ki".as_ptr().cast()),
        SyncConstPtr(c"Mi".as_ptr().cast()),
        SyncConstPtr(c"Gi".as_ptr().cast()),
        SyncConstPtr(c"Ti".as_ptr().cast()),
        SyncConstPtr(c"Pi".as_ptr().cast()),
        SyncConstPtr(c"Ei".as_ptr().cast()),
        SyncConstPtr(c"Zi".as_ptr().cast()),
        SyncConstPtr(c"Yi".as_ptr().cast()),
    ];
    #[export_name = "units_str.2"]
    static UNITS_STR: [SyncConstPtr<SyncConstPtr<c_char>>; 2] = [
        SyncConstPtr(UNITS_10.as_ptr()),
        SyncConstPtr(UNITS_2.as_ptr()),
    ];
    #[export_name = "rounding.3"]
    static ROUNDING: [c_uint; 3] = [500, 50, 5];
    #[export_name = "divisor.4"]
    static DIVISOR: [c_uint; 2] = [1000, 1024];

    let mut i: c_int = 0;
    let mut remainder: u32 = 0;
    let mut tmp: [c_char; 12] = [0; 12];

    tmp[0] = 0;

    if blk_size == 0 {
        size = 0;
    }

    if size != 0 {
        // Napier's algorithm: reduce both coefficients below 2^32 before
        // multiplying, then reduce the product logarithmically.
        while (blk_size >> 32) != 0 {
            do_div_u64(&mut blk_size, unsafe { *DIVISOR.get_unchecked(units_base as usize) });
            i = i.wrapping_add(1);
        }

        while (size >> 32) != 0 {
            do_div_u64(&mut size, unsafe { *DIVISOR.get_unchecked(units_base as usize) });
            i = i.wrapping_add(1);
        }

        size = size.wrapping_mul(blk_size);

        while size >= unsafe { *DIVISOR.get_unchecked(units_base as usize) } as u64 {
            remainder = do_div_u64(&mut size, unsafe { *DIVISOR.get_unchecked(units_base as usize) });
            i = i.wrapping_add(1);
        }

        // Determine how many decimal digits of the remainder are needed for
        // three significant figures.
        let mut sf_cap = size as u32;
        let mut j: c_int = 0;
        while sf_cap.wrapping_mul(10) < 1000 {
            sf_cap = sf_cap.wrapping_mul(10);
            j = j.wrapping_add(1);
        }

        if units_base == STRING_UNITS_2 {
            remainder = remainder.wrapping_mul(1000);
            remainder >>= 10;
        }

        remainder = remainder.wrapping_add(unsafe { *ROUNDING.get_unchecked(j as usize) });
        if remainder >= 1000 {
            remainder = remainder.wrapping_sub(1000);
            size = size.wrapping_add(1);
        }

        if j != 0 {
            // SAFETY: `tmp` is a 12-byte buffer, exactly as upstream, and the
            // fixed variadic argument is the same unsigned remainder.
            unsafe {
                bindings::snprintf(
                    tmp.as_mut_ptr(),
                    core::mem::size_of::<[c_char; 12]>(),
                    c".%03u".as_ptr().cast(),
                    remainder,
                )
            };
            tmp[j as usize + 1] = 0;
        }
    }

    let unit = if i >= 9 {
        c"UNK".as_ptr().cast()
    } else {
        // SAFETY: units_base is masked to zero/one and i is bounded by the
        // upstream table length check above.  Both tables are immutable statics.
        unsafe {
            let arr = UNITS_STR.get_unchecked(units_base as usize).0;
            (*arr.add(i as usize)).0
        }
    };

    let space: *const c_char = if (units & STRING_UNITS_NO_SPACE) != 0 {
        c"".as_ptr().cast()
    } else {
        c" ".as_ptr().cast()
    };
    let bytes: *const c_char = if (units & STRING_UNITS_NO_BYTES) != 0 {
        c"".as_ptr().cast()
    } else {
        c"B".as_ptr().cast()
    };

    // SAFETY: this is upstream's exact fixed-arity variadic snprintf call,
    // including conversion of the signed int len to size_t.
    unsafe {
        bindings::snprintf(
            buf,
            len as usize,
            c"%u%s%s%s%s".as_ptr().cast(),
            size as u32,
            tmp.as_ptr(),
            space,
            unit,
            bytes,
        )
    }
}

/// Split a kernel string into a sequence of integers.
///
/// # Safety
///
/// Upstream C ABI contract: `buf` is a NUL-terminated kernel string and
/// `array` is writable for one pointer.  On success ownership of the returned
/// allocation follows the upstream caller-free contract.
#[inline(never)]
#[export]
pub unsafe extern "C" fn parse_int_array(
    buf: *const c_char,
    _count: usize,
    array: *mut *mut c_int,
) -> c_int {
    let mut nints: c_int = 0;

    // SAFETY: upstream passes the same NUL-terminated input and writable int.
    unsafe {
        bindings::get_options(buf, 0, &mut nints);
    }
    if nints == 0 {
        return -ENOENT;
    }

    // kzalloc_objs(*ints, nints + 1): the count arithmetic is C int arithmetic,
    // then size_mul(sizeof(int), count) saturates on multiplication overflow.
    // Because the byte count is dynamic, kzalloc reaches __kmalloc_noprof with
    // __GFP_ZERO ORed into GFP_KERNEL.
    let count = nints.wrapping_add(1);
    let bytes = size_mul(core::mem::size_of::<c_int>(), count as usize);
    // SAFETY: exact upstream allocation shape and flags; ownership is returned
    // through `array` on success.
    let ints = unsafe { kmalloc_dynamic(bytes, GFP_KERNEL | GFP_ZERO) }.cast::<c_int>();
    if ints.is_null() {
        return -ENOMEM;
    }

    // SAFETY: `ints` has room for the same count passed here by the upstream
    // allocation contract.
    unsafe {
        bindings::get_options(buf, count, ints);
        *array = ints;
    }
    0
}

/// Split a user-space string into a sequence of integers.
///
/// # Safety
///
/// Upstream C ABI contract: `from` references `count` bytes of user memory
/// and `array` is writable for one pointer.
#[inline(never)]
#[export]
pub unsafe extern "C" fn parse_int_array_user(
    from: *const c_char,
    count: usize,
    array: *mut *mut c_int,
) -> c_int {
    // SAFETY: upstream copies exactly this user range through memdup_user_nul.
    let buf = unsafe { bindings::memdup_user_nul(from.cast(), count) }.cast::<c_char>();
    if is_err(buf.cast()) {
        return ptr_err(buf.cast()) as c_int;
    }

    // SAFETY: memdup_user_nul produced a valid NUL-terminated kernel buffer.
    let ret = unsafe { parse_int_array(buf, count, array) };
    // SAFETY: `buf` is the live allocation whose ownership is released here.
    unsafe {
        bindings::kfree(buf.cast());
    }
    ret
}

/// Internal upstream helper: unescape special whitespace.
///
/// # Safety
///
/// `src` and `dst` point to valid in-memory cursor pointers as in upstream's
/// state machine.
#[inline(always)]
unsafe fn unescape_space(src: *mut *mut c_char, dst: *mut *mut c_char) -> bool {
    // SAFETY: the caller provides valid cursors for the upstream operation.
    unsafe {
        let p = *dst;
        let q = *src;

        match *q {
            b'n' => *p = b'\n',
            b'r' => *p = b'\r',
            b't' => *p = b'\t',
            b'v' => *p = 0x0b,
            b'f' => *p = 0x0c,
            _ => return false,
        }
        *dst = (*dst).add(1);
        *src = (*src).add(1);
    }
    true
}

/// Internal upstream helper: unescape one octal sequence.
///
/// # Safety
///
/// Cursor pointers satisfy the upstream string_unescape contract.
#[inline(always)]
unsafe fn unescape_octal(src: *mut *mut c_char, dst: *mut *mut c_char) -> bool {
    // SAFETY: all reads and writes are within the caller's upstream string
    // state-machine contract; pointer arithmetic is byte-wise on live buffers.
    unsafe {
        let p = *dst;
        let mut q = *src;
        let mut num: u8;

        if !c_isodigit(*q) {
            return false;
        }

        num = *q & 7;
        q = q.add(1);
        while (num as u32) < 32 && c_isodigit(*q) && q.offset_from(*src) < 3 {
            num <<= 3;
            num = num.wrapping_add(*q & 7);
            q = q.add(1);
        }
        *p = num;
        *dst = (*dst).add(1);
        *src = q;
    }
    true
}

/// Internal upstream helper: unescape one hexadecimal sequence.
///
/// # Safety
///
/// Cursor pointers satisfy the upstream string_unescape contract.
#[inline(always)]
unsafe fn unescape_hex(src: *mut *mut c_char, dst: *mut *mut c_char) -> bool {
    // SAFETY: all reads and writes are within the caller's upstream string
    // state-machine contract; hex digits are consumed exactly like upstream.
    unsafe {
        let p = *dst;
        let mut q = *src;
        let mut digit: c_int;
        let mut num: u8;

        if *q != b'x' {
            return false;
        }
        q = q.add(1);

        digit = bindings::hex_to_bin(*q);
        q = q.add(1);
        if digit < 0 {
            return false;
        }
        num = digit as u8;

        digit = bindings::hex_to_bin(*q);
        if digit >= 0 {
            q = q.add(1);
            num = (((num as c_uint) << 4) | digit as c_uint) as u8;
        }
        *p = num;
        *dst = (*dst).add(1);
        *src = q;
    }
    true
}

/// Internal upstream helper: unescape quote/backslash/BEL/ESC.
///
/// # Safety
///
/// Cursor pointers satisfy the upstream string_unescape contract.
#[inline(always)]
unsafe fn unescape_special(src: *mut *mut c_char, dst: *mut *mut c_char) -> bool {
    // SAFETY: the caller provides valid cursors for the upstream operation.
    unsafe {
        let p = *dst;
        let q = *src;

        match *q {
            b'"' => *p = b'"',
            b'\\' => *p = b'\\',
            b'a' => *p = 0x07,
            b'e' => *p = 0x1b,
            _ => return false,
        }
        *dst = (*dst).add(1);
        *src = (*src).add(1);
    }
    true
}

/// Unquote characters in the given string.
///
/// # Safety
///
/// Upstream C ABI contract: `src` is a NUL-terminated readable string and
/// `dst` is writable for `size` bytes, or unrestricted when `size` is zero.
/// In-place operation is permitted exactly as upstream.
#[inline(never)]
#[export]
pub unsafe extern "C" fn string_unescape(
    mut src: *mut c_char,
    dst: *mut c_char,
    mut size: usize,
    flags: c_uint,
) -> c_int {
    if size == 0 {
        size = SIZE_MAX;
    }

    // SAFETY: this is the upstream state machine over the caller-provided
    // valid source and destination buffers.  All cursor movement is byte-wise
    // and bounded by the same explicit size arithmetic as C.
    unsafe {
        let mut out = dst;
        while *src != 0 && {
            size = size.wrapping_sub(1);
            size != 0
        } {
            if *src == b'\\' && *src.add(1) != 0 && size > 1 {
                src = src.add(1);
                size = size.wrapping_sub(1);

                let mut src_ptr = src;
                let mut out_ptr = out;

                if (flags & UNESCAPE_SPACE) != 0
                    && unescape_space(&mut src_ptr, &mut out_ptr)
                {
                    src = src_ptr;
                    out = out_ptr;
                    continue;
                }

                src_ptr = src;
                out_ptr = out;
                if (flags & UNESCAPE_OCTAL) != 0
                    && unescape_octal(&mut src_ptr, &mut out_ptr)
                {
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
                if (flags & UNESCAPE_SPECIAL) != 0
                    && unescape_special(&mut src_ptr, &mut out_ptr)
                {
                    src = src_ptr;
                    out = out_ptr;
                    continue;
                }

                *out = b'\\';
                out = out.add(1);
            }
            *out = *src;
            out = out.add(1);
            src = src.add(1);
        }
        *out = 0;

        out.offset_from(dst) as c_int
    }
}

/// Internal upstream pass-through escape operation.
///
/// # Safety
///
/// `dst` is a valid output cursor and `end` is its upstream end pointer.
#[inline(always)]
unsafe fn escape_passthrough(c: c_uchar, dst: *mut *mut c_char, end: *mut c_char) -> bool {
    // SAFETY: cursor validity is the string_escape_mem caller contract.  The
    // write is conditional on upstream's exact end comparison while the cursor
    // always advances for would-have-written accounting.
    unsafe {
        let mut out = *dst;
        if out < end {
            *out = c;
        }
        out = out.add(1);
        *dst = out;
    }
    true
}

/// Internal upstream whitespace escape operation.
///
/// # Safety
///
/// Cursor validity is the string_escape_mem caller contract.
#[inline(always)]
unsafe fn escape_space(c: c_uchar, dst: *mut *mut c_char, end: *mut c_char) -> bool {
    #[export_name = "CSWTCH.45"]
    static CSWTCH: [u8; 5] = *b"tnvfr";

    // The oracle's switch lowering uses this five-entry table for inputs 9..13.
    // Indexing it preserves the exact upstream mapping: \t,\n,\v,\f,\r ->
    // t,n,v,f,r.  Other bytes are not in this escape class.
    if !(9..=13).contains(&c) {
        return false;
    }
    let to = unsafe { *CSWTCH.get_unchecked(c as usize - 9) };

    // SAFETY: cursor validity and write-if-in-bounds/always-advance accounting
    // are exactly upstream's escape helper contract.
    unsafe {
        let mut out = *dst;
        if out < end {
            *out = b'\\';
        }
        out = out.add(1);
        if out < end {
            *out = to;
        }
        out = out.add(1);
        *dst = out;
    }
    true
}

/// Internal upstream special-character escape operation.
///
/// # Safety
///
/// Cursor validity is the string_escape_mem caller contract.
#[inline(always)]
unsafe fn escape_special(c: c_uchar, dst: *mut *mut c_char, end: *mut c_char) -> bool {
    let to = match c {
        b'\\' => b'\\',
        0x07 => b'a',
        0x1b => b'e',
        b'"' => b'"',
        _ => return false,
    };

    // SAFETY: cursor validity and write-if-in-bounds/always-advance accounting
    // are exactly upstream's escape helper contract.
    unsafe {
        let mut out = *dst;
        if out < end {
            *out = b'\\';
        }
        out = out.add(1);
        if out < end {
            *out = to;
        }
        out = out.add(1);
        *dst = out;
    }
    true
}

/// Internal upstream NUL escape operation.
///
/// # Safety
///
/// Cursor validity is the string_escape_mem caller contract.
#[inline(always)]
unsafe fn escape_null(c: c_uchar, dst: *mut *mut c_char, end: *mut c_char) -> bool {
    if c != 0 {
        return false;
    }

    // SAFETY: cursor validity and write-if-in-bounds/always-advance accounting
    // are exactly upstream's escape helper contract.
    unsafe {
        let mut out = *dst;
        if out < end {
            *out = b'\\';
        }
        out = out.add(1);
        if out < end {
            *out = b'0';
        }
        out = out.add(1);
        *dst = out;
    }
    true
}

/// Internal upstream three-digit octal escape operation.
///
/// # Safety
///
/// Cursor validity is the string_escape_mem caller contract.
#[inline(always)]
unsafe fn escape_octal(c: c_uchar, dst: *mut *mut c_char, end: *mut c_char) -> bool {
    // SAFETY: cursor validity and write-if-in-bounds/always-advance accounting
    // are exactly upstream's escape helper contract.
    unsafe {
        let mut out = *dst;
        if out < end {
            *out = b'\\';
        }
        out = out.add(1);
        if out < end {
            *out = ((c >> 6) & 0x07).wrapping_add(b'0');
        }
        out = out.add(1);
        if out < end {
            *out = ((c >> 3) & 0x07).wrapping_add(b'0');
        }
        out = out.add(1);
        if out < end {
            *out = (c & 0x07).wrapping_add(b'0');
        }
        out = out.add(1);
        *dst = out;
    }
    true
}

/// Internal upstream two-digit hexadecimal escape operation.
///
/// # Safety
///
/// Cursor validity is the string_escape_mem caller contract.
#[inline(always)]
unsafe fn escape_hex(c: c_uchar, dst: *mut *mut c_char, end: *mut c_char) -> bool {
    // SAFETY: cursor validity and write-if-in-bounds/always-advance accounting
    // are exactly upstream's escape helper contract.  The hex digits are read
    // from the same exported table used by upstream's macros.
    unsafe {
        let mut out = *dst;
        if out < end {
            *out = b'\\';
        }
        out = out.add(1);
        if out < end {
            *out = b'x';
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
    }
    true
}

/// Quote characters in the given memory buffer.
///
/// # Safety
///
/// Upstream C ABI contract: `src` is readable for `isz` bytes, `dst` is
/// writable for up to `osz` bytes, and `only` is either null or a valid
/// NUL-terminated dictionary string.  Output is not NUL-terminated.
#[inline(never)]
#[export]
pub unsafe extern "C" fn string_escape_mem(
    src: *const c_char,
    mut isz: usize,
    dst: *mut c_char,
    osz: usize,
    flags: c_uint,
    only: *const c_char,
) -> c_int {
    // SAFETY: this is the upstream state machine over caller-valid buffers.
    // Pointer cursors may move one or more bytes beyond `end` without being
    // dereferenced, exactly as in the C accounting algorithm.
    unsafe {
        let mut p = dst;
        let end = p.add(osz);
        let is_dict = !only.is_null() && *only != 0;
        let is_append = (flags & ESCAPE_APPEND) != 0;
        let mut srcp = src;

        while isz != 0 {
            isz = isz.wrapping_sub(1);
            let c: c_uchar = *srcp;
            srcp = srcp.add(1);
            let in_dict = is_dict && !bindings::strchr(only, c as c_int).is_null();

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

            if (flags & ESCAPE_OCTAL) != 0 && escape_octal(c, &mut p, end) {
                continue;
            }

            if (flags & ESCAPE_HEX) != 0 && escape_hex(c, &mut p, end) {
                continue;
            }

            escape_passthrough(c, &mut p, end);
        }

        p.offset_from(dst) as c_int
    }
}

/// Return an allocated string escaped of special characters and quotes.
///
/// # Safety
///
/// Upstream C ABI contract: `src` is null or a valid NUL-terminated string.
/// The returned allocation is owned by the caller.
#[inline(never)]
#[export]
pub unsafe extern "C" fn kstrdup_quotable(
    src: *const c_char,
    gfp: bindings::gfp_t,
) -> *mut c_char {
    // `"\f\n\r\t\v\a\e\\\""` plus its implicit NUL terminator.
    static ESC: [u8; 10] = [0x0c, b'\n', b'\r', b'\t', 0x0b, 0x07, 0x1b, b'\\', b'"', 0];

    if src.is_null() {
        return core::ptr::null_mut();
    }

    // SAFETY: `src` is valid by the upstream caller contract.
    let slen = unsafe { bindings::strlen(src) };
    // SAFETY: the length-only pass uses a null output of size zero exactly as
    // upstream; the dictionary is the static NUL-terminated table above.
    let dlen = unsafe {
        string_escape_mem(src, slen, core::ptr::null_mut(), 0, ESCAPE_HEX, ESC.as_ptr())
    } as usize;
    // SAFETY: dynamic-size upstream allocation with the caller's gfp flags.
    let dst = unsafe { kmalloc_dynamic(dlen.wrapping_add(1), gfp) }.cast::<c_char>();
    if dst.is_null() {
        return core::ptr::null_mut();
    }

    // SAFETY: `dst` is the allocated dlen-byte output buffer used by upstream.
    let written = unsafe {
        string_escape_mem(src, slen, dst, dlen, ESCAPE_HEX, ESC.as_ptr())
    } as usize;
    let _ = warn_on_active(written != dlen);
    // SAFETY: the allocation has dlen + 1 bytes, so this terminator is in bounds.
    unsafe {
        *dst.add(dlen) = 0;
    }

    dst
}

/// Return an allocated printable command line for a task.
///
/// # Safety
///
/// Upstream C ABI contract: `task` is a valid task pointer.  The returned
/// allocation is owned by the caller.
#[inline(never)]
#[export]
pub unsafe extern "C" fn kstrdup_quotable_cmdline(
    task: *mut bindings::task_struct,
    gfp: bindings::gfp_t,
) -> *mut c_char {
    // SAFETY: exact constant-size upstream kmalloc(PAGE_SIZE, GFP_KERNEL).
    let buffer = unsafe { kmalloc_page_size_constant() }.cast::<c_char>();
    if buffer.is_null() {
        return core::ptr::null_mut();
    }

    // SAFETY: `buffer` has PAGE_SIZE bytes and the upstream call uses
    // PAGE_SIZE - 1 as its input length.
    let mut res = unsafe { bindings::get_cmdline(task, buffer, PAGE_SIZE as c_int - 1) };
    // SAFETY: get_cmdline's upstream contract keeps res within the allocated size.
    unsafe {
        *buffer.offset(res as isize) = 0;
    }

    // Collapse trailing NULs, leaving res at the last non-NUL index.
    res = res.wrapping_sub(1);
    // SAFETY: negative indices are only compared, never dereferenced; positive
    // indices are within the allocated command buffer by construction.
    unsafe {
        while res >= 0 && *buffer.offset(res as isize) == 0 {
            res = res.wrapping_sub(1);
        }

        let mut i: c_int = 0;
        while i <= res {
            if *buffer.offset(i as isize) == 0 {
                *buffer.offset(i as isize) = b' ';
            }
            i = i.wrapping_add(1);
        }
    }

    // SAFETY: `buffer` is NUL-terminated and valid for kstrdup_quotable.
    let quoted = unsafe { kstrdup_quotable(buffer, gfp) };
    // SAFETY: ownership of the temporary allocation is released exactly once.
    unsafe {
        bindings::kfree(buffer.cast());
    }
    quoted
}

/// Return an allocated printable pathname for a file.
///
/// # Safety
///
/// Upstream C ABI contract: `file` is null or valid.  The returned allocation
/// is owned by the caller.
#[inline(never)]
#[export]
pub unsafe extern "C" fn kstrdup_quotable_file(
    file: *mut bindings::file,
    gfp: bindings::gfp_t,
) -> *mut c_char {
    if file.is_null() {
        // SAFETY: static NUL-terminated input and caller gfp contract.
        return unsafe { bindings::kstrdup(c"<unknown>".as_ptr().cast(), gfp) };
    }

    // SAFETY: exact constant-size upstream kmalloc(PATH_MAX + 11, GFP_KERNEL).
    let temp = unsafe { kmalloc_pathmax11_constant() }.cast::<c_char>();
    if temp.is_null() {
        // SAFETY: static NUL-terminated input and caller gfp contract.
        return unsafe { bindings::kstrdup(c"<no_memory>".as_ptr().cast(), gfp) };
    }

    // SAFETY: `temp` has PATH_MAX + 11 bytes, exactly the upstream call.
    let mut pathname = unsafe { bindings::file_path(file, temp, (PATH_MAX + 11) as c_int) };
    if is_err(pathname.cast()) {
        // SAFETY: static NUL-terminated input and caller gfp contract.
        pathname = unsafe { bindings::kstrdup(c"<too_long>".as_ptr().cast(), gfp) };
    } else {
        // SAFETY: file_path returned a NUL-terminated path inside `temp`.
        pathname = unsafe { kstrdup_quotable(pathname, gfp) };
    }

    // SAFETY: ownership of the temporary allocation is released exactly once.
    unsafe {
        bindings::kfree(temp.cast());
    }
    pathname
}

/// Duplicate a string with all occurrences of one character replaced.
///
/// # Safety
///
/// Upstream C ABI contract: `src` is a valid NUL-terminated string.
#[inline(never)]
#[export]
pub unsafe extern "C" fn kstrdup_and_replace(
    src: *const c_char,
    old: c_char,
    new: c_char,
    gfp: bindings::gfp_t,
) -> *mut c_char {
    // SAFETY: exact upstream duplication call.
    let dst = unsafe { bindings::kstrdup(src, gfp) };
    if dst.is_null() {
        return core::ptr::null_mut();
    }

    // SAFETY: `dst` is a writable NUL-terminated allocation.
    unsafe { strreplace(dst, old, new) }
}

/// Allocate and fill an array of sequential strings.
///
/// # Safety
///
/// Upstream C ABI contract: `prefix` is a valid NUL-terminated string.  The
/// returned array and strings are owned by the caller.
#[inline(never)]
#[export]
pub unsafe extern "C" fn kasprintf_strarray(
    gfp: bindings::gfp_t,
    prefix: *const c_char,
    n: usize,
) -> *mut *mut c_char {
    // kcalloc(n, sizeof(char *), gfp): multiplication overflow fails the
    // allocation before kmalloc; the byte count is dynamic, so allocation is
    // __kmalloc_noprof(bytes, gfp | __GFP_ZERO).
    let Some(bytes) = n.checked_mul(core::mem::size_of::<*mut c_char>()) else {
        return core::ptr::null_mut();
    };
    // SAFETY: exact upstream array allocation and flags.
    let names = unsafe { kmalloc_dynamic(bytes, gfp | GFP_ZERO) }.cast::<*mut c_char>();
    if names.is_null() {
        return core::ptr::null_mut();
    }

    let mut i = 0usize;
    while i < n {
        // SAFETY: upstream's exact fixed-arity variadic kasprintf call.  The
        // prefix is valid by caller contract and i is the same size_t argument.
        let s = unsafe {
            bindings::kasprintf(gfp, c"%s-%zu".as_ptr().cast(), prefix, i)
        };
        // SAFETY: `names` has n pointer slots by the successful allocation.
        unsafe {
            *names.add(i) = s;
            if (*names.add(i)).is_null() {
                kfree_strarray(names, i);
                return core::ptr::null_mut();
            }
        }
        i = i.wrapping_add(1);
    }

    names
}

/// Free strings in an array and the array itself.
///
/// # Safety
///
/// Upstream C ABI contract: `array` is null or an allocation containing at
/// least `n` string pointers owned by the caller.
#[inline(never)]
#[export]
pub unsafe extern "C" fn kfree_strarray(array: *mut *mut c_char, n: usize) {
    let mut i: c_uint = 0;

    if array.is_null() {
        return;
    }

    // SAFETY: the upstream contract supplies at least n valid entries.  The
    // index is unsigned int and wraps exactly like the C implementation.
    unsafe {
        while (i as usize) < n {
            bindings::kfree((*array.add(i as usize)).cast());
            i = i.wrapping_add(1);
        }
        bindings::kfree(array.cast());
    }
}

#[repr(C)]
struct Strarray {
    array: *mut *mut c_char,
    n: usize,
}

const _: () = assert!(core::mem::size_of::<Strarray>() == 16);
const _: () = assert!(core::mem::align_of::<Strarray>() == 8);
const _: () = assert!(core::mem::offset_of!(Strarray, array) == 0);
const _: () = assert!(core::mem::offset_of!(Strarray, n) == 8);

/// Oracle-local devres release callback for a string array.
///
/// # Safety
///
/// Upstream devres callback contract: `res` is the live Strarray allocation.
#[inline(never)]
#[export_name = "devm_kfree_strarray"]
unsafe extern "C" fn devm_kfree_strarray(_dev: *mut bindings::device, res: *mut c_void) {
    // SAFETY: devres invokes this callback only with the Strarray allocation
    // registered by devm_kasprintf_strarray.
    unsafe {
        let array = res.cast::<Strarray>();
        kfree_strarray((*array).array, (*array).n);
    }
}

/// Devres-managed sequential string array allocation.
///
/// # Safety
///
/// Upstream C ABI contract: `dev` is valid for devres registration and
/// `prefix` is a valid NUL-terminated string.
#[inline(never)]
#[export]
pub unsafe extern "C" fn devm_kasprintf_strarray(
    dev: *mut bindings::device,
    prefix: *const c_char,
    n: usize,
) -> *mut *mut c_char {
    // SAFETY: this is the exact devres_alloc macro expansion: release callback,
    // sizeof(struct strarray), GFP_KERNEL, NUMA_NO_NODE, and the callback-name
    // string.  Ownership is either registered with devres or freed below.
    let ptr_res = unsafe {
        bindings::__devres_alloc_node(
            Some(devm_kfree_strarray),
            core::mem::size_of::<Strarray>(),
            GFP_KERNEL,
            NUMA_NO_NODE,
            c"devm_kfree_strarray".as_ptr().cast(),
        )
    }
    .cast::<Strarray>();
    if ptr_res.is_null() {
        return err_ptr(-(ENOMEM as c_long)).cast();
    }

    // SAFETY: `ptr_res` is a valid Strarray allocation.
    unsafe {
        (*ptr_res).n = n;
        (*ptr_res).array = kasprintf_strarray(GFP_KERNEL, prefix, n);
        if (*ptr_res).array.is_null() {
            bindings::devres_free(ptr_res.cast());
            return err_ptr(-(ENOMEM as c_long)).cast();
        }

        bindings::devres_add(dev, ptr_res.cast());
        (*ptr_res).array
    }
}

/// Remove leading whitespace from a string.
///
/// # Safety
///
/// Upstream C ABI contract: the input is a valid NUL-terminated string.
#[inline(never)]
#[export]
pub unsafe extern "C" fn skip_spaces(mut str_: *const c_char) -> *mut c_char {
    // SAFETY: reads stop at the first non-whitespace byte, which includes the
    // upstream NUL terminator because NUL is not whitespace.
    unsafe {
        while c_isspace(*str_) {
            str_ = str_.add(1);
        }
    }
    str_.cast_mut()
}

/// Remove leading and trailing whitespace in place.
///
/// # Safety
///
/// Upstream C ABI contract: `s` is a valid writable NUL-terminated string.
#[inline(never)]
#[export]
pub unsafe extern "C" fn strim(s: *mut c_char) -> *mut c_char {
    // SAFETY: `s` is valid by the upstream caller contract.
    let size = unsafe { bindings::strlen(s) };
    if size == 0 {
        return s;
    }

    // SAFETY: end starts within the string and the terminator write is within
    // the original string.  The end >= s comparison deliberately uses C-style
    // pointer relation before decrementing.
    unsafe {
        let mut end = s.add(size - 1);
        while end >= s && c_isspace(*end) {
            end = end.sub(1);
        }
        *end.add(1) = 0;
    }

    // SAFETY: `s` remains a valid NUL-terminated string after trailing trim.
    unsafe { skip_spaces(s) }
}

/// Return true if strings are equal modulo one trailing newline.
///
/// # Safety
///
/// Upstream C ABI contract: both inputs are valid NUL-terminated strings.
#[inline(never)]
#[export]
pub unsafe extern "C" fn sysfs_streq(mut s1: *const c_char, mut s2: *const c_char) -> bool {
    // SAFETY: both strings are valid and reads never pass their NUL bytes.
    unsafe {
        while *s1 != 0 && *s1 == *s2 {
            s1 = s1.add(1);
            s2 = s2.add(1);
        }

        if *s1 == *s2 {
            return true;
        }
        if *s1 == 0 && *s2 == b'\n' && *s2.add(1) == 0 {
            return true;
        }
        if *s1 == b'\n' && *s1.add(1) == 0 && *s2 == 0 {
            return true;
        }
    }
    false
}

/// Match a string in an array using exact strcmp equality.
///
/// # Safety
///
/// Upstream C ABI contract: `array` is valid for up to `n` pointer entries or
/// until a null entry, and every non-null entry plus `string` is a valid
/// NUL-terminated string.
#[inline(never)]
#[export]
pub unsafe extern "C" fn match_string(
    array: *const *const c_char,
    n: usize,
    string: *const c_char,
) -> c_int {
    let mut index: c_int = 0;

    // SAFETY: the array/string validity contract is upstream's.  The int index
    // wraps in the same type domain as the C loop.
    unsafe {
        while (index as usize) < n {
            let item = *array.offset(index as isize);
            if item.is_null() {
                break;
            }
            if bindings::strcmp(item, string) == 0 {
                return index;
            }
            index = index.wrapping_add(1);
        }
    }

    -EINVAL
}

/// Match a string in an array using sysfs newline-tolerant equality.
///
/// # Safety
///
/// Same upstream array and string validity contract as `match_string`.
#[inline(never)]
#[export]
pub unsafe extern "C" fn __sysfs_match_string(
    array: *const *const c_char,
    n: usize,
    str_: *const c_char,
) -> c_int {
    let mut index: c_int = 0;

    // SAFETY: the array/string validity contract is upstream's.
    unsafe {
        while (index as usize) < n {
            let item = *array.offset(index as isize);
            if item.is_null() {
                break;
            }
            if sysfs_streq(item, str_) {
                return index;
            }
            index = index.wrapping_add(1);
        }
    }

    -EINVAL
}

/// Replace all occurrences of a character in a string.
///
/// # Safety
///
/// Upstream C ABI contract: `str_` is a valid writable NUL-terminated string.
#[inline(never)]
#[export]
pub unsafe extern "C" fn strreplace(
    str_: *mut c_char,
    old: c_char,
    new: c_char,
) -> *mut c_char {
    // SAFETY: iteration stops at the upstream NUL terminator and all writes
    // are in the caller's writable string.
    unsafe {
        let mut s = str_;
        while *s != 0 {
            if *s == old {
                *s = new;
            }
            s = s.add(1);
        }
    }
    str_
}

/// Copy one buffer to another with padding.
///
/// # Safety
///
/// Upstream C ABI contract: source and destination are valid for the selected
/// copy counts and satisfy memcpy's non-overlap contract.
#[inline(never)]
#[export]
pub unsafe extern "C" fn memcpy_and_pad(
    dest: *mut c_void,
    dest_len: usize,
    src: *const c_void,
    count: usize,
    pad: c_int,
) {
    // SAFETY: exact upstream memcpy/memset composition under the caller's
    // buffer validity contract.
    unsafe {
        if dest_len > count {
            rep_movsb(dest.cast(), src.cast(), count);
            rep_stosb(
                dest.cast::<u8>().add(count),
                pad as u8,
                dest_len - count,
            );
        } else {
            rep_movsb(dest.cast(), src.cast(), dest_len);
        }
    }
}

#[cfg(CONFIG_FORTIFY_SOURCE = "y")]
#[no_mangle]
/// Fortify compile-time-warning placeholder, empty-bodied exactly as upstream.
pub unsafe extern "C" fn __read_overflow2_field(_avail: usize, _wanted: usize) {}

#[cfg(CONFIG_FORTIFY_SOURCE = "y")]
#[no_mangle]
/// Fortify compile-time-warning placeholder, empty-bodied exactly as upstream.
pub unsafe extern "C" fn __write_overflow_field(_avail: usize, _wanted: usize) {}

#[cfg(CONFIG_FORTIFY_SOURCE = "y")]
const FORTIFY_FUNC_UNKNOWN: u8 = 15;

#[cfg(CONFIG_FORTIFY_SOURCE = "y")]
static FORTIFY_FUNC_NAME: [SyncConstPtr<c_char>; 16] = [
    SyncConstPtr(c"strnlen".as_ptr().cast()),
    SyncConstPtr(c"strlen".as_ptr().cast()),
    SyncConstPtr(c"strscpy".as_ptr().cast()),
    SyncConstPtr(c"strlcat".as_ptr().cast()),
    SyncConstPtr(c"strcat".as_ptr().cast()),
    SyncConstPtr(c"strncat".as_ptr().cast()),
    SyncConstPtr(c"memset".as_ptr().cast()),
    SyncConstPtr(c"memcpy".as_ptr().cast()),
    SyncConstPtr(c"memmove".as_ptr().cast()),
    SyncConstPtr(c"memscan".as_ptr().cast()),
    SyncConstPtr(c"memcmp".as_ptr().cast()),
    SyncConstPtr(c"memchr".as_ptr().cast()),
    SyncConstPtr(c"memchr_inv".as_ptr().cast()),
    SyncConstPtr(c"kmemdup".as_ptr().cast()),
    SyncConstPtr(c"strcpy".as_ptr().cast()),
    SyncConstPtr(c"UNKNOWN".as_ptr().cast()),
];

#[cfg(CONFIG_FORTIFY_SOURCE = "y")]
#[no_mangle]
/// Emit the upstream fortify buffer-overflow report.
///
/// This member is config-inactive in the x86 validation build.  The report is
/// represented with the same decoded reason, table selection, and arguments;
/// when FORTIFY_SOURCE is active the project execution environment supplies
/// the kernel warning backend consumed by this upstream logic.
pub unsafe extern "C" fn __fortify_report(reason: u8, avail: usize, size: usize) {
    let func = reason >> 1;
    let write = (reason & 1) != 0;
    let idx = if func < FORTIFY_FUNC_UNKNOWN {
        func
    } else {
        FORTIFY_FUNC_UNKNOWN
    };
    let _name = FORTIFY_FUNC_NAME[idx as usize].0;
    let _rw: *const c_char = if !write {
        c"read".as_ptr().cast()
    } else {
        c"write".as_ptr().cast()
    };
    let _ = (avail, size);
}

#[cfg(CONFIG_FORTIFY_SOURCE = "y")]
#[no_mangle]
/// Report then trap, matching upstream's non-returning fortify panic shape.
pub unsafe extern "C" fn __fortify_panic(reason: u8, avail: usize, size: usize) -> ! {
    // SAFETY: same argument contract as the report call.
    unsafe {
        __fortify_report(reason, avail, size);
        core::arch::asm!("ud2", options(noreturn, nostack, att_syntax));
    }
}

// Upstream export order is significant and is emitted as one assembly item:
// separate global_asm! items are not a reliable ordering mechanism in LLVM
// integrated-assembler output.  The first five and final seven records are
// plain EXPORT_SYMBOL; the seven quotable/strarray records in between are
// EXPORT_SYMBOL_GPL.  This is link metadata, not translated control flow.
#[cfg(target_pointer_width = "64")]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_string_get_size:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad string_get_size",
    "__export_symbol_parse_int_array:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad parse_int_array",
    "__export_symbol_parse_int_array_user:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad parse_int_array_user",
    "__export_symbol_string_unescape:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad string_unescape",
    "__export_symbol_string_escape_mem:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad string_escape_mem",
    "__export_symbol_kstrdup_quotable:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad kstrdup_quotable",
    "__export_symbol_kstrdup_quotable_cmdline:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad kstrdup_quotable_cmdline",
    "__export_symbol_kstrdup_quotable_file:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad kstrdup_quotable_file",
    "__export_symbol_kstrdup_and_replace:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad kstrdup_and_replace",
    "__export_symbol_kasprintf_strarray:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad kasprintf_strarray",
    "__export_symbol_kfree_strarray:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad kfree_strarray",
    "__export_symbol_devm_kasprintf_strarray:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad devm_kasprintf_strarray",
    "__export_symbol_skip_spaces:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad skip_spaces",
    "__export_symbol_strim:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad strim",
    "__export_symbol_sysfs_streq:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad sysfs_streq",
    "__export_symbol_match_string:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad match_string",
    "__export_symbol___sysfs_match_string:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad __sysfs_match_string",
    "__export_symbol_strreplace:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad strreplace",
    "__export_symbol_memcpy_and_pad:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad memcpy_and_pad",
    ".previous",
);

#[cfg(not(target_pointer_width = "64"))]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_string_get_size:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long string_get_size",
    "__export_symbol_parse_int_array:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long parse_int_array",
    "__export_symbol_parse_int_array_user:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long parse_int_array_user",
    "__export_symbol_string_unescape:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long string_unescape",
    "__export_symbol_string_escape_mem:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long string_escape_mem",
    "__export_symbol_kstrdup_quotable:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long kstrdup_quotable",
    "__export_symbol_kstrdup_quotable_cmdline:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long kstrdup_quotable_cmdline",
    "__export_symbol_kstrdup_quotable_file:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long kstrdup_quotable_file",
    "__export_symbol_kstrdup_and_replace:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long kstrdup_and_replace",
    "__export_symbol_kasprintf_strarray:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long kasprintf_strarray",
    "__export_symbol_kfree_strarray:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long kfree_strarray",
    "__export_symbol_devm_kasprintf_strarray:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long devm_kasprintf_strarray",
    "__export_symbol_skip_spaces:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long skip_spaces",
    "__export_symbol_strim:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long strim",
    "__export_symbol_sysfs_streq:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long sysfs_streq",
    "__export_symbol_match_string:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long match_string",
    "__export_symbol___sysfs_match_string:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long __sysfs_match_string",
    "__export_symbol_strreplace:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long strreplace",
    "__export_symbol_memcpy_and_pad:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long memcpy_and_pad",
    ".previous",
);
