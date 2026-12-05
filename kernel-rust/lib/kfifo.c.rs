// SPDX-License-Identifier: GPL-2.0-or-later
// Copyright (C) 2009/2010 Stefani Seibold <stefani@seibold.net>
//! Pure-Rust migration of Linux 7.3.7 lib/kfifo.c — exact transcription of
//! the generic kernel FIFO implementation. No C fallback, no C export shim.

use kernel::bindings;
use kernel::ffi::{c_int, c_uint, c_ulong, c_void};
use kernel::prelude::*;

#[inline(always)]
unsafe fn fk(f: *mut bindings::__kfifo) -> &'static mut bindings::__kfifo {
    unsafe { &mut *f }
}

#[inline(always)]
fn kfifo_unused(fifo: &bindings::__kfifo) -> c_uint {
    (fifo.mask.wrapping_add(1)).wrapping_sub(fifo.in_.wrapping_sub(fifo.out))
}

// C arithmetic using size_t recsize is performed at usize width and only
// then truncated when assigned to the unsigned-int fifo indices.
#[inline(always)]
fn len_plus_recsize(len: c_uint, recsize: usize) -> usize {
    (len as usize).wrapping_add(recsize)
}

#[inline(always)]
fn len_plus_recsize_as_u32(len: c_uint, recsize: usize) -> c_uint {
    len_plus_recsize(len, recsize) as c_uint
}

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn __kfifo_alloc_node(
    fifo: *mut bindings::__kfifo,
    size: c_uint,
    esize: usize,
    gfp_mask: bindings::gfp_t,
    node: c_int,
) -> c_int {
    unsafe {
        // round up to the next power of 2, since our 'let the indices wrap'
        // technique works only in this case.
        let size = bindings::kfifo_roundup_pow_of_two(size as c_ulong) as c_uint;

        let f = fk(fifo);
        f.in_ = 0;
        f.out = 0;
        f.esize = esize as u32; // C implicit size_t->unsigned int conversion

        if size < 2 {
            f.data = core::ptr::null_mut();
            f.mask = 0;
            return -22; // -EINVAL
        }

        f.data = bindings::kfifo_kmalloc_array_node(size as usize, esize, gfp_mask, node);

        if f.data.is_null() {
            f.mask = 0;
            return -12; // -ENOMEM
        }
        f.mask = size - 1;

        0
    }
}
kernel::export_c_symbol!(__kfifo_alloc_node);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn __kfifo_free(fifo: *mut bindings::__kfifo) {
    unsafe {
        let f = fk(fifo);
        bindings::kfree(f.data as *const c_void);
        f.in_ = 0;
        f.out = 0;
        f.esize = 0;
        f.data = core::ptr::null_mut();
        f.mask = 0;
    }
}
kernel::export_c_symbol!(__kfifo_free);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn __kfifo_init(
    fifo: *mut bindings::__kfifo,
    buffer: *mut c_void,
    size: c_uint,
    esize: usize,
) -> c_int {
    unsafe {
        let mut size = size as usize / esize;

        if !bindings::kfifo_is_power_of_2(size as c_ulong) {
            size = bindings::kfifo_rounddown_pow_of_two(size as c_ulong) as usize;
        }

        let f = fk(fifo);
        f.in_ = 0;
        f.out = 0;
        f.esize = esize as u32; // C implicit size_t->unsigned int conversion
        f.data = buffer;

        if size < 2 {
            f.mask = 0;
            return -22; // -EINVAL
        }
        f.mask = size as c_uint - 1;

        0
    }
}
kernel::export_c_symbol!(__kfifo_init);

unsafe fn kfifo_copy_in(fifo: &mut bindings::__kfifo, src: *const c_void, len: c_uint, off: c_uint) {
    unsafe {
        let mut size = fifo.mask.wrapping_add(1);
        let esize = fifo.esize as c_uint;
        let mut off = off;
        let mut len = len;

        off &= fifo.mask;
        if esize != 1 {
            off = off.wrapping_mul(esize);
            size = size.wrapping_mul(esize);
            len = len.wrapping_mul(esize);
        }
        let l = len.min(size - off);

        let data = fifo.data as *mut u8;
        core::ptr::copy_nonoverlapping(src as *const u8, data.add(off as usize), l as usize);
        core::ptr::copy_nonoverlapping(
            (src as *const u8).add(l as usize),
            data,
            len.wrapping_sub(l) as usize,
        );
        // data must be up to date before incrementing fifo->in
        bindings::kfifo_smp_wmb();
    }
}

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn __kfifo_in(
    fifo: *mut bindings::__kfifo,
    buf: *const c_void,
    len: c_uint,
) -> c_uint {
    unsafe {
        let f = fk(fifo);
        let l = kfifo_unused(f);
        let len = len.min(l);

        let inpos = f.in_;
        kfifo_copy_in(f, buf, len, inpos);
        f.in_ = f.in_.wrapping_add(len);
        len
    }
}
kernel::export_c_symbol!(__kfifo_in);

unsafe fn kfifo_copy_out(fifo: &mut bindings::__kfifo, dst: *mut c_void, len: c_uint, off: c_uint) {
    unsafe {
        let mut size = fifo.mask.wrapping_add(1);
        let esize = fifo.esize as c_uint;
        let mut off = off;
        let mut len = len;

        off &= fifo.mask;
        if esize != 1 {
            off = off.wrapping_mul(esize);
            size = size.wrapping_mul(esize);
            len = len.wrapping_mul(esize);
        }
        let l = len.min(size - off);

        let data = fifo.data as *mut u8;
        core::ptr::copy_nonoverlapping(data.add(off as usize), dst as *mut u8, l as usize);
        core::ptr::copy_nonoverlapping(
            data,
            (dst as *mut u8).add(l as usize),
            len.wrapping_sub(l) as usize,
        );
        // data must be copied before incrementing fifo->out
        bindings::kfifo_smp_wmb();
    }
}

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn __kfifo_out_peek(
    fifo: *mut bindings::__kfifo,
    buf: *mut c_void,
    len: c_uint,
) -> c_uint {
    unsafe {
        let f = fk(fifo);
        let l = f.in_.wrapping_sub(f.out);
        let len = len.min(l);

        let out = f.out;
        kfifo_copy_out(f, buf, len, out);
        len
    }
}
kernel::export_c_symbol!(__kfifo_out_peek);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn __kfifo_out_linear(
    fifo: *mut bindings::__kfifo,
    tail: *mut c_uint,
    n: c_uint,
) -> c_uint {
    unsafe {
        let f = fk(fifo);
        let size = f.mask.wrapping_add(1);
        let off = f.out & f.mask;

        if !tail.is_null() {
            *tail = off;
        }

        n.min(f.in_.wrapping_sub(f.out)).min(size - off)
    }
}
kernel::export_c_symbol!(__kfifo_out_linear);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn __kfifo_out(
    fifo: *mut bindings::__kfifo,
    buf: *mut c_void,
    len: c_uint,
) -> c_uint {
    unsafe {
        let len = __kfifo_out_peek(fifo, buf, len);
        let f = fk(fifo);
        f.out = f.out.wrapping_add(len);
        len
    }
}
kernel::export_c_symbol!(__kfifo_out);

unsafe fn kfifo_copy_from_user(
    fifo: &mut bindings::__kfifo,
    from: *const c_void,
    len: c_uint,
    off: c_uint,
    copied: *mut c_uint,
) -> c_ulong {
    unsafe {
        let mut size = fifo.mask.wrapping_add(1);
        let esize = fifo.esize as c_uint;
        let mut off = off;
        let mut len = len;

        off &= fifo.mask;
        if esize != 1 {
            off = off.wrapping_mul(esize);
            size = size.wrapping_mul(esize);
            len = len.wrapping_mul(esize);
        }
        let l = len.min(size - off);

        let data = fifo.data as *mut u8;
        let mut ret = bindings::copy_from_user(
            data.add(off as usize) as *mut c_void,
            (from as *const u8) as *const c_void,
            l as c_ulong,
        );
        if ret != 0 {
            ret = ret
                .wrapping_add(len as c_ulong)
                .wrapping_sub(l as c_ulong)
                .div_ceil(esize as c_ulong);
        } else {
            ret = bindings::copy_from_user(
                data as *mut c_void,
                (from as *const u8).add(l as usize) as *const c_void,
                len.wrapping_sub(l) as c_ulong,
            );
            if ret != 0 {
                ret = ret.div_ceil(esize as c_ulong);
            }
        }
        bindings::kfifo_smp_wmb();
        *copied = (len as c_ulong)
            .wrapping_sub(ret.wrapping_mul(esize as c_ulong)) as c_uint;
        // return the number of elements which are not copied
        ret
    }
}

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn __kfifo_from_user(
    fifo: *mut bindings::__kfifo,
    from: *const c_void,
    len: c_ulong,
    copied: *mut c_uint,
) -> c_int {
    unsafe {
        let f = fk(fifo);
        let esize = f.esize as c_uint;
        let mut len = len;

        if esize != 1 {
            len /= esize as c_ulong;
        }

        let l = kfifo_unused(f) as c_ulong;
        if len > l {
            len = l;
        }
        let mut len32 = len as c_uint;

        let inpos = f.in_;
        let ret = kfifo_copy_from_user(f, from, len32, inpos, copied);
        let err;
        if ret != 0 {
            len32 -= ret as c_uint;
            err = -14; // -EFAULT
        } else {
            err = 0;
        }
        f.in_ = f.in_.wrapping_add(len32);
        err
    }
}
kernel::export_c_symbol!(__kfifo_from_user);

unsafe fn kfifo_copy_to_user(
    fifo: &mut bindings::__kfifo,
    to: *mut c_void,
    len: c_uint,
    off: c_uint,
    copied: *mut c_uint,
) -> c_ulong {
    unsafe {
        let mut size = fifo.mask.wrapping_add(1);
        let esize = fifo.esize as c_uint;
        let mut off = off;
        let mut len = len;

        off &= fifo.mask;
        if esize != 1 {
            off = off.wrapping_mul(esize);
            size = size.wrapping_mul(esize);
            len = len.wrapping_mul(esize);
        }
        let l = len.min(size - off);

        let data = fifo.data as *mut u8;
        let mut ret = bindings::copy_to_user(
            to,
            data.add(off as usize) as *const c_void,
            l as c_ulong,
        );
        if ret != 0 {
            ret = ret
                .wrapping_add(len as c_ulong)
                .wrapping_sub(l as c_ulong)
                .div_ceil(esize as c_ulong);
        } else {
            ret = bindings::copy_to_user(
                (to as *mut u8).add(l as usize) as *mut c_void,
                data as *const c_void,
                len.wrapping_sub(l) as c_ulong,
            );
            if ret != 0 {
                ret = ret.div_ceil(esize as c_ulong);
            }
        }
        bindings::kfifo_smp_wmb();
        *copied = (len as c_ulong)
            .wrapping_sub(ret.wrapping_mul(esize as c_ulong)) as c_uint;
        ret
    }
}

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn __kfifo_to_user(
    fifo: *mut bindings::__kfifo,
    to: *mut c_void,
    len: c_ulong,
    copied: *mut c_uint,
) -> c_int {
    unsafe {
        let f = fk(fifo);
        let esize = f.esize as c_uint;
        let mut len = len;

        if esize != 1 {
            len /= esize as c_ulong;
        }

        let l = f.in_.wrapping_sub(f.out) as c_ulong;
        if len > l {
            len = l;
        }
        let mut len32 = len as c_uint;
        let outpos = f.out;
        let ret = kfifo_copy_to_user(f, to, len32, outpos, copied);
        let err;
        if ret != 0 {
            len32 -= ret as c_uint;
            err = -14; // -EFAULT
        } else {
            err = 0;
        }
        f.out = f.out.wrapping_add(len32);
        err
    }
}
kernel::export_c_symbol!(__kfifo_to_user);

unsafe fn setup_sgl_buf(
    fifo: &mut bindings::__kfifo,
    sgl: *mut bindings::scatterlist,
    data_offset: c_uint,
    nents: c_int,
    len: c_uint,
    dma: bindings::dma_addr_t,
) -> c_uint {
    unsafe {
        let buf = (fifo.data as *mut u8).add(data_offset as usize);

        if nents == 0 || len == 0 {
            return 0;
        }

        bindings::kfifo_sg_set_buf(sgl, buf as *const c_void, len);

        if !bindings::kfifo_dma_is_error(dma) {
            let dma_addr = dma.wrapping_add(data_offset as bindings::dma_addr_t);
            bindings::kfifo_sg_dma_assign(sgl, dma_addr, len);
        }

        1
    }
}

unsafe fn setup_sgl(
    fifo: &mut bindings::__kfifo,
    sgl: *mut bindings::scatterlist,
    nents: c_int,
    len: c_uint,
    off: c_uint,
    dma: bindings::dma_addr_t,
) -> c_uint {
    unsafe {
        let mut size = fifo.mask.wrapping_add(1);
        let esize = fifo.esize as c_uint;
        let mut off = off;
        let mut len = len;

        off &= fifo.mask;
        if esize != 1 {
            off = off.wrapping_mul(esize);
            size = size.wrapping_mul(esize);
            len = len.wrapping_mul(esize);
        }
        let len_to_end = len.min(size - off);

        let n = setup_sgl_buf(fifo, sgl, off, nents, len_to_end, dma);
        n + setup_sgl_buf(
            fifo,
            sgl.add(n as usize),
            0,
            nents - n as c_int,
            len - len_to_end,
            dma,
        )
    }
}

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn __kfifo_dma_in_prepare(
    fifo: *mut bindings::__kfifo,
    sgl: *mut bindings::scatterlist,
    nents: c_int,
    len: c_uint,
    dma: bindings::dma_addr_t,
) -> c_uint {
    unsafe {
        let f = fk(fifo);
        let l = kfifo_unused(f);
        let len = len.min(l);

        let inpos = f.in_;
        setup_sgl(f, sgl, nents, len, inpos, dma)
    }
}
kernel::export_c_symbol!(__kfifo_dma_in_prepare);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn __kfifo_dma_out_prepare(
    fifo: *mut bindings::__kfifo,
    sgl: *mut bindings::scatterlist,
    nents: c_int,
    len: c_uint,
    dma: bindings::dma_addr_t,
) -> c_uint {
    unsafe {
        let f = fk(fifo);
        let l = f.in_.wrapping_sub(f.out);
        let len = len.min(l);

        let outpos = f.out;
        setup_sgl(f, sgl, nents, len, outpos, dma)
    }
}
kernel::export_c_symbol!(__kfifo_dma_out_prepare);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn __kfifo_max_r(len: c_uint, recsize: usize) -> c_uint {
    let max = (1u32 << (recsize << 3)).wrapping_sub(1);

    if len > max {
        return max;
    }
    len
}
kernel::export_c_symbol!(__kfifo_max_r);

#[inline(always)]
fn kfifo_peek(data: *const u8, out: c_uint, mask: c_uint) -> c_uint {
    unsafe { *data.add((out & mask) as usize) as c_uint }
}

fn kfifo_peek_n(fifo: &bindings::__kfifo, recsize: usize) -> c_uint {
    let mask = fifo.mask;
    let data = fifo.data as *const u8;

    let mut l = kfifo_peek(data, fifo.out, mask);

    if recsize - 1 != 0 {
        l |= kfifo_peek(data, fifo.out.wrapping_add(1), mask) << 8;
    }

    l
}

fn kfifo_poke_n(fifo: &mut bindings::__kfifo, n: c_uint, recsize: usize) {
    unsafe {
        let mask = fifo.mask;
        let data = fifo.data as *mut u8;

        *data.add((fifo.in_ & mask) as usize) = n as u8;

        if recsize > 1 {
            *data.add((fifo.in_.wrapping_add(1) & mask) as usize) = (n >> 8) as u8;
        }
    }
}

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn __kfifo_len_r(fifo: *mut bindings::__kfifo, recsize: usize) -> c_uint {
    unsafe { kfifo_peek_n(fk(fifo), recsize) }
}
kernel::export_c_symbol!(__kfifo_len_r);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn __kfifo_in_r(
    fifo: *mut bindings::__kfifo,
    buf: *const c_void,
    len: c_uint,
    recsize: usize,
) -> c_uint {
    unsafe {
        let f = fk(fifo);
        if len_plus_recsize(len, recsize) > kfifo_unused(f) as usize {
            return 0;
        }

        kfifo_poke_n(f, len, recsize);

        let inpos = f.in_.wrapping_add(recsize as c_uint);
        kfifo_copy_in(f, buf, len, inpos);
        f.in_ = f.in_.wrapping_add(len_plus_recsize_as_u32(len, recsize));
        len
    }
}
kernel::export_c_symbol!(__kfifo_in_r);

unsafe fn kfifo_out_copy_r(
    fifo: &mut bindings::__kfifo,
    buf: *mut c_void,
    len: c_uint,
    recsize: usize,
    n: *mut c_uint,
) -> c_uint {
    unsafe {
        *n = kfifo_peek_n(fifo, recsize);

        let mut len = len;
        if len > *n {
            len = *n;
        }

        let outpos = fifo.out.wrapping_add(recsize as c_uint);
        kfifo_copy_out(fifo, buf, len, outpos);
        len
    }
}

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn __kfifo_out_peek_r(
    fifo: *mut bindings::__kfifo,
    buf: *mut c_void,
    len: c_uint,
    recsize: usize,
) -> c_uint {
    unsafe {
        let f = fk(fifo);
        let mut n = 0u32;

        if f.in_ == f.out {
            return 0;
        }

        kfifo_out_copy_r(f, buf, len, recsize, &mut n)
    }
}
kernel::export_c_symbol!(__kfifo_out_peek_r);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn __kfifo_out_linear_r(
    fifo: *mut bindings::__kfifo,
    tail: *mut c_uint,
    n: c_uint,
    recsize: usize,
) -> c_uint {
    unsafe {
        let f = fk(fifo);
        if f.in_ == f.out {
            return 0;
        }

        if !tail.is_null() {
            *tail = f.out.wrapping_add(recsize as c_uint);
        }

        n.min(kfifo_peek_n(f, recsize))
    }
}
kernel::export_c_symbol!(__kfifo_out_linear_r);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn __kfifo_out_r(
    fifo: *mut bindings::__kfifo,
    buf: *mut c_void,
    len: c_uint,
    recsize: usize,
) -> c_uint {
    unsafe {
        let f = fk(fifo);
        let mut n = 0u32;

        if f.in_ == f.out {
            return 0;
        }

        let len = kfifo_out_copy_r(f, buf, len, recsize, &mut n);
        f.out = f.out.wrapping_add(n.wrapping_add(recsize as c_uint));
        len
    }
}
kernel::export_c_symbol!(__kfifo_out_r);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn __kfifo_skip_r(fifo: *mut bindings::__kfifo, recsize: usize) {
    unsafe {
        let f = fk(fifo);
        let n = kfifo_peek_n(f, recsize);
        f.out = f.out.wrapping_add(n.wrapping_add(recsize as c_uint));
    }
}
kernel::export_c_symbol!(__kfifo_skip_r);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn __kfifo_from_user_r(
    fifo: *mut bindings::__kfifo,
    from: *const c_void,
    len: c_ulong,
    copied: *mut c_uint,
    recsize: usize,
) -> c_int {
    unsafe {
        let f = fk(fifo);
        let len = __kfifo_max_r(len as c_uint, recsize);

        if len_plus_recsize(len, recsize) > kfifo_unused(f) as usize {
            *copied = 0;
            return 0;
        }

        kfifo_poke_n(f, len, recsize);

        let inpos = f.in_.wrapping_add(recsize as c_uint);
        let ret = kfifo_copy_from_user(f, from, len, inpos, copied);
        if ret != 0 {
            *copied = 0;
            return -14; // -EFAULT
        }
        f.in_ = f.in_.wrapping_add(len_plus_recsize_as_u32(len, recsize));
        0
    }
}
kernel::export_c_symbol!(__kfifo_from_user_r);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn __kfifo_to_user_r(
    fifo: *mut bindings::__kfifo,
    to: *mut c_void,
    len: c_ulong,
    copied: *mut c_uint,
    recsize: usize,
) -> c_int {
    unsafe {
        let f = fk(fifo);
        let mut len = len;

        if f.in_ == f.out {
            *copied = 0;
            return 0;
        }

        let n = kfifo_peek_n(f, recsize);
        if len > n as c_ulong {
            len = n as c_ulong;
        }
        let len32 = len as c_uint;

        let outpos = f.out.wrapping_add(recsize as c_uint);
        let ret = kfifo_copy_to_user(f, to, len32, outpos, copied);
        if ret != 0 {
            *copied = 0;
            return -14; // -EFAULT
        }
        f.out = f.out.wrapping_add(n.wrapping_add(recsize as c_uint));
        0
    }
}
kernel::export_c_symbol!(__kfifo_to_user_r);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn __kfifo_dma_in_prepare_r(
    fifo: *mut bindings::__kfifo,
    sgl: *mut bindings::scatterlist,
    nents: c_int,
    len: c_uint,
    recsize: usize,
    dma: bindings::dma_addr_t,
) -> c_uint {
    unsafe {
        bindings::kfifo_bug_on_no_nents(nents);

        let f = fk(fifo);
        let len = __kfifo_max_r(len, recsize);

        if len_plus_recsize(len, recsize) > kfifo_unused(f) as usize {
            return 0;
        }

        let inpos = f.in_.wrapping_add(recsize as c_uint);
        setup_sgl(f, sgl, nents, len, inpos, dma)
    }
}
kernel::export_c_symbol!(__kfifo_dma_in_prepare_r);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn __kfifo_dma_in_finish_r(
    fifo: *mut bindings::__kfifo,
    len: c_uint,
    recsize: usize,
) {
    unsafe {
        let f = fk(fifo);
        let len = __kfifo_max_r(len, recsize);
        kfifo_poke_n(f, len, recsize);
        f.in_ = f.in_.wrapping_add(len_plus_recsize_as_u32(len, recsize));
    }
}
kernel::export_c_symbol!(__kfifo_dma_in_finish_r);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn __kfifo_dma_out_prepare_r(
    fifo: *mut bindings::__kfifo,
    sgl: *mut bindings::scatterlist,
    nents: c_int,
    len: c_uint,
    recsize: usize,
    dma: bindings::dma_addr_t,
) -> c_uint {
    unsafe {
        bindings::kfifo_bug_on_no_nents(nents);

        let f = fk(fifo);
        let len = __kfifo_max_r(len, recsize);

        if len_plus_recsize(len, recsize) > f.in_.wrapping_sub(f.out) as usize {
            return 0;
        }

        let outpos = f.out.wrapping_add(recsize as c_uint);
        setup_sgl(f, sgl, nents, len, outpos, dma)
    }
}
kernel::export_c_symbol!(__kfifo_dma_out_prepare_r);

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(kfifo_rust)]
mod tests {
    use super::*;
    use kernel::bindings;

    unsafe fn make_fifo(size: u32) -> *mut bindings::__kfifo {
        unsafe {
            let f = bindings::kmalloc_track_caller(
                core::mem::size_of::<bindings::__kfifo>(),
                bindings::GFP_KERNEL,
            ) as *mut bindings::__kfifo;
            assert!(!f.is_null());
            core::ptr::write_bytes(f as *mut u8, 0, core::mem::size_of::<bindings::__kfifo>());
            let ret = __kfifo_alloc_node(f, size, 1, bindings::GFP_KERNEL, -1);
            assert_eq!(ret, 0);
            f
        }
    }

    unsafe fn free_fifo(f: *mut bindings::__kfifo) {
        unsafe {
            __kfifo_free(f);
            bindings::kfree(f as *const c_void);
        }
    }

    #[test]
    fn byte_fifo_in_out_roundtrip() {
        unsafe {
            let f = make_fifo(8);
            let src = [1u8, 2, 3, 4, 5];
            let n = __kfifo_in(f, src.as_ptr() as *const c_void, 5);
            assert_eq!(n, 5);
            assert_eq!((*f).in_, 5);
            assert_eq!((*f).out, 0);

            let mut dst = [0u8; 8];
            let m = __kfifo_out(f, dst.as_mut_ptr() as *mut c_void, 5);
            assert_eq!(m, 5);
            assert_eq!(&dst[..5], &[1u8, 2, 3, 4, 5]);
            free_fifo(f);
        }
    }

    #[test]
    fn fifo_full_and_empty_clamping() {
        unsafe {
            let f = make_fifo(4);
            let src = [9u8, 8, 7, 6, 5];
            let n = __kfifo_in(f, src.as_ptr() as *const c_void, 5);
            assert_eq!(n, 4); // clamped to capacity 4
            let mut dst = [0u8; 4];
            let m = __kfifo_out_peek(f, dst.as_mut_ptr() as *mut c_void, 4);
            assert_eq!(m, 4);
            // peek does not advance out
            assert_eq!((*f).out, 0);
            let m2 = __kfifo_out(f, dst.as_mut_ptr() as *mut c_void, 4);
            assert_eq!(m2, 4);
            assert_eq!((*f).out, 4);
            // empty now
            let z = __kfifo_out(f, dst.as_mut_ptr() as *mut c_void, 1);
            assert_eq!(z, 0);
            free_fifo(f);
        }
    }

    #[test]
    fn wraparound_copy_exactness() {
        unsafe {
            let f = make_fifo(8);
            let src = [1u8, 2, 3, 4, 5, 6];
            assert_eq!(__kfifo_in(f, src.as_ptr() as *const c_void, 6), 6);
            let mut dst = [0u8; 8];
            // drain 4, refill 5 -> forces wraparound on second chunk
            assert_eq!(__kfifo_out(f, dst.as_mut_ptr() as *mut c_void, 4), 4);
            let src2 = [7u8, 8, 9, 10, 11];
            assert_eq!(__kfifo_in(f, src2.as_ptr() as *const c_void, 5), 5);
            let mut all = [0u8; 8];
            let got = __kfifo_out(f, all.as_mut_ptr() as *mut c_void, 7);
            assert_eq!(got, 7);
            assert_eq!(&all[..7], &[5u8, 6, 7, 8, 9, 10, 11]);
            free_fifo(f);
        }
    }

    #[test]
    fn out_linear_reports_contiguous_space() {
        unsafe {
            let f = make_fifo(8);
            let src = [1u8, 2, 3, 4, 5, 6, 7];
            assert_eq!(__kfifo_in(f, src.as_ptr() as *const c_void, 7), 7);
            let mut dst = [0u8; 4];
            assert_eq!(__kfifo_out(f, dst.as_mut_ptr() as *mut c_void, 3), 3);
            let mut tail = 0u32;
            // in - out = 4 remaining; contiguous until end of buffer = 8 - 3 = 5
            let lin = __kfifo_out_linear(f, &mut tail, 10);
            assert_eq!(tail, 3);
            assert_eq!(lin, 4); // min(10, 4, 5)
            free_fifo(f);
        }
    }

    #[test]
    fn record_fifo_len_skip_out() {
        unsafe {
            let f = make_fifo(16);
            let rec = [0xabu8, 0xcd, 0xef];
            // store a 3-byte record with recsize 1
            let n = __kfifo_in_r(f, rec.as_ptr() as *const c_void, 3, 1);
            assert_eq!(n, 3);
            // len reports the record length
            assert_eq!(__kfifo_len_r(f, 1), 3);
            // out copies exactly the record
            let mut dst = [0u8; 4];
            let got = __kfifo_out_r(f, dst.as_mut_ptr() as *mut c_void, 4, 1);
            assert_eq!(got, 3);
            assert_eq!(&dst[..3], &[0xabu8, 0xcd, 0xef]);
            assert_eq!((*f).in_, (*f).out);
            free_fifo(f);
        }
    }

    #[test]
    fn record_fifo_recsize2_multi_byte_len() {
        unsafe {
            let f = make_fifo(32);
            let payload = [1u8; 300];
            // len 300 needs recsize 2 (max 255 with recsize 1)
            assert_eq!(__kfifo_max_r(300, 2), 300);
            assert_eq!(__kfifo_max_r(300, 1), 255);
            let n = __kfifo_in_r(f, payload.as_ptr() as *const c_void, 20, 2);
            assert_eq!(n, 20);
            assert_eq!(__kfifo_len_r(f, 2), 20);
            __kfifo_skip_r(f, 2);
            assert_eq!((*f).in_, (*f).out);
            free_fifo(f);
        }
    }

    #[test]
    fn fifo_init_static_buffer_and_errors() {
        unsafe {
            let f = bindings::kmalloc_track_caller(
                core::mem::size_of::<bindings::__kfifo>(),
                bindings::GFP_KERNEL,
            ) as *mut bindings::__kfifo;
            core::ptr::write_bytes(f as *mut u8, 0, core::mem::size_of::<bindings::__kfifo>());
            let mut buf = [0u8; 16];
            let ret = __kfifo_init(f, buf.as_mut_ptr() as *mut c_void, 16, 1);
            assert_eq!(ret, 0);
            assert_eq!((*f).mask, 15);
            // non-power-of-2 rounds down
            let ret2 = __kfifo_init(f, buf.as_mut_ptr() as *mut c_void, 12, 1);
            assert_eq!(ret2, 0);
            assert_eq!((*f).mask, 7);
            // too small -> EINVAL
            let ret3 = __kfifo_init(f, buf.as_mut_ptr() as *mut c_void, 1, 1);
            assert_eq!(ret3, -22);
            bindings::kfree(f as *const c_void);
        }
    }
}
