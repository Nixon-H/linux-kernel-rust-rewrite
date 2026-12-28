// SPDX-License-Identifier: GPL-2.0
//! mm/shrinker.c — exact Rust transcription.
//!
//! Config-verified compositions (CONFIG_MEMCG unset, CONFIG_SHRINKER_DEBUG
//! unset, CONFIG_NUMA unset, CONFIG_VM_EVENT_COUNTERS unset, CONFIG_BUG unset):
//! - every shrinker-info/idr memcg path is the inline stub; a MEMCG_AWARE
//!   allocation always falls back to the non-memcg nr_deferred allocation;
//! - shrinker_debugfs_name_alloc/add/detach/remove/name_free are empty;
//! - count_vm_events() and the shrink-slab tracepoints emit no object code;
//! - nr_node_ids is 1, so nr_deferred is always one 8-byte atomic_long_t;
//! - capable/lockdep/BUG/WARN machinery emits nothing in this configuration.
//! - struct shrinker offsets are object-verified: count/scan @0/8, batch
//!   @0x10, seeks @0x18, flags @0x1c, refcount @0x20, completion @0x28,
//!   rcu @0x48, private_data @0x58, list @0x60, nr_deferred @0x70, size 0x78.

#![allow(missing_docs)]
#![allow(improper_ctypes)]

use kernel::bindings;
use kernel::ffi::{c_char, c_int, c_long, c_uint, c_ulong, c_void};

unsafe extern "C" {
    fn __list_add_valid_or_report(
        new: *mut bindings::list_head,
        prev: *mut bindings::list_head,
        next: *mut bindings::list_head,
    ) -> bool;
    fn __list_del_entry_valid_or_report(entry: *mut bindings::list_head) -> bool;

    #[link_name = "shrinker_list"]
    static shrinker_list_storage: bindings::list_head;
    #[link_name = "shrinker_mutex"]
    static mut shrinker_mutex_storage: bindings::mutex;
    #[link_name = "__key.0"]
    static mut shrinker_completion_key: bindings::lock_class_key;
    #[link_name = "shrinker_fmt_warn"]
    static shrinker_fmt_warn_storage: c_char;
    #[link_name = "shrinker_wait_name"]
    static shrinker_wait_name_storage: c_char;
}

const GFP_KERNEL_ZERO: bindings::gfp_t = 0xdc0;
const KMALLOC_SHIFT_LOW: usize = 3;
const KMALLOC_INDEX_128: usize = 7;
const SHRINK_BATCH: c_long = 128;
const SHRINK_STOP: c_ulong = c_ulong::MAX;
const SHRINK_EMPTY: c_ulong = c_ulong::MAX - 1;
const SHRINKER_REGISTERED: c_uint = 1;
const SHRINKER_ALLOCATED: c_uint = 2;
const SHRINKER_NUMA_AWARE: c_uint = 4;
const SHRINKER_MEMCG_AWARE: c_uint = 8;
const DEFAULT_SEEKS: c_int = 2;
const LIST_POISON2: usize = 0xdead000000000122usize;
const REFCOUNT_ADD_NOT_ZERO_OVF: c_uint = 0;
const REFCOUNT_SUB_UAF: c_uint = 3;

const _: () = assert!(core::mem::size_of::<bindings::shrinker>() == 0x78);
const _: () = assert!(core::mem::offset_of!(bindings::shrinker, count_objects) == 0x0);
const _: () = assert!(core::mem::offset_of!(bindings::shrinker, scan_objects) == 0x8);
const _: () = assert!(core::mem::offset_of!(bindings::shrinker, batch) == 0x10);
const _: () = assert!(core::mem::offset_of!(bindings::shrinker, seeks) == 0x18);
const _: () = assert!(core::mem::offset_of!(bindings::shrinker, flags) == 0x1c);
const _: () = assert!(core::mem::offset_of!(bindings::shrinker, refcount) == 0x20);
const _: () = assert!(core::mem::offset_of!(bindings::shrinker, done) == 0x28);
const _: () = assert!(core::mem::offset_of!(bindings::shrinker, rcu) == 0x48);
const _: () = assert!(core::mem::offset_of!(bindings::shrinker, private_data) == 0x58);
const _: () = assert!(core::mem::offset_of!(bindings::shrinker, list) == 0x60);
const _: () = assert!(core::mem::offset_of!(bindings::shrinker, nr_deferred) == 0x70);
const _: () = assert!(core::mem::size_of::<bindings::mutex>() == 0x18);
const _: () = assert!(core::mem::size_of::<bindings::shrink_control>() == 0x20);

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

/// rcu_read_unlock() — decrement-and-test plus direct thunk slow path.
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

/// Compile-time-constant kmalloc cache lookup for the normal type.
#[inline(always)]
unsafe fn kmalloc_cache(index: usize) -> *mut bindings::kmem_cache {
    let base = core::ptr::addr_of!(bindings::kmalloc_caches) as *const *mut bindings::kmem_cache;
    unsafe { core::ptr::read_volatile(base.add(index)) }
}

/// kzalloc(size, GFP_KERNEL) for a compile-time size class.
#[inline(always)]
unsafe fn kzalloc_class(size: usize, index: usize) -> *mut c_void {
    let cache = unsafe { kmalloc_cache(index) };
    unsafe { bindings::__kmalloc_cache_noprof(cache, GFP_KERNEL_ZERO, size) }
}

/// atomic_long_xchg() — xchgq, whose lock semantics are implicit.
#[inline(always)]
unsafe fn atomic_long_xchg(ptr: *mut bindings::atomic_long_t, val: c_long) -> c_long {
    let mut old = val;
    unsafe {
        core::arch::asm!(
            "xchgq {0}, ({1})",
            inout(reg) old,
            in(reg) ptr,
            options(att_syntax, nostack),
        );
    }
    old
}

/// atomic_long_add_return() — lock xadd plus wrapping addition.
#[inline(always)]
unsafe fn atomic_long_add_return(nr: c_long, ptr: *mut bindings::atomic_long_t) -> c_long {
    let mut old = nr;
    unsafe {
        core::arch::asm!(
            "lock xaddq {0}, ({1})",
            inout(reg) old,
            in(reg) ptr,
            options(att_syntax, nostack),
        );
    }
    old.wrapping_add(nr)
}

/// arch cmpxchg on a 32-bit word; returns the initial memory contents.
#[inline(always)]
unsafe fn cmpxchg32(ptr: *mut c_int, old: c_int, new: c_int) -> c_int {
    let ret: c_int;
    unsafe {
        core::arch::asm!(
            "lock cmpxchgl {new:e}, ({ptr})",
            inout("eax") old => ret,
            ptr = in(reg) ptr,
            new = in(reg) new,
            options(att_syntax, nostack),
        );
    }
    ret
}

/// refcount_inc_not_zero(), including the saturation-warning slow path.
#[inline(always)]
unsafe fn refcount_inc_not_zero(r: *mut bindings::refcount_t) -> bool {
    let ptr = unsafe { core::ptr::addr_of_mut!((*r).refs.counter) };
    let mut old = unsafe { core::ptr::read_volatile(ptr) };
    loop {
        if old == 0 {
            return false;
        }
        let new = old.wrapping_add(1);
        let seen = unsafe { cmpxchg32(ptr, old, new) };
        if seen == old {
            if old < 0 || new < 0 {
                unsafe { bindings::refcount_warn_saturate(r, REFCOUNT_ADD_NOT_ZERO_OVF) };
            }
            return true;
        }
        old = seen;
    }
}

/// refcount_dec_and_test(): xadd -1, old==1 success, saturation warning on
/// nonpositive old values.
#[inline(always)]
unsafe fn refcount_dec_and_test(r: *mut bindings::refcount_t) -> bool {
    let ptr = unsafe { core::ptr::addr_of_mut!((*r).refs.counter) };
    let mut sub: c_int = -1;
    unsafe {
        core::arch::asm!(
            "lock xaddl {0:e}, ({1})",
            inout(reg) sub,
            in(reg) ptr,
            options(att_syntax, nostack),
        );
    }
    if sub == 1 {
        return true;
    }
    if sub <= 0 {
        unsafe { bindings::refcount_warn_saturate(r, REFCOUNT_SUB_UAF) };
    }
    false
}

#[inline(always)]
unsafe fn shrinker_try_get(shrinker: *mut bindings::shrinker) -> bool {
    unsafe { refcount_inc_not_zero(core::ptr::addr_of_mut!((*shrinker).refcount)) }
}

/// shrinker_put() — upstream static helper, outlined like the -Os pristine.
#[inline(never)]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn shrinker_put(shrinker: *mut bindings::shrinker) {
    if unsafe { refcount_dec_and_test(core::ptr::addr_of_mut!((*shrinker).refcount)) } {
        unsafe { bindings::complete(core::ptr::addr_of_mut!((*shrinker).done)) };
    }
}

/// xchg_nr_deferred_memcg() — MEMCG-off stub.
#[inline(always)]
unsafe fn xchg_nr_deferred_memcg(
    _nid: c_int,
    _shrinker: *mut bindings::shrinker,
    _memcg: *mut bindings::mem_cgroup,
) -> c_long {
    0
}

/// add_nr_deferred_memcg() — MEMCG-off stub.
#[inline(always)]
unsafe fn add_nr_deferred_memcg(
    _nr: c_long,
    _nid: c_int,
    _shrinker: *mut bindings::shrinker,
    _memcg: *mut bindings::mem_cgroup,
) -> c_long {
    0
}

#[inline(always)]
unsafe fn xchg_nr_deferred(
    shrinker: *mut bindings::shrinker,
    sc: *mut bindings::shrink_control,
) -> c_long {
    let mut nid = unsafe { (*sc).nid };
    if unsafe { (*shrinker).flags } & SHRINKER_NUMA_AWARE == 0 {
        nid = 0;
    }
    let memcg = unsafe { (*sc).memcg };
    if !memcg.is_null() && unsafe { (*shrinker).flags } & SHRINKER_MEMCG_AWARE != 0 {
        return unsafe { xchg_nr_deferred_memcg(nid, shrinker, memcg) };
    }
    let base = unsafe { (*shrinker).nr_deferred };
    unsafe { atomic_long_xchg(base.add(nid as usize), 0) }
}

#[inline(always)]
unsafe fn add_nr_deferred(
    nr: c_long,
    shrinker: *mut bindings::shrinker,
    sc: *mut bindings::shrink_control,
) -> c_long {
    let mut nid = unsafe { (*sc).nid };
    if unsafe { (*shrinker).flags } & SHRINKER_NUMA_AWARE == 0 {
        nid = 0;
    }
    let memcg = unsafe { (*sc).memcg };
    if !memcg.is_null() && unsafe { (*shrinker).flags } & SHRINKER_MEMCG_AWARE != 0 {
        return unsafe { add_nr_deferred_memcg(nr, nid, shrinker, memcg) };
    }
    let base = unsafe { (*shrinker).nr_deferred };
    unsafe { atomic_long_add_return(nr, base.add(nid as usize)) }
}

/// do_shrink_slab(), exact signed/unsigned arithmetic transcription.
#[inline(always)]
unsafe fn do_shrink_slab(
    shrinkctl: *mut bindings::shrink_control,
    shrinker: *mut bindings::shrinker,
    priority: c_int,
) -> c_ulong {
    let mut freed: c_ulong = 0;
    let batch_size = if unsafe { (*shrinker).batch } != 0 {
        unsafe { (*shrinker).batch }
    } else {
        SHRINK_BATCH
    };
    let count_cb = unsafe { (*shrinker).count_objects.unwrap_unchecked() };
    let freeable = unsafe { count_cb(shrinker, shrinkctl) } as c_long;
    if freeable == 0 || freeable as c_ulong == SHRINK_EMPTY {
        return freeable as c_ulong;
    }

    let nr = unsafe { xchg_nr_deferred(shrinker, shrinkctl) };
    let delta: u64;
    let seeks = unsafe { (*shrinker).seeks };
    if seeks != 0 {
        let shifted = freeable.wrapping_shr(priority as u32);
        let mut d = (shifted as u64).wrapping_mul(4);
        let div = seeks as u32;
        if div != 0 {
            d /= div as u64;
        }
        delta = d;
    } else {
        delta = (freeable / 2) as u64;
    }

    let mut total_scan = nr.wrapping_shr(priority as u32);
    total_scan = total_scan.wrapping_add(delta as c_long);
    let twice_freeable = freeable.wrapping_mul(2);
    if total_scan > twice_freeable {
        total_scan = twice_freeable;
    }

    let mut scanned: c_long = 0;
    while total_scan >= batch_size || total_scan >= freeable {
        let nr_to_scan_signed = if batch_size < total_scan { batch_size } else { total_scan };
        let nr_to_scan = nr_to_scan_signed as c_ulong;
        unsafe {
            (*shrinkctl).nr_to_scan = nr_to_scan;
            (*shrinkctl).nr_scanned = nr_to_scan;
        }
        let scan_cb = unsafe { (*shrinker).scan_objects.unwrap_unchecked() };
        let ret = unsafe { scan_cb(shrinker, shrinkctl) };
        if ret == SHRINK_STOP {
            break;
        }
        freed = freed.wrapping_add(ret);
        let did = unsafe { (*shrinkctl).nr_scanned } as c_long;
        total_scan = total_scan.wrapping_sub(did);
        scanned = scanned.wrapping_add(did);
    }

    let mut next_deferred = nr
        .wrapping_add(delta as c_long)
        .wrapping_sub(scanned);
    if next_deferred < 0 {
        next_deferred = 0;
    }
    if next_deferred > twice_freeable {
        next_deferred = twice_freeable;
    }
    unsafe { add_nr_deferred(next_deferred, shrinker, shrinkctl) };

    freed
}

/// shrink_slab() — global-shrink lockless RCU traversal; the memcg entry
/// branch is constant-folded away because mem_cgroup_disabled() is true.
///
/// # Safety
///
/// Implements the upstream reclaim contract.
#[no_mangle]
pub unsafe extern "C" fn shrink_slab(
    gfp_mask: bindings::gfp_t,
    nid: c_int,
    memcg: *mut bindings::mem_cgroup,
    priority: c_int,
) -> c_ulong {
    let mut freed: c_ulong = 0;
    unsafe {
        rcu_read_lock();
        let head = core::ptr::addr_of!(shrinker_list_storage) as *mut bindings::list_head;
        let mut pos = core::ptr::read_volatile(core::ptr::addr_of!((*head).next));
        while pos != head {
            let shrinker = (pos as *mut u8).sub(0x60) as *mut bindings::shrinker;
            let mut sc: bindings::shrink_control = core::mem::zeroed();
            sc.gfp_mask = gfp_mask;
            sc.nid = nid;
            sc.memcg = memcg;

            if shrinker_try_get(shrinker) {
                rcu_read_unlock();
                let mut ret = do_shrink_slab(core::ptr::addr_of_mut!(sc), shrinker, priority);
                if ret == SHRINK_EMPTY {
                    ret = 0;
                }
                freed = freed.wrapping_add(ret);
                rcu_read_lock();
                shrinker_put(shrinker);
            }

            pos = core::ptr::read_volatile(core::ptr::addr_of!((*pos).next));
        }
        rcu_read_unlock();
    }
    freed
}

/// shrinker_alloc() — debugfs/MEMCG-off composition.  The variadic cursor is
/// accepted exactly for ABI compatibility but is unused because the debugfs
/// name allocator is the empty inline in this configuration.
///
/// # Safety
///
/// Implements the upstream allocation contract.
#[no_mangle]
pub unsafe extern "C" fn shrinker_alloc(
    flags: c_uint,
    _fmt: *const c_char,
    _args: ...
) -> *mut bindings::shrinker {
    unsafe {
        let shrinker = kzalloc_class(0x78, KMALLOC_INDEX_128) as *mut bindings::shrinker;
        if shrinker.is_null() {
            return core::ptr::null_mut();
        }

        (*shrinker).flags = flags | SHRINKER_ALLOCATED;
        (*shrinker).seeks = DEFAULT_SEEKS;

        if flags & SHRINKER_MEMCG_AWARE != 0 {
            // shrinker_memcg_alloc() is constant -ENOSYS; fall back exactly.
            (*shrinker).flags &= !SHRINKER_MEMCG_AWARE;
        }

        // size = sizeof(atomic_long_t); NUMA awareness multiplies by
        // nr_node_ids == 1 in this configuration.
        let nr_deferred = kzalloc_class(8, KMALLOC_SHIFT_LOW) as *mut bindings::atomic_long_t;
        (*shrinker).nr_deferred = nr_deferred;
        if nr_deferred.is_null() {
            bindings::kfree(shrinker as *const c_void);
            return core::ptr::null_mut();
        }
        shrinker
    }
}

#[inline(always)]
unsafe fn list_add_tail_rcu(new: *mut bindings::list_head, head: *mut bindings::list_head) {
    unsafe {
        let prev = core::ptr::read_volatile(core::ptr::addr_of!((*head).prev));
        if !__list_add_valid_or_report(new, prev, head) {
            return;
        }
        (*new).next = head;
        (*new).prev = prev;
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*prev).next), new);
        core::ptr::write_volatile(core::ptr::addr_of_mut!((*head).prev), new);
    }
}

/// shrinker_register().
///
/// # Safety
///
/// Implements the upstream registration contract.
#[no_mangle]
pub unsafe extern "C" fn shrinker_register(shrinker: *mut bindings::shrinker) {
    unsafe {
        if (*shrinker).flags & SHRINKER_ALLOCATED == 0 {
            bindings::_printk(core::ptr::addr_of!(shrinker_fmt_warn_storage));
            return;
        }

        let mutex = core::ptr::addr_of_mut!(shrinker_mutex_storage);
        bindings::mutex_lock(mutex);
        list_add_tail_rcu(
            core::ptr::addr_of_mut!((*shrinker).list),
            core::ptr::addr_of!(shrinker_list_storage) as *mut bindings::list_head,
        );
        (*shrinker).flags |= SHRINKER_REGISTERED;
        bindings::mutex_unlock(mutex);

        (*shrinker).done.done = 0;
        bindings::__init_swait_queue_head(
            core::ptr::addr_of_mut!((*shrinker).done.wait),
            core::ptr::addr_of!(shrinker_wait_name_storage),
            core::ptr::addr_of_mut!(shrinker_completion_key),
        );
        (*shrinker).refcount.refs.counter = 1;
    }
}

/// shrinker_free_rcu_cb() — container_of(rcu, shrinker, rcu) exact offsets.
#[inline(never)]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn shrinker_free_rcu_cb(head: *mut bindings::callback_head) {
    unsafe {
        let base = (head as *mut u8).sub(0x48) as *mut bindings::shrinker;
        let nr_deferred = core::ptr::read_volatile(core::ptr::addr_of!((*base).nr_deferred));
        bindings::kfree(nr_deferred as *const c_void);
        bindings::kfree(base as *const c_void);
    }
}

#[inline(always)]
unsafe fn list_del_rcu(entry: *mut bindings::list_head) {
    unsafe {
        if __list_del_entry_valid_or_report(entry) {
            let next = (*entry).next;
            let prev = (*entry).prev;
            (*next).prev = prev;
            (*prev).next = next;
        }
        (*entry).prev = LIST_POISON2 as *mut bindings::list_head;
    }
}

/// shrinker_free().
///
/// # Safety
///
/// Implements the upstream teardown contract.
#[no_mangle]
pub unsafe extern "C" fn shrinker_free(shrinker: *mut bindings::shrinker) {
    unsafe {
        if shrinker.is_null() {
            return;
        }
        if (*shrinker).flags & SHRINKER_REGISTERED != 0 {
            shrinker_put(shrinker);
            bindings::wait_for_completion(core::ptr::addr_of_mut!((*shrinker).done));
        }

        let mutex = core::ptr::addr_of_mut!(shrinker_mutex_storage);
        bindings::mutex_lock(mutex);
        if (*shrinker).flags & SHRINKER_REGISTERED != 0 {
            list_del_rcu(core::ptr::addr_of_mut!((*shrinker).list));
            (*shrinker).flags &= !SHRINKER_REGISTERED;
        }
        bindings::mutex_unlock(mutex);

        bindings::call_rcu(
            core::ptr::addr_of_mut!((*shrinker).rcu),
            Some(shrinker_free_rcu_cb),
        );
    }
}

// Static data, strings, export metadata, and addressable records in pristine
// order.  LIST_HEAD is the self-referential quad pair; DEFINE_MUTEX is 24
// zeroed bytes in this configuration, followed by the zero-size completion
// lockdep key label at .bss+0x18.
core::arch::global_asm!(
    ".section .data,\"aw\"",
    ".balign 16",
    ".globl shrinker_list",
    ".type shrinker_list,@object",
    "shrinker_list:",
    ".quad shrinker_list",
    ".quad shrinker_list",
    ".size shrinker_list, .-shrinker_list",
    ".previous",
    ".section .bss,\"aw\",@nobits",
    ".balign 16",
    ".globl shrinker_mutex",
    ".type shrinker_mutex,@object",
    "shrinker_mutex:",
    ".zero 24",
    ".size shrinker_mutex, .-shrinker_mutex",
    "__key.0:",
    ".previous",
    ".section .rodata.str1.1,\"aMS\",@progbits,1",
    "shrinker_fmt_warn:",
    ".asciz \"\\0014Must use shrinker_alloc() to dynamically allocate the shrinker\"",
    "shrinker_wait_name:",
    ".asciz \"&x->wait\"",
    ".previous",
    ".section \".export_symbol\",\"a\"",
    "__export_symbol_shrinker_alloc:",
    ".asciz \"GPL\"",
    ".balign 8",
    ".quad shrinker_alloc",
    "__export_symbol_shrinker_register:",
    ".asciz \"GPL\"",
    ".balign 8",
    ".quad shrinker_register",
    "__export_symbol_shrinker_free:",
    ".asciz \"GPL\"",
    ".balign 8",
    ".quad shrinker_free",
    ".previous",
    ".section \".discard.addressable\",\"aw\"",
    ".balign 8",
    "__UNIQUE_ID_addressable_shrinker_free_489:",
    ".quad shrinker_free",
    "__UNIQUE_ID_addressable_shrinker_register_488:",
    ".quad shrinker_register",
    "__UNIQUE_ID_addressable_shrinker_alloc_487:",
    ".quad shrinker_alloc",
    ".previous",
    options(att_syntax),
);
