// SPDX-License-Identifier: GPL-2.0
#![allow(improper_ctypes)]
//! kernel/dma/remap.c — exact Rust transcription.
//!
//! Copyright (c) 2014 The Linux Foundation (upstream attribution preserved).
//!
//! Config-verified compositions (documented per program traceability rules):
//! - struct vm_struct is opaque in bindgen; the layout is reconstructed
//!   field-exactly from linux/vmalloc.h and compile-time-probed against the
//!   migration configuration: union{next/llnode}@0, addr@8, size@16,
//!   flags@24, pages@32, page_order@40 (CONFIG_HAVE_ARCH_HUGE_VMALLOC=y),
//!   nr_pages@48, phys_addr@56, caller@64, requested_size@72, sizeof 80.
//! - CONFIG_BUG unset (asm-generic/bug.h verified): WARN(cond, fmt)
//!   collapses to pure condition-value evaluation with ZERO emission.
//!   Both WARN instances here have side-effect-free conditions whose values
//!   are discarded — the exact transcription is no code at all, documented
//!   rather than silently dropped.
//! - kvmalloc_objs composition: the rust_helper_kvmalloc whole-composition
//!   shim (established batch bucket_locks/iov_iter) implementing the exact
//!   kvmalloc chain; the size_mul saturation semantics are in Rust here
//!   exactly as in batch 0193.
//! - The `caller`/`size` upstream-unused parameters are preserved for ABI
//!   exactness.

use kernel::ffi::{c_int, c_ulong, c_void};

#[allow(unused_imports)]
use kernel::bindings;

extern "C" {
    fn find_vm_area(addr: *const c_void) -> *mut vm_struct_c;
    fn vmap(pages: *mut *mut bindings::page, count: c_ulong, flags: c_ulong,
            prot: bindings::pgprot_t) -> *mut c_void;
    fn vunmap(addr: *const c_void);
    fn kvfree(addr: *const c_void);
    // exact inline composition: kvmalloc→__kvmalloc_node_noprof, oracle-verified
    // argument order (rdi=size, esi=1, edx=flags, ecx=node) — regset precedent.
    fn __kvmalloc_node_noprof(size: usize, one: c_int, flags: c_int, node: c_int) -> *mut c_void;
}

const VM_DMA_COHERENT: c_ulong = 0x00000010;
const PAGE_SHIFT_C: c_ulong = 12;
const PAGE_MASK_C: c_ulong = (1 << PAGE_SHIFT_C) - 1;

/// struct vm_struct — layout-exact reconstruction (compile-time-probed in
/// the migration configuration). Only flags/pages are accessed; remaining
/// members are preserved for exact container layout fidelity.
#[repr(C)]
struct vm_struct_c {
    next_llnode_union: *mut c_void, // union { next, llnode } — pointer-sized
    addr: *mut c_void,
    size: c_ulong,
    flags: c_ulong,
    pages: *mut *mut bindings::page,
    page_order: u32,
    nr_pages: c_ulong,
    phys_addr: u64,
    caller: *const c_void,
    requested_size: c_ulong,
}

const _: () = assert!(core::mem::size_of::<vm_struct_c>() == 80);
const _: () = assert!(core::mem::align_of::<vm_struct_c>() == 8);
const _: () = assert!(core::mem::offset_of!(vm_struct_c, next_llnode_union) == 0);
const _: () = assert!(core::mem::offset_of!(vm_struct_c, addr) == 8);
const _: () = assert!(core::mem::offset_of!(vm_struct_c, size) == 16);
const _: () = assert!(core::mem::offset_of!(vm_struct_c, flags) == 24);
const _: () = assert!(core::mem::offset_of!(vm_struct_c, pages) == 32);
const _: () = assert!(core::mem::offset_of!(vm_struct_c, page_order) == 40);
const _: () = assert!(core::mem::offset_of!(vm_struct_c, nr_pages) == 48);
const _: () = assert!(core::mem::offset_of!(vm_struct_c, phys_addr) == 56);
const _: () = assert!(core::mem::offset_of!(vm_struct_c, caller) == 64);
const _: () = assert!(core::mem::offset_of!(vm_struct_c, requested_size) == 72);

/// kvmalloc_objs(struct page *, count) — batch-0193 composition: size_mul
/// saturation in size_t, then the exact kvmalloc primitive with GFP_KERNEL
/// (the default_gfp() resolution with no variadic argument).
unsafe fn kvmalloc_page_ptr_array(count: usize) -> *mut *mut bindings::page {
    let bytes = count.saturating_mul(core::mem::size_of::<*mut bindings::page>());
    // oracle-verified flags 0xcc0 (GFP_KERNEL without ZERO — kvmalloc not
    // kzalloc) and NUMA_NO_NODE=-1 — exact composition.
    unsafe { __kvmalloc_node_noprof(bytes, 1, 0xcc0, -1) as *mut *mut bindings::page }
}

/// Find the pages backing a dma-coherent vmalloc area.
#[no_mangle]
pub unsafe extern "C" fn dma_common_find_pages(cpu_addr: *mut c_void) -> *mut *mut bindings::page {
    let area = unsafe { find_vm_area(cpu_addr) };

    if area.is_null() || (unsafe { (*area).flags } & VM_DMA_COHERENT) == 0 {
        return core::ptr::null_mut();
    }
    // WARN(area->flags != VM_DMA_COHERENT, "unexpected flags in area: %p\n",
    //      cpu_addr) — CONFIG_BUG-unset collapse: zero emission, condition
    // side-effect-free, value discarded — exact transcription is nothing.
    unsafe { (*area).pages }
}

/// Remaps an array of PAGE_SIZE pages into another vm_area.
/// Cannot be used in non-sleeping contexts
#[no_mangle]
pub unsafe extern "C" fn dma_common_pages_remap(
    pages: *mut *mut bindings::page,
    size: usize,
    prot: bindings::pgprot_t,
    _caller: *const c_void,
) -> *mut c_void {
    // PAGE_ALIGN(size) >> PAGE_SHIFT
    let count = ((size as c_ulong).wrapping_add(PAGE_MASK_C) & !PAGE_MASK_C) >> PAGE_SHIFT_C;
    let vaddr = unsafe { vmap(pages, count, VM_DMA_COHERENT, prot) };
    if !vaddr.is_null() {
        unsafe { (*find_vm_area(vaddr)).pages = pages };
    }
    vaddr
}

/// Remaps an allocated contiguous region into another vm_area.
/// Cannot be used in non-sleeping contexts
#[no_mangle]
pub unsafe extern "C" fn dma_common_contiguous_remap(
    mut page: *mut bindings::page,
    size: usize,
    prot: bindings::pgprot_t,
    _caller: *const c_void,
) -> *mut c_void {
    let count = (((size as c_ulong).wrapping_add(PAGE_MASK_C) & !PAGE_MASK_C) >> PAGE_SHIFT_C) as c_int;
    let pages: *mut *mut bindings::page;
    let vaddr: *mut c_void;

    pages = unsafe { kvmalloc_page_ptr_array(count as usize) };
    if pages.is_null() {
        return core::ptr::null_mut();
    }
    let mut i: c_int = 0;
    while i < count {
        // pages[i] = page++  — postfix-increment exactness: store the
        // current page pointer, then advance.
        unsafe {
            *pages.add(i as usize) = page;
            page = page.add(1);
        }
        i += 1;
    }
    vaddr = unsafe { vmap(pages, count as c_ulong, VM_DMA_COHERENT, prot) };
    unsafe { kvfree(pages as *const c_void) };

    vaddr
}

/// Unmaps a range previously mapped by dma_common_*_remap
#[no_mangle]
pub unsafe extern "C" fn dma_common_free_remap(cpu_addr: *mut c_void, _size: usize) {
    let area = unsafe { find_vm_area(cpu_addr) };

    if area.is_null() || (unsafe { (*area).flags } & VM_DMA_COHERENT) == 0 {
        // WARN(1, "trying to free invalid coherent area: %p\n", cpu_addr)
        // — CONFIG_BUG-unset collapse: zero emission even for the constant
        // condition — exact transcription is nothing.
        return;
    }

    unsafe { vunmap(cpu_addr) };
}
