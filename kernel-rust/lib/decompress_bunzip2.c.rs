// SPDX-License-Identifier: LGPL-2.1-or-later
//! Object-verified transcription of Linux 7.3.7 `lib/decompress_bunzip2.c`.
//!
//! Kernel-side bzip2 decompressor.  The C source remains in-tree for the
//! separate preboot textual inclusion; this artifact is only the kernel object.
//! Object-verified compositions: both 4096-byte `malloc` calls use
//! `kmalloc_caches[0][12]` + `__kmalloc_cache_noprof(..., 0xcc0, 0x1000)`,
//! `malloc(sizeof(struct bunzip_data))` (0xa698) uses
//! `__kmalloc_large_noprof(..., 0xcc0)`, and `large_malloc` is `vmalloc_noprof`.

#![allow(dead_code)]
#![allow(non_snake_case)]

use core::ffi::{c_char, c_int, c_long, c_ulong, c_void};
use core::mem::MaybeUninit;
use core::ptr;

type FillFn = unsafe extern "C" fn(*mut c_void, c_ulong) -> c_long;
type FlushFn = unsafe extern "C" fn(*mut c_void, c_ulong) -> c_long;
type ErrorFn = unsafe extern "C" fn(*mut c_char);

unsafe extern "C" {
    fn __kmalloc_cache_noprof(cache: *const c_void, flags: u32, size: usize) -> *mut c_void;
    fn __kmalloc_large_noprof(size: usize, flags: u32) -> *mut c_void;
    fn vmalloc_noprof(size: usize) -> *mut c_void;
    fn vfree(ptr: *const c_void);
    fn kfree(ptr: *const c_void);
    static kmalloc_caches: c_void;
}

// Error strings in exact pristine `.rodata.str1.1` order/offsets:
// output@0, input@0x21, integrity@0x41, unexpected EOF@0x6a (total 0x8c).
core::arch::global_asm!(
    ".section \".rodata.str1.1\", \"aMS\", @progbits, 1",
    "BZSTR_OUTPUT_ALLOC:",
    ".asciz \"Could not allocate output buffer\"",
    "BZSTR_INPUT_ALLOC:",
    ".asciz \"Could not allocate input buffer\"",
    "BZSTR_INTEGRITY:",
    ".asciz \"Data integrity error when decompressing.\"",
    "BZSTR_UNEXPECTED_END:",
    ".asciz \"Compressed file ends unexpectedly\"",
    ".previous",
);

unsafe extern "C" {
    static BZSTR_OUTPUT_ALLOC: c_char;
    static BZSTR_INPUT_ALLOC: c_char;
    static BZSTR_INTEGRITY: c_char;
    static BZSTR_UNEXPECTED_END: c_char;
}

const MAX_GROUPS: usize = 6;
const GROUP_SIZE: c_int = 50;
const MAX_HUFCODE_BITS: c_int = 20;
const MAX_SYMBOLS: c_int = 258;
const SYMBOL_RUNA: c_int = 0;
const SYMBOL_RUNB: c_int = 1;

const RETVAL_OK: c_int = 0;
const RETVAL_LAST_BLOCK: c_int = -1;
const RETVAL_NOT_BZIP_DATA: c_int = -2;
const RETVAL_UNEXPECTED_INPUT_EOF: c_int = -3;
const RETVAL_UNEXPECTED_OUTPUT_EOF: c_int = -4;
const RETVAL_DATA_ERROR: c_int = -5;
const RETVAL_OUT_OF_MEMORY: c_int = -6;
const RETVAL_OBSOLETE_INPUT: c_int = -7;

const BZIP2_IOBUF_SIZE: usize = 4096;
const INT_MAX: c_int = 0x7fff_ffff;
const CRC32_POLY_BE: u32 = 0x04c1_1db7;

#[repr(C)]
struct GroupData {
    limit: [c_int; (MAX_HUFCODE_BITS + 1) as usize],
    base: [c_int; MAX_HUFCODE_BITS as usize],
    permute: [c_int; MAX_SYMBOLS as usize],
    minLen: c_int,
    maxLen: c_int,
}

#[repr(C)]
struct BunzipData {
    writeCopies: c_int,
    writePos: c_int,
    writeRunCountdown: c_int,
    writeCount: c_int,
    writeCurrent: c_int,
    fill: FillFn,
    inbufCount: c_long,
    inbufPos: c_long,
    inbuf: *mut u8,
    inbufBitCount: u32,
    inbufBits: u32,
    crc32Table: [u32; 256],
    headerCRC: u32,
    totalCRC: u32,
    writeCRC: u32,
    dbuf: *mut u32,
    dbufSize: u32,
    selectors: [u8; 32768],
    groups: [GroupData; MAX_GROUPS],
    io_error: c_int,
    byteCount: [c_int; 256],
    symToByte: [u8; 256],
    mtfSymbol: [u8; 256],
}

#[inline(always)]
unsafe fn errstr(s: &'static c_char) -> *mut c_char {
    s as *const c_char as *mut c_char
}

#[inline(always)]
unsafe fn u8_at(p: *const u8, i: c_int) -> u8 {
    unsafe { *p.wrapping_offset(i as isize) }
}

#[inline(always)]
unsafe fn set_u8_at(p: *mut u8, i: c_int, v: u8) {
    unsafe { p.wrapping_offset(i as isize).write(v) }
}

#[inline(always)]
unsafe fn i32_at(p: *const c_int, i: c_int) -> c_int {
    unsafe { *p.wrapping_offset(i as isize) }
}

#[inline(always)]
unsafe fn set_i32_at(p: *mut c_int, i: c_int, v: c_int) {
    unsafe { p.wrapping_offset(i as isize).write(v) }
}

#[inline(always)]
unsafe fn u32_at(p: *const u32, i: c_int) -> u32 {
    unsafe { *p.wrapping_offset(i as isize) }
}

#[inline(always)]
unsafe fn set_u32_at(p: *mut u32, i: c_int, v: u32) {
    unsafe { p.wrapping_offset(i as isize).write(v) }
}

#[inline(always)]
unsafe fn or_u32_at(p: *mut u32, i: c_int, v: u32) {
    unsafe {
        let q = p.wrapping_offset(i as isize);
        q.write(q.read() | v);
    }
}

// kmalloc(4096), compile-time size class 12.  The source-level byte offset is
// 0x60 (12 pointers); in the object this is the pristine PC32 addend +0x5c.
#[inline(always)]
unsafe fn dmalloc4k() -> *mut u8 {
    unsafe {
        let base = &raw const kmalloc_caches as *const u8;
        let cache = ptr::read_unaligned(base.add(0x60) as *const *const c_void);
        __kmalloc_cache_noprof(cache, 0xcc0, BZIP2_IOBUF_SIZE) as *mut u8
    }
}

/// Upstream fallback input callback.
#[link_section = ".init.text"]
#[inline(never)]
#[no_mangle]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn nofill(_buf: *mut c_void, _len: c_ulong) -> c_long {
    -1
}

/// Return the next big-endian input bits, exactly as upstream `get_bits`.
#[link_section = ".init.text"]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn get_bits(bd: *mut BunzipData, mut bits_wanted: u8) -> u32 {
    unsafe {
        let mut bits: u32 = 0;

        while (*bd).inbufBitCount < u32::from(bits_wanted) {
            if (*bd).inbufPos == (*bd).inbufCount {
                if (*bd).io_error != 0 {
                    return 0;
                }
                (*bd).inbufCount = ((*bd).fill)(
                    (*bd).inbuf as *mut c_void,
                    BZIP2_IOBUF_SIZE as c_ulong,
                );
                if (*bd).inbufCount <= 0 {
                    (*bd).io_error = RETVAL_UNEXPECTED_INPUT_EOF;
                    return 0;
                }
                (*bd).inbufPos = 0;
            }
            if (*bd).inbufBitCount >= 24 {
                let mask = (1u64.wrapping_shl((*bd).inbufBitCount)).wrapping_sub(1);
                bits = (*bd).inbufBits & (mask as u32);
                bits_wanted = bits_wanted.wrapping_sub((*bd).inbufBitCount as u8);
                bits = bits.wrapping_shl(u32::from(bits_wanted));
                (*bd).inbufBitCount = 0;
            }
            let pos = (*bd).inbufPos;
            let b = u32::from(*(*bd).inbuf.wrapping_offset(pos as isize));
            (*bd).inbufPos = pos.wrapping_add(1);
            (*bd).inbufBits = ((*bd).inbufBits << 8) | b;
            (*bd).inbufBitCount = (*bd).inbufBitCount.wrapping_add(8);
        }
        (*bd).inbufBitCount = (*bd)
            .inbufBitCount
            .wrapping_sub(u32::from(bits_wanted));
        let mask = (1u64.wrapping_shl(u32::from(bits_wanted))).wrapping_sub(1);
        bits | (((*bd).inbufBits.wrapping_shr((*bd).inbufBitCount)) & (mask as u32))
    }
}

#[inline(always)]
unsafe fn group_limit(group: *mut GroupData, logical_index: c_int) -> *mut c_int {
    unsafe {
        (ptr::addr_of_mut!((*group).limit) as *mut c_int)
            .wrapping_offset((logical_index as isize).wrapping_sub(1))
    }
}

#[inline(always)]
unsafe fn group_base(group: *mut GroupData, logical_index: c_int) -> *mut c_int {
    unsafe {
        (ptr::addr_of_mut!((*group).base) as *mut c_int)
            .wrapping_offset((logical_index as isize).wrapping_sub(1))
    }
}

#[inline(always)]
unsafe fn group_permute(group: *mut GroupData) -> *mut c_int {
    unsafe { ptr::addr_of_mut!((*group).permute) as *mut c_int }
}

/// Huffman-decode one block into the intermediate BWT buffer.
#[link_section = ".init.text"]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn get_next_block(bd: *mut BunzipData) -> c_int {
    unsafe {
        let mut hufGroup: *mut GroupData = ptr::null_mut();
        let dbuf = (*bd).dbuf;
        let dbufSize = (*bd).dbufSize as c_int;
        let selectors = ptr::addr_of_mut!((*bd).selectors) as *mut u8;
        let byteCount = ptr::addr_of_mut!((*bd).byteCount) as *mut c_int;
        let symToByte = ptr::addr_of_mut!((*bd).symToByte) as *mut u8;
        let mtfSymbol = ptr::addr_of_mut!((*bd).mtfSymbol) as *mut u8;
        let groups = ptr::addr_of_mut!((*bd).groups) as *mut GroupData;
        let origPtr: u32;
        let mut symTotal: c_int;
        let groupCount: c_int;
        let nSelectors: c_int;
        let mut symCount: c_int;
        let mut selector: c_int;
        let mut runPos: c_int;
        let mut dbufCount: c_int;
        let mut t: c_int;
        let mut i: c_int;
        let mut j: c_int;
        let mut k: c_int;
        let mut uc: u8;

        i = get_bits(bd, 24) as c_int;
        j = get_bits(bd, 24) as c_int;
        (*bd).headerCRC = get_bits(bd, 32);
        if i == 0x17_7245 && j == 0x38_5090 {
            return RETVAL_LAST_BLOCK;
        }
        if i != 0x31_4159 || j != 0x26_5359 {
            return RETVAL_NOT_BZIP_DATA;
        }
        if get_bits(bd, 1) != 0 {
            return RETVAL_OBSOLETE_INPUT;
        }
        origPtr = get_bits(bd, 24);
        if origPtr >= dbufSize as u32 {
            return RETVAL_DATA_ERROR;
        }

        t = get_bits(bd, 16) as c_int;
        symTotal = 0;
        i = 0;
        while i < 16 {
            if (t & (1 << (15 - i))) != 0 {
                k = get_bits(bd, 16) as c_int;
                j = 0;
                while j < 16 {
                    if (k & (1 << (15 - j))) != 0 {
                        set_u8_at(symToByte, symTotal, (16i32.wrapping_mul(i).wrapping_add(j)) as u8);
                        symTotal = symTotal.wrapping_add(1);
                    }
                    j = j.wrapping_add(1);
                }
            }
            i = i.wrapping_add(1);
        }

        groupCount = get_bits(bd, 3) as c_int;
        if groupCount < 2 || groupCount > MAX_GROUPS as c_int {
            return RETVAL_DATA_ERROR;
        }
        nSelectors = get_bits(bd, 15) as c_int;
        if nSelectors == 0 {
            return RETVAL_DATA_ERROR;
        }
        i = 0;
        while i < groupCount {
            set_u8_at(mtfSymbol, i, i as u8);
            i = i.wrapping_add(1);
        }
        i = 0;
        while i < nSelectors {
            j = 0;
            loop {
                if get_bits(bd, 1) == 0 {
                    break;
                }
                if j >= groupCount {
                    return RETVAL_DATA_ERROR;
                }
                j = j.wrapping_add(1);
            }
            uc = u8_at(mtfSymbol, j);
            while j != 0 {
                set_u8_at(mtfSymbol, j, u8_at(mtfSymbol, j.wrapping_sub(1)));
                j = j.wrapping_sub(1);
            }
            set_u8_at(mtfSymbol, 0, uc);
            set_u8_at(selectors, i, uc);
            i = i.wrapping_add(1);
        }

        symCount = symTotal.wrapping_add(2);
        j = 0;
        while j < groupCount {
            let mut length_storage = MaybeUninit::<[u8; MAX_SYMBOLS as usize]>::uninit();
            let mut temp_storage = MaybeUninit::<[u16; (MAX_HUFCODE_BITS + 1) as usize]>::uninit();
            let length = length_storage.as_mut_ptr() as *mut u8;
            let temp = temp_storage.as_mut_ptr() as *mut u16;
            let mut minLen: c_int;
            let mut maxLen: c_int;
            let mut pp: c_int;

            t = (get_bits(bd, 5) as c_int).wrapping_sub(1);
            i = 0;
            while i < symCount {
                loop {
                    if (t as u32) > (MAX_HUFCODE_BITS - 1) as u32 {
                        return RETVAL_DATA_ERROR;
                    }
                    k = get_bits(bd, 2) as c_int;
                    if k < 2 {
                        (*bd).inbufBitCount = (*bd).inbufBitCount.wrapping_add(1);
                        break;
                    }
                    t = t.wrapping_add((k.wrapping_add(1) & 2).wrapping_sub(1));
                }
                set_u8_at(length, i, t.wrapping_add(1) as u8);
                i = i.wrapping_add(1);
            }

            minLen = c_int::from(u8_at(length, 0));
            maxLen = minLen;
            i = 1;
            while i < symCount {
                let l = c_int::from(u8_at(length, i));
                if l > maxLen {
                    maxLen = l;
                } else if l < minLen {
                    minLen = l;
                }
                i = i.wrapping_add(1);
            }

            hufGroup = groups.wrapping_add(j as usize);
            (*hufGroup).minLen = minLen;
            (*hufGroup).maxLen = maxLen;

            pp = 0;
            i = minLen;
            while i <= maxLen {
                temp.wrapping_offset(i as isize).write(0);
                group_limit(hufGroup, i).write(0);
                t = 0;
                while t < symCount {
                    if c_int::from(u8_at(length, t)) == i {
                        set_i32_at(group_permute(hufGroup), pp, t);
                        pp = pp.wrapping_add(1);
                    }
                    t = t.wrapping_add(1);
                }
                i = i.wrapping_add(1);
            }

            i = 0;
            while i < symCount {
                let li = c_int::from(u8_at(length, i));
                let q = temp.wrapping_offset(li as isize);
                q.write(q.read().wrapping_add(1));
                i = i.wrapping_add(1);
            }

            pp = 0;
            t = 0;
            i = minLen;
            while i < maxLen {
                pp = pp.wrapping_add(c_int::from(
                    temp.wrapping_offset(i as isize).read(),
                ));
                group_limit(hufGroup, i).write(
                    pp.wrapping_shl((maxLen.wrapping_sub(i)) as u32)
                        .wrapping_sub(1),
                );
                pp = pp.wrapping_shl(1);
                t = t.wrapping_add(c_int::from(
                    temp.wrapping_offset(i as isize).read(),
                ));
                group_base(hufGroup, i.wrapping_add(1)).write(pp.wrapping_sub(t));
                i = i.wrapping_add(1);
            }
            group_limit(hufGroup, maxLen.wrapping_add(1)).write(INT_MAX);
            group_limit(hufGroup, maxLen).write(
                pp.wrapping_add(c_int::from(
                    temp.wrapping_offset(maxLen as isize).read(),
                ))
                .wrapping_sub(1),
            );
            group_base(hufGroup, minLen).write(0);
            j = j.wrapping_add(1);
        }

        i = 0;
        while i < 256 {
            set_i32_at(byteCount, i, 0);
            set_u8_at(mtfSymbol, i, i as u8);
            i = i.wrapping_add(1);
        }

        runPos = 0;
        dbufCount = 0;
        symCount = 0;
        selector = 0;
        loop {
            if symCount == 0 {
                symCount = GROUP_SIZE - 1;
                if selector >= nSelectors {
                    return RETVAL_DATA_ERROR;
                }
                hufGroup = groups.wrapping_add(c_int::from(u8_at(selectors, selector)) as usize);
                selector = selector.wrapping_add(1);
            } else {
                symCount = symCount.wrapping_sub(1);
            }

            let maxLen = (*hufGroup).maxLen;
            let minLen = (*hufGroup).minLen;
            let mut used_fallback = false;
            while (*bd).inbufBitCount < maxLen as u32 {
                if (*bd).inbufPos == (*bd).inbufCount {
                    j = get_bits(bd, maxLen as u8) as c_int;
                    used_fallback = true;
                    break;
                }
                let pos = (*bd).inbufPos;
                let b = u32::from(*(*bd).inbuf.wrapping_offset(pos as isize));
                (*bd).inbufPos = pos.wrapping_add(1);
                (*bd).inbufBits = ((*bd).inbufBits << 8) | b;
                (*bd).inbufBitCount = (*bd).inbufBitCount.wrapping_add(8);
            }
            if !used_fallback {
                (*bd).inbufBitCount = (*bd).inbufBitCount.wrapping_sub(maxLen as u32);
                j = (((*bd).inbufBits.wrapping_shr((*bd).inbufBitCount))
                    & ((1i32.wrapping_shl(maxLen as u32)).wrapping_sub(1) as u32))
                    as c_int;
            }

            i = minLen;
            while j > group_limit(hufGroup, i).read() {
                i = i.wrapping_add(1);
            }
            (*bd).inbufBitCount = (*bd)
                .inbufBitCount
                .wrapping_add((maxLen.wrapping_sub(i)) as u32);
            if i > maxLen {
                return RETVAL_DATA_ERROR;
            }
            j = j
                .wrapping_shr(maxLen.wrapping_sub(i) as u32)
                .wrapping_sub(group_base(hufGroup, i).read());
            if (j as u32) >= MAX_SYMBOLS as u32 {
                return RETVAL_DATA_ERROR;
            }
            let nextSym = i32_at(group_permute(hufGroup), j);

            if (nextSym as u32) <= SYMBOL_RUNB as u32 {
                if runPos == 0 {
                    runPos = 1;
                    t = 0;
                }
                t = t.wrapping_add(runPos.wrapping_shl(nextSym as u32));
                if t >= dbufSize {
                    return RETVAL_DATA_ERROR;
                }
                runPos = runPos.wrapping_shl(1);
                continue;
            }

            if runPos != 0 {
                runPos = 0;
                if dbufCount.wrapping_add(t) > dbufSize {
                    return RETVAL_DATA_ERROR;
                }
                uc = u8_at(symToByte, c_int::from(u8_at(mtfSymbol, 0)));
                let bc = byteCount.wrapping_offset(uc as isize);
                bc.write(bc.read().wrapping_add(t));
                loop {
                    let old = t;
                    t = t.wrapping_sub(1);
                    if old == 0 {
                        break;
                    }
                    set_u32_at(dbuf, dbufCount, u32::from(uc));
                    dbufCount = dbufCount.wrapping_add(1);
                }
            }

            if nextSym > symTotal {
                break;
            }
            if dbufCount >= dbufSize {
                return RETVAL_DATA_ERROR;
            }
            i = nextSym.wrapping_sub(1);
            uc = u8_at(mtfSymbol, i);
            loop {
                set_u8_at(mtfSymbol, i, u8_at(mtfSymbol, i.wrapping_sub(1)));
                i = i.wrapping_sub(1);
                if i == 0 {
                    break;
                }
            }
            set_u8_at(mtfSymbol, 0, uc);
            uc = u8_at(symToByte, c_int::from(uc));
            let bc = byteCount.wrapping_offset(uc as isize);
            bc.write(bc.read().wrapping_add(1));
            set_u32_at(dbuf, dbufCount, u32::from(uc));
            dbufCount = dbufCount.wrapping_add(1);
        }

        j = 0;
        i = 0;
        while i < 256 {
            k = j.wrapping_add(i32_at(byteCount, i));
            set_i32_at(byteCount, i, j);
            j = k;
            i = i.wrapping_add(1);
        }
        i = 0;
        while i < dbufCount {
            uc = (u32_at(dbuf, i) & 0xff) as u8;
            let slot = i32_at(byteCount, c_int::from(uc));
            or_u32_at(dbuf, slot, (i as u32).wrapping_shl(8));
            let bc = byteCount.wrapping_offset(uc as isize);
            bc.write(bc.read().wrapping_add(1));
            i = i.wrapping_add(1);
        }

        if dbufCount != 0 {
            if origPtr >= dbufCount as u32 {
                return RETVAL_DATA_ERROR;
            }
            (*bd).writePos = u32_at(dbuf, origPtr as c_int) as c_int;
            (*bd).writeCurrent = c_int::from(((*bd).writePos & 0xff) as u8);
            (*bd).writePos >>= 8;
            (*bd).writeRunCountdown = 5;
        }
        (*bd).writeCount = dbufCount;

        RETVAL_OK
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum BunzipDecodeState {
    Output,
    DecodeNextByte,
    BlockDone,
    Refill,
}

/// Undo the Burrows-Wheeler transform and emit up to `len` bytes.
#[link_section = ".init.text"]
unsafe fn read_bunzip(bd: *mut BunzipData, outbuf: *mut u8, len: c_int) -> c_int {
    unsafe {
        if (*bd).writeCount < 0 {
            return (*bd).writeCount;
        }

        let mut gotcount: c_int = 0;
        let dbuf = (*bd).dbuf;
        let mut pos = (*bd).writePos;
        let mut xcurrent = (*bd).writeCurrent;
        let mut previous: c_int;

        let mut state = if (*bd).writeCopies != 0 {
            (*bd).writeCopies = (*bd).writeCopies.wrapping_sub(1);
            BunzipDecodeState::Output
        } else {
            BunzipDecodeState::Refill
        };

        loop {
            match state {
                BunzipDecodeState::Output => {
                    if gotcount >= len {
                        (*bd).writePos = pos;
                        (*bd).writeCurrent = xcurrent;
                        (*bd).writeCopies = (*bd).writeCopies.wrapping_add(1);
                        return len;
                    }
                    outbuf.wrapping_offset(gotcount as isize).write(xcurrent as u8);
                    gotcount = gotcount.wrapping_add(1);
                    let crc_shift = (*bd).writeCRC << 8;
                    let table_index = (((*bd).writeCRC >> 24) ^ (xcurrent as u32)) as usize;
                    let table_value = (ptr::addr_of!((*bd).crc32Table) as *const u32)
                        .wrapping_add(table_index)
                        .read();
                    (*bd).writeCRC = crc_shift ^ table_value;

                    if (*bd).writeCopies != 0 {
                        (*bd).writeCopies = (*bd).writeCopies.wrapping_sub(1);
                        state = BunzipDecodeState::Output;
                    } else {
                        state = BunzipDecodeState::DecodeNextByte;
                    }
                }
                BunzipDecodeState::DecodeNextByte => {
                    let old_count = (*bd).writeCount;
                    (*bd).writeCount = (*bd).writeCount.wrapping_sub(1);
                    if old_count == 0 {
                        state = BunzipDecodeState::BlockDone;
                        continue;
                    }
                    previous = xcurrent;
                    pos = u32_at(dbuf, pos) as c_int;
                    xcurrent = c_int::from((pos & 0xff) as u8);
                    pos >>= 8;
                    (*bd).writeRunCountdown = (*bd).writeRunCountdown.wrapping_sub(1);
                    if (*bd).writeRunCountdown != 0 {
                        if xcurrent != previous {
                            (*bd).writeRunCountdown = 4;
                        }
                    } else {
                        (*bd).writeCopies = xcurrent;
                        xcurrent = previous;
                        (*bd).writeRunCountdown = 5;
                        if (*bd).writeCopies == 0 {
                            state = BunzipDecodeState::DecodeNextByte;
                            continue;
                        }
                        (*bd).writeCopies = (*bd).writeCopies.wrapping_sub(1);
                    }
                    state = BunzipDecodeState::Output;
                }
                BunzipDecodeState::BlockDone => {
                    (*bd).writeCRC = !(*bd).writeCRC;
                    (*bd).totalCRC = (((*bd).totalCRC << 1) | ((*bd).totalCRC >> 31))
                        ^ (*bd).writeCRC;
                    if (*bd).writeCRC != (*bd).headerCRC {
                        (*bd).totalCRC = (*bd).headerCRC.wrapping_add(1);
                        return RETVAL_LAST_BLOCK;
                    }
                    state = BunzipDecodeState::Refill;
                }
                BunzipDecodeState::Refill => {
                    previous = get_next_block(bd);
                    if previous != 0 {
                        (*bd).writeCount = previous;
                        return if previous != RETVAL_LAST_BLOCK {
                            previous
                        } else {
                            gotcount
                        };
                    }
                    (*bd).writeCRC = 0xffff_ffff;
                    pos = (*bd).writePos;
                    xcurrent = (*bd).writeCurrent;
                    state = BunzipDecodeState::DecodeNextByte;
                }
            }
        }
    }
}

/// Allocate and initialize the decompressor state and read the stream header.
#[link_section = ".init.text"]
unsafe fn start_bunzip(
    bdp: *mut *mut BunzipData,
    inbuf: *mut u8,
    len: c_long,
    fill: Option<FillFn>,
) -> c_int {
    unsafe {
        let bzh0: u32 = (u32::from(b'B') << 24)
            .wrapping_add(u32::from(b'Z') << 16)
            .wrapping_add(u32::from(b'h') << 8)
            .wrapping_add(u32::from(b'0'));

        let bd = __kmalloc_large_noprof(core::mem::size_of::<BunzipData>(), 0xcc0)
            as *mut BunzipData;
        *bdp = bd;
        if bd.is_null() {
            return RETVAL_OUT_OF_MEMORY;
        }
        ptr::write_bytes(bd as *mut u8, 0, core::mem::size_of::<BunzipData>());

        (*bd).inbuf = inbuf;
        (*bd).inbufCount = len;
        (*bd).fill = match fill {
            Some(f) => f,
            None => nofill,
        };

        let mut i: u32 = 0;
        while i < 256 {
            let mut c = i.wrapping_shl(24);
            let mut j = 8u32;
            while j != 0 {
                c = if (c & 0x8000_0000) != 0 {
                    (c << 1) ^ CRC32_POLY_BE
                } else {
                    c << 1
                };
                j = j.wrapping_sub(1);
            }
            (ptr::addr_of_mut!((*bd).crc32Table) as *mut u32)
                .wrapping_add(i as usize)
                .write(c);
            i = i.wrapping_add(1);
        }

        i = get_bits(bd, 32);
        if i.wrapping_sub(bzh0).wrapping_sub(1) >= 9 {
            return RETVAL_NOT_BZIP_DATA;
        }

        (*bd).dbufSize = i.wrapping_sub(bzh0).wrapping_mul(100000);
        (*bd).dbuf = vmalloc_noprof(u64::from((*bd).dbufSize).wrapping_mul(4) as usize)
            as *mut u32;
        if (*bd).dbuf.is_null() {
            return RETVAL_OUT_OF_MEMORY;
        }
        RETVAL_OK
    }
}

/// Kernel bzip2 decompressor entry point.
///
/// # Safety
///
/// Caller upholds the upstream decompressor contract for input/output buffers
/// and callbacks.  The bit-level control flow, wrapping arithmetic, allocation
/// chain, CRC handling, and error paths are transcribed from the non-`PREBOOT` C.
#[no_mangle]
#[link_section = ".init.text"]
pub unsafe extern "C" fn bunzip2(
    buf: *mut u8,
    len: c_long,
    fill: Option<FillFn>,
    flush: Option<FlushFn>,
    outbuf_arg: *mut u8,
    pos: *mut c_long,
    error: ErrorFn,
) -> c_int {
    unsafe {
        let mut bd: *mut BunzipData = ptr::null_mut();
        let mut i: c_int;
        let mut outbuf = outbuf_arg;

        if flush.is_some() {
            outbuf = dmalloc4k();
        }
        if outbuf.is_null() {
            error(errstr(&BZSTR_OUTPUT_ALLOC));
            return RETVAL_OUT_OF_MEMORY;
        }

        let inbuf = if !buf.is_null() {
            buf
        } else {
            dmalloc4k()
        };
        if inbuf.is_null() {
            error(errstr(&BZSTR_INPUT_ALLOC));
            i = RETVAL_OUT_OF_MEMORY;
        } else {
            i = start_bunzip(&mut bd, inbuf, len, fill);
            if i == 0 {
                loop {
                    i = read_bunzip(bd, outbuf, BZIP2_IOBUF_SIZE as c_int);
                    if i <= 0 {
                        break;
                    }
                    if flush.is_none() {
                        outbuf = outbuf.wrapping_offset(i as isize);
                    } else if let Some(f) = flush {
                        if c_long::from(i) != f(outbuf as *mut c_void, i as c_ulong) {
                            i = RETVAL_UNEXPECTED_OUTPUT_EOF;
                            break;
                        }
                    }
                }
            }

            if i == RETVAL_LAST_BLOCK {
                if (*bd).headerCRC != (*bd).totalCRC {
                    error(errstr(&BZSTR_INTEGRITY));
                } else {
                    i = RETVAL_OK;
                }
            } else if i == RETVAL_UNEXPECTED_OUTPUT_EOF {
                error(errstr(&BZSTR_UNEXPECTED_END));
            }
        }

        if !bd.is_null() {
            if !(*bd).dbuf.is_null() {
                vfree((*bd).dbuf as *const c_void);
            }
            if !pos.is_null() {
                *pos = (*bd).inbufPos;
            }
            kfree(bd as *const c_void);
        }
        if buf.is_null() && !inbuf.is_null() {
            kfree(inbuf as *const c_void);
        }
        if flush.is_some() && !outbuf.is_null() {
            kfree(outbuf as *const c_void);
        }
        i
    }
}
