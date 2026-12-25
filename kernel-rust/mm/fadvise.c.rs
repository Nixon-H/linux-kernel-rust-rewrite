// SPDX-License-Identifier: GPL-2.0
//! mm/fadvise.c — exact Rust transcription.
//!
//! Config-verified compositions:
//! - `CONFIG_ADVISE_SYSCALLS` is off: ksys/fadvise syscall bodies are absent
//!   exactly as upstream.
//! - `CONFIG_FS_DAX` is off: `IS_DAX(inode)` is compile-time false, leaving
//!   only the noop_backing_dev_info comparison in the no-op-device path.
//! - spin_lock/unlock lower directly to `_raw_spin_lock`/`_raw_spin_unlock`
//!   (lockdep and tracing compositions are config-empty).
//! - force_page_cache_readahead materializes readahead_control exactly as
//!   DEFINE_READAHEAD and invokes `force_page_cache_ra`.
//! - Both exports are plain EXPORT_SYMBOL (zero license quads), source order
//!   generic_fadvise then vfs_fadvise; addressable entries reverse that order
//!   with pristine UNIQUE_ID numbers 495/494.

#![allow(missing_docs)]
#![allow(improper_ctypes)]

use kernel::bindings;
use kernel::ffi::{c_int, c_ulong};

unsafe extern "C" {
    fn inode_to_bdi(inode: *mut bindings::inode) -> *mut bindings::backing_dev_info;
    static noop_backing_dev_info: bindings::backing_dev_info;
    fn force_page_cache_ra(ractl: *mut bindings::readahead_control, nr: c_ulong);
    fn mapping_try_invalidate(
        mapping: *mut bindings::address_space,
        start: c_ulong,
        end: c_ulong,
        nr_failed: *mut c_ulong,
    ) -> c_ulong;
    fn lru_add_drain();
}

const ESPIPE: c_int = 29;
const EINVAL: c_int = 22;
const PAGE_SHIFT_C: c_ulong = 12;
const PAGE_SIZE_C: i64 = 0x1000;
const PAGE_OFFSET_MASK: c_ulong = 0xfff;
const S_IFMT: u16 = 0xf000;
const S_IFIFO: u16 = 0x1000;
const FMODE_RANDOM: u32 = 1 << 12;
const FMODE_NOREUSE: u32 = 1 << 23;

const POSIX_FADV_NORMAL: c_int = 0;
const POSIX_FADV_RANDOM: c_int = 1;
const POSIX_FADV_SEQUENTIAL: c_int = 2;
const POSIX_FADV_WILLNEED: c_int = 3;
const POSIX_FADV_DONTNEED: c_int = 4;
const POSIX_FADV_NOREUSE: c_int = 5;

#[inline(always)]
unsafe fn file_inode(file: *const bindings::file) -> *mut bindings::inode {
    unsafe { (*file).f_inode }
}

#[inline(always)]
unsafe fn file_ra_ptr(file: *mut bindings::file) -> *mut bindings::file_ra_state {
    unsafe { core::ptr::addr_of_mut!((*file).__bindgen_anon_3.f_ra) }
}

#[inline(always)]
unsafe fn spin_lock_file(file: *mut bindings::file) {
    unsafe {
        bindings::_raw_spin_lock(
            core::ptr::addr_of_mut!((*file).f_lock) as *mut bindings::raw_spinlock_t,
        )
    };
}

#[inline(always)]
unsafe fn spin_unlock_file(file: *mut bindings::file) {
    unsafe {
        bindings::_raw_spin_unlock(
            core::ptr::addr_of_mut!((*file).f_lock) as *mut bindings::raw_spinlock_t,
        )
    };
}

/// generic_fadvise — exact upstream control flow and arithmetic widths.
///
/// # Safety
///
/// `file` must be a valid open struct file, as required by the upstream VFS
/// entry point.
#[no_mangle]
pub unsafe extern "C" fn generic_fadvise(
    file: *mut bindings::file,
    offset: i64,
    len: i64,
    advice: c_int,
) -> c_int {
    let inode = unsafe { file_inode(file) };
    if (unsafe { (*inode).i_mode } & S_IFMT) == S_IFIFO {
        return -ESPIPE;
    }

    let mapping = unsafe { (*file).f_mapping };
    if mapping.is_null() || len < 0 || offset < 0 {
        return -EINVAL;
    }

    let bdi = unsafe { inode_to_bdi((*mapping).host) };
    if bdi == core::ptr::addr_of!(noop_backing_dev_info) as *mut bindings::backing_dev_info {
        match advice {
            POSIX_FADV_NORMAL
            | POSIX_FADV_RANDOM
            | POSIX_FADV_SEQUENTIAL
            | POSIX_FADV_WILLNEED
            | POSIX_FADV_NOREUSE
            | POSIX_FADV_DONTNEED => {}
            _ => return -EINVAL,
        }
        return 0;
    }

    // Unsigned wrapping addition exactly as upstream's overflow-safe byte-end
    // computation; comparisons remain loff_t-signed.
    let mut endbyte = (offset as u64).wrapping_add(len as u64) as i64;
    if len == 0 || endbyte < len {
        endbyte = i64::MAX;
    } else {
        endbyte = endbyte.wrapping_sub(1);
    }

    match advice {
        POSIX_FADV_NORMAL => {
            unsafe {
                (*file).__bindgen_anon_3.f_ra.ra_pages = (*bdi).ra_pages as u32;
                spin_lock_file(file);
                (*file).f_mode &= !(FMODE_RANDOM | FMODE_NOREUSE);
                spin_unlock_file(file);
            }
        }
        POSIX_FADV_RANDOM => {
            unsafe {
                spin_lock_file(file);
                (*file).f_mode |= FMODE_RANDOM;
                spin_unlock_file(file);
            }
        }
        POSIX_FADV_SEQUENTIAL => {
            unsafe {
                (*file).__bindgen_anon_3.f_ra.ra_pages =
                    ((*bdi).ra_pages as u32).wrapping_mul(2);
                spin_lock_file(file);
                (*file).f_mode &= !FMODE_RANDOM;
                spin_unlock_file(file);
            }
        }
        POSIX_FADV_WILLNEED => {
            let start_index = (offset >> PAGE_SHIFT_C) as c_ulong;
            let end_index = (endbyte >> PAGE_SHIFT_C) as c_ulong;
            let mut nrpages = end_index.wrapping_sub(start_index).wrapping_add(1);
            if nrpages == 0 {
                nrpages = c_ulong::MAX;
            }

            let mut ractl: bindings::readahead_control = unsafe { core::mem::zeroed() };
            ractl.file = file;
            ractl.mapping = mapping;
            ractl.ra = unsafe { file_ra_ptr(file) };
            ractl._index = start_index;
            unsafe { force_page_cache_ra(core::ptr::addr_of_mut!(ractl), nrpages) };
        }
        POSIX_FADV_NOREUSE => {
            unsafe {
                spin_lock_file(file);
                (*file).f_mode |= FMODE_NOREUSE;
                spin_unlock_file(file);
            }
        }
        POSIX_FADV_DONTNEED => {
            unsafe { bindings::filemap_flush_range(mapping, offset, endbyte) };

            // First and last FULL page; unsigned pgoff arithmetic throughout.
            let start_index = ((offset.wrapping_add(PAGE_SIZE_C - 1)) >> PAGE_SHIFT_C) as c_ulong;
            let mut end_index = (endbyte >> PAGE_SHIFT_C) as c_ulong;

            if (endbyte as c_ulong & PAGE_OFFSET_MASK) != PAGE_OFFSET_MASK
                && endbyte != unsafe { (*inode).i_size }.wrapping_sub(1)
            {
                if end_index == 0 {
                    return 0;
                }
                end_index = end_index.wrapping_sub(1);
            }

            if end_index >= start_index {
                let mut nr_failed: c_ulong = 0;
                unsafe { lru_add_drain() };
                unsafe {
                    mapping_try_invalidate(
                        mapping,
                        start_index,
                        end_index,
                        core::ptr::addr_of_mut!(nr_failed),
                    )
                };
                if nr_failed != 0 {
                    unsafe { bindings::lru_add_drain_all() };
                    unsafe { bindings::invalidate_mapping_pages(mapping, start_index, end_index) };
                }
            }
        }
        _ => return -EINVAL,
    }
    0
}

/// vfs_fadvise — file-operations fadvise hook or generic fallback.
///
/// # Safety
///
/// `file` must be a valid open struct file.
#[no_mangle]
pub unsafe extern "C" fn vfs_fadvise(
    file: *mut bindings::file,
    offset: i64,
    len: i64,
    advice: c_int,
) -> c_int {
    let fadvise = unsafe { (*(*file).f_op).fadvise };
    match fadvise {
        Some(f) => unsafe { f(file, offset, len, advice) },
        None => unsafe { generic_fadvise(file, offset, len, advice) },
    }
}

// Export metadata: two plain EXPORT_SYMBOL records in upstream order, then
// __ADDRESSABLE entries in reverse order with the pristine unique ids.
core::arch::global_asm!(
    ".section \".export_symbol\",\"a\"",
    "__export_symbol_generic_fadvise:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad generic_fadvise",
    "__export_symbol_vfs_fadvise:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad vfs_fadvise",
    ".previous",
    ".section \".discard.addressable\",\"aw\"",
    ".balign 8",
    "__UNIQUE_ID_addressable_vfs_fadvise_495:",
    ".quad vfs_fadvise",
    "__UNIQUE_ID_addressable_generic_fadvise_494:",
    ".quad generic_fadvise",
    ".previous",
);
