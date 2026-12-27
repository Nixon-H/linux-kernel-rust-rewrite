// SPDX-License-Identifier: GPL-2.0-only
//! Pure-Rust migration of Linux 7.3.7 fs/stack.c — exact transcription.
//! No C fallback implementation, no C export shim.
//!
//! Filesystem stacking helpers (ecryptfs/overlayfs class consumers). Both
//! upstream functions are transcribed with exact field, ordering, and
//! locking semantics for the x86-64 validation target:
//!
//! - `i_size_read`/`i_size_write` are `smp_load_acquire`/`smp_store_release`
//!   on 64-bit — transcribed as atomic Acquire/Release operations, not plain
//!   loads/stores (the pairing is part of the upstream memory-ordering
//!   contract: page contents must be visible before the size that exposes
//!   them).
//!
//! - The 32-bit `spin_lock(&i_lock)` compositions are compile-time
//!   constant-folded away on x86-64 (`sizeof(blkcnt_t) == sizeof(long) ==
//!   sizeof(i_size)`); the size comparisons are transcribed as const
//!   expressions so the folding is exact rather than assumed.
//!
//! - Timestamp copies go through the split sec/nsec inode fields with
//!   READ_ONCE/WRITE_ONCE semantics exactly as the upstream inline helpers
//!   (inode_get_atime/inode_set_atime_to_ts family).
//!
//! - `set_nlink` is an extern upstream function (fs/inode.c) — declared as
//!   an FFI boundary edge, not reimplemented. This is the single extern
//!   dependency of this unit; everything else composes inline.

use kernel::bindings;
use kernel::ffi::{c_uint, c_ulong};
use kernel::prelude::*;

const RB_SIZEOF_LONG: usize = core::mem::size_of::<c_ulong>();

/// READ_ONCE semantics — volatile load, no atomicity/ordering beyond
/// tearing avoidance, exactly the upstream contract.
#[inline(always)]
unsafe fn read_once<T: Copy>(ptr: *const T) -> T {
    unsafe { core::ptr::read_volatile(ptr) }
}

/// WRITE_ONCE semantics — volatile store.
#[inline(always)]
unsafe fn write_once<T: Copy>(ptr: *mut T, val: T) {
    unsafe { core::ptr::write_volatile(ptr, val) }
}

/// smp_load_acquire on the inode's i_size (loff_t = s64 on all validation
/// targets). The field is plain storage; the atomic view is a type-punned
/// access with identical layout, mirroring upstream's sized_store.
#[inline(always)]
unsafe fn smp_load_acquire_i64(ptr: *const i64) -> i64 {
    let atomic = unsafe { &*(ptr as *const core::sync::atomic::AtomicI64) };
    atomic.load(core::sync::atomic::Ordering::Acquire)
}

/// smp_store_release pairing for i_size_write.
#[inline(always)]
unsafe fn smp_store_release_i64(ptr: *mut i64, val: i64) {
    let atomic = unsafe { &*(ptr as *mut core::sync::atomic::AtomicI64) };
    atomic.store(val, core::sync::atomic::Ordering::Release);
}

/// Upstream i_size_read (x86-64 path): smp_load_acquire of i_size.
#[inline(always)]
unsafe fn i_size_read(inode: *const bindings::inode) -> i64 {
    unsafe { smp_load_acquire_i64(core::ptr::addr_of!((*inode).i_size) as *const i64) }
}

/// Upstream i_size_write (x86-64 path): smp_store_release of i_size.
#[inline(always)]
unsafe fn i_size_write(inode: *mut bindings::inode, size: i64) {
    unsafe { smp_store_release_i64(core::ptr::addr_of_mut!((*inode).i_size) as *mut i64, size) }
}

#[inline(always)]
unsafe fn inode_get_atime_sec(inode: *const bindings::inode) -> i64 {
    unsafe { read_once(core::ptr::addr_of!((*inode).i_atime_sec)) }
}

#[inline(always)]
unsafe fn inode_get_atime_nsec(inode: *const bindings::inode) -> u32 {
    unsafe { read_once(core::ptr::addr_of!((*inode).i_atime_nsec)) }
}

#[inline(always)]
unsafe fn inode_get_mtime_sec(inode: *const bindings::inode) -> i64 {
    unsafe { read_once(core::ptr::addr_of!((*inode).i_mtime_sec)) }
}

#[inline(always)]
unsafe fn inode_get_mtime_nsec(inode: *const bindings::inode) -> u32 {
    unsafe { read_once(core::ptr::addr_of!((*inode).i_mtime_nsec)) }
}

#[inline(always)]
unsafe fn inode_get_ctime_sec(inode: *const bindings::inode) -> i64 {
    unsafe { read_once(core::ptr::addr_of!((*inode).i_ctime_sec)) }
}

#[inline(always)]
unsafe fn inode_get_ctime_nsec(inode: *const bindings::inode) -> u32 {
    unsafe { read_once(core::ptr::addr_of!((*inode).i_ctime_nsec)) }
}

/// Upstream inode_set_atime_to_ts composition: WRITE_ONCE both split fields.
#[inline(always)]
unsafe fn inode_set_atime_to_ts(inode: *mut bindings::inode, sec: i64, nsec: u32) {
    unsafe {
        write_once(core::ptr::addr_of_mut!((*inode).i_atime_sec), sec);
        write_once(core::ptr::addr_of_mut!((*inode).i_atime_nsec), nsec);
    }
}

#[inline(always)]
unsafe fn inode_set_mtime_to_ts(inode: *mut bindings::inode, sec: i64, nsec: u32) {
    unsafe {
        write_once(core::ptr::addr_of_mut!((*inode).i_mtime_sec), sec);
        write_once(core::ptr::addr_of_mut!((*inode).i_mtime_nsec), nsec);
    }
}

// Pointer-passed inode is FFI-safe regardless of the pointee's deep field
// composition; the improper_ctypes lint fires on zero-field bindgen structs
// reachable inside inode (its_array) — a false-positive class for opaque
// pointee types, allowed here with the ABI argument recorded.
#[allow(improper_ctypes)]
unsafe extern "C" {
    /// Upstream fs/inode.c — FFI boundary edge (tracked, not reimplemented).
    fn set_nlink(inode: *mut bindings::inode, nlink: c_uint);
    /// Upstream fs/inode.c — NON-inline extern carrying the
    /// trace_inode_set_ctime_to_ts tracepoint. Transcribing this as an inline
    /// field-write composition would silently drop the tracepoint — caught by
    /// oracle comparison against the pristine object's undefined-symbol
    /// surface. FFI boundary edge (tracked).
    fn inode_set_ctime_to_ts(inode: *mut bindings::inode, ts: bindings::timespec64) -> bindings::timespec64;
}

/// Copy inode size and block count.
///
/// Upstream contract: on 64-bit the lock composition constant-folds away;
/// i_size uses the acquire/release pairing verbatim. The `spin_lock` paths
/// are transcribed as const-evaluated size comparisons — eliminated exactly
/// as upstream's sizeof arithmetic on x86-64.
///
/// # Safety
/// Upstream contract: both inodes must be valid; dst must be writable.
///
/// NOTE: `#[no_mangle]` rather than the `#[export]` macro — fs_stack.h is not
/// yet in the bindgen helper-header allowlist, so `bindings::fsstack_*` parity
/// references do not exist. The type parity is manually exact (verified against
/// the upstream prototypes); extending the bindgen surface is tracked as
/// integration-phase binding-repair work.
#[no_mangle]
pub unsafe extern "C" fn fsstack_copy_inode_size(
    dst: *mut bindings::inode,
    src: *mut bindings::inode,
) {
    unsafe {
        let i_size: i64 = i_size_read(src);

        // sizeof(i_blocks) > sizeof(long) — false on x86-64: both 8 bytes.
        // The const comparison is retained so the folding is exact, not
        // assumed; the lock path composes through bindings::spin_lock if a
        // target ever satisfies it.
        if core::mem::size_of::<u64>() > RB_SIZEOF_LONG {
            bindings::spin_lock(core::ptr::addr_of_mut!((*src).i_lock) as *mut bindings::spinlock);
        }
        let i_blocks: u64 = (*src).i_blocks;
        if core::mem::size_of::<u64>() > RB_SIZEOF_LONG {
            bindings::spin_unlock(core::ptr::addr_of_mut!((*src).i_lock) as *mut bindings::spinlock);
        }

        if core::mem::size_of::<i64>() > RB_SIZEOF_LONG || core::mem::size_of::<u64>() > RB_SIZEOF_LONG {
            bindings::spin_lock(core::ptr::addr_of_mut!((*dst).i_lock) as *mut bindings::spinlock);
        }
        i_size_write(dst, i_size);
        (*dst).i_blocks = i_blocks;
        if core::mem::size_of::<i64>() > RB_SIZEOF_LONG || core::mem::size_of::<u64>() > RB_SIZEOF_LONG {
            bindings::spin_unlock(core::ptr::addr_of_mut!((*dst).i_lock) as *mut bindings::spinlock);
        }
    }
}
kernel::export_c_symbol_gpl!(fsstack_copy_inode_size);

/// Copy all inode attributes.
///
/// # Safety
/// Upstream contract: both inodes must be valid; dest must be writable.
#[no_mangle]
pub unsafe extern "C" fn fsstack_copy_attr_all(
    dest: *mut bindings::inode,
    src: *const bindings::inode,
) {
    unsafe {
        (*dest).i_mode = (*src).i_mode;
        (*dest).i_uid = (*src).i_uid;
        (*dest).i_gid = (*src).i_gid;
        (*dest).i_rdev = (*src).i_rdev;

        let atime_sec = inode_get_atime_sec(src);
        let atime_nsec = inode_get_atime_nsec(src);
        inode_set_atime_to_ts(dest, atime_sec, atime_nsec);

        let mtime_sec = inode_get_mtime_sec(src);
        let mtime_nsec = inode_get_mtime_nsec(src);
        inode_set_mtime_to_ts(dest, mtime_sec, mtime_nsec);

        let ctime = bindings::timespec64 {
            tv_sec: inode_get_ctime_sec(src),
            tv_nsec: inode_get_ctime_nsec(src) as _,
        };
        inode_set_ctime_to_ts(dest, ctime);

        (*dest).i_blkbits = (*src).i_blkbits;
        (*dest).i_flags = (*src).i_flags;
        // i_nlink lives in the inode's anonymous union — bindgen exposes it
        // through __bindgen_anon_1 exactly as the multi-level compositions
        // documented for folio-compat.
        let nlink = (*src).__bindgen_anon_1.i_nlink;
        set_nlink(dest, nlink);
    }
}
kernel::export_c_symbol_gpl!(fsstack_copy_attr_all);

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(fsstack_rust)]
mod tests {
    use super::*;

    /// Zeroed inode pair on the test-thread stack: the functions under test
    /// touch only the copied fields, so zeroed surrounding composition
    /// (list heads, locks, rwsem) is inert. x86-64 kernel stacks carry the
    /// ~1.2-2KiB footprint comfortably.
    unsafe fn inode_pair() -> (bindings::inode, bindings::inode) {
        unsafe { (core::mem::zeroed(), core::mem::zeroed()) }
    }

    #[test]
    fn copy_attr_all_copies_every_field_exact() {
        unsafe {
            let (mut src, mut dst) = inode_pair();
            // set_nlink (upstream fs/inode.c) decrements i_sb->s_remove_count
            // when the *destination* inode's current nlink is zero and the new
            // value is nonzero — a real superblock dereference. The zeroed
            // test double carries no valid i_sb, so dst starts with nonzero
            // nlink: exactly the state real stackable filesystems have when
            // copying attributes onto an already-linked inode. The copy
            // semantics under test are unaffected.
            dst.__bindgen_anon_1.i_nlink = 1;
            src.i_mode = 0o100755;
            src.i_uid = bindings::kuid_t { val: 1000 };
            src.i_gid = bindings::kgid_t { val: 1001 };
            src.i_rdev = 0xdead_beef;
            src.i_atime_sec = 1_700_000_001;
            src.i_atime_nsec = 111;
            src.i_mtime_sec = 1_700_000_002;
            src.i_mtime_nsec = 222;
            src.i_ctime_sec = 1_700_000_003;
            src.i_ctime_nsec = 333;
            src.i_blkbits = 12;
            src.i_flags = 0x00c0_ffee;
            src.__bindgen_anon_1.i_nlink = 7;

            fsstack_copy_attr_all(
                core::ptr::addr_of_mut!(dst),
                core::ptr::addr_of_mut!(src),
            );

            assert_eq!(dst.i_mode, 0o100755);
            assert_eq!(dst.i_uid.val, 1000);
            assert_eq!(dst.i_gid.val, 1001);
            assert_eq!(dst.i_rdev, 0xdead_beef);
            assert_eq!(dst.i_atime_sec, 1_700_000_001);
            assert_eq!(dst.i_atime_nsec, 111);
            assert_eq!(dst.i_mtime_sec, 1_700_000_002);
            assert_eq!(dst.i_mtime_nsec, 222);
            assert_eq!(dst.i_ctime_sec, 1_700_000_003);
            assert_eq!(dst.i_ctime_nsec, 333);
            assert_eq!(dst.i_blkbits, 12);
            assert_eq!(dst.i_flags, 0x00c0_ffee);
            assert_eq!(dst.__bindgen_anon_1.i_nlink, 7);
        }
    }

    #[test]
    fn copy_inode_size_copies_size_and_blocks_exact() {
        unsafe {
            let (mut src, mut dst) = inode_pair();
            src.i_size = 0x1122_3344_5566_7788;
            src.i_blocks = 0xdead_beef_cafe;
            // dst starts dirtied to prove overwrite, not merge
            dst.i_size = 1;
            dst.i_blocks = 2;

            fsstack_copy_inode_size(
                core::ptr::addr_of_mut!(dst),
                core::ptr::addr_of_mut!(src),
            );

            assert_eq!(dst.i_size, 0x1122_3344_5566_7788u64 as i64);
            assert_eq!(dst.i_blocks, 0xdead_beef_cafe);
        }
    }

    #[test]
    fn copy_inode_size_64bit_edges() {
        unsafe {
            let (mut src, mut dst) = inode_pair();
            // negative i_size bit pattern (loff_t is signed) and maximal blocks
            src.i_size = -1;
            src.i_blocks = u64::MAX;
            fsstack_copy_inode_size(
                core::ptr::addr_of_mut!(dst),
                core::ptr::addr_of_mut!(src),
            );
            assert_eq!(dst.i_size, -1);
            assert_eq!(dst.i_blocks, u64::MAX);
        }
    }
}

