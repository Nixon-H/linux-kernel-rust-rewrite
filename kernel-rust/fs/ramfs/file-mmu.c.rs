// SPDX-License-Identifier: GPL-2.0
//! Pure-Rust migration of Linux 7.3.7 fs/ramfs/file-mmu.c — exact transcription.
//! No C fallback implementation, no C export shim, and no object-level byte transcription.
//!
//! This unit is almost pure structure composition: two const operations tables
//! plus one pass-through wrapper. Layout fidelity derives from generated bindings,
//! which carry migration-config struct layouts exactly (file_operations 272 bytes,
//! inode_operations 256 bytes in the migration configuration). All referenced
//! helper functions are non-inline externs — the unit contains no inline expansion
//! semantics beyond the single tail-call wrapper.
//!
//! Config note: the table composition is config-invariant within the kernel's
//! supported configurations for this unit — file_operations/inode_operations
//! members used here exist unconditionally.

use kernel::bindings;
use kernel::prelude::*;

// ── ramfs_mmu_get_unmapped_area (static upstream — global ELF here, documented) ──
//
// Upstream:
//   static unsigned long ramfs_mmu_get_unmapped_area(struct file *file,
//       unsigned long addr, unsigned long len, unsigned long pgoff,
//       unsigned long flags)
//   {
//       return mm_get_unmapped_area(file, addr, len, pgoff, flags);
//   }
//
// `mm_get_unmapped_area` is a non-inline extern (mm/mmap.c); the wrapper is a
// tail call exactly as in the migration object.
#[no_mangle]
unsafe extern "C" fn ramfs_mmu_get_unmapped_area(
    file: *mut bindings::file,
    addr: usize,
    len: usize,
    pgoff: usize,
    flags: usize,
) -> usize {
    unsafe { bindings::mm_get_unmapped_area(file, addr, len, pgoff, flags) }
}

// ── Interior-sync wrappers for the immutable const tables ─────────────────────
// file_operations/inode_operations contain raw pointers and are not Sync;
// upstream objects are `const` — immutable for their entire lifetime.
#[repr(transparent)]
/// Sync wrapper for the immutable file-operations table.
pub struct RamfsFileOpsSync(bindings::file_operations);
unsafe impl Sync for RamfsFileOpsSync {}

#[repr(transparent)]
/// Sync wrapper for the immutable inode-operations table.
pub struct RamfsInodeOpsSync(bindings::inode_operations);
unsafe impl Sync for RamfsInodeOpsSync {}

// ── ramfs_file_operations (.rodata, 272 bytes migration layout) ───────────────
//
// Upstream initializer order and member set exact:
//   .read_iter = generic_file_read_iter,
//   .write_iter = generic_file_write_iter,
//   .mmap_prepare = generic_file_mmap_prepare,
//   .fsync = noop_fsync,
//   .splice_read = filemap_splice_read,
//   .splice_write = iter_file_splice_write,
//   .llseek = generic_file_llseek,
//   .get_unmapped_area = ramfs_mmu_get_unmapped_area,
// Every other member zero/NULL — padding zeroed because the composition starts
// from zeroed storage exactly as the pristine object's rodata payload does.
#[no_mangle]
#[allow(non_upper_case_globals)]
/// Upstream `const struct file_operations ramfs_file_operations`.
pub static ramfs_file_operations: RamfsFileOpsSync = {
    // SAFETY: all-zero is valid for every member (null pointers, None options,
    // zero scalars); no reference is created.
    let mut fop: bindings::file_operations = unsafe { core::mem::zeroed() };
    fop.read_iter = Some(bindings::generic_file_read_iter);
    fop.write_iter = Some(bindings::generic_file_write_iter);
    fop.mmap_prepare = Some(bindings::generic_file_mmap_prepare);
    fop.fsync = Some(bindings::noop_fsync);
    fop.splice_read = Some(bindings::filemap_splice_read);
    fop.splice_write = Some(bindings::iter_file_splice_write);
    fop.llseek = Some(bindings::generic_file_llseek);
    fop.get_unmapped_area = Some(ramfs_mmu_get_unmapped_area as unsafe extern "C" fn(_, _, _, _, _) -> _);
    RamfsFileOpsSync(fop)
};

// ── ramfs_file_inode_operations (.rodata, 256 bytes migration layout) ─────────
//
// Upstream initializer exact:
//   .setattr = simple_setattr,
//   .getattr = simple_getattr,
#[no_mangle]
#[allow(non_upper_case_globals)]
/// Upstream `const struct inode_operations ramfs_file_inode_operations`.
pub static ramfs_file_inode_operations: RamfsInodeOpsSync = {
    // SAFETY: all-zero valid as above.
    let mut iop: bindings::inode_operations = unsafe { core::mem::zeroed() };
    iop.setattr = Some(bindings::simple_setattr);
    iop.getattr = Some(bindings::simple_getattr);
    RamfsInodeOpsSync(iop)
};

// ── KUnit behavioral validation ───────────────────────────────────────────────
#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(ramfs_file_mmu_rust)]
mod kunit_tests {
    use super::*;

    // Test 1: the file-operations table carries the exact member composition.
    #[test]
    fn file_operations_composition() {
        let fop = unsafe { &*(core::ptr::addr_of!(ramfs_file_operations) as *const bindings::file_operations) };
        assert!(fop.read_iter.is_some());
        assert!(fop.write_iter.is_some());
        assert!(fop.mmap_prepare.is_some());
        assert!(fop.fsync.is_some());
        assert!(fop.splice_read.is_some());
        assert!(fop.splice_write.is_some());
        assert!(fop.llseek.is_some());
        assert!(fop.get_unmapped_area.is_some());
        // members upstream leaves null:
        assert!(fop.owner.is_null());
        assert!(fop.open.is_none());
        assert!(fop.release.is_none());
        assert!(fop.mmap.is_none());
    }

    // Test 2: the inode-operations table composition.
    #[test]
    fn inode_operations_composition() {
        let iop = unsafe { &*(core::ptr::addr_of!(ramfs_file_inode_operations) as *const bindings::inode_operations) };
        assert!(iop.setattr.is_some());
        assert!(iop.getattr.is_some());
        assert!(iop.lookup.is_none());
        assert!(iop.create.is_none());
    }

    // Test 3: the unmapped-area wrapper exists at the exact interface signature.
    #[test]
    fn wrapper_interface() {
        let _f: unsafe extern "C" fn(
            *mut bindings::file,
            usize,
            usize,
            usize,
            usize,
        ) -> usize = ramfs_mmu_get_unmapped_area;
    }
}
