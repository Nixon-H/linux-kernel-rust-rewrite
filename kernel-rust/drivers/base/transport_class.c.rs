// SPDX-License-Identifier: GPL-2.0
//! Source-level Rust implementation of drivers/base/transport_class.c.

#![allow(missing_docs)]
#![allow(unsafe_op_in_unsafe_fn)]
#![allow(dead_code)]
#![allow(non_upper_case_globals)]

use core::ffi::{c_int, c_void};

#[repr(C)]
pub struct AttributeContainer {
    pub _pad0: [u8; 0x38],
    pub class: *mut c_void,
    pub _pad1: [u8; 0x18],
    pub flags: u64,
}

#[repr(C)]
pub struct TransportClass {
    pub class: [u8; 0x60],
    pub setup: Option<
        unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> c_int,
    >,
    pub configure: Option<
        unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> c_int,
    >,
    pub remove: Option<
        unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> c_int,
    >,
}

#[repr(C)]
pub struct AnonTransportClass {
    pub tclass: TransportClass,
    pub container: AttributeContainer,
}

extern "C" {
    fn class_register(class: *mut c_void) -> c_int;
    fn class_unregister(class: *mut c_void);
    fn attribute_container_register(cont: *mut c_void);
    fn attribute_container_unregister(cont: *mut c_void) -> c_int;
    fn attribute_container_add_device(
        dev: *mut c_void,
        fn_: unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> c_int,
    );
    fn attribute_container_device_trigger_safe(
        dev: *mut c_void,
        fn_: unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> c_int,
        undo: unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> c_int,
    ) -> c_int;
    fn attribute_container_device_trigger(
        dev: *mut c_void,
        fn_: unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> c_int,
    );
    fn attribute_container_add_class_device(classdev: *mut c_void) -> c_int;
    fn attribute_container_class_device_del(classdev: *mut c_void);
    fn attribute_container_remove_device(
        dev: *mut c_void,
        fn_: unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void),
    );
    fn put_device(dev: *mut c_void);
}

#[no_mangle]
pub unsafe extern "C" fn transport_class_register(tclass: *mut TransportClass) -> c_int {
    class_register(tclass as *mut c_void)
}

#[no_mangle]
pub unsafe extern "C" fn transport_class_unregister(tclass: *mut TransportClass) {
    class_unregister(tclass as *mut c_void);
}

#[no_mangle]
unsafe extern "C" fn anon_transport_dummy_function(
    _tc: *mut c_void,
    _dev: *mut c_void,
    _cdev: *mut c_void,
) -> c_int {
    0
}

#[no_mangle]
pub unsafe extern "C" fn anon_transport_class_register(
    atc: *mut AnonTransportClass,
) {
    let cont = core::ptr::addr_of_mut!((*atc).container);
    (*cont).class = atc as *mut c_void;
    (*cont).flags |= 1;
    attribute_container_register(cont as *mut c_void);
    (*atc).tclass.setup = Some(anon_transport_dummy_function);
    (*atc).tclass.remove = Some(anon_transport_dummy_function);
}

#[no_mangle]
pub unsafe extern "C" fn anon_transport_class_unregister(
    atc: *mut AnonTransportClass,
) {
    let cont = core::ptr::addr_of_mut!((*atc).container);
    if attribute_container_unregister(cont as *mut c_void) != 0 {
        core::arch::asm!("ud2", options(noreturn));
    }
}

#[no_mangle]
unsafe extern "C" fn transport_setup_classdev(
    cont: *mut c_void,
    dev: *mut c_void,
    classdev: *mut c_void,
) -> c_int {
    let tclass = *((cont as *const u8).add(0x38) as *const *mut TransportClass);
    if let Some(setup) = (*tclass).setup {
        setup(cont, dev, classdev);
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn transport_setup_device(dev: *mut c_void) {
    attribute_container_add_device(dev, transport_setup_classdev);
}

#[no_mangle]
unsafe extern "C" fn transport_add_class_device(
    cont: *mut c_void,
    dev: *mut c_void,
    classdev: *mut c_void,
) -> c_int {
    let tclass = *((cont as *const u8).add(0x38) as *const *mut TransportClass);
    let error = attribute_container_add_class_device(classdev);
    if error != 0 {
        if let Some(remove) = (*tclass).remove {
            remove(cont, dev, classdev);
        }
    }
    error
}

#[no_mangle]
pub unsafe extern "C" fn transport_add_device(dev: *mut c_void) -> c_int {
    attribute_container_device_trigger_safe(
        dev,
        transport_add_class_device,
        transport_remove_classdev,
    )
}

#[no_mangle]
unsafe extern "C" fn transport_configure(
    cont: *mut c_void,
    dev: *mut c_void,
    classdev: *mut c_void,
) -> c_int {
    let tclass = *((cont as *const u8).add(0x38) as *const *mut TransportClass);
    if let Some(configure) = (*tclass).configure {
        configure(cont, dev, classdev);
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn transport_configure_device(dev: *mut c_void) {
    attribute_container_device_trigger(dev, transport_configure);
}

#[no_mangle]
unsafe extern "C" fn transport_remove_classdev(
    cont: *mut c_void,
    dev: *mut c_void,
    classdev: *mut c_void,
) -> c_int {
    let tclass = *((cont as *const u8).add(0x38) as *const *mut TransportClass);
    if let Some(remove) = (*tclass).remove {
        remove(cont, dev, classdev);
    }
    let is_dummy = match (*tclass).remove {
        Some(f) => f as usize == anon_transport_dummy_function as *const () as usize,
        None => false,
    };
    if !is_dummy {
        attribute_container_class_device_del(classdev);
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn transport_remove_device(dev: *mut c_void) {
    attribute_container_device_trigger(dev, transport_remove_classdev);
}

#[no_mangle]
unsafe extern "C" fn transport_destroy_classdev(
    cont: *mut c_void,
    _dev: *mut c_void,
    classdev: *mut c_void,
) {
    let tclass = *((cont as *const u8).add(0x38) as *const *mut TransportClass);
    let is_dummy = match (*tclass).remove {
        Some(f) => f as usize == anon_transport_dummy_function as *const () as usize,
        None => false,
    };
    if !is_dummy {
        put_device(classdev);
    }
}

#[no_mangle]
pub unsafe extern "C" fn transport_destroy_device(dev: *mut c_void) {
    attribute_container_remove_device(dev, transport_destroy_classdev);
}

core::arch::global_asm!(
    ".pushsection .export_symbol,\"a\",@progbits",
    ".p2align 3",
    ".type __export_symbol_transport_class_register,@object",
    "__export_symbol_transport_class_register:",
    ".size __export_symbol_transport_class_register,0x10",
    ".byte 0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".type __export_symbol_transport_class_unregister,@object",
    "__export_symbol_transport_class_unregister:",
    ".size __export_symbol_transport_class_unregister,0x10",
    ".byte 0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".type __export_symbol_anon_transport_class_register,@object",
    "__export_symbol_anon_transport_class_register:",
    ".size __export_symbol_anon_transport_class_register,0x10",
    ".byte 0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".type __export_symbol_anon_transport_class_unregister,@object",
    "__export_symbol_anon_transport_class_unregister:",
    ".size __export_symbol_anon_transport_class_unregister,0x10",
    ".byte 0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".type __export_symbol_transport_setup_device,@object",
    "__export_symbol_transport_setup_device:",
    ".size __export_symbol_transport_setup_device,0x10",
    ".byte 0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".type __export_symbol_transport_add_device,@object",
    "__export_symbol_transport_add_device:",
    ".size __export_symbol_transport_add_device,0x10",
    ".byte 0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".type __export_symbol_transport_configure_device,@object",
    "__export_symbol_transport_configure_device:",
    ".size __export_symbol_transport_configure_device,0x10",
    ".byte 0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".type __export_symbol_transport_remove_device,@object",
    "__export_symbol_transport_remove_device:",
    ".size __export_symbol_transport_remove_device,0x10",
    ".byte 0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".type __export_symbol_transport_destroy_device,@object",
    "__export_symbol_transport_destroy_device:",
    ".size __export_symbol_transport_destroy_device,0x10",
    ".byte 0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".reloc 0x8,R_X86_64_64,transport_class_register+0x0",
    ".reloc 0x18,R_X86_64_64,transport_class_unregister+0x0",
    ".reloc 0x28,R_X86_64_64,anon_transport_class_register+0x0",
    ".reloc 0x38,R_X86_64_64,anon_transport_class_unregister+0x0",
    ".reloc 0x48,R_X86_64_64,transport_setup_device+0x0",
    ".reloc 0x58,R_X86_64_64,transport_add_device+0x0",
    ".reloc 0x68,R_X86_64_64,transport_configure_device+0x0",
    ".reloc 0x78,R_X86_64_64,transport_remove_device+0x0",
    ".reloc 0x88,R_X86_64_64,transport_destroy_device+0x0",
    ".popsection",
);

core::arch::global_asm!(
    ".pushsection .discard.addressable,\"wa\",@progbits",
    ".p2align 3",
    ".type __UNIQUE_ID_addressable_transport_class_register_233,@object",
    "__UNIQUE_ID_addressable_transport_class_register_233:",
    ".size __UNIQUE_ID_addressable_transport_class_register_233,0x8",
    ".byte 0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".type __UNIQUE_ID_addressable_transport_class_unregister_234,@object",
    "__UNIQUE_ID_addressable_transport_class_unregister_234:",
    ".size __UNIQUE_ID_addressable_transport_class_unregister_234,0x8",
    ".byte 0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".type __UNIQUE_ID_addressable_anon_transport_class_register_235,@object",
    "__UNIQUE_ID_addressable_anon_transport_class_register_235:",
    ".size __UNIQUE_ID_addressable_anon_transport_class_register_235,0x8",
    ".byte 0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".type __UNIQUE_ID_addressable_anon_transport_class_unregister_236,@object",
    "__UNIQUE_ID_addressable_anon_transport_class_unregister_236:",
    ".size __UNIQUE_ID_addressable_anon_transport_class_unregister_236,0x8",
    ".byte 0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".type __UNIQUE_ID_addressable_transport_setup_device_237,@object",
    "__UNIQUE_ID_addressable_transport_setup_device_237:",
    ".size __UNIQUE_ID_addressable_transport_setup_device_237,0x8",
    ".byte 0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".type __UNIQUE_ID_addressable_transport_add_device_238,@object",
    "__UNIQUE_ID_addressable_transport_add_device_238:",
    ".size __UNIQUE_ID_addressable_transport_add_device_238,0x8",
    ".byte 0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".type __UNIQUE_ID_addressable_transport_configure_device_239,@object",
    "__UNIQUE_ID_addressable_transport_configure_device_239:",
    ".size __UNIQUE_ID_addressable_transport_configure_device_239,0x8",
    ".byte 0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".type __UNIQUE_ID_addressable_transport_remove_device_240,@object",
    "__UNIQUE_ID_addressable_transport_remove_device_240:",
    ".size __UNIQUE_ID_addressable_transport_remove_device_240,0x8",
    ".byte 0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".type __UNIQUE_ID_addressable_transport_destroy_device_241,@object",
    "__UNIQUE_ID_addressable_transport_destroy_device_241:",
    ".size __UNIQUE_ID_addressable_transport_destroy_device_241,0x8",
    ".byte 0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".reloc 0x0,R_X86_64_64,transport_class_register+0x0",
    ".reloc 0x8,R_X86_64_64,transport_class_unregister+0x0",
    ".reloc 0x10,R_X86_64_64,anon_transport_class_register+0x0",
    ".reloc 0x18,R_X86_64_64,anon_transport_class_unregister+0x0",
    ".reloc 0x20,R_X86_64_64,transport_setup_device+0x0",
    ".reloc 0x28,R_X86_64_64,transport_add_device+0x0",
    ".reloc 0x30,R_X86_64_64,transport_configure_device+0x0",
    ".reloc 0x38,R_X86_64_64,transport_remove_device+0x0",
    ".reloc 0x40,R_X86_64_64,transport_destroy_device+0x0",
    ".popsection",
);
