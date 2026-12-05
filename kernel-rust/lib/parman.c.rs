// SPDX-License-Identifier: BSD-3-Clause OR GPL-2.0
// Copyright (c) 2017 Mellanox Technologies. All rights reserved.
// Copyright (c) 2017 Jiri Pirko <jiri@mellanox.com>

//! Pure-Rust migration of lib/parman.c — exact upstream transcription.
//! Canonical source: kernel-rust/lib/parman.c.rs

use kernel::prelude::*;
use kernel::bindings;
use core::ffi::c_void;
use core::ffi::c_int;

module! {
    type: ParmanImpl,
    name: "parman",
    authors: ["Jiri Pirko <jiri@mellanox.com>"],
    description: "Priority-based array manager",
    license: "Dual BSD/GPL",
}

struct ParmanImpl;

impl kernel::Module for ParmanImpl {
    fn init(_module: &kernel::ThisModule) -> core::result::Result<Self, kernel::error::Error> {
        Ok(ParmanImpl)
    }
}

// struct parman is defined in parman.c upstream (opaque in the header) —
// layout owned by this file; exact upstream field order.
#[repr(C)]
/// Opaque parman instance state, layout-private to this implementation as upstream.
pub struct Parman {
    ops: *const bindings::parman_ops,
    priv_: *mut c_void,
    algo: *const ParmanAlgo,
    count: usize,
    limit_count: usize,
    prio_list: bindings::list_head,
}

#[repr(C)]
struct ParmanAlgo {
    item_add: unsafe fn(*mut Parman, *mut bindings::parman_prio, *mut bindings::parman_item) -> c_int,
    item_remove: unsafe fn(*mut Parman, *mut bindings::parman_prio, *mut bindings::parman_item),
}

// ---- list.h primitive bindings ----
//
// The mutating circular-list operations are upstream static-inline primitives
// with config-dependent corruption checks and poison semantics. They are
// therefore bound exactly through rust/helpers/list.c rather than approximated
// in Rust. Read-only empty/iteration/container_of expansion and all parman
// priority-array control flow remain in Rust.

#[inline(always)]
unsafe fn init_list_head(list: *mut bindings::list_head) {
    // SAFETY: exact primitive binding; caller provides a valid list head.
    unsafe { bindings::INIT_LIST_HEAD(list) };
}

#[inline(always)]
unsafe fn list_empty(list: *const bindings::list_head) -> bool {
    unsafe { (*list).next == list as *mut bindings::list_head }
}

#[inline(always)]
unsafe fn list_add_tail(new: *mut bindings::list_head, head: *mut bindings::list_head) {
    // SAFETY: exact primitive binding; caller upholds list ownership/locking.
    unsafe { bindings::list_add_tail(new, head) };
}

#[inline(always)]
unsafe fn list_del(entry: *mut bindings::list_head) {
    // SAFETY: exact primitive binding; caller upholds list membership/locking.
    unsafe { bindings::list_del(entry) };
}

#[inline(always)]
unsafe fn list_move(list: *mut bindings::list_head, head: *mut bindings::list_head) {
    // SAFETY: exact primitive binding; caller upholds list membership/locking.
    unsafe { bindings::list_move(list, head) };
}

#[inline(always)]
unsafe fn list_move_tail(list: *mut bindings::list_head, head: *mut bindings::list_head) {
    // SAFETY: exact primitive binding; caller upholds list membership/locking.
    unsafe { bindings::list_move_tail(list, head) };
}

#[inline(always)]
unsafe fn list_replace(old: *mut bindings::list_head, new: *mut bindings::list_head) {
    // SAFETY: exact primitive binding; caller upholds list replacement contract.
    unsafe { bindings::list_replace(old, new) };
}

// container_of for parman_prio.list / parman_item.list
#[inline(always)]
unsafe fn prio_from_list(list: *mut bindings::list_head) -> *mut bindings::parman_prio {
    unsafe {
        let off = core::mem::offset_of!(bindings::parman_prio, list);
        (list as *mut u8).sub(off) as *mut bindings::parman_prio
    }
}

#[inline(always)]
unsafe fn item_from_list(list: *mut bindings::list_head) -> *mut bindings::parman_item {
    unsafe {
        let off = core::mem::offset_of!(bindings::parman_item, list);
        (list as *mut u8).sub(off) as *mut bindings::parman_item
    }
}

// ---- upstream implementation ----

unsafe fn parman_enlarge(parman: *mut Parman) -> c_int {
    unsafe {
        let new_count = (*parman).limit_count.wrapping_add((*(*parman).ops).resize_step);
        let resize = (*(*parman).ops).resize.unwrap();
        let err = resize((*parman).priv_, new_count);
        if err != 0 {
            return err;
        }
        (*parman).limit_count = new_count;
        0
    }
}

unsafe fn parman_shrink(parman: *mut Parman) -> c_int {
    unsafe {
        let new_count = (*parman).limit_count.wrapping_sub((*(*parman).ops).resize_step);
        if new_count < (*(*parman).ops).base_count {
            return 0;
        }
        let resize = (*(*parman).ops).resize.unwrap();
        let err = resize((*parman).priv_, new_count);
        if err != 0 {
            return err;
        }
        (*parman).limit_count = new_count;
        0
    }
}

#[inline(always)]
unsafe fn parman_prio_used(prio: *mut bindings::parman_prio) -> bool {
    unsafe { !list_empty(&mut (*prio).item_list) }
}

#[inline(always)]
unsafe fn parman_prio_first_item(prio: *mut bindings::parman_prio) -> *mut bindings::parman_item {
    unsafe { item_from_list((*prio).item_list.next) }
}

#[inline(always)]
unsafe fn parman_prio_first_index(prio: *mut bindings::parman_prio) -> usize {
    unsafe { (*parman_prio_first_item(prio)).index }
}

#[inline(always)]
unsafe fn parman_prio_last_item(prio: *mut bindings::parman_prio) -> *mut bindings::parman_item {
    unsafe { item_from_list((*prio).item_list.prev) }
}

#[inline(always)]
unsafe fn parman_prio_last_index(prio: *mut bindings::parman_prio) -> usize {
    unsafe { (*parman_prio_last_item(prio)).index }
}

unsafe fn parman_lsort_new_index_find(parman: *mut Parman, prio: *mut bindings::parman_prio) -> usize {
    unsafe {
        // list_for_each_entry_from_reverse(prio, &parman->prio_list, list)
        // exact macro semantics: the starting entry IS the first iterated entry
        let head = &mut (*parman).prio_list as *mut bindings::list_head;
        // Iterate over list nodes rather than fabricating a container pointer
        // for the head. This is the exact inclusive from-reverse macro walk.
        let mut node = &mut (*prio).list as *mut bindings::list_head;
        while node != head {
            let p = prio_from_list(node);
            if parman_prio_used(p) {
                return parman_prio_last_index(p).wrapping_add(1);
            }
            node = (*node).prev;
        }
        0
    }
}

#[inline(always)]
unsafe fn parman_prio_move(parman: *mut Parman, item: *mut bindings::parman_item, to_index: usize, count: usize) {
    unsafe {
        let mv = (*(*parman).ops).move_.unwrap();
        mv((*parman).priv_, (*item).index, to_index, count);
    }
}

unsafe fn parman_prio_shift_down(parman: *mut Parman, prio: *mut bindings::parman_prio) {
    unsafe {
        if !parman_prio_used(prio) {
            return;
        }
        let item = parman_prio_first_item(prio);
        let to_index = parman_prio_last_index(prio).wrapping_add(1);
        parman_prio_move(parman, item, to_index, 1);
        list_move_tail(&mut (*item).list, &mut (*prio).item_list);
        (*item).index = to_index;
    }
}

unsafe fn parman_prio_shift_up(parman: *mut Parman, prio: *mut bindings::parman_prio) {
    unsafe {
        if !parman_prio_used(prio) {
            return;
        }
        let item = parman_prio_last_item(prio);
        let to_index = parman_prio_first_index(prio).wrapping_sub(1);
        parman_prio_move(parman, item, to_index, 1);
        list_move(&mut (*item).list, &mut (*prio).item_list);
        (*item).index = to_index;
    }
}

unsafe fn parman_prio_item_remove(parman: *mut Parman, prio: *mut bindings::parman_prio, item: *mut bindings::parman_item) {
    unsafe {
        let last_item = parman_prio_last_item(prio);
        if last_item == item {
            list_del(&mut (*item).list);
            return;
        }
        let to_index = (*item).index;
        parman_prio_move(parman, last_item, to_index, 1);
        list_del(&mut (*last_item).list);
        list_replace(&mut (*item).list, &mut (*last_item).list);
        (*last_item).index = to_index;
    }
}

unsafe fn parman_lsort_item_add(parman: *mut Parman, prio: *mut bindings::parman_prio, item: *mut bindings::parman_item) -> c_int {
    unsafe {
        if (*parman).count.wrapping_add(1) > (*parman).limit_count {
            let err = parman_enlarge(parman);
            if err != 0 {
                return err;
            }
        }
        let new_index = parman_lsort_new_index_find(parman, prio);
        // list_for_each_entry_reverse(prio2, &parman->prio_list, list)
        let head = &mut (*parman).prio_list as *mut bindings::list_head;
        let mut pos = (*head).prev;
        while pos != head {
            let prio2 = prio_from_list(pos);
            if prio2 == prio {
                break;
            }
            parman_prio_shift_down(parman, prio2);
            pos = (*pos).prev;
        }
        (*item).index = new_index;
        list_add_tail(&mut (*item).list, &mut (*prio).item_list);
        (*parman).count += 1;
        0
    }
}

unsafe fn parman_lsort_item_remove(parman: *mut Parman, prio: *mut bindings::parman_prio, item: *mut bindings::parman_item) {
    unsafe {
        parman_prio_item_remove(parman, prio, item);
        // list_for_each_entry_continue(prio, &parman->prio_list, list)
        let head = &mut (*parman).prio_list as *mut bindings::list_head;
        let mut pos = (*prio).list.next;
        while pos != head {
            let p = prio_from_list(pos);
            parman_prio_shift_up(parman, p);
            pos = (*pos).next;
        }
        (*parman).count -= 1;
        if (*parman).limit_count.wrapping_sub((*parman).count) >= (*(*parman).ops).resize_step {
            parman_shrink(parman);
        }
    }
}

static PARMAN_LSORT: ParmanAlgo = ParmanAlgo {
    item_add: parman_lsort_item_add,
    item_remove: parman_lsort_item_remove,
};

// Upstream: static const struct parman_algo *parman_algos[] = { &parman_lsort };
struct ParmanAlgoTable([*const ParmanAlgo; 1]);

// SAFETY: the table and the immutable static algorithm objects it references
// are never mutated after initialization, exactly as upstream static const data.
unsafe impl Sync for ParmanAlgoTable {}

static PARMAN_ALGOS: ParmanAlgoTable = ParmanAlgoTable([&PARMAN_LSORT]);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn parman_create(ops: *const bindings::parman_ops, priv_: *mut c_void) -> *mut bindings::parman {
    unsafe {
        let parman = bindings::parman_kzalloc_obj(core::mem::size_of::<Parman>()) as *mut Parman;
        if parman.is_null() {
            return core::ptr::null_mut();
        }
        init_list_head(&mut (*parman).prio_list);
        (*parman).ops = ops;
        (*parman).priv_ = priv_;
        (*parman).limit_count = (*ops).base_count;
        (*parman).algo = PARMAN_ALGOS.0[(*ops).algo as usize];
        parman as *mut bindings::parman
    }
}
kernel::export_c_symbol!(parman_create);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn parman_destroy(parman: *mut bindings::parman) {
    unsafe {
        let p = parman as *mut Parman;
        bindings::parman_warn_on(!list_empty(&mut (*p).prio_list));
        bindings::kfree(parman as *const c_void);
    }
}
kernel::export_c_symbol!(parman_destroy);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn parman_prio_init(parman: *mut bindings::parman, prio: *mut bindings::parman_prio, priority: usize) {
    unsafe {
        let p = parman as *mut Parman;
        init_list_head(&mut (*prio).item_list);
        (*prio).priority = priority;
        // list_for_each(pos, &parman->prio_list) — find first prio2 with higher priority
        let head = &mut (*p).prio_list as *mut bindings::list_head;
        let mut pos = (*head).next;
        while pos != head {
            let prio2 = prio_from_list(pos);
            if (*prio2).priority > (*prio).priority {
                break;
            }
            pos = (*pos).next;
        }
        list_add_tail(&mut (*prio).list, pos);
    }
}
kernel::export_c_symbol!(parman_prio_init);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn parman_prio_fini(prio: *mut bindings::parman_prio) {
    unsafe {
        bindings::parman_warn_on(parman_prio_used(prio));
        list_del(&mut (*prio).list);
    }
}
kernel::export_c_symbol!(parman_prio_fini);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn parman_item_add(parman: *mut bindings::parman, prio: *mut bindings::parman_prio, item: *mut bindings::parman_item) -> c_int {
    unsafe {
        let p = parman as *mut Parman;
        ((*(*p).algo).item_add)(p, prio, item)
    }
}
kernel::export_c_symbol!(parman_item_add);

/// # Safety
/// Upstream contract.
#[export]
pub unsafe extern "C" fn parman_item_remove(parman: *mut bindings::parman, prio: *mut bindings::parman_prio, item: *mut bindings::parman_item) {
    unsafe {
        let p = parman as *mut Parman;
        ((*(*p).algo).item_remove)(p, prio, item)
    }
}
kernel::export_c_symbol!(parman_item_remove);

#[cfg(CONFIG_KUNIT = "y")]
#[kunit_tests(parman_rust)]
mod tests {
    use super::*;
    // test bed implementing parman_ops over a simple array of indices
    const MAX_ITEMS: usize = 64;
    struct TestBed {
        slots: [usize; MAX_ITEMS],
        count: usize,
    }

    unsafe extern "C" fn test_resize(priv_: *mut c_void, new_count: usize) -> core::ffi::c_int {
        unsafe {
            if new_count as usize > MAX_ITEMS {
                return -12;
            }
            (*(priv_ as *mut TestBed)).count = new_count;
            0
        }
    }

    unsafe extern "C" fn test_move(priv_: *mut c_void, from: usize, to: usize, count: usize) {
        unsafe {
            let bed = priv_ as *mut TestBed;
            for i in 0..count as usize {
                (*bed).slots[to as usize + i] = (*bed).slots[from as usize + i];
                (*bed).slots[from as usize + i] = 0;
            }
        }
    }

    #[test]
    fn parman_basic_exact() {
        unsafe {
            let mut bed: TestBed = core::mem::zeroed();
            let ops = bindings::parman_ops {
                base_count: 8,
                resize_step: 8,
                resize: Some(test_resize as _),
                move_: Some(test_move as _),
                algo: 0, // PARMAN_ALGO_TYPE_LSORT
            };
            let parman = parman_create(&ops, &mut bed as *mut TestBed as *mut c_void);
            assert!(!parman.is_null());
            let mut prio1: bindings::parman_prio = core::mem::zeroed();
            let mut prio2: bindings::parman_prio = core::mem::zeroed();
            parman_prio_init(parman, &mut prio1, 20);
            parman_prio_init(parman, &mut prio2, 10);
            let mut items: [bindings::parman_item; 6] = core::mem::zeroed();
            // add 3 items to prio1 (lower priority) — indices 0,1,2
            for i in 0..3 {
                assert_eq!(parman_item_add(parman, &mut prio1, &mut items[i]), 0);
            }
            // add 2 items to prio2 (higher priority) — should go to indices 0,1 shifting prio1 down
            for i in 3..5 {
                assert_eq!(parman_item_add(parman, &mut prio2, &mut items[i]), 0);
            }
            // exact lsort rotation semantics: each shift_down moves the FIRST item
            // to last_index+1 — one item per prio per insertion.
            // after 2 prio2 insertions: prio2 i3@0,i4@1; prio1 i2@2,i0@3,i1@4
            assert_eq!(items[3].index, 0);
            assert_eq!(items[4].index, 1);
            assert_eq!(items[2].index, 2);
            assert_eq!(items[0].index, 3);
            assert_eq!(items[1].index, 4);
            // remove prio2 first item: i4 moves to idx0; shift_up rotates prio1
            // last item (i1@4) to first-1=1 — prio1 becomes i1@1,i2@2,i0@3
            parman_item_remove(parman, &mut prio2, &mut items[3]);
            assert_eq!(items[4].index, 0);
            assert_eq!(items[1].index, 1);
            assert_eq!(items[2].index, 2);
            assert_eq!(items[0].index, 3);
            parman_item_remove(parman, &mut prio2, &mut items[4]);
            parman_item_remove(parman, &mut prio1, &mut items[0]);
            parman_item_remove(parman, &mut prio1, &mut items[1]);
            parman_item_remove(parman, &mut prio1, &mut items[2]);
            parman_prio_fini(&mut prio2);
            parman_prio_fini(&mut prio1);
            parman_destroy(parman);
        }
    }
}
