// SPDX-License-Identifier: GPL-2.0-only
//! mm/show_mem.c — exact Rust transcription.
//!
//! Config-verified compositions for this build:
//! - CONFIG_NUMA, CONFIG_HIGHMEM, CONFIG_CMA, CONFIG_TRANSPARENT_HUGEPAGE,
//!   CONFIG_MEMORY_FAILURE, CONFIG_MEM_ALLOC_PROFILING, CONFIG_HUGETLB_PAGE,
//!   and CONFIG_SWAP are off.  Their branches and helper calls compile away.
//! - CONFIG_BUG is off, so VM/WARN machinery has no object representation.
//! - Node statistics are the !NUMA global vm_node_stat/vm_zone_stat reads,
//!   with SMP negative-to-zero clamping.
//! - zone size is 0x4c0; key object-verified field offsets are watermark 0x0,
//!   boost 0x20, per-cpu pageset 0x58, managed 0x80, present 0x90, name 0x98,
//!   free_area 0xc0, lock 0x3e0, and vm_stat 0x440.  pglist_data.node_id is
//!   0xea0.  per_cpu_pages.count is at 0x4.
//! - printk continuation strings carry the exact KERN_CONT byte sequence
//!   01 'c'; the complete mergeable string pool is preserved below.

#![allow(missing_docs)]
#![allow(improper_ctypes)]

use kernel::bindings;
use kernel::ffi::{c_char, c_int, c_long, c_uint, c_ulong};

const SHOW_MEM_FILTER_NODES: c_uint = 1;
const MAX_NR_ZONES_C: usize = 3;
const MIGRATE_TYPES_C: usize = 4;
const NR_PAGE_ORDERS_C: usize = 11;
const ZONE_SIZE: usize = 0x4c0;
const NR_CPUS_C: usize = 2;
const PAGE_SIZE_C: c_ulong = 0x1000;

const NR_FREE_PAGES: usize = 0;
const NR_ZONE_INACTIVE_ANON: usize = 2;
const NR_ZONE_ACTIVE_ANON: usize = 3;
const NR_ZONE_INACTIVE_FILE: usize = 4;
const NR_ZONE_ACTIVE_FILE: usize = 5;
const NR_ZONE_UNEVICTABLE: usize = 6;
const NR_ZONE_WRITE_PENDING: usize = 7;
const NR_MLOCK: usize = 8;
const NR_FREE_CMA_PAGES: usize = 9;

const NR_INACTIVE_ANON: usize = 0;
const NR_ACTIVE_ANON: usize = 1;
const NR_INACTIVE_FILE: usize = 2;
const NR_ACTIVE_FILE: usize = 3;
const NR_UNEVICTABLE: usize = 4;
const NR_SLAB_RECLAIMABLE_B: usize = 5;
const NR_SLAB_UNRECLAIMABLE_B: usize = 6;
const NR_ISOLATED_ANON: usize = 7;
const NR_ISOLATED_FILE: usize = 8;
const NR_FILE_MAPPED: usize = 18;
const NR_FILE_PAGES: usize = 19;
const NR_FILE_DIRTY: usize = 20;
const NR_WRITEBACK: usize = 21;
const NR_SHMEM: usize = 22;
const NR_KERNEL_MISC_RECLAIMABLE: usize = 33;
const NR_KERNEL_STACK_KB: usize = 37;
const NR_PAGETABLE: usize = 38;
const NR_SECONDARY_PAGETABLE: usize = 39;
const NR_BALLOON_PAGES: usize = 59;
const NR_GPU_ACTIVE: usize = 61;
const NR_GPU_RECLAIM: usize = 62;

unsafe extern "C" {
    fn _printk(fmt: *const c_char, ...) -> c_int;
}

#[no_mangle]
#[link_section = ".data..read_mostly"]
pub static mut totalcma_pages: c_ulong = 0;

#[no_mangle]
#[link_section = ".data..read_mostly"]
pub static mut totalreserve_pages: c_ulong = 0;

#[no_mangle]
#[link_section = ".data..read_mostly"]
pub static mut _totalram_pages: bindings::atomic_long_t = bindings::atomic_long_t { counter: 0 };

/// Exact concatenated .rodata.str1.1 bytes, in pristine order.
#[link_section = ".rodata.str1.1"]
static SHOW_MEM_STRINGS: [u8; 1166] = *b"\x79\x65\x73\x00\x6e\x6f\x00\x61\x63\x74\x69\x76\x65\x5f\x61\x6e\x6f\x6e\x3a\x25\x6c\x75\x20\x69\x6e\x61\x63\x74\x69\x76\x65\x5f\x61\x6e\x6f\x6e\x3a\x25\x6c\x75\x20\x69\x73\x6f\x6c\x61\x74\x65\x64\x5f\x61\x6e\x6f\x6e\x3a\x25\x6c\x75\x0a\x20\x61\x63\x74\x69\x76\x65\x5f\x66\x69\x6c\x65\x3a\x25\x6c\x75\x20\x69\x6e\x61\x63\x74\x69\x76\x65\x5f\x66\x69\x6c\x65\x3a\x25\x6c\x75\x20\x69\x73\x6f\x6c\x61\x74\x65\x64\x5f\x66\x69\x6c\x65\x3a\x25\x6c\x75\x0a\x20\x75\x6e\x65\x76\x69\x63\x74\x61\x62\x6c\x65\x3a\x25\x6c\x75\x20\x64\x69\x72\x74\x79\x3a\x25\x6c\x75\x20\x77\x72\x69\x74\x65\x62\x61\x63\x6b\x3a\x25\x6c\x75\x0a\x20\x73\x6c\x61\x62\x5f\x72\x65\x63\x6c\x61\x69\x6d\x61\x62\x6c\x65\x3a\x25\x6c\x75\x20\x73\x6c\x61\x62\x5f\x75\x6e\x72\x65\x63\x6c\x61\x69\x6d\x61\x62\x6c\x65\x3a\x25\x6c\x75\x0a\x20\x6d\x61\x70\x70\x65\x64\x3a\x25\x6c\x75\x20\x73\x68\x6d\x65\x6d\x3a\x25\x6c\x75\x20\x70\x61\x67\x65\x74\x61\x62\x6c\x65\x73\x3a\x25\x6c\x75\x0a\x20\x73\x65\x63\x5f\x70\x61\x67\x65\x74\x61\x62\x6c\x65\x73\x3a\x25\x6c\x75\x20\x62\x6f\x75\x6e\x63\x65\x3a\x25\x6c\x75\x0a\x20\x6b\x65\x72\x6e\x65\x6c\x5f\x6d\x69\x73\x63\x5f\x72\x65\x63\x6c\x61\x69\x6d\x61\x62\x6c\x65\x3a\x25\x6c\x75\x0a\x20\x66\x72\x65\x65\x3a\x25\x6c\x75\x20\x66\x72\x65\x65\x5f\x70\x63\x70\x3a\x25\x6c\x75\x20\x66\x72\x65\x65\x5f\x63\x6d\x61\x3a\x25\x6c\x75\x0a\x00\x4e\x6f\x64\x65\x20\x25\x64\x20\x61\x63\x74\x69\x76\x65\x5f\x61\x6e\x6f\x6e\x3a\x25\x6c\x75\x6b\x42\x20\x69\x6e\x61\x63\x74\x69\x76\x65\x5f\x61\x6e\x6f\x6e\x3a\x25\x6c\x75\x6b\x42\x20\x61\x63\x74\x69\x76\x65\x5f\x66\x69\x6c\x65\x3a\x25\x6c\x75\x6b\x42\x20\x69\x6e\x61\x63\x74\x69\x76\x65\x5f\x66\x69\x6c\x65\x3a\x25\x6c\x75\x6b\x42\x20\x75\x6e\x65\x76\x69\x63\x74\x61\x62\x6c\x65\x3a\x25\x6c\x75\x6b\x42\x20\x69\x73\x6f\x6c\x61\x74\x65\x64\x28\x61\x6e\x6f\x6e\x29\x3a\x25\x6c\x75\x6b\x42\x20\x69\x73\x6f\x6c\x61\x74\x65\x64\x28\x66\x69\x6c\x65\x29\x3a\x25\x6c\x75\x6b\x42\x20\x6d\x61\x70\x70\x65\x64\x3a\x25\x6c\x75\x6b\x42\x20\x64\x69\x72\x74\x79\x3a\x25\x6c\x75\x6b\x42\x20\x77\x72\x69\x74\x65\x62\x61\x63\x6b\x3a\x25\x6c\x75\x6b\x42\x20\x73\x68\x6d\x65\x6d\x3a\x25\x6c\x75\x6b\x42\x20\x6b\x65\x72\x6e\x65\x6c\x5f\x73\x74\x61\x63\x6b\x3a\x25\x6c\x75\x6b\x42\x20\x70\x61\x67\x65\x74\x61\x62\x6c\x65\x73\x3a\x25\x6c\x75\x6b\x42\x20\x73\x65\x63\x5f\x70\x61\x67\x65\x74\x61\x62\x6c\x65\x73\x3a\x25\x6c\x75\x6b\x42\x20\x61\x6c\x6c\x5f\x75\x6e\x72\x65\x63\x6c\x61\x69\x6d\x61\x62\x6c\x65\x3f\x20\x25\x73\x20\x42\x61\x6c\x6c\x6f\x6f\x6e\x3a\x25\x6c\x75\x6b\x42\x20\x67\x70\x75\x5f\x61\x63\x74\x69\x76\x65\x3a\x25\x6c\x75\x6b\x42\x20\x67\x70\x75\x5f\x72\x65\x63\x6c\x61\x69\x6d\x3a\x25\x6c\x75\x6b\x42\x0a\x00\x01\x63\x25\x73\x20\x66\x72\x65\x65\x3a\x25\x6c\x75\x6b\x42\x20\x62\x6f\x6f\x73\x74\x3a\x25\x6c\x75\x6b\x42\x20\x6d\x69\x6e\x3a\x25\x6c\x75\x6b\x42\x20\x6c\x6f\x77\x3a\x25\x6c\x75\x6b\x42\x20\x68\x69\x67\x68\x3a\x25\x6c\x75\x6b\x42\x20\x72\x65\x73\x65\x72\x76\x65\x64\x5f\x68\x69\x67\x68\x61\x74\x6f\x6d\x69\x63\x3a\x25\x6c\x75\x6b\x42\x20\x66\x72\x65\x65\x5f\x68\x69\x67\x68\x61\x74\x6f\x6d\x69\x63\x3a\x25\x6c\x75\x6b\x42\x20\x61\x63\x74\x69\x76\x65\x5f\x61\x6e\x6f\x6e\x3a\x25\x6c\x75\x6b\x42\x20\x69\x6e\x61\x63\x74\x69\x76\x65\x5f\x61\x6e\x6f\x6e\x3a\x25\x6c\x75\x6b\x42\x20\x61\x63\x74\x69\x76\x65\x5f\x66\x69\x6c\x65\x3a\x25\x6c\x75\x6b\x42\x20\x69\x6e\x61\x63\x74\x69\x76\x65\x5f\x66\x69\x6c\x65\x3a\x25\x6c\x75\x6b\x42\x20\x75\x6e\x65\x76\x69\x63\x74\x61\x62\x6c\x65\x3a\x25\x6c\x75\x6b\x42\x20\x77\x72\x69\x74\x65\x70\x65\x6e\x64\x69\x6e\x67\x3a\x25\x6c\x75\x6b\x42\x20\x7a\x73\x70\x61\x67\x65\x73\x3a\x25\x6c\x75\x6b\x42\x20\x70\x72\x65\x73\x65\x6e\x74\x3a\x25\x6c\x75\x6b\x42\x20\x6d\x61\x6e\x61\x67\x65\x64\x3a\x25\x6c\x75\x6b\x42\x20\x6d\x6c\x6f\x63\x6b\x65\x64\x3a\x25\x6c\x75\x6b\x42\x20\x62\x6f\x75\x6e\x63\x65\x3a\x25\x6c\x75\x6b\x42\x20\x66\x72\x65\x65\x5f\x70\x63\x70\x3a\x25\x6c\x75\x6b\x42\x20\x6c\x6f\x63\x61\x6c\x5f\x70\x63\x70\x3a\x25\x6c\x75\x6b\x42\x20\x66\x72\x65\x65\x5f\x63\x6d\x61\x3a\x25\x6c\x75\x6b\x42\x0a\x00\x6c\x6f\x77\x6d\x65\x6d\x5f\x72\x65\x73\x65\x72\x76\x65\x5b\x5d\x3a\x00\x01\x63\x20\x25\x6c\x64\x00\x01\x63\x0a\x00\x01\x63\x25\x73\x3a\x20\x00\x01\x63\x25\x6c\x75\x2a\x25\x6c\x75\x6b\x42\x20\x00\x01\x63\x28\x25\x73\x29\x20\x00\x01\x63\x3d\x20\x25\x6c\x75\x6b\x42\x0a\x00\x25\x6c\x75\x20\x74\x6f\x74\x61\x6c\x20\x70\x61\x67\x65\x63\x61\x63\x68\x65\x20\x70\x61\x67\x65\x73\x0a\x00\x4d\x65\x6d\x2d\x49\x6e\x66\x6f\x3a\x0a\x00\x25\x6c\x75\x20\x70\x61\x67\x65\x73\x20\x52\x41\x4d\x0a\x00\x25\x6c\x75\x20\x70\x61\x67\x65\x73\x20\x48\x69\x67\x68\x4d\x65\x6d\x2f\x4d\x6f\x76\x61\x62\x6c\x65\x4f\x6e\x6c\x79\x0a\x00\x25\x6c\x75\x20\x70\x61\x67\x65\x73\x20\x72\x65\x73\x65\x72\x76\x65\x64\x0a\x00";

#[link_section = ".rodata"]
#[export_name = "types.0"]
static MIGRATE_TYPE_CHARS: [u8; 4] = *b"UMEH";

macro_rules! stroff {
    ($off:expr) => {
        (core::ptr::addr_of!(SHOW_MEM_STRINGS) as *const u8).wrapping_add($off)
            as *const c_char
    };
}

#[inline(always)]
unsafe fn atomic_long_read(ptr: *const bindings::atomic_long_t) -> i64 {
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*ptr).counter)) }
}

#[inline(always)]
fn clamp_stat(x: i64) -> c_ulong {
    if x < 0 { 0 } else { x as c_ulong }
}

#[inline(always)]
unsafe fn global_zone_page_state(item: usize) -> c_ulong {
    let base = core::ptr::addr_of!(bindings::vm_zone_stat) as *const bindings::atomic_long_t;
    clamp_stat(unsafe { atomic_long_read(base.add(item)) })
}

#[inline(always)]
unsafe fn global_node_page_state(item: usize) -> c_ulong {
    let base = core::ptr::addr_of!(bindings::vm_node_stat) as *const bindings::atomic_long_t;
    clamp_stat(unsafe { atomic_long_read(base.add(item)) })
}

#[inline(always)]
unsafe fn zone_page_state(zone: *const bindings::zone, item: usize) -> c_ulong {
    let base = unsafe { core::ptr::addr_of!((*zone).vm_stat) } as *const bindings::atomic_long_t;
    clamp_stat(unsafe { atomic_long_read(base.add(item)) })
}

#[inline(always)]
fn k_pages(x: c_ulong) -> c_ulong {
    x.wrapping_shl(2)
}

#[inline(always)]
unsafe fn zone_managed_pages(zone: *const bindings::zone) -> c_ulong {
    unsafe { atomic_long_read(core::ptr::addr_of!((*zone).managed_pages)) as c_ulong }
}

#[inline(always)]
unsafe fn low_wmark_pages(zone: *const bindings::zone) -> c_ulong {
    unsafe { (*zone)._watermark[1].wrapping_add((*zone).watermark_boost) }
}

#[inline(always)]
unsafe fn min_wmark_pages(zone: *const bindings::zone) -> c_ulong {
    unsafe { (*zone)._watermark[0].wrapping_add((*zone).watermark_boost) }
}

#[inline(always)]
unsafe fn high_wmark_pages(zone: *const bindings::zone) -> c_ulong {
    unsafe { (*zone)._watermark[2].wrapping_add((*zone).watermark_boost) }
}

#[inline(always)]
unsafe fn zone_idx(zone: *const bindings::zone) -> c_int {
    let base = unsafe { core::ptr::addr_of!((*(*zone).zone_pgdat).node_zones) } as usize;
    ((zone as usize).wrapping_sub(base) / ZONE_SIZE) as c_int
}

#[inline(always)]
unsafe fn get_current() -> *mut bindings::task_struct {
    let out: u64;
    unsafe {
        core::arch::asm!(
            "movq %gs:const_current_task(%rip), {out}",
            out = out(reg) out,
            options(nostack, att_syntax),
        );
    }
    out as *mut bindings::task_struct
}

#[inline(never)]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn show_mem_node_skip(
    flags: c_uint,
    nid: c_int,
    nodemask: *const bindings::nodemask_t,
) -> bool {
    if (flags & SHOW_MEM_FILTER_NODES) == 0 {
        return false;
    }

    let mask = if nodemask.is_null() {
        unsafe { core::ptr::addr_of!((*get_current()).mems_allowed) }
    } else {
        nodemask
    };
    let bits = unsafe { core::ptr::addr_of!((*mask).bits) } as *const c_ulong;
    let word_index = ((nid as c_ulong) >> 6) as usize;
    let bit = (nid as c_ulong) & 63;
    let word = unsafe { core::ptr::read_volatile(bits.add(word_index)) };
    (word & 1usize.wrapping_shl(bit as u32)) == 0
}

#[inline(always)]
unsafe fn free_pcp_sum(zone: *const bindings::zone) -> c_ulong {
    let mut free_pcp = 0usize;
    let online = unsafe { core::ptr::read_volatile(core::ptr::addr_of!(bindings::__cpu_online_mask.bits[0])) };
    let offsets = core::ptr::addr_of!(bindings::__per_cpu_offset) as *const c_ulong;
    let mut cpu = 0usize;
    while cpu < NR_CPUS_C {
        if (online & 1usize.wrapping_shl(cpu as u32)) != 0 {
            let off = unsafe { core::ptr::read_volatile(offsets.add(cpu)) };
            let pcp = (unsafe { (*zone).per_cpu_pageset } as usize).wrapping_add(off as usize)
                as *const bindings::per_cpu_pages;
            let count = unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*pcp).count)) };
            free_pcp = free_pcp.wrapping_add(count as i64 as c_ulong);
        }
        cpu = cpu.wrapping_add(1);
    }
    free_pcp
}

#[inline(always)]
unsafe fn this_cpu_pcp_count(pcp: *const bindings::per_cpu_pages) -> i64 {
    let out: i64;
    unsafe {
        core::arch::asm!(
            "movslq %gs:0x4({ptr}), {out}",
            ptr = in(reg) pcp,
            out = out(reg) out,
            options(nostack, att_syntax),
        );
    }
    out
}

#[inline(always)]
unsafe fn show_migration_types(typemask: u8) {
    let mut tmp = [0u8; MIGRATE_TYPES_C + 1];
    let mut pos = 0usize;
    let mut i = 0usize;
    while i < MIGRATE_TYPES_C {
        if (typemask & 1u8.wrapping_shl(i as u32)) != 0 {
            let ch = unsafe { *(core::ptr::addr_of!(MIGRATE_TYPE_CHARS) as *const u8).add(i) };
            unsafe { *tmp.as_mut_ptr().add(pos) = ch };
            pos = pos.wrapping_add(1);
        }
        i = i.wrapping_add(1);
    }
    unsafe { *tmp.as_mut_ptr().add(pos) = 0 };
    unsafe {
        _printk(stroff!(0x413), tmp.as_ptr() as *const c_char);
    }
}

#[inline(always)]
unsafe fn node_has_managed_zones(pgdat: *const bindings::pglist_data, max_zone_idx: c_int) -> bool {
    let mut zone_idx = 0i32;
    while zone_idx <= max_zone_idx {
        let zone = unsafe { core::ptr::addr_of!((*pgdat).node_zones) } as *const bindings::zone;
        let zone = zone.wrapping_add(zone_idx as usize);
        if unsafe { zone_managed_pages(zone) } != 0 {
            return true;
        }
        zone_idx = zone_idx.wrapping_add(1);
    }
    false
}

#[inline(always)]
unsafe fn free_area_empty(area: *const bindings::free_area, migratetype: usize) -> bool {
    let list = unsafe { core::ptr::addr_of!((*area).free_list) } as *const bindings::list_head;
    let head = list.wrapping_add(migratetype);
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*head).next)) == head as *mut bindings::list_head }
}

#[inline(never)]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn show_free_areas(filter: c_uint, nodemask: *const bindings::nodemask_t, max_zone_idx: c_int) {
    let mut free_pcp = 0usize;
    let mut zone = unsafe { bindings::first_online_pgdat() } as *mut bindings::zone;

    while !zone.is_null() {
        if unsafe { (*zone).present_pages } != 0
            && unsafe { zone_idx(zone) } <= max_zone_idx
            && !unsafe { show_mem_node_skip(filter, 0, nodemask) }
        {
            free_pcp = free_pcp.wrapping_add(unsafe { free_pcp_sum(zone) });
        }
        zone = unsafe { bindings::next_zone(zone) };
    }

    unsafe {
        _printk(
            stroff!(0x7),
            global_node_page_state(NR_ACTIVE_ANON),
            global_node_page_state(NR_INACTIVE_ANON),
            global_node_page_state(NR_ISOLATED_ANON),
            global_node_page_state(NR_ACTIVE_FILE),
            global_node_page_state(NR_INACTIVE_FILE),
            global_node_page_state(NR_ISOLATED_FILE),
            global_node_page_state(NR_UNEVICTABLE),
            global_node_page_state(NR_FILE_DIRTY),
            global_node_page_state(NR_WRITEBACK),
            global_node_page_state(NR_SLAB_RECLAIMABLE_B),
            global_node_page_state(NR_SLAB_UNRECLAIMABLE_B),
            global_node_page_state(NR_FILE_MAPPED),
            global_node_page_state(NR_SHMEM),
            global_node_page_state(NR_PAGETABLE),
            global_node_page_state(NR_SECONDARY_PAGETABLE),
            0usize,
            global_node_page_state(NR_KERNEL_MISC_RECLAIMABLE),
            global_zone_page_state(NR_FREE_PAGES),
            free_pcp,
            global_zone_page_state(NR_FREE_CMA_PAGES),
        );
    }

    let mut pgdat = unsafe { bindings::first_online_pgdat() };
    while !pgdat.is_null() {
        if !unsafe { show_mem_node_skip(filter, (*pgdat).node_id, nodemask) }
            && unsafe { node_has_managed_zones(pgdat, max_zone_idx) }
        {
            let yesno = if unsafe { bindings::kswapd_test_hopeless(pgdat) } {
                stroff!(0)
            } else {
                stroff!(4)
            };
            unsafe {
                _printk(
                    stroff!(0x14c),
                    (*pgdat).node_id,
                    k_pages(global_node_page_state(NR_ACTIVE_ANON)),
                    k_pages(global_node_page_state(NR_INACTIVE_ANON)),
                    k_pages(global_node_page_state(NR_ACTIVE_FILE)),
                    k_pages(global_node_page_state(NR_INACTIVE_FILE)),
                    k_pages(global_node_page_state(NR_UNEVICTABLE)),
                    k_pages(global_node_page_state(NR_ISOLATED_ANON)),
                    k_pages(global_node_page_state(NR_ISOLATED_FILE)),
                    k_pages(global_node_page_state(NR_FILE_MAPPED)),
                    k_pages(global_node_page_state(NR_FILE_DIRTY)),
                    k_pages(global_node_page_state(NR_WRITEBACK)),
                    k_pages(global_node_page_state(NR_SHMEM)),
                    global_node_page_state(NR_KERNEL_STACK_KB),
                    k_pages(global_node_page_state(NR_PAGETABLE)),
                    k_pages(global_node_page_state(NR_SECONDARY_PAGETABLE)),
                    yesno,
                    k_pages(global_node_page_state(NR_BALLOON_PAGES)),
                    k_pages(global_node_page_state(NR_GPU_ACTIVE)),
                    k_pages(global_node_page_state(NR_GPU_RECLAIM)),
                );
            }
        }
        pgdat = unsafe { bindings::next_online_pgdat(pgdat) };
    }

    let mut zone = unsafe { bindings::first_online_pgdat() } as *mut bindings::zone;
    while !zone.is_null() {
        if unsafe { (*zone).present_pages } != 0
            && unsafe { zone_idx(zone) } <= max_zone_idx
            && !unsafe { show_mem_node_skip(filter, 0, nodemask) }
        {
            let free_pcp = unsafe { free_pcp_sum(zone) };
            let local_pcp = unsafe { this_cpu_pcp_count((*zone).per_cpu_pageset) } as c_ulong;
            let present = unsafe { (*zone).present_pages };
            let managed = unsafe { zone_managed_pages(zone) };
            let boost = unsafe { (*zone).watermark_boost };
            let minw = unsafe { min_wmark_pages(zone) };
            let loww = unsafe { low_wmark_pages(zone) };
            let highw = unsafe { high_wmark_pages(zone) };
            let reserved_highatomic = unsafe { (*zone).nr_reserved_highatomic };
            let free_highatomic = unsafe { (*zone).nr_free_highatomic };
            unsafe {
                _printk(
                    stroff!(0x292),
                    (*zone).name,
                    k_pages(zone_page_state(zone, NR_FREE_PAGES)),
                    k_pages(boost),
                    k_pages(minw),
                    k_pages(loww),
                    k_pages(highw),
                    k_pages(reserved_highatomic),
                    k_pages(free_highatomic),
                    k_pages(zone_page_state(zone, NR_ZONE_ACTIVE_ANON)),
                    k_pages(zone_page_state(zone, NR_ZONE_INACTIVE_ANON)),
                    k_pages(zone_page_state(zone, NR_ZONE_ACTIVE_FILE)),
                    k_pages(zone_page_state(zone, NR_ZONE_INACTIVE_FILE)),
                    k_pages(zone_page_state(zone, NR_ZONE_UNEVICTABLE)),
                    k_pages(zone_page_state(zone, NR_ZONE_WRITE_PENDING)),
                    0usize,
                    k_pages(present),
                    k_pages(managed),
                    k_pages(zone_page_state(zone, NR_MLOCK)),
                    0usize,
                    k_pages(free_pcp),
                    k_pages(local_pcp),
                    k_pages(zone_page_state(zone, NR_FREE_CMA_PAGES)),
                );
                _printk(stroff!(0x3e2));
                let mut i = 0usize;
                while i < MAX_NR_ZONES_C {
                    _printk(stroff!(0x3f4), (*zone).lowmem_reserve[i]);
                    i = i.wrapping_add(1);
                }
                _printk(stroff!(0x3fb));
            }
        }
        zone = unsafe { bindings::next_zone(zone) };
    }

    let mut zone = unsafe { bindings::first_online_pgdat() } as *mut bindings::zone;
    while !zone.is_null() {
        if unsafe { (*zone).present_pages } != 0
            && unsafe { zone_idx(zone) } <= max_zone_idx
            && !unsafe { show_mem_node_skip(filter, 0, nodemask) }
        {
            let mut nr = [0usize; NR_PAGE_ORDERS_C];
            let mut typemask = [0u8; NR_PAGE_ORDERS_C];
            let mut total = 0usize;
            unsafe {
                _printk(stroff!(0x3ff), (*zone).name);
                let lock = core::ptr::addr_of_mut!((*zone).lock) as *mut bindings::raw_spinlock_t;
                let flags = bindings::_raw_spin_lock_irqsave(lock);
                let areas = core::ptr::addr_of!((*zone).free_area) as *const bindings::free_area;
                let mut order = 0usize;
                while order < NR_PAGE_ORDERS_C {
                    let area = areas.wrapping_add(order);
                    nr[order] = (*area).nr_free;
                    total = total.wrapping_add(nr[order].wrapping_shl(order as u32));
                    typemask[order] = 0;
                    let mut mt = 0usize;
                    while mt < MIGRATE_TYPES_C {
                        if !free_area_empty(area, mt) {
                            typemask[order] |= 1u8.wrapping_shl(mt as u32);
                        }
                        mt = mt.wrapping_add(1);
                    }
                    order = order.wrapping_add(1);
                }
                bindings::_raw_spin_unlock_irqrestore(lock, flags);

                let mut order = 0usize;
                while order < NR_PAGE_ORDERS_C {
                    _printk(
                        stroff!(0x406),
                        nr[order],
                        k_pages(1usize).wrapping_shl(order as u32),
                    );
                    if nr[order] != 0 {
                        show_migration_types(typemask[order]);
                    }
                    order = order.wrapping_add(1);
                }
                _printk(stroff!(0x41b), k_pages(total));
            }
        }
        zone = unsafe { bindings::next_zone(zone) };
    }

    unsafe {
        _printk(
            stroff!(0x426),
            global_node_page_state(NR_FILE_PAGES),
        );
    }
}

/// si_mem_available().
///
/// # Safety
///
/// Exported kernel function; no pointer arguments.
#[no_mangle]
pub unsafe extern "C" fn si_mem_available() -> c_long {
    let mut wmark_low = 0usize;
    let mut zone = unsafe { bindings::first_online_pgdat() } as *mut bindings::zone;
    while !zone.is_null() {
        wmark_low = wmark_low.wrapping_add(unsafe { low_wmark_pages(zone) });
        zone = unsafe { bindings::next_zone(zone) };
    }

    let mut available = unsafe { global_zone_page_state(NR_FREE_PAGES) }
        .wrapping_sub(unsafe { core::ptr::read_volatile(core::ptr::addr_of!(totalreserve_pages)) });

    let mut pagecache = unsafe { global_node_page_state(NR_ACTIVE_FILE) }
        .wrapping_add(unsafe { global_node_page_state(NR_INACTIVE_FILE) });
    pagecache = pagecache.wrapping_sub(core::cmp::min(pagecache / 2, wmark_low));
    available = available.wrapping_add(pagecache);

    let mut reclaimable = unsafe { global_node_page_state(NR_SLAB_RECLAIMABLE_B) }
        .wrapping_add(unsafe { global_node_page_state(NR_KERNEL_MISC_RECLAIMABLE) });
    reclaimable = reclaimable.wrapping_sub(core::cmp::min(reclaimable / 2, wmark_low));
    available = available.wrapping_add(reclaimable);

    if (available as i64) < 0 { 0 } else { available as c_long }
}

/// si_meminfo().
///
/// # Safety
///
/// `val` must point to a writable struct sysinfo.
#[no_mangle]
pub unsafe extern "C" fn si_meminfo(val: *mut bindings::sysinfo) {
    unsafe {
        (*val).totalram = atomic_long_read(core::ptr::addr_of!(_totalram_pages)) as c_ulong;
        (*val).sharedram = global_node_page_state(NR_SHMEM);
        (*val).freeram = global_zone_page_state(NR_FREE_PAGES);
        (*val).bufferram = 0;
        (*val).totalhigh = 0;
        (*val).freehigh = 0;
        (*val).mem_unit = PAGE_SIZE_C as u32;
    }
}

/// __show_mem().
///
/// # Safety
///
/// `nodemask` follows the upstream nullable read-only nodemask contract.
#[no_mangle]
pub unsafe extern "C" fn __show_mem(
    filter: c_uint,
    nodemask: *const bindings::nodemask_t,
    max_zone_idx: c_int,
) {
    unsafe {
        _printk(stroff!(0x441));
    }
    unsafe { show_free_areas(filter, nodemask, max_zone_idx) };

    let mut total = 0usize;
    let mut reserved = 0usize;
    let mut zone = unsafe { bindings::first_online_pgdat() } as *mut bindings::zone;
    while !zone.is_null() {
        if unsafe { (*zone).present_pages } != 0 {
            let present = unsafe { (*zone).present_pages };
            total = total.wrapping_add(present);
            reserved = reserved.wrapping_add(present.wrapping_sub(unsafe { zone_managed_pages(zone) }));
        }
        zone = unsafe { bindings::next_zone(zone) };
    }

    unsafe {
        _printk(stroff!(0x44c), total);
        _printk(stroff!(0x45b), 0usize);
        _printk(stroff!(0x47a), reserved);
    }
}

// Export metadata: plain _totalram_pages, GPL si_mem_available, plain
// si_meminfo, followed by reverse-order addressable entries with pristine ids.
core::arch::global_asm!(
    ".section \".export_symbol\",\"a\"",
    "__export_symbol__totalram_pages:",
    ".zero 8",
    ".quad _totalram_pages",
    "__export_symbol_si_mem_available:",
    ".asciz \"GPL\"",
    ".balign 8",
    ".quad si_mem_available",
    "__export_symbol_si_meminfo:",
    ".zero 8",
    ".quad si_meminfo",
    ".previous",
    ".section \".discard.addressable\",\"aw\"",
    ".balign 8",
    "__UNIQUE_ID_addressable_si_meminfo_506:",
    ".quad si_meminfo",
    "__UNIQUE_ID_addressable_si_mem_available_505:",
    ".quad si_mem_available",
    "__UNIQUE_ID_addressable__totalram_pages_498:",
    ".quad _totalram_pages",
    ".previous",
    options(att_syntax),
);
