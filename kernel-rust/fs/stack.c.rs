// SPDX-License-Identifier: GPL-2.0-only

//! Genuine source-level Rust port of Linux 7.3.7 `fs/stack.c`.

use kernel::bindings;

/// Upstream `void fsstack_copy_inode_size(struct inode *dst, struct inode *src)`.
///
/// # Safety
///
/// Both inode pointers must be valid.
#[no_mangle]
pub unsafe extern "C" fn fsstack_copy_inode_size(
    dst: *mut bindings::inode,
    src: *mut bindings::inode,
) {
    // SAFETY: caller supplies valid inodes; 64-bit layout needs no i_lock.
    unsafe {
        use core::sync::atomic::{AtomicI64, Ordering};
        let src_size = core::ptr::addr_of!((*src).i_size) as *const AtomicI64;
        let dst_size = core::ptr::addr_of_mut!((*dst).i_size) as *mut AtomicI64;
        let i_size = (*src_size).load(Ordering::Acquire);
        let i_blocks = (*src).i_blocks;
        (*dst_size).store(i_size, Ordering::Release);
        (*dst).i_blocks = i_blocks;
    }
}

/// Upstream `void fsstack_copy_attr_all(struct inode *dest, const struct inode *src)`.
///
/// # Safety
///
/// Both inode pointers must be valid.
#[no_mangle]
pub unsafe extern "C" fn fsstack_copy_attr_all(
    dest: *mut bindings::inode,
    src: *const bindings::inode,
) {
    // SAFETY: caller supplies valid inodes; field copies mirror upstream.
    unsafe {
        (*dest).i_mode = (*src).i_mode;
        (*dest).i_uid = (*src).i_uid;
        (*dest).i_gid = (*src).i_gid;
        (*dest).i_rdev = (*src).i_rdev;
        (*dest).i_atime_sec = (*src).i_atime_sec;
        (*dest).i_atime_nsec = (*src).i_atime_nsec;
        (*dest).i_mtime_sec = (*src).i_mtime_sec;
        (*dest).i_mtime_nsec = (*src).i_mtime_nsec;
        let ctime = bindings::timespec64 {
            tv_sec: (*src).i_ctime_sec,
            tv_nsec: ((*src).i_ctime_nsec & 0x7fff_ffff) as _,
        };
        bindings::inode_set_ctime_to_ts(dest, ctime);
        (*dest).i_blkbits = (*src).i_blkbits;
        (*dest).i_flags = (*src).i_flags;
        bindings::set_nlink(dest, (*src).__bindgen_anon_1.i_nlink);
    }
}

kernel::export_c_symbol_gpl!(fsstack_copy_inode_size);
kernel::export_c_symbol_gpl!(fsstack_copy_attr_all);
