// SPDX-License-Identifier: GPL-2.0
//! Count-leading-zeros lookup table, strict migration of `lib/clz_tab.c`.

use kernel::prelude::*;

/// Byte-indexed count-leading-zeros lookup table.
///
/// Index zero is zero exactly as upstream; nonzero entries are the bit length
/// of the indexed byte (floor(log2(x)) + 1).
#[allow(non_upper_case_globals)]
#[no_mangle]
pub static __clz_tab: [u8; 256] = [
    0,1,2,2,3,3,3,3,4,4,4,4,4,4,4,4,
    5,5,5,5,5,5,5,5,5,5,5,5,5,5,5,5,
    6,6,6,6,6,6,6,6,6,6,6,6,6,6,6,6,
    6,6,6,6,6,6,6,6,6,6,6,6,6,6,6,6,
    7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,
    7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,
    7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,
    7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,7,
    8,8,8,8,8,8,8,8,8,8,8,8,8,8,8,8,
    8,8,8,8,8,8,8,8,8,8,8,8,8,8,8,8,
    8,8,8,8,8,8,8,8,8,8,8,8,8,8,8,8,
    8,8,8,8,8,8,8,8,8,8,8,8,8,8,8,8,
    8,8,8,8,8,8,8,8,8,8,8,8,8,8,8,8,
    8,8,8,8,8,8,8,8,8,8,8,8,8,8,8,8,
    8,8,8,8,8,8,8,8,8,8,8,8,8,8,8,8,
    8,8,8,8,8,8,8,8,8,8,8,8,8,8,8,8
];

#[kunit_tests(clz_tab_rust)]
mod tests {
    use super::*;

    #[test]
    fn table_matches_upstream_byte_semantics() {
        assert_eq!(__clz_tab.len(), 256);
        assert_eq!(__clz_tab[0], 0);
        for i in 1usize..256 {
            assert_eq!(__clz_tab[i] as u32, 8 - (i as u8).leading_zeros());
        }
        assert_eq!(__clz_tab[1], 1);
        assert_eq!(__clz_tab[255], 8);
    }
}

