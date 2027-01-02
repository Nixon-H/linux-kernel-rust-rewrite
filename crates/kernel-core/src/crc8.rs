//! CRC8 implementation ported as a first leaf-component migration candidate.
//!
//! This is a safe Rust implementation of the algorithm in upstream Linux `lib/crc/crc8.c`.
//! The upstream implementation carries Broadcom's ISC-style permission notice and is also
//! available under GPL terms. This port preserves the externally visible table-generation and
//! incremental-CRC behaviour while replacing raw pointer/length access with safe slices.
//!
//! Verification status: host-side differential vectors only; not yet integrated into a kernel build.

/// Number of entries in a CRC8 lookup table.
pub const CRC8_TABLE_SIZE: usize = 256;

/// Initial CRC value used by Linux callers generating a CRC8.
pub const CRC8_INIT_VALUE: u8 = 0xff;

/// Fixed-size CRC8 lookup table.
pub type Crc8Table = [u8; CRC8_TABLE_SIZE];

/// Fill `table` for `polynomial` in reverse bit order (most-significant bit first).
pub fn populate_msb(table: &mut Crc8Table, polynomial: u8) {
    const MSBIT: u8 = 0x80;
    let mut t = MSBIT;
    table[0] = 0;

    let mut i = 1;
    while i < CRC8_TABLE_SIZE {
        t = (t << 1) ^ if t & MSBIT != 0 { polynomial } else { 0 };
        for j in 0..i {
            table[i + j] = table[j] ^ t;
        }
        i *= 2;
    }
}

/// Fill `table` for `polynomial` in regular bit order (least-significant bit first).
pub fn populate_lsb(table: &mut Crc8Table, polynomial: u8) {
    let mut t = 1u8;
    table[0] = 0;

    let mut i = CRC8_TABLE_SIZE >> 1;
    while i != 0 {
        t = (t >> 1) ^ if t & 1 != 0 { polynomial } else { 0 };
        let mut j = 0;
        while j < CRC8_TABLE_SIZE {
            table[i + j] = table[j] ^ t;
            j += 2 * i;
        }
        i >>= 1;
    }
}

/// Calculate or continue a CRC8 over `data` using a generated lookup table.
///
/// Passing a slice makes memory access bounds explicit and removes the pointer/length mismatch
/// class present in the C interface.
pub fn crc8(table: &Crc8Table, data: &[u8], mut crc: u8) -> u8 {
    for byte in data {
        crc = table[(crc ^ byte) as usize];
    }
    crc
}

#[cfg(test)]
mod tests {
    use super::{crc8, populate_lsb, populate_msb, Crc8Table};

    const SEQUENCE: [u8; 12] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 0xfe, 0xff];

    #[test]
    fn msb_matches_linux_reference_vectors() {
        let mut table: Crc8Table = [0; 256];
        populate_msb(&mut table, 0xd5);
        assert_eq!([table[1], table[2], table[255]], [0xd5, 0x7f, 0xf9]);
        assert_eq!(crc8(&table, &[], 0xff), 0xff);
        assert_eq!(crc8(&table, &SEQUENCE, 0xff), 0xd8);
        assert_eq!(crc8(&table, b"a", 0xff), 0x15);
        assert_eq!(crc8(&table, &SEQUENCE, 0), 0x74);
    }

    #[test]
    fn lsb_matches_linux_reference_vectors() {
        let mut table: Crc8Table = [0; 256];
        populate_lsb(&mut table, 0xab);
        assert_eq!([table[1], table[2], table[255]], [0xf7, 0xb9, 0x9f]);
        assert_eq!(crc8(&table, &SEQUENCE, 0xff), 0x17);
        assert_eq!(crc8(&table, b"a", 0xff), 0xe9);
    }

    #[test]
    fn crc_is_incremental() {
        let mut table: Crc8Table = [0; 256];
        populate_msb(&mut table, 0xd5);
        let whole = crc8(&table, &SEQUENCE, 0xff);
        let first = crc8(&table, &SEQUENCE[..5], 0xff);
        let incremental = crc8(&table, &SEQUENCE[5..], first);
        assert_eq!(whole, incremental);
    }

    struct XorShift32(u32);

    impl XorShift32 {
        fn next(&mut self) -> u32 {
            let mut x = self.0;
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            self.0 = x;
            x
        }
    }

    #[test]
    fn every_polynomial_yields_zero_table_entry_and_identity_on_empty() {
        let mut table = [0u8; 256];
        for polynomial in 0u16..256 {
            let polynomial = polynomial as u8;
            for msb in [true, false] {
                if msb {
                    populate_msb(&mut table, polynomial);
                } else {
                    populate_lsb(&mut table, polynomial);
                }
                assert_eq!(table[0], 0);
                for initial in [0u8, 0x55, 0xff] {
                    assert_eq!(crc8(&table, &[], initial), initial);
                }
            }
        }
    }

    #[test]
    fn generated_corpus_matches_chunked_and_bytewise_incremental_results() {
        let mut rng = XorShift32(0x5eed_1234);
        for _ in 0..64 {
            let polynomial = (rng.next() & 0xff) as u8;
            let msb = rng.next() & 1 == 1;
            let length = (rng.next() as usize) % 2048;
            let initial = (rng.next() & 0xff) as u8;
            let mut buffer = [0u8; 2048];
            for byte in &mut buffer[..length] {
                *byte = (rng.next() & 0xff) as u8;
            }
            let data = &buffer[..length];
            let mut table = [0u8; 256];
            if msb {
                populate_msb(&mut table, polynomial);
            } else {
                populate_lsb(&mut table, polynomial);
            }
            let whole = crc8(&table, data, initial);
            let bytewise = data.iter().fold(initial, |crc, byte| {
                crc8(&table, core::slice::from_ref(byte), crc)
            });
            assert_eq!(whole, bytewise);

            let mut chunked = initial;
            let mut offset = 0usize;
            while offset < data.len() {
                let chunk = 1 + (rng.next() as usize) % 97;
                let end = (offset + chunk).min(data.len());
                chunked = crc8(&table, &data[offset..end], chunked);
                offset = end;
            }
            assert_eq!(whole, chunked);
        }
    }
}
