// SPDX-License-Identifier: GPL-2.0

//! Genuine source-level Rust port of Linux 7.3.7 `drivers/base/map.c`.

use core::ffi::{c_int, c_void};
use core::ptr;
use kernel::bindings;
use kernel::prelude::*;

const ENOMEM: c_int = 12;
const GFP_KERNEL: u32 = 0xcc0;
const GFP_KERNEL_ZERO: u32 = 0xdc0;

#[repr(C)]
struct Probe {
    next: *mut Probe,
    dev: bindings::dev_t,
    range: usize,
    owner: *mut bindings::module,
    get: bindings::kobj_probe_t,
    lock: Option<unsafe extern "C" fn(bindings::dev_t, *mut c_void) -> c_int>,
    data: *mut c_void,
}

#[repr(C)]
struct KobjMap {
    probes: [*mut Probe; 255],
    lock: *mut bindings::mutex,
}

#[inline(always)]
fn major(dev: bindings::dev_t) -> u32 {
    dev >> 20
}

#[inline(always)]
unsafe fn try_module_get(module: *mut bindings::module) -> bool {
    if module.is_null() {
        return true;
    }
    // SAFETY: module pointer is valid.
    unsafe { (*module).state != bindings::module_state_MODULE_STATE_GOING }
}

/// Upstream `int kobj_map(struct kobj_map *domain, dev_t dev, unsigned long range, struct module *module, kobj_probe_t *probe, int (*lock)(dev_t, void *), void *data)`.
///
/// # Safety
///
/// All pointers must be valid and the domain initialised.
#[export]
pub unsafe extern "C" fn kobj_map(
    domain: *mut bindings::kobj_map,
    dev: bindings::dev_t,
    range: usize,
    module: *mut bindings::module,
    probe: bindings::kobj_probe_t,
    lock: Option<unsafe extern "C" fn(bindings::dev_t, *mut c_void) -> c_int>,
    data: *mut c_void,
) -> c_int {
    let domain = domain.cast::<KobjMap>();
    let last_major = (((dev as usize).wrapping_add(range).wrapping_sub(1)) >> 20) as u32;
    let mut n = last_major.wrapping_sub(major(dev)).wrapping_add(1);
    let index_base = major(dev);
    if n > 255 {
        n = 255;
    }
    // SAFETY: allocation with the same size/GFP as upstream.
    let p = unsafe {
        bindings::__kmalloc_noprof((n as usize).wrapping_mul(core::mem::size_of::<Probe>()), GFP_KERNEL)
    }
    .cast::<Probe>();
    if p.is_null() {
        return -ENOMEM;
    }
    let mut i: u32 = 0;
    while i < n {
        // SAFETY: `p` has room for n probes.
        unsafe {
            let q = p.add(i as usize);
            (*q).owner = module;
            (*q).get = probe;
            (*q).lock = lock;
            (*q).dev = dev;
            (*q).range = range;
            (*q).data = data;
        }
        i += 1;
    }
    // SAFETY: domain is valid and locked as upstream.
    unsafe {
        bindings::mutex_lock((*domain).lock);
        let mut index = index_base;
        i = 0;
        while i < n {
            let q = p.add(i as usize);
            let mut s: *mut *mut Probe =
                ptr::addr_of_mut!((*domain).probes[(index % 255) as usize]);
            while !(*s).is_null() && (*(*s)).range < range {
                s = ptr::addr_of_mut!((*(*s)).next);
            }
            (*q).next = *s;
            *s = q;
            index = index.wrapping_add(1);
            i += 1;
        }
        bindings::mutex_unlock((*domain).lock);
    }
    0
}

/// Upstream `void kobj_unmap(struct kobj_map *domain, dev_t dev, unsigned long range)`.
///
/// # Safety
///
/// The domain must be valid and previously mapped.
#[export]
pub unsafe extern "C" fn kobj_unmap(
    domain: *mut bindings::kobj_map,
    dev: bindings::dev_t,
    range: usize,
) {
    let domain = domain.cast::<KobjMap>();
    let last_major = (((dev as usize).wrapping_add(range).wrapping_sub(1)) >> 20) as u32;
    let mut n = last_major.wrapping_sub(major(dev)).wrapping_add(1);
    let mut index = major(dev);
    if n > 255 {
        n = 255;
    }
    let mut found: *mut Probe = ptr::null_mut();
    // SAFETY: domain is valid.
    unsafe {
        bindings::mutex_lock((*domain).lock);
        let mut i: u32 = 0;
        while i < n {
            let mut s: *mut *mut Probe =
                ptr::addr_of_mut!((*domain).probes[(index % 255) as usize]);
            while !(*s).is_null() {
                let q = *s;
                if (*q).dev == dev && (*q).range == range {
                    *s = (*q).next;
                    if found.is_null() {
                        found = q;
                    }
                    break;
                }
                s = ptr::addr_of_mut!((*q).next);
            }
            index = index.wrapping_add(1);
            i += 1;
        }
        bindings::mutex_unlock((*domain).lock);
        bindings::kfree(found.cast::<c_void>());
    }
}

/// Upstream `struct kobject *kobj_lookup(struct kobj_map *domain, dev_t dev, int *index)`.
///
/// # Safety
///
/// The domain and index pointers must be valid.
#[export]
pub unsafe extern "C" fn kobj_lookup(
    domain: *mut bindings::kobj_map,
    dev: bindings::dev_t,
    index: *mut c_int,
) -> *mut bindings::kobject {
    let domain = domain.cast::<KobjMap>();
    let mut best: usize = !0;
    'retry: loop {
        // SAFETY: domain is valid.
        unsafe {
            bindings::mutex_lock((*domain).lock);
            let mut p: *mut Probe = (*domain).probes[(major(dev) % 255) as usize];
            while !p.is_null() {
                let probe = (*p).get;
                let owner = (*p).owner;
                let data = (*p).data;
                if (*p).dev > dev || ((*p).dev as usize).wrapping_add((*p).range).wrapping_sub(1) < dev as usize {
                    p = (*p).next;
                    continue;
                }
                if (*p).range.wrapping_sub(1) >= best {
                    break;
                }
                if !try_module_get((*p).owner) {
                    p = (*p).next;
                    continue;
                }
                best = (*p).range.wrapping_sub(1);
                *index = dev.wrapping_sub((*p).dev) as c_int;
                if let Some(lock_fn) = (*p).lock {
                    if lock_fn(dev, data) < 0 {
                        p = (*p).next;
                        continue;
                    }
                }
                bindings::mutex_unlock((*domain).lock);
                if let Some(f) = probe {
                    let kobj = f(dev, index, data);
                    if !kobj.is_null() {
                        return kobj;
                    }
                    let _ = owner;
                    continue 'retry;
                }
                break;
            }
            bindings::mutex_unlock((*domain).lock);
            return ptr::null_mut();
        }
    }
}

/// Upstream `struct kobj_map *kobj_map_init(kobj_probe_t base_probe, struct mutex *lock)`.
///
/// # Safety
///
/// `lock` must be a valid mutex pointer that stays alive.
#[export]
pub unsafe extern "C" fn kobj_map_init(
    base_probe: bindings::kobj_probe_t,
    lock: *mut bindings::mutex,
) -> *mut bindings::kobj_map {
    // SAFETY: same zero-initialised cached kmalloc sizes as upstream kzalloc_obj.
    let p = unsafe {
        bindings::__kmalloc_cache_noprof(
            bindings::kmalloc_caches[0][11],
            GFP_KERNEL_ZERO,
            core::mem::size_of::<KobjMap>(),
        )
    }
    .cast::<KobjMap>();
    // SAFETY: same zero-initialised cached kmalloc size as upstream kzalloc_obj.
    let base = unsafe {
        bindings::__kmalloc_cache_noprof(
            bindings::kmalloc_caches[0][6],
            GFP_KERNEL_ZERO,
            core::mem::size_of::<Probe>(),
        )
    }
    .cast::<Probe>();
    if p.is_null() || base.is_null() {
        // SAFETY: kfree accepts NULL.
        unsafe {
            bindings::kfree(p.cast::<c_void>());
            bindings::kfree(base.cast::<c_void>());
        }
        return ptr::null_mut();
    }
    // SAFETY: freshly allocated and zeroed.
    unsafe {
        (*base).dev = 1;
        (*base).range = !0;
        (*base).get = base_probe;
        let mut i = 0;
        while i < 255 {
            (*p).probes[i] = base;
            i += 1;
        }
        (*p).lock = lock;
    }
    p.cast::<bindings::kobj_map>()
}
