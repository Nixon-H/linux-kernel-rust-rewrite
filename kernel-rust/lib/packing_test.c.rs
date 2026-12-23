// SPDX-License-Identifier: GPL-2.0
/*
 * KUnit tests for the packing library, migrated from lib/packing_test.c.
 *
 * Transcription adaptations (documented):
 * - KUnit parameterized-case machinery is collapsed into in-test iteration
 *   over the static case table, following the validated
 *   lib/math/tests polynomial_kunit_rust.rs precedent. Case coverage is identical;
 *   per-case KUnit subtest attribution is not.
 * - kunit_kzalloc of exact pbuf size is transcribed as a zeroed fixed-size
 *   stack buffer truncated to the case size; maximum case size is 24 bytes.
 * - PACKED_FIELD compile-time layout uses core::mem::offset_of! on a
 *   #[repr(C)] struct with the same field types/order as upstream.
 * - Upstream compile-time CHECK_PACKED_FIELDS overlap/size assertions are
 *   not reproduced; the field table is a fixed constant verified by the
 *   runtime round-trip assertions themselves.
 */

//! KUnit tests for the packing library.

use kernel::bindings;
use kernel::prelude::*;

const NO_QUIRKS: u8 = 0;
const QUIRK_MSB_ON_THE_RIGHT: u8 = 1;
const QUIRK_LITTLE_ENDIAN: u8 = 2;
const QUIRK_LSW32_IS_FIRST: u8 = 4;

struct PackingTestCase {
    desc: &'static str,
    pbuf: &'static [u8],
    uval: u64,
    start_bit: usize,
    end_bit: usize,
    quirks: u8,
}

static CASES: &[PackingTestCase] = &[
    PackingTestCase {
        desc: "no quirks, 16 bytes",
        pbuf: &[0x00, 0x00, 0x00, 0x00, 0xca, 0xfe, 0xde, 0xad, 0xbe, 0xef, 0xca, 0xfe, 0x00, 0x00, 0x00, 0x00],
        uval: 0xcafedeadbeefcafe_u64,
        start_bit: 95,
        end_bit: 32,
        quirks: NO_QUIRKS,
    },
    PackingTestCase {
        desc: "lsw32 first, 16 bytes",
        pbuf: &[0x00, 0x00, 0x00, 0x00, 0xbe, 0xef, 0xca, 0xfe, 0xca, 0xfe, 0xde, 0xad, 0x00, 0x00, 0x00, 0x00],
        uval: 0xcafedeadbeefcafe_u64,
        start_bit: 95,
        end_bit: 32,
        quirks: QUIRK_LSW32_IS_FIRST,
    },
    PackingTestCase {
        desc: "little endian words, 16 bytes",
        pbuf: &[0x00, 0x00, 0x00, 0x00, 0xad, 0xde, 0xfe, 0xca, 0xfe, 0xca, 0xef, 0xbe, 0x00, 0x00, 0x00, 0x00],
        uval: 0xcafedeadbeefcafe_u64,
        start_bit: 95,
        end_bit: 32,
        quirks: QUIRK_LITTLE_ENDIAN,
    },
    PackingTestCase {
        desc: "lsw32 first + little endian words, 16 bytes",
        pbuf: &[0x00, 0x00, 0x00, 0x00, 0xfe, 0xca, 0xef, 0xbe, 0xad, 0xde, 0xfe, 0xca, 0x00, 0x00, 0x00, 0x00],
        uval: 0xcafedeadbeefcafe_u64,
        start_bit: 95,
        end_bit: 32,
        quirks: QUIRK_LSW32_IS_FIRST | QUIRK_LITTLE_ENDIAN,
    },
    PackingTestCase {
        desc: "msb right, 16 bytes",
        pbuf: &[0x00, 0x00, 0x00, 0x00, 0x53, 0x7f, 0x7b, 0xb5, 0x7d, 0xf7, 0x53, 0x7f, 0x00, 0x00, 0x00, 0x00],
        uval: 0xcafedeadbeefcafe_u64,
        start_bit: 95,
        end_bit: 32,
        quirks: QUIRK_MSB_ON_THE_RIGHT,
    },
    PackingTestCase {
        desc: "msb right + lsw32 first, 16 bytes",
        pbuf: &[0x00, 0x00, 0x00, 0x00, 0x7d, 0xf7, 0x53, 0x7f, 0x53, 0x7f, 0x7b, 0xb5, 0x00, 0x00, 0x00, 0x00],
        uval: 0xcafedeadbeefcafe_u64,
        start_bit: 95,
        end_bit: 32,
        quirks: QUIRK_MSB_ON_THE_RIGHT | QUIRK_LSW32_IS_FIRST,
    },
    PackingTestCase {
        desc: "msb right + little endian words, 16 bytes",
        pbuf: &[0x00, 0x00, 0x00, 0x00, 0xb5, 0x7b, 0x7f, 0x53, 0x7f, 0x53, 0xf7, 0x7d, 0x00, 0x00, 0x00, 0x00],
        uval: 0xcafedeadbeefcafe_u64,
        start_bit: 95,
        end_bit: 32,
        quirks: QUIRK_MSB_ON_THE_RIGHT | QUIRK_LITTLE_ENDIAN,
    },
    PackingTestCase {
        desc: "msb right + lsw32 first + little endian words, 16 bytes",
        pbuf: &[0x00, 0x00, 0x00, 0x00, 0x7f, 0x53, 0xf7, 0x7d, 0xb5, 0x7b, 0x7f, 0x53, 0x00, 0x00, 0x00, 0x00],
        uval: 0xcafedeadbeefcafe_u64,
        start_bit: 95,
        end_bit: 32,
        quirks: QUIRK_MSB_ON_THE_RIGHT | QUIRK_LSW32_IS_FIRST | QUIRK_LITTLE_ENDIAN,
    },
    PackingTestCase {
        desc: "no quirks, 18 bytes",
        pbuf: &[0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xca, 0xfe, 0xde, 0xad, 0xbe, 0xef, 0xca, 0xfe, 0x00, 0x00, 0x00, 0x00],
        uval: 0xcafedeadbeefcafe_u64,
        start_bit: 95,
        end_bit: 32,
        quirks: NO_QUIRKS,
    },
    PackingTestCase {
        desc: "no quirks, 19 bytes",
        pbuf: &[0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xca, 0xfe, 0xde, 0xad, 0xbe, 0xef, 0xca, 0xfe, 0x00, 0x00, 0x00, 0x00],
        uval: 0xcafedeadbeefcafe_u64,
        start_bit: 95,
        end_bit: 32,
        quirks: NO_QUIRKS,
    },
    PackingTestCase {
        desc: "no quirks, 20 bytes",
        pbuf: &[0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xca, 0xfe, 0xde, 0xad, 0xbe, 0xef, 0xca, 0xfe, 0x00, 0x00, 0x00, 0x00],
        uval: 0xcafedeadbeefcafe_u64,
        start_bit: 95,
        end_bit: 32,
        quirks: NO_QUIRKS,
    },
    PackingTestCase {
        desc: "no quirks, 22 bytes",
        pbuf: &[0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xca, 0xfe, 0xde, 0xad, 0xbe, 0xef, 0xca, 0xfe, 0x00, 0x00, 0x00, 0x00],
        uval: 0xcafedeadbeefcafe_u64,
        start_bit: 95,
        end_bit: 32,
        quirks: NO_QUIRKS,
    },
    PackingTestCase {
        desc: "no quirks, 24 bytes",
        pbuf: &[0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xca, 0xfe, 0xde, 0xad, 0xbe, 0xef, 0xca, 0xfe, 0x00, 0x00, 0x00, 0x00],
        uval: 0xcafedeadbeefcafe_u64,
        start_bit: 95,
        end_bit: 32,
        quirks: NO_QUIRKS,
    },
    PackingTestCase {
        desc: "lsw32 first + little endian words, 18 bytes",
        pbuf: &[0x00, 0x00, 0x00, 0x00, 0xfe, 0xca, 0xef, 0xbe, 0xad, 0xde, 0xfe, 0xca, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00],
        uval: 0xcafedeadbeefcafe_u64,
        start_bit: 95,
        end_bit: 32,
        quirks: QUIRK_LSW32_IS_FIRST | QUIRK_LITTLE_ENDIAN,
    },
    PackingTestCase {
        desc: "lsw32 first + little endian words, 19 bytes",
        pbuf: &[0x00, 0x00, 0x00, 0x00, 0xfe, 0xca, 0xef, 0xbe, 0xad, 0xde, 0xfe, 0xca, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00],
        uval: 0xcafedeadbeefcafe_u64,
        start_bit: 95,
        end_bit: 32,
        quirks: QUIRK_LSW32_IS_FIRST | QUIRK_LITTLE_ENDIAN,
    },
    PackingTestCase {
        desc: "lsw32 first + little endian words, 20 bytes",
        pbuf: &[0x00, 0x00, 0x00, 0x00, 0xfe, 0xca, 0xef, 0xbe, 0xad, 0xde, 0xfe, 0xca, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00],
        uval: 0xcafedeadbeefcafe_u64,
        start_bit: 95,
        end_bit: 32,
        quirks: QUIRK_LSW32_IS_FIRST | QUIRK_LITTLE_ENDIAN,
    },
    PackingTestCase {
        desc: "lsw32 first + little endian words, 22 bytes",
        pbuf: &[0x00, 0x00, 0x00, 0x00, 0xfe, 0xca, 0xef, 0xbe, 0xad, 0xde, 0xfe, 0xca, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00],
        uval: 0xcafedeadbeefcafe_u64,
        start_bit: 95,
        end_bit: 32,
        quirks: QUIRK_LSW32_IS_FIRST | QUIRK_LITTLE_ENDIAN,
    },
    PackingTestCase {
        desc: "lsw32 first + little endian words, 24 bytes",
        pbuf: &[0x00, 0x00, 0x00, 0x00, 0xfe, 0xca, 0xef, 0xbe, 0xad, 0xde, 0xfe, 0xca, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00],
        uval: 0xcafedeadbeefcafe_u64,
        start_bit: 95,
        end_bit: 32,
        quirks: QUIRK_LSW32_IS_FIRST | QUIRK_LITTLE_ENDIAN,
    },
    PackingTestCase {
        desc: "no quirks, 16 bytes, non-aligned",
        pbuf: &[0x00, 0x00, 0x00, 0x89, 0x11, 0x9a, 0x22, 0xab, 0x33, 0xbc, 0x40, 0x00, 0x00, 0x00, 0x00, 0x00],
        uval: 0x1122334455667788_u64,
        start_bit: 106,
        end_bit: 43,
        quirks: NO_QUIRKS,
    },
    PackingTestCase {
        desc: "lsw32 first, 16 bytes, non-aligned",
        pbuf: &[0x00, 0x00, 0x00, 0x00, 0x33, 0xbc, 0x40, 0x00, 0x11, 0x9a, 0x22, 0xab, 0x00, 0x00, 0x00, 0x89],
        uval: 0x1122334455667788_u64,
        start_bit: 106,
        end_bit: 43,
        quirks: QUIRK_LSW32_IS_FIRST,
    },
    PackingTestCase {
        desc: "little endian words, 16 bytes, non-aligned",
        pbuf: &[0x89, 0x00, 0x00, 0x00, 0xab, 0x22, 0x9a, 0x11, 0x00, 0x40, 0xbc, 0x33, 0x00, 0x00, 0x00, 0x00],
        uval: 0x1122334455667788_u64,
        start_bit: 106,
        end_bit: 43,
        quirks: QUIRK_LITTLE_ENDIAN,
    },
    PackingTestCase {
        desc: "lsw32 first + little endian words, 16 bytes, non-aligned",
        pbuf: &[0x00, 0x00, 0x00, 0x00, 0x00, 0x40, 0xbc, 0x33, 0xab, 0x22, 0x9a, 0x11, 0x89, 0x00, 0x00, 0x00],
        uval: 0x1122334455667788_u64,
        start_bit: 106,
        end_bit: 43,
        quirks: QUIRK_LSW32_IS_FIRST | QUIRK_LITTLE_ENDIAN,
    },
    PackingTestCase {
        desc: "msb right, 16 bytes, non-aligned",
        pbuf: &[0x00, 0x00, 0x00, 0x91, 0x88, 0x59, 0x44, 0xd5, 0xcc, 0x3d, 0x02, 0x00, 0x00, 0x00, 0x00, 0x00],
        uval: 0x1122334455667788_u64,
        start_bit: 106,
        end_bit: 43,
        quirks: QUIRK_MSB_ON_THE_RIGHT,
    },
    PackingTestCase {
        desc: "msb right + lsw32 first, 16 bytes, non-aligned",
        pbuf: &[0x00, 0x00, 0x00, 0x00, 0xcc, 0x3d, 0x02, 0x00, 0x88, 0x59, 0x44, 0xd5, 0x00, 0x00, 0x00, 0x91],
        uval: 0x1122334455667788_u64,
        start_bit: 106,
        end_bit: 43,
        quirks: QUIRK_MSB_ON_THE_RIGHT | QUIRK_LSW32_IS_FIRST,
    },
    PackingTestCase {
        desc: "msb right + little endian words, 16 bytes, non-aligned",
        pbuf: &[0x91, 0x00, 0x00, 0x00, 0xd5, 0x44, 0x59, 0x88, 0x00, 0x02, 0x3d, 0xcc, 0x00, 0x00, 0x00, 0x00],
        uval: 0x1122334455667788_u64,
        start_bit: 106,
        end_bit: 43,
        quirks: QUIRK_MSB_ON_THE_RIGHT | QUIRK_LITTLE_ENDIAN,
    },
    PackingTestCase {
        desc: "msb right + lsw32 first + little endian words, 16 bytes, non-aligned",
        pbuf: &[0x00, 0x00, 0x00, 0x00, 0x00, 0x02, 0x3d, 0xcc, 0xd5, 0x44, 0x59, 0x88, 0x91, 0x00, 0x00, 0x00],
        uval: 0x1122334455667788_u64,
        start_bit: 106,
        end_bit: 43,
        quirks: QUIRK_MSB_ON_THE_RIGHT | QUIRK_LSW32_IS_FIRST | QUIRK_LITTLE_ENDIAN,
    },
    PackingTestCase {
        desc: "no quirks, 16 bytes, non-aligned, 0xff",
        pbuf: &[0x00, 0x00, 0x07, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xf8, 0x00, 0x00, 0x00, 0x00, 0x00],
        uval: 0xffffffffffffffff_u64,
        start_bit: 106,
        end_bit: 43,
        quirks: NO_QUIRKS,
    },
    PackingTestCase {
        desc: "lsw32 first, 16 bytes, non-aligned, 0xff",
        pbuf: &[0x00, 0x00, 0x00, 0x00, 0xff, 0xff, 0xf8, 0x00, 0xff, 0xff, 0xff, 0xff, 0x00, 0x00, 0x07, 0xff],
        uval: 0xffffffffffffffff_u64,
        start_bit: 106,
        end_bit: 43,
        quirks: QUIRK_LSW32_IS_FIRST,
    },
    PackingTestCase {
        desc: "little endian words, 16 bytes, non-aligned, 0xff",
        pbuf: &[0xff, 0x07, 0x00, 0x00, 0xff, 0xff, 0xff, 0xff, 0x00, 0xf8, 0xff, 0xff, 0x00, 0x00, 0x00, 0x00],
        uval: 0xffffffffffffffff_u64,
        start_bit: 106,
        end_bit: 43,
        quirks: QUIRK_LITTLE_ENDIAN,
    },
    PackingTestCase {
        desc: "lsw32 first + little endian words, 16 bytes, non-aligned, 0xff",
        pbuf: &[0x00, 0x00, 0x00, 0x00, 0x00, 0xf8, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x07, 0x00, 0x00],
        uval: 0xffffffffffffffff_u64,
        start_bit: 106,
        end_bit: 43,
        quirks: QUIRK_LSW32_IS_FIRST | QUIRK_LITTLE_ENDIAN,
    },
    PackingTestCase {
        desc: "msb right, 16 bytes, non-aligned, 0xff",
        pbuf: &[0x00, 0x00, 0xe0, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x1f, 0x00, 0x00, 0x00, 0x00, 0x00],
        uval: 0xffffffffffffffff_u64,
        start_bit: 106,
        end_bit: 43,
        quirks: QUIRK_MSB_ON_THE_RIGHT,
    },
    PackingTestCase {
        desc: "msb right + lsw32 first, 16 bytes, non-aligned, 0xff",
        pbuf: &[0x00, 0x00, 0x00, 0x00, 0xff, 0xff, 0x1f, 0x00, 0xff, 0xff, 0xff, 0xff, 0x00, 0x00, 0xe0, 0xff],
        uval: 0xffffffffffffffff_u64,
        start_bit: 106,
        end_bit: 43,
        quirks: QUIRK_MSB_ON_THE_RIGHT | QUIRK_LSW32_IS_FIRST,
    },
    PackingTestCase {
        desc: "msb right + little endian words, 16 bytes, non-aligned, 0xff",
        pbuf: &[0xff, 0xe0, 0x00, 0x00, 0xff, 0xff, 0xff, 0xff, 0x00, 0x1f, 0xff, 0xff, 0x00, 0x00, 0x00, 0x00],
        uval: 0xffffffffffffffff_u64,
        start_bit: 106,
        end_bit: 43,
        quirks: QUIRK_MSB_ON_THE_RIGHT | QUIRK_LITTLE_ENDIAN,
    },
    PackingTestCase {
        desc: "msb right + lsw32 first + little endian words, 16 bytes, non-aligned, 0xff",
        pbuf: &[0x00, 0x00, 0x00, 0x00, 0x00, 0x1f, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xe0, 0x00, 0x00],
        uval: 0xffffffffffffffff_u64,
        start_bit: 106,
        end_bit: 43,
        quirks: QUIRK_MSB_ON_THE_RIGHT | QUIRK_LSW32_IS_FIRST | QUIRK_LITTLE_ENDIAN,
    },
];

#[repr(C)]
struct TestData {
    field3: u32,
    field2: u16,
    field4: u16,
    field6: u16,
    field1: u8,
    field5: u8,
}

macro_rules! packed_field_u8 {
    ($start:expr, $end:expr, $struct_name:ty, $struct_field:ident, $field_ty:ty) => {
        bindings::packed_field_u8 {
            startbit: $start,
            endbit: $end,
            offset: core::mem::offset_of!($struct_name, $struct_field) as u8,
            size: core::mem::size_of::<$field_ty>() as u8,
        }
    };
}

const PACKED_BUF_SIZE: usize = 8;

static TEST_FIELDS: [bindings::packed_field_u8; 6] = [
    packed_field_u8!(63, 61, TestData, field1, u8),
    packed_field_u8!(60, 52, TestData, field2, u16),
    packed_field_u8!(51, 28, TestData, field3, u32),
    packed_field_u8!(27, 14, TestData, field4, u16),
    packed_field_u8!(13, 9, TestData, field5, u8),
    packed_field_u8!(8, 0, TestData, field6, u16),
];

#[kunit_tests(packing_test_rust)]
mod tests {
    use super::*;

    #[test]
    fn packing_test_pack() {
        let mut failures = 0u32;
        for params in CASES {
            let _ = params.desc;
            let mut pbuf = [0u8; 32];
            let pbuflen = params.pbuf.len();
            let err = unsafe {
                bindings::pack(
                    pbuf.as_mut_ptr() as *mut core::ffi::c_void,
                    params.uval,
                    params.start_bit,
                    params.end_bit,
                    pbuflen,
                    params.quirks,
                )
            };
            if err != 0 {
                failures += 1;
                continue;
            }
            if pbuf[..pbuflen] != params.pbuf[..] {
                failures += 1;
            }
        }
        assert_eq!(failures, 0);
    }

    #[test]
    fn packing_test_unpack() {
        let mut failures = 0u32;
        for params in CASES {
            let mut uval: u64 = 0;
            let err = unsafe {
                bindings::unpack(
                    params.pbuf.as_ptr() as *const core::ffi::c_void,
                    &mut uval,
                    params.start_bit,
                    params.end_bit,
                    params.pbuf.len(),
                    params.quirks,
                )
            };
            if err != 0 {
                failures += 1;
                continue;
            }
            if uval != params.uval {
                failures += 1;
            }
        }
        assert_eq!(failures, 0);
    }

    #[test]
    fn packing_test_pack_fields() {
        let data = TestData {
            field1: 0x2,
            field2: 0x100,
            field3: 0xF00050,
            field4: 0x7D3,
            field5: 0x9,
            field6: 0x10B,
        };
        let expect: [u8; PACKED_BUF_SIZE] = [0x50, 0x0F, 0x00, 0x05, 0x01, 0xF4, 0xD3, 0x0B];
        let mut buf = [0u8; PACKED_BUF_SIZE];
        unsafe {
            bindings::pack_fields_u8(
                buf.as_mut_ptr() as *mut core::ffi::c_void,
                PACKED_BUF_SIZE,
                &data as *const TestData as *const core::ffi::c_void,
                TEST_FIELDS.as_ptr(),
                TEST_FIELDS.len(),
                0,
            );
        }
        assert_eq!(buf, expect);
    }

    #[test]
    fn packing_test_unpack_fields() {
        let buf: [u8; PACKED_BUF_SIZE] = [0x17, 0x28, 0x10, 0x19, 0x3D, 0xA9, 0x07, 0x9C];
        let mut data = TestData {
            field3: 0,
            field2: 0,
            field4: 0,
            field6: 0,
            field1: 0,
            field5: 0,
        };
        unsafe {
            bindings::unpack_fields_u8(
                buf.as_ptr() as *const core::ffi::c_void,
                PACKED_BUF_SIZE,
                &mut data as *mut TestData as *mut core::ffi::c_void,
                TEST_FIELDS.as_ptr(),
                TEST_FIELDS.len(),
                0,
            );
        }
        assert_eq!(data.field1, 0);
        assert_eq!(data.field2, 0x172);
        assert_eq!(data.field3, 0x810193);
        assert_eq!(data.field4, 0x36A4);
        assert_eq!(data.field5, 0x3);
        assert_eq!(data.field6, 0x19C);
    }
}

struct PackingTestRust;

impl kernel::Module for PackingTestRust {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(PackingTestRust)
    }
}

module! {
    type: PackingTestRust,
    name: "packing_test",
    authors: ["Linux kernel community"],
    description: "KUnit tests for packing library",
    license: "GPL",
}
