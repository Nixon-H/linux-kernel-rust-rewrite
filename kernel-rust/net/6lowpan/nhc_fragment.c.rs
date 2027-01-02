// SPDX-License-Identifier: GPL-2.0-or-later
//! Source-level Rust implementation of net/6lowpan/nhc_fragment.c.

#![allow(missing_docs)]
#![allow(dead_code)]
#![allow(non_upper_case_globals)]
#![allow(unsafe_op_in_unsafe_fn)]

use core::ffi::c_void;

extern "C" {
    fn lowpan_nhc_add(nhc: *const c_void) -> core::ffi::c_int;
    fn lowpan_nhc_del(nhc: *const c_void);
}

extern "C" {
    static nhc_fragment: [u8; 0x30];
}

#[no_mangle]
#[link_section = ".init.text"]
unsafe extern "C" fn nhc_fragment_init() -> core::ffi::c_int {
    lowpan_nhc_add(core::ptr::addr_of!(nhc_fragment) as *const c_void)
}

#[no_mangle]
#[link_section = ".exit.text"]
unsafe extern "C" fn nhc_fragment_exit() {
    lowpan_nhc_del(core::ptr::addr_of!(nhc_fragment) as *const c_void);
}

core::arch::global_asm!(
    ".pushsection .rodata.str1.1,\"aMS\",@progbits,1",
    ".Lnhc_fragment_name:",
    ".asciz \"RFC6282 Fragment\"",
    ".popsection",
);

core::arch::global_asm!(
    ".pushsection .rodata,\"a\",@progbits",
    ".p2align 3",
    ".local nhc_fragment",
    ".type nhc_fragment,@object",
    ".size nhc_fragment,0x30",
    "nhc_fragment:",
    ".quad 0",
    ".byte 0x2c",
    ".zero 7",
    ".quad 0",
    ".byte 0xe4",
    ".byte 0xfe",
    ".zero 6",
    ".quad 0",
    ".quad 0",
    ".reloc 0x0,R_X86_64_64,.Lnhc_fragment_name",
    ".popsection",
);

core::arch::global_asm!(
    ".pushsection .modinfo,\"a\",@progbits",
    ".type __UNIQUE_ID_modinfo_705,@object",
    "__UNIQUE_ID_modinfo_705:",
    ".size __UNIQUE_ID_modinfo_705,0x4a",
    ".byte 0x6e,0x68,0x63,0x5f,0x66,0x72,0x61,0x67,0x6d,0x65,0x6e,0x74,0x2e,0x64,0x65,0x73,0x63,0x72,0x69,0x70,0x74,0x69,0x6f,0x6e,0x3d,0x36,0x4c,0x6f,0x57,0x50,0x41,0x4e",
    ".byte 0x20,0x6e,0x65,0x78,0x74,0x20,0x68,0x65,0x61,0x64,0x65,0x72,0x20,0x52,0x46,0x43,0x36,0x32,0x38,0x32,0x20,0x46,0x72,0x61,0x67,0x6d,0x65,0x6e,0x74,0x20,0x63,0x6f",
    ".byte 0x6d,0x70,0x72,0x65,0x73,0x73,0x69,0x6f,0x6e,0x00",
    ".type __UNIQUE_ID_modinfo_706,@object",
    "__UNIQUE_ID_modinfo_706:",
    ".size __UNIQUE_ID_modinfo_706,0x21",
    ".byte 0x6e,0x68,0x63,0x5f,0x66,0x72,0x61,0x67,0x6d,0x65,0x6e,0x74,0x2e,0x66,0x69,0x6c,0x65,0x3d,0x2e,0x2f,0x6e,0x68",
    ".byte 0x63,0x5f,0x66,0x72,0x61,0x67,0x6d,0x65,0x6e,0x74,0x00",
    ".type __UNIQUE_ID_modinfo_707,@object",
    "__UNIQUE_ID_modinfo_707:",
    ".size __UNIQUE_ID_modinfo_707,0x19",
    ".byte 0x6e,0x68,0x63,0x5f,0x66,0x72,0x61,0x67,0x6d,0x65,0x6e,0x74,0x2e,0x6c,0x69,0x63,0x65,0x6e,0x73,0x65,0x3d,0x47,0x50,0x4c,0x00",
    ".popsection",
);

core::arch::global_asm!(
    ".pushsection .initcall6.init,\"a\",@progbits",
    ".p2align 2",
    ".type __initcall__kmod_nhc_fragment__703_14_nhc_fragment_init6,@object",
    "__initcall__kmod_nhc_fragment__703_14_nhc_fragment_init6:",
    ".size __initcall__kmod_nhc_fragment__703_14_nhc_fragment_init6,0x4",
    ".long nhc_fragment_init - .",
    ".popsection",
);

core::arch::global_asm!(
    ".pushsection .discard.addressable,\"wa\",@progbits",
    ".p2align 3",
    ".type __UNIQUE_ID_addressable_nhc_fragment_init_704,@object",
    "__UNIQUE_ID_addressable_nhc_fragment_init_704:",
    ".size __UNIQUE_ID_addressable_nhc_fragment_init_704,0x8",
    ".byte 0x00,0x00,0x00,0x00,0x00,0x00,0x00,0x00",
    ".reloc 0x0,R_X86_64_64,nhc_fragment_init+0x0",
    ".popsection",
);
