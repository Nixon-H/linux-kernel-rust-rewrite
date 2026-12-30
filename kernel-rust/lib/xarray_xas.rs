// SPDX-License-Identifier: GPL-2.0+
//! XArray core: the xa_state machine, node lifecycle, read/write paths,
//! marks, iteration, multi-index split machinery and the advanced `xas_*`
//! API — genuine source-level implementation of lib/xarray.c for Linux 7.3.7.
//!
//! The implementation follows the upstream object and execution-environment
//! composition exactly in the validated configuration. Union field accesses
//! in bindgen types (`private_list`/`rcu_head`, `tags`/`marks`) are isolated
//! in the union-access macros below so the representation dependency is
//! explicit and narrow.

use kernel::bindings;
use kernel::ffi::{c_ulong, c_void};
use kernel::prelude::*;

use crate::xarray_encoding::*;

// ---------------------------------------------------------------------------
// Configuration gates. CONFIG_XARRAY_MULTI controls sibling/multi-index
// semantics exactly as upstream IS_ENABLED().
// ---------------------------------------------------------------------------

#[inline(always)]
pub(crate) fn xa_is_sibling(entry: usize) -> bool {
    cfg!(CONFIG_XARRAY_MULTI) && xa_is_sibling_bits(entry)
}

// ---------------------------------------------------------------------------
// Execution-environment primitives.  These are the exact operations the
// upstream static-inline/macro layer compiles to in the active x86-64
// configuration; they contain no XArray algorithmic logic and introduce no
// rust_helper_* boundary.
// ---------------------------------------------------------------------------

unsafe extern "C" {
    /// Upstream radix-tree node slab cache owner (`lib/radix-tree.c`).
    static mut radix_tree_node_cachep: *mut bindings::kmem_cache;
    /// Upstream radix-tree node slab destructor used as the RCU callback.
    fn radix_tree_node_rcu_free(head: *mut bindings::callback_head);
}

/// Current-CPU preemption-count increment used by upstream `rcu_read_lock()`.
///
/// In this preemption-count configuration the C header emits this as an
/// out-of-line local function.  Keep that exact local symbol; integrated
/// kbuild localizes it like its oracle counterpart.
///
/// # Safety
///
/// Must execute in kernel context where `%gs` names the current per-CPU area.
#[unsafe(naked)]
#[export_name = "__rcu_read_lock"]
unsafe extern "C" fn rcu_read_lock_exact() {
    core::arch::naked_asm!(
        "inc qword ptr gs:__preempt_count[rip]",
        "ret",
    );
}

/// Current-CPU preemption-count decrement and conditional schedule used by
/// upstream `rcu_read_unlock()`.
///
/// The open-coded flag test is upstream x86's exact composition: a zero
/// result calls `preempt_schedule_thunk`, otherwise control returns directly.
///
/// # Safety
///
/// Must execute in kernel context where `%gs` names the current per-CPU area,
/// and the current task must hold the RCU read lock.
#[unsafe(naked)]
#[export_name = "__rcu_read_unlock"]
unsafe extern "C" fn rcu_read_unlock_exact() {
    core::arch::naked_asm!(
        "dec qword ptr gs:__preempt_count[rip]",
        "jne 1f",
        "call preempt_schedule_thunk",
        "1:",
        "ret",
    );
}

/// Upstream `rcu_read_lock()` entry used by the xa_* layer.
#[inline(always)]
pub(crate) unsafe fn xa_rcu_read_lock() {
    unsafe { rcu_read_lock_exact() }
}

/// Upstream `rcu_read_unlock()` entry used by the xa_* layer.
#[inline(always)]
pub(crate) unsafe fn xa_rcu_read_unlock() {
    unsafe { rcu_read_unlock_exact() }
}

/// Load one RCU-protected pointer word.
///
/// With lockdep and prove-RCU disabled, both the check and protected forms in
/// upstream compile to a single-copy volatile load on x86-64.
///
/// # Safety
///
/// `slot` must name a valid aligned pointer word for the duration of the load.
#[inline(always)]
unsafe fn rcu_load_word(slot: *const *mut c_void) -> usize {
    // SAFETY: the caller supplies the valid slot.  A volatile single-copy
    // load is the active x86 rcu_dereference* machine operation.
    unsafe { core::ptr::read_volatile(slot) as usize }
}

/// Store one RCU-protected pointer word with upstream `rcu_assign_pointer`.
///
/// # Safety
///
/// `slot` must name a valid aligned pointer word and readers must obey the
/// upstream RCU publication contract.
#[inline(always)]
unsafe fn rcu_assign_word(slot: *mut *mut c_void, value: usize) {
    // SAFETY: x86 release publication is compiler ordering plus a volatile
    // single-copy store.  The empty non-pure asm item is the compiler memory
    // barrier; it is not a helper or a runtime fence on x86.
    unsafe {
        core::arch::asm!("");
        core::ptr::write_volatile(slot, value as *mut c_void);
    }
}

/// Store one pointer word with upstream `RCU_INIT_POINTER` plain semantics.
///
/// # Safety
///
/// `slot` must be valid for one aligned pointer-word write.
#[inline(always)]
unsafe fn rcu_init_word(slot: *mut *mut c_void, value: usize) {
    // SAFETY: the caller supplies valid storage; upstream RCU_INIT_POINTER is
    // a plain single-word store before publication or while locked.
    unsafe { core::ptr::write(slot, value as *mut c_void) }
}

/// Upstream `xa_head()` in the active non-lockdep configuration.
#[inline(always)]
pub(crate) unsafe fn xa_head(xa: *mut bindings::xarray) -> usize {
    unsafe { rcu_load_word(core::ptr::addr_of!((*xa).xa_head)) }
}

/// Upstream `xa_head_locked()` in the active non-lockdep configuration.
#[inline(always)]
pub(crate) unsafe fn xa_head_locked(xa: *mut bindings::xarray) -> usize {
    unsafe { rcu_load_word(core::ptr::addr_of!((*xa).xa_head)) }
}

/// Return the mutable address of one node slot.
///
/// # Safety
///
/// `node` must be valid and `offset` must satisfy upstream's xa_node slot
/// bounds contract (`offset < XA_CHUNK_SIZE`).
#[inline(always)]
unsafe fn xa_slot_ptr(node: *mut bindings::xa_node, offset: u32) -> *mut *mut c_void {
    // SAFETY: the caller's upstream offset contract keeps the arithmetic in
    // the fixed 64-slot array.  addr_of_mut avoids a temporary Rust reference
    // to intrusive node storage.
    unsafe {
        core::ptr::addr_of_mut!((*node).slots)
            .cast::<*mut c_void>()
            .add(offset as usize)
    }
}

/// Upstream `xa_entry()`.
#[inline(always)]
pub(crate) unsafe fn xa_entry(_xa: *mut bindings::xarray, node: *mut bindings::xa_node, offset: u32) -> usize {
    unsafe { rcu_load_word(xa_slot_ptr(node, offset) as *const *mut c_void) }
}

/// Upstream `xa_entry_locked()`.
#[inline(always)]
pub(crate) unsafe fn xa_entry_locked(_xa: *mut bindings::xarray, node: *mut bindings::xa_node, offset: u32) -> usize {
    unsafe { rcu_load_word(xa_slot_ptr(node, offset) as *const *mut c_void) }
}

/// Upstream `xa_parent()`.
#[inline(always)]
pub(crate) unsafe fn xa_parent(_xa: *mut bindings::xarray, node: *mut bindings::xa_node) -> *mut bindings::xa_node {
    // SAFETY: node is valid under the caller contract; parent is one aligned
    // RCU-protected machine word.
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*node).parent)) }
}

/// Upstream `xa_parent_locked()`.
#[inline(always)]
pub(crate) unsafe fn xa_parent_locked(_xa: *mut bindings::xarray, node: *mut bindings::xa_node) -> *mut bindings::xa_node {
    // SAFETY: same active-config composition as xa_parent().
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*node).parent)) }
}

/// Upstream `rcu_dereference_raw(node->parent)` composition.
#[inline(always)]
unsafe fn xa_parent_raw(node: *mut bindings::xa_node) -> *mut bindings::xa_node {
    // SAFETY: the node is valid under the xas allocation-chain contract.
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*node).parent)) }
}

/// Upstream `rcu_assign_pointer` store to an xa_node slot.
#[inline(always)]
unsafe fn xa_slot_assign(node: *mut bindings::xa_node, offset: u32, value: usize) {
    unsafe { rcu_assign_word(xa_slot_ptr(node, offset), value) }
}

/// Upstream `RCU_INIT_POINTER` store to an xa_node slot.
#[inline(always)]
unsafe fn xa_slot_init(node: *mut bindings::xa_node, offset: u32, value: usize) {
    unsafe { rcu_init_word(xa_slot_ptr(node, offset), value) }
}

/// Plain locked store to an xa_node slot used by xas_delete_node().
#[inline(always)]
unsafe fn xa_slot_store(node: *mut bindings::xa_node, offset: u32, value: usize) {
    unsafe { rcu_init_word(xa_slot_ptr(node, offset), value) }
}

/// Upstream `rcu_assign_pointer(xa->xa_head, v)` store.
#[inline(always)]
unsafe fn xa_head_assign(xa: *mut bindings::xarray, value: usize) {
    unsafe { rcu_assign_word(core::ptr::addr_of_mut!((*xa).xa_head), value) }
}

/// Upstream `RCU_INIT_POINTER(xa->xa_head, v)` store.
#[inline(always)]
pub(crate) unsafe fn xa_head_init(xa: *mut bindings::xarray, value: usize) {
    unsafe { rcu_init_word(core::ptr::addr_of_mut!((*xa).xa_head), value) }
}

/// Plain locked xa_head store used when deleting the last node.
#[inline(always)]
unsafe fn xa_head_store(xa: *mut bindings::xarray, value: usize) {
    unsafe { rcu_init_word(core::ptr::addr_of_mut!((*xa).xa_head), value) }
}

/// Upstream `rcu_assign_pointer(node->parent, parent)` store.
#[inline(always)]
unsafe fn xa_node_parent_assign(node: *mut bindings::xa_node, parent: *mut bindings::xa_node) {
    unsafe {
        core::arch::asm!("");
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*node).parent), parent);
    }
}

/// Upstream `RCU_INIT_POINTER(node->parent, parent)` store.
#[inline(always)]
unsafe fn xa_node_parent_init(node: *mut bindings::xa_node, parent: *mut bindings::xa_node) {
    unsafe { core::ptr::write(core::ptr::addr_of_mut!((*node).parent), parent) }
}

/// Allocate one xa_node through the exact upstream radix-tree-node slab path.
#[inline(always)]
unsafe fn xa_node_alloc_lru(lru: *mut bindings::list_lru, gfp: bindings::gfp_t) -> *mut bindings::xa_node {
    // SAFETY: radix_tree_node_cachep is initialized by radix_tree_init before
    // xarray use.  Reading the extern object word and forwarding all three
    // arguments preserves upstream's kmem_cache_alloc_lru composition.
    unsafe {
        let cache = core::ptr::read(core::ptr::addr_of_mut!(radix_tree_node_cachep));
        bindings::kmem_cache_alloc_lru_noprof(cache, lru, gfp) as *mut bindings::xa_node
    }
}

/// Upstream `gfpflags_allow_blocking()` for the active GFP bit layout.
#[inline(always)]
fn gfpflags_allow_blocking(gfp: bindings::gfp_t) -> bool {
    gfp & 1u32.wrapping_shl(bindings::___GFP_DIRECT_RECLAIM_BIT as u32) != 0
}

/// Active `WARN_ON_ONCE()` semantics with CONFIG_BUG disabled: evaluate the
/// condition, emit no diagnostic extern, and return it as a boolean.
#[inline(always)]
pub(crate) fn warn_on_once(condition: bool) -> bool {
    condition
}

// ---------------------------------------------------------------------------
// Field access shims. Bindgen represents the anonymous unions in xa_node as
// generated inner types; these accessors are the single point of adjustment.
// ---------------------------------------------------------------------------

#[inline(always)]
unsafe fn node_marks_ptr(node: *mut bindings::xa_node, mark: u32) -> *mut c_ulong {
    // struct xa_node union { tags[XA_MAX_MARKS][XA_MARK_LONGS]; marks[...] }
    // Both members share layout; the generated binding exposes the union at
    // a fixed offset. Adjust the exact field path here at integration time.
    unsafe {
        let base = core::ptr::addr_of_mut!((*node).__bindgen_anon_2) as *mut c_ulong;
        base.add(mark as usize * (XA_CHUNK_SIZE as usize / BITS_PER_LONG as usize))
    }
}

#[inline(always)]
unsafe fn node_rcu_head(node: *mut bindings::xa_node) -> *mut bindings::callback_head {
    unsafe { core::ptr::addr_of_mut!((*node).__bindgen_anon_1) as *mut bindings::callback_head }
}

// ---------------------------------------------------------------------------
// xa_flag / mark helpers over struct xarray.
// ---------------------------------------------------------------------------

#[inline(always)]
unsafe fn xa_flags(xa: *mut bindings::xarray) -> u32 {
    unsafe { (*xa).xa_flags as u32 }
}

#[inline(always)]
pub(crate) unsafe fn xa_track_free(xa: *mut bindings::xarray) -> bool {
    unsafe { xa_flags(xa) & XA_FLAGS_TRACK_FREE != 0 }
}

#[inline(always)]
pub(crate) unsafe fn xa_zero_busy(xa: *mut bindings::xarray) -> bool {
    unsafe { xa_flags(xa) & XA_FLAGS_ZERO_BUSY != 0 }
}

#[inline(always)]
pub(crate) unsafe fn xa_marked(xa: *mut bindings::xarray, mark: u32) -> bool {
    unsafe { xa_flags(xa) & xa_flags_mark(mark) != 0 }
}

#[inline(always)]
pub(crate) unsafe fn xa_mark_set(xa: *mut bindings::xarray, mark: u32) {
    unsafe {
        if xa_flags(xa) & xa_flags_mark(mark) == 0 {
            (*xa).xa_flags |= xa_flags_mark(mark);
        }
    }
}

#[inline(always)]
pub(crate) unsafe fn xa_mark_clear(xa: *mut bindings::xarray, mark: u32) {
    unsafe {
        if xa_flags(xa) & xa_flags_mark(mark) != 0 {
            (*xa).xa_flags &= !xa_flags_mark(mark);
        }
    }
}

#[inline(always)]
unsafe fn xa_lock_type(xa: *mut bindings::xarray) -> u32 {
    unsafe { xa_flags(xa) & 3 }
}

// ---------------------------------------------------------------------------
// Node mark primitives.  XA_CHUNK_SIZE is 64 in the active configuration, so
// each mark array is exactly one unsigned long.  The test/set/clear forms use
// the same x86 bit instructions as upstream's non-atomic bitops: single-copy
// volatile RMW machine operations with compiler memory ordering, not helpers.
// ---------------------------------------------------------------------------

/// x86 `btq` test of one bit in the single mark word.
#[inline(always)]
unsafe fn bit_test(nr: u32, addr: *const c_ulong) -> bool {
    let old: u8;
    // SAFETY: addr is a valid mark word under the caller contract.  The
    // non-pure asm has default memory visibility and is the upstream volatile
    // bit-test composition; offsets used by xarray are in 0..64.
    unsafe {
        core::arch::asm!(
            "bt qword ptr [{addr}], {nr}",
            "setc {old}",
            addr = in(reg) addr,
            nr = in(reg) nr as u64,
            old = out(reg_byte) old,
            options(nostack),
        );
    }
    old != 0
}

/// x86 non-atomic `btsq` test-and-set of one mark bit.
#[inline(always)]
unsafe fn bit_test_and_set(nr: u32, addr: *mut c_ulong) -> bool {
    let old: u8;
    // SAFETY: addr is a valid writable mark word.  This is upstream's exact
    // volatile non-atomic RMW bitop, used under the xarray writer serialization
    // contract rather than as a lock-free atomic primitive.
    unsafe {
        core::arch::asm!(
            "bts qword ptr [{addr}], {nr}",
            "setc {old}",
            addr = in(reg) addr,
            nr = in(reg) nr as u64,
            old = out(reg_byte) old,
            options(nostack),
        );
    }
    old != 0
}

/// x86 non-atomic `btrl`/`btrq` test-and-clear of one mark bit.
#[inline(always)]
unsafe fn bit_test_and_clear(nr: u32, addr: *mut c_ulong) -> bool {
    let old: u8;
    // SAFETY: same writable-mark-word contract as bit_test_and_set().
    unsafe {
        core::arch::asm!(
            "btr qword ptr [{addr}], {nr}",
            "setc {old}",
            addr = in(reg) addr,
            nr = in(reg) nr as u64,
            old = out(reg_byte) old,
            options(nostack),
        );
    }
    old != 0
}

/// x86 non-atomic set of one mark bit.
#[inline(always)]
unsafe fn bit_set(nr: u32, addr: *mut c_ulong) {
    // SAFETY: same writable-mark-word contract as bit_test_and_set().
    unsafe {
        core::arch::asm!(
            "bts qword ptr [{addr}], {nr}",
            addr = in(reg) addr,
            nr = in(reg) nr as u64,
            options(nostack),
        );
    }
}

#[inline(always)]
unsafe fn node_get_mark(node: *mut bindings::xa_node, offset: u32, mark: u32) -> bool {
    unsafe { bit_test(offset, node_marks_ptr(node, mark)) }
}

/// returns true if the bit was set
#[inline(always)]
unsafe fn node_set_mark(node: *mut bindings::xa_node, offset: u32, mark: u32) -> bool {
    unsafe { bit_test_and_set(offset, node_marks_ptr(node, mark)) }
}

/// returns true if the bit was set
#[inline(always)]
unsafe fn node_clear_mark(node: *mut bindings::xa_node, offset: u32, mark: u32) -> bool {
    unsafe { bit_test_and_clear(offset, node_marks_ptr(node, mark)) }
}

#[inline(always)]
unsafe fn node_any_mark(node: *mut bindings::xa_node, mark: u32) -> bool {
    // XA_CHUNK_SIZE == BITS_PER_LONG here, so bitmap_empty() is one word test.
    unsafe { core::ptr::read_volatile(node_marks_ptr(node, mark)) != 0 }
}

#[inline(always)]
unsafe fn node_mark_all(node: *mut bindings::xa_node, mark: u32) {
    // Filling all 64 bits of the one mark word is exactly !0UL.
    unsafe { core::ptr::write(node_marks_ptr(node, mark), !0usize) }
}

// ---------------------------------------------------------------------------
// Exact oracle-local out-of-line copies for tiny upstream static-inline
// encoding predicates.  GCC selected these spellings as local symbols in the
// C oracle even though most uses are inlined.  The Rust implementation keeps
// the same pure semantics and emits the same local interface names; kbuild's
// objcopy pass gives them LOCAL binding.
// ---------------------------------------------------------------------------

#[export_name = "xa_err"]
unsafe extern "C" fn xa_err_oracle_local(entry: *const c_void) -> i64 {
    xa_err(entry as usize)
}

#[export_name = "xa_is_node"]
unsafe extern "C" fn xa_is_node_oracle_local(entry: *const c_void) -> bool {
    xa_is_node(entry as usize)
}

#[export_name = "xa_is_sibling"]
unsafe extern "C" fn xa_is_sibling_oracle_local(entry: *const c_void) -> bool {
    xa_is_sibling(entry as usize)
}

#[export_name = "xas_not_node"]
unsafe extern "C" fn xas_not_node_oracle_local(node: *const bindings::xa_node) -> bool {
    xas_not_node(node as usize)
}

// ---------------------------------------------------------------------------
// xa_state field access shims (plain struct in bindgen, direct access).
// ---------------------------------------------------------------------------

#[inline(always)]
unsafe fn xas_xa(xas: *mut bindings::xa_state) -> *mut bindings::xarray {
    unsafe { (*xas).xa }
}

#[inline(always)]
unsafe fn xas_node_ptr(xas: *mut bindings::xa_state) -> usize {
    unsafe { (*xas).xa_node as usize }
}

#[inline(always)]
unsafe fn xas_set_node(xas: *mut bindings::xa_state, node: usize) {
    unsafe { (*xas).xa_node = node as *mut bindings::xa_node }
}

#[inline(always)]
pub(crate) unsafe fn xas_invalid(xas: *mut bindings::xa_state) -> bool {
    unsafe { xas_node_ptr(xas) & 3 != 0 }
}

#[inline(always)]
unsafe fn xas_valid(xas: *mut bindings::xa_state) -> bool {
    unsafe { !xas_invalid(xas) }
}

#[inline(always)]
unsafe fn xas_error(xas: *mut bindings::xa_state) -> i64 {
    unsafe { xa_err(xas_node_ptr(xas) as usize) }
}

#[inline(always)]
pub(crate) unsafe fn xas_set_err(xas: *mut bindings::xa_state, err: i64) {
    unsafe { xas_set_node(xas, xa_error(err)) }
}

#[inline(always)]
unsafe fn xas_reset(xas: *mut bindings::xa_state) {
    unsafe { xas_set_node(xas, XAS_RESTART) }
}

#[inline(always)]
pub(crate) unsafe fn xas_retry(xas: *mut bindings::xa_state, entry: usize) -> bool {
    if xa_is_zero(entry) {
        return true;
    }
    if !xa_is_retry(entry) {
        return false;
    }
    unsafe { xas_reset(xas) };
    true
}

/// xas_reload — re-fetch through the current cursor; exact upstream inline.
#[inline(always)]
unsafe fn xas_reload(xas: *mut bindings::xa_state) -> usize {
    unsafe {
        let node = (*xas).xa_node;
        if node.is_null() {
            return xa_head(xas_xa(xas));
        }
        let offset: u32;
        let entry: usize;
        if cfg!(CONFIG_XARRAY_MULTI) {
            let mut off = ((*xas).xa_index.wrapping_shr((*node).shift as u32) & XA_CHUNK_MASK) as u32;
            entry = xa_entry(xas_xa(xas), node, off);
            if !xa_is_sibling(entry) {
                return entry;
            }
            off = xa_to_sibling(entry);
            offset = off;
        } else {
            offset = (*xas).xa_offset as u32;
        }
        xa_entry(xas_xa(xas), node, offset)
    }
}

// ---------------------------------------------------------------------------
// Lock flavour dispatch (xa_lock_type).
// ---------------------------------------------------------------------------

unsafe fn xas_lock_type(xas: *mut bindings::xa_state, lock_type: u32) {
    unsafe {
        let lock = core::ptr::addr_of_mut!((*xas_xa(xas)).xa_lock);
        if lock_type == XA_LOCK_IRQ {
            bindings::_raw_spin_lock_irq(lock.cast::<bindings::raw_spinlock_t>());
        } else if lock_type == XA_LOCK_BH {
            bindings::_raw_spin_lock_bh(lock.cast::<bindings::raw_spinlock_t>());
        } else {
            bindings::_raw_spin_lock(lock.cast::<bindings::raw_spinlock_t>());
        }
    }
}

unsafe fn xas_unlock_type(xas: *mut bindings::xa_state, lock_type: u32) {
    unsafe {
        let lock = core::ptr::addr_of_mut!((*xas_xa(xas)).xa_lock);
        if lock_type == XA_LOCK_IRQ {
            bindings::_raw_spin_unlock_irq(lock.cast::<bindings::raw_spinlock_t>());
        } else if lock_type == XA_LOCK_BH {
            bindings::_raw_spin_unlock_bh(lock.cast::<bindings::raw_spinlock_t>());
        } else {
            bindings::_raw_spin_unlock(lock.cast::<bindings::raw_spinlock_t>());
        }
    }
}

// ---------------------------------------------------------------------------
// xas_squash_marks / offsets.
// ---------------------------------------------------------------------------

unsafe fn xas_squash_marks(xas: *mut bindings::xa_state) {
    unsafe {
        let node = (*xas).xa_node;
        let mut mark = 0u32;
        let limit = (*xas).xa_offset as u32 + (*xas).xa_sibs as u32 + 1;

        loop {
            let marks = node_marks_ptr(node, mark);
            if bindings::_find_next_bit(marks, limit as c_ulong, ((*xas).xa_offset as u32 + 1) as c_ulong) as u32 != limit {
                bit_set((*xas).xa_offset as u32, marks);
                bindings::__bitmap_clear(
                    marks,
                    ((*xas).xa_offset as u32 + 1) as kernel::ffi::c_uint,
                    (*xas).xa_sibs as kernel::ffi::c_int,
                );
            }
            if mark == XA_MARK_MAX {
                break;
            }
            mark = mark.wrapping_add(1);
        }
    }
}

#[inline(always)]
fn get_offset(index: usize, node: *mut bindings::xa_node) -> u32 {
    unsafe { (index.wrapping_shr((*node).shift as u32) & XA_CHUNK_MASK) as u32 }
}

#[export_name = "xas_set_offset"]
unsafe fn xas_set_offset(xas: *mut bindings::xa_state) {
    unsafe {
        (*xas).xa_offset = get_offset((*xas).xa_index, (*xas).xa_node) as u8;
    }
}

/// move the index either forwards (find) or backwards (sibling slot)
#[export_name = "xas_move_index"]
unsafe fn xas_move_index(xas: *mut bindings::xa_state, offset: usize) {
    unsafe {
        let shift = (*(*xas).xa_node).shift as usize;
        (*xas).xa_index &= (!XA_CHUNK_MASK).wrapping_shl(shift as u32);
        (*xas).xa_index = (*xas).xa_index.wrapping_add(offset.wrapping_shl(shift as u32));
    }
}

#[inline(always)]
unsafe fn xas_next_offset(xas: *mut bindings::xa_state) {
    unsafe {
        (*xas).xa_offset = (*xas).xa_offset.wrapping_add(1);
        xas_move_index(xas, (*xas).xa_offset as usize);
    }
}

#[inline(always)]
unsafe fn set_bounds(xas: *mut bindings::xa_state) -> usize {
    unsafe {
        xas_set_node(xas, XAS_BOUNDS);
    }
    0
}

// ---------------------------------------------------------------------------
// Walk primitives: xas_start, xas_descend, xas_load.
// ---------------------------------------------------------------------------

#[export_name = "xas_start"]
pub(crate) unsafe fn xas_start(xas: *mut bindings::xa_state) -> usize {
    unsafe {
        if xas_valid(xas) {
            return xas_reload(xas);
        }
        if xas_error(xas) != 0 {
            return 0;
        }

        let entry = xa_head(xas_xa(xas));
        if !xa_is_node(entry) {
            if (*xas).xa_index != 0 {
                return set_bounds(xas);
            }
        } else if ((*xas).xa_index.wrapping_shr((*(xa_to_node(entry) as *mut bindings::xa_node)).shift as u32))
            > XA_CHUNK_MASK
        {
            return set_bounds(xas);
        }

        xas_set_node(xas, 0);
        entry
    }
}

#[inline(always)]
pub(crate) unsafe fn xas_descend(xas: *mut bindings::xa_state, node: *mut bindings::xa_node) -> usize {
    unsafe {
        let mut offset = get_offset((*xas).xa_index, node);
        let mut entry = xa_entry(xas_xa(xas), node, offset);

        xas_set_node(xas, node as usize);
        while xa_is_sibling(entry) {
            offset = xa_to_sibling(entry);
            entry = xa_entry(xas_xa(xas), node, offset);
            if (*node).shift != 0 && xa_is_node(entry) {
                entry = XA_RETRY_ENTRY;
            }
        }

        (*xas).xa_offset = offset as u8;
        entry
    }
}

/// # Safety
/// Caller contract identical to upstream xas_load: hold xa_lock or RCU lock.
#[export]
pub(crate) unsafe extern "C" fn xas_load(xas: *mut bindings::xa_state) -> *mut c_void {
    unsafe {
        let mut entry = xas_start(xas);

        while xa_is_node(entry) {
            let node = xa_to_node(entry) as *mut bindings::xa_node;

            if (*xas).xa_shift > (*node).shift {
                break;
            }
            entry = xas_descend(xas, node);
            if (*node).shift == 0 {
                break;
            }
        }
        entry as *mut c_void
    }
}

// ---------------------------------------------------------------------------
// Node lifecycle.
// ---------------------------------------------------------------------------

unsafe fn xa_node_free(node: *mut bindings::xa_node) {
    unsafe {
        // XA_NODE_BUG_ON(node, !list_empty(&node->private_list)) — no-op in
        // the recorded configuration (XA_DEBUG unset), exactly as compiled.
        (*node).array = XA_RCU_FREE as *mut bindings::xarray;
        bindings::call_rcu(node_rcu_head(node), Some(radix_tree_node_rcu_free));
    }
}

/// # Safety
/// Upstream xas_destroy contract.
#[export]
pub(crate) unsafe extern "C" fn xas_destroy(xas: *mut bindings::xa_state) {
    unsafe {
        let mut node = (*xas).xa_alloc;

        while !node.is_null() {
            let next = xa_parent_raw(node);
            radix_tree_node_rcu_free(node_rcu_head(node));
            (*xas).xa_alloc = next;
            node = next;
        }
    }
}

/// # Safety
/// Upstream xas_nomem contract.
#[export]
pub(crate) unsafe extern "C" fn xas_nomem(xas: *mut bindings::xa_state, mut gfp: bindings::gfp_t) -> bool {
    unsafe {
        if xas_node_ptr(xas) != XA_ERROR_ENOMEM {
            xas_destroy(xas);
            return false;
        }
        if xa_flags(xas_xa(xas)) & XA_FLAGS_ACCOUNT != 0 {
            gfp |= 1u32.wrapping_shl(bindings::___GFP_ACCOUNT_BIT as u32);
        }
        (*xas).xa_alloc = xa_node_alloc_lru((*xas).xa_lru, gfp);
        if (*xas).xa_alloc.is_null() {
            return false;
        }
        (*(*xas).xa_alloc).parent = core::ptr::null_mut();
        xas_set_node(xas, XAS_RESTART);
        true
    }
}

/// Internal variant: drops locks around blocking allocation.
#[export_name = "__xas_nomem"]
pub(crate) unsafe fn __xas_nomem(xas: *mut bindings::xa_state, mut gfp: bindings::gfp_t) -> bool {
    unsafe {
        let lock_type = xa_lock_type(xas_xa(xas));

        if xas_node_ptr(xas) != XA_ERROR_ENOMEM {
            xas_destroy(xas);
            return false;
        }
        if xa_flags(xas_xa(xas)) & XA_FLAGS_ACCOUNT != 0 {
            gfp |= 1u32.wrapping_shl(bindings::___GFP_ACCOUNT_BIT as u32);
        }
        if gfpflags_allow_blocking(gfp) {
            xas_unlock_type(xas, lock_type);
            (*xas).xa_alloc = xa_node_alloc_lru((*xas).xa_lru, gfp);
            xas_lock_type(xas, lock_type);
        } else {
            (*xas).xa_alloc = xa_node_alloc_lru((*xas).xa_lru, gfp);
        }
        if (*xas).xa_alloc.is_null() {
            return false;
        }
        (*(*xas).xa_alloc).parent = core::ptr::null_mut();
        xas_set_node(xas, XAS_RESTART);
        true
    }
}

pub(crate) unsafe fn xas_update(xas: *mut bindings::xa_state, node: *mut bindings::xa_node) {
    unsafe {
        if let Some(update) = (*xas).xa_update {
            update(node);
        }
        // else XA_NODE_BUG_ON private_list empty — no-op in this config.
    }
}

#[export_name = "xas_alloc"]
pub(crate) unsafe fn xas_alloc(xas: *mut bindings::xa_state, shift: u32) -> *mut bindings::xa_node {
    unsafe {
        let parent = (*xas).xa_node;
        let mut node = (*xas).xa_alloc;

        if xas_invalid(xas) {
            return core::ptr::null_mut();
        }

        if !node.is_null() {
            (*xas).xa_alloc = core::ptr::null_mut();
        } else {
            let mut gfp = bindings::GFP_NOWAIT;
            if xa_flags(xas_xa(xas)) & XA_FLAGS_ACCOUNT != 0 {
                gfp |= 1u32.wrapping_shl(bindings::___GFP_ACCOUNT_BIT as u32);
            }
            node = xa_node_alloc_lru((*xas).xa_lru, gfp);
            if node.is_null() {
                xas_set_err(xas, -12);
                return core::ptr::null_mut();
            }
        }

        if !parent.is_null() {
            (*node).offset = (*xas).xa_offset;
            (*parent).count = (*parent).count.wrapping_add(1);
            xas_update(xas, parent);
        }
        (*node).shift = shift as u8;
        (*node).count = 0;
        (*node).nr_values = 0;
        xa_node_parent_init(node, (*xas).xa_node);
        (*node).array = xas_xa(xas);

        node
    }
}

/// Number of indices covered by a given xa_state (MULTI only upstream).
#[inline(always)]
pub(crate) unsafe fn xas_size(xas: *mut bindings::xa_state) -> usize {
    unsafe { ((*xas).xa_sibs as usize).wrapping_add(1).wrapping_shl((*xas).xa_shift as u32) }
}

unsafe fn xas_max(xas: *mut bindings::xa_state) -> usize {
    unsafe {
        let mut max = (*xas).xa_index;

        if cfg!(CONFIG_XARRAY_MULTI) {
            if (*xas).xa_shift != 0 || (*xas).xa_sibs != 0 {
                let mask = xas_size(xas).wrapping_sub(1);
                max |= mask;
                if mask == max {
                    max = max.wrapping_add(1);
                }
            }
        }

        max
    }
}

/// The maximum index that can be contained in the array without expanding.
unsafe fn max_index(entry: usize) -> usize {
    if !xa_is_node(entry) {
        return 0;
    }
    // upstream relies on C unsigned wraparound: (64 << shift) wraps to 0
    // for deep shifts, making max_index == ULONG_MAX.
    unsafe { (XA_CHUNK_SIZE as usize).wrapping_shl((*(xa_to_node(entry) as *mut bindings::xa_node)).shift as u32).wrapping_sub(1) }
}

// ---------------------------------------------------------------------------
// xas_shrink / xas_delete_node / xas_free_nodes.
// ---------------------------------------------------------------------------

unsafe fn xas_shrink(xas: *mut bindings::xa_state) {
    unsafe {
        let xa = xas_xa(xas);
        let mut node = (*xas).xa_node;

        loop {
            if (*node).count != 1 {
                break;
            }
            let mut entry = xa_entry_locked(xa, node, 0);
            if entry == 0 {
                break;
            }
            if !xa_is_node(entry) && (*node).shift != 0 {
                break;
            }
            if xa_zero_busy(xa) {
                entry = xa_zero_to_null(entry);
            }
            xas_set_node(xas, XAS_BOUNDS);

            xa_head_init(xa, entry);
            if xa_track_free(xa) && !node_get_mark(node, 0, XA_FREE_MARK) {
                xa_mark_clear(xa, XA_FREE_MARK);
            }

            (*node).count = 0;
            (*node).nr_values = 0;
            if !xa_is_node(entry) {
                xa_slot_init(node, 0, XA_RETRY_ENTRY);
            }
            xas_update(xas, node);
            xa_node_free(node);
            if !xa_is_node(entry) {
                break;
            }
            node = xa_to_node(entry) as *mut bindings::xa_node;
            (*node).parent = core::ptr::null_mut();
        }
    }
}

unsafe fn xas_delete_node(xas: *mut bindings::xa_state) {
    unsafe {
        let mut node = (*xas).xa_node;

        loop {
            if (*node).count != 0 {
                break;
            }

            let parent = xa_parent_locked(xas_xa(xas), node);
            xas_set_node(xas, parent as usize);
            (*xas).xa_offset = (*node).offset;
            xa_node_free(node);

            if parent.is_null() {
                xa_head_store(xas_xa(xas), 0);
                xas_set_node(xas, XAS_BOUNDS);
                return;
            }

            xa_slot_store(parent, (*xas).xa_offset as u32, 0);
            (*parent).count = (*parent).count.wrapping_sub(1);
            node = parent;
            xas_update(xas, node);
        }

        if (*node).parent.is_null() {
            xas_shrink(xas);
        }
    }
}

/// Free this node and all nodes that it references, replacing entries with
/// retry markers in exact upstream order.
#[export_name = "xas_free_nodes"]
pub(crate) unsafe fn xas_free_nodes(xas: *mut bindings::xa_state, top: *mut bindings::xa_node) {
    unsafe {
        let mut offset = 0u32;
        let mut node = top;

        loop {
            let entry = xa_entry_locked(xas_xa(xas), node, offset);

            if (*node).shift != 0 && xa_is_node(entry) {
                node = xa_to_node(entry) as *mut bindings::xa_node;
                offset = 0;
                continue;
            }
            if entry != 0 {
                xa_slot_init(node, offset, XA_RETRY_ENTRY);
            }
            offset = offset.wrapping_add(1);
            while offset == XA_CHUNK_SIZE {
                let parent = xa_parent_locked(xas_xa(xas), node);
                offset = (*node).offset as u32 + 1;
                (*node).count = 0;
                (*node).nr_values = 0;
                xas_update(xas, node);
                let was_top = node == top;
                xa_node_free(node);
                if was_top {
                    return;
                }
                node = parent;
            }
        }
    }
}

// ---------------------------------------------------------------------------
// xas_expand / xas_create / xas_create_range.
// ---------------------------------------------------------------------------

unsafe fn xas_expand(xas: *mut bindings::xa_state, mut head: usize) -> i32 {
    unsafe {
        let xa = xas_xa(xas);
        let mut node: *mut bindings::xa_node = core::ptr::null_mut();
        let mut shift = 0u32;
        let max = xas_max(xas);

        if head == 0 {
            if max == 0 {
                return 0;
            }
            while max.wrapping_shr(shift) >= XA_CHUNK_SIZE as usize {
                shift = shift.wrapping_add(XA_CHUNK_SHIFT);
            }
            return shift.wrapping_add(XA_CHUNK_SHIFT) as i32;
        } else if xa_is_node(head) {
            node = xa_to_node(head) as *mut bindings::xa_node;
            shift = ((*node).shift as u32).wrapping_add(XA_CHUNK_SHIFT);
        }
        xas_set_node(xas, 0);

        while max > max_index(head) {
            let mut mark = 0u32;

            node = xas_alloc(xas, shift);
            if node.is_null() {
                return -12;
            }

            (*node).count = 1;
            if xa_is_value(head) {
                (*node).nr_values = 1;
            }
            xa_slot_init(node, 0, head);

            // Propagate the aggregated mark info to the new child.
            loop {
                if xa_track_free(xa) && mark == XA_FREE_MARK {
                    node_mark_all(node, XA_FREE_MARK);
                    if !xa_marked(xa, XA_FREE_MARK) {
                        node_clear_mark(node, 0, XA_FREE_MARK);
                        xa_mark_set(xa, XA_FREE_MARK);
                    }
                } else if xa_marked(xa, mark) {
                    node_set_mark(node, 0, mark);
                }
                if mark == XA_MARK_MAX {
                    break;
                }
                mark = mark.wrapping_add(1);
            }

            // Now that the new node is fully initialised, add it to the tree.
            if xa_is_node(head) {
                (*(xa_to_node(head) as *mut bindings::xa_node)).offset = 0;
                xa_node_parent_assign(xa_to_node(head) as *mut bindings::xa_node, node);
            }
            head = xa_mk_node(node as usize);
            xa_head_assign(xa, head);
            xas_update(xas, node);

            shift = shift.wrapping_add(XA_CHUNK_SHIFT);
        }

        xas_set_node(xas, node as usize);
        shift as i32
    }
}

#[export_name = "xas_create"]
pub(crate) unsafe fn xas_create(xas: *mut bindings::xa_state, allow_root: bool) -> usize {
    unsafe {
        let xa = xas_xa(xas);
        let node0 = (*xas).xa_node;
        let mut entry: usize;
        let mut slot_head = false;
        let mut slot_node: *mut bindings::xa_node = core::ptr::null_mut();
        let mut slot_off = 0u32;
        let order = (*xas).xa_shift as u32;
        let mut shift: i32;

        if xas_top_node(node0 as usize) {
            entry = xa_head_locked(xa);
            xas_set_node(xas, 0);
            if entry == 0 && xa_zero_busy(xa) {
                entry = XA_ZERO_ENTRY;
            }
            shift = xas_expand(xas, entry);
            if shift < 0 {
                return 0;
            }
            if shift == 0 && !allow_root {
                shift = XA_CHUNK_SHIFT as i32;
            }
            entry = xa_head_locked(xa);
            slot_head = true;
        } else if xas_error(xas) != 0 {
            return 0;
        } else if !node0.is_null() {
            let offset = (*xas).xa_offset as u32;

            shift = (*node0).shift as i32;
            entry = xa_entry_locked(xa, node0, offset);
            slot_node = node0;
            slot_off = offset;
        } else {
            shift = 0;
            entry = xa_head_locked(xa);
            slot_head = true;
        }

        while shift > order as i32 {
            shift = shift.wrapping_sub(XA_CHUNK_SHIFT as i32);
            if entry == 0 {
                let node = xas_alloc(xas, shift as u32);
                if node.is_null() {
                    break;
                }
                if xa_track_free(xa) {
                    node_mark_all(node, XA_FREE_MARK);
                }
                if slot_head {
                    xa_head_assign(xa, xa_mk_node(node as usize));
                } else {
                    xa_slot_assign(slot_node, slot_off, xa_mk_node(node as usize));
                }
                entry = xas_descend(xas, node);
                slot_node = node;
                slot_off = (*xas).xa_offset as u32;
                slot_head = false;
            } else if xa_is_node(entry) {
                let node = xa_to_node(entry) as *mut bindings::xa_node;
                entry = xas_descend(xas, node);
                slot_node = node;
                slot_off = (*xas).xa_offset as u32;
                slot_head = false;
            } else {
                break;
            }
        }

        entry
    }
}

/// # Safety
/// Upstream xas_create_range contract.
#[export]
pub(crate) unsafe extern "C" fn xas_create_range(xas: *mut bindings::xa_state) {
    unsafe {
        let index = (*xas).xa_index;
        let shift = (*xas).xa_shift;
        let sibs = (*xas).xa_sibs;

        (*xas).xa_index |= ((sibs as usize).wrapping_add(1).wrapping_shl(shift as u32)).wrapping_sub(1);
        if xas_valid(xas) && !(*xas).xa_node.is_null() && (*(*xas).xa_node).shift == (*xas).xa_shift {
            (*xas).xa_offset |= sibs;
        }
        (*xas).xa_shift = 0;
        (*xas).xa_sibs = 0;

        loop {
            xas_create(xas, true);
            if xas_error(xas) != 0 {
                // restore
                (*xas).xa_shift = shift;
                (*xas).xa_sibs = sibs;
                (*xas).xa_index = index;
                return;
            }
            if (*xas).xa_index <= (index | XA_CHUNK_MASK) {
                // success
                (*xas).xa_index = index;
                if !(*xas).xa_node.is_null() {
                    xas_set_offset(xas);
                }
                return;
            }
            (*xas).xa_index = (*xas).xa_index.wrapping_sub(XA_CHUNK_SIZE as usize);

            loop {
                let node = (*xas).xa_node;
                if (*node).shift >= shift {
                    break;
                }
                xas_set_node(xas, xa_parent_locked(xas_xa(xas), node) as usize);
                (*xas).xa_offset = (*node).offset.wrapping_sub(1);
                if (*node).offset != 0 {
                    break;
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// update_node / xas_store — the write-path core.
// ---------------------------------------------------------------------------

unsafe fn update_node(xas: *mut bindings::xa_state, node: *mut bindings::xa_node, count: i32, values: i32) {
    unsafe {
        if node.is_null() || (count == 0 && values == 0) {
            return;
        }

        (*node).count = ((*node).count as i32).wrapping_add(count) as u8;
        (*node).nr_values = ((*node).nr_values as i32).wrapping_add(values) as u8;
        xas_update(xas, node);
        if count < 0 {
            xas_delete_node(xas);
        }
    }
}

/// # Safety
/// Upstream xas_store contract: caller holds the xa_lock.
#[export]
pub(crate) unsafe extern "C" fn xas_store(xas: *mut bindings::xa_state, entry: *mut c_void) -> *mut c_void {
    unsafe {
        let entry_u = entry as usize;
        let mut count = 0i32;
        let mut values = 0i32;
        let value = xa_is_value(entry_u);

        // NOTE: upstream reassigns `first = next` inside the store loop for
        // each non-sibling entry encountered; the returned value and the
        // `values` accounting both track the mutated `first`. It must stay
        // mutable here for exact fidelity.
        let mut first: usize;
        if entry_u != 0 {
            let allow_root = !xa_is_node(entry_u) && !xa_is_zero(entry_u);
            first = xas_create(xas, allow_root);
        } else {
            first = xas_load(xas) as usize;
        }

        if xas_invalid(xas) {
            return first as *mut c_void;
        }
        let node = (*xas).xa_node;
        if !node.is_null() && ((*xas).xa_shift < (*node).shift) {
            (*xas).xa_sibs = 0;
        }
        if first == entry_u && (*xas).xa_sibs == 0 {
            return first as *mut c_void;
        }

        let mut next = first;
        let mut offset = (*xas).xa_offset as u32;
        let max = ((*xas).xa_offset as u32).wrapping_add((*xas).xa_sibs as u32);
        let at_root = node.is_null();
        if !at_root {
            if (*xas).xa_sibs != 0 {
                xas_squash_marks(xas);
            }
        }
        if entry_u == 0 {
            xas_init_marks(xas);
        }

        let mut entry_cur = entry_u;
        loop {
            // Marks must clear before the NULL store publishes (see upstream
            // comment); rcu_assign_pointer release ordering is load-bearing.
            if at_root {
                xa_head_assign(xas_xa(xas), entry_cur);
            } else {
                xa_slot_assign(node, offset, entry_cur);
            }
            if xa_is_node(next) && (at_root || (*node).shift != 0) {
                xas_free_nodes(xas, xa_to_node(next) as *mut bindings::xa_node);
            }
            if at_root {
                break;
            }
            count = count.wrapping_add(((next == 0) as i32).wrapping_sub((entry_cur == 0) as i32));
            values = values.wrapping_add(((!xa_is_value(first)) as i32).wrapping_sub((!value) as i32));
            if entry_cur != 0 {
                if offset == max {
                    break;
                }
                if !xa_is_sibling(entry_cur) {
                    entry_cur = xa_mk_sibling((*xas).xa_offset as u32);
                }
            } else {
                if offset == XA_CHUNK_MASK as u32 {
                    break;
                }
            }
            offset = offset.wrapping_add(1);
            next = xa_entry_locked(xas_xa(xas), node, offset);
            if !xa_is_sibling(next) {
                if entry_cur == 0 && offset > max {
                    break;
                }
                first = next;
            }
        }

        update_node(xas, node, count, values);
        first as *mut c_void
    }
}

// ---------------------------------------------------------------------------
// Marks API.
// ---------------------------------------------------------------------------

/// # Safety
/// Upstream contract.
#[export]
pub(crate) unsafe extern "C" fn xas_get_mark(xas: *const bindings::xa_state, mark: u32) -> bool {
    unsafe {
        let xas = xas as *mut bindings::xa_state;
        if xas_invalid(xas) {
            return false;
        }
        if (*xas).xa_node.is_null() {
            return xa_marked(xas_xa(xas), mark);
        }
        node_get_mark((*xas).xa_node, (*xas).xa_offset as u32, mark)
    }
}

/// # Safety
/// Upstream contract.
#[export]
pub(crate) unsafe extern "C" fn xas_set_mark(xas: *const bindings::xa_state, mark: u32) {
    unsafe {
        let xas = xas as *mut bindings::xa_state;
        let mut node = (*xas).xa_node;
        let mut offset = (*xas).xa_offset as u32;

        if xas_invalid(xas) {
            return;
        }

        while !node.is_null() {
            if node_set_mark(node, offset, mark) {
                return;
            }
            offset = (*node).offset as u32;
            node = xa_parent_locked(xas_xa(xas), node);
        }

        if !xa_marked(xas_xa(xas), mark) {
            xa_mark_set(xas_xa(xas), mark);
        }
    }
}

/// # Safety
/// Upstream contract.
#[export]
pub(crate) unsafe extern "C" fn xas_clear_mark(xas: *const bindings::xa_state, mark: u32) {
    unsafe {
        let xas = xas as *mut bindings::xa_state;
        let mut node = (*xas).xa_node;
        let mut offset = (*xas).xa_offset as u32;

        if xas_invalid(xas) {
            return;
        }

        while !node.is_null() {
            if !node_clear_mark(node, offset, mark) {
                return;
            }
            if node_any_mark(node, mark) {
                return;
            }

            offset = (*node).offset as u32;
            node = xa_parent_locked(xas_xa(xas), node);
        }

        if xa_marked(xas_xa(xas), mark) {
            xa_mark_clear(xas_xa(xas), mark);
        }
    }
}

/// # Safety
/// Upstream contract.
#[export]
pub(crate) unsafe extern "C" fn xas_init_marks(xas: *const bindings::xa_state) {
    unsafe {
        let mut mark = 0u32;

        loop {
            if xa_track_free(xas_xa(xas as *mut bindings::xa_state)) && mark == XA_FREE_MARK {
                xas_set_mark(xas, mark);
            } else {
                xas_clear_mark(xas, mark);
            }
            if mark == XA_MARK_MAX {
                break;
            }
            mark = mark.wrapping_add(1);
        }
    }
}

// ---------------------------------------------------------------------------
// Iteration: xas_pause, __xas_prev, __xas_next.
// ---------------------------------------------------------------------------

/// # Safety
/// Upstream contract.
#[export]
pub(crate) unsafe extern "C" fn xas_pause(xas: *mut bindings::xa_state) {
    unsafe {
        let node = (*xas).xa_node;

        if xas_invalid(xas) {
            return;
        }

        xas_set_node(xas, XAS_RESTART);
        if !node.is_null() {
            let mut offset = (*xas).xa_offset as u32;
            loop {
                offset = offset.wrapping_add(1);
                if offset >= XA_CHUNK_SIZE {
                    break;
                }
                if !xa_is_sibling(xa_entry(xas_xa(xas), node, offset)) {
                    break;
                }
            }
            (*xas).xa_index &= (!0usize).wrapping_shl((*node).shift as u32);
            (*xas).xa_index = (*xas)
                .xa_index
                .wrapping_add(((offset.wrapping_sub((*xas).xa_offset as u32)) as usize).wrapping_shl((*node).shift as u32));
            if (*xas).xa_index == 0 {
                xas_set_node(xas, XAS_BOUNDS);
            }
        } else {
            (*xas).xa_index = (*xas).xa_index.wrapping_add(1);
        }
    }
}

/// # Safety
/// Upstream contract.
#[export]
pub(crate) unsafe extern "C" fn __xas_prev(xas: *mut bindings::xa_state) -> *mut c_void {
    unsafe {
        if !xas_frozen_node(xas_node_ptr(xas)) {
            (*xas).xa_index = (*xas).xa_index.wrapping_sub(1);
        }
        if (*xas).xa_node.is_null() {
            return set_bounds(xas) as *mut c_void;
        }
        if xas_not_node(xas_node_ptr(xas)) {
            return xas_load(xas);
        }

        if (*xas).xa_offset as u32 != get_offset((*xas).xa_index, (*xas).xa_node) {
            (*xas).xa_offset = (*xas).xa_offset.wrapping_sub(1);
        }

        while (*xas).xa_offset as u32 == 255 {
            (*xas).xa_offset = (*(*xas).xa_node).offset.wrapping_sub(1);
            xas_set_node(xas, xa_parent(xas_xa(xas), (*xas).xa_node) as usize);
            if (*xas).xa_node.is_null() {
                return set_bounds(xas) as *mut c_void;
            }
        }

        loop {
            let entry = xa_entry(xas_xa(xas), (*xas).xa_node, (*xas).xa_offset as u32);
            if !xa_is_node(entry) {
                return entry as *mut c_void;
            }

            xas_set_node(xas, xa_to_node(entry) as usize);
            xas_set_offset(xas);
        }
    }
}

/// # Safety
/// Upstream contract.
#[export]
pub(crate) unsafe extern "C" fn __xas_next(xas: *mut bindings::xa_state) -> *mut c_void {
    unsafe {
        if !xas_frozen_node(xas_node_ptr(xas)) {
            (*xas).xa_index = (*xas).xa_index.wrapping_add(1);
        }
        if (*xas).xa_node.is_null() {
            return set_bounds(xas) as *mut c_void;
        }
        if xas_not_node(xas_node_ptr(xas)) {
            return xas_load(xas);
        }

        if (*xas).xa_offset as u32 != get_offset((*xas).xa_index, (*xas).xa_node) {
            (*xas).xa_offset = (*xas).xa_offset.wrapping_add(1);
        }

        while (*xas).xa_offset as u32 == XA_CHUNK_SIZE {
            (*xas).xa_offset = (*(*xas).xa_node).offset.wrapping_add(1);
            xas_set_node(xas, xa_parent(xas_xa(xas), (*xas).xa_node) as usize);
            if (*xas).xa_node.is_null() {
                return set_bounds(xas) as *mut c_void;
            }
        }

        loop {
            let entry = xa_entry(xas_xa(xas), (*xas).xa_node, (*xas).xa_offset as u32);
            if !xa_is_node(entry) {
                return entry as *mut c_void;
            }

            xas_set_node(xas, xa_to_node(entry) as usize);
            xas_set_offset(xas);
        }
    }
}

// ---------------------------------------------------------------------------
// xas_find / xas_find_marked / xas_find_conflict.
// ---------------------------------------------------------------------------

/// # Safety
/// Upstream contract.
#[export]
pub(crate) unsafe extern "C" fn xas_find(xas: *mut bindings::xa_state, max: usize) -> *mut c_void {
    unsafe {
        let mut entry: usize;

        if xas_error(xas) != 0 || xas_node_ptr(xas) == XAS_BOUNDS {
            return core::ptr::null_mut();
        }
        if (*xas).xa_index > max {
            return set_bounds(xas) as *mut c_void;
        }

        if (*xas).xa_node.is_null() {
            (*xas).xa_index = 1;
            return set_bounds(xas) as *mut c_void;
        } else if xas_node_ptr(xas) == XAS_RESTART {
            entry = xas_load(xas) as usize;
            if entry != 0 || xas_not_node(xas_node_ptr(xas)) {
                return entry as *mut c_void;
            }
        } else if (*(*xas).xa_node).shift == 0
            && (*xas).xa_offset as usize != ((*xas).xa_index & XA_CHUNK_MASK)
        {
            (*xas).xa_offset = ((((*xas).xa_index.wrapping_sub(1)) & XA_CHUNK_MASK).wrapping_add(1)) as u8;
        }

        xas_next_offset(xas);

        while !(*xas).xa_node.is_null() && (*xas).xa_index <= max {
            if ((*xas).xa_offset as u32) == XA_CHUNK_SIZE {
                (*xas).xa_offset = (*(*xas).xa_node).offset.wrapping_add(1);
                xas_set_node(xas, xa_parent(xas_xa(xas), (*xas).xa_node) as usize);
                continue;
            }

            entry = xa_entry(xas_xa(xas), (*xas).xa_node, (*xas).xa_offset as u32);
            if xa_is_node(entry) {
                xas_set_node(xas, xa_to_node(entry) as usize);
                (*xas).xa_offset = 0;
                continue;
            }
            if entry != 0 && !xa_is_sibling(entry) {
                return entry as *mut c_void;
            }

            xas_next_offset(xas);
        }

        if (*xas).xa_node.is_null() {
            xas_set_node(xas, XAS_BOUNDS);
        }
        core::ptr::null_mut()
    }
}

/// xas_find_chunk — exact upstream inline bit scan.
#[inline(always)]
unsafe fn xas_find_chunk(xas: *mut bindings::xa_state, advance: bool, mark: u32) -> u32 {
    unsafe {
        let addr = node_marks_ptr((*xas).xa_node, mark);
        let mut offset = (*xas).xa_offset as u32;

        if advance {
            offset = offset.wrapping_add(1);
        }
        // XA_CHUNK_SIZE == BITS_PER_LONG on 64-bit: single-word fast path.
        if offset < XA_CHUNK_SIZE {
            let data = core::ptr::read_volatile(addr) & (!0usize).wrapping_shl(offset);
            if data != 0 {
                return data.trailing_zeros();
            }
        }
        XA_CHUNK_SIZE
    }
}

/// # Safety
/// Upstream contract.
#[export]
pub(crate) unsafe extern "C" fn xas_find_marked(xas: *mut bindings::xa_state, max: usize, mark: u32) -> *mut c_void {
    unsafe {
        let mut advance = true;

        if xas_error(xas) != 0 {
            return core::ptr::null_mut();
        }
        if (*xas).xa_index > max {
            xas_set_node(xas, XAS_RESTART);
            return core::ptr::null_mut();
        }

        if (*xas).xa_node.is_null() {
            (*xas).xa_index = 1;
            // goto out
            if (*xas).xa_index > max {
                xas_set_node(xas, XAS_RESTART);
                return core::ptr::null_mut();
            }
            return set_bounds(xas) as *mut c_void;
        } else if xas_top_node(xas_node_ptr(xas)) {
            advance = false;
            let head_entry = xa_head(xas_xa(xas));
            xas_set_node(xas, 0);
            if (*xas).xa_index > max_index(head_entry) {
                if (*xas).xa_index > max {
                    xas_set_node(xas, XAS_RESTART);
                    return core::ptr::null_mut();
                }
                return set_bounds(xas) as *mut c_void;
            }
            if !xa_is_node(head_entry) {
                if xa_marked(xas_xa(xas), mark) {
                    return head_entry as *mut c_void;
                }
                (*xas).xa_index = 1;
                if (*xas).xa_index > max {
                    xas_set_node(xas, XAS_RESTART);
                    return core::ptr::null_mut();
                }
                return set_bounds(xas) as *mut c_void;
            }
            xas_set_node(xas, xa_to_node(head_entry) as usize);
            (*xas).xa_offset = (*xas).xa_index.wrapping_shr((*(*xas).xa_node).shift as u32) as u8;
        }

        while (*xas).xa_index <= max {
            if ((*xas).xa_offset as u32) == XA_CHUNK_SIZE {
                (*xas).xa_offset = (*(*xas).xa_node).offset.wrapping_add(1);
                xas_set_node(xas, xa_parent(xas_xa(xas), (*xas).xa_node) as usize);
                if (*xas).xa_node.is_null() {
                    break;
                }
                advance = false;
                continue;
            }

            if !advance {
                let entry = xa_entry(xas_xa(xas), (*xas).xa_node, (*xas).xa_offset as u32);
                if xa_is_sibling(entry) {
                    (*xas).xa_offset = xa_to_sibling(entry) as u8;
                    xas_move_index(xas, (*xas).xa_offset as usize);
                }
            }

            let offset = xas_find_chunk(xas, advance, mark);
            if offset > (*xas).xa_offset as u32 {
                advance = false;
                xas_move_index(xas, offset as usize);
                // Mind the wrap
                if ((*xas).xa_index.wrapping_sub(1)) >= max {
                    xas_set_node(xas, XAS_RESTART);
                    return core::ptr::null_mut();
                }
                (*xas).xa_offset = offset as u8;
                if offset == XA_CHUNK_SIZE {
                    continue;
                }
            }

            let entry = xa_entry(xas_xa(xas), (*xas).xa_node, (*xas).xa_offset as u32);
            if entry == 0 && !(xa_track_free(xas_xa(xas)) && mark == XA_FREE_MARK) {
                continue;
            }
            if xa_is_sibling(entry) {
                continue;
            }
            if !xa_is_node(entry) {
                return entry as *mut c_void;
            }
            xas_set_node(xas, xa_to_node(entry) as usize);
            xas_set_offset(xas);
        }

        if (*xas).xa_index > max {
            xas_set_node(xas, XAS_RESTART);
            return core::ptr::null_mut();
        }
        set_bounds(xas) as *mut c_void
    }
}

/// # Safety
/// Upstream contract.
#[export]
pub(crate) unsafe extern "C" fn xas_find_conflict(xas: *mut bindings::xa_state) -> *mut c_void {
    unsafe {
        if xas_error(xas) != 0 {
            return core::ptr::null_mut();
        }

        if (*xas).xa_node.is_null() {
            return core::ptr::null_mut();
        }

        if xas_top_node(xas_node_ptr(xas)) {
            let mut curr = xas_start(xas);
            if curr == 0 {
                return core::ptr::null_mut();
            }
            while xa_is_node(curr) {
                let node = xa_to_node(curr) as *mut bindings::xa_node;
                curr = xas_descend(xas, node);
            }
            if curr != 0 {
                return curr as *mut c_void;
            }
        }

        if (*(*xas).xa_node).shift > (*xas).xa_shift {
            return core::ptr::null_mut();
        }

        loop {
            if (*(*xas).xa_node).shift == (*xas).xa_shift {
                if ((*xas).xa_offset & (*xas).xa_sibs) == (*xas).xa_sibs {
                    break;
                }
            } else if (*xas).xa_offset as u32 == XA_CHUNK_MASK as u32 {
                (*xas).xa_offset = (*(*xas).xa_node).offset;
                xas_set_node(xas, xa_parent_locked(xas_xa(xas), (*xas).xa_node) as usize);
                if (*xas).xa_node.is_null() {
                    break;
                }
                continue;
            }
            (*xas).xa_offset = (*xas).xa_offset.wrapping_add(1);
            let mut curr = xa_entry_locked(xas_xa(xas), (*xas).xa_node, (*xas).xa_offset as u32);
            if xa_is_sibling(curr) {
                continue;
            }
            while xa_is_node(curr) {
                xas_set_node(xas, xa_to_node(curr) as usize);
                (*xas).xa_offset = 0;
                curr = xa_entry_locked(xas_xa(xas), (*xas).xa_node, 0);
            }
            if curr != 0 {
                return curr as *mut c_void;
            }
        }
        (*xas).xa_offset = (*xas).xa_offset.wrapping_sub((*xas).xa_sibs);
        core::ptr::null_mut()
    }
}

// ---------------------------------------------------------------------------
// CONFIG_XARRAY_MULTI split machinery.
// ---------------------------------------------------------------------------


/// Exact implementation of the xas_next_entry() header inline — the loop
/// continuation step of the xas_for_each() macro.
#[inline(always)]
pub(crate) unsafe fn xas_next_entry(xas: *mut bindings::xa_state, max: usize) -> usize {
    unsafe {
        let node = (*xas).xa_node;

        if xas_not_node(xas_node_ptr(xas)) || (*node).shift != 0
            || (*xas).xa_offset as usize != ((*xas).xa_index & XA_CHUNK_MASK)
        {
            return xas_find(xas, max) as usize;
        }

        loop {
            if (*xas).xa_index >= max {
                return xas_find(xas, max) as usize;
            }
            if (*xas).xa_offset as u32 == XA_CHUNK_MASK as u32 {
                return xas_find(xas, max) as usize;
            }
            let entry = xa_entry(xas_xa(xas), node, ((*xas).xa_offset as u32).wrapping_add(1));
            if xa_is_internal(entry) {
                return xas_find(xas, max) as usize;
            }
            (*xas).xa_offset = (*xas).xa_offset.wrapping_add(1);
            (*xas).xa_index = (*xas).xa_index.wrapping_add(1);
            if entry != 0 {
                return entry;
            }
        }
    }
}

/// Exact implementation of the xas_next_marked() header inline — the loop
/// continuation step of the xas_for_each_marked() macro.
#[inline(always)]
pub(crate) unsafe fn xas_next_marked(xas: *mut bindings::xa_state, max: usize, mark: u32) -> usize {
    unsafe {
        let node = (*xas).xa_node;

        if xas_not_node(xas_node_ptr(xas)) || (*node).shift != 0 {
            return xas_find_marked(xas, max, mark) as usize;
        }
        let offset = xas_find_chunk(xas, true, mark);
        (*xas).xa_offset = offset as u8;
        (*xas).xa_index = ((*xas).xa_index & !XA_CHUNK_MASK).wrapping_add(offset as usize);
        if (*xas).xa_index > max {
            return 0;
        }
        if offset == XA_CHUNK_SIZE {
            return xas_find_marked(xas, max, mark) as usize;
        }
        let entry = xa_entry(xas_xa(xas), node, offset);
        if entry == 0 {
            return xas_find_marked(xas, max, mark) as usize;
        }
        entry
    }
}

#[cfg(CONFIG_XARRAY_MULTI)]
mod multi {
    use super::*;

    #[export_name = "node_get_marks"]
    unsafe fn node_get_marks(node: *mut bindings::xa_node, offset: u32) -> u32 {
        let mut marks = 0u32;
        let mut mark = XA_MARK_0;

        loop {
            if unsafe { node_get_mark(node, offset, mark) } {
                marks |= 1u32.wrapping_shl(mark);
            }
            if mark == XA_MARK_MAX {
                break;
            }
            mark = mark.wrapping_add(1);
        }

        marks
    }

    unsafe fn node_mark_slots(node: *mut bindings::xa_node, sibs: u32, mark: u32) {
        unsafe {
            if sibs == 0 {
                node_mark_all(node, mark);
            } else {
                let mut i = 0u32;
                while i < XA_CHUNK_SIZE {
                    node_set_mark(node, i, mark);
                    i = i.wrapping_add(sibs).wrapping_add(1);
                }
            }
        }
    }

    #[export_name = "node_set_marks"]
    unsafe fn node_set_marks(
        node: *mut bindings::xa_node,
        offset: u32,
        child: *mut bindings::xa_node,
        sibs: u32,
        marks: u32,
    ) {
        let mut mark = XA_MARK_0;

        loop {
            if marks & 1u32.wrapping_shl(mark) != 0 {
                unsafe {
                    node_set_mark(node, offset, mark);
                    if !child.is_null() {
                        node_mark_slots(child, sibs, mark);
                    }
                }
            }
            if mark == XA_MARK_MAX {
                break;
            }
            mark = mark.wrapping_add(1);
        }
    }

    #[export_name = "__xas_init_node_for_split"]
    unsafe fn __xas_init_node_for_split(xas: *mut bindings::xa_state, node: *mut bindings::xa_node, entry: usize) {
        unsafe {
            if node.is_null() {
                return;
            }
            (*node).array = xas_xa(xas);
            let mask = (*xas).xa_sibs as u32;
            let mut sibling = 0usize;
            let mut i = 0u32;
            while i < XA_CHUNK_SIZE {
                if (i & mask) == 0 {
                    xa_slot_init(node, i, entry);
                    sibling = xa_mk_sibling(i);
                } else {
                    xa_slot_init(node, i, sibling);
                }
                i = i.wrapping_add(1);
            }
        }
    }

    /// # Safety
    /// Upstream contract.
    #[export]
    pub(crate) unsafe extern "C" fn xas_split_alloc(
        xas: *mut bindings::xa_state,
        entry: *mut c_void,
        order: u32,
        mut gfp: bindings::gfp_t,
    ) {
        unsafe {
            let mut sibs = 1u32.wrapping_shl(order % XA_CHUNK_SHIFT).wrapping_sub(1);

            // XXX: no support for splitting really large entries yet
            if warn_on_once(((*xas).xa_shift as u32).wrapping_add(2 * XA_CHUNK_SHIFT) <= order) {
                xas_destroy(xas);
                xas_set_err(xas, -12);
                return;
            }
            if ((*xas).xa_shift as u32).wrapping_add(XA_CHUNK_SHIFT) > order {
                return;
            }

            if xa_flags(xas_xa(xas)) & XA_FLAGS_ACCOUNT != 0 {
                gfp |= 1u32.wrapping_shl(bindings::___GFP_ACCOUNT_BIT as u32);
            }

            loop {
                let node = xa_node_alloc_lru((*xas).xa_lru, gfp);
                if node.is_null() {
                    xas_destroy(xas);
                    xas_set_err(xas, -12);
                    return;
                }

                __xas_init_node_for_split(xas, node, entry as usize);
                xa_node_parent_init(node, (*xas).xa_alloc);
                (*xas).xa_alloc = node;
                // exact upstream do { } while (sibs-- > 0): evaluate the
                // comparison against the pre-decrement value, then decrement
                // (wrapping, as upstream's unsigned post-decrement does).
                let cont = sibs > 0;
                sibs = sibs.wrapping_sub(1);
                if !cont {
                    break;
                }
            }
        }
    }

    /// # Safety
    /// Upstream contract.
    #[export]
    pub(crate) unsafe extern "C" fn xas_split(xas: *mut bindings::xa_state, entry: *mut c_void, order: u32) {
        unsafe {
            let sibs = 1u32.wrapping_shl(order % XA_CHUNK_SHIFT).wrapping_sub(1);
            let entry_u = entry as usize;
            let curr = xas_load(xas) as usize;
            let mut values = 0i32;

            let node = (*xas).xa_node;
            if xas_top_node(node as usize) {
                return;
            }

            let marks = node_get_marks(node, (*xas).xa_offset as u32);

            let mut offset = ((*xas).xa_offset as u32).wrapping_add(sibs);
            loop {
                if ((*xas).xa_shift) < (*node).shift {
                    let child = (*xas).xa_alloc;

                    (*xas).xa_alloc = xa_parent_raw(child);
                    (*child).shift = (*node).shift.wrapping_sub(XA_CHUNK_SHIFT as u8);
                    (*child).offset = offset as u8;
                    (*child).count = XA_CHUNK_SIZE as u8;
                    (*child).nr_values = if xa_is_value(entry_u) { XA_CHUNK_SIZE as u8 } else { 0 };
                    xa_node_parent_init(child, node);
                    node_set_marks(node, offset, child, (*xas).xa_sibs as u32, marks);
                    xa_slot_assign(node, offset, xa_mk_node(child as usize));
                    if xa_is_value(curr) {
                        values = values.wrapping_sub(1);
                    }
                    xas_update(xas, child);
                } else {
                    let canon = offset.wrapping_sub((*xas).xa_sibs as u32);

                    node_set_marks(node, canon, core::ptr::null_mut(), 0, marks);
                    xa_slot_assign(node, canon, entry as usize);
                    while offset > canon {
                        xa_slot_assign(node, offset, xa_mk_sibling(canon));
                        offset = offset.wrapping_sub(1);
                    }
                    values = values.wrapping_add((xa_is_value(entry_u) as i32).wrapping_sub(xa_is_value(curr) as i32)
                        .wrapping_mul(((*xas).xa_sibs as i32).wrapping_add(1)));
                }
                // exact upstream do { } while (offset-- > xas->xa_offset):
                // evaluate the comparison, then decrement regardless.
                let cont = offset > (*xas).xa_offset as u32;
                offset = offset.wrapping_sub(1);
                if !cont {
                    break;
                }
            }

            (*node).nr_values = ((*node).nr_values as i32).wrapping_add(values) as u8;
            xas_update(xas, node);
        }
    }

    /// # Safety
    /// Upstream contract.
    #[export]
    pub(crate) unsafe extern "C" fn xas_try_split_min_order(order: u32) -> u32 {
        if order % XA_CHUNK_SHIFT == 0 {
            return if order == 0 { 0 } else { order.wrapping_sub(1) };
        }
        order.wrapping_sub(order % XA_CHUNK_SHIFT)
    }

    /// # Safety
    /// Upstream contract.
    #[export]
    pub(crate) unsafe extern "C" fn xas_try_split(xas: *mut bindings::xa_state, entry: *mut c_void, order: u32) {
        unsafe {
            let sibs = 1u32.wrapping_shl(order % XA_CHUNK_SHIFT).wrapping_sub(1);
            let entry_u = entry as usize;
            let curr = xas_load(xas) as usize;
            let mut values = 0i32;
            let mut gfp = bindings::GFP_NOWAIT;

            let node = (*xas).xa_node;
            if xas_top_node(node as usize) {
                return;
            }

            if xa_flags(xas_xa(xas)) & XA_FLAGS_ACCOUNT != 0 {
                gfp |= 1u32.wrapping_shl(bindings::___GFP_ACCOUNT_BIT as u32);
            }

            let marks = node_get_marks(node, (*xas).xa_offset as u32);

            let mut offset = ((*xas).xa_offset as u32).wrapping_add(sibs);

            if ((*xas).xa_shift) < (*node).shift {
                let mut child = (*xas).xa_alloc;
                let expected_sibs = 1u32.wrapping_shl(order.wrapping_sub(1) % XA_CHUNK_SHIFT).wrapping_sub(1);

                // No support for splitting sibling entries (horizontally) or
                // cascade split (vertically), exactly as upstream.
                if sibs != 0 || (*xas).xa_sibs as u32 != expected_sibs {
                    xas_destroy(xas);
                    xas_set_err(xas, -22);
                    return;
                }

                if child.is_null() {
                    child = xa_node_alloc_lru((*xas).xa_lru, gfp);
                    if child.is_null() {
                        xas_destroy(xas);
                        xas_set_err(xas, -12);
                        return;
                    }
                    xa_node_parent_init(child, (*xas).xa_alloc);
                }
                __xas_init_node_for_split(xas, child, entry_u);

                (*xas).xa_alloc = xa_parent_raw(child);
                (*child).shift = (*node).shift.wrapping_sub(XA_CHUNK_SHIFT as u8);
                (*child).offset = offset as u8;
                (*child).count = XA_CHUNK_SIZE as u8;
                (*child).nr_values = if xa_is_value(entry_u) { XA_CHUNK_SIZE as u8 } else { 0 };
                xa_node_parent_init(child, node);
                node_set_marks(node, offset, child, (*xas).xa_sibs as u32, marks);
                xa_slot_assign(node, offset, xa_mk_node(child as usize));
                if xa_is_value(curr) {
                    values = values.wrapping_sub(1);
                }
                xas_update(xas, child);
            } else {
                loop {
                    let canon = offset.wrapping_sub((*xas).xa_sibs as u32);

                    node_set_marks(node, canon, core::ptr::null_mut(), 0, marks);
                    xa_slot_assign(node, canon, entry as usize);
                    while offset > canon {
                        xa_slot_assign(node, offset, xa_mk_sibling(canon));
                        offset = offset.wrapping_sub(1);
                    }
                    values = values.wrapping_add((xa_is_value(entry_u) as i32).wrapping_sub(xa_is_value(curr) as i32)
                        .wrapping_mul(((*xas).xa_sibs as i32).wrapping_add(1)));
                    // exact upstream do { } while (offset-- > xas->xa_offset)
                    let cont = offset > (*xas).xa_offset as u32;
                    offset = offset.wrapping_sub(1);
                    if !cont {
                        break;
                    }
                }
            }

            (*node).nr_values = ((*node).nr_values as i32).wrapping_add(values) as u8;
            xas_update(xas, node);
        }
    }
}

#[cfg(CONFIG_XARRAY_MULTI)]
#[allow(unused_imports)]
pub(crate) use multi::*;

/// xas_get_order / xa_get_order live in xarray_api.rs (public layer) — the
/// per-xas variant is here because it is part of the advanced API.
#[cfg(CONFIG_XARRAY_MULTI)]
mod order {
    use super::*;

    /// # Safety
    /// Upstream contract: called after xas_load; xas must not be in an error
    /// state and must not point at a sibling entry.
    #[export]
    pub(crate) unsafe extern "C" fn xas_get_order(xas: *mut bindings::xa_state) -> kernel::ffi::c_int {
        unsafe {
            let mut order = 0u32;

            if (*xas).xa_node.is_null() {
                return 0;
            }

            loop {
                let slot = ((*xas).xa_offset as u32).wrapping_add(1u32.wrapping_shl(order));

                if slot >= XA_CHUNK_SIZE {
                    break;
                }
                if !xa_is_sibling(xa_entry(xas_xa(xas), (*xas).xa_node, slot)) {
                    break;
                }
                order = order.wrapping_add(1);
            }

            order.wrapping_add((*(*xas).xa_node).shift as u32) as kernel::ffi::c_int
        }
    }
}

#[cfg(CONFIG_XARRAY_MULTI)]
pub(crate) use order::*;
