// SPDX-License-Identifier: GPL-2.0

//! Genuine source-level Rust port of Linux 7.3.7 `fs/ramfs/file-mmu.c`.


use kernel::bindings;

/// Synchronisation wrapper for the file-operations static.
#[allow(dead_code)]
pub struct SyncFileOps(bindings::file_operations);
unsafe impl Sync for SyncFileOps {}

/// Synchronisation wrapper for the inode-operations static.
#[allow(dead_code)]
pub struct SyncInodeOps(bindings::inode_operations);
unsafe impl Sync for SyncInodeOps {}

unsafe extern "C" fn ramfs_mmu_get_unmapped_area(
    file: *mut bindings::file,
    addr: usize,
    len: usize,
    pgoff: usize,
    flags: usize,
) -> usize {
    // SAFETY: forwards the caller's valid mapping arguments to the VFS helper.
    unsafe { bindings::mm_get_unmapped_area(file, addr, len, pgoff, flags) }
}

/// Upstream `const struct file_operations ramfs_file_operations`.
#[no_mangle]
#[allow(non_upper_case_globals)]
pub static ramfs_file_operations: SyncFileOps = {
    // SAFETY: explicit designated initializer fields match upstream.
    let mut ops: bindings::file_operations = unsafe { core::mem::zeroed() };
    ops.read_iter = Some(bindings::generic_file_read_iter);
    ops.write_iter = Some(bindings::generic_file_write_iter);
    ops.mmap_prepare = Some(bindings::generic_file_mmap_prepare);
    ops.fsync = Some(bindings::noop_fsync);
    ops.splice_read = Some(bindings::filemap_splice_read);
    ops.splice_write = Some(bindings::iter_file_splice_write);
    ops.llseek = Some(bindings::generic_file_llseek);
    ops.get_unmapped_area = Some(ramfs_mmu_get_unmapped_area);
    SyncFileOps(ops)
};

/// Upstream `const struct inode_operations ramfs_file_inode_operations`.
#[no_mangle]
#[allow(non_upper_case_globals)]
pub static ramfs_file_inode_operations: SyncInodeOps = {
    // SAFETY: explicit designated initializer fields match upstream.
    let mut ops: bindings::inode_operations = unsafe { core::mem::zeroed() };
    ops.setattr = Some(bindings::simple_setattr);
    ops.getattr = Some(bindings::simple_getattr);
    SyncInodeOps(ops)
};
