// SPDX-License-Identifier: GPL-2.0
//! lib/kunit/device.c — KUnit-managed fake devices — exact Rust port.
//!
//! Batch E (lib/kunit). CONFIG_KUNIT=y. Object-verified layout:
//! sizeof(device_driver)=0x98, sizeof(device)=0x1d0,
//! sizeof(kunit_device)=0x1e0, device parent=0x40, bus=0x60,
//! dma_mask=0x120, coherent_dma_mask=0x128, release=0x1a0, kunit_device
//! owner=0x1d0 and driver=0x1d8. kunit_device allocation uses kmalloc cache
//! index 9 and GFP_KERNEL|__GFP_ZERO=0xdc0. THIS_MODULE is null for this
//! built-in object. DMA_BIT_MASK(32)=0xffffffff. The pristine object has no
//! .modinfo; its .rodata is one zero-padded 0xa8-byte bus_type.

use kernel::bindings;
use kernel::ffi::{c_char, c_int, c_void};

const ENOMEM: c_int = 12;
const MAX_ERRNO_RANGE_START: usize = 0xfffffffffffff000;
const KUNIT_DEVICE_KMALLOC_INDEX: usize = 9;
const DMA_BIT_MASK_32: u64 = 0xffffffff;

const _: () = assert!(core::mem::size_of::<bindings::device_driver>() == 0x98);
const _: () = assert!(core::mem::size_of::<bindings::device>() == 0x1d0);
const _: () = assert!(core::mem::size_of::<KunitDevice>() == 0x1e0);
const _: () = assert!(core::mem::offset_of!(bindings::device, parent) == 0x40);
const _: () = assert!(core::mem::offset_of!(bindings::device, release) == 0x1a0);
const _: () = assert!(core::mem::offset_of!(bindings::device, dma_mask) == 0x120);
const _: () = assert!(core::mem::offset_of!(bindings::device, coherent_dma_mask) == 0x128);
const _: () = assert!(core::mem::offset_of!(bindings::device, bus) == 0x60);

/// A device owned by a KUnit test.
#[repr(C)]
struct KunitDevice {
    dev: bindings::device,
    owner: *mut bindings::kunit,
    driver: *const bindings::device_driver,
}

/// Exact concatenated contents of .rodata.str1.1 in the pristine object.
/// Offsets: name format=0x0, "kunit"=0x6; total size=0xc.
#[link_section = ".rodata.str1.1"]
static KUNIT_DEVICE_STRINGS: [u8; 0xc] = *b"%s.%s\0kunit\0";

macro_rules! stroff {
    ($off:expr) => {
        (core::ptr::addr_of!(KUNIT_DEVICE_STRINGS) as *const u8).wrapping_add($off)
    };
}

/// Sync wrapper for the immutable bus_type static.
#[repr(transparent)]
struct SyncBusType(bindings::bus_type);

unsafe impl Sync for SyncBusType {}

/// The KUnit bus type. Only `.name` is nonzero upstream; all other words and
/// trailing padding are zero, producing the pristine 0xa8-byte .rodata object.
#[export_name = "kunit_bus_type"]
static KUNIT_BUS_TYPE: SyncBusType = SyncBusType(bindings::bus_type {
    name: stroff!(6),
    dev_name: core::ptr::null(),
    bus_groups: core::ptr::null(),
    dev_groups: core::ptr::null(),
    drv_groups: core::ptr::null(),
    match_: None,
    uevent: None,
    probe: None,
    sync_state: None,
    remove: None,
    shutdown: None,
    irq_get_affinity: None,
    online: None,
    offline: None,
    suspend: None,
    resume: None,
    num_vf: None,
    dma_configure: None,
    dma_cleanup: None,
    pm: core::ptr::null(),
    driver_override: false,
});

/// Root device for the KUnit bus, parent of all kunit_devices.
#[export_name = "kunit_bus_device"]
static mut KUNIT_BUS_DEVICE: *mut bindings::device = core::ptr::null_mut();

#[inline(always)]
fn is_err(ptr: *const c_void) -> bool {
    ptr as usize > MAX_ERRNO_RANGE_START
}

#[inline(always)]
fn is_err_or_null(ptr: *const c_void) -> bool {
    ptr.is_null() || is_err(ptr)
}

#[inline(always)]
fn err_ptr<T>(err: c_int) -> *mut T {
    (err as isize as usize) as *mut T
}

#[inline(always)]
unsafe fn bus_device_read() -> *mut bindings::device {
    // SAFETY: this reads the file-local root-device word without creating an
    // intermediate reference to mutable static memory.
    unsafe { core::ptr::read(core::ptr::addr_of!(KUNIT_BUS_DEVICE)) }
}

#[inline(always)]
unsafe fn bus_device_write(dev: *mut bindings::device) {
    // SAFETY: this writes the file-local root-device word without creating an
    // intermediate reference to mutable static memory.
    unsafe { core::ptr::write(core::ptr::addr_of_mut!(KUNIT_BUS_DEVICE), dev) }
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn device_unregister_wrapper(in_: *mut c_void) {
    // SAFETY: KUnit passes the device registered as this action's context.
    unsafe { bindings::device_unregister(in_ as *mut bindings::device) }
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn driver_unregister_wrapper(in_: *mut c_void) {
    // SAFETY: KUnit passes the driver registered as this action's context.
    unsafe { bindings::driver_unregister(in_ as *mut bindings::device_driver) }
}

#[inline(never)]
#[no_mangle]
unsafe extern "C" fn kunit_device_release(dev: *mut bindings::device) {
    // SAFETY: dev is the first member of KunitDevice, so the device pointer
    // and containing allocation pointer are numerically identical.
    unsafe { bindings::kfree(dev as *const c_void) }
}

/// Allocate a zeroed constant-size kunit_device through the exact kmalloc fast path.
#[inline(always)]
unsafe fn kzalloc_kunit_device() -> *mut KunitDevice {
    // SAFETY: `kmalloc_caches` is the upstream cache table. A constant
    // 0x1e0-byte normal allocation uses kmalloc index 9; the normal row is
    // contiguous at the table base in this configuration.
    unsafe {
        let table = core::ptr::addr_of!(bindings::kmalloc_caches) as *const *mut bindings::kmem_cache;
        let cache = core::ptr::read(table.add(KUNIT_DEVICE_KMALLOC_INDEX));
        bindings::__kmalloc_cache_noprof(
            cache,
            bindings::GFP_KERNEL | bindings::__GFP_ZERO,
            core::mem::size_of::<KunitDevice>(),
        ) as *mut KunitDevice
    }
}

/// Create and register a KUnit-managed device driver on the KUnit bus.
///
/// # Safety
///
/// `test` and `name` must satisfy the upstream C API contract.
#[no_mangle]
pub unsafe extern "C" fn kunit_driver_create(
    test: *mut bindings::kunit,
    name: *const c_char,
) -> *mut bindings::device_driver {
    // SAFETY: forwarded upstream API contract. The driver allocation is
    // KUnit-managed; on registration failure the C implementation frees only
    // the driver allocation and returns the sign-extended error pointer.
    unsafe {
        let mut err = -ENOMEM;
        let driver = bindings::kunit_kmalloc_array(
            test,
            1,
            core::mem::size_of::<bindings::device_driver>(),
            bindings::GFP_KERNEL | bindings::__GFP_ZERO,
        ) as *mut bindings::device_driver;
        if driver.is_null() {
            return err_ptr(err);
        }

        (*driver).name = bindings::kunit_kstrdup_const(test, name, bindings::GFP_KERNEL);
        (*driver).bus = core::ptr::addr_of!(KUNIT_BUS_TYPE.0);
        (*driver).owner = core::ptr::null_mut();

        err = bindings::driver_register(driver);
        if err != 0 {
            bindings::kunit_kfree(test, driver as *const c_void);
            return err_ptr(err);
        }

        bindings::kunit_add_action(
            test,
            Some(driver_unregister_wrapper),
            driver as *mut c_void,
        );
        driver
    }
}

/// Create a kunit_device and attach it to the KUnit bus.
#[inline(never)]
#[no_mangle]
unsafe fn kunit_device_register_internal(
    test: *mut bindings::kunit,
    name: *const c_char,
) -> *mut KunitDevice {
    // SAFETY: caller supplies live test/name objects. Device registration and
    // failure unwinding use exactly the upstream device-core ownership rules.
    unsafe {
        let kunit_dev = kzalloc_kunit_device();
        if kunit_dev.is_null() {
            return err_ptr(-ENOMEM);
        }

        (*kunit_dev).owner = test;
        let dev = core::ptr::addr_of_mut!((*kunit_dev).dev);
        let mut err = bindings::dev_set_name(
            dev,
            stroff!(0),
            (*test).name,
            name,
        );
        if err != 0 {
            bindings::kfree(kunit_dev as *const c_void);
            return err_ptr(err);
        }

        (*dev).release = Some(kunit_device_release);
        (*dev).bus = core::ptr::addr_of!(KUNIT_BUS_TYPE.0);
        (*dev).parent = bus_device_read();

        err = bindings::device_register(dev);
        if err != 0 {
            bindings::put_device(dev);
            return err_ptr(err);
        }

        (*dev).dma_mask = core::ptr::addr_of_mut!((*dev).coherent_dma_mask);
        (*dev).coherent_dma_mask = DMA_BIT_MASK_32;

        bindings::kunit_add_action(
            test,
            Some(device_unregister_wrapper),
            dev as *mut c_void,
        );

        kunit_dev
    }
}

/// Create and register a KUnit-managed device using a caller-supplied driver.
///
/// # Safety
///
/// `test`, `name`, and the driver pointer must satisfy the upstream C API
/// contract. The driver argument is intentionally unused upstream.
#[no_mangle]
pub unsafe extern "C" fn kunit_device_register_with_driver(
    test: *mut bindings::kunit,
    name: *const c_char,
    _drv: *const bindings::device_driver,
) -> *mut bindings::device {
    // SAFETY: forwarded upstream API contract. device is the first member of
    // KunitDevice, so the return pointer is the containing object's device.
    unsafe {
        let kunit_dev = kunit_device_register_internal(test, name);
        if is_err_or_null(kunit_dev as *const c_void) {
            return kunit_dev as *mut bindings::device;
        }

        core::ptr::addr_of_mut!((*kunit_dev).dev)
    }
}

/// Create and register a KUnit-managed device and matching driver.
///
/// # Safety
///
/// `test` and `name` must satisfy the upstream C API contract.
#[no_mangle]
pub unsafe extern "C" fn kunit_device_register(
    test: *mut bindings::kunit,
    name: *const c_char,
) -> *mut bindings::device {
    // SAFETY: forwarded upstream API contract. If device creation fails, the
    // driver unregister action is released exactly as in the C error path.
    unsafe {
        let drv = kunit_driver_create(test, name);
        if is_err(drv as *const c_void) {
            return drv as *mut bindings::device;
        }

        let dev = kunit_device_register_internal(test, name);
        if is_err(dev as *const c_void) {
            bindings::kunit_release_action(
                test,
                Some(driver_unregister_wrapper),
                drv as *mut c_void,
            );
            return dev as *mut bindings::device;
        }

        (*dev).driver = drv;
        core::ptr::addr_of_mut!((*dev).dev)
    }
}

/// Unregister a KUnit-managed device early, including its managed driver.
///
/// # Safety
///
/// `test` and `dev` must satisfy the upstream C API ownership contract.
#[no_mangle]
pub unsafe extern "C" fn kunit_device_unregister(
    test: *mut bindings::kunit,
    dev: *mut bindings::device,
) {
    // SAFETY: forwarded upstream API contract. device is at offset zero in
    // KunitDevice, so the containing-object cast is exact.
    unsafe {
        let kunit_dev = dev as *mut KunitDevice;
        let driver = (*kunit_dev).driver;

        bindings::kunit_release_action(
            test,
            Some(device_unregister_wrapper),
            dev as *mut c_void,
        );
        if !driver.is_null() {
            let driver_name = (*driver).name;
            bindings::kunit_release_action(
                test,
                Some(driver_unregister_wrapper),
                driver as *mut c_void,
            );
            bindings::kunit_kfree_const(test, driver_name as *const c_void);
        }
    }
}

/// Register the KUnit bus used for fake devices.
///
/// # Safety
///
/// Must be called only by the KUnit core during its initialization, as in C.
#[no_mangle]
pub unsafe extern "C" fn kunit_bus_init() -> c_int {
    // SAFETY: the bus statics are immutable after initialization and the root
    // device registration/unregistration contracts are upstream's.
    unsafe {
        let root = bindings::__root_device_register(stroff!(6), core::ptr::null_mut());
        bus_device_write(root);
        if is_err(root as *const c_void) {
            return root as isize as c_int;
        }

        let error = bindings::bus_register(core::ptr::addr_of!(KUNIT_BUS_TYPE.0));
        if error != 0 {
            bindings::root_device_unregister(bus_device_read());
        }
        error
    }
}

/// Unregister the KUnit bus when the KUnit module is unloaded.
///
/// # Safety
///
/// Must be called only by the KUnit core during shutdown, as in C.
#[no_mangle]
pub unsafe extern "C" fn kunit_bus_shutdown() {
    // SAFETY: the root-device pointer is only mutated by this file's init and
    // shutdown operations, matching the upstream serialization contract.
    unsafe {
        let root = bus_device_read();
        if is_err_or_null(root as *const c_void) {
            return;
        }

        bindings::bus_unregister(core::ptr::addr_of!(KUNIT_BUS_TYPE.0));
        bindings::root_device_unregister(root);
        bus_device_write(core::ptr::null_mut());
    }
}

// Ordered pristine export emission. All four exports are GPL-only; the
// addressable entries are in reverse export order exactly as GCC emits them.
core::arch::global_asm!(
    ".section \".export_symbol\", \"a\"",
    "__export_symbol_kunit_driver_create:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad kunit_driver_create",
    "__export_symbol_kunit_device_register_with_driver:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad kunit_device_register_with_driver",
    "__export_symbol_kunit_device_register:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad kunit_device_register",
    "__export_symbol_kunit_device_unregister:",
    ".asciz \"GPL\"",
    ".ascii \"\\0\"",
    ".balign 8",
    ".quad kunit_device_unregister",
    ".section \".discard.addressable\", \"aw\"",
    ".balign 8",
    "__UNIQUE_ID_addressable_kunit_device_unregister_355:",
    ".quad kunit_device_unregister",
    "__UNIQUE_ID_addressable_kunit_device_register_354:",
    ".quad kunit_device_register",
    "__UNIQUE_ID_addressable_kunit_device_register_with_driver_353:",
    ".quad kunit_device_register_with_driver",
    "__UNIQUE_ID_addressable_kunit_driver_create_352:",
    ".quad kunit_driver_create",
    ".previous",
);
