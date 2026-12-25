// SPDX-License-Identifier: GPL-2.0-only
//! Huffman decoding table generation for zlib inflate.
//!
//! Pure-Rust migration of `lib/zlib_inflate/inftrees.c` (batch B,
//! zlib_inflate family). Exact upstream semantics: wrapping arithmetic,
//! exact constants, exact control flow. `zlib_inflate_table` is composite-
//! internal (linked into `zlib_inflate.o` without EXPORT_SYMBOL, matching
//! the pristine object).

const MAXBITS: u32 = 15;
const ENOUGH: u32 = 2048;
const MAXD: u32 = 592;

const CODES: i32 = 0;
const LENS: i32 = 1;
#[allow(dead_code)]
const DISTS: i32 = 2;

/// C-layout decoding table entry mirrored from `inftrees.h`.
#[repr(C)]
#[derive(Copy, Clone)]
pub struct Code {
    op: u8,
    bits: u8,
    val: u16,
}

/// Exact upstream `zlib_inflate_table` semantics.
///
/// # Safety
///
/// Caller must uphold the pointer contracts of the upstream C function:
/// `lens` valid for `codes` u16s, `table`/`bits` valid for read/write,
/// `work` valid for at least `codes` u16s, and the table memory at `*table`
/// must have room for the generated entries.
#[no_mangle]
pub unsafe extern "C" fn zlib_inflate_table(
    type_: i32,
    lens: *mut u16,
    codes: u32,
    table: *mut *mut Code,
    bits: *mut u32,
    work: *mut u16,
) -> i32 {
    // SAFETY: the caller upholds the upstream pointer contracts for `lens`,
    // `table`, `bits`, `work` and the table memory; all indexing below mirrors
    // the exact C control flow, so every dereference is in bounds.
    unsafe {
    static LBASE: [u16; 31] = [
        3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115,
        131, 163, 195, 227, 258, 0, 0,
    ];
    static LEXT: [u16; 31] = [
        16, 16, 16, 16, 16, 16, 16, 16, 17, 17, 17, 17, 18, 18, 18, 18, 19, 19, 19, 19, 20, 20,
        20, 20, 21, 21, 21, 21, 16, 201, 196,
    ];
    static DBASE: [u16; 32] = [
        1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025,
        1537, 2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577, 0, 0,
    ];
    static DEXT: [u16; 32] = [
        16, 16, 16, 16, 17, 17, 18, 18, 19, 19, 20, 20, 21, 21, 22, 22, 23, 23, 24, 24, 25, 25,
        26, 26, 27, 27, 28, 28, 29, 29, 64, 64,
    ];

    let mut len: u32;
    let mut sym: u32;
    let mut min: u32;
    let mut max: u32;
    let mut root: u32;
    let mut curr: u32;
    let mut drop: u32;
    let mut left: i32;
    let mut used: u32;
    let mut huff: u32;
    let mut incr: u32;
    let mut fill: u32;
    let mut low: u32;
    let mask: u32;
    let mut this: Code;
    let mut next: *mut Code;
    let base: *const u16;
    let extra: *const u16;
    let end: i32;
    let mut count = [0u16; 16]; // MAXBITS+1
    let mut offs = [0u16; 16]; // MAXBITS+1

    // SAFETY: all pointer uses below uphold the upstream caller contract;
    // indices mirror the C control flow exactly.

    /* accumulate lengths for codes (assumes lens[] all in 0..MAXBITS) */
    len = 0;
    while len <= MAXBITS {
        *count.as_mut_ptr().add(len as usize) = 0;
        len = len.wrapping_add(1);
    }
    sym = 0;
    while sym < codes {
        let l = *lens.add(sym as usize) as usize;
        let c = count.as_mut_ptr().add(l);
        *c = (*c).wrapping_add(1);
        sym = sym.wrapping_add(1);
    }

    /* bound code lengths, force root to be within code lengths */
    root = *bits;
    max = MAXBITS;
    loop {
        if max < 1 {
            break;
        }
        if *count.as_ptr().add(max as usize) != 0 {
            break;
        }
        max = max.wrapping_sub(1);
    }
    if root > max {
        root = max;
    }
    if max == 0 {
        /* no symbols to code at all */
        this = Code {
            op: 64, /* invalid code marker */
            bits: 1,
            val: 0,
        };
        **table = this; /* make a table to force an error */
        *table = (*table).add(1);
        **table = this;
        *table = (*table).add(1);
        *bits = 1;
        return 0; /* no symbols, but wait for decoding to report error */
    }
    min = 1;
    loop {
        if min >= MAXBITS {
            break;
        }
        if *count.as_ptr().add(min as usize) != 0 {
            break;
        }
        min = min.wrapping_add(1);
    }
    if root < min {
        root = min;
    }

    /* check for an over-subscribed or incomplete set of lengths */
    left = 1;
    len = 1;
    while len <= MAXBITS {
        left = left.wrapping_shl(1);
        left = left.wrapping_sub(*count.as_ptr().add(len as usize) as i32);
        if left < 0 {
            return -1; /* over-subscribed */
        }
        len = len.wrapping_add(1);
    }
    if left > 0 && (type_ == CODES || max != 1) {
        return -1; /* incomplete set */
    }

    /* generate offsets into symbol table for each length for sorting */
    *offs.as_mut_ptr().add(1) = 0;
    len = 1;
    while len < MAXBITS {
        let v = (*offs.as_ptr().add(len as usize))
            .wrapping_add(*count.as_ptr().add(len as usize));
        *offs.as_mut_ptr().add(len.wrapping_add(1) as usize) = v;
        len = len.wrapping_add(1);
    }

    /* sort symbols by length, by symbol order within each length */
    sym = 0;
    while sym < codes {
        let l = *lens.add(sym as usize);
        if l != 0 {
            let o = offs.as_mut_ptr().add(l as usize);
            *work.add(*o as usize) = sym as u16;
            *o = (*o).wrapping_add(1);
        }
        sym = sym.wrapping_add(1);
    }

    /* set up for code type */
    match type_ {
        CODES => {
            base = work; /* dummy value--not used */
            extra = work;
            end = 19;
        }
        LENS => {
            base = LBASE.as_ptr().wrapping_sub(257);
            extra = LEXT.as_ptr().wrapping_sub(257);
            end = 256;
        }
        _ => {
            /* DISTS */
            base = DBASE.as_ptr();
            extra = DEXT.as_ptr();
            end = -1;
        }
    }

    /* initialize state for loop */
    huff = 0; /* starting code */
    sym = 0; /* starting code symbol */
    len = min; /* starting code length */
    next = *table; /* current table to fill in */
    curr = root; /* current table index bits */
    drop = 0; /* current bits to drop from code for index */
    low = u32::MAX; /* trigger new sub-table when len > root */
    used = 1u32.wrapping_shl(root); /* use root table entries */
    mask = used.wrapping_sub(1); /* mask for comparing low */

    /* check available table space */
    if type_ == LENS && used >= ENOUGH.wrapping_sub(MAXD) {
        return 1;
    }

    /* process all codes and make table entries */
    loop {
        /* create table entry */
        let wsym = *work.add(sym as usize);
        this = Code {
            op: 0,
            bits: (len.wrapping_sub(drop)) as u8,
            val: 0,
        };
        if (wsym as i32) < end {
            this.op = 0;
            this.val = wsym;
        } else if (wsym as i32) > end {
            this.op = (*extra.add(wsym as usize)) as u8;
            this.val = *base.add(wsym as usize);
        } else {
            this.op = (32 + 64) as u8; /* end of block */
            this.val = 0;
        }

        /* replicate for those indices with low len bits equal to huff */
        incr = 1u32.wrapping_shl(len.wrapping_sub(drop));
        fill = 1u32.wrapping_shl(curr);
        min = fill; /* save offset to next table */
        loop {
            fill = fill.wrapping_sub(incr);
            let idx = huff.wrapping_shr(drop).wrapping_add(fill);
            *next.add(idx as usize) = this;
            if fill == 0 {
                break;
            }
        }

        /* backwards increment the len-bit code huff */
        incr = 1u32.wrapping_shl(len.wrapping_sub(1));
        while huff & incr != 0 {
            incr = incr.wrapping_shr(1);
        }
        if incr != 0 {
            huff &= incr.wrapping_sub(1);
            huff = huff.wrapping_add(incr);
        } else {
            huff = 0;
        }

        /* go to next symbol, update count, len */
        sym = sym.wrapping_add(1);
        let cl = count.as_mut_ptr().add(len as usize);
        *cl = (*cl).wrapping_sub(1);
        if *cl == 0 {
            if len == max {
                break;
            }
            len = *lens.add(*work.add(sym as usize) as usize) as u32;
        }

        /* create new sub-table if needed */
        if len > root && (huff & mask) != low {
            /* if first time, transition to sub-tables */
            if drop == 0 {
                drop = root;
            }

            /* increment past last table */
            next = next.add(min as usize); /* here min is 1 << curr */

            /* determine length of next table */
            curr = len.wrapping_sub(drop);
            left = (1u32.wrapping_shl(curr)) as i32;
            while curr.wrapping_add(drop) < max {
                left = left.wrapping_sub(*count.as_ptr().add(curr.wrapping_add(drop) as usize) as i32);
                if left <= 0 {
                    break;
                }
                curr = curr.wrapping_add(1);
                left = left.wrapping_shl(1);
            }

            /* check for enough space */
            used = used.wrapping_add(1u32.wrapping_shl(curr));
            if type_ == LENS && used >= ENOUGH.wrapping_sub(MAXD) {
                return 1;
            }

            /* point entry in root table to sub-table */
            low = huff & mask;
            let e = (*table).add(low as usize);
            (*e).op = curr as u8;
            (*e).bits = root as u8;
            /* next - *table is a pointer difference in code elements */
            let diff = (next as usize).wrapping_sub(*table as usize) / 4;
            (*e).val = diff as u16;
        }
    }

    /*
       Fill in rest of table for incomplete codes.
    */
    this = Code {
        op: 64, /* invalid code marker */
        bits: (len.wrapping_sub(drop)) as u8,
        val: 0,
    };
    while huff != 0 {
        /* when done with sub-table, drop back to root table */
        if drop != 0 && (huff & mask) != low {
            drop = 0;
            len = root;
            next = *table;
            this.bits = len as u8;
        }

        /* put invalid code marker in table */
        *next.add(huff.wrapping_shr(drop) as usize) = this;

        /* backwards increment the len-bit code huff */
        incr = 1u32.wrapping_shl(len.wrapping_sub(1));
        while huff & incr != 0 {
            incr = incr.wrapping_shr(1);
        }
        if incr != 0 {
            huff &= incr.wrapping_sub(1);
            huff = huff.wrapping_add(incr);
        } else {
            huff = 0;
        }
    }

    /* set return parameters */
    *table = (*table).add(used as usize);
    *bits = root;
    0
    }
}
