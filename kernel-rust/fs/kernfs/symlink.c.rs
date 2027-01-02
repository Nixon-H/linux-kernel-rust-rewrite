// SPDX-License-Identifier: GPL-2.0-only
//! Source-level Rust implementation of fs/kernfs/symlink.c.

#![allow(missing_docs)]
#![allow(unsafe_op_in_unsafe_fn)]
#![allow(dead_code)]
#![allow(non_upper_case_globals)]

use core::arch::asm;
use core::ffi::{c_char, c_int, c_uint, c_void};

const ENOMEM: c_int = -12;
const ECHILD: c_int = -10;
const EINVAL: c_int = -22;
const ENAMETOOLONG: c_int = -36;
const PATH_MAX: usize = 4096;
const GFP_KERNEL: c_uint = 0xdc0;

const KN_PARENT: usize = 0x08;
const KN_NAME: usize = 0x10;
const KN_NS: usize = 0x30;
const KN_NS_ENABLED: usize = 0x3c;
const KN_SYMLINK_TARGET: usize = 0x40;
const KN_ROOT: usize = 0x50;
const KN_IATTR: usize = 0x70;
const ROOT_KERNFS_RWSEM: usize = 0x68;
const ROOT_IATTR_RWSEM: usize = 0x88;
const INODE_I_PRIVATE: usize = 0x1f0;
const KERNFS_LINK: c_uint = 4;
const S_IFLNK_0777: c_uint = 0xa1ff;

#[repr(transparent)]
#[derive(Clone, Copy)]
pub struct Ptr(*const c_void);
unsafe impl Sync for Ptr {}

#[repr(C)]
pub struct DelayedCall {
    pub fn_: Option<unsafe extern "C" fn(*mut c_void)>,
    pub arg: *mut c_void,
}

#[repr(C)]
pub struct InodeOps {
    _pad0: [u8; 8],
    get_link: Ptr,
    permission: Ptr,
    _pad1: [u8; 0x50],
    setattr: Ptr,
    getattr: Ptr,
    listxattr: Ptr,
    _pad2: [u8; 0x80],
}

extern "C" {
    static kmalloc_caches: [u8; 0];
    fn __kmalloc_cache_noprof(cache: *const c_void, gfp: c_uint, size: usize) -> *mut c_void;
    fn kfree(obj: *const c_void);
    fn kfree_link(arg: *mut c_void);
    fn down_read(sem: *mut c_void);
    fn up_read(sem: *mut c_void);
    fn kernfs_new_node(
        parent: *mut c_void,
        name: *const c_char,
        mode: c_uint,
        uid: c_uint,
        gid: c_uint,
        flags: c_uint,
    ) -> *mut c_void;
    fn kernfs_get(kn: *mut c_void);
    fn kernfs_put(kn: *mut c_void);
    fn kernfs_add_one(kn: *mut c_void) -> c_int;
    fn strlen(s: *const c_char) -> usize;
    fn memcpy(dst: *mut c_void, src: *const c_void, n: usize) -> *mut c_void;
    fn kernfs_iop_listxattr();
    fn kernfs_iop_setattr();
    fn kernfs_iop_getattr();
    fn kernfs_iop_permission();
    fn preempt_schedule_thunk();
}

#[inline(always)]
unsafe fn preempt_count_inc() {
    asm!(
        "inc qword ptr gs:[rip + __preempt_count]",
        options(nomem, nostack, preserves_flags),
    );
}

#[inline(always)]
unsafe fn preempt_count_dec() -> bool {
    let zero: u8;
    asm!(
        "dec qword ptr gs:[rip + __preempt_count]",
        "sete {z}",
        z = out(reg_byte) zero,
        options(nomem, nostack, preserves_flags),
    );
    zero != 0
}

#[inline(always)]
unsafe fn rcu_read_lock() {
    preempt_count_inc();
}

#[inline(always)]
unsafe fn rcu_read_unlock() {
    if preempt_count_dec() {
        preempt_schedule_thunk();
    }
}

#[inline]
unsafe fn parent_of(kn: *const c_void) -> *mut c_void {
    *((kn as *const u8).add(KN_PARENT) as *const *mut c_void)
}

#[inline]
unsafe fn root_of(kn: *const c_void) -> *mut c_void {
    rcu_read_lock();
    let p = parent_of(kn);
    let base = if p.is_null() { kn as *mut c_void } else { p };
    let root = *((base as *const u8).add(KN_ROOT) as *const *mut c_void);
    rcu_read_unlock();
    root
}

#[inline]
unsafe fn name_of(kn: *const c_void) -> *const c_char {
    *((kn as *const u8).add(KN_NAME) as *const *const c_char)
}

#[no_mangle]
pub unsafe extern "C" fn kernfs_create_link(
    parent: *mut c_void,
    name: *const c_char,
    target: *mut c_void,
) -> *mut c_void {
    let root = root_of(target);
    let mut uid: c_uint = 0;
    let mut gid: c_uint = 0;
    down_read((root as *mut u8).add(ROOT_IATTR_RWSEM) as *mut c_void);
    rcu_read_lock();
    let attrs = *((target as *const u8).add(KN_IATTR) as *const *mut c_void);
    if !attrs.is_null() {
        uid = *(attrs as *const u32);
        gid = *(attrs as *const u32).add(1);
    }
    rcu_read_unlock();
    up_read((root as *mut u8).add(ROOT_IATTR_RWSEM) as *mut c_void);

    let kn = kernfs_new_node(parent, name, S_IFLNK_0777, uid, gid, KERNFS_LINK);
    if kn.is_null() {
        return ENOMEM as isize as *mut c_void;
    }
    if (*(parent as *const u8).add(KN_NS_ENABLED) & 0x20) != 0 {
        *(kn as *mut u8).add(KN_NS) = *(target as *const u8).add(KN_NS);
    }
    *((kn as *mut u8).add(KN_SYMLINK_TARGET) as *mut *mut c_void) = target;
    kernfs_get(target);
    let error = kernfs_add_one(kn);
    if error == 0 {
        return kn;
    }
    kernfs_put(kn);
    error as isize as *mut c_void
}

unsafe fn kernfs_get_target_path(
    parent: *mut c_void,
    target: *mut c_void,
    path: *mut c_char,
) -> c_int {
    let mut s = path;
    let mut len: c_int = 0;
    let mut base = parent;
    while !parent_of(base).is_null() {
        let mut kn = parent_of(target);
        while !parent_of(kn).is_null() && base != kn {
            kn = parent_of(kn);
        }
        if base == kn {
            break;
        }
        if s.offset_from(path) as usize + 3 >= PATH_MAX {
            return ENAMETOOLONG;
        }
        memcpy(s as *mut c_void, b"../\0".as_ptr() as *const c_void, 4);
        s = s.wrapping_add(3);
        base = parent_of(base);
    }

    let mut kn = target;
    while !parent_of(kn).is_null() && kn != base {
        len = len.wrapping_add(strlen(name_of(kn)).wrapping_add(1) as c_int);
        kn = parent_of(kn);
    }
    if len < 2 {
        return EINVAL;
    }
    len = len.wrapping_sub(1);
    if (s.offset_from(path) as usize).wrapping_add(len as usize) >= PATH_MAX {
        return ENAMETOOLONG;
    }

    kn = target;
    while !parent_of(kn).is_null() && kn != base {
        let name = name_of(kn);
        let slen = strlen(name) as c_int;
        len = len.wrapping_sub(slen);
        memcpy(
            s.wrapping_add(len as usize) as *mut c_void,
            name as *const c_void,
            slen as usize,
        );
        if len != 0 {
            len = len.wrapping_sub(1);
            *s.wrapping_add(len as usize) = b'/' as c_char;
        }
        kn = parent_of(kn);
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn kernfs_iop_get_link(
    dentry: *mut c_void,
    inode: *mut c_void,
    done: *mut DelayedCall,
) -> *const c_char {
    if dentry.is_null() {
        return ECHILD as isize as *const c_char;
    }
    let body = __kmalloc_cache_noprof(
        kmalloc_caches.as_ptr().add(0x5c) as *const c_void,
        GFP_KERNEL,
        PATH_MAX,
    ) as *mut c_char;
    if body.is_null() {
        return ENOMEM as isize as *const c_char;
    }
    let kn = *((inode as *const u8).add(INODE_I_PRIVATE) as *const *mut c_void);
    let target = *((kn as *const u8).add(KN_SYMLINK_TARGET) as *const *mut c_void);
    let root = root_of(kn);
    let sem = (root as *mut u8).add(ROOT_KERNFS_RWSEM) as *mut c_void;
    down_read(sem);
    let parent = parent_of(kn);
    let error = kernfs_get_target_path(parent, target, body);
    up_read(sem);
    if error < 0 {
        kfree(body as *const c_void);
        return error as isize as *const c_char;
    }
    (*done).fn_ = Some(kfree_link);
    (*done).arg = body as *mut c_void;
    body
}

#[no_mangle]
pub static kernfs_symlink_iops: InodeOps = InodeOps {
    _pad0: [0; 8],
    get_link: Ptr(kernfs_iop_get_link as *const c_void),
    permission: Ptr(kernfs_iop_permission as *const c_void),
    _pad1: [0; 0x50],
    setattr: Ptr(kernfs_iop_setattr as *const c_void),
    getattr: Ptr(kernfs_iop_getattr as *const c_void),
    listxattr: Ptr(kernfs_iop_listxattr as *const c_void),
    _pad2: [0; 0x80],
};
