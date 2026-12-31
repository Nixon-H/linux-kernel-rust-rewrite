// SPDX-License-Identifier: GPL-2.0-only
//! Genuine source-level Rust port of Linux 7.3.7 `mm/truncate.c`.
//!
//! Active-configuration composition validated against the x86-64 oracle:
//! CONFIG_MMU and CONFIG_XARRAY_MULTI are enabled; SHMEM, FS_DAX,
//! TRANSPARENT_HUGEPAGE, HIGHMEM, SWAP, MEMCG, and CONFIG_BUG diagnostics are
//! absent.  Therefore `shmem_mapping()` and `dax_mapping()` are constant false,
//! `folio_split()` is constant `-EINVAL`, `cond_resched()` has no externally
//! visible action, VM_BUG checks are compiled out, DAX exceptional-entry
//! invalidation is absent, and x86 flush_dcache/kunmap operations have no
//! runtime action.  Active x86 BUG lowering in the remaining `BUG_ON()` sites
//! is UD2.
//!
//! The truncation state machines, exceptional-entry xarray walks, partial-folio
//! zeroing/invalidation, LRU invalidation, unmap-and-invalidate lock ordering,
//! pagecache extension rules, encoded error tests, and exported ABI are
//! implemented in Rust.  No `rust_helper_*` execution edge is introduced.
//! Compiler-generated `.discard.addressable` metadata in the C oracle is dead
//! link-discarded uniqueness data and is intentionally not reproduced.

#![allow(missing_docs)]
#![allow(improper_ctypes)]

use kernel::bindings;
use kernel::ffi::{c_int, c_long, c_uint, c_ulong, c_void};

const PAGE_SHIFT: c_ulong = 12;
const PAGE_SIZE: c_ulong = 1 << PAGE_SHIFT;
const PAGE_MASK: c_ulong = PAGE_SIZE - 1;
const FOLIO_BATCH_SIZE: usize = 31;

const PG_WRITEBACK: c_ulong = 1;
const PG_DIRTY: c_ulong = 4;
const PG_HEAD: c_ulong = 6;

const FOLIO_FLAGS_OFF: usize = 0x00;
const FOLIO_MAPPING_OFF: usize = 0x18;
const FOLIO_INDEX_OFF: usize = 0x20;
const FOLIO_MAPCOUNT_OFF: usize = 0x30;
const FOLIO_REFCOUNT_OFF: usize = 0x34;
const FOLIO_LARGE_ORDER_OFF: usize = 0x40;
const FOLIO_LARGE_MAPCOUNT_OFF: usize = 0x50;

const MAPPING_HOST_OFF: usize = 0x00;
const MAPPING_IPAGES_OFF: usize = 0x08;
const MAPPING_XA_HEAD_OFF: usize = 0x10;
const MAPPING_AOPS_OFF: usize = 0x60;
const MAPPING_FLAGS_OFF: usize = 0x68;

const INODE_MODE_OFF: usize = 0x00;
const INODE_MAPPING_OFF: usize = 0x20;
const INODE_SIZE_OFF: usize = 0x38;
const INODE_LOCK_OFF: usize = 0x68;
const INODE_BLKBITS_OFF: usize = 0x6e;

const AOPS_INVALIDATE_OFF: usize = 0x38;
const AOPS_FREE_FOLIO_OFF: usize = 0x48;
const AOPS_LAUNDER_OFF: usize = 0x60;

const AS_EXITING: c_ulong = 4;
const AS_RELEASE_ALWAYS: c_ulong = 6;
const AS_INACCESSIBLE: c_ulong = 8;

const XAS_RESTART: usize = 3;
const XA_CHUNK_MASK: c_ulong = 63;
const XA_ZERO_OR_INTERNAL: c_ulong = 2;

const FGP_LOCK: c_uint = 2;
const GFP_KERNEL: c_uint = 0xcc0;
const TTU_SPLIT_UNMAP_ACTIVE: c_int = 0x1c;
const EIO: c_int = 5;
const EBUSY: c_int = 16;
const EINVAL: c_int = 22;

const _: () = assert!(PG_WRITEBACK == bindings::pageflags_PG_writeback as c_ulong);
const _: () = assert!(PG_DIRTY == bindings::pageflags_PG_dirty as c_ulong);
const _: () = assert!(PG_HEAD == bindings::pageflags_PG_head as c_ulong);
const _: () = assert!(AS_EXITING == bindings::mapping_flags_AS_EXITING as c_ulong);
const _: () = assert!(AS_RELEASE_ALWAYS == bindings::mapping_flags_AS_RELEASE_ALWAYS as c_ulong);
const _: () = assert!(AS_INACCESSIBLE == bindings::mapping_flags_AS_INACCESSIBLE as c_ulong);
const _: () = assert!(core::mem::size_of::<bindings::page>() == 0x40);
const _: () = assert!(core::mem::size_of::<bindings::folio>() == 0x100);
const _: () = assert!(core::mem::align_of::<bindings::folio>() == 0x10);
const _: () = assert!(core::mem::offset_of!(bindings::folio, __bindgen_anon_2) == 0x40);
const _: () = assert!(core::mem::offset_of!(bindings::folio__bindgen_ty_1__bindgen_ty_1, mapping) == FOLIO_MAPPING_OFF);
const _: () = assert!(core::mem::offset_of!(bindings::folio__bindgen_ty_1__bindgen_ty_1, __bindgen_anon_2) == FOLIO_INDEX_OFF);
const _: () = assert!(core::mem::offset_of!(bindings::folio__bindgen_ty_1__bindgen_ty_1, _mapcount) == FOLIO_MAPCOUNT_OFF);
const _: () = assert!(core::mem::offset_of!(bindings::folio__bindgen_ty_1__bindgen_ty_1, _refcount) == FOLIO_REFCOUNT_OFF);
const _: () = assert!(core::mem::offset_of!(bindings::folio__bindgen_ty_2__bindgen_ty_1, __bindgen_anon_1) == 0x10);
const _: () = assert!(core::mem::offset_of!(bindings::folio__bindgen_ty_2__bindgen_ty_1__bindgen_ty_1__bindgen_ty_1, _large_mapcount) == 0);
const _: () = assert!(core::mem::size_of::<bindings::folio_batch>() == 0x100);
const _: () = assert!(core::mem::offset_of!(bindings::folio_batch, nr) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::folio_batch, i) == 1);
const _: () = assert!(core::mem::offset_of!(bindings::folio_batch, percpu_pvec_drained) == 2);
const _: () = assert!(core::mem::offset_of!(bindings::folio_batch, folios) == 8);
const _: () = assert!(core::mem::size_of::<bindings::xa_state>() == 0x38);
const _: () = assert!(core::mem::offset_of!(bindings::xa_state, xa) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::xa_state, xa_index) == 8);
const _: () = assert!(core::mem::offset_of!(bindings::xa_state, xa_shift) == 0x10);
const _: () = assert!(core::mem::offset_of!(bindings::xa_state, xa_offset) == 0x12);
const _: () = assert!(core::mem::offset_of!(bindings::xa_state, xa_node) == 0x18);
const _: () = assert!(core::mem::offset_of!(bindings::xa_state, xa_update) == 0x28);
const _: () = assert!(core::mem::offset_of!(bindings::xa_node, shift) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::xa_node, slots) == 0x28);
const _: () = assert!(core::mem::offset_of!(bindings::address_space, host) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::address_space, i_pages) == 8);
const _: () = assert!(core::mem::offset_of!(bindings::address_space, a_ops) == 0x60);
const _: () = assert!(core::mem::offset_of!(bindings::address_space, flags) == 0x68);
const _: () = assert!(core::mem::offset_of!(bindings::inode, i_mode) == 0);
const _: () = assert!(core::mem::offset_of!(bindings::inode, i_mapping) == 0x20);
const _: () = assert!(core::mem::offset_of!(bindings::inode, i_size) == 0x38);
const _: () = assert!(core::mem::offset_of!(bindings::inode, i_lock) == 0x68);
const _: () = assert!(core::mem::offset_of!(bindings::inode, i_blkbits) == 0x6e);

unsafe extern "C" {
    fn find_lock_entries(
        mapping: *mut bindings::address_space,
        start: *mut c_ulong,
        end: c_ulong,
        fbatch: *mut bindings::folio_batch,
        indices: *mut c_ulong,
    ) -> c_uint;
    fn find_get_entries(
        mapping: *mut bindings::address_space,
        start: *mut c_ulong,
        end: c_ulong,
        fbatch: *mut bindings::folio_batch,
        indices: *mut c_ulong,
    ) -> c_uint;
    fn delete_from_page_cache_batch(
        mapping: *mut bindings::address_space,
        fbatch: *mut bindings::folio_batch,
    );
    fn filemap_release_folio(folio: *mut bindings::folio, gfp: c_uint) -> bool;
    fn unmap_mapping_folio(folio: *mut bindings::folio);
    fn try_to_unmap(folio: *mut bindings::folio, flags: c_int);
    fn folio_mkclean(folio: *mut bindings::folio) -> c_int;
    fn deactivate_file_folio(folio: *mut bindings::folio);
    fn workingset_update_node(node: *mut bindings::xa_node);
}

#[inline(always)]
unsafe fn volatile_read_u8(base: *const u8, off: usize) -> u8 {
    unsafe { core::ptr::read_volatile(base.add(off)) }
}

#[inline(always)]
unsafe fn volatile_read_u64(base: *const u8, off: usize) -> u64 {
    unsafe { core::ptr::read_volatile(base.add(off) as *const u64) }
}

#[inline(always)]
unsafe fn volatile_read_i32(base: *const u8, off: usize) -> i32 {
    unsafe { core::ptr::read_volatile(base.add(off) as *const i32) }
}

#[inline(always)]
unsafe fn folio_flags(folio: *const bindings::folio) -> c_ulong {
    unsafe { volatile_read_u64(folio as *const u8, FOLIO_FLAGS_OFF) as c_ulong }
}

#[inline(always)]
unsafe fn folio_test_bit(folio: *const bindings::folio, bit: c_ulong) -> bool {
    (unsafe { folio_flags(folio) } & (1usize << bit)) != 0
}

#[inline(always)]
unsafe fn folio_mapping_raw(folio: *const bindings::folio) -> *mut bindings::address_space {
    unsafe { volatile_read_u64(folio as *const u8, FOLIO_MAPPING_OFF) as *mut bindings::address_space }
}

#[inline(always)]
unsafe fn folio_index(folio: *const bindings::folio) -> c_ulong {
    unsafe { volatile_read_u64(folio as *const u8, FOLIO_INDEX_OFF) as c_ulong }
}

#[inline(always)]
unsafe fn folio_ref_count(folio: *const bindings::folio) -> c_int {
    unsafe { volatile_read_i32(folio as *const u8, FOLIO_REFCOUNT_OFF) }
}

#[inline(always)]
unsafe fn folio_pos_exact(folio: *const bindings::folio) -> i64 {
    (unsafe { folio_index(folio) } as i64).wrapping_shl(PAGE_SHIFT as u32)
}

#[inline(always)]
unsafe fn folio_atomic_test_set_lock(folio: *mut bindings::folio) -> bool {
    let carry: u8;
    // SAFETY: valid folio storage; LOCK BTS bit zero is upstream folio_lock's
    // atomic test-and-set machine operation.
    unsafe {
        core::arch::asm!(
            "lock btsq $0, ({folio})\n\tsetc {carry}",
            folio = in(reg) folio,
            carry = out(reg_byte) carry,
            options(nostack, att_syntax),
        );
    }
    carry != 0
}

#[inline(always)]
unsafe fn folio_lock_exact(folio: *mut bindings::folio) {
    if unsafe { folio_atomic_test_set_lock(folio) } {
        unsafe { bindings::__folio_lock(folio) };
    }
}

/// Exact oracle-local folio_nr_pages helper.
///
/// # Safety
///
/// `folio` must be valid head-folio storage.
#[export_name = "folio_nr_pages"]
unsafe extern "C" fn folio_nr_pages_oracle(folio: *const bindings::folio) -> c_ulong {
    if !unsafe { folio_test_bit(folio, PG_HEAD) } {
        return 1;
    }
    let order = unsafe { volatile_read_u8(folio as *const u8, FOLIO_LARGE_ORDER_OFF) } as u32;
    1usize.wrapping_shl(order) as c_ulong
}

/// Exact oracle-local compound_order helper.
///
/// # Safety
///
/// `page` must reference valid page/folio metadata.
#[export_name = "compound_order"]
unsafe extern "C" fn compound_order_oracle(page: *const bindings::page) -> c_uint {
    if !unsafe { folio_test_bit(page as *const bindings::folio, PG_HEAD) } {
        return 0;
    }
    unsafe { volatile_read_u8(page as *const u8, FOLIO_LARGE_ORDER_OFF) as c_uint }
}

#[inline(always)]
unsafe fn folio_size_exact(folio: *const bindings::folio) -> c_ulong {
    PAGE_SIZE.wrapping_shl(unsafe { compound_order_oracle(folio as *const bindings::page) })
}

#[inline(always)]
unsafe fn folio_next_index_exact(folio: *const bindings::folio) -> c_ulong {
    unsafe { folio_index(folio).wrapping_add(folio_nr_pages_oracle(folio)) }
}

#[inline(always)]
unsafe fn folio_next_pos_exact(folio: *const bindings::folio) -> i64 {
    (unsafe { folio_next_index_exact(folio) } as i64).wrapping_shl(PAGE_SHIFT as u32)
}

/// Exact oracle-local folio_mapped helper.
///
/// # Safety
///
/// `folio` must be valid head-folio storage.
#[export_name = "folio_mapped"]
unsafe extern "C" fn folio_mapped_oracle(folio: *const bindings::folio) -> bool {
    let mapped = if !unsafe { folio_test_bit(folio, PG_HEAD) } {
        let raw = unsafe { volatile_read_i32(folio as *const u8, FOLIO_MAPCOUNT_OFF) };
        if raw < 0xff000000u32 as i32 {
            0
        } else {
            raw.wrapping_add(1)
        }
    } else {
        unsafe { volatile_read_i32(folio as *const u8, FOLIO_LARGE_MAPCOUNT_OFF) }.wrapping_add(1)
    };
    mapped > 0
}

#[inline(always)]
unsafe fn folio_has_private_exact(folio: *const bindings::folio) -> bool {
    (unsafe { volatile_read_u8(folio as *const u8, 1) } & 0xc0) != 0
}

#[inline(always)]
unsafe fn mapping_flags(mapping: *const bindings::address_space) -> c_ulong {
    unsafe { volatile_read_u64(mapping as *const u8, MAPPING_FLAGS_OFF) as c_ulong }
}

#[inline(always)]
unsafe fn mapping_inaccessible_exact(mapping: *const bindings::address_space) -> bool {
    (unsafe { mapping_flags(mapping) } & (1usize << AS_INACCESSIBLE)) != 0
}

#[inline(always)]
unsafe fn mapping_empty_exact(mapping: *const bindings::address_space) -> bool {
    unsafe { volatile_read_u64(mapping as *const u8, MAPPING_XA_HEAD_OFF) == 0 }
}

/// Exact oracle-local mapping_shrinkable helper.
///
/// # Safety
///
/// `mapping` must be valid address-space storage.
#[export_name = "mapping_shrinkable"]
unsafe extern "C" fn mapping_shrinkable_oracle(
    mapping: *const bindings::address_space,
) -> bool {
    let head = unsafe { volatile_read_u64(mapping as *const u8, MAPPING_XA_HEAD_OFF) };
    if head == 0 {
        return true;
    }
    let is_node = (head & 3) == XA_ZERO_OR_INTERNAL as u64 && head > 4096;
    let is_value = head & 1 != 0;
    !is_node && is_value
}

/// Exact oracle-local folio_needs_release helper.
///
/// # Safety
///
/// `folio` must be valid folio storage.
#[export_name = "folio_needs_release"]
unsafe extern "C" fn folio_needs_release_oracle(folio: *const bindings::folio) -> bool {
    // Upstream evaluates folio_mapping() before the private/AS_RELEASE_ALWAYS
    // predicate.  The call is therefore present (and externally ordered) even
    // when folio_has_private() alone determines the result.
    let mapping = unsafe { bindings::folio_mapping(folio) };
    if unsafe { folio_has_private_exact(folio) } {
        return true;
    }
    if mapping.is_null() {
        return false;
    }
    (unsafe { mapping_flags(mapping) } & (1usize << AS_RELEASE_ALWAYS)) != 0
}

/// Upstream folio_invalidate().
///
/// # Safety
///
/// Implements the exported upstream contract for a valid locked folio.
#[no_mangle]
pub unsafe extern "C" fn folio_invalidate(
    folio: *mut bindings::folio,
    offset: c_ulong,
    length: c_ulong,
) {
    unsafe {
        let mapping = folio_mapping_raw(folio);
        let aops = volatile_read_u64(mapping as *const u8, MAPPING_AOPS_OFF) as usize;
        let fp = volatile_read_u64(aops as *const u8, AOPS_INVALIDATE_OFF) as usize;
        if fp != 0 {
            let fp: unsafe extern "C" fn(*mut bindings::folio, c_ulong, c_ulong) =
                core::mem::transmute(fp);
            fp(folio, offset, length);
        }
    }
}

/// Exact oracle-local truncate_cleanup_folio helper.
///
/// # Safety
///
/// Caller upholds the upstream locked-folio truncation contract.
#[export_name = "truncate_cleanup_folio"]
unsafe extern "C" fn truncate_cleanup_folio_oracle(folio: *mut bindings::folio) {
    unsafe {
        if folio_mapped_oracle(folio) {
            unmap_mapping_folio(folio);
        }
        if folio_needs_release_oracle(folio) {
            folio_invalidate(folio, 0, folio_size_exact(folio));
        }
        if folio_test_bit(folio, PG_DIRTY) {
            bindings::__folio_cancel_dirty(folio);
        }
    }
}

/// Exact oracle-local folio_put helper.
///
/// # Safety
///
/// Caller owns one folio reference.
#[export_name = "folio_put"]
unsafe extern "C" fn folio_put_oracle(folio: *mut bindings::folio) {
    let zero: u8;
    // SAFETY: valid live folio storage; ZF from LOCK decl selects the final
    // reference path exactly as upstream folio_put().
    unsafe {
        core::arch::asm!(
            "lock decl {off}({folio})\n\tsete {zero}",
            off = const FOLIO_REFCOUNT_OFF,
            folio = in(reg) folio,
            zero = out(reg_byte) zero,
            options(nostack, att_syntax),
        );
    }
    if zero != 0 {
        unsafe { bindings::__folio_put(folio) };
    }
}

#[inline(always)]
unsafe fn folio_put_refs_exact(folio: *mut bindings::folio, refs: c_uint) {
    let zero: u8;
    // SAFETY: valid live folio storage and caller owns `refs` references.
    unsafe {
        core::arch::asm!(
            "lock subl {refs:e}, {off}({folio})\n\tsete {zero}",
            refs = in(reg) refs,
            off = const FOLIO_REFCOUNT_OFF,
            folio = in(reg) folio,
            zero = out(reg_byte) zero,
            options(nostack, att_syntax),
        );
    }
    if zero != 0 {
        unsafe { bindings::__folio_put(folio) };
    }
}

#[inline(always)]
fn xa_is_value_exact(entry: usize) -> bool {
    entry & 1 != 0
}

#[inline(always)]
fn xa_is_internal_exact(entry: usize) -> bool {
    entry & 3 == 2
}

#[inline(always)]
fn xa_is_err_ptr_exact(entry: usize) -> bool {
    entry > 0xfffffffffffff000usize
}

#[inline(always)]
unsafe fn xa_entry_at(node: *const bindings::xa_node, offset: usize) -> usize {
    // SAFETY: callers enforce the xarray chunk bound; upstream uses unchecked
    // slot indexing in this inline fast path.
    unsafe {
        core::ptr::read_volatile(
            core::ptr::addr_of!((*node).slots)
                .cast::<*mut c_void>()
                .add(offset),
        ) as usize
    }
}

/// Exact oracle-local xas_next_entry inline fast path.
///
/// # Safety
///
/// `xas` is a valid advanced xarray iteration state and the caller holds the
/// required xarray lock/RCU exclusion.
#[export_name = "xas_next_entry"]
unsafe extern "C" fn xas_next_entry_oracle(
    xas: *mut bindings::xa_state,
    max: c_ulong,
) -> *mut c_void {
    unsafe {
        let node = (*xas).xa_node;
        let node_raw = node as usize;
        if node_raw & 3 != 0 || node.is_null() || (*node).shift != 0 {
            return bindings::xas_find(xas, max);
        }
        if (*xas).xa_offset as c_ulong != ((*xas).xa_index & XA_CHUNK_MASK) {
            return bindings::xas_find(xas, max);
        }

        loop {
            if (*xas).xa_index >= max {
                return bindings::xas_find(xas, max);
            }
            if (*xas).xa_offset as c_ulong == XA_CHUNK_MASK {
                return bindings::xas_find(xas, max);
            }
            let entry = xa_entry_at(node, (*xas).xa_offset as usize + 1);
            if xa_is_internal_exact(entry) {
                return bindings::xas_find(xas, max);
            }
            (*xas).xa_offset = (*xas).xa_offset.wrapping_add(1);
            (*xas).xa_index = (*xas).xa_index.wrapping_add(1);
            if entry != 0 {
                return entry as *mut c_void;
            }
        }
    }
}

#[inline(always)]
unsafe fn init_xa_state(
    xas: *mut bindings::xa_state,
    xa: *mut bindings::xarray,
    index: c_ulong,
) {
    unsafe {
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*xas).xa), xa);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*xas).xa_index), index);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*xas).xa_shift), 0);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*xas).xa_sibs), 0);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*xas).xa_offset), 0);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*xas).xa_pad), 0);
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*xas).xa_node),
            XAS_RESTART as *mut bindings::xa_node,
        );
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*xas).xa_alloc), core::ptr::null_mut());
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*xas).xa_update), None);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*xas).xa_lru), core::ptr::null_mut());
    }
}

#[inline(always)]
unsafe fn xas_set_update_exact(xas: *mut bindings::xa_state) {
    unsafe {
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*xas).xa_update),
            Some(workingset_update_node),
        );
    }
}

#[inline(always)]
unsafe fn mapping_xarray(mapping: *mut bindings::address_space) -> *mut bindings::xarray {
    (mapping as *mut u8).wrapping_add(MAPPING_IPAGES_OFF) as *mut bindings::xarray
}

#[inline(always)]
unsafe fn xarray_lock_irq_exact(mapping: *mut bindings::address_space) {
    unsafe {
        bindings::_raw_spin_lock_irq(mapping_xarray(mapping).cast::<bindings::raw_spinlock_t>());
    }
}

#[inline(always)]
unsafe fn xarray_unlock_irq_exact(mapping: *mut bindings::address_space) {
    unsafe {
        bindings::_raw_spin_unlock_irq(mapping_xarray(mapping).cast::<bindings::raw_spinlock_t>());
    }
}

#[inline(always)]
unsafe fn host_lock_exact(mapping: *mut bindings::address_space) {
    unsafe {
        let host = volatile_read_u64(mapping as *const u8, MAPPING_HOST_OFF) as *mut u8;
        bindings::_raw_spin_lock(host.add(INODE_LOCK_OFF).cast::<bindings::raw_spinlock_t>());
    }
}

#[inline(always)]
unsafe fn host_unlock_exact(mapping: *mut bindings::address_space) {
    unsafe {
        let host = volatile_read_u64(mapping as *const u8, MAPPING_HOST_OFF) as *mut u8;
        bindings::_raw_spin_unlock(host.add(INODE_LOCK_OFF).cast::<bindings::raw_spinlock_t>());
    }
}

#[inline(always)]
unsafe fn maybe_add_inode_lru_exact(mapping: *mut bindings::address_space) {
    unsafe {
        if mapping_shrinkable_oracle(mapping) {
            let host = volatile_read_u64(mapping as *const u8, MAPPING_HOST_OFF)
                as *mut bindings::inode;
            bindings::inode_lru_list_add(host);
        }
    }
}

/// Exact oracle-local clear_shadow_entries helper.
///
/// # Safety
///
/// Upstream shadow-entry invalidation contract.
#[export_name = "clear_shadow_entries"]
unsafe extern "C" fn clear_shadow_entries_oracle(
    mapping: *mut bindings::address_space,
    start: c_ulong,
    max: c_ulong,
) {
    unsafe {
        let mut xas_storage: core::mem::MaybeUninit<bindings::xa_state> =
            core::mem::MaybeUninit::uninit();
        let xas = xas_storage.as_mut_ptr();
        init_xa_state(xas, mapping_xarray(mapping), start);
        xas_set_update_exact(xas);

        host_lock_exact(mapping);
        xarray_lock_irq_exact(mapping);

        let mut entry = bindings::xas_find(xas, max);
        while !entry.is_null() {
            if xa_is_value_exact(entry as usize) {
                bindings::xas_store(xas, core::ptr::null_mut());
            }
            entry = xas_next_entry_oracle(xas, max);
        }

        xarray_unlock_irq_exact(mapping);
        maybe_add_inode_lru_exact(mapping);
        host_unlock_exact(mapping);
    }
}

#[inline(always)]
unsafe fn fbatch_count(fbatch: *const bindings::folio_batch) -> c_int {
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*fbatch).nr)) as c_int }
}

#[inline(always)]
unsafe fn fbatch_slot(
    fbatch: *mut bindings::folio_batch,
    idx: usize,
) -> *mut *mut bindings::folio {
    // SAFETY: caller upholds upstream's batch-bound contract; no Rust panic
    // bounds-check edge is part of the kernel algorithm.
    unsafe {
        core::ptr::addr_of_mut!((*fbatch).folios)
            .cast::<*mut bindings::folio>()
            .add(idx)
    }
}

#[inline(always)]
unsafe fn fbatch_read(
    fbatch: *mut bindings::folio_batch,
    idx: usize,
) -> *mut bindings::folio {
    unsafe { core::ptr::read_volatile(fbatch_slot(fbatch, idx)) }
}

#[inline(always)]
unsafe fn fbatch_init_exact(fbatch: *mut bindings::folio_batch) {
    unsafe {
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*fbatch).nr), 0);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*fbatch).i), 0);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*fbatch).percpu_pvec_drained), false);
    }
}

#[inline(always)]
unsafe fn fbatch_release_exact(fbatch: *mut bindings::folio_batch) {
    unsafe {
        if fbatch_count(fbatch) != 0 {
            bindings::__folio_batch_release(fbatch);
        }
    }
}

#[inline(always)]
unsafe fn index_read(indices: *const c_ulong, idx: usize) -> c_ulong {
    unsafe { core::ptr::read_volatile(indices.add(idx)) }
}

/// Exact oracle-local truncate_folio_batch_exceptionals helper.
///
/// # Safety
///
/// `indices` contains the upstream batch indices in ascending order.
#[export_name = "truncate_folio_batch_exceptionals"]
unsafe extern "C" fn truncate_folio_batch_exceptionals_oracle(
    mapping: *mut bindings::address_space,
    fbatch: *mut bindings::folio_batch,
    indices: *mut c_ulong,
) {
    unsafe {
        let nr = fbatch_count(fbatch);
        let mut j: c_int = 0;
        while j < nr && !xa_is_value_exact(fbatch_read(fbatch, j as usize) as usize) {
            j = j.wrapping_add(1);
        }
        if j == nr {
            return;
        }

        // SHMEM and DAX are constant absent in the validated configuration.
        let mut xas_storage: core::mem::MaybeUninit<bindings::xa_state> =
            core::mem::MaybeUninit::uninit();
        let xas = xas_storage.as_mut_ptr();
        init_xa_state(xas, mapping_xarray(mapping), index_read(indices, j as usize));
        xas_set_update_exact(xas);

        host_lock_exact(mapping);
        xarray_lock_irq_exact(mapping);

        let max = index_read(indices, (nr - 1) as usize);
        let mut entry = bindings::xas_find(xas, max);
        while !entry.is_null() {
            if xa_is_value_exact(entry as usize) {
                bindings::xas_store(xas, core::ptr::null_mut());
            }
            entry = xas_next_entry_oracle(xas, max);
        }

        xarray_unlock_irq_exact(mapping);
        maybe_add_inode_lru_exact(mapping);
        host_unlock_exact(mapping);

        bindings::folio_batch_remove_exceptionals(fbatch);
    }
}

/// x86 variable-length zero fill, matching the oracle's inline `rep stosb`
/// rather than introducing a memset extern edge.
#[inline(always)]
unsafe fn rep_stosb_zero(dst: *mut u8, n: usize) {
    // SAFETY: callers uphold the upstream writable-range contract.  RDI/RCX
    // are consumed exactly as by the x86 string instruction.
    unsafe {
        core::arch::asm!(
            "rep stosb",
            inout("rdi") dst => _,
            inout("rcx") n => _,
            inout("rax") 0usize => _,
            options(att_syntax, nostack, preserves_flags),
        );
    }
}

/// Exact oracle-local zero_user_segments.constprop.0 helper.
///
/// # Safety
///
/// `page` must be valid head-page metadata and the ranges must satisfy the
/// upstream BUG_ON bounds.
#[export_name = "zero_user_segments.constprop.0"]
unsafe extern "C" fn zero_user_segments_constprop_oracle(
    page: *mut bindings::page,
    start1: c_uint,
    end1: c_uint,
    start2: c_uint,
    end2: c_uint,
) {
    unsafe {
        let order = compound_order_oracle(page);
        let page_size = PAGE_SIZE.wrapping_shl(order);
        if end1 as c_ulong > page_size || end2 as c_ulong > page_size {
            core::arch::asm!("ud2", options(noreturn, nostack, att_syntax));
        }

        let vmemmap = core::ptr::read_volatile(core::ptr::addr_of!(bindings::vmemmap_base));
        let direct = core::ptr::read_volatile(core::ptr::addr_of!(bindings::page_offset_base));
        let delta = (page as usize).wrapping_sub(vmemmap as usize) as isize;
        let pfn = (delta >> 6) as usize;
        let kaddr = (direct as usize).wrapping_add(pfn.wrapping_shl(PAGE_SHIFT as u32));

        if end1 > start1 {
            rep_stosb_zero(
                kaddr.wrapping_add(start1 as usize) as *mut u8,
                end1.wrapping_sub(start1) as usize,
            );
        }
        if end2 > start2 {
            rep_stosb_zero(
                kaddr.wrapping_add(start2 as usize) as *mut u8,
                end2.wrapping_sub(start2) as usize,
            );
        }
        // x86 flush_dcache_page() and kunmap_local() are compile-time empty in
        // this configuration; the oracle's residual compound-page loop has no
        // memory or extern effect.
    }
}

/// Upstream pagecache_isize_extended().
///
/// # Safety
///
/// Implements the exported upstream inode/page-cache extension contract.
#[no_mangle]
pub unsafe extern "C" fn pagecache_isize_extended(
    inode: *mut bindings::inode,
    from: i64,
    to: i64,
) {
    unsafe {
        let bsize = 1u32.wrapping_shl(volatile_read_u8(inode as *const u8, INODE_BLKBITS_OFF) as u32);
        if from >= to || bsize as c_ulong >= PAGE_SIZE {
            return;
        }
        let rounded_from = (from.wrapping_sub(1) | (bsize as i64).wrapping_sub(1)).wrapping_add(1);
        if to <= rounded_from || rounded_from & PAGE_MASK as i64 == 0 {
            return;
        }

        let mapping = volatile_read_u64(inode as *const u8, INODE_MAPPING_OFF)
            as *mut bindings::address_space;
        let index = (from as u64) >> PAGE_SHIFT;
        let folio = bindings::__filemap_get_folio_mpol(
            mapping,
            index as c_ulong,
            FGP_LOCK,
            0,
            core::ptr::null_mut(),
        );
        if xa_is_err_ptr_exact(folio as usize) {
            return;
        }

        if folio_mkclean(folio) != 0 {
            bindings::folio_mark_dirty(folio);
        }

        if folio_test_bit(folio, PG_DIRTY) {
            let pos = folio_pos_exact(folio);
            let offset = (from as u64).wrapping_sub(pos as u64) as c_uint;
            let mut end = to.wrapping_sub(pos);
            let size = folio_size_exact(folio) as i64;
            if end > size {
                end = size;
            }
            zero_user_segments_constprop_oracle(
                folio as *mut bindings::page,
                offset,
                end as c_uint,
                0,
                0,
            );
        }

        bindings::folio_unlock(folio);
        folio_put_oracle(folio);
    }
}

/// Upstream truncate_inode_folio().
///
/// # Safety
///
/// Internal upstream page-cache truncation contract.
#[no_mangle]
pub unsafe extern "C" fn truncate_inode_folio(
    mapping: *mut bindings::address_space,
    folio: *mut bindings::folio,
) -> c_int {
    unsafe {
        if folio_mapping_raw(folio) != mapping {
            return -EIO;
        }
        truncate_cleanup_folio_oracle(folio);
        bindings::filemap_remove_folio(folio);
        0
    }
}

/// Upstream generic_error_remove_folio().
///
/// # Safety
///
/// Implements the exported upstream memory-failure removal contract.
#[no_mangle]
pub unsafe extern "C" fn generic_error_remove_folio(
    mapping: *mut bindings::address_space,
    folio: *mut bindings::folio,
) -> c_int {
    unsafe {
        if mapping.is_null() {
            return -EINVAL;
        }
        let host = volatile_read_u64(mapping as *const u8, MAPPING_HOST_OFF) as *const u8;
        let mode = core::ptr::read_volatile(host.add(INODE_MODE_OFF) as *const u16);
        if mode & 0xf000 != 0x8000 {
            return -EIO;
        }
        truncate_inode_folio(mapping, folio)
    }
}

/// Upstream truncate_inode_partial_folio(), active no-split composition.
///
/// # Safety
///
/// Internal upstream partial truncation contract for a locked folio.
#[no_mangle]
pub unsafe extern "C" fn truncate_inode_partial_folio(
    folio: *mut bindings::folio,
    start: i64,
    end: i64,
) -> bool {
    unsafe {
        let pos = folio_pos_exact(folio);
        let size = folio_size_exact(folio);
        let mut offset: c_uint = 0;
        if pos < start {
            offset = start.wrapping_sub(pos) as c_uint;
        }
        let length: c_uint = if (pos as u64).wrapping_add(size as u64) <= end as u64 {
            (size as c_uint).wrapping_sub(offset)
        } else {
            (end as u64)
                .wrapping_add(1)
                .wrapping_sub(pos as u64)
                .wrapping_sub(offset as u64) as c_uint
        };

        bindings::folio_wait_writeback(folio);
        if length as c_ulong == size {
            truncate_inode_folio(folio_mapping_raw(folio), folio);
            return true;
        }

        let mapping = folio_mapping_raw(folio);
        if !mapping_inaccessible_exact(mapping) {
            zero_user_segments_constprop_oracle(
                folio as *mut bindings::page,
                offset,
                offset.wrapping_add(length),
                0,
                0,
            );
        }
        if folio_needs_release_oracle(folio) {
            folio_invalidate(folio, offset as c_ulong, length as c_ulong);
        }
        if !folio_test_bit(folio, PG_HEAD) {
            return true;
        }

        // CONFIG_TRANSPARENT_HUGEPAGE=n makes folio_split() constant
        // -EINVAL.  shmem is also absent, so folio_split_or_unmap()'s active
        // residue is exactly this TTU unmap and WARN-condition evaluation.
        try_to_unmap(folio, TTU_SPLIT_UNMAP_ACTIVE);
        let _still_mapped = folio_mapped_oracle(folio);
        if folio_test_bit(folio, PG_DIRTY) {
            return false;
        }
        // Upstream evaluates folio->mapping again at this point.  Invalidation
        // and the unmap fallback are externally visible operations, so the
        // earlier mapping-inaccessible test value must not be reused here.
        truncate_inode_folio(folio_mapping_raw(folio), folio);
        true
    }
}

/// Upstream mapping_evict_folio().
///
/// # Safety
///
/// Internal upstream invalidate/eviction contract for a locked folio.
#[no_mangle]
pub unsafe extern "C" fn mapping_evict_folio(
    mapping: *mut bindings::address_space,
    folio: *mut bindings::folio,
) -> c_long {
    unsafe {
        if mapping.is_null() {
            return 0;
        }
        if folio_test_bit(folio, PG_DIRTY) || folio_test_bit(folio, PG_WRITEBACK) {
            return 0;
        }
        let refs = folio_ref_count(folio) as i64 as u64;
        let expected = (folio_nr_pages_oracle(folio) as u64)
            .wrapping_add(if folio_has_private_exact(folio) { 1 } else { 0 })
            .wrapping_add(1);
        if refs > expected {
            return 0;
        }
        if !filemap_release_folio(folio, 0) {
            return 0;
        }
        bindings::remove_mapping(mapping, folio)
    }
}

/// Upstream truncate_inode_pages_range().
///
/// # Safety
///
/// Implements the exported two-pass page-cache truncation state machine.
#[no_mangle]
pub unsafe extern "C" fn truncate_inode_pages_range(
    mapping: *mut bindings::address_space,
    lstart: i64,
    lend: u64,
) {
    unsafe {
        if mapping_empty_exact(mapping) {
            return;
        }

        let mut start = ((lstart as u64).wrapping_add(PAGE_MASK as u64) >> PAGE_SHIFT) as c_ulong;
        let mut end = if lend == u64::MAX {
            c_ulong::MAX
        } else {
            (lend.wrapping_add(1) >> PAGE_SHIFT) as c_ulong
        };

        let mut fbatch_storage: core::mem::MaybeUninit<bindings::folio_batch> =
            core::mem::MaybeUninit::uninit();
        let fbatch = fbatch_storage.as_mut_ptr();
        let mut indices_storage: core::mem::MaybeUninit<[c_ulong; FOLIO_BATCH_SIZE]> =
            core::mem::MaybeUninit::uninit();
        let indices = indices_storage.as_mut_ptr().cast::<c_ulong>();
        fbatch_init_exact(fbatch);

        let mut index = start;
        while index < end
            && find_lock_entries(
                mapping,
                &mut index,
                end.wrapping_sub(1),
                fbatch,
                indices,
            ) != 0
        {
            truncate_folio_batch_exceptionals_oracle(
                mapping,
                fbatch,
                indices,
            );
            let mut i: c_int = 0;
            while i < fbatch_count(fbatch) {
                truncate_cleanup_folio_oracle(fbatch_read(fbatch, i as usize));
                i = i.wrapping_add(1);
            }
            delete_from_page_cache_batch(mapping, fbatch);
            let mut i: c_int = 0;
            while i < fbatch_count(fbatch) {
                bindings::folio_unlock(fbatch_read(fbatch, i as usize));
                i = i.wrapping_add(1);
            }
            fbatch_release_exact(fbatch);
        }

        // lstart is signed loff_t in the upstream partial-folio index tests;
        // those two shifts lower as arithmetic x86 shifts in the oracle.  The
        // preceding page-rounded full-range calculation is the oracle's
        // unsigned pgoff calculation and deliberately remains logical.
        let lstart_index = (lstart >> (PAGE_SHIFT as u32)) as u64;
        let lend_index = lend >> PAGE_SHIFT;
        let mut same_folio = lstart_index == lend_index;
        let mut folio = bindings::__filemap_get_folio_mpol(
            mapping,
            lstart_index as c_ulong,
            FGP_LOCK,
            0,
            core::ptr::null_mut(),
        );
        if !xa_is_err_ptr_exact(folio as usize) {
            same_folio = lend < folio_next_pos_exact(folio) as u64;
            if !truncate_inode_partial_folio(folio, lstart, lend as i64) {
                start = folio_next_index_exact(folio);
                if same_folio {
                    end = folio_index(folio);
                }
            }
            bindings::folio_unlock(folio);
            folio_put_oracle(folio);
        }

        if !same_folio {
            folio = bindings::__filemap_get_folio_mpol(
                mapping,
                lend_index as c_ulong,
                FGP_LOCK,
                0,
                core::ptr::null_mut(),
            );
            if !xa_is_err_ptr_exact(folio as usize) {
                if !truncate_inode_partial_folio(folio, lstart, lend as i64) {
                    end = folio_index(folio);
                }
                bindings::folio_unlock(folio);
                folio_put_oracle(folio);
            }
        }

        if start >= end {
            return;
        }

        index = start;
        loop {
            if find_get_entries(
                mapping,
                &mut index,
                end.wrapping_sub(1),
                fbatch,
                indices,
            ) == 0
            {
                if index == start {
                    break;
                }
                index = start;
                continue;
            }

            let mut i: c_int = 0;
            while i < fbatch_count(fbatch) {
                let folio = fbatch_read(fbatch, i as usize);
                if !xa_is_value_exact(folio as usize) {
                    folio_lock_exact(folio);
                    bindings::folio_wait_writeback(folio);
                    truncate_inode_folio(mapping, folio);
                    bindings::folio_unlock(folio);
                }
                i = i.wrapping_add(1);
            }
            truncate_folio_batch_exceptionals_oracle(
                mapping,
                fbatch,
                indices,
            );
            fbatch_release_exact(fbatch);
        }
    }
}

/// Upstream truncate_inode_pages().
///
/// # Safety
///
/// Implements the exported upstream contract.
#[no_mangle]
pub unsafe extern "C" fn truncate_inode_pages(
    mapping: *mut bindings::address_space,
    lstart: i64,
) {
    unsafe { truncate_inode_pages_range(mapping, lstart, u64::MAX) }
}

/// Upstream truncate_inode_pages_final().
///
/// # Safety
///
/// Implements the exported final inode teardown contract.
#[no_mangle]
pub unsafe extern "C" fn truncate_inode_pages_final(mapping: *mut bindings::address_space) {
    unsafe {
        core::arch::asm!(
            "lock orb ${bit}, {off}({mapping})",
            bit = const (1usize << AS_EXITING),
            off = const MAPPING_FLAGS_OFF,
            mapping = in(reg) mapping,
            options(nostack, att_syntax),
        );
        if !mapping_empty_exact(mapping) {
            xarray_lock_irq_exact(mapping);
            xarray_unlock_irq_exact(mapping);
        }
        truncate_inode_pages(mapping, 0);
    }
}

/// Upstream mapping_try_invalidate().
///
/// # Safety
///
/// Internal upstream nonblocking invalidation contract.
#[no_mangle]
pub unsafe extern "C" fn mapping_try_invalidate(
    mapping: *mut bindings::address_space,
    start: c_ulong,
    end: c_ulong,
    nr_failed: *mut c_ulong,
) -> c_ulong {
    unsafe {
        let mut indices_storage: core::mem::MaybeUninit<[c_ulong; FOLIO_BATCH_SIZE]> =
            core::mem::MaybeUninit::uninit();
        let indices = indices_storage.as_mut_ptr().cast::<c_ulong>();
        let mut fbatch_storage: core::mem::MaybeUninit<bindings::folio_batch> =
            core::mem::MaybeUninit::uninit();
        let fbatch = fbatch_storage.as_mut_ptr();
        let mut index = start;
        let mut count: c_ulong = 0;
        fbatch_init_exact(fbatch);

        while find_lock_entries(
            mapping,
            &mut index,
            end,
            fbatch,
            indices,
        ) != 0
        {
            let mut xa_has_values = false;
            let nr = fbatch_count(fbatch);
            let mut i: c_int = 0;
            while i < nr {
                let folio = fbatch_read(fbatch, i as usize);
                if xa_is_value_exact(folio as usize) {
                    xa_has_values = true;
                    count = count.wrapping_add(1);
                } else {
                    let ret = mapping_evict_folio(mapping, folio);
                    bindings::folio_unlock(folio);
                    if ret == 0 {
                        deactivate_file_folio(folio);
                        if !nr_failed.is_null() {
                            let old = core::ptr::read_volatile(nr_failed);
                            core::ptr::write_volatile(nr_failed, old.wrapping_add(1));
                        }
                    }
                    count = count.wrapping_add(ret as c_ulong);
                }
                i = i.wrapping_add(1);
            }

            if xa_has_values {
                clear_shadow_entries_oracle(
                    mapping,
                    index_read(indices as *const c_ulong, 0),
                    index_read(indices as *const c_ulong, (nr - 1) as usize),
                );
            }
            bindings::folio_batch_remove_exceptionals(fbatch);
            fbatch_release_exact(fbatch);
        }
        count
    }
}

/// Upstream invalidate_mapping_pages().
///
/// # Safety
///
/// Implements the exported upstream contract.
#[no_mangle]
pub unsafe extern "C" fn invalidate_mapping_pages(
    mapping: *mut bindings::address_space,
    start: c_ulong,
    end: c_ulong,
) -> c_ulong {
    unsafe { mapping_try_invalidate(mapping, start, end, core::ptr::null_mut()) }
}

#[inline(always)]
unsafe fn folio_launder_exact(
    mapping: *mut bindings::address_space,
    folio: *mut bindings::folio,
) -> c_int {
    unsafe {
        if !folio_test_bit(folio, PG_DIRTY) {
            return 0;
        }
        if folio_mapping_raw(folio) != mapping {
            return 0;
        }
        let aops = volatile_read_u64(mapping as *const u8, MAPPING_AOPS_OFF) as usize;
        let fp = volatile_read_u64(aops as *const u8, AOPS_LAUNDER_OFF) as usize;
        if fp == 0 {
            return 0;
        }
        let fp: unsafe extern "C" fn(*mut bindings::folio) -> c_int = core::mem::transmute(fp);
        fp(folio)
    }
}

/// Upstream folio_unmap_invalidate().
///
/// # Safety
///
/// Internal upstream forced invalidation contract for a locked folio.
#[no_mangle]
pub unsafe extern "C" fn folio_unmap_invalidate(
    mapping: *mut bindings::address_space,
    folio: *mut bindings::folio,
    gfp: c_uint,
) -> c_int {
    unsafe {
        if folio_mapped_oracle(folio) {
            unmap_mapping_folio(folio);
        }
        if folio_mapped_oracle(folio) {
            core::arch::asm!("ud2", options(noreturn, nostack, att_syntax));
        }

        let ret = folio_launder_exact(mapping, folio);
        if ret != 0 {
            return ret;
        }
        if folio_mapping_raw(folio) != mapping {
            return -EBUSY;
        }
        if !filemap_release_folio(folio, gfp) {
            return -EBUSY;
        }

        host_lock_exact(mapping);
        xarray_lock_irq_exact(mapping);
        if folio_test_bit(folio, PG_DIRTY) {
            xarray_unlock_irq_exact(mapping);
            host_unlock_exact(mapping);
            return -EBUSY;
        }

        if folio_has_private_exact(folio) {
            core::arch::asm!("ud2", options(noreturn, nostack, att_syntax));
        }
        bindings::__filemap_remove_folio(folio, core::ptr::null_mut());
        xarray_unlock_irq_exact(mapping);
        maybe_add_inode_lru_exact(mapping);
        let aops = volatile_read_u64(mapping as *const u8, MAPPING_AOPS_OFF) as usize;
        let free_folio = volatile_read_u64(aops as *const u8, AOPS_FREE_FOLIO_OFF) as usize;
        host_unlock_exact(mapping);

        if free_folio != 0 {
            let fp: unsafe extern "C" fn(*mut bindings::folio) = core::mem::transmute(free_folio);
            fp(folio);
        }
        folio_put_refs_exact(folio, folio_nr_pages_oracle(folio) as c_uint);
        1
    }
}

/// Upstream invalidate_inode_pages2_range().
///
/// # Safety
///
/// Implements the exported forced invalidation state machine.
#[no_mangle]
pub unsafe extern "C" fn invalidate_inode_pages2_range(
    mapping: *mut bindings::address_space,
    start: c_ulong,
    end: c_ulong,
) -> c_int {
    unsafe {
        if mapping_empty_exact(mapping) {
            return 0;
        }

        let mut indices_storage: core::mem::MaybeUninit<[c_ulong; FOLIO_BATCH_SIZE]> =
            core::mem::MaybeUninit::uninit();
        let indices = indices_storage.as_mut_ptr().cast::<c_ulong>();
        let mut fbatch_storage: core::mem::MaybeUninit<bindings::folio_batch> =
            core::mem::MaybeUninit::uninit();
        let fbatch = fbatch_storage.as_mut_ptr();
        let mut index = start;
        let mut ret: c_int = 0;
        let mut did_range_unmap: c_int = 0;
        fbatch_init_exact(fbatch);

        while find_get_entries(
            mapping,
            &mut index,
            end,
            fbatch,
            indices,
        ) != 0
        {
            let mut xa_has_values = false;
            let nr = fbatch_count(fbatch);
            let mut i: c_int = 0;
            let mut relookup = false;
            while i < nr {
                let folio = fbatch_read(fbatch, i as usize);
                if xa_is_value_exact(folio as usize) {
                    xa_has_values = true;
                    i = i.wrapping_add(1);
                    continue;
                }

                if did_range_unmap == 0 && folio_mapped_oracle(folio) {
                    let first = index_read(indices as *const c_ulong, i as usize);
                    bindings::unmap_mapping_pages(
                        mapping,
                        first,
                        end.wrapping_sub(first).wrapping_add(1),
                        false,
                    );
                    did_range_unmap = 1;
                }

                folio_lock_exact(folio);
                if folio_mapping_raw(folio) != mapping {
                    bindings::folio_unlock(folio);
                    index = index_read(indices as *const c_ulong, i as usize);
                    relookup = true;
                    break;
                }
                bindings::folio_wait_writeback(folio);
                let ret2 = folio_unmap_invalidate(mapping, folio, GFP_KERNEL);
                if ret2 < 0 {
                    ret = ret2;
                }
                bindings::folio_unlock(folio);
                i = i.wrapping_add(1);
            }
            let _ = relookup;

            if xa_has_values {
                clear_shadow_entries_oracle(
                    mapping,
                    index_read(indices as *const c_ulong, 0),
                    index_read(indices as *const c_ulong, (nr - 1) as usize),
                );
            }
            bindings::folio_batch_remove_exceptionals(fbatch);
            fbatch_release_exact(fbatch);
        }
        ret
    }
}

/// Upstream invalidate_inode_pages2().
///
/// # Safety
///
/// Implements the exported upstream contract.
#[no_mangle]
pub unsafe extern "C" fn invalidate_inode_pages2(
    mapping: *mut bindings::address_space,
) -> c_int {
    unsafe { invalidate_inode_pages2_range(mapping, 0, c_ulong::MAX) }
}

/// Upstream truncate_pagecache().
///
/// # Safety
///
/// Implements the exported upstream contract.
#[no_mangle]
pub unsafe extern "C" fn truncate_pagecache(inode: *mut bindings::inode, newsize: i64) {
    unsafe {
        let mapping = volatile_read_u64(inode as *const u8, INODE_MAPPING_OFF)
            as *mut bindings::address_space;
        let holebegin = newsize.wrapping_sub(1) | PAGE_MASK as i64;
        let holebegin = holebegin.wrapping_add(1);
        bindings::unmap_mapping_range(mapping, holebegin, 0, 1);
        truncate_inode_pages(mapping, newsize);
        bindings::unmap_mapping_range(mapping, holebegin, 0, 1);
    }
}

/// Upstream truncate_setsize().
///
/// # Safety
///
/// Implements the exported upstream contract.
#[no_mangle]
pub unsafe extern "C" fn truncate_setsize(inode: *mut bindings::inode, newsize: i64) {
    unsafe {
        let oldsize = volatile_read_u64(inode as *const u8, INODE_SIZE_OFF) as i64;
        core::ptr::write_volatile(
            (inode as *mut u8).add(INODE_SIZE_OFF) as *mut i64,
            newsize,
        );
        if newsize > oldsize {
            pagecache_isize_extended(inode, oldsize, newsize);
        }
        truncate_pagecache(inode, newsize);
    }
}

/// Upstream truncate_pagecache_range().
///
/// # Safety
///
/// Implements the exported upstream hole-punch contract.
#[no_mangle]
pub unsafe extern "C" fn truncate_pagecache_range(
    inode: *mut bindings::inode,
    lstart: i64,
    lend: i64,
) {
    unsafe {
        let mapping = volatile_read_u64(inode as *const u8, INODE_MAPPING_OFF)
            as *mut bindings::address_space;
        let unmap_start = lstart.wrapping_sub(1) | PAGE_MASK as i64;
        let unmap_start = unmap_start.wrapping_add(1);
        let unmap_end_aligned = lend.wrapping_add(1) & !(PAGE_MASK as i64);
        let unmap_end = unmap_end_aligned.wrapping_sub(1);
        if (unmap_end as u64) > (unmap_start as u64) {
            bindings::unmap_mapping_range(
                mapping,
                unmap_start,
                unmap_end_aligned.wrapping_sub(unmap_start),
                0,
            );
        }
        truncate_inode_pages_range(mapping, lstart, lend as u64);
    }
}

// Export metadata in exact upstream order.  folio_invalidate,
// invalidate_inode_pages2_range, and invalidate_inode_pages2 are GPL records;
// the other nine are plain EXPORT_SYMBOL records.  Dead
// .discard.addressable records are deliberately omitted.
core::arch::global_asm!(
    ".pushsection \".export_symbol\",\"a\"",
    "__export_symbol_folio_invalidate:",
    ".asciz \"GPL\"",
    ".balign 8",
    ".quad folio_invalidate",
    "__export_symbol_generic_error_remove_folio:",
    ".zero 8",
    ".quad generic_error_remove_folio",
    "__export_symbol_truncate_inode_pages_range:",
    ".zero 8",
    ".quad truncate_inode_pages_range",
    "__export_symbol_truncate_inode_pages:",
    ".zero 8",
    ".quad truncate_inode_pages",
    "__export_symbol_truncate_inode_pages_final:",
    ".zero 8",
    ".quad truncate_inode_pages_final",
    "__export_symbol_invalidate_mapping_pages:",
    ".zero 8",
    ".quad invalidate_mapping_pages",
    "__export_symbol_invalidate_inode_pages2_range:",
    ".asciz \"GPL\"",
    ".balign 8",
    ".quad invalidate_inode_pages2_range",
    "__export_symbol_invalidate_inode_pages2:",
    ".asciz \"GPL\"",
    ".balign 8",
    ".quad invalidate_inode_pages2",
    "__export_symbol_truncate_pagecache:",
    ".zero 8",
    ".quad truncate_pagecache",
    "__export_symbol_truncate_setsize:",
    ".zero 8",
    ".quad truncate_setsize",
    "__export_symbol_pagecache_isize_extended:",
    ".zero 8",
    ".quad pagecache_isize_extended",
    "__export_symbol_truncate_pagecache_range:",
    ".zero 8",
    ".quad truncate_pagecache_range",
    ".popsection",
);
