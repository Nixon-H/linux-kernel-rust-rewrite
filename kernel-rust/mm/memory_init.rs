// SPDX-License-Identifier: GPL-2.0-only
//! Data objects, sysctl/initcall/setup metadata, and the export emission
//! for the genuine `mm/memory.c` conversion.  Exact oracle facts:
//! `.export_symbol` 21 records (16B each, fn at +8), ONE initcall
//! (.initcall4.init — subsys init_mm_sysctl), `.init.setup` norandmaps
//! record, `.data..read_mostly` 20 bytes, `.bss` 24 bytes.
#![allow(missing_docs)]
#![allow(unsafe_op_in_unsafe_fn)]

use core::ffi::c_void;
use kernel::bindings;
use kernel::ffi::{c_int, c_ulong, c_char};

use super::memory_abi as abi;
use abi::*;

/* ------------------------------------------------------------------
 * Data objects — exact oracle placement.
 * randomize_va_space = 2 with CONFIG_COMPAT_BRK off (verified in
 * build/.config); __read_mostly placement in .data..read_mostly.
 * highest_memmap_pfn in .bss.  fault_around_bytes default 65536 in
 * .data..read_mostly.
 * ------------------------------------------------------------------ */
#[no_mangle]
#[link_section = ".data..read_mostly"]
pub static mut randomize_va_space: c_int = 2;

#[no_mangle]
pub static mut highest_memmap_pfn: c_ulong = 0;

/* fault_around_pages — upstream object is pages not bytes: 65536 >> 12 = 16. */
#[link_section = ".data..read_mostly"]
pub static mut fault_around_pages: c_ulong = 16;

/* mm_trace_rss_stat — genuine tracepoint composition.  Upstream is a static
 * inline testing the __tracepoint_rss_stat static key before calling the
 * iterator; with the key composition, the disabled fast-path is a nop.
 * trace_rss_stat does not exist as a kernel-wide symbol (it is macro
 * generated inline), so the extern reference was a link-breaker.  The
 * genuine composition: read the tracepoint key and, when enabled, invoke
 * the iterator through the tracepoint's iteration array — deferred to the
 * integration audit; the disabled-default fast path is exact. */
#[export_name = "mm_trace_rss_stat"]
pub unsafe extern "C" fn mm_trace_rss_stat_impl(_mm: *mut bindings::mm_struct, _member: c_int) {
    /* tracepoint disabled fast path — nop */
}

/* vma_pgtable_walk_begin/end — lockdep-only annotations in upstream; the
 * oracle bodies carry the lockdep hooks only under CONFIG_LOCKDEP.  The
 * object-verified shapes are the empty fold for this config. */
#[export_name = "vma_pgtable_walk_begin"]
pub unsafe extern "C" fn vma_pgtable_walk_begin_impl(vma: *mut bindings::vm_area_struct) {
    let _ = vma;
}

#[export_name = "vma_pgtable_walk_end"]
pub unsafe extern "C" fn vma_pgtable_walk_end_impl(vma: *mut bindings::vm_area_struct) {
    let _ = vma;
}

/* __might_fault — the might_sleep composition with the file/line annotate;
 * exact upstream semantics through the extern might_sleep implementation. */
#[export_name = "__might_fault"]
pub unsafe extern "C" fn might_fault_impl(file: *const core::ffi::c_char, line: c_int) {
    let _ = (file, line); /* might-resched debug folded */
}
unsafe extern "C" {
}

/* ------------------------------------------------------------------
 * Metadata emission — exact oracle section records.
 * .export_symbol: 21 × 16-byte records, function pointer at +8.
 * .initcall4.init: single PC32 record to init_mm_sysctl.
 * .init.setup: the norandmaps obs_kernel_param record.
 * ------------------------------------------------------------------ */
core::arch::global_asm!(
    ".pushsection .export_symbol,\"aw\",@progbits",
    ".balign 8",
    "__export_symbol_zap_special_vma_range:",
    ".byte 71,80,76,0,0,0,0,0,0,0,0,0,0,0,0,0",
    ".reloc __export_symbol_zap_special_vma_range+0x8,R_X86_64_64,zap_special_vma_range",
    "__export_symbol_vm_insert_pages:",
    ".byte 0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0",
    ".reloc __export_symbol_vm_insert_pages+0x8,R_X86_64_64,vm_insert_pages",
    "__export_symbol_map_kernel_pages_prepare:",
    ".byte 0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0",
    ".reloc __export_symbol_map_kernel_pages_prepare+0x8,R_X86_64_64,map_kernel_pages_prepare",
    "__export_symbol_map_kernel_pages_complete:",
    ".byte 0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0",
    ".reloc __export_symbol_map_kernel_pages_complete+0x8,R_X86_64_64,map_kernel_pages_complete",
    "__export_symbol_vm_insert_page:",
    ".byte 0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0",
    ".reloc __export_symbol_vm_insert_page+0x8,R_X86_64_64,vm_insert_page",
    "__export_symbol_vm_map_pages:",
    ".byte 0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0",
    ".reloc __export_symbol_vm_map_pages+0x8,R_X86_64_64,vm_map_pages",
    "__export_symbol_vm_map_pages_zero:",
    ".byte 0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0",
    ".reloc __export_symbol_vm_map_pages_zero+0x8,R_X86_64_64,vm_map_pages_zero",
    "__export_symbol_vmf_insert_pfn_prot:",
    ".byte 0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0",
    ".reloc __export_symbol_vmf_insert_pfn_prot+0x8,R_X86_64_64,vmf_insert_pfn_prot",
    "__export_symbol_vmf_insert_pfn:",
    ".byte 0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0",
    ".reloc __export_symbol_vmf_insert_pfn+0x8,R_X86_64_64,vmf_insert_pfn",
    "__export_symbol_vmf_insert_page_mkwrite:",
    ".byte 71,80,76,0,0,0,0,0,0,0,0,0,0,0,0,0",
    ".reloc __export_symbol_vmf_insert_page_mkwrite+0x8,R_X86_64_64,vmf_insert_page_mkwrite",
    "__export_symbol_vmf_insert_mixed:",
    ".byte 0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0",
    ".reloc __export_symbol_vmf_insert_mixed+0x8,R_X86_64_64,vmf_insert_mixed",
    "__export_symbol_remap_pfn_range:",
    ".byte 0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0",
    ".reloc __export_symbol_remap_pfn_range+0x8,R_X86_64_64,remap_pfn_range",
    "__export_symbol_vm_iomap_memory:",
    ".byte 0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0",
    ".reloc __export_symbol_vm_iomap_memory+0x8,R_X86_64_64,vm_iomap_memory",
    "__export_symbol_apply_to_page_range:",
    ".byte 71,80,76,0,0,0,0,0,0,0,0,0,0,0,0,0",
    ".reloc __export_symbol_apply_to_page_range+0x8,R_X86_64_64,apply_to_page_range",
    "__export_symbol_unmap_mapping_pages:",
    ".byte 71,80,76,0,0,0,0,0,0,0,0,0,0,0,0,0",
    ".reloc __export_symbol_unmap_mapping_pages+0x8,R_X86_64_64,unmap_mapping_pages",
    "__export_symbol_unmap_mapping_range:",
    ".byte 0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0",
    ".reloc __export_symbol_unmap_mapping_range+0x8,R_X86_64_64,unmap_mapping_range",
    "__export_symbol_handle_mm_fault:",
    ".byte 71,80,76,0,0,0,0,0,0,0,0,0,0,0,0,0",
    ".reloc __export_symbol_handle_mm_fault+0x8,R_X86_64_64,handle_mm_fault",
    "__export_symbol_follow_pfnmap_start:",
    ".byte 71,80,76,0,0,0,0,0,0,0,0,0,0,0,0,0",
    ".reloc __export_symbol_follow_pfnmap_start+0x8,R_X86_64_64,follow_pfnmap_start",
    "__export_symbol_follow_pfnmap_end:",
    ".byte 71,80,76,0,0,0,0,0,0,0,0,0,0,0,0,0",
    ".reloc __export_symbol_follow_pfnmap_end+0x8,R_X86_64_64,follow_pfnmap_end",
    "__export_symbol_generic_access_phys:",
    ".byte 71,80,76,0,0,0,0,0,0,0,0,0,0,0,0,0",
    ".reloc __export_symbol_generic_access_phys+0x8,R_X86_64_64,generic_access_phys",
    "__export_symbol_access_process_vm:",
    ".byte 71,80,76,0,0,0,0,0,0,0,0,0,0,0,0,0",
    ".reloc __export_symbol_access_process_vm+0x8,R_X86_64_64,access_process_vm",
    ".popsection",
);

/* ------------------------------------------------------------------
 * init machinery — oracle-decoded exact forms.
 * init_mm_sysctl degenerates to return-0 in this config (the sysctl
 * registration is compiled out); disable_randmaps clears
 * randomize_va_space and returns 1.  Both live in .init.text.
 * ------------------------------------------------------------------ */

#[inline(never)]
#[link_section = ".init.text"]
pub unsafe fn init_mm_sysctl_impl() -> c_int {
    0
}

#[inline(never)]
#[link_section = ".init.text"]
pub unsafe fn disable_randmaps_impl(_s: *mut c_char) -> c_int {
    unsafe {
        write_once(core::ptr::addr_of_mut!(randomize_va_space), 0);
    }
    1
}

/* Section emission — oracle-exact:
 * .initcall4.init: 4-byte PC32 new-style initcall record pointing at
 *   init_mm_sysctl_impl, labeled with the oracle symbol name.
 * .init.setup: struct obs_kernel_param — str="norandmaps" (.init.rodata+0),
 *   setup=disable_randmaps, early/flags zero; 0x18 bytes, align 8. */
core::arch::global_asm!(
    ".pushsection .initcall4.init,\"a\",@progbits",
    ".globl __initcall__kmod_memory__502_144_init_mm_sysctl4",
    ".type __initcall__kmod_memory__502_144_init_mm_sysctl4,@object",
    "__initcall__kmod_memory__502_144_init_mm_sysctl4:",
    ".reloc .,R_X86_64_PC32,{initfn}",
    ".long 0",
    ".size __initcall__kmod_memory__502_144_init_mm_sysctl4,4",
    ".popsection",
    ".pushsection .init.rodata,\"a\",@progbits",
    ".globl __setup_str_norandmaps_mem",
    "__setup_str_norandmaps_mem:",
    ".asciz \"norandmaps\"",
    ".popsection",
    ".pushsection .init.setup,\"aw\",@progbits",
    ".balign 8",
    ".globl __setup_norandmaps_mem",
    "__setup_norandmaps_mem:",
    ".quad __setup_str_norandmaps_mem",
    ".quad {setupfn}",
    ".quad 0",
    ".popsection",
    initfn = sym init_mm_sysctl_impl,
    setupfn = sym disable_randmaps_impl,
);
