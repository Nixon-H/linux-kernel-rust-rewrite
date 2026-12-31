// SPDX-License-Identifier: GPL-2.0-only
//! User iovec import machinery for the genuine `lib/iov_iter.c` Rust port.

use kernel::bindings;
use kernel::ffi::{c_int, c_long, c_uint, c_ulong, c_void};

use super::iov_iter_machine::*;

#[inline(always)]
unsafe fn iov_iter_ubuf_init(
    i: *mut bindings::iov_iter,
    direction: c_uint,
    buf: *mut c_void,
    count: usize,
) {
    unsafe {
        zero_iter_storage(i);
        (*i).iter_type = ITER_UBUF;
        (*i).data_source = direction != 0;
        set_iter_ubuf(i, buf);
        set_iter_count(i, count);
        set_iter_nr_segs(i, 1);
    }
}

/// Copy and validate a user iovec array, allocating when it exceeds the
/// caller's fast array.
///
/// # Safety
///
/// Upstream `iovec_from_user` contract. `uvec` is a user pointer and `fast_iov`
/// must be valid for `fast_segs` kernel entries.
#[no_mangle]
pub unsafe extern "C" fn iovec_from_user(
    uvec: *const bindings::iovec,
    nr_segs: c_ulong,
    fast_segs: c_ulong,
    fast_iov: *mut bindings::iovec,
    compat: bool,
) -> *mut bindings::iovec {
    unsafe {
        let mut iov = fast_iov;
        if nr_segs == 0 {
            return iov;
        }
        if nr_segs > UIO_MAXIOV {
            return err_ptr(-EINVAL) as *mut bindings::iovec;
        }
        if nr_segs > fast_segs {
            let bytes = size_mul(core::mem::size_of::<bindings::iovec>(), nr_segs as usize);
            iov = bindings::__kmalloc_noprof(bytes, GFP_KERNEL) as *mut bindings::iovec;
            if iov.is_null() {
                return err_ptr(-ENOMEM) as *mut bindings::iovec;
            }
        }
        let ret = if compat {
            copy_compat_iovec_from_user(iov, uvec, nr_segs as c_uint)
        } else {
            copy_iovec_from_user(iov, uvec, nr_segs)
        };
        if ret != 0 {
            if iov != fast_iov {
                bindings::kfree(iov.cast::<c_void>());
            }
            return err_ptr(ret as c_long) as *mut bindings::iovec;
        }
        iov
    }
}

unsafe fn import_iovec_ubuf_impl(
    type_: c_int,
    uvec: *const bindings::iovec,
    iovp: *mut *mut bindings::iovec,
    i: *mut bindings::iov_iter,
    compat: bool,
) -> c_long {
    unsafe {
        let iov = *iovp;
        *iovp = core::ptr::null_mut();
        let ret = if compat {
            copy_compat_iovec_from_user(iov, uvec, 1)
        } else {
            copy_iovec_from_user(iov, uvec, 1)
        };
        if ret != 0 {
            return ret as c_long;
        }
        let ret = import_ubuf(type_, (*iov).iov_base, (*iov).iov_len as usize, i);
        if ret != 0 {
            return ret as c_long;
        }
        iter_count(i) as c_long
    }
}

/// Import a user iovec array into an iterator.
///
/// # Safety
///
/// Upstream `__import_iovec` contract for user memory, fast array storage, and
/// iterator output storage.
#[no_mangle]
pub unsafe extern "C" fn __import_iovec(
    type_: c_int,
    uvec: *const bindings::iovec,
    nr_segs: c_ulong,
    fast_segs: c_uint,
    iovp: *mut *mut bindings::iovec,
    i: *mut bindings::iov_iter,
    compat: bool,
) -> c_long {
    unsafe {
        if nr_segs == 1 {
            return import_iovec_ubuf_impl(type_, uvec, iovp, i, compat);
        }
        let iov = iovec_from_user(
            uvec,
            nr_segs,
            fast_segs as c_ulong,
            *iovp,
            compat,
        );
        if is_err(iov.cast::<c_void>()) {
            *iovp = core::ptr::null_mut();
            return ptr_err(iov.cast::<c_void>());
        }

        let mut total_len = 0i64;
        let mut seg = 0usize;
        while (seg as c_ulong) < nr_segs {
            let entry = iov.add(seg);
            let mut len = ((*entry).iov_len as usize) as i64;
            if !__access_ok((*entry).iov_base as *const c_void, len as c_ulong) {
                if iov != *iovp {
                    bindings::kfree(iov.cast::<c_void>());
                }
                *iovp = core::ptr::null_mut();
                return -EFAULT;
            }
            let remaining = (MAX_RW_COUNT as i64).wrapping_sub(total_len);
            if len > remaining {
                len = remaining;
                (*entry).iov_len = len as usize;
            }
            total_len = total_len.wrapping_add(len);
            seg = seg.wrapping_add(1);
        }

        iov_iter_init(
            i,
            type_ as c_uint,
            iov,
            nr_segs,
            total_len as usize,
        );
        if iov == *iovp {
            *iovp = core::ptr::null_mut();
        } else {
            *iovp = iov;
        }
        total_len as c_long
    }
}

// iov_iter_init is defined in the core component and is visible in this crate.
use super::iov_iter_core::iov_iter_init;

/// Public user iovec import entry point. CONFIG_COMPAT is inactive, so
/// in_compat_syscall() is constant false in this oracle configuration.
///
/// # Safety
///
/// Upstream `import_iovec` contract.
#[no_mangle]
pub unsafe extern "C" fn import_iovec(
    type_: c_int,
    uvec: *const bindings::iovec,
    nr_segs: c_ulong,
    fast_segs: c_uint,
    iovp: *mut *mut bindings::iovec,
    i: *mut bindings::iov_iter,
) -> c_long {
    unsafe { __import_iovec(type_, uvec, nr_segs, fast_segs, iovp, i, false) }
}

/// Import a single user buffer as an ITER_UBUF iterator.
///
/// # Safety
///
/// `buf` is a user pointer validated by upstream access_ok discipline; `i`
/// must be writable iterator storage.
#[no_mangle]
pub unsafe extern "C" fn import_ubuf(
    rw: c_int,
    buf: *mut c_void,
    len: usize,
    i: *mut bindings::iov_iter,
) -> c_int {
    unsafe {
        let mut amount = len;
        if amount > MAX_RW_COUNT {
            amount = MAX_RW_COUNT;
        }
        if !__access_ok(buf as *const c_void, amount as c_ulong) {
            return -(EFAULT as c_int);
        }
        iov_iter_ubuf_init(i, rw as c_uint, buf, amount);
    }
    0
}
