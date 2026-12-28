// SPDX-License-Identifier: 0BSD
//! Object-verified transcription of Linux 7.3.7 `lib/xz/xz_dec_lzma2.c` (xz decoder core batch).
//!
//! LZMA2 decoder.  Config gates: all three operation modes enabled (kernel builds define
//! none of XZ_DEC_SINGLE/XZ_DEC_PREALLOC/XZ_DEC_DYNALLOC, so xz_private.h enables all);
//! `XZ_DEC_MICROLZMA` unset, so the microLZMA API tail of the C file is compile-time absent.
//!
//! Object-verified facts (pristine `xz_dec_lzma2.o`):
//! - struct xz_dec_lzma2 layout: rc@0 (range@0, code@4, init_bytes_left@8, in@0x10,
//!   in_pos@0x18, in_limit@0x20), dict@0x28 (buf@0x28, start@0x30, pos@0x38, full@0x40,
//!   limit@0x48, end@0x50, size@0x58, size_max@0x5c, allocated@0x60, mode@0x64),
//!   lzma2@0x68 (sequence@0x68, next_sequence@0x6c, uncompressed@0x70, compressed@0x78,
//!   need_dict_reset@0x80, need_props@0x81), lzma@0x88 (rep0@0x88 .. len@0x98, state@0xa0,
//!   lc@0xa4, literal_pos_mask@0xa8, pos_mask@0xac, is_match@0xb0, dist_slot@0x410,
//!   dist_special@0x610, dist_align@0x6f4, match_len_dec@0x714, rep_len_dec@0xb18,
//!   literal@0xf1c), temp.size@0x6f20, temp.buf[63]@0x6f28, sizeof = 0x6f68.
//! - `xz_dec_lzma2_create` allocates 0x6f68 bytes with `__kmalloc_large_noprof(size, 0xcc0)`;
//!   PREALLOC dictionary via `vmalloc_noprof`.
//! - lzma_reset writes 0x400 (RC_BIT_MODEL_TOTAL/2) to PROBS_TOTAL = 14134 = 0x3736 u16s.
//! - Undefined symbols: kfree, __kmalloc_large_noprof, memmove, vfree, vmalloc_noprof.
//!   gcc inlines all memcpy/memset (rep movsb/rep stos); rustc lowering differs
//!   (documented mem* variance).

#![allow(dead_code)]
#![allow(non_snake_case)]
#![allow(clippy::missing_safety_doc)]

use core::ffi::c_void;
use core::ptr;

unsafe extern "C" {
    fn __kmalloc_large_noprof(size: usize, flags: u32) -> *mut c_void;
    fn vmalloc_noprof(size: usize) -> *mut c_void;
    fn vfree(ptr: *const c_void);
    fn kfree(ptr: *const c_void);
    fn memmove(dst: *mut c_void, src: *const c_void, n: usize) -> *mut c_void;
}

/// struct xz_buf — layout object-verified: in@0, in_pos@8, in_size@16, out@24, out_pos@32, out_size@40
#[repr(C)]
pub struct XzBuf {
    in_: *const u8,
    in_pos: usize,
    in_size: usize,
    out: *mut u8,
    out_pos: usize,
    out_size: usize,
}

// enum xz_ret — object-verified against pristine cmp immediates
const XZ_OK: u32 = 0;
const XZ_STREAM_END: u32 = 1;
const XZ_MEM_ERROR: u32 = 3;
const XZ_MEMLIMIT_ERROR: u32 = 4;
const XZ_OPTIONS_ERROR: u32 = 6;
const XZ_DATA_ERROR: u32 = 7;

// enum xz_mode
const XZ_SINGLE: u32 = 0;
const XZ_PREALLOC: u32 = 1;
const XZ_DYNALLOC: u32 = 2;

// All three modes enabled in kernel builds: DEC_IS_SINGLE/PREALLOC/DYNALLOC test the value.
#[inline(always)]
fn dec_is_single(mode: u32) -> bool {
    mode == XZ_SINGLE
}
#[inline(always)]
fn dec_is_prealloc(mode: u32) -> bool {
    mode == XZ_PREALLOC
}
#[inline(always)]
fn dec_is_dynalloc(mode: u32) -> bool {
    mode == XZ_DYNALLOC
}
#[inline(always)]
fn dec_is_multi(mode: u32) -> bool {
    mode != XZ_SINGLE
}

// Range decoder initialization eats the first five bytes of each LZMA chunk.
const RC_INIT_BYTES: usize = 5;
// Minimum number of usable input bytes to safely decode one LZMA symbol.
const LZMA_IN_REQUIRED: usize = 21;

// Range coder constants
const RC_SHIFT_BITS: u32 = 8;
const RC_TOP_VALUE: u32 = 1 << 24;
const RC_BIT_MODEL_TOTAL_BITS: u32 = 11;
const RC_BIT_MODEL_TOTAL: u32 = 1 << RC_BIT_MODEL_TOTAL_BITS;
const RC_MOVE_BITS: u32 = 5;

const POS_STATES_MAX: usize = 1 << 4;

// enum lzma_state
const STATE_LIT_MATCH: u32 = 7;
const STATE_LIT_LONGREP: u32 = 8;
const STATE_LIT_SHORTREP: u32 = 9;
const STATE_NONLIT_MATCH: u32 = 10;
const STATE_NONLIT_REP: u32 = 11;
const STATES: usize = 12;
const LIT_STATES: u32 = 7;

#[inline(always)]
fn lzma_state_literal(state: &mut u32) {
    if *state <= 3 {
        // STATE_SHORTREP_LIT_LIT
        *state = 0; // STATE_LIT_LIT
    } else if *state <= STATE_LIT_SHORTREP {
        *state = state.wrapping_sub(3);
    } else {
        *state = state.wrapping_sub(6);
    }
}

#[inline(always)]
fn lzma_state_match(state: &mut u32) {
    *state = if *state < LIT_STATES {
        STATE_LIT_MATCH
    } else {
        STATE_NONLIT_MATCH
    };
}

#[inline(always)]
fn lzma_state_long_rep(state: &mut u32) {
    *state = if *state < LIT_STATES {
        STATE_LIT_LONGREP
    } else {
        STATE_NONLIT_REP
    };
}

#[inline(always)]
fn lzma_state_short_rep(state: &mut u32) {
    *state = if *state < LIT_STATES {
        STATE_LIT_SHORTREP
    } else {
        STATE_NONLIT_REP
    };
}

#[inline(always)]
fn lzma_state_is_literal(state: u32) -> bool {
    state < LIT_STATES
}

const LITERAL_CODER_SIZE: usize = 0x300;
const LITERAL_CODERS_MAX: usize = 1 << 4;
const MATCH_LEN_MIN: usize = 2;
const LEN_LOW_SYMBOLS: usize = 1 << 3;
const LEN_MID_SYMBOLS: usize = 1 << 3;
const LEN_HIGH_SYMBOLS: usize = 1 << 8;
const DIST_STATES: usize = 4;

#[inline(always)]
fn lzma_get_dist_state(len: usize) -> usize {
    if len < DIST_STATES + MATCH_LEN_MIN {
        len.wrapping_sub(MATCH_LEN_MIN)
    } else {
        DIST_STATES - 1
    }
}

const DIST_SLOTS: u32 = 1 << 6;
const DIST_MODEL_START: u32 = 4;
const DIST_MODEL_END: u32 = 14;
const FULL_DISTANCES: usize = 1 << (DIST_MODEL_END / 2);
const ALIGN_BITS: u32 = 4;
const ALIGN_SIZE: usize = 1 << ALIGN_BITS;
const PROBS_TOTAL: usize = 1846 + LITERAL_CODERS_MAX * LITERAL_CODER_SIZE;

/// struct dictionary — offsets relative to xz_dec_lzma2 base documented in header.
#[repr(C)]
struct Dictionary {
    buf: *mut u8,     // +0x00 (abs 0x28)
    start: usize,     // +0x08 (abs 0x30)
    pos: usize,       // +0x10 (abs 0x38)
    full: usize,      // +0x18 (abs 0x40)
    limit: usize,     // +0x20 (abs 0x48)
    end: usize,       // +0x28 (abs 0x50)
    size: u32,        // +0x30 (abs 0x58)
    size_max: u32,    // +0x34 (abs 0x5c)
    allocated: u32,   // +0x38 (abs 0x60)
    mode: u32,        // +0x3c (abs 0x64)
}

/// struct rc_dec.
#[repr(C)]
struct RcDec {
    range: u32,          // +0x00
    code: u32,           // +0x04
    init_bytes_left: u32, // +0x08
    in_: *const u8,      // +0x10
    in_pos: usize,       // +0x18
    in_limit: usize,     // +0x20
}

/// struct lzma_len_dec — 0x404 bytes, all u16.
#[repr(C)]
struct LzmaLenDec {
    choice: u16,
    choice2: u16,
    low: [[u16; LEN_LOW_SYMBOLS]; POS_STATES_MAX],
    mid: [[u16; LEN_MID_SYMBOLS]; POS_STATES_MAX],
    high: [u16; LEN_HIGH_SYMBOLS],
}

/// struct lzma_dec.
#[repr(C)]
struct LzmaDec {
    rep0: u32,   // +0x00 (abs 0x88)
    rep1: u32,   // +0x04 (abs 0x8c)
    rep2: u32,   // +0x08 (abs 0x90)
    rep3: u32,   // +0x0c (abs 0x94)
    len: usize,  // +0x10 (abs 0x98)
    state: u32,  // +0x18 (abs 0xa0)
    lc: u32,     // +0x1c (abs 0xa4)
    literal_pos_mask: u32, // +0x20 (abs 0xa8)
    pos_mask: u32,         // +0x24 (abs 0xac)
    is_match: [[u16; POS_STATES_MAX]; STATES],      // +0x28 (abs 0xb0)
    is_rep: [u16; STATES],                        // abs 0x230
    is_rep0: [u16; STATES],                       // abs 0x248
    is_rep1: [u16; STATES],                       // abs 0x260
    is_rep2: [u16; STATES],                       // abs 0x278
    is_rep0_long: [[u16; POS_STATES_MAX]; STATES],  // abs 0x290
    dist_slot: [[u16; DIST_SLOTS as usize]; DIST_STATES], // abs 0x410
    dist_special: [u16; FULL_DISTANCES - DIST_MODEL_END as usize], // abs 0x610
    dist_align: [u16; ALIGN_SIZE],                // abs 0x6f4
    match_len_dec: LzmaLenDec,                    // abs 0x714
    rep_len_dec: LzmaLenDec,                      // abs 0xb18
    literal: [[u16; LITERAL_CODER_SIZE]; LITERAL_CODERS_MAX], // abs 0xf1c
}

// lzma2 sequence positions
const SEQ_CONTROL: u32 = 0;
const SEQ_UNCOMPRESSED_1: u32 = 1;
const SEQ_UNCOMPRESSED_2: u32 = 2;
const SEQ_COMPRESSED_0: u32 = 3;
const SEQ_COMPRESSED_1: u32 = 4;
const SEQ_PROPERTIES: u32 = 5;
const SEQ_LZMA_PREPARE: u32 = 6;
const SEQ_LZMA_RUN: u32 = 7;
const SEQ_COPY: u32 = 8;

/// struct lzma2_dec.
#[repr(C)]
struct Lzma2Dec {
    sequence: u32,      // +0x00 (abs 0x68)
    next_sequence: u32, // +0x04 (abs 0x6c)
    uncompressed: usize, // +0x08 (abs 0x70)
    compressed: usize,  // +0x10 (abs 0x78)
    need_dict_reset: bool, // +0x18 (abs 0x80)
    need_props: bool,   // +0x19 (abs 0x81)
}

/// struct xz_dec_lzma2 — sizeof 0x6f68 object-verified.
#[repr(C)]
pub struct XzDecLzma2 {
    rc: RcDec,
    dict: Dictionary,
    lzma2: Lzma2Dec,
    lzma: LzmaDec,
    temp_size: usize,         // abs 0x6f20
    temp_buf: [u8; 3 * LZMA_IN_REQUIRED], // abs 0x6f28, 63 bytes
}

const _: () = assert!(core::mem::size_of::<XzDecLzma2>() == 0x6f68);
const _: () = assert!(core::mem::offset_of!(XzDecLzma2, dict) == 0x28);
const _: () = assert!(core::mem::offset_of!(XzDecLzma2, lzma2) == 0x68);
const _: () = assert!(core::mem::offset_of!(XzDecLzma2, lzma) == 0x88);
const _: () = assert!(core::mem::offset_of!(XzDecLzma2, temp_size) == 0x6f20);
const _: () = assert!(core::mem::offset_of!(XzDecLzma2, temp_buf) == 0x6f28);
const _: () = assert!(core::mem::offset_of!(LzmaDec, len) == 0x10);
const _: () = assert!(core::mem::offset_of!(LzmaDec, state) == 0x18);
const _: () = assert!(core::mem::offset_of!(LzmaDec, is_match) == 0x28);
const _: () = assert!(core::mem::size_of::<LzmaLenDec>() == 0x404);
const _: () = assert!(core::mem::size_of::<LzmaDec>() == 0x6e98);

/**************
 * Dictionary *
 **************/

/// Reset the dictionary state; in single-call mode point it at the output buffer.
#[inline(always)]
unsafe fn dict_reset(dict: &mut Dictionary, b: *mut XzBuf) {
    unsafe {
        if dec_is_single(dict.mode) {
            dict.buf = (*b).out.wrapping_add((*b).out_pos);
            dict.end = (*b).out_size.wrapping_sub((*b).out_pos);
        }

        dict.start = 0;
        dict.pos = 0;
        dict.limit = 0;
        dict.full = 0;
    }
}

/// Set dictionary write limit.
#[inline(always)]
unsafe fn dict_limit(dict: &mut Dictionary, out_max: usize) {
    if dict.end.wrapping_sub(dict.pos) <= out_max {
        dict.limit = dict.end;
    } else {
        dict.limit = dict.pos.wrapping_add(out_max);
    }
}

/// Return true if at least one byte can be written into the dictionary.
#[inline(always)]
unsafe fn dict_has_space(dict: &Dictionary) -> bool {
    dict.pos < dict.limit
}

/// Get a byte from the dictionary at the given distance.
#[inline(always)]
unsafe fn dict_get(dict: &Dictionary, dist: usize) -> u32 {
    unsafe {
        let mut offset = dict.pos.wrapping_sub(dist).wrapping_sub(1);

        if dist >= dict.pos {
            offset = offset.wrapping_add(dict.end);
        }

        if dict.full > 0 {
            u32::from(*dict.buf.wrapping_add(offset))
        } else {
            0
        }
    }
}

/// Put one byte into the dictionary.  It is assumed that there is space for it.
#[inline(always)]
unsafe fn dict_put(dict: &mut Dictionary, byte: u8) {
    unsafe {
        let pos = dict.pos;
        *dict.buf.wrapping_add(pos) = byte;
        dict.pos = pos.wrapping_add(1);

        if dict.full < dict.pos {
            dict.full = dict.pos;
        }
    }
}

/// Repeat given number of bytes from the given distance.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn dict_repeat(dict: &mut Dictionary, len: *mut usize, dist: usize) -> bool {
    unsafe {
        if dist >= dict.full || dist >= dict.size as usize {
            return false;
        }

        let avail = dict.limit.wrapping_sub(dict.pos);
        let mut left = if avail < *len { avail } else { *len };
        *len = (*len).wrapping_sub(left);

        let mut back = dict.pos.wrapping_sub(dist).wrapping_sub(1);
        if dist >= dict.pos {
            back = back.wrapping_add(dict.end);
        }

        loop {
            let pos = dict.pos;
            let b = *dict.buf.wrapping_add(back);
            *dict.buf.wrapping_add(pos) = b;
            dict.pos = pos.wrapping_add(1);
            back = back.wrapping_add(1);
            if back == dict.end {
                back = 0;
            }
            left = left.wrapping_sub(1);
            if left == 0 {
                break;
            }
        }

        if dict.full < dict.pos {
            dict.full = dict.pos;
        }

        true
    }
}

/// Copy uncompressed data as is from input to dictionary and output buffers.
#[inline(always)]
unsafe fn dict_uncompressed(dict: &mut Dictionary, b: *mut XzBuf, left: *mut usize) {
    unsafe {
        while *left > 0 && (*b).in_pos < (*b).in_size && (*b).out_pos < (*b).out_size {
            let in_avail = (*b).in_size.wrapping_sub((*b).in_pos);
            let out_avail = (*b).out_size.wrapping_sub((*b).out_pos);
            let mut copy_size = if in_avail < out_avail { in_avail } else { out_avail };
            if copy_size > dict.end.wrapping_sub(dict.pos) {
                copy_size = dict.end.wrapping_sub(dict.pos);
            }
            if copy_size > *left {
                copy_size = *left;
            }

            *left = (*left).wrapping_sub(copy_size);

            /*
             * If doing in-place decompression in single-call mode and the
             * uncompressed size of the file is larger than the caller
             * thought (i.e. it is invalid input!), the buffers below may
             * overlap and cause undefined behavior with memcpy().
             * With valid inputs memcpy() would be fine here.
             */
            ptr::copy(
                (*b).in_.wrapping_add((*b).in_pos),
                dict.buf.wrapping_add(dict.pos),
                copy_size,
            );
            dict.pos = dict.pos.wrapping_add(copy_size);

            if dict.full < dict.pos {
                dict.full = dict.pos;
            }

            if dec_is_multi(dict.mode) {
                if dict.pos == dict.end {
                    dict.pos = 0;
                }

                // Like above but for multi-call mode: use memmove()
                // to avoid undefined behavior with invalid input.
                ptr::copy(
                    (*b).in_.wrapping_add((*b).in_pos),
                    (*b).out.wrapping_add((*b).out_pos),
                    copy_size,
                );
            }

            dict.start = dict.pos;

            (*b).out_pos = (*b).out_pos.wrapping_add(copy_size);
            (*b).in_pos = (*b).in_pos.wrapping_add(copy_size);
        }
    }
}

/// Flush pending data from dictionary to b->out.
#[inline(always)]
unsafe fn dict_flush(dict: &mut Dictionary, b: *mut XzBuf) -> usize {
    unsafe {
        let copy_size = dict.pos.wrapping_sub(dict.start);

        if dec_is_multi(dict.mode) {
            if dict.pos == dict.end {
                dict.pos = 0;
            }

            // These buffers cannot overlap in multi-call mode.
            ptr::copy_nonoverlapping(
                dict.buf.wrapping_add(dict.start),
                (*b).out.wrapping_add((*b).out_pos),
                copy_size,
            );
        }

        dict.start = dict.pos;
        (*b).out_pos = (*b).out_pos.wrapping_add(copy_size);
        copy_size
    }
}

/*****************
 * Range decoder *
 *****************/

/// Reset the range decoder.
#[inline(always)]
unsafe fn rc_reset(rc: &mut RcDec) {
    rc.range = u32::MAX; // (uint32_t)-1
    rc.code = 0;
    rc.init_bytes_left = RC_INIT_BYTES as u32;
}

/// Read the first five initial bytes into rc->code if not done already.
#[inline(always)]
unsafe fn rc_read_init(rc: &mut RcDec, b: *mut XzBuf) -> bool {
    unsafe {
        while rc.init_bytes_left > 0 {
            if (*b).in_pos == (*b).in_size {
                return false;
            }

            rc.code = (rc.code << 8).wrapping_add(u32::from(*(*b).in_.wrapping_add((*b).in_pos)));
            (*b).in_pos = (*b).in_pos.wrapping_add(1);
            rc.init_bytes_left = rc.init_bytes_left.wrapping_sub(1);
        }

        true
    }
}

/// Return true if there may not be enough input for the next decoding loop.
#[inline(always)]
unsafe fn rc_limit_exceeded(rc: &RcDec) -> bool {
    rc.in_pos > rc.in_limit
}

/// Return true if it is possible that we have reached the end of the LZMA chunk.
#[inline(always)]
unsafe fn rc_is_finished(rc: &RcDec) -> bool {
    rc.code == 0
}

/// Read the next input byte if needed.
#[inline(always)]
unsafe fn rc_normalize(rc: &mut RcDec) {
    unsafe {
        if rc.range < RC_TOP_VALUE {
            rc.range <<= RC_SHIFT_BITS;
            rc.code = (rc.code << RC_SHIFT_BITS)
                .wrapping_add(u32::from(*rc.in_.wrapping_add(rc.in_pos)));
            rc.in_pos = rc.in_pos.wrapping_add(1);
        }
    }
}

/// Decode one bit.  Must return int (not bool) like upstream.
#[inline(always)]
unsafe fn rc_bit(rc: &mut RcDec, prob: *mut u16) -> i32 {
    unsafe {
        rc_normalize(rc);
        let bound = (rc.range >> RC_BIT_MODEL_TOTAL_BITS).wrapping_mul(u32::from(*prob));
        let bit: i32;
        if rc.code < bound {
            rc.range = bound;
            let p = *prob;
            *prob = p.wrapping_add(((RC_BIT_MODEL_TOTAL as u16).wrapping_sub(p)) >> RC_MOVE_BITS);
            bit = 0;
        } else {
            rc.range = rc.range.wrapping_sub(bound);
            rc.code = rc.code.wrapping_sub(bound);
            let p = *prob;
            *prob = p.wrapping_sub(p >> RC_MOVE_BITS);
            bit = 1;
        }

        bit
    }
}

/// Decode a bittree starting from the most significant bit.
#[inline(always)]
unsafe fn rc_bittree(rc: &mut RcDec, probs: *mut u16, limit: u32) -> u32 {
    unsafe {
        let mut symbol: u32 = 1;

        loop {
            if rc_bit(rc, probs.wrapping_add(symbol as usize)) != 0 {
                symbol = (symbol << 1).wrapping_add(1);
            } else {
                symbol <<= 1;
            }
            if symbol >= limit {
                break;
            }
        }

        symbol
    }
}

/// Decode a bittree starting from the least significant bit.
#[inline(always)]
unsafe fn rc_bittree_reverse(rc: &mut RcDec, probs: *mut u16, dest: *mut u32, limit: u32) {
    unsafe {
        let mut symbol: u32 = 1;
        let mut i: u32 = 0;

        loop {
            if rc_bit(rc, probs.wrapping_add(symbol as usize)) != 0 {
                symbol = (symbol << 1).wrapping_add(1);
                *dest = (*dest).wrapping_add(1u32.wrapping_shl(i));
            } else {
                symbol <<= 1;
            }
            i = i.wrapping_add(1);
            if i >= limit {
                break;
            }
        }
    }
}

/// Decode direct bits (fixed fifty-fifty probability).
#[inline(always)]
unsafe fn rc_direct(rc: &mut RcDec, dest: *mut u32, mut limit: u32) {
    unsafe {
        loop {
            rc_normalize(rc);
            rc.range >>= 1;
            rc.code = rc.code.wrapping_sub(rc.range);
            let mask = 0u32.wrapping_sub(rc.code >> 31);
            rc.code = rc.code.wrapping_add(rc.range & mask);
            *dest = (*dest << 1).wrapping_add(mask.wrapping_add(1));
            limit = limit.wrapping_sub(1);
            if limit == 0 {
                break;
            }
        }
    }
}

/********
 * LZMA *
 ********/

/// Get pointer to literal coder probability array.
#[inline(always)]
unsafe fn lzma_literal_probs(s: &mut XzDecLzma2) -> *mut u16 {
    unsafe {
        let prev_byte = dict_get(&s.dict, 0);
        let low = prev_byte.wrapping_shr(8u32.wrapping_sub(s.lzma.lc));
        let high = ((s.dict.pos & s.lzma.literal_pos_mask as usize) as u32).wrapping_shl(s.lzma.lc);
        let idx = low.wrapping_add(high) as usize;
        (ptr::addr_of_mut!(s.lzma.literal) as *mut u16)
            .wrapping_add(idx.wrapping_mul(LITERAL_CODER_SIZE))
    }
}

/// Decode a literal (one 8-bit byte).
#[inline(always)]
unsafe fn lzma_literal(s: &mut XzDecLzma2) {
    unsafe {
        let probs = lzma_literal_probs(s);
        let mut symbol: u32;

        if lzma_state_is_literal(s.lzma.state) {
            symbol = rc_bittree(&mut s.rc, probs, 0x100);
        } else {
            symbol = 1;
            let mut match_byte = dict_get(&s.dict, s.lzma.rep0 as usize) << 1;
            let mut offset: u32 = 0x100;

            loop {
                let match_bit = match_byte & offset;
                match_byte <<= 1;
                let i = offset.wrapping_add(match_bit).wrapping_add(symbol);

                if rc_bit(&mut s.rc, probs.wrapping_add(i as usize)) != 0 {
                    symbol = (symbol << 1).wrapping_add(1);
                    offset &= match_bit;
                } else {
                    symbol <<= 1;
                    offset &= !match_bit;
                }
                if symbol >= 0x100 {
                    break;
                }
            }
        }

        dict_put(&mut s.dict, symbol as u8);
        lzma_state_literal(&mut s.lzma.state);
    }
}

/// Decode the length of the match into s->lzma.len.
#[inline(never)]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn lzma_len(s: *mut XzDecLzma2, l: *mut LzmaLenDec, pos_state: u32) {
    unsafe {
        let probs: *mut u16;
        let limit: u32;

        if rc_bit(&mut (*s).rc, ptr::addr_of_mut!((*l).choice)) == 0 {
            probs = (ptr::addr_of_mut!((*l).low) as *mut u16)
                .wrapping_add((pos_state as usize).wrapping_mul(LEN_LOW_SYMBOLS));
            limit = LEN_LOW_SYMBOLS as u32;
            (*s).lzma.len = MATCH_LEN_MIN;
        } else {
            if rc_bit(&mut (*s).rc, ptr::addr_of_mut!((*l).choice2)) == 0 {
                probs = (ptr::addr_of_mut!((*l).mid) as *mut u16)
                    .wrapping_add((pos_state as usize).wrapping_mul(LEN_MID_SYMBOLS));
                limit = LEN_MID_SYMBOLS as u32;
                (*s).lzma.len = MATCH_LEN_MIN + LEN_LOW_SYMBOLS;
            } else {
                probs = ptr::addr_of_mut!((*l).high) as *mut u16;
                limit = LEN_HIGH_SYMBOLS as u32;
                (*s).lzma.len = MATCH_LEN_MIN + LEN_LOW_SYMBOLS + LEN_MID_SYMBOLS;
            }
        }

        (*s).lzma.len = ((*s).lzma.len as usize).wrapping_add(
            (rc_bittree(&mut (*s).rc, probs, limit) as usize).wrapping_sub(limit as usize),
        );
    }
}

/// Decode a match.  The distance will be stored in s->lzma.rep0.
#[inline(always)]
unsafe fn lzma_match(s: &mut XzDecLzma2, pos_state: u32) {
    unsafe {
        lzma_state_match(&mut s.lzma.state);

        s.lzma.rep3 = s.lzma.rep2;
        s.lzma.rep2 = s.lzma.rep1;
        s.lzma.rep1 = s.lzma.rep0;

        lzma_len(s as *mut XzDecLzma2, ptr::addr_of_mut!(s.lzma.match_len_dec), pos_state);

        let probs = (ptr::addr_of_mut!(s.lzma.dist_slot) as *mut u16)
            .wrapping_add(lzma_get_dist_state(s.lzma.len).wrapping_mul(DIST_SLOTS as usize));
        let dist_slot = rc_bittree(&mut s.rc, probs, DIST_SLOTS).wrapping_sub(DIST_SLOTS);

        if dist_slot < DIST_MODEL_START {
            s.lzma.rep0 = dist_slot;
        } else {
            let limit = (dist_slot >> 1).wrapping_sub(1);
            s.lzma.rep0 = 2u32.wrapping_add(dist_slot & 1);

            if dist_slot < DIST_MODEL_END {
                s.lzma.rep0 = s.lzma.rep0.wrapping_shl(limit);
                let off = s
                    .lzma
                    .rep0
                    .wrapping_sub(dist_slot)
                    .wrapping_sub(1) as i32 as isize;
                let probs = (ptr::addr_of_mut!(s.lzma.dist_special) as *mut u16)
                    .wrapping_offset(off);
                rc_bittree_reverse(&mut s.rc, probs, &mut s.lzma.rep0, limit);
            } else {
                rc_direct(&mut s.rc, &mut s.lzma.rep0, limit.wrapping_sub(ALIGN_BITS));
                s.lzma.rep0 <<= ALIGN_BITS;
                rc_bittree_reverse(
                    &mut s.rc,
                    ptr::addr_of_mut!(s.lzma.dist_align) as *mut u16,
                    &mut s.lzma.rep0,
                    ALIGN_BITS,
                );
            }
        }
    }
}

/// Decode a repeated match.  The distance will be stored in s->lzma.rep0.
#[inline(always)]
unsafe fn lzma_rep_match(s: &mut XzDecLzma2, pos_state: u32) {
    unsafe {
        let tmp: u32;
        let state = s.lzma.state as usize;

        if rc_bit(
            &mut s.rc,
            (ptr::addr_of_mut!(s.lzma.is_rep0) as *mut u16).wrapping_add(state),
        ) == 0
        {
            if rc_bit(
                &mut s.rc,
                (ptr::addr_of_mut!(s.lzma.is_rep0_long) as *mut u16)
                    .wrapping_add(state.wrapping_mul(POS_STATES_MAX).wrapping_add(pos_state as usize)),
            ) == 0
            {
                lzma_state_short_rep(&mut s.lzma.state);
                s.lzma.len = 1;
                return;
            }
        } else {
            if rc_bit(
                &mut s.rc,
                (ptr::addr_of_mut!(s.lzma.is_rep1) as *mut u16).wrapping_add(state),
            ) == 0
            {
                tmp = s.lzma.rep1;
            } else {
                if rc_bit(
                    &mut s.rc,
                    (ptr::addr_of_mut!(s.lzma.is_rep2) as *mut u16).wrapping_add(state),
                ) == 0
                {
                    tmp = s.lzma.rep2;
                } else {
                    tmp = s.lzma.rep3;
                    s.lzma.rep3 = s.lzma.rep2;
                }

                s.lzma.rep2 = s.lzma.rep1;
            }

            s.lzma.rep1 = s.lzma.rep0;
            s.lzma.rep0 = tmp;
        }

        lzma_state_long_rep(&mut s.lzma.state);
        lzma_len(s as *mut XzDecLzma2, ptr::addr_of_mut!(s.lzma.rep_len_dec), pos_state);
    }
}

/// LZMA decoder core.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn lzma_main(s: &mut XzDecLzma2) -> bool {
    unsafe {
        /*
         * If the dictionary write limit was reached during the previous call,
         * try to finish the possibly pending repeat in the dictionary.
         */
        if dict_has_space(&s.dict) && s.lzma.len > 0 {
            dict_repeat(&mut s.dict, &mut s.lzma.len, s.lzma.rep0 as usize);
        }

        /*
         * Decode more LZMA symbols.  One iteration may consume up to
         * LZMA_IN_REQUIRED - 1 bytes.
         */
        while dict_has_space(&s.dict) && !rc_limit_exceeded(&s.rc) {
            let pos_state = (s.dict.pos & s.lzma.pos_mask as usize) as u32;
            let state = s.lzma.state as usize;

            if rc_bit(
                &mut s.rc,
                (ptr::addr_of_mut!(s.lzma.is_match) as *mut u16)
                    .wrapping_add(state.wrapping_mul(POS_STATES_MAX).wrapping_add(pos_state as usize)),
            ) == 0
            {
                lzma_literal(s);
            } else {
                if rc_bit(
                    &mut s.rc,
                    (ptr::addr_of_mut!(s.lzma.is_rep) as *mut u16).wrapping_add(state),
                ) != 0
                {
                    lzma_rep_match(s, pos_state);
                } else {
                    lzma_match(s, pos_state);
                }

                if !dict_repeat(&mut s.dict, &mut s.lzma.len, s.lzma.rep0 as usize) {
                    return false;
                }
            }
        }

        /*
         * Having the range decoder always normalized when we are outside
         * this function makes it easier to correctly handle end of the chunk.
         */
        rc_normalize(&mut s.rc);

        true
    }
}

/// Reset the LZMA decoder and range decoder state.
#[inline(always)]
unsafe fn lzma_reset(s: &mut XzDecLzma2) {
    unsafe {
        s.lzma.state = 0; // STATE_LIT_LIT
        s.lzma.rep0 = 0;
        s.lzma.rep1 = 0;
        s.lzma.rep2 = 0;
        s.lzma.rep3 = 0;
        s.lzma.len = 0;

        /*
         * All probabilities are initialized to the same value.  This hack
         * makes the code smaller by avoiding a separate loop for each
         * probability array.
         */
        let probs = ptr::addr_of_mut!(s.lzma.is_match) as *mut u16;
        let mut i: usize = 0;
        while i < PROBS_TOTAL {
            *probs.wrapping_add(i) = (RC_BIT_MODEL_TOTAL / 2) as u16;
            i = i.wrapping_add(1);
        }

        rc_reset(&mut s.rc);
    }
}

/// Decode and validate LZMA properties (lc/lp/pb).
#[inline(always)]
unsafe fn lzma_props(s: &mut XzDecLzma2, mut props: u8) -> bool {
    unsafe {
        if props > (4 * 5 + 4) * 9 + 8 {
            return false;
        }

        s.lzma.pos_mask = 0;
        while props >= 9 * 5 {
            props = props.wrapping_sub(9 * 5);
            s.lzma.pos_mask = s.lzma.pos_mask.wrapping_add(1);
        }

        s.lzma.pos_mask = 1u32.wrapping_shl(s.lzma.pos_mask).wrapping_sub(1);

        s.lzma.literal_pos_mask = 0;
        while props >= 9 {
            props = props.wrapping_sub(9);
            s.lzma.literal_pos_mask = s.lzma.literal_pos_mask.wrapping_add(1);
        }

        s.lzma.lc = u32::from(props);

        if s.lzma.lc.wrapping_add(s.lzma.literal_pos_mask) > 4 {
            return false;
        }

        s.lzma.literal_pos_mask = 1u32.wrapping_shl(s.lzma.literal_pos_mask).wrapping_sub(1);

        lzma_reset(s);

        true
    }
}

/*********
 * LZMA2 *
 *********/

/// Make the LZMA decoder's input-readahead assumption safe; see upstream comments.
#[inline(always)]
unsafe fn lzma2_lzma(s: &mut XzDecLzma2, b: *mut XzBuf) -> bool {
    unsafe {
        let mut in_avail = (*b).in_size.wrapping_sub((*b).in_pos);
        if s.temp_size > 0 || s.lzma2.compressed == 0 {
            let mut tmp = (2 * LZMA_IN_REQUIRED).wrapping_sub(s.temp_size);
            if tmp > s.lzma2.compressed.wrapping_sub(s.temp_size) {
                tmp = s.lzma2.compressed.wrapping_sub(s.temp_size);
            }
            if tmp > in_avail {
                tmp = in_avail;
            }

            ptr::copy_nonoverlapping(
                (*b).in_.wrapping_add((*b).in_pos),
                s.temp_buf.as_mut_ptr().wrapping_add(s.temp_size),
                tmp,
            );

            if s.temp_size.wrapping_add(tmp) == s.lzma2.compressed {
                // memzero the rest of the temp buffer
                let zero_start = s.temp_size.wrapping_add(tmp);
                let zero_len = (3 * LZMA_IN_REQUIRED)
                    .wrapping_sub(s.temp_size)
                    .wrapping_sub(tmp);
                ptr::write_bytes(s.temp_buf.as_mut_ptr().wrapping_add(zero_start), 0, zero_len);
                s.rc.in_limit = s.temp_size.wrapping_add(tmp);
            } else if s.temp_size.wrapping_add(tmp) < LZMA_IN_REQUIRED {
                s.temp_size = s.temp_size.wrapping_add(tmp);
                (*b).in_pos = (*b).in_pos.wrapping_add(tmp);
                return true;
            } else {
                s.rc.in_limit = s
                    .temp_size
                    .wrapping_add(tmp)
                    .wrapping_sub(LZMA_IN_REQUIRED);
            }

            s.rc.in_ = s.temp_buf.as_ptr();
            s.rc.in_pos = 0;

            if !lzma_main(s) || s.rc.in_pos > s.temp_size.wrapping_add(tmp) {
                return false;
            }

            s.lzma2.compressed = s.lzma2.compressed.wrapping_sub(s.rc.in_pos);

            if s.rc.in_pos < s.temp_size {
                s.temp_size = s.temp_size.wrapping_sub(s.rc.in_pos);
                memmove(
                    s.temp_buf.as_mut_ptr() as *mut c_void,
                    s.temp_buf.as_ptr().wrapping_add(s.rc.in_pos) as *const c_void,
                    s.temp_size,
                );
                return true;
            }

            (*b).in_pos = (*b)
                .in_pos
                .wrapping_add(s.rc.in_pos.wrapping_sub(s.temp_size));
            s.temp_size = 0;
        }

        in_avail = (*b).in_size.wrapping_sub((*b).in_pos);
        if in_avail >= LZMA_IN_REQUIRED {
            s.rc.in_ = (*b).in_;
            s.rc.in_pos = (*b).in_pos;

            if in_avail >= s.lzma2.compressed.wrapping_add(LZMA_IN_REQUIRED) {
                s.rc.in_limit = (*b).in_pos.wrapping_add(s.lzma2.compressed);
            } else {
                s.rc.in_limit = (*b).in_size.wrapping_sub(LZMA_IN_REQUIRED);
            }

            if !lzma_main(s) {
                return false;
            }

            in_avail = s.rc.in_pos.wrapping_sub((*b).in_pos);
            if in_avail > s.lzma2.compressed {
                return false;
            }

            s.lzma2.compressed = s.lzma2.compressed.wrapping_sub(in_avail);
            (*b).in_pos = s.rc.in_pos;
        }

        in_avail = (*b).in_size.wrapping_sub((*b).in_pos);
        if in_avail < LZMA_IN_REQUIRED {
            if in_avail > s.lzma2.compressed {
                in_avail = s.lzma2.compressed;
            }

            ptr::copy_nonoverlapping(
                (*b).in_.wrapping_add((*b).in_pos),
                s.temp_buf.as_mut_ptr(),
                in_avail,
            );
            s.temp_size = in_avail;
            (*b).in_pos = (*b).in_pos.wrapping_add(in_avail);
        }

        true
    }
}

/// LZMA2 control layer; forwards LZMA decoding or copying to other functions.
#[no_mangle]
pub unsafe extern "C" fn xz_dec_lzma2_run(s: *mut XzDecLzma2, b: *mut XzBuf) -> u32 {
    unsafe {
        let s = &mut *s;

        while (*b).in_pos < (*b).in_size || s.lzma2.sequence == SEQ_LZMA_RUN {
            match s.lzma2.sequence {
                SEQ_CONTROL => {
                    // LZMA2 control byte
                    let tmp = u32::from(*(*b).in_.wrapping_add((*b).in_pos));
                    (*b).in_pos = (*b).in_pos.wrapping_add(1);

                    if tmp == 0x00 {
                        return XZ_STREAM_END;
                    }

                    if tmp >= 0xE0 || tmp == 0x01 {
                        s.lzma2.need_props = true;
                        s.lzma2.need_dict_reset = false;
                        dict_reset(&mut s.dict, b);
                    } else if s.lzma2.need_dict_reset {
                        return XZ_DATA_ERROR;
                    }

                    if tmp >= 0x80 {
                        s.lzma2.uncompressed = ((tmp & 0x1F) << 16) as usize;
                        s.lzma2.sequence = SEQ_UNCOMPRESSED_1;

                        if tmp >= 0xC0 {
                            /*
                             * When there are new properties,
                             * state reset is done at
                             * SEQ_PROPERTIES.
                             */
                            s.lzma2.need_props = false;
                            s.lzma2.next_sequence = SEQ_PROPERTIES;
                        } else if s.lzma2.need_props {
                            return XZ_DATA_ERROR;
                        } else {
                            s.lzma2.next_sequence = SEQ_LZMA_PREPARE;
                            if tmp >= 0xA0 {
                                lzma_reset(s);
                            }
                        }
                    } else {
                        if tmp > 0x02 {
                            return XZ_DATA_ERROR;
                        }

                        s.lzma2.sequence = SEQ_COMPRESSED_0;
                        s.lzma2.next_sequence = SEQ_COPY;
                    }
                }

                SEQ_UNCOMPRESSED_1 => {
                    s.lzma2.uncompressed = s.lzma2.uncompressed.wrapping_add(
                        (u32::from(*(*b).in_.wrapping_add((*b).in_pos)) << 8) as usize,
                    );
                    (*b).in_pos = (*b).in_pos.wrapping_add(1);
                    s.lzma2.sequence = SEQ_UNCOMPRESSED_2;
                }

                SEQ_UNCOMPRESSED_2 => {
                    s.lzma2.uncompressed = s.lzma2.uncompressed.wrapping_add(
                        (u32::from(*(*b).in_.wrapping_add((*b).in_pos)) as usize).wrapping_add(1),
                    );
                    (*b).in_pos = (*b).in_pos.wrapping_add(1);
                    s.lzma2.sequence = SEQ_COMPRESSED_0;
                }

                SEQ_COMPRESSED_0 => {
                    s.lzma2.compressed =
                        ((u32::from(*(*b).in_.wrapping_add((*b).in_pos))) << 8) as usize;
                    (*b).in_pos = (*b).in_pos.wrapping_add(1);
                    s.lzma2.sequence = SEQ_COMPRESSED_1;
                }

                SEQ_COMPRESSED_1 => {
                    s.lzma2.compressed = s.lzma2.compressed.wrapping_add(
                        (u32::from(*(*b).in_.wrapping_add((*b).in_pos)) as usize).wrapping_add(1),
                    );
                    (*b).in_pos = (*b).in_pos.wrapping_add(1);
                    s.lzma2.sequence = s.lzma2.next_sequence;
                }

                // SEQ_PROPERTIES/SEQ_LZMA_PREPARE/SEQ_LZMA_RUN: exact upstream
                // fallthrough chain transcribed as sequential gates — the chain
                // is strictly ordered, and upstream never re-evaluates the loop
                // condition between the fallthrough stages.
                SEQ_PROPERTIES | SEQ_LZMA_PREPARE | SEQ_LZMA_RUN => {
                    if s.lzma2.sequence == SEQ_PROPERTIES {
                        if !lzma_props(s, *(*b).in_.wrapping_add((*b).in_pos)) {
                            return XZ_DATA_ERROR;
                        }
                        (*b).in_pos = (*b).in_pos.wrapping_add(1);

                        s.lzma2.sequence = SEQ_LZMA_PREPARE;
                    }

                    if s.lzma2.sequence == SEQ_LZMA_PREPARE {
                        if s.lzma2.compressed < RC_INIT_BYTES {
                            return XZ_DATA_ERROR;
                        }

                        if !rc_read_init(&mut s.rc, b) {
                            return XZ_OK;
                        }

                        s.lzma2.compressed = s.lzma2.compressed.wrapping_sub(RC_INIT_BYTES);
                        s.lzma2.sequence = SEQ_LZMA_RUN;
                    }

                    // SEQ_LZMA_RUN
                    /*
                     * Set dictionary limit to indicate how much we want
                     * to be decoded at maximum.  Decode new data into the
                     * dictionary.  Flush the new data from dictionary to
                     * b->out.  Check if we finished decoding this chunk.
                     */
                    let out_avail = (*b).out_size.wrapping_sub((*b).out_pos);
                    dict_limit(
                        &mut s.dict,
                        if out_avail < s.lzma2.uncompressed {
                            out_avail
                        } else {
                            s.lzma2.uncompressed
                        },
                    );
                    if !lzma2_lzma(s, b) {
                        return XZ_DATA_ERROR;
                    }

                    let flushed = dict_flush(&mut s.dict, b);
                    s.lzma2.uncompressed = s.lzma2.uncompressed.wrapping_sub(flushed);

                    if s.lzma2.uncompressed == 0 {
                        if s.lzma2.compressed > 0
                            || s.lzma.len > 0
                            || !rc_is_finished(&s.rc)
                        {
                            return XZ_DATA_ERROR;
                        }

                        rc_reset(&mut s.rc);
                        s.lzma2.sequence = SEQ_CONTROL;
                    } else if (*b).out_pos == (*b).out_size
                        || ((*b).in_pos == (*b).in_size && s.temp_size < s.lzma2.compressed)
                    {
                        return XZ_OK;
                    }
                }

                SEQ_COPY => {
                    dict_uncompressed(&mut s.dict, b, &mut s.lzma2.compressed);
                    if s.lzma2.compressed > 0 {
                        return XZ_OK;
                    }

                    s.lzma2.sequence = SEQ_CONTROL;
                }

                _ => {}
            }
        }

        XZ_OK
    }
}

/// Allocate memory for LZMA2 decoder.
#[no_mangle]
pub unsafe extern "C" fn xz_dec_lzma2_create(mode: u32, dict_max: u32) -> *mut XzDecLzma2 {
    unsafe {
        // kmalloc_obj(*s) with sizeof 0x6f68 > KMALLOC_MAX_CACHE_SIZE:
        // __kmalloc_large_noprof(0x6f68, GFP_KERNEL=0xcc0) — object-verified composition.
        let s = __kmalloc_large_noprof(0x6f68, 0xcc0) as *mut XzDecLzma2;
        if s.is_null() {
            return ptr::null_mut();
        }

        (*s).dict.mode = mode;
        (*s).dict.size_max = dict_max;

        if dec_is_prealloc(mode) {
            (*s).dict.buf = vmalloc_noprof(dict_max as usize) as *mut u8;
            if (*s).dict.buf.is_null() {
                kfree(s as *const c_void);
                return ptr::null_mut();
            }
        } else if dec_is_dynalloc(mode) {
            (*s).dict.buf = ptr::null_mut();
            (*s).dict.allocated = 0;
        }

        s
    }
}

/// Decode LZMA2 properties byte and reset the decoder.
#[no_mangle]
pub unsafe extern "C" fn xz_dec_lzma2_reset(s: *mut XzDecLzma2, props: u8) -> u32 {
    unsafe {
        // This limits dictionary size to 3 GiB to keep parsing simpler.
        if props > 39 {
            return XZ_OPTIONS_ERROR;
        }

        (*s).dict.size = 2u32.wrapping_add(u32::from(props) & 1);
        (*s).dict.size = (*s).dict.size.wrapping_shl((u32::from(props) >> 1).wrapping_add(11));

        if dec_is_multi((*s).dict.mode) {
            if (*s).dict.size > (*s).dict.size_max {
                return XZ_MEMLIMIT_ERROR;
            }

            (*s).dict.end = (*s).dict.size as usize;

            if dec_is_dynalloc((*s).dict.mode) {
                if (*s).dict.allocated < (*s).dict.size {
                    (*s).dict.allocated = (*s).dict.size;
                    vfree((*s).dict.buf as *const c_void);
                    (*s).dict.buf = vmalloc_noprof((*s).dict.size as usize) as *mut u8;
                    if (*s).dict.buf.is_null() {
                        (*s).dict.allocated = 0;
                        return XZ_MEM_ERROR;
                    }
                }
            }
        }

        (*s).lzma2.sequence = SEQ_CONTROL;
        (*s).lzma2.need_dict_reset = true;

        (*s).temp_size = 0;

        XZ_OK
    }
}

/// Free the memory allocated for the LZMA2 decoder.
#[no_mangle]
pub unsafe extern "C" fn xz_dec_lzma2_end(s: *mut XzDecLzma2) {
    unsafe {
        if dec_is_multi((*s).dict.mode) {
            vfree((*s).dict.buf as *const c_void);
        }

        kfree(s as *const c_void);
    }
}
