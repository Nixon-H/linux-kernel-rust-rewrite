// SPDX-License-Identifier: GPL-2.0-only
//! Genuine source-level Rust port of Linux 7.3.7 `lib/idr.c` in the active
//! x86-64 validation configuration.
//!
//! The file contains both public allocation families implemented by upstream
//! `lib/idr.c`: the pointer-valued IDR layer over the radix-tree compatibility
//! interface, and the bitmap-valued IDA layer directly over the advanced
//! XArray API.  This port deliberately preserves that object boundary:
//! `idr_preload()` and `idr_destroy()` remain in `lib/radix-tree.c`, where
//! upstream implements them, and no userspace-only `#ifndef __KERNEL__` dump
//! helper is emitted in the kernel object.
//!
//! Active configuration facts are little-endian LP64, 64 xarray slots per
//! node, `CONFIG_BUG` unset, lockdep/prove-RCU disabled, `CONFIG_ZONE_DMA`
//! and `CONFIG_MEMCG` unset, and kmalloc buckets enabled with the active
//! normal/reclaim type layout.  Consequently `WARN_ON_ONCE()`/`WARN()` only
//! evaluate their conditions and emit no diagnostic extern, RCU dereference
//! is a single-copy volatile load, xarray spinlock irqsave composition calls
//! the exact `_raw_spin_*irq*` externs, and `kzalloc_obj(struct ida_bitmap)`
//! lowers to the constant-size `kmalloc_caches[type][7]` plus
//! `__kmalloc_cache_noprof` composition present in the GCC oracle.  No
//! production `rust_helper_*` interface is used.
//!
//! This is a library object, not a module: upstream has no initcall or module
//! glue here, and this port deliberately adds none.  Compiler-generated
//! `.discard.addressable` records in the C oracle are dead link-discarded
//! export-macro metadata and are intentionally not reproduced.

use kernel::bindings;
use kernel::ffi::{c_int, c_long, c_uint, c_ulong, c_void};
use kernel::prelude::*;

// C ABI layout facts used by this object.  They generate no runtime code.
const _: () = assert!(core::mem::size_of::<bindings::xarray>() == 16);
const _: () = assert!(core::mem::offset_of!(bindings::xarray, xa_lock) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::xarray, xa_flags) == 4);
const _: () = assert!(core::mem::offset_of!(bindings::xarray, xa_head) == 8);
const _: () = assert!(core::mem::size_of::<bindings::radix_tree_iter>() == 32);
const _: () = assert!(core::mem::offset_of!(bindings::radix_tree_iter, index) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::radix_tree_iter, next_index) == 8);
const _: () = assert!(core::mem::offset_of!(bindings::radix_tree_iter, tags) == 16);
const _: () = assert!(core::mem::offset_of!(bindings::radix_tree_iter, node) == 24);
const _: () = assert!(core::mem::size_of::<bindings::idr>() == 24);
const _: () = assert!(core::mem::offset_of!(bindings::idr, idr_rt) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::idr, idr_base) == 16);
const _: () = assert!(core::mem::offset_of!(bindings::idr, idr_next) == 20);
const _: () = assert!(core::mem::size_of::<bindings::ida>() == 16);
const _: () = assert!(core::mem::offset_of!(bindings::ida, xa) == 0);
const _: () = assert!(core::mem::size_of::<bindings::ida_bitmap>() == 128);
const _: () = assert!(core::mem::align_of::<bindings::ida_bitmap>() == 8);
const _: () = assert!(core::mem::size_of::<bindings::xa_state>() == 56);
const _: () = assert!(core::mem::offset_of!(bindings::xa_state, xa) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::xa_state, xa_index) == 8);
const _: () = assert!(core::mem::offset_of!(bindings::xa_state, xa_node) == 24);
const _: () = assert!(core::mem::size_of::<c_ulong>() == 8);
const _: () = assert!(core::mem::size_of::<bindings::kmem_buckets>() == 14 * 8);

const IDR_FREE: c_uint = 0;
const ROOT_IS_IDR: bindings::gfp_t = 4;
const IDR_RT_MARKER: bindings::gfp_t =
    ROOT_IS_IDR | 1u32.wrapping_shl(bindings::___GFP_LAST_BIT + IDR_FREE);

const INT_MAX_C: c_int = i32::MAX;
const ENOMEM: c_int = 12;
const ENOSPC: c_int = 28;
const EINVAL: c_int = 22;
const ENOENT: c_int = 2;
const MAX_ERRNO_ULONG: c_ulong = 4095;

const XA_FREE_MARK: bindings::xa_mark_t = 0;
const XAS_RESTART_ADDR: c_ulong = 3;

const BITS_PER_LONG_ULONG: c_ulong = bindings::BITS_PER_LONG as c_ulong;
const BITS_PER_XA_VALUE: c_ulong = BITS_PER_LONG_ULONG - 1;
const BITS_PER_XA_VALUE_UINT: c_uint = (BITS_PER_LONG_ULONG - 1) as c_uint;
const IDA_BITMAP_BITS: c_ulong = 1024;
const IDA_BITMAP_BITS_UINT: c_uint = 1024;
const _: () = assert!(BITS_PER_LONG_ULONG == 64);
const _: () = assert!(BITS_PER_XA_VALUE == 63);
const _: () = assert!(
    IDA_BITMAP_BITS as usize == core::mem::size_of::<bindings::ida_bitmap>() * 8
);

#[cfg(CONFIG_BASE_SMALL = "y")]
const XA_CHUNK_SHIFT: c_ulong = 4;
#[cfg(not(CONFIG_BASE_SMALL = "y"))]
const XA_CHUNK_SHIFT: c_ulong = 6;
const XA_CHUNK_MASK: c_ulong = (1 << XA_CHUNK_SHIFT) - 1;
const _: () = assert!(XA_CHUNK_MASK == 63);

// ---------------------------------------------------------------------------
// Upstream scalar/entry encoding helpers.
// ---------------------------------------------------------------------------

/// Active `WARN_ON_ONCE()` semantics with `CONFIG_BUG` disabled: evaluate the
/// condition, emit no diagnostic extern, and return it as a boolean.
#[inline(always)]
fn warn_on_once(condition: bool) -> bool {
    condition
}

/// `ERR_PTR(err)` for a negative errno passed as a C long.
#[inline(always)]
fn err_ptr(err: c_long) -> *mut c_void {
    err as *mut c_void
}

/// `IS_ERR(ptr)` under the kernel's 4095-byte errno reserve.
#[inline(always)]
fn is_err(ptr: *mut c_void) -> bool {
    (ptr as c_ulong) >= (-(MAX_ERRNO_ULONG as c_long)) as c_ulong
}

/// `PTR_ERR(ptr)` truncated to the function's int return type.
#[inline(always)]
fn ptr_err(ptr: *mut c_void) -> c_int {
    (ptr as c_long) as c_int
}

/// `xa_mk_value(v)`: `(v << 1) | 1`.
#[inline(always)]
fn xa_mk_value(v: c_ulong) -> *mut c_void {
    ((v << 1) | 1) as *mut c_void
}

/// `xa_to_value(entry)`: `(unsigned long)entry >> 1`.
#[inline(always)]
fn xa_to_value(entry: *mut c_void) -> c_ulong {
    (entry as c_ulong) >> 1
}

/// `xa_is_value(entry)`: low bit set.
#[inline(always)]
fn xa_is_value(entry: *mut c_void) -> bool {
    (entry as c_ulong) & 1 != 0
}

/// `xa_is_internal(entry)`: low two bits exactly `10b`.
#[inline(always)]
fn xa_is_internal(entry: *mut c_void) -> bool {
    (entry as c_ulong) & 3 == 2
}

/// `xa_mk_internal(v)`: `(v << 2) | 2` in unsigned-word arithmetic.
#[inline(always)]
fn xa_mk_internal(v: c_ulong) -> c_ulong {
    (v << 2) | 2
}

/// `xa_is_retry(entry)` for `XA_RETRY_ENTRY = xa_mk_internal(256)`.
#[inline(always)]
fn xa_is_retry(entry: *mut c_void) -> bool {
    entry as c_ulong == xa_mk_internal(256)
}

/// `xa_err()` encoded-error extraction.  Error entries are sign-extended
/// negative errnos shifted into the internal-entry representation.
#[inline(always)]
fn xa_err(entry: *mut c_void) -> c_int {
    let value = entry as c_ulong;
    let bound = xa_mk_internal((-(MAX_ERRNO_ULONG as c_long)) as c_ulong);
    if xa_is_internal(entry) && value >= bound {
        ((entry as c_long) >> 2) as c_int
    } else {
        0
    }
}

/// Upstream header-inline `xas_error()`.
#[inline(always)]
unsafe fn xas_error(xas: *const bindings::xa_state) -> c_int {
    // SAFETY: the caller supplies a valid xa_state.  xa_node is inspected as
    // the upstream control-word encoding, not dereferenced.
    unsafe { xa_err((*xas).xa_node as *mut c_void) }
}

/// Upstream header-inline `xas_set()`: set the index and restart the walk.
#[inline(always)]
unsafe fn xas_set(xas: *mut bindings::xa_state, index: c_ulong) {
    // SAFETY: the caller supplies a valid writable xa_state.
    unsafe {
        (*xas).xa_index = index;
        (*xas).xa_node = XAS_RESTART_ADDR as *mut bindings::xa_node;
    }
}

/// Construct an xa_state exactly as the upstream `XA_STATE()` macro.
#[inline(always)]
fn xa_state_new(xa: *mut bindings::xarray, index: c_ulong) -> bindings::xa_state {
    bindings::xa_state {
        xa,
        xa_index: index,
        xa_shift: 0,
        xa_sibs: 0,
        xa_offset: 0,
        xa_pad: 0,
        xa_node: XAS_RESTART_ADDR as *mut bindings::xa_node,
        xa_alloc: core::ptr::null_mut(),
        xa_update: None,
        xa_lru: core::ptr::null_mut(),
    }
}

/// Active-config `rcu_dereference_raw` of one pointer-sized slot.
///
/// # Safety
///
/// `slot` must name a valid aligned pointer word for the duration of the load.
#[inline(always)]
unsafe fn rcu_dereference_raw(slot: *const *mut c_void) -> *mut c_void {
    // SAFETY: the caller supplies valid slot storage.  In the validated
    // non-lockdep x86 configuration this is a volatile single-copy load.
    unsafe { core::ptr::read_volatile(slot) }
}

/// `radix_tree_iter_init()`: zero the current index and seed next_index.
#[inline(always)]
unsafe fn radix_tree_iter_init(iter: *mut bindings::radix_tree_iter, start: c_ulong) {
    // SAFETY: the caller supplies valid iterator storage.  Upstream leaves
    // tags intentionally uninitialized; radix_tree_next_chunk initializes it
    // for successful tagged lookups, and these untagged callers do not use it.
    unsafe {
        (*iter).index = 0;
        (*iter).next_index = start;
    }
}

/// `radix_tree_iter_retry()`: retry the current chunk and return NULL.
#[inline(always)]
unsafe fn radix_tree_iter_retry(iter: *mut bindings::radix_tree_iter) -> *mut *mut c_void {
    // SAFETY: the caller supplies valid iterator storage.
    unsafe {
        (*iter).next_index = (*iter).index;
        (*iter).tags = 0;
    }
    core::ptr::null_mut()
}

/// Untagged `radix_tree_next_slot()` (`flags == 0`), the only form used by
/// upstream idr iteration.  This preserves the exact chunk countdown,
/// unsigned index wrapping, and early-return shape of the header inline.
///
/// # Safety
///
/// `slot` must be the live chunk slot represented by `iter` when non-NULL.
#[inline(always)]
unsafe fn radix_tree_next_slot_plain(
    mut slot: *mut *mut c_void,
    iter: *mut bindings::radix_tree_iter,
) -> *mut *mut c_void {
    // SAFETY: the iterator/slot pair follows the upstream radix-tree chunk
    // contract.  Pointer arithmetic occurs only inside the live chunk because
    // count is positive exactly while slots remain in that chunk.
    unsafe {
        let mut count = ((*iter).next_index.wrapping_sub((*iter).index)) as i64;
        loop {
            count = count.wrapping_sub(1);
            if count <= 0 {
                break;
            }
            slot = slot.add(1);
            (*iter).index = (*iter).index.wrapping_add(1);
            if !core::ptr::read_volatile(slot).is_null() {
                return slot;
            }
        }
        core::ptr::null_mut()
    }
}

// ---------------------------------------------------------------------------
// Bit-scan and bit-operation composition.
// ---------------------------------------------------------------------------

/// Mask bits `low..=high` in one 64-bit word.  The small-constant users in
/// this file pass `high < 64` and `low <= high` on every reachable path.
#[inline(always)]
fn genmask64(high: c_ulong, low: c_ulong) -> c_ulong {
    (c_ulong::MAX >> (63 - high)) & (c_ulong::MAX << low)
}

/// Small-constant form of `find_next_zero_bit()` used upstream for
/// `BITS_PER_XA_VALUE` (63) value-entry scans.  This branch is inline in the
/// oracle; only the 1024-bit IDA bitmap scans are out-of-line externs.
#[inline(always)]
unsafe fn find_next_zero_bit_small(
    addr: *const c_ulong,
    size: c_ulong,
    offset: c_ulong,
) -> c_ulong {
    // SAFETY: size is the upstream 63-bit small constant and addr names the
    // caller's valid bitmap word.  The offset>=size guard precedes the load,
    // matching the header-inline control flow.
    unsafe {
        if offset >= size {
            return size;
        }
        let mask = genmask64(size - 1, offset);
        let val = core::ptr::read(addr) | !mask;
        if val == c_ulong::MAX {
            size
        } else {
            (!val).trailing_zeros() as c_ulong
        }
    }
}

/// x86 non-atomic `btsq` used by upstream `__set_bit()`.
///
/// # Safety
///
/// `addr` must reference bitmap storage containing bit `nr` under the caller's
/// synchronization contract.
#[inline(always)]
unsafe fn bit_set(nr: c_ulong, addr: *mut c_ulong) {
    // SAFETY: the caller supplies valid writable bitmap storage.  This is the
    // upstream volatile non-atomic RMW bitop used under xa_lock serialization.
    unsafe {
        core::arch::asm!(
            "bts qword ptr [{addr}], {nr}",
            addr = in(reg) addr,
            nr = in(reg) nr,
            options(nostack),
        );
    }
}

/// x86 non-atomic `btrq` used by upstream `__clear_bit()`.
///
/// # Safety
///
/// `addr` must reference bitmap storage containing bit `nr` under the caller's
/// synchronization contract.
#[inline(always)]
unsafe fn bit_clear(nr: c_ulong, addr: *mut c_ulong) {
    // SAFETY: same writable bitmap contract as bit_set().
    unsafe {
        core::arch::asm!(
            "btr qword ptr [{addr}], {nr}",
            addr = in(reg) addr,
            nr = in(reg) nr,
            options(nostack),
        );
    }
}

/// x86 variable-index `btq` used by upstream `test_bit()`.
///
/// # Safety
///
/// `addr` must reference bitmap storage containing bit `nr`.
#[inline(always)]
unsafe fn bit_test(nr: c_ulong, addr: *const c_ulong) -> bool {
    let old: u8;
    // SAFETY: the caller supplies valid bitmap storage.  The instruction is
    // upstream's volatile bit test composition; the result is the carry flag.
    unsafe {
        core::arch::asm!(
            "bt qword ptr [{addr}], {nr}",
            "setc {old}",
            addr = in(reg) addr,
            nr = in(reg) nr,
            old = out(reg_byte) old,
            options(nostack),
        );
    }
    old != 0
}

// ---------------------------------------------------------------------------
// Locking and constant-size allocation composition.
// ---------------------------------------------------------------------------

/// `xa_lock_irqsave()` in the active spinlock configuration.
///
/// # Safety
///
/// `xa` must be a valid xarray whose lock may be acquired by the caller.
#[inline(always)]
unsafe fn xa_lock_irqsave(xa: *mut bindings::xarray) -> c_ulong {
    // SAFETY: xa_lock is the first member of struct xarray-compatible lock
    // storage and the extern consumes the raw lock implementation type.
    unsafe {
        let lock = core::ptr::addr_of_mut!((*xa).xa_lock).cast::<bindings::raw_spinlock_t>();
        bindings::_raw_spin_lock_irqsave(lock)
    }
}

/// `xa_unlock_irqrestore()` in the active spinlock configuration.
///
/// # Safety
///
/// The caller must hold the xarray lock with matching irqsave state.
#[inline(always)]
unsafe fn xa_unlock_irqrestore(xa: *mut bindings::xarray, flags: c_ulong) {
    // SAFETY: lock ownership and flags are the caller's upstream contract.
    unsafe {
        let lock = core::ptr::addr_of_mut!((*xa).xa_lock).cast::<bindings::raw_spinlock_t>();
        bindings::_raw_spin_unlock_irqrestore(lock, flags);
    }
}

/// `xas_lock_irqsave()` is exactly `xa_lock_irqsave(xas->xa)`.
///
/// # Safety
///
/// `xas` must be valid and reference a valid xarray.
#[inline(always)]
unsafe fn xas_lock_irqsave(xas: *mut bindings::xa_state) -> c_ulong {
    // SAFETY: caller supplies the valid xas/xarray pair.
    unsafe { xa_lock_irqsave((*xas).xa) }
}

/// `xas_unlock_irqrestore()` is exactly `xa_unlock_irqrestore(xas->xa)`.
///
/// # Safety
///
/// Lock ownership and flags are the caller's upstream contract.
#[inline(always)]
unsafe fn xas_unlock_irqrestore(xas: *mut bindings::xa_state, flags: c_ulong) {
    // SAFETY: caller supplies the valid xas/xarray pair and matching state.
    unsafe { xa_unlock_irqrestore((*xas).xa, flags) }
}

/// Allocate a zeroed 128-byte `struct ida_bitmap` using the exact active
/// constant-size kmalloc-cache composition.
///
/// Upstream expands `kzalloc_obj(*bitmap, gfp)` to `_kmalloc_noprof(128,
/// gfp|__GFP_ZERO)`.  The constant size selects bucket index 7.  With
/// `CONFIG_ZONE_DMA`, `CONFIG_MEMCG`, and kmalloc partitioning disabled, the
/// active type calculation is normal vs reclaim according solely to
/// `__GFP_RECLAIMABLE`; each bucket row is fourteen pointers in this build.
///
/// # Safety
///
/// May fail and returns NULL exactly like upstream.  `gfp` must be valid for
/// the caller's context.
#[inline(always)]
unsafe fn kzalloc_ida_bitmap(gfp: bindings::gfp_t) -> *mut bindings::ida_bitmap {
    const KMALLOC_TYPE_NORMAL: usize = 0;
    const KMALLOC_TYPE_RECLAIM: usize = 1;
    const KMALLOC_128_INDEX: usize = 7;
    const KMALLOC_BUCKET_LEN: usize = 14;

    // SAFETY: kmalloc_caches is initialized before normal kernel IDA use and
    // remains valid for the kernel lifetime.  Reading one flattened pointer
    // word reproduces kmalloc_caches[type][7] without taking a Rust reference
    // to the mutable extern object.
    unsafe {
        let flags = gfp | bindings::__GFP_ZERO;
        let kind = if flags & (1u32 << bindings::___GFP_RECLAIMABLE_BIT) == 0 {
            KMALLOC_TYPE_NORMAL
        } else {
            KMALLOC_TYPE_RECLAIM
        };
        let base = core::ptr::addr_of_mut!(bindings::kmalloc_caches).cast::<*mut bindings::kmem_cache>();
        let cache = core::ptr::read(base.add(kind * KMALLOC_BUCKET_LEN + KMALLOC_128_INDEX));
        bindings::__kmalloc_cache_noprof(
            cache,
            flags,
            core::mem::size_of::<bindings::ida_bitmap>(),
        ) as *mut bindings::ida_bitmap
    }
}

// ---------------------------------------------------------------------------
// IDR public interface.
// ---------------------------------------------------------------------------

/// # Safety
///
/// Upstream contract: caller serializes IDR modification; `nextid` is valid
/// and `ptr` has the lifetime properties required by the caller.
#[export]
pub(crate) unsafe extern "C" fn idr_alloc_u32(
    idr: *mut bindings::idr,
    ptr: *mut c_void,
    nextid: *mut u32,
    max: c_ulong,
    gfp: bindings::gfp_t,
) -> c_int {
    unsafe {
        let mut iter: bindings::radix_tree_iter = core::mem::zeroed();
        let base = (*idr).idr_base;
        let mut id = *nextid;

        if warn_on_once((*idr).idr_rt.xa_flags & ROOT_IS_IDR == 0) {
            (*idr).idr_rt.xa_flags |= IDR_RT_MARKER;
        }
        if max < base as c_ulong {
            return -ENOSPC;
        }

        id = if id < base { 0 } else { id.wrapping_sub(base) };
        radix_tree_iter_init(core::ptr::addr_of_mut!(iter), id as c_ulong);
        let slot = bindings::idr_get_free(
            core::ptr::addr_of_mut!((*idr).idr_rt),
            core::ptr::addr_of_mut!(iter),
            gfp,
            max - base as c_ulong,
        );
        if is_err(slot.cast::<c_void>()) {
            return ptr_err(slot.cast::<c_void>());
        }

        *nextid = iter.index.wrapping_add(base as c_ulong) as u32;
        // There is a memory barrier inside radix_tree_iter_replace().
        bindings::radix_tree_iter_replace(
            core::ptr::addr_of_mut!((*idr).idr_rt),
            core::ptr::addr_of!(iter),
            slot,
            ptr,
        );
        bindings::radix_tree_iter_tag_clear(
            core::ptr::addr_of_mut!((*idr).idr_rt),
            core::ptr::addr_of!(iter),
            IDR_FREE,
        );
        0
    }
}

/// # Safety
///
/// Upstream contract: caller serializes IDR modification.
#[export]
pub(crate) unsafe extern "C" fn idr_alloc(
    idr: *mut bindings::idr,
    ptr: *mut c_void,
    start: c_int,
    end: c_int,
    gfp: bindings::gfp_t,
) -> c_int {
    unsafe {
        let mut id = start as u32;
        if warn_on_once(start < 0) {
            return -EINVAL;
        }

        let max = if end > 0 { (end - 1) as c_ulong } else { INT_MAX_C as c_ulong };
        let ret = idr_alloc_u32(idr, ptr, core::ptr::addr_of_mut!(id), max, gfp);
        if ret != 0 {
            return ret;
        }
        id as c_int
    }
}

/// # Safety
///
/// Upstream contract: caller serializes IDR modification.
#[export]
pub(crate) unsafe extern "C" fn idr_alloc_cyclic(
    idr: *mut bindings::idr,
    ptr: *mut c_void,
    start: c_int,
    end: c_int,
    gfp: bindings::gfp_t,
) -> c_int {
    unsafe {
        let mut id = (*idr).idr_next;
        let max = if end > 0 { end - 1 } else { INT_MAX_C };

        if (id as c_int) < start {
            id = start as u32;
        }

        let mut err = idr_alloc_u32(idr, ptr, core::ptr::addr_of_mut!(id), max as c_ulong, gfp);
        if err == -ENOSPC && id > start as u32 {
            id = start as u32;
            err = idr_alloc_u32(idr, ptr, core::ptr::addr_of_mut!(id), max as c_ulong, gfp);
        }
        if err != 0 {
            return err;
        }

        (*idr).idr_next = id.wrapping_add(1);
        id as c_int
    }
}

/// # Safety
///
/// Upstream contract: caller serializes IDR modification.
#[export]
pub(crate) unsafe extern "C" fn idr_remove(idr: *mut bindings::idr, id: c_ulong) -> *mut c_void {
    unsafe {
        bindings::radix_tree_delete_item(
            core::ptr::addr_of_mut!((*idr).idr_rt),
            id.wrapping_sub((*idr).idr_base as c_ulong),
            core::ptr::null_mut(),
        )
    }
}

/// # Safety
///
/// Upstream contract: RCU read-side lifetime rules apply to returned objects.
#[export]
pub(crate) unsafe extern "C" fn idr_find(idr: *const bindings::idr, id: c_ulong) -> *mut c_void {
    unsafe {
        bindings::radix_tree_lookup(
            core::ptr::addr_of!((*idr).idr_rt),
            id.wrapping_sub((*idr).idr_base as c_ulong),
        )
    }
}

/// # Safety
///
/// Upstream contract: iteration may be concurrent under the documented RCU
/// rules.  `fn_` must be a valid callback, as in C.
#[export]
pub(crate) unsafe extern "C" fn idr_for_each(
    idr: *const bindings::idr,
    fn_: Option<unsafe extern "C" fn(c_int, *mut c_void, *mut c_void) -> c_int>,
    data: *mut c_void,
) -> c_int {
    unsafe {
        // Upstream calls the callback without a NULL test.  The C ABI type is
        // a non-null function pointer on every valid call; unwrap_unchecked
        // encodes that contract without adding a panic path absent from C.
        let callback = fn_.unwrap_unchecked();
        let mut iter: bindings::radix_tree_iter = core::mem::zeroed();
        let base = (*idr).idr_base as c_int;
        let base_word = (base as i64) as c_ulong;
        let mut slot = core::ptr::null_mut::<*mut c_void>();

        radix_tree_iter_init(core::ptr::addr_of_mut!(iter), 0);
        loop {
            if slot.is_null() {
                slot = bindings::radix_tree_next_chunk(
                    core::ptr::addr_of!((*idr).idr_rt),
                    core::ptr::addr_of_mut!(iter),
                    0,
                );
                if slot.is_null() {
                    break;
                }
            }

            let id = iter.index.wrapping_add(base_word);
            if warn_on_once(id > INT_MAX_C as c_ulong) {
                break;
            }
            let entry = rcu_dereference_raw(slot as *const *mut c_void);
            let ret = callback(id as c_int, entry, data);
            if ret != 0 {
                return ret;
            }

            slot = radix_tree_next_slot_plain(slot, core::ptr::addr_of_mut!(iter));
        }
        0
    }
}

/// # Safety
///
/// Upstream contract: iteration may be concurrent under the documented RCU
/// rules.  `nextid` must be valid writable storage.
#[export]
pub(crate) unsafe extern "C" fn idr_get_next_ul(
    idr: *mut bindings::idr,
    nextid: *mut c_ulong,
) -> *mut c_void {
    unsafe {
        let mut iter: bindings::radix_tree_iter = core::mem::zeroed();
        let base = (*idr).idr_base as c_ulong;
        let mut id = *nextid;
        let mut slot = core::ptr::null_mut::<*mut c_void>();
        let entry;

        id = if id < base { 0 } else { id.wrapping_sub(base) };
        radix_tree_iter_init(core::ptr::addr_of_mut!(iter), id);
        let head = core::ptr::addr_of_mut!((*idr).idr_rt.xa_head);

        loop {
            if slot.is_null() {
                slot = bindings::radix_tree_next_chunk(
                    core::ptr::addr_of!((*idr).idr_rt),
                    core::ptr::addr_of_mut!(iter),
                    0,
                );
                if slot.is_null() {
                    return core::ptr::null_mut();
                }
            }

            let candidate = rcu_dereference_raw(slot as *const *mut c_void);
            if candidate.is_null() {
                slot = radix_tree_next_slot_plain(slot, core::ptr::addr_of_mut!(iter));
                continue;
            }
            if !xa_is_internal(candidate) {
                entry = candidate;
                break;
            }
            if slot != head && !xa_is_retry(candidate) {
                entry = candidate;
                break;
            }

            slot = radix_tree_iter_retry(core::ptr::addr_of_mut!(iter));
            // The C for-loop still evaluates its increment expression after
            // the body.  With next_index == index this returns NULL without
            // touching the null slot, then the condition fetches a new chunk.
            slot = radix_tree_next_slot_plain(slot, core::ptr::addr_of_mut!(iter));
        }

        *nextid = iter.index.wrapping_add(base);
        entry
    }
}

/// # Safety
///
/// Upstream contract: `nextid` must be valid writable storage.
#[export]
pub(crate) unsafe extern "C" fn idr_get_next(
    idr: *mut bindings::idr,
    nextid: *mut c_int,
) -> *mut c_void {
    unsafe {
        let mut id = *nextid as c_ulong;
        let entry = idr_get_next_ul(idr, core::ptr::addr_of_mut!(id));

        if warn_on_once(id > INT_MAX_C as c_ulong) {
            return core::ptr::null_mut();
        }
        *nextid = id as c_int;
        entry
    }
}

/// # Safety
///
/// Upstream contract: replacement obeys the documented RCU/lifetime rules.
#[export]
pub(crate) unsafe extern "C" fn idr_replace(
    idr: *mut bindings::idr,
    ptr: *mut c_void,
    id: c_ulong,
) -> *mut c_void {
    unsafe {
        let mut node = core::ptr::null_mut::<bindings::xa_node>();
        let mut slot = core::ptr::null_mut::<*mut c_void>();
        let index = id.wrapping_sub((*idr).idr_base as c_ulong);

        let entry = bindings::__radix_tree_lookup(
            core::ptr::addr_of!((*idr).idr_rt),
            index,
            core::ptr::addr_of_mut!(node),
            core::ptr::addr_of_mut!(slot),
        );
        if slot.is_null()
            || bindings::radix_tree_tag_get(
                core::ptr::addr_of!((*idr).idr_rt),
                index,
                IDR_FREE,
            ) != 0
        {
            return err_ptr(-(ENOENT as c_long));
        }

        bindings::__radix_tree_replace(
            core::ptr::addr_of_mut!((*idr).idr_rt),
            node,
            slot,
            ptr,
        );
        entry
    }
}

// ---------------------------------------------------------------------------
// IDA implementation helpers.
// ---------------------------------------------------------------------------

/// Result of one locked scan in `ida_alloc_range()`.  This is control-flow
/// encoding only; it is not a semantic state visible outside the function.
enum IdaScanExit {
    Out,
    Alloc,
    Nospc,
}

/// Upstream `xas_not_node()` control-word test.
#[inline(always)]
fn xas_not_node(node: *mut bindings::xa_node) -> bool {
    node.is_null() || (node as c_ulong) & 3 != 0
}

/// Active-config `xa_entry()` used by xas_next_entry().
///
/// # Safety
///
/// `node` must be valid and `offset` must obey the xa_node slot bounds
/// contract enforced by the surrounding upstream walk.
#[inline(always)]
unsafe fn xa_entry(
    _xa: *mut bindings::xarray,
    node: *mut bindings::xa_node,
    offset: c_uint,
) -> *mut c_void {
    // SAFETY: the upstream walker only calls this with offset < 64.  Forming
    // the slot address with addr_of_mut avoids creating a Rust reference to
    // intrusive xarray storage; the load is the active RCU single-copy load.
    unsafe {
        let slot = core::ptr::addr_of_mut!((*node).slots)
            .cast::<*mut c_void>()
            .add(offset as usize);
        rcu_dereference_raw(slot as *const *mut c_void)
    }
}

/// Upstream header-inline `xas_next_entry()`, including all hard-case
/// fallbacks to out-of-line `xas_find()`.
///
/// # Safety
///
/// `xas` must be a valid advanced xarray walk state under the caller's lock.
unsafe fn xas_next_entry(xas: *mut bindings::xa_state, max: c_ulong) -> *mut c_void {
    unsafe {
        let node = (*xas).xa_node;
        if xas_not_node(node)
            || (*node).shift != 0
            || (*xas).xa_offset as c_ulong != ((*xas).xa_index & XA_CHUNK_MASK)
        {
            return bindings::xas_find(xas, max);
        }

        loop {
            if (*xas).xa_index >= max {
                return bindings::xas_find(xas, max);
            }
            if (*xas).xa_offset as c_ulong == XA_CHUNK_MASK {
                return bindings::xas_find(xas, max);
            }
            let entry = xa_entry((*xas).xa, node, (*xas).xa_offset as c_uint + 1);
            if xa_is_internal(entry) {
                return bindings::xas_find(xas, max);
            }
            (*xas).xa_offset = (*xas).xa_offset.wrapping_add(1);
            (*xas).xa_index = (*xas).xa_index.wrapping_add(1);
            if !entry.is_null() {
                return entry;
            }
        }
    }
}

// ---------------------------------------------------------------------------
// IDA public interface.
// ---------------------------------------------------------------------------

/// # Safety
///
/// Upstream contract: any context; the IDA lock is taken internally.  `ida`
/// must refer to valid initialized storage.
#[export]
pub(crate) unsafe extern "C" fn ida_alloc_range(
    ida: *mut bindings::ida,
    min: c_uint,
    max: c_uint,
    gfp: bindings::gfp_t,
) -> c_int {
    unsafe {
        let min_chunk = min / IDA_BITMAP_BITS_UINT;
        let mut xas = xa_state_new(
            core::ptr::addr_of_mut!((*ida).xa),
            min_chunk as c_ulong,
        );
        let mut bit = min % IDA_BITMAP_BITS_UINT;
        let mut alloc = core::ptr::null_mut::<bindings::ida_bitmap>();
        let mut max = max;

        if (min as c_int) < 0 {
            return -ENOSPC;
        }
        if (max as c_int) < 0 {
            max = INT_MAX_C as c_uint;
        }
        let max_chunk = max / IDA_BITMAP_BITS_UINT;

        'retry: loop {
            let flags = xas_lock_irqsave(core::ptr::addr_of_mut!(xas));
            // The first `next:` label entry performs xas_find_marked exactly
            // once.  Later full-bitmap iterations re-enter through the single
            // explicit call in the `bit == IDA_BITMAP_BITS` continuation
            // below, which is the upstream `goto next` edge.
            let mut bitmap = bindings::xas_find_marked(
                core::ptr::addr_of_mut!(xas),
                max_chunk as c_ulong,
                XA_FREE_MARK,
            ) as *mut bindings::ida_bitmap;
            let mut scan_exit = IdaScanExit::Out;

            'scan: loop {
                if xas.xa_index > min_chunk as c_ulong {
                    bit = 0;
                }
                if xas
                    .xa_index
                    .wrapping_mul(IDA_BITMAP_BITS)
                    .wrapping_add(bit as c_ulong)
                    > max as c_ulong
                {
                    scan_exit = IdaScanExit::Nospc;
                    break 'scan;
                }

                if xa_is_value(bitmap.cast::<c_void>()) {
                    let mut tmp = xa_to_value(bitmap.cast::<c_void>());

                    if bit < BITS_PER_XA_VALUE_UINT {
                        bit = find_next_zero_bit_small(
                            core::ptr::addr_of!(tmp),
                            BITS_PER_XA_VALUE,
                            bit as c_ulong,
                        ) as c_uint;
                        if xas
                            .xa_index
                            .wrapping_mul(IDA_BITMAP_BITS)
                            .wrapping_add(bit as c_ulong)
                            > max as c_ulong
                        {
                            scan_exit = IdaScanExit::Nospc;
                            break 'scan;
                        }
                        if bit < BITS_PER_XA_VALUE_UINT {
                            tmp |= (1 as c_ulong) << bit;
                            bindings::xas_store(
                                core::ptr::addr_of_mut!(xas),
                                xa_mk_value(tmp),
                            );
                            break 'scan;
                        }
                    }

                    let mut replacement = alloc;
                    if replacement.is_null() {
                        replacement = kzalloc_ida_bitmap(bindings::GFP_NOWAIT);
                    }
                    if replacement.is_null() {
                        scan_exit = IdaScanExit::Alloc;
                        break 'scan;
                    }
                    bitmap = replacement;
                    (*replacement).bitmap[0] = tmp;
                    bindings::xas_store(
                        core::ptr::addr_of_mut!(xas),
                        bitmap.cast::<c_void>(),
                    );
                    if xas_error(core::ptr::addr_of!(xas)) != 0 {
                        (*replacement).bitmap[0] = 0;
                        break 'scan;
                    }
                    /* Fall through to the bitmap scan. */
                }

                if !bitmap.is_null() {
                    bit = bindings::_find_next_zero_bit(
                        (*bitmap).bitmap.as_ptr(),
                        IDA_BITMAP_BITS,
                        bit as c_ulong,
                    ) as c_uint;
                    if xas
                        .xa_index
                        .wrapping_mul(IDA_BITMAP_BITS)
                        .wrapping_add(bit as c_ulong)
                        > max as c_ulong
                    {
                        scan_exit = IdaScanExit::Nospc;
                        break 'scan;
                    }
                    if bit as c_ulong == IDA_BITMAP_BITS {
                        // `goto next`: obtain the next marked chunk before
                        // re-entering the scan loop.
                        bitmap = bindings::xas_find_marked(
                            core::ptr::addr_of_mut!(xas),
                            max_chunk as c_ulong,
                            XA_FREE_MARK,
                        ) as *mut bindings::ida_bitmap;
                        continue 'scan;
                    }

                    bit_set(bit as c_ulong, (*bitmap).bitmap.as_mut_ptr());
                    if bindings::_find_first_zero_bit(
                        (*bitmap).bitmap.as_ptr(),
                        IDA_BITMAP_BITS,
                    ) == IDA_BITMAP_BITS
                    {
                        bindings::xas_clear_mark(
                            core::ptr::addr_of_mut!(xas),
                            XA_FREE_MARK,
                        );
                    }
                } else {
                    if bit < BITS_PER_XA_VALUE_UINT {
                        bitmap = xa_mk_value((1 as c_ulong) << bit) as *mut bindings::ida_bitmap;
                    } else {
                        let mut replacement = alloc;
                        if replacement.is_null() {
                            replacement = kzalloc_ida_bitmap(bindings::GFP_NOWAIT);
                        }
                        if replacement.is_null() {
                            scan_exit = IdaScanExit::Alloc;
                            break 'scan;
                        }
                        bit_set(bit as c_ulong, (*replacement).bitmap.as_mut_ptr());
                        bitmap = replacement;
                    }
                    bindings::xas_store(
                        core::ptr::addr_of_mut!(xas),
                        bitmap.cast::<c_void>(),
                    );
                }
                break 'scan;
            }

            xas_unlock_irqrestore(core::ptr::addr_of_mut!(xas), flags);

            match scan_exit {
                IdaScanExit::Nospc => {
                    // Upstream calls kfree unconditionally here, including
                    // kfree(NULL); do not optimize away the extern event.
                    bindings::kfree(alloc.cast::<c_void>());
                    return -ENOSPC;
                }
                IdaScanExit::Alloc => {
                    alloc = kzalloc_ida_bitmap(gfp);
                    if alloc.is_null() {
                        return -ENOMEM;
                    }
                    xas_set(core::ptr::addr_of_mut!(xas), min_chunk as c_ulong);
                    bit = min % IDA_BITMAP_BITS_UINT;
                    continue 'retry;
                }
                IdaScanExit::Out => {}
            }

            if bindings::xas_nomem(core::ptr::addr_of_mut!(xas), gfp) {
                xas.xa_index = min_chunk as c_ulong;
                bit = min % IDA_BITMAP_BITS_UINT;
                continue 'retry;
            }
            if bitmap != alloc {
                // This is also deliberately not NULL-gated: upstream's
                // pointer comparison permits kfree(NULL) whenever bitmap is
                // a value or real bitmap while no preallocation exists.
                bindings::kfree(alloc.cast::<c_void>());
            }
            let err = xas_error(core::ptr::addr_of!(xas));
            if err != 0 {
                return err;
            }
            return xas
                .xa_index
                .wrapping_mul(IDA_BITMAP_BITS)
                .wrapping_add(bit as c_ulong) as c_int;
        }
    }
}

/// # Safety
///
/// Upstream contract: any context; the IDA lock is taken internally.
#[export]
pub(crate) unsafe extern "C" fn ida_find_first_range(
    ida: *mut bindings::ida,
    min: c_uint,
    max: c_uint,
) -> c_int {
    unsafe {
        let min_chunk = min / IDA_BITMAP_BITS_UINT;
        let mut index = min_chunk as c_ulong;
        let mut offset = (min % IDA_BITMAP_BITS_UINT) as c_ulong;
        let mut max = max;

        if (min as c_int) < 0 {
            return -EINVAL;
        }
        if (max as c_int) < 0 {
            max = INT_MAX_C as c_uint;
        }

        let xa = core::ptr::addr_of_mut!((*ida).xa);
        let flags = xa_lock_irqsave(xa);
        let entry = bindings::xa_find(
            xa,
            core::ptr::addr_of_mut!(index),
            (max / IDA_BITMAP_BITS_UINT) as c_ulong,
            bindings::XA_PRESENT,
        );
        if entry.is_null() {
            xa_unlock_irqrestore(xa, flags);
            return -ENOENT;
        }

        if index > min_chunk as c_ulong {
            offset = 0;
        }
        if index.wrapping_mul(IDA_BITMAP_BITS).wrapping_add(offset) > max as c_ulong {
            xa_unlock_irqrestore(xa, flags);
            return -ENOENT;
        }

        let size;
        let bit;
        if xa_is_value(entry) {
            let tmp = xa_to_value(entry);
            size = BITS_PER_XA_VALUE;
            // Upstream passes the runtime-selected `size` variable to
            // find_next_bit(), so even this 63-bit value-entry scan is an
            // exact `_find_next_bit` extern call rather than the
            // small-constant inline expansion used by ida_alloc_range().
            bit = bindings::_find_next_bit(core::ptr::addr_of!(tmp), size, offset);
        } else {
            let bitmap = entry as *mut bindings::ida_bitmap;
            size = IDA_BITMAP_BITS;
            bit = bindings::_find_next_bit((*bitmap).bitmap.as_ptr(), size, offset);
        }

        xa_unlock_irqrestore(xa, flags);

        if bit == size || index.wrapping_mul(IDA_BITMAP_BITS).wrapping_add(bit) > max as c_ulong {
            return -ENOENT;
        }
        index.wrapping_mul(IDA_BITMAP_BITS).wrapping_add(bit) as c_int
    }
}

/// # Safety
///
/// Upstream contract: any context; the IDA lock is taken internally.
#[export]
pub(crate) unsafe extern "C" fn ida_free(ida: *mut bindings::ida, id: c_uint) {
    unsafe {
        if (id as c_int) < 0 {
            return;
        }

        let mut xas = xa_state_new(
            core::ptr::addr_of_mut!((*ida).xa),
            (id / IDA_BITMAP_BITS_UINT) as c_ulong,
        );
        let bit = id % IDA_BITMAP_BITS_UINT;
        let flags = xas_lock_irqsave(core::ptr::addr_of_mut!(xas));
        let bitmap = bindings::xas_load(core::ptr::addr_of_mut!(xas));

        if xa_is_value(bitmap) {
            let mut value = xa_to_value(bitmap);
            if bit >= BITS_PER_XA_VALUE_UINT || value & ((1 as c_ulong) << bit) == 0 {
                xas_unlock_irqrestore(core::ptr::addr_of_mut!(xas), flags);
                // CONFIG_BUG is disabled in the validated configuration, so
                // upstream WARN(1, ...) has no diagnostic extern or output.
                return;
            }
            value &= !((1 as c_ulong) << bit);
            if value == 0 {
                bindings::xas_store(core::ptr::addr_of_mut!(xas), core::ptr::null_mut());
            } else {
                bindings::xas_store(core::ptr::addr_of_mut!(xas), xa_mk_value(value));
            }
        } else {
            let bitmap_ptr = bitmap as *mut bindings::ida_bitmap;
            if bitmap_ptr.is_null()
                || !bit_test(bit as c_ulong, (*bitmap_ptr).bitmap.as_ptr())
            {
                xas_unlock_irqrestore(core::ptr::addr_of_mut!(xas), flags);
                // Same active-config WARN composition as above.
                return;
            }
            bit_clear(bit as c_ulong, (*bitmap_ptr).bitmap.as_mut_ptr());
            bindings::xas_set_mark(core::ptr::addr_of_mut!(xas), XA_FREE_MARK);
            if bindings::_find_first_bit((*bitmap_ptr).bitmap.as_ptr(), IDA_BITMAP_BITS)
                == IDA_BITMAP_BITS
            {
                bindings::kfree(bitmap);
                bindings::xas_store(core::ptr::addr_of_mut!(xas), core::ptr::null_mut());
            }
        }

        xas_unlock_irqrestore(core::ptr::addr_of_mut!(xas), flags);
    }
}

/// # Safety
///
/// Upstream contract: any context; the IDA lock is taken internally.
#[export]
pub(crate) unsafe extern "C" fn ida_destroy(ida: *mut bindings::ida) {
    unsafe {
        let mut xas = xa_state_new(core::ptr::addr_of_mut!((*ida).xa), 0);
        let flags = xas_lock_irqsave(core::ptr::addr_of_mut!(xas));
        let mut bitmap = bindings::xas_find(core::ptr::addr_of_mut!(xas), c_ulong::MAX);

        while !bitmap.is_null() {
            if !xa_is_value(bitmap) {
                bindings::kfree(bitmap);
            }
            bindings::xas_store(core::ptr::addr_of_mut!(xas), core::ptr::null_mut());
            bitmap = xas_next_entry(core::ptr::addr_of_mut!(xas), c_ulong::MAX);
        }

        xas_unlock_irqrestore(core::ptr::addr_of_mut!(xas), flags);
    }
}

// Upstream export order and license bytes.  All thirteen records are emitted
// from one assembly item because separate `global_asm!` items do not reliably
// preserve source order in LLVM integrated-assembler output.  GPL records are
// idr_alloc_u32, idr_alloc, idr_remove, and idr_find in upstream order; the
// remaining nine records are plain.  This is link metadata, not translated
// logic.  The 32-bit form is retained for the upstream portable object even
// though the validated object is x86-64.
#[cfg(target_pointer_width = "64")]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_idr_alloc_u32:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad idr_alloc_u32",
    "__export_symbol_idr_alloc:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad idr_alloc",
    "__export_symbol_idr_alloc_cyclic:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad idr_alloc_cyclic",
    "__export_symbol_idr_remove:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad idr_remove",
    "__export_symbol_idr_find:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 8", ".quad idr_find",
    "__export_symbol_idr_for_each:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad idr_for_each",
    "__export_symbol_idr_get_next_ul:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad idr_get_next_ul",
    "__export_symbol_idr_get_next:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad idr_get_next",
    "__export_symbol_idr_replace:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad idr_replace",
    "__export_symbol_ida_alloc_range:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad ida_alloc_range",
    "__export_symbol_ida_find_first_range:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad ida_find_first_range",
    "__export_symbol_ida_free:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad ida_free",
    "__export_symbol_ida_destroy:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 8", ".quad ida_destroy",
    ".previous",
);

#[cfg(not(target_pointer_width = "64"))]
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_idr_alloc_u32:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long idr_alloc_u32",
    "__export_symbol_idr_alloc:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long idr_alloc",
    "__export_symbol_idr_alloc_cyclic:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long idr_alloc_cyclic",
    "__export_symbol_idr_remove:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long idr_remove",
    "__export_symbol_idr_find:", ".asciz \"GPL\"", ".ascii \"\\0\"", ".balign 4", ".long idr_find",
    "__export_symbol_idr_for_each:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long idr_for_each",
    "__export_symbol_idr_get_next_ul:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long idr_get_next_ul",
    "__export_symbol_idr_get_next:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long idr_get_next",
    "__export_symbol_idr_replace:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long idr_replace",
    "__export_symbol_ida_alloc_range:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long ida_alloc_range",
    "__export_symbol_ida_find_first_range:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long ida_find_first_range",
    "__export_symbol_ida_free:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long ida_free",
    "__export_symbol_ida_destroy:", ".asciz \"\"", ".ascii \"\\0\"", ".balign 4", ".long ida_destroy",
    ".previous",
);
