// SPDX-License-Identifier: GPL-2.0

//! Rust implementation of kernel/iomem.c — memremap/memunmap and the
//! managed devres variants.
//!
//! # Object-verified composition resolutions (batch 0216)
//!
//! - x86 DEFINES `arch_memremap_wb` and `arch_memremap_can_ram_remap`
//!   overrides; both static fallback functions in the C file compile out
//!   entirely and are not transcribed (zero upstream emission).
//! - CONFIG_AMD_MEM_ENCRYPT unset: `arch_memremap_can_ram_remap` is a
//!   static-inline `return true` — constant-folds away with unevaluated
//!   arguments; transcribed as the constant exactly.
//! - CONFIG_HIGHMEM unset: `PageHighMem` is `PAGEFLAG_FALSE` — the
//!   `pfn_to_page` argument is never evaluated upstream; transcribed as
//!   constant-false exactly.
//! - CONFIG_BUG unset: WARN_ONCE/WARN_ON emit zero bytes (verified: the
//!   pristine object's .rodata.str1.1 contains only the devres release
//!   name string). Control flow around them survives and is transcribed;
//!   devres_release's side-effecting call survives inside devm_memunmap's
//!   discarded WARN_ON condition exactly.
//! - region_intersects receives the constant-folded
//!   IORESOURCE_SYSTEM_RAM|IORESOURCE_BUSY... value 0x1000200 and desc 0
//!   exactly as the object emits.
//! - pfn_valid()/is_ioremap_addr() consume the rust_helper shims: both
//!   upstream inlines compile with x86 asm-alternatives patching of the
//!   LA57-dependent constants (NR_MEM_SECTIONS, VMALLOC_SIZE_TB), which
//!   Rust cannot yet emit (.altinstructions/.altinstr_aux sections —
//!   infrastructure batch queued). Documented composition deviation:
//!   extern call vs inline-patched sequence; semantics exact by
//!   verbatim-upstream compilation. Refinement queued with the
//!   infrastructure.
//! - rcu_read_lock_sched inside pfn_valid is shim-internal (upstream
//!   inline handles it); no Rust-side preempt composition needed.
//! - __va(x) = x + page_offset_base — runtime variable read exactly
//!   (5-level paging support makes it non-constant in 7.3.x).

use kernel::bindings;
use kernel::ffi::{c_int, c_long, c_ulong, c_void};

// Opaque driver-model struct pointers across the boundary (devres precedent).

const MEMREMAP_WB: c_ulong = 1 << 0;
const MEMREMAP_WT: c_ulong = 1 << 1;
const MEMREMAP_WC: c_ulong = 1 << 2;

// enum ordering in include/linux/mm.h — INTERSECTS first.
const REGION_INTERSECTS: c_int = 0;
const REGION_MIXED: c_int = 2;

// IORESOURCE_SYSTEM_RAM folds at compile time — object-verified 0x1000200.
const IORESOURCE_SYSTEM_RAM_FOLDED: c_ulong = 0x1000200;
const IORES_DESC_NONE: c_ulong = 0;

const PAGE_SHIFT: u64 = 12;
const ENOMEM: c_long = 12;
const ENXIO: c_long = 6;

#[allow(improper_ctypes)]
unsafe extern "C" {
    fn region_intersects(offset: u64, size: c_ulong, flags: c_ulong, desc: c_ulong) -> c_int;
    fn arch_memremap_wb(phys_addr: u64, size: c_ulong, flags: c_ulong) -> *mut c_void;
    fn ioremap_wt(offset: u64, size: c_ulong) -> *mut c_void;
    fn ioremap_wc(offset: u64, size: c_ulong) -> *mut c_void;
    fn iounmap(addr: *mut c_void);
    fn rust_helper_pfn_valid(pfn: c_ulong) -> c_int;
    fn rust_helper_is_ioremap_addr(x: *const c_void) -> bool;
    fn rust_helper_ERR_PTR(err: c_long) -> *mut c_void;
    fn rust_helper_dev_to_node(dev: *mut bindings::device) -> c_int;
    static page_offset_base: c_ulong;
}

/// `try_ram_remap()` — upstream file-local.
///
/// Direct-map shortcut: when the range is valid RAM, return the existing
/// linear address instead of establishing a new mapping. The upstream
/// `!PageHighMem(pfn_to_page(pfn))` conjunct is constant-true
/// (CONFIG_HIGHMEM unset) with the `pfn_to_page` argument unevaluated,
/// and `arch_memremap_can_ram_remap` constant-true (CONFIG_AMD_MEM_ENCRYPT
/// unset) — both collapse exactly as upstream constant-folds them.
unsafe fn try_ram_remap(offset: u64, _size: c_ulong, _flags: c_ulong) -> *mut c_void {
    // PHYS_PFN(offset) — unsigned shift exactly.
    let pfn = (offset >> PAGE_SHIFT) as c_ulong;

    // SAFETY: the shim compiles upstream pfn_valid verbatim.
    if unsafe { rust_helper_pfn_valid(pfn) } != 0 {
        // __va(offset) = offset + page_offset_base — runtime variable read.
        // SAFETY: single volatile read of the boot-initialized base.
        let base = unsafe { core::ptr::read_volatile(core::ptr::addr_of!(page_offset_base)) };
        return (offset.wrapping_add(base as u64)) as *mut c_void;
    }

    core::ptr::null_mut()
}

/// `memremap()` — remap an iomem_resource as cacheable memory.
///
/// # Safety
///
/// Exact upstream contract: `offset`/`size` describe the target region;
/// the returned pointer is valid until `memunmap`.
#[no_mangle]
pub unsafe extern "C" fn memremap(offset: u64, size: c_ulong, flags: c_ulong) -> *mut c_void {
    // SAFETY: extern consumption of upstream-compiled region_intersects.
    let is_ram = unsafe {
        region_intersects(offset, size, IORESOURCE_SYSTEM_RAM_FOLDED, IORES_DESC_NONE)
    };
    let mut addr: *mut c_void = core::ptr::null_mut();

    if flags == 0 {
        return core::ptr::null_mut();
    }

    if is_ram == REGION_MIXED {
        // WARN_ONCE compiles to zero bytes (CONFIG_BUG unset); the branch
        // and its return survive exactly.
        return core::ptr::null_mut();
    }

    // Try all requested mapping types until one returns non-NULL.
    if flags & MEMREMAP_WB != 0 {
        if is_ram == REGION_INTERSECTS {
            // SAFETY: arguments unchanged from upstream.
            addr = unsafe { try_ram_remap(offset, size, flags) };
        }
        if addr.is_null() {
            // SAFETY: extern consumption of the x86 override.
            addr = unsafe { arch_memremap_wb(offset, size, flags) };
        }
    }

    if addr.is_null() && is_ram == REGION_INTERSECTS && flags != MEMREMAP_WB {
        // WARN_ONCE compiles to zero bytes; the branch survives exactly.
        return core::ptr::null_mut();
    }

    if addr.is_null() && flags & MEMREMAP_WT != 0 {
        // SAFETY: extern consumption; the __iomem cast is type-only.
        addr = unsafe { ioremap_wt(offset, size) };
    }

    if addr.is_null() && flags & MEMREMAP_WC != 0 {
        // SAFETY: extern consumption; the __iomem cast is type-only.
        addr = unsafe { ioremap_wc(offset, size) };
    }

    addr
}
kernel::export_c_symbol!(memremap);

/// `memunmap()` — undo a memremap mapping.
///
/// # Safety
///
/// `addr` must be a live `memremap` result, exact upstream contract.
#[no_mangle]
pub unsafe extern "C" fn memunmap(addr: *mut c_void) {
    // SAFETY: the shim compiles upstream is_ioremap_addr verbatim.
    if unsafe { rust_helper_is_ioremap_addr(addr as *const c_void) } {
        // SAFETY: the address is ioremap-owned per the test.
        unsafe { iounmap(addr) };
    }
}
kernel::export_c_symbol!(memunmap);

/// devres release callback — upstream file-local.
///
/// # Safety
///
/// `res` references the devres allocation holding one stored pointer.
#[no_mangle]
pub unsafe extern "C" fn devm_memremap_release(_dev: *mut bindings::device, res: *mut c_void) {
    // SAFETY: devres contract — `res` points at the stored mapping pointer.
    unsafe {
        memunmap(*(res as *mut *mut c_void));
    }
}

/// devres match callback — upstream file-local.
///
/// # Safety
///
/// `res`/`match_data` follow the upstream devres match contract.
unsafe extern "C" fn devm_memremap_match(
    _dev: *mut bindings::device,
    res: *mut c_void,
    match_data: *mut c_void,
) -> c_int {
    // SAFETY: res holds one stored pointer per the devres contract.
    unsafe { (*(res as *mut *mut c_void) == match_data) as c_int }
}

/// `devm_memremap()` — managed memremap.
///
/// # Safety
///
/// `dev` must be a live device, exact upstream contract.
#[no_mangle]
pub unsafe extern "C" fn devm_memremap(
    dev: *mut bindings::device,
    offset: u64,
    size: c_ulong,
    flags: c_ulong,
) -> *mut c_void {
    // SAFETY: `dev` valid per caller; all externs preserve upstream semantics.
    unsafe {
        let nid = rust_helper_dev_to_node(dev);
        let ptr = bindings::__devres_alloc_node(
            Some(devm_memremap_release),
            core::mem::size_of::<*mut c_void>(),
            bindings::GFP_KERNEL,
            nid,
            c"devm_memremap_release".as_ptr().cast(),
        ) as *mut *mut c_void;
        if ptr.is_null() {
            return rust_helper_ERR_PTR(-ENOMEM);
        }

        let addr = memremap(offset, size, flags);
        if !addr.is_null() {
            *ptr = addr;
            bindings::devres_add(dev, ptr as *mut c_void);
        } else {
            bindings::devres_free(ptr as *mut c_void);
            return rust_helper_ERR_PTR(-ENXIO);
        }

        addr
    }
}
kernel::export_c_symbol!(devm_memremap);

/// `devm_memunmap()` — release a managed memremap mapping.
///
/// # Safety
///
/// `dev`/`addr` exact upstream contract.
#[no_mangle]
pub unsafe extern "C" fn devm_memunmap(dev: *mut bindings::device, addr: *mut c_void) {
    // WARN_ON compiles to zero bytes with CONFIG_BUG unset; the
    // side-effecting devres_release call survives exactly and its result
    // is discarded — the upstream control-flow-equivalent residue.
    unsafe {
        bindings::devres_release(
            dev,
            Some(devm_memremap_release),
            Some(devm_memremap_match),
            addr,
        );
    }
}
kernel::export_c_symbol!(devm_memunmap);
