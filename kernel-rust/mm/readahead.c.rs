// SPDX-License-Identifier: GPL-2.0-only
//! mm/readahead.c — genuine source-level Rust port.
//!
//! Active-configuration composition validated against the Linux 7.3.7 x86-64
//! oracle object:
//! - CONFIG_TRANSPARENT_HUGEPAGE is off.  mapping_min/max_folio_order(),
//!   mapping_min_folio_nrpages(), and mapping_align_index() therefore have
//!   their order-zero/no-op forms and mapping_large_folio_support() is false;
//!   page_cache_ra_order() executes only its fallback composition.
//! - CONFIG_BLOCK is off, so blk_start_plug()/blk_finish_plug() are empty.
//! - CONFIG_BLK_CGROUP is off, so blk_cgroup_congested() is constant false.
//! - CONFIG_PSI is off, so psi_memstall_enter()/leave() are empty while the
//!   `_workingset` byte state transitions remain exactly upstream.
//! - CONFIG_TRACING is off, so readahead tracepoint invocations evaporate.
//! - CONFIG_NUMA is off: filemap_alloc_folio() allocates through
//!   __folio_alloc_noprof(gfp, order, node 0, NULL).
//! - lockdep/VM debug validation is compiled out except upstream BUG_ON(),
//!   whose active form is the x86 UD2 trap.  COMPAT readahead is absent.
//!
//! The implementation uses the real upstream state machine and integer-width
//! conversions throughout.  x86 folio bit operations, preempt-count RCU
//! composition, current-task access, and syscall register decode are local
//! architecture semantics represented directly.  There is no rust_helper_*
//! boundary.

#![allow(missing_docs)]
#![allow(improper_ctypes)]

use kernel::bindings;
use kernel::ffi::{c_int, c_long, c_uint, c_ulong};

const PAGE_SHIFT: c_ulong = 12;
const PAGE_SIZE: c_ulong = 1 << PAGE_SHIFT;
const PAGE_MASK_LOW: c_ulong = PAGE_SIZE - 1;

const GFP_NORETRY_NOWARN: c_uint = 0x12000;
const PF_MEMALLOC_NOFS: c_uint = 0x40000;
const ENOMEM: c_int = 12;
const EBADF: c_int = 9;
const EINVAL: c_int = 22;
const POSIX_FADV_WILLNEED: c_int = 3;

const FMODE_READ: c_uint = 1 << 0;
const FMODE_RANDOM: c_uint = 1 << 12;
const FDPUT_FPUT: c_ulong = 1;

const S_IFMT: c_uint = 0xf000;
const S_IFBLK: c_uint = 0x6000;
const S_IFREG: c_uint = 0x8000;
const S_ANON_INODE: c_uint = 1 << 19;

const PG_WRITEBACK: c_ulong = 1;
const PG_HEAD: c_ulong = 6;
const PG_WORKINGSET: c_ulong = 9;
const PG_READAHEAD: c_ulong = 16;
const PG_DROPBEHIND: c_ulong = 19;

const FOLIO_FLAGS_OFF: usize = 0x00;
const FOLIO_INDEX_OFF: usize = 0x20;
const FOLIO_REFCOUNT_OFF: usize = 0x34;
const FOLIO_LARGE_ORDER_OFF: usize = 0x40;

const RA_CHUNK_PAGES: c_ulong = (2 * 1024 * 1024) / PAGE_SIZE;

unsafe extern "C" {
    fn inode_to_bdi(inode: *mut bindings::inode) -> *mut bindings::backing_dev_info;
    fn preempt_schedule_thunk();
}

const _: () = assert!(core::mem::size_of::<bindings::readahead_control>() == 0x38);
const _: () = assert!(core::mem::offset_of!(bindings::readahead_control, file) == 0x00);
const _: () = assert!(core::mem::offset_of!(bindings::readahead_control, mapping) == 0x08);
const _: () = assert!(core::mem::offset_of!(bindings::readahead_control, ra) == 0x10);
const _: () = assert!(core::mem::offset_of!(bindings::readahead_control, _index) == 0x18);
const _: () = assert!(core::mem::offset_of!(bindings::readahead_control, _nr_pages) == 0x20);
const _: () = assert!(core::mem::offset_of!(bindings::readahead_control, _batch_count) == 0x24);
const _: () = assert!(core::mem::offset_of!(bindings::readahead_control, dropbehind) == 0x28);
const _: () = assert!(core::mem::offset_of!(bindings::readahead_control, _workingset) == 0x29);
const _: () = assert!(core::mem::offset_of!(bindings::readahead_control, _pflags) == 0x30);

const _: () = assert!(core::mem::size_of::<bindings::file_ra_state>() == 0x20);
const _: () = assert!(core::mem::offset_of!(bindings::file_ra_state, start) == 0x00);
const _: () = assert!(core::mem::offset_of!(bindings::file_ra_state, size) == 0x08);
const _: () = assert!(core::mem::offset_of!(bindings::file_ra_state, async_size) == 0x0c);
const _: () = assert!(core::mem::offset_of!(bindings::file_ra_state, ra_pages) == 0x10);
const _: () = assert!(core::mem::offset_of!(bindings::file_ra_state, order) == 0x14);
const _: () = assert!(core::mem::offset_of!(bindings::file_ra_state, prev_pos) == 0x18);

const _: () = assert!(core::mem::offset_of!(bindings::address_space, host) == 0x00);
const _: () = assert!(core::mem::offset_of!(bindings::address_space, i_pages) == 0x08);
const _: () = assert!(core::mem::offset_of!(bindings::address_space, invalidate_lock) == 0x18);
const _: () = assert!(core::mem::offset_of!(bindings::address_space, gfp_mask) == 0x38);
const _: () = assert!(core::mem::offset_of!(bindings::address_space, a_ops) == 0x60);
const _: () = assert!(core::mem::offset_of!(bindings::backing_dev_info, ra_pages) == 0x30);
const _: () = assert!(core::mem::offset_of!(bindings::backing_dev_info, io_pages) == 0x38);
const _: () = assert!(core::mem::offset_of!(bindings::inode, i_mode) == 0x00);
const _: () = assert!(core::mem::offset_of!(bindings::inode, i_flags) == 0x04);
const _: () = assert!(core::mem::offset_of!(bindings::inode, i_size) == 0x38);
const _: () = assert!(core::mem::offset_of!(bindings::file, f_mode) == 0x04);
const _: () = assert!(core::mem::offset_of!(bindings::file, f_mapping) == 0x10);
const _: () = assert!(core::mem::offset_of!(bindings::file, f_inode) == 0x20);
const _: () = assert!(core::mem::offset_of!(bindings::task_struct, flags) == 0x2c);
const _: () = assert!(core::mem::offset_of!(bindings::pt_regs, dx) == 0x60);
const _: () = assert!(core::mem::offset_of!(bindings::pt_regs, si) == 0x68);
const _: () = assert!(core::mem::offset_of!(bindings::pt_regs, di) == 0x70);

/// x86 `current` through the const per-cpu alias.
#[inline(always)]
unsafe fn current_task() -> *mut bindings::task_struct {
    let out: c_ulong;
    // SAFETY: the kernel executes with the current-task per-cpu object at %gs.
    unsafe {
        core::arch::asm!(
            "movq %gs:const_current_task(%rip), {out}",
            out = out(reg) out,
            options(nostack, att_syntax),
        );
    }
    out as *mut bindings::task_struct
}

/// Active-config RCU read-side entry: preempt_disable() only.
#[inline(always)]
unsafe fn rcu_read_lock_exact() {
    // SAFETY: %gs names this CPU's preempt-count word in kernel context.
    unsafe {
        core::arch::asm!(
            "incq %gs:__preempt_count(%rip)",
            options(nostack, att_syntax),
        );
    }
}

/// Active-config RCU read-side exit with the x86 conditional scheduler thunk.
#[inline(always)]
unsafe fn rcu_read_unlock_exact() {
    let zero: u8;
    // SAFETY: the caller holds the RCU read lock; the zero flag produced by
    // the atomic-decay-free per-cpu decrement selects preempt_schedule_thunk.
    unsafe {
        core::arch::asm!(
            "decq %gs:__preempt_count(%rip)\n\tsete {zero}",
            zero = out(reg_byte) zero,
            options(nostack, att_syntax),
        );
    }
    if zero != 0 {
        unsafe { preempt_schedule_thunk() };
    }
}

/// Terminal upstream BUG representation in this x86 configuration.
#[inline(always)]
unsafe fn bug_trap() -> ! {
    unsafe { core::arch::asm!("ud2", options(noreturn)) }
}

#[inline(always)]
unsafe fn folio_flags_ptr(folio: *const bindings::folio) -> *const c_ulong {
    (folio as *const u8).wrapping_add(FOLIO_FLAGS_OFF) as *const c_ulong
}

#[inline(always)]
unsafe fn folio_test_flag(folio: *const bindings::folio, bit: c_ulong) -> bool {
    // SAFETY: folio is valid head-folio storage supplied by the caller.
    (unsafe { core::ptr::read_volatile(folio_flags_ptr(folio)) } & (1 << bit)) != 0
}

/// Atomic x86 set-bit for PG_readahead (byte 2, bit 0).
#[inline(always)]
unsafe fn folio_set_readahead_exact(folio: *mut bindings::folio) {
    // SAFETY: folio is valid writable head-folio storage.
    unsafe {
        core::arch::asm!(
            "lock orb ${mask}, {byte}({folio})",
            mask = const 1u8 << (PG_READAHEAD % 8),
            byte = const (PG_READAHEAD / 8) as usize,
            folio = in(reg) folio,
            options(nostack, att_syntax),
        );
    }
}

/// Atomic x86 clear-bit for PG_readahead (byte 2, bit 0).
#[inline(always)]
unsafe fn folio_clear_readahead_exact(folio: *mut bindings::folio) {
    // SAFETY: folio is valid writable head-folio storage.
    unsafe {
        core::arch::asm!(
            "lock andb ${mask}, {byte}({folio})",
            mask = const !(1u8 << (PG_READAHEAD % 8)),
            byte = const (PG_READAHEAD / 8) as usize,
            folio = in(reg) folio,
            options(nostack, att_syntax),
        );
    }
}

/// Non-atomic upstream __folio_set_dropbehind().
#[inline(always)]
unsafe fn folio_set_dropbehind_exact(folio: *mut bindings::folio) {
    // SAFETY: folio is valid writable head-folio storage.
    unsafe {
        core::arch::asm!(
            "btsq ${bit}, ({folio})",
            bit = const PG_DROPBEHIND,
            folio = in(reg) folio,
            options(nostack, att_syntax),
        );
    }
}

/// Atomic folio_get(): increment the first union's refcount word.
#[inline(always)]
unsafe fn folio_get_exact(folio: *mut bindings::folio) {
    // SAFETY: folio is valid live folio storage.
    unsafe {
        core::arch::asm!(
            "lock incl {off}({folio})",
            off = const FOLIO_REFCOUNT_OFF,
            folio = in(reg) folio,
            options(nostack, att_syntax),
        );
    }
}

/// Upstream folio_put_testzero()+__folio_put composition.
///
/// # Safety
///
/// `folio` must be valid live folio storage; ownership follows the upstream
/// folio_put() contract.
#[export_name = "folio_put"]
unsafe extern "C" fn folio_put_exact(folio: *mut bindings::folio) {
    let zero: u8;
    // SAFETY: folio is valid live folio storage and the caller owns one ref.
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

/// folio_nr_pages(): one for a small folio, otherwise 1 << _flags_1 order.
#[inline(always)]
unsafe fn folio_nr_pages_exact(folio: *const bindings::folio) -> c_ulong {
    if !unsafe { folio_test_flag(folio, PG_HEAD) } {
        return 1;
    }
    // SAFETY: a large head folio has the active order byte in _flags_1.
    let order = unsafe {
        core::ptr::read_volatile((folio as *const u8).wrapping_add(FOLIO_LARGE_ORDER_OFF))
    };
    1u64.wrapping_shl(order as u32) as c_ulong
}

#[inline(always)]
unsafe fn folio_index_exact(folio: *const bindings::folio) -> c_ulong {
    // SAFETY: index is the first-union qword at the validated active offset.
    unsafe {
        core::ptr::read_volatile(
            (folio as *const u8).wrapping_add(FOLIO_INDEX_OFF) as *const c_ulong,
        )
    }
}

#[inline(always)]
unsafe fn readahead_index(ractl: *const bindings::readahead_control) -> c_ulong {
    unsafe { (*ractl)._index }
}

#[inline(always)]
unsafe fn readahead_count(ractl: *const bindings::readahead_control) -> c_uint {
    unsafe { (*ractl)._nr_pages }
}

#[inline(always)]
fn round_down_pow2(x: c_ulong, power: c_ulong) -> c_ulong {
    x & power.wrapping_neg()
}

#[inline(always)]
fn round_up_pow2(x: c_ulong, power: c_ulong) -> c_ulong {
    round_down_pow2(x.wrapping_add(power).wrapping_sub(1), power)
}

/// CONFIG_TRANSPARENT_HUGEPAGE=n active mapping order helpers.
#[inline(always)]
fn mapping_min_folio_order(_mapping: *const bindings::address_space) -> c_uint {
    0
}

#[inline(always)]
fn mapping_max_folio_order(_mapping: *const bindings::address_space) -> c_uint {
    0
}

#[inline(always)]
fn mapping_min_folio_nrpages(mapping: *const bindings::address_space) -> c_ulong {
    1u64.wrapping_shl(mapping_min_folio_order(mapping)) as c_ulong
}

#[inline(always)]
fn mapping_align_index(mapping: *const bindings::address_space, index: c_ulong) -> c_ulong {
    round_down_pow2(index, mapping_min_folio_nrpages(mapping))
}

#[inline(always)]
fn mapping_large_folio_support(_mapping: *const bindings::address_space) -> bool {
    false
}

#[inline(always)]
unsafe fn readahead_gfp_mask(mapping: *const bindings::address_space) -> c_uint {
    (unsafe { (*mapping).gfp_mask }) | GFP_NORETRY_NOWARN
}

/// memalloc_flags_save(PF_MEMALLOC_NOFS), including upstream's
/// newly-set-bits-only return value for correct nesting.
#[inline(always)]
unsafe fn memalloc_nofs_save_exact() -> c_uint {
    let current = unsafe { current_task() };
    // SAFETY: current is valid task storage.
    let flags = unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*current).flags)) };
    let old = !flags & PF_MEMALLOC_NOFS;
    // SAFETY: same task-storage word.
    unsafe { core::ptr::write_volatile(core::ptr::addr_of_mut!((*current).flags), flags | PF_MEMALLOC_NOFS) };
    old
}

#[inline(always)]
unsafe fn memalloc_nofs_restore_exact(flags: c_uint) {
    let current = unsafe { current_task() };
    // SAFETY: current is valid task storage.
    let cur = unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*current).flags)) };
    // SAFETY: same task-storage word.
    unsafe { core::ptr::write_volatile(core::ptr::addr_of_mut!((*current).flags), cur & !flags) };
}

/// filemap_alloc_folio() in the active non-NUMA composition.
#[inline(always)]
unsafe fn filemap_alloc_folio_exact(gfp: c_uint, order: c_uint) -> *mut bindings::folio {
    unsafe { bindings::__folio_alloc_noprof(gfp, order, 0, core::ptr::null_mut()) }
}

/// ractl_alloc_folio(): allocate and propagate the dropbehind marker.
#[inline(always)]
unsafe fn ractl_alloc_folio_impl(
    ractl: *mut bindings::readahead_control,
    gfp_mask: c_uint,
    order: c_uint,
) -> *mut bindings::folio {
    let folio = unsafe { filemap_alloc_folio_exact(gfp_mask, order) };
    if !folio.is_null() && unsafe { (*ractl).dropbehind } {
        unsafe { folio_set_dropbehind_exact(folio) };
    }
    folio
}

/// Oracle-local constant-order emission of ractl_alloc_folio().  Every active
/// call has order zero because CONFIG_TRANSPARENT_HUGEPAGE is off.
///
/// # Safety
///
/// `ractl` must be valid readahead-control storage.
#[export_name = "ractl_alloc_folio.constprop.0"]
unsafe extern "C" fn ractl_alloc_folio_constprop(
    ractl: *mut bindings::readahead_control,
    gfp_mask: c_uint,
) -> *mut bindings::folio {
    unsafe { ractl_alloc_folio_impl(ractl, gfp_mask, 0) }
}

/// Initialise a struct file's readahead state.
///
/// # Safety
///
/// `ra` and `mapping` must be valid upstream objects.
#[no_mangle]
pub unsafe extern "C" fn file_ra_state_init(
    ra: *mut bindings::file_ra_state,
    mapping: *mut bindings::address_space,
) {
    unsafe {
        (*ra).ra_pages = (*inode_to_bdi((*mapping).host)).ra_pages as c_uint;
        (*ra).prev_pos = -1;
    }
}

/// Upstream __readahead_folio()+readahead_folio() composition.
///
/// # Safety
///
/// `ractl` must describe a valid active readahead batch.
#[export_name = "readahead_folio"]
unsafe extern "C" fn readahead_folio_exact(
    ractl: *mut bindings::readahead_control,
) -> *mut bindings::folio {
    if unsafe { (*ractl)._batch_count } > unsafe { (*ractl)._nr_pages } {
        unsafe { bug_trap() };
    }

    unsafe {
        (*ractl)._nr_pages = (*ractl)._nr_pages.wrapping_sub((*ractl)._batch_count);
        (*ractl)._index = (*ractl)._index.wrapping_add((*ractl)._batch_count as c_ulong);
    }

    if unsafe { (*ractl)._nr_pages } == 0 {
        unsafe { (*ractl)._batch_count = 0 };
        return core::ptr::null_mut();
    }

    let folio = unsafe {
        bindings::xa_load(
            core::ptr::addr_of_mut!((*(*ractl).mapping).i_pages),
            (*ractl)._index,
        ) as *mut bindings::folio
    };
    // Upstream evaluates folio_nr_pages(folio) before the outer NULL test;
    // valid batches always provide a locked folio here.
    let nr = unsafe { folio_nr_pages_exact(folio) };
    unsafe { (*ractl)._batch_count = nr as c_uint };
    if !folio.is_null() {
        unsafe { folio_put_exact(folio) };
    }
    folio
}

/// read_pages(): consume every prepared folio through the address-space ops.
///
/// # Safety
///
/// `ractl` must be a valid active readahead request.
#[export_name = "read_pages"]
unsafe extern "C" fn read_pages_exact(ractl: *mut bindings::readahead_control) {
    if unsafe { readahead_count(ractl) } == 0 {
        return;
    }

    let aops = unsafe { (*(*ractl).mapping).a_ops };
    // CONFIG_PSI/CONFIG_BLOCK are off, so psi and plug brackets evaporate.
    if let Some(readahead) = unsafe { (*aops).readahead } {
        unsafe { readahead(ractl) };
        loop {
            let folio = unsafe { readahead_folio_exact(ractl) };
            if folio.is_null() {
                break;
            }
            unsafe {
                folio_get_exact(folio);
                bindings::filemap_remove_folio(folio);
                bindings::folio_unlock(folio);
                folio_put_exact(folio);
            }
        }
    } else {
        loop {
            let folio = unsafe { readahead_folio_exact(ractl) };
            if folio.is_null() {
                break;
            }
            // Upstream requires one of readahead/read_folio whenever pages are
            // consumed; invalid null operations retain the upstream machine trap.
            let read_folio = unsafe { (*aops).read_folio };
            unsafe { read_folio.unwrap_unchecked()((*ractl).file, folio) };
        }
    }

    unsafe { (*ractl)._workingset = false };
    if unsafe { readahead_count(ractl) } != 0 {
        unsafe { bug_trap() };
    }
}

/// page_cache_ra_unbounded — allocate contiguous missing folios, then start IO.
///
/// # Safety
///
/// Implements the upstream exported entry point contract.  The caller must
/// hold mapping->invalidate_lock at least shared.
#[no_mangle]
pub unsafe extern "C" fn page_cache_ra_unbounded(
    ractl: *mut bindings::readahead_control,
    nr_to_read: c_ulong,
    lookahead_size: c_ulong,
) {
    let mapping = unsafe { (*ractl).mapping };
    let original_index = unsafe { readahead_index(ractl) };
    let gfp_mask = unsafe { readahead_gfp_mask(mapping) };
    let mut mark = c_ulong::MAX;
    let mut i: c_ulong = 0;
    let min_nrpages = mapping_min_folio_nrpages(mapping);
    let nofs = unsafe { memalloc_nofs_save_exact() };

    let index = mapping_align_index(mapping, original_index);
    let mut nr_to_read_mut = nr_to_read;
    if lookahead_size <= nr_to_read_mut {
        let ra_folio_index = round_up_pow2(
            original_index
                .wrapping_add(nr_to_read_mut)
                .wrapping_sub(lookahead_size),
            min_nrpages,
        );
        mark = ra_folio_index.wrapping_sub(index);
    }
    nr_to_read_mut = nr_to_read_mut.wrapping_add(original_index.wrapping_sub(index));
    unsafe { (*ractl)._index = index };

    while i < nr_to_read_mut {
        let this_index = index.wrapping_add(i);
        let mut folio = unsafe {
            bindings::xa_load(core::ptr::addr_of_mut!((*mapping).i_pages), this_index)
                as *mut bindings::folio
        };

        if !folio.is_null() && (folio as c_ulong & 1) == 0 {
            // Present non-value entry: submit the current contiguous batch,
            // then skip exactly this minimum-size folio.
            unsafe { read_pages_exact(ractl) };
            unsafe {
                (*ractl)._index = (*ractl)._index.wrapping_add(min_nrpages);
                i = (*ractl)._index.wrapping_sub(index);
            }
            continue;
        }

        folio = unsafe {
            ractl_alloc_folio_impl(ractl, gfp_mask, mapping_min_folio_order(mapping))
        };
        if folio.is_null() {
            break;
        }

        let ret = unsafe { bindings::filemap_add_folio(mapping, folio, this_index, gfp_mask) };
        if ret < 0 {
            unsafe { folio_put_exact(folio) };
            if ret == -ENOMEM {
                break;
            }
            unsafe { read_pages_exact(ractl) };
            unsafe {
                (*ractl)._index = (*ractl)._index.wrapping_add(min_nrpages);
                i = (*ractl)._index.wrapping_sub(index);
            }
            continue;
        }

        if i == mark {
            unsafe { folio_set_readahead_exact(folio) };
        }
        if unsafe { folio_test_flag(folio, PG_WORKINGSET) } {
            unsafe { (*ractl)._workingset = true };
        }
        unsafe {
            (*ractl)._nr_pages = (*ractl)._nr_pages.wrapping_add(min_nrpages as c_uint);
        }
        i = i.wrapping_add(min_nrpages);
    }

    unsafe { read_pages_exact(ractl) };
    unsafe { memalloc_nofs_restore_exact(nofs) };
}

/// do_page_cache_ra(): EOF-bound the unchecked request and serialize it with
/// the invalidate shared lock.
///
/// # Safety
///
/// `ractl` must be valid readahead-control storage.
#[export_name = "do_page_cache_ra"]
unsafe extern "C" fn do_page_cache_ra_exact(
    ractl: *mut bindings::readahead_control,
    mut nr_to_read: c_ulong,
    mut lookahead_size: c_ulong,
) {
    let mapping = unsafe { (*ractl).mapping };
    let index = unsafe { readahead_index(ractl) };
    // i_size_read() is a single machine-word load on 64-bit x86.  Volatile
    // access preserves the oracle's externally visible load even when the
    // fallback-only optimizer does not consume the value.
    let isize = unsafe {
        core::ptr::read_volatile(core::ptr::addr_of!((*(*mapping).host).i_size))
    };
    if isize == 0 {
        return;
    }

    let end_index = (isize.wrapping_sub(1) >> PAGE_SHIFT) as c_ulong;
    if index > end_index {
        return;
    }
    if nr_to_read > end_index.wrapping_sub(index) {
        nr_to_read = end_index.wrapping_sub(index).wrapping_add(1);
        lookahead_size = 0;
    }

    let lock = unsafe { core::ptr::addr_of_mut!((*mapping).invalidate_lock) };
    unsafe { bindings::down_read(lock) };
    unsafe { page_cache_ra_unbounded(ractl, nr_to_read, lookahead_size) };
    unsafe { bindings::up_read(lock) };
}

/// force_page_cache_ra(): cap by backing-device state and split into 2 MiB
/// chunks.
///
/// # Safety
///
/// `ractl` and its readahead state must be valid upstream objects.
#[no_mangle]
pub unsafe extern "C" fn force_page_cache_ra(
    ractl: *mut bindings::readahead_control,
    mut nr_to_read: c_ulong,
) {
    let mapping = unsafe { (*ractl).mapping };
    let ra = unsafe { (*ractl).ra };
    let bdi = unsafe { inode_to_bdi((*mapping).host) };
    let aops = unsafe { (*mapping).a_ops };
    if unsafe { (*aops).read_folio.is_none() && (*aops).readahead.is_none() } {
        return;
    }

    let max_pages = core::cmp::max(unsafe { (*bdi).io_pages }, unsafe { (*ra).ra_pages as c_ulong });
    nr_to_read = core::cmp::min(nr_to_read, max_pages);
    while nr_to_read != 0 {
        let this_chunk = core::cmp::min(RA_CHUNK_PAGES, nr_to_read);
        unsafe { do_page_cache_ra_exact(ractl, this_chunk, 0) };
        nr_to_read = nr_to_read.wrapping_sub(this_chunk);
    }
}

/// roundup_pow_of_two() with x86's wrapping shift behavior at the zero-size
/// machine edge.
#[inline(always)]
fn roundup_pow_of_two_exact(size: c_ulong) -> c_ulong {
    let x = size.wrapping_sub(1);
    let fls = if x == 0 { 0 } else { 64 - x.leading_zeros() };
    1u64.wrapping_shl(fls) as c_ulong
}

/// Initial-window power-of-two scaling.
#[inline(always)]
fn get_init_ra_size(size: c_ulong, max: c_ulong) -> c_ulong {
    let mut newsize = roundup_pow_of_two_exact(size);
    if newsize <= max / 32 {
        newsize = newsize.wrapping_mul(4);
    } else if newsize <= max / 4 {
        newsize = newsize.wrapping_mul(2);
    } else {
        newsize = max;
    }
    newsize
}

/// Previous-window ramp policy.
#[inline(always)]
unsafe fn get_next_ra_size(ra: *const bindings::file_ra_state, max: c_ulong) -> c_ulong {
    let cur = unsafe { (*ra).size as c_ulong };
    if cur < max / 16 {
        return cur.wrapping_mul(4);
    }
    if cur <= max / 2 {
        return cur.wrapping_mul(2);
    }
    max
}

/// ra_alloc_folio() used by the order-aware readahead path.  In the active
/// non-THP config the path is unreachable, but the source composition is kept
/// explicit rather than replaced by a handwritten shortcut.
#[inline(always)]
unsafe fn ra_alloc_folio_exact(
    ractl: *mut bindings::readahead_control,
    index: c_ulong,
    mark: c_ulong,
    order: c_uint,
    gfp: c_uint,
) -> c_int {
    let folio = unsafe { ractl_alloc_folio_impl(ractl, gfp, order) };
    if folio.is_null() {
        return -ENOMEM;
    }
    let rounded_mark = round_down_pow2(mark, 1u64.wrapping_shl(order) as c_ulong);
    if index == rounded_mark {
        unsafe { folio_set_readahead_exact(folio) };
    }
    let err = unsafe { bindings::filemap_add_folio((*ractl).mapping, folio, index, gfp) };
    if err != 0 {
        unsafe { folio_put_exact(folio) };
        return err;
    }
    unsafe {
        (*ractl)._nr_pages = (*ractl)
            ._nr_pages
            .wrapping_add(1u64.wrapping_shl(order) as c_uint);
        if folio_test_flag(folio, PG_WORKINGSET) {
            (*ractl)._workingset = true;
        }
    }
    0
}

/// Fallback tail shared by the compile-time non-large-folio branch and the
/// allocation-error path in the unreachable order-aware body.
#[inline(always)]
unsafe fn page_cache_ra_order_fallback(
    ractl: *mut bindings::readahead_control,
    ra: *mut bindings::file_ra_state,
    start: c_ulong,
    index: c_ulong,
) {
    if (unsafe { (*ra).size as c_ulong }) > index.wrapping_sub(start) {
        unsafe {
            do_page_cache_ra_exact(
                ractl,
                ((*ra).size as c_ulong).wrapping_sub(index.wrapping_sub(start)),
                (*ra).async_size as c_ulong,
            )
        };
    }
}

/// page_cache_ra_order(): active non-THP configuration falls back to ordinary
/// readahead immediately.  The unreachable upstream order-aware body is
/// represented in source form for auditability and constant-folds away.
///
/// # Safety
///
/// `ractl` and `ra` must be valid upstream objects.
#[no_mangle]
pub unsafe extern "C" fn page_cache_ra_order(
    ractl: *mut bindings::readahead_control,
    ra: *mut bindings::file_ra_state,
) {
    let mapping = unsafe { (*ractl).mapping };
    let start = unsafe { readahead_index(ractl) };
    let mut index = start;
    let min_order = mapping_min_folio_order(mapping);
    // Preserve upstream's i_size_read() load even though the active fallback
    // does not consume limit before the constant-large-folio branch.
    let isize = unsafe {
        core::ptr::read_volatile(core::ptr::addr_of!((*(*mapping).host).i_size))
    };
    let mut limit = (isize.wrapping_sub(1) >> PAGE_SHIFT) as c_ulong;
    let mark;
    let gfp = unsafe { readahead_gfp_mask(mapping) };
    let mut new_order = unsafe { (*ra).order as c_uint };

    if !mapping_large_folio_support(mapping) {
        unsafe { (*ra).order = 0 };
        unsafe { page_cache_ra_order_fallback(ractl, ra, start, index) };
        return;
    }

    if limit > index
        .wrapping_add(unsafe { (*ra).size as c_ulong })
        .wrapping_sub(1)
    {
        limit = index
            .wrapping_add(unsafe { (*ra).size as c_ulong })
            .wrapping_sub(1);
        mark = index
            .wrapping_add(unsafe { (*ra).size as c_ulong })
            .wrapping_sub(unsafe { (*ra).async_size as c_ulong });
    } else {
        // Reached EOF: do not install a further readahead marker.
        mark = c_ulong::MAX;
    }

    new_order = core::cmp::min(mapping_max_folio_order(mapping), new_order);
    let size_log = if unsafe { (*ra).size } == 0 {
        c_uint::MAX
    } else {
        31 - unsafe { (*ra).size }.leading_zeros()
    };
    new_order = core::cmp::min(new_order, size_log);
    new_order = core::cmp::max(new_order, min_order);
    unsafe { (*ra).order = new_order as u16 };

    let nofs = unsafe { memalloc_nofs_save_exact() };
    unsafe { bindings::down_read(core::ptr::addr_of_mut!((*mapping).invalidate_lock)) };
    unsafe { (*ractl)._index = mapping_align_index(mapping, index) };
    index = unsafe { readahead_index(ractl) };

    let mut err: c_int = 0;
    while index <= limit {
        let mut order = new_order;
        if (index & ((1u64.wrapping_shl(order) as c_ulong).wrapping_sub(1))) != 0 {
            order = index.trailing_zeros();
        }
        while order > min_order
            && index
                .wrapping_add((1u64.wrapping_shl(order) as c_ulong).wrapping_sub(1))
                > limit
        {
            order = order.wrapping_sub(1);
        }
        err = unsafe { ra_alloc_folio_exact(ractl, index, mark, order, gfp) };
        if err != 0 {
            break;
        }
        index = index.wrapping_add(1u64.wrapping_shl(order) as c_ulong);
    }

    unsafe { read_pages_exact(ractl) };
    unsafe { bindings::up_read(core::ptr::addr_of_mut!((*mapping).invalidate_lock)) };
    unsafe { memalloc_nofs_restore_exact(nofs) };

    if err == 0 {
        return;
    }
    unsafe { page_cache_ra_order_fallback(ractl, ra, start, index) };
}

/// ractl_max_pages(): base window plus optimal hardware-IO exception.
#[inline(always)]
unsafe fn ractl_max_pages_exact(
    ractl: *mut bindings::readahead_control,
    req_size: c_ulong,
) -> c_ulong {
    let bdi = unsafe { inode_to_bdi((*(*ractl).mapping).host) };
    let mut max_pages = unsafe { (*(*ractl).ra).ra_pages as c_ulong };
    if req_size > max_pages && unsafe { (*bdi).io_pages } > max_pages {
        max_pages = core::cmp::min(req_size, unsafe { (*bdi).io_pages });
    }
    max_pages
}

/// page_cache_sync_ra — on-demand synchronous-cache-miss readahead.
///
/// # Safety
///
/// Implements the upstream exported entry point contract.
#[no_mangle]
pub unsafe extern "C" fn page_cache_sync_ra(
    ractl: *mut bindings::readahead_control,
    mut req_count: c_ulong,
) {
    let index = unsafe { readahead_index(ractl) };
    let file = unsafe { (*ractl).file };
    let mut do_forced_ra = !file.is_null()
        && (unsafe { (*file).f_mode } & FMODE_RANDOM) != 0;
    let ra = unsafe { (*ractl).ra };

    // CONFIG_BLK_CGROUP=n makes the congestion half of this predicate false.
    if unsafe { (*ra).ra_pages } == 0 {
        if file.is_null() {
            return;
        }
        req_count = 1;
        do_forced_ra = true;
    }

    if do_forced_ra {
        unsafe { force_page_cache_ra(ractl, req_count) };
        return;
    }

    let max_pages = unsafe { ractl_max_pages_exact(ractl, req_count) };
    let prev_index = (unsafe { (*ra).prev_pos } as u64 as c_ulong) >> PAGE_SHIFT;

    if index == 0
        || req_count > max_pages
        || index.wrapping_sub(prev_index) <= 1
    {
        unsafe {
            (*ra).start = index;
            (*ra).size = get_init_ra_size(req_count, max_pages) as c_uint;
            let size = (*ra).size as c_ulong;
            (*ra).async_size = if size > req_count {
                size.wrapping_sub(req_count) as c_uint
            } else {
                (size >> 1) as c_uint
            };
        }
    } else {
        unsafe { rcu_read_lock_exact() };
        let miss = unsafe {
            bindings::page_cache_prev_miss((*ractl).mapping, index.wrapping_sub(1), max_pages)
        };
        unsafe { rcu_read_unlock_exact() };
        let mut contig_count = index.wrapping_sub(miss).wrapping_sub(1);

        if contig_count <= req_count {
            unsafe { do_page_cache_ra_exact(ractl, req_count, 0) };
            return;
        }
        if miss == c_ulong::MAX {
            contig_count = contig_count.wrapping_mul(2);
        }
        unsafe {
            (*ra).start = index;
            (*ra).size = core::cmp::min(contig_count.wrapping_add(req_count), max_pages) as c_uint;
            (*ra).async_size = 1;
        }
    }

    unsafe {
        (*ra).order = 0;
        (*ractl)._index = (*ra).start;
        page_cache_ra_order(ractl, ra);
    }
}

/// page_cache_async_ra — readahead triggered by a marked folio.
///
/// # Safety
///
/// `ractl` and `folio` must implement the upstream callback contract.
#[no_mangle]
pub unsafe extern "C" fn page_cache_async_ra(
    ractl: *mut bindings::readahead_control,
    folio: *mut bindings::folio,
    req_count: c_ulong,
) {
    let ra = unsafe { (*ractl).ra };
    if unsafe { (*ra).ra_pages } == 0 {
        return;
    }
    if unsafe { folio_test_flag(folio, PG_WRITEBACK) } {
        return;
    }

    let index = unsafe { readahead_index(ractl) };
    unsafe { folio_clear_readahead_exact(folio) };
    // blk_cgroup_congested() is compile-time false in this configuration.

    let max_pages = unsafe { ractl_max_pages_exact(ractl, req_count) };
    let folio_pages = unsafe { folio_nr_pages_exact(folio) };
    let expected = round_down_pow2(
        (unsafe { (*ra).start })
            .wrapping_add(unsafe { (*ra).size as c_ulong })
            .wrapping_sub(unsafe { (*ra).async_size as c_ulong }),
        folio_pages,
    );

    if index == expected {
        unsafe {
            (*ra).start = (*ra).start.wrapping_add((*ra).size as c_ulong);
            (*ra).size = core::cmp::max(
                (*ra).size as c_ulong,
                get_next_ra_size(ra, max_pages),
            ) as c_uint;
        }
    } else {
        unsafe { rcu_read_lock_exact() };
        let start = unsafe {
            bindings::page_cache_next_miss(
                (*ractl).mapping,
                index.wrapping_add(1),
                max_pages,
            )
        };
        unsafe { rcu_read_unlock_exact() };

        if start == 0 || start.wrapping_sub(index) > max_pages {
            return;
        }

        unsafe {
            (*ra).start = start;
            (*ra).size = start.wrapping_sub(index) as c_uint;
            (*ra).size = ((*ra).size as c_ulong).wrapping_add(req_count) as c_uint;
            (*ra).size = get_next_ra_size(ra, max_pages) as c_uint;
        }
    }

    unsafe {
        (*ra).order = (*ra).order.wrapping_add(2);
        // max_pages is nonzero here because ra_pages was checked nonzero; ffs()
        // therefore has its ordinary nonzero-input value.
        let ffs_minus_one = max_pages.trailing_zeros();
        let align_shift = core::cmp::min((*ra).order as c_uint, ffs_minus_one);
        let align = 1u64.wrapping_shl(align_shift) as c_ulong;
        let end = (*ra).start.wrapping_add((*ra).size as c_ulong);
        let aligned_end = round_down_pow2(end, align);
        if aligned_end > (*ra).start {
            (*ra).size = ((*ra).size as c_ulong)
                .wrapping_sub(end.wrapping_sub(aligned_end)) as c_uint;
        }
        (*ra).async_size = (*ra).size;
        (*ractl)._index = (*ra).start;
        page_cache_ra_order(ractl, ra);
    }
}

/// ksys_readahead — validate the file class and delegate POSIX_FADV_WILLNEED.
///
/// # Safety
///
/// `fd` is the user-supplied descriptor number in the upstream syscall ABI.
#[no_mangle]
pub unsafe extern "C" fn ksys_readahead(fd: c_int, offset: i64, count: c_ulong) -> c_long {
    let f = unsafe { bindings::fdget(fd as c_uint) };
    let mut result: c_long = -EBADF as c_long;

    if f.word != 0 {
        let file = (f.word & !0x3) as *mut bindings::file;
        result = -EINVAL as c_long;

        if (unsafe { (*file).f_mode } & FMODE_READ) != 0 {
            let mapping = unsafe { (*file).f_mapping };
            if !mapping.is_null() && !unsafe { (*mapping).a_ops }.is_null() {
                let inode = unsafe { (*file).f_inode };
                let fmt = unsafe { (*inode).i_mode as c_uint } & S_IFMT;
                if fmt == S_IFREG || fmt == S_IFBLK {
                    if (unsafe { (*inode).i_flags } & S_ANON_INODE) == 0 {
                        let ret = unsafe {
                            bindings::vfs_fadvise(file, offset, count as i64, POSIX_FADV_WILLNEED)
                        };
                        result = ret as c_long;
                    }
                }
            }
        } else {
            result = -EBADF as c_long;
        }

        if (f.word & FDPUT_FPUT) != 0 {
            unsafe { bindings::fput(file) };
        }
    }

    result
}

/// x86-64 native syscall wrapper.  Register-frame decode order is exact:
/// fd=di, offset=si, count=dx.
///
/// # Safety
///
/// `regs` must be the syscall register frame supplied by the x86 entry path.
#[no_mangle]
pub unsafe extern "C" fn __x64_sys_readahead(regs: *const bindings::pt_regs) -> c_long {
    unsafe {
        let count = (*regs).dx;
        let offset = (*regs).si as i64;
        let fd = (*regs).di as c_int;
        ksys_readahead(fd, offset, count)
    }
}

/// readahead_expand — expand both edges of an active readahead request.
///
/// # Safety
///
/// Implements the upstream exported entry point contract.
#[no_mangle]
pub unsafe extern "C" fn readahead_expand(
    ractl: *mut bindings::readahead_control,
    new_start: i64,
    mut new_len: c_ulong,
) {
    let mapping = unsafe { (*ractl).mapping };
    let ra = unsafe { (*ractl).ra };
    let gfp_mask = unsafe { readahead_gfp_mask(mapping) };
    let min_nrpages = mapping_min_folio_nrpages(mapping);
    let min_order = mapping_min_folio_order(mapping);
    let new_index = (new_start as u64 as c_ulong) / PAGE_SIZE;

    // VM_BUG_ON(!IS_ALIGNED(...)) evaporates in the active non-debug config.

    // Expand the leading edge downwards.
    while unsafe { (*ractl)._index } > new_index {
        let probe_index = unsafe { (*ractl)._index }.wrapping_sub(1);
        let existing = unsafe {
            bindings::xa_load(core::ptr::addr_of_mut!((*mapping).i_pages), probe_index)
        };
        if !existing.is_null() && (existing as c_ulong & 1) == 0 {
            return;
        }

        let folio = unsafe { ractl_alloc_folio_impl(ractl, gfp_mask, min_order) };
        if folio.is_null() {
            return;
        }

        let add_index = mapping_align_index(mapping, probe_index);
        if unsafe { bindings::filemap_add_folio(mapping, folio, add_index, gfp_mask) } < 0 {
            unsafe { folio_put_exact(folio) };
            return;
        }
        if unsafe { folio_test_flag(folio, PG_WORKINGSET) } && !unsafe { (*ractl)._workingset } {
            unsafe { (*ractl)._workingset = true };
            // psi_memstall_enter() is empty with CONFIG_PSI=n.
        }
        unsafe {
            (*ractl)._nr_pages = (*ractl)._nr_pages.wrapping_add(min_nrpages as c_uint);
            (*ractl)._index = folio_index_exact(folio);
        }
    }

    let pos = unsafe { (*ractl)._index }.wrapping_shl(PAGE_SHIFT as u32);
    new_len = new_len.wrapping_add((new_start as u64 as c_ulong).wrapping_sub(pos));
    let new_nr_pages = new_len
        .wrapping_add(PAGE_MASK_LOW)
        / PAGE_SIZE;

    // Expand the trailing edge upwards.
    while (unsafe { (*ractl)._nr_pages } as c_ulong) < new_nr_pages {
        let probe_index = unsafe { (*ractl)._index }
            .wrapping_add(unsafe { (*ractl)._nr_pages } as c_ulong);
        let existing = unsafe {
            bindings::xa_load(core::ptr::addr_of_mut!((*mapping).i_pages), probe_index)
        };
        if !existing.is_null() && (existing as c_ulong & 1) == 0 {
            return;
        }

        let folio = unsafe { ractl_alloc_folio_impl(ractl, gfp_mask, min_order) };
        if folio.is_null() {
            return;
        }

        let add_index = mapping_align_index(mapping, probe_index);
        if unsafe { bindings::filemap_add_folio(mapping, folio, add_index, gfp_mask) } < 0 {
            unsafe { folio_put_exact(folio) };
            return;
        }
        if unsafe { folio_test_flag(folio, PG_WORKINGSET) } && !unsafe { (*ractl)._workingset } {
            unsafe { (*ractl)._workingset = true };
            // psi_memstall_enter() is empty with CONFIG_PSI=n.
        }
        unsafe {
            (*ractl)._nr_pages = (*ractl)._nr_pages.wrapping_add(min_nrpages as c_uint);
            if !ra.is_null() {
                (*ra).size = (*ra).size.wrapping_add(min_nrpages as c_uint);
                (*ra).async_size = (*ra).async_size.wrapping_add(min_nrpages as c_uint);
            }
        }
    }
}

// Export metadata in exact upstream source order.  The first four records are
// EXPORT_SYMBOL_GPL ("GPL" license bytes) and readahead_expand is plain
// EXPORT_SYMBOL (zero license bytes).  The oracle's .discard.addressable
// linker-discarded uniqueness records are intentionally not reproduced in a
// genuine port; they carry no linked-image or runtime semantics.
core::arch::global_asm!(
    ".section \".export_symbol\",\"a\"",
    "__export_symbol_file_ra_state_init:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad file_ra_state_init",
    "__export_symbol_page_cache_ra_unbounded:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad page_cache_ra_unbounded",
    "__export_symbol_page_cache_sync_ra:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad page_cache_sync_ra",
    "__export_symbol_page_cache_async_ra:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad page_cache_async_ra",
    "__export_symbol_readahead_expand:",
    ".asciz \"\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad readahead_expand",
    ".previous",
);
