// SPDX-License-Identifier: GPL-2.0+ OR BSD-3-Clause
//! Object-verified transcription of Linux 7.3.7 `lib/zstd/common/fse_decompress.c`.
//!
//! Verified composition: `DYNAMIC_BMI2=1` on x86-64, 64-bit `size_t`, and
//! `FSE_FUNCTION_TYPE=BYTE`.  This object owns `FSE_buildDTable_wksp` and the
//! `FSE_decompress_wksp` implementation family.  `FSE_readNCount_bmi2` is the
//! only intended cross-object undefined and is owned by `entropy_common`.
//! BMI2 body variants use Rust target features corresponding to upstream's
//! `lzcnt,bmi,bmi2` target attribute (`bmi` is spelled `bmi1` by rustc).

use core::ffi::{c_int, c_uint, c_void};
use core::ptr;

const FSE_MAX_TABLELOG: u32 = 12;
const FSE_MAX_SYMBOL_VALUE: u32 = 255;
const FSE_DECOMPRESS_WKSP_NCOUNT_BYTES: usize = 512;
const FSE_DECOMPRESS_WKSP_DTABLE_POS_U32: usize = 128;

const ZSTD_ERROR_GENERIC: usize = 1;
const ZSTD_ERROR_CORRUPTION_DETECTED: usize = 20;
const ZSTD_ERROR_TABLELOG_TOO_LARGE: usize = 44;
const ZSTD_ERROR_MAX_SYMBOL_VALUE_TOO_LARGE: usize = 46;
const ZSTD_ERROR_DST_SIZE_TOO_SMALL: usize = 70;
const ZSTD_ERROR_SRC_SIZE_WRONG: usize = 72;

const BIT_DSTREAM_UNFINISHED: u32 = 0;
const BIT_DSTREAM_END_OF_BUFFER: u32 = 1;
const BIT_DSTREAM_COMPLETED: u32 = 2;
const BIT_DSTREAM_OVERFLOW: u32 = 3;

/// Exact upstream overflow backing store: one zeroed 64-bit cell in `.rodata`.
#[link_section = ".rodata"]
static ZERO_FILLED: usize = 0;

unsafe extern "C" {
    fn FSE_readNCount_bmi2(
        normalized_counter: *mut i16,
        max_sv_ptr: *mut c_uint,
        table_log_ptr: *mut c_uint,
        header_buffer: *const c_void,
        hb_size: usize,
        bmi2: c_int,
    ) -> usize;
}

#[repr(C)]
struct BitDStream {
    bit_container: usize,
    bits_consumed: u32,
    ptr: *const u8,
    start: *const u8,
    limit_ptr: *const u8,
}

const _: [(); 40] = [(); core::mem::size_of::<BitDStream>()];

impl BitDStream {
    const fn empty() -> Self {
        Self {
            bit_container: 0,
            bits_consumed: 0,
            ptr: ptr::null(),
            start: ptr::null(),
            limit_ptr: ptr::null(),
        }
    }
}

#[repr(C)]
struct FseDState {
    state: usize,
    table: *const u8,
}

const _: [(); 16] = [(); core::mem::size_of::<FseDState>()];

impl FseDState {
    const fn empty() -> Self {
        Self {
            state: 0,
            table: ptr::null(),
        }
    }
}

#[inline(always)]
fn zstd_error(code: usize) -> usize {
    0usize.wrapping_sub(code)
}

#[inline(always)]
fn err_is_error(code: usize) -> bool {
    code > 0usize.wrapping_sub(120)
}

#[inline(always)]
fn highbit32(value: u32) -> u32 {
    31u32.wrapping_sub(value.leading_zeros())
}

#[inline(always)]
fn ptr_addr(ptr: *const u8) -> usize {
    ptr as usize
}

#[inline(always)]
fn fse_table_entry(table: *const u8, index: usize) -> *const u8 {
    table.wrapping_add(index.wrapping_mul(4))
}

#[inline(always)]
fn fse_table_entry_mut(table: *mut u8, index: usize) -> *mut u8 {
    table.wrapping_add(index.wrapping_mul(4))
}

#[inline(always)]
unsafe fn read_le64(ptr: *const u8) -> usize {
    // SAFETY: the caller guarantees eight readable bytes at `ptr`; the stream
    // cursor is byte-aligned only, exactly like upstream `MEM_readLEST`.
    usize::from_le(unsafe { ptr::read_unaligned(ptr.cast::<usize>()) })
}

#[inline(always)]
unsafe fn write64(ptr: *mut u8, value: u64) {
    // SAFETY: the caller guarantees eight writable bytes at `ptr`.  The FSE
    // spread workspace intentionally includes eight bytes of overwrite slack.
    unsafe {
        ptr::write_unaligned(ptr.cast::<u64>(), value.to_le());
    }
}

#[inline(always)]
unsafe fn write_u16(ptr: *mut u8, value: u16) {
    // SAFETY: the caller guarantees two writable bytes at `ptr`.
    unsafe {
        ptr::write_unaligned(ptr.cast::<u16>(), value.to_le());
    }
}

#[inline(always)]
unsafe fn read_u16(ptr: *const u8) -> u16 {
    // SAFETY: the caller guarantees two readable bytes at `ptr`.
    u16::from_le(unsafe { ptr::read_unaligned(ptr.cast::<u16>()) })
}

#[inline(always)]
fn fse_build_dtable_wksp_size(table_log: u32, max_symbol_value: u32) -> usize {
    (max_symbol_value.wrapping_add(1) as usize)
        .wrapping_mul(2)
        .wrapping_add(1u64.wrapping_shl(table_log) as usize)
        .wrapping_add(8)
}

#[inline(always)]
fn fse_build_dtable_wksp_size_u32(table_log: u32, max_symbol_value: u32) -> usize {
    fse_build_dtable_wksp_size(table_log, max_symbol_value)
        .wrapping_add(3)
        / 4
}

#[inline(always)]
fn fse_dtable_size_u32(table_log: u32) -> usize {
    1usize.wrapping_add(1usize.wrapping_shl(table_log))
}

#[inline(always)]
fn fse_dtable_size(table_log: u32) -> usize {
    fse_dtable_size_u32(table_log).wrapping_mul(4)
}

#[inline(always)]
fn fse_decompress_wksp_size(table_log: u32, max_symbol_value: u32) -> usize {
    fse_dtable_size_u32(table_log)
        .wrapping_add(1)
        .wrapping_add(fse_build_dtable_wksp_size_u32(table_log, max_symbol_value))
        .wrapping_add(((FSE_MAX_SYMBOL_VALUE + 1) / 2 + 1) as usize)
        .wrapping_mul(4)
}

/// Initialize the backward little-endian bitstream exactly as upstream.
#[inline(never)]
fn bit_init_dstream(bit_d: &mut BitDStream, src_buffer: *const c_void, src_size: usize) -> usize {
    if src_size < 1 {
        *bit_d = BitDStream::empty();
        return zstd_error(ZSTD_ERROR_SRC_SIZE_WRONG);
    }

    let start = src_buffer.cast::<u8>();
    bit_d.start = start;
    bit_d.limit_ptr = start.wrapping_add(8);

    if src_size >= 8 {
        bit_d.ptr = start.wrapping_add(src_size.wrapping_sub(8));
        // SAFETY: `src_size >= 8` and `ptr` is exactly eight bytes before the
        // end of the caller-provided source buffer.
        bit_d.bit_container = unsafe { read_le64(bit_d.ptr) };
        // SAFETY: `src_size != 0`, so the final byte exists in the source buffer.
        let last_byte = unsafe { *start.add(src_size.wrapping_sub(1)) };
        bit_d.bits_consumed = if last_byte != 0 {
            8u32.wrapping_sub(highbit32(u32::from(last_byte)))
        } else {
            0
        };
        if last_byte == 0 {
            return zstd_error(ZSTD_ERROR_GENERIC);
        }
    } else {
        bit_d.ptr = start;
        // SAFETY: `src_size != 0`, so byte zero is readable.
        let mut container = usize::from(unsafe { *start });
        if src_size >= 7 {
            // SAFETY: index 6 is present when `src_size >= 7`.
            container = container.wrapping_add(usize::from(unsafe { *start.add(6) }) << 48);
        }
        if src_size >= 6 {
            // SAFETY: index 5 is present when `src_size >= 6`.
            container = container.wrapping_add(usize::from(unsafe { *start.add(5) }) << 40);
        }
        if src_size >= 5 {
            // SAFETY: index 4 is present when `src_size >= 5`.
            container = container.wrapping_add(usize::from(unsafe { *start.add(4) }) << 32);
        }
        if src_size >= 4 {
            // SAFETY: index 3 is present when `src_size >= 4`.
            container = container.wrapping_add(usize::from(unsafe { *start.add(3) }) << 24);
        }
        if src_size >= 3 {
            // SAFETY: index 2 is present when `src_size >= 3`.
            container = container.wrapping_add(usize::from(unsafe { *start.add(2) }) << 16);
        }
        if src_size >= 2 {
            // SAFETY: index 1 is present when `src_size >= 2`.
            container = container.wrapping_add(usize::from(unsafe { *start.add(1) }) << 8);
        }
        bit_d.bit_container = container;
        // SAFETY: `src_size != 0`, so the final byte exists in the source buffer.
        let last_byte = unsafe { *start.add(src_size.wrapping_sub(1)) };
        bit_d.bits_consumed = if last_byte != 0 {
            8u32.wrapping_sub(highbit32(u32::from(last_byte)))
        } else {
            0
        };
        if last_byte == 0 {
            return zstd_error(ZSTD_ERROR_CORRUPTION_DETECTED);
        }
        bit_d.bits_consumed = bit_d
            .bits_consumed
            .wrapping_add((8usize.wrapping_sub(src_size)) as u32 * 8);
    }

    src_size
}

/// Internal refill step shared by the safe reload state machine.
#[inline(never)]
unsafe fn bit_reload_dstream_internal(bit_d: &mut BitDStream) -> u32 {
    let nb_bytes = (bit_d.bits_consumed >> 3) as usize;
    bit_d.ptr = bit_d.ptr.wrapping_sub(nb_bytes);
    bit_d.bits_consumed &= 7;
    // SAFETY: this internal variant is reached only when the upstream cursor
    // invariant says the rewound pointer still covers eight readable bytes.
    bit_d.bit_container = unsafe { read_le64(bit_d.ptr) };
    BIT_DSTREAM_UNFINISHED
}

/// Refill the bitstream container while preserving upstream end-state behavior.
#[inline(always)]
unsafe fn bit_reload_dstream(bit_d: &mut BitDStream) -> u32 {
    if bit_d.bits_consumed > 64 {
        bit_d.ptr = ptr::addr_of!(ZERO_FILLED).cast::<u8>();
        return BIT_DSTREAM_OVERFLOW;
    }

    let ptr_bits = ptr_addr(bit_d.ptr);
    let limit_bits = ptr_addr(bit_d.limit_ptr);
    let start_bits = ptr_addr(bit_d.start);

    if ptr_bits >= limit_bits {
        // SAFETY: the `ptr >= limitPtr` branch is exactly the upstream case in
        // which the internal refill's eight-byte read remains inside the stream.
        return unsafe { bit_reload_dstream_internal(bit_d) };
    }
    if ptr_bits == start_bits {
        if bit_d.bits_consumed < 64 {
            return BIT_DSTREAM_END_OF_BUFFER;
        }
        return BIT_DSTREAM_COMPLETED;
    }

    let mut nb_bytes = (bit_d.bits_consumed >> 3) as usize;
    let mut result = BIT_DSTREAM_UNFINISHED;
    if ptr_bits.wrapping_sub(nb_bytes) < start_bits {
        nb_bytes = ptr_bits.wrapping_sub(start_bits);
        result = BIT_DSTREAM_END_OF_BUFFER;
    }
    bit_d.ptr = bit_d.ptr.wrapping_sub(nb_bytes);
    bit_d.bits_consumed = bit_d
        .bits_consumed
        .wrapping_sub((nb_bytes as u32).wrapping_mul(8));
    // SAFETY: the cautious adjustment clamps the rewind at `start`, and this
    // branch is only possible for streams with at least eight input bytes.
    bit_d.bit_container = unsafe { read_le64(bit_d.ptr) };
    result
}

#[inline(always)]
fn bit_look_bits(bit_d: &BitDStream, nb_bits: u32) -> usize {
    let start = 64u32
        .wrapping_sub(bit_d.bits_consumed)
        .wrapping_sub(nb_bits);
    let mask = 1usize.wrapping_shl(nb_bits).wrapping_sub(1);
    bit_d
        .bit_container
        .wrapping_shr(start & 63)
        & mask
}

#[inline(always)]
fn bit_look_bits_fast(bit_d: &BitDStream, nb_bits: u32) -> usize {
    bit_d
        .bit_container
        .wrapping_shl(bit_d.bits_consumed & 63)
        .wrapping_shr(64u32.wrapping_sub(nb_bits) & 63)
}

#[inline(always)]
fn bit_read_bits(bit_d: &mut BitDStream, nb_bits: u32) -> usize {
    let value = bit_look_bits(bit_d, nb_bits);
    bit_d.bits_consumed = bit_d.bits_consumed.wrapping_add(nb_bits);
    value
}

#[inline(always)]
fn bit_read_bits_fast(bit_d: &mut BitDStream, nb_bits: u32) -> usize {
    let value = bit_look_bits_fast(bit_d, nb_bits);
    bit_d.bits_consumed = bit_d.bits_consumed.wrapping_add(nb_bits);
    value
}

/// Initialize one FSE decode state from the decode table header.
#[inline(never)]
unsafe fn fse_init_dstate(state: &mut FseDState, bit_d: &mut BitDStream, dt: *const u32) {
    // SAFETY: `dt` is a valid FSE decode table under the upstream internal
    // contract, so its four-byte header is readable.
    let table_log = unsafe { read_u16(dt.cast::<u8>()) };
    state.state = bit_read_bits(bit_d, u32::from(table_log));
    // SAFETY: reload maintains the stream invariants established by successful
    // `BIT_initDStream`; its status is intentionally ignored here as upstream.
    unsafe {
        bit_reload_dstream(bit_d);
    }
    state.table = dt.cast::<u8>().wrapping_add(4);
}

/// Decode one symbol using the checked bit reader.
#[inline(never)]
unsafe fn fse_decode_symbol(state: &mut FseDState, bit_d: &mut BitDStream) -> u8 {
    let entry = fse_table_entry(state.table, state.state);
    // SAFETY: a valid table state indexes one four-byte decode-table entry.
    let (new_state, symbol, nb_bits) = unsafe {
        (
            read_u16(entry),
            *entry.add(2),
            u32::from(*entry.add(3)),
        )
    };
    let low_bits = bit_read_bits(bit_d, nb_bits);
    state.state = usize::from(new_state).wrapping_add(low_bits);
    symbol
}

/// Decode one symbol using the fast unchecked bit reader.
#[inline(never)]
unsafe fn fse_decode_symbol_fast(state: &mut FseDState, bit_d: &mut BitDStream) -> u8 {
    let entry = fse_table_entry(state.table, state.state);
    // SAFETY: fast mode has the same valid table-state invariant as upstream.
    let (new_state, symbol, nb_bits) = unsafe {
        (
            read_u16(entry),
            *entry.add(2),
            u32::from(*entry.add(3)),
        )
    };
    let low_bits = bit_read_bits_fast(bit_d, nb_bits);
    state.state = usize::from(new_state).wrapping_add(low_bits);
    symbol
}

/// Build the byte-symbol FSE decode table in caller-supplied memory.
#[inline(never)]
unsafe fn fse_build_dtable_internal(
    dt: *mut u32,
    normalized_counter: *const i16,
    max_symbol_value: c_uint,
    table_log: c_uint,
    work_space: *mut c_void,
    wksp_size: usize,
) -> usize {
    let table_decode = dt.cast::<u8>().wrapping_add(4);
    let symbol_next = work_space.cast::<u16>();
    let max_sv1 = max_symbol_value.wrapping_add(1);
    let table_size = 1u32.wrapping_shl(table_log);
    let mut high_threshold = table_size.wrapping_sub(1);

    if fse_build_dtable_wksp_size(table_log, max_symbol_value) > wksp_size {
        return zstd_error(ZSTD_ERROR_MAX_SYMBOL_VALUE_TOO_LARGE);
    }
    if max_symbol_value > FSE_MAX_SYMBOL_VALUE {
        return zstd_error(ZSTD_ERROR_MAX_SYMBOL_VALUE_TOO_LARGE);
    }
    if table_log > FSE_MAX_TABLELOG {
        return zstd_error(ZSTD_ERROR_TABLELOG_TOO_LARGE);
    }

    let spread = symbol_next
        .wrapping_add(max_sv1 as usize)
        .cast::<u8>();
    let mut fast_mode = 1u16;
    let large_limit = 1i32.wrapping_shl(table_log.wrapping_sub(1)) as i16;

    let mut s = 0u32;
    while s < max_sv1 {
        // SAFETY: upstream requires `max_symbol_value + 1` readable normalized
        // counter entries, and `s` is bounded by that count.
        let count = unsafe { *normalized_counter.add(s as usize) };
        if count == -1 {
            // SAFETY: a valid normalized distribution keeps `high_threshold`
            // within the decode table; malformed inputs have upstream's raw-memory behavior.
            unsafe {
                let entry = fse_table_entry_mut(table_decode, high_threshold as usize);
                *entry.add(2) = s as u8;
                *symbol_next.add(s as usize) = 1;
            }
            high_threshold = high_threshold.wrapping_sub(1);
        } else {
            if count >= large_limit {
                fast_mode = 0;
            }
            // SAFETY: `s` is within the caller-provided symbolNext workspace.
            unsafe {
                *symbol_next.add(s as usize) = count as u16;
            }
        }
        s = s.wrapping_add(1);
    }

    // SAFETY: `dt` points to the writable four-byte decode-table header.
    unsafe {
        ptr::write_unaligned(dt, u32::from(fast_mode) << 16 | table_log);
    }

    if high_threshold == table_size.wrapping_sub(1) {
        let table_mask = table_size.wrapping_sub(1) as usize;
        let step = (table_size >> 1).wrapping_add(table_size >> 3).wrapping_add(3) as usize;
        let add = 0x0101_0101_0101_0101u64;
        let mut pos = 0usize;
        let mut sv = 0u64;
        let mut symbol = 0u32;
        while symbol < max_sv1 {
            // SAFETY: `symbol` is bounded by the upstream normalized-count extent.
            let n = i32::from(unsafe { *normalized_counter.add(symbol as usize) });
            // SAFETY: the workspace size check reserves the spread bytes plus
            // eight bytes of deliberate overwrite slack used by this optimized path.
            unsafe {
                write64(spread.wrapping_add(pos), sv);
            }
            let mut i = 8i32;
            while i < n {
                // SAFETY: each overwritten octet is within the same upstream
                // spread allocation, counting the explicit eight-byte tail slack.
                unsafe {
                    write64(
                        spread.wrapping_add(pos.wrapping_add(i as isize as usize)),
                        sv,
                    );
                }
                i = i.wrapping_add(8);
            }
            pos = pos.wrapping_add(n as isize as usize);
            sv = sv.wrapping_add(add);
            symbol = symbol.wrapping_add(1);
        }

        let mut position = 0usize;
        let mut spread_pos = 0usize;
        while spread_pos < table_size as usize {
            let mut u = 0usize;
            while u < 2 {
                let u_position = position.wrapping_add(u.wrapping_mul(step)) & table_mask;
                // SAFETY: `u_position < table_size`, so the symbol byte is inside
                // the decode table; `spread_pos + u` iterates exactly tableSize bytes.
                unsafe {
                    let entry = fse_table_entry_mut(table_decode, u_position);
                    *entry.add(2) = *spread.add(spread_pos.wrapping_add(u));
                }
                u = u.wrapping_add(1);
            }
            position = position.wrapping_add(2usize.wrapping_mul(step)) & table_mask;
            spread_pos = spread_pos.wrapping_add(2);
        }
    } else {
        let table_mask = table_size.wrapping_sub(1);
        let step = (table_size >> 1)
            .wrapping_add(table_size >> 3)
            .wrapping_add(3);
        let mut position = 0u32;
        let mut symbol = 0u32;
        while symbol < max_sv1 {
            // SAFETY: `symbol` is bounded by the upstream normalized-count extent.
            let n = i32::from(unsafe { *normalized_counter.add(symbol as usize) });
            let mut i = 0i32;
            while i < n {
                // SAFETY: for a valid normalized distribution `position` is a
                // table cell; invalid distributions retain upstream raw-memory behavior.
                unsafe {
                    let entry = fse_table_entry_mut(table_decode, position as usize);
                    *entry.add(2) = symbol as u8;
                }
                position = position.wrapping_add(step) & table_mask;
                while position > high_threshold {
                    position = position.wrapping_add(step) & table_mask;
                }
                i = i.wrapping_add(1);
            }
            symbol = symbol.wrapping_add(1);
        }
        if position != 0 {
            return zstd_error(ZSTD_ERROR_GENERIC);
        }
    }

    let mut u = 0u32;
    while u < table_size {
        let entry = fse_table_entry_mut(table_decode, u as usize);
        // SAFETY: `u < table_size`, so this entry and its symbol byte are inside
        // the decode table built above.
        let symbol = unsafe { usize::from(*entry.add(2)) };
        // SAFETY: table construction only emits symbols bounded by maxSV1, so
        // the symbolNext cell exists in the caller's workspace.
        let next_state16 = unsafe {
            let cell = symbol_next.add(symbol);
            let old = *cell;
            *cell = old.wrapping_add(1);
            old
        };
        let next_state = u32::from(next_state16);
        let nb_bits = table_log.wrapping_sub(highbit32(next_state));
        let new_state = next_state
            .wrapping_shl(nb_bits)
            .wrapping_sub(table_size) as u16;
        // SAFETY: `entry` is the same in-bounds four-byte decode-table cell.
        unsafe {
            write_u16(entry, new_state);
            *entry.add(3) = nb_bits as u8;
        }
        u = u.wrapping_add(1);
    }

    0
}

/// Decompress a complete FSE stream with an already-built decode table.
#[inline(always)]
unsafe fn fse_decompress_using_dtable_generic<const FAST: bool>(
    dst: *mut c_void,
    max_dst_size: usize,
    c_src: *const c_void,
    c_src_size: usize,
    dt: *const u32,
) -> usize {
    let ostart = dst.cast::<u8>();
    let mut op = ostart;
    let omax = ostart.wrapping_add(max_dst_size);
    let olimit = omax.wrapping_sub(3);

    let mut bit_d = BitDStream::empty();
    let init_result = bit_init_dstream(&mut bit_d, c_src, c_src_size);
    if err_is_error(init_result) {
        return init_result;
    }

    let mut state1 = FseDState::empty();
    let mut state2 = FseDState::empty();
    // SAFETY: `dt` is the successfully constructed decode table and `bit_d` was
    // successfully initialized immediately above.
    unsafe {
        fse_init_dstate(&mut state1, &mut bit_d, dt);
        fse_init_dstate(&mut state2, &mut bit_d, dt);
    }

    // SAFETY: reload is part of the exact upstream initialization sequence.
    if unsafe { bit_reload_dstream(&mut bit_d) } == BIT_DSTREAM_OVERFLOW {
        return zstd_error(ZSTD_ERROR_CORRUPTION_DETECTED);
    }

    loop {
        // SAFETY: every reload operates on the live bitstream state.
        let reload_status = unsafe { bit_reload_dstream(&mut bit_d) };
        if reload_status != BIT_DSTREAM_UNFINISHED || ptr_addr(op) >= ptr_addr(olimit) {
            break;
        }

        // SAFETY: `op < olimit` implies four writable output bytes at `op` under
        // the upstream destination-capacity contract; the table states are valid.
        unsafe {
            let s0 = if FAST {
                fse_decode_symbol_fast(&mut state1, &mut bit_d)
            } else {
                fse_decode_symbol(&mut state1, &mut bit_d)
            };
            *op = s0;
            let s1 = if FAST {
                fse_decode_symbol_fast(&mut state2, &mut bit_d)
            } else {
                fse_decode_symbol(&mut state2, &mut bit_d)
            };
            *op.add(1) = s1;
            let s2 = if FAST {
                fse_decode_symbol_fast(&mut state1, &mut bit_d)
            } else {
                fse_decode_symbol(&mut state1, &mut bit_d)
            };
            *op.add(2) = s2;
            let s3 = if FAST {
                fse_decode_symbol_fast(&mut state2, &mut bit_d)
            } else {
                fse_decode_symbol(&mut state2, &mut bit_d)
            };
            *op.add(3) = s3;
        }
        op = op.wrapping_add(4);
    }

    loop {
        let tail_limit = omax.wrapping_sub(2);
        if ptr_addr(op) > ptr_addr(tail_limit) {
            return zstd_error(ZSTD_ERROR_DST_SIZE_TOO_SMALL);
        }
        // SAFETY: the preceding upstream boundary test establishes that this
        // byte write is within the caller's destination capacity.
        unsafe {
            let symbol = if FAST {
                fse_decode_symbol_fast(&mut state1, &mut bit_d)
            } else {
                fse_decode_symbol(&mut state1, &mut bit_d)
            };
            *op = symbol;
        }
        op = op.wrapping_add(1);
        // SAFETY: the bitstream state remains the live upstream stream state.
        if unsafe { bit_reload_dstream(&mut bit_d) } == BIT_DSTREAM_OVERFLOW {
            // SAFETY: upstream emits the paired final state symbol before breaking.
            unsafe {
                let symbol = if FAST {
                    fse_decode_symbol_fast(&mut state2, &mut bit_d)
                } else {
                    fse_decode_symbol(&mut state2, &mut bit_d)
                };
                *op = symbol;
            }
            op = op.wrapping_add(1);
            break;
        }

        if ptr_addr(op) > ptr_addr(tail_limit) {
            return zstd_error(ZSTD_ERROR_DST_SIZE_TOO_SMALL);
        }
        // SAFETY: the preceding upstream boundary test establishes that this
        // byte write is within the caller's destination capacity.
        unsafe {
            let symbol = if FAST {
                fse_decode_symbol_fast(&mut state2, &mut bit_d)
            } else {
                fse_decode_symbol(&mut state2, &mut bit_d)
            };
            *op = symbol;
        }
        op = op.wrapping_add(1);
        // SAFETY: the bitstream state remains the live upstream stream state.
        if unsafe { bit_reload_dstream(&mut bit_d) } == BIT_DSTREAM_OVERFLOW {
            // SAFETY: upstream emits the paired final state symbol before breaking.
            unsafe {
                let symbol = if FAST {
                    fse_decode_symbol_fast(&mut state1, &mut bit_d)
                } else {
                    fse_decode_symbol(&mut state1, &mut bit_d)
                };
                *op = symbol;
            }
            op = op.wrapping_add(1);
            break;
        }
    }

    (op as usize).wrapping_sub(ostart as usize)
}

/// Shared upstream `FSE_decompress_wksp` implementation template.
#[inline(always)]
unsafe fn fse_decompress_wksp_template(
    dst: *mut c_void,
    dst_capacity: usize,
    c_src: *const c_void,
    c_src_size: usize,
    max_log: c_uint,
    work_space: *mut c_void,
    wksp_size: usize,
    bmi2: c_int,
) -> usize {
    let istart = c_src.cast::<u8>();
    let mut ip = istart;
    let mut table_log = 0u32;
    let mut max_symbol_value = FSE_MAX_SYMBOL_VALUE;
    let mut remaining_src_size = c_src_size;

    if wksp_size < FSE_DECOMPRESS_WKSP_NCOUNT_BYTES {
        return zstd_error(ZSTD_ERROR_GENERIC);
    }

    // SAFETY: the workspace is at least the fixed 512-byte normalized-count
    // region, and the source arguments are forwarded under the upstream contract.
    let ncount_length = unsafe {
        FSE_readNCount_bmi2(
            work_space.cast::<i16>(),
            (&mut max_symbol_value) as *mut c_uint,
            (&mut table_log) as *mut c_uint,
            c_src,
            c_src_size,
            bmi2,
        )
    };
    if err_is_error(ncount_length) {
        return ncount_length;
    }
    if table_log > max_log {
        return zstd_error(ZSTD_ERROR_TABLELOG_TOO_LARGE);
    }
    ip = ip.wrapping_add(ncount_length);
    remaining_src_size = remaining_src_size.wrapping_sub(ncount_length);

    if fse_decompress_wksp_size(table_log, max_symbol_value) > wksp_size {
        return zstd_error(ZSTD_ERROR_TABLELOG_TOO_LARGE);
    }

    let dtable_size = fse_dtable_size(table_log);
    let dtable = work_space
        .cast::<u32>()
        .wrapping_add(FSE_DECOMPRESS_WKSP_DTABLE_POS_U32);
    let workspace_consumed = FSE_DECOMPRESS_WKSP_NCOUNT_BYTES.wrapping_add(dtable_size);
    let scratch = work_space.cast::<u8>().wrapping_add(workspace_consumed);
    let scratch_size = wksp_size.wrapping_sub(workspace_consumed);

    // SAFETY: the workspace size check exactly covers the fixed ncount region,
    // decode table, and residual build workspace used by this call.
    let build_result = unsafe {
        fse_build_dtable_internal(
            dtable,
            work_space.cast::<i16>(),
            max_symbol_value,
            table_log,
            scratch.cast::<c_void>(),
            scratch_size,
        )
    };
    if err_is_error(build_result) {
        return build_result;
    }

    // SAFETY: the table header was just written by the successful builder.
    let fast_mode = unsafe { read_u16(dtable.cast::<u8>().add(2)) };
    if fast_mode != 0 {
        // SAFETY: the decode table, compressed source remainder, and output
        // buffer all satisfy the internal upstream decompression contract.
        unsafe {
            fse_decompress_using_dtable_generic::<true>(
                dst,
                dst_capacity,
                ip.cast::<c_void>(),
                remaining_src_size,
                dtable,
            )
        }
    } else {
        // SAFETY: same contract as the fast-mode branch, with the checked decoder.
        unsafe {
            fse_decompress_using_dtable_generic::<false>(
                dst,
                dst_capacity,
                ip.cast::<c_void>(),
                remaining_src_size,
                dtable,
            )
        }
    }
}

#[inline(never)]
unsafe fn fse_decompress_wksp_body_default(
    dst: *mut c_void,
    dst_capacity: usize,
    c_src: *const c_void,
    c_src_size: usize,
    max_log: c_uint,
    work_space: *mut c_void,
    wksp_size: usize,
) -> usize {
    // SAFETY: all arguments are forwarded unchanged under the upstream contract.
    unsafe {
        fse_decompress_wksp_template(
            dst,
            dst_capacity,
            c_src,
            c_src_size,
            max_log,
            work_space,
            wksp_size,
            0,
        )
    }
}

#[inline(never)]
#[target_feature(enable = "lzcnt,bmi1,bmi2")]
unsafe fn fse_decompress_wksp_body_bmi2(
    dst: *mut c_void,
    dst_capacity: usize,
    c_src: *const c_void,
    c_src_size: usize,
    max_log: c_uint,
    work_space: *mut c_void,
    wksp_size: usize,
) -> usize {
    // SAFETY: all arguments are forwarded unchanged; upstream reaches this body
    // only through the explicit nonzero runtime BMI2 flag.
    unsafe {
        fse_decompress_wksp_template(
            dst,
            dst_capacity,
            c_src,
            c_src_size,
            max_log,
            work_space,
            wksp_size,
            1,
        )
    }
}

/// Build an FSE byte-symbol decoding table in caller-supplied workspace.
///
/// The caller must provide a writable decode table, readable normalized counts,
/// and a workspace at least as large as the upstream documented bound.
#[no_mangle]
pub unsafe extern "C" fn FSE_buildDTable_wksp(
    dt: *mut u32,
    normalized_counter: *const i16,
    max_symbol_value: c_uint,
    table_log: c_uint,
    work_space: *mut c_void,
    wksp_size: usize,
) -> usize {
    // SAFETY: all arguments are forwarded unchanged to the internal builder.
    unsafe {
        fse_build_dtable_internal(
            dt,
            normalized_counter,
            max_symbol_value,
            table_log,
            work_space,
            wksp_size,
        )
    }
}

/// Decompress a complete FSE stream using caller-supplied workspace.
///
/// The caller must provide readable compressed input, writable output, and a
/// workspace satisfying the upstream `FSE_DECOMPRESS_WKSP_SIZE` bound.  A
/// nonzero `bmi2` value selects the BMI2-targeted implementation body.
#[no_mangle]
pub unsafe extern "C" fn FSE_decompress_wksp_bmi2(
    dst: *mut c_void,
    dst_capacity: usize,
    c_src: *const c_void,
    c_src_size: usize,
    max_log: c_uint,
    work_space: *mut c_void,
    wksp_size: usize,
    bmi2: c_int,
) -> usize {
    if bmi2 != 0 {
        // SAFETY: arguments are forwarded unchanged; the nonzero runtime flag is
        // the exact upstream predicate for entering the BMI2-targeted body.
        unsafe {
            fse_decompress_wksp_body_bmi2(
                dst,
                dst_capacity,
                c_src,
                c_src_size,
                max_log,
                work_space,
                wksp_size,
            )
        }
    } else {
        // SAFETY: arguments are forwarded unchanged under the upstream contract.
        unsafe {
            fse_decompress_wksp_body_default(
                dst,
                dst_capacity,
                c_src,
                c_src_size,
                max_log,
                work_space,
                wksp_size,
            )
        }
    }
}
