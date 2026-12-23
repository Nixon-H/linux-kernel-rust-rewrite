// SPDX-License-Identifier: GPL-2.0
/*
 * Test cases for lib/uuid.c, migrated from lib/tests/uuid_kunit.c.
 *
 * Transcription adaptations (documented):
 * - GUID_INIT/UUID_INIT byte-order-shuffling macros transcribed as
 *   const-evaluable constructor functions with identical byte layout.
 * - guid_equal/uuid_equal static inlines transcribed as 16-byte memory
 *   comparison, matching upstream memcmp semantics.
 * - KUNIT expectations transcribed as per-test failure counters; check
 *   coverage identical.
 */

//! KUnit tests for uuid.

use kernel::bindings;
use kernel::prelude::*;

const fn guid_init(a: u32, b: u32, c: u32, d0: u8, d1: u8, d2: u8, d3: u8, d4: u8, d5: u8, d6: u8, d7: u8) -> bindings::guid_t {
    bindings::guid_t {
        b: [
            (a & 0xff) as u8,
            ((a >> 8) & 0xff) as u8,
            ((a >> 16) & 0xff) as u8,
            ((a >> 24) & 0xff) as u8,
            (b & 0xff) as u8,
            ((b >> 8) & 0xff) as u8,
            (c & 0xff) as u8,
            ((c >> 8) & 0xff) as u8,
            d0, d1, d2, d3, d4, d5, d6, d7,
        ],
    }
}

const fn uuid_init(a: u32, b: u32, c: u32, d0: u8, d1: u8, d2: u8, d3: u8, d4: u8, d5: u8, d6: u8, d7: u8) -> bindings::uuid_t {
    bindings::uuid_t {
        b: [
            ((a >> 24) & 0xff) as u8,
            ((a >> 16) & 0xff) as u8,
            ((a >> 8) & 0xff) as u8,
            (a & 0xff) as u8,
            ((b >> 8) & 0xff) as u8,
            (b & 0xff) as u8,
            ((c >> 8) & 0xff) as u8,
            (c & 0xff) as u8,
            d0, d1, d2, d3, d4, d5, d6, d7,
        ],
    }
}

struct TestUuidData {
    uuid: &'static core::ffi::CStr,
    le: bindings::guid_t,
    be: bindings::uuid_t,
}

static TEST_DATA: &[TestUuidData] = &[
    TestUuidData {
        uuid: c"c33f4995-3701-450e-9fbf-206a2e98e576",
        le: guid_init(0xc33f4995, 0x3701, 0x450e, 0x9f, 0xbf, 0x20, 0x6a, 0x2e, 0x98, 0xe5, 0x76),
        be: uuid_init(0xc33f4995, 0x3701, 0x450e, 0x9f, 0xbf, 0x20, 0x6a, 0x2e, 0x98, 0xe5, 0x76),
    },
    TestUuidData {
        uuid: c"64b4371c-77c1-48f9-8221-29f054fc023b",
        le: guid_init(0x64b4371c, 0x77c1, 0x48f9, 0x82, 0x21, 0x29, 0xf0, 0x54, 0xfc, 0x02, 0x3b),
        be: uuid_init(0x64b4371c, 0x77c1, 0x48f9, 0x82, 0x21, 0x29, 0xf0, 0x54, 0xfc, 0x02, 0x3b),
    },
    TestUuidData {
        uuid: c"0cb4ddff-a545-4401-9d06-688af53e7f84",
        le: guid_init(0x0cb4ddff, 0xa545, 0x4401, 0x9d, 0x06, 0x68, 0x8a, 0xf5, 0x3e, 0x7f, 0x84),
        be: uuid_init(0x0cb4ddff, 0xa545, 0x4401, 0x9d, 0x06, 0x68, 0x8a, 0xf5, 0x3e, 0x7f, 0x84),
    },
];

static WRONG_DATA: &[&core::ffi::CStr] = &[
    c"c33f4995-3701-450e-9fbf206a2e98e576 ", // no hyphen(s)
    c"64b4371c-77c1-48f9-8221-29f054XX023b", // invalid character(s)
    c"0cb4ddff-a545-4401-9d06-688af53e",     // not enough data
];

fn bytes_eq(a: &[u8; 16], b: &[u8; 16]) -> bool {
    a == b
}

const EINVAL: i32 = 22;

#[kunit_tests(uuid_kunit_rust)]
mod tests {
    use super::*;

    #[test]
    fn uuid_test_guid_valid() {
        let mut failures = 0u32;
        for data in TEST_DATA {
            unsafe {
                let mut le = bindings::guid_t::default();
                if bindings::guid_parse(data.uuid.as_ptr() as *const kernel::ffi::c_char, &mut le) != 0 {
                    failures += 1;
                }
                if !bytes_eq(&data.le.b, &le.b) {
                    failures += 1;
                }
            }
        }
        assert_eq!(failures, 0);
    }

    #[test]
    fn uuid_test_uuid_valid() {
        let mut failures = 0u32;
        for data in TEST_DATA {
            unsafe {
                let mut be = bindings::uuid_t::default();
                if bindings::uuid_parse(data.uuid.as_ptr() as *const kernel::ffi::c_char, &mut be) != 0 {
                    failures += 1;
                }
                if !bytes_eq(&data.be.b, &be.b) {
                    failures += 1;
                }
            }
        }
        assert_eq!(failures, 0);
    }

    #[test]
    fn uuid_test_guid_invalid() {
        let mut failures = 0u32;
        for uuid in WRONG_DATA {
            unsafe {
                let mut le = bindings::guid_t::default();
                if bindings::guid_parse(uuid.as_ptr() as *const kernel::ffi::c_char, &mut le) != -EINVAL {
                    failures += 1;
                }
            }
        }
        assert_eq!(failures, 0);
    }

    #[test]
    fn uuid_test_uuid_invalid() {
        let mut failures = 0u32;
        for uuid in WRONG_DATA {
            unsafe {
                let mut be = bindings::uuid_t::default();
                if bindings::uuid_parse(uuid.as_ptr() as *const kernel::ffi::c_char, &mut be) != -EINVAL {
                    failures += 1;
                }
            }
        }
        assert_eq!(failures, 0);
    }

    #[test]
    fn uuid_test_uuid_gen() {
        let mut failures = 0u32;
        for _ in 0..8 {
            unsafe {
                let mut u = bindings::uuid_t::default();
                bindings::uuid_gen(&mut u);
                // Version byte is byte 6 in the wire uuid_t layout.
                if u.b[6] & 0xf0 != 0x40 {
                    failures += 1;
                }
                if u.b[8] & 0xc0 != 0x80 {
                    failures += 1;
                }
            }
        }
        assert_eq!(failures, 0);
    }

    #[test]
    fn uuid_test_guid_gen() {
        let mut failures = 0u32;
        for _ in 0..8 {
            unsafe {
                let mut g = bindings::guid_t::default();
                bindings::guid_gen(&mut g);
                // Version byte is byte 7 in the byte-swapped guid_t layout.
                if g.b[7] & 0xf0 != 0x40 {
                    failures += 1;
                }
                if g.b[8] & 0xc0 != 0x80 {
                    failures += 1;
                }
            }
        }
        assert_eq!(failures, 0);
    }

    #[test]
    fn uuid_test_generate_random_uuid() {
        let mut failures = 0u32;
        for _ in 0..8 {
            unsafe {
                let mut buf = [0u8; 16];
                bindings::generate_random_uuid(buf.as_mut_ptr());
                if buf[6] & 0xf0 != 0x40 {
                    failures += 1;
                }
                if buf[8] & 0xc0 != 0x80 {
                    failures += 1;
                }
            }
        }
        assert_eq!(failures, 0);
    }

    #[test]
    fn uuid_test_generate_random_guid() {
        let mut failures = 0u32;
        for _ in 0..8 {
            unsafe {
                let mut buf = [0u8; 16];
                bindings::generate_random_guid(buf.as_mut_ptr());
                if buf[7] & 0xf0 != 0x40 {
                    failures += 1;
                }
                if buf[8] & 0xc0 != 0x80 {
                    failures += 1;
                }
            }
        }
        assert_eq!(failures, 0);
    }
}

struct UuidKunitRust;

impl kernel::Module for UuidKunitRust {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        Ok(UuidKunitRust)
    }
}

module! {
    type: UuidKunitRust,
    name: "uuid_kunit",
    authors: ["Andy Shevchenko <andriy.shevchenko@linux.intel.com>"],
    description: "Test cases for lib/uuid.c module",
    license: "GPL",
}
