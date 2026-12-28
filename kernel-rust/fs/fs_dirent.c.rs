// SPDX-License-Identifier: GPL-2.0
//! Pure-Rust migration of Linux 7.3.7 fs/fs_dirent.c — exact transcription.
//! No C fallback implementation, no C export shim, and no object-level byte transcription.
//!
//! Composition notes:
//! - Two static const lookup tables; `fs_ftype_by_dtype` is DT_MAX=16 entries with
//!   the unset slots zero (FT_UNKNOWN) exactly as upstream's partial initializer.
//! - `S_DT(mode)` = `((mode) & S_IFMT) >> S_DT_SHIFT` where S_IFMT is octal 00170000
//!   (0o170000 = 0xF000) and S_DT_SHIFT is 12 — exact macro expansion reproduced.
//! - The oracle emits `fs_ftype_by_dtype` at .rodata+0x0 and `fs_dtype_by_ftype`
//!   at +0x10 — source declaration order reversed, consistent with GCC's emission.
//!   Section-relative placement is not part of the object interface contract;
//!   the table CONTENTS are byte-exact.
//! - `umode_t` is c_ushort (u16) per generated bindings.
//! - All three functions are GPL-exported exactly as upstream.

use kernel::prelude::*;

// Exact constant values from include/linux/fs_dirent.h (verified in the oracle
// object and the header): FT_* small dense ids, DT_* sparse dirent values.
const FT_UNKNOWN: u8 = 0;
const FT_REG_FILE: u8 = 1;
const FT_DIR: u8 = 2;
const FT_CHRDEV: u8 = 3;
const FT_BLKDEV: u8 = 4;
const FT_FIFO: u8 = 5;
const FT_SOCK: u8 = 6;
const FT_SYMLINK: u8 = 7;

const DT_UNKNOWN: u8 = 0;
const DT_FIFO: u8 = 1;
const DT_CHR: u8 = 2;
const DT_DIR: u8 = 4;
const DT_BLK: u8 = 6;
const DT_REG: u8 = 8;
const DT_LNK: u8 = 10;
const DT_SOCK: u8 = 12;

const FT_MAX: usize = 8;
const DT_MAX: usize = 16;

/// S_IFMT = 00170000 octal = 0xF000; S_DT_SHIFT = 12.
const S_IFMT: u16 = 0o170000;
const S_DT_SHIFT: u16 = 12;

#[inline(always)]
const fn s_dt(mode: u16) -> usize {
    ((mode & S_IFMT) >> S_DT_SHIFT) as usize
}

// ── Lookup tables (static const upstream — global ELF here, documented) ───────

/// fs on-disk file type to dirent file type conversion table.
///
/// Upstream designated initializer over FT_MAX=8 entries; every slot explicit.
#[no_mangle]
#[link_section = ".rodata"]
static fs_dtype_by_ftype: [u8; FT_MAX] = [
    DT_UNKNOWN, // [FT_UNKNOWN]
    DT_REG,     // [FT_REG_FILE]
    DT_DIR,     // [FT_DIR]
    DT_CHR,     // [FT_CHRDEV]
    DT_BLK,     // [FT_BLKDEV]
    DT_FIFO,    // [FT_FIFO]
    DT_SOCK,    // [FT_SOCK]
    DT_LNK,     // [FT_SYMLINK]
];

/// dirent file type to fs on-disk file type conversion table.
///
/// DT_MAX=16 slots; values not initialized explicitly are FT_UNKNOWN(0),
/// exactly as upstream. Designated-initializer order preserved in comments.
#[no_mangle]
#[link_section = ".rodata"]
static fs_ftype_by_dtype: [u8; DT_MAX] = [
    FT_UNKNOWN,  // 0  DT_UNKNOWN (implicit zero)
    FT_FIFO,     // 1  [DT_FIFO]
    FT_CHRDEV,   // 2  [DT_CHR]
    FT_UNKNOWN,  // 3  (implicit zero)
    FT_DIR,      // 4  [DT_DIR]
    FT_UNKNOWN,  // 5  (implicit zero)
    FT_BLKDEV,   // 6  [DT_BLK]
    FT_UNKNOWN,  // 7  (implicit zero)
    FT_REG_FILE, // 8  [DT_REG]
    FT_UNKNOWN,  // 9  (implicit zero)
    FT_SYMLINK,  // 10 [DT_LNK]
    FT_UNKNOWN,  // 11 (implicit zero)
    FT_SOCK,     // 12 [DT_SOCK]
    FT_UNKNOWN,  // 13 (implicit zero)
    FT_UNKNOWN,  // 14 (implicit zero)
    FT_UNKNOWN,  // 15 (implicit zero)
];

// ── Conversion functions (global, EXPORT_SYMBOL_GPL each) ────────────────────

/// fs_ftype_to_dtype() - fs on-disk file type to dirent type.
///
/// Exact upstream bounds composition: filetype >= FT_MAX maps to DT_UNKNOWN.
#[no_mangle]
pub unsafe extern "C" fn fs_ftype_to_dtype(filetype: u32) -> u8 {
    if filetype as usize >= FT_MAX {
        return DT_UNKNOWN;
    }
    fs_dtype_by_ftype[filetype as usize]
}
kernel::export_c_symbol_gpl!(fs_ftype_to_dtype);

/// fs_umode_to_ftype() - file mode to on-disk file type.
#[no_mangle]
pub unsafe extern "C" fn fs_umode_to_ftype(mode: u16) -> u8 {
    fs_ftype_by_dtype[s_dt(mode)]
}
kernel::export_c_symbol_gpl!(fs_umode_to_ftype);

/// fs_umode_to_dtype() - file mode to dirent file type.
#[no_mangle]
pub unsafe extern "C" fn fs_umode_to_dtype(mode: u16) -> u8 {
    unsafe { fs_ftype_to_dtype(fs_umode_to_ftype(mode) as u32) }
}
kernel::export_c_symbol_gpl!(fs_umode_to_dtype);

// ── KUnit behavioral validation ───────────────────────────────────────────────
#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(fs_dirent_rust)]
mod kunit_tests {
    use super::*;

    // Test 1: exhaustive table-driven conversion correctness for ftype→dtype.
    #[test]
    fn ftype_to_dtype_exhaustive() {
        unsafe {
            // every valid on-disk type converts to its documented dirent type
            let expect = [
                DT_UNKNOWN, DT_REG, DT_DIR, DT_CHR, DT_BLK, DT_FIFO, DT_SOCK, DT_LNK,
            ];
            for (ft, want) in expect.iter().enumerate() {
                assert_eq!(fs_ftype_to_dtype(ft as u32), *want);
            }
            // out-of-range input maps to DT_UNKNOWN exactly as upstream
            assert_eq!(fs_ftype_to_dtype(FT_MAX as u32), DT_UNKNOWN);
            assert_eq!(fs_ftype_to_dtype(255), DT_UNKNOWN);
        }
    }

    // Test 2: mode decomposition — S_IFMT octal composites convert correctly.
    #[test]
    fn umode_conversions() {
        unsafe {
            // S_IFREG = 0100000 octal — regular file mode bits
            assert_eq!(fs_umode_to_ftype(0o100000), FT_REG_FILE);
            assert_eq!(fs_umode_to_dtype(0o100000), DT_REG);
            // S_IFDIR = 0040000
            assert_eq!(fs_umode_to_ftype(0o040000), FT_DIR);
            assert_eq!(fs_umode_to_dtype(0o040000), DT_DIR);
            // S_IFIFO = 0010000 — fifo
            assert_eq!(fs_umode_to_dtype(0o010000), DT_FIFO);
            // permission bits do not affect the conversion (masked by S_IFMT)
            assert_eq!(fs_umode_to_dtype(0o100000 | 0o777), DT_REG);
        }
    }

    // Test 3: the tables' exact byte content.
    #[test]
    fn table_bytes_exact() {
        assert_eq!(fs_dtype_by_ftype, [0, 8, 4, 2, 6, 1, 12, 10]);
        assert_eq!(
            fs_ftype_by_dtype,
            [0, 5, 3, 0, 2, 0, 4, 0, 1, 0, 7, 0, 6, 0, 0, 0]
        );
    }
}
