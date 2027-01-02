//! Deterministic CRC8 differential-test vector generator.
//!
//! Emits a deterministic vector corpus plus a generated corpus consumed by the transcribed C
//! reference harness in `tests/reference/crc8_reference.c`. Both programs use the same xorshift32
//! sequence and generate identical output, so `scripts/differential_crc8.sh` can diff them.

use kernel_core::{crc8, populate_lsb, populate_msb, Crc8Table};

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

fn fnv1a_table(table: &Crc8Table) -> u32 {
    let mut hash: u32 = 0x811c_9dc5;
    for byte in table {
        hash ^= u32::from(*byte);
        hash = hash.wrapping_mul(0x0100_0193);
    }
    hash
}

fn table_digests() {
    let mut msb = [0u8; 256];
    let mut lsb = [0u8; 256];
    let mut msb_hash: u32 = 0x811c_9dc5;
    let mut lsb_hash: u32 = 0x811c_9dc5;
    for polynomial in 0u16..256 {
        let polynomial = polynomial as u8;
        populate_msb(&mut msb, polynomial);
        populate_lsb(&mut lsb, polynomial);
        msb_hash ^= fnv1a_table(&msb);
        msb_hash = msb_hash.wrapping_mul(0x0100_0193);
        lsb_hash ^= fnv1a_table(&lsb);
        lsb_hash = lsb_hash.wrapping_mul(0x0100_0193);
    }
    println!("tables,msb,{msb_hash:08x}");
    println!("tables,lsb,{lsb_hash:08x}");
}

fn main() {
    for (polynomial, msb) in [(0xd5u8, true), (0xabu8, false)] {
        let mut table = [0u8; 256];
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

    table_digests();

    let fixed_lengths = [0usize, 1, 2, 3, 7, 17, 63, 255, 256, 257, 1024, 4095];
    for seed in 1u32..=48 {
        let mut rng = XorShift32(seed);
        let polynomial = (rng.next() & 0xff) as u8;
        let msb = rng.next() & 1 == 1;
        let length = if seed as usize <= fixed_lengths.len() {
            fixed_lengths[seed as usize - 1]
        } else {
            (rng.next() as usize) % 4096
        };
        let initial = (rng.next() & 0xff) as u8;
        let mut data = vec![0u8; length];
        for byte in &mut data {
            *byte = (rng.next() & 0xff) as u8;
        }

        let mut table = [0u8; 256];
        if msb {
            populate_msb(&mut table, polynomial);
        } else {
            populate_lsb(&mut table, polynomial);
        }

        let oneshot = crc8(&table, &data, initial);
        let mut incremental = initial;
        let mut offset = 0usize;
        while offset < data.len() {
            let chunk = 1 + (rng.next() as usize) % 64;
            let end = (offset + chunk).min(data.len());
            incremental = crc8(&table, &data[offset..end], incremental);
            offset = end;
        }
        assert_eq!(
            oneshot, incremental,
            "chunked CRC8 diverged for seed {seed}"
        );
        println!(
            "gen,{seed},{polynomial:02x},{msb},{length},{initial:02x},{oneshot:02x},{incremental:02x}"
        );
    }
}
