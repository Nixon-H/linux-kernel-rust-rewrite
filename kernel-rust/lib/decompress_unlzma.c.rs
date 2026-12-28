// SPDX-License-Identifier: LGPL-2.1-or-later
//! Object-verified transcription of Linux 7.3.7 `lib/decompress_unlzma.c`.
//!
//! Kernel-side LZMA decompressor.  The C source remains in-tree for the
//! separate preboot textual inclusion; this artifact is only the kernel object.
//! Object-verified compositions: `malloc(0x10000)` is
//! `__kmalloc_large_noprof(..., 0xcc0)`, while both `large_malloc` calls are
//! `vmalloc_noprof` and the corresponding frees are `vfree`/`kfree`.

#![allow(dead_code)]
#![allow(non_snake_case)]

use core::ffi::{c_char, c_int, c_long, c_ulong, c_void};
use core::ptr;

type FillFn = unsafe extern "C" fn(*mut c_void, c_ulong) -> c_long;
type FlushFn = unsafe extern "C" fn(*mut c_void, c_ulong) -> c_long;
type ErrorFn = unsafe extern "C" fn(*mut c_char);

unsafe extern "C" {
    fn __kmalloc_large_noprof(size: usize, flags: u32) -> *mut c_void;
    fn vmalloc_noprof(size: usize) -> *mut c_void;
    fn vfree(ptr: *const c_void);
    fn kfree(ptr: *const c_void);
}

// Error strings in exact pristine `.rodata.str1.1` order/offsets:
// EOF@0, input@0xf, header@0x2f, corrupt@0x3a (total 0x4f bytes).
core::arch::global_asm!(
    ".section \".rodata.str1.1\", \"aMS\", @progbits, 1",
    "UZSTR_UNEXPECTED_EOF:",
    ".asciz \"unexpected EOF\"",
    "UZSTR_INPUT_ALLOC:",
    ".asciz \"Could not allocate input buffer\"",
    "UZSTR_BAD_HEADER:",
    ".asciz \"bad header\"",
    "UZSTR_CORRUPT:",
    ".asciz \"LZMA data is corrupt\"",
    ".previous",
);

unsafe extern "C" {
    static UZSTR_UNEXPECTED_EOF: c_char;
    static UZSTR_INPUT_ALLOC: c_char;
    static UZSTR_BAD_HEADER: c_char;
    static UZSTR_CORRUPT: c_char;
}

const LZMA_IOBUF_SIZE: usize = 0x10000;
const RC_TOP_BITS: u32 = 24;
const RC_MOVE_BITS: u32 = 5;
const RC_MODEL_TOTAL_BITS: u32 = 11;

const LZMA_BASE_SIZE: c_int = 1846;
const LZMA_LIT_SIZE: c_int = 768;
const LZMA_NUM_POS_BITS_MAX: c_int = 4;
const LZMA_LEN_NUM_LOW_BITS: c_int = 3;
const LZMA_LEN_NUM_MID_BITS: c_int = 3;
const LZMA_LEN_NUM_HIGH_BITS: c_int = 8;
const LZMA_LEN_CHOICE: c_int = 0;
const LZMA_LEN_CHOICE_2: c_int = LZMA_LEN_CHOICE + 1;
const LZMA_LEN_LOW: c_int = LZMA_LEN_CHOICE_2 + 1;
const LZMA_LEN_MID: c_int =
    LZMA_LEN_LOW + (1 << (LZMA_NUM_POS_BITS_MAX + LZMA_LEN_NUM_LOW_BITS));
const LZMA_LEN_HIGH: c_int =
    LZMA_LEN_MID + (1 << (LZMA_NUM_POS_BITS_MAX + LZMA_LEN_NUM_MID_BITS));
const LZMA_NUM_LEN_PROBS: c_int = LZMA_LEN_HIGH + (1 << LZMA_LEN_NUM_HIGH_BITS);
const LZMA_NUM_STATES: c_int = 12;
const LZMA_NUM_LIT_STATES: c_int = 7;
const LZMA_START_POS_MODEL_INDEX: c_int = 4;
const LZMA_END_POS_MODEL_INDEX: c_int = 14;
const LZMA_NUM_FULL_DISTANCES: c_int = 1 << (LZMA_END_POS_MODEL_INDEX >> 1);
const LZMA_NUM_POS_SLOT_BITS: c_int = 6;
const LZMA_NUM_LEN_TO_POS_STATES: c_int = 4;
const LZMA_NUM_ALIGN_BITS: c_int = 4;
const LZMA_MATCH_MIN_LEN: c_int = 2;
const LZMA_IS_MATCH: c_int = 0;
const LZMA_IS_REP: c_int = LZMA_IS_MATCH + (LZMA_NUM_STATES << LZMA_NUM_POS_BITS_MAX);
const LZMA_IS_REP_G0: c_int = LZMA_IS_REP + LZMA_NUM_STATES;
const LZMA_IS_REP_G1: c_int = LZMA_IS_REP_G0 + LZMA_NUM_STATES;
const LZMA_IS_REP_G2: c_int = LZMA_IS_REP_G1 + LZMA_NUM_STATES;
const LZMA_IS_REP_0_LONG: c_int = LZMA_IS_REP_G2 + LZMA_NUM_STATES;
const LZMA_POS_SLOT: c_int =
    LZMA_IS_REP_0_LONG + (LZMA_NUM_STATES << LZMA_NUM_POS_BITS_MAX);
const LZMA_SPEC_POS: c_int =
    LZMA_POS_SLOT + (LZMA_NUM_LEN_TO_POS_STATES << LZMA_NUM_POS_SLOT_BITS);
const LZMA_ALIGN: c_int = LZMA_SPEC_POS + LZMA_NUM_FULL_DISTANCES - LZMA_END_POS_MODEL_INDEX;
const LZMA_LEN_CODER: c_int = LZMA_ALIGN + (1 << LZMA_NUM_ALIGN_BITS);
const LZMA_REP_LEN_CODER: c_int = LZMA_LEN_CODER + LZMA_NUM_LEN_PROBS;
const LZMA_LITERAL: c_int = LZMA_REP_LEN_CODER + LZMA_NUM_LEN_PROBS;

#[repr(C)]
struct Rc {
    fill: FillFn,
    ptr: *mut u8,
    buffer: *mut u8,
    buffer_end: *mut u8,
    buffer_size: c_long,
    code: u32,
    range: u32,
    bound: u32,
    error: ErrorFn,
}

#[repr(C, packed)]
struct LzmaHeader {
    pos: u8,
    dict_size: u32,
    dst_size: u64,
}

#[repr(C)]
struct Writer {
    buffer: *mut u8,
    previous_byte: u8,
    buffer_pos: usize,
    bufsize: c_int,
    global_pos: usize,
    flush: Option<FlushFn>,
    header: *mut LzmaHeader,
}

#[repr(C)]
struct CState {
    state: c_int,
    rep0: u32,
    rep1: u32,
    rep2: u32,
    rep3: u32,
}

/// Upstream fallback input callback.
#[link_section = ".init.text"]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn nofill(_buffer: *mut c_void, _len: c_ulong) -> c_long {
    -1
}

#[inline(always)]
unsafe fn errstr(s: &'static c_char) -> *mut c_char {
    s as *const c_char as *mut c_char
}

/// `rc_read` — refill the range coder input window.
#[link_section = ".init.text"]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn rc_read(rc: *mut Rc) {
    unsafe {
        (*rc).buffer_size = ((*rc).fill)((*rc).buffer as *mut c_void, LZMA_IOBUF_SIZE as c_ulong);
        if (*rc).buffer_size <= 0 {
            ((*rc).error)(errstr(&UZSTR_UNEXPECTED_EOF));
        }
        (*rc).ptr = (*rc).buffer;
        (*rc).buffer_end = (*rc).buffer.wrapping_offset((*rc).buffer_size as isize);
    }
}

#[inline(always)]
unsafe fn rc_init(rc: *mut Rc, fill: Option<FillFn>, buffer: *mut u8, buffer_size: c_long) {
    unsafe {
        (*rc).fill = match fill {
            Some(f) => f,
            None => nofill,
        };
        (*rc).buffer = buffer;
        (*rc).buffer_size = buffer_size;
        (*rc).buffer_end = buffer.wrapping_offset(buffer_size as isize);
        (*rc).ptr = buffer;
        (*rc).code = 0;
        (*rc).range = 0xffff_ffff;
    }
}

#[inline(always)]
unsafe fn rc_init_code(rc: *mut Rc) {
    unsafe {
        let mut i: c_int = 0;
        while i < 5 {
            if (*rc).ptr as usize >= (*rc).buffer_end as usize {
                rc_read(rc);
            }
            (*rc).code = ((*rc).code << 8) | u32::from(*(*rc).ptr);
            (*rc).ptr = (*rc).ptr.wrapping_add(1);
            i = i.wrapping_add(1);
        }
    }
}

/// Non-inline range coder normalization step in the upstream object.
#[link_section = ".init.text"]
unsafe fn rc_do_normalize(rc: *mut Rc) {
    unsafe {
        if (*rc).ptr as usize >= (*rc).buffer_end as usize {
            rc_read(rc);
        }
        (*rc).range = (*rc).range << 8;
        (*rc).code = ((*rc).code << 8) | u32::from(*(*rc).ptr);
        (*rc).ptr = (*rc).ptr.wrapping_add(1);
    }
}

#[inline(always)]
unsafe fn rc_normalize(rc: *mut Rc) {
    unsafe {
        if (*rc).range < (1u32 << RC_TOP_BITS) {
            rc_do_normalize(rc);
        }
    }
}

#[inline(always)]
unsafe fn rc_is_bit_0_helper(rc: *mut Rc, p: *mut u16) -> u32 {
    unsafe {
        rc_normalize(rc);
        (*rc).bound = u32::from(*p).wrapping_mul((*rc).range >> RC_MODEL_TOTAL_BITS);
        (*rc).bound
    }
}

/// Whether the next range-coded bit is zero.
#[link_section = ".init.text"]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn rc_is_bit_0(rc: *mut Rc, p: *mut u16) -> c_int {
    unsafe {
        let t = rc_is_bit_0_helper(rc, p);
        ((*rc).code < t) as c_int
    }
}

#[inline(always)]
unsafe fn rc_update_bit_0(rc: *mut Rc, p: *mut u16) {
    unsafe {
        (*rc).range = (*rc).bound;
        let old = *p;
        let inc = ((1u32 << RC_MODEL_TOTAL_BITS).wrapping_sub(u32::from(old))) >> RC_MOVE_BITS;
        *p = old.wrapping_add(inc as u16);
    }
}

/// Range coder one-bit update.
#[link_section = ".init.text"]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn rc_update_bit_1(rc: *mut Rc, p: *mut u16) {
    unsafe {
        (*rc).range = (*rc).range.wrapping_sub((*rc).bound);
        (*rc).code = (*rc).code.wrapping_sub((*rc).bound);
        let old = *p;
        *p = old.wrapping_sub(old >> RC_MOVE_BITS);
    }
}

/// Decode one probability-model bit and update `symbol`.
#[link_section = ".init.text"]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn rc_get_bit(rc: *mut Rc, p: *mut u16, symbol: *mut c_int) -> c_int {
    unsafe {
        if rc_is_bit_0(rc, p) != 0 {
            rc_update_bit_0(rc, p);
            *symbol = (*symbol).wrapping_mul(2);
            0
        } else {
            rc_update_bit_1(rc, p);
            *symbol = (*symbol).wrapping_mul(2).wrapping_add(1);
            1
        }
    }
}

#[inline(always)]
unsafe fn rc_direct_bit(rc: *mut Rc) -> c_int {
    unsafe {
        rc_normalize(rc);
        (*rc).range >>= 1;
        if (*rc).code >= (*rc).range {
            (*rc).code = (*rc).code.wrapping_sub((*rc).range);
            1
        } else {
            0
        }
    }
}

#[inline(always)]
unsafe fn rc_bit_tree_decode(rc: *mut Rc, p: *mut u16, num_levels: c_int, symbol: *mut c_int) {
    unsafe {
        let mut i = num_levels;
        *symbol = 1;
        loop {
            let old = i;
            i = i.wrapping_sub(1);
            if old == 0 {
                break;
            }
            rc_get_bit(rc, p.wrapping_add(*symbol as usize), symbol);
        }
        *symbol = (*symbol).wrapping_sub(1i32.wrapping_shl(num_levels as u32));
    }
}

#[inline(always)]
unsafe fn header_dict_size(header: *const LzmaHeader) -> u32 {
    unsafe { ptr::read_unaligned(ptr::addr_of!((*header).dict_size)) }
}

#[inline(always)]
unsafe fn header_dst_size(header: *const LzmaHeader) -> u64 {
    unsafe { ptr::read_unaligned(ptr::addr_of!((*header).dst_size)) }
}

#[inline(always)]
unsafe fn set_header_dict_size(header: *mut LzmaHeader, v: u32) {
    unsafe { ptr::write_unaligned(ptr::addr_of_mut!((*header).dict_size), v) }
}

#[inline(always)]
unsafe fn set_header_dst_size(header: *mut LzmaHeader, v: u64) {
    unsafe { ptr::write_unaligned(ptr::addr_of_mut!((*header).dst_size), v) }
}

#[inline(always)]
unsafe fn get_pos(wr: *const Writer) -> usize {
    unsafe { (*wr).global_pos.wrapping_add((*wr).buffer_pos) }
}

/// Read a byte backwards through the LZMA dictionary/window abstraction.
#[link_section = ".init.text"]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn peek_old_byte(wr: *const Writer, mut offs: u32) -> u8 {
    unsafe {
        let dict = header_dict_size((*wr).header);
        if (*wr).flush.is_none() {
            while offs > dict {
                offs = offs.wrapping_sub(dict);
            }
            let wide = (*wr).buffer_pos.wrapping_sub(offs as usize);
            let pos = wide as u32 as i32;
            *(*wr).buffer.wrapping_offset(pos as isize)
        } else {
            let mut pos = ((*wr).buffer_pos as u32).wrapping_sub(offs);
            while pos >= dict {
                pos = pos.wrapping_add(dict);
            }
            *(*wr).buffer.wrapping_add(pos as usize)
        }
    }
}

/// Write one output byte and flush a full dictionary window when streaming.
#[link_section = ".init.text"]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn write_byte(wr: *mut Writer, byte: u8) -> c_int {
    unsafe {
        (*wr).previous_byte = byte;
        (*wr).buffer.wrapping_add((*wr).buffer_pos).write(byte);
        (*wr).buffer_pos = (*wr).buffer_pos.wrapping_add(1);
        if let Some(flush) = (*wr).flush {
            let dict = header_dict_size((*wr).header);
            if (*wr).buffer_pos == dict as usize {
                (*wr).buffer_pos = 0;
                (*wr).global_pos = (*wr).global_pos.wrapping_add(dict as usize);
                if flush((*wr).buffer as *mut c_void, c_ulong::from(dict)) != c_long::from(dict) {
                    return -1;
                }
            }
        }
        0
    }
}

#[inline(always)]
unsafe fn copy_byte(wr: *mut Writer, offs: u32) -> c_int {
    unsafe { write_byte(wr, peek_old_byte(wr, offs)) }
}

#[inline(always)]
unsafe fn copy_bytes(wr: *mut Writer, rep0: u32, mut len: c_int) -> c_int {
    unsafe {
        loop {
            if copy_byte(wr, rep0) != 0 {
                return -1;
            }
            len = len.wrapping_sub(1);
            if !(len != 0 && ((*wr).buffer_pos as u64) < header_dst_size((*wr).header)) {
                break;
            }
        }
        len
    }
}

#[inline(always)]
unsafe fn prob_add(p: *mut u16, n: usize) -> *mut u16 {
    p.wrapping_add(n)
}

#[inline(always)]
unsafe fn process_bit0(
    wr: *mut Writer,
    rc: *mut Rc,
    cst: *mut CState,
    p: *mut u16,
    _pos_state: c_int,
    prob: *mut u16,
    lc: c_int,
    literal_pos_mask: u32,
) -> c_int {
    unsafe {
        let mut mi: c_int = 1;
        rc_update_bit_0(rc, prob);

        let pos_part = (get_pos(wr) as u64) & u64::from(literal_pos_mask);
        let prev_part = u32::from((*wr).previous_byte).wrapping_shr((8i32.wrapping_sub(lc)) as u32);
        let lit_index = pos_part
            .wrapping_shl(lc as u32)
            .wrapping_add(u64::from(prev_part));
        let prob = prob_add(
            prob_add(p, LZMA_LITERAL as usize),
            (LZMA_LIT_SIZE as usize).wrapping_mul(lit_index as usize),
        );

        if (*cst).state >= LZMA_NUM_LIT_STATES {
            let mut match_byte = i32::from(peek_old_byte(wr, (*cst).rep0));
            loop {
                match_byte = match_byte.wrapping_shl(1);
                let bit = match_byte & 0x100;
                let prob_lit = prob_add(
                    prob,
                    (0x100i32.wrapping_add(bit).wrapping_add(mi)) as usize,
                );
                if rc_get_bit(rc, prob_lit, &mut mi) != 0 {
                    if bit == 0 {
                        break;
                    }
                } else if bit != 0 {
                    break;
                }
                if mi >= 0x100 {
                    break;
                }
            }
        }
        while mi < 0x100 {
            let prob_lit = prob_add(prob, mi as usize);
            rc_get_bit(rc, prob_lit, &mut mi);
        }
        if (*cst).state < 4 {
            (*cst).state = 0;
        } else if (*cst).state < 10 {
            (*cst).state = (*cst).state.wrapping_sub(3);
        } else {
            (*cst).state = (*cst).state.wrapping_sub(6);
        }

        write_byte(wr, mi as u8)
    }
}

#[inline(always)]
unsafe fn process_bit1(
    wr: *mut Writer,
    rc: *mut Rc,
    cst: *mut CState,
    p: *mut u16,
    pos_state: c_int,
    prob: *mut u16,
) -> c_int {
    unsafe {
        let offset: c_int;
        let mut prob_len: *mut u16;
        let mut num_bits: c_int;
        let mut len: c_int = 0;
        let mut prob = prob;

        rc_update_bit_1(rc, prob);
        prob = prob_add(p, LZMA_IS_REP.wrapping_add((*cst).state) as usize);
        if rc_is_bit_0(rc, prob) != 0 {
            rc_update_bit_0(rc, prob);
            (*cst).rep3 = (*cst).rep2;
            (*cst).rep2 = (*cst).rep1;
            (*cst).rep1 = (*cst).rep0;
            (*cst).state = if (*cst).state < LZMA_NUM_LIT_STATES { 0 } else { 3 };
            prob = prob_add(p, LZMA_LEN_CODER as usize);
        } else {
            rc_update_bit_1(rc, prob);
            prob = prob_add(p, LZMA_IS_REP_G0.wrapping_add((*cst).state) as usize);
            if rc_is_bit_0(rc, prob) != 0 {
                rc_update_bit_0(rc, prob);
                prob = prob_add(
                    p,
                    LZMA_IS_REP_0_LONG
                        .wrapping_add((*cst).state << LZMA_NUM_POS_BITS_MAX)
                        .wrapping_add(pos_state) as usize,
                );
                if rc_is_bit_0(rc, prob) != 0 {
                    rc_update_bit_0(rc, prob);
                    (*cst).state = if (*cst).state < LZMA_NUM_LIT_STATES { 9 } else { 11 };
                    return copy_byte(wr, (*cst).rep0);
                }
                rc_update_bit_1(rc, prob);
            } else {
                let distance: u32;
                rc_update_bit_1(rc, prob);
                prob = prob_add(p, LZMA_IS_REP_G1.wrapping_add((*cst).state) as usize);
                if rc_is_bit_0(rc, prob) != 0 {
                    rc_update_bit_0(rc, prob);
                    distance = (*cst).rep1;
                } else {
                    rc_update_bit_1(rc, prob);
                    prob = prob_add(p, LZMA_IS_REP_G2.wrapping_add((*cst).state) as usize);
                    if rc_is_bit_0(rc, prob) != 0 {
                        rc_update_bit_0(rc, prob);
                        distance = (*cst).rep2;
                    } else {
                        rc_update_bit_1(rc, prob);
                        distance = (*cst).rep3;
                        (*cst).rep3 = (*cst).rep2;
                    }
                    (*cst).rep2 = (*cst).rep1;
                }
                (*cst).rep1 = (*cst).rep0;
                (*cst).rep0 = distance;
            }
            (*cst).state = if (*cst).state < LZMA_NUM_LIT_STATES { 8 } else { 11 };
            prob = prob_add(p, LZMA_REP_LEN_CODER as usize);
        }

        prob_len = prob_add(prob, LZMA_LEN_CHOICE as usize);
        if rc_is_bit_0(rc, prob_len) != 0 {
            rc_update_bit_0(rc, prob_len);
            prob_len = prob_add(
                prob,
                LZMA_LEN_LOW.wrapping_add(pos_state << LZMA_LEN_NUM_LOW_BITS) as usize,
            );
            offset = 0;
            num_bits = LZMA_LEN_NUM_LOW_BITS;
        } else {
            rc_update_bit_1(rc, prob_len);
            prob_len = prob_add(prob, LZMA_LEN_CHOICE_2 as usize);
            if rc_is_bit_0(rc, prob_len) != 0 {
                rc_update_bit_0(rc, prob_len);
                prob_len = prob_add(
                    prob,
                    LZMA_LEN_MID.wrapping_add(pos_state << LZMA_LEN_NUM_MID_BITS) as usize,
                );
                offset = 1 << LZMA_LEN_NUM_LOW_BITS;
                num_bits = LZMA_LEN_NUM_MID_BITS;
            } else {
                rc_update_bit_1(rc, prob_len);
                prob_len = prob_add(prob, LZMA_LEN_HIGH as usize);
                offset = (1 << LZMA_LEN_NUM_LOW_BITS) + (1 << LZMA_LEN_NUM_MID_BITS);
                num_bits = LZMA_LEN_NUM_HIGH_BITS;
            }
        }

        rc_bit_tree_decode(rc, prob_len, num_bits, &mut len);
        len = len.wrapping_add(offset);

        if (*cst).state < 4 {
            let mut pos_slot: c_int = 0;

            (*cst).state = (*cst).state.wrapping_add(LZMA_NUM_LIT_STATES);
            let len_state = if len < LZMA_NUM_LEN_TO_POS_STATES {
                len
            } else {
                LZMA_NUM_LEN_TO_POS_STATES - 1
            };
            prob = prob_add(
                p,
                LZMA_POS_SLOT.wrapping_add(len_state << LZMA_NUM_POS_SLOT_BITS) as usize,
            );
            rc_bit_tree_decode(rc, prob, LZMA_NUM_POS_SLOT_BITS, &mut pos_slot);
            if pos_slot >= LZMA_START_POS_MODEL_INDEX {
                let mut i: c_int;
                let mut mi: c_int;
                num_bits = (pos_slot >> 1).wrapping_sub(1);
                (*cst).rep0 = (2 | (pos_slot & 1)) as u32;
                if pos_slot < LZMA_END_POS_MODEL_INDEX {
                    (*cst).rep0 = (*cst).rep0.wrapping_shl(num_bits as u32);
                    let idx = (LZMA_SPEC_POS as u32)
                        .wrapping_add((*cst).rep0)
                        .wrapping_sub(pos_slot as u32)
                        .wrapping_sub(1);
                    prob = prob_add(p, idx as usize);
                } else {
                    num_bits = num_bits.wrapping_sub(LZMA_NUM_ALIGN_BITS);
                    loop {
                        let old = num_bits;
                        num_bits = num_bits.wrapping_sub(1);
                        if old == 0 {
                            break;
                        }
                        (*cst).rep0 = ((*cst).rep0 << 1) | (rc_direct_bit(rc) as u32);
                    }
                    prob = prob_add(p, LZMA_ALIGN as usize);
                    (*cst).rep0 = (*cst).rep0.wrapping_shl(LZMA_NUM_ALIGN_BITS as u32);
                    num_bits = LZMA_NUM_ALIGN_BITS;
                }
                i = 1;
                mi = 1;
                loop {
                    let old = num_bits;
                    num_bits = num_bits.wrapping_sub(1);
                    if old == 0 {
                        break;
                    }
                    if rc_get_bit(rc, prob_add(prob, mi as usize), &mut mi) != 0 {
                        (*cst).rep0 |= i as u32;
                    }
                    i = i.wrapping_shl(1);
                }
            } else {
                (*cst).rep0 = pos_slot as u32;
            }
            (*cst).rep0 = (*cst).rep0.wrapping_add(1);
            if (*cst).rep0 == 0 {
                return 0;
            }
            if (*cst).rep0 > header_dict_size((*wr).header)
                || u64::from((*cst).rep0) > get_pos(wr) as u64
            {
                return -1;
            }
        }

        len = len.wrapping_add(LZMA_MATCH_MIN_LEN);
        copy_bytes(wr, (*cst).rep0, len)
    }
}

/// Kernel LZMA decompressor entry point.
///
/// # Safety
///
/// Caller upholds the upstream decompressor contract for input/output buffers
/// and callbacks.  The control flow, wrapping arithmetic, allocation chain, and
/// error paths are the exact non-`PREBOOT` transcription of the C object.
#[no_mangle]
#[link_section = ".init.text"]
pub unsafe extern "C" fn unlzma(
    buf: *mut u8,
    in_len: c_long,
    fill: Option<FillFn>,
    flush: Option<FlushFn>,
    output: *mut u8,
    posp: *mut c_long,
    error: ErrorFn,
) -> c_int {
    unsafe {
        let mut header = LzmaHeader {
            pos: 0,
            dict_size: 0,
            dst_size: 0,
        };
        let mut rc = Rc {
            fill: nofill,
            ptr: ptr::null_mut(),
            buffer: ptr::null_mut(),
            buffer_end: ptr::null_mut(),
            buffer_size: 0,
            code: 0,
            range: 0,
            bound: 0,
            error,
        };
        let mut wr = Writer {
            buffer: ptr::null_mut(),
            previous_byte: 0,
            buffer_pos: 0,
            bufsize: 0,
            global_pos: 0,
            flush,
            header: &mut header,
        };
        let mut cst = CState {
            state: 0,
            rep0: 1,
            rep1: 1,
            rep2: 1,
            rep3: 1,
        };
        let mut ret: c_int = -1;

        let inbuf = if !buf.is_null() {
            buf
        } else {
            __kmalloc_large_noprof(LZMA_IOBUF_SIZE, 0xcc0) as *mut u8
        };
        if inbuf.is_null() {
            error(errstr(&UZSTR_INPUT_ALLOC));
            return ret;
        }

        rc.error = error;
        rc_init(&mut rc, fill, inbuf, in_len);

        'header_done: {
            let mut i: usize = 0;
            while i < core::mem::size_of::<LzmaHeader>() {
                if rc.ptr as usize >= rc.buffer_end as usize {
                    rc_read(&mut rc);
                }
                let b = *rc.ptr;
                rc.ptr = rc.ptr.wrapping_add(1);
                (&mut header as *mut LzmaHeader as *mut u8)
                    .wrapping_add(i)
                    .write(b);
                i = i.wrapping_add(1);
            }

            if header.pos >= 9 * 5 * 5 {
                error(errstr(&UZSTR_BAD_HEADER));
                break 'header_done;
            }

            let mut mi: c_int = 0;
            let mut lc = c_int::from(header.pos);
            while lc >= 9 {
                mi = mi.wrapping_add(1);
                lc = lc.wrapping_sub(9);
            }
            let mut pb: c_int = 0;
            let mut lp = mi;
            while lp >= 5 {
                pb = pb.wrapping_add(1);
                lp = lp.wrapping_sub(5);
            }
            let pos_state_mask = (1u32.wrapping_shl(pb as u32)).wrapping_sub(1);
            let literal_pos_mask = (1u32.wrapping_shl(lp as u32)).wrapping_sub(1);

            let dict_le = u32::from_le(header_dict_size(&header));
            set_header_dict_size(&mut header, dict_le);
            let dst_le = u64::from_le(header_dst_size(&header));
            set_header_dst_size(&mut header, dst_le);
            if header_dict_size(&header) == 0 {
                set_header_dict_size(&mut header, 1);
            }

            if !output.is_null() {
                wr.buffer = output;
            } else {
                let dict64 = u64::from(header_dict_size(&header));
                let dst64 = header_dst_size(&header);
                let minsz = if dict64 < dst64 { dict64 } else { dst64 };
                wr.bufsize = minsz as u32 as c_int;
                wr.buffer = vmalloc_noprof((wr.bufsize as isize) as usize) as *mut u8;
            }
            if wr.buffer.is_null() {
                break 'header_done;
            }

            let probs_to_alloc = LZMA_BASE_SIZE
                .wrapping_add(LZMA_LIT_SIZE.wrapping_shl((lc.wrapping_add(lp)) as u32));
            let p = vmalloc_noprof(((probs_to_alloc as i64) as u64).wrapping_mul(2) as usize)
                as *mut u16;
            if !p.is_null() {
                'decode_block: {
                    let num_probs = LZMA_LITERAL
                        .wrapping_add(LZMA_LIT_SIZE.wrapping_shl((lc.wrapping_add(lp)) as u32));
                    let mut i: c_int = 0;
                    while i < num_probs {
                        *p.wrapping_add(i as usize) = (1u32 << RC_MODEL_TOTAL_BITS) as u16 >> 1;
                        i = i.wrapping_add(1);
                    }

                    rc_init_code(&mut rc);

                    while (get_pos(&wr) as u64) < header_dst_size(&header) {
                        let pos_state = ((get_pos(&wr) as u64) & u64::from(pos_state_mask)) as c_int;
                        let prob = prob_add(
                            p,
                            LZMA_IS_MATCH
                                .wrapping_add(cst.state << LZMA_NUM_POS_BITS_MAX)
                                .wrapping_add(pos_state) as usize,
                        );
                        if rc_is_bit_0(&mut rc, prob) != 0 {
                            if process_bit0(
                                &mut wr,
                                &mut rc,
                                &mut cst,
                                p,
                                pos_state,
                                prob,
                                lc,
                                literal_pos_mask,
                            ) != 0
                            {
                                error(errstr(&UZSTR_CORRUPT));
                                break 'decode_block;
                            }
                        } else {
                            if process_bit1(&mut wr, &mut rc, &mut cst, p, pos_state, prob) != 0 {
                                error(errstr(&UZSTR_CORRUPT));
                                break 'decode_block;
                            }
                            if cst.rep0 == 0 {
                                break;
                            }
                        }
                        if rc.buffer_size <= 0 {
                            break 'decode_block;
                        }
                    }

                    if !posp.is_null() {
                        *posp = (rc.ptr as usize).wrapping_sub(rc.buffer as usize) as c_long;
                    }
                    let final_ok = match wr.flush {
                        None => true,
                        Some(f) => {
                            f(wr.buffer as *mut c_void, wr.buffer_pos as c_ulong)
                                == (wr.buffer_pos as c_long)
                        }
                    };
                    if final_ok {
                        ret = 0;
                    }
                }
                vfree(p as *const c_void);
            }

            if output.is_null() {
                vfree(wr.buffer as *const c_void);
            }
        }

        if buf.is_null() {
            kfree(inbuf as *const c_void);
        }
        ret
    }
}
