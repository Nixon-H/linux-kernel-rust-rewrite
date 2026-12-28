// SPDX-License-Identifier: GPL-2.0-or-later
//! kernel/module/kallsyms.c — exact Rust transcription.
//!
//! Object-verified configuration resolutions for Linux 7.3.7:
//! - CONFIG_KALLSYMS=y, CONFIG_KALLSYMS_ALL unset, CONFIG_LIVEPATCH unset,
//!   CONFIG_STACKTRACE_BUILD_ID unset, CONFIG_HAVE_ARCH_PREL32_RELOCATIONS=y.
//!   ARCH_SHF_SMALL is zero on x86.
//! - RCU read locking is the banked preempt-count composition: increment on
//!   entry, decrement + zero-test + preempt_schedule_thunk on exit. x86 RCU
//!   dereference/release forms are volatile/ordered ordinary aligned stores.
//! - struct module offsets: state 0x00, list 0x08, name 0x18, syms 0xd8,
//!   num_syms 0xf0, mem[0] 0x140, kallsyms pointer 0x340, and the inline
//!   core_kallsyms at 0x348. module_memory stride is 0x48; MOD_DATA is type 1
//!   and MOD_INIT_DATA type 5.
//! - struct mod_kallsyms offsets: symtab 0, num_symtab 8, strtab 0x10,
//!   typetab 0x18, size 0x20. Elf64_Sym size 0x18; Elf64_Shdr size 0x40.
//! - load_info offsets: hdr 0x10, sechdrs 0x20, secstrings 0x28, strtab 0x30,
//!   symoffs 0x38, stroffs 0x40, init_typeoffs 0x48, core_typeoffs 0x50,
//!   mod_kallsyms_init_off 0x60, index.sym 0x68, index.str 0x6c,
//!   index.pcpu 0x7c.
//! - kernel_symbol is the 12-byte PREL32 form; its value is the object address
//!   plus a sign-extended i32 at offset zero.

#![allow(missing_docs)]
#![allow(dead_code)]

use core::ffi::{c_int, c_uint, c_void};
use core::sync::atomic::{compiler_fence, Ordering};

unsafe extern "C" {
    fn module_get_offset_and_type(
        module: *mut c_void,
        type_: c_uint,
        sechdr: *mut c_void,
        section: c_uint,
    ) -> isize;
    fn strlen(s: *const core::ffi::c_char) -> usize;
    fn strcmp(a: *const u8, b: *const u8) -> c_int;
    fn strncmp(a: *const u8, b: *const u8, n: usize) -> c_int;
    fn strnchr(s: *const u8, n: usize, c: c_int) -> *mut u8;
    fn sized_strscpy(dst: *mut u8, src: *const u8, count: usize) -> isize;
    fn bsearch(
        key: *const c_void,
        base: *const c_void,
        num: usize,
        size: usize,
        compar: unsafe extern "C" fn(*const c_void, *const c_void) -> c_int,
    ) -> *mut c_void;
    fn cmp_name(a: *const c_void, b: *const c_void) -> c_int;
    fn __module_address(addr: usize) -> *mut c_void;
    fn find_module_all(name: *const u8, len: usize, even_unformed: bool) -> *mut c_void;
    fn mutex_lock(lock: *mut c_void);
    fn mutex_unlock(lock: *mut c_void);

    static modules: u8;
    static module_mutex: u8;
    static __start___ksymtab: u8;
    static __stop___ksymtab: u8;
    static kallsyms_debug_string: u8;
}

const ERANGE: c_int = 34;
const KSYM_NAME_LEN: usize = 0x200;
const MODULE_NAME_LEN: usize = 0x38;
const SHN_UNDEF: u16 = 0;
const SHN_LORESERVE: u16 = 0xff00;
const SHN_ABS: u16 = 0xfff1;
const STB_WEAK: u8 = 2;
const STT_OBJECT: u8 = 1;
const SHF_WRITE: u64 = 1;
const SHF_ALLOC: u64 = 2;
const SHF_EXECINSTR: u64 = 4;
const ARCH_SHF_SMALL: u64 = 0;
const SHT_NOBITS: u32 = 8;
const SH_ENTSIZE_TYPE_SHIFT: u32 = 60;
const MOD_TEXT: u32 = 0;
const MOD_INIT_TEXT: u32 = 4;
const MOD_MEM_NUM_TYPES: u32 = 7;
const MODULE_STATE_UNFORMED: u32 = 3;

const MODULE_LIST_OFFSET: usize = 8;
const MODULE_NAME_OFFSET: usize = 0x18;
const MODULE_SYMS_OFFSET: usize = 0xd8;
const MODULE_NUM_SYMS_OFFSET: usize = 0xf0;
const MODULE_MEM0_OFFSET: usize = 0x140;
const MODULE_MEMORY_SIZE: usize = 0x48;
const MODULE_KALLSYMS_OFFSET: usize = 0x340;
const MODULE_CORE_SYMTAB_OFFSET: usize = 0x348;
const MODULE_CORE_NUM_SYMTAB_OFFSET: usize = 0x350;
const MODULE_CORE_STRTAB_OFFSET: usize = 0x358;
const MODULE_CORE_TYPETAB_OFFSET: usize = 0x360;
const MOD_DATA_SIZE_OFFSET: usize = 0x194;
const MOD_DATA_BASE_OFFSET: usize = 0x188;
const MOD_INIT_DATA_SIZE_OFFSET: usize = 0x2b4;
const MOD_INIT_DATA_BASE_OFFSET: usize = 0x2a8;

const MODK_SYMTAB_OFFSET: usize = 0;
const MODK_NUM_SYMTAB_OFFSET: usize = 8;
const MODK_STRTAB_OFFSET: usize = 0x10;
const MODK_TYPETAB_OFFSET: usize = 0x18;
const MODK_SIZE: u32 = 0x20;

const INFO_HDR_OFFSET: usize = 0x10;
const INFO_SECHDRS_OFFSET: usize = 0x20;
const INFO_SECSTRINGS_OFFSET: usize = 0x28;
const INFO_STRTAB_OFFSET: usize = 0x30;
const INFO_SYMOFFS_OFFSET: usize = 0x38;
const INFO_STROFFS_OFFSET: usize = 0x40;
const INFO_INIT_TYPEOFFS_OFFSET: usize = 0x48;
const INFO_CORE_TYPEOFFS_OFFSET: usize = 0x50;
const INFO_MODK_INIT_OFF_OFFSET: usize = 0x60;
const INFO_INDEX_SYM_OFFSET: usize = 0x68;
const INFO_INDEX_STR_OFFSET: usize = 0x6c;
const INFO_INDEX_PCPU_OFFSET: usize = 0x7c;

const EHDR_SHNUM_OFFSET: usize = 0x3c;
const SHDR_NAME_OFFSET: usize = 0;
const SHDR_TYPE_OFFSET: usize = 4;
const SHDR_FLAGS_OFFSET: usize = 8;
const SHDR_ADDR_OFFSET: usize = 0x10;
const SHDR_OFFSET_OFFSET: usize = 0x18;
const SHDR_SIZE_OFFSET: usize = 0x20;
const SHDR_ALIGN_OFFSET: usize = 0x30;
const SHDR_ENTSIZE_OFFSET: usize = 0x38;
const SHDR_SIZE: usize = 0x40;
const SYM_NAME_OFFSET: usize = 0;
const SYM_INFO_OFFSET: usize = 4;
const SYM_SHNDX_OFFSET: usize = 6;
const SYM_VALUE_OFFSET: usize = 8;
const SYM_SIZE: usize = 0x18;

#[inline(always)]
fn ptr_add(ptr: *mut c_void, off: usize) -> *mut c_void {
    (ptr as usize).wrapping_add(off) as *mut c_void
}

#[inline(always)]
fn ptr_sub(ptr: *mut c_void, off: usize) -> *mut c_void {
    (ptr as usize).wrapping_sub(off) as *mut c_void
}

#[inline(always)]
fn const_ptr_add(ptr: *const c_void, off: usize) -> *const c_void {
    (ptr as usize).wrapping_add(off) as *const c_void
}

#[inline(always)]
unsafe fn ld_u8(ptr: *mut c_void, off: usize) -> u8 {
    unsafe { core::ptr::read_volatile(ptr_add(ptr, off) as *const u8) }
}

#[inline(always)]
unsafe fn ld_u16(ptr: *mut c_void, off: usize) -> u16 {
    unsafe { core::ptr::read_volatile(ptr_add(ptr, off) as *const u16) }
}

#[inline(always)]
unsafe fn ld_u32(ptr: *mut c_void, off: usize) -> u32 {
    unsafe { core::ptr::read_volatile(ptr_add(ptr, off) as *const u32) }
}

#[inline(always)]
unsafe fn ld_u64(ptr: *mut c_void, off: usize) -> u64 {
    unsafe { core::ptr::read_volatile(ptr_add(ptr, off) as *const u64) }
}

#[inline(always)]
unsafe fn ld_ptr(ptr: *mut c_void, off: usize) -> *mut c_void {
    unsafe { core::ptr::read_volatile(ptr_add(ptr, off) as *const *mut c_void) }
}

#[inline(always)]
unsafe fn st_u8(ptr: *mut c_void, off: usize, value: u8) {
    unsafe { core::ptr::write_volatile(ptr_add(ptr, off) as *mut u8, value) };
}

#[inline(always)]
unsafe fn st_u32(ptr: *mut c_void, off: usize, value: u32) {
    unsafe { core::ptr::write_volatile(ptr_add(ptr, off) as *mut u32, value) };
}

#[inline(always)]
unsafe fn st_u64(ptr: *mut c_void, off: usize, value: u64) {
    unsafe { core::ptr::write_volatile(ptr_add(ptr, off) as *mut u64, value) };
}

#[inline(always)]
unsafe fn st_ptr(ptr: *mut c_void, off: usize, value: *mut c_void) {
    unsafe { core::ptr::write_volatile(ptr_add(ptr, off) as *mut *mut c_void, value) };
}

#[inline(always)]
fn shdr_at(sechdrs: *mut c_void, index: u32) -> *mut c_void {
    ptr_add(sechdrs, (index as usize).wrapping_mul(SHDR_SIZE))
}

#[inline(always)]
fn sym_at(symtab: *mut c_void, index: u32) -> *mut c_void {
    ptr_add(symtab, (index as usize).wrapping_mul(SYM_SIZE))
}

/// rcu_read_lock() in this configuration.
#[inline(always)]
unsafe fn rcu_read_lock() {
    unsafe {
        core::arch::asm!(
            "incq %gs:__preempt_count(%rip)",
            options(nostack, att_syntax),
        );
    }
}

/// Out-of-line __rcu_read_unlock composition used by the C object.
#[inline(never)]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn __rcu_read_unlock() {
    let zf: u8;
    unsafe {
        core::arch::asm!(
            "decq %gs:__preempt_count(%rip)",
            "setz {zf}",
            zf = out(reg_byte) zf,
            options(nostack, att_syntax),
        );
        if zf != 0 {
            core::arch::asm!("call preempt_schedule_thunk", options(att_syntax));
        }
    }
}

/// This ignores the intensely annoying mapping symbols found in ELF files.
#[inline(always)]
unsafe fn is_mapping_symbol(str_: *const u8) -> bool {
    unsafe {
        let first = core::ptr::read_volatile(str_);
        if first == b'.' && core::ptr::read_volatile(str_.add(1)) == b'L' {
            return true;
        }
        if first == b'L' && core::ptr::read_volatile(str_.add(1)) == b'0' {
            return true;
        }
        first == b'$'
    }
}

#[inline(always)]
unsafe fn shndx(sym: *mut c_void) -> u16 {
    unsafe { ld_u16(sym, SYM_SHNDX_OFFSET) }
}

#[inline(always)]
unsafe fn st_name(sym: *mut c_void) -> u32 {
    unsafe { ld_u32(sym, SYM_NAME_OFFSET) }
}

#[inline(always)]
unsafe fn st_value(sym: *mut c_void) -> usize {
    unsafe { ld_u64(sym, SYM_VALUE_OFFSET) as usize }
}

#[inline(always)]
unsafe fn mod_mem_ptr(module: *mut c_void, type_: u32) -> *mut c_void {
    ptr_add(
        module,
        MODULE_MEM0_OFFSET.wrapping_add((type_ as usize).wrapping_mul(MODULE_MEMORY_SIZE)),
    )
}

#[inline(always)]
unsafe fn within_module_mem_type(addr: usize, module: *mut c_void, type_: u32) -> bool {
    unsafe {
        let mem = mod_mem_ptr(module, type_);
        let base = ld_ptr(mem, 0) as usize;
        let size = ld_u32(mem, 0xc) as usize;
        addr.wrapping_sub(base) < size
    }
}

#[inline(always)]
unsafe fn within_module(addr: usize, module: *mut c_void) -> bool {
    unsafe {
        let mut type_ = 0u32;
        while type_ < MOD_MEM_NUM_TYPES {
            if within_module_mem_type(addr, module, type_) {
                return true;
            }
            type_ = type_.wrapping_add(1);
        }
        false
    }
}

#[inline(always)]
unsafe fn kallsyms_symbol_name(kallsyms: *mut c_void, symnum: u32) -> *const u8 {
    unsafe {
        let symtab = ld_ptr(kallsyms, MODK_SYMTAB_OFFSET);
        let strtab = ld_ptr(kallsyms, MODK_STRTAB_OFFSET);
        let sym = sym_at(symtab, symnum);
        ptr_add(strtab, st_name(sym) as usize) as *const u8
    }
}

/// is_core_symbol with CONFIG_KALLSYMS_ALL compiled out. The section must be
/// allocated and executable, and its entsize-encoded memory type must not be
/// one of the three init types.
unsafe fn is_core_symbol(
    src: *mut c_void,
    sechdrs: *mut c_void,
    shnum: c_uint,
    _pcpundx: c_uint,
) -> bool {
    unsafe {
        let index = shndx(src);
        if index == SHN_UNDEF || (index as u32) >= shnum || st_name(src) == 0 {
            return false;
        }

        let sec = shdr_at(sechdrs, index as u32);
        let flags = ld_u64(sec, SHDR_FLAGS_OFFSET);
        if (flags & SHF_ALLOC) == 0 || (flags & SHF_EXECINSTR) == 0 {
            return false;
        }
        let type_ = (ld_u64(sec, SHDR_ENTSIZE_OFFSET) >> SH_ENTSIZE_TYPE_SHIFT) as u32;
        !(MOD_INIT_TEXT..MOD_MEM_NUM_TYPES).contains(&type_)
    }
}

/// elf_type(), exactly following nm's module symbol classification.
unsafe fn elf_type(sym: *mut c_void, info: *mut c_void) -> u8 {
    unsafe {
        let sechdrs = ld_ptr(info, INFO_SECHDRS_OFFSET);
        let st_info = ld_u8(sym, SYM_INFO_OFFSET);
        if (st_info >> 4) == STB_WEAK {
            if (st_info & 0xf) == STT_OBJECT {
                return b'v';
            }
            return b'w';
        }

        let index = shndx(sym);
        if index == SHN_UNDEF {
            return b'U';
        }
        let pcpundx = ld_u32(info, INFO_INDEX_PCPU_OFFSET) as u16;
        if index == SHN_ABS || index == pcpundx {
            return b'a';
        }
        if index >= SHN_LORESERVE {
            return b'?';
        }

        let sec = shdr_at(sechdrs, index as u32);
        let flags = ld_u64(sec, SHDR_FLAGS_OFFSET);
        let sh_type = ld_u32(sec, SHDR_TYPE_OFFSET);
        if (flags & SHF_EXECINSTR) != 0 {
            return b't';
        }
        if (flags & SHF_ALLOC) != 0 && sh_type != SHT_NOBITS {
            if (flags & SHF_WRITE) == 0 {
                return b'r';
            }
            if (flags & ARCH_SHF_SMALL) != 0 {
                return b'g';
            }
            return b'd';
        }
        if sh_type == SHT_NOBITS {
            if (flags & ARCH_SHF_SMALL) != 0 {
                return b's';
            }
            return b'b';
        }

        let secstrings = ld_ptr(info, INFO_SECSTRINGS_OFFSET);
        let name = ptr_add(secstrings, ld_u32(sec, SHDR_NAME_OFFSET) as usize) as *const u8;
        if strncmp(name, &raw const kallsyms_debug_string, 6) == 0 {
            return b'n';
        }
        b'?'
    }
}

#[inline(always)]
fn align_u32(value: u32, align: u32) -> u32 {
    value.wrapping_add(align).wrapping_sub(1) & align.wrapping_neg()
}

/// Layout the full/init kallsyms and reserve the permanent core kallsyms.
///
/// # Safety
/// Upstream module-layout contract.
#[no_mangle]
pub unsafe extern "C" fn layout_symtab(module: *mut c_void, info: *mut c_void) {
    unsafe {
        let sechdrs = ld_ptr(info, INFO_SECHDRS_OFFSET);
        let sym_index = ld_u32(info, INFO_INDEX_SYM_OFFSET);
        let str_index = ld_u32(info, INFO_INDEX_STR_OFFSET);
        let symsect = shdr_at(sechdrs, sym_index);
        let strsect = shdr_at(sechdrs, str_index);

        let symflags = ld_u64(symsect, SHDR_FLAGS_OFFSET) | SHF_ALLOC;
        st_u64(symsect, SHDR_FLAGS_OFFSET, symflags);
        let entsize = module_get_offset_and_type(module, 5, symsect, sym_index);
        st_u64(symsect, SHDR_ENTSIZE_OFFSET, entsize as u64);

        let hdr = ld_ptr(info, INFO_HDR_OFFSET);
        let src = ptr_add(hdr, ld_u64(symsect, SHDR_OFFSET_OFFSET) as usize);
        let nsrc = (ld_u64(symsect, SHDR_SIZE_OFFSET) / SYM_SIZE as u64) as u32;
        let shnum = ld_u16(hdr, EHDR_SHNUM_OFFSET) as c_uint;
        let pcpundx = ld_u32(info, INFO_INDEX_PCPU_OFFSET);
        let strtab = ld_ptr(info, INFO_STRTAB_OFFSET) as *const u8;

        let mut strtab_size = 0u32;
        let mut ndst = 0u32;
        let mut i = 0u32;
        while i < nsrc {
            let cursym = sym_at(src, i);
            if i == 0 || is_core_symbol(cursym, sechdrs, shnum, pcpundx) {
                let name = strtab.add(st_name(cursym) as usize);
                strtab_size = strtab_size
                    .wrapping_add((strlen(name as *const core::ffi::c_char) as u32).wrapping_add(1));
                ndst = ndst.wrapping_add(1);
            }
            i = i.wrapping_add(1);
        }

        let data_size_ptr = ptr_add(module, MOD_DATA_SIZE_OFFSET);
        let data_size = ld_u32(data_size_ptr, 0);
        let mut align = ld_u64(symsect, SHDR_ALIGN_OFFSET) as u32;
        if align == 0 {
            align = 1;
        }
        let symoffs = align_u32(data_size, align);
        st_u64(info, INFO_SYMOFFS_OFFSET, symoffs as u64);

        let stroffs = symoffs.wrapping_add(ndst.wrapping_mul(SYM_SIZE as u32));
        st_u32(data_size_ptr, 0, stroffs);
        st_u64(info, INFO_STROFFS_OFFSET, stroffs as u64);

        let after_strings = stroffs.wrapping_add(strtab_size);
        st_u32(data_size_ptr, 0, after_strings);
        st_u64(info, INFO_CORE_TYPEOFFS_OFFSET, after_strings as u64);
        st_u32(data_size_ptr, 0, after_strings.wrapping_add(ndst));

        let strflags = ld_u64(strsect, SHDR_FLAGS_OFFSET) | SHF_ALLOC;
        st_u64(strsect, SHDR_FLAGS_OFFSET, strflags);
        let strentsize = module_get_offset_and_type(module, 5, strsect, str_index);
        st_u64(strsect, SHDR_ENTSIZE_OFFSET, strentsize as u64);

        let init_size_ptr = ptr_add(module, MOD_INIT_DATA_SIZE_OFFSET);
        let init_aligned = align_u32(ld_u32(init_size_ptr, 0), 8);
        st_u32(init_size_ptr, 0, init_aligned);
        st_u64(info, INFO_MODK_INIT_OFF_OFFSET, init_aligned as u64);

        let init_typeoffs = init_aligned.wrapping_add(MODK_SIZE);
        st_u32(init_size_ptr, 0, init_typeoffs);
        st_u64(info, INFO_INIT_TYPEOFFS_OFFSET, init_typeoffs as u64);
        st_u32(init_size_ptr, 0, init_typeoffs.wrapping_add(nsrc));
    }
}

/// Copy the permanent core symbols/types/strings and point mod->kallsyms at
/// the temporary full table in the init area.
///
/// # Safety
/// Upstream module construction contract.
#[no_mangle]
pub unsafe extern "C" fn add_kallsyms(module: *mut c_void, info: *mut c_void) {
    unsafe {
        let sechdrs = ld_ptr(info, INFO_SECHDRS_OFFSET);
        let symsec = shdr_at(sechdrs, ld_u32(info, INFO_INDEX_SYM_OFFSET));
        let strsec = shdr_at(sechdrs, ld_u32(info, INFO_INDEX_STR_OFFSET));
        let data_base = ld_ptr(module, MOD_DATA_BASE_OFFSET);
        let init_data_base = ld_ptr(module, MOD_INIT_DATA_BASE_OFFSET);
        let kallsyms = ptr_add(
            init_data_base,
            ld_u64(info, INFO_MODK_INIT_OFF_OFFSET) as usize,
        );

        st_ptr(kallsyms, MODK_SYMTAB_OFFSET, ld_ptr(symsec, SHDR_ADDR_OFFSET));
        let nsrc = (ld_u64(symsec, SHDR_SIZE_OFFSET) / SYM_SIZE as u64) as u32;
        st_u32(kallsyms, MODK_NUM_SYMTAB_OFFSET, nsrc);
        st_ptr(kallsyms, MODK_STRTAB_OFFSET, ld_ptr(strsec, SHDR_ADDR_OFFSET));
        st_ptr(
            kallsyms,
            MODK_TYPETAB_OFFSET,
            ptr_add(init_data_base, ld_u64(info, INFO_INIT_TYPEOFFS_OFFSET) as usize),
        );

        let dst = ptr_add(data_base, ld_u64(info, INFO_SYMOFFS_OFFSET) as usize);
        st_ptr(module, MODULE_CORE_SYMTAB_OFFSET, dst);
        let mut s = ptr_add(data_base, ld_u64(info, INFO_STROFFS_OFFSET) as usize);
        st_ptr(module, MODULE_CORE_STRTAB_OFFSET, s);
        let core_typetab = ptr_add(
            data_base,
            ld_u64(info, INFO_CORE_TYPEOFFS_OFFSET) as usize,
        );
        st_ptr(module, MODULE_CORE_TYPETAB_OFFSET, core_typetab);
        let mut strtab_size = ld_u64(info, INFO_CORE_TYPEOFFS_OFFSET)
            .wrapping_sub(ld_u64(info, INFO_STROFFS_OFFSET)) as usize;

        let src = ld_ptr(kallsyms, MODK_SYMTAB_OFFSET);
        let init_typetab = ld_ptr(kallsyms, MODK_TYPETAB_OFFSET);
        let init_strtab = ld_ptr(kallsyms, MODK_STRTAB_OFFSET);
        let shnum = ld_u16(ld_ptr(info, INFO_HDR_OFFSET), EHDR_SHNUM_OFFSET) as c_uint;
        let pcpundx = ld_u32(info, INFO_INDEX_PCPU_OFFSET);

        let mut ndst = 0u32;
        let mut i = 0u32;
        while i < nsrc {
            let srcsym = sym_at(src, i);
            let typ = elf_type(srcsym, info);
            st_u8(init_typetab, i as usize, typ);

            if i == 0 || is_core_symbol(srcsym, sechdrs, shnum, pcpundx) {
                st_u8(core_typetab, ndst as usize, ld_u8(init_typetab, i as usize));
                let dstsym = sym_at(dst, ndst);
                core::ptr::copy_nonoverlapping(srcsym as *const u8, dstsym as *mut u8, SYM_SIZE);
                let strtab = ld_ptr(module, MODULE_CORE_STRTAB_OFFSET);
                let name_off = (s as usize).wrapping_sub(strtab as usize) as u32;
                st_u32(dstsym, SYM_NAME_OFFSET, name_off);
                ndst = ndst.wrapping_add(1);

                let srcname = ptr_add(init_strtab, st_name(srcsym) as usize) as *const u8;
                let ret = sized_strscpy(s as *mut u8, srcname, strtab_size);
                if ret < 0 {
                    break;
                }
                let wrote = (ret as usize).wrapping_add(1);
                s = ptr_add(s, wrote);
                strtab_size = strtab_size.wrapping_sub(wrote);
            }
            i = i.wrapping_add(1);
        }

        compiler_fence(Ordering::Release);
        core::ptr::write_volatile(
            ptr_add(module, MODULE_KALLSYMS_OFFSET) as *mut *mut c_void,
            kallsyms,
        );
        st_u32(module, MODULE_CORE_NUM_SYMTAB_OFFSET, ndst);
    }
}

/// Empty when CONFIG_STACKTRACE_BUILD_ID is disabled.
///
/// # Safety
/// Upstream module construction contract.
#[no_mangle]
pub unsafe extern "C" fn init_build_id(_module: *mut c_void, _info: *mut c_void) {}

/// Given a module and address, find the closest preceding meaningful symbol.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn find_kallsyms_symbol(
    module: *mut c_void,
    addr: usize,
    size: *mut usize,
    offset: *mut usize,
) -> *const u8 {
    unsafe {
        let kallsyms = core::ptr::read_volatile(
            ptr_add(module, MODULE_KALLSYMS_OFFSET) as *const *mut c_void,
        );
        let mut found_mem: *mut c_void = core::ptr::null_mut();
        let mut type_ = 0u32;
        while type_ < MOD_MEM_NUM_TYPES {
            if (type_ == MOD_TEXT || type_ == MOD_INIT_TEXT)
                && within_module_mem_type(addr, module, type_)
            {
                found_mem = mod_mem_ptr(module, type_);
                break;
            }
            type_ = type_.wrapping_add(1);
        }
        if found_mem.is_null() {
            return core::ptr::null();
        }

        let base = ld_ptr(found_mem, 0) as usize;
        let mem_size = ld_u32(found_mem, 0xc) as usize;
        let mut nextval = base.wrapping_add(mem_size);
        let mut bestval = base.wrapping_sub(1);
        let mut best = 0u32;
        let num = ld_u32(kallsyms, MODK_NUM_SYMTAB_OFFSET);
        let mut i = 1u32;
        while i < num {
            let symtab = ld_ptr(kallsyms, MODK_SYMTAB_OFFSET);
            let sym = sym_at(symtab, i);
            if shndx(sym) != SHN_UNDEF {
                let name = kallsyms_symbol_name(kallsyms, i);
                let first = core::ptr::read_volatile(name);
                if first != 0 && !is_mapping_symbol(name) {
                    let thisval = st_value(sym);
                    if thisval <= addr && thisval > bestval {
                        best = i;
                        bestval = thisval;
                    }
                    if thisval > addr && thisval < nextval {
                        nextval = thisval;
                    }
                }
            }
            i = i.wrapping_add(1);
        }

        if best == 0 {
            return core::ptr::null();
        }
        if !size.is_null() {
            core::ptr::write_volatile(size, nextval.wrapping_sub(bestval));
        }
        if !offset.is_null() {
            core::ptr::write_volatile(offset, addr.wrapping_sub(bestval));
        }
        kallsyms_symbol_name(kallsyms, best)
    }
}

/// Resolve an address to a module symbol name.
///
/// # Safety
/// Upstream kallsyms lookup contract; intentionally lockless except for RCU.
#[no_mangle]
pub unsafe extern "C" fn module_address_lookup(
    addr: usize,
    size: *mut usize,
    offset: *mut usize,
    modname: *mut *mut u8,
    modbuildid: *mut *const u8,
    namebuf: *mut u8,
) -> c_int {
    unsafe {
        rcu_read_lock();
        let module = __module_address(addr);
        let mut ret = 0;
        if !module.is_null() {
            if !modname.is_null() {
                core::ptr::write_volatile(modname, ptr_add(module, MODULE_NAME_OFFSET) as *mut u8);
            }
            if !modbuildid.is_null() {
                core::ptr::write_volatile(modbuildid, core::ptr::null());
            }
            let sym = find_kallsyms_symbol(module, addr, size, offset);
            if !sym.is_null() {
                ret = sized_strscpy(namebuf, sym, KSYM_NAME_LEN) as c_int;
            }
        }
        __rcu_read_unlock();
        ret
    }
}

#[inline(always)]
unsafe fn modules_head() -> *mut c_void {
    &raw const modules as *mut c_void
}

/// First list node in modules; volatile RCU/plain-list read.
#[inline(always)]
unsafe fn list_next(node: *mut c_void) -> *mut c_void {
    unsafe { core::ptr::read_volatile(node as *const *mut c_void) }
}

/// Look up a symbol name for an address in any formed module.
///
/// # Safety
/// Upstream lookup contract; caller-provided output buffer is KSYM_NAME_LEN.
#[no_mangle]
pub unsafe extern "C" fn lookup_module_symbol_name(addr: usize, symname: *mut u8) -> c_int {
    unsafe {
        rcu_read_lock();
        let mut ret = -ERANGE;
        let head = modules_head();
        let mut pos = list_next(head);
        while pos != head {
            let module = ptr_sub(pos, MODULE_LIST_OFFSET);
            if ld_u32(module, 0) != MODULE_STATE_UNFORMED && within_module(addr, module) {
                let sym = find_kallsyms_symbol(module, addr, core::ptr::null_mut(), core::ptr::null_mut());
                if !sym.is_null() {
                    sized_strscpy(symname, sym, KSYM_NAME_LEN);
                    ret = 0;
                }
                break;
            }
            pos = list_next(pos);
        }
        __rcu_read_unlock();
        ret
    }
}

/// Lookup an exported symbol in a range of PREL32 kernel symbols.
unsafe fn lookup_exported_symbol(
    name: *const u8,
    start: *mut c_void,
    stop: *mut c_void,
) -> *mut c_void {
    unsafe {
        let bytes = (stop as usize).wrapping_sub(start as usize);
        bsearch(
            name as *const c_void,
            start as *const c_void,
            bytes / 12,
            12,
            cmp_name,
        )
    }
}

#[inline(always)]
unsafe fn kernel_symbol_value(sym: *mut c_void) -> usize {
    unsafe {
        let off = core::ptr::read_volatile(sym as *const i32) as isize;
        (sym as usize).wrapping_add(off as usize)
    }
}

#[inline(never)]
unsafe fn is_exported(name: *const u8, value: usize, module: *mut c_void) -> bool {
    unsafe {
        let ks = if module.is_null() {
            lookup_exported_symbol(
                name,
                &raw const __start___ksymtab as *mut c_void,
                &raw const __stop___ksymtab as *mut c_void,
            )
        } else {
            let start = ld_ptr(module, MODULE_SYMS_OFFSET);
            let num = ld_u32(module, MODULE_NUM_SYMS_OFFSET) as usize;
            lookup_exported_symbol(name, start, ptr_add(start, num.wrapping_mul(12)))
        };
        !ks.is_null() && kernel_symbol_value(ks) == value
    }
}

/// Return the symnum'th module kallsyms entry across all formed modules.
///
/// # Safety
/// Upstream kallsyms enumerator contract.
#[no_mangle]
pub unsafe extern "C" fn module_get_kallsym(
    symnum: c_uint,
    value: *mut usize,
    type_: *mut u8,
    name: *mut u8,
    module_name: *mut u8,
    exported: *mut c_int,
) -> c_int {
    unsafe {
        rcu_read_lock();
        let mut ret = -ERANGE;
        let mut num = symnum;
        let head = modules_head();
        let mut pos = list_next(head);
        while pos != head {
            let module = ptr_sub(pos, MODULE_LIST_OFFSET);
            if ld_u32(module, 0) != MODULE_STATE_UNFORMED {
                let kallsyms = core::ptr::read_volatile(
                    ptr_add(module, MODULE_KALLSYMS_OFFSET) as *const *mut c_void,
                );
                let count = ld_u32(kallsyms, MODK_NUM_SYMTAB_OFFSET);
                if num < count {
                    let symtab = ld_ptr(kallsyms, MODK_SYMTAB_OFFSET);
                    let sym = sym_at(symtab, num);
                    let symvalue = st_value(sym);
                    core::ptr::write_volatile(value, symvalue);
                    let typetab = ld_ptr(kallsyms, MODK_TYPETAB_OFFSET);
                    core::ptr::write_volatile(type_, ld_u8(typetab, num as usize));
                    let symname = kallsyms_symbol_name(kallsyms, num);
                    sized_strscpy(name, symname, KSYM_NAME_LEN);
                    sized_strscpy(
                        module_name,
                        ptr_add(module, MODULE_NAME_OFFSET) as *const u8,
                        MODULE_NAME_LEN,
                    );
                    let isexp = is_exported(name as *const u8, symvalue, module) as c_int;
                    core::ptr::write_volatile(exported, isexp);
                    ret = 0;
                    break;
                }
                num = num.wrapping_sub(count);
            }
            pos = list_next(pos);
        }
        __rcu_read_unlock();
        ret
    }
}

/// Given a module and symbol name, find its value.
#[inline(never)]
#[no_mangle]
unsafe fn __find_kallsyms_symbol_value(module: *mut c_void, name: *const u8) -> usize {
    unsafe {
        let kallsyms = core::ptr::read_volatile(
            ptr_add(module, MODULE_KALLSYMS_OFFSET) as *const *mut c_void,
        );
        let count = ld_u32(kallsyms, MODK_NUM_SYMTAB_OFFSET);
        let mut i = 0u32;
        while i < count {
            let symtab = ld_ptr(kallsyms, MODK_SYMTAB_OFFSET);
            let sym = sym_at(symtab, i);
            let symname = kallsyms_symbol_name(kallsyms, i);
            if strcmp(name, symname) == 0 && shndx(sym) != SHN_UNDEF {
                return st_value(sym);
            }
            i = i.wrapping_add(1);
        }
        0
    }
}

unsafe fn __module_kallsyms_lookup_name(name: *const u8) -> usize {
    unsafe {
        let colon = strnchr(name, MODULE_NAME_LEN, b':' as c_int);
        if !colon.is_null() {
            let len = (colon as usize).wrapping_sub(name as usize);
            let module = find_module_all(name, len, false);
            if !module.is_null() {
                return __find_kallsyms_symbol_value(module, colon.add(1) as *const u8);
            }
            return 0;
        }

        let head = modules_head();
        let mut pos = list_next(head);
        while pos != head {
            let module = ptr_sub(pos, MODULE_LIST_OFFSET);
            if ld_u32(module, 0) != MODULE_STATE_UNFORMED {
                let ret = __find_kallsyms_symbol_value(module, name);
                if ret != 0 {
                    return ret;
                }
            }
            pos = list_next(pos);
        }
        0
    }
}

/// Look for this name, which may have the form module:name.
///
/// # Safety
/// Upstream lockless kallsyms lookup contract.
#[no_mangle]
pub unsafe extern "C" fn module_kallsyms_lookup_name(name: *const u8) -> usize {
    unsafe {
        rcu_read_lock();
        let ret = __module_kallsyms_lookup_name(name);
        __rcu_read_unlock();
        ret
    }
}

/// Public per-module wrapper around __find_kallsyms_symbol_value().
///
/// # Safety
/// Upstream lookup contract.
#[no_mangle]
pub unsafe extern "C" fn find_kallsyms_symbol_value(module: *mut c_void, name: *const u8) -> usize {
    unsafe {
        rcu_read_lock();
        let ret = __find_kallsyms_symbol_value(module, name);
        __rcu_read_unlock();
        ret
    }
}

type KallsymsEachFn = unsafe extern "C" fn(*mut c_void, *const u8, usize) -> c_int;

/// Iterate all formed modules (or one named module) under module_mutex.
///
/// # Safety
/// Upstream iteration callback contract.
#[no_mangle]
pub unsafe extern "C" fn module_kallsyms_on_each_symbol(
    modname: *const u8,
    fn_: KallsymsEachFn,
    data: *mut c_void,
) -> c_int {
    unsafe {
        let mut ret = 0;
        mutex_lock(&raw const module_mutex as *mut c_void);
        let head = modules_head();
        let mut pos = list_next(head);
        let mut done = false;

        while pos != head && !done {
            let module = ptr_sub(pos, MODULE_LIST_OFFSET);
            let mut advance = true;
            if ld_u32(module, 0) != MODULE_STATE_UNFORMED {
                let name_matches = modname.is_null()
                    || strcmp(modname, ptr_add(module, MODULE_NAME_OFFSET) as *const u8) == 0;
                if name_matches {
                    let kallsyms = core::ptr::read_volatile(
                        ptr_add(module, MODULE_KALLSYMS_OFFSET) as *const *mut c_void,
                    );
                    let count = ld_u32(kallsyms, MODK_NUM_SYMTAB_OFFSET);
                    let mut i = 0u32;
                    while i < count {
                        let symtab = ld_ptr(kallsyms, MODK_SYMTAB_OFFSET);
                        let sym = sym_at(symtab, i);
                        if shndx(sym) != SHN_UNDEF {
                            ret = fn_(
                                data,
                                kallsyms_symbol_name(kallsyms, i),
                                st_value(sym),
                            );
                            if ret != 0 {
                                done = true;
                                advance = false;
                                break;
                            }
                        }
                        i = i.wrapping_add(1);
                    }
                    if !modname.is_null() {
                        done = true;
                        advance = false;
                    }
                }
            }
            if advance && !done {
                pos = list_next(pos);
            } else if done {
                break;
            }
        }

        mutex_unlock(&raw const module_mutex as *mut c_void);
        ret
    }
}

// strstarts() input string for the debug-section test. It is deliberately in
// the mergeable string section and byte-identical to the pristine object.
core::arch::global_asm!(
    ".section .rodata.str1.1,\"aMS\",@progbits,1",
    "kallsyms_debug_string:",
    ".asciz \".debug\"",
    ".previous",
);

// __weak fallback on architectures without function descriptors.
core::arch::global_asm!(
    ".section .text,\"ax\",@progbits",
    ".weak dereference_module_function_descriptor",
    ".type dereference_module_function_descriptor,@function",
    "dereference_module_function_descriptor:",
    "endbr64",
    "mov %rsi, %rax",
    "ret",
    ".size dereference_module_function_descriptor, .-dereference_module_function_descriptor",
    ".previous",
    options(att_syntax),
);
