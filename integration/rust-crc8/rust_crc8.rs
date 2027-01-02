// SPDX-License-Identifier: GPL-2.0

//! CRC8 Option-B integration experiment.
//!
//! Implements the upstream `lib/crc/crc8.c` behaviour in safe Rust inside a Rust-for-Linux
//! kernel module. The module runs the Rust implementation and the exported C implementation on
//! the same generated corpus during init and refuses to load if their outputs diverge. The C
//! implementation remains the one used by existing C callers; this experiment validates the
//! Rust API before any migration credit is claimed.

use kernel::prelude::*;

module! {
    type: RustCrc8,
    name: "rust_crc8",
    authors: ["Linux Kernel Rust Rewrite Project"],
    description: "CRC8 Rust implementation versus upstream C differential experiment",
    license: "GPL",
}

const TABLE_SIZE: usize = 256;

fn populate_msb(table: &mut [u8; TABLE_SIZE], polynomial: u8) {
    const MSBIT: u8 = 0x80;
    let mut t = MSBIT;
    table[0] = 0;

    let mut i = 1;
    while i < TABLE_SIZE {
        t = (t << 1) ^ if t & MSBIT != 0 { polynomial } else { 0 };
        for j in 0..i {
            table[i + j] = table[j] ^ t;
        }
        i *= 2;
    }
}

fn populate_lsb(table: &mut [u8; TABLE_SIZE], polynomial: u8) {
    let mut t = 1u8;
    table[0] = 0;

    let mut i = TABLE_SIZE >> 1;
    while i != 0 {
        t = (t >> 1) ^ if t & 1 != 0 { polynomial } else { 0 };
        let mut j = 0;
        while j < TABLE_SIZE {
            table[i + j] = table[j] ^ t;
            j += 2 * i;
        }
        i >>= 1;
    }
}

fn calculate(table: &[u8; TABLE_SIZE], data: &[u8], mut crc: u8) -> u8 {
    for byte in data {
        crc = table[(crc ^ byte) as usize];
    }
    crc
}

unsafe extern "C" {
    fn crc8_populate_msb(table: *mut u8, polynomial: u8);
    fn crc8_populate_lsb(table: *mut u8, polynomial: u8);
    #[link_name = "crc8"]
    fn c_crc8(table: *const u8, pdata: *const u8, nbytes: usize, crc: u8) -> u8;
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

fn differential_cases() -> Result<usize> {
    let mut cases = 0usize;
    let mut rng = XorShift32(0x5eed_1234);
    let mut data = [0u8; 1024];

    for _ in 0..64 {
        let polynomial = (rng.next() & 0xff) as u8;
        let msb = rng.next() & 1 == 1;
        let length = (rng.next() as usize) % data.len();
        let initial = (rng.next() & 0xff) as u8;
        for byte in &mut data[..length] {
            *byte = (rng.next() & 0xff) as u8;
        }

        let mut rust_table = [0u8; TABLE_SIZE];
        let mut c_table = [0u8; TABLE_SIZE];
        if msb {
            populate_msb(&mut rust_table, polynomial);
            // SAFETY: both tables are valid for the exported C initialiser's 256-byte contract.
            unsafe { crc8_populate_msb(c_table.as_mut_ptr(), polynomial) };
        } else {
            populate_lsb(&mut rust_table, polynomial);
            // SAFETY: both tables are valid for the exported C initialiser's 256-byte contract.
            unsafe { crc8_populate_lsb(c_table.as_mut_ptr(), polynomial) };
        }
        if rust_table != c_table {
            pr_err!("rust_crc8: table mismatch for polynomial {:#04x}\n", polynomial);
            return Err(EINVAL);
        }

        let rust_value = calculate(&rust_table, &data[..length], initial);
        // SAFETY: both slices are valid for their stated lengths and do not alias the table.
        let c_value = unsafe {
            c_crc8(
                c_table.as_ptr(),
                data.as_ptr(),
                length,
                initial,
            )
        };
        if rust_value != c_value {
            pr_err!(
                "rust_crc8: crc mismatch poly={:#04x} msb={} len={} initial={:#04x} rust={:#04x} c={:#04x}\n",
                polynomial,
                msb,
                length,
                initial,
                rust_value,
                c_value
            );
            return Err(EINVAL);
        }
        cases += 1;
    }
    Ok(cases)
}

struct RustCrc8;

impl kernel::Module for RustCrc8 {
    fn init(_module: &'static ThisModule) -> Result<Self> {
        let sequence: [u8; 12] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 0xfe, 0xff];
        let mut table = [0u8; TABLE_SIZE];
        populate_msb(&mut table, 0xd5);
        let vector = calculate(&table, &sequence, 0xff);
        if vector != 0xd8 {
            pr_err!("rust_crc8: reference vector mismatch: {:#04x}\n", vector);
            return Err(EINVAL);
        }

        let cases = differential_cases()?;
        pr_info!(
            "rust_crc8: differential_ok=1 vector={:#04x} cases={}\n",
            vector,
            cases
        );
        Ok(RustCrc8)
    }
}
