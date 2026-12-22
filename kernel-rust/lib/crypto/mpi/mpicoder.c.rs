// SPDX-License-Identifier: GPL-2.0-or-later
//! Strict pure-Rust migration of `lib/crypto/mpi/mpicoder.c` (Linux 7.3.7).
//!
//! Canonical target: `kernel-rust/lib/crypto/mpi/mpicoder.c.rs`
//! Integrated object: `mpicoder_rust.o`

use kernel::bindings;
use kernel::ffi::{self, c_int, c_uint, c_ulong, c_void};
use kernel::prelude::*;

type MpiLimb = c_ulong;
type Mpi = bindings::MPI;

const MAX_EXTERN_MPI_BITS: c_uint = 16384;
const EINVAL: c_int = -(bindings::EINVAL as c_int);
const ENOMEM: c_int = -(bindings::ENOMEM as c_int);
const EOVERFLOW: c_int = -(bindings::EOVERFLOW as c_int);
const BYTES_PER_MPI_LIMB: c_uint = bindings::BYTES_PER_MPI_LIMB;
const BITS_PER_LONG: c_uint = bindings::BITS_PER_LONG;

// Required by the kernel Rust printing macros for built-in Rust crates.
const __LOG_PREFIX: &[u8] = b"mpi\0";

#[inline(always)]
fn div_round_up_u32(n: c_uint, d: c_uint) -> c_uint {
    n.wrapping_add(d.wrapping_sub(1)) / d
}

#[inline]
unsafe fn kmalloc(size: usize) -> *mut c_void {
    unsafe { bindings::__kmalloc_noprof(size, bindings::GFP_KERNEL) }
}

/// Rust transcription of static-inline `mpi_get_size` from `include/linux/mpi.h`.
#[inline(always)]
unsafe fn mpi_get_size(a: bindings::MPI) -> c_uint {
    unsafe { ((*a).nlimbs as c_uint).wrapping_mul(BYTES_PER_MPI_LIMB) }
}

/// Count leading zero bytes in the MPI limb representation exactly as upstream.
unsafe fn count_lzeros(a: bindings::MPI) -> c_int {
    let mut lzeros: c_int = 0;
    let mut i: c_int = unsafe { (*a).nlimbs }.wrapping_sub(1);

    while i >= 0 {
        let alimb = unsafe { *(*a).d.offset(i as isize) };
        if alimb == 0 {
            lzeros = lzeros.wrapping_add(core::mem::size_of::<MpiLimb>() as c_int);
        } else {
            lzeros = lzeros.wrapping_add((alimb.leading_zeros() / 8) as c_int);
            break;
        }
        i = i.wrapping_sub(1);
    }
    lzeros
}

/// Read a raw big-endian byte stream as a positive MPI exactly as upstream.
///
/// # Safety
/// `xbuffer` must be readable for `nbytes` bytes. The returned MPI must be
/// released with `mpi_free`.
#[export]
pub unsafe extern "C" fn mpi_read_raw_data(xbuffer: *const c_void, nbytes: usize) -> Mpi {
    let mut buffer = xbuffer.cast::<u8>();
    let mut nbytes_mut = nbytes;

    while nbytes_mut > 0 && unsafe { *buffer } == 0 {
        buffer = unsafe { buffer.add(1) };
        nbytes_mut = nbytes_mut.wrapping_sub(1);
    }

    let mut nbits = (nbytes_mut.wrapping_mul(8)) as c_uint;
    if nbits > MAX_EXTERN_MPI_BITS {
        pr_info!("MPI: mpi too large ({} bits)\n", nbits);
        return core::ptr::null_mut();
    }
    if nbytes_mut > 0 {
        let first = unsafe { *buffer } as MpiLimb;
        let in_byte_zeros = first
            .leading_zeros()
            .wrapping_sub(BITS_PER_LONG.wrapping_sub(8));
        nbits = nbits.wrapping_sub(in_byte_zeros);
    }

    let nlimbs = nbytes_mut
        .wrapping_add(BYTES_PER_MPI_LIMB as usize - 1)
        .wrapping_div(BYTES_PER_MPI_LIMB as usize) as c_uint;
    let val = unsafe { bindings::mpi_alloc(nlimbs) };
    if val.is_null() {
        return core::ptr::null_mut();
    }
    unsafe {
        (*val).nbits = nbits as c_int;
        (*val).sign = 0;
        (*val).nlimbs = nlimbs as c_int;
    }

    if nbytes_mut > 0 {
        let mut i = (BYTES_PER_MPI_LIMB as usize).wrapping_sub(nbytes_mut % BYTES_PER_MPI_LIMB as usize);
        i %= BYTES_PER_MPI_LIMB as usize;
        let mut j = nlimbs as c_int;
        while j > 0 {
            let mut a: MpiLimb = 0;
            while i < BYTES_PER_MPI_LIMB as usize {
                a = a.wrapping_shl(8);
                a |= unsafe { *buffer } as MpiLimb;
                buffer = unsafe { buffer.add(1) };
                i = i.wrapping_add(1);
            }
            i = 0;
            unsafe { *(*val).d.offset(j.wrapping_sub(1) as isize) = a };
            j = j.wrapping_sub(1);
        }
    }
    val
}
kernel::export_c_symbol_gpl!(mpi_read_raw_data);

/// Read an MPI preceded by its two-byte bit count exactly as upstream.
///
/// # Safety
/// `xbuffer` and `ret_nread` must satisfy the upstream input-buffer contract.
#[export]
pub unsafe extern "C" fn mpi_read_from_buffer(xbuffer: *const c_void, ret_nread: *mut c_uint) -> Mpi {
    let buffer = xbuffer.cast::<u8>();

    if unsafe { *ret_nread } < 2 {
        return unsafe { bindings::ERR_PTR(-(bindings::EINVAL as ffi::c_long)) }.cast();
    }

    let nbits: c_uint = ((unsafe { *buffer } as c_uint) << 8) | (unsafe { *buffer.add(1) } as c_uint);
    if nbits > MAX_EXTERN_MPI_BITS {
        pr_info!("MPI: mpi too large ({} bits)\n", nbits);
        return unsafe { bindings::ERR_PTR(-(bindings::EINVAL as ffi::c_long)) }.cast();
    }

    let nbytes = div_round_up_u32(nbits, 8);
    if nbytes.wrapping_add(2) > unsafe { *ret_nread } {
        pr_info!(
            "MPI: mpi larger than buffer nbytes={} ret_nread={}\n",
            nbytes,
            unsafe { *ret_nread }
        );
        return unsafe { bindings::ERR_PTR(-(bindings::EINVAL as ffi::c_long)) }.cast();
    }

    let val = unsafe { mpi_read_raw_data(buffer.add(2).cast(), nbytes as usize) };
    if val.is_null() {
        return unsafe { bindings::ERR_PTR(ENOMEM as ffi::c_long) }.cast();
    }

    unsafe { *ret_nread = nbytes.wrapping_add(2) };
    val
}
kernel::export_c_symbol_gpl!(mpi_read_from_buffer);

/// Write an MPI to a caller-provided big-endian buffer exactly as upstream.
///
/// # Safety
/// `a` must be a valid MPI and `buf` must be writable for `buf_len` bytes.
#[export]
pub unsafe extern "C" fn mpi_read_buffer(
    a: Mpi,
    buf: *mut u8,
    buf_len: c_uint,
    nbytes: *mut c_uint,
    sign: *mut c_int,
) -> c_int {
    if buf.is_null() || nbytes.is_null() {
        return EINVAL;
    }

    unsafe {
        if !sign.is_null() {
            *sign = (*a).sign;
        }
    }

    let n = unsafe { mpi_get_size(a) };
    let lzeros = unsafe { count_lzeros(a) };
    let needed = n.wrapping_sub(lzeros as c_uint);

    if buf_len < needed {
        unsafe { *nbytes = needed };
        return EOVERFLOW;
    }

    let mut p = buf;
    unsafe { *nbytes = needed };

    let mut i = unsafe { (*a).nlimbs }
        .wrapping_sub(1)
        .wrapping_sub(lzeros / BYTES_PER_MPI_LIMB as c_int);
    let mut lzeros_mod = lzeros % BYTES_PER_MPI_LIMB as c_int;

    while i >= 0 {
        let alimb = unsafe { *(*a).d.offset(i as isize) };
        let bytes = alimb.to_be_bytes();
        let copy_len = bytes.len().wrapping_sub(lzeros_mod as usize);
        unsafe {
            core::ptr::copy_nonoverlapping(bytes.as_ptr().add(lzeros_mod as usize), p, copy_len);
            p = p.add(copy_len);
        }
        lzeros_mod = 0;
        i = i.wrapping_sub(1);
    }
    0
}
kernel::export_c_symbol_gpl!(mpi_read_buffer);

/// Return an allocated big-endian MPI buffer exactly as upstream.
///
/// # Safety
/// `a` must be a valid MPI. The caller must free a successful return with `kfree`.
#[export]
pub unsafe extern "C" fn mpi_get_buffer(a: Mpi, nbytes: *mut c_uint, sign: *mut c_int) -> *mut c_void {
    if nbytes.is_null() {
        return core::ptr::null_mut();
    }

    let mut n = unsafe { mpi_get_size(a) };
    if n == 0 {
        n = n.wrapping_add(1);
    }

    let buf = unsafe { kmalloc(n as usize) }.cast::<u8>();
    if buf.is_null() {
        return core::ptr::null_mut();
    }

    let ret = unsafe { mpi_read_buffer(a, buf, n, nbytes, sign) };
    if ret != 0 {
        unsafe { bindings::kfree(buf.cast()) };
        return core::ptr::null_mut();
    }
    buf.cast()
}
kernel::export_c_symbol_gpl!(mpi_get_buffer);

/// Write an MPI into a scatterlist in big-endian form exactly as upstream.
///
/// # Safety
/// `a` and `sgl` must satisfy the upstream MPI/scatterlist contract. The
/// list must map at least `nbytes` bytes.
#[export]
pub unsafe extern "C" fn mpi_write_to_sgl(
    a: Mpi,
    sgl: *mut bindings::scatterlist,
    nbytes: c_uint,
    sign: *mut c_int,
) -> c_int {
    unsafe {
        if !sign.is_null() {
            *sign = (*a).sign;
        }
    }

    let n = unsafe { mpi_get_size(a) };
    if nbytes < n {
        return EOVERFLOW;
    }

    let nents = unsafe { bindings::sg_nents_for_len(sgl, nbytes as bindings::u64_) };
    if nents < 0 {
        return EINVAL;
    }

    let mut miter: bindings::sg_mapping_iter = unsafe { core::mem::zeroed() };
    unsafe {
        bindings::sg_miter_start(
            &mut miter,
            sgl,
            nents as c_uint,
            bindings::SG_MITER_ATOMIC | bindings::SG_MITER_TO_SG,
        );
        bindings::sg_miter_next(&mut miter);
    }
    let mut buf_len = miter.length as c_int;
    let mut p2 = miter.addr.cast::<u8>();
    let mut nbytes_mut = nbytes;

    while nbytes_mut > n {
        let i = core::cmp::min(nbytes_mut.wrapping_sub(n), buf_len as c_uint) as c_int;
        unsafe { core::ptr::write_bytes(p2, 0, i as usize) };
        p2 = unsafe { p2.offset(i as isize) };
        nbytes_mut = nbytes_mut.wrapping_sub(i as c_uint);

        buf_len = buf_len.wrapping_sub(i);
        if buf_len == 0 {
            unsafe { bindings::sg_miter_next(&mut miter) };
            buf_len = miter.length as c_int;
            p2 = miter.addr.cast::<u8>();
        }
    }

    let mut i = unsafe { (*a).nlimbs }.wrapping_sub(1);
    while i >= 0 {
        let alimb = unsafe { *(*a).d.offset(i as isize) };
        let bytes = alimb.to_be_bytes();

        let mut x: c_int = 0;
        while x < BYTES_PER_MPI_LIMB as c_int {
            unsafe {
                *p2 = bytes[x as usize];
                p2 = p2.add(1);
            }
            buf_len = buf_len.wrapping_sub(1);
            if buf_len == 0 {
                unsafe { bindings::sg_miter_next(&mut miter) };
                buf_len = miter.length as c_int;
                p2 = miter.addr.cast::<u8>();
            }
            x = x.wrapping_add(1);
        }
        i = i.wrapping_sub(1);
    }

    unsafe { bindings::sg_miter_stop(&mut miter) };
    0
}
kernel::export_c_symbol_gpl!(mpi_write_to_sgl);

/// Allocate an MPI and populate it from a scatterlist exactly as upstream.
///
/// # Safety
/// `sgl` must satisfy the upstream scatterlist contract for `nbytes` bytes.
/// The returned MPI must be released with `mpi_free`.
#[export]
pub unsafe extern "C" fn mpi_read_raw_from_sgl(sgl: *mut bindings::scatterlist, nbytes: c_uint) -> Mpi {
    let mut nbytes_mut = nbytes;
    let ents = unsafe { bindings::sg_nents_for_len(sgl, nbytes_mut as bindings::u64_) };
    if ents < 0 {
        return core::ptr::null_mut();
    }

    let mut miter: bindings::sg_mapping_iter = unsafe { core::mem::zeroed() };
    unsafe {
        bindings::sg_miter_start(
            &mut miter,
            sgl,
            ents as c_uint,
            bindings::SG_MITER_ATOMIC | bindings::SG_MITER_FROM_SG,
        );
    }

    let mut lzeros: c_uint = 0;
    let mut len: c_uint = 0;
    let mut buff: *const u8 = core::ptr::null();

    while nbytes_mut > 0 {
        while len != 0 && unsafe { *buff } == 0 && lzeros < nbytes_mut {
            lzeros = lzeros.wrapping_add(1);
            len = len.wrapping_sub(1);
            buff = unsafe { buff.add(1) };
        }

        if len != 0 && unsafe { *buff } != 0 {
            break;
        }

        unsafe { bindings::sg_miter_next(&mut miter) };
        buff = miter.addr.cast::<u8>();
        len = miter.length as c_uint;

        nbytes_mut = nbytes_mut.wrapping_sub(lzeros);
        lzeros = 0;
    }

    miter.consumed = lzeros as usize;

    nbytes_mut = nbytes_mut.wrapping_sub(lzeros);
    let mut nbits = nbytes_mut.wrapping_mul(8);
    if nbits > MAX_EXTERN_MPI_BITS {
        unsafe { bindings::sg_miter_stop(&mut miter) };
        pr_info!("MPI: mpi too large ({} bits)\n", nbits);
        return core::ptr::null_mut();
    }

    if nbytes_mut > 0 {
        let first = unsafe { *buff } as MpiLimb;
        let in_byte_zeros = first
            .leading_zeros()
            .wrapping_sub(BITS_PER_LONG.wrapping_sub(8));
        nbits = nbits.wrapping_sub(in_byte_zeros);
    }

    unsafe { bindings::sg_miter_stop(&mut miter) };

    let nlimbs = div_round_up_u32(nbytes_mut, BYTES_PER_MPI_LIMB);
    let val = unsafe { bindings::mpi_alloc(nlimbs) };
    if val.is_null() {
        return core::ptr::null_mut();
    }

    unsafe {
        (*val).nbits = nbits as c_int;
        (*val).sign = 0;
        (*val).nlimbs = nlimbs as c_int;
    }

    if nbytes_mut == 0 {
        return val;
    }

    let mut j = nlimbs as c_int - 1;
    let mut a: MpiLimb = 0;
    let mut z = BYTES_PER_MPI_LIMB.wrapping_sub(nbytes_mut % BYTES_PER_MPI_LIMB);
    z %= BYTES_PER_MPI_LIMB;

    while unsafe { bindings::sg_miter_next(&mut miter) } {
        buff = miter.addr.cast::<u8>();
        let len2 = core::cmp::min(miter.length as c_uint, nbytes_mut);
        nbytes_mut = nbytes_mut.wrapping_sub(len2);

        let mut x: c_uint = 0;
        while x < len2 {
            a = a.wrapping_shl(8);
            a |= unsafe { *buff } as MpiLimb;
            buff = unsafe { buff.add(1) };
            if z.wrapping_add(x).wrapping_add(1) % BYTES_PER_MPI_LIMB == 0 {
                unsafe { *(*val).d.offset(j as isize) = a };
                j = j.wrapping_sub(1);
                a = 0;
            }
            x = x.wrapping_add(1);
        }
        z = z.wrapping_add(x);
    }

    val
}
kernel::export_c_symbol_gpl!(mpi_read_raw_from_sgl);

#[kunit_tests(rust_mpi_coder)]
mod tests {
    use super::*;


    unsafe fn init_two_entry_sg(
        sg: *mut bindings::scatterlist,
        first: *mut u8,
        first_len: c_uint,
        second: *mut u8,
        second_len: c_uint,
    ) {
        unsafe {
            bindings::sg_init_one(sg, first.cast(), first_len);
            bindings::sg_init_one(sg.add(1), second.cast(), second_len);
            // sg_init_one marks each isolated entry as final. Clearing SG_END
            // on the first entry yields exactly the contiguous two-entry table
            // layout produced by sg_init_table plus two sg_set_buf calls.
            (*sg).page_link &= !(bindings::SG_END as c_ulong);
        }
    }

    unsafe fn free_mpi(a: Mpi) {
        if !a.is_null() {
            unsafe { bindings::mpi_free(a) };
        }
    }

    #[test]
    fn read_raw_data_strips_zeroes_and_roundtrips() {
        let data: [u8; 3] = [0x01, 0x00, 0x01];
        let mpi = unsafe { mpi_read_raw_data(data.as_ptr().cast(), data.len()) };
        assert!(!mpi.is_null());
        unsafe {
            assert_eq!((*mpi).sign, 0);
            assert_eq!((*mpi).nbits, 17);
        }

        let mut out = [0u8; 3];
        let mut nbytes: c_uint = 0;
        let mut sign: c_int = -1;
        let ret = unsafe {
            mpi_read_buffer(mpi, out.as_mut_ptr(), out.len() as c_uint, &mut nbytes, &mut sign)
        };
        assert_eq!(ret, 0);
        assert_eq!(nbytes, 3);
        assert_eq!(sign, 0);
        assert_eq!(out, data);
        unsafe { free_mpi(mpi) };
    }

    #[test]
    fn read_from_buffer_errors_and_valid_header() {
        let mut short_len: c_uint = 1;
        let short_buf = [0u8; 1];
        let err = unsafe { mpi_read_from_buffer(short_buf.as_ptr().cast(), &mut short_len) };
        assert!(unsafe { bindings::IS_ERR(err.cast()) });
        assert_eq!(unsafe { bindings::PTR_ERR(err.cast()) }, -(bindings::EINVAL as ffi::c_long));

        let mut bad_len: c_uint = 2;
        let bad_buf = [0xffu8, 0xff];
        let err = unsafe { mpi_read_from_buffer(bad_buf.as_ptr().cast(), &mut bad_len) };
        assert!(unsafe { bindings::IS_ERR(err.cast()) });
        assert_eq!(unsafe { bindings::PTR_ERR(err.cast()) }, -(bindings::EINVAL as ffi::c_long));

        let buf: [u8; 5] = [0x00, 0x10, 0x80, 0x00, 0x00];
        let mut nread = buf.len() as c_uint;
        let mpi = unsafe { mpi_read_from_buffer(buf.as_ptr().cast(), &mut nread) };
        assert!(!unsafe { bindings::IS_ERR(mpi.cast()) });
        assert_eq!(nread, 4);
        unsafe {
            assert_eq!((*mpi).nbits, 16);
            free_mpi(mpi);
        }
    }

    #[test]
    fn read_buffer_overflow_sign_and_allocated_buffer() {
        let data: [u8; 4] = [0x00, 0x12, 0x34, 0x56];
        let mpi = unsafe { mpi_read_raw_data(data.as_ptr().cast(), data.len()) };
        assert!(!mpi.is_null());

        let mut small = [0u8; 2];
        let mut nbytes: c_uint = 0;
        let ret = unsafe {
            mpi_read_buffer(
                mpi,
                small.as_mut_ptr(),
                small.len() as c_uint,
                &mut nbytes,
                core::ptr::null_mut(),
            )
        };
        assert_eq!(ret, EOVERFLOW);
        assert_eq!(nbytes, 3);

        let mut sign: c_int = -1;
        let mut out_n: c_uint = 0;
        let buf = unsafe { mpi_get_buffer(mpi, &mut out_n, &mut sign) }.cast::<u8>();
        assert!(!buf.is_null());
        assert_eq!(out_n, 3);
        assert_eq!(sign, 0);
        let got = unsafe { core::slice::from_raw_parts(buf, out_n as usize) };
        assert_eq!(got, &[0x12, 0x34, 0x56]);
        unsafe {
            bindings::kfree(buf.cast());
            free_mpi(mpi);
        }
    }

    #[test]
    fn zero_value_has_zero_length_allocated_buffer() {
        let mpi = unsafe { bindings::mpi_alloc(0) };
        assert!(!mpi.is_null());
        let mut sign: c_int = -1;
        let mut out_n: c_uint = 99;
        let buf = unsafe { mpi_get_buffer(mpi, &mut out_n, &mut sign) };
        assert!(!buf.is_null());
        assert_eq!(out_n, 0);
        assert_eq!(sign, 0);
        unsafe {
            bindings::kfree(buf);
            free_mpi(mpi);
        }
    }

    #[test]
    fn one_entry_scatterlist_write_and_read_roundtrip() {
        let data: [u8; 5] = [0xde, 0xad, 0xbe, 0xef, 0x01];
        let mpi = unsafe { mpi_read_raw_data(data.as_ptr().cast(), data.len()) };
        assert!(!mpi.is_null());

        let out = unsafe { kmalloc(8) }.cast::<u8>();
        assert!(!out.is_null());
        unsafe { core::ptr::write_bytes(out, 0xaa, 8) };
        let mut sg: bindings::scatterlist = unsafe { core::mem::zeroed() };
        unsafe { bindings::sg_init_one(&mut sg, out.cast(), 8) };

        let mut sign: c_int = -1;
        let ret = unsafe { mpi_write_to_sgl(mpi, &mut sg, 8, &mut sign) };
        assert_eq!(ret, 0);
        assert_eq!(sign, 0);
        let written = unsafe { core::slice::from_raw_parts(out, 8) };
        assert_eq!(written, &[0, 0, 0, 0xde, 0xad, 0xbe, 0xef, 0x01]);

        let mpi2 = unsafe { mpi_read_raw_from_sgl(&mut sg, 8) };
        assert!(!mpi2.is_null());
        unsafe { assert_eq!((*mpi2).nbits, 40) };

        let mut out2 = [0u8; 5];
        let mut nbytes2: c_uint = 0;
        let ret2 = unsafe {
            mpi_read_buffer(
                mpi2,
                out2.as_mut_ptr(),
                out2.len() as c_uint,
                &mut nbytes2,
                core::ptr::null_mut(),
            )
        };
        assert_eq!(ret2, 0);
        assert_eq!(nbytes2, 5);
        assert_eq!(out2, data);

        unsafe {
            free_mpi(mpi2);
            free_mpi(mpi);
            bindings::kfree(out.cast());
        }
    }


    #[test]
    fn multi_entry_scatterlist_splits_padding_zeroes_and_limbs() {
        let data: [u8; 5] = [0xde, 0xad, 0xbe, 0xef, 0x01];
        let mpi = unsafe { mpi_read_raw_data(data.as_ptr().cast(), data.len()) };
        assert!(!mpi.is_null());

        let out = unsafe { kmalloc(10) }.cast::<u8>();
        assert!(!out.is_null());
        unsafe { core::ptr::write_bytes(out, 0xaa, 10) };
        let mut sg: [bindings::scatterlist; 2] = unsafe { core::mem::zeroed() };

        // A one-byte first entry splits the two bytes of caller-requested
        // leading padding across scatterlist entries.
        unsafe {
            init_two_entry_sg(sg.as_mut_ptr(), out, 1, out.add(1), 9);
        }
        let ret = unsafe { mpi_write_to_sgl(mpi, sg.as_mut_ptr(), 10, core::ptr::null_mut()) };
        assert_eq!(ret, 0);
        let written = unsafe { core::slice::from_raw_parts(out, 10) };
        assert_eq!(
            written,
            &[0, 0, 0, 0, 0, 0xde, 0xad, 0xbe, 0xef, 0x01]
        );

        // Re-describe the same ten bytes as 3+7. The first entry contains
        // only zero bytes and the second begins with two more zero bytes, so
        // the leading-zero scan and miter consumed-offset rewind both cross
        // entry boundaries before the first nonzero byte.
        unsafe {
            init_two_entry_sg(sg.as_mut_ptr(), out, 3, out.add(3), 7);
        }
        let mpi2 = unsafe { mpi_read_raw_from_sgl(sg.as_mut_ptr(), 10) };
        assert!(!mpi2.is_null());
        unsafe { assert_eq!((*mpi2).nbits, 40) };

        let mut out2 = [0u8; 5];
        let mut nbytes2: c_uint = 0;
        let ret2 = unsafe {
            mpi_read_buffer(
                mpi2,
                out2.as_mut_ptr(),
                out2.len() as c_uint,
                &mut nbytes2,
                core::ptr::null_mut(),
            )
        };
        assert_eq!(ret2, 0);
        assert_eq!(nbytes2, 5);
        assert_eq!(out2, data);

        unsafe {
            free_mpi(mpi2);
            free_mpi(mpi);
            bindings::kfree(out.cast());
        }
    }

    #[test]
    fn scatterlist_input_with_only_zeroes_is_zero_mpi() {
        let input = unsafe { kmalloc(4) }.cast::<u8>();
        assert!(!input.is_null());
        unsafe { core::ptr::write_bytes(input, 0, 4) };
        let mut sg: bindings::scatterlist = unsafe { core::mem::zeroed() };
        unsafe { bindings::sg_init_one(&mut sg, input.cast(), 4) };

        let mpi = unsafe { mpi_read_raw_from_sgl(&mut sg, 4) };
        assert!(!mpi.is_null());
        unsafe {
            assert_eq!((*mpi).nlimbs, 0);
            assert_eq!((*mpi).nbits, 0);
            assert_eq!((*mpi).sign, 0);
            free_mpi(mpi);
            bindings::kfree(input.cast());
        }
    }

    #[test]
    fn short_scatterlist_is_rejected() {
        let input = unsafe { kmalloc(2) }.cast::<u8>();
        assert!(!input.is_null());
        unsafe { core::ptr::write_bytes(input, 0, 2) };
        let mut sg: bindings::scatterlist = unsafe { core::mem::zeroed() };
        unsafe { bindings::sg_init_one(&mut sg, input.cast(), 2) };

        let mpi = unsafe { bindings::mpi_alloc(1) };
        assert!(!mpi.is_null());
        unsafe {
            *(*mpi).d = 1;
            (*mpi).nlimbs = 1;
        }
        let ret = unsafe { mpi_write_to_sgl(mpi, &mut sg, 9, core::ptr::null_mut()) };
        assert_eq!(ret, EINVAL);
        assert!(unsafe { mpi_read_raw_from_sgl(&mut sg, 3) }.is_null());
        unsafe {
            free_mpi(mpi);
            bindings::kfree(input.cast());
        }
    }
}
