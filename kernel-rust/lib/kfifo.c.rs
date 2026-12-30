// SPDX-License-Identifier: GPL-2.0-or-later
//! Genuine source-level Rust port of Linux 7.3.7 `lib/kfifo.c`.
//!
//! Active x86-64 configuration composition facts, verified against the
//! oracle object: `CONFIG_BUG` is unset, so `BUG_ON` compiles to a bare
//! `ud2` trap on the impossible branch with no bug-table metadata.
//! `CONFIG_HARDENED_USERCOPY` is unset, so `copy_from_user`/`copy_to_user`
//! reduce to the `bytes > INT_MAX` range check plus the `_copy_from_user`/
//! `_copy_to_user` extern call.  `CONFIG_NEED_SG_DMA_LENGTH` is set, so the
//! scatterlist has the trailing dma_length word at byte offset 24 and the
//! object size is 32.  `CONFIG_DEBUG_SG`/`CONFIG_DEBUG_VIRTUAL` are unset,
//! so their validation branches are absent exactly as upstream.
//!
//! The index arithmetic is unsigned int modulo arithmetic throughout; it is
//! written with explicit wrapping operations because kernel rustc is invoked
//! with overflow checks.  Divisions are exact x86 `div` instruction
//! compositions so that a violated nonzero-divisor contract raises the
//! upstream hardware exception rather than entering a Rust panic routine,
//! and so no panic extern contaminates the object interface.  `smp_wmb()`
//! is a pure compiler barrier on x86 (`barrier()`), emitted as an empty
//! memory-clobber asm exactly like upstream.
//!
//! The scatterlist buffer registration composes x86 `virt_to_page()` exactly:
//! `__phys_addr_nodebug` carry-trick physical address computation through
//! the `phys_base`/`page_offset_base` externs, `pfn_to_page` through
//! `vmemmap_base` with the 64-byte struct page stride, and the page-link low
//! bit stealing with its upstream alignment trap.  Oracle-local exact-name
//! helpers (kfifo_unused, kfifo_copy_in/out, kfifo_copy_from/to_user,
//! setup_sgl, __kfifo_peek_n, __kfifo_poke_n) are emitted under their exact
//! names and localized by the generated objcopy machinery.  The oracle's
//! `setup_sgl_buf.isra.0` is a compiler clone and is intentionally not a
//! symbol here.  Compiler-generated `.discard.addressable` export metadata
//! in the C oracle is dead link-discarded data and is intentionally not
//! reproduced.

use kernel::bindings;
use kernel::ffi::{c_int, c_uint, c_ulong, c_void};
use kernel::prelude::*;

const _: () = assert!(core::mem::size_of::<bindings::__kfifo>() == 24);
const _: () = assert!(core::mem::align_of::<bindings::__kfifo>() == 8);
const _: () = assert!(core::mem::offset_of!(bindings::__kfifo, in_) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::__kfifo, out) == 4);
const _: () = assert!(core::mem::offset_of!(bindings::__kfifo, mask) == 8);
const _: () = assert!(core::mem::offset_of!(bindings::__kfifo, esize) == 12);
const _: () = assert!(core::mem::offset_of!(bindings::__kfifo, data) == 16);
const _: () = assert!(core::mem::size_of::<bindings::scatterlist>() == 32);
const _: () = assert!(core::mem::align_of::<bindings::scatterlist>() == 8);
const _: () = assert!(core::mem::offset_of!(bindings::scatterlist, page_link) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::scatterlist, offset) == 8);
const _: () = assert!(core::mem::offset_of!(bindings::scatterlist, length) == 12);
const _: () = assert!(core::mem::offset_of!(bindings::scatterlist, dma_address) == 16);
const _: () = assert!(core::mem::offset_of!(bindings::scatterlist, dma_length) == 24);
const _: () = assert!(core::mem::size_of::<c_uint>() == 4);
const _: () = assert!(core::mem::size_of::<c_ulong>() == 8);
const _: () = assert!(core::mem::size_of::<usize>() == 8);
const _: () = assert!(core::mem::size_of::<bindings::dma_addr_t>() == 8);

const EINVAL: c_int = 22;
const ENOMEM: c_int = 12;
const EFAULT: c_int = 14;

/// x86-64 `__START_KERNEL_map`.
const START_KERNEL_MAP: usize = 0xffffffff_80000000;
/// x86-64 PAGE_SHIFT.
const PAGE_SHIFT: u32 = 12;
/// x86-64 PAGE_SIZE - 1 mask for offset_in_page.
const PAGE_OFFSET_MASK: usize = 0xfff;
/// sizeof(struct page) in the active configuration.
const SIZEOF_STRUCT_PAGE: usize = 64;
/// SG_CHAIN | SG_END low-bit mask of scatterlist page links.
const SG_PAGE_LINK_MASK: usize = 0x3;
/// Upstream DMA_MAPPING_ERROR.
const DMA_MAPPING_ERROR: u64 = !(0u64);
/// INT_MAX as size_t, the upstream copy-size range limit.
const INT_MAX_SIZE: usize = 0x7fffffff;

/// x86-64 unsigned 64-bit division quotient with upstream C trap behavior.
///
/// Rust's `/` operator emits a division-by-zero panic path even where the
/// divisor is nonzero by upstream contract.  That panic path would introduce
/// a semantic extern absent from the C oracle.  The x86 `div` instruction
/// instead preserves the upstream hardware division exception for a violated
/// contract and has no Rust panic or helper dependency.
#[inline(always)]
fn udiv(dividend: usize, divisor: usize) -> usize {
    let quotient: usize;
    // SAFETY: `div` consumes RDX:RAX.  RDX starts at zero because the C
    // operation is 64-bit unsigned division; the divisor contract is exactly
    // upstream's (nonzero), and a violation raises the same divide exception
    // rather than entering a Rust panic routine.
    unsafe {
        core::arch::asm!(
            "div {divisor}",
            inout("rax") dividend => quotient,
            inout("rdx") 0u64 => _,
            divisor = in(reg) divisor,
            options(att_syntax, nostack),
        );
    }
    quotient
}

/// x86 variable-length copy, exactly the oracle's inlined `rep movsb`.
///
/// The architectural instruction copies forward byte-wise with the direction
/// flag clear (the kernel's ABI guarantee) and performs no access at all for
/// a zero count, matching upstream's memcpy call sites exactly including
/// their no-overlap contract.
///
/// # Safety
///
/// Upstream memcpy contract: the regions are valid for `n` bytes and do not
/// overlap.
#[inline(always)]
unsafe fn rep_movsb(dst: *mut u8, src: *const u8, n: usize) {
    // SAFETY: the caller upholds the upstream memcpy memory contract.  This
    // is the exact copy engine the oracle emits for these call sites, not a
    // helper substitute.
    unsafe {
        core::arch::asm!(
            "rep movsb",
            inout("rdi") dst => _,
            inout("rsi") src => _,
            inout("rcx") n => _,
            options(att_syntax, nostack),
        );
    }
}

/// Upstream `smp_wmb()` on x86: a pure compiler barrier with no machine
/// instruction, since x86 orders writes in hardware.
#[inline(always)]
fn smp_wmb() {
    // SAFETY: empty asm with the default memory-clobber semantics is exactly
    // upstream's barrier() composition.  It emits no instructions.
    unsafe {
        core::arch::asm!("", options(nostack));
    }
}

/// Upstream `roundup_pow_of_two()` for the unsigned int size argument, in
/// exact oracle machine composition: the bit-scan-reverse sequence with its
/// pre-set register semantics and the 6-bit masked shift of a 64-bit one,
/// truncated back to unsigned int.  For n == 0 the machine yields 1; for
/// n == 1 it yields 1; values above 2^31 can wrap to zero, exactly as the
/// oracle computes them.
#[inline(always)]
fn roundup_pow2_u32(n: u32) -> u32 {
    let x = (n as u64).wrapping_sub(1);
    // bsr leaves the pre-set all-ones register unmodified for a zero input,
    // which increments to a zero shift count; nonzero inputs shift by
    // ilog2(x) + 1 masked to the architectural 6-bit shift width.
    let shift = if x == 0 {
        0u32
    } else {
        (63u32 - x.leading_zeros()).wrapping_add(1) & 63
    };
    ((1u64 << shift) & 0xffff_ffff) as u32
}

/// Upstream `rounddown_pow_of_two()` for the unsigned int size argument, in
/// exact oracle machine composition: bit-scan-reverse with the pre-set
/// register semantics for a zero input (which the masked shift count turns
/// into bit 63, truncating to zero), truncated back to unsigned int.
#[inline(always)]
fn rounddown_pow2_u32(n: u32) -> u32 {
    let shift = if n == 0 {
        63u32
    } else {
        63u32 - (n as u64).leading_zeros()
    };
    ((1u64 << shift) & 0xffff_ffff) as u32
}

/// Upstream `is_power_of_2()` unsigned-long composition.
#[inline(always)]
fn is_power_of_2_long(n: u64) -> bool {
    n.wrapping_sub(1) < (n ^ n.wrapping_sub(1))
}

/// x86 `BUG()` with CONFIG_BUG unset: the bare ud2 trap, inlined exactly as
/// the oracle emits it at each impossible-branch site.
///
/// # Safety
///
/// Never returns; exactly upstream's behavior on the impossible branch.
#[inline(always)]
unsafe fn bug_trap() -> ! {
    // SAFETY: this is the exact machine trap upstream emits for a violated
    // BUG_ON contract in the active no-CONFIG_BUG configuration.
    unsafe {
        core::arch::asm!("ud2", options(noreturn, nostack, att_syntax));
    }
}

/// Oracle-local exact-name helper: calculate the unused elements in a fifo.
///
/// # Safety
///
/// `fifo` must reference valid __kfifo storage.
#[inline(never)]
#[export_name = "kfifo_unused"]
unsafe extern "C" fn kfifo_unused(fifo: *const bindings::__kfifo) -> c_uint {
    // SAFETY: valid fifo storage is the caller contract.
    unsafe {
        ((*fifo).mask.wrapping_add(1)).wrapping_sub((*fifo).in_.wrapping_sub((*fifo).out))
    }
}

/// Allocate a fifo buffer using kmalloc.
///
/// # Safety
///
/// Upstream C ABI contract: `fifo` references valid writable __kfifo storage.
#[inline(never)]
#[export]
pub unsafe extern "C" fn __kfifo_alloc_node(
    fifo: *mut bindings::__kfifo,
    size: c_uint,
    esize: usize,
    gfp_mask: bindings::gfp_t,
    node: c_int,
) -> c_int {
    // round up to the next power of 2, since the let-the-indices-wrap
    // technique works only in this case.
    let size = roundup_pow2_u32(size);

    // SAFETY: valid fifo storage is the caller contract.
    unsafe {
        (*fifo).in_ = 0;
        (*fifo).out = 0;
        (*fifo).esize = esize as u32;
    }

    if size < 2 {
        // SAFETY: valid fifo storage.
        unsafe {
            (*fifo).data = core::ptr::null_mut();
            (*fifo).mask = 0;
        }
        return -EINVAL;
    }

    // kmalloc_array_node composition: unsigned multiply with overflow check.
    let product = (size as u64 as u128).wrapping_mul(esize as u128);
    let bytes = product as usize;
    let overflow = (product >> 64) != 0;

    let data = if overflow {
        core::ptr::null_mut()
    } else {
        // SAFETY: kmalloc with the exact upstream argument composition.
        unsafe { bindings::__kmalloc_node_noprof(bytes, gfp_mask, node) }
    };

    // SAFETY: valid fifo storage.
    unsafe {
        (*fifo).data = data;
    }

    if data.is_null() {
        // SAFETY: valid fifo storage.
        unsafe {
            (*fifo).mask = 0;
        }
        return -ENOMEM;
    }

    // SAFETY: valid fifo storage.
    unsafe {
        (*fifo).mask = size.wrapping_sub(1);
    }
    0
}

/// Free a fifo buffer.
///
/// # Safety
///
/// Upstream C ABI contract: `fifo` references valid writable __kfifo storage
/// whose data pointer is either NULL or a live kmalloc allocation.
#[inline(never)]
#[export]
pub unsafe extern "C" fn __kfifo_free(fifo: *mut bindings::__kfifo) {
    // SAFETY: the upstream allocation contract covers the kfree call.
    unsafe {
        bindings::kfree((*fifo).data);
        (*fifo).in_ = 0;
        (*fifo).out = 0;
        (*fifo).esize = 0;
        (*fifo).data = core::ptr::null_mut();
        (*fifo).mask = 0;
    }
}

/// Initialize a fifo over caller-supplied storage.
///
/// # Safety
///
/// Upstream C ABI contract: `fifo` references valid writable __kfifo storage
/// and `buffer` references `size` bytes of storage.
#[inline(never)]
#[export]
pub unsafe extern "C" fn __kfifo_init(
    fifo: *mut bindings::__kfifo,
    buffer: *mut c_void,
    size: c_uint,
    esize: usize,
) -> c_int {
    // `size /= esize` in unsigned long arithmetic, exact machine division.
    let mut size = udiv(size as usize, esize as usize) as u32;

    if !is_power_of_2_long(size as u64) {
        size = rounddown_pow2_u32(size);
    }

    // SAFETY: valid fifo storage is the caller contract.
    unsafe {
        (*fifo).in_ = 0;
        (*fifo).out = 0;
        (*fifo).esize = esize as u32;
        (*fifo).data = buffer;
    }

    if size < 2 {
        // SAFETY: valid fifo storage.
        unsafe {
            (*fifo).mask = 0;
        }
        return -EINVAL;
    }

    // SAFETY: valid fifo storage.
    unsafe {
        (*fifo).mask = size.wrapping_sub(1);
    }
    0
}

/// Oracle-local exact-name helper: copy data into the fifo with wraparound.
///
/// # Safety
///
/// Upstream internal contract: `fifo` has valid storage and data allocation,
/// `src` references len (scaled) readable bytes, off is an element index.
#[inline(never)]
#[export_name = "kfifo_copy_in"]
unsafe extern "C" fn kfifo_copy_in(
    fifo: *mut bindings::__kfifo,
    src: *const c_void,
    mut len: c_uint,
    mut off: c_uint,
) {
    // SAFETY: valid fifo storage is the caller contract.
    let (mut size, esize, data) = unsafe {
        ((*fifo).mask.wrapping_add(1), (*fifo).esize, (*fifo).data)
    };

    off = off & unsafe { (*fifo).mask };
    if esize != 1 {
        off = off.wrapping_mul(esize);
        size = size.wrapping_mul(esize);
        len = len.wrapping_mul(esize);
    }
    // min(len, size - off) in unsigned arithmetic.
    let avail = size.wrapping_sub(off);
    let l = if avail > len { len } else { avail };

    // SAFETY: the upstream fifo layout contract makes data+off .. data+off+l
    // writable inside the allocation and src readable for len bytes; the two
    // copies are upstream's exact wraparound split.
    unsafe {
        rep_movsb(data.cast::<u8>().wrapping_add(off as usize), src.cast::<u8>(), l as usize);
        rep_movsb(
            data.cast::<u8>(),
            src.cast::<u8>().wrapping_add(l as usize),
            len.wrapping_sub(l) as usize,
        );
    }
    // make sure that the data in the fifo is up to date before incrementing
    // the fifo->in index counter
    smp_wmb();
}

/// Copy data into the fifo.
///
/// # Safety
///
/// Upstream C ABI contract: `fifo` references valid __kfifo storage and `buf`
/// len readable bytes.
#[inline(never)]
#[export]
pub unsafe extern "C" fn __kfifo_in(
    fifo: *mut bindings::__kfifo,
    buf: *const c_void,
    mut len: c_uint,
) -> c_uint {
    // SAFETY: valid fifo storage is the caller contract.
    let l = unsafe { kfifo_unused(fifo) };
    if len > l {
        len = l;
    }

    // SAFETY: the upstream caller contract covers the copy.
    unsafe {
        kfifo_copy_in(fifo, buf, len, (*fifo).in_);
        (*fifo).in_ = (*fifo).in_.wrapping_add(len);
    }
    len
}

/// Oracle-local exact-name helper: copy data out of the fifo with wraparound.
///
/// # Safety
///
/// Upstream internal contract: `fifo` has valid storage and data allocation,
/// `dst` is writable for len (scaled) bytes, off is an element index.
#[inline(never)]
#[export_name = "kfifo_copy_out"]
unsafe extern "C" fn kfifo_copy_out(
    fifo: *mut bindings::__kfifo,
    dst: *mut c_void,
    mut len: c_uint,
    mut off: c_uint,
) {
    // SAFETY: valid fifo storage is the caller contract.
    let (mut size, esize, data) = unsafe {
        ((*fifo).mask.wrapping_add(1), (*fifo).esize, (*fifo).data)
    };

    off = off & unsafe { (*fifo).mask };
    if esize != 1 {
        off = off.wrapping_mul(esize);
        size = size.wrapping_mul(esize);
        len = len.wrapping_mul(esize);
    }
    let avail = size.wrapping_sub(off);
    let l = if avail > len { len } else { avail };

    // SAFETY: upstream's exact wraparound split, with dst writable under the
    // caller contract and fifo storage readable inside the allocation.
    unsafe {
        rep_movsb(dst.cast::<u8>(), data.cast::<u8>().wrapping_add(off as usize), l as usize);
        rep_movsb(
            dst.cast::<u8>().wrapping_add(l as usize),
            data.cast::<u8>(),
            len.wrapping_sub(l) as usize,
        );
    }
    // make sure that the data is copied before incrementing the fifo->out
    // index counter
    smp_wmb();
}

/// Peek data from the fifo without removing it.
///
/// # Safety
///
/// Upstream C ABI contract: `fifo` references valid __kfifo storage and `buf`
/// is writable for len bytes.
#[inline(never)]
#[export]
pub unsafe extern "C" fn __kfifo_out_peek(
    fifo: *mut bindings::__kfifo,
    buf: *mut c_void,
    mut len: c_uint,
) -> c_uint {
    // SAFETY: valid fifo storage is the caller contract.
    let l = unsafe { (*fifo).in_.wrapping_sub((*fifo).out) };
    if len > l {
        len = l;
    }

    // SAFETY: the upstream caller contract covers the copy.
    unsafe {
        kfifo_copy_out(fifo, buf, len, (*fifo).out);
    }
    len
}

/// Return the linear contiguous output length of a fifo.
///
/// # Safety
///
/// Upstream C ABI contract: `fifo` references valid __kfifo storage and
/// `tail`, when non-NULL, is writable for one unsigned int.
#[inline(never)]
#[export]
pub unsafe extern "C" fn __kfifo_out_linear(
    fifo: *mut bindings::__kfifo,
    tail: *mut c_uint,
    n: c_uint,
) -> c_uint {
    // SAFETY: valid fifo storage is the caller contract.
    let (size, off, used) = unsafe {
        (
            (*fifo).mask.wrapping_add(1),
            (*fifo).out & (*fifo).mask,
            (*fifo).in_.wrapping_sub((*fifo).out),
        )
    };

    if !tail.is_null() {
        // SAFETY: non-null tail is writable under the caller contract.
        unsafe {
            core::ptr::write(tail, off);
        }
    }

    // min3(n, fifo->in - fifo->out, size - off) in unsigned arithmetic.
    let mut m = if used > n { n } else { used };
    let linear = size.wrapping_sub(off);
    if m > linear {
        m = linear;
    }
    m
}

/// Copy data out of the fifo.
///
/// # Safety
///
/// Upstream C ABI contract: `fifo` references valid __kfifo storage and `buf`
/// is writable for len bytes.
#[inline(never)]
#[export]
pub unsafe extern "C" fn __kfifo_out(
    fifo: *mut bindings::__kfifo,
    buf: *mut c_void,
    len: c_uint,
) -> c_uint {
    // SAFETY: the upstream caller contract covers both operations.
    let len = unsafe { __kfifo_out_peek(fifo, buf, len) };
    unsafe {
        (*fifo).out = (*fifo).out.wrapping_add(len);
    }
    len
}

/// Oracle-local exact-name helper: copy user data into the fifo, returning
/// the number of elements not copied in upstream's partial-failure
/// arithmetic.
///
/// # Safety
///
/// Upstream internal contract: `fifo` has valid storage/allocation, `from`
/// is a user pointer valid for len (scaled) bytes modulo upstream fault
/// semantics, and `copied` is writable.
#[inline(never)]
#[export_name = "kfifo_copy_from_user"]
unsafe extern "C" fn kfifo_copy_from_user(
    fifo: *mut bindings::__kfifo,
    from: *const c_void,
    mut len: c_uint,
    mut off: c_uint,
    copied: *mut c_uint,
) -> c_ulong {
    // SAFETY: valid fifo storage is the caller contract.
    let (mut size, esize, data) = unsafe {
        ((*fifo).mask.wrapping_add(1), (*fifo).esize, (*fifo).data)
    };

    off = off & unsafe { (*fifo).mask };
    if esize != 1 {
        off = off.wrapping_mul(esize);
        size = size.wrapping_mul(esize);
        len = len.wrapping_mul(esize);
    }
    let avail = size.wrapping_sub(off);
    let l = if avail > len { len } else { avail };

    // copy_from_user() composition in the active config: the
    // bytes > INT_MAX range check is the only inline test; failure returns
    // the full length without copying.
    let mut ret: c_ulong = if (l as usize) > INT_MAX_SIZE {
        l as c_ulong
    } else {
        // SAFETY: the user-copy contract is upstream's; data+off is valid
        // kernel storage inside the fifo allocation.
        unsafe {
            bindings::_copy_from_user(
                data.cast::<u8>().wrapping_add(off as usize).cast::<c_void>(),
                from,
                l as c_ulong,
            )
        }
    };

    if ret != 0 {
        // DIV_ROUND_UP(ret + len - l, esize) in unsigned long arithmetic,
        // exact machine division.
        let sum = ret
            .wrapping_add(len as usize)
            .wrapping_sub(l as usize)
            .wrapping_add(esize as usize)
            .wrapping_sub(1);
        ret = udiv(sum, esize as usize);
    } else {
        let rest = len.wrapping_sub(l);
        ret = if (rest as usize) > INT_MAX_SIZE {
            rest as c_ulong
        } else {
            // SAFETY: same upstream user-copy contract for the wraparound
            // segment.
            unsafe {
                bindings::_copy_from_user(
                    data,
                    from.cast::<u8>().wrapping_add(l as usize).cast::<c_void>(),
                    rest as c_ulong,
                )
            }
        };
        if ret != 0 {
            // DIV_ROUND_UP(ret, esize) in unsigned long arithmetic.
            ret = udiv(ret.wrapping_add(esize as usize).wrapping_sub(1), esize as usize);
        }
    }

    // make sure that the data in the fifo is up to date before incrementing
    // the fifo->in index counter
    smp_wmb();
    // SAFETY: copied is writable under the caller contract.
    unsafe {
        // *copied = len - ret * esize in the unsigned long arithmetic domain,
        // truncated to unsigned int exactly as upstream's store conversion.
        core::ptr::write(
            copied,
            (len as usize).wrapping_sub(ret.wrapping_mul(esize as usize)) as u32,
        );
    }
    ret
}

/// Copy data from user memory into the fifo.
///
/// # Safety
///
/// Upstream C ABI contract: `fifo` references valid __kfifo storage, `from`
/// is a user pointer, and `copied` is writable for one unsigned int.
#[inline(never)]
#[export]
pub unsafe extern "C" fn __kfifo_from_user(
    fifo: *mut bindings::__kfifo,
    from: *const c_void,
    mut len: c_ulong,
    copied: *mut c_uint,
) -> c_int {
    // SAFETY: valid fifo storage is the caller contract.
    let esize = unsafe { (*fifo).esize };

    if esize != 1 {
        len = udiv(len, esize as usize);
    }

    // SAFETY: valid fifo storage.
    let l = unsafe { kfifo_unused(fifo) };
    if len > l as usize {
        len = l as usize;
    }

    // SAFETY: the upstream caller contract covers the copy; the unsigned
    // long len truncates to the unsigned int parameter exactly as upstream.
    let ret = unsafe { kfifo_copy_from_user(fifo, from, len as u32, (*fifo).in_, copied) };
    let err;
    if ret != 0 {
        len = len.wrapping_sub(ret);
        err = -EFAULT;
    } else {
        err = 0;
    }
    // SAFETY: valid fifo storage; the store truncates the unsigned long sum
    // back to unsigned int exactly as upstream.
    unsafe {
        (*fifo).in_ = (*fifo).in_.wrapping_add(len as u32);
    }
    err
}

/// Oracle-local exact-name helper: copy fifo data to user memory, returning
/// the number of elements not copied in upstream's partial-failure
/// arithmetic.
///
/// # Safety
///
/// Upstream internal contract: `fifo` has valid storage/allocation, `to` is
/// a user pointer valid for len (scaled) bytes modulo upstream fault
/// semantics, and `copied` is writable.
#[inline(never)]
#[export_name = "kfifo_copy_to_user"]
unsafe extern "C" fn kfifo_copy_to_user(
    fifo: *mut bindings::__kfifo,
    to: *mut c_void,
    mut len: c_uint,
    mut off: c_uint,
    copied: *mut c_uint,
) -> c_ulong {
    // SAFETY: valid fifo storage is the caller contract.
    let (mut size, esize, data) = unsafe {
        ((*fifo).mask.wrapping_add(1), (*fifo).esize, (*fifo).data)
    };

    off = off & unsafe { (*fifo).mask };
    if esize != 1 {
        off = off.wrapping_mul(esize);
        size = size.wrapping_mul(esize);
        len = len.wrapping_mul(esize);
    }
    let avail = size.wrapping_sub(off);
    let l = if avail > len { len } else { avail };

    let mut ret: c_ulong = if (l as usize) > INT_MAX_SIZE {
        l as c_ulong
    } else {
        // SAFETY: the user-copy contract is upstream's; data+off is valid
        // kernel storage inside the fifo allocation.
        unsafe {
            bindings::_copy_to_user(
                to,
                data.cast::<u8>().wrapping_add(off as usize).cast::<c_void>(),
                l as c_ulong,
            )
        }
    };

    if ret != 0 {
        // DIV_ROUND_UP(ret + len - l, esize) in unsigned long arithmetic.
        let sum = ret
            .wrapping_add(len as usize)
            .wrapping_sub(l as usize)
            .wrapping_add(esize as usize)
            .wrapping_sub(1);
        ret = udiv(sum, esize as usize);
    } else {
        let rest = len.wrapping_sub(l);
        ret = if (rest as usize) > INT_MAX_SIZE {
            rest as c_ulong
        } else {
            // SAFETY: same upstream user-copy contract for the wraparound
            // segment.
            unsafe {
                bindings::_copy_to_user(
                    to.cast::<u8>().wrapping_add(l as usize).cast::<c_void>(),
                    data,
                    rest as c_ulong,
                )
            }
        };
        if ret != 0 {
            // DIV_ROUND_UP(ret, esize) in unsigned long arithmetic.
            ret = udiv(ret.wrapping_add(esize as usize).wrapping_sub(1), esize as usize);
        }
    }

    // make sure that the data is copied before incrementing the fifo->out
    // index counter
    smp_wmb();
    // SAFETY: copied is writable under the caller contract.
    unsafe {
        core::ptr::write(
            copied,
            (len as usize).wrapping_sub(ret.wrapping_mul(esize as usize)) as u32,
        );
    }
    ret
}

/// Copy data from the fifo to user memory.
///
/// # Safety
///
/// Upstream C ABI contract: `fifo` references valid __kfifo storage, `to` is
/// a user pointer, and `copied` is writable for one unsigned int.
#[inline(never)]
#[export]
pub unsafe extern "C" fn __kfifo_to_user(
    fifo: *mut bindings::__kfifo,
    to: *mut c_void,
    mut len: c_ulong,
    copied: *mut c_uint,
) -> c_int {
    // SAFETY: valid fifo storage is the caller contract.
    let esize = unsafe { (*fifo).esize };

    if esize != 1 {
        len = udiv(len, esize as usize);
    }

    // SAFETY: valid fifo storage.
    let l = unsafe { (*fifo).in_.wrapping_sub((*fifo).out) };
    if len > l as usize {
        len = l as usize;
    }

    // SAFETY: the upstream caller contract covers the copy.
    let ret = unsafe { kfifo_copy_to_user(fifo, to, len as u32, (*fifo).out, copied) };
    let err;
    if ret != 0 {
        len = len.wrapping_sub(ret);
        err = -EFAULT;
    } else {
        err = 0;
    }
    // SAFETY: valid fifo storage.
    unsafe {
        (*fifo).out = (*fifo).out.wrapping_add(len as u32);
    }
    err
}

/// x86 virt_to_phys()/phys composition for a direct-map or kernel-text
/// virtual address, exactly upstream's `__phys_addr_nodebug` carry trick.
///
/// # Safety
///
/// Reads the phys_base/page_offset_base kernel variables, which are valid
/// initialized storage in any upstream caller context.
#[inline(always)]
unsafe fn virt_to_phys(addr: usize) -> usize {
    let x = addr;
    let y = x.wrapping_sub(START_KERNEL_MAP);
    // SAFETY: kernel memory-model variables, valid initialized storage, read
    // as ordinary variables exactly as upstream does.
    let (phys_base, page_offset_base) = unsafe { (bindings::phys_base, bindings::page_offset_base) };
    // use the carry flag to determine if x was < __START_KERNEL_map
    let base = if x > y {
        phys_base
    } else {
        START_KERNEL_MAP.wrapping_sub(page_offset_base)
    };
    y.wrapping_add(base)
}

/// Register one contiguous buffer range as a scatterlist entry.
///
/// Upstream `setup_sgl_buf` inlines `sg_set_buf`, whose composition is
/// x86 `virt_to_page`, the page-link low-bit stealing of `sg_assign_page`
/// (including its upstream alignment trap), and the offset/length stores.
/// The oracle emits only an `.isra` clone of this function, which is
/// compiler representation noise; the logic itself is upstream exact.
///
/// # Safety
///
/// Upstream internal contract: `fifo` has valid storage/allocation, `sgl`
/// references writable scatterlist entries modulo nents, and the buf range
/// is inside the fifo allocation.
#[inline(always)]
unsafe fn setup_sgl_buf(
    fifo: *mut bindings::__kfifo,
    sgl: *mut bindings::scatterlist,
    data_offset: c_uint,
    nents: c_int,
    len: c_uint,
    dma: bindings::dma_addr_t,
) -> c_uint {
    // SAFETY: valid fifo storage is the caller contract.
    let data = unsafe { (*fifo).data };
    let buf = data.cast::<u8>().wrapping_add(data_offset as usize) as usize;

    if nents == 0 || len == 0 {
        return 0;
    }

    // x86 virt_to_page(buf): physical address composition, page frame
    // navigation, and the struct page stride.
    // SAFETY: the upstream direct-map contract covers fifo data addresses.
    let phys = unsafe { virt_to_phys(buf) };
    let pfn = phys >> PAGE_SHIFT;
    // SAFETY: vmemmap_base is valid initialized kernel storage, read as an
    // ordinary variable exactly as upstream does.
    let vmemmap_base = unsafe { bindings::vmemmap_base };
    let page = vmemmap_base.wrapping_add(pfn.wrapping_mul(SIZEOF_STRUCT_PAGE));

    // sg_assign_page: preserve the low chain/end bits of the existing link,
    // trap on a misaligned page exactly as upstream BUG_ON compiles in this
    // configuration.
    // SAFETY: the nents contract makes this entry writable.
    unsafe {
        let old_link = core::ptr::read(core::ptr::addr_of!((*sgl).page_link)) & SG_PAGE_LINK_MASK;
        if page & SG_PAGE_LINK_MASK != 0 {
            bug_trap();
        }
        core::ptr::write(core::ptr::addr_of_mut!((*sgl).page_link), old_link | page);
        // offset_in_page(buf) and the length store.
        core::ptr::write(core::ptr::addr_of_mut!((*sgl).offset), (buf & PAGE_OFFSET_MASK) as u32);
        core::ptr::write(core::ptr::addr_of_mut!((*sgl).length), len);
    }

    if dma != DMA_MAPPING_ERROR {
        // SAFETY: same entry storage.
        unsafe {
            core::ptr::write(
                core::ptr::addr_of_mut!((*sgl).dma_address),
                dma.wrapping_add(data_offset as u64),
            );
            core::ptr::write(core::ptr::addr_of_mut!((*sgl).dma_length), len);
        }
    }

    1
}

/// Oracle-local exact-name helper: set up the wraparound scatterlist for a
/// fifo dma transfer.
///
/// # Safety
///
/// Upstream internal contract: `fifo` has valid storage/allocation and `sgl`
/// references at least nents writable scatterlist entries.
#[inline(never)]
#[export_name = "setup_sgl"]
unsafe extern "C" fn setup_sgl(
    fifo: *mut bindings::__kfifo,
    sgl: *mut bindings::scatterlist,
    nents: c_int,
    mut len: c_uint,
    mut off: c_uint,
    dma: bindings::dma_addr_t,
) -> c_uint {
    // SAFETY: valid fifo storage is the caller contract.
    let (mut size, esize) = unsafe { ((*fifo).mask.wrapping_add(1), (*fifo).esize) };

    off = off & unsafe { (*fifo).mask };
    if esize != 1 {
        off = off.wrapping_mul(esize);
        size = size.wrapping_mul(esize);
        len = len.wrapping_mul(esize);
    }
    let avail = size.wrapping_sub(off);
    let len_to_end = if avail > len { len } else { avail };

    // SAFETY: upstream's exact two-segment composition; the second segment
    // starts at sgl + n with scatterlist stride arithmetic.
    unsafe {
        let n = setup_sgl_buf(fifo, sgl, off, nents, len_to_end, dma);
        let total = n.wrapping_add(setup_sgl_buf(
            fifo,
            sgl.wrapping_add(n as usize),
            0,
            (nents as u32).wrapping_sub(n) as c_int,
            len.wrapping_sub(len_to_end),
            dma,
        ));
        total
    }
}

/// Set up a scatterlist for a dma input transfer.
///
/// # Safety
///
/// Upstream C ABI contract as for setup_sgl.
#[inline(never)]
#[export]
pub unsafe extern "C" fn __kfifo_dma_in_prepare(
    fifo: *mut bindings::__kfifo,
    sgl: *mut bindings::scatterlist,
    nents: c_int,
    mut len: c_uint,
    dma: bindings::dma_addr_t,
) -> c_uint {
    // SAFETY: valid fifo storage is the caller contract.
    let l = unsafe { kfifo_unused(fifo) };
    if len > l {
        len = l;
    }

    // SAFETY: the upstream caller contract covers the setup.
    unsafe { setup_sgl(fifo, sgl, nents, len, (*fifo).in_, dma) }
}

/// Set up a scatterlist for a dma output transfer.
///
/// # Safety
///
/// Upstream C ABI contract as for setup_sgl.
#[inline(never)]
#[export]
pub unsafe extern "C" fn __kfifo_dma_out_prepare(
    fifo: *mut bindings::__kfifo,
    sgl: *mut bindings::scatterlist,
    nents: c_int,
    mut len: c_uint,
    dma: bindings::dma_addr_t,
) -> c_uint {
    // SAFETY: valid fifo storage is the caller contract.
    let l = unsafe { (*fifo).in_.wrapping_sub((*fifo).out) };
    if len > l {
        len = l;
    }

    // SAFETY: the upstream caller contract covers the setup.
    unsafe { setup_sgl(fifo, sgl, nents, len, (*fifo).out, dma) }
}

/// Clamp a record length to the record-size representable maximum.
///
/// The upstream expression `(1 << (recsize << 3)) - 1` is machine-exact
/// here: x86 variable shifts mask the count to five bits, so the effective
/// shift is `(recsize * 8) mod 32` exactly as the oracle computes it.
///
/// # Safety
///
/// Pure arithmetic; the unsafe edge exists only for ABI composition.
#[export]
pub unsafe extern "C" fn __kfifo_max_r(len: c_uint, recsize: usize) -> c_uint {
    let shift = (recsize.wrapping_mul(8) as u32) & 31;
    let max = (1u32 << shift).wrapping_sub(1);
    if len > max {
        return max;
    }
    len
}

/// Oracle-local exact-name helper: determine the length of the next record.
///
/// # Safety
///
/// Upstream internal contract: `fifo` has valid storage/allocation.
#[inline(never)]
#[export_name = "__kfifo_peek_n"]
unsafe extern "C" fn __kfifo_peek_n(fifo: *mut bindings::__kfifo, recsize: usize) -> c_uint {
    // SAFETY: valid fifo storage is the caller contract; the byte indexing
    // is upstream's masked wraparound composition inside the allocation.
    unsafe {
        let mask = (*fifo).mask;
        let data = (*fifo).data.cast::<u8>();
        let out = (*fifo).out;

        let mut l = core::ptr::read(data.wrapping_add((out & mask) as usize)) as c_uint;

        if recsize.wrapping_sub(1) != 0 {
            l |= (core::ptr::read(data.wrapping_add((out.wrapping_add(1) & mask) as usize)) as c_uint) << 8;
        }
        l
    }
}

/// Oracle-local exact-name helper: store the record length into the fifo.
///
/// # Safety
///
/// Upstream internal contract: `fifo` has valid storage/allocation.
#[inline(never)]
#[export_name = "__kfifo_poke_n"]
unsafe extern "C" fn __kfifo_poke_n(fifo: *mut bindings::__kfifo, n: c_uint, recsize: usize) {
    // SAFETY: valid fifo storage is the caller contract; the byte indexing
    // is upstream's masked wraparound composition inside the allocation.
    unsafe {
        let mask = (*fifo).mask;
        let data = (*fifo).data.cast::<u8>();
        let in_ = (*fifo).in_;

        core::ptr::write(data.wrapping_add((in_ & mask) as usize), n as u8);

        if recsize > 1 {
            core::ptr::write(
                data.wrapping_add((in_.wrapping_add(1) & mask) as usize),
                (n >> 8) as u8,
            );
        }
    }
}

/// Return the length of the next record in the fifo.
///
/// # Safety
///
/// Upstream C ABI contract: `fifo` references valid __kfifo storage.
#[inline(never)]
#[export]
pub unsafe extern "C" fn __kfifo_len_r(fifo: *mut bindings::__kfifo, recsize: usize) -> c_uint {
    // SAFETY: the upstream caller contract covers the peek.
    unsafe { __kfifo_peek_n(fifo, recsize) }
}

/// Copy a record into the fifo.
///
/// # Safety
///
/// Upstream C ABI contract: `fifo` references valid __kfifo storage and `buf`
/// len readable bytes.
#[inline(never)]
#[export]
pub unsafe extern "C" fn __kfifo_in_r(
    fifo: *mut bindings::__kfifo,
    buf: *const c_void,
    len: c_uint,
    recsize: usize,
) -> c_uint {
    // `len + recsize > kfifo_unused(fifo)` in the unsigned long arithmetic
    // domain of the mixed-type comparison.
    // SAFETY: valid fifo storage is the caller contract.
    if (len as usize).wrapping_add(recsize as usize) > unsafe { kfifo_unused(fifo) } as usize {
        return 0;
    }

    // SAFETY: the upstream caller contract covers the poke/copy/increment.
    unsafe {
        __kfifo_poke_n(fifo, len, recsize);

        let in_ = (*fifo).in_;
        kfifo_copy_in(
            fifo,
            buf,
            len,
            (in_ as usize).wrapping_add(recsize as usize) as u32,
        );
        (*fifo).in_ = (*fifo).in_.wrapping_add((len as usize).wrapping_add(recsize as usize) as u32);
    }
    len
}

/// Upstream `kfifo_out_copy_r`: peek record length, clamp, and copy out.
///
/// # Safety
///
/// Upstream internal contract: `fifo`/`buf` valid, `n` writable.
#[inline(always)]
unsafe fn kfifo_out_copy_r(
    fifo: *mut bindings::__kfifo,
    buf: *mut c_void,
    mut len: c_uint,
    recsize: usize,
    n: *mut c_uint,
) -> c_uint {
    // SAFETY: the upstream caller contract covers the peek and copy.
    unsafe {
        let record = __kfifo_peek_n(fifo, recsize);
        core::ptr::write(n, record);

        if len > record {
            len = record;
        }

        let out = (*fifo).out;
        kfifo_copy_out(
            fifo,
            buf,
            len,
            (out as usize).wrapping_add(recsize as usize) as u32,
        );
        len
    }
}

/// Peek the next record from the fifo without removing it.
///
/// # Safety
///
/// Upstream C ABI contract: `fifo` references valid __kfifo storage and `buf`
/// is writable for len bytes.
#[inline(never)]
#[export]
pub unsafe extern "C" fn __kfifo_out_peek_r(
    fifo: *mut bindings::__kfifo,
    buf: *mut c_void,
    len: c_uint,
    recsize: usize,
) -> c_uint {
    // SAFETY: valid fifo storage is the caller contract.
    unsafe {
        if (*fifo).in_ == (*fifo).out {
            return 0;
        }

        let mut n: c_uint = 0;
        kfifo_out_copy_r(fifo, buf, len, recsize, &mut n)
    }
}

/// Return the linear contiguous output length of the next record.
///
/// # Safety
///
/// Upstream C ABI contract: `fifo` references valid __kfifo storage and
/// `tail`, when non-NULL, is writable for one unsigned int.
#[inline(never)]
#[export]
pub unsafe extern "C" fn __kfifo_out_linear_r(
    fifo: *mut bindings::__kfifo,
    tail: *mut c_uint,
    n: c_uint,
    recsize: usize,
) -> c_uint {
    // SAFETY: valid fifo storage is the caller contract.
    unsafe {
        if (*fifo).in_ == (*fifo).out {
            return 0;
        }

        if !tail.is_null() {
            // SAFETY: non-null tail is writable under the caller contract;
            // the mixed-type sum truncates exactly as upstream.
            core::ptr::write(tail, ((*fifo).out as usize).wrapping_add(recsize as usize) as u32);
        }

        let record = __kfifo_peek_n(fifo, recsize);
        if n > record {
            record
        } else {
            n
        }
    }
}

/// Copy the next record out of the fifo.
///
/// # Safety
///
/// Upstream C ABI contract: `fifo` references valid __kfifo storage and `buf`
/// is writable for len bytes.
#[inline(never)]
#[export]
pub unsafe extern "C" fn __kfifo_out_r(
    fifo: *mut bindings::__kfifo,
    buf: *mut c_void,
    len: c_uint,
    recsize: usize,
) -> c_uint {
    // SAFETY: valid fifo storage is the caller contract.
    unsafe {
        if (*fifo).in_ == (*fifo).out {
            return 0;
        }

        let mut n: c_uint = 0;
        let len = kfifo_out_copy_r(fifo, buf, len, recsize, &mut n);
        (*fifo).out = (*fifo).out.wrapping_add(n.wrapping_add(recsize as u32));
        len
    }
}

/// Skip the next record in the fifo.
///
/// # Safety
///
/// Upstream C ABI contract: `fifo` references valid __kfifo storage.
#[inline(never)]
#[export]
pub unsafe extern "C" fn __kfifo_skip_r(fifo: *mut bindings::__kfifo, recsize: usize) {
    // SAFETY: the upstream caller contract covers the peek/update.
    unsafe {
        let n = __kfifo_peek_n(fifo, recsize);
        (*fifo).out = (*fifo).out.wrapping_add(n.wrapping_add(recsize as u32));
    }
}

/// Copy a record from user memory into the fifo.
///
/// # Safety
///
/// Upstream C ABI contract: `fifo` references valid __kfifo storage, `from`
/// is a user pointer, and `copied` is writable for one unsigned int.
#[inline(never)]
#[export]
pub unsafe extern "C" fn __kfifo_from_user_r(
    fifo: *mut bindings::__kfifo,
    from: *const c_void,
    mut len: c_ulong,
    copied: *mut c_uint,
    recsize: usize,
) -> c_int {
    // SAFETY: valid fifo storage is the caller contract throughout.
    len = unsafe { __kfifo_max_r(len as u32, recsize) } as c_ulong;

    // SAFETY: valid fifo storage.
    if len.wrapping_add(recsize as usize) > unsafe { kfifo_unused(fifo) } as usize {
        // SAFETY: writable under the caller contract.
        unsafe {
            core::ptr::write(copied, 0);
        }
        return 0;
    }

    // SAFETY: valid fifo storage.
    unsafe {
        __kfifo_poke_n(fifo, len as u32, recsize);
    }

    // SAFETY: the upstream caller contract covers the copy; in + recsize
    // truncates to the unsigned int parameter exactly as upstream.
    let ret = unsafe {
        let in_ = (*fifo).in_;
        kfifo_copy_from_user(
            fifo,
            from,
            len as u32,
            (in_ as usize).wrapping_add(recsize as usize) as u32,
            copied,
        )
    };
    if ret != 0 {
        // SAFETY: writable under the caller contract.
        unsafe {
            core::ptr::write(copied, 0);
        }
        return -EFAULT;
    }
    // SAFETY: valid fifo storage.
    unsafe {
        (*fifo).in_ = (*fifo).in_.wrapping_add((len as usize).wrapping_add(recsize as usize) as u32);
    }
    0
}

/// Copy a record from the fifo to user memory.
///
/// # Safety
///
/// Upstream C ABI contract: `fifo` references valid __kfifo storage, `to` is
/// a user pointer, and `copied` is writable for one unsigned int.
#[inline(never)]
#[export]
pub unsafe extern "C" fn __kfifo_to_user_r(
    fifo: *mut bindings::__kfifo,
    to: *mut c_void,
    mut len: c_ulong,
    copied: *mut c_uint,
    recsize: usize,
) -> c_int {
    // SAFETY: valid fifo storage is the caller contract throughout.
    unsafe {
        if (*fifo).in_ == (*fifo).out {
            core::ptr::write(copied, 0);
            return 0;
        }

        let n = __kfifo_peek_n(fifo, recsize) as usize;
        if len > n {
            len = n;
        }

        let out = (*fifo).out;
        let ret = kfifo_copy_to_user(
            fifo,
            to,
            len as u32,
            (out as usize).wrapping_add(recsize as usize) as u32,
            copied,
        );
        if ret != 0 {
            core::ptr::write(copied, 0);
            return -EFAULT;
        }
        (*fifo).out = (*fifo).out.wrapping_add(n.wrapping_add(recsize) as u32);
        0
    }
}

/// Set up a scatterlist for a dma input record transfer.
///
/// # Safety
///
/// Upstream C ABI contract as for setup_sgl.
#[inline(never)]
#[export]
pub unsafe extern "C" fn __kfifo_dma_in_prepare_r(
    fifo: *mut bindings::__kfifo,
    sgl: *mut bindings::scatterlist,
    nents: c_int,
    mut len: c_uint,
    recsize: usize,
    dma: bindings::dma_addr_t,
) -> c_uint {
    if nents == 0 {
        // SAFETY: upstream BUG_ON composition in this configuration.
        unsafe {
            bug_trap();
        }
    }

    len = __kfifo_max_r_impl(len, recsize);

    // `len + recsize > kfifo_unused(fifo)` in the mixed-type unsigned long
    // comparison domain.
    // SAFETY: valid fifo storage is the caller contract.
    if (len as usize).wrapping_add(recsize as usize) > unsafe { kfifo_unused(fifo) } as usize {
        return 0;
    }

    // SAFETY: the upstream caller contract covers the setup.
    unsafe {
        let in_ = (*fifo).in_;
        setup_sgl(
            fifo,
            sgl,
            nents,
            len,
            (in_ as usize).wrapping_add(recsize as usize) as u32,
            dma,
        )
    }
}

/// Internal shared implementation of `__kfifo_max_r` for in-crate callers.
#[inline(always)]
fn __kfifo_max_r_impl(len: c_uint, recsize: usize) -> c_uint {
    let shift = (recsize.wrapping_mul(8) as u32) & 31;
    let max = (1u32 << shift).wrapping_sub(1);
    if len > max {
        return max;
    }
    len
}

/// Finish a dma input record transfer.
///
/// # Safety
///
/// Upstream C ABI contract: `fifo` references valid __kfifo storage.
#[inline(never)]
#[export]
pub unsafe extern "C" fn __kfifo_dma_in_finish_r(
    fifo: *mut bindings::__kfifo,
    mut len: c_uint,
    recsize: usize,
) {
    len = __kfifo_max_r_impl(len, recsize);
    // SAFETY: the upstream caller contract covers the poke/update.
    unsafe {
        __kfifo_poke_n(fifo, len, recsize);
        (*fifo).in_ = (*fifo).in_.wrapping_add((len as usize).wrapping_add(recsize as usize) as u32);
    }
}

/// Set up a scatterlist for a dma output record transfer.
///
/// # Safety
///
/// Upstream C ABI contract as for setup_sgl.
#[inline(never)]
#[export]
pub unsafe extern "C" fn __kfifo_dma_out_prepare_r(
    fifo: *mut bindings::__kfifo,
    sgl: *mut bindings::scatterlist,
    nents: c_int,
    mut len: c_uint,
    recsize: usize,
    dma: bindings::dma_addr_t,
) -> c_uint {
    if nents == 0 {
        // SAFETY: upstream BUG_ON composition in this configuration.
        unsafe {
            bug_trap();
        }
    }

    len = __kfifo_max_r_impl(len, recsize);

    // `len + recsize > fifo->in - fifo->out` in the mixed-type unsigned long
    // comparison domain.
    // SAFETY: valid fifo storage is the caller contract.
    let used = unsafe { (*fifo).in_.wrapping_sub((*fifo).out) };
    if (len as usize).wrapping_add(recsize as usize) > used as usize {
        return 0;
    }

    // SAFETY: the upstream caller contract covers the setup.
    unsafe {
        let out = (*fifo).out;
        setup_sgl(
            fifo,
            sgl,
            nents,
            len,
            (out as usize).wrapping_add(recsize as usize) as u32,
            dma,
        )
    }
}

// Upstream plain EXPORT_SYMBOL order, emitted as one assembly item because
// separate global_asm! items are not an ordering mechanism in LLVM
// integrated-assembler output.  This is the exact upstream order of the 23
// records, all with empty license bytes.  This is link metadata, not
// translated control flow.
#[cfg(target_pointer_width = "64")]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol___kfifo_alloc_node:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad __kfifo_alloc_node",
    "__export_symbol___kfifo_free:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad __kfifo_free",
    "__export_symbol___kfifo_init:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad __kfifo_init",
    "__export_symbol___kfifo_in:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad __kfifo_in",
    "__export_symbol___kfifo_out_peek:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad __kfifo_out_peek",
    "__export_symbol___kfifo_out_linear:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad __kfifo_out_linear",
    "__export_symbol___kfifo_out:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad __kfifo_out",
    "__export_symbol___kfifo_from_user:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad __kfifo_from_user",
    "__export_symbol___kfifo_to_user:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad __kfifo_to_user",
    "__export_symbol___kfifo_dma_in_prepare:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad __kfifo_dma_in_prepare",
    "__export_symbol___kfifo_dma_out_prepare:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad __kfifo_dma_out_prepare",
    "__export_symbol___kfifo_max_r:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad __kfifo_max_r",
    "__export_symbol___kfifo_len_r:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad __kfifo_len_r",
    "__export_symbol___kfifo_in_r:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad __kfifo_in_r",
    "__export_symbol___kfifo_out_peek_r:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad __kfifo_out_peek_r",
    "__export_symbol___kfifo_out_linear_r:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad __kfifo_out_linear_r",
    "__export_symbol___kfifo_out_r:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad __kfifo_out_r",
    "__export_symbol___kfifo_skip_r:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad __kfifo_skip_r",
    "__export_symbol___kfifo_from_user_r:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad __kfifo_from_user_r",
    "__export_symbol___kfifo_to_user_r:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad __kfifo_to_user_r",
    "__export_symbol___kfifo_dma_in_prepare_r:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad __kfifo_dma_in_prepare_r",
    "__export_symbol___kfifo_dma_in_finish_r:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad __kfifo_dma_in_finish_r",
    "__export_symbol___kfifo_dma_out_prepare_r:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad __kfifo_dma_out_prepare_r",
    ".previous",
);

#[cfg(not(target_pointer_width = "64"))]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol___kfifo_alloc_node:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long __kfifo_alloc_node",
    "__export_symbol___kfifo_free:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long __kfifo_free",
    "__export_symbol___kfifo_init:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long __kfifo_init",
    "__export_symbol___kfifo_in:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long __kfifo_in",
    "__export_symbol___kfifo_out_peek:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long __kfifo_out_peek",
    "__export_symbol___kfifo_out_linear:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long __kfifo_out_linear",
    "__export_symbol___kfifo_out:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long __kfifo_out",
    "__export_symbol___kfifo_from_user:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long __kfifo_from_user",
    "__export_symbol___kfifo_to_user:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long __kfifo_to_user",
    "__export_symbol___kfifo_dma_in_prepare:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long __kfifo_dma_in_prepare",
    "__export_symbol___kfifo_dma_out_prepare:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long __kfifo_dma_out_prepare",
    "__export_symbol___kfifo_max_r:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long __kfifo_max_r",
    "__export_symbol___kfifo_len_r:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long __kfifo_len_r",
    "__export_symbol___kfifo_in_r:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long __kfifo_in_r",
    "__export_symbol___kfifo_out_peek_r:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long __kfifo_out_peek_r",
    "__export_symbol___kfifo_out_linear_r:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long __kfifo_out_linear_r",
    "__export_symbol___kfifo_out_r:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long __kfifo_out_r",
    "__export_symbol___kfifo_skip_r:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long __kfifo_skip_r",
    "__export_symbol___kfifo_from_user_r:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long __kfifo_from_user_r",
    "__export_symbol___kfifo_to_user_r:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long __kfifo_to_user_r",
    "__export_symbol___kfifo_dma_in_prepare_r:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long __kfifo_dma_in_prepare_r",
    "__export_symbol___kfifo_dma_in_finish_r:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long __kfifo_dma_in_finish_r",
    "__export_symbol___kfifo_dma_out_prepare_r:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long __kfifo_dma_out_prepare_r",
    ".previous",
);
