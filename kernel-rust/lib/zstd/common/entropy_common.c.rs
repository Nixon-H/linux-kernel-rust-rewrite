// SPDX-License-Identifier: GPL-2.0+ OR BSD-3-Clause
//! Object-verified transcription of Linux 7.3.7 `lib/zstd/common/entropy_common.c`.
//!
//! Verified composition: `DYNAMIC_BMI2=1` on x86-64.  This object owns the
//! `FSE_readNCount` family and the `HUF_readStats` family.  Its only intended
//! cross-object undefineds are `ERR_getErrorString` (sibling `error_private`)
//! and `FSE_decompress_wksp_bmi2` (sibling `fse_decompress`).  The BMI2 body
//! variants use Rust `target_feature` clones corresponding to upstream's
//! `lzcnt,bmi,bmi2` target attribute (`bmi` is spelled `bmi1` by rustc).

use core::ffi::{c_char, c_int, c_uint, c_void};
use core::ptr;

const FSE_VERSION_NUMBER: c_uint = 900;
const FSE_MIN_TABLELOG: i32 = 5;
const FSE_TABLELOG_ABSOLUTE_MAX: i32 = 15;
const HUF_TABLELOG_MAX: u32 = 12;
const HUF_FLAGS_BMI2: c_int = 1;

const ZSTD_ERROR_CORRUPTION_DETECTED: usize = 20;
const ZSTD_ERROR_TABLELOG_TOO_LARGE: usize = 44;
const ZSTD_ERROR_MAX_SYMBOL_VALUE_TOO_SMALL: usize = 48;
const ZSTD_ERROR_SRC_SIZE_WRONG: usize = 72;
const ZSTD_ERROR_MAX_CODE: usize = 120;

/// Object-verified size: 219 u32 entries = 876 bytes (`0x36c`).
const HUF_READ_STATS_WORKSPACE_SIZE_U32: usize = 219;
const HUF_READ_STATS_WORKSPACE_SIZE: usize = HUF_READ_STATS_WORKSPACE_SIZE_U32 * 4;

unsafe extern "C" {
    fn ERR_getErrorString(code: c_int) -> *const c_char;
    fn FSE_decompress_wksp_bmi2(
        dst: *mut c_void,
        dst_capacity: usize,
        c_src: *const c_void,
        c_src_size: usize,
        max_log: c_uint,
        work_space: *mut c_void,
        wksp_size: usize,
        bmi2: c_int,
    ) -> usize;
}

#[inline(always)]
fn zstd_error(code: usize) -> usize {
    0usize.wrapping_sub(code)
}

#[inline(always)]
fn err_is_error(code: usize) -> bool {
    code > zstd_error(ZSTD_ERROR_MAX_CODE)
}

#[inline(always)]
fn err_get_error_code(code: usize) -> c_int {
    if !err_is_error(code) {
        return 0;
    }
    0usize.wrapping_sub(code) as c_int
}

#[inline(always)]
fn highbit32(value: u32) -> u32 {
    31u32.wrapping_sub(value.leading_zeros())
}

#[inline(always)]
fn add_signed_to_pos(pos: usize, delta: i32) -> usize {
    pos.wrapping_add(delta as isize as usize)
}

#[inline(always)]
unsafe fn read_le32(ptr: *const u8) -> u32 {
    // SAFETY: the caller guarantees that `ptr` addresses four readable bytes;
    // unaligned access is the exact upstream x86 `MEM_readLE32` composition.
    unsafe { ptr::read_unaligned(ptr.cast::<u32>()) }.to_le()
}

#[inline(always)]
unsafe fn read_input32(base: *const u8, pos: usize) -> u32 {
    // SAFETY: the bit-reader invariant keeps `pos..pos+4` inside the input
    // buffer whenever this helper is reached, including the end-mode fallback
    // position `hb_size - 4`.
    unsafe { read_le32(base.add(pos)) }
}

/// Copy bytes with the same inlined `rep movsb` composition GCC emits for
/// `ZSTD_memcpy`; introducing a memcpy libcall would diverge from this object.
/// The x86 kernel ABI guarantees DF is clear on function entry.
#[inline(always)]
unsafe fn copy_bytes_rep(dst: *mut u8, src: *const u8, count: usize) {
    // SAFETY: the caller guarantees that `count` bytes are readable at `src`
    // and writable at `dst`; non-overlap follows the upstream memcpy contract.
    unsafe {
        core::arch::asm!(
            "rep movsb",
            inout("rdi") dst => _,
            inout("rsi") src => _,
            inout("rcx") count => _,
            options(att_syntax, preserves_flags, nostack),
        );
    }
}

/// Zero one i16 normalized-counter cell per iteration with inlined string
/// operations, matching the oracle's memcpy/memset-free composition.
#[inline(always)]
unsafe fn zero_i16s_rep(dst: *mut i16, count: usize) {
    // SAFETY: the caller guarantees that `count` i16 cells are writable at
    // `dst`.  `ax` is fully overwritten with zero before the string store.
    unsafe {
        core::arch::asm!(
            "rep stosw",
            inout("rdi") dst => _,
            inout("rcx") count => _,
            inout("eax") 0u32 => _,
            options(att_syntax, preserves_flags, nostack),
        );
    }
}

/// Zero u32 rank cells with the same inlined `rep stosl` composition emitted
/// by the oracle for the fixed-size rank-statistics memset.
#[inline(always)]
unsafe fn zero_u32s_rep(dst: *mut u32, count: usize) {
    // SAFETY: the caller guarantees that `count` u32 cells are writable at
    // `dst`.  `eax` is fully overwritten with zero before the string store.
    unsafe {
        core::arch::asm!(
            "rep stosl",
            inout("rdi") dst => _,
            inout("rcx") count => _,
            inout("eax") 0u32 => _,
            options(att_syntax, preserves_flags, nostack),
        );
    }
}

/// Refill the 32-bit normalized-count bit window at the current byte position.
///
/// This implements the two regular upstream refills, whose cautious-end
/// expression uses `iend - 4 - ip`.  The long-repeat refill is distinct and is
/// written out at its loop because its adjustment uses `iend - 7 - ip`.
#[inline(always)]
unsafe fn refill_ncount_window(
    base: *const u8,
    hb_size: usize,
    pos: usize,
    bit_count: i32,
) -> (usize, i32, u32) {
    let mut new_pos = pos;
    let mut new_bit_count = bit_count;
    let end_minus_seven = hb_size.wrapping_sub(7);
    let end_minus_four = hb_size.wrapping_sub(4);
    let byte_delta = new_bit_count >> 3;
    let candidate = add_signed_to_pos(new_pos, byte_delta);

    if new_pos <= end_minus_seven || candidate <= end_minus_four {
        new_pos = candidate;
        new_bit_count &= 7;
    } else {
        let diff = end_minus_four.wrapping_sub(new_pos) as i32;
        new_bit_count = new_bit_count.wrapping_sub(8i32.wrapping_mul(diff));
        new_bit_count &= 31;
        new_pos = end_minus_four;
    }

    // SAFETY: both branches position the stream cursor so four bytes are
    // readable.  In the cautious end mode `new_pos` is exactly `hb_size - 4`.
    let bit_stream = unsafe { read_input32(base, new_pos) }.wrapping_shr(new_bit_count as u32);
    (new_pos, new_bit_count, bit_stream)
}

/// Shared upstream normalized-count parser template.
#[inline(always)]
unsafe fn fse_read_ncount_template(
    normalized_counter: *mut i16,
    max_sv_ptr: *mut c_uint,
    table_log_ptr: *mut c_uint,
    header_buffer: *const c_void,
    hb_size: usize,
) -> usize {
    let istart = header_buffer.cast::<u8>();
    let mut pos = 0usize;
    let mut nb_bits: i32;
    let mut remaining: i32;
    let mut threshold: i32;
    let mut bit_stream: u32;
    let mut bit_count: i32;
    let mut charnum = 0u32;
    // SAFETY: the upstream API contract requires `max_sv_ptr` to be readable.
    let max_sv = unsafe { *max_sv_ptr };
    let max_sv1 = max_sv.wrapping_add(1);
    let mut previous0 = false;

    if hb_size < 8 {
        let mut buffer = [0u8; 8];
        // SAFETY: `hb_size < 8` bytes are copied from the caller's readable
        // header buffer into the non-overlapping eight-byte stack buffer.
        unsafe {
            copy_bytes_rep(buffer.as_mut_ptr(), istart, hb_size);
        }
        // SAFETY: all pointers are forwarded under the same upstream contract;
        // the temporary buffer is readable for exactly eight bytes.
        let count_size = unsafe {
            FSE_readNCount_body_default(
                normalized_counter,
                max_sv_ptr,
                table_log_ptr,
                buffer.as_ptr().cast::<c_void>(),
                buffer.len(),
            )
        };
        if err_is_error(count_size) {
            return count_size;
        }
        if count_size > hb_size {
            return zstd_error(ZSTD_ERROR_CORRUPTION_DETECTED);
        }
        return count_size;
    }

    // SAFETY: the caller contract provides `max_sv + 1` writable i16 cells at
    // `normalized_counter`, exactly the upstream memset extent.
    unsafe {
        zero_i16s_rep(normalized_counter, max_sv1 as usize);
    }

    // SAFETY: `hb_size >= 8` here, so the first four input bytes are readable.
    bit_stream = unsafe { read_input32(istart, 0) };
    nb_bits = (bit_stream & 0xf) as i32 + FSE_MIN_TABLELOG;
    if nb_bits > FSE_TABLELOG_ABSOLUTE_MAX {
        return zstd_error(ZSTD_ERROR_TABLELOG_TOO_LARGE);
    }
    bit_stream = bit_stream.wrapping_shr(4);
    bit_count = 4;
    // SAFETY: the upstream API contract requires `table_log_ptr` to be writable.
    unsafe {
        *table_log_ptr = nb_bits as u32;
    }
    remaining = 1i32.wrapping_shl(nb_bits as u32).wrapping_add(1);
    threshold = 1i32.wrapping_shl(nb_bits as u32);
    nb_bits = nb_bits.wrapping_add(1);

    loop {
        if previous0 {
            let mut repeats = ((!bit_stream) | 0x8000_0000u32).trailing_zeros() as i32 >> 1;
            while repeats >= 12 {
                charnum = charnum.wrapping_add(3 * 12);
                if pos <= hb_size.wrapping_sub(7) {
                    pos = pos.wrapping_add(3);
                } else {
                    let diff = hb_size
                        .wrapping_sub(7)
                        .wrapping_sub(pos) as i32;
                    bit_count = bit_count.wrapping_sub(8i32.wrapping_mul(diff));
                    bit_count &= 31;
                    pos = hb_size.wrapping_sub(4);
                }
                // SAFETY: the refill branches leave `pos` at a four-byte-readable
                // position within the input, as in upstream.
                bit_stream = unsafe { read_input32(istart, pos) }.wrapping_shr(bit_count as u32);
                repeats = (((!bit_stream) | 0x8000_0000u32).trailing_zeros() >> 1) as i32;
            }
            charnum = charnum.wrapping_add((3i32.wrapping_mul(repeats)) as u32);
            bit_stream = bit_stream.wrapping_shr((2i32.wrapping_mul(repeats)) as u32);
            bit_count = bit_count.wrapping_add(2i32.wrapping_mul(repeats));

            charnum = charnum.wrapping_add(bit_stream & 3);
            bit_count = bit_count.wrapping_add(2);

            if charnum >= max_sv1 {
                break;
            }

            // SAFETY: the input base and extent are unchanged; refill implements
            // the exact upstream cautious-end cursor update.
            let refill = unsafe { refill_ncount_window(istart, hb_size, pos, bit_count) };
            pos = refill.0;
            bit_count = refill.1;
            bit_stream = refill.2;
        }

        {
            let max = 2i32
                .wrapping_mul(threshold)
                .wrapping_sub(1)
                .wrapping_sub(remaining);
            let mut count: i32;

            if bit_stream & (threshold.wrapping_sub(1) as u32) < max as u32 {
                count = (bit_stream & (threshold.wrapping_sub(1) as u32)) as i32;
                bit_count = bit_count.wrapping_add(nb_bits.wrapping_sub(1));
            } else {
                count = (bit_stream & (2i32.wrapping_mul(threshold).wrapping_sub(1) as u32)) as i32;
                if count >= threshold {
                    count = count.wrapping_sub(max);
                }
                bit_count = bit_count.wrapping_add(nb_bits);
            }

            count = count.wrapping_sub(1);
            if count >= 0 {
                remaining = remaining.wrapping_sub(count);
            } else {
                remaining = remaining.wrapping_add(count);
            }
            // SAFETY: the loop exit checks preserve the upstream invariant that
            // `charnum` is within the caller-provided normalized-counter array.
            unsafe {
                *normalized_counter.add(charnum as usize) = count as i16;
            }
            charnum = charnum.wrapping_add(1);
            previous0 = count == 0;

            if remaining < threshold {
                if remaining <= 1 {
                    break;
                }
                nb_bits = highbit32(remaining as u32).wrapping_add(1) as i32;
                threshold = 1i32.wrapping_shl(nb_bits.wrapping_sub(1) as u32);
            }
            if charnum >= max_sv1 {
                break;
            }

            // SAFETY: same input-buffer invariant as the previous refill.
            let refill = unsafe { refill_ncount_window(istart, hb_size, pos, bit_count) };
            pos = refill.0;
            bit_count = refill.1;
            bit_stream = refill.2;
        }
    }

    if remaining != 1 {
        return zstd_error(ZSTD_ERROR_CORRUPTION_DETECTED);
    }
    if charnum > max_sv1 {
        return zstd_error(ZSTD_ERROR_MAX_SYMBOL_VALUE_TOO_SMALL);
    }
    if bit_count > 32 {
        return zstd_error(ZSTD_ERROR_CORRUPTION_DETECTED);
    }
    // SAFETY: the upstream API contract requires `max_sv_ptr` to be writable.
    unsafe {
        *max_sv_ptr = charnum.wrapping_sub(1);
    }

    pos = add_signed_to_pos(pos, bit_count.wrapping_add(7) >> 3);
    pos
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn FSE_readNCount_body_default(
    normalized_counter: *mut i16,
    max_sv_ptr: *mut c_uint,
    table_log_ptr: *mut c_uint,
    header_buffer: *const c_void,
    hb_size: usize,
) -> usize {
    // SAFETY: the arguments are forwarded unchanged under the upstream contract.
    unsafe {
        fse_read_ncount_template(
            normalized_counter,
            max_sv_ptr,
            table_log_ptr,
            header_buffer,
            hb_size,
        )
    }
}

#[inline(never)]
#[no_mangle]
#[target_feature(enable = "lzcnt,bmi1,bmi2")]
unsafe extern "C" fn FSE_readNCount_body_bmi2(
    normalized_counter: *mut i16,
    max_sv_ptr: *mut c_uint,
    table_log_ptr: *mut c_uint,
    header_buffer: *const c_void,
    hb_size: usize,
) -> usize {
    // SAFETY: the arguments are forwarded unchanged under the upstream contract;
    // this body is reached only through the runtime BMI2 dispatch flag.
    unsafe {
        fse_read_ncount_template(
            normalized_counter,
            max_sv_ptr,
            table_log_ptr,
            header_buffer,
            hb_size,
        )
    }
}

/// Shared upstream Huffman-statistics parser template.
#[inline(always)]
unsafe fn huf_read_stats_template(
    huff_weight: *mut u8,
    hw_size: usize,
    rank_stats: *mut u32,
    nb_symbols_ptr: *mut c_uint,
    table_log_ptr: *mut c_uint,
    src: *const c_void,
    src_size: usize,
    work_space: *mut c_void,
    wksp_size: usize,
    bmi2: c_int,
) -> usize {
    let ip0 = src.cast::<u8>();
    let mut i_size: usize;
    let o_size: usize;

    if src_size == 0 {
        return zstd_error(ZSTD_ERROR_SRC_SIZE_WRONG);
    }
    // SAFETY: `src_size != 0`, so the first source byte is readable under the
    // upstream input contract.
    let first = unsafe { *ip0 };
    i_size = usize::from(first);

    if first >= 128 {
        o_size = i_size.wrapping_sub(127);
        i_size = o_size.wrapping_add(1) / 2;
        if i_size.wrapping_add(1) > src_size {
            return zstd_error(ZSTD_ERROR_SRC_SIZE_WRONG);
        }
        if o_size >= hw_size {
            return zstd_error(ZSTD_ERROR_CORRUPTION_DETECTED);
        }
        let mut n = 0usize;
        while n < o_size {
            let ip_index = n / 2;
            // SAFETY: the special-header length check makes `1 + ip_index`
            // readable, and `o_size < hw_size` makes both destination nibbles
            // writable for every loop step, including the final odd step.
            unsafe {
                let packed = *ip0.add(1usize.wrapping_add(ip_index));
                *huff_weight.add(n) = packed >> 4;
                *huff_weight.add(n.wrapping_add(1)) = packed & 15;
            }
            n = n.wrapping_add(2);
        }
    } else {
        if i_size.wrapping_add(1) > src_size {
            return zstd_error(ZSTD_ERROR_SRC_SIZE_WRONG);
        }
        // SAFETY: the compressed-header length check makes `ip0 + 1 ..` readable
        // for `i_size` bytes; workspace arguments are forwarded under the exact
        // `HUF_readStats_wksp` contract, and `huff_weight` has upstream size.
        o_size = unsafe {
            FSE_decompress_wksp_bmi2(
                huff_weight.cast::<c_void>(),
                hw_size.wrapping_sub(1),
                ip0.add(1).cast::<c_void>(),
                i_size,
                6,
                work_space,
                wksp_size,
                bmi2,
            )
        };
        if err_is_error(o_size) {
            return o_size;
        }
    }

    // SAFETY: upstream requires `rank_stats` to reference at least
    // `HUF_TABLELOG_MAX + 1` (13) writable u32 entries.
    unsafe {
        zero_u32s_rep(rank_stats, HUF_TABLELOG_MAX as usize + 1);
    }

    let mut weight_total = 0u32;
    let mut n = 0usize;
    while n < o_size {
        // SAFETY: `o_size` is either the checked direct-header weight count or
        // the successful FSE output length, so index `n` is readable.
        let weight = unsafe { *huff_weight.add(n) };
        if u32::from(weight) > HUF_TABLELOG_MAX {
            return zstd_error(ZSTD_ERROR_CORRUPTION_DETECTED);
        }
        // SAFETY: `weight <= HUF_TABLELOG_MAX`, therefore this index is inside
        // the caller-provided 13-entry rank table.
        unsafe {
            let cell = rank_stats.add(usize::from(weight));
            *cell = (*cell).wrapping_add(1);
        }
        weight_total = weight_total.wrapping_add(
            1u32.wrapping_shl(u32::from(weight)).wrapping_shr(1),
        );
        n = n.wrapping_add(1);
    }
    if weight_total == 0 {
        return zstd_error(ZSTD_ERROR_CORRUPTION_DETECTED);
    }

    let table_log = highbit32(weight_total).wrapping_add(1);
    if table_log > HUF_TABLELOG_MAX {
        return zstd_error(ZSTD_ERROR_CORRUPTION_DETECTED);
    }
    // SAFETY: the upstream API contract requires `table_log_ptr` to be writable.
    unsafe {
        *table_log_ptr = table_log;
    }

    let total = 1u32.wrapping_shl(table_log);
    let rest = total.wrapping_sub(weight_total);
    let rest_highbit = highbit32(rest);
    let verif = 1u32.wrapping_shl(rest_highbit);
    let last_weight = rest_highbit.wrapping_add(1);
    if verif != rest {
        return zstd_error(ZSTD_ERROR_CORRUPTION_DETECTED);
    }
    // SAFETY: `o_size` is the implied-weight insertion point.  The upstream
    // weight buffer contract includes this entry (`nbSymbols == o_size + 1`).
    unsafe {
        *huff_weight.add(o_size) = last_weight as u8;
        let cell = rank_stats.add(last_weight as usize);
        *cell = (*cell).wrapping_add(1);
    }

    // SAFETY: rank index 1 is inside the caller-provided 13-entry table.
    let rank1 = unsafe { *rank_stats.add(1) };
    if rank1 < 2 || (rank1 & 1) != 0 {
        return zstd_error(ZSTD_ERROR_CORRUPTION_DETECTED);
    }

    // SAFETY: the upstream API contract requires `nb_symbols_ptr` to be writable.
    unsafe {
        *nb_symbols_ptr = o_size.wrapping_add(1) as u32;
    }
    i_size.wrapping_add(1)
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn HUF_readStats_body_default(
    huff_weight: *mut u8,
    hw_size: usize,
    rank_stats: *mut u32,
    nb_symbols_ptr: *mut c_uint,
    table_log_ptr: *mut c_uint,
    src: *const c_void,
    src_size: usize,
    work_space: *mut c_void,
    wksp_size: usize,
) -> usize {
    // SAFETY: all arguments are forwarded unchanged under the upstream contract.
    unsafe {
        huf_read_stats_template(
            huff_weight,
            hw_size,
            rank_stats,
            nb_symbols_ptr,
            table_log_ptr,
            src,
            src_size,
            work_space,
            wksp_size,
            0,
        )
    }
}

#[inline(never)]
#[no_mangle]
#[target_feature(enable = "lzcnt,bmi1,bmi2")]
unsafe extern "C" fn HUF_readStats_body_bmi2(
    huff_weight: *mut u8,
    hw_size: usize,
    rank_stats: *mut u32,
    nb_symbols_ptr: *mut c_uint,
    table_log_ptr: *mut c_uint,
    src: *const c_void,
    src_size: usize,
    work_space: *mut c_void,
    wksp_size: usize,
) -> usize {
    // SAFETY: all arguments are forwarded unchanged under the upstream contract;
    // this body is reached only when the caller set the BMI2 flag.
    unsafe {
        huf_read_stats_template(
            huff_weight,
            hw_size,
            rank_stats,
            nb_symbols_ptr,
            table_log_ptr,
            src,
            src_size,
            work_space,
            wksp_size,
            1,
        )
    }
}

/// Return the FSE library version number.
///
/// This function has no pointer, lifetime, aliasing, or concurrency requirements.
#[no_mangle]
pub unsafe extern "C" fn FSE_versionNumber() -> c_uint {
    FSE_VERSION_NUMBER
}

/// Report whether an FSE result word encodes an error.
///
/// This function has no pointer, lifetime, aliasing, or concurrency requirements.
#[no_mangle]
pub unsafe extern "C" fn FSE_isError(code: usize) -> c_uint {
    c_uint::from(err_is_error(code))
}

/// Return the error string corresponding to an FSE result word.
///
/// This function has no caller-imposed safety requirements; the returned string
/// is immutable and has static lifetime.
#[no_mangle]
pub unsafe extern "C" fn FSE_getErrorName(code: usize) -> *const c_char {
    // SAFETY: the translated positive error enum exactly matches the callee ABI.
    unsafe { ERR_getErrorString(err_get_error_code(code)) }
}

/// Report whether a HUF result word encodes an error.
///
/// This function has no pointer, lifetime, aliasing, or concurrency requirements.
#[no_mangle]
pub unsafe extern "C" fn HUF_isError(code: usize) -> c_uint {
    c_uint::from(err_is_error(code))
}

/// Return the error string corresponding to a HUF result word.
///
/// This function has no caller-imposed safety requirements; the returned string
/// is immutable and has static lifetime.
#[no_mangle]
pub unsafe extern "C" fn HUF_getErrorName(code: usize) -> *const c_char {
    // SAFETY: the translated positive error enum exactly matches the callee ABI.
    unsafe { ERR_getErrorString(err_get_error_code(code)) }
}

/// Read a compact normalized FSE count header, with a runtime BMI2 selector.
///
/// The caller must provide writable normalized-counter and scalar output
/// pointers and a readable header buffer according to the upstream API contract.
#[no_mangle]
pub unsafe extern "C" fn FSE_readNCount_bmi2(
    normalized_counter: *mut i16,
    max_sv_ptr: *mut c_uint,
    table_log_ptr: *mut c_uint,
    header_buffer: *const c_void,
    hb_size: usize,
    bmi2: c_int,
) -> usize {
    if bmi2 != 0 {
        // SAFETY: arguments are forwarded unchanged; this target-feature body is
        // selected only by the explicit nonzero runtime BMI2 flag, as upstream.
        unsafe {
            FSE_readNCount_body_bmi2(
                normalized_counter,
                max_sv_ptr,
                table_log_ptr,
                header_buffer,
                hb_size,
            )
        }
    } else {
        // SAFETY: arguments are forwarded unchanged under the upstream contract.
        unsafe {
            FSE_readNCount_body_default(
                normalized_counter,
                max_sv_ptr,
                table_log_ptr,
                header_buffer,
                hb_size,
            )
        }
    }
}

/// Read a compact normalized FSE count header using the default body.
///
/// The caller must provide writable normalized-counter and scalar output
/// pointers and a readable header buffer according to the upstream API contract.
#[no_mangle]
pub unsafe extern "C" fn FSE_readNCount(
    normalized_counter: *mut i16,
    max_sv_ptr: *mut c_uint,
    table_log_ptr: *mut c_uint,
    header_buffer: *const c_void,
    hb_size: usize,
) -> usize {
    // SAFETY: upstream selects the non-BMI2 body unconditionally for this wrapper.
    unsafe {
        FSE_readNCount_body_default(
            normalized_counter,
            max_sv_ptr,
            table_log_ptr,
            header_buffer,
            hb_size,
        )
    }
}

/// Read compact Huffman weights using the fixed upstream stack workspace.
///
/// The caller must provide output arrays and a readable source according to the
/// upstream `HUF_readStats` API contract.
#[no_mangle]
pub unsafe extern "C" fn HUF_readStats(
    huff_weight: *mut u8,
    hw_size: usize,
    rank_stats: *mut u32,
    nb_symbols_ptr: *mut c_uint,
    table_log_ptr: *mut c_uint,
    src: *const c_void,
    src_size: usize,
) -> usize {
    let mut wksp = core::mem::MaybeUninit::<[u32; HUF_READ_STATS_WORKSPACE_SIZE_U32]>::uninit();
    // SAFETY: the uninitialized stack workspace has exactly the object-verified
    // upstream size and at least the required four-byte alignment.  It is exposed
    // only as upstream raw scratch memory; all other pointers forward unchanged.
    unsafe {
        HUF_readStats_body_default(
            huff_weight,
            hw_size,
            rank_stats,
            nb_symbols_ptr,
            table_log_ptr,
            src,
            src_size,
            wksp.as_mut_ptr().cast::<c_void>(),
            HUF_READ_STATS_WORKSPACE_SIZE,
        )
    }
}

/// Read compact Huffman weights using caller-supplied workspace and flags.
///
/// The caller must provide output arrays, readable source, and a sufficiently
/// large four-byte-aligned workspace according to the upstream API contract.
#[no_mangle]
pub unsafe extern "C" fn HUF_readStats_wksp(
    huff_weight: *mut u8,
    hw_size: usize,
    rank_stats: *mut u32,
    nb_symbols_ptr: *mut c_uint,
    table_log_ptr: *mut c_uint,
    src: *const c_void,
    src_size: usize,
    work_space: *mut c_void,
    wksp_size: usize,
    flags: c_int,
) -> usize {
    if flags & HUF_FLAGS_BMI2 != 0 {
        // SAFETY: arguments are forwarded unchanged; the target-feature body is
        // selected only when the upstream BMI2 flag bit is present.
        unsafe {
            HUF_readStats_body_bmi2(
                huff_weight,
                hw_size,
                rank_stats,
                nb_symbols_ptr,
                table_log_ptr,
                src,
                src_size,
                work_space,
                wksp_size,
            )
        }
    } else {
        // SAFETY: arguments are forwarded unchanged under the upstream contract.
        unsafe {
            HUF_readStats_body_default(
                huff_weight,
                hw_size,
                rank_stats,
                nb_symbols_ptr,
                table_log_ptr,
                src,
                src_size,
                work_space,
                wksp_size,
            )
        }
    }
}
