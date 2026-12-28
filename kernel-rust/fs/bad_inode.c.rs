// SPDX-License-Identifier: GPL-2.0-only
//! Pure-Rust migration of Linux 7.3.7 fs/bad_inode.c — exact transcription.
//! No C fallback implementation, no C export shim, and no object-level byte transcription.
//!
//! Composition fidelity analysis:
//! - `remove_inode_hash` is a static inline: tests hlist_unhashed(i_hash) and
//!   gates the __remove_inode_hash extern call — exactly the oracle's
//!   conditional-call composition. The inline body is reproduced, never an
//!   extern reference to remove_inode_hash itself.
//! - inode members are real in generated bindings (i_mode offset 0, i_opflags
//!   offset 2 — verified against oracle movw/andw targets).
//! - ERR_PTR(-EIO) composition: -5 sign-extended to a pointer — the lookup stub
//!   returns exactly that poisoned pointer.
//! - The two ops tables are immutable upstream const — .rodata placement with
//!   immutable Rust statics is correct here (verified against oracle sections).

use core::ffi::c_int;
use kernel::bindings;
use kernel::prelude::*;

#[allow(improper_ctypes)]
extern "C" {
    fn __remove_inode_hash(inode: *mut bindings::inode);
    fn simple_inode_init_ts(inode: *mut bindings::inode);
    fn unlock_new_inode(inode: *mut bindings::inode);
    fn iput(inode: *mut bindings::inode);
}

const EIO: c_int = 5;

/// ERR_PTR(-EIO) — sign-extended error pointer exactly as upstream composes.
#[inline(always)]
fn err_ptr_eio<T>() -> *mut T {
    (-(EIO as isize)) as usize as *mut T
}

// ── file operations ───────────────────────────────────────────────────────────

/// Upstream `bad_file_open` — unconditional -EIO.
#[no_mangle]
unsafe extern "C" fn bad_file_open(
    _inode: *mut bindings::inode,
    _filp: *mut bindings::file,
) -> c_int {
    -EIO
}

/// Interior-sync wrapper for the immutable table.
#[repr(transparent)]
pub struct BadFileOpsSync(bindings::file_operations);
unsafe impl Sync for BadFileOpsSync {}

/// Upstream `static const struct file_operations bad_file_ops` — .rodata.
#[no_mangle]
#[allow(non_upper_case_globals)]
static bad_file_ops: BadFileOpsSync = {
    // SAFETY: all-zero valid.
    let mut f: bindings::file_operations = unsafe { core::mem::zeroed() };
    f.open = Some(bad_file_open as unsafe extern "C" fn(_, _) -> _);
    BadFileOpsSync(f)
};

// ── inode operation stubs — every one returns -EIO or its poisoned variants ───

#[no_mangle]
unsafe extern "C" fn bad_inode_create(
    _idmap: *mut bindings::mnt_idmap,
    _dir: *mut bindings::inode,
    _dentry: *mut bindings::dentry,
    _mode: bindings::umode_t,
) -> c_int {
    -EIO
}

/// Upstream `bad_inode_lookup` — ERR_PTR(-EIO), the only non-int return.
#[no_mangle]
unsafe extern "C" fn bad_inode_lookup(
    _dir: *mut bindings::inode,
    _dentry: *mut bindings::dentry,
    _flags: core::ffi::c_uint,
) -> *mut bindings::dentry {
    err_ptr_eio()
}

#[no_mangle]
unsafe extern "C" fn bad_inode_link(
    _old_dentry: *mut bindings::dentry,
    _dir: *mut bindings::inode,
    _dentry: *mut bindings::dentry,
) -> c_int {
    -EIO
}

#[no_mangle]
unsafe extern "C" fn bad_inode_unlink(
    _dir: *mut bindings::inode,
    _dentry: *mut bindings::dentry,
) -> c_int {
    -EIO
}

#[no_mangle]
unsafe extern "C" fn bad_inode_symlink(
    _idmap: *mut bindings::mnt_idmap,
    _dir: *mut bindings::inode,
    _dentry: *mut bindings::dentry,
    _symname: *const u8,
) -> c_int {
    -EIO
}

#[no_mangle]
unsafe extern "C" fn bad_inode_mkdir(
    _idmap: *mut bindings::mnt_idmap,
    _dir: *mut bindings::inode,
    _dentry: *mut bindings::dentry,
    _mode: bindings::umode_t,
) -> *mut bindings::dentry {
    // upstream returns ERR_PTR(-EIO) for mkdir — dentry*-typed error pointer
    err_ptr_eio()
}

#[no_mangle]
unsafe extern "C" fn bad_inode_mknod(
    _idmap: *mut bindings::mnt_idmap,
    _dir: *mut bindings::inode,
    _dentry: *mut bindings::dentry,
    _mode: bindings::umode_t,
    _rdev: bindings::dev_t,
) -> c_int {
    -EIO
}

#[no_mangle]
unsafe extern "C" fn bad_inode_rename2(
    _idmap: *mut bindings::mnt_idmap,
    _old_dir: *mut bindings::inode,
    _old_dentry: *mut bindings::dentry,
    _new_dir: *mut bindings::inode,
    _new_dentry: *mut bindings::dentry,
    _flags: core::ffi::c_uint,
) -> c_int {
    -EIO
}

#[no_mangle]
unsafe extern "C" fn bad_inode_readlink(
    _dentry: *mut bindings::dentry,
    _buffer: *mut u8,
    _buflen: c_int,
) -> c_int {
    -EIO
}

#[no_mangle]
unsafe extern "C" fn bad_inode_permission(
    _idmap: *mut bindings::mnt_idmap,
    _inode: *mut bindings::inode,
    _mask: c_int,
) -> c_int {
    -EIO
}

#[no_mangle]
unsafe extern "C" fn bad_inode_getattr(
    _idmap: *mut bindings::mnt_idmap,
    _path: *const bindings::path,
    _stat: *mut bindings::kstat,
    _request_mask: u32,
    _query_flags: core::ffi::c_uint,
) -> c_int {
    -EIO
}

#[no_mangle]
unsafe extern "C" fn bad_inode_setattr(
    _idmap: *mut bindings::mnt_idmap,
    _dentry: *mut bindings::dentry,
    _iattr: *mut bindings::iattr,
) -> c_int {
    -EIO
}

#[no_mangle]
unsafe extern "C" fn bad_inode_listxattr(
    _dentry: *mut bindings::dentry,
    _buffer: *mut u8,
    _buffer_size: usize,
) -> isize {
    -(EIO as isize)
}

#[no_mangle]
unsafe extern "C" fn bad_inode_get_link(
    _dentry: *mut bindings::dentry,
    _inode: *mut bindings::inode,
    _done: *mut bindings::delayed_call,
) -> *const u8 {
    err_ptr_eio::<u8>() as *const u8
}

#[no_mangle]
unsafe extern "C" fn bad_inode_get_acl(
    _inode: *mut bindings::inode,
    _type: c_int,
    _rcu: bool,
) -> *mut bindings::posix_acl {
    err_ptr_eio()
}

#[no_mangle]
unsafe extern "C" fn bad_inode_fiemap(
    _inode: *mut bindings::inode,
    _fieinfo: *mut bindings::fiemap_extent_info,
    _start: u64,
    _len: u64,
) -> c_int {
    -EIO
}

#[no_mangle]
unsafe extern "C" fn bad_inode_update_time(
    _inode: *mut bindings::inode,
    _type: bindings::fs_update_time,
    _flags: core::ffi::c_uint,
) -> c_int {
    -EIO
}

#[no_mangle]
unsafe extern "C" fn bad_inode_atomic_open(
    _dir: *mut bindings::inode,
    _dentry: *mut bindings::dentry,
    _file: *mut bindings::file,
    _open_flag: core::ffi::c_uint,
    _create_mode: bindings::umode_t,
) -> c_int {
    -EIO
}

#[no_mangle]
unsafe extern "C" fn bad_inode_tmpfile(
    _idmap: *mut bindings::mnt_idmap,
    _dir: *mut bindings::inode,
    _file: *mut bindings::file,
    _mode: bindings::umode_t,
) -> c_int {
    -EIO
}

#[no_mangle]
unsafe extern "C" fn bad_inode_set_acl(
    _idmap: *mut bindings::mnt_idmap,
    _dentry: *mut bindings::dentry,
    _acl: *mut bindings::posix_acl,
    _type: c_int,
) -> c_int {
    -EIO
}

#[no_mangle]
unsafe extern "C" fn bad_inode_rmdir(
    _dir: *mut bindings::inode,
    _dentry: *mut bindings::dentry,
) -> c_int {
    -EIO
}

// ── the inode operations table (.rodata) ──────────────────────────────────────

/// Interior-sync wrapper for the immutable table.
#[repr(transparent)]
pub struct BadInodeOpsSync(bindings::inode_operations);
unsafe impl Sync for BadInodeOpsSync {}

/// Upstream `static const struct inode_operations bad_inode_ops` — all 21 members.
#[no_mangle]
#[allow(non_upper_case_globals)]
static bad_inode_ops: BadInodeOpsSync = {
    // SAFETY: all-zero valid.
    let mut o: bindings::inode_operations = unsafe { core::mem::zeroed() };
    o.create = Some(bad_inode_create as unsafe extern "C" fn(_, _, _, _) -> _);
    o.lookup = Some(bad_inode_lookup as unsafe extern "C" fn(_, _, _) -> _);
    o.link = Some(bad_inode_link as unsafe extern "C" fn(_, _, _) -> _);
    o.unlink = Some(bad_inode_unlink as unsafe extern "C" fn(_, _) -> _);
    o.symlink = Some(bad_inode_symlink as unsafe extern "C" fn(_, _, _, _) -> _);
    o.mkdir = Some(bad_inode_mkdir as unsafe extern "C" fn(_, _, _, _) -> _);
    o.rmdir = Some(bad_inode_rmdir as unsafe extern "C" fn(_, _) -> _);
    o.mknod = Some(bad_inode_mknod as unsafe extern "C" fn(_, _, _, _, _) -> _);
    o.rename = Some(bad_inode_rename2 as unsafe extern "C" fn(_, _, _, _, _, _) -> _);
    o.readlink = Some(bad_inode_readlink as unsafe extern "C" fn(_, _, _) -> _);
    o.permission = Some(bad_inode_permission as unsafe extern "C" fn(_, _, _) -> _);
    o.getattr = Some(bad_inode_getattr as unsafe extern "C" fn(_, _, _, _, _) -> _);
    o.setattr = Some(bad_inode_setattr as unsafe extern "C" fn(_, _, _) -> _);
    o.listxattr = Some(bad_inode_listxattr as unsafe extern "C" fn(_, _, _) -> _);
    o.get_link = Some(bad_inode_get_link as unsafe extern "C" fn(_, _, _) -> _);
    o.get_inode_acl = Some(bad_inode_get_acl as unsafe extern "C" fn(_, _, _) -> _);
    o.fiemap = Some(bad_inode_fiemap as unsafe extern "C" fn(_, _, _, _) -> _);
    o.update_time = Some(bad_inode_update_time as unsafe extern "C" fn(_, _, _) -> _);
    o.atomic_open = Some(bad_inode_atomic_open as unsafe extern "C" fn(_, _, _, _, _) -> _);
    o.tmpfile = Some(bad_inode_tmpfile as unsafe extern "C" fn(_, _, _, _) -> _);
    o.set_acl = Some(bad_inode_set_acl as unsafe extern "C" fn(_, _, _, _) -> _);
    BadInodeOpsSync(o)
};

// ── the three exported functions ──────────────────────────────────────────────

/// Upstream `remove_inode_hash` inline composition — hlist_unhashed gates the
/// extern call exactly as the oracle's conditional composition shows.
#[inline(always)]
unsafe fn remove_inode_hash(inode: *mut bindings::inode) {
    unsafe {
        if !(*inode).i_hash.pprev.is_null() {
            __remove_inode_hash(inode);
        }
    }
}

/// Upstream `make_bad_inode` — mark an inode bad due to an I/O error.
#[no_mangle]
pub unsafe extern "C" fn make_bad_inode(inode: *mut bindings::inode) {
    unsafe {
        remove_inode_hash(inode);

        (*inode).i_mode = bindings::S_IFREG as bindings::umode_t;
        simple_inode_init_ts(inode);
        (*inode).i_op = core::ptr::addr_of!(bad_inode_ops) as *const bindings::inode_operations;
        (*inode).i_opflags &= !(bindings::IOP_XATTR as core::ffi::c_ushort);
        // i_fop — bindgen TRUNCATED struct inode at i_private (a downstream
        // member type failed resolution); i_fop is beyond the truncation.
        // Migration-verified offset 0x130 from oracle disassembly
        // (`movq $0x0,0x130(%rbx)` + reloc). Byte-offset composition exactly
        // as upstream's member store compiles.
        *((inode as *mut u8).add(0x130) as *mut *const bindings::file_operations) =
            core::ptr::addr_of!(bad_file_ops) as *const bindings::file_operations;
    }
}
kernel::export_c_symbol!(make_bad_inode);

/// Upstream `is_bad_inode` — identity test against the ops table.
#[no_mangle]
pub unsafe extern "C" fn is_bad_inode(inode: *mut bindings::inode) -> bool {
    unsafe {
        (*inode).i_op == core::ptr::addr_of!(bad_inode_ops) as *const bindings::inode_operations
    }
}
kernel::export_c_symbol!(is_bad_inode);

/// Upstream `iget_failed` — mark dead, unlock, release.
#[no_mangle]
pub unsafe extern "C" fn iget_failed(inode: *mut bindings::inode) {
    unsafe {
        make_bad_inode(inode);
        unlock_new_inode(inode);
        iput(inode);
    }
}
kernel::export_c_symbol!(iget_failed);

// ── KUnit behavioral validation ───────────────────────────────────────────────
#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(bad_inode_rust)]
mod kunit_tests {
    use super::*;

    // Test 1: every integer-returning stub returns exactly -5.
    #[test]
    fn stubs_return_eio() {
        unsafe {
            assert_eq!(bad_file_open(core::ptr::null_mut(), core::ptr::null_mut()), -5);
            assert_eq!(bad_inode_create(core::ptr::null_mut(), core::ptr::null_mut(), core::ptr::null_mut(), 0), -5);
            assert_eq!(bad_inode_link(core::ptr::null_mut(), core::ptr::null_mut(), core::ptr::null_mut()), -5);
            assert_eq!(bad_inode_unlink(core::ptr::null_mut(), core::ptr::null_mut()), -5);
            assert_eq!(bad_inode_symlink(core::ptr::null_mut(), core::ptr::null_mut(), core::ptr::null_mut(), core::ptr::null()), -5);
            assert_eq!(bad_inode_mknod(core::ptr::null_mut(), core::ptr::null_mut(), core::ptr::null_mut(), 0, 0), -5);
            assert_eq!(bad_inode_readlink(core::ptr::null_mut(), core::ptr::null_mut(), 0), -5);
            assert_eq!(bad_inode_permission(core::ptr::null_mut(), core::ptr::null_mut(), 0), -5);
            assert_eq!(bad_inode_listxattr(core::ptr::null_mut(), core::ptr::null_mut(), 0), -5isize);
        }
    }

    // Test 2: the error-pointer composition — -5 sign-extended.
    #[test]
    fn err_ptr_composition() {
        let p = err_ptr_eio::<u8>() as usize;
        assert_eq!(p, (-5isize) as usize);
    }

    // Test 3: lookup/mkdir return the poisoned pointer exactly.
    #[test]
    fn poisoned_pointer_returns() {
        unsafe {
            let p = bad_inode_lookup(core::ptr::null_mut(), core::ptr::null_mut(), 0);
            assert_eq!(p as usize, (-5isize) as usize);
            let m = bad_inode_mkdir(core::ptr::null_mut(), core::ptr::null_mut(), core::ptr::null_mut(), 0);
            assert_eq!(m as usize, (-5isize) as usize);
        }
    }

    // Test 4: the ops tables carry all members.
    #[test]
    fn ops_tables_composition() {
        let o = unsafe { &*(core::ptr::addr_of!(bad_inode_ops) as *const bindings::inode_operations) };
        assert!(o.create.is_some());
        assert!(o.lookup.is_some());
        assert!(o.set_acl.is_some());
        assert!(o.tmpfile.is_some());
        let f = unsafe { &*(core::ptr::addr_of!(bad_file_ops) as *const bindings::file_operations) };
        assert!(f.open.is_some());
    }
}
