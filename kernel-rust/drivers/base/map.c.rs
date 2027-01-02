// SPDX-License-Identifier: GPL-2.0
//! Source-level Rust implementation of drivers/base/map.c.

#![allow(missing_docs)]
#![allow(unsafe_op_in_unsafe_fn)]
#![allow(dead_code)]
#![allow(non_upper_case_globals)]

use core::ffi::{c_int, c_uint, c_void};

const ENOMEM: c_int = -12;
const GFP_KERNEL: c_uint = 0xcc0;
const GFP_KERNEL_ZERO: c_uint = 0xdc0;
const PROBE_SIZE: usize = 0x38;
const MAP_SIZE: usize = 0x800;
const PROBES_OFFSET: usize = 0;
const MAP_LOCK_OFFSET: usize = 0x7f8;
const NUM_PROBES: usize = 255;

#[repr(C)]
pub struct Probe {
    next: *mut Probe,
    dev: u32,
    _pad: u32,
    range: u64,
    owner: *mut c_void,
    get: Option<unsafe extern "C" fn(u32, *mut c_int, *mut c_void) -> *mut c_void>,
    lock: Option<unsafe extern "C" fn(u32, *mut c_void) -> c_int>,
    data: *mut c_void,
}

#[repr(C)]
pub struct KobjMap {
    probes: [*mut Probe; NUM_PROBES],
    lock: *mut c_void,
}

extern "C" {
    static kmalloc_caches: [u8; 0];
    fn __kmalloc_noprof(size: usize, flags: c_uint) -> *mut c_void;
    fn __kmalloc_cache_noprof(cache: *const c_void, flags: c_uint, size: usize) -> *mut c_void;
    fn kfree(obj: *const c_void);
    fn mutex_lock(lock: *mut c_void);
    fn mutex_unlock(lock: *mut c_void);
}

#[inline(always)]
fn major(dev: u32) -> u32 {
    dev >> 20
}

#[inline(always)]
unsafe fn probe_slot(domain: *mut KobjMap, index: u32) -> *mut *mut Probe {
    (domain as *mut u8)
        .add(PROBES_OFFSET)
        .add(((index % NUM_PROBES as u32) as usize) * core::mem::size_of::<*mut Probe>())
        as *mut *mut Probe
}

#[inline(always)]
unsafe fn map_lock_ptr(domain: *mut KobjMap) -> *mut c_void {
    *((domain as *const u8).add(MAP_LOCK_OFFSET) as *const *mut c_void)
}

#[inline(always)]
unsafe fn try_module_get(owner: *mut c_void) -> bool {
    if owner.is_null() {
        return true;
    }
    *(owner as *const u32) != 2
}

#[no_mangle]
pub unsafe extern "C" fn kobj_map(
    domain: *mut KobjMap,
    dev: u32,
    range: u64,
    module: *mut c_void,
    probe: Option<unsafe extern "C" fn(u32, *mut c_int, *mut c_void) -> *mut c_void>,
    lock: Option<unsafe extern "C" fn(u32, *mut c_void) -> c_int>,
    data: *mut c_void,
) -> c_int {
    let mut n = major((dev as u64).wrapping_add(range).wrapping_sub(1) as u32)
        .wrapping_sub(major(dev))
        .wrapping_add(1);
    if n > 255 {
        n = 255;
    }
    let p = __kmalloc_noprof((n as usize) * PROBE_SIZE, GFP_KERNEL) as *mut Probe;
    if p.is_null() {
        return ENOMEM;
    }
    let mut i: u32 = 0;
    let mut cur = p;
    while i < n {
        (*cur).owner = module;
        (*cur).get = probe;
        (*cur).lock = lock;
        (*cur).dev = dev;
        (*cur).range = range;
        (*cur).data = data;
        cur = (cur as *mut u8).add(PROBE_SIZE) as *mut Probe;
        i += 1;
    }
    mutex_lock(map_lock_ptr(domain));
    let mut idx = major(dev);
    let mut cur = p;
    i = 0;
    while i < n {
        let s = probe_slot(domain, idx);
        let mut slot = s;
        while !(*slot).is_null() && (*(*slot)).range < range {
            slot = &mut (*(*slot)).next;
        }
        (*cur).next = *slot;
        *slot = cur;
        cur = (cur as *mut u8).add(PROBE_SIZE) as *mut Probe;
        idx = idx.wrapping_add(1);
        i += 1;
    }
    mutex_unlock(map_lock_ptr(domain));
    0
}

#[no_mangle]
pub unsafe extern "C" fn kobj_unmap(
    domain: *mut KobjMap,
    dev: u32,
    range: u64,
) {
    let mut n = major((dev as u64).wrapping_add(range).wrapping_sub(1) as u32)
        .wrapping_sub(major(dev))
        .wrapping_add(1);
    if n > 255 {
        n = 255;
    }
    mutex_lock(map_lock_ptr(domain));
    let mut found: *mut Probe = core::ptr::null_mut();
    let mut index = major(dev);
    let mut i: u32 = 0;
    while i < n {
        let mut slot = probe_slot(domain, index);
        while !(*slot).is_null() {
            let p = *slot;
            if (*p).dev == dev && (*p).range == range {
                *slot = (*p).next;
                if found.is_null() {
                    found = p;
                }
                break;
            }
            slot = &mut (*p).next;
        }
        index = index.wrapping_add(1);
        i += 1;
    }
    mutex_unlock(map_lock_ptr(domain));
    kfree(found as *const c_void);
}

#[no_mangle]
pub unsafe extern "C" fn kobj_lookup(
    domain: *mut KobjMap,
    dev: u32,
    index: *mut c_int,
) -> *mut c_void {
    let mut best: u64 = u64::MAX;
    'retry: loop {
        mutex_lock(map_lock_ptr(domain));
        let mut p = *probe_slot(domain, major(dev));
        while !p.is_null() {
            let end = ((*p).dev as u64)
                .wrapping_add((*p).range)
                .wrapping_sub(1);
            if (*p).dev > dev || end < (dev as u64) {
                p = (*p).next;
                continue;
            }
            let range_end = (*p).range.wrapping_sub(1);
            if range_end >= best {
                break;
            }
            if !try_module_get((*p).owner) {
                p = (*p).next;
                continue;
            }
            let owner = (*p).owner;
            let data = (*p).data;
            let probe = (*p).get;
            best = range_end;
            *index = dev.wrapping_sub((*p).dev) as c_int;
            if let Some(lockfn) = (*p).lock {
                if lockfn(dev, data) < 0 {
                    let _ = owner;
                    p = (*p).next;
                    continue;
                }
            }
            mutex_unlock(map_lock_ptr(domain));
            if let Some(probe_fn) = probe {
                let kobj = probe_fn(dev, index, data);
                if !kobj.is_null() {
                    return kobj;
                }
            }
            continue 'retry;
        }
        mutex_unlock(map_lock_ptr(domain));
        return core::ptr::null_mut();
    }
}

#[no_mangle]
pub unsafe extern "C" fn kobj_map_init(
    base_probe: Option<unsafe extern "C" fn(u32, *mut c_int, *mut c_void) -> *mut c_void>,
    lock: *mut c_void,
) -> *mut KobjMap {
    let p = __kmalloc_cache_noprof(
        kmalloc_caches.as_ptr().add(0x54) as *const c_void,
        GFP_KERNEL,
        MAP_SIZE,
    ) as *mut KobjMap;
    let base = __kmalloc_cache_noprof(
        kmalloc_caches.as_ptr().add(0x2c) as *const c_void,
        GFP_KERNEL_ZERO,
        PROBE_SIZE,
    ) as *mut Probe;
    if p.is_null() || base.is_null() {
        kfree(p as *const c_void);
        kfree(base as *const c_void);
        return core::ptr::null_mut();
    }
    (*base).dev = 1;
    (*base).range = u64::MAX;
    (*base).get = base_probe;
    for i in 0..NUM_PROBES {
        *((p as *mut u8).add(PROBES_OFFSET).add(i * 8) as *mut *mut Probe) = base;
    }
    *((p as *mut u8).add(MAP_LOCK_OFFSET) as *mut *mut c_void) = lock;
    p
}
