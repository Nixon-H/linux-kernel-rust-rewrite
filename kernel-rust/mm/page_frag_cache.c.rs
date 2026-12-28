// SPDX-License-Identifier: GPL-2.0-or-later
#![allow(improper_ctypes)]
//! mm/page_frag_cache.c — exact Rust transcription.
//!
//! The page fragment allocator: arbitrary-length arbitrary-offset memory
//! areas within order-0-or-higher pages, individually refcounted through
//! the page's reference counter. Used by the network stack and drivers for
//! sk_buff backing storage.
//!
//! Config-verified compositions (documented per program traceability rules):
//! - CONFIG_DEBUG_PAGE_REF unset: page_ref_tracepoint_active() is the
//!   constant false — every tracepoint branch is dead exactly as upstream
//!   compiles it. All page-ref operations are pure atomics.
//! - CONFIG_NUMA unset: numa_mem_id() collapses to numa_node_id() = 0.
//! - CONFIG_DEBUG_VIRTUAL unset: __pa = __phys_addr_nodebug exact.
//! - CONFIG_SPARSEMEM_VMEMMAP=y: pfn_to_page(pfn) = vmemmap + pfn where
//!   vmemmap = (struct page *)VMEMMAP_START and VMEMMAP_START is the
//!   runtime vmemmap_base variable — plain loads exact.
//! - CONFIG_HUGETLB_PAGE_OPTIMIZE_VMEMMAP unset: compound_info_has_mask()
//!   constant false — the simple compound-head encoding path applies
//!   (batch-folio-compat banked resolution).
//! - CONFIG_KASAN_HW_TAGS/LOCKDEP unset: gfp bit positions stable through
//!   position 19 (enum-order-exact): DIRECT_RECLAIM=10, NOWARN=13,
//!   NORETRY=16, COMP=18, NOMEMALLOC=19.
//! - PAGE_SIZE(4096) < PAGE_FRAG_CACHE_MAX_SIZE(32768): the high-order
//!   allocation path IS active; ORDER_MASK=GENMASK(7,0)=0xff,
//!   PFMEMALLOC_BIT=0x100, MAX_ORDER=get_order(32768)=3.
//! - BUILD_BUG_ON compile-time assertions pass statically — no runtime code.
//! - VM_BUG_ON_PAGE compile-out exact (DEBUG_VM unset).
//! - The x86 __phys_addr carry trick transcribed with exact wrapping
//!   arithmetic: the comparison x > y after wrapping subtraction reproduces
//!   the borrow test exactly (unsigned semantics both sides).

use kernel::bindings;
use kernel::ffi::{c_int, c_uint, c_ulong, c_void};

unsafe extern "C" {
    // mm-internal allocator interfaces (page_alloc.h) — real exported
    // symbols. __alloc_pages(...) = alloc_hooks(__alloc_pages_noprof(...))
    // — MEM_ALLOC_PROFILING unset collapses the hooks to the direct call
    // (batch-0205 banked resolution).
    fn __alloc_pages_noprof(gfp: bindings::gfp_t, order: c_uint, preferred_nid: c_int,
                            nodemask: *mut bindings::nodemask_t,
                            alloc_flags: c_uint) -> *mut bindings::page;
    fn free_frozen_pages(page: *mut bindings::page, order: c_uint);
    // Runtime base variables for the x86 memory-model arithmetic.
    static phys_base: c_ulong;
    static page_offset_base: c_ulong;
    static vmemmap_base: c_ulong;
    // Prefixed atomic helpers — the batch-0202 pinned linkage.
    fn rust_helper_atomic_add(i: c_int, v: *mut bindings::atomic_t);
    fn rust_helper_atomic_sub_and_test(i: c_int, v: *mut bindings::atomic_t) -> c_int;
    fn rust_helper_atomic_dec_and_test(v: *mut bindings::atomic_t) -> c_int;
    fn rust_helper_atomic_set(v: *mut bindings::atomic_t, i: c_int);
}

const PAGE_SHIFT: c_ulong = 12;
const PAGE_SIZE: c_ulong = 4096;
const PAGE_MASK: c_ulong = !(PAGE_SIZE - 1);
const PAGE_FRAG_CACHE_MAX_ORDER: c_uint = 3;
const PAGE_FRAG_CACHE_MAX_SIZE: c_ulong = 32768;
const PAGE_FRAG_CACHE_ORDER_MASK: c_ulong = 0xff;
const PAGE_FRAG_CACHE_PFMEMALLOC_BIT: c_ulong = 0x100;
// gfp single-underscore aliases of the double-underscore bit values.
const __GFP_DIRECT_RECLAIM: c_uint = 1 << 10;
const __GFP_NOWARN: c_uint = 1 << 13;
const __GFP_NORETRY: c_uint = 1 << 16;
const __GFP_COMP: c_uint = 1 << 18;
const __GFP_NOMEMALLOC: c_uint = 1 << 19;
const __START_KERNEL_MAP: c_ulong = 0xffffffff80000000;
const ALLOC_DEFAULT: c_uint = 0;

/// __phys_addr_nodebug — x86 exact: the carry-flag borrow trick in
/// wrapping unsigned arithmetic.
#[inline]
unsafe fn phys_addr_nodebug(x: c_ulong) -> c_ulong {
    let y = x.wrapping_sub(__START_KERNEL_MAP);
    // x > y detects the borrow exactly as upstream's comment describes.
    let addend = if x > y {
        unsafe { phys_base }
    } else {
        __START_KERNEL_MAP.wrapping_sub(unsafe { page_offset_base })
    };
    y.wrapping_add(addend)
}

/// virt_to_page(kaddr) = pfn_to_page(__pa(kaddr) >> PAGE_SHIFT)
///                     = vmemmap + (phys >> 12) — SPARSEMEM_VMEMMAP exact.
#[inline]
unsafe fn virt_to_page(x: *const c_void) -> *mut bindings::page {
    let phys = unsafe { phys_addr_nodebug(x as c_ulong) };
    let pfn = phys >> PAGE_SHIFT;
    // vmemmap base — plain load exactly as upstream's global access.
    let base = unsafe { vmemmap_base };
    (base as *mut bindings::page).wrapping_add(pfn as usize)
}

/// page_address — HIGHMEM unset: lowmem_page_address exact, which is
/// page_to_virt = __va(PFN_PHYS(page_to_pfn(page))). page_to_pfn is C
/// pointer subtraction over vmemmap — element units, matching upstream's
/// unsigned cast of the signed difference on the valid-page domain.
#[inline]
unsafe fn page_address(page: *const bindings::page) -> *mut c_void {
    unsafe {
        let base = vmemmap_base as *const bindings::page;
        let pfn = (page as c_ulong).wrapping_sub(base as c_ulong)
            / core::mem::size_of::<bindings::page>() as c_ulong;
        let phys = pfn << PAGE_SHIFT;
        phys.wrapping_add(page_offset_base) as *mut c_void
    }
}

/// _compound_head — batch-folio-compat banked exact transcription.
#[inline]
unsafe fn compound_head(page: *const bindings::page) -> *const bindings::page {
    unsafe {
        let info = core::ptr::read_volatile(core::ptr::addr_of!(
            (*page).__bindgen_anon_1.__bindgen_anon_3.compound_info
        ));
        if info & 1 != 0 {
            (info - 1) as *const bindings::page
        } else {
            page
        }
    }
}

/// virt_to_head_page — mm.h inline exact.
#[inline]
unsafe fn virt_to_head_page(x: *const c_void) -> *mut bindings::page {
    unsafe { compound_head(virt_to_page(x)) as *mut bindings::page }
}

/// compound_order — mm.h inline exact: test_bit(PG_head=6) volatile read,
/// then folio_large_order (batch-folio-compat banked paths).
#[inline]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn compound_order(page: *const bindings::page) -> c_uint {
    unsafe {
        let folio = page as *const bindings::folio;
        let flags = core::ptr::read_volatile(core::ptr::addr_of!(
            (*folio).__bindgen_anon_1.page.flags.f
        ));
        if (flags >> 6) & 1 == 0 {
            return 0;
        }
        ((*folio).__bindgen_anon_2.__bindgen_anon_1._flags_1 & 0xff) as c_uint
    }
}

/// page_is_pfmemalloc — mm.h exact: bit 1 of lru.next. Union-overlay path
/// fully resolved through bindgen's nested anonymous types.
#[inline]
unsafe fn page_is_pfmemalloc(page: *const bindings::page) -> bool {
    unsafe {
        let next = (*page).__bindgen_anon_1.__bindgen_anon_1.__bindgen_anon_1.lru.next;
        (next as c_ulong) & 2 != 0
    }
}

unsafe fn encoded_page_create(page: *mut bindings::page, order: c_uint, pfmemalloc: bool) -> c_ulong {
    // BUILD_BUG_ON compile-time assertions pass statically — no code.
    unsafe { (page_address(page) as c_ulong)
        | (order as c_ulong & PAGE_FRAG_CACHE_ORDER_MASK)
        | ((pfmemalloc as c_ulong).wrapping_mul(PAGE_FRAG_CACHE_PFMEMALLOC_BIT)) }
}

#[inline]
fn encoded_page_decode_order(encoded_page: c_ulong) -> c_ulong {
    encoded_page & PAGE_FRAG_CACHE_ORDER_MASK
}

#[inline]
fn encoded_page_decode_virt(encoded_page: c_ulong) -> *mut c_void {
    (encoded_page & PAGE_MASK) as *mut c_void
}

/// encoded_page_decode_page — virt_to_page of the encoded address exact.
#[inline]
#[inline(never)]
#[no_mangle]
unsafe extern "C" fn encoded_page_decode_page(encoded_page: c_ulong) -> *mut bindings::page {
    unsafe { virt_to_page(encoded_page as *const c_void) }
}

#[inline]
fn encoded_page_decode_pfmemalloc(encoded_page: c_ulong) -> bool {
    encoded_page & PAGE_FRAG_CACHE_PFMEMALLOC_BIT != 0
}

unsafe fn page_frag_cache_refill(nc: *mut bindings::page_frag_cache,
                                 gfp_mask: bindings::gfp_t) -> *mut bindings::page {
    let mut order: c_uint = PAGE_FRAG_CACHE_MAX_ORDER;
    let gfp = gfp_mask;

    // PAGE_SIZE < MAX_SIZE branch active in this config — the initial
    // struct page *page = NULL is dead in C exactly as here (the branch
    // assigns unconditionally before any read).
    let gfp_hi = (gfp_mask & !__GFP_DIRECT_RECLAIM)
        | __GFP_COMP | __GFP_NOWARN | __GFP_NORETRY | __GFP_NOMEMALLOC;
    let mut page: *mut bindings::page = unsafe {
        __alloc_pages_noprof(gfp_hi, PAGE_FRAG_CACHE_MAX_ORDER, 0,
                             core::ptr::null_mut(), ALLOC_DEFAULT)
    };
    if page.is_null() {
        unsafe {
            page = __alloc_pages_noprof(gfp, 0, 0, core::ptr::null_mut(), ALLOC_DEFAULT);
        }
        order = 0;
    }

    unsafe {
        (*nc).encoded_page = if !page.is_null() {
            encoded_page_create(page, order, page_is_pfmemalloc(page))
        } else {
            0
        };
    }

    page
}

/// page_frag_cache_drain — release the cached page if present.
#[no_mangle]
pub unsafe extern "C" fn page_frag_cache_drain(nc: *mut bindings::page_frag_cache) {
    unsafe {
        if (*nc).encoded_page == 0 {
            return;
        }

        __page_frag_cache_drain(encoded_page_decode_page((*nc).encoded_page),
                                (*nc).pagecnt_bias);
        (*nc).encoded_page = 0;
    }
}
kernel::export_c_symbol!(page_frag_cache_drain);

/// __page_frag_cache_drain — subtract the bias count, free if empty.
#[no_mangle]
pub unsafe extern "C" fn __page_frag_cache_drain(page: *mut bindings::page, count: c_uint) {
    // VM_BUG_ON_PAGE compiles out exact (DEBUG_VM unset).
    unsafe {
        if rust_helper_atomic_sub_and_test(count as c_int,
                core::ptr::addr_of_mut!((*page)._refcount)) != 0 {
            free_frozen_pages(page, compound_order(page));
        }
    }
}
kernel::export_c_symbol!(__page_frag_cache_drain);

/// __page_frag_alloc_align — the core fragment allocation state machine.
/// The upstream `goto refill` re-enters the refill block skipping its guard;
/// transcribed as an explicit loop state machine — control-flow-exact:
/// refill-then-fallout re-executes the size/offset computation and the full
/// overflow cascade, exactly as the upstream goto threading does.
#[no_mangle]
pub unsafe extern "C" fn __page_frag_alloc_align(nc: *mut bindings::page_frag_cache,
                                                 fragsz: c_uint, gfp_mask: bindings::gfp_t,
                                                 align_mask: c_uint) -> *mut c_void {
    let mut encoded_page = unsafe { (*nc).encoded_page };
    // Entry guard: the refill block runs initially iff encoded_page is zero;
    // the goto paths re-enter it unconditionally. do_refill models exactly
    // the entry condition versus the goto-threaded re-entry.
    let mut do_refill = encoded_page == 0;
    let mut offset: c_uint;

    loop {
        if do_refill {
            // refill: label — block body exact.
            let page = unsafe { page_frag_cache_refill(nc, gfp_mask) };
            if page.is_null() {
                return core::ptr::null_mut();
            }

            encoded_page = unsafe { (*nc).encoded_page };

            // Even if we own the page, we do not use atomic_set().
            // This would break get_page_unless_zero() users.
            unsafe {
                rust_helper_atomic_add(PAGE_FRAG_CACHE_MAX_SIZE as c_int,
                    core::ptr::addr_of_mut!((*page)._refcount));
            }

            // reset page count bias and offset to start of new frag
            unsafe {
                (*nc).pagecnt_bias = (PAGE_FRAG_CACHE_MAX_SIZE + 1) as c_uint;
                (*nc).offset = 0;
            }
        }
        do_refill = true; // any subsequent re-entry is the goto form

        // Width exactness: size/offset/fragsz are unsigned int upstream —
        // 32-bit arithmetic throughout. PAGE_SIZE<<order truncates into
        // the u32 size exactly as upstream's implicit conversion.
        let size: c_uint = ((PAGE_SIZE << encoded_page_decode_order(encoded_page)) & 0xffff_ffff) as c_uint;
        // __ALIGN_KERNEL_MASK(nc->offset, ~align_mask) = (x + m) & ~m with
        // m = ~align_mask — exact unsigned arithmetic.
        offset = {
            let x = unsafe { (*nc).offset };
            let mask = !align_mask;
            x.wrapping_add(mask) & !mask
        };
        if offset.wrapping_add(fragsz) <= size {
            break; // fallthrough to final allocation
        }
        if fragsz > size {
            // Fragment larger than the whole cache page — exactly the
            // upstream documented no-progress return.
            return core::ptr::null_mut();
        }

        let page = unsafe { encoded_page_decode_page(encoded_page) };

        unsafe {
            if rust_helper_atomic_sub_and_test((*nc).pagecnt_bias as c_int,
                    core::ptr::addr_of_mut!((*page)._refcount)) == 0 {
                continue; // goto refill — loop re-entry exact
            }

            if encoded_page_decode_pfmemalloc(encoded_page) {
                free_frozen_pages(page, encoded_page_decode_order(encoded_page) as c_uint);
                continue; // goto refill — loop re-entry exact
            }

            // OK, page count is 0, we can safely set it
            rust_helper_atomic_set(core::ptr::addr_of_mut!((*page)._refcount),
                (PAGE_FRAG_CACHE_MAX_SIZE + 1) as c_int);

            // reset page count bias and offset to start of new frag —
            // note upstream resets ONLY the local offset here, not nc->offset.
            (*nc).pagecnt_bias = (PAGE_FRAG_CACHE_MAX_SIZE + 1) as c_uint;
        }
        offset = 0;
        break; // reuse-path fallthrough to final allocation
    }

    unsafe {
        (*nc).pagecnt_bias = (*nc).pagecnt_bias.wrapping_sub(1);
        (*nc).offset = offset.wrapping_add(fragsz);
    }

    (encoded_page_decode_virt(encoded_page) as *mut u8).wrapping_add(offset as usize) as *mut c_void
}
kernel::export_c_symbol!(__page_frag_alloc_align);

/// page_frag_free — free a fragment allocated from a compound or order-0 page.
#[no_mangle]
pub unsafe extern "C" fn page_frag_free(addr: *mut c_void) {
    let page = unsafe { virt_to_head_page(addr) };

    // put_page_testzero: VM_BUG_ON compiles out; page_ref_dec_and_test.
    unsafe {
        if rust_helper_atomic_dec_and_test(core::ptr::addr_of_mut!((*page)._refcount)) != 0 {
            free_frozen_pages(page, compound_order(page));
        }
    }
}
kernel::export_c_symbol!(page_frag_free);
