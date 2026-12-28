// SPDX-License-Identifier: GPL-2.0-only
//! mm/list_lru.c — exact Rust transcription.
//!
//! Config-verified compositions (CONFIG_MEMCG off, CONFIG_NUMA off,
//! CONFIG_LOCKDEP off, CONFIG_DEBUG_LIST on, CONFIG_BUG off):
//! - Every memcg branch compiles out: list_lru_from_memcg_idx is always
//!   &lru->node[nid].lru, lock_list_lru_of_memcg never takes rcu and never
//!   returns NULL, set_shrinker_bit/lru_shrinker_id evaporate (so
//!   __list_lru_add is an unconditional nr_items++), memcg_init/destroy/
//!   register/unregister are empty, and list_lru_walk_node is the bare
//!   single walk_one tail composition.
//! - page_to_nid is constant 0 without NUMA, so add_obj/del_obj are pure
//!   tail calls into list_lru_add/del with nid=0, memcg=NULL.
//! - struct list_lru is only the node pointer; list_lru_node stride is
//!   0x40 (cacheline-aligned) with list_lru_one at +0 (list +0, nr_items
//!   +0x10, lock +0x18) and atomic nr_items at +0x20.
//! - kzalloc_objs(*lru->node, 1) resolves to the 64-byte kmalloc cache at
//!   kmalloc_caches+0x30 (flat index 6) with GFP 0xdc0.
//! - default: BUG() survives as a bare ud2 (x86 unconditional), while all
//!   VM_WARN/WARN machinery is absent.
//! - __list_del_entry is an outlined static helper exactly like the -Os
//!   pristine; the irq/irqflags lock compositions keep their runtime
//!   null-flag-pointer tests.

#![allow(missing_docs)]
#![allow(improper_ctypes)]

use kernel::bindings;
use kernel::ffi::{c_int, c_long, c_ulong, c_void};

const LIST_LRU_NODE_SIZE: usize = 0x40;
const KMALLOC_NODE_INDEX: usize = 6;
const KMALLOC_TYPE_STRIDE: usize = 14;
const GFP_KERNEL_ZERO_C: u32 = 0xdc0;
const ENOMEM_C: c_int = 12;

const LRU_REMOVED: c_int = 0;
const LRU_REMOVED_RETRY: c_int = 1;
const LRU_ROTATE: c_int = 2;
const LRU_SKIP: c_int = 3;
const LRU_RETRY: c_int = 4;
const LRU_STOP: c_int = 5;

unsafe extern "C" {
    fn __list_add_valid_or_report(
        new: *mut bindings::list_head,
        prev: *mut bindings::list_head,
        next: *mut bindings::list_head,
    ) -> bool;
    fn __list_del_entry_valid_or_report(entry: *mut bindings::list_head) -> bool;
    fn __kmalloc_cache_noprof(
        s: *mut c_void,
        gfpflags: c_ulong,
        size: c_ulong,
    ) -> *mut c_void;
    fn kfree(objp: *const c_void);
}

const _: () = assert!(core::mem::size_of::<bindings::list_lru_one>() == 0x20);
const _: () = assert!(core::mem::size_of::<bindings::list_lru_node>() == LIST_LRU_NODE_SIZE);
const _: () = assert!(core::mem::offset_of!(bindings::list_lru_one, nr_items) == 0x10);
const _: () = assert!(core::mem::offset_of!(bindings::list_lru_one, lock) == 0x18);
const _: () = assert!(core::mem::offset_of!(bindings::list_lru_node, nr_items) == 0x20);
const _: () = assert!(core::mem::size_of::<bindings::list_lru>() == 0x8);

type ListLruWalkCb = unsafe extern "C" fn(
    item: *mut bindings::list_head,
    list: *mut bindings::list_lru_one,
    cb_arg: *mut c_void,
) -> c_int;

/// rcu_read_lock() — preempt-count increment only in this config.
#[inline(always)]
unsafe fn rcu_read_lock() {
    unsafe {
        core::arch::asm!(
            "incq %gs:__preempt_count(%rip)",
            options(att_syntax, nostack),
        );
    }
}

/// rcu_read_unlock() — decrement-and-test plus direct thunk call.
#[inline(always)]
unsafe fn rcu_read_unlock() {
    unsafe {
        core::arch::asm!(
            "decq %gs:__preempt_count(%rip)",
            "jne 1f",
            "call preempt_schedule_thunk",
            "1:",
            options(att_syntax, nostack),
            clobber_abi("C"),
        );
    }
}

#[inline(always)]
unsafe fn init_list_head(head: *mut bindings::list_head) {
    unsafe {
        (*head).next = head;
        (*head).prev = head;
    }
}

#[inline(always)]
unsafe fn list_empty(head: *const bindings::list_head) -> bool {
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*head).next)) == head as *mut bindings::list_head }
}

/// __list_add() — DEBUG_LIST-validated insertion between prev and next.
#[inline(always)]
unsafe fn list_add_inner(
    new: *mut bindings::list_head,
    prev: *mut bindings::list_head,
    next: *mut bindings::list_head,
) {
    if unsafe { __list_add_valid_or_report(new, prev, next) } {
        unsafe {
            (*next).prev = new;
            (*new).next = next;
            (*new).prev = prev;
            (*prev).next = new;
        }
    }
}

#[inline(always)]
unsafe fn list_add_tail(new: *mut bindings::list_head, head: *mut bindings::list_head) {
    let prev = unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*head).prev)) };
    unsafe { list_add_inner(new, prev, head) };
}

/// __list_del_entry() — outlined exactly like the -Os pristine static.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn __list_del_entry(entry: *mut bindings::list_head) {
    if unsafe { __list_del_entry_valid_or_report(entry) } {
        let next = unsafe { (*entry).next };
        let prev = unsafe { (*entry).prev };
        unsafe {
            (*next).prev = prev;
            (*prev).next = next;
        }
    }
}

/// list_del_init() — deletion followed by self-reinitialisation (no poison).
#[inline(always)]
unsafe fn list_del_init(entry: *mut bindings::list_head) {
    unsafe {
        __list_del_entry(entry);
        init_list_head(entry);
    }
}

#[inline(always)]
unsafe fn atomic_long_inc(ptr: *mut c_ulong) {
    unsafe {
        core::arch::asm!(
            "lock incq ({})",
            in(reg) ptr,
            options(att_syntax, nostack),
        );
    }
}

#[inline(always)]
unsafe fn atomic_long_dec(ptr: *mut c_ulong) {
    unsafe {
        core::arch::asm!(
            "lock decq ({})",
            in(reg) ptr,
            options(att_syntax, nostack),
        );
    }
}

/// &lru->node[nid] — sign-extended int index scaled by the 0x40 node stride.
#[inline(always)]
unsafe fn lru_node(lru: *mut bindings::list_lru, nid: c_int) -> *mut bindings::list_lru_node {
    let base = unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*lru).node)) };
    let scaled = (nid as i64).wrapping_mul(LIST_LRU_NODE_SIZE as i64);
    (base as *mut u8).wrapping_offset(scaled as isize).cast::<bindings::list_lru_node>()
}

#[inline(always)]
unsafe fn lock_ptr(l: *mut bindings::list_lru_one) -> *mut bindings::raw_spinlock_t {
    unsafe { core::ptr::addr_of_mut!((*l).lock).cast::<bindings::raw_spinlock_t>() }
}

/// lock_list_lru() — the three-way irq/irq_flags composition.
#[inline(always)]
unsafe fn lock_list_lru(l: *mut bindings::list_lru_one, irq: bool, irq_flags: *mut c_ulong) {
    unsafe {
        if !irq_flags.is_null() {
            let flags = bindings::_raw_spin_lock_irqsave(lock_ptr(l));
            *irq_flags = flags;
        } else if irq {
            bindings::_raw_spin_lock_irq(lock_ptr(l));
        } else {
            bindings::_raw_spin_lock(lock_ptr(l));
        }
    }
}

/// unlock_list_lru() — the three-way irq_off/irq_flags composition.
#[inline(always)]
unsafe fn unlock_list_lru(l: *mut bindings::list_lru_one, irq_off: bool, irq_flags: *mut c_ulong) {
    unsafe {
        if !irq_flags.is_null() {
            let flags = *irq_flags;
            bindings::_raw_spin_unlock_irqrestore(lock_ptr(l), flags);
        } else if irq_off {
            bindings::_raw_spin_unlock_irq(lock_ptr(l));
        } else {
            bindings::_raw_spin_unlock(lock_ptr(l));
        }
    }
}

/// list_lru_lock().
///
/// # Safety
///
/// Implements the upstream locking contract.
#[inline(never)]
#[no_mangle]
pub unsafe extern "C" fn list_lru_lock(
    lru: *mut bindings::list_lru,
    nid: c_int,
    _memcg: *mut *mut c_void,
) -> *mut bindings::list_lru_one {
    unsafe {
        let l = lru_node(lru, nid).cast::<bindings::list_lru_one>();
        lock_list_lru(l, false, core::ptr::null_mut());
        l
    }
}

/// list_lru_unlock().
///
/// # Safety
///
/// `l` must be a list_lru_one locked by the caller.
#[inline(never)]
#[no_mangle]
pub unsafe extern "C" fn list_lru_unlock(l: *mut bindings::list_lru_one) {
    unsafe { unlock_list_lru(l, false, core::ptr::null_mut()) }
}

/// list_lru_lock_irq().
///
/// # Safety
///
/// Implements the upstream locking contract.
#[inline(never)]
#[no_mangle]
pub unsafe extern "C" fn list_lru_lock_irq(
    lru: *mut bindings::list_lru,
    nid: c_int,
    _memcg: *mut *mut c_void,
) -> *mut bindings::list_lru_one {
    unsafe {
        let l = lru_node(lru, nid).cast::<bindings::list_lru_one>();
        lock_list_lru(l, true, core::ptr::null_mut());
        l
    }
}

/// list_lru_unlock_irq().
///
/// # Safety
///
/// `l` must be a list_lru_one locked by the caller.
#[inline(never)]
#[no_mangle]
pub unsafe extern "C" fn list_lru_unlock_irq(l: *mut bindings::list_lru_one) {
    unsafe { unlock_list_lru(l, true, core::ptr::null_mut()) }
}

/// list_lru_lock_irqsave().
///
/// # Safety
///
/// Implements the upstream locking contract; `flags` receives the irq state.
#[inline(never)]
#[no_mangle]
pub unsafe extern "C" fn list_lru_lock_irqsave(
    lru: *mut bindings::list_lru,
    nid: c_int,
    _memcg: *mut *mut c_void,
    flags: *mut c_ulong,
) -> *mut bindings::list_lru_one {
    unsafe {
        let l = lru_node(lru, nid).cast::<bindings::list_lru_one>();
        lock_list_lru(l, true, flags);
        l
    }
}

/// list_lru_unlock_irqrestore().
///
/// # Safety
///
/// `l` must be a list_lru_one locked by the caller.
#[inline(never)]
#[no_mangle]
pub unsafe extern "C" fn list_lru_unlock_irqrestore(
    l: *mut bindings::list_lru_one,
    flags: *mut c_ulong,
) {
    unsafe { unlock_list_lru(l, true, flags) }
}

/// __list_lru_add().
///
/// # Safety
///
/// Implements the upstream insertion contract with the lru lock held.
#[no_mangle]
pub unsafe extern "C" fn __list_lru_add(
    lru: *mut bindings::list_lru,
    l: *mut bindings::list_lru_one,
    item: *mut bindings::list_head,
    nid: c_int,
    _memcg: *mut c_void,
) -> bool {
    unsafe {
        if list_empty(item) {
            list_add_tail(item, core::ptr::addr_of_mut!((*l).list));
            // Without MEMCG the shrinker-bit composition compiles out and
            // only the unconditional increment survives.
            (*l).nr_items = (*l).nr_items.wrapping_add(1);
            let node = lru_node(lru, nid);
            atomic_long_inc(core::ptr::addr_of_mut!((*node).nr_items.counter).cast::<c_ulong>());
            return true;
        }
        false
    }
}

/// __list_lru_del().
///
/// # Safety
///
/// Implements the upstream removal contract with the lru lock held.
#[no_mangle]
pub unsafe extern "C" fn __list_lru_del(
    lru: *mut bindings::list_lru,
    l: *mut bindings::list_lru_one,
    item: *mut bindings::list_head,
    nid: c_int,
) -> bool {
    unsafe {
        if !list_empty(item) {
            list_del_init(item);
            (*l).nr_items = (*l).nr_items.wrapping_sub(1);
            let node = lru_node(lru, nid);
            atomic_long_dec(core::ptr::addr_of_mut!((*node).nr_items.counter).cast::<c_ulong>());
            return true;
        }
        false
    }
}

/// list_lru_add().
///
/// # Safety
///
/// The caller ensures the memcg lifetime per upstream.
#[no_mangle]
pub unsafe extern "C" fn list_lru_add(
    lru: *mut bindings::list_lru,
    item: *mut bindings::list_head,
    nid: c_int,
    memcg: *mut c_void,
) -> bool {
    unsafe {
        let mut memcg = memcg;
        let l = list_lru_lock(lru, nid, core::ptr::addr_of_mut!(memcg));
        let ret = __list_lru_add(lru, l, item, nid, memcg);
        list_lru_unlock(l);
        ret
    }
}

/// list_lru_add_irq().
///
/// # Safety
///
/// The caller ensures the memcg lifetime per upstream.
#[no_mangle]
pub unsafe extern "C" fn list_lru_add_irq(
    lru: *mut bindings::list_lru,
    item: *mut bindings::list_head,
    nid: c_int,
    memcg: *mut c_void,
) -> bool {
    unsafe {
        let mut memcg = memcg;
        let l = list_lru_lock_irq(lru, nid, core::ptr::addr_of_mut!(memcg));
        let ret = __list_lru_add(lru, l, item, nid, memcg);
        list_lru_unlock_irq(l);
        ret
    }
}

/// list_lru_add_obj().
///
/// # Safety
///
/// `item` must satisfy the upstream slab-object contract.
#[no_mangle]
pub unsafe extern "C" fn list_lru_add_obj(
    lru: *mut bindings::list_lru,
    item: *mut bindings::list_head,
) -> bool {
    unsafe {
        // NUMA off: page_to_nid folds to 0; MEMCG off: the aware branch is
        // compile-time false, so this is the bare nid=0/NULL-memcg add.
        list_lru_add(lru, item, 0, core::ptr::null_mut())
    }
}

/// list_lru_del().
///
/// # Safety
///
/// The caller ensures the memcg lifetime per upstream.
#[no_mangle]
pub unsafe extern "C" fn list_lru_del(
    lru: *mut bindings::list_lru,
    item: *mut bindings::list_head,
    nid: c_int,
    memcg: *mut c_void,
) -> bool {
    unsafe {
        let mut memcg = memcg;
        let l = list_lru_lock(lru, nid, core::ptr::addr_of_mut!(memcg));
        let ret = __list_lru_del(lru, l, item, nid);
        list_lru_unlock(l);
        ret
    }
}

/// list_lru_del_obj().
///
/// # Safety
///
/// `item` must satisfy the upstream slab-object contract.
#[no_mangle]
pub unsafe extern "C" fn list_lru_del_obj(
    lru: *mut bindings::list_lru,
    item: *mut bindings::list_head,
) -> bool {
    unsafe { list_lru_del(lru, item, 0, core::ptr::null_mut()) }
}

/// list_lru_isolate().
///
/// # Safety
///
/// Implements the upstream isolation contract with the lru lock held.
#[no_mangle]
pub unsafe extern "C" fn list_lru_isolate(
    list: *mut bindings::list_lru_one,
    item: *mut bindings::list_head,
) {
    unsafe {
        list_del_init(item);
        (*list).nr_items = (*list).nr_items.wrapping_sub(1);
    }
}

/// list_lru_isolate_move().
///
/// # Safety
///
/// Implements the upstream isolation contract with the lru lock held.
#[no_mangle]
pub unsafe extern "C" fn list_lru_isolate_move(
    list: *mut bindings::list_lru_one,
    item: *mut bindings::list_head,
    head: *mut bindings::list_head,
) {
    unsafe {
        // list_move(): delete, then insert after head.
        __list_del_entry(item);
        let next = core::ptr::read_volatile(core::ptr::addr_of!((*head).next));
        list_add_inner(item, head, next);
        (*list).nr_items = (*list).nr_items.wrapping_sub(1);
    }
}

/// list_lru_count_one().
///
/// # Safety
///
/// Implements the upstream counting contract.
#[no_mangle]
pub unsafe extern "C" fn list_lru_count_one(
    lru: *mut bindings::list_lru,
    nid: c_int,
    _memcg: *mut c_void,
) -> c_ulong {
    unsafe {
        rcu_read_lock();
        let l = lru_node(lru, nid).cast::<bindings::list_lru_one>();
        let mut count: c_long = 0;
        if !l.is_null() {
            count = core::ptr::read_volatile(core::ptr::addr_of!((*l).nr_items));
        }
        rcu_read_unlock();
        if count < 0 {
            count = 0;
        }
        count as c_ulong
    }
}

/// list_lru_count_node().
///
/// # Safety
///
/// Implements the upstream counting contract.
#[no_mangle]
pub unsafe extern "C" fn list_lru_count_node(
    lru: *mut bindings::list_lru,
    nid: c_int,
) -> c_ulong {
    unsafe {
        let nlru = lru_node(lru, nid);
        core::ptr::read_volatile(core::ptr::addr_of!((*nlru).nr_items.counter).cast::<c_ulong>())
    }
}

/// __list_lru_walk_one() — the shared walker; outlined exactly like the
/// pristine .isra clone.
#[inline(never)]
unsafe fn list_lru_walk_one_impl(
    lru: *mut bindings::list_lru,
    nid: c_int,
    isolate: ListLruWalkCb,
    cb_arg: *mut c_void,
    nr_to_walk: *mut c_ulong,
    irq_off: bool,
) -> c_ulong {
    unsafe {
        let nlru = lru_node(lru, nid);
        let mut isolated: c_ulong = 0;

        'restart: loop {
            let l = nlru.cast::<bindings::list_lru_one>();
            lock_list_lru(l, irq_off, core::ptr::null_mut());

            let head = core::ptr::addr_of_mut!((*l).list);
            let mut item = core::ptr::read_volatile(core::ptr::addr_of!((*head).next));
            let mut n = core::ptr::read_volatile(core::ptr::addr_of!((*item).next));
            while item != head {
                if core::ptr::read_volatile(nr_to_walk) == 0 {
                    break;
                }
                *nr_to_walk = core::ptr::read_volatile(nr_to_walk).wrapping_sub(1);

                let ret = isolate(item, l, cb_arg);
                match ret {
                    LRU_RETRY => {
                        continue 'restart;
                    }
                    LRU_REMOVED | LRU_REMOVED_RETRY => {
                        isolated = isolated.wrapping_add(1);
                        atomic_long_dec(
                            core::ptr::addr_of_mut!((*nlru).nr_items.counter).cast::<c_ulong>(),
                        );
                        if ret == LRU_REMOVED_RETRY {
                            continue 'restart;
                        }
                    }
                    LRU_ROTATE => {
                        // list_move_tail(item, &l->list).
                        __list_del_entry(item);
                        list_add_tail(item, head);
                    }
                    LRU_SKIP => {}
                    LRU_STOP => {
                        return isolated;
                    }
                    _ => {
                        // default: BUG() — the bare unconditional x86 ud2.
                        core::arch::asm!("ud2", options(noreturn, nostack, att_syntax));
                    }
                }
                item = n;
                n = core::ptr::read_volatile(core::ptr::addr_of!((*item).next));
            }
            unlock_list_lru(l, irq_off, core::ptr::null_mut());
            return isolated;
        }
    }
}

/// list_lru_walk_one().
///
/// # Safety
///
/// Implements the upstream walking contract.
#[no_mangle]
pub unsafe extern "C" fn list_lru_walk_one(
    lru: *mut bindings::list_lru,
    nid: c_int,
    _memcg: *mut c_void,
    isolate: ListLruWalkCb,
    cb_arg: *mut c_void,
    nr_to_walk: *mut c_ulong,
) -> c_ulong {
    unsafe { list_lru_walk_one_impl(lru, nid, isolate, cb_arg, nr_to_walk, false) }
}

/// list_lru_walk_one_irq().
///
/// # Safety
///
/// Implements the upstream walking contract.
#[no_mangle]
pub unsafe extern "C" fn list_lru_walk_one_irq(
    lru: *mut bindings::list_lru,
    nid: c_int,
    _memcg: *mut c_void,
    isolate: ListLruWalkCb,
    cb_arg: *mut c_void,
    nr_to_walk: *mut c_ulong,
) -> c_ulong {
    unsafe { list_lru_walk_one_impl(lru, nid, isolate, cb_arg, nr_to_walk, true) }
}

/// list_lru_walk_node().
///
/// # Safety
///
/// Implements the upstream walking contract.
#[no_mangle]
pub unsafe extern "C" fn list_lru_walk_node(
    lru: *mut bindings::list_lru,
    nid: c_int,
    isolate: ListLruWalkCb,
    cb_arg: *mut c_void,
    nr_to_walk: *mut c_ulong,
) -> c_ulong {
    unsafe {
        // MEMCG off: only the root-cgroup walk survives.
        list_lru_walk_one(
            lru,
            nid,
            core::ptr::null_mut(),
            isolate,
            cb_arg,
            nr_to_walk,
        )
    }
}

/// init_one_lru — LOCKDEP off: no key composition.
#[inline(always)]
unsafe fn init_one_lru(l: *mut bindings::list_lru_one) {
    unsafe {
        init_list_head(core::ptr::addr_of_mut!((*l).list));
        core::ptr::write(core::ptr::addr_of_mut!((*l).lock), core::mem::zeroed());
        (*l).nr_items = 0;
    }
}

/// kmalloc cache lookup for the 64-byte class, GFP_KERNEL|ZERO type 0.
#[inline(always)]
unsafe fn kmalloc_cache(index: usize, flags: u32) -> *mut c_void {
    let cache_type = ((flags >> 4) & 1) as usize;
    let base = core::ptr::addr_of!(bindings::kmalloc_caches) as *const *mut c_void;
    unsafe {
        core::ptr::read_volatile(
            base.add(cache_type.wrapping_mul(KMALLOC_TYPE_STRIDE).wrapping_add(index)),
        )
        .cast::<c_void>()
    }
}

/// __list_lru_init().
///
/// # Safety
///
/// Implements the upstream initialisation contract.
#[no_mangle]
pub unsafe extern "C" fn __list_lru_init(
    lru: *mut bindings::list_lru,
    _memcg_aware: bool,
    _shrinker: *mut c_void,
) -> c_int {
    unsafe {
        let cache = kmalloc_cache(KMALLOC_NODE_INDEX, GFP_KERNEL_ZERO_C);
        let node = __kmalloc_cache_noprof(
            cache,
            GFP_KERNEL_ZERO_C as c_ulong,
            LIST_LRU_NODE_SIZE as c_ulong,
        )
        .cast::<bindings::list_lru_node>();
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*lru).node), node);
        if node.is_null() {
            return -ENOMEM_C;
        }
        // for_each_node over the single node (NUMA off, nr_node_ids == 1).
        init_one_lru(node.cast::<bindings::list_lru_one>());
        // memcg_init_list_lru/list_lru_register are empty without MEMCG.
        0
    }
}

/// list_lru_destroy().
///
/// # Safety
///
/// Implements the upstream teardown contract.
#[no_mangle]
pub unsafe extern "C" fn list_lru_destroy(lru: *mut bindings::list_lru) {
    unsafe {
        let node = core::ptr::read_volatile(core::ptr::addr_of!((*lru).node));
        if node.is_null() {
            return;
        }
        // list_lru_unregister/memcg_destroy_list_lru compile out.
        kfree(node.cast::<c_void>());
        core::ptr::write_volatile(
            core::ptr::addr_of_mut!((*lru).node),
            core::ptr::null_mut(),
        );
    }
}

// Export metadata: all eleven exports are GPL, in pristine order, followed
// by reverse-order addressable entries with the pristine UNIQUE_ID numbers.
core::arch::global_asm!(
    ".section \".export_symbol\",\"a\"",
    "__export_symbol_list_lru_add:",
    ".asciz \"GPL\"",
    ".balign 8",
    ".quad list_lru_add",
    "__export_symbol_list_lru_add_obj:",
    ".asciz \"GPL\"",
    ".balign 8",
    ".quad list_lru_add_obj",
    "__export_symbol_list_lru_del_obj:",
    ".asciz \"GPL\"",
    ".balign 8",
    ".quad list_lru_del_obj",
    "__export_symbol_list_lru_isolate:",
    ".asciz \"GPL\"",
    ".balign 8",
    ".quad list_lru_isolate",
    "__export_symbol_list_lru_isolate_move:",
    ".asciz \"GPL\"",
    ".balign 8",
    ".quad list_lru_isolate_move",
    "__export_symbol_list_lru_count_one:",
    ".asciz \"GPL\"",
    ".balign 8",
    ".quad list_lru_count_one",
    "__export_symbol_list_lru_count_node:",
    ".asciz \"GPL\"",
    ".balign 8",
    ".quad list_lru_count_node",
    "__export_symbol_list_lru_walk_one:",
    ".asciz \"GPL\"",
    ".balign 8",
    ".quad list_lru_walk_one",
    "__export_symbol_list_lru_walk_node:",
    ".asciz \"GPL\"",
    ".balign 8",
    ".quad list_lru_walk_node",
    "__export_symbol___list_lru_init:",
    ".asciz \"GPL\"",
    ".balign 8",
    ".quad __list_lru_init",
    "__export_symbol_list_lru_destroy:",
    ".asciz \"GPL\"",
    ".balign 8",
    ".quad list_lru_destroy",
    ".previous",
    ".section \".discard.addressable\",\"aw\"",
    ".balign 8",
    "__UNIQUE_ID_addressable_list_lru_destroy_482:",
    ".quad list_lru_destroy",
    "__UNIQUE_ID_addressable___list_lru_init_481:",
    ".quad __list_lru_init",
    "__UNIQUE_ID_addressable_list_lru_walk_node_480:",
    ".quad list_lru_walk_node",
    "__UNIQUE_ID_addressable_list_lru_walk_one_479:",
    ".quad list_lru_walk_one",
    "__UNIQUE_ID_addressable_list_lru_count_node_478:",
    ".quad list_lru_count_node",
    "__UNIQUE_ID_addressable_list_lru_count_one_477:",
    ".quad list_lru_count_one",
    "__UNIQUE_ID_addressable_list_lru_isolate_move_475:",
    ".quad list_lru_isolate_move",
    "__UNIQUE_ID_addressable_list_lru_isolate_474:",
    ".quad list_lru_isolate",
    "__UNIQUE_ID_addressable_list_lru_del_obj_473:",
    ".quad list_lru_del_obj",
    "__UNIQUE_ID_addressable_list_lru_add_obj_472:",
    ".quad list_lru_add_obj",
    "__UNIQUE_ID_addressable_list_lru_add_471:",
    ".quad list_lru_add",
    ".previous",
    options(att_syntax),
);
