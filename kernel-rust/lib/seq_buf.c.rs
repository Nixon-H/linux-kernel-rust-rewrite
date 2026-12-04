// SPDX-License-Identifier: GPL-2.0

//! Rust implementation of Linux's sequential-buffer helpers.
//!
//! The implementation preserves the upstream `struct seq_buf` ABI and its deliberately simple
//! overflow representation: overflow is sticky and is encoded as `len == size + 1`. String,
//! binary-memory, path, userspace-copy, hex-dump, and printk line-splitting behavior are implemented
//! in Rust. Existing kernel primitives (`vsnprintf`, `bstr_printf`, `seq_write`, `d_path`,
//! `seq_mangle_path`, `copy_to_user`, `hex_dump_to_buffer`, and `_printk`) are used for their
//! upstream cross-subsystem semantics; they are not a C fallback implementation of `seq_buf` and no
//! C export shim is used.
//!
//! `seq_buf_vprintf` is the one function using a manual `#[no_mangle]`: Rust's ABI-compatible
//! `core::ffi::VaList` is the correct way to receive and forward a C `va_list`, while bindgen
//! exposes the target-specific decayed representation (for example `*mut __va_list_tag` on x86-64).
//! Using `VaList` keeps this implementation portable across kernel architectures. All non-`va_list`
//! externally visible functions use `#[export]`, so bindgen checks their ABI signatures.

use core::ffi::VaList;
use kernel::bindings;
use kernel::ffi::{c_char, c_int, c_uchar, c_uint, c_ulong, c_void};
use kernel::prelude::*;

// `vsnprintf` consumes a platform `va_list`. Bindgen exposes the target-specific lowered type,
// whereas `core::ffi::VaList` is defined by Rust to be ABI-compatible with C `va_list` on every
// supported target. Declare the primitive with the portable ABI type instead of adding any C glue.
unsafe extern "C" {
    #[link_name = "vsnprintf"]
    fn kernel_vsnprintf(
        buf: *mut c_char,
        size: usize,
        fmt: *const c_char,
        args: VaList<'_>,
    ) -> c_int;
}

const MAX_MEMHEX_BYTES: c_uint = 8;
const HEX_CHARS: usize = MAX_MEMHEX_BYTES as usize * 2 + 1;
const HEX_ASC: &[u8; 16] = b"0123456789abcdef";

#[inline]
fn hex_asc_hi(byte: u8) -> u8 {
    HEX_ASC[(byte >> 4) as usize]
}

#[inline]
fn hex_asc_lo(byte: u8) -> u8 {
    HEX_ASC[(byte & 0x0f) as usize]
}

/// Scan a NUL-terminated string without imposing a Rust string/UTF-8 interpretation.
///
/// # Safety
///
/// `cursor` must point to a valid NUL-terminated C string.
unsafe fn cstr_len(mut cursor: *const u8) -> usize {
    let mut len = 0usize;
    // SAFETY: the caller supplies a valid NUL-terminated string under the C ABI contract.
    unsafe {
        while *cursor != 0 {
            len += 1;
            cursor = cursor.add(1);
        }
    }
    len
}

/// Find `needle` in a NUL-terminated string, stopping at the first NUL exactly like `strchr`.
///
/// # Safety
///
/// `start` must point to a valid NUL-terminated C string.
unsafe fn find_byte(start: *const c_char, needle: u8) -> *const c_char {
    let mut cursor = start;
    loop {
        // SAFETY: the caller supplies a valid NUL-terminated string; the loop never advances past
        // its terminator because it returns when the terminator is observed.
        let byte = unsafe { *cursor } as u8;
        if byte == needle {
            return cursor;
        }
        if byte == 0 {
            return core::ptr::null();
        }
        // SAFETY: the terminator has not been reached, so advancing one byte remains inside the
        // same C string allocation.
        cursor = unsafe { cursor.add(1) };
    }
}

/// Return whether `len` bytes fit at the current position, including upstream's wrapping `size_t`
/// addition semantics for pathological inputs.
///
/// # Safety
///
/// `s` must point to a valid `struct seq_buf`.
#[inline]
unsafe fn seq_buf_can_fit(s: *const bindings::seq_buf, len: usize) -> bool {
    // SAFETY: the caller guarantees that `s` is valid.
    let (current, size) = unsafe { ((*s).len, (*s).size) };
    current.wrapping_add(len) <= size
}

/// # Safety
///
/// `s` must point to a valid `struct seq_buf`.
#[inline]
unsafe fn seq_buf_has_overflowed_impl(s: *const bindings::seq_buf) -> bool {
    // SAFETY: the caller guarantees that `s` is valid.
    unsafe { (*s).len > (*s).size }
}

/// # Safety
///
/// `s` must point to a valid `struct seq_buf`.
#[inline]
unsafe fn seq_buf_set_overflow_impl(s: *mut bindings::seq_buf) {
    // SAFETY: the caller guarantees that `s` is valid. `size + 1` is unsigned arithmetic in C.
    unsafe { (*s).len = (*s).size.wrapping_add(1) };
}

/// # Safety
///
/// `s` must point to a valid `struct seq_buf`.
#[inline]
unsafe fn seq_buf_buffer_left_impl(s: *const bindings::seq_buf) -> c_uint {
    if unsafe { seq_buf_has_overflowed_impl(s) } {
        return 0;
    }

    // SAFETY: the caller guarantees that `s` is valid. The C inline function truncates the
    // `size_t` result to `unsigned int`.
    unsafe { ((*s).size - (*s).len) as c_uint }
}

/// # Safety
///
/// `s` must point to a valid `struct seq_buf`.
#[inline]
unsafe fn seq_buf_used_impl(s: *const bindings::seq_buf) -> c_uint {
    // SAFETY: the caller guarantees that `s` is valid. The C inline function computes `min` in
    // `size_t` and then truncates the result to `unsigned int`.
    unsafe { core::cmp::min((*s).len, (*s).size) as c_uint }
}

/// Return the buffer as a NUL-terminated C string, mutating the last byte when full/overflowed.
///
/// # Safety
///
/// `s` must point to a valid `struct seq_buf` whose backing store is writable for `size` bytes.
unsafe fn seq_buf_str_impl(s: *mut bindings::seq_buf) -> *const c_char {
    // SAFETY: the caller guarantees that `s` is valid.
    let size = unsafe { (*s).size };
    if kernel::warn_on!(size == 0) {
        return b"\0".as_ptr().cast::<c_char>();
    }

    // SAFETY: `s` and its backing store satisfy the upstream `seq_buf` contract. If space remains,
    // `len` is a valid offset; otherwise `size - 1` is the final valid byte. This intentionally
    // overwrites the final data byte for exactly-full and overflowed buffers, matching upstream.
    unsafe {
        if seq_buf_buffer_left_impl(s) != 0 {
            *(*s).buffer.add((*s).len) = 0;
        } else {
            *(*s).buffer.add(size - 1) = 0;
        }
        (*s).buffer as *const c_char
    }
}

/// Acquire the writable tail of a `seq_buf`.
///
/// # Safety
///
/// `s` and `bufp` must be valid. The returned pointer must be used only within the returned byte
/// count and committed with `seq_buf_commit_impl` before other mutation, matching the C inline API.
unsafe fn seq_buf_get_buf_impl(s: *mut bindings::seq_buf, bufp: *mut *mut c_char) -> usize {
    // SAFETY: the caller guarantees that `s` is valid.
    let (len, size) = unsafe { ((*s).len, (*s).size) };
    kernel::warn_on!(len > size.wrapping_add(1));

    if len < size {
        // SAFETY: `len < size`, so this is inside the caller-provided backing store.
        let tail = unsafe { (*s).buffer.add(len) };
        // SAFETY: the caller guarantees that `bufp` is valid for write.
        unsafe { *bufp = tail };
        size - len
    } else {
        // SAFETY: the caller guarantees that `bufp` is valid for write.
        unsafe { *bufp = core::ptr::null_mut() };
        0
    }
}

/// Commit bytes acquired through `seq_buf_get_buf_impl`.
///
/// # Safety
///
/// `s` must be valid and a positive byte count must not exceed the previously acquired tail.
unsafe fn seq_buf_commit_impl(s: *mut bindings::seq_buf, num: c_int) {
    if num < 0 {
        unsafe { seq_buf_set_overflow_impl(s) };
        return;
    }

    // SAFETY: the caller guarantees that `s` is valid.
    let (len, size) = unsafe { ((*s).len, (*s).size) };
    let num_size = num as usize;
    // This is the upstream `BUG_ON(s->len + num > s->size)` invariant. It cannot be reached by
    // `seq_buf_path` below because a successful mangled path is bounded by the acquired tail.
    if len.wrapping_add(num_size) > size {
        // SAFETY: this is the same immediate kernel BUG operation used by the C BUG_ON macro.
        unsafe { bindings::BUG() };
    }
    // SAFETY: the assertion above preserves the backing-store bound; addition is wrapping to match
    // unsigned C arithmetic on malformed descriptors.
    unsafe { (*s).len = len.wrapping_add(num_size) };
}

/// Pop the last byte using the kernel's unsigned-char semantics.
///
/// # Safety
///
/// `s` must point to a valid `struct seq_buf`.
#[cfg(CONFIG_KUNIT = "y")]
unsafe fn seq_buf_pop_impl(s: *mut bindings::seq_buf) -> c_int {
    // SAFETY: the caller guarantees that `s` is valid.
    let len = unsafe { (*s).len };
    if len == 0 || unsafe { seq_buf_has_overflowed_impl(s) } {
        return -1;
    }

    let new_len = len - 1;
    // SAFETY: `new_len < len <= size`, so the byte is inside the backing store. The kernel builds
    // C with `-funsigned-char`; read through `u8` explicitly to preserve that ABI-independent
    // behavior before widening to `int`.
    unsafe {
        (*s).len = new_len;
        (*(*s).buffer.add(new_len)) as u8 as c_int
    }
}

/// Reset a descriptor exactly like the C inline `seq_buf_clear`.
///
/// # Safety
///
/// `s` must point to a valid `struct seq_buf` with a writable backing store.
#[cfg(CONFIG_KUNIT = "y")]
unsafe fn seq_buf_clear_impl(s: *mut bindings::seq_buf) {
    // SAFETY: the caller guarantees validity. Size zero has no first byte to clear in upstream.
    unsafe {
        (*s).len = 0;
        if (*s).size != 0 {
            *(*s).buffer = 0;
        }
    }
}

/// Move the contents of a `seq_buf` into a `seq_file`.
///
/// # Safety
///
/// `m` and `s` must be valid objects satisfying the upstream synchronization and lifetime rules.
#[export]
pub unsafe extern "C" fn seq_buf_print_seq(
    m: *mut bindings::seq_file,
    s: *mut bindings::seq_buf,
) -> c_int {
    if m.is_null() || s.is_null() {
        return -1;
    }

    let len = unsafe { seq_buf_used_impl(s) } as usize;
    // SAFETY: `buffer` is valid for `used` bytes under the seq_buf contract; `m` is valid for
    // `seq_write`. Truncation through `c_uint` above matches the upstream inline helper exactly.
    unsafe { bindings::seq_write(m, (*s).buffer.cast::<c_void>(), len) }
}

/// Write a `vprintf` format into the sequence buffer.
///
/// # Safety
///
/// `s` and `fmt` must satisfy the upstream C ABI contract, and `args` must match `fmt`.
///
/// This function intentionally uses `VaList` rather than the target-specific bindgen lowered type;
/// the Rust type is defined to have the platform C `va_list` ABI.
#[no_mangle]
pub unsafe extern "C" fn seq_buf_vprintf(
    s: *mut bindings::seq_buf,
    fmt: *const c_char,
    args: VaList<'_>,
) -> c_int {
    if s.is_null() || fmt.is_null() {
        return -1;
    }

    // SAFETY: the caller supplies a valid descriptor.
    let size = unsafe { (*s).size };
    kernel::warn_on!(size == 0);

    // SAFETY: reads of the raw descriptor are valid under the caller contract.
    let len = unsafe { (*s).len };
    if len < size {
        // SAFETY: `len < size`, so the destination tail is inside the backing store. `fmt` and
        // `args` obey the kernel printf contract. `vsnprintf` may write a truncated string; that
        // partial write is intentionally retained on overflow exactly as upstream does.
        let printed = unsafe { kernel_vsnprintf((*s).buffer.add(len), size - len, fmt, args) };

        // Read the descriptor again after the formatter, as the C code does. The sign conversion
        // of the negative `int` cases (not expected from `vsnprintf`) follows the C conversion to
        // the wider unsigned type on the target.
        // SAFETY: the descriptor remains valid for the duration of this call.
        let (current, current_size) = unsafe { ((*s).len, (*s).size) };
        let printed_size = printed as usize;
        if current.wrapping_add(printed_size) < current_size {
            // SAFETY: success leaves one byte for the trailing NUL and stays within `size`.
            unsafe { (*s).len = current.wrapping_add(printed_size) };
            return 0;
        }
    }

    unsafe { seq_buf_set_overflow_impl(s) };
    -1
}

/// Write a `printf` format into the sequence buffer.
///
/// # Safety
///
/// `s` and `fmt` must satisfy the upstream C ABI contract, and all variadic arguments must match
/// the kernel printf format string.
#[export]
pub unsafe extern "C" fn seq_buf_printf(
    s: *mut bindings::seq_buf,
    fmt: *const c_char,
    args: ...
) -> c_int {
    // SAFETY: the initialized variadic cursor is forwarded without consuming arguments here, so
    // `seq_buf_vprintf`/`vsnprintf` observes exactly the caller's argument sequence.
    unsafe { seq_buf_vprintf(s, fmt, args) }
}

kernel::export_c_symbol_gpl!(seq_buf_printf);

/// Print a `seq_buf` line by line with the supplied printk level prefix.
///
/// # Safety
///
/// `s` must be valid and `lvl` must be a valid NUL-terminated printk-level string.
#[export]
pub unsafe extern "C" fn seq_buf_do_printk(s: *mut bindings::seq_buf, lvl: *const c_char) {
    if s.is_null() || lvl.is_null() {
        return;
    }

    // SAFETY: the caller supplies a valid descriptor.
    let (len, size) = unsafe { ((*s).len, (*s).size) };
    if size == 0 || len == 0 {
        return;
    }

    // SAFETY: `seq_buf_str_impl` terminates the backing store as required by upstream before the
    // string scan. Embedded NUL bytes intentionally terminate scanning just as they do for strchr.
    let mut start = unsafe { seq_buf_str_impl(s) };
    loop {
        // SAFETY: `start` remains within the NUL-terminated backing store.
        let lf = unsafe { find_byte(start, b'\n') };
        if lf.is_null() {
            break;
        }

        // SAFETY: both pointers are in the same backing store and `lf >= start`.
        let line_len = unsafe { lf.offset_from(start) } + 1;
        // SAFETY: the format string is static and NUL-terminated. `%s` receives `lvl`, `%.*s`
        // receives the precision as `c_int` and the line start as `char *`, matching the C call.
        // The line length already includes its newline; no extra empty record is emitted.
        unsafe {
            bindings::_printk(
                b"%s%.*s\0".as_ptr().cast::<c_char>(),
                lvl,
                line_len as c_int,
                start,
            )
        };
        // SAFETY: `lf` points at a newline inside the string, so one past it is within the string
        // allocation (at worst it is the terminator).
        start = unsafe { lf.add(1) };
    }

    // SAFETY: `start` is inside the NUL-terminated backing store.
    if unsafe { *start } != 0 {
        // SAFETY: the static NUL-terminated format matches `%s%s\n`; `lvl` and `start` are valid C
        // strings. This preserves upstream's newline addition for a final unterminated line.
        unsafe { bindings::_printk(b"%s%s\n\0".as_ptr().cast::<c_char>(), lvl, start) };
    }
}

kernel::export_c_symbol_gpl!(seq_buf_do_printk);

/// Write a printf string from binary arguments.
///
/// # Safety
///
/// `s`, `fmt`, and `binary` must satisfy the upstream `bstr_printf` contract.
#[cfg(CONFIG_BINARY_PRINTF = "y")]
#[export]
pub unsafe extern "C" fn seq_buf_bprintf(
    s: *mut bindings::seq_buf,
    fmt: *const c_char,
    binary: *const u32,
) -> c_int {
    if s.is_null() || fmt.is_null() || binary.is_null() {
        return -1;
    }

    // Upstream snapshots the space left before warning/checking the descriptor.
    let left = unsafe { seq_buf_buffer_left_impl(s) };
    // SAFETY: the caller supplies a valid descriptor.
    let size = unsafe { (*s).size };
    kernel::warn_on!(size == 0);

    // SAFETY: raw descriptor reads are valid under the caller contract.
    let len = unsafe { (*s).len };
    if len < size {
        // SAFETY: the tail is valid for `left` bytes and `binary` obeys the bstr_printf contract.
        let printed =
            unsafe { bindings::bstr_printf((*s).buffer.add(len), left as usize, fmt, binary) };
        // SAFETY: reread the descriptor after the formatter exactly as in the C control flow.
        let (current, current_size) = unsafe { ((*s).len, (*s).size) };
        let printed_size = printed as usize;
        if current.wrapping_add(printed_size) < current_size {
            // SAFETY: the strict `<` rule leaves room for the trailing NUL.
            unsafe { (*s).len = current.wrapping_add(printed_size) };
            return 0;
        }
    }

    unsafe { seq_buf_set_overflow_impl(s) };
    -1
}

/// Copy a simple NUL-terminated string into the sequence buffer.
///
/// # Safety
///
/// `s` must be valid and `str` must be a readable NUL-terminated string.
#[export]
pub unsafe extern "C" fn seq_buf_puts(s: *mut bindings::seq_buf, str_: *const c_char) -> c_int {
    if s.is_null() || str_.is_null() {
        return -1;
    }

    // SAFETY: `str_` is a valid NUL-terminated string. Upstream measures it before warning about a
    // zero-sized destination.
    let len = unsafe { cstr_len(str_.cast::<u8>()) }.wrapping_add(1);

    // SAFETY: the caller supplies a valid descriptor.
    let size = unsafe { (*s).size };
    kernel::warn_on!(size == 0);

    if unsafe { seq_buf_can_fit(s, len) } {
        // SAFETY: `seq_buf_can_fit` proves the complete source string including its NUL fits at
        // the current tail. `memcpy` and `copy_nonoverlapping` have the same non-overlap contract.
        unsafe {
            let current = (*s).len;
            if len != 0 {
                core::ptr::copy_nonoverlapping(
                    str_.cast::<u8>(),
                    (*s).buffer.cast::<u8>().add(current),
                    len,
                );
            }
            (*s).len = current.wrapping_add(len.wrapping_sub(1));
        }
        return 0;
    }

    unsafe { seq_buf_set_overflow_impl(s) };
    -1
}

kernel::export_c_symbol_gpl!(seq_buf_puts);

/// Copy one byte into the sequence buffer.
///
/// # Safety
///
/// `s` must be valid.
#[export]
pub unsafe extern "C" fn seq_buf_putc(s: *mut bindings::seq_buf, c: c_uchar) -> c_int {
    if s.is_null() {
        return -1;
    }

    // SAFETY: the caller supplies a valid descriptor.
    let size = unsafe { (*s).size };
    kernel::warn_on!(size == 0);

    if unsafe { seq_buf_can_fit(s, 1) } {
        // SAFETY: the fit check proves that `len` is a writable in-bounds offset.
        unsafe {
            *(*s).buffer.cast::<u8>().add((*s).len) = c;
            (*s).len = (*s).len.wrapping_add(1);
        }
        return 0;
    }

    unsafe { seq_buf_set_overflow_impl(s) };
    -1
}

kernel::export_c_symbol_gpl!(seq_buf_putc);

/// Copy raw memory into the sequence buffer.
///
/// # Safety
///
/// `s` must be valid and `mem` must be readable for `len` bytes. A zero-length copy does not
/// require `mem` to be dereferenceable.
#[export]
pub unsafe extern "C" fn seq_buf_putmem(
    s: *mut bindings::seq_buf,
    mem: *const c_void,
    len: c_uint,
) -> c_int {
    if s.is_null() || (len != 0 && mem.is_null()) {
        return -1;
    }

    // SAFETY: the caller supplies a valid descriptor.
    let size = unsafe { (*s).size };
    kernel::warn_on!(size == 0);

    let len_size = len as usize;
    if unsafe { seq_buf_can_fit(s, len_size) } {
        // SAFETY: the fit check proves the complete input range fits in the backing store. The
        // zero-length case skips the copy because Rust raw-copy operands must be non-null even
        // when no bytes are transferred.
        unsafe {
            let current = (*s).len;
            if len_size != 0 {
                core::ptr::copy_nonoverlapping(
                    mem.cast::<u8>(),
                    (*s).buffer.cast::<u8>().add(current),
                    len_size,
                );
            }
            (*s).len = current.wrapping_add(len_size);
        }
        return 0;
    }

    unsafe { seq_buf_set_overflow_impl(s) };
    -1
}

/// Write raw memory as lowercase ASCII hexadecimal, eight input bytes per chunk.
///
/// # Safety
///
/// `s` must be valid and `mem` must be readable for `len` bytes.
#[export]
pub unsafe extern "C" fn seq_buf_putmem_hex(
    s: *mut bindings::seq_buf,
    mem: *const c_void,
    len: c_uint,
) -> c_int {
    if s.is_null() || (len != 0 && mem.is_null()) {
        return -1;
    }

    // SAFETY: the caller supplies a valid descriptor.
    let size = unsafe { (*s).size };
    kernel::warn_on!(size == 0);

    const_assert!(MAX_MEMHEX_BYTES as usize * 2 < HEX_CHARS);

    let mut remaining = len;
    let mut data = mem.cast::<u8>();
    while remaining != 0 {
        let start_len = core::cmp::min(remaining, MAX_MEMHEX_BYTES);
        let mut hex = [0u8; HEX_CHARS];
        let mut j = 0usize;

        #[cfg(target_endian = "big")]
        for index in 0..start_len {
            // SAFETY: `index < start_len <= remaining`, so the byte is in the caller's input.
            let byte = unsafe { *data.add(index as usize) };
            hex[j] = hex_asc_hi(byte);
            hex[j + 1] = hex_asc_lo(byte);
            j += 2;
        }

        #[cfg(target_endian = "little")]
        for index in (0..start_len).rev() {
            // SAFETY: `index < start_len <= remaining`, so the byte is in the caller's input.
            let byte = unsafe { *data.add(index as usize) };
            hex[j] = hex_asc_hi(byte);
            hex[j + 1] = hex_asc_lo(byte);
            j += 2;
        }

        // This condition is impossible for the loop above, as in upstream, but retaining it keeps
        // the defensive control flow if the implementation is edited later.
        if kernel::warn_on!(j == 0 || j / 2 > remaining as usize) {
            break;
        }

        hex[j] = b' ';
        j += 1;

        // SAFETY: `hex` is valid for `j` bytes. Overflow is detected through the descriptor after
        // the helper call exactly as upstream does.
        let _ = unsafe { seq_buf_putmem(s, hex.as_ptr().cast::<c_void>(), j as c_uint) };
        if unsafe { seq_buf_has_overflowed_impl(s) } {
            return -1;
        }

        remaining -= start_len;
        // SAFETY: `start_len <= remaining` before subtraction, so this stays within or one byte
        // past the caller-supplied input object.
        data = unsafe { data.add(start_len as usize) };
    }
    0
}

kernel::export_c_symbol_gpl!(seq_buf_putmem_hex);

/// Copy a path into the sequence buffer.
///
/// # Safety
///
/// `s` and `path` must be valid; `esc` must satisfy the upstream `seq_mangle_path` C-string
/// contract.
#[export]
pub unsafe extern "C" fn seq_buf_path(
    s: *mut bindings::seq_buf,
    path: *const bindings::path,
    esc: *const c_char,
) -> c_int {
    if s.is_null() {
        return -1;
    }

    let mut buf = core::ptr::null_mut::<c_char>();
    // SAFETY: `buf` is valid for write and `s` is valid. Upstream performs this acquisition before
    // warning about a zero-sized buffer.
    let size = unsafe { seq_buf_get_buf_impl(s, &mut buf) };
    let mut res: c_int = -1;

    // SAFETY: the caller supplies a valid descriptor.
    let descriptor_size = unsafe { (*s).size };
    kernel::warn_on!(descriptor_size == 0);

    if size != 0 && !buf.is_null() && !path.is_null() {
        // SAFETY: `buf` is writable for `size` bytes and `path` is valid. The conversion of
        // `size` to the C `int` argument intentionally truncates like the upstream prototype.
        let p = unsafe { bindings::d_path(path, buf, size as c_int) };
        // SAFETY: `IS_ERR` only inspects the pointer value and does not dereference it.
        if !unsafe { bindings::IS_ERR(p as *const c_void) } {
            // SAFETY: successful `d_path` output lies in `buf`; `esc` is a valid C string or null
            // under the upstream API.
            let end = unsafe { bindings::seq_mangle_path(buf, p, esc) };
            if !end.is_null() {
                // SAFETY: a successful mangled path lies in the same backing store as `buf`.
                res = unsafe { end.offset_from(buf) } as c_int;
            }
        }
    }

    // SAFETY: negative `res` requests overflow; positive `res` is bounded by the acquired tail.
    unsafe { seq_buf_commit_impl(s, res) };
    res
}

/// Copy sequence-buffer contents to userspace.
///
/// # Safety
///
/// `s` must be valid and `ubuf` must satisfy the kernel userspace-access contract for `cnt` bytes.
#[export]
pub unsafe extern "C" fn seq_buf_to_user(
    s: *mut bindings::seq_buf,
    ubuf: *mut c_char,
    start: usize,
    cnt: c_int,
) -> c_int {
    if cnt == 0 {
        return 0;
    }
    if s.is_null() {
        return -(bindings::EFAULT as c_int);
    }

    // The upstream implementation uses signed `int` locals even though the helpers produce
    // unsigned values. The casts below deliberately reproduce the two's-complement conversion
    // behavior of the kernel C build rather than “correcting” that ABI-visible corner.
    let mut len = unsafe { seq_buf_used_impl(s) } as c_int;

    // In C, `len <= start` converts `len` to `size_t`; a negative value therefore becomes huge.
    if (len as usize) <= start {
        return -(bindings::EBUSY as c_int);
    }

    // The subtraction is performed in `size_t` in C and then assigned back to `int`.
    len = (len as usize).wrapping_sub(start) as c_int;

    let mut count = cnt;
    if count > len {
        count = len;
    }

    // SAFETY: `start < used` on the normal path, so the source byte range is within the backing
    // store. The userspace pointer validity and fault-handling rules belong to copy_to_user.
    let uncopied = unsafe {
        bindings::copy_to_user(
            ubuf.cast::<c_void>(),
            (*s).buffer.add(start).cast::<c_void>(),
            count as c_ulong,
        )
    } as c_int;

    if uncopied == count {
        return -(bindings::EFAULT as c_int);
    }

    count.wrapping_sub(uncopied)
}

/// Write a formatted hex dump into the sequence buffer.
///
/// # Safety
///
/// `s` must be valid, `buf` must be readable for `len` bytes, and `prefix_str` must satisfy the C
/// string contract used by kernel printf.
#[export]
pub unsafe extern "C" fn seq_buf_hex_dump(
    s: *mut bindings::seq_buf,
    prefix_str: *const c_char,
    prefix_type: c_int,
    rowsize: c_int,
    groupsize: c_int,
    buf: *const c_void,
    len: usize,
    ascii: bool,
) -> c_int {
    if s.is_null() || (len != 0 && buf.is_null()) {
        return -1;
    }

    let mut rowsize = rowsize;
    if rowsize != 16 && rowsize != 32 {
        rowsize = 16;
    }

    let ptr = buf.cast::<u8>();
    let mut linebuf = [0 as c_char; 32 * 3 + 2 + 32 + 1];

    // Upstream stores both the loop index and remaining byte count in signed `int` while comparing
    // the index with `size_t len`. Preserve those conversions rather than widening the algorithm.
    let mut remaining = len as c_int;
    let mut i: c_int = 0;

    while (i as usize) < len {
        let linelen = core::cmp::min(remaining, rowsize);
        remaining = remaining.wrapping_sub(rowsize);

        // SAFETY: for valid inputs `ptr + i` lies within the readable data range. Conversion of
        // `linelen` to `usize` intentionally follows the upstream int-to-size_t conversion.
        let line_start = unsafe { ptr.offset(i as isize) };
        unsafe {
            bindings::hex_dump_to_buffer(
                line_start.cast::<c_void>(),
                linelen as usize,
                rowsize,
                groupsize,
                linebuf.as_mut_ptr(),
                linebuf.len(),
                ascii,
            )
        };

        let ret = if prefix_type == bindings::DUMP_PREFIX_ADDRESS as c_int {
            // SAFETY: static NUL-terminated format; variadic arguments match `%s%p: %s\n`.
            unsafe {
                seq_buf_printf(
                    s,
                    b"%s%p: %s\n\0".as_ptr().cast::<c_char>(),
                    prefix_str,
                    line_start.cast::<c_void>(),
                    linebuf.as_ptr(),
                )
            }
        } else if prefix_type == bindings::DUMP_PREFIX_OFFSET as c_int {
            // SAFETY: static NUL-terminated format; variadic arguments match `%s%.8x: %s\n`.
            unsafe {
                seq_buf_printf(
                    s,
                    b"%s%.8x: %s\n\0".as_ptr().cast::<c_char>(),
                    prefix_str,
                    i,
                    linebuf.as_ptr(),
                )
            }
        } else {
            // SAFETY: static NUL-terminated format; variadic arguments match `%s%s\n`.
            unsafe {
                seq_buf_printf(
                    s,
                    b"%s%s\n\0".as_ptr().cast::<c_char>(),
                    prefix_str,
                    linebuf.as_ptr(),
                )
            }
        };
        if ret != 0 {
            return ret;
        }

        i = i.wrapping_add(rowsize);
    }
    0
}

struct SeqBufModule;

impl kernel::Module for SeqBufModule {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(Self)
    }
}

module! {
    type: SeqBufModule,
    name: "seq_buf",
    authors: ["Linux kernel contributors", "Linux Rust migration contributors"],
    description: "Sequential buffer helpers implemented in Rust",
    license: "GPL",
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(seq_buf_rust)]
mod tests {
    use super::*;
    use kernel::ffi::c_ulong;

    fn init_seq(buf: &mut [u8]) -> bindings::seq_buf {
        if !buf.is_empty() {
            buf[0] = 0;
        }
        bindings::seq_buf {
            buffer: buf.as_mut_ptr().cast::<c_char>(),
            size: buf.len(),
            len: 0,
        }
    }

    unsafe fn expect_seq_str(s: *mut bindings::seq_buf, expected: &[u8]) {
        let text = unsafe { seq_buf_str_impl(s) };
        assert!(!text.is_null());
        for (index, &byte) in expected.iter().enumerate() {
            // SAFETY: the expectation indexes only within the live test backing store.
            assert_eq!(unsafe { *text.cast::<u8>().add(index) }, byte);
        }
        // SAFETY: the terminator is also within the live backing store for every test case.
        assert_eq!(unsafe { *text.cast::<u8>().add(expected.len()) }, 0);
    }

    #[test]
    fn init_clear_and_capacity_state_match() {
        let mut backing = [0xa5u8; 32];
        let mut s = init_seq(&mut backing);

        assert_eq!(s.size, 32);
        assert_eq!(s.len, 0);
        assert!(!unsafe { seq_buf_has_overflowed_impl(&s) });
        assert_eq!(unsafe { seq_buf_buffer_left_impl(&s) }, 32);
        assert_eq!(unsafe { seq_buf_used_impl(&s) }, 0);
        unsafe { expect_seq_str(&mut s, b"") };

        assert_eq!(
            unsafe { seq_buf_puts(&mut s, b"hello\0".as_ptr().cast::<c_char>()) },
            0
        );
        assert_eq!(s.len, 5);
        unsafe { expect_seq_str(&mut s, b"hello") };

        unsafe { seq_buf_clear_impl(&mut s) };
        assert_eq!(s.len, 0);
        assert!(!unsafe { seq_buf_has_overflowed_impl(&s) });
        unsafe { expect_seq_str(&mut s, b"") };
    }

    #[test]
    fn puts_appends_until_nul_capacity_rule() {
        let mut backing = [0u8; 16];
        let mut s = init_seq(&mut backing);

        assert_eq!(
            unsafe { seq_buf_puts(&mut s, b"hello\0".as_ptr().cast::<c_char>()) },
            0
        );
        assert_eq!(
            unsafe { seq_buf_puts(&mut s, b" world\0".as_ptr().cast::<c_char>()) },
            0
        );
        assert_eq!(unsafe { seq_buf_used_impl(&s) }, 11);
        assert!(!unsafe { seq_buf_has_overflowed_impl(&s) });
        unsafe { expect_seq_str(&mut s, b"hello world") };
    }

    #[test]
    fn puts_overflow_is_sticky_and_does_not_partially_copy() {
        let mut backing = [0u8; 10];
        let mut s = init_seq(&mut backing);

        assert_eq!(
            unsafe { seq_buf_puts(&mut s, b"123456789\0".as_ptr().cast::<c_char>()) },
            0
        );
        assert_eq!(unsafe { seq_buf_used_impl(&s) }, 9);
        assert!(!unsafe { seq_buf_has_overflowed_impl(&s) });

        assert_eq!(
            unsafe { seq_buf_puts(&mut s, b"0\0".as_ptr().cast::<c_char>()) },
            -1
        );
        assert!(unsafe { seq_buf_has_overflowed_impl(&s) });
        assert_eq!(s.len, s.size + 1);
        assert_eq!(unsafe { seq_buf_used_impl(&s) }, 10);
        unsafe { expect_seq_str(&mut s, b"123456789") };

        assert_eq!(unsafe { seq_buf_putc(&mut s, b'!') }, -1);
        assert_eq!(s.len, s.size + 1);
    }

    #[test]
    fn putc_exact_fill_zero_length_putmem_and_overflow_edges() {
        let mut backing = [0u8; 4];
        let mut s = init_seq(&mut backing);

        assert_eq!(unsafe { seq_buf_putc(&mut s, b'a') }, 0);
        assert_eq!(unsafe { seq_buf_putc(&mut s, b'b') }, 0);
        assert_eq!(unsafe { seq_buf_putc(&mut s, b'c') }, 0);
        assert_eq!(unsafe { seq_buf_putc(&mut s, b'd') }, 0);
        assert_eq!(s.len, 4);
        assert!(!unsafe { seq_buf_has_overflowed_impl(&s) });
        // The C string view of an exactly-full buffer loses its final byte but `len` is unchanged.
        unsafe { expect_seq_str(&mut s, b"abc") };
        assert_eq!(s.len, 4);

        // A zero-length raw-memory write still fits in an exactly-full buffer.
        assert_eq!(unsafe { seq_buf_putmem(&mut s, core::ptr::null(), 0) }, 0);
        assert!(!unsafe { seq_buf_has_overflowed_impl(&s) });

        // Empty strings are different: they require one byte for their trailing NUL.
        assert_eq!(
            unsafe { seq_buf_puts(&mut s, b"\0".as_ptr().cast::<c_char>()) },
            -1
        );
        assert!(unsafe { seq_buf_has_overflowed_impl(&s) });
        assert_eq!(s.len, s.size + 1);

        // Once overflowed, even zero-length raw-memory writes no longer fit.
        assert_eq!(unsafe { seq_buf_putmem(&mut s, core::ptr::null(), 0) }, -1);
    }

    #[test]
    fn pop_uses_unsigned_bytes_and_rejects_overflow() {
        let mut backing = [0u8; 8];
        let mut s = init_seq(&mut backing);

        assert_eq!(unsafe { seq_buf_pop_impl(&mut s) }, -1);
        assert_eq!(
            unsafe { seq_buf_puts(&mut s, b"hello\0".as_ptr().cast::<c_char>()) },
            0
        );
        assert_eq!(unsafe { seq_buf_pop_impl(&mut s) }, b'o' as c_int);
        assert_eq!(unsafe { seq_buf_used_impl(&s) }, 4);
        unsafe { expect_seq_str(&mut s, b"hell") };

        assert_eq!(unsafe { seq_buf_putc(&mut s, 0xff) }, 0);
        assert_eq!(unsafe { seq_buf_pop_impl(&mut s) }, 0xff);

        assert_eq!(
            unsafe { seq_buf_puts(&mut s, b"abc\0".as_ptr().cast::<c_char>()) },
            0
        );
        assert_eq!(unsafe { seq_buf_putc(&mut s, b'd') }, 0);
        assert!(!unsafe { seq_buf_has_overflowed_impl(&s) });
        assert_eq!(unsafe { seq_buf_used_impl(&s) }, 8);
        assert_eq!(unsafe { seq_buf_pop_impl(&mut s) }, b'd' as c_int);
        assert_eq!(unsafe { seq_buf_used_impl(&s) }, 7);
        unsafe { expect_seq_str(&mut s, b"hellabc") };

        let mut long_backing = [0u8; 16];
        let mut overflowed = init_seq(&mut long_backing);
        assert_eq!(
            unsafe {
                seq_buf_printf(
                    &mut overflowed,
                    b"%s\0".as_ptr().cast::<c_char>(),
                    b"longer than sixteen\0".as_ptr().cast::<c_char>(),
                )
            },
            -1
        );
        assert_eq!(unsafe { seq_buf_pop_impl(&mut overflowed) }, -1);
        assert!(unsafe { seq_buf_has_overflowed_impl(&overflowed) });
    }

    #[test]
    fn printf_appends_kernel_format_output() {
        let mut backing = [0u8; 32];
        let mut s = init_seq(&mut backing);

        assert_eq!(
            unsafe {
                seq_buf_printf(
                    &mut s,
                    b"hello %s\0".as_ptr().cast::<c_char>(),
                    b"world\0".as_ptr().cast::<c_char>(),
                )
            },
            0
        );
        assert_eq!(unsafe { seq_buf_used_impl(&s) }, 11);
        unsafe { expect_seq_str(&mut s, b"hello world") };

        assert_eq!(
            unsafe { seq_buf_printf(&mut s, b" %d\0".as_ptr().cast::<c_char>(), 123 as c_int,) },
            0
        );
        assert_eq!(unsafe { seq_buf_used_impl(&s) }, 15);
        unsafe { expect_seq_str(&mut s, b"hello world 123") };
    }

    unsafe extern "C" fn forward_vprintf(
        s: *mut bindings::seq_buf,
        fmt: *const c_char,
        args: ...
    ) -> c_int {
        // SAFETY: the test passes arguments matching the format string.
        unsafe { seq_buf_vprintf(s, fmt, args) }
    }

    #[test]
    fn vprintf_receives_forwarded_va_list() {
        let mut backing = [0u8; 16];
        let mut s = init_seq(&mut backing);

        assert_eq!(
            unsafe { forward_vprintf(&mut s, b"v=%u\0".as_ptr().cast::<c_char>(), 7 as c_uint,) },
            0
        );
        unsafe { expect_seq_str(&mut s, b"v=7") };
    }

    #[test]
    fn printf_overflow_retains_vsnprintf_partial_write() {
        let mut backing = [0u8; 16];
        let mut s = init_seq(&mut backing);

        assert_eq!(
            unsafe {
                seq_buf_printf(
                    &mut s,
                    b"%lu\0".as_ptr().cast::<c_char>(),
                    1234567890 as c_ulong,
                )
            },
            0
        );
        assert_eq!(unsafe { seq_buf_used_impl(&s) }, 10);
        unsafe { expect_seq_str(&mut s, b"1234567890") };

        assert_eq!(
            unsafe {
                seq_buf_printf(
                    &mut s,
                    b"%s\0".as_ptr().cast::<c_char>(),
                    b"abcdefghij\0".as_ptr().cast::<c_char>(),
                )
            },
            -1
        );
        assert!(unsafe { seq_buf_has_overflowed_impl(&s) });
        assert_eq!(unsafe { seq_buf_used_impl(&s) }, 16);
        // `vsnprintf` wrote as much of the second string as the tail could contain before the
        // overflow bit was set; upstream deliberately does not roll this partial write back.
        unsafe { expect_seq_str(&mut s, b"1234567890abcde") };
    }

    #[test]
    fn get_buf_commit_and_negative_commit_match() {
        let mut backing = [0u8; 16];
        let mut s = init_seq(&mut backing);
        let mut tail = core::ptr::null_mut::<c_char>();

        let len = unsafe { seq_buf_get_buf_impl(&mut s, &mut tail) };
        assert_eq!(len, 16);
        assert!(!tail.is_null());
        unsafe {
            core::ptr::copy_nonoverlapping(b"hello".as_ptr(), tail.cast::<u8>(), 5);
            seq_buf_commit_impl(&mut s, 5);
        }
        assert_eq!(unsafe { seq_buf_used_impl(&s) }, 5);
        unsafe { expect_seq_str(&mut s, b"hello") };

        let len = unsafe { seq_buf_get_buf_impl(&mut s, &mut tail) };
        assert_eq!(len, 11);
        assert!(!tail.is_null());
        unsafe {
            core::ptr::copy_nonoverlapping(b" worlds!".as_ptr(), tail.cast::<u8>(), 8);
            seq_buf_commit_impl(&mut s, 6);
        }
        assert_eq!(unsafe { seq_buf_used_impl(&s) }, 11);
        unsafe { expect_seq_str(&mut s, b"hello world") };

        let len = unsafe { seq_buf_get_buf_impl(&mut s, &mut tail) };
        assert_eq!(len, 5);
        assert!(!tail.is_null());
        unsafe { seq_buf_commit_impl(&mut s, -1) };
        assert!(unsafe { seq_buf_has_overflowed_impl(&s) });
    }

    #[test]
    fn putmem_copies_binary_and_exactly_fills_without_nul() {
        let mut backing = [0u8; 4];
        let mut s = init_seq(&mut backing);
        let data = [0u8, 1, 0, 0xff];

        assert_eq!(
            unsafe { seq_buf_putmem(&mut s, data.as_ptr().cast::<c_void>(), data.len() as c_uint) },
            0
        );
        assert_eq!(s.len, 4);
        assert!(!unsafe { seq_buf_has_overflowed_impl(&s) });
        assert_eq!(&backing, &[0, 1, 0, 0xff]);

        assert_eq!(
            unsafe { seq_buf_putmem(&mut s, data.as_ptr().cast::<c_void>(), 1) },
            -1
        );
        assert!(unsafe { seq_buf_has_overflowed_impl(&s) });
        // Failed raw-memory writes are all-or-nothing: the original bytes were not partially
        // overwritten before the overflow bit was set.
        assert_eq!(&backing, &[0, 1, 0, 0xff]);
    }

    #[test]
    fn putmem_hex_uses_machine_chunk_order() {
        let mut backing = [0u8; 24];
        let mut s = init_seq(&mut backing);
        let data = [0u8, 1, 2, 3, 4, 5, 6, 7, 8, 9];

        #[cfg(target_endian = "big")]
        let expected = b"0001020304050607 0809 ";
        #[cfg(target_endian = "little")]
        let expected = b"0706050403020100 0908 ";

        assert_eq!(
            unsafe {
                seq_buf_putmem_hex(&mut s, data.as_ptr().cast::<c_void>(), data.len() as c_uint)
            },
            0
        );
        assert!(!unsafe { seq_buf_has_overflowed_impl(&s) });
        assert_eq!(unsafe { seq_buf_used_impl(&s) }, expected.len() as c_uint);
        unsafe { expect_seq_str(&mut s, expected) };
    }

    #[test]
    fn putmem_hex_overflow_is_chunk_granular() {
        let mut backing = [0u8; 20];
        let mut s = init_seq(&mut backing);
        let data = [0u8, 1, 2, 3, 4, 5, 6, 7, 8, 9];

        #[cfg(target_endian = "big")]
        let expected = b"0001020304050607 ";
        #[cfg(target_endian = "little")]
        let expected = b"0706050403020100 ";

        assert_eq!(
            unsafe {
                seq_buf_putmem_hex(&mut s, data.as_ptr().cast::<c_void>(), data.len() as c_uint)
            },
            -1
        );
        assert!(unsafe { seq_buf_has_overflowed_impl(&s) });
        assert_eq!(unsafe { seq_buf_used_impl(&s) }, 20);
        unsafe { expect_seq_str(&mut s, expected) };
    }

    #[test]
    fn newline_scanner_matches_strchr_nul_behavior() {
        let lines = b"one\ntwo\n\0";
        let first = unsafe { find_byte(lines.as_ptr().cast::<c_char>(), b'\n') };
        assert_eq!(first as usize - lines.as_ptr() as usize, 3);
        let second = unsafe { find_byte(first.add(1), b'\n') };
        assert_eq!(second as usize - lines.as_ptr() as usize, 7);

        // A newline after an embedded NUL is invisible to the C-string scan used by do_printk.
        let embedded = b"a\0hidden\n\0";
        assert!(unsafe { find_byte(embedded.as_ptr().cast::<c_char>(), b'\n') }.is_null());
    }

    #[test]
    fn hex_dump_formats_rows_through_seq_printf() {
        let mut backing = [0u8; 128];
        let mut s = init_seq(&mut backing);
        let data = [0u8, 1, 2, 3];

        assert_eq!(
            unsafe {
                seq_buf_hex_dump(
                    &mut s,
                    b"pre\0".as_ptr().cast::<c_char>(),
                    bindings::DUMP_PREFIX_NONE as c_int,
                    16,
                    1,
                    data.as_ptr().cast::<c_void>(),
                    data.len(),
                    false,
                )
            },
            0
        );
        unsafe { expect_seq_str(&mut s, b"pre00 01 02 03\n") };

        unsafe { seq_buf_clear_impl(&mut s) };
        assert_eq!(
            unsafe {
                seq_buf_hex_dump(
                    &mut s,
                    b"pre\0".as_ptr().cast::<c_char>(),
                    bindings::DUMP_PREFIX_OFFSET as c_int,
                    16,
                    1,
                    data.as_ptr().cast::<c_void>(),
                    data.len(),
                    false,
                )
            },
            0
        );
        unsafe { expect_seq_str(&mut s, b"pre00000000: 00 01 02 03\n") };
    }

    #[test]
    fn to_user_zero_count_and_exhausted_errors_do_not_copy() {
        let mut backing = [0u8; 16];
        let mut s = init_seq(&mut backing);
        assert_eq!(
            unsafe { seq_buf_puts(&mut s, b"hi\0".as_ptr().cast::<c_char>()) },
            0
        );

        assert_eq!(
            unsafe { seq_buf_to_user(&mut s, core::ptr::null_mut(), 0, 0) },
            0
        );
        assert_eq!(
            unsafe { seq_buf_to_user(&mut s, core::ptr::null_mut(), 2, 4) },
            -(bindings::EBUSY as c_int)
        );
        assert_eq!(
            unsafe { seq_buf_to_user(&mut s, core::ptr::null_mut(), 99, 4) },
            -(bindings::EBUSY as c_int)
        );
    }
}
