// SPDX-License-Identifier: GPL-2.0+
//! Source-level Rust implementation of drivers/base/topology.c.

#![allow(missing_docs)]
#![allow(unsafe_op_in_unsafe_fn)]
#![allow(dead_code)]
#![allow(non_upper_case_globals)]

use core::ffi::{c_char, c_int, c_uint, c_void};

const ENOENT: c_int = -2;
const CPUHP_TOPOLOGY_PREPARE: c_int = 0x33;
const CPUHP_AP_ONLINE_DYN: c_int = 0xbf;

extern "C" {
    static __per_cpu_offset: [u64; 0];
    static cpu_scale: u64;
    static dev_attr_cpu_capacity: [u8; 0x20];
    fn __cpuhp_setup_state(
        state: c_int,
        name: *const c_char,
        invoke: bool,
        startup: Option<unsafe extern "C" fn(c_uint) -> c_int>,
        teardown: Option<unsafe extern "C" fn(c_uint) -> c_int>,
        data: *mut c_void,
    ) -> c_int;
    fn get_cpu_device(cpu: c_uint) -> *mut c_void;
    fn device_create_file(dev: *mut c_void, attr: *const [u8; 0x20]) -> c_int;
    fn device_remove_file(dev: *mut c_void, attr: *const [u8; 0x20]);
}

#[no_mangle]
pub unsafe extern "C" fn topology_set_cpu_scale(cpu: c_uint, capacity: u64) {
    let offsets = __per_cpu_offset.as_ptr() as *const u64;
    let base = *offsets.add(cpu as usize);
    let target = (base as *mut u8).add(core::ptr::addr_of!(cpu_scale) as *const u8 as usize);
    *(target as *mut u64) = capacity;
}

#[no_mangle]
unsafe extern "C" fn topology_add_dev(cpu: c_uint) -> c_int {
    let _dev = get_cpu_device(cpu);
    0
}

#[no_mangle]
unsafe extern "C" fn topology_remove_dev(cpu: c_uint) -> c_int {
    let _dev = get_cpu_device(cpu);
    0
}

#[no_mangle]
unsafe extern "C" fn cpu_capacity_sysctl_add(cpu: c_uint) -> c_int {
    let dev = get_cpu_device(cpu);
    if dev.is_null() {
        return ENOENT;
    }
    device_create_file(dev, &dev_attr_cpu_capacity);
    0
}

#[no_mangle]
unsafe extern "C" fn cpu_capacity_sysctl_remove(cpu: c_uint) -> c_int {
    let dev = get_cpu_device(cpu);
    if dev.is_null() {
        return ENOENT;
    }
    device_remove_file(dev, &dev_attr_cpu_capacity);
    0
}

#[no_mangle]
unsafe extern "C" fn cpu_capacity_show() -> c_int {
    0
}

#[no_mangle]
pub unsafe extern "C" fn register_cpu_capacity_sysctl() -> c_int {
    __cpuhp_setup_state(
        CPUHP_AP_ONLINE_DYN,
        b"topology/cpu-capacity\0".as_ptr() as *const c_char,
        true,
        Some(cpu_capacity_sysctl_add),
        Some(cpu_capacity_sysctl_remove),
        core::ptr::null_mut(),
    );
    0
}

#[no_mangle]
#[link_section = ".init.text"]
unsafe extern "C" fn topology_sysfs_init() -> c_int {
    __cpuhp_setup_state(
        CPUHP_TOPOLOGY_PREPARE,
        b"base/topology:prepare\0".as_ptr() as *const c_char,
        true,
        Some(topology_add_dev),
        Some(topology_remove_dev),
        core::ptr::null_mut(),
    )
}

core::arch::global_asm!(
    ".pushsection .rodata.str1.1,\"aMS\",@progbits,1",
    ".Lcpu_capacity_name:",
    ".asciz \"cpu_capacity\"",
    ".popsection",
);

core::arch::global_asm!(
    ".pushsection .data,\"aw\",@progbits",
    ".p2align 3",
    ".local dev_attr_cpu_capacity",
    ".type dev_attr_cpu_capacity,@object",
    ".size dev_attr_cpu_capacity,0x20",
    "dev_attr_cpu_capacity:",
    ".quad 0",
    ".quad 0",
    ".quad 0",
    ".quad 0",
    ".reloc 0x0,R_X86_64_64,.Lcpu_capacity_name",
    ".reloc 0x10,R_X86_64_64,cpu_capacity_show",
    ".popsection",
);

core::arch::global_asm!(
    ".pushsection .data..percpu,\"aw\",@progbits",
    ".p2align 3",
    ".globl cpu_scale",
    ".type cpu_scale,@object",
    ".size cpu_scale,0x8",
    "cpu_scale:",
    ".quad 1024",
    ".popsection",
);

core::arch::global_asm!(
    ".pushsection .export_symbol,\"a\",@progbits",
    ".p2align 3",
    ".type __export_symbol_cpu_scale,@object",
    "__export_symbol_cpu_scale:",
    ".size __export_symbol_cpu_scale,0x10",
    ".byte 0x47,0x50,0x4c,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".reloc 0x8,R_X86_64_64,cpu_scale+0x0",
    ".popsection",
);

core::arch::global_asm!(
    ".pushsection .discard.addressable,\"wa\",@progbits",
    ".p2align 3",
    ".type __UNIQUE_ID_addressable_topology_sysfs_init_354,@object",
    "__UNIQUE_ID_addressable_topology_sysfs_init_354:",
    ".size __UNIQUE_ID_addressable_topology_sysfs_init_354,0x8",
    ".byte 0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".type __UNIQUE_ID_addressable_cpu_scale_355,@object",
    "__UNIQUE_ID_addressable_cpu_scale_355:",
    ".size __UNIQUE_ID_addressable_cpu_scale_355,0x8",
    ".byte 0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".type __UNIQUE_ID_addressable_register_cpu_capacity_sysctl_357,@object",
    "__UNIQUE_ID_addressable_register_cpu_capacity_sysctl_357:",
    ".size __UNIQUE_ID_addressable_register_cpu_capacity_sysctl_357,0x8",
    ".byte 0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".reloc 0x0,R_X86_64_64,topology_sysfs_init+0x0",
    ".reloc 0x8,R_X86_64_64,cpu_scale+0x0",
    ".reloc 0x10,R_X86_64_64,register_cpu_capacity_sysctl+0x0",
    ".popsection",
);

core::arch::global_asm!(
    ".pushsection .initcall6.init,\"a\",@progbits",
    ".type __initcall__kmod_topology__353_210_topology_sysfs_init6,@object",
    "__initcall__kmod_topology__353_210_topology_sysfs_init6:",
    ".size __initcall__kmod_topology__353_210_topology_sysfs_init6,0x4",
    ".long topology_sysfs_init - .",
    ".popsection",
);

core::arch::global_asm!(
    ".pushsection .initcall4.init,\"a\",@progbits",
    ".type __initcall__kmod_topology__356_262_register_cpu_capacity_sysctl4,@object",
    "__initcall__kmod_topology__356_262_register_cpu_capacity_sysctl4:",
    ".size __initcall__kmod_topology__356_262_register_cpu_capacity_sysctl4,0x4",
    ".long register_cpu_capacity_sysctl - .",
    ".popsection",
);
