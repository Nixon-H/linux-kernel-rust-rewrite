// SPDX-License-Identifier: GPL-2.0-or-later
//! crypto/scatterwalk.c — exact Rust transcription (batch 0225).
//!
//! Scatterlist walking primitives: skip/memcpy-from/to/sglist/sglist-copy
//! and the ffwd chain-splitting machinery.
//!
//! Composition resolutions (object-verified against pristine scatterwalk.o):
//! - scatterlist: page_link@0, offset@8, length@0xc, sizeof 0x20.
//!   End bit = page_link bit 1, chain bit = bit 0 — sg_next composition
//!   object-verified: testb end → NULL; sg+1 page_link testb chain →
//!   mask low bits as pointer, else sg+1 direct.
//! - scatter_walk: union{addr,__addr}@0, sg@8, offset@0x10 (algapi.h).
//! - HIGHMEM unset: kmap/kunmap/flush_dcache/copy_page machinery compiles
//!   out entirely — absent from pristine object. Compile-out documented
//!   rather than unverifiable transcription (ksysfs precedent).
//!   scatterwalk_done_src/dst reduce to pure advance (offset += nbytes);
//!   scatterwalk_map = page_address+offset; clamp limit = PAGE_SIZE.
//! - page_address x86 composition object-verified: (sg->page_link &
//!   mask) - vmemmap_base, shlq 6 (byte-diff→phys), + page_offset_base —
//!   simple extern-variable consumption, no alternatives patching.
//! - sg_init_table extern consumption; sg_set_page/sg_chain/sg_mark_end
//!   inline bit compositions per scatterlist.h.
//! - memcpy extern consumption exactly as upstream.

#![allow(dead_code)]
#![allow(non_upper_case_globals)]
#![allow(private_interfaces)]

use kernel::bindings;
use kernel::ffi::{c_int, c_uint, c_void};

// ---------------------------------------------------------------------------
// scatterlist is bindgen-exposed; scatter_walk mirror (not exposed).

/// include/crypto/algapi.h — struct scatter_walk, exact field order.
#[repr(C)]
pub struct scatter_walk {
    addr: *mut c_void, // union{addr,__addr} — first member exact
    sg: *mut bindings::scatterlist,
    offset: c_uint,
}

// ---------------------------------------------------------------------------

#[allow(improper_ctypes)]
extern "C" {
    fn memcpy(dst: *mut c_void, src: *const c_void, n: usize) -> *mut c_void;
    fn sg_init_table(sg: *mut bindings::scatterlist, nents: c_uint);
    static vmemmap_base: usize;
    static page_offset_base: usize;
}

const SG_CHAIN: usize = 0x01;
const SG_END: usize = 0x02;

// ---------------------------------------------------------------------------
// upstream inline compositions (object-verified).

/// sg_page: (struct page *)((sg)->page_link & ~(SG_END|SG_CHAIN)) —
/// object-verified mask composition.
#[inline]
unsafe fn sg_page(sg: *mut bindings::scatterlist) -> *mut bindings::page {
    (unsafe { (*sg).page_link } & !0x3usize) as *mut bindings::page
}

/// sg_next — exact upstream composition (object-verified instruction
/// sequence: end-bit test → NULL; chain-bit test → masked pointer or sg+1).
#[inline]
unsafe fn sg_next(sg: *mut bindings::scatterlist) -> *mut bindings::scatterlist {
    if sg.is_null() {
        return core::ptr::null_mut();
    }
    if unsafe { (*sg).page_link } & SG_END != 0 {
        return core::ptr::null_mut();
    }
    let next = unsafe { sg.add(1) };
    if unsafe { (*next).page_link } & SG_CHAIN != 0 {
        return (unsafe { (*next).page_link } & !0x3usize) as *mut bindings::scatterlist;
    }
    next
}

/// page_address — exact x86 composition (object-verified):
/// phys = (page - vmemmap_base) << 6 in byte arithmetic; virt = phys +
/// page_offset_base. struct page is 64 bytes.
#[inline]
unsafe fn page_address(page: *mut bindings::page) -> *mut c_void {
    let vmemmap = unsafe { vmemmap_base };
    let poff = unsafe { page_offset_base };
    let pfn_bytes = (page as usize).wrapping_sub(vmemmap);
    let phys = pfn_bytes << 6;
    (phys.wrapping_add(poff)) as *mut c_void
}

/// scatterwalk_start — exact.
#[inline]
unsafe fn scatterwalk_start(walk: *mut scatter_walk, sg: *mut bindings::scatterlist) {
    unsafe {
        (*walk).sg = sg;
        (*walk).offset = (*sg).offset;
    }
}

/// scatterwalk_start_at_pos — exact.
#[inline]
unsafe fn scatterwalk_start_at_pos(
    walk: *mut scatter_walk,
    sg: *mut bindings::scatterlist,
    pos: c_uint,
) {
    let mut sg = sg;
    let mut pos = pos;
    while pos > unsafe { (*sg).length } {
        pos = pos.wrapping_sub(unsafe { (*sg).length });
        sg = unsafe { sg_next(sg) };
    }
    unsafe {
        (*walk).sg = sg;
        (*walk).offset = (*sg).offset.wrapping_add(pos);
    }
}

/// scatterwalk_clamp — exact. HIGHMEM-off: limit = PAGE_SIZE constant.
#[inline]
unsafe fn scatterwalk_clamp(walk: *mut scatter_walk, nbytes: c_uint) -> c_uint {
    unsafe {
        if (*walk).offset >= (*(*walk).sg).offset.wrapping_add((*(*walk).sg).length) {
            scatterwalk_start(walk, sg_next((*walk).sg));
        }
        let len_this_sg = (*(*walk).sg)
            .offset
            .wrapping_add((*(*walk).sg).length)
            .wrapping_sub((*walk).offset);
        let limit: c_uint = 4096; // PAGE_SIZE — HIGHMEM-off branch
        nbytes.min(len_this_sg).min(limit)
    }
}

/// scatterwalk_map — exact. HIGHMEM-off: page_address + offset.
#[inline]
unsafe fn scatterwalk_map(walk: *mut scatter_walk) {
    unsafe {
        let base_page = sg_page((*walk).sg);
        let offset = (*walk).offset;
        (*walk).addr = (page_address(base_page) as *mut u8).add(offset as usize) as *mut c_void;
    }
}

/// scatterwalk_next — exact.
#[inline]
unsafe fn scatterwalk_next(walk: *mut scatter_walk, total: c_uint) -> c_uint {
    let nbytes = unsafe { scatterwalk_clamp(walk, total) };
    unsafe { scatterwalk_map(walk) };
    nbytes
}

/// scatterwalk_advance — exact.
#[inline]
unsafe fn scatterwalk_advance(walk: *mut scatter_walk, nbytes: c_uint) {
    unsafe { (*walk).offset = (*walk).offset.wrapping_add(nbytes) };
}

/// scatterwalk_done_src — exact. HIGHMEM-off: unmap zero-code, pure advance.
#[inline]
unsafe fn scatterwalk_done_src(walk: *mut scatter_walk, nbytes: c_uint) {
    unsafe { scatterwalk_advance(walk, nbytes) };
}

/// scatterwalk_done_dst — exact. HIGHMEM-off: flush dead, pure advance.
#[inline]
unsafe fn scatterwalk_done_dst(walk: *mut scatter_walk, nbytes: c_uint) {
    unsafe { scatterwalk_advance(walk, nbytes) };
}

/// sg_set_page — exact upstream inline composition.
#[inline]
unsafe fn sg_set_page(
    sg: *mut bindings::scatterlist,
    page: *mut bindings::page,
    len: c_uint,
    offset: c_uint,
) {
    unsafe {
        (*sg).page_link = page as usize;
        (*sg).offset = offset;
        (*sg).length = len;
    }
}

/// sg_mark_end — exact: page_link |= SG_END, chain bits cleared.
#[inline]
unsafe fn sg_mark_end(sg: *mut bindings::scatterlist) {
    unsafe {
        (*sg).page_link &= !SG_CHAIN;
        (*sg).page_link |= SG_END;
    }
}

/// sg_chain — exact upstream composition.
#[inline]
unsafe fn sg_chain(
    head: *mut bindings::scatterlist,
    num: c_uint,
    chain: *mut bindings::scatterlist,
) {
    unsafe {
        let tail = head.add(num as usize).sub(1);
        (*tail).page_link = chain as usize | SG_CHAIN;
    }
}

/// scatterwalk_crypto_chain — exact.
#[inline]
unsafe fn scatterwalk_crypto_chain(
    head: *mut bindings::scatterlist,
    sg: *mut bindings::scatterlist,
    num: c_int,
) {
    if !sg.is_null() {
        unsafe { sg_chain(head, num as c_uint, sg) };
    } else {
        unsafe { sg_mark_end(head) };
    }
}

// ---------------------------------------------------------------------------

/// scatterwalk_skip — exact.
#[no_mangle]
pub unsafe extern "C" fn scatterwalk_skip(walk: *mut scatter_walk, nbytes: c_uint) {
    let mut sg = unsafe { (*walk).sg };
    let mut nbytes =
        nbytes.wrapping_add(unsafe { (*walk).offset }).wrapping_sub(unsafe { (*sg).offset });
    while nbytes > unsafe { (*sg).length } {
        nbytes = nbytes.wrapping_sub(unsafe { (*sg).length });
        sg = unsafe { sg_next(sg) };
    }
    unsafe { (*walk).sg = sg };
    unsafe { (*walk).offset = (*sg).offset.wrapping_add(nbytes) };
}
kernel::export_c_symbol_gpl!(scatterwalk_skip);

/// memcpy_from_scatterwalk — exact. Declared `inline` upstream (extern
/// inline semantics — emitted here exactly as upstream's object).
#[no_mangle]
pub unsafe extern "C" fn memcpy_from_scatterwalk(
    buf: *mut c_void,
    walk: *mut scatter_walk,
    nbytes: c_uint,
) {
    let mut buf = buf as *mut u8;
    let mut nbytes = nbytes;
    loop {
        let to_copy = unsafe { scatterwalk_next(walk, nbytes) };
        unsafe { memcpy(buf as *mut c_void, (*walk).addr, to_copy as usize) };
        unsafe { scatterwalk_done_src(walk, to_copy) };
        buf = unsafe { buf.add(to_copy as usize) };
        nbytes = nbytes.wrapping_sub(to_copy);
        if nbytes == 0 {
            break;
        }
    }
}
kernel::export_c_symbol_gpl!(memcpy_from_scatterwalk);

/// memcpy_to_scatterwalk — exact.
#[no_mangle]
pub unsafe extern "C" fn memcpy_to_scatterwalk(
    walk: *mut scatter_walk,
    buf: *const c_void,
    nbytes: c_uint,
) {
    let mut buf = buf as *const u8;
    let mut nbytes = nbytes;
    loop {
        let to_copy = unsafe { scatterwalk_next(walk, nbytes) };
        unsafe { memcpy((*walk).addr, buf as *const c_void, to_copy as usize) };
        unsafe { scatterwalk_done_dst(walk, to_copy) };
        buf = unsafe { buf.add(to_copy as usize) };
        nbytes = nbytes.wrapping_sub(to_copy);
        if nbytes == 0 {
            break;
        }
    }
}
kernel::export_c_symbol_gpl!(memcpy_to_scatterwalk);

/// memcpy_from_sglist — exact.
#[no_mangle]
pub unsafe extern "C" fn memcpy_from_sglist(
    buf: *mut c_void,
    sg: *mut bindings::scatterlist,
    start: c_uint,
    nbytes: c_uint,
) {
    let mut walk = scatter_walk {
        addr: core::ptr::null_mut(),
        sg: core::ptr::null_mut(),
        offset: 0,
    };
    if nbytes == 0 {
        return;
    }
    unsafe { scatterwalk_start_at_pos(&mut walk, sg, start) };
    unsafe { memcpy_from_scatterwalk(buf, &mut walk, nbytes) };
}
kernel::export_c_symbol_gpl!(memcpy_from_sglist);

/// memcpy_to_sglist — exact.
#[no_mangle]
pub unsafe extern "C" fn memcpy_to_sglist(
    sg: *mut bindings::scatterlist,
    start: c_uint,
    buf: *const c_void,
    nbytes: c_uint,
) {
    let mut walk = scatter_walk {
        addr: core::ptr::null_mut(),
        sg: core::ptr::null_mut(),
        offset: 0,
    };
    if nbytes == 0 {
        return;
    }
    unsafe { scatterwalk_start_at_pos(&mut walk, sg, start) };
    unsafe { memcpy_to_scatterwalk(&mut walk, buf, nbytes) };
}
kernel::export_c_symbol_gpl!(memcpy_to_sglist);

/// memcpy_sglist — exact. HIGHMEM-off: page-crossing composition
/// compiles to direct page_address memcpy paths exactly as upstream's
// non-HIGHMEM branch.
#[no_mangle]
pub unsafe extern "C" fn memcpy_sglist(
    dst: *mut bindings::scatterlist,
    src: *mut bindings::scatterlist,
    nbytes: c_uint,
) {
    let mut src = src;
    let mut dst = dst;
    if nbytes == 0 {
        return;
    }
    let mut src_offset = unsafe { (*src).offset };
    let mut dst_offset = unsafe { (*dst).offset };
    let mut nbytes = nbytes;
    loop {
        let len = (unsafe { (*src).offset }
            .wrapping_add(unsafe { (*src).length })
            .wrapping_sub(src_offset))
        .min(unsafe { (*dst).offset }
            .wrapping_add(unsafe { (*dst).length })
            .wrapping_sub(dst_offset))
        .min(nbytes);
        let src_page = unsafe { sg_page(src) };
        let dst_page = unsafe { sg_page(dst) };
        // HIGHMEM-off: no page-boundary limiting, direct virtual copies.
        let src_virt = unsafe { (page_address(src_page) as *mut u8).add(src_offset as usize) };
        let dst_virt = unsafe { (page_address(dst_page) as *mut u8).add(dst_offset as usize) };
        unsafe { memcpy(dst_virt as *mut c_void, src_virt as *const c_void, len as usize) };

        nbytes = nbytes.wrapping_sub(len);
        if nbytes == 0 {
            break;
        }
        src_offset = src_offset.wrapping_add(len);
        if src_offset >= unsafe { (*src).offset.wrapping_add((*src).length) } {
            src = unsafe { sg_next(src) };
            src_offset = unsafe { (*src).offset };
        }
        dst_offset = dst_offset.wrapping_add(len);
        if dst_offset >= unsafe { (*dst).offset.wrapping_add((*dst).length) } {
            dst = unsafe { sg_next(dst) };
            dst_offset = unsafe { (*dst).offset };
        }
    }
}
kernel::export_c_symbol_gpl!(memcpy_sglist);

/// scatterwalk_ffwd — exact.
#[no_mangle]
pub unsafe extern "C" fn scatterwalk_ffwd(
    dst: *mut bindings::scatterlist,
    src: *mut bindings::scatterlist,
    len: c_uint,
) -> *mut bindings::scatterlist {
    let mut src = src;
    let mut len = len;
    loop {
        if len == 0 {
            return src;
        }
        if unsafe { (*src).length } > len {
            break;
        }
        len = len.wrapping_sub(unsafe { (*src).length });
        src = unsafe { sg_next(src) };
    }
    unsafe { sg_init_table(dst, 2) };
    unsafe {
        sg_set_page(
            dst,
            sg_page(src),
            (*src).length.wrapping_sub(len),
            (*src).offset.wrapping_add(len),
        )
    };
    unsafe { scatterwalk_crypto_chain(dst, sg_next(src), 2) };
    dst
}
kernel::export_c_symbol_gpl!(scatterwalk_ffwd);
