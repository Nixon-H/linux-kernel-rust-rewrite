// SPDX-License-Identifier: GPL-2.0-or-later
//! Source-level Rust implementation of lib/oid_registry.c.

#![allow(missing_docs)]
#![allow(unsafe_op_in_unsafe_fn)]

use core::ffi::{c_char, c_int, c_ulong, c_void};

const OID__NR: usize = 106;
const ASN1_OID: u8 = 6;
const EBADMSG: c_int = -74;
const ENOBUFS: c_int = -105;

static OID_INDEX: [u16; 107] = [
    0, 7, 14, 21, 29, 37, 44, 52, 60, 68, 76, 85,
    94, 103, 112, 121, 130, 139, 148, 157, 166, 175, 184, 193,
    204, 213, 222, 232, 242, 252, 262, 272, 282, 291, 301, 311,
    317, 323, 329, 335, 343, 348, 353, 358, 367, 376, 385, 394,
    397, 400, 403, 406, 409, 412, 415, 418, 421, 424, 427, 430,
    433, 436, 439, 442, 445, 448, 451, 454, 457, 460, 466, 472,
    479, 486, 493, 501, 509, 517, 525, 533, 541, 550, 559, 568,
    577, 586, 595, 604, 612, 620, 628, 636, 642, 648, 654, 663,
    672, 681, 690, 699, 708, 717, 726, 735, 744, 753, 762,
];

static OID_DATA: [u8; 762] = [
    42, 134, 72, 206, 46, 4, 3, 42, 134, 72, 206, 56, 4, 1, 42, 134,
    72, 206, 61, 2, 1, 42, 134, 72, 206, 61, 3, 1, 1, 42, 134, 72,
    206, 61, 3, 1, 7, 42, 134, 72, 206, 61, 4, 1, 42, 134, 72, 206,
    61, 4, 3, 1, 42, 134, 72, 206, 61, 4, 3, 2, 42, 134, 72, 206,
    61, 4, 3, 3, 42, 134, 72, 206, 61, 4, 3, 4, 42, 134, 72, 134,
    247, 13, 1, 1, 1, 42, 134, 72, 134, 247, 13, 1, 1, 5, 42, 134,
    72, 134, 247, 13, 1, 1, 11, 42, 134, 72, 134, 247, 13, 1, 1, 12,
    42, 134, 72, 134, 247, 13, 1, 1, 13, 42, 134, 72, 134, 247, 13, 1,
    1, 14, 42, 134, 72, 134, 247, 13, 1, 7, 1, 42, 134, 72, 134, 247,
    13, 1, 7, 2, 42, 134, 72, 134, 247, 13, 1, 9, 1, 42, 134, 72,
    134, 247, 13, 1, 9, 3, 42, 134, 72, 134, 247, 13, 1, 9, 4, 42,
    134, 72, 134, 247, 13, 1, 9, 5, 42, 134, 72, 134, 247, 13, 1, 9,
    15, 42, 134, 72, 134, 247, 13, 1, 9, 16, 2, 11, 42, 134, 72, 130,
    247, 18, 1, 2, 2, 42, 134, 72, 134, 247, 18, 1, 2, 2, 42, 134,
    72, 134, 247, 18, 1, 2, 2, 3, 43, 6, 1, 4, 1, 130, 55, 2,
    1, 4, 43, 6, 1, 4, 1, 130, 55, 2, 1, 11, 43, 6, 1, 4,
    1, 130, 55, 2, 1, 12, 43, 6, 1, 4, 1, 130, 55, 2, 1, 15,
    43, 6, 1, 4, 1, 130, 55, 2, 1, 21, 43, 6, 1, 4, 1, 130,
    55, 16, 4, 43, 6, 1, 4, 1, 130, 55, 2, 2, 10, 43, 6, 1,
    4, 1, 130, 55, 2, 2, 30, 43, 6, 1, 5, 5, 2, 43, 6, 1,
    5, 2, 5, 43, 5, 1, 5, 2, 7, 43, 6, 1, 5, 5, 14, 43,
    6, 1, 5, 5, 7, 1, 1, 43, 14, 3, 2, 26, 43, 129, 4, 0,
    34, 43, 129, 4, 0, 35, 96, 134, 72, 1, 101, 3, 4, 2, 1, 96,
    134, 72, 1, 101, 3, 4, 2, 2, 96, 134, 72, 1, 101, 3, 4, 2,
    3, 96, 134, 72, 1, 101, 3, 4, 2, 4, 85, 4, 3, 85, 4, 4,
    85, 4, 6, 85, 4, 7, 85, 4, 8, 85, 4, 10, 85, 4, 11, 85,
    4, 12, 85, 4, 13, 85, 4, 41, 85, 4, 42, 85, 4, 43, 85, 4,
    44, 85, 29, 14, 85, 29, 15, 85, 29, 17, 85, 29, 18, 85, 29, 19,
    85, 29, 31, 85, 29, 32, 85, 29, 35, 85, 29, 37, 42, 133, 112, 43,
    14, 2, 42, 133, 112, 43, 14, 3, 42, 133, 3, 2, 2, 35, 1, 42,
    133, 3, 2, 2, 35, 2, 42, 133, 3, 2, 2, 35, 3, 42, 133, 3,
    7, 1, 1, 1, 1, 42, 133, 3, 7, 1, 1, 1, 2, 42, 133, 3,
    7, 1, 1, 2, 2, 42, 133, 3, 7, 1, 1, 2, 3, 42, 133, 3,
    7, 1, 1, 3, 2, 42, 133, 3, 7, 1, 1, 3, 3, 42, 133, 3,
    7, 1, 2, 1, 1, 1, 42, 133, 3, 7, 1, 2, 1, 1, 2, 42,
    133, 3, 7, 1, 2, 1, 1, 3, 42, 133, 3, 7, 1, 2, 1, 1,
    4, 42, 133, 3, 7, 1, 2, 1, 2, 1, 42, 133, 3, 7, 1, 2,
    1, 2, 2, 42, 133, 3, 7, 1, 2, 1, 2, 3, 42, 129, 28, 207,
    85, 1, 130, 45, 42, 129, 28, 207, 85, 1, 131, 17, 42, 129, 28, 207,
    85, 1, 131, 117, 42, 129, 28, 207, 85, 1, 131, 120, 103, 129, 5, 10,
    1, 3, 103, 129, 5, 10, 1, 4, 103, 129, 5, 10, 1, 5, 96, 134,
    72, 1, 101, 3, 4, 2, 8, 96, 134, 72, 1, 101, 3, 4, 2, 9,
    96, 134, 72, 1, 101, 3, 4, 2, 10, 96, 134, 72, 1, 101, 3, 4,
    3, 10, 96, 134, 72, 1, 101, 3, 4, 3, 11, 96, 134, 72, 1, 101,
    3, 4, 3, 12, 96, 134, 72, 1, 101, 3, 4, 3, 14, 96, 134, 72,
    1, 101, 3, 4, 3, 15, 96, 134, 72, 1, 101, 3, 4, 3, 16, 96,
    134, 72, 1, 101, 3, 4, 3, 17, 96, 134, 72, 1, 101, 3, 4, 3,
    18, 96, 134, 72, 1, 101, 3, 4, 3, 19,
];

#[repr(C)]
#[derive(Clone, Copy)]
pub struct OidSearchEntry {
    hash: u8,
    oid: u8,
}
static OID_SEARCH_TABLE: [OidSearchEntry; 106] = [
    OidSearchEntry { hash: 3, oid: 100 },
    OidSearchEntry { hash: 10, oid: 54 },
    OidSearchEntry { hash: 11, oid: 35 },
    OidSearchEntry { hash: 11, oid: 36 },
    OidSearchEntry { hash: 13, oid: 41 },
    OidSearchEntry { hash: 19, oid: 86 },
    OidSearchEntry { hash: 19, oid: 83 },
    OidSearchEntry { hash: 23, oid: 63 },
    OidSearchEntry { hash: 23, oid: 58 },
    OidSearchEntry { hash: 32, oid: 0 },
    OidSearchEntry { hash: 35, oid: 19 },
    OidSearchEntry { hash: 35, oid: 12 },
    OidSearchEntry { hash: 36, oid: 67 },
    OidSearchEntry { hash: 37, oid: 55 },
    OidSearchEntry { hash: 43, oid: 1 },
    OidSearchEntry { hash: 44, oid: 42 },
    OidSearchEntry { hash: 44, oid: 37 },
    OidSearchEntry { hash: 44, oid: 26 },
    OidSearchEntry { hash: 49, oid: 6 },
    OidSearchEntry { hash: 51, oid: 31 },
    OidSearchEntry { hash: 52, oid: 89 },
    OidSearchEntry { hash: 54, oid: 64 },
    OidSearchEntry { hash: 54, oid: 59 },
    OidSearchEntry { hash: 60, oid: 71 },
    OidSearchEntry { hash: 64, oid: 91 },
    OidSearchEntry { hash: 64, oid: 25 },
    OidSearchEntry { hash: 64, oid: 17 },
    OidSearchEntry { hash: 65, oid: 102 },
    OidSearchEntry { hash: 76, oid: 3 },
    OidSearchEntry { hash: 77, oid: 49 },
    OidSearchEntry { hash: 77, oid: 5 },
    OidSearchEntry { hash: 83, oid: 43 },
    OidSearchEntry { hash: 84, oid: 87 },
    OidSearchEntry { hash: 85, oid: 22 },
    OidSearchEntry { hash: 87, oid: 40 },
    OidSearchEntry { hash: 88, oid: 95 },
    OidSearchEntry { hash: 93, oid: 72 },
    OidSearchEntry { hash: 97, oid: 18 },
    OidSearchEntry { hash: 98, oid: 101 },
    OidSearchEntry { hash: 106, oid: 68 },
    OidSearchEntry { hash: 106, oid: 30 },
    OidSearchEntry { hash: 110, oid: 50 },
    OidSearchEntry { hash: 120, oid: 34 },
    OidSearchEntry { hash: 123, oid: 94 },
    OidSearchEntry { hash: 124, oid: 74 },
    OidSearchEntry { hash: 126, oid: 73 },
    OidSearchEntry { hash: 126, oid: 10 },
    OidSearchEntry { hash: 130, oid: 93 },
    OidSearchEntry { hash: 132, oid: 23 },
    OidSearchEntry { hash: 134, oid: 38 },
    OidSearchEntry { hash: 134, oid: 97 },
    OidSearchEntry { hash: 142, oid: 2 },
    OidSearchEntry { hash: 142, oid: 15 },
    OidSearchEntry { hash: 143, oid: 51 },
    OidSearchEntry { hash: 143, oid: 104 },
    OidSearchEntry { hash: 145, oid: 90 },
    OidSearchEntry { hash: 146, oid: 60 },
    OidSearchEntry { hash: 150, oid: 9 },
    OidSearchEntry { hash: 150, oid: 4 },
    OidSearchEntry { hash: 157, oid: 75 },
    OidSearchEntry { hash: 157, oid: 45 },
    OidSearchEntry { hash: 160, oid: 16 },
    OidSearchEntry { hash: 160, oid: 103 },
    OidSearchEntry { hash: 161, oid: 65 },
    OidSearchEntry { hash: 161, oid: 92 },
    OidSearchEntry { hash: 173, oid: 32 },
    OidSearchEntry { hash: 178, oid: 44 },
    OidSearchEntry { hash: 179, oid: 61 },
    OidSearchEntry { hash: 179, oid: 69 },
    OidSearchEntry { hash: 185, oid: 96 },
    OidSearchEntry { hash: 190, oid: 76 },
    OidSearchEntry { hash: 191, oid: 80 },
    OidSearchEntry { hash: 195, oid: 24 },
    OidSearchEntry { hash: 196, oid: 99 },
    OidSearchEntry { hash: 198, oid: 66 },
    OidSearchEntry { hash: 200, oid: 29 },
    OidSearchEntry { hash: 201, oid: 52 },
    OidSearchEntry { hash: 204, oid: 20 },
    OidSearchEntry { hash: 204, oid: 13 },
    OidSearchEntry { hash: 208, oid: 7 },
    OidSearchEntry { hash: 208, oid: 84 },
    OidSearchEntry { hash: 208, oid: 81 },
    OidSearchEntry { hash: 212, oid: 56 },
    OidSearchEntry { hash: 213, oid: 47 },
    OidSearchEntry { hash: 213, oid: 88 },
    OidSearchEntry { hash: 223, oid: 78 },
    OidSearchEntry { hash: 223, oid: 77 },
    OidSearchEntry { hash: 226, oid: 11 },
    OidSearchEntry { hash: 228, oid: 39 },
    OidSearchEntry { hash: 231, oid: 98 },
    OidSearchEntry { hash: 231, oid: 33 },
    OidSearchEntry { hash: 231, oid: 28 },
    OidSearchEntry { hash: 234, oid: 53 },
    OidSearchEntry { hash: 236, oid: 70 },
    OidSearchEntry { hash: 237, oid: 21 },
    OidSearchEntry { hash: 237, oid: 14 },
    OidSearchEntry { hash: 238, oid: 105 },
    OidSearchEntry { hash: 240, oid: 79 },
    OidSearchEntry { hash: 241, oid: 85 },
    OidSearchEntry { hash: 241, oid: 82 },
    OidSearchEntry { hash: 244, oid: 48 },
    OidSearchEntry { hash: 245, oid: 62 },
    OidSearchEntry { hash: 245, oid: 57 },
    OidSearchEntry { hash: 247, oid: 8 },
    OidSearchEntry { hash: 252, oid: 46 },
    OidSearchEntry { hash: 255, oid: 27 },
];

extern "C" {
    fn snprintf(buf: *mut c_char, size: usize, fmt: *const c_char, ...) -> c_int;
}

unsafe fn lookup(oid: usize) -> usize {
    *OID_INDEX.as_ptr().add(oid) as usize
}

#[no_mangle]
pub unsafe extern "C" fn look_up_OID(data: *const c_void, datasize: usize) -> c_int {
    let octets = data as *const u8;
    let mut hash = datasize.wrapping_sub(1) as u32;
    let mut i: usize = 0;
    while i < datasize {
        hash = hash.wrapping_add((*octets.add(i) as u32).wrapping_mul(33));
        i = i.wrapping_add(1);
    }
    hash = (hash >> 24) ^ (hash >> 16) ^ (hash >> 8) ^ hash;
    hash &= 0xff;

    let mut lo: usize = 0;
    let mut hi: usize = OID__NR;
    'bsearch: while lo < hi {
        let j = lo.wrapping_add(hi) / 2;
        let e = *OID_SEARCH_TABLE.as_ptr().add(j);
        if e.hash as u32 > hash {
            hi = j;
            continue;
        }
        if (e.hash as u32) < hash {
            lo = j.wrapping_add(1);
            continue;
        }
        let oid = e.oid as usize;
        let mut len = lookup(oid.wrapping_add(1)).wrapping_sub(lookup(oid));
        if len > datasize {
            hi = j;
            continue;
        }
        if len < datasize {
            lo = j.wrapping_add(1);
            continue;
        }
        while len > 0 {
            len = len.wrapping_sub(1);
            let a = *OID_DATA.as_ptr().add(lookup(oid).wrapping_add(len));
            let b = *octets.add(len);
            if a > b {
                hi = j;
                continue 'bsearch;
            }
            if a < b {
                lo = j.wrapping_add(1);
                continue 'bsearch;
            }
        }
        return oid as c_int;
    }
    OID__NR as c_int
}

#[no_mangle]
pub unsafe extern "C" fn parse_OID(data: *const c_void, datasize: usize, oid: *mut c_int) -> c_int {
    let v = data as *const u8;
    if datasize < 3 || *v != ASN1_OID || *v.add(1) != datasize.wrapping_sub(2) as u8 {
        return EBADMSG;
    }
    *oid = look_up_OID(v.add(2) as *const c_void, datasize.wrapping_sub(2));
    0
}

#[no_mangle]
pub unsafe extern "C" fn sprint_oid(
    data: *const c_void,
    datasize: usize,
    mut buffer: *mut c_char,
    mut bufsize: usize,
) -> c_int {
    let mut v = data as *const u8;
    let end = v.wrapping_add(datasize);
    let mut num: c_ulong;
    let mut ret: usize;
    if v >= end {
        snprintf(buffer, bufsize, b"(bad)\0".as_ptr() as *const c_char);
        return EBADMSG;
    }
    let n = *v;
    v = v.wrapping_add(1);
    let mut count = snprintf(
        buffer,
        bufsize,
        b"%u.%u\0".as_ptr() as *const c_char,
        (n / 40) as c_int,
        (n % 40) as c_int,
    );
    ret = count as usize;
    if count >= bufsize as c_int {
        return ENOBUFS;
    }
    buffer = buffer.wrapping_add(count as usize);
    bufsize = bufsize.wrapping_sub(count as usize);

    while v < end {
        let n = *v;
        v = v.wrapping_add(1);
        if (n & 0x80) == 0 {
            num = n as c_ulong;
        } else {
            num = (n & 0x7f) as c_ulong;
            loop {
                if v >= end {
                    snprintf(buffer, bufsize, b"(bad)\0".as_ptr() as *const c_char);
                    return EBADMSG;
                }
                let n2 = *v;
                v = v.wrapping_add(1);
                num = num.wrapping_shl(7);
                num |= (n2 & 0x7f) as c_ulong;
                if (n2 & 0x80) == 0 {
                    break;
                }
            }
        }
        count = snprintf(
            buffer,
            bufsize,
            b".%lu\0".as_ptr() as *const c_char,
            num,
        );
        ret = ret.wrapping_add(count as usize);
        if count >= bufsize as c_int {
            return ENOBUFS;
        }
        buffer = buffer.wrapping_add(count as usize);
        bufsize = bufsize.wrapping_sub(count as usize);
    }
    ret as c_int
}

kernel::export_c_symbol_gpl!(look_up_OID);
kernel::export_c_symbol_gpl!(parse_OID);
kernel::export_c_symbol_gpl!(sprint_oid);
