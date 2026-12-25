// SPDX-License-Identifier: GPL-2.0
#![allow(improper_ctypes)]
//! mm/mmzone.c — exact Rust transcription.
//!
//! management codes for pgdats, zones and page flags.
//!
//! Config-verified compositions (documented per program traceability rules):
//! - CONFIG_NUMA unset: NODE_DATA(nid) = &contig_page_data inline;
//!   first_online_node = 0 constant; next_online_node(nid) = MAX_NUMNODES
//!   constant (nodemask.h preprocessor resolution verified) — hence
//!   next_online_pgdat always returns NULL, with the constant-fold chain
//!   documented rather than shortcut.
//! - MAX_NUMNODES = 1, MAX_NR_ZONES = 3 (bindings-verified).
//! - zswap_lruvec_state_init / lru_gen_init_lruvec: empty inline stubs
//!   (CONFIG_ZSWAP/CONFIG_LRU_GEN unset) — documented eliminations.
//! - CONFIG_NUMA_BALANCING unset: folio_xchg_last_cpupid compiles out.
//! - zone_in_nodemask: NUMA-unset variant is constant-true — preserved in
//!   structure with the constant documented.
//! - list_del composition: __list_del_entry neighbour-writes then
//!   LIST_POISON1/2 writes; POISON_POINTER_DELTA = ILLEGAL_POINTER_VALUE
//!   = 0xdead000000000000 (config-verified).
//! - spin_lock_init stringification: the macro passes the literal argument
//!   text — "&lruvec->lru_lock" / "&lruvec->cost_lock" exactly.

use kernel::ffi::{c_int, c_ulong, c_void};

#[allow(unused_imports)]
use kernel::bindings;

extern "C" {
    fn __list_del_entry_valid_or_report(entry: *mut bindings::list_head) -> bool;
    static mut contig_page_data: bindings::pglist_data;
    fn memset(s: *mut c_void, c: c_int, n: c_ulong) -> *mut c_void;
    #[link_name = "rust_helper___spin_lock_init"]
    fn spin_lock_init_shim(lock: *mut bindings::spinlock_t,
                           name: *const kernel::ffi::c_char,
                           key: *mut c_void);
}

const MAX_NUMNODES_C: c_int = 1;
const MAX_NR_ZONES_C: usize = 3;
const NR_LRU_LISTS_C: usize = 5;
const LRU_UNEVICTABLE_C: usize = 4;
const LIST_POISON1: *mut c_void = 0xdead000000000100usize as *mut c_void;
const LIST_POISON2: *mut c_void = 0xdead000000000122usize as *mut c_void;

// lock_class_key empty in this config — ABI-satisfaction static (batch-0200
// precedent).
static mut LOCK_KEY: u8 = 0;

/// NODE_DATA(nid) — NUMA-unset inline: always &contig_page_data.
#[inline]
unsafe fn node_data(_nid: c_int) -> *mut bindings::pglist_data {
    core::ptr::addr_of_mut!(contig_page_data)
}

#[no_mangle]
/// first_online_pgdat — the first (only) online node's pgdat.
pub unsafe extern "C" fn first_online_pgdat() -> *mut bindings::pglist_data {
    // first_online_node = 0 constant in this config (nodemask.h verified)
    unsafe { node_data(0) }
}

#[no_mangle]
/// next_online_pgdat — iterate online pgdats.
pub unsafe extern "C" fn next_online_pgdat(pgdat: *mut bindings::pglist_data) -> *mut bindings::pglist_data {
    // next_online_node(nid) = MAX_NUMNODES constant in this config — the
    // comparison is therefore always true and the function always returns
    // NULL; structure preserved exactly with the constant-fold documented.
    // next_online_node(pgdat->node_id) = MAX_NUMNODES — the macro
    // DISCARDS its argument textually, so pgdat->node_id is never even
    // evaluated upstream; no read is transcribed here (exact).
    let _ = pgdat; // parameter upstream-referenced only by the dead macro argument
    let nid = MAX_NUMNODES_C;
    if nid == MAX_NUMNODES_C {
        return core::ptr::null_mut();
    }
    unsafe { node_data(nid) }
}

/// next_zone - helper magic for for_each_zone()
#[no_mangle]
pub unsafe extern "C" fn next_zone(zone: *mut bindings::zone) -> *mut bindings::zone {
    let mut zone = zone;
    let mut pgdat = unsafe { (*zone).zone_pgdat };

    // zone < pgdat->node_zones + MAX_NR_ZONES - 1 — pointer comparison on
    // the embedded array exactly as upstream.
    let zones_base = unsafe { core::ptr::addr_of_mut!((*pgdat).node_zones) as *mut bindings::zone };
    if (zone as usize) < unsafe { zones_base.add(MAX_NR_ZONES_C - 1) } as usize {
        zone = unsafe { zone.add(1) };
    } else {
        pgdat = unsafe { next_online_pgdat(pgdat) };
        if !pgdat.is_null() {
            zone = unsafe { core::ptr::addr_of_mut!((*pgdat).node_zones) as *mut bindings::zone };
        } else {
            zone = core::ptr::null_mut();
        }
    }
    zone
}

/// zone_in_nodemask — NUMA-unset constant-true variant; structure preserved
/// with the constant documented (the parameter is upstream-meaningful only
/// under CONFIG_NUMA).
#[inline]
unsafe fn zone_in_nodemask(_zone: *const bindings::zone, _nodes: *const c_void) -> bool {
    true
}

/// zonelist_zone_idx(z) = z->zone_idx; zonelist_zone(z) = z->zone.
/// Returns the next zone at or below highest_zoneidx in a zonelist
#[no_mangle]
pub unsafe extern "C" fn __next_zones_zonelist(
    mut z: *mut bindings::zoneref,
    highest_zoneidx: c_int,
    nodes: *const c_void,
) -> *mut bindings::zoneref {
    // Find the next suitable zone to use for the allocation.
    // Only filter based on nodemask if it's set
    if nodes.is_null() {
        while unsafe { (*z).zone_idx } > highest_zoneidx {
            z = unsafe { z.add(1) };
        }
    } else {
        // zone_in_nodemask is constant-true in this config — !true is
        // false, so the second disjunct never fires; structure exact.
        while unsafe { (*z).zone_idx } > highest_zoneidx
            || !unsafe { zone_in_nodemask((*z).zone, nodes) }
        {
            z = unsafe { z.add(1) };
        }
    }

    z
}

/// list_del exact composition: neighbour-writes then poison.
#[inline]
unsafe fn list_del_exact(entry: *mut bindings::list_head) {
    unsafe {
        // list_del(entry) exact composition, CONFIG_DEBUG_LIST=y:
        // __list_del_entry guards the unlink with the live validity check
        // (early return is INNER-scoped); the poison writes afterwards are
        // unconditional exactly as upstream — object-verified control-flow
        // shape (batch-0212/0213 evidence).
        //   if valid: next->prev = prev;    — plain write
        //             WRITE_ONCE(prev->next, next);  — volatile write
        //   always:   entry->next = LIST_POISON1; entry->prev = LIST_POISON2;
        if __list_del_entry_valid_or_report(entry) {
            let next = (*entry).next;
            let prev = (*entry).prev;
            (*next).prev = prev;
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*prev).next), next);
        }
        (*entry).next = LIST_POISON1 as *mut bindings::list_head;
        (*entry).prev = LIST_POISON2 as *mut bindings::list_head;
    }
}

#[no_mangle]
/// lruvec_init — initialize an LRU vector.
pub unsafe extern "C" fn lruvec_init(lruvec: *mut bindings::lruvec) {
    unsafe {
        memset(lruvec as *mut c_void, 0, core::mem::size_of::<bindings::lruvec>() as c_ulong);
        spin_lock_init_shim(core::ptr::addr_of_mut!((*lruvec).lru_lock),
                            b"&lruvec->lru_lock\0".as_ptr(),
                            core::ptr::addr_of_mut!(LOCK_KEY) as *mut c_void);
        spin_lock_init_shim(core::ptr::addr_of_mut!((*lruvec).cost_lock),
                            b"&lruvec->cost_lock\0".as_ptr(),
                            core::ptr::addr_of_mut!(LOCK_KEY) as *mut c_void);
        // zswap_lruvec_state_init / lru_gen_init_lruvec — empty inline
        // stubs in this config (documented eliminations).

        // for_each_lru(lru) INIT_LIST_HEAD(&lruvec->lists[lru])
        let base = core::ptr::addr_of_mut!((*lruvec).lists) as *mut bindings::list_head;
        let mut i = 0usize;
        while i < NR_LRU_LISTS_C {
            let head = base.add(i);
            (*head).next = head;
            (*head).prev = head;
            i += 1;
        }
        // The "Unevictable LRU" is imaginary: poison its list head exactly.
        list_del_exact(base.add(LRU_UNEVICTABLE_C));
    }
}
