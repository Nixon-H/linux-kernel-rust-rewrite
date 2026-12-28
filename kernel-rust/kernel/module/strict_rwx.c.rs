// SPDX-License-Identifier: GPL-2.0-or-later
//! Object-verified transcription of Linux 7.3.7 `kernel/module/strict_rwx.c`.
//!
//! Module strict rwx permission transitions. Config-verified compositions:
//! - CONFIG_STRICT_MODULE_RWX=y: IS_ENABLED branches fold to the strict path;
//!   the set_memory_x fallback is dead and emits no reference.
//! - CONFIG_HAVE_STATIC_CALL_INLINE=y: ro_after_init table has 3 entries.
//! - CONFIG_MODULES_TREE_LOOKUP=y: sizeof(struct module_memory) = 0x48;
//!   base @+0, is_rox @+8 (byte), size @+0xc (u32); mod->mem[] @0x140,
//!   mod->name @0x18.
//! - enum mod_mem_type: TEXT=0 DATA=1 RODATA=2 RO_AFTER_INIT=3 INIT_TEXT=4
//!   INIT_DATA=5 INIT_RODATA=6, NUM=7; text class = {0,4}.
//! - set_vm_flush_reset_perms inlined: find_vm_area + flags|0x100 @vm+0x18.
//! - ro_after_init inner search unrolls to a strcmp short-circuit chain;
//!   no pointer array materializes (no .rodata in pristine).
//! - Elf_Ehdr.e_shnum @0x3c; Elf_Shdr sh_name @0, sh_flags @8, size 0x40;
//!   SHF_WRITE|SHF_EXECINSTR=5, SHF_RO_AFTER_INIT=0x200000.

#![allow(dead_code)]
#![allow(non_snake_case)]
#![allow(improper_ctypes)]

use core::ffi::c_void;

unsafe extern "C" {
    fn find_vm_area(addr: *const c_void) -> *mut c_void;
    fn execmem_restore_rox(ptr: *mut c_void, size: u64) -> i32;
    fn set_memory_rox(addr: u64, numpages: i32) -> i32;
    fn set_memory_ro(addr: u64, numpages: i32) -> i32;
    fn set_memory_nx(addr: u64, numpages: i32) -> i32;
    fn strcmp(s1: *const u8, s2: *const u8) -> i32;
    fn _printk(fmt: *const u8, ...) -> i32;
    static rodata_enabled: u8;
}

const MOD_TEXT: i32 = 0;
const MOD_RODATA: i32 = 2;
const MOD_RO_AFTER_INIT: i32 = 3;
const MOD_INIT_TEXT: i32 = 4;
const MOD_INIT_RODATA: i32 = 6;
const MOD_MEM_NUM_TYPES: i32 = 7;

const MOD_MEM_OFF: usize = 0x140;
const MOD_MEMORY_SIZE: i64 = 0x48;
const MEM_IS_ROX_OFF: usize = 8;
const MEM_SIZE_OFF: usize = 0xc;
const VM_FLAGS_OFF: usize = 0x18;
const VM_FLUSH_RESET_PERMS: u64 = 0x100;
const PAGE_SHIFT: u32 = 12;
const MOD_NAME_OFF: usize = 0x18;
const SHF_WX: u64 = 5;
const SHF_RO_AFTER_INIT: u64 = 0x200000;
const ENOEXEC: i32 = 8;

type SetMemoryFn = unsafe extern "C" fn(u64, i32) -> i32;

/// module_set_memory — apply a permission change to one module memory type.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn module_set_memory(module: *const u8, type_: i32, set_memory: SetMemoryFn) -> i32 {
    unsafe {
        let mem = module
            .add(MOD_MEM_OFF)
            .offset((type_ as i64).wrapping_mul(MOD_MEMORY_SIZE) as isize);
        let base = core::ptr::read(mem as *const u64);
        if base == 0 {
            return 0;
        }
        // set_vm_flush_reset_perms(base) inlined.
        let vm = find_vm_area(base as *const c_void);
        if !vm.is_null() {
            let flags = core::ptr::read((vm as *mut u8).add(VM_FLAGS_OFF) as *const u64);
            core::ptr::write((vm as *mut u8).add(VM_FLAGS_OFF) as *mut u64, flags | VM_FLUSH_RESET_PERMS);
        }
        let size = core::ptr::read(mem.add(MEM_SIZE_OFF) as *const u32);
        set_memory(base, (size >> PAGE_SHIFT) as i32)
    }
}

/// module_enable_text_rox — enable ROX on the module text classes.
///
/// # Safety
///
/// Upstream module-loader internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn module_enable_text_rox(module: *const u8) -> i32 {
    unsafe {
        let mut type_: i32 = 0;
        while type_ < MOD_MEM_NUM_TYPES {
            // for_class_mod_mem_type(type, text): types {MOD_TEXT, MOD_INIT_TEXT}
            if type_ == MOD_TEXT || type_ == MOD_INIT_TEXT {
                let mem = module
                    .add(MOD_MEM_OFF)
                    .offset((type_ as i64).wrapping_mul(MOD_MEMORY_SIZE) as isize);
                let ret: i32;
                if core::ptr::read(mem.add(MEM_IS_ROX_OFF) as *const u8) != 0 {
                    let base = core::ptr::read(mem as *const u64);
                    let size = core::ptr::read(mem.add(MEM_SIZE_OFF) as *const u32);
                    ret = execmem_restore_rox(base as *mut c_void, size as u64);
                } else {
                    ret = module_set_memory(module, type_, set_memory_rox);
                }
                if ret != 0 {
                    return ret;
                }
            }
            type_ = type_.wrapping_add(1);
        }
        0
    }
}

/// module_enable_rodata_ro — set rodata and init rodata read-only.
///
/// # Safety
///
/// Upstream module-loader internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn module_enable_rodata_ro(module: *const u8) -> i32 {
    unsafe {
        // IS_ENABLED(CONFIG_STRICT_MODULE_RWX) is compile-time true.
        if core::ptr::read(&raw const rodata_enabled) == 0 {
            return 0;
        }
        let ret = module_set_memory(module, MOD_RODATA, set_memory_ro);
        if ret != 0 {
            return ret;
        }
        module_set_memory(module, MOD_INIT_RODATA, set_memory_ro)
    }
}

/// module_enable_rodata_ro_after_init — set ro_after_init read-only.
///
/// # Safety
///
/// Upstream module-loader internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn module_enable_rodata_ro_after_init(module: *const u8) -> i32 {
    unsafe {
        if core::ptr::read(&raw const rodata_enabled) == 0 {
            return 0;
        }
        module_set_memory(module, MOD_RO_AFTER_INIT, set_memory_ro)
    }
}

/// module_enable_data_nx — set NX on the module data classes.
///
/// # Safety
///
/// Upstream module-loader internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn module_enable_data_nx(module: *const u8) -> i32 {
    unsafe {
        let mut type_: i32 = 0;
        while type_ < MOD_MEM_NUM_TYPES {
            // data class: everything except {MOD_TEXT, MOD_INIT_TEXT}
            if type_ != MOD_TEXT && type_ != MOD_INIT_TEXT {
                let ret = module_set_memory(module, type_, set_memory_nx);
                if ret != 0 {
                    return ret;
                }
            }
            type_ = type_.wrapping_add(1);
        }
        0
    }
}

/// module_enforce_rwx_sections — reject modules with W+X sections.
///
/// # Safety
///
/// Upstream module-loader internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn module_enforce_rwx_sections(
    hdr: *const u8,
    sechdrs: *const u8,
    secstrings: *const u8,
    module: *const u8,
) -> i32 {
    unsafe {
        let e_shnum = core::ptr::read(hdr.add(0x3c) as *const u16) as i32;
        let mut i: i32 = 0;
        while i < e_shnum {
            let shdr = sechdrs.offset((i as i64).wrapping_mul(0x40) as isize);
            let sh_flags = core::ptr::read(shdr.add(8) as *const u64);
            if sh_flags & SHF_WX == SHF_WX {
                let sh_name = core::ptr::read(shdr as *const u32);
                _printk(
                    c"\x013%s: section %s (index %d) has invalid WRITE|EXEC flags\n".as_ptr() as *const u8,
                    module.add(MOD_NAME_OFF),
                    secstrings.add(sh_name as usize),
                    i,
                );
                return -ENOEXEC;
            }
            i = i.wrapping_add(1);
        }
        0
    }
}

/// module_mark_ro_after_init — mark ro_after_init sections in module shdrs.
///
/// # Safety
///
/// Upstream module-loader internal interface contract.
#[no_mangle]
pub unsafe extern "C" fn module_mark_ro_after_init(
    hdr: *const u8,
    sechdrs: *mut u8,
    secstrings: *const u8,
) {
    unsafe {
        let e_shnum = core::ptr::read(hdr.add(0x3c) as *const u16) as i32;
        let mut i: i32 = 1;
        while i < e_shnum {
            let shdr = sechdrs.offset((i as i64).wrapping_mul(0x40) as isize);
            let sh_name = core::ptr::read(shdr as *const u32);
            let secname = secstrings.add(sh_name as usize);
            // linear search over ro_after_init[] — short-circuit strcmp chain
            if strcmp(secname, c".data..ro_after_init".as_ptr() as *const u8) == 0
                || strcmp(secname, c"__jump_table".as_ptr() as *const u8) == 0
                || strcmp(secname, c".static_call_sites".as_ptr() as *const u8) == 0
            {
                let flags = core::ptr::read(shdr.add(8) as *const u64);
                core::ptr::write(shdr.add(8) as *mut u64, flags | SHF_RO_AFTER_INIT);
            }
            i = i.wrapping_add(1);
        }
    }
}
