// SPDX-License-Identifier: GPL-2.0-only
//! Source-level Rust implementation of drivers/base/faux.c.

#![allow(missing_docs)]
#![allow(unsafe_op_in_unsafe_fn)]
#![allow(dead_code)]
#![allow(non_upper_case_globals)]

use core::ffi::{c_char, c_int, c_uint, c_void};

const FAUX_OBJECT_SIZE: usize = 0x1e0;
const FAUX_OPS_OFFSET: usize = 0x1d0;
const FAUX_GROUPS_OFFSET: usize = 0x1d8;
const DEV_PARENT_OFFSET: usize = 0x40;
const DEV_BUS_OFFSET: usize = 0x60;
const DEV_DRIVER_OFFSET: usize = 0x68;
const DEV_RELEASE_OFFSET: usize = 0x1a0;
const DEV_PM_FLAGS_OFFSET: usize = 0xe4;
const GFP_KERNEL_ZERO: c_uint = 0xdc0;

#[repr(C)]
pub struct FauxDeviceOps {
    pub probe: Option<unsafe extern "C" fn(*mut c_void) -> c_int>,
    pub remove: Option<unsafe extern "C" fn(*mut c_void)>,
}

#[repr(C)]
pub struct FauxObject {
    pub dev: [u8; FAUX_OPS_OFFSET],
    pub faux_ops: *mut FauxDeviceOps,
    pub groups: *const *const c_void,
}

extern "C" {
    static kmalloc_caches: [u8; 0];
    static mut faux_bus_root: *mut c_void;
    static faux_bus_type: [u8; 0xa8];
    static faux_driver: [u8; 0x98];
    fn __kmalloc_cache_noprof(cache: *const c_void, flags: c_uint, size: usize) -> *mut c_void;
    fn kfree(obj: *const c_void);
    fn device_initialize(dev: *mut c_void);
    fn device_add(dev: *mut c_void) -> c_int;
    fn device_del(dev: *mut c_void);
    fn put_device(dev: *mut c_void);
    fn dev_set_name(dev: *mut c_void, fmt: *const c_char, ...);
    fn device_add_groups(dev: *mut c_void, groups: *const *const c_void) -> c_int;
    fn device_remove_groups(dev: *mut c_void, groups: *const *const c_void);
    fn _printk(fmt: *const u8, ...) -> c_int;
    fn __root_device_register(name: *const c_char, owner: *mut c_void) -> *mut c_void;
    fn root_device_unregister(dev: *mut c_void);
    fn bus_register(bus: *const c_void) -> c_int;
    fn bus_unregister(bus: *const c_void);
    fn driver_register(drv: *const c_void) -> c_int;
}

#[no_mangle]
unsafe extern "C" fn faux_match(
    _dev: *mut c_void,
    _drv: *const c_void,
) -> c_int {
    1
}

#[no_mangle]
unsafe extern "C" fn faux_probe(dev: *mut c_void) -> c_int {
    let faux_ops = *((dev as *const u8).add(FAUX_OPS_OFFSET) as *const *mut FauxDeviceOps);
    if !faux_ops.is_null() {
        if let Some(probe) = (*faux_ops).probe {
            let ret = probe(dev);
            if ret != 0 {
                return ret;
            }
        }
    }
    let groups = *((dev as *const u8).add(FAUX_GROUPS_OFFSET) as *const *const *const c_void);
    let ret = device_add_groups(dev, groups);
    if ret != 0 && !faux_ops.is_null() {
        if let Some(remove) = (*faux_ops).remove {
            remove(dev);
        }
    }
    ret
}

#[no_mangle]
unsafe extern "C" fn faux_remove(dev: *mut c_void) {
    let faux_ops = *((dev as *const u8).add(FAUX_OPS_OFFSET) as *const *mut FauxDeviceOps);
    let groups = *((dev as *const u8).add(FAUX_GROUPS_OFFSET) as *const *const *const c_void);
    device_remove_groups(dev, groups);
    if !faux_ops.is_null() {
        if let Some(remove) = (*faux_ops).remove {
            remove(dev);
        }
    }
}

#[no_mangle]
unsafe extern "C" fn faux_device_release(dev: *mut c_void) {
    kfree(dev);
}

#[no_mangle]
pub unsafe extern "C" fn faux_device_create_with_groups(
    name: *const c_char,
    parent: *mut c_void,
    faux_ops: *const FauxDeviceOps,
    groups: *const *const c_void,
) -> *mut c_void {
    if faux_bus_root.is_null() {
        return core::ptr::null_mut();
    }
    let faux_obj = __kmalloc_cache_noprof(
        kmalloc_caches.as_ptr().add(0x44) as *const c_void,
        GFP_KERNEL_ZERO,
        FAUX_OBJECT_SIZE,
    );
    if faux_obj.is_null() {
        return core::ptr::null_mut();
    }
    *((faux_obj as *mut u8).add(FAUX_OPS_OFFSET) as *mut *mut FauxDeviceOps) =
        faux_ops as *mut FauxDeviceOps;
    *((faux_obj as *mut u8).add(FAUX_GROUPS_OFFSET) as *mut *const *const c_void) = groups;

    let dev = faux_obj;
    device_initialize(dev);
    *((dev as *mut u8).add(DEV_RELEASE_OFFSET) as *mut *const c_void) =
        faux_device_release as *const c_void;
    let actual_parent = if parent.is_null() { faux_bus_root } else { parent };
    *((dev as *mut u8).add(DEV_PARENT_OFFSET) as *mut *mut c_void) = actual_parent;
    *((dev as *mut u8).add(DEV_BUS_OFFSET) as *mut *const c_void) =
        faux_bus_type.as_ptr() as *const c_void;
    dev_set_name(dev, b"%s\0".as_ptr() as *const c_char, name);
    *((dev as *mut u8).add(DEV_PM_FLAGS_OFFSET)) |= 0x80;

    let ret = device_add(dev);
    if ret != 0 {
        _printk(
            b"\x013%s: device_add for faux device '%s' failed with %d\n\0".as_ptr(),
            b"faux_device_create_with_groups\0".as_ptr(),
            name,
            ret,
        );
        put_device(dev);
        return core::ptr::null_mut();
    }
    if (*((dev as *const u8).add(DEV_DRIVER_OFFSET) as *const *mut c_void)).is_null() {
        device_del(dev);
        put_device(dev);
        return core::ptr::null_mut();
    }
    faux_obj
}

#[no_mangle]
pub unsafe extern "C" fn faux_device_create(
    name: *const c_char,
    parent: *mut c_void,
    faux_ops: *const FauxDeviceOps,
) -> *mut c_void {
    faux_device_create_with_groups(
        name,
        parent,
        faux_ops,
        core::ptr::null(),
    )
}

#[no_mangle]
pub unsafe extern "C" fn faux_device_destroy(faux_dev: *mut c_void) {
    if faux_dev.is_null() {
        return;
    }
    device_del(faux_dev);
    put_device(faux_dev);
}

#[no_mangle]
#[link_section = ".init.text"]
pub unsafe extern "C" fn faux_bus_init() -> c_int {
    let root = __root_device_register(b"faux\0".as_ptr() as *const c_char, core::ptr::null_mut());
    if (root as usize) >= 0xffff_ffff_ffff_f001usize {
        return root as isize as c_int;
    }
    let ret = bus_register(faux_bus_type.as_ptr() as *const c_void);
    if ret != 0 {
        root_device_unregister(root);
        return ret;
    }
    let ret = driver_register(faux_driver.as_ptr() as *const c_void);
    if ret != 0 {
        bus_unregister(faux_bus_type.as_ptr() as *const c_void);
        root_device_unregister(root);
        return ret;
    }
    faux_bus_root = root;
    0
}

core::arch::global_asm!(
    ".pushsection .rodata.str1.1,\"aMS\",@progbits,1",
    ".Lfaux_bus_name:",
    ".asciz \"faux\"",
    ".Lfaux_driver_name:",
    ".asciz \"faux_driver\"",
    ".popsection",
);

core::arch::global_asm!(
    ".pushsection .rodata,\"a\",@progbits",
    ".p2align 3",
    ".local faux_bus_type",
    ".type faux_bus_type,@object",
    ".size faux_bus_type,0xa8",
    "faux_bus_type:",
    ".zero 0xa8",
    ".reloc 0x0,R_X86_64_64,.Lfaux_bus_name",
    ".reloc 0x28,R_X86_64_64,faux_match",
    ".reloc 0x38,R_X86_64_64,faux_probe",
    ".reloc 0x48,R_X86_64_64,faux_remove",
    ".popsection",
);

core::arch::global_asm!(
    ".pushsection .data,\"aw\",@progbits",
    ".p2align 3",
    ".local faux_driver",
    ".type faux_driver,@object",
    ".size faux_driver,0x98",
    "faux_driver:",
    ".quad 0",
    ".quad 0",
    ".zero 0x10",
    ".long 1",
    ".long 2",
    ".zero 0x70",
    ".reloc 0x0,R_X86_64_64,.Lfaux_driver_name",
    ".reloc 0x8,R_X86_64_64,faux_bus_type",
    ".popsection",
);

core::arch::global_asm!(
    ".pushsection .bss,\"aw\",@nobits",
    ".p2align 3",
    ".local faux_bus_root",
    ".type faux_bus_root,@object",
    ".size faux_bus_root,0x8",
    "faux_bus_root:",
    ".zero 0x8",
    ".popsection",
);

core::arch::global_asm!(
    ".pushsection .export_symbol,\"a\",@progbits",
    ".p2align 3",
    ".type __export_symbol_faux_device_create_with_groups,@object",
    "__export_symbol_faux_device_create_with_groups:",
    ".size __export_symbol_faux_device_create_with_groups,0x10",
    ".byte 0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".type __export_symbol_faux_device_create,@object",
    "__export_symbol_faux_device_create:",
    ".size __export_symbol_faux_device_create,0x10",
    ".byte 0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".type __export_symbol_faux_device_destroy,@object",
    "__export_symbol_faux_device_destroy:",
    ".size __export_symbol_faux_device_destroy,0x10",
    ".byte 0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".reloc 0x8,R_X86_64_64,faux_device_create_with_groups+0x0",
    ".reloc 0x18,R_X86_64_64,faux_device_create+0x0",
    ".reloc 0x28,R_X86_64_64,faux_device_destroy+0x0",
    ".popsection",
);

core::arch::global_asm!(
    ".pushsection .discard.addressable,\"wa\",@progbits",
    ".p2align 3",
    ".type __UNIQUE_ID_addressable_faux_device_create_with_groups_237,@object",
    "__UNIQUE_ID_addressable_faux_device_create_with_groups_237:",
    ".size __UNIQUE_ID_addressable_faux_device_create_with_groups_237,0x8",
    ".byte 0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".type __UNIQUE_ID_addressable_faux_device_create_238,@object",
    "__UNIQUE_ID_addressable_faux_device_create_238:",
    ".size __UNIQUE_ID_addressable_faux_device_create_238,0x8",
    ".byte 0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".type __UNIQUE_ID_addressable_faux_device_destroy_239,@object",
    "__UNIQUE_ID_addressable_faux_device_destroy_239:",
    ".size __UNIQUE_ID_addressable_faux_device_destroy_239,0x8",
    ".byte 0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".reloc 0x0,R_X86_64_64,faux_device_create_with_groups+0x0",
    ".reloc 0x8,R_X86_64_64,faux_device_create+0x0",
    ".reloc 0x10,R_X86_64_64,faux_device_destroy+0x0",
    ".popsection",
);
