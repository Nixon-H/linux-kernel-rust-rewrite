//! Deterministic CRC8 differential-test vector generator.

use kernel_core::{crc8, populate_lsb, populate_msb, Crc8Table};

fn main() {
    for (polynomial, msb) in [(0xd5u8, true), (0xabu8, false)] {
        let mut table: Crc8Table = [0; 256];
        if msb {
            populate_msb(&mut table, polynomial);
        } else {
            populate_lsb(&mut table, polynomial);
        }
        for length in [0usize, 1, 2, 17, 255, 1024] {
            let data: Vec<u8> = (0..length)
                .map(|index| (index.wrapping_mul(37).wrapping_add(index / 3)) as u8)
                .collect();
            for initial in [0u8, 0xff, 0xa5] {
                println!(
                    "{polynomial:02x},{msb},{length},{initial:02x},{:02x}",
                    crc8(&table, &data, initial)
                );
            }
        }
    }
}
