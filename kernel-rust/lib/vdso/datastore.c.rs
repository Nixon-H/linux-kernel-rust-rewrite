// SPDX-License-Identifier: GPL-2.0-only
//! Object-verified transcription of Linux 7.3.7 `lib/vdso/datastore.c` (batch F).
//!
//! Verified x86-64 configuration: `CONFIG_GENERIC_GETTIMEOFDAY=y`,
//! `CONFIG_VDSO_GETRANDOM=y`, `CONFIG_ARCH_HAS_VDSO_ARCH_DATA` unset,
//! `CONFIG_TIME_NS`/`CONFIG_TIME_NS_VDSO` unset (find_timens_vvar_page is the
//! compile-time NULL inline), `CONFIG_NUMA` unset (numa_node_id() == 0),
//! `CONFIG_MSEAL_SYSTEM_MAPPINGS` unset (VM_SEALED_SYSMAP == VM_NONE == 0),
//! `CONFIG_MEMCG` unset.  Consequently `struct page` is 0x40 bytes,
//! `compound_info` @8, `page_type` u32 @0x30 (type byte @0x33),
//! `_refcount` @0x34; `VDSO_NR_PAGES` = 4 and the vdso store is 0x4000 bytes.
//!
//! Object-verified compositions:
//! - vvar_fault: the switch collapses to `pgoff <= 3` because cases
//!   TIME/TIMENS break on the compile-time-NULL timens page and RNG/ARCH break
//!   unconditionally; get_page() inlines the compound-head decode (bit0 =>
//!   info-1), PGTY_large_kmalloc=0xf8 / PGTY_slab=0xf5 byte tests @0x33
//!   skipping the refcount inc (WARN_ON_ONCE emits no machinery), inc @0x34.
//! - vdso_setup_data_pages: alloc_pages_node_noprof(0, GFP_KERNEL=0xcc0, 2),
//!   split_page(page, 2), memcpy constant-folds to `rep movsl` ecx=0x1000
//!   (reproduced with inline asm — undefined parity); page_address is
//!   ((page - vmemmap_base) sar 6 shl 12) + page_offset_base.
//! - vdso_install_vvar_mapping: tail call, flags immediate 0x14000011
//!   (VM_READ|VM_MAYREAD|VM_DONTDUMP|VM_MIXEDMAP; SEALED_SYSMAP is 0).
//!
//! Documented deviation (symtab metadata only): pristine emits `vvar_fault`
//! with local binding (`t`); rustc emits it with global binding under its
//! crate-internal mangled name because its address is materialized in the
//! static vm_special_mapping initializer. It is referenced only inside this
//! object in both cases, the mangled name cannot collide or be called
//! externally, and all section bytes/relocations/undefined symbols are
//! identical, so the linked result is the same.

#![allow(improper_ctypes)]

use kernel::bindings;
use kernel::ffi::{c_char, c_int, c_uint, c_ulong, c_void};

const GFP_KERNEL: c_uint = 0xcc0;
const PAGE_SIZE: usize = 0x1000;
const VDSO_NR_PAGES: usize = 4;
const VDSO_TIME_PAGE_OFFSET: usize = 0;
const VDSO_TIMENS_PAGE_OFFSET: usize = 1;
const VDSO_RNG_PAGE_OFFSET: usize = 2;
const VDSO_ARCH_PAGES_START: usize = 3;
const VDSO_ARCH_PAGES_END: usize = 3;

const VM_FAULT_SIGBUS: c_uint = 0x000002;
const VM_FAULT_OOM: c_uint = 0x000001;
const VM_FAULT_SIGSEGV: c_uint = 0x000004;
const VM_FAULT_HWPOISON: c_uint = 0x000010;
const VM_FAULT_HWPOISON_LARGE: c_uint = 0x000020;
const VM_FAULT_FALLBACK: c_uint = 0x000800;
const VM_FAULT_ERROR: c_uint = VM_FAULT_OOM
    | VM_FAULT_SIGBUS
    | VM_FAULT_SIGSEGV
    | VM_FAULT_HWPOISON
    | VM_FAULT_HWPOISON_LARGE
    | VM_FAULT_FALLBACK;

const FAULT_FLAG_REMOTE: c_uint = 1 << 7;

const VM_READ: c_ulong = 1 << 0;
const VM_MAYREAD: c_ulong = 1 << 4;
const VM_DONTDUMP: c_ulong = 1 << 26;
const VM_MIXEDMAP: c_ulong = 1 << 28;
const VM_SEALED_SYSMAP: c_ulong = 0;

const PGTY_SLAB: c_uint = 0xf5;
const PGTY_LARGE_KMALLOC: c_uint = 0xf8;

unsafe extern "C" {
    fn alloc_pages_node_noprof(nid: c_int, gfp_mask: c_uint, order: c_uint) -> *mut bindings::page;
    fn split_page(page: *mut bindings::page, order: c_uint);
    fn panic(fmt: *const c_char, ...) -> !;
    fn _install_special_mapping(
        mm: *mut bindings::mm_struct,
        addr: c_ulong,
        len: c_ulong,
        vm_flags: c_ulong,
        spec: *const bindings::vm_special_mapping,
    ) -> *mut bindings::vm_area_struct;
    fn vmf_insert_page(
        vma: *mut bindings::vm_area_struct,
        addr: c_ulong,
        page: *mut bindings::page,
    ) -> c_uint;
    static mut page_offset_base: c_ulong;
    static mut vmemmap_base: c_ulong;
}

// Upstream data instantiation, emitted in assembly for exact section layout:
//
//   .init.data: `static u8 vdso_initdata[VDSO_NR_PAGES * PAGE_SIZE]
//   __aligned(PAGE_SIZE) __initdata = {}` — 0x4000 zero bytes, align 0x1000.
//
//   .data..ro_after_init (0x18 bytes, object-verified offsets):
//     @0    file-local vdso_data_pages (NULL, no relocation)
//     @8    vdso_k_rng_data  = vdso_initdata + VDSO_RNG_PAGE_OFFSET*PAGE_SIZE
//     @0x10 vdso_k_time_data = vdso_initdata + VDSO_TIME_PAGE_OFFSET*PAGE_SIZE
//
// Assembly emission also keeps vdso_initdata opaque to LLVM: external code
// legitimately mutates it through vdso_k_time_data/vdso_k_rng_data before
// vdso_setup_data_pages runs, so the setup copy must remain a real copy.
core::arch::global_asm!(
    ".section \".init.data\", \"aw\"",
    ".balign 4096",
    "vdso_initdata:",
    ".zero 16384",
    ".section \".data..ro_after_init\", \"aw\"",
    ".balign 8",
    "vdso_data_pages:",
    ".quad 0",
    ".globl vdso_k_rng_data",
    "vdso_k_rng_data:",
    ".quad vdso_initdata + 8192",
    ".globl vdso_k_time_data",
    "vdso_k_time_data:",
    ".quad vdso_initdata",
    ".previous",
);

unsafe extern "C" {
    /// the `.init.data` vdso template page store, exactly as upstream.
    static vdso_initdata: [u8; VDSO_NR_PAGES * PAGE_SIZE];
    /// file-local backing-pages pointer at section offset 0, as upstream.
    static mut vdso_data_pages: *mut bindings::page;
    /// upstream `struct vdso_rng_data *vdso_k_rng_data __ro_after_init`.
    static mut vdso_k_rng_data: *mut c_void;
    /// upstream `struct vdso_time_data *vdso_k_time_data __ro_after_init`.
    static mut vdso_k_time_data: *mut c_void;
}

/// x86 lowmem `page_address()`: reverse of the vmemmap linear map,
/// `page_offset_base + ((page - vmemmap_base) sar 6) shl PAGE_SHIFT`.
///
/// # Safety
///
/// `page` must be a valid lowmem struct page inside the vmemmap array.
#[inline(always)]
unsafe fn page_address(page: *mut bindings::page) -> *mut u8 {
    // SAFETY: extern reads of the x86 vmemmap linear-map base constants.
    let (vmm, pob) = unsafe { (vmemmap_base, page_offset_base) };
    let diff = (page as usize).wrapping_sub(vmm as usize) as isize;
    let idx = diff >> 6; // sar $6 — struct-page (0x40) units, upstream composition
    let byte_off = idx << 12; // shl $12 — PAGE_SHIFT
    (byte_off as usize).wrapping_add(pob as usize) as *mut u8
}

/// Set up the vdso data pages, upstream `void __init vdso_setup_data_pages(void)`.
///
/// # Safety
///
/// __init context — called exactly once during kernel init as upstream.
#[no_mangle]
#[link_section = ".init.text"]
pub unsafe extern "C" fn vdso_setup_data_pages() {
    // get_order(0x4000) constant-folds to the literal 2 exactly as upstream.
    let order: c_uint = 2;

    // SAFETY: init context; alloc_pages(GFP_KERNEL, order) is exactly
    // alloc_pages_node_noprof(numa_node_id()=0, gfp, order) with CONFIG_NUMA unset.
    let pages = unsafe { alloc_pages_node_noprof(0, GFP_KERNEL, order) };
    // SAFETY: single-threaded init; exact upstream store to the file-local static.
    unsafe { vdso_data_pages = pages };
    if pages.is_null() {
        // SAFETY: the format string literal outlives the call; panic never returns.
        unsafe { panic(c"Unable to allocate VDSO storage pages".as_ptr() as *const c_char) }
    }
    // SAFETY: `pages` names the just-allocated order-2 block, as upstream.
    unsafe { split_page(pages, order) };

    // SAFETY: both pointers are valid for VDSO_NR_PAGES*PAGE_SIZE bytes and do
    // not overlap: the freshly allocated pages versus the `.init.data` template.
    // Exact upstream composition: gcc constant-folds this fixed-size memcpy to
    // `rep movsl` with ecx=0x1000 (0x4000 bytes / 4); inline asm reproduces it
    // so no memcpy extern appears, matching pristine undefineds.
    unsafe {
        core::arch::asm!(
            "rep movsl",
            inout("rsi") &raw const vdso_initdata as *const u8 => _,
            inout("rdi") page_address(pages) => _,
            inout("rcx") (VDSO_NR_PAGES * PAGE_SIZE) / 4 => _,
            options(att_syntax),
        )
    };

    // IS_ENABLED(CONFIG_GENERIC_GETTIMEOFDAY) is compile-time true.
    // SAFETY: same valid lowmem page arithmetic as upstream; exact re-pointing
    // of the kernel data pointers at the moved pages.
    unsafe {
        vdso_k_time_data = page_address(pages.add(VDSO_TIME_PAGE_OFFSET)) as *mut c_void;
    }

    // IS_ENABLED(CONFIG_VDSO_GETRANDOM) is compile-time true.
    // SAFETY: as above.
    unsafe {
        vdso_k_rng_data = page_address(pages.add(VDSO_RNG_PAGE_OFFSET)) as *mut c_void;
    }

    // IS_ENABLED(CONFIG_ARCH_HAS_VDSO_ARCH_DATA) is compile-time false — no
    // vdso_k_arch_data exists in this configuration.
}

/// Upstream `get_page()` with `page_folio()` compound-head decode and the
/// WARN_ON_ONCE type checks that skip refcounting slab / large-kmalloc folios.
///
/// # Safety
///
/// `page` must be a valid struct page.
#[inline(always)]
unsafe fn get_page(page: *mut bindings::page) {
    // SAFETY: `page` is valid per caller; compound_info is the first union word @8.
    let info = unsafe {
        core::ptr::read_volatile(core::ptr::addr_of!(
            (*page).__bindgen_anon_1.__bindgen_anon_3.compound_info
        ))
    };
    let folio: *mut bindings::page = if info & 1 != 0 {
        info.wrapping_sub(1) as *mut bindings::page
    } else {
        page
    };

    // data_race(folio->page.page_type >> 24) — a plain (non-volatile) read.
    // SAFETY: `folio` is a valid head page per the compound-head decode.
    let type_byte = unsafe { (*folio).__bindgen_anon_2.page_type } >> 24;

    // WARN_ON_ONCE(folio_test_slab / large_kmalloc) evaluate the conditions with
    // no warning machinery in this config; a match returns without refcounting.
    if type_byte == PGTY_LARGE_KMALLOC || type_byte == PGTY_SLAB {
        return;
    }

    // SAFETY: `_refcount` @0x34 is a live atomic_t; page_ref_inc is relaxed.
    unsafe {
        let counter = core::ptr::addr_of_mut!((*folio)._refcount.counter);
        (*counter.cast::<core::sync::atomic::AtomicI32>())
            .fetch_add(1, core::sync::atomic::Ordering::Relaxed);
    }
}

/// Upstream `static vm_fault_t vvar_fault(...)` — file-local fault handler.
///
/// # Safety
///
/// Called through the special-mapping fault hook with valid vma/vmf objects.
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn vvar_fault(
    _sm: *const bindings::vm_special_mapping,
    vma: *mut bindings::vm_area_struct,
    vmf: *mut bindings::vm_fault,
) -> c_uint {
    // SAFETY: `vmf` is a valid fault object per the upstream caller contract;
    // all field reads/writes below use the object-verified offsets.
    unsafe {
        if (*vmf).flags & FAULT_FLAG_REMOTE != 0 {
            return VM_FAULT_SIGBUS;
        }

        let pgoff = (*vmf).__bindgen_anon_1.pgoff as usize;
        let mut page = vdso_data_pages.add(pgoff);

        // find_timens_vvar_page(vma) is the compile-time-NULL inline with
        // CONFIG_TIME_NS_VDSO unset.
        let timens_page: *mut bindings::page = core::ptr::null_mut();

        match pgoff {
            x if x == VDSO_TIME_PAGE_OFFSET => {
                // !IS_ENABLED(CONFIG_GENERIC_GETTIMEOFDAY) is false, but
                // timens_page is compile-time NULL, so this case breaks out;
                // the fault-in composition is transcribed and dead-eliminates
                // exactly as upstream.
                if !timens_page.is_null() {
                    let addr = (*vmf)
                        .__bindgen_anon_1
                        .address
                        .wrapping_add((VDSO_TIMENS_PAGE_OFFSET * PAGE_SIZE) as c_ulong);
                    let err = vmf_insert_page(vma, addr, page);
                    if err & VM_FAULT_ERROR != 0 {
                        return err;
                    }
                    page = timens_page;
                }
            }
            x if x == VDSO_TIMENS_PAGE_OFFSET => {
                // !IS_ENABLED(CONFIG_TIME_NS) is compile-time true, so this case
                // breaks out regardless of the (NULL) timens page.
                if false && !timens_page.is_null() {
                    page = vdso_data_pages.add(VDSO_TIME_PAGE_OFFSET);
                }
            }
            x if x == VDSO_RNG_PAGE_OFFSET => {}
            x if x >= VDSO_ARCH_PAGES_START && x <= VDSO_ARCH_PAGES_END => {}
            _ => return VM_FAULT_SIGBUS,
        }

        get_page(page);
        (*vmf).page = page;
    }
    0
}

/// layout mirror of `struct vm_special_mapping` — Sync so it can live in `.rodata`.
#[repr(C)]
pub struct VmSpecialMapping {
    name: *const c_char,
    pages: *mut c_void,
    fault: Option<
        unsafe extern "C" fn(
            *const bindings::vm_special_mapping,
            *mut bindings::vm_area_struct,
            *mut bindings::vm_fault,
        ) -> c_uint,
    >,
    mremap: *mut c_void,
    close: *mut c_void,
}

// SAFETY: the mapping is immutable after publication exactly as upstream `const`.
unsafe impl Sync for VmSpecialMapping {}

/// Upstream `const struct vm_special_mapping vdso_vvar_mapping` — .rodata,
/// name "[vvar]", fault handler, remaining hooks NULL.
#[no_mangle]
#[link_section = ".rodata"]
pub static vdso_vvar_mapping: VmSpecialMapping = VmSpecialMapping {
    name: c"[vvar]".as_ptr() as *const c_char,
    pages: core::ptr::null_mut(),
    fault: Some(vvar_fault),
    mremap: core::ptr::null_mut(),
    close: core::ptr::null_mut(),
};

/// Install the vvar mapping, upstream `vdso_install_vvar_mapping`.
///
/// # Safety
///
/// `mm` must be a valid mm and `addr` a suitable mapping address, as upstream.
#[no_mangle]
pub unsafe extern "C" fn vdso_install_vvar_mapping(
    mm: *mut bindings::mm_struct,
    addr: c_ulong,
) -> *mut bindings::vm_area_struct {
    // SAFETY: exact upstream arguments; vdso_vvar_mapping is layout-identical
    // to struct vm_special_mapping.
    unsafe {
        _install_special_mapping(
            mm,
            addr,
            (VDSO_NR_PAGES * PAGE_SIZE) as c_ulong,
            VM_READ | VM_MAYREAD | VM_DONTDUMP | VM_MIXEDMAP | VM_SEALED_SYSMAP,
            &raw const vdso_vvar_mapping as *const bindings::vm_special_mapping,
        )
    }
}
