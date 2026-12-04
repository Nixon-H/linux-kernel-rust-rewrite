// SPDX-License-Identifier: GPL-2.0

//! Rust implementation of Linux's `_ctype` classification table.
//!
//! The table is immutable shared read-only data and therefore has no pointer, ownership, or
//! concurrency hazards. It is exported under the exact C data symbol because the character
//! classification macros in `linux/ctype.h` index this object directly.

use kernel::prelude::*;

const U: u8 = 0x01;
const L: u8 = 0x02;
const D: u8 = 0x04;
const C: u8 = 0x08;
const P: u8 = 0x10;
const S: u8 = 0x20;
const X: u8 = 0x40;
const SP: u8 = 0x80;

/// Character classification table indexed by unsigned byte value.
#[allow(non_upper_case_globals)]
#[no_mangle]
pub static _ctype: [u8; 256] = [
    C,
    C,
    C,
    C,
    C,
    C,
    C,
    C,
    C,
    C | S,
    C | S,
    C | S,
    C | S,
    C | S,
    C,
    C,
    C,
    C,
    C,
    C,
    C,
    C,
    C,
    C,
    C,
    C,
    C,
    C,
    C,
    C,
    C,
    C,
    S | SP,
    P,
    P,
    P,
    P,
    P,
    P,
    P,
    P,
    P,
    P,
    P,
    P,
    P,
    P,
    P,
    D,
    D,
    D,
    D,
    D,
    D,
    D,
    D,
    D,
    D,
    P,
    P,
    P,
    P,
    P,
    P,
    P,
    U | X,
    U | X,
    U | X,
    U | X,
    U | X,
    U | X,
    U,
    U,
    U,
    U,
    U,
    U,
    U,
    U,
    U,
    U,
    U,
    U,
    U,
    U,
    U,
    U,
    U,
    U,
    U,
    U,
    P,
    P,
    P,
    P,
    P,
    P,
    L | X,
    L | X,
    L | X,
    L | X,
    L | X,
    L | X,
    L,
    L,
    L,
    L,
    L,
    L,
    L,
    L,
    L,
    L,
    L,
    L,
    L,
    L,
    L,
    L,
    L,
    L,
    L,
    L,
    P,
    P,
    P,
    P,
    C,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    0,
    S | SP,
    P,
    P,
    P,
    P,
    P,
    P,
    P,
    P,
    P,
    P,
    P,
    P,
    P,
    P,
    P,
    P,
    P,
    P,
    P,
    P,
    P,
    P,
    P,
    P,
    P,
    P,
    P,
    P,
    P,
    P,
    P,
    U,
    U,
    U,
    U,
    U,
    U,
    U,
    U,
    U,
    U,
    U,
    U,
    U,
    U,
    U,
    U,
    U,
    U,
    U,
    U,
    U,
    U,
    U,
    P,
    U,
    U,
    U,
    U,
    U,
    U,
    U,
    L,
    L,
    L,
    L,
    L,
    L,
    L,
    L,
    L,
    L,
    L,
    L,
    L,
    L,
    L,
    L,
    L,
    L,
    L,
    L,
    L,
    L,
    L,
    L,
    P,
    L,
    L,
    L,
    L,
    L,
    L,
    L,
    L,
];

kernel::export_c_symbol!(_ctype);

struct CtypeModule;

impl kernel::Module for CtypeModule {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(Self)
    }
}

module! {
    type: CtypeModule,
    name: "ctype",
    authors: ["Linus Torvalds", "Linux Rust migration contributors"],
    description: "Character classification table implemented in Rust",
    license: "GPL",
}

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(ctype_rust)]
mod tests {
    use super::*;

    #[test]
    fn ascii_classification_entries_match_linux_layout() {
        assert_eq!(_ctype[0], C);
        assert_eq!(_ctype[b' ' as usize], S | SP);
        assert_eq!(_ctype[b'\t' as usize], C | S);
        assert_eq!(_ctype[b'0' as usize], D);
        assert_eq!(_ctype[b'9' as usize], D);
        assert_eq!(_ctype[b'A' as usize], U | X);
        assert_eq!(_ctype[b'F' as usize], U | X);
        assert_eq!(_ctype[b'G' as usize], U);
        assert_eq!(_ctype[b'a' as usize], L | X);
        assert_eq!(_ctype[b'f' as usize], L | X);
        assert_eq!(_ctype[b'g' as usize], L);
        assert_eq!(_ctype[0x7f], C);
    }

    #[test]
    fn extended_and_table_shape_entries_match_linux_layout() {
        assert_eq!(_ctype.len(), 256);
        assert_eq!(_ctype[0x80], 0);
        assert_eq!(_ctype[0xa0], S | SP);
        assert_eq!(_ctype[0xc0], U);
        assert_eq!(_ctype[0xd7], P);
        assert_eq!(_ctype[0xdf], L);
        assert_eq!(_ctype[0xf7], P);
        assert_eq!(_ctype[0xff], L);
    }
}
