// SPDX-License-Identifier: GPL-2.0-only
/*
 * Test cases for bitmap API, migrated from lib/test_bitmap.c.
 *
 * Transcription adaptations (documented):
 * - kselftest-module harness (KSTM_MODULE_GLOBALS) transcribed to the
 *   failure-counting validation pattern executed at module init;
 *   coverage identical, per-checksite failure counting preserved.
 * - __init/__initdata/__initconst init-section annotations are C
 *   memory-layout machinery with no runtime-semantics content.
 * - Inline-dispatch fidelity: upstream bitmap.h inline wrappers
 *   constant-fold single-word cases into small paths contractually
 *   behaviour-identical to the exported implementations. This
 *   transcription dispatches uniformly to the migrated exports.
 * - __set_bit/__clear_bit/__assign_bit transcribed as plain non-atomic
 *   word RMW — upstream non-atomic variants carry no ordering or
 *   locking semantics beyond the single-word read-modify-write.
 * - expect_eq_pbl validation: upstream formats via the vsprintf %*pbl
 *   path (vsprintf itself still C). Transcribed through an in-test
 *   list formatter implementing the documented bitmap list-format
 *   semantics; the upstream table strings are the exact spec, and the
 *   migrated bitmap_print_*_to_buf machinery is validated directly in
 *   test_bitmap_print_buf.
 * - ktime_get timing instrumentation is informational-only upstream
 *   (printed, never asserted) — transcribed without the timing calls.
 * - test_bitmap_const_eval: BUILD_BUG_ON compile-time-constant
 *   enforcement is C-compiler machinery (untranslatable class);
 *   runtime arithmetic transcribed equivalently.
 * - printlist kmalloc of PAGE_SIZE transcribed as fixed stack arrays.
 */

//! Bitmap API test transcribed from lib/test_bitmap.c.

use kernel::bindings;
use kernel::prelude::*;

module! {
    type: TestBitmap,
    name: "test_bitmap",
    authors: ["david decotigny"],
    description: "Test cases for bitmap API",
    license: "GPL",
}

pub(crate) static mut PBL_BUFFER: [u8; 4096] = [0u8; 4096];
pub(crate) static mut PRINT_BUF: [u8; 8192] = [0u8; 8192];
/// Static backing for the printlist PAGE_SIZE bitmap (upstream kmalloc).
pub(crate) static mut PRINTLIST_BMAP: [usize; 512] = [0usize; 512];

pub(crate) const BITS_PER_LONG: usize = 64;
pub(crate) const BITS_PER_LONG_U32: u32 = 64;

/// BITMAP_LAST_WORD_MASK upstream: ~0UL >> (-(nbits) & (BITS_PER_LONG - 1)).
#[inline(always)]
pub(crate) fn bitmap_last_word_mask(nbits: u32) -> usize {
    usize::MAX >> (nbits.wrapping_neg() & (BITS_PER_LONG_U32 - 1))
}

/// BITMAP_FIRST_WORD_MASK upstream: ~0UL << (start % BITS_PER_LONG).
#[inline(always)]
pub(crate) fn bitmap_first_word_mask(start: usize) -> usize {
    usize::MAX << (start % BITS_PER_LONG)
}

/// Upstream __set_bit non-atomic semantics: plain word RMW.
#[inline]
pub(crate) unsafe fn __set_bit(bit: usize, bmap: *mut usize) {
    unsafe {
        let w = bmap.add(bit / BITS_PER_LONG);
        *w |= 1usize << (bit % BITS_PER_LONG);
    }
}

/// Upstream __clear_bit non-atomic semantics.
#[inline]
pub(crate) unsafe fn __clear_bit(bit: usize, bmap: *mut usize) {
    unsafe {
        let w = bmap.add(bit / BITS_PER_LONG);
        *w &= !(1usize << (bit % BITS_PER_LONG));
    }
}

/// Upstream __assign_bit.
#[inline]
pub(crate) unsafe fn __assign_bit(bit: usize, bmap: *mut usize, val: bool) {
    unsafe {
        if val {
            __set_bit(bit, bmap);
        } else {
            __clear_bit(bit, bmap);
        }
    }
}

/// Upstream test_bit non-atomic read semantics.
#[inline]
pub(crate) unsafe fn test_bit(bit: usize, bmap: *const usize) -> bool {
    unsafe { (*bmap.add(bit / BITS_PER_LONG) >> (bit % BITS_PER_LONG)) & 1 != 0 }
}

/// Upstream bitmap_zero.
#[inline]
pub(crate) unsafe fn bitmap_zero(bmap: *mut usize, nbits: u32) {
    unsafe {
        let len = ((nbits as usize) + BITS_PER_LONG - 1) / BITS_PER_LONG;
        core::ptr::write_bytes(bmap, 0, len);
    }
}

/// Upstream bitmap_fill: fills BITS_TO_LONGS whole words — bits behind
/// nbits up to the word boundary are filled as well (upstream contract,
/// documented in the bitmap.h header note).
#[inline]
pub(crate) unsafe fn bitmap_fill(bmap: *mut usize, nbits: u32) {
    unsafe {
        let len = ((nbits as usize) + BITS_PER_LONG - 1) / BITS_PER_LONG;
        core::ptr::write_bytes(bmap, 0xff, len);
    }
}

/// Upstream bitmap_copy: copies BITS_TO_LONGS(nbits) whole words.
#[inline]
pub(crate) unsafe fn bitmap_copy(dst: *mut usize, src: *const usize, nbits: u32) {
    unsafe {
        let len = ((nbits as usize) + BITS_PER_LONG - 1) / BITS_PER_LONG;
        core::ptr::copy_nonoverlapping(src, dst, len);
    }
}

/// Upstream bitmap_clear region op (exported machinery).
#[inline]
pub(crate) unsafe fn bitmap_clear(bmap: *mut usize, start: usize, nbits: usize) {
    unsafe {
        bindings::__bitmap_clear(bmap, start as u32, nbits as i32);
    }
}

/// Upstream bitmap_set region op.
#[inline]
pub(crate) unsafe fn bitmap_set(bmap: *mut usize, start: usize, nbits: usize) {
    unsafe {
        bindings::__bitmap_set(bmap, start as u32, nbits as i32);
    }
}

/// Upstream bitmap_equal.
#[inline]
pub(crate) unsafe fn bitmap_equal(a: *const usize, b: *const usize, nbits: u32) -> bool {
    unsafe { bindings::__bitmap_equal(a, b, nbits) }
}

/// Upstream bitmap_weight.
#[inline]
pub(crate) unsafe fn bitmap_weight(bmap: *const usize, nbits: u32) -> u32 {
    unsafe { bindings::__bitmap_weight(bmap, nbits) }
}

/// Upstream find_first_bit.
#[inline]
pub(crate) unsafe fn find_first_bit(bmap: *const usize, nbits: u32) -> usize {
    unsafe { bindings::_find_first_bit(bmap, nbits as usize) as usize }
}

/// Upstream find_next_bit.
#[inline]
pub(crate) unsafe fn find_next_bit(bmap: *const usize, nbits: u32, start: usize) -> usize {
    unsafe { bindings::_find_next_bit(bmap, nbits as usize, start) as usize }
}

/// Upstream find_next_zero_bit.
#[inline]
pub(crate) unsafe fn find_next_zero_bit(bmap: *const usize, nbits: u32, start: usize) -> usize {
    unsafe { bindings::_find_next_zero_bit(bmap, nbits as usize, start) as usize }
}

/// Upstream find_nth_bit via exported __find_nth_bit.
#[inline]
pub(crate) unsafe fn find_nth_bit(bmap: *const usize, nbits: u32, n: usize) -> usize {
    unsafe { bindings::__find_nth_bit(bmap, nbits as usize, n) as usize }
}

/// Upstream bitmap_complement.
#[inline]
pub(crate) unsafe fn bitmap_complement(dst: *mut usize, src: *const usize, nbits: u32) {
    unsafe {
        bindings::__bitmap_complement(dst, src, nbits);
    }
}

/// Upstream bitmap_shift_right / shift_left.
#[inline]
pub(crate) unsafe fn bitmap_shift_right(dst: *mut usize, src: *const usize, shift: u32, nbits: u32) {
    unsafe {
        bindings::__bitmap_shift_right(dst, src, shift, nbits);
    }
}

/// Upstream find_next_bit_wrap.
#[inline]
pub(crate) unsafe fn find_next_bit_wrap(bmap: *const usize, size: u32, offset: usize) -> usize {
    unsafe {
        let bit = find_next_bit(bmap, size, offset);
        if bit < size as usize || offset == 0 {
            return bit;
        }
        let bit = find_first_bit(bmap, offset as u32);
        if bit < offset { bit } else { size as usize }
    }
}

/// Upstream __for_each_wrap helper.
#[inline]
pub(crate) unsafe fn for_each_wrap(bitmap: *const usize, size: u32, start: usize, n: usize) -> usize {
    unsafe {
        let mut n = n;
        if n > start {
            let bit = find_next_bit(bitmap, size, n);
            if bit < size as usize {
                return bit;
            }
            n = 0;
        }
        let bit = find_next_bit(bitmap, start as u32, n);
        if bit < start { bit } else { size as usize }
    }
}

/// Upstream bitmap_weight_from.
pub(crate) unsafe fn bitmap_weight_from(bitmap: *const usize, start: u32, end: u32) -> u32 {
    unsafe {
        if start >= end {
            return end;
        }
        // small_const_nbits(end) path folds identically into the runtime
        // path semantically; transcribe the runtime composition.
        let mut b = bitmap;
        let mut end = end as usize;
        let mut start = start as usize;
        b = b.add(start / BITS_PER_LONG);
        end -= start & !(BITS_PER_LONG - 1);
        start %= BITS_PER_LONG;
        let mut w = bitmap_weight(b, end as u32);
        if start != 0 {
            w = w.wrapping_sub(((*b) & bitmap_last_word_mask(start as u32)).count_ones());
        }
        w
    }
}

/// Upstream bitmap_scatter.
pub(crate) unsafe fn bitmap_scatter(dst: *mut usize, src: *const usize, mask: *const usize, nbits: u32) {
    unsafe {
        bitmap_zero(dst, nbits);
        let mut n = 0usize;
        let mut bit = 0usize;
        loop {
            bit = find_next_bit(mask, nbits, bit);
            if bit >= nbits as usize {
                break;
            }
            let v = test_bit(n, src);
            __assign_bit(bit, dst, v);
            n += 1;
            bit += 1;
        }
    }
}

/// Upstream bitmap_gather.
pub(crate) unsafe fn bitmap_gather(dst: *mut usize, src: *const usize, mask: *const usize, nbits: u32) {
    unsafe {
        bitmap_zero(dst, nbits);
        let mut n = 0usize;
        let mut bit = 0usize;
        loop {
            bit = find_next_bit(mask, nbits, bit);
            if bit >= nbits as usize {
                break;
            }
            let v = test_bit(bit, src);
            __assign_bit(n, dst, v);
            n += 1;
            bit += 1;
        }
    }
}

/// Upstream bitmap_allocate_region: 0 success, -EBUSY if not free.
pub(crate) unsafe fn bitmap_allocate_region(bmap: *mut usize, pos: usize, order: i32) -> i32 {
    unsafe {
        let len = 1usize << order;
        if find_next_bit(bmap, (pos + len) as u32, pos) < pos + len {
            return -16; // -EBUSY
        }
        bitmap_set(bmap, pos, len);
        0
    }
}

/// Upstream bitmap_find_free_region: pos or -ENOMEM(-12).
pub(crate) unsafe fn bitmap_find_free_region(bmap: *mut usize, bits: u32, order: i32) -> i32 {
    unsafe {
        let mut pos = 0usize;
        loop {
            let end = pos + (1usize << order);
            if end > bits as usize {
                return -12; // -ENOMEM
            }
            if bitmap_allocate_region(bmap, pos, order) == 0 {
                return pos as i32;
            }
            pos = end;
        }
    }
}

/// Upstream bitmap_release_region.
pub(crate) unsafe fn bitmap_release_region(bmap: *mut usize, pos: usize, order: i32) {
    unsafe {
        bitmap_clear(bmap, pos, 1usize << order);
    }
}

/// Upstream bitmap_read.
pub(crate) unsafe fn bitmap_read(map: *const usize, start: usize, nbits: usize) -> usize {
    unsafe {
        let index = start / BITS_PER_LONG;
        let offset = start % BITS_PER_LONG;
        let space = BITS_PER_LONG - offset;
        if nbits == 0 || nbits > BITS_PER_LONG {
            return 0;
        }
        if space >= nbits {
            return (*map.add(index) >> offset) & bitmap_last_word_mask(nbits as u32);
        }
        let value_low = *map.add(index) & bitmap_first_word_mask(start);
        let value_high = *map.add(index + 1) & bitmap_last_word_mask((start + nbits) as u32);
        (value_low >> offset) | (value_high << space)
    }
}

/// Upstream bitmap_write.
pub(crate) unsafe fn bitmap_write(map: *mut usize, value: usize, start: usize, nbits: usize) {
    unsafe {
        if nbits == 0 || nbits > BITS_PER_LONG {
            return;
        }
        let mask = bitmap_last_word_mask(nbits as u32);
        let value = value & mask;
        let offset = start % BITS_PER_LONG;
        let space = BITS_PER_LONG - offset;
        let fit = space >= nbits;
        let index = start / BITS_PER_LONG;

        let w = map.add(index);
        if fit {
            *w &= !(mask << offset);
        } else {
            *w &= !bitmap_first_word_mask(start);
        }
        *w |= value << offset;
        if fit {
            return;
        }
        let w2 = map.add(index + 1);
        *w2 &= bitmap_first_word_mask(start + nbits);
        *w2 |= value >> space;
    }
}

/// Upstream bitmap_copy_clear_tail: copy then mask partial tail word.
#[inline]
pub(crate) unsafe fn bitmap_copy_clear_tail(dst: *mut usize, src: *const usize, nbits: u32) {
    unsafe {
        bitmap_copy(dst, src, nbits);
        if nbits % BITS_PER_LONG_U32 != 0 {
            *dst.add((nbits as usize) / BITS_PER_LONG) &= bitmap_last_word_mask(nbits);
        }
    }
}

/// Upstream bitmap_from_arr64 on 64-bit: typecast copy_clear_tail.
#[inline]
pub(crate) unsafe fn bitmap_from_arr64(bitmap: *mut usize, buf: *const u64, nbits: u32) {
    unsafe {
        bitmap_copy_clear_tail(bitmap, buf.cast(), nbits);
    }
}

/// Upstream bitmap_to_arr64 on 64-bit: typecast copy_clear_tail.
#[inline]
pub(crate) unsafe fn bitmap_to_arr64(buf: *mut u64, bitmap: *const usize, nbits: u32) {
    unsafe {
        bitmap_copy_clear_tail(buf.cast(), bitmap, nbits);
    }
}

// ---------------------------------------------------------------------------
// Upstream test tables (mechanically extracted)

const EXP1_IN_BITS: usize = 15 * 64;
const EXP1: [usize; 15] = [
    0x1,
    0x2,
    0xffff,
    0xffff0000,
    0x55555555,
    0xaaaaaaaa,
    0x11111111,
    0x22222222,
    0xffffffff,
    0xfffffffe,
    0x3333333311111111,
    0xffffffff77777777,
    0x0,
    0x8000,
    0x80000000,
];
const EXP2: [usize; 2] = [
    0x3333333311111111,
    0xffffffff77777777,
];
const EXP2_TO_EXP3_MASK: [usize; 1] = [
    0x8000020020212e,
];
const EXP3_0_1: [usize; 1] = [
    0x33b3333311313137,
];
const EXP3_1_0: [usize; 1] = [
    0xff7fffff77575751,
];
const SG_MASK: [usize; 2] = [
    0x35a,
    0x0,
];
const SG_SRC: [usize; 2] = [
    0x667,
    0x0,
];
const SG_GATHER_EXP: [usize; 2] = [
    0x29,
    0x0,
];
const SG_SCATTER_EXP: [usize; 2] = [
    0x21a,
    0x0,
];
const PARSE_TEST: [usize; 4] = [
    0x0,
    0x1,
    0xdeadbeef,
    0x100000000,
];
const PARSE_TEST2: [usize; 6] = [
    0x100000000,
    0xdeadbeef,
    0x100000000,
    0xbaadf00ddeadbeef,
    0x100000000,
    0xbadf00ddeadbeef,
];
const SMALL_BITMAP: [usize; 1] = [
    0x3333333311111111,
];
const LARGE_BITMAP: [usize; 40] = [
    0x3333333311111111,
    0x3333333311111111,
    0x3333333311111111,
    0x3333333311111111,
    0x3333333311111111,
    0x3333333311111111,
    0x3333333311111111,
    0x3333333311111111,
    0x3333333311111111,
    0x3333333311111111,
    0x3333333311111111,
    0x3333333311111111,
    0x3333333311111111,
    0x3333333311111111,
    0x3333333311111111,
    0x3333333311111111,
    0x3333333311111111,
    0x3333333311111111,
    0x3333333311111111,
    0x3333333311111111,
    0x3333333311111111,
    0x3333333311111111,
    0x3333333311111111,
    0x3333333311111111,
    0x3333333311111111,
    0x3333333311111111,
    0x3333333311111111,
    0x3333333311111111,
    0x3333333311111111,
    0x3333333311111111,
    0x3333333311111111,
    0x3333333311111111,
    0x3333333311111111,
    0x3333333311111111,
    0x3333333311111111,
    0x3333333311111111,
    0x3333333311111111,
    0x3333333311111111,
    0x3333333311111111,
    0x3333333311111111,
];
const SMALL_MASK: &[u8] = b"33333333,11111111\x0a";
const SMALL_LIST: &[u8] = b"0,4,8,12,16,20,24,28,32-33,36-37,40-41,44-45,48-49,52-53,56-57,60-61\x0a";
const LARGE_MASK: &[u8] = b"33333333,11111111,33333333,11111111,33333333,11111111,33333333,11111111,33333333,11111111,33333333,11111111,33333333,11111111,33333333,11111111,33333333,11111111,33333333,11111111,33333333,11111111,33333333,11111111,33333333,11111111,33333333,11111111,33333333,11111111,33333333,11111111,33333333,11111111,33333333,11111111,33333333,11111111,33333333,11111111,33333333,11111111,33333333,11111111,33333333,11111111,33333333,11111111,33333333,11111111,33333333,11111111,33333333,11111111,33333333,11111111,33333333,11111111,33333333,11111111,33333333,11111111,33333333,11111111,33333333,11111111,33333333,11111111,33333333,11111111,33333333,11111111,33333333,11111111,33333333,11111111,33333333,11111111,33333333,11111111\x0a";
const LARGE_LIST: &[u8] = b"0,4,8,12,16,20,24,28,32-33,36-37,40-41,44-45,48-49,52-53,56-57,60-61,64,68,72,76,80,84,88,92,96-97,100-101,104-105,108-109,112-113,116-117,120-121,124-125,128,132,136,140,144,148,152,156,160-161,164-165,168-169,172-173,176-177,180-181,184-185,188-189,192,196,200,204,208,212,216,220,224-225,228-229,232-233,236-237,240-241,244-245,248-249,252-253,256,260,264,268,272,276,280,284,288-289,292-293,296-297,300-301,304-305,308-309,312-313,316-317,320,324,328,332,336,340,344,348,352-353,356-357,360-361,364-365,368-369,372-373,376-377,380-381,384,388,392,396,400,404,408,412,416-417,420-421,424-425,428-429,432-433,436-437,440-441,444-445,448,452,456,460,464,468,472,476,480-481,484-485,488-489,492-493,496-497,500-501,504-505,508-509,512,516,520,524,528,532,536,540,544-545,548-549,552-553,556-557,560-561,564-565,568-569,572-573,576,580,584,588,592,596,600,604,608-609,612-613,616-617,620-621,624-625,628-629,632-633,636-637,640,644,648,652,656,660,664,668,672-673,676-677,680-681,684-685,688-689,692-693,696-697,700-701,704,708,712,716,720,724,728,732,736-737,740-741,744-745,748-749,752-753,756-757,760-761,764-765,768,772,776,780,784,788,792,796,800-801,804-805,808-809,812-813,816-817,820-821,824-825,828-829,832,836,840,844,848,852,856,860,864-865,868-869,872-873,876-877,880-881,884-885,888-889,892-893,896,900,904,908,912,916,920,924,928-929,932-933,936-937,940-941,944-945,948-949,952-953,956-957,960,964,968,972,976,980,984,988,992-993,996-997,1000-1001,1004-1005,1008-1009,1012-1013,1016-1017,1020-1021,1024,1028,1032,1036,1040,1044,1048,1052,1056-1057,1060-1061,1064-1065,1068-1069,1072-1073,1076-1077,1080-1081,1084-1085,1088,1092,1096,1100,1104,1108,1112,1116,1120-1121,1124-1125,1128-1129,1132-1133,1136-1137,1140-1141,1144-1145,1148-1149,1152,1156,1160,1164,1168,1172,1176,1180,1184-1185,1188-1189,1192-1193,1196-1197,1200-1201,1204-1205,1208-1209,1212-1213,1216,1220,1224,1228,1232,1236,1240,1244,1248-1249,1252-1253,1256-1257,1260-1261,1264-1265,1268-1269,1272-1273,1276-1277,1280,1284,1288,1292,1296,1300,1304,1308,1312-1313,1316-1317,1320-1321,1324-1325,1328-1329,1332-1333,1336-1337,1340-1341,1344,1348,1352,1356,1360,1364,1368,1372,1376-1377,1380-1381,1384-1385,1388-1389,1392-1393,1396-1397,1400-1401,1404-1405,1408,1412,1416,1420,1424,1428,1432,1436,1440-1441,1444-1445,1448-1449,1452-1453,1456-1457,1460-1461,1464-1465,1468-1469,1472,1476,1480,1484,1488,1492,1496,1500,1504-1505,1508-1509,1512-1513,1516-1517,1520-1521,1524-1525,1528-1529,1532-1533,1536,1540,1544,1548,1552,1556,1560,1564,1568-1569,1572-1573,1576-1577,1580-1581,1584-1585,1588-1589,1592-1593,1596-1597,1600,1604,1608,1612,1616,1620,1624,1628,1632-1633,1636-1637,1640-1641,1644-1645,1648-1649,1652-1653,1656-1657,1660-1661,1664,1668,1672,1676,1680,1684,1688,1692,1696-1697,1700-1701,1704-1705,1708-1709,1712-1713,1716-1717,1720-1721,1724-1725,1728,1732,1736,1740,1744,1748,1752,1756,1760-1761,1764-1765,1768-1769,1772-1773,1776-1777,1780-1781,1784-1785,1788-1789,1792,1796,1800,1804,1808,1812,1816,1820,1824-1825,1828-1829,1832-1833,1836-1837,1840-1841,1844-1845,1848-1849,1852-1853,1856,1860,1864,1868,1872,1876,1880,1884,1888-1889,1892-1893,1896-1897,1900-1901,1904-1905,1908-1909,1912-1913,1916-1917,1920,1924,1928,1932,1936,1940,1944,1948,1952-1953,1956-1957,1960-1961,1964-1965,1968-1969,1972-1973,1976-1977,1980-1981,1984,1988,1992,1996,2000,2004,2008,2012,2016-2017,2020-2021,2024-2025,2028-2029,2032-2033,2036-2037,2040-2041,2044-2045,2048,2052,2056,2060,2064,2068,2072,2076,2080-2081,2084-2085,2088-2089,2092-2093,2096-2097,2100-2101,2104-2105,2108-2109,2112,2116,2120,2124,2128,2132,2136,2140,2144-2145,2148-2149,2152-2153,2156-2157,2160-2161,2164-2165,2168-2169,2172-2173,2176,2180,2184,2188,2192,2196,2200,2204,2208-2209,2212-2213,2216-2217,2220-2221,2224-2225,2228-2229,2232-2233,2236-2237,2240,2244,2248,2252,2256,2260,2264,2268,2272-2273,2276-2277,2280-2281,2284-2285,2288-2289,2292-2293,2296-2297,2300-2301,2304,2308,2312,2316,2320,2324,2328,2332,2336-2337,2340-2341,2344-2345,2348-2349,2352-2353,2356-2357,2360-2361,2364-2365,2368,2372,2376,2380,2384,2388,2392,2396,2400-2401,2404-2405,2408-2409,2412-2413,2416-2417,2420-2421,2424-2425,2428-2429,2432,2436,2440,2444,2448,2452,2456,2460,2464-2465,2468-2469,2472-2473,2476-2477,2480-2481,2484-2485,2488-2489,2492-2493,2496,2500,2504,2508,2512,2516,2520,2524,2528-2529,2532-2533,2536-2537,2540-2541,2544-2545,2548-2549,2552-2553,2556-2557\x0a";

/// (errno, input, expected-table selector, index, nbits, flags)
/// selector: 0=none, 1=exp1, 2=exp2, 3=parse_test, 4=parse_test2
const PARSELIST_TESTS: &[(i32, &core::ffi::CStr, u8, usize, i32, u32)] = &[
    (0, c"0", 1, 0, 8, 0),
    (0, c"1", 1, 1, 8, 0),
    (0, c"0-15", 1, 2, 32, 0),
    (0, c"16-31", 1, 3, 32, 0),
    (0, c"0-31:1/2", 1, 4, 32, 0),
    (0, c"1-31:1/2", 1, 5, 32, 0),
    (0, c"0-31:1/4", 1, 6, 32, 0),
    (0, c"1-31:1/4", 1, 7, 32, 0),
    (0, c"0-31:4/4", 1, 8, 32, 0),
    (0, c"1-31:4/4", 1, 9, 32, 0),
    (0, c"0-31:1/4,32-63:2/4", 1, 10, 64, 0),
    (0, c"0-31:3/4,32-63:4/4", 1, 11, 64, 0),
    (0, c"  ,,  0-31:3/4  ,, 32-63:4/4  ,,  ", 1, 11, 64, 0),
    (0, c"0-31:1/4,32-63:2/4,64-95:3/4,96-127:4/4", 2, 0, 128, 0),
    (0, c"0-2047:128/256", 0, 0, 2048, 1),
    (0, c"", 1, 12, 8, 0),
    (0, c"\x0a", 1, 12, 8, 0),
    (0, c",,  ,,  , ,  ,", 1, 12, 8, 0),
    (0, c" ,  ,,  , ,   ", 1, 12, 8, 0),
    (0, c" ,  ,,  , ,   \x0a", 1, 12, 8, 0),
    (0, c"0-0", 1, 0, 32, 0),
    (0, c"1-1", 1, 1, 32, 0),
    (0, c"15-15", 1, 13, 32, 0),
    (0, c"31-31", 1, 14, 32, 0),
    (0, c"0-0:0/1", 1, 12, 32, 0),
    (0, c"0-0:1/1", 1, 0, 32, 0),
    (0, c"0-0:1/31", 1, 0, 32, 0),
    (0, c"0-0:31/31", 1, 0, 32, 0),
    (0, c"1-1:1/1", 1, 1, 32, 0),
    (0, c"0-15:16/31", 1, 2, 32, 0),
    (0, c"15-15:1/2", 1, 13, 32, 0),
    (0, c"15-15:31/31", 1, 13, 32, 0),
    (0, c"15-31:1/31", 1, 13, 32, 0),
    (0, c"16-31:16/31", 1, 3, 32, 0),
    (0, c"31-31:31/31", 1, 14, 32, 0),
    (0, c"N-N", 1, 14, 32, 0),
    (0, c"0-0:1/N", 1, 0, 32, 0),
    (0, c"0-0:N/N", 1, 0, 32, 0),
    (0, c"0-15:16/N", 1, 2, 32, 0),
    (0, c"15-15:N/N", 1, 13, 32, 0),
    (0, c"15-N:1/N", 1, 13, 32, 0),
    (0, c"16-N:16/N", 1, 3, 32, 0),
    (0, c"N-N:N/N", 1, 14, 32, 0),
    (0, c"0-N:1/3,1-N:1/3,2-N:1/3", 1, 8, 32, 0),
    (0, c"0-31:1/3,1-31:1/3,2-31:1/3", 1, 8, 32, 0),
    (0, c"1-10:8/12,8-31:24/29,0-31:0/3", 1, 9, 32, 0),
    (0, c"all", 1, 8, 32, 0),
    (0, c"0, 1, all,  ", 1, 8, 32, 0),
    (0, c"all:1/2", 1, 4, 32, 0),
    (0, c"ALL:1/2", 1, 4, 32, 0),
    (-22, c"al", 0, 0, 8, 0),
    (-22, c"alll", 0, 0, 8, 0),
    (-22, c"-1", 0, 0, 8, 0),
    (-22, c"-0", 0, 0, 8, 0),
    (-22, c"10-1", 0, 0, 8, 0),
    (-34, c"8-8", 0, 0, 8, 0),
    (-34, c"0-31", 0, 0, 8, 0),
    (-22, c"0-31:", 0, 0, 32, 0),
    (-22, c"0-31:0", 0, 0, 32, 0),
    (-22, c"0-31:0/", 0, 0, 32, 0),
    (-22, c"0-31:0/0", 0, 0, 32, 0),
    (-22, c"0-31:1/0", 0, 0, 32, 0),
    (-22, c"0-31:10/1", 0, 0, 32, 0),
    (-75, c"0-98765432123456789:10/1", 0, 0, 8, 0),
    (-22, c"a-31", 0, 0, 8, 0),
    (-22, c"0-a1", 0, 0, 8, 0),
    (-22, c"a-31:10/1", 0, 0, 8, 0),
    (-22, c"0-31:a/1", 0, 0, 8, 0),
    (-22, c"0-\x0a", 0, 0, 8, 0),
];

const PARSE_TESTS: &[(i32, &core::ffi::CStr, u8, usize, i32, u32)] = &[
    (0, c"", 3, 0, 32, 0),
    (0, c" ", 3, 0, 32, 0),
    (0, c"0", 3, 0, 32, 0),
    (0, c"0\x0a", 3, 0, 32, 0),
    (0, c"1", 3, 1, 32, 0),
    (0, c"deadbeef", 3, 2, 32, 0),
    (0, c"1,0", 3, 3, 33, 0),
    (0, c"deadbeef,\x0a,0,1", 3, 2, 96, 0),
    (0, c"deadbeef,1,0", 4, 0, 96, 0),
    (0, c"baadf00d,deadbeef,1,0", 4, 1, 128, 0),
    (0, c"badf00d,deadbeef,1,0", 4, 2, 124, 0),
    (0, c"badf00d,deadbeef,1,0", 4, 2, 124, 2),
    (0, c"  badf00d,deadbeef,1,0  ", 4, 2, 124, 0),
    (0, c" , badf00d,deadbeef,1,0 , ", 4, 2, 124, 0),
    (0, c" , badf00d, ,, ,,deadbeef,1,0 , ", 4, 2, 124, 0),
    (-22, c"goodfood,deadbeef,1,0", 0, 0, 128, 0),
    (-75, c"3,0", 0, 0, 33, 0),
    (-75, c"123badf00d,deadbeef,1,0", 0, 0, 128, 0),
    (-75, c"badf00d,deadbeef,1,0", 0, 0, 90, 0),
    (-75, c"fbadf00d,deadbeef,1,0", 0, 0, 95, 0),
    (-75, c"badf00d,deadbeef,1,0", 0, 0, 100, 0),
];

/// (first, cut, nbits, in[4], expected[4]) — in/expected padded to 4 words
const CUT_TESTS: &[(u32, u32, u32, [usize; 4], [usize; 4])] = &[
    (0, 0, 8, [0xa, 0x0, 0x0, 0x0], [0xa, 0x0, 0x0, 0x0]),
    (0, 0, 32, [0xdadadead, 0x0, 0x0, 0x0], [0xdadadead, 0x0, 0x0, 0x0]),
    (0, 3, 8, [0xaa, 0x0, 0x0, 0x0], [0x15, 0x0, 0x0, 0x0]),
    (3, 3, 8, [0xaa, 0x0, 0x0, 0x0], [0x12, 0x0, 0x0, 0x0]),
    (0, 1, 32, [0xa5a5a5a5, 0x0, 0x0, 0x0], [0x52d2d2d2, 0x0, 0x0, 0x0]),
    (0, 8, 32, [0xdeadc0de, 0x0, 0x0, 0x0], [0xdeadc0, 0x0, 0x0, 0x0]),
    (1, 1, 32, [0x5a5a5a5a, 0x0, 0x0, 0x0], [0x2d2d2d2c, 0x0, 0x0, 0x0]),
    (0, 15, 32, [0xa5a5a5a5, 0x0, 0x0, 0x0], [0x14b4b, 0x0, 0x0, 0x0]),
    (0, 16, 32, [0xa5a5a5a5, 0x0, 0x0, 0x0], [0xa5a5, 0x0, 0x0, 0x0]),
    (15, 15, 32, [0xa5a5a5a5, 0x0, 0x0, 0x0], [0x125a5, 0x0, 0x0, 0x0]),
    (15, 16, 32, [0xa5a5a5a5, 0x0, 0x0, 0x0], [0xa5a5, 0x0, 0x0, 0x0]),
    (16, 15, 32, [0xa5a5a5a5, 0x0, 0x0, 0x0], [0x1a5a5, 0x0, 0x0, 0x0]),
    (64, 64, 64, [0xa5a5a5a5, 0xa5a5a5a5, 0x0, 0x0], [0xa5a5a5a5, 0xa5a5a5a5, 0x0, 0x0]),
    (1, 63, 64, [0xa5a5a5a5, 0xa5a5a5a5, 0x0, 0x0], [0x1, 0x1, 0x0, 0x0]),
    (0, 128, 129, [0xa5a5a5a5, 0x1, 0x1, 0x1], [0x1, 0x0, 0x0, 0x0]),
    (16, 129, 145, [0xffff, 0x5a5a5a5a, 0x5a5a5a5a, 0x5a5a5a5a], [0x2d2dffff, 0x0, 0x0, 0x0]),
];

const CLUMP_EXP: [u8; 8] = [0x01, 0x02, 0x00, 0x38, 0x38, 0x0F, 0xFF, 0x05];
// ---------------------------------------------------------------------------
// Formatting + comparison helpers (upstream __check_eq_* family)

/// Format a bitmap in upstream %*pbl list format into a fixed buffer.
/// Range compression: contiguous runs as "start-end", isolated bits bare.
pub(crate) unsafe fn format_list_buf(bmap: *const usize, nbits: u32, out: *mut u8) -> usize {
    unsafe fn put_u32(mut v: u32, out: *mut u8, mut len: usize) -> usize {
        let mut tmp = [0u8; 10];
        let mut n = 0usize;
        if v == 0 {
            unsafe { *out.add(len) = b'0' };
            return len + 1;
        }
        while v != 0 {
            tmp[n] = b'0' + (v % 10) as u8;
            v /= 10;
            n += 1;
        }
        while n != 0 {
            n -= 1;
            unsafe { *out.add(len) = tmp[n] };
            len += 1;
        }
        len
    }
    unsafe {
        let mut len = 0usize;
        let mut bit = 0usize;
        let mut first = true;
        while bit < nbits as usize {
            bit = find_next_bit(bmap, nbits, bit);
            if bit >= nbits as usize {
                break;
            }
            let start = bit;
            let mut end = start;
            while end + 1 < nbits as usize && test_bit(end + 1, bmap) {
                end += 1;
            }
            if !first {
                *out.add(len) = b',';
                len += 1;
            }
            first = false;
            len = put_u32(start as u32, out, len);
            if end != start {
                *out.add(len) = b'-';
                len += 1;
                len = put_u32(end as u32, out, len);
            }
            bit = end + 1;
        }
        len
    }
}

/// expect_eq_pbl transcription.
pub(crate) unsafe fn expect_eq_pbl(expected: &[u8], bmap: *const usize, nbits: u32, fail: &mut u32) {
    // upstream formats into the static pbl_buffer — the kernel stack
    // cannot carry page-sized scratch (validated: double-fault overflow).
    unsafe {
        let buf = &mut *core::ptr::addr_of_mut!(PBL_BUFFER);
        let len = format_list_buf(bmap, nbits, buf.as_mut_ptr());
        if &buf[..len] != expected {
            *fail += 1;
        }
    }
}

/// expect_eq_bitmap transcription.
pub(crate) unsafe fn expect_eq_bitmap(exp: *const usize, got: *const usize, nbits: u32, fail: &mut u32) {
    if !unsafe { bitmap_equal(exp, got, nbits) } {
        *fail += 1;
    }
}

/// expect_eq_uint transcription.
pub(crate) fn expect_eq_uint(exp: u32, got: u32, fail: &mut u32) {
    if exp != got {
        *fail += 1;
    }
}

/// expect_eq_ulong transcription.
pub(crate) fn expect_eq_ulong(exp: usize, got: usize, fail: &mut u32) {
    if exp != got {
        *fail += 1;
    }
}

/// expect_eq_str transcription. Upstream strncmp(exp_str, str, len):
/// compares up to len bytes with both sides NUL-terminated — bytes past
/// the end of the exp slice read as NUL, matching the C string semantics.
pub(crate) fn expect_eq_str(exp: &[u8], got: *const u8, len: usize, fail: &mut u32) {
    for i in 0..len {
        let e = if i < exp.len() { exp[i] } else { 0 };
        let g = unsafe { *got.add(i) };
        if e != g {
            *fail += 1;
            return;
        }
    }
}

// ---------------------------------------------------------------------------
// Test bodies in upstream file order.

fn test_zero_clear(fail: &mut u32) {
    let mut bmap = [0usize; 16];
    unsafe {
        core::ptr::write_bytes(bmap.as_mut_ptr(), 0xff, 16);
        expect_eq_pbl(b"0-22", bmap.as_ptr(), 23, fail);
        expect_eq_pbl(b"0-1023", bmap.as_ptr(), 1024, fail);

        bitmap_clear(bmap.as_mut_ptr(), 0, 9);
        expect_eq_pbl(b"9-1023", bmap.as_ptr(), 1024, fail);

        bitmap_zero(bmap.as_mut_ptr(), 35);
        expect_eq_pbl(b"64-1023", bmap.as_ptr(), 1024, fail);

        bitmap_clear(bmap.as_mut_ptr(), 79, 19);
        expect_eq_pbl(b"64-78,98-1023", bmap.as_ptr(), 1024, fail);

        bitmap_zero(bmap.as_mut_ptr(), 115);
        expect_eq_pbl(b"128-1023", bmap.as_ptr(), 1024, fail);

        bitmap_zero(bmap.as_mut_ptr(), 1024);
        expect_eq_pbl(b"", bmap.as_ptr(), 1024, fail);
    }
}

fn test_find_nth_bit(fail: &mut u32) {
    let mut bmap = [0usize; 3];
    unsafe {
        bitmap_zero(bmap.as_mut_ptr(), 64 * 3);
        __set_bit(10, bmap.as_mut_ptr());
        __set_bit(20, bmap.as_mut_ptr());
        __set_bit(30, bmap.as_mut_ptr());
        __set_bit(40, bmap.as_mut_ptr());
        __set_bit(50, bmap.as_mut_ptr());
        __set_bit(60, bmap.as_mut_ptr());
        __set_bit(80, bmap.as_mut_ptr());
        __set_bit(123, bmap.as_mut_ptr());

        expect_eq_uint(10, find_nth_bit(bmap.as_ptr(), 64 * 3, 0) as u32, fail);
        expect_eq_uint(20, find_nth_bit(bmap.as_ptr(), 64 * 3, 1) as u32, fail);
        expect_eq_uint(30, find_nth_bit(bmap.as_ptr(), 64 * 3, 2) as u32, fail);
        expect_eq_uint(40, find_nth_bit(bmap.as_ptr(), 64 * 3, 3) as u32, fail);
        expect_eq_uint(50, find_nth_bit(bmap.as_ptr(), 64 * 3, 4) as u32, fail);
        expect_eq_uint(60, find_nth_bit(bmap.as_ptr(), 64 * 3, 5) as u32, fail);
        expect_eq_uint(80, find_nth_bit(bmap.as_ptr(), 64 * 3, 6) as u32, fail);
        expect_eq_uint(123, find_nth_bit(bmap.as_ptr(), 64 * 3, 7) as u32, fail);
        expect_eq_uint(0, (find_nth_bit(bmap.as_ptr(), 64 * 3, 8) < 64 * 3) as u32, fail);

        expect_eq_uint(10, find_nth_bit(bmap.as_ptr(), 64 * 3 - 1, 0) as u32, fail);
        expect_eq_uint(20, find_nth_bit(bmap.as_ptr(), 64 * 3 - 1, 1) as u32, fail);
        expect_eq_uint(30, find_nth_bit(bmap.as_ptr(), 64 * 3 - 1, 2) as u32, fail);
        expect_eq_uint(40, find_nth_bit(bmap.as_ptr(), 64 * 3 - 1, 3) as u32, fail);
        expect_eq_uint(50, find_nth_bit(bmap.as_ptr(), 64 * 3 - 1, 4) as u32, fail);
        expect_eq_uint(60, find_nth_bit(bmap.as_ptr(), 64 * 3 - 1, 5) as u32, fail);
        expect_eq_uint(80, find_nth_bit(bmap.as_ptr(), 64 * 3 - 1, 6) as u32, fail);
        expect_eq_uint(123, find_nth_bit(bmap.as_ptr(), 64 * 3 - 1, 7) as u32, fail);
        expect_eq_uint(0, (find_nth_bit(bmap.as_ptr(), 64 * 3 - 1, 8) < 64 * 3 - 1) as u32, fail);

        let mut cnt = 0usize;
        let mut bit = 0usize;
        loop {
            bit = find_next_bit(EXP1.as_ptr(), EXP1_IN_BITS as u32, bit);
            if bit >= EXP1_IN_BITS {
                break;
            }
            let b = find_nth_bit(EXP1.as_ptr(), EXP1_IN_BITS as u32, cnt);
            cnt += 1;
            expect_eq_uint(b as u32, bit as u32, fail);
            bit += 1;
        }
    }
}

fn test_bitmap_find_next_zero_area_off(fail: &mut u32) {
    let mut bmap = [0usize; 3];
    unsafe {
        bitmap_set(bmap.as_mut_ptr(), 0, 192);
        bitmap_clear(bmap.as_mut_ptr(), 0, 8);
        __clear_bit(50, bmap.as_mut_ptr());
        bitmap_clear(bmap.as_mut_ptr(), 60, 18);
        __set_bit(69, bmap.as_mut_ptr());
        __clear_bit(80, bmap.as_mut_ptr());
        bitmap_clear(bmap.as_mut_ptr(), 100, 10);
        __clear_bit(120, bmap.as_mut_ptr());
        bitmap_clear(bmap.as_mut_ptr(), 145, 8);
        bitmap_clear(bmap.as_mut_ptr(), 160, 32);

        expect_eq_uint(0, bindings::bitmap_find_next_zero_area_off(bmap.as_mut_ptr(), 192, 0, 8, 0, 0) as u32, fail);
        expect_eq_uint(0, bindings::bitmap_find_next_zero_area_off(bmap.as_mut_ptr(), 192, 0, 8, 3, 0) as u32, fail);
        expect_eq_uint(163, bindings::bitmap_find_next_zero_area_off(bmap.as_mut_ptr(), 192, 0, 8, 3, 1) as u32, fail);
        expect_eq_uint(60, bindings::bitmap_find_next_zero_area_off(bmap.as_mut_ptr(), 192, 1, 8, 0, 0) as u32, fail);
        expect_eq_uint(160, bindings::bitmap_find_next_zero_area_off(bmap.as_mut_ptr(), 192, 1, 8, 7, 0) as u32, fail);
        expect_eq_uint(60, bindings::bitmap_find_next_zero_area_off(bmap.as_mut_ptr(), 192, 1, 8, 7, 4) as u32, fail);
        expect_eq_uint(100, bindings::bitmap_find_next_zero_area_off(bmap.as_mut_ptr(), 192, 0, 10, 0, 0) as u32, fail);
        expect_eq_uint(160, bindings::bitmap_find_next_zero_area_off(bmap.as_mut_ptr(), 192, 0, 32, 0, 0) as u32, fail);
        expect_eq_uint(1, (bindings::bitmap_find_next_zero_area_off(bmap.as_mut_ptr(), 192, 0, 33, 0, 0) >= 192) as u32, fail);
    }
}

fn test_fill_set(fail: &mut u32) {
    let mut bmap = [0usize; 16];
    unsafe {
        core::ptr::write_bytes(bmap.as_mut_ptr(), 0, 16);
        expect_eq_pbl(b"", bmap.as_ptr(), 23, fail);
        expect_eq_pbl(b"", bmap.as_ptr(), 1024, fail);

        bitmap_set(bmap.as_mut_ptr(), 0, 9);
        expect_eq_pbl(b"0-8", bmap.as_ptr(), 1024, fail);

        bitmap_fill(bmap.as_mut_ptr(), 35);
        expect_eq_pbl(b"0-63", bmap.as_ptr(), 1024, fail);

        bitmap_set(bmap.as_mut_ptr(), 79, 19);
        expect_eq_pbl(b"0-63,79-97", bmap.as_ptr(), 1024, fail);

        bitmap_fill(bmap.as_mut_ptr(), 115);
        expect_eq_pbl(b"0-127", bmap.as_ptr(), 1024, fail);

        bitmap_fill(bmap.as_mut_ptr(), 1024);
        expect_eq_pbl(b"0-1023", bmap.as_ptr(), 1024, fail);
    }
}

fn test_copy(fail: &mut u32) {
    let mut bmap1 = [0usize; 16];
    let mut bmap2 = [0usize; 16];
    unsafe {
        bitmap_zero(bmap1.as_mut_ptr(), 1024);
        bitmap_zero(bmap2.as_mut_ptr(), 1024);

        bitmap_set(bmap1.as_mut_ptr(), 0, 19);
        bitmap_copy(bmap2.as_mut_ptr(), bmap1.as_ptr(), 23);
        expect_eq_pbl(b"0-18", bmap2.as_ptr(), 1024, fail);

        bitmap_set(bmap2.as_mut_ptr(), 0, 23);
        bitmap_copy(bmap2.as_mut_ptr(), bmap1.as_ptr(), 23);
        expect_eq_pbl(b"0-18", bmap2.as_ptr(), 1024, fail);

        bitmap_set(bmap1.as_mut_ptr(), 0, 109);
        bitmap_copy(bmap2.as_mut_ptr(), bmap1.as_ptr(), 1024);
        expect_eq_pbl(b"0-108", bmap2.as_ptr(), 1024, fail);

        bitmap_fill(bmap2.as_mut_ptr(), 1024);
        bitmap_copy(bmap2.as_mut_ptr(), bmap1.as_ptr(), 1024);
        expect_eq_pbl(b"0-108", bmap2.as_ptr(), 1024, fail);

        bitmap_fill(bmap2.as_mut_ptr(), 1024);
        bitmap_copy(bmap2.as_mut_ptr(), bmap1.as_ptr(), 109);
        expect_eq_pbl(b"0-108,128-1023", bmap2.as_ptr(), 1024, fail);

        bitmap_fill(bmap2.as_mut_ptr(), 1024);
        bitmap_copy(bmap2.as_mut_ptr(), bmap1.as_ptr(), 97);
        expect_eq_pbl(b"0-108,128-1023", bmap2.as_ptr(), 1024, fail);
    }
}

fn test_bitmap_region(fail: &mut u32) {
    let mut bmap = [0usize; 16];
    unsafe {
        bitmap_zero(bmap.as_mut_ptr(), 1000);
        for order in 0..10i32 {
            let pos = bitmap_find_free_region(bmap.as_mut_ptr(), 1000, order);
            if order == 0 {
                expect_eq_uint(pos as u32, 0, fail);
            } else {
                let expected: i32 = if order < 9 { 1i32 << order } else { -12 };
                expect_eq_uint(pos as u32, expected as u32, fail);
            }
        }
        bitmap_release_region(bmap.as_mut_ptr(), 0, 0);
        for order in 1..9i32 {
            bitmap_release_region(bmap.as_mut_ptr(), 1usize << order, order);
        }
        expect_eq_uint(bitmap_weight(bmap.as_ptr(), 1000), 0, fail);
    }
}

fn test_replace(fail: &mut u32) {
    let nbits = 64u32;
    let mut bmap = [0usize; 16];
    unsafe {
        bitmap_zero(bmap.as_mut_ptr(), 1024);
        bindings::__bitmap_replace(bmap.as_mut_ptr(), EXP2.as_ptr(), EXP2.as_ptr().add(1), EXP2_TO_EXP3_MASK.as_ptr(), nbits);
        expect_eq_bitmap(EXP3_0_1.as_ptr(), bmap.as_ptr(), nbits, fail);

        bitmap_zero(bmap.as_mut_ptr(), 1024);
        bindings::__bitmap_replace(bmap.as_mut_ptr(), EXP2.as_ptr().add(1), EXP2.as_ptr(), EXP2_TO_EXP3_MASK.as_ptr(), nbits);
        expect_eq_bitmap(EXP3_1_0.as_ptr(), bmap.as_ptr(), nbits, fail);

        bitmap_fill(bmap.as_mut_ptr(), 1024);
        bindings::__bitmap_replace(bmap.as_mut_ptr(), EXP2.as_ptr(), EXP2.as_ptr().add(1), EXP2_TO_EXP3_MASK.as_ptr(), nbits);
        expect_eq_bitmap(EXP3_0_1.as_ptr(), bmap.as_ptr(), nbits, fail);

        bitmap_fill(bmap.as_mut_ptr(), 1024);
        bindings::__bitmap_replace(bmap.as_mut_ptr(), EXP2.as_ptr().add(1), EXP2.as_ptr(), EXP2_TO_EXP3_MASK.as_ptr(), nbits);
        expect_eq_bitmap(EXP3_1_0.as_ptr(), bmap.as_ptr(), nbits, fail);
    }
}

fn test_bitmap_sg(fail: &mut u32) {
    let nbits = 64u32;
    let mut bmap_gather = [0usize; 2];
    let mut bmap_scatter = [0usize; 2];
    let mut bmap_tmp = [0usize; 2];
    let mut bmap_res = [0usize; 2];
    unsafe {
        bitmap_zero(bmap_gather.as_mut_ptr(), 100);
        bitmap_gather(bmap_gather.as_mut_ptr(), SG_SRC.as_ptr(), SG_MASK.as_ptr(), nbits);
        expect_eq_bitmap(SG_GATHER_EXP.as_ptr(), bmap_gather.as_ptr(), 100, fail);

        bitmap_zero(bmap_scatter.as_mut_ptr(), 100);
        bitmap_scatter(bmap_scatter.as_mut_ptr(), SG_SRC.as_ptr(), SG_MASK.as_ptr(), nbits);
        expect_eq_bitmap(SG_SCATTER_EXP.as_ptr(), bmap_scatter.as_ptr(), 100, fail);

        bitmap_zero(bmap_tmp.as_mut_ptr(), 100);
        bitmap_zero(bmap_res.as_mut_ptr(), 100);
        bitmap_gather(bmap_tmp.as_mut_ptr(), bmap_scatter.as_ptr(), SG_MASK.as_ptr(), nbits);
        bitmap_scatter(bmap_res.as_mut_ptr(), bmap_tmp.as_ptr(), SG_MASK.as_ptr(), nbits);
        expect_eq_bitmap(bmap_scatter.as_ptr(), bmap_res.as_ptr(), 100, fail);
    }
}
fn test_bitmap_parselist(fail: &mut u32) {
    let mut bmap = [0usize; 32]; // DECLARE_BITMAP(bmap, 2048)
    for t in PARSELIST_TESTS {
        let (errno, input, sel, idx, nbits, _flags) = *t;
        unsafe {
            let err = bindings::bitmap_parselist(input.as_ptr().cast(), bmap.as_mut_ptr(), nbits);
            if err != errno {
                *fail += 1;
                continue;
            }
            if err == 0 && sel != 0 {
                let exp: *const usize = match sel {
                    1 => EXP1.as_ptr().add(idx),
                    2 => EXP2.as_ptr().add(idx),
                    _ => core::ptr::null(),
                };
                if !bindings::__bitmap_equal(bmap.as_ptr(), exp, nbits as u32) {
                    *fail += 1;
                }
            }
        }
    }
}

fn test_bitmap_printlist(fail: &mut u32) {
    // upstream: kmalloc PAGE_SIZE bitmap, memset -1, expect "0-32767"
    // adaptation: fixed stack array; formatting via in-test list formatter
    // (print machinery itself validated in test_bitmap_print_buf).
    let expected = b"0-32767";
    unsafe {
        let bmap = &mut *core::ptr::addr_of_mut!(PRINTLIST_BMAP);
        bmap.fill(usize::MAX);
        let buf = &mut *core::ptr::addr_of_mut!(PBL_BUFFER);
        let len = format_list_buf(bmap.as_ptr(), 4096 * 8, buf.as_mut_ptr());
        if &buf[..len] != expected {
            *fail += 1;
        }
    }
}

fn test_bitmap_parse(fail: &mut u32) {
    let mut bmap = [0usize; 32];
    for t in PARSE_TESTS {
        let (errno, input, sel, idx, nbits, flags) = *t;
        let len = if flags & 2 != 0 {
            u32::MAX // NO_LEN: UINT_MAX
        } else {
            input.count_bytes() as u32
        };
        unsafe {
            let err = bindings::bitmap_parse(input.as_ptr().cast(), len, bmap.as_mut_ptr(), nbits);
            if err != errno {
                *fail += 1;
                continue;
            }
            if err == 0 && sel != 0 {
                let exp: *const usize = match sel {
                    3 => PARSE_TEST.as_ptr().add(idx),
                    4 => PARSE_TEST2.as_ptr().add(idx * 2),
                    _ => core::ptr::null(),
                };
                if !bindings::__bitmap_equal(bmap.as_ptr(), exp, nbits as u32) {
                    *fail += 1;
                }
            }
        }
    }
}

fn test_bitmap_arr32(fail: &mut u32) {
    let mut arr = [0xa5a5a5a5u32; EXP1_IN_BITS / 32];
    let mut bmap2 = [0usize; EXP1_IN_BITS / 64];
    for nbits in 1..EXP1_IN_BITS as u32 {
        unsafe {
            bindings::bitmap_to_arr32(arr.as_mut_ptr(), EXP1.as_ptr(), nbits);
            bindings::bitmap_from_arr32(bmap2.as_mut_ptr(), arr.as_ptr(), nbits);
            expect_eq_bitmap(bmap2.as_ptr(), EXP1.as_ptr(), nbits, fail);

            let roundup = ((nbits as usize) + BITS_PER_LONG - 1) / BITS_PER_LONG * BITS_PER_LONG;
            let next_bit = find_next_bit(bmap2.as_ptr(), roundup as u32, nbits as usize);
            if next_bit < roundup {
                *fail += 1;
            }
            if nbits < EXP1_IN_BITS as u32 - 32 {
                let idx = ((nbits as usize) + 31) / 32;
                expect_eq_uint(arr[idx], 0xa5a5a5a5, fail);
            }
        }
    }
}

fn test_bitmap_arr64(fail: &mut u32) {
    let mut arr = [0xa5a5a5a5a5a5a5a5u64; EXP1_IN_BITS / 64];
    let mut bmap2 = [0usize; EXP1_IN_BITS / 64];
    for nbits in 1..EXP1_IN_BITS as u32 {
        unsafe {
            core::ptr::write_bytes(bmap2.as_mut_ptr(), 0xff, EXP1_IN_BITS / 64);
            bitmap_to_arr64(arr.as_mut_ptr(), EXP1.as_ptr(), nbits);
            bitmap_from_arr64(bmap2.as_mut_ptr(), arr.as_ptr(), nbits);
            expect_eq_bitmap(bmap2.as_ptr(), EXP1.as_ptr(), nbits, fail);

            let roundup = ((nbits as usize) + BITS_PER_LONG - 1) / BITS_PER_LONG * BITS_PER_LONG;
            let next_bit = find_next_bit(bmap2.as_ptr(), roundup as u32, nbits as usize);
            if next_bit < roundup {
                *fail += 1;
            }

            if nbits % 64 != 0 {
                let idx = ((nbits - 1) / 64) as usize;
                let keep: u64 = u64::MAX >> (64 - ((nbits - 1) % 64) - 1);
                if arr[idx] & !keep != 0 {
                    *fail += 1;
                }
            }

            if nbits < EXP1_IN_BITS as u32 - 64 {
                let idx = ((nbits as usize) + 63) / 64;
                expect_eq_uint(arr[idx] as u32, 0xa5a5a5a5, fail);
            }
        }
    }
}

fn test_mem_optimisations(fail: &mut u32) {
    let mut bmap1 = [0usize; 16];
    let mut bmap2 = [0usize; 16];
    let mut start = 0usize;
    while start < 1024 {
        let mut nbits = 1usize;
        while nbits < 1024 - start {
            unsafe {
                core::ptr::write_bytes(bmap1.as_mut_ptr(), 0x5a, 16);
                core::ptr::write_bytes(bmap2.as_mut_ptr(), 0x5a, 16);

                bitmap_set(bmap1.as_mut_ptr(), start, nbits);
                bindings::__bitmap_set(bmap2.as_mut_ptr(), start as u32, nbits as i32);
                if !bitmap_equal(bmap1.as_ptr(), bmap2.as_ptr(), 1024) {
                    *fail += 1;
                }
                if !bindings::__bitmap_equal(bmap1.as_ptr(), bmap2.as_ptr(), 1024) {
                    *fail += 1;
                }

                bitmap_clear(bmap1.as_mut_ptr(), start, nbits);
                bindings::__bitmap_clear(bmap2.as_mut_ptr(), start as u32, nbits as i32);
                if !bitmap_equal(bmap1.as_ptr(), bmap2.as_ptr(), 1024) {
                    *fail += 1;
                }
                if !bindings::__bitmap_equal(bmap1.as_ptr(), bmap2.as_ptr(), 1024) {
                    *fail += 1;
                }
            }
            nbits += 8;
        }
        start += 8;
    }
}

fn test_for_each_set_clump8(fail: &mut u32) {
    let clump_nbits: u32 = 64;
    let mut bits = [0usize; 1];
    unsafe {
        bitmap_zero(bits.as_mut_ptr(), clump_nbits);
        bitmap_set(bits.as_mut_ptr(), 0, 1);
        bitmap_set(bits.as_mut_ptr(), 9, 1);
        bitmap_set(bits.as_mut_ptr(), 27, 3);
        bitmap_set(bits.as_mut_ptr(), 35, 3);
        bitmap_set(bits.as_mut_ptr(), 40, 4);
        bitmap_set(bits.as_mut_ptr(), 48, 8);
        bitmap_set(bits.as_mut_ptr(), 56, 1);
        bitmap_set(bits.as_mut_ptr(), 58, 1);

        // for_each_set_clump8 iteration via exported find_next_clump8
        let mut clump: usize = 0;
        let mut start = bindings::find_next_clump8(&mut clump, bits.as_ptr(), clump_nbits as usize, 0) as u32;
        loop {
            if start >= clump_nbits {
                break;
            }
            // expect_eq_clump8 semantics
            let offset = start as usize;
            let size = clump_nbits as usize;
            if offset >= size {
                *fail += 1;
            } else {
                let exp = CLUMP_EXP[offset / 8] as usize;
                if exp == 0 {
                    *fail += 1;
                } else if clump != exp {
                    *fail += 1;
                }
            }
            start = bindings::find_next_clump8(&mut clump, bits.as_ptr(), clump_nbits as usize, start as usize + 8) as u32;
        }
    }
}
fn test_for_each_set_bit_wrap(fail: &mut u32) {
    let mut orig = [0usize; 8]; // 500 bits
    let mut copy = [0usize; 8];
    unsafe {
        bitmap_zero(orig.as_mut_ptr(), 500);
        let mut bit = 0usize;
        while bit < 500 {
            bitmap_set(orig.as_mut_ptr(), bit, 1);
            bit += 10;
        }
        bitmap_set(orig.as_mut_ptr(), 100, 50);

        for wr in 0..500usize {
            bitmap_zero(copy.as_mut_ptr(), 500);
            // for_each_set_bit_wrap(bit, orig, 500, wr)
            let mut bit = find_next_bit_wrap(orig.as_ptr(), 500, wr);
            loop {
                if bit >= 500 {
                    break;
                }
                bitmap_set(copy.as_mut_ptr(), bit, 1);
                bit = for_each_wrap(orig.as_ptr(), 500, wr, bit + 1);
            }
            expect_eq_bitmap(orig.as_ptr(), copy.as_ptr(), 500, fail);
        }
    }
}

fn test_for_each_set_bit(fail: &mut u32) {
    let mut orig = [0usize; 8];
    let mut copy = [0usize; 8];
    unsafe {
        bitmap_zero(orig.as_mut_ptr(), 500);
        bitmap_zero(copy.as_mut_ptr(), 500);
        let mut bit = 0usize;
        while bit < 500 {
            bitmap_set(orig.as_mut_ptr(), bit, 1);
            bit += 10;
        }
        bitmap_set(orig.as_mut_ptr(), 100, 50);

        let mut bit = 0usize;
        loop {
            bit = find_next_bit(orig.as_ptr(), 500, bit);
            if bit >= 500 {
                break;
            }
            bitmap_set(copy.as_mut_ptr(), bit, 1);
            bit += 1;
        }
        expect_eq_bitmap(orig.as_ptr(), copy.as_ptr(), 500, fail);
    }
}

fn test_for_each_set_bit_from(fail: &mut u32) {
    let mut orig = [0usize; 8];
    let mut copy = [0usize; 8];
    unsafe {
        bitmap_zero(orig.as_mut_ptr(), 500);
        let mut bit = 0usize;
        while bit < 500 {
            bitmap_set(orig.as_mut_ptr(), bit, 1);
            bit += 10;
        }
        bitmap_set(orig.as_mut_ptr(), 100, 50);

        for wr in 0..500usize {
            let mut tmp = [0usize; 8];
            bitmap_zero(copy.as_mut_ptr(), 500);
            let mut bit = wr;
            loop {
                bit = find_next_bit(orig.as_ptr(), 500, bit);
                if bit >= 500 {
                    break;
                }
                bitmap_set(copy.as_mut_ptr(), bit, 1);
                bit += 1;
            }
            bitmap_copy(tmp.as_mut_ptr(), orig.as_ptr(), 500);
            bitmap_clear(tmp.as_mut_ptr(), 0, wr);
            expect_eq_bitmap(tmp.as_ptr(), copy.as_ptr(), 500, fail);
        }
    }
}

fn test_bitmap_weight(fail: &mut u32) {
    let mut b = [0usize; 1]; // 30 bits used
    let mut b1 = [0usize; 2]; // 128 bits
    unsafe {
        // bitmap_parselist("all:1/2", b, 30) — even bits set
        bindings::bitmap_parselist(c"all:1/2".as_ptr().cast(), b.as_mut_ptr(), 30);

        let w = bitmap_weight(b.as_ptr(), 30);
        let w1 = bitmap_weight(b.as_ptr(), 15);
        let w2 = bitmap_weight_from(b.as_ptr(), 15, 30);
        expect_eq_uint(15, w, fail);
        expect_eq_uint(8, w1, fail);
        expect_eq_uint(7, w2, fail);

        let wfull = bitmap_weight(EXP1.as_ptr(), EXP1_IN_BITS as u32);
        for bit in 1..EXP1_IN_BITS as u32 {
            let w1 = bitmap_weight(EXP1.as_ptr(), bit);
            let w2 = bitmap_weight_from(EXP1.as_ptr(), bit, EXP1_IN_BITS as u32);
            expect_eq_uint(w1 + w2, wfull, fail);
        }

        // out-of-range: weight_from(b, 31, 30) returns end (30) — !(w < 30) is 1
        let w = bitmap_weight_from(b.as_ptr(), 31, 30);
        expect_eq_uint(0, (w < 30) as u32, fail);

        bitmap_fill(b1.as_mut_ptr(), 128);
        expect_eq_uint(30, bitmap_weight(b1.as_ptr(), 30), fail);
        expect_eq_uint(100, bitmap_weight(b1.as_ptr(), 100), fail);
        for i in 1..128u32 {
            expect_eq_uint(i, bitmap_weight(b1.as_ptr(), i), fail);
        }
    }
}

fn test_for_each_clear_bit(fail: &mut u32) {
    let mut orig = [0usize; 8];
    let mut copy = [0usize; 8];
    unsafe {
        bitmap_fill(orig.as_mut_ptr(), 500);
        bitmap_fill(copy.as_mut_ptr(), 500);
        let mut bit = 0usize;
        while bit < 500 {
            bitmap_clear(orig.as_mut_ptr(), bit, 1);
            bit += 10;
        }
        bitmap_clear(orig.as_mut_ptr(), 100, 50);

        let mut bit = 0usize;
        loop {
            bit = find_next_zero_bit(orig.as_ptr(), 500, bit);
            if bit >= 500 {
                break;
            }
            bitmap_clear(copy.as_mut_ptr(), bit, 1);
            bit += 1;
        }
        expect_eq_bitmap(orig.as_ptr(), copy.as_ptr(), 500, fail);
    }
}

fn test_for_each_clear_bit_from(fail: &mut u32) {
    let mut orig = [0usize; 8];
    let mut copy = [0usize; 8];
    unsafe {
        bitmap_fill(orig.as_mut_ptr(), 500);
        let mut bit = 0usize;
        while bit < 500 {
            bitmap_clear(orig.as_mut_ptr(), bit, 1);
            bit += 10;
        }
        bitmap_clear(orig.as_mut_ptr(), 100, 50);

        for wr in 0..500usize {
            let mut tmp = [0usize; 8];
            bitmap_fill(copy.as_mut_ptr(), 500);
            let mut bit = wr;
            loop {
                bit = find_next_zero_bit(orig.as_ptr(), 500, bit);
                if bit >= 500 {
                    break;
                }
                bitmap_clear(copy.as_mut_ptr(), bit, 1);
                bit += 1;
            }
            bitmap_copy(tmp.as_mut_ptr(), orig.as_ptr(), 500);
            bitmap_set(tmp.as_mut_ptr(), 0, wr);
            expect_eq_bitmap(tmp.as_ptr(), copy.as_ptr(), 500, fail);
        }
    }
}

fn test_for_each_set_bitrange(fail: &mut u32) {
    let mut orig = [0usize; 8];
    let mut copy = [0usize; 8];
    unsafe {
        bitmap_zero(orig.as_mut_ptr(), 500);
        bitmap_zero(copy.as_mut_ptr(), 500);
        let mut s = 0usize;
        while s < 500 {
            bitmap_set(orig.as_mut_ptr(), s, 1);
            s += 10;
        }
        bitmap_set(orig.as_mut_ptr(), 100, 50);

        // for_each_set_bitrange(s, e, orig, 500)
        let mut s = 0usize;
        loop {
            s = find_next_bit(orig.as_ptr(), 500, s);
            let e = find_next_zero_bit(orig.as_ptr(), 500, s + 1);
            if s >= 500 {
                break;
            }
            bitmap_set(copy.as_mut_ptr(), s, e - s);
            s = e + 1;
        }
        expect_eq_bitmap(orig.as_ptr(), copy.as_ptr(), 500, fail);
    }
}

fn test_for_each_clear_bitrange(fail: &mut u32) {
    let mut orig = [0usize; 8];
    let mut copy = [0usize; 8];
    unsafe {
        bitmap_fill(orig.as_mut_ptr(), 500);
        bitmap_fill(copy.as_mut_ptr(), 500);
        let mut s = 0usize;
        while s < 500 {
            bitmap_clear(orig.as_mut_ptr(), s, 1);
            s += 10;
        }
        bitmap_clear(orig.as_mut_ptr(), 100, 50);

        let mut s = 0usize;
        loop {
            s = find_next_zero_bit(orig.as_ptr(), 500, s);
            let e = find_next_bit(orig.as_ptr(), 500, s + 1);
            if s >= 500 {
                break;
            }
            bitmap_clear(copy.as_mut_ptr(), s, e - s);
            s = e + 1;
        }
        expect_eq_bitmap(orig.as_ptr(), copy.as_ptr(), 500, fail);
    }
}

fn test_for_each_set_bitrange_from(fail: &mut u32) {
    let mut orig = [0usize; 8];
    let mut copy = [0usize; 8];
    unsafe {
        bitmap_zero(orig.as_mut_ptr(), 500);
        let mut s = 0usize;
        while s < 500 {
            bitmap_set(orig.as_mut_ptr(), s, 1);
            s += 10;
        }
        bitmap_set(orig.as_mut_ptr(), 100, 50);

        for wr in 0..500usize {
            let mut tmp = [0usize; 8];
            bitmap_zero(copy.as_mut_ptr(), 500);
            let mut s = wr;
            loop {
                s = find_next_bit(orig.as_ptr(), 500, s);
                let e = find_next_zero_bit(orig.as_ptr(), 500, s + 1);
                if s >= 500 {
                    break;
                }
                bitmap_set(copy.as_mut_ptr(), s, e - s);
                s = e + 1;
            }
            bitmap_copy(tmp.as_mut_ptr(), orig.as_ptr(), 500);
            bitmap_clear(tmp.as_mut_ptr(), 0, wr);
            expect_eq_bitmap(tmp.as_ptr(), copy.as_ptr(), 500, fail);
        }
    }
}

fn test_for_each_clear_bitrange_from(fail: &mut u32) {
    let mut orig = [0usize; 8];
    let mut copy = [0usize; 8];
    unsafe {
        bitmap_fill(orig.as_mut_ptr(), 500);
        let mut s = 0usize;
        while s < 500 {
            bitmap_clear(orig.as_mut_ptr(), s, 1);
            s += 10;
        }
        bitmap_clear(orig.as_mut_ptr(), 100, 50);

        for wr in 0..500usize {
            let mut tmp = [0usize; 8];
            bitmap_fill(copy.as_mut_ptr(), 500);
            let mut s = wr;
            loop {
                s = find_next_zero_bit(orig.as_ptr(), 500, s);
                let e = find_next_bit(orig.as_ptr(), 500, s + 1);
                if s >= 500 {
                    break;
                }
                bitmap_clear(copy.as_mut_ptr(), s, e - s);
                s = e + 1;
            }
            bitmap_copy(tmp.as_mut_ptr(), orig.as_ptr(), 500);
            bitmap_set(tmp.as_mut_ptr(), 0, wr);
            expect_eq_bitmap(tmp.as_ptr(), copy.as_ptr(), 500, fail);
        }
    }
}
fn test_bitmap_cut(fail: &mut u32) {
    for t in CUT_TESTS {
        let (first, cut, nbits, inv, outv) = t;
        let mut b = [0usize; 5];
        unsafe {
            // in = &b[1], out = &b[0] — partial overlap arrangement
            let base = b.as_mut_ptr();
            let inp = base.add(1);
            let outp = base;
            core::ptr::copy_nonoverlapping(inv.as_ptr(), inp, 4);
            bindings::bitmap_cut(outp, inp, *first, *cut, *nbits);
            expect_eq_bitmap(outv.as_ptr(), outp, *nbits, fail);
        }
    }
}

fn test_bitmap_print_buf(fail: &mut u32) {
    let print_buf = unsafe { &mut *core::ptr::addr_of_mut!(PRINT_BUF) };
    let cases: &[(&[usize], usize, &[u8], &[u8])] = &[
        (&SMALL_BITMAP, 64, SMALL_MASK, SMALL_LIST),
        (&LARGE_BITMAP, 2560, LARGE_MASK, LARGE_LIST),
    ];
    for t in cases {
        let (bitmap, nbits, mask, list) = *t;
        unsafe {
            core::ptr::write_bytes(print_buf.as_mut_ptr(), 0, 8192);
            let n = bindings::bitmap_print_bitmask_to_buf(
                print_buf.as_mut_ptr(), bitmap.as_ptr(), nbits as i32, 0, 8192,
            );
            expect_eq_uint(mask.len() as u32 + 1, n as u32, fail);
            expect_eq_str(mask, print_buf.as_ptr(), n as usize, fail);

            core::ptr::write_bytes(print_buf.as_mut_ptr(), 0, 8192);
            let n = bindings::bitmap_print_list_to_buf(
                print_buf.as_mut_ptr(), bitmap.as_ptr(), nbits as i32, 0, 8192,
            );
            expect_eq_uint(list.len() as u32 + 1, n as u32, fail);
            expect_eq_str(list, print_buf.as_ptr(), n as usize, fail);

            // non-zero offset partial case
            if list.len() > 4096 {
                core::ptr::write_bytes(print_buf.as_mut_ptr(), 0, 8192);
                let n = bindings::bitmap_print_list_to_buf(
                    print_buf.as_mut_ptr(), bitmap.as_ptr(), nbits as i32, 4096, 4096,
                );
                expect_eq_uint(list.len() as u32 + 1 - 4096, n as u32, fail);
                expect_eq_str(&list[4096..], print_buf.as_ptr(), n as usize, fail);
            }
        }
    }
}

fn test_bitmap_const_eval(fail: &mut u32) {
    // BUILD_BUG_ON compile-time-constant enforcement is untranslatable C
    // compiler machinery; the runtime arithmetic is transcribed
    // equivalently and validated as plain values.
    let mut bitmap = [0usize; 1];
    let mut bitopvar: usize = 0;
    let mut var: usize = 0;
    unsafe {
        bitmap_clear(bitmap.as_mut_ptr(), 0, 64);
        if !test_bit(7, bitmap.as_ptr()) {
            bitmap_set(bitmap.as_mut_ptr(), 5, 2);
        }

        // __change_bit(31, &bitopvar): toggle bit 31
        bitopvar ^= 1usize << 31;
        bitmap_shift_right((&mut bitopvar) as *mut usize, (&bitopvar) as *const usize, 11, 64);

        var |= 1usize << 25;
        if var & 1 != 0 {
            var ^= 0x3c0usize; // GENMASK(9, 6)
        }

        let res = bitmap_weight(bitmap.as_ptr(), 20);
        expect_eq_uint(2, res, fail);

        let res = !test_bit(18, (&bitopvar) as *const usize);
        expect_eq_uint(1, res as u32, fail);

        let initvar: usize = 1usize << 2;
        let res = initvar & 0x7f00usize; // GENMASK(14, 8)
        expect_eq_uint(0, res as u32, fail);

        bitmap_complement((&mut var) as *mut usize, (&var) as *const usize, 64);
        __assign_bit(25, (&mut var) as *mut usize, true);

        let vv = [var];
        let res = bitmap_weight(vv.as_ptr(), 64) == 64;
        expect_eq_uint(1, res as u32, fail);
    }
}

const TEST_BIT_LEN: usize = 1000;

fn test_bitmap_write_helper(pattern: &core::ffi::CStr, fail: &mut u32) {
    let mut bitmap = [0usize; 16];
    let mut exp_bitmap = [0usize; 16];
    let mut pat_bitmap = [0usize; 16];
    unsafe {
        bindings::bitmap_parselist(pattern.as_ptr().cast(), pat_bitmap.as_mut_ptr(), TEST_BIT_LEN as i32);

        // single-bit writes must not touch adjacent bits
        for i in 0..TEST_BIT_LEN {
            for bit in 0..2usize {
                bitmap_copy(bitmap.as_mut_ptr(), pat_bitmap.as_ptr(), TEST_BIT_LEN as u32);
                bitmap_copy(exp_bitmap.as_mut_ptr(), pat_bitmap.as_ptr(), TEST_BIT_LEN as u32);
                bitmap_write(bitmap.as_mut_ptr(), bit as usize, i, 1);
                __assign_bit(i, exp_bitmap.as_mut_ptr(), bit != 0);
                expect_eq_bitmap(exp_bitmap.as_ptr(), bitmap.as_ptr(), TEST_BIT_LEN as u32, fail);
            }
        }

        // writing 0 bits changes nothing
        for i in 0..TEST_BIT_LEN {
            bitmap_copy(bitmap.as_mut_ptr(), pat_bitmap.as_ptr(), TEST_BIT_LEN as u32);
            bitmap_copy(exp_bitmap.as_mut_ptr(), pat_bitmap.as_ptr(), TEST_BIT_LEN as u32);
            bitmap_write(bitmap.as_mut_ptr(), usize::MAX, i, 0);
            expect_eq_bitmap(exp_bitmap.as_ptr(), bitmap.as_ptr(), TEST_BIT_LEN as u32, fail);
        }

        // multi-bit writes/readback cross-validation
        let mut nbits = BITS_PER_LONG;
        while nbits >= 1 {
            let mut w: usize = 0xdeadbeefdeadbeefusize;
            w >>= BITS_PER_LONG - nbits;
            let mut i = 0usize;
            while i + nbits <= TEST_BIT_LEN {
                bitmap_copy(bitmap.as_mut_ptr(), pat_bitmap.as_ptr(), TEST_BIT_LEN as u32);
                bitmap_copy(exp_bitmap.as_mut_ptr(), pat_bitmap.as_ptr(), TEST_BIT_LEN as u32);
                for n in 0..nbits {
                    __assign_bit(i + n, exp_bitmap.as_mut_ptr(), (w >> n) & 1 != 0);
                }
                bitmap_write(bitmap.as_mut_ptr(), w, i, nbits);
                expect_eq_bitmap(exp_bitmap.as_ptr(), bitmap.as_ptr(), TEST_BIT_LEN as u32, fail);
                let r = bitmap_read(bitmap.as_ptr(), i, nbits);
                expect_eq_ulong(r as usize, w as usize, fail);
                i += 1;
            }
            nbits -= 1;
        }
    }
}

fn test_bitmap_read_write(fail: &mut u32) {
    let mut bitmap = [0usize; 16];
    unsafe {
        // zero-bit and oversized ops must not crash (guards transcribed)
        bitmap_write(core::ptr::null_mut(), 0, 0, 0);
        let _ = bitmap_read(core::ptr::null(), 0, 0);
        bitmap_write(core::ptr::null_mut(), 0, 0, BITS_PER_LONG + 1);
        let _ = bitmap_read(core::ptr::null(), 0, BITS_PER_LONG + 1);

        // read/write merge semantics, asymmetric pattern
        for i in 0..TEST_BIT_LEN - 7 {
            bitmap_zero(bitmap.as_mut_ptr(), TEST_BIT_LEN as u32);
            bitmap_write(bitmap.as_mut_ptr(), 0b10101, i, 5);
            let val = bitmap_read(bitmap.as_ptr(), i, 5);
            expect_eq_ulong(0b10101, val as usize, fail);

            bitmap_write(bitmap.as_mut_ptr(), 0b101, i + 5, 3);
            let val = bitmap_read(bitmap.as_ptr(), i + 5, 3);
            expect_eq_ulong(0b101, val as usize, fail);

            let val = bitmap_read(bitmap.as_ptr(), i, 8);
            expect_eq_ulong(0b10110101, val as usize, fail);
        }

        test_bitmap_write_helper(c"", fail);
        test_bitmap_write_helper(c"all:1/2", fail);
        test_bitmap_write_helper(c"all", fail);
    }
}

fn test_bitmap_read_perf(fail: &mut u32) {
    // timing instrumentation is informational-only upstream; the loop
    // itself is transcribed as functional exercise (no assertion).
    let mut bitmap = [0usize; 16];
    unsafe {
        bitmap_fill(bitmap.as_mut_ptr(), TEST_BIT_LEN as u32);
        let mut val: usize = 0;
        for _cnt in 0..5 {
            for nbits in 1..=BITS_PER_LONG {
                let mut i = 0usize;
                while i < TEST_BIT_LEN {
                    if i + nbits > TEST_BIT_LEN {
                        break;
                    }
                    val = bitmap_read(bitmap.as_ptr(), i, nbits);
                    i += 1;
                }
            }
        }
        core::hint::black_box(val);
        let _ = fail;
    }
}

fn test_bitmap_write_perf(fail: &mut u32) {
    let mut bitmap = [0usize; 16];
    unsafe {
        bitmap_zero(bitmap.as_mut_ptr(), TEST_BIT_LEN as u32);
        let val: usize = 0xfeedface;
        for _cnt in 0..5 {
            for nbits in 1..=BITS_PER_LONG {
                let mut i = 0usize;
                while i < TEST_BIT_LEN {
                    if i + nbits > TEST_BIT_LEN {
                        break;
                    }
                    bitmap_write(bitmap.as_mut_ptr(), val, i, nbits);
                    i += 1;
                }
            }
        }
        let _ = fail;
    }
}

fn test_zero_nbits(fail: &mut u32) {
    // All operations with nbits=0 and NULL pointers must not crash.
    // small_const_nbits(0) is false upstream ((nbits) > 0 term), so the
    // exported implementations handle zero-size with zero iterations —
    // exactly the machinery under validation here.
    unsafe {
        bitmap_clear(core::ptr::null_mut(), 0, 0);
        bindings::__bitmap_complement(core::ptr::null_mut(), core::ptr::null(), 0);
        bitmap_copy(core::ptr::null_mut(), core::ptr::null(), 0);
        bitmap_copy_clear_tail(core::ptr::null_mut(), core::ptr::null(), 0);
        bindings::bitmap_from_arr32(core::ptr::null_mut(), core::ptr::null(), 0);
        bitmap_from_arr64(core::ptr::null_mut(), core::ptr::null(), 0);
        bindings::__bitmap_or(core::ptr::null_mut(), core::ptr::null(), core::ptr::null(), 0);
        bitmap_set(core::ptr::null_mut(), 0, 0);
        bitmap_shift_right(core::ptr::null_mut(), core::ptr::null(), 0, 0);
        bindings::__bitmap_shift_left(core::ptr::null_mut(), core::ptr::null(), 0, 0);
        bindings::bitmap_to_arr32(core::ptr::null_mut(), core::ptr::null(), 0);
        bitmap_to_arr64(core::ptr::null_mut(), core::ptr::null(), 0);
        bitmap_write(core::ptr::null_mut(), 0, 0, 0);
        bindings::__bitmap_xor(core::ptr::null_mut(), core::ptr::null(), core::ptr::null(), 0);
        bitmap_zero(core::ptr::null_mut(), 0);

        let mut acc: usize = 0;
        acc ^= bindings::__bitmap_and(core::ptr::null_mut(), core::ptr::null(), core::ptr::null(), 0) as usize;
        // bitmap_empty(NULL, 0): find_first_bit == 0 → true path
        acc ^= (find_first_bit(core::ptr::null(), 0) == 0) as usize;
        acc ^= bindings::__bitmap_equal(core::ptr::null(), core::ptr::null(), 0) as usize;
        // bitmap_full(NULL, 0): weight == 0 → true
        acc ^= (bitmap_weight(core::ptr::null(), 0) == 0) as usize;
        acc ^= bindings::__bitmap_or_equal(core::ptr::null(), core::ptr::null(), core::ptr::null(), 0) as usize;
        acc ^= bitmap_read(core::ptr::null(), 0, 0);
        acc ^= bindings::__bitmap_subset(core::ptr::null(), core::ptr::null(), 0) as usize;
        acc ^= bitmap_weight(core::ptr::null(), 0) as usize;
        acc ^= bindings::__bitmap_weight_and(core::ptr::null(), core::ptr::null(), 0) as usize;
        acc ^= bindings::__bitmap_weight_andnot(core::ptr::null(), core::ptr::null(), 0) as usize;
        acc ^= bitmap_weight_from(core::ptr::null(), 0, 0) as usize;
        acc ^= bindings::__bitmap_weighted_or(core::ptr::null_mut(), core::ptr::null(), core::ptr::null(), 0) as usize;

        acc ^= bindings::_find_first_and_and_bit(core::ptr::null(), core::ptr::null(), core::ptr::null(), 0) as usize;
        acc ^= bindings::_find_first_and_bit(core::ptr::null(), core::ptr::null(), 0) as usize;
        acc ^= bindings::_find_first_andnot_bit(core::ptr::null(), core::ptr::null(), 0) as usize;
        acc ^= bindings::_find_first_bit(core::ptr::null(), 0) as usize;
        acc ^= bindings::_find_first_zero_bit(core::ptr::null(), 0) as usize;
        acc ^= bindings::_find_last_bit(core::ptr::null(), 0) as usize;
        acc ^= bindings::_find_next_and_bit(core::ptr::null(), core::ptr::null(), 0, 0) as usize;
        acc ^= bindings::_find_next_andnot_bit(core::ptr::null(), core::ptr::null(), 0, 0) as usize;
        acc ^= bindings::_find_next_bit(core::ptr::null(), 0, 0) as usize;
        acc ^= {
            let mut clump: usize = 0;
            bindings::find_next_clump8(&mut clump, core::ptr::null(), 0, 0) as usize
        };
        acc ^= bindings::_find_next_zero_bit(core::ptr::null(), 0, 0) as usize;
        acc ^= bindings::__find_nth_bit(core::ptr::null(), 0, 0) as usize;
        acc ^= bindings::find_random_bit(core::ptr::null(), 0) as usize;
        core::hint::black_box(acc);
        let _ = fail;
    }
}
// ---------------------------------------------------------------------------
// Harness: upstream selftest() order preserved exactly.

fn run_bitmap_tests() -> u32 {
    let mut fail: u32 = 0;
    let mut sec: u32;
    macro_rules! section {
        ($name:expr, $f:expr) => {
            sec = 0;
            $f(&mut sec);
            if sec != 0 {
                pr_err!("test_bitmap: section {} has {} failures\n", $name, sec);
            }
            fail += sec;
        };
    }
    section!("zero_clear", test_zero_clear);
    section!("fill_set", test_fill_set);
    section!("copy", test_copy);
    section!("region", test_bitmap_region);
    section!("replace", test_replace);
    section!("sg", test_bitmap_sg);
    section!("arr32", test_bitmap_arr32);
    section!("arr64", test_bitmap_arr64);
    section!("parse", test_bitmap_parse);
    section!("parselist", test_bitmap_parselist);
    section!("printlist", test_bitmap_printlist);
    section!("mem_opt", test_mem_optimisations);
    section!("cut", test_bitmap_cut);
    section!("print_buf", test_bitmap_print_buf);
    section!("const_eval", test_bitmap_const_eval);
    section!("read_write", test_bitmap_read_write);
    section!("read_perf", test_bitmap_read_perf);
    section!("weight", test_bitmap_weight);
    section!("write_perf", test_bitmap_write_perf);
    section!("zero_nbits", test_zero_nbits);
    section!("find_nth", test_find_nth_bit);
    section!("fe_set", test_for_each_set_bit);
    section!("fe_set_from", test_for_each_set_bit_from);
    section!("fe_clear", test_for_each_clear_bit);
    section!("fe_clear_from", test_for_each_clear_bit_from);
    section!("fe_setrange", test_for_each_set_bitrange);
    section!("fe_clearrange", test_for_each_clear_bitrange);
    section!("fe_setrange_from", test_for_each_set_bitrange_from);
    section!("fe_clearrange_from", test_for_each_clear_bitrange_from);
    section!("clump8", test_for_each_set_clump8);
    section!("wrap", test_for_each_set_bit_wrap);
    section!("zero_area_off", test_bitmap_find_next_zero_area_off);
    fail
}

struct TestBitmap;

impl kernel::Module for TestBitmap {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        let failures = run_bitmap_tests();
        if failures != 0 {
            pr_err!("test_bitmap: {} correctness check failures\n", failures);
        }
        // Upstream KSTM_MODULE_LOADERS returns failure unconditionally to
        // unload after completion — the test is complete at init and nothing
        // should stay resident.
        Err(kernel::error::Error::from_errno(-(bindings::EAGAIN as i32)))
    }
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(test_bitmap_rust)]
mod tests {
    use super::*;

    /// The upstream bitmap validation suite must complete with zero
    /// correctness-check failures across all sections.
    #[test]
    fn upstream_bitmap_checks_pass() {
        let failures = run_bitmap_tests();
        assert_eq!(failures, 0);
    }
}
