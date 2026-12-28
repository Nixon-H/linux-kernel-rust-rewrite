// SPDX-License-Identifier: GPL-2.0
//! Genuine Rust port of Linux 7.3.7 `lib/zlib_inflate/inftrees.c`.
//!
//! Huffman decoding-table construction — pure integer arithmetic over caller-
//! supplied buffers. Composition notes (object-verified against the migration
//! oracle):
//! - `code` struct: op+0(u8), bits+1(u8), val+2(u16), 4 bytes total.
//! - lbase/lext/dbase/dext static tables replicate exactly — oracle .rodata
//!   content comparison is the verification.
//! - base/extra negative-index arithmetic (base -= 257 for LENS) replicates
//!   via raw pointer offset arithmetic, matching upstream exactly.
//! - MAXBITS=15, ENOUGH=2048, MAXD=592.
#![allow(unsafe_code)]

use core::ffi::{c_int, c_uint, c_ushort};

const MAXBITS: usize = 15;
const ENOUGH: c_uint = 2048;
const MAXD: c_uint = 592;

// codetype values — C enum order.
const CODES: c_int = 0;
const LENS: c_int = 1;

/// Length codes 257..285 base — exact upstream table.
#[no_mangle]
#[export_name = "lbase.3"]
static LBASE: [c_ushort; 31] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31,
    35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258, 0, 0,
];

/// Length codes 257..285 extra — exact upstream table.
#[no_mangle]
#[export_name = "lext.2"]
static LEXT: [c_ushort; 31] = [
    16, 16, 16, 16, 16, 16, 16, 16, 17, 17, 17, 17, 18, 18, 18, 18,
    19, 19, 19, 19, 20, 20, 20, 20, 21, 21, 21, 21, 16, 201, 196,
];

/// Distance codes 0..29 base — exact upstream table.
#[no_mangle]
#[export_name = "dbase.1"]
static DBASE: [c_ushort; 32] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193,
    257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097, 6145,
    8193, 12289, 16385, 24577, 0, 0,
];

/// Distance codes 0..29 extra — exact upstream table.
#[no_mangle]
#[export_name = "dext.0"]
static DEXT: [c_ushort; 32] = [
    16, 16, 16, 16, 17, 17, 18, 18, 19, 19, 20, 20, 21, 21, 22, 22,
    23, 23, 24, 24, 25, 25, 26, 26, 27, 27, 28, 28, 29, 29, 64, 64,
];

/// zlib_inflate_table — exact transcription of the upstream algorithm.
///
/// Build a set of decoding tables from a set of code lengths. See the
/// upstream commentary for the full algorithm description; this replication
/// preserves the exact arithmetic including the backwards code increments,
/// the sub-table sizing lookahead, and the incomplete-code fill pass.
///
/// # Safety
/// Same contract as upstream: lens/table/bits/work buffers must satisfy the
/// caller-enforced zlib layout invariants.
#[no_mangle]
pub unsafe extern "C" fn zlib_inflate_table(
    r#type: c_int,
    lens: *const c_ushort,
    codes: c_uint,
    table: *mut *mut u8,
    bits: *mut c_uint,
    work: *mut c_ushort,
) -> c_int {
    unsafe {
        let mut len: c_uint;
        let mut sym: c_uint;
        let mut min: c_uint;
        let mut max: c_uint;
        let mut root: c_uint;
        let mut curr: c_uint;
        let mut drop: c_uint;
        let mut left: c_int;
        let mut used: c_uint;
        let mut huff: c_uint;
        let mut incr: c_uint;
        let mut fill: c_uint;
        let mut low: c_uint;
        let mask: c_uint;
        // this: code entry — op@0, bits@1, val@2 packed into one u32 image
        let mut this_op: u8;
        let mut this_bits: u8;
        let mut this_val: u16;
        let mut next: *mut u8;
        let base: *const c_ushort;
        let extra: *const c_ushort;
        let end: c_int;
        let mut count = [0u16; MAXBITS + 1];
        let mut offs = [0u16; MAXBITS + 1];

        // accumulate lengths for codes
        for l in count.iter_mut() {
            *l = 0;
        }
        for s in 0..codes {
            let idx = core::ptr::read(lens.add(s as usize)) as usize;
            count[idx] = count[idx].wrapping_add(1);
        }

        // bound code lengths, force root within code lengths
        root = core::ptr::read(bits);
        max = MAXBITS as c_uint;
        loop {
            if count[max as usize] != 0 || max == 0 {
                break;
            }
            max -= 1;
        }
        // upstream loop: for (max = MAXBITS; max >= 1; max--) if nonzero break
        // replicate exactly:
        max = MAXBITS as c_uint;
        while max >= 1 {
            if count[max as usize] != 0 {
                break;
            }
            max -= 1;
        }
        if root > max {
            root = max;
        }
        if max == 0 {
            // no symbols — write two invalid entries and return
            let mut t = core::ptr::read(table);
            write_code_entry(t, 64, 1, 0);
            t = t.add(4);
            write_code_entry(t, 64, 1, 0);
            t = t.add(4);
            core::ptr::write(table, t);
            core::ptr::write(bits, 1);
            return 0;
        }
        min = 1;
        while min < MAXBITS as c_uint {
            if count[min as usize] != 0 {
                break;
            }
            min += 1;
        }
        if root < min {
            root = min;
        }

        // check over-subscribed/incomplete
        left = 1;
        len = 1;
        while len <= MAXBITS as c_uint {
            left <<= 1;
            left -= count[len as usize] as c_int;
            if left < 0 {
                return -1;
            }
            len += 1;
        }
        if left > 0 && (r#type == CODES || max != 1) {
            return -1;
        }

        // generate offsets into symbol table for each length
        offs[1] = 0;
        len = 1;
        while len < MAXBITS as c_uint {
            offs[(len + 1) as usize] = offs[len as usize].wrapping_add(count[len as usize]);
            len += 1;
        }

        // sort symbols by length, symbol order within each length
        sym = 0;
        while sym < codes {
            let l = core::ptr::read(lens.add(sym as usize)) as usize;
            if l != 0 {
                let o = offs[l] as usize;
                core::ptr::write(work.add(o), sym as c_ushort);
                offs[l] = offs[l].wrapping_add(1);
            }
            sym += 1;
        }

        // set up for code type — base/extra replicate upstream's negative-
        // index trick exactly (base -= 257 etc).
        match r#type {
            x if x == CODES => {
                base = work as *const c_ushort;
                extra = work as *const c_ushort;
                end = 19;
            }
            x if x == LENS => {
                base = LBASE.as_ptr().offset(-257);
                extra = LEXT.as_ptr().offset(-257);
                end = 256;
            }
            // upstream: default IS the DISTS case — every non-CODES/LENS value
            // takes this arm (not a 3-state-exhaustive switch). The DISTS
            // constant itself is never compared against, hence not bound here.
            _ => {
                base = DBASE.as_ptr();
                extra = DEXT.as_ptr();
                end = -1;
            }
        }

        // initialize state for loop
        huff = 0;
        sym = 0;
        len = min;
        next = core::ptr::read(table);
        curr = root;
        drop = 0;
        low = c_uint::MAX;
        used = 1u32 << root;
        mask = used - 1;

        if r#type == LENS && used >= ENOUGH - MAXD {
            return 1;
        }

        // process all codes and make table entries
        loop {
            // create table entry
            this_bits = (len - drop) as u8;
            let wsym = core::ptr::read(work.add(sym as usize));
            if (wsym as c_int) < end {
                this_op = 0;
                this_val = wsym;
            } else if (wsym as c_int) > end {
                this_op = core::ptr::read(extra.add(wsym as usize)) as u8;
                this_val = core::ptr::read(base.add(wsym as usize));
            } else {
                this_op = 32 + 64;
                this_val = 0;
            }

            // replicate for indices with low len bits equal to huff
            incr = 1u32 << (len - drop);
            fill = 1u32 << curr;
            min = fill; // save offset to next table
            loop {
                fill = fill.wrapping_sub(incr);
                let idx = ((huff >> drop) + fill) as usize;
                write_code_entry(next.add(idx * 4), this_op, this_bits, this_val);
                if fill == 0 {
                    break;
                }
            }

            // backwards increment the len-bit code huff
            incr = 1u32 << (len - 1);
            while huff & incr != 0 {
                incr >>= 1;
            }
            if incr != 0 {
                huff &= incr - 1;
                huff = huff.wrapping_add(incr);
            } else {
                huff = 0;
            }

            // go to next symbol, update count, len
            sym += 1;
            count[len as usize] = count[len as usize].wrapping_sub(1);
            if count[len as usize] == 0 {
                if len == max {
                    break;
                }
                len = core::ptr::read(lens.add(core::ptr::read(work.add(sym as usize)) as usize)) as c_uint;
            }

            // create new sub-table if needed
            if len > root && (huff & mask) != low {
                if drop == 0 {
                    drop = root;
                }

                // increment past last table — min here is 1 << curr
                next = next.add((min as usize) * 4);

                // determine length of next table
                curr = len - drop;
                left = (1u32 << curr) as c_int;
                while curr + drop < max {
                    left -= count[(curr + drop) as usize] as c_int;
                    if left <= 0 {
                        break;
                    }
                    curr += 1;
                    left <<= 1;
                }

                // check for enough space
                used = used.wrapping_add(1u32 << curr);
                if r#type == LENS && used >= ENOUGH - MAXD {
                    return 1;
                }

                // point entry in root table to sub-table
                low = huff & mask;
                let base_table = core::ptr::read(table);
                let entry = base_table.add((low as usize) * 4);
                let offset_val = ((next as usize).wrapping_sub(base_table as usize) / 4) as u16;
                write_code_entry(entry, curr as u8, root as u8, offset_val);
            }
        }

        // fill in rest of table for incomplete codes
        this_op = 64;
        this_bits = (len - drop) as u8;
        this_val = 0;
        while huff != 0 {
            if drop != 0 && (huff & mask) != low {
                drop = 0;
                len = root;
                next = core::ptr::read(table);
                this_bits = len as u8;
            }

            let idx = (huff >> drop) as usize;
            write_code_entry(next.add(idx * 4), this_op, this_bits, this_val);

            incr = 1u32 << (len - 1);
            while huff & incr != 0 {
                incr >>= 1;
            }
            if incr != 0 {
                huff &= incr - 1;
                huff = huff.wrapping_add(incr);
            } else {
                huff = 0;
            }
        }

        // set return parameters
        let t = core::ptr::read(table);
        core::ptr::write(table, t.add((used as usize) * 4));
        core::ptr::write(bits, root);
        0
    }
}

/// Write one 4-byte code entry: op@0, bits@1, val@2-3 (little-endian layout
/// matching the upstream struct on x86).
#[inline(always)]
unsafe fn write_code_entry(slot: *mut u8, op: u8, bits: u8, val: u16) {
    unsafe {
        core::ptr::write(slot, op);
        core::ptr::write(slot.add(1), bits);
        core::ptr::write_unaligned(slot.add(2) as *mut u16, val);
    }
}
