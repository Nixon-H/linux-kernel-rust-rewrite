// SPDX-License-Identifier: GPL-2.0
//! lib/kunit/platform.c — KUnit test-managed platform devices and drivers —
//! exact Rust port.
//!
//! Batch E (lib/kunit). CONFIG_KUNIT=y, CONFIG_PREEMPTION=y. Object-verified
//! layout: kunit_resource data=0x0, free=0x10, refcount=0x18, node=0x20,
//! should_kfree=0x30, size=0x38; kunit lock=0x7c and resources=0x88. A
//! constant-size kunit_resource allocation uses kmalloc cache index 6 and
//! GFP_KERNEL|__GFP_ZERO=0xdc0. platform_device embeds device at offset 0x10;
//! kunit_platform_device_probe_nb is x=0x0, dev=0x8, nb=0x10, size=0x28.
//! BUS_NOTIFY_BOUND_DRIVER=4, NOTIFY_DONE=0, NOTIFY_OK=1. THIS_MODULE is null
//! for this built-in object and KBUILD_MODNAME is the six-byte string
//! "kunit\0". The pristine object has no .modinfo or data/bss payload.

use core::sync::atomic::{AtomicI32, Ordering};

use kernel::bindings;
use kernel::ffi::{c_char, c_int, c_ulong, c_void};

const ENOMEM: c_int = 12;
const MAX_ERRNO_RANGE_START: usize = 0xfffffffffffff000;
const KUNIT_RESOURCE_KMALLOC_INDEX: usize = 6;
const KUNIT_RESOURCE_SIZE: usize = core::mem::size_of::<bindings::kunit_resource>();
const RESOURCE_NODE_OFFSET: usize = core::mem::offset_of!(bindings::kunit_resource, node);
const BUS_NOTIFY_BOUND_DRIVER: c_ulong = 4;
const NOTIFY_DONE: c_int = 0;
const NOTIFY_OK: c_int = 1;

const _: () = assert!(KUNIT_RESOURCE_SIZE == 0x38);
const _: () = assert!(RESOURCE_NODE_OFFSET == 0x20);
const _: () = assert!(core::mem::offset_of!(bindings::kunit_resource, free) == 0x10);
const _: () = assert!(core::mem::offset_of!(bindings::kunit_resource, refcount) == 0x18);
const _: () = assert!(core::mem::offset_of!(bindings::kunit_resource, should_kfree) == 0x30);
const _: () = assert!(core::mem::offset_of!(bindings::platform_device, dev) == 0x10);
const _: () = assert!(core::mem::size_of::<KunitPlatformDeviceProbeNb>() == 0x28);
const _: () = assert!(core::mem::offset_of!(KunitPlatformDeviceProbeNb, dev) == 0x8);
const _: () = assert!(core::mem::offset_of!(KunitPlatformDeviceProbeNb, nb) == 0x10);

/// Exact concatenated contents of .rodata.str1.1 in the pristine object.
/// Offset: KBUILD_MODNAME "kunit"=0x0; total size=0x6.
#[link_section = ".rodata.str1.1"]
static PLATFORM_STRINGS: [u8; 0x6] = *b"kunit\0";

macro_rules! stroff {
    ($off:expr) => {
        (core::ptr::addr_of!(PLATFORM_STRINGS) as *const u8).wrapping_add($off)
    };
}

/// Parameters passed on the stack to the allocation-resource initializer.
#[repr(C)]
struct KunitPlatformDeviceAllocParams {
    name: *const c_char,
    id: c_int,
}

/// Notifier payload for the probe-completion helper.
#[repr(C)]
struct KunitPlatformDeviceProbeNb {
    x: *mut bindings::completion,
    dev: *mut bindings::device,
    nb: bindings::notifier_block,
}

type KunitResourceMatchFn = unsafe extern "C" fn(
    test: *mut bindings::kunit,
    res: *mut bindings::kunit_resource,
    match_data: *mut c_void,
) -> bool;

#[inline(always)]
fn is_err(ptr: *const c_void) -> bool {
    ptr as usize > MAX_ERRNO_RANGE_START
}

#[inline(always)]
fn err_ptr<T>(err: c_int) -> *mut T {
    (err as isize as usize) as *mut T
}

#[inline(always)]
unsafe fn atomic_fetch_add_relaxed(i: c_int, v: *mut bindings::atomic_t) -> c_int {
    // SAFETY: caller supplies a valid atomic_t object; AtomicI32 is layout-
    // and operation-compatible with Linux atomic_t on x86-64.
    unsafe { &*(v as *const AtomicI32) }.fetch_add(i, Ordering::Relaxed)
}

#[inline(always)]
unsafe fn atomic_fetch_sub_release(i: c_int, v: *mut bindings::atomic_t) -> c_int {
    // SAFETY: caller supplies a valid atomic_t object; AtomicI32 is layout-
    // and operation-compatible with Linux atomic_t on x86-64.
    unsafe { &*(v as *const AtomicI32) }.fetch_sub(i, Ordering::Release)
}

#[inline(always)]
unsafe fn refcount_inc(r: *mut bindings::refcount_t) {
    // SAFETY: caller guarantees `r` is valid; `refs` is the upstream counter.
    let refs = unsafe { core::ptr::addr_of_mut!((*r).refs) };
    // SAFETY: `refs` is valid as established above.
    let old = unsafe { atomic_fetch_add_relaxed(1, refs) };

    if old == 0 {
        // SAFETY: `r` is valid and this is the upstream UAF diagnostic.
        unsafe {
            bindings::refcount_warn_saturate(
                r,
                bindings::refcount_saturation_type_REFCOUNT_ADD_UAF,
            )
        };
    } else if old < 0 || old.wrapping_add(1) < 0 {
        // SAFETY: `r` is valid and this is the upstream overflow diagnostic.
        unsafe {
            bindings::refcount_warn_saturate(
                r,
                bindings::refcount_saturation_type_REFCOUNT_ADD_OVF,
            )
        };
    }
}

#[inline(always)]
unsafe fn refcount_dec_and_test(r: *mut bindings::refcount_t) -> bool {
    // SAFETY: caller guarantees `r` is valid; `refs` is the upstream counter.
    let refs = unsafe { core::ptr::addr_of_mut!((*r).refs) };
    // SAFETY: `refs` is valid as established above.
    let old = unsafe { atomic_fetch_sub_release(1, refs) };

    if old > 0 && old == 1 {
        // x86 smp_acquire__after_ctrl_dep() is a compiler barrier; it has no
        // instruction emission but is part of the exact memory ordering.
        core::sync::atomic::compiler_fence(Ordering::Acquire);
        return true;
    }

    if old <= 0 || old.wrapping_sub(1) < 0 {
        // SAFETY: `r` is valid and this is the upstream underflow diagnostic.
        unsafe {
            bindings::refcount_warn_saturate(
                r,
                bindings::refcount_saturation_type_REFCOUNT_SUB_UAF,
            )
        };
    }

    false
}

#[inline(always)]
unsafe fn spin_lock_irqsave(lock: *mut bindings::spinlock_t) -> c_ulong {
    // SAFETY: caller supplies a valid initialized spinlock. spinlock_t begins
    // with the raw spinlock representation in this configuration.
    unsafe { bindings::_raw_spin_lock_irqsave(lock as *mut bindings::raw_spinlock_t) }
}

#[inline(always)]
unsafe fn spin_unlock_irqrestore(lock: *mut bindings::spinlock_t, flags: c_ulong) {
    // SAFETY: caller owns the lock and supplies the flags returned by the
    // matching irqsave acquisition.
    unsafe { bindings::_raw_spin_unlock_irqrestore(lock as *mut bindings::raw_spinlock_t, flags) }
}

/// kunit_get_resource/kref_get composition — exact.
#[inline(always)]
unsafe fn kunit_get_resource(res: *mut bindings::kunit_resource) {
    // SAFETY: caller guarantees `res` is a live resource under the test lock.
    unsafe { refcount_inc(core::ptr::addr_of_mut!((*res).refcount.refcount)) }
}

/// kunit_release_resource composition — exact.
#[inline(always)]
unsafe fn kunit_release_resource(res: *mut bindings::kunit_resource) {
    // SAFETY: caller owns the final resource reference. The optional free hook
    // runs before the conditional kfree exactly as upstream.
    unsafe {
        if let Some(free) = (*res).free {
            free(res);
        }
        if (*res).should_kfree {
            bindings::kfree(res as *mut c_void);
        }
    }
}

/// kunit_put_resource/kref_put composition — exact.
#[inline(always)]
unsafe fn kunit_put_resource(res: *mut bindings::kunit_resource) {
    // SAFETY: caller owns one live resource reference.
    unsafe {
        if refcount_dec_and_test(core::ptr::addr_of_mut!((*res).refcount.refcount)) {
            kunit_release_resource(res);
        }
    }
}

/// kunit_find_resource — exact reverse-order test-resource lookup.
#[inline(always)]
unsafe fn kunit_find_resource(
    test: *mut bindings::kunit,
    match_: KunitResourceMatchFn,
    match_data: *mut c_void,
) -> *mut bindings::kunit_resource {
    // SAFETY: caller supplies a live test and match callback. The list is
    // traversed in reverse under test->lock exactly as upstream
    // list_for_each_entry_reverse().
    unsafe {
        let lock = core::ptr::addr_of_mut!((*test).lock);
        let flags = spin_lock_irqsave(lock);
        let head = core::ptr::addr_of_mut!((*test).resources);
        let mut node = (*head).prev;
        let mut found = core::ptr::null_mut();

        while node != head {
            let res = (node as *mut u8).wrapping_sub(RESOURCE_NODE_OFFSET)
                as *mut bindings::kunit_resource;
            if match_(test, res, match_data) {
                kunit_get_resource(res);
                found = res;
                break;
            }
            node = (*node).prev;
        }

        spin_unlock_irqrestore(lock, flags);
        found
    }
}

#[inline(always)]
fn resource_free_addr(free: bindings::kunit_resource_free_t) -> usize {
    match free {
        Some(func) => func as *const () as usize,
        None => 0,
    }
}

/// Allocate a zeroed constant-size kunit_resource through the exact kmalloc fast path.
#[inline(always)]
unsafe fn kzalloc_kunit_resource() -> *mut bindings::kunit_resource {
    // SAFETY: `kmalloc_caches` is the upstream cache table. A constant
    // 0x38-byte normal allocation uses kmalloc index 6; the normal row is
    // contiguous at the table base in this configuration.
    unsafe {
        let table = core::ptr::addr_of!(bindings::kmalloc_caches) as *const *mut bindings::kmem_cache;
        let cache = core::ptr::read(table.add(KUNIT_RESOURCE_KMALLOC_INDEX));
        bindings::__kmalloc_cache_noprof(
            cache,
            bindings::GFP_KERNEL | bindings::__GFP_ZERO,
            KUNIT_RESOURCE_SIZE,
        ) as *mut bindings::kunit_resource
    }
}

unsafe extern "C" fn kunit_platform_device_alloc_init(
    res: *mut bindings::kunit_resource,
    context: *mut c_void,
) -> c_int {
    // SAFETY: KUnit passes a live allocation-parameter object as context and a
    // zeroed resource object. Ownership of a successfully allocated platform
    // device is transferred to res->data exactly as upstream.
    unsafe {
        let params = context as *const KunitPlatformDeviceAllocParams;
        let pdev = bindings::platform_device_alloc((*params).name, (*params).id);
        if pdev.is_null() {
            return -ENOMEM;
        }

        (*res).data = pdev as *mut c_void;
        0
    }
}

unsafe extern "C" fn kunit_platform_device_alloc_exit(res: *mut bindings::kunit_resource) {
    // SAFETY: res->data is the platform device installed by alloc_init.
    unsafe { bindings::platform_device_put((*res).data as *mut bindings::platform_device) }
}

unsafe extern "C" fn kunit_platform_device_add_exit(res: *mut bindings::kunit_resource) {
    // SAFETY: res->data is the registered platform device owned by this resource.
    unsafe { bindings::platform_device_unregister((*res).data as *mut bindings::platform_device) }
}

unsafe extern "C" fn kunit_platform_device_alloc_match(
    _test: *mut bindings::kunit,
    res: *mut bindings::kunit_resource,
    match_data: *mut c_void,
) -> bool {
    // SAFETY: match_data is the platform-device pointer supplied by the caller.
    unsafe {
        (*res).data == match_data
            && resource_free_addr((*res).free)
                == kunit_platform_device_alloc_exit as *const () as usize
    }
}

unsafe extern "C" fn kunit_platform_device_add_match(
    _test: *mut bindings::kunit,
    res: *mut bindings::kunit_resource,
    match_data: *mut c_void,
) -> bool {
    // SAFETY: match_data is the platform-device pointer supplied by the caller.
    unsafe {
        (*res).data == match_data
            && resource_free_addr((*res).free)
                == kunit_platform_device_add_exit as *const () as usize
    }
}

unsafe extern "C" fn platform_device_unregister_wrapper(in_: *mut c_void) {
    // SAFETY: KUnit passes the platform device registered as this action's context.
    unsafe { bindings::platform_device_unregister(in_ as *mut bindings::platform_device) }
}

unsafe extern "C" fn platform_driver_unregister_wrapper(in_: *mut c_void) {
    // SAFETY: KUnit passes the platform driver registered as this action's context.
    unsafe { bindings::platform_driver_unregister(in_ as *mut bindings::platform_driver) }
}

/// Allocate a KUnit test-managed platform device.
///
/// # Safety
///
/// `test` and `name` must satisfy the upstream C API contract.
#[no_mangle]
pub unsafe extern "C" fn kunit_platform_device_alloc(
    test: *mut bindings::kunit,
    name: *const c_char,
    id: c_int,
) -> *mut bindings::platform_device {
    let params = KunitPlatformDeviceAllocParams { name, id };

    // SAFETY: forwarded upstream API contract. This is the exact inline
    // kunit_alloc_resource composition: allocate a zeroed resource, mark it
    // KUnit-owned, add it with the initializer, and return res->data only when
    // initialization and insertion succeed.
    unsafe {
        let res = kzalloc_kunit_resource();
        if res.is_null() {
            return core::ptr::null_mut();
        }

        (*res).should_kfree = true;
        if bindings::__kunit_add_resource(
            test,
            Some(kunit_platform_device_alloc_init),
            Some(kunit_platform_device_alloc_exit),
            res,
            core::ptr::addr_of!(params) as *mut c_void,
        ) == 0
        {
            return (*res).data as *mut bindings::platform_device;
        }

        core::ptr::null_mut()
    }
}

/// Register a KUnit test-managed platform device.
///
/// # Safety
///
/// `test` and `pdev` must satisfy the upstream C API and device-core ownership
/// contract.
#[no_mangle]
pub unsafe extern "C" fn kunit_platform_device_add(
    test: *mut bindings::kunit,
    pdev: *mut bindings::platform_device,
) -> c_int {
    // SAFETY: forwarded upstream API contract. If the device came from
    // kunit_platform_device_alloc, transfer its reference by replacing the
    // resource free hook; otherwise register the unregister action.
    unsafe {
        let ret = bindings::platform_device_add(pdev);
        if ret != 0 {
            return ret;
        }

        let res = kunit_find_resource(
            test,
            kunit_platform_device_alloc_match,
            pdev as *mut c_void,
        );
        if !res.is_null() {
            (*res).free = Some(kunit_platform_device_add_exit);
            kunit_put_resource(res);
            0
        } else {
            bindings::kunit_add_action_or_reset(
                test,
                Some(platform_device_unregister_wrapper),
                pdev as *mut c_void,
            )
        }
    }
}

/// Register a KUnit test-managed platform device described by platform-device info.
///
/// # Safety
///
/// `test` and `pdevinfo` must satisfy the upstream C API contract.
#[no_mangle]
pub unsafe extern "C" fn kunit_platform_device_register_full(
    test: *mut bindings::kunit,
    pdevinfo: *const bindings::platform_device_info,
) -> *mut bindings::platform_device {
    // SAFETY: forwarded upstream API contract. `kunit_add_action_or_reset`
    // unregisters the device immediately if action registration fails, exactly
    // as in C; the error return is sign-extended into an error pointer.
    unsafe {
        let pdev = bindings::platform_device_register_full(pdevinfo);
        if is_err(pdev as *const c_void) {
            return pdev;
        }

        let ret = bindings::kunit_add_action_or_reset(
            test,
            Some(platform_device_unregister_wrapper),
            pdev as *mut c_void,
        );
        if ret != 0 {
            return err_ptr(ret);
        }

        pdev
    }
}

/// Unregister a KUnit-managed platform device and cancel its release action.
///
/// # Safety
///
/// `test` and `pdev` must satisfy the upstream C API contract.
#[no_mangle]
pub unsafe extern "C" fn kunit_platform_device_unregister(
    test: *mut bindings::kunit,
    pdev: *mut bindings::platform_device,
) {
    // SAFETY: forwarded upstream API contract. For a resource-backed device,
    // nulling the free hook prevents a second unregister; otherwise cancel the
    // deferred unregister action before unregistering now.
    unsafe {
        let res = kunit_find_resource(
            test,
            kunit_platform_device_add_match,
            pdev as *mut c_void,
        );
        if !res.is_null() {
            (*res).free = None;
            kunit_put_resource(res);
        } else {
            bindings::kunit_remove_action(
                test,
                Some(platform_device_unregister_wrapper),
                pdev as *mut c_void,
            );
        }

        bindings::platform_device_unregister(pdev);
    }
}

unsafe extern "C" fn kunit_platform_device_probe_notify(
    nb: *mut bindings::notifier_block,
    event: c_ulong,
    data: *mut c_void,
) -> c_int {
    // SAFETY: nb is the embedded notifier member of a live probe notifier
    // object allocated by prepare_wait_for_probe.
    unsafe {
        let knb = (nb as *mut u8)
            .wrapping_sub(core::mem::offset_of!(KunitPlatformDeviceProbeNb, nb))
            as *mut KunitPlatformDeviceProbeNb;
        if event != BUS_NOTIFY_BOUND_DRIVER || (*knb).dev != data as *mut bindings::device {
            return NOTIFY_DONE;
        }

        bindings::complete((*knb).x);
        NOTIFY_OK
    }
}

unsafe extern "C" fn kunit_platform_device_probe_nb_remove(nb: *mut c_void) {
    // SAFETY: nb is the embedded notifier_block action context installed by
    // prepare_wait_for_probe.
    unsafe {
        bindings::bus_unregister_notifier(
            core::ptr::addr_of!(bindings::platform_bus_type),
            nb as *mut bindings::notifier_block,
        );
    }
}

/// Prepare a completion variable to wait for a platform device to probe.
///
/// # Safety
///
/// `test`, `pdev`, and `x` must satisfy the upstream C API and completion
/// lifetime contract.
#[no_mangle]
pub unsafe extern "C" fn kunit_platform_device_prepare_wait_for_probe(
    test: *mut bindings::kunit,
    pdev: *mut bindings::platform_device,
    x: *mut bindings::completion,
) -> c_int {
    // SAFETY: forwarded upstream API contract. The allocation is KUnit-owned
    // and zeroed; the notifier is unregistered either by the deferred action or
    // remains unnecessary when the device is already bound and the allocation
    // is explicitly freed.
    unsafe {
        let dev = core::ptr::addr_of_mut!((*pdev).dev);
        let knb = bindings::kunit_kmalloc_array(
            test,
            1,
            core::mem::size_of::<KunitPlatformDeviceProbeNb>(),
            bindings::GFP_KERNEL | bindings::__GFP_ZERO,
        ) as *mut KunitPlatformDeviceProbeNb;
        if knb.is_null() {
            return -ENOMEM;
        }

        (*knb).nb.notifier_call = Some(kunit_platform_device_probe_notify);
        (*knb).dev = dev;
        (*knb).x = x;

        bindings::mutex_lock(core::ptr::addr_of_mut!((*dev).mutex));
        let bound = bindings::device_is_bound(dev);
        if bound {
            bindings::mutex_unlock(core::ptr::addr_of_mut!((*dev).mutex));
            bindings::complete(x);
            bindings::kunit_kfree(test, knb as *const c_void);
            return 0;
        }

        let nb = core::ptr::addr_of_mut!((*knb).nb);
        bindings::bus_register_notifier(core::ptr::addr_of!(bindings::platform_bus_type), nb);
        bindings::mutex_unlock(core::ptr::addr_of_mut!((*dev).mutex));

        bindings::kunit_add_action_or_reset(
            test,
            Some(kunit_platform_device_probe_nb_remove),
            nb as *mut c_void,
        )
    }
}

/// Register a KUnit test-managed platform driver.
///
/// # Safety
///
/// `test` and `drv` must satisfy the upstream C API contract.
#[no_mangle]
pub unsafe extern "C" fn kunit_platform_driver_register(
    test: *mut bindings::kunit,
    drv: *mut bindings::platform_driver,
) -> c_int {
    // SAFETY: forwarded upstream API contract. THIS_MODULE is null in this
    // built-in object and KBUILD_MODNAME is the exact "kunit" literal.
    unsafe {
        let ret = bindings::__platform_driver_register(
            drv,
            core::ptr::null_mut(),
            stroff!(0) as *const c_char,
        );
        if ret != 0 {
            return ret;
        }

        bindings::kunit_add_action_or_reset(
            test,
            Some(platform_driver_unregister_wrapper),
            drv as *mut c_void,
        )
    }
}

// Ordered pristine export emission. All six exports are GPL-only; the
// addressable entries are in reverse export order exactly as GCC emits them.
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_kunit_platform_device_alloc:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad kunit_platform_device_alloc",
    "__export_symbol_kunit_platform_device_add:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad kunit_platform_device_add",
    "__export_symbol_kunit_platform_device_register_full:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad kunit_platform_device_register_full",
    "__export_symbol_kunit_platform_device_unregister:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad kunit_platform_device_unregister",
    "__export_symbol_kunit_platform_device_prepare_wait_for_probe:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad kunit_platform_device_prepare_wait_for_probe",
    "__export_symbol_kunit_platform_driver_register:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad kunit_platform_driver_register",
    ".section \".discard.addressable\", \"aw\"",
    ".balign 8",
    "__UNIQUE_ID_addressable_kunit_platform_driver_register_239:",
    ".quad kunit_platform_driver_register",
    "__UNIQUE_ID_addressable_kunit_platform_device_prepare_wait_for_probe_238:",
    ".quad kunit_platform_device_prepare_wait_for_probe",
    "__UNIQUE_ID_addressable_kunit_platform_device_unregister_237:",
    ".quad kunit_platform_device_unregister",
    "__UNIQUE_ID_addressable_kunit_platform_device_register_full_236:",
    ".quad kunit_platform_device_register_full",
    "__UNIQUE_ID_addressable_kunit_platform_device_add_235:",
    ".quad kunit_platform_device_add",
    "__UNIQUE_ID_addressable_kunit_platform_device_alloc_234:",
    ".quad kunit_platform_device_alloc",
    ".previous",
);
